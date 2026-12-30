use std::collections::HashMap;
use std::path::{Component, Path};

use pinyin::ToPinyin;
use serde::{Deserialize, Serialize};

use crate::matcher::{extract_pinyin, CategoryKind};
use crate::model::ItemKind;
use crate::protocol::{mask_frn, NtfsRecord, UsnDeltaKind, UsnDeltaRecord, VolumeInfo};

pub const NO_PARENT: u32 = u32::MAX;
pub const NO_PINYIN: u32 = u32::MAX;
pub const NO_EXT: u16 = 0;

const KIND_MASK: u8 = 0b0000_0011;
const KIND_FILE: u8 = 0;
const KIND_DIR: u8 = 1;
const KIND_PROJECT: u8 = 2;

const FLAG_HAS_NON_ASCII: u8 = 1 << 2;
const FLAG_IS_TOMBSTONE: u8 = 1 << 3;
const FLAG_IS_WORKSPACE: u8 = 1 << 4;
const FLAG_IS_VIRTUAL_DIR: u8 = 1 << 5;

const NOISY_DIR_NAMES: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    ".git",
    "__pycache__",
    ".venv",
    "appdata",
    "winsxs",
    "$recycle.bin",
];

#[derive(Debug, Clone, Copy)]
#[repr(C)]
pub struct CompactNode {
    pub size_bytes: u64,
    pub parent_id: u32,
    pub name_off: u32,
    pub pinyin_idx: u32,
    pub modified_secs: u32,
    pub name_len: u16,
    pub ext_id: u16,
    pub kind_flags: u8,
    pub depth: u8,
    pub noise_level: u8,
    pub volume_id: u8,
}

// Enforce exact 32-byte cache-line-friendly layout (2 nodes per 64B cache line).
const _: () = assert!(std::mem::size_of::<CompactNode>() == 32);

impl CompactNode {
    #[inline]
    pub fn kind(self) -> ItemKind {
        match self.kind_flags & KIND_MASK {
            KIND_DIR => ItemKind::Directory,
            KIND_PROJECT => ItemKind::Project,
            _ => ItemKind::File,
        }
    }

    #[inline]
    pub fn set_kind(&mut self, kind: ItemKind) {
        let bits = match kind {
            ItemKind::File => KIND_FILE,
            ItemKind::Directory => KIND_DIR,
            ItemKind::Project => KIND_PROJECT,
            ItemKind::AiSession => KIND_FILE,
        };
        self.kind_flags = (self.kind_flags & !KIND_MASK) | bits;
    }

    #[inline]
    pub fn is_dir_like(self) -> bool {
        let k = self.kind_flags & KIND_MASK;
        k == KIND_DIR || k == KIND_PROJECT
    }

    #[inline]
    pub fn has_non_ascii(self) -> bool {
        (self.kind_flags & FLAG_HAS_NON_ASCII) != 0
    }

    #[inline]
    pub fn is_tombstone(self) -> bool {
        (self.kind_flags & FLAG_IS_TOMBSTONE) != 0
    }

    #[inline]
    pub fn set_tombstone(&mut self, val: bool) {
        if val {
            self.kind_flags |= FLAG_IS_TOMBSTONE;
        } else {
            self.kind_flags &= !FLAG_IS_TOMBSTONE;
        }
    }

    #[inline]
    pub fn is_workspace(self) -> bool {
        (self.kind_flags & FLAG_IS_WORKSPACE) != 0
    }

    #[inline]
    pub fn set_workspace(&mut self, val: bool) {
        if val {
            self.kind_flags |= FLAG_IS_WORKSPACE;
        } else {
            self.kind_flags &= !FLAG_IS_WORKSPACE;
        }
    }

    #[inline]
    pub fn is_virtual_dir(self) -> bool {
        (self.kind_flags & FLAG_IS_VIRTUAL_DIR) != 0
    }

    #[inline]
    pub fn set_virtual_dir(&mut self, val: bool) {
        if val {
            self.kind_flags |= FLAG_IS_VIRTUAL_DIR;
        } else {
            self.kind_flags &= !FLAG_IS_VIRTUAL_DIR;
        }
    }

    #[inline]
    pub fn is_searchable(self) -> bool {
        (self.kind_flags & (FLAG_IS_TOMBSTONE | FLAG_IS_VIRTUAL_DIR)) == 0
    }

    #[inline]
    pub fn noise_penalty(self) -> i32 {
        (self.noise_level as i32) * 260
    }
}

#[derive(Debug, Default, Clone)]
pub struct StringArena {
    buf: String,
}

impl StringArena {
    pub fn with_capacity(bytes: usize) -> Self {
        Self {
            buf: String::with_capacity(bytes),
        }
    }

    pub fn push(&mut self, s: &str) -> (u32, u16) {
        let mut slice = s;
        if slice.len() > u16::MAX as usize {
            let mut end = u16::MAX as usize;
            while end > 0 && !slice.is_char_boundary(end) {
                end -= 1;
            }
            slice = &slice[..end];
        }
        let off = u32::try_from(self.buf.len()).expect("StringArena exceeded 4 GiB");
        self.buf.push_str(slice);
        (off, slice.len() as u16)
    }

    #[inline]
    pub fn get(&self, off: u32, len: u16) -> &str {
        let start = off as usize;
        let end = start + len as usize;
        &self.buf[start..end]
    }

    pub fn used_bytes(&self) -> usize {
        self.buf.len()
    }

    pub fn capacity_bytes(&self) -> usize {
        self.buf.capacity()
    }

    pub fn shrink_to_fit(&mut self) {
        self.buf.shrink_to_fit();
    }
}

#[derive(Debug, Clone, Copy)]
struct PinyinEntry {
    full_off: u32,
    initials_off: u32,
    full_len: u16,
    initials_len: u16,
}

#[derive(Debug, Default, Clone)]
pub struct PinyinPool {
    entries: Vec<PinyinEntry>,
    arena: StringArena,
}

impl PinyinPool {
    pub fn maybe_push(&mut self, name: &str) -> u32 {
        if name.is_ascii() {
            return NO_PINYIN;
        }
        if !name.chars().any(|ch| ch.to_pinyin().is_some()) {
            return NO_PINYIN;
        }
        let (full, initials) = extract_pinyin(name);
        let (full_off, full_len) = self.arena.push(&full);
        let (initials_off, initials_len) = self.arena.push(&initials);
        let idx = self.entries.len() as u32;
        self.entries.push(PinyinEntry {
            full_off,
            initials_off,
            full_len,
            initials_len,
        });
        idx
    }

    #[inline]
    pub fn get(&self, idx: u32) -> Option<(&str, &str)> {
        if idx == NO_PINYIN {
            return None;
        }
        let entry = self.entries.get(idx as usize)?;
        Some((
            self.arena.get(entry.full_off, entry.full_len),
            self.arena.get(entry.initials_off, entry.initials_len),
        ))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn heap_bytes(&self) -> usize {
        self.entries.capacity() * std::mem::size_of::<PinyinEntry>() + self.arena.capacity_bytes()
    }

    pub fn shrink_to_fit(&mut self) {
        self.entries.shrink_to_fit();
        self.arena.shrink_to_fit();
    }
}

#[derive(Debug, Clone)]
pub struct ExtInterner {
    exts: Vec<String>,
    categories: Vec<u8>,
    map: HashMap<String, u16>,
}

impl Default for ExtInterner {
    fn default() -> Self {
        Self {
            exts: vec![String::new()],
            categories: vec![0],
            map: HashMap::new(),
        }
    }
}

impl ExtInterner {
    pub fn intern(&mut self, ext: &str) -> u16 {
        if ext.is_empty() {
            return NO_EXT;
        }
        let lower = if ext.bytes().all(|b| !b.is_ascii_uppercase()) && ext.is_ascii() {
            ext
        } else {
            return self.intern_owned(ext.to_lowercase());
        };
        if let Some(&id) = self.map.get(lower) {
            return id;
        }
        self.intern_owned(lower.to_string())
    }

    fn intern_owned(&mut self, lower: String) -> u16 {
        if let Some(&id) = self.map.get(&lower) {
            return id;
        }
        if self.exts.len() >= u16::MAX as usize {
            return NO_EXT;
        }
        let id = self.exts.len() as u16;
        let cat_tag = CategoryKind::from_ext(&lower).map(|c| c.to_tag()).unwrap_or(0);
        self.exts.push(lower.clone());
        self.categories.push(cat_tag);
        self.map.insert(lower, id);
        id
    }

    #[inline]
    pub fn get(&self, id: u16) -> Option<&str> {
        if id == NO_EXT {
            None
        } else {
            self.exts.get(id as usize).map(String::as_str)
        }
    }

    #[inline]
    pub fn lookup(&self, ext_lower: &str) -> Option<u16> {
        self.map.get(ext_lower).copied()
    }

    #[inline]
    pub fn matches_category(&self, ext_id: u16, cat: CategoryKind) -> bool {
        if ext_id == NO_EXT {
            return false;
        }
        self.categories
            .get(ext_id as usize)
            .copied()
            .unwrap_or(0)
            == cat.to_tag()
    }

    pub fn heap_bytes(&self) -> usize {
        let vec_bytes = self.exts.capacity() * std::mem::size_of::<String>()
            + self.exts.iter().map(|s| s.capacity()).sum::<usize>()
            + self.categories.capacity();
        let map_bytes = self.map.capacity()
            * (std::mem::size_of::<String>() + std::mem::size_of::<u16>() + 8)
            + self.map.keys().map(|k| k.capacity()).sum::<usize>();
        vec_bytes + map_bytes
    }
}

/// Compact bitset (~125 KB per 1,000,000 nodes) for per-query directory path memoization.
#[derive(Debug, Clone)]
pub struct BitSet {
    words: Vec<u64>,
}

impl BitSet {
    pub fn new(len: usize) -> Self {
        let n = len.div_ceil(64);
        Self { words: vec![0; n] }
    }

    #[inline]
    pub fn get(&self, idx: usize) -> bool {
        let w = idx >> 6;
        let b = idx & 63;
        ((self.words[w] >> b) & 1) != 0
    }

    #[inline]
    pub fn set(&mut self, idx: usize) {
        let w = idx >> 6;
        let b = idx & 63;
        self.words[w] |= 1u64 << b;
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexMemoryStats {
    pub nodes_bytes: usize,
    pub arena_bytes: usize,
    pub pinyin_bytes: usize,
    pub dir_lookup_bytes: usize,
    pub ext_bytes: usize,
    pub sessions_bytes: usize,
    pub total_bytes: usize,
    pub live_file_nodes: usize,
    pub virtual_dir_nodes: usize,
    pub tombstone_nodes: usize,
    pub pinyin_entries: usize,
}

#[inline]
pub fn is_noisy_dir_name(name: &str) -> bool {
    NOISY_DIR_NAMES
        .iter()
        .any(|seg| name.eq_ignore_ascii_case(seg))
}

#[inline]
pub fn hash_name_lower(name: &str) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;
    let mut hash = FNV_OFFSET;
    if name.is_ascii() {
        for &b in name.as_bytes() {
            hash ^= b.to_ascii_lowercase() as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    } else {
        for ch in name.chars() {
            for lc in ch.to_lowercase() {
                let mut buf = [0u8; 4];
                for &b in lc.encode_utf8(&mut buf).as_bytes() {
                    hash ^= b as u64;
                    hash = hash.wrapping_mul(FNV_PRIME);
                }
            }
        }
    }
    hash
}

#[inline]
pub fn eq_name_ignore_case(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() {
        a.eq_ignore_ascii_case(b)
    } else {
        a.to_lowercase() == b.to_lowercase()
    }
}

#[inline]
fn extract_file_ext(name: &str) -> Option<&str> {
    let dot = name.rfind('.')?;
    if dot == 0 || dot + 1 >= name.len() {
        return None;
    }
    Some(&name[dot + 1..])
}

/// Split a Windows/Unix path into normalized tree segments without allocating full copies per ancestor.
pub fn split_path_segments(path: &Path) -> Vec<String> {
    let raw = path.to_string_lossy();
    let trimmed = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let cleaned = Path::new(trimmed);

    let mut segments = Vec::with_capacity(8);
    let mut has_prefix = false;

    for comp in cleaned.components() {
        match comp {
            Component::Prefix(p) => {
                has_prefix = true;
                let s = p.as_os_str().to_string_lossy();
                let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
                if !s.is_empty() {
                    segments.push(s.to_string());
                }
            }
            Component::RootDir => {
                if !has_prefix {
                    segments.push("/".to_string());
                }
            }
            Component::Normal(seg) => {
                let s = seg.to_string_lossy();
                if !s.is_empty() {
                    segments.push(s.into_owned());
                }
            }
            Component::CurDir | Component::ParentDir => {}
        }
    }
    segments
}

#[inline]
fn is_drive_root(seg: &str) -> bool {
    let b = seg.as_bytes();
    b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

#[inline]
pub fn compute_ascii_mask(s: &str) -> u32 {
    let mut mask = 0u32;
    for &b in s.as_bytes() {
        let lb = b.to_ascii_lowercase();
        if lb.is_ascii_lowercase() {
            mask |= 1u32 << (lb - b'a');
        } else if lb.is_ascii_digit() {
            mask |= 1u32 << (26 + ((lb - b'0') % 5));
        } else if lb == b'.' {
            mask |= 1u32 << 31;
        }
    }
    mask
}

#[derive(Debug, Clone, Copy)]
pub struct NodeInsertMeta {
    pub kind: ItemKind,
    pub size_bytes: u64,
    pub modified_secs: u64,
    pub volume_id: u8,
    pub is_workspace: bool,
}

#[derive(Debug, Default, Clone)]
pub struct FileIndex {
    pub(crate) nodes: Vec<CompactNode>,
    /// 32-bit ASCII/pinyin character presence bitmask aligned 1:1 with `nodes` (4 B/node).
    pub(crate) char_masks: Vec<u32>,
    pub(crate) arena: StringArena,
    pub(crate) pinyin: PinyinPool,
    pub(crate) exts: ExtInterner,
    /// Directory/Project lookup keyed by `(parent_id, hash_name_lower(name))`.
    dir_lookup: HashMap<(u32, u64), u32>,
    /// Rare hash-collision overflow list for directories.
    dir_collisions: Vec<u32>,
    /// All directory/project/virtual-dir node IDs for O(|dirs|) pre-evaluation of path BitSets.
    pub(crate) dir_nodes: Vec<u32>,
    /// NTFS File Reference Number lookup `(volume_id, masked_frn) -> node_id` (populated only in full-disk mode).
    frn_to_node: HashMap<(u8, u64), u32>,
    live_files: usize,
    live_dirs: usize,
    live_projects: usize,
    virtual_dirs: usize,
    tombstones: usize,
}

impl FileIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(expected_nodes: usize, expected_arena_bytes: usize) -> Self {
        Self {
            nodes: Vec::with_capacity(expected_nodes),
            char_masks: Vec::with_capacity(expected_nodes),
            arena: StringArena::with_capacity(expected_arena_bytes),
            pinyin: PinyinPool::default(),
            exts: ExtInterner::default(),
            dir_lookup: HashMap::with_capacity((expected_nodes / 8).max(64)),
            dir_collisions: Vec::new(),
            dir_nodes: Vec::with_capacity((expected_nodes / 8).max(64)),
            frn_to_node: HashMap::new(),
            live_files: 0,
            live_dirs: 0,
            live_projects: 0,
            virtual_dirs: 0,
            tombstones: 0,
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.live_files + self.live_dirs + self.live_projects
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    pub fn file_count(&self) -> usize {
        self.live_files
    }

    #[inline]
    pub fn directory_count(&self) -> usize {
        self.live_dirs
    }

    #[inline]
    pub fn project_count(&self) -> usize {
        self.live_projects
    }

    #[inline]
    pub fn total_slots(&self) -> usize {
        self.nodes.len()
    }

    #[inline]
    pub fn tombstone_count(&self) -> usize {
        self.tombstones
    }

    #[inline]
    pub fn node(&self, id: u32) -> &CompactNode {
        &self.nodes[id as usize]
    }

    #[inline]
    pub fn node_char_mask(&self, node_id: u32) -> u32 {
        self.char_masks[node_id as usize]
    }

    #[inline]
    pub fn node_name(&self, node: &CompactNode) -> &str {
        self.arena.get(node.name_off, node.name_len)
    }

    #[inline]
    pub fn node_ext(&self, node: &CompactNode) -> Option<&str> {
        self.exts.get(node.ext_id)
    }

    #[inline]
    pub fn node_pinyin(&self, node: &CompactNode) -> Option<(&str, &str)> {
        self.pinyin.get(node.pinyin_idx)
    }

    pub fn shrink_to_fit(&mut self) {
        self.nodes.shrink_to_fit();
        self.char_masks.shrink_to_fit();
        self.arena.shrink_to_fit();
        self.pinyin.shrink_to_fit();
        self.dir_lookup.shrink_to_fit();
        self.dir_nodes.shrink_to_fit();
        self.frn_to_node.shrink_to_fit();
    }

    pub(crate) fn find_dir_child_pub(&self, parent_id: u32, name: &str) -> Option<u32> {
        self.find_dir_child(parent_id, name)
    }

    fn find_dir_child(&self, parent_id: u32, name: &str) -> Option<u32> {
        let key = (parent_id, hash_name_lower(name));
        if let Some(&id) = self.dir_lookup.get(&key) {
            let n = &self.nodes[id as usize];
            if !n.is_tombstone() && eq_name_ignore_case(self.node_name(n), name) {
                return Some(id);
            }
        }
        for &id in &self.dir_collisions {
            let n = &self.nodes[id as usize];
            if !n.is_tombstone()
                && n.parent_id == parent_id
                && eq_name_ignore_case(self.node_name(n), name)
            {
                return Some(id);
            }
        }
        None
    }

    fn register_dir_node(&mut self, parent_id: u32, name: &str, id: u32) {
        let key = (parent_id, hash_name_lower(name));
        match self.dir_lookup.entry(key) {
            std::collections::hash_map::Entry::Vacant(v) => {
                v.insert(id);
            }
            std::collections::hash_map::Entry::Occupied(mut o) => {
                let prev_id = *o.get();
                let prev = &self.nodes[prev_id as usize];
                let prev_name = self.arena.get(prev.name_off, prev.name_len);
                if prev.is_tombstone() || eq_name_ignore_case(prev_name, name) {
                    o.insert(id);
                } else {
                    self.dir_collisions.push(id);
                }
            }
        }
    }

    fn create_node_raw(
        &mut self,
        parent_id: u32,
        name: &str,
        meta: NodeInsertMeta,
        is_virtual: bool,
    ) -> u32 {
        let (name_off, name_len) = self.arena.push(name);
        let pinyin_idx = if is_virtual {
            NO_PINYIN
        } else {
            self.pinyin.maybe_push(name)
        };
        let ext_id = if meta.kind == ItemKind::File {
            extract_file_ext(name)
                .map(|e| self.exts.intern(e))
                .unwrap_or(NO_EXT)
        } else {
            NO_EXT
        };

        let (depth, parent_noise, parent_ws) = if parent_id == NO_PARENT {
            (0u8, 0u8, false)
        } else {
            let p = self.nodes[parent_id as usize];
            (
                p.depth.saturating_add(1),
                p.noise_level,
                p.is_workspace(),
            )
        };
        let noise_level = if is_noisy_dir_name(name) {
            parent_noise.saturating_add(1).min(4)
        } else {
            parent_noise
        };

        let mut flags = match meta.kind {
            ItemKind::File => KIND_FILE,
            ItemKind::Directory => KIND_DIR,
            ItemKind::Project => KIND_PROJECT,
            ItemKind::AiSession => KIND_FILE,
        };
        if !name.is_ascii() {
            flags |= FLAG_HAS_NON_ASCII;
        }
        if meta.is_workspace || parent_ws {
            flags |= FLAG_IS_WORKSPACE;
        }
        if is_virtual {
            flags |= FLAG_IS_VIRTUAL_DIR;
        }

        let id = self.nodes.len() as u32;
        let mut mask = compute_ascii_mask(name);
        if let Some((py_full, _)) = self.pinyin.get(pinyin_idx) {
            mask |= compute_ascii_mask(py_full);
        }
        self.char_masks.push(mask);
        self.nodes.push(CompactNode {
            size_bytes: meta.size_bytes,
            parent_id,
            name_off,
            pinyin_idx,
            modified_secs: meta.modified_secs.min(u32::MAX as u64) as u32,
            name_len,
            ext_id,
            kind_flags: flags,
            depth,
            noise_level,
            volume_id: meta.volume_id,
        });

        if is_virtual {
            self.virtual_dirs += 1;
        } else {
            match meta.kind {
                ItemKind::File => self.live_files += 1,
                ItemKind::Directory => self.live_dirs += 1,
                ItemKind::Project => self.live_projects += 1,
                ItemKind::AiSession => {}
            }
        }

        if meta.kind != ItemKind::File || is_virtual {
            self.register_dir_node(parent_id, name, id);
            self.dir_nodes.push(id);
        }

        id
    }

    /// Ensure all segments in `dir_segments` exist in the parent tree (creating virtual dirs as needed).
    pub fn ensure_dir_segments(
        &mut self,
        dir_segments: &[String],
        volume_id: u8,
        is_workspace: bool,
    ) -> u32 {
        let mut parent_id = NO_PARENT;
        for seg in dir_segments {
            if let Some(existing) = self.find_dir_child(parent_id, seg) {
                if is_workspace {
                    self.nodes[existing as usize].set_workspace(true);
                }
                parent_id = existing;
            } else {
                parent_id = self.create_node_raw(
                    parent_id,
                    seg,
                    NodeInsertMeta {
                        kind: ItemKind::Directory,
                        size_bytes: 0,
                        modified_secs: 0,
                        volume_id,
                        is_workspace,
                    },
                    true,
                );
            }
        }
        parent_id
    }

    /// Ensure parent directory chain for a full directory path.
    pub fn ensure_dir_path(&mut self, dir: &Path, volume_id: u8, is_workspace: bool) -> u32 {
        let segs = split_path_segments(dir);
        self.ensure_dir_segments(&segs, volume_id, is_workspace)
    }

    /// Fast bulk-insertion helper when caller already holds `parent_id` (zero path splitting).
    /// Promotes an existing virtual directory in-place when inserting a real Directory/Project.
    pub fn insert_child_bulk(
        &mut self,
        parent_id: u32,
        name: &str,
        meta: NodeInsertMeta,
    ) -> u32 {
        if meta.kind != ItemKind::File {
            if let Some(existing_id) = self.find_dir_child(parent_id, name) {
                let needs_pinyin = self.nodes[existing_id as usize].pinyin_idx == NO_PINYIN
                    && !name.is_ascii();
                let new_pinyin = if needs_pinyin {
                    self.pinyin.maybe_push(name)
                } else {
                    self.nodes[existing_id as usize].pinyin_idx
                };
                let n = &mut self.nodes[existing_id as usize];
                if n.is_virtual_dir() {
                    n.set_virtual_dir(false);
                    self.virtual_dirs = self.virtual_dirs.saturating_sub(1);
                    match meta.kind {
                        ItemKind::Project => self.live_projects += 1,
                        _ => self.live_dirs += 1,
                    }
                } else {
                    let prev_kind = n.kind();
                    if prev_kind != meta.kind {
                        match prev_kind {
                            ItemKind::Directory => self.live_dirs = self.live_dirs.saturating_sub(1),
                            ItemKind::Project => {
                                self.live_projects = self.live_projects.saturating_sub(1)
                            }
                            _ => {}
                        }
                        match meta.kind {
                            ItemKind::Project => self.live_projects += 1,
                            _ => self.live_dirs += 1,
                        }
                    }
                }
                n.set_kind(meta.kind);
                n.modified_secs = meta.modified_secs.min(u32::MAX as u64) as u32;
                n.pinyin_idx = new_pinyin;
                if meta.is_workspace {
                    n.set_workspace(true);
                }
                if let Some((py_full, _)) = self.pinyin.get(new_pinyin) {
                    self.char_masks[existing_id as usize] |= compute_ascii_mask(py_full);
                }
                return existing_id;
            }
        }

        self.create_node_raw(parent_id, name, meta, false)
    }

    /// Upsert a path (updates existing node in-place when found, otherwise appends).
    pub fn upsert_path_fields(
        &mut self,
        path: &Path,
        meta: NodeInsertMeta,
    ) -> Option<u32> {
        let segs = split_path_segments(path);
        let (leaf, parent_segs) = segs.split_last()?;
        let parent_id = self.ensure_dir_segments(parent_segs, meta.volume_id, false);

        if meta.kind != ItemKind::File {
            return Some(self.insert_child_bulk(parent_id, leaf, meta));
        }

        // Check if file already exists under this parent
        let existing_file = self.find_file_child(parent_id, leaf);
        if let Some(id) = existing_file {
            let ext_id = extract_file_ext(leaf)
                .map(|e| self.exts.intern(e))
                .unwrap_or(NO_EXT);
            let n = &mut self.nodes[id as usize];
            n.size_bytes = meta.size_bytes;
            n.modified_secs = meta.modified_secs.min(u32::MAX as u64) as u32;
            n.ext_id = ext_id;
            if meta.is_workspace {
                n.set_workspace(true);
            }
            return Some(id);
        }

        Some(self.create_node_raw(parent_id, leaf, meta, false))
    }

    fn find_file_child(&self, parent_id: u32, leaf: &str) -> Option<u32> {
        for (idx, n) in self.nodes.iter().enumerate() {
            if n.parent_id == parent_id
                && !n.is_tombstone()
                && !n.is_dir_like()
                && eq_name_ignore_case(self.node_name(n), leaf)
            {
                return Some(idx as u32);
            }
        }
        None
    }

    /// Resolve an exact path string to its `node_id` (returns `None` for virtual/tombstoned nodes).
    pub fn find_node_by_path(&self, path: &Path) -> Option<u32> {
        let segs = split_path_segments(path);
        let (leaf, parent_segs) = segs.split_last()?;
        let mut parent_id = NO_PARENT;
        for seg in parent_segs {
            parent_id = self.find_dir_child(parent_id, seg)?;
        }
        if let Some(dir_id) = self.find_dir_child(parent_id, leaf) {
            if self.nodes[dir_id as usize].is_searchable() {
                return Some(dir_id);
            }
        }
        self.find_file_child(parent_id, leaf)
    }

    /// Resolve a batch of lowercase normalized paths (e.g. Frecency store) into `node_id -> hits`
    /// using at most a SINGLE linear scan over `nodes`.
    pub fn resolve_frecency_batch(&self, frecency: &HashMap<String, u32>) -> HashMap<u32, u32> {
        let mut resolved = HashMap::new();
        if frecency.is_empty() || self.nodes.is_empty() {
            return resolved;
        }

        let mut pending_files: HashMap<u32, Vec<(String, u32)>> = HashMap::new();

        for (raw_path, &hits) in frecency {
            if hits == 0 {
                continue;
            }
            let segs = split_path_segments(Path::new(raw_path));
            let Some((leaf, parent_segs)) = segs.split_last() else {
                continue;
            };
            let mut parent_id = NO_PARENT;
            let mut found_parent = true;
            for seg in parent_segs {
                if let Some(next) = self.find_dir_child(parent_id, seg) {
                    parent_id = next;
                } else {
                    found_parent = false;
                    break;
                }
            }
            if !found_parent {
                continue;
            }
            if let Some(dir_id) = self.find_dir_child(parent_id, leaf) {
                if self.nodes[dir_id as usize].is_searchable() {
                    resolved.insert(dir_id, hits);
                    continue;
                }
            }
            pending_files
                .entry(parent_id)
                .or_default()
                .push((leaf.to_lowercase(), hits));
        }

        if pending_files.is_empty() {
            return resolved;
        }

        for (idx, n) in self.nodes.iter().enumerate() {
            if !n.is_searchable() || n.is_dir_like() {
                continue;
            }
            if let Some(candidates) = pending_files.get(&n.parent_id) {
                let name = self.node_name(n);
                for (leaf_lower, hits) in candidates {
                    if eq_name_ignore_case(name, leaf_lower) {
                        resolved.insert(idx as u32, *hits);
                        break;
                    }
                }
            }
        }

        resolved
    }

    /// Soft-delete a file or directory (cascades to descendants when deleting a directory).
    pub fn remove_path(&mut self, path: &Path) -> bool {
        let segs = split_path_segments(path);
        let Some((leaf, parent_segs)) = segs.split_last() else {
            return false;
        };
        let mut parent_id = NO_PARENT;
        for seg in parent_segs {
            let Some(next) = self.find_dir_child(parent_id, seg) else {
                return false;
            };
            parent_id = next;
        }

        if let Some(dir_id) = self.find_dir_child(parent_id, leaf) {
            self.tombstone_subtree(dir_id);
            return true;
        }

        if let Some(file_id) = self.find_file_child(parent_id, leaf) {
            self.mark_tombstone(file_id);
            return true;
        }

        false
    }

    fn mark_tombstone(&mut self, id: u32) {
        let n = &mut self.nodes[id as usize];
        if n.is_tombstone() {
            return;
        }
        if n.is_virtual_dir() {
            self.virtual_dirs = self.virtual_dirs.saturating_sub(1);
        } else {
            match n.kind() {
                ItemKind::File => self.live_files = self.live_files.saturating_sub(1),
                ItemKind::Directory => self.live_dirs = self.live_dirs.saturating_sub(1),
                ItemKind::Project => self.live_projects = self.live_projects.saturating_sub(1),
                ItemKind::AiSession => {}
            }
        }
        n.set_tombstone(true);
        self.tombstones += 1;
    }

    fn tombstone_subtree(&mut self, root_id: u32) {
        let n_len = self.nodes.len();
        let mut doomed = BitSet::new(n_len);
        doomed.set(root_id as usize);

        // Identify all descendants of root_id in a single pass with ancestor tracing.
        for idx in 0..n_len {
            if self.nodes[idx].is_tombstone() || doomed.get(idx) {
                continue;
            }
            let mut cur = self.nodes[idx].parent_id;
            let mut hops = 0u8;
            while cur != NO_PARENT && hops < 64 {
                if doomed.get(cur as usize) {
                    doomed.set(idx);
                    break;
                }
                cur = self.nodes[cur as usize].parent_id;
                hops += 1;
            }
        }

        for idx in 0..n_len {
            if doomed.get(idx) {
                self.mark_tombstone(idx as u32);
            }
        }
    }

    /// Rebuilds the index dropping all tombstoned nodes and orphaned virtual directories,
    /// returning the `old_id -> new_id` mapping for live searchable nodes.
    pub fn compact(&mut self) -> Vec<u32> {
        let n_len = self.nodes.len();
        let mut keep = BitSet::new(n_len);

        // Keep all live searchable nodes and their ancestor chains.
        for idx in 0..n_len {
            let node = self.nodes[idx];
            if !node.is_searchable() {
                continue;
            }
            keep.set(idx);
            let mut cur = node.parent_id;
            let mut hops = 0u8;
            while cur != NO_PARENT && hops < 64 {
                let ci = cur as usize;
                if keep.get(ci) || self.nodes[ci].is_tombstone() {
                    break;
                }
                keep.set(ci);
                cur = self.nodes[ci].parent_id;
                hops += 1;
            }
        }

        let mut old_to_new = vec![NO_PARENT; n_len];
        let mut next = FileIndex::with_capacity(self.len() + self.virtual_dirs, self.arena.used_bytes());

        // Topological copy via memoized recursion so parent is always created before child.
        fn copy_node(
            old: &FileIndex,
            next: &mut FileIndex,
            old_to_new: &mut [u32],
            idx: usize,
            depth_guard: u8,
        ) -> u32 {
            if old_to_new[idx] != NO_PARENT {
                return old_to_new[idx];
            }
            let n = old.nodes[idx];
            let new_parent = if n.parent_id == NO_PARENT || depth_guard >= 64 {
                NO_PARENT
            } else {
                copy_node(old, next, old_to_new, n.parent_id as usize, depth_guard + 1)
            };
            let name = old.node_name(&n);
            let new_id = next.create_node_raw(
                new_parent,
                name,
                NodeInsertMeta {
                    kind: n.kind(),
                    size_bytes: n.size_bytes,
                    modified_secs: n.modified_secs as u64,
                    volume_id: n.volume_id,
                    is_workspace: n.is_workspace(),
                },
                n.is_virtual_dir(),
            );
            old_to_new[idx] = new_id;
            new_id
        }

        for idx in 0..n_len {
            if keep.get(idx) {
                copy_node(self, &mut next, &mut old_to_new, idx, 0);
            }
        }

        if !self.frn_to_node.is_empty() {
            next.frn_to_node.reserve(self.frn_to_node.len());
            for (&frn_key, &old_id) in &self.frn_to_node {
                if let Some(&new_id) = old_to_new.get(old_id as usize) {
                    if new_id != NO_PARENT {
                        next.frn_to_node.insert(frn_key, new_id);
                    }
                }
            }
        }

        next.shrink_to_fit();
        *self = next;
        old_to_new
    }

    pub fn maybe_auto_compact(&mut self) -> Option<Vec<u32>> {
        if self.tombstones >= 1024 && self.tombstones * 5 >= self.nodes.len() {
            Some(self.compact())
        } else {
            None
        }
    }

    /// Reconstruct native path (e.g. `D:\projects\demo\UserService.java`) into reusable buffer.
    pub fn reconstruct_path_into(&self, node_id: u32, out: &mut String) {
        out.clear();
        let mut chain = [0u32; 64];
        let mut count = 0usize;
        let mut cur = node_id;
        while cur != NO_PARENT && count < chain.len() {
            chain[count] = cur;
            count += 1;
            cur = self.nodes[cur as usize].parent_id;
        }
        if count == 0 {
            return;
        }

        let root_name = self.node_name(&self.nodes[chain[count - 1] as usize]);
        let sep = if root_name == "/" { '/' } else { '\\' };

        for i in (0..count).rev() {
            let seg = self.node_name(&self.nodes[chain[i] as usize]);
            if i == count - 1 {
                out.push_str(seg);
                if count == 1 && is_drive_root(seg) {
                    out.push('\\');
                }
            } else {
                if !out.ends_with('/') && !out.ends_with('\\') {
                    out.push(sep);
                }
                out.push_str(seg);
            }
        }
    }

    /// Reconstruct lowercase forward-slash path (e.g. `d:/projects/demo/userservice.java`).
    pub fn reconstruct_path_lower_into(&self, node_id: u32, out: &mut String) {
        out.clear();
        let mut chain = [0u32; 64];
        let mut count = 0usize;
        let mut cur = node_id;
        while cur != NO_PARENT && count < chain.len() {
            chain[count] = cur;
            count += 1;
            cur = self.nodes[cur as usize].parent_id;
        }
        if count == 0 {
            return;
        }

        for i in (0..count).rev() {
            let node = &self.nodes[chain[i] as usize];
            let seg = self.node_name(node);
            if i == count - 1 {
                push_lower(out, seg, node.has_non_ascii());
                if count == 1 && is_drive_root(seg) {
                    out.push('/');
                }
            } else {
                if !out.ends_with('/') {
                    out.push('/');
                }
                push_lower(out, seg, node.has_non_ascii());
            }
        }
    }

    pub fn reconstruct_path(&self, node_id: u32) -> String {
        let mut s = String::with_capacity(64);
        self.reconstruct_path_into(node_id, &mut s);
        s
    }

    pub fn reconstruct_parent_dir(&self, node_id: u32) -> String {
        let parent_id = self.nodes[node_id as usize].parent_id;
        if parent_id == NO_PARENT {
            return String::new();
        }
        let mut s = String::with_capacity(48);
        self.reconstruct_path_into(parent_id, &mut s);
        s
    }

    /// Mark existing directory subtrees matching configured `roots` as `IS_WORKSPACE`.
    pub fn mark_workspace_roots(&mut self, roots: &[String]) {
        if roots.is_empty() || self.nodes.is_empty() {
            return;
        }
        let mut root_ids = Vec::new();
        for root in roots {
            let segs = split_path_segments(Path::new(root));
            if segs.is_empty() {
                continue;
            }
            let mut cur = NO_PARENT;
            let mut ok = true;
            for seg in &segs {
                if let Some(next) = self.find_dir_child(cur, seg) {
                    cur = next;
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && cur != NO_PARENT {
                root_ids.push(cur);
            }
        }
        if root_ids.is_empty() {
            return;
        }

        let mut ws_bits = BitSet::new(self.nodes.len());
        for id in root_ids {
            ws_bits.set(id as usize);
            self.nodes[id as usize].set_workspace(true);
        }

        for idx in 0..self.nodes.len() {
            if self.nodes[idx].is_tombstone() || ws_bits.get(idx) {
                continue;
            }
            let mut cur = self.nodes[idx].parent_id;
            let mut hops = 0u8;
            while cur != NO_PARENT && hops < 64 {
                if ws_bits.get(cur as usize) {
                    ws_bits.set(idx);
                    self.nodes[idx].set_workspace(true);
                    break;
                }
                cur = self.nodes[cur as usize].parent_id;
                hops += 1;
            }
        }
    }

    pub fn memory_stats(&self, sessions_bytes: usize) -> IndexMemoryStats {
        let nodes_bytes = self.nodes.capacity() * std::mem::size_of::<CompactNode>()
            + self.char_masks.capacity() * std::mem::size_of::<u32>();
        let arena_bytes = self.arena.capacity_bytes();
        let pinyin_bytes = self.pinyin.heap_bytes();
        // HashMap bucket size estimate: (key 16B + value 4B + control/padding ~8B) * capacity
        let dir_lookup_bytes = self.dir_lookup.capacity() * 28
            + self.dir_collisions.capacity() * 4
            + self.dir_nodes.capacity() * 4
            + self.frn_to_node.capacity() * 24;
        let ext_bytes = self.exts.heap_bytes();
        let total_bytes =
            nodes_bytes + arena_bytes + pinyin_bytes + dir_lookup_bytes + ext_bytes + sessions_bytes;

        IndexMemoryStats {
            nodes_bytes,
            arena_bytes,
            pinyin_bytes,
            dir_lookup_bytes,
            ext_bytes,
            sessions_bytes,
            total_bytes,
            live_file_nodes: self.len(),
            virtual_dir_nodes: self.virtual_dirs,
            tombstone_nodes: self.tombstones,
            pinyin_entries: self.pinyin.len(),
        }
    }

    pub(crate) fn promote_to_project(&mut self, dir_id: u32) {
        let Some(n) = self.nodes.get_mut(dir_id as usize) else {
            return;
        };
        if n.is_tombstone() || n.is_virtual_dir() || n.kind() != ItemKind::Directory {
            return;
        }
        n.set_kind(ItemKind::Project);
        self.live_dirs = self.live_dirs.saturating_sub(1);
        self.live_projects += 1;
    }

    /// Apply a single NTFS USN delta event (Create / Rename / Move / Modify / Delete) in O(1).
    pub fn apply_usn_delta(&mut self, delta: &UsnDeltaRecord) -> bool {
        let vol_id = delta.record.volume_id;
        let frn = mask_frn(delta.record.frn);
        let parent_frn = mask_frn(delta.record.parent_frn);

        match delta.kind {
            UsnDeltaKind::Delete => {
                let Some(node_id) = self.frn_to_node.remove(&(vol_id, frn)) else {
                    return false;
                };
                if self.nodes[node_id as usize].is_tombstone() {
                    return false;
                }
                if self.nodes[node_id as usize].is_dir_like() {
                    self.tombstone_subtree(node_id);
                } else {
                    self.mark_tombstone(node_id);
                }
                true
            }
            UsnDeltaKind::Upsert => {
                let name = delta.record.name.as_str();
                if name.is_empty() {
                    return false;
                }
                let Some(&parent_id) = self.frn_to_node.get(&(vol_id, parent_frn)) else {
                    return false;
                };
                if self.nodes[parent_id as usize].is_tombstone() {
                    return false;
                }
                // Skip NTFS root-level internal metafiles ($MFT, $LogFile, $Extend, etc.)
                if self.nodes[parent_id as usize].parent_id == NO_PARENT
                    && name.starts_with('$')
                    && !name.eq_ignore_ascii_case("$Recycle.Bin")
                {
                    return false;
                }

                if let Some(&existing_id) = self.frn_to_node.get(&(vol_id, frn)) {
                    if !self.nodes[existing_id as usize].is_tombstone() {
                        let parent_node = self.nodes[parent_id as usize];
                        let name_changed =
                            self.node_name(&self.nodes[existing_id as usize]) != name;

                        if name_changed {
                            let (name_off, name_len) = self.arena.push(name);
                            let pinyin_idx = self.pinyin.maybe_push(name);
                            let is_file = !delta.record.is_dir();
                            let ext_id = if is_file {
                                extract_file_ext(name)
                                    .map(|e| self.exts.intern(e))
                                    .unwrap_or(NO_EXT)
                            } else {
                                NO_EXT
                            };
                            let mut mask = compute_ascii_mask(name);
                            if let Some((py_full, _)) = self.pinyin.get(pinyin_idx) {
                                mask |= compute_ascii_mask(py_full);
                            }
                            self.char_masks[existing_id as usize] = mask;
                            let n = &mut self.nodes[existing_id as usize];
                            n.name_off = name_off;
                            n.name_len = name_len;
                            n.pinyin_idx = pinyin_idx;
                            n.ext_id = ext_id;
                            if name.is_ascii() {
                                n.kind_flags &= !FLAG_HAS_NON_ASCII;
                            } else {
                                n.kind_flags |= FLAG_HAS_NON_ASCII;
                            }
                        }

                        let parent_changed = self.nodes[existing_id as usize].parent_id != parent_id;
                        let n = &mut self.nodes[existing_id as usize];
                        n.parent_id = parent_id;
                        n.depth = parent_node.depth.saturating_add(1);
                        n.noise_level = if is_noisy_dir_name(name) {
                            parent_node.noise_level.saturating_add(1).min(4)
                        } else {
                            parent_node.noise_level
                        };
                        if parent_node.is_workspace() {
                            n.set_workspace(true);
                        }
                        if delta.record.size_bytes > 0 {
                            n.size_bytes = delta.record.size_bytes;
                        }
                        if delta.record.modified_secs > 0 {
                            n.modified_secs = delta.record.modified_secs;
                        }

                        if delta.record.is_dir() && (name_changed || parent_changed) {
                            self.register_dir_node(parent_id, name, existing_id);
                        }
                        return true;
                    }
                }

                let kind = if delta.record.is_dir() {
                    ItemKind::Directory
                } else {
                    ItemKind::File
                };
                let is_ws = self.nodes[parent_id as usize].is_workspace();
                let new_id = self.create_node_raw(
                    parent_id,
                    name,
                    NodeInsertMeta {
                        kind,
                        size_bytes: delta.record.size_bytes,
                        modified_secs: delta.record.modified_secs as u64,
                        volume_id: vol_id,
                        is_workspace: is_ws,
                    },
                    false,
                );
                self.frn_to_node.insert((vol_id, frn), new_id);
                if delta.record.is_dir() && name.eq_ignore_ascii_case(".git") {
                    self.promote_to_project(parent_id);
                }
                true
            }
        }
    }
}

#[derive(Debug)]
struct PendingNtfsVolume {
    info: VolumeInfo,
    records: Vec<NtfsRecord>,
}

/// Streaming builder that ingests out-of-order NTFS MFT `SnapshotBatch` frames and materializes
/// a compact `FileIndex` with populated `frn_to_node` lookup and zero-syscall `.git` detection.
#[derive(Debug, Default)]
pub struct NtfsSnapshotIngestor {
    volumes: Vec<PendingNtfsVolume>,
}

impl NtfsSnapshotIngestor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin_volume(&mut self, info: VolumeInfo) {
        if let Some(existing) = self
            .volumes
            .iter_mut()
            .find(|v| v.info.volume_id == info.volume_id)
        {
            existing.info = info;
            existing.records.clear();
            return;
        }
        let cap = (info.entry_count as usize).min(2_000_000);
        self.volumes.push(PendingNtfsVolume {
            info,
            records: Vec::with_capacity(cap),
        });
    }

    pub fn push_batch(&mut self, batch: Vec<NtfsRecord>) {
        if batch.is_empty() {
            return;
        }
        let vol_id = batch[0].volume_id;
        if let Some(vol) = self.volumes.iter_mut().find(|v| v.info.volume_id == vol_id) {
            vol.records.extend(batch);
        }
    }

    pub fn total_buffered_records(&self) -> usize {
        self.volumes.iter().map(|v| v.records.len()).sum()
    }

    pub fn build_index(self) -> FileIndex {
        let total: usize = self.volumes.iter().map(|v| v.records.len()).sum();
        let mut index = FileIndex::with_capacity(total + self.volumes.len() * 4, total * 22);
        index.frn_to_node.reserve(total + self.volumes.len());

        for vol in self.volumes {
            let vol_id = vol.info.volume_id;
            let root_frn = mask_frn(vol.info.root_frn);
            let drive_root_name = format!("{}:", vol.info.drive_letter.to_ascii_uppercase());

            let root_node_id = index.create_node_raw(
                NO_PARENT,
                &drive_root_name,
                NodeInsertMeta {
                    kind: ItemKind::Directory,
                    size_bytes: 0,
                    modified_secs: 0,
                    volume_id: vol_id,
                    is_workspace: false,
                },
                true,
            );
            index.frn_to_node.insert((vol_id, root_frn), root_node_id);

            // Map every directory record in this volume by masked FRN.
            let mut dir_frn_to_rec: HashMap<u64, usize> = HashMap::new();
            for (i, rec) in vol.records.iter().enumerate() {
                if rec.is_dir() {
                    let f = mask_frn(rec.frn);
                    if f != root_frn {
                        dir_frn_to_rec.insert(f, i);
                    }
                }
            }

            // State per directory record: 0 = unvisited, 1 = visiting/orphan, 2 = resolved
            let mut resolved_dir_nodes: HashMap<u64, Option<u32>> =
                HashMap::with_capacity(dir_frn_to_rec.len() + 1);
            resolved_dir_nodes.insert(root_frn, Some(root_node_id));

            struct DirResolveCtx<'a> {
                vol_id: u8,
                root_frn: u64,
                records: &'a [NtfsRecord],
                dir_frn_to_rec: &'a HashMap<u64, usize>,
            }

            fn resolve_dir(
                ctx: &DirResolveCtx<'_>,
                frn: u64,
                resolved: &mut HashMap<u64, Option<u32>>,
                index: &mut FileIndex,
                guard: u8,
            ) -> Option<u32> {
                if let Some(&cached) = resolved.get(&frn) {
                    return cached;
                }
                if guard >= 64 {
                    resolved.insert(frn, None);
                    return None;
                }
                let &rec_idx = ctx.dir_frn_to_rec.get(&frn)?;
                // Guard against cycles before recursing
                resolved.insert(frn, None);

                let rec = &ctx.records[rec_idx];
                let p_frn = mask_frn(rec.parent_frn);
                if p_frn == ctx.root_frn
                    && rec.name.starts_with('$')
                    && !rec.name.eq_ignore_ascii_case("$Recycle.Bin")
                {
                    return None;
                }

                let parent_node_id = resolve_dir(ctx, p_frn, resolved, index, guard + 1)?;

                let node_id = index.create_node_raw(
                    parent_node_id,
                    &rec.name,
                    NodeInsertMeta {
                        kind: ItemKind::Directory,
                        size_bytes: 0,
                        modified_secs: rec.modified_secs as u64,
                        volume_id: ctx.vol_id,
                        is_workspace: false,
                    },
                    false,
                );
                index.frn_to_node.insert((ctx.vol_id, frn), node_id);
                resolved.insert(frn, Some(node_id));

                if rec.name.eq_ignore_ascii_case(".git") {
                    index.promote_to_project(parent_node_id);
                }

                Some(node_id)
            }

            let ctx = DirResolveCtx {
                vol_id,
                root_frn,
                records: &vol.records,
                dir_frn_to_rec: &dir_frn_to_rec,
            };

            // Pass 1: materialize all reachable directory trees.
            let dir_frns: Vec<u64> = dir_frn_to_rec.keys().copied().collect();
            for f in dir_frns {
                resolve_dir(&ctx, f, &mut resolved_dir_nodes, &mut index, 0);
            }

            // Pass 2: insert all files whose parent directory resolved to root.
            for rec in &vol.records {
                if rec.is_dir() || rec.name.is_empty() {
                    continue;
                }
                let p_frn = mask_frn(rec.parent_frn);
                if p_frn == root_frn && rec.name.starts_with('$') {
                    continue;
                }
                let Some(Some(parent_node_id)) = resolved_dir_nodes.get(&p_frn).copied() else {
                    continue;
                };
                let f = mask_frn(rec.frn);
                let node_id = index.create_node_raw(
                    parent_node_id,
                    &rec.name,
                    NodeInsertMeta {
                        kind: ItemKind::File,
                        size_bytes: rec.size_bytes,
                        modified_secs: rec.modified_secs as u64,
                        volume_id: vol_id,
                        is_workspace: false,
                    },
                    false,
                );
                index.frn_to_node.insert((vol_id, f), node_id);
            }
        }

        index.shrink_to_fit();
        index
    }
}

#[inline]
fn push_lower(out: &mut String, s: &str, has_non_ascii: bool) {
    if !has_non_ascii {
        for b in s.bytes() {
            out.push(b.to_ascii_lowercase() as char);
        }
    } else {
        for ch in s.chars() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        }
    }
}
