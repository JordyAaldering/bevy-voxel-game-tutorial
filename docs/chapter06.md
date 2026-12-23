# Multiple voxel types

![](img/chapter06.png)

Now we'll add another voxel type: dirt, how exciting.
In the chunk generation, make only the top layer grass, and the rest dirt.
Rather than simply giving our new voxel type another colour, we'll start using textures instead.

You might already know that small sprites are often bundled into a single file, a _spritesheet_.
There are good reasons for this, some of which were also important considerations in the chunk's construction:

- _Memory locality:_ separate textures are scattered through memory; combining them into a single file puts them together.
- _Batching:_ it is often more efficient to send a bunch of data to the GPU at once, rather than many small pieces.
- _Draw calls:_ a material has one base colour texture, so separate textures would mean separate materials, and every material is another draw call.

In chapter 3 we already learned that meshes use _UV coordinates_ to map parts of a larger texture onto the mesh.
Read that chapter again if you need to brush up.

## Using the texture

Find or make a spritesheet with some voxel textures you like, and put it in the `assets` folder in the project root.
Bevy looks for assets there by default.
I'm using the one below, which is 9 tiles wide and 10 tiles high.

![A spritesheet of 9 by 10 voxel textures, among them grass, dirt, stone and several ores.](img/spritesheet.png)

For pixel-art textures you'll probably want to enable nearest-neighbour texture filtering.
Otherwise, Bevy blends neighbouring pixels together, and your crisp pixels become a blurry mess.
This is configured by the `ImagePlugin`, which is part of the `DefaultPlugins` bundle.
We can override a plugin of a bundle with `set`, passing in a new `ImagePlugin` with the desired settings.
In this case, `DefaultPlugins.set(ImagePlugin::default_nearest())`.

Next, we need to load the texture and use it to create the chunk material.
We already create that material in a `PreStartup` system, so we'll load the texture there.
To gain access to the `assets` folder, add the `AssetServer` resource to the system's parameters.
The asset server loads a file from the `assets` folder with `load`, and immediately returns a `Handle<Image>`.
The image itself is loaded in the background; Bevy shows the material once it's ready, so we don't have to wait for it.

Replace the plain colour material with a `StandardMaterial`.
Its field `base_color_texture` defines which texture to use.
It expects an `Option`, so wrap the handle returned by the asset server in `Some`, and fill the remaining fields with `..default()`.
There's [a bunch of other fields](https://docs.rs/bevy/latest/bevy/prelude/struct.StandardMaterial.html) to adjust how the material looks.
In particular, you might want to play around with `perceptual_roughness` and `reflectance` to make voxels less smooth and shiny.
I use $0.9$ and $0.1$ respectively.

## Getting the right UV coordinates

If we were to use the new material as-is, with the same UV coordinates as before, every face would show the entire spritesheet:

![Voxels that each show the full spritesheet, shrunk onto every face.](img/chapter06-uv.png)

We need some way to map from a tile in the spritesheet to UV coordinates for the mesh.
For this we need two things: the total number of columns and rows in the spritesheet, and the coordinate of the tile we want to use.
Create a `TextureAtlas` and `TextureAtlasCoord` struct to store this information.
UV coordinates are normalized between 0 and 1, so we don't need to know the texture's size in pixels.

Then, create a function on the atlas that returns the four `Vec2` UV coordinates of a given tile.
First, determine the normalized width and height of each tile, assuming all tiles are equally sized.
That is, the fraction of space each tile occupies horizontally and vertically.
For example, in a spritesheet of $2 \times 4$ tiles, those fractions are $0.5$ and $0.25$ respectively.

Using these sizes, we can determine the **top-left** corner of the requested tile: multiply the tile's column by the tile width, and its row by the tile height.
(Remember that the y-axis is flipped in UV coordinates: $v = 0$ is the top of the image.)

From the corner and the tile size we know all four corners.
Remember to return them in the same order as the vertices of a quad.
In my case, that is bottom left, bottom right, top left, top right.
The bottom corners therefore get the larger $v$ value.

Finally, change `add_quad` of the mesh builder to take these four UVs as an argument, instead of always covering the whole texture.

## Directional faces

Grass is unique, because it looks different from the top than it does from the sides or the bottom.
We can't just return the same texture atlas coordinate based only on the voxel type; we also need to know which face of the voxel we're rendering.
Implement a function `texture` for `VoxelType` that additionally takes a `Direction` and returns the appropriate `TextureAtlasCoord`.

For the bottom of the grass block we want to use the same texture as the dirt block.
In my spritesheet, that's the tile in column 7 of row 5: `TextureAtlasCoord { x: 7, y: 5 }`.
Add a case for the sides and the top, and fill in the appropriate coordinates for any other voxel types you have so far.

We never build faces for air, so we should never reach this function for air.
Make that explicit with `unreachable!()`, so a bug panics loudly instead of showing some random texture.

In the mesh function, the loop over the voxels now also needs the voxel type, so we can ask it for the texture of each visible face and pass the resulting UVs to `add_quad`.

## Bevy's built-in texture atlas

`TextureAtlas` and `TextureAtlasCoord` were useful for explaining, but Bevy actually has a built-in type for this: `TextureAtlasLayout`.
Perhaps you saw it in the [Bevy introduction](https://bevy.org/news/introducing-bevy).
From the next chapter onward, I use Bevy's type instead of our own, and if you want, you can already replace ours now.

Instead of a coordinate, it uses a single index to identify a tile.
Tiles are numbered row by row, so we can convert our coordinates to an index with `x + y * COLUMNS`.
(Watch out: it's the number of _columns_, not rows, because each row we skip contains one tile per column.)

A layout for a grid of equally sized tiles is created with `TextureAtlasLayout::from_grid`.
It takes the size of a single tile in pixels, the number of columns and rows, and optionally padding and an offset between tiles, which we don't need:

```rust
TextureAtlasLayout::from_grid(UVec2::splat(TILE_SIZE), COLUMNS, ROWS, None, None)
```

The layout then contains a pixel `URect` per tile in `textures`, and the size of the whole image in `size`.
Dividing a tile's `min` and `max` by the size gives its UV coordinates.
Because both are computed from the same tile size, the UVs are correct even if the tile size doesn't match the image exactly; only the proportions matter.

Check out [this example](https://bevy.org/examples/ui-user-interface/ui-texture-atlas) and [the documentation](https://docs.rs/bevy/latest/bevy/image/struct.TextureAtlasLayout.html) to see what else you can do with it.

> If you see thin lines between voxels, the GPU is sampling a few pixels of the neighbouring tile at the very edge of a face.
> Shrinking the UV rectangle of every tile by a tiny amount (I use a hundredth of a pixel) fixes this.
