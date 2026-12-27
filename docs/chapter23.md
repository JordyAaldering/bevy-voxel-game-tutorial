# Lighting

Until now, our world has been lit by a single directional light, the sun.
That's fine on the surface, but caves are just as bright as an open field, and there's no way to light up the dark.
In this chapter, we'll calculate our own _voxel lighting_: light that spreads from light-emitting blocks and from the sky, through air, and gets weaker with every step.
Then we bake it into the meshes, and let a shader apply it.

If you want to see how others do this, have a look at how [bevy_voxel_world](https://crates.io/crates/bevy_voxel_world) handles lighting.

## The idea

Naively, we could for each light in the world, including the sun, trace the light from its source outward, slightly decreasing the brightness at every step until no light is left.
However, that's expensive, and a world can have a lot of lights.
We need to think carefully about how we can design this efficiently.

As with many things, we want to do as much of the lighting as possible per chunk, so chunks can be lit in parallel.
Then, within each chunk, we want to do as many computations at the same time as possible, with the smallest memory footprint possible.
If we're smart about choosing the maximum distance a light can reach, and the size of each chunk, we can make a `u64` hold exactly one bit for each voxel in a row.
Then, with bit operations and masking, we can compute the light of an entire row of 64 voxels with a single operation.
(And, because it's all just arithmetic, it also opens the door to vectorization.)

The chunk size also limits how far the brightest light can reach, if we want to limit the dependencies between chunks.

## The mental model

Although we'll implement it differently, it helps to first think about how lighting works in more natural terms.
To determine how far each light reaches, each light does a _breadth-first search_.
It starts at a strength of, say, $7$, and spreads that light to all neighbouring voxels that let light through.
Those get a strength of $6$, and from all voxels we've reached so far, we again spread to all new neighbours.
We repeat this until no light strength is left.

```text
. . . 4 . . .        # = wall
. . 4 5 4 . .        . = unlit
. 4 5 6 5 4 .
4 5 6 7 6 5 4        7 = the light source
. 4 5 # # # .
. . 4 # . . .        the wall blocks the light,
. . . # . . .        so the corner behind it stays dark
```

Where the light of two sources overlaps, a voxel simply gets the strongest of the two.

## Bit operations

Now let's turn that around.
Instead of tracking a strength per voxel, we track a single bit per voxel: is it lit _so far_?

A _light map_ holds one bit per voxel.
Each row along the x-axis is one `u64`, so spreading light one voxel along x is a shift: `row << 1 | row >> 1` lights the neighbours on both sides of every lit voxel at once.
Spreading along y and z is an OR with the rows above, below, in front and behind.
Then, an AND with an _open_ map, the voxels that let light through, removes the light that went into walls.

To get the strengths back, we iterate.
We count down from the strongest level to $1$, and in each iteration:

1. Add the sources whose strength is the current level.
2. Every voxel that is lit now, but wasn't before, gets the current level: `lit & !previous`.
3. Grow the lit area by one voxel in all six directions.

A source only joins once the countdown reaches its strength.
By then, the light of stronger sources has spread exactly as far as their extra strength, so all light in the map always has the same strength, and we never have to store it in the bits.
This is why we don't have to worry about a light's strength in the bit operations.

This approach means that, no matter how many lights we add, performance remains the same: one source or a hundred cost the same number of bit operations.
We can also stop early, once nothing grows any more and there are no weaker sources left to add.

## Neighbours

Light doesn't stop at chunk borders.
To account for light produced by other chunks, we compute the light in a larger area around our chunk.
This introduces some duplicate work, but it means we can do everything in one step.
Otherwise, we would need to bleed light across chunk borders afterwards, and because light can follow paths through several chunks, that would need an unknown number of iterations.
Besides, that's just much more complicated.

If the brightest light can reach at most $N$ blocks, we need to look $N - 1$ blocks beyond the edges of our chunk for lights that can potentially reach into it.
Our chunk width $W$ is 32 voxels, which gives us an area of $W + 2 (N - 1)$ voxels to compute.
If we pick a maximum strength of $17$ (that is, the source itself has strength 17, and its immediate neighbours 16), then $32 + 2 \cdot 16 = 64$ fits a row perfectly in a `u64`.
After the computation, we only keep the middle 32 voxels of each row; we throw the rest away.

I only pad horizontally.
Chunks span the full height of the world, so there's nothing above or below them.

Put a compile-time assertion on this, so changing `CHUNK_WIDTH` or the maximum light level breaks the build rather than the lighting:

```rust
const _: () = assert!(CHUNK_WIDTH + 2 * PAD == 64);
```

The padding reaches 16 voxels into each of the eight neighbours, so lighting needs all of them.
Gather the open voxels and the sources from the chunk and its neighbours into the light maps.
A missing neighbour is simply left fully closed, so no light comes from it.

> The outermost rows of the padding are never grown into: light that far away can never reach our chunk.
> Only a source of full strength there could, and those are still read as input.

I order the rows as `z * CHUNK_HEIGHT + y`, so the rows above and below a row are right next to it in memory.

## Two kinds of light

There are two kinds of light, and we keep them separate:

- _Block light_ comes from blocks that emit light.
  Give `BlockType` a `light_level` function that returns the strength of a block's light, if it emits any.
  For testing, I made the cotton blocks glow at different strengths.
  Remember that a light source is solid, but it must let its own light out, so sources count as open.
- _Sky light_ comes from above.
  Essentially, every voxel that can see the sky gets full-strength light.
  That's again a row operation: walk from the top of the world down, and AND every row with the open row above it.
  The result is a single "source" map at full strength, which spreads into caves and under overhangs with the same flood fill.

Why keep them separate?
Because the sky changes during the day, while block light doesn't.
If they were combined, every chunk would have to be relit whenever the sun moves.

The result of a chunk's lighting is a `ChunkLight` with a block and sky level per voxel.
Store it in the `ChunkData`, but don't save it: it's easy to recompute, so loaded chunks go back to the lighting phase.

## A lighting phase

The lighting is a new phase, between structures and meshing.
I could have done it as part of the mesh phase, but a separate phase separates concerns, and it's easier to see in the telemetry whether lighting or meshing is taking more time.

- Lighting waits until all eight neighbours have placed their structures, because their trees and houses reach into this chunk and block light.
- Meshing waits until all neighbours are lit, because faces at the border sample the light of the voxel in front of them, which may be in a neighbour.

That adds another ring to the load radius padding.

### Edits

Breaking or placing a block can change the light up to 16 voxels away.
So an edit sends every chunk whose light map contains the edited voxel back to the lighting phase: the chunk itself, and the neighbours within 16 voxels of the edit.

An edit can happen while a lighting task is still running, on an old snapshot.
To catch that, give each `ChunkData` a `light_version`, which every edit increases.
A lighting task remembers the version it started with, and when it finishes with an outdated version, we throw the result away and light the chunk again.
A mesh that finishes after its chunk was sent back to lighting is still shown, but it doesn't advance the phase, so the chunk is meshed again with the new light.

## Putting light in the mesh

We make blocks lit by adding the light to the mesh.
For a block face, use the light of the voxel in front of the face: the face is lit by the air it looks into.
The block itself is solid, so it has no light of its own.

Depending on the style you want, a face can either get the same light on all four vertices, or you can average the light of the neighbouring voxels at each corner for smooth lighting.
I went for the first, which fits the blocky style.

The meshes have no attribute for light, but they do have a second, unused, set of UV coordinates: `Mesh::ATTRIBUTE_UV_1`.
It holds two floats per vertex, exactly what we need: block light and sky light, divided by the maximum level so they're between 0 and 1.

### Marching cubes

How do the marching cubes play into this?
The terrain voxels themselves are solid, so they're unlit, just like blocks.
A marching-cubes triangle doesn't look into a single voxel, so I give each cell the brightest light of its eight corner voxels.

There's one case to be careful with: the ambiguous faces from chapter 19.
We chose to connect diagonally opposite terrain voxels, so the mesh is closed there, and light shouldn't pass through either.
In the light maps, terrain voxels are simply solid, so that matches.
If you chose to leave a gap between them instead, light would leak through where the player sees a wall.

## Rendering the light

Now we need a shader that actually uses the light.
Bevy lets us extend the `StandardMaterial` with an [`ExtendedMaterial`](https://docs.rs/bevy/latest/bevy/pbr/struct.ExtendedMaterial.html), which keeps everything of the standard material and replaces only the shader stages we want.
See the [extended material example](https://bevy.org/examples/shaders/extended-material/) for how to set one up.
I register the material in a small `LightPlugin`.
Our extension has a single uniform: the `sun_intensity`, between 0 at night and 1 during the day.

The fragment shader reads the two light levels from the second UV set and combines them:

$$\text{level} = \max(\text{block}, \text{sky} \cdot \text{sun intensity})$$

Because the sun only scales the sky light in the shader, day and night never require relighting or remeshing; updating one uniform is enough.

The baked light replaces Bevy's lighting entirely: the shader doesn't call `apply_pbr_lighting`.
Combining them doesn't work well: without a directional light, Bevy only has a dim ambient light, so even full-strength light looks dark.
Adding the sun back would light up cave walls deep underground, and overlap with our sky light.
So the final colour is simply

$$\text{texture colour} \times \text{brightness} \times \text{face shading}$$

- The brightness falls off exponentially with the level: every level lower is a bit darker, down to a minimum, so caves aren't pitch black.
- The face shading replaces the shading a sun would give, so the edges of blocks stay readable: a fixed factor per face direction, $1.0$ on top, $0.8$ and $0.7$ on the sides, and $0.6$ at the bottom.
  Marching-cubes terrain blends between these through its normals.

Call `main_pass_post_lighting_processing` at the end, so fog and similar effects keep working.
The trade-off is that we lose real-time shadows and specular highlights: the `perceptual_roughness` and `reflectance` of the material no longer do anything.
Shadows are the subject of the next chapter.

### Time of day

Remove the global illumination from the scene, and add a `SkyPlugin` with a `TimeOfDay` resource: the fraction of the day, from 0 at midnight to 0.5 at noon, and how many seconds a full day takes.
Derive `Reflect` and register it, just like the `InputSettings` in chapter 2, so you can change the time in the inspector.
I also gave it a `paused` field, to stop the sun while the game goes on.
A system advances it every frame, but only `in_state(GameState::Playing)`, so the sun stands still while the game is paused.
Another computes the sun intensity and writes it into the material.
That one runs in every state, so if you change the time in the inspector while the game is paused, you see the result immediately.
I base the intensity on the height of the sun, $-\cos(2 \pi \cdot \text{fraction})$, with a smoothstep around the horizon, so dusk and dawn are a gradual transition.
Only update the material when the intensity actually changed, because changing a material asset makes Bevy upload it to the GPU again.

## Future directions

### Coloured light

For coloured light, we can run the flood fill separately for each channel: red, green and blue.
That triples the cost, but the algorithm stays exactly the same.

### Tinted glass

Glass could only let through specific colours.
And if glass dims (part of) the light, it can hold the light back for a few iterations before letting it through.
