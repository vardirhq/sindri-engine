// A sloping water sheet spills into a separate horizontal pool.
// Both share daylight, speed and phase. Quantize highlights in local space.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = floor(input.local_uv * 64.0) / 64.0;
    let t = input.time * input.params.y + input.params.w;
    let sky = mix(vec3<f32>(0.055, 0.15, 0.38), vec3<f32>(1.0), input.params.x);
    let deep = vec3<f32>(0.016, 0.108, 0.205);
    let ice = vec3<f32>(0.73, 1.12, 1.2);
    if input.params.z > 0.5 {
        let r = length((p - 0.5) * vec2<f32>(1.0, 1.3));
        let wave = fract(r * 7.0 - t * 1.3 + 0.08 * sin(p.x * 56.0 + t));
        let froth = 1.0 - smoothstep(0.08, 0.25, r + 0.046 * cos(73.0 * p.x + t * 7.0));
        let alpha = froth + step(0.77, wave) * (1.0 - smoothstep(0.1, 0.47, r));
        return vec4<f32>(mix(deep, ice, 0.44 + 0.52 * wave) * sky, min(1.0, alpha));
    }
    let u = p.x + 0.018 * sin(p.y * 7.0 - t * 4.0);
    let bands = sin(u * 68.0) + 0.63 * sin(u * 129.0 + t);
    let channel = fract(sin(floor(u * 23.0) * 14.52) * 246.19);
    let streak = sin(p.y * (16.0 - p.y * 5.0) - t * 9.0 + channel * 30.0);
    let sparkle = smoothstep(0.5, 1.0, streak) * 0.32;
    let foam = smoothstep(0.72, 1.0, p.y) + (1.0 - smoothstep(0.0, 0.13, p.y));
    let color = mix(deep, ice, clamp(0.13 + bands * 0.16 + channel * 0.11 + sparkle + foam * 0.51, 0.0, 1.0));
    let edge = 0.38 + 0.085 * p.y - abs(u - 0.5) + 0.045 * bands;
    return vec4<f32>(color * sky, smoothstep(0.0, 0.045, edge) * (0.78 + 0.08 * bands));
}
