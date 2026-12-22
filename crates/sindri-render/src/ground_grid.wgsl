struct Grid {
    view_projection: mat4x4<f32>,
    inverse: mat4x4<f32>,
    // x: the size of one square. The rest is unused.
    cell: vec4<f32>,
}

@group(0) @binding(0) var<uniform> grid: Grid;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOutput {
    // One triangle over the whole view.
    let ndc = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    var output: VertexOutput;
    output.position = vec4<f32>(ndc, 0.0, 1.0);
    output.ndc = ndc;
    return output;
}

struct FragmentOutput {
    @location(0) color: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

fn unproject(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
    let world = grid.inverse * vec4<f32>(ndc, depth, 1.0);
    return world.xyz / world.w;
}

// How much of the pixel is a line of a grid whose squares are one across.
// Lines nearer together than a few pixels fade out rather than shimmer.
fn lines(at: vec2<f32>, pixel: vec2<f32>) -> f32 {
    let off = abs(fract(at - 0.5) - 0.5) / pixel;
    let drawn = (1.0 - min(off, vec2<f32>(1.0))) * (1.0 - smoothstep(vec2<f32>(0.08), vec2<f32>(0.35), pixel));
    return max(drawn.x, drawn.y);
}

@fragment
fn fs_main(input: VertexOutput) -> FragmentOutput {
    let near = unproject(input.ndc, 0.0);
    let far = unproject(input.ndc, 1.0);
    let along = near.y / (near.y - far.y);
    let place = near + (far - near) * along;
    let at = place.xz / grid.cell.x;
    let pixel = max(fwidth(at), vec2<f32>(1e-6));
    if !(along > 0.0 && along < 1.0) {
        discard;
    }

    let fine = lines(at, pixel) * 0.22;
    let coarse = lines(at / 10.0, pixel / 10.0) * 0.45;
    let coarsest = lines(at / 100.0, pixel / 100.0) * 0.45;
    var color = vec4<f32>(vec3<f32>(0.62), max(fine, max(coarse, coarsest)));
    // The world's X and Z axes, in the colors the gizmos give them.
    let axis = 1.0 - min(abs(at) / (pixel * 1.5), vec2<f32>(1.0));
    let kept = 1.0 - smoothstep(vec2<f32>(3.0), vec2<f32>(30.0), pixel);
    if axis.y * kept.y > color.a {
        color = vec4<f32>(0.75, 0.09, 0.09, axis.y * kept.y);
    }
    if axis.x * kept.x > color.a {
        color = vec4<f32>(0.07, 0.25, 0.8, axis.x * kept.x);
    }
    if color.a < 0.004 {
        discard;
    }

    // A little nearer than it is, so it shows on a floor at the same height.
    let clip = grid.view_projection * vec4<f32>(mix(place, near, 0.002), 1.0);
    var output: FragmentOutput;
    output.color = color;
    output.depth = clamp(clip.z / clip.w, 0.0, 1.0);
    return output;
}
