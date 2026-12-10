# Sample chapter 24 sun depth

Chapter: 24
Status: done
Request: Plan coding-mode chapter 24 step 7: sample sun depth in the fragment shader with bias and filtering, while keeping visible output unchanged until step 8. Inspect the existing matrix/texture inputs and local Bevy 0.20 shadow APIs. Planner must not edit code.

## Plan

### Approach

- Implement a chapter-24-only sampler path in the existing chunk-light shader. Compute `shadow_visibility`, but leave `out.color` unchanged; step 8 is the first step that multiplies only sky light by it. A shader optimizer may remove the unused value, which is acceptable for this intermediate tutorial step.
- Keep shader logic in `assets/shaders/chunk_light.wesl`. Reconfigure the existing comparison sampler in `src/sky.rs` for reverse-Z depth. No new Rust module or chapter wiring is needed.
- Use Bevy `VertexOutput.world_position` (`in.world_position.xyz`) directly; no vertex-output or vertex-shader change is needed. The matrix must remain `clip_from_view * world_from_view.inverse()` from the same authoritative sun-camera `Transform` and `Projection` used in `sun_shadow::follow_player`, not the main-camera matrix or a propagated transform that can lag.
- Follow Bevy 0.20: reverse-Z `Depth32Float`, `GreaterEqual` comparison, NDC Z in `[0, 1]`, and shadow UV `ndc.xy * vec2(0.5, -0.5) + 0.5`. A receiver passes when its biased reverse-Z value is greater than or equal to stored depth.

### Exact shader items

- Add behind `@if(SUN_SHADOW_INPUTS)` in `assets/shaders/chunk_light.wesl`:
  - `const SUN_SHADOW_NORMAL_BIAS: f32 = 0.2;` — world units (blocks), or 1.6 texels at the current 128-block span and 1024 resolution. Step 9 owns final tuning.
  - `const SUN_SHADOW_DEPTH_BIAS: f32 = 0.0002;` — normalized NDC depth, about 0.026 world units over the current 128-block range. Add it to reverse-Z reference depth so the receiver moves toward the light in the comparison.
  - `fn shadow_coords(world_position: vec3<f32>, world_normal: vec3<f32>) -> vec4<f32>`: offset the position by `normalize(world_normal) * SUN_SHADOW_NORMAL_BIAS`; form `clip = sun_view_projection * vec4(offset_position, 1.0)`; reject non-positive W, NDC XY outside `[-1, 1]`, or original NDC Z outside `[0, 1]` by returning `vec4(0.0)`; otherwise convert XY with the UV formula, clamp `ndc.z + SUN_SHADOW_DEPTH_BIAS` to `[0, 1]`, and return `(uv.x, uv.y, depth, 1.0)`. This mirrors Bevy shadow helpers and keeps the valid marker in W.
  - `fn sample_sun_visibility(shadow_uv: vec2<f32>, shadow_depth: f32) -> f32`: derive `texel_size = vec2(1.0) / vec2<f32>(textureDimensions(sun_depth_texture))`; take exactly four explicit corner taps at `(+/-0.5, +/-0.5) * texel_size`; clamp every tap to `[0, 1]`; call `textureSampleCompare(sun_depth_texture, sun_depth_sampler, tap_uv, shadow_depth)`; return the four-tap average. Linear comparison filtering gives hardware 2x2 PCF at each tap without a nine/Poisson-tap cost.
  - `fn sun_shadow_visibility(world_position: vec3<f32>, world_normal: vec3<f32>) -> f32`: project with `shadow_coords`; if its W marker is `0.0`, return `1.0`; otherwise return `sample_sun_visibility(coords.xy, coords.z)`. The frustum decision occurs before PCF, so clamp-to-edge cannot turn an actually off-map receiver into an edge shadow. Clamp only valid in-frustum filter taps.
- In `fragment`, add a cfg-only local defaulting to `1.0` and assign it from `sun_shadow_visibility(in.world_position.xyz, in.world_normal)`. Keep `level`, `brightness`, shading, and `out.color` behavior unchanged. Comment that step 8 consumes the value for sky light only.

### Material sampler and cfg

- `src/sky.rs: sun_depth_image`: keep `Depth32Float` and ClampToEdge addressing, but replace step-6 `Always` with `ImageCompareFunction::GreaterEqual`; set mag/min filtering to `ImageFilterMode::Linear` and mip filtering to nearest. This shared helper configures both the 1x1 placeholder and real target and is already `#[cfg(since24)]`.
- Chapter 23 must never provide or reference `SUN_SHADOW_INPUTS`; all new shader helper/constants/call sites must be guarded by that WESL definition. The existing Rust bindings already carry `#[cfg(since24)]`.
- `src/sun_shadow.rs`: no production edit is expected. Its same-frame sun matrix and handle sync remain the correctness contract. Change it only if a runtime test proves mismatch.
- No new module or public item is introduced. Keep the existing `pub` cross-module helper `sun_depth_image`; do not introduce `pub(crate)`.

### Correctness details

- The sun view is orthographic, so W should be 1, but reject invalid W defensively. Perform the NDC-to-UV Y flip exactly once in WGSL; do not flip the Rust matrix.
- The frustum fallback is fully lit (`1.0`) outside the finite player-centred map, preventing repeated/clamped edge depth from shadowing distant terrain. The four taps use clamp-to-edge only inside the valid map.
- A cave roof, tree canopy, wall, or other nearest sun-space surface becomes the stored blocker. The straight directional model cannot represent diffuse skylight through multiple cave openings; step 8 must preserve block light and minimum/night brightness, and step 9 owns final visual tuning.
- Use the interpolated, normalized world normal for the world-space bias. The small normal offset plus constant comparison bias is preferable to UV jitter or a large, unbound light-direction offset.

### Alternatives rejected

- Raw `textureSample`: rejected because manual compare/filtering does not match hardware comparison PCF and reverse-Z edge behavior as safely.
- One comparison sample: rejected because a single effective 2x2 lookup leaves blocky silhouette edges.
- Nine/Poisson taps or Bevy PCSS helpers: rejected for the first version because they cost more and couple this simple material to Bevy light/CSM resources.
- New light-direction/bias-resolution uniforms: rejected; the existing matrix, normal, fixed initial bias, and texture dimensions are enough for step 7. Add inputs only if step 9 requires them.
- Manual matrix/Z reversal: rejected because the CPU matrix already matches the actual reverse-Z camera and existing tests check player depth orientation.

### Files and scope

- `assets/shaders/chunk_light.wesl`: the five cfg-gated constants/functions and fragment call above. No lighting equation change yet.
- `src/sky.rs: sun_depth_image`: comparison and filter descriptor only.
- `src/sun_shadow.rs`: tests/contract only; no planned edit.
- `docs/chapter24.md`: expand step 7 to state that reverse-Z four-tap visibility is computed but output stays unchanged until step 8.
- `notes/design/lighting.md` and `notes/chapters/chapter24.md`: record compare direction, bias units, PCF cost, frustum fallback, and unchanged output.
- `notes/glossary.md` (`Sun depth target`): note comparison sampling; visible dimming still starts in step 8.
- `src/chapter24.rs` and all earlier chapter roots: no edit. This is not a refactor, so no retroactive earlier-chapter or `until23`/`since24` pair is needed beyond the existing cfg definition.

### Risks and performance

- **Compare/Y direction:** `GreaterEqual`, reverse-Z increasing depth, one Y flip, and a positive reference-depth bias must stay together; `LessEqual`, a second flip, or subtracting bias breaks the map visibly. Verify with a temporary visibility-color pass.
- **Acne versus Peter Panning:** 0.2 world units is 1.6 current texels and 0.0002 NDC is about 0.026 blocks. Lower values may acne; higher values may detach or erase narrow shadows. Step 9 owns final values.
- **Stale matrix:** the sampler must consume the sun-camera matrix/handle from the same frame. A main-view matrix or delayed propagated transform produces swimming shadows.
- **Edges/thin geometry:** outside-map returns `1.0`, while normal offset can miss sub-texel or touching casters. That is the expected map-resolution tradeoff and belongs in later tuning.
- **Cost:** one matrix multiply plus four comparison samples per chunk fragment; bound work to `ChunkLightMaterial`, with no PCSS, CSM, or sampling in entity/glTF materials.

### Verification

1. Run `cargo fmt --all` after the Rust descriptor edit.
2. Run `scripts/check-chapters.sh 23 24 --test`, then `scripts/check-chapters.sh --all` if practical. Chapter 23 validates the absent shader definition and chapter 24 validates bindings/sample specialization.
3. Run `scripts/chapter-diff.sh 24 --stat`, inspect the full diff, and run `git diff --check`. Only the sampler, cfg-gated WESL, and listed chapter notes should remain.
4. Preserve/run existing `sun_shadow` tests for reverse-Z player midpoint, far/near direction, cardinal transforms, and no-op material updates. Do not add a Rust-only WGSL unit test unless a matrix mismatch appears.
5. Launch chapter 24 normally. The user should see output identical to step 6 across day/night, fog, glass, caves, tree casters, movement, and remesh; logs must contain no WGSL, sampler, binding, or pipeline-validation errors.
6. For a temporary uncommitted debug only, route visibility to grayscale, then restore unchanged output. The user should see `1.0` outside the sun volume, no dense acne on open self surfaces, softened tree/building edges, and blocked/cave surfaces dark behind valid casters. Repeat at noon, horizon, and after player movement. Do not commit this visualization; step 8 is the visible consumer.

### Open questions

- None. Step 7 samples and computes visibility but intentionally leaves visible output unchanged; sky-only multiplication belongs to step 8.

## Steps

- [x] Plan
- [x] Plan approved (user)
- [x] Reconfigure the chapter-24 depth comparison sampler for reverse-Z linear PCF
- [x] Add cfg-gated coordinate, four-tap comparison, and frustum-fallback shader helpers
- [x] Compute visibility in the fragment while preserving exact visible output
- [x] Update chapter 24 and lighting/glossary notes
- [x] Validate chapter 24, inspect the focused diff, and run requested format checks
- [x] Review
- [x] Review findings resolved
- [x] Final task log

## Review

No findings. The Bevy 0.20 comparison filtering, reverse-Z bias direction, NDC-to-UV Y flip, four PCF taps, frustum fallback, shader cfg scope, and unchanged visible output are correct. Chapter 24 compiles/tests, and a 12-second runtime check reported no shader or pipeline errors.

## Log

- 2026-12-09 — Planner inspected chapter 24 sun camera/material/shader state and local Bevy 0.20 shadow code; wrote a chapter-24-only sampling plan with unchanged output and no code edits.
- 2026-12-09 — Implemented GreaterEqual linear comparison PCF with normal/depth bias, a 1.0 frustum fallback, and an intentionally unconsumed fragment visibility value; updated chapter/design/glossary logs. `cargo fmt --all` and `scripts/check-chapters.sh 24 --test` passed. Per the narrowed request, skipped broader chapter 23/all checks and did not run GUI debug/normal visibility checks.
