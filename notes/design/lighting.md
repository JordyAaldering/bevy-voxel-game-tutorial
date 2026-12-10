# Lighting (ch23–24, in progress)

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
- ch24 introduces a player-centred orthographic sun shadow view on render layer 1. It is depth-only: Bevy owns the transient ViewDepthStencilTexture from a RenderTarget::None camera, and SunDepthTarget owns a persistent Depth32Float copy made after the prepass. The camera follows the signed `TimeOfDay` orbit in x-y with +Z up, including the continuous below-horizon night half.
- Voxel and marching-cubes terrain chunk children render directly in both layers 0 and 1, so the sun view uses the same handles as the normal world. Membership belongs on each mesh child because render layers do not propagate through the hierarchy; existing-handle replacement preserves it during remeshes.
- `PlacedMesh` scene hierarchies and entities marked `SunShadowCaster` add layers 0 and 1 to their current and late-spawned `Mesh3d` descendants. The sun depth prepass uses the materials' normal alpha behavior, and ch24 configures the voxel-atlas material as `AlphaMode::Mask(0.5)` so transparent atlas pixels are discarded in both the visible pass and depth pass. The current Kenney tree textures are opaque; future glTF cutout leaves already inherit the correct Bevy prepass through their `StandardMaterial`. The copied depth still has no sampling, shadow multiplication, visible shadow, PBR, or DirectionalLight.

- Lighting is a generation phase (after Structures, before Mesh), see `chunk-generation.md`.

- ch24 now passes its sun clip-from-world `Mat4` and persistent Depth32Float handle/comparison sampler into `ChunkLightExtension`. The material starts with a compatible 1x1 placeholder, then the player-follow update replaces the handle and matrix together from the authoritative local sun transform and Bevy projection; unchanged values do not touch the asset.
- The chunk fragment computes sun visibility with a `GreaterEqual` linear comparison sampler, matching reverse-Z depth. A 0.2-block normal bias and +0.0002 NDC depth bias limit acne; four corner taps each use hardware 2x2 comparison PCF, while invalid clip W or out-of-frustum coordinates return `1.0` before edge clamping. Visibility multiplies only normalized baked sky light before the block/sky `max`; block light, the post-falloff minimum night floor, directional face shading, fog, and post-lighting therefore stay unchanged by shadowing.
- The chapter-24 shader debugger is diagnostic infrastructure, not another lighting model. Its reflected resource defaults to enabled plus `Normal`; `SunDepth` temporarily adds a full-screen player-camera post-process which directly loads the persistent reverse-Z depth values. Empty stored depth is black and nearer geometry has larger values. The pass binds the depth view without its comparison sampler, specializes to the camera target (including the editor's Bgra8UnormSrgb image), and does no render extraction or binding work while Normal.

## Open questions

- (add as they come up)
