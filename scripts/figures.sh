#!/bin/bash
# Render the TikZ figures in docs/figures/*.tex to SVG in target/figures/ (book.sh calls this and
# copies them into the book's img/, so chapters reference them as img/NAME.svg).
#   figures.sh                 every figure whose .tex (or a shared include) is newer than its .svg
#   figures.sh --force         every figure
#   figures.sh NAME...         these figures (basename without .tex, e.g. chapter03-face-order)
# Files without a \documentclass line (style.tex, cube.tex, ...) are shared includes, not figures.
# Needs pdflatex (TikZ, standalone, helvet, lmodern) and pdftocairo (poppler-utils).
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
src="$root/docs/figures"
out="$root/target/figures"
for tool in pdflatex pdftocairo; do
    command -v $tool > /dev/null || { echo "figures.sh: $tool not found (install TeX Live and poppler)"; exit 1; }
done

mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

force=0; names=(); scale=1.5
for a in "$@"; do
    case "$a" in
        --force) force=1 ;;
        *) names+=("$a") ;;
    esac
done

if [ ${#names[@]} -eq 0 ]; then
    for f in "$src"/*.tex; do
        grep -q '^\\documentclass' "$f" && names+=("$(basename "$f" .tex)")
    done
    # A changed include invalidates every figure.
    newest_include=$(grep -L '^\\documentclass' "$src"/*.tex | xargs ls -t | head -n 1)
fi

failed=0
for name in "${names[@]}"; do
    tex="$src/$name.tex"; svg="$out/$name.svg"
    [ -f "$tex" ] || { echo "missing: $tex"; failed=1; continue; }
    if [ $force -eq 0 ] && [ -f "$svg" ] && [ "$svg" -nt "$tex" ] \
        && { [ -z "${newest_include:-}" ] || [ "$svg" -nt "$newest_include" ]; }; then
        continue
    fi

    if TEXINPUTS="$src:" pdflatex -interaction=nonstopmode -halt-on-error \
        -output-directory "$tmp" "$tex" > "$tmp/$name.out" 2>&1; then
        pdftocairo -svg "$tmp/$name.pdf" "$tmp/$name.svg"
        # Display at $scale x the printed size, so figure text matches the body text in a browser.
        # Only width/height change; the viewBox keeps the drawing itself untouched.
        awk -v k="$scale" 'done || !/<svg / { print; next }
                { match($0, /width="[0-9.]+pt"/); w = substr($0, RSTART+7, RLENGTH-10)
                  match($0, /height="[0-9.]+pt"/); h = substr($0, RSTART+8, RLENGTH-11)
                  sub(/width="[0-9.]+pt"/, sprintf("width=\"%.3fpt\"", w*k))
                  sub(/height="[0-9.]+pt"/, sprintf("height=\"%.3fpt\"", h*k))
                  print; done = 1 }' "$tmp/$name.svg" > "$svg"
        echo "ok      $name"
    else
        echo "FAILED  $name"
        grep -A3 '^!' "$tmp/$name.log" | head -n 8 | sed 's/^/        /'
        failed=1
    fi
done
exit $failed
