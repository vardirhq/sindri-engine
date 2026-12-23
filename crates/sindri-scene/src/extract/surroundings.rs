//! The sky and the rooms a frame's surfaces reflect.

use glam::Vec3;
use sindri_core::{EntityId, SceneComponent, World};
use sindri_render::{MAX_ROOM_REFLECTIONS, RoomReflection, Sky, Surroundings};

use super::{SceneExtractError, SceneExtractor, camera::ResolvedCameras};
use crate::{RoomReflectionComponent, SkyComponent, SurroundingsError, TextureBindings};

impl SceneExtractor {
    /// What the frame's surfaces reflect: the first active sky, and the rooms
    /// nearest the camera, the smallest last so it is the one that counts
    /// where rooms overlap.
    pub(super) fn surroundings(
        &self,
        world: &World,
        cameras: &ResolvedCameras,
        textures: &TextureBindings,
    ) -> Result<Surroundings, SceneExtractError> {
        let mut surroundings = Surroundings::default();
        for (entity, sky) in self.active::<SkyComponent>(world)? {
            if !self.usable::<SkyComponent>(entity, sky.validate())? {
                continue;
            }
            let transform = world.world_transform(entity).unwrap_or_default();
            let ahead = super::safe_rotation(transform) * Vec3::NEG_Z;
            surroundings.sky = Some(Sky {
                texture: textures.resolve(&sky.texture),
                intensity: sky.intensity,
                turn: ahead.x.atan2(-ahead.z),
                visible: sky.visible,
            });
            break;
        }
        for (entity, room) in self.active::<RoomReflectionComponent>(world)? {
            if !self.usable::<RoomReflectionComponent>(entity, room.validate())? {
                continue;
            }
            surroundings.rooms.push(RoomReflection {
                texture: textures.resolve(&room.texture),
                center: world.world_transform(entity).unwrap_or_default().position,
                size: room.size,
                intensity: room.intensity,
                fade: room.fade,
            });
        }
        if surroundings.rooms.len() > MAX_ROOM_REFLECTIONS {
            let eye = cameras.world.as_ref().map_or(Vec3::ZERO, |camera| {
                camera.view.inverse().transform_point3(Vec3::ZERO)
            });
            let away = |room: &RoomReflection| {
                let outside =
                    (eye - Vec3::from_array(room.center)).abs() - Vec3::from_array(room.size) * 0.5;
                outside.max(Vec3::ZERO).length()
            };
            surroundings
                .rooms
                .sort_by(|a, b| away(a).total_cmp(&away(b)));
            surroundings.rooms.truncate(MAX_ROOM_REFLECTIONS);
        }
        let volume = |room: &RoomReflection| room.size.iter().product::<f32>();
        surroundings
            .rooms
            .sort_by(|a, b| volume(b).total_cmp(&volume(a)));
        Ok(surroundings)
    }

    fn active<T: SceneComponent>(
        &self,
        world: &World,
    ) -> Result<Vec<(EntityId, T)>, SceneExtractError> {
        let mut found = Vec::new();
        for (entity, data) in world.entities() {
            if data.components.contains_key(T::TYPE_NAME) && world.is_active(entity) {
                match self.components.get::<T>(world, entity) {
                    Ok(Some(component)) => found.push((entity, component)),
                    Ok(None) => {}
                    Err(error) if self.tolerant() => self.record(entity, T::TYPE_NAME, &error),
                    Err(error) => return Err(error.into()),
                }
            }
        }
        Ok(found)
    }

    /// Whether to draw with it: a refusal is recorded where the extractor puts
    /// up with one, and fails the frame where it does not.
    fn usable<T: SceneComponent>(
        &self,
        entity: EntityId,
        checked: Result<(), SurroundingsError>,
    ) -> Result<bool, SceneExtractError> {
        match checked {
            Ok(()) => Ok(true),
            Err(error) if self.tolerant() => {
                self.record(entity, T::TYPE_NAME, &error);
                Ok(false)
            }
            Err(error) => Err(error.into()),
        }
    }
}
