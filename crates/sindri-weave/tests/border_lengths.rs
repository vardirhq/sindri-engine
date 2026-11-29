//! A border's width and radius in pixels stay pixels: the shape keeps them in
//! overlay units, so a layout that grows the element afterwards does not
//! thicken its outline or round its corners more, as it would not in CSS.

use sindri_core::{SceneDocument, World};
use sindri_weave::PresentationWorld;
use weave::{Viewport, parse};

fn styled(sheet: &str) -> serde_json::Value {
    let document = SceneDocument::from_json(
        r#"{
            "format_version": 10,
            "metadata": { "name": "weave-borders" },
            "entities": [
                {
                    "id": "card",
                    "name": "card",
                    "transform_3d": { "scale": [0.1, 0.1, 1.0] },
                    "components": {
                        "weave.style": { "classes": ["card"] },
                        "sindri.ui.shape": { "kind": "rect" }
                    }
                }
            ]
        }"#,
    )
    .expect("scene parses");
    let source = World::from_scene(&document).expect("scene loads").world;
    let sheet = parse(sheet).expect("Weave parses");
    let styled = PresentationWorld::resolve(
        &source,
        &sheet,
        Viewport {
            width: 1_200.0,
            height: 800.0,
        },
    )
    .expect("styles resolve");
    let (_, entity) = styled.world().entities().next().expect("the card");
    entity.components["sindri.ui.shape"].clone()
}

#[test]
fn pixel_borders_are_kept_in_overlay_units() {
    let shape = styled(".card { border-width: 2px; border-radius: 8px; }");
    // 800 pixels high is two units.
    let width = shape["border"][2].as_f64().expect("border width");
    let radius = shape["border_radius"].as_f64().expect("border radius");
    assert!((width - 0.005).abs() < 1e-6, "{width}");
    assert!((radius - 0.02).abs() < 1e-6, "{radius}");
}

#[test]
fn a_fraction_hands_the_border_back_to_the_fraction() {
    let shape = styled(".card { border-radius: 8px; } .card { border-radius: 25%; }");
    assert_eq!(shape["border_radius"].as_f64(), Some(-1.0));
    assert_eq!(shape["corner_radius"].as_f64(), Some(0.25));
}

#[test]
fn a_border_on_one_side_is_that_side_alone() {
    let shape = styled(".card { border-bottom: 1px solid #ffffff; }");
    let widths: Vec<f64> = (0..4)
        .map(|side| shape["border"][side].as_f64().expect("a width"))
        .collect();
    assert_eq!(widths[..2], [0.0, 0.0]);
    assert!((widths[2] - 0.0025).abs() < 1e-6);
    assert_eq!(widths[3], 0.0);
}

#[test]
fn a_border_with_no_style_draws_nothing() {
    let shape = styled(".card { border: 2px #ffffff; }");
    assert!((0..4).all(|side| shape["border"][side].as_f64() == Some(0.0)));
}
