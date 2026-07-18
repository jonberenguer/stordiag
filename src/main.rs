mod cli;
mod dedup;
mod report;
mod scan;
mod util;

use anyhow::Result;
use clap::Parser;
use cli::Cli;
use log::debug;
use std::io::Write;

fn main() {
    if let Err(err) = run() {
        // One clear, non-zero-exit error line to STDERR.
        eprintln!("stordiag: error: {err:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();

    // Logging: DEBUG when --debug, INFO otherwise. Everything goes to STDERR so
    // STDOUT stays clean for the report / JSON. Honors RUST_LOG if set.
    let default_level = if cli.debug { "debug" } else { "info" };
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or(default_level),
    )
    .target(env_logger::Target::Stderr)
    .format(|buf, record| writeln!(buf, "[{}] {}", record.level(), record.args()))
    .init();

    debug!("parsed cli: {cli:?}");

    let threshold = match &cli.larger_than {
        Some(s) => util::parse_size(s)?,
        None => 0,
    };
    if threshold > 0 {
        debug!(
            "largest-files threshold: {} bytes ({})",
            threshold,
            util::format_size(threshold)
        );
    }

    let scanned = scan::scan(&cli)?;
    debug!(
        "scan complete: {} files, {} dirs, {} bytes, {} errors",
        scanned.files.len(),
        scanned.dir_count,
        scanned.total_size,
        scanned.error_count
    );

    let dupes = dedup::find_duplicates(&scanned.files);
    debug!("found {} duplicate set(s)", dupes.len());

    let report = report::build_report(&cli, &scanned, &dupes, threshold);

    if cli.json {
        let json = serde_json::to_string_pretty(&report)?;
        println!("{json}");
    } else {
        report::print_human(&report, threshold);
    }

    Ok(())
}
