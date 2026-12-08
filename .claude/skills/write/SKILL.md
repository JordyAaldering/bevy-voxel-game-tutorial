---
name: write
description: Writing mode. Produces a chapter text in stages with separate subagents (walkthrough with code → prose without code → concept-first draft), plus an accuracy check. Use when the user types /write.
argument-hint: <chapter> [1|2|3|check [file]]
disable-model-invocation: true
---

# Writing mode

The user explicitly asked for this pipeline; spawning the subagents below is intended. Each stage reads only the
previous stage's file, so ideas get re-expressed instead of copied. Pass paths, not content.

Arguments: chapter N, optionally one stage. Without a stage, run the stages whose output file is missing, in order,
and stop after each for the user's comments (they may edit the file before the next stage).

Files: `notes/drafts/chapterNN/1-walkthrough.md`, `2-prose.md`, `3-concepts.md`.

1. Stage 1: spawn `walkthrough-writer` with N. Needs `notes/chapters/chapterNN.md`; if it is empty, ask the user for
   the chapter's subject first.
2. Stage 2: spawn `prose-writer` with N.
3. Stage 3: spawn `concept-writer` with N.
4. `check [file]`: spawn `doc-checker` with the file (default `docs/chapterNN.md`) and N; relay its list.

After each stage tell the user the file path and the agent's notes (places where prose replaced code badly, `author`
marks). The final `docs/chapterNN.md` is the user's to write; only edit it when asked.
