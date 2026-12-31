//! One sprite as the GPU sees it, and where it sits in draw order.

use glam::Mat4;

use crate::UvRect;

/// What a batch of sprites does about the depth the opaque stage wrote.
///
/// Blending is order dependent, so a blended batch never writes: a depth write
/// from one would make the result depend on draw order
/// twice. What differs is whether something in front can hide them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SpriteDepth {
    /// Draws over the world whatever the depth buffer holds. A screen-space
    /// overlay is not in the world, so nothing in the world may occlude it.
    #[default]
    Ignore,
    /// Hidden by opaque geometry nearer the camera, which is what being in the
    /// world means.
    Test,
    /// Opaque geometry: hidden by what is nearer, and hiding what is further.
    ///
    /// The one mode that writes. A quad that writes depth is not a sprite in
    /// the painter's sense any more -- it is a surface, and what covers what
    /// stops being a sort order the extractor has to get right and becomes an
    /// answer the depth buffer already holds. Blocks are drawn this way, which
    /// is what lets a camera go round them.
    ///
    /// Writing and blending do not mix: a blended pixel's result depends on
    /// what was drawn before it, so writing depth from one would make the
    /// picture depend on draw order in exactly the way depth is meant to stop.
    /// This mode draws opaque and discards the fully transparent, which is how
    /// a cutout texture keeps its shape without putting holes in the depth it
    /// leaves behind.
    Write,
}

impl SpriteDepth {
    pub(crate) const fn compare(self) -> wgpu::CompareFunction {
        match self {
            Self::Ignore => wgpu::CompareFunction::Always,
            Self::Test | Self::Write => wgpu::CompareFunction::Less,
        }
    }

    /// Whether this mode puts anything into the depth buffer.
    pub(super) const fn writes(self) -> bool {
        matches!(self, Self::Write)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SpriteInstance {
    model: [[f32; 4]; 4],
    tint: [f32; 4],
    uv_rect: [f32; 4],
    color_multiply: [f32; 4],
    color_offset: [f32; 4],
    corner_shade: [f32; 4],
    shader_params: [f32; 4],
    /// x is 1 when the frame's 2D lights reach this sprite and y is 1 when they
    /// reach it from where it stands; the rest is kept for per-instance
    /// switches still to come.
    flags: [f32; 4],
}

impl SpriteInstance {
    const ATTRIBUTES: [wgpu::VertexAttribute; 11] = wgpu::vertex_attr_array![
        2 => Float32x4,
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4,
        9 => Float32x4,
        10 => Float32x4,
        11 => Float32x4,
        12 => Float32x4
    ];

    /// A sprite drawn from the whole of its texture with identity color math.
    pub fn new(model: Mat4, tint: [f32; 4]) -> Self {
        Self {
            model: model.to_cols_array_2d(),
            tint,
            uv_rect: UvRect::FULL.to_array(),
            color_multiply: [1.0; 4],
            color_offset: [0.0; 4],
            corner_shade: [1.0; 4],
            shader_params: [0.0; 4],
            flags: [0.0; 4],
        }
    }

    /// Draws only part of the texture, which is what a sprite sheet is.
    ///
    /// Per instance rather than per batch, deliberately: a sheet's whole point
    /// is many different frames of one texture, and if the rect belonged to the
    /// batch then every frame would be its own draw call — which is the cost the
    /// sheet exists to avoid.
    #[must_use]
    pub fn with_uv_rect(mut self, uv_rect: UvRect) -> Self {
        self.uv_rect = uv_rect.to_array();
        self
    }

    /// How much light reaches each corner of the quad, from its own corner
    /// outward: `[0, 0]`, `[1, 0]`, `[1, 1]`, `[0, 1]` in the quad's own space.
    ///
    /// One value a corner rather than one a quad, because the thing being
    /// described happens at corners: where two blocks meet, the crease between
    /// them is darker than either face's middle. A flat tint per face cannot
    /// say that, and without it a stack of cubes reads as a flat arrangement of
    /// lit shapes rather than as solid things touching.
    #[must_use]
    pub const fn with_corner_shade(mut self, corners: [f32; 4]) -> Self {
        self.corner_shade = corners;
        self
    }

    /// Applies advanced per-channel color math without changing batch keys.
    #[must_use]
    pub const fn with_color_transform(mut self, multiply: [f32; 4], offset: [f32; 4]) -> Self {
        self.color_multiply = multiply;
        self.color_offset = offset;
        self
    }

    /// The four numbers a sprite shader reads as `input.params`.
    ///
    /// Per instance, so sprites sharing a shader and a texture still share a
    /// draw while each dissolves, flashes or waves by its own amount.
    #[must_use]
    pub const fn with_shader_params(mut self, params: [f32; 4]) -> Self {
        self.shader_params = params;
        self
    }

    /// The four numbers a sprite shader reads as `input.params`.
    pub const fn shader_params(self) -> [f32; 4] {
        self.shader_params
    }

    /// Lets the frame's 2D lights reach this sprite.
    ///
    /// Off by default, so the UI and anything else drawn over the world is
    /// never darkened by a scene's ambient; the extractor turns it on for
    /// world sprites, tiles and flecks.
    #[must_use]
    pub const fn lit(mut self, lit: bool) -> Self {
        self.flags[0] = if lit { 1.0 } else { 0.0 };
        self
    }

    /// Adds this sprite to what is behind it instead of covering it: light
    /// rather than paint, so two of them overlapping are brighter than either.
    /// Unlit, because light is not lit.
    #[must_use]
    pub const fn added(mut self) -> Self {
        self.flags[0] = -1.0;
        self
    }

    /// Whether this sprite is added to what is behind it.
    pub fn is_added(self) -> bool {
        self.flags[0] < -0.5
    }

    /// Lights this sprite as ground: flat, it is lit by distance as it would
    /// be with no normal map, and its normal map only adds relief over that,
    /// brighter where it leans towards a light and darker where it leans away.
    /// Without it, a normal map shades by the angle the light arrives at, which
    /// is right for a picture facing the viewer but darkens flat ground
    /// everywhere a low light does not stand right over it.
    #[must_use]
    pub const fn ground_relief(mut self) -> Self {
        self.flags[0] = 2.0;
        self
    }

    /// Lights this sprite as something standing on the ground: its shadows are
    /// looked up where its feet are, not at each pixel, so a thing is not darkened
    /// by the occluder round its own base on the side the light is.
    #[must_use]
    pub const fn standing(mut self, standing: bool) -> Self {
        self.flags[1] = if standing { 1.0 } else { 0.0 };
        self
    }

    /// Lets this sprite sway in the wind by `amount`, a share of its own width
    /// at its top: its foot stays put and its top swings to and fro, in gusts
    /// that roll across the world, so a wood moves together but not as one.
    #[must_use]
    pub const fn swaying(mut self, amount: f32) -> Self {
        self.flags[2] = amount;
        self
    }

    /// Leans its top along its width by `amount` of it, its foot staying put:
    /// a plant pushed aside by something passing through it.
    #[must_use]
    pub const fn leaning(mut self, amount: f32) -> Self {
        self.flags[3] = amount;
        self
    }

    /// Whether this sprite is lit from where it stands.
    pub fn is_standing(self) -> bool {
        self.flags[1] > 0.5
    }

    /// Whether 2D lights reach this sprite.
    pub fn is_lit(self) -> bool {
        self.flags[0] > 0.5
    }

    /// The part of the texture this instance draws.
    pub fn uv_rect(self) -> UvRect {
        UvRect::from_array(self.uv_rect)
    }

    /// The per-instance tint in straight `[r, g, b, a]` order.
    pub const fn tint(self) -> [f32; 4] {
        self.tint
    }

    /// The per-channel multiplier applied after the tint.
    pub const fn color_multiply(self) -> [f32; 4] {
        self.color_multiply
    }

    /// The per-channel offset added after the multiply.
    pub const fn color_offset(self) -> [f32; 4] {
        self.color_offset
    }

    /// The per-instance model transform.
    pub fn model(self) -> Mat4 {
        Mat4::from_cols_array_2d(&self.model)
    }

    pub const fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct BatchUniform {
    pub(super) view_projection: [[f32; 4]; 4],
    /// The frame's time in seconds in the first lane and 1 in the second when
    /// the batch has a normal map; the rest is padding to the sixteen bytes a
    /// uniform member is aligned to.
    pub(super) time: [f32; 4],
    /// From the world into the batch's mask quad, when it has one.
    pub(super) mask_from_world: [[f32; 4]; 4],
    /// The part of the mask texture its quad shows: x, y, width, height.
    pub(super) mask_uv: [f32; 4],
}
