#!/bin/bash
# Look up terms in notes/glossary.md.
#   glossary.sh            list all terms
#   glossary.sh TEXT       entries whose term or definition contains TEXT (case-insensitive)
root=$(cd "$(dirname "$0")/.." && pwd)
g="$root/notes/glossary.md"
if [[ $# -eq 0 ]]; then
    grep -o '^- \*\*[^*]*\*\*' "$g" | sed 's/^- \*\*\(.*\)\*\*/\1/' | paste -sd ',' | sed 's/,/, /g'
else
    grep -i -- "$*" "$g" | grep '^- \*\*' || { echo "no entry for: $*"; exit 1; }
fi
