//! Handles that size the selected 3D collider's pieces by dragging.
//!
//! The outlines are drawn with the other shape gizmos. A handle sits on each
//! face of a box, and around a sphere and a capsule. It is dragged along the
//! line it sits on, so the view may be from any side. The
//! opposite face of a box, or end of a capsule, stays where it is, and a whole
//! drag is one undo step.

use eframe::egui::{self, Color32, LayerId, Order, Pos2, Rect, Response, Stroke};
use glam::{Mat4, Quat, Vec2, Vec3};
use serde_json::{Value, json};
use sindri_core::{CommandBuffer, EntityId, SceneComponent, WorldCommand};
use sindri_scene::{
    Collider3d, Collider3dComponent, ColliderShape3d, PhysicsPose3d, placed_collider3d,
};

use super::EditorApp;
use super::collider_gizmo::COLLIDER_GREEN;
use super::projection::project_point;
use crate::gizmo::along_axis;

const LAYER: &str = "sindri-collider3d-handles";
const DRAG: &str = "sindri-collider3d-drag";

/// How near a press has to land to take a handle, in points.
const HANDLE_REACH: f32 = 8.0;
const HANDLE_SIZE: f32 = 7.0;

/// The smallest a piece may be dragged down to, in world units.
const SMALLEST: f32 = 0.02;

/// The side of a piece a handle sits on: which of its own axes, and which way.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Side {
    axis: usize,
    sign: f32,
}

impl Side {
    const ALL: [Self; 6] = {
        [
            Self { axis: 0, sign: 1.0 },
            Self {
                axis: 0,
                sign: -1.0,
            },
            Self { axis: 1, sign: 1.0 },
            Self {
                axis: 1,
                sign: -1.0,
            },
            Self { axis: 2, sign: 1.0 },
            Self {
                axis: 2,
                sign: -1.0,
            },
        ]
    };

    fn way(self) -> Vec3 {
        Vec3::AXES[self.axis] * self.sign
    }

    /// How far out from the middle of `shape` its edge is on this side.
    fn reach(self, shape: ColliderShape3d) -> f32 {
        match shape {
            ColliderShape3d::Box { half_extents } => half_extents[self.axis],
            ColliderShape3d::Sphere { radius } => radius,
            ColliderShape3d::Capsule {
                half_height,
                radius,
            } => {
                if self.axis == 1 {
                    half_height + radius
                } else {
                    radius
                }
            }
        }
    }
}

/// `shape` with the edge on `side` dragged out to `to` from its middle, and
/// how far that moved the middle, outwards.
fn resized(shape: ColliderShape3d, side: Side, to: f32) -> (ColliderShape3d, f32) {
    match shape {
        ColliderShape3d::Box { mut half_extents } => {
            let half = half_extents[side.axis];
            let to = to.max(SMALLEST - half);
            half_extents[side.axis] = f32::midpoint(to, half);
            let shape = ColliderShape3d::Box { half_extents };
            (shape, (to - half) / 2.0)
        }
        ColliderShape3d::Sphere { .. } => {
            let radius = to.max(SMALLEST);
            (ColliderShape3d::Sphere { radius }, 0.0)
        }
        ColliderShape3d::Capsule {
            half_height,
            radius,
        } => {
            if side.axis == 1 {
                // The other end stays put, so a character's feet stay on the
                // ground while its head is dragged.
                let was = half_height + radius;
                let half_height = (f32::midpoint(to, was) - radius).max(SMALLEST);
                let shape = ColliderShape3d::Capsule {
                    half_height,
                    radius,
                };
                return (shape, half_height + radius - was);
            }
            let radius = to.max(SMALLEST);
            let shape = ColliderShape3d::Capsule {
                half_height,
                radius,
            };
            (shape, 0.0)
        }
    }
}

/// A piece being dragged, as it was when the drag began: as it is authored,
/// and as its entity's scale and place in the world make it.
#[derive(Clone, Copy, Debug)]
struct Held {
    entity: EntityId,
    piece: usize,
    side: Side,
    authored: Collider3d,
    placed: Collider3d,
    pose: PhysicsPose3d,
    scale: Vec3,
}

impl Held {
    fn body(&self) -> Quat {
        Quat::from_array(self.pose.rotation).normalize()
    }

    fn middle(&self) -> Vec3 {
        Vec3::from_array(self.pose.position) + self.body() * Vec3::from_array(self.placed.offset)
    }

    /// The way out from the middle to the handle, in the world.
    fn way(&self) -> Vec3 {
        self.body() * Quat::from_array(self.placed.rotation).normalize() * self.side.way()
    }

    fn at(&self) -> Vec3 {
        self.middle() + self.way() * self.side.reach(self.placed.shape)
    }

    /// The shape and offset to author so that the handle is `to` out from
    /// where the middle was, in world units.
    fn dragged(&self, to: f32) -> (ColliderShape3d, [f32; 3]) {
        let (next, shift) = resized(self.placed.shape, self.side, to);
        // The entity's scale stretched the authored sizes into the placed
        // ones, each by its own amount, and what was not dragged is kept to
        // the digit.
        let unscaled = |authored: f32, was: f32, now: f32| {
            if (was - now).abs() <= f32::EPSILON {
                authored
            } else {
                authored * now / was
            }
        };
        let shape = match (self.authored.shape, self.placed.shape, next) {
            (
                ColliderShape3d::Box { half_extents },
                ColliderShape3d::Box { half_extents: was },
                ColliderShape3d::Box { half_extents: now },
            ) => ColliderShape3d::Box {
                half_extents: std::array::from_fn(|axis| {
                    unscaled(half_extents[axis], was[axis], now[axis])
                }),
            },
            (
                ColliderShape3d::Sphere { radius },
                ColliderShape3d::Sphere { radius: was },
                ColliderShape3d::Sphere { radius: now },
            ) => ColliderShape3d::Sphere {
                radius: unscaled(radius, was, now),
            },
            (
                ColliderShape3d::Capsule {
                    half_height,
                    radius,
                },
                ColliderShape3d::Capsule {
                    half_height: tall,
                    radius: wide,
                },
                ColliderShape3d::Capsule {
                    half_height: taller,
                    radius: wider,
                },
            ) => ColliderShape3d::Capsule {
                half_height: unscaled(half_height, tall, taller),
                radius: unscaled(radius, wide, wider),
            },
            (authored, ..) => authored,
        };
        let turned = Quat::from_array(self.placed.rotation).normalize() * self.side.way();
        let offset = Vec3::from_array(self.authored.offset) + turned * shift / self.scale;
        (shape, offset.to_array())
    }
}

impl EditorApp {
    /// Every handle of the selected entity's authored 3D collider.
    fn collider3d_handles(&self) -> Vec<Held> {
        let Some(entity) = self.selection.primary() else {
            return Vec::new();
        };
        let components = self.scene.components();
        let authored = components.get::<Collider3dComponent>(&self.world, entity);
        let (Ok(Some(authored)), Some((pose, placed))) =
            (authored, placed_collider3d(&self.world, components, entity))
        else {
            return Vec::new();
        };
        let scale = self.world.world_transform(entity).unwrap_or_default().scale;
        authored
            .0
            .iter()
            .zip(placed)
            .enumerate()
            .flat_map(|(piece, (authored, placed))| {
                Side::ALL.map(|side| Held {
                    entity,
                    piece,
                    side,
                    authored: *authored,
                    placed,
                    pose,
                    scale: Vec3::from_array(scale),
                })
            })
            .collect()
    }

    /// Draws the selected 3D collider's handles, and lets them be dragged.
    ///
    /// Returns whether a handle has the pointer, so the move gizmo and the
    /// camera leave the drag alone.
    pub(super) fn collider3d_overlay(
        &mut self,
        context: &egui::Context,
        response: &Response,
        blocked: bool,
    ) -> bool {
        let handles = self.collider3d_handles();
        let rect = response.rect;
        let aspect = rect.width() / rect.height().max(1.0);
        let camera = self
            .scene
            .world_camera_for_viewport(&self.world, aspect, self.scene_camera());
        let (Ok(Some(camera)), false) = (camera, handles.is_empty()) else {
            context.data_mut(|data| data.remove::<Held>(egui::Id::unique(DRAG)));
            return false;
        };
        let seen: Vec<(Held, Pos2)> = handles
            .into_iter()
            .filter_map(|held| {
                project_point(rect, camera.view_projection, held.at()).map(|at| (held, at))
            })
            .collect();
        let painter = context
            .layer_painter(LayerId::new(Order::Background, egui::Id::unique(LAYER)))
            .with_clip_rect(rect);
        for (_, at) in &seen {
            painter.rect(
                Rect::from_center_size(*at, egui::vec2(HANDLE_SIZE, HANDLE_SIZE)),
                1.0,
                COLLIDER_GREEN,
                Stroke::new(1.0, Color32::BLACK),
                egui::StrokeKind::Middle,
            );
        }
        self.drag_collider3d(context, response, blocked, &seen, camera.view_projection)
    }

    fn drag_collider3d(
        &mut self,
        context: &egui::Context,
        response: &Response,
        blocked: bool,
        handles: &[(Held, Pos2)],
        view_projection: Mat4,
    ) -> bool {
        let id = egui::Id::unique(DRAG);
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        // Where the press began decides which handle it took: by the time a
        // drag is recognised the pointer may be off it.
        let pressed = context
            .input(|input| input.pointer.press_origin())
            .or(pointer);
        let near = pressed.and_then(|pointer| {
            handles
                .iter()
                .map(|(held, at)| (held, at.distance(pointer)))
                .filter(|(_, away)| *away <= HANDLE_REACH)
                .min_by(|left, right| left.1.total_cmp(&right.1))
                .map(|(held, _)| *held)
        });
        let mut drag = context.data(|data| data.get_temp::<Held>(id));
        if drag.is_none()
            && !blocked
            && self.world_editable()
            && response.drag_started_by(egui::PointerButton::Primary)
        {
            drag = near;
        }
        let selected = self.selection.primary();
        let Some(held) = drag.filter(|held| Some(held.entity) == selected) else {
            context.data_mut(|data| data.remove::<Held>(id));
            return near.is_some() && !blocked;
        };
        if response.dragged_by(egui::PointerButton::Primary)
            && let Some(pointer) = pointer
        {
            let rect = response.rect;
            let to = along_axis(
                view_projection,
                Vec2::new(pointer.x - rect.min.x, pointer.y - rect.min.y),
                Vec2::new(rect.width(), rect.height()),
                held.middle(),
                held.way(),
            );
            if let Some(to) = to.filter(|to| to.is_finite()) {
                let (shape, offset) = held.dragged(to);
                self.write_collider3d(&held, shape, offset);
            }
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            context.data_mut(|data| data.remove::<Held>(id));
        } else {
            context.data_mut(|data| data.insert_temp(id, held));
        }
        true
    }

    /// Writes one piece's shape and offset, keeping everything else as it is
    /// authored, merged into one undo step for the whole drag.
    fn write_collider3d(&mut self, held: &Held, shape: ColliderShape3d, offset: [f32; 3]) {
        let payload = self
            .world
            .get(held.entity)
            .and_then(|data| data.components.get(Collider3dComponent::TYPE_NAME))
            .cloned();
        let Some(payload) = payload.and_then(|mut payload| {
            set_piece(&mut payload, held.piece, shape, offset)?;
            Some(payload)
        }) else {
            return;
        };
        let mut buffer = CommandBuffer::new();
        buffer.push(WorldCommand::SetComponent {
            entity: held.entity,
            type_name: Collider3dComponent::TYPE_NAME.to_owned(),
            payload,
        });
        let transaction = buffer
            .into_transaction("Resize collider")
            .merging(format!("collider3d-handle:{}", held.entity.index()));
        if let Err(error) = self.apply_edit(transaction) {
            self.report(error.to_string());
        }
    }
}

/// Sets a piece in either way a collider is written: a list, or one alone.
fn set_piece(
    payload: &mut Value,
    piece: usize,
    shape: ColliderShape3d,
    offset: [f32; 3],
) -> Option<()> {
    let piece = if payload.get("pieces").is_some() {
        payload.get_mut("pieces")?.get_mut(piece)?
    } else {
        payload
    };
    let fields = piece.as_object_mut()?;
    fields.insert("shape".to_owned(), serde_json::to_value(shape).ok()?);
    fields.insert("offset".to_owned(), json!(offset));
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(shape: ColliderShape3d, side: Side, scale: Vec3) -> Held {
        let authored = Collider3d {
            shape,
            ..Collider3d::sphere(1.0)
        };
        let placed = Collider3dComponent(vec![authored]).scaled(scale.to_array());
        Held {
            entity: sindri_core::World::default().next_handle(),
            piece: 0,
            side,
            authored,
            placed: placed.unwrap()[0],
            pose: PhysicsPose3d::default(),
            scale,
        }
    }

    const UP: Side = Side { axis: 1, sign: 1.0 };
    const LEFT: Side = Side {
        axis: 0,
        sign: -1.0,
    };

    #[test]
    fn a_dragged_face_leaves_the_opposite_one_where_it_was() {
        let half_extents = [0.5; 3];
        let block = ColliderShape3d::Box { half_extents };
        let held = held(block, LEFT, Vec3::new(4.0, 1.0, 2.0));
        assert!(held.at().abs_diff_eq(Vec3::new(-2.0, 0.0, 0.0), 1e-6));
        // From two out to six: the right face stays at two.
        let (shape, offset) = held.dragged(6.0);
        assert_eq!(
            shape,
            ColliderShape3d::Box {
                half_extents: [1.0, 0.5, 0.5]
            }
        );
        // In the entity's own units, where one is four in the world.
        assert!(Vec3::from_array(offset).abs_diff_eq(Vec3::new(-0.5, 0.0, 0.0), 1e-6));

        let (squashed, _) = held.dragged(-50.0);
        let ColliderShape3d::Box { half_extents } = squashed else {
            panic!("still a box")
        };
        assert!(half_extents[0] > 0.0 && half_extents[0] < 0.01);
    }

    #[test]
    fn round_shapes_resize() {
        let twice = Vec3::splat(2.0);
        let ball = held(ColliderShape3d::Sphere { radius: 0.5 }, LEFT, twice);
        let (shape, offset) = ball.dragged(3.0);
        assert_eq!(shape, ColliderShape3d::Sphere { radius: 1.5 });
        assert_eq!(Vec3::from_array(offset), Vec3::ZERO);

        let capsule = ColliderShape3d::Capsule {
            half_height: 1.0,
            radius: 0.5,
        };
        // From three up to five, with the bottom still three down.
        let (taller, offset) = held(capsule, UP, twice).dragged(5.0);
        assert!(Vec3::from_array(offset).abs_diff_eq(Vec3::Y * 0.5, 1e-6));
        assert_eq!(
            taller,
            ColliderShape3d::Capsule {
                half_height: 1.5,
                radius: 0.5
            }
        );
        let (wider, _) = held(capsule, LEFT, twice).dragged(2.0);
        assert_eq!(
            wider,
            ColliderShape3d::Capsule {
                half_height: 1.0,
                radius: 1.0
            }
        );
    }

    #[test]
    fn a_write_keeps_what_it_does_not_change() {
        let ball = ColliderShape3d::Sphere { radius: 2.0 };
        let mut listed = json!({ "pieces": [{ "a": 1 }, { "friction": 0.9 }] });
        set_piece(&mut listed, 1, ball, [1.0, 0.0, 0.0]).unwrap();
        assert_eq!(listed["pieces"][0], json!({ "a": 1 }));
        assert_eq!(listed["pieces"][1]["friction"], json!(0.9));
        assert_eq!(listed["pieces"][1]["shape"]["radius"], json!(2.0));
        let mut alone = json!({ "sensor": true });
        set_piece(&mut alone, 0, ball, [0.0; 3]).unwrap();
        assert_eq!(alone["sensor"], json!(true));
        assert_eq!(alone["shape"]["shape"], json!("sphere"));
    }
}
