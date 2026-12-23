struct View {
    from_clip: mat4x4<f32>,
    eye: vec4<f32>,
    // x: intensity, y: cosine and z: sine of its turn.
    sky: vec4<f32>,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var picture_sampler: sampler;

@fragment fn fs_sky(in: Screen) -> @location(0) vec4<f32> {
    let far = view.from_clip * vec4<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0, 1.0, 1.0);
    let d = normalize(far.xyz / far.w - view.eye.xyz);
    let t = vec3<f32>(d.x * view.sky.y - d.z * view.sky.z, d.y, d.x * view.sky.z + d.z * view.sky.y);
    let uv = vec2<f32>(0.5 + atan2(t.x, -t.z) / 6.2831853, acos(clamp(t.y, -1.0, 1.0)) / 3.14159265);
    return vec4<f32>(textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb * view.sky.x, 1.0);
}
