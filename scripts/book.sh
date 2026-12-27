#!/bin/bash
# Build the tutorial as an mdBook website (output: target/book/book/index.html).
#   book.sh            build
#   book.sh serve      build, serve on http://localhost:3000, and rebuild when docs/ changes (refresh by hand)
# Assembles target/book/src from docs/chapter*.md and docs/img/, turns README.md into the
# introduction (without its chapter list, which is the sidebar now), and generates SUMMARY.md
# from each chapter's first "# " heading.
# Figures (docs/figures/*.tex) are rendered by scripts/figures.sh on every assemble; it only redoes
# changed ones. Needs `mdbook` and `mdbook-katex` (cargo install mdbook mdbook-katex), plus the TeX
# tools listed in figures.sh.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target/book"

assemble() {
    # Empty src/ rather than removing it: `mdbook serve` stops watching a deleted directory.
    mkdir -p "$out/src"
    find "$out/src" -mindepth 1 -delete
    cp "$root/book/book.toml" "$root/book/custom.css" "$out/"

    # GoatCounter (book/analytics.hbs) goes into the <head> of every page, but only in the published book, so that
    # local builds and previews aren't counted.
    rm -rf "$out/theme"
    if [ "${GITHUB_ACTIONS:-}" = true ]; then
        mkdir -p "$out/theme"
        cp "$root/book/analytics.hbs" "$out/theme/head.hbs"
    fi

    "$root/scripts/figures.sh" || return 1
    cp -r "$root/docs/img" "$out/src/img"
    cp "$root/target/figures"/*.svg "$out/src/img/"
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
                if assemble && mdbook build "$out" > "$out/build.log" 2>&1; then
                    echo "rebuilt"
                else
                    grep -v ' INFO ' "$out/build.log" 2>/dev/null || true
                    echo "build failed, fix and save again"
                    touch "$out/src/SUMMARY.md"
                fi
            fi

            sleep 1
        done
        ;;
    *) echo "usage: book.sh [build|serve]"; exit 2 ;;
esac
