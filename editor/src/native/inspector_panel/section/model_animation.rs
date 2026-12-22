//! `sindri.animation.model`: which of the model's own clips plays, and which
//! of them play once.

use eframe::egui;
use serde_json::{Value, json};
use sindri_core::AssetId;
use sindri_scene::SceneExtractor;

use crate::ui::icons;
use crate::ui::widgets::{panel, property, section};

pub(crate) const TYPE_NAME: &str = "sindri.animation.model";

const AT_REST: &str = "None (as modelled)";

/// A clip's name and how many seconds it lasts.
pub(in crate::native) type Clip = (String, f32);

/// The clips of the model `components` draws, or `None` while it is loading or
/// when there is none.
pub(in crate::native) fn clips(
    scene: &SceneExtractor,
    components: &std::collections::BTreeMap<String, Value>,
) -> Option<Vec<Clip>> {
    let asset = components.get("sindri.model")?.get("asset")?.as_str()?;
    let model = scene.model(&AssetId::new(asset).ok()?)?;
    let clips = model.rig().map(sindri_render::ModelRig::clips);
    let named = clips.unwrap_or_default().iter();
    Some(
        named
            .filter_map(|clip| Some((clip.name.clone()?, clip.duration)))
            .collect(),
    )
}

pub(super) fn model_animation_section(
    ui: &mut egui::Ui,
    payload: &mut Value,
    clips: Option<&[Clip]>,
) {
    section::group(ui, icons::ANIMATION, "Clips");
    let playing = payload.get("playing").and_then(Value::as_str);
    let Some(clips) = clips else {
        property::readout(ui, "Clip", playing.unwrap_or(AT_REST), None);
        panel::note(
            ui,
            "The clips are read from this object's Model once it has loaded.",
        );
        return;
    };
    if clips.is_empty() {
        panel::note(ui, "This model has no named clips to play.");
    }
    let known = |name: &str| clips.iter().any(|(clip, _)| clip == name);
    if let Some(name) = playing.filter(|name| !known(name)) {
        panel::problem(ui, &format!("The model has no clip named \"{name}\"."));
    }
    let mut chosen = playing.map(str::to_owned);
    property::Property::new("Clip").show(ui, |ui| {
        egui::ComboBox::from_id_salt("model-animation-clip")
            .selected_text(playing.unwrap_or(AT_REST))
            .width(property::picker_width(ui))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, None, AT_REST);
                for (name, _) in clips {
                    ui.selectable_value(&mut chosen, Some(name.clone()), name);
                }
            });
    });
    if chosen.as_deref() != playing {
        payload["playing"] = json!(chosen);
    }
    for (name, seconds) in clips {
        let mut once = plays_once(payload, name);
        if property::toggle(
            ui,
            &format!("{name} ({seconds:.2} s)"),
            &mut once,
            "Plays once",
            "Repeats",
        ) {
            set_plays_once(payload, name, once);
        }
    }
}

fn plays_once(payload: &Value, clip: &str) -> bool {
    payload
        .get("once")
        .and_then(Value::as_array)
        .is_some_and(|once| once.iter().any(|name| name.as_str() == Some(clip)))
}

fn set_plays_once(payload: &mut Value, clip: &str, once: bool) {
    let listed = payload.get("once").and_then(Value::as_array);
    let mut names: Vec<Value> = listed.into_iter().flatten().cloned().collect();
    names.retain(|name| name.as_str() != Some(clip));
    if once {
        names.push(json!(clip));
    }
    payload["once"] = Value::Array(names);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marking_a_clip_leaves_the_others_and_unknown_fields_alone() {
        let mut payload = json!({ "playing": "walk", "extra": 7, "once": ["gone"] });
        set_plays_once(&mut payload, "jump", true);
        set_plays_once(&mut payload, "jump", true);
        assert_eq!(payload["once"], json!(["gone", "jump"]));
        assert!(plays_once(&payload, "jump") && !plays_once(&payload, "walk"));
        set_plays_once(&mut payload, "jump", false);
        assert_eq!(
            payload,
            json!({ "playing": "walk", "extra": 7, "once": ["gone"] })
        );
        let mut fresh = json!({});
        set_plays_once(&mut fresh, "jump", true);
        assert_eq!(fresh, json!({ "once": ["jump"] }));
    }

    /// Drawn with every state an entity can be in, and clicked: choosing a
    /// clip writes its name.
    #[test]
    fn choosing_a_clip_writes_it() {
        let clips = [("walk".to_owned(), 1.0), ("jump".to_owned(), 0.4)];
        let context = egui::Context::default();
        let mut payload = json!({ "playing": "wlak" });
        for shown in [None, Some(&[][..]), Some(&clips[..])] {
            draw(&context, &mut payload, shown, vec![]);
        }
        assert_eq!(
            payload,
            json!({ "playing": "wlak" }),
            "drawing edits nothing"
        );
        for text in ["wlak", "jump"] {
            let at = find(&draw(&context, &mut payload, Some(&clips), vec![]), text);
            for pressed in [true, false] {
                let click = egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                let events = vec![egui::Event::PointerMoved(at), click];
                draw(&context, &mut payload, Some(&clips), events);
            }
            // A popup is laid out unseen on the frame it opens.
            draw(&context, &mut payload, Some(&clips), vec![]);
        }
        assert_eq!(payload["playing"], json!("jump"));
    }

    fn draw(
        context: &egui::Context,
        payload: &mut Value,
        clips: Option<&[Clip]>,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 600.0));
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..egui::RawInput::default()
            },
            |ui| model_animation_section(ui, payload, clips),
        );
        output.textures_delta.clear();
        output
    }

    /// The middle of the last text drawn that is exactly `wanted`: a popup's
    /// comes after what it covers.
    fn find(output: &egui::FullOutput, wanted: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .rev()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) if text.galley.text() == wanted => {
                    Some(text.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{wanted} is drawn"))
    }
}
