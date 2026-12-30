use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use windows_sys::Win32::Foundation::{NO_ERROR, WIN32_ERROR};
use windows_sys::Win32::System::Services::{
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
    SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP, SERVICE_CONTROL_INTERROGATE,
    SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_RUNNING, SERVICE_STATUS,
    SERVICE_STATUS_HANDLE, SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_TABLE_ENTRYW,
    SERVICE_WIN32_OWN_PROCESS,
};

use crate::pipe_server::{run_pipe_server, wake_pipe_listener};

pub const SERVICE_NAME: &str = "NasusFindNtfs";
pub const SERVICE_DISPLAY_NAME: &str = "nasus-find NTFS Index Service";

static STOP_FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();
static STATUS_HANDLE: OnceLock<usize> = OnceLock::new();

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn report_status(state: u32, exit_code: u32) {
    let Some(&raw_handle) = STATUS_HANDLE.get() else {
        return;
    };
    let handle = raw_handle as SERVICE_STATUS_HANDLE;
    let controls = if state == SERVICE_RUNNING {
        SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN
    } else {
        0
    };
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: controls,
        dwWin32ExitCode: exit_code,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: 2_000,
    };
    unsafe {
        let _ = SetServiceStatus(handle, &status);
    }
}

unsafe extern "system" fn service_ctrl_handler(
    control: u32,
    _event_type: u32,
    _event_data: *mut core::ffi::c_void,
    _context: *mut core::ffi::c_void,
) -> WIN32_ERROR {
    match control {
        SERVICE_CONTROL_STOP | SERVICE_CONTROL_SHUTDOWN => {
            report_status(SERVICE_STOP_PENDING, NO_ERROR);
            if let Some(flag) = STOP_FLAG.get() {
                flag.store(true, Ordering::SeqCst);
            }
            wake_pipe_listener();
            NO_ERROR
        }
        SERVICE_CONTROL_INTERROGATE => NO_ERROR,
        _ => NO_ERROR,
    }
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut *mut u16) {
    let wide_name = to_wide_null(SERVICE_NAME);
    let handle = RegisterServiceCtrlHandlerExW(
        wide_name.as_ptr(),
        Some(service_ctrl_handler),
        null_mut(),
    );
    if handle.is_null() {
        return;
    }
    let _ = STATUS_HANDLE.set(handle as usize);
    let stop = STOP_FLAG
        .get_or_init(|| Arc::new(AtomicBool::new(false)))
        .clone();

    report_status(SERVICE_RUNNING, NO_ERROR);
    let exit_code = match run_pipe_server(stop) {
        Ok(()) => NO_ERROR,
        Err(e) => e.raw_os_error().unwrap_or(1) as u32,
    };
    report_status(SERVICE_STOPPED, exit_code);
}

pub fn run_windows_service() -> Result<(), String> {
    let mut name_wide = to_wide_null(SERVICE_NAME);
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: name_wide.as_mut_ptr(),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: null_mut(),
            lpServiceProc: None,
        },
    ];
    let ok = unsafe { StartServiceCtrlDispatcherW(table.as_ptr()) };
    if ok == 0 {
        let _ = null::<u16>();
        return Err("StartServiceCtrlDispatcherW 失败（请通过 Windows 服务管理器启动，或使用 --console 调试运行）".to_string());
    }
    Ok(())
}
