//! A prefab dragged from the project browser and dropped in the Scene view.
//!
//! The quickest way to put something where you want it: the drop lands on the
//! grid cell under the pointer when there is one, as a click with the brush
//! armed would, and otherwise where the pointer meets the plane a 2D scene is
//! drawn in.

use std::{any::Any, path::PathBuf, sync::Arc};

use eframe::egui::{self, Rect};
use sindri_scene::CameraView;

use crate::prefab::PrefabBrush;

use super::EditorApp;

/// What a prefab row carries while it is being dragged.
#[derive(Clone, Debug)]
pub(crate) struct PrefabDrag(pub(crate) PathBuf);

/// What of type `T` was let go over `response` this frame. While one is only
/// held there, the pointer says it can be dropped.
pub(super) fn dropped<T: Any + Send + Sync>(response: &egui::Response) -> Option<Arc<T>> {
    // Looked at first, because taking a payload of another type loses it, and
    // the view is asked about each kind of thing in turn.
    response.dnd_hover_payload::<T>()?;
    response.ctx.set_cursor_icon(egui::CursorIcon::Copy);
    response.dnd_release_payload::<T>()
}

impl EditorApp {
    /// Places a prefab dropped on the Scene view, and says a drop would.
    pub(super) fn prefab_drop(
        &mut self,
        rect: Rect,
        response: &egui::Response,
        camera: CameraView,
    ) {
        if !self.authoring_enabled() {
            return;
        }
        let Some(dropped) = dropped::<PrefabDrag>(response) else {
            return;
        };
        let Some(pointer) = response.ctx.pointer_latest_pos() else {
            return;
        };
        // Chosen as well as placed, so its panel shows what just arrived.
        self.prefab_brush = Some(PrefabBrush::open(&dropped.0));
        if let Some(cell) = self.cell_under(rect, Some(pointer), camera) {
            self.place_prefab(&cell);
            return;
        }
        let ndc = [
            (pointer.x - rect.min.x) / rect.width().max(1.0) * 2.0 - 1.0,
            1.0 - (pointer.y - rect.min.y) / rect.height().max(1.0) * 2.0,
        ];
        let point = self.view_point(rect.width() / rect.height().max(1.0), ndc);
        self.place_prefab_at(point);
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Sense};

    use super::*;

    #[test]
    fn asking_for_one_kind_of_thing_leaves_another_to_be_dropped() {
        let context = egui::Context::default();
        let held = Pos2::new(50.0, 50.0);
        let mut landed = None;
        let mut frame = |events, start: bool| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(100.0, 100.0))),
                events,
                ..RawInput::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let response = ui.allocate_response(ui.available_size(), Sense::click_and_drag());
                if start {
                    egui::DragAndDrop::set_payload(ui.ctx(), 7_u32);
                }
                assert!(dropped::<String>(&response).is_none());
                landed = landed.take().or(dropped::<u32>(&response));
            });
            output.textures_delta.clear();
        };
        let button = |pressed| Event::PointerButton {
            pos: held,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(held)], false);
        frame(vec![button(true)], true);
        frame(vec![button(false)], false);
        assert_eq!(landed.as_deref(), Some(&7));
    }
}
