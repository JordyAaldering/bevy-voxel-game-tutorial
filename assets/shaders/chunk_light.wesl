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

// Brightness lost per light level
const FALLOFF_PER_LEVEL: f32 = 0.32;
// Must match `MAX_LIGHT_LEVEL` in light.rs
const LEVELS: f32 = 17.0;
// Minimum brightness to avoid pitch-black unlit areas
const MIN_BRIGHTNESS: f32 = 0.2;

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

    // x is the block light, y the sky light, both normalised
    let level = max(in.uv_b.x, in.uv_b.y * chunk_light.sun_intensity);
    let brightness = max(MIN_BRIGHTNESS, exp2(-(1.0 - level) * LEVELS * FALLOFF_PER_LEVEL));
    let shading = face_shading(normalize(in.world_normal));

    var out: FragmentOutput;
    out.color = vec4<f32>(base_color.rgb * brightness * shading, base_color.a);
    // Still applies fog and other post-lighting effects
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
