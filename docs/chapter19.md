# Marching cubes

![](img/chapter19.gif)

A terrain made of perfect cubes is charming, but not very pretty.
We can smooth it out by changing the way we generate the mesh.
One way to do this is with [_marching cubes_](https://en.wikipedia.org/wiki/Marching_cubes).
Internally we keep the same representation, a 3D grid of voxels, but instead of drawing a cube for every voxel, we draw a smooth surface _between_ solid and empty voxels.

We don't want to apply this to everything; otherwise structures like houses would look very strange and wobbly.
Instead, I follow an approach similar to _7 Days to Die_: we only use marching cubes for terrain, and keep the original cubes for everything else, like logs, leaves, and bricks.

## Terrain and blocks

So we need to know, for every voxel type, whether it is _terrain_ (smooth) or a _block_ (cube).
The simplest way would be a function on `VoxelType` that answers that question, but I took the opportunity to change the representation itself.

`VoxelType` becomes a `u16`, which packs two things:

- The upper 3 bits are the _category_: air, block, or terrain.
- The lower 13 bits are the type within that category.

The block and terrain types are separate enums, `BlockType` and `TerrainType`, with `#[repr(u16)]`.
Checking a voxel's category is then a single bit mask, which is fast, and the mesher, physics, and generation can ask `is_terrain()` or `is_block()` without unpacking anything.
For when we do need the actual type, an `unpack` function returns a regular enum, `VoxelTypeItem`, with `Air`, `Block(BlockType)` and `Terrain(TerrainType)` variants.

> Why not just an enum with data, like `VoxelTypeItem`?
> Rust would represent it with a separate discriminant and payload, which doesn't fit in two bytes as neatly, and we couldn't use the spare bits for other things later.
> We'll use some of those spare bits in chapter 22.

I put the packing in its own `voxel_type` module, separate from the lists of block and terrain types.
Both lists need the same code around them: the derives, the `ALL` constant, and a `TryFrom<u16>` for `unpack`.
A small `macro_rules!` macro can generate all of that from the enum, so adding a type only takes one line in the enum, and an entry in `voxels.toml`.
Always add new types at the end of a list, because the position in the list is the number we save.

Grass, dirt, stone, the ores, sand, snow and ice are terrain; logs, leaves, bricks, cotton, glass and cactus are blocks.
Update `voxels.toml` to have a separate `blocks` and `terrain` section, so the atlas knows which enum each key belongs to.
The structure files change as well: a voxel is now written as `voxel = { block = "log" }`, rather than just `voxel = "log"`.
The new types change the chunk format, so delete old saves again.

## Two meshes per chunk

A chunk now has two meshes: the block mesh, built like before but only for blocks, and the terrain mesh, built with marching cubes.
I put them on two child entities of the chunk, with `VoxelMesh` and `TerrainMesh` markers, and keep both entities in a `ChunkMeshes` component on the chunk.
Both are built in the same mesh task, and the result has a variant with both meshes.
Often, one of the two is empty: a chunk with only terrain has no block mesh.
Bevy warns about meshes without vertices, so only give a child entity a `Mesh3d` when its mesh isn't empty, and remove it when the mesh becomes empty.
When it gets a mesh again, insert the material together with the mesh, otherwise Bevy may not draw it.
The chunk entity itself no longer has a mesh, so it needs an `InheritedVisibility`, just like the player in chapter 7.
With `#[require(InheritedVisibility)]` on the `Chunk` component, Bevy adds it to every chunk automatically.

The system from chapter 13 that waits for the world looks for chunks with a mesh, so let it look for chunks with a `ChunkMeshes` component instead.
Otherwise, the game only starts once all chunks are done.

The block mesher's face check needs one change: a block's face next to terrain is still drawn.
The smooth terrain doesn't fill the whole voxel, so we'd otherwise see holes next to blocks.

## The marching cubes algorithm

The classic marching cubes algorithm works on a grid of _samples_, each of which is either inside or outside the surface.
Eight neighbouring samples form a _cell_, a cube with a sample at each corner.
For each cell, we look at which corners are inside, and place triangles that separate the inside corners from the outside corners.
Then we _march_ on to the next cell.

In our case, the samples are the voxel centres, and a sample is inside when its voxel is terrain.
Air and blocks are outside.
Notice that the cells are offset by half a voxel from the voxels themselves: a cell spans from one voxel centre to the next.

### The field

For a chunk of $W \times H \times W$ voxels, we need $(W + 1) \times (H + 1) \times (W + 1)$ samples, because the last cell on each side reaches into the neighbouring chunk.
I give every cell to the chunk that contains its minimum corner, so a chunk only needs the samples of its north, east and north-east neighbours, never the ones on the other side.
That way, every cell is drawn by exactly one chunk, and the borders line up.
It also means that an edit in the corner of a chunk can change the mesh of the diagonal neighbour, so notify that chunk too.
Samples above the world are always empty, so the top of a mountain gets a closed surface.

Fill a boolean array with these samples first, rather than looking up voxels for every corner of every cell.
Each sample is shared by up to eight cells, so this saves a lot of lookups.

### Triangulating a cell

Most implementations use a lookup table with the triangles for all 256 combinations of corners.
The tables are fast, but they're hard to read, and impossible to check by eye.
Instead, I build the triangles from a few simple rules:

1. Skip cells whose corners are all inside or all outside; they have no surface.
2. For each of the 12 edges of the cell whose two corners differ, the surface crosses that edge.
   Place a point at the middle of the edge.
3. For each of the 6 faces of the cell, connect the crossings on that face.
   A face has either zero, two, or four crossings.
   Two crossings are simply connected with a line.
4. Follow the lines from crossing to crossing: they always form closed loops, called _contours_.
5. Triangulate each contour.
   I prefer triangles that lie in the same plane as their neighbours, so flat areas stay flat.
6. Compute each triangle's normal from its vertices, and flip the triangle if it points into the terrain instead of out of it.

Step 3 has one tricky case: a face with four crossings, where two diagonally opposite corners are inside and the other two outside.
This is the _ambiguous_ case: we can either connect the two inside corners through the middle of the face, or keep them separate.
Both are valid, but the two cells that share the face **must** make the same choice, otherwise there's a hole in the mesh.
The easiest way to guarantee that is to always make the same choice, so I have a single constant, `CONNECT_DIAGONALS`, that decides it.
I connect them, so diagonal terrain voxels form one solid shape rather than two that touch at an edge.

> Because we only know whether a sample is inside or outside, all points are exactly at the middle of an edge.
> With a _density_ per voxel, you can move each point along its edge towards the corner with the weaker density, which makes the surface much smoother.
> Maybe in a later chapter.

### Textures

Which texture does a triangle get?
I take the voxel of the inside corner closest to the triangle's centre.
Then I choose the face of that voxel's textures from the triangle's normal: whichever axis the normal points along most.
So a flat area shows the top of grass, and a steep slope shows its side.

For the UVs, project the triangle's vertices onto the plane of that face, within the cell, and map that onto the texture's tile in the atlas.

## Colliding with smooth terrain

Our physics treats every solid voxel as a cube, but the smooth surface doesn't match the cubes.
You'd float above slopes and get stuck on invisible edges.
So the physics should collide with the same triangles we draw.

Move the triangulation into its own module, so both the mesher and the physics can use it.
Blocks still collide as cubes, exactly like before; terrain voxels no longer block movement that way.
While you're at it, treat voxels in chunks that aren't ready yet as solid, rather than as air.
The player already waits for the first chunks, but could still walk into a chunk that isn't ready, and gravity would then pull them through the world.
For terrain, I cast short rays along the axis of movement through the triangles of the cells around the player:

- Moving vertically, cast from the player's centre, for the feet and the head.
- Moving horizontally, cast from several points on the sides of the player's body.

When a ray hits a triangle within the distance moved, stop the player there, set the velocity on that axis to zero, and mark the player as grounded if they were moving down.
Walking into a slope horizontally can push the feet into the terrain; in that case, move the player up onto the surface, so walking uphill just works.

## Testing

Marching cubes has a lot of cases, and a mistake in one of them gives a hole somewhere in the world that you may never find by walking around.
This is the perfect place for tests.
Some ideas:

- For every one of the 256 corner combinations, the triangles form a closed surface, and all normals point outward.
- Two cells that share a face produce matching edges on that face.
- A chunk's border lines up with its neighbour's.
- Blocks are not part of the terrain field.

## Odds and ends

Trees are placed during the structures phase, after caves, but a cave can still remove the ground below a tree's origin.
That's much more visible now, so skip a tree if the voxel below its origin is air.

I also finally added the per-phase chunk counts to the telemetry dashboard that I mentioned in chapter 13.
