#!/bin/bash
# Compile (cargo check, all targets: bins incl. structure_editor, tests, examples) for several chapters.
#   check-chapters.sh              the active chapter and the one before it
#   check-chapters.sh 15 22 23     these chapters
#   check-chapters.sh --all        every chapter from 1 to the active one
#   --test                         also run `cargo test` for each chapter
# Temporarily switches the bin path in Cargo.toml and always restores it. Prints one line per chapter,
# plus the first diagnostics of failing chapters. Exit code 1 if any chapter has errors.
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
exec 9>"$root/target/.check-chapters.lock" && flock -n 9 || { echo "another check-chapters run is active"; exit 2; }

active=$((10#$(grep -o 'path = "src/chapter[0-9]*\.rs"' Cargo.toml | grep -o '[0-9]\+')))
chapters=(); run_tests=0
for a in "$@"; do
    case "$a" in
        --all) chapters=($(seq 1 "$active")) ;;
        --test) run_tests=1 ;;
        *) chapters+=($((10#$a))) ;;
    esac
done
[[ ${#chapters[@]} -eq 0 ]] && chapters=($((active - 1)) "$active")

backup=$(mktemp)
cp Cargo.toml "$backup"
restore() { cp "$backup" Cargo.toml; rm -f "$backup"; }
trap restore EXIT INT TERM

failed=0
for ch in "${chapters[@]}"; do
    "$root/scripts/chapter.sh" "$ch"
    log=$(cargo check --all-targets --message-format short 2>&1)
    errors=$(grep -cE '^[^ ]+: error|^error(\[|:)' <<<"$log")
    warnings=$(grep -cE '^[^ ]+: warning' <<<"$log")
    status="ok"
    if [[ $run_tests -eq 1 && $errors -eq 0 ]]; then
        tlog=$(cargo test -q 2>&1) || { status="TESTS FAILED"; failed=1; }
    fi
    if [[ $errors -gt 0 ]]; then status="FAILED"; failed=1; fi
    printf "chapter %02d: %s (%d errors, %d warnings)\n" "$ch" "$status" "$errors" "$warnings"
    if [[ $errors -gt 0 || $warnings -gt 0 ]]; then
        grep -E '^[^ ]+: (error|warning)' <<<"$log" | sort -u | head -15 | sed 's/^/    /'
    fi
    if [[ "$status" == "TESTS FAILED" ]]; then
        grep -E 'panicked|FAILED|failed' <<<"$tlog" | head -15 | sed 's/^/    /'
    fi
done
exit $failed
