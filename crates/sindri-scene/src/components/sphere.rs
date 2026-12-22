//! The built-in sphere, as the surface it is drawn as.

use std::sync::LazyLock;

use super::SurfaceMesh;

/// How finely the sphere is cut, around and from pole to pole.
const AROUND: u16 = 32;
const DOWN: u16 = 16;

/// A ball one unit across about its origin, smooth, with a texture wrapped
/// once around it.
pub(crate) static SPHERE: LazyLock<SurfaceMesh> = LazyLock::new(|| {
    let mut sphere = SurfaceMesh::default();
    let mut normals = Vec::new();
    for ring in 0..=DOWN {
        let v = f32::from(ring) / f32::from(DOWN);
        let (across, height) = (v * std::f32::consts::PI).sin_cos();
        for step in 0..=AROUND {
            let u = f32::from(step) / f32::from(AROUND);
            let (east, south) = (u * std::f32::consts::TAU).sin_cos();
            let normal = [across * east, height, across * south];
            normals.push(normal);
            sphere.vertices.push(normal.map(|axis| axis * 0.5));
            sphere.uvs.push([u, v]);
        }
    }
    let row = u32::from(AROUND) + 1;
    for ring in 0..u32::from(DOWN) {
        for step in 0..u32::from(AROUND) {
            let above = ring * row + step;
            let below = above + row;
            // At a pole one triangle of the two has no area.
            if ring > 0 {
                sphere.indices.extend([above, below, above + 1]);
            }
            if ring + 1 < u32::from(DOWN) {
                sphere.indices.extend([above + 1, below, below + 1]);
            }
        }
    }
    sphere.normals = Some(normals);
    sphere
});

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    #[test]
    fn the_sphere_is_closed_round_and_faces_out() {
        let at = |index: u32| Vec3::from_array(SPHERE.vertices[index as usize]);
        let mut volume = 0.0;
        for corners in SPHERE.indices.chunks_exact(3) {
            let [a, b, c] = [at(corners[0]), at(corners[1]), at(corners[2])];
            assert!((b - a).cross(c - a).dot(a + b + c) > 0.0, "faces out");
            volume += a.dot(b.cross(c)) / 6.0;
        }
        let ball = std::f32::consts::PI / 6.0;
        assert!((volume / ball - 1.0).abs() < 0.03, "{volume}");
        assert!(
            SPHERE
                .vertices
                .iter()
                .all(|vertex| { (Vec3::from_array(*vertex).length() - 0.5).abs() < 1e-5 })
        );
    }
}
