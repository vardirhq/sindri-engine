//! A class gives an element values while it has it, and no longer.

use sindri_core::{EntityId, SceneDocument, World};
use sindri_weave::{Presenter, UiStates};
use weave::{Stylesheet, Viewport, parse};

const SCENE: &str = r#"{
    "format_version": 10,
    "metadata": { "name": "classes" },
    "entities": [
        { "id": "card", "name": "card",
          "components": {
              "sindri.ui.shape": { "kind": "rect", "anchor": "center", "fill": [0.0, 0.0, 1.0, 1.0] },
              "weave.style": { "classes": ["card"] } } },
        { "id": "plain", "name": "plain",
          "components": { "sindri.ui.shape": { "kind": "rect", "anchor": "center" } } }
    ]
}"#;

const WIDE: Viewport = Viewport {
    width: 1_200.0,
    height: 800.0,
};

struct Game {
    world: World,
    presenter: Presenter,
    sheet: Stylesheet,
    card: EntityId,
}

impl Game {
    fn new(style: &str) -> Self {
        let document = SceneDocument::from_json(SCENE).expect("scene parses");
        let mut world = World::from_scene(&document).expect("scene loads").world;
        let sheet = parse(style).expect("Weave parses");
        let mut presenter = Presenter::new();
        presenter
            .settle(&mut world, std::slice::from_ref(&sheet), WIDE)
            .expect("settles");
        let card = world
            .entities()
            .find(|(_, data)| data.name.as_deref() == Some("card"))
            .map(|(entity, _)| entity)
            .expect("the card is there");
        Self {
            world,
            presenter,
            sheet,
            card,
        }
    }

    fn classes(&mut self, classes: &[&str]) {
        self.component("weave.style")["classes"] = serde_json::json!(classes);
        self.frame();
    }

    /// One drawn frame, undone again. Whether it had anything to lay over.
    fn frame(&mut self) -> bool {
        self.presenter.advance(1.0 / 60.0);
        let sheets = std::slice::from_ref(&self.sheet);
        let before = self.look();
        let undo = self
            .presenter
            .present_over(&mut self.world, sheets, WIDE, &UiStates::new())
            .expect("presents");
        let drew = self.look() != before;
        undo.undo(&mut self.world);
        drew
    }

    fn component(&mut self, name: &str) -> &mut serde_json::Value {
        let data = self.world.get_mut(self.card).expect("the card lives");
        data.components.get_mut(name).expect("it has one")
    }

    fn look(&self) -> sindri_core::EntityData {
        self.world.get(self.card).expect("the card lives").clone()
    }
}

#[test]
fn a_class_taken_away_takes_all_it_gave() {
    let mut game = Game::new(
        ".card { width: 300px; height: 200px; }
         .on { background: #ff0000; border-radius: 60px; width: 500px; padding: 20px;
               display: flex; x: 40px; box-shadow: 0 4px 12px #000; }",
    );
    let before = game.look();
    game.classes(&["card", "on"]);
    assert_ne!(
        game.look().components["sindri.ui.shape"],
        before.components["sindri.ui.shape"]
    );
    game.classes(&["card"]);
    assert_eq!(game.look(), before);
    // And again, from where that left it.
    game.classes(&["card", "on"]);
    game.classes(&["card"]);
    assert_eq!(game.look(), before);
}

#[test]
fn what_a_script_wrote_meanwhile_stays() {
    let mut game = Game::new(".on { background: #ff0000; border-radius: 60px; }");
    let own = game.look().components["sindri.ui.shape"].clone();
    game.classes(&["card", "on"]);
    let green = serde_json::json!([0.0, 1.0, 0.0, 1.0]);
    game.component("sindri.ui.shape")["fill"] = green.clone();
    game.classes(&["card"]);
    let mut expected = own;
    expected["fill"] = green;
    assert_eq!(game.look().components["sindri.ui.shape"], expected);
}

#[test]
fn a_rule_the_new_screen_does_not_match_lets_go() {
    let mut game = Game::new("@media (max-width: 600px) { .card { background: #ff0000; } }");
    let wide = game.look();
    let narrow = Viewport {
        width: 400.0,
        height: 800.0,
    };
    let sheets = std::slice::from_ref(&game.sheet);
    game.presenter
        .settle(&mut game.world, sheets, narrow)
        .expect("settles");
    assert_ne!(game.look(), wide);
    let sheets = std::slice::from_ref(&game.sheet);
    game.presenter
        .settle(&mut game.world, sheets, WIDE)
        .expect("settles");
    assert_eq!(game.look(), wide);
}

#[test]
fn an_animation_nobody_sees_restyles_nothing() {
    let mut game = Game::new(
        "@keyframes breathe { 50% { background: #ff0000; } }
         .card { background: #000000; animation: breathe 1s linear infinite; }",
    );
    game.frame();
    assert!(game.frame(), "it plays while it is shown");
    game.world.get_mut(game.card).expect("lives").disabled = true;
    game.frame();
    assert!(!game.frame(), "and not while it is switched off");
    game.world.get_mut(game.card).expect("lives").disabled = false;
    assert!(game.frame(), "and again when it is back");
}
