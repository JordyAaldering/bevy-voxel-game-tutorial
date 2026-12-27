import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
};
@if(SUN_SHADOW_INPUTS) import bevy_pbr::render::view_transformations::{
    direction_view_to_world, frag_coord_to_ndc, position_ndc_to_view,
};

struct ChunkLightParams {
    sun_intensity: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> chunk_light: ChunkLightParams;
@if(SUN_SHADOW_INPUTS)
@group(constants::MATERIAL_BIND_GROUP) @binding(101)
var<uniform> sun_view_projection: mat4x4<f32>;

@if(SUN_SHADOW_INPUTS)
@group(constants::MATERIAL_BIND_GROUP) @binding(102)
var sun_depth_texture: texture_depth_2d;

@if(SUN_SHADOW_INPUTS)
@group(constants::MATERIAL_BIND_GROUP) @binding(103)
var sun_depth_sampler: sampler_comparison;

@if(SUN_SHADOW_INPUTS)
/// Unit vector towards the sun in world space, from the same time of day as `sun_view_projection`.
@group(constants::MATERIAL_BIND_GROUP) @binding(104)
var<uniform> sun_direction: vec3<f32>;

@if(SUN_SHADOW_INPUTS)
/// How strongly shadows apply, 0 to 1, computed from the sun height on the CPU
/// (`sun_shadow_strength` in sky/sun.rs): fades shadows out between sun heights of about 15 and 3 degrees.
@group(constants::MATERIAL_BIND_GROUP) @binding(105)
var<uniform> shadow_strength: f32;

// Brightness lost per light level
const FALLOFF_PER_LEVEL: f32 = 0.32;
// Must match `MAX_LIGHT_LEVEL` in light.rs
const LEVELS: f32 = 17.0;
// Minimum brightness to avoid pitch-black unlit areas
const MIN_BRIGHTNESS: f32 = 0.2;

@if(SUN_SHADOW_INPUTS)
/// Normal offset in shadow-map texels for a surface seen edge-on by the sun (sine of the angle is 1).
/// A texel's depth spread over a tilted surface grows with that sine, so the offset scales with it.
/// 2.5 covers the reach of the 3x3 filter (texel centres up to 2 texels from the lookup) with margin.
const SUN_SHADOW_SLOPE_BIAS_TEXELS: f32 = 2.5;
@if(SUN_SHADOW_INPUTS)
/// Smallest normal offset in texels, used for surfaces facing the sun head-on.
/// Kept small so shadows stay attached to their casters (no peter-panning).
const SUN_SHADOW_MIN_BIAS_TEXELS: f32 = 0.2;
@if(SUN_SHADOW_INPUTS)
/// Reverse-Z comparison bias in normalized depth, about 0.05 blocks with today's 256-block depth range.
/// Adding it moves the reference toward the light and covers depth rounding on sun-facing surfaces,
/// where the slope-scaled normal offset is at its minimum.
const SUN_SHADOW_DEPTH_BIAS: f32 = 0.0002;
@if(SUN_SHADOW_INPUTS)
/// Smallest normal offset in blocks for marching-cubes terrain, the *terrace offset*.
/// Terrain is lit with smooth normals, but its facets form a staircase around that smooth surface;
/// looked up from the facet itself, the steps shadow each other (sawtooth). Half a block lifts the
/// lookup above the steps. Raise it if sawtooth remains on shallow slopes, lower it if received shadows
/// near slopes detach from their casters.
const SUN_SHADOW_TERRACE_OFFSET: f32 = 0.5;
@if(SUN_SHADOW_INPUTS)
/// Spacing of the 3x3 filter taps around the lookup point, in texels. Each tap blends a 2x2 texel
/// comparison (linear sampler), so the nine together weigh texel centres up to 2 texels away, the nearest
/// most. That is wide enough that, after the 0.5 threshold, slivers of about 1.5 texels or thinner vanish
/// and corners round off: the long needles that low-poly outlines throw at a low sun. Features of about
/// 2.5 texels and wider (a tree trunk) survive. Smaller keeps more detail, larger smooths more.
const SUN_SHADOW_FILTER_SPACING_TEXELS: f32 = 1.0;
@if(SUN_SHADOW_INPUTS)
/// Filtered visibility at which an edge flips from shadow to light.
const SUN_SHADOW_EDGE_THRESHOLD: f32 = 0.5;
@if(SUN_SHADOW_INPUTS)
/// Width of the edge ramp in screen pixels; one pixel anti-aliases the edge without softening it.
const SUN_SHADOW_EDGE_PIXELS: f32 = 1.0;
@if(SUN_SHADOW_INPUTS)
/// Narrowest half-width of the ramp in visibility, so a flat filtered value (zero `fwidth`) still gives a
/// valid `smoothstep` instead of dividing by zero.
const SUN_SHADOW_MIN_EDGE_HALF_WIDTH: f32 = 1e-4;

@if(SUN_SHADOW_INPUTS)
/// World-space width of one shadow-map texel, in blocks (0.125 today: 256 blocks over 2048 texels).
/// The first row of an orthographic view-projection is the camera's right axis scaled by 2 / width,
/// so its length gives the covered width without a separate uniform; dividing by the texture width
/// gives one texel. Assumes a square map and an orthographic sun camera.
fn sun_texel_world_size() -> f32 {
    let ndc_per_block = length(vec3(sun_view_projection[0].x, sun_view_projection[1].x, sun_view_projection[2].x));
    return 2.0 / (ndc_per_block * f32(textureDimensions(sun_depth_texture).x));
}

@if(SUN_SHADOW_INPUTS)
/// Slope-scaled normal offset in blocks for a receiver with the given N·L (cosine of the angle to the sun).
/// Grows with the sine of the angle, `sqrt(1 - n_dot_l²)`, from the minimum on sun-facing surfaces to
/// `SUN_SHADOW_SLOPE_BIAS_TEXELS` texels at grazing angles, where one texel spans the most depth.
/// Back faces (`n_dot_l <= 0`) also get a value, which the caller discards; the clamp keeps rounding
/// above 1 harmless.
fn sun_normal_bias(n_dot_l: f32) -> f32 {
    let sine = sqrt(clamp(1.0 - n_dot_l * n_dot_l, 0.0, 1.0));
    let texels = max(SUN_SHADOW_SLOPE_BIAS_TEXELS * sine, SUN_SHADOW_MIN_BIAS_TEXELS);
    return texels * sun_texel_world_size();
}

@if(SUN_SHADOW_INPUTS)
/// The flat normal of the triangle being drawn, rebuilt from screen-space derivatives of its position,
/// and turned to the same side as the interpolated `smooth_normal` (this avoids depending on winding or on
/// the y direction of screen space). Terrain meshes store smooth lighting normals, so this is the only way
/// back to the facet.
///
/// The position comes from the fragment coordinate and depth, in view space (relative to the camera), not
/// from the interpolated world position. Far from the origin, world coordinates are rounded to a step
/// (about 0.001 block at x = 10 000) that is close to the distance between neighbouring pixels on a
/// nearby surface (about 0.002 block at 3 blocks), so their derivatives are noise. The fragment's x and y
/// are exact pixel centres and its depth is precise relative to the distance, so the view-space points
/// lie on the triangle's plane to about one part in a million, anywhere in the world.
///
/// Derivatives are exact per triangle, also at its edges, but need uniform control flow: call it at the
/// top of `fragment`, before anything that can `discard` or return early. Falls back to `smooth_normal`
/// when the derivatives are degenerate (a triangle seen exactly edge-on). Costs one matrix product,
/// two derivatives and a cross product per fragment.
fn facet_normal(frag_coord: vec4<f32>, smooth_normal: vec3<f32>) -> vec3<f32> {
    let view_position = position_ndc_to_view(frag_coord_to_ndc(frag_coord));
    let facet = direction_view_to_world(cross(dpdx(view_position), dpdy(view_position)));
    let length_squared = dot(facet, facet);
    if length_squared <= 1e-24 {
        return smooth_normal;
    }

    let unit = facet * inverseSqrt(length_squared);
    return select(-unit, unit, dot(unit, smooth_normal) >= 0.0);
}

@if(SUN_SHADOW_INPUTS)
/// Normal offset in blocks for the facet staircase of marching-cubes terrain, from how much the smooth
/// lighting normal and the facet normal disagree (the sine of the angle between them).
/// Block faces, flat ground and models have equal normals and get zero, so they keep the small slope-scaled
/// offset and shadows that touch their casters. From about 9 degrees of disagreement it is the full
/// `SUN_SHADOW_TERRACE_OFFSET`; the smooth ramp in between avoids jumps at facet borders.
fn terrace_offset(smooth_normal: vec3<f32>, facet_normal: vec3<f32>) -> f32 {
    let sine = length(cross(smooth_normal, facet_normal));
    return SUN_SHADOW_TERRACE_OFFSET * smoothstep(0.02, 0.15, sine);
}

@if(SUN_SHADOW_INPUTS)
/// Projects a receiver, pushed `normal_bias` blocks along its unit normal, into sun UV and reverse-Z depth.
/// The normal is the smooth lighting normal, so on terrain the lookup point lies above the smooth surface
/// rather than inside the facet staircase; the push also moves the lookup sideways by up to `normal_bias`.
/// A zero W marks invalid W or coordinates outside the finite sun frustum; otherwise XY is
/// flipped from NDC to texture UV once and biased depth is clamped.
fn shadow_coords(world_position: vec3<f32>, unit_normal: vec3<f32>, normal_bias: f32) -> vec4<f32> {
    let offset_position = world_position + unit_normal * normal_bias;
    let clip = sun_view_projection * vec4(offset_position, 1.0);
    if clip.w <= 0.0 {
        return vec4(0.0);
    }

    let ndc = clip.xyz / clip.w;
    if any(ndc.xy < vec2(-1.0)) || any(ndc.xy > vec2(1.0)) ||
        ndc.z < 0.0 || ndc.z > 1.0 {
        return vec4(0.0);
    }

    let uv = ndc.xy * vec2(0.5, -0.5) + vec2(0.5);
    let depth = clamp(ndc.z + SUN_SHADOW_DEPTH_BIAS, 0.0, 1.0);
    return vec4(uv, depth, 1.0);
}

@if(SUN_SHADOW_INPUTS)
/// Filtered sun visibility in [0, 1]: the mean of a 3x3 grid of comparison taps,
/// `SUN_SHADOW_FILTER_SPACING_TEXELS` apart, around `shadow_uv`. The linear comparison sampler blends each
/// tap's 2x2 texel results, so together they weigh texel centres up to 2 texels away, the nearest most, and
/// the value varies smoothly with the lookup position instead of jumping per texel. Uses the `Level`
/// variant (no implicit derivatives), so it is valid in any control flow. Taps past the map border stay on
/// the border texels (`ClampToEdge`); receivers outside the frustum are rejected by the caller.
/// Costs nine filtered comparison samples.
fn filtered_sun_visibility(shadow_uv: vec2<f32>, shadow_depth: f32) -> f32 {
    let step = SUN_SHADOW_FILTER_SPACING_TEXELS / vec2<f32>(textureDimensions(sun_depth_texture));
    var sum = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let uv = shadow_uv + vec2(f32(x), f32(y)) * step;
            sum += textureSampleCompareLevel(sun_depth_texture, sun_depth_sampler, uv, shadow_depth);
        }
    }
    return sum / 9.0;
}

@if(SUN_SHADOW_INPUTS)
/// Turns the filtered visibility into a hard edge: 0 below `SUN_SHADOW_EDGE_THRESHOLD`, 1 above it, with a
/// ramp about `SUN_SHADOW_EDGE_PIXELS` wide on screen in between. The ramp's half-width is the visibility
/// change per pixel (`fwidth`), so the edge is anti-aliased but as sharp close up as far away; the contour
/// itself is where the filtered value crosses 0.5, a smooth line rather than texel steps.
/// `fwidth` needs uniform control flow: call it from code that every fragment of a quad reaches.
/// The half-width is capped at 0.5, where the ramp covers the whole range (the plain filtered value), so
/// pixels whose quad neighbours land on a rejected lookup or a shadow-map depth discontinuity turn soft
/// rather than wrong.
fn thresholded_sun_visibility(filtered: f32) -> f32 {
    let half_width = clamp(0.5 * SUN_SHADOW_EDGE_PIXELS * fwidth(filtered), SUN_SHADOW_MIN_EDGE_HALF_WIDTH, 0.5);
    return smoothstep(SUN_SHADOW_EDGE_THRESHOLD - half_width, SUN_SHADOW_EDGE_THRESHOLD + half_width, filtered);
}

@if(SUN_SHADOW_INPUTS)
/// Returns shadow visibility: zero for surfaces facing away from the sun, otherwise the shadow map's
/// thresholded answer, treating the finite map boundary as fully lit.
/// The N·L gate exists because a depth comparison at grazing angles is ill-conditioned and gives sawtooth
/// acne on marching-cubes slopes; it keeps the terminator a hard edge.
/// The gate uses the smooth lighting normal (`world_normal`), which varies across a hill, so the terminator
/// moves gradually over curved terrain instead of whole facets switching at once. A facet that faces away
/// from the sun can therefore be lit; the terrace offset keeps it out of its neighbours' shadow.
/// The same N·L sizes the slope-scaled normal offset (`sun_normal_bias`); the larger of that and
/// `terrace_offset` is used, along the smooth normal.
/// The edge threshold takes `fwidth`, so there are no early returns: every fragment samples and the N·L
/// and frustum gates are applied afterwards with `select`. Frustum-rejected lookups never reach the result,
/// so clamped edge texels cannot create distant shadows. Call it in uniform control flow (at the top of
/// `fragment`, before anything that can `discard`). Costs one matrix projection and nine filtered
/// comparison samples per fragment, back faces included.
/// Near the horizon the whole result fades to 1 by `shadow_strength`.
fn sun_shadow_visibility(world_position: vec3<f32>, world_normal: vec3<f32>, facet: vec3<f32>) -> f32 {
    let unit_normal = normalize(world_normal);
    let n_dot_l = dot(unit_normal, sun_direction);
    let normal_bias = max(sun_normal_bias(n_dot_l), terrace_offset(unit_normal, facet));
    let coords = shadow_coords(world_position, unit_normal, normal_bias);
    let visibility = thresholded_sun_visibility(filtered_sun_visibility(coords.xy, coords.z));
    let in_frustum = select(1.0, visibility, coords.w != 0.0);
    let shadowed = select(0.0, in_frustum, n_dot_l > 0.0);
    return mix(1.0, shadowed, shadow_strength);
}

// The baked light replaces Bevy's lighting, so there is no sun to tell faces apart.
// Instead, every face is darkened by a fixed amount depending on the direction it faces.
// With sun shadows the mesh normals of terrain are smooth, so this gets the facet normal rebuilt in the
// fragment shader, which keeps the faceted look.
fn face_shading(normal: vec3<f32>) -> f32 {
    // Top 1.0, bottom 0.6, sides along z 0.8, sides along x 0.7
    return 0.8 + 0.2 * normal.y - 0.1 * abs(normal.x);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    // Before anything that can discard: derivatives (facet normal, shadow edge) need uniform control flow
    var facet = normalize(in.world_normal);
    var shadow_visibility = 1.0;
    @if(SUN_SHADOW_INPUTS) {
        facet = facet_normal(in.position, facet);
        shadow_visibility = sun_shadow_visibility(in.world_position.xyz, in.world_normal, facet);
    }

    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

    // x is the block light, y the sky light, both normalised.
    // Shadows attenuate sky light without dimming block light or the night floor.
    let sky_light = in.uv_b.y * chunk_light.sun_intensity * shadow_visibility;
    let level = max(in.uv_b.x, sky_light);
    let brightness = max(MIN_BRIGHTNESS, exp2(-(1.0 - level) * LEVELS * FALLOFF_PER_LEVEL));
    let shading = face_shading(facet);

    var out: FragmentOutput;
    out.color = vec4<f32>(base_color.rgb * brightness * shading, base_color.a);
    // Still applies fog and other post-lighting effects
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
