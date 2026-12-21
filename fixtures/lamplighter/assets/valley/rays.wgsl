// The canopy breaks a diagonal shaft into narrow, slowly shifting streaks.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = input.local_uv;
    let t = input.time * 0.42 + input.params.y;
    let x = p.x + 0.68 * (p.y - 0.5) + 0.012 * sin(t);
    let beam = 1.0 - smoothstep(0.018, 0.15, abs(x - 0.5));
    let streak = 0.72 + 0.18 * sin(x * 94.0 + t) + 0.1 * sin(x * 171.0 - t);
    let fade = smoothstep(0.0, 0.45, p.y) * (1.0 - smoothstep(0.72, 1.0, p.y));
    return vec4<f32>(input.color.rgb, beam * streak * fade * input.params.x);
}
