//! What an emitter's particles hand the renderer: their picture, their trail,
//! and the textures a host has to have loaded for them.

use std::time::Duration;

use sindri_render::{FrameCommand, SpriteInstance};
use sindri_scene::{
    CameraView, Effects2d, SceneExtractor, SceneRuntime, referenced_sheets, unresolved_sprites,
};

use crate::support::{VIEWPORT, animated_bindings, close, scene, world_from};

const STEP: Duration = Duration::from_micros(16_667);

/// Everything an emitter written as `fields` has drawn after `steps`.
fn drawn(fields: &str, steps: usize) -> Vec<SpriteInstance> {
    let world = world_from(&scene(&emitter(fields)));
    let extractor = SceneExtractor::new().unwrap();
    let mut effects = Effects2d::default();
    for _ in 0..steps {
        effects.advance(STEP);
        let problems = effects.emit(&world, extractor.components(), STEP).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
    }
    let frame = extractor
        .extract_animated(
            &world,
            VIEWPORT,
            CameraView::default(),
            &animated_bindings(),
            SceneRuntime {
                effects: Some(&effects),
                ..SceneRuntime::default()
            },
        )
        .expect("the scene extracts");
    let passes = frame.passes();
    assert_eq!(passes.len(), 1, "one sheet is one batch");
    let FrameCommand::SpriteBatch { instances, .. } = &passes[0].command else {
        panic!("particles draw as sprites");
    };
    instances.clone()
}

fn emitter(fields: &str) -> String {
    format!(
        r#",
        {{ "id": "fire", "transform_3d": {{}},
          "components": {{ "sindri.particles": {{ "texture": "sheet.png", {fields} }} }} }}"#
    )
}

#[test]
fn an_animated_particle_draws_the_part_of_its_sheet_its_age_has_reached() {
    // One a step, so each is a step older than the next.
    let instances = drawn(
        r#""rate": 60.0, "lifetime": 0.4, "lifetime_spread": 0.0,
           "frames": ["0", "1", "2", "3"]"#,
        22,
    );
    let mut parts: Vec<_> = instances
        .iter()
        .map(|instance| instance.uv_rect().to_array().map(f32::to_bits))
        .collect();
    parts.sort_unstable();
    parts.dedup();
    assert_eq!(parts.len(), 4, "every frame is on screen at once");
}

/// A particle naming one sprite used to draw as a missing texture.
#[test]
fn a_particle_may_draw_one_named_sprite() {
    let instances = drawn(r#""frames": ["3"], "rate": 60.0"#, 3);
    let rect = instances[0].uv_rect().to_array();
    assert!(close(rect[2], 0.5) && close(rect[3], 0.5), "{rect:?}");
}

#[test]
fn a_trail_lies_along_the_way_with_its_front_where_the_particle_is() {
    let instances = drawn(
        r#""rate": 60.0, "max": 1, "speed": 6.0, "speed_spread": 0.0, "spread": 0.0,
           "direction": 0.0, "size": 0.2, "size_end": 0.2, "trail": 0.1"#,
        11,
    );
    let model = instances[0].model();
    assert!(close(model.x_axis.length(), 0.8), "{model:?}");
    assert!(close(model.y_axis.length(), 0.2), "{model:?}");
    // Ten steps at six a second is a whole unit; its front half-size is past it.
    let front = model.w_axis.x + model.x_axis.x / 2.0;
    assert!((front - 1.1).abs() < 1.0e-3, "{front}");
}

#[test]
fn a_particle_that_is_light_is_added_and_one_that_glows_only_unlit() {
    let added = drawn(r#""rate": 60.0, "blend": "add""#, 3);
    assert!(added[0].is_added() && !added[0].is_lit());
    let glowing = drawn(r#""rate": 60.0, "glow": true"#, 3);
    assert!(!glowing[0].is_added() && !glowing[0].is_lit());
    assert!(drawn(r#""rate": 60.0"#, 3)[0].is_lit());
}

#[test]
fn a_host_is_asked_for_the_sheet_and_told_of_a_frame_it_lacks() {
    let world = world_from(&scene(&emitter(r#""frames": ["0", "swirl"]"#)));
    assert!(!referenced_sheets(&world).is_empty());
    let missing = unresolved_sprites(&world, &animated_bindings());
    assert_eq!(missing.into_iter().collect::<Vec<_>>(), ["sheet.png#swirl"]);
}
