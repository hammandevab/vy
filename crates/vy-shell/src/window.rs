//! The window: `winit` for the window, input and DPI, and two ways to
//! present (SPEC-9.1.2: the only pixels, and the only GL context, are the
//! main process's), decided when the window opens and left for good on
//! any GL failure (docs/notes/m5-gpu.md, spec-fråga 66):
//!
//! 1. **OpenGL** (`gl` feature; Linux and Windows): the shell composites
//!    chrome and overlays with the page area transparent, the page is
//!    drawn by `vy_render::gl` into a framebuffer when its list changes,
//!    and both are put on the window (`crate::gl`). Within SPEC-11.3.2's
//!    tolerance of the reference.
//! 2. **CPU** (`softbuffer`): the page rasterized by
//!    `vy_render::Renderer`'s fast path – the reference's bytes, with
//!    damage tracking and bands on threads, itself falling back to the
//!    reference – into the shell's frame, of which only the rectangle that
//!    changed since the last present is converted and sent ([`Presented`]).
//!
//! A program built with this crate may draw the window its own way instead
//! ([`run_with`]); when that cannot be opened, the client's own ways are
//! tried as ever.
//!
//! The path is logged on stderr and in every tab's log (devtools).
//! Everything the window does is a call into [`Shell`]; nothing here
//! decides anything.

use crate::compose::to_xrgb;
use crate::external::SystemOpener;
use crate::keymap::{hid_code, modifier_bits};
use crate::pace::{self, PageDraw};
use crate::page::Source;
use crate::paths::{data_dir, scratch_dir};
use crate::shell::{Config, Cursor, Shell, Waker, FRAME_MS};
use std::collections::VecDeque;
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vy_render::RgbaImage;
/// The window system's crate, for a [`Painter`] to draw on its window.
pub use winit;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{
    DeviceEvent, DeviceId, ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{CursorGrabMode, CursorIcon, Fullscreen, Window, WindowAttributes, WindowId};

/// The user events of the loop.
#[derive(Debug)]
enum UserEvent {
    /// Something arrived in the shell's inbox, or from a gamepad.
    Wake,
    /// The platform's accessibility layer (SPEC-10.2.1).
    A11y(accesskit_winit::Event),
}

impl From<accesskit_winit::Event> for UserEvent {
    fn from(e: accesskit_winit::Event) -> Self {
        Self::A11y(e)
    }
}

struct App {
    /// What tab processes are started from ([`tab_exe`]).
    exe: std::path::PathBuf,
    shell: Option<Shell>,
    /// The GL path while it works.
    gpu: Option<Drawing>,
    /// Opens the way of drawing [`run_with`] was given, once.
    painter: Option<OpenPainter>,
    /// What the GL page framebuffer holds.
    gpu_page: gpu::Page,
    proxy: EventLoopProxy<UserEvent>,
    /// The AccessKit adapter (SPEC-10.2.1), made before the window shows.
    adapter: Option<accesskit_winit::Adapter>,
    /// True while an assistive technology listens: only then is the tree
    /// built, and only when its digest changed.
    a11y_active: bool,
    a11y_digest: Option<u64>,
    window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    presented: Presented,
    initial: Vec<Source>,
    modifiers: ModifiersState,
    held: Vec<i32>,
    next_tick: Instant,
    /// When the last frame was shown, for the time between frames
    /// (`pace`).
    last_shown: Option<Instant>,
    /// What each page frame the GPU drew with a 3D layer took in this
    /// thread, and its charge of the layer, in microseconds, in the order
    /// they were drawn: said when the window closes.
    layer_frames: Vec<(u32, u32)>,
    title: String,
    cursor: Cursor,
    ime_allowed: bool,
    /// The pointer is hidden and held for a page (SPEC appendix E), and
    /// whether the window system only confines it, so that it is put back
    /// in the middle when it has moved (X11).
    locked: Option<bool>,
    /// A confined pointer has left the middle.
    astray: bool,
    /// The machine's gamepads.
    pads: crate::pad::Pads,
    /// The window is in full screen, as the shell last asked
    /// (SPEC-11.3.9).
    full: bool,
}

/// A way of drawing the window that is not the client's own: a program built
/// with these crates may have one, and gives it to [`run_with`]. The client
/// has two of its own, and needs none.
///
/// It draws, and nothing else: which page shows and what it may do are the
/// shell's to say, as with the client's own ways. What a list may cost is
/// counted by whoever draws it (SPEC-5.3.3): [`vy_render::layer_charge`] and
/// [`vy_render::render_over`] do, for one that draws the 3D layer itself. A
/// layer it cannot draw is the client's to draw, with `PageLayer::raster`. An
/// error, or a panic, leaves it for the CPU path for good (SPEC-11.3.2).
pub trait Painter {
    /// What draws, for the tabs' logs and devtools.
    fn describe(&self) -> String;
    /// The window's drawable size changed, in physical pixels; never 0. A
    /// minimized window is not told of, and its frame is then of another
    /// size than the last said here: the frame's own size is the one to use.
    fn resize(&mut self, width: u32, height: u32);
    /// Draw the page [`Shell::page_layer`] gives, [`Shell::frame`] over it
    /// (transparent where the page shows), and show it. `changed` is the
    /// rows of the frame that differ from the last call's. The page's cost
    /// is reported with [`Shell::page_drawn`], or [`Shell::page_not_drawn`].
    /// Answers when the drawing was asked for, before it was shown, and how
    /// the page was drawn if it was drawn again.
    fn present(
        &mut self,
        shell: &mut Shell,
        changed: Option<(u32, u32)>,
    ) -> Result<(Instant, Option<PageDraw>), String>;
}

/// Makes a [`Painter`] for the window, which is not shown yet.
pub type OpenPainter = Box<dyn FnOnce(&Arc<Window>) -> Result<Box<dyn Painter>, String>>;

/// What draws the window, when it is not the CPU path.
enum Drawing {
    Gl(Box<gpu::Gpu>),
    Own(Box<dyn Painter>),
}

impl Drawing {
    fn describe(&self) -> String {
        match self {
            Drawing::Gl(g) => gpu::describe(g),
            Drawing::Own(p) => guarded("describe", || Ok(p.describe())).unwrap_or_else(|e| e),
        }
    }

    /// `Err` when it can draw no more.
    fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
        match self {
            Drawing::Gl(g) => gpu::resize(g, width, height),
            Drawing::Own(p) if width > 0 && height > 0 => {
                return guarded("resize", || {
                    p.resize(width, height);
                    Ok(())
                });
            }
            Drawing::Own(_) => {}
        }
        Ok(())
    }

    /// What is said of it when it is left.
    fn left(&self) -> &'static str {
        match self {
            Drawing::Gl(_) => "GL failed",
            Drawing::Own(_) => "the painter given failed",
        }
    }

    /// Lets go of it: what a painter does on its way out may break too.
    fn close(self) {
        let closed = guarded("close", || {
            drop(self);
            Ok(())
        });
        if let Err(e) = closed {
            eprintln!("vy-shell: {e}");
        }
    }
}

/// `step` of a painter, with a panic on its way as an error: what is drawn is
/// a page's display list, in the main process (SPEC-9.1.2).
fn guarded<T>(what: &str, step: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(step))
        .unwrap_or_else(|p| Err(format!("its {what} panicked: {}", said(&*p))))
}

/// The words of a panic.
pub(crate) fn said(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "no message".into())
}

/// A window with the painter `open` makes for it. The window is closed again
/// when it makes none.
fn own_painter(
    el: &ActiveEventLoop,
    attributes: WindowAttributes,
    open: OpenPainter,
) -> Result<(Arc<Window>, Box<dyn Painter>), String> {
    let window = Arc::new(el.create_window(attributes).map_err(|e| e.to_string())?);
    let painter = guarded("opening", || open(&window))?;
    Ok((window, painter))
}

/// Where a confined pointer is kept.
fn middle(size: PhysicalSize<u32>) -> PhysicalPosition<f64> {
    PhysicalPosition::new(f64::from(size.width / 2), f64::from(size.height / 2))
}

/// Whether a confined pointer has left the middle, by more than a window
/// system may round.
fn strays(at: PhysicalPosition<f64>, size: PhysicalSize<u32>) -> bool {
    let to = middle(size);
    (at.x - to.x).abs() > 1.0 || (at.y - to.y).abs() > 1.0
}

impl App {
    fn scale(&self) -> f64 {
        self.window.as_ref().map_or(1.0, |w| w.scale_factor())
    }

    /// Hand the shell what is pending, send a tick when due, and ask for
    /// a redraw and the right control flow.
    fn settle(&mut self, el: &ActiveEventLoop) {
        let Some(shell) = self.shell.as_mut() else {
            return;
        };
        shell.drain();
        shell.poll();
        // The gamepad, for the page that is shown (SPEC appendix L.33).
        self.pads.want(shell.pad_turn());
        if let Some(read) = self.pads.take() {
            shell.pad_read(read);
        }
        let now = Instant::now();
        if shell.wants_tick() && !shell.tick_pending() {
            if shell.animating() && now < self.next_tick {
                el.set_control_flow(ControlFlow::WaitUntil(self.next_tick));
            } else {
                shell.tick();
                self.next_tick = now + Duration::from_millis(FRAME_MS as u64);
                el.set_control_flow(if shell.animating() {
                    ControlFlow::WaitUntil(self.next_tick)
                } else {
                    ControlFlow::Wait
                });
            }
        } else {
            el.set_control_flow(ControlFlow::Wait);
        }
        // Live reload's next check (devtools).
        if let Some(d) = shell.poll_in() {
            let at = Instant::now() + d.max(Duration::from_millis(1));
            el.set_control_flow(match el.control_flow() {
                ControlFlow::WaitUntil(t) => ControlFlow::WaitUntil(t.min(at)),
                _ => ControlFlow::WaitUntil(at),
            });
        }
        if shell.quit() {
            // The last tab was closed: its process may still answer with
            // its storage; `shutdown` waits for that (one grace period at
            // most) and saves it.
            if let Some(shell) = self.shell.take() {
                shell.shutdown();
            }
            el.exit();
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        if shell.needs_redraw() {
            window.request_redraw();
        }
        let title = shell.title();
        if title != self.title {
            self.title = title;
            window.set_title(&self.title);
        }
        if self.a11y_active {
            if let Some(adapter) = self.adapter.as_mut() {
                let snap = shell.a11y_snapshot();
                let digest = snap.digest();
                if self.a11y_digest != Some(digest) {
                    self.a11y_digest = Some(digest);
                    adapter.update_if_active(|| crate::a11y::tree_update(&snap));
                }
            }
        }
        let full = shell.fullscreen();
        if full != self.full {
            self.full = full;
            window.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
        }
        let cursor = shell.cursor();
        if cursor != self.cursor {
            self.cursor = cursor;
            window.set_cursor(match cursor {
                Cursor::Arrow => CursorIcon::Default,
                Cursor::Hand => CursorIcon::Pointer,
                Cursor::Text => CursorIcon::Text,
            });
        }
        // The mouse lock (SPEC appendix E): locked where the window system
        // can, else confined and put back in the middle (X11); a window
        // that can do neither gives the page `b = 3`.
        let want = shell.pointer_locked();
        match (want, self.locked) {
            (true, None) => {
                let mode = if window.set_cursor_grab(CursorGrabMode::Locked).is_ok() {
                    Some(false)
                } else if window.set_cursor_grab(CursorGrabMode::Confined).is_ok() {
                    Some(true)
                } else {
                    None
                };
                match mode {
                    Some(confined) => {
                        window.set_cursor_visible(false);
                        self.locked = Some(confined);
                        self.astray = true;
                        shell.lock_held();
                    }
                    None => shell.lock_unavailable(),
                }
            }
            (false, Some(_)) => {
                let _ = window.set_cursor_grab(CursorGrabMode::None);
                window.set_cursor_visible(true);
                self.locked = None;
            }
            _ => {}
        }
        // Only when it has moved: the window system answers with an event
        // each time, and one after every event would never let a frame
        // through.
        if self.locked == Some(true) && self.astray {
            self.astray = false;
            let _ = window.set_cursor_position(middle(window.inner_size()));
        }
        let ime = shell.ime_area();
        let allowed = ime.is_some();
        if allowed != self.ime_allowed {
            self.ime_allowed = allowed;
            window.set_ime_allowed(allowed);
        }
        if let Some(r) = ime {
            window.set_ime_cursor_area(
                LogicalPosition::new(f64::from(r.x), f64::from(r.y)),
                LogicalSize::new(f64::from(r.w), f64::from(r.h)),
            );
        }
    }

    /// Present the shell's frame. Only what changed since the last
    /// present is converted (as much as the buffer's age needs) and
    /// handed to the window system as damage; a frame that changed
    /// nothing is presented whole, for an expose.
    fn present(&mut self, el: &ActiveEventLoop) {
        let started = Instant::now();
        if let (Some(g), Some(shell)) = (self.gpu.as_mut(), self.shell.as_mut()) {
            let presented = match g {
                Drawing::Gl(g) => gpu::present(g, shell, &mut self.presented, &mut self.gpu_page),
                Drawing::Own(p) => {
                    let (serial, frame) = shell.frame_counted();
                    let changed = self
                        .presented
                        .update_counted(serial, frame)
                        .map(|a| (a.y0, a.y1));
                    guarded("drawing", || p.present(shell, changed))
                }
            };
            match presented {
                Ok((drawn, page)) => {
                    if let Some(p) = &page {
                        if shell.layer_drawer() == Some(crate::shell::LayerDrawer::Gpu) {
                            let us = |d: std::time::Duration| {
                                d.as_micros().min(u128::from(u32::MAX)) as u32
                            };
                            self.layer_frames
                                .push((us(p.took), us(shell.layer_charge().unwrap_or_default())));
                        }
                    }
                    if let Some(line) = shell.take_layer_line() {
                        eprintln!("vy-shell: {line}");
                    }
                    let shown = Instant::now();
                    shell.presented(pace::Sample {
                        since: self.last_shown.map(|at| shown - at),
                        draw: drawn - started,
                        show: shown - drawn,
                        page,
                    });
                    self.last_shown = Some(shown);
                    return;
                }
                Err(e) => self.leave_gpu(el, e),
            }
        }
        let (Some(shell), Some(surface)) = (self.shell.as_mut(), self.surface.as_mut()) else {
            return;
        };
        let (serial, frame) = shell.frame_counted();
        let (Some(w), Some(h)) = (NonZeroU32::new(frame.width), NonZeroU32::new(frame.height))
        else {
            return;
        };
        // A new size (a resize, a DPI change) gives a new buffer, age 0.
        if surface.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buffer) = surface.buffer_mut() else {
            return;
        };
        if buffer.len() != (frame.width * frame.height) as usize {
            return;
        }
        let changed = self.presented.update_counted(serial, frame);
        match self.presented.stale(buffer.age(), frame) {
            Some(a) if a == Area::whole(frame) => to_xrgb(frame, &mut buffer),
            Some(a) => to_xrgb_area(frame, &mut buffer, a),
            None => {}
        }
        let drawn = Instant::now();
        let _ = match changed.and_then(Area::rect) {
            Some(rect) => buffer.present_with_damage(&[rect]),
            None => buffer.present(),
        };
        // On this path the shell draws the page into its own frame: the
        // time is in `draw`, and there is nothing to say of a GPU.
        if let Some(line) = shell.take_layer_line() {
            eprintln!("vy-shell: {line}");
        }
        let shown = Instant::now();
        shell.presented(pace::Sample {
            since: self.last_shown.map(|at| shown - at),
            draw: drawn - started,
            show: shown - drawn,
            page: None,
        });
        self.last_shown = Some(shown);
    }
}

/// The refresh rate of the screen `window` is on, in thousandths of a
/// hertz, when the window system says (devtools, "Bildtid").
fn screen_of(window: &Window) -> Option<u32> {
    window
        .current_monitor()
        .and_then(|m| m.refresh_rate_millihertz())
}

impl App {
    /// Leave the GL path, or the painter given, for the CPU path, for good: the shell draws the
    /// page into its frame again and `softbuffer` presents it. When the
    /// window cannot be given a CPU surface either there is nothing left
    /// to draw it with: the client says so and ends, as it does when that
    /// happens at startup, instead of standing with its last picture
    /// (granskning 0011:5). The pages' storage is saved on the way.
    fn leave_gpu(&mut self, el: &ActiveEventLoop, why: String) {
        let left = self.gpu.take();
        let why = format!(
            "{} failed ({why})",
            left.as_ref().map_or("GL failed", Drawing::left)
        );
        eprintln!("vy-shell: {why}; presenting on the CPU");
        if let Some(d) = left {
            d.close();
        }
        self.gpu_page = gpu::Page::default();
        self.presented = Presented::default();
        if let Some(window) = &self.window {
            self.surface = cpu_surface(window);
        }
        let Some(shell) = self.shell.as_mut() else {
            return;
        };
        if let Err(e) = fall_back_to_cpu(shell, &why, self.surface.is_some()) {
            eprintln!("vy-shell: {e}; exiting");
            if let Some(shell) = self.shell.take() {
                shell.shutdown();
            }
            el.exit();
        } else if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

/// The shell's part of leaving the GL path: it draws the page into its
/// own frame again, and every tab's log says why and what draws now.
/// `Err` when the window has no CPU surface to show that frame on
/// (`cpu_surface`): then nothing can.
fn fall_back_to_cpu(shell: &mut Shell, why: &str, cpu_surface: bool) -> Result<(), String> {
    shell.set_page_layer(false);
    shell.set_raster_path(format!(
        "{why}; {}",
        vy_render::Renderer::new(vy_render::RasterPath::Fast).describe()
    ));
    if cpu_surface {
        Ok(())
    } else {
        Err(format!(
            "{why} and the window has no surface for the CPU path either"
        ))
    }
}

/// A `softbuffer` surface on `window`, or `None` with a line on stderr.
fn cpu_surface(window: &Arc<Window>) -> Option<softbuffer::Surface<Arc<Window>, Arc<Window>>> {
    let context = match softbuffer::Context::new(window.clone()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("vy-shell: no drawing surface: {e}");
            return None;
        }
    };
    match softbuffer::Surface::new(&context, window.clone()) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("vy-shell: no drawing surface: {e}");
            None
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        // Invisible until the accessibility adapter exists (AccessKit
        // requires it).
        let attributes = WindowAttributes::default()
            .with_visible(false)
            .with_title("VyberWeb")
            .with_inner_size(LogicalSize::new(1024.0, 720.0))
            // No narrower than a question about identity needs for
            // its two lines (SPEC-11.3.8).
            .with_min_inner_size(LogicalSize::new(crate::chrome::MIN_WINDOW_W, 240.0));
        // The mark, from the program's own resources (build.rs).
        #[cfg(all(windows, target_env = "msvc"))]
        let attributes = {
            use winit::platform::windows::IconExtWindows;
            attributes.with_window_icon(winit::window::Icon::from_resource(1, None).ok())
        };
        let mut no_own = String::new();
        let own = self.painter.take().and_then(|open| {
            own_painter(el, attributes.clone(), open)
                .map_err(|e| no_own = format!("the painter given is not used ({e}); "))
                .ok()
        });
        let (window, gpu, no_gl) = match own {
            Some((w, p)) => (w, Some(Drawing::Own(p)), None),
            None => match gpu::open(el, attributes) {
                Ok((w, g, why)) => (Arc::new(w), g.map(|g| Drawing::Gl(Box::new(g))), why),
                Err(e) => {
                    eprintln!("vy-shell: cannot open a window: {e}");
                    el.exit();
                    return;
                }
            },
        };
        self.adapter = Some(accesskit_winit::Adapter::with_event_loop_proxy(
            el,
            &window,
            self.proxy.clone(),
        ));
        window.set_visible(true);
        // Why GL does not draw, where there was a reason, first in the
        // line that every tab's log and devtools' "Bildtid" show: a
        // release build on Windows has no stderr to say it on
        // (granskning 0028:1).
        let raster_line = no_own
            + &match &gpu {
                Some(g) => g.describe(),
                None => {
                    let cpu = vy_render::Renderer::new(vy_render::RasterPath::Fast).describe();
                    match &no_gl {
                        Some(why) => format!("GL not used ({why}); {cpu}"),
                        None => cpu,
                    }
                }
            };
        eprintln!(
            "vy-shell: presentation: {}; {raster_line}",
            match &gpu {
                Some(Drawing::Gl(_)) => "OpenGL",
                Some(Drawing::Own(_)) => "a painter of its own",
                None => "softbuffer, damage only",
            }
        );
        if gpu.is_none() {
            self.surface = cpu_surface(&window);
            if self.surface.is_none() {
                el.exit();
                return;
            }
        }
        let scale = window.scale_factor();
        let size = window.inner_size();
        let (w, h) = (
            (f64::from(size.width) / scale) as f32,
            (f64::from(size.height) / scale) as f32,
        );
        let proxy = self.proxy.clone();
        let waker = Waker::new(move || {
            let _ = proxy.send_event(UserEvent::Wake);
        });
        let data_dir = data_dir().unwrap_or_else(|| scratch_dir("data"));
        let config = Config {
            exe: Some(self.exe.clone()),
            // The compilation cache is on on every platform, Windows
            // included (granskning 0014:4, spec-fråga 62; decided by the
            // coordinator on the owner's delegation). An entry is keyed
            // by the module's own bytes and filled only by a tab process
            // loaded with them, before any code of the page runs: a
            // poisoned entry can only come from a module that breaks out
            // while it is compiled, and it only runs again for that same
            // module, which could repeat its break-out at every visit
            // without a cache. An entry never outlives the client version
            // that kept it (granskning 0014:1). That Windows's default
            // sandbox lets a tab process read files and reach the network
            // is a property of that sandbox, which strict mode closes,
            // not of the cache: the code runs in the same tab process
            // with or without it.
            code_cache: Some(crate::paths::code_cache_dir(&data_dir)),
            data_dir,
            headless: false,
            opener: Box::new(SystemOpener),
            clipboard: crate::clipboard::system_or_memory(),
            waker,
        };
        let mut shell = match Shell::new(config, w, h, scale as f32) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("vy-shell: {e}");
                el.exit();
                return;
            }
        };
        shell.set_raster_path(raster_line);
        shell.set_page_layer(gpu.is_some());
        shell.set_light_layers(true);
        self.gpu = gpu;
        let sources = std::mem::take(&mut self.initial);
        if sources.is_empty() {
            shell.open_tab(None);
            shell.key(crate::shell::hid::L, true, vy_abi::modifier::CTRL, false);
        } else {
            for s in sources {
                shell.open_tab(Some(s));
            }
        }
        shell.set_screen(screen_of(&window));
        self.shell = Some(shell);
        self.window = Some(window);
        self.settle(el);
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: UserEvent) {
        if let UserEvent::A11y(e) = event {
            match e.window_event {
                accesskit_winit::WindowEvent::InitialTreeRequested => {
                    // A full tree now, whatever was sent before.
                    self.a11y_active = true;
                    self.a11y_digest = None;
                }
                accesskit_winit::WindowEvent::ActionRequested(req) => {
                    if let Some(shell) = self.shell.as_mut() {
                        shell.a11y_action(&req);
                    }
                }
                accesskit_winit::WindowEvent::AccessibilityDeactivated => {
                    self.a11y_active = false;
                }
            }
        }
        self.settle(el);
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.settle(el);
    }

    /// The mouse's own movement, while it is locked for a page (SPEC-E.2.3):
    /// raw, without the pointer's acceleration where the system has it.
    fn device_event(&mut self, el: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if self.locked.is_none() {
            return;
        }
        let scale = self.scale();
        if let (DeviceEvent::MouseMotion { delta }, Some(shell)) = (event, self.shell.as_mut()) {
            // The system's raw movement, in about logical pixels at its
            // usual pointer speed (SPEC-11.3.5).
            shell.pointer_delta((delta.0 / scale) as f32, (delta.1 / scale) as f32);
            self.settle(el);
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(adapter), Some(window)) = (self.adapter.as_mut(), self.window.as_ref()) {
            adapter.process_event(window, &event);
        }
        let scale = self.scale();
        let Some(shell) = self.shell.as_mut() else {
            if let WindowEvent::CloseRequested = event {
                el.exit();
            }
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                if let Some(shell) = self.shell.take() {
                    shell.shutdown();
                }
                el.exit();
                return;
            }
            WindowEvent::Resized(PhysicalSize { width, height }) => {
                if let Some(window) = &self.window {
                    shell.set_screen(screen_of(window));
                }
                let kept = self.gpu.as_mut().map(|g| g.resize(width, height));
                shell.resize(
                    (f64::from(width) / scale) as f32,
                    (f64::from(height) / scale) as f32,
                    scale as f32,
                );
                if let Some(Err(e)) = kept {
                    return self.leave_gpu(el, e);
                }
            }
            // The window may be on another screen now.
            WindowEvent::Moved(_) => {
                if let Some(window) = &self.window {
                    shell.set_screen(screen_of(window));
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(window) = &self.window {
                    shell.set_screen(screen_of(window));
                }
                let size = self.window.as_ref().map(|w| w.inner_size());
                if let Some(size) = size {
                    let kept = self.gpu.as_mut().map(|g| g.resize(size.width, size.height));
                    shell.resize(
                        (f64::from(size.width) / scale_factor) as f32,
                        (f64::from(size.height) / scale_factor) as f32,
                        scale_factor as f32,
                    );
                    if let Some(Err(e)) = kept {
                        return self.leave_gpu(el, e);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.present(el);
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let (Some(true), Some(window)) = (self.locked, &self.window) {
                    self.astray = strays(position, window.inner_size());
                }
                shell.pointer_move((position.x / scale) as f32, (position.y / scale) as f32);
            }
            WindowEvent::CursorLeft { .. } => shell.pointer_leave(),
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => vy_abi::button::PRIMARY,
                    MouseButton::Right => vy_abi::button::SECONDARY,
                    MouseButton::Middle => vy_abi::button::MIDDLE,
                    MouseButton::Back => vy_abi::button::BACK,
                    MouseButton::Forward => vy_abi::button::FORWARD,
                    MouseButton::Other(_) => return,
                };
                shell.pointer_button(button, state == ElementState::Pressed);
            }
            WindowEvent::MouseWheel { delta, .. } => match delta {
                // winit: positive means the content moves right and down;
                // the page's SCROLL is the distance the view moves.
                MouseScrollDelta::LineDelta(x, y) => shell.scroll(-x, -y, true),
                MouseScrollDelta::PixelDelta(p) => {
                    shell.scroll(-(p.x / scale) as f32, -(p.y / scale) as f32, false)
                }
            },
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
                shell.set_modifiers(modifier_bits(self.modifiers));
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                let mods = modifier_bits(self.modifiers);
                let down = event.state == ElementState::Pressed;
                if let Some(code) = hid_code(event.physical_key) {
                    if down {
                        if !self.held.contains(&code) {
                            self.held.push(code);
                        }
                    } else {
                        self.held.retain(|c| *c != code);
                    }
                    // What winit makes up when the focus goes and comes
                    // back is no press of the user's (granskning 0056).
                    if is_synthetic {
                        shell.key_synthetic(code, down, mods);
                    } else {
                        shell.key(code, down, mods, event.repeat);
                    }
                }
                // Committed text, when the key is not a shortcut chord.
                if down && !is_synthetic && crate::keymap::produces_text(mods) {
                    if let Some(text) = event.text.as_deref() {
                        if !text.is_empty() && !text.chars().any(char::is_control) {
                            shell.text_input(text);
                        }
                    }
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => shell.text_input(&text),
            WindowEvent::Ime(_) => {}
            WindowEvent::Focused(true) => shell.set_focused(true),
            WindowEvent::Focused(false) => {
                shell.set_focused(false);
                // Held keys are released for the page (SPEC-5.2.6): the
                // host clears `key_down` on focus loss.
                let mods = modifier_bits(self.modifiers);
                for code in std::mem::take(&mut self.held) {
                    shell.key_synthetic(code, false, mods);
                }
            }
            _ => {}
        }
        self.settle(el);
    }
}

/// What has been presented, so a frame that changes a little converts
/// and sends a little (SPEC-13.2.2): the last frame's pixels and the
/// changed rectangle of each of the last few presents, for buffers that
/// come back some presents old (double buffering).
#[derive(Default)]
struct Presented {
    last: Option<RgbaImage>,
    /// The shell's count for `last` ([`Shell::frame_serial`]), when it
    /// was recorded with one.
    serial: Option<u64>,
    /// Newest last: the rectangle that changed in each present (`None`:
    /// nothing changed), at most [`Presented::HISTORY`].
    changes: VecDeque<Option<Area>>,
}

/// Physical pixels `x0..x1` × `y0..y1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

impl Area {
    fn whole(img: &RgbaImage) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: img.width,
            y1: img.height,
        }
    }

    fn union(self, o: Area) -> Area {
        Area {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    fn rect(self) -> Option<softbuffer::Rect> {
        Some(softbuffer::Rect {
            x: self.x0,
            y: self.y0,
            width: NonZeroU32::new(self.x1 - self.x0)?,
            height: NonZeroU32::new(self.y1 - self.y0)?,
        })
    }
}

impl Presented {
    const HISTORY: usize = 3;

    /// [`Presented::update`] for a frame the shell counts as `serial`:
    /// the frame of the count recorded last is that frame, pixel for
    /// pixel, and is not compared with it. In a large window the
    /// comparison is tens of megabytes read for every frame of a page
    /// that moves under a frame that stands still (the GL path; on the
    /// CPU path the page is in the frame, and its every frame has a new
    /// count).
    fn update_counted(&mut self, serial: u64, frame: &RgbaImage) -> Option<Area> {
        let same = self.serial == Some(serial)
            && self
                .last
                .as_ref()
                .is_some_and(|l| (l.width, l.height) == (frame.width, frame.height));
        if same {
            debug_assert!(self.last.as_ref().is_some_and(|l| l.data == frame.data));
            if self.changes.len() == Self::HISTORY {
                self.changes.pop_front();
            }
            self.changes.push_back(None);
            return None;
        }
        let changed = self.update(frame);
        self.serial = Some(serial);
        changed
    }

    /// Record `frame` as presented and return what changed since the last
    /// present: the whole frame when there was none or its size differs,
    /// `None` when every pixel is the same.
    fn update(&mut self, frame: &RgbaImage) -> Option<Area> {
        self.serial = None;
        let changed = match &self.last {
            Some(last) if (last.width, last.height) == (frame.width, frame.height) => {
                changed_area(last, frame)
            }
            _ => {
                self.changes.clear();
                Some(Area::whole(frame))
            }
        };
        match (&mut self.last, changed) {
            (Some(last), Some(a)) if (last.width, last.height) == (frame.width, frame.height) => {
                let w = frame.width as usize * 4;
                let (x0, x1) = (a.x0 as usize * 4, a.x1 as usize * 4);
                for y in a.y0 as usize..a.y1 as usize {
                    last.data[y * w + x0..y * w + x1]
                        .copy_from_slice(&frame.data[y * w + x0..y * w + x1]);
                }
            }
            (_, Some(_)) => self.last = Some(frame.clone()),
            (_, None) => {}
        }
        if self.changes.len() == Self::HISTORY {
            self.changes.pop_front();
        }
        self.changes.push_back(changed);
        changed
    }

    /// What a buffer last presented `age` presents ago lacks: the union
    /// of the changes since, or the whole frame when that is not known
    /// (`age` 0: a new buffer).
    fn stale(&self, age: u8, frame: &RgbaImage) -> Option<Area> {
        let age = usize::from(age);
        if age == 0 || age > self.changes.len() {
            return Some(Area::whole(frame));
        }
        self.changes
            .iter()
            .rev()
            .take(age)
            .flatten()
            .copied()
            .reduce(Area::union)
    }
}

/// The bounding box of the pixels that differ between two frames of the
/// same size, or `None`.
fn changed_area(a: &RgbaImage, b: &RgbaImage) -> Option<Area> {
    let w = a.width as usize * 4;
    let mut area: Option<Area> = None;
    for (y, (ra, rb)) in a
        .data
        .chunks_exact(w)
        .zip(b.data.chunks_exact(w))
        .enumerate()
    {
        if ra == rb {
            continue;
        }
        let first = ra.iter().zip(rb).position(|(p, q)| p != q).unwrap_or(0) / 4;
        let last = w / 4
            - ra.iter()
                .rev()
                .zip(rb.iter().rev())
                .position(|(p, q)| p != q)
                .unwrap_or(0)
                / 4;
        let row = Area {
            x0: first as u32,
            y0: y as u32,
            x1: last as u32,
            y1: y as u32 + 1,
        };
        area = Some(area.map_or(row, |u| u.union(row)));
    }
    area
}

/// [`to_xrgb`] over `area` of the frame only.
fn to_xrgb_area(img: &RgbaImage, out: &mut [u32], area: Area) {
    let w = img.width as usize;
    let (x0, x1) = (area.x0 as usize, area.x1 as usize);
    for y in area.y0 as usize..area.y1 as usize {
        let src = &img.data[(y * w + x0) * 4..(y * w + x1) * 4];
        for (px, dst) in src.chunks_exact(4).zip(&mut out[y * w + x0..y * w + x1]) {
            *dst = (u32::from(px[0]) << 16) | (u32::from(px[1]) << 8) | u32::from(px[2]);
        }
    }
}

/// The GL path (`gl` feature, not macOS).
#[cfg(all(feature = "gl", not(target_os = "macos")))]
mod gpu {
    use super::Presented;
    use crate::pace::PageDraw;
    use crate::shell::Shell;
    use std::time::Instant;
    use winit::event_loop::ActiveEventLoop;
    use winit::window::{Window, WindowAttributes};

    pub type Gpu = crate::gl::GlContext;
    /// What the page framebuffer holds.
    pub type Page = crate::gl::PageState;

    /// The window, with a GL context when one can be made and is a
    /// card's; without one, why (for the log).
    pub fn open(
        el: &ActiveEventLoop,
        attributes: WindowAttributes,
    ) -> Result<(Window, Option<Gpu>, Option<String>), String> {
        match crate::gl::open(el, attributes.clone()) {
            // A GL drawn by the CPU: the client's own software path
            // draws the same picture sooner on the same processor
            // (`gl::left_for_the_cpu`).
            Ok((w, g)) => {
                let keep = std::env::var_os("VY_GL_SOFTWARE").is_some();
                match crate::gl::left_for_the_cpu(g.software(), keep) {
                    Some(why) => {
                        eprintln!("vy-shell: GL not used ({why}); the CPU path");
                        drop(g);
                        Ok((w, None, Some(why)))
                    }
                    None => {
                        // A layer that takes a graphics card too long is
                        // left out (SPEC-11.3.4); a processor kept as one
                        // is slow for reasons of its own.
                        let mut g = g;
                        g.raster.time_layers(g.software().is_none());
                        Ok((w, Some(g), None))
                    }
                }
            }
            Err(no) => {
                eprintln!("vy-shell: no GL ({}); the CPU path", no.why);
                let why = Some(no.why.clone());
                match no.window {
                    Some(w) => Ok((w, None, why)),
                    None => el
                        .create_window(attributes)
                        .map(|w| (w, None, why))
                        .map_err(|e| e.to_string()),
                }
            }
        }
    }

    pub fn describe(g: &Gpu) -> String {
        g.describe()
    }

    pub fn resize(g: &Gpu, width: u32, height: u32) {
        g.resize(width, height);
    }

    /// Composite the shell's frame (transparent where the page shows),
    /// draw the page when it changed, present. `Err`: leave the GL path.
    /// A panic on the way is such an error (`gl::guarded`): what is drawn
    /// is a page's display list, in the main process (SPEC-9.1.2), and
    /// the CPU path, whose own last link is guarded the same way, draws
    /// it from then on.
    /// `Ok`: when the last GL call of the drawing was issued, before
    /// the swap, and how the page was drawn if it was drawn again
    /// (`pace`).
    pub fn present(
        g: &mut Gpu,
        shell: &mut Shell,
        presented: &mut Presented,
        page: &mut Page,
    ) -> Result<(Instant, Option<PageDraw>), String> {
        crate::gl::guarded("drawing", || {
            let (serial, frame) = shell.frame_counted();
            let changed = presented
                .update_counted(serial, frame)
                .map(|a| (a.y0, a.y1));
            let drew = g.compose(shell, changed, page).map_err(|e| e.to_string())?;
            let drawn = Instant::now();
            g.swap().map_err(|e| e.to_string())?;
            Ok((drawn, drew))
        })
    }
}

/// No GL path in this build: the CPU path only.
#[cfg(not(all(feature = "gl", not(target_os = "macos"))))]
mod gpu {
    use super::Presented;
    use crate::pace::PageDraw;
    use crate::shell::Shell;
    use std::time::Instant;
    use winit::event_loop::ActiveEventLoop;
    use winit::window::{Window, WindowAttributes};

    pub enum Gpu {}
    pub type Page = ();

    pub fn open(
        el: &ActiveEventLoop,
        attributes: WindowAttributes,
    ) -> Result<(Window, Option<Gpu>, Option<String>), String> {
        el.create_window(attributes)
            .map(|w| (w, None, None))
            .map_err(|e| e.to_string())
    }

    pub fn describe(g: &Gpu) -> String {
        match *g {}
    }

    pub fn resize(g: &Gpu, _: u32, _: u32) {
        match *g {}
    }

    pub fn present(
        g: &mut Gpu,
        _: &mut Shell,
        _: &mut Presented,
        _: &mut Page,
    ) -> Result<(Instant, Option<PageDraw>), String> {
        match *g {}
    }
}

/// The executable tab processes are started from, or why the window does
/// not open. Without one every page would run on a thread of this
/// process, outside the OS sandbox (SPEC-9.1.1, SPEC-9.1.3), and kept
/// code would be deserialized here (SPEC-9.4.2; granskning 0014:2): the
/// window refuses to start instead, as `--screenshot` does.
fn tab_exe(found: std::io::Result<std::path::PathBuf>) -> Result<std::path::PathBuf, String> {
    found.map_err(|e| {
        format!("cannot find the client's own executable to start tab processes from: {e}")
    })
}

/// Open the window with `sources` in tabs (an empty tab when none) and
/// run until it closes.
pub fn run(sources: Vec<Source>) -> Result<(), String> {
    start(sources, None)
}

/// [`run`], with the window drawn by the painter `open` makes, or by the
/// client's own ways when it makes none.
///
/// Every tab is a process of its own: this same program, started with `--tab`.
/// The program answers that with [`crate::tab::process`], before anything
/// else, or it opens a window for every tab without end.
pub fn run_with(sources: Vec<Source>, open: OpenPainter) -> Result<(), String> {
    start(sources, Some(open))
}

fn start(sources: Vec<Source>, painter: Option<OpenPainter>) -> Result<(), String> {
    let exe = tab_exe(crate::process::self_exe())?;
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| e.to_string())?;
    let proxy = event_loop.create_proxy();
    let waker = event_loop.create_proxy();
    let mut app = App {
        exe,
        shell: None,
        gpu: None,
        painter,
        gpu_page: gpu::Page::default(),
        proxy,
        adapter: None,
        a11y_active: false,
        a11y_digest: None,
        window: None,
        surface: None,
        presented: Presented::default(),
        initial: sources,
        modifiers: ModifiersState::empty(),
        held: Vec::new(),
        next_tick: Instant::now(),
        last_shown: None,
        layer_frames: Vec::new(),
        title: String::new(),
        cursor: Cursor::Arrow,
        ime_allowed: false,
        locked: None,
        astray: false,
        pads: crate::pad::Pads::new(move || {
            let _ = waker.send_event(UserEvent::Wake);
        }),
        full: false,
    };
    let ran = event_loop.run_app(&mut app).map_err(|e| e.to_string());
    if let Some(d) = app.gpu.take() {
        d.close();
    }
    if let Some(line) = layer_times(&app.layer_frames) {
        eprintln!("vy-shell: {line}");
    }
    ran
}

/// What the GPU's page frames with a 3D layer took in the window's
/// thread, in a line: the layer's charge on its own, and the whole page
/// frame (the charge, the GL calls and the 2D part). Not the GPU's own
/// time, which the GL test measures with `GL_TIME_ELAPSED`. The first
/// frame compiles the shaders and uploads the models, and is said apart.
/// `frames` are (whole, charge) in microseconds in the order drawn;
/// `None` when there were none. The Windows test build shows the line.
fn layer_times(frames: &[(u32, u32)]) -> Option<String> {
    let (&(first, _), rest) = frames.split_first()?;
    let ms = |us: u32| format!("{:.1}", f64::from(us) / 1000.0);
    let first = format!(
        "the first frame {} ms, shaders and uploads included",
        ms(first)
    );
    let tail = "in the window's thread, not the GPU's own time";
    if rest.is_empty() {
        return Some(format!("3D layer on the GPU: 1 frame, {first}; {tail}"));
    }
    let sorted = |of: fn(&(u32, u32)) -> u32| {
        let mut v: Vec<u32> = rest.iter().map(of).collect();
        v.sort_unstable();
        v
    };
    let (whole, charge) = (sorted(|f| f.0), sorted(|f| f.1));
    // The nearest rank: the smallest value at least `p` % of them are at
    // or under.
    let rank = |v: &[u32], p: usize| v[(v.len() * p).div_ceil(100).max(1) - 1];
    Some(format!(
        "3D layer on the GPU: {} frames after the first; charge median {} ms, 95 % within {} ms; \
         the whole page median {} ms, 95 % within {} ms, slowest {} ms; {first}; {tail}",
        rest.len(),
        ms(rank(&charge, 50)),
        ms(rank(&charge, 95)),
        ms(rank(&whole, 50)),
        ms(rank(&whole, 95)),
        ms(rank(&whole, 100)),
    ))
}

#[cfg(test)]
mod tests {
    /// A painter that breaks is an error, whose answer is the CPU path, and
    /// not the end of the client.
    #[test]
    fn a_painter_that_panics_is_an_error() {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let broke = super::guarded("drawing", || -> Result<(), String> { panic!("no") });
        std::panic::set_hook(hook);
        assert_eq!(broke, Err("its drawing panicked: no".to_string()));
        assert_eq!(super::guarded("drawing", || Ok(3)), Ok(3));
        assert_eq!(
            super::guarded::<()>("drawing", || Err("lost".into())),
            Err("lost".to_string())
        );
    }

    /// A window made small to nothing (minimized) is not told on; and one
    /// that breaks anywhere, also on its way out, ends nothing but itself.
    #[test]
    fn a_painter_is_not_given_an_empty_size_and_may_break() {
        use std::sync::{Arc, Mutex};
        struct P(Arc<Mutex<Vec<(u32, u32)>>>);
        impl Drop for P {
            fn drop(&mut self) {
                panic!("on the way out");
            }
        }
        impl super::Painter for P {
            fn describe(&self) -> String {
                panic!("no name")
            }
            fn resize(&mut self, w: u32, h: u32) {
                assert!(w < 50, "too wide");
                self.0.lock().unwrap().push((w, h));
            }
            fn present(
                &mut self,
                _: &mut crate::shell::Shell,
                _: Option<(u32, u32)>,
            ) -> Result<(std::time::Instant, Option<crate::pace::PageDraw>), String> {
                Err("draws nothing".into())
            }
        }
        let told = Arc::new(Mutex::new(Vec::new()));
        let mut d = super::Drawing::Own(Box::new(P(told.clone())));
        for (w, h) in [(10, 20), (0, 20), (10, 0), (0, 0), (30, 40)] {
            assert_eq!(d.resize(w, h), Ok(()));
        }
        assert_eq!(*told.lock().unwrap(), [(10, 20), (30, 40)]);
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let (wide, name) = (d.resize(60, 10), d.describe());
        d.close();
        std::panic::set_hook(hook);
        assert_eq!(wide, Err("its resize panicked: too wide".to_string()));
        assert_eq!(name, "its describe panicked: no name");
    }

    use super::*;

    /// A confined pointer that lies in the middle is left there: putting it
    /// back is an event of its own, and one for each event is no end.
    #[test]
    fn a_confined_pointer_is_put_back_once() {
        for (w, h) in [(1024, 720), (1023, 719), (1, 1)] {
            let size = PhysicalSize::new(w, h);
            let at = middle(size);
            assert!(!strays(at, size), "{w} by {h}");
            // What the window system may round it to.
            for d in [-1.0, 1.0] {
                assert!(!strays(PhysicalPosition::new(at.x + d, at.y - d), size));
            }
            assert!(strays(PhysicalPosition::new(at.x + 2.0, at.y), size));
            assert!(strays(PhysicalPosition::new(at.x, at.y - 40.0), size));
        }
    }

    /// The line the Windows test build shows of the GPU's 3D frames: the
    /// first apart, then the nearest ranks of the rest.
    #[test]
    fn the_3d_frames_are_said_in_a_line() {
        assert_eq!(layer_times(&[]), None);
        assert_eq!(
            layer_times(&[(412_000, 9_000)]).unwrap(),
            "3D layer on the GPU: 1 frame, the first frame 412.0 ms, shaders and uploads included; \
             in the window's thread, not the GPU's own time"
        );
        let mut frames = vec![(500_000, 30_000)];
        frames.extend((1..=100).rev().map(|n| (n * 1000, n * 100)));
        assert_eq!(
            layer_times(&frames).unwrap(),
            "3D layer on the GPU: 100 frames after the first; charge median 5.0 ms, 95 % within 9.5 ms; \
             the whole page median 50.0 ms, 95 % within 95.0 ms, slowest 100.0 ms; \
             the first frame 500.0 ms, shaders and uploads included; in the window's thread, not the GPU's own time"
        );
        // Ten frames: 95 % of them are within the slowest.
        let ten: Vec<(u32, u32)> = (0..=10).map(|n| (n * 1000, n * 100)).collect();
        assert!(layer_times(&ten)
            .unwrap()
            .contains("95 % within 10.0 ms, slowest 10.0 ms"));
    }

    fn frame(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> RgbaImage {
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                img.data[i..i + 4].copy_from_slice(&f(x, y));
            }
        }
        img
    }

    /// SPEC-9.1.1, SPEC-9.4.2 (granskning 0014:2): the window does not
    /// open without an executable to start tab processes from; it never
    /// falls back to running pages on threads of the main process.
    #[test]
    fn spec_9_1_1_no_window_without_a_tab_executable() {
        let gone = std::io::Error::new(std::io::ErrorKind::NotFound, "no such file");
        let why = tab_exe(Err(gone)).unwrap_err();
        assert!(
            why.contains("tab processes") && why.contains("no such file"),
            "{why}"
        );
        let exe = std::path::PathBuf::from("/proc/self/exe");
        assert_eq!(tab_exe(Ok(exe.clone())), Ok(exe));
    }

    /// SPEC-11.3.2 (granskning 0011:5): leaving the GPU path hands the
    /// page to the software path, or says that nothing can draw. A shell
    /// in layer mode (the window draws the page, the frame is transparent
    /// there) composites the page into its own frame again, opaque, and
    /// the tab's log says why; without a CPU surface for the window the
    /// answer is the message the client ends with.
    #[test]
    fn spec_11_3_2_leaving_gl_draws_on_the_cpu_or_says_why_not() {
        use crate::headless::{headless_shell, settle};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let hello = root.join("target/wasm/hello.wasm");
        assert!(hello.is_file(), "run tools/build_modules.sh");
        let mut shell = headless_shell(None, 320.0, 240.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(Source::File {
            path: hello,
            draft: None,
        }));
        settle(&mut shell, 1, Duration::from_secs(60)).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        shell.set_page_layer(true);
        let page = shell.layout().page;
        let at = |img: &RgbaImage| {
            let (x, y) = (
                (page.x + page.w / 2.0) as u32,
                (page.y + page.h / 2.0) as u32,
            );
            img.data[((y * img.width + x) * 4 + 3) as usize]
        };
        assert_eq!(
            at(shell.frame()),
            0,
            "the page area is the window's to draw"
        );

        assert_eq!(
            fall_back_to_cpu(&mut shell, "GL failed (the GL context was lost)", true),
            Ok(())
        );
        assert!(shell.needs_redraw());
        assert_eq!(at(shell.frame()), 255, "the shell draws the page again");
        assert!(shell.page_layer().is_none());
        assert!(
            shell
                .tab_logs(tab)
                .iter()
                .any(|l| l
                    .contains("GL failed (the GL context was lost); raster: fast software path")),
            "{:?}",
            shell.tab_logs(tab)
        );
        let why = fall_back_to_cpu(&mut shell, "GL failed (swap: no surface)", false).unwrap_err();
        assert!(
            why.contains("swap: no surface") && why.contains("no surface for the CPU path"),
            "{why}"
        );
        shell.shutdown();
    }

    /// A frame the shell counts as the one presented last is not
    /// compared with it: nothing changed, and the history says so. A new
    /// count is compared as ever, and may find nothing changed too.
    #[test]
    fn a_frame_of_the_same_count_is_not_compared() {
        let mut a = RgbaImage::new(8, 6);
        a.data.fill(200);
        let mut b = a.clone();
        b.data[(2 * 8 + 3) * 4] = 7;
        let mut p = Presented::default();
        assert_eq!(p.update_counted(4, &a), Some(Area::whole(&a)));
        assert_eq!(p.update_counted(4, &a), None);
        assert_eq!(
            p.update_counted(5, &a),
            None,
            "another count, the same pixels"
        );
        assert_eq!(p.update_counted(5, &a), None);
        let changed = p.update_counted(6, &b).expect("a pixel changed");
        assert_eq!(
            (changed.x0, changed.y0, changed.x1, changed.y1),
            (3, 2, 4, 3)
        );
        // A buffer two presents old lacks that change, one a present old
        // lacks nothing after another frame of the same count.
        assert_eq!(p.update_counted(6, &b), None);
        assert_eq!(p.stale(1, &b), None);
        assert_eq!(p.stale(2, &b), Some(changed));
        // A frame recorded without a count is compared with the next,
        // whatever that one's count: the count recorded before is not
        // kept for it.
        assert_eq!(p.update(&a).map(|c| (c.x0, c.y0)), Some((3, 2)));
        assert_eq!(
            p.update_counted(6, &b).map(|c| (c.x0, c.y0)),
            Some((3, 2)),
            "compared, and found changed"
        );
        assert_eq!(p.update_counted(6, &b), None);
        // Another size is a whole new frame whatever its count.
        let c = RgbaImage::new(4, 4);
        assert_eq!(p.update_counted(6, &c), Some(Area::whole(&c)));
        // The count is kept with the frame it was recorded for, and not
        // with one recorded without.
        assert_eq!(p.serial, Some(6));
        assert_eq!(
            p.update_counted(7, &c),
            None,
            "another count, the same pixels"
        );
        assert_eq!(p.serial, Some(7));
        assert_eq!(p.update(&c), None);
        assert_eq!(p.serial, None);
    }

    /// SPEC-13.2.2, SPEC-9.6.1: the window converts and sends what changed
    /// since the last present – the bounding box of the changed pixels –
    /// and, for a buffer some presents old, everything changed since it
    /// was last shown; a new size or a new buffer is the whole frame; the
    /// pixels a buffer ends up with are the frame's, whatever its age.
    #[test]
    fn spec_13_2_2_present_converts_what_changed() {
        let white = |_, _| [255, 255, 255, 255];
        let a = frame(40, 30, white);
        let mut b = a.clone();
        for (x, y) in [(5, 7), (12, 9)] {
            b.data[((y * 40 + x) * 4) as usize] = 0;
        }
        let mut c = b.clone();
        c.data[((20 * 40 + 30) * 4 + 1) as usize] = 7;
        let mut p = Presented::default();
        assert_eq!(p.update(&a), Some(Area::whole(&a)), "first present");
        let ab = p.update(&b);
        assert_eq!(
            ab,
            Some(Area {
                x0: 5,
                y0: 7,
                x1: 13,
                y1: 10
            })
        );
        assert_eq!(p.update(&b), None, "nothing changed");
        let bc = p.update(&c).unwrap();
        assert_eq!(
            bc,
            Area {
                x0: 30,
                y0: 20,
                x1: 31,
                y1: 21
            }
        );
        assert_eq!(p.stale(1, &c), Some(bc));
        assert_eq!(p.stale(2, &c), Some(bc), "the frame before changed nothing");
        assert_eq!(p.stale(3, &c), Some(ab.unwrap().union(bc)));
        assert_eq!(p.stale(0, &c), Some(Area::whole(&c)), "a new buffer");
        assert_eq!(p.stale(9, &c), Some(Area::whole(&c)), "older than known");
        // A buffer two presents old ends up with exactly the frame.
        let mut words = vec![0u32; 40 * 30];
        to_xrgb(&a, &mut words);
        to_xrgb_area(&c, &mut words, p.stale(3, &c).unwrap());
        let mut want = vec![0u32; 40 * 30];
        to_xrgb(&c, &mut want);
        assert_eq!(words, want);
        // A new size starts over.
        let small = frame(10, 10, white);
        assert_eq!(p.update(&small), Some(Area::whole(&small)));
        assert_eq!(p.stale(2, &small), Some(Area::whole(&small)));
        assert!(Area::whole(&small).rect().is_some());
        assert!(Area {
            x0: 3,
            y0: 3,
            x1: 3,
            y1: 4
        }
        .rect()
        .is_none());
    }
}
