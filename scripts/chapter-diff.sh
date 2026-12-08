#!/bin/bash
# Show what a chapter changes, with all cfg gates resolved (only code enabled in each chapter, comments kept).
#   chapter-diff.sh N            changes of chapter N compared to N-1
#   chapter-diff.sh A B          changes between chapters A and B
#   options: --stat (files only)  --test (keep #[cfg(test)] code)  -- <paths> (limit to files, e.g. -- light.rs)
# The expanded sources are kept in target/chapter-src/NN for further reading.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
nums=(); opts=(); stat=""; paths=()
while [[ $# -gt 0 ]]; do
    case "$1" in
        --stat) stat="--stat"; shift ;;
        --test) opts+=(--test); shift ;;
        --) shift; paths=("$@"); break ;;
        *) nums+=("$1"); shift ;;
    esac
done
case ${#nums[@]} in
    1) to=$((10#${nums[0]})); from=$((to - 1)) ;;
    2) from=$((10#${nums[0]})); to=$((10#${nums[1]})) ;;
    *) sed -n '2,7p' "$0"; exit 1 ;;
esac
out="$root/target/chapter-src"
for n in "$from" "$to"; do
    dir="$out/$(printf %02d "$n")"
    rm -rf "$dir"
    "$root/scripts/_tool.sh" expand "$n" "$dir" "${opts[@]}"
done
a="$out/$(printf %02d "$from")"; b="$out/$(printf %02d "$to")"
cd "$out"
if [[ ${#paths[@]} -gt 0 ]]; then
    for p in "${paths[@]}"; do
        git diff --no-index $stat --no-color "$(basename "$a")/$p" "$(basename "$b")/$p" || true
    done
else
    git diff --no-index $stat --no-color "$(basename "$a")" "$(basename "$b")" || true
fi
