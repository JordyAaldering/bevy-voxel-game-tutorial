# Mesh structures

Our trees are made of cubes, which looks out of place on the smooth marching-cubes terrain.
Instead, let's place a proper 3D model: the Kenney survival kit comes with a few nice trees.
Trees will not be the only models we want to place, so we build something more general: a _mesh structure_.
Later, the same system can place bushes, a workbench, or a bed.

A mesh structure is rendered as a model, but it still lives in the voxel world.
The player should collide with a tree trunk, should not be able to place a block inside it, and should be able to chop it down.
So, the voxel world needs to know which voxels a model takes up: its _footprint_.

## Describing mesh structures

All mesh structures are described in a single file, `assets/meshes.json`:

```json
"oak": {
  "name": "Oak",
  "preview": "kenney-survival-kit/Previews/tree.png",
  "variants": ["kenney-survival-kit/Models/tree.glb", "kenney-survival-kit/Models/tree-tall.glb"],
  "scale": 3.0,
  "rotation": "random",
  "voxels": [[0, 0, 0], [0, 1, 0], [0, 2, 0], [0, 3, 0]]
}
```

The key, `oak`, is how biomes and save files refer to it; `name` is what the player sees.
A structure can have several _variants_ of its model, from which one is picked whenever it is placed.
They share one footprint, so the variants should be of a similar size.
The preview image is shown in the inventory.

There are two kinds of rotation.
Something like a tree looks more natural when every tree is rotated slightly differently, so a `random` structure gets any rotation.
But a workbench should face the player that placed it, so a `fixed` structure is rotated by a multiple of 90 degrees.
Because a random rotation can be any angle, its footprint cannot rotate along with it.
So, the footprint of a randomly rotated structure may only contain voxels straight above or below its origin.
We check this with a `debug_assert` when loading the file.
The footprint of a fixed structure simply rotates with the model.

Neither the variant nor a random rotation is chosen by a random number generator.
Instead, both come from a hash of the world seed and the origin, just like where we place structures in the first place.
That way, a tree looks the same whether it is generated, placed by hand, or part of a larger structure.
And we don't need to save these values.

## Pointing to the origin

How does the voxel world know that a voxel is part of a tree?
We add a fourth category to our packed `VoxelType`: _occupied_.
An occupied voxel is invisible, so the mesher skips it and faces next to it are drawn, and it lets light through.
But it is solid: the player collides with it, and blocks cannot be placed inside it.

When the player hits one of these voxels, we need to find the tree it belongs to.
We still have 13 bits of payload left, so we use them as a pointer.
It's not a pointer to memory, an index into a list, or an entity: those would all become invalid after saving and loading the world.
Instead, each occupied voxel stores the _offset to the origin_ of its structure.
Four bits for each axis gives offsets from -8 to 7, and leaves one bit for later.
This means the footprint of a mesh structure is limited to a few voxels around its origin, which is plenty for trees and furniture.

Finding the tree is now simple: add the offset to the voxel's position to get the origin.
The chunk that contains the origin owns the structure, and saves it together with its voxels.
Note that the other voxels of the footprint can lie in a neighbouring chunk.

## Rendering

The scenes of the models are not saved; we derive them from the chunk data, just like the chunk meshes.
Whenever a chunk entity is spawned, or its mesh structures change, we spawn and despawn scenes until they match its data.
The scenes are grouped under a single child entity of the chunk, so they disappear together with the chunk.
Every tree reuses the same loaded model, so the model is only loaded once.

## Breaking trees

The footprint of a tree is only its trunk, which is much thicker than the actual model.
If we break whatever occupied voxel the player is looking at, a tree breaks even when you click next to it.
Luckily, Bevy can cast a ray against the triangles of a mesh: `MeshRayCast`.
We use it in two steps:

1. Cast a ray against the models of mesh structures, and remember the distance to the closest hit.
2. Walk through the voxels with our existing raycast, up to that distance, and skip occupied voxels.

If the voxel ray finds something before the model, the player is looking at a voxel.
Otherwise, they are looking at the model, and breaking it removes the structure and clears all of its occupied voxels.
Because the voxel ray now goes through occupied voxels, we also need to check that a block is only placed in air.

The `TargetFinder` from chapter 8 is the place for these two steps, because the highlight, breaking and placing all use it.
Its `find` function now returns an enum: either a voxel, or the origin of a mesh structure.
`MeshRayCast` is a system parameter as well, so the `TargetFinder` can use it.

What happens to a tree when you dig away the ground below it?
For now, it simply floats.

## Placing mesh structures

Mesh structures appear in the creative inventory next to the voxels.
Until now, an `InventoryItem` was just a `VoxelTypeItem`; now it becomes an enum, which is either a voxel or a mesh structure.
Both are small and `Copy`, because a mesh structure is referred to by its index.

Biomes place mesh structures in the same way as voxel structures, so the plains now grow oak trees and the mountains grow spruce trees.
A biome cannot decide which way a fixed structure should face, so only randomly rotated ones can be placed by a biome.
Fixed structures can still appear in the world as part of a voxel structure.

## The structure editor

The structure editor can now place mesh structures too.
A saved structure lists them separately from its voxels, and only stores the rotation of fixed structures; occupied voxels are never saved.
Load a structure with a tree in it, and the tree may look different in the world than in the editor.

The editor now works for chapter 22 and later, rather than only for a single chapter.

## Debugging

Occupied voxels are invisible, which makes them hard to debug.
The debug gizmos have a new option, `occupied`, that draws every occupied voxel around the player, with a line to the origin it points to.

## Implementation steps

1. Add `assets/meshes.json` with an oak and a spruce, and load it into a `MeshStructures` resource. Validate that every footprint fits in the offset, in every rotation.
2. Add the occupied voxel category, with an `OriginOffset` payload of four bits per axis. It is transparent but solid, and blocks movement.
3. Store `MeshInstance`s (key, origin, and quarter turns) in the chunk that contains their origin, and save them with the chunk.
4. Add `place_mesh` and `remove_mesh` to the voxel world. They write and clear the occupied voxels, update the owning chunk's instances, and mark the chunk so its scenes are updated. Add a `PlaceMesh` and a `RemoveMesh` variant to `BlockEdit` that call them.
5. Spawn a scene for every instance under a `Mesh structures` child of the chunk. Derive the variant and random rotation from the seed and the origin.
6. Place mesh structures from biomes, and as part of voxel structures. Voxel structures leave occupied voxels alone.
7. Cast a ray against the models before the voxel raycast, for highlighting, breaking, and placing.
8. Turn `InventoryItem` into an enum with a voxel and a mesh structure variant, and use the preview image as the icon of a mesh structure.
9. Save and load mesh structures in the structure editor, and make it build for every chapter from 22 onwards.
10. Add a debug gizmo for occupied voxels.
