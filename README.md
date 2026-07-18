# stordiag

`stordiag` is a storage-analysis command-line tool. Point it at a directory (or
the current one) and it reports how space is being used: duplicate files, the
largest files and directories, a breakdown by file type, and how much space you
could reclaim.

## Features
- **Duplicate detection** — finds byte-identical files and lists every copy's
  full path, plus reclaimable space per set. Accurate (size → head-bytes →
  full SHA-256 funnel), and fast (hashing is parallelized across CPU cores).
- **Largest files** — with an optional `--larger-than` size filter.
- **Excludes** — repeatable `--exclude` glob patterns.
- **Largest directories** — cumulative (recursive) size ranking.
- **Space by extension** — where your bytes actually live.
- **Summary** — files scanned, total size, total reclaimable space.
- **JSON output** — `--json` for scripting; human report otherwise.

## Usage
```
stordiag [PATH] [OPTIONS]
```
`PATH` defaults to the current directory.

### Options
| Flag | Description |
|------|-------------|
| `--larger-than SIZE` | Only list files larger than `SIZE` (e.g. `100M`, `2G`, `500K`) in the largest-files report. Base-1024 units. |
| `--exclude PATTERN` | Glob to exclude; repeatable. Matched against file name **and** full path. e.g. `--exclude '*.log' --exclude 'node_modules'`. |
| `--top N` | Cap entries shown in each list (default: `20`). |
| `--json` | Emit machine-readable JSON to STDOUT instead of the human report. |
| `--follow-symlinks` | Follow symbolic links (off by default). |
| `--debug` | Raise verbosity to DEBUG. Diagnostics go to **STDERR only**. |
| `-h`, `--help` / `-V`, `--version` | Standard help/version. |

### Examples
```bash
# Analyze the current directory
stordiag

# Analyze a specific path, only show files bigger than 100 MiB
stordiag /var/data --larger-than 100M

# Exclude build/vcs noise, show top 10 of each list
stordiag ~/projects --exclude '.git' --exclude 'target' --exclude '*.tmp' --top 10

# Machine-readable output for further processing
stordiag /srv --json > report.json

# Troubleshoot (e.g. permission errors) with verbose diagnostics on STDERR
stordiag /etc --debug 2> debug.log
```

## Output & streams
- The report (human or JSON) is written to **STDOUT**.
- All logs, warnings, and `--debug` diagnostics are written to **STDERR**, so you
  can safely pipe or redirect STDOUT.
- Exit code is non-zero on a fatal error (bad path, invalid size/glob). Per-file
  problems (e.g. permission denied) are counted, reported in the summary, logged
  to STDERR, and do not abort the scan.

## Duplicate detection: how it works
1. **Group by size.** Files with a unique size cannot be duplicates — skipped for free.
2. **Head-chunk pre-filter.** Same-size files are compared by their first 4 KiB.
3. **Full SHA-256.** Only the survivors are fully hashed (in parallel). Matching
   hashes form a duplicate set.

Empty files are ignored (they reclaim nothing).

## Build
Requires a Rust toolchain (`cargo`).

```bash
./build.sh          # → dist/stordiag (statically linked)
./build.sh --debug  # verbose build tracing to STDERR
```

The build produces a **statically linked** Linux x86_64 binary in `dist/`. On this
Alpine (musl) host it builds natively with `-C target-feature=+crt-static`; on a
glibc host it targets `x86_64-unknown-linux-musl`. See `CLAUDE.md` for details.

Verify:
```bash
file dist/stordiag   # expect: ... statically linked
ldd  dist/stordiag   # expect: not a dynamic executable
```

## Tests
```bash
cargo test
```
