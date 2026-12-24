use glam::Vec3;
use sindri_core::{EntityData, World};

use super::{BuiltMeshes, MeshBuildError, MeshBuilder};

/// Every triangle faces away from `middle`: the shape is seen from outside.
fn faces_out(builder: &MeshBuilder, middle: Vec3) -> bool {
    builder.vertices.chunks_exact(3).all(|corners| {
        let centre: Vec3 = corners
            .iter()
            .map(|corner| Vec3::from_array(corner.position))
            .sum::<Vec3>()
            / 3.0;
        Vec3::from_array(corners[0].normal).dot(centre - middle) > 0.0
    })
}

#[test]
fn a_box_faces_out_whichever_corner_is_named_first() {
    for (from, to) in [(Vec3::ZERO, Vec3::ONE), (Vec3::ONE, Vec3::ZERO)] {
        let mut builder = MeshBuilder::default();
        builder
            .cuboid([Vec3::ZERO, Vec3::Z, Vec3::Y], [from, to])
            .unwrap();
        assert_eq!(builder.triangles(), 12);
        assert!(faces_out(&builder, Vec3::new(-0.5, 0.5, 0.5)));
    }
}

#[test]
fn a_turned_shape_faces_out_and_closes_to_a_point() {
    let mut builder = MeshBuilder::default();
    let cone = [[1.0, 0.0], [0.0, 2.0]];
    builder.lathe(Vec3::ZERO, &cone, 8).unwrap();
    assert_eq!(
        builder.triangles(),
        8,
        "the slivers at the point are left out"
    );
    assert!(faces_out(&builder, Vec3::new(0.0, 0.3, 0.0)));
}

#[test]
fn a_shade_darkens_the_paint_and_leaves_the_glow() {
    let mut builder = MeshBuilder::default();
    builder.paint([0.5, 1.0, 0.25], 0.75).unwrap();
    let corners = [Vec3::ZERO, Vec3::X, Vec3::ONE, Vec3::Y];
    builder.shaded_quad(corners, [0.5, 1.0, 1.0, 1.0]).unwrap();
    assert_eq!(
        builder.vertices[0].color.map(f32::to_bits),
        [0.25_f32, 0.5, 0.125, 0.75].map(f32::to_bits)
    );
}

#[test]
fn what_cannot_be_drawn_is_refused_by_name() {
    let mut builder = MeshBuilder::default();
    let bad = [Vec3::NAN, Vec3::X, Vec3::Y];
    assert_eq!(builder.triangle(bad), Err(MeshBuildError::NotFinite));
    assert_eq!(
        builder.cuboid([Vec3::ZERO, Vec3::Y, Vec3::Y], [Vec3::ZERO, Vec3::ONE]),
        Err(MeshBuildError::Axes)
    );
    assert_eq!(
        builder.lathe(Vec3::ZERO, &[], 2),
        Err(MeshBuildError::Sides)
    );
    assert_eq!(
        BuiltMeshes::default().building().unwrap_err(),
        MeshBuildError::NotBegun
    );
}

#[test]
fn building_again_replaces_a_mesh_and_keeps_its_glow() {
    let mut world = World::default();
    let house = world.spawn(EntityData::default());
    let mut meshes = BuiltMeshes::default();
    let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
    meshes.begin();
    meshes.building().unwrap().triangle(corners).unwrap();
    assert_eq!(meshes.finish(house), Ok(1));
    assert_eq!(meshes.set_glow(house, [2.0, 1.0, 0.0]), Ok(true));
    let first = meshes.iter().next().unwrap().1.model.clone();

    meshes.begin();
    meshes.building().unwrap().triangle(corners).unwrap();
    meshes.finish(house).unwrap();
    let (_, again) = meshes.iter().next().unwrap();
    assert!(!std::sync::Arc::ptr_eq(&first, &again.model));
    assert_eq!(
        again.glow.map(|glow| glow[0].to_bits()),
        Some(2.0_f32.to_bits())
    );

    meshes.begin();
    assert_eq!(meshes.finish(house), Ok(0));
    assert!(meshes.is_empty(), "an empty mesh is no mesh");
}

#[test]
fn a_mesh_goes_with_its_entity() {
    let mut world = World::default();
    let house = world.spawn(EntityData::default());
    let mut meshes = BuiltMeshes::default();
    meshes.begin();
    let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
    meshes.building().unwrap().triangle(corners).unwrap();
    meshes.finish(house).unwrap();
    meshes.forget_despawned(&world);
    assert_eq!(meshes.len(), 1);
    world.despawn_recursive(house).unwrap();
    meshes.forget_despawned(&world);
    assert!(meshes.is_empty());
}
