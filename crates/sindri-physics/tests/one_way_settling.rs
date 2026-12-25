//! A mover just inside a one-way face is put on top of it, not stuck in it.
#[path = "movement/support.rs"]
mod support;
use sindri_physics::{
    Collider2d, ColliderShape2d, GroundedSlideMotion2d, GroundedSlideOptions2d, OneWay2d,
    PhysicsPose2d, PhysicsWorld2d, RaycastFilter2d,
};
use support::{entity, insert, near, pose};

const PROBE: ColliderShape2d = ColliderShape2d::Circle { radius: 0.5 };

fn plank() -> PhysicsWorld2d {
    let mut world = PhysicsWorld2d::new([0.0; 2]).unwrap();
    insert(
        &mut world,
        1,
        pose(0.0, 0.0),
        &[Collider2d::rectangle([2.0, 0.1])],
    );
    world
        .set_one_way(entity(1), Some(OneWay2d::default()))
        .unwrap();
    world
}

fn movement(
    world: &PhysicsWorld2d,
    at: PhysicsPose2d,
    wanted: [f32; 2],
    options: GroundedSlideOptions2d,
) -> GroundedSlideMotion2d {
    world
        .move_and_slide_grounded(PROBE, at, wanted, options, RaycastFilter2d::default())
        .unwrap()
}

#[test]
fn shallow_overlap_settles_on_top_and_moves_on() {
    // Feet 0.03 into the support face: a jump that peaked there, or a walk into
    // the lip. It used to refuse every movement but up, for good.
    let world = plank();
    let options = GroundedSlideOptions2d::default();
    for shape in [
        PROBE,
        ColliderShape2d::Box {
            half_extents: [0.4, 0.5],
        },
        ColliderShape2d::Capsule {
            half_height: 0.2,
            radius: 0.3,
        },
    ] {
        for wanted in [[0.0, 0.0], [0.0, -0.1], [0.5, 0.0], [-0.5, -0.1]] {
            let result = world
                .move_and_slide_grounded(
                    shape,
                    pose(0.0, 0.57),
                    wanted,
                    options,
                    RaycastFilter2d::default(),
                )
                .unwrap();
            near(result.translation[0], wanted[0]);
            near(result.translation[1], 0.04);
            assert!(
                result.grounded && !result.slide.started_penetrating,
                "{shape:?} {wanted:?}: {result:?}"
            );
        }
    }
    // Leaving upward, and dropping, are not lifted first.
    near(
        movement(&world, pose(0.0, 0.57), [0.0, 1.0], options).translation[1],
        1.0,
    );
    let dropping = GroundedSlideOptions2d {
        drop_through: true,
        ..options
    };
    let fall = movement(&world, pose(0.0, 0.57), [0.0, -1.0], dropping);
    near(fall.translation[1], -1.0);
    assert!(!fall.grounded);
}

#[test]
fn settling_reaches_flush_ordinary_ground() {
    let mut world = plank();
    insert(
        &mut world,
        2,
        pose(4.0, 0.0),
        &[Collider2d::rectangle([2.0, 0.1])],
    );
    let result = world
        .move_and_slide_grounded(
            ColliderShape2d::Box {
                half_extents: [0.4, 0.5],
            },
            pose(1.0, 0.57),
            [3.0, 0.0],
            // Snapping takes up the skin-sized hop any seam between boxes gives.
            GroundedSlideOptions2d {
                snap_distance: 0.05,
                ..GroundedSlideOptions2d::default()
            },
            RaycastFilter2d::default(),
        )
        .unwrap();
    near(result.translation[0], 3.0);
    near(result.translation[1], 0.04);
    assert!(result.grounded);
    assert_eq!(result.ground.hit.unwrap().entity, entity(2));
}

#[test]
fn a_ceiling_limits_settling_but_not_movement() {
    let mut world = plank();
    // Its underside is 0.015 above the probe's head.
    insert(
        &mut world,
        2,
        pose(0.0, 1.185),
        &[Collider2d::rectangle([2.0, 0.1])],
    );
    let result = movement(
        &world,
        pose(0.0, 0.57),
        [0.5, -0.1],
        GroundedSlideOptions2d::default(),
    );
    near(result.translation[0], 0.5);
    near(result.translation[1], 0.005);
    assert!(result.grounded && !result.slide.started_penetrating);
}

#[test]
fn settling_on_one_way_support_does_not_excuse_ordinary_overlap() {
    let mut world = plank();
    insert(
        &mut world,
        2,
        pose(0.55, 1.0),
        &[Collider2d::rectangle([0.1, 1.0])],
    );
    let result = movement(
        &world,
        pose(0.0, 0.57),
        [-0.5, 0.0],
        GroundedSlideOptions2d::default(),
    );
    assert!(result.slide.started_penetrating && !result.grounded);
    near(result.translation[0], 0.0);
    near(result.translation[1], 0.0);
}
