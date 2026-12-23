//! The windowed host: who owns the window, the event loop, and the frame.
//!
//! Both proof examples used to carry this themselves, and they carried the
//! same thing — a four-state startup, an async device request routed back
//! through the event loop, a redraw that measures its own delta, and a browser
//! canvas lookup behind a target conditional. Written twice, it was two things
//! to keep in agreement. Written here, an application supplies what is
//! actually its own: how to build itself, what to do with a frame of time, and
//! how to draw.
//!
//! `app` is that contract, `startup` is getting a window and a device, and
//! this file is the loop between them.

mod app;
mod cursor;
mod page_size;
mod startup;
#[cfg(target_arch = "wasm32")]
mod text_entry;
mod text_sync;
mod typing;
mod visibility;

use self::startup::{Startup, open_surface};

pub use app::{AppContext, DesktopApp, DesktopError, Flow, WindowConfig, WindowIcon};
#[cfg(target_arch = "wasm32")]
pub use startup::report_panics;
pub use startup::run;
#[cfg(target_os = "android")]
pub use startup::run_android;

#[cfg(target_arch = "wasm32")]
use self::page_size::PageSizeListener;
#[cfg(target_arch = "wasm32")]
use self::visibility::VisibilityListener;

use std::sync::Arc;

use sindri_gpu::{GpuContext, WindowSurface};
use sindri_platform::{FrameTimer, GamepadReader, InputEvent};
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Window, WindowId},
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

use crate::{WindowClock, input_event};

use self::startup::spawn;

#[cfg(target_arch = "wasm32")]
use self::startup::announce_failure;

struct Running<A> {
    /// Pads, which no window system reports, asked once a frame.
    pads: GamepadReader,
    gpu: GpuContext,
    surface: WindowSurface,
    app: A,
    clock: WindowClock,
    timer: FrameTimer,
}

enum State<A> {
    Waiting,
    Opening,
    Running(Box<Running<A>>),
    Stopped,
}

struct Host<A: DesktopApp> {
    config: WindowConfig,
    proxy: EventLoopProxy<Startup>,
    window: Option<Arc<Window>>,
    state: State<A>,
    failure: Option<DesktopError<A::Error>>,
    page_visible: bool,
    /// Whether the page has been told the game is on screen.
    announced_ready: bool,
    /// The progress the page was last told, so it hears each change once.
    announced_progress: Option<(u64, u64)>,
    cursor: cursor::CursorCapture,
    /// The modifiers held now, which decide whether a key press types.
    modifiers: winit::keyboard::ModifiersState,
    /// What a key press typed and whether an IME is composing, so composed
    /// text is not committed twice.
    typist: typing::Typist,
    #[cfg(target_arch = "wasm32")]
    _visibility_listener: Option<VisibilityListener>,
    #[cfg(target_arch = "wasm32")]
    _page_size_listener: Option<PageSizeListener>,
    /// Whether the app was editing text at the end of the last frame.
    editing_text: bool,
    /// The page's hidden text field, made once the canvas exists.
    #[cfg(target_arch = "wasm32")]
    text_entry: Option<text_entry::TextEntry>,
    /// The system clipboard, opened when first needed.
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    clipboard: Option<arboard::Clipboard>,
}

impl<A: DesktopApp> Host<A> {
    fn new(event_loop: &EventLoop<Startup>, config: WindowConfig) -> Self {
        let proxy = event_loop.create_proxy();
        #[cfg(target_arch = "wasm32")]
        let visibility_listener = VisibilityListener::new(proxy.clone());
        #[cfg(target_arch = "wasm32")]
        let page_size_listener = PageSizeListener::new(proxy.clone());
        #[cfg(target_arch = "wasm32")]
        let page_visible = visibility_listener
            .as_ref()
            .is_none_or(VisibilityListener::visible);
        #[cfg(not(target_arch = "wasm32"))]
        let page_visible = true;

        Self {
            config,
            proxy,
            window: None,
            state: State::Waiting,
            failure: None,
            page_visible,
            announced_ready: false,
            announced_progress: None,
            cursor: cursor::CursorCapture::default(),
            modifiers: winit::keyboard::ModifiersState::empty(),
            typist: typing::Typist::default(),
            #[cfg(target_arch = "wasm32")]
            _visibility_listener: visibility_listener,
            #[cfg(target_arch = "wasm32")]
            _page_size_listener: page_size_listener,
            editing_text: false,
            #[cfg(target_arch = "wasm32")]
            text_entry: None,
            #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
            clipboard: None,
        }
    }

    /// Records the first failure and stops. A host that kept drawing after
    /// gameplay failed would replace the error with whatever happened next.
    ///
    /// It is *logged* as well as recorded, and that is not belt and braces. On
    /// a desktop the recorded error is returned by [`run`], which prints it. In
    /// a browser there is nobody to return to — `spawn_app` hands the loop to
    /// the page and `run` has already returned `Ok` — so a failure recorded and
    /// not logged is a failure that happens in silence. The first time this
    /// engine was loaded in a browser it stopped at the device request and said
    /// nothing at all, which is what this line is for.
    ///
    /// A log line is still only half of it, because a player has no console. In
    /// a browser the failure is also announced as a DOM event, so the page can
    /// show it. The engine deliberately does not know what that page looks
    /// like: it names the failure and the page decides what to do with it,
    /// which is the same arrangement as the canvas it is handed rather than
    /// creates.
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: DesktopError<A::Error>) {
        let diagnostic = error.diagnostic();
        log::error!("{diagnostic}");
        #[cfg(target_arch = "wasm32")]
        announce_failure(&diagnostic);
        if self.failure.is_none() {
            self.failure = Some(error);
        }
        self.close();
        event_loop.exit();
    }

    fn attributes(&self) -> winit::window::WindowAttributes {
        let mut attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(winit::dpi::LogicalSize::new(
                self.config.width,
                self.config.height,
            ));

        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.config.fullscreen {
                attributes =
                    attributes.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
            }
            if let Some(icon) = self.config.icon.clone() {
                match winit::window::Icon::from_rgba(icon.rgba, icon.width, icon.height) {
                    Ok(icon) => attributes = attributes.with_window_icon(Some(icon)),
                    Err(error) => log::warn!("the window icon cannot be used: {error}"),
                }
            }
        }

        // In a browser the page *is* the window, so a project's requested size
        // is the wrong answer to a question the page already answers. Asking
        // for one there left a phone showing a 960 by 540 letterbox in the
        // middle of an empty screen.
        #[cfg(target_arch = "wasm32")]
        if let Some((width, height)) = page_size::page_size() {
            attributes = attributes.with_inner_size(winit::dpi::LogicalSize::new(width, height));
        }

        #[cfg(target_arch = "wasm32")]
        if let Some(id) = &self.config.canvas_id {
            use winit::platform::web::WindowAttributesExtWebSys;

            let canvas = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| document.get_element_by_id(id))
                .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());
            attributes = attributes.with_canvas(canvas);
        }

        attributes
    }

    fn window_metrics(&self) -> (f64, [f64; 2]) {
        let scale_factor = self
            .window
            .as_ref()
            .map_or(1.0, |window| window.scale_factor());

        // Winit's Web canvas scale factor does not reliably describe the CSS
        // viewport on every mobile browser. The DOM owns that logical size, so
        // use it directly instead of deriving it from the GPU surface.
        #[cfg(target_arch = "wasm32")]
        if let Some((width, height)) = page_size::page_size() {
            return (scale_factor, [width, height]);
        }

        let logical_size = self.window.as_ref().map_or(
            [f64::from(self.config.width), f64::from(self.config.height)],
            |window| {
                let size = window.inner_size().to_logical::<f64>(scale_factor);
                [size.width, size.height]
            },
        );
        (scale_factor, logical_size)
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<(), A::Error> {
        let (scale_factor, logical_size) = self.window_metrics();
        let State::Running(running) = &mut self.state else {
            return Ok(());
        };
        running.surface.resize(&running.gpu.device, width, height);
        let context = AppContext {
            gpu: &running.gpu,
            surface: &running.surface,
            scale_factor,
            logical_size,
            overlay: None,
        };
        running.app.resize(&context)?;
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    fn set_visibility(&mut self, event_loop: &ActiveEventLoop, visible: bool) {
        self.page_visible = visible;
        if !visible {
            self.release_cursor();
        }
        let result = match &mut self.state {
            State::Running(running) => {
                if visible {
                    running.timer.reset();
                }
                running.app.visibility_changed(visible)
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.fail(event_loop, DesktopError::App(error));
            return;
        }
        if visible && let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// One frame: advance by real elapsed time, then draw if a texture arrives.
    fn frame(&mut self) -> Result<Flow, DesktopError<A::Error>> {
        let (scale_factor, logical_size) = self.window_metrics();
        let State::Running(running) = &mut self.state else {
            return Ok(Flow::Continue);
        };

        let app = &mut running.app;
        running.pads.poll(|event| app.input(event));
        if let Some(window) = &self.window {
            self.cursor.sync(window, &mut running.app);
        }
        let delta = running.timer.tick(&running.clock);
        let flow = running.app.update(delta).map_err(DesktopError::App)?;
        if flow == Flow::Exit {
            self.release_cursor();
            return Ok(flow);
        }
        if let Some(lock) = running.app.take_pointer_lock_request()
            && let Some(window) = &self.window
        {
            self.cursor.request(window, &mut running.app, lock);
        }
        self.sync_text_entry();
        let State::Running(running) = &mut self.state else {
            return Ok(Flow::Continue);
        };

        let Some(frame) = running.surface.acquire(&running.gpu.device)? else {
            // Skipped. The surface has already recovered if it needed to.
            return Ok(flow);
        };

        // Made with the surface's view format rather than the texture's own,
        // which is what lets a canvas that stores non-sRGB bytes still be drawn
        // through an sRGB view. They are the same format wherever the surface
        // offered sRGB directly.
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(running.surface.format()),
            ..wgpu::TextureViewDescriptor::default()
        });
        // The same texture without the encode, which the interface is
        // composited onto in sRGB, as a browser composites a page.
        let overlay = running.surface.overlay_view(&frame.texture);
        let context = AppContext {
            gpu: &running.gpu,
            surface: &running.surface,
            scale_factor,
            logical_size,
            overlay: overlay.as_ref(),
        };
        running
            .app
            .render(&context, &view)
            .map_err(DesktopError::App)?;

        if let Some(window) = &self.window {
            window.pre_present_notify();
        }
        let ready = running.app.ready();
        let progress = running.app.progress();
        running.gpu.queue.present(frame);
        if !self.announced_ready && progress.is_some() && progress != self.announced_progress {
            self.announced_progress = progress;
            #[cfg(target_arch = "wasm32")]
            if let Some((loaded, total)) = progress {
                startup::announce_progress(loaded, total);
            }
        }
        if ready && !self.announced_ready {
            self.announced_ready = true;
            #[cfg(target_arch = "wasm32")]
            startup::announce_ready();
        }
        Ok(flow)
    }
}

impl<A: DesktopApp> ApplicationHandler<Startup> for Host<A> {
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.close();
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta } = event
            && let Some(window) = &self.window
            && let State::Running(running) = &mut self.state
        {
            self.cursor.sync(window, &mut running.app);
            if let Some(input) = self.cursor.motion(delta) {
                running.app.input(input);
            }
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if matches!(self.state, State::Running(_)) {
            let result = match &mut self.state {
                State::Running(running) => {
                    running.timer.reset();
                    #[cfg(target_os = "android")]
                    if let Err(error) = running.surface.recreate(&running.gpu.device) {
                        return self.fail(event_loop, DesktopError::Gpu(error));
                    }
                    running.app.resume()
                }
                _ => unreachable!(),
            };
            if let Err(error) = result {
                self.fail(event_loop, DesktopError::App(error));
            } else if let Some(window) = &self.window {
                window.request_redraw();
            }
            return;
        }

        if !matches!(self.state, State::Waiting) {
            return;
        }
        self.state = State::Opening;

        let window = match event_loop.create_window(self.attributes()) {
            Ok(window) => Arc::new(window),
            Err(error) => return self.fail(event_loop, DesktopError::Window(error)),
        };
        self.window = Some(Arc::clone(&window));

        let display = event_loop.owned_display_handle();
        let proxy = self.proxy.clone();
        spawn(async move {
            let opened = open_surface(display, window).await;
            if proxy.send_event(Startup::Opened(opened)).is_err() {
                log::error!("the event loop closed before the GPU was ready");
            }
        });
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.release_cursor();
        let result = match &mut self.state {
            State::Running(running) => {
                running.timer.reset();
                running.app.suspend()
            }
            _ => Ok(()),
        };
        if let Err(error) = result {
            self.fail(event_loop, DesktopError::App(error));
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Startup) {
        #[cfg(target_arch = "wasm32")]
        let opened = match event {
            Startup::VisibilityChanged(visible) => {
                self.set_visibility(event_loop, visible);
                return;
            }
            Startup::PageResized(width, height) => {
                if let Some(window) = &self.window {
                    // Requested rather than set: the browser decides what a
                    // canvas actually becomes, and winit reports the result
                    // back through the ordinary resize path.
                    let _ = window.request_inner_size(winit::dpi::LogicalSize::new(width, height));
                }
                return;
            }
            Startup::Input(input) => {
                if let State::Running(running) = &mut self.state {
                    running.app.input(input);
                }
                return;
            }
            Startup::Opened(opened) => opened,
        };

        #[cfg(not(target_arch = "wasm32"))]
        let Startup::Opened(opened) = event;

        let (gpu, surface) = match opened {
            Ok(parts) => parts,
            Err(error) => return self.fail(event_loop, DesktopError::Gpu(error)),
        };

        log::info!(
            "using GPU adapter '{}' via {:?}",
            gpu.capabilities.adapter_name,
            gpu.capabilities.backend
        );

        let (scale_factor, logical_size) = self.window_metrics();
        let mut app = {
            let context = AppContext {
                gpu: &gpu,
                surface: &surface,
                scale_factor,
                logical_size,
                overlay: None,
            };
            match A::create(&context) {
                Ok(app) => app,
                Err(error) => return self.fail(event_loop, DesktopError::App(error)),
            }
        };
        if let Err(error) = app.visibility_changed(self.page_visible) {
            return self.fail(event_loop, DesktopError::App(error));
        }

        self.state = State::Running(Box::new(Running {
            pads: GamepadReader::new(),
            gpu,
            surface,
            app,
            clock: WindowClock::new(),
            timer: FrameTimer::new(),
        }));

        // The window may have been resized while the device was being requested.
        if let Some(window) = &self.window {
            let size = window.inner_size();
            if let Err(error) = self.resize(size.width, size.height) {
                self.fail(event_loop, DesktopError::App(error));
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self
            .window
            .as_ref()
            .is_none_or(|window| window.id() != window_id)
        {
            return;
        }

        if matches!(
            event,
            WindowEvent::Focused(false) | WindowEvent::CloseRequested
        ) || matches!(&event, WindowEvent::KeyboardInput { event, .. }
                if event.state == winit::event::ElementState::Pressed
                    && event.physical_key == winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape))
        {
            self.release_cursor();
        }
        let scale_factor = self
            .window
            .as_ref()
            .map_or(1.0, |window| window.scale_factor());
        // The canvas giving its focus to the page's text field is not the
        // window losing focus; the field reports a real loss itself.
        #[cfg(target_arch = "wasm32")]
        let to_text_entry = matches!(event, WindowEvent::Focused(false))
            && self
                .text_entry
                .as_ref()
                .is_some_and(text_entry::TextEntry::has_focus);
        #[cfg(not(target_arch = "wasm32"))]
        let to_text_entry = false;
        if let Some(input) = input_event(&event, scale_factor)
            && !to_text_entry
            && let State::Running(running) = &mut self.state
        {
            running.app.input(input);
        }
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        self.paste(&event);

        if let WindowEvent::ModifiersChanged(modifiers) = &event {
            self.modifiers = modifiers.state();
        }
        if let Some(text) = self.typist.typed(&event, self.modifiers)
            && let State::Running(running) = &mut self.state
        {
            for c in text.chars().filter(|c| !c.is_control()) {
                running.app.input(InputEvent::TextInput(c));
            }
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Err(error) = self.resize(size.width, size.height) {
                    self.fail(event_loop, DesktopError::App(error));
                }
            }
            WindowEvent::RedrawRequested => match self.frame() {
                Ok(Flow::Exit) => event_loop.exit(),
                Ok(Flow::Continue) => {
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                }
                Err(error) => self.fail(event_loop, error),
            },
            WindowEvent::Occluded(false) => {
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }
}
