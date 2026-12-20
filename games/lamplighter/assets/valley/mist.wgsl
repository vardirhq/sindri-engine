// Thin banks of vapour collect along the brook at first light.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = input.world_position;
    let t = input.time * 0.31 + input.params.y;
    let curl = sin(p.x * 0.73 - t + sin(p.x * 0.34 - t * 0.7));
    let h = input.local_uv.y - 0.53 + 0.1 * curl;
    let density = 0.66 + 0.21 * curl + 0.13 * cos(2.1 * p.x - t * 2.0 + h * 9.0);
    let veil = (1.0 - smoothstep(0.0, 0.32, abs(h))) * input.color.a;
    return vec4<f32>(0.54, 0.73, 0.94, density * veil * input.params.x);
}
