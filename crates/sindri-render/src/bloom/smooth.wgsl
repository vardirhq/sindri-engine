// Four samples a pixel, made one.

@group(0) @binding(0) var world: texture_multisampled_2d<f32>;
@group(0) @binding(1) var depths: texture_depth_multisampled_2d;

struct Settled { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32, }

@fragment
fn fs_settle(in: Screen) -> Settled {
    let at = vec2<i32>(in.clip.xy);
    var total = vec3<f32>(0.0);
    var alpha = 0.0;
    var weights = 0.0;
    for (var i = 0; i < 4; i += 1) {
        let light = textureLoad(world, at, i);
        // Weighed by how it will look rather than by how bright it is: a plain
        // average lets one sample of a lamp or a glint whiten the whole pixel,
        // which is the jagged edge this is here to remove.
        let weight = 1.0 / (1.0 + max(light.r, max(light.g, light.b)));
        total += light.rgb * weight;
        alpha += light.a * 0.25;
        weights += weight;
    }
    var out: Settled;
    out.color = vec4<f32>(total / weights, alpha);
    out.depth = textureLoad(depths, at, 0);
    return out;
}
