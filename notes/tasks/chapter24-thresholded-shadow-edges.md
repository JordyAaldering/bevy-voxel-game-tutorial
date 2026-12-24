# Thresholded shadow edges

Chapter: 24
Status: done
Request: yes, apply the 4-sample version and update the chapter

Context: after notes/tasks/chapter24-sharper-sun-shadows.md (step 5: single `textureSampleCompare` with `Nearest`
filtering) shadow edges are hard texel staircases. At a low sun each 0.125-block texel projects to a long sliver on
the ground (≈ 0.125 / sin(elevation) blocks), so edges show a distinct, regular sawtooth (user screenshots
docs/img/screenshot_1798110322.png). Agreed fix: filter, then threshold at 0.5, so edges stay hard but follow smooth
lines instead of the texel grid.

## Plan

Written by the main session; the user approved it directly.

- `src/sky.rs` `sun_depth_image`: comparison sampler `min_filter`/`mag_filter` back to `Linear` (hardware 2×2
  comparison filtering). Update its doc comment (it currently explains Nearest).
- `assets/shaders/chunk_light.wesl` `sample_sun_visibility`: four `textureSampleCompare` taps at ±0.5 texel in x and
  y (together a 3×3 tent filter over the texels), averaged, then thresholded at 0.5. Use a narrow ramp around 0.5
  rather than a pure `step`, sized in screen space with `fwidth` of the filtered value so the edge is about one pixel
  wide (anti-aliased but still sharp); if `fwidth` is not allowed where the function is called (uniform control flow:
  it runs after the N·L early return and the frustum early return), either restructure so the derivative is taken in
  uniform control flow or use a fixed narrow `smoothstep(0.45, 0.55, v)` and note why in the doc comment. Clamp tap
  UVs only if needed (receivers outside the frustum are rejected earlier; a ±0.5 texel tap at the border can still
  reach outside: clamp-to-edge sampler makes that safe, check). Named constants for the tap offset and ramp.
  Update doc comments that say "single sample / no PCF".
- Depth bias: the filter footprint grows from one texel to about 2×2, so check whether `SUN_SHADOW_DEPTH_BIAS` and the
  slope-scaled normal bias (`SUN_SHADOW_MIN_BIAS_TEXELS` etc.) still suffice; acne would show up as speckles that the
  threshold turns into hard blobs. Reason about it from the footprint; adjust only with a written justification.
- Texel snapping (`snap_to_texels`) stays: it keeps the thresholded contour stable.
- Checks: `scripts/check-chapters.sh 23 24 --test`; run chapter 24 briefly for shader errors.
- The main session updates docs/chapter24.md ("Sharp edges"); then a reviewer reviews.

## Steps

- [x] Plan (planner)
- [x] Plan approved (user)
- [x] Linear comparison sampler and doc comment (sky.rs)
- [x] Four-tap filter with thresholded edge in `sample_sun_visibility`; constants; doc comments
- [x] Bias check, checks run
- [x] Update docs/chapter24.md (main session)
- [x] Review (reviewer)
- [x] Review findings resolved (implementer)
- [x] Chapter log, glossary, design notes (implementer)

## Review

Reviewer, 2026-12-24. I found no bugs in the shader logic. The tent filter, the threshold, the `select` gates
and the uniform-control-flow restructure are all correct. The N·L and frustum gates are applied after
`fwidth`, so a back-face or rejected neighbour lane changes only the ramp width and never which branch runs.
WGSL uniformity is fine because the early returns in `shadow_coords` / `facet_normal` reconverge at the call.
The slope bias of 1.5 texels covers the 1.5-texel tent support, so the bias reasoning in the Log holds.
`scripts/check-chapters.sh 23 24` passes. Everything is new in chapter 24, so no gates are involved.

1. docs, docs/chapter24.md:252. "Like `dpdx`, it needs uniform control flow" is a forward reference.
   `dpdx`/`dpdy` and the term *uniform control flow* are only introduced at lines 308 and 321 ("Smooth normals for the
   terrain"). A reader at "Sharp edges" has not met either. Fix: define uniform control flow here (one
   sentence: derivatives compare neighbouring pixels, so all pixels of a 2×2 quad must run the call). Then let
   line 321 refer back to it ("like `fwidth` in Sharp edges").
2. docs, docs/chapter24.md:238-239 and 226. "a shadow edge at an angle becomes a straight line" overclaims. The
   kernel reaches only about 1.5 texels, so an edge almost parallel to a texel axis (long runs, then a one-texel
   step) still shows each step, now as a rounded S over about three texels. Only steep diagonals come out close
   to straight. Also, line 226 says "we no longer need PCF" and the section then brings the same four PCF taps
   back. Fix: say "runs smoothly between the steps, so the sawtooth becomes a gentle wave/near-straight line".
   Open with something like "PCF's blur hides the snapped edges, but makes them soft" instead of "no longer
   need PCF".
3. docs, docs/chapter24.md:88 vs the threshold (chunk_light.wesl:185). The Leaves section promises "a leaf texture
   with holes should cast a shadow with holes". Leaf texels are 1/16 block, half a shadow texel. Before, PCF
   turned holes into grey dapples. Now each tent footprint snaps to 0 or 1, so sparse holes (under about 50%
   coverage in a 3×3 footprint) disappear and dense ones merge into blobs. The same applies to any caster
   thinner than about one texel (0.125 blocks): a one-texel line gives filtered visibility of exactly 0.5, right
   on the threshold, so its shadow vanishes or breaks up. Fix: one sentence in "Sharp edges" (the "fine detail
   … rounded blobs" paragraph is the right place) that names leaves and thin casters explicitly. No code change
   needed unless the user wants dappled leaves back.
4. docs, assets/shaders/chunk_light.wesl:184. "pixels whose neighbours see a different surface" is wrong. All four
   lanes of a quad rasterise the same triangle, and helper lanes extrapolate its interpolants. The real wide-
   `fwidth` cases are a rejected lookup, a shadow-map depth discontinuity near contact, or an extrapolated helper
   lane past a silhouette. Fix: reword to "pixels whose quad neighbours land on a rejected lookup or a depth
   discontinuity".
5. nit, assets/shaders/chunk_light.wesl:164 and docs/chapter24.md:237. "3x3 tent" / "the 3×3 texels around the
   lookup, with the centre weighing most" holds only when the lookup sits on a texel centre (weights 1/4, 1/2,
   1/4 per axis). On a texel corner it is an even 2×2. Strictly, the kernel is a quadratic B-spline (box ∗
   tent), which is why the value is C1-smooth. Fix: "2×2 to 3×3 texels, weighted towards the lookup".
6. docs (pending step), notes/design/lighting.md:27, notes/glossary.md:61, notes/chapters/chapter24.md:17. All three
   still describe "one `textureSampleCompare` tap with `Nearest` filtering … no PCF". This is already listed as the
   open "Chapter log, glossary, design notes" step. Noted here so it isn't forgotten. lighting.md:27 also
   says "Snapping and the single tap belong together". That should now be "snapping and the threshold".
7. nit, docs/img/screenshot_1798110322.png … _336.png. These are untracked, unreferenced 1.5 MB screenshots inside
   the mdBook source directory, and `_322` is byte-identical to `chapter24-sawtooth.png`. mdBook copies every
   file under the source dir into the site, so they would be published. Fix: the user moves them out of
   `docs/img/` or deletes them before building the book.

Performance: four filtered comparison taps now also run for back faces and alpha-discarded fragments. That
is acceptable and is documented at line 204. There are no CPU-side changes.

## Log

- 2026-12-24 main session: task created; plan approved by the user ("apply the 4-sample version and update the chapter").
- 2026-12-24 implementer: `sun_depth_image` sampler mag/min filter `Linear` (doc comment updated). Shader:
  `sample_sun_visibility` replaced by `filtered_sun_visibility` (four `textureSampleCompareLevel` taps at
  ±0.5 texel diagonally, averaged = 3x3 tent) and `thresholded_sun_visibility`
  (`smoothstep(0.5 - h, 0.5 + h, v)`, `h = clamp(0.5 * fwidth(v), 1e-4, 0.5)`, a ramp about one screen pixel
  wide). Constants `SUN_SHADOW_TAP_OFFSET_TEXELS`, `SUN_SHADOW_EDGE_THRESHOLD`, `SUN_SHADOW_EDGE_PIXELS`,
  `SUN_SHADOW_MIN_EDGE_HALF_WIDTH`.
- Deviation (the plan allowed it): `fwidth` is used, made valid by restructuring. `sun_shadow_visibility` has no
  early returns any more; it always projects and samples, then applies the frustum and N·L gates with `select`,
  and `fragment` calls it at the top next to `facet_normal`, before `alpha_discard` (which can `discard`).
  Cost: back faces now also pay the four samples. Taps use the `Level` variant so they need no derivatives.
  A pixel whose quad neighbour is a frustum-rejected lookup or a different surface gets a wide `fwidth`; the
  0.5 cap turns that pixel into the plain filtered value (soft, not wrong). `sun_normal_bias` doc updated
  (it now also runs for back faces; result discarded).
- Bias check, no change: the tent reaches texel centres up to 1 texel from the lookup (support 1.5 texels).
  A lookup `b` blocks above a plane tilted by θ to the light stays in front of the stored depth at lateral
  distance `d` while `b > d · sin θ`. The slope bias is `max(1.5 · sin θ, 0.2)` texels, so it already covers
  `d = 1.5` texels; and after the threshold, acne needs more than half the tent weight to fail, which is
  stricter than before. Depth rounding stays covered by `SUN_SHADOW_DEPTH_BIAS`.
- Checks: `scripts/check-chapters.sh 23 24 --test` both ok; chapter 24 ran 20 s with no shader/pipeline errors.
- Try in the game: low sun (morning/evening) over flat ground next to a block wall or tree; the shadow edge
  should be hard but run in straight/diagonal lines without the regular texel sawtooth. Also check slopes for
  speckle acne and the terminator on hills.
- 2026-12-24 main session: rewrote "Sharp edges" in docs/chapter24.md (nearest-filter sawtooth, filter-then-threshold, fwidth ramp, no early returns), fixed the N·L paragraph that said back faces skip the lookup, added docs/img/chapter24-sawtooth.png (copy of the user screenshot_1798110322.png).
- 2026-12-24 implementer (review findings, code/notes only): #4 fixed in the `thresholded_sun_visibility` doc
  ("quad neighbours land on a rejected lookup or a shadow-map depth discontinuity"). #5 fixed in code comments
  (`SUN_SHADOW_TAP_OFFSET_TEXELS`, `filtered_sun_visibility`, `sky.rs` sampler doc): "2x2 to 3x3 texels, weighted
  towards the lookup (a quadratic B-spline)" instead of "3x3 tent". #6: lighting.md hard-edges decision rewritten
  (four taps + threshold + fwidth ramp, "snapping and the threshold belong together", uniform-control-flow rule,
  thin-caster/leaf limit); glossary "Sun shadow visibility" updated and "Filter-then-threshold" added; chapter
  log bullet added. #1-3 and the docs side of #5 belong to the main session (docs/chapter24.md); #7 is for the user
  (screenshots in docs/img/ would be published). `scripts/check-chapters.sh 23 24`: both ok.
