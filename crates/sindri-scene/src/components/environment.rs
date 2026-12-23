//! Authored world presentation shared by games, the editor, and browser builds.

use serde::{Deserialize, Serialize};
use sindri_core::{EntityId, SceneComponent, World};

use super::EnvironmentError;
use sindri_render::{
    BloomSettings, DepthOfFieldSettings, FogSettings, NightVisionSettings, OcclusionSettings,
    PostProcessSettings, ShadowSettings, ToneMapping, WorldLighting,
};

/// Scene-wide visual environment: the sky, ambient light, shadows, fog and
/// the grade.
///
/// The sun is not here. It is a light entity (`sindri.light`), aimed by its
/// rotation and drawn in the Scene view; scenes that held a direction here are
/// migrated to one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvironmentComponent {
    pub background: [f32; 4],
    pub ambient_color: [f32; 3],
    pub ambient_intensity: f32,
    pub shadows: EnvironmentShadows,
    pub ambient_occlusion: EnvironmentAmbientOcclusion,
    pub fog: EnvironmentFog,
    pub post_process: EnvironmentPostProcess,
    pub bloom: EnvironmentBloom,
    /// A band of the screen in focus and the picture soft above and below it.
    pub depth_of_field: EnvironmentDepthOfField,
    /// The dark seen as the eye sees it: grey and soft.
    pub night_vision: EnvironmentNightVision,
    pub lighting_2d: super::EnvironmentLighting2d,
}

impl SceneComponent for EnvironmentComponent {
    const TYPE_NAME: &'static str = "sindri.environment";
}

impl Default for EnvironmentComponent {
    fn default() -> Self {
        Self {
            background: [0.035, 0.045, 0.065, 1.0],
            ambient_color: [1.0, 1.0, 1.0],
            ambient_intensity: 1.0,
            shadows: EnvironmentShadows::default(),
            ambient_occlusion: EnvironmentAmbientOcclusion::default(),
            fog: EnvironmentFog::default(),
            post_process: EnvironmentPostProcess::default(),
            bloom: EnvironmentBloom::default(),
            depth_of_field: EnvironmentDepthOfField::default(),
            night_vision: EnvironmentNightVision::default(),
            lighting_2d: super::EnvironmentLighting2d::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvironmentShadows {
    pub enabled: bool,
    pub distance: f32,
    pub map_size: u32,
    pub bias: f32,
    /// How many shadow-map texels an edge is softened over; zero is crisp.
    pub softness: f32,
}

impl Default for EnvironmentShadows {
    fn default() -> Self {
        Self {
            enabled: false,
            distance: 48.0,
            map_size: 1024,
            bias: 0.002,
            softness: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvironmentAmbientOcclusion {
    pub enabled: bool,
    pub strength: f32,
    /// Also darken the corners between things, from what the camera sees,
    /// rather than only what a voxel world's own geometry knows.
    pub screen_space: bool,
    /// How far, in world units, a surface darkens what is beside it.
    pub radius: f32,
}

impl Default for EnvironmentAmbientOcclusion {
    fn default() -> Self {
        Self {
            enabled: false,
            strength: 0.65,
            screen_space: false,
            radius: 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvironmentFog {
    pub enabled: bool,
    pub color: [f32; 3],
    pub start: f32,
    pub distance: f32,
    pub density: f32,
    pub height: f32,
    pub height_falloff: f32,
}

impl Default for EnvironmentFog {
    fn default() -> Self {
        Self {
            enabled: false,
            color: [0.55, 0.65, 0.75],
            start: 24.0,
            distance: 64.0,
            density: 0.0,
            height: 0.0,
            height_falloff: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvironmentPostProcess {
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub tone_mapping: EnvironmentToneMapping,
    pub vignette: f32,
    /// Keep light brighter than white until the tone curve, instead of
    /// clipping each surface at white as it is drawn.
    pub hdr: bool,
    /// Smooth jagged edges in the finished world picture, and with `hdr` draw
    /// the world with four samples a pixel.
    pub antialias: bool,
}

impl Default for EnvironmentPostProcess {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            contrast: 1.0,
            saturation: 1.0,
            tone_mapping: EnvironmentToneMapping::None,
            vignette: 0.0,
            hdr: false,
            antialias: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentToneMapping {
    #[default]
    None,
    Reinhard,
    Aces,
    Agx,
}

impl EnvironmentToneMapping {
    /// Every spelling a scene may write, for a tool offering the choice.
    pub const NAMES: [&'static str; 4] = ["none", "reinhard", "aces", "agx"];

    const fn renderer(self) -> ToneMapping {
        match self {
            Self::None => ToneMapping::None,
            Self::Reinhard => ToneMapping::Reinhard,
            Self::Aces => ToneMapping::Aces,
            Self::Agx => ToneMapping::Agx,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvironmentBloom {
    pub enabled: bool,
    pub threshold: f32,
    pub knee: f32,
    pub intensity: f32,
    pub passes: u32,
}

impl Default for EnvironmentBloom {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold: 0.65,
            knee: 0.20,
            intensity: 0.45,
            passes: 3,
        }
    }
}

/// See [`DepthOfFieldSettings`]: `focus` runs from the top of the screen (0) to
/// the bottom (1), and `range`, `falloff` and `blur` are shares of its height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvironmentDepthOfField {
    pub enabled: bool,
    pub focus: f32,
    pub range: f32,
    pub falloff: f32,
    pub blur: f32,
}

impl Default for EnvironmentDepthOfField {
    fn default() -> Self {
        let lens = DepthOfFieldSettings::default();
        Self {
            enabled: false,
            focus: lens.focus,
            range: lens.range,
            falloff: lens.falloff,
            blur: lens.blur,
        }
    }
}

/// See [`NightVisionSettings`]: below `threshold` a place greys by up to
/// `grey` and blurs by up to `blur`, a share of the screen's height. With it
/// on, what is lit is never blurred: the depth of field softens a place only
/// as far as it is dark, so light stays sharp.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnvironmentNightVision {
    pub enabled: bool,
    pub threshold: f32,
    pub blur: f32,
    pub grey: f32,
}

impl Default for EnvironmentNightVision {
    fn default() -> Self {
        let night = NightVisionSettings::default();
        Self {
            enabled: false,
            threshold: night.threshold,
            blur: night.blur,
            grey: night.grey,
        }
    }
}

impl EnvironmentComponent {
    /// The environment's share of the light: ambient only. The sun comes
    /// from a light entity; see `SceneExtractor::lighting`.
    #[must_use]
    pub fn world_lighting(self) -> WorldLighting {
        WorldLighting {
            ambient_color: self.ambient_color,
            ambient_intensity: self.ambient_intensity,
            directional_intensity: 0.0,
            ..WorldLighting::default()
        }
    }

    #[must_use]
    pub const fn shadow_settings(self) -> ShadowSettings {
        ShadowSettings {
            enabled: self.shadows.enabled,
            distance: self.shadows.distance,
            map_size: self.shadows.map_size,
            bias: self.shadows.bias,
            softness: self.shadows.softness,
        }
    }

    #[must_use]
    pub const fn fog_settings(self) -> FogSettings {
        FogSettings {
            enabled: self.fog.enabled,
            color: self.fog.color,
            start: self.fog.start,
            distance: self.fog.distance,
            density: self.fog.density,
            height: self.fog.height,
            height_falloff: self.fog.height_falloff,
        }
    }

    #[must_use]
    pub const fn post_process_settings(self) -> PostProcessSettings {
        PostProcessSettings {
            exposure: self.post_process.exposure,
            contrast: self.post_process.contrast,
            saturation: self.post_process.saturation,
            tone_mapping: self.post_process.tone_mapping.renderer(),
            vignette: self.post_process.vignette,
            bloom: BloomSettings {
                enabled: self.bloom.enabled,
                threshold: self.bloom.threshold,
                knee: self.bloom.knee,
                intensity: self.bloom.intensity,
                passes: self.bloom.passes,
            },
            depth_of_field: DepthOfFieldSettings {
                enabled: self.depth_of_field.enabled,
                focus: self.depth_of_field.focus,
                range: self.depth_of_field.range,
                falloff: self.depth_of_field.falloff,
                blur: self.depth_of_field.blur,
            },
            night_vision: NightVisionSettings {
                enabled: self.night_vision.enabled,
                threshold: self.night_vision.threshold,
                blur: self.night_vision.blur,
                grey: self.night_vision.grey,
            },
            hdr: self.post_process.hdr,
            antialias: self.post_process.antialias,
            multisample: true,
            occlusion: OcclusionSettings {
                enabled: self.ambient_occlusion.enabled && self.ambient_occlusion.screen_space,
                radius: self.ambient_occlusion.radius,
                strength: self.ambient_occlusion.strength,
            },
        }
    }
}

/// Finds the single authored environment in a world.
pub fn environment_of(world: &World) -> Result<Option<EnvironmentComponent>, EnvironmentError> {
    let mut found = None;
    for (_, environment) in environments_in(world) {
        if found.is_some() {
            return Err(EnvironmentError::MultipleEnvironments);
        }
        found = Some(environment?);
    }
    Ok(found)
}

/// Every entity carrying an environment, each with its own verdict.
///
/// The per-entity form of [`environment_of`], for a caller that has to say
/// *which* environment is wrong rather than only that one is.
pub fn environments_in(
    world: &World,
) -> Vec<(EntityId, Result<EnvironmentComponent, EnvironmentError>)> {
    world
        .entities()
        // A switched-off environment takes no part, like any other component:
        // a project's second scene keeps its own while the first plays.
        .filter(|(entity, _)| world.is_active(*entity))
        .filter_map(|(entity, data)| {
            let payload = data.components.get(EnvironmentComponent::TYPE_NAME)?;
            let environment = serde_json::from_value::<EnvironmentComponent>(payload.clone())
                .map_err(|_| EnvironmentError::InvalidPayload)
                .and_then(EnvironmentComponent::validate);
            Some((entity, environment))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The spellings a tool offers are the ones serde accepts, all of them.
    #[test]
    fn every_tone_mapping_name_is_a_tone_mapping() {
        let parsed: Vec<EnvironmentToneMapping> = EnvironmentToneMapping::NAMES
            .iter()
            .map(|name| serde_json::from_value(serde_json::json!(name)).expect(name))
            .collect();
        assert_eq!(
            parsed,
            [
                EnvironmentToneMapping::None,
                EnvironmentToneMapping::Reinhard,
                EnvironmentToneMapping::Aces,
                EnvironmentToneMapping::Agx,
            ]
        );
    }

    #[test]
    fn legacy_environment_does_not_gain_shadows_or_effects() {
        let environment: EnvironmentComponent = serde_json::from_value(serde_json::json!({
            "background": [0.0, 0.0, 0.0, 1.0],
            "ambient_color": [1.0, 1.0, 1.0],
            "ambient_intensity": 1.0,
            "bloom": {
                "enabled": false,
                "threshold": 0.65,
                "knee": 0.2,
                "intensity": 0.45,
                "passes": 3
            }
        }))
        .expect("legacy environment should deserialize");
        assert!(!environment.shadows.enabled);
        assert!(!environment.ambient_occlusion.enabled);
        assert!(!environment.fog.enabled);
    }

    /// Two scenes of one project each bring an environment; the one switched
    /// off with its scene must not make the one playing a second.
    #[test]
    fn a_switched_off_environment_is_not_a_second_one() {
        let mut world = World::default();
        let payload = |red: f32| {
            [(
                EnvironmentComponent::TYPE_NAME.to_owned(),
                serde_json::json!({"background": [red, 0.0, 0.0, 1.0]}),
            )]
            .into_iter()
            .collect()
        };
        world.spawn(sindri_core::EntityData {
            components: payload(0.25),
            disabled: true,
            ..sindri_core::EntityData::default()
        });
        world.spawn(sindri_core::EntityData {
            components: payload(0.75),
            ..sindri_core::EntityData::default()
        });
        let found = environment_of(&world).unwrap().unwrap();
        assert!((found.background[0] - 0.75).abs() < f32::EPSILON);
    }
}
