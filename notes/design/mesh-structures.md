# Mesh structures (ch22)

Reader-facing explanation: `docs/chapter22.md`. This note keeps the decisions behind it.

- Defined in `assets/meshes.json` (oak, spruce). Rotation is `random` (any yaw) or `fixed` (multiples of 90°).
  A randomly rotated footprint cannot rotate with the model, so it may only contain voxels straight above/below the
  origin (`debug_assert` on load).
- Variant and random yaw come from a hash of the world seed and the origin, not an RNG, so regeneration is stable.
- A 4th `VoxelType` category, Occupied (`0b011`), stores an `OriginOffset` (4 bits per axis) back to the origin voxel.
  Collision, placement checks and breaking all work through the voxels; the model is only visual.
- `MeshInstance`s are saved in the owning chunk's `ChunkData.meshes`. `sync_mesh_scenes` spawns scenes under a
  `MeshStructureGroup` child of each chunk.
- Picking: `MeshPicker` (`MeshRayCast`) runs before the voxel DDA. `InventoryItem` (Voxel | Mesh) replaced
  `VoxelTypeItem` in the inventory.
