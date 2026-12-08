# Lighting (ch23, in progress)

Status 2026-12-07: first working draft (commit "first working draft of the lighting"). Expand this note when the
design settles; record *why*, not what the code already says.

- `light.rs` computes light with a bitmask flood fill. Each row of the flood-fill area along x is one `u64`:
  `MAX_LIGHT_LEVEL` is 17 and there are 16 voxels of padding per side, so 32 + 32 = 64 bits. This is why ch23 needs
  `CHUNK_WIDTH` 32 (also in the structure editor).
- Two channels: block light (emissive blocks, `BlockType::light_level` in the chapter file) and sky light.
- Light is baked per vertex into `ATTRIBUTE_UV_1`; `ChunkLightMaterial` (`sky.rs`, an `ExtendedMaterial` with
  `sun_intensity`) applies it in `assets/shaders/chunk_light.wesl`. `TimeOfDay` drives the sun.
- Edits relight nearby chunks: `chunks_lit_through` finds the chunks whose light can change, `ChunkData::invalidate_light`
  sends them back to the Lighting phase and bumps `light_version`, so lighting tasks started for an older version are
  discarded.
- Lighting is a generation phase (after Structures, before Mesh), see `chunk-generation.md`.

## Open questions

- (add as they come up)
