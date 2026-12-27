# Chapter 22: mesh structures (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- The structure editor saves each position of explicit air once, also when there are no solid voxels. Before, it wrote all
  explicit air again for every solid voxel, so `house.json` had 4784 voxels instead of 149 (task `decisions`).
