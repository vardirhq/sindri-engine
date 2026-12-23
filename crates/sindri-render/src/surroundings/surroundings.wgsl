struct Room {
    // xyz: middle, w: fade.
    center: vec4<f32>,
    // xyz: half the size, w: intensity.
    half_size: vec4<f32>,
}
struct Surroundings {
    // x: intensity, y: cosine and z: sine of its turn, w: whether there is one.
    sky: vec4<f32>,
    // x: how many rooms, y: how soft shadows are, in shadow-map texels.
    counts: vec4<f32>,
    rooms: array<Room, 7>,
}
// Layer 0 is the sky, then a layer a room; rougher copies down the levels, and
// the last one the light a matte surface gathers from its whole side.
@group(0) @binding(10) var surroundings_pictures: texture_2d_array<f32>;
@group(0) @binding(11) var surroundings_sampler: sampler;
@group(0) @binding(12) var<uniform> surroundings: Surroundings;

const SOFTEST: f32 = 5.0;

fn picture_uv(direction: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(0.5 + atan2(direction.x, -direction.z) / 6.2831853,
        acos(clamp(direction.y, -1.0, 1.0)) / 3.14159265);
}

fn turned(d: vec3<f32>) -> vec3<f32> {
    let c = surroundings.sky.y;
    let s = surroundings.sky.z;
    return vec3<f32>(d.x * c - d.z * s, d.y, d.x * s + d.z * c);
}

fn around(layer: u32, direction: vec3<f32>, level: f32) -> vec3<f32> {
    return textureSampleLevel(surroundings_pictures, surroundings_sampler,
        picture_uv(direction), layer, level).rgb;
}

// The light a surface gets from everything round it rather than from a lamp.
fn surroundings_light(base: vec3<f32>, n: vec3<f32>, view: vec3<f32>, position: vec3<f32>,
                      metallic: f32, roughness: f32) -> vec3<f32> {
    let count = u32(surroundings.counts.x);
    if count == 0u && surroundings.sky.w < 0.5 { return vec3<f32>(0.0); }
    let mirrored = reflect(-view, n);
    let level = min(roughness * SOFTEST, SOFTEST - 0.4);
    // Judged a little off the surface, so a wall belongs to the side it faces.
    let place = position + n * 0.05;
    var scattered = vec3<f32>(0.0);
    var glossy = vec3<f32>(0.0);
    var left = 1.0;
    for (var i = count; i > 0u && left > 0.004; i -= 1u) {
        let room = surroundings.rooms[i - 1u];
        let from_center = place - room.center.xyz;
        let inside = room.half_size.xyz - abs(from_center);
        let depth = min(inside.x, min(inside.y, inside.z));
        if depth <= 0.0 { continue; }
        let share = left * clamp(depth / max(room.center.w, 0.0001), 0.0, 1.0);
        left -= share;
        // Where the reflected ray meets the room's walls, seen from its middle.
        let away = select(mirrored, vec3<f32>(0.0001), abs(mirrored) < vec3<f32>(0.0001));
        let walls = (sign(away) * room.half_size.xyz - from_center) / away;
        let met = from_center + away * min(walls.x, min(walls.y, walls.z));
        // A blurred reflection comes from all over the wall it meets.
        let toward = normalize(mix(normalize(met), mirrored, roughness * roughness));
        scattered += around(i, n, SOFTEST) * (share * room.half_size.w);
        glossy += around(i, toward, level) * (share * room.half_size.w);
    }
    if surroundings.sky.w > 0.5 && left > 0.004 {
        scattered += around(0u, turned(n), SOFTEST) * (left * surroundings.sky.x);
        glossy += around(0u, turned(mirrored), level) * (left * surroundings.sky.x);
    }
    let nv = max(dot(n, view), 0.0);
    let r = roughness * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    let response = vec2<f32>(-1.04, 1.04) * a + r.zw;
    let f0 = mix(vec3<f32>(0.04), base, metallic);
    let mirror = f0 * response.x + response.y;
    return scattered * base * (1.0 - metallic) * (1.0 - mirror) + glossy * mirror;
}
