//! `font-family` picks the text's font file from the stylesheet's
//! `@font-face` rules, by family, weight and slant, and inherits as in CSS.

use sindri_core::{SceneDocument, World};
use sindri_weave::PresentationWorld;
use weave::{Viewport, parse};

#[test]
fn a_family_and_weight_choose_the_face_a_child_inherits() {
    let document = SceneDocument::from_json(
        r#"{
            "format_version": 10,
            "metadata": { "name": "weave-fonts" },
            "entities": [
                { "id": "panel", "name": "panel",
                  "components": { "weave.style": { "classes": ["panel"], "element": "body" } } },
                { "id": "plain", "name": "plain", "parent": "panel",
                  "components": { "sindri.ui.text": { "text": "a", "font": "old.ttf" } } },
                { "id": "strong", "name": "strong", "parent": "panel",
                  "components": { "weave.style": { "classes": ["strong"] },
                                  "sindri.ui.text": { "text": "b", "font": "old.ttf" } } }
            ]
        }"#,
    )
    .expect("scene parses");
    let source = World::from_scene(&document).expect("scene loads").world;
    let sheet = parse(
        r#"
            @font-face { font-family: "Body"; src: url(fonts/Body-Regular.ttf); font-weight: 400; }
            @font-face { font-family: "Body"; src: url(fonts/Body-Bold.ttf); font-weight: 700; }
            body { font-family: "Missing", "Body", sans-serif; }
            .strong { font-weight: 700; }
        "#,
    )
    .expect("Weave parses");
    let styled = PresentationWorld::resolve(
        &source,
        &sheet,
        Viewport {
            width: 1_200.0,
            height: 800.0,
        },
    )
    .expect("styles resolve");
    let font = |id: &str| {
        styled
            .world()
            .entities()
            .find(|(_, data)| {
                data.source_id
                    .as_ref()
                    .is_some_and(|source| source.as_str() == id)
            })
            .and_then(|(_, data)| {
                data.components["sindri.ui.text"]["font"]
                    .as_str()
                    .map(str::to_owned)
            })
            .expect("a text")
    };
    assert_eq!(font("plain"), "fonts/Body-Regular.ttf");
    assert_eq!(font("strong"), "fonts/Body-Bold.ttf");
}
