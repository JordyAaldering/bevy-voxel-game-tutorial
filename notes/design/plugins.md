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
`pub(super)`). Mixed plugin + shared API (many `pub` items): `voxel_world.rs` (38), `mesh_structure.rs` (30),
`inventory.rs` (9), `light.rs` (9), `physics.rs` (6), `gamemode.rs` (5), `sky.rs` (5). See TODO.md item 12.

Retroactive changes follow `chapter-gates.md`: a module looks like this from the chapter that introduces it.
