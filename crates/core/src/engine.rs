use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Instant;

use crate::compact::{CompactNode, FileIndex, IndexMemoryStats, NodeInsertMeta, NO_PARENT};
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

const INLINE_NAME_CAP: usize = 40;

/// Stack-allocated lowercase filename for <= 40-byte ASCII names (zero heap alloc during Top-K scan).
#[derive(Debug, Eq, PartialEq)]
enum TopKName {
    Inline { buf: [u8; INLINE_NAME_CAP], len: u8 },
    Heap(Box<str>),
}

impl TopKName {
    #[inline]
    fn from_name(name: &str, has_non_ascii: bool) -> Self {
        if !has_non_ascii && name.len() <= INLINE_NAME_CAP {
            let mut buf = [0u8; INLINE_NAME_CAP];
            for (dst, &src) in buf.iter_mut().zip(name.as_bytes()) {
                *dst = src.to_ascii_lowercase();
            }
            Self::Inline {
                buf,
                len: name.len() as u8,
            }
        } else {
            Self::Heap(name.to_lowercase().into_boxed_str())
        }
    }

    #[inline]
    fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Inline { buf, len } => &buf[..*len as usize],
            Self::Heap(s) => s.as_bytes(),
        }
    }

    #[inline]
    fn cmp_raw_name(&self, name: &str, has_non_ascii: bool) -> Ordering {
        match self {
            Self::Inline { buf, len } if !has_non_ascii => {
                let ob = &buf[..*len as usize];
                for (&a, &b) in name.as_bytes().iter().zip(ob.iter()) {
                    let ord = a.to_ascii_lowercase().cmp(&b);
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                name.len().cmp(&ob.len())
            }
            Self::Inline { buf, len } => {
                let s = std::str::from_utf8(&buf[..*len as usize]).unwrap_or("");
                cmp_name_with_lower(name, has_non_ascii, s)
            }
            Self::Heap(s) => cmp_name_with_lower(name, has_non_ascii, s),
        }
    }
}

impl Ord for TopKName {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        // UTF-8 byte lexicographical order is identical to Unicode scalar order.
        self.as_bytes().cmp(other.as_bytes())
    }
}

impl PartialOrd for TopKName {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Eq, PartialEq)]
struct TopKItem {
    score: i32,
    modified_secs: u64,
    name_lower: TopKName,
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

struct ScanTask {
    files: Arc<FileIndex>,
    prepared: Arc<PreparedCompactQuery>,
    frecency_by_node: Arc<HashMap<u32, u32>>,
    full_disk: bool,
    cap: usize,
    start_idx: usize,
    end_idx: usize,
    result_tx: mpsc::Sender<BinaryHeap<TopKItem>>,
}

/// Persistent, zero-`unsafe` worker pool for parallel Top-K scans over large indexes.
/// Eliminates per-keystroke OS thread creation overhead and cleanly shuts down on Drop.
struct ScanPool {
    num_threads: usize,
    queue: Arc<(Mutex<VecDeque<ScanTask>>, Condvar)>,
    shutdown: Arc<AtomicBool>,
    workers: Vec<JoinHandle<()>>,
}

impl std::fmt::Debug for ScanPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScanPool")
            .field("num_threads", &self.num_threads)
            .finish()
    }
}

impl ScanPool {
    fn new(total_threads: usize) -> Self {
        let total = total_threads.clamp(1, 8);
        let worker_count = total.saturating_sub(1);
        let queue = Arc::new((Mutex::new(VecDeque::<ScanTask>::new()), Condvar::new()));
        let shutdown = Arc::new(AtomicBool::new(false));
        let mut workers = Vec::with_capacity(worker_count);

        for idx in 0..worker_count {
            let q = Arc::clone(&queue);
            let stop = Arc::clone(&shutdown);
            if let Ok(handle) = std::thread::Builder::new()
                .name(format!("nasus-scan-{idx}"))
                .spawn(move || loop {
                    let task = {
                        let (lock, cvar) = &*q;
                        let mut guard = match lock.lock() {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                        while guard.is_empty() && !stop.load(AtomicOrdering::Acquire) {
                            guard = match cvar.wait(guard) {
                                Ok(g) => g,
                                Err(_) => return,
                            };
                        }
                        if guard.is_empty() && stop.load(AtomicOrdering::Acquire) {
                            return;
                        }
                        guard.pop_front()
                    };

                    if let Some(task) = task {
                        let heap = scan_node_slice(
                            &task.files,
                            &task.prepared,
                            &task.frecency_by_node,
                            task.full_disk,
                            task.start_idx,
                            &task.files.nodes[task.start_idx..task.end_idx],
                            task.cap,
                        );
                        let tx = task.result_tx;
                        // Release Arc clones BEFORE signaling completion so SearchEngine retains
                        // exclusive Arc ownership (strong_count == 1) once search_parsed returns.
                        drop(task.files);
                        drop(task.prepared);
                        drop(task.frecency_by_node);
                        let _ = tx.send(heap);
                    }
                })
            {
                workers.push(handle);
            }
        }

        Self {
            num_threads: workers.len() + 1,
            queue,
            shutdown,
            workers,
        }
    }

    fn scan_parallel(
        &self,
        files: &Arc<FileIndex>,
        prepared: Arc<PreparedCompactQuery>,
        frecency_by_node: &Arc<HashMap<u32, u32>>,
        full_disk: bool,
        cap: usize,
    ) -> BinaryHeap<TopKItem> {
        let total_nodes = files.nodes.len();
        let num_chunks = self.num_threads.min(total_nodes.div_ceil(8_192)).max(1);
        if num_chunks <= 1 {
            return scan_node_slice(
                files,
                &prepared,
                frecency_by_node,
                full_disk,
                0,
                &files.nodes,
                cap,
            );
        }

        let chunk_size = total_nodes.div_ceil(num_chunks);
        let first_end = chunk_size.min(total_nodes);
        let (tx, rx) = mpsc::channel();
        let mut dispatched = 0usize;

        {
            let (lock, cvar) = &*self.queue;
            if let Ok(mut guard) = lock.lock() {
                let mut start = first_end;
                while start < total_nodes {
                    let end = (start + chunk_size).min(total_nodes);
                    guard.push_back(ScanTask {
                        files: Arc::clone(files),
                        prepared: Arc::clone(&prepared),
                        frecency_by_node: Arc::clone(frecency_by_node),
                        full_disk,
                        cap,
                        start_idx: start,
                        end_idx: end,
                        result_tx: tx.clone(),
                    });
                    dispatched += 1;
                    start = end;
                }
                if dispatched > 0 {
                    cvar.notify_all();
                }
            }
        }
        drop(tx);

        // Scan chunk 0 directly on the calling thread instead of leaving it idle.
        let mut heap = scan_node_slice(
            files,
            &prepared,
            frecency_by_node,
            full_disk,
            0,
            &files.nodes[..first_end],
            cap,
        );

        for _ in 0..dispatched {
            if let Ok(partial) = rx.recv() {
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

        heap
    }
}

impl Drop for ScanPool {
    fn drop(&mut self) {
        self.shutdown.store(true, AtomicOrdering::Release);
        let (lock, cvar) = &*self.queue;
        if let Ok(_guard) = lock.lock() {
            cvar.notify_all();
        }
        for handle in self.workers.drain(..) {
            let _ = handle.join();
        }
    }
}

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
            if score < worst.score || (score == worst.score && modified_secs < worst.modified_secs)
            {
                return;
            }
            let (name, has_non_ascii) = get_name();
            if score == worst.score
                && modified_secs == worst.modified_secs
                && worst.name_lower.cmp_raw_name(name, has_non_ascii) != Ordering::Less
            {
                return;
            }
            heap.pop();
            heap.push(TopKItem {
                score,
                modified_secs,
                name_lower: TopKName::from_name(name, has_non_ascii),
                source,
                reason,
            });
            return;
        }
    }

    let (name, has_non_ascii) = get_name();
    heap.push(TopKItem {
        score,
        modified_secs,
        name_lower: TopKName::from_name(name, has_non_ascii),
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
    slice: &[CompactNode],
    cap: usize,
) -> BinaryHeap<TopKItem> {
    let mut heap = BinaryHeap::with_capacity(cap + 1);
    let mut scratch = String::with_capacity(128);
    let has_frecency = !frecency_by_node.is_empty();

    if prepared.is_empty_query() {
        let mut min_score = i32::MIN;
        let mut min_mod = 0u64;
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
            let frecency_bonus = (hits.saturating_mul(45)).min(450) as i32;
            let kind_bonus = match node.kind() {
                ItemKind::Project => 90,
                ItemKind::File => 15,
                ItemKind::Directory => 0,
                ItemKind::AiSession => 55,
            };
            let workspace_bonus = if full_disk && node.is_workspace() {
                140
            } else {
                0
            };
            let score = 200 + kind_bonus + workspace_bonus + frecency_bonus
                - node.noise_penalty()
                - (node.depth as i32).min(15) * 4;
            let mod_secs = node.modified_secs as u64;
            if score < min_score || (score == min_score && mod_secs < min_mod) {
                continue;
            }
            let reason = if hits > 0 {
                "高频访问"
            } else if node.kind() == ItemKind::Project {
                "Git 仓库"
            } else {
                "最近索引"
            };
            push_bounded(
                &mut heap,
                cap,
                score,
                mod_secs,
                || (files.node_name(node), node.has_non_ascii()),
                CandidateRef::File(node_id),
                reason,
            );
            if heap.len() == cap {
                if let Some(worst) = heap.peek() {
                    min_score = worst.score;
                    min_mod = worst.modified_secs;
                }
            }
        }
        return heap;
    }

    if let Some(fast_mask) = prepared.fast_char_mask {
        let masks = &files.char_masks[start_idx..start_idx + slice.len()];
        let need_non_ascii = prepared.require_non_ascii_name;
        for (offset, &mask) in masks.iter().enumerate() {
            if (mask & fast_mask) != fast_mask {
                continue;
            }
            let node = &slice[offset];
            if !node.is_searchable() || (need_non_ascii && !node.has_non_ascii()) {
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

    if prepared.require_non_ascii_name {
        for (offset, node) in slice.iter().enumerate() {
            if !node.has_non_ascii() || !node.is_searchable() {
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
                    || (files.node_name(node), true),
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
    files: Arc<FileIndex>,
    sessions: Vec<IndexedEntry>,
    session_path_to_idx: HashMap<String, usize>,
    frecency: Arc<HashMap<String, u32>>,
    frecency_by_node: Arc<HashMap<u32, u32>>,
    scan_pool: OnceLock<ScanPool>,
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
        let files_mut = Arc::make_mut(&mut self.files);
        for delta in deltas {
            if files_mut.apply_usn_delta(delta) {
                applied += 1;
            }
        }
        if applied > 0 {
            if let Some(old_to_new) = files_mut.maybe_auto_compact() {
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

        self.files = Arc::new(files);
        self.sessions = sessions;
        self.roots = roots;
        self.last_indexed_ms = elapsed_ms;
        self.indexing = false;
        self.rebuild_frecency_node_map();
        if self.files.nodes.len() >= PARALLEL_SCAN_THRESHOLD {
            let _ = self.ensure_scan_pool();
        }
    }

    fn ensure_scan_pool(&self) -> &ScanPool {
        self.scan_pool.get_or_init(|| {
            let threads = std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .clamp(1, 8);
            ScanPool::new(threads)
        })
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
        let is_ws = !self.full_disk_mode;
        if let Some(node_id) = Arc::make_mut(&mut self.files).upsert_path_fields(
            Path::new(&entry.path),
            NodeInsertMeta {
                kind: entry.kind,
                size_bytes: entry.size_bytes,
                modified_secs: entry.modified_secs,
                volume_id: 0,
                is_workspace: is_ws,
            },
        ) {
            if let Some(&hits) = self.frecency.get(&key) {
                Arc::make_mut(&mut self.frecency_by_node).insert(node_id, hits);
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

        let files_mut = Arc::make_mut(&mut self.files);
        if files_mut.remove_path(path) {
            if let Some(old_to_new) = files_mut.maybe_auto_compact() {
                self.remap_frecency_nodes(&old_to_new);
            }
        }
    }

    pub fn compact_files(&mut self) {
        let old_to_new = Arc::make_mut(&mut self.files).compact();
        self.remap_frecency_nodes(&old_to_new);
    }

    fn remap_frecency_nodes(&mut self, old_to_new: &[u32]) {
        let mut remapped = HashMap::with_capacity(self.frecency_by_node.len());
        for (&old_id, &hits) in self.frecency_by_node.iter() {
            if let Some(&new_id) = old_to_new.get(old_id as usize) {
                if new_id != NO_PARENT {
                    remapped.insert(new_id, hits);
                }
            }
        }
        self.frecency_by_node = Arc::new(remapped);
    }

    fn rebuild_frecency_node_map(&mut self) {
        self.frecency_by_node = Arc::new(self.files.resolve_frecency_batch(&self.frecency));
    }

    pub fn record_open(&mut self, path: &str) {
        let key = path.replace('\\', "/").to_lowercase();
        let new_hits = {
            let count = Arc::make_mut(&mut self.frecency).entry(key).or_insert(0);
            *count = count.saturating_add(1);
            *count
        };

        if let Some(node_id) = self.files.find_node_by_path(Path::new(path)) {
            Arc::make_mut(&mut self.frecency_by_node).insert(node_id, new_hits);
        }
    }

    pub fn load_frecency(&mut self, hits: HashMap<String, u32>) {
        self.frecency = Arc::new(hits);
        self.rebuild_frecency_node_map();
    }

    pub fn frecency(&self) -> &HashMap<String, u32> {
        &self.frecency
    }

    /// O(1) zero-copy shared snapshot of the frecency map for lock-free FTS/async persistence.
    pub fn frecency_arc(&self) -> Arc<HashMap<String, u32>> {
        Arc::clone(&self.frecency)
    }

    pub fn export_frecency(&self) -> HashMap<String, u32> {
        (*self.frecency).clone()
    }

    pub fn clear_frecency(&mut self) -> usize {
        let removed = self.frecency.len();
        self.frecency = Arc::new(HashMap::new());
        self.frecency_by_node = Arc::new(HashMap::new());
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

    pub fn search_parsed(&self, parsed: &ParsedQuery, limit: usize) -> SearchResponse {
        let started = Instant::now();
        let cap = if limit == 0 {
            DEFAULT_RESULT_LIMIT
        } else {
            limit.min(MAX_RESULT_LIMIT)
        };

        let mut heap: BinaryHeap<TopKItem> = BinaryHeap::with_capacity(cap + 1);

        // 1. Hot scan over compact 32-byte file/dir/project nodes (persistent pool for large indexes).
        if !self.files.is_empty() {
            let prepared = PreparedCompactQuery::new(&self.files, parsed);
            if !prepared.skip_files_entirely {
                let nodes = &self.files.nodes;
                if nodes.len() < PARALLEL_SCAN_THRESHOLD {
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
                    let pool = self.ensure_scan_pool();
                    heap = pool.scan_parallel(
                        &self.files,
                        Arc::new(prepared),
                        &self.frecency_by_node,
                        self.full_disk_mode,
                        cap,
                    );
                }
            }
        }

        // 2. Scan separate AI sessions pool (typically < 2,000 entries).
        for (idx, session) in self.sessions.iter().enumerate() {
            let hits = self.frecency.get(&session.path_lower).copied().unwrap_or(0);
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
