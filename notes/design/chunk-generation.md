# Chunk generation pipeline (ch13+)

- `chunk/phase.rs`: `ChunkGenerationPhase` Height → Ores (ch17) → Caves (ch17) → Structures (ch16) →
  Lighting (ch23) → Mesh → Done.
  `next()` has separate copies per chapter range (until15 / only16 / since17..until22 / since23).
- Each phase has a `NeighborRequirement` (`NONE` or `SQUARE_1`): a chunk may only run the phase once its neighbors in
  that area have reached it, because the phase reads or writes across chunk borders (structures, lighting, meshing).
- Driven by the `NeedsGenerationCheck` marker (re-evaluate this chunk), the `ChunkGenerationTask` component (the async
  task of the running phase) and the `ChunkDataChanged` entity event.
- Chunks are spawned inside a rounded square around the `ChunkLoadCentre` (ch10), and retired half a chunk further out.
  From ch13 the radius grows by `ChunkGenerationPhase::total_padding()`.

## Waiting for the first chunks (ch13+)

`finish_world_generation` runs after `ChunkSystems::Generate` while the game is in `GameState::WorldGeneration`. It starts the
game when all chunks within `READY_RADIUS` (2, so 5 by 5) of the load centre have a mesh component, because meshing is the
last phase. It also does so when no chunk has a `ChunkGenerationTask` or `NeedsGenerationCheck`: then nothing can change any
more, for example because the load radius is too small. A failed task panics, as before.

All chunks go through the phases together, so the chunks near the player finish late. In a dev build of a new world: 0.2 s
in ch13, 3 s in ch19, 6 to 8 s in ch24 (1.3 s with a save).

(Expand: why phases instead of one task, how retire interacts with running tasks, performance numbers.)
