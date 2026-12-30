# Scaling voxel types

We only have grass, dirt, and stone, and for trees we'll at least need logs and leaves.
My spritesheet doesn't have a leaf texture, so I need to replace it anyway.
Rather than creating another spritesheet, now is a good time to split the spritesheet into separate images.
I switched to a texture pack with a separate image per texture, and added a bunch of other types while I was at it: ores, bricks, sand, snow, glass, and a few more.

_But I thought separate images were bad for performance?_

They are, but we have a secret weapon: [`TextureAtlasBuilder`](https://docs.rs/bevy/latest/bevy/image/struct.TextureAtlasBuilder.html).
Until now, we used a `TextureAtlasLayout` for a spritesheet that already existed.
The builder instead takes separate images and packs them into a single atlas image while the game starts.
It's a bit more work now, but it makes adding new voxel types much easier, without giving up any performance: the GPU still only sees a single texture.

Another problem is that leaves might be see-through.
We'll ignore that for now, and just pick a texture that isn't transparent.
Solving this is actually quite tricky, and needs some shader work, so it'll have to wait for a later chapter.

## More voxel types

Add the new variants to `VoxelType`.
Append them at the end, so the existing variants keep their index, and saved chunks stay valid.

`VoxelType` must remain an enum without fields.
Every voxel of every chunk is stored as one, and fields would blow up the memory of a chunk.
(A chunk has $32 \times 64 \times 32 = 65536$ voxels, so every byte per voxel costs 64 KiB per chunk.)
Anything else we want to know about a voxel type, like its textures, belongs in a table indexed by the type: `voxel as usize`.
For that, it's handy to have a `VoxelType::ALL` constant that lists all variants.

## Describing the faces in TOML

Rather than hardcoding which texture each face uses, describe it in a TOML file, `assets/voxels/voxels_ch15.toml`, next to the images.
(Good thing we just implemented serialization...)

```toml
[grass]
top = "grass"
bottom = "dirt"
sides = "dirt_grass"

[dirt]
all = "dirt"

[log]
top = "trunk_top"
bottom = "trunk_top"
sides = "trunk_side"
```

The keys are `all`, `top`, `bottom`, `sides`, `front`, `back`, `left` and `right`, and the values are image names without the `.png` extension.
The most specific key wins: the face itself, then `sides` for the four side faces, then `all`.

Some blocks have alternative looks, like the two kinds of coal ore in my texture pack.
Instead of a face description, such a voxel lists `variants`, each of which is a regular face description:

```toml
[stonecoal]
variants = [{ all = "stone_coal" }, { all = "stone_coal_alt" }]
```

Variants are a property of the texture, not of the voxel type.
`StoneCoal` stays a single `VoxelType`, so the chunk format and the game logic don't change.

Which variant should a voxel show?
If we picked one at random while meshing, the voxel would change its look every time its chunk is remeshed.
Instead, use a hash of the voxel's world position, modulo the number of variants.
That's deterministic, so a voxel keeps its look when its chunk is remeshed or reloaded, and we don't need to save anything.
Use the same variant for all faces of a voxel, so a block never mixes looks.

### Parsing it with serde

Derive `Deserialize` for `VoxelType`, with `#[serde(rename_all = "lowercase")]`, so the TOML table keys map directly onto the variants.
Also derive `Hash` and `Eq`, so it can be the key of a map.

The face description becomes a `FaceSpec` struct, with an `Option<String>` field per key.
Mark it `#[serde(deny_unknown_fields)]`, so a typo like `"sids"` is an error rather than silently ignored.
Give it a `resolve(direction)` function, which picks the most specific entry for a face.

An entry is either a face description, or a list of variants.
That's an [untagged enum](https://serde.rs/enum-representations.html#untagged) in serde: it tries each variant in order, and picks the first one that fits.
The whole file is then a `HashMap<VoxelType, ...>`. In chapter 19, this table is split into `blocks` and `terrain` and moves to `voxels.toml`.

## Building the atlas

At startup, in the same system that creates the chunk material:

1. Read and parse `voxels_ch15.toml` with `toml::from_str`.
2. For every solid voxel type, every variant, and every direction, resolve the image name.
   A missing voxel type or face is an error.
   Collect the unique names in a `BTreeSet`, which gives them a deterministic order.
3. Load each image.
4. Add every image to a `TextureAtlasBuilder` and call `build()`.
   This returns the `TextureAtlasLayout`, a `TextureAtlasSources`, and the combined `Image`.
5. `TextureAtlasSources::texture_index` gives the index of each image in the layout.
   Store the indices in a lookup table, indexed by voxel type, variant, and direction: `Vec<Vec<[usize; 6]>>`.

Why not use the `AssetServer` for the images?
The asset server loads in the background, but the builder needs the pixels right now, and the atlas has to be ready before the first chunk is meshed.
So I read the files myself with `std::fs::read`, decode them with `Image::from_buffer` (in sRGB, with `ImageSampler::nearest()`), and add them to `Assets<Image>` myself.
It's only a few dozen tiny images, so blocking at startup is fine.

Put the layout and the lookup table in a `VoxelAtlas`, with a `texture(voxel, direction, variant_seed)` function.
This replaces the hardcoded `VoxelType::texture` function and the atlas constants.
Use the atlas image as the material's `base_color_texture`, instead of the spritesheet.

The mesh tasks need the atlas too, so I store it in a resource as an `Arc<VoxelAtlas>`, and give each task a clone of the `Arc` rather than of the whole atlas.

Errors in the TOML or missing images are mistakes in our assets, not something a player can fix.
I return them as a `Result` with a descriptive message, and panic with it at startup, so I immediately know what's wrong.
