//! A figure its joints bend looks, and casts, exactly like one made bent.

use super::{effects::Scene, gpu};
use glam::{Mat3, Mat4, Quat, Vec3};
use sindri_render::{
    ClipChannel, ClipKeys, FogSettings, FrameCommand, ModelClip, ModelData, ModelGeometry,
    ModelHierarchyNode, ModelIndexData, ModelInfluence, ModelPose, ModelRigParts, ModelSkin,
    ModelSurface, ModelVertex, NodePlacement, RenderModel,
};
use std::sync::Arc;

const ROWS: u16 = 5;

/// A strip one unit tall, held by two joints at its middle: the first moves its
/// foot and the second its top. It is one-sided so that turning it inside out shows.
fn arm() -> ModelData {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for row in 0..ROWS {
        let y = f32::from(row) / f32::from(ROWS - 1) - 0.5;
        for x in [-0.15, 0.15] {
            vertices.push(ModelVertex {
                position: [x, y, 0.0],
                normal: Vec3::new(0.3, 0.2, 1.0).normalize().to_array(),
                uv: [0.5, 0.5],
                color: ModelVertex::PLAIN,
            });
        }
        if row > 0 {
            let at = (row - 1) * 2;
            indices.extend([at, at + 1, at + 3, at, at + 3, at + 2]);
        }
    }
    let node = |children, mesh| ModelHierarchyNode {
        name: None,
        // The skinned node's own placement must count for nothing.
        local_transform: Mat4::from_translation(if mesh == Some(0) {
            Vec3::splat(9.0)
        } else {
            Vec3::ZERO
        }),
        children,
        mesh,
    };
    ModelData {
        nodes: vec![
            node(vec![], Some(0)),
            node(vec![2], None),
            node(vec![], None),
        ],
        roots: vec![0, 1],
        meshes: vec![vec![ModelGeometry {
            vertices,
            indices: ModelIndexData::U16(indices),
            material: Some(0),
        }]],
        surfaces: vec![ModelSurface {
            base_color: [0.9, 0.5, 0.1, 1.0],
            metallic: 0.0,
            ..ModelSurface::default()
        }],
        images: vec![],
    }
}

fn influences(data: &ModelData) -> Vec<ModelInfluence> {
    data.meshes[0][0]
        .vertices
        .iter()
        .map(|vertex| {
            let tip = vertex.position[1] + 0.5;
            ModelInfluence {
                // The spare slots name joints that do not exist.
                joints: [0, 1, 77, 9000],
                weights: [1.0 - tip, tip, 0.0, 0.0],
            }
        })
        .collect()
}

fn still() -> NodePlacement {
    NodePlacement {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    }
}

fn rigged() -> Arc<RenderModel> {
    let data = arm();
    let influences = vec![vec![influences(&data)]];
    let channel = |keys| ClipChannel {
        node: 2,
        times: vec![0.0],
        keys,
        step: true,
    };
    let clip = |name: &str, channels| ModelClip {
        name: Some(name.to_owned()),
        duration: 0.0,
        channels,
    };
    let turn = ClipKeys::Rotation(vec![Quat::from_euler(glam::EulerRot::XYZ, 0.4, 0.3, 0.5)]);
    let squash = ClipKeys::Scale(vec![Vec3::new(1.6, 0.7, 0.5)]);
    let mirror = ClipKeys::Scale(vec![Vec3::new(-1.0, 1.0, 1.0)]);
    let parts = ModelRigParts {
        rest: vec![Some(still()); 3],
        node_skins: vec![Some(0), None, None],
        influences,
        skins: vec![ModelSkin {
            joints: vec![1, 2],
            inverse_bind: vec![Mat4::IDENTITY; 2],
        }],
        clips: vec![
            clip("bend", vec![channel(turn), channel(squash)]),
            clip("mirror", vec![channel(mirror)]),
        ],
    };
    Arc::new(RenderModel::rigged(data, parts).unwrap())
}

/// The same arm with its vertices moved here rather than on the GPU.
fn baked(model: &RenderModel, pose: &ModelPose) -> Arc<RenderModel> {
    let mut data = arm();
    let rig = model.rig().unwrap();
    let joints = rig.joint_matrices(0, &rig.node_matrices(pose)).unwrap();
    let influences = influences(&data);
    data.nodes[0].local_transform = Mat4::IDENTITY;
    let geometry = &mut data.meshes[0][0];
    let mut flipped = false;
    for (vertex, influence) in geometry.vertices.iter_mut().zip(influences) {
        let skin = joints[0] * influence.weights[0] + joints[1] * influence.weights[1];
        let turn = Mat3::from_mat4(skin);
        vertex.position = skin
            .transform_point3(Vec3::from_array(vertex.position))
            .to_array();
        let normal = turn.inverse().transpose() * Vec3::from_array(vertex.normal);
        vertex.normal = normal.normalize().to_array();
        flipped |= turn.determinant() < -0.5;
    }
    assert!(!flipped, "a baked strip cannot change which way it winds");
    Arc::new(RenderModel::new(data).unwrap())
}

const WORLD: Mat4 = Mat4::from_cols_array(&[
    0.8, 0.0, 0.0, 0.0, 0.0, 0.8, 0.0, 0.0, 0.0, 0.0, 0.8, 0.0, 0.05, 0.0, 0.8, 1.0,
]);

fn draw(
    gpu: &sindri_gpu::GpuContext,
    model: &Arc<RenderModel>,
    posed: Option<&Arc<ModelPose>>,
    shadows: bool,
) -> Vec<u8> {
    let mut scene = Scene::new(gpu);
    scene.replace_caster(model, WORLD);
    scene.edit_caster(|pass| {
        if let FrameCommand::Model { pose, .. } = &mut pass.command {
            *pose = posed.cloned();
        }
    });
    scene.draw(gpu, shadows, 256, FogSettings::default())
}

/// Pixels that differ by more than rounding.
fn apart(a: &[u8], b: &[u8]) -> usize {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 3))
        .count()
}

#[test]
fn joints_bend_a_mesh_and_its_shadow_as_if_it_were_made_bent() {
    let Some(gpu) = gpu() else {
        return;
    };
    let model = rigged();
    let rig = model.rig().unwrap();
    let bend = Arc::new(rig.sample(rig.clip("bend").unwrap(), 0.0));
    let rest = draw(&gpu, &model, None, true);
    let curled = draw(&gpu, &model, Some(&bend), true);
    assert!(apart(&rest, &curled) > 200, "the pose moves the arm");
    // A few pixels along an edge may round the other way.
    let made = draw(&gpu, &baked(&model, &bend), None, true);
    assert!(
        apart(&curled, &made) < 8,
        "{} differ",
        apart(&curled, &made)
    );
    let resting = draw(&gpu, &baked(&model, rig.rest()), None, true);
    assert!(apart(&rest, &resting) < 8, "with no pose it rests");

    // The shadow alone, by what switching it off changes.
    let unshadowed = draw(&gpu, &model, Some(&bend), false);
    let shadow = super::casting::darkened(&unshadowed, &curled);
    assert!(shadow > 50, "a bent arm still casts: {shadow}");
}

/// The mirrored end shows the side facing away, which a one-sided surface
/// leaves out only if its facing is worked out after the joints.
#[test]
fn a_mirrored_joint_does_not_turn_a_surface_inside_out() {
    let Some(gpu) = gpu() else {
        return;
    };
    let mut data = arm();
    let own = vec![
        ModelInfluence {
            joints: [1, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        data.meshes[0][0].vertices.len()
    ];
    data.nodes[0].local_transform = Mat4::IDENTITY;
    for vertex in &mut data.meshes[0][0].vertices {
        vertex.normal = [0.0, 0.0, 1.0];
    }
    let mut mirrored = still();
    mirrored.scale.x = -1.0;
    let build = |tip| {
        let parts = ModelRigParts {
            rest: vec![Some(still()), Some(still()), Some(tip)],
            node_skins: vec![Some(0), None, None],
            influences: vec![vec![own.clone()]],
            skins: vec![ModelSkin {
                joints: vec![1, 2],
                inverse_bind: vec![Mat4::IDENTITY; 2],
            }],
            clips: vec![],
        };
        Arc::new(RenderModel::rigged(data.clone(), parts).unwrap())
    };
    // The strip is its own mirror image, so nothing may change.
    let plain = draw(&gpu, &build(still()), None, true);
    let turned = draw(&gpu, &build(mirrored), None, true);
    assert!(apart(&plain, &turned) < 8, "{}", apart(&plain, &turned));
}

/// Two of one model in one frame keep their own poses.
#[test]
fn figures_that_share_a_model_stand_differently() {
    let Some(gpu) = gpu() else {
        return;
    };
    let model = rigged();
    let rig = model.rig().unwrap();
    let bend = Arc::new(rig.sample(rig.clip("bend").unwrap(), 0.0));
    let both = |first: Option<&Arc<ModelPose>>, second: Option<&Arc<ModelPose>>| {
        let mut scene = Scene::new(&gpu);
        // One stands in place of the wall and the other in place of the cube.
        scene.replace_caster(&model, WORLD);
        scene.pose_all(&model, &[first.cloned(), second.cloned()]);
        let before = scene.cubes.draw_stats();
        let pixels = scene.draw(&gpu, false, 256, FogSettings::default());
        (pixels, scene.cubes.draw_stats().since(before).draw_calls)
    };
    let (mixed, draws) = both(None, Some(&bend));
    assert_eq!(draws, 2, "different poses are drawn apart");
    let (resting, draws) = both(None, None);
    assert_eq!(draws, 1, "the same pose is drawn together");
    let (curled, draws) = both(Some(&bend), Some(&bend));
    assert_eq!(draws, 1);
    assert!(apart(&mixed, &resting) > 100);
    assert!(apart(&mixed, &curled) > 100);
}
