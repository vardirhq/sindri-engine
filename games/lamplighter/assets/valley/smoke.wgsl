// A stepped plume that catches the breeze as it clears the chimney.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = floor(input.local_uv * 60.0) / 60.0;
    let h = 1.0 - p.y;
    let wave = h * 16.0 - input.time * 2.0;
    let x = p.x - 0.32 - h * (0.4 + 0.09 * sin(wave * 0.6));
    let width = 0.046 + h * (0.19 + 0.06 * cos(wave));
    let a = (1.0 - smoothstep(0.0, width, abs(x))) * (1.0 - h) * smoothstep(0.0, 0.07, h);
    return vec4<f32>(input.color.rgb, a * (0.37 + 0.12 * sin(wave)));
}
