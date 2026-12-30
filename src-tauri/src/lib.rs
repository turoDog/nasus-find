use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Instant;

use nasus_find_core::{
    dedup_root_strings, default_config_dir, detect_session_tool, load_config, load_frecency,
    normalize_root_key, read_preview, read_session_preview, save_config, save_frecency,
    scan_default_ai_sessions, scan_roots, AppConfig, EngineStats, ItemKind, PreviewPayload,
    SearchEngine, SearchResponse, DEFAULT_PREVIEW_BYTES, DEFAULT_RESULT_LIMIT,
};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const MAX_INDEXED_ENTRIES: usize = 120_000;
const MAX_AI_SESSIONS: usize = 2_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsSnapshot {
    config: AppConfig,
    config_dir: String,
    frecency_count: usize,
}

struct AppState {
    engine: Arc<RwLock<SearchEngine>>,
    config: Arc<RwLock<AppConfig>>,
    config_dir: PathBuf,
    watcher: Mutex<Option<RecommendedWatcher>>,
    active_shortcut: RwLock<String>,
}

fn strip_verbatim_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

fn toggle_overlay(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let is_visible = window.is_visible().unwrap_or(false);
        if is_visible {
            let _ = window.hide();
        } else {
            let _ = window.center();
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
            let _ = app.emit("overlay-shown", ());
        }
    }
}

fn start_background_indexing(
    app: AppHandle,
    engine: Arc<RwLock<SearchEngine>>,
    config: AppConfig,
) {
    if let Ok(mut guard) = engine.write() {
        guard.set_indexing(true);
    }

    std::thread::spawn(move || {
        let started = Instant::now();
        let roots: Vec<PathBuf> = config.scan_roots.iter().map(PathBuf::from).collect();
        let mut entries = scan_roots(&roots, MAX_INDEXED_ENTRIES);
        if config.enable_ai_sessions {
            let sessions = scan_default_ai_sessions(MAX_AI_SESSIONS);
            entries.extend(sessions);
        }
        let elapsed_ms = started.elapsed().as_millis() as u64;

        if let Ok(mut guard) = engine.write() {
            guard.replace_entries(entries, config.scan_roots, elapsed_ms);
        }

        let _ = app.emit("index-updated", ());
    });
}

fn attach_watcher(
    engine: Arc<RwLock<SearchEngine>>,
    roots: &[PathBuf],
) -> Option<RecommendedWatcher> {
    let engine_cb = Arc::clone(&engine);
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        let Ok(mut guard) = engine_cb.write() else {
            return;
        };

        match event.kind {
            EventKind::Remove(_) => {
                for p in &event.paths {
                    guard.remove_path(p);
                }
            }
            EventKind::Create(_) | EventKind::Modify(_) => {
                for p in &event.paths {
                    if p.exists() {
                        guard.upsert_path(p);
                    } else {
                        guard.remove_path(p);
                    }
                }
            }
            _ => {}
        }
    })
    .ok()?;

    for root in roots {
        if root.exists() {
            let _ = watcher.watch(root, RecursiveMode::Recursive);
        }
    }

    Some(watcher)
}

fn reload_watcher(state: &AppState, roots: &[String]) {
    let paths: Vec<PathBuf> = roots.iter().map(PathBuf::from).collect();
    let next = attach_watcher(Arc::clone(&state.engine), &paths);
    if let Ok(mut guard) = state.watcher.lock() {
        *guard = next;
    }
}

fn build_snapshot(state: &AppState) -> Result<SettingsSnapshot, String> {
    let config = state
        .config
        .read()
        .map_err(|_| "配置锁读取失败".to_string())?
        .clone();
    let frecency_count = state
        .engine
        .read()
        .map(|g| g.frecency_count())
        .unwrap_or(0);
    Ok(SettingsSnapshot {
        config,
        config_dir: strip_verbatim_prefix(&state.config_dir),
        frecency_count,
    })
}

fn persist_frecency_async(config_dir: PathBuf, engine: &Arc<RwLock<SearchEngine>>) {
    let snapshot = match engine.read() {
        Ok(guard) => guard.export_frecency(),
        Err(_) => return,
    };
    std::thread::spawn(move || {
        let _ = save_frecency(&config_dir, &snapshot);
    });
}

#[tauri::command]
fn search_items(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<SearchResponse, String> {
    let guard = state
        .engine
        .read()
        .map_err(|_| "索引锁读取失败".to_string())?;
    Ok(guard.search(&query, limit.unwrap_or(DEFAULT_RESULT_LIMIT)))
}

#[tauri::command]
fn get_preview(path: String, kind: Option<ItemKind>) -> PreviewPayload {
    let target = Path::new(&path);
    if kind == Some(ItemKind::AiSession) || detect_session_tool(target).is_some() {
        return read_session_preview(target);
    }
    read_preview(target, DEFAULT_PREVIEW_BYTES)
}

#[tauri::command]
fn get_engine_stats(state: State<'_, AppState>) -> Result<EngineStats, String> {
    let guard = state
        .engine
        .read()
        .map_err(|_| "索引锁读取失败".to_string())?;
    Ok(guard.stats())
}

#[tauri::command]
fn get_settings_snapshot(state: State<'_, AppState>) -> Result<SettingsSnapshot, String> {
    build_snapshot(&state)
}

#[tauri::command]
fn add_scan_root(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<SettingsSnapshot, String> {
    let cleaned = path.trim().trim_matches('"').trim();
    if cleaned.is_empty() {
        return Err("请输入有效的目录路径".to_string());
    }
    let target = PathBuf::from(cleaned);
    if !target.exists() {
        return Err("目录不存在，请检查路径是否正确".to_string());
    }
    if !target.is_dir() {
        return Err("所选路径不是文件夹目录".to_string());
    }
    let canonical_str = target
        .canonicalize()
        .map(|p| strip_verbatim_prefix(&p))
        .unwrap_or_else(|_| cleaned.to_string());

    let updated = {
        let mut guard = state
            .config
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        let new_key = normalize_root_key(&canonical_str);
        if guard
            .scan_roots
            .iter()
            .any(|r| normalize_root_key(r) == new_key)
        {
            return Err("该目录已在索引列表中".to_string());
        }
        guard.scan_roots.push(canonical_str);
        guard.scan_roots = dedup_root_strings(guard.scan_roots.clone());
        save_config(&state.config_dir, &guard)?;
        guard.clone()
    };

    reload_watcher(&state, &updated.scan_roots);
    start_background_indexing(app, Arc::clone(&state.engine), updated);
    build_snapshot(&state)
}

#[tauri::command]
fn remove_scan_root(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<SettingsSnapshot, String> {
    let target_key = normalize_root_key(&path);
    let updated = {
        let mut guard = state
            .config
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard
            .scan_roots
            .retain(|r| normalize_root_key(r) != target_key);
        save_config(&state.config_dir, &guard)?;
        guard.clone()
    };

    reload_watcher(&state, &updated.scan_roots);
    start_background_indexing(app, Arc::clone(&state.engine), updated);
    build_snapshot(&state)
}

#[tauri::command]
fn reset_scan_roots(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SettingsSnapshot, String> {
    let defaults = AppConfig::default().scan_roots;
    let updated = {
        let mut guard = state
            .config
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard.scan_roots = dedup_root_strings(defaults);
        save_config(&state.config_dir, &guard)?;
        guard.clone()
    };

    reload_watcher(&state, &updated.scan_roots);
    start_background_indexing(app, Arc::clone(&state.engine), updated);
    build_snapshot(&state)
}

#[tauri::command]
fn set_ai_sessions_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<SettingsSnapshot, String> {
    let updated = {
        let mut guard = state
            .config
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard.enable_ai_sessions = enabled;
        save_config(&state.config_dir, &guard)?;
        guard.clone()
    };

    start_background_indexing(app, Arc::clone(&state.engine), updated);
    build_snapshot(&state)
}

#[tauri::command]
fn clear_frecency_history(state: State<'_, AppState>) -> Result<SettingsSnapshot, String> {
    if let Ok(mut guard) = state.engine.write() {
        guard.clear_frecency();
    }
    save_frecency(&state.config_dir, &std::collections::HashMap::new())?;
    build_snapshot(&state)
}

#[tauri::command]
fn pick_directory() -> Result<Option<String>, String> {
    let script = concat!(
        "Add-Type -AssemblyName System.Windows.Forms; ",
        "$dlg = New-Object System.Windows.Forms.FolderBrowserDialog; ",
        "$dlg.Description = '选择要加入 nasus-find 索引的目录'; ",
        "$dlg.ShowNewFolderButton = $false; ",
        "if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { ",
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ",
        "Write-Output $dlg.SelectedPath }"
    );
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", script])
        .output()
        .map_err(|e| format!("打开目录选择框失败：{e}"))?;

    let selected = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if selected.is_empty() {
        Ok(None)
    } else {
        Ok(Some(selected))
    }
}

#[tauri::command]
fn get_active_shortcut(state: State<'_, AppState>) -> String {
    state
        .active_shortcut
        .read()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "Alt+Space".to_string())
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn rebuild_index(app: AppHandle, state: State<'_, AppState>) {
    if let Ok(cfg) = state.config.read() {
        start_background_indexing(app, Arc::clone(&state.engine), cfg.clone());
    }
}

#[tauri::command]
fn execute_action(
    state: State<'_, AppState>,
    path: String,
    action: String,
) -> Result<String, String> {
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Err("目标路径不存在，请刷新索引".to_string());
    }

    if let Ok(mut guard) = state.engine.write() {
        guard.record_open(&path);
    }
    persist_frecency_async(state.config_dir.clone(), &state.engine);

    let target_dir = if target.is_dir() {
        target.clone()
    } else {
        target
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| target.clone())
    };

    match action.as_str() {
        "open" => {
            Command::new("cmd")
                .args(["/C", "start", "", &path])
                .spawn()
                .map_err(|e| format!("打开目标失败：{e}"))?;
            Ok("已使用系统默认程序打开".to_string())
        }
        "reveal" => {
            let arg = format!("/select,{path}");
            Command::new("explorer.exe")
                .arg(arg)
                .spawn()
                .map_err(|e| format!("定位资源管理器失败：{e}"))?;
            Ok("已在资源管理器中定位".to_string())
        }
        "terminal" => {
            let dir_str = target_dir.to_string_lossy().into_owned();
            if Command::new("wt.exe").args(["-d", &dir_str]).spawn().is_ok() {
                Ok("已在 Windows Terminal 打开目录".to_string())
            } else {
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
        }
        "ide" => {
            let dir_str = target_dir.to_string_lossy().into_owned();
            let try_cursor = Command::new("cmd")
                .args(["/C", "cursor", &path])
                .spawn()
                .is_ok();
            if try_cursor {
                return Ok("已通过 Cursor 打开".to_string());
            }
            let try_code = Command::new("cmd")
                .args(["/C", "code", &path])
                .spawn()
                .is_ok();
            if try_code {
                return Ok("已通过 VS Code 打开".to_string());
            }
            Command::new("explorer.exe")
                .arg(&dir_str)
                .spawn()
                .map_err(|e| format!("未找到 Cursor/VS Code，回退打开目录失败：{e}"))?;
            Ok("未检测到 Cursor/VS Code，已打开所在目录".to_string())
        }
        "record_copy" => Ok("路径已复制".to_string()),
        _ => Err(format!("不支持的动作类型：{action}")),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config_dir = default_config_dir();
    let initial_config = load_config(&config_dir);
    let initial_frecency = load_frecency(&config_dir);

    let mut raw_engine = SearchEngine::new();
    raw_engine.load_frecency(initial_frecency);
    let engine = Arc::new(RwLock::new(raw_engine));

    let initial_roots: Vec<PathBuf> = initial_config
        .scan_roots
        .iter()
        .map(PathBuf::from)
        .collect();
    let watcher = attach_watcher(Arc::clone(&engine), &initial_roots);

    let app_state = AppState {
        engine: Arc::clone(&engine),
        config: Arc::new(RwLock::new(initial_config.clone())),
        config_dir,
        watcher: Mutex::new(watcher),
        active_shortcut: RwLock::new("Alt+Space".to_string()),
    };

    tauri::Builder::default()
        .manage(app_state)
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_overlay(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let handle = app.handle().clone();

            // Register global shortcut with automatic fallback if Alt+Space is occupied.
            let shortcuts = ["Alt+Space", "Ctrl+Shift+Space"];
            let mut bound = None;
            for sc in shortcuts {
                if handle.global_shortcut().register(sc).is_ok() {
                    bound = Some(sc.to_string());
                    break;
                }
            }
            if let Some(active) = bound {
                if let Ok(mut guard) = app.state::<AppState>().active_shortcut.write() {
                    *guard = active;
                }
            }

            // Build system tray icon & menu.
            let toggle_item =
                MenuItem::with_id(app, "toggle", "显示 / 隐藏搜索框", true, None::<&str>)?;
            let reindex_item =
                MenuItem::with_id(app, "reindex", "重新构建索引", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出 nasus-find", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&toggle_item, &reindex_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("nasus-find -- 极速开发者搜索工作台")
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle" => toggle_overlay(app),
                    "reindex" => {
                        let state = app.state::<AppState>();
                        let cfg_opt = state.config.read().ok().map(|g| g.clone());
                        if let Some(cfg) = cfg_opt {
                            start_background_indexing(
                                app.clone(),
                                Arc::clone(&state.engine),
                                cfg,
                            );
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_overlay(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _tray = tray_builder.build(app)?;

            // Trigger initial zero-UAC workspace & AI session indexing asynchronously.
            let state = app.state::<AppState>();
            start_background_indexing(handle, Arc::clone(&state.engine), initial_config);

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            search_items,
            get_preview,
            get_engine_stats,
            get_settings_snapshot,
            add_scan_root,
            remove_scan_root,
            reset_scan_roots,
            set_ai_sessions_enabled,
            clear_frecency_history,
            pick_directory,
            get_active_shortcut,
            hide_window,
            rebuild_index,
            execute_action,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run nasus-find");
}
