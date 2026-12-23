#!/bin/bash
# Build the tutorial as an mdBook website (output: target/book/book/index.html).
#   book.sh            build
#   book.sh serve      build, serve on http://localhost:3000, and rebuild when docs/ changes (refresh by hand)
# Assembles target/book/src from docs/chapter*.md and docs/img/, turns README.md into the
# introduction (without its chapter list, which is the sidebar now), and generates SUMMARY.md
# from each chapter's first "# " heading, the same way the wiki workflow names its pages.
# Needs `mdbook` and `mdbook-katex` (cargo install mdbook mdbook-katex).
# Figures are pre-rendered SVGs in docs/img; after editing docs/figures/*.tex run scripts/figures.sh.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target/book"

assemble() {
    # Empty src/ rather than removing it: `mdbook serve` stops watching a deleted directory.
    mkdir -p "$out/src"
    find "$out/src" -mindepth 1 -delete
    cp "$root/book/book.toml" "$root/book/custom.css" "$out/"
    cp -r "$root/docs/img" "$out/src/img"
    cp "$root"/docs/chapter*.md "$out/src/"

    # Introduction: the README up to its chapter list, with docs/ paths made relative.
    sed -e '/^## Chapters/,$d' -e 's#docs/##g' "$root/README.md" > "$out/src/README.md"

    {
        echo "# Summary"
        echo
        echo "[Introduction](README.md)"
        echo
        for file in "$root"/docs/chapter*.md; do
            name=$(basename "$file" .md)
            title=$(sed -n 's/^# //p' "$file" | head -n 1)
            echo "- [${title:-$name}]($name.md)"
        done
    } > "$out/src/SUMMARY.md"
}

assemble
case "${1:-build}" in
    build) mdbook build "$out" && echo "built: $out/book/index.html" ;;
    serve)
        # `mdbook serve` misses changes under the git-ignored target/, so rebuild here and serve
        # the output with a plain static server. Refresh the page after saving.
        mdbook build "$out"
        python3 -m http.server 3000 --bind 127.0.0.1 --directory "$out/book" &
        server=$!
        trap 'kill $server 2>/dev/null' EXIT
        echo "serving: http://localhost:3000"
        while kill -0 $server 2>/dev/null; do
            if [ -n "$(find "$root/docs" "$root/README.md" "$root/book" -newer "$out/src/SUMMARY.md" | head -n 1)" ]; then
                assemble
                mdbook build "$out" 2>&1 | grep -v ' INFO ' || true
                echo "rebuilt"
            fi

            sleep 1
        done
        ;;
    *) echo "usage: book.sh [build|serve]"; exit 2 ;;
esac
