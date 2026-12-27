# Architecture: where each feature lives

The chapter a module first appears in is in parentheses. Use `scripts/outline.sh FILE` for the items of a module and
`scripts/fn-doc.sh NAME` for one item.

- ch01 `scene.rs` (bsn scenes; `global_illumination()` until ch22, replaced by the sky in ch23; the structure editor
  still uses it), `player/`, `screenshot.rs`, `run_conditions.rs` (`is_focused`; `game_view_captured` ch12).
- ch02 `game_state.rs` (`GameState`), `debug_gizmos.rs`, `settings.rs` (JSON in `savedata/` since ch14).
- ch03 `coords/` (`Direction`; `ChunkCoord`/`VoxelCoord` ch04; `WorldCoord` ch07), `meshdata.rs` (`MeshData` quad
  builder).
- ch04 `chunk.rs` (`ChunkData`). ch05 `voxel_world.rs` (`VoxelWorld`, `VoxelWorldPlugin`, `ChunkMaterial`;
  `voxel_world/material.rs`).
  ch06 texture atlas (in the chapter file).
- ch07 `gamemode.rs`, `physics.rs` (+ `physics/axis.rs`). ch08 `chunk_neighbors.rs`, `raycast.rs`, `Chunk` component,
  async `MeshTask` remeshing
  (`voxel_world/meshing.rs`, ch08–12; from ch13 the generation pipeline meshes). `voxel_world/block_edit.rs`: the
  `BlockEdit` message, sent by the player input. `player/target.rs`: `TargetFinder`, what the player looks at.
- ch09 `noise.rs` (opensimplex2s, voronoi, `NoiseSettings`). ch10 infinite world (spawn/retire by radius;
  `voxel_world/chunk_loading.rs` with `ChunkLoadCentre`, `voxel_world/load_radius.rs`).
- ch11 `telemetry.rs` (axum websocket on the IO task pool, dashboard `ws/telemetry.html`).
- ch12 `editor.rs` + `editor/` (egui_dock, orbit camera), `game_view.rs`.
- ch13 `chunk/phase.rs`: phased generation, see `chunk-generation.md`; systems in `voxel_world/generation.rs`, passes
  in `voxel_world/worldgen.rs`.
- ch14 serialization: wincode chunk `.bin` files, `world.bin` for player/camera (`save.rs`; `SavePlugin` in
  `save/plugin.rs`), in the save directory from `save_dir.rs` (command-line argument; default `savedata/world`, fresh
  each run).
- ch15 `voxel_atlas.rs`. ch16 `structure.rs` (trees), `world_gen.rs`
  (`WorldGenPlugin` loads `Structures`, and `WorldConfig` from ch17). ch17 `biome.rs` (`WorldConfig`), `ore.rs`, caves,
  `noise/opensimplex2s_3d.rs`.
- ch18 `noise/gpu.rs` (WESL compute shaders, `GpuPlugin`).
- ch19 `marching.rs`, `chunk/terrain_mesh.rs`: smooth terrain, cubes for blocks; `ChunkMeshes { voxels, terrain }`.
  `voxel_type.rs`: `VoxelType` as a packed u16, and the `voxel_ids!` macro that turns the lists in the chapter file
  into `BlockType`/`TerrainType`. `ExplicitAirBlocks` in `voxel_world.rs`: positions a structure wants to be empty.
- ch20 `inventory.rs` (shared item type/resources) + `inventory/creative.rs` (`CreativeInventoryPlugin`) and
  `inventory/hotbar.rs` (`HotbarPlugin`). ch21 `structure_editor.rs` bin, `structure/placement.rs`
  (`PlacedStructure`/`StructurePlacement` per biome), house structure.
- ch22 `mesh_structure.rs` (data + `VoxelWorld` API) + `mesh_structure/scenes.rs` (`MeshStructurePlugin`),
  `mesh_structure/picker.rs`, `mesh_structure/tests.rs`; see `mesh-structures.md`.
- ch23 `light.rs` (+ `light/material.rs`, `light/plugin.rs`), `sky.rs`, `assets/shaders/chunk_light.wesl`, see
  `lighting.md`.
- ch24 `sun_shadow.rs` (only `SunShadowPlugin` is public): the player-centred depth-only sun view, the
  copied depth target, and the system that adds mesh structures to that view; render details stay private.
  `sky/sun.rs`: sun direction, shadow strength and the depth image. `marching/smooth_normals.rs`: smooth lighting
  normals for terrain. `debug_shaders.rs`: `DebugShadersPlugin`, which can show the sun depth on screen.

## Game states

`GameState` is added by the chapter file with `init_state`; the structure editor uses `insert_state(Playing)`.

| State | Entered | What runs only here |
|---|---|---|
| `WorldGeneration` (ch13, the start) | at startup | `finish_world_generation`, which moves to `Playing`; the text in the game tab |
| `Playing` (the start until ch12) | chunks ready, or the click that captures the cursor | physics, time of day (ch23), the inventory key (ch20) |
| `Paused` | escape, or another editor tab while the cursor is captured | nothing; `OnEnter` frees the cursor |

- Player input depends on the cursor (`is_focused`, `game_view_captured`), not on the state. The cursor is only captured
  in `Playing`, but `Playing` does not mean captured: it is free before the first click and with the inventory open.
- Chunk loading and generation, the editor and telemetry run in every state.
- The player spawns in the transition from `WorldGeneration` to `Playing`, so once. Before that there is no `Player` and no
  `PlayerCamera`. Systems with a `Single` are skipped then. Setup that needs the camera is an observer of
  `Add<PlayerCamera>`, not a startup system.

## One frame of the world

In `Update`: player input → `ChunkSystems::Edit` (ch08) → `Load` (ch10) → `Generate` (ch13). So a click, the changed
voxel and the start of the next background task are in the same frame. Until ch22 that task builds the mesh; from ch23
it computes the light, and the mesh follows when that is done. In ch08–12, `PostUpdate` does the meshing. The player
moves in `FixedUpdate`, before `Update`, and `move_load_centre` copies its position just before `Load`. The tests in
`voxel_world/tests.rs` check this order.

What may be public in a module or plugin: `plugins.md`.

## Bevy

Bevy 0.20. APIs move fast between releases; check names against the sources in `~/.cargo/registry/src/*/bevy*-0.20*`
rather than memory. Renames seen so far: glTF scenes are `WorldAsset` / `WorldAssetRoot` (formerly `Scene` /
`SceneRoot`). `docs/features.md` lists recent features and which ones the chapters already use.
