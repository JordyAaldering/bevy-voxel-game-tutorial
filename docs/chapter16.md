# Trees, finally!

Finally, we can start _sprucing_ up our world!
In this chapter, we'll describe a tree in a file, and place trees in the world as a new generation phase.
The tree itself is very simple: a two-block trunk with some leaves on top.
What makes it interesting is that trees can cross chunk borders.

## Describing a structure

A _structure_ is a group of voxels that we place together, like a tree or a house.
We describe one as a list of voxels, each with a position relative to the structure's _origin_ and a voxel type.
For a tree, I put the origin at the bottom of the trunk, so placing the tree at a position on the ground is straightforward.

```json
{
  "voxels": [
    { "pos": [0, 0, 0], "voxel": "log" },
    { "pos": [0, 1, 0], "voxel": "log" },
    { "pos": [-1, 1, -1], "voxel": "leaves" },
    ...
  ]
}
```

Make a `Structure` struct with a list of `StructureVoxel`s, and derive serde's traits for both.
The offsets can be negative (leaves to the left of the trunk), so use `WorldCoord` for them.
By default, serde would write a `WorldCoord` as an object with `x`, `y` and `z` fields, which gets verbose quickly.
With `#[serde(from = "[i32; 3]", into = "[i32; 3]")]` and the two matching `From` implementations, it's written as a short array instead.

Positions that aren't listed are left untouched when the structure is placed, so the tree doesn't carve a box of air around itself.
If a structure _should_ clear something, it can list an explicit `"air"` voxel.

I also gave each voxel an optional `direction`, for blocks that can face a certain way, like a log lying on its side.
It's stored, but not used yet.

Load the structures at startup into a `Structures` resource, from JSON files in `assets/structures`.
I put my tree in `tree.json`.

## A structures phase

Where in the pipeline do we place trees?
After the height phase, because a tree needs to know where the ground is, and before the mesh phase, because the mesh should include the tree.
So we add a `Structures` phase between them.

The hard part is the chunk borders.
A tree near the edge of a chunk has leaves in the neighbouring chunk, and a tree near a corner even reaches the diagonal neighbour.
That gives us two rules:

- A chunk can only place its structures once all eight neighbours have their terrain, otherwise the neighbour's height phase would overwrite our leaves later.
- A chunk can only be meshed once all eight neighbours have placed their structures, because any of them could put leaves into this chunk.

Both are covered by the neighbour requirements from chapter 13: the structures phase requires a radius of 1 with diagonals, and the mesh phase already did.
Our padding function now adds up to two rings, so the load radius automatically grows to keep the visible area the same.

### Where to place trees

For now, I just place two trees per chunk: one in the centre and one at the far corner, so I can see whether trees crossing a border work.
Each tree's origin is one voxel above the terrain height of its column, which we can get from the same noise as the height phase.
We'll place trees properly once we have biomes, in the next chapter.

### Writing into neighbours

A task can't write into other chunks: they live in the world, and the task only has snapshots.
So the structures task only computes _where_ the structures go, and returns a list of origins.
The poll system, which runs on the main thread with mutable access to the world, then places each structure.
For every voxel, it adds the offset to the origin, finds the chunk that contains the result with `chunk_coord()`, and writes into that chunk with `Arc::make_mut`.
Skip voxels outside the world's vertical bounds.

Because the neighbours are guaranteed to exist, a missing chunk here is a bug, so I `expect` it.

The `ChunkGenerationResult` gets a new `Structures(Vec<WorldCoord>)` variant.
I also added the phase to the `Data` variant, because more phases will soon return voxel data, and the poll system should check that the result belongs to the phase the chunk is in.
After placing the structures, advance the phase and notify the chunk and its eight neighbours, just like after the height phase.

> Placing structures on the main thread means it can't be parallelized.
> Writing a few voxels is quick though, and the expensive part, deciding where structures go, still runs in the task.

## Interaction and unloading

Voxel interaction deserves another look.
A voxel is available as soon as its chunk has finished the height phase.
If the player breaks a block near a chunk whose neighbour hasn't placed its structures yet, a tree from that neighbour could still overwrite the edit.
In practice that only happens far away from the player, at the edge of the loaded area, so I accept it for now.
If it bothers you, only allow interaction once the chunk and all eight neighbours have finished the structures phase.

Unloading works like before: dropping the task cancels it, and the chunk resumes from its last completed phase when it's loaded again.
Since structures are placed on the main thread, in one go, a chunk is never left with half a tree.
