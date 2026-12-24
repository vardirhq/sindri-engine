//! Opening the window and getting a device, which is asynchronous in a
//! browser and routed back through the event loop.

use std::{future::Future, sync::Arc};

use sindri_gpu::{GpuContext, GpuError, GpuRequestOptions, WindowSurface};
use winit::{event_loop::EventLoop, window::Window};

use super::Host;
use super::app::{DesktopApp, DesktopError, WindowConfig};

/// The event name a browser host dispatches on `window` when startup or
/// gameplay fails.
///
/// Public because a page has to listen for something, and a name a page has to
/// guess is a name that goes stale silently.
#[cfg(target_arch = "wasm32")]
pub const FAILURE_EVENT: &str = "sindri:failed";

/// The event name a browser host dispatches on `window` once, when it has
/// presented the first frame the application says is really it — the moment
/// a page's loading screen can give way to the game.
#[cfg(target_arch = "wasm32")]
pub const READY_EVENT: &str = "sindri:ready";

/// The event name a browser host dispatches on `window` each time what the
/// application is waiting for moves on, with `{ loaded, total }` as its detail.
#[cfg(target_arch = "wasm32")]
pub const PROGRESS_EVENT: &str = "sindri:progress";

/// Tells the page how far loading has got. Best effort, as a failure is.
#[cfg(target_arch = "wasm32")]
pub(super) fn announce_progress(loaded: u64, total: u64) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let detail = js_sys::Object::new();
    // As numbers rather than BigInts: a page divides them, and a project is
    // nowhere near the 2^53 bytes where a double stops counting exactly.
    #[allow(clippy::cast_precision_loss)]
    let (loaded, total) = (loaded as f64, total as f64);
    let _ = js_sys::Reflect::set(&detail, &"loaded".into(), &loaded.into());
    let _ = js_sys::Reflect::set(&detail, &"total".into(), &total.into());
    let init = web_sys::CustomEventInit::new();
    init.set_detail(&detail);
    if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict(PROGRESS_EVENT, &init) {
        let _ = window.dispatch_event(&event);
    }
}

/// Tells the page the game is on screen. Best effort, as a failure is.
#[cfg(target_arch = "wasm32")]
pub(super) fn announce_ready() {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Ok(event) = web_sys::Event::new(READY_EVENT) {
        let _ = window.dispatch_event(&event);
    }
}

/// Tells the page a failure happened, with the message that describes it.
///
/// Best effort by design. Every step here can fail in a document that is being
/// torn down, and a failure to report a failure must not become the failure
/// anyone sees — the log line above has already recorded it either way.
#[cfg(target_arch = "wasm32")]
pub(super) fn announce_failure(message: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let detail = web_sys::CustomEventInit::new();
    detail.set_detail(&wasm_bindgen::JsValue::from_str(message));
    detail.set_bubbles(true);
    if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict(FAILURE_EVENT, &detail) {
        let _ = window.dispatch_event(&event);
    }
}

/// Reports a device that stops working once the game is running.
///
/// The device-lost callback and uncaptured errors arrive from the browser
/// outside any frame, with nothing to return them to. Without this a phone
/// whose GPU process resets, or a draw the device refuses, leaves the last
/// frame on the canvas with the page still answering touches: a frozen game
/// and no message, which nobody can report.
#[cfg(target_arch = "wasm32")]
fn watch_device(device: &wgpu::Device) {
    device.set_device_lost_callback(|reason, message| {
        // Destroyed is the device being let go on purpose, as the page closes.
        if reason == wgpu::DeviceLostReason::Destroyed {
            return;
        }
        let diagnostic = format!("The graphics device was lost: {message}");
        log::error!("{diagnostic}");
        announce_failure(&diagnostic);
    });
    device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
        let diagnostic = format!("The graphics device refused a request: {error}");
        log::error!("{diagnostic}");
        announce_failure(&diagnostic);
    }));
}

/// Reports a panic to the page as well as the console.
///
/// A panic after startup unwinds out of a browser callback: the console gets
/// the message, the event loop stops, and the canvas keeps its last frame.
/// Announced as a failure, the page shows what stopped instead.
#[cfg(target_arch = "wasm32")]
pub fn report_panics() {
    let console = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        console(info);
        // What went wrong first, since the page heads its report with the
        // first line; where it happened after, for whoever fixes it.
        let what = info.payload_as_str().unwrap_or("The game panicked");
        let report = match info.location() {
            Some(place) => format!("{what}\npanicked at {place}"),
            None => what.to_owned(),
        };
        announce_failure(&report);
    }));
}

/// Runs an application until its window closes.
///
/// Returns on native targets once the event loop exits. In a browser the event
/// loop is handed to the page and this returns immediately, which is the one
/// place the two targets genuinely differ.
pub fn run<A: DesktopApp>(config: WindowConfig) -> Result<(), DesktopError<A::Error>> {
    let event_loop = EventLoop::with_user_event().build()?;
    let host = Host::<A>::new(&event_loop, config);

    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;

        event_loop.spawn_app(host);
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut host = host;
        event_loop.run_app(&mut host)?;
        host.failure.map_or(Ok(()), Err)
    }
}

/// Runs an application in an Android activity until it is closed.
///
/// One process can do this once: the event loop cannot be made again, so the
/// caller ends the process when this returns.
#[cfg(target_os = "android")]
pub fn run_android<A: DesktopApp>(
    activity: winit::platform::android::activity::AndroidApp,
    config: WindowConfig,
) -> Result<(), DesktopError<A::Error>> {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    let event_loop = EventLoop::with_user_event()
        .with_android_app(activity)
        .build()?;
    let mut host = Host::<A>::new(&event_loop, config);
    event_loop.run_app(&mut host)?;
    host.failure.map_or(Ok(()), Err)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn spawn(future: impl Future<Output = ()> + 'static) {
    pollster::block_on(future);
}

#[cfg(target_arch = "wasm32")]
pub(super) fn spawn(future: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(future);
}

/// The device request, which is the only genuinely asynchronous part of startup.
pub(super) async fn open_surface(
    display: winit::event_loop::OwnedDisplayHandle,
    window: Arc<Window>,
) -> Result<(GpuContext, WindowSurface), GpuError> {
    let descriptor = wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display));
    // Whether to fall back has to be settled before there is an instance: once
    // a canvas has given out one kind of context it never gives another.
    #[cfg(all(target_arch = "wasm32", feature = "webgl"))]
    let instance = wgpu::util::new_instance_with_webgpu_detection(descriptor).await;
    #[cfg(not(all(target_arch = "wasm32", feature = "webgl")))]
    let instance = wgpu::Instance::new(descriptor);
    // How to build the surface, so a lost one can be built again the same way.
    let target = Arc::clone(&window);
    let source = move |instance: &wgpu::Instance| instance.create_surface(Arc::clone(&target));
    let surface = source(&instance)?;
    let gpu = GpuContext::request(&instance, Some(&surface), &GpuRequestOptions::default()).await?;
    #[cfg(target_arch = "wasm32")]
    watch_device(&gpu.device);
    let size = window.inner_size();
    let surface = WindowSurface::new(instance, surface, source, &gpu, size.width, size.height)?;
    Ok((gpu, surface))
}

/// What asynchronous platform work sends back into the event loop.
pub(super) enum Startup {
    Opened(Result<(GpuContext, WindowSurface), GpuError>),
    #[cfg(target_arch = "wasm32")]
    VisibilityChanged(bool),
    /// The page changed size, which in a browser is the window changing size.
    ///
    /// Logical pixels, because that is what a window is asked for; the browser
    /// applies the device's pixel ratio itself, so a phone gets the sharp
    /// surface it deserves without anything here knowing what a phone is.
    #[cfg(target_arch = "wasm32")]
    PageResized(f64, f64),
    /// Something the page's hidden text field heard: typed or composed text,
    /// a paste, or a key that edits.
    #[cfg(target_arch = "wasm32")]
    Input(sindri_platform::InputEvent),
}
