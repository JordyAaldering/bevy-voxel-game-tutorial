import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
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

// Brightness lost per light level
const FALLOFF_PER_LEVEL: f32 = 0.32;
// Must match `MAX_LIGHT_LEVEL` in light.rs
const LEVELS: f32 = 17.0;
// Minimum brightness to avoid pitch-black unlit areas
const MIN_BRIGHTNESS: f32 = 0.2;

@if(SUN_SHADOW_INPUTS)
/// World-space normal offset in blocks, about 1.6 texels at the current target scale.
/// Keeps a receiver away from its own depth without moving it along an arbitrary axis.
const SUN_SHADOW_NORMAL_BIAS: f32 = 0.3;
@if(SUN_SHADOW_INPUTS)
/// Reverse-Z comparison bias in normalized depth, about 0.026 world units today.
/// Adding it moves the reference toward the light and complements the normal offset.
const SUN_SHADOW_DEPTH_BIAS: f32 = 0.0002;

@if(SUN_SHADOW_INPUTS)
/// Projects a normal-biased receiver into sun UV and reverse-Z depth.
/// A zero W marks invalid W or coordinates outside the finite sun frustum; otherwise XY is
/// flipped from NDC to texture UV once and biased depth is clamped.
fn shadow_coords(world_position: vec3<f32>, world_normal: vec3<f32>) -> vec4<f32> {
    let offset_position = world_position + normalize(world_normal) * SUN_SHADOW_NORMAL_BIAS;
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
/// Averages four explicit corner comparisons for inexpensive, softened shadow edges.
/// Each clamped tap uses hardware 2x2 comparison filtering: four instructions cover the larger
/// filter footprint while clamp-to-edge is restricted to receivers already inside the frustum.
fn sample_sun_visibility(shadow_uv: vec2<f32>, shadow_depth: f32) -> f32 {
    let texel_size = vec2(1.0) / vec2<f32>(textureDimensions(sun_depth_texture));
    let offset = texel_size * 0.75;
    let tap_nw = clamp(shadow_uv + vec2(-offset.x, -offset.y), vec2(0.0), vec2(1.0));
    let tap_ne = clamp(shadow_uv + vec2(offset.x, -offset.y), vec2(0.0), vec2(1.0));
    let tap_sw = clamp(shadow_uv + vec2(-offset.x, offset.y), vec2(0.0), vec2(1.0));
    let tap_se = clamp(shadow_uv + offset, vec2(0.0), vec2(1.0));

    let visibility =
        textureSampleCompare(sun_depth_texture, sun_depth_sampler, tap_nw, shadow_depth) +
        textureSampleCompare(sun_depth_texture, sun_depth_sampler, tap_ne, shadow_depth) +
        textureSampleCompare(sun_depth_texture, sun_depth_sampler, tap_sw, shadow_depth) +
        textureSampleCompare(sun_depth_texture, sun_depth_sampler, tap_se, shadow_depth);
    return visibility * 0.25;
}

@if(SUN_SHADOW_INPUTS)
/// Returns shadow visibility, treating the finite map boundary as fully lit.
/// Frustum rejection happens before PCF so clamped edge samples cannot create distant shadows;
/// valid receivers pay one matrix projection plus four comparison samples.
fn sun_shadow_visibility(world_position: vec3<f32>, world_normal: vec3<f32>) -> f32 {
    let coords = shadow_coords(world_position, world_normal);
    if coords.w == 0.0 {
        return 1.0;
    }
    return sample_sun_visibility(coords.xy, coords.z);
}

// The baked light replaces Bevy's lighting, so there is no sun to tell faces apart.
// Instead, every face is darkened by a fixed amount depending on the direction it faces.
fn face_shading(normal: vec3<f32>) -> f32 {
    // Top 1.0, bottom 0.6, sides along z 0.8, sides along x 0.7
    return 0.8 + 0.2 * normal.y - 0.1 * abs(normal.x);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    let base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

    var shadow_visibility = 1.0;
    @if(SUN_SHADOW_INPUTS) {
        shadow_visibility = sun_shadow_visibility(in.world_position.xyz, in.world_normal);
    }

    // x is the block light, y the sky light, both normalised.
    // Shadows attenuate sky light without dimming block light or the night floor.
    let sky_light = in.uv_b.y * chunk_light.sun_intensity * shadow_visibility;
    let level = max(in.uv_b.x, sky_light);
    let brightness = max(MIN_BRIGHTNESS, exp2(-(1.0 - level) * LEVELS * FALLOFF_PER_LEVEL));
    let shading = face_shading(normalize(in.world_normal));

    var out: FragmentOutput;
    out.color = vec4<f32>(base_color.rgb * brightness * shading, base_color.a);
    // Still applies fog and other post-lighting effects
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
