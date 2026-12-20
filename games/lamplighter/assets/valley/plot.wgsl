// Only the current footprint is drawn. The bright corners mark the snap cell.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let d = abs(input.local_uv - 0.5);
    let rim = smoothstep(0.43, 0.46, max(d.x, d.y));
    let corners = smoothstep(0.19, 0.28, min(d.x, d.y));
    let alpha = 0.18 + rim * (0.28 + 0.54 * corners);
    return vec4<f32>(input.color.rgb, alpha);
}
