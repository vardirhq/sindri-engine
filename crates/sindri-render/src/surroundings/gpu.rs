//! The blurred copies on the GPU, and the uniform that says how to read them.

use super::{MAX_ROOM_REFLECTIONS, Surroundings};
use crate::{
    FrameCamera, HDR_WORLD_FORMAT, RegistryIdentity, TextureId, TextureRegistry,
    fullscreen::{Fullscreen, Reads, uniform},
};

const WIDTH: u32 = 512;
const LEVELS: u32 = 6;

/// What a world shader reads to reflect its surroundings: bindings 10 to 12 of
/// `surroundings.wgsl`, in every pipeline that includes it.
#[derive(Debug)]
pub(crate) struct SurroundingsGpu {
    pictures: wgpu::TextureView,
    sampler: wgpu::Sampler,
    settings: wgpu::Buffer,
    prefilter: Option<Fullscreen>,
    sky: Option<(crate::WorldTarget, Fullscreen)>,
    /// Which pictures the copies were made from.
    made_from: Option<(RegistryIdentity, Vec<TextureId>)>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Room {
    center: [f32; 4],
    half_size: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Settings {
    sky: [f32; 4],
    counts: [f32; 4],
    rooms: [Room; MAX_ROOM_REFLECTIONS],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SkyView {
    from_clip: [[f32; 4]; 4],
    eye: [f32; 4],
    sky: [f32; 4],
}

impl SurroundingsGpu {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let none: Settings = bytemuck::Zeroable::zeroed();
        Self {
            // Two layers rather than one: a backend without array views of a
            // single layer would bind it as something else.
            pictures: view(&pictures(device, 1, 2, 1)),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Sindri surroundings sampler"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            settings: uniform(device, "Sindri surroundings", &none),
            prefilter: None,
            sky: None,
            made_from: None,
        }
    }

    pub(crate) fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 3] {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        [
            entry(
                10,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                },
            ),
            entry(
                11,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            entry(
                12,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ]
    }

    pub(crate) fn entries(&self) -> [wgpu::BindGroupEntry<'_>; 3] {
        [
            wgpu::BindGroupEntry {
                binding: 10,
                resource: wgpu::BindingResource::TextureView(&self.pictures),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 12,
                resource: self.settings.as_entire_binding(),
            },
        ]
    }

    /// Readies the frame's surroundings, and answers whether what
    /// [`Self::entries`] binds has changed.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        textures: &TextureRegistry,
        surroundings: &Surroundings,
        shadow_softness: f32,
    ) -> bool {
        let rooms = &surroundings.rooms[..surroundings.rooms.len().min(MAX_ROOM_REFLECTIONS)];
        queue.write_buffer(
            &self.settings,
            0,
            bytemuck::bytes_of(&settings(surroundings, rooms.len(), shadow_softness)),
        );
        if surroundings.sky.is_none() && rooms.is_empty() {
            return false;
        }
        let sky = surroundings.sky.map(|sky| sky.texture);
        let sources: Vec<TextureId> = [sky.unwrap_or(TextureRegistry::MISSING)]
            .into_iter()
            .chain(rooms.iter().map(|room| room.texture))
            .collect();
        let made_from = (textures.identity(), sources);
        if self.made_from.as_ref() == Some(&made_from) {
            return false;
        }
        // wgpu takes six square layers for a cube through OpenGL, and one for no
        // array at all, whatever they are bound as.
        let layers = match u32::try_from(made_from.1.len()).unwrap_or(1).max(2) {
            6 => 7,
            layers => layers,
        };
        let texture = pictures(device, WIDTH, layers, LEVELS);
        for (layer, id) in (0..).zip(&made_from.1) {
            self.copy(device, encoder, textures.get(*id).view(), &texture, layer);
        }
        self.pictures = view(&texture);
        self.made_from = Some(made_from);
        true
    }

    /// Fills every level of one layer from its picture.
    fn copy(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        texture: &wgpu::Texture,
        layer: u32,
    ) {
        let prefilter = self.prefilter.get_or_insert_with(|| {
            Fullscreen::new(
                device,
                "Sindri surroundings prefilter",
                include_str!("prefilter.wgsl"),
                "fs_prefilter",
                HDR_WORLD_FORMAT,
                &[Reads::Uniform, Reads::Picture, Reads::Sampler],
            )
        });
        // A mirror's lobe widens as the square of its roughness, and the copy
        // each is made from is already that much blurred.
        let spread = |level: u8| (f32::from(level) / 5.0).powi(4);
        // Each level is made in a texture of its own and copied into the array:
        // through OpenGL a shader cannot read one layer of an array.
        let mut from = source.clone();
        let mut blurred = None;
        for level in 0..6_u8 {
            let kind = match level {
                0 => [0.0, 0.0, 0.0, 0.0],
                5 => [0.0, 2.0, 0.0, 0.0],
                _ => [spread(level) - spread(level - 1), 1.0, 0.0, 0.0],
            };
            if level == 5 {
                from = blurred.take().unwrap_or(from);
            }
            let made = pictures(device, (WIDTH >> level).max(1), 1, 1);
            let made_view = made.create_view(&wgpu::TextureViewDescriptor::default());
            let stage = uniform(device, "Sindri surroundings stage", &kind);
            prefilter.run(
                device,
                encoder,
                &made_view,
                &[
                    stage.as_entire_binding(),
                    wgpu::BindingResource::TextureView(&from),
                    wgpu::BindingResource::Sampler(&self.sampler),
                ],
            );
            encoder.copy_texture_to_texture(
                made.as_image_copy(),
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: u32::from(level),
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                made.size(),
            );
            if level == 2 {
                blurred = Some(made_view.clone());
            }
            from = made_view;
        }
    }

    /// Draws the sky over a cleared target, before anything stands in it.
    pub(crate) fn draw_sky(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (target, kind): (&wgpu::TextureView, crate::WorldTarget),
        textures: &TextureRegistry,
        surroundings: &Surroundings,
        camera: FrameCamera,
    ) {
        let from_clip = camera.view_projection.inverse();
        let Some(sky) = surroundings
            .sky
            .filter(|sky| sky.visible && from_clip.is_finite())
        else {
            return;
        };
        if self
            .sky
            .as_ref()
            .is_none_or(|(made_for, _)| *made_for != kind)
        {
            let pass = Fullscreen::new(
                device,
                "Sindri sky",
                include_str!("sky.wgsl"),
                "fs_sky",
                kind,
                &[Reads::Uniform, Reads::Picture, Reads::Sampler],
            );
            self.sky = Some((kind, pass));
        }
        let Some((_, pass)) = &self.sky else { return };
        let settings = uniform(
            device,
            "Sindri sky view",
            &SkyView {
                from_clip: from_clip.to_cols_array_2d(),
                eye: camera.position.extend(0.0).to_array(),
                sky: [sky.intensity, sky.turn.cos(), sky.turn.sin(), 1.0],
            },
        );
        pass.run(
            device,
            encoder,
            target,
            &[
                settings.as_entire_binding(),
                wgpu::BindingResource::TextureView(textures.get(sky.texture).view()),
                wgpu::BindingResource::Sampler(&self.sampler),
            ],
        );
    }
}

fn settings(surroundings: &Surroundings, rooms: usize, shadow_softness: f32) -> Settings {
    let mut settings: Settings = bytemuck::Zeroable::zeroed();
    if let Some(sky) = surroundings.sky {
        settings.sky = [sky.intensity, sky.turn.cos(), sky.turn.sin(), 1.0];
    }
    settings.counts = [
        u8::try_from(rooms).map_or(0.0, f32::from),
        shadow_softness,
        0.0,
        0.0,
    ];
    for (slot, room) in settings.rooms.iter_mut().zip(&surroundings.rooms) {
        let [x, y, z] = room.center;
        let [width, height, depth] = room.size.map(|side| side * 0.5);
        slot.center = [x, y, z, room.fade];
        slot.half_size = [width, height, depth, room.intensity];
    }
    settings
}

fn pictures(device: &wgpu::Device, width: u32, layers: u32, levels: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Sindri surroundings pictures"),
        size: wgpu::Extent3d {
            width,
            height: (width / 2).max(1),
            depth_or_array_layers: layers,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: HDR_WORLD_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// The whole array.
fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}
