use std::path::Path;

use pinyin::ToPinyin;

use crate::model::{IndexedEntry, ItemKind};

const NOISY_SEGMENTS: &[&str] = &[
    "/node_modules/",
    "/target/",
    "/dist/",
    "/build/",
    "/.git/",
    "/__pycache__/",
    "/.venv/",
    "/appdata/",
    "/winsxs/",
    "/$recycle.bin/",
];

#[derive(Debug, Clone, Default)]
pub struct ParsedQuery {
    pub kind_filter: Option<ItemKind>,
    pub ext_filter: Option<String>,
    pub tokens: Vec<String>,
}

impl ParsedQuery {
    pub fn parse(raw: &str) -> Self {
        let mut parsed = Self::default();
        for part in raw.split_whitespace() {
            let lower = part.to_lowercase();
            if let Some(rest) = lower.strip_prefix("f:") {
                parsed.kind_filter = Some(ItemKind::File);
                if !rest.is_empty() {
                    parsed.tokens.push(rest.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix("p:") {
                parsed.kind_filter = Some(ItemKind::Project);
                if !rest.is_empty() {
                    parsed.tokens.push(rest.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix("ai:") {
                parsed.kind_filter = Some(ItemKind::AiSession);
                if !rest.is_empty() {
                    parsed.tokens.push(rest.to_string());
                }
            } else if let Some(rest) = lower.strip_prefix("d:") {
                parsed.kind_filter = Some(ItemKind::Directory);
                if !rest.is_empty() {
                    parsed.tokens.push(rest.to_string());
                }
            } else if let Some(ext) = lower.strip_prefix("ext:") {
                let cleaned = ext.trim_start_matches('.');
                if !cleaned.is_empty() {
                    parsed.ext_filter = Some(cleaned.to_string());
                }
            } else {
                parsed.tokens.push(lower);
            }
        }
        parsed
    }

    pub fn active_filter_label(&self) -> String {
        match (&self.kind_filter, &self.ext_filter) {
            (Some(ItemKind::File), Some(ext)) => format!("f: ext:{ext}"),
            (Some(ItemKind::File), None) => "f:".to_string(),
            (Some(ItemKind::Project), _) => "p:".to_string(),
            (Some(ItemKind::AiSession), _) => "ai:".to_string(),
            (Some(ItemKind::Directory), _) => "d:".to_string(),
            (None, Some(ext)) => format!("ext:{ext}"),
            (None, None) => "all".to_string(),
        }
    }
}

pub fn extract_pinyin(text: &str) -> (String, String) {
    let mut full = String::with_capacity(text.len() * 2);
    let mut initials = String::with_capacity(text.len());
    let mut prev_was_ascii_alnum = false;

    for ch in text.chars() {
        if let Some(py) = ch.to_pinyin() {
            let plain = py.plain();
            full.push_str(plain);
            if let Some(first) = plain.chars().next() {
                initials.push(first);
            }
            prev_was_ascii_alnum = false;
        } else if ch.is_ascii_alphanumeric() {
            let lower = ch.to_ascii_lowercase();
            full.push(lower);
            if !prev_was_ascii_alnum || ch.is_ascii_uppercase() {
                initials.push(lower);
            }
            prev_was_ascii_alnum = true;
        } else {
            prev_was_ascii_alnum = false;
        }
    }

    (full, initials)
}

pub fn extract_camel_initials(name: &str) -> String {
    let mut out = String::new();
    let mut prev: Option<char> = None;

    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            let is_boundary = match prev {
                None => true,
                Some(p) if !p.is_ascii_alphanumeric() => true,
                Some(p) if p.is_ascii_lowercase() && ch.is_ascii_uppercase() => true,
                Some(p) if p.is_ascii_alphabetic() && ch.is_ascii_digit() => true,
                _ => false,
            };
            if is_boundary {
                out.push(ch.to_ascii_lowercase());
            }
        }
        prev = Some(ch);
    }

    out
}

pub fn compute_noise_penalty(path: &str) -> i32 {
    let normalized = path.replace('\\', "/").to_lowercase();
    let wrapped = format!("/{normalized}/");
    let mut penalty = 0;
    for seg in NOISY_SEGMENTS {
        if wrapped.contains(seg) {
            penalty += 260;
        }
    }
    penalty
}

pub fn build_entry(
    path: &Path,
    kind: ItemKind,
    size_bytes: u64,
    modified_secs: u64,
    subtitle: Option<String>,
) -> Option<IndexedEntry> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let path_str = path.to_string_lossy().into_owned();
    let parent_dir = path
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = if kind == ItemKind::File {
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
    } else {
        None
    };

    let name_lower = name.to_lowercase();
    let path_lower = path_str.replace('\\', "/").to_lowercase();
    let (pinyin_full, pinyin_initials) = extract_pinyin(&name);
    let camel_initials = extract_camel_initials(&name);
    let noise_penalty = compute_noise_penalty(&path_str);

    Some(IndexedEntry {
        id: path_str.clone(),
        name,
        name_lower,
        pinyin_full,
        pinyin_initials,
        camel_initials,
        path: path_str,
        path_lower,
        parent_dir,
        ext,
        kind,
        size_bytes,
        modified_secs,
        noise_penalty,
        subtitle,
        search_text_lower: String::new(),
        workspace_dir: None,
    })
}

pub fn build_ai_session_entry(
    transcript_path: &Path,
    title: String,
    tool_source: String,
    workspace_dir: Option<String>,
    search_excerpt: String,
    size_bytes: u64,
    modified_secs: u64,
) -> IndexedEntry {
    let path_str = transcript_path.to_string_lossy().into_owned();
    let parent_dir = workspace_dir
        .clone()
        .unwrap_or_else(|| tool_source.clone());

    let name_lower = title.to_lowercase();
    let path_lower = path_str.replace('\\', "/").to_lowercase();
    let (pinyin_full, pinyin_initials) = extract_pinyin(&title);
    let camel_initials = extract_camel_initials(&title);

    IndexedEntry {
        id: path_str.clone(),
        name: title,
        name_lower,
        pinyin_full,
        pinyin_initials,
        camel_initials,
        path: path_str,
        path_lower,
        parent_dir,
        ext: None,
        kind: ItemKind::AiSession,
        size_bytes,
        modified_secs,
        noise_penalty: 0,
        subtitle: Some(tool_source),
        search_text_lower: search_excerpt.to_lowercase(),
        workspace_dir,
    }
}

fn is_subsequence(needle: &str, haystack: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut chars = needle.chars();
    let mut current = match chars.next() {
        Some(c) => c,
        None => return true,
    };
    for h in haystack.chars() {
        if h == current {
            match chars.next() {
                Some(next) => current = next,
                None => return true,
            }
        }
    }
    false
}

fn score_single_token(entry: &IndexedEntry, token: &str) -> Option<(i32, &'static str)> {
    let token_norm = token.replace('\\', "/");

    if entry.name_lower == token_norm {
        return Some((1000, "精确命中"));
    }
    if entry.name_lower.starts_with(&token_norm) {
        return Some((740, "前缀命中"));
    }
    if entry.name_lower.contains(&token_norm) {
        return Some((
            560,
            if entry.kind == ItemKind::AiSession {
                "对话标题"
            } else {
                "文件名"
            },
        ));
    }
    if token_norm.len() >= 2 && entry.camel_initials.starts_with(&token_norm) {
        return Some((500, "驼峰缩写"));
    }
    if token_norm.len() >= 2 && entry.pinyin_initials.starts_with(&token_norm) {
        return Some((480, "拼音首字母"));
    }
    if token_norm.len() >= 2 && entry.pinyin_initials.contains(&token_norm) {
        return Some((420, "拼音首字母"));
    }
    if token_norm.len() >= 2 && entry.pinyin_full.contains(&token_norm) {
        return Some((390, "拼音全拼"));
    }
    if entry.kind == ItemKind::AiSession {
        if !entry.search_text_lower.is_empty() && entry.search_text_lower.contains(&token_norm) {
            return Some((360, "对话正文"));
        }
        if let Some(ref sub) = entry.subtitle {
            if sub.to_lowercase().contains(&token_norm) {
                return Some((310, "AI 工具"));
            }
        }
        if let Some(ref ws) = entry.workspace_dir {
            if ws.replace('\\', "/").to_lowercase().contains(&token_norm) {
                return Some((290, "关联项目"));
            }
        }
    }
    if entry.path_lower.contains(&token_norm) {
        return Some((280, "路径命中"));
    }
    if token_norm.len() >= 2 && is_subsequence(&token_norm, &entry.name_lower) {
        return Some((210, "模糊匹配"));
    }
    None
}

pub fn score_entry(
    entry: &IndexedEntry,
    parsed: &ParsedQuery,
    frecency_hits: u32,
) -> Option<(i32, &'static str)> {
    if let Some(expected_kind) = parsed.kind_filter {
        if entry.kind != expected_kind {
            return None;
        }
    }

    if let Some(ref ext_filter) = parsed.ext_filter {
        match &entry.ext {
            Some(ext) if ext == ext_filter => {}
            _ => return None,
        }
    }

    let frecency_bonus = (frecency_hits.saturating_mul(45)).min(450) as i32;
    let kind_bonus = match entry.kind {
        ItemKind::Project => 90,
        ItemKind::AiSession => 55,
        ItemKind::File => 15,
        ItemKind::Directory => 0,
    };
    let depth_penalty = if entry.kind == ItemKind::AiSession {
        0
    } else {
        (entry.path_lower.matches('/').count() as i32).min(15) * 4
    };

    if parsed.tokens.is_empty() {
        let base = 200 + kind_bonus + frecency_bonus - entry.noise_penalty - depth_penalty;
        let reason = if frecency_hits > 0 {
            "高频访问"
        } else if entry.kind == ItemKind::Project {
            "Git 仓库"
        } else if entry.kind == ItemKind::AiSession {
            "最近会话"
        } else {
            "最近索引"
        };
        return Some((base, reason));
    }

    let mut total_score = kind_bonus + frecency_bonus - entry.noise_penalty - depth_penalty;
    let mut best_reason = "路径命中";
    let mut best_token_score = -1;

    for token in &parsed.tokens {
        let (tok_score, reason) = score_single_token(entry, token)?;
        total_score += tok_score;
        if tok_score > best_token_score {
            best_token_score = tok_score;
            best_reason = reason;
        }
    }

    Some((total_score, best_reason))
}
