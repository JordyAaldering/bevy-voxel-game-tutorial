#!/bin/bash
# Build (if needed) and run tools/chapter-src. Used by the other scripts; run from anywhere.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
bin="$root/tools/chapter-src/target/release/chapter-src"
src="$root/tools/chapter-src/src/main.rs"
if [[ ! -x "$bin" || "$src" -nt "$bin" ]]; then
    (cd "$root/tools/chapter-src" && cargo build --release --offline -q 2>&1 >&2 || cargo build --release -q >&2)
fi
cd "$root"
exec "$bin" "$@"
