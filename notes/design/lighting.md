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
- ch24 introduces a player-centred orthographic sun shadow view on render layer 1. It is depth-only: Bevy owns the transient ViewDepthStencilTexture from a RenderTarget::None camera, and SunDepthTarget owns a persistent Depth32Float copy made after the prepass. The camera follows the signed `TimeOfDay` orbit, including the continuous below-horizon night half; the orbit was later tilted (see the shadow-quality bullet below).
- Voxel and marching-cubes terrain chunk children render directly in both layers 0 and 1, so the sun view uses the same handles as the normal world. Membership belongs on each mesh child because render layers do not propagate through the hierarchy; existing-handle replacement preserves it during remeshes.
- `PlacedMesh` scene hierarchies and entities marked `SunShadowCaster` add layers 0 and 1 to their current and late-spawned `Mesh3d` descendants. The sun depth prepass uses the materials' normal alpha behavior, and ch24 configures the voxel-atlas material as `AlphaMode::Mask(0.5)` so transparent atlas pixels are discarded in both the visible pass and depth pass. The current Kenney tree textures are opaque; future glTF cutout leaves already inherit the correct Bevy prepass through their `StandardMaterial`. The copied depth still has no sampling, shadow multiplication, visible shadow, PBR, or DirectionalLight.

- Lighting is a generation phase (after Structures, before Mesh), see `chunk-generation.md`.

- ch24 now passes its sun clip-from-world `Mat4` and persistent Depth32Float handle/comparison sampler into `ChunkLightExtension`. The material starts with a compatible 1x1 placeholder, then the player-follow update replaces the handle and matrix together from the authoritative local sun transform and Bevy projection; unchanged values do not touch the asset.
- The chunk fragment computes sun visibility with a `GreaterEqual` linear comparison sampler, matching reverse-Z depth. A 0.2-block normal bias and +0.0002 NDC depth bias limit acne; four corner taps each use hardware 2x2 comparison PCF, while invalid clip W or out-of-frustum coordinates return `1.0` before edge clamping. Visibility multiplies only normalized baked sky light before the block/sky `max`; block light, the post-falloff minimum night floor, directional face shading, fog, and post-lighting therefore stay unchanged by shadowing.
- ch24 shadow quality (task `chapter24-sharper-sun-shadows`) supersedes the PCF/constant-bias bullet above. Decisions that hold for any later shadow work:
  - One sun direction: `sky::sun_direction(fraction)` is the only source (sun camera, shader uniform `sun_direction`, sky brightness). Its orbit is tilted by the private `SUN_ORBIT_TILT` (25°) around +X so no axis-aligned face is grazed at noon; the camera up vector is `sun_orbit_normal()`, never degenerate.
  - N·L gates the map: surfaces facing away from the sun are shadowed before any lookup. The normal offset is slope-scaled (texel size, derived in the shader from the matrix and `textureDimensions`, times `max(1.5·sin θ, 0.2)`); the NDC depth bias stays 0.0002 pending an in-game check.
  - Stable map: the sun fraction is quantised to 0.25° steps for both the camera and the uniform (sky brightness stays smooth), and the camera centre is snapped to whole texels across and whole blocks along the sunlight. As a result the material asset only changes when a texel, block or sun step is crossed.
  - Hard edges (task `chapter24-thresholded-shadow-edges`, replaces the earlier single `Nearest` tap, whose 1/8-block stairs became a long sawtooth at a low sun): a `Linear` comparison sampler, four `textureSampleCompareLevel` taps at ±0.5 texel (2x2 to 3x3 texels, a quadratic B-spline), thresholded at 0.5 with a `smoothstep` ramp whose width comes from `fwidth` (about one screen pixel). Edges stay hard but follow smooth lines. Snapping and the threshold belong together: a thresholded contour without snapping crawls visibly.
  - Because of `fwidth`, `sun_shadow_visibility` has no early returns and is called at the top of `fragment`, before any `discard`; the N·L and frustum gates are `select`s afterwards. Every fragment, back faces included, pays four filtered samples. Anything added to that path must stay in uniform control flow.
  - Known limit of the threshold: casters thinner than about one shadow texel (0.125 blocks), and the 1/16-block holes in leaves, sit near 0.5 and vanish or merge into blobs; leaves no longer cast dappled shadows. Dropping the threshold (plain filtered value) brings dapples back at the cost of soft edges.
- ch24 smooth terminator (task `chapter24-smooth-terminator`). Decisions beyond the chapter text:
  - Two normals per terrain fragment: the mesh normal (`ATTRIBUTE_NORMAL`) is the smooth lighting normal and drives N·L and the shadow offset; the facet normal is rebuilt in the fragment shader and drives `face_shading`. Anything new that reads terrain normals must pick the right one; on the CPU side `marching::Triangle::normal` stays the facet normal (physics, texture choice).
  - The facet normal comes from derivatives of the *view-space* position reconstructed from the fragment coordinate and depth, not of `in.world_position`: interpolated world coordinates lose precision far from the origin (the world is unbounded), which made the rebuilt facet normal noisy and switched the terrace offset on for flat ground and blocks. Derivatives must be taken before any `discard`/early return.
  - The terrace offset is switched by smooth/facet disagreement, not by a material flag, so terrain needs no second material. Cost: models with smooth normals of their own would also get it; none exist today.
  - The smooth normal reads two voxels into every neighbour chunk. Edits reach that far through `chunks_lit_through` (light reach 16), so no extra remeshing rule exists; keep that in mind if light invalidation ever gets narrower.
- The chapter-24 shader debugger is diagnostic infrastructure, not another lighting model. Its reflected resource defaults to enabled plus `Normal`; `SunDepth` temporarily adds a full-screen player-camera post-process which directly loads the persistent reverse-Z depth values. Empty stored depth is black and nearer geometry has larger values. The pass binds the depth view without its comparison sampler, specializes to the camera target (including the editor's Bgra8UnormSrgb image), and does no render extraction or binding work while Normal.

## Open questions

- (add as they come up)
