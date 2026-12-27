# Chapter 13: phased chunk generation (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `start_`/`poll_chunk_generation_tasks` are one function each for all chapters (retroactive, task `fewer-cfg-gates`).
  `ChunkGenerationResult::Data` therefore has the phase from this chapter on, not from ch16.
- The generation systems are in `ChunkSystems::Generate`, after `Load`; from ch19 the empty world of the structure editor
  uses the same registration and only loads chunks differently (retroactive, task `less-coupling`).
- `Chunk` requires `InheritedVisibility`, instead of naming it in each spawn call (retroactive, task
  `bevy-features-cleanup`).
- `GameState::WorldGeneration` (retroactive, task `game-state`): the world loads around the spawn point, and the player
  spawns when the 5 by 5 chunks around it have a mesh. In ch10-12 this isn't needed: the voxels are generated in the same
  frame as the chunk. The wait also ends when no chunk has work left.
- The game tab shows "Generating world..." during `WorldGeneration` (retroactive, task `decisions`). It is an egui label in
  the tab, not Bevy UI, because there is no player camera yet that could draw it.
