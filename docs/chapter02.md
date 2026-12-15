# Inspecting the world

![](img/chapter02.png)

In the previous chapter, we used constants for the camera's movement speed and mouse sensitivity.
Want to change either value?
Then you have to edit the code and recompile.
It would be much nicer to tune them while the game is running.

We can do that with [egui](https://www.egui.rs), which lets us inspect and edit values through a GUI.
Add [bevy-inspector-egui](https://crates.io/crates/bevy-inspector-egui) as a dependency (be careful to pick a version that works with your current Bevy version) and make sure the app adds the `EguiPlugin`.
You don't need a separate `bevy_egui` dependency: the inspector re-exports it as `bevy_inspector_egui::bevy_egui`.
Add `EguiPlugin` before any of the inspector plugins, or the inspector will panic.

## Replacing constants with a resource

Constants aren't meant to change at runtime, so let's replace them with an `InputSettings` struct.
It will hold the movement speed and mouse sensitivity.
More settings will follow in later chapters, so give it its own `settings` module with a `SettingsPlugin`, instead of putting it in the player module.
A plugin is a struct that implements Bevy's `Plugin` trait; its `build(&self, app: &mut App)` method adds the plugin's resources and systems to the app, and `main` adds the plugin itself with `add_plugins`.
You can implement the `Default` trait, or derive it with the [better_default](https://crates.io/crates/better_default) crate.
I prefer the latter because the default values stay close to the struct definition.
Keep the mouse sensitivity from the previous chapter, but give the movement speed a default of 15 instead of 5.

Our systems need access to these settings, so make `InputSettings` a Bevy resource by deriving `Resource` and register it with the app using `init_resource::<InputSettings>()`.
(`init_resource` requires that the type implements `Default` or `FromWorld`. If you don't want that, you can use `insert_resource` instead to build the resource with manual values.)
Then, update the look and move systems to use the resource instead of the constants.
Remember to add the resource as an argument to the functions.

## Inspecting resources

To browse entities, resources, and assets in our game we add the `WorldInspectorPlugin` from `bevy_inspector_egui::quick` to the app.
If you start the game, a GUI appears in the top left that lists all entities, resources and assets.

However, there is no `InputSettings` in the list of resources.
The inspector first needs information about a type so it can display and edit its values.
In Bevy, that information comes from [reflection](https://docs.rs/bevy_reflect).
Reflection enables inspection and manipulation of values without knowing their concrete types at compile time.
To make `InputSettings` available to the inspector, derive `Reflect` and add `#[reflect(Resource)]` to the struct.
`Reflect` describes the fields, while `#[reflect(Resource)]` tells reflection-based code like the inspector that it can fetch the type as a resource.
Then register the type with the app using `register_type::<InputSettings>()`.

Now, the camera settings appear in the inspector, and we can adjust them while the game is running.
Note that these changes are lost when the game closes.
If you want to keep your adjustments, remember them and update the default values in the code.

> You could save and load settings through (de)serialization, but at this point that is not yet worth the effort. We'll discuss serialization and deserialization in a later chapter when we save and load the world.

The inspector currently lets us enter arbitrary values, which can cause problems.
For example, a negative movement speed reverses the direction of movement.
We can constrain the values with `InspectorOptions`.
Add `InspectorOptions` to both `#[derive()]` and `#[reflect()]`.
The one in `#[reflect()]` refers to a generated `ReflectInspectorOptions` type, so import `bevy_inspector_egui::prelude::*`, which brings both into scope.
Then, you can specify bounds for each field with:

```rust
#[inspector(min = 0.1, max = 20.0)]
move_speed: f32,
```

The world inspector is useful, but it can be overwhelming when all we want to change is the camera settings.
Next to `WorldInspectorPlugin`, add a `ResourceInspectorPlugin::<InputSettings>`.
That gives us a dedicated window for editing only that resource.

### Cursor grabbing

There's one problem: when we click on the inspector, the game grabs the cursor.
We need to stop `toggle_cursor` from capturing the mouse when the click is meant for the GUI.

A quick search leads us to [`EguiWantsInput`](https://docs.rs/bevy_egui/latest/bevy_egui/input/struct.EguiWantsInput.html).
Read the documentation to see how egui signals that it wants keyboard or pointer input.
It has several similar methods; for a click, look at the pointer ones.
Keep in mind that before the click, the pointer is only hovering over the window, so pick a method that is already true while hovering.
Then, in `toggle_cursor`, only grab the cursor if egui does not want the input.
egui updates this resource in `PostUpdate`, so `toggle_cursor` sees last frame's value, which is fine for a click; no system ordering is needed.

## Showing wireframes

While we're adding debug tools, let's also draw the edges of every triangle.
In the next chapter, we are going to build our own mesh, so it can be useful to visualize how the Bevy cube is constructed, and it will be easier to debug if we can see the triangles.
Bevy's `WireframePlugin` (in `bevy::pbr::wireframe`) does this.
Add it, and insert a `WireframeConfig` resource with `global: true` to show wireframes on all meshes.
I put both in a small `DebugGizmosPlugin` with a `wireframe` field that sets `global`, so it's easy to turn off.
It's called gizmos because later chapters will draw debug gizmos from the same plugin.
