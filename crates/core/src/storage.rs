use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fs_scanner::default_scan_roots;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum IndexMode {
    #[default]
    Workspace,
    FullDisk,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PreferredIde {
    #[default]
    Auto,
    Cursor,
    Vscode,
    Idea,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub scan_roots: Vec<String>,
    #[serde(default = "default_true")]
    pub enable_ai_sessions: bool,
    #[serde(default)]
    pub index_mode: IndexMode,
    #[serde(default)]
    pub full_disk_volumes: Vec<String>,
    #[serde(default = "default_shortcut")]
    pub shortcut: String,
    #[serde(default)]
    pub preferred_ide: PreferredIde,
    #[serde(default = "default_true")]
    pub hide_on_blur: bool,
    #[serde(default)]
    pub launch_at_startup: bool,
    #[serde(default = "default_true")]
    pub enable_fts: bool,
    #[serde(default)]
    pub knowledge_roots: Vec<String>,
}

fn default_true() -> bool {
    true
}

fn default_shortcut() -> String {
    "Alt+Space".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        let roots = default_scan_roots()
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        Self {
            scan_roots: roots,
            enable_ai_sessions: true,
            index_mode: IndexMode::Workspace,
            full_disk_volumes: Vec::new(),
            shortcut: default_shortcut(),
            preferred_ide: PreferredIde::Auto,
            hide_on_blur: true,
            launch_at_startup: false,
            enable_fts: true,
            knowledge_roots: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FrecencyStore {
    #[serde(default)]
    pub hits: HashMap<String, u32>,
}

pub fn default_config_dir() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return PathBuf::from(appdata).join("nasus-find");
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("nasus-find");
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        return PathBuf::from(home).join(".nasus-find");
    }
    PathBuf::from(".nasus-find")
}

pub fn normalize_root_key(path: &str) -> String {
    path.trim()
        .trim_end_matches(['\\', '/'])
        .replace('/', "\\")
        .to_lowercase()
}

pub fn dedup_root_strings(roots: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in roots {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let cleaned = trimmed.trim_end_matches(['\\', '/']);
        let normalized = if cleaned.len() == 2 && cleaned.ends_with(':') {
            format!("{cleaned}\\")
        } else {
            cleaned.to_string()
        };
        let key = normalize_root_key(&normalized);
        if seen.insert(key) {
            out.push(normalized);
        }
    }
    out
}

fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败：{e}"))?;
    }
    let json = serde_json::to_string_pretty(value).map_err(|e| format!("序列化配置失败：{e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("写入临时配置文件失败：{e}"))?;

    if fs::rename(&tmp, path).is_err() {
        // On Windows, rename over an existing file can fail; fall back cleanly.
        let _ = fs::remove_file(path);
        fs::rename(&tmp, path).map_err(|e| format!("更新配置文件失败：{e}"))?;
    }
    Ok(())
}

pub fn load_config(dir: &Path) -> AppConfig {
    let path = dir.join("config.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppConfig::default();
    };
    let Ok(mut cfg) = serde_json::from_str::<AppConfig>(&raw) else {
        return AppConfig::default();
    };
    cfg.scan_roots = dedup_root_strings(cfg.scan_roots);
    cfg.knowledge_roots = dedup_root_strings(cfg.knowledge_roots);
    cfg
}

pub fn save_config(dir: &Path, config: &AppConfig) -> Result<(), String> {
    let mut normalized = config.clone();
    normalized.scan_roots = dedup_root_strings(normalized.scan_roots);
    normalized.knowledge_roots = dedup_root_strings(normalized.knowledge_roots);
    write_json_atomic(&dir.join("config.json"), &normalized)
}

pub fn load_frecency(dir: &Path) -> HashMap<String, u32> {
    let path = dir.join("frecency.json");
    let Ok(raw) = fs::read_to_string(&path) else {
        return HashMap::new();
    };
    serde_json::from_str::<FrecencyStore>(&raw)
        .map(|s| s.hits)
        .unwrap_or_default()
}

pub fn save_frecency(dir: &Path, hits: &HashMap<String, u32>) -> Result<(), String> {
    let store = FrecencyStore { hits: hits.clone() };
    write_json_atomic(&dir.join("frecency.json"), &store)
}
