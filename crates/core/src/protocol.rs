use std::io::{self, ErrorKind, Read, Write};

use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\nasus-find-ntfs-v1";
pub const PROTOCOL_MAGIC: [u8; 2] = *b"NF";
pub const PROTOCOL_VERSION: u8 = 1;
pub const SNAPSHOT_BATCH_SIZE: usize = 4_096;
pub const MAX_FRAME_PAYLOAD: usize = 16 * 1024 * 1024;

/// Lower 48 bits of NTFS File Reference Number (MFT record index).
pub const FRN_MASK: u64 = 0x0000_FFFF_FFFF_FFFF;

pub const NTFS_FLAG_DIR: u8 = 1 << 0;
pub const NTFS_FLAG_HIDDEN: u8 = 1 << 1;
pub const NTFS_FLAG_SYSTEM: u8 = 1 << 2;

const MSG_GET_STATUS: u8 = 1;
const MSG_SUBSCRIBE: u8 = 2;
const MSG_RESCAN_VOLUME: u8 = 3;

const MSG_STATUS: u8 = 10;
const MSG_SNAPSHOT_BEGIN: u8 = 11;
const MSG_SNAPSHOT_BATCH: u8 = 12;
const MSG_SNAPSHOT_END: u8 = 13;
const MSG_USN_DELTA_BATCH: u8 = 14;
const MSG_JOURNAL_RESET: u8 = 15;
const MSG_ERROR: u8 = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    pub volume_id: u8,
    pub drive_letter: char,
    pub root_frn: u64,
    pub journal_id: u64,
    pub next_usn: i64,
    pub entry_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceStatus {
    pub protocol_version: u8,
    pub service_version: String,
    pub volumes: Vec<VolumeInfo>,
    pub scanning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtfsRecord {
    pub volume_id: u8,
    pub frn: u64,
    pub parent_frn: u64,
    pub size_bytes: u64,
    pub modified_secs: u32,
    pub flags: u8,
    pub name: String,
}

impl NtfsRecord {
    #[inline]
    pub fn is_dir(&self) -> bool {
        (self.flags & NTFS_FLAG_DIR) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsnDeltaKind {
    Upsert = 1,
    Delete = 2,
}

impl UsnDeltaKind {
    fn from_u8(v: u8) -> io::Result<Self> {
        match v {
            1 => Ok(Self::Upsert),
            2 => Ok(Self::Delete),
            _ => Err(io::Error::new(
                ErrorKind::InvalidData,
                format!("unknown UsnDeltaKind: {v}"),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsnDeltaRecord {
    pub kind: UsnDeltaKind,
    pub record: NtfsRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeMessage {
    // Client -> Server
    GetStatus,
    Subscribe {
        volumes: Vec<String>,
    },
    RescanVolume {
        volume_id: u8,
    },
    // Server -> Client
    Status(ServiceStatus),
    SnapshotBegin(VolumeInfo),
    SnapshotBatch(Vec<NtfsRecord>),
    SnapshotEnd {
        volume_id: u8,
        next_usn: i64,
        total_records: u64,
    },
    UsnDeltaBatch(Vec<UsnDeltaRecord>),
    JournalReset {
        volume_id: u8,
        reason: String,
    },
    Error {
        message: String,
    },
}

#[inline]
pub fn mask_frn(raw: u64) -> u64 {
    raw & FRN_MASK
}

fn push_u8(buf: &mut Vec<u8>, v: u8) {
    buf.push(v);
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u64(buf: &mut Vec<u8>, v: u64) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_i64(buf: &mut Vec<u8>, v: i64) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_str(buf: &mut Vec<u8>, s: &str) -> io::Result<()> {
    let len = u16::try_from(s.len())
        .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "string exceeds u16::MAX"))?;
    push_u16(buf, len);
    buf.extend_from_slice(s.as_bytes());
    Ok(())
}

fn encode_volume(buf: &mut Vec<u8>, v: &VolumeInfo) {
    push_u8(buf, v.volume_id);
    push_u8(buf, v.drive_letter as u8);
    push_u64(buf, v.root_frn);
    push_u64(buf, v.journal_id);
    push_i64(buf, v.next_usn);
    push_u64(buf, v.entry_count);
}

fn encode_record(buf: &mut Vec<u8>, r: &NtfsRecord) -> io::Result<()> {
    push_u8(buf, r.volume_id);
    push_u64(buf, r.frn);
    push_u64(buf, r.parent_frn);
    push_u64(buf, r.size_bytes);
    push_u32(buf, r.modified_secs);
    push_u8(buf, r.flags);
    push_str(buf, &r.name)
}

struct CursorReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> CursorReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| io::Error::new(ErrorKind::UnexpectedEof, "frame offset overflow"))?;
        if end > self.data.len() {
            return Err(io::Error::new(
                ErrorKind::UnexpectedEof,
                "truncated binary frame payload",
            ));
        }
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn read_u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn read_u16(&mut self) -> io::Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn read_u32(&mut self) -> io::Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn read_u64(&mut self) -> io::Result<u64> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_i64(&mut self) -> io::Result<i64> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    fn read_str(&mut self) -> io::Result<String> {
        let len = self.read_u16()? as usize;
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes)
            .map(str::to_string)
            .map_err(|e| io::Error::new(ErrorKind::InvalidData, format!("invalid utf-8: {e}")))
    }

    fn read_volume(&mut self) -> io::Result<VolumeInfo> {
        let volume_id = self.read_u8()?;
        let drive_byte = self.read_u8()?;
        if !drive_byte.is_ascii_alphabetic() {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "invalid drive letter byte",
            ));
        }
        Ok(VolumeInfo {
            volume_id,
            drive_letter: (drive_byte as char).to_ascii_uppercase(),
            root_frn: self.read_u64()?,
            journal_id: self.read_u64()?,
            next_usn: self.read_i64()?,
            entry_count: self.read_u64()?,
        })
    }

    fn read_record(&mut self) -> io::Result<NtfsRecord> {
        Ok(NtfsRecord {
            volume_id: self.read_u8()?,
            frn: self.read_u64()?,
            parent_frn: self.read_u64()?,
            size_bytes: self.read_u64()?,
            modified_secs: self.read_u32()?,
            flags: self.read_u8()?,
            name: self.read_str()?,
        })
    }
}

pub fn write_frame<W: Write>(writer: &mut W, msg: &PipeMessage) -> io::Result<()> {
    let mut payload = Vec::new();
    let msg_type = match msg {
        PipeMessage::GetStatus => MSG_GET_STATUS,
        PipeMessage::Subscribe { volumes } => {
            let count = u16::try_from(volumes.len())
                .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "too many volumes"))?;
            push_u16(&mut payload, count);
            for v in volumes {
                push_str(&mut payload, v)?;
            }
            MSG_SUBSCRIBE
        }
        PipeMessage::RescanVolume { volume_id } => {
            push_u8(&mut payload, *volume_id);
            MSG_RESCAN_VOLUME
        }
        PipeMessage::Status(st) => {
            push_u8(&mut payload, st.protocol_version);
            push_u8(&mut payload, u8::from(st.scanning));
            push_str(&mut payload, &st.service_version)?;
            let count = u16::try_from(st.volumes.len())
                .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "too many volumes"))?;
            push_u16(&mut payload, count);
            for v in &st.volumes {
                encode_volume(&mut payload, v);
            }
            MSG_STATUS
        }
        PipeMessage::SnapshotBegin(vol) => {
            encode_volume(&mut payload, vol);
            MSG_SNAPSHOT_BEGIN
        }
        PipeMessage::SnapshotBatch(records) => {
            let count = u32::try_from(records.len())
                .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "batch too large"))?;
            payload.reserve(4 + records.len() * 48);
            push_u32(&mut payload, count);
            for r in records {
                encode_record(&mut payload, r)?;
            }
            MSG_SNAPSHOT_BATCH
        }
        PipeMessage::SnapshotEnd {
            volume_id,
            next_usn,
            total_records,
        } => {
            push_u8(&mut payload, *volume_id);
            push_i64(&mut payload, *next_usn);
            push_u64(&mut payload, *total_records);
            MSG_SNAPSHOT_END
        }
        PipeMessage::UsnDeltaBatch(deltas) => {
            let count = u32::try_from(deltas.len())
                .map_err(|_| io::Error::new(ErrorKind::InvalidInput, "delta batch too large"))?;
            payload.reserve(4 + deltas.len() * 49);
            push_u32(&mut payload, count);
            for d in deltas {
                push_u8(&mut payload, d.kind as u8);
                encode_record(&mut payload, &d.record)?;
            }
            MSG_USN_DELTA_BATCH
        }
        PipeMessage::JournalReset { volume_id, reason } => {
            push_u8(&mut payload, *volume_id);
            push_str(&mut payload, reason)?;
            MSG_JOURNAL_RESET
        }
        PipeMessage::Error { message } => {
            push_str(&mut payload, message)?;
            MSG_ERROR
        }
    };

    if payload.len() > MAX_FRAME_PAYLOAD {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            "frame payload exceeds MAX_FRAME_PAYLOAD",
        ));
    }

    let mut header = [0u8; 8];
    header[0] = PROTOCOL_MAGIC[0];
    header[1] = PROTOCOL_MAGIC[1];
    header[2] = PROTOCOL_VERSION;
    header[3] = msg_type;
    header[4..8].copy_from_slice(&(payload.len() as u32).to_le_bytes());

    writer.write_all(&header)?;
    if !payload.is_empty() {
        writer.write_all(&payload)?;
    }
    writer.flush()
}

pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<PipeMessage> {
    let mut header = [0u8; 8];
    reader.read_exact(&mut header)?;

    if header[0] != PROTOCOL_MAGIC[0] || header[1] != PROTOCOL_MAGIC[1] {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "invalid protocol magic",
        ));
    }
    if header[2] != PROTOCOL_VERSION {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("unsupported protocol version: {}", header[2]),
        ));
    }
    let msg_type = header[3];
    let payload_len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if payload_len > MAX_FRAME_PAYLOAD {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("frame payload too large: {payload_len}"),
        ));
    }

    let mut payload = vec![0u8; payload_len];
    if payload_len > 0 {
        reader.read_exact(&mut payload)?;
    }

    let mut cur = CursorReader::new(&payload);
    match msg_type {
        MSG_GET_STATUS => Ok(PipeMessage::GetStatus),
        MSG_SUBSCRIBE => {
            let count = cur.read_u16()? as usize;
            let mut volumes = Vec::with_capacity(count.min(32));
            for _ in 0..count {
                volumes.push(cur.read_str()?);
            }
            Ok(PipeMessage::Subscribe { volumes })
        }
        MSG_RESCAN_VOLUME => Ok(PipeMessage::RescanVolume {
            volume_id: cur.read_u8()?,
        }),
        MSG_STATUS => {
            let protocol_version = cur.read_u8()?;
            let scanning = cur.read_u8()? != 0;
            let service_version = cur.read_str()?;
            let count = cur.read_u16()? as usize;
            let mut volumes = Vec::with_capacity(count.min(32));
            for _ in 0..count {
                volumes.push(cur.read_volume()?);
            }
            Ok(PipeMessage::Status(ServiceStatus {
                protocol_version,
                service_version,
                volumes,
                scanning,
            }))
        }
        MSG_SNAPSHOT_BEGIN => Ok(PipeMessage::SnapshotBegin(cur.read_volume()?)),
        MSG_SNAPSHOT_BATCH => {
            let count = cur.read_u32()? as usize;
            let mut records = Vec::with_capacity(count.min(SNAPSHOT_BATCH_SIZE));
            for _ in 0..count {
                records.push(cur.read_record()?);
            }
            Ok(PipeMessage::SnapshotBatch(records))
        }
        MSG_SNAPSHOT_END => Ok(PipeMessage::SnapshotEnd {
            volume_id: cur.read_u8()?,
            next_usn: cur.read_i64()?,
            total_records: cur.read_u64()?,
        }),
        MSG_USN_DELTA_BATCH => {
            let count = cur.read_u32()? as usize;
            let mut deltas = Vec::with_capacity(count.min(SNAPSHOT_BATCH_SIZE));
            for _ in 0..count {
                let kind = UsnDeltaKind::from_u8(cur.read_u8()?)?;
                let record = cur.read_record()?;
                deltas.push(UsnDeltaRecord { kind, record });
            }
            Ok(PipeMessage::UsnDeltaBatch(deltas))
        }
        MSG_JOURNAL_RESET => Ok(PipeMessage::JournalReset {
            volume_id: cur.read_u8()?,
            reason: cur.read_str()?,
        }),
        MSG_ERROR => Ok(PipeMessage::Error {
            message: cur.read_str()?,
        }),
        other => Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("unknown frame type: {other}"),
        )),
    }
}
