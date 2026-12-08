#!/bin/bash
# Where are we? Prints the active chapter and, for every open task in notes/tasks/, its current step.
#   progress.sh          summary of all open tasks
#   progress.sh TASK     all steps of one task (file name or part of it)
root=$(cd "$(dirname "$0")/.." && pwd)
chapter=$(grep -o 'path = "src/chapter[0-9]*\.rs"' "$root/Cargo.toml" | grep -o '[0-9]\+')
echo "Active chapter: $chapter (Cargo.toml)"
shopt -s nullglob
if [[ $# -gt 0 ]]; then
    for f in "$root"/notes/tasks/*"$1"*.md; do echo "== ${f#$root/}"; grep -E '^(# |Status:|- \[)' "$f"; done
    exit
fi
open=0
for f in "$root"/notes/tasks/*.md; do
    [[ $(basename "$f") == _* ]] && continue
    grep -qi '^Status: *done' "$f" && continue
    open=1
    title=$(grep -m1 '^# ' "$f" | sed 's/^# //')
    total=$(grep -c '^- \[[ x]\]' "$f")
    done_n=$(grep -c '^- \[x\]' "$f")
    next=$(grep -m1 '^- \[ \]' "$f" | sed 's/^- \[ \] //')
    echo "${f#$root/}: $title"
    echo "    step $((done_n + 1))/$total: ${next:-all steps done}"
done
[[ $open -eq 0 ]] && echo "No open tasks in notes/tasks/."
exit 0
