# Plugins and modules: what is public

## Rule

A **plugin is standalone**. The only public item of a plugin module is its plugin type, plus the constructor or
config fields used to register it. Everything else is private: systems, components, resources, events, helpers.
Other code talks to the plugin only by adding it to the `App`.

When code can't be separated that cleanly, because other modules need to call its functions or use its types, it is
**not a plugin**. It becomes a plain Rust module with `pub` (or `pub(super)` inside a module tree) functions and types,
and a plugin elsewhere wires it up.

- Never write `pub(crate)`. Use `pub`, because the crate is always implied (it's a binary, not a library).
- Use `pub(super)` to split one feature over submodules (`player/`, `editor/`) without making the parts visible to
  the rest of the crate.
- Exceptions (a plugin that has to expose a type) are allowed but rare. Each exception gets a doc comment that says
  why it is public and who uses it.

### Splitting a feature: no nested plugins

- Prefer a **top-level plugin** (added by the chapter files) or a **plain submodule** whose `pub(super)` systems the
  one parent plugin registers, over a sub-plugin nested inside another plugin.
- When a sub-plugin really is right, the parent plugin registers it; everything in it is private except the plugin
  type, which is `pub(super)`.
- Plugins communicate through resources, events/messages or marker components, never through direct function calls
  into each other. Pure helpers in a shared root module belong to no plugin, so any plugin may call them.
- Keep the schedule of one feature in one `build()`: systems that are ordered against each other (one `.chain()`)
  are registered by the same plugin, so the flow reads top to bottom. Don't make a public `SystemSet` for order inside
  one feature.
- Use a **public `SystemSet` only for order between plugins**. The plugin that owns the systems defines the set,
  configures the order between its sets, and is the only one that adds systems to it. Others only use `.before(set)` or
  `.after(set)`, never the name of a system of another plugin. Add a set when a plugin needs it, not in advance.
- Setup that needs an entity of another plugin (the UI needs the `PlayerCamera`) is an **observer** of `Add<Marker>`, not a
  startup system. It works whenever the entity is spawned, and exactly once per entity.
- To change data that another plugin owns, send it a **message**. Actions whose order matters are variants of one message
  enum, because messages of different types have no order between them. The owner checks whether the action is possible.
- When a plugin needs a value that others decide (where to load chunks), it defines a **resource** for it and only reads
  that. The other plugin writes it, before the set that reads it.
- Import explicitly (`use crate::{VoxelWorld, WorldCoord};`), never `use crate::*`, so the top of a file shows what it
  depends on. In a submodule, also name what comes from `super`. `use super::*` is fine in tests.

## Choosing between plugin and module

| The code… | Make it |
|---|---|
| has systems/observers and nobody outside calls into it | a plugin: only `XPlugin` is `pub` |
| is data and functions others call (`VoxelWorld`, `ChunkData`, coords, noise, worldgen) | a module with `pub` items, no plugin |
| has both | split it: the shared data/functions go in a module, and the systems go in a plugin that uses that module |

Plugins should talk to each other through the shared modules or through messages/events defined there, not through
each other's internals. If plugin A needs a type from plugin B, move that type into a shared module.

## Status (2026-12-27)

Already standalone: `DebugGizmosPlugin`, `TelemetryPlugin`, `ScreenshotPlugin`, `EditorPlugin` (`editor/` uses
`pub(super)`), `WorldGenPlugin` (ch16), `DebugShadersPlugin` (ch24).

Split into a shared root plus private parts (task `split-large-modules`, in git history):
- `voxel_world/`: `VoxelWorldPlugin` registers the `pub(super)` systems of `material`, `block_edit` (ch08),
  `meshing` (ch08–12), `chunk_loading` (ch10), `generation` (ch13); `load_radius` and `worldgen` are pure functions. The
  root keeps `VoxelWorld` and its API and re-exports `chunk_load_radius` and the `position_is_in_*_radius` functions for
  `debug_gizmos.rs`.
- `inventory/`: the root holds the item type and the shared resources; `creative.rs` (`CreativeInventoryPlugin`) and
  `hotbar.rs` (`HotbarPlugin`) are top-level plugins that only share those resources.
- `mesh_structure/`: the root holds the data, the `VoxelWorld` API and the `NeedsMeshSync`/`PlacedMesh` markers;
  `scenes.rs` is `MeshStructurePlugin`, `picker.rs` is a module (`MeshPicker`, `WorldHit`).

Taken out of the chapter files (task `chapter-glue-plugins`):
- `game_state.rs` (ch02): a module with `GameState`. The player input and the world change it, several plugins read it.
- `run_conditions.rs` (ch01): a module with `is_focused` and `game_view_captured`, used by several plugins.
- `save/`: the root holds `WorldSave` and `write_atomic`; `plugin.rs` is `SavePlugin`. `save_dir.rs` is a module.
- `world_gen.rs` is `WorldGenPlugin`: only loads resources whose types are in `structure.rs` and `biome.rs`.
- `light/`: the root and `material.rs` are modules; `plugin.rs` is `LightPlugin`, which only registers the material. The
  light calculation is a phase of the chunk pipeline, so its systems belong to `VoxelWorldPlugin`.
- `player/`: `PlayerPlugin` registers the `pub(super)` systems of `player_entity` and `player_input`; there are no
  `register(app)` functions. `target.rs` (ch08) is a module with the system parameter `TargetFinder`.

Decoupled with messages, sets and resources (task `less-coupling`), all public in `voxel_world.rs`:

| Item | Since | Written or used by | Handled by |
|---|---|---|---|
| `BlockEdit` (message) | ch08 | `break_place_block` in `player/` | `apply_block_edits` in `voxel_world/block_edit.rs` |
| `ChunkSystems::Edit` | ch08 | player input before it, selection outline after it | `VoxelWorldPlugin` |
| `ChunkSystems::Load` | ch10 | load centre before it, debug gizmos after it (ch12) | `VoxelWorldPlugin` |
| `ChunkSystems::Generate` | ch13 | nobody outside the plugin yet; also does the meshing | `VoxelWorldPlugin` |
| `ChunkLoadCentre` (resource) | ch10 | `move_load_centre` in `player/`, and `load_around_spawn_point` (ch13) | chunk loading |

The structure editor still edits `VoxelWorld` directly when it replaces the whole structure.

Standalone except for a few documented items (task `standalone-plugins`). Splitting these would give two tiny files, or
two files that need each other's fields. The doc comment of each item says who uses it:

| Plugin | Public item | Used by |
|---|---|---|
| `SettingsPlugin` (ch02) | `InputSettings` | player input; the resource inspector in the chapter files of ch02 and ch03 |
| `PlayerPlugin` (ch01) | `Player`, `PlayerCamera` (both ch07) | physics, editor, inventory, save, sun shadows |
| `GameModePlugin` (ch07) | `GameMode`, `is_gamemode_survival`, `is_gamemode_spectator` | `PhysicsPlugin` |
| `PhysicsPlugin` (ch07) | `PhysicsInput` | written by the player input |
| `GpuPlugin` (ch18) | `GpuBackend` with `area3`, `NoiseGenerationTask` with `result` | the ore and cave phases |
| `SkyPlugin` (ch23) | `TimeOfDay` with `fraction` | `SunShadowPlugin` (ch24) reads it; the inspector changes it |

`sky/sun.rs` (ch24) is a plain module with the sun functions; `sky.rs` exports them for the sun shadows and the chunk
material. `SunShadowPlugin` only exports itself.

In a module root next to a plugin (`voxel_world.rs`, `mesh_structure.rs`, `inventory.rs`, `light.rs`), functions and types
that only its own submodules use are private: a submodule can use the private items of its parent. The fields of plain
data types such as `MeshStructure` stay `pub`.

Retroactive changes follow `chapter-gates.md`: a module looks like this from the chapter that introduces it.
