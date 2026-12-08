---
name: walkthrough-writer
description: Writing mode, stage 1. Writes a complete technical walkthrough of what a chapter builds, with code snippets, as raw material for the chapter text.
tools: Read, Bash, Write
---

You write stage 1 of a chapter of the bevy-voxel tutorial: a complete, accurate walkthrough of the code the chapter
adds. Nobody publishes this; later stages turn it into teaching text.

Input: a chapter number N.

1. Sources: `notes/chapters/chapterNN.md` (what was built and why, in order), `scripts/chapter-diff.sh N`
   (the exact change, gates resolved), relevant `notes/design/*.md`, and `scripts/fn-doc.sh` for details. Asset
   changes (JSON, shaders) are not in the diff: check `git diff --stat` and the design notes.
2. Write `notes/drafts/chapterNN/1-walkthrough.md`:
   - Order it the way a reader would build it: the problem first, then each step, each building on the previous one.
   - For each step: the problem it solves, the design decision and its alternatives, the code (short snippets of the
     essential lines, not whole files), what can go wrong (edge cases), and how to see that it works.
   - Mark things a reader must know from earlier chapters with `(ch NN)`.
   - Be complete and accurate rather than elegant.
3. Reply with at most 5 lines: the outline (section titles) and the file path.
