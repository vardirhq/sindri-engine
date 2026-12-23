//! Render passes shared by the draws that go to the same place.
//!
//! Starting a pass is not free. The GPU in a phone draws in tiles, and has to
//! load the whole picture into them when a pass starts and store it back when
//! one ends: a world drawn as two hundred passes moves its picture, all four
//! samples of it, four hundred times. So a frame keeps the pass it is in open
//! ([`FramePasses`]) and starts another only when a draw goes somewhere else.

/// Where one draw goes.
#[derive(Clone, Copy)]
pub struct PassTarget<'a> {
    /// `None` for a shadow map, which is all depth.
    pub color: Option<&'a wgpu::TextureView>,
    pub depth: &'a wgpu::TextureView,
    /// The part of the target drawn to, in pixels: `[x, y, width, height]`.
    /// `None` is all of it.
    pub clip: Option<[u32; 4]>,
}

impl<'a> PassTarget<'a> {
    pub(crate) const fn world(
        color: &'a wgpu::TextureView,
        depth: &'a crate::DepthTarget,
        clip: Option<[u32; 4]>,
    ) -> Self {
        Self {
            color: Some(color),
            depth: depth.view(),
            clip,
        }
    }

    pub(crate) const fn shadow(depth: &'a wgpu::TextureView) -> Self {
        Self {
            color: None,
            depth,
            clip: None,
        }
    }
}

/// What a renderer draws through: a command encoder, which gives every draw a
/// pass of its own, or a frame's [`FramePasses`], which share one.
///
/// A draw has to set everything it reads: what the draw before it left in the
/// pass is not its to rely on.
pub trait PassEncoder {
    /// Runs `draw` in a pass onto `target`, and answers whether one had to be
    /// started for it.
    fn draw_onto(
        &mut self,
        label: &str,
        target: PassTarget<'_>,
        draw: impl FnOnce(&mut wgpu::RenderPass<'static>),
    ) -> bool;

    /// Empties a shadow map.
    fn clear_shadow(&mut self, label: &str, depth: &wgpu::TextureView);
}

impl PassEncoder for wgpu::CommandEncoder {
    fn draw_onto(
        &mut self,
        label: &str,
        target: PassTarget<'_>,
        draw: impl FnOnce(&mut wgpu::RenderPass<'static>),
    ) -> bool {
        let mut pass = begin(self, label, target, wgpu::LoadOp::Load);
        if let Some([x, y, width, height]) = target.clip {
            pass.set_scissor_rect(x, y, width, height);
        }
        draw(&mut pass);
        true
    }

    fn clear_shadow(&mut self, label: &str, depth: &wgpu::TextureView) {
        begin(
            self,
            label,
            PassTarget::shadow(depth),
            wgpu::LoadOp::Clear(1.0),
        );
    }
}

/// A frame's passes, one after another, each open until a draw goes elsewhere.
///
/// Holds the encoder for as long as it stands, so nothing else can be encoded
/// into the middle of a pass; dropping it ends the last one.
pub(crate) struct FramePasses<'e> {
    // Before the encoder it was started from, and so dropped before it.
    open: Option<Open>,
    encoder: &'e mut wgpu::CommandEncoder,
}

struct Open {
    pass: wgpu::RenderPass<'static>,
    color: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    clip: Option<[u32; 4]>,
}

impl<'e> FramePasses<'e> {
    pub(crate) const fn new(encoder: &'e mut wgpu::CommandEncoder) -> Self {
        Self {
            open: None,
            encoder,
        }
    }

    fn start(&mut self, label: &str, target: PassTarget<'_>, load: wgpu::LoadOp<f32>) -> &mut Open {
        // The encoder takes no new pass while the last one stands.
        self.open = None;
        self.open.insert(Open {
            pass: begin(self.encoder, label, target, load),
            color: target.color.cloned(),
            depth: target.depth.clone(),
            clip: None,
        })
    }
}

impl PassEncoder for FramePasses<'_> {
    fn draw_onto(
        &mut self,
        label: &str,
        target: PassTarget<'_>,
        draw: impl FnOnce(&mut wgpu::RenderPass<'static>),
    ) -> bool {
        let started = !self
            .open
            .as_ref()
            .is_some_and(|open| open.color.as_ref() == target.color && open.depth == *target.depth);
        if started {
            self.start(label, target, wgpu::LoadOp::Load);
        }
        let Some(open) = &mut self.open else {
            unreachable!("a pass was just started if none was open");
        };
        if open.clip != target.clip {
            let [x, y, width, height] = target.clip.unwrap_or_else(|| {
                let whole = target.depth.texture();
                [0, 0, whole.width(), whole.height()]
            });
            open.pass.set_scissor_rect(x, y, width, height);
            open.clip = target.clip;
        }
        draw(&mut open.pass);
        started
    }

    fn clear_shadow(&mut self, label: &str, depth: &wgpu::TextureView) {
        // Left open: what casts into the map is what comes next.
        self.start(label, PassTarget::shadow(depth), wgpu::LoadOp::Clear(1.0));
    }
}

/// Starts a pass that keeps what its color target holds.
fn begin(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    target: PassTarget<'_>,
    depth: wgpu::LoadOp<f32>,
) -> wgpu::RenderPass<'static> {
    let color = target.color.map(|view| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })
    });
    encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: color.as_slice(),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target.depth,
                // Which draws write depth is their pipelines' business, so one
                // pass holds the surfaces that do and the glass that does not.
                depth_ops: Some(wgpu::Operations {
                    load: depth,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
        .forget_lifetime()
}
