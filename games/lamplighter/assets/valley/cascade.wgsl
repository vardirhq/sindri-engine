// Light streaks run down the blue water and break into foam at the foot.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let uv = floor(input.local_uv * 96.0) / 96.0;
    let phase = uv.y * 38.0 - input.time * 13.0 + 3.0 * sin(uv.x * 82.0);
    let water = smoothstep(0.035, 0.17, input.color.b - input.color.r);
    let streak = sin(phase) * 0.18 + sin(phase * 1.85) * 0.12;
    let foam = smoothstep(0.64, 0.84, uv.y) * abs(sin(phase * 1.25)) * 0.4;
    return vec4<f32>(input.color.rgb + vec3<f32>(water * (streak + foam)), input.color.a);
}
