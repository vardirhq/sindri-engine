//! The 2D lights a frame carries, the shadows they cast, and what they light.

use sindri_render::{FrameCommand, Lighting2d, MAX_LIGHTS_2D, PreparedFrame, TextureId};
use sindri_scene::{
    CameraView, LightingQuality, SceneExtractError, SceneExtractor, SceneRuntime, TextureBindings,
};

use crate::support::{VIEWPORT, scene, world_from};

fn dark(color: [f32; 3]) -> bool {
    color.iter().all(|channel| (channel - 0.1).abs() < 1.0e-5)
}

fn environment(enabled: bool) -> String {
    format!(
        r#",
        {{ "id": "environment", "components": {{ "sindri.environment": {{
            "lighting_2d": {{ "enabled": {enabled}, "ambient": [0.1, 0.1, 0.1] }} }} }} }}"#
    )
}

fn light(id: &str, x: f32, extra: &str) -> String {
    format!(
        r#",
        {{ "id": "{id}", "transform_3d": {{ "position": [{x}, 0.0, 0.0] }},
          "components": {{ "sindri.light2d": {{
            "color": [1.0, 0.5, 0.0, 1.0], "intensity": 2.0, "radius": 5.0,
            "falloff": 1.0 {extra} }} }} }}"#
    )
}

fn extract(entities: &str) -> Result<PreparedFrame, SceneExtractError> {
    let mut bindings = TextureBindings::new();
    bindings.bind("a.png", TextureId::new(1));
    bindings.bind("a_n.png", TextureId::new(2));
    SceneExtractor::new().unwrap().extract(
        &world_from(&scene(entities)),
        VIEWPORT,
        CameraView::default(),
        &bindings,
    )
}

fn lighting(entities: &str) -> Option<Lighting2d> {
    extract(entities)
        .expect("the scene extracts")
        .sprite_environment()
        .lighting
        .clone()
}

#[test]
fn nothing_is_lit_unless_the_environment_turns_2d_lighting_on() {
    assert_eq!(lighting(&light("lamp", 0.0, "")), None);
    assert_eq!(
        lighting(&(environment(false) + &light("lamp", 0.0, ""))),
        None
    );
}

#[test]
fn an_unlit_view_leaves_a_lit_scene_at_its_own_colours() {
    let entities = environment(true) + &light("lamp", 0.0, "");
    let world = world_from(&scene(&entities));
    let extractor = SceneExtractor::new().unwrap();
    let frame = |unlit: bool| {
        extractor
            .extract_animated(
                &world,
                VIEWPORT,
                CameraView::default(),
                &TextureBindings::new(),
                SceneRuntime::default().with_unlit(unlit),
            )
            .expect("the scene extracts")
            .sprite_environment()
            .lighting
            .clone()
    };
    assert!(frame(false).is_some(), "the scene is lit as authored");
    assert_eq!(frame(true), None, "and drawn plain with the preview off");
}

#[test]
fn a_light_carries_its_place_reach_and_color_times_intensity() {
    let lit = lighting(&(environment(true) + &light("lamp", 2.0, ""))).expect("lighting is on");
    assert!(dark(lit.ambient));
    assert_eq!(lit.lights.len(), 1);
    let lamp = &lit.lights[0];
    assert_eq!(
        lamp.position.map(f32::to_bits),
        [2.0_f32, 0.0].map(f32::to_bits)
    );
    assert!((lamp.radius - 5.0).abs() < 1.0e-6);
    assert_eq!(
        lamp.color.map(f32::to_bits),
        [2.0_f32, 1.0, 0.0].map(f32::to_bits)
    );
    assert!(lamp.shadow.is_none());
}

/// An offset places the light from its object, turning with it, so a glow
/// can sit at a lantern without an object of its own.
#[test]
fn a_light_sits_at_its_offset_from_its_object() {
    let lamp = r#",
        { "id": "lamp", "transform_3d": {
            "position": [2.0, 0.0, 0.0],
            "rotation": [0.0, 0.0, 0.7071068, 0.7071068] },
          "components": { "sindri.light2d": { "offset": [1.0, 0.5] } } }"#;
    let lit = lighting(&(environment(true) + lamp)).expect("lighting is on");
    let [x, y] = lit.lights[0].position;
    assert!(
        (x - 1.5).abs() < 1.0e-5 && (y - 1.0).abs() < 1.0e-5,
        "at {x}, {y}"
    );
}

/// One object can carry two lights as named parts: a lantern's beam and its
/// halo are both drawn, each from its own offset.
#[test]
fn every_light_part_of_an_object_lights() {
    let lantern = r#",
        { "id": "lantern", "transform_3d": { "position": [2.0, 0.0, 0.0] },
          "components": {
            "sindri.light2d": { "radius": 10.0 },
            "sindri.light2d#halo": { "radius": 4.6, "offset": [0.0, 0.5] } } }"#;
    let lit = lighting(&(environment(true) + lantern)).expect("lighting is on");
    let mut lights: Vec<([f32; 2], f32)> = lit
        .lights
        .iter()
        .map(|light| (light.position, light.radius))
        .collect();
    lights.sort_by(|a, b| a.1.total_cmp(&b.1));
    assert_eq!(lights.len(), 2, "the beam and the halo");
    assert!((lights[0].1 - 4.6).abs() < 1.0e-5 && (lights[0].0[1] - 0.5).abs() < 1.0e-5);
    assert!((lights[1].1 - 10.0).abs() < 1.0e-5 && lights[1].0[1].abs() < 1.0e-5);
}

#[test]
fn a_spot_light_lights_only_its_cone() {
    let beam = r#", "cone_angle": 60.0, "cone_direction": 90.0, "cone_softness": 0.0"#;
    let lit = lighting(&(environment(true) + &light("lamp", 0.0, beam))).expect("lighting is on");
    assert!(lit.lights[0].cone.is_some(), "the beam reaches the frame");
    assert!(lit.at([0.0, 2.0])[0] > 0.1, "up the beam");
    assert!(dark(lit.at([0.0, -2.0])), "behind it");
    assert!(dark(lit.at([2.0, 0.0])), "square across it");
    let round = lighting(&(environment(true) + &light("lamp", 0.0, ""))).expect("lighting is on");
    assert!(
        round.lights[0].cone.is_none(),
        "a light with no cone shines every way"
    );
}

#[test]
fn a_cone_that_is_not_a_cone_is_refused_naming_its_field() {
    for (extra, field) in [
        (r#", "cone_angle": 0.0"#, "cone_angle"),
        (r#", "cone_angle": 400.0"#, "cone_angle"),
        (r#", "cone_softness": 1.5"#, "cone_softness"),
    ] {
        let error = extract(&(environment(true) + &light("lamp", 0.0, extra)))
            .expect_err("a bad cone is refused");
        assert!(error.to_string().contains(field), "{extra}: {error}");
    }
}

/// A viewer at the origin; the wall below is two units east of it.
fn viewer(extra: &str) -> String {
    format!(
        r#",
        {{ "id": "eyes", "components": {{ "sindri.sight2d": {{ "unseen": 0.25, "reach": 0.0 {extra} }} }} }}"#
    )
}

#[test]
fn a_viewer_dims_what_an_occluder_hides_from_it() {
    let wall = r#",
        { "id": "wall", "transform_3d": { "position": [2.0, 0.0, 0.0] },
          "components": { "sindri.light2d.occluder": { "size": [0.5, 4.0] } } }"#;
    let lit = lighting(&(environment(true) + &viewer("") + wall)).expect("lighting is on");
    let sight = lit.sight.as_ref().expect("the viewer reaches the frame");
    assert!((sight.unseen - 0.25).abs() < 1.0e-6);
    assert!(
        (lit.at([1.0, 0.0])[0] - 0.1).abs() < 1.0e-5,
        "seen, so as lit as ambient"
    );
    assert!(
        (lit.at([4.0, 0.0])[0] - 0.1 * 0.25).abs() < 1.0e-5,
        "behind the wall it is a quarter as bright"
    );
    let none = lighting(&(environment(true) + wall)).expect("lighting is on");
    assert!(none.sight.is_none(), "no viewer, no dimming");
}

#[test]
fn a_viewer_that_cannot_be_used_is_refused_naming_its_field() {
    let error = extract(&(environment(true) + &viewer(r#", "radius": -1.0"#)))
        .expect_err("a negative radius is refused");
    assert!(error.to_string().contains("radius"), "{error}");
}

#[test]
fn a_switched_off_light_lights_nothing() {
    let lit = lighting(&(environment(true) + &light("lamp", 0.0, r#", "enabled": false"#)))
        .expect("lighting is on");
    assert!(lit.lights.is_empty());
}

/// A lamp nobody has lit yet, which its script will. A frame has few places, and
/// those nearest the camera get them.
#[test]
fn a_light_that_is_out_takes_no_place_from_one_that_is_lit() {
    let mut entities = environment(true);
    for index in 0..MAX_LIGHTS_2D {
        entities += &light(&format!("out-{index}"), 0.0, "")
            .replace("\"intensity\": 2.0", "\"intensity\": 0.0");
    }
    entities += &light("lamp", 3.0, "");
    let lights = lighting(&entities).unwrap().lights;
    assert_eq!(lights.len(), 1);
    assert!((lights[0].position[0] - 3.0).abs() < 1.0e-6);
}

#[test]
fn a_box_occluder_shadows_what_is_behind_it() {
    let wall = r#",
        { "id": "wall", "transform_3d": { "position": [2.0, 0.0, 0.0] },
          "components": { "sindri.light2d.occluder": { "size": [0.5, 4.0] } } }"#;
    let entities =
        environment(true) + &light("lamp", 0.0, r#", "shadows": true, "shadow_reach": 0.0"#) + wall;
    let lit = lighting(&entities).expect("lighting is on");
    assert!(lit.at([1.0, 0.0])[0] > 0.1, "before the wall");
    assert!(dark(lit.at([3.5, 0.0])), "behind the wall");
    assert!(lit.at([-3.0, 0.0])[0] > 0.1, "the other way");
}

#[test]
fn a_tilemap_occluder_casts_from_its_solid_cells() {
    // One solid cell, the middle of three, covering x 1..2 and y 0..-1.
    let map = r#",
        { "id": "map", "transform_3d": { "position": [0.0, 0.5, 0.0] },
          "components": {
            "sindri.tilemap": {
              "texture": "a.png", "palette": ["a"], "columns": 3, "rows": 1,
              "tiles": [null, 0, null] },
            "sindri.light2d.occluder": { "shape": "tilemap" } } }"#;
    let entities =
        environment(true) + &light("lamp", 0.5, r#", "shadows": true, "shadow_reach": 0.0"#) + map;
    let lit = lighting(&entities).expect("lighting is on");
    assert!(lit.at([0.8, 0.0])[0] > 0.1, "beside the cell");
    assert!(dark(lit.at([2.6, 0.0])), "behind the cell");
}

#[test]
fn a_frame_carries_the_lights_nearest_the_camera_and_no_more() {
    let mut entities = environment(true);
    for index in 0..20 {
        #[allow(clippy::cast_precision_loss)]
        let x = 100.0 + index as f32 * 10.0;
        entities += &light(&format!("far-{index}"), x, "");
    }
    entities += &light("near", 3.0, "");
    let lit = lighting(&entities).expect("lighting is on");
    assert_eq!(lit.lights.len(), sindri_render::MAX_LIGHTS_2D);
    assert_eq!(
        lit.lights[0].position.map(f32::to_bits),
        [3.0_f32, 0.0].map(f32::to_bits),
        "the camera's own first"
    );
}

fn reduced(entities: &str) -> Lighting2d {
    let mut bindings = TextureBindings::new();
    bindings.bind("a.png", TextureId::new(1));
    let mut extractor = SceneExtractor::new().unwrap();
    extractor.set_lighting_quality(LightingQuality::Reduced);
    extractor
        .extract(
            &world_from(&scene(entities)),
            VIEWPORT,
            CameraView::default(),
            &bindings,
        )
        .expect("the scene extracts")
        .sprite_environment()
        .lighting
        .clone()
        .expect("lighting is on")
}

#[test]
fn a_reduced_frame_carries_fewer_lights_and_casts_each_shadow_from_a_point() {
    let wall = r#",
        { "id": "wall", "transform_3d": { "position": [2.0, 0.0, 0.0] },
          "components": { "sindri.light2d.occluder": { "shape": "box", "size": [0.5, 2.0] } } }"#;
    let mut entities = environment(true) + wall;
    for index in 0..12 {
        #[allow(clippy::cast_precision_loss)]
        let x = index as f32 * 0.1;
        entities += &light(
            &format!("lamp-{index}"),
            x,
            r#", "shadows": true, "shadow_source_radius": 0.5"#,
        );
    }
    let full = lighting(&entities).expect("lighting is on");
    assert_eq!(full.lights.len(), 12);
    let area = full.lights[0].shadow.as_ref().expect("it casts shadows");
    assert_eq!(
        area.map.len(),
        5 * sindri_render::SHADOW_MAP_LEN_2D,
        "five samples for a light with an area"
    );

    let low = reduced(&entities);
    assert_eq!(low.lights.len(), 8, "the nearest eight");
    for light in &low.lights {
        let shadow = light.shadow.as_ref().expect("still shadowed");
        assert_eq!(shadow.source_radius.to_bits(), 0.0_f32.to_bits());
        assert_eq!(shadow.map.len(), sindri_render::SHADOW_MAP_LEN_2D);
    }
}

#[test]
fn world_sprites_are_lit_unless_they_opt_out_and_carry_their_normal_map() {
    let sprites = r#",
        { "id": "plain", "transform_3d": { "position": [0.0, 0.0, 0.0] },
          "components": { "sindri.sprite": { "texture": "a.png" } } },
        { "id": "bumpy", "transform_3d": { "position": [1.0, 0.0, 0.0] },
          "components": { "sindri.sprite": { "texture": "a.png", "normal_map": "a_n.png" } } },
        { "id": "glow", "transform_3d": { "position": [2.0, 0.0, 0.0] },
          "components": { "sindri.sprite": { "texture": "a.png", "unlit": true } } }"#;
    let frame = extract(&(environment(true) + sprites)).expect("the scene extracts");
    let mut drawn = Vec::new();
    for pass in frame.passes() {
        if let FrameCommand::SpriteBatch {
            normal_map,
            instances,
            ..
        } = &pass.command
        {
            for instance in instances {
                drawn.push((*normal_map, instance.is_lit()));
            }
        }
    }
    drawn.sort();
    assert_eq!(
        drawn,
        [(None, false), (None, true), (Some(TextureId::new(2)), true)]
    );
}

/// A tilemap's tiles are lit and read the map's normal map, laid out like its
/// texture, so a brick wall can show its bevels to a torch.
#[test]
fn a_tilemap_carries_its_normal_map_to_every_tile() {
    let map = r#",
        { "id": "wall", "components": { "sindri.tilemap": {
            "texture": "a.png", "normal_map": "a_n.png", "palette": ["brick"],
            "columns": 2, "rows": 1, "tiles": [0, 0] } } }"#;
    let frame = extract(&(environment(true) + map)).expect("the scene extracts");
    let mut drawn = Vec::new();
    for pass in frame.passes() {
        if let FrameCommand::SpriteBatch {
            normal_map,
            instances,
            ..
        } = &pass.command
        {
            drawn.extend(instances.iter().map(|tile| (*normal_map, tile.is_lit())));
        }
    }
    assert_eq!(drawn, [(Some(TextureId::new(2)), true); 2]);
}

#[test]
fn a_light_the_engine_cannot_use_names_its_field() {
    let error =
        extract(&(environment(true) + &light("lamp", 0.0, r#", "radius": 0.0"#))).unwrap_err();
    assert!(error.to_string().contains("radius"), "{error}");
}
