//! Ground laid from several boxes is walked over as if it were one.
#[path = "movement/support.rs"]
mod support;
use sindri_physics::{
    Collider2d, ColliderShape2d, GroundedSlideOptions2d, PhysicsWorld2d, RaycastFilter2d,
};
use support::{insert, near, pose};

const HALF: [f32; 2] = [0.3, 0.42];
const SEAM: f32 = 43.0;

fn two_boxes() -> PhysicsWorld2d {
    let mut world = PhysicsWorld2d::new([0.0; 2]).unwrap();
    for (id, x) in [(1, SEAM - 21.5), (2, SEAM + 21.5)] {
        insert(
            &mut world,
            id,
            pose(x, 1.5),
            &[Collider2d::rectangle([21.5, 1.5])],
        );
    }
    world
}

/// Ten steps from beside the seam, with the feet so far off the ground, or the
/// side so far off the wall.
fn goes(world: &PhysicsWorld2d, from: [f32; 2], step: [f32; 2]) -> [f32; 2] {
    let mut at = from;
    for _ in 0..10 {
        let moved = world
            .move_and_slide_grounded(
                ColliderShape2d::Box { half_extents: HALF },
                pose(at[0], at[1]),
                step,
                GroundedSlideOptions2d::default(),
                RaycastFilter2d::default(),
            )
            .unwrap();
        at = [at[0] + moved.translation[0], at[1] + moved.translation[1]];
    }
    [at[0] - from[0], at[1] - from[1]]
}

/// A landing can end closer than the skin. There the corner of the next box was
/// taken for a steep slope, and nothing got past it, for good.
#[test]
fn a_seam_in_the_floor_is_not_a_wall() {
    let world = two_boxes();
    let skin = GroundedSlideOptions2d::default().slide.skin;
    for way in [1.0_f32, -1.0] {
        for off in 0..=20_u8 {
            for short in 0..=30_u8 {
                let y = 3.0 + HALF[1] + skin * (0.02 + f32::from(off) * 0.05);
                let x = SEAM - way * (HALF[0] + f32::from(short) * skin * 0.05);
                let [went, _] = goes(&world, [x, y], [way * 0.03, 0.0]);
                near(went * way, 0.3);
            }
        }
    }
}

/// And what stands in the way still does, up to its very top.
#[test]
fn a_step_up_is_still_a_wall() {
    let mut world = two_boxes();
    insert(
        &mut world,
        3,
        pose(SEAM + 5.0, 3.0),
        &[Collider2d::rectangle([5.0, 0.05])],
    );
    let skin = GroundedSlideOptions2d::default().slide.skin;
    let [went, _] = goes(
        &world,
        [SEAM - HALF[0] - 0.1, 3.0 + HALF[1] + skin],
        [0.03, 0.0],
    );
    assert!(went < 0.1, "{went}");
}
