#[cfg(windows)]
mod ntfs;
#[cfg(windows)]
mod pipe_server;
#[cfg(windows)]
mod service;

#[cfg(windows)]
fn install_service() -> Result<(), String> {
    use std::process::Command;
    let exe = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径：{e}"))?;
    let bin_path = format!("\"{}\" --service", exe.display());

    // Stop and remove any previous registration cleanly before recreating.
    let _ = Command::new("sc.exe")
        .args(["stop", service::SERVICE_NAME])
        .output();
    let _ = Command::new("sc.exe")
        .args(["delete", service::SERVICE_NAME])
        .output();
    std::thread::sleep(std::time::Duration::from_millis(400));

    let create_out = Command::new("sc.exe")
        .args([
            "create",
            service::SERVICE_NAME,
            &format!("binPath= {bin_path}"),
            "start= auto",
            &format!("DisplayName= {}", service::SERVICE_DISPLAY_NAME),
        ])
        .output()
        .map_err(|e| format!("调用 sc.exe 创建服务失败：{e}"))?;
    if !create_out.status.success() {
        return Err(format!(
            "注册服务失败（需管理员权限）：{}",
            String::from_utf8_lossy(&create_out.stdout)
        ));
    }

    let _ = Command::new("sc.exe")
        .args([
            "description",
            service::SERVICE_NAME,
            "Read-only NTFS MFT and USN Journal indexing service for nasus-find.",
        ])
        .output();

    let start_out = Command::new("sc.exe")
        .args(["start", service::SERVICE_NAME])
        .output()
        .map_err(|e| format!("启动服务失败：{e}"))?;
    if !start_out.status.success() {
        return Err(format!(
            "服务已注册但启动失败：{}",
            String::from_utf8_lossy(&start_out.stdout)
        ));
    }

    println!("nasus-find NTFS 服务已安装并启动（{}）", service::SERVICE_NAME);
    Ok(())
}

#[cfg(windows)]
fn uninstall_service() -> Result<(), String> {
    use std::process::Command;
    let _ = Command::new("sc.exe")
        .args(["stop", service::SERVICE_NAME])
        .output();
    let del_out = Command::new("sc.exe")
        .args(["delete", service::SERVICE_NAME])
        .output()
        .map_err(|e| format!("调用 sc.exe 卸载服务失败：{e}"))?;
    if !del_out.status.success() {
        return Err(format!(
            "卸载服务失败（需管理员权限）：{}",
            String::from_utf8_lossy(&del_out.stdout)
        ));
    }
    println!("nasus-find NTFS 服务已卸载（{}）", service::SERVICE_NAME);
    Ok(())
}

#[cfg(windows)]
fn main() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;

    let arg = std::env::args().nth(1).unwrap_or_else(|| "--console".to_string());
    let res = match arg.as_str() {
        "--service" => service::run_windows_service(),
        "--console" => {
            println!("nasus-find-ntfs running in foreground console mode...");
            let stop = Arc::new(AtomicBool::new(false));
            pipe_server::run_pipe_server(stop).map_err(|e| format!("Named Pipe 服务异常：{e}"))
        }
        "--install" => install_service(),
        "--uninstall" => uninstall_service(),
        "--help" | "-h" => {
            println!("nasus-find-ntfs [--service | --console | --install | --uninstall]");
            Ok(())
        }
        other => Err(format!("未知参数：{other}")),
    };

    if let Err(err) = res {
        eprintln!("错误：{err}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("nasus-find-ntfs is only supported on Windows NTFS volumes.");
    std::process::exit(1);
}
