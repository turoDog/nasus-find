use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::Value;

use crate::matcher::build_ai_session_entry;
use crate::model::{AiMessage, IndexedEntry, ItemKind, PreviewPayload};

const MAX_SCAN_FILE_BYTES: u64 = 512 * 1024;
const MAX_PREVIEW_FILE_BYTES: u64 = 1024 * 1024;
pub const MAX_FTS_SESSION_BYTES: u64 = 4 * 1024 * 1024;
const MAX_FTS_BODY_CHARS: usize = 200_000;
const MAX_EXCERPT_CHARS: usize = 2000;
const MAX_TITLE_CHARS: usize = 72;
const MAX_PREVIEW_MESSAGES: usize = 60;
const MAX_MESSAGE_CHARS: usize = 4000;

#[derive(Debug, Clone)]
pub struct AiSessionCandidate {
    pub path: PathBuf,
    pub tool: SessionTool,
    pub size_bytes: u64,
    pub modified_secs: u64,
}

#[derive(Debug, Clone)]
pub struct AiSessionFullDoc {
    pub path: PathBuf,
    pub title: String,
    pub tool_source: String,
    pub workspace_dir: Option<String>,
    pub body: String,
    pub size_bytes: u64,
    pub modified_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionTool {
    Antigravity,
    Codex,
    ClaudeCode,
}

impl SessionTool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Antigravity => "Antigravity",
            Self::Codex => "Codex",
            Self::ClaudeCode => "Claude Code",
        }
    }
}

#[derive(Debug, Default)]
struct ParsedSession {
    title: Option<String>,
    workspace_dir: Option<String>,
    messages: Vec<AiMessage>,
    truncated: bool,
}

fn modified_unix_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn clean_text(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if let Some(start) = s.find("<USER_REQUEST>") {
        let after = &s[start + "<USER_REQUEST>".len()..];
        if let Some(end) = after.find("</USER_REQUEST>") {
            s = after[..end].trim().to_string();
        }
    }
    s
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in text.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn derive_title(messages: &[AiMessage], fallback_path: &Path) -> String {
    for msg in messages {
        if msg.role == "user" {
            for line in msg.content.lines() {
                let trimmed = line.trim();
                if !trimmed.is_empty() && !trimmed.starts_with("<") {
                    return truncate_chars(trimmed, MAX_TITLE_CHARS);
                }
            }
        }
    }
    fallback_path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "AI 会话".to_string())
}

fn extract_content_value(val: &Value) -> Option<String> {
    if let Some(s) = val.as_str() {
        let cleaned = clean_text(s);
        return if cleaned.is_empty() {
            None
        } else {
            Some(cleaned)
        };
    }
    if let Some(arr) = val.as_array() {
        let mut chunks = Vec::new();
        for item in arr {
            if let Some(text) = item
                .get("text")
                .or_else(|| item.get("input_text"))
                .or_else(|| item.get("output_text"))
                .and_then(|v| v.as_str())
            {
                let cleaned = clean_text(text);
                if !cleaned.is_empty() {
                    chunks.push(cleaned);
                }
            }
        }
        if !chunks.is_empty() {
            return Some(chunks.join("\n"));
        }
    }
    None
}

fn parse_jsonl_line(tool: SessionTool, val: &Value, parsed: &mut ParsedSession) {
    match tool {
        SessionTool::Antigravity => {
            let step_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let ts = val
                .get("created_at")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            match step_type {
                "USER_INPUT" => {
                    if let Some(content) = val.get("content").and_then(extract_content_value) {
                        parsed.messages.push(AiMessage {
                            role: "user".to_string(),
                            content,
                            timestamp: ts,
                        });
                    }
                }
                "PLANNER_RESPONSE" => {
                    if let Some(content) = val.get("content").and_then(extract_content_value) {
                        parsed.messages.push(AiMessage {
                            role: "assistant".to_string(),
                            content,
                            timestamp: ts,
                        });
                    }
                }
                _ => {}
            }
        }
        SessionTool::Codex => {
            let rec_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
            let ts = val
                .get("timestamp")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let payload = val.get("payload");

            match rec_type {
                "session_meta" => {
                    if parsed.workspace_dir.is_none() {
                        parsed.workspace_dir = payload
                            .and_then(|p| p.get("cwd"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string());
                    }
                }
                "response_item" => {
                    if let Some(p) = payload {
                        let role = p.get("role").and_then(|v| v.as_str()).unwrap_or("");
                        if role == "user" || role == "assistant" {
                            if let Some(content) = p.get("content").and_then(extract_content_value)
                            {
                                parsed.messages.push(AiMessage {
                                    role: role.to_string(),
                                    content,
                                    timestamp: ts,
                                });
                            }
                        }
                    }
                }
                "event_msg" => {
                    if let Some(p) = payload {
                        let ev_type = p.get("type").and_then(|v| v.as_str()).unwrap_or("");
                        let role = match ev_type {
                            "user_message" => Some("user"),
                            "agent_message" => Some("assistant"),
                            _ => None,
                        };
                        if let Some(role) = role {
                            if let Some(content) = p.get("message").and_then(extract_content_value)
                            {
                                parsed.messages.push(AiMessage {
                                    role: role.to_string(),
                                    content,
                                    timestamp: ts,
                                });
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        SessionTool::ClaudeCode => {
            let rec_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
            if parsed.workspace_dir.is_none() {
                parsed.workspace_dir = val
                    .get("cwd")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
            }
            if rec_type == "user" || rec_type == "assistant" {
                let ts = val
                    .get("timestamp")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let content_val = val
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .or_else(|| val.get("content"));
                if let Some(content) = content_val.and_then(extract_content_value) {
                    parsed.messages.push(AiMessage {
                        role: rec_type.to_string(),
                        content,
                        timestamp: ts,
                    });
                }
            }
        }
    }
}

#[inline]
fn line_may_be_relevant(tool: SessionTool, trimmed: &str, need_workspace: bool) -> bool {
    match tool {
        SessionTool::Antigravity => {
            trimmed.contains("USER_INPUT") || trimmed.contains("PLANNER_RESPONSE")
        }
        SessionTool::Codex => {
            trimmed.contains("response_item")
                || trimmed.contains("event_msg")
                || (need_workspace && trimmed.contains("session_meta"))
        }
        SessionTool::ClaudeCode => {
            trimmed.contains("\"user\"")
                || trimmed.contains("\"assistant\"")
                || (need_workspace && trimmed.contains("\"cwd\""))
        }
    }
}

fn parse_session_file(path: &Path, tool: SessionTool, max_bytes: u64) -> Option<ParsedSession> {
    let file = File::open(path).ok()?;
    let file_len = file.metadata().ok().map(|m| m.len()).unwrap_or(0);
    let mut parsed = ParsedSession {
        truncated: file_len > max_bytes,
        ..Default::default()
    };

    let mut reader = BufReader::with_capacity(16 * 1024, file.take(max_bytes));
    let mut line_buf = String::with_capacity(4096);
    loop {
        line_buf.clear();
        match reader.read_line(&mut line_buf) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = line_buf.trim();
        if trimmed.is_empty() || !trimmed.starts_with('{') {
            continue;
        }
        if !line_may_be_relevant(tool, trimmed, parsed.workspace_dir.is_none()) {
            continue;
        }
        if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
            parse_jsonl_line(tool, &val, &mut parsed);
        }
    }

    if parsed.messages.is_empty() {
        return None;
    }

    parsed.title = Some(derive_title(&parsed.messages, path));
    Some(parsed)
}

pub fn detect_session_tool(path: &Path) -> Option<SessionTool> {
    let norm = path.to_string_lossy().replace('\\', "/").to_lowercase();
    if norm.contains("/.gemini/") && norm.ends_with("transcript.jsonl") {
        return Some(SessionTool::Antigravity);
    }
    if norm.contains("/.codex/") && norm.ends_with(".jsonl") {
        return Some(SessionTool::Codex);
    }
    if norm.contains("/.claude/") && norm.ends_with(".jsonl") {
        return Some(SessionTool::ClaudeCode);
    }
    None
}

fn collect_jsonl_recursive(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
    if depth > max_depth || !dir.exists() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            collect_jsonl_recursive(&p, depth + 1, max_depth, out);
        } else if p
            .extension()
            .map(|e| e.eq_ignore_ascii_case("jsonl"))
            .unwrap_or(false)
        {
            out.push(p);
        }
    }
}

pub fn collect_ai_session_candidates_in_home(
    home: &Path,
    max_sessions: usize,
) -> Vec<AiSessionCandidate> {
    let mut candidates: Vec<AiSessionCandidate> = Vec::new();

    // 1. Antigravity / Gemini CLI transcripts (strictly read-only)
    for rel in [
        [".gemini", "antigravity-cli", "brain"],
        [".gemini", "antigravity", "brain"],
    ] {
        let brain_dir = rel
            .iter()
            .fold(home.to_path_buf(), |acc, seg| acc.join(seg));
        if let Ok(entries) = std::fs::read_dir(&brain_dir) {
            for ent in entries.flatten() {
                if !ent.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    continue;
                }
                let tr = ent
                    .path()
                    .join(".system_generated")
                    .join("logs")
                    .join("transcript.jsonl");
                if let Ok(meta) = std::fs::metadata(&tr) {
                    candidates.push(AiSessionCandidate {
                        path: tr,
                        tool: SessionTool::Antigravity,
                        size_bytes: meta.len(),
                        modified_secs: modified_unix_secs(&meta),
                    });
                }
            }
        }
    }

    // 2. Codex CLI sessions (strictly read-only)
    for sub in ["sessions", "archived_sessions"] {
        let dir = home.join(".codex").join(sub);
        let mut files = Vec::new();
        collect_jsonl_recursive(&dir, 0, 4, &mut files);
        for f in files {
            if let Ok(meta) = std::fs::metadata(&f) {
                candidates.push(AiSessionCandidate {
                    path: f,
                    tool: SessionTool::Codex,
                    size_bytes: meta.len(),
                    modified_secs: modified_unix_secs(&meta),
                });
            }
        }
    }

    // 3. Claude Code project sessions (strictly read-only)
    let claude_projects = home.join(".claude").join("projects");
    let mut claude_files = Vec::new();
    collect_jsonl_recursive(&claude_projects, 0, 3, &mut claude_files);
    for f in claude_files {
        if let Ok(meta) = std::fs::metadata(&f) {
            candidates.push(AiSessionCandidate {
                path: f,
                tool: SessionTool::ClaudeCode,
                size_bytes: meta.len(),
                modified_secs: modified_unix_secs(&meta),
            });
        }
    }

    // Newest sessions first so bounded caps always keep recent work
    candidates.sort_unstable_by_key(|a| std::cmp::Reverse(a.modified_secs));
    candidates.truncate(max_sessions);
    candidates
}

pub fn collect_default_ai_session_candidates(max_sessions: usize) -> Vec<AiSessionCandidate> {
    let Some(home) = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
    else {
        return Vec::new();
    };
    collect_ai_session_candidates_in_home(&home, max_sessions)
}

/// Strictly read-only full transcript extraction for MVP 2 full-text indexing (up to 4 MB/session).
pub fn read_ai_session_full_doc(candidate: &AiSessionCandidate) -> Option<AiSessionFullDoc> {
    let parsed = parse_session_file(&candidate.path, candidate.tool, MAX_FTS_SESSION_BYTES)?;
    let title = parsed.title.unwrap_or_else(|| "AI 会话".to_string());

    let mut body = String::new();
    let mut char_count = 0usize;
    for msg in &parsed.messages {
        if char_count >= MAX_FTS_BODY_CHARS {
            break;
        }
        if !body.is_empty() {
            body.push('\n');
            char_count += 1;
        }
        let remain = MAX_FTS_BODY_CHARS.saturating_sub(char_count);
        let chunk = if msg.content.chars().count() > remain {
            truncate_chars(&msg.content, remain)
        } else {
            msg.content.clone()
        };
        char_count += chunk.chars().count();
        body.push_str(&chunk);
    }

    Some(AiSessionFullDoc {
        path: candidate.path.clone(),
        title,
        tool_source: candidate.tool.label().to_string(),
        workspace_dir: parsed.workspace_dir,
        body,
        size_bytes: candidate.size_bytes,
        modified_secs: candidate.modified_secs,
    })
}

pub fn scan_ai_sessions_in_home(home: &Path, max_sessions: usize) -> Vec<IndexedEntry> {
    let candidates = collect_ai_session_candidates_in_home(home, max_sessions);

    let mut entries = Vec::with_capacity(candidates.len());
    for cand in candidates {
        let Some(parsed) = parse_session_file(&cand.path, cand.tool, MAX_SCAN_FILE_BYTES) else {
            continue;
        };

        let mut excerpt = String::with_capacity(MAX_EXCERPT_CHARS.min(512));
        let mut excerpt_chars = 0usize;
        for msg in &parsed.messages {
            if excerpt_chars >= MAX_EXCERPT_CHARS {
                break;
            }
            if !excerpt.is_empty() {
                excerpt.push('\n');
                excerpt_chars += 1;
            }
            let remain = MAX_EXCERPT_CHARS.saturating_sub(excerpt_chars);
            let limit = remain.min(300);
            for (idx, ch) in msg.content.chars().enumerate() {
                if idx >= limit {
                    excerpt.push('…');
                    excerpt_chars += 1;
                    break;
                }
                excerpt.push(ch);
                excerpt_chars += 1;
            }
        }

        let title = parsed.title.unwrap_or_else(|| "AI 会话".to_string());
        entries.push(build_ai_session_entry(
            &cand.path,
            title,
            cand.tool.label().to_string(),
            parsed.workspace_dir,
            excerpt,
            cand.size_bytes,
            cand.modified_secs,
        ));
    }

    entries
}

pub fn scan_default_ai_sessions(max_sessions: usize) -> Vec<IndexedEntry> {
    let Some(home) = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
    else {
        return Vec::new();
    };
    scan_ai_sessions_in_home(&home, max_sessions)
}

fn extract_preview_highlight_terms(raw_query: &str) -> Vec<String> {
    raw_query
        .split(|c: char| c.is_whitespace() || c == '|')
        .filter_map(|raw| {
            let trimmed = raw.trim().trim_matches('"');
            if trimmed.is_empty() || trimmed.starts_with('!') {
                return None;
            }
            let lower = trimmed.to_lowercase();
            let stripped = lower
                .strip_prefix("fts:ai:")
                .or_else(|| lower.strip_prefix("fts:doc:"))
                .or_else(|| lower.strip_prefix("fts:"))
                .or_else(|| lower.strip_prefix("content:"))
                .or_else(|| lower.strip_prefix("ai:"))
                .unwrap_or(&lower);
            if stripped.is_empty()
                || stripped.starts_with("ext:")
                || stripped.starts_with("kind:")
                || stripped.starts_with("size:")
                || stripped.starts_with("dm:")
                || stripped.starts_with("in:")
                || stripped.starts_with("regex:")
                || stripped == "noext:"
            {
                return None;
            }
            Some(stripped.to_string())
        })
        .collect()
}

pub fn read_session_preview(path: &Path) -> PreviewPayload {
    read_session_preview_with_query(path, None)
}

pub fn read_session_preview_with_query(
    path: &Path,
    highlight_query: Option<&str>,
) -> PreviewPayload {
    let path_str = path.to_string_lossy().into_owned();
    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(err) => {
            return PreviewPayload {
                path: path_str,
                kind: ItemKind::AiSession,
                content: None,
                language: Some("ai_session".to_string()),
                truncated: false,
                binary: false,
                size_bytes: 0,
                modified_secs: 0,
                error: Some(format!("无法读取会话文件：{err}")),
                messages: None,
                tool_source: None,
                workspace_dir: None,
                image_data_url: None,
                dir_entries: None,
            };
        }
    };

    let size_bytes = meta.len();
    let modified_secs = modified_unix_secs(&meta);
    let tool = detect_session_tool(path).unwrap_or(SessionTool::Antigravity);
    let query_terms = highlight_query
        .map(extract_preview_highlight_terms)
        .unwrap_or_default();
    let max_bytes = if query_terms.is_empty() {
        MAX_PREVIEW_FILE_BYTES
    } else {
        MAX_FTS_SESSION_BYTES
    };

    let Some(parsed) = parse_session_file(path, tool, max_bytes) else {
        return PreviewPayload {
            path: path_str,
            kind: ItemKind::AiSession,
            content: None,
            language: Some("ai_session".to_string()),
            truncated: false,
            binary: false,
            size_bytes,
            modified_secs,
            error: Some("该会话文件暂无可展示的对话记录".to_string()),
            messages: None,
            tool_source: Some(tool.label().to_string()),
            workspace_dir: None,
            image_data_url: None,
            dir_entries: None,
        };
    };

    let total_msgs = parsed.messages.len();
    let default_skip = total_msgs.saturating_sub(MAX_PREVIEW_MESSAGES);
    let skip = if !query_terms.is_empty() && total_msgs > MAX_PREVIEW_MESSAGES {
        // Locate the first message matching all (or any) query terms so deep hits are always visible.
        let hit_idx = parsed
            .messages
            .iter()
            .position(|m| {
                let low = m.content.to_lowercase();
                query_terms.iter().all(|t| low.contains(t))
            })
            .or_else(|| {
                parsed.messages.iter().position(|m| {
                    let low = m.content.to_lowercase();
                    query_terms.iter().any(|t| low.contains(t))
                })
            });
        match hit_idx {
            Some(idx) if idx < default_skip => idx.saturating_sub(12),
            _ => default_skip,
        }
    } else {
        default_skip
    };

    let messages: Vec<AiMessage> = parsed
        .messages
        .into_iter()
        .skip(skip)
        .take(MAX_PREVIEW_MESSAGES)
        .map(|m| AiMessage {
            role: m.role,
            content: truncate_chars(&m.content, MAX_MESSAGE_CHARS),
            timestamp: m.timestamp,
        })
        .collect();

    let plain_summary = messages
        .iter()
        .map(|m| {
            let role_tag = if m.role == "user" { "用户" } else { "助手" };
            format!("[{role_tag}]\n{}", m.content)
        })
        .collect::<Vec<_>>()
        .join("\n\n");

    PreviewPayload {
        path: path_str,
        kind: ItemKind::AiSession,
        content: Some(plain_summary),
        language: Some("ai_session".to_string()),
        truncated: parsed.truncated || total_msgs > MAX_PREVIEW_MESSAGES,
        binary: false,
        size_bytes,
        modified_secs,
        error: None,
        messages: Some(messages),
        tool_source: Some(tool.label().to_string()),
        workspace_dir: parsed.workspace_dir,
        image_data_url: None,
        dir_entries: None,
    }
}
