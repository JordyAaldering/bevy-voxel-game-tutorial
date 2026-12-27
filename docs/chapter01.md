# Setting the scene

![A simple scene, containing just a voxel.](img/chapter01.png)

Before we can start working with voxels, we need to set up our Bevy project.
Bevy makes breaking API changes roughly every three months, so follow the [quick start](https://bevy.org/learn/quick-start) to get your project up and running with the latest version.
Make sure your Cargo configuration is set up correctly; you don't want to spend hours waiting for compilation.
Besides the settings recommended by Bevy, you should enable dynamic linking.
You do that by enabling the `dynamic_linking` feature of the `bevy` dependency in `Cargo.toml`, or by running with `cargo run --features bevy/dynamic_linking`.
It only speeds up development builds; leave it off when building a release for other people, because otherwise the game needs the Bevy library next to it.

> If compiling still takes too long, you can go a step further with nightly Rust; this is optional, because all code in these chapters also works on stable.
> Add a `rust-toolchain.toml` file with `channel = "nightly"` under `[toolchain]`.
> Then copy the settings for your system from Bevy's [`config_fast_builds.toml`](https://github.com/bevyengine/bevy/blob/main/.cargo/config_fast_builds.toml) to `.cargo/config.toml`, and uncomment the nightly flags of your system; the file explains what each of them does.
> You can also leave out most of the debug info, so there's less to link: with `debug = "line-tables-only"` under `[profile.dev]` in `Cargo.toml`, you still get line numbers in backtraces.

## The gameplay loop

Bevy uses _schedules_ to determine when systems run.
The most common schedules are `Startup`, `Update`, and `FixedUpdate`.

- `Startup` runs once when the app starts,
- `Update` runs every frame, and
- `FixedUpdate` runs at a fixed time interval, which is useful for things like physics.

Bevy also provides schedules that run before and after these, such as `PreUpdate` and `PostUpdate`, and plugins can introduce their own schedules too.
The order in which systems run can be a source of bugs, especially when systems depend on one another.
When your project gets more complicated, think carefully about the ordering of systems.

## Spawning the scene

We can't do much until we can look around and move through our world.
We'll start with a simple scene: a camera we can move, a ready-made Bevy cuboid, and a global light so we can actually see something.

The modern approach to spawning a scene in Bevy is to use [Bevy Scene Notation](https://taintedcoders.com/bevy/bsn).
Our scene is very simple, though, so you can also create a system for spawning each entity with `Commands::spawn`.
Whichever approach you choose, create separate functions for spawning the camera, directional light, and voxel.

With the old approach, a system for spawning entities looks like:

```rust
fn cube(mut commands: Commands) {
    commands.spawn((
        // Components
    ));
}
```

With BSN, we replace `spawn` with `bsn!`, which takes a list of components and spawns an entity with them.
Note that we no longer need to pass `Commands` as an argument, because BSN handles that for us.

```rust
fn cube() -> impl Scene {
    bsn! {
        // Components
    }
}
```

A scene function is not a system by itself, so we can't add it to a schedule `add_systems(Startup, cube)` directly.
Calling `.spawn()` on it, as in `add_systems(Startup, cube.spawn())`, turns it into a system that spawns the scene.
A scene function can also take arguments, such as the position of the camera: `fn player(position: Vec3) -> impl Scene`.
Then `player.spawn()` no longer works, because the function needs an argument.
Instead, spawn it from a regular system with `commands.spawn_scene(player(position))`.

The camera and the input systems we write in the rest of this chapter all belong to the player.
I put them in their own `player` module, so the crate root stays short.
The next chapter explains plugins, which is how I add such a module to the app.

### The camera

The camera entity needs `Camera3d` and `Transform` components.
Optionally, you can add a `Name` component for debugging.
Use the default camera component, but place the transform slightly above, behind, and to the right of the voxel so the camera isn't inside it.
I use $(1.5, 2.0, 4.0)$; remember that the z-axis points towards the viewer, so "back" means a larger z (more on that below).
If you're unsure how to construct these components, use your IDE's autocompletion or consult the documentation.
We can make the camera look at the voxel with `Transform::looking_at`, so no rotational maths is required.
Also disable MSAA by adding the `Msaa::Off` component, because it will cause artifacts once we sample a voxel atlas in later chapters.
To adjust the field of view or other camera settings, add a `Projection::Perspective` component and inspect its values.

### Global lighting

The directional light needs `DirectionalLight` and `Transform` components.
We use mostly the default directional light settings, but enable `shadow_maps_enabled` so we can see shadows.
Shadows are expensive, so it is best to aggressively limit the number of lights that cast shadows.
The position of the transform doesn't matter, but the rotation does.
To create a transform with a specific rotation, we can use `Transform::from_rotation`.
Rotations are represented as quaternions: four-dimensional vectors that can represent any rotation in 3D space.
Quaternions are hard to understand, but we can construct one from x, y, and z angles using `Quat::from_euler`.
It takes the rotation order (`EulerRot::XYZ`) first, followed by the three angles in radians.
Any rotation that makes the light shine down at an angle works; I use `6.0` and `-6.0` around x and y, and `0.0` around z.

If lit surfaces show stripes or speckles of shadow, you're seeing _shadow acne_: the surface wrongly shadows itself.
The `shadow_depth_bias` and `shadow_normal_bias` fields of `DirectionalLight` push the shadow test slightly away from the surface to fix this.
I set them to `0.05` and `1.0` (the defaults are `0.02` and `1.8`), but tune them until your scene looks right.

### The voxel

We won't create our own voxel yet.
First, we'll use a built-in Bevy primitive: a `Cuboid`.
It needs two components: a mesh and a material.
The mesh defines the shape of the voxel, and the material defines how the surface of that shape looks.
The mesh component, `Mesh3d`, contains a `Handle<Mesh>`: a reference to the actual mesh data.
This lets multiple entities share the same mesh or material.
The mesh data itself lives in _asset stores_, which we access by adding `mut meshes: ResMut<Assets<Mesh>>` as an argument.
We then add a `Cuboid` to the mesh asset store with `meshes.add`.
Adding a `MeshMaterial3d` works the same way, but we add a `StandardMaterial` to the material asset store instead.
The material itself is just a colour, created from RGB values with `Color::linear_rgb`.
Like most entities, the voxel also needs a `Transform`.
A `Cuboid` is centred on its transform's translation, so place its transform at $(0.5, 0.5, 0.5)$.
That way the voxel spans from $0$ to $1$ on every axis, which is where our own voxel will end up in chapter 3.
Point the camera at that same position.

In BSN, we don't need the asset stores.
Instead, we wrap the value in `asset_value`, as in `Mesh3d(asset_value(Cuboid::from_length(1.0)))`, and Bevy adds it to the store for us.
For the material, spell out its type: `MeshMaterial3d<StandardMaterial>(asset_value(...))`.

With all three functions in place, add their systems to the `Startup` schedule and run the app.
You should see a voxel in the middle of the screen.

## Cursor locking

When looking around, we don't want the cursor to leave the game window.
Before we implement looking, we need to lock the cursor when we click inside the game window.
When we press the Escape key, we want to unlock the cursor and show it again.

This system requires three arguments:

- `ButtonInput<KeyCode>` to check whether a certain key is pressed,
- `ButtonInput<MouseButton>` to check whether a mouse button is pressed, and
- `Single<&mut CursorOptions, With<PrimaryWindow>>` to access the cursor settings of the primary window.

`Single` lets us access a component on an entity when we expect exactly one matching entity in the game.
We use `With<PrimaryWindow>` to ensure that we only get the cursor settings for the primary window, even if the app has multiple windows.
To change the cursor's grab mode and visibility, we make the cursor options component mutable.

If the player `just_pressed` the Escape key, we unlock the cursor and make it visible.
This is done by setting the cursor's `grab_mode` to `CursorGrabMode::None` and its `visible` field to `true`.
We do the inverse when the left mouse button is pressed: we lock the cursor (`CursorGrabMode::Locked`) and hide it.
We don't need to check whether the mouse is pressed inside the window, because Bevy doesn't capture inputs outside the game view anyway.

I wasn't sure whether there was a specific schedule for handling user input, so I googled (DuckDuckGo'd?) it.
Search assist confidently suggested: _You should use the `FixedUpdate` schedule for capturing and handling user input [...]_.
This is **wrong**!
The fixed-update schedule runs at a fixed interval and is used for things like physics.
Because it can run less frequently than the update schedule, it can miss input events.
This goes to show that you shouldn't blindly trust AI-generated answers.

In any case, there is no special schedule for input handling, so we can just add the system to the `Update` schedule.
`PreUpdate` can also make sense to separate collecting input from processing it.
You could even make your own schedule that sits between the two to further separate concerns and make your code more self-documenting.
Pick whichever you prefer.

## Looking around

Before we adjust our position and rotation, we need to understand Bevy's [coordinate system](https://bevy-cheatbook.github.io/fundamentals/coords.html).
Bevy uses a right-handed coordinate system.
You can visualize the axes by holding out your right hand's thumb, index, and middle fingers perpendicular to each other.
The thumb points in the positive X direction, the index finger in the positive Y direction, and the middle finger in the positive Z direction.

![](https://bevy-cheatbook.github.io/img/handedness.png)

Now we can create the system for looking around.
This system needs to know how much the mouse has moved so it can rotate the camera's transform accordingly.
Bevy provides an `AccumulatedMouseMotion` resource containing the mouse movement accumulated during the current frame.
We don't actually care about the camera itself, but rather its transform: `Single<&mut Transform, With<Camera3d>>`.

### Horizontal rotation

Hold out your right hand again and pretend it is the camera.
(Index finger pointing up and middle finger pointing towards yourself.)
Now, 'look' left and right with your hand.
You'll notice that your thumb (x) and middle finger (z) rotate, while your index finger (y) keeps pointing up.
So to look left and right, we rotate around the y-axis with `Transform::rotate_y`, using the accumulated mouse motion's horizontal (x) delta.

However, remember that the z-axis points towards yourself.
The camera looks forward, i.e. along the **negative** z-axis.
This means our direction of rotation is inverted, so we negate the mouse motion's delta before applying it to the camera's rotation.

Using the mouse delta directly rotates the camera much too quickly, so we need to scale it down by multiplying it by a constant, `MOUSE_SENSITIVITY`.
The delta is measured in pixels, so the constant is small: I use `0.0025` radians per pixel.

### Vertical rotation

Use the hand trick again to figure out which axis to rotate around when looking up and down.
This time we use the mouse motion's vertical (y) delta.
Screen coordinates grow downwards, so moving the mouse down gives a positive delta, while we want to look down.
Once again, negate it, and scale it by the same `MOUSE_SENSITIVITY`.

If you run the game now, you'll notice that looking up and down can cause the camera to roll.
The problem is that we are rotating around the world's axes.
For horizontal rotation, this is fine because the player is always upright.
However, the player's horizontal orientation differs from the world's, so rotating around the world's horizontal axis can cause the camera to roll when looking up and down.
We want to rotate relative to the camera's orientation: `rotate_local_x` rotates around the camera's own x-axis, the one pointing out of its right side.
Keep `rotate_y` for horizontal rotation, though.
That one should stay around the world's y-axis, otherwise looking left and right after looking down tilts the camera sideways.

> If you keep moving the mouse up, the camera rotates past straight up and ends up upside down.
> I haven't bothered to prevent this, but you can read the camera's yaw and pitch with `transform.rotation.to_euler(EulerRot::YXZ)`, clamp the pitch to just under $\pm\frac{\pi}{2}$, and rebuild the rotation with `Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)`.

## Moving around

For the movement system, we again need the camera's transform.
This time, we need keyboard input rather than mouse input.

We check whether a key is pressed with `ButtonInput::pressed(KeyCode)`.
Because multiple keys can be pressed at the same time, we need to check all movement keys (W, A, S, D, Space, and left Shift: `KeyCode::ShiftLeft`) separately.
The easiest way is to define `mut movement: Vec3` and add a direction for every key that is pressed.
(It's possible to do this without any if-statements. Can you figure out how?)

```rust
if keyboard.pressed(KeyCode::KeyW) {
    movement += Vec3::Z;
}
```

Can you spot the mistake in the above code snippet?
If you use the hand trick again, you'll notice that your middle finger (z) points towards yourself (back).
When we press W, we want to move forward, i.e. away from ourselves.
Thus, we need to subtract the z-axis rather than add it.

> Remember the hand trick! It comes in handy often.

Modify `movement` for the other keys as well.
Then, we can update the camera's position by adding the movement delta to the camera's translation.

```rust
camera.translation += movement;
```

If you try this out, you might notice several issues.

- The camera moves too slowly and at an inconsistent speed.
- Movement is not relative to the camera's rotation.

### Movement speed

Like with looking, using the raw input for movement is likely too slow or too fast.
Again, we'll define a constant `MOVE_SPEED` and multiply the movement delta by it.

The movement input is a three-element vector.
Each element is either $1$, $0$, or $-1$, depending on which movement keys are pressed.
For example, $(1, 0, 0)$ when moving right or $(0, 1, 0)$ when moving up.
If we move both right and up, the movement delta will be $(1, 1, 0)$.
As a result, the camera moves $\sqrt{2}$ times faster diagonally.

The solution is simple: we _normalize_ the input.
Normalizing a vector scales its length to 1 while keeping the ratio between its elements.
For example, $(0.5, 0, 0)$ and $(3.7, 0, 0)$ both normalize to $(1, 0, 0)$.
$(2, 2, 1)$ normalizes to $(\frac{2}{3}, \frac{2}{3}, \frac{1}{3})$: the first two elements are equal, and the third is half of that, but the total length of the vector is now 1.
Normalization is not possible for the zero vector, so either check if `movement != Vec3::ZERO` or use `normalize_or_zero`.

There's one more subtle issue: movement speed depends on the frame rate.
You might have seen this behaviour in other games, especially ones that were designed for older consoles.

A game that comes to mind is GTA San Andreas.
If you run the desktop version with an uncapped frame rate, weird things start to happen.
You'll swim much slower, mission timers count down much faster, and cars will start to 'dance'.
Many games from that era were specifically designed for consoles, where they would typically run at a predictable frame rate.
Desktop hardware is much more variable, though, so tying systems to the frame rate can cause weird behaviour.

We solve this by scaling time-dependent systems according to the time elapsed since the previous frame.
If we move at 10 units per second and render 5 frames per second, each frame should move us $10 / 5 = 2$ units.
If the frame rate increases to 20 FPS, we should move $10 / 20 = 0.5$ units per frame instead.

> Alternatively, this is where the `FixedUpdate` schedule comes into play.
> It runs at a fixed time interval, typically slower than the frame rate, and is often used for time-dependent, compute-intensive systems like physics.

In Bevy, the time elapsed since the previous frame is available through the `Time` resource.
We access it with `Time::delta_secs()` and multiply the movement delta by it to make movement independent of the frame rate.

### Relative movement

Moving forward always moves the camera along the world's z-axis, regardless of which way the camera is looking.
Similarly to looking, we want to move relative to the camera's orientation.

`Vec3::X` and `Vec3::Z` are the world's axes, but how do we modify these to move relative to the camera's rotation instead?
When the player is rotated exactly 90 degrees to the right, moving forward ($-z$) means moving along the world's x-axis: $(0, 0, -1)$ becomes $(1, 0, 0)$.
If the player is rotated halfway, by 45 degrees, the direction becomes a combination: $(\frac{\sqrt{2}}{2}, 0, -\frac{\sqrt{2}}{2})$.
Crucially, the direction is a vector rather than a single axis.

Luckily, we don't need to do this maths ourselves.
We use `Transform::forward` to get the camera's forward-facing vector in world space.
So, instead of moving along `Vec3::X` and `Vec3::Z`, we move along `Transform::right` and `Transform::forward`.
The forward vector already points along the negative z-axis, so pressing W now adds the forward vector rather than subtracting it.
Both return a `Dir3`, a vector that is guaranteed to have length 1; multiplying it by an `f32` gives a regular `Vec3`.

The player is always upright, so moving up and down should not depend on the camera's rotation.
(If we are looking straight down, pressing space should still move us up, not forward.)
We leave the vertical movement unchanged, along `Vec3::Y`.

This changes where we normalize.
When the camera looks up or down, its forward vector is no longer perpendicular to `Vec3::Y`, so the sum of the two can be shorter or longer than 1 even if the input itself was normalized.
First combine the input with the camera's vectors to produce a world-space direction, then normalize that direction, and only then multiply it by the speed and frame time.

## Run conditions

At this point, we can look around and move through the scene.
However, we shouldn't do either when the game window isn't focused, which for us means the cursor isn't locked.

One option is to check at the start of each relevant system whether the cursor is locked, then return early if it isn't.

Bevy provides a cleaner solution: [run conditions](https://bevy-cheatbook.github.io/programming/run-conditions.html).
A run condition is a system that returns a `bool`.

```rust
fn is_focused(cursor: Single<&CursorOptions, With<PrimaryWindow>>) -> bool {
    cursor.grab_mode == CursorGrabMode::Locked
}
```

When adding the systems, we can attach a condition that determines whether they should run using `(a, b).run_if(is_focused)`.
Bevy then runs systems _a_ and _b_ only when the condition is satisfied, keeping their logic separate from whether they should execute.

## Bevy design tips

Bevy has a bunch of other useful features that go much further than simple run conditions.
Currently, I track a bunch in [features](https://github.com/JordyAaldering/bevy-voxel-game-tutorial/blob/main/docs/features.md).
You might want to skim through the list to get an idea of what is possible in Bevy.
I'll use and explain those features as they become relevant.
