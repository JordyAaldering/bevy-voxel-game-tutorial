# Creating a chunk

![](img/chapter04.png)

The whole point of creating our own mesh was to generate chunks more efficiently, so let's do that.
Chunks are at the core of our game, so it's worth first thinking carefully about how we represent their data.

Our first instinct might be to represent each voxel as a struct containing everything associated with it:

- Its position and orientation.
- References to neighbouring voxels.
- Its inventory or other attached data.
- Its type and other properties.

This can work, but it also means storing a lot of information that we don't necessarily need.
Imagine a world containing millions of voxels.
If every voxel stores its own position, we duplicate information we could derive from its location in the chunk.
If every voxel stores references to its neighbours, we add more data and make changes to the world more complicated.

Every extra byte multiplies across millions of voxels, so we need to be careful about what we store and where.

I wouldn't be surprised if more complex voxels, such as chests or furnaces, ultimately become entities.
We are working with an Entity Component System, after all.
I'll leave that to a future chapter.

## What's in a chunk?

All a chunk needs to know is what voxels it has, and where.
The _what_ is easy: we can create a `VoxelType` enum that contains only the voxel's type and nothing else.

```rust
#[derive(Clone, Copy)]
pub enum VoxelType {
    Air,
    Grass,
}
```

The _where_ is not so straightforward.
We can't afford to store every voxel's position, but luckily we don't need to: from a voxel's index in the chunk's array, we can derive its 3D coordinate within the chunk.

The size of a chunk is set by two constants in the crate root: `CHUNK_WIDTH` for x and z, since chunks are square when seen from above, and `CHUNK_HEIGHT` for y.
For now, we keep them small: 3 and 4.
The voxels go in a `ChunkData` struct, in a new `chunk` module.

We have two options for storing the voxels:

- A 3D array: `[[[VoxelType; CHUNK_WIDTH]; CHUNK_HEIGHT]; CHUNK_WIDTH]`, indexed as `[z][y][x]`
- A flat array: `[VoxelType; CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH]`

Both have their advantages and disadvantages.
In Rust, they have the same memory layout: arrays of arrays are stored contiguously, with no padding between the inner arrays.
So the choice is only about how the code reads.
A 3D array is easier to index, since `voxels[z][y][x]` needs no formula.
The flat array is simpler to iterate over and copy as one block, but we have to compute each index ourselves.
I went with the flat array, and hide the formula behind a function so the rest of the code never sees it.
Pick whichever you prefer.

To index into the flattened array from x, y, and z coordinates, we use this formula:

> `index = x + CHUNK_WIDTH * (y + CHUNK_HEIGHT * z)`

- Moving along x increments the index by one.
- Moving along y skips one row, or `CHUNK_WIDTH` entries.
- Moving along z skips one layer, or `CHUNK_WIDTH * CHUNK_HEIGHT` entries.

Keep this in mind if you ever iterate over large areas of the chunk.
It is best to put the z loop on the outside, the y loop in the middle, and the x loop on the inside.
When y and z stay the same, incrementing x reaches the next entry in memory, which is likely already loaded into the processor's caches.
Putting the loops in the opposite order causes a lot of jumping around in memory: when x and y stay the same, incrementing z jumps by `CHUNK_WIDTH * CHUNK_HEIGHT` entries every time.

> This results in so-called [_cache misses_](https://www.geeksforgeeks.org/computer-organization-architecture/types-of-cache-misses), and inhibits the use of [_vectorization_](https://en.wikipedia.org/wiki/Single_instruction,_multiple_data).

Give `ChunkData` an `iter` function that walks over the voxels in this order and yields each voxel together with its coordinate.
If you iterate over the flat array directly, turn an index back into a coordinate with `x = index % CHUNK_WIDTH`, `y = (index / CHUNK_WIDTH) % CHUNK_HEIGHT`, and `z = index / (CHUNK_WIDTH * CHUNK_HEIGHT)`.
A new chunk starts as all air: `[VoxelType::Air; _]` fills the whole array, which is why `VoxelType` derives `Copy`.

To determine whether a face should be shown, we need to check the neighbouring voxel in that face's direction.
That is, to determine if we should show the top face of a voxel, we check whether the voxel above it is air.

Add a function such as `get_neighbor_voxel` to `ChunkData`.
It should take the voxel's coordinates and the direction to check.
As in the previous chapter, I like separate types for different concepts, so a voxel's position within a chunk gets its own `VoxelCoord` struct with `usize` fields `x`, `y` and `z`.
Give it an `index` function containing the formula above, so this is the only place that knows how voxels are laid out.

Separate types only help if the compiler can distinguish them, though, and `chunk.voxels[pos.index()]` would still accept any `usize`.
We can take it one step further: implement [`Index<VoxelCoord>`](https://doc.rust-lang.org/std/ops/trait.Index.html) and `IndexMut<VoxelCoord>` for `ChunkData`, so we can access a voxel with `chunk[pos]`.
I like to do this to ensure that I don't accidentally use the wrong type of index, which is a common source of bugs once we combine chunk-local coordinates, chunk coordinates, world coordinates, floating-point positions, and so on.

Use these inputs to determine the neighbouring voxel's coordinates; implementing `Add<Direction>` for `VoxelCoord` makes this a single `pos + direction`.
For voxels on the edge of the chunk, the neighbour might not exist, so return an `Option<VoxelType>`.

Be careful at the lower edges: the left neighbour of x = 0 is at x = -1, which a `usize` cannot hold, so `x - 1` panics.
Using `wrapping_sub(1)` instead turns it into a huge number, so one `x < CHUNK_WIDTH` check catches both the lower and upper edges.
This means `pos + direction` can produce a coordinate outside the chunk, so give `VoxelCoord` an `in_bounds` function and check it before indexing.

## Spawning the chunk

Instead of a voxel, we now spawn a chunk.
The chunk entity is then responsible for rendering its voxels.
Rather than filling the chunk entirely with either air or grass, create some pattern to make it more interesting.
Put the chunk under a parent entity named `#VoxelWorld` with a default `Transform` and `Visibility`, so chunks have a common home.
`VoxelWorld` is only a name here, not a type.
The parent needs `Visibility` because children inherit visibility from it.
In `bsn!`, children go in a `Children [ ... ]` list after the parent entity's components.

Next, give the chunk entity its mesh.
Keep the transform at the origin and leave the material unchanged.
Only the mesh differs; create a new function that generates a mesh from chunk data.

Building the mesh works as it did in the previous chapter: start with an empty `MeshData`, add quads, and call `build`.
It now takes the chunk data: `build_mesh(chunk: &ChunkData) -> Mesh`.

## Generating the mesh

We build the mesh voxel-by-voxel, so start by iterating over every voxel in the chunk.
If that voxel is air, we don't need to render anything and skip it.
For a solid voxel, generate each face that is visible.

For each direction, get the neighbouring voxel.
If there is no neighbouring voxel, or it is air, we need to render that face.
I wrapped this check in an `is_face_visible` function, because the next chapter makes it more involved.
`Option::is_none_or` expresses it in one call, together with an `is_transparent` method on `VoxelType` that is true for air.

Most of the rendering is the same as in the previous chapter.
There is one key difference: the single voxel was always at the origin, but now each face must be placed at its voxel's position.
Otherwise, we would put all voxels at $(0, 0, 0)$.
This is what the `origin` argument of `add_quad` is for: pass it the voxel's coordinates instead of `Vec3::ZERO`.
`add_quad` takes a `Vec3`, so give `VoxelCoord` a small `local_position` function that converts its fields to `f32`.

The chunk is bigger than the single voxel, so move the player's spawn point back until the whole chunk is in view.
I moved it to $(5, 6, 11)$ while keeping it pointed at the same place.
Run the game and inspect the chunk.
If you move the camera inside the chunk, you should see that the interior is hollow.

---

- [How do I efficiently store blocks in chunks?](https://www.reddit.com/r/VoxelGameDev/comments/1lynvrl/how_do_i_efficiently_store_blocks_in_chunks/)
- [Storing voxels for a voxel engine in C](https://gamedev.stackexchange.com/questions/172119/storing-voxels-for-a-voxel-engine-in-c)
- [Designing a voxel structure around ECS](https://discussions.unity.com/t/designing-a-voxel-structure-around-ecs/789222/4)
