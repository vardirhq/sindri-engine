// Shared by textured world geometry and imported models. Bindings stay identical
// so both paths sample the same directional map and atmosphere contract.
@group(0) @binding(3) var shadow_map: texture_depth_2d;
@group(0) @binding(4) var shadow_sampler: sampler_comparison;
@group(0) @binding(9) var local_shadow_map: texture_depth_2d;

// How much of a light reaches a place, softened over the neighbouring texels
// where the scene asks for soft shadows.
fn shadow_visibility(map: texture_depth_2d, uv: vec2<f32>, depth: f32) -> f32 {
    let softness = surroundings.counts.y;
    if softness <= 0.0 {
        return textureSampleCompareLevel(map, shadow_sampler, uv, depth);
    }
    let step = softness / vec2<f32>(textureDimensions(map));
    var lit = 0.0;
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            lit += textureSampleCompareLevel(map, shadow_sampler, uv + vec2<f32>(f32(x), f32(y)) * step, depth);
        }
    }
    return lit / 9.0;
}

fn directional_visibility(world_position: vec3<f32>, light_view_projection: mat4x4<f32>,
                          shadow: vec4<f32>, diffuse: f32) -> f32 {
    // Before the nine taps, not after: what faces away takes none of the light.
    if shadow.y <= 0.5 || diffuse <= 0.0 { return 1.0; }
    let shadow_clip = light_view_projection * vec4<f32>(world_position, 1.0);
    let shadow_ndc = shadow_clip.xyz / shadow_clip.w;
    let shadow_uv = vec2<f32>(shadow_ndc.x * 0.5 + 0.5, 0.5 - shadow_ndc.y * 0.5);
    let inside_shadow_map = all(shadow_uv >= vec2<f32>(0.0))
        && all(shadow_uv <= vec2<f32>(1.0))
        && shadow_ndc.z >= 0.0
        && shadow_ndc.z <= 1.0;
    if !inside_shadow_map { return 1.0; }
    return shadow_visibility(shadow_map, shadow_uv, shadow_ndc.z - shadow.x);
}

fn atmosphere(lit: vec3<f32>, world_position: vec3<f32>, camera_position: vec4<f32>,
              fog_color: vec4<f32>, fog_params: vec4<f32>) -> vec3<f32> {
    let camera_distance = distance(world_position, camera_position.xyz);
    let fog_distance = max(camera_distance - fog_params.x, 0.0);
    let distance_fog = clamp(fog_distance / max(fog_params.y, 0.0001), 0.0, 1.0);
    let exponential_fog = 1.0 - exp(-fog_params.z * fog_distance);
    let height_fog = clamp(
        (fog_params.w - world_position.y) * camera_position.w,
        0.0,
        1.0,
    );
    let fog_amount = clamp(max(distance_fog, exponential_fog) + height_fog, 0.0, 1.0)
        * fog_color.a;
    return mix(lit, fog_color.rgb, fog_amount);
}
