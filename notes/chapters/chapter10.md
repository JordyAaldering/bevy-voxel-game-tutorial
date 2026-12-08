# Chapter 10: infinite world (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- The despawn radius now has the spawn radius's rounded-square shape (half a chunk larger) instead of a circle
  (`voxel_world/load_radius.rs`, no gate; fixed retroactively during the module-split task). The circle cut off the
  square's corners, so corner chunks were spawned and despawned every frame (and, from chapter 14, saved).
