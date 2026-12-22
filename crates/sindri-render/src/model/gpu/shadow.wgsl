struct Uniforms {
    light_projection: mat4x4<f32>,
    base_color: vec4<f32>,
    // Alpha cutoff (-1 for opaque), double sided, padding.
    surface: vec4<f32>,
}
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var color_texture: texture_2d<f32>;
@group(0) @binding(2) var color_sampler: sampler;
struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) facing_sign: f32,
}
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(2) uv: vec2<f32>,
    @location(3) w0: vec4<f32>, @location(4) w1: vec4<f32>,
    @location(5) w2: vec4<f32>, @location(6) w3: vec4<f32>,
    @location(10) normal_last_column: vec4<f32>) -> Vertex {
    var v: Vertex;
    v.clip = u.light_projection * mat4x4(w0, w1, w2, w3) * vec4(position, 1.0);
    v.uv = uv;
    v.facing_sign = normal_last_column.w;
    return v;
}
@vertex fn vs_skinned(@location(0) position: vec3<f32>, @location(2) uv: vec2<f32>,
    @location(3) w0: vec4<f32>, @location(4) w1: vec4<f32>,
    @location(5) w2: vec4<f32>, @location(6) w3: vec4<f32>,
    @location(10) normal_last_column: vec4<f32>, influence: Influence) -> Vertex {
    let skin = skin_matrix(influence);
    var v: Vertex;
    v.clip = u.light_projection * mat4x4(w0, w1, w2, w3) * skin * vec4(position, 1.0);
    v.uv = uv;
    v.facing_sign = normal_last_column.w * skin_facing(skin);
    return v;
}
@fragment fn fs_main(v: Vertex, @builtin(front_facing) front: bool) {
    let facing = front == (v.facing_sign > 0.0);
    if !facing && u.surface.y < 0.5 { discard; }
    let alpha = u.base_color.a * textureSample(color_texture, color_sampler, v.uv).a;
    if alpha < u.surface.x { discard; }
}
