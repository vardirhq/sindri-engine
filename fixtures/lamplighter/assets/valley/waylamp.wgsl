// Brass cap, diamond panes and a fluted iron foot on a discrete pixel grid.
fn sprite_shader(input: SpriteShaderInput) -> vec4<f32> {
    let p = input.local_uv - 0.5;
    let x = floor(p.x * 64.0 + 0.5);
    let q = abs(x);
    let y = floor(p.y * 64.0);
    let glow = input.params.x;
    let brass = vec3<f32>(0.68, 0.35, 0.075);
    let iron = vec3<f32>(0.078, 0.029, 0.04);
    let gold = vec3<f32>(1.0, 0.69, 0.19);
    let edge = select(iron, brass, x < 0.0);
    let metal = select(edge, gold, x == -1.0);
    var color = metal;
    var solid = false;
    if y >= 8.0 && y < 23.0 && q <= 2.0 {
        color = select(iron, brass * 0.6, x == -1.0);
        solid = true;
    }
    if (y == 7.0 && q <= 6.0) || (y == 8.0 && q <= 5.0) || (y == 11.0 && q <= 3.0) {
        color = select(metal, iron, y == 8.0);
        solid = true;
    }
    if (y >= -14.0 && y <= -10.0 && q <= 1.0) ||
       (y >= -11.0 && y <= -7.0 && q <= y + 12.0) || (y == -6.0 && q <= 7.0) {
        color = select(metal, gold, y == -7.0 && x < 3.0);
        solid = true;
    }
    if y >= -5.0 && y < 7.0 && q <= 5.0 {
        let core = abs(y - 1.0) + q;
        let glass = mix(vec3<f32>(0.84, 0.26, 0.015), vec3<f32>(1.75, 1.03, 0.35), 1.0 - smoothstep(2.0, 7.0, core));
        color = mix(vec3<f32>(0.21, 0.13, 0.08), glass, glow);
        if q == 5.0 || core >= 8.0 { color = edge; }
        if q == 4.0 && abs(y) < 4.0 { color = brass; }
        solid = true;
    }
    if solid { return vec4<f32>(color, 1.0); }
    let halo = 1.0 - smoothstep(0.0, 0.44, length(p));
    return vec4<f32>(vec3<f32>(1.48, 0.71, 0.15), glow * halo * halo * 0.55);
}
