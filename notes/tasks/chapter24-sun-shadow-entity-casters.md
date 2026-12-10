# Render chapter 24 mesh structures and marked entities into the sun view

Chapter: 24
Status: done
Request: Plan coding-mode step 4 for chapter 24, Render mesh structures and other shadow-casting entities into the same sun view. The sun view is RenderLayers layer 1 and VoxelMesh/TerrainMesh already use 0+1. Determine Bevy 0.20 scene hierarchy behavior and the chapter-24-only strategy for glTF scene roots and descendants plus a marker for other shadow-casting entities. Keep the exact meshes/materials and voxel-only lighting, with no DirectionalLight, shader sampling, or visible shadows. Cover files, gates, async descendants, marker semantics/name, the player decision, sync, tests, docs, and chapter-24-only validation. Do not edit code.

## Plan

### Approach

Introduce a public SunShadowCaster marker in src/sun_shadow.rs and a private PostUpdate sync system that gives the marker entity and every Mesh3d below it render layers 0 and 1. Mark each PlacedMesh/WorldAssetRoot in src/mesh_structure/scenes.rs. When Bevy finishes a glTF WorldAsset asynchronously, its new Mesh3d descendants are discovered and tagged without modifying the scene, duplicating entities, changing mesh/material handles, or adding another render path.

Bevy 0.20 RenderLayers belongs to each individual camera/renderable entity; it is not propagated through ChildOf. Visibility and InheritedVisibility do propagate, but render-layer intersection is direct. The sync therefore combines (1) an ancestor lookup for each Added Mesh3d, covering late ordinary/glTF children, and (2) traversal from each Added SunShadowCaster, covering a marker attached to an existing hierarchy. Run it in PostUpdate before VisibilitySystems::CheckVisibility. SpawnScene precedes PostUpdate, so a glTF Mesh3d spawned in that schedule and its complete ChildOf chain are available in the same PostUpdate.

Do not mark the current Player yet. Its hierarchy contains only the first-person Camera3d, not a Mesh3d; opting it in would have no depth-casting effect. Add SunShadowCaster at the player root when a visible player model is introduced. The marker semantics support that later change without touching the sync algorithm.

### Public surface and marker semantics

- src/sun_shadow.rs: public SunShadowCaster, a unit Component, plus the existing public SunShadowPlugin and its two public configuration fields.
  - SunShadowCaster is a documented exception to the standalone-plugin rule because scene/player modules need to opt a hierarchy into the plugin's private sun layer.
  - Meaning: the marked entity itself if it has Mesh3d, and all current/future Mesh3d descendants, render in ordinary layer 0 and sun layer 1.
  - Preserve pre-existing RenderLayers bits and add 0 and 1 rather than replacing the component. Do not tag cameras, Mesh2d, lights, colliders, transforms, materials, or non-mesh descendants.
  - This is an additive static opt-in. Removing the marker does not promise immediate rollback; despawn/recreate without it is the supported path until cleanup is explicitly designed.
  - The sync system, ancestry/traversal helpers, tests, and depth resources stay private.

### Files and changes

- src/sun_shadow.rs: add the marker and a private shadow_caster_layers helper that clones existing layers or starts from default layer 0, then adds 0 and 1.
  - Add private sync_sun_shadow_casters. For every Added Mesh3d, inspect the entity and its ChildOf ancestors for SunShadowCaster. For every Added SunShadowCaster, traverse Children from that root and include the root itself. Insert computed layers only into Mesh3d entities.
  - Register the system in PostUpdate before VisibilitySystems::CheckVisibility, independent of follow_player. Do not make it scan every marked subtree every frame.
  - Never replace Mesh3d, MeshMaterial3d, glTF transforms, PBR state, or material assets. Do not add RenderLayers to a scene root merely because it has descendants.
  - Add cfg(test) coverage for layer union/default behavior, a marked direct Mesh3d, a nested descendant, an unmarked neighbor, marker-added-after-load, mesh-added-after-marker, and an existing unrelated layer. Where practical, use a minimal WorldAssetRoot test app to exercise asynchronous parent/descendant spawning and respawned descendants.
- src/mesh_structure/scenes.rs: add a cfg(since24) SunShadowCaster import and a cfg(since24) marker member in the PlacedMesh/WorldAssetRoot spawn tuple. The stable placed root survives asset readiness and is the traversal anchor; Bevy's WorldInstance descendants may arrive later or be replaced. Leave PlacedMesh data, variant/rotation, group layout, picker identity, and mesh assets unchanged.
- src/player.rs and src/player/player_entity.rs: no change. Record that the player is camera-only and should opt in only when it owns visible Mesh3d geometry.
- src/chapter24.rs: no change; its existing SunShadowPlugin registration adds the private sync system.
- docs/chapter24.md: expand step 4 with direct descendant tagging, no RenderLayers propagation, async handling, and reuse of exact mesh/material assets. Keep cutouts, sampling, visible shadows, and lights deferred.
- notes/design/mesh-structures.md: record the chapter-24 marker on placed scene roots and descendant synchronization.
- notes/design/lighting.md: replace structure-excluded wording with chunks plus opted-in scene/ordinary meshes; retain all step-5/later exclusions.
- notes/glossary.md: update Sun shadow view to list chunk and SunShadowCaster meshes and explain direct synchronization rather than hierarchy propagation.
- notes/design/architecture.md: update the sun_shadow public-surface note with the documented marker exception.
- notes/chapters/chapter24.md: log step 4 and the current player decision.

### Gates and compatibility

- sun_shadow.rs exists only in chapter 24, so marker/system code needs no internal cfg.
- mesh_structure/scenes.rs is shared with earlier chapters: gate only its import and tuple member with cfg(since24). This is additive, so no until23 counterpart is needed.
- Do not change earlier roots, structure_editor, saves, assets/meshes.json, PlacedMesh shape, player hierarchy, materials, or shaders. No docs/chapter22.md or docs/chapter23.md change is needed because their expanded behavior remains unchanged.
- Preserve voxel-only lighting. Add no DirectionalLight, PBR/camera lighting change, material binding, depth sampling, shadow multiplication, or cutout pass.

### Risks and edge cases

- Parent-only layers fail because glTF Mesh3d descendants remain default layer 0. Tag each renderable descendant directly.
- WorldAssetRoot insertion does not wait for the handle. Added Mesh3d plus ancestor lookup is the late-arrival path; do not assume the first Children list is final.
- Asset modification may despawn/recreate descendants under the same marked root, so replacement Mesh3d entities must be retagged.
- Marker-added-after-load needs subtree traversal, and a marked direct Mesh3d must include itself.
- Preserve unrelated layers. Never use layer 1 alone, or normal-camera rendering disappears.
- Visibility::Hidden and inherited visibility must continue to suppress the mesh in both views.
- The marker is not an active-removal/rollback mechanism in this step; keep that limitation explicit.
- glTF alpha-cutout holes may still look solid in depth until step 5. Reuse the existing materials; do not work around that with mesh/material duplication.

### Alternatives rejected

- Layers on PlacedMesh/WorldAssetRoot only: rejected because render layers do not propagate.
- Poll all marked subtrees every frame: rejected as unnecessary steady-state CPU work.
- Duplicate glTF meshes for the sun: rejected because assets, transforms, and animation state can drift and memory/draw submission grows.
- WorldInstanceReady as the only synchronization mechanism: rejected because it misses ordinary marked hierarchies and marker addition to already-loaded entities, though it is a useful local test/reference.
- Mark the current camera-only player: rejected because it creates no caster and weakens the opt-in model.

### Performance

The sync only handles newly added markers/meshes, walks one new subtree or a mesh ancestor chain, and allocates no duplicate mesh/material data. GPU work increases only by sun-prepass draws for opted-in glTF meshes in the existing 1024-square frustum; Bevy still performs per-camera layer, AABB, and frustum culling. Do not add polling, a second material pass, a load-radius change, or shadow-quality work in this step.

### Verification

1. Run only scripts/check-chapters.sh 24 and scripts/check-chapters.sh 24 --test. Do not validate earlier chapters for this request.
2. Inspect scripts/chapter-diff.sh 24 --stat and the expanded diff. Expect marker/sync/tests, gated scene-root wiring, and notes/docs; expect no player, chunk-generation, shader, material, camera-target, light, or chapter-root changes.
3. In chapter 24 inspect an Oak/Spruce: PlacedMesh has SunShadowCaster, every nested glTF Mesh3d has layers 0 and 1, and intermediate scene entities need no RenderLayers.
4. Confirm the ordinary game looks unchanged: the same tree transform, mesh, and material, with no visible shadow, dimming, second model, or extra light.
5. With a temporary/local depth diagnostic, verify tree trunks/canopies appear alongside the existing voxel/terrain silhouettes. Expect texture holes to remain a known step-5 limitation.
6. Enter/create a chunk before its glTF has loaded, wait for readiness, and verify deep descendants are tagged without a structure resync. Despawn/reload the chunk and verify replacement descendants are tagged too.
7. Verify the focused test covers direct/nested marked meshes, an unmarked neighbor, late marker/mesh insertion, and preservation of an unrelated layer.
8. Verify the player root is intentionally unmarked because it has no Mesh3d; moving/turning it creates no player silhouette yet.

### Open questions

None. Bevy 0.20 local sources confirm queued WorldAsset spawning before PostUpdate, a ChildOf scene hierarchy, default RenderLayers 0, and direct camera/entity intersection during visibility checks.

## Steps

- [x] Plan (planner)
- [x] Plan approved (user)
- [x] Added the public marker, private layer-union helper, new-root subtree pass, and Added-Mesh3d ancestry pass in `src/sun_shadow.rs`; scheduled before visibility checks.
- [x] The sun plugin recognizes existing `PlacedMesh` roots directly, avoiding a dependency from shared structure-editor code on the chapter-24 module; the current camera-only player remains unmarked.
- [x] Added focused layer and hierarchy tests, including late descendants, marker-after-load, and preservation of unrelated layers.
- [x] Updated chapter 24 text, design notes, glossary, architecture/mesh-structure notes, and chapter log.
- [x] Ran chapter-24-only compile/tests; focused diff remains to be reviewed. Runtime depth inspection is still manual.
- [ ] Review (reviewer)
- [ ] Review findings resolved (implementer)

## Implementation note

The shared `mesh_structure/scenes.rs` is also compiled by the structure editor, where the chapter-24 `sun_shadow` module is absent. Instead of adding a chapter-only component reference to shared code, the plugin treats the existing `PlacedMesh` marker as a caster-root opt-in. `SunShadowCaster` remains the public marker for other hierarchies.

## Review

Pending focused review.

## Log

2026-12-09 implementer: added PlacedMesh/explicit caster descendant synchronization and focused tests. `scripts/check-chapters.sh 24 --test` passes with 0 errors and 0 warnings.
