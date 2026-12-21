// The pale cyan rings on the wings catch moonlight.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let c = input.color;
    let ring = smoothstep(0.21, 0.56, min(c.g, c.b));
    return vec4<f32>(c.rgb + vec3<f32>(0.08, 0.85, 1.1) * ring * input.params.x, c.a);
}
