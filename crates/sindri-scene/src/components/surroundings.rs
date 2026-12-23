//! What a scene's surfaces have round them to reflect: a sky, and rooms.

use serde::{Deserialize, Serialize};
use sindri_core::SceneComponent;

/// A picture of everything far away, drawn behind the world and reflected in
/// it.
///
/// `texture` is equirectangular: twice as wide as it is high, its middle
/// facing -Z and its right half towards +X. The entity's rotation about the
/// vertical turns it; where the entity stands does not matter. The first
/// active one in the scene counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SkyComponent {
    pub texture: String,
    /// What the picture's white is worth, as light.
    pub intensity: f32,
    /// Off, the sky is only reflected, and the environment's background shows.
    pub visible: bool,
}

impl SceneComponent for SkyComponent {
    const TYPE_NAME: &'static str = "sindri.sky";
}

impl Default for SkyComponent {
    fn default() -> Self {
        Self {
            texture: crate::PROCEDURAL_TEXTURES[0].reference.to_owned(),
            intensity: 1.0,
            visible: true,
        }
    }
}

/// What whatever stands inside a box has round it, in place of the sky.
///
/// The box is centered on the entity and lies along the world's axes, whatever
/// the entity's rotation. `texture` is pictured from its middle, laid out as a
/// sky's is. Where boxes overlap the smaller one is reflected.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RoomReflectionComponent {
    pub texture: String,
    pub size: [f32; 3],
    pub intensity: f32,
    /// How far in from its faces the room gives way to what is outside it.
    pub fade: f32,
}

impl SceneComponent for RoomReflectionComponent {
    const TYPE_NAME: &'static str = "sindri.room_reflection";
}

impl Default for RoomReflectionComponent {
    fn default() -> Self {
        Self {
            texture: crate::PROCEDURAL_TEXTURES[0].reference.to_owned(),
            size: [4.0, 3.0, 4.0],
            intensity: 1.0,
            fade: 0.2,
        }
    }
}

/// A sky or a room reflection the renderer cannot use.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("`{field}` {expected}")]
pub struct SurroundingsError {
    pub field: &'static str,
    pub expected: &'static str,
}

fn at_least_zero(field: &'static str, value: f32) -> Result<(), SurroundingsError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(SurroundingsError {
            field,
            expected: "must be a finite number of at least 0",
        })
    }
}

impl SkyComponent {
    /// # Errors
    /// Names the first field the renderer cannot use.
    pub fn validate(&self) -> Result<(), SurroundingsError> {
        at_least_zero("intensity", self.intensity)
    }
}

impl RoomReflectionComponent {
    /// # Errors
    /// Names the first field the renderer cannot use.
    pub fn validate(&self) -> Result<(), SurroundingsError> {
        at_least_zero("intensity", self.intensity)?;
        at_least_zero("fade", self.fade)?;
        if self.size.iter().all(|side| side.is_finite() && *side > 0.0) {
            Ok(())
        } else {
            Err(SurroundingsError {
                field: "size",
                expected: "must be three finite numbers greater than 0",
            })
        }
    }
}
