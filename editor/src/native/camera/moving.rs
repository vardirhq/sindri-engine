//! Turning, sliding and flying the Scene view's own camera.

use eframe::egui::{self, PointerButton, Response};
use glam::{Mat4, Vec2, Vec3};
use sindri_core::World;
use sindri_scene::SceneExtractor;

use crate::preferences::CameraProjection;

use super::{EditorApp, EditorCamera, MAX_ZOOM, MIN_ZOOM, PITCH_LIMIT, WorkspaceTab, camera_for};

/// Radians for a point of drag: around the focus, and turning on the spot,
/// where the whole picture moves and the same angle feels faster.
const ORBIT_RATE: f32 = 0.008;
const LOOK_RATE: f32 = 0.004;
/// Framed half heights flown in a second, and how much faster with Shift.
const FLY_RATE: f32 = 1.5;
const FLY_BOOST: f32 = 4.0;

/// Which way each key flies: right, up and forward.
const FLY_KEYS: [(egui::Key, Vec3); 6] = [
    (egui::Key::W, Vec3::Z),
    (egui::Key::S, Vec3::NEG_Z),
    (egui::Key::D, Vec3::X),
    (egui::Key::A, Vec3::NEG_X),
    (egui::Key::E, Vec3::Y),
    (egui::Key::Q, Vec3::NEG_Y),
];

/// Where the camera stands and how it is turned, and what it frames.
struct Stance {
    place: Mat4,
    half_height: f32,
}

impl Stance {
    fn of(scene: &SceneExtractor, camera: EditorCamera) -> Option<Self> {
        let view = camera_for(WorkspaceTab::Scene, camera);
        // The viewer's camera is its own: no world changes where it stands.
        let resolved = scene.world_camera(&World::default(), view).ok()??;
        Some(Self {
            place: resolved.view.inverse(),
            half_height: resolved.framed_half_height,
        })
    }
}

impl EditorCamera {
    pub(super) fn orbit_by(&mut self, delta: Vec2) {
        self.orbit.x = (self.orbit.x + delta.x) % std::f32::consts::TAU;
        self.orbit.y = (self.orbit.y + delta.y).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Slides the picture by `delta`, in halves of the view's height.
    fn slide(&mut self, scene: &SceneExtractor, delta: Vec2) {
        if let Some(stance) = Stance::of(scene, *self) {
            let across = (-delta * stance.half_height).extend(0.0);
            self.focus += stance.place.transform_vector3(across);
        }
    }

    /// Turns the camera where it stands, so it is the focus that moves.
    fn look_by(&mut self, scene: &SceneExtractor, delta: Vec2) {
        let mut turned = *self;
        turned.orbit_by(-delta);
        if let (Some(before), Some(after)) = (Stance::of(scene, *self), Stance::of(scene, turned)) {
            turned.focus += before.place.transform_point3(Vec3::ZERO)
                - after.place.transform_point3(Vec3::ZERO);
            *self = turned;
        }
    }

    /// Flies along `heading`: right, straight up in the world, and forward.
    fn fly(&mut self, scene: &SceneExtractor, heading: Vec3, seconds: f32, boost: bool) {
        let Some(stance) = Stance::of(scene, *self) else {
            return;
        };
        let way = stance
            .place
            .transform_vector3(Vec3::new(heading.x, 0.0, -heading.z))
            + Vec3::Y * heading.y;
        let rate = FLY_RATE * if boost { FLY_BOOST } else { 1.0 };
        self.focus += way.normalize_or_zero() * stance.half_height * rate * seconds;
    }
}

/// Whether the right button is held to fly, when W, E and the rest steer
/// rather than choose a tool or play the game.
pub(in crate::native) fn is_flying(context: &egui::Context) -> bool {
    context.data(|data| data.get_temp(flying_id()).unwrap_or(false))
}

fn flying_id() -> egui::Id {
    egui::Id::unique("sindri-scene-view-flying")
}

impl EditorApp {
    pub(in crate::native) fn move_camera(
        &mut self,
        context: &egui::Context,
        response: &Response,
        height: f32,
        painting: bool,
    ) {
        self.fly(context, response);
        if response.dragged() {
            let delta = response.drag_motion();
            let delta = Vec2::new(delta.x, delta.y);
            // A flat view has nothing to orbit: every drag that would turn
            // the view moves it instead, as a 2D editor's does.
            let flat = self.preferences.projection == CameraProjection::Flat;
            let secondary = response.dragged_by(PointerButton::Secondary);
            let primary = !painting && response.dragged_by(PointerButton::Primary);
            let mut viewer = self.viewer();
            if is_flying(context) {
                viewer.look_by(&self.scene, delta * LOOK_RATE);
            } else if response.dragged_by(PointerButton::Middle)
                || context.input(|input| input.modifiers.shift)
                || (flat && (secondary || primary))
            {
                let slid = Vec2::new(delta.x, -delta.y) * 2.0 / height.max(1.0);
                viewer.slide(&self.scene, slid);
            } else if secondary || primary {
                viewer.orbit_by(delta * ORBIT_RATE);
            }
            self.viewer = viewer;
        }
        if response.hovered() {
            let delta = context.input(|input| input.smooth_scroll_delta.y);
            self.viewer.zoom = (self.viewer.zoom * (delta * 0.002).exp()).clamp(MIN_ZOOM, MAX_ZOOM);
        }
        self.authored_camera_overlay(context, response, painting);
    }

    /// Flies while the right button is held over a perspective view.
    fn fly(&mut self, context: &egui::Context, response: &Response) {
        let flying = self.preferences.projection == CameraProjection::Perspective
            && response.is_pointer_button_down_on()
            && context.input(|input| input.pointer.secondary_down());
        context.data_mut(|data| data.insert_temp(flying_id(), flying));
        if !flying {
            return;
        }
        let (heading, seconds, boost) = context.input(|input| {
            let heading: Vec3 = FLY_KEYS
                .iter()
                .filter(|(key, _)| input.key_down(*key))
                .map(|(_, way)| *way)
                .sum();
            (heading, input.stable_dt.min(0.1), input.modifiers.shift)
        });
        if heading != Vec3::ZERO {
            let mut viewer = self.viewer();
            viewer.fly(&self.scene, heading, seconds, boost);
            self.viewer = viewer;
            context.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye(scene: &SceneExtractor, camera: EditorCamera) -> Vec3 {
        let stance = Stance::of(scene, camera).unwrap();
        stance.place.transform_point3(Vec3::ZERO)
    }

    fn forward(scene: &SceneExtractor, camera: EditorCamera) -> Vec3 {
        let stance = Stance::of(scene, camera).unwrap();
        stance.place.transform_vector3(Vec3::NEG_Z)
    }

    #[test]
    fn an_orbit_keeps_the_focus_and_a_look_keeps_the_eye() {
        let scene = SceneExtractor::new().unwrap();
        let start = EditorCamera {
            focus: Vec3::new(40.0, 3.0, -7.0),
            ..EditorCamera::default()
        };
        let mut orbited = start;
        orbited.orbit_by(Vec2::new(1.0, 0.3));
        let ahead = (start.focus - eye(&scene, orbited)).normalize();
        assert!(ahead.abs_diff_eq(forward(&scene, orbited), 1e-4));

        let mut looked = start;
        looked.look_by(&scene, Vec2::new(0.5, 0.0));
        assert!(eye(&scene, looked).abs_diff_eq(eye(&scene, start), 1e-4));
        let right = forward(&scene, start).cross(Vec3::Y);
        assert!(
            forward(&scene, looked).dot(right) > 0.1,
            "dragging right looks right"
        );
        let mut lowered = start;
        lowered.look_by(&scene, Vec2::new(0.0, 0.2));
        assert!(forward(&scene, lowered).y < forward(&scene, start).y);
    }

    #[test]
    fn flying_goes_where_the_keys_say() {
        let scene = SceneExtractor::new().unwrap();
        let start = EditorCamera::default();
        let flown = |heading, boost| {
            let mut camera = start;
            camera.fly(&scene, heading, 0.5, boost);
            camera.focus
        };
        let ahead = flown(Vec3::Z, false);
        assert!(ahead.normalize().abs_diff_eq(forward(&scene, start), 1e-4));
        assert!(flown(Vec3::Y, false).normalize().abs_diff_eq(Vec3::Y, 1e-4));
        assert!(flown(Vec3::Z, true).length() > ahead.length() * 3.0);
    }

    #[test]
    fn sliding_moves_the_picture_with_the_pointer() {
        let scene = SceneExtractor::new().unwrap();
        let mut camera = EditorCamera::default();
        camera.slide(&scene, Vec2::new(0.5, 0.0));
        let view = camera_for(WorkspaceTab::Scene, camera);
        let seen = scene.world_camera(&World::default(), view).unwrap();
        let at = seen.unwrap().view_projection.project_point3(Vec3::ZERO);
        assert!((at.x - 0.5).abs() < 1e-3 && at.y.abs() < 1e-3, "{at}");
    }
}
