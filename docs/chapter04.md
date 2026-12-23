# Creating a chunk

![](img/chapter04.png)

The whole point of creating our own mesh was to more efficiently generate chunks, so let's do that, shall we?
Chunks are at the core of our game, so it's worth first thinking carefully about how we represent our data.

Our first instinct might be to represent each voxel as a struct containing everything associated with it:

- Its position and orientation.
- References to neighbouring voxels.
- Its inventory or other attached data.
- Its type and other properties.

This can work, but it also means storing a lot of information that we don't necessarily need.
Imagine a world containing millions of voxels.
If every voxel stores its own position, we duplicate information that we could derive from its location in the chunk.
If every voxel stores references to its neighbours, we add more data and make changes to the world more complicated.

Every byte of extra data blows up when we have millions of voxels, so we need to be extremely careful about what we store, and where.

I wouldn't be surprised if more complicated voxels, like chests or furnaces, will ultimately become entities.
We are working with an Entity Component System, after all.
I'll leave that to a future chapter.

## What's in a chunk?

All a chunk needs to know is what voxels it has, and where.
The _what_ is easy: we can create a `VoxelType` enum, that contains only the type of voxel and nothing else.

```rust
#[derive(Clone, Copy)]
pub enum VoxelType {
    Air,
    Grass,
}
```

The _where_ is not so straightforward.
We can't waste space storing the voxel's position, but luckily we don't need to: based on the index of a voxel in the chunk's voxel array, we can derive its 3D coordinate within the chunk.

The size of a chunk is set by two constants in the crate root: `CHUNK_WIDTH` for x and z, since chunks are square when seen from above, and `CHUNK_HEIGHT` for y.
For now, we keep them small: 3 and 4.
The voxels go in a `ChunkData` struct, in a new `chunk` module.

We have two options for storing the voxels:

- A 3D array: `[[[VoxelType; CHUNK_WIDTH]; CHUNK_HEIGHT]; CHUNK_WIDTH]`, indexed as `[z][y][x]`
- A flat array: `[VoxelType; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH]`

Both have their advantages and disadvantages.
From what I could find, it seems that they _should_ have the same memory layout.
A 3D array is easier to index, but the flat array is simpler to iterate over. (_Need to look more into this._)
Pick whichever you prefer.

To index into the flattened array from an x, y, and z coordinate, we use this formula:

> `index = x + CHUNK_WIDTH * (y + CHUNK_HEIGHT * z)`

- Moving along x simply increments the index.
- Moving along y means we 'move by a row', which means moving by `CHUNK_WIDTH` entries.
- Moving along z means we 'move by a layer', which means moving by `CHUNK_WIDTH * CHUNK_HEIGHT` entries.

Keep this in mind if you ever iterate over large areas of the chunk.
It is best to put the z loop on the outside, the y loop in the middle, and the x loop on the inside.
Incrementing x by one (y and z remaining the same) is the next entry in memory, which is likely already loaded into the processor's caches.
Putting the loops in the opposite order leads to a lot of jumping around in memory: incrementing z by one (x and y remaining the same), we jump by `CHUNK_WIDTH * CHUNK_HEIGHT` entries every time.

> This results in so-called [_cache misses_](https://www.geeksforgeeks.org/computer-organization-architecture/types-of-cache-misses), and inhibits the use of [_vectorization_](https://en.wikipedia.org/wiki/Single_instruction,_multiple_data).

To determine whether a face should be shown, we need to be able to check the neighbouring voxel in that face's direction.
That is, to determine if we should show the top face of a voxel, we check whether the voxel above it is air.

Add a function for this to `ChunkData`, like `get_neighbor_voxel`.
It should receive the coordinates of the voxel, and the direction to check.
As in the previous chapter, I like separate types for different concepts, so a voxel's position within a chunk gets its own `VoxelCoord` struct with `usize` fields `x`, `y` and `z`.
From these inputs, determine the coordinates of the neighbouring voxel; implementing `Add<Direction>` for `VoxelCoord` makes this a single `pos + direction`.
For voxels on the edge of the chunk, the neighbour might not exist, so return an `Option<VoxelType>`.

Careful with the low edges: the left neighbour of x = 0 is at x = -1, which a `usize` can't hold, so `x - 1` panics.
Using `wrapping_sub(1)` instead turns it into a huge number, so a single `x < CHUNK_WIDTH` check catches both edges.

## Spawning the chunk

Instead of a voxel, we now spawn a chunk.
The chunk is then responsible for rendering its voxels.
Rather than filling the chunk entirely with either air or grass, create some pattern to make it more interesting.
Put the chunk under a parent entity named `#VoxelWorld` with a default `Transform` and `Visibility`, so chunks have a common home.
`VoxelWorld` is only a name here, not a type.
The parent needs `Visibility` because children inherit theirs from it.
In `bsn!`, children go in a `Children [ ... ]` list after the parent's components.

Then, we give the chunk entity its mesh.
Keep the transform at the origin and leave the material unchanged.
The only difference is the mesh; create a new function for generating a mesh from a chunk, and pass it the created chunk data.

Building the mesh works the same as in the previous chapter: start from an empty `MeshData`, add quads, and call `build`.
It now takes the chunk data: `build_mesh(chunk: &ChunkData) -> Mesh`.

## Generating the mesh

We build the mesh voxel-by-voxel, so start by iterating over every voxel in the chunk.
If that voxel is air, we don't need to render anything and skip it.
Otherwise, we have a solid voxel and might need to generate its faces, if any are visible.

For each direction, get the neighbouring voxel.
If there is no neighbouring voxel, or it is air, we need to render that face.

Most of the rendering is actually the same as it was in the previous chapter.
There is only one difference: the single voxel was always at the origin, but now each face must be placed at its own voxel.
Otherwise, we would put all voxels at $(0, 0, 0)$.
This is what the `origin` argument of `add_quad` is for: pass it the voxel's coordinates instead of `Vec3::ZERO`.

The chunk is bigger than the single voxel, so move the player's spawn point back until the whole chunk is in view.
Run the game and inspect the chunk.
If you move the camera inside the chunk, you should see that the interior is hollow.

---

- [How do I efficiently store blocks in chunks?](https://www.reddit.com/r/VoxelGameDev/comments/1lynvrl/how_do_i_efficiently_store_blocks_in_chunks/)
- [Storing voxels for a voxel engine in C](https://gamedev.stackexchange.com/questions/172119/storing-voxels-for-a-voxel-engine-in-c)
- [Designing a voxel structure around ECS](https://discussions.unity.com/t/designing-a-voxel-structure-around-ecs/789222/4)
