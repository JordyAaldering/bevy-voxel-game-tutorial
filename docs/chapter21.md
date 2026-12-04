# Structure editor

TODO: trees should always be 'save as' always, not overwrite the loaded file
TODO: should be possible to build below the origin.

Trees look a bit weird in our marching cube terrain, because they are made of cubes.
Later, we'll replace them with a mesh, but that would mean we no longer have any structures.
So, before replacing them, it would be nice to have some other structures in the world, like houses.
Already for trees, editing the JSON directly was cumbersome, image how bad it would be for more complicated structures.
So, let's make a _structure editor_.

You could implement different types of editor.
Perhaps you want an editor that behaves like 3D modelling software, where you can move around the camera and place blocks.
Or perhaps it would be better for your workflow if the editor is more like a 2D tilemap editor, where you can only edit one layer at a time.
For me, the most natural approach would be to have the editor behave similar to the game itself, where you can move around and place blocks in 'creative mode'.

For this, we need to add a new binary to our project, which will be the structure editor.
This editor needs a creative mode player, which can fly around and place blocks.
It needs some way to save and load a structure from a file.
Because the origin is important for determining where the structure is placed in the world, we also need to show this point.

The editor reuses the game's player, physics, inventory, hotbar, raycasting, voxel meshing,
and block placement systems. It uses a small egui top menu bar without the docked inspector,
hierarchy, resources, or alternate editor camera. The editor runs the existing voxel world
plugin in an empty-world mode, which supplies air-filled chunks instead of generating terrain.

Run the editor with:

```sh
cargo run --bin structure_editor
```

It starts in spectator mode with one log block at the structure origin. Press **E** to
choose a voxel and use the mouse to place or remove voxels. The menu at the top of the
screen provides **New**, **Load**, and **Save** actions. The existing **F4**, **F3**,
and **F2** shortcuts remain available as alternatives. The coloured gizmo marks the origin.

Select **Air** in the creative inventory and click a hotbar slot to assign it. Air cells
are shown as blue wireframe boxes, and they remain selectable like solid voxels. Removing a
solid voxel or placing Air creates an explicit air entry in the structure. It is different
from an unspecified coordinate: when the structure is later placed in the game, the explicit
air cell clears whatever terrain or blocks already occupy that location. Left-click an air
cell to remove that explicit entry.

Structures are saved in the same JSON format as the files in `assets/structures`, so a
file saved by the editor can be loaded directly by the game.

## Placing multiple structures

Biomes define a set of structures and a placement strategy for each one. A structure
asset can be a voxel structure or a mesh; for now, placement supports a density
per surface column:

```json
"structures": [
  {
    "asset": { "voxel": "house" },
    "placement": { "density": 0.001 }
  }
]
```

The plains and desert use `house.json`, while the mountains and other biomes can
configure a different set. Trees are no longer a biome-wide special case.
