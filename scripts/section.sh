#!/bin/bash
# Markdown navigation.
#   section.sh FILE              outline: line number and heading of every section
#   section.sh FILE "text"       print the first section whose heading contains "text" (case-insensitive),
#                                up to the next heading of the same or a higher level
set -euo pipefail
file=${1:?usage: section.sh FILE [heading]}
if [[ $# -lt 2 ]]; then
    awk '/^```/{c=!c} !c && /^#+ /{printf "%5d  %s\n", NR, $0}' "$file"
    exit
fi
awk -v want="$(tr '[:upper:]' '[:lower:]' <<<"$2")" '
    /^```/ { c = !c }
    !c && /^#+ / {
        level = index($0, " ") - 1
        if (on && level <= lvl) exit
        if (!on && index(tolower($0), want)) { on = 1; lvl = level; printf "(line %d)\n", NR }
    }
    on { print }
' "$file"
