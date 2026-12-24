# Sharper, stable sun shadows

Chapter: 24
Status: done
Request: Implement all five steps, also update chapter24.md with these additions. Run a code agent for each step, and once all five steps are completed, run one reviewer on them.

Context (the user's earlier question): "The shadows don't look very good yet. Especially when the angle of the light is
around the same as the slope of the marching cubes, it generates a lot of artefacts. In general, it is also quite
'wobbly', rather than the sharp lines I would like for this style. How can we improve the shading?"

## Plan

Written by the main session from its analysis; the user approved it by asking for all five steps. Each step is run by
a separate implementer, in order. Do only your own step; later steps build on earlier ones.

Files: `assets/shaders/chunk_light.wesl` (sun code is under `@if(SUN_SHADOW_INPUTS)`, chapter 23 must keep working
without it), `src/sun_shadow.rs` (chapter-24 only), `src/sky.rs` (`ChunkLightExtension`, `sun_depth_image`,
`TimeOfDay`). Everything new is chapter 24 (`since24`); chapter 23 must still build and look unchanged.

### Step 1: N·L gating (fixes slope artefacts)
The shader has no N·L term: the shadow map alone decides whether a grazing surface is lit, and at grazing angles the
depth comparison is ill-conditioned (sawtooth acne on marching-cubes slopes). Pass the sun direction (unit vector
towards the sun, world space) to the chunk material, preferably as a new uniform in `ChunkLightExtension` set in
`follow_player` together with the view-projection (same change-detection rule), from the same value the sun camera
uses. In the shader: `n_dot_l = dot(normalize(world_normal), sun_dir)`; surfaces with `n_dot_l <= 0` are in shadow
regardless of the map: `shadow_visibility = step(0.0, n_dot_l) * map_visibility` (hard edge, fits the style). Keep
`face_shading` as is. Chapter 23 (no SUN_SHADOW_INPUTS) unchanged.

### Step 2: slope-scaled normal bias
Replace the constant `SUN_SHADOW_NORMAL_BIAS = 0.3` with an offset proportional to the shadow-map texel size in world
units (`2 * shadow_distance / resolution`, 0.125 blocks today) times `sqrt(1 - n_dot_l²)` (sine of the angle), with
a small constant factor (try ~1.5) and a small minimum so sun-facing surfaces don't detach shadows (peter-panning).
The texel size may come from a uniform or be derived in the shader from the matrix and `textureDimensions`; choose
what is clearest for a tutorial reader. Re-check whether `SUN_SHADOW_DEPTH_BIAS` can shrink.

### Step 3: tilt the sun path
`sun_from_player` keeps the sun in the x-y plane through the zenith, so at noon it is exactly aligned with vertical
block faces (and at sunrise/sunset with floors): the worst case for acne. Tilt the orbit by a named constant (~25°,
rotation around X, so noon is no longer straight up). Anything else that computes the sun direction (sky visuals,
`TimeOfDay`, debug drawing) must stay consistent: share one function. Update the unit tests that assert cardinal
directions, and keep the camera up vector non-degenerate.

### Step 4: stable shadow map (no crawling edges)
(a) Texel snapping: `follow_player` centres the sun camera on the exact player position, so the texel grid moves by
sub-texel amounts every frame and edges crawl. Express the player position in the sun camera's rotation basis, round
its right/up components to whole texels (texel = `2 * shadow_distance / resolution`), and convert back before
placing the camera. (b) Quantised sun angle: the time-of-day fraction used for the sun camera *and* the sun
direction uniform must be quantised to small steps (named constant, e.g. 0.25° of orbit) so shadows jump rarely
instead of crawling. The sky brightness (`update_sun_intensity`) may keep the smooth fraction. Add unit tests:
snapping is idempotent and moves by at most half a texel; quantisation is stable within a step.

### Step 5: sharp edges
Replace the 4-tap PCF in `sample_sun_visibility` with a single `textureSampleCompare`, and set the comparison
sampler in `sun_depth_image` to `Nearest` min/mag filtering, for hard, pixel-sharp edges. Keep 2048 resolution unless
the result is clearly worse; note in the Log if a higher one would help. Update doc comments that mention PCF.

### Verification (every step)
`scripts/check-chapters.sh 23 24` and `cargo test` for chapter 24. Doc comments on every new or changed item must be
true (several existing ones mention the constant bias, PCF, the x-y orbit). After step 5 the main session updates
`docs/chapter24.md`, then one reviewer reviews all steps.

## Steps

- [x] Plan (planner)
- [x] Plan approved (user)
- [x] Step 1: N·L gating with a sun-direction uniform
- [x] Step 2: slope-scaled normal bias
- [x] Step 3: tilted sun path
- [x] Step 4: texel snapping and quantised sun angle
- [x] Step 5: single hard comparison tap with nearest filtering
- [x] Update docs/chapter24.md (main session)
- [x] Review (reviewer)
- [x] Review findings resolved (implementer)
- [x] Chapter log, glossary, design notes (implementer)

## Review

Reviewer, 2026-12-24. I checked steps 1-5 and the "Artefacts" section of docs/chapter24.md. `check-chapters.sh --all`
passes (the only warnings are old dead-field warnings in files this task did not touch) and `check-chapters.sh 23 24 --test` passes.
I looked for these and found no problem: the gates (the binding and the field are both since24 / `SUN_SHADOW_INPUTS`,
and chapter 23's `sun_intensity` is kept under `until23`), the texel-size derivation (row 0 of P·V has length
2/width, so the result is width/2048), the slope-bias maths (the normal offset b gives a depth margin of b/cosθ against
a need of about ½·t·tanθ, so `sin` scaling is the right choice and 1.5 texels leaves about 3x headroom), the wrap of
`quantise_sun_fraction` to 1.0, and single-sided culling (the material has no double-sided foliage, so N·L gating does
not darken the back sides of plants).

1. **perf/docs**, `src/sun_shadow.rs:219` with the claims at `src/sun_shadow.rs:245-246` and `docs/chapter24.md:222`.
   `snap_to_texels` keeps `local.z` (the player's component along the sunlight) unsnapped. So the camera translation,
   and with it `sun_view_projection`, changes whenever the player moves with any component along the sun direction.
   That covers almost every step, jump and fall. `sun_material_inputs_changed` is then true every frame while the
   player moves, and the material is rewritten each time. The texel grid is still stable, so this is not a visual bug.
   But the "only when a texel or step is crossed" claim in the doc comment, the step 4 Log and the chapter text is false.
   Fix: also round `local.z`, for example to whole blocks or to texel multiples. Moving along the view direction does
   not shift an orthographic grid, so this is harmless; it shifts the depth range by at most half a step, which is well
   inside the ±128 range. Add `offset.z` to the snapping test (line 410) accordingly. The alternative is to drop the
   claim in all three places.
2. **docs**, `docs/chapter24.md:202`. "the sky is a little dimmer at midday" is wrong. `sun_intensity` is
   `smoothstep(-0.15, 0.25, height)`, and the noon height of 0.906 still saturates it to 1.0, so midday brightness is
   unchanged. The real effect is that dawn and dusk ramp about 10% more slowly, because the height is scaled by
   cos 25° while the sun is near the horizon. The same idea in `src/sky.rs:133` ("scales the height by cos") is
   accurate, but that comment could add that the noon intensity is still 1. Fix: reword the chapter sentence.
3. **nit**, `src/sky.rs:150`. `SUN_ORBIT_TILT` is `pub` only for a unit test in `sun_shadow.rs`. `sky.rs` is already
   a known mixed plugin + API module (plugins.md, TODO), and this adds three more public items to it. Consider
   making the constant private and writing the test with `sun_orbit_normal()` (for example, noon = the orbit normal
   rotated by 90° about X) or with literal values. Alternatively, accept it and mention it in the item's doc comment as
   the exception rule asks.
4. **nit**, `docs/chapter24.md:58,108,120`. The earlier sections still describe the x-y orbit with `Vec3::Z` as up,
   linear filtering + PCF, and the constant 0.3-block bias. The Artefacts section revises each of these later, which
   works as a narrative. But a reader who skims back to "Sampling the shadow map" learns about PCF without being told
   it gets removed. A short forward reference ("we'll revisit this under Artefacts") in those three places would help.
   This is the user's call, because the text is in their voice.
5. **nit/tuning**, `assets/shaders/chunk_light.wesl:49`. `SUN_SHADOW_DEPTH_BIAS` is unchanged after PCF was removed,
   which the Log rightly flags. Before closing the task, confirm in game that sun-facing floors show no speckle at
   0.0001. The bias is 0.05 blocks today, which is the main source of the remaining peter-panning on flat ground.

No bugs found in the ECS ordering, the gates, panics, or older chapters.

## Log

- 2026-12-24 main session: wrote the plan from the shadow analysis; user approved all five steps.
- 2026-12-24 implementer (step 1): added `ChunkLightExtension::sun_direction` (`#[uniform(104)]`, since24, default
  `Vec3::Y`), set in `follow_player` from `sun_from_player(time_of_day.fraction)` next to the view-projection;
  `sun_material_inputs_changed` now also compares the direction (unit test extended). Shader: `sun_shadow_visibility`
  returns 0 when `dot(normalize(world_normal), sun_direction) <= 0` before any map lookup. Deviation: early return
  instead of `step(0.0, n_dot_l) * map_visibility` (same result, skips the projection and samples; same pattern as the
  existing frustum early-out). Checks: chapters 23 and 24 ok, `cargo test --bin main` 38 passed, chapter 24 ran 20 s
  without shader errors. Try in game: slopes and walls facing away from the sun should be uniformly shadowed, with no
  sawtooth on slopes near the sun angle.
- 2026-12-24 implementer (step 2): shader only. Replaced `SUN_SHADOW_NORMAL_BIAS` with `sun_normal_bias(n_dot_l)` =
  `max(1.5 * sqrt(1 - n_dot_l²), 0.2)` texels (`SUN_SHADOW_SLOPE_BIAS_TEXELS`, `SUN_SHADOW_MIN_BIAS_TEXELS`), times
  `sun_texel_world_size()`, derived in the shader from the length of the view-projection's first row (2 / width) and
  `textureDimensions` (0.125 blocks today), so no new uniform and it follows `shadow_distance`/`resolution`.
  `shadow_coords` now takes the unit normal and the bias; the N·L from step 1 is reused. Kept
  `SUN_SHADOW_DEPTH_BIAS = 0.0002` (it is the only bias left on sun-facing surfaces, where the normal offset is
  0.025 blocks; shrinking it needs a visual check, best after step 5 removes PCF) and fixed its comment (0.05 blocks
  with the 256-block depth range, not 0.026). Checks: chapters 23 and 24 ok, `cargo test --bin main` 38 passed,
  chapter 24 ran 20 s without shader errors. Try in game: flat ground and sun-facing slopes should keep contact
  shadows right at the caster's base; grazing slopes should show no acne.
- 2026-12-24 implementer (step 3): moved the sun direction into `sky.rs` as the shared `sun_direction(fraction)`
  (since24): the old x-y circle rotated by `SUN_ORBIT_TILT` = 25° around +X (noon leans towards +Z, sunrise/sunset
  stay at +X/-X). `sun_from_player` in `sun_shadow.rs` is gone; the sun camera and the sun-direction uniform call
  `sun_direction`. Camera up is now `sun_orbit_normal()` (+Z rotated by the tilt), perpendicular to every sun
  direction. `TimeOfDay::sun_intensity` uses `sun_direction(..).y` under since24 (old formula kept under until23, so
  chapter 23 is unchanged); sunrise/sunset fractions are the same, peak height is cos 25°. Tests: cardinal test
  rewritten for tilted values, new tests for noon not being vertical and directions being unit and perpendicular to
  the orbit normal (40 passed). Checks: chapters 23 and 24 ok, chapter 24 ran 20 s without errors. Try in game: at noon
  shadows of walls/trees should fall towards -Z instead of straight down, and vertical faces should no longer flicker
  at noon.
- 2026-12-24 implementer (step 4): `sun_shadow.rs` only. `follow_player` now quantises the time of day with
  `quantise_sun_fraction` (round to `SUN_ANGLE_STEP_DEGREES` = 0.25°, 1440 steps/day) and uses that one fraction for
  the sun camera and the sun-direction uniform; `update_sun_intensity` keeps the smooth fraction. The camera centre is
  `snap_to_texels(player, sun_camera_rotation(fraction), config.texel_size())`: right/up components in the camera
  basis rounded to whole texels (`SunShadowConfig::texel_size` = `2 * shadow_distance / resolution` = 0.125), the
  view-direction component kept. Split `sun_camera_rotation` out of `sun_camera_transform` (which now takes the
  already snapped target) so snapping can use the rotation before the position is known. Side effect: the material is
  now rewritten only when a texel or a sun step is crossed, not every frame. Tests: snapping idempotent and within
  half a texel, nearby positions snap to the same centre, quantisation stable within a step (43 passed). Checks:
  chapters 23 and 24 ok, chapter 24 ran without errors. Try in game: walk slowly and watch a shadow edge; it should
  stay fixed instead of shimmering, and with time running shadows should step in small jumps (roughly every 0.25° of
  sun) instead of crawling.
- 2026-12-24 implementer (step 5): `sample_sun_visibility` is now one `textureSampleCompare` at the receiver's UV
  (no clamping needed, `shadow_coords` already rejects out-of-frustum receivers); `sun_depth_image` uses `Nearest`
  min/mag filtering, so each comparison reads one texel and edges follow the texel grid. Updated doc comments (sampler,
  `sample_sun_visibility`, and `sun_shadow_visibility`, whose comment still said `step` and "four samples"; it now
  describes the early return and one sample). Kept 2048 resolution: with 0.125-block texels a block edge spans 8
  texels, which should read as sharp steps; 4096 would halve the stair size at 4x memory if edges look too jagged.
  Kept `SUN_SHADOW_DEPTH_BIAS = 0.0002`: without PCF the comparison footprint shrinks from ~1.5 texels to half a
  texel, so it could likely drop (e.g. 0.0001), but I could not verify visually that sun-facing floors stay acne-free,
  so it needs an in-game check first. Checks: chapters 23 and 24 ok, `cargo test --bin main` 43 passed, chapter 24 ran
  20 s without shader errors. Try in game: shadow edges should be crisp, blocky steps with no soft fringe; watch flat,
  sun-facing floors for any new speckled acne (if it appears, the depth bias was carrying PCF's share and must stay).
- 2026-12-24 main session: rewrote the "Artefacts" section of docs/chapter24.md (the pasted analysis) into five teaching subsections matching steps 1-5; fixed two numbered lists split onto separate lines.
- 2026-12-24 implementer (review findings 1 and 3, log/notes): `snap_to_texels` now also rounds the view-direction
  component (`local.z`) to whole blocks, so the sun matrix, and with it the material, only changes when the player
  crosses a texel or block or the sun crosses a step; doc comments of `snap_to_texels` and `follow_player` say so.
  Tests: the idempotence test now allows z to move up to half a block and checks it lands on a whole block; new
  `view_direction_component_rounds_to_whole_blocks` (44 passed). docs/chapter24.md "Keeping the shadows still": the
  rounding sentence now rounds z to whole blocks, plus the harmlessness sentence and the "bonus" sentence. Finding 3:
  `SUN_ORBIT_TILT` is now private. Deviation: the test using it is in `sun_shadow.rs`, not a child of `sky`, so
  `super::` cannot reach it; the test now uses a literal 25° instead (the reviewer's alternative). Findings 2, 4 and 5
  left open as asked (2: the "dimmer at midday" sentence in chapter24.md is still wrong; 5: try lowering
  `SUN_SHADOW_DEPTH_BIAS` to 0.0001 and watch sun-facing floors for speckle). Notes: two bullets in
  notes/chapters/chapter24.md, glossary terms N·L/terminator, acne/peter-panning, slope-scaled bias, stable shadow
  map/texel snapping, sun path tilt (and fixed the stale sun shadow view / visibility entries), and a shadow-quality
  bullet in notes/design/lighting.md (also fixed its stale "+Z up" sentence). Checks: `check-chapters.sh 23 24 --test`
  ok. Try in game: stand still or walk straight towards/away from the sun; shadows should not shimmer, and walking
  should not cause per-frame material updates.
