//! SPEC-11.3.2: the window's GL path (spec-fråga 66) against the
//! reference, on a hidden window's context: the frame of SPEC-13.2.1,
//! random display lists and every frame of every reference page through a
//! script of hovers, clicks, scrolls and keys, each drawn by
//! `Renderer::render_gl`, read back and compared pixel by pixel with
//! `vy_render::render`. The tolerance asserted is SPEC-11.3.2's, both
//! halves: at most 3 % of a frame's pixels more than 2 levels off, and no
//! pixel more than 64 levels off.
//!
//! SPEC-9.6.1 in the GL window (granskning 0011:2): the composition the
//! window shows, read back from the default framebuffer. `GlRaster::present`
//! with a page larger than its area under a frame of known pixels, and
//! `GlContext::compose` with a real shell (a page, the devtools panel, a
//! zoomed page, a page that paints far outside its canvas): the chrome's
//! pixels byte for byte the CPU composition's, and the page nowhere but
//! inside the page area. And a page whose list does not decode shows no
//! page, not the picture another tab left in the framebuffer (granskning
//! 0011:3).
//!
//! Without a test harness (`harness = false`), so winit's event loop runs
//! on the main thread. Where no GL context can be made (no display, no
//! driver, GL older than 3.3) it says so on stderr and passes, unless
//! `VY_GL_REQUIRED` is set, as in CI's Mesa step.

#[cfg(not(target_os = "macos"))]
#[cfg(not(target_os = "macos"))]
#[cfg(not(target_os = "macos"))]
#[path = "gl/motor2.rs"]
mod motor2;
#[cfg(not(target_os = "macos"))]
#[cfg(not(target_os = "macos"))]
mod imp {
    use super::motor2;
    use std::path::{Path, PathBuf};
    use vy_3dfall::{
        gnistor, hud, kantljus, luft, manga, material, ritstil, skarpedjup, spegel, urklipp, vatten,
    };
    use vy_abi::{button, event as kind, font, weight};
    use vy_dl::{DisplayList, Fit, PathCmd};
    use vy_render::gl::PageAt;
    use vy_render::{ImageCache, RasterPath, Renderer, RgbaImage, TextEngine};
    use vy_runtime::{Options, Runtime};
    use vy_shell::gl::{GlContext, PageState};
    use vy_shell::headless::{headless_shell, settle};
    use vy_shell::page::Source;
    use vy_shell::shell::Shell;
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, EventLoop};
    use winit::window::{Window, WindowAttributes, WindowId};

    /// SPEC-11.3.2's tolerance: a pixel differs when a channel is more than
    /// [`CHANNEL_DELTA`] from the reference's; at most [`DIFFERING_SHARE`] of
    /// the pixels of a frame may (measured with Mesa llvmpipe: the pages
    /// at most 0.32 %, the frame of SPEC-13.2.1 0.15 %, thin strokes
    /// 0.89 %, random lists 2.03 %; the differences are anti-aliased edges
    /// and blending rounding), and none by more than [`MAX_DELTA`].
    const CHANNEL_DELTA: u8 = 2;
    /// See [`CHANNEL_DELTA`].
    const DIFFERING_SHARE: f64 = 0.03;
    /// SPEC-11.3.2's bound on any one pixel (granskning 0011:4): no
    /// channel is more than this from the reference's, a quarter of the
    /// range. An anti-aliased edge drawn by area or distance instead of
    /// by sampling is off by a part of one pixel's coverage (measured
    /// with Mesa llvmpipe: at most 41 levels in any class of input); more
    /// than this is a shape drawn where the reference draws none, on
    /// however few pixels, which the share of [`DIFFERING_SHARE`] alone
    /// would let through.
    const MAX_DELTA: u8 = 64;
    /// The hidden window's size in physical pixels: at least the largest
    /// window composited in the SPEC-9.6.1 checks.
    const WINDOW: (u32, u32) = (960, 640);

    /// How far one frame is from the reference.
    #[derive(Clone, Copy, Default, Debug)]
    struct Diff {
        pixels: u64,
        /// Pixels with any channel off by at least one.
        any: u64,
        /// Pixels with a channel off by more than [`CHANNEL_DELTA`].
        over: u64,
        /// The largest difference of any channel, and the pixel it is at.
        max: u8,
        max_at: (u32, u32),
    }

    impl Diff {
        fn of(a: &RgbaImage, b: &RgbaImage) -> Self {
            assert_eq!((a.width, a.height), (b.width, b.height));
            let mut d = Diff {
                pixels: u64::from(a.width) * u64::from(a.height),
                ..Diff::default()
            };
            for (i, (p, q)) in a
                .data
                .chunks_exact(4)
                .zip(b.data.chunks_exact(4))
                .enumerate()
            {
                let m = p.iter().zip(q).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
                d.any += u64::from(m > 0);
                d.over += u64::from(m > CHANNEL_DELTA);
                if m > d.max {
                    d.max = m;
                    d.max_at = (i as u32 % a.width, i as u32 / a.width);
                }
            }
            d
        }

        fn share(&self) -> f64 {
            self.over as f64 / self.pixels.max(1) as f64
        }

        fn add(&mut self, o: &Diff) {
            self.pixels += o.pixels;
            self.any += o.any;
            self.over += o.over;
            if o.max > self.max {
                self.max = o.max;
                self.max_at = o.max_at;
            }
        }
    }

    /// Per class of input: the sum, the worst frame and how many frames.
    #[derive(Default)]
    struct Class {
        sum: Diff,
        worst: Diff,
        worst_what: String,
        /// The frame the largest difference is in.
        max_what: String,
        frames: usize,
        gpu_frames: usize,
        instances: usize,
        draws: usize,
    }

    impl Class {
        fn add(&mut self, d: Diff, what: String, gpu: bool, stats: vy_render::gl::GlStats) {
            if d.max > self.sum.max {
                self.max_what = what.clone();
            }
            self.sum.add(&d);
            if d.share() >= self.worst.share() {
                self.worst = d;
                self.worst_what = what;
            }
            self.frames += 1;
            self.gpu_frames += usize::from(gpu);
            self.instances += stats.instances;
            self.draws += stats.draws;
        }

        fn line(&self, name: &str) -> String {
            let pct = |n: u64, d: &Diff| n as f64 / d.pixels.max(1) as f64 * 100.0;
            format!(
                "{name:<10} {:>4} frames ({} on GL): {:.3} % of pixels differ at all, {:.3} % by more than {CHANNEL_DELTA}, max {} at {:?} of {}; worst frame {:.3} % ({}); {} instances, {} draws in all",
                self.frames,
                self.gpu_frames,
                pct(self.sum.any, &self.sum),
                pct(self.sum.over, &self.sum),
                self.sum.max,
                self.sum.max_at,
                self.max_what,
                self.worst.share() * 100.0,
                self.worst_what,
                self.instances,
                self.draws,
            )
        }
    }

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    /// Draw `list` both ways and compare.
    #[allow(clippy::too_many_arguments)]
    fn compare(
        ctx: &mut GlContext,
        r: &mut Renderer,
        list: &[u8],
        w: u32,
        h: u32,
        scale: f32,
        text: &mut TextEngine,
        images: &ImageCache,
    ) -> Result<(Diff, bool, vy_render::gl::GlStats), String> {
        let want = vy_render::render(list, w, h, scale, text, images).map_err(|e| e.to_string())?;
        let report = r
            .render_gl(&ctx.gl, &mut ctx.raster, list, w, h, scale, text, images)
            .map_err(|e| e.to_string())?;
        assert_eq!(
            report, want.report,
            "the GL path's budget report is the reference's"
        );
        let got = ctx.raster.read_page(&ctx.gl).ok_or("no page")?;
        // VY_GL_DUMP=<dir> writes both pictures of every frame over 0.5 %.
        if let Some(dir) = std::env::var_os("VY_GL_DUMP") {
            let d = Diff::of(&got, &want.image);
            if d.share() > 0.005 {
                let n = std::fs::read_dir(&dir).map(|r| r.count()).unwrap_or(0);
                let dir = PathBuf::from(dir);
                std::fs::write(
                    dir.join(format!("{n:04}-gl.png")),
                    got.encode_png().unwrap(),
                )
                .unwrap();
                std::fs::write(
                    dir.join(format!("{n:04}-ref.png")),
                    want.image.encode_png().unwrap(),
                )
                .unwrap();
            }
        }
        let gpu = r.info().gpu;
        let stats = if gpu {
            ctx.raster.stats()
        } else {
            Default::default()
        };
        Ok((Diff::of(&got, &want.image), gpu, stats))
    }

    /// A deterministic generator (xorshift).
    struct Gen(u64);

    impl Gen {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
        fn coord(&mut self, max: f32) -> f32 {
            let whole = self.below(max as u64 + 20) as f32 - 10.0;
            match self.below(4) {
                0 | 1 => whole,
                2 => whole + 0.5,
                _ => whole + self.below(1000) as f32 / 1000.0,
            }
        }
        fn length(&mut self, max: f32) -> f32 {
            match self.below(3) {
                0 => (1 + self.below(max as u64)) as f32,
                _ => self.below((max * 1000.0) as u64) as f32 / 1000.0 + 0.5,
            }
        }
        fn color(&mut self) -> u32 {
            let rgb = (self.next() as u32) & 0xFFFF_FF00;
            match self.below(10) {
                0..=5 => rgb | 0xFF,
                _ => rgb | (1 + self.below(254)) as u32,
            }
        }
    }

    /// A random page-like list: rectangles plain and rounded, nested plain and
    /// rounded clips, text in three styles, images in three fits, paths.
    fn random_list(g: &mut Gen, styles: &[u16; 3], w: f32, h: f32) -> Vec<u8> {
        const TEXTS: [&str; 3] = ["Vy ritar text", "Lägesrapport: allt grönt", "0x2F5B 12 x 7"];
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, w, h, 0.0, g.color() | 0xFF).unwrap();
        let mut depth = 0;
        for _ in 0..(20 + g.below(60)) {
            match g.below(20) {
                0..=6 => {
                    let radius = if g.below(5) < 3 { 0.0 } else { g.length(14.0) };
                    let (x, y) = (g.coord(w), g.coord(h));
                    dl.rect(
                        x,
                        y,
                        g.length(w / 2.0),
                        g.length(h / 2.0),
                        radius,
                        g.color(),
                    )
                    .unwrap();
                }
                7..=8 if depth < 4 => {
                    let radius = if g.below(2) == 0 { 0.0 } else { g.length(12.0) };
                    let (x, y) = (g.coord(w), g.coord(h));
                    dl.clip_push(x, y, g.length(w), g.length(h), radius)
                        .unwrap();
                    depth += 1;
                }
                9..=10 if depth > 0 => {
                    dl.clip_pop().unwrap();
                    depth -= 1;
                }
                11..=15 => {
                    let style = styles[g.below(3) as usize];
                    let text = TEXTS[g.below(3) as usize];
                    dl.text(
                        g.coord(w),
                        g.coord(h),
                        [0.0, 80.0][g.below(2) as usize],
                        style,
                        text.as_bytes(),
                    )
                    .unwrap();
                }
                16..=17 => {
                    let fit = [Fit::Cover, Fit::Contain, Fit::Stretch][g.below(3) as usize];
                    let (x, y) = (g.coord(w), g.coord(h));
                    dl.image(x, y, g.length(w / 2.0), g.length(h / 2.0), 1, fit)
                        .unwrap();
                }
                _ => {
                    let stroke = if g.below(2) == 0 { 0.0 } else { 2.0 };
                    let (x, y) = (g.coord(w), g.coord(h));
                    let cmds = [
                        PathCmd::MoveTo(x, y),
                        PathCmd::LineTo(x + g.length(40.0), y + g.length(8.0)),
                        PathCmd::QuadTo {
                            ctrl: (x + 30.0, y + 40.0),
                            to: (x + g.length(12.0), y + g.length(30.0)),
                        },
                        PathCmd::Close,
                    ];
                    dl.path(g.color(), stroke, &cmds).unwrap();
                }
            }
        }
        for _ in 0..depth {
            dl.clip_pop().unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// Thin lines the way a page draws a mesh (`rymd`): triangles with
    /// sharp corners, each filled and then stroked in its own colour, and
    /// open polylines, all with one stroke width, on a dark ground.
    fn stroke_list(g: &mut Gen, w: f32, h: f32, stroke: f32) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, w, h, 0.0, 0x0609_13FF).unwrap();
        for _ in 0..14 {
            let color = g.color() | 0xFF;
            let (ax, ay) = (g.coord(w), g.coord(h));
            // A long thin triangle: its far corner is sharp.
            let (bx, by) = (g.coord(w), g.coord(h));
            let (cx, cy) = (bx + g.length(9.0) - 4.0, by + g.length(9.0) - 4.0);
            let triangle = [
                PathCmd::MoveTo(ax, ay),
                PathCmd::LineTo(bx, by),
                PathCmd::LineTo(cx, cy),
                PathCmd::Close,
            ];
            dl.path(color, 0.0, &triangle).unwrap();
            dl.path(color, stroke, &triangle).unwrap();
        }
        for _ in 0..6 {
            let (x, y) = (g.coord(w), g.coord(h));
            let line = [
                PathCmd::MoveTo(x, y),
                PathCmd::LineTo(x + g.length(60.0), y + g.length(3.0)),
                PathCmd::LineTo(x + g.length(8.0), y + g.length(2.0)),
                PathCmd::QuadTo {
                    ctrl: (x + 20.0, y + 30.0),
                    to: (x + g.length(40.0), y + g.length(40.0)),
                },
            ];
            dl.path(g.color(), stroke, &line).unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// Filled polygons the way a page draws a world of faces (`hopp`,
    /// `dockor`): convex, of three to six corners, small and large, on
    /// the canvas and across its edges, opaque and not, some under plain
    /// and rounded clips. Every one is the shader's to fill.
    fn polygon_list(g: &mut Gen, w: f32, h: f32) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, w, h, 0.0, g.color() | 0xFF).unwrap();
        let mut depth = 0;
        for _ in 0..(30 + g.below(50)) {
            match g.below(12) {
                0 if depth < 3 => {
                    let radius = if g.below(2) == 0 { 0.0 } else { g.length(12.0) };
                    let (x, y) = (g.coord(w), g.coord(h));
                    dl.clip_push(x, y, g.length(w), g.length(h), radius)
                        .unwrap();
                    depth += 1;
                }
                1 if depth > 0 => {
                    dl.clip_pop().unwrap();
                    depth -= 1;
                }
                _ => {
                    let n = 3 + g.below(4) as usize;
                    // One in six is as large as the canvas.
                    let big = g.below(6) == 0;
                    let (rx, ry) = if big {
                        (g.length(w), g.length(h))
                    } else {
                        (g.length(w / 6.0), g.length(h / 6.0))
                    };
                    let (cx, cy) = (g.coord(w), g.coord(h));
                    let mut angles: Vec<f32> =
                        (0..n).map(|_| g.below(6283) as f32 / 1000.0).collect();
                    angles.sort_by(f32::total_cmp);
                    let mut cmds: Vec<PathCmd> = angles
                        .iter()
                        .enumerate()
                        .map(|(i, a)| {
                            let (x, y) = (cx + rx * a.cos(), cy + ry * a.sin());
                            if i == 0 {
                                PathCmd::MoveTo(x, y)
                            } else {
                                PathCmd::LineTo(x, y)
                            }
                        })
                        .collect();
                    // A page closes its faces, or leaves it to the fill.
                    if g.below(2) == 0 {
                        cmds.push(PathCmd::Close);
                    }
                    dl.path(g.color(), 0.0, &cmds).unwrap();
                }
            }
        }
        for _ in 0..depth {
            dl.clip_pop().unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// `count` filled shapes that each reach over the whole of a `w` × `h`
    /// canvas, corner to corner, in different colours: what a page that
    /// draws a world in perspective sends when the eye is close to a
    /// floor (`hopp`).
    fn spanning_list(w: f32, h: f32, count: u32) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, w, h, 0.0, 0x2E8A_D4FF).unwrap();
        for n in 0..count {
            // Narrower towards the top, and a little less for each one, so
            // every shape shows under the next.
            let inset = n as f32 * 3.0;
            let shape = [
                PathCmd::MoveTo(0.0, h),
                PathCmd::LineTo(w, h),
                PathCmd::LineTo(w - 40.0 - inset, inset),
                PathCmd::LineTo(40.0 + inset, inset),
                PathCmd::Close,
            ];
            let color = 0x6ED3_A8FF ^ (n.wrapping_mul(0x0123_4500) & 0x3F3F_3F00);
            dl.path(color, 0.0, &shape).unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// `count` six-sided faces over the whole of a `w` × `h` canvas, each
    /// a little inside the one before: six edges for the shader to walk
    /// for every pixel of the canvas.
    fn spanning_hexagons(w: f32, h: f32, count: u32) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, w, h, 0.0, 0x2E8A_D4FF).unwrap();
        for n in 0..count {
            let i = n as f32 * 2.0;
            // A corner up and one down: no side lies along a row, so
            // all six are edges.
            let shape = [
                PathCmd::MoveTo(w / 2.0, i),
                PathCmd::LineTo(w - i, h * 0.25),
                PathCmd::LineTo(w - i, h * 0.75),
                PathCmd::LineTo(w / 2.0, h - i),
                PathCmd::LineTo(i, h * 0.75),
                PathCmd::LineTo(i, h * 0.25),
            ];
            let color = 0xD98A_3CFF ^ (n.wrapping_mul(0x0123_4500) & 0x3F3F_3F00);
            dl.path(color, 0.0, &shape).unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// A 9 × 7 picture with every kind of alpha, decoded as resource 1.
    fn picture() -> ImageCache {
        let mut img = RgbaImage::new(9, 7);
        for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
            let a = [255u8, 0, 128, 1, 254, 77][i % 6];
            p.copy_from_slice(&[(i * 29) as u8, (i * 53) as u8, (i * 91) as u8, a]);
        }
        let mut c = ImageCache::from_bytes(vec![img.encode_png().unwrap()]);
        c.decode(1).unwrap();
        c
    }

    /// A sheet of 64 x 48 pixels, no two alike: opaque, or with every
    /// kind of alpha.
    fn sprite_sheet(soft: bool) -> ImageCache {
        let mut img = RgbaImage::new(64, 48);
        for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % 64, i / 64);
            let a = if soft {
                [255u8, 255, 0, 128, 1, 254, 77][i % 7]
            } else {
                255
            };
            p.copy_from_slice(&[(x * 4 + 1) as u8, (y * 5 + 2) as u8, (i * 37) as u8, a]);
        }
        let mut c = ImageCache::empty(1);
        assert!(c.set_decoded(1, img));
        c
    }

    /// A list of sprites over a `w` x `h` window: any source rectangle of
    /// the sheet in any mirroring, at whole pixels and at fractions, from
    /// a pixel across to larger than the window. `plain` keeps to what
    /// has one answer in both renderers, an opaque page with no clips;
    /// otherwise the page is translucent rectangles and the sprites sit
    /// under plain and rounded clips.
    fn sprite_list(g: &mut Gen, w: f32, h: f32, plain: bool) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, w, h, 0.0, 0x1E2A_44FF).unwrap();
        let mut depth = 0;
        for _ in 0..(20 + g.below(40)) {
            match g.below(12) {
                0 if !plain && depth < 6 => {
                    let radius = if g.below(2) == 0 { 0.0 } else { g.length(18.0) };
                    let (x, y) = (g.coord(w), g.coord(h));
                    dl.clip_push(x, y, g.length(w), g.length(h), radius)
                        .unwrap();
                    depth += 1;
                }
                1 if depth > 0 => {
                    dl.clip_pop().unwrap();
                    depth -= 1;
                }
                2 if !plain => {
                    let (x, y) = (g.coord(w), g.coord(h));
                    dl.rect(x, y, g.length(w), g.length(h), 0.0, g.color())
                        .unwrap();
                }
                _ => {
                    let (sx, sy) = (g.below(64) as u16, g.below(48) as u16);
                    let sw = 1 + g.below(64 - u64::from(sx)) as u16;
                    let sh = 1 + g.below(48 - u64::from(sy)) as u16;
                    let (x, y) = (g.coord(w), g.coord(h));
                    let (dw, dh) = match g.below(5) {
                        // A figure at its own size, or twice it.
                        0 => (f32::from(sw), f32::from(sh)),
                        1 => (f32::from(sw) * 2.0, f32::from(sh) * 2.0),
                        2 => (g.length(w * 3.0), g.length(h * 3.0)),
                        _ => (g.length(w), g.length(h)),
                    };
                    dl.sprite(x, y, dw, dh, 1, [sx, sy, sw, sh], g.below(4) as u8)
                        .unwrap();
                }
            }
        }
        for _ in 0..depth {
            dl.clip_pop().unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// The user's script of vy-cli's page test (`raster_tests.rs`).
    fn script(w: f32, h: f32) -> Vec<(i32, i32, i32, i32, i32)> {
        let at = |fx: f32, fy: f32| ((w * fx * 100.0) as i32, (h * fy * 100.0) as i32);
        let mut steps = Vec::new();
        for (fx, fy) in [(0.1, 0.1), (0.3, 0.2), (0.5, 0.35), (0.7, 0.5), (0.2, 0.6)] {
            let (x, y) = at(fx, fy);
            steps.push((kind::POINTER_MOVE, x, y, 0, 0));
        }
        for (fx, fy) in [(0.25, 0.3), (0.5, 0.5), (0.15, 0.85)] {
            let (x, y) = at(fx, fy);
            steps.push((kind::POINTER_DOWN, x, y, button::PRIMARY, 0));
            steps.push((kind::POINTER_UP, x, y, button::PRIMARY, 0));
        }
        for dy in [2_400, 4_800, -2_400] {
            steps.push((kind::SCROLL, 0, dy, 0, 0));
        }
        // Arrow down, the digit 5 (the highest level of graphics of `hopp`:
        // some two thousand shapes in a frame, most of them paths), space.
        for code in [81, 34, 44] {
            steps.push((kind::KEY_DOWN, code, 0, 0, 0));
            steps.push((kind::KEY_UP, code, 0, 0, 0));
        }
        steps
    }

    /// Physical pixels `(left, top, width, height)`.
    type Area = (i64, i64, i64, i64);

    fn inside(a: Area, x: u32, y: u32) -> bool {
        let (x, y) = (i64::from(x), i64::from(y));
        x >= a.0 && y >= a.1 && x < a.0 + a.2 && y < a.1 + a.3
    }

    fn pixel(img: &RgbaImage, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * img.width + x) * 4) as usize;
        [
            img.data[i],
            img.data[i + 1],
            img.data[i + 2],
            img.data[i + 3],
        ]
    }

    /// `area` of `img`, cut to the image.
    fn crop(img: &RgbaImage, area: Area) -> RgbaImage {
        let x0 = area.0.clamp(0, i64::from(img.width)) as u32;
        let y0 = area.1.clamp(0, i64::from(img.height)) as u32;
        let x1 = (area.0 + area.2).clamp(0, i64::from(img.width)) as u32;
        let y1 = (area.1 + area.3).clamp(0, i64::from(img.height)) as u32;
        let mut out = RgbaImage::new((x1 - x0).max(1), (y1 - y0).max(1));
        for y in y0..y1 {
            for x in x0..x1 {
                let o = (((y - y0) * out.width + (x - x0)) * 4) as usize;
                out.data[o..o + 4].copy_from_slice(&pixel(img, x, y));
            }
        }
        out
    }

    /// The window as `present` left it. The window has no transparency:
    /// its alpha is read as opaque.
    fn window(ctx: &GlContext, w: u32, h: u32) -> RgbaImage {
        let mut img = ctx.raster.read_window(&ctx.gl, w, h);
        for p in img.data.chunks_exact_mut(4) {
            p[3] = 255;
        }
        img
    }

    /// A premultiplied frame pixel over an opaque one, as the window blends.
    fn over(top: [u8; 4], under: [u8; 4]) -> [u8; 3] {
        let a = u32::from(top[3]);
        let ch = |i: usize| {
            ((u32::from(top[i]) * 255 + u32::from(under[i]) * (255 - a) + 127) / 255).min(255) as u8
        };
        [ch(0), ch(1), ch(2)]
    }

    /// SPEC-9.6.1 (granskning 0011:2): `GlRaster::present` itself. A page
    /// canvas larger than the window, placed so that it reaches past the
    /// page area on every side, under a frame whose every pixel is known:
    /// opaque chrome around the page area, one translucent strip of chrome
    /// (where a page that was not cut to its area would show through), a
    /// transparent page area and a translucent overlay inside it. Read
    /// back, the chrome is the frame's bytes, the translucent chrome is
    /// over white and never over the page, the page area is the page's own
    /// pixels, and the overlay is blended over them. Then the same with
    /// only some rows of the frame sent again, and without a page.
    fn presents_the_page_inside_its_area(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (w, h) = (640u32, 480u32);
        let clip: Area = (40, 60, 500, 300);
        let at = (-20i64, -30i64);
        let overlay: Area = (120, 140, 200, 60);
        let strip: Area = (0, 400, 640, 16);
        let chrome = |x: u32, y: u32, salt: u32| -> [u8; 4] {
            if inside(overlay, x, y) {
                [0, 20, 100, 128]
            } else if inside(clip, x, y) {
                [0, 0, 0, 0]
            } else if inside(strip, x, y) {
                [60, 30, 0, 128]
            } else {
                [
                    (x * 7 + y * 3 + salt) as u8,
                    (x ^ y) as u8,
                    (x + y * 5) as u8,
                    255,
                ]
            }
        };
        let frame = |salt: u32| {
            let mut img = RgbaImage::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    img.data[i..i + 4].copy_from_slice(&chrome(x, y, salt));
                }
            }
            img
        };
        // The page: magenta to every edge of a canvas larger than the
        // window, with shapes and text on it.
        let (pw, ph) = (700u32, 560u32);
        let mut t = TextEngine::new();
        let style = t
            .style(font::SANS, 15.0, weight::NORMAL, 0x1020_30FF)
            .unwrap();
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(-50.0, -50.0, 900.0, 800.0, 0.0, 0xFF00_FFFF)
            .unwrap();
        dl.rect(30.5, 40.25, 300.0, 200.0, 12.0, 0x2060_A0C0)
            .unwrap();
        dl.rect(500.0, 300.0, 400.0, 400.0, 0.0, 0x00C0_40FF)
            .unwrap();
        dl.text(70.0, 110.0, 0.0, style, "sidan ritar hit".as_bytes())
            .unwrap();
        dl.end().unwrap();
        let images = ImageCache::empty(0);
        let mut r = Renderer::new(RasterPath::Fast);
        r.render_gl(
            &ctx.gl,
            &mut ctx.raster,
            dl.bytes(),
            pw,
            ph,
            1.0,
            &mut t,
            &images,
        )
        .map_err(|e| e.to_string())?;
        let page = ctx.raster.read_page(&ctx.gl).ok_or("no page")?;
        let place = Some(PageAt {
            x: at.0,
            y: at.1,
            clip,
        });
        let mut counts = [0u64; 4];
        let mut check = |ctx: &mut GlContext,
                         f: &RgbaImage,
                         changed: Option<(u32, u32)>,
                         place: Option<PageAt>,
                         what: &str|
         -> Result<(), String> {
            ctx.raster
                .present(&ctx.gl, f, changed, place)
                .map_err(|e| e.to_string())?;
            let got = window(ctx, w, h);
            let mut bad = Vec::new();
            for y in 0..h {
                for x in 0..w {
                    let top = pixel(f, x, y);
                    let g = pixel(&got, x, y);
                    let in_area = place.is_some() && inside(clip, x, y);
                    let under = if in_area {
                        pixel(
                            &page,
                            (i64::from(x) - at.0) as u32,
                            (i64::from(y) - at.1) as u32,
                        )
                    } else {
                        [255, 255, 255, 255]
                    };
                    let want = over(top, under);
                    // What is opaque, and what is fully transparent, is
                    // exact; a blend may round one level either way.
                    let slack = u8::from(top[3] != 0 && top[3] != 255);
                    let ok = (0..3).all(|i| g[i].abs_diff(want[i]) <= slack);
                    counts[match (in_area, top[3]) {
                        (false, 255) => 0,
                        (false, _) => 1,
                        (true, 0) => 2,
                        (true, _) => 3,
                    }] += 1;
                    if !ok {
                        bad.push(format!("({x}, {y}): {g:?}, want {want:?}"));
                    }
                }
            }
            if !bad.is_empty() {
                failures.push(format!(
                    "present, {what}: {} pixels are not the composition's, the first {}",
                    bad.len(),
                    bad[0]
                ));
            }
            Ok(())
        };
        let first = frame(0);
        check(ctx, &first, None, place, "a page larger than its area")?;
        // Only rows 8..24 and 150..170 of the frame change and are sent.
        let mut second = first.clone();
        let other = frame(91);
        let row = w as usize * 4;
        for (y0, y1) in [(8usize, 24usize), (150, 170)] {
            second.data[y0 * row..y1 * row].copy_from_slice(&other.data[y0 * row..y1 * row]);
        }
        check(ctx, &second, Some((8, 170)), place, "changed rows only")?;
        check(ctx, &second, None, None, "no page")?;
        Ok(format!(
            "present    {w}x{h}, page {pw}x{ph} at {at:?} cut to {clip:?}, three frames: {} chrome pixels byte for byte, {} of translucent chrome and of the area without a page over white, {} page pixels exact, {} overlay pixels within 1",
            counts[0], counts[1], counts[2], counts[3]
        ))
    }

    /// The page area of `shell` in physical pixels, as its layout has it.
    fn page_area(shell: &Shell, scale: f32) -> Area {
        let p = shell.layout().page;
        (
            (p.x * scale).round() as i64,
            (p.y * scale).round() as i64,
            (p.w * scale).round() as i64,
            (p.h * scale).round() as i64,
        )
    }

    /// Composite `shell`'s window with GL, as its window would with what
    /// it knows of the page framebuffer in `page`, and read it back.
    fn composed(
        ctx: &mut GlContext,
        shell: &mut Shell,
        page: &mut PageState,
        what: &str,
    ) -> Result<RgbaImage, String> {
        composed_with(ctx, shell, page, what).map(|(image, _)| image)
    }

    /// [`composed`], and what the composition said of the page if it
    /// drew it (`vy_shell::pace`).
    fn composed_with(
        ctx: &mut GlContext,
        shell: &mut Shell,
        page: &mut PageState,
        what: &str,
    ) -> Result<(RgbaImage, Option<vy_shell::pace::PageDraw>), String> {
        shell.set_page_layer(true);
        let (w, h) = (shell.frame().width, shell.frame().height);
        // Every row of the frame is sent: this is not the frame the
        // context composited last.
        let drew = ctx
            .compose(shell, Some((0, h)), page)
            .map_err(|e| format!("{what}: {e}"))?;
        // What the composition says of a page it drew, for the window's
        // frame times (`vy_shell::pace`): the canvas, what went to the
        // GPU and who drew it; and a page is drawn once for a list.
        if let Some(d) = drew {
            let whole = d.width as usize * d.height as usize * 4;
            let told = d.width > 0
                && d.height > 0
                && d.took >= d.build
                && match d.by {
                    vy_shell::pace::Drawer::Gpu => {
                        d.instances > 0
                            && d.upload_bytes > 0
                            && d.fills + d.coverage_paths <= d.instances
                    }
                    vy_shell::pace::Drawer::CpuUploaded => {
                        d.instances == 0
                            && d.upload_bytes == whole
                            && d.fills + d.coverage_paths == 0
                    }
                };
            if !told {
                return Err(format!("{what}: the page's drawing is reported as {d:?}"));
            }
        }
        let again = ctx
            .compose(shell, None, page)
            .map_err(|e| format!("{what}: {e}"))?;
        if again.is_some() {
            return Err(format!(
                "{what}: the page was drawn again for the same list"
            ));
        }
        Ok((window(ctx, w, h), drew))
    }

    /// Composite `shell`'s window with GL and on the CPU and compare:
    /// outside the page area the two are the same bytes; inside it they
    /// are within the tolerance of SPEC-11.3.2.
    fn compare_window(
        ctx: &mut GlContext,
        shell: &mut Shell,
        page: &mut PageState,
        scale: f32,
        what: &str,
        failures: &mut Vec<String>,
    ) -> Result<(Diff, u64), String> {
        let got = composed(ctx, shell, page, what)?;
        let (w, h) = (got.width, got.height);
        // The same state composited on the CPU, with the reference.
        shell.set_page_layer(false);
        let want = shell.frame().clone();
        shell.set_page_layer(true);
        let area = page_area(shell, scale);
        let mut chrome = 0u64;
        let mut bad = Vec::new();
        for y in 0..h {
            for x in 0..w {
                if inside(area, x, y) {
                    continue;
                }
                chrome += 1;
                let (g, c) = (pixel(&got, x, y), pixel(&want, x, y));
                if g[..3] != c[..3] {
                    bad.push(format!("({x}, {y}): {g:?}, the chrome's {c:?}"));
                }
            }
        }
        if !bad.is_empty() {
            failures.push(format!(
                "{what}: {} pixels outside the page area {area:?} are not the chrome's, the first {}",
                bad.len(),
                bad[0]
            ));
        }
        let d = Diff::of(&crop(&got, area), &crop(&want, area));
        if d.share() > DIFFERING_SHARE {
            failures.push(format!(
                "{what}: {:.3} % of the page area differs by more than {CHANNEL_DELTA} (max {})",
                d.share() * 100.0,
                d.max
            ));
        }
        if d.max > MAX_DELTA {
            failures.push(format!(
                "{what}: a pixel of the page area is {} levels off, more than {MAX_DELTA}",
                d.max
            ));
        }
        Ok((d, chrome))
    }

    /// A module that paints one colour (`rgba`, opaque) from far outside
    /// its canvas to far outside it, as `<name>.wasm` in `dir`.
    fn solid_page(dir: &Path, name: &str, rgba: u32) -> Result<Source, String> {
        let wasm = wat::parse_str(format!(
            r#"(module
                (import "vy" "dl_begin" (func $dl_begin (result i32)))
                (import "vy" "dl_end" (func $dl_end (result i32)))
                (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32)
                    (drop (call $dl_begin))
                    (drop (call $dl_rect (f32.const -10000) (f32.const -10000) (f32.const 20000) (f32.const 20000) (f32.const 0) (i32.const {})))
                    (drop (call $dl_end))
                    i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
            rgba as i32
        ))
        .map_err(|e| e.to_string())?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{name}.wasm"));
        std::fs::write(&path, wasm).map_err(|e| e.to_string())?;
        Ok(Source::File { path, draft: None })
    }

    /// How many pixels of `area` in `img` are exactly `rgb`.
    fn count(img: &RgbaImage, area: Area, rgb: [u8; 3]) -> u64 {
        let mut n = 0;
        for y in 0..img.height {
            for x in 0..img.width {
                n += u64::from(inside(area, x, y) && pixel(img, x, y)[..3] == rgb);
            }
        }
        n
    }

    /// SPEC-9.6.1, SPEC-11.3.2 (granskning 0011:3): a page whose display
    /// list the reference refuses shows no page in the GL window, as in
    /// the CPU window, and never the picture the framebuffer still holds
    /// of another tab. A red page and a blue page in two tabs; while the
    /// red one is shown (and is what the page framebuffer holds), the
    /// blue tab's process sends a list that does not decode; the blue tab
    /// is switched to. Its area is then empty, twice in a row (the second
    /// composition is of the same page version), nothing red is under
    /// the blue tab's address, the window is the CPU composition's, and
    /// the tab's log says why. Loaded again, the blue page is shown.
    fn shows_no_page_for_a_refused_list(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        use vy_shell::ipc::ToShell;
        use vy_shell::process::Inbound;
        use vy_shell::shell::Incoming;
        const RED: [u8; 3] = [255, 0, 0];
        const BLUE: [u8; 3] = [0, 0, 255];
        const WHITE: [u8; 3] = [255, 255, 255];
        let timeout = std::time::Duration::from_secs(60);
        let exe = PathBuf::from(env!("CARGO_BIN_EXE_vy-shell"));
        let dir = std::env::temp_dir().join(format!("vy-gl-refused-{}", std::process::id()));
        let mut shell = headless_shell(Some(exe), 640.0, 480.0, 1.0).map_err(|e| e.to_string())?;
        let mut page = PageState::default();
        let red = shell.open_tab(Some(solid_page(&dir, "red", 0xFF00_00FF)?));
        settle(&mut shell, 2, timeout)?;
        let blue = shell.open_tab(Some(solid_page(&dir, "blue", 0x0000_FFFF)?));
        settle(&mut shell, 2, timeout)?;
        let area = page_area(&shell, 1.0);
        let all = (area.2 * area.3) as u64;
        let expect = |got: &RgbaImage, rgb: [u8; 3], what: &str, failures: &mut Vec<String>| {
            let (r, b, w) = (
                count(got, area, RED),
                count(got, area, BLUE),
                count(got, area, WHITE),
            );
            if count(got, area, rgb) != all {
                failures.push(format!(
                    "{what}: of {all} pixels in the page area {r} are red, {b} blue, {w} white"
                ));
            }
        };
        // A page composited for the first time is drawn, by the GPU, on
        // a canvas the size of the page area, and the composition says
        // so: it is what the window's frame times are made of.
        let drawn_by_gpu = |drew: Option<vy_shell::pace::PageDraw>,
                            what: &str,
                            failures: &mut Vec<String>| {
            let told = drew.is_some_and(|d| {
                d.by == vy_shell::pace::Drawer::Gpu
                    && (i64::from(d.width), i64::from(d.height)) == (area.2, area.3)
                    && d.instances >= 1
            });
            if !told {
                failures.push(format!(
                    "{what}: the composition says the page was drawn as {drew:?}, the page area is {area:?}"
                ));
            }
        };
        let (got, drew) = composed_with(ctx, &mut shell, &mut page, "the blue tab")?;
        expect(&got, BLUE, "the blue tab", failures);
        drawn_by_gpu(drew, "the blue tab", failures);
        shell.switch_tab(false);
        settle(&mut shell, 2, timeout)?;
        let (got, drew) = composed_with(ctx, &mut shell, &mut page, "the red tab")?;
        expect(&got, RED, "the red tab", failures);
        drawn_by_gpu(drew, "the red tab", failures);
        if shell.active_tab() != Some(red) || page.shown().is_none() {
            return Err("the red tab is not the one shown".into());
        }

        // The blue tab's process, in the background, sends a list that
        // does not decode; then the user switches to the tab.
        let generation = shell.tab_generation(blue);
        shell.handle(Incoming::Tab(
            blue,
            generation,
            Inbound::Message(ToShell::Frame {
                // No opcode 0x7E (appendix C), and no END.
                display_list: vec![0x7E, 0x01, 0x02, 0x03],
                styles: Vec::new(),
                wants_more: false,
                over_budget: false,
            }),
        ));
        shell.switch_tab(true);
        if shell.active_tab() != Some(blue) {
            return Err("the blue tab is not active".into());
        }
        for round in ["first", "second"] {
            let what = format!("a refused list after a tab switch, {round} composition");
            let got = composed(ctx, &mut shell, &mut page, &what)?;
            expect(&got, WHITE, &what, failures);
            if page.shown().is_some() {
                failures.push(format!("{what}: the framebuffer's picture counts as shown"));
            }
        }
        let (d, _) = compare_window(
            ctx,
            &mut shell,
            &mut page,
            1.0,
            "a refused list against the CPU window",
            failures,
        )?;
        if d.any != 0 {
            failures.push(format!(
                "a refused list: the page area is not the CPU window's: {d:?}"
            ));
        }
        if !shell
            .tab_logs(blue)
            .iter()
            .any(|l| l.contains("display list not rendered"))
        {
            failures.push(format!(
                "a refused list is not in the tab's log: {:?}",
                shell.tab_logs(blue)
            ));
        }
        // The page loaded again draws, and is shown.
        shell.reload();
        settle(&mut shell, 2, timeout)?;
        let got = composed(ctx, &mut shell, &mut page, "the blue tab reloaded")?;
        expect(&got, BLUE, "the blue tab reloaded", failures);
        if page.shown().is_none() {
            failures.push("the reloaded page does not count as shown".into());
        }
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
        Ok(format!(
            "refused    a list that does not decode, after a tab switch: no page in the {all} pixels of the page area (not the other tab's), twice; shown again after a reload"
        ))
    }

    /// SPEC-9.6.1, SPEC-11.3.2 (granskning 0011:2): the GL window of a
    /// real shell, through `GlContext::compose` as `window.rs` calls it. A
    /// reference page; the same with the devtools panel open, with an op
    /// outlined, and zoomed (the canvas is then not the page area's
    /// size); a second window at scale 1.5; and a page that paints red
    /// from far outside its canvas to far outside it. Every time the
    /// pixels outside the page area are the CPU composition's bytes, and
    /// the page area is within the tolerance of it; the red page is red
    /// to the edge of its area and nowhere past it.
    fn composes_the_shell_window(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        use vy_shell::devtools::Command;
        let timeout = std::time::Duration::from_secs(60);
        let exe = PathBuf::from(env!("CARGO_BIN_EXE_vy-shell"));
        let local = |name: &str| Source::File {
            path: root().join(format!("target/wasm/{name}.wasm")),
            draft: Some(root().join(format!("conformance/manifests/{name}.json"))),
        };
        let mut sum = Diff::default();
        let mut chrome = 0u64;
        let mut cases = 0;
        let mut step = |ctx: &mut GlContext,
                        shell: &mut Shell,
                        page: &mut PageState,
                        scale: f32,
                        what: &str,
                        failures: &mut Vec<String>|
         -> Result<Diff, String> {
            settle(shell, 2, timeout)?;
            let (d, c) = compare_window(ctx, shell, page, scale, what, failures)?;
            if page.shown().is_none() {
                failures.push(format!("{what}: no page was drawn"));
            }
            sum.add(&d);
            chrome += c;
            cases += 1;
            Ok(d)
        };

        let mut shell =
            headless_shell(Some(exe.clone()), 900.0, 600.0, 1.0).map_err(|e| e.to_string())?;
        // What the window keeps of the page framebuffer, for this shell.
        let mut page = PageState::default();
        shell.open_tab(Some(local("shop")));
        step(ctx, &mut shell, &mut page, 1.0, "shop 900x600@1", failures)?;
        let whole = page_area(&shell, 1.0);
        shell.toggle_devtools();
        step(
            ctx,
            &mut shell,
            &mut page,
            1.0,
            "shop, devtools open",
            failures,
        )?;
        let narrow = page_area(&shell, 1.0);
        if narrow.2 >= whole.2 || narrow.0 + narrow.2 >= 900 {
            failures.push(format!(
                "the devtools panel did not narrow the page area: {whole:?}, then {narrow:?}"
            ));
        }
        shell.devtools_run(Command::SelectOp(2));
        step(
            ctx,
            &mut shell,
            &mut page,
            1.0,
            "shop, devtools, an op outlined",
            failures,
        )?;
        shell.zoom_step(1);
        step(
            ctx,
            &mut shell,
            &mut page,
            1.0,
            "shop, devtools, zoom 110 %",
            failures,
        )?;
        shell.zoom_step(1);
        step(
            ctx,
            &mut shell,
            &mut page,
            1.0,
            "shop, devtools, zoom 125 %",
            failures,
        )?;

        // A page that paints everywhere it can name.
        let dir = std::env::temp_dir().join(format!("vy-gl-compose-{}", std::process::id()));
        let tab = shell.open_tab(Some(solid_page(&dir, "red", 0xFF00_00FF)?));
        let d = step(
            ctx,
            &mut shell,
            &mut page,
            1.0,
            "a page painting past its canvas",
            failures,
        )?;
        if shell.tab_status(tab) != "running" {
            failures.push(format!("the red page: {}", shell.tab_status(tab)));
        }
        if d.any != 0 {
            failures.push(format!("the red page's area is not the reference's: {d:?}"));
        }
        let area = page_area(&shell, 1.0);
        let got = window(ctx, 900, 600);
        let mut red_inside = 0u64;
        let mut red_outside = 0u64;
        for y in 0..600 {
            for x in 0..900 {
                let is_red = pixel(&got, x, y)[..3] == [255, 0, 0];
                red_inside += u64::from(is_red && inside(area, x, y));
                red_outside += u64::from(is_red && !inside(area, x, y));
            }
        }
        if red_inside != (area.2 * area.3) as u64 || red_outside != 0 {
            failures.push(format!(
                "the red page: {red_inside} red pixels in its area of {}, {red_outside} outside it",
                area.2 * area.3
            ));
        }
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);

        // Another window, at scale 1.5.
        let mut shell = headless_shell(Some(exe), 600.0, 400.0, 1.5).map_err(|e| e.to_string())?;
        // What the window keeps of the page framebuffer, for this shell.
        let mut page = PageState::default();
        shell.open_tab(Some(local("text")));
        step(
            ctx,
            &mut shell,
            &mut page,
            1.5,
            "text 600x400@1.5",
            failures,
        )?;
        shell.toggle_devtools();
        step(
            ctx,
            &mut shell,
            &mut page,
            1.5,
            "text @1.5, devtools open",
            failures,
        )?;
        shell.shutdown();
        Ok(format!(
            "window     {cases} compositions of a shell (devtools, zoom, scale 1.5, a page painting past its canvas): {chrome} chrome pixels byte for byte the CPU composition's; page area {:.3} % of pixels differ at all, {:.3} % by more than {CHANNEL_DELTA}, max {}",
            sum.any as f64 / sum.pixels.max(1) as f64 * 100.0,
            sum.share() * 100.0,
            sum.max
        ))
    }

    struct Outcome {
        lines: Vec<String>,
        failures: Vec<String>,
    }

    /// SPEC-11.3.3: the 3D layer drawn on this context against the
    /// reference, as `hopp3d` draws it. At most this share of a frame's
    /// pixels may differ by more than [`LAYER_STEP`] in some channel.
    const LAYER_SHARE: f64 = 0.005;
    /// See [`LAYER_SHARE`].
    const LAYER_STEP: u8 = 16;

    /// SPEC-11.3.3 and SPEC-D.4.1 on this context: `hopp3d`'s two photos of
    /// the facit, a frame of the game with the bar and the card over the
    /// world, and the start card at scale 2, each drawn by `render_gl` and
    /// by the reference: the same budget report, the layer drawn on the
    /// GPU, and at most [`LAYER_SHARE`] of the pixels more than
    /// [`LAYER_STEP`] off.
    fn draws_the_3d_layer(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let root = root();
        let wasm = std::fs::read(root.join("target/wasm/hopp3d.wasm"))
            .map_err(|e| format!("hopp3d.wasm: {e} (run tools/build_modules.sh)"))?;
        let hash = vy_runtime::sha256(&wasm);
        let resources = |()| -> Result<Vec<vy_render::Resource>, String> {
            [
                ("grass", 256),
                ("rock", 256),
                ("bark", 128),
                ("leaves", 256),
                ("arrows", 256),
            ]
            .iter()
            .map(|(name, side)| {
                let path = root.join(format!("modules/hopp3d/res/{name}.png"));
                let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(vy_render::Resource::with_size(bytes, *side, *side))
            })
            .collect()
        };
        let load = |w: u32, h: u32, scale: f32| -> Result<Runtime, String> {
            let options = Options {
                abi_minor: 1,
                memory_max_pages: 512,
                resources: resources(())?,
                ..Options::default()
            };
            let mut rt = Runtime::load(&wasm, &hash, options).map_err(|e| e.to_string())?;
            rt.init(w, h, scale).map_err(|e| e.to_string())?;
            Ok(rt)
        };
        // Frames while the page asks for them, at most `most`: the last list.
        let frames = |rt: &mut Runtime, most: u32| -> Result<Vec<u8>, String> {
            let mut list = Vec::new();
            for _ in 0..most {
                if !rt.wants_frame() {
                    break;
                }
                list = rt.frame().map_err(|e| e.to_string())?.to_vec();
            }
            Ok(list)
        };
        let key = |rt: &mut Runtime, code: i32| -> Result<(), String> {
            rt.event(kind::KEY_DOWN, code, 0, 0, 0)
                .map_err(|e| e.to_string())?;
            rt.event(kind::KEY_UP, code, 0, 0, 0)
                .map_err(|e| e.to_string())?;
            Ok(())
        };
        let mut lines = Vec::new();
        let mut check = |rt: &mut Runtime,
                         list: &[u8],
                         w: u32,
                         h: u32,
                         scale: f32,
                         what: &str|
         -> Result<(), String> {
            let (pw, ph) = (
                (w as f32 * scale).round() as u32,
                (h as f32 * scale).round() as u32,
            );
            let (text, images) = rt.raster_parts();
            let want =
                vy_render::render(list, pw, ph, scale, text, images).map_err(|e| e.to_string())?;
            let mut r = Renderer::new(RasterPath::Fast);
            let started = std::time::Instant::now();
            let report = r
                .render_gl(&ctx.gl, &mut ctx.raster, list, pw, ph, scale, text, images)
                .map_err(|e| e.to_string())?;
            // SAFETY: the context is current on this thread.
            unsafe { glow::HasContext::finish(&ctx.gl) };
            let took = started.elapsed();
            let got = ctx.raster.read_page(&ctx.gl).ok_or("no page")?;
            if report != want.report {
                failures.push(format!(
                    "hopp3d {what}: the GL path's budget report {report:?} is not the reference's {:?}",
                    want.report
                ));
            }
            if !r.info().gpu {
                failures.push(format!(
                    "hopp3d {what}: the layer was drawn by the CPU ({:?})",
                    ctx.raster.layer3d_failed()
                ));
            }
            let over = got
                .data
                .chunks_exact(4)
                .zip(want.image.data.chunks_exact(4))
                .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > LAYER_STEP))
                .count() as f64
                / f64::from(pw * ph);
            if over > LAYER_SHARE {
                failures.push(format!(
                    "hopp3d {what}: {:.3} % of pixels differ by more than {LAYER_STEP} (at most {:.1} %)",
                    over * 100.0,
                    LAYER_SHARE * 100.0
                ));
            }
            if let Some(dir) = std::env::var_os("VY_GL_DUMP") {
                let dir = PathBuf::from(dir);
                let name = what.replace(' ', "-");
                std::fs::write(
                    dir.join(format!("hopp3d-{name}-gl.png")),
                    got.encode_png().unwrap(),
                )
                .unwrap();
                std::fs::write(
                    dir.join(format!("hopp3d-{name}-ref.png")),
                    want.image.encode_png().unwrap(),
                )
                .unwrap();
            }
            lines.push(format!(
                "{what}: {:.3} % of pixels more than {LAYER_STEP} off, {took:?} to glFinish",
                over * 100.0
            ));
            Ok(())
        };
        // The facit's two photos (F and N), and back.
        let mut rt = load(1280, 800, 1.0)?;
        for (code, what) in [(0x09, "photo"), (0x11, "photo near")] {
            key(&mut rt, code)?;
            let list = frames(&mut rt, 2_000)?;
            check(&mut rt, &list, 1280, 800, 1.0, what)?;
        }
        key(&mut rt, 0x29)?;
        // The game: started, running away with a jump, the bar over it.
        frames(&mut rt, 2_000)?;
        key(&mut rt, 44)?;
        rt.event(kind::KEY_DOWN, 82, 0, 0, 0)
            .map_err(|e| e.to_string())?;
        let mut list = Vec::new();
        for n in 0..50 {
            if n == 30 {
                key(&mut rt, 44)?;
            }
            list = rt.frame().map_err(|e| e.to_string())?.to_vec();
        }
        check(&mut rt, &list, 1280, 800, 1.0, "running")?;
        // The start card at scale 2.
        let mut rt = load(640, 400, 2.0)?;
        let list = frames(&mut rt, 2_000)?;
        check(&mut rt, &list, 640, 400, 2.0, "card at scale 2")?;
        Ok(format!("hopp3d: {}", lines.join("; ")))
    }

    /// Two hundred walls over a 640 x 400 window, each a little nearer,
    /// half of them lit, and a rectangle after them: half again the
    /// frame's budget (SPEC-D.4.1).
    fn walls() -> (Vec<u8>, ImageCache) {
        let mut images = ImageCache::empty(0);
        images
            .models
            .add(vy_render::Model {
                positions: vec![
                    [-9.0, -9.0, 0.0],
                    [9.0, -9.0, 0.0],
                    [9.0, 9.0, 0.0],
                    [-9.0, 9.0, 0.0],
                ],
                normals: vec![[0.0, 0.0, -1.0]; 4],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                colors: vec![[200, 120, 60]; 4],
                indices: vec![0, 1, 2, 0, 2, 3],
                len: 8 + 4 * 36 + 12,
                skin: None,
            })
            .unwrap();
        let scene = vy_dl::Scene {
            view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            focal: 320.0,
            centre: [320.0, 200.0],
            near: 0.5,
            far: 100.0,
            sun_dir: [0.3, 0.6, -1.0],
            sun: [0.6, 0.6, 0.55],
            sky: [0.3, 0.32, 0.36],
            ground: [0.2, 0.2, 0.22],
            fog: [0.8, 0.85, 0.9],
            fog_start: 30.0,
            fog_full: 60.0,
            fog_most: 0.5,
            shadow_centre: [0.0, 0.0, 10.0],
            shadow_radius: 10.0,
            shadow_reach: 20.0,
            clear: [0.1, 0.1, 0.1],
        };
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&scene).unwrap();
        for i in 0..200u8 {
            let t = f32::from(i) / 200.0;
            let mesh = vy_dl::Mesh {
                model: 1,
                matrix: [
                    1.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                    1.0,
                    8.0 - f32::from(i) * 0.02,
                ],
                image: 0,
                tint: [t, 0.6, 1.0 - t],
                gloss: 0.0,
                flags: if i % 2 == 0 {
                    vy_abi::m3::UNLIT as u8
                } else {
                    0
                },
            };
            dl.mesh(&mesh, 2, 4).unwrap();
        }
        dl.rect(10.0, 10.0, 40.0, 40.0, 0.0, 0xFFFF_FFFF).unwrap();
        dl.end().unwrap();
        (dl.bytes().to_vec(), images)
    }

    /// Granskning 0037, fynd 4: a layer the budget cuts (SPEC-D.4.1) is
    /// cut on the GPU where the reference cuts it: [`walls`] drawn by
    /// `render_gl` and by the reference give the same report, the cut
    /// one, and the same picture within [`LAYER_SHARE`] of the pixels.
    fn draws_a_layer_cut_by_the_budget(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (w, h) = (640, 400);
        let (list, images) = walls();
        let mut text = TextEngine::new();
        let want =
            vy_render::render(&list, w, h, 1.0, &mut text, &images).map_err(|e| e.to_string())?;
        if !want.report.truncated {
            failures.push(format!(
                "two hundred walls fit in the budget: {:?}",
                want.report
            ));
        }
        let mut r = Renderer::new(RasterPath::Fast);
        let report = r
            .render_gl(
                &ctx.gl,
                &mut ctx.raster,
                &list,
                w,
                h,
                1.0,
                &mut text,
                &images,
            )
            .map_err(|e| e.to_string())?;
        let got = ctx.raster.read_page(&ctx.gl).ok_or("no page")?;
        if report != want.report {
            failures.push(format!(
                "cut walls: the GL path's report {report:?} is not the reference's {:?}",
                want.report
            ));
        }
        if !r.info().gpu {
            failures.push("cut walls: drawn by the CPU".into());
        }
        let over = got
            .data
            .chunks_exact(4)
            .zip(want.image.data.chunks_exact(4))
            .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > LAYER_STEP))
            .count() as f64
            / f64::from(w * h);
        if over > LAYER_SHARE {
            failures.push(format!(
                "cut walls: {:.3} % of pixels differ by more than {LAYER_STEP}",
                over * 100.0
            ));
        }
        Ok(format!(
            "cut walls: {} of {} ops drawn, {:.3} % of pixels off",
            want.report.ops_done,
            vy_dl::decode(&list).map_or(0, |o| o.len()),
            over * 100.0
        ))
    }

    /// A floor and a back wall, a textured box with an alpha, three point
    /// lights, a pane of glass and an added glow, at 640 x 400: the layer
    /// of ABI 1.5 with and without a `LOOK`.
    /// `hot`: 2048 panes of flame at 64 added on top, past what a half
    /// float holds (SPEC-H.3.3, granskning 0078, fynd 3).
    fn light_and_glass(look: Option<vy_dl::Look>, hot: bool) -> (Vec<u8>, ImageCache) {
        // A 16 x 16 checker with a soft alpha, for the glass.
        let mut img = RgbaImage::new(16, 16);
        for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % 16, i / 16);
            let on = (x / 4 + y / 4) % 2 == 0;
            p.copy_from_slice(&[
                if on { 220 } else { 40 },
                120,
                if on { 60 } else { 200 },
                (40 + x * 13) as u8,
            ]);
        }
        let mut images = ImageCache::empty(1);
        assert!(images.set_decoded(1, img));
        let quad = |c: [[f32; 3]; 4], n: [f32; 3], rgb: [u8; 3]| vy_render::Model {
            positions: c.to_vec(),
            normals: vec![n; 4],
            uvs: vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
            colors: vec![rgb; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            len: 8 + 4 * 36 + 12,
            skin: None,
        };
        let floor = quad(
            [
                [-8.0, -1.0, 1.0],
                [8.0, -1.0, 1.0],
                [8.0, -1.0, 16.0],
                [-8.0, -1.0, 16.0],
            ],
            [0.0, 1.0, 0.0],
            [150, 140, 120],
        );
        let wall = quad(
            [
                [-8.0, -1.0, 9.0],
                [8.0, -1.0, 9.0],
                [8.0, 5.0, 9.0],
                [-8.0, 5.0, 9.0],
            ],
            [0.0, 0.0, -1.0],
            [90, 110, 160],
        );
        let pane = quad(
            [
                [-2.5, -1.0, 4.0],
                [-0.5, -1.0, 4.0],
                [-0.5, 1.5, 5.0],
                [-2.5, 1.5, 5.0],
            ],
            [0.0, 0.37, -0.93],
            [255, 255, 255],
        );
        let flame = quad(
            [
                [0.8, -1.0, 6.0],
                [2.2, -1.0, 6.0],
                [2.0, 1.2, 6.2],
                [1.0, 1.2, 6.2],
            ],
            [0.0, 0.0, -1.0],
            [255, 150, 40],
        );
        let mut stack = flame.clone();
        for k in 1..2048u16 {
            stack.positions.extend(&flame.positions);
            stack.normals.extend(&flame.normals);
            stack.uvs.extend(&flame.uvs);
            stack.colors.extend(&flame.colors);
            stack
                .indices
                .extend(flame.indices.iter().map(|i| i + 4 * k));
        }
        stack.len = 8 + 2048 * (4 * 36 + 12);
        for m in [floor, wall, pane, flame, stack] {
            images.models.add(m).unwrap();
        }
        let scene = vy_dl::Scene {
            view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            focal: 320.0,
            centre: [320.0, 200.0],
            near: 0.5,
            far: 100.0,
            sun_dir: [0.3, 0.6, -1.0],
            sun: [0.5, 0.48, 0.44],
            sky: [0.25, 0.27, 0.32],
            ground: [0.15, 0.14, 0.13],
            fog: [0.6, 0.65, 0.7],
            fog_start: 8.0,
            fog_full: 30.0,
            fog_most: 0.5,
            shadow_centre: [0.0, 0.0, 8.0],
            shadow_radius: 12.0,
            shadow_reach: 20.0,
            clear: [0.1, 0.1, 0.12],
        };
        let mesh = |model: u32, gloss: f32, flags: i32| vy_dl::Mesh {
            model,
            matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            image: 0,
            tint: [1.0; 3],
            gloss,
            flags: flags as u8,
        };
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&scene).unwrap();
        dl.mesh(&mesh(1, 0.1, vy_abi::m3::RECEIVES), 2, 4).unwrap();
        dl.mesh(&mesh(2, 0.6, vy_abi::m3::RECEIVES), 2, 4).unwrap();
        if let Some(l) = look {
            dl.look(&l).unwrap();
        }
        for (at, color, reach) in [
            ([1.5, 0.0, 5.5], [6.0, 3.0, 0.8], 5.0),
            ([-3.0, 1.0, 7.0], [0.5, 1.0, 3.0], 4.0),
            ([4.0, 2.0, 8.5], [2.0, 2.0, 2.0], 3.0),
        ] {
            dl.light(&vy_dl::Light { at, color, reach }).unwrap();
        }
        dl.glass(
            &vy_dl::Glass {
                model: 3,
                matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                image: 1,
                tint: [1.0; 3],
                gloss: 0.8,
                opacity: 0.7,
                flags: vy_abi::m3::RECEIVES as u8,
            },
            2,
            4,
        )
        .unwrap();
        dl.glass(
            &vy_dl::Glass {
                model: 4,
                matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                image: 0,
                tint: [4.0, 3.0, 2.0],
                gloss: 0.0,
                opacity: 0.8,
                flags: (vy_abi::m3::UNLIT | vy_abi::m3::ADDITIVE) as u8,
            },
            2,
            4,
        )
        .unwrap();
        if hot {
            dl.glass(
                &vy_dl::Glass {
                    model: 5,
                    matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                    image: 0,
                    tint: [64.0; 3],
                    gloss: 0.0,
                    opacity: 1.0,
                    flags: (vy_abi::m3::UNLIT | vy_abi::m3::ADDITIVE) as u8,
                },
                2,
                4,
            )
            .unwrap();
        }
        dl.rect(10.0, 10.0, 40.0, 40.0, 0.0, 0xFFFF_FFFF).unwrap();
        dl.end().unwrap();
        (dl.bytes().to_vec(), images)
    }

    /// SPEC-11.3.3 for ABI 1.5 (SPEC appendix H): the GPU draws point
    /// lights, glass laid over and added, and a layer in linear light with
    /// its glow and curve within the tolerance of the reference, also when
    /// glass adds past what the GPU's half floats hold.
    fn spec_11_3_3_the_gpu_draws_light_and_glass_within_the_tolerance(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (w, h) = (640, 400);
        let mut lines = Vec::new();
        let hot = vy_dl::Look {
            exposure: 1.0 / 65_536.0,
            bloom: 0.8,
            bloom_from: 0.7,
            haze: 0.6,
        };
        for (what, look, hot) in [
            ("bytes", None, false),
            (
                "linear",
                Some(vy_dl::Look {
                    exposure: 1.2,
                    bloom: 0.0,
                    bloom_from: 1.0,
                    haze: 0.6,
                }),
                false,
            ),
            (
                "linear with glow",
                Some(vy_dl::Look {
                    exposure: 1.2,
                    bloom: 0.8,
                    bloom_from: 0.7,
                    haze: 0.6,
                }),
                false,
            ),
            ("past a half float", Some(hot), true),
        ] {
            let (list, images) = light_and_glass(look, hot);
            let mut text = TextEngine::new();
            let want = vy_render::render(&list, w, h, 1.0, &mut text, &images)
                .map_err(|e| e.to_string())?;
            let mut r = Renderer::new(RasterPath::Fast);
            let report = r
                .render_gl(
                    &ctx.gl,
                    &mut ctx.raster,
                    &list,
                    w,
                    h,
                    1.0,
                    &mut text,
                    &images,
                )
                .map_err(|e| e.to_string())?;
            let got = ctx.raster.read_page(&ctx.gl).ok_or("no page")?;
            if report != want.report {
                failures.push(format!(
                    "light and glass {what}: the GL path's report {report:?} is not the reference's {:?}",
                    want.report
                ));
            }
            if !r.info().gpu {
                failures.push(format!(
                    "light and glass {what}: drawn by the CPU ({:?})",
                    ctx.raster.layer3d_failed()
                ));
            }
            let over = got
                .data
                .chunks_exact(4)
                .zip(want.image.data.chunks_exact(4))
                .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > LAYER_STEP))
                .count() as f64
                / f64::from(w * h);
            if over > LAYER_SHARE {
                failures.push(format!(
                    "light and glass {what}: {:.3} % of pixels differ by more than {LAYER_STEP}",
                    over * 100.0
                ));
            }
            if let Some(dir) = std::env::var_os("VY_GL_DUMP") {
                let dir = PathBuf::from(dir);
                let name = what.replace(' ', "-");
                std::fs::write(
                    dir.join(format!("h-{name}-gl.png")),
                    got.encode_png().unwrap(),
                )
                .unwrap();
                std::fs::write(
                    dir.join(format!("h-{name}-ref.png")),
                    want.image.encode_png().unwrap(),
                )
                .unwrap();
            }
            lines.push(format!("{what}: {:.3} % off", over * 100.0));
        }
        Ok(format!("light and glass: {}", lines.join("; ")))
    }

    /// SPEC-11.3.3 for ABI 1.6 (SPEC appendix I), granskning 0084: the GPU
    /// draws the pass before the layer, the shadow in corners, soft
    /// shadows, sharp images, relief, the shafts and the picture's colour
    /// and edges within the tolerance of the reference, in the cases of
    /// `gl/motor2.rs`, among them the view at half scale (fynd 2).
    fn review_0084_the_gpu_draws_harder_lists_within_the_tolerance(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let mut cases = motor2::cases();
        cases.extend(motor2::half_scale());
        let (lines, over) = motor2::run(ctx, cases)?;
        failures.extend(over.into_iter().map(|o| format!("motor 2 {o}")));
        Ok(format!("motor 2: {}", lines.join("; ")))
    }

    /// SPEC-11.3.3 for ABI 1.9 (SPEC appendix L): the GPU bends a `BEND`
    /// in its vertex programs, the shadow map's and the pass before the
    /// layer's too, within the tolerance of the reference, which bends on
    /// the CPU, in the cases of `gl/hud.rs`.
    fn gl_draws_a_bend_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, hud::cases())?;
        failures.extend(over.into_iter().map(|o| format!("bend {o}")));
        Ok(format!("bend: {}", lines.join("; ")))
    }

    /// SPEC-L.5.3, SPEC-11.3.3: the GPU draws a `SPARKS` and a `TRAIL` from
    /// the vertices the client makes, laid over and adding, in plain and
    /// in linear light, as the reference does (`gnistor.rs`).
    fn gl_draws_sparks_and_a_trail_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, gnistor::cases())?;
        failures.extend(over.into_iter().map(|o| format!("sparks {o}")));
        Ok(format!("sparks: {}", lines.join("; ")))
    }

    /// SPEC-L.7.1 to SPEC-L.7.4, SPEC-11.3.3: the GPU draws a `TOON`, its
    /// tones, shadow side, hard gloss and lines, as the reference does
    /// (`ritstil.rs`).
    fn gl_draws_a_toon_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, ritstil::cases())?;
        failures.extend(over.into_iter().map(|o| format!("toon {o}")));
        Ok(format!("toon: {}", lines.join("; ")))
    }

    /// SPEC-L.9.1 to SPEC-L.9.4, SPEC-11.3.3: the GPU draws a `FOCUS`, the
    /// distance from the pass, the soft part and its weights, before the
    /// glow, as the reference does (`skarpedjup.rs`).
    fn gl_draws_a_focus_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, skarpedjup::cases())?;
        failures.extend(over.into_iter().map(|o| format!("focus {o}")));
        Ok(format!("focus: {}", lines.join("; ")))
    }

    /// SPEC-L.11.1, SPEC-11.3.3: the GPU draws a `RIM`, the edge in the
    /// backlight on the image's surfaces only, as the reference does
    /// (`kantljus.rs`).
    fn gl_draws_a_rim_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, kantljus::cases())?;
        failures.extend(over.into_iter().map(|o| format!("rim {o}")));
        Ok(format!("rim: {}", lines.join("; ")))
    }

    /// SPEC-L.13.1, SPEC-11.3.3: the GPU draws an `AIR`, the fog and the
    /// haze thinned out with height, as the reference does (`luft.rs`).
    fn gl_draws_an_air_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, luft::cases())?;
        failures.extend(over.into_iter().map(|o| format!("air {o}")));
        Ok(format!("air: {}", lines.join("; ")))
    }

    /// SPEC-L.15.1 to SPEC-L.15.3, SPEC-11.3.3: the GPU draws a `WATER`,
    /// its waves, mirror and glitter, as the reference does (`vatten.rs`).
    fn gl_draws_water_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, vatten::cases())?;
        failures.extend(over.into_iter().map(|o| format!("water {o}")));
        Ok(format!("water: {}", lines.join("; ")))
    }

    /// SPEC-L.17.1, SPEC-11.3.3: the GPU draws a `MANY`, each instance as
    /// a `MESH`, as the reference does (`manga.rs`).
    fn gl_draws_many_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, manga::cases())?;
        failures.extend(over.into_iter().map(|o| format!("many {o}")));
        Ok(format!("many: {}", lines.join("; ")))
    }

    /// SPEC-L.19.1, SPEC-11.3.3: the GPU draws a `MATTER`, the map's gloss
    /// and glow, as the reference does (`material.rs`).
    fn gl_draws_a_matter_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, material::cases())?;
        failures.extend(over.into_iter().map(|o| format!("matter {o}")));
        Ok(format!("matter: {}", lines.join("; ")))
    }

    /// ABI 1.9 (SPEC-L.21): the GPU cuts a CUT's holes as the reference
    /// does, in the picture, the pass before the layer and the shadow map
    /// (`vy_3dfall::urklipp`).
    fn gl_cuts_holes_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, urklipp::cases())?;
        failures.extend(over.into_iter().map(|o| format!("cut {o}")));
        Ok(format!("cut: {}", lines.join("; ")))
    }

    /// ABI 1.9 (SPEC-L.23): the GPU draws a MIRROR's image and the water
    /// that reads it as the reference does (`vy_3dfall::spegel`).
    fn gl_mirrors_as_the_reference_does(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (lines, over) = motor2::run(ctx, spegel::cases())?;
        failures.extend(over.into_iter().map(|o| format!("mirror {o}")));
        Ok(format!("mirror: {}", lines.join("; ")))
    }

    /// Granskning 0037, fynd 2: the layer's buffers age by page frames,
    /// with a layer or without: a frame without one lets go of the
    /// multisampled frame at once, and 600 such frames let go of every
    /// model and image; a layer drawn after that has them made again.
    fn lets_go_of_the_layers_buffers(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        let (list, images) = walls();
        let mut text = TextEngine::new();
        let mut r = Renderer::new(RasterPath::Fast);
        r.render_gl(
            &ctx.gl,
            &mut ctx.raster,
            &list,
            640,
            400,
            1.0,
            &mut text,
            &images,
        )
        .map_err(|e| e.to_string())?;
        let Some(held) = ctx.raster.layer3d_held() else {
            failures.push(format!(
                "no 3D layer on this context: {:?}",
                ctx.raster.layer3d_failed()
            ));
            return Ok("buffers: no 3D layer".into());
        };
        let after_layer = held;
        if !(held.0 >= 1 && held.2) {
            failures.push(format!("after a layer: {held:?} held"));
        }
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 8.0, 8.0, 0.0, 0xFF00_00FF).unwrap();
        dl.end().unwrap();
        let flat = dl.bytes().to_vec();
        let none = ImageCache::empty(0);
        let mut draw_flat = |ctx: &mut GlContext| -> Result<(), String> {
            r.render_gl(
                &ctx.gl,
                &mut ctx.raster,
                &flat,
                64,
                64,
                1.0,
                &mut text,
                &none,
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
        };
        draw_flat(ctx)?;
        let one = ctx.raster.layer3d_held().unwrap_or_default();
        if one.2 {
            failures.push("a frame without a layer keeps the multisampled frame".into());
        }
        for _ in 0..600 {
            draw_flat(ctx)?;
        }
        let gone = ctx.raster.layer3d_held().unwrap_or_default();
        if gone != (0, 0, false) {
            failures.push(format!("600 frames without a layer leave {gone:?} held"));
        }
        let mut r = Renderer::new(RasterPath::Fast);
        r.render_gl(
            &ctx.gl,
            &mut ctx.raster,
            &list,
            640,
            400,
            1.0,
            &mut text,
            &images,
        )
        .map_err(|e| e.to_string())?;
        let again = ctx.raster.layer3d_held().unwrap_or_default();
        if !(again.0 == 1 && again.2) {
            failures.push(format!("a layer after them: {again:?} held"));
        }
        Ok(format!(
            "buffers: {after_layer:?} after a layer, {one:?} after a frame without, {gone:?} after 600 more"
        ))
    }

    /// Granskning 0038, fynd 3: Hopp 3D in a shell as the window composes
    /// it, a window's shell (`set_light_layers`): the GPU draws the
    /// layer, the shell says so in the line the window prints once, and
    /// the layer's charge was timed for the window's line of frame times.
    fn says_the_gpu_drew_the_3d_layer(
        ctx: &mut GlContext,
        failures: &mut Vec<String>,
    ) -> Result<String, String> {
        use vy_shell::shell::LayerDrawer;
        let exe = PathBuf::from(env!("CARGO_BIN_EXE_vy-shell"));
        let mut shell = headless_shell(Some(exe), 800.0, 600.0, 1.0).map_err(|e| e.to_string())?;
        shell.set_light_layers(true);
        shell.open_tab(Some(Source::File {
            path: root().join("target/wasm/hopp3d.wasm"),
            draft: Some(root().join("conformance/manifests/hopp3d.json")),
        }));
        settle(&mut shell, 1000, std::time::Duration::from_secs(120))?;
        let mut page = PageState::default();
        let (_, drew) = composed_with(ctx, &mut shell, &mut page, "hopp3d in a window")?;
        let drawer = shell.layer_drawer();
        let charge = shell.layer_charge();
        let line = shell.take_layer_line();
        if drew.is_none() {
            failures.push("hopp3d in a window: no page was drawn".into());
        }
        if drawer != Some(LayerDrawer::Gpu) {
            failures.push(format!(
                "hopp3d in a window: the layer was drawn by {drawer:?}"
            ));
        }
        if line != Some("3D layer drawn by the GPU") {
            failures.push(format!("hopp3d in a window: the window's line is {line:?}"));
        }
        if shell.take_layer_line().is_some() {
            failures.push("hopp3d in a window: the line is said twice".into());
        }
        if charge.is_none() {
            failures.push("hopp3d in a window: the layer's charge was not timed".into());
        }
        shell.shutdown();
        Ok(format!(
            "hopp3d in a window: {drawer:?}, its charge {charge:?} (a debug build)"
        ))
    }

    fn run(ctx: &mut GlContext) -> Result<Outcome, String> {
        let mut lines = vec![format!(
            "GL: {}; a context lost to a graphics reset is {}",
            ctx.raster.version(),
            if ctx.notices_loss() {
                "noticed (reset notification)"
            } else {
                "not noticed unless GL reports an error"
            }
        )];
        let mut failures = Vec::new();
        // Granskning 0011:5: the context this test draws on is whole, and
        // asking says so.
        if let Err(e) = ctx.alive() {
            failures.push(format!("a live context is reported lost: {e}"));
        }
        // A context that says it is Mesa's llvmpipe is known for a
        // software renderer by the name it gives itself (the window
        // leaves such a GL for the client's own software path; this
        // test draws on it all the same).
        if ctx.raster.version().contains("llvmpipe") && ctx.software() != Some("llvmpipe") {
            failures.push(format!(
                "llvmpipe is not known for a software renderer: {:?}",
                ctx.software()
            ));
        }
        // The shader fills polygons on this context: its fill gave the
        // reference's bytes when the pipeline was built.
        match ctx.raster.fills() {
            Ok(true) => {}
            Ok(false) => failures.push("the shader's fill is off".into()),
            Err(why) => failures.push(format!("the shader's fill failed its check: {why}")),
        }
        let mut budget = None;
        let mut check = |class: &str, d: &Diff, what: &str| {
            if d.share() > DIFFERING_SHARE {
                failures.push(format!(
                    "{class} {what}: {:.3} % of pixels differ by more than {CHANNEL_DELTA} (max {})",
                    d.share() * 100.0,
                    d.max
                ));
            }
            if d.max > MAX_DELTA {
                failures.push(format!(
                    "{class} {what}: the pixel at {:?} is {} levels off, more than {MAX_DELTA}",
                    d.max_at, d.max
                ));
            }
        };

        // The frame of SPEC-13.2.1, at two scales.
        let mut frame = Class::default();
        for (w, h, scale) in [(1280u32, 800u32, 1.0f32), (1280, 800, 2.0)] {
            let mut t = TextEngine::new();
            let f = vy_render::bench::frame_2000(&mut t, w as f32 / scale, h as f32 / scale);
            let mut r = Renderer::new(RasterPath::Fast);
            // Twice: the second frame finds its glyphs in the atlas.
            for pass in 0..2 {
                let (d, gpu, stats) =
                    compare(ctx, &mut r, &f.list, w, h, scale, &mut t, &f.images)?;
                let what = format!("{w}x{h}@{scale} pass {pass}");
                check("frame_2000", &d, &what);
                frame.add(d, what, gpu, stats);
            }
        }
        lines.push(frame.line("frame_2000"));

        // SPEC-13.2.1 on this context, in release: the frame drawn whole 100
        // times, each waited out (`glFinish`). A software GL (llvmpipe) is
        // no GPU: the line is the report, and the budget is asserted only
        // with VY_GL_BUDGET set (the owner's PC, docs/notes/m5-gpu.md).
        if !cfg!(debug_assertions) {
            let mut t = TextEngine::new();
            let f = vy_render::bench::frame_2000(&mut t, 1280.0, 800.0);
            let mut r = Renderer::new(RasterPath::Fast);
            let mut wall = Vec::new();
            let mut prep = Vec::new();
            for i in 0..110 {
                let start = std::time::Instant::now();
                r.render_gl(
                    &ctx.gl,
                    &mut ctx.raster,
                    &f.list,
                    1280,
                    800,
                    1.0,
                    &mut t,
                    &f.images,
                )
                .map_err(|e| e.to_string())?;
                // SAFETY: the context is current on this thread.
                unsafe { glow::HasContext::finish(&ctx.gl) };
                if i >= 10 {
                    wall.push(start.elapsed());
                    prep.push(ctx.raster.stats().prepare);
                }
            }
            wall.sort();
            prep.sort();
            let stats = ctx.raster.stats();
            lines.push(format!(
                "SPEC-13.2.1 on this context: P50 {:?}, P95 {:?} per frame to glFinish; CPU before the GPU (instances, clip table, paths, GL calls) P50 {:?}; {} instances, {} draw calls, {} bytes uploaded per frame",
                wall[49], wall[94], prep[49], stats.instances, stats.draws, stats.upload_bytes
            ));
            if std::env::var_os("VY_GL_BUDGET").is_some()
                && wall[94] > std::time::Duration::from_millis(2)
            {
                budget = Some(format!("SPEC-13.2.1: P95 {:?} over 2 ms", wall[94]));
            }
        }

        // Random lists.
        let images = picture();
        let mut random = Class::default();
        let mut g = Gen(0x9E37_79B9_7F4A_7C15);
        let mut t = TextEngine::new();
        let styles = [
            t.style(font::SANS, 13.0, weight::NORMAL, 0x2221_1FFF)
                .unwrap(),
            t.style(font::SERIF, 16.0, weight::BOLD, 0x3366_99C0)
                .unwrap(),
            t.style(font::MONO, 11.0, weight::NORMAL, 0xD64B_2FFF)
                .unwrap(),
        ];
        let mut r = Renderer::new(RasterPath::Fast);
        for case in 0..120 {
            let (w, h) = [(320u32, 200u32), (257, 129), (160, 300)][case % 3];
            let scale = [1.0f32, 1.5, 2.0][(case / 3) % 3];
            let list = random_list(&mut g, &styles, w as f32 / scale, h as f32 / scale);
            let (d, gpu, stats) = compare(ctx, &mut r, &list, w, h, scale, &mut t, &images)?;
            let what = format!("case {case} {w}x{h}@{scale}");
            check("random", &d, &what);
            random.add(d, what, gpu, stats);
        }
        lines.push(random.line("random"));

        // Thin strokes with sharp corners (granskning 0011:4): the
        // reference draws a stroke at most a pixel wide as a hairline,
        // without joins, and the GL path must draw the same line. Widths
        // from a quarter of a pixel to a few, at three scales.
        let mut strokes = Class::default();
        let mut g = Gen(0x0BAD_5EED_1357_9BDF);
        let none = ImageCache::empty(0);
        let mut r = Renderer::new(RasterPath::Fast);
        for case in 0..45 {
            let scale = [1.0f32, 1.5, 2.0][case % 3];
            let stroke = [1.0f32, 0.5, 0.25, 1.5, 2.2][(case / 3) % 5];
            let (w, h) = (300u32, 220u32);
            let list = stroke_list(&mut g, w as f32 / scale, h as f32 / scale, stroke);
            let (d, gpu, stats) = compare(ctx, &mut r, &list, w, h, scale, &mut t, &none)?;
            let what = format!("case {case} stroke {stroke}@{scale}");
            check("strokes", &d, &what);
            strokes.add(d, what, gpu, stats);
        }
        lines.push(strokes.line("strokes"));

        // Filled polygons, which the shader fills from their edges with
        // the reference's own scan conversion (`vy_render::fill`): no
        // coverage is rasterized on the CPU for them. Each list is drawn
        // again with the fill turned off, every polygon from a coverage
        // texture as before the shader filled any: the shader's picture
        // is no further from the reference than that one.
        let mut fill_failures: Vec<String> = Vec::new();
        let mut polygons = Class::default();
        let mut from_coverage = Class::default();
        let mut g = Gen(0x5DEE_CE66_D1CE_4E5B);
        let mut r = Renderer::new(RasterPath::Fast);
        let mut r_off = Renderer::new(RasterPath::Fast);
        let (mut bytes_on, mut bytes_off) = (0usize, 0usize);
        for case in 0..60 {
            let (w, h) = [(320u32, 200u32), (257, 129), (160, 300), (640, 400)][case % 4];
            let scale = [1.0f32, 1.5, 2.0][(case / 4) % 3];
            let list = polygon_list(&mut g, w as f32 / scale, h as f32 / scale);
            let (d, gpu, stats) = compare(ctx, &mut r, &list, w, h, scale, &mut t, &none)?;
            let what = format!("case {case} {w}x{h}@{scale}");
            check("polygons", &d, &what);
            if !gpu || stats.fills == 0 || stats.coverage_paths != 0 {
                fill_failures.push(format!(
                    "polygons {what}: {} polygons filled by the shader, {} paths from coverage (on GL: {gpu})",
                    stats.fills, stats.coverage_paths
                ));
            }
            bytes_on += stats.upload_bytes;
            let filled = stats.fills;
            polygons.add(d, what.clone(), gpu, stats);
            ctx.raster.set_fills(false);
            let off = compare(ctx, &mut r_off, &list, w, h, scale, &mut t, &none);
            ctx.raster.set_fills(true);
            let (d, gpu, stats) = off?;
            // Coverage is made for every polygon the shader filled, and
            // for one it had nothing to draw of.
            if !gpu || stats.fills != 0 || stats.coverage_paths < filled {
                fill_failures.push(format!(
                    "polygons {what}, the fill off: {} polygons filled by the shader, {} paths from coverage, {filled} with the fill on (on GL: {gpu})",
                    stats.fills, stats.coverage_paths
                ));
            }
            bytes_off += stats.upload_bytes;
            from_coverage.add(d, what, gpu, stats);
        }
        lines.push(polygons.line("polygons"));
        lines.push(from_coverage.line("(coverage)"));
        lines.push(format!(
            "polygons   handed to the GPU: {:.1} MB with the shader's fill, {:.1} MB as coverage",
            bytes_on as f64 / 1e6,
            bytes_off as f64 / 1e6
        ));
        // Coverage clipped to an op's footprint is now and then a level
        // nearer the reference by chance; one pixel in ten thousand is
        // allowed for that.
        if polygons.sum.over > from_coverage.sum.over + polygons.sum.pixels / 10_000 {
            fill_failures.push(format!(
                "polygons: {} pixels differ by more than {CHANNEL_DELTA} with the shader's fill, {} from coverage",
                polygons.sum.over, from_coverage.sum.over
            ));
        }
        if bytes_on * 4 > bytes_off {
            fill_failures.push(format!(
                "polygons: {bytes_on} bytes handed to the GPU with the shader's fill, {bytes_off} as coverage"
            ));
        }
        // And the fill alone, exactly: polygons drawn one at a time,
        // black on white, every pixel the byte `vy_render::fill` computes
        // for it. The check the pipeline runs when it is built, with 800
        // generated polygons after its own eleven: on a square, and on
        // strips as long as the largest canvas the fill takes.
        let exact = ctx
            .raster
            .check_fills(&ctx.gl, 800)
            .map_err(|e| format!("the fill check: {e}"))?;
        lines.push(format!(
            "fill       {} polygons alone, {} pixels: {} not the reference's byte",
            exact.polygons, exact.pixels, exact.differing
        ));
        if exact.differing != 0 || exact.polygons < 500 {
            fill_failures.push(format!(
                "the shader's fill: {} of {} pixels of {} polygons are not the reference's byte{}",
                exact.differing,
                exact.pixels,
                exact.polygons,
                exact
                    .first
                    .map(|f| format!(", first {f}"))
                    .unwrap_or_default()
            ));
        }
        // A context whose fill fails the check (here: the check is told
        // to expect every pixel a level off): the fill is off and says
        // why, it stays off when asked for, and polygons are drawn from
        // coverage. Checked again without the skew it is on again
        // (granskning 0026:5).
        {
            let failed = ctx.raster.verify_fills(&ctx.gl, 1).map_err(str::to_string);
            let said = match &failed {
                Err(why) => why.contains("pixels differ, first"),
                Ok(()) => false,
            };
            ctx.raster.set_fills(true);
            let still = ctx.raster.fills().map_err(str::to_string);
            let list = polygon_list(&mut g, 320.0, 200.0);
            let mut r = Renderer::new(RasterPath::Fast);
            let drawn = compare(ctx, &mut r, &list, 320, 200, 1.0, &mut t, &none);
            let again = ctx.raster.verify_fills(&ctx.gl, 0).map_err(str::to_string);
            let (d, gpu, stats) = drawn?;
            check("polygons", &d, "after a failed check");
            if !said
                || still.as_ref().err() != failed.as_ref().err()
                || !gpu
                || stats.fills != 0
                || stats.coverage_paths == 0
                || again.is_err()
                || ctx.raster.fills() != Ok(true)
            {
                fill_failures.push(format!(
                    "a failed fill check: it said {failed:?}; asked for, the fill is {still:?}; a list was drawn on GL: {gpu}, {} polygons by the shader, {} from coverage; checked again: {again:?}, and the fill is {:?}",
                    stats.fills,
                    stats.coverage_paths,
                    ctx.raster.fills()
                ));
            }
            lines.push(format!(
                "fill       a failed check turns the fill off ({} paths from coverage), a passed one on again",
                stats.coverage_paths
            ));
        }

        // Shapes as large as the window (granskning 0021). One that spans
        // a window wider than the 2048 texels the paths' coverage used to
        // be packed into is still the GPU's to draw; and when a frame's
        // shapes are more coverage than the pipeline holds for a canvas
        // (eight canvas heights of rows, or the card's largest texture),
        // the frame is drawn all the same, by the CPU path, not with a
        // texture the card refused.
        let mut large = Class::default();
        let mut wide_on_cpu = None;
        let mut much_on_gpu = None;
        // The shapes are polygons, and the shader fills them: with its
        // fill there is no coverage to hold, and both frames are the
        // GPU's. The limits of coverage are tried with the fill off.
        for fills in [true, false] {
            ctx.raster.set_fills(fills);
            let mut r = Renderer::new(RasterPath::Fast);
            let how = if fills { "" } else { ", from coverage" };
            let (w, h) = (2600u32, 240u32);
            let list = spanning_list(w as f32, h as f32, 3);
            let (d, gpu, stats) = match compare(ctx, &mut r, &list, w, h, 1.0, &mut t, &none) {
                Ok(v) => v,
                Err(e) => {
                    ctx.raster.set_fills(true);
                    return Err(e);
                }
            };
            let what = format!("3 shapes across {w}x{h}{how}");
            check("large", &d, &what);
            if !gpu {
                wide_on_cpu = Some(format!("large {what}: drawn by the CPU path"));
            }
            large.add(d, what, gpu, stats);
            let (w, h) = (1100u32, 1000u32);
            // Faces as large as the canvas, of two slanted edges each
            // (the shader walks a polygon's edges for every pixel of its
            // footprint, and thirty-two a pixel of canvas in one frame).
            // Twelve are all the shader's: twelve polygons and a few
            // kilobytes. Of twenty it fills the first sixteen, and the
            // other four come from coverage. Of forty the rest are more
            // coverage than the pipeline holds, with the fill or
            // without: the CPU path's. And five of six edges are the
            // shader's.
            #[derive(Clone, Copy)]
            enum Want {
                Shader,
                Both,
                Cpu,
            }
            let cases: &[(u32, bool, Want)] = if fills {
                &[
                    (12, false, Want::Shader),
                    (20, false, Want::Both),
                    (5, true, Want::Shader),
                    (40, false, Want::Cpu),
                ]
            } else {
                &[(40, false, Want::Cpu)]
            };
            for &(count, six, want) in cases {
                let list = if six {
                    spanning_hexagons(w as f32, h as f32, count)
                } else {
                    spanning_list(w as f32, h as f32, count)
                };
                let (d, gpu, stats) = match compare(ctx, &mut r, &list, w, h, 1.0, &mut t, &none) {
                    Ok(v) => v,
                    Err(e) => {
                        ctx.raster.set_fills(true);
                        return Err(e);
                    }
                };
                let what = format!(
                    "{count} {} over {w}x{h}{how}",
                    if six { "hexagons" } else { "shapes" }
                );
                check("large", &d, &what);
                let n = count as usize;
                let ok = match want {
                    Want::Shader => {
                        gpu && stats.fills == n
                            && stats.coverage_paths == 0
                            && stats.upload_bytes < 100_000
                    }
                    Want::Both => {
                        gpu && (15..=17).contains(&stats.fills)
                            && stats.fills + stats.coverage_paths == n
                    }
                    Want::Cpu => !gpu,
                };
                if !ok {
                    much_on_gpu = Some(format!(
                        "large {what}: on GL: {gpu}, {} polygons filled by the shader, {} paths from coverage, {} bytes handed over",
                        stats.fills, stats.coverage_paths, stats.upload_bytes
                    ));
                }
                large.add(d, what, gpu, stats);
            }
        }
        ctx.raster.set_fills(true);
        lines.push(large.line("large"));

        // Sprites (ABI 1.1, SPEC-D.3.2). The shader takes the source pixel
        // the reference takes, by the same integers and with no float in
        // it: a list of opaque sprites on an opaque page is the
        // reference's bytes on this context, not only within the
        // tolerance. With translucent pixels and clips it is within it.
        // The check ran when the pipeline was built, with its 23 sprites,
        // and found them the reference's; until it has, sprites are the
        // software path's (granskning 0030:4).
        match ctx.raster.sprites() {
            Ok(n) if n >= 23 => {}
            Ok(n) => fill_failures.push(format!("the sprite check drew only {n} sprites")),
            Err(why) => {
                fill_failures.push(format!("the shader's sprites failed their check: {why}"))
            }
        }
        let (opaque, soft) = (sprite_sheet(false), sprite_sheet(true));
        let mut sprites = Class::default();
        let mut exact = Class::default();
        for case in 0..100 {
            let (w, h) = [(320u32, 200u32), (257, 129), (480, 300), (350, 220)][case % 4];
            let scale = [1.0f32, 1.5, 2.0, 1.25, 1.75][(case / 4) % 5];
            let plain = case % 2 == 0;
            let list = sprite_list(&mut g, w as f32 / scale, h as f32 / scale, plain);
            let mut r = Renderer::new(RasterPath::Fast);
            let sheet = if plain { &opaque } else { &soft };
            let (d, gpu, stats) = compare(ctx, &mut r, &list, w, h, scale, &mut t, sheet)?;
            let what = format!("case {case} {w}x{h}@{scale}");
            check("sprites", &d, &what);
            // On an opaque page with no clip, the page and most of the
            // sprites are instances; under clips few of them may be.
            if !gpu || (plain && stats.instances < 10) {
                fill_failures.push(format!(
                    "sprites {what}: {} instances, on GL: {gpu}",
                    stats.instances
                ));
            }
            if plain {
                if d.any != 0 {
                    fill_failures.push(format!(
                        "sprites {what}: {} pixels are not the reference's bytes, one at {:?} by {} levels",
                        d.any, d.max_at, d.max
                    ));
                }
                exact.add(d, what, gpu, stats);
            } else {
                sprites.add(d, what, gpu, stats);
            }
        }
        lines.push(exact.line("sprites ="));
        lines.push(sprites.line("sprites"));
        // The sprites alone, exactly: the check the pipeline runs when it
        // is built, with 600 generated sprites after its own twenty.
        let alone = ctx
            .raster
            .check_sprites(&ctx.gl, 600)
            .map_err(|e| format!("the sprite check: {e}"))?;
        // What the check at start costs a window that opens: the 23 fixed
        // sprites, drawn and read back.
        let started = std::time::Instant::now();
        let at_start = ctx
            .raster
            .verify_sprites(&ctx.gl, 0)
            .map_err(str::to_string);
        let took = started.elapsed();
        lines.push(format!(
            "sprite     {} sprites alone, {} pixels: {} not the reference's; the largest numerator {} ({:.2} x 2^31); the check at start takes {took:.1?} here",
            alone.polygons,
            alone.pixels,
            alone.differing,
            alone.largest,
            alone.largest as f64 / (1u64 << 31) as f64
        ));
        if at_start.is_err() {
            fill_failures.push(format!("the sprite check, run again: {at_start:?}"));
        }
        // The check goes where a signed division, or one in floats, goes
        // wrong: past 2^31, on strips as long as the largest canvas.
        if alone.largest <= 1 << 31 {
            fill_failures.push(format!(
                "the sprite check's largest numerator is {}, not past 2^31: its strips are too short on this context",
                alone.largest
            ));
        }
        if alone.differing != 0 || alone.polygons < 400 {
            fill_failures.push(format!(
                "the shader's sprites: {} of {} pixels of {} sprites are not the reference's{}",
                alone.differing,
                alone.pixels,
                alone.polygons,
                alone
                    .first
                    .map(|f| format!(", first {f}"))
                    .unwrap_or_default()
            ));
        }
        // Sprites the list lies about (SPEC-D.3.4): a source rectangle off
        // the sheet or empty, flags that mean nothing, an image that is
        // not there. Nothing is drawn for them and no instance is made of
        // them, so no texel is named, let alone fetched.
        {
            let list = |lies: bool| {
                let mut dl = DisplayList::new();
                dl.begin().unwrap();
                dl.rect(0.0, 0.0, 320.0, 200.0, 0.0, 0x1E2A_44FF).unwrap();
                dl.sprite(10.0, 10.0, 64.0, 48.0, 1, [0, 0, 64, 48], 0)
                    .unwrap();
                if lies {
                    for (k, (id, src, flags)) in [
                        (1u16, [0u16, 0, 65, 48], 0u8),
                        (1, [0, 0, 64, 49], 0),
                        (1, [1, 0, 64, 48], 1),
                        (1, [0, 1, 64, 48], 2),
                        (1, [64, 0, 1, 1], 0),
                        (1, [0, 0, 0, 48], 0),
                        (1, [0, 0, 64, 0], 3),
                        (1, [u16::MAX; 4], 0),
                        (1, [0, 0, 64, 48], 4),
                        (1, [0, 0, 64, 48], 0x83),
                        (2, [0, 0, 64, 48], 0),
                        (0, [0, 0, 1, 1], 0),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        dl.sprite(20.0 + k as f32 * 9.5, 70.0, 80.0, 60.0, id, src, flags)
                            .unwrap();
                    }
                    dl.sprite(f32::NAN, 0.0, 9.0, 9.0, 1, [0, 0, 64, 48], 0)
                        .unwrap();
                    dl.sprite(0.0, 0.0, f32::INFINITY, 9.0, 1, [0, 0, 64, 48], 0)
                        .unwrap();
                }
                dl.end().unwrap();
                dl.bytes().to_vec()
            };
            let mut r = Renderer::new(RasterPath::Fast);
            let honest = compare(ctx, &mut r, &list(false), 320, 200, 1.0, &mut t, &opaque)?;
            let before = ctx.raster.read_page(&ctx.gl).ok_or("no page")?;
            let mut r = Renderer::new(RasterPath::Fast);
            let lying = compare(ctx, &mut r, &list(true), 320, 200, 1.0, &mut t, &opaque)?;
            let after = ctx.raster.read_page(&ctx.gl).ok_or("no page")?;
            if honest.2.instances != 2
                || lying.2.instances != 2
                || !lying.1
                || lying.0.any != 0
                || before != after
            {
                fill_failures.push(format!(
                    "sprites the list lies about: {} instances with them and {} without, {} pixels off the reference, the same page: {}",
                    lying.2.instances,
                    honest.2.instances,
                    lying.0.any,
                    before == after
                ));
            }
        }
        // A sprite beyond the shader's integers: 2^24 logical pixels wide
        // at scale 4 is 2^30 sixteenths, the first span the shader's
        // unsigned 32 bits do not hold a numerator for. The frame is left
        // to the software path and is the reference's bytes; one sixteenth
        // of a logical pixel narrower, the shader draws it, the same.
        for (w, on_gl) in [(16_777_216.0f32, false), (16_777_215.0, true)] {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.rect(0.0, 0.0, 80.0, 50.0, 0.0, 0x1E2A_44FF).unwrap();
            dl.sprite(-8_000_000.0, 5.0, w, 30.0, 1, [0, 0, 64, 48], 1)
                .unwrap();
            dl.end().unwrap();
            let mut r = Renderer::new(RasterPath::Fast);
            let (d, gpu, _) = compare(ctx, &mut r, dl.bytes(), 320, 200, 4.0, &mut t, &opaque)?;
            if gpu != on_gl || d.any != 0 {
                fill_failures.push(format!(
                    "a sprite {w} wide at scale 4: on GL {gpu} (expected {on_gl}), {} pixels off the reference",
                    d.any
                ));
            }
        }
        // A context whose sprites fail the check (here: the check is told
        // to expect every pixel a level off): it says why, a frame with a
        // sprite is left to the software path and is the reference's
        // bytes, and checked again without the skew the shader draws them
        // again.
        {
            let failed = ctx
                .raster
                .verify_sprites(&ctx.gl, 1)
                .map_err(str::to_string);
            let said = matches!(&failed, Err(why) if why.contains("pixels differ, first"));
            let list = sprite_list(&mut g, 320.0, 200.0, true);
            let mut r = Renderer::new(RasterPath::Fast);
            let off = compare(ctx, &mut r, &list, 320, 200, 1.0, &mut t, &opaque);
            let still = ctx.raster.sprites().map(|_| ()).map_err(str::to_string);
            let again = ctx
                .raster
                .verify_sprites(&ctx.gl, 0)
                .map_err(str::to_string);
            let mut r = Renderer::new(RasterPath::Fast);
            let on = compare(ctx, &mut r, &list, 320, 200, 1.0, &mut t, &opaque);
            let (off, on) = (off?, on?);
            if !said
                || still != failed
                || off.1
                || off.0.any != 0
                || again.is_err()
                || ctx.raster.sprites().is_err()
                || !on.1
                || on.0.any != 0
            {
                fill_failures.push(format!(
                    "a failed sprite check: said {failed:?}, then {still:?}; the frame on GL: {}, {} pixels off; checked again {again:?}; then on GL: {}, {} pixels off",
                    off.1, off.0.any, on.1, on.0.any
                ));
            }
        }

        // Every reference page, frame by frame.
        let dir = root().join("target/wasm");
        let mut modules: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e} (run tools/build_modules.sh)", dir.display()))?
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "wasm"))
            .collect();
        modules.sort();
        let mut pages = Class::default();
        for module in &modules {
            let name = module.file_stem().unwrap().to_string_lossy().into_owned();
            let wasm = std::fs::read(module).map_err(|e| e.to_string())?;
            for (w, h, scale) in [(800u32, 600u32, 1.0f32), (480, 320, 2.0)] {
                let hash = vy_runtime::sha256(&wasm);
                let mut rt =
                    Runtime::load(&wasm, &hash, Options::default()).map_err(|e| e.to_string())?;
                rt.init(w, h, scale).map_err(|e| e.to_string())?;
                let (pw, ph) = (
                    (w as f32 * scale).round() as u32,
                    (h as f32 * scale).round() as u32,
                );
                let mut r = Renderer::new(RasterPath::Fast);
                let mut lists = vec![rt.frame().map_err(|e| e.to_string())?.to_vec()];
                for (ev, a, b, c, d) in script(w as f32, h as f32) {
                    let Ok(redraw) = rt.event(ev, a, b, c, d) else {
                        break;
                    };
                    if (redraw || rt.wants_frame()) && !rt.is_suspended() {
                        if let Ok(l) = rt.frame() {
                            lists.push(l.to_vec());
                        }
                    }
                }
                for (k, list) in lists.iter().enumerate() {
                    let (text, images) = rt.raster_parts();
                    let (d, gpu, stats) = compare(ctx, &mut r, list, pw, ph, scale, text, images)?;
                    let what = format!("{name} {w}x{h}@{scale} frame {k}");
                    check("pages", &d, &what);
                    pages.add(d, what, gpu, stats);
                }
            }
        }
        lines.push(pages.line("pages"));

        // What this context takes for a frame of `hopp` at each level of
        // its graphics, in release (granskning 0021:5): the page's own
        // line says what the page sends, this is what the window's path
        // does with it. The CPU part is the same on any card; the rest
        // is this context's (llvmpipe is no GPU). A report, never a
        // failure.
        if !cfg!(debug_assertions) {
            let wasm = std::fs::read(dir.join("hopp.wasm")).map_err(|e| e.to_string())?;
            let hash = vy_runtime::sha256(&wasm);
            for (w, h) in [(1280u32, 800u32), (1920, 1080)] {
                for level in 1..=5 {
                    let mut rt = Runtime::load(&wasm, &hash, Options::default())
                        .map_err(|e| e.to_string())?;
                    rt.init(w, h, 1.0).map_err(|e| e.to_string())?;
                    let mut list = rt.frame().map_err(|e| e.to_string())?.to_vec();
                    // The digit of the level, space to start, and a second
                    // of running away with a jump in it.
                    let digit = 29 + level;
                    for (ev, code) in [
                        (kind::KEY_DOWN, digit),
                        (kind::KEY_UP, digit),
                        (kind::KEY_DOWN, 44),
                        (kind::KEY_UP, 44),
                        (kind::KEY_DOWN, 82),
                    ] {
                        rt.event(ev, code, 0, 0, 0).map_err(|e| e.to_string())?;
                    }
                    for n in 0..60 {
                        if n == 38 {
                            rt.event(kind::KEY_DOWN, 44, 0, 0, 0)
                                .map_err(|e| e.to_string())?;
                        }
                        if rt.wants_frame() {
                            list = rt.frame().map_err(|e| e.to_string())?.to_vec();
                        }
                    }
                    let mut r = Renderer::new(RasterPath::Fast);
                    let (mut wall, mut prep) = (Vec::new(), Vec::new());
                    let mut stats = vy_render::gl::GlStats::default();
                    for i in 0..40 {
                        let (text, images) = rt.raster_parts();
                        let start = std::time::Instant::now();
                        r.render_gl(&ctx.gl, &mut ctx.raster, &list, w, h, 1.0, text, images)
                            .map_err(|e| e.to_string())?;
                        // SAFETY: the context is current on this thread.
                        unsafe { glow::HasContext::finish(&ctx.gl) };
                        if i >= 8 {
                            wall.push(start.elapsed());
                            stats = ctx.raster.stats();
                            prep.push(stats.prepare);
                        }
                    }
                    wall.sort();
                    prep.sort();
                    lines.push(format!(
                        "hopp level {level} {w}x{h}: {} instances; CPU before the GPU P50 {:?}; to glFinish P50 {:?}; {:.1} MB uploaded per frame; drawn by {}",
                        stats.instances,
                        prep[16],
                        wall[16],
                        stats.upload_bytes as f64 / 1e6,
                        if r.info().gpu { "GL" } else { "the CPU path" }
                    ));
                }
            }
        }
        failures.extend(budget);
        failures.extend(wide_on_cpu);
        failures.extend(much_on_gpu);
        failures.extend(fill_failures);

        // The window's composition (SPEC-9.6.1).
        lines.push(presents_the_page_inside_its_area(ctx, &mut failures)?);
        lines.push(composes_the_shell_window(ctx, &mut failures)?);
        lines.push(shows_no_page_for_a_refused_list(ctx, &mut failures)?);
        lines.push(draws_the_3d_layer(ctx, &mut failures)?);
        lines.push(draws_a_layer_cut_by_the_budget(ctx, &mut failures)?);
        lines.push(
            spec_11_3_3_the_gpu_draws_light_and_glass_within_the_tolerance(ctx, &mut failures)?,
        );
        lines.push(review_0084_the_gpu_draws_harder_lists_within_the_tolerance(
            ctx,
            &mut failures,
        )?);
        lines.push(gl_draws_a_bend_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_draws_sparks_and_a_trail_as_the_reference_does(
            ctx,
            &mut failures,
        )?);
        lines.push(gl_draws_a_toon_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_draws_a_focus_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_draws_a_rim_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_draws_an_air_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_draws_water_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_draws_many_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_draws_a_matter_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_cuts_holes_as_the_reference_does(ctx, &mut failures)?);
        lines.push(gl_mirrors_as_the_reference_does(ctx, &mut failures)?);
        lines.push(lets_go_of_the_layers_buffers(ctx, &mut failures)?);
        lines.push(says_the_gpu_drew_the_3d_layer(ctx, &mut failures)?);
        if let Err(e) = ctx.alive() {
            failures.push(format!("after all of it the context is reported lost: {e}"));
        }
        Ok(Outcome { lines, failures })
    }

    /// What the hidden window found.
    enum Found {
        /// No context: a skip, unless one is required.
        NoContext(String),
        /// A context, and an error while drawing on it: a failure.
        Broke(String),
        Ran(Outcome),
    }

    #[derive(Default)]
    struct App {
        window: Option<Window>,
        outcome: Option<Found>,
    }

    impl ApplicationHandler for App {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            if self.outcome.is_some() {
                return;
            }
            // Large enough for every window composited here.
            let attrs = WindowAttributes::default()
                .with_visible(false)
                .with_inner_size(winit::dpi::PhysicalSize::new(WINDOW.0, WINDOW.1))
                .with_title("vy gl test");
            self.outcome = Some(match vy_shell::gl::open(el, attrs) {
                Ok((window, mut ctx)) => {
                    let out = run(&mut ctx);
                    drop(ctx);
                    self.window = Some(window);
                    match out {
                        Ok(o) => Found::Ran(o),
                        Err(e) => Found::Broke(e),
                    }
                }
                Err(e) => Found::NoContext(format!("no GL context: {}", e.why)),
            });
            el.exit();
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    pub fn main() {
        let required = std::env::var_os("VY_GL_REQUIRED").is_some();
        let skip = |why: String| {
            if required {
                eprintln!("gl: VY_GL_REQUIRED is set and {why}");
                std::process::exit(1);
            }
            eprintln!("gl: skipped, {why}");
            std::process::exit(0);
        };
        // A plain `cargo test` filter that names other tests skips this one.
        let args: Vec<String> = std::env::args()
            .skip(1)
            .filter(|a| !a.starts_with('-'))
            .collect();
        if !args.is_empty()
            && !args
                .iter()
                .any(|a| "spec_11_3_2_gl_path".contains(a.as_str()))
        {
            return;
        }
        let el = match EventLoop::new() {
            Ok(el) => el,
            Err(e) => return skip(format!("no event loop: {e}")),
        };
        let mut app = App::default();
        if let Err(e) = el.run_app(&mut app) {
            return skip(format!("event loop: {e}"));
        }
        match app.outcome {
            None => skip("the event loop never resumed".into()),
            Some(Found::NoContext(why)) => skip(why),
            Some(Found::Broke(why)) => {
                println!("test spec_11_3_2_gl_path ... FAILED: {why}");
                std::process::exit(1);
            }
            Some(Found::Ran(out)) => {
                println!("test spec_11_3_2_gl_path ...");
                for l in &out.lines {
                    println!("  {l}");
                }
                if out.failures.is_empty() {
                    println!("test spec_11_3_2_gl_path ... ok");
                } else {
                    for f in &out.failures {
                        println!("  over the tolerance: {f}");
                    }
                    println!("test spec_11_3_2_gl_path ... FAILED");
                    std::process::exit(1);
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    imp::main();
}

/// macOS draws on the CPU path (docs/notes/m5-gpu.md): nothing to test.
#[cfg(target_os = "macos")]
fn main() {
    eprintln!("gl: skipped, macOS has no GL path");
}
