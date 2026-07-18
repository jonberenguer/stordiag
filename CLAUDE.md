# CLAUDE.md — stordiag

## What this is
A storage-analysis CLI: point it at a path and it reports total usage, duplicate
files, the largest files/directories, and a per-extension breakdown.

## Language & rationale
**Rust.** The workload is concurrent tree-walking plus CPU-bound content hashing
for duplicate detection; Rust + `rayon` parallelizes the hashing across cores and
compiles to a single static binary with no runtime dependency.

## Build
Canonical entrypoint: `./build.sh` (writes only to `dist/`).

```bash
./build.sh            # release build → dist/stordiag
./build.sh --debug    # same, with verbose build tracing to STDERR
```

### Static-linking method (host-specific)
The workspace default recipe assumes a Debian/glibc host with `rustup` and the
`x86_64-unknown-linux-musl` target added. **This host is Alpine Linux** and its
Rust toolchain reports `host: x86_64-alpine-linux-musl` — i.e. the native target
is *already* musl, and `rustup` is not installed.

`build.sh` detects this:
- **musl host** (this machine): plain `cargo build --release` with
  `RUSTFLAGS=-C target-feature=+crt-static` to force a fully static ELF (Alpine's
  Rust dynamically links musl by default).
- **non-musl host** (e.g. Debian): falls back to the documented
  `--target x86_64-unknown-linux-musl` path, adding the target via `rustup` if present.

Caveat: the workspace CLAUDE.md's `rustup target add` step does not apply here —
there is no `rustup`. The static guarantee comes from `crt-static`, verified at
the end of `build.sh` via `file`/`ldd`.

## Source layout
```
src/main.rs     # arg parsing, logging setup, orchestration
src/cli.rs      # clap Args definition
src/util.rs     # human size parse/format (+ unit tests)
src/scan.rs     # tree walk, excludes, per-dir & per-ext aggregation
src/dedup.rs    # 3-stage duplicate funnel (size → head bytes → SHA-256)
src/report.rs   # report assembly + human/JSON rendering
```

## Key design decisions
- **Dedup funnel:** group by size → prefilter by first 4096 bytes → full SHA-256
  only on survivors. Hashing stages run in parallel via `rayon`. Empty files are
  ignored (zero reclaimable). No byte-for-byte re-compare (SHA-256 is trusted).
- **Excludes:** repeatable `--exclude` glob patterns (`globset`), matched against
  both the full path and the file name; matching directories are pruned (not descended).
- **Symlinks:** not followed by default (avoids loops/double-counting); `--follow-symlinks` opts in.
- **Directory sizes:** cumulative/recursive; the root itself is omitted from the
  "largest directories" list since it equals the total.
- **Output:** human report by default; `--json` emits pretty JSON to STDOUT.
  All logs/diagnostics go to STDERR so STDOUT stays pipe-clean.
- **`--debug`:** raises log level to DEBUG (STDERR only). Also honors `RUST_LOG`.

## Tests
`cargo test` covers the size parser/formatter in `util.rs`.
