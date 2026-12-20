fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let r = length(input.local_uv - vec2<f32>(0.5));
    let core = 1.0 - smoothstep(0.02, 0.115, r);
    let halo = 0.23 * input.color.a;
    return vec4<f32>(input.color.rgb, input.color.a * core + halo * halo * 3.0);
}
