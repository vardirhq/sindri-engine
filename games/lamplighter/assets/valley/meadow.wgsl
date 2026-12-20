// Spread the meadow texture over several metres instead of repeating
// every tuft once per voxel. Slow shade drifts under the canopy.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = floor(input.world_position.xy * 14.0) / 14.0;
    let t = input.time * 0.25;
    let canopy = sin(p.x * 0.84 + t + sin(p.y * 1.2)) + cos(p.y * 1.55 + sin(p.x * 1.2) - t);
    let sun = smoothstep(-1.4, 0.95, canopy);
    let grass = sample_sprite(fract(p / 8.0)).rgb;
    let light = mix(vec3<f32>(0.19, 0.31, 0.52), vec3<f32>(0.95, 1.02, 0.71), sun);
    return vec4<f32>(grass * light, 1.0);
}
