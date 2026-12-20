// A continuous moving veil on the voxel water, in world space so there
// is no seam at the bridge or between adjacent columns.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = floor(input.world_position.xy * 22.0) / 22.0;
    let time = input.time;
    let ripple = sin(13.0 * p.y + 2.5 * sin(1.8 * p.x + time) + time);
    let chop = sin(33.0 * p.y + 1.4 * p.x + 1.9 * time + ripple);
    let crest = smoothstep(0.83, 0.98, chop * ripple);
    let sparkle = smoothstep(0.35, 0.95, sin(p.x * 4.6 + time * 3.0));
    let edge = smoothstep(1.24, 1.52, abs(p.y - 1.5) + 0.08 * ripple);
    let light = crest * sparkle + edge * 0.65;
    let sky = mix(vec3<f32>(0.04, 0.13, 0.36), vec3<f32>(1.0), input.params.x);
    return vec4<f32>(sky * mix(vec3<f32>(0.012, 0.064, 0.12), vec3<f32>(1.0, 1.2, 1.4), light), 0.49 + 0.28 * light);
}
