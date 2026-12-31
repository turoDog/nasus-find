use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::path::Path;
use std::time::Instant;

use crate::compact::{FileIndex, IndexMemoryStats, NodeInsertMeta, NO_PARENT};
use crate::fs_scanner::entry_from_path;
use crate::matcher::{cmp_name_with_lower, score_entry, ParsedQuery, PreparedCompactQuery};
use crate::model::{EngineStats, IndexedEntry, ItemKind, SearchResponse, SearchResult};
use crate::protocol::UsnDeltaRecord;

pub const DEFAULT_RESULT_LIMIT: usize = 40;
pub const MAX_RESULT_LIMIT: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CandidateRef {
    File(u32),
    Session(usize),
}

#[derive(Debug, Eq, PartialEq)]
struct TopKItem {
    score: i32,
    modified_secs: u64,
    name_lower: String,
    source: CandidateRef,
    reason: &'static str,
}

// Reversed Ord so BinaryHeap acts as a bounded Min-Heap where peek() is the WORST kept candidate.
impl Ord for TopKItem {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .score
            .cmp(&self.score)
            .then_with(|| other.modified_secs.cmp(&self.modified_secs))
            .then_with(|| self.name_lower.cmp(&other.name_lower))
    }
}

impl PartialOrd for TopKItem {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

const PARALLEL_SCAN_THRESHOLD: usize = 32_768;

#[inline]
fn push_bounded<'a>(
    heap: &mut BinaryHeap<TopKItem>,
    cap: usize,
    score: i32,
    modified_secs: u64,
    get_name: impl FnOnce() -> (&'a str, bool),
    source: CandidateRef,
    reason: &'static str,
) {
    if heap.len() == cap {
        if let Some(worst) = heap.peek() {
            if score < worst.score
                || (score == worst.score && modified_secs < worst.modified_secs)
            {
                return;
            }
            let (name, has_non_ascii) = get_name();
            if score == worst.score
                && modified_secs == worst.modified_secs
                && cmp_name_with_lower(name, has_non_ascii, &worst.name_lower) != Ordering::Less
            {
                return;
            }
            heap.pop();
            heap.push(TopKItem {
                score,
                modified_secs,
                name_lower: name.to_lowercase(),
                source,
                reason,
            });
            return;
        }
    }

    let (name, _) = get_name();
    heap.push(TopKItem {
        score,
        modified_secs,
        name_lower: name.to_lowercase(),
        source,
        reason,
    });
}

fn scan_node_slice(
    files: &FileIndex,
    prepared: &PreparedCompactQuery,
    frecency_by_node: &HashMap<u32, u32>,
    full_disk: bool,
    start_idx: usize,
    slice: &[crate::compact::CompactNode],
    cap: usize,
) -> BinaryHeap<TopKItem> {
    let mut heap = BinaryHeap::with_capacity(cap + 1);
    let mut scratch = String::with_capacity(128);
    let has_frecency = !frecency_by_node.is_empty();

    if let Some(fast_mask) = prepared.fast_char_mask {
        let masks = &files.char_masks[start_idx..start_idx + slice.len()];
        for (offset, &mask) in masks.iter().enumerate() {
            if (mask & fast_mask) != fast_mask {
                continue;
            }
            let node = &slice[offset];
            if !node.is_searchable() {
                continue;
            }
            let node_id = (start_idx + offset) as u32;
            let hits = if has_frecency {
                frecency_by_node.get(&node_id).copied().unwrap_or(0)
            } else {
                0
            };
            if let Some((score, reason)) =
                prepared.score_node(files, node_id, node, hits, full_disk, &mut scratch)
            {
                push_bounded(
                    &mut heap,
                    cap,
                    score,
                    node.modified_secs as u64,
                    || (files.node_name(node), node.has_non_ascii()),
                    CandidateRef::File(node_id),
                    reason,
                );
            }
        }
        return heap;
    }

    for (offset, node) in slice.iter().enumerate() {
        if !node.is_searchable() {
            continue;
        }
        let node_id = (start_idx + offset) as u32;
        let hits = if has_frecency {
            frecency_by_node.get(&node_id).copied().unwrap_or(0)
        } else {
            0
        };
        if let Some((score, reason)) =
            prepared.score_node(files, node_id, node, hits, full_disk, &mut scratch)
        {
            push_bounded(
                &mut heap,
                cap,
                score,
                node.modified_secs as u64,
                || (files.node_name(node), node.has_non_ascii()),
                CandidateRef::File(node_id),
                reason,
            );
        }
    }
    heap
}

#[derive(Debug, Default)]
pub struct SearchEngine {
    files: FileIndex,
    sessions: Vec<IndexedEntry>,
    session_path_to_idx: HashMap<String, usize>,
    frecency: HashMap<String, u32>,
    frecency_by_node: HashMap<u32, u32>,
    roots: Vec<String>,
    full_disk_mode: bool,
    ntfs_connected: bool,
    indexing: bool,
    last_indexed_ms: u64,
}

impl SearchEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_indexing(&mut self, indexing: bool) {
        self.indexing = indexing;
    }

    pub fn set_full_disk_mode(&mut self, enabled: bool) {
        self.full_disk_mode = enabled;
    }

    pub fn is_full_disk_mode(&self) -> bool {
        self.full_disk_mode
    }

    pub fn set_ntfs_connected(&mut self, connected: bool) {
        self.ntfs_connected = connected;
    }

    pub fn apply_usn_deltas(&mut self, deltas: &[UsnDeltaRecord]) -> usize {
        let mut applied = 0;
        for delta in deltas {
            if self.files.apply_usn_delta(delta) {
                applied += 1;
            }
        }
        if applied > 0 {
            if let Some(old_to_new) = self.files.maybe_auto_compact() {
                self.remap_frecency_nodes(&old_to_new);
            }
        }
        applied
    }

    /// Replace the entire index from pre-built compact `FileIndex` and AI sessions (zero fat DTO overhead).
    pub fn replace_compact_index(
        &mut self,
        mut files: FileIndex,
        sessions: Vec<IndexedEntry>,
        roots: Vec<String>,
        elapsed_ms: u64,
    ) {
        files.mark_workspace_roots(&roots);
        files.shrink_to_fit();

        self.session_path_to_idx.clear();
        self.session_path_to_idx.reserve(sessions.len());
        for (idx, s) in sessions.iter().enumerate() {
            self.session_path_to_idx.insert(s.path_lower.clone(), idx);
        }

        self.files = files;
        self.sessions = sessions;
        self.roots = roots;
        self.last_indexed_ms = elapsed_ms;
        self.indexing = false;
        self.rebuild_frecency_node_map();
    }

    /// Compatibility ingestion API: splits file/project entries into compact `FileIndex`
    /// and AI session entries into `SessionIndex`.
    pub fn replace_entries(
        &mut self,
        entries: Vec<IndexedEntry>,
        roots: Vec<String>,
        elapsed_ms: u64,
    ) {
        let mut files = FileIndex::with_capacity(entries.len(), entries.len().saturating_mul(20));
        let mut sessions = Vec::new();

        for entry in entries {
            if entry.kind == ItemKind::AiSession {
                sessions.push(entry);
            } else {
                files.upsert_path_fields(
                    Path::new(&entry.path),
                    NodeInsertMeta {
                        kind: entry.kind,
                        size_bytes: entry.size_bytes,
                        modified_secs: entry.modified_secs,
                        volume_id: 0,
                        is_workspace: false,
                    },
                );
            }
        }

        self.replace_compact_index(files, sessions, roots, elapsed_ms);
    }

    pub fn upsert_entry(&mut self, entry: IndexedEntry) {
        if entry.kind == ItemKind::AiSession {
            let key = entry.path_lower.clone();
            if let Some(&idx) = self.session_path_to_idx.get(&key) {
                self.sessions[idx] = entry;
            } else {
                let idx = self.sessions.len();
                self.sessions.push(entry);
                self.session_path_to_idx.insert(key, idx);
            }
            return;
        }

        let key = entry.path_lower.clone();
        if let Some(node_id) = self.files.upsert_path_fields(
            Path::new(&entry.path),
            NodeInsertMeta {
                kind: entry.kind,
                size_bytes: entry.size_bytes,
                modified_secs: entry.modified_secs,
                volume_id: 0,
                is_workspace: !self.full_disk_mode,
            },
        ) {
            if let Some(&hits) = self.frecency.get(&key) {
                self.frecency_by_node.insert(node_id, hits);
            }
        }
    }

    pub fn upsert_path(&mut self, path: &Path) {
        if let Some(entry) = entry_from_path(path) {
            self.upsert_entry(entry);
        }
    }

    pub fn remove_path(&mut self, path: &Path) {
        let key = path.to_string_lossy().replace('\\', "/").to_lowercase();
        if let Some(idx) = self.session_path_to_idx.remove(&key) {
            let last_idx = self.sessions.len() - 1;
            self.sessions.swap_remove(idx);
            if idx < last_idx {
                let moved_key = self.sessions[idx].path_lower.clone();
                self.session_path_to_idx.insert(moved_key, idx);
            }
            return;
        }

        if self.files.remove_path(path) {
            if let Some(old_to_new) = self.files.maybe_auto_compact() {
                self.remap_frecency_nodes(&old_to_new);
            }
        }
    }

    pub fn compact_files(&mut self) {
        let old_to_new = self.files.compact();
        self.remap_frecency_nodes(&old_to_new);
    }

    fn remap_frecency_nodes(&mut self, old_to_new: &[u32]) {
        let mut remapped = HashMap::with_capacity(self.frecency_by_node.len());
        for (old_id, hits) in self.frecency_by_node.drain() {
            if let Some(&new_id) = old_to_new.get(old_id as usize) {
                if new_id != NO_PARENT {
                    remapped.insert(new_id, hits);
                }
            }
        }
        self.frecency_by_node = remapped;
    }

    fn rebuild_frecency_node_map(&mut self) {
        self.frecency_by_node = self.files.resolve_frecency_batch(&self.frecency);
    }

    pub fn record_open(&mut self, path: &str) {
        let key = path.replace('\\', "/").to_lowercase();
        let count = self.frecency.entry(key).or_insert(0);
        *count = count.saturating_add(1);
        let new_hits = *count;

        if let Some(node_id) = self.files.find_node_by_path(Path::new(path)) {
            self.frecency_by_node.insert(node_id, new_hits);
        }
    }

    pub fn load_frecency(&mut self, hits: HashMap<String, u32>) {
        self.frecency = hits;
        self.rebuild_frecency_node_map();
    }

    pub fn export_frecency(&self) -> HashMap<String, u32> {
        self.frecency.clone()
    }

    pub fn clear_frecency(&mut self) -> usize {
        let removed = self.frecency.len();
        self.frecency.clear();
        self.frecency_by_node.clear();
        removed
    }

    pub fn frecency_count(&self) -> usize {
        self.frecency.len()
    }

    pub fn search(&self, raw_query: &str, limit: usize) -> SearchResponse {
        let parsed = ParsedQuery::parse(raw_query);
        self.search_parsed(&parsed, limit)
    }

    pub fn search_at(&self, raw_query: &str, limit: usize, now_secs: u64) -> SearchResponse {
        let parsed = ParsedQuery::parse_at(raw_query, now_secs);
        self.search_parsed(&parsed, limit)
    }

    fn search_parsed(&self, parsed: &ParsedQuery, limit: usize) -> SearchResponse {
        let started = Instant::now();
        let cap = if limit == 0 {
            DEFAULT_RESULT_LIMIT
        } else {
            limit.min(MAX_RESULT_LIMIT)
        };

        let mut heap: BinaryHeap<TopKItem> = BinaryHeap::with_capacity(cap + 1);

        // 1. Hot scan over compact 32-byte file/dir/project nodes (parallelized for large indexes).
        if !self.files.is_empty() {
            let prepared = PreparedCompactQuery::new(&self.files, parsed);
            if !prepared.skip_files_entirely {
                let nodes = &self.files.nodes;
                let num_threads = if nodes.len() >= PARALLEL_SCAN_THRESHOLD {
                    std::thread::available_parallelism()
                        .map(|n| n.get())
                        .unwrap_or(4)
                        .clamp(1, 8)
                } else {
                    1
                };

                if num_threads <= 1 {
                    heap = scan_node_slice(
                        &self.files,
                        &prepared,
                        &self.frecency_by_node,
                        self.full_disk_mode,
                        0,
                        nodes,
                        cap,
                    );
                } else {
                    let chunk_size = nodes.len().div_ceil(num_threads);
                    let files_ref = &self.files;
                    let prepared_ref = &prepared;
                    let frecency_ref = &self.frecency_by_node;
                    let full_disk = self.full_disk_mode;

                    let partials: Vec<BinaryHeap<TopKItem>> = std::thread::scope(|s| {
                        let mut handles = Vec::with_capacity(num_threads);
                        for (chunk_idx, chunk) in nodes.chunks(chunk_size).enumerate() {
                            let start_idx = chunk_idx * chunk_size;
                            handles.push(s.spawn(move || {
                                scan_node_slice(
                                    files_ref,
                                    prepared_ref,
                                    frecency_ref,
                                    full_disk,
                                    start_idx,
                                    chunk,
                                    cap,
                                )
                            }));
                        }
                        handles
                            .into_iter()
                            .filter_map(|h| h.join().ok())
                            .collect()
                    });

                    for partial in partials {
                        for item in partial {
                            if heap.len() < cap {
                                heap.push(item);
                            } else if let Some(worst) = heap.peek() {
                                if item < *worst {
                                    heap.pop();
                                    heap.push(item);
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. Scan separate AI sessions pool (typically < 2,000 entries).
        for (idx, session) in self.sessions.iter().enumerate() {
            let hits = self
                .frecency
                .get(&session.path_lower)
                .copied()
                .unwrap_or(0);
            if let Some((score, reason)) = score_entry(session, parsed, hits) {
                push_bounded(
                    &mut heap,
                    cap,
                    score,
                    session.modified_secs,
                    || (&session.name, !session.name.is_ascii()),
                    CandidateRef::Session(idx),
                    reason,
                );
            }
        }

        // Drain Top-K winners and sort best-first.
        let mut winners = heap.into_vec();
        winners.sort_unstable_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.modified_secs.cmp(&a.modified_secs))
                .then_with(|| a.name_lower.cmp(&b.name_lower))
        });

        let items = winners
            .into_iter()
            .map(|w| match w.source {
                CandidateRef::File(node_id) => {
                    let node = self.files.node(node_id);
                    let path = self.files.reconstruct_path(node_id);
                    let parent_dir = self.files.reconstruct_parent_dir(node_id);
                    let kind = node.kind();
                    SearchResult {
                        id: path.clone(),
                        name: self.files.node_name(node).to_string(),
                        path,
                        parent_dir,
                        ext: self.files.node_ext(node).map(str::to_string),
                        kind,
                        size_bytes: node.size_bytes,
                        modified_secs: node.modified_secs as u64,
                        score: w.score,
                        match_reason: w.reason.to_string(),
                        subtitle: if kind == ItemKind::Project {
                            Some("Git 仓库".to_string())
                        } else {
                            None
                        },
                        workspace_dir: None,
                        snippet: None,
                    }
                }
                CandidateRef::Session(idx) => {
                    let e = &self.sessions[idx];
                    SearchResult {
                        id: e.id.clone(),
                        name: e.name.clone(),
                        path: e.path.clone(),
                        parent_dir: e.parent_dir.clone(),
                        ext: e.ext.clone(),
                        kind: e.kind,
                        size_bytes: e.size_bytes,
                        modified_secs: e.modified_secs,
                        score: w.score,
                        match_reason: w.reason.to_string(),
                        subtitle: e.subtitle.clone(),
                        workspace_dir: e.workspace_dir.clone(),
                        snippet: None,
                    }
                }
            })
            .collect();

        SearchResponse {
            items,
            total_indexed: self.files.len() + self.sessions.len(),
            elapsed_us: started.elapsed().as_micros() as u64,
            active_filter: parsed.active_filter_label(),
            query_warning: parsed.warning.clone(),
        }
    }

    pub fn stats(&self) -> EngineStats {
        EngineStats {
            total_entries: self.files.len() + self.sessions.len(),
            file_count: self.files.file_count(),
            directory_count: self.files.directory_count(),
            project_count: self.files.project_count(),
            session_count: self.sessions.len(),
            roots: self.roots.clone(),
            indexing: self.indexing,
            last_indexed_ms: self.last_indexed_ms,
            index_mode: if self.full_disk_mode {
                "full_disk".to_string()
            } else {
                "workspace".to_string()
            },
            ntfs_connected: self.ntfs_connected,
            fts_enabled: false,
            fts_doc_count: 0,
            fts_indexing: false,
            fts_last_indexed_ms: 0,
        }
    }

    pub fn memory_usage(&self) -> IndexMemoryStats {
        let sessions_bytes = self.sessions.capacity() * std::mem::size_of::<IndexedEntry>()
            + self
                .sessions
                .iter()
                .map(|s| {
                    s.id.capacity()
                        + s.name.capacity()
                        + s.name_lower.capacity()
                        + s.pinyin_full.capacity()
                        + s.pinyin_initials.capacity()
                        + s.camel_initials.capacity()
                        + s.path.capacity()
                        + s.path_lower.capacity()
                        + s.parent_dir.capacity()
                        + s.search_text_lower.capacity()
                        + s.subtitle.as_ref().map_or(0, String::capacity)
                        + s.workspace_dir.as_ref().map_or(0, String::capacity)
                })
                .sum::<usize>();
        self.files.memory_stats(sessions_bytes)
    }
}
