# Render chapter 24 chunk meshes into the sun view

Chapter: 24
Status: open
Request: Work in /home/jordy/Documents/bevy-voxel. Plan coding-mode step 3 for chapter 24: Render the nearby voxel and terrain meshes into the sun view, using the same geometry as the normal world. Existing src/sun_shadow.rs has a sun camera on RenderLayers::layer(1), orbiting with TimeOfDay; no casters yet. Determine the precise Bevy 0.20 mechanism to make VoxelMesh and TerrainMesh render both to normal layer and sun-shadow layer without duplicating geometry, only chapter 24. Inspect chunk mesh spawning, render layer defaults, visibility, Bevy API and hierarchy propagation constraints. Keep voxel-only lighting, no shader/material sampling and no DirectionalLight. Write a focused task plan to notes/tasks/ (do not edit code), including whether RenderLayers need to be on entities or propagated, exact files/markers/cfg gates, update strategy for dynamically spawned/replaced chunk meshes, tests, docs and validation. User explicitly requests only chapter 24 validation, not prior chapters. Return task path and concise summary.

## Plan

### Approach

Add both the normal and sun layers to each actual VoxelMesh and TerrainMesh child when chunk geometry is spawned: RenderLayers::layer(0).with(1). Bevy 0.20 compares an entity RenderLayers directly with each camera during visibility culling. An absent component means layer 0, RenderLayers is not inherited through ChildOf, and visibility inheritance is a separate mechanism. The component therefore belongs on both mesh entities, not the Chunk parent. Retaining layer 0 preserves the normal view while layer 1 makes the existing depth prepass see the same Mesh3d handle and material. No cloned meshes, extra entities, shader path, material binding, or DirectionalLight are needed.

Keep the change in shared src/voxel_world/generation.rs behind since24 while src/chapter24.rs continues only to wire the existing plugin. Use a small private helper for the dual layers and gate the helper and two spawn-tuple members independently. The existing replacement branch writes into the current mesh handles, so layer membership survives remeshing. Fresh chunk entities receive layers in their initial spawn tuple, avoiding a catch-up query or untagged frame.

No other loaded geometry is selected. The orthographic frustum and Bevy AABB/frustum culling select nearby chunk meshes from the existing loaded world; no second load radius or copied geometry is needed. Visibility is still evaluated separately per camera, and inherited Visibility continues to affect both views.

### Files and items

- src/voxel_world/generation.rs: add a private #[cfg(since24)] chunk_mesh_render_layers() -> RenderLayers helper.
  - Import bevy::camera::visibility::RenderLayers under #[cfg(since24)].
  - Return RenderLayers::layer(0).with(1), with a comment that absence means layer 0 and layers do not propagate down hierarchy.
  - Insert #[cfg(since24)] chunk_mesh_render_layers() into both child spawn tuples in ChunkGenerationResult::Mesh: VoxelMesh and TerrainMesh.
  - Leave the Some(ChunkMeshes) replacement branch unchanged: meshes.insert updates existing voxel and terrain asset handles and preserves entities, transforms, material, markers, and layers.
  - Add a private #[cfg(all(test, since24))] test that checks intersection with layers 0 and 1, non-intersection with another layer, and the layer-0-only default semantics. No new module or public API is introduced.
- src/sun_shadow.rs: correct the SunShadowCamera/spawn comments that still describe ordinary geometry as excluded. Describe layer 1 as the explicit-caster layer. Do not alter systems, projection, target, copy schedule, public configuration, or material ownership.
- docs/chapter24.md step 3: explain direct membership on child entities, no parent propagation, reuse of the same geometry/assets, frustum selection of nearby loaded chunks, and that this only fills depth and does not sample or display shadows.
- notes/design/lighting.md: update chapter 24 from no casters to voxel and terrain chunk depth casters on layers 0+1; retain exclusions for structures, sampling, shader/material changes, DirectionalLight, and PBR.
- notes/glossary.md, Sun shadow view: replace empty-view wording with the chunk-caster fact and note that ordinary meshes/structures remain excluded.
- notes/chapters/chapter24.md: add a step-3 entry for direct child tagging, same-handle replacement, and unchanged visible voxel lighting.

### Gates and markers

- Gate the import/helper with #[cfg(since24)] and each spawn-tuple member with #[cfg(since24)]. Earlier expanded chapters retain their original tuple and absent-component layer-0 behaviour.
- Apply RenderLayers directly to entities carrying VoxelMesh and TerrainMesh, never only to Chunk or ChunkMeshes. Bevy queries it per renderable entity and does not hierarchy-propagate it.
- No src/chapter24.rs change is needed; SunShadowPlugin registration is already chapter-24-only. This additive feature needs no until23/since24 replacement pair and no earlier chapter docs changes.

### Risks and edge cases

- layer(1) alone would remove chunk meshes from the normal camera. The dual-layer test and runtime normal-view check guard this.
- Parent-only layers would leave child meshes on default layer 0 and the sun view empty.
- Remeshing changes asset data, not child identity, so no retagging is needed. Despawn/reload creates fresh children already tagged in their initial tuple.
- This relies on Bevy standard/extended material depth-prepass support. It does not add cutout handling; correct leaf holes remain step 5.
- Layers are not a distance filter. The existing frustum and AABB culling bound loaded chunk work at normal per-mesh granularity.
- Visibility::Hidden and inherited visibility still suppress children in every intersecting view.
- GPU work gains one depth-prepass draw per nearby chunk mesh into the existing 1024-square target. Assets and CPU geometry are not duplicated.
- Sun depth remains unsampled: no shadow uniforms/matrix, material or shader changes, voxel-light multiplication, PBR lighting, or DirectionalLight.

### Alternatives rejected

- Dual layers on Chunk: rejected because Bevy 0.20 does not propagate render layers to mesh children.
- Added-tagging systems: rejected because initial spawn membership is atomic and avoids scheduling lag or catch-up queries.
- Layer 1 only: rejected because the ordinary camera must continue to render chunks.
- Duplicate mesh entities/assets: rejected because one Mesh3d handle can render in multiple camera layers.
- A second shadow-distance load query: rejected because the sun frustum already selects spatially.

### Verification

1. Run only scripts/check-chapters.sh 24 and scripts/check-chapters.sh 24 --test. Do not validate earlier chapters, as requested.
2. Run scripts/chapter-diff.sh 24 --stat and inspect the expanded diff. Expect the helper/test and two tuple members plus comments/docs; no chapter-root logic, duplicate Mesh/Mesh3d, material/shader edits, or DirectionalLight.
3. Run chapter 24. The normal game/editor view must show voxel and marching-cubes terrain exactly as before.
4. Inspect spawned VoxelMesh and TerrainMesh entities: both must contain RenderLayers 0 and 1; the chunk parent need not. Confirm the sun camera is layer 1.
5. Edit/remesh a chunk: identities and handles retain dual membership and normal geometry updates. Cross the chunk load/despawn radius and verify recreated children are born on both layers without retag delay.
6. Observe the copied depth through an existing or temporary local diagnostic: voxel/terrain silhouettes should orbit with the camera. The ordinary game must not darken or show shadows and no extra light may appear.
7. Watch for depth-copy, pipeline, asset, or visibility errors. Performance should remain bounded by existing nearby prepass draws and one 1024-square copy.

### Open questions

- None. Local Bevy 0.20 RenderLayers and visibility sources confirm direct entity membership, absent-component layer-0 defaults, intersection-based camera selection, and no hierarchy propagation.

## Steps

- [x] Plan (planner)
- [x] Plan approved (user)
- [x] Add the private chapter-24 layer helper/import and use it on new VoxelMesh and TerrainMesh children.
- [x] Preserve the same-handle replacement branch and verify no layer mutation is needed.
- [x] Add the layer-intersection/default-layer test under #[cfg(all(test, since24))].
- [x] Correct sun-view comments and update chapter 24 docs, lighting design, glossary, and coding log.
- [x] Run chapter-24-only compile/tests and inspect the focused chapter diff.
- [ ] Run normal-view, sun-depth, remesh, and chunk reload runtime checks in chapter 24.
- [ ] Review (reviewer)
- [ ] Review findings resolved (implementer)

## Review

No findings. Verified the Bevy 0.20 `RenderLayers` implementation: missing mesh/camera layers default to layer 0,
intersection is evaluated on each renderable entity, and layers are not inherited through `ChildOf`. The two chunk
mesh children explicitly retain layer 0 while joining layer 1, and the sun camera remains layer-1-only. Fresh child
spawns are tagged, while remeshing replaces the existing `Mesh3d` assets without replacing the tagged entities;
chunk despawn/reload follows the tagged initial-spawn path. Chapter 24 compiles and its tests pass. The diff makes no
material, shader, lighting, or `DirectionalLight` changes.

## Log

2026-12-09 planner: researched chunk spawn/replacement, Bevy 0.20 RenderLayers visibility and hierarchy limits, and chapter-24-only gates; planned direct dual-layer membership without copying geometry.

2026-12-09 implementer: approved and implemented direct chapter-24 RenderLayers 0+1 membership on fresh VoxelMesh and TerrainMesh child spawn tuples through one private helper; left the Some(ChunkMeshes) same-handle replacement branch unchanged.

2026-12-09 implementer deviation: chapter 24 validation initially hit two existing compile blockers in the chapter root (nested-module derive macros and Bevy plugin-tuple arity). Restored fully qualified derives and grouped the three lighting plugins in one chapter-24-only nested tuple; no shared behavior, public API, or prior chapter changed.

2026-12-09 implementer: added intersection/default-layer coverage and updated sun comments, chapter text, lighting design, glossary, and chapter log. cargo fmt and chapter-24-only `scripts/check-chapters.sh 24` / `24 --test` pass; focused diff shows only caster-layer additions plus the chapter-root validation fixes, with no duplicate geometry, material/shader change, sampling, caster expansion, or DirectionalLight.

2026-12-09 implementer: a 15-second chapter 24 runtime smoke test completed on the NVIDIA renderer with no errors. It showed existing warnings for empty voxel/terrain mesh assets; manual visual checks of normal view, sun depth, remesh, and chunk reload remain for the reviewer/user.
