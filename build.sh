#!/usr/bin/env bash
set -euo pipefail

# Canonical build entrypoint for stordiag.
# Produces a statically linked Linux x86_64 binary at dist/stordiag.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

NAME="stordiag"

DEBUG=0
for arg in "$@"; do
  case "$arg" in
    --debug) DEBUG=1 ;;
    *) echo "unknown build arg: $arg" >&2; exit 2 ;;
  esac
done
debug() { [[ "$DEBUG" == 1 ]] && echo "DEBUG: $*" >&2 || true; }

mkdir -p dist

# Determine the host target triple. On Alpine this is x86_64-alpine-linux-musl,
# so a native release build is already musl-based. We force crt-static so the
# result is a fully static ELF (Alpine's Rust dynamically links musl by default).
HOST_TRIPLE="$(rustc -vV | awk -F': ' '/^host:/ {print $2}')"
debug "host target triple: $HOST_TRIPLE"

case "$HOST_TRIPLE" in
  *-musl)
    # Native musl host. Force a fully static ELF via crt-static, but build with
    # an EXPLICIT --target (same triple) so Cargo enters cross-compile mode and
    # applies RUSTFLAGS only to the final binary. Without this, crt-static also
    # hits proc-macro crates (which must be dylibs) and the build fails.
    debug "musl host detected; forcing static linkage via crt-static (explicit --target)"
    export RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+crt-static"
    BIN_PATH="target/$HOST_TRIPLE/release/$NAME"
    debug "running: cargo build --release --target $HOST_TRIPLE"
    cargo build --release --target "$HOST_TRIPLE"
    ;;
  *)
    # glibc host (e.g. Debian per workspace default): build against musl target.
    TARGET="x86_64-unknown-linux-musl"
    debug "non-musl host; building for $TARGET"
    if command -v rustup >/dev/null 2>&1; then
      rustup target list --installed | grep -q "$TARGET" || rustup target add "$TARGET"
    else
      echo "WARNING: rustup not found; assuming target $TARGET is available." >&2
    fi
    BIN_PATH="target/$TARGET/release/$NAME"
    debug "running: cargo build --release --target $TARGET"
    cargo build --release --target "$TARGET"
    ;;
esac

cp "$BIN_PATH" "dist/$NAME"
echo "Built dist/$NAME"

# Report on what we produced (informational; do not fail the build on these).
file "dist/$NAME" || true
# Authoritative static check: a static binary has no NEEDED (shared library) entries.
# Note: `ldd` can print the musl loader line for static-PIE binaries, so we don't
# rely on it here.
if command -v readelf >/dev/null 2>&1; then
  if readelf -d "dist/$NAME" 2>/dev/null | grep -qi NEEDED; then
    echo "NOTE: binary has shared-library dependencies; not fully static. Inspect 'readelf -d' output." >&2
  else
    echo "Verified: statically linked (no shared-library dependencies)."
  fi
else
  echo "NOTE: readelf not available; skipping static verification." >&2
fi
