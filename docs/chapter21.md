# Structure editor

Trees look a bit weird in our marching-cubes terrain, because they're made of cubes.
In the next chapter, we'll replace them with a 3D model, but that would mean we no longer have any structures.
So, before replacing them, it would be nice to have some other structures in the world, like houses.
Editing the TOML by hand was already cumbersome for a tiny tree; imagine how bad it would be for a house.
So, let's make a _structure editor_.

You could make many different kinds of editor.
Perhaps you want an editor that behaves like 3D modelling software, where you orbit the camera around the structure and click to add blocks.
Or perhaps it fits your workflow better if the editor is more like a 2D tile-map editor, where you edit one layer at a time.
For me, the most natural approach is to have the editor behave like the game itself: you fly around and place blocks, just like in a creative mode.
That also means we can reuse almost everything we've built so far.

## A second binary

The structure editor is a separate program, so add a second `[[bin]]` to `Cargo.toml`, with its own `main` in `src/structure_editor.rs`:

```toml
[[bin]]
name = "structure_editor"
path = "src/structure_editor.rs"
```

Run it with `cargo run --bin structure_editor`.

> In the repository, the editor only runs with chapter 22 or later selected.

It reuses the game's player, physics, inventory, hotbar, raycasting, meshing, and block placement.
What it doesn't need is the terrain, the docked editor from chapter 12, or the telemetry.
Like a chapter file, the editor's main file declares the shared modules it needs and adds their plugins; it only adds a few systems of its own.
It also repeats the lists of block and terrain types, so keep those the same as in the game.
The game's own main file doesn't change in this chapter: the changes to the game are all in the shared modules.
Start the player in spectator mode, so you can fly; `GameModePlugin::spectator()` does that.

### An empty world

The editor needs a world to build in, but without terrain.
I gave the `VoxelWorldPlugin` an `empty_world()` constructor.
In that mode, it spawns a few chunks around the player that are filled with air and immediately ready for meshing, instead of running the generation phases.

> Using chunks for this is honestly overkill: we just need a little space to build in.
> But it means placing, breaking, raycasting and meshing work exactly like in the game, without writing any of it again.

There's also no terrain to wait for, so the editor shouldn't start in `WorldGeneration`.
Add the state with `insert_state(GameState::Playing)` instead of `init_state`, which lets you choose the first state.
The transition that spawns the player then never happens, so let the player plugin also spawn the player in `Startup`, but only if the game is already `in_state(GameState::Playing)` by then.

## Editing a structure

The structure's origin is the world origin.
It's important, because it determines where the structure ends up when it's placed in the world: the origin is placed one block above the surface.
So we need to see it: I draw three coloured gizmo lines through it, one along each axis.
A new structure starts with a single log at the origin, so you have something to build on.

Building works exactly like in the game: pick voxels from the creative inventory (E), put them in the hotbar, and click to place or break.

### Explicit air

Remember from chapter 16 that voxels a structure doesn't list are left untouched when it's placed, while an explicit `"air"` voxel clears whatever is there.
For a house, you want explicit air inside, so the house isn't filled with terrain where it's placed on a slope.
So the editor must be able to place air, and show where it is.

- Add an `Air` item to the creative inventory, only in the editor (I made that a `CreativeInventorySettings` resource with a `show_air` flag).
- Keep the positions of explicit air in a set, in an `ExplicitAirBlocks` resource.
  Placing air adds a position; placing anything else there removes it.
  The system that applies the `BlockEdit`s is a good place to keep this set up to date, but only do it in the editor: in the game, a broken block is just air.
- Breaking a solid voxel also turns it into explicit air, because you probably removed it on purpose.
- Breaking explicit air removes the entry, so the position is unspecified again.
- Draw each explicit air position as a blue wireframe box, and make the raycast hit them as if they were solid, so you can select and remove them.

## Saving and loading

A small egui menu bar at the top of the window gives us three actions: _New_, _Load_, and _Save_, with F4, F3 and F2 as shortcuts.
For the file dialogs, I use the [rfd](https://crates.io/crates/rfd) crate, which opens your operating system's native dialog.

- Save collects every non-air voxel from the world, plus the explicit air, as positions relative to the origin, and writes them in the same TOML format as `assets/structures`.
  Take the explicit air from the set, because in the chunks it's ordinary air.
  The dialogs show TOML files, and the first save asks for a file name; later saves overwrite the same file.
- Load clears the world, and places the voxels of the chosen file around the origin.
- New clears the world, and places the single log again.

Because the format is the same, a structure saved by the editor can be used by the game right away.

There are a few limitations I haven't solved yet:

- Save overwrites the file you loaded, so it's easy to accidentally overwrite the tree when you meant to start a new structure from it.
  A "save as" would be better.
- The origin is at the bottom of the world, so you can't build below it.
  For a house with a basement, that's a problem.

## Placing multiple structures

Now that we can make more structures, the world should be able to place them.
Until now, a biome had a `tree_density`, and the tree was a special case.
Instead, each biome gets a list of structures, each with a placement strategy.
Add each placement inside the corresponding `[[biomes]]` entry with a nested `[[biomes.structures]]` table:

```toml
[[biomes.structures]]
asset = { voxel = "house" }
placement = { density = 0.0001 }
```

The `asset` says which structure to place.
I made it an enum: `voxel` refers to a TOML file in `assets/structures` by its name, and `mesh` will refer to the 3D models of the next chapter.
The placement strategy is also an enum, so we can add others later, like "at most one per chunk" or "only near water".
For now, there's just `density`: the probability per surface column, decided by a hash of the position like before.
Give each structure in a biome's list a different salt for the hash, otherwise structures with the same density would always be placed together.

Load every TOML file in `assets/structures` at startup into a map from name to `Structure`.
The structures phase now returns a list of `PlacedStructure`s, each with its asset and origin, and the poll system looks up and places each one.

I gave the plains and the desert houses.
The trees are gone for now: they'll come back as models in the next chapter.
