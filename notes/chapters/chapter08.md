# Chapter 8: breaking and placing blocks (coding log)

Brief record of what was built and why, in order. Input for writing mode; not the chapter text.

- `set_voxel` is one function for all chapters. `notify_chunk` marks a loaded chunk with `NeedsRemesh`, and
  `notify_chunks_bordering` picks the neighbours; `spawn_chunk` uses `notify_chunk` too (retroactive, task
  `fewer-cfg-gates`). Chapter 13 only replaces what `notify_chunk` does.
- The player input no longer changes `VoxelWorld`: it finds the target and sends a `BlockEdit` message, which
  `apply_block_edits` handles in the same frame (retroactive, task `less-coupling`). One enum, so the order of edits is
  kept. The world decides whether an edit is possible.
- `ChunkSystems::Edit` is a public system set, so the input can run before the edit without knowing the system's name.
- `TargetFinder` (`player/target.rs`) is a custom system parameter that finds what the player looks at. The outline and
  the breaking and placing both use it, so they can't disagree (retroactive, task `player-input-dedup`). Chapters 19
  (explicit air) and 22 (mesh structures) only change `find`, and the systems have one version.
