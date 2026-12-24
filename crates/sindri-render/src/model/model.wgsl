struct Uniforms {
    view_projection: mat4x4<f32>,
    base_color: vec4<f32>,
    // metallic, roughness, alpha cutoff (-1 for opaque), double sided
    surface: vec4<f32>,
    ambient: vec4<f32>,
    // Direction toward light.
    direction: vec4<f32>,
    light: vec4<f32>,
    eye: vec4<f32>,
    light_view_projection: mat4x4<f32>,
    // Shadow bias and enable flag, normal texture scale, and packed texture enable flag.
    shadow: vec4<f32>,
    fog_color: vec4<f32>,
    fog_params: vec4<f32>,
    // Its color, and how strongly the occlusion texture counts.
    emissive: vec4<f32>,
    local_lights: array<LocalLight, 8>,
    occluded_color: vec4<f32>,
    local_shadow_projection: mat4x4<f32>,
    local_shadow: vec4<f32>,
}
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var color_texture: texture_2d<f32>;
@group(0) @binding(2) var color_sampler: sampler;
@group(0) @binding(5) var normal_texture: texture_2d<f32>;
@group(0) @binding(6) var normal_sampler: sampler;
@group(0) @binding(7) var metallic_roughness_texture: texture_2d<f32>;
@group(0) @binding(8) var metallic_roughness_sampler: sampler;
@group(0) @binding(13) var emissive_texture: texture_2d<f32>;
@group(0) @binding(14) var emissive_sampler: sampler;
@group(0) @binding(15) var occlusion_texture: texture_2d<f32>;
@group(0) @binding(16) var occlusion_sampler: sampler;
fn local_light(index: u32) -> LocalLight { return u.local_lights[index]; }
struct Vertex {
    @builtin(position) clip: vec4<f32>,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) facing_sign: f32,
    // Multiplies the surface's color, and its alpha the surface's emission.
    @location(4) color: vec4<f32>,
}
struct ModelInstance {
    @location(3) w0: vec4<f32>, @location(4) w1: vec4<f32>,
    @location(5) w2: vec4<f32>, @location(6) w3: vec4<f32>,
    @location(7) n0: vec4<f32>, @location(8) n1: vec4<f32>,
    @location(9) n2: vec4<f32>, @location(10) n3: vec4<f32>,
}
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>, @location(13) color: vec4<f32>, instance: ModelInstance) -> Vertex {
    return place(position, normal, uv, color, instance);
}
@vertex fn vs_skinned(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>, @location(13) color: vec4<f32>, instance: ModelInstance, influence: Influence) -> Vertex {
    let skin = skin_matrix(influence);
    var v = place((skin * vec4(position, 1.0)).xyz, skin_normal(skin, normal), uv, color, instance);
    v.facing_sign *= skin_facing(skin);
    return v;
}
fn place(position: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, color: vec4<f32>, instance: ModelInstance) -> Vertex {
    var v: Vertex;
    let world = mat4x4(instance.w0, instance.w1, instance.w2, instance.w3);
    let normal_matrix = mat4x4(instance.n0, instance.n1, instance.n2, instance.n3);
    let p = world * vec4(position, 1.0);
    v.clip = u.view_projection * p;
    v.position = p.xyz;
    v.normal = (normal_matrix * vec4(normal, 0.0)).xyz;
    v.uv = uv;
    v.color = color;
    v.facing_sign = instance.n3.w;
    return v;
}
// Derive the tangent frame from UV0 and world-space position. This follows
// both mirrored UV islands and nonuniformly transformed model instances.
fn mapped_normal(v: Vertex, n: vec3<f32>) -> vec3<f32> {
    let scale = u.shadow.z;
    if scale == 0.0 { return n; }
    let dx = dpdx(v.position);
    let dy = dpdy(v.position);
    let du = dpdx(v.uv);
    let dv = dpdy(v.uv);
    let sampled = textureSample(normal_texture, normal_sampler, v.uv).rgb * 2.0 - 1.0;
    let det = du.x * dv.y - du.y * dv.x;
    if abs(det) < 1e-12 || dot(n, n) < 1e-20 { return n; }
    let along_u = (dx * dv.y - dy * du.y) * sign(det);
    let along_v = (dy * du.x - dx * dv.x) * sign(det);
    let projected = along_u - n * dot(n, along_u);
    if dot(projected, projected) < 1e-20 { return n; }
    let tangent = normalize(projected);
    let perpendicular = cross(n, tangent);
    let bitangent = perpendicular * sign(dot(perpendicular, along_v));
    let mapped = tangent * (sampled.x * scale) + bitangent * (sampled.y * scale) + n * sampled.z;
    if dot(mapped, mapped) < 1e-20 { return n; }
    return normalize(mapped);
}

fn surface_color(v: Vertex) -> vec4<f32> {
    return u.base_color * textureSample(color_texture, color_sampler, v.uv) * vec4(v.color.rgb, 1.0);
}

// Nothing dropped: what is not to be seen was culled, or both sides are.
@fragment fn fs_main(v: Vertex, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return shade(v, front, surface_color(v));
}

// For a surface with holes, or one no single culling fits. See `faces.rs`.
@fragment fn fs_cut(v: Vertex, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let base = surface_color(v);
    if u.surface.w < 0.5 && front != (v.facing_sign > 0.0) { discard; }
    if base.a < u.surface.z { discard; }
    return shade(v, front, base);
}

fn shade(v: Vertex, front: bool, base: vec4<f32>) -> vec4<f32> {
    let facing_sign = select(-1.0, 1.0, front == (v.facing_sign > 0.0));
    let authored = safe_normalize(v.normal);
    let n = mapped_normal(v, authored) * facing_sign;
    var factors = vec2<f32>(1.0);
    if u.shadow.w > 0.5 {
        factors = textureSample(metallic_roughness_texture, metallic_roughness_sampler, v.uv).gb;
    }
    // Sampled only where they count: most surfaces neither glow nor carry one.
    var glow = vec3<f32>(0.0);
    if any(u.emissive.rgb > vec3<f32>(0.0)) {
        glow = u.emissive.rgb * textureSample(emissive_texture, emissive_sampler, v.uv).rgb * v.color.a;
    }
    var open = 1.0;
    if u.emissive.w > 0.0 {
        open = mix(1.0, textureSample(occlusion_texture, occlusion_sampler, v.uv).r, u.emissive.w);
    }
    let metallic = u.surface.x * factors.y;
    let roughness = u.surface.y * factors.x;
    let l = safe_normalize(u.direction.xyz);
    let view = safe_normalize(u.eye.xyz - v.position);
    let nl = max(dot(n, l), 0.0);
    let shadow_visibility = directional_visibility(v.position, u.light_view_projection, u.shadow, nl);
    let color = standard_lighting(base.rgb, n, l, view, metallic, roughness,
        u.ambient.rgb * open, u.light.rgb * shadow_visibility) + glow
        + surroundings_light(base.rgb, n, view, v.position, metallic, roughness) * open
        + local_lighting(base.rgb, n, v.position, view, metallic, roughness, true,
            u.local_shadow_projection, u.local_shadow);
    return vec4(atmosphere(color, v.position, u.eye, u.fog_color, u.fog_params), 1.0);
}

@fragment fn fs_occluded(v: Vertex, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let facing = front == (v.facing_sign > 0.0);
    if !facing && u.surface.w < 0.5 { discard; }
    let base = u.base_color * textureSample(color_texture, color_sampler, v.uv);
    if base.a < u.surface.z { discard; }
    return u.occluded_color;
}
