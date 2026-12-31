use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use pinyin::ToPinyin;
use regex::{Regex, RegexBuilder};

use crate::compact::{
    compute_ascii_mask, split_path_segments, BitSet, CompactNode, FileIndex, NO_EXT, NO_PARENT,
};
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

const REGEX_SIZE_LIMIT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KindFilter {
    File,
    Folder,
    Project,
    AiSession,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryKind {
    Code,
    Doc,
    Image,
    Video,
    Audio,
    Archive,
    Config,
}

impl CategoryKind {
    pub fn to_tag(self) -> u8 {
        match self {
            Self::Code => 1,
            Self::Doc => 2,
            Self::Image => 3,
            Self::Video => 4,
            Self::Audio => 5,
            Self::Archive => 6,
            Self::Config => 7,
        }
    }

    pub fn from_ext(ext: &str) -> Option<Self> {
        [
            Self::Code,
            Self::Doc,
            Self::Image,
            Self::Video,
            Self::Audio,
            Self::Archive,
            Self::Config,
        ]
        .into_iter()
        .find(|&cat| cat.matches_ext(ext))
    }

    fn from_label(raw: &str) -> Option<Self> {
        match raw {
            "code" | "src" | "dev" => Some(Self::Code),
            "doc" | "docs" | "document" => Some(Self::Doc),
            "image" | "img" | "pic" | "photo" => Some(Self::Image),
            "video" | "vid" => Some(Self::Video),
            "audio" | "music" => Some(Self::Audio),
            "archive" | "zip" => Some(Self::Archive),
            "config" | "cfg" => Some(Self::Config),
            _ => None,
        }
    }

    fn matches_ext(self, ext: &str) -> bool {
        let list: &[&str] = match self {
            Self::Code => &[
                "rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "java", "kt", "kts", "py", "go", "c",
                "cpp", "cc", "cxx", "h", "hpp", "cs", "rb", "php", "swift", "scala", "sql", "sh",
                "ps1", "bat", "cmd", "html", "htm", "css", "scss", "less", "vue", "svelte",
            ],
            Self::Doc => &[
                "md", "markdown", "txt", "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "csv",
                "rtf", "epub", "org", "log",
            ],
            Self::Image => &[
                "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "tif", "tiff", "heic",
                "avif", "psd",
            ],
            Self::Video => &["mp4", "mkv", "mov", "avi", "wmv", "flv", "webm", "m4v"],
            Self::Audio => &["mp3", "wav", "flac", "aac", "ogg", "m4a", "opus", "wma"],
            Self::Archive => &["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst"],
            Self::Config => &[
                "json",
                "toml",
                "yaml",
                "yml",
                "ini",
                "env",
                "xml",
                "properties",
                "conf",
                "cfg",
                "lock",
            ],
        };
        list.contains(&ext)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct NumericRange {
    pub min: Option<u64>,
    pub max: Option<u64>,
}

impl NumericRange {
    fn contains(self, val: u64) -> bool {
        if let Some(lo) = self.min {
            if val < lo {
                return false;
            }
        }
        if let Some(hi) = self.max {
            if val > hi {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone)]
pub enum FilterClause {
    Kind(KindFilter),
    Category(CategoryKind),
    Exts(Vec<String>),
    NoExt,
    Size(NumericRange),
    Modified(NumericRange),
    PathPrefix(String),
    PathContains(String),
    Wildcard(String),
    Regex(Regex),
    Text(String),
}

#[derive(Debug, Clone)]
pub struct ClauseTerm {
    pub negated: bool,
    pub clause: FilterClause,
}

#[derive(Debug, Clone, Default)]
pub struct QueryBranch {
    pub terms: Vec<ClauseTerm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FtsSourceFilter {
    #[default]
    All,
    AiSession,
    KnowledgeDoc,
}

#[derive(Debug, Clone, Default)]
pub struct FtsQuerySpec {
    pub enabled: bool,
    pub source: FtsSourceFilter,
    pub include_terms: Vec<String>,
    pub exclude_terms: Vec<String>,
    pub exts: Vec<String>,
    pub path_filters: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedQuery {
    pub branches: Vec<QueryBranch>,
    pub active_filter: String,
    pub warning: Option<String>,
    pub has_text_terms: bool,
    pub fts: FtsQuerySpec,
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Convert civil date (year, month 1..=12, day 1..=31) to Unix days since 1970-01-01
/// (Howard Hinnant's algorithm, zero external date crates required).
fn days_from_civil(year: i64, month: u32, day: u32) -> Option<i64> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let m = month as i64;
    let d = day as i64;
    let y = year - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

fn parse_size_bytes(raw: &str) -> Option<u64> {
    let s = raw.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }
    let num_end = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let num_str = &s[..num_end];
    let unit = s[num_end..].trim();
    let num: f64 = num_str.parse().ok()?;
    if !num.is_finite() || num < 0.0 {
        return None;
    }
    let mult: f64 = match unit {
        "" | "b" => 1.0,
        "k" | "kb" => 1024.0,
        "m" | "mb" => 1024.0 * 1024.0,
        "g" | "gb" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((num * mult).round() as u64)
}

fn parse_size_range(expr: &str) -> Option<NumericRange> {
    let s = expr.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }
    if s == "empty" || s == "0" {
        return Some(NumericRange {
            min: Some(0),
            max: Some(0),
        });
    }
    if let Some((left, right)) = s.split_once("..") {
        let min = if left.is_empty() {
            None
        } else {
            Some(parse_size_bytes(left)?)
        };
        let max = if right.is_empty() {
            None
        } else {
            Some(parse_size_bytes(right)?)
        };
        if min.is_none() && max.is_none() {
            return None;
        }
        return Some(NumericRange { min, max });
    }
    if let Some(rest) = s.strip_prefix(">=") {
        return Some(NumericRange {
            min: Some(parse_size_bytes(rest)?),
            max: None,
        });
    }
    if let Some(rest) = s.strip_prefix('>') {
        return Some(NumericRange {
            min: Some(parse_size_bytes(rest)?.saturating_add(1)),
            max: None,
        });
    }
    if let Some(rest) = s.strip_prefix("<=") {
        return Some(NumericRange {
            min: None,
            max: Some(parse_size_bytes(rest)?),
        });
    }
    if let Some(rest) = s.strip_prefix('<') {
        let val = parse_size_bytes(rest)?;
        return Some(NumericRange {
            min: None,
            max: Some(val.saturating_sub(1)),
        });
    }
    let exact = parse_size_bytes(&s)?;
    Some(NumericRange {
        min: Some(exact),
        max: Some(exact),
    })
}

fn parse_date_bounds(raw: &str) -> Option<(u64, u64)> {
    let s = raw.trim();
    let parts: Vec<&str> = s.split('-').collect();
    match parts.len() {
        1 => {
            let y: i64 = parts[0].parse().ok()?;
            let start = days_from_civil(y, 1, 1)?;
            let end = days_from_civil(y + 1, 1, 1)?;
            Some((
                (start * 86_400).max(0) as u64,
                (end * 86_400 - 1).max(0) as u64,
            ))
        }
        2 => {
            let y: i64 = parts[0].parse().ok()?;
            let m: u32 = parts[1].parse().ok()?;
            let start = days_from_civil(y, m, 1)?;
            let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
            let end = days_from_civil(ny, nm, 1)?;
            Some((
                (start * 86_400).max(0) as u64,
                (end * 86_400 - 1).max(0) as u64,
            ))
        }
        3 => {
            let y: i64 = parts[0].parse().ok()?;
            let m: u32 = parts[1].parse().ok()?;
            let d: u32 = parts[2].parse().ok()?;
            let start = days_from_civil(y, m, d)?;
            let s_secs = (start * 86_400).max(0) as u64;
            Some((s_secs, s_secs.saturating_add(86_399)))
        }
        _ => None,
    }
}

fn parse_date_range(expr: &str, now_secs: u64) -> Option<NumericRange> {
    let s = expr.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }

    let day_start = now_secs - (now_secs % 86_400);
    match s.as_str() {
        "today" => {
            return Some(NumericRange {
                min: Some(day_start),
                max: None,
            });
        }
        "yesterday" => {
            let y_start = day_start.saturating_sub(86_400);
            return Some(NumericRange {
                min: Some(y_start),
                max: Some(day_start.saturating_sub(1)),
            });
        }
        "week" | "thisweek" => {
            return Some(NumericRange {
                min: Some(now_secs.saturating_sub(7 * 86_400)),
                max: None,
            });
        }
        "month" | "thismonth" => {
            return Some(NumericRange {
                min: Some(now_secs.saturating_sub(30 * 86_400)),
                max: None,
            });
        }
        "year" | "thisyear" => {
            return Some(NumericRange {
                min: Some(now_secs.saturating_sub(365 * 86_400)),
                max: None,
            });
        }
        _ => {}
    }

    // Relative shorthand: 3d, 12h, 30m
    if let Some(unit) = s.chars().last() {
        let num_part = &s[..s.len() - unit.len_utf8()];
        if let Ok(n) = num_part.parse::<u64>() {
            let span = match unit {
                'd' => Some(n.saturating_mul(86_400)),
                'h' => Some(n.saturating_mul(3_600)),
                'm' => Some(n.saturating_mul(60)),
                _ => None,
            };
            if let Some(delta) = span {
                return Some(NumericRange {
                    min: Some(now_secs.saturating_sub(delta)),
                    max: None,
                });
            }
        }
    }

    if let Some((left, right)) = s.split_once("..") {
        let min = if left.is_empty() {
            None
        } else {
            Some(parse_date_bounds(left)?.0)
        };
        let max = if right.is_empty() {
            None
        } else {
            Some(parse_date_bounds(right)?.1)
        };
        if min.is_none() && max.is_none() {
            return None;
        }
        return Some(NumericRange { min, max });
    }
    if let Some(rest) = s.strip_prefix(">=") {
        return Some(NumericRange {
            min: Some(parse_date_bounds(rest)?.0),
            max: None,
        });
    }
    if let Some(rest) = s.strip_prefix('>') {
        return Some(NumericRange {
            min: Some(parse_date_bounds(rest)?.1.saturating_add(1)),
            max: None,
        });
    }
    if let Some(rest) = s.strip_prefix("<=") {
        return Some(NumericRange {
            min: None,
            max: Some(parse_date_bounds(rest)?.1),
        });
    }
    if let Some(rest) = s.strip_prefix('<') {
        return Some(NumericRange {
            min: None,
            max: Some(parse_date_bounds(rest)?.0.saturating_sub(1)),
        });
    }

    let (start, end) = parse_date_bounds(&s)?;
    Some(NumericRange {
        min: Some(start),
        max: Some(end),
    })
}

/// Clean pasted paths like `file:///D:/a/b.rs`, `"D:\a\b.rs":42:10`, or `src/App.tsx:42`.
pub fn clean_pasted_query(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if let Some(rest) = s
        .strip_prefix("file:///")
        .or_else(|| s.strip_prefix("FILE:///"))
    {
        s = rest.replace("%20", " ");
    }
    // Strip trailing :line or :line:col when preceded by a path-like segment
    if !s.contains(' ') && !s.starts_with("regex:") {
        let trimmed = s.trim_matches('"');
        let bytes = trimmed.as_bytes();
        let mut cut = trimmed.len();
        for _ in 0..2 {
            if let Some(colon) = trimmed[..cut].rfind(':') {
                let tail = &trimmed[colon + 1..cut];
                if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) && colon > 2 {
                    let prev_char = bytes[colon - 1] as char;
                    if prev_char != '\\' && prev_char != '/' {
                        cut = colon;
                        continue;
                    }
                }
            }
            break;
        }
        if cut < trimmed.len() {
            s = trimmed[..cut].trim_matches('"').to_string();
        }
    }
    s
}

#[derive(Debug)]
enum LexItem {
    Or,
    Token(String, bool), // (value, was_quoted)
}

fn tokenize_query(raw: &str) -> Vec<LexItem> {
    let mut items = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut token_quoted = false;
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;

    let flush = |cur: &mut String, quoted: &mut bool, items: &mut Vec<LexItem>| {
        if !cur.is_empty() {
            items.push(LexItem::Token(std::mem::take(cur), *quoted));
            *quoted = false;
        }
    };

    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' {
            in_quotes = !in_quotes;
            if in_quotes {
                token_quoted = true;
            }
            i += 1;
            continue;
        }
        if !in_quotes && ch.is_whitespace() {
            flush(&mut cur, &mut token_quoted, &mut items);
            i += 1;
            continue;
        }
        // Treat `|` as OR separator unless inside quotes or inside a `regex:` token.
        let is_regex_token =
            cur.to_lowercase().starts_with("regex:") || cur.to_lowercase().starts_with("!regex:");
        if !in_quotes && ch == '|' && !is_regex_token {
            flush(&mut cur, &mut token_quoted, &mut items);
            items.push(LexItem::Or);
            i += 1;
            continue;
        }
        cur.push(ch);
        i += 1;
    }
    flush(&mut cur, &mut token_quoted, &mut items);
    items
}

fn expand_home_prefix(token: &str) -> String {
    if let Some(rest) = token
        .strip_prefix("~/")
        .or_else(|| token.strip_prefix("~\\"))
    {
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let base = home
                .to_string_lossy()
                .replace('\\', "/")
                .trim_end_matches('/')
                .to_lowercase();
            return format!("{base}/{}", rest.replace('\\', "/").to_lowercase());
        }
    }
    token.replace('\\', "/").to_lowercase()
}

fn is_windows_drive_path(norm: &str) -> bool {
    let b = norm.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'/'
}

impl ParsedQuery {
    pub fn parse(raw: &str) -> Self {
        Self::parse_at(raw, current_unix_secs())
    }

    pub fn parse_at(raw: &str, now_secs: u64) -> Self {
        let cleaned = clean_pasted_query(raw);
        let lexed = tokenize_query(&cleaned);

        let mut parsed = ParsedQuery::default();
        let mut current = QueryBranch::default();
        let mut primary_filter: Option<String> = None;

        for item in lexed {
            match item {
                LexItem::Or => {
                    if !current.terms.is_empty() {
                        parsed.branches.push(std::mem::take(&mut current));
                    }
                }
                LexItem::Token(tok, was_quoted) => {
                    if tok.is_empty() {
                        continue;
                    }
                    if was_quoted {
                        parsed.has_text_terms = true;
                        current.terms.push(ClauseTerm {
                            negated: false,
                            clause: FilterClause::Text(tok.to_lowercase()),
                        });
                        continue;
                    }

                    let (negated, body) = if let Some(rest) = tok.strip_prefix('!') {
                        if rest.is_empty() {
                            continue;
                        }
                        (true, rest)
                    } else {
                        (false, tok.as_str())
                    };

                    let lower = body.to_lowercase();
                    let norm_body = expand_home_prefix(body);

                    // Check Windows drive paths (e.g. D:\projects\, F:\docs\a.md) BEFORE single-letter prefixes (d:, f:, p:).
                    if is_windows_drive_path(&norm_body) {
                        if !negated {
                            parsed.has_text_terms = true;
                        }
                        if norm_body.ends_with('/') {
                            current.terms.push(ClauseTerm {
                                negated,
                                clause: FilterClause::PathPrefix(norm_body),
                            });
                        } else {
                            current.terms.push(ClauseTerm {
                                negated,
                                clause: FilterClause::PathContains(norm_body),
                            });
                        }
                        continue;
                    }

                    if let Some(rest) = lower
                        .strip_prefix("fts:")
                        .or_else(|| lower.strip_prefix("content:"))
                    {
                        if !negated {
                            parsed.fts.enabled = true;
                            if primary_filter.is_none() {
                                primary_filter = Some("fts:".to_string());
                            }
                        }
                        if let Some(sub) = rest.strip_prefix("ai:") {
                            parsed.fts.source = FtsSourceFilter::AiSession;
                            if !sub.is_empty() {
                                parsed.has_text_terms = true;
                                parsed.fts.include_terms.push(sub.to_string());
                            }
                        } else if let Some(sub) = rest
                            .strip_prefix("doc:")
                            .or_else(|| rest.strip_prefix("docs:"))
                        {
                            parsed.fts.source = FtsSourceFilter::KnowledgeDoc;
                            if !sub.is_empty() {
                                parsed.has_text_terms = true;
                                parsed.fts.include_terms.push(sub.to_string());
                            }
                        } else if !rest.is_empty() {
                            parsed.has_text_terms = true;
                            parsed.fts.include_terms.push(rest.to_string());
                        }
                        continue;
                    }

                    if let Some(rest) = lower
                        .strip_prefix("file:")
                        .or_else(|| lower.strip_prefix("f:"))
                    {
                        if !negated && primary_filter.is_none() {
                            primary_filter = Some("f:".to_string());
                        }
                        current.terms.push(ClauseTerm {
                            negated,
                            clause: FilterClause::Kind(KindFilter::File),
                        });
                        if !rest.is_empty() {
                            parsed.has_text_terms = true;
                            push_term_token(&mut current, false, rest);
                        }
                    } else if let Some(rest) = lower
                        .strip_prefix("folder:")
                        .or_else(|| lower.strip_prefix("d:"))
                    {
                        if !negated && primary_filter.is_none() {
                            primary_filter = Some("d:".to_string());
                        }
                        current.terms.push(ClauseTerm {
                            negated,
                            clause: FilterClause::Kind(KindFilter::Folder),
                        });
                        if !rest.is_empty() {
                            parsed.has_text_terms = true;
                            push_term_token(&mut current, false, rest);
                        }
                    } else if let Some(rest) = lower.strip_prefix("p:") {
                        if !negated && primary_filter.is_none() {
                            primary_filter = Some("p:".to_string());
                        }
                        current.terms.push(ClauseTerm {
                            negated,
                            clause: FilterClause::Kind(KindFilter::Project),
                        });
                        if !rest.is_empty() {
                            parsed.has_text_terms = true;
                            push_term_token(&mut current, false, rest);
                        }
                    } else if let Some(rest) = lower.strip_prefix("ai:") {
                        if !negated && primary_filter.is_none() {
                            primary_filter = Some("ai:".to_string());
                        }
                        current.terms.push(ClauseTerm {
                            negated,
                            clause: FilterClause::Kind(KindFilter::AiSession),
                        });
                        if !rest.is_empty() {
                            parsed.has_text_terms = true;
                            push_term_token(&mut current, false, rest);
                        }
                    } else if lower == "noext:" {
                        current.terms.push(ClauseTerm {
                            negated,
                            clause: FilterClause::NoExt,
                        });
                    } else if let Some(ext_list) = lower.strip_prefix("ext:") {
                        let exts: Vec<String> = ext_list
                            .split([';', ','])
                            .map(|e| e.trim().trim_start_matches('.').to_string())
                            .filter(|e| !e.is_empty())
                            .collect();
                        if !exts.is_empty() {
                            if !negated && primary_filter.is_none() {
                                primary_filter = Some(format!("ext:{}", exts.join(",")));
                            }
                            current.terms.push(ClauseTerm {
                                negated,
                                clause: FilterClause::Exts(exts),
                            });
                        }
                    } else if let Some(kind_val) = lower.strip_prefix("kind:") {
                        if !kind_val.is_empty() {
                            match kind_val {
                                "folder" | "dir" => current.terms.push(ClauseTerm {
                                    negated,
                                    clause: FilterClause::Kind(KindFilter::Folder),
                                }),
                                "project" | "repo" => current.terms.push(ClauseTerm {
                                    negated,
                                    clause: FilterClause::Kind(KindFilter::Project),
                                }),
                                "ai" | "session" => current.terms.push(ClauseTerm {
                                    negated,
                                    clause: FilterClause::Kind(KindFilter::AiSession),
                                }),
                                _ => {
                                    if let Some(cat) = CategoryKind::from_label(kind_val) {
                                        current.terms.push(ClauseTerm {
                                            negated,
                                            clause: FilterClause::Category(cat),
                                        });
                                    } else {
                                        parsed.warning = Some(format!("未知类别 kind:{kind_val}"));
                                    }
                                }
                            }
                        }
                    } else if let Some(size_expr) = lower.strip_prefix("size:") {
                        if !size_expr.is_empty() {
                            if let Some(range) = parse_size_range(size_expr) {
                                current.terms.push(ClauseTerm {
                                    negated,
                                    clause: FilterClause::Size(range),
                                });
                            } else {
                                parsed.warning = Some(format!("大小格式无效 size:{size_expr}"));
                            }
                        }
                    } else if let Some(dm_expr) = lower.strip_prefix("dm:") {
                        if !dm_expr.is_empty() {
                            if let Some(range) = parse_date_range(dm_expr, now_secs) {
                                current.terms.push(ClauseTerm {
                                    negated,
                                    clause: FilterClause::Modified(range),
                                });
                            } else {
                                parsed.warning = Some(format!("日期格式无效 dm:{dm_expr}"));
                            }
                        }
                    } else if let Some(in_expr) = lower.strip_prefix("in:") {
                        let norm = expand_home_prefix(in_expr);
                        if !norm.is_empty() {
                            parsed.has_text_terms = true;
                            current.terms.push(ClauseTerm {
                                negated,
                                clause: FilterClause::PathContains(norm),
                            });
                        }
                    } else if let Some(re_raw) = body
                        .strip_prefix("regex:")
                        .or_else(|| body.strip_prefix("REGEX:"))
                    {
                        if !re_raw.is_empty() {
                            parsed.has_text_terms = true;
                            match RegexBuilder::new(re_raw)
                                .case_insensitive(true)
                                .size_limit(REGEX_SIZE_LIMIT_BYTES)
                                .build()
                            {
                                Ok(re) => current.terms.push(ClauseTerm {
                                    negated,
                                    clause: FilterClause::Regex(re),
                                }),
                                Err(_) => {
                                    parsed.warning = Some("正则表达式语法无效".to_string());
                                    // Push an impossible clause so broken regex does not flood all files
                                    current.terms.push(ClauseTerm {
                                        negated: false,
                                        clause: FilterClause::Text(
                                            "\0__invalid_regex__".to_string(),
                                        ),
                                    });
                                }
                            }
                        }
                    } else {
                        let norm = expand_home_prefix(body);
                        if is_windows_drive_path(&norm) && norm.ends_with('/') {
                            parsed.has_text_terms = true;
                            current.terms.push(ClauseTerm {
                                negated,
                                clause: FilterClause::PathPrefix(norm),
                            });
                        } else if norm.ends_with('/') && norm.len() > 1 {
                            parsed.has_text_terms = true;
                            current.terms.push(ClauseTerm {
                                negated,
                                clause: FilterClause::PathContains(norm),
                            });
                        } else {
                            if !negated {
                                parsed.has_text_terms = true;
                            }
                            push_term_token(&mut current, negated, &norm);
                        }
                    }
                }
            }
        }

        if !current.terms.is_empty() {
            parsed.branches.push(current);
        }

        // Propagate sibling clauses (terms, exclusions, ai:/file:/ext:/in:) into FTS spec
        // so both `fts:ai: 线程池` and `ai: fts:线程池 !deprecated ext:md` work seamlessly.
        for branch in &parsed.branches {
            for term in &branch.terms {
                match &term.clause {
                    FilterClause::Kind(KindFilter::AiSession) if !term.negated => {
                        if parsed.fts.source == FtsSourceFilter::All {
                            parsed.fts.source = FtsSourceFilter::AiSession;
                        }
                    }
                    FilterClause::Kind(KindFilter::File) if !term.negated => {
                        if parsed.fts.source == FtsSourceFilter::All {
                            parsed.fts.source = FtsSourceFilter::KnowledgeDoc;
                        }
                    }
                    FilterClause::Exts(exts) if !term.negated => {
                        for e in exts {
                            if !parsed.fts.exts.contains(e) {
                                parsed.fts.exts.push(e.clone());
                            }
                        }
                    }
                    FilterClause::PathPrefix(p) | FilterClause::PathContains(p)
                        if !term.negated =>
                    {
                        if !parsed.fts.path_filters.contains(p) {
                            parsed.fts.path_filters.push(p.clone());
                        }
                    }
                    FilterClause::Text(t) => {
                        if term.negated {
                            if !parsed.fts.exclude_terms.contains(t) {
                                parsed.fts.exclude_terms.push(t.clone());
                            }
                        } else if !parsed.fts.include_terms.contains(t) {
                            parsed.fts.include_terms.push(t.clone());
                        }
                    }
                    _ => {}
                }
            }
        }

        parsed.active_filter = primary_filter.unwrap_or_else(|| "all".to_string());
        parsed
    }

    pub fn active_filter_label(&self) -> String {
        self.active_filter.clone()
    }
}

fn push_term_token(branch: &mut QueryBranch, negated: bool, norm: &str) {
    if norm.contains('*') || norm.contains('?') {
        branch.terms.push(ClauseTerm {
            negated,
            clause: FilterClause::Wildcard(norm.to_string()),
        });
    } else {
        branch.terms.push(ClauseTerm {
            negated,
            clause: FilterClause::Text(norm.to_string()),
        });
    }
}

/// Fast iterative glob matcher (`*` matches 0+ chars, `?` matches 1 char).
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(s) = star_idx {
            pi = s + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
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
        path.extension().map(|e| e.to_string_lossy().to_lowercase())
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
    let parent_dir = workspace_dir.clone().unwrap_or_else(|| tool_source.clone());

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

fn eval_clause(entry: &IndexedEntry, clause: &FilterClause) -> Option<(i32, &'static str)> {
    match clause {
        FilterClause::Kind(kf) => {
            let ok = match kf {
                KindFilter::File => entry.kind == ItemKind::File,
                KindFilter::Folder => {
                    entry.kind == ItemKind::Directory || entry.kind == ItemKind::Project
                }
                KindFilter::Project => entry.kind == ItemKind::Project,
                KindFilter::AiSession => entry.kind == ItemKind::AiSession,
            };
            ok.then_some((120, "类型筛选"))
        }
        FilterClause::Category(cat) => {
            if entry.kind != ItemKind::File {
                return None;
            }
            let ext = entry.ext.as_deref()?;
            cat.matches_ext(ext).then_some((150, "类别筛选"))
        }
        FilterClause::Exts(exts) => {
            let ext = entry.ext.as_deref()?;
            exts.iter().any(|e| e == ext).then_some((160, "后缀筛选"))
        }
        FilterClause::NoExt => {
            (entry.kind == ItemKind::File && entry.ext.is_none()).then_some((160, "无后缀文件"))
        }
        FilterClause::Size(range) => (entry.kind == ItemKind::File
            && range.contains(entry.size_bytes))
        .then_some((140, "大小筛选")),
        FilterClause::Modified(range) => (entry.modified_secs > 0
            && range.contains(entry.modified_secs))
        .then_some((140, "日期筛选")),
        FilterClause::PathPrefix(prefix) => {
            let trimmed = prefix.trim_end_matches('/');
            let ok = entry.path_lower == trimmed
                || entry.path_lower.starts_with(prefix)
                || entry
                    .workspace_dir
                    .as_ref()
                    .map(|w| w.replace('\\', "/").to_lowercase().starts_with(trimmed))
                    .unwrap_or(false);
            ok.then_some((240, "目录范围"))
        }
        FilterClause::PathContains(frag) => {
            let ok = entry.path_lower.contains(frag)
                || entry
                    .workspace_dir
                    .as_ref()
                    .map(|w| w.replace('\\', "/").to_lowercase().contains(frag))
                    .unwrap_or(false);
            ok.then_some((240, "目录范围"))
        }
        FilterClause::Wildcard(pat) => {
            let ok = if pat.contains('/') {
                wildcard_match(pat, &entry.path_lower)
            } else {
                wildcard_match(pat, &entry.name_lower)
            };
            ok.then_some((540, "通配符"))
        }
        FilterClause::Regex(re) => {
            if re.is_match(&entry.name) {
                Some((580, "正则命中"))
            } else if re.is_match(&entry.path) {
                Some((340, "正则路径"))
            } else {
                None
            }
        }
        FilterClause::Text(tok) => score_single_token(entry, tok),
    }
}

fn eval_negated_clause(entry: &IndexedEntry, clause: &FilterClause) -> bool {
    match clause {
        FilterClause::Text(tok) => {
            let norm = tok.replace('\\', "/");
            let hit = entry.name_lower.contains(&norm)
                || entry.path_lower.contains(&norm)
                || (entry.kind == ItemKind::AiSession && entry.search_text_lower.contains(&norm));
            !hit
        }
        other => eval_clause(entry, other).is_none(),
    }
}

fn score_branch(entry: &IndexedEntry, branch: &QueryBranch) -> Option<(i32, &'static str)> {
    // Pass 1: cheap structural & negated checks short-circuit before expensive text/regex checks.
    let mut filter_score = 0;
    let mut best_reason = "精确筛选";
    let mut best_score = -1;

    for term in &branch.terms {
        if term.negated {
            if !eval_negated_clause(entry, &term.clause) {
                return None;
            }
            continue;
        }
        match &term.clause {
            FilterClause::Kind(_)
            | FilterClause::Category(_)
            | FilterClause::Exts(_)
            | FilterClause::NoExt
            | FilterClause::Size(_)
            | FilterClause::Modified(_) => {
                let (s, r) = eval_clause(entry, &term.clause)?;
                filter_score += s;
                if s > best_score {
                    best_score = s;
                    best_reason = r;
                }
            }
            _ => {}
        }
    }

    // Pass 2: path, wildcard, regex, and fuzzy text matching.
    for term in &branch.terms {
        if term.negated {
            continue;
        }
        match &term.clause {
            FilterClause::PathPrefix(_)
            | FilterClause::PathContains(_)
            | FilterClause::Wildcard(_)
            | FilterClause::Regex(_)
            | FilterClause::Text(_) => {
                let (s, r) = eval_clause(entry, &term.clause)?;
                filter_score += s;
                if s > best_score {
                    best_score = s;
                    best_reason = r;
                }
            }
            _ => {}
        }
    }

    Some((filter_score, best_reason))
}

pub fn score_entry(
    entry: &IndexedEntry,
    parsed: &ParsedQuery,
    frecency_hits: u32,
) -> Option<(i32, &'static str)> {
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

    if parsed.branches.is_empty() {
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

    // OR semantics across branches: pick the highest-scoring matching branch.
    let mut best_branch: Option<(i32, &'static str)> = None;
    for branch in &parsed.branches {
        if let Some((b_score, b_reason)) = score_branch(entry, branch) {
            match best_branch {
                Some((cur, _)) if b_score <= cur => {}
                _ => best_branch = Some((b_score, b_reason)),
            }
        }
    }

    let (branch_score, mut reason) = best_branch?;
    if !parsed.has_text_terms && reason == "类型筛选" {
        reason = if frecency_hits > 0 {
            "高频访问"
        } else if entry.kind == ItemKind::Project {
            "Git 仓库"
        } else if entry.kind == ItemKind::AiSession {
            "最近会话"
        } else {
            "类型筛选"
        };
    }

    let total = branch_score + kind_bonus + frecency_bonus - entry.noise_penalty - depth_penalty;
    Some((total, reason))
}

// ---------------------------------------------------------------------------
// Zero-copy, Sync parallel scoring engine over CompactNode + FileIndex (MVP 1.5)
// ---------------------------------------------------------------------------

#[inline(always)]
fn ascii_eq_lower(orig: &str, needle_lower: &str) -> bool {
    let ob = orig.as_bytes();
    let nb = needle_lower.as_bytes();
    if ob.len() != nb.len() {
        return false;
    }
    ob.iter()
        .zip(nb.iter())
        .all(|(&a, &b)| a.to_ascii_lowercase() == b)
}

#[inline(always)]
fn ascii_starts_with_lower(orig: &str, needle_lower: &str) -> bool {
    let ob = orig.as_bytes();
    let nb = needle_lower.as_bytes();
    if ob.len() < nb.len() {
        return false;
    }
    ob[..nb.len()]
        .iter()
        .zip(nb.iter())
        .all(|(&a, &b)| a.to_ascii_lowercase() == b)
}

#[inline(always)]
fn ascii_contains_lower(orig: &str, needle_lower: &str) -> bool {
    let nb = needle_lower.as_bytes();
    if nb.is_empty() {
        return true;
    }
    let ob = orig.as_bytes();
    if ob.len() < nb.len() {
        return false;
    }
    let first = nb[0];
    let nlen = nb.len();
    let limit = ob.len() - nlen;
    let mut i = 0;
    while i <= limit {
        if ob[i].to_ascii_lowercase() == first {
            let mut j = 1;
            while j < nlen && ob[i + j].to_ascii_lowercase() == nb[j] {
                j += 1;
            }
            if j == nlen {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[inline(always)]
fn ascii_is_subsequence_lower(needle_lower: &str, orig: &str) -> bool {
    let nb = needle_lower.as_bytes();
    if nb.is_empty() {
        return true;
    }
    let ob = orig.as_bytes();
    if ob.len() < nb.len() {
        return false;
    }
    let mut ni = 0;
    let mut target = nb[0];
    let nlen = nb.len();
    for &b in ob {
        if b.to_ascii_lowercase() == target {
            ni += 1;
            if ni == nlen {
                return true;
            }
            target = nb[ni];
        }
    }
    false
}

#[inline]
fn name_contains_lower(
    name: &str,
    has_non_ascii: bool,
    needle_lower: &str,
    needle_is_ascii: bool,
) -> bool {
    if needle_is_ascii {
        // Safe for ALL UTF-8 strings: non-ASCII UTF-8 bytes are always >= 0x80 and never collide with ASCII.
        ascii_contains_lower(name, needle_lower)
    } else if !has_non_ascii {
        false
    } else if name.contains(needle_lower) {
        true
    } else {
        name.to_lowercase().contains(needle_lower)
    }
}

#[inline]
fn name_starts_with_lower(
    name: &str,
    has_non_ascii: bool,
    needle_lower: &str,
    needle_is_ascii: bool,
) -> bool {
    if needle_is_ascii {
        ascii_starts_with_lower(name, needle_lower)
    } else if !has_non_ascii {
        false
    } else if name.starts_with(needle_lower) {
        true
    } else {
        name.to_lowercase().starts_with(needle_lower)
    }
}

/// Zero-allocation streaming camel-case boundary initials check (matches `extract_camel_initials`).
/// Note: works identically on UTF-8 byte slices even when `name` contains non-ASCII UTF-8 bytes,
/// because all multi-byte UTF-8 bytes have high bit set (not `is_ascii_alphanumeric()`).
#[inline]
fn camel_initials_score(name: &str, has_non_ascii: bool, needle_lower: &str) -> Option<i32> {
    let nb = needle_lower.as_bytes();
    let nlen = nb.len();
    let mut buf = [0u8; 48];
    let mut len = 0usize;
    let mut prev: Option<u8> = None;

    for &b in name.as_bytes() {
        if b.is_ascii_alphanumeric() {
            let is_boundary = match prev {
                None => true,
                Some(p) if !p.is_ascii_alphanumeric() => true,
                Some(p) if p.is_ascii_lowercase() && b.is_ascii_uppercase() => true,
                Some(p) if p.is_ascii_alphabetic() && b.is_ascii_digit() => true,
                _ => false,
            };
            if is_boundary {
                let lower = b.to_ascii_lowercase();
                if len < buf.len() {
                    buf[len] = lower;
                    len += 1;
                }
            }
        }
        prev = Some(b);
    }

    if len < nlen {
        return None;
    }
    let initials = &buf[..len];
    if initials.starts_with(nb) {
        Some(500)
    } else if !has_non_ascii && initials.windows(nlen).any(|w| w == nb) {
        Some(420)
    } else {
        None
    }
}

/// Zero-allocation case-insensitive comparison of `name` against already-lowercased `other_lower`.
#[inline]
pub fn cmp_name_with_lower(
    name: &str,
    has_non_ascii: bool,
    other_lower: &str,
) -> std::cmp::Ordering {
    if !has_non_ascii && other_lower.is_ascii() {
        for (&a, &b) in name.as_bytes().iter().zip(other_lower.as_bytes().iter()) {
            let ord = a.to_ascii_lowercase().cmp(&b);
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
        }
        name.len().cmp(&other_lower.len())
    } else {
        name.chars()
            .flat_map(char::to_lowercase)
            .cmp(other_lower.chars())
    }
}

struct PathMatchSpec {
    pattern: String,
    is_ascii: bool,
    char_mask: u32,
    has_slash: bool,
    tail_after_slash: String,
    dir_matched: Option<BitSet>,
}

struct TextMatchSpec {
    path: PathMatchSpec,
    all_alnum: bool,
}

enum PreparedClause {
    Kind(KindFilter),
    Category(CategoryKind),
    ExtIds(Vec<u16>),
    NoExt,
    Size(NumericRange),
    Modified(NumericRange),
    PathPrefix {
        target_dir: Option<u32>,
        dir_matched: Option<BitSet>,
    },
    PathContains(PathMatchSpec),
    Wildcard {
        pattern: String,
        has_slash: bool,
    },
    Regex(Regex),
    Text(TextMatchSpec),
}

struct PreparedTerm {
    negated: bool,
    clause: PreparedClause,
}

struct PreparedBranch {
    impossible: bool,
    terms: Vec<PreparedTerm>,
}

/// Fully immutable, `Sync` query plan with pre-evaluated directory BitSets for parallel scanning.
pub struct PreparedCompactQuery {
    branches: Vec<PreparedBranch>,
    pub has_text_terms: bool,
    pub skip_files_entirely: bool,
    /// When single-branch query has required non-slash text terms whose `dir_matched` is empty,
    /// every matching node MUST satisfy `(char_mask & mask) == mask`, enabling an L2-cache-resident
    /// 4-byte/node pre-scan that skips `CompactNode` and `StringArena` altogether.
    pub fast_char_mask: Option<u32>,
    /// When single-branch query has a required non-ASCII text term whose `dir_matched` is empty,
    /// every matching node MUST have `FLAG_HAS_NON_ASCII` set (skips pure-ASCII filenames in 1 bit-test).
    pub require_non_ascii_name: bool,
}

impl PreparedCompactQuery {
    pub fn new(index: &FileIndex, parsed: &ParsedQuery) -> Self {
        let mut branches = Vec::with_capacity(parsed.branches.len());
        let mut scratch = String::with_capacity(128);

        for branch in &parsed.branches {
            let mut impossible = false;
            let mut terms = Vec::with_capacity(branch.terms.len());

            for term in &branch.terms {
                let prepared = match &term.clause {
                    FilterClause::Kind(kf) => {
                        if !term.negated && *kf == KindFilter::AiSession {
                            impossible = true;
                        }
                        PreparedClause::Kind(*kf)
                    }
                    FilterClause::Category(cat) => PreparedClause::Category(*cat),
                    FilterClause::Exts(exts) => {
                        let ids: Vec<u16> =
                            exts.iter().filter_map(|e| index.exts.lookup(e)).collect();
                        if !term.negated && ids.is_empty() {
                            impossible = true;
                        }
                        PreparedClause::ExtIds(ids)
                    }
                    FilterClause::NoExt => PreparedClause::NoExt,
                    FilterClause::Size(r) => PreparedClause::Size(*r),
                    FilterClause::Modified(r) => PreparedClause::Modified(*r),
                    FilterClause::PathPrefix(prefix) => {
                        let trimmed = prefix.trim_end_matches('/');
                        let target_dir = resolve_dir_prefix_target(index, trimmed);
                        if !term.negated && target_dir.is_none() {
                            impossible = true;
                        }
                        let dir_matched =
                            target_dir.map(|tid| precompute_dir_descendants(index, tid));
                        PreparedClause::PathPrefix {
                            target_dir,
                            dir_matched,
                        }
                    }
                    FilterClause::PathContains(frag) => {
                        let is_ascii = frag.is_ascii();
                        let has_slash = frag.contains('/');
                        let char_mask = if has_slash {
                            0
                        } else {
                            compute_ascii_mask(frag)
                        };
                        let tail = frag
                            .rsplit_once('/')
                            .map(|(_, t)| t.to_string())
                            .unwrap_or_default();
                        let dir_matched = if has_slash {
                            precompute_dir_contains_slash(index, frag, &mut scratch)
                        } else {
                            precompute_dir_contains_segment(index, frag, is_ascii)
                        };
                        PreparedClause::PathContains(PathMatchSpec {
                            pattern: frag.clone(),
                            is_ascii,
                            char_mask,
                            has_slash,
                            tail_after_slash: tail,
                            dir_matched,
                        })
                    }
                    FilterClause::Wildcard(pat) => PreparedClause::Wildcard {
                        pattern: pat.clone(),
                        has_slash: pat.contains('/'),
                    },
                    FilterClause::Regex(re) => PreparedClause::Regex(re.clone()),
                    FilterClause::Text(tok) => {
                        let token_norm = tok.replace('\\', "/");
                        let is_ascii = token_norm.is_ascii();
                        let all_alnum = token_norm.len() >= 2
                            && token_norm.bytes().all(|b| b.is_ascii_alphanumeric());
                        let has_slash = token_norm.contains('/');
                        let char_mask = if has_slash {
                            0
                        } else {
                            compute_ascii_mask(&token_norm)
                        };
                        let tail = token_norm
                            .rsplit_once('/')
                            .map(|(_, t)| t.to_string())
                            .unwrap_or_default();
                        let dir_matched = if has_slash {
                            precompute_dir_contains_slash(index, &token_norm, &mut scratch)
                        } else {
                            precompute_dir_contains_segment(index, &token_norm, is_ascii)
                        };
                        PreparedClause::Text(TextMatchSpec {
                            path: PathMatchSpec {
                                pattern: token_norm,
                                is_ascii,
                                char_mask,
                                has_slash,
                                tail_after_slash: tail,
                                dir_matched,
                            },
                            all_alnum,
                        })
                    }
                };
                terms.push(PreparedTerm {
                    negated: term.negated,
                    clause: prepared,
                });
            }

            terms.sort_by_key(|t| match (t.negated, &t.clause) {
                (
                    false,
                    PreparedClause::ExtIds(_)
                    | PreparedClause::NoExt
                    | PreparedClause::Kind(_)
                    | PreparedClause::Category(_)
                    | PreparedClause::Modified(_)
                    | PreparedClause::Size(_),
                ) => 0u8,
                (false, PreparedClause::PathPrefix { .. }) => 1u8,
                (
                    true,
                    PreparedClause::ExtIds(_)
                    | PreparedClause::NoExt
                    | PreparedClause::Kind(_)
                    | PreparedClause::Category(_)
                    | PreparedClause::Modified(_)
                    | PreparedClause::Size(_)
                    | PreparedClause::PathPrefix { .. },
                ) => 2u8,
                (false, PreparedClause::Text(_) | PreparedClause::PathContains(_)) => 3u8,
                (true, PreparedClause::Text(_) | PreparedClause::PathContains(_)) => 4u8,
                _ => 5u8,
            });

            branches.push(PreparedBranch { impossible, terms });
        }

        let skip_files_entirely = !branches.is_empty() && branches.iter().all(|b| b.impossible);

        let (fast_char_mask, require_non_ascii_name) =
            if branches.len() == 1 && !branches[0].impossible {
                let mut combined = 0u32;
                let mut need_non_ascii = false;
                for term in &branches[0].terms {
                    if !term.negated {
                        if let PreparedClause::Text(spec) = &term.clause {
                            if !spec.path.has_slash && spec.path.dir_matched.is_none() {
                                combined |= spec.path.char_mask;
                                if !spec.path.is_ascii {
                                    need_non_ascii = true;
                                }
                            }
                        }
                    }
                }
                ((combined != 0).then_some(combined), need_non_ascii)
            } else {
                (None, false)
            };

        Self {
            branches,
            has_text_terms: parsed.has_text_terms,
            skip_files_entirely,
            fast_char_mask,
            require_non_ascii_name,
        }
    }

    #[inline]
    pub fn is_empty_query(&self) -> bool {
        self.branches.is_empty()
    }

    #[inline]
    pub fn score_node(
        &self,
        index: &FileIndex,
        node_id: u32,
        node: &CompactNode,
        frecency_hits: u32,
        full_disk_mode: bool,
        scratch: &mut String,
    ) -> Option<(i32, &'static str)> {
        if self.branches.is_empty() {
            let frecency_bonus = (frecency_hits.saturating_mul(45)).min(450) as i32;
            let kind_bonus = match node.kind() {
                ItemKind::Project => 90,
                ItemKind::File => 15,
                ItemKind::Directory => 0,
                ItemKind::AiSession => 55,
            };
            let workspace_bonus = if full_disk_mode && node.is_workspace() {
                140
            } else {
                0
            };
            let depth_penalty = (node.depth as i32).min(15) * 4;
            let noise_penalty = node.noise_penalty();
            let base =
                200 + kind_bonus + workspace_bonus + frecency_bonus - noise_penalty - depth_penalty;
            let reason = if frecency_hits > 0 {
                "高频访问"
            } else if node.kind() == ItemKind::Project {
                "Git 仓库"
            } else {
                "最近索引"
            };
            return Some((base, reason));
        }

        let mut best_branch: Option<(i32, &'static str)> = None;
        for branch in &self.branches {
            if branch.impossible {
                continue;
            }
            if let Some((b_score, b_reason)) =
                score_prepared_branch(index, node_id, node, branch, scratch)
            {
                match best_branch {
                    Some((cur, _)) if b_score <= cur => {}
                    _ => best_branch = Some((b_score, b_reason)),
                }
            }
        }

        let (branch_score, mut reason) = best_branch?;
        let frecency_bonus = (frecency_hits.saturating_mul(45)).min(450) as i32;
        let kind_bonus = match node.kind() {
            ItemKind::Project => 90,
            ItemKind::File => 15,
            ItemKind::Directory => 0,
            ItemKind::AiSession => 55,
        };
        let workspace_bonus = if full_disk_mode && node.is_workspace() {
            140
        } else {
            0
        };
        let depth_penalty = (node.depth as i32).min(15) * 4;
        let noise_penalty = node.noise_penalty();

        if !self.has_text_terms && reason == "类型筛选" {
            reason = if frecency_hits > 0 {
                "高频访问"
            } else if node.kind() == ItemKind::Project {
                "Git 仓库"
            } else {
                "类型筛选"
            };
        }

        let total = branch_score + kind_bonus + workspace_bonus + frecency_bonus
            - noise_penalty
            - depth_penalty;
        Some((total, reason))
    }
}

fn resolve_dir_prefix_target(index: &FileIndex, trimmed_lower_slash: &str) -> Option<u32> {
    let segs = split_path_segments(Path::new(trimmed_lower_slash));
    if segs.is_empty() {
        return None;
    }
    let mut cur = NO_PARENT;
    for seg in &segs {
        cur = index.find_dir_child_pub(cur, seg)?;
    }
    Some(cur)
}

fn precompute_dir_descendants(index: &FileIndex, target_dir: u32) -> BitSet {
    let slots = index.total_slots();
    let mut visited = BitSet::new(slots);
    let mut matched = BitSet::new(slots);

    fn mark(
        index: &FileIndex,
        dir_id: u32,
        target_dir: u32,
        visited: &mut BitSet,
        matched: &mut BitSet,
        guard: u8,
    ) -> bool {
        if dir_id == NO_PARENT || guard >= 64 {
            return false;
        }
        if dir_id == target_dir {
            visited.set(dir_id as usize);
            matched.set(dir_id as usize);
            return true;
        }
        let idx = dir_id as usize;
        if visited.get(idx) {
            return matched.get(idx);
        }
        let parent = index.node(dir_id).parent_id;
        let hit = mark(index, parent, target_dir, visited, matched, guard + 1);
        visited.set(idx);
        if hit {
            matched.set(idx);
        }
        hit
    }

    for &dir_id in &index.dir_nodes {
        if !index.node(dir_id).is_tombstone() {
            mark(index, dir_id, target_dir, &mut visited, &mut matched, 0);
        }
    }
    matched
}

fn precompute_dir_contains_segment(
    index: &FileIndex,
    needle_lower: &str,
    needle_is_ascii: bool,
) -> Option<BitSet> {
    let slots = index.total_slots();
    let mut visited = BitSet::new(slots);
    let mut matched = BitSet::new(slots);
    let mut any_hit = false;

    fn mark(
        index: &FileIndex,
        dir_id: u32,
        needle_lower: &str,
        needle_is_ascii: bool,
        visited: &mut BitSet,
        matched: &mut BitSet,
        guard: u8,
    ) -> bool {
        if dir_id == NO_PARENT || guard >= 64 {
            return false;
        }
        let idx = dir_id as usize;
        if visited.get(idx) {
            return matched.get(idx);
        }
        let node = index.node(dir_id);
        let hit = if !needle_is_ascii && !node.has_non_ascii() {
            mark(
                index,
                node.parent_id,
                needle_lower,
                needle_is_ascii,
                visited,
                matched,
                guard + 1,
            )
        } else if name_contains_lower(
            index.node_name(node),
            node.has_non_ascii(),
            needle_lower,
            needle_is_ascii,
        ) {
            true
        } else {
            mark(
                index,
                node.parent_id,
                needle_lower,
                needle_is_ascii,
                visited,
                matched,
                guard + 1,
            )
        };
        visited.set(idx);
        if hit {
            matched.set(idx);
        }
        hit
    }

    for &dir_id in &index.dir_nodes {
        if !index.node(dir_id).is_tombstone()
            && mark(
                index,
                dir_id,
                needle_lower,
                needle_is_ascii,
                &mut visited,
                &mut matched,
                0,
            )
        {
            any_hit = true;
        }
    }
    any_hit.then_some(matched)
}

fn precompute_dir_contains_slash(
    index: &FileIndex,
    frag_lower: &str,
    scratch: &mut String,
) -> Option<BitSet> {
    let slots = index.total_slots();
    let mut visited = BitSet::new(slots);
    let mut matched = BitSet::new(slots);
    let mut any_hit = false;

    fn mark(
        index: &FileIndex,
        dir_id: u32,
        frag_lower: &str,
        visited: &mut BitSet,
        matched: &mut BitSet,
        scratch: &mut String,
        guard: u8,
    ) -> bool {
        if dir_id == NO_PARENT || guard >= 64 {
            return false;
        }
        let idx = dir_id as usize;
        if visited.get(idx) {
            return matched.get(idx);
        }
        let parent = index.node(dir_id).parent_id;
        let hit = if mark(
            index,
            parent,
            frag_lower,
            visited,
            matched,
            scratch,
            guard + 1,
        ) {
            true
        } else {
            index.reconstruct_path_lower_into(dir_id, scratch);
            if frag_lower.ends_with('/') {
                scratch.push('/');
            }
            scratch.contains(frag_lower)
        };
        visited.set(idx);
        if hit {
            matched.set(idx);
        }
        hit
    }

    for &dir_id in &index.dir_nodes {
        if !index.node(dir_id).is_tombstone()
            && mark(
                index,
                dir_id,
                frag_lower,
                &mut visited,
                &mut matched,
                scratch,
                0,
            )
        {
            any_hit = true;
        }
    }
    any_hit.then_some(matched)
}

#[inline]
fn node_path_contains(
    index: &FileIndex,
    node_id: u32,
    node: &CompactNode,
    spec: &PathMatchSpec,
    scratch: &mut String,
) -> bool {
    if !spec.has_slash {
        if (index.node_char_mask(node_id) & spec.char_mask) == spec.char_mask {
            let name = index.node_name(node);
            if name_contains_lower(name, node.has_non_ascii(), &spec.pattern, spec.is_ascii) {
                return true;
            }
        }
        return match spec.dir_matched.as_ref() {
            Some(bits) => node.parent_id != NO_PARENT && bits.get(node.parent_id as usize),
            None => false,
        };
    }

    if let Some(bits) = spec.dir_matched.as_ref() {
        if node.parent_id != NO_PARENT && bits.get(node.parent_id as usize) {
            return true;
        }
        if spec.pattern.ends_with('/') {
            return node.is_dir_like() && bits.get(node_id as usize);
        }
    } else if spec.pattern.ends_with('/') {
        return false;
    }

    let name = index.node_name(node);
    if spec.tail_after_slash.is_empty()
        || name_starts_with_lower(
            name,
            node.has_non_ascii(),
            &spec.tail_after_slash,
            spec.tail_after_slash.is_ascii(),
        )
    {
        index.reconstruct_path_lower_into(node_id, scratch);
        return scratch.contains(&spec.pattern);
    }

    false
}

#[inline]
fn score_compact_text(
    index: &FileIndex,
    node_id: u32,
    node: &CompactNode,
    spec: &TextMatchSpec,
    scratch: &mut String,
) -> Option<(i32, &'static str)> {
    let p = &spec.path;
    if p.has_slash {
        return node_path_contains(index, node_id, node, p, scratch).then_some((280, "路径命中"));
    }

    // 1-instruction Bloom bitmask pre-filter: skips 95%--99.9% of non-matching nodes
    // WITHOUT reading StringArena or PinyinPool!
    if (index.node_char_mask(node_id) & p.char_mask) != p.char_mask {
        if let Some(bits) = p.dir_matched.as_ref() {
            if node.parent_id != NO_PARENT && bits.get(node.parent_id as usize) {
                return Some((280, "路径命中"));
            }
        }
        return None;
    }

    let name = index.node_name(node);
    let non_ascii = node.has_non_ascii();
    let token_norm = p.pattern.as_str();

    if p.is_ascii {
        // Every exact / prefix / substring / camel-initials ASCII match is mathematically an
        // ordered subsequence of `name`. Checking subsequence once rejects false-positive Bloom
        // hits (e.g. `module_file_*.json` for `usj`) in a single tight pass instead of 3 scans.
        let is_subseq = ascii_is_subsequence_lower(token_norm, name);
        if is_subseq {
            if ascii_eq_lower(name, token_norm) {
                return Some((1000, "精确命中"));
            }
            if ascii_starts_with_lower(name, token_norm) {
                return Some((740, "前缀命中"));
            }
            if ascii_contains_lower(name, token_norm) {
                return Some((560, "文件名"));
            }
            if spec.all_alnum {
                if let Some(s) = camel_initials_score(name, non_ascii, token_norm) {
                    return Some((s, "驼峰缩写"));
                }
            }
        }
        if non_ascii && token_norm.len() >= 2 {
            if let Some((py_full, py_initials)) = index.node_pinyin(node) {
                if py_initials.starts_with(token_norm) {
                    return Some((480, "拼音首字母"));
                }
                if py_initials.contains(token_norm) {
                    return Some((420, "拼音首字母"));
                }
                if py_full.contains(token_norm) {
                    return Some((390, "拼音全拼"));
                }
            }
        }
        if let Some(bits) = p.dir_matched.as_ref() {
            if node.parent_id != NO_PARENT && bits.get(node.parent_id as usize) {
                return Some((280, "路径命中"));
            }
        }
        if is_subseq && token_norm.len() >= 2 {
            return Some((210, "模糊匹配"));
        }
        return None;
    }

    // Non-ASCII query token (e.g. searching Chinese characters directly).
    if non_ascii {
        if name == token_norm {
            return Some((1000, "精确命中"));
        }
        if name.starts_with(token_norm) {
            return Some((740, "前缀命中"));
        }
        if name.contains(token_norm) {
            return Some((560, "文件名"));
        }
        let nl = name.to_lowercase();
        if nl == token_norm {
            return Some((1000, "精确命中"));
        }
        if nl.starts_with(token_norm) {
            return Some((740, "前缀命中"));
        }
        if nl.contains(token_norm) {
            return Some((560, "文件名"));
        }
        if let Some(bits) = p.dir_matched.as_ref() {
            if node.parent_id != NO_PARENT && bits.get(node.parent_id as usize) {
                return Some((280, "路径命中"));
            }
        }
        if token_norm.chars().count() >= 2 && is_subsequence(token_norm, &nl) {
            return Some((210, "模糊匹配"));
        }
        return None;
    }

    if let Some(bits) = p.dir_matched.as_ref() {
        if node.parent_id != NO_PARENT && bits.get(node.parent_id as usize) {
            return Some((280, "路径命中"));
        }
    }
    None
}

#[inline]
fn eval_prepared_clause(
    index: &FileIndex,
    node_id: u32,
    node: &CompactNode,
    clause: &PreparedClause,
    scratch: &mut String,
) -> Option<(i32, &'static str)> {
    match clause {
        PreparedClause::Kind(kf) => {
            let ok = match kf {
                KindFilter::File => node.kind() == ItemKind::File,
                KindFilter::Folder => node.is_dir_like(),
                KindFilter::Project => node.kind() == ItemKind::Project,
                KindFilter::AiSession => false,
            };
            ok.then_some((120, "类型筛选"))
        }
        PreparedClause::Category(cat) => (node.kind() == ItemKind::File
            && index.exts.matches_category(node.ext_id, *cat))
        .then_some((150, "类别筛选")),
        PreparedClause::ExtIds(ids) => {
            (node.ext_id != NO_EXT && ids.contains(&node.ext_id)).then_some((160, "后缀筛选"))
        }
        PreparedClause::NoExt => {
            (node.kind() == ItemKind::File && node.ext_id == NO_EXT).then_some((160, "无后缀文件"))
        }
        PreparedClause::Size(range) => (node.kind() == ItemKind::File
            && range.contains(node.size_bytes))
        .then_some((140, "大小筛选")),
        PreparedClause::Modified(range) => (node.modified_secs > 0
            && range.contains(node.modified_secs as u64))
        .then_some((140, "日期筛选")),
        PreparedClause::PathPrefix {
            target_dir,
            dir_matched,
        } => {
            let tid = (*target_dir)?;
            if node_id == tid {
                return Some((240, "目录范围"));
            }
            let bits = dir_matched.as_ref()?;
            (node.parent_id != NO_PARENT && bits.get(node.parent_id as usize))
                .then_some((240, "目录范围"))
        }
        PreparedClause::PathContains(spec) => {
            node_path_contains(index, node_id, node, spec, scratch).then_some((240, "目录范围"))
        }
        PreparedClause::Wildcard { pattern, has_slash } => {
            let ok = if *has_slash {
                index.reconstruct_path_lower_into(node_id, scratch);
                wildcard_match(pattern, scratch)
            } else {
                let name = index.node_name(node);
                if pattern.is_ascii() {
                    wildcard_match_ascii_icase(pattern, name)
                } else {
                    wildcard_match(pattern, &name.to_lowercase())
                }
            };
            ok.then_some((540, "通配符"))
        }
        PreparedClause::Regex(re) => {
            let name = index.node_name(node);
            if re.is_match(name) {
                Some((580, "正则命中"))
            } else {
                index.reconstruct_path_into(node_id, scratch);
                if re.is_match(scratch) {
                    Some((340, "正则路径"))
                } else {
                    None
                }
            }
        }
        PreparedClause::Text(spec) => score_compact_text(index, node_id, node, spec, scratch),
    }
}

#[inline]
fn eval_prepared_negated(
    index: &FileIndex,
    node_id: u32,
    node: &CompactNode,
    clause: &PreparedClause,
    scratch: &mut String,
) -> bool {
    match clause {
        PreparedClause::Text(spec) => {
            !node_path_contains(index, node_id, node, &spec.path, scratch)
        }
        other => eval_prepared_clause(index, node_id, node, other, scratch).is_none(),
    }
}

#[inline]
fn score_prepared_branch(
    index: &FileIndex,
    node_id: u32,
    node: &CompactNode,
    branch: &PreparedBranch,
    scratch: &mut String,
) -> Option<(i32, &'static str)> {
    let mut filter_score = 0;
    let mut best_reason = "精确筛选";
    let mut best_score = -1;

    // Terms are pre-sorted by selectivity/cost in `PreparedCompactQuery::new`, so a single
    // short-circuiting pass replaces dual structural + text loops on every scanned node.
    for term in &branch.terms {
        if term.negated {
            if !eval_prepared_negated(index, node_id, node, &term.clause, scratch) {
                return None;
            }
        } else {
            let (s, r) = eval_prepared_clause(index, node_id, node, &term.clause, scratch)?;
            filter_score += s;
            if s > best_score {
                best_score = s;
                best_reason = r;
            }
        }
    }

    Some((filter_score, best_reason))
}

/// Zero-allocation ASCII case-insensitive wildcard glob matcher (`*` and `?`).
#[inline]
fn wildcard_match_ascii_icase(pattern_lower: &str, text: &str) -> bool {
    let p = pattern_lower.as_bytes();
    let t = text.as_bytes();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == b'?' || p[pi] == t[ti].to_ascii_lowercase()) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(s) = star_idx {
            pi = s + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}
