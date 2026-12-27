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

## What is a plugin?

Rather than adding resources and systems directly, most of what we add to the app should be grouped into plugins: `DefaultPlugins`, `EguiPlugin`, and soon the inspector plugins.
We'll write our own plugins too, so let's see what they are.

A plugin is a type that implements Bevy's [`Plugin`](https://docs.rs/bevy/latest/bevy/app/trait.Plugin.html) trait.
Its `build` method gets the `App` and adds whatever the plugin needs: systems, resources, or even other plugins.
We then add the plugin in `main` with `add_plugins`, just like `DefaultPlugins`.

```rust
pub struct MyPlugin;

impl Plugin for MyPlugin {
    fn build(&self, app: &mut App) {
        todo!()
    }
}
```

A plain function such as `fn my_plugin(app: &mut App)` can also work as a plugin, but a struct can have fields that configure it, which we'll use at the end of this chapter.

Plugins keep a growing game manageable.
Each plugin groups the code of one concern, such as the player or the settings, so `main` stays a short list of plugins.
Only the plugin type has to be `pub`; its systems and helpers can remain private to the module.

`build` runs as soon as the plugin is added, and Bevy adds a tuple of plugins from left to right.
So the order matters when one plugin depends on another.
A plugin can check whether another one was already added with `app.is_plugin_added::<OtherPlugin>()`.
That's where the panic from above comes from: the inspector plugins check for `EguiPlugin` and panic if it's missing.
They also use it to add their own `DefaultInspectorConfigPlugin` only once, because adding the same plugin twice also causes a panic.
Plugin order does not determine the order in which their systems run, though; schedules and explicit system ordering do that.

## Replacing constants with a resource

Constants aren't meant to change at runtime, so let's replace them with an `InputSettings` struct.
It will hold the movement speed and mouse sensitivity.
More settings will follow in later chapters, so give it its own `settings` module with a `SettingsPlugin`, instead of putting it in the player module.
You can implement the `Default` trait, or derive it with the [better_default](https://crates.io/crates/better_default) crate.
I prefer the latter because the default values stay close to the struct definition.
Import its derive with `use better_default::Default;`, which shadows the standard one, and write the value above each field, as in `#[default(15.0)]`.
Keep the mouse sensitivity from the previous chapter, but give the movement speed a default of 15 instead of 5.

Our systems need access to these settings, so make `InputSettings` a Bevy resource by deriving `Resource`, then register it with the app using `init_resource::<InputSettings>()`.
(`init_resource` requires that the type implements `Default` or `FromWorld`. If you don't want that, you can use `insert_resource` instead to build the resource with manual values.)
Then, update the look and move systems to use the resource instead of the constants.
Remember to add the resource as an argument to the functions.

## Inspecting resources

To browse the entities, resources, and assets in our game, add the `WorldInspectorPlugin` from `bevy_inspector_egui::quick` to the app.
When you start the game, a GUI appears in the top-left corner and lists all entities, resources, and assets.

However, there is no `InputSettings` in the list of resources.
The inspector first needs information about the type before it can display and edit its values.
In Bevy, that information comes from [reflection](https://docs.rs/bevy_reflect).
Reflection enables inspection and manipulation of values without knowing their concrete types at compile time.
To make `InputSettings` available to the inspector, derive `Reflect` and add `#[reflect(Resource)]` to the struct.
`Reflect` describes the fields, while `#[reflect(Resource)]` tells reflection-based code like the inspector that it can fetch the type as a resource.
Then register the type with the app using `register_type::<InputSettings>()`.

The camera settings now appear in the inspector, so we can adjust them while the game is running.
Note that these changes are lost when the game closes.
If you want to keep your adjustments, remember them and update the default values in the code.

> You could save and load settings through (de)serialization, but at this point that is not yet worth the effort. We'll discuss serialization and deserialization in a later chapter when we save and load the world.

The inspector currently lets us enter arbitrary values, which can cause problems.
For example, a negative movement speed reverses the direction of movement.
We can constrain the values with `InspectorOptions`.
Add `InspectorOptions` to both `#[derive()]` and `#[reflect()]`.
The attribute inside `#[reflect()]` refers to a generated `ReflectInspectorOptions` type, so import `bevy_inspector_egui::prelude::*`, which brings both into scope.
Then, you can specify bounds for each field with:

```rust
#[inspector(min = 0.1, max = 20.0)]
move_speed: f32,
```

The world inspector is useful, but it can be overwhelming when all we want to change is the camera settings.
Next to `WorldInspectorPlugin`, add a `ResourceInspectorPlugin::<InputSettings>`.
This gives us a dedicated window for editing only that resource.

### Cursor grabbing

There's one problem: clicking the inspector also makes the game grab the cursor.
We need to stop `toggle_cursor` from capturing clicks intended for the GUI.

A quick search leads us to [`EguiWantsInput`](https://docs.rs/bevy_egui/latest/bevy_egui/input/struct.EguiWantsInput.html).
Read the documentation to see how egui signals that it wants keyboard or pointer input.
It has several similar methods; for a click, look at the pointer ones.
Keep in mind that the pointer is only hovering over the window before the click, so choose a method that is already true while hovering.
Then, in `toggle_cursor`, only grab the cursor if egui does not want the input.
egui updates this resource in `PostUpdate`, so `toggle_cursor` sees the previous frame's value.
That is fine for a click, and no explicit system ordering is needed.

## Pausing the game

Escape frees the cursor, but it doesn't stop the game.
At the moment there's nothing to stop, so you won't notice any difference in this chapter.
That changes in chapter 7: with gravity, we don't want the player to keep falling while we change a value in the inspector.
We're working on `toggle_cursor` now anyway, so let's already make Escape pause the game, and the click that grabs the cursor resume it.

Can't we just use `is_focused` for this?
Not quite, because the cursor is also free before the first click, and later on while the player has their inventory open.
The game should go on in both cases.
So what the game is doing is not the same as who has the cursor, and we need to keep track of it separately.

Bevy has [states](https://docs.rs/bevy/latest/bevy/state/index.html) for this.
A state is an enum of which exactly one variant is active at a time:

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, States)]
pub enum GameState {
    #[default]
    Playing,
    Paused,
}
```

Put it in its own `game_state` module, because more and more plugins will need it, and add it to the app with `init_state::<GameState>()`.
Call it after adding the `DefaultPlugins`, because those contain the plugin that makes states work; otherwise the app panics.

There are two ways to use a state:

- With the run condition `in_state(GameState::Playing)`, a system only runs in that state.
  That's what the physics will use.
- A system in the `OnEnter(GameState::Paused)` schedule runs once, whenever the game enters that state.
  There's an `OnExit` as well.

To change the state, `toggle_cursor` asks for a new one through `ResMut<NextState<GameState>>`.
The state doesn't change immediately: Bevy does that once per frame, right after `PreUpdate`.
So if `toggle_cursor` runs in `PreUpdate`, the rest of the same frame already sees the new state; from `Update`, it's one frame later.

On Escape, ask for `Paused`, and move the code that frees the cursor to a system in `OnEnter(GameState::Paused)`.
That way, anything that pauses the game also frees the cursor.
On a click that grabs the cursor, ask for `Playing`.

Use `set_if_different` rather than `set`.
With `set`, `OnEnter` also runs if the game already was in that state, and with every click we'd enter `Playing` again.

The look and move systems can keep using `is_focused`, since they're about the cursor.

## Showing wireframes

While we're adding debug tools, let's also draw the edges of every triangle.
In the next chapter, we'll build our own mesh, so it is useful to visualize how the Bevy cube is constructed.
Seeing its triangles will also make debugging easier.
Bevy's `WireframePlugin` (in `bevy::pbr::wireframe`) does this.
Add it, and insert a `WireframeConfig` resource with `global: true` to show wireframes on all meshes.
Wireframes are a native-only feature, so they won't show up if you build the game for the web.

I put both in a small `DebugGizmosPlugin` with a `wireframe` field that sets `global`, so it's easy to turn off.
This is the plugin with fields promised earlier: `build` gets `&self`, so it reads the field (`global: self.wireframe`), and `main` adds the plugin as `DebugGizmosPlugin { wireframe: true }`.
I call it a gizmos plugin because later chapters will draw debug gizmos from it too.
