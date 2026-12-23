struct LocalLight {
    position_range: vec4<f32>,
    color_intensity: vec4<f32>,
    direction_outer: vec4<f32>,
    inner_spot: vec4<f32>,
}

fn safe_normalize(v: vec3<f32>) -> vec3<f32> {
    return v * inverseSqrt(max(dot(v, v), 0.0000001));
}

// Finite center, inverse-square falloff beyond one world unit, and a smooth
// zero at range. Local lights are independent of the directional shadow map.
// `local_light` is the including shader's: handing the array over as a parameter
// copied all eight of them for every pixel.
fn local_lighting(base: vec3<f32>, normal: vec3<f32>,
                  position: vec3<f32>, view: vec3<f32>, metallic: f32,
                  roughness: f32, standard: bool, local_projection: mat4x4<f32>,
                  local_shadow: vec4<f32>) -> vec3<f32> {
    var color = vec3<f32>(0.0);
    for (var i = 0u; i < 8u; i += 1u) {
        let light = local_light(i);
        let delta = light.position_range.xyz - position;
        let distance_squared = dot(delta, delta);
        let range = light.position_range.w;
        if light.color_intensity.w > 0.0 && range > 0.0 && distance_squared < range * range {
            let relative = sqrt(distance_squared) / range;
            let window = 1.0 - relative * relative;
            let direction = safe_normalize(delta);
            var cone = 1.0;
            if light.inner_spot.y > 0.0 {
                cone = smoothstep(light.direction_outer.w, light.inner_spot.x,
                    dot(light.direction_outer.xyz, -direction));
            }
            var visibility = 1.0;
            if i32(local_shadow.x) == i32(i) {
                let clip = local_projection * vec4<f32>(position, 1.0);
                let ndc = clip.xyz / clip.w;
                let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
                if clip.w > 0.0 && all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0)) && ndc.z >= 0.0 && ndc.z <= 1.0 {
                    visibility = shadow_visibility(local_shadow_map, uv, ndc.z - local_shadow.y);
                }
            }
            let radiance = light.color_intensity.rgb * light.color_intensity.w * visibility
                * cone * window * window / max(distance_squared, 1.0);
            if standard {
                color += standard_lighting(base, normal, direction, view, metallic,
                    roughness, vec3<f32>(0.0), radiance);
            } else {
                color += base * radiance * max(dot(normal, direction), 0.0);
            }
        }
    }
    return color;
}
// Direct GGX plus the shared ambient approximation; no environment map.
fn standard_lighting(base: vec3<f32>, n: vec3<f32>, l: vec3<f32>, view: vec3<f32>,
                     metallic: f32, roughness: f32, ambient: vec3<f32>, radiance: vec3<f32>) -> vec3<f32> {
    let nl = max(dot(n, l), 0.0);
    // Turned away from the light, which is half of everything.
    if nl <= 0.0 { return base * ambient; }
    let h = safe_normalize(l + view);
    let nv = max(dot(n, view), 0.0001);
    let nh = max(dot(n, h), 0.0);
    let vh = max(dot(view, h), 0.0);
    let rough = max(roughness, 0.045);
    let a = rough * rough;
    let a2 = a * a;
    let d = nh * nh * (a2 - 1.0) + 1.0;
    let distribution = a2 / max(3.14159265 * d * d, 0.000001);
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let visibility = nv / (nv * (1.0 - k) + k) * nl / (nl * (1.0 - k) + k);
    let f0 = mix(vec3(0.04), base, metallic);
    let fresnel = f0 + (vec3(1.0) - f0) * pow(1.0 - vh, 5.0);
    let specular = distribution * visibility * fresnel / max(4.0 * nv * nl, 0.0001);
    let diffuse = (vec3(1.0) - fresnel) * (1.0 - metallic) * base / 3.14159265;
    return base * ambient + (diffuse + specular) * radiance * nl;
}
