use std::io::{self, Read, Write};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use nasus_find_core::{
    read_frame, write_frame, PipeMessage, ServiceStatus, VolumeInfo, PIPE_NAME, PROTOCOL_VERSION,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, LocalFree, ERROR_BROKEN_PIPE, ERROR_NO_DATA, ERROR_PIPE_CONNECTED,
    HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_sys::Win32::Storage::FileSystem::{
    FlushFileBuffers, ReadFile, WriteFile, PIPE_ACCESS_DUPLEX,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

use crate::ntfs::{
    enumerate_fixed_ntfs_volumes, poll_usn_journal_once, query_usn_journal, scan_volume_mft,
    DiscoveredVolume, UsnPollOutcome,
};

/// SDDL granting SYSTEM + Administrators full control and local Authenticated Users read/write.
/// Explicitly excludes Everyone and Anonymous; paired with `PIPE_REJECT_REMOTE_CLIENTS`.
const PIPE_SDDL: &str = "D:(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;AU)";
const PIPE_BUFFER_BYTES: u32 = 256 * 1024;
const USN_POLL_INTERVAL: Duration = Duration::from_millis(200);

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct PipeStream {
    handle: HANDLE,
}

// Win32 Named Pipe HANDLEs are owned exclusively by one PipeStream instance and safe to move across threads.
unsafe impl Send for PipeStream {}

impl PipeStream {
    fn new(handle: HANDLE) -> Self {
        Self { handle }
    }
}

impl Drop for PipeStream {
    fn drop(&mut self) {
        if !self.handle.is_null() && self.handle != INVALID_HANDLE_VALUE {
            unsafe {
                let _ = FlushFileBuffers(self.handle);
                let _ = DisconnectNamedPipe(self.handle);
                CloseHandle(self.handle);
            }
        }
    }
}

impl Read for PipeStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut bytes_read = 0u32;
        let to_read = buf.len().min(u32::MAX as usize) as u32;
        let ok = unsafe {
            ReadFile(
                self.handle,
                buf.as_mut_ptr(),
                to_read,
                &mut bytes_read,
                null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err == ERROR_BROKEN_PIPE || err == ERROR_NO_DATA {
                return Ok(0);
            }
            return Err(io::Error::from_raw_os_error(err as i32));
        }
        Ok(bytes_read as usize)
    }
}

impl Write for PipeStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut bytes_written = 0u32;
        let to_write = buf.len().min(u32::MAX as usize) as u32;
        let ok = unsafe {
            WriteFile(
                self.handle,
                buf.as_ptr(),
                to_write,
                &mut bytes_written,
                null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(io::Error::from_raw_os_error(err as i32));
        }
        Ok(bytes_written as usize)
    }

    fn flush(&mut self) -> io::Result<()> {
        let ok = unsafe { FlushFileBuffers(self.handle) };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_BROKEN_PIPE {
                return Err(io::Error::from_raw_os_error(err as i32));
            }
        }
        Ok(())
    }
}

fn create_secure_pipe_instance() -> io::Result<HANDLE> {
    let pipe_name = to_wide_null(PIPE_NAME);
    let sddl = to_wide_null(PIPE_SDDL);
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();

    let sd_ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            null_mut(),
        )
    };
    if sd_ok == 0 {
        return Err(io::Error::last_os_error());
    }

    let sa = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };

    let handle = unsafe {
        CreateNamedPipeW(
            pipe_name.as_ptr(),
            PIPE_ACCESS_DUPLEX,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            PIPE_BUFFER_BYTES,
            PIPE_BUFFER_BYTES,
            5_000,
            &sa,
        )
    };

    unsafe {
        if !sd.is_null() {
            LocalFree(sd);
        }
    }

    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }

    Ok(handle)
}

fn build_service_status() -> ServiceStatus {
    let discovered = enumerate_fixed_ntfs_volumes();
    let volumes = discovered
        .into_iter()
        .map(|v| {
            let (journal_id, next_usn) = query_usn_journal(v.drive_letter).unwrap_or((0, 0));
            VolumeInfo {
                volume_id: v.volume_id,
                drive_letter: v.drive_letter,
                root_frn: v.root_frn,
                journal_id,
                next_usn,
                entry_count: 0,
            }
        })
        .collect();

    ServiceStatus {
        protocol_version: PROTOCOL_VERSION,
        service_version: env!("CARGO_PKG_VERSION").to_string(),
        volumes,
        scanning: false,
    }
}

fn filter_requested_volumes(
    all: Vec<DiscoveredVolume>,
    requested: &[String],
) -> Vec<DiscoveredVolume> {
    if requested.is_empty() {
        return all;
    }
    all.into_iter()
        .filter(|v| {
            requested.iter().any(|req| {
                req.chars()
                    .next()
                    .map(|c| c.to_ascii_uppercase() == v.drive_letter)
                    .unwrap_or(false)
            })
        })
        .collect()
}

fn handle_client(mut stream: PipeStream, stop: Arc<AtomicBool>) {
    let Ok(msg) = read_frame(&mut stream) else {
        return;
    };

    match msg {
        PipeMessage::GetStatus => {
            let status = build_service_status();
            let _ = write_frame(&mut stream, &PipeMessage::Status(status));
        }
        PipeMessage::Subscribe { volumes: requested } => {
            let discovered = filter_requested_volumes(enumerate_fixed_ntfs_volumes(), &requested);
            let planned_volumes: Vec<VolumeInfo> = discovered
                .iter()
                .map(|v| VolumeInfo {
                    volume_id: v.volume_id,
                    drive_letter: v.drive_letter,
                    root_frn: v.root_frn,
                    journal_id: 0,
                    next_usn: 0,
                    entry_count: 0,
                })
                .collect();
            let announce = ServiceStatus {
                protocol_version: PROTOCOL_VERSION,
                service_version: env!("CARGO_PKG_VERSION").to_string(),
                volumes: planned_volumes,
                scanning: true,
            };
            if write_frame(&mut stream, &PipeMessage::Status(announce)).is_err() {
                return;
            }

            let mut active_vols: Vec<(DiscoveredVolume, u64, i64)> = Vec::new();

            for vol in discovered {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let (pre_journal, pre_usn) = query_usn_journal(vol.drive_letter).unwrap_or((0, 0));
                let begin_info = VolumeInfo {
                    volume_id: vol.volume_id,
                    drive_letter: vol.drive_letter,
                    root_frn: vol.root_frn,
                    journal_id: pre_journal,
                    next_usn: pre_usn,
                    entry_count: 0,
                };
                if write_frame(&mut stream, &PipeMessage::SnapshotBegin(begin_info)).is_err() {
                    return;
                }

                let scan_res = scan_volume_mft(&vol, |batch| {
                    write_frame(&mut stream, &PipeMessage::SnapshotBatch(batch))
                        .map_err(|e| format!("管道发送快照批次失败：{e}"))
                });

                match scan_res {
                    Ok(vol_info) => {
                        if write_frame(
                            &mut stream,
                            &PipeMessage::SnapshotEnd {
                                volume_id: vol_info.volume_id,
                                next_usn: vol_info.next_usn,
                                total_records: vol_info.entry_count,
                            },
                        )
                        .is_err()
                        {
                            return;
                        }
                        active_vols.push((vol, vol_info.journal_id, vol_info.next_usn));
                    }
                    Err(err) => {
                        let _ = write_frame(&mut stream, &PipeMessage::Error { message: err });
                        return;
                    }
                }
            }

            // Enter 200ms coalesced USN delta streaming loop until client disconnects or service stops.
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(USN_POLL_INTERVAL);
                if stop.load(Ordering::Relaxed) {
                    break;
                }

                for (vol, journal_id, next_usn) in &mut active_vols {
                    match poll_usn_journal_once(vol.drive_letter, vol.volume_id, *journal_id, *next_usn)
                    {
                        Ok(UsnPollOutcome::Deltas {
                            next_usn: updated_usn,
                            deltas,
                        }) => {
                            *next_usn = updated_usn;
                            if !deltas.is_empty()
                                && write_frame(&mut stream, &PipeMessage::UsnDeltaBatch(deltas))
                                    .is_err()
                            {
                                return;
                            }
                        }
                        Ok(UsnPollOutcome::JournalReset(reason)) => {
                            if write_frame(
                                &mut stream,
                                &PipeMessage::JournalReset {
                                    volume_id: vol.volume_id,
                                    reason,
                                },
                            )
                            .is_err()
                            {
                                return;
                            }
                            return;
                        }
                        Err(_) => {
                            // Transient read error; retry on next tick unless pipe dropped.
                        }
                    }
                }
            }
        }
        PipeMessage::RescanVolume { .. } => {
            let _ = write_frame(
                &mut stream,
                &PipeMessage::Error {
                    message: "请通过新的 Subscribe 连接触发卷重建".to_string(),
                },
            );
        }
        _ => {
            let _ = write_frame(
                &mut stream,
                &PipeMessage::Error {
                    message: "不支持的客户端请求帧".to_string(),
                },
            );
        }
    }
}

/// Main Named Pipe accept loop (runs in both `--console` and Windows Service mode).
pub fn run_pipe_server(stop: Arc<AtomicBool>) -> io::Result<()> {
    while !stop.load(Ordering::Relaxed) {
        let handle = create_secure_pipe_instance()?;
        let connected = unsafe { ConnectNamedPipe(handle, null_mut()) };
        let ok = connected != 0 || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;

        if !ok {
            unsafe {
                CloseHandle(handle);
            }
            if stop.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            continue;
        }

        if stop.load(Ordering::Relaxed) {
            unsafe {
                let _ = DisconnectNamedPipe(handle);
                CloseHandle(handle);
            }
            break;
        }

        let stream = PipeStream::new(handle);
        let client_stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            handle_client(stream, client_stop);
        });
    }

    Ok(())
}

/// Nudge a blocking `ConnectNamedPipe` call so the server loop exits cleanly on service stop.
pub fn wake_pipe_listener() {
    let _ = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(PIPE_NAME);
}
