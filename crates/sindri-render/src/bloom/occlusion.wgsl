// How open each place is to light from all round, read from the depth buffer.

struct Scene {
    from_clip: mat4x4<f32>,
    to_clip: mat4x4<f32>,
    eye: vec4<f32>,
    // x: radius, y: strength.
    shape: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var depth_texture: texture_depth_2d;

const TAPS: i32 = 14;

fn depth_at(uv: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth_texture));
    let at = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1);
    return textureLoad(depth_texture, at, 0);
}

fn world_at(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let p = scene.from_clip * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    return p.xyz / p.w;
}

// The nearer of the neighbours each way, so an edge does not lend its slope to
// the surface behind it.
fn slope(uv: vec2<f32>, here: vec3<f32>, step: vec2<f32>) -> vec3<f32> {
    let ahead = world_at(uv + step, depth_at(uv + step)) - here;
    let behind = here - world_at(uv - step, depth_at(uv - step));
    return select(behind, ahead, dot(ahead, ahead) < dot(behind, behind));
}

@fragment fn fs_occlusion(in: Screen) -> @location(0) vec4<f32> {
    let depth = depth_at(in.uv);
    if depth >= 1.0 { return vec4<f32>(1.0); }
    let texel = 1.0 / vec2<f32>(textureDimensions(depth_texture));
    let here = world_at(in.uv, depth);
    let away = distance(here, scene.eye.xyz);
    let radius = scene.shape.x;
    // Too far off to cover more than a pixel or two, and past what the depth
    // buffer can tell apart.
    let fade = 1.0 - smoothstep(40.0 * radius, 80.0 * radius, away);
    let across = cross(slope(in.uv, here, vec2<f32>(0.0, texel.y)),
        slope(in.uv, here, vec2<f32>(texel.x, 0.0)));
    if fade <= 0.0 || dot(across, across) < 1e-24 { return vec4<f32>(1.0); }
    var normal = normalize(across);
    normal *= sign(dot(normal, scene.eye.xyz - here));
    let side = normalize(select(cross(normal, vec3<f32>(0.0, 1.0, 0.0)),
        cross(normal, vec3<f32>(1.0, 0.0, 0.0)), abs(normal.y) > 0.9));
    let up = cross(normal, side);
    let turn = 6.2831853 * fract(52.9829189 * fract(dot(floor(in.clip.xy), vec2<f32>(0.06711056, 0.00583715))));
    let start = here + normal * (0.02 * radius + 0.002 * away);
    var hidden = 0.0;
    for (var i = 0; i < TAPS; i += 1) {
        let t = (f32(i) + 0.5) / f32(TAPS);
        let angle = turn + f32(i) * 2.39996323;
        let lean = sqrt(t);
        let direction = side * (cos(angle) * lean) + up * (sin(angle) * lean) + normal * sqrt(1.0 - t);
        // Spread along the ray by an order unrelated to the angle.
        let reach = radius * mix(0.12, 1.0, fract(f32(i) * 0.61803399 + 0.35));
        let point = start + direction * reach;
        let clip = scene.to_clip * vec4<f32>(point, 1.0);
        if clip.w <= 0.0 { continue; }
        let uv = vec2<f32>(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
        if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) { continue; }
        let seen = world_at(uv, depth_at(uv));
        let nearer = distance(point, scene.eye.xyz) - distance(seen, scene.eye.xyz);
        // Something far in front of the surface is not what darkens it.
        hidden += select(0.0, smoothstep(1.0, 0.3, nearer / (2.0 * radius)), nearer > 0.0);
    }
    let open = 1.0 - hidden / f32(TAPS);
    return vec4<f32>(mix(1.0, open * open, scene.shape.y * fade));
}
