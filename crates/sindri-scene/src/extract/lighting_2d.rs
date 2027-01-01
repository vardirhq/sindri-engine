//! The 2D lights a frame is drawn with, and the shadows they cast.
//!
//! Gathered once per frame: the environment says whether 2D lighting is on and
//! what the dark is, every active `sindri.light2d` is a light, and for lights
//! that cast shadows every active occluder's edges, in world space, become one
//! polar shadow map per light. The frame carries at most
//! [`MAX_LIGHTS_2D`] lights, the ones nearest the camera.

use std::sync::Arc;

use glam::{Mat4, Vec3};
use sindri_core::{ComponentSchemaRegistry, EntityId, SceneComponent, World};
use sindri_render::{
    Clouds2d, Light2d, Light2dShadow, LightCone2d, Lighting2d, MAX_LIGHTS_2D, Sight2d,
    shadow_map_2d, shadow_maps_2d,
};

use super::camera::ResolvedCameras;
use super::{SceneExtractError, SceneExtractor, transform_matrix};
use crate::{
    Light2dComponent, Light2dError, Light2dOccluderComponent, OccluderShape, Sight2dComponent,
    TilemapCollider2dComponent, TilemapComponent, components::outline,
};

/// How much a frame's lighting costs to draw.
///
/// `Full` is what a scene asks for. `Reduced` is for hardware that cannot keep up: the frame
/// carries the [`REDUCED_LIGHTS_2D`] lights nearest the camera, and a light with an emitting
/// area casts the shadow of a point instead of five, which is a fifth of the shadow work on
/// the CPU and in every lit pixel. Shadows stay where they are; only their penumbra goes.
/// A 3D world drawn with several samples a pixel is drawn with one, its edges smoothed after.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightingQuality {
    #[default]
    Full,
    Reduced,
}

/// The most lights a `Reduced` frame carries.
pub const REDUCED_LIGHTS_2D: usize = 8;

impl SceneExtractor {
    /// The frame's 2D lighting, or `None` when the environment has it off.
    pub(super) fn lighting_2d(
        &self,
        world: &World,
        cameras: &ResolvedCameras,
        seconds: f32,
    ) -> Result<Option<Lighting2d>, SceneExtractError> {
        let Some(environment) = self.environment(world)? else {
            return Ok(None);
        };
        if !environment.lighting_2d.enabled {
            return Ok(None);
        }
        let mut lights = self.lights_2d(world, seconds)?;
        // The camera's own position, from the inverse of where it looks from.
        let eye = cameras
            .world
            .map_or(Vec3::ZERO, |camera| camera.view.inverse().w_axis.truncate());
        // A light whose reach does not touch the view changes no pixel, so the
        // frame's few slots go to those that do, nearest first; one only near
        // the camera no longer takes a slot from one on screen.
        let reaches_view = |light: &Light2d| {
            cameras.world.is_none_or(|camera| {
                let [x, y] = light.position;
                super::frustum::rect_in_view(
                    [x - light.radius, y - light.radius],
                    [x + light.radius, y + light.radius],
                    0.0,
                    camera.view_projection,
                )
            })
        };
        lights.sort_by(|a, b| {
            let near = |light: &Light2d| {
                (light.position[0] - eye.x).hypot(light.position[1] - eye.y) - light.radius
            };
            reaches_view(b)
                .cmp(&reaches_view(a))
                .then_with(|| near(a).total_cmp(&near(b)))
        });
        lights.truncate(MAX_LIGHTS_2D);
        if self.lighting_quality == LightingQuality::Reduced {
            lights.truncate(REDUCED_LIGHTS_2D);
            for light in &mut lights {
                if let Some(shadow) = &mut light.shadow {
                    shadow.source_radius = 0.0;
                }
            }
        }
        let viewer = self.viewer_2d(world)?;
        let edges = if viewer.is_some() || lights.iter().any(|light| light.shadow.is_some()) {
            self.occluder_edges(world)?
        } else {
            Vec::new()
        };
        if lights.iter().any(|light| light.shadow.is_some()) {
            let mut cache = self.shadow_maps.borrow_mut();
            for light in &mut lights {
                if let Some(shadow) = &mut light.shadow {
                    // Only the edges within its reach: a map's worth of walls
                    // and trees is otherwise measured for every sample of
                    // every light.
                    let reach = light.radius + shadow.source_radius;
                    let near = edges_within(&edges, light.position, reach);
                    // The same map as last frame while nothing it is built
                    // from has moved: a lamp post's, almost always.
                    shadow.map = cache.map(
                        light.position,
                        light.radius,
                        shadow.source_radius,
                        &near,
                        || {
                            shadow_maps_2d(
                                light.position,
                                light.radius,
                                shadow.source_radius,
                                &near,
                            )
                        },
                    );
                }
            }
            cache.finish_frame();
        }
        let sight = viewer.map(|(position, viewer)| {
            // A viewer that sees as far as there is still stops at what is nearer
            // than a very long way.
            let reaching = if viewer.radius > 0.0 {
                viewer.radius
            } else {
                1.0e4
            };
            Sight2d {
                position,
                radius: viewer.radius,
                unseen: viewer.unseen,
                reach: viewer.reach,
                map: Arc::from(shadow_map_2d(position, reaching, &edges)),
            }
        });
        let clouds = environment.lighting_2d.clouds.map(|clouds| Clouds2d {
            cover: clouds.cover.clamp(0.0, 1.0),
            size: clouds.size.max(0.01),
            darkness: clouds.darkness.clamp(0.0, 1.0),
            drift: clouds.wind.map(|speed| speed * seconds),
        });
        Ok(Some(Lighting2d {
            clouds,
            ambient: environment.lighting_2d.ambient,
            lights,
            sight,
        }))
    }

    /// Where the first enabled viewer in the world stands, and what it sees.
    fn viewer_2d(
        &self,
        world: &World,
    ) -> Result<Option<([f32; 2], Sight2dComponent)>, SceneExtractError> {
        for (entity, viewer) in self.components.query::<Sight2dComponent>(world)? {
            if !world.is_active(entity) || !viewer.enabled {
                continue;
            }
            let viewer = match viewer.validate() {
                Ok(viewer) => viewer,
                Err(error) => {
                    self.refuse(entity, Sight2dComponent::TYPE_NAME, error)?;
                    continue;
                }
            };
            let position = world.world_transform(entity).unwrap_or_default().position;
            return Ok(Some(([position[0], position[1]], viewer)));
        }
        Ok(None)
    }

    /// Every active, enabled light in the world, shadows not yet cast.
    fn lights_2d(&self, world: &World, seconds: f32) -> Result<Vec<Light2d>, SceneExtractError> {
        let (mut lights, refused) = gather_lights(&self.components, world, Some(seconds))?;
        for (entity, error) in refused {
            self.refuse(entity, Light2dComponent::TYPE_NAME, error)?;
        }
        // One that is out lights nothing, and would still be worked out at every
        // pixel in its reach, in a place one that is lit could have had.
        lights.retain(|light| light.color.iter().any(|channel| *channel > 0.0));
        Ok(lights)
    }

    /// Every active occluder's edges, in world space.
    fn occluder_edges(&self, world: &World) -> Result<Vec<[[f32; 2]; 2]>, SceneExtractError> {
        let (edges, refused) = gather_edges(&self.components, world)?;
        for (entity, error) in refused {
            self.refuse(entity, Light2dOccluderComponent::TYPE_NAME, error)?;
        }
        Ok(edges)
    }

    /// Strictly, a component the engine cannot use fails the frame; tolerantly
    /// it is recorded against its entity and passed over.
    fn refuse(
        &self,
        entity: EntityId,
        type_name: &'static str,
        error: Light2dError,
    ) -> Result<(), SceneExtractError> {
        if self.tolerant() {
            self.record(entity, type_name, &error);
            Ok(())
        } else {
            Err(SceneExtractError::Light2d(error))
        }
    }
}

/// What was gathered, and the entities whose component could not be used.
pub(crate) type Gathered<T> = (Vec<T>, Vec<(EntityId, Light2dError)>);

/// Every active, enabled light, shadows not yet cast, and the lights that
/// could not be used.
/// The edges any part of which could lie within `reach` of `center`: a box
/// test, so it keeps a few that are not and never drops one that is.
fn edges_within(edges: &[[[f32; 2]; 2]], center: [f32; 2], reach: f32) -> Vec<[[f32; 2]; 2]> {
    edges
        .iter()
        .filter(|[a, b]| {
            a[0].min(b[0]) <= center[0] + reach
                && a[0].max(b[0]) >= center[0] - reach
                && a[1].min(b[1]) <= center[1] + reach
                && a[1].max(b[1]) >= center[1] - reach
        })
        .copied()
        .collect()
}

///
/// At `seconds`, a flickering light is as bright as it is then; without, as
/// bright as it steadily is.
pub(crate) fn gather_lights(
    components: &ComponentSchemaRegistry,
    world: &World,
    seconds: Option<f32>,
) -> Result<Gathered<Light2d>, SceneExtractError> {
    let mut lights = Vec::new();
    let mut refused = Vec::new();
    // Every light part: a lamp's beam and its halo are two lights.
    for (entity, _, light) in components.query_parts::<Light2dComponent>(world)? {
        if !world.is_active(entity) || !light.enabled {
            continue;
        }
        let light = match light.validate() {
            Ok(light) => light,
            Err(error) => {
                refused.push((entity, error));
                continue;
            }
        };
        let position = light.world_position(world.world_transform(entity).unwrap_or_default());
        let bright = seconds.map_or(1.0, |at| light.flickered(at, entity.to_bits()));
        lights.push(Light2d {
            position,
            height: light.height,
            radius: light.radius,
            falloff: light.falloff,
            color: light.radiance().map(|channel| channel * bright),
            shadow: light.shadows.then(|| Light2dShadow {
                reach: light.shadow_reach,
                source_radius: light.shadow_source_radius,
                map: Arc::from([]),
            }),
            cone: light
                .cone()
                .map(|(direction, angle, softness)| LightCone2d::new(direction, angle, softness)),
        });
    }
    Ok((lights, refused))
}

/// Every active occluder's edges, in world space, and the occluders that
/// could not be used.
pub(crate) fn gather_edges(
    components: &ComponentSchemaRegistry,
    world: &World,
) -> Result<Gathered<[[f32; 2]; 2]>, SceneExtractError> {
    let mut edges = Vec::new();
    let mut refused = Vec::new();
    for (entity, occluder) in components.query::<Light2dOccluderComponent>(world)? {
        if !world.is_active(entity) || !occluder.enabled {
            continue;
        }
        let local = match local_occluder_edges(world, entity, &occluder) {
            Ok(local) => local,
            Err(error) => {
                refused.push((entity, error));
                continue;
            }
        };
        let matrix = transform_matrix(world.world_transform(entity).unwrap_or_default());
        edges.extend(
            local
                .into_iter()
                .map(|edge| edge.map(|point| placed(matrix, point))),
        );
    }
    Ok((edges, refused))
}

fn placed(matrix: Mat4, [x, y]: [f32; 2]) -> [f32; 2] {
    let point = matrix.transform_point3(Vec3::new(x, y, 0.0));
    [point.x, point.y]
}

/// An occluder's edges in its entity's own space.
fn local_occluder_edges(
    world: &World,
    entity: EntityId,
    occluder: &Light2dOccluderComponent,
) -> Result<Vec<[[f32; 2]; 2]>, Light2dError> {
    if occluder.shape != OccluderShape::Tilemap {
        return occluder.local_edges();
    }
    let data = world.get(entity).ok_or(Light2dError::NoTilemap)?;
    let tilemap = data
        .components
        .get(TilemapComponent::TYPE_NAME)
        .and_then(|payload| serde_json::from_value::<TilemapComponent>(payload.clone()).ok())
        .ok_or(Light2dError::NoTilemap)?;
    // The collider's own passable list when there is one, so what a
    // character walks through a light shines through too.
    let collider = data
        .components
        .get(TilemapCollider2dComponent::TYPE_NAME)
        .and_then(|payload| {
            serde_json::from_value::<TilemapCollider2dComponent>(payload.clone()).ok()
        })
        .unwrap_or_else(|| TilemapCollider2dComponent {
            passable: Vec::new(),
            layers: sindri_physics::CollisionLayers::default(),
            friction: 0.0,
            restitution: 0.0,
        });
    let Ok(pieces) = collider.pieces(&tilemap, [1.0, 1.0]) else {
        // An isometric map is a floor seen at an angle; it blocks nothing.
        return Ok(Vec::new());
    };
    Ok(pieces
        .iter()
        .filter_map(|piece| match piece.shape {
            sindri_physics::ColliderShape2d::Box { half_extents } => {
                let [x, y] = half_extents;
                let [cx, cy] = piece.offset;
                Some(outline(&[
                    [cx - x, cy - y],
                    [cx + x, cy - y],
                    [cx + x, cy + y],
                    [cx - x, cy + y],
                ]))
            }
            _ => None,
        })
        .flatten()
        .collect())
}
