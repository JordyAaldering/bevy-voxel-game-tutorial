# Shadows

![](img/chapter24.gif)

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

> The shadow map has eight texels per block, so holes much smaller than that get lost.
> After the edge filtering at the end of this chapter, a hole or a twig thinner than about one texel disappears from the shadow.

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

There are two separate problems here.
Where the sunlight runs almost along a slope, the marching-cubes triangles flip between lit and shadowed, which gives the sawtooth pattern on the mountain.
And everywhere, the shadow edges are soft and wobbly, and they crawl when you walk or as the sun moves, while I want sharp lines for this style.
Both have more than one cause, so let's go through them one by one.

### Surfaces facing away from the sun

So far, the shadow map alone decides whether a surface is lit.
When the light grazes a surface, that depth comparison becomes unreliable: tiny differences in depth decide the result, so neighbouring triangles flip between lit and shadowed.
No constant bias fixes this, because the error grows without limit as the angle gets flatter.

But we don't need the shadow map to tell us that a surface facing away from the sun is dark.
The angle between its normal and the sunlight already tells us: the dot product $N \cdot L$ of the unit normal and the unit direction towards the sun.
If it's zero or less, the surface faces away from the sun, so it's in shadow whatever the map says.
Only surfaces that face the sun still need the shadow map, and for those the comparison is reliable.

Give the chunk material one more binding, the direction towards the sun, and set it in the same system that updates the sun matrix, from the same value the sun camera uses.
In the shader, compute $N \cdot L$, and use a visibility of 0 when it's not positive, whatever the shadow map says.

I use a hard cut-off, which gives a sharp line between lit and unlit that suits the low-poly look.
For now that line follows the triangles of the terrain; we'll come back to that at the end of this chapter.
If you prefer softer shading, you can multiply the sky light by $N \cdot L$ instead, or round it to two or three bands for a toon look.

### A bias that follows the slope

The normal bias of $0.3$ blocks is the same for every surface, but how much a surface needs depends on how the light hits it.
For a surface facing the sun, the depth hardly changes within one texel of the shadow map; at a grazing angle, one texel covers a large range of depths.
So scale the offset by the sine of the angle between the normal and the sunlight, $\sqrt{1 - (N \cdot L)^2}$, and by the size of one shadow-map texel in the world, $2 \cdot 128 / 2048 = 0.125$ blocks.
I use $1.5$ texels times the sine (later $2.5$, see "Sharp edges"), but never less than $0.2$ texels, so surfaces facing the sun get almost no offset and tree shadows stay attached to their trunks.

You can work out the texel size in the shader, from the sun matrix and `textureDimensions`, so it follows the plugin's settings without another binding.
The depth bias stays as it was.

### Tilting the sun's path

The sun orbits in the x-y plane, straight through the top of the sky.
At noon, sunlight runs exactly parallel to every wall, and at sunrise and sunset to every floor.
Every voxel face is aligned with an axis, so that worst case for the depth comparison happens across the whole world at once.

So tilt the orbit around the x-axis; I use 25°:

$$\text{sun direction} = R_x(25°) \, (\sin(2\pi t), -\cos(2\pi t), 0)$$

where $R_x$ rotates around the x-axis.
Sunrise and sunset are still at $+x$ and $-x$, but at noon the sun now stands a little towards $+z$, so it never lines up with block faces.
Minecraft shader packs offer the same thing as a "sun path rotation" setting, for the same reason, and it also gives more interesting shadows.

`Vec3::Z` is no longer perpendicular to the sun's orbit, so it no longer works as the camera's up direction.
Use the normal of the tilted orbit instead: `Vec3::Z` rotated by the same tilt, which is perpendicular to every sun direction.

I put the sun direction in one shared function, used by the sun camera, the new shader binding, and the sun intensity of the sky light.
The sky light uses the height of the tilted direction, so the sky darkens exactly when the shadows say the sun goes down.
The sun now rises a little more slowly, reaching only $\cos(25°) \approx 0.91$ of its old height at noon, so dawn and dusk take a bit longer; at midday the sky is still at full brightness.

### Keeping the shadows still

The sun camera follows the player exactly.
When the player moves, the texel grid of the shadow map moves by a fraction of a texel, so every texel covers a slightly different piece of the world than in the previous frame.
Shadow edges fall on texel boundaries, so they shift back and forth: they crawl.

The fix is to move the camera only by whole texels.
Compute the camera's rotation first, then express the player's position in the camera's own axes, using the inverse of that rotation.
Round the right and up components (x and y) to multiples of the texel size, round the component along the sunlight (z) to whole blocks, and rotate back.
Aim the camera at that snapped position instead of at the player.
A shadow that doesn't move then stays on exactly the same texels from frame to frame.
This is often called a _stable_ shadow map.

The sun causes the same crawl: it moves a tiny bit every frame, which turns the texel grid.
Round the time of day to steps of $0.25°$ of the orbit (1440 steps per day) before computing the sun direction, and use that rounded direction for both the sun camera and the shader binding, so they always agree.
The shadows now jump a tiny bit once per step, instead of crawling all the time.
The sky light can keep using the smooth time of day.
Rounding the distance along the sunlight is harmless, because an orthographic view doesn't change with distance: only the depth range shifts, by at most half a block.
A bonus: the material now only changes when the player crosses a texel or a block, or the sun crosses a step, instead of every frame.

### Sharp edges

Now that the shadow map stays still, I wanted harder edges than PCF gives.
Its four samples, each blending 2×2 texels, smear every edge over about three texels.
My first idea was to replace them with a single `textureSampleCompare`, with the sampler's `min_filter` and `mag_filter` set to `Nearest`, so each comparison reads exactly one texel.

That does give sharp edges, but they're staircases of texels, an eighth of a block wide.
When the sun is low, each texel lands on the ground as a long sliver, about $0.125 / \sin(\text{sun height})$ blocks long, so roughly 0.7 blocks at 10°.
The staircase then turns into a very distinct sawtooth.

![](img/chapter24-sawtooth.png)

The trick is to keep the blur, and then cut it off.
Go back to `Linear` filtering, and take a 3×3 grid of samples, one texel apart, around the lookup, and average them.
Together, they blend the comparisons of the texels up to two texels away, with the nearest weighing most.
That gives a soft ramp where the shadow map changes from lit to shadowed.
Now treat everything above 0.5 as lit, and everything below as shadowed.
The 0.5 line through a blurred staircase doesn't follow the steps, but runs smoothly between them, so a shadow edge at an angle becomes an almost straight line.
Edges that run nearly along the texel grid can still show a slight wave every few texels, but nothing like the sawtooth.
It's the same idea that gives sharp, smooth font outlines from a low-resolution texture.

A plain `step(0.5, visibility)` makes the edge itself jagged on screen, so I use a ramp one screen pixel wide instead:

```wgsl
let h = 0.5 * fwidth(visibility);
let edge = smoothstep(0.5 - h, 0.5 + h, visibility);
```

`fwidth` tells how much a value changes from one pixel to the next, so the ramp is always about one pixel wide, however close or far the shadow is.
The GPU computes it by comparing neighbouring pixels, so WGSL only allows it where all neighbouring pixels run the same code: in _uniform control flow_, not inside an `if` or after an early `return`.
So do the shadow lookup at the top of the fragment shader, for every fragment.
That means no early `return` for surfaces facing away from the sun or outside the sun view any more: compute everything, and pick the result with `select` at the end.
Surfaces facing away from the sun now also pay for the nine samples, but that's still cheap.

Without the snapping from the previous section, the edges would still visibly crawl, which is why the two go together.
At a very low sun, one texel still covers a long stretch of ground, so fine detail of whatever casts the shadow gets lost; the cut-off makes that look like rounded blobs rather than teeth.
If you want more detail, double the resolution to 4096 (four times the memory), or reduce the shadow distance.

How wide should the filter be?
I started with four samples half a texel apart, which removes the stairs.
But at a low sun, the outlines of our low-poly terrain throw long, thin needles and wedges, and those survive a narrow filter.
With the samples one texel apart, anything thinner than about one and a half texels disappears after the cut-off, and corners get rounded, while a tree trunk of about two and a half texels still casts its shadow.
The wider filter also reaches further, so raise the slope-scaled normal bias to match: I use 2.5 texels instead of 1.5.

### Dusk and dawn

Close to the horizon, every one-block step throws a shadow many blocks long.
The zigzag outline of a marching-cubes terrace edge, about half a block, gets stretched along the light by $1 / \sin(\text{sun height})$, ten times at 6°, into long spikes.
That's the true shape of the terrain, so no filter can remove it without also removing tree trunks.

There's also a bigger problem: as soon as the sun sets, every upward surface faces away from it, so $N \cdot L$ makes the land completely dark, while the sky light from the previous chapter is still at a third of its strength.

So fade the shadows out near the horizon: fully there above a sun height of about 15°, gone below about 3°.
I compute this _shadow strength_ on the CPU, with a `smoothstep` between $\sin(3°)$ and $\sin(15°)$ of the sun's height (the y component of its direction), and pass it to the material as another uniform, next to the sun direction.
In the shader, mix the visibility towards 1 by that strength.
Below 3°, there are no sun shadows left: the lighting is just the sky light, like in chapter 23, which also fades out at night.

> I also tried to get rid of the spikes with a separate "shadow sun" that never goes lower than 20°, so shadows stop getting longer.
> It did remove the spikes, but also the long shadows that hills throw across the land in the late afternoon, which are some of the nicest shadows of the day.
> So I accept a few spikes just before the fade.

### The shadow terminator

With sharp edges, a new problem becomes obvious.
When the sun gets low, a whole slope of marching-cubes terrain suddenly goes dark at once, and the edges of shadows on the slopes are a sawtooth.

The cause is the terrain mesh, not the shadows.
Our marching cubes put every vertex halfway along an edge, so the triangles only face a handful of directions: flat, 45°, and the corner diagonals.
A hill that looks like a gentle slope is really a staircase of flat and 45° facets, and thousands of them share exactly the same normal.
So they all cross the line where $N \cdot L$ becomes zero in the same frame.
And at a low sun, each facet of the staircase is shadowed by the step in front of it, which gives the sawtooth.

That line between lit and unlit is called the _terminator_, and this is a well-known problem with low-poly meshes, called the _shadow terminator problem_.
On a smooth surface, the terminator moves gradually as the light moves, and the shadow the surface casts starts exactly at it.
On facets, it jumps from edge to edge.
The usual fix is to light the smooth surface that the mesh approximates instead of the facets: use smooth normals for the lighting, and do the shadow lookup from that smooth surface too.
If you want to read more, see chapter 4, "Hacking the Shadow Terminator", of [Ray Tracing Gems II](https://www.realtimerendering.com/raytracinggems/rtg2/index.html), which is free to download.

You might think of a simpler rule, like letting the shadow move in from the top of a slope.
I tried to think that through, but it breaks as soon as two slopes are stacked: the lower one would get a shadow at its top too.
Smooth normals don't need such a rule, because they follow the actual shape of the terrain.

### Smooth normals for the terrain

Which smooth surface do our voxels describe?
Imagine blurring the solid blocks into a cloud: the cloud is densest inside the terrain and fades out towards the air.
The smooth normal at a vertex points to where the cloud fades fastest, which is the direction of steepest decline.

You can compute that directly as a sum over the solid voxels near the vertex.
Every solid voxel pushes the normal away from itself, and closer voxels push harder:

$$n = \text{normalize}\Big(\sum_{\text{solid } c} w(p - c) \, (p - c)\Big)$$

where $p$ is the vertex, $c$ the centre of a solid voxel, and $w$ a Gaussian weight.
I use a standard deviation of 1 block, and only look at voxels within 2.5 blocks of the vertex along each axis.
If the sum is almost zero, or points away from the facet, fall back to the facet's own normal.

Write these smooth normals into the mesh's normals, in a pass after the mesh is built, so the facet normal can still choose the texture first.
The physics keeps using the flat facet normals.
Each vertex position always gets the same normal, so the normals are now continuous across facets, and the GPU interpolates them smoothly over each triangle.
This needs voxels from the neighbouring chunks, up to 2 blocks past the edge, but the mesher already waits for all eight neighbours, so there are no seams at chunk borders.
When a block near a chunk border changes, the neighbouring chunk needs new normals too.
The light from the previous chapter already remeshes every chunk within its reach, which is much more than 2 blocks, so this needs no extra code.

Only the marching-cubes terrain gets smooth normals; the cube faces of blocks keep their own.
The blur does cost some time when meshing; caching the normal per vertex position keeps that small.

In the shader, use the smooth normal for $N \cdot L$ and for the slope-scaled bias.
But I still want the faceted look of the face shading, so for that, rebuild the flat facet normal in the fragment shader.
The trick: `dpdx` and `dpdy` give how a value changes to the neighbouring pixel, and for a position on a flat triangle, both changes lie in the triangle's plane, so their cross product is the facet normal.

Don't use the world position for this, though.
Far from the origin, from about a thousand blocks out, a 32-bit float can't tell nearby positions apart precisely enough, and the facet normal turns noisy.
The position relative to the camera stays small and precise.
Bevy doesn't pass one to the fragment shader, but you can rebuild it from the pixel's coordinate and depth with `frag_coord_to_ndc` and `position_ndc_to_view`:

```wgsl
let view_position = position_ndc_to_view(frag_coord_to_ndc(in.position));
let facet = direction_view_to_world(cross(dpdx(view_position), dpdy(view_position)));
```

Flip it if it disagrees with the smooth normal, since its sign depends on the winding and the screen orientation.
Like `fwidth` in the shadow lookup, `dpdx` and `dpdy` need uniform control flow, so compute the facet normal at the top of the fragment shader too.

### Lifting the lookup off the staircase

The smooth normals fix the popping, but the shadow map still contains the staircase.
A facet that the smooth surface says is lit can still be shadowed by the facet in front of it.

So for the shadow lookup, move the receiver further along the smooth normal, by up to half a block, which lifts it above the staircase.
Only terrain needs this; on flat ground or a tree it would detach the shadow from whatever casts it.
The shader can tell the difference without any flag: where the smooth normal and the facet normal disagree, we're on a facet of the staircase, and where they agree, we're on a cube face, flat ground, or a model.
I ramp the extra offset in from about 1° to 9° of disagreement, and use whichever offset is larger, this one or the slope-scaled bias.

Shadows on slopes can now shift by up to half a block, but I prefer that over the sawtooth.

> A long slope with one uniform gradient still goes dark all at once when the sun passes its angle.
> That's physically right: then the top edge of the slope casts its shadow onto the terrain below it.

What smooth normals can't fix is the outline of the terrain itself: a terrace edge that zigzags, seen from above, still casts a zigzag shadow.
The only fix for that is smoother geometry, for example placing the marching-cubes vertices based on a blurred density instead of halfway along each edge.
That changes how the terrain looks from chapter 19 on, so I'll leave it as it is for now.
