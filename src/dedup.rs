use crate::scan::FileEntry;
use log::{debug, warn};
use rayon::prelude::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

/// A set of two or more files with identical content.
pub struct DuplicateSet {
    /// Hex-encoded SHA-256 of the shared content.
    pub hash: String,
    /// Size of each file in the set, in bytes.
    pub size: u64,
    /// Full paths of the duplicate files (sorted).
    pub paths: Vec<PathBuf>,
}

impl DuplicateSet {
    /// Bytes that could be reclaimed by keeping a single copy.
    pub fn reclaimable(&self) -> u64 {
        self.size * (self.paths.len() as u64 - 1)
    }
}

/// Number of leading bytes used for the cheap pre-filter pass.
const HEAD_BYTES: usize = 4096;

/// Read up to `limit` leading bytes of a file (used as a cheap discriminator).
fn read_head(path: &Path, limit: usize) -> std::io::Result<Vec<u8>> {
    let file = File::open(path)?;
    let mut reader = file.take(limit as u64);
    let mut buf = Vec::with_capacity(limit);
    reader.read_to_end(&mut buf)?;
    Ok(buf)
}

/// Compute the full SHA-256 of a file, streamed so memory stays bounded.
fn hash_file(path: &Path) -> std::io::Result<String> {
    let file = File::open(path)?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Find sets of byte-identical files using a three-stage funnel:
///   1. group by size (free — stat data we already have),
///   2. pre-filter same-size files by their leading bytes,
///   3. full SHA-256 only the survivors.
/// Hashing stages run in parallel across CPU cores.
pub fn find_duplicates(files: &[FileEntry]) -> Vec<DuplicateSet> {
    // Stage 1: group by size. Empty files reclaim nothing, so ignore them.
    let mut by_size: HashMap<u64, Vec<&FileEntry>> = HashMap::new();
    for f in files {
        if f.size == 0 {
            continue;
        }
        by_size.entry(f.size).or_default().push(f);
    }
    let candidates: Vec<&FileEntry> = by_size
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .flat_map(|(_, v)| v)
        .collect();
    debug!("dedup: {} files share a size with at least one other", candidates.len());
    if candidates.is_empty() {
        return Vec::new();
    }

    // Stage 2: pre-filter by leading bytes, keyed on (size, head-bytes).
    let head_keyed: Vec<((u64, Vec<u8>), &FileEntry)> = candidates
        .par_iter()
        .filter_map(|f| match read_head(&f.path, HEAD_BYTES) {
            Ok(head) => Some(((f.size, head), *f)),
            Err(err) => {
                warn!("cannot read {}: {err}", f.path.display());
                None
            }
        })
        .collect();

    let mut by_head: HashMap<(u64, Vec<u8>), Vec<&FileEntry>> = HashMap::new();
    for (key, f) in head_keyed {
        by_head.entry(key).or_default().push(f);
    }
    let survivors: Vec<&FileEntry> = by_head
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .flat_map(|(_, v)| v)
        .collect();
    debug!("dedup: {} files survive the head-chunk pre-filter", survivors.len());
    if survivors.is_empty() {
        return Vec::new();
    }

    // Stage 3: full content hash of the survivors.
    let hashed: Vec<(String, &FileEntry)> = survivors
        .par_iter()
        .filter_map(|f| match hash_file(&f.path) {
            Ok(h) => Some((h, *f)),
            Err(err) => {
                warn!("cannot hash {}: {err}", f.path.display());
                None
            }
        })
        .collect();

    let mut by_hash: HashMap<String, Vec<&FileEntry>> = HashMap::new();
    for (h, f) in hashed {
        by_hash.entry(h).or_default().push(f);
    }

    let mut sets: Vec<DuplicateSet> = by_hash
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(hash, v)| {
            let mut paths: Vec<PathBuf> = v.iter().map(|f| f.path.clone()).collect();
            paths.sort();
            DuplicateSet {
                hash,
                size: v[0].size,
                paths,
            }
        })
        .collect();

    // Most reclaimable space first.
    sets.sort_by(|a, b| b.reclaimable().cmp(&a.reclaimable()));
    sets
}
