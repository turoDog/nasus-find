use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use ignore::WalkBuilder;

use crate::compact::{FileIndex, NodeInsertMeta, NO_PARENT};
use crate::matcher::build_entry;
use crate::model::{IndexedEntry, ItemKind};

const SKIP_DIR_NAMES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    ".next",
    ".nuxt",
    "__pycache__",
    ".venv",
    ".gradle",
    ".idea",
];

pub fn default_scan_roots() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Ok(cwd) = std::env::current_dir() {
        if let Some(parent) = cwd.parent() {
            if parent.exists() {
                candidates.push(parent.to_path_buf());
            } else {
                candidates.push(cwd);
            }
        } else {
            candidates.push(cwd);
        }
    }

    let d_projects = PathBuf::from(r"D:\projects");
    if d_projects.exists() {
        candidates.push(d_projects);
    }

    if let Ok(profile) = std::env::var("USERPROFILE") {
        let base = PathBuf::from(profile);
        for sub in ["Desktop", "Documents", "Downloads"] {
            let dir = base.join(sub);
            if dir.exists() {
                candidates.push(dir);
            }
        }
    }

    dedup_roots(candidates)
}

fn dedup_roots(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut unique = Vec::new();

    for root in roots {
        let canonical = root.canonicalize().unwrap_or(root);
        let key = canonical.to_string_lossy().to_lowercase();
        if seen.insert(key) {
            unique.push(canonical);
        }
    }

    unique
}

fn modified_unix_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn entry_from_path(path: &Path) -> Option<IndexedEntry> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = modified_unix_secs(&meta);

    if meta.is_dir() {
        let is_git_repo = path.join(".git").exists();
        let (kind, subtitle) = if is_git_repo {
            (ItemKind::Project, Some("Git 仓库".to_string()))
        } else {
            (ItemKind::Directory, None)
        };
        build_entry(path, kind, 0, modified, subtitle)
    } else if meta.is_file() {
        build_entry(path, ItemKind::File, meta.len(), modified, None)
    } else {
        None
    }
}

pub fn scan_roots(roots: &[PathBuf], max_entries: usize) -> Vec<IndexedEntry> {
    let mut results = Vec::with_capacity(max_entries.min(16_384));
    let mut seen_paths = HashSet::new();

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
                    return !SKIP_DIR_NAMES.iter().any(|skip| name.eq_ignore_ascii_case(skip));
                }
                true
            })
            .build();

        for dent in walker.flatten() {
            if dent.depth() == 0 {
                continue;
            }
            if results.len() >= max_entries {
                return results;
            }

            let path = dent.path();
            let path_key = path.to_string_lossy().to_lowercase();
            if !seen_paths.insert(path_key) {
                continue;
            }

            if let Some(item) = entry_from_path(path) {
                results.push(item);
            }
        }
    }

    results
}

/// Directly scan configured roots into a compact `FileIndex` with zero intermediate fat `IndexedEntry`
/// allocations and O(1) parent-directory caching per folder.
pub fn scan_roots_compact(roots: &[PathBuf], max_entries: usize) -> FileIndex {
    let mut index = FileIndex::with_capacity(max_entries.min(32_768), max_entries.min(32_768) * 20);
    let mut parent_cache: HashMap<PathBuf, u32> = HashMap::with_capacity(1024);
    let mut seen_paths: HashSet<String> = HashSet::new();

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
                    return !SKIP_DIR_NAMES.iter().any(|skip| name.eq_ignore_ascii_case(skip));
                }
                true
            })
            .build();

        for dent in walker.flatten() {
            if dent.depth() == 0 {
                continue;
            }
            if index.len() >= max_entries {
                index.shrink_to_fit();
                return index;
            }

            let path = dent.path();
            let path_key = path.to_string_lossy().to_lowercase();
            if !seen_paths.insert(path_key) {
                continue;
            }

            let Ok(meta) = dent.metadata() else {
                continue;
            };
            let modified = modified_unix_secs(&meta);
            let Some(name_os) = path.file_name() else {
                continue;
            };
            let name = name_os.to_string_lossy();

            let parent_id = if let Some(parent) = path.parent() {
                if let Some(&pid) = parent_cache.get(parent) {
                    pid
                } else {
                    let pid = index.ensure_dir_path(parent, 0, true);
                    parent_cache.insert(parent.to_path_buf(), pid);
                    pid
                }
            } else {
                NO_PARENT
            };

            if meta.is_dir() {
                let kind = if path.join(".git").exists() {
                    ItemKind::Project
                } else {
                    ItemKind::Directory
                };
                let dir_id = index.insert_child_bulk(
                    parent_id,
                    &name,
                    NodeInsertMeta {
                        kind,
                        size_bytes: 0,
                        modified_secs: modified,
                        volume_id: 0,
                        is_workspace: true,
                    },
                );
                parent_cache.insert(path.to_path_buf(), dir_id);
            } else if meta.is_file() {
                index.insert_child_bulk(
                    parent_id,
                    &name,
                    NodeInsertMeta {
                        kind: ItemKind::File,
                        size_bytes: meta.len(),
                        modified_secs: modified,
                        volume_id: 0,
                        is_workspace: true,
                    },
                );
            }
        }
    }

    index.shrink_to_fit();
    index
}
