use glam::{Mat4, Vec3};
use thiserror::Error;

use crate::{
    CachedMeshId, CachedTexturedMeshUpload, MeshSurface, ShapeBlend, ShapeInstance, SpriteDepth,
    SpriteInstance, SpriteShader, TextInstance, TextureId, TexturedVertex,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Viewport {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Viewport {
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    pub fn aspect_ratio(self) -> Result<f32, FramePlanError> {
        if self.width == 0 || self.height == 0 {
            return Err(FramePlanError::EmptyViewport);
        }
        let width = u16::try_from(self.width).map_err(|_| FramePlanError::ViewportTooLarge)?;
        let height = u16::try_from(self.height).map_err(|_| FramePlanError::ViewportTooLarge)?;
        Ok(f32::from(width) / f32::from(height))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClearOperations {
    pub color: [f64; 4],
    pub depth: f32,
}

impl Default for ClearOperations {
    fn default() -> Self {
        Self {
            color: [0.018, 0.025, 0.045, 1.0],
            depth: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderStage {
    Opaque3d,
    /// Hidden subject fragments against opaque scene depth, without depth writes.
    Occluded3d,
    /// Normally lit subjects, drawn after their silhouettes.
    Visible3d,
    Transparent2d,
    Overlay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RenderLayer(pub i32);

impl RenderLayer {
    pub const WORLD: Self = Self(0);
    pub const OVERLAY: Self = Self(100);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameCamera {
    pub view_projection: Mat4,
    /// World-space eye position used by distance-based world effects.
    pub position: Vec3,
}

#[derive(Clone, Debug)]
pub enum FrameCommand {
    /// Shared imported geometry, with its retained hierarchy in model space.
    Model {
        model: Mat4,
        asset: std::sync::Arc<crate::RenderModel>,
        /// How a rigged model stands. `None` is at rest.
        pose: Option<std::sync::Arc<crate::ModelPose>>,
    },
    TexturedCube {
        model: Mat4,
        texture: TextureId,
    },
    /// Immutable textured geometry retained across submissions and shared by shadows.
    RetainedTexturedMesh {
        model: Mat4,
        texture: TextureId,
        geometry: std::sync::Arc<crate::RenderMesh>,
    },
    /// Explicit transient textured triangles in model space.
    TexturedMesh {
        model: Mat4,
        texture: TextureId,
        vertices: Vec<TexturedVertex>,
        indices: Vec<u16>,
    },
    /// Persistent textured triangles, uploaded only when `revision` advances.
    ///
    /// With no replacement, the renderer draws the last cached revision. That
    /// keeps old terrain visible while asynchronous meshing finishes.
    CachedTexturedMesh {
        model: Mat4,
        texture: TextureId,
        cache: CachedMeshId,
        revision: u64,
        replacement: Option<CachedTexturedMeshUpload>,
        /// Animation frame, glow and cutout, written every frame without
        /// touching the cached geometry.
        surface: MeshSurface,
    },
    /// Releases persistent GPU geometry that has left residency.
    ReleaseCachedTexturedMesh {
        cache: CachedMeshId,
    },
    /// One batch per texture: instances sharing a texture draw in a single call.
    SpriteBatch {
        texture: TextureId,
        /// The texture's normal map, read by 2D lights. Part of the batch
        /// because it is bound beside the texture.
        normal_map: Option<TextureId>,
        /// Where the batch may draw, when a sprite mask decides it.
        mask: Option<crate::SpriteMask>,
        /// The project shader the batch is drawn through, or `None` for the
        /// built-in look. Part of the batch because it is pipeline state.
        shader: Option<SpriteShader>,
        /// Whether the batch is in the world, and so hidden by what is in front
        /// of it, or over it. The batch carries it because the pipeline does:
        /// the answer cannot be read off the instances.
        depth: SpriteDepth,
        instances: Vec<SpriteInstance>,
    },
    /// Strings sharing one render stage and layer, shaped in one glyph pass.
    Text {
        /// Over everything (`Ignore`), as a HUD's words are, or hidden by
        /// nearer geometry (`Test`), as words standing in a 3D world are.
        depth: crate::SpriteDepth,
        instances: Vec<TextInstance>,
    },
    /// Shapes sharing one blend mode, evaluated in one pass.
    ///
    /// Batched by blend rather than by kind, because the kind is per instance
    /// and costs a comparison in the shader, while the blend is baked into the
    /// pipeline: a ring and a grid and a hexagon draw together, and paint and
    /// light do not.
    Shapes {
        blend: ShapeBlend,
        instances: Vec<ShapeInstance>,
    },
}

#[derive(Clone, Debug)]
pub struct FramePass {
    pub stage: RenderStage,
    pub layer: RenderLayer,
    pub camera: FrameCamera,
    pub command: FrameCommand,
    insertion_order: usize,
    /// Optional physical pixel scissor rectangle (x, y, width, height).
    pub clip: Option<[u32; 4]>,
    /// Optional standard factors; imported primitives retain their factors when absent.
    pub material: Option<crate::MaterialFactors>,
    /// Face visibility, independent of standard factors and geometry ownership.
    pub sidedness: crate::MaterialSidedness,
    /// Imported-model silhouette RGBA; finite channels in 0..=1.
    pub occluded_color: Option<[f32; 4]>,
    /// Drawn into the directional shadow map only: out of the view, but where
    /// it may cast a shadow into it. The colour pass skips it.
    pub shadow_only: bool,
}

impl FramePass {
    #[must_use]
    pub const fn with_clip(mut self, clip: Option<[u32; 4]>) -> Self {
        self.clip = clip;
        self
    }

    pub const fn new(
        stage: RenderStage,
        layer: RenderLayer,
        camera: FrameCamera,
        command: FrameCommand,
    ) -> Self {
        Self {
            stage,
            layer,
            camera,
            command,
            insertion_order: 0,
            clip: None,
            material: None,
            occluded_color: None,
            sidedness: crate::MaterialSidedness::Inherit,
            shadow_only: false,
        }
    }
}

/// What every sprite in a frame shares: the clock its shaders read and the 2D
/// lights that light it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpriteEnvironment {
    /// Seconds since the scene started playing, as sprite shaders see it.
    pub time: f32,
    /// The frame's 2D lighting, or `None` where the scene has none on, which
    /// leaves every sprite and shape at its own color.
    pub lighting: Option<crate::Lighting2d>,
}

#[derive(Clone, Debug)]
pub struct ExtractedFrame {
    viewport: Viewport,
    clear: ClearOperations,
    passes: Vec<FramePass>,
    sprites: SpriteEnvironment,
    surroundings: crate::Surroundings,
}

impl ExtractedFrame {
    pub const fn new(viewport: Viewport, clear: ClearOperations) -> Self {
        Self {
            viewport,
            clear,
            passes: Vec::new(),
            sprites: SpriteEnvironment {
                time: 0.0,
                lighting: None,
            },
            surroundings: crate::Surroundings {
                sky: None,
                rooms: Vec::new(),
            },
        }
    }

    /// What every sprite in this frame shares.
    pub fn set_sprite_environment(&mut self, environment: SpriteEnvironment) {
        self.sprites = environment;
    }

    pub const fn sprite_environment(&self) -> &SpriteEnvironment {
        &self.sprites
    }

    /// What this frame's surfaces have round them to reflect.
    pub fn set_surroundings(&mut self, surroundings: crate::Surroundings) {
        self.surroundings = surroundings;
    }

    pub const fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn push(&mut self, mut pass: FramePass) {
        pass.insertion_order = self.passes.len();
        self.passes.push(pass);
    }

    pub fn prepare(mut self) -> Result<PreparedFrame, FramePlanError> {
        self.viewport.aspect_ratio()?;
        if !self.clear.color.into_iter().all(f64::is_finite) || !self.clear.depth.is_finite() {
            return Err(FramePlanError::NonFiniteClearValue);
        }
        for pass in &self.passes {
            if pass.occluded_color.is_some_and(|color| {
                color
                    .into_iter()
                    .any(|c| !c.is_finite() || !(0.0..=1.0).contains(&c))
            }) {
                return Err(FramePlanError::InvalidOccludedColor);
            }
            if let Some(material) = pass.material {
                material.validate()?;
            }
            let vertices = match &pass.command {
                FrameCommand::TexturedMesh { vertices, .. } => vertices.as_slice(),
                FrameCommand::CachedTexturedMesh {
                    replacement: Some(upload),
                    ..
                } => upload.vertices.as_slice(),
                _ => &[],
            };
            if vertices
                .iter()
                .any(|v| !v.normal.into_iter().all(f32::is_finite))
            {
                return Err(FramePlanError::NonFiniteNormal);
            }
        }
        self.passes
            .sort_by_key(|pass| (pass.stage, pass.layer, pass.insertion_order));
        Ok(PreparedFrame {
            viewport: self.viewport,
            clear: self.clear,
            passes: self.passes,
            sprites: self.sprites,
            surroundings: self.surroundings,
        })
    }
}

#[derive(Clone, Debug)]
pub struct PreparedFrame {
    viewport: Viewport,
    clear: ClearOperations,
    passes: Vec<FramePass>,
    sprites: SpriteEnvironment,
    surroundings: crate::Surroundings,
}

impl PreparedFrame {
    pub const fn surroundings(&self) -> &crate::Surroundings {
        &self.surroundings
    }

    /// The camera the 3D world is seen through, if the frame has one.
    pub fn world_camera(&self) -> Option<FrameCamera> {
        self.passes
            .iter()
            .find(|pass| matches!(pass.stage, RenderStage::Opaque3d | RenderStage::Visible3d))
            .map(|pass| pass.camera)
    }

    pub const fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub const fn clear(&self) -> ClearOperations {
        self.clear
    }

    pub fn passes(&self) -> &[FramePass] {
        &self.passes
    }

    /// What every sprite in this frame shares.
    pub const fn sprite_environment(&self) -> &SpriteEnvironment {
        &self.sprites
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum FramePlanError {
    #[error(transparent)]
    Material(#[from] crate::MaterialError),
    #[error("render viewport width and height must be non-zero")]
    EmptyViewport,
    #[error("render viewport dimensions exceed the supported 65535-pixel limit")]
    ViewportTooLarge,
    #[error("render clear values must be finite")]
    NonFiniteClearValue,
    #[error("textured vertex normals must be finite; zero requests flat shading")]
    NonFiniteNormal,
    #[error("model silhouette color must contain finite channels in 0..=1")]
    InvalidOccludedColor,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(stage: RenderStage, layer: RenderLayer) -> FramePass {
        FramePass::new(
            stage,
            layer,
            FrameCamera {
                view_projection: Mat4::IDENTITY,
                position: Vec3::ZERO,
            },
            FrameCommand::TexturedCube {
                model: Mat4::IDENTITY,
                texture: crate::TextureRegistry::MISSING,
            },
        )
    }

    #[test]
    fn preparation_orders_stage_then_layer_stably() {
        let mut frame = ExtractedFrame::new(Viewport::new(640, 360), ClearOperations::default());
        frame.push(pass(RenderStage::Overlay, RenderLayer(100)));
        frame.push(pass(RenderStage::Opaque3d, RenderLayer(5)));
        frame.push(pass(RenderStage::Opaque3d, RenderLayer(1)));
        frame.push(pass(RenderStage::Opaque3d, RenderLayer(1)));

        let prepared = frame.prepare().unwrap();
        let order: Vec<_> = prepared
            .passes()
            .iter()
            .map(|pass| (pass.stage, pass.layer))
            .collect();
        assert_eq!(
            order,
            vec![
                (RenderStage::Opaque3d, RenderLayer(1)),
                (RenderStage::Opaque3d, RenderLayer(1)),
                (RenderStage::Opaque3d, RenderLayer(5)),
                (RenderStage::Overlay, RenderLayer(100)),
            ]
        );
    }

    #[test]
    fn preparation_rejects_nonfinite_material_before_encoding() {
        let mut frame = ExtractedFrame::new(Viewport::new(64, 64), ClearOperations::default());
        let mut pass = pass(RenderStage::Opaque3d, RenderLayer(0));
        pass.material = Some(crate::MaterialFactors {
            roughness: f32::NAN,
            ..Default::default()
        });
        frame.push(pass);
        assert_eq!(
            frame.prepare().unwrap_err(),
            FramePlanError::Material(crate::MaterialError::InvalidFactor("roughness"))
        );
    }

    #[test]
    fn preparation_rejects_invalid_silhouette_channels() {
        for channel in [f32::NAN, -0.1, 1.1] {
            let mut frame = ExtractedFrame::new(Viewport::new(64, 64), ClearOperations::default());
            let mut subject = pass(RenderStage::Occluded3d, RenderLayer(0));
            subject.occluded_color = Some([channel, 0.5, 0.5, 0.3]);
            frame.push(subject);
            assert_eq!(
                frame.prepare().unwrap_err(),
                FramePlanError::InvalidOccludedColor
            );
        }
    }

    #[test]
    fn preparation_rejects_empty_viewports() {
        let frame = ExtractedFrame::new(Viewport::new(0, 360), ClearOperations::default());
        assert_eq!(frame.prepare().unwrap_err(), FramePlanError::EmptyViewport);
    }

    #[test]
    fn viewport_reports_aspect_ratio() {
        let aspect = Viewport::new(1920, 1080).aspect_ratio().unwrap();
        assert!((aspect - 16.0 / 9.0).abs() <= f32::EPSILON);
    }
    #[test]
    fn preparation_rejects_nonfinite_mesh_normals_before_encoding() {
        for cached in [false, true] {
            let mut frame = ExtractedFrame::new(Viewport::new(64, 64), ClearOperations::default());
            let mut pass = pass(RenderStage::Opaque3d, RenderLayer(0));
            let vertices =
                vec![crate::TexturedVertex::new([0.0; 3], [0.0; 2]).with_normal([f32::NAN; 3])];
            pass.command = if cached {
                FrameCommand::CachedTexturedMesh {
                    model: Mat4::IDENTITY,
                    texture: crate::TextureRegistry::MISSING,
                    cache: crate::CachedMeshId::new(1),
                    revision: 1,
                    replacement: Some(crate::CachedTexturedMeshUpload::new(
                        vertices,
                        vec![0, 0, 0],
                    )),
                    surface: MeshSurface::default(),
                }
            } else {
                FrameCommand::TexturedMesh {
                    model: Mat4::IDENTITY,
                    texture: crate::TextureRegistry::MISSING,
                    vertices,
                    indices: vec![0, 0, 0],
                }
            };
            frame.push(pass);
            assert_eq!(
                frame.prepare().unwrap_err(),
                FramePlanError::NonFiniteNormal
            );
        }
    }
}
