# TODO: code quality cleanup

Cleanup to do before adding more features. Each item says what to improve, why, and how to work on it with Claude.
Rough order: item 0 is decided. Finish item 1 first, because it blocks everything else. Do 2–6 before 11, so the new
feature lands in the cleaner structure.

## 0. ✅ Decided: retroactive

Every cleanup changes the shared code for **every chapter**, so the cleaner structure exists from the chapter that
introduced the code. Chapter diffs stay small and readable. The cost is that past `docs/chapterNN.md` texts may need
updating. The same goes for new features that belong in an earlier chapter (item 11).

The rule is now in `notes/design/chapter-gates.md` and `CLAUDE.md`, and the planner agent has to list the
`docs/chapterNN.md` texts a change affects, so you don't need to repeat it in each request.

## 1. Make every chapter build again (half done)

**Done:** you went back to the crate versions Bevy 0.20 uses (`egui_dock` 0.21, `wgpu` 30), and chapters 18–23 build
again. Pinning versions by hand will break again on the next upgrade. To prevent that, use what Bevy re-exports
(`bevy::render::render_resource` instead of `wgpu`, `bevy_egui::egui`), or add a comment in `Cargo.toml` that says
why each version is pinned.

**Still broken:** `scripts/check-chapters.sh --all` (2026-12-08) fails for **chapters 1–17**, with 3–4 errors each.
That matches the old "Known issues" in `notes/design/chapter-gates.md`: `player.rs` imports `GameViewport` before ch12,
`InputSettings::move_speed` is missing in ch02–06, `NoiseSettings::area2` changed its signature without a gate, and
`debug_gizmos.rs` reads `generation_phase` in ch12. Until these build, a retroactive change can't be checked against
the chapters it affects, so this blocks every other item.

**With Claude:** `/code fix the known build failures of chapters 1–17 listed in chapter-gates.md`. Ask the reviewer to
run `scripts/check-chapters.sh --all --test`, and the documenter to empty "Known issues" afterwards.

## 2. Split `voxel_world.rs` into smaller modules with their own plugins

`voxel_world.rs` has 1527 lines and 123 of the crate's gates. It contains world storage (`VoxelWorld`), chunk loading
around the player, terrain generation (height, caves, ores, structures), the generation task pipeline, meshing tasks,
material setup, saving and structure placement. A possible split, following `notes/design/plugins.md`
(a plugin exposes only its plugin type; code that others call is a plain module):

- `voxel_world.rs`, a **module**: `VoxelWorld` and its `pub` get/set methods. No plugin.
- `worldgen/`, a **module** with `height.rs`, `caves.rs`, `ores.rs`, `structures.rs`: `pub` pure functions on
  `ChunkData` with no ECS.
- `chunk_loading.rs`, a **plugin**: spawn, retire and despawn around the load centre. Only `ChunkLoadingPlugin`
  is `pub`.
- `chunk_pipeline.rs`, a **plugin**: `start_/poll_chunk_generation_tasks` and the meshing tasks. Only
  `ChunkPipelinePlugin` is `pub`.
- `chunk_material.rs`: the four versions of `setup_chunk_material`. Other code reads `ChunkMaterial`, so this is a
  module, or a private part of the pipeline plugin if only that plugin uses it.

`VoxelWorldPlugin` then only adds the sub-plugins (or the chapter file adds them directly). Moving a module does not change behaviour, but it does show up in
every chapter diff, so do it retroactively (item 0).

**With Claude:** do one module per `/code` task, starting with the easiest: "`/code` move the terrain generation
functions out of voxel_world.rs into a worldgen module, no behaviour change". Tell the planner it has to name the
chapters whose diff changes. `scripts/chapter-diff.sh N --stat` should only show the move.

## 3. Turn chapter-file glue into plugins

The chapter files do more than config and wiring. `chapter23.rs` contains `WorldSave`, `write_atomic`, `save_on_exit`,
`is_focused`, `game_view_captured` and the `insert_resource` calls for `WorldConfig` and `Structures`. Each chapter
repeats this code with small differences. Some modules also have no plugin of their own: lighting is wired inside
`voxel_world.rs`, and the player uses `register(app)` functions instead of sub-plugins. Candidates:

- `save.rs` with `SavePlugin`: `WorldSave`, `write_atomic`, `save_on_exit`, `SAVE_DIR` and `VoxelWorld::save`.
- `WorldGenPlugin`: loads `WorldConfig` and `Structures` itself.
- Run conditions (`is_focused`, `game_view_captured`) in `game_view.rs`, or replaced by item 6.
- `LightPlugin` in `light.rs`.

After this, a chapter file should only hold constants, the `voxel` module and a list of plugins. Each new plugin
follows `notes/design/plugins.md`. For example, `SavePlugin` should not export `write_atomic`. If something else
needs to save, put that in a `save` module with `pub` functions and keep the systems in the plugin.

**With Claude:** `/code move save/load out of the chapter files into a SavePlugin`. Then do the same for each other
candidate in its own task. Add to the request: "the chapter-file contract in chapter-gates.md must get shorter".

## 4. Stop copying the `voxel` module

The `voxel` module is 220–292 lines in chapters 19–23, and `structure_editor.rs` has its own copy of it. Most of that
is code readers never change: the bit packing of `VoxelType`, the `ALL` arrays and the `TryFrom<u16>` match tables,
which must be kept in sync with the enum by hand. Options:

- Move the packing (`VoxelType`, `VoxelTypeItem`, the masks) to a shared `voxel_type.rs`. Only the `BlockType`/
  `TerrainType` enums and `light_level` stay in the chapter file.
- Use a small `macro_rules!` (or `strum`) to generate `ALL` and `TryFrom` from the enum, so adding a block takes one line.
- Let `structure_editor.rs` include the active chapter's `voxel` module (for example a `voxel.rs` file per chapter
  that both bins load with `#[path]`) instead of a hand-kept copy.

**With Claude:** first ask in plain chat for a comparison: "Propose 2–3 ways to stop copying the voxel module between
chapter files and the structure editor. Show what chapter23.rs would look like." Then `/code` the option you choose.

## 5. Fewer and simpler cfg gates

There are about 450 gates, and the same function often has 2–4 full copies (`set_voxel` ×3, `place_structure` ×3,
`setup_chunk_material` ×4, `generate_chunk_height` ×3, `toggle_cursor` ×4, `break_place_block` ×3, and
`start_/poll_chunk_generation_tasks` ×2 at more than 100 lines each). Directions:

- **Pull out the part that varies.** When two copies differ in a few lines, keep one function and move the varying
  part into a small gated helper or type alias (`TChunkData` and `ChunkMaterialAsset` already work this way).
- **Gate whole modules** rather than items. If a file is only used `since19`, put the gate on the `mod` line, not on
  every item in it.
- **Merge identical ranges.** Look for `until17` + `since18` pairs that are the same, and for gates that are always
  true or never true.
- **A gate-audit script** (`scripts/gate-audit.sh`) that lists gates per file, functions with several versions, and
  copies that are almost identical. Then you can measure progress.
- The `since22! { ... }` macro in `structure_editor.rs` is a nice way to gate a block. Consider making a general version.

**With Claude:** begin with "write `scripts/gate-audit.sh`: for each file, the number of gates and functions defined
more than once, sorted by duplicated lines". Then do one function per `/code` task: "`/code` merge the versions of
`poll_chunk_generation_tasks` and use gated helpers for the differences". Check with `scripts/chapter-diff.sh` for
the chapters around each gate.

## 6. Less coupling between modules

- 13 shared modules use `use crate::*`, so any module can use any item, and the dependencies don't show. Replace
  these with explicit imports. That way you see what the chapter root must provide.
- `player_input.rs` changes `VoxelWorld` directly and knows about `MeshStructures`, `Hotbar`,
  `CreativeInventoryState` and `GameViewport`. Use messages or events instead (`BreakBlock`, `PlaceBlock` …) that the
  world module handles. Input then stays input.
- Ordering depends on chained system names in `voxel_world.rs`. Public `SystemSet`s (e.g.
  `ChunkSystems::{Load, Generate, Mesh}`) let other plugins (light, structures, debug gizmos) order themselves
  without knowing the system names.
- Chunk loading reads the `Player`'s `Transform` directly. A `ChunkLoadCentre` resource (or component), which
  follows the player and is set by someone else, separates the world from the player. It also lets the world load
  before the player exists (item 11), and the structure editor or a menu backdrop can set the centre without a player.
- Modules depend on items from the chapter root (`CHUNK_WIDTH`, `voxel`, `is_focused`, `TerrainConfig`, …). Make
  that contract as small as possible, and write it down in one place.

**With Claude:** `/code replace use crate::* in <module> with explicit imports`, a few modules per task. For the
events and system sets, ask for a plan first: "`/code` introduce block edit messages so player_input no longer mutates
VoxelWorld. Plan only, I want to review the message design".

## 7. Use Bevy features to remove hand-written code

These are cleanups, not new features. Each one removes code that exists today (see `notes/cool-bevy-features.md`).

- **Required components** on `Chunk`, `ChunkMeshes` and the player, so spawn calls get shorter.
- **Component hooks** (`on_add`/`on_remove` on `Chunk`) to keep `VoxelWorld` in sync, instead of calling
  `set_entity`/`clear_entity` by hand.
- **Relationships** for a chunk and its `voxels`/`terrain` mesh entities, instead of storing entity ids in
  `ChunkMeshes`.
- **Computed states / sub-states** for "playing / in editor / inventory open", instead of the `is_focused` and
  `game_view_captured` functions in each chapter file.
- **`despawn_all`** in `despawn_retired_chunks`. **`chain_weak`** for the chunk pipeline, together with the system
  sets of item 6.
- **App settings** (`SettingsGroup`) to replace the JSON code in `settings.rs`. Check the clash with the
  existing `SettingsPlugin` name.

**With Claude:** first check that it is worth it: "For feature X, show which lines it would remove and in which
chapter it would first appear. Check the API against the Bevy 0.20 sources." Then `/code` it, and mention the chapter
where readers should first see it. Ask the documenter to update the "Already covered" list.

## 8. Remove the duplicated input and interaction code

`player_input.rs` (456 lines) has 4 versions of `toggle_cursor`, and 3 each of `break_place_block` and
`draw_selected_voxel`. Most of the code is the same raycast-and-target logic. Pull out one "find target" function
(next to `MeshPicker::find_target`) and let the versions differ only in what they do with the target.

**With Claude:** `/code merge the duplicated toggle_cursor / break_place_block / draw_selected_voxel versions in
player_input.rs`. This goes well with item 6 (block edit messages), so you can do both in one task.

## 9. Warnings, `allow`s and tests

- 25 `#[allow(unused)]`/`#[allow(dead_code)]` hide real dead code, including `#![allow(unused)]` on all of
  `structure_editor.rs`. Chapter 18 has about 40 dead-code warnings, and chapters 16–20 have unused imports in
  `structure.rs`.
- There are few tests (`chunk.rs`, `physics.rs`, `noise/gpu_test.rs`). Good candidates: `VoxelType` packing
  round-trips, coordinate conversions at negative coordinates, `LightMap`, chunk save/load round-trips.
- Make `check-chapters.sh --all --test` treat new warnings as failures, or at least report the warning count for
  each chapter (it already counts them).

**With Claude:** "`/code` remove the blanket allow(unused) in structure_editor.rs and fix what it hid" and "`/code`
add unit tests for VoxelType packing and coordinate conversion". Small warning fixes outside a task: just ask, then
`scripts/check-chapters.sh --all`.

## 10. Keep the notes true

`notes/design/architecture.md`, `chapter-gates.md` and the doc comments describe the current structure. Every item
above changes it. `chapter20.rs` and `chapter21.rs` are identical, which is allowed, but it could confuse readers.

**With Claude:** each `/code` task already ends with the documenter. After a series of tasks, ask for the doc-checker
in plain chat: "check architecture.md and chapter-gates.md against the code".

## 11. `GameState`, and spawn the player only after the first chunks have loaded

This one is a feature, not a cleanup, but it goes into the earliest chapter where it makes sense, like the cleanups.
Add a top-level state:

```rust
enum GameState { MainMenu /* not used yet */, WorldGeneration, Playing, Paused }
```

The problem today: `spawn_player` runs in `Startup`, before any chunk exists, and chunk loading uses the player's
`Transform` as its centre (`spawn_chunks_around_player`). From ch13 on, generation is async and phased, so the player
can fall through a world that is still empty and you see chunks pop in. What would change:

- **`WorldGeneration`**: chunks load around a spawn point (from `WorldSave` or the terrain height), not around the
  `Player` entity. When the chunks within a small radius have finished generating and meshing, the game moves to
  `Playing`.
- **Spawn the player** in `OnEnter(GameState::Playing)` (once, not again after a pause), at the spawn point.
- **`Playing` / `Paused`**: physics (`FixedUpdate`), input and the day/night cycle only run in `Playing`. This also
  overlaps with item 7: `is_focused` and `game_view_captured` could become computed states or sub-states of
  `GameState`, which takes two more functions out of every chapter file.
- **`MainMenu`**: only the variant for now. It is the default later, but not yet.

Which chapter? States are taught in ch02, and the world starts loading around the player in ch10. Phased async
generation, where waiting really matters, arrives in ch13. A likely split: `GameState` with `Playing`/`Paused` in
ch02 (pausing replaces part of the cursor logic), then `WorldGeneration` and waiting for chunks in ch10 or ch13. The
structure editor (`VoxelWorldPlugin::empty_world()`) should go straight to `Playing`.

Item 2 (splitting off `chunk_loading.rs`) and the "load centre" decoupling of item 6 make this a lot easier, so do
those first.

**With Claude:** ask for a plan first, because both the design and the chapter choice are open: "`/code` add a
`GameState` enum (MainMenu unused, WorldGeneration, Playing, Paused) retroactively from the earliest chapter it makes
sense; spawn the player only once the initial chunks have loaded. Plan only: propose which variants appear in which
chapter, and which docs/chapterNN.md texts change." Approve or correct the chapter split, then let the pipeline run.
Afterwards, check in the running game of ch10/ch13 and ch23 that the player no longer falls, and that a saved
position still loads.

## 12. Make the existing plugins standalone

The rule in `notes/design/plugins.md`: a plugin module makes only its plugin type `pub`; shared code is a plain
module; never `pub(crate)`. Today `DebugGizmosPlugin`, `TelemetryPlugin`, `ScreenshotPlugin` and `EditorPlugin`
already follow it. The others mix a plugin with a shared API. Number of `pub` items:
`voxel_world.rs` 38, `mesh_structure.rs` 30, `inventory.rs` 9, `light.rs` 9, `physics.rs` 6, `gamemode.rs` 5,
`sky.rs` 5. `voxel_world.rs` is handled by item 2. For the rest, decide what other modules actually use:

- If nothing outside uses an item, make it private.
- If other modules use it, move it into a shared module (for example `mesh_structure` → a `mesh_structure` data
  module plus a `MeshStructurePlugin` with private systems), or replace the direct call with a message (item 6).
- For each exception that remains, add a doc comment saying why it is public.

Start with the small ones (`gamemode`, `sky`, `physics`) to see how the pattern works out, then do `inventory`,
`light` and `mesh_structure`. Doing items 3 and 6 first leaves less to untangle here.

**With Claude:** in plain chat first: "for each plugin module, list which `pub` items other modules use, and by
whom" (a cheap `grep`, no task needed). Then one `/code` task per module: "`/code` make `GameModePlugin` standalone
per notes/design/plugins.md, retroactively". The reviewer now checks encapsulation by default.

## Tips for working with Claude on these

- **One item per `/code` task**, scoped to one module or function. Small tasks get better reviews and smaller chapter
  diffs.
- **Always say "no behaviour change"** for refactors, and ask the reviewer to compare `scripts/chapter-diff.sh N` before
  and after for the affected chapters.
- **Ask for a plan when the design is still open** (items 4, 6, 7). Approving the planner's plan is the point where
  you steer.
- **Use plain chat for questions and comparisons**, and `/code` only once you know what you want.
- Run `scripts/check-chapters.sh --all` after each task that touches gates or shared signatures.
- The retroactive rule and the plugin rule are in `CLAUDE.md`, the design notes and the planner/reviewer agents, so
  you don't need to repeat them. Do mention the earliest chapter when you already know it.
