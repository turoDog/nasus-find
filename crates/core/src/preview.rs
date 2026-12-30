use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::model::{DirPreviewEntry, ItemKind, PreviewPayload};

pub const DEFAULT_PREVIEW_BYTES: usize = 64 * 1024;
pub const MAX_IMAGE_PREVIEW_BYTES: u64 = 4 * 1024 * 1024;
const MAX_DIR_PREVIEW_ENTRIES: usize = 80;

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

pub fn detect_image_mime(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        "bmp" => Some("image/bmp"),
        "ico" => Some("image/x-icon"),
        _ => None,
    }
}

/// Zero-dependency RFC 4648 base64 encoder for inline `data:image/...;base64,...` previews.
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut i = 0;
    while i + 3 <= bytes.len() {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8) | (bytes[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
        i += 3;
    }
    let rem = bytes.len() - i;
    if rem == 1 {
        let n = (bytes[i] as u32) << 16;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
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
        image_data_url: None,
        dir_entries: None,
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
        let mut entries_list: Vec<DirPreviewEntry> = Vec::new();
        let mut truncated = false;
        if let Ok(entries) = std::fs::read_dir(path) {
            for item in entries.flatten() {
                if entries_list.len() >= MAX_DIR_PREVIEW_ENTRIES {
                    truncated = true;
                    break;
                }
                let child_path = item.path();
                let name = item.file_name().to_string_lossy().into_owned();
                let is_dir = item.file_type().map(|t| t.is_dir()).unwrap_or(false);
                let size_bytes = if is_dir {
                    0
                } else {
                    item.metadata().map(|m| m.len()).unwrap_or(0)
                };
                let ext = if is_dir {
                    None
                } else {
                    child_path
                        .extension()
                        .map(|e| e.to_string_lossy().to_lowercase())
                };
                entries_list.push(DirPreviewEntry {
                    name,
                    path: child_path.to_string_lossy().into_owned(),
                    is_dir,
                    size_bytes,
                    ext,
                });
            }
            entries_list.sort_by(|a, b| {
                b.is_dir
                    .cmp(&a.is_dir)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            });
        }

        let plain_lines: Vec<String> = entries_list
            .iter()
            .map(|e| {
                if e.is_dir {
                    format!("[DIR]  {}/", e.name)
                } else {
                    format!("[FILE] {}", e.name)
                }
            })
            .collect();

        let mut p = empty_preview(path_str, kind, 0, modified_secs);
        p.content = Some(if plain_lines.is_empty() {
            "（空目录）".to_string()
        } else {
            plain_lines.join("\n")
        });
        p.dir_entries = Some(entries_list);
        p.language = Some("directory".to_string());
        p.truncated = truncated;
        return p;
    }

    let size_bytes = meta.len();

    // Direct safe base64 image preview (bounded at 4 MB; SVGs rendered via sandboxed <img> data URL).
    if let Some(mime) = detect_image_mime(path) {
        if size_bytes > 0 && size_bytes <= MAX_IMAGE_PREVIEW_BYTES {
            if let Ok(raw) = std::fs::read(path) {
                let b64 = encode_base64(&raw);
                let mut p = empty_preview(path_str, ItemKind::File, size_bytes, modified_secs);
                p.language = Some("image".to_string());
                p.image_data_url = Some(format!("data:{mime};base64,{b64}"));
                return p;
            }
        } else if size_bytes > MAX_IMAGE_PREVIEW_BYTES {
            let mut p = empty_preview(path_str, ItemKind::File, size_bytes, modified_secs);
            p.language = Some("image".to_string());
            p.binary = true;
            p.truncated = true;
            return p;
        }
    }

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
