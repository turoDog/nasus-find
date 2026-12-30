use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use ignore::WalkBuilder;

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
