# Chapter 23: lighting (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- Flood-fill lighting in `light.rs` (bitmask rows of u64, 16 voxels padding, `MAX_LIGHT_LEVEL` 17); needs `CHUNK_WIDTH` 32.
- Lighting became a generation phase between Structures and Mesh.
- Light baked per vertex into `ATTRIBUTE_UV_1`; `ChunkLightMaterial` + `chunk_light.wesl` apply it with `sun_intensity`.
- `TimeOfDay` / `SkyPlugin` in `sky.rs` replace the `global_illumination()` scene.
- Emissive blocks via `BlockType::light_level` in the chapter file.
- Edits relight neighbours: `invalidate_light` + `light_version` to drop stale tasks.
- 2026-12-07: "initial trees draft" commit; not yet logged here.
