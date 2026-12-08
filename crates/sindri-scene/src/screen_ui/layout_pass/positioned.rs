//! CSS's positioned elements: an `absolute` child placed by its insets
//! inside its parent's padding box, and `translate()` moving an element
//! after layout. Offsets are from the parent's middle, up positive, as every
//! layout's are; CSS measures down, so the vertical sides turn over here.

use glam::Vec2;
use sindri_core::EntityId;

use super::{Context, Laid, UiBoxComponent, shown_children, size_of};
use crate::screen_ui::box_model::clean;

/// How far `translate()` moves an element of `size`, as an overlay offset.
pub(super) fn translation(own: &UiBoxComponent, size: [f32; 2]) -> Vec2 {
    let [across, down] = own.translate;
    let amount = |[length, share]: [f32; 2], extent: f32| {
        let moved = length + share * extent;
        if moved.is_finite() { moved } else { 0.0 }
    };
    Vec2::new(amount(across, size[0]), -amount(down, size[1]))
}

/// Places `parent`'s `absolute` children by their insets: each side given
/// puts the child's margin edge that far inside the parent's padding box,
/// lengths plus shares of that box. An axis with neither side given keeps
/// the position the scene gave it.
pub(super) fn place(scene: &Context<'_>, laid: &mut Laid, parent: EntityId, parent_size: [f32; 2]) {
    let border = scene.item(parent).border;
    let border = clean(border);
    // The padding box, as its edges from the parent's middle in CSS's
    // directions: left and top negative.
    let edges = [
        -parent_size[1] / 2.0 + border[0],
        parent_size[0] / 2.0 - border[1],
        parent_size[1] / 2.0 - border[2],
        -parent_size[0] / 2.0 + border[3],
    ];
    let room = [edges[1] - edges[3], edges[2] - edges[0]];
    for child in shown_children(scene.world, parent) {
        let own = scene.item(child);
        let moved = own.translate != [[0.0; 2]; 2];
        if !own.absolute || (own.inset == [None; 4] && !moved) {
            continue;
        }
        let mut size = size_of(scene.world, &laid.sizes, child);
        for axis in 0..2 {
            let share = own.percent_size[axis];
            if share > 0.0 && share.is_finite() {
                size[axis] = own.share_of(axis, share, room[axis]);
            }
        }
        let given = scene
            .world
            .get(child)
            .and_then(|data| data.transform_3d)
            .unwrap_or_default()
            .position;
        let margin = clean(own.margin);
        let length = |side: usize, axis: usize| {
            own.inset[side].map(|[length, share]| length + share * room[axis])
        };
        // Across: left wins over right, as CSS has it for left-to-right text.
        let left = match (length(3, 0), length(1, 0)) {
            (Some(left), _) => Some(edges[3] + left + margin[3]),
            (None, Some(right)) => Some(edges[1] - right - margin[1] - size[0]),
            (None, None) => None,
        };
        let top = match (length(0, 1), length(2, 1)) {
            (Some(top), _) => Some(edges[0] + top + margin[0]),
            (None, Some(bottom)) => Some(edges[2] - bottom - margin[2] - size[1]),
            (None, None) => None,
        };
        let x = left.map_or(given[0], |left| left + size[0] / 2.0);
        let y = top.map_or(given[1], |top| -(top + size[1] / 2.0));
        let offset = Vec2::new(x, y) + translation(&own, size);
        laid.offsets.insert(child, offset);
        laid.sizes.insert(child, size);
    }
}
