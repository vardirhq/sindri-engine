//! Turning the Scene view onto the selection, or onto everything.

use sindri_core::EntityId;
use sindri_scene::WorldExtent;

use crate::space::{EntitySpace, space_of};

use super::EditorApp;
use super::camera::{pan_to_centre, zoom_to_frame};

impl EditorApp {
    /// Frames the selection and everything under it, so a parent that draws
    /// nothing itself is framed by its children.
    pub(super) fn focus_selection(&mut self) {
        let extent = self
            .scene
            .extent_of(&self.world, Some(self.model_animations()), |entity| {
                self.selected_or_under(entity)
            });
        self.frame_extent(extent.ok().flatten());
    }

    pub(super) fn frame_everything(&mut self) {
        let extent = self
            .scene
            .extent_of(&self.world, Some(self.model_animations()), |entity| {
                space_of(&self.world, entity) == EntitySpace::World
            });
        self.frame_extent(extent.ok().flatten());
    }

    fn selected_or_under(&self, entity: EntityId) -> bool {
        let mut at = Some(entity);
        while let Some(entity) = at {
            if self.selection.all().contains(&entity) {
                return true;
            }
            at = self.world.get(entity).and_then(|data| data.parent);
        }
        false
    }

    /// Centres the view on `extent`, at a zoom that shows all of it.
    fn frame_extent(&mut self, extent: Option<WorldExtent>) {
        let Some(extent) = extent else {
            return;
        };
        self.viewport_zoom = zoom_for(extent, self.viewport_zoom);
        // The pan is measured in what the view frames, so after the zoom.
        let Ok(Some(camera)) = self.scene.world_camera(&self.world, self.scene_camera()) else {
            return;
        };
        self.viewport_pan = pan_to_centre(camera, self.viewport_pan, extent.centre());
    }
}

/// The zoom that fits `extent`, or the one there is for a lone point. Something
/// whose size is not known is never zoomed in on, only out from.
fn zoom_for(extent: WorldExtent, zoom: f32) -> f32 {
    /// Room left around it, some of which the panels cover.
    const MARGIN: f32 = 1.25;
    let radius = extent.radius();
    if radius <= f32::EPSILON {
        return zoom;
    }
    let fitted = zoom_to_frame(radius * 2.0 * MARGIN);
    if extent.whole {
        fitted
    } else {
        fitted.min(zoom)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    fn extent(half: f32, whole: bool) -> WorldExtent {
        WorldExtent {
            low: Vec3::splat(-half),
            high: Vec3::splat(half),
            whole,
        }
    }

    #[test]
    fn a_view_zooms_to_fit_and_never_in_on_an_unknown_size() {
        let near = |zoom: f32, wanted: f32| assert!((zoom - wanted).abs() < 1e-4, "{zoom}");
        near(zoom_for(extent(0.0, true), 3.0), 3.0);
        let small = zoom_for(extent(0.5, true), 1.0);
        assert!(small > 1.0);
        near(zoom_for(extent(1.0, true), 1.0), small / 2.0);
        near(zoom_for(extent(0.5, false), 1.0), 1.0);
        assert!(zoom_for(extent(50.0, false), 1.0) < 0.1);
    }
}
