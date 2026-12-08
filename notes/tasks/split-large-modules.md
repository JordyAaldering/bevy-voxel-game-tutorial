# Split large modules into smaller plugin modules

Chapter: 23
Status: done
Request: Split `voxel_world.rs`, and other large modules, into smaller modules with their own plugins (TODO.md item 2)

## Plan

Revision 2 (2026-12-08). It covers the user's feedback on revision 1: all three large modules are in scope, the ch13–18
empty world is fixed (it turned out to be a trivial gate fix), the duplicate mesh systems are removed, and there are
no nested sub-plugins.

### Scope

- `voxel_world.rs` (1527 lines): split into private submodules. `VoxelWorldPlugin` stays the only plugin and
  registers every system itself.
- `inventory.rs` (726): split into a shared root plus one file for each of its two existing top-level plugins.
- `mesh_structure.rs` (595): split into a shared root, a scenes file (`MeshStructurePlugin`), a picker module and
  tests.
- Bug fixes in `voxel_world` (behaviour changes, each in its own step so the review can tell them apart from moves):
  - (a) The duplicate mesh systems in ch10–12.
  - (b) The empty world in ch13–18.
- Left alone: `structure_editor.rs` (817, a bin crate root wrapped in `since22!`, see Follow-ups), `chunk.rs` (520),
  `biome.rs` (489), `noise/opensimplex2s.rs` (an algorithm), `meshdata.rs`, `player_input.rs` and `light.rs`
  (below 470 lines and each about one subject).

### Plugin rule applied (from the user's feedback)

There are no nested plugins in this task. Each subsystem is checked against the rule:
- A **plain submodule** whose `pub(super)` systems or functions the one parent plugin registers. The parent's
  `build()` keeps the whole schedule in one place, so the flow can be read top to bottom.
- Or a **top-level plugin** that the chapter files add.

A sub-plugin was not "totally right" anywhere:
- The voxel_world subsystems are ordered against each other in a single `.chain()` (spawn → retire → despawn →
  poll → start). As separate plugins they would need a shared `SystemSet`, and the flow would be spread over several
  `build()` functions.
- inventory and mesh_structure already have top-level plugins (in the chapter files). The split only moves them into
  their own files and re-exports the plugin type with `pub use`, so chapter files stay unchanged.

Plugins communicate through resources, events/messages, or marker components defined in the shared root. They never
call each other's functions. Shared pure helpers in the root module (for example `inventory_icon`) belong to no
plugin, so calling them is allowed.

Rejected alternatives:
- Sub-plugins under `VoxelWorldPlugin` (revision 1): they spread one ordered chain over several `build()` functions
  and need a `SystemSet`, and the user prefers no nesting.
- A top-level `ChunkMeshingPlugin` (or loading/generation plugins) added by the chapter files: this adds `mod`, `use`
  and `add_plugins` lines to 16+ chapter files, and the loading → generation ordering would need a cross-plugin set.
- A `worldgen/` directory with one file per pass: about 190 lines in total, so that splits too far.
- Moving the inventory pointer forwarding into its own file: `creative.rs` stays around 380 lines and is about one
  subject.

### 1. `voxel_world` (earliest chapter: 05)

`src/voxel_world.rs` (root, ch05) is a module plus `VoxelWorldPlugin`. It keeps:
- `VoxelWorldPlugin`, `empty_world`, `TChunkData` and `VoxelWorld` with all its `impl` blocks;
- `ExplicitAirBlocks`, `ChunkMaterial`, `ChunkMaterialAsset`, `VoxelAtlas`, `ATLAS_COLUMNS`/`ROWS` (used by
  chapter09–11's `voxel` module) and `SUBSURFACE_DEPTH`;
- `chunk_debug_ui` (only05) and the `Index`/`IndexMut` impls.

New lines in the root:
- `mod material;` (ch05), `#[cfg(since08)] mod meshing;`, `#[cfg(since10)] mod load_radius;`,
  `#[cfg(since10)] mod chunk_loading;`, `#[cfg(since13)] mod worldgen;`, `#[cfg(since13)] mod generation;`.
  All of them are private.
- `#[cfg(since10)] pub use load_radius::{chunk_load_radius, position_is_in_despawn_radius, position_is_in_spawn_radius};`
  `debug_gizmos.rs` uses these. Nothing else is re-exported.

Public surface of each new file (children can see the root's private items, so the root needs no visibility
changes):
- `voxel_world/material.rs` (ch05), a module: `pub(super) fn setup_chunk_material`, in its 4 gated versions.
- `voxel_world/meshing.rs` (ch08), a module: `pub(super) fn remesh_chunks`, `pub(super) fn poll_mesh_tasks`, and
  `MeshTask`. `MeshTask` becomes **private**: today it is `pub`, but nothing outside these two systems uses it.
- `voxel_world/load_radius.rs` (ch10), a module of pure functions: `CHUNK_LOAD_RADIUS` and `CHUNK_DESPAWN_PADDING`
  (private unless grep finds an outside user), `pub fn chunk_load_radius`, `pub fn position_is_in_spawn_radius`,
  `pub fn position_is_in_despawn_radius`, and `pub(super) fn chunk_is_in_spawn_radius` /
  `chunk_is_in_despawn_radius`.
- `voxel_world/chunk_loading.rs` (ch10), a module:
  - since10: `pub(super) fn spawn_chunks_around_player`, `retire_distant_chunks`, `despawn_retired_chunks`;
  - since19: private `EMPTY_WORLD_CHUNK_RADIUS`, `pub(super) fn spawn_empty_world_chunks`,
    `spawn_empty_chunks_around_player`.
- `voxel_world/worldgen.rs` (ch13), a module of pure functions on `ChunkData`, all `pub(super)`:
  `generate_chunk_height` (3 versions), `generate_caves`, `generate_ores` (2), `generate_structures` (only16 and
  since17) and `GeneratedStructures` (2).
- `voxel_world/generation.rs` (ch13), a module: `pub(super) fn on_chunk_data_changed`,
  `start_chunk_generation_tasks` (2 versions) and `poll_chunk_generation_tasks` (2 versions).

`VoxelWorldPlugin::build` registers the systems with module-qualified paths (`meshing::remesh_chunks`, …):
- Resources, `PreStartup material::setup_chunk_material`, and `chunk_debug_ui` (only05), as today.
- `#[cfg(since08)] PostUpdate (meshing::poll_mesh_tasks, meshing::remesh_chunks).chain()`, as today.
- `#[cfg(all(since10, until12))] Update (spawn, retire, despawn).chain()`. Fix (a) removes the mesh pair from this
  chain.
- `#[cfg(since13)]` block (fix (b); today this is `since19`):
  - the observer;
  - `#[cfg(since19)] if !self.generate_world { Startup spawn_empty_world_chunks; Update (spawn_empty_chunks_around_player, poll, start).chain(); return; }`;
  - then `Update (spawn, retire, despawn, poll, start).chain()`.
  - With this early-return shape, ch19 adds only the empty-world branch. If the implementer finds it unclear, the
    `if`/`else` with an `until18` copy is also fine.
- There is no `SystemSet`: all ordering stays in plain `.chain()` calls inside one function.

Each new file starts with a `//!` doc: what it owns, which chapter introduced it, and that `VoxelWorldPlugin`
registers it. Doc comments move unchanged together with their items.

**Fix (a): duplicate mesh systems (ch10–12).** `poll_mesh_tasks` and `remesh_chunks` run in both `Update` (at the end
of the loading chain) and `PostUpdate`. Drop them from `Update`. `PostUpdate` runs later in the same frame, so meshes
still show up in the same frame. The ch10 diff becomes smaller.

**Fix (b): empty world in ch13–18. It is confirmed and trivial.** Commit `87e107e` ("structure editor") changed the
block that registers `on_chunk_data_changed` and the spawn/retire/despawn/poll/start chain from `#[cfg(since13)]` to
`#[cfg(since19)]`, to add the empty-world branch. Since then ch13–18 register no chunk loading and no generation:
`all(since10, until12)` stops at 12 and no chapter file adds them. Every function involved already exists `since13`.
The fix is the gate change described above. It also removes most of the ch13–18 "generation-phase machinery never
used" warnings from `chapter-gates.md`. If ch13 or ch18 then fails at runtime for a reason other than the gate, keep
the `since19` gate (only the move) and record it as a follow-up.

### 2. `inventory` (earliest chapter: 20)

`src/inventory.rs` (root) is a shared module:
- `InventoryItem` (both versions) and its `From` impl;
- the resources other code reads: `HeldInventoryItem`, `CreativeInventoryState` (chapter files, `player_input.rs`),
  `CreativeInventorySettings` (`structure_editor.rs`), and `Hotbar` with its `Default` impl and `selected()`
  (`player_input.rs`, `structure_editor.rs`). Private fields stay private; the child modules can still read them;
- private shared helpers `inventory_icon` and `voxel_item_name` (`inventory_icon` is used by both plugins);
- `mod creative; mod hotbar; pub use creative::CreativeInventoryPlugin; pub use hotbar::HotbarPlugin;`.

`inventory/creative.rs` is the top-level `CreativeInventoryPlugin` (the only `pub` item). It holds
`INVENTORY_POINTER`, the components `CreativeInventoryRoot`, `InventoryGrid`, `CreativeInventoryItem`,
`CreativeInventoryIcon` and `CursorItemPreview`, plus these functions:
- spawn and fill: `spawn_creative_inventory`, `inventory_item`, `populate_inventory_icons`;
- clicks: `on_inventory_item_clicked`, `clear_held_item`;
- the pointer: `spawn_`/`cancel_`/`forward_`/`sync_inventory_pointer`;
- the rest: `update_cursor_preview`, `toggle_creative_inventory`, `scroll_creative_inventory`.

`inventory/hotbar.rs` is the top-level `HotbarPlugin` (the only `pub` item). It holds `HotbarSlot`, `HotbarIcon`,
`spawn_hotbar`, `on_hotbar_slot_clicked`, `update_hotbar_icons`, `hotbar_keyboard_input`, `hotbar_scroll_input` and
`update_hotbar_ui`.

The two plugins communicate only through the `HeldInventoryItem` and `Hotbar` resources, as they do today. One
small change makes `HotbarPlugin` standalone: its slot-click observer needs `HeldInventoryItem`, which today only
`CreativeInventoryPlugin` initialises. Add `init_resource::<HeldInventoryItem>()` to `HotbarPlugin` as well.
`init_resource` does nothing if the resource already exists, so behaviour does not change.

Chapter files and `player_input.rs` stay unchanged, because they use the glob re-exports.

### 3. `mesh_structure` (earliest chapter: 22; the module is only declared from ch22)

`src/mesh_structure.rs` (root) is a shared module. It keeps:
- the data types and API: `OriginOffset`, `MeshRotation`, `MeshStructure`, `MeshId`, `MeshStructures`,
  `MeshInstance`, the salts, `random` and `quarter_turns_facing`;
- the `VoxelWorld` impls (`mesh_origin`, `mesh_instance`, `place_mesh`, `remove_mesh`);
- the two components that connect the parts:
  - `NeedsMeshSync`: inserted by `place_mesh`/`remove_mesh` and read by the scenes plugin, so it is the marker the
    plugin listens to;
  - `PlacedMesh`: written by the scenes plugin and read by the picker.

New lines in the root: `mod picker; mod scenes; #[cfg(all(test, since22))] mod tests;`,
`pub use picker::{MeshPicker, WorldHit}; pub use scenes::MeshStructurePlugin;`.

`mesh_structure/scenes.rs` is the top-level `MeshStructurePlugin` (the only `pub` item). It holds the private
`MeshStructureGroup`, `load_mesh_assets` and `sync_mesh_scenes`.

`mesh_structure/picker.rs` is a module (it has no systems): `pub enum WorldHit` and `pub struct MeshPicker` (a
`SystemParam`) with its `impl`. `player_input.rs` uses it.

`mesh_structure/tests.rs` holds today's `mod tests`, moved as it is (`use super::*` still works).

### Notes and docs that change

- **`docs/chapterNN.md`: no text changes.** No chapter text names these files, functions or the system chain. ch10
  mentions `NeedsRemesh`, which is still true. ch13–18 describe a generating world, which fix (b) makes true again.
  ch21 ("empty-world mode") is still correct.
- The chapter diffs change for ch05, 08, 10, 13, 19 (voxel_world), 20 (inventory) and 22 (mesh_structure): they now
  show new files instead of growth inside one file. ch10 loses 2 lines (fix a); ch13 shows the loading and
  generation chain (fix b).
- `notes/design/plugins.md`:
  - add the user's rules under `## Rule`:
    - prefer a top-level plugin or a plain submodule over a nested sub-plugin;
    - when a sub-plugin really is right, the parent plugin registers it and everything in it is private except the
      plugin type, which is `pub(super)`;
    - plugins communicate through resources, events/messages or marker components, never through direct function
      calls into each other;
    - keep the schedule of one feature in one `build()`;
  - update `## Status`.
- `notes/design/architecture.md`: the ch05/08/10/13/20/22 lines.
- `notes/design/mesh-structures.md`: file references.
- `notes/design/chapter-gates.md` Known issues: the warning list (ch13–18 counts drop, line references change).
- `notes/glossary.md`: MeshTask → `voxel_world/meshing.rs`; Spawn radius → `voxel_world/load_radius.rs` and
  `chunk_loading.rs`; Inventory/hotbar → `inventory/`.
- `notes/chapters/chapter23.md` (log entry).

### Risks and edge cases

- **cfg on `mod` lines:** each `mod` line's gate must match the gates of everything inside the file, otherwise a
  chapter gets an empty module and unused-import warnings. Keep the `#[allow(unused_imports)]` pattern from the top of
  `voxel_world.rs` in the child files that need it.
- **Glob imports in children:** `use crate::*;` together with `use super::*;` can bring in the same item twice. That
  is not an error for the same item, but `super::*` plus explicit `crate::` paths may read better. The implementer
  picks; it must compile in all chapters.
- **`generate_world` in ch13–18:** after fix (b) the field is still read only since19, so the existing "never read"
  warning stays for ch05–18. That is the same as today; don't add a gate on the field in this task.
- **Fix (b) runtime risk:** the ch13–18 generation code has not run since `87e107e`, so it may have stopped working
  in ways that compiling doesn't catch. Run ch13 and ch18 (see Verify). Fall back as described above.
- **Fix (a) ordering:** in ch10–12, a chunk despawned in `Update` no longer has its mesh task polled in the same
  chain. The entity is simply gone before `PostUpdate`, which is harmless.
- **`HotbarPlugin` without `CreativeInventoryPlugin`:** this was a panic before and works after the change. No chapter
  uses that combination.
- **Moves must not change behaviour:** compare the chapter-diff stats against a baseline. The only intended
  behaviour changes are (a), (b), the extra `init_resource`, and `MeshTask` becoming private.

### Performance

- Fix (a) removes one redundant pass of two systems per frame in ch10–12.
- Fix (b) makes ch13–18 do world generation again. This is expected work, not a regression.
- Everything else uses the same systems and schedule.

### Verify

- `scripts/check-chapters.sh --all --test`: all 23 chapters and `structure_editor` build, and the warnings match the
  baseline except for the drop in ch13–18.
- `scripts/chapter-diff.sh N --stat` for N = 05, 08, 10, 13, 19, 20, 22, 23, compared with the baseline: only moved
  lines and new files, plus fix (a) in ch10 and fix (b) in ch13.
- Running the game:
  - ch12: the infinite world streams in and chunks get meshes, as before.
  - ch13 and ch18: **terrain now appears** around the player and loads and unloads as you walk.
  - ch23: terrain, caves, ores, trees and mesh structures appear; the debug-gizmo spawn radius is drawn; lighting
    works; the hotbar keys and scroll work; `E` opens the creative inventory; you can pick an item and click a hotbar
    slot; you can place and remove a mesh structure and blocks.
  - `structure_editor`: the empty world appears and you can place blocks and air.

### Follow-ups (separate tasks)

- Done (round-2 fixes): chapters no longer have to share `savedata/world`: `scripts/run-chapter.sh` gives each
  chapter `savedata/chapterNN`, and a plain run starts fresh. A version field in the save is still open if saves
  passed by hand should be checked.
- Done (round-2 fixes): the despawn radius now uses the spawn radius's rounded-square shape, so corner chunks are no
  longer respawned every frame.
- The structure editor declares `WorldSave` but never saves or loads it (no `save_on_exit`), so the editor's camera
  position is not kept between runs; only `world.json` is written.
- `structure_editor.rs` (817): it is a bin crate root that holds editor logic. Should its logic move into `editor/`
  so the bin only does wiring, like the chapter files?
- The ch13+ mesh systems never run: `NeedsRemesh` is inserted only by the `until12` versions of
  `set_voxel`/`spawn_chunk`, and from ch13 on the generation pipeline does the meshing. So the `PostUpdate`
  `remesh_chunks`/`poll_mesh_tasks` pair (and `NeedsRemesh`) could be gated `all(since08, until12)`. See Open
  question 1.
- The rest of TODO item 12 (the `pub` surfaces of `light.rs`, `physics.rs`, `gamemode.rs`, `sky.rs`).

### User decisions (approval, 2026-12-08)

- Open question 1: yes. If `NeedsRemesh` is no longer used from ch13 on, gate it (and the `PostUpdate` mesh systems) `all(since08, until12)` in this task, as fix (c).
- Open question 2: no editor follow-up for now; skip `structure_editor.rs`.
- Everything else in the plan is approved as written.

### Open questions (resolved, see above)

1. From ch13 on, the `PostUpdate` mesh systems do nothing (see Follow-ups). Should they be gated
   `all(since08, until12)` in this task as part of "fix the duplication of the mesh systems"? The ch13 diff would then
   show meshing moving into generation. The plan currently keeps them and leaves this as a follow-up.
2. Is a follow-up task to move `structure_editor.rs` logic into `editor/` wanted?

## Steps

- [x] Plan (planner)
- [x] Plan approved (user)
- [x] Baseline: save `scripts/chapter-diff.sh N --stat` for N = 05 08 10 13 19 20 22 23 and the per-chapter warning
      counts from `scripts/check-chapters.sh --all` into the scratchpad
- [x] voxel_world move: `material.rs` (setup_chunk_material x4); check ch05, 06, 15, 20
- [x] voxel_world move: `meshing.rs` (MeshTask private, remesh/poll `pub(super)`); check ch08, 12
- [x] voxel_world move: `load_radius.rs` and the `pub use`; check ch10, 12 (debug_gizmos)
- [x] voxel_world move: `chunk_loading.rs` (loading + empty-world systems); check ch10, 19, 22, structure_editor
- [x] voxel_world move: `worldgen.rs` (pure generation fns); check ch13, 16, 17, 19, 21
- [x] voxel_world move: `generation.rs` (observer, start/poll); check ch13, 18, 19, 23
- [x] `VoxelWorldPlugin::build`: module-qualified registrations, same gates as today; remove unused imports;
      `scripts/check-chapters.sh --all` and compare with the baseline (moves only)
- [x] Fix (a): drop `poll_mesh_tasks`/`remesh_chunks` from the ch10–12 `Update` chain; check ch10–12
- [x] Fix (b): registration block `since19` → `since13`, empty-world branch `since19`; check ch13–19, 23; run ch13 and
      ch18 (if they break for another reason, revert to `since19` and add a follow-up)
- [x] Fix (c): gate the `PostUpdate` `remesh_chunks`/`poll_mesh_tasks` pair, `NeedsRemesh` and anything only they use
      `all(since08, until12)` (the `meshing` mod line too, if nothing else in it is used since13); check ch08–13, 23
- [x] inventory: root (shared types/resources/helpers) + `inventory/creative.rs` + `inventory/hotbar.rs` with
      `pub use`; `HotbarPlugin` also inits `HeldInventoryItem`; check ch20, 21, 22, 23, structure_editor
- [x] mesh_structure: root (data/API, `NeedsMeshSync`, `PlacedMesh`) + `scenes.rs` + `picker.rs` + `tests.rs`, with
      `pub use`; check ch22, 23 with `--test`, structure_editor
- [x] `notes/design/plugins.md`: add the user's plugin rules (prefer top-level/submodule; sub-plugin registered by
      its parent with only a `pub(super)` plugin type; communicate via resources/events/markers, not function calls;
      one schedule per feature in one `build()`), update Status
- [x] `scripts/check-chapters.sh --all --test`; compare chapter-diff stats and warnings with the baseline
- [x] Run ch12, ch13, ch18, ch23 and structure_editor (see Verify)
- [ ] Review (reviewer)
- [x] Review findings resolved (implementer)
- [x] Round 2, finding 1: despawn radius uses the spawn shape (rounded square), `CHUNK_DESPAWN_PADDING` larger
- [x] Round 2, findings 2–5: docs on `VoxelWorldPlugin`/`empty_world`/`VoxelWorld`, `chunk_loading` module doc,
      "keep this block last" comment, `#[cfg(test)] mod tests` in `mesh_structure`
- [x] Light test: `sky_light_starts_at_full_strength…` uses `CHUNK_HEIGHT - 1` instead of y = 40
- [x] Save directory: shared `save_dir.rs` (clap, `since14`: declared from ch14), wired into ch14–23 and
      `structure_editor`; no argument → fresh world in the default directory, path → load from/save to it
- [x] `scripts/run-chapter.sh N [--editor] [--seconds S] [--fresh]`: one save directory per chapter
- [x] `scripts/check-chapters.sh --all --test`; runtime check of ch14, ch18, ch23, structure_editor and the
      no-argument run (savedata/ moved aside and restored)
- [x] Notes: chapter14/chapter23 logs, glossary, design (architecture, chapter-gates) (CLAUDE.md script table left to the user)
- [x] Chapter log, glossary, design notes (architecture, mesh-structures, chapter-gates) (implementer)

## Review

Reviewer, 2026-12-08. Checked: line-multiset comparison of old vs new `voxel_world`, `inventory` and
`mesh_structure` (every moved body is identical apart from `pub(super)`, module paths, gates and rustfmt
reflow); `scripts/check-chapters.sh --all` (all 23 build; ch13–18 now 1 warning each); `check-chapters.sh 22 23
--test` (chapter bins pass; the `structure_editor` light test fails as the Log says, and that failure was already
there before this change); `chapter-diff.sh --stat` for 05/08/10/12/13/19/20/22/23. The split matches the plan.
Visibility follows `plugins.md`. I found no bug in the moved code itself.

1. **bug** (existing code that fix (b) makes reachable). `src/voxel_world.rs:317-318`: in the `all(since13, until18)` `set_voxel`, the
   `voxel_pos.z == CHUNK_WIDTH - 1` branch notifies `CompassQuadrant::West` instead of `North`. Before this task, ch13–18
   registered no observer, so the notify did nothing. Now it re-meshes the chunks. Scenario: in ch13–18, break a voxel on the
   north edge of a chunk. The north neighbour is not re-meshed and keeps a hidden border face (a hole or a stale face).
   The west neighbour is re-meshed for nothing. Fix: `North`. It is a one-word change in a gate that this task already
   touches.
2. **bug** (newly reachable, runtime not verified). Fix (b) turns on `despawn_retired_chunks` → `data.save()` (since14) and
   `ChunkData::load` in ch14–18. They share `savedata/world` with ch19–23, and ch18 already panics on a `world.json`
   written by a later chapter (Log). Scenario: run ch23, then ch14. ch14 deserialises chunk files written with ch23's
   `ChunkGenerationPhase`/voxel layout. In the best case it logs an error and regenerates. In the worst case it reads
   a wrong phase or wrong voxels without any error. Before this task ch14–18 never loaded chunks. Fix: none in this task. Record a follow-up
   (per-chapter save dir, or a version field in the save), and run ch13 and ch18 with an empty `savedata/` before calling fix (b)
   verified. The plan's fallback condition ("if ch18 fails at runtime for another reason") has not been checked yet.
3. **diff/docs** `src/voxel_world.rs:112`: the comment "From chapter 13 on, the generation pipeline builds the
   meshes…" is not gated. In ch08–12 it shows a future chapter's detail above the `PostUpdate` registration
   (`target/chapter-src/08/voxel_world.rs:65`). In ch13+ it is a dangling comment above nothing
   (`target/chapter-src/13/voxel_world.rs:70`), and it shows up as a context line in the ch13 diff. Fix: drop it.
   `meshing.rs`'s `//!` already says this.
4. **diff/docs** `src/voxel_world.rs:131`: "The structure editor keeps a small, empty world…" sits above a
   `#[cfg(since19)]` item, so ch13–18 show it with nothing under it (`target/chapter-src/13/voxel_world.rs:75`). The ch13
   diff also shows a bare `{ … }` block. Fix: put the comment inside the `if !self.generate_world` body, or use the
   `if`/`else` with an `until18` copy that the plan offered. Keeping the bare block is acceptable.
5. **diff** `rustfmt.toml` and the reflow of `biome.rs`, `editor/editor_state.rs`, `gamemode.rs`, `noise/gpu.rs`,
   `telemetry.rs`, `voxel_atlas.rs`, `tools/chapter-src/src/main.rs` and `VoxelWorld::get_voxel` (since13): these
   are not part of this task. According to the Log, the user changed `rustfmt.toml`. The reflow will show up in chapter diffs
   (for example the `get_voxel` line in ch13). Fix: none needed if the user wants it. It would be cleaner as its own
   change.
6. **docs** `src/voxel_world/load_radius.rs:11,31,36`: the `pub` functions `chunk_load_radius`,
   `position_is_in_despawn_radius` and `position_is_in_spawn_radius` have no doc comments. Things worth saying: the radius includes the generation
   padding since ch13, the despawn radius is larger than the spawn radius by `CHUNK_DESPAWN_PADDING` (hysteresis), and
   `SQUARENESS` blends a circle into a square. These comments were already missing before the move. Now these functions
   are the module's whole public surface, so they are worth adding.
7. **nit** `src/mesh_structure/scenes.rs:21`: `struct MeshStructureGroup(pub Entity)` is a private type with a `pub`
   field. Drop the `pub`.
8. **nit** `src/voxel_world/meshing.rs:17-18,32-42`: the module is `until12`, so the `#[cfg(since15)]` parameter and
   branches inside it are dead and every `until14` gate is always true. The expanded chapter source hides this, but the
   shared file reads as if meshing were still used in ch15. Fix: remove the `since15` arms and the `until14` gates.
9. **nit** `src/inventory/hotbar.rs:23`: `spawn_hotbar, // .after(spawn_player),` is a leftover comment that was moved
   as it was. Drop it, or replace it with the real reason it runs in `PostStartup` (it needs the `PlayerCamera`).

Not findings: `MeshTask` being `pub(super)` (private-in-public, explained in the Log); the extra
`init_resource::<HeldInventoryItem>()` (planned, does nothing when used with `CreativeInventoryPlugin`); fix (a) dropping
the `Update` mesh pair (`PostUpdate` still runs in the same frame); `generate_world` warning in ch05–18 (planned).
Performance: no new allocations or per-frame work beyond the generation in ch13–18 that fix (b) brings back.

### Review, round 2 (independent reviewer, 2026-12-08)

Checked: line-multiset comparison of HEAD vs the new `voxel_world`, `inventory` and `mesh_structure` (only
visibility, module paths, gates, docs and rustfmt reflow differ, plus the planned fixes a/b/c and the `West` → `North`
fix); all round-1 fixes are in place; `scripts/check-chapters.sh --all` (01–23 ok; warnings 0–4, ch13–18 1 each);
`check-chapters.sh 22 23 --test` (only the known `structure_editor` light test fails); `chapter-diff.sh 13` and
`23 --stat` (ch23 shows none of the split). The moves are clean. Encapsulation matches `plugins.md`.

1. **bug** (pre-existing; fix (b) makes it reachable in ch13–18, and the new doc comment says the opposite)
   `src/voxel_world/load_radius.rs:36-41,51` with `chunk_loading.rs` spawn/retire/despawn. The spawn shape is a
   superellipse (exponent 4) of radius `R`. The despawn shape is a circle of radius `R + W/2`. On the diagonal the
   superellipse reaches `2^(1/4)·R ≈ 1.19·R`, so some chunk centres pass the spawn test but fail the despawn test. I
   checked the integer offsets numerically with the player on a chunk centre. Load radius 7 (ch10–12) gives 8 such chunks, e.g. (±6, ±5).
   Radius 9 gives 20, radius 11 gives 36. Each of these chunks is spawned, retired and despawned **every frame**, in the same
   `.chain()`. From ch13 each respawn also triggers `ChunkDataChanged`. From ch14 each despawn calls `ChunkData::save`,
   which is a synchronous `write_atomic` on the main thread. So this is about 20–36 file writes per frame while the player
   stands still. Before this task ch19–23 had it; now ch13–18 have it too. The new doc on `position_is_in_despawn_radius`
   ("This hysteresis stops a chunk on the border from being spawned and despawned again") is therefore false. This
   confirms the matching Follow-up, which only says "check whether". Fix: give despawn the same shape as spawn, e.g.
   `position_is_in_spawn_radius` evaluated with radius `R + CHUNK_DESPAWN_PADDING`, so the despawn shape contains the
   spawn shape. A circle of radius `2^(1/4)·R + padding` also works. If the fix stays a follow-up, at least correct the
   doc comment now and turn the Follow-up into a confirmed bug.
2. **docs** `src/voxel_world.rs:48,55,68`: `VoxelWorldPlugin`, `empty_world()` and `VoxelWorld` have no doc comments.
   These are now the root's main public surface. One edge case is worth stating: the `generate_world` flag is only read
   since ch19, so `VoxelWorldPlugin::empty_world()` in ch05–18 silently generates terrain.
3. **docs/nit** `src/voxel_world/chunk_loading.rs:4`: "registers these systems at the start of its `Update` chain".
   `spawn_empty_world_chunks` runs in `Startup`, and the empty-world `Update` chain has no retire/despawn. Fix:
   mention the `Startup` system.
4. **nit** `src/voxel_world.rs:142`: the early `return` in the `since19` empty-world branch means that anything added
   to `build()` after this block later is silently skipped for the structure editor. Add a one-line comment
   ("keep this block last"), or use the `if`/`else` shape.
5. **nit** `src/mesh_structure.rs:21-22`: `#[cfg(all(test, since22))]`. The module is only declared from ch22, so
   `since22` is redundant. `#[cfg(test)]` is enough.
6. **diff** (round-1 #5, still open, the user's call): the `rustfmt.toml` change and the reflow of 8 unrelated files
   are part of this working tree. It would be cleaner to keep them as a separate change.

No gate problems found. No other perf issues: the split adds no per-frame work, and fix (a) removes a duplicate pass.

### Review, round 3 (independent reviewer, 2026-12-08)

Checked: my own line-multiset comparison of HEAD vs the split `voxel_world`, `inventory` and `mesh_structure` (only
registrations, gates, visibility, the planned fixes, `West` → `North` and the dead `meshing.rs` arms differ);
`scripts/check-chapters.sh --all --test`: 01–23 ok, warnings ch13–18 1 each, ch20–23 0, no test failures;
`chapter-diff.sh 10/14 --stat`; the round-2 changes (`save_dir.rs`, `load_radius.rs` shared shape, light test,
`run-chapter.sh`). The despawn fix is correct: the same superellipse scaled about the same centre always contains
the smaller one, and the `-R..=R` loop still covers the spawn shape. No test calls `save_dir()`, so the
`OnceLock` panic cannot hit `cargo test`. No bugs or gate problems found.

1. **docs** `docs/chapter14.md:38-40`, `docs/chapter17.md:28,76,101,128`: after the save-directory change, a plain
   `cargo run` deletes `savedata/world` at startup. ch14's text (the world and player are restored at startup) can
   no longer be seen without an argument. ch17 tells readers to edit `savedata/world/world.json` and to delete
   `chunk_*.bin`, but both are now wiped on every plain run. The plan's "no docs changes" was written before this
   decision. Scenario: a reader follows ch14, closes the game, runs `cargo run` again and gets a new world. Fix: the
   user writes the docs, so add a line to `notes/chapters/chapter14.md` (and chapter17.md) saying the docs must mention
   the save-directory argument / `run-chapter.sh`. Otherwise reconsider the no-argument default for chapters whose
   subject is persistence.
2. **diff** `src/save_dir.rs` (65 lines) plus `init_save_dir`/`DEFAULT_SAVE_DIR` in `chapter14.rs`: the ch14 diff now
   also teaches clap argument parsing and delete-on-start. That is a dev-tool concern, not saving itself. The user
   asked for it and ch14 is the earliest chapter it fits, so this is acceptable. The `//!` doc (14 lines) could be
   shorter, because it is part of the chapter diff.
3. **nit** `scripts/run-chapter.sh:38`: `trap restore EXIT INT TERM` runs `restore` twice after Ctrl-C (INT, then
   EXIT). The second `cp "$backup"` fails with "cannot stat" because the backup was already removed. Fix:
   `trap restore EXIT` only, or make `restore` return early when `$backup` is gone.
4. **nit** `scripts/run-chapter.sh:28-34`: `--fresh` does nothing for chapters below 14 and gives no message, and
   `--editor` is not rejected before chapter 22, where `structure_editor` does not build. Fix: print a message or
   exit with an error.
5. **nit** `notes/chapters/chapter14.md`: the despawn-shape fix has no gate and changes ch10–13 as well, but it is
   logged only in the ch14 log. Fix: also add one line to the ch23 retroactive-fixes list (or a ch10 log).
6. **diff** (round-1 #5 / round-2 #6, still open, the user's call): `rustfmt.toml` and the formatting-only reflow
   of unrelated files.

Performance: nothing new. `despawn_retired_chunks` still writes chunk files synchronously on the main thread
(already there before this task). With the despawn shape fixed, this happens only on real unloads, not every frame.

## Log

- 2026-12-08 planner: planned voxel_world.rs split into 6 submodules (4 pub(super) sub-plugins, 2 modules) under VoxelWorldPlugin; 4 open questions (scope, ch13–18 no generation wired, ch10–12 duplicate mesh systems, plugin visibility).
- 2026-12-08 planner: revised per user feedback: no sub-plugins (VoxelWorldPlugin registers private submodules; inventory/mesh_structure keep top-level plugins via pub use); inventory + mesh_structure splits added; ch10–12 duplicate mesh systems removed; ch13–18 empty world confirmed (87e107e moved gate since13→since19), trivial gate fix included; plugin rules go into plugins.md.
- 2026-12-08 implementer: split done. voxel_world → `material`, `meshing`, `load_radius`, `chunk_loading`, `worldgen`, `generation` (all private, registered by `VoxelWorldPlugin::build`); inventory → root + `creative.rs` + `hotbar.rs` (`HotbarPlugin` also inits `HeldInventoryItem`); mesh_structure → root + `scenes.rs` + `picker.rs` + `tests.rs`. Fixes (a), (b) (early-return shape, `#[cfg(since19)] if !self.generate_world { …; return; }`) and (c) (`NeedsRemesh`, `mod meshing` and the `PostUpdate` pair gated `all(since08, until12)`). plugins.md rules + status, architecture/mesh-structures/chapter-gates/glossary, chapter23 log updated.
  - Deviations: `MeshTask` is `pub(super)`, not private (a private type in the parameters of `pub(super)` systems is a private-in-public error when the parent registers them; still invisible outside `voxel_world`). `SUBSURFACE_DEPTH` moved into `worldgen.rs` (its only user) instead of staying in the root. `voxel_item_name` moved into `creative.rs` (only `inventory_item` uses it). The `position_is_in_*_radius` re-export is gated `since12` (debug gizmos use it from ch12; `since10` gave unused-import warnings in ch10–11). `MeshStructureGroup` became private (only `scenes.rs` uses it). Item-level gates equal to the new `mod` gate were dropped inside the child files.
  - Checks: `--all --test`: all 23 chapters build; warnings equal the baseline except ch13–18 now 1 each (was 24–40). Chapter-diff stats: only moved lines/new files plus (a) in ch10, (b)+(c) in ch13. `cargo test` ch23: chapter bin 24 passed; `structure_editor` bin fails `light::tests::sky_light_starts_at_full_strength_and_fades_below_the_sky` (assert `y < CHUNK_HEIGHT`: the test uses y=40, `structure_editor` has `CHUNK_HEIGHT` 32). Pre-existing and unrelated (light.rs and structure_editor.rs untouched); follow-up.
  - Runs (40 s each, no visual check): ch12, ch13, ch23 and structure_editor start and run without panic. ch18 panics at startup in `WorldConfig::load_or_create`: `savedata/world/world.json` is missing `tree_density` (save written by a later chapter); unrelated to this task, so ch18 generation is not verified at runtime.
  - Note: `rustfmt.toml` was changed in the working tree during this run (not by me; style_edition 2024, chain/fn_call width 120). My `cargo fmt` runs then also reformatted unrelated files (`biome.rs`, `editor/editor_state.rs`, `gamemode.rs`, `noise/gpu.rs`, `telemetry.rs`, `voxel_atlas.rs`, `tools/chapter-src/src/main.rs`); those diffs are formatting only.
  - Try in the game: ch13/ch18 (after removing or regenerating `savedata/world/world.json` for ch18) terrain now appears and streams; ch12 chunks still mesh; ch23 hotbar keys/scroll, `E` inventory, pick item → click hotbar slot, place/remove mesh structures; structure_editor empty world.
- 2026-12-08 implementer (review fixes): 1 `set_voxel` (ch13–18) border notify `West` → `North`. 2 savedata: moved
  `savedata/` aside, ran ch18 45 s with an empty save: no panic, generates and saves 29 retired chunks. Then copied
  ch23's 556 `chunk_*.bin` next to ch18's own `world.json` and ran again: 304 `Failed to decode chunk … Attempting to
  read 262156 bytes` errors, no panic, chunks regenerate (the best case of the finding; silent misreads not seen).
  Removed the test save and moved `savedata/` back (sha256 of all 560 files identical), `Cargo.toml` restored. The
  shared-save fix is not small, so it is a follow-up. 3 dropped the ungated ch13 comment above the `PostUpdate`
  registration. 4 moved the empty-world comment inside the `since19` `if`. 6 doc comments on the three `pub`
  `load_radius` functions. Nits: 7 `MeshStructureGroup(Entity)`; 8 removed the dead `since15`/`until14` arms in
  `meshing.rs` (the module is `until12`); 9 `spawn_hotbar` registration with a comment on why `PostStartup`. 5 left
  alone (user's call). `check-chapters.sh --all`: all 23 ok, warnings as before (ch13–18 1 each, ch20–23 0).
  - While documenting `position_is_in_spawn_radius` I noticed its corners may reach past the despawn circle; added
    as a follow-up, not changed.
  - Try in the game: ch13–18, break a block on a chunk's north edge (z = 15) and check the neighbour's border face.

### User decisions after review round 2 (2026-12-08)

User's words, verbatim:
- Let's pass a path to the save directory as an optional argument. If it is not given, we'll overwrite the previous save at savedata/world. I've added the clap crate with derive feature for the argument parsing.
- Fix the light test
- Fix the spawn/despawn bug
- Fix any other small bugs or missing documentation now.

Clarification (user, verbatim, relayed during the round-2 fixes): "If no path is given a fresh world should be
created. Perhaps testing scripts can be extended to save worlds in a unique location for each chapter, so that
testing becomes faster." So: no argument → fresh world in `savedata/world` (the old save is deleted and
overwritten); with a path → load from and save to that path. Runtime-test scripts use `savedata/chapterNN`.

Interpretation (orchestrator, superseded on the no-argument case by the clarification above): the save directory argument applies from the chapter that introduces saving; default is
`savedata/world` with today's behaviour there. Parsing goes in a shared module, not in every chapter file beyond
minimal wiring. Round-2 findings 1–5 are all to be fixed; finding 6 (rustfmt reflow) stays the user's call.

- 2026-12-08 implementer (round-2 fixes and user decisions): 1 `load_radius.rs`: spawn and despawn share
  `is_in_rounded_square`; despawn = same shape, radius + `CHUNK_DESPAWN_PADDING` (ch10+, no gate; the debug gizmo
  draws it from the predicate, so it follows). 2 docs on `VoxelWorldPlugin`, `empty_world()` (flag only read
  since ch19) and `VoxelWorld`. 3 `chunk_loading.rs` module doc names the `Startup` system. 4 "keep this block last"
  comment above the early return. 5 `#[cfg(test)] mod tests`. 6 left alone. Light test: `CHUNK_HEIGHT - 1` instead
  of 40. Save directory: new `src/save_dir.rs` (declared from ch14 in ch14–23 and `structure_editor`; clap
  positional `[SAVE_DIR]`, `OnceLock` global because `ChunkData::load/save` have no ECS access); chapter files
  rename `SAVE_DIR` → `DEFAULT_SAVE_DIR`, call `init_save_dir(DEFAULT_SAVE_DIR)` first in `main`, and
  `WorldSave::path` uses `save_dir()`; `chunk.rs` and `biome.rs` use `save_dir()`. New `scripts/run-chapter.sh`.
  - Judgment calls: positional argument, not `--save-dir`. No argument → `fs::remove_dir_all(DEFAULT_SAVE_DIR)`
    before anything reads it (whole directory, so an edited `world.json` is reset too; panics if deletion fails
    rather than mixing old and new). A given path is used as is (relative to the cwd), created on first save, never
    deleted. The structure editor gets the same rule with `savedata/structure_editor`. `savedata/settings` is not a
    world save and stays. Chapters 01–13 have no saving and take no argument. I first read "overwrite" as
    "continue the save" (orchestrator's reading); the user's clarification (fresh world) replaced that.
  - `run-chapter.sh`: `timeout --foreground --signal=INT` (without `--foreground` the game gets SIGINT twice and Bevy
    skips the graceful exit, so nothing is saved).
  - Checks: `check-chapters.sh --all --test`: 01–23 ok, warnings unchanged (ch13–18 1 each, ch20–23 0); the
    structure_editor light test passes now.
  - Runs (40–45 s each, `savedata/` checksummed first): `run-chapter.sh 23` twice (second run loads: `world.json`
    kept, 374 files, no errors), 14 (241 files) and 18 (411 files; no more `world.json` panic) without errors,
    `--editor` on 23 (only `world.json`, see follow-up). No-argument ch23 with `savedata/` moved aside and a marker
    file plus a junk `chunk_0_0.bin` in `savedata/world`: both gone, fresh world saved, no decode errors. Then
    `savedata/` restored and the test `savedata/chapterNN` folders removed: all 623 checksums identical,
    `Cargo.toml` unchanged.
  - Try in the game: `cargo run` twice → the second run is a new world again; `scripts/run-chapter.sh 23` twice →
    same world and player position; `cargo run -- --help` shows the argument; with debug gizmos (`chunk_spawn_radius`)
    the red despawn outline is now a rounded square around the blue one. Note: the next plain `cargo run` deletes
    the current `savedata/world`; copy it elsewhere and pass that path to keep it.
- 2026-12-08 orchestrator: fixed review round 3 nits (run-chapter.sh single restore + warnings for --editor < 22 and --fresh < 14; despawn-shape log entry moved to notes/chapters/chapter10.md); added run-chapter.sh to CLAUDE.md. Open for the user: docs/chapter14.md and chapter17.md describe the old save behaviour; rustfmt reflow of unrelated files.
