// Both halves of the room share one light cycle, including the fire's
// reflection on the boards. Keep the lamp flames warm after sundown.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let uv = input.uv_rect.xy + input.local_uv * input.uv_rect.zw;
    let t = input.time;
    let pulse = sin(8.7*t) * 0.12 + sin(15.2*t) * 0.08 + sin(4.6*t) * 0.1;
    let fire = 1.0 - smoothstep(0.03, 0.24, length((uv - vec2<f32>(0.5, 0.4)) * vec2<f32>(1.6, 0.9)));
    let wood = sample_sprite(uv).rgb;
    let day = input.params.x;
    let window = (1.0 - smoothstep(0.068, 0.08, abs(uv.x - 0.176))) *
                 (1.0 - smoothstep(0.09, 0.1, abs(uv.y - 0.17)));
    let shade = mix(vec3<f32>(0.48, 0.46, 0.64), vec3<f32>(0.96, 0.94, 1.0), day);
    let light = mix(shade, vec3<f32>(1.0), max(fire, smoothstep(0.54, 0.95, wood.r)));
    let dusk = vec3<f32>(0.18, 0.28, 0.56);
    let pane = mix(vec3<f32>(1.0), dusk, window * (1.0 - day) * step(wood.r, wood.b));
    return vec4<f32>(wood * pane * light * (1.0 + pulse * fire), 1.0);
}
