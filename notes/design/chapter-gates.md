# Chapter gates: one codebase, every chapter

## Goal

The repository must build any past chapter by switching the bin path, and readers diff consecutive chapters to see
what is new. So a change for chapter N must keep the behaviour of chapters < N and keep the diff of chapter N small.

**Retroactive by default** (decided 2026-12-08). Refactors, and features that belong in an earlier chapter, are
applied to every chapter from the earliest one they fit, not added under a new `sinceNN` for the current chapter.
Code then looks clean from the chapter that introduces it, and the number of gates goes down. Past
`docs/chapterNN.md` texts may need updating, so a plan lists which ones.

## Crate roots

- `src/chapterNN.rs` (01–23) is each a complete `main` crate root with its own `mod ...;` list and
  `use crate::{x::*, ...}`.
- `Cargo.toml` has one `[[bin]] name = "main"` whose `path` picks the active chapter. `scripts/chapter.sh N` rewrites it.
  `scripts/run-chapter.sh N` runs a chapter (switching and restoring `Cargo.toml`) with its own `savedata/chapterNN`.
- Shared modules depend on items in whichever chapter file is the root (`use crate::*` / `crate::X`). Every chapter file
  provides: `CHUNK_WIDTH`/`CHUNK_HEIGHT`, `mod voxel { VoxelType ... }` (inline from ch04), `is_focused`,
  `game_view_captured` (ch12+), `TerrainConfig` (ch09–16), `DEFAULT_SAVE_DIR`/`WorldSave`/`write_atomic`/`save_on_exit`
  (ch14+; `main` calls `save_dir::init_save_dir(DEFAULT_SAVE_DIR)` first).
- Chapter files stay minimal: config, plugin wiring, the `voxel` module (readers change it most, so voxel config such as
  `BlockType::light_level` lives there). New logic goes into shared modules. Early chapters (ch04–07) still carry code
  that was moved out in ch08.
- Chapter files may be identical when all work is in shared modules or assets (ch20 and ch21 are byte-identical).
- `src/structure_editor.rs` is a second bin, valid for ch22+: everything is inside `since22! { ... }` and a
  `#[cfg(until21)] fn main()` prints an error. It has its own copy of the `voxel` module (keep it in sync, including
  `#[cfg(since23)]` parts) and uses `CHUNK_WIDTH` 32, which ch23 lighting requires.
- `src/noise_viewer.rs` is commented out in Cargo.toml. `examples/noise.rs` includes `opensimplex2s.rs` via `#[path]`.

## Flags (build.rs)

build.rs reads the chapter number from the bin path and emits, for n in 1..=30 (two digits):

- `onlyNN` when active == n
- `untilNN` when active <= n (inclusive)
- `sinceNN` when active >= n (inclusive)

All are registered with `rustc-check-cfg`, so a typo is a warning.

## Conventions

- Replace an old version in chapter N with an adjacent pair: `#[cfg(untilNN-1)]` old / `#[cfg(sinceNN)]` new
  (e.g. `until22` / `since23`). Ranges: `#[cfg(all(since17, until18))]`. One chapter: `only16`.
- Tests: `#[cfg(all(test, since19))]`.
- Gate at the finest level that keeps the diff small: items, `impl` blocks, struct fields, enum variants, match arms,
  function params, plugin-tuple entries, `#[cfg(..)] { block }` statements, `#[cfg_attr(untilNN, derive(..))]`,
  `mod`/`pub use` lines in module roots.
- Whole functions are often duplicated per version range instead of gated line by line when that reads better
  (`ChunkGenerationPhase::next()`, `setup_chunk_material`, `generate_chunk_height`).
- Assets are frozen per chapter by file name: `voxels_ch15.json` (until18) vs `voxels.json` (since19),
  `tree_ch16.json` vs `tree.json`.
- Changing a shared signature (like `NoiseSettings::area2`) needs gated versions of every caller in older chapters.
  `scripts/check-chapters.sh --all` catches this.

## Tools

- `scripts/check-chapters.sh [N...|--all]`: compile chapters.
- `scripts/chapter-diff.sh N`: diff of the expanded sources of N-1 and N. Gates on unknown predicates (features,
  target) are kept as-is. Code inside macros is only resolved when the macro body is a comma-separated expression list
  (`vec!`, `format!`); `bsn!` and similar bodies are left untouched.

## Known issues

`scripts/check-chapters.sh --all` on 2026-12-08 (after `split-large-modules`): **all chapters 01–23 build** (0 errors). Remaining warnings, all
dead code (`never used` / `never read` / `never constructed`). Most were hidden behind the old build errors:

- ch02–11: `DebugGizmos::chunk_borders` / `chunk_spawn_radius` never read (their systems are `since12`).
- ch05–18: `VoxelWorldPlugin::generate_world` never read (`voxel_world.rs:50`, read only since19); ch08–11:
  `ChunkData::has_entity` unused.
- ch13–18: 1 warning (`generate_world`). The 24–40 generation-phase warnings were the chunk loading and generation
  systems never being registered in ch13–18 (gate `since19` since `87e107e`); `split-large-modules` moved that
  block back to `since13`.
- ch19: `unpack` (`chapter19.rs:270`), `voxel_atlas.rs` `icons`/`icon`, `voxel_world.rs:75` `enabled`.
- ch20–23: no warnings.

These warnings are out of scope for the build fix (`notes/tasks/fix-ch01-17-builds.md`) and are deferred to a
separate task.
