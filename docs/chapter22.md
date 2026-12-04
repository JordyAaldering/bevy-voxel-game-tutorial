# 3D models

Trees look out of place when they are made from cubes inside the smoothly marching
terrain. In this chapter, replace the generated voxel tree with a Kenney GLB model.
Use this as the first example of a general **voxel-world object**: something that
has one grid origin, is larger than one voxel, and is rendered separately from the
voxel meshes. The same system can later represent a two-block bed, a chest, a door,
or a fence.

## Proposed design

The voxel data should continue to describe terrain and cube blocks. A 3D model is
an entity placed in the voxel world, not another kind of terrain to polygonize.
Its visual mesh is independent from its gameplay footprint.

### Data model

Add a model definition, model instance, and occupancy index rather than putting
all model information directly in `VoxelType`.

```rust
struct ModelDefinition {
    scene: Handle<Scene>,
    footprint: Vec<OccupiedVoxel>,
    placement: PlacementRules,
}

struct ModelInstance {
    kind: ModelKind,
    origin: WorldCoord,
    rotation: Rotation,
    seed: u64,
}

struct OccupiedVoxel {
    offset: IVec3,
    collision: bool,
    interaction: bool,
}
```

`ModelDefinition` describes the shared asset and its gameplay bounds.
`ModelInstance` describes one placement and is the data that must survive a save.
The exact types and field names can change, but these responsibilities should
remain separate.

Maintain a sparse occupancy index at runtime:

```text
world coordinate -> model instance id
```

The index is derived from all model instances and rebuilt after loading or chunk
generation. It is not necessary to save every derived entry.

## Specific design choices

1. **Do not encode an origin, direction, or parent pointer in `VoxelTypeItem`.**
   `VoxelTypeItem` is currently a convenient unpacked form of the compact,
   serializable `VoxelType`. A model origin could be added as another category,
   but direction/pointer blocks would still duplicate a world object across the
   dense voxel array. A 13-bit model payload would also become a fragile limit on
   model kinds or instance identifiers. Keep `VoxelType` for the information that
   every voxel carries, and store model-specific data sparsely.

2. **Do not use invisible direction blocks.**
   A direction chain works for a toy tree, but it becomes complicated when an
   object is more than a straight line, overlaps chunk borders, rotates, or has
   branches. It would also force every consumer of voxel data to understand and
   resolve model topology. A reverse index from every occupied coordinate to the
   same instance is explicit and can be queried directly.

3. **Keep one authoritative instance for the whole object.**
   Every occupied cell refers to the same instance. Breaking any part of the
   tree removes one `ModelInstance` and rebuilds/removes all of its occupancy.
   The footprint always reserves its cells against voxel placement, regardless
   of the cell's collision or interaction flags. Voxel edits must therefore
   reject a cell occupied by a model so blocks cannot be placed inside it and
   the object cannot be partly overwritten.

4. **Separate rendering, interaction, and collision.**
   A GLB's visible triangles do not have to define its solid gameplay volume.
   Every entry in `footprint` reserves a voxel. `collision` decides whether that
   reserved voxel blocks movement, while `interaction` decides whether a coarse
   raycast may select the object through that cell. For `tree.glb`, the origin
   and, if desired, the three cells above it can have `collision: true`; canopy
   cells can instead reserve space and be targetable without blocking the
   player. The definition can later use one or more AABBs, capsules, or other
   simple shapes for closer collision.

5. **Normalize asset pivots and dimensions.**
   Decide once how a model is anchored: the pivot must be at the center or corner
   of its origin grid cell, the Y axis must mean up, and `1.0` must correspond to
   a predictable number of world units. Inspect the Kenney models rather than
   assuming they share the same scale or pivot. Store a transform in the
   definition when an asset needs an offset, scale, or rotation.

6. **Treat orientation and variation as instance data.**
   Store a small deterministic seed and a supported orientation. This allows
   several tree models or rotations while preserving identical results in
   multiplayer, saves, and regeneration. Restrict orientation to the rotations
   that the footprint and placement rules support.

7. **Give each object one owning chunk.**
   The chunk containing the origin owns the serialized instance. Occupancy may
   extend into neighboring chunks, but those chunks must never save a second
   copy. Object footprints should initially be limited to the current chunk plus
   its immediately adjacent chunks, matching the existing structure-generation
   boundary assumptions.

8. **Load object data with the owning chunk, not with the visual entity.**
   Keep model instances in chunk save data and recreate ECS scene entities after
   a chunk is streamed in. Index instances from neighboring loaded chunks too,
   because a footprint can cross a boundary. If the owner unloads while another
   part of the footprint is still visible, keep one scene alive until no chunk
   affected by the instance remains loaded. The scene entity is disposable; the
   origin and instance data are persistent.

9. **Exclude model cells from terrain and voxel meshing.**
   A tree model should not produce cube faces or marching-terrain triangles.
   Conversely, editing terrain beneath a tree does not require rebuilding the
   GLB scene. Reservation is handled by the sparse occupancy index; chunk remesh
   data remains based on `VoxelType` alone.

10. **Make placement and support rules explicit.**
    A tree must have suitable ground below it, sufficient empty space for its
    footprint, and no conflict with another model. Decide how the world reacts
    when support disappears. For chapter 22, a simple valid choice is to leave a
    floating stump/tree until it is removed; gravity for arbitrary models can be
    added later.

11. **Unify voxel and model raycasting at the interaction boundary.**
    Extend the current raycast result from `VoxelHit` to a target such as:

    ```rust
    enum WorldHit {
        Voxel(VoxelHit),
        Model {
            instance: ModelInstanceId,
            point: Vec3,
            normal: Vec3,
        },
    }
    ```

    Use the existing grid DDA as the broad phase. At each visited cell, query the
    voxel and occupancy index. Check the occupancy entry's interaction flag
    rather than treating every reserved cell as a raycast hit. For the MVP, an
    interactive occupied volume can supply a target and face direction; this is
    intentionally an approximation of the visible mesh.

12. **Add precise model raycasting only if the approximation is visible.**
    If clicking through leaves or between branches feels wrong, build a ray
    intersection shape from a model definition once. Check nearby model AABBs
    first, then intersect the ray with that model's simple collider or cached
    CPU-accessible triangles. Return the closest result among the voxel hit and
    model hit. Do not iterate every mesh triangle in every loaded chunk for every
    frame; this path is only needed when processing an interaction ray.

13. **Reuse one GLB asset for every instance.**
    Loading a GLB should not duplicate its mesh and materials per tree. Load the
    GLB scene handle once and spawn scene roots that refer to it. Do not combine
    model rendering into the current chunk atlas because the materials, hierarchy,
    and vertex attributes of a GLB have different requirements.

14. **Keep the save format versionable.**
    Persist a model kind identifier and only the instance-specific values, not
    asset handles, entities, cached collider meshes, or the derived occupancy
    index. Store a stable registry identifier or discriminant for each
    `ModelKind`, and consider how old worlds behave when a model is added or
    renamed.

15. **Keep the Kenney attribution and license information with the assets.**
    The project already contains the assets, but retain the source, license, and
    package version in the repository so their origin is clear and the assets can
    be replaced later.

## Performance implications

- **Voxel storage remains fixed and compact.** There is no need to increase the
  dense per-voxel representation. A chunk has `32 * 64 * 32` voxels, so keeping
  `VoxelType` at two bytes is still important.
- **Object storage should be sparse.** A few tree instances per chunk add much
  less memory than storing complete instance data in every occupied voxel.
- **Occupancy lookups should stay constant time.** The interaction and physics
  loops already traverse a bounded number of world coordinates. A
  `HashMap<WorldCoord, ...>` (or a per-chunk sparse index) keeps the model lookup
  close to the existing voxel lookup cost.
- **Chunk remeshing should not include GLB geometry.** It prevents large,
  unrelated model meshes from being rebuilt when a nearby cube changes.
- **GLB scenes cost entities and draw calls.** Shared asset handles reduce
  GPU-memory duplication, but a scene may still contain several entities and
  materials. Start with a low-poly tree and ordinary scene roots. If profiling
  shows a problem, batch static trees per chunk, use automatic/explicit GPU
  instancing, and add distance-based visibility or LOD.
- **Physics should use proxies, not visual triangles.** Tree movement collision
  can usually be a trunk AABB or capsule. Triangle-accurate collision would be
  much more expensive and is unnecessary for the first version.
- **Precise picking is bounded work.** Test only the handful of model candidates
  encountered by the DDA ray. Cached simple shapes are enough initially; triangle
  intersection should be the opt-in fallback for models where coarse occupancy
  is noticeably wrong.
- **Saving is small.** Save an origin, kind, rotation, and seed per tree. Rebuild
  loaded scenes and occupancy rather than serializing ECS data or GPU assets.

## Implementation plan

### 1. Inspect and register the tree assets

1. Choose one or a small number of tree GLBs from `assets/kenney-survival-kit`.
2. Load a sample scene in an empty Bevy scene and inspect its pivot, dimensions,
   materials, and node hierarchy.
3. Define the transform that maps the asset into world coordinates.
4. Create a `ModelKind` registry with one or more tree definitions and explicit
   footprint/collision data.

### 2. Introduce model-instance data

1. Add serializable `ModelKind` and `ModelInstance` types.
2. Store model instances in chunk save data, owned by the chunk containing the
   instance origin.
3. Add loading and saving tests that confirm an old voxel chunk still loads and
   that a model survives a save/load cycle.

### 3. Build the derived occupancy index

1. Expand each instance's rotated footprint into world coordinates.
2. Store a reference from occupied coordinates to the instance.
3. Rebuild the index after chunk data is loaded or generated.
4. Add checks for overlap with voxels, other models, and world boundaries.
5. Unit-test offsets for rotations and footprints crossing a chunk border.

### 4. Spawn and despawn model scenes

1. Load and cache each GLB scene through `AssetServer`.
2. Spawn a `SceneRoot` for every loaded model instance, applying its origin and
   normalized asset transform.
3. Relate scene lifetime to loaded chunks, while keeping ownership data in the
   chunk rather than in the ECS scene.
4. On placement, removal, load, or unload, update the instance store, occupancy
   index, and scene entity together so they cannot drift apart.

### 5. Replace voxel tree generation

1. Change `GenerateStructures` to produce tree model placements instead of
   applying the voxel `tree.json` structure.
2. Keep origin selection deterministic and re-use the existing ground check.
3. Validate the full tree footprint before placing it.
4. Place instances during generation and persist them with the owning chunk.

### 6. Integrate collision

1. Make movement collision query the voxel world and the model occupancy index.
2. Start with the trunk footprint as a blocking volume and leave the canopy
   interaction-only, unless coarse full-tree collision is preferable.
3. Add tests for entering and leaving a model's blocking cells and for chunk
   boundaries.

### 7. Integrate interaction and raycasting

1. Add a combined world hit type that can identify either a voxel or a model
   instance.
2. Extend the existing DDA to inspect the occupancy index.
3. Resolve an occupied-cell hit back to the model origin/instance.
4. Draw a useful selection highlight for a model, initially using its occupied
   cell or coarse AABB.
5. Make a break action remove the complete model instance.
6. Reject block placement inside model occupancy and define which face is used
   when placing adjacent to a model hit.

### 8. Add optional precise picking

1. Test gameplay with coarse occupancy selection.
2. If needed, add one cached ray shape per model kind: simple colliders first,
   CPU triangle data only as a last resort.
3. Compare precise model-hit distance with the closest voxel hit.
4. Use a normal from the hit for placement guidance and retain a cell fallback
   when an exact shape is unavailable.

### 9. Validate the complete chapter

1. Verify trees appear after fresh generation and after loading an existing
   world.
2. Verify chunk unload/reload does not duplicate or lose model scenes.
3. Test trees that cross chunk borders, including breaking either part.
4. Test ray selection, movement collision, block placement, and terrain editing
   around a tree.
5. Profile a dense generated area and record entity count, draw calls, frame
   time, scene memory, and chunk load time before considering batching or LOD.

## Future multi-block objects

Once this system works for trees, a bed is another `ModelKind` with a different
footprint and interaction rule. Its footprint can mark all occupied cells as
solid or interaction targets while the bed itself remains one saved instance.
A directional bed only needs a supported rotation and that rotation's transformed
footprint; it does not need a chain of hidden blocks that point toward a root.
