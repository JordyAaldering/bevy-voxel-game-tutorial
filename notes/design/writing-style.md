# Writing style of the chapters

How `docs/chapterNN.md` is written, so that edits by agents stay in the author's voice. Used by the `/revise` skill
and the `chapter-reader` agent. When in doubt, read a few paragraphs of `docs/chapter05.md` or `docs/chapter22.md`.

## Teaching approach

- Teach, don't show (see the `README.md` introduction). Explain the problem, the idea that solves it and why we
  choose it, then leave the implementation to the reader. The reader should be able to write the code, but has to
  think to do so.
- Give the facts a reader would otherwise get stuck on: names of Bevy types and functions to use, edge cases,
  ordering, off-by-one areas, coordinate conventions.
- Mention alternatives and when a reader might choose differently ("If you want, you can choose to also grow the
  world vertically").
- Out-of-scope topics get a link and one sentence, not an explanation ("I'll gloss over the details, because egui is
  out of scope for these chapters.").

## Code snippets

Keep them to a minimum; they are allowed, not forbidden. In order of preference:

1. Prose that names the types, functions and fields involved.
2. A skeleton: an empty function body, a signature, an enum with `todo!()` arms, a struct with only its fields. Good
   the first time a new concept or API shape appears (chapter 3's `match self.direction { ... todo!() ... }`).
3. A small, complete example, the first time a concept is explained, when prose would be harder to follow than code.
4. The full code, only where learning that exact code is not the point of the chapter (config structs, data formats,
   boilerplate for an out-of-scope library such as egui).

Text diagrams (```` ```text ````) and data formats (JSON, shader layouts) are welcome and don't count as code.

## Voice

- **we** for the work we do together ("We'll start with a fixed-size world of nine chunks").
- **I** for the author's own choices, opinions and experience ("Initially, I assumed a `HashMap` would be the best
  approach", "I've chosen to always show those faces", "I like to do this to ...").
- **you** where the reader decides or acts ("Whichever you choose, create a function for ...", "If you also want to do
  this, implement it now.").
- Conversational and modest: contractions (it's, we'll, don't), honest about doubts and trade-offs, no hype, no
  filler adjectives. Plain words over jargon; a term of art is introduced in _italics_ and then explained.
- Direct instructions in the imperative where the reader must do something ("Make sure ...", "Keep all chunk
  entities under ...").

## Form

- One sentence per line. Short paragraphs of a few lines.
- `#` chapter title, then an image, then a short introduction of what the chapter builds and why. `##` per concept or
  problem, `###` for its parts. Headings name the subject ("Storing the world"), not the step number.
- Code names in backticks (`VoxelWorld`, `Transform::looking_at`, `CHUNK_WIDTH`). Maths in `$...$`.
- Blockquotes (`>`) for asides: debugging tips, forward references to later chapters, deeper background.
- Links to the Bevy docs or other sources instead of re-explaining them.
- British spelling for -our words (colour, neighbour, behaviour) and "maths"; -ize is fine (serialize, follows the
  API names).
