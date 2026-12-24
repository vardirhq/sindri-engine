//! What a device drawing through OpenGL, as WebGL2 does, cannot do.
//!
//! Asked of the device rather than of the build: one browser player can meet
//! either kind.

/// Whether a texture can only be viewed in the format it was made with, and
/// neither a depth buffer nor a multisampled picture can be read texel by
/// texel.
pub(crate) fn is_opengl(device: &wgpu::Device) -> bool {
    device.adapter_info().backend == wgpu::Backend::Gl
}

/// Whether a shader can read a storage buffer. WebGL2 has none.
pub(crate) fn has_storage_buffers(device: &wgpu::Device) -> bool {
    device.limits().max_storage_buffers_per_shader_stage > 0
}

/// `settings` without what an OpenGL device has no shader for. Edges are still
/// smoothed afterwards, and closed corners keep their baked shade.
pub(crate) fn post_process(
    device: &wgpu::Device,
    mut settings: crate::PostProcessSettings,
) -> crate::PostProcessSettings {
    if is_opengl(device) {
        settings.multisample = false;
        settings.occlusion.enabled = false;
    }
    settings
}
