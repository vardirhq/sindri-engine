// A worn trail over the meadow. Small stepped offsets keep its edge
// irregular without letting it drift off the bridge or the doorstep.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = floor(input.world_position.xy * 16.0) / 16.0;
    let grain = fract(sin(dot(p, vec2<f32>(68.25, 84.17))) * 921.72);
    let bend = p.y + 3.45 + 0.76 * sin(p.x * 0.42);
    let horizontal = length(vec2<f32>(p.x - clamp(p.x, -9.0, 19.5), bend));
    let bridge = select(-9.0, 20.0, p.x > 5.5);
    let vertical = length(vec2<f32>(p.x - bridge + 0.27 * sin(p.y * 1.1), min(0.0, bend)));
    let edge = min(horizontal, vertical) + grain * 0.26 + sin(4.7 * p.x + p.y * 2.3) * 0.08;
    let coverage = 1.0 - smoothstep(0.59, 1.06, edge);
    let uv = input.uv_rect.xy + (0.01 + 0.98 * fract(p * 0.21)) * input.uv_rect.zw;
    let sand = sample_sprite(uv).rgb;
    return vec4<f32>(sand * vec3<f32>(0.62, 0.78, 0.94), coverage);
}
