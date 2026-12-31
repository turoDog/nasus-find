use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use nasus_find_core::{
    mask_frn, NtfsRecord, UsnDeltaKind, UsnDeltaRecord, VolumeInfo, NTFS_FLAG_DIR,
    NTFS_FLAG_HIDDEN, NTFS_FLAG_SYSTEM, SNAPSHOT_BATCH_SIZE,
};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_HANDLE_EOF, ERROR_JOURNAL_DELETE_IN_PROGRESS,
    ERROR_JOURNAL_ENTRY_DELETED, ERROR_JOURNAL_NOT_ACTIVE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDriveTypeW, GetFileInformationByHandle, GetLogicalDriveStringsW,
    GetVolumeInformationW, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, FILE_FLAG_BACKUP_SEMANTICS, FILE_GENERIC_READ,
    FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Ioctl::{
    FSCTL_ENUM_USN_DATA, FSCTL_QUERY_USN_JOURNAL, FSCTL_READ_USN_JOURNAL, MFT_ENUM_DATA_V0,
    READ_USN_JOURNAL_DATA_V0, USN_JOURNAL_DATA_V0, USN_REASON_BASIC_INFO_CHANGE, USN_REASON_CLOSE,
    USN_REASON_DATA_EXTEND, USN_REASON_DATA_OVERWRITE, USN_REASON_DATA_TRUNCATION,
    USN_REASON_FILE_CREATE, USN_REASON_FILE_DELETE, USN_REASON_RENAME_NEW_NAME,
    USN_REASON_RENAME_OLD_NAME, USN_RECORD_COMMON_HEADER, USN_RECORD_V2, USN_RECORD_V3,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

const DRIVE_FIXED: u32 = 3;
const WINDOWS_TO_UNIX_EPOCH_SECS: u64 = 11_644_473_600;
const IOCTL_BUF_SIZE: usize = 64 * 1024;

const WATCH_REASON_MASK: u32 = USN_REASON_FILE_CREATE
    | USN_REASON_FILE_DELETE
    | USN_REASON_RENAME_NEW_NAME
    | USN_REASON_RENAME_OLD_NAME
    | USN_REASON_BASIC_INFO_CHANGE
    | USN_REASON_DATA_EXTEND
    | USN_REASON_DATA_TRUNCATION
    | USN_REASON_DATA_OVERWRITE
    | USN_REASON_CLOSE;

struct OwnedHandle(HANDLE);

impl OwnedHandle {
    fn is_valid(&self) -> bool {
        !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if self.is_valid() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Convert Windows FILETIME (100ns ticks since 1601-01-01) to Unix seconds (clamped to `u32`).
pub fn filetime_to_unix_secs(ft: i64) -> u32 {
    if ft <= 0 {
        return 0;
    }
    let secs = (ft as u64) / 10_000_000;
    secs.saturating_sub(WINDOWS_TO_UNIX_EPOCH_SECS)
        .min(u32::MAX as u64) as u32
}

#[inline]
fn file_attrs_to_flags(attrs: u32) -> u8 {
    let mut flags = 0u8;
    if (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
        flags |= NTFS_FLAG_DIR;
    }
    if (attrs & FILE_ATTRIBUTE_HIDDEN) != 0 {
        flags |= NTFS_FLAG_HIDDEN;
    }
    if (attrs & FILE_ATTRIBUTE_SYSTEM) != 0 {
        flags |= NTFS_FLAG_SYSTEM;
    }
    flags
}

#[derive(Debug, Clone)]
pub struct DiscoveredVolume {
    pub volume_id: u8,
    pub drive_letter: char,
    pub root_frn: u64,
}

/// Enumerate all fixed local NTFS volumes (read-only metadata query).
pub fn enumerate_fixed_ntfs_volumes() -> Vec<DiscoveredVolume> {
    let mut buf = vec![0u16; 512];
    let len = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
    if len == 0 || len >= buf.len() {
        return Vec::new();
    }

    let mut volumes = Vec::new();
    let mut start = 0;
    while start < len {
        let Some(rel_end) = buf[start..len].iter().position(|&c| c == 0) else {
            break;
        };
        if rel_end == 0 {
            break;
        }
        let drive_slice = &buf[start..start + rel_end + 1]; // includes trailing NUL
        let drive_type = unsafe { GetDriveTypeW(drive_slice.as_ptr()) };
        if drive_type == DRIVE_FIXED {
            let mut fs_name = [0u16; 64];
            let ok = unsafe {
                GetVolumeInformationW(
                    drive_slice.as_ptr(),
                    null_mut(),
                    0,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    fs_name.as_mut_ptr(),
                    fs_name.len() as u32,
                )
            };
            if ok != 0 {
                let fs_len = fs_name
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(fs_name.len());
                let fs_str = String::from_utf16_lossy(&fs_name[..fs_len]);
                if fs_str.eq_ignore_ascii_case("NTFS") {
                    if let Some(&first_ch) = drive_slice.first() {
                        if let Some(letter) = char::from_u32(first_ch as u32) {
                            let letter = letter.to_ascii_uppercase();
                            let root_frn = query_root_frn(letter).unwrap_or(5);
                            let volume_id = volumes.len() as u8;
                            volumes.push(DiscoveredVolume {
                                volume_id,
                                drive_letter: letter,
                                root_frn,
                            });
                        }
                    }
                }
            }
        }
        start += rel_end + 1;
    }

    volumes
}

fn query_root_frn(drive_letter: char) -> Option<u64> {
    let root_path = to_wide_null(&format!("{drive_letter}:\\"));
    let handle = OwnedHandle(unsafe {
        CreateFileW(
            root_path.as_ptr(),
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            null_mut(),
        )
    });
    if !handle.is_valid() {
        return None;
    }
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { zeroed() };
    let ok = unsafe { GetFileInformationByHandle(handle.0, &mut info) };
    if ok == 0 {
        return None;
    }
    let raw = ((info.nFileIndexHigh as u64) << 32) | (info.nFileIndexLow as u64);
    Some(mask_frn(raw))
}

fn open_volume_read_only(drive_letter: char) -> Result<OwnedHandle, String> {
    let vol_path = to_wide_null(&format!(r"\\.\{drive_letter}:"));
    let handle = OwnedHandle(unsafe {
        CreateFileW(
            vol_path.as_ptr(),
            FILE_GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        )
    });
    if !handle.is_valid() {
        let code = unsafe { GetLastError() };
        return Err(format!(
            "无法以只读方式打开卷 {drive_letter}: (Win32 error {code}，需要管理员 / LocalSystem 权限)"
        ));
    }
    Ok(handle)
}

fn query_usn_journal_handle(
    handle: &OwnedHandle,
    drive_letter: char,
) -> Result<(u64, i64), String> {
    let mut data: USN_JOURNAL_DATA_V0 = unsafe { zeroed() };
    let mut bytes_returned = 0u32;
    let ok = unsafe {
        DeviceIoControl(
            handle.0,
            FSCTL_QUERY_USN_JOURNAL,
            null(),
            0,
            (&mut data as *mut USN_JOURNAL_DATA_V0).cast(),
            size_of::<USN_JOURNAL_DATA_V0>() as u32,
            &mut bytes_returned,
            null_mut(),
        )
    };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        return Err(format!(
            "卷 {drive_letter}: 查询 USN Journal 失败 (Win32 error {code})"
        ));
    }
    Ok((data.UsnJournalID, data.NextUsn))
}

pub fn query_usn_journal(drive_letter: char) -> Result<(u64, i64), String> {
    let handle = open_volume_read_only(drive_letter)?;
    query_usn_journal_handle(&handle, drive_letter)
}

#[derive(Debug, Clone)]
pub struct ParsedUsnEntry {
    pub record: NtfsRecord,
    pub reason: u32,
}

#[inline]
fn decode_utf16_le_with_scratch(utf16_slice: &[u8], scratch: &mut Vec<u16>) -> String {
    scratch.clear();
    scratch.extend(
        utf16_slice
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c)),
    );
    String::from_utf16_lossy(scratch)
}

/// Safely parse packed `USN_RECORD_V2` / `USN_RECORD_V3` entries from raw IOCTL output bytes
/// (skipping the leading 8-byte `next_cursor`) into `out`, reusing `utf16_scratch` across records.
pub fn parse_usn_records_into(
    data: &[u8],
    volume_id: u8,
    utf16_scratch: &mut Vec<u16>,
    out: &mut Vec<ParsedUsnEntry>,
) {
    let mut offset = 0usize;

    while offset + size_of::<USN_RECORD_COMMON_HEADER>() <= data.len() {
        let rec_len = u32::from_le_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]) as usize;
        if rec_len < size_of::<USN_RECORD_COMMON_HEADER>() || offset + rec_len > data.len() {
            break;
        }
        let major = u16::from_le_bytes([data[offset + 4], data[offset + 5]]);

        let parsed = match major {
            2 if rec_len >= size_of::<USN_RECORD_V2>() => {
                let rec = unsafe {
                    std::ptr::read_unaligned(data.as_ptr().add(offset).cast::<USN_RECORD_V2>())
                };
                let name_off = rec.FileNameOffset as usize;
                let name_bytes = rec.FileNameLength as usize;
                if name_off + name_bytes <= rec_len && name_bytes % 2 == 0 {
                    let utf16_slice = &data[offset + name_off..offset + name_off + name_bytes];
                    let name = decode_utf16_le_with_scratch(utf16_slice, utf16_scratch);
                    Some(ParsedUsnEntry {
                        record: NtfsRecord {
                            volume_id,
                            frn: mask_frn(rec.FileReferenceNumber),
                            parent_frn: mask_frn(rec.ParentFileReferenceNumber),
                            size_bytes: 0,
                            modified_secs: filetime_to_unix_secs(rec.TimeStamp),
                            flags: file_attrs_to_flags(rec.FileAttributes),
                            name,
                        },
                        reason: rec.Reason,
                    })
                } else {
                    None
                }
            }
            3 if rec_len >= size_of::<USN_RECORD_V3>() => {
                let rec = unsafe {
                    std::ptr::read_unaligned(data.as_ptr().add(offset).cast::<USN_RECORD_V3>())
                };
                let frn = u64::from_le_bytes(
                    rec.FileReferenceNumber.Identifier[0..8].try_into().unwrap(),
                );
                let parent_frn = u64::from_le_bytes(
                    rec.ParentFileReferenceNumber.Identifier[0..8]
                        .try_into()
                        .unwrap(),
                );
                let name_off = rec.FileNameOffset as usize;
                let name_bytes = rec.FileNameLength as usize;
                if name_off + name_bytes <= rec_len && name_bytes % 2 == 0 {
                    let utf16_slice = &data[offset + name_off..offset + name_off + name_bytes];
                    let name = decode_utf16_le_with_scratch(utf16_slice, utf16_scratch);
                    Some(ParsedUsnEntry {
                        record: NtfsRecord {
                            volume_id,
                            frn: mask_frn(frn),
                            parent_frn: mask_frn(parent_frn),
                            size_bytes: 0,
                            modified_secs: filetime_to_unix_secs(rec.TimeStamp),
                            flags: file_attrs_to_flags(rec.FileAttributes),
                            name,
                        },
                        reason: rec.Reason,
                    })
                } else {
                    None
                }
            }
            _ => None,
        };

        if let Some(item) = parsed {
            out.push(item);
        }

        offset += rec_len;
    }
}

#[cfg(test)]
pub fn parse_usn_records_slice(data: &[u8], volume_id: u8) -> Vec<ParsedUsnEntry> {
    let mut scratch = Vec::with_capacity(260);
    let mut out = Vec::new();
    parse_usn_records_into(data, volume_id, &mut scratch, &mut out);
    out
}

/// Stream full NTFS MFT entries of `vol` via `FSCTL_ENUM_USN_DATA` in bounded 4,096-record chunks.
pub fn scan_volume_mft<F>(vol: &DiscoveredVolume, mut on_batch: F) -> Result<VolumeInfo, String>
where
    F: FnMut(Vec<NtfsRecord>) -> Result<(), String>,
{
    let handle = open_volume_read_only(vol.drive_letter)?;

    let (journal_id, next_usn) =
        query_usn_journal_handle(&handle, vol.drive_letter).unwrap_or((0, i64::MAX));
    let high_usn = if next_usn > 0 { next_usn } else { i64::MAX };

    let mut med = MFT_ENUM_DATA_V0 {
        StartFileReferenceNumber: 0,
        LowUsn: 0,
        HighUsn: high_usn,
    };

    let mut out_buf = vec![0u8; IOCTL_BUF_SIZE];
    let mut utf16_scratch = Vec::with_capacity(260);
    let mut parsed_buf = Vec::with_capacity(1024);
    let mut batch: Vec<NtfsRecord> = Vec::with_capacity(SNAPSHOT_BATCH_SIZE);
    let mut total_count = 0u64;

    loop {
        let mut bytes_returned = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                handle.0,
                FSCTL_ENUM_USN_DATA,
                (&med as *const MFT_ENUM_DATA_V0).cast(),
                size_of::<MFT_ENUM_DATA_V0>() as u32,
                out_buf.as_mut_ptr().cast(),
                out_buf.len() as u32,
                &mut bytes_returned,
                null_mut(),
            )
        };

        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code == ERROR_HANDLE_EOF {
                break;
            }
            return Err(format!(
                "卷 {}: FSCTL_ENUM_USN_DATA 失败 (Win32 error {code})",
                vol.drive_letter
            ));
        }

        let n = bytes_returned as usize;
        if n <= 8 {
            break;
        }

        let next_start_frn = u64::from_le_bytes(out_buf[0..8].try_into().unwrap());
        parsed_buf.clear();
        parse_usn_records_into(
            &out_buf[8..n],
            vol.volume_id,
            &mut utf16_scratch,
            &mut parsed_buf,
        );
        for item in parsed_buf.drain(..) {
            batch.push(item.record);
            total_count += 1;
            if batch.len() >= SNAPSHOT_BATCH_SIZE {
                let to_send =
                    std::mem::replace(&mut batch, Vec::with_capacity(SNAPSHOT_BATCH_SIZE));
                on_batch(to_send)?;
            }
        }

        if next_start_frn == med.StartFileReferenceNumber {
            break;
        }
        med.StartFileReferenceNumber = next_start_frn;
    }

    if !batch.is_empty() {
        on_batch(batch)?;
    }

    Ok(VolumeInfo {
        volume_id: vol.volume_id,
        drive_letter: vol.drive_letter,
        root_frn: vol.root_frn,
        journal_id,
        next_usn: if next_usn == i64::MAX { 0 } else { next_usn },
        entry_count: total_count,
    })
}

pub enum UsnPollOutcome {
    Deltas(Vec<UsnDeltaRecord>),
    JournalReset(String),
}

/// Persistent per-volume USN Journal poller that keeps the read-only volume HANDLE and
/// IOCTL / UTF-16 scratch buffers alive across 200ms poll ticks.
pub struct UsnVolumePoller {
    volume_id: u8,
    drive_letter: char,
    journal_id: u64,
    next_usn: i64,
    handle: Option<OwnedHandle>,
    out_buf: Vec<u8>,
    utf16_scratch: Vec<u16>,
    raw_events: Vec<ParsedUsnEntry>,
}

impl UsnVolumePoller {
    pub fn new(volume_id: u8, drive_letter: char, journal_id: u64, start_usn: i64) -> Self {
        Self {
            volume_id,
            drive_letter,
            journal_id,
            next_usn: start_usn,
            handle: None,
            out_buf: vec![0u8; IOCTL_BUF_SIZE],
            utf16_scratch: Vec::with_capacity(260),
            raw_events: Vec::with_capacity(128),
        }
    }

    pub fn volume_id(&self) -> u8 {
        self.volume_id
    }

    /// Non-blocking poll of `FSCTL_READ_USN_JOURNAL` starting at the internal cursor.
    pub fn poll_once(&mut self) -> Result<UsnPollOutcome, String> {
        if self.journal_id == 0 {
            return Ok(UsnPollOutcome::Deltas(Vec::new()));
        }

        if self.handle.is_none() {
            self.handle = Some(open_volume_read_only(self.drive_letter)?);
        }
        let raw_handle = self.handle.as_ref().expect("volume handle initialized").0;

        let mut read_data = READ_USN_JOURNAL_DATA_V0 {
            StartUsn: self.next_usn,
            ReasonMask: WATCH_REASON_MASK,
            ReturnOnlyOnClose: 0,
            Timeout: 0,
            BytesToWaitFor: 0,
            UsnJournalID: self.journal_id,
        };

        self.raw_events.clear();
        let mut current_usn = self.next_usn;

        // Drain up to 8 chunks per tick to bound latency while staying caught up.
        for _ in 0..8 {
            read_data.StartUsn = current_usn;
            let mut bytes_returned = 0u32;
            let ok = unsafe {
                DeviceIoControl(
                    raw_handle,
                    FSCTL_READ_USN_JOURNAL,
                    (&read_data as *const READ_USN_JOURNAL_DATA_V0).cast(),
                    size_of::<READ_USN_JOURNAL_DATA_V0>() as u32,
                    self.out_buf.as_mut_ptr().cast(),
                    self.out_buf.len() as u32,
                    &mut bytes_returned,
                    null_mut(),
                )
            };

            if ok == 0 {
                let code = unsafe { GetLastError() };
                if code == ERROR_JOURNAL_ENTRY_DELETED
                    || code == ERROR_JOURNAL_DELETE_IN_PROGRESS
                    || code == ERROR_JOURNAL_NOT_ACTIVE
                {
                    self.handle = None;
                    return Ok(UsnPollOutcome::JournalReset(format!(
                        "卷 {}: USN Journal 已重置或溢出 (Win32 error {code})",
                        self.drive_letter
                    )));
                }
                if code == ERROR_HANDLE_EOF {
                    break;
                }
                // Drop cached handle so next tick re-opens cleanly after a transient volume error.
                self.handle = None;
                return Err(format!(
                    "卷 {}: FSCTL_READ_USN_JOURNAL 失败 (Win32 error {code})",
                    self.drive_letter
                ));
            }

            let n = bytes_returned as usize;
            if n <= 8 {
                break;
            }

            let next_usn = i64::from_le_bytes(self.out_buf[0..8].try_into().unwrap());
            let prev_len = self.raw_events.len();
            parse_usn_records_into(
                &self.out_buf[8..n],
                self.volume_id,
                &mut self.utf16_scratch,
                &mut self.raw_events,
            );
            let got_any = self.raw_events.len() > prev_len;

            if next_usn == current_usn || !got_any {
                current_usn = next_usn;
                break;
            }
            current_usn = next_usn;
        }

        self.next_usn = current_usn;
        let deltas = coalesce_usn_events(&self.raw_events);
        Ok(UsnPollOutcome::Deltas(deltas))
    }
}

/// Coalesce a burst of raw USN events within a debounce window into minimal net deltas per FRN.
pub fn coalesce_usn_events(events: &[ParsedUsnEntry]) -> Vec<UsnDeltaRecord> {
    let mut order: Vec<(u8, u64)> = Vec::new();
    let mut latest: HashMap<(u8, u64), UsnDeltaRecord> = HashMap::new();

    for ev in events {
        // Ignore intermediate RENAME_OLD_NAME events (RENAME_NEW_NAME carries the final name/parent).
        if (ev.reason & USN_REASON_RENAME_OLD_NAME) != 0
            && (ev.reason & (USN_REASON_RENAME_NEW_NAME | USN_REASON_FILE_DELETE)) == 0
        {
            continue;
        }

        let kind = if (ev.reason & USN_REASON_FILE_DELETE) != 0 {
            UsnDeltaKind::Delete
        } else {
            UsnDeltaKind::Upsert
        };

        let key = (ev.record.volume_id, ev.record.frn);
        if !latest.contains_key(&key) {
            order.push(key);
        }
        latest.insert(
            key,
            UsnDeltaRecord {
                kind,
                record: ev.record.clone(),
            },
        );
    }

    order
        .into_iter()
        .filter_map(|k| latest.remove(&k))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_v2_record(
        frn: u64,
        parent_frn: u64,
        reason: u32,
        attrs: u32,
        name: &str,
    ) -> Vec<u8> {
        let utf16: Vec<u16> = name.encode_utf16().collect();
        let name_bytes = utf16.len() * 2;
        let name_offset = 60usize; // exact offset of USN_RECORD_V2.FileName
        let total_len = ((name_offset + name_bytes) + 7) & !7; // 8-byte aligned
        let mut buf = vec![0u8; total_len];

        buf[0..4].copy_from_slice(&(total_len as u32).to_le_bytes());
        buf[4..6].copy_from_slice(&2u16.to_le_bytes()); // MajorVersion = 2
        buf[6..8].copy_from_slice(&0u16.to_le_bytes());
        buf[8..16].copy_from_slice(&frn.to_le_bytes());
        buf[16..24].copy_from_slice(&parent_frn.to_le_bytes());
        buf[24..32].copy_from_slice(&100i64.to_le_bytes()); // Usn
                                                            // FILETIME for 2026-12-30 12:00:00 UTC (1798632000)
        let ft = (1_798_632_000u64 + WINDOWS_TO_UNIX_EPOCH_SECS) * 10_000_000;
        buf[32..40].copy_from_slice(&(ft as i64).to_le_bytes());
        buf[40..44].copy_from_slice(&reason.to_le_bytes());
        buf[52..56].copy_from_slice(&attrs.to_le_bytes());
        buf[56..58].copy_from_slice(&(name_bytes as u16).to_le_bytes());
        buf[58..60].copy_from_slice(&(name_offset as u16).to_le_bytes());

        for (i, u) in utf16.iter().enumerate() {
            let off = name_offset + i * 2;
            buf[off..off + 2].copy_from_slice(&u.to_le_bytes());
        }
        buf
    }

    #[test]
    fn parses_raw_usn_v2_records_and_coalesces_deltas() {
        let mut stream = Vec::new();
        stream.extend(build_synthetic_v2_record(
            100,
            5,
            USN_REASON_FILE_CREATE,
            0,
            "draft.rs",
        ));
        stream.extend(build_synthetic_v2_record(
            100,
            5,
            USN_REASON_RENAME_OLD_NAME,
            0,
            "draft.rs",
        ));
        stream.extend(build_synthetic_v2_record(
            100,
            5,
            USN_REASON_RENAME_NEW_NAME | USN_REASON_CLOSE,
            0,
            "final.rs",
        ));
        stream.extend(build_synthetic_v2_record(
            200,
            5,
            USN_REASON_FILE_CREATE,
            0,
            "tmp.log",
        ));
        stream.extend(build_synthetic_v2_record(
            200,
            5,
            USN_REASON_FILE_DELETE | USN_REASON_CLOSE,
            0,
            "tmp.log",
        ));

        let parsed = parse_usn_records_slice(&stream, 1);
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[0].record.modified_secs, 1_798_632_000);

        let deltas = coalesce_usn_events(&parsed);
        assert_eq!(deltas.len(), 2);
        assert_eq!(deltas[0].kind, UsnDeltaKind::Upsert);
        assert_eq!(deltas[0].record.frn, 100);
        assert_eq!(deltas[0].record.name, "final.rs");
        assert_eq!(deltas[1].kind, UsnDeltaKind::Delete);
        assert_eq!(deltas[1].record.frn, 200);
    }
}
