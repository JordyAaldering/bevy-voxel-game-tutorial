# Cool Bevy Features

TODO: need to write this as a subsection for each feature, followed by a short description of what it is and when it is useful, as well as potentially a short example.

---

# Copied from chapter 2, need to clean up

## Run conditions and chaining

## Fallible systems

Another useful feature are fallible systems.
Systems can return a result, which makes those systems ergonomic to code with [`context`](https://bevy.org/news/bevy-0-20/#bevy-error-context-messages) and the `?` operator, and allows Bevy to handle errors gracefully.
This is useful for the new screenshotting system, which can fail if, for example, a file could not be created.
Rather than having to `unwrap` the result, or manually handle the error, we can return a `Result` and let Bevy deal with it.

## Plugins

A good way to avoid entanglement is to group systems into plugins.
Ideally, only the plugin constructor is globally available.

However, systems often need to communicate information to each other.
For this we can define resources or components that live outside of those communicating plugins.

## Instantiating resources using `FromWorld`

Useful when:
- A resource can initialize itself from resources already present in the World.
- Its dependencies are stable and guaranteed to exist.
- Initialization is synchronous.
- You don't need to control initialization order beyond plugin/resource setup.

Otherwise, it is better to use a schedule.

## Custom schedules

A common issue during development are hidden dependencies between systems.
These can be hard to debug, because the order can change.
For some added safety, and to make intentions clear, we can add new schedules.
For example, we can add a schedule that always runs before start, which is responsible for initializing assets and resources.

## State control

---


## Already covered

- **BSN scenes** (`bsn!`, scene functions, `asset_value`): ch01, `scene.rs`, inventory, player.
- **Schedules, custom schedules, run conditions, chaining**: ch01 and ch02.
- **States** (`init_state`, `in_state`, `OnEnter`, `OnExit`): ch02, pausing with `GameState`, and GIF recording in `screenshot.rs`.
  - `OnTransition` runs only when going from one given state to another: ch13, spawning the player once the world is ready.
  - `insert_state` chooses the first state: ch21, the structure editor has no world to wait for.
- **Error context** (`.context()` on `Result`/`Option`, 0.20): ch02 and ch12.
- **Entity events and observers** (`EntityEvent`, `add_observer`): ch08 (as an alternative design) and ch13 (`ChunkDataChanged`).
- **Observing added components** (`On<Add<PlayerCamera>>`): ch12, rendering the player camera into its tab, and ch20, spawning the UI.
- **Messages** (`Message`, `MessageWriter`, `MessageReader`): ch08 (`BlockEdit`) and ch14 (`AppExit`, save on exit).
- **System sets** (`SystemSet`, `configure_sets`): ch08, ch10 and ch13 (`ChunkSystems`).
- **Custom system parameters** (`#[derive(SystemParam)]`): ch08 (`TargetFinder`).
- **Bulk despawning** (`despawn_all`, 0.20, [notes](https://bevy.org/news/bevy-0-20/#faster-bulk-despawning)): ch10, despawning distant chunks.
- **Required components** (`#[require(...)]`, [0.15](https://bevy.org/news/bevy-0-15/)): ch19 (`Chunk` requires `InheritedVisibility`).
- **`FixedUpdate` physics**: ch07.
- **Async task pools** (`AsyncComputeTaskPool`, `IoTaskPool`): ch08, ch11 and ch13.
- **Gizmos**: ch02, ch11 and ch21.
- **Pan orbit camera** (0.20): ch12, editor camera.
- **WESL shaders and `ExtendedMaterial`**: ch18 (GPU noise) and ch23 (chunk light).
- **Mesh picking**: ch22.
- **SparseSet storage for marker components**: ch08 and ch13.

## Most useful for this project

### ECS and scheduling

- **Per-column change ticks** (0.20, [notes](https://bevy.org/news/bevy-0-20/#per-column-change-ticks))
  - Opt in with `#[component(summary_tick)]`. A `Changed<T>` query can then skip whole columns of unchanged entities.
  - Writes cost a little more, so it suits components that are read often but change rarely.
  - That describes chunk components well. It could go with ch11 (performance debugging) or ch13.
- **Weak ordering** (0.20, [notes](https://bevy.org/news/bevy-0-20/#weak-system-ordering-with-chain-weak))
  - `chain_weak()`, `before_weak()` and `after_weak()` only order systems whose data access conflicts. Other systems may still run in parallel.
  - A system with `Commands` always keeps its order with the systems after it.
    Almost all systems in our chunk pipeline use `Commands`, so it makes no difference there.
- **Schedule randomization** (0.20, [notes](https://bevy.org/news/bevy-0-20/#schedule-randomization))
  - Set `ScheduleBuildSettings::shuffle_seed` to shuffle the order of systems that have no explicit ordering. This exposes bugs that depend on system order.
  - It would make a good testing aside for phased generation (ch13).
- **Catching panics** (0.20, [notes](https://bevy.org/news/bevy-0-20/#catching-panics))
  - Panics in systems, commands and observers go to the `FallbackErrorHandler`. That handler can log and continue instead of crashing.
  - Useful in the structure editor, so a bug does not lose unsaved work.
- **Contiguous query access** (0.19, [notes](https://bevy.org/news/bevy-0-19/#contiguous-query-access))
  - `contiguous_iter(_mut)` gives queries back as table slices, which helps auto-vectorisation.
  - It pairs well with the bitmask lighting idea in ch23.
- **Observer run conditions** (0.19, [notes](https://bevy.org/news/bevy-0-19/#observer-run-conditions))
  - Observers can use `.run_if(...)`, for example to react to chunk events only in some game modes.
- **Delayed commands** (0.19, [notes](https://bevy.org/news/bevy-0-19/#delayed-commands))
  - `commands.delayed().secs(..)` runs commands later. Possible uses are timed block breaking and despawning particles.
- **Resources as components** (0.19, [notes](https://bevy.org/news/bevy-0-19/#resources-as-components))
  - Resources are now entities, so hooks and observers can react to them.
  - For example, regenerating the world when `WorldConfig` changes.
- **`Spawned` filter and spawn ticks** (0.17, [notes](https://bevy.org/news/bevy-0-17/#entity-spawn-ticks))
  - Query for entities spawned since the system last ran.
- **Component propagation** (0.17, [notes](https://bevy.org/news/bevy-0-17/#component-propagation))
  - `Propagate<C>` copies a component down a hierarchy.
  - It could pass a chunk marker or render layer to the chunk's `voxels`/`terrain` mesh children (ch19).
- **Multiple `&mut` components** (0.18, [notes](https://bevy.org/news/bevy-0-18/#safe-mutable-access-to-multiple-arbitrary-components))
  - `get_components_mut` borrows several components mutably from one entity, with safe runtime checks.

### Rendering and the sky (fits ch23)

- **Procedural atmosphere** (0.16+)
  - `Atmosphere` on the camera gives a physically based sky that follows the `DirectionalLight`.
  - Since 0.18 it also occludes sunlight, which gives orange sunsets ([notes](https://bevy.org/news/bevy-0-18/#atmosphere-occlusion-and-pbr-shading)).
  - It could do most of the `sky.rs` and `TimeOfDay` visuals.
- **Procedural sun disk** (0.17, [notes](https://bevy.org/news/bevy-0-17/#procedural-sun-disk))
  - `SunDisk` on the directional light draws the sun disc for you.
- **Atmosphere environment map** (0.17, [notes](https://bevy.org/news/bevy-0-17/#realtime-filtered-environment-maps))
  - `AtmosphereEnvironmentMapLight` makes the sky colour the ambient and reflected light, so terrain tints with the time of day.
- **Distance fog** (`DistanceFog`, older)
  - Hides chunks popping in at the load radius. It is cheap and makes a big visual difference.
  - It could also go in ch10.
- **Contact shadows** (0.19, [notes](https://bevy.org/news/bevy-0-19/#contact-shadows))
  - Short-range screen-space shadows that make block edges and corners read better.
- **Fullscreen material** (0.18, [notes](https://bevy.org/news/bevy-0-18/#fullscreen-material))
  - `FullscreenMaterial` runs a post-process shader with no render-graph plumbing.
  - It could add an underwater tint or a darkening vignette at night.
- **Vignette and lens distortion** (0.19, [notes](https://bevy.org/news/bevy-0-19/#more-post-processing-effects))
  - Ready-made camera effects.
- **Mesh shaders** (0.20, [notes](https://bevy.org/news/bevy-0-20/#mesh-shaders))
  - The release notes name voxels as a use case. It is a low-level API and doesn't work on the web.
  - Possible "future directions" material after the shader chapter (ch18).
- **Render recovery** (0.19, [notes](https://bevy.org/news/bevy-0-19/#render-recovery))
  - `RenderErrorHandler` handles GPU errors, including a lost device.
  - Relevant next to the GPU noise compute shaders (ch18).

### Debugging and tooling (fits ch11, ch12, ch21)

- **Text gizmos** (0.19, [notes](https://bevy.org/news/bevy-0-19/#text-gizmos))
  - `Gizmos::text` draws labels in world space.
  - It could label chunk coordinates or generation phases in `debug_gizmos.rs` without any UI.
- **Diagnostics overlay** (0.19, [notes](https://bevy.org/news/bevy-0-19/#diagnostics-overlay))
  - `DiagnosticsOverlayPlugin` shows diagnostics in game. Since 0.17 there is also a frame time graph in `FpsOverlayPlugin`.
  - An easy in-game alternative to the telemetry web dashboard.
- **Hot patching** (0.17, [notes](https://bevy.org/news/bevy-0-17/#hot-patching-systems-in-a-running-app))
  - Edit a system and see the change without restarting (`hotpatching` feature, `dx serve --hot-patch`).
  - Very handy for tuning terrain generation.
- **Transform gizmo and infinite grid** (0.19, [transform gizmo](https://bevy.org/news/bevy-0-19/#interactive-transform-gizmo), [infinite grid](https://bevy.org/news/bevy-0-19/#infinite-grid))
  - Editor-style move/rotate/scale handles and a ground grid. Both suit the structure editor (ch21).
- **Free camera** (0.18, [notes](https://bevy.org/news/bevy-0-18/#first-party-camera-controllers))
  - `FreeCamera` is a fly camera from Bevy itself, useful as a spectator mode.
- **App settings** (0.19, [notes](https://bevy.org/news/bevy-0-19/#app-settings))
  - `#[derive(SettingsGroup)]` with `SettingsPlugin` loads and saves settings as resources.
  - It could replace the hand-written TOML loading in `settings.rs` (ch14), but it saves TOML in the preferences directory of the system, rather than in `savedata`.
    Its `SettingsPlugin` also has the same name as our own.
- **Asset saving** (0.19, [notes](https://bevy.org/news/bevy-0-19/#asset-saving))
  - `AssetSaver` and `save_using_saver` save assets at runtime. The structure editor could save structures this way.
- **Easy screenshots and recording** (0.18, [notes](https://bevy.org/news/bevy-0-18/#easy-screenshot-and-video-recording))
  - `EasyScreenshotPlugin` takes screenshots and records video. This could be a sidebar to the custom `screenshot.rs`.

### UI (fits ch20 and the editors)

- **`Ready` event for scenes** (0.20, [notes](https://bevy.org/news/bevy-0-20/#ready-event))
  - Fires once a BSN scene's whole subtree has spawned, from the leaves up.
  - It is a natural follow-on to the BSN introduction in ch01.
- **`ViewportNode`** (0.17, [notes](https://bevy.org/news/bevy-0-17/#viewportnode))
  - Renders a camera inside a UI node. For example, an item preview in the inventory or a minimap.
- **Feathers widgets** (0.17+)
  - Editor widgets: number input with scrubbing, colour input, dropdown and list view.
  - They could replace some egui in the structure editor (experimental).
- **Text input** (0.19, [notes](https://bevy.org/news/bevy-0-19/#text-input))
  - `EditableText` could add a search box to the creative inventory.
- **`Val::em`/`rem` and `FixedNode`** (0.20, [em/rem](https://bevy.org/news/bevy-0-20/#val-em-and-val-rem), [FixedNode](https://bevy.org/news/bevy-0-20/#fixednode))
  - HUD sizing that scales with the font, and nodes pinned to the viewport. Both suit the hotbar and crosshair.

## Older features (0.14–0.16) the tutorial doesn't use yet

I didn't fetch these release notes. The links go to each release page.

- **Component hooks** ([0.14](https://bevy.org/news/bevy-0-14/))
  - Run code whenever a component is added to or removed from an entity.
  - Useful when that happens in many places. The game only spawns and despawns chunks in one place each, so calling a function there is simpler.
- **Relationships** ([0.16](https://bevy.org/news/bevy-0-16/))
  - Custom relationships beyond `ChildOf`.
  - Not worth it for the mesh entities of a chunk (ch19): `ChildOf` already despawns them with the chunk, and telling the two meshes apart would take a relationship for each.
- **Computed states and sub-states** ([0.14](https://bevy.org/news/bevy-0-14/))
  - These could drive the game mode or the editor/play mode from one source state.
- **Entity disabling** ([0.16](https://bevy.org/news/bevy-0-16/))
  - The `Disabled` component hides entities from queries by default.
  - We don't need it for distant chunks: ch10 despawns them, and keeps their data in the `VoxelWorld`.
- **One-shot systems** ([0.12](https://bevy.org/news/bevy-0-12/))
  - `commands.run_system(id)` runs a system on demand, for example "regenerate world" in the editor.
- **Curves and easing** ([0.15](https://bevy.org/news/bevy-0-15/))
  - `EasingCurve` could smooth camera, sky colour or hotbar animations.
