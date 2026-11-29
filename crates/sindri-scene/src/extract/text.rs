//! `sindri.ui.text`, laid out into the frame.

use super::clip_runs::ClipRuns;

use sindri_core::World;
use sindri_render::{
    ExtractedFrame, FrameCamera, FrameCommand, FramePass, RenderLayer, RenderStage, TextError,
    TextInstance,
};

/// How tall the overlay is in its own units.
///
/// Two, centred on the origin, whatever the viewport is — the same two a screen
/// element's transform is placed in. A font size is a share of this.
const OVERLAY_HEIGHT: f32 = 2.0;

use crate::UiTextComponent;

use crate::screen_ui::UiHierarchy;

use super::camera::{OverlayPlacement, ResolvedCameras};
use super::{SceneExtractError, SceneExtractor};

/// How much wider than its box a laid-out text may run before it wraps:
/// far under a pixel, but over the rounding of shaping its own measure.
const WRAP_SLACK: f32 = 1e-3;

impl SceneExtractor {
    pub(super) fn push_text(
        &self,
        world: &World,
        cameras: &ResolvedCameras,
        hierarchy: &UiHierarchy,
        frame: &mut ExtractedFrame,
    ) -> Result<(), SceneExtractError> {
        let texts = self.components.query::<UiTextComponent>(world)?;
        if texts.is_empty() {
            return Ok(());
        }
        // Screen-space projection is viewport-owned. The Option shape remains
        // shared with world-camera resolution, but every resolver constructs
        // this value rather than looking for a scene camera entity.
        let overlay = cameras
            .overlay
            .expect("every resolved view includes screen-space projection");
        let extent = cameras
            .overlay_extent
            .expect("every resolved view includes screen-space extent");
        let placement = OverlayPlacement::new(extent);
        let mut layers: ClipRuns<i32, TextInstance> = ClipRuns::new();
        let insets: std::collections::BTreeMap<_, _> = self
            .components
            .query::<crate::UiBoxComponent>(world)?
            .into_iter()
            .filter(|(_, own)| own.fit_content.iter().any(|fits| *fits))
            .map(|(entity, own)| (entity, own.inset()))
            .collect();

        let viewport = frame.viewport();
        for (entity, text) in texts {
            if !world.is_active(entity) {
                continue;
            }
            // Taller than the whole screen is not a size anyone wants; it is a
            // pixel count typed where a share of the screen goes, which is the
            // mistake this unit invites and the one worth naming.
            if text.font_size > OVERLAY_HEIGHT {
                return Err(SceneExtractError::Text(TextError::InvalidFontSize(
                    text.font_size,
                )));
            }
            // Overlay units the whole way through. Text used to be converted to
            // viewport pixels here, because it was drawn by a pass that had no
            // camera; now it is quads like everything else, so the frame carries
            // the same units the scene authored and the pass's camera does the
            // rest.
            let placed = hierarchy.placement_or(entity, text.anchor);
            let position = placement.origin(placed);
            // A text a layout sized wraps and aligns its lines inside the
            // width it was given, as CSS's lines do inside their box.
            let mut text = text;
            // Only text sized as CSS sizes it, to its content, so a scene's
            // own bounds stay what it wrote.
            if let (Some(size), Some(inset)) = (placed.size, insets.get(&entity)) {
                // A hair wider than the box: a line measured to fill it
                // exactly must not wrap on the shaper's rounding.
                text.bounds[0] = (size.x.abs() - inset[1] - inset[3]).max(0.0) + WRAP_SLACK;
            }
            #[allow(clippy::cast_precision_loss)]
            let pixels_high = (viewport.height as f32).max(1.0);
            layers.push(
                text.layer,
                hierarchy.clip_pixels_through(
                    world,
                    entity,
                    crate::ScreenExtent::new(extent.half_extent.x, extent.half_extent.y),
                    overlay.view_projection,
                    [viewport.width, viewport.height],
                ),
                text.instance(position.to_array())?.with_pixel_rows(
                    2.0 * extent.half_extent.y / pixels_high,
                    extent.center.y + extent.half_extent.y,
                ),
            );
        }

        for (layer, clip, instances) in layers.into_runs() {
            frame.push(
                FramePass::new(
                    RenderStage::Overlay,
                    RenderLayer(layer),
                    FrameCamera {
                        view_projection: overlay.view_projection,
                        position: glam::Vec3::ZERO,
                    },
                    FrameCommand::Text {
                        depth: sindri_render::SpriteDepth::Ignore,
                        instances,
                    },
                )
                .with_clip(clip),
            );
        }
        Ok(())
    }
}
