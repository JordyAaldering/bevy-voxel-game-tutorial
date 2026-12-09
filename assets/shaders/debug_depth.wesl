import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;

@group(0) @binding(0)
var sun_depth_texture: texture_depth_2d;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let dimensions = textureDimensions(sun_depth_texture);
    let max_coord = vec2<i32>(dimensions) - 1;
    let coord = clamp(vec2<i32>(in.uv * vec2<f32>(dimensions)), vec2(0), max_coord);
    let depth = textureLoad(sun_depth_texture, coord, 0);
    return vec4(depth, depth, depth, 1.0);
}
