//! Styling a scene the way a web page is styled: selectors that reach into
//! the hierarchy, text that inherits from its container, theme variables,
//! and rules that follow what the pointer is doing.

use sindri_core::{SceneDocument, World};
use sindri_weave::{PresentationWorld, UiStates};
use weave::{States, Viewport, parse};

const VIEW: Viewport = Viewport {
    width: 1_280.0,
    height: 720.0,
};

/// A menu panel holding a play button with a label, and a disabled slider.
fn menu() -> World {
    let document = SceneDocument::from_json(
        r#"{
            "format_version": 10,
            "metadata": { "name": "menu" },
            "entities": [
                {
                    "id": "menu",
                    "components": {
                        "sindri.ui.shape": { "kind": "rect", "anchor": "center" },
                        "weave.style": { "classes": ["menu"] }
                    }
                },
                {
                    "id": "play",
                    "parent": "menu",
                    "components": {
                        "sindri.ui.shape": { "kind": "rect", "anchor": "center" },
                        "sindri.ui.button": {},
                        "weave.style": { "classes": ["primary"] }
                    }
                },
                {
                    "id": "play-label",
                    "parent": "play",
                    "components": {
                        "sindri.ui.text": { "text": "Play", "font": "fonts/ui.ttf" }
                    }
                },
                {
                    "id": "volume",
                    "parent": "menu",
                    "components": {
                        "sindri.ui.shape": { "kind": "rect", "anchor": "center" },
                        "sindri.ui.slider": { "disabled": true }
                    }
                }
            ]
        }"#,
    )
    .expect("scene parses");
    World::from_scene(&document).expect("scene loads").world
}

fn field(world: &World, id: &str, component: &str, name: &str) -> serde_json::Value {
    let entity = world
        .entities()
        .find(|(_, data)| {
            data.source_id
                .as_ref()
                .is_some_and(|source| source.as_str() == id)
        })
        .map(|(entity, _)| entity)
        .expect("the entity");
    world.get(entity).expect("live").components[component][name].clone()
}

fn color(world: &World, id: &str, component: &str, name: &str) -> [f64; 4] {
    let value = field(world, id, component, name);
    let channels: Vec<f64> = value
        .as_array()
        .expect("a color")
        .iter()
        .map(|channel| channel.as_f64().expect("a number"))
        .collect();
    [channels[0], channels[1], channels[2], channels[3]]
}

#[test]
fn text_inside_a_panel_takes_the_panel_color() {
    let sheet = parse(".menu { color: #ffffff; font-size: 24px; }").expect("parses");
    let styled = PresentationWorld::resolve(&menu(), &sheet, VIEW).expect("resolves");
    let world = styled.world();
    assert_eq!(
        color(world, "play-label", "sindri.ui.text", "color"),
        [1.0; 4]
    );
    let size = field(world, "play-label", "sindri.ui.text", "font_size")
        .as_f64()
        .expect("a size");
    assert!((size - 24.0 * 2.0 / 720.0).abs() < 1.0e-6, "{size}");
}

#[test]
fn a_descendant_selector_reaches_into_the_hierarchy() {
    let sheet = parse(".menu button.primary text { color: #000000; } text { color: #ffffff; }")
        .expect("parses");
    let styled = PresentationWorld::resolve(&menu(), &sheet, VIEW).expect("resolves");
    assert_eq!(
        color(styled.world(), "play-label", "sindri.ui.text", "color"),
        [0.0, 0.0, 0.0, 1.0],
        "the more specific descendant rule wins"
    );
}

#[test]
fn theme_variables_are_written_once_and_used_anywhere() {
    let sheet = parse(
        "
        .menu { --accent: #000000; }
        .primary { background: var(--accent); }
        slider { background: var(--track, #ffffff); }
        ",
    )
    .expect("parses");
    let styled = PresentationWorld::resolve(&menu(), &sheet, VIEW).expect("resolves");
    let world = styled.world();
    assert_eq!(
        color(world, "play", "sindri.ui.shape", "fill"),
        [0.0, 0.0, 0.0, 1.0]
    );
    assert_eq!(color(world, "volume", "sindri.ui.shape", "fill"), [1.0; 4]);
}

#[test]
fn hover_and_press_follow_the_pointer() {
    let sheet = parse(
        "
        button { background: #000000; }
        button:hover { background: #ffffff; }
        button:active { background: #ff0000; }
        ",
    )
    .expect("parses");
    let world = menu();
    let play = world
        .entities()
        .find(|(_, data)| {
            data.source_id
                .as_ref()
                .is_some_and(|id| id.as_str() == "play")
        })
        .map(|(entity, _)| entity)
        .expect("the button");
    let fill = |states: States| {
        let styled = PresentationWorld::resolve_with_states(
            &world,
            &sheet,
            VIEW,
            &UiStates::from([(play, states)]),
        )
        .expect("resolves");
        color(styled.world(), "play", "sindri.ui.shape", "fill")
    };
    assert_eq!(fill(States::NONE), [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(fill(States::HOVER), [1.0; 4]);
    assert_eq!(
        fill(States::HOVER.with(States::ACTIVE)),
        [1.0, 0.0, 0.0, 1.0]
    );
}

#[test]
fn a_disabled_control_is_disabled_without_being_told() {
    let sheet = parse("slider { background: #ffffff; } slider:disabled { background: #000000; }")
        .expect("parses");
    let styled = PresentationWorld::resolve(&menu(), &sheet, VIEW).expect("resolves");
    assert_eq!(
        color(styled.world(), "volume", "sindri.ui.shape", "fill"),
        [0.0, 0.0, 0.0, 1.0]
    );
}

/// The live presenter: a hovered button fades to its hover color over the
/// transition, and hover reaches the panel it sits in, as in CSS.
#[test]
fn a_live_presentation_fades_on_hover_and_hover_reaches_containers() {
    use sindri_weave::{Presenter, pointer_states};

    let sheet = parse(
        "
        .menu { background: #000000; }
        .menu:hover { background: #ffffff; }
        button { background: #000000; transition: background 100ms linear; }
        button:hover { background: #ffffff; }
        ",
    )
    .expect("parses");
    let world = menu();
    let play = world
        .entities()
        .find(|(_, data)| {
            data.source_id
                .as_ref()
                .is_some_and(|id| id.as_str() == "play")
        })
        .map(|(entity, _)| entity)
        .expect("the button");
    let mut presenter = Presenter::new();
    let sheets = [sheet];
    let frame = |presenter: &mut Presenter, hovered| {
        let states = pointer_states(&world, hovered, None);
        presenter
            .present(&world, &sheets, VIEW, &states)
            .expect("presents")
    };

    let resting = frame(&mut presenter, None);
    assert_eq!(
        color(&resting, "play", "sindri.ui.shape", "fill"),
        [0.0, 0.0, 0.0, 1.0]
    );

    frame(&mut presenter, Some(play));
    presenter.advance(0.05);
    let halfway = frame(&mut presenter, Some(play));
    let fill = color(&halfway, "play", "sindri.ui.shape", "fill");
    assert!(
        fill[0] > 0.1 && fill[0] < 0.4,
        "part way, in linear light: {fill:?}"
    );
    assert!(presenter.animating());
    assert_eq!(
        color(&halfway, "menu", "sindri.ui.shape", "fill"),
        [1.0; 4],
        "the menu the button is in is hovered too, and does not transition"
    );

    presenter.advance(0.1);
    let arrived = frame(&mut presenter, Some(play));
    assert_eq!(color(&arrived, "play", "sindri.ui.shape", "fill"), [1.0; 4]);
    assert!(!presenter.animating());
}

/// `:focus` is where the host says keys go, on that element alone: the menu
/// holding the focused button is not focused, and a stale `focused` flag in a
/// payload focuses nothing.
#[test]
fn focus_comes_from_the_host_and_stays_on_the_focused_element() {
    use sindri_weave::{Presenter, with_focus};

    let sheet = parse(
        "
        .menu { background: #000000; }
        .menu:focus { background: #ff0000; }
        button { background: #000000; }
        button:focus { background: #ffffff; }
        ",
    )
    .expect("parses");
    let mut world = menu();
    let play = world
        .entities()
        .find(|(_, data)| {
            data.source_id
                .as_ref()
                .is_some_and(|id| id.as_str() == "play")
        })
        .map(|(entity, _)| entity)
        .expect("the button");
    let mut presenter = Presenter::new();
    let sheets = [sheet];

    let focused = presenter
        .present(
            &world,
            &sheets,
            VIEW,
            &with_focus(Default::default(), Some(play)),
        )
        .expect("presents");
    assert_eq!(color(&focused, "play", "sindri.ui.shape", "fill"), [1.0; 4]);
    assert_eq!(
        color(&focused, "menu", "sindri.ui.shape", "fill"),
        [0.0, 0.0, 0.0, 1.0]
    );

    let data = world.get_mut(play).expect("the button");
    for payload in data.components.values_mut() {
        payload["focused"] = serde_json::json!(true);
    }
    let flagged = presenter
        .present(&world, &sheets, VIEW, &with_focus(Default::default(), None))
        .expect("presents");
    assert_eq!(
        color(&flagged, "play", "sindri.ui.shape", "fill"),
        [0.0, 0.0, 0.0, 1.0]
    );
}

#[test]
fn a_sized_text_without_authored_bounds_gets_a_box_to_wrap_in() {
    // The scene never wrote `bounds`: the stylesheet's width must still
    // become the box the words wrap inside.
    let sheet = parse(".primary text { width: 320px; text-wrap: word; }").expect("parses");
    let styled = PresentationWorld::resolve(&menu(), &sheet, VIEW).expect("resolves");
    let world = styled.world();
    let bounds = field(world, "play-label", "sindri.ui.text", "bounds");
    let width = bounds[0].as_f64().expect("a width");
    assert!((width - 320.0 * 2.0 / 720.0).abs() < 1.0e-6, "{bounds}");
    assert_eq!(field(world, "play-label", "sindri.ui.text", "wrap"), "word");
}
