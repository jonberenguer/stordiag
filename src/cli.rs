use clap::Parser;
use std::path::PathBuf;

/// Command-line interface definition for stordiag.
#[derive(Parser, Debug)]
#[command(
    name = "stordiag",
    version,
    about = "Storage diagnostics: usage summary, duplicate files, and largest files/directories.",
    long_about = None
)]
pub struct Cli {
    /// Path to analyze (defaults to the current directory).
    #[arg(default_value = ".")]
    pub path: PathBuf,

    /// Only list files larger than SIZE in the largest-files report, e.g. 100M, 2G, 500K.
    #[arg(long, value_name = "SIZE")]
    pub larger_than: Option<String>,

    /// Glob pattern to exclude; repeatable. Matched against both the file name and the full path.
    /// Example: --exclude '*.log' --exclude 'node_modules'
    #[arg(long, value_name = "PATTERN")]
    pub exclude: Vec<String>,

    /// Cap the number of entries shown in each list.
    #[arg(long, default_value_t = 20)]
    pub top: usize,

    /// Emit machine-readable JSON to STDOUT instead of the human-readable report.
    #[arg(long)]
    pub json: bool,

    /// Follow symbolic links (off by default to avoid loops and double-counting).
    #[arg(long)]
    pub follow_symlinks: bool,

    /// Raise log verbosity to DEBUG. Diagnostics are written to STDERR only.
    #[arg(long)]
    pub debug: bool,
}
