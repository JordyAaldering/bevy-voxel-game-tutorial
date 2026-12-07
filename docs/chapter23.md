# Lighting?

Learn how bevy-voxel-world handles lighting.

Naively, we could for each light in the world, including the sun, trace the light from its source outward, slightly decreasing the brightness at every step until no light is left.
However, this is expensive.
We need to carefully think about how can can design this effectively.

As with many things, we want lighting to be as much as possible done on a per-chunk level for parallelization.
Then, within each chunk we want to do as many computations on the same time as possible, with the smallest memory footprint possible.
If we are smart about choosing the maximum distance a light can reach, and the size of each chunk, we can make an i32 or i64 hold exactly one bit for each voxel in a row.
Then, if we're smart about bit operations and masking, we can compute entire rows of light effects with the same computations.
(And, because we're doing just arithmetic, this also opens the door to vectorization.)

The chunk size also constrains how far the farthest light can reach, if we want to limit dependencies between chunks.

## Mental model implementation

Although we'll be implementing it otherwise, it can be helpful to think in more natural terms how the lighting will work.
To determine how far each light will reach, each light applies a breadth-first search.
It starts at a strength of, say, 7, and then spreads that light to all non-light-blocking neighbouring voxels.
The strength then decreases 7, and from all voxels we've reached so far we again look for all new neighbours.
We repeat this until no light strength is left.

```text
example
```

## How do the marching cubes play into this

Do the marching cubes affect how we should handle the lighting?
If we just consider those as solid, I don't think so.
Need to think about this a bit more and look at how it actually looks in-game.
However, we do need to be careful about the ambiguous marching cases (where opposite corners are solid).
I believe we previously chose to leave a gap between those corners, but that would mean light should pass through it.
The best approach would be to swap over to the other approach, so that it makes more sense to consider those cases solid and let no light pass through.

## Neighbours

To account for light produces by other chunks, we actually compute more light beyond the edges of our chunk.
This introduces some duplicate work, but means we can do everything in one step.
Otherwise, we would need to do some cleanup to bleed light across neighbours.
Because light can follow paths between chunks, this would need an indeterminate number of iterations.
Besides, that is just much more complicated.

If the brightest light can reach at most $N$ blocks, we need to look for $(N - 1)$ blocks around the edges of our voxel for lights that can pottentially reach all the way into our current chunk.
Our chunk width $W$ is 32 voxels, which creates a box of $W + 2 * (N - 1)$ we need to compute.
If we pick a maximum strength of $17$ (that is, the source itself has strength 17, and its immediate neighbours have strength 16), $32 + 2 * 16 = 64$ fits the data perfectly in an `i64`.

After the computations, the middle 32 voxels are the ones we actually care about; we throw the rest away.

## Bit operations

An OR combines the lights of two mask; shifting a mask to the left and masking it with its previous value thus extends the light to the left.
An XoR between the mask of the previous iteration and the current one tells us which lights are new.

```rust
```

This approach means that, no matter how many lights we add, performance remains similar.

## Iterating

The operation is repeated $N - 1$ times for `i` in `N..1`.
At every iteration `i`, a light in the world is only considered (added to the lightmap) when the strength of that light is `i`.
This is why we don't have to worry about a light's strength in the bit operations.

## Skylight

Essentially the top block of each column gets a light.

## Placing the light

We make blocks lit up by extending the information in the mesh.
We also need to add a light block to our voxel list.
Depending on what style you want, a face can either get the same colour across its four vertices, or we can use the neighbouring faces to smooth the light.

## Chunk phase

The lighting consists of two separate steps: light generation, and mesh generation.
The mesh generation we of course do during the mesh generation phase.
If we want to smooth the light, we need access to the light information of the neighbouring chunks, but the mesh generation already has that anyway.
For the light generation, we add a new phase, to separate concerns and so it is easier to see whether the lighting generation or mesh generation is taking more time, I add the lighting as a new phase.

## Implementation notes (draft)

Rough notes on how the implementation works, to be written out properly.

### The lightmap (`light.rs`)

- `MAX_LIGHT_LEVEL` is 17, so light reaches at most `PAD = 16` voxels away from its source.
  The flood fill covers the chunk plus `PAD` voxels on each horizontal side: `32 + 2 * 16 = 64` voxels, one `u64` per row along x.
  A compile-time assert guards this.
- A `LightMap` holds one bit per voxel of that 64×64×`CHUNK_HEIGHT` area.
  Rows are ordered `z * CHUNK_HEIGHT + y`, so the rows above and below a row are its direct neighbours in memory.
- `LightInput` gathers what the flood fill needs from the chunk and its 8 neighbours, which is why the lighting phase needs all neighbours:
  - `open`: the voxels light passes through, that is transparent voxels plus the light sources themselves (a source is solid, but has to let its own light out).
  - `sources`: one `LightMap` per light level that has sources.
    The level of a block comes from `BlockType::light_level`.
  - `sky`: the voxels with only transparent voxels above them.
    This is again done per row: walk each z slice from the top down, and AND every row with the row above it.
  - A missing neighbour is left fully opaque, so no light comes from it.

### The flood fill

- `flood` counts down from level 17 to 1.
  In each iteration:
  1. OR in the sources of the current level; a source only joins once the iteration reaches its own strength, so all light in the map always has the same strength.
  2. `record_newly_lit`: every centre-chunk voxel that is lit now but was not before gets the current level (`reached & !lit`).
  3. `grow_one_round`: spread one voxel in all 6 directions.
     `row << 1` and `row >> 1` spread along x, the rows at `±1` spread along y, and the rows at `±CHUNK_HEIGHT` spread along z.
     The result is ANDed with `open`.
- It stops early once nothing grows anymore and no weaker sources are left to add.
- The outermost z rows are never grown into: light there is too weak to ever reach the chunk.
  Only a full-strength source placed there can, and those rows are still read as input.
- Block light and sky light use the same `flood`.
  Sky light is simply a single "source" map at full strength: the `sky` map.
- Output: `ChunkLight { block, sky }`, one level per voxel of the chunk itself.
  It is stored on `ChunkData`, but not saved to disk.
  Loaded chunks go back to the `Lighting` phase.

### Meshing and rendering

- `ChunkData::light_at` reads the light of a voxel next to the chunk, possibly in a neighbouring chunk, normalised to `0..=1`.
- Block faces use the light of the voxel in front of the face.
  Marching-cubes cells use the brightest of their 8 corner voxels, because the terrain voxels themselves are unlit.
- `MeshData::set_light` sets the light for the vertices added after it.
  The `(block, sky)` pair goes into the otherwise unused `ATTRIBUTE_UV_1`.
- `sky.rs`: the chunk material becomes an `ExtendedMaterial` with a `sun_intensity` uniform, driven by `TimeOfDay`.
  The shader (`chunk_light.wesl`) uses `max(block, sky * sun_intensity)`, so day and night never require relighting or remeshing.
- The baked light replaces Bevy's lighting entirely: the shader does not call `apply_pbr_lighting`.
  - Why: chapter 23 removed the `DirectionalLight` from `scene.rs`. Bevy's PBR lighting then only had its dim default ambient light, so even a light level of 17 looked dark.
    Adding a sun back would also light cave walls deep underground, and would overlap with the baked sky light.
  - Final colour: `texture colour × brightness × face shading`.
    - `brightness = max(MIN_BRIGHTNESS, 2^(-(1 - level) × 17 × FALLOFF_PER_LEVEL))`, so level 17 is full brightness, and every level lower is a bit darker.
    - Face shading replaces the shading a sun would give, so edges stay readable: a fixed factor per face direction (top 1.0, sides 0.8 and 0.7, bottom 0.6).
      Marching-cubes terrain blends between these values through its smooth normals.
  - `main_pass_post_lighting_processing` still runs, so fog and similar effects keep working.
  - Trade-off: no real-time shadows or specular highlights.
    The `perceptual_roughness`/`reflectance` of the material have no effect anymore.

### Phases and edits

- `Lighting` sits between `Structures` and `Mesh`.
  It waits until all 8 neighbours have finished `Structures`, because their trees and houses can reach into this chunk.
  `Mesh` then waits until all neighbours are lit, because faces on the border sample the neighbours' light.
- Editing a voxel sends every chunk whose lightmap contains it back to `Lighting` (`chunks_lit_through`).
  That is the chunk itself, and the neighbours within `PAD` voxels: the side neighbour each way along x and z, and the diagonal one between them.
- An edit can happen while a lighting or mesh task is still running:
  - `ChunkData::light_version` is increased on every edit. A finished lighting task whose version is outdated is thrown away, and the chunk is lit again.
  - A mesh that finishes after its chunk was sent back to `Lighting` is still shown, but does not advance the phase.

# Future directions

## Coloured light.

For coloured light, we can split the calculations for each channel (R, G, and B).

## Dimmed and coloured glass

Only let through specific colours, if glass dims (part of) the light, hold it for some iterations.
