# Terrain generation

So far, our chunks have been filled with simple patterns.
Now we'll use _noise_ to generate a continuous landscape across the world.
It's also time to make our chunks a more realistic size: I use chunks of $32 \times 64 \times 32$ voxels from now on.
Because everything we've written so far uses `CHUNK_WIDTH` and `CHUNK_HEIGHT`, that should only be a matter of changing two constants.

There's one important requirement for the terrain.
The same world position must always produce the same result, no matter when or in which order chunks are generated.
Otherwise, the terrain wouldn't line up when neighbouring chunks are generated at different times, and the world would look different every time you load it.

## Noise algorithms

A noise function turns coordinates into smoothly changing values.
That's useful for terrain because nearby positions get similar values.
Purely random values, on the other hand, would produce a wild jump from one block to the next.

_Perlin noise_ is probably the best-known choice, but it has visible artefacts along the axes of its grid.
I'll use [OpenSimplex2S](https://github.com/KdotJPG/OpenSimplex2), the smooth variant of OpenSimplex2, instead.
Its [reference implementation](https://github.com/KdotJPG/OpenSimplex2/blob/master/java/OpenSimplex2S.java) is a single file, and translating it to Rust is a nice exercise.
Of course, you can also use an existing crate like [noise](https://crates.io/crates/noise) instead of writing it yourself.

At a high level, OpenSimplex2S works like this:

1. Transform the sample coordinates into a _skewed_ lattice space.
   This lets the algorithm use a tiling of triangles (in 2D) or tetrahedra (in 3D), rather than the square grid of the input coordinates.
   That's what removes the grid artefacts of Perlin noise.
2. Find the nearby lattice vertices that can contribute to the sample.
3. Use the seed and each vertex's lattice coordinate to pick a repeatable gradient direction for that vertex, using a hash.
4. For each vertex, take the dot product of its gradient with the vector from that vertex to the sample.
   Fade that contribution smoothly with distance, so vertices further away have no effect.
5. Add the contributions together to get the noise value, roughly between $-1$ and $1$.

Because the gradients only depend on the seed and the lattice coordinates, the result is deterministic, which is exactly the requirement from before.
The 2D version is enough for a height map: sample each horizontal $(x, z)$ position to get the height of that column.
We'll use the 3D version later for caves.

If you translate the Java code, pay attention to integer overflow in the hash.
Java's integers silently wrap around, which the hash relies on, but Rust panics on overflow in debug builds.
Use the wrapping operations (`wrapping_add`, `wrapping_mul`), or the `Wrapping` type, wherever the original relies on it.
I use `f32` coordinates, `i32` seeds, and wrapping `u32` hashes.

> `f32` has about seven significant digits.
> Far away from the origin, say a million blocks, that's no longer enough to tell neighbouring voxels apart, and the terrain gets blocky.
> That's far enough for me; if you want to go further, sample in `f64`.

While you're at it, I also implemented a simple _Voronoi_ noise.
It places one pseudo-random feature point in every grid cell, and its value depends on the distance to the nearest feature point: $-1$ at a feature point, rising further away.
We don't need it yet, but we'll use it for ore clusters later.

## Visualizing noise

Before using a noise function to generate a world, it helps to see what it produces.
I made a small standalone program in the `examples` folder that samples a $1024 \times 1024$ grid, maps the noise from $[-1, 1]$ to grey values in $[0, 255]$, and saves the result as an image with the [image](https://crates.io/crates/image) crate.
Run it with `cargo run --example noise` and open `noise.png`.

Keeping this in `examples` makes it a development tool, rather than part of the game.
It quickly reveals problems such as a flat result, visible repetition, a grid pattern, or features at the wrong scale.
If you change the noise code, regenerate the image and compare.

## Testing the noise

An image is useful for checking by eye, but it does not replace automated tests.
I'd recommend writing tests for the important properties of the noise, for example:

- The same seed and position always give the same value.
- A different seed gives a different result.
- Values stay within $[-1, 1]$.
- Sampling a whole chunk gives the same values as sampling each position separately, so chunks line up at their borders.

## Tuning noise

A single noise layer gives broad, smooth shapes.
To add finer detail, we sum several layers, called _octaves_.
Each octave uses a higher frequency and a lower amplitude than the previous one; that adds smaller features on top of the larger ones, like hills with bumps on them.
This is often called _fractal_ noise.
Give each octave its own seed (I simply add the octave's index to the seed), otherwise the layers line up in strange ways.

I bundle all parameters in a `NoiseSettings` struct, independent of the seed:

- `frequency` controls the size of the features, in cycles per block.
  A lower frequency stretches the pattern over a larger area; a higher frequency makes features smaller and more frequent.
  The default of $0.01$ gives a hill about every hundred blocks.
- `octaves` controls how many layers are summed.
- `persistence` is the amplitude multiplier for each successive octave, typically $0.5$.
- `lacunarity` is the frequency multiplier for each successive octave, typically $2$.
- `amplitude` scales the combined noise, for terrain the height variation in blocks.
- `bias` is added at the end, for terrain the base height that the noise varies around.
- `offset` moves the sampled pattern without changing its shape.

Divide the sum of the octaves by the sum of their amplitudes before applying `amplitude` and `bias`.
That keeps the result between $-1$ and $1$, no matter how many octaves you use, so the output lies in $[\text{bias} - \text{amplitude}, \text{bias} + \text{amplitude}]$.

Every octave costs another evaluation of the noise, so start with a small number and only add more if the terrain benefits from the extra detail.
I also give the settings a `noise_type`, so the same settings can be used for OpenSimplex2S or Voronoi noise.

> If you want to measure how fast your noise is, [Criterion](https://crates.io/crates/criterion) is the go-to crate for benchmarks in Rust.
> Benchmark realistic work, such as sampling a whole chunk, rather than a single noise call.

## GPU implementation

Noise generation is a perfect candidate for the GPU.
It parallelizes very well: every sample is independent of all the others, and it's completely separate from the game logic.
However, executing GPU code is not trivial, so we'll save this for chapter 18, when performance becomes a concern.

## Generating terrain

Use the 2D noise as a height map.
For every horizontal world position $(x, z)$, sample the noise to get the height of that column.
It's important to use _world_ coordinates rather than coordinates local to the chunk.
Otherwise, every chunk would start the same pattern again at its own origin, and the terrain wouldn't line up at chunk borders.

I added an `area2` function to `NoiseSettings`, which samples every $(x, z)$ position of a chunk and returns the values in row-major order, at index `x + z * CHUNK_WIDTH`.
It converts the chunk coordinate to the chunk's world-space origin and adds the local position, so adjacent chunks sample adjacent positions.
A function that samples a single position is useful too, for example to find the height at which to spawn the player.

Put the seed and the height settings in a `TerrainConfig` resource.
A seed lets you reproduce the same terrain, while still allowing completely different worlds by changing a single value.
Initialize the resource when building the app, and pass it to the chunk generation.
I use a base height of $20$ blocks and a variation of $10$ blocks, with the default frequency.

For each column, convert the noise value to a voxel height and clamp it to the chunk's vertical bounds.
Make the top voxel grass, the two layers beneath it dirt, and everything below that stone.
That gives us a simple profile, while the surface shape is controlled by the noise.
Add `Stone` to `VoxelType`, and pick its tile from the spritesheet in the texture function.

Finally, spawn the player above the terrain, rather than at a fixed height.
Sample the height at the player's starting position with the same seed and settings, and place the player's feet one block above the surface.
Otherwise you either fall from the sky, or spawn inside a mountain.
