# Pump up the noise

![](img/chapter17.png)

Our world is a single endless field of rolling hills.
There are lots of noise algorithms and tricks, and lots of ways to use them, so let's make the world more interesting:

- Caves, carved out of the ground with 3D noise.
- Biomes, with different heights, surface blocks, and numbers of trees.
- Ores, in clusters, at different depths.

Before we start, a word on randomness.
It's tempting to use a random number generator for things like "is there a tree here?", but a single global generator would make the result depend on the order in which chunks are generated.
It would also force generation to happen one chunk at a time.
Instead, every random decision in this chapter is a _hash_ of the world seed and the world position.
That's deterministic, independent of order, and every chunk can compute it on its own.

## The order of phases

The order in which we apply these matters:

1. _Height_: the shape of the terrain, which now depends on the biome.
2. _Ores_: replace some stone with ore.
3. _Caves_: carve out the ground.
4. _Structures_: place trees on the surface.
5. _Mesh_.

Ores come before caves, so a cave carves through ore just like any other stone, and cave walls can show ore.
Caves come before structures, so we don't place a tree on ground that a cave later removes.
Ores only replace stone, so they never appear on the surface.

Add `Ores` and `Caves` to `ChunkGenerationPhase`, between `Height` and `Structures`.
Both only depend on the world position, so they don't need any neighbours: a cave continues across a chunk border simply because the noise is continuous.
Their neighbour requirement is `NONE`, and the load radius doesn't grow.

Saved chunks store their phase by its index, so this change makes old saves invalid.
If you continue a world with a save directory, delete its `chunk_*.bin` files.

## The world configuration

So far, the terrain settings lived in a `TerrainConfig` resource with a seed and some noise settings.
We're about to get a lot more settings, so replace it with a `WorldConfig` resource that holds everything: the seed, the climate, the caves, the ores, and the biomes.

Every world should be able to have its own settings, so I save the configuration as `world.toml` in the save directory, next to the chunks.
Derive serde's traits for `NoiseSettings` and everything in the configuration.
With `#[serde(default)]` on `NoiseSettings`, the TOML only has to list what differs from the default.
When there's no file yet, write the defaults, so there's something to edit.
An invalid file is an error, rather than falling back to the defaults, because the terrain would no longer match the saved chunks.
Load it in the `WorldGenPlugin` from the previous chapter.

A plain `cargo run` recreates the file with the defaults every time, so to experiment, pass a save directory (`cargo run -- savedata/my-world`) and edit its `world.toml`.
Existing chunks are saved, so delete the `chunk_*.bin` files next to it to see the changes.

## Caves

For caves we use the 3D version of OpenSimplex2S.
The simplest approach is a threshold: a voxel becomes air when the noise at its world position is above some value.
The noise is roughly between $-1$ and $1$, so a threshold around $0.5$ carves out a few percent of the ground.

Add an `area3` function to `NoiseSettings`, like `area2`, which samples every voxel of a chunk in the order of the voxel array: `x + CHUNK_WIDTH * (y + CHUNK_HEIGHT * z)`.
That way, the noise of a voxel is at the same index as the voxel itself.
Give the caves their own seed, for example the world seed plus some constant, otherwise the caves follow the hills.

Only carve from $y = 1$ up to the surface, so caves never open up the bottom of the world.
Caves can break through the surface, which gives us cave entrances for free.

Things to tune:

- `threshold` decides how much is carved: the lower, the more cave.
- `frequency` decides the size of the caves, and `octaves` makes their walls rougher.
- Thresholding noise gives round caverns.
  Long tunnels need a different shape: for example, carve where the absolute value of the noise is close to zero, which follows the "zero lines" of the noise.

## Biomes

Biomes change how the terrain looks: its height, the blocks on top, and how many trees grow.
The challenge is that the transition between two biomes must not be a cliff.

### Climate

I based my biomes on _climate_.
Two extra noise maps, temperature and humidity, are sampled for every column, each with its own seed, so they're not correlated.
Their frequency is much lower than that of the terrain, so climate changes slowly, over hundreds of blocks.
Each biome has a target point in this temperature-humidity space, and the biome closest to the column's climate wins.

This makes the biome a pure function of the position and the seed.
We never need to store it: not in the chunks, and not in the save files.

Make a `Biome` struct with a name, its climate point (`temperature` and `humidity`), its own height `NoiseSettings`, a `surface` and `subsurface` voxel type, and a `tree_density`.
Add more fields when you need them, not before.
For the voxel types I already use the name `TerrainType`, which for now is just an alias of `VoxelType`; it becomes its own type in chapter 19.
I made three biomes:

- _Plains_: mild hills of grass and dirt, with some trees.
- _Desert_: flat and sandy, without trees.
- _Mountains_: tall, with more octaves, a large amplitude and bias, and a stone surface.

### Blending the height

If each column simply used the height of its nearest biome, we'd get cliffs at every biome border.
Instead, near a border, we blend the heights of the biomes involved.

For each column, compute the distance $d_i$ from its climate to each biome's point, and the nearest distance $d_{min}$.
Then give each biome a weight

$$w_i = \max(0, d_{min} + b - d_i)$$

where $b$ is the blend width.
The nearest biome always has a positive weight, and biomes that are at most $b$ further away fade in linearly.
The height of the column is the weighted average of the heights of the biomes with a positive weight.
Deep inside a biome only that biome counts, so we only sample one height noise; near a border, both are sampled and the height changes smoothly.
Every biome samples at the same world position, so there are no seams at chunk borders either.

A blend of $0$ gives hard borders again, and a large blend mixes all biomes everywhere.

### Dithering the blocks

We can't average voxel types: what's halfway between grass and sand?
So each column picks _one_ biome for its surface, subsurface and tree density, with a probability proportional to the weights.
The pick comes from a hash of the position, so it's deterministic.
This makes the border between grass and sand grainy, rather than a straight line, which I think looks rather nice.

I return all of this as a `Column` struct (height, surface, subsurface, tree density) from a `WorldConfig::column(x, z)` function, and a `columns(coord)` function that does the same for all columns of a chunk at once.
The height phase now fills each column with its surface, two layers of subsurface, and stone below.

### Trees

Rather than two trees per chunk, the structures phase now visits every column, and places a tree if a hash of its position is below the column's tree density.
The tree's origin is one voxel above the column's height, so trees follow the terrain.

## Ores

Ores grow in clusters, so we want blobs of ore spread through the stone.
This is where the Voronoi noise from chapter 9 comes in.
Its value is $-1$ at a feature point and rises with distance, so a threshold close to $-1$ gives a small, roughly spherical blob around every feature point.

Make an `Ore` struct with a name, the voxel type that replaces stone, a minimum and maximum height (in world y, inclusive), a `rarity`, and a `cluster_size`.
Store the ores as a list in the `WorldConfig`, so every world can tune them.
I made coal, iron, gold and diamond, which get rarer and deeper in that order, with smaller clusters for the rarer ores.

For each ore:

- Sample 3D Voronoi noise with a frequency of $1 / (4 \cdot \text{cluster size})$, so each cell is four times as wide as the largest cluster.
- A stone voxel within the height range becomes ore when the noise is at most $-1 + 0.5 \sqrt[3]{\text{rarity}}$.
  The cube root makes `rarity` scale roughly with the volume of a cluster, rather than its radius.
  A rarity of zero produces no ore.
- Give every ore its own seed, derived from the world seed and its index.
  Otherwise all ores would cluster around the same points.

Where clusters of two ores overlap, the first one in the list wins.

Things to tune:

- Every cell has a cluster, so `cluster_size` also decides how far apart clusters are.
- The height range cuts clusters off, so a wide range spreads an ore over more depth, and a narrow one turns it into a layer.

## Testing

It's hard to check a whole world by flying around, so this is a good place for a few tests.
Some ideas:

- Caves carve out only a small part of the underground.
- All biomes occur somewhere, and the height never jumps more than a few blocks between neighbouring columns.
- Every ore occurs, never outside its height range, and rarer ores are less common.
- The configuration survives a round trip through TOML.
