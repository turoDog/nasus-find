use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::model::{ItemKind, PreviewPayload};

pub const DEFAULT_PREVIEW_BYTES: usize = 64 * 1024;

pub fn detect_language(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let lang = match ext.as_str() {
        "rs" => "rust",
        "ts" | "tsx" => "typescript",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "java" => "java",
        "py" => "python",
        "go" => "go",
        "md" | "markdown" => "markdown",
        "json" => "json",
        "toml" => "toml",
        "yml" | "yaml" => "yaml",
        "html" | "htm" => "html",
        "css" | "scss" => "css",
        "sql" => "sql",
        "sh" | "ps1" | "bat" | "cmd" => "shell",
        "xml" => "xml",
        "txt" | "log" | "env" | "gitignore" => "plaintext",
        _ => return None,
    };
    Some(lang.to_string())
}

fn empty_preview(path: String, kind: ItemKind, size_bytes: u64, modified_secs: u64) -> PreviewPayload {
    PreviewPayload {
        path,
        kind,
        content: None,
        language: None,
        truncated: false,
        binary: false,
        size_bytes,
        modified_secs,
        error: None,
        messages: None,
        tool_source: None,
        workspace_dir: None,
    }
}

pub fn read_preview(path: &Path, max_bytes: usize) -> PreviewPayload {
    let path_str = path.to_string_lossy().into_owned();
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(err) => {
            let mut p = empty_preview(path_str, ItemKind::File, 0, 0);
            p.error = Some(format!("无法读取路径元数据：{err}"));
            return p;
        }
    };

    let modified_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    if meta.is_dir() {
        let is_project = path.join(".git").exists();
        let kind = if is_project {
            ItemKind::Project
        } else {
            ItemKind::Directory
        };
        let mut lines = Vec::new();
        let mut truncated = false;
        if let Ok(entries) = std::fs::read_dir(path) {
            for (idx, item) in entries.flatten().enumerate() {
                if idx >= 40 {
                    truncated = true;
                    break;
                }
                let name = item.file_name().to_string_lossy().into_owned();
                let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if is_dir {
                    lines.push(format!("[DIR]  {name}/"));
                } else {
                    lines.push(format!("[FILE] {name}"));
                }
            }
            lines.sort();
        }
        let mut p = empty_preview(path_str, kind, 0, modified_secs);
        p.content = Some(if lines.is_empty() {
            "（空目录）".to_string()
        } else {
            lines.join("\n")
        });
        p.language = Some("directory".to_string());
        p.truncated = truncated;
        return p;
    }

    let size_bytes = meta.len();
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(err) => {
            let mut p = empty_preview(path_str, ItemKind::File, size_bytes, modified_secs);
            p.language = detect_language(path);
            p.error = Some(format!("无法打开文件：{err}"));
            return p;
        }
    };

    let cap = max_bytes.max(1);
    let mut buf = Vec::with_capacity(cap.min(size_bytes as usize));
    let mut handle = file.by_ref().take((cap + 1) as u64);
    if let Err(err) = handle.read_to_end(&mut buf) {
        let mut p = empty_preview(path_str, ItemKind::File, size_bytes, modified_secs);
        p.language = detect_language(path);
        p.error = Some(format!("读取文件失败：{err}"));
        return p;
    }

    let truncated = buf.len() > cap;
    if truncated {
        buf.truncate(cap);
    }

    let probe_len = buf.len().min(4096);
    if buf[..probe_len].contains(&0) {
        let mut p = empty_preview(path_str, ItemKind::File, size_bytes, modified_secs);
        p.truncated = truncated;
        p.binary = true;
        return p;
    }

    let text = String::from_utf8_lossy(&buf).into_owned();
    let mut p = empty_preview(path_str, ItemKind::File, size_bytes, modified_secs);
    p.content = Some(text);
    p.language = detect_language(path).or_else(|| Some("plaintext".to_string()));
    p.truncated = truncated;
    p
}
