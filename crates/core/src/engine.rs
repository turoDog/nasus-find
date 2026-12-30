use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use crate::fs_scanner::entry_from_path;
use crate::matcher::{score_entry, ParsedQuery};
use crate::model::{EngineStats, IndexedEntry, ItemKind, SearchResponse, SearchResult};

pub const DEFAULT_RESULT_LIMIT: usize = 40;
pub const MAX_RESULT_LIMIT: usize = 100;

#[derive(Debug, Default)]
pub struct SearchEngine {
    entries: Vec<IndexedEntry>,
    path_to_idx: HashMap<String, usize>,
    frecency: HashMap<String, u32>,
    roots: Vec<String>,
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

    pub fn replace_entries(
        &mut self,
        entries: Vec<IndexedEntry>,
        roots: Vec<String>,
        elapsed_ms: u64,
    ) {
        self.path_to_idx.clear();
        self.path_to_idx.reserve(entries.len());
        for (idx, entry) in entries.iter().enumerate() {
            self.path_to_idx.insert(entry.path_lower.clone(), idx);
        }
        self.entries = entries;
        self.roots = roots;
        self.last_indexed_ms = elapsed_ms;
        self.indexing = false;
    }

    pub fn upsert_entry(&mut self, entry: IndexedEntry) {
        let key = entry.path_lower.clone();
        if let Some(&idx) = self.path_to_idx.get(&key) {
            self.entries[idx] = entry;
        } else {
            let idx = self.entries.len();
            self.entries.push(entry);
            self.path_to_idx.insert(key, idx);
        }
    }

    pub fn upsert_path(&mut self, path: &Path) {
        if let Some(entry) = entry_from_path(path) {
            self.upsert_entry(entry);
        }
    }

    pub fn remove_path(&mut self, path: &Path) {
        let key = path.to_string_lossy().replace('\\', "/").to_lowercase();
        if let Some(idx) = self.path_to_idx.remove(&key) {
            let last_idx = self.entries.len() - 1;
            self.entries.swap_remove(idx);
            if idx < last_idx {
                let moved_key = self.entries[idx].path_lower.clone();
                self.path_to_idx.insert(moved_key, idx);
            }
        }
    }

    pub fn record_open(&mut self, path: &str) {
        let key = path.replace('\\', "/").to_lowercase();
        let count = self.frecency.entry(key).or_insert(0);
        *count = count.saturating_add(1);
    }

    pub fn load_frecency(&mut self, hits: HashMap<String, u32>) {
        self.frecency = hits;
    }

    pub fn export_frecency(&self) -> HashMap<String, u32> {
        self.frecency.clone()
    }

    pub fn clear_frecency(&mut self) -> usize {
        let removed = self.frecency.len();
        self.frecency.clear();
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

        let mut scored: Vec<(i32, u64, usize, &'static str)> = Vec::new();
        for (idx, entry) in self.entries.iter().enumerate() {
            let hits = self
                .frecency
                .get(&entry.path_lower)
                .copied()
                .unwrap_or(0);
            if let Some((score, reason)) = score_entry(entry, parsed, hits) {
                scored.push((score, entry.modified_secs, idx, reason));
            }
        }

        scored.sort_unstable_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| self.entries[a.2].name_lower.cmp(&self.entries[b.2].name_lower))
        });

        let items = scored
            .into_iter()
            .take(cap)
            .map(|(score, _, idx, reason)| {
                let e = &self.entries[idx];
                SearchResult {
                    id: e.id.clone(),
                    name: e.name.clone(),
                    path: e.path.clone(),
                    parent_dir: e.parent_dir.clone(),
                    ext: e.ext.clone(),
                    kind: e.kind,
                    size_bytes: e.size_bytes,
                    modified_secs: e.modified_secs,
                    score,
                    match_reason: reason.to_string(),
                    subtitle: e.subtitle.clone(),
                    workspace_dir: e.workspace_dir.clone(),
                }
            })
            .collect();

        SearchResponse {
            items,
            total_indexed: self.entries.len(),
            elapsed_us: started.elapsed().as_micros() as u64,
            active_filter: parsed.active_filter_label(),
            query_warning: parsed.warning.clone(),
        }
    }

    pub fn stats(&self) -> EngineStats {
        let mut file_count = 0;
        let mut directory_count = 0;
        let mut project_count = 0;
        let mut session_count = 0;

        for e in &self.entries {
            match e.kind {
                ItemKind::File => file_count += 1,
                ItemKind::Directory => directory_count += 1,
                ItemKind::Project => project_count += 1,
                ItemKind::AiSession => session_count += 1,
            }
        }

        EngineStats {
            total_entries: self.entries.len(),
            file_count,
            directory_count,
            project_count,
            session_count,
            roots: self.roots.clone(),
            indexing: self.indexing,
            last_indexed_ms: self.last_indexed_ms,
        }
    }
}
