//! `sindri.text`: words in the world, drawn with the sprites of their layer.

use sindri_render::{FrameCommand, RenderStage};
use sindri_scene::{CameraView, SceneExtractor, TextureBindings};

use crate::support::{VIEWPORT, close, document, scene, world_from};

/// A scene seen flat, as a 2D game sees it.
fn flat(entities: &str) -> String {
    document(&format!(
        r#"{{ "id": "camera", "transform_3d": {{ "position": [0.0, 0.0, 10.0] }},
             "components": {{ "sindri.camera": {{ "projection": "orthographic",
               "vertical_size": 20.0, "near": 0.1, "far": 100.0 }} }} }}{entities}"#
    ))
}

/// The text lands where its entity is, ancestors and all, in the world
/// camera's stage and over the sprite that shares its layer.
#[test]
fn world_text_is_placed_at_its_entity_over_its_layer() {
    let frame = SceneExtractor::new()
        .unwrap()
        .extract(
            &world_from(&flat(
                r#",
        { "id": "enemy", "transform_3d": { "position": [3.0, 1.0, 0.0] },
          "components": { "sindri.sprite": { "texture": "enemy.png", "layer": 2 } } },
        { "id": "hit", "parent": "enemy", "transform_3d": { "position": [0.0, 0.5, 0.0] },
          "components": { "sindri.text": {
            "text": "[b]12[/b]", "font": "fonts/a.ttf", "font_size": 0.4, "layer": 2,
            "rich": true } } }"#,
            )),
            VIEWPORT,
            CameraView::default(),
            &TextureBindings::new(),
        )
        .expect("the scene extracts");
    let passes = frame.passes();
    let sprite = passes
        .iter()
        .position(|pass| matches!(pass.command, FrameCommand::SpriteBatch { .. }))
        .expect("the sprite draws");
    let text = passes
        .iter()
        .position(|pass| matches!(pass.command, FrameCommand::Text { .. }))
        .expect("the text draws");
    assert!(text > sprite, "the number is over the enemy");
    let pass = &passes[text];
    assert_eq!(pass.stage, RenderStage::Transparent2d);
    let FrameCommand::Text { instances, .. } = &pass.command else {
        unreachable!()
    };
    let [x, y] = instances[0].position();
    assert!(close(x, 3.0) && close(y, 1.5), "{x}, {y}");
    assert!(close(instances[0].font_size(), 0.4));
}

/// A world label may be far taller than the overlay's two units: a size is in
/// world units here, and a sign over a building is several of them.
#[test]
fn world_text_sizes_are_world_units() {
    SceneExtractor::new()
        .unwrap()
        .extract(
            &world_from(&scene(
                r#",
        { "id": "sign", "components": { "sindri.text": {
            "text": "INN", "font": "fonts/a.ttf", "font_size": 4.0, "line_height": 4.5 } } }"#,
            )),
            VIEWPORT,
            CameraView::default(),
            &TextureBindings::new(),
        )
        .expect("a big world label extracts");
}

/// A label stays level under a turned entity unless it asks to follow the
/// turn, and then it takes the whole world turn, its parent's included.
#[test]
fn world_text_turns_with_its_entity_only_when_asked() {
    let quarter = std::f32::consts::FRAC_1_SQRT_2;
    let frame = SceneExtractor::new()
        .unwrap()
        .extract(
            &world_from(&flat(&format!(
                r#",
        {{ "id": "crate", "transform_3d": {{ "position": [1.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, {quarter}, {quarter}] }} }},
        {{ "id": "level", "parent": "crate", "components": {{ "sindri.text": {{
            "text": "UP", "font": "fonts/a.ttf", "font_size": 0.4 }} }} }},
        {{ "id": "painted", "parent": "crate", "components": {{ "sindri.text": {{
            "text": "FRAGILE", "font": "fonts/a.ttf", "font_size": 0.4,
            "follow_rotation": true }} }} }}"#
            ))),
            VIEWPORT,
            CameraView::default(),
            &TextureBindings::new(),
        )
        .expect("the scene extracts");
    let turns: Vec<(String, f32)> = frame
        .passes()
        .iter()
        .filter_map(|pass| match &pass.command {
            FrameCommand::Text { instances, .. } => Some(instances),
            _ => None,
        })
        .flatten()
        .map(|instance| (instance.text().to_owned(), instance.rotation()))
        .collect();
    let turn = |words: &str| {
        turns
            .iter()
            .find(|(text, _)| text == words)
            .map(|(_, turn)| *turn)
            .expect("drawn")
    };
    assert!(close(turn("UP"), 0.0), "{turns:?}");
    assert!(
        close(turn("FRAGILE"), std::f32::consts::FRAC_PI_2),
        "{turns:?}"
    );
}

/// Seen through a perspective camera, a label stands at its entity's full
/// position in the world, depth and all, facing the camera unless it follows
/// its entity's turn: a readout on a wrist, a display on a wall.
#[test]
fn world_text_stands_in_3d_under_a_perspective_camera() {
    let camera = r#"{ "id": "eye", "transform_3d": { "position": [0, 0, 0] },
        "components": { "sindri.camera": {
          "projection": "perspective", "vertical_fov_degrees": 60.0, "near": 0.05, "far": 100.0 } } }"#;
    let label = r#", { "id": "label", "transform_3d": { "position": [0.5, 0.2, -4.0] },
        "components": { "sindri.text": { "text": "O2 87%", "font": "fonts/a.ttf", "font_size": 0.1 } } }"#;
    let world = world_from(&crate::support::document(&format!("{camera}{label}")));
    let frame = SceneExtractor::new()
        .unwrap()
        .extract(
            &world,
            VIEWPORT,
            CameraView::default(),
            &TextureBindings::new(),
        )
        .expect("the scene extracts");
    let pass = frame
        .passes()
        .iter()
        .find(|pass| matches!(pass.command, FrameCommand::Text { .. }))
        .expect("the label draws");
    // The label's own origin, through its pass's camera, lands where the
    // entity does through the world camera: depth is kept, not flattened.
    let drawn = pass.camera.view_projection * glam::Vec4::new(0.0, 0.0, 0.0, 1.0);
    let ndc = drawn.truncate() / drawn.w;
    assert!(
        drawn.w > 3.9 && drawn.w < 4.1,
        "four units in front of the camera: {drawn}"
    );
    assert!(
        ndc.x > 0.0 && ndc.y > 0.0,
        "up and to the right of the middle: {ndc}"
    );
}

/// A label standing in a 3D world is hidden by nearer walls, and one behind the
/// camera is not drawn at all: neither may show on the far side of a wall.
#[test]
fn world_text_in_3d_is_hidden_by_walls_and_dropped_behind_the_camera() {
    let camera = r#"{ "id": "eye", "transform_3d": { "position": [0, 0, 0] },
        "components": { "sindri.camera": {
          "projection": "perspective", "vertical_fov_degrees": 60.0, "near": 0.05, "far": 100.0 } } }"#;
    let ahead = r#", { "id": "ahead", "transform_3d": { "position": [0, 0, -4.0] },
        "components": { "sindri.text": { "text": "AHEAD", "font": "fonts/a.ttf", "font_size": 0.1 } } }"#;
    let behind = r#", { "id": "behind", "transform_3d": { "position": [0, 0, 4.0] },
        "components": { "sindri.text": { "text": "BEHIND", "font": "fonts/a.ttf", "font_size": 0.1 } } }"#;
    let world = world_from(&crate::support::document(&format!(
        "{camera}{ahead}{behind}"
    )));
    let frame = SceneExtractor::new()
        .unwrap()
        .extract(
            &world,
            VIEWPORT,
            CameraView::default(),
            &TextureBindings::new(),
        )
        .expect("the scene extracts");
    let labels: Vec<_> = frame
        .passes()
        .iter()
        .filter_map(|pass| match &pass.command {
            FrameCommand::Text { depth, instances } => Some((*depth, instances.len())),
            _ => None,
        })
        .collect();
    assert_eq!(
        labels.len(),
        1,
        "only the label in front is drawn: {labels:?}"
    );
    assert_eq!(
        labels[0].0,
        sindri_render::SpriteDepth::Test,
        "and walls hide it"
    );
}

/// Wherever a perspective camera stands and however it is turned, a label is
/// one in the world: hidden by nearer walls, and drawn through its own place.
/// Some camera poses used to be read as orthographic for a frame.
#[test]
fn a_perspective_camera_is_one_from_every_pose() {
    let extractor = SceneExtractor::new().unwrap();
    for step in 0_u8..200 {
        let along = f32::from(step);
        let turn = glam::Quat::from_euler(
            glam::EulerRot::YXZ,
            (along * 0.7).sin() * 0.6,
            (along * 1.3).cos() * 0.4,
            along * 0.1,
        );
        let eye = glam::Vec3::new(37.0 + along * 0.13, 14.0 - along * 0.07, 13.0);
        let at = eye + turn * glam::Vec3::new(0.0, 0.0, -10.0);
        let document = format!(
            r#"{{ "format_version": 10, "metadata": {{ "name": "poses" }}, "entities": [
                {{ "id": "camera", "transform_3d": {{ "position": {:?}, "rotation": {:?} }},
                   "components": {{ "sindri.camera": {{ "projection": "perspective",
                     "vertical_fov_degrees": 30.0, "near": 2.4, "far": 80.0 }} }} }},
                {{ "id": "label", "transform_3d": {{ "position": {:?} }},
                   "components": {{ "sindri.text": {{
                     "text": "HI", "font": "fonts/a.ttf", "font_size": 1.0 }} }} }} ] }}"#,
            eye.to_array(),
            turn.to_array(),
            at.to_array(),
        );
        let frame = extractor
            .extract(
                &world_from(&document),
                VIEWPORT,
                CameraView::default(),
                &TextureBindings::new(),
            )
            .expect("the scene extracts");
        let depth = frame.passes().iter().find_map(|pass| match pass.command {
            FrameCommand::Text { depth, .. } => Some(depth),
            _ => None,
        });
        assert_eq!(depth, Some(sindri_render::SpriteDepth::Test), "step {step}");
    }
}
