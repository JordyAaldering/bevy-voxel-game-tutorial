# Chapter 23: lighting (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- Flood-fill lighting in `light.rs` (bitmask rows of u64, 16 voxels padding, `MAX_LIGHT_LEVEL` 17); needs `CHUNK_WIDTH` 32.
- Lighting became a generation phase between Structures and Mesh.
- Light baked per vertex into `ATTRIBUTE_UV_1`; `ChunkLightMaterial` + `chunk_light.wesl` apply it with `sun_intensity`.
- `TimeOfDay` / `SkyPlugin` in `sky.rs` replace the `global_illumination()` scene.
- Emissive blocks via `BlockType::light_level` in the chapter file.
- Edits relight neighbours: `invalidate_light` + `light_version` to drop stale tasks.
- Repaired the ch01–17 builds without new ideas: `since12` gates for the game-view wiring in `player.rs`, `until06` `InputSettings::move_speed`, retroactive `area2`/`area3(seed, ChunkCoord)` callers, `until12` white chunk borders, `since21` serde import in `structure.rs`.
- Split `voxel_world.rs`, `inventory.rs` and `mesh_structure.rs` into a shared root plus private submodules / top-level
  plugins (retroactive from ch05/08/10/13/20/22), so each file is about one subject; `VoxelWorldPlugin` still
  registers the whole world schedule in one `build()`.
- Fixed ch13–18 registering no chunk loading or generation (gate had drifted to `since19`), removed the duplicate
  `Update` copy of the mesh systems in ch10–12, and gated the old `NeedsRemesh` meshing path `until12`.
- Fixed the ch13–18 `set_voxel` notifying `West` instead of `North` for edits on a chunk's north edge (now reachable
  because those chapters register the re-mesh observer again).
- Fixed the structure editor's light test (fixed y = 40 did not fit its 32-high chunks); docs on the `voxel_world`
  root's public items. Save directory: see `chapter14.md`; despawn-shape fix: see `chapter10.md`.
- `LightPlugin` (`light/plugin.rs`) registers the chunk material, which moved from `sky.rs` to `light/material.rs`;
  `sky.rs` is now only about the time of day (and the sun, ch24).
- The time of day only advances in `GameState::Playing`; the brightness is updated in every state, so the
  sky also matches a start time other than noon before the game is playing (retroactive, task `game-state`).
- `TimeOfDay` is in the inspector (retroactive, task `decisions`), so its `paused` field has a use: stop the sun while the
  game goes on. The brightness follows a change at once, also in `GameState::Paused`.
