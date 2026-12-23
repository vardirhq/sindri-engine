//! A 3D collider's fit-to-model button.
//!
//! One press sizes the collider around what its object draws, and everything
//! under it, as it stands in the Scene view. The kind of shape is kept.

use std::collections::BTreeMap;

use eframe::egui;
use glam::Vec3;
use serde_json::{Value, json};
use sindri_core::{EntityId, SceneComponent, World};
use sindri_scene::{Collider3dComponent, ColliderShape3d, ModelAnimations, SceneExtractor};

use crate::ui::widgets::button::{self, Intent};

pub(super) const TYPE_NAME: &str = Collider3dComponent::TYPE_NAME;

/// The low and high corners of a box, in the entity's own space.
pub(in crate::native::inspector_panel) type Room = [Vec3; 2];

/// The room the entity's picture takes up, if it has a 3D collider to fit.
pub(in crate::native::inspector_panel) fn room(
    scene: &SceneExtractor,
    world: &World,
    animations: &ModelAnimations,
    entity: EntityId,
    components: &BTreeMap<String, Value>,
) -> Option<Room> {
    components.get(TYPE_NAME)?;
    let drawn = scene
        .drawn_around(world, Some(animations), entity)
        .ok()
        .flatten()?;
    Some([drawn.low, drawn.high])
}

/// Draws the button for a collider of one piece, and fits it when pressed.
pub(super) fn fit_button(ui: &mut egui::Ui, payload: &mut Value, room: Option<Room>) {
    let Some(room) = room else {
        return;
    };
    let Ok(collider) = serde_json::from_value::<Collider3dComponent>(payload.clone()) else {
        return;
    };
    // Which of several pieces should cover what is not a question one button
    // can answer.
    let [piece] = collider.0.as_slice() else {
        return;
    };
    if button::labelled(
        ui,
        "Fit to model",
        Intent::Normal,
        "Sizes the collider around everything this object and its children draw",
    )
    .clicked()
    {
        fit(payload, piece.shape, room);
    }
}

/// Lays a shape of the same kind as `shape` around `room`.
fn fit(payload: &mut Value, shape: ColliderShape3d, [low, high]: Room) {
    /// Something flat, such as a plane, still needs a thickness.
    const THINNEST: f32 = 0.01;
    let half = ((high - low) / 2.0).max(Vec3::splat(THINNEST));
    let shape = match shape {
        ColliderShape3d::Box { .. } => ColliderShape3d::Box {
            half_extents: half.to_array(),
        },
        ColliderShape3d::Sphere { .. } => ColliderShape3d::Sphere {
            radius: half.max_element(),
        },
        ColliderShape3d::Capsule { .. } => {
            let radius = half.x.max(half.z);
            ColliderShape3d::Capsule {
                half_height: (half.y - radius).max(THINNEST),
                radius,
            }
        }
    };
    let piece = match payload.get_mut("pieces") {
        Some(pieces) => pieces.get_mut(0),
        None => Some(payload),
    };
    if let Some(fields) = piece.and_then(Value::as_object_mut)
        && let Ok(shape) = serde_json::to_value(shape)
    {
        fields.insert("shape".to_owned(), shape);
        fields.insert("offset".to_owned(), json!(((low + high) / 2.0).to_array()));
        fields.insert("rotation".to_owned(), json!([0.0, 0.0, 0.0, 1.0]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Room = [Vec3::new(-0.5, 0.0, -0.25), Vec3::new(0.5, 3.0, 0.25)];

    fn fitted(shape: ColliderShape3d, room: Room) -> Value {
        let mut payload = json!({ "pieces": [{ "friction": 0.9 }] });
        fit(&mut payload, shape, room);
        payload["pieces"][0].clone()
    }

    #[test]
    fn a_fit_keeps_the_kind_of_shape_and_everything_else() {
        let capsule = ColliderShape3d::Capsule {
            half_height: 1.0,
            radius: 1.0,
        };
        let piece = fitted(capsule, ROOM);
        assert_eq!(piece["friction"], json!(0.9));
        assert_eq!(piece["offset"], json!([0.0, 1.5, 0.0]));
        let wanted = json!({ "shape": "capsule", "half_height": 1.0, "radius": 0.5 });
        assert_eq!(piece["shape"], wanted);

        let ball = fitted(ColliderShape3d::Sphere { radius: 9.0 }, ROOM);
        assert_eq!(ball["shape"], json!({ "shape": "sphere", "radius": 1.5 }));
    }

    #[test]
    fn something_flat_gets_a_thickness() {
        let block = ColliderShape3d::Box {
            half_extents: [1.0; 3],
        };
        let piece = fitted(
            block,
            [Vec3::new(-2.0, 0.0, -2.0), Vec3::new(2.0, 0.0, 2.0)],
        );
        let thin = piece["shape"]["half_extents"][1].as_f64().unwrap();
        assert!(thin > 0.0 && thin < 0.02);
    }
}
