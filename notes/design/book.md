# The book website (mdBook)

The chapters are published as an mdBook website on GitHub Pages
(`.github/workflows/publish-book.yml`), at https://jordyaaldering.github.io/bevy-voxel-game-tutorial/.
`docs/chapterNN.md` is the source and stays plain Markdown, so it also reads fine on GitHub itself.
The README's chapter list links to the book pages (`chapterNN.html`); keep it in sync when adding chapters.

## Building

`scripts/book.sh` assembles `target/book/` (config from `book/`, chapters and `img/` from `docs/`,
the README up to `## Chapters` as the introduction) and generates `SUMMARY.md` from each chapter's
first `# ` heading. New chapters need no registration in the book.
`scripts/book.sh serve` rebuilds on changes and serves on localhost:3000 with a plain static server,
because `mdbook serve` does not notice changes inside the git-ignored `target/`.

## Math

`$inline$` and `$$display$$` are rendered by the `mdbook-katex` preprocessor at build time
(the page only loads KaTeX's CSS). The same syntax renders when viewing the Markdown on GitHub.
mdBook's built-in MathJax option is not used: it wants `\\( \\)` delimiters, which GitHub doesn't understand.

## Figures

Diagrams are TikZ: `docs/figures/<chapter>-<name>.tex`, one standalone document per figure, with
shared includes (`style.tex` for colours and the white background, `cube.tex` for the cube
projection). `scripts/figures.sh` renders them with pdflatex + pdftocairo to `docs/img/*.svg`,
scaled 1.5x so figure text matches body text. The SVGs are committed, so the book build
needs no TeX and the figures also show when viewing the Markdown on GitHub. The white background keeps figures readable on dark themes.
Chapters reference them as plain images: `![alt text](img/chapter03-face-order.svg)`; the alt
text describes what the figure shows.
