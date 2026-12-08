# Architecture: where each feature lives

The chapter a module first appears in is in parentheses. Use `scripts/outline.sh FILE` for the items of a module and
`scripts/fn-doc.sh NAME` for one item.

- ch01 `scene.rs` (bsn scenes; `global_illumination()` until ch22, replaced by the sky in ch23), `player/`, `screenshot.rs`.
- ch02 `debug_gizmos.rs`, `settings.rs` (JSON in `savedata/` since ch14).
- ch03 `coords/` (`Direction`; `ChunkCoord`/`VoxelCoord` ch04; `WorldCoord` ch07), `meshdata.rs` (`MeshData` quad builder).
- ch04 `chunk.rs` (`ChunkData`). ch05 `voxel_world.rs` (`VoxelWorld`, `VoxelWorldPlugin`, `ChunkMaterial`).
  ch06 texture atlas (in the chapter file).
- ch07 `gamemode.rs`, `physics.rs` (+ `physics/axis.rs`). ch08 `chunk_neighbors.rs`, `raycast.rs`, `Chunk` component,
  async `MeshTask` remeshing.
- ch09 `noise.rs` (opensimplex2s, voronoi, `NoiseSettings`). ch10 infinite world (spawn/retire by radius).
- ch11 `telemetry.rs` (axum websocket on the IO task pool, dashboard `ws/telemetry.html`).
- ch12 `editor.rs` + `editor/` (egui_dock, orbit camera), `game_view.rs`.
- ch13 `chunk/phase.rs`: phased generation, see `chunk-generation.md`.
- ch14 serialization: wincode chunk `.bin` files in `savedata/world`, `world.bin` for player/camera.
- ch15 `voxel_atlas.rs`. ch16 `structure.rs` (trees). ch17 `biome.rs` (`WorldConfig`), `ore.rs`, caves.
- ch18 `noise/gpu.rs` (WESL compute shaders, `GpuPlugin`).
- ch19 `marching.rs`: smooth terrain, cubes for blocks; `ChunkMeshes { voxels, terrain }`; `VoxelType` packed u16 with
  `BlockType`/`TerrainType`.
- ch20 `inventory.rs` (creative inventory + hotbar). ch21 `structure_editor.rs` bin, `PlacedStructure`/
  `StructurePlacement` per biome, house structure.
- ch22 `mesh_structure.rs`, see `mesh-structures.md`.
- ch23 `light.rs`, `sky.rs`, `assets/shaders/chunk_light.wesl`, see `lighting.md`.

What may be public in a module or plugin: `plugins.md`.

## Bevy

Bevy 0.20. APIs move fast between releases; check names against the sources in `~/.cargo/registry/src/*/bevy*-0.20*`
rather than memory. Renames seen so far: glTF scenes are `WorldAsset` / `WorldAssetRoot` (formerly `Scene` /
`SceneRoot`). `cool-bevy-features.md` lists recent features and which ones the chapters already use.
