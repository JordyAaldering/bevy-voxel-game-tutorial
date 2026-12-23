# Multiple chunks

![](img/chapter05.png)

It's time to start growing the world beyond a single chunk.
In this chapter we'll start creating a `VoxelWorld` resource that keeps track of all chunks in the world.
(Don't name it `World`; Bevy already uses that name.)

## Storing the world

Initially, I assumed a `HashMap` would be the best approach for storing chunks, but I still took a moment to look at the alternatives.
Bevy provides its own [hash map implementation](https://docs.rs/bevy/latest/bevy/platform/collections/hash_map/index.html), intended for use in game engines, so I'll use that rather than importing one from the standard library.
It uses a fast, non-cryptographic hasher ([foldhash](https://docs.rs/foldhash)), which is all we need for keys like ours.

The `VoxelWorld` resource stores chunks in a map, keyed by their chunk coordinate.
Each coordinate contains an x and z component.
We don't need a y coordinate because chunks extend through the entire height of the world and are only placed horizontally.
If you want, you can choose to also grow the world vertically, it does not significantly change much.
It might be worthwhile to create a dedicated struct for this, a `ChunkCoord`, to avoid conflating it with a voxel's local `VoxelCoord`, or a global world position.
The next sections build on it, so give it `i32` fields and derive `Hash` and `Eq` so it can be a map key.

The chunk's coordinate is different from its position in world space.
For a chunk at coordinate $(x, z)$, its world-space origin is $(x \times CHUNK_WIDTH, 0, z \times CHUNK_WIDTH)$.

Keep in mind that, when we spawn a chunk's mesh, we put the chunk entity's `Transform` at that world-space origin.
That means the mesh's vertices are relative to the chunk's position.
This is important, because it means the vertex positions don't depend on the chunk's coordinate: the mesh's origin is still at $(0, 0, 0)$ locally.

## Spawning some chunks

We'll start with a fixed-size world of nine chunks, arranged in a $3 \times 3$ grid centred on the origin, from $-1$ to $1$.
When generating the chunk data, make the terrain height vary based on the chunk's coordinates, so we can check if faces at chunk boundaries are generated correctly.
For example, use the sum of the coordinates modulo `CHUNK_HEIGHT`, but watch out for negative coordinates (`rem_euclid` helps).

Previously, we bundled chunk generation and mesh generation together.
Now, we have to separate them.
When we generate the mesh of a chunk, we might need to check whether a voxel in a neighbouring chunk is solid to determine whether to generate a face at the chunk boundary.
Thus, the chunk spawn function now contains two loops: one to generate the chunk data (the array of voxel types), and another to generate the mesh.
Keep all chunk entities under the `VoxelWorld` parent entity.

This is where we leave the `bsn!` scene of the previous chapter behind.
The resource needs the parent's `Entity`, and the number of chunks will soon change while the game runs, so we spawn chunks with `Commands` in a regular `Startup` system instead.
Let the resource create the parent itself: implement [`FromWorld`](https://docs.rs/bevy/latest/bevy/ecs/world/trait.FromWorld.html) for `VoxelWorld`, spawn the parent entity (as in the previous chapter) in `from_world`, and keep its `Entity` in the resource.
`app.init_resource::<VoxelWorld>()` then creates both while the app is being built, before any system runs.
I put the resource, the material below and the debug window of the next section in a new `VoxelWorldPlugin`, which later chapters will keep extending; the spawn system stays in the chapter file for now.
Attach each chunk entity to the parent by giving it a `ChildOf(world.entity)` component.
We keep the entity in the resource because later chapters spawn chunks from other systems, and they all need the same parent.

All chunks share one material.
Create it once, in a `PreStartup` system that stores the handle in a `ChunkMaterial` resource, and give every chunk a clone of that handle.
`PreStartup` runs before `Startup`, so the resource exists by the time the spawn system asks for it.
Later chapters swap the material through this resource.

The screenshot at the top of this chapter has the wireframe of the `DebugGizmosPlugin` turned off.

> When we start generating chunks dynamically, we'll need a more deliberate strategy for handling chunks that are not ready yet. Throughout chapters, we'll incrementally improve the strategy.

## Adjusting the mesh generation

When checking a neighbouring voxel, to determine if we should draw the face, there are two cases:

- The neighbour is inside the current chunk; we can inspect it directly.
- The neighbour is outside the current chunk; we check whether a neighbouring chunk exists and, if it does, inspect the voxel on its corresponding edge.

The first case is unchanged from before.
For the second case, the mesh function needs access to the other chunks, so pass it the `VoxelWorld` as well as the chunk and its coordinate.
Then we need to consider multiple steps.

What is the direction of the face?
For the top and bottom faces (assuming chunks only extend horizontally), do we need to show the faces at chunk boundaries?
This depends on the type of game you are making.
I've chosen to always show the top faces at the top of the world, and never the bottom faces at the bottom.

Does the neighbouring chunk exist?
To find it, I convert the four horizontal directions into Bevy's `CompassQuadrant` (with north as $+z$) and implement `Add<CompassQuadrant>` for `ChunkCoord`.
Top and bottom have no quadrant; for those, return the answer to the previous question (show the face only if it's a top face).
If the chunk doesn't exist, always show the face.
Later, when we further improve the algorithm, this won't be a consideration any more.

If the neighbouring chunk exists, we need to determine the coordinate of the neighbouring voxel from that chunk.
This depends on the direction of the face.
If we are comparing against a chunk on the left or right (x-axis), the neighbouring voxel's y and z coordinates remain the same, but the x coordinate is either 0 or `CHUNK_WIDTH - 1`.

![Three chunks side by side. Looking right from the last voxel of a chunk, the neighbour is at x = 0 of the next chunk; looking left from the first voxel, it is at x = CHUNK_WIDTH - 1 of the previous chunk.](img/chapter05-neighbour-voxel.svg)

Similarly, if we are comparing against a chunk in front ($+z$) or behind ($-z$), the z coordinate becomes 0 or `CHUNK_WIDTH - 1` respectively.

## Debugging chunks with egui

Besides the raw data already presented by `bevy-inspector-egui`, it can be useful to have a custom debugging window that presents aggregated information about the world.
For example, we might want to know how many chunks are loaded, how many solid voxels are in a chunk, or how many faces we decided to draw.

We can add such a window by adding a system to the `EguiPrimaryContextPass` schedule (from `bevy_inspector_egui::bevy_egui`, the re-export we've used since chapter 2).
This function takes as an argument `EguiContexts`, which is a wrapper around `EguiContext` that is easier to use with less boilerplate.
Of course, we also need to pass any relevant data, in this case the `VoxelWorld`.

I'll gloss over the details, because egui is out of scope for these chapters.
Read the [documentation](https://docs.rs/bevy_egui/latest/bevy_egui) and [egui book](https://docs.rs/egui/latest/egui) for more information.

The basic structure is this:

```rust
egui::Window::new("Chunks").show(contexts.ctx_mut()?, |ui| {
    ui.label(format!("Total chunks: {}", world.chunks.len()));
});
```

Here, we create a new window called 'Chunks', and add a label to show the total number of chunks.
Getting the context can fail, so the system returns `Result` to be able to use `?`.
Use the documentation to figure out how far you can take this.
For example, you could add a collapsible section for each chunk containing relevant information.

```rust
ui.collapsing(
    format!("Chunk ({})", coord),
    |ui| ui.label(format!("Solid voxels: {num_solid}")),
);
```

## Type-safe coordinates

In the previous chapter, we gave a voxel's local position its own `VoxelCoord` struct.
This improves code clarity, as it makes it clear that we are dealing with a voxel's chunk-local coordinate.
We can take it one step further: implement `Index<VoxelCoord>` and `IndexMut<VoxelCoord>` for `ChunkData`, allowing us to access voxels using `chunk[voxel_pos]` instead of `chunk.voxels[voxel_pos.index()]`.
I like to do this to ensure that I don't accidentally use the wrong type of index, which is a common source of bugs because we're combining chunk-local coordinates, chunk coordinates, world coordinates, floating-point positions, and so on.
If you also want to do this, implement it now.
