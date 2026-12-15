---
name: revise
description: Writer. Improves a chapter section of docs/chapterNN.md using the reader feedback from /read, keeping the author's own tone and keeping code snippets to a minimum. Use when the user types /revise.
argument-hint: <chapter> [section heading | all]
disable-model-invocation: true
---

# Revise a chapter section

Running this is the user asking you to edit `docs/chapterNN.md`. The text is theirs: improve it, don't rewrite it.

## Read first

- `notes/design/writing-style.md`: voice, form and the code snippet rules. Follow it closely.
- The feedback: `notes/drafts/chapterNN/reader-<section-slug>.md` (or `reader-all.md`). If none exists, stop and
  suggest `/read N <section>`.
- The section itself (`scripts/section.sh docs/chapterNN.md "<heading>"`) and a little around it for context.
- The code, only to check facts you are about to write: `scripts/fn-doc.sh`, `scripts/chapter-diff.sh N -- file.rs`.
  Never write a claim you haven't checked.

## Decide per finding

- **blocking** and **wrong text**: fix.
- **wrong guess**: fix when it breaks things or later chapters depend on the choice; otherwise a short hint is enough.
- **valid alternative**: usually leave it. At most acknowledge the choice in one sentence ("You could also ...").
- **unclear writing**: fix the sentence, keeping as many of the author's words as possible.
- **snippets**: apply the order of preference from the style guide. Add a skeleton or one small example only the
  first time a concept appears and only when the reader really got stuck; prefer naming the types and functions in
  prose. Remove a snippet only when it hands over what the chapter wants the reader to work out, and keep it when
  the exact code isn't the learning goal.
- **over-explained**: trim, but keep the facts a reader needs.

The reader is one reader. Skip findings that are about its taste, or that the next sentence already answers.

## How to edit

- Smallest change that fixes the finding: a word, a sentence, one added sentence. Restructure a section only when the
  order of ideas is the problem, and say so in the report.
- Write new sentences in the author's voice (we / I / you as in the style guide, contractions, plain words, one
  sentence per line). Don't add hype, summaries, or "Note that" filler.
- Never remove the author's opinions, asides, jokes, or links. Never put words in their mouth about their own
  experiences or preferences; if a fix needs one ("I chose this because ..."), add `<!-- author: ... -->` instead.
- Only the requested section, unless a fix needs a term introduced earlier.

## Finish

1. Append `## Revision` to the feedback file: per finding `fixed` / `skipped` and why, in one line each.
2. Report to the user in a few lines: what you changed (with line links), what you skipped and why, any
   `<!-- author: -->` marks. The changes are uncommitted; `git diff docs/chapterNN.md` shows them.
3. If you made substantial changes, suggest running `/read N <section>` again with a fresh reader.
