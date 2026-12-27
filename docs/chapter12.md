# Editor and refactoring

While looking through the [`bevy-inspector-egui` documentation](https://github.com/jakobhellermann/bevy-inspector-egui/blob/main/README.md), I found out about [`egui_dock`](https://crates.io/crates/egui_dock).
It lets us give the game a real editor, with dockable tabs, just like you would find in Unity, for example.
Feel free to skip this chapter, but I think it is worth a look: the inspector windows were starting to pile up on top of the game, and this gives every one of them its own place.

![](https://raw.githubusercontent.com/jakobhellermann/bevy-inspector-egui/main/docs/images/egui_dock.png)

The `bevy-inspector-egui` crate already has an [example that uses `egui_dock`](https://github.com/jakobhellermann/bevy-inspector-egui/blob/main/crates/bevy-inspector-egui/examples/integrations/egui_dock.rs).
I'd recommend starting from that example, and I'll only describe how I fit it into our game.
As before, egui itself is out of scope for these chapters.

We'll also add an _editor camera_, which we can freely move around the world without moving the player.
That lets us inspect the world from different angles, and check whether chunks are generated as expected, which is especially useful for debugging.
Bevy 0.20 added a [pan-orbit camera](https://bevy.org/news/bevy-0-20/#pan-orbit-camera), which is perfect for this.

## Making an editor

I put everything in an `EditorPlugin`, which replaces the `EguiPlugin` and `WorldInspectorPlugin` we added in chapter 2.
Let it add the `EguiPlugin` itself, and the `DefaultInspectorConfigPlugin`, which the `WorldInspectorPlugin` did for us until now; without that one, the inspector can't edit numbers and checkboxes.
The editor has five tabs:

- _Game_: what the player camera sees.
- _Editor_: what the editor camera sees.
- _Hierarchy_: the entity tree, from which you select an entity.
- _Inspector_: the components of the selected entity, or the selected resource.
- _Resources_: a list of all reflected resources, like our input settings and debug gizmos.

The layout lives in a `DockState<EditorTab>`, which I keep in an `EditorState` resource together with the selected entity and resource.
`EditorTab` is a simple enum, and a `TabViewer` implementation decides what each tab shows; the inspector tabs use the functions of `bevy_inspector`, like `hierarchy_ui` and `ui_for_entity_with_children`.
The editor UI needs full access to the `World`, so it runs in an exclusive system (`fn show_editor(world: &mut World)`) in the `EguiPrimaryContextPass` schedule.
To get the `EditorState` out of the world while also passing the world to the UI, use `world.resource_scope`.

### Rendering into a tab

How do we get the game view _inside_ a tab?
Rather than rendering the camera to the window, we render it to an image, and show that image in the tab.

1. Create an image with `Image::new_target_texture`, add it to `Assets<Image>`, and register it with egui's `EguiUserTextures` to get an egui texture id.
   Do this in `PreStartup`, so the image exists before the player is spawned.
2. Set the camera's `RenderTarget` to that image.
   The player camera is spawned by another plugin, so I do this in an [_observer_](https://docs.rs/bevy/latest/bevy/ecs/observer/index.html): a system that runs when something happens, rather than every frame.
   Its first argument is `On<Add<PlayerCamera>>`, so it runs whenever an entity gets a `PlayerCamera`, no matter when that is.
   Add it to the app with `add_observer`, and insert the `RenderTarget` on the entity that the event is about: `camera.entity`, if you call that argument `camera`.
3. In the tab, draw the image with the texture id, filling the available space.
4. Every frame, resize the image to the size of the tab, multiplied by the window's scale factor.
   Do this after egui has drawn the tabs and before Bevy updates its cameras (`CameraUpdateSystems`), so the image always has the size of the current frame.
   If the tab isn't visible, deactivate its camera (`camera.is_active = false`), so we don't render something nobody sees.

There's one catch: egui itself also needs a camera.
By default, `bevy_egui` attaches its context to the first camera it finds, which would now be one that renders to an image.
Set `auto_create_primary_context` in the `EguiGlobalSettings` to `false`, and spawn a dedicated `Camera2d` with the `PrimaryEguiContext` component, with `RenderLayers::none()` so it doesn't render anything else.
Give it a higher camera `order`, so it is drawn last.

### Input in the game tab

Previously, the game captured the cursor whenever you clicked outside an egui window.
Now the whole window is egui, so that no longer works.
Instead, the game should only capture the cursor when you click inside the game tab, and release it when another tab becomes active.
Do that in the same way as for Escape: ask for `GameState::Paused`, which also frees the cursor.
Only do this if the cursor is captured, otherwise the game would already be paused at the start, before you've clicked any tab.
To click another tab you first need a free cursor, so the game will usually be paused while you use the rest of the editor.
The editor itself doesn't depend on the state, so all tabs keep working.

I keep this in a `GameViewport` resource, which knows whether the game runs in a plain window or in an editor tab, and in that case the tab's rectangle and whether it was the last clicked tab.
A `GameCursor` resource maps the window's cursor position into the game view, or gives `None` if the cursor is outside it.
That's useful for anything that needs to know where in the game view the mouse is, rather than where in the window.
The player's input now only counts when the cursor is captured _and_ the game view is active.
Change the condition of the system that resets the movement input as well, so it still runs exactly when the others don't.

### The editor camera

The editor camera is a second `Camera3d` with a `PanOrbitCamera`, rendering to the image of the editor tab.
Add the `DefaultPanOrbitCameraPlugins` for it.
I drive it myself rather than with the default input handling, because it should only react while the cursor is over the editor tab: the right mouse button orbits, the middle mouse button pans, and the scroll wheel zooms.
The camera has methods for this, like `start_orbit`, `start_pan` and `send_screenspace_input`; read the documentation of the `pan_orbit_camera` module for the details.

### Debug gizmos

With a place for settings, now is a good time to make the debug gizmos configurable.
I added a `DebugGizmos` resource to the debug-gizmos plugin, with a boolean for each gizmo, which shows up in the resources tab.
Two new gizmos are useful right now:

- `chunk_borders` draws the outline of every loaded chunk at the top of the world.
- `chunk_spawn_radius` draws the spawn and despawn radius around the player from chapter 10.
  Our rounded square is defined by a function that tells whether a point is inside it, not by its outline, so I find the outline with a binary search along a number of directions around the player.

## Take some time to refactor

Ideally, you've been refactoring your code along the way, but if not, now is a good time to do so.
Take 30 minutes to an hour to refactor your code.
To be honest, while writing this guide I haven't been doing so, and I know it will bite me later.
I feel like we're now in a nice place: we have a player, infinite terrain generation, and a nice editor to inspect the world.
The next step will be a big one, generating chunks in phases, which I suspect will require changes in multiple places, so we should refactor before that point.

Split logic into files, ensure a good separation of concerns, and make sure your code is readable and maintainable.
I also like to draw a diagram of all my structures and systems, in which files they live, and how they depend on each other.
Ideally, this results in a tree with as few circular dependencies as possible.
Use post-it notes, or maybe a whiteboard, if possible; this also lets you easily think about the design and move things around.
It's actually really convenient to think about your code visually and physically!
Take a close look at all the systems and resources, and see if you can improve the design.
Are systems running in the right order, or are dependencies missing?

Now would also be a good time to add proper error messages.
Similar to the popular [anyhow](https://crates.io/crates/anyhow) crate, `BevyError` now provides an ergonomic way to attach extra context to an error with the `context` method, which also allows creating a `Result<T, BevyError>` from an `Option<T>`.
This makes it easier to trace back errors with human-readable messages, without looking at verbose backtraces.
See the [release notes](https://bevy.org/news/bevy-0-20/#bevy-error-context-messages) for examples.

At this point, you should understand all the code you have written.
