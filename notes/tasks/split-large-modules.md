# Split large modules into smaller plugin modules

Chapter: 23
Status: open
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

- `structure_editor.rs` (817): it is a bin crate root that holds editor logic. Should its logic move into `editor/`
  so the bin only does wiring, like the chapter files?
- The ch13+ mesh systems never run: `NeedsRemesh` is inserted only by the `until12` versions of
  `set_voxel`/`spawn_chunk`, and from ch13 on the generation pipeline does the meshing. So the `PostUpdate`
  `remesh_chunks`/`poll_mesh_tasks` pair (and `NeedsRemesh`) could be gated `all(since08, until12)`. See Open
  question 1.
- The rest of TODO item 12 (the `pub` surfaces of `light.rs`, `physics.rs`, `gamemode.rs`, `sky.rs`).

### Open questions

1. From ch13 on, the `PostUpdate` mesh systems do nothing (see Follow-ups). Should they be gated
   `all(since08, until12)` in this task as part of "fix the duplication of the mesh systems"? The ch13 diff would then
   show meshing moving into generation. The plan currently keeps them and leaves this as a follow-up.
2. Is a follow-up task to move `structure_editor.rs` logic into `editor/` wanted?

## Steps

- [x] Plan (planner)
- [ ] Plan approved (user)
- [ ] Baseline: save `scripts/chapter-diff.sh N --stat` for N = 05 08 10 13 19 20 22 23 and the per-chapter warning
      counts from `scripts/check-chapters.sh --all` into the scratchpad
- [ ] voxel_world move: `material.rs` (setup_chunk_material x4); check ch05, 06, 15, 20
- [ ] voxel_world move: `meshing.rs` (MeshTask private, remesh/poll `pub(super)`); check ch08, 12
- [ ] voxel_world move: `load_radius.rs` and the `pub use`; check ch10, 12 (debug_gizmos)
- [ ] voxel_world move: `chunk_loading.rs` (loading + empty-world systems); check ch10, 19, 22, structure_editor
- [ ] voxel_world move: `worldgen.rs` (pure generation fns); check ch13, 16, 17, 19, 21
- [ ] voxel_world move: `generation.rs` (observer, start/poll); check ch13, 18, 19, 23
- [ ] `VoxelWorldPlugin::build`: module-qualified registrations, same gates as today; remove unused imports;
      `scripts/check-chapters.sh --all` and compare with the baseline (moves only)
- [ ] Fix (a): drop `poll_mesh_tasks`/`remesh_chunks` from the ch10–12 `Update` chain; check ch10–12
- [ ] Fix (b): registration block `since19` → `since13`, empty-world branch `since19`; check ch13–19, 23; run ch13 and
      ch18 (if they break for another reason, revert to `since19` and add a follow-up)
- [ ] inventory: root (shared types/resources/helpers) + `inventory/creative.rs` + `inventory/hotbar.rs` with
      `pub use`; `HotbarPlugin` also inits `HeldInventoryItem`; check ch20, 21, 22, 23, structure_editor
- [ ] mesh_structure: root (data/API, `NeedsMeshSync`, `PlacedMesh`) + `scenes.rs` + `picker.rs` + `tests.rs`, with
      `pub use`; check ch22, 23 with `--test`, structure_editor
- [ ] `notes/design/plugins.md`: add the user's plugin rules (prefer top-level/submodule; sub-plugin registered by
      its parent with only a `pub(super)` plugin type; communicate via resources/events/markers, not function calls;
      one schedule per feature in one `build()`), update Status
- [ ] `scripts/check-chapters.sh --all --test`; compare chapter-diff stats and warnings with the baseline
- [ ] Run ch12, ch13, ch18, ch23 and structure_editor (see Verify)
- [ ] Review (reviewer)
- [ ] Review findings resolved (implementer)
- [ ] Chapter log, glossary, design notes (architecture, mesh-structures, chapter-gates) (implementer)

## Review

<Written by the reviewer: findings with file:line, severity, and whether they were fixed.>

## Log

- 2026-12-08 planner: planned voxel_world.rs split into 6 submodules (4 pub(super) sub-plugins, 2 modules) under VoxelWorldPlugin; 4 open questions (scope, ch13–18 no generation wired, ch10–12 duplicate mesh systems, plugin visibility).
- 2026-12-08 planner: revised per user feedback: no sub-plugins (VoxelWorldPlugin registers private submodules; inventory/mesh_structure keep top-level plugins via pub use); inventory + mesh_structure splits added; ch10–12 duplicate mesh systems removed; ch13–18 empty world confirmed (87e107e moved gate since13→since19), trivial gate fix included; plugin rules go into plugins.md.
