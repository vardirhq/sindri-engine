//! An arm of two joints, a shoulder at the origin and an elbow one above it.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use glam::{Mat4, Quat, Vec3};

use super::{
    ClipChannel, ClipKeys, ModelClip, ModelData, ModelHierarchyNode, ModelRig, ModelRigParts,
    ModelSkin, NodePlacement,
};

const AT_ORIGIN: NodePlacement = NodePlacement {
    translation: Vec3::ZERO,
    rotation: Quat::IDENTITY,
    scale: Vec3::ONE,
};

const ELBOW: NodePlacement = NodePlacement {
    translation: Vec3::Y,
    ..AT_ORIGIN
};

fn data() -> ModelData {
    let node = |placement: NodePlacement, children| ModelHierarchyNode {
        name: None,
        local_transform: placement.matrix(),
        children,
        mesh: None,
    };
    ModelData {
        // The child first: order in the file is not order in the tree.
        nodes: vec![node(ELBOW, vec![]), node(AT_ORIGIN, vec![0])],
        roots: vec![1],
        ..ModelData::default()
    }
}

fn channel(node: usize, times: &[f32], keys: ClipKeys, step: bool) -> ClipChannel {
    ClipChannel {
        node,
        times: times.to_vec(),
        keys,
        step,
    }
}

fn clip(name: &str, channel: ClipChannel) -> ModelClip {
    ModelClip {
        name: Some(name.to_owned()),
        duration: *channel.times.last().unwrap(),
        channels: vec![channel],
    }
}

fn build(
    rest: Vec<Option<NodePlacement>>,
    skins: Vec<ModelSkin>,
    clips: Vec<ModelClip>,
) -> Result<ModelRig, super::ModelRenderError> {
    let parts = ModelRigParts {
        rest,
        node_skins: vec![None; 2],
        influences: vec![],
        skins,
        clips,
    };
    ModelRig::new(&data(), parts)
}

fn rig() -> ModelRig {
    let turn = Quat::from_rotation_z(FRAC_PI_2);
    let bend = ClipKeys::Rotation(vec![Quat::IDENTITY, turn]);
    let jump = ClipKeys::Translation(vec![Vec3::ZERO, Vec3::X * 3.0]);
    build(
        vec![Some(ELBOW), Some(AT_ORIGIN)],
        vec![ModelSkin {
            joints: vec![1, 0],
            inverse_bind: vec![Mat4::IDENTITY, Mat4::from_translation(-Vec3::Y)],
        }],
        vec![
            clip("bend", channel(0, &[1.0, 2.0], bend, false)),
            clip("jump", channel(1, &[0.0, 0.5], jump, true)),
        ],
    )
    .unwrap()
}

/// Where the tip of the arm, two up and bound to the elbow, ends up.
fn tip(rig: &ModelRig, pose: &super::ModelPose) -> Vec3 {
    let joints = rig.joint_matrices(0, &rig.node_matrices(pose)).unwrap();
    joints[1].transform_point3(Vec3::Y * 2.0)
}

fn near(found: Vec3, expected: Vec3) {
    assert!(
        found.abs_diff_eq(expected, 1e-5),
        "{found} is not {expected}"
    );
}

#[test]
fn at_rest_a_skin_leaves_every_vertex_where_it_was_made() {
    let rig = rig();
    for joint in rig
        .joint_matrices(0, &rig.node_matrices(rig.rest()))
        .unwrap()
    {
        assert!(joint.abs_diff_eq(Mat4::IDENTITY, 1e-6));
    }
}

#[test]
fn a_clip_turns_a_joint_about_itself_and_holds_past_its_ends() {
    let rig = rig();
    let bend = rig.clip("bend").unwrap();
    let at = |time| tip(&rig, &rig.sample(bend, time));
    near(at(0.0), Vec3::Y * 2.0);
    near(at(2.0), Vec3::new(-1.0, 1.0, 0.0));
    near(at(9.0), at(2.0));
    // Halfway through a turn, not halfway along a straight line.
    let (sin, cos) = FRAC_PI_4.sin_cos();
    near(at(1.5), Vec3::new(-sin, 1.0 + cos, 0.0));
}

#[test]
fn a_parent_carries_its_children_and_a_step_does_not_glide() {
    let rig = rig();
    let jump = rig.clip("jump").unwrap();
    near(tip(&rig, &rig.sample(jump, 0.49)), Vec3::Y * 2.0);
    near(tip(&rig, &rig.sample(jump, 0.5)), Vec3::new(3.0, 2.0, 0.0));
}

#[test]
fn two_clips_mix_into_a_pose_between_them() {
    let rig = rig();
    let mut pose = rig.sample(rig.clip("bend").unwrap(), 2.0);
    let jump = rig.sample(rig.clip("jump").unwrap(), 1.0);
    let bent = pose.clone();
    pose.mix(&jump, 0.0);
    assert_eq!(pose, bent);
    pose.mix(&jump, 0.5);
    let (sin, cos) = FRAC_PI_4.sin_cos();
    near(tip(&rig, &pose), Vec3::new(1.5 - sin, 1.0 + cos, 0.0));
    pose.mix(&jump, 1.0);
    near(tip(&rig, &pose), Vec3::new(3.0, 2.0, 0.0));
}

#[test]
fn a_node_placed_by_a_matrix_stays_put_and_cannot_be_animated() {
    let turn = || ClipKeys::Rotation(vec![Quat::IDENTITY]);
    let fixed = |clips| build(vec![None, Some(AT_ORIGIN)], vec![], clips);
    let rig = fixed(vec![]).unwrap();
    near(
        rig.node_matrices(rig.rest())[0].transform_point3(Vec3::ZERO),
        Vec3::Y,
    );
    assert!(fixed(vec![clip("turn", channel(0, &[0.0], turn(), false))]).is_err());
}

#[test]
fn a_rig_that_does_not_fit_its_model_is_refused() {
    let rest = || vec![Some(ELBOW), Some(AT_ORIGIN)];
    let skin = |joints: Vec<usize>, count| ModelSkin {
        joints,
        inverse_bind: vec![Mat4::IDENTITY; count],
    };
    assert!(build(vec![], vec![], vec![]).is_err());
    for bad in [skin(vec![], 0), skin(vec![2], 1), skin(vec![0], 2)] {
        assert!(build(rest(), vec![bad], vec![]).is_err());
    }
    let scales = |count| ClipKeys::Scale(vec![Vec3::ONE; count]);
    for bad in [
        channel(0, &[], scales(0), false),
        channel(0, &[0.0, 1.0], scales(1), false),
        channel(0, &[1.0, 1.0], scales(2), false),
        channel(5, &[0.0], scales(1), false),
        channel(
            0,
            &[0.0],
            ClipKeys::Rotation(vec![Quat::from_xyzw(0.0, 0.0, 0.0, 0.0)]),
            false,
        ),
    ] {
        let clip = ModelClip {
            name: None,
            duration: 1.0,
            channels: vec![bad],
        };
        assert!(build(rest(), vec![], vec![clip]).is_err());
    }
}
