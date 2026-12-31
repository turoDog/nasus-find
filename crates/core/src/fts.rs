use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Instant, UNIX_EPOCH};

use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};
use tantivy::collector::TopDocs;
use tantivy::directory::MmapDirectory;
use tantivy::query::{AllQuery, BooleanQuery, BoostQuery, Occur, Query, TermQuery};
use tantivy::schema::{
    Field, IndexRecordOption, Schema, TantivyDocument, TextFieldIndexing, TextOptions, Value, FAST,
    INDEXED, STORED, STRING,
};
use tantivy::snippet::SnippetGenerator;
use tantivy::tokenizer::{Token, TokenStream, Tokenizer};
use tantivy::{DocAddress, Index, IndexReader, Order, ReloadPolicy, Term};

use crate::ai_sessions::{
    collect_ai_session_candidates_in_home, collect_default_ai_session_candidates,
    read_ai_session_full_doc, AiSessionCandidate,
};
use crate::matcher::{FtsQuerySpec, FtsSourceFilter};
use crate::model::{ItemKind, SearchResponse, SearchResult, SnippetPart};
use crate::storage::normalize_root_key;

pub const FTS_SCHEMA_VERSION: u32 = 1;
pub const FTS_WRITER_BUDGET_BYTES: usize = 15_000_000;
pub const MAX_KNOWLEDGE_FILE_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_KNOWLEDGE_DOCS: usize = 20_000;
const FTS_TOKENIZER_NAME: &str = "nasus_cjk_mixed";
const MANIFEST_FILE_NAME: &str = "manifest.json";
const SOURCE_AI_SESSION: &str = "ai_session";
const SOURCE_KNOWLEDGE_DOC: &str = "knowledge_doc";

const SKIP_DIR_NAMES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".next",
    ".nuxt",
    "__pycache__",
    ".venv",
    ".gradle",
    ".idea",
    ".tmp",
];

const KNOWLEDGE_TEXT_EXTS: &[&str] = &[
    "md", "markdown", "mdx", "txt", "org", "rst", "adoc", "tex", "json", "toml", "yaml", "yml",
    "xml", "ini", "conf", "cfg", "env", "csv", "tsv", "log", "sql", "rs", "ts", "tsx", "js", "jsx",
    "mjs", "cjs", "java", "kt", "kts", "py", "go", "c", "h", "cpp", "cc", "hpp", "cs", "rb", "php",
    "swift", "scala", "sh", "bash", "ps1", "bat", "cmd", "html", "htm", "css", "scss", "less",
    "vue", "svelte",
];

// ---------------------------------------------------------------------------
// Zero-dictionary CJK Bigram/Unigram + ASCII Mixed Tokenizer
// ---------------------------------------------------------------------------

#[inline]
fn is_cjk_ideograph(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xF900..=0xFAFF
            | 0x3040..=0x309F
            | 0x30A0..=0x30FF
            | 0xAC00..=0xD7AF
            | 0x20000..=0x2A6DF
    )
}

#[derive(Clone, Default)]
pub struct CjkMixedTokenizer {
    tokens: Vec<Token>,
}

pub struct CjkMixedTokenStream<'a> {
    tokens: &'a mut [Token],
    index: usize,
}

impl TokenStream for CjkMixedTokenStream<'_> {
    fn advance(&mut self) -> bool {
        if self.index < self.tokens.len() {
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn token(&self) -> &Token {
        &self.tokens[self.index - 1]
    }

    fn token_mut(&mut self) -> &mut Token {
        &mut self.tokens[self.index - 1]
    }
}

/// Produce strictly monotonic (`offset_from` and `offset_to` both non-decreasing) tokens
/// in a single streaming pass (zero intermediate `Vec<(usize, char)>` allocation):
/// - ASCII/Latin alphanumeric words -> lowercased word token
/// - CJK sequences -> Unigram + adjacent Bigram at each character offset
///
/// Monotonicity guarantees full safety with Tantivy `SnippetGenerator` fragment slicing.
fn emit_index_tokens(text: &str, out: &mut Vec<Token>) {
    out.clear();
    let mut iter = text.char_indices().peekable();
    let mut position = 0usize;

    while let Some((start_byte, ch)) = iter.next() {
        if is_cjk_ideograph(ch) {
            let mut cur_b = start_byte;
            let mut cur_c = ch;
            loop {
                let cur_end = cur_b + cur_c.len_utf8();
                out.push(Token {
                    offset_from: cur_b,
                    offset_to: cur_end,
                    position,
                    text: cur_c.to_string(),
                    position_length: 1,
                });

                if let Some(&(next_b, next_c)) = iter.peek() {
                    if is_cjk_ideograph(next_c) {
                        let next_end = next_b + next_c.len_utf8();
                        let mut bi = String::with_capacity(cur_c.len_utf8() + next_c.len_utf8());
                        bi.push(cur_c);
                        bi.push(next_c);
                        out.push(Token {
                            offset_from: cur_b,
                            offset_to: next_end,
                            position,
                            text: bi,
                            position_length: 2,
                        });
                        position += 1;
                        iter.next();
                        cur_b = next_b;
                        cur_c = next_c;
                        continue;
                    }
                }
                position += 1;
                break;
            }
        } else if ch.is_alphanumeric() {
            let mut end_byte = start_byte + ch.len_utf8();
            let mut word = String::with_capacity(16);
            for lc in ch.to_lowercase() {
                word.push(lc);
            }
            while let Some(&(b, c)) = iter.peek() {
                if c.is_alphanumeric() && !is_cjk_ideograph(c) {
                    end_byte = b + c.len_utf8();
                    if word.len() <= 64 {
                        for lc in c.to_lowercase() {
                            word.push(lc);
                        }
                    }
                    iter.next();
                } else {
                    break;
                }
            }
            if !word.is_empty() && word.len() <= 64 {
                out.push(Token {
                    offset_from: start_byte,
                    offset_to: end_byte,
                    position,
                    text: word,
                    position_length: 1,
                });
                position += 1;
            }
        }
    }
}

/// Query-side tokenizer:
/// - CJK sequences of length >= 2 emit ONLY Bigrams (eliminates single-char noise & keeps highlights exact)
/// - CJK sequences of length == 1 emit Unigram (single-char search still works!)
/// - Non-CJK alphanumeric words emit lowercased word tokens
pub fn tokenize_fts_query_terms(text: &str) -> Vec<String> {
    let mut iter = text.chars().peekable();
    let mut terms = Vec::new();

    while let Some(ch) = iter.next() {
        if is_cjk_ideograph(ch) {
            let mut prev = ch;
            let mut emitted_bigram = false;
            while let Some(&next) = iter.peek() {
                if is_cjk_ideograph(next) {
                    iter.next();
                    let mut bi = String::with_capacity(prev.len_utf8() + next.len_utf8());
                    bi.push(prev);
                    bi.push(next);
                    terms.push(bi);
                    prev = next;
                    emitted_bigram = true;
                } else {
                    break;
                }
            }
            if !emitted_bigram {
                terms.push(prev.to_string());
            }
        } else if ch.is_alphanumeric() {
            let mut word = String::with_capacity(16);
            for lc in ch.to_lowercase() {
                word.push(lc);
            }
            while let Some(&c) = iter.peek() {
                if c.is_alphanumeric() && !is_cjk_ideograph(c) {
                    iter.next();
                    if word.len() <= 64 {
                        for lc in c.to_lowercase() {
                            word.push(lc);
                        }
                    }
                } else {
                    break;
                }
            }
            if !word.is_empty() && word.len() <= 64 {
                terms.push(word);
            }
        }
    }

    terms
}

impl Tokenizer for CjkMixedTokenizer {
    type TokenStream<'a> = CjkMixedTokenStream<'a>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> Self::TokenStream<'a> {
        emit_index_tokens(text, &mut self.tokens);
        CjkMixedTokenStream {
            tokens: &mut self.tokens,
            index: 0,
        }
    }
}

// ---------------------------------------------------------------------------
// Schema, Manifest & Knowledge File Helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct FtsFields {
    path_key: Field,
    path: Field,
    parent_dir: Field,
    name: Field,
    body: Field,
    source_kind: Field,
    subtitle: Field,
    workspace_dir: Field,
    ext: Field,
    modified_secs: Field,
    size_bytes: Field,
}

fn build_schema() -> (Schema, FtsFields) {
    let mut builder = Schema::builder();
    let text_indexing = TextFieldIndexing::default()
        .set_tokenizer(FTS_TOKENIZER_NAME)
        .set_index_option(IndexRecordOption::WithFreqsAndPositions);
    let text_opts = TextOptions::default()
        .set_indexing_options(text_indexing)
        .set_stored();

    let path_key = builder.add_text_field("path_key", STRING | STORED);
    let path = builder.add_text_field("path", STORED);
    let parent_dir = builder.add_text_field("parent_dir", STORED);
    let name = builder.add_text_field("name", text_opts.clone());
    let body = builder.add_text_field("body", text_opts);
    let source_kind = builder.add_text_field("source_kind", STRING | STORED);
    let subtitle = builder.add_text_field("subtitle", STORED);
    let workspace_dir = builder.add_text_field("workspace_dir", STORED);
    let ext = builder.add_text_field("ext", STRING | STORED);
    let modified_secs = builder.add_u64_field("modified_secs", INDEXED | STORED | FAST);
    let size_bytes = builder.add_u64_field("size_bytes", STORED);

    let schema = builder.build();
    let fields = FtsFields {
        path_key,
        path,
        parent_dir,
        name,
        body,
        source_kind,
        subtitle,
        workspace_dir,
        ext,
        modified_secs,
        size_bytes,
    };
    (schema, fields)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct DocFingerprint {
    modified_secs: u64,
    size_bytes: u64,
    source_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FtsManifest {
    schema_version: u32,
    docs: HashMap<String, DocFingerprint>,
}

impl Default for FtsManifest {
    fn default() -> Self {
        Self {
            schema_version: FTS_SCHEMA_VERSION,
            docs: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FtsSyncReport {
    pub total_docs: usize,
    pub added_or_updated: usize,
    pub removed: usize,
    pub skipped_unchanged: usize,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct FtsStats {
    pub doc_count: usize,
    pub index_dir: String,
    pub index_bytes: u64,
    pub last_indexed_ms: u64,
}

pub fn is_supported_knowledge_file(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    KNOWLEDGE_TEXT_EXTS.contains(&lower.as_str())
}

fn modified_unix_secs(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn read_text_file_safe(path: &Path, max_bytes: u64) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut buf = Vec::with_capacity(max_bytes.min(64 * 1024) as usize);
    file.take(max_bytes).read_to_end(&mut buf).ok()?;
    if buf.is_empty() {
        return None;
    }
    // Reject binary files masquerading with a text extension.
    let probe = &buf[..buf.len().min(4096)];
    if probe.contains(&0u8) {
        return None;
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn dir_size_bytes(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            } else if meta.is_dir() {
                total = total.saturating_add(dir_size_bytes(&entry.path()));
            }
        }
    }
    total
}

fn load_manifest(dir: &Path) -> Option<FtsManifest> {
    let raw = fs::read_to_string(dir.join(MANIFEST_FILE_NAME)).ok()?;
    let m: FtsManifest = serde_json::from_str(&raw).ok()?;
    if m.schema_version != FTS_SCHEMA_VERSION {
        return None;
    }
    Some(m)
}

fn save_manifest(dir: &Path, manifest: &FtsManifest) -> Result<(), String> {
    let path = dir.join(MANIFEST_FILE_NAME);
    let tmp = dir.join("manifest.json.tmp");
    let json = serde_json::to_string(manifest).map_err(|e| format!("序列化 FTS 清单失败：{e}"))?;
    fs::write(&tmp, json).map_err(|e| format!("写入 FTS 清单失败：{e}"))?;
    if fs::rename(&tmp, &path).is_err() {
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path).map_err(|e| format!("更新 FTS 清单失败：{e}"))?;
    }
    Ok(())
}

fn collapse_ranges(ranges: &[Range<usize>]) -> Vec<Range<usize>> {
    if ranges.is_empty() {
        return Vec::new();
    }
    let mut sorted = ranges.to_vec();
    sorted.sort_unstable_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(sorted.len());
    for r in sorted {
        if r.start >= r.end {
            continue;
        }
        if let Some(last) = merged.last_mut() {
            if r.start <= last.end {
                if r.end > last.end {
                    last.end = r.end;
                }
                continue;
            }
        }
        merged.push(r);
    }
    merged
}

fn clean_snippet_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_ws = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

fn snippet_to_parts(fragment: &str, highlighted: &[Range<usize>]) -> Option<Vec<SnippetPart>> {
    if fragment.trim().is_empty() {
        return None;
    }
    let merged = collapse_ranges(highlighted);
    if merged.is_empty() {
        return None;
    }

    let mut parts = Vec::with_capacity(merged.len() * 2 + 1);
    let mut cursor = 0usize;
    let flen = fragment.len();

    for r in merged {
        let start = r.start.min(flen);
        let end = r.end.min(flen);
        if start > cursor && fragment.is_char_boundary(cursor) && fragment.is_char_boundary(start) {
            let text = clean_snippet_whitespace(&fragment[cursor..start]);
            if !text.is_empty() {
                parts.push(SnippetPart { text, hit: false });
            }
        }
        if end > start && fragment.is_char_boundary(start) && fragment.is_char_boundary(end) {
            let text = clean_snippet_whitespace(&fragment[start..end]);
            if !text.is_empty() {
                parts.push(SnippetPart { text, hit: true });
            }
        }
        cursor = end;
    }

    if cursor < flen && fragment.is_char_boundary(cursor) {
        let text = clean_snippet_whitespace(&fragment[cursor..flen]);
        if !text.is_empty() {
            parts.push(SnippetPart { text, hit: false });
        }
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts)
    }
}

fn collect_knowledge_candidates(roots: &[PathBuf], max_docs: usize) -> Vec<(PathBuf, u64, u64)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for root in roots {
        if !root.exists() {
            continue;
        }

        let walker = WalkBuilder::new(root)
            .hidden(false)
            .git_ignore(true)
            .git_global(false)
            .git_exclude(true)
            .max_depth(Some(8))
            .filter_entry(|entry| {
                if entry.depth() == 0 {
                    return true;
                }
                let name = entry.file_name().to_string_lossy();
                if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    return !SKIP_DIR_NAMES
                        .iter()
                        .any(|skip| name.eq_ignore_ascii_case(skip));
                }
                true
            })
            .build();

        for dent in walker.flatten() {
            if dent.depth() == 0 {
                continue;
            }
            if out.len() >= max_docs {
                return out;
            }
            let path = dent.path();
            if !dent.file_type().map(|t| t.is_file()).unwrap_or(false) {
                continue;
            }
            if !is_supported_knowledge_file(path) {
                continue;
            }
            let Ok(meta) = dent.metadata() else {
                continue;
            };
            let size = meta.len();
            if size == 0 || size > MAX_KNOWLEDGE_FILE_BYTES {
                continue;
            }
            let key = normalize_root_key(&path.to_string_lossy());
            if !seen.insert(key) {
                continue;
            }
            out.push((path.to_path_buf(), size, modified_unix_secs(&meta)));
        }
    }

    out
}

// ---------------------------------------------------------------------------
// FtsEngine: On-disk Mmap Reader + Ephemeral 15 MB IndexWriter
// ---------------------------------------------------------------------------

struct WriteState {
    manifest: FtsManifest,
    last_indexed_ms: u64,
}

pub struct FtsEngine {
    index_dir: PathBuf,
    index: Index,
    reader: IndexReader,
    fields: FtsFields,
    write_state: Mutex<WriteState>,
}

struct KnowledgeFileMeta {
    path: PathBuf,
    size_bytes: u64,
    modified_secs: u64,
}

impl FtsEngine {
    /// Open or create the on-disk Tantivy index in `index_dir`.
    /// Automatically wipes and recreates the directory if an incompatible or corrupted index is found.
    pub fn open_or_create(index_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(index_dir).map_err(|e| format!("创建全文索引目录失败：{e}"))?;
        let (schema, fields) = build_schema();

        let existing_manifest = load_manifest(index_dir);
        let try_open = || -> Result<Index, String> {
            let dir =
                MmapDirectory::open(index_dir).map_err(|e| format!("打开全文索引目录失败：{e}"))?;
            Index::open_or_create(dir, schema.clone())
                .map_err(|e| format!("初始化 Tantivy 索引失败：{e}"))
        };

        let (index, manifest) = match (existing_manifest, try_open()) {
            (Some(m), Ok(idx)) => (idx, m),
            (_, Ok(idx)) => {
                // First run or manifest version mismatch: reset cleanly so manifest & index stay in sync.
                drop(idx);
                Self::wipe_dir(index_dir)?;
                let dir = MmapDirectory::open(index_dir)
                    .map_err(|e| format!("重建全文索引目录失败：{e}"))?;
                let fresh = Index::create_in_dir(index_dir, schema.clone())
                    .or_else(|_| Index::open_or_create(dir, schema.clone()))
                    .map_err(|e| format!("创建全新 Tantivy 索引失败：{e}"))?;
                let m = FtsManifest::default();
                let _ = save_manifest(index_dir, &m);
                (fresh, m)
            }
            (_, Err(_)) => {
                Self::wipe_dir(index_dir)?;
                let fresh = Index::create_in_dir(index_dir, schema.clone())
                    .map_err(|e| format!("自愈重建 Tantivy 索引失败：{e}"))?;
                let m = FtsManifest::default();
                let _ = save_manifest(index_dir, &m);
                (fresh, m)
            }
        };

        index
            .tokenizers()
            .register(FTS_TOKENIZER_NAME, CjkMixedTokenizer::default());

        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()
            .map_err(|e| format!("创建 Tantivy Reader 失败：{e}"))?;

        Ok(Self {
            index_dir: index_dir.to_path_buf(),
            index,
            reader,
            fields,
            write_state: Mutex::new(WriteState {
                manifest,
                last_indexed_ms: 0,
            }),
        })
    }

    fn wipe_dir(dir: &Path) -> Result<(), String> {
        if let Ok(entries) = fs::read_dir(dir) {
            for ent in entries.flatten() {
                let p = ent.path();
                if p.is_dir() {
                    let _ = fs::remove_dir_all(&p);
                } else {
                    let _ = fs::remove_file(&p);
                }
            }
        }
        fs::create_dir_all(dir).map_err(|e| format!("重置全文索引目录失败：{e}"))
    }

    fn build_knowledge_doc(
        &self,
        path: &Path,
        size_bytes: u64,
        modified_secs: u64,
    ) -> Option<TantivyDocument> {
        let body = read_text_file_safe(path, MAX_KNOWLEDGE_FILE_BYTES)?;
        let path_str = path.to_string_lossy().into_owned();
        let path_key = normalize_root_key(&path_str);
        let name = path.file_name()?.to_string_lossy().into_owned();
        let parent_dir = path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();

        let mut doc = TantivyDocument::new();
        doc.add_text(self.fields.path_key, &path_key);
        doc.add_text(self.fields.path, &path_str);
        doc.add_text(self.fields.parent_dir, &parent_dir);
        doc.add_text(self.fields.name, &name);
        doc.add_text(self.fields.body, &body);
        doc.add_text(self.fields.source_kind, SOURCE_KNOWLEDGE_DOC);
        doc.add_text(self.fields.subtitle, "知识库");
        doc.add_text(self.fields.workspace_dir, "");
        doc.add_text(self.fields.ext, &ext);
        doc.add_u64(self.fields.modified_secs, modified_secs);
        doc.add_u64(self.fields.size_bytes, size_bytes);
        Some(doc)
    }

    fn build_ai_doc(&self, candidate: &AiSessionCandidate) -> Option<TantivyDocument> {
        let full = read_ai_session_full_doc(candidate)?;
        let path_str = full.path.to_string_lossy().into_owned();
        let path_key = normalize_root_key(&path_str);
        let parent_dir = full
            .workspace_dir
            .clone()
            .unwrap_or_else(|| full.tool_source.clone());

        let mut doc = TantivyDocument::new();
        doc.add_text(self.fields.path_key, &path_key);
        doc.add_text(self.fields.path, &path_str);
        doc.add_text(self.fields.parent_dir, &parent_dir);
        doc.add_text(self.fields.name, &full.title);
        doc.add_text(self.fields.body, &full.body);
        doc.add_text(self.fields.source_kind, SOURCE_AI_SESSION);
        doc.add_text(self.fields.subtitle, &full.tool_source);
        doc.add_text(
            self.fields.workspace_dir,
            full.workspace_dir.as_deref().unwrap_or(""),
        );
        doc.add_text(self.fields.ext, "");
        doc.add_u64(self.fields.modified_secs, full.modified_secs);
        doc.add_u64(self.fields.size_bytes, full.size_bytes);
        Some(doc)
    }

    /// Incrementally synchronize AI sessions (from default user home) and configured knowledge roots.
    pub fn sync_default_sources(
        &self,
        knowledge_roots: &[PathBuf],
        include_ai_sessions: bool,
        max_ai_sessions: usize,
        force_rebuild: bool,
    ) -> Result<FtsSyncReport, String> {
        let ai_candidates = if include_ai_sessions {
            collect_default_ai_session_candidates(max_ai_sessions)
        } else {
            Vec::new()
        };
        self.sync_sources(knowledge_roots, &ai_candidates, force_rebuild)
    }

    /// Incrementally synchronize AI sessions from a specific home directory (useful for isolated tests).
    pub fn sync_sources_with_home(
        &self,
        knowledge_roots: &[PathBuf],
        ai_home: Option<&Path>,
        max_ai_sessions: usize,
        force_rebuild: bool,
    ) -> Result<FtsSyncReport, String> {
        let ai_candidates = ai_home
            .map(|h| collect_ai_session_candidates_in_home(h, max_ai_sessions))
            .unwrap_or_default();
        self.sync_sources(knowledge_roots, &ai_candidates, force_rebuild)
    }

    /// Core incremental synchronization:
    /// - Skips unchanged files completely (0 disk reads, 0 writer allocation when nothing changed)
    /// - Allocates a single-threaded 15 MB `IndexWriter` only when diffs exist, commits, and drops it immediately
    pub fn sync_sources(
        &self,
        knowledge_roots: &[PathBuf],
        ai_candidates: &[AiSessionCandidate],
        force_rebuild: bool,
    ) -> Result<FtsSyncReport, String> {
        let started = Instant::now();
        let knowledge_candidates =
            collect_knowledge_candidates(knowledge_roots, MAX_KNOWLEDGE_DOCS);

        let mut guard = self
            .write_state
            .lock()
            .map_err(|_| "FTS 写锁异常".to_string())?;

        // Build desired key map to compute exact diff.
        let mut desired_keys: HashSet<String> =
            HashSet::with_capacity(ai_candidates.len() + knowledge_candidates.len());

        let mut ai_to_upsert: Vec<&AiSessionCandidate> = Vec::new();
        let mut skipped = 0usize;

        for cand in ai_candidates {
            let key = normalize_root_key(&cand.path.to_string_lossy());
            desired_keys.insert(key.clone());
            let fp = DocFingerprint {
                modified_secs: cand.modified_secs,
                size_bytes: cand.size_bytes,
                source_kind: SOURCE_AI_SESSION.to_string(),
            };
            if !force_rebuild && guard.manifest.docs.get(&key) == Some(&fp) {
                skipped += 1;
            } else {
                ai_to_upsert.push(cand);
            }
        }

        let mut docs_to_upsert: Vec<(PathBuf, u64, u64)> = Vec::new();
        for (path, size, mtime) in &knowledge_candidates {
            let key = normalize_root_key(&path.to_string_lossy());
            if !desired_keys.insert(key.clone()) {
                continue;
            }
            let fp = DocFingerprint {
                modified_secs: *mtime,
                size_bytes: *size,
                source_kind: SOURCE_KNOWLEDGE_DOC.to_string(),
            };
            if !force_rebuild && guard.manifest.docs.get(&key) == Some(&fp) {
                skipped += 1;
            } else {
                docs_to_upsert.push((path.clone(), *size, *mtime));
            }
        }

        let keys_to_remove: Vec<String> = if force_rebuild {
            Vec::new()
        } else {
            guard
                .manifest
                .docs
                .keys()
                .filter(|k| !desired_keys.contains(*k))
                .cloned()
                .collect()
        };

        let needs_write = force_rebuild
            || !ai_to_upsert.is_empty()
            || !docs_to_upsert.is_empty()
            || !keys_to_remove.is_empty();

        let mut added_or_updated = 0usize;
        let removed = keys_to_remove.len();

        if needs_write {
            // Allocate single-threaded 15 MB IndexWriter only during commit and drop immediately afterwards.
            let mut writer = self
                .index
                .writer_with_num_threads(1, FTS_WRITER_BUDGET_BYTES)
                .map_err(|e| format!("创建 Tantivy IndexWriter 失败：{e}"))?;

            if force_rebuild {
                let _ = writer.delete_all_documents();
                guard.manifest.docs.clear();
            } else {
                for key in &keys_to_remove {
                    writer.delete_term(Term::from_field_text(self.fields.path_key, key));
                    guard.manifest.docs.remove(key);
                }
            }

            for cand in ai_to_upsert {
                let key = normalize_root_key(&cand.path.to_string_lossy());
                if !force_rebuild {
                    writer.delete_term(Term::from_field_text(self.fields.path_key, &key));
                }
                if let Some(doc) = self.build_ai_doc(cand) {
                    if writer.add_document(doc).is_ok() {
                        guard.manifest.docs.insert(
                            key,
                            DocFingerprint {
                                modified_secs: cand.modified_secs,
                                size_bytes: cand.size_bytes,
                                source_kind: SOURCE_AI_SESSION.to_string(),
                            },
                        );
                        added_or_updated += 1;
                    }
                } else {
                    guard.manifest.docs.remove(&key);
                }
            }

            for (path, size, mtime) in docs_to_upsert {
                let key = normalize_root_key(&path.to_string_lossy());
                if !force_rebuild {
                    writer.delete_term(Term::from_field_text(self.fields.path_key, &key));
                }
                if let Some(doc) = self.build_knowledge_doc(&path, size, mtime) {
                    if writer.add_document(doc).is_ok() {
                        guard.manifest.docs.insert(
                            key,
                            DocFingerprint {
                                modified_secs: mtime,
                                size_bytes: size,
                                source_kind: SOURCE_KNOWLEDGE_DOC.to_string(),
                            },
                        );
                        added_or_updated += 1;
                    }
                } else {
                    guard.manifest.docs.remove(&key);
                }
            }

            writer
                .commit()
                .map_err(|e| format!("提交 Tantivy 全文索引失败：{e}"))?;
            // Explicitly drop writer to release its 15 MB memory arena immediately.
            drop(writer);

            let _ = save_manifest(&self.index_dir, &guard.manifest);
            let _ = self.reader.reload();
        }

        let elapsed_ms = started.elapsed().as_millis() as u64;
        guard.last_indexed_ms = elapsed_ms;
        let total_docs = guard.manifest.docs.len();

        Ok(FtsSyncReport {
            total_docs,
            added_or_updated,
            removed,
            skipped_unchanged: skipped,
            elapsed_ms,
        })
    }

    /// Incrementally apply a batch of filesystem changes inside configured knowledge roots.
    pub fn apply_knowledge_paths(&self, changed_paths: &[PathBuf]) -> Result<usize, String> {
        if changed_paths.is_empty() {
            return Ok(0);
        }

        let mut guard = self
            .write_state
            .lock()
            .map_err(|_| "FTS 写锁异常".to_string())?;

        let mut ops: Vec<(String, Option<KnowledgeFileMeta>)> = Vec::new();
        let mut seen = HashSet::new();

        for path in changed_paths {
            let key = normalize_root_key(&path.to_string_lossy());
            if !seen.insert(key.clone()) {
                continue;
            }
            if path.is_file() && is_supported_knowledge_file(path) {
                if let Ok(meta) = fs::metadata(path) {
                    let size = meta.len();
                    let mtime = modified_unix_secs(&meta);
                    if size > 0 && size <= MAX_KNOWLEDGE_FILE_BYTES {
                        let fp = DocFingerprint {
                            modified_secs: mtime,
                            size_bytes: size,
                            source_kind: SOURCE_KNOWLEDGE_DOC.to_string(),
                        };
                        if guard.manifest.docs.get(&key) != Some(&fp) {
                            ops.push((
                                key,
                                Some(KnowledgeFileMeta {
                                    path: path.clone(),
                                    size_bytes: size,
                                    modified_secs: mtime,
                                }),
                            ));
                        }
                        continue;
                    }
                }
            }
            if guard.manifest.docs.contains_key(&key) {
                ops.push((key, None));
            }
        }

        if ops.is_empty() {
            return Ok(0);
        }

        let mut writer = self
            .index
            .writer_with_num_threads(1, FTS_WRITER_BUDGET_BYTES)
            .map_err(|e| format!("创建增量 IndexWriter 失败：{e}"))?;

        let mut count = 0usize;
        for (key, maybe_file) in ops {
            writer.delete_term(Term::from_field_text(self.fields.path_key, &key));
            if let Some(meta) = maybe_file {
                if let Some(doc) =
                    self.build_knowledge_doc(&meta.path, meta.size_bytes, meta.modified_secs)
                {
                    if writer.add_document(doc).is_ok() {
                        guard.manifest.docs.insert(
                            key,
                            DocFingerprint {
                                modified_secs: meta.modified_secs,
                                size_bytes: meta.size_bytes,
                                source_kind: SOURCE_KNOWLEDGE_DOC.to_string(),
                            },
                        );
                        count += 1;
                    }
                } else {
                    guard.manifest.docs.remove(&key);
                    count += 1;
                }
            } else {
                guard.manifest.docs.remove(&key);
                count += 1;
            }
        }

        writer
            .commit()
            .map_err(|e| format!("提交增量 FTS 更新失败：{e}"))?;
        drop(writer);

        let _ = save_manifest(&self.index_dir, &guard.manifest);
        let _ = self.reader.reload();
        Ok(count)
    }

    pub fn stats(&self) -> FtsStats {
        let (doc_count, last_indexed_ms) = self
            .write_state
            .lock()
            .map(|g| (g.manifest.docs.len(), g.last_indexed_ms))
            .unwrap_or((0, 0));
        FtsStats {
            doc_count,
            index_dir: self.index_dir.to_string_lossy().into_owned(),
            index_bytes: dir_size_bytes(&self.index_dir),
            last_indexed_ms,
        }
    }

    pub fn doc_count(&self) -> usize {
        self.write_state
            .lock()
            .map(|g| g.manifest.docs.len())
            .unwrap_or(0)
    }

    pub fn last_indexed_ms(&self) -> u64 {
        self.write_state
            .lock()
            .map(|g| g.last_indexed_ms)
            .unwrap_or(0)
    }

    /// Execute full-text search with BM25 scoring, Frecency boost, and structured highlight snippets.
    pub fn search(
        &self,
        spec: &FtsQuerySpec,
        frecency: &HashMap<String, u32>,
        limit: usize,
    ) -> SearchResponse {
        let started = Instant::now();
        let cap = if limit == 0 { 40 } else { limit.min(100) };
        let searcher = self.reader.searcher();
        let total_indexed = searcher.num_docs() as usize;

        if total_indexed == 0 {
            return SearchResponse {
                items: Vec::new(),
                total_indexed: 0,
                elapsed_us: started.elapsed().as_micros() as u64,
                active_filter: "fts:".to_string(),
                query_warning: None,
            };
        }

        let mut clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();
        let mut body_highlight_clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();
        let mut name_highlight_clauses: Vec<(Occur, Box<dyn Query>)> = Vec::new();

        match spec.source {
            FtsSourceFilter::AiSession => {
                clauses.push((
                    Occur::Must,
                    Box::new(TermQuery::new(
                        Term::from_field_text(self.fields.source_kind, SOURCE_AI_SESSION),
                        IndexRecordOption::Basic,
                    )),
                ));
            }
            FtsSourceFilter::KnowledgeDoc => {
                clauses.push((
                    Occur::Must,
                    Box::new(TermQuery::new(
                        Term::from_field_text(self.fields.source_kind, SOURCE_KNOWLEDGE_DOC),
                        IndexRecordOption::Basic,
                    )),
                ));
            }
            FtsSourceFilter::All => {}
        }

        if !spec.exts.is_empty() {
            let ext_sub: Vec<(Occur, Box<dyn Query>)> = spec
                .exts
                .iter()
                .map(|e| {
                    (
                        Occur::Should,
                        Box::new(TermQuery::new(
                            Term::from_field_text(self.fields.ext, &e.to_ascii_lowercase()),
                            IndexRecordOption::Basic,
                        )) as Box<dyn Query>,
                    )
                })
                .collect();
            clauses.push((Occur::Must, Box::new(BooleanQuery::new(ext_sub))));
        }

        let mut has_positive_terms = false;
        for raw_term in &spec.include_terms {
            let tokens = tokenize_fts_query_terms(raw_term);
            for tok in tokens {
                has_positive_terms = true;
                let name_q: Box<dyn Query> = Box::new(BoostQuery::new(
                    Box::new(TermQuery::new(
                        Term::from_field_text(self.fields.name, &tok),
                        IndexRecordOption::WithFreqs,
                    )),
                    2.5,
                ));
                let body_q: Box<dyn Query> = Box::new(TermQuery::new(
                    Term::from_field_text(self.fields.body, &tok),
                    IndexRecordOption::WithFreqs,
                ));

                clauses.push((
                    Occur::Must,
                    Box::new(BooleanQuery::new(vec![
                        (Occur::Should, name_q),
                        (Occur::Should, body_q),
                    ])),
                ));

                body_highlight_clauses.push((
                    Occur::Should,
                    Box::new(TermQuery::new(
                        Term::from_field_text(self.fields.body, &tok),
                        IndexRecordOption::Basic,
                    )),
                ));
                name_highlight_clauses.push((
                    Occur::Should,
                    Box::new(TermQuery::new(
                        Term::from_field_text(self.fields.name, &tok),
                        IndexRecordOption::Basic,
                    )),
                ));
            }
        }

        for raw_excl in &spec.exclude_terms {
            let tokens = tokenize_fts_query_terms(raw_excl);
            if tokens.is_empty() {
                continue;
            }
            // Exclude a document when all tokens of the excluded term appear together in name or body.
            let sub: Vec<(Occur, Box<dyn Query>)> = tokens
                .into_iter()
                .map(|tok| {
                    let nq: Box<dyn Query> = Box::new(TermQuery::new(
                        Term::from_field_text(self.fields.name, &tok),
                        IndexRecordOption::Basic,
                    ));
                    let bq: Box<dyn Query> = Box::new(TermQuery::new(
                        Term::from_field_text(self.fields.body, &tok),
                        IndexRecordOption::Basic,
                    ));
                    (
                        Occur::Must,
                        Box::new(BooleanQuery::new(vec![
                            (Occur::Should, nq),
                            (Occur::Should, bq),
                        ])) as Box<dyn Query>,
                    )
                })
                .collect();
            clauses.push((Occur::MustNot, Box::new(BooleanQuery::new(sub))));
        }

        if !has_positive_terms {
            clauses.push((Occur::Must, Box::new(AllQuery)));
        }

        let main_query: Box<dyn Query> = if clauses.len() == 1 && clauses[0].0 == Occur::Must {
            clauses.pop().unwrap().1
        } else {
            Box::new(BooleanQuery::new(clauses))
        };

        let fetch_limit = (cap * 3).max(60);
        let top_docs: Vec<(f32, DocAddress)> = if has_positive_terms {
            match searcher.search(
                &*main_query,
                &TopDocs::with_limit(fetch_limit).order_by_score(),
            ) {
                Ok(docs) => docs,
                Err(_) => {
                    return SearchResponse {
                        items: Vec::new(),
                        total_indexed,
                        elapsed_us: started.elapsed().as_micros() as u64,
                        active_filter: "fts:".to_string(),
                        query_warning: Some("全文查询执行失败".to_string()),
                    };
                }
            }
        } else {
            match searcher.search(
                &*main_query,
                &TopDocs::with_limit(fetch_limit).order_by_u64_field("modified_secs", Order::Desc),
            ) {
                Ok(docs) => docs.into_iter().map(|(_, addr)| (0.0f32, addr)).collect(),
                Err(_) => {
                    return SearchResponse {
                        items: Vec::new(),
                        total_indexed,
                        elapsed_us: started.elapsed().as_micros() as u64,
                        active_filter: "fts:".to_string(),
                        query_warning: Some("全文查询执行失败".to_string()),
                    };
                }
            }
        };

        let body_snippet_gen = if !body_highlight_clauses.is_empty() {
            let hl_q = BooleanQuery::new(body_highlight_clauses);
            SnippetGenerator::create(&searcher, &hl_q, self.fields.body)
                .ok()
                .map(|mut g| {
                    g.set_max_num_chars(240);
                    g
                })
        } else {
            None
        };

        let name_snippet_gen = if !name_highlight_clauses.is_empty() {
            let hl_q = BooleanQuery::new(name_highlight_clauses);
            SnippetGenerator::create(&searcher, &hl_q, self.fields.name)
                .ok()
                .map(|mut g| {
                    g.set_max_num_chars(160);
                    g
                })
        } else {
            None
        };

        let mut candidates: Vec<(DocAddress, SearchResult)> = Vec::with_capacity(top_docs.len());
        for (bm25_score, doc_addr) in top_docs {
            let Ok(doc) = searcher.doc::<TantivyDocument>(doc_addr) else {
                continue;
            };
            let path = doc
                .get_first(self.fields.path)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            if path.is_empty() {
                continue;
            }
            let path_norm = path.replace('\\', "/").to_lowercase();
            if !spec.path_filters.is_empty()
                && !spec.path_filters.iter().all(|pf| path_norm.contains(pf))
            {
                continue;
            }

            let name = doc
                .get_first(self.fields.name)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let parent_dir = doc
                .get_first(self.fields.parent_dir)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            let source_kind = doc
                .get_first(self.fields.source_kind)
                .and_then(|v| v.as_str())
                .unwrap_or(SOURCE_KNOWLEDGE_DOC);
            let subtitle = doc
                .get_first(self.fields.subtitle)
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let workspace_dir = doc
                .get_first(self.fields.workspace_dir)
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let ext = doc
                .get_first(self.fields.ext)
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let modified_secs = doc
                .get_first(self.fields.modified_secs)
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let size_bytes = doc
                .get_first(self.fields.size_bytes)
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

            let kind = if source_kind == SOURCE_AI_SESSION {
                ItemKind::AiSession
            } else {
                ItemKind::File
            };

            let frecency_hits = frecency.get(&path_norm).copied().unwrap_or(0);
            let frecency_bonus = (frecency_hits.saturating_mul(40)).min(360) as i32;
            let base_score = if has_positive_terms {
                380 + (bm25_score * 100.0).round() as i32
            } else {
                200
            };

            let match_reason = if !has_positive_terms {
                if kind == ItemKind::AiSession {
                    "全文会话"
                } else {
                    "知识库文档"
                }
            } else if kind == ItemKind::AiSession {
                "全文对话"
            } else {
                "正文命中"
            };

            candidates.push((
                doc_addr,
                SearchResult {
                    id: path.clone(),
                    name,
                    path,
                    parent_dir,
                    ext,
                    kind,
                    size_bytes,
                    modified_secs,
                    score: base_score + frecency_bonus,
                    match_reason: match_reason.to_string(),
                    subtitle,
                    workspace_dir,
                    snippet: None,
                },
            ));
        }

        if has_positive_terms {
            candidates.sort_unstable_by(|(_, a), (_, b)| {
                b.score
                    .cmp(&a.score)
                    .then_with(|| b.modified_secs.cmp(&a.modified_secs))
                    .then_with(|| a.name.cmp(&b.name))
            });
        } else {
            candidates.sort_unstable_by(|(_, a), (_, b)| {
                b.modified_secs
                    .cmp(&a.modified_secs)
                    .then_with(|| b.score.cmp(&a.score))
            });
        }
        candidates.truncate(cap);

        // Generate highlighted snippets ONLY for the surviving <= cap winners (avoids re-tokenizing
        // discarded over-fetched documents).
        let need_snippets = body_snippet_gen.is_some() || name_snippet_gen.is_some();
        let results: Vec<SearchResult> = candidates
            .into_iter()
            .map(|(doc_addr, mut item)| {
                if need_snippets {
                    if let Ok(doc) = searcher.doc::<TantivyDocument>(doc_addr) {
                        item.snippet = body_snippet_gen
                            .as_ref()
                            .and_then(|gen| {
                                let s = gen.snippet_from_doc(&doc);
                                snippet_to_parts(s.fragment(), s.highlighted())
                            })
                            .or_else(|| {
                                name_snippet_gen.as_ref().and_then(|gen| {
                                    let s = gen.snippet_from_doc(&doc);
                                    snippet_to_parts(s.fragment(), s.highlighted())
                                })
                            });
                    }
                }
                item
            })
            .collect();

        SearchResponse {
            items: results,
            total_indexed,
            elapsed_us: started.elapsed().as_micros() as u64,
            active_filter: "fts:".to_string(),
            query_warning: None,
        }
    }
}
