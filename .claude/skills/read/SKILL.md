---
name: read
description: Reader feedback. A blind reader subagent reads a chapter section, sketches how it would build it, then compares with the real code and writes feedback for /revise. Use when the user types /read.
argument-hint: <chapter> [section heading | all]
disable-model-invocation: true
---

# Reader feedback

The user explicitly asked for this; spawning the subagent is intended. The reader must stay independent: give it
only the chapter number and section, never your own opinion of the text or hints about the code.

1. Arguments: chapter N and a section heading (part of it is enough, as `scripts/section.sh` matches substrings).
   Without a section, show the outline (`scripts/section.sh docs/chapterNN.md`) and ask which section, or `all`.
2. Spawn `chapter-reader` in the foreground with N and the section. For several sections, run them one after
   another (they share `target/chapter-src`), or pass `all` to a single reader.
3. Relay its reply: the feedback file path, the counts per class and the top findings. Then suggest `/revise N
   <section>`.

Don't edit the chapter here.
