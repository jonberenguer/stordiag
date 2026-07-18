use crate::cli::Cli;
use anyhow::{Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use log::{debug, warn};
use std::collections::HashMap;
use std::path::PathBuf;
use walkdir::WalkDir;

/// A single regular file discovered during the scan.
pub struct FileEntry {
    pub path: PathBuf,
    pub size: u64,
}

/// Everything gathered from walking the tree.
pub struct ScanResult {
    /// Canonicalized root the scan started from.
    pub root: PathBuf,
    pub files: Vec<FileEntry>,
    pub dir_count: u64,
    pub total_size: u64,
    /// Count of entries that could not be read/stat'd (permission errors, etc.).
    pub error_count: u64,
    /// Cumulative (recursive) byte size per directory under the root.
    pub dir_sizes: HashMap<PathBuf, u64>,
    /// Per-extension aggregate: extension (lowercased, no dot) -> (file_count, total_bytes).
    pub ext_sizes: HashMap<String, (u64, u64)>,
}

fn build_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for p in patterns {
        let glob = Glob::new(p).with_context(|| format!("invalid glob pattern '{p}'"))?;
        builder.add(glob);
    }
    builder.build().context("failed to build exclude glob set")
}

/// Walk the tree rooted at `cli.path`, applying excludes and symlink policy,
/// and aggregate file/dir/extension statistics.
pub fn scan(cli: &Cli) -> Result<ScanResult> {
    let root = cli
        .path
        .canonicalize()
        .with_context(|| format!("cannot access path '{}'", cli.path.display()))?;
    debug!("resolved scan root: {}", root.display());

    let excludes = build_globset(&cli.exclude)?;
    let has_excludes = !cli.exclude.is_empty();
    if has_excludes {
        debug!("active exclude patterns: {:?}", cli.exclude);
    }

    let mut files: Vec<FileEntry> = Vec::new();
    let mut dir_count = 0u64;
    let mut total_size = 0u64;
    let mut error_count = 0u64;
    let mut dir_sizes: HashMap<PathBuf, u64> = HashMap::new();
    let mut ext_sizes: HashMap<String, (u64, u64)> = HashMap::new();

    let walker = WalkDir::new(&root)
        .follow_links(cli.follow_symlinks)
        .into_iter()
        .filter_entry(move |e| {
            // Returning false on a directory prunes the whole subtree; on a file it drops it.
            if !has_excludes {
                return true;
            }
            let p = e.path();
            if excludes.is_match(p) {
                return false;
            }
            match p.file_name() {
                Some(name) => !excludes.is_match(name),
                None => true,
            }
        });

    for entry in walker {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                error_count += 1;
                warn!("skipping unreadable entry: {err}");
                continue;
            }
        };

        let ft = entry.file_type();
        if ft.is_dir() {
            dir_count += 1;
            continue;
        }
        if ft.is_symlink() {
            // Only reachable when not following links; do not count or double-count targets.
            debug!("skipping symlink: {}", entry.path().display());
            continue;
        }
        if !ft.is_file() {
            // Sockets, FIFOs, block/char devices — nothing to measure.
            continue;
        }

        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(err) => {
                error_count += 1;
                warn!("cannot stat {}: {err}", entry.path().display());
                continue;
            }
        };
        let size = meta.len();
        let path = entry.path();
        total_size += size;

        // Per-extension aggregation.
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_else(|| "<none>".to_string());
        let slot = ext_sizes.entry(ext).or_insert((0, 0));
        slot.0 += 1;
        slot.1 += size;

        // Cumulative directory sizes: add this file's size to every ancestor
        // directory up to and including the scan root.
        let mut cur = path.parent();
        while let Some(dir) = cur {
            if !dir.starts_with(&root) {
                break;
            }
            *dir_sizes.entry(dir.to_path_buf()).or_insert(0) += size;
            if dir == root {
                break;
            }
            cur = dir.parent();
        }

        files.push(FileEntry {
            path: path.to_path_buf(),
            size,
        });
    }

    Ok(ScanResult {
        root,
        files,
        dir_count,
        total_size,
        error_count,
        dir_sizes,
        ext_sizes,
    })
}
