# Add the chapter 24 sun camera and depth target

Chapter: 24
Status: done
Request: apply step 1 from docs/chapter24.md: 'Add a sun camera with an orthographic projection and a depth-only render target, centred around the player and limited to the configured shadow distance.' Preserve voxel lighting as the only lighting model; this step should set up the sun view/depth target, not necessarily sample/use it yet. Research the repository and Bevy 0.20 APIs from local cargo sources. Add a new task plan under notes/tasks/ with the existing template/pattern, including precise files, since24 gates, relevant invariants, and validation. Do not change code. The planner should keep the diff small and make every existing chapter compile. After writing the plan, return the task-file path and a concise plan summary.

## Plan

### Approach

Add a standalone `SunShadowPlugin` in a new shared `sun_shadow.rs` module. Chapter 24 only wires the plugin and supplies the initial `shadow_distance` and depth-map resolution. The plugin creates a square, depth-only `Camera3d` view with an orthographic frustum, follows the `Player` transform, and copies Bevy's internal prepass depth buffer into a persistent `Depth32Float` `Image` so later steps can sample it. `RenderLayers::layer(1)` reserves the view for explicit shadow casters; step 1 does not add chunks or structures to that layer, sample the depth image, or change any material, so voxel lighting remains the only lighting model and the visible game is unchanged.

The Bevy 0.20 depth-camera example requires `RenderTarget::None { size }`, `Msaa::Off`, `DepthPrepass`, and a render-world copy of `ViewDepthStencilTexture`; a depth-format image cannot simply be used as `RenderTarget::Image`, because normal camera render targets are color targets. The copied image is the persistent depth target, while the camera's own depth attachment is transient. Use `Camera { order: -1, .. }` so the prepass/copy finishes before normal cameras. Give the test configuration a 64-block distance and 1024x1024 resolution; the plugin fields document and permit later tuning in step 9.

### New module and public surface

- `src/sun_shadow.rs`: new module.
  - Public surface: only `SunShadowPlugin { pub shadow_distance: f32, pub resolution: u32 }` and the `Default`/`Plugin` implementations needed to register it. Its fields are chapter-level configuration.
  - Private: camera marker, private configuration/extracted depth resource, startup camera/texture construction, player-follow system, and render-world depth-copy system.
  - Keep the handle and extracted resource private. A later step can add a private plugin system that passes them to `ChunkLightMaterial`; do not expose internals now.

### Files and changes

- `src/chapter24.rs`: add the `#[cfg(since24)]` module/import and `SunShadowPlugin { shadow_distance: 64.0, resolution: 1024 }` plugin tuple entry. This is wiring only; no shadow logic or Bevy render-app code belongs here. No `until23` counterpart is needed because no ch23 behaviour is replaced.
- `src/sun_shadow.rs`: add step 1.
  - Validate positive, finite distance and resolution during plugin registration/setup.
  - In `Startup`, create an uninitialised `Depth32Float` `Image` with `RenderAssetUsages` suitable for render-world extraction/copy and later sampling, a comparison sampler, and dimensions `resolution x resolution`.
  - Spawn `Camera3d`, a private marker, `Projection::Orthographic`, `Camera { order: -1, ..default() }`, `RenderTarget::None { size }`, `Msaa::Off`, `DepthPrepass`, and `RenderLayers::layer(1)`.
  - Use square `ScalingMode::Fixed` width/height `2 * shadow_distance`. Initially place the camera `shadow_distance` units above the player and look at the player, with `near: 0.0` and `far: 2.0 * shadow_distance`. Time-of-day movement/rotation is deliberately step 2.
  - In `PostUpdate`, follow the `Player` root translation. Do not use `PlayerCamera` or its eye offset and do not inherit its yaw/pitch.
  - Register `ExtractResourcePlugin` for the private depth-image handle. Add a private `RenderApp` system in `Core3d` after `Core3dSystems::Prepass` and before `Core3dSystems::MainPass`; copy only this sun camera's `ViewDepthStencilTexture` into the persistent image.
  - Add no casters to layer 1, no material binding, and no shader sampling yet.
- `notes/design/lighting.md`: document that Bevy's camera depth is transient, the persistent `Depth32Float` target is a copy, selection uses a separate render layer, and step 1 introduces no shader/PBR lighting.
- `notes/design/architecture.md`: list ch24 `sun_shadow.rs` and its sole public item, `SunShadowPlugin`.
- `notes/glossary.md`: define **sun shadow view** / **sun depth target** once names are stable in code.
- `notes/chapters/chapter24.md`: start the coding log for this setup and explicitly defer geometry selection and sampling.
- `docs/chapter24.md`: no change is expected because step 1 already states this scope; only correct wording if implementation names make it inaccurate.

### Gates and compatibility

- Chapter 24 introduces the module/import/plugin through `#[cfg(since24)]`; chapters 01-23 do not compile the module and keep identical behaviour. A `since24` gate is sufficient because no old implementation is replaced.
- Do not add shadow hooks to `sky.rs`, `biome.rs`, `WorldConfig`, `player.rs`, mesh spawning, or shaders. Do not add a persisted world-config field; old saves and chapter roots must remain valid.
- Do not wire this plugin into `structure_editor.rs`, which has no shadowed game view.
- Preserve the unrelated working-tree edit in `src/sky.rs` that shortens `TimeOfDay::day_length`.

### Invariants

- Voxel baked lighting remains the only lighting model: no `DirectionalLight`, `ChunkLightMaterial` changes, or `chunk_light.wesl` changes in this step.
- Orthographic width/height are `2 * shadow_distance`; the fixed bootstrap camera lies `shadow_distance` above the player and its `near`/`far` range covers the player volume.
- The camera follows the player root, never the player camera or look direction.
- Camera viewport and persistent target are the same square `resolution`, one sample, `Depth32Float`.
- `RenderTarget::None` is intentional: Bevy owns a transient depth attachment, and the plugin owns the copied sampleable image. Never render to and sample the same depth texture in one pass.
- Layer 1 contains no ordinary entity in this step, so normal world rendering is unchanged and the copied depth initially represents an empty pass.

### Risks and edge cases

- `RenderTarget::Image(Depth32Float)` is tempting but incorrect for `Camera3d`; the normal camera target path expects a color attachment.
- Zero/non-finite configuration creates invalid projections/textures; reject it early.
- Prefer an extracted private camera marker if selecting by camera order is ambiguous in implementation; the copy must never select a player/editor camera.
- The overhead view is only a bootstrap orientation; do not mix in time-of-day rotation, which belongs to step 2.
- The `Depth32Float` image and comparison sampler must remain compatible with later depth sampling.

### Alternatives rejected

- Bevy PBR shadow maps: rejected because that adds a second lighting model and requires `DirectionalLight`.
- A depth image as `RenderTarget::Image`: rejected because Bevy 0.20 expects a color target.
- Rendering the full loaded world/window viewport: rejected because the configured shadow radius must cap the pass.
- Opting current geometry into layer 1 now: rejected because caster selection is steps 3-5 and would widen this diff.
- Persisting distance in `WorldConfig`: rejected because step 1 is view setup and the schema change would affect older chapters/saves.

### Performance

- At 1024x1024, the persistent copy is about 4 MiB (`Depth32Float`); Bevy also owns the transient attachment. The pass and full copy run each frame, but layer 1 is empty in this step.
- `Msaa::Off` avoids multisampled depth complexity and storage.
- Keep the target fixed-size rather than editor-viewport-sized; distance, not window size, controls texel density. Tune resolution, caster count, and update frequency later.

### Verification

1. Run `scripts/check-chapters.sh --all`; chapters 01-24 and `structure_editor` compile, with only known unrelated warnings.
2. Run `scripts/chapter-diff.sh 24 --stat` and inspect the full diff. Expect only module/plugin wiring, `sun_shadow.rs`, and notes; no material/shader/light-model change.
3. Run chapter 24. Player/editor views look exactly as before: no darkening, projected shadows, or extra viewport.
4. In the editor hierarchy, verify one sun camera with a fixed 1024x1024 no-colour `DepthPrepass`. Move, jump, spectate, and turn the player camera; the sun camera follows the player root without inheriting yaw/pitch.
5. Check for no camera-target, depth-copy, validation, or missing-asset errors while switching tabs. An empty/cleared depth view is expected until steps 3-4.
6. Compare with local Bevy 0.20 `render_depth_to_texture.rs`: `RenderTarget::None`, `DepthPrepass`, `ViewDepthStencilTexture`, and copy after Prepass/before MainPass.

### Open questions

- [x] Baseline confirmed by the user: 64-block distance and 1024x1024 depth map.

## Steps

- [x] Plan (planner)
- [x] Plan approved (user): use a 64-block shadow distance and a 1024x1024 target.
- [x] Add `src/sun_shadow.rs` with the private target, extracted copy resource, orthographic depth-only camera, and standalone plugin.
- [x] Wire/configure `SunShadowPlugin` in `src/chapter24.rs` behind the `since24` chapter boundary; leave pre-24 roots and `structure_editor.rs` unchanged.
- [x] Validate player-follow, fixed-frustum, no-target/DepthPrepass, and render-copy behaviour against Bevy 0.20 APIs.
- [x] Run all chapter builds and chapter-24 runtime checks; confirm no visible lighting change and no caster is opted into layer 1 yet.
- [x] Review (reviewer)
- [x] Review findings resolved (implementer)
- [x] Update chapter log, glossary, and design notes (implementer)

## Review

1. `src/sun_shadow.rs:73` (bug): `follow_player` runs in `PostUpdate` without ordering relative to
   `TransformSystems::Propagate`. With a moving player, Bevy may propagate the camera's unchanged
   `GlobalTransform` first and then apply the new local translation, so the extracted shadow view lags
   by one frame (and is wrong at its first frame). Configure `follow_player.before(TransformSystems::Propagate)`
   so render extraction always sees the current player-centred transform.
   - [x] Fixed: `follow_player` now runs immediately before transform propagation, and the schedule invariant is documented on the system.

## Log

2026-12-09 planner: researched repository and local Bevy 0.20 depth-camera APIs, and planned step 1 without changing code; awaiting approval of 64-block/1024 defaults.

2026-12-09 implementer: began step 1 after the user approved the 64-block/1024 defaults.

2026-12-09 implementer: added the chapter-24-only plugin, sun camera, extracted depth copy, and required chapter/design/glossary notes; focused chapter 23/24 checks pass.

2026-12-09 implementer: scripts/check-chapters.sh --all passed 01–24; chapter 24 ran for eight seconds without camera-target, depth-copy, or missing-asset errors. Runtime retained the existing unsupported-diagnostics and empty-mesh warnings only.
2026-12-09 implementer: in the running game, move/jump/turn the player and switch editor tabs; the ordinary view should remain unchanged, while the hidden sun view follows without inheriting camera yaw or pitch.

2026-12-09 implementer: resolved the review finding by ordering `follow_player` before `TransformSystems::Propagate`; the current-frame sun camera transform will now reach extraction without a one-frame lag. No broader schedule or gate change was needed.
