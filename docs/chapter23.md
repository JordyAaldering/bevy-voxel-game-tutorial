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

# Future directions

## Coloured light.

For coloured light, we can split the calculations for each channel (R, G, and B).

## Dimmed and coloured glass

Only let through specific colours, if glass dims (part of) the light, hold it for some iterations.
