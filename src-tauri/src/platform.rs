use std::path::{Path, PathBuf};
use std::process::Command;

use nasus_find_core::PreferredIde;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
pub fn hide_console(cmd: &mut Command) -> &mut Command {
    cmd.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(not(windows))]
pub fn hide_console(cmd: &mut Command) -> &mut Command {
    cmd
}

// ---------------------------------------------------------------------------
// Single-instance guard + wake signal (zero external crates via Win32 Mutex/Event)
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub struct SingleInstanceGuard {
    mutex_handle: usize,
    wake_event: usize,
}

#[cfg(windows)]
impl SingleInstanceGuard {
    pub fn acquire_or_wake_existing() -> Option<Self> {
        use std::ptr::null;
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
        use windows_sys::Win32::System::Threading::{
            CreateEventW, CreateMutexW, OpenEventW, SetEvent, EVENT_MODIFY_STATE,
        };

        let mutex_name: Vec<u16> = "Local\\nasus-find-single-instance-v1\0"
            .encode_utf16()
            .collect();
        let event_name: Vec<u16> = "Local\\nasus-find-wake-event-v1\0"
            .encode_utf16()
            .collect();

        let mutex = unsafe { CreateMutexW(null(), 1, mutex_name.as_ptr()) };
        if mutex.is_null() {
            // If mutex creation unexpectedly failed, allow app to launch normally.
            return Some(Self {
                mutex_handle: 0,
                wake_event: 0,
            });
        }

        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                CloseHandle(mutex);
                let ev = OpenEventW(EVENT_MODIFY_STATE, 0, event_name.as_ptr());
                if !ev.is_null() {
                    let _ = SetEvent(ev);
                    CloseHandle(ev);
                }
            }
            return None;
        }

        // Auto-reset event so each SetEvent wakes the primary listener once.
        let wake_event = unsafe { CreateEventW(null(), 0, 0, event_name.as_ptr()) };
        Some(Self {
            mutex_handle: mutex as usize,
            wake_event: wake_event as usize,
        })
    }

    pub fn spawn_wake_listener<F>(&self, on_wake: F)
    where
        F: Fn() + Send + 'static,
    {
        if self.wake_event == 0 {
            return;
        }
        let raw_ev = self.wake_event;
        std::thread::spawn(move || {
            use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
            use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};

            let handle = raw_ev as HANDLE;
            loop {
                let wait = unsafe { WaitForSingleObject(handle, INFINITE) };
                if wait == WAIT_OBJECT_0 {
                    on_wake();
                } else {
                    break;
                }
            }
        });
    }
}

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        unsafe {
            if self.wake_event != 0 {
                CloseHandle(self.wake_event as HANDLE);
            }
            if self.mutex_handle != 0 {
                CloseHandle(self.mutex_handle as HANDLE);
            }
        }
    }
}

#[cfg(not(windows))]
pub struct SingleInstanceGuard;

#[cfg(not(windows))]
impl SingleInstanceGuard {
    pub fn acquire_or_wake_existing() -> Option<Self> {
        Some(Self)
    }

    pub fn spawn_wake_listener<F>(&self, _on_wake: F)
    where
        F: Fn() + Send + 'static,
    {
    }
}

// ---------------------------------------------------------------------------
// Real executable detection for IDEs (never falsely reports success via cmd /C)
// ---------------------------------------------------------------------------

fn find_in_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn find_ide_binary(ide: PreferredIde) -> Option<(&'static str, PathBuf)> {
    let local_app = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);

    match ide {
        PreferredIde::Cursor => {
            if let Some(p) = find_in_path(&["cursor.cmd", "cursor.exe", "Cursor.exe"]) {
                return Some(("Cursor", p));
            }
            if let Some(ref base) = local_app {
                for rel in [
                    r"Programs\cursor\Cursor.exe",
                    r"Programs\cursor\resources\app\bin\cursor.cmd",
                ] {
                    let c = base.join(rel);
                    if c.is_file() {
                        return Some(("Cursor", c));
                    }
                }
            }
            None
        }
        PreferredIde::Vscode => {
            if let Some(p) = find_in_path(&["code.cmd", "code.exe", "Code.exe"]) {
                return Some(("VS Code", p));
            }
            if let Some(ref base) = local_app {
                let c = base.join(r"Programs\Microsoft VS Code\Code.exe");
                if c.is_file() {
                    return Some(("VS Code", c));
                }
            }
            if let Some(ref pf) = program_files {
                let c = pf.join(r"Microsoft VS Code\Code.exe");
                if c.is_file() {
                    return Some(("VS Code", c));
                }
            }
            None
        }
        PreferredIde::Idea => {
            if let Some(p) = find_in_path(&["idea64.exe", "idea.cmd", "idea.bat"]) {
                return Some(("IntelliJ IDEA", p));
            }
            if let Some(ref base) = local_app {
                let tb = base.join(r"JetBrains\Toolbox\scripts\idea.cmd");
                if tb.is_file() {
                    return Some(("IntelliJ IDEA", tb));
                }
                let jb_programs = base.join("Programs");
                if let Ok(entries) = std::fs::read_dir(&jb_programs) {
                    for ent in entries.flatten() {
                        let name = ent.file_name().to_string_lossy().to_lowercase();
                        if name.contains("intellij") || name.contains("idea") {
                            let exe = ent.path().join("bin").join("idea64.exe");
                            if exe.is_file() {
                                return Some(("IntelliJ IDEA", exe));
                            }
                        }
                    }
                }
            }
            None
        }
        PreferredIde::Auto => None,
    }
}

fn spawn_ide_binary(bin: &Path, target: &str) -> std::io::Result<()> {
    let ext = bin
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "cmd" || ext == "bat" {
        let mut cmd = Command::new("cmd.exe");
        cmd.args(["/C", &bin.to_string_lossy(), target]);
        hide_console(&mut cmd).spawn().map(|_| ())
    } else {
        Command::new(bin).arg(target).spawn().map(|_| ())
    }
}

pub fn open_in_preferred_ide(
    path: &str,
    target_dir: &Path,
    preferred: PreferredIde,
) -> Result<String, String> {
    let order: Vec<PreferredIde> = match preferred {
        PreferredIde::Auto => vec![PreferredIde::Cursor, PreferredIde::Vscode, PreferredIde::Idea],
        PreferredIde::Cursor => vec![PreferredIde::Cursor, PreferredIde::Vscode, PreferredIde::Idea],
        PreferredIde::Vscode => vec![PreferredIde::Vscode, PreferredIde::Cursor, PreferredIde::Idea],
        PreferredIde::Idea => vec![PreferredIde::Idea, PreferredIde::Cursor, PreferredIde::Vscode],
    };

    for candidate in order {
        if let Some((label, bin)) = find_ide_binary(candidate) {
            if spawn_ide_binary(&bin, path).is_ok() {
                return Ok(format!("已通过 {label} 打开"));
            }
        }
    }

    let dir_str = target_dir.to_string_lossy().into_owned();
    Command::new("explorer.exe")
        .arg(&dir_str)
        .spawn()
        .map_err(|e| format!("未检测到 IDE，回退打开目录失败：{e}"))?;
    Ok("未检测到 Cursor / VS Code / IDEA，已打开所在目录".to_string())
}

pub fn open_with_system_default(path: &str) -> Result<String, String> {
    let mut cmd = Command::new("cmd.exe");
    cmd.args(["/C", "start", "", path]);
    hide_console(&mut cmd)
        .spawn()
        .map_err(|e| format!("打开目标失败：{e}"))?;
    Ok("已使用系统默认程序打开".to_string())
}

pub fn open_terminal_at(target_dir: &Path) -> Result<String, String> {
    let dir_str = target_dir.to_string_lossy().into_owned();
    if find_in_path(&["wt.exe"]).is_some()
        && Command::new("wt.exe").args(["-d", &dir_str]).spawn().is_ok()
    {
        return Ok("已在 Windows Terminal 打开目录".to_string());
    }
    Command::new("powershell.exe")
        .args([
            "-NoExit",
            "-Command",
            &format!("Set-Location -LiteralPath '{}'", dir_str.replace('\'', "''")),
        ])
        .spawn()
        .map_err(|e| format!("启动终端失败：{e}"))?;
    Ok("已在 PowerShell 打开目录".to_string())
}

pub fn open_folder_picker_dialog() -> Result<Option<String>, String> {
    let script = concat!(
        "Add-Type -AssemblyName System.Windows.Forms; ",
        "$dlg = New-Object System.Windows.Forms.FolderBrowserDialog; ",
        "$dlg.Description = '选择要加入 nasus-find 索引的目录'; ",
        "$dlg.ShowNewFolderButton = $false; ",
        "if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { ",
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ",
        "Write-Output $dlg.SelectedPath }"
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", script]);
    let output = hide_console(&mut cmd)
        .output()
        .map_err(|e| format!("打开目录选择框失败：{e}"))?;

    let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if selected.is_empty() {
        Ok(None)
    } else {
        Ok(Some(selected))
    }
}

/// Sync HKCU Run key for zero-UAC Windows login autostart (only invoked on explicit user toggle).
pub fn set_windows_launch_at_startup(enabled: bool) -> Result<(), String> {
    const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "nasus-find";

    if enabled {
        let exe = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径：{e}"))?;
        let quoted = format!("\"{}\"", exe.display());
        let mut cmd = Command::new("reg.exe");
        cmd.args([
            "add",
            RUN_KEY,
            "/v",
            VALUE_NAME,
            "/t",
            "REG_SZ",
            "/d",
            &quoted,
            "/f",
        ]);
        let out = hide_console(&mut cmd)
            .output()
            .map_err(|e| format!("写入开机自启配置失败：{e}"))?;
        if !out.status.success() {
            return Err("设置开机自启失败，请检查当前用户注册表权限".to_string());
        }
    } else {
        let mut cmd = Command::new("reg.exe");
        cmd.args(["delete", RUN_KEY, "/v", VALUE_NAME, "/f"]);
        let _ = hide_console(&mut cmd).output();
    }
    Ok(())
}
