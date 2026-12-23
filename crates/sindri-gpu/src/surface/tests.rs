//! Configuring a surface, and what it refuses.

use super::*;

const EVERY_STATUS: [SurfaceStatus; 7] = [
    SurfaceStatus::Ready,
    SurfaceStatus::Suboptimal,
    SurfaceStatus::Timeout,
    SurfaceStatus::Occluded,
    SurfaceStatus::Outdated,
    SurfaceStatus::Lost,
    SurfaceStatus::Validation,
];

#[test]
fn only_a_ready_texture_is_presented() {
    for status in EVERY_STATUS {
        assert_eq!(
            status.action() == SurfaceAction::Present,
            status == SurfaceStatus::Ready,
            "{status:?} disagrees with itself about being a drawable frame"
        );
    }
}

#[test]
fn a_hidden_window_is_not_a_reason_to_rebuild_the_swapchain() {
    // Both fix themselves, and both arrive every frame while they last.
    assert_eq!(SurfaceStatus::Occluded.action(), SurfaceAction::Skip);
    assert_eq!(SurfaceStatus::Timeout.action(), SurfaceAction::Skip);
}

#[test]
fn a_stale_configuration_is_replaced_before_the_next_frame() {
    assert_eq!(SurfaceStatus::Outdated.action(), SurfaceAction::Reconfigure);
    assert_eq!(
        SurfaceStatus::Suboptimal.action(),
        SurfaceAction::Reconfigure
    );
}

#[test]
fn only_a_lost_surface_is_rebuilt() {
    // Rebuilding is the one response that throws away GPU state, so no
    // recoverable outcome may reach for it.
    for status in EVERY_STATUS {
        assert_eq!(
            status.action() == SurfaceAction::Recreate,
            status == SurfaceStatus::Lost,
            "{status:?} disagrees with itself about the surface still existing"
        );
    }
}

#[test]
fn a_validation_error_skips_the_frame_rather_than_ending_the_run() {
    // The error scope reports it. A panic here would replace that report
    // with a backtrace through the presentation path.
    assert_eq!(SurfaceStatus::Validation.action(), SurfaceAction::Skip);
}

fn profile(storage: wgpu::TextureFormat, view_formats: Vec<wgpu::TextureFormat>) -> SurfaceProfile {
    SurfaceProfile {
        config: wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: storage,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: 960,
            height: 540,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats,
        },
    }
}

/// Some phones can view what they show in no other format, and asking for one
/// ended the game before its first frame.
#[test]
fn the_interface_has_its_own_view_only_where_the_surface_allows_one() {
    use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};

    let desktop = profile(Rgba8UnormSrgb, vec![Rgba8Unorm]);
    assert_eq!(desktop.overlay_format(), Some(Rgba8Unorm));
    let browser = profile(Bgra8Unorm, vec![Bgra8UnormSrgb]);
    assert_eq!(browser.overlay_format(), Some(Bgra8Unorm));
    let phone = profile(Rgba8UnormSrgb, Vec::new());
    assert_eq!(phone.overlay_format(), None);
    assert_eq!(phone.view_format(), Rgba8UnormSrgb);
}

#[test]
fn a_profile_never_configures_a_zero_sized_surface() {
    let mut profile = profile(wgpu::TextureFormat::Rgba8UnormSrgb, Vec::new());

    profile.resize(0, 0);

    assert_eq!(profile.width(), 1);
    assert_eq!(profile.height(), 1);
}
