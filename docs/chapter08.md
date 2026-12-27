# Breaking and placing blocks

What's a voxel game without breaking and placing blocks?
In this chapter, we'll find out which voxel the player is looking at, highlight it, and break or place a block with the mouse.
Changing a voxel means the chunk's mesh is out of date, so we also need a way to rebuild meshes while the game is running.
That turns out to be the bigger part of this chapter.

## Raycasting

To break or place a block, we first need to know which voxel the player is looking at.
We could use a physics raycast, but that would be overkill.
Voxels are arranged on a regular grid, so we can walk through that grid directly, one voxel at a time, until we hit something solid.
This is a well-known algorithm, often called _DDA_ (digital differential analyser), or _voxel traversal_ after the paper [A Fast Voxel Traversal Algorithm for Ray Tracing](http://www.cse.yorku.ca/~amana/research/grid.pdf) by Amanatides and Woo.

The idea is this.
A ray passes through a sequence of voxels, and it leaves a voxel through one of its faces: the one whose boundary the ray reaches first.
If we know, for each axis, how far along the ray the next boundary on that axis is, we just step along whichever axis is closest, and repeat.

Create a function `find_voxel` that takes a ray origin, a direction, a maximum distance, and some way to check whether a voxel is solid.
I pass a closure `impl Fn(WorldCoord) -> bool`, so the raycast doesn't depend on the `VoxelWorld` itself.
It returns an optional hit: a `VoxelHit` with the coordinate of the voxel, and the face through which the ray entered it.

1. Start at the voxel containing the origin, by flooring each coordinate of its position.
2. For each axis, determine the step direction: the sign of the ray's direction on that axis, $+1$ or $-1$.
3. For each axis, determine how far along the ray we need to travel to cross one whole voxel on that axis: $|1 / d|$, where $d$ is the ray's component on that axis.
4. For each axis, determine the distance along the ray to the _first_ boundary.
   When moving in the positive direction, that's the distance to the ceiling of the coordinate, otherwise to its floor, divided by the ray's component.
5. Loop: pick the axis with the smallest distance to its next boundary, step the voxel coordinate along that axis, and add the step size of step 3 to that axis's distance.
   If the distance travelled exceeds the maximum distance, there is no hit.
   Otherwise, if the new voxel is solid, we've found it.

The axis of the final step tells us the face we entered through.
Careful with the sign: if we stepped in the $+x$ direction, we entered the voxel through its _left_ face, not its right.

When the ray has a zero component on an axis, $1 / d$ is a division by zero.
Treat both distances of that axis as infinity, so the traversal never picks that axis.

> Floating-point rounding means a ray that exactly hits an edge or corner could go either way.
> That's fine: either voxel is a reasonable answer.

### Highlighting the voxel

The player looks through the camera, so use the camera's `GlobalTransform` for the ray: `translation()` as the origin and `forward()` as the direction.
We need the _global_ transform, because the camera's own `Transform` is relative to the player.
I use a maximum interaction distance of $5$ blocks.

For visual feedback, run the raycast every frame and draw the four edges of the hit face with white gizmo lines.
We already have a function that gives the four vertices of a quad in some direction, from the mesh builder, so we can reuse it to find the corners of the face.

Breaking and placing blocks needs exactly the same raycast, so let's put it in one place.
Bevy lets us make our own _system parameter_: a struct that derives [`SystemParam`](https://docs.rs/bevy/latest/bevy/ecs/system/trait.SystemParam.html), whose fields are system parameters themselves.

```rust
#[derive(SystemParam)]
struct TargetFinder<'w, 's> {
    world: Res<'w, VoxelWorld>,
    camera: Single<'w, 's, &'static GlobalTransform, With<PlayerCamera>>,
}
```

Give it a `find` function that runs the raycast and returns the optional hit.
Every system that needs to know what the player is looking at can then take a `TargetFinder` as an argument.

### Breaking and placing

For interaction, respond to a newly pressed mouse button with `just_pressed`, so holding the button doesn't break a block every frame.
Left click breaks the hit voxel by replacing it with air.
Right click places dirt in the voxel next to the hit face: the hit coordinate plus the hit direction.

The player code doesn't need to know how the world stores its voxels, so this system doesn't change the world itself.
Instead, it sends a [_message_](https://docs.rs/bevy/latest/bevy/ecs/message/index.html): a value that one system writes, and other systems read.
Create a `BlockEdit` enum that derives `Message`, with a `Break(WorldCoord)` and a `Place(WorldCoord, VoxelType)` variant, and register it with `add_message::<BlockEdit>()`.
The player's system sends it with a `MessageWriter<BlockEdit>`, and a new system next to the `VoxelWorld` reads it with a `MessageReader<BlockEdit>` and applies the edits.
Only apply an edit if its voxel is inside the world.

We want an edit to be applied in the same frame, so the player's system has to run before the one that applies the edits.
To order them without knowing each other's systems, we can use a [_system set_](https://docs.rs/bevy/latest/bevy/ecs/schedule/trait.SystemSet.html): a label for a group of systems.
Create a `ChunkSystems` enum that derives `SystemSet` (and `Clone`, `Debug`, `PartialEq`, `Eq` and `Hash`, which it requires), for now with only an `Edit` variant; later chapters add more.
Add the world's system with `.in_set(ChunkSystems::Edit)`, the player's system with `.before(ChunkSystems::Edit)`, and draw the highlight `.after` it.

Run the player's system under the same `is_focused` run condition as player input, so clicks intended for egui don't edit the world.

> You might also want to prevent placing a block inside the player.
> I haven't bothered yet, so watch where you click.

## Refactoring chunks

To edit the world, add a `set_voxel(WorldCoord, VoxelType)` function to `VoxelWorld`, the counterpart of `get_voxel`.
The system that applies the `BlockEdit`s calls it.
Changing the voxel data is easy, but then the chunk's mesh needs to be rebuilt.

Until now, a chunk's mesh was created once, in the same loop that spawned its entity, and the world had no idea which entity belonged to which chunk.
That makes it awkward to find and update the right mesh after an edit.
Instead, give each chunk an ECS entity with a new `Chunk` component that holds its coordinate, and store the entity, together with the coordinate, in the corresponding `ChunkData`.
The world can then update the voxel data and immediately find the right entity.
I make the entity an `Option`, because later chapters keep chunk data around for chunks that have no entity (yet).

The spawn function now only creates the chunk entities and their data.
It no longer builds meshes; instead it marks every chunk as needing one, and a separate system builds all meshes later.
By then all chunks exist, so the neighbour lookups at the borders see the complete world.

### Re-meshing dirty chunks

Add a `NeedsRemesh` marker component, to identify chunk entities whose mesh is out of date.
Whenever a voxel changes, insert it on that chunk's entity.

Does an edit only affect its own chunk?
No: if the voxel lies on the left, right, front, or back edge of its chunk, it can hide or reveal a face of the neighbouring chunk.
So in that case, also mark the corresponding neighbour.
There's no need to look above or below, because our chunks extend through the full height of the world.

The same goes for spawning a chunk.
A new chunk is dirty, of course, but its neighbours may also need a new mesh, because the faces at their shared border were drawn while the new chunk didn't exist yet.

`NeedsRemesh` is frequently added and removed, which has a cost; more on that at the end of this chapter.
Configure it to use sparse-set storage: `#[component(storage = "SparseSet")]`.

You might wonder why we don't just use Bevy's change detection, with a `Changed<Chunk>` filter.
The voxel data isn't in the `Chunk` component, it's in the `VoxelWorld` resource.
And as we just saw, a chunk's mesh also depends on its neighbours, which may change without the chunk itself changing.

## Meshing off the main thread

Building a mesh takes some time, and our chunks are about to get a lot bigger.
We don't want the game to stutter every time the player breaks a block, so let's build meshes on another thread.
Bevy has an [`AsyncComputeTaskPool`](https://docs.rs/bevy/latest/bevy/tasks/struct.AsyncComputeTaskPool.html) for exactly this kind of work: tasks that take longer than a frame.

There is a problem though.
A task runs at the same time as the game, so it cannot borrow the `VoxelWorld`: the main thread may change it in the meantime, and Rust (rightly) won't allow that.
We could copy the chunk and its neighbours into the task, but that's a lot of copying.

Instead, store the chunk data in the world as `Arc<ChunkData>`.
An [`Arc`](https://doc.rust-lang.org/std/sync/struct.Arc.html) is a reference-counted pointer that can be shared between threads.
A task clones the `Arc`s of the chunk and its neighbours, which only copies the pointers, and gets a consistent snapshot of the data it needs.

But how do we then edit a chunk?
With [`Arc::make_mut`](https://doc.rust-lang.org/std/sync/struct.Arc.html#method.make_mut).
If nobody else holds a reference, it simply gives us mutable access.
If a mesh task still holds one, it first makes a copy for us, so the task keeps reading its old snapshot.
That's exactly what we want, and we only pay for a copy when it's actually needed.

The mesh function itself now takes the chunk and its neighbours, instead of the whole world.
I made a `ChunkNeighbors` struct that holds an `Option<Arc<ChunkData>>` for each neighbour, and implemented `Index<CompassQuadrant>` for it, so the face-visibility check looks almost the same as before.

### Mesh tasks

Add a `MeshTask(Task<Mesh>)` component, to track chunks that are currently being meshed.
Then add two systems to `PostUpdate`, so they run after the systems that edit the world in `Update`:

- `remesh_chunks` queries chunk entities `With<NeedsRemesh>` but `Without<MeshTask>`, so a chunk never has two mesh tasks at once.
  For each one, it gathers the `Arc`s of the chunk and its four horizontal neighbours, and a clone of the atlas layout.
  It spawns a task on the async compute pool that builds the mesh from only these inputs.
  It then removes `NeedsRemesh` and inserts the `MeshTask`.
- `poll_mesh_tasks` checks every task, without waiting for it to finish: `block_on(future::poll_once(&mut task.0))` returns `None` while the task is still running.
  When it's done, insert the mesh as a `Mesh3d` if the chunk didn't have a mesh yet.
  Otherwise, replace the mesh asset behind the existing handle with `meshes.insert`, so we don't leak the old mesh.
  Then remove the `MeshTask`.

Chain them, polling first.
That way, a chunk whose task just finished can immediately get a new task in the same frame, if it was marked dirty again in the meantime.

What happens if the player edits a chunk while its mesh is being built?
The edit inserts `NeedsRemesh` again.
The running task is left alone, and when it finishes its (now outdated) mesh is shown.
The chunk is still dirty though, so in the same frame it gets a new task with the latest data.
This can briefly show an out-of-date mesh, but we never lose an edit, and never run two tasks for the same chunk.

> A mesh task holds `Arc`s to its chunk and neighbours.
> If you make an edit during that time, `make_mut` copies the chunk once.
> With a few dozen tiny chunks, that's nothing to worry about.

## An alternative: entity events

It is worth understanding what happens when we add and remove `NeedsRemesh`.
Bevy normally stores components in tables, one table per _archetype_: the exact set of components an entity has.
Adding or removing a component changes the entity's archetype, so Bevy has to move all its components to another table.
This makes queries fast, because all matching entities are packed together, but frequent structural changes cost something.

By storing `NeedsRemesh` in a sparse set instead, it doesn't count towards the table archetype, and the chunk's other components stay where they are.
Sparse-set components are a little slower to query, which is fine for a marker that only a few chunks have at any time.

Another design is to send an event identifying the chunk that needs a new mesh, and let a system handle those requests.
That avoids changing the chunk entity just to record that work is pending.
But the handler still needs to deal with duplicate requests, requests for chunks that no longer exist, and chunks that are already being meshed.
And it needs to remember a request that arrives while a task is running.

Neither approach is automatically faster.
For now, the sparse-set marker is simple, and makes it easy to see in the inspector which chunks are waiting.
We'll revisit this in chapter 13, when chunks go through several generation phases.
