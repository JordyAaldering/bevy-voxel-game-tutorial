# Chapter gates: one codebase, every chapter

## Goal

The repository must build any past chapter by switching the bin path, and readers diff consecutive chapters to see
what is new. So a change for chapter N must keep the behaviour of chapters < N and keep the diff of chapter N small.

**Retroactive by default** (decided 2026-12-08). Refactors, and features that belong in an earlier chapter, are
applied to every chapter from the earliest one they fit, not added under a new `sinceNN` for the current chapter.
Code then looks clean from the chapter that introduces it, and the number of gates goes down. Past
`docs/chapterNN.md` texts may need updating, so a plan lists which ones.

## Crate roots

- `src/chapterNN.rs` (01–24) is each a complete `main` crate root with its own `mod ...;` list and
  `use crate::{x::*, ...}`.
- `Cargo.toml` has one `[[bin]] name = "main"` whose `path` picks the active chapter. `scripts/chapter.sh N` rewrites
  it. `scripts/run-chapter.sh N` runs a chapter (switching and restoring `Cargo.toml`) with its own
  `savedata/chapterNN`.
- Shared modules import what they need from the root by name (`use crate::{ChunkCoord, VoxelWorld};`), see "Contract with
  the crate root" below.
- `mod voxel` holds the whole `VoxelType` enum until ch18. From ch19 it only holds the lists of `BlockType` and
  `TerrainType`, inside the `voxel_ids!` macro of `voxel_type.rs`. That shared file has the packed `VoxelType` and
  `VoxelTypeItem`. The position in a list is the id in saved chunks: add new types at the end only.
- When chapter NN adds a type: ch19 and later share `voxels.json` and the tables in the tests of `voxel_type.rs`. Copy
  the old JSON for the older chapters (as `voxels_ch15.json` does for ch15–18) and gate its path in `voxel_atlas.rs`
  and in the test `lists_match_voxels_json`, because the atlas rejects unknown keys. Put `#[cfg(sinceNN)]` before a
  new entry in the test tables.
- Plugin order matters twice: `SavePlugin` (ch14+) is first, because it parses the command line and sets the save
  directory; `WorldGenPlugin` (ch16+) comes after it, because it loads `WorldConfig` (ch17+) from that directory. We put
  it last to keep the old load order, but that is not required. A tuple holds at most 15 plugins, so the list is split
  in two from ch22.
- Chapter files stay minimal: config, the plugin list, the `voxel` module (readers change it most, so voxel config such
  as `BlockType::light_level` lives there). New logic goes into shared modules. Early chapters still
  carry world code: `build_mesh` and `is_face_visible` (ch04–07; in `chunk.rs` from ch08), `spawn_world` (ch05–09),
  `generate_chunk` (ch04–12) and `TerrainConfig` (ch09–16).
- Chapter files may be identical when all work is in shared modules or assets (ch20 and ch21 are byte-identical).
- `src/structure_editor.rs` is a second bin, valid for ch22+: everything is inside `since22! { ... }` and a
  `#[cfg(until21)] fn main()` prints an error. The macro stays in that file, because nothing else needs a gated block
  of items: a submodule does the same with one gate. It repeats the block and terrain lists and `light_level` of the
  chapter file (keep them in sync; a test in `voxel_type.rs` compares the lists of both bins with `voxels.json`),
  calls `init_save_dir` itself instead of adding `SavePlugin`, and uses `CHUNK_WIDTH` 32, which ch23 lighting
  requires.
- `src/noise_viewer.rs` is commented out in Cargo.toml. `examples/noise.rs` includes `opensimplex2s.rs` via `#[path]`.

### Contract with the crate root

Everything a chapter file (or `structure_editor.rs`) must provide to the shared modules:

| Item | Chapters | Used by |
|---|---|---|
| a `mod` for each shared module, and `use crate::{module::*, ...}` | all | every `use crate::Item` |
| `init_state::<GameState>()` (or `insert_state`), after `DefaultPlugins` | ch02+ | player, physics, world, sky |
| `CHUNK_WIDTH`, `CHUNK_HEIGHT` | ch04+ | coordinates, chunks, meshing, noise, light |
| `voxel::VoxelType` | ch04–18 | chunks, world, meshing |
| `VoxelType::is_solid` | ch07–18 | `voxel_world.rs`, `voxel_atlas.rs` (ch15+) |
| `VoxelType::is_transparent` | ch08–18 | meshing in `chunk.rs`; ch04–07 have it for their own mesh code |
| `VoxelType::texture` | ch08–14 | meshing in `chunk.rs`; ch06–07 have it for their own mesh code |
| `VoxelType::ALL` | ch15–18 | `voxel_atlas.rs` |
| `voxel::BlockType` and `voxel::TerrainType`, made with `voxel_ids!` | ch19+ | `voxel_type.rs`, atlas, inventory |
| `BlockType::light_level` | ch23+ | `light.rs` |
| `TerrainConfig` | ch09–16 | player spawn, chunk loading (ch10–12), generation (ch13–16) |
| `generate_chunk` | ch10–12 | `voxel_world/chunk_loading.rs` |

The shared modules use the names at the root, not `crate::module::Item`, because some types move to another module in a
later chapter (`VoxelType`, `TerrainType`, `PlacedStructure`). The root doesn't have to import anything else for them:
each module imports its own Bevy and `std` items. Don't add to this table; put new items in a shared module.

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
- One version of a function where possible (task `fewer-cfg-gates`), with only the varying part gated:
  - a type alias with the name of the later type: `TerrainType` is `VoxelType` until ch18, `PlacedStructure` is
    `WorldCoord` until ch20. The later chapters then have no trace of the older ones;
  - a constant (`STONE` in `worldgen.rs`) or a small helper with a version per range (`notify_chunks_bordering`,
    `sample_noise`/`request_noise`);
  - a second `let` that converts the value: `#[cfg(since19)] let ore = VoxelType::from_terrain(ore);`
  - a shared helper for the equal middle part of two functions (`pack_images` in `voxel_atlas.rs`).
- A few more gates are fine when each one is a single parameter or statement and together they replace copied bodies.
  `toggle_cursor` in `player_input.rs` is the example: one version, where each chapter only adds its own condition.
- Keep separate versions when merging would gate most of the body, or when a chapter would get code whose reason only
  comes later: `ChunkGenerationPhase::next()` (one small table per range), `generate_chunk_height` (ch13–16 without
  biomes), `setup_chunk_material` (flat colour, spritesheet, atlas), `spawn_chunk` (ch08–12 and ch13+).
- Put a comment about gated code below the attribute (`#[cfg(since23)]`, comment, statement). A `//` comment above the
  attribute stays behind in the chapters where the code is removed.
- Doc comments are not gated. When a merged function does more in a later chapter, its doc comment says so in every
  chapter ("Since chapter 13 also ..."). `#[cfg_attr(since13, doc = "...")]` was tried and rejected: rustfmt splits it
  over four lines, the chapter diff shows `#[doc = "..."]`, and `outline.sh` prints the whole text as a gate. Name items
  that only exist in later chapters in plain backticks, because a link does not resolve in the earlier ones.
- When most of a file is only used from chapter NN on, move it to a submodule and gate the `mod` and `pub use` lines
  (`chunk/terrain_mesh.rs`, `marching/smooth_normals.rs`, `sky/sun.rs`, `structure/placement.rs`,
  `noise/opensimplex2s_3d.rs`).
- Leave out what is already certain: in a file that only ch17+ compiles, `all(since17, until18)` is `until18`.
  `gate-audit.sh` lists such gates.
- No warnings in any chapter (`check-chapters.sh` fails on them). Gate an unused item from the chapter that first uses
  it, or remove it. An `allow` that must stay has a reason: `#[allow(dead_code, reason = "...")]`. There are two kinds:
  - on a `mod` line of `structure_editor.rs`, for code that only the game uses. This hides nothing: the game compiles
    the same module without the `allow`;
  - on an item that only the structure editor uses, or that the text introduces before the game needs it (`unpack`).
- Assets are frozen per chapter by file name: `voxels_ch15.json` (until18) vs `voxels.json` (since19),
  `tree_ch16.json` vs `tree.json`.
- Changing a shared signature (like `NoiseSettings::area2`) needs gated versions of every caller in older chapters.
  `scripts/check-chapters.sh --all` catches this.

## Tools

- `scripts/check-chapters.sh [N...|--all] [--test] [--jobs N]`: compile chapters, up to 4 at the same time (fewer when
  memory is low). Errors, failing tests and warnings all make it fail. All chapters are checked against a snapshot
  taken at the start, so edits made during a run are not checked. Each chapter has its own package directory in
  `target/check-workers`, so only chapters whose code changed are rebuilt, and the real `Cargo.toml` is never changed.
  A second run waits for the first. Don't start it while `run-chapter.sh N` is running: that one does switch
  `Cargo.toml`, so `--all` would stop at chapter N. Delete `target/check-workers` together with `cargo clean`.
- `scripts/gate-audit.sh [--all] [FILE...]`: number of gates per file, functions and types with several versions
  (sorted by shared lines), and gates that do nothing in the chapters that compile the file. Takes less than a second.
- `scripts/chapter-diff.sh N`: diff of the expanded sources of N-1 and N. Gates on unknown predicates (features,
  target) are kept as-is. Code inside macros is only resolved when the macro body is a comma-separated expression list
  (`vec!`, `format!`); `bsn!` and similar bodies are left untouched.

## Crate versions

All chapters share one `Cargo.toml`, so a Bevy upgrade affects every chapter at once. Three crates must match Bevy's own
dependencies: `bevy-inspector-egui`, `egui_dock` (same `egui`) and `wgpu` (same as `bevy_render`). The comments in
`Cargo.toml` say why. After an upgrade, `cargo tree -i egui` and `cargo tree -i wgpu` must each find one version; then
run `scripts/check-chapters.sh --all`.

## Known issues

- `scripts/check-chapters.sh --all --test` on 2026-12-27 has no errors, failing tests or warnings in any chapter.
- Known bug: from ch17, an edit in a chunk whose ore or cave task is running is lost. The user
  decided to leave it (TODO.md, "Your decisions").
- Known crash: the process can crash (signal 11 or 6) when the game exits in its first second. Bevy still compiles
  render pipelines on a thread of the `AsyncComputeTaskPool`, and never joins that pool, while the exit handler of the
  NVIDIA driver (`libGLX_nvidia`) already frees the data under it. Only the exit code and a core dump are affected: the
  world is saved in `Last`, long before. It is not caused by our code. Not worked around:
  compiling the pipelines synchronously would make the game stutter at the start.
