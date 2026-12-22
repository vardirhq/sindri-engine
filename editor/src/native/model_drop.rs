//! A model dragged from the project browser and dropped in the Scene view.
//!
//! It stands where it is let go: on whatever is drawn under the pointer, or
//! else on the ground at height zero.

use std::path::Path;

use eframe::egui::{self, Rect};
use glam::{Mat4, Vec3};
use sindri_core::{SceneComponent, Transform3D};
use sindri_scene::{CameraView, ModelAnimations, ModelComponent};

use crate::project::{AssetKind, ProjectEntry};

use crate::preferences::CameraProjection;

use super::{EditorApp, prefab_drop::dropped};

/// Ground further off than this is as good as the horizon.
const FURTHEST: f32 = 200.0;

/// How far in front of the view a model lands when nothing is under it.
const IN_FRONT: f32 = 8.0;

/// What a model's row carries while it is dragged: the name a scene has for
/// the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ModelDrag(pub(crate) String);

impl ModelDrag {
    /// For a file a scene can draw: a GLB inside the project's assets.
    pub(crate) fn of(entry: &ProjectEntry) -> Option<Self> {
        let glb = entry
            .path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("glb"));
        (entry.kind == AssetKind::Mesh && glb)
            .then(|| entry.reference.clone().map(Self))
            .flatten()
    }
}

impl EditorApp {
    /// How the models stand in the view: as the run has them, or as the
    /// selected ones preview.
    pub(super) fn model_animations(&self) -> &ModelAnimations {
        match &self.session {
            Some(session) => session.model_animations(),
            None => self.still.models.animations(),
        }
    }

    /// Places a model dropped on the Scene view, and says a drop would.
    pub(super) fn model_drop(&mut self, rect: Rect, response: &egui::Response, camera: CameraView) {
        if !self.authoring_enabled() {
            return;
        }
        let Some(model) = dropped::<ModelDrag>(response) else {
            return;
        };
        let Some(pointer) = response.ctx.pointer_latest_pos() else {
            return;
        };
        let point = [
            (pointer.x - rect.min.x) / rect.width().max(1.0),
            (pointer.y - rect.min.y) / rect.height().max(1.0),
        ];
        let aspect = rect.width() / rect.height().max(1.0);
        let position = self.on_grid(self.drop_point(aspect, camera, point));
        let name = Path::new(&model.0)
            .file_stem()
            .map_or_else(|| "Model".into(), |stem| stem.to_string_lossy());
        self.create_component_object(
            ModelComponent::TYPE_NAME,
            &name,
            Transform3D {
                position: position.to_array(),
                ..Transform3D::default()
            },
            serde_json::json!({ "asset": model.0 }),
        );
    }

    /// Where the middle of the Scene view meets the world, for something made
    /// from a menu to stand.
    pub(super) fn looked_at(&self) -> Vec3 {
        // The middle is the middle whatever the view's shape.
        self.on_grid(self.drop_point(1.0, self.scene_camera(), [0.5, 0.5]))
    }

    /// The ground there, whatever stands on it.
    pub(super) fn ground_looked_at(&self) -> Vec3 {
        let camera = self.scene.world_camera(&self.world, self.scene_camera());
        let ground = camera.ok().flatten().map_or(Vec3::ZERO, |camera| {
            ground_under(camera.view_projection, [0.5, 0.5])
        });
        self.on_grid(ground)
    }

    /// `place`, or the grid corner nearest it. The 2D view has no ground.
    fn on_grid(&self, place: Vec3) -> Vec3 {
        if self.preferences.projection == CameraProjection::Flat {
            return place;
        }
        self.preferences.snapping.on_ground(place)
    }

    /// Where in the world something let go at a viewport point stands.
    fn drop_point(&self, aspect: f32, camera: CameraView, point: [f32; 2]) -> Vec3 {
        let Ok(Some(camera)) = self
            .scene
            .world_camera_for_viewport(&self.world, aspect, camera)
        else {
            return Vec3::ZERO;
        };
        let surface = self.scene.surface_under(
            &self.world,
            Some(self.model_animations()),
            camera.view_projection,
            point,
        );
        surface
            .ok()
            .flatten()
            .unwrap_or_else(|| ground_under(camera.view_projection, point))
    }
}

/// Where a viewport point meets the ground at height zero. A view level with
/// the ground, or of the sky, has none: then the plane a 2D scene is drawn in
/// for a view that faces it, or a little way in front.
fn ground_under(view_projection: Mat4, [x, y]: [f32; 2]) -> Vec3 {
    let inverse = view_projection.inverse();
    let at = |depth| inverse.project_point3(Vec3::new(x * 2.0 - 1.0, 1.0 - y * 2.0, depth));
    let (near, far) = (at(0.0), at(1.0));
    let along = (far - near).normalize_or_zero();
    let meets = |height: f32, fall: f32| {
        let distance = -height / fall;
        (0.0..=FURTHEST)
            .contains(&distance)
            .then(|| near + along * distance)
    };
    let point = meets(near.y, along.y)
        .or_else(|| {
            (along.y.abs() < 1e-4)
                .then(|| meets(near.z, along.z))
                .flatten()
        })
        .unwrap_or(near + along * IN_FRONT);
    if point.is_finite() { point } else { Vec3::ZERO }
}

#[cfg(test)]
mod tests {
    use sindri_render::{look_at, orthographic_projection, perspective_projection};

    use super::*;

    fn close(at: Vec3, to: Vec3) -> bool {
        at.abs_diff_eq(to, 1e-2)
    }

    #[test]
    fn a_model_lands_on_the_ground_or_in_front_of_the_view() {
        let lens = perspective_projection(1.0, 1.0, 0.1, 1000.0);
        let above = lens * look_at(Vec3::new(3.0, 5.0, 5.0), Vec3::X * 3.0, Vec3::Y);
        assert!(close(ground_under(above, [0.5, 0.5]), Vec3::X * 3.0));
        let up = lens * look_at(Vec3::Y, Vec3::new(0.0, 5.0, -4.0), Vec3::Y);
        let sky = ground_under(up, [0.5, 0.5]);
        assert!(sky.y > 1.0 && sky.distance(Vec3::Y) < 9.0, "{sky}");
    }

    /// The front view of a 2D scene never meets the ground, and must not send
    /// a drop off along it.
    #[test]
    fn a_flat_view_drops_onto_its_own_plane() {
        let flat = orthographic_projection(-8.0, 8.0, -8.0, 8.0, 0.1, 100.0)
            * look_at(Vec3::Z * 10.0, Vec3::ZERO, Vec3::Y);
        let at = ground_under(flat, [0.75, 0.25]);
        assert!(close(at, Vec3::new(4.0, 4.0, 0.0)), "{at}");
    }
}
