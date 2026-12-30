# Mesh structures (ch22)

Reader-facing explanation: `docs/chapter22.md`. This note keeps the decisions behind it.

- Defined in `assets/meshes.toml` (oak, spruce). Rotation is `random` (any yaw) or `fixed` (multiples of 90°).
  A randomly rotated footprint cannot rotate with the model, so it may only contain voxels straight above/below the
  origin (`debug_assert` on load).
- Variant and random yaw come from a hash of the world seed and the origin, not an RNG, so regeneration is stable.
- A 4th `VoxelType` category, Occupied (`0b011`), stores an `OriginOffset` (4 bits per axis) back to the origin voxel.
  Collision, placement checks and breaking all work through the voxels; the model is only visual.
- `MeshInstance`s are saved in the owning chunk's `ChunkData.meshes`. `sync_mesh_scenes` spawns scenes under a
  `MeshStructureGroup` child of each chunk.
- Picking: `MeshPicker` (`MeshRayCast`) runs before the voxel DDA; the voxel ray then only searches up to the distance
  of the mesh hit, so the closest of the two wins. `InventoryItem` (Voxel | Mesh) replaced `VoxelTypeItem` in the
  inventory.
- Files: `mesh_structure.rs` holds the data, the `VoxelWorld` API (`place_mesh`/`remove_mesh`) and the two markers
  that connect the parts; `mesh_structure/scenes.rs` is `MeshStructurePlugin` (`load_mesh_assets`,
  `sync_mesh_scenes`), which reacts to `NeedsMeshSync` and tags scenes with `PlacedMesh`. In chapter 24 the sun-shadow plugin recognizes that marker and adds its sun layer directly to current and asynchronously spawned `Mesh3d` descendants;
  `mesh_structure/picker.rs` holds `MeshPicker`/`WorldHit`, which read `PlacedMesh`; tests in `mesh_structure/tests.rs`.
