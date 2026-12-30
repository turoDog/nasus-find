use std::fs::{File, OpenOptions};
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use nasus_find_core::{
    read_frame, scan_default_ai_sessions, write_frame, AppConfig, NtfsSnapshotIngestor,
    PipeMessage, SearchEngine, PIPE_NAME,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

const ERROR_PIPE_BUSY: i32 = 231;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NtfsServiceSnapshot {
    pub connected: bool,
    pub service_version: Option<String>,
    pub volumes: Vec<String>,
    pub binary_found: bool,
    pub message: String,
}

fn open_pipe_with_retry() -> io::Result<File> {
    let mut last_err = None;
    for attempt in 0..3 {
        match OpenOptions::new().read(true).write(true).open(PIPE_NAME) {
            Ok(file) => return Ok(file),
            Err(err) => {
                if err.raw_os_error() == Some(ERROR_PIPE_BUSY) && attempt < 2 {
                    std::thread::sleep(Duration::from_millis(50));
                    last_err = Some(err);
                    continue;
                }
                return Err(err);
            }
        }
    }
    Err(last_err.unwrap_or_else(|| io::Error::new(io::ErrorKind::NotFound, "pipe unavailable")))
}

pub fn locate_service_binary() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("nasus-find-ntfs.exe");
            if sibling.exists() {
                return Some(sibling);
            }
        }
    }
    for rel in [
        r"target\release\nasus-find-ntfs.exe",
        r"target\debug\nasus-find-ntfs.exe",
    ] {
        let p = PathBuf::from(rel);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn probe_ntfs_service() -> NtfsServiceSnapshot {
    let binary_found = locate_service_binary().is_some();
    let Ok(mut pipe) = open_pipe_with_retry() else {
        return NtfsServiceSnapshot {
            connected: false,
            service_version: None,
            volumes: Vec::new(),
            binary_found,
            message: "NTFS 全盘服务未运行（当前自动使用零 UAC 工作区模式）".to_string(),
        };
    };

    if write_frame(&mut pipe, &PipeMessage::GetStatus).is_err() {
        return NtfsServiceSnapshot {
            connected: false,
            service_version: None,
            volumes: Vec::new(),
            binary_found,
            message: "无法向 NTFS 服务发送状态请求".to_string(),
        };
    }

    match read_frame(&mut pipe) {
        Ok(PipeMessage::Status(st)) => {
            let volumes: Vec<String> = st
                .volumes
                .iter()
                .map(|v| format!("{}:", v.drive_letter))
                .collect();
            let vol_label = if volumes.is_empty() {
                "未发现固定 NTFS 卷".to_string()
            } else {
                format!("已就绪（{}）", volumes.join(" / "))
            };
            NtfsServiceSnapshot {
                connected: true,
                service_version: Some(st.service_version),
                volumes,
                binary_found,
                message: vol_label,
            }
        }
        _ => NtfsServiceSnapshot {
            connected: false,
            service_version: None,
            volumes: Vec::new(),
            binary_found,
            message: "NTFS 服务响应异常".to_string(),
        },
    }
}

/// Trigger single explicit UAC elevation for installing & starting the independent NTFS service.
pub fn install_ntfs_service_elevated() -> Result<String, String> {
    let Some(exe) = locate_service_binary() else {
        return Err(
            "未找到独立服务程序 nasus-find-ntfs.exe，请先执行 cargo build -p nasus-find-ntfs --release"
                .to_string(),
        );
    };
    let exe_str = exe.to_string_lossy().replace('\'', "''");
    let script = format!(
        "Start-Process -FilePath '{}' -ArgumentList '--install' -Verb RunAs -Wait",
        exe_str
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]);
    let status = crate::platform::hide_console(&mut cmd)
        .status()
        .map_err(|e| format!("拉起提权安装失败：{e}"))?;

    if !status.success() {
        return Err("安装被取消或未授予管理员权限".to_string());
    }
    Ok("已完成 NTFS 服务安装请求，正在检测连接状态...".to_string())
}

/// Attempt to stream full-disk NTFS snapshot + live USN deltas from `nasus-find-ntfs`.
/// Returns `Ok(())` when connected and streaming (until `stop` is triggered or pipe closes),
/// or `Err(reason)` when the service is offline/errored so caller can gracefully fall back.
pub fn run_ntfs_subscription_blocking(
    app: &AppHandle,
    engine: &Arc<RwLock<SearchEngine>>,
    config: &AppConfig,
    max_ai_sessions: usize,
    stop: &Arc<AtomicBool>,
) -> Result<(), String> {
    let started = Instant::now();
    let mut pipe = open_pipe_with_retry().map_err(|e| format!("NTFS 服务离线：{e}"))?;

    write_frame(
        &mut pipe,
        &PipeMessage::Subscribe {
            volumes: config.full_disk_volumes.clone(),
        },
    )
    .map_err(|e| format!("发送订阅请求失败：{e}"))?;

    let expected_volumes = match read_frame(&mut pipe) {
        Ok(PipeMessage::Status(st)) => st.volumes.len(),
        Ok(PipeMessage::Error { message }) => return Err(message),
        Ok(_) => return Err("NTFS 服务握手帧异常".to_string()),
        Err(e) => return Err(format!("读取 NTFS 服务握手失败：{e}")),
    };

    let mut ingestor = NtfsSnapshotIngestor::new();
    let mut finished_volumes = 0usize;

    while finished_volumes < expected_volumes {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match read_frame(&mut pipe) {
            Ok(PipeMessage::SnapshotBegin(vol)) => {
                ingestor.begin_volume(vol);
            }
            Ok(PipeMessage::SnapshotBatch(batch)) => {
                ingestor.push_batch(batch);
            }
            Ok(PipeMessage::SnapshotEnd { .. }) => {
                finished_volumes += 1;
            }
            Ok(PipeMessage::Error { message }) => return Err(message),
            Ok(_) => {}
            Err(e) => return Err(format!("读取全盘快照中断：{e}")),
        }
    }

    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }

    let files = ingestor.build_index();
    let sessions = if config.enable_ai_sessions {
        scan_default_ai_sessions(max_ai_sessions)
    } else {
        Vec::new()
    };
    let elapsed_ms = started.elapsed().as_millis() as u64;

    if let Ok(mut guard) = engine.write() {
        guard.set_full_disk_mode(true);
        guard.set_ntfs_connected(true);
        guard.replace_compact_index(files, sessions, config.scan_roots.clone(), elapsed_ms);
    }
    let _ = app.emit("index-updated", ());

    // Stream live 200ms coalesced USN deltas until cancelled or service disconnects.
    let mut last_emit = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        match read_frame(&mut pipe) {
            Ok(PipeMessage::UsnDeltaBatch(deltas)) => {
                if !deltas.is_empty() {
                    let applied = engine
                        .write()
                        .map(|mut g| g.apply_usn_deltas(&deltas))
                        .unwrap_or(0);
                    if applied > 0 && last_emit.elapsed() >= Duration::from_millis(350) {
                        last_emit = Instant::now();
                        let _ = app.emit("index-updated", ());
                    }
                }
            }
            Ok(PipeMessage::JournalReset { .. }) => {
                return Err("USN Journal 已重置，需要重新全量同步".to_string());
            }
            Ok(PipeMessage::Error { message }) => return Err(message),
            Ok(_) => {}
            Err(_) => break,
        }
    }

    if let Ok(mut guard) = engine.write() {
        guard.set_ntfs_connected(false);
    }
    Ok(())
}
