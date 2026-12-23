//! A scene's sky and rooms reach the frame its surfaces reflect them from.
use std::fmt::Write as _;

use super::support::{VIEWPORT, scene, world_from};
use sindri_render::TextureId;
use sindri_scene::{CameraView, SceneExtractor, TextureBindings};

fn textures() -> (TextureBindings, TextureId, TextureId) {
    let (sky, room) = (TextureId::new(41), TextureId::new(42));
    let mut textures = TextureBindings::new();
    textures.bind("sky.png", sky);
    textures.bind("room.png", room);
    (textures, sky, room)
}

fn surroundings(entities: &str) -> Result<sindri_render::Surroundings, String> {
    let world = world_from(&scene(entities));
    let extractor = SceneExtractor::new().unwrap();
    extractor
        .extract(&world, VIEWPORT, CameraView::default(), &textures().0)
        .map(|frame| frame.surroundings().clone())
        .map_err(|error| error.to_string())
}

#[test]
fn a_sky_turns_with_its_entity_and_a_room_stands_where_its_entity_does() {
    let (_, sky, room) = textures();
    // A quarter turn about the vertical: what was ahead is now towards -X.
    let found = surroundings(
        r#",
        {"id":"sky","transform_3d":{"rotation":[0,0.70710677,0,0.70710677]},
         "components":{"sindri.sky":{"texture":"sky.png","intensity":2.5,"visible":false}}},
        {"id":"cabin","transform_3d":{"position":[1,2,3]},
         "components":{"sindri.room_reflection":{"texture":"room.png","size":[6,3,4]}}}"#,
    )
    .unwrap();
    let drawn = found.sky.unwrap();
    assert_eq!(drawn.texture, sky);
    assert!(!drawn.visible);
    assert!((drawn.intensity - 2.5).abs() < f32::EPSILON);
    assert!((drawn.turn + std::f32::consts::FRAC_PI_2).abs() < 1.0e-5);
    assert_eq!(found.rooms.len(), 1);
    assert_eq!(found.rooms[0].texture, room);
    assert!(
        glam::Vec3::from_array(found.rooms[0].center).abs_diff_eq(glam::vec3(1.0, 2.0, 3.0), 1e-6)
    );
    assert!(surroundings("").unwrap().sky.is_none(), "and none unasked");
}

#[test]
fn too_many_rooms_keep_the_nearest_and_a_disabled_one_is_left_out() {
    let mut entities = String::from(
        r#",{"id":"off","disabled":true,"transform_3d":{},"components":{"sindri.room_reflection":{}}}"#,
    );
    // The camera stands at x 15.
    for i in 0..10 {
        write!(
            entities,
            r#",{{"id":"room-{i}","transform_3d":{{"position":[{},0,0]}},"components":{{"sindri.room_reflection":{{"size":[1,1,1]}}}}}}"#,
            i * 10
        )
        .unwrap();
    }
    let rooms = surroundings(&entities).unwrap().rooms;
    assert_eq!(rooms.len(), sindri_render::MAX_ROOM_REFLECTIONS);
    assert!(rooms.iter().all(|room| room.center[0] < 65.0), "{rooms:?}");
}

#[test]
fn a_room_with_no_inside_is_refused_by_name() {
    let error = surroundings(
        r#",{"id":"flat","transform_3d":{},"components":{"sindri.room_reflection":{"size":[1,0,1]}}}"#,
    )
    .unwrap_err();
    assert!(error.contains("size"), "{error}");
}
