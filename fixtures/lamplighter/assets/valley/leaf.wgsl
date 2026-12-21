// A small pointed leaf. Quantize in screen-facing sprite space to keep
// the edges and central vein on the same pixel grid as it tumbles.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = (floor(input.local_uv * 14.0) + 0.5) / 14.0 - 0.5;
    let angle = 0.58 + 1.05 * sin(input.params.x);
    let axis = vec2<f32>(cos(angle), sin(angle));
    let x = dot(p, axis);
    let y = dot(p, vec2<f32>(-axis.y, axis.x));
    let width = (0.06 + 0.15 * abs(cos(input.params.x * 1.8))) * (1.0 - 5.5 * x * x);
    let vein = select(0.68, 1.22, y > -0.015);
    return vec4<f32>(input.color.rgb * vein, select(0.0, input.params.y, abs(y) < width));
}
