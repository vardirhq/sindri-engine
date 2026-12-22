// Moves a vertex by the joints that hold it. Shared by color and shadows, so
// a figure and what it casts always have the same shape.
@group(1) @binding(0) var<storage, read> joint_matrices: array<mat4x4<f32>>;

struct Influence {
    @location(11) joints: vec4<u32>,
    @location(12) weights: vec4<f32>,
}

fn skin_matrix(influence: Influence) -> mat4x4<f32> {
    return joint_matrices[influence.joints.x] * influence.weights.x
        + joint_matrices[influence.joints.y] * influence.weights.y
        + joint_matrices[influence.joints.z] * influence.weights.z
        + joint_matrices[influence.joints.w] * influence.weights.w;
}

// -1 where the joints turn the surface inside out, which swaps its two sides.
fn skin_facing(skin: mat4x4<f32>) -> f32 {
    return sign(dot(skin[0].xyz, cross(skin[1].xyz, skin[2].xyz)));
}

// Stays square to the surface when a joint is scaled unevenly.
fn skin_normal(skin: mat4x4<f32>, normal: vec3<f32>) -> vec3<f32> {
    let cofactor = mat3x3(
        cross(skin[1].xyz, skin[2].xyz),
        cross(skin[2].xyz, skin[0].xyz),
        cross(skin[0].xyz, skin[1].xyz),
    );
    return cofactor * normal * skin_facing(skin);
}
