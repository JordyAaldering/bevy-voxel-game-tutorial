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
  are registered by the same plugin, so the flow reads top to bottom without a shared `SystemSet`.

## Choosing between plugin and module

| The code… | Make it |
|---|---|
| has systems/observers and nobody outside calls into it | a plugin: only `XPlugin` is `pub` |
| is data and functions others call (`VoxelWorld`, `ChunkData`, coords, noise, worldgen) | a module with `pub` items, no plugin |
| has both | split it: the shared data/functions go in a module, and the systems go in a plugin that uses that module |

Plugins should talk to each other through the shared modules or through messages/events defined there, not through
each other's internals. If plugin A needs a type from plugin B, move that type into a shared module.

## Status (2026-12-08)

Already standalone: `DebugGizmosPlugin`, `TelemetryPlugin`, `ScreenshotPlugin`, `EditorPlugin` (`editor/` uses
`pub(super)`).

Split into a shared root plus private parts (task `split-large-modules`):
- `voxel_world/`: `VoxelWorldPlugin` registers the `pub(super)` systems of `material`, `meshing` (ch08–12),
  `chunk_loading`, `generation`; `load_radius` and `worldgen` are pure functions. The root keeps `VoxelWorld` and its
  API and re-exports `chunk_load_radius` and the `position_is_in_*_radius` functions for `debug_gizmos.rs`.
- `inventory/`: the root holds the item type and the shared resources; `creative.rs` (`CreativeInventoryPlugin`) and
  `hotbar.rs` (`HotbarPlugin`) are top-level plugins that only share those resources.
- `mesh_structure/`: the root holds the data, the `VoxelWorld` API and the `NeedsMeshSync`/`PlacedMesh` markers;
  `scenes.rs` is `MeshStructurePlugin`, `picker.rs` is a module (`MeshPicker`, `WorldHit`).

Still mixed plugin + shared API: `light.rs` (9), `physics.rs` (6), `gamemode.rs` (5), `sky.rs` (5). See TODO.md
item 12.

Retroactive changes follow `chapter-gates.md`: a module looks like this from the chapter that introduces it.
