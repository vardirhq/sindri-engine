// Fast approximate antialiasing: finds the jagged steps of an edge in the
// finished picture and blends along the edge rather than across it.

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;

fn read(uv: vec2<f32>) -> vec4<f32> { return textureSampleLevel(picture, picture_sampler, uv, 0.0); }
// Brightness as the eye steps it, since the texture is read as linear light.
fn luma(c: vec3<f32>) -> f32 { return sqrt(max(dot(c, vec3<f32>(0.299, 0.587, 0.114)), 0.0)); }

@fragment fn fs_antialias(in: Screen) -> @location(0) vec4<f32> {
    let texel = 1.0 / vec2<f32>(textureDimensions(picture));
    let here = read(in.uv);
    let m = luma(here.rgb);
    let n = luma(read(in.uv + vec2<f32>(0.0, -texel.y)).rgb);
    let s = luma(read(in.uv + vec2<f32>(0.0, texel.y)).rgb);
    let e = luma(read(in.uv + vec2<f32>(texel.x, 0.0)).rgb);
    let w = luma(read(in.uv + vec2<f32>(-texel.x, 0.0)).rgb);
    let high = max(m, max(max(n, s), max(e, w)));
    let low = min(m, min(min(n, s), min(e, w)));
    let range = high - low;
    if range < max(0.03, high * 0.1) { return here; }

    let ne = luma(read(in.uv + vec2<f32>(texel.x, -texel.y)).rgb);
    let nw = luma(read(in.uv - texel).rgb);
    let se = luma(read(in.uv + texel).rgb);
    let sw = luma(read(in.uv + vec2<f32>(-texel.x, texel.y)).rgb);
    let across = abs(nw + ne - 2.0 * n) + 2.0 * abs(w + e - 2.0 * m) + abs(sw + se - 2.0 * s);
    let down = abs(nw + sw - 2.0 * w) + 2.0 * abs(n + s - 2.0 * m) + abs(ne + se - 2.0 * e);
    let level = down >= across;
    // Which side of the pixel the edge lies on.
    let first = select(w, n, level);
    let second = select(e, s, level);
    let toward_first = abs(first - m) >= abs(second - m);
    var normal = select(vec2<f32>(texel.x, 0.0), vec2<f32>(0.0, texel.y), level);
    normal = select(normal, -normal, toward_first);
    let middle = 0.5 * (m + select(second, first, toward_first));
    let gradient = 0.25 * max(abs(first - m), abs(second - m));

    // Walk both ways along the edge to its ends.
    let along = select(vec2<f32>(0.0, texel.y), vec2<f32>(texel.x, 0.0), level);
    let edge = in.uv + normal * 0.5;
    var reach = vec2<f32>(0.0);
    var difference = vec2<f32>(0.0);
    var done = vec2<bool>(false);
    var offset = 1.0;
    for (var i = 0; i < 10; i += 1) {
        if !done.x {
            difference.x = luma(read(edge - along * offset).rgb) - middle;
            reach.x = offset;
            done.x = abs(difference.x) >= gradient;
        }
        if !done.y {
            difference.y = luma(read(edge + along * offset).rgb) - middle;
            reach.y = offset;
            done.y = abs(difference.y) >= gradient;
        }
        if all(done) { break; }
        offset += select(1.0, 2.0, i > 3);
    }
    let near_first = reach.x < reach.y;
    let ends = select(difference.y, difference.x, near_first);
    var shift = 0.5 - min(reach.x, reach.y) / (reach.x + reach.y);
    if (ends < 0.0) == (m < middle) { shift = 0.0; }

    // A lone bright or dark pixel is softened too, or thin lines crawl.
    let around = (2.0 * (n + s + e + w) + ne + nw + se + sw) / 12.0;
    let lone = smoothstep(0.0, 1.0, clamp(abs(around - m) / range, 0.0, 1.0));
    shift = max(shift, lone * lone * 0.6);
    return vec4<f32>(read(in.uv + normal * shift).rgb, here.a);
}
