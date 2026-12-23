# Phase'd chunk generation

Before we can start adding structures like trees, we need to make sure that the chunk generation is robust enough to handle them.
Namely, whenever we generate a structure at a chunk border, part of it ends up in the neighbouring chunk, which might not exist yet.
And when that neighbour is generated later, it must not overwrite the part of the tree that's already there.

In the previous chapter I briefly mentioned the idea of generating chunks in _phases_.
In this chapter we'll take the first step, without adding anything new to the world yet: we'll split the generation of a chunk into a height phase and a mesh phase.
Later chapters add phases in between, for ores, caves, structures and lighting.

## Why phases?

Until now, a chunk was generated when it was spawned, and meshed whenever it was marked dirty.
When a chunk at the edge of the loaded area was meshed, its outer neighbour didn't exist yet, so we drew all faces on that side.
Then, when the neighbour appeared, we had to remesh the first chunk.
That works, but it's wasteful, and it gets worse once chunks depend on each other in more ways.

The idea of phases is that every chunk goes through the same steps, in order, and a chunk only starts a step once everything it depends on is ready.

- _Height_: fill the chunk with terrain from the noise.
  This only reads and writes the chunk itself, so it can always run.
- _Mesh_: build the mesh.
  This reads the voxels of the neighbouring chunks at the borders, so it waits until all neighbours have finished their height phase.
- _Done_: the chunk is complete.

Store the current phase in the `ChunkData`, as a `ChunkGenerationPhase` enum.
Derive `PartialOrd` and `Ord` for it, so we can ask whether a chunk has at least reached some phase, and give it a `next` function.

Each phase also declares which neighbours it needs, as a `NeighborRequirement`: a radius (0 for only the chunk itself) and whether diagonal neighbours count.
The height phase needs nothing.
For the mesh phase, strictly speaking only the four direct neighbours matter, but I already require all eight, because structures will soon reach into diagonal chunks.
A `neighbors_ready_for(coord, phase)` function on the world then checks that every chunk in the requirement exists and has reached `phase`.

Voxel interaction should also respect the phases.
A chunk that hasn't finished its height phase doesn't have meaningful voxels yet, so `get_voxel` returns `None` for it.

## Running phases as tasks

In chapter 8, we built meshes in background tasks.
Now every phase runs as a task, so generalize the `MeshTask` component into a `ChunkGenerationTask`.
The task returns a `ChunkGenerationResult` enum, with a variant for each kind of result: new voxel data, or a mesh.
Each chunk has at most one task at a time.

The height task works on a copy of the chunk data, because it can't write into the world.
I box the copy (`Box<ChunkData>`), since a chunk of $32 \times 64 \times 32$ voxels is too big to move around on the stack comfortably.
When it finishes, the poll system puts the new voxels into the world and advances the chunk's phase.
When a mesh task finishes, we insert or replace the mesh like before, and advance the phase to `Done`.

What happens when a chunk is despawned while its task is running?
The task lives in a component, so despawning the entity drops it, and [dropping a Bevy `Task` cancels it](https://docs.rs/bevy/latest/bevy/tasks/struct.Task.html).
The chunk's data stays in the world, with the phase it last completed.
When the chunk is spawned again, it simply continues from that phase.

## When to check a chunk

How do we know when a chunk can start its next phase?
We could check every chunk every frame, but that's a lot of work for chunks that are just waiting.
A chunk can only make progress when its own data or that of a neighbour changes, so that's when we check.

Add a `NeedsGenerationCheck` marker, again in a sparse set.
A system queries chunks `With<NeedsGenerationCheck>` and `Without<ChunkGenerationTask>`, removes the marker, and starts a task if the chunk's neighbours are ready for its current phase.
If they're not ready, the chunk does nothing until it's marked again.

This is where we finally use the entity events I mentioned in chapter 8.
Define a `ChunkDataChanged` [entity event](https://docs.rs/bevy/latest/bevy/ecs/event/trait.EntityEvent.html), and an observer that inserts `NeedsGenerationCheck` on the chunk.
The observer also ignores events for entities that have since been despawned or replaced, because the event may arrive a little later.
Trigger the event:

- When a chunk is spawned.
- When a chunk finishes a phase: for the chunk itself, and for all eight neighbours, since they may now have everything they need.
- When a voxel is edited: for its chunk and, on a border, the adjacent chunk, just like we marked chunks for remeshing before.

An edit during a running task works out nicely: the marker is added, but the chunk is skipped while its task exists.
Once the task finishes, the marker is still there, and the chunk is checked again.
A chunk that is `Done` and gets checked simply builds a new mesh, and stays `Done`.

Chain the systems in `Update`: spawn, retire and despawn chunks, poll finished tasks, and start new tasks.
`NeedsRemesh` and the old meshing systems are no longer needed.

## The load radius

There's one consequence of the neighbour requirements.
A chunk at the very edge of the loaded area never gets all its neighbours, so it never gets a mesh.
To keep the visible area the same size, we load extra chunks around it.

How many?
That's the sum of the radii of all phases' neighbour requirements: the mesh phase needs one ring, so we need one extra ring.
Every phase we add later that looks at its neighbours adds another ring, because its neighbours must have completed the previous phase, whose neighbours must have completed the phase before that, and so on.
I compute this padding with a `total_padding` function on the phase, and add it to the load radius.
It might be better to use a separate radius for each phase, but I feel that might become cumbersome when there are many phases.
Follow whichever approach you think is best.

## Checking the results

Use the editor to inspect the chunks around the player.
I colour each chunk border in the chunk-border gizmo by the chunk's phase, and draw the visible radius (the load radius minus the padding) as a third circle in the spawn-radius gizmo.
The chunks inside the visible radius should have meshes, while the outer ring waits for neighbours that will never come.
As the player moves, the meshed area should follow without gaps or duplicate border faces.

You might also want to add a visualization to the telemetry dashboard that shows how many chunks are in each phase.
I eventually did, in chapter 19: a counter per phase, which the dashboard shows as bars.
