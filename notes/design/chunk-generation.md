# Chunk generation pipeline (ch13+)

- `chunk/phase.rs`: `ChunkGenerationPhase` Height → Ores → Caves → Structures → Lighting (ch23) → Mesh → Done.
  `next()` has separate copies per chapter range (until15 / only16 / since17..until22 / since23).
- Each phase has a `NeighborRequirement` (`NONE` or `SQUARE_1`): a chunk may only run the phase once its neighbors in
  that area have reached it, because the phase reads or writes across chunk borders (structures, lighting, meshing).
- Driven by the `NeedsGenerationCheck` marker (re-evaluate this chunk), the `ChunkGenerationTask` component (the async
  task of the running phase) and the `ChunkDataChanged` entity event.
- Chunks are spawned within a circular radius around the player and retired outside it (ch10, refined later).

(Expand: why phases instead of one task, how retire interacts with running tasks, performance numbers.)
