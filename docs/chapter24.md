# Shadows

In the previous chapter, we replaced Bevy's lighting with our own voxel lighting, and lost shadows along the way.
Sky light already darkens caves and the ground under overhangs, but it's the same all day, and it doesn't know where the sun is.
I want the voxel terrain and the marching-cubes terrain to cast shadows based on the time of day, the direction of the sunlight.

That alone might not be too hard; it seems that [bevy_voxel_world](https://crates.io/crates/bevy_voxel_world) already has something like it, so we can learn from it.
However, we also need shadows from meshes, like trees, and eventually from entities like the player.
How do we achieve this?
It doesn't need to be perfect, but a blocky shadow for a tree would look bad: it really needs to follow the shape of the mesh.

> This chapter is still a work in progress.
> The shadows work, but they haven't been tuned yet.

## Shadow mapping

The classic technique for this is [_shadow mapping_](https://learnopengl.com/Advanced-Lighting/Shadows/Shadow-Mapping), which is also what Bevy uses for its own lights.
The idea is simple:

1. Render the scene from the light's point of view, but only keep the depth: how far the nearest surface is from the light, for every pixel.
   This is the _shadow map_.
2. When drawing the scene normally, compute for every pixel where it would be in the light's view, and compare its depth with the shadow map.
   If the shadow map has something closer to the light, something is between this pixel and the sun, so it's in shadow.

Because the shadow map is just a render of the actual meshes, a tree's shadow has the shape of the tree's actual canopy, without us projecting any geometry onto the terrain.
We keep our voxel lighting as the only lighting model, and use the shadow map only to dim the sky light.
Block light from a glowing block should still shine in the shadows.

## The sun view

The sun is infinitely far away, so its rays are parallel.
That's what an _orthographic_ projection does: no perspective, objects don't get smaller with distance.
Spawn a second `Camera3d` with an `OrthographicProjection` for the sun.

We can't render shadows for the whole loaded world, and we don't need to: shadows far away are hardly visible.
So the sun camera only covers a box around the player, a _shadow distance_ to each side (I use 128 blocks).
Use `ScalingMode::Fixed` with a width and height of twice the shadow distance, and a depth range of the same size.
I put both the shadow distance and the resolution of the shadow map (2048 by 2048) as settings on a `SunShadowPlugin`.

The camera shouldn't produce an image, only depth:

- Give it `RenderTarget::None` with the size of the shadow map, so it has no colour target.
- Add a `DepthPrepass`, so Bevy renders the depth of everything it sees.
- Give it a lower camera `order` than the player camera, so it renders first.

### Following the sun

Every frame, move the sun camera so it looks along the sunlight at the player.
The sun orbits in the x-y plane, using the same time of day as the sky light:

$$\text{sun direction} = (\sin(2\pi t), -\cos(2\pi t), 0)$$

where $t$ is the fraction of the day.
At midnight the sun is below the player, at noon it's straight above, and in between it's on the $+x$ or $-x$ side.
Place the camera one shadow distance from the player, in the direction of the sun, and point it at the player with `looking_at`.

There's a catch with `looking_at`: it needs an "up" direction, and the usual `Vec3::Y` is parallel to the view direction at noon and midnight, which makes the rotation undefined.
The sun never moves along z, so `Vec3::Z` works as a fixed up direction for the whole orbit.

### Copying the depth

Bevy renders the camera's depth into a texture it manages itself, and throws it away after the frame.
We need it in our chunk shader, and wgpu can't render into and sample from the same depth texture in one pass.
So after the sun camera's prepass, I copy its depth into a persistent `Depth32Float` image of our own.
That copy happens in the render world: a system in the `Core3d` schedule, ordered after `Core3dSystems::Prepass` and before `Core3dSystems::MainPass`, records a texture copy for the sun camera only.

## Choosing what casts shadows

What should the sun camera render?
Bevy has [`RenderLayers`](https://docs.rs/bevy/latest/bevy/camera/visibility/struct.RenderLayers.html) for this: a camera only sees entities that share one of its layers.
Everything is on layer 0 by default.
Put the sun camera on layer 1, and give everything that should cast shadows both layers 0 and 1, so the player camera still sees it too.

Be careful: render layers aren't inherited by children.
Bevy compares the layers of the camera with those of the entity that has the `Mesh3d`, so the layers must go on the mesh entities themselves:

- For chunks, that's the voxel-mesh and terrain-mesh children from chapter 19.
  Give them both layers when they're spawned.
  Remeshing replaces the mesh behind the existing handle, so they keep their layers.
- For mesh structures and other models, the meshes are deep inside a scene hierarchy, and they only appear once the scene has loaded.
  I watch for new `Mesh3d` entities with an `Added<Mesh3d>` query, and give them both layers if one of their ancestors is a mesh structure, or has a `SunShadowCaster` marker.
  Adding the marker to an existing hierarchy tags all meshes in it at once.

The sun camera has its own view frustum, so Bevy's normal culling makes sure it only renders the chunks and models near the player.

### Leaves

A leaf texture with holes should cast a shadow with holes, not a solid square.
Bevy's depth prepass already handles this for a `StandardMaterial` with `AlphaMode::Mask`: it discards the transparent pixels, just like the normal pass.
We set the chunk material to `AlphaMode::Mask(0.5)` in chapter 20, so our transparent blocks already cast the right shadows.
Models from glTF files carry their own alpha mode, so cutout leaves on a model will work the same way.

## Sampling the shadow map

Our chunk material from the previous chapter gets three new bindings: the shadow map, a _comparison sampler_ for it, and the sun camera's view-projection matrix.
The matrix converts a world position into the sun camera's clip space; compute it from the sun camera's `Transform` and `Projection` every frame, and only update the material when it actually changed.
The material is created before the sun camera exists, so start with a 1 by 1 placeholder image and replace it once the real one is there.

In the fragment shader:

1. Move the fragment's world position a little along its normal, and multiply it by the sun matrix.
2. Convert the result to texture coordinates, and the depth in the sun view.
3. If it's outside the sun view, it's further away than the shadow distance, so treat it as fully lit.
4. Otherwise, compare its depth with the shadow map using `textureSampleCompare`.

A comparison sampler doesn't return the stored depth, but whether the comparison passes, as 0 or 1.
Better still, with linear filtering the GPU compares four neighbouring texels and blends the results, which softens the edges of shadows for free.
I take four such samples around the position and average them, which is called _percentage-closer filtering_ (PCF).

Bevy uses _reverse-Z_ depth: near is 1 and far is 0.
So a surface closer to the sun has a _larger_ depth, and a fragment is lit when its depth is greater than or equal to the stored depth.
Set the sampler's comparison function accordingly.

### Shadow acne

Without care, surfaces shadow themselves: the shadow map has a limited resolution, so a surface is sometimes just behind its own depth in the shadow map.
That gives a striped pattern called _shadow acne_.
The two usual fixes, which I use both of:

- A _normal bias_: move the position a little away from the surface, along its normal, before projecting it (I use $0.3$ blocks).
- A _depth bias_: move the compared depth a tiny bit towards the sun.

Too much bias and shadows detach from the objects that cast them, which is called _peter-panning_; that's something to tune.

## Applying the shadow

Finally, multiply the sky light by the shadow visibility before combining it with the block light:

$$\text{level} = \max(\text{block}, \text{sky} \cdot \text{sun intensity} \cdot \text{visibility})$$

Only the sky light is dimmed, so glowing blocks still light up the shadows.
The minimum brightness, face shading, and fog are applied afterwards, as before, so shadows never become pitch black.

## Debugging the shadow map

When something's wrong with shadows, it's very hard to tell what from the shadows alone.
So I added a debug view that replaces the game view with the raw contents of the shadow map: black where nothing was rendered, and brighter for surfaces closer to the sun.
It's a `DebugShaderSettings` resource with a mode, `Normal` or `SunDepth`, that you can switch in the editor's resources tab.
In `SunDepth` mode, a full-screen post-process pass draws the shadow map over the player camera's image.
See the [post-processing example](https://bevy.org/examples/shaders/custom-post-processing/) for how to set up such a pass.

## Artefacts

The shading does not quite look right yet.

![](img/chapter24-artefacts1.png)

![](img/chapter24-artefacts2.png)

### 1. Artefacts on slopes: the shader has no N·L term

At the moment the shadow map alone decides whether a surface is lit. When the light runs almost along a slope, the depth comparison becomes unstable: tiny depth differences decide the result, so neighbouring triangles flip between lit and shadowed. That's the sawtooth pattern on the mountain in your screenshots. A constant bias can't fix it, because the error grows without limit as the angle gets flatter.

The usual fix is to stop asking the shadow map about surfaces whose angle already answers the question. A surface facing away from the sun is in shadow, whatever the map says:

```wgsl
let n_dot_l = dot(normalize(in.world_normal), sun_dir);
let facing = step(0.0, n_dot_l);           // hard edge
// or a couple of toon bands: floor(n_dot_l * 3.0) / 3.0
shadow_visibility = facing * sun_shadow_visibility(...);
```

The shadow map then only has to handle surfaces that face the sun, where it's reliable. Grazing triangles switch cleanly at a sharp line along the terrain's shape, which suits a low-poly look. `sun_dir` can be a new uniform, or you can read it from the matrix you already pass in: for an orthographic projection it's `normalize(vec3(m[0][2], m[1][2], m[2][2]))`.

### 2. The bias doesn't adapt to the angle

`SUN_SHADOW_NORMAL_BIAS = 0.3` is the same for every surface. The usual approach is to scale it by the texel size (2·128/2048 = 0.125 blocks) and by `sqrt(1 - n_dot_l²)`, which is the sine of the angle between the surface normal and the sun. Surfaces facing the sun then get almost no offset, so tree shadows stay attached to the trunk. Grazing surfaces get more offset, but fix 1 already removes most of those.

### 3. The sun moves exactly through the block axes

`sun_from_player` keeps the sun in the x-y plane, passing straight overhead. At noon every vertical wall is lit at exactly 90° (the worst case), and at sunrise and sunset every floor is. Tilting the orbit by about 20–30° around X means it never lines up with block faces. Minecraft shader packs offer this as a "sun path rotation" setting for the same reason, and it also gives more interesting shadows.

### 4. Wobbly edges: the shadow map shifts every frame

- **Moving.** `follow_player` puts the sun camera at the player's exact position, so the shadow map grid shifts by part of a texel every frame and every edge crawls. Rounding the camera position to whole texels in light space (multiples of 0.125 blocks along the camera's right and up axes) makes shadows stay still while you walk. This is the standard "stable shadow map" technique.
- **Time of day.** The sun's angle also changes a little every frame, which causes the same crawl. Updating the angle in small steps (for example every few seconds, or every 0.25°) makes shadows jump occasionally instead of crawling constantly. For a stylised look this usually looks better.

### 5. Soft edges: the filtering blurs them

`sample_sun_visibility` takes four bilinear 2×2 comparisons spaced 0.75 texels apart, so each edge blurs over about 3 texels (around 0.35 blocks). For sharp lines:

- Use a single `textureSampleCompare` tap.
- Set `mag_filter`/`min_filter` to `Nearest` in `sun_depth_image` for fully hard edges.

Without fix 4 this turns the blur into crawling stair-steps, so do them together. If 1/8-block steps look too coarse, use 4096 or shrink `shadow_distance`.

**Optional extra:** to make the stair-steps match the block textures' pixels exactly, snap the world position you look up to the texture's texel grid (e.g. 1/16 block) before the lookup. On marching-cubes slopes that's fiddly, so I'd only try it after the rest.
