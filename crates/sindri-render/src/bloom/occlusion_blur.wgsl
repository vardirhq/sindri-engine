// Averages the noise out of the occlusion, without crossing an edge.

@group(0) @binding(0) var rough: texture_2d<f32>;
@group(0) @binding(1) var depth_texture: texture_depth_2d;

@fragment fn fs_blur(in: Screen) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(rough));
    let scale = vec2<f32>(textureDimensions(depth_texture)) / vec2<f32>(size);
    let at = vec2<i32>(in.clip.xy);
    let here = 1.0 - textureLoad(depth_texture, vec2<i32>((vec2<f32>(at) + 0.5) * scale), 0);
    var total = 0.0;
    var weight = 0.0;
    for (var y = -2; y <= 2; y += 1) {
        for (var x = -2; x <= 2; x += 1) {
            let tap = clamp(at + vec2<i32>(x, y), vec2<i32>(0), size - 1);
            let there = 1.0 - textureLoad(depth_texture, vec2<i32>((vec2<f32>(tap) + 0.5) * scale), 0);
            // A share of the depth rather than a distance: one minus depth
            // falls off as one over how far away a thing is.
            let alike = select(0.02, 1.0, abs(there - here) < 0.06 * max(here, 1e-6));
            total += textureLoad(rough, tap, 0).r * alike;
            weight += alike;
        }
    }
    return vec4<f32>(total / weight);
}
