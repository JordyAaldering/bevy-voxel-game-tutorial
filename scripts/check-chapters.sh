#!/bin/bash
# Compile (cargo check, all targets: bins incl. structure_editor, tests, examples) for several chapters.
#   check-chapters.sh              the active chapter and the one before it
#   check-chapters.sh 15 22 23     these chapters
#   check-chapters.sh --all        every chapter from 1 to the active one
#   --test                         also run `cargo test` for each chapter
#   --jobs N                       number of chapters checked at the same time (1-4, default 4, less if memory is low)
# Prints one line per chapter, in order, plus the first diagnostics of chapters that have any. Exit code 1 if any
# chapter has errors, failing tests or warnings, 2 for wrong arguments.
#
# How it works: all chapters are checked against one snapshot of the sources, taken at the start, so later edits are
# not seen and the real Cargo.toml is never changed. target/check-workers has 4 slots; chapter N always uses slot N % 4.
# A slot holds one build directory (dependencies are shared by its chapters) and one package directory chNN per chapter,
# with its own package version. Cargo therefore keeps the chapters apart, and only rebuilds those whose sources changed.
# A new slot starts from a copy-on-write clone of target/debug. target/check-workers is safe to delete; do that together
# with `cargo clean`, because the clones keep the disk blocks of the old target/debug in use.
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root" || exit 2
slots=4

usage() { sed -n '2,7s/^# \{0,1\}//p' "$0" >&2; exit 2; }

active=$((10#$(grep -o 'path = "src/chapter[0-9]*\.rs"' Cargo.toml | grep -o '[0-9]\+')))
chapters=(); run_tests=0; jobs=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --all) chapters=($(seq 1 "$active")) ;;
        --test) run_tests=1 ;;
        --jobs) shift; [[ "${1:-}" =~ ^[1-4]$ ]] || usage; jobs=$1 ;;
        *)
            [[ "$1" =~ ^[0-9]+$ && -f "src/chapter$(printf '%02d' "$((10#$1))").rs" ]] || usage
            chapters+=($((10#$1)))
            ;;
    esac
    shift
done
[[ ${#chapters[@]} -eq 0 ]] && chapters=($((active - 1)) "$active")

mkdir -p target/check-workers || exit 2
exec 9>"$root/target/.check-chapters.lock"
flock -w 300 9 || { echo "another check-chapters run is still active after 5 minutes" >&2; exit 2; }

if [[ -z "$jobs" ]]; then
    # About 1.2 GB per job (rustc for several targets at once).
    jobs=$(awk '/MemAvailable/ { print int($2 / 1200000) }' /proc/meminfo)
fi
((jobs > slots)) && jobs=$slots
((jobs < 1)) && jobs=1
threads=$((($(nproc) + jobs - 1) / jobs))

# Each job is its own process group (set -m), so stopping it also stops its cargo. Jobs keep the lock (fd 9) open: if
# this script is killed, a new run waits until the leftover jobs are done.
set -m
pids=()
results=$(mktemp -d) || exit 2
trap 'rm -rf "$results"' EXIT
trap 'for p in "${pids[@]}"; do kill -- "-$p" 2>/dev/null; done; exit 130' INT TERM HUP

snapshot="$results/snapshot"
mkdir "$snapshot" && cp -r --reflink=auto src examples ws build.rs Cargo.toml Cargo.lock "$snapshot/" || exit 2

# Give a new slot $1 the dependencies that target/debug already has.
prepare_slot() {
    local target="$1/target" item
    [[ -d "$target/debug" || ! -d "$root/target/debug/build" ]] && return 0
    rm -rf "$target.new"
    mkdir -p "$target.new/debug" || return 1
    for item in .fingerprint build deps; do  # recent versions of cargo keep everything in `build`
        [[ -d "$root/target/debug/$item" ]] || continue
        cp -a --reflink=always "$root/target/debug/$item" "$target.new/debug/" 2>/dev/null || {
            rm -rf "$target.new"  # no copy-on-write on this disk: cargo builds the dependencies once instead
            return 0
        }
    done
    mv "$target.new" "$target"
}

# Make package directory $1 equal to the snapshot, for chapter $2 (two digits). Only files whose contents differ are
# written, and they get the current time. So cargo sees every change, also one that kept or restored an old mtime.
sync_package() {
    local dir=$1 name=$2 file
    mkdir -p "$dir" && ln -sfn "$root/assets" "$dir/assets" || return 1
    while IFS= read -r file; do
        [[ "$file" == Cargo.toml || "$file" == Cargo.lock ]] && continue
        cmp -s "$snapshot/$file" "$dir/$file" && continue
        mkdir -p "$(dirname "$dir/$file")" && cp "$snapshot/$file" "$dir/$file" || return 1
    done < <(cd "$snapshot" && find . -type f -printf '%P\n')
    while IFS= read -r file; do
        [[ -e "$snapshot/$file" ]] || rm -f "${dir:?}/$file"
    done < <(cd "$dir" && find src examples ws -type f)
    # The version makes this a different package for cargo. Its cache goes by name and version, not by directory, so
    # without this the chapters of a slot would reuse each other's cfg flags from build.rs.
    sed -e "s|path = \"src/chapter[0-9]*\.rs\"|path = \"src/chapter$name.rs\"|" \
        -e "s|^version = .*|version = \"0.0.$((10#$name))\"|" \
        "$snapshot/Cargo.toml" >"$results/$name.toml" || return 1
    sed "/^name = \"voxel\"/{n;s|.*|version = \"0.0.$((10#$name))\"|}" \
        "$snapshot/Cargo.lock" >"$results/$name.lock" || return 1
    cmp -s "$results/$name.toml" "$dir/Cargo.toml" || cp "$results/$name.toml" "$dir/Cargo.toml" || return 1
    cmp -s "$results/$name.lock" "$dir/Cargo.lock" || cp "$results/$name.lock" "$dir/Cargo.lock"
}

# Check one chapter (two digits) in slot directory $1; leaves the report and the exit status for the main process.
check_chapter() {
    local slot=$1 name=$2 log code tlog="" errors warnings status="ok"
    sync_package "$slot/ch$name" "$name" && cd "$slot/ch$name" || return 1
    export CARGO_TARGET_DIR="$slot/target"
    log=$(cargo check -j "$threads" --all-targets --message-format short 2>&1)
    code=$?
    errors=$(grep -cE '^[^ ]+: error|^error(\[|:)' <<<"$log")
    warnings=$(grep -cE '^[^ ]+: warning' <<<"$log")
    [[ $code -ne 0 && $errors -eq 0 ]] && errors=1
    if [[ $run_tests -eq 1 && $errors -eq 0 ]]; then
        tlog=$(cargo test -j "$threads" -q 2>&1) || status="TESTS FAILED"
    fi
    [[ $warnings -gt 0 && "$status" == "ok" ]] && status="WARNINGS"
    [[ $errors -gt 0 ]] && status="FAILED"
    {
        printf "chapter %s: %s (%d errors, %d warnings)\n" "$name" "$status" "$errors" "$warnings"
        if [[ $errors -gt 0 || $warnings -gt 0 ]]; then
            grep -E '^[^ ]+: (error|warning)|^error' <<<"$log" | sort -u | head -15 | sed 's/^/    /'
        fi
        if [[ "$status" == "TESTS FAILED" ]]; then
            grep -E 'panicked|FAILED|failed|^error' <<<"$tlog" | head -15 | sed 's/^/    /'
        fi
    } >"$results/$name"
    [[ "$status" == "ok" ]] && touch "$results/$name.ok"
}

# Slot s is handled by job s % jobs.
for ((job = 0; job < jobs; job++)); do
    (
        for ch in "${chapters[@]}"; do
            ((ch % slots % jobs == job)) || continue
            slot="$root/target/check-workers/slot$((ch % slots))"
            prepare_slot "$slot" || continue
            (check_chapter "$slot" "$(printf '%02d' "$ch")")
        done
    ) &
    pids+=($!)
done
wait

failed=0
for ch in "${chapters[@]}"; do
    name=$(printf '%02d' "$ch")
    cat "$results/$name" 2>/dev/null || echo "chapter $name: NOT CHECKED (worker failed)"
    [[ -e "$results/$name.ok" ]] || failed=1
done
exit $failed
