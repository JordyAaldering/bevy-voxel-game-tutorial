# Multiple chunks

![](img/chapter05.png)

It's time to start growing the world beyond a single chunk.
In this chapter, we'll create a `VoxelWorld` resource that keeps track of all chunks in the world.
(Don't name it `World`; Bevy already uses that name.)

## Storing the world

Initially, I assumed a `HashMap` would be the best way to store chunks, but I took a moment to consider the alternatives.
Bevy provides its own [hash map implementation](https://docs.rs/bevy/latest/bevy/platform/collections/hash_map/index.html), intended for use in game engines, so I'll use that rather than importing one from the standard library.
It uses a fast, non-cryptographic hasher ([foldhash](https://docs.rs/foldhash)), which is all we need for keys like ours.

The `VoxelWorld` resource stores chunks in a map keyed by their chunk coordinates.
Each coordinate contains an x and z component.
We don't need a y coordinate because chunks extend through the entire height of the world and are only placed horizontally.
If you want, you can also let the world grow vertically; it doesn't change much.
A dedicated `ChunkCoord` struct is worthwhile here, because it avoids confusing chunk coordinates with a voxel's local `VoxelCoord` or a global world position.
The next sections build on it, so give it `i32` fields (chunks extend in the negative directions too) and derive `Hash`, `PartialEq` and `Eq` so it can be a map key.
Also implement `Display` for it, printing `(x, z)`; we'll use it for entity names and the debug window.

A chunk's coordinate is different from its position in world space.
For a chunk at coordinate $(x, z)$, its world-space origin is $(x \cdot w, 0, z \cdot w)$, where $w$ is `CHUNK_WIDTH`.
Give `ChunkCoord` a `position` function that computes this origin as a `Vec3`.

Keep in mind that, when we spawn a chunk's mesh, we put the chunk entity's `Transform` at that world-space origin: `Transform::from_translation(coord.position())`.
That means the mesh's vertices are relative to the chunk's position.
This is important: the vertex positions do not depend on the chunk's coordinate: the mesh's origin is still at $(0, 0, 0)$ locally.

## Spawning some chunks

We'll start with a fixed-size world of nine chunks, arranged in a $3 \times 3$ grid centred on the origin, from $-1$ to $1$.
When generating chunk data, vary the terrain height based on the chunk's coordinates so we can check that faces at chunk boundaries are generated correctly.
For example, use the sum of the coordinates modulo `CHUNK_HEIGHT`, but watch out for negative coordinates (`rem_euclid` helps).

Previously, we bundled chunk generation and mesh generation together.
Now, we have to separate them.
When generating a chunk's mesh, we might need to inspect a voxel in a neighbouring chunk to determine whether to generate a boundary face.
The chunk-spawning code therefore needs two loops: one to generate each chunk's voxel data and add it to `VoxelWorld`, and another to generate each mesh.
The second loop only starts once every chunk exists, so each mesh can look at all its neighbours.
Give `VoxelWorld` small `add_chunk`, `get_chunk`, and `iter` functions, so other code doesn't have to reach into the map.
Keep all chunk entities under the `VoxelWorld` parent entity.

This is where we leave the `bsn!` scene of the previous chapter behind.
The resource needs to know the parent's `Entity`, and the number of chunks will soon change while the game runs, so we spawn chunks with `Commands` in a regular `Startup` system instead.
Let the resource create the parent itself: implement [`FromWorld`](https://docs.rs/bevy/latest/bevy/ecs/world/trait.FromWorld.html) for `VoxelWorld`, spawn the parent entity (as in the previous chapter) in `from_world`, and keep that entity's ID in the resource.
`app.init_resource::<VoxelWorld>()` then creates both while the app is being built, before any system runs.
I put the resource, the material introduced below, and the debug window at the end of this chapter in a new `VoxelWorldPlugin`, which later chapters will keep extending; the spawn system remains in the crate root for now.
Attach each chunk entity to the parent by giving it a `ChildOf(world.entity)` component.
We keep the entity in the resource because later chapters spawn chunks from other systems, all of which need the same parent.

Without `bsn!`, we also lose `asset_value`.
As in the first chapter, take `ResMut<Assets<Mesh>>` as an argument and add each mesh with `meshes.add` to get the handle needed for `Mesh3d`.

All chunks share one material.
Create it once, in a `PreStartup` system that adds the material to `Assets<StandardMaterial>` and stores the handle in a `ChunkMaterial(Handle<StandardMaterial>)` resource, and give every chunk a clone of that handle.
Cloning a handle is cheap: it copies only the reference, not the material.
`PreStartup` runs before `Startup`, so the resource exists before the spawn system needs it.
Later chapters swap the material through this resource.

The screenshot at the top of this chapter has the wireframe of the `DebugGizmosPlugin` turned off.

> When we start generating chunks dynamically, we'll need a more deliberate strategy for handling chunks that are not ready yet.
> We'll improve this strategy incrementally in later chapters.

## Adjusting the mesh generation

When checking a neighbouring voxel to determine whether we should draw a face, there are two cases:

- The neighbour is inside the current chunk; we can inspect it directly.
- The neighbour is outside the current chunk; in that case, we check whether the neighbouring chunk exists and, if it does, inspect the voxel on the corresponding edge.

The first case is unchanged from before.
For the second case, the mesh function needs access to the other chunks, so pass it `VoxelWorld` as well as the current chunk and its coordinate.
We now have a few decisions to make.

What is the direction of the face?
Do the top and bottom faces need to be shown at the boundaries of the world, where chunks do not stack vertically?
This depends on the type of game you are making.
I've chosen to always show top faces at the top of the world and hide bottom faces at its base.

Does the neighbouring chunk exist?
To find it, I convert the four horizontal directions into Bevy's `CompassQuadrant` (with north as $+z$ and east as $+x$, so `Front` becomes `North` and `Right` becomes `East`) and implement `Add<CompassQuadrant>` for `ChunkCoord`.
Top and bottom have no quadrant, so the conversion can fail: implement `TryFrom<Direction>` for `CompassQuadrant` (or `TryInto` on `Direction`) rather than `From`.
When that conversion fails, use the answer to the previous question: show the face only when it is a top face.
If the chunk doesn't exist, always show the face.
Later, when we improve the algorithm further, we won't need to consider this case at all.

If the neighbouring chunk exists, determine the coordinate of the corresponding voxel inside it.
This depends on the direction of the face.
If we are comparing against a chunk on the left or right (x-axis), the neighbouring voxel's y and z coordinates remain the same, but the x coordinate is either 0 or `CHUNK_WIDTH - 1`.

![Three chunks side by side. Looking right from the last voxel of a chunk, the neighbour is at x = 0 of the next chunk; looking left from the first voxel, it is at x = CHUNK_WIDTH - 1 of the previous chunk.](img/chapter05-neighbour-voxel.svg)

Similarly, for a chunk in front ($+z$) or behind ($-z$), the z coordinate becomes 0 or `CHUNK_WIDTH - 1`, respectively.

## Debugging chunks with egui

Alongside the raw data shown by `bevy-inspector-egui`, a custom debug window can present useful summaries of the world.
For example, we might want to know how many chunks are loaded, how many solid voxels are in a chunk, or how many faces we decided to draw.

We can add such a window by adding a system to the `EguiPrimaryContextPass` schedule (from `bevy_inspector_egui::bevy_egui`, the re-export we've used since chapter 2).
The egui crate itself is also re-exported as `bevy_inspector_egui::egui`.
This system takes `EguiContexts` as an argument; it is a wrapper around `EguiContext` that reduces boilerplate.
Of course, we also need to pass any relevant data, in this case the `VoxelWorld`.

I'll gloss over the details, because egui is out of scope for these chapters.
Read the [documentation](https://docs.rs/bevy_egui/latest/bevy_egui) and [egui book](https://docs.rs/egui/latest/egui) for more information.

Its basic structure is this:

```rust
egui::Window::new("Chunks").show(contexts.ctx_mut()?, |ui| {
    ui.label(format!("Total chunks: {}", world.chunks.len()));
});
```

Here, we create a window called 'Chunks' and add a label showing the total number of chunks.
Getting the context can fail, so the system returns Bevy's `Result`, uses `?`, and ends with `Ok(())`.
Use the documentation to explore how far you can take this.
For example, you could add a collapsible section for each chunk containing relevant information.

```rust
ui.collapsing(
    format!("Chunk {coord}"),
    |ui| ui.label(format!("Solid voxels: {num_solid}")),
);
```

Here, `coord` and `num_solid` come from looping over the world's chunks; `num_solid` counts the voxels that aren't air.
