use crate::cli::Cli;
use crate::dedup::DuplicateSet;
use crate::scan::{FileEntry, ScanResult};
use crate::util::format_size;
use serde::Serialize;
use std::path::PathBuf;

#[derive(Serialize)]
pub struct FileReport {
    pub path: String,
    pub size_bytes: u64,
    pub size_human: String,
}

#[derive(Serialize)]
pub struct DirReport {
    pub path: String,
    pub size_bytes: u64,
    pub size_human: String,
}

#[derive(Serialize)]
pub struct ExtReport {
    pub extension: String,
    pub count: u64,
    pub size_bytes: u64,
    pub size_human: String,
}

#[derive(Serialize)]
pub struct DupReport {
    pub hash: String,
    pub size_bytes: u64,
    pub size_human: String,
    pub count: usize,
    pub reclaimable_bytes: u64,
    pub reclaimable_human: String,
    pub paths: Vec<String>,
}

#[derive(Serialize)]
pub struct Summary {
    pub scan_path: String,
    pub files_scanned: usize,
    pub directories: u64,
    pub total_size_bytes: u64,
    pub total_size_human: String,
    pub reclaimable_bytes: u64,
    pub reclaimable_human: String,
    pub errors: u64,
}

#[derive(Serialize)]
pub struct Report {
    pub summary: Summary,
    pub largest_files: Vec<FileReport>,
    pub duplicate_sets: Vec<DupReport>,
    pub largest_directories: Vec<DirReport>,
    pub by_extension: Vec<ExtReport>,
}

/// Assemble the final report from raw scan + dedup results.
/// `threshold` filters the largest-files list (0 = no filter).
pub fn build_report(
    cli: &Cli,
    scan: &ScanResult,
    dupes: &[DuplicateSet],
    threshold: u64,
) -> Report {
    // Largest files (optionally filtered by --larger-than), biggest first.
    let mut files: Vec<&FileEntry> = scan.files.iter().filter(|f| f.size >= threshold).collect();
    files.sort_by(|a, b| b.size.cmp(&a.size));
    let largest_files = files
        .iter()
        .take(cli.top)
        .map(|f| FileReport {
            path: f.path.display().to_string(),
            size_bytes: f.size,
            size_human: format_size(f.size),
        })
        .collect();

    // Total reclaimable is summed over ALL duplicate sets, not just the shown ones.
    let reclaimable: u64 = dupes.iter().map(|d| d.reclaimable()).sum();
    let duplicate_sets = dupes
        .iter()
        .take(cli.top)
        .map(|d| DupReport {
            hash: d.hash.clone(),
            size_bytes: d.size,
            size_human: format_size(d.size),
            count: d.paths.len(),
            reclaimable_bytes: d.reclaimable(),
            reclaimable_human: format_size(d.reclaimable()),
            paths: d.paths.iter().map(|p| p.display().to_string()).collect(),
        })
        .collect();

    // Largest directories (recursive size), excluding the root itself (== total).
    let mut dirs: Vec<(&PathBuf, u64)> = scan
        .dir_sizes
        .iter()
        .filter(|(p, _)| **p != scan.root)
        .map(|(p, s)| (p, *s))
        .collect();
    dirs.sort_by(|a, b| b.1.cmp(&a.1));
    let largest_directories = dirs
        .iter()
        .take(cli.top)
        .map(|(p, s)| DirReport {
            path: p.display().to_string(),
            size_bytes: *s,
            size_human: format_size(*s),
        })
        .collect();

    // Space by extension, biggest first.
    let mut exts: Vec<(&String, (u64, u64))> =
        scan.ext_sizes.iter().map(|(k, v)| (k, *v)).collect();
    exts.sort_by(|a, b| b.1 .1.cmp(&a.1 .1));
    let by_extension = exts
        .iter()
        .take(cli.top)
        .map(|(k, (count, bytes))| ExtReport {
            extension: (*k).clone(),
            count: *count,
            size_bytes: *bytes,
            size_human: format_size(*bytes),
        })
        .collect();

    Report {
        summary: Summary {
            scan_path: scan.root.display().to_string(),
            files_scanned: scan.files.len(),
            directories: scan.dir_count,
            total_size_bytes: scan.total_size,
            total_size_human: format_size(scan.total_size),
            reclaimable_bytes: reclaimable,
            reclaimable_human: format_size(reclaimable),
            errors: scan.error_count,
        },
        largest_files,
        duplicate_sets,
        largest_directories,
        by_extension,
    }
}

fn section(title: &str) {
    println!("{title}");
    println!("{}", "-".repeat(title.len().max(20)));
}

/// Print the human-readable report to STDOUT.
pub fn print_human(report: &Report, threshold: u64) {
    let s = &report.summary;
    println!("Storage analysis: {}", s.scan_path);
    println!("{}", "=".repeat(60));
    println!("Files scanned : {}", s.files_scanned);
    println!("Directories   : {}", s.directories);
    println!(
        "Total size    : {} ({} bytes)",
        s.total_size_human, s.total_size_bytes
    );
    println!(
        "Reclaimable   : {} ({} bytes) from duplicate files",
        s.reclaimable_human, s.reclaimable_bytes
    );
    if s.errors > 0 {
        println!(
            "Errors        : {} entr{} skipped (run with --debug for details)",
            s.errors,
            if s.errors == 1 { "y" } else { "ies" }
        );
    }
    println!();

    let title = if threshold > 0 {
        format!("Largest files (larger than {})", format_size(threshold))
    } else {
        "Largest files".to_string()
    };
    section(&title);
    if report.largest_files.is_empty() {
        println!("  (none)");
    } else {
        for f in &report.largest_files {
            println!("  {:>12}  {}", f.size_human, f.path);
        }
    }
    println!();

    section("Duplicate files");
    if report.duplicate_sets.is_empty() {
        println!("  (none found)");
    } else {
        for d in &report.duplicate_sets {
            let short = &d.hash[..d.hash.len().min(12)];
            println!(
                "  [{}] {} copies × {} each — {} reclaimable",
                short, d.count, d.size_human, d.reclaimable_human
            );
            for p in &d.paths {
                println!("      {p}");
            }
        }
    }
    println!();

    section("Largest directories");
    if report.largest_directories.is_empty() {
        println!("  (none)");
    } else {
        for d in &report.largest_directories {
            println!("  {:>12}  {}", d.size_human, d.path);
        }
    }
    println!();

    section("Space by extension");
    if report.by_extension.is_empty() {
        println!("  (none)");
    } else {
        for e in &report.by_extension {
            let label = if e.extension == "<none>" {
                "(no extension)".to_string()
            } else {
                format!(".{}", e.extension)
            };
            println!("  {:>12}  {:>7} files  {}", e.size_human, e.count, label);
        }
    }
}
