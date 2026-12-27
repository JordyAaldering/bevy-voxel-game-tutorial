# Chapter 19: smooth terrain (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- The packed `VoxelType`, `VoxelTypeItem` and the bit masks moved from the chapter files (ch19–24) and the structure
  editor to `voxel_type.rs` (retroactive, task `shared-voxel-type`). The chapter file keeps what readers change: the
  lists of block and terrain types.
- The `voxel_ids!` macro generates `ALL` and `TryFrom<u16>` from those lists, so adding a block takes one line there
  (plus one in the editor's list and an entry in `voxels.json`).
- Tests in `voxel_type.rs` pin the ids, the save formats and the error messages, and compare the lists with
  `voxels.json`.
- The terrain mesh and its tests are in `chunk/terrain_mesh.rs` instead of between the older code of `chunk.rs`
  (retroactive, task `fewer-cfg-gates`).
- A block or terrain mesh without vertices is not shown: `show_mesh` leaves out or removes the `Mesh3d` of that entity.
  Most chunks have no blocks, and Bevy warned about every empty mesh (task `warnings-and-tests`). A
  new mesh is inserted together with its material, because Bevy forgets the material when it removes the mesh.
- The empty world for the structure editor moved to ch21, where the text introduces it, and the lookup of icons to ch20.
