# Move the chapter 24 sun camera around the sun orbit

Chapter: 24
Status: open
Request: Work in /home/jordy/Documents/bevy-voxel. This is the next coding-mode task for chapter 24: apply step 2 from docs/chapter24.md: Move and rotate the sun camera as the time of day changes, so its view always points along the sunlight. Existing step 1 is implemented in src/sun_shadow.rs, including a 64-block orthographic depth view, 1024x1024 copied depth, and the review scheduling fix. Read the implementation, docs, sky TimeOfDay semantics, chapter workflow notes, and chapter gates. Write a new or appropriately updated task plan under notes/tasks/ (do not modify code) defining the smallest chapter-24-only change. Explicitly decide/document sun orbit convention from fraction semantics (0 midnight, .5 noon), camera near/far coverage, the up-vector to avoid noon singularity, system scheduling, behavior at night/horizon, tests, docs, and prior-chapter compatibility. Preserve the voxel-only lighting model; this step still must not add casters/material sampling/DirectionalLight. Return plan path and summary.

## Plan

### Approach

Extend the existing private player-follow logic in src/sun_shadow.rs into one chapter-24-only PostUpdate system that computes both translation and rotation from the existing TimeOfDay. Reuse the step-1 orthographic projection and render/copy path unchanged, keep the public surface at only SunShadowPlugin and its two configuration fields, and add a private pure helper plus focused tests so the orbit convention is explicit and reviewable. No chapter root wiring, caster selection, render-layer population, material binding, shader sampling, or lighting-model change is needed.

Use this sun-source orbit in the x-y plane: sun_from_player(fraction) = (sin(TAU * fraction), -cos(TAU * fraction), 0). This matches the signed height used by TimeOfDay::sun_intensity: fraction 0 is midnight below the world, .25 is the +X horizon, .5 is noon directly +Y, and .75 is the -X horizon. Place the camera at player + shadow_distance * sun_from_player, aim it at the player, and its forward direction is therefore the sunlight ray toward the world, -sun_from_player. East/west world labels are intentionally not assigned; +X/-X are only the stable horizon convention.

Use Vec3::Z as the looking_at up-vector. The orbit and every view direction lie in the x-y plane, so +Z is perpendicular to all of them and removes the noon/midnight singularity caused by +Y. Retain near 0 and far 2 * shadow_distance: the camera remains one distance from the player, so the range covers one distance before and behind the player along the light ray, while the fixed square footprint covers plus/minus one distance across the view plane. Do not add arbitrary padding in this step.

At the horizon (.25/.75), keep the camera horizontal. At night, continue the full orbit below the player rather than freezing, clamping, or disabling it. This agrees with signed twilight intensity and keeps fraction wraparound continuous. The camera follows the Player root, never PlayerCamera yaw, pitch, or eye offset.

### Files and items

- src/sun_shadow.rs (SunShadowConfig, follow_player; existing chapter-24-only module):
  - Replace the fixed +Y offset with a private orbit helper and a private camera-update system that writes one complete Transform from player position, wrapped fraction, distance, and fixed +Z up.
  - Keep projection, target resolution, camera order, layer, depth prepass, extraction, and copy scheduling unchanged.
  - Read TimeOfDay in the system and keep it in PostUpdate.before(TransformSystems::Propagate). SkyPlugin advances time in Update, so the view sees the latest fraction and propagation/extraction sees this frame translation and rotation. Preserve the step-1 lag fix and add no cross-plugin call or shared system set.
  - Add private #[cfg(test)] tests for the cardinal fractions, player offset, camera-to-player forward direction, finite/non-degenerate noon and midnight rotations, +Z roll reference, and equivalent wrapped fractions (0 and 1). Use tolerances for trigonometric values.
  - Update comments that still call rotation deferred or the transform fixed. The public surface remains only SunShadowPlugin and its two fields; helpers, systems, resources, marker, and tests stay private.
- docs/chapter24.md (step 2): expand the step or adjacent explanation with the orbit/cardinal fractions, sunlight direction, continuous horizon/night behaviour, +Z up, and retained near/far coverage. Do not claim visible shadows yet or introduce PBR.
- notes/design/lighting.md (ch24 paragraph): record that the view follows signed TimeOfDay with +Z up, while still having no casters, sampling, material binding, or directional/PBR lighting.
- notes/glossary.md (Sun shadow view): clarify its continuous player-centred orbit; keep the persistent depth-target definition separate.
- notes/chapters/chapter24.md: add the step-2 coding entry and state that the view remains empty and visible voxel lighting is unchanged.

### Gates and prior-chapter compatibility

- sun_shadow.rs is loaded only by src/chapter24.rs, so the existing chapter-root boundary is the gate. No until23/since24 pair or retroactive docs for chapters 01-23 are needed.
- Do not edit SkyPlugin, TimeOfDay, scene.rs, chapter 01-23 roots, src/structure_editor.rs, the plugin registration, or its 64-block/1024 defaults.
- Make no save/config or asset changes. Prior-chapter behaviour remains unchanged; they do not compile the new helper/system.

### Invariants and risks

- Every finite fraction keeps the camera exactly one shadow_distance from the Player root and aimed at it; first-person camera orientation is irrelevant.
- At noon/midnight the view direction cannot be parallel to +Z, so rotation remains finite. At noon it is above +Y looking down; at midnight it is below -Y looking up.
- For distance 64, the footprint remains 128 blocks square and depth runs 0..128 from the camera, placing the player at depth 64. The rotating footprint means tall objects can be outside at a horizon/edge; that is the existing distance trade-off, not a reason for undocumented padding.
- The Update-to-PostUpdate ordering provides the newest fraction, and the PostUpdate transform update still precedes propagation and extraction.
- The orbit intentionally crosses below geometry at night and stays horizontal at sunrise/sunset; freezing or snapping would disagree with signed intensity.
- Voxel baked light remains the only lighting model: no DirectionalLight, casters on normal geometry, sampled target, material/shader binding, shadow multiplication, or PBR lighting.
- The transform work is O(1). The 1024x1024 per-frame copy is unchanged; this step adds no GPU work.

### Alternatives rejected

- +Y camera up: rejected because noon/midnight become singular.
- Clamp/freeze below the horizon: rejected because it breaks orbit continuity and can misdirect twilight.
- Derive direction from smoothed/clamped sun_intensity: rejected because it loses signed direction and azimuth.
- Add public direction/orbit configuration: rejected because no other module needs it; keep the standalone plugin private internally.
- Add a visible light, gizmo, caster selection, or sampling: rejected as later-step scope and contrary to the voxel-only model.

### Verification

1. Run scripts/check-chapters.sh --test 24, then scripts/check-chapters.sh --all; expect no new test/compile failures.
2. Inspect scripts/chapter-diff.sh 24 --stat and the focused diff: only orbit logic/tests and chapter-24 notes/docs beyond step 1, with no material, shader, render-pass, caster, or light-model changes.
3. Run chapter 24 and inspect the sun camera through the editor/debug hierarchy over an accelerated day: midnight below and looking up; .25/.75 horizontal at +X/-X and looking toward the player; noon 64 blocks above looking straight down with stable finite roll.
4. Move, jump, turn, and pause/unpause time. The view follows Player translation, ignores view orientation, uses the same-frame fraction, and continues continuously below the horizon.
5. The ordinary game view should remain exactly as before: no visible shadow, dimming, or new light, and no rendering/copy/transform errors. Layer 1 is still intentionally empty.
6. Verify the 64-block configuration still gives near/far 0..128, a midpoint at depth 64, and fraction 1 equivalent to fraction 0.

### Open questions

- None. The orbit convention, +X/-X horizon convention, continuous night/horizon behaviour, +Z up, and unchanged near/far follow from the existing TimeOfDay semantics and step-1 coverage.

## Steps

- [x] Plan (planner)
- [x] Plan approved (user)
- [x] Add a private orbit helper and update the PostUpdate player-follow system to centre, move, and rotate the camera from TimeOfDay with +Z up.
- [x] Add chapter-24-only unit tests for cardinal fractions, wraparound, targeting, forward direction, and noon/midnight stability.
- [x] Update implementation comments and chapter 24 docs/design notes without changing the target or copy path.
- [x] Run chapter 24 tests, all-chapter checks, and focused diff inspection.
- [ ] Run runtime orbit/unchanged-render checks in the game.
- [ ] Review (reviewer)
- [ ] Review findings resolved (implementer)
- [x] Update chapter log, glossary, and design notes (implementer)

## Review

Written by the reviewer after implementation.

## Log

2026-12-09 planner: researched the implemented step-1 camera, TimeOfDay semantics, chapter gates, workflow notes, and local Bevy transform API; planned the chapter-24-only orbit update without modifying code.

2026-12-09 implementer: user approved the plan; added the wrapped x-y orbit, complete PostUpdate transform update, +Z roll reference, and focused pure-helper tests while preserving the projection/render/copy path and public API.

2026-12-09 implementer deviation: chapter 24 already failed outside the orbit change because VoxelType used unqualified derive macros from a child module and its plugin tuple exceeded Bevy's supported 15 entries. Fixed those only in chapter24.rs with fully qualified derives and one nested plugin tuple so the approved chapter can be verified; behaviour and public API are unchanged.

2026-12-09 implementer: updated chapter 24 text, lighting design, glossary, implementation comments, and chapter log; explicitly kept the view empty with no caster, sampling, visible shadow, or directional-light behavior.

2026-12-09 implementer: cargo fmt completed; chapter 24 focused tests passed; scripts/check-chapters.sh --all passed chapters 01-24; scripts/chapter-diff.sh 24 --stat and git diff --check showed only chapter-24 orbit/build/docs changes plus pre-existing worktree edits. Runtime visual checks remain for the reviewer/user.
