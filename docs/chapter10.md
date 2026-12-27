# Generating the world

So far we've only generated a fixed $3 \times 3$ grid of chunks.
However, what we want is an infinite world.
Of course, we cannot generate the entire, infinite world all at once.
Instead, we only generate the chunks within some distance of the player, and get rid of chunks the player has walked away from.

## Spawning chunks around the player

Remove the startup system that spawned the nine chunks, and replace it with a system in `Update` that spawns the chunks around the player.

The world doesn't need to know about the player for this, only around which position it should load chunks.
Add a `ChunkLoadCentre` resource that holds that position, as an `Option<Vec2>` with the x and z coordinates, and let the player code copy the player's position into it every frame.
It starts as `None`, and until someone sets it, we don't spawn or despawn any chunks.
In chapter 13 we'll make use of this to load chunks before there even is a player.

Find the chunk the player is standing in: add a `ChunkCoord::from_position` that floors the player's x and z and divides them by `CHUNK_WIDTH`, with `div_euclid` again for negative positions.
Then loop over a square of chunk coordinates around that chunk, and spawn every chunk that is within the load radius and isn't loaded yet.
I use a radius of $7$ chunks.

What exactly is "within the radius"?
A square is the simplest, but the player then sees much further along the diagonals than straight ahead.
A circle is fairer, but I found it cuts off a bit too much at the corners.
I settled in between, with a _rounded square_ (a [superellipse](https://en.wikipedia.org/wiki/Superellipse)): a point is inside when $|x|^n + |z|^n \le r^n$.
With $n = 2$ that's a circle, and the larger $n$, the more it looks like a square; I use $n = 4$.

Compare against the _centre_ of each chunk, not its origin corner, and against the player's actual position rather than the chunk they're in.
Otherwise the loaded area is shifted towards one corner and jumps whenever the player crosses a chunk border.
Express the radius in chunks, but convert it to world units (multiply by `CHUNK_WIDTH`) before comparing, so it doesn't depend on the size of a chunk.

Every new chunk is marked with `NeedsRemesh`, and from there the meshing of chapter 8 takes over.

## Despawning distant chunks

If the player has been exploring for a while, many chunks will still be around that the player can't even see.
Whenever a chunk is some distance away from the player, we despawn it.

The despawn radius should be slightly larger than the spawn radius.
Otherwise, a chunk right at the border would be spawned and despawned over and over while the player walks back and forth.
This trick is called _hysteresis_.
A padding of half a chunk is a good starting point; I keep it in a separate constant so it can be tuned.
Use the same rounded-square shape for both, or the corners of one shape stick out of the other.
(I initially used a circle for despawning, which made the corner chunks spawn and despawn every frame.)

Just like the `NeedsRemesh` component, add a `NeedsDespawn` marker, also in a sparse set.
One system marks every chunk outside the despawn radius, and removes the marker again if the player comes back in range.
A second system then despawns the marked entities, for which Bevy has a single command: `commands.despawn_all::<With<NeedsDespawn>>()`.
Splitting it like this means other systems can react to a chunk that is about to be despawned, which we'll need once we start saving chunks.
Chain the three systems: spawn, mark, despawn.
Put them in a new `ChunkSystems::Load` set, and use `configure_sets` to run it after `ChunkSystems::Edit`.
The system that updates the `ChunkLoadCentre` runs before this new set, so the world always uses the player's latest position.

What about the chunk's data in the `VoxelWorld`?
I keep it, and only clear the entity stored in the `ChunkData`.
When the player comes back, the chunk is spawned again from the existing data, so any blocks you broke are still broken.
That does mean memory keeps growing the more you explore.
Once we save chunks to disk, in chapter 14, we could drop the data of despawned chunks and load it again when needed; so far I haven't needed to.
A chunk is now only _loaded_ if its data exists **and** it has an entity, so update the check in the spawn system accordingly.

> The mesh is a component of the chunk entity, so despawning the entity also drops its mesh handle, and Bevy frees the mesh asset once no handle refers to it.

## Tracking state of despawned chunks

Although we don't have any stateful voxels yet, like furnaces or crops, now is a good point to discuss how we'll deal with them in the future.
This is the kind of stuff you need to think about sooner rather than later, because it might influence your design.
(In this case it won't.)

I remember watching a [video](https://youtu.be/YIDbhVPHZbs) about how Terraria handles this.
When a chunk is unloaded, they store the state of all the voxels in that chunk.
When the chunk is loaded again, they adjust the timers of all voxels based on how long the chunk was unloaded.
At least, that's what I assumed based on the video.
Turns out, the video was wrong (its title has been changed accordingly).
That just goes to show you shouldn't blindly trust the first bit of information you find.

Still, the approach is valid and elegant, and can work very well here.
A crop that needs ten minutes to grow, and was unloaded for twenty, is simply fully grown.
It won't work for more complicated systems, like mob farms or redstone circuits, which depend on each other while they run.

## More efficient meshes?

Not implemented yet, but now might be a good point to think about mesh simplification.
When faces of the same voxel type are adjacent, like a flat area of grass, they can be merged into a single larger quad.
This is often called _greedy meshing_, and it can drastically reduce the number of vertices.
The catch is that a merged quad needs a repeating texture, which doesn't work out of the box with a texture atlas.
I'll leave it for now, since our meshes aren't a bottleneck yet.
