//! Component-bearing creation, committed as a single checked spawn.
use super::super::inspector_panel::draft::{ProjectDefaults, component_default};
use super::{EditorApp, next_game_object_id};
use sindri_core::{CommandBuffer, EntityData, SceneComponent, Transform3D, WorldCommand};
use sindri_scene::{CameraComponent, MeshComponent};

impl EditorApp {
    /// Creates an entity carrying one component at its registered blank, and
    /// selects it.
    ///
    /// A UI image arrives carrying `sindri.ui.image`, which is what puts it in
    /// the UI group and what makes it visible: an empty entity called "UI
    /// something" would be in neither space and would draw nothing. A
    /// directional light arrives aimed down and across the world, so the first
    /// thing it does is light it.
    pub(super) fn create_carrying(&mut self, type_name: &str, name: &str, transform: Transform3D) {
        let Some(payload) = component_default(
            self.scene.components(),
            type_name,
            ProjectDefaults::default(),
        ) else {
            return;
        };
        self.create_component_object(type_name, name, transform, payload);
    }

    pub(in crate::native) fn create_component_object(
        &mut self,
        type_name: &str,
        name: &str,
        transform: Transform3D,
        payload: serde_json::Value,
    ) {
        let entity = self.world.next_handle();
        let mut buffer = CommandBuffer::new();
        buffer.push(WorldCommand::Spawn {
            entity,
            data: Box::new(EntityData {
                source_id: Some(next_game_object_id(&self.world)),
                name: Some(name.to_owned()),
                transform_3d: Some(transform),
                components: [(type_name.to_owned(), payload)].into_iter().collect(),
                ..EntityData::default()
            }),
        });
        self.break_merge_runs();
        if let Err(error) = self.apply_edit(buffer.into_transaction(format!("Create {name}"))) {
            self.report(error.to_string());
            return;
        }
        self.select(Some(entity));
        self.refresh_textures();
    }

    pub(super) fn create_local_light(&mut self, spot: bool) {
        let light = sindri_scene::LightComponent {
            kind: if spot {
                sindri_scene::LightKind::Spot
            } else {
                sindri_scene::LightKind::Point
            },
            intensity: 8.0,
            ..sindri_scene::LightComponent::default()
        };
        self.create_component_object(
            sindri_scene::LightComponent::TYPE_NAME,
            if spot { "Spot Light" } else { "Point Light" },
            Transform3D {
                position: [0.0, 2.0, 0.0],
                rotation: if spot {
                    glam::Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2).to_array()
                } else {
                    glam::Quat::IDENTITY.to_array()
                },
                ..Transform3D::default()
            },
            serde_json::to_value(light).expect("a light serializes"),
        );
    }

    /// A shape one unit tall, standing on what the Scene view looks at.
    pub(super) fn create_standing(&mut self, name: &str, primitive: &str) {
        let [x, y, z] = self.looked_at().to_array();
        let place = Transform3D {
            position: [x, y + 0.5, z],
            ..Transform3D::default()
        };
        let payload = serde_json::json!({
            "primitive": primitive,
            "texture": "procedural:checkerboard"
        });
        self.create_component_object(MeshComponent::TYPE_NAME, name, place, payload);
    }

    /// A flat square on the ground facing up, ten units across: a floor to
    /// start from.
    pub(super) fn create_plane(&mut self) {
        let place = Transform3D {
            position: self.ground_looked_at().to_array(),
            scale: [10.0, 1.0, 10.0],
            ..Transform3D::default()
        };
        self.create_component_object(MeshComponent::TYPE_NAME, "Plane", place, plane());
    }

    /// A camera seeing what the Scene view sees. A scene has one at most.
    pub(super) fn create_camera(&mut self) {
        if self.has_camera() {
            return;
        }
        let Ok(Some(view)) = self.scene.world_camera(&self.world, self.scene_camera()) else {
            return;
        };
        let (_, rotation, position) = view.view.inverse().to_scale_rotation_translation();
        let place = Transform3D {
            position: position.to_array(),
            rotation: rotation.to_array(),
            ..Transform3D::default()
        };
        self.create_carrying(CameraComponent::TYPE_NAME, "Camera", place);
    }

    pub(in crate::native) fn has_camera(&self) -> bool {
        self.world
            .entities()
            .any(|(_, data)| data.components.contains_key(CameraComponent::TYPE_NAME))
    }
}

fn plane() -> serde_json::Value {
    serde_json::json!({
        "primitive": "surface",
        "texture": "procedural:checkerboard",
        "surface": {
            "vertices": [[-0.5, 0.0, 0.5], [0.5, 0.0, 0.5], [0.5, 0.0, -0.5], [-0.5, 0.0, -0.5]],
            "uvs": [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            "indices": [0, 1, 2, 0, 2, 3]
        }
    })
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    #[test]
    fn a_new_plane_is_a_surface_that_faces_up() {
        let mesh: MeshComponent = serde_json::from_value(plane()).unwrap();
        let surface = mesh.surface.unwrap();
        for triangle in surface.indices.chunks_exact(3) {
            let corner = |at: usize| {
                Vec3::from_array(surface.vertices[usize::try_from(triangle[at]).unwrap()])
            };
            let facing = (corner(1) - corner(0)).cross(corner(2) - corner(0));
            assert_eq!(facing, Vec3::Y);
        }
    }
}
