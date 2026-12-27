# Creating a player character

![](img/chapter07.gif)

Adding a first-person player, and especially the necessary physics, might seem daunting.
But it turns out that it's not actually as scary as it sounds in our simple voxel world.
Our world is a grid of axis-aligned boxes, and the player is a box too, which makes collisions a lot simpler than in a general physics engine.

## Looking up voxels

First, we'll need some convenience functions.
For the physics, we'll definitely want to be able to look up arbitrary voxels in the world.
Until now, we only had a chunk coordinate and a voxel coordinate local to that chunk.
The player moves through the whole world, so add a third coordinate type: `WorldCoord`, the coordinate of a voxel in world space.
Its fields are `i32`, because the world extends in the negative directions too.

A world coordinate converts to the other two:

- The chunk that contains it: divide x and z by `CHUNK_WIDTH`.
- The local coordinate within that chunk: the remainder of that division.

Watch out for negative coordinates again.
Ordinary division rounds towards zero, so voxel $-1$ would end up in chunk $0$.
Use `div_euclid` and `rem_euclid` instead, which give chunk $-1$ and local coordinate `CHUNK_WIDTH - 1`, as we want.
We don't place chunks vertically, so y remains unchanged; just check that it is within `0..CHUNK_HEIGHT`.

Then add a `get_voxel(WorldCoord) -> Option<VoxelType>` function to the world.
It returns `None` when y is out of bounds or the chunk doesn't exist.
Also add a function `is_solid`, which uses `get_voxel` to determine whether a voxel is solid.
For now, a voxel outside the world isn't solid: the player can walk off the edge and fall forever.

While you're at it, it's convenient to also implement `Add<Direction>` for `WorldCoord`, like we did for the other coordinates, and a `Display` for debugging.
We'll need both in the next chapter.

## Multiple game modes

For debugging, it is useful to retain the ability to fly around, so add a `GameMode` enum resource to switch between _spectator_ and _survival_ mode.
Like we did for toggling cursor grabbing, add a system that switches the game mode when a key is pressed.
I use the F key, and only allow switching while the game is focused.

Also add two small functions, `is_gamemode_survival` and `is_gamemode_spectator`, that take `Res<GameMode>` and return a `bool`.
A function like that can be used as a [run condition](https://bevy.org/examples/ecs-entity-component-system/run-conditions): `system.run_if(is_gamemode_survival)`.
We'll use these two throughout this chapter to only run the movement systems of the current game mode.
I put the resource and the toggle in a `GameModePlugin`, which takes the starting game mode as a setting.

## The player entity

It's time to replace our mere camera with an actual player.
We define two new components, `Player` and `PlayerCamera`.
Both are just marker components for now: `Player` identifies the entity that moves around, and `PlayerCamera` the camera that belongs to it.

A player also has a certain width and height, which we define as constants.
I chose $0.6$ and $1.8$ respectively, making the player slightly less than two blocks tall.
For the physics calculations, it makes sense to put the player's origin at their feet, but how do we then position the camera at the player's eyes?
For this, we nest the camera as a _child_ of the player entity, putting its local y translation at the chosen eye height (I use $1.6$).
A child is an entity that is attached to another entity (its _parent_), and its position and rotation are relative to the parent entity.
That is, if an entity is at y position $5$, and its child is locally at y position $2$, the child is at a global y position of $7$.

In our player scene, the player entity gets the `Player` component and its `Transform`.
Remove the `Camera3d` and `looking_at` from it: the player entity no longer controls the vertical rotation of the camera.
(If it did, it would be like bending your entire body to look up or down, rather than just your neck.)
The child, which you add with `Children [ ... ]` in the `bsn!` scene, gets the camera, the `PlayerCamera` marker, and a transform at eye height.
Move the camera's other components, like the projection and `Msaa::Off`, to the child as well.

![Two players with their origin at the feet. Left: only the camera at eye height rotates to look up. Right: the whole player tilts around its feet.](img/chapter07-camera-child.svg)

> Bevy warns about a child with visibility components whose parent has none. Giving the player an `InheritedVisibility` silences that warning.
> It doesn't matter yet, since the player has no model, but it will once we give it one.

### Updating the look system

Movement can remain unchanged for now, but we need to update the look system.
When looking horizontally, we want to rotate the parent player entity, but looking up and down should only rotate the child camera entity.

First, we need to modify the arguments of the system.
We need two different transforms: the player's and the camera's.
This is where the two marker components come into play.
For the camera, rather than `Single<&mut Transform, With<Camera3d>>`, we require that it has a `PlayerCamera` component and that it does not have a `Player` component: `(With<PlayerCamera>, Without<Player>)`.
For the player we invert these filters.
Bevy refuses to run a system with two queries that could mutably access the same component of the same entity, so the `Without` filters aren't optional: they prove to Bevy that the two queries are disjoint.

Horizontal rotation remains the same, but now apply it to the player rather than the camera: `rotate_y` rotates around the world's up axis.

We'll improve the vertical rotation by clamping it, so the player cannot look so far up or down that the view flips over.
To clamp the rotation, we need to decompose the camera's rotation into yaw, pitch, and roll; pitch is the one we want to clamp.
Looking at [an example](https://bevy.org/examples/camera/camera-orbit), we can achieve this with `to_euler(EulerRot::YXZ)`.

> Why `EulerRot::YXZ`? A rotation can be split into three rotations in many ways, depending on the order of the axes.
> `YXZ` first rotates around y (yaw), then around the _rotated_ x axis (pitch), and finally around the rotated z axis (roll).
> That's exactly how a first-person camera is built: turn around, then look up or down.
> In this order, the pitch we get back is the angle we want to clamp, and it doesn't get mixed up with the yaw.

Adjust the pitch by the mouse delta, and clamp the result between a minimum and maximum pitch.
The pitch is in radians, so $\pi / 2$ looks straight up.
I use a slightly lower value of $1.4$.
Finally, replace the camera's rotation with a new quaternion, by inverting the decomposition with `Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)`.

## Input and physics

For physics, we need to separate player input from the physics calculation.
We **must** read input every frame, in `Update`, because a key that is pressed and released between two checks would be missed.
But physics is typically run in the [`FixedUpdate`](https://bevy.org/examples/movement/physics-in-fixed-timestep/) schedule, which runs a fixed number of times per second, independent of the frame rate.
That keeps the simulation the same on a slow and a fast computer: a jump doesn't get higher just because your frames are shorter.

So, the input system only records what the player wants to do, in a `PhysicsInput` resource: a `Vec2` for horizontal movement (from WASD), and booleans for jumping (space) and crouching (left shift).
The physics systems in `FixedUpdate` read that resource.

Be careful with `is_focused` here.
If the input system stops running while a key is held down, the resource still says that key is pressed, and the player keeps walking.
So add a second system that resets the resource to its default, no input at all, and run it whenever the input system doesn't.
The run condition can be negated for that, with `not(is_focused)`.

This is also where the `GameState` from chapter 2 becomes useful.
Only run the physics systems `in_state(GameState::Playing)`, next to the condition for the game mode.
When you press Escape in mid-air, the player now hangs there until you click to continue, and then keeps falling at the same speed as before.

Remove the old spectator movement system that moved the camera directly; spectator movement becomes a physics system too.

I put the physics in a `PhysicsPlugin`, with the movement speed and jump strength as settings.
They end up in a `PhysicsConfig` resource that derives `Reflect` and `InspectorOptions`, so you can tune them from the inspector while playing.
The plugin also holds a `PhysicsState` resource with the player's velocity and whether they are standing on the ground.

> Strictly speaking, velocity is a property of the player, and would be a component on the player entity.
> There's only one player, and I don't know yet what mobs will look like, so I keep it simple with a resource for now.

### Spectator movement

Spectator movement simply moves the player in the direction of the input, relative to where the player is facing: `right()` and `forward()` of the player's transform for the horizontal input, and the world's up axis for jumping and crouching.
Normalize the direction, so diagonal movement isn't faster, and multiply it by the speed and `time.delta_secs()`.
In `FixedUpdate`, the delta is the fixed time step.
Spectators ignore collisions, so they can fly through the terrain.

### Survival movement

In survival mode, the input sets the horizontal velocity: the normalized direction times the movement speed.
When no direction is pressed, stop the horizontal movement immediately.
Vertical velocity is different: gravity decreases it a little every step (I use $20$ blocks per second squared, which is a bit more than real gravity, but feels better).
A jump sets the vertical velocity to the jump strength, but only if the player is grounded.

Then we move the player, and here comes the trick that makes voxel collisions easy: we move along **one axis at a time**.
If we moved diagonally in one go and ended up inside a block, we'd have to figure out from which side we came.
When we only move along x, a collision can only be in the x direction, and the fix is obvious: move back to the edge of the voxel.

For each axis:

1. Move the player along that axis by its velocity times the time step.
2. Compute the player's bounding box: from the feet up to the player's height, and half the player's width to every side.
3. Find the voxels at the _leading face_ of the box, the side the player is moving towards.
   Floor the face's coordinate on the moving axis, and loop over every voxel the box covers on the two other axes.
4. If any of those voxels is solid, put the player flush against it: for example, when moving in $+x$ into the voxel at $x$, the player's position becomes $x$ minus half the width.
   Set the velocity on that axis to zero.
5. If the collision was downwards, the player is grounded.

Reset `grounded` to `false` before moving, so the player is only grounded when the last step actually landed on something.

There's one subtle edge case.
When the player stands exactly on a block, its feet are at an integer y, say $5.0$.
Its head is at $5.0 + 1.8$, and its side at, for example, $3.0$ when it's pushed against a wall.
Flooring $3.0$ gives $3$, the voxel _beyond_ the edge that we're only touching.
To avoid treating touching as overlapping, subtract a tiny epsilon from the maximum edges of the box before flooring them (I use $0.001$).
Don't do this for the minimum edges: there, subtracting would move the lookup into the voxel behind the face.

> The order of the axes matters a little.
> I move along x, then y, then z.
> Other orders work too, but you might notice slight differences when sliding along a corner.

### Plugins

Implementing collections of data and systems as a plugin is a good way to keep your code organized and to separate concerns.
Turning what we have so far into a plugin is straightforward, and the [documentation](https://bevy.org/learn/quick-start/getting-started/plugins) explains how to do it.
Add the game mode plugin and the physics plugin to the app, and walk around your tiny world!
