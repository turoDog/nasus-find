mod ntfs_client;
mod platform;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use nasus_find_core::{
    dedup_root_strings, default_config_dir, detect_session_tool, entry_from_path,
    is_supported_knowledge_file, load_config, load_frecency, normalize_root_key,
    path_has_skipped_dir, read_preview, read_session_preview_with_query, save_config,
    save_frecency, scan_default_ai_sessions, scan_roots_compact, AppConfig, EngineStats, FtsEngine,
    FtsQuerySpec, FtsSourceFilter, IndexMode, IndexedEntry, ItemKind, ParsedQuery, PreferredIde,
    PreviewPayload, SearchEngine, SearchResponse, DEFAULT_PREVIEW_BYTES, DEFAULT_RESULT_LIMIT,
};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use ntfs_client::{
    install_ntfs_service_elevated, probe_ntfs_service, run_ntfs_subscription_blocking,
    NtfsServiceSnapshot,
};
use platform::{
    open_folder_picker_dialog, open_in_preferred_ide, open_terminal_at, open_with_system_default,
    set_windows_launch_at_startup, SingleInstanceGuard,
};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const MAX_INDEXED_ENTRIES: usize = 120_000;
const MAX_AI_SESSIONS: usize = 2_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsSnapshot {
    config: AppConfig,
    config_dir: String,
    frecency_count: usize,
    ntfs_service: NtfsServiceSnapshot,
    fts_doc_count: usize,
    fts_index_dir: String,
    fts_index_bytes: u64,
    fts_indexing: bool,
}

struct AppState {
    engine: Arc<RwLock<SearchEngine>>,
    fts: Arc<RwLock<Option<Arc<FtsEngine>>>>,
    fts_indexing: Arc<AtomicBool>,
    fts_change_tx: Mutex<Option<Sender<PathBuf>>>,
    fts_watcher: Mutex<Option<RecommendedWatcher>>,
    config: Arc<RwLock<AppConfig>>,
    config_dir: PathBuf,
    workspace_change_tx: Mutex<Option<Sender<PathBuf>>>,
    watcher: Mutex<Option<RecommendedWatcher>>,
    ntfs_stop: Mutex<Arc<AtomicBool>>,
    active_shortcut: RwLock<String>,
    dialog_open: Arc<AtomicBool>,
    last_shown_ms: Arc<AtomicU64>,
    last_maximized: Arc<AtomicBool>,
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn strip_verbatim_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

fn sync_maximized_state(app: &AppHandle, window: &tauri::WebviewWindow) -> bool {
    let next = window.is_maximized().unwrap_or(false);
    let state = app.state::<AppState>();
    let prev = state.last_maximized.swap(next, Ordering::SeqCst);
    if prev != next {
        if !state.dialog_open.load(Ordering::Relaxed) {
            let _ = window.set_always_on_top(!next);
        }
        let _ = app.emit("window-maximized", next);
    }
    next
}

fn show_overlay(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let state = app.state::<AppState>();
        state
            .last_shown_ms
            .store(now_epoch_ms(), Ordering::SeqCst);
        let was_visible = window.is_visible().unwrap_or(false);
        let is_minimized = window.is_minimized().unwrap_or(false);
        let is_maximized = sync_maximized_state(app, &window);
        if is_minimized {
            let _ = window.unminimize();
        }
        if !was_visible && !is_maximized {
            let _ = window.center();
        }
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit("overlay-shown", ());
    }
}

fn hide_overlay(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    let _ = app.emit("overlay-hidden", ());
}

fn toggle_overlay(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let is_visible = window.is_visible().unwrap_or(false);
        let is_minimized = window.is_minimized().unwrap_or(false);
        if is_visible && !is_minimized {
            hide_overlay(app);
        } else {
            show_overlay(app);
        }
    }
}

fn toggle_overlay_for_hotkey(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let is_visible = window.is_visible().unwrap_or(false);
        let is_minimized = window.is_minimized().unwrap_or(false);
        let is_focused = window.is_focused().unwrap_or(false);
        if is_visible && !is_minimized && is_focused {
            hide_overlay(app);
        } else {
            show_overlay(app);
        }
    }
}

fn rotate_ntfs_stop_token(slot: &Mutex<Arc<AtomicBool>>) -> Arc<AtomicBool> {
    let next = Arc::new(AtomicBool::new(false));
    if let Ok(mut guard) = slot.lock() {
        guard.store(true, Ordering::SeqCst);
        *guard = Arc::clone(&next);
    }
    next
}

fn run_workspace_index(app: &AppHandle, engine: &Arc<RwLock<SearchEngine>>, config: &AppConfig) {
    let started = Instant::now();
    let roots: Vec<PathBuf> = config.scan_roots.iter().map(PathBuf::from).collect();
    let files = scan_roots_compact(&roots, MAX_INDEXED_ENTRIES);
    let sessions = if config.enable_ai_sessions {
        scan_default_ai_sessions(MAX_AI_SESSIONS)
    } else {
        Vec::new()
    };
    let elapsed_ms = started.elapsed().as_millis() as u64;

    if let Ok(mut guard) = engine.write() {
        guard.set_full_disk_mode(false);
        guard.set_ntfs_connected(false);
        guard.replace_compact_index(files, sessions, config.scan_roots.clone(), elapsed_ms);
    }

    let _ = app.emit("index-updated", ());
}

fn start_background_indexing(
    app: AppHandle,
    engine: Arc<RwLock<SearchEngine>>,
    config: AppConfig,
    stop_token: Arc<AtomicBool>,
) {
    if let Ok(mut guard) = engine.write() {
        guard.set_indexing(true);
    }

    std::thread::spawn(move || {
        if config.index_mode == IndexMode::FullDisk {
            if run_ntfs_subscription_blocking(&app, &engine, &config, MAX_AI_SESSIONS, &stop_token)
                .is_ok()
            {
                return;
            }
            if stop_token.load(Ordering::Relaxed) {
                return;
            }
        }
        run_workspace_index(&app, &engine, &config);
    });
}

fn start_background_fts_sync(
    app: AppHandle,
    fts_slot: Arc<RwLock<Option<Arc<FtsEngine>>>>,
    fts_indexing: Arc<AtomicBool>,
    config_dir: PathBuf,
    config: AppConfig,
    force_rebuild: bool,
) {
    if !config.enable_fts {
        fts_indexing.store(false, Ordering::SeqCst);
        let _ = app.emit("index-updated", ());
        return;
    }

    // Avoid overlapping full syncs; a follow-up request can be triggered manually if needed.
    if fts_indexing.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = app.emit("index-updated", ());

    std::thread::spawn(move || {
        let fts_dir = config_dir.join("fts-index");
        let existing = fts_slot.read().ok().and_then(|g| g.clone());
        let engine_opt = match existing {
            Some(eng) => Some(eng),
            None => match FtsEngine::open_or_create(&fts_dir) {
                Ok(eng) => {
                    let arc = Arc::new(eng);
                    if let Ok(mut w) = fts_slot.write() {
                        *w = Some(Arc::clone(&arc));
                    }
                    Some(arc)
                }
                Err(_) => None,
            },
        };

        if let Some(fts) = engine_opt {
            let roots: Vec<PathBuf> = config.knowledge_roots.iter().map(PathBuf::from).collect();
            let _ = fts.sync_default_sources(
                &roots,
                config.enable_ai_sessions,
                MAX_AI_SESSIONS,
                force_rebuild,
            );
        }

        fts_indexing.store(false, Ordering::SeqCst);
        let _ = app.emit("index-updated", ());
    });
}

fn attach_knowledge_watcher(tx: Sender<PathBuf>, roots: &[PathBuf]) -> Option<RecommendedWatcher> {
    if roots.is_empty() {
        return None;
    }
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        match event.kind {
            EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) => {
                for p in &event.paths {
                    if !p.exists() || is_supported_knowledge_file(p) {
                        let _ = tx.send(p.clone());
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

fn reload_knowledge_watcher(state: &AppState, config: &AppConfig) {
    let tx_opt = state.fts_change_tx.lock().ok().and_then(|g| g.clone());
    let next = if config.enable_fts {
        tx_opt.and_then(|tx| {
            let paths: Vec<PathBuf> = config.knowledge_roots.iter().map(PathBuf::from).collect();
            attach_knowledge_watcher(tx, &paths)
        })
    } else {
        None
    };
    if let Ok(mut guard) = state.fts_watcher.lock() {
        *guard = next;
    }
}

fn spawn_fts_debounce_worker(
    app: AppHandle,
    fts_slot: Arc<RwLock<Option<Arc<FtsEngine>>>>,
    config_slot: Arc<RwLock<AppConfig>>,
) -> Sender<PathBuf> {
    let (tx, rx) = mpsc::channel::<PathBuf>();
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut batch = vec![first];
            while let Ok(more) = rx.recv_timeout(Duration::from_millis(1200)) {
                batch.push(more);
                if batch.len() >= 256 {
                    break;
                }
            }
            let enabled = config_slot.read().map(|c| c.enable_fts).unwrap_or(false);
            if !enabled {
                continue;
            }
            let fts_opt = fts_slot.read().ok().and_then(|g| g.clone());
            if let Some(fts) = fts_opt {
                if let Ok(changed) = fts.apply_knowledge_paths(&batch) {
                    if changed > 0 {
                        let _ = app.emit("index-updated", ());
                    }
                }
            }
        }
    });
    tx
}

enum PendingFsChange {
    Upsert(Box<IndexedEntry>),
    Remove(PathBuf),
}

fn spawn_workspace_debounce_worker(
    app: AppHandle,
    engine: Arc<RwLock<SearchEngine>>,
) -> Sender<PathBuf> {
    let (tx, rx) = mpsc::channel::<PathBuf>();
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut raw_batch = vec![first];
            while let Ok(more) = rx.recv_timeout(Duration::from_millis(180)) {
                raw_batch.push(more);
                if raw_batch.len() >= 512 {
                    break;
                }
            }

            let mut seen = HashSet::with_capacity(raw_batch.len());
            let mut changes = Vec::with_capacity(raw_batch.len());

            // Perform all filesystem metadata reads outside the engine write lock.
            for p in raw_batch {
                if path_has_skipped_dir(&p) {
                    continue;
                }
                let key = normalize_root_key(&p.to_string_lossy());
                if !seen.insert(key) {
                    continue;
                }
                if p.exists() {
                    if let Some(entry) = entry_from_path(&p) {
                        changes.push(PendingFsChange::Upsert(Box::new(entry)));
                    } else {
                        changes.push(PendingFsChange::Remove(p));
                    }
                } else {
                    changes.push(PendingFsChange::Remove(p));
                }
            }

            if changes.is_empty() {
                continue;
            }

            if let Ok(mut guard) = engine.write() {
                for change in changes {
                    match change {
                        PendingFsChange::Upsert(entry) => guard.upsert_entry(*entry),
                        PendingFsChange::Remove(path) => guard.remove_path(&path),
                    }
                }
            }
            let _ = app.emit("index-updated", ());
        }
    });
    tx
}

fn attach_watcher(tx: Sender<PathBuf>, roots: &[PathBuf]) -> Option<RecommendedWatcher> {
    if roots.is_empty() {
        return None;
    }
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        match event.kind {
            EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_) => {
                for p in &event.paths {
                    if !path_has_skipped_dir(p) {
                        let _ = tx.send(p.clone());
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

fn reload_watcher(state: &AppState, config: &AppConfig) {
    let tx_opt = state
        .workspace_change_tx
        .lock()
        .ok()
        .and_then(|g| g.clone());
    let next = if config.index_mode == IndexMode::Workspace {
        tx_opt.and_then(|tx| {
            let paths: Vec<PathBuf> = config.scan_roots.iter().map(PathBuf::from).collect();
            attach_watcher(tx, &paths)
        })
    } else {
        None
    };
    if let Ok(mut guard) = state.watcher.lock() {
        *guard = next;
    }
}

fn build_snapshot_from_parts(
    config_slot: &Arc<RwLock<AppConfig>>,
    engine: &Arc<RwLock<SearchEngine>>,
    fts_slot: &Arc<RwLock<Option<Arc<FtsEngine>>>>,
    fts_indexing: &Arc<AtomicBool>,
    config_dir: &Path,
) -> Result<SettingsSnapshot, String> {
    let config = config_slot
        .read()
        .map_err(|_| "配置锁读取失败".to_string())?
        .clone();
    let frecency_count = engine.read().map(|g| g.frecency_count()).unwrap_or(0);
    let fts_index_dir = strip_verbatim_prefix(&config_dir.join("fts-index"));
    let (fts_doc_count, fts_index_bytes) = fts_slot
        .read()
        .ok()
        .and_then(|g| g.clone())
        .map(|fts| {
            let st = fts.stats();
            (st.doc_count, st.index_bytes)
        })
        .unwrap_or((0, 0));
    Ok(SettingsSnapshot {
        config,
        config_dir: strip_verbatim_prefix(config_dir),
        frecency_count,
        ntfs_service: probe_ntfs_service(),
        fts_doc_count,
        fts_index_dir,
        fts_index_bytes,
        fts_indexing: fts_indexing.load(Ordering::Relaxed),
    })
}

async fn build_snapshot_async(state: &AppState) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let engine = Arc::clone(&state.engine);
    let fts_slot = Arc::clone(&state.fts);
    let fts_indexing = Arc::clone(&state.fts_indexing);
    let config_dir = state.config_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        build_snapshot_from_parts(&config_slot, &engine, &fts_slot, &fts_indexing, &config_dir)
    })
    .await
    .map_err(|e| format!("读取设置快照任务失败：{e}"))?
}

fn persist_frecency_async(config_dir: PathBuf, engine: &Arc<RwLock<SearchEngine>>) {
    let snapshot = match engine.read() {
        Ok(guard) => guard.frecency_arc(),
        Err(_) => return,
    };
    std::thread::spawn(move || {
        let _ = save_frecency(&config_dir, &snapshot);
    });
}

#[tauri::command]
async fn search_items(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<SearchResponse, String> {
    let engine = Arc::clone(&state.engine);
    let fts_slot = Arc::clone(&state.fts);
    let config_slot = Arc::clone(&state.config);

    tauri::async_runtime::spawn_blocking(move || {
        let cap = limit.unwrap_or(DEFAULT_RESULT_LIMIT);
        let parsed = ParsedQuery::parse(&query);
        let fts_enabled = config_slot.read().map(|c| c.enable_fts).unwrap_or(true);

        // 1. Explicit full-text search mode (`fts:` / `content:` / `正文` tab)
        if parsed.fts.enabled {
            if !fts_enabled {
                return Ok(SearchResponse {
                    items: Vec::new(),
                    total_indexed: 0,
                    elapsed_us: 0,
                    active_filter: "fts:".to_string(),
                    query_warning: Some("全文正文检索已在设置中关闭".to_string()),
                });
            }
            let fts_opt = fts_slot.read().ok().and_then(|g| g.clone());
            let Some(fts) = fts_opt else {
                return Ok(SearchResponse {
                    items: Vec::new(),
                    total_indexed: 0,
                    elapsed_us: 0,
                    active_filter: "fts:".to_string(),
                    query_warning: Some("全文索引初始化中，请稍候...".to_string()),
                });
            };
            let frecency = engine.read().map(|g| g.frecency_arc()).unwrap_or_default();
            return Ok(fts.search(&parsed.fts, &frecency, cap));
        }

        // 2. Standard sub-millisecond compact memory search (reusing the already-parsed query)
        let (mut response, frecency) = {
            let guard = engine.read().map_err(|_| "索引锁读取失败".to_string())?;
            let resp = guard.search_parsed(&parsed, cap);
            let frec = if fts_enabled
                && parsed.active_filter == "ai:"
                && !parsed.fts.include_terms.is_empty()
            {
                Some(guard.frecency_arc())
            } else {
                None
            };
            (resp, frec)
        };

        // 3. Automatically enrich `ai:` queries with deep full-text AI transcript hits & snippets
        if let Some(frec) = frecency {
            if let Some(fts) = fts_slot.read().ok().and_then(|g| g.clone()) {
                let ai_spec = FtsQuerySpec {
                    enabled: true,
                    source: FtsSourceFilter::AiSession,
                    include_terms: parsed.fts.include_terms.clone(),
                    exclude_terms: parsed.fts.exclude_terms.clone(),
                    exts: Vec::new(),
                    path_filters: parsed.fts.path_filters.clone(),
                };
                let fts_resp = fts.search(&ai_spec, &frec, cap);
                if !fts_resp.items.is_empty() {
                    let mut seen: HashSet<String> = response
                        .items
                        .iter()
                        .map(|i| normalize_root_key(&i.path))
                        .collect();

                    // Attach snippet to already-matched AI sessions, or append deep-turn hits
                    for fts_item in fts_resp.items {
                        let key = normalize_root_key(&fts_item.path);
                        if let Some(existing) = response
                            .items
                            .iter_mut()
                            .find(|i| normalize_root_key(&i.path) == key)
                        {
                            if existing.snippet.is_none() && fts_item.snippet.is_some() {
                                existing.snippet = fts_item.snippet;
                            }
                        } else if seen.insert(key) {
                            response.items.push(fts_item);
                        }
                    }

                    response.items.sort_unstable_by(|a, b| {
                        b.score
                            .cmp(&a.score)
                            .then_with(|| b.modified_secs.cmp(&a.modified_secs))
                    });
                    response.items.truncate(cap);
                }
            }
        }

        Ok(response)
    })
    .await
    .map_err(|e| format!("检索任务执行失败：{e}"))?
}

#[tauri::command]
async fn get_preview(
    path: String,
    kind: Option<ItemKind>,
    query: Option<String>,
) -> Result<PreviewPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let target = Path::new(&path);
        if kind == Some(ItemKind::AiSession) || detect_session_tool(target).is_some() {
            return read_session_preview_with_query(target, query.as_deref());
        }
        read_preview(target, DEFAULT_PREVIEW_BYTES)
    })
    .await
    .map_err(|e| format!("预览读取任务失败：{e}"))
}

#[tauri::command]
async fn get_engine_stats(state: State<'_, AppState>) -> Result<EngineStats, String> {
    let engine = Arc::clone(&state.engine);
    let config_slot = Arc::clone(&state.config);
    let fts_slot = Arc::clone(&state.fts);
    let fts_indexing = Arc::clone(&state.fts_indexing);
    tauri::async_runtime::spawn_blocking(move || {
        let mut stats = engine
            .read()
            .map_err(|_| "索引锁读取失败".to_string())?
            .stats();
        stats.fts_enabled = config_slot.read().map(|c| c.enable_fts).unwrap_or(true);
        stats.fts_indexing = fts_indexing.load(Ordering::Relaxed);
        if let Some(fts) = fts_slot.read().ok().and_then(|g| g.clone()) {
            stats.fts_doc_count = fts.doc_count();
            stats.fts_last_indexed_ms = fts.last_indexed_ms();
        }
        Ok(stats)
    })
    .await
    .map_err(|e| format!("读取引擎状态失败：{e}"))?
}

#[tauri::command]
async fn get_settings_snapshot(state: State<'_, AppState>) -> Result<SettingsSnapshot, String> {
    build_snapshot_async(&state).await
}

#[tauri::command]
async fn add_scan_root(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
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

        let mut guard = config_slot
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
        save_config(&config_dir, &guard)?;
        Ok(guard.clone())
    })
    .await
    .map_err(|e| format!("保存索引目录失败：{e}"))??;

    reload_watcher(&state, &updated);
    let stop = rotate_ntfs_stop_token(&state.ntfs_stop);
    start_background_indexing(app, Arc::clone(&state.engine), updated, stop);
    build_snapshot_async(&state).await
}

#[tauri::command]
async fn remove_scan_root(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
        let target_key = normalize_root_key(&path);
        let mut guard = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard
            .scan_roots
            .retain(|r| normalize_root_key(r) != target_key);
        save_config(&config_dir, &guard)?;
        Ok::<AppConfig, String>(guard.clone())
    })
    .await
    .map_err(|e| format!("更新索引目录失败：{e}"))??;

    reload_watcher(&state, &updated);
    let stop = rotate_ntfs_stop_token(&state.ntfs_stop);
    start_background_indexing(app, Arc::clone(&state.engine), updated, stop);
    build_snapshot_async(&state).await
}

#[tauri::command]
async fn reset_scan_roots(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
        let defaults = AppConfig::default().scan_roots;
        let mut guard = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard.scan_roots = dedup_root_strings(defaults);
        save_config(&config_dir, &guard)?;
        Ok::<AppConfig, String>(guard.clone())
    })
    .await
    .map_err(|e| format!("重置索引目录失败：{e}"))??;

    reload_watcher(&state, &updated);
    let stop = rotate_ntfs_stop_token(&state.ntfs_stop);
    start_background_indexing(app, Arc::clone(&state.engine), updated, stop);
    build_snapshot_async(&state).await
}

#[tauri::command]
async fn set_ai_sessions_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard.enable_ai_sessions = enabled;
        save_config(&config_dir, &guard)?;
        Ok::<AppConfig, String>(guard.clone())
    })
    .await
    .map_err(|e| format!("保存配置失败：{e}"))??;

    let stop = rotate_ntfs_stop_token(&state.ntfs_stop);
    start_background_indexing(
        app.clone(),
        Arc::clone(&state.engine),
        updated.clone(),
        stop,
    );
    start_background_fts_sync(
        app,
        Arc::clone(&state.fts),
        Arc::clone(&state.fts_indexing),
        state.config_dir.clone(),
        updated,
        false,
    );
    build_snapshot_async(&state).await
}

#[tauri::command]
async fn set_fts_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard.enable_fts = enabled;
        save_config(&config_dir, &guard)?;
        Ok::<AppConfig, String>(guard.clone())
    })
    .await
    .map_err(|e| format!("保存配置失败：{e}"))??;

    reload_knowledge_watcher(&state, &updated);
    start_background_fts_sync(
        app,
        Arc::clone(&state.fts),
        Arc::clone(&state.fts_indexing),
        state.config_dir.clone(),
        updated,
        false,
    );
    build_snapshot_async(&state).await
}

#[tauri::command]
async fn add_knowledge_root(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
        let cleaned = path.trim().trim_matches('"').trim();
        if cleaned.is_empty() {
            return Err("请输入有效的知识库目录路径".to_string());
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

        let mut guard = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        let new_key = normalize_root_key(&canonical_str);
        if guard
            .knowledge_roots
            .iter()
            .any(|r| normalize_root_key(r) == new_key)
        {
            return Err("该目录已在知识库全文检索列表中".to_string());
        }
        guard.knowledge_roots.push(canonical_str);
        guard.knowledge_roots = dedup_root_strings(guard.knowledge_roots.clone());
        save_config(&config_dir, &guard)?;
        Ok(guard.clone())
    })
    .await
    .map_err(|e| format!("保存知识库目录失败：{e}"))??;

    reload_knowledge_watcher(&state, &updated);
    start_background_fts_sync(
        app,
        Arc::clone(&state.fts),
        Arc::clone(&state.fts_indexing),
        state.config_dir.clone(),
        updated,
        false,
    );
    build_snapshot_async(&state).await
}

#[tauri::command]
async fn remove_knowledge_root(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
        let target_key = normalize_root_key(&path);
        let mut guard = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard
            .knowledge_roots
            .retain(|r| normalize_root_key(r) != target_key);
        save_config(&config_dir, &guard)?;
        Ok::<AppConfig, String>(guard.clone())
    })
    .await
    .map_err(|e| format!("移除知识库目录失败：{e}"))??;

    reload_knowledge_watcher(&state, &updated);
    start_background_fts_sync(
        app,
        Arc::clone(&state.fts),
        Arc::clone(&state.fts_indexing),
        state.config_dir.clone(),
        updated,
        false,
    );
    build_snapshot_async(&state).await
}

#[tauri::command]
fn rebuild_fts_index(app: AppHandle, state: State<'_, AppState>) {
    if let Ok(cfg) = state.config.read() {
        start_background_fts_sync(
            app,
            Arc::clone(&state.fts),
            Arc::clone(&state.fts_indexing),
            state.config_dir.clone(),
            cfg.clone(),
            true,
        );
    }
}

#[tauri::command]
async fn set_index_mode(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: IndexMode,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || {
        let mut guard = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        guard.index_mode = mode;
        save_config(&config_dir, &guard)?;
        Ok::<AppConfig, String>(guard.clone())
    })
    .await
    .map_err(|e| format!("切换索引模式失败：{e}"))??;

    reload_watcher(&state, &updated);
    let stop = rotate_ntfs_stop_token(&state.ntfs_stop);
    start_background_indexing(app, Arc::clone(&state.engine), updated, stop);
    build_snapshot_async(&state).await
}

#[tauri::command]
async fn get_ntfs_service_status() -> Result<NtfsServiceSnapshot, String> {
    tauri::async_runtime::spawn_blocking(probe_ntfs_service)
        .await
        .map_err(|e| format!("检测 NTFS 服务失败：{e}"))
}

#[tauri::command]
async fn install_ntfs_service(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    state.dialog_open.store(true, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_always_on_top(false);
    }

    let result = tauri::async_runtime::spawn_blocking(install_ntfs_service_elevated)
        .await
        .map_err(|e| format!("安装 NTFS 服务任务失败：{e}"))?;

    state.last_shown_ms.store(now_epoch_ms(), Ordering::SeqCst);
    state.dialog_open.store(false, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_always_on_top(true);
        let _ = window.set_focus();
    }
    result
}

#[tauri::command]
async fn set_shortcut(
    app: AppHandle,
    state: State<'_, AppState>,
    shortcut: String,
) -> Result<SettingsSnapshot, String> {
    let next = shortcut.trim().to_string();
    if next.is_empty() {
        return Err("快捷键不能为空".to_string());
    }

    let prev = state
        .active_shortcut
        .read()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "Alt+Space".to_string());

    if !prev.eq_ignore_ascii_case(&next) {
        let gs = app.global_shortcut();
        let _ = gs.unregister(prev.as_str());
        if let Err(err) = gs.register(next.as_str()) {
            let _ = gs.register(prev.as_str());
            return Err(format!("无法注册快捷键 {next}（可能已被占用）：{err}"));
        }
        if let Ok(mut guard) = state.active_shortcut.write() {
            *guard = next.clone();
        }
    }

    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut cfg = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        cfg.shortcut = next;
        save_config(&config_dir, &cfg)
    })
    .await
    .map_err(|e| format!("保存快捷键失败：{e}"))??;

    build_snapshot_async(&state).await
}

#[tauri::command]
async fn set_preferred_ide(
    state: State<'_, AppState>,
    ide: PreferredIde,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut cfg = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        cfg.preferred_ide = ide;
        save_config(&config_dir, &cfg)
    })
    .await
    .map_err(|e| format!("保存默认 IDE 失败：{e}"))??;

    build_snapshot_async(&state).await
}

#[tauri::command]
async fn set_hide_on_blur(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut cfg = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        cfg.hide_on_blur = enabled;
        save_config(&config_dir, &cfg)
    })
    .await
    .map_err(|e| format!("保存配置失败：{e}"))??;

    build_snapshot_async(&state).await
}

#[tauri::command]
async fn set_launch_at_startup(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<SettingsSnapshot, String> {
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        set_windows_launch_at_startup(enabled)?;
        let mut cfg = config_slot
            .write()
            .map_err(|_| "配置锁写入失败".to_string())?;
        cfg.launch_at_startup = enabled;
        save_config(&config_dir, &cfg)
    })
    .await
    .map_err(|e| format!("设置开机启动失败：{e}"))??;

    build_snapshot_async(&state).await
}

#[tauri::command]
async fn clear_frecency_history(state: State<'_, AppState>) -> Result<SettingsSnapshot, String> {
    let engine = Arc::clone(&state.engine);
    let config_dir = state.config_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Ok(mut guard) = engine.write() {
            guard.clear_frecency();
        }
        save_frecency(&config_dir, &std::collections::HashMap::new())
    })
    .await
    .map_err(|e| format!("清空常用记录失败：{e}"))??;

    build_snapshot_async(&state).await
}

#[tauri::command]
async fn pick_directory(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    state.dialog_open.store(true, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_always_on_top(false);
    }

    let result = tauri::async_runtime::spawn_blocking(open_folder_picker_dialog)
        .await
        .map_err(|e| format!("目录选择器任务失败：{e}"))?;

    state.last_shown_ms.store(now_epoch_ms(), Ordering::SeqCst);
    state.dialog_open.store(false, Ordering::SeqCst);
    if let Some(window) = app.get_webview_window("main") {
        if !window.is_maximized().unwrap_or(false) {
            let _ = window.set_always_on_top(true);
        }
        let _ = window.set_focus();
    }
    result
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
    hide_overlay(&app);
}

#[tauri::command]
fn is_window_maximized(app: AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_maximized().ok())
        .unwrap_or(false)
}

#[tauri::command]
fn toggle_maximize(app: AppHandle) -> bool {
    if let Some(window) = app.get_webview_window("main") {
        let currently_maximized = window.is_maximized().unwrap_or(false);
        if currently_maximized {
            let _ = window.unmaximize();
        } else {
            let _ = window.set_always_on_top(false);
            let _ = window.maximize();
        }
        return sync_maximized_state(&app, &window);
    }
    false
}

#[tauri::command]
fn rebuild_index(app: AppHandle, state: State<'_, AppState>) {
    if let Ok(cfg) = state.config.read() {
        let stop = rotate_ntfs_stop_token(&state.ntfs_stop);
        start_background_indexing(app.clone(), Arc::clone(&state.engine), cfg.clone(), stop);
        start_background_fts_sync(
            app,
            Arc::clone(&state.fts),
            Arc::clone(&state.fts_indexing),
            state.config_dir.clone(),
            cfg.clone(),
            false,
        );
    }
}

#[tauri::command]
async fn execute_action(
    state: State<'_, AppState>,
    path: String,
    action: String,
) -> Result<String, String> {
    let engine = Arc::clone(&state.engine);
    let config_slot = Arc::clone(&state.config);
    let config_dir = state.config_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let target = PathBuf::from(&path);
        if !target.exists() {
            return Err("目标路径不存在，请刷新索引".to_string());
        }

        if let Ok(mut guard) = engine.write() {
            guard.record_open(&path);
        }
        persist_frecency_async(config_dir, &engine);

        let target_dir = if target.is_dir() {
            target.clone()
        } else {
            target
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| target.clone())
        };

        let preferred_ide = config_slot
            .read()
            .map(|g| g.preferred_ide)
            .unwrap_or(PreferredIde::Auto);

        match action.as_str() {
            "open" => open_with_system_default(&path),
            "reveal" => {
                let arg = format!("/select,{path}");
                Command::new("explorer.exe")
                    .arg(arg)
                    .spawn()
                    .map_err(|e| format!("定位资源管理器失败：{e}"))?;
                Ok("已在资源管理器中定位".to_string())
            }
            "terminal" => open_terminal_at(&target_dir),
            "ide" => open_in_preferred_ide(&path, &target_dir, preferred_ide),
            "record_copy" => Ok("路径已复制".to_string()),
            _ => Err(format!("不支持的动作类型：{action}")),
        }
    })
    .await
    .map_err(|e| format!("执行动作失败：{e}"))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Enforce single running desktop instance; if already running, wake it and exit cleanly.
    let Some(single_instance) = SingleInstanceGuard::acquire_or_wake_existing() else {
        return;
    };

    let config_dir = default_config_dir();
    let initial_config = load_config(&config_dir);
    let initial_frecency = load_frecency(&config_dir);

    let mut raw_engine = SearchEngine::new();
    raw_engine.load_frecency(initial_frecency);
    let engine = Arc::new(RwLock::new(raw_engine));

    let initial_shortcut = initial_config.shortcut.clone();
    let app_state = AppState {
        engine: Arc::clone(&engine),
        fts: Arc::new(RwLock::new(None)),
        fts_indexing: Arc::new(AtomicBool::new(false)),
        fts_change_tx: Mutex::new(None),
        fts_watcher: Mutex::new(None),
        config: Arc::new(RwLock::new(initial_config.clone())),
        config_dir,
        workspace_change_tx: Mutex::new(None),
        watcher: Mutex::new(None),
        ntfs_stop: Mutex::new(Arc::new(AtomicBool::new(false))),
        active_shortcut: RwLock::new(initial_shortcut.clone()),
        dialog_open: Arc::new(AtomicBool::new(false)),
        last_shown_ms: Arc::new(AtomicU64::new(now_epoch_ms())),
        last_maximized: Arc::new(AtomicBool::new(false)),
    };

    let single_instance = Arc::new(single_instance);
    let wake_guard = Arc::clone(&single_instance);

    tauri::Builder::default()
        .manage(app_state)
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_overlay_for_hotkey(app);
                    }
                })
                .build(),
        )
        .setup(move |app| {
            let handle = app.handle().clone();

            // Wake existing overlay whenever a duplicate launch attempts to start.
            let wake_handle = handle.clone();
            wake_guard.spawn_wake_listener(move || {
                show_overlay(&wake_handle);
            });

            // Auto-hide floating window on focus loss & sync maximized state on resize.
            if let Some(main_win) = app.get_webview_window("main") {
                let win_handle = handle.clone();
                let win_ref = main_win.clone();
                main_win.on_window_event(move |event| match event {
                    WindowEvent::Focused(false) => {
                        let state = win_handle.state::<AppState>();
                        let hide_enabled =
                            state.config.read().map(|g| g.hide_on_blur).unwrap_or(true);
                        let dialog_busy = state.dialog_open.load(Ordering::Relaxed);
                        let elapsed = now_epoch_ms()
                            .saturating_sub(state.last_shown_ms.load(Ordering::Relaxed));
                        if hide_enabled && !dialog_busy && elapsed > 240 {
                            let _ = win_ref.hide();
                            let _ = win_handle.emit("overlay-hidden", ());
                        }
                    }
                    WindowEvent::Resized(_) => {
                        let _ = sync_maximized_state(&win_handle, &win_ref);
                    }
                    _ => {}
                });
            }

            // Register configured global shortcut with automatic fallback if occupied.
            let mut candidates = vec![initial_shortcut.clone()];
            for fallback in ["Alt+Space", "Ctrl+Shift+Space"] {
                if !candidates.iter().any(|c| c.eq_ignore_ascii_case(fallback)) {
                    candidates.push(fallback.to_string());
                }
            }
            let mut bound = None;
            for sc in &candidates {
                if handle.global_shortcut().register(sc.as_str()).is_ok() {
                    bound = Some(sc.clone());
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
                            let stop = rotate_ntfs_stop_token(&state.ntfs_stop);
                            start_background_indexing(
                                app.clone(),
                                Arc::clone(&state.engine),
                                cfg.clone(),
                                stop,
                            );
                            start_background_fts_sync(
                                app.clone(),
                                Arc::clone(&state.fts),
                                Arc::clone(&state.fts_indexing),
                                state.config_dir.clone(),
                                cfg,
                                false,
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

            // Trigger initial workspace or NTFS full-disk indexing asynchronously.
            let state = app.state::<AppState>();
            let ws_tx = spawn_workspace_debounce_worker(handle.clone(), Arc::clone(&state.engine));
            if let Ok(mut guard) = state.workspace_change_tx.lock() {
                *guard = Some(ws_tx);
            }
            reload_watcher(&state, &initial_config);

            let stop = rotate_ntfs_stop_token(&state.ntfs_stop);
            start_background_indexing(
                handle.clone(),
                Arc::clone(&state.engine),
                initial_config.clone(),
                stop,
            );

            // Spawn debounced knowledge-root watcher worker + initial incremental FTS sync.
            let tx = spawn_fts_debounce_worker(
                handle.clone(),
                Arc::clone(&state.fts),
                Arc::clone(&state.config),
            );
            if let Ok(mut guard) = state.fts_change_tx.lock() {
                *guard = Some(tx);
            }
            reload_knowledge_watcher(&state, &initial_config);
            start_background_fts_sync(
                handle,
                Arc::clone(&state.fts),
                Arc::clone(&state.fts_indexing),
                state.config_dir.clone(),
                initial_config,
                false,
            );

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
            set_fts_enabled,
            add_knowledge_root,
            remove_knowledge_root,
            rebuild_fts_index,
            set_index_mode,
            get_ntfs_service_status,
            install_ntfs_service,
            set_shortcut,
            set_preferred_ide,
            set_hide_on_blur,
            set_launch_at_startup,
            clear_frecency_history,
            pick_directory,
            get_active_shortcut,
            hide_window,
            is_window_maximized,
            toggle_maximize,
            rebuild_index,
            execute_action,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run nasus-find");
}
