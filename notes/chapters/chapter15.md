# Chapter 15: a texture per block (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `build_voxel_atlas` uses two helpers that all chapters share: `resolve_faces` and `pack_images` (retroactive, task
  `fewer-cfg-gates`). `build_mesh` takes the variant seed from `ChunkData::coord` instead of a parameter.
