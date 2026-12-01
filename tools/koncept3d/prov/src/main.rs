//! The 3D layer proposal (docs/3d-lager) on a real GPU.
//!
//! Draws the facit's two views and compares them with the facit, times
//! frames on the GPU at two sizes, writes `rapport.txt`, and then shows the
//! scene with the camera moving between the two views until Esc.
//!
//! `--check` (CI under Xvfb): only the comparison; the exit code says
//! whether the frames look like the facit.

mod layer;
mod reference;
mod scene;

use std::f32::consts::PI;
use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::Instant;

use glow::HasContext;
use glutin::config::{ConfigTemplateBuilder, GlConfig};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, GlProfile, NotCurrentGlContext, PossiblyCurrentContext,
    Version,
};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use layer::{Layer, Target, View};
use scene::Scene;

/// By default a frame looks like the facit when at most this share of its
/// pixels differ from it by more than [`LOOK_STEP`] of 255 in some channel
/// (`--limit` sets another; CI, on llvmpipe as the facit, a far smaller
/// one). Set before any GPU but llvmpipe had drawn the scene: what an
/// NVIDIA, AMD or Intel GPU reaches is what this program is for. Coarse:
/// the whole figure is under 0.5 % of Hopp's frame.
const LOOK_LIMIT: f64 = 0.005;
const LOOK_STEP: u8 = 16;
/// Frames drawn between two looks at the window while timing.
const CHUNK: usize = 10;

struct Options {
    scene: PathBuf,
    facit: PathBuf,
    out: PathBuf,
    check: bool,
    frames: usize,
    warmup: usize,
    limit: f64,
    reference: bool,
}

fn options() -> Result<Options, String> {
    let here = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut o = Options {
        scene: here.join("scen.bin"),
        facit: here.join("facit"),
        out: here.clone(),
        check: false,
        frames: 300,
        warmup: 30,
        limit: LOOK_LIMIT,
        reference: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{a} wants a value"));
        match a.as_str() {
            "--scene" => o.scene = value()?.into(),
            "--facit" => o.facit = value()?.into(),
            "--out" => o.out = value()?.into(),
            "--frames" => o.frames = value()?.parse().map_err(|e| format!("--frames: {e}"))?,
            "--warmup" => o.warmup = value()?.parse().map_err(|e| format!("--warmup: {e}"))?,
            "--limit" => o.limit = value()?.parse().map_err(|e| format!("--limit: {e}"))?,
            "--check" => o.check = true,
            "--reference" => o.reference = true,
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(o)
}

/// How two RGB images of one size differ.
struct Diff {
    any: f64,
    over: [f64; 3],
    mean: f64,
}

const STEPS: [u8; 3] = [8, LOOK_STEP, 32];

fn diff(a: &[u8], b: &[u8]) -> Diff {
    let n = (a.len() / 3).max(1) as f64;
    let (mut any, mut over, mut sum) = (0usize, [0usize; 3], 0u64);
    for (p, q) in a.chunks_exact(3).zip(b.chunks_exact(3)) {
        let d = (0..3).map(|i| p[i].abs_diff(q[i])).max().unwrap();
        any += usize::from(d > 0);
        for (k, step) in STEPS.iter().enumerate() {
            over[k] += usize::from(d > *step);
        }
        sum += (0..3).map(|i| u64::from(p[i].abs_diff(q[i]))).sum::<u64>();
    }
    Diff {
        any: any as f64 / n,
        over: over.map(|v| v as f64 / n),
        mean: sum as f64 / (n * 3.0),
    }
}

fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let rgb = match info.color_type {
        png::ColorType::Rgb => buf,
        png::ColorType::Rgba => buf
            .chunks_exact(4)
            .flat_map(|p| [p[0], p[1], p[2]])
            .collect(),
        other => return Err(format!("{}: colour type {other:?}", path.display())),
    };
    Ok((info.width, info.height, rgb))
}

fn write_png(path: &Path, w: u32, h: u32, rgb: &[u8]) -> Result<(), String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        wr.write_image_data(rgb).map_err(|e| e.to_string())?;
        wr.finish().map_err(|e| e.to_string())?;
    }
    fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

struct Gl {
    gl: glow::Context,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    window: Window,
}

fn open_gl(el: &ActiveEventLoop) -> Result<Gl, String> {
    let attrs = Window::default_attributes()
        .with_title("Vy 3D test")
        .with_inner_size(LogicalSize::new(1280.0, 800.0));
    let template = ConfigTemplateBuilder::new().with_transparency(false);
    let built = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        DisplayBuilder::new()
            .with_window_attributes(Some(attrs))
            .build(el, template, |configs| {
                configs
                    .min_by_key(|c| c.num_samples())
                    .expect("no GL configuration")
            })
    }))
    .map_err(|_| "the display offers no GL configuration".to_string())?
    .map_err(|e| format!("no GL display: {e}"))?;
    let (window, config) = built;
    let window = window.ok_or("no window from the GL display")?;
    let display = config.display();
    let raw = window.window_handle().map_err(|e| e.to_string())?.as_raw();
    let attributes = ContextAttributesBuilder::new()
        .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
        .with_profile(GlProfile::Core)
        .build(Some(raw));
    // SAFETY: `raw` is the live window's handle; the window outlives the
    // context and the surface (both are dropped with `Gl`, the window last).
    let context = unsafe { display.create_context(&config, &attributes) }
        .map_err(|e| format!("no OpenGL 3.3 core context: {e}"))?;
    let surface_attrs = window
        .build_surface_attributes(SurfaceAttributesBuilder::new())
        .map_err(|e| e.to_string())?;
    // SAFETY: as above.
    let surface = unsafe { display.create_window_surface(&config, &surface_attrs) }
        .map_err(|e| format!("surface: {e}"))?;
    let context = context
        .make_current(&surface)
        .map_err(|e| format!("make current: {e}"))?;
    let _ = surface.set_swap_interval(&context, SwapInterval::DontWait);
    // SAFETY: the context is current on this thread.
    let gl = unsafe {
        glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s) as *const _)
    };
    let v = gl.version();
    if v.is_embedded || (v.major, v.minor) < (3, 3) {
        return Err(format!("OpenGL {}.{} is not 3.3", v.major, v.minor));
    }
    Ok(Gl {
        gl,
        surface,
        context,
        window,
    })
}

fn present(g: &Gl, target: &Target) {
    let size = g.window.inner_size();
    let (ww, wh) = (size.width as i32, size.height as i32);
    // Letterboxed: the frame keeps its shape.
    let k = (ww as f32 / target.width as f32).min(wh as f32 / target.height as f32);
    let (dw, dh) = (
        (target.width as f32 * k) as i32,
        (target.height as f32 * k) as i32,
    );
    let (dx, dy) = ((ww - dw) / 2, (wh - dh) / 2);
    // SAFETY: the context is current on this thread.
    unsafe {
        let gl = &g.gl;
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.viewport(0, 0, ww, wh);
        gl.clear_color(0.06, 0.07, 0.13, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(target.resolved));
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, None);
        gl.blit_framebuffer(
            0,
            0,
            target.width,
            target.height,
            dx,
            dy,
            dx + dw,
            dy + dh,
            glow::COLOR_BUFFER_BIT,
            glow::LINEAR,
        );
    }
    let _ = g.surface.swap_buffers(&g.context);
}

struct Run {
    label: &'static str,
    view: usize,
    size: (i32, i32),
}

const RUNS: [Run; 4] = [
    Run {
        label: "Hopp's camera",
        view: 0,
        size: (1280, 800),
    },
    Run {
        label: "close view",
        view: 1,
        size: (1280, 800),
    },
    Run {
        label: "Hopp's camera",
        view: 0,
        size: (2560, 1600),
    },
    Run {
        label: "close view",
        view: 1,
        size: (2560, 1600),
    },
];

struct Timing {
    run: usize,
    target: Target,
    drawn: usize,
    queries: Vec<glow::Query>,
    wall: f64,
}

enum Phase {
    Timing(Timing),
    Live(Instant, Target),
    Done,
}

struct App {
    opts: Options,
    scene: Scene,
    gl: Option<Gl>,
    layer: Option<Layer>,
    phase: Phase,
    report: Vec<String>,
    looks_alike: bool,
    exit_code: i32,
}

fn view_of(scene: &Scene, i: usize) -> View {
    View {
        camera: scene.cameras[i],
        turn: if i == 1 { PI } else { 0.0 },
    }
}

/// The live view: back and forth between the two cameras in 16 seconds,
/// the figure turning towards the eye on the way.
fn live_view(scene: &Scene, t: f32) -> View {
    let s = 0.5 - 0.5 * (2.0 * PI * t / 16.0).cos();
    let [a, b] = scene.cameras;
    let lerp = |x: f32, y: f32| x + (y - x) * s;
    let sin = lerp(a.tilt[0], b.tilt[0]);
    let k = ((s - 0.25) / 0.5).clamp(0.0, 1.0);
    View {
        camera: scene::Camera {
            eye: [
                lerp(a.eye[0], b.eye[0]),
                lerp(a.eye[1], b.eye[1]),
                lerp(a.eye[2], b.eye[2]),
            ],
            tilt: [sin, (1.0 - sin * sin).sqrt()],
            yaw: lerp(a.yaw, b.yaw),
        },
        turn: PI * k * k * (3.0 - 2.0 * k),
    }
}

fn percentile(sorted: &[u64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let i = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[i] as f64 / 1e6
}

impl App {
    fn say(&mut self, line: String) {
        println!("{line}");
        self.report.push(line);
    }

    fn write_report(&self) {
        let path = self.opts.out.join("rapport.txt");
        let text = self.report.join("\n") + "\n";
        if let Err(e) = fs::write(&path, text) {
            eprintln!("could not write {}: {e}", path.display());
        }
    }

    fn fail(&mut self, el: &ActiveEventLoop, why: String) {
        self.say(format!("FAILED: {why}"));
        self.write_report();
        self.exit_code = 2;
        self.phase = Phase::Done;
        el.exit();
    }

    /// Draws the facit's views, writes them beside the report and compares.
    fn compare(&mut self) -> Result<(), String> {
        let (gl, layer) = (&self.gl.as_ref().unwrap().gl, self.layer.as_ref().unwrap());
        let (w, h) = (self.scene.size.0 as i32, self.scene.size.1 as i32);
        let mut lines = vec![format!(
            "Compared with the facit (docs/3d-lager/facit, drawn by Mesa llvmpipe); a frame looks \
             like it when at most {:.3} % of its pixels differ by more than {LOOK_STEP} of 255:",
            self.opts.limit * 100.0
        )];
        let mut alike = true;
        for (i, name) in ["hopp", "nara"].iter().enumerate() {
            // SAFETY: the context is current on this thread.
            let rgb = unsafe {
                let target = Target::new(gl, w, h)?;
                layer.draw(gl, &self.scene, &target, &view_of(&self.scene, i));
                let rgb = target.read(gl);
                target.delete(gl);
                rgb
            };
            let mine = self.opts.out.join(format!("din-bild-{name}.png"));
            write_png(&mine, w as u32, h as u32, &rgb)?;
            let (fw, fh, facit) = read_png(&self.opts.facit.join(format!("{name}.png")))?;
            if (fw, fh) != (w as u32, h as u32) {
                return Err(format!("facit {name}.png is {fw} x {fh}, not {w} x {h}"));
            }
            let d = diff(&rgb, &facit);
            let ok = d.over[1] <= self.opts.limit;
            alike &= ok;
            lines.push(format!(
                "  {name}.png: {:.2} % of pixels differ at all, {:.3} % by more than 8, {:.3} % by \
                 more than 16, {:.3} % by more than 32; mean difference {:.2} of 255. {} ({})",
                d.any * 100.0,
                d.over[0] * 100.0,
                d.over[1] * 100.0,
                d.over[2] * 100.0,
                d.mean,
                if ok { "Looks the same." } else { "Does NOT look the same." },
                mine.display()
            ));
        }
        for l in lines {
            self.say(l);
        }
        self.looks_alike = alike;
        // Written now, so that the comparison is kept whatever the timing does.
        self.write_report();
        Ok(())
    }

    fn start_run(&mut self, run: usize) -> Result<(), String> {
        let gl = &self.gl.as_ref().unwrap().gl;
        let (w, h) = RUNS[run].size;
        // SAFETY: the context is current on this thread.
        let target = unsafe { Target::new(gl, w, h)? };
        self.gl.as_ref().unwrap().window.set_title(&format!(
            "Vy 3D test: timing {} of {} ({}, {w} x {h})",
            run + 1,
            RUNS.len(),
            RUNS[run].label
        ));
        self.phase = Phase::Timing(Timing {
            run,
            target,
            drawn: 0,
            queries: Vec::new(),
            wall: 0.0,
        });
        Ok(())
    }

    /// Draws the next frames of a timed run; at its end, says what they took.
    fn time_some(&mut self) -> Result<(), String> {
        let Phase::Timing(t) = &mut self.phase else {
            return Ok(());
        };
        let g = self.gl.as_ref().unwrap();
        let layer = self.layer.as_ref().unwrap();
        let view = view_of(&self.scene, RUNS[t.run].view);
        let warmup = self.opts.warmup;
        let total = warmup + self.opts.frames;
        let start = Instant::now();
        // SAFETY: the context is current on this thread.
        unsafe {
            for _ in 0..CHUNK.min(total - t.drawn) {
                let timed = t.drawn >= warmup;
                if timed {
                    let q = g.gl.create_query()?;
                    g.gl.begin_query(glow::TIME_ELAPSED, q);
                    t.queries.push(q);
                }
                layer.draw(&g.gl, &self.scene, &t.target, &view);
                if timed {
                    g.gl.end_query(glow::TIME_ELAPSED);
                }
                t.drawn += 1;
            }
            g.gl.finish();
        }
        if t.drawn > warmup {
            t.wall += start.elapsed().as_secs_f64();
        }
        let done = t.drawn >= total;
        present(g, &t.target);
        if !done {
            return Ok(());
        }
        let Phase::Timing(t) = std::mem::replace(&mut self.phase, Phase::Done) else {
            unreachable!()
        };
        let gl = &self.gl.as_ref().unwrap().gl;
        // SAFETY: the context is current; `finish` above made every result available.
        let mut ns: Vec<u64> = unsafe {
            let ns = t
                .queries
                .iter()
                .map(|&q| gl.get_query_parameter_u64(q, glow::QUERY_RESULT))
                .collect();
            for q in t.queries {
                gl.delete_query(q);
            }
            t.target.delete(gl);
            ns
        };
        ns.sort_unstable();
        let run = &RUNS[t.run];
        let line = format!(
            "  {}, {} x {}: median {:.2} ms, 95 % under {:.2} ms, slowest {:.2} ms; \
             {:.0} frames a second in this test's own loop (CPU and GPU, not Vy's path)",
            run.label,
            run.size.0,
            run.size.1,
            percentile(&ns, 0.5),
            percentile(&ns, 0.95),
            percentile(&ns, 1.0),
            self.opts.frames as f64 / t.wall.max(1e-9),
        );
        self.say(line);
        self.write_report();
        if t.run + 1 < RUNS.len() {
            self.start_run(t.run + 1)
        } else {
            self.say(
                "Vy gives a page 8 ms of logical time a frame on its reference machine, a 2020 \
                 laptop with integrated graphics (SPEC-5.3.3, SPEC section 13). This GPU is not \
                 that machine, and how the 3D layer would be charged is not decided: the times \
                 above are what this GPU took for the 3D layer's part (GL_TIME_ELAPSED)."
                    .into(),
            );
            self.write_report();
            self.gl
                .as_ref()
                .unwrap()
                .window
                .set_title("Vy 3D test: done, rapport.txt is written (Esc closes)");
            let g = self.gl.as_ref().unwrap();
            // The live view at the screen's pace, not as fast as the GPU goes.
            let _ = g
                .surface
                .set_swap_interval(&g.context, SwapInterval::Wait(NonZeroU32::MIN));
            // SAFETY: the context is current on this thread.
            let target = unsafe { Target::new(&g.gl, 1280, 800)? };
            self.phase = Phase::Live(Instant::now(), target);
            Ok(())
        }
    }

    fn live(&mut self) {
        let Phase::Live(start, target) = &self.phase else {
            return;
        };
        let g = self.gl.as_ref().unwrap();
        let view = live_view(&self.scene, start.elapsed().as_secs_f32());
        // SAFETY: the context is current on this thread.
        unsafe {
            self.layer
                .as_ref()
                .unwrap()
                .draw(&g.gl, &self.scene, target, &view)
        };
        present(g, target);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.gl.is_some() {
            return;
        }
        let gl = match open_gl(el) {
            Ok(g) => g,
            Err(e) => return self.fail(el, e),
        };
        // SAFETY: the context is current on this thread.
        let (renderer, version, vendor) = unsafe {
            (
                gl.gl.get_parameter_string(glow::RENDERER),
                gl.gl.get_parameter_string(glow::VERSION),
                gl.gl.get_parameter_string(glow::VENDOR),
            )
        };
        self.say(format!("GPU: {renderer}; OpenGL {version}; {vendor}"));
        // SAFETY: as above.
        let layer = match unsafe { Layer::new(&gl.gl, &self.scene) } {
            Ok(l) => l,
            Err(e) => {
                self.gl = Some(gl);
                return self.fail(el, e);
            }
        };
        self.gl = Some(gl);
        self.layer = Some(layer);
        if let Err(e) = self.compare() {
            return self.fail(el, e);
        }
        if self.opts.check {
            self.write_report();
            self.exit_code = if self.looks_alike { 0 } else { 1 };
            self.phase = Phase::Done;
            el.exit();
            return;
        }
        self.say(format!(
            "Time per frame on the GPU (shadow map, frame, 4 x multisampling resolved), {} frames \
             after {}:",
            self.opts.frames, self.opts.warmup
        ));
        if let Err(e) = self.start_run(0) {
            return self.fail(el, e);
        }
        self.gl.as_ref().unwrap().window.request_redraw();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested
            | WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key: Key::Named(NamedKey::Escape),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                if matches!(self.phase, Phase::Timing(_)) {
                    self.say("Stopped before the timing was done.".into());
                    self.write_report();
                }
                el.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(g) = &self.gl {
                    if let (Some(w), Some(h)) =
                        (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                    {
                        g.surface.resize(&g.context, w, h);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let step = match self.phase {
                    Phase::Timing(_) => self.time_some(),
                    Phase::Live(..) => {
                        self.live();
                        Ok(())
                    }
                    Phase::Done => Ok(()),
                };
                if let Err(e) = step {
                    return self.fail(el, e);
                }
                if let Some(g) = &self.gl {
                    g.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let opts = match options() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let scene = match fs::read(&opts.scene)
        .map_err(|e| format!("{}: {e}", opts.scene.display()))
        .and_then(|b| scene::parse(&b))
    {
        Ok(s) => s,
        Err(e) => {
            let text = format!("Vy 3D layer test (docs/3d-lager)\nFAILED: the scene: {e}\n");
            eprint!("{text}");
            let _ = fs::write(opts.out.join("rapport.txt"), text);
            std::process::exit(2);
        }
    };
    let mut app = App {
        opts,
        report: vec!["Vy 3D layer test (docs/3d-lager)".into()],
        looks_alike: false,
        scene,
        gl: None,
        layer: None,
        phase: Phase::Done,
        exit_code: 0,
    };
    let largest = app
        .scene
        .draws
        .iter()
        .max_by_key(|d| d.vertices.len() / 12)
        .unwrap();
    let line = format!(
        "Scene: {} draws, {} triangles, the largest model {} with {} vertices; images {}",
        app.scene.draws.len(),
        app.scene.triangles(),
        largest.name,
        largest.vertices.len() / 12,
        app.scene
            .images
            .iter()
            .map(|i| format!("{} {}x{}", i.name, i.side, i.side))
            .collect::<Vec<_>>()
            .join(", ")
    );
    app.say(line);
    if app.opts.reference {
        // Vy's own reference in software (SPEC-D.7.7), against the facit:
        // no window, no GPU.
        let (w, h) = app.scene.size;
        let mut alike = true;
        let mut lines = vec![format!(
            "Vy's reference (vy_render, SPEC-D.7) compared with the facit; alike when at most \
             {:.3} % of pixels differ by more than {LOOK_STEP} of 255:",
            app.opts.limit * 100.0
        )];
        for (i, name) in ["hopp", "nara"].iter().enumerate() {
            let start = Instant::now();
            let ours = match reference::draw(&app.scene, i, w, h) {
                Ok(rgb) => rgb,
                Err(e) => {
                    app.say(format!("FAILED: {e}"));
                    app.write_report();
                    std::process::exit(2);
                }
            };
            let took = start.elapsed().as_secs_f64();
            let path = app.opts.out.join(format!("vy-bild-{name}.png"));
            let facit = read_png(&app.opts.facit.join(format!("{name}.png")));
            let (Ok(()), Ok((_, _, facit))) = (write_png(&path, w, h, &ours), facit) else {
                app.say("FAILED: could not write or read the images".into());
                std::process::exit(2);
            };
            let d = diff(&ours, &facit);
            let ok = d.over[1] <= app.opts.limit;
            alike &= ok;
            lines.push(format!(
                "  {name}.png: {:.2} % differ at all, {:.3} % by more than 8, {:.3} % by more than \
                 16, {:.3} % by more than 32; mean {:.2}. {} ({:.1} s, {})",
                d.any * 100.0,
                d.over[0] * 100.0,
                d.over[1] * 100.0,
                d.over[2] * 100.0,
                d.mean,
                if ok { "Alike." } else { "NOT alike." },
                took,
                path.display()
            ));
        }
        for l in lines {
            app.say(l);
        }
        app.write_report();
        std::process::exit(if alike { 0 } else { 1 });
    }
    let el = match EventLoop::new() {
        Ok(el) => el,
        Err(e) => {
            app.say(format!("FAILED: no event loop: {e}"));
            app.write_report();
            std::process::exit(2);
        }
    };
    if let Err(e) = el.run_app(&mut app) {
        app.say(format!("FAILED: {e}"));
        app.write_report();
        app.exit_code = 2;
    }
    // The layer's GL objects go with the context.
    app.layer = None;
    app.gl = None;
    std::process::exit(app.exit_code);
}
