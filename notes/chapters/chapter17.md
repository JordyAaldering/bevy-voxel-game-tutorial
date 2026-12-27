# Chapter 17: biomes, caves and ores (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `sample_noise` makes the noise maps of the ore and cave phases; ch18 replaces it with `request_noise` and
  `finish_noise` for the GPU (retroactive, task `fewer-cfg-gates`).
- Biomes and ores use the name `TerrainType`, an alias of `VoxelType` until ch19 makes it a separate type.
- The 3D noise starts here: `noise/opensimplex2s_3d.rs`, `noise3` of Voronoi, `sample3` and `area3`. Until ch16 nothing
  used it (retroactive, task `warnings-and-tests`).
