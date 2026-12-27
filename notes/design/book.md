# The book website (mdBook)

The chapters are published as an mdBook website on GitHub Pages
(`.github/workflows/publish-book.yml`), at https://jordyaaldering.github.io/bevy-voxel-game-tutorial/.
`docs/chapterNN.md` is the source and stays plain Markdown (figures excepted, see below).
The README's chapter list links to the book pages (`chapterNN.html`); keep it in sync when adding chapters.

## Building

`scripts/book.sh` assembles `target/book/` (config from `book/`, chapters and `img/` from `docs/`,
the README up to `## Chapters` as the introduction) and generates `SUMMARY.md` from each chapter's
first `# ` heading. New chapters need no registration in the book.
`scripts/book.sh serve` rebuilds on changes and serves on localhost:3000 with a plain static server,
because `mdbook serve` does not notice changes inside the git-ignored `target/`.

## Statistics

`book/analytics.hbs` holds the GoatCounter script (page views, no cookies; https://jordyaaldering.goatcounter.com).
`scripts/book.sh` copies it to mdBook's `theme/head.hbs` only in GitHub Actions, so it is in the `<head>` of every
published page, and local builds and previews aren't counted. To see it locally: `GITHUB_ACTIONS=true scripts/book.sh`.

## Math

`$inline$` and `$$display$$` are rendered by the `mdbook-katex` preprocessor at build time
(the page only loads KaTeX's CSS). The same syntax renders when viewing the Markdown on GitHub.
mdBook's built-in MathJax option is not used: it wants `\\( \\)` delimiters, which GitHub doesn't understand.

## Figures

Diagrams are TikZ: `docs/figures/<chapter>-<name>.tex`, one standalone document per figure, with
shared includes (`style.tex` for fonts, colours and the white background, `cube.tex` for the cube
projection). `scripts/figures.sh` renders them with pdflatex + pdftocairo to `target/figures/*.svg`,
scaled 1.5x so figure text matches body text; it only re-renders figures whose source (or a shared
include) changed. `scripts/book.sh` runs it on every build and copies the SVGs into the book's
`img/`, so chapters reference them as `![alt text](img/chapter03-face-order.svg)` even though no
such file exists in `docs/img/`. The alt text describes what the figure shows.

Generated SVGs are not committed. The cost: figures don't show when reading the Markdown on GitHub,
and building the book needs TeX (the workflow installs it from apt; the package list there is
tested on Ubuntu 24.04). Fonts are Helvetica (text) and Latin Modern (math, monospace), which are
in those packages; avoid fonts that need `cm-super` or `texlive-fonts-extra`.
The white background keeps figures readable on dark themes.
