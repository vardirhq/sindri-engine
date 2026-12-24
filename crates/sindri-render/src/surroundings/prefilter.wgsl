// Makes the rougher copies of a picture of the surroundings.

struct Step {
    // x: how rough this copy adds to the one it is made from, y: 0 to copy the
    // picture, 1 to blur as a rough mirror, 2 to gather as a matte surface.
    kind: vec4<f32>,
}
@group(0) @binding(0) var<uniform> stage: Step;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var picture_sampler: sampler;

fn direction_of(uv: vec2<f32>) -> vec3<f32> {
    let turn = (uv.x - 0.5) * 6.2831853;
    let tilt = uv.y * 3.14159265;
    return vec3<f32>(sin(turn) * sin(tilt), cos(tilt), -cos(turn) * sin(tilt));
}
fn uv_of(d: vec3<f32>) -> vec2<f32> {
    return vec2<f32>(0.5 + atan2(d.x, -d.z) / 6.2831853, acos(clamp(d.y, -1.0, 1.0)) / 3.14159265);
}
fn read(uv: vec2<f32>) -> vec3<f32> { return textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb; }

const TAPS: u32 = 128u;

// `reverseBits` over what a number under 128 can hold, as a fraction of a
// turn. Spelled out because WebGL2 has no such function.
fn reversed(tap: u32) -> f32 {
    var left = tap;
    var place = 0.5;
    var turn = 0.0;
    for (var bit = 0; bit < 7; bit += 1) {
        turn += f32(left & 1u) * place;
        left = left >> 1u;
        place *= 0.5;
    }
    return turn;
}

@fragment fn fs_prefilter(in: Screen) -> @location(0) vec4<f32> {
    if stage.kind.y < 0.5 {
        // Shrunk by averaging the whole patch a texel stands for.
        let patch_size = vec2<f32>(abs(dpdx(in.uv.x)), abs(dpdy(in.uv.y)));
        var sum = vec3<f32>(0.0);
        for (var y = 0; y < 6; y += 1) {
            for (var x = 0; x < 6; x += 1) {
                sum += read(in.uv + patch_size * ((vec2<f32>(f32(x), f32(y)) + 0.5) / 6.0 - 0.5));
            }
        }
        return vec4<f32>(sum / 36.0, 1.0);
    }
    let n = direction_of(in.uv);
    let side = normalize(select(cross(n, vec3<f32>(0.0, 1.0, 0.0)), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.9999));
    let up = cross(n, side);
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var i = 0u; i < TAPS; i += 1u) {
        let along = (f32(i) + 0.5) / f32(TAPS);
        let angle = 6.2831853 * reversed(i);
        var toward: vec3<f32>;
        var share = 1.0;
        if stage.kind.y < 1.5 {
            let a2 = stage.kind.x;
            let lean = sqrt((1.0 - along) / (1.0 + (a2 - 1.0) * along));
            let out = sqrt(max(1.0 - lean * lean, 0.0));
            let half_way = side * (cos(angle) * out) + up * (sin(angle) * out) + n * lean;
            toward = reflect(-n, half_way);
            share = dot(n, toward);
        } else {
            let out = sqrt(along);
            toward = side * (cos(angle) * out) + up * (sin(angle) * out) + n * sqrt(1.0 - along);
        }
        if share > 0.0 {
            sum += read(uv_of(toward)) * share;
            weight += share;
        }
    }
    return vec4<f32>(sum / max(weight, 0.0001), 1.0);
}
