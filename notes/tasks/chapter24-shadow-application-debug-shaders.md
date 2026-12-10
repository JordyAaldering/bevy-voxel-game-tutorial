# Apply chapter 24 shadows and add shader debugging

Chapter: 24
Status: done
Request: Multiply the sky-light contribution by the shadow visibility, while leaving block light and the minimum night brightness unchanged. Add `debug_shaders.rs`, which like `debug_gizmos.rs` adds shader-debug functionality; for example, show the depth map instead of the game. Add reflected settings to the egui resource inspector, changeable during gameplay. Interpret "enabled by default" as requiring clarification: the debug facility/plugin should be enabled, but the visualization should probably remain `Normal` by default rather than replace the game immediately. Validate chapter 24 only.

## Plan

### Approach

- Complete chapter 24 step 8 in the existing shared chunk-light shader. Normalize block and sky light separately, apply `shadow_visibility` only to `sky_light`, then take `max(block_light, sky_light * sun_intensity?)` before the existing exponential falloff and minimum floor. More precisely, the sky term is the baked `in.uv_b.y` multiplied by both `chunk_light.sun_intensity` and `shadow_visibility`; `in.uv_b.x`, face shading, post-lighting processing, and `MIN_BRIGHTNESS` remain unchanged.
- Add a standalone chapter-24 `DebugShadersPlugin` in `src/debug_shaders.rs`. Its only public item is the plugin type. Keep the reflected `DebugShaderSettings` resource, output-mode enum, synchronization system, extracted camera marker, GPU pipeline, bind groups, and render system private, matching `DebugGizmosPlugin`.
- The plugin should add an optional full-screen post-process to `PlayerCamera` only. In normal mode it must not bind, extract, or draw anything extra. In `SunDepth` mode it should overwrite the game camera's post-process destination with a grayscale, raw reverse-Z sampling of the persistent sun-depth image, then return to the normal game image when changed back. This meets "the depth map, rather than the game" without distorting the ordinary scene or sampling the map at world-fragment coordinates.
- Follow Bevy 0.20's custom-post-processing shape: `ExtractComponentPlugin` for a private camera component carrying the depth handle, a pipeline initialized from `FullscreenShader`, bind-group preparation in `RenderSystems::PrepareBindGroups`, and a draw in `Core3dSystems::PostProcess`. Bind the persistent `Depth32Float` texture as `texture_depth_2d`; use `textureLoad` from full-screen UVs so the comparison sampler is not involved. The player camera's editor target is `Bgra8UnormSrgb`, so the color target and runtime validation must use that format.
- Avoid exposing `SunDepthTarget`. A main-world synchronization system can obtain the handle already stored in the shared `ChunkLightExtension`, place a clone on the private extracted player-camera marker, and remove that marker for normal output. This keeps `SunShadowPlugin` standalone and lets `debug_shaders.rs` communicate through existing material data rather than making `SunDepthTarget` public.
- Register `DebugShaderSettings` with `register_type` and insert it with defaults. Derive `Resource`, `Reflect`, and `InspectorOptions` with `#[reflect(Resource, InspectorOptions)]`; the existing editor Resources/Inspector tabs will then allow gameplay changes without another UI tab.
- Current chapter scope is 24 only. This is not a refactor, so no retroactive root or prior `docs/chapterNN.md` edits and no `until23`/`since24` compatibility pair are needed. The shader's existing `SUN_SHADOW_INPUTS` gates the shadow path for chapter 23, while `debug_shaders.rs` is linked only from chapter 24.

### Public surface

- `src/debug_shaders.rs`: `pub struct DebugShadersPlugin` only. The default constructor/configuration is the chapter root's sole interaction with the plugin. `DebugShaderSettings`, `DebugShaderMode`, all systems, render resources, and extracted components remain private.

### Alternatives rejected

- A chunk-material debug branch: rejected because it can color chunk surfaces, but cannot replace the complete game image with the square sun-depth texture.
- An egui-only depth-image tab: rejected because the persistent target is a depth texture and the request is to debug the game shader/output, not merely add another noninteractive editor thumbnail.
- A second debug camera/render target: rejected as more duplicate rendering and camera/render-layer wiring than a full-screen depth post-process needs.
- `DirectionalLight`: rejected; chapter 24 intentionally keeps voxel light/shadow calculation in `ChunkLightMaterial`.
- Saving these transient debug settings: rejected unless requested; they are inspector state for the running game, unlike `InputSettings`.

### Items to add or change

- `assets/shaders/chunk_light.wesl: fragment`: replace the unused step-7 local with two light terms; compute the normalized level from `max(block_light, sky_light * sun_intensity * shadow_visibility)`, retaining exponential falloff, `max(MIN_BRIGHTNESS, ...)`, face shading, and post-lighting exactly. Gate the visibility assignment with `SUN_SHADOW_INPUTS` as today. The chapter-23 shader remains non-shadowing and has the same visible equation.
- `src/debug_shaders.rs: DebugShadersPlugin`: register the reflected settings resource, `ExtractComponentPlugin`, render pipeline setup, preparation, and post-process schedule entry. Add/remove the private player-camera marker from a main-world system when the selected output is normal/depth.
- `src/debug_shaders.rs: DebugShaderSettings` / `DebugShaderMode`: expose only through reflection; provide an inspector-friendly enable toggle and output enum (`Normal`, `SunDepth`, with `SunDepth` easy to extend later). The synchronization system accepts changes immediately, including disabling while `SunDepth` is selected.
- `src/debug_shaders.rs: extracted marker + GPU pipeline`: clone the current material's sun-depth `Handle<Image>` onto `PlayerCamera`; retrieve the corresponding `GpuImage` from `RenderAssets<Image>`, prepare a bind group for the depth view, and draw one full-screen triangle in `Core3dSystems::PostProcess` only for marked cameras. Avoid retaining stale bind groups when the handle/view changes.
- `assets/shaders/debug_depth.wesl`: import/use Bevy's full-screen vertex contract, load the `Depth32Float` texel corresponding to the interpolated UV, and output its raw grayscale value. This intentionally shows reverse-Z values directly for debugging: clear/empty is zero and nearer stored geometry has the larger value. Flip UV Y if needed to ensure the map is displayed with the sun camera's ordinary top-to-bottom orientation.
- `src/chapter24.rs`: add `mod debug_shaders;`, import its plugin, and add `DebugShadersPlugin::default()` next to `DebugGizmosPlugin::default()`. No chapter logic belongs in this file beyond wiring.
- `docs/chapter24.md`: expand step 8 with the sky-only equation, preservation of block/minimum brightness, and the reflected full-screen SunDepth debug option.
- `notes/chapters/chapter24.md`: record the visible shadow application and the runtime shader inspector/post-process design.
- `notes/design/lighting.md`: record that shadow visibility attenuates only baked sky light and document the raw reverse-Z depth visualization.
- `notes/glossary.md`: update the chapter-24 sun/shadow entries to distinguish stored depth, sampled visibility, and the debug depth view.

### Gates and default behavior

- Gate no new Rust item in earlier chapter roots: the module is chapter-24 wiring only.
- `SUN_SHADOW_INPUTS` remains the finest shader gate. Step 8's multiplication occurs only in the branch where a sampled visibility exists; chapter 23 retains the pre-shadow level calculation.
- Preferred default is `enabled = true`, `mode = Normal`. This keeps the requested debugging feature registered and inspector-controllable by default without unexpectedly replacing the playable view at startup. If the user requires `SunDepth` itself to be active on startup, change only the reflected resource default before implementation and add a first-frame visual note to the chapter.

### Risks and edge cases

- **Sky versus block selection:** multiplying after `max` would attenuate emissive/block light. Compute the sky term before `max`, and never multiply `brightness` or the final color by visibility.
- **Night floor:** applying shadow after the floor can make minimum brightness darker; keep `shadow_visibility` inside the sky term and apply `max(MIN_BRIGHTNESS, ...)` afterward.
- **Depth display orientation/value:** raw reverse-Z is intentionally not linearized or inverted. A Y mismatch is immediately obvious by rotating around the sun view's geometry; verify with the cast silhouette and sun orbit.
- **Depth binding/sampling contract:** the existing image uses a comparison sampler for chunk PCF, but the debug shader binds the view as `texture_depth_2d` and uses `textureLoad`; do not reuse the comparison sampler in this pass.
- **Offscreen format:** the editor game target is BGRA/sRGB in this application. A pipeline created for RGBA can fail or silently swap channels; validate the actual `ViewTarget::main_texture_format()` contract and specialize/queue by format if Bevy cannot use the chapter's fixed target here.
- **Target readiness:** the material starts with a 1x1 placeholder. Displaying SunDepth before the real sun target is installed may show one pixel briefly; synchronization must update when the material handle changes and the render-side code must skip cleanly if the GPU image is not ready.
- **Mode switching and stale extraction:** removing the camera marker must happen after an inspector update and the render view must stop flipping its post-process target. Never retain a normal-mode post-process pass that writes an uninitialized destination.
- **Performance:** normal mode must have no debug post-process draw or binding work. SunDepth mode costs one full-screen triangle and one raw depth load per output pixel; this mode is intentionally diagnostic, while shadow PCF remains the same four comparisons per chunk fragment.

### Verification

- Resolve the default-mode question before coding; otherwise use `enabled = true`, `mode = Normal`.
- Run `cargo fmt --all` and `scripts/check-chapters.sh 24 --test` only. Run `git diff --check` and inspect `scripts/chapter-diff.sh 24 --stat`/the focused diff; chapter 24 should add only the visible consumer, debug module/asset, chapter wiring, and docs.
- Launch chapter 24 in the editor. In Resources select `DebugShaderSettings`, verify it reflects immediately in Inspector, switch the output mode repeatedly, and confirm no restart is required.
- In Normal mode, verify at noon that a roof/canopy casts a visible sky-light shadow while a nearby emissive block remains at its block-light brightness. In a fully blocked area, verify the result reaches but does not fall below the existing night/minimum floor.
- Move through dawn/noon/dusk/night and under caves/trees. Verify night and the minimum floor are unchanged, block light remains visible, off-map receivers remain lit, and shadows update after movement/remeshing without acne introduced by this step.
- In SunDepth mode, verify the complete game image is replaced by the square sun depth map (including silhouettes and clear/empty depth), it tracks the player/orbit, and the map returns to Normal immediately. Watch the log for WGSL binding, texture format, render-graph, and pipeline-specialization errors; do not add a `DirectionalLight`.

### Open questions

- Does "enabled by default" require the initial output mode to be `SunDepth`, or is the proposed `enabled = true` / `Normal` output correct? The latter enables the registered inspector/debug path by default but does not make the game launch into a diagnostic screen.

## Steps

- [x] Plan
- [x] Plan approved (user), including the initial debug-output default (`enabled = true`, `mode = Normal`)
- [x] Apply `shadow_visibility` to baked sky light before selecting the block/sky level
- [x] Add the chapter-24 reflected debug shader settings/resource and normal/depth runtime synchronization
- [x] Add the Bevy 0.20 full-screen sun-depth post-process and its WESL asset
- [x] Wire `DebugShadersPlugin` into the chapter 24 root without adding chapter-file logic
- [x] Update chapter 24, lighting/design, chapter log, and glossary text
- [x] Format, chapter-24 test-check, focused diff inspection, and runtime Normal/SunDepth verification
- [x] Review
- [x] Review findings resolved

## Review

1. No findings. The shadow multiplier is correctly applied only to normalized sky light before block/sky
   selection, while the night floor, face shading, fog/post-lighting, and earlier chapters' output remain
   unchanged. The chapter-24-only debugger has a private reflected settings surface, handles target
   specialization, deferred GPU readiness, mode-marker extraction/removal, and normal-mode draw suppression
   consistently with Bevy 0.20. `scripts/check-chapters.sh 24 --test` passed.

## Log

- 2026-12-09 — Planner inspected chapter 24 step 7, gizmo/settings reflection, editor inspector, material/depth bindings, and Bevy 0.20 custom post-processing; no code was changed, and the initial debug-output default remains an approval question.
- 2026-12-09 — User approved the task with the debug plugin enabled and `Normal` visualization as the startup default.
- 2026-12-09 — Applied shadow visibility only to the normalized sky-light term before block/sky selection; added the chapter-24 reflected debug resource, SunDepth full-screen post-process, WESL asset, and root wiring. Normal mode remains the default and removes stale render components.
- 2026-12-09 — `cargo fmt`, chapter-24 tests, `git diff --check`, and focused diff inspection passed. GPU smoke runs completed in Normal mode and in a temporary SunDepth-default validation configuration without shader, validation, bind-group, or pipeline errors; the requested final default was restored. Try the Resources inspector's `DebugShaderSettings` during play, switch Normal/SunDepth repeatedly, and compare emissive light and the minimum floor under a canopy at day/night.
