# Shadows

Voxel and marching cubes terrain can cast shadows, based on the time of day (the direction of the sunlight).
That might not be too hard, it seems that bevy-voxel-world already has something like this so we can learn from it.
However, we also need to cast shadows from meshes, like trees, or from entities like the player.
How do we achieve this?
It does not need to be perfect, but a blocky shadow for trees would look bad, it really needs to conform somewhat to the shape of the mesh.

## Current idea

Keep voxel lighting as the only lighting model.
A depth-only _sun view_ renders nearby voxel terrain, marching-cubes terrain, and ordinary meshes from the direction of the sunlight into a shadow texture.
The normal voxel shader then compares each fragment's position and depth in that sun view with the stored depth: if another surface is closer to the sun, only the skylight is dimmed.
This produces a shadow shaped like a tree's actual canopy without projecting or clipping shadow geometry onto the terrain, and the shadow radius can be smaller than the loaded world.

1. Add a sun camera with an orthographic projection and a depth-only render target, centred around the player and limited to the configured shadow distance.
2. Move and rotate the sun camera as the time of day changes, so its view always points along the sunlight. The signed `TimeOfDay` fraction traces the x-y orbit `sun_from_player = (sin(TAU * fraction), -cos(TAU * fraction), 0)`: midnight is below the player, quarter-day is on +X, noon is above the player, and three-quarter-day is on -X. The camera stays one shadow distance from the Player root and looks back at it with +Z as its fixed up vector, so the noon and midnight rotations stay stable. It continues through the horizons and below-world night half instead of clamping or stopping; the existing 0..2-distance orthographic range still places the player at the middle of the view. This still only moves a depth view: there are no casters, samples, visible shadows, materials, or extra lights yet.
3. Render the nearby voxel and terrain meshes into the sun view, using the same geometry as the normal world. Give the
   actual `VoxelMesh` and `TerrainMesh` child entities `RenderLayers` membership in both layer 0 and layer 1 when they
   spawn. Bevy compares camera and mesh render layers directly; layers are not inherited from `Chunk` through `ChildOf`.
   Keeping layer 0 preserves the ordinary view, while layer 1 admits those same `Mesh3d` handles to the depth-only sun
   camera without another entity or asset. Remeshing replaces data through the existing handles, so the child identity
   and dual-layer membership survive. The sun view's frustum and each mesh's AABB still select only nearby loaded chunk
   geometry. This step only fills depth: it does not sample it, alter materials or shaders, or create visible shadows or
   another light.
4. Render mesh structures and other shadow-casting entities into the same sun view. `RenderLayers` are not inherited through a scene hierarchy, so the sync system tags the actual `Mesh3d` descendants with layers 0 and 1. A placed mesh root and an explicitly marked `SunShadowCaster` hierarchy are handled the same way. Newly spawned glTF descendants are discovered after an asynchronous scene finishes loading, while a marker added to an existing hierarchy triggers a one-time subtree traversal. This preserves the exact mesh and material assets, including their transforms, and keeps the current camera-only player excluded until it has visible geometry. This step still only records depth and does not sample it or create visible shadows.
5. Give cutout materials a matching depth pass that discards transparent pixels, so leaves cast shadows with the holes in their textures rather than as solid quads. The sun camera already uses Bevy's depth prepass, and `StandardMaterial` uses its matching prepass shader for `AlphaMode::Mask` and `AlphaMode::AlphaToCoverage`. Set the chapter-24 chunk material's atlas to `AlphaMode::Mask(0.5)` so its transparent glass pixels are discarded in both the normal fragment shader and the depth prepass. glTF materials carry their own alpha mode: future cutout leaf assets will use the same mechanism automatically, while the current Kenney tree palette texture is fully opaque and therefore has no texture holes to discard.
6. Pass the shadow texture and its view-projection matrix to the chunk-light material. The chapter-24 extension binds the persistent Depth32Float image with its comparison sampler at 102/103 and a `Mat4` clip-from-world matrix at 101. Material creation uses a 1x1 placeholder because it precedes the sun target; PostUpdate then copies the real handle and recomputes the matrix from the authoritative camera `Transform` plus `Projection` in the same update. An unchanged handle and matrix do not invalidate the material. These bindings are deliberately not sampled yet, so visible output remains unchanged.
7. In the fragment shader, transform the normal-biased world position into reverse-Z sun coordinates and average four hardware `textureSampleCompare` PCF taps. A small reverse-Z depth bias limits self-shadowing, the comparison sampler passes receivers at or above stored depth, and receivers outside the finite sun frustum stay fully lit. This step computes `shadow_visibility` but deliberately leaves the visible lighting equation unchanged; step 8 is its first consumer.
8. Multiply the sky-light contribution by the shadow visibility before choosing between block and sky light:
   `level = max(block_light, sky_light * sun_intensity * shadow_visibility)`. Only the baked sky term is
   attenuated, so emissive block light remains visible in shadow. The existing exponential falloff, minimum
   night brightness, face shading, fog, and other post-lighting processing still run afterward and are not
   multiplied by visibility. For debugging, chapter 24 registers reflected `DebugShaderSettings` in the editor.
   The facility starts enabled but its default `Normal` mode leaves the game image untouched; switch it at runtime
   to `SunDepth` to replace the player view with a full-screen raw reverse-Z load of the persistent sun depth map.
   Switching back immediately removes the diagnostic post-process instead of retaining an unnecessary binding or
   draw.
9. Tune the shadow distance, resolution, bias, and filtering so shadows remain stable without rendering more of the world than necessary.
