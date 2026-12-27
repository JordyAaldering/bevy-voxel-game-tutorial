# CLAUDE.md: bevy-voxel

## Hard rules

The hard rules in `~/.claude/CLAUDE.md` apply in full: **git is read-only** and **nothing is uploaded**. Here that
also covers artifact/doc publishing, remote agents and cloud tasks. `.claude/hooks/guard.py` enforces most of it; the
rules apply even where the hook can't see.

## The project

A Bevy 0.20 voxel-game **tutorial**. Each chapter teaches one subject; `docs/chapterNN.md` is the published text
(published as an mdBook website on GitHub Pages, `notes/design/book.md`), and it explains ideas without showing full code.

- `src/chapterNN.rs` is the crate root of chapter NN; the active one is the `main` bin path in `Cargo.toml`.
- Shared modules are gated with `sinceNN` / `untilNN` / `onlyNN` cfg flags from `build.rs`. Every past chapter must
  still build; keep each chapter's diff small. Details: `notes/design/chapter-gates.md`.
- Chapter files hold only config, plugin wiring and the `voxel` module (from ch17; earlier ones also hold terrain code);
  logic goes in shared modules.
- New behaviour for chapter N: old code under `untilNN-1`, new under `sinceNN`, at the finest level that keeps the
  diff small.
- Check Bevy APIs against the sources in `~/.cargo/registry/src/*/bevy*` (0.20), not memory.
  `docs/features.md` lists recent features and which chapters use them.

## Save tokens: look things up with the scripts first

| Need | Command |
|---|---|
| Where are we? | `scripts/progress.sh [task]` |
| Items of a file, with lines and gates | `scripts/outline.sh FILE [--chapter N]` |
| Doc + signature of an item | `scripts/fn-doc.sh NAME \| Type::NAME [--chapter N] [--body]` |
| What chapter N changes (gates resolved) | `scripts/chapter-diff.sh N [--stat] [-- file.rs]` |
| Gates per file, functions with several versions, useless gates | `scripts/gate-audit.sh [--all] [FILE...]` |
| Expanded code of chapter N | `target/chapter-src/NN/` (after chapter-diff) |
| Markdown outline / one section | `scripts/section.sh FILE ["heading"]` |
| A term | `grep -i TERM notes/glossary.md` |
| Do chapters compile? | `scripts/check-chapters.sh [N... \| --all] [--test]` |
| Run chapter N (from ch14 with its own save dir `savedata/chapterNN`) | `scripts/run-chapter.sh N [--editor] [--seconds S] [--fresh]` |
| Render TikZ figures `docs/figures/*.tex` → `target/figures/*.svg` (book.sh does this too) | `scripts/figures.sh [--force] [NAME...]` |
| Build / preview the book website | `scripts/book.sh [serve]` (see `notes/design/book.md`) |

Read only the line ranges you need after `outline.sh`. Prefer a longer-running check over reading more code.

## Working modes

- **Coding** (`/code <task>`): planner → user approves → implementer → reviewer (independent), each a subagent in `.claude/agents/`. State lives in `notes/tasks/<task>.md`; agents pass file paths, not summaries of
  summaries. Every task ends with a short entry in `notes/chapters/chapterNN.md`.
- **Writing** (`/write N`): three stages into `notes/drafts/chapterNN/`: walkthrough with code → code replaced by
  prose → concepts-first draft. The user writes the final `docs/chapterNN.md`.
- **Reader feedback** (`/read N <section>`): a blind `chapter-reader` subagent tries to build the section from the
  text, then compares with the code → `notes/drafts/chapterNN/reader-*.md`. **Revising** (`/revise N <section>`)
  edits `docs/chapterNN.md` from that feedback in the user's voice (`notes/design/writing-style.md`).
- Small fixes outside a task: just do them, then run `scripts/check-chapters.sh`.

## Code conventions

- `cargo fmt` (config in `rustfmt.toml`); the Stop hook formats and runs `cargo check`.
- Leave a blank line after a block's closing `}` (if/else, match, let-else, loops) when more statements follow in the
  same scope. rustfmt can't enforce this but keeps the blank lines.
- Plugins are standalone: only the plugin type is `pub`, everything else private. Code others must call is a plain
  module (`pub` / `pub(super)` items), not a plugin. Never `pub(crate)`. Details: `notes/design/plugins.md`.
- Refactors and features are applied retroactively, from the earliest chapter they fit (`chapter-gates.md`).
- Doc comments on every non-trivial item: what it is for, how it works, who uses it, edge cases, performance notes.
  Keep them true when code changes; `scripts/fn-doc.sh` is how they are read.
- Decisions that matter beyond one function go in `notes/design/*.md`; new terms go in `notes/glossary.md`.
- Before calling work done: `scripts/check-chapters.sh` (active + previous chapter). Gate or signature changes in
  shared code: `--all`.

## Notes layout

`notes/design/` design decisions · `notes/glossary.md` · `notes/chapters/` coding log per chapter ·
`notes/tasks/` task state (`_template.md`) · `notes/drafts/` writing stages.
