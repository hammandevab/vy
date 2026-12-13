//! Granskning 0084 (motor 2, ABI 1.6, SPEC bilaga I): the GPU path
//! against the reference for lists harder than the builder's GL case
//! (`spec_11_3_3_the_gpu_draws_motor_two_within_the_tolerance`, whose
//! relief is a smooth ramp 8 cm deep and whose colour is mild): images
//! whose height has edges like Arena's mortar and joints, Arena's own
//! values, the strongest values the calls allow, a box at the eye like a
//! weapon held in the hand, a floor seen far away, and a low table with
//! the view at full and at half scale (fynd 2). Each is drawn by
//! `Renderer::render_gl` and by `vy_render::render` and compared with
//! SPEC-11.3.3's tolerance: at most 0.5 % of the pixels more than 16 of
//! 255 off in some channel.
//!
//! An ordinary test on a hidden window: winit's event loop is made off the
//! main thread (`with_any_thread`), so it needs X11 or Wayland. Without a
//! GL context it passes with a line on stderr, unless `VY_GL_REQUIRED` is
//! set: `xvfb-run -a -s "-screen 0 1600x1200x24" env VY_GL_REQUIRED=1
//! cargo test -p vy-shell --features gl --test review_0084`. One event
//! loop a process: the ignored test (fynd 2) runs alone, with `--ignored`.
#![cfg(all(feature = "gl", target_os = "linux"))]

use vy_dl::{DisplayList, Grade, Look, Mesh, Relief, Scene, Shade};
use vy_render::{ImageCache, Model, RasterPath, Renderer, RgbaImage, TextEngine};
use vy_shell::gl::GlContext;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes, WindowId};

/// A case: what it is, its list and its images.
type Case = (&'static str, Vec<u8>, ImageCache);

/// SPEC-11.3.3's tolerance.
const LAYER_SHARE: f64 = 0.005;
/// See [`LAYER_SHARE`].
const LAYER_STEP: u8 = 16;

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// A hash of a texel, for the images' grain.
fn grain(x: u32, y: u32, k: u32) -> u32 {
    let mut v =
        x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ k.wrapping_mul(0xC2B2_AE3D);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    v
}

/// Bricks of 64 x 32 texels in mortar 4 texels wide, the height in the
/// alpha: 0 in the mortar, 255 on the brick, a texel of 128 between, and
/// some grain; as Arena's `brick.png` lays it out.
fn bricks() -> RgbaImage {
    let side = 256u32;
    let mut img = RgbaImage::new(side, side);
    for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % side, i as u32 / side);
        let row = y / 32;
        let xs = (x + if row % 2 == 0 { 0 } else { 32 }) % 64;
        let ys = y % 32;
        let edge = xs.min(63 - xs).min(ys).min(31 - ys);
        let g = (grain(x, y, 1) % 24) as u8;
        let (rgb, a) = match edge {
            0..=1 => ([150, 148, 140], 0u8),
            2 => ([160, 90, 70], 128),
            _ => ([170 - g, 70 + g / 2, 50], 220 + g),
        };
        p.copy_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
    }
    img
}

/// Cobbles: round stones of 16 texels with dark joints, the height in the
/// alpha a dome on each stone and 0 in the joints.
fn cobbles() -> RgbaImage {
    let side = 256u32;
    let mut img = RgbaImage::new(side, side);
    for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % side, i as u32 / side);
        let (cx, cy) = ((x % 16) as f32 - 7.5, (y % 16) as f32 - 7.5);
        let r = (cx * cx + cy * cy).sqrt() / 7.5;
        let h = (1.0 - r * r).max(0.0);
        let g = (grain(x / 16, y / 16, 2) % 50) as u8;
        let v = (60.0 + 120.0 * h) as u8 + g;
        p.copy_from_slice(&[v, v - g / 2, v - g, (h * 255.0) as u8]);
    }
    img
}

fn quad(c: [[f32; 3]; 4], n: [f32; 3], uv: [[f32; 2]; 4], rgb: [u8; 3]) -> Model {
    Model {
        positions: c.to_vec(),
        normals: vec![n; 4],
        uvs: uv.to_vec(),
        colors: vec![rgb; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
    }
}

/// A street: cobbles from the eye to 40 m, a brick wall across it at 12 m
/// and one along its left, a crate, and a box 0.1 x 0.1 x 0.4 m at the
/// eye's right, low, like a weapon held in the hand. `sun` the direction
/// to the sun; then `shade`, `grade` and the images' reliefs of `depth`.
fn street(
    sun: [f32; 3],
    shade: Shade,
    grade: Option<Grade>,
    depth: f32,
    scale: Option<f32>,
) -> (Vec<u8>, ImageCache) {
    let mut images = ImageCache::empty(2);
    assert!(images.set_decoded(1, bricks()));
    assert!(images.set_decoded(2, cobbles()));
    let models = [
        // 1: the cobbles, three metres an image.
        quad(
            [
                [-10.0, -1.0, 0.2],
                [10.0, -1.0, 0.2],
                [10.0, -1.0, 40.0],
                [-10.0, -1.0, 40.0],
            ],
            [0.0, 1.0, 0.0],
            [[-3.3, 0.0], [3.3, 0.0], [3.3, 13.3], [-3.3, 13.3]],
            [255; 3],
        ),
        // 2: the wall across.
        quad(
            [
                [-10.0, -1.0, 12.0],
                [10.0, -1.0, 12.0],
                [10.0, 5.0, 12.0],
                [-10.0, 5.0, 12.0],
            ],
            [0.0, 0.0, -1.0],
            [[0.0, 2.0], [6.7, 2.0], [6.7, 0.0], [0.0, 0.0]],
            [255; 3],
        ),
        // 3: the wall along the left.
        quad(
            [
                [-3.0, -1.0, 0.5],
                [-3.0, -1.0, 12.0],
                [-3.0, 3.0, 12.0],
                [-3.0, 3.0, 0.5],
            ],
            [1.0, 0.0, 0.0],
            [[0.0, 1.3], [3.8, 1.3], [3.8, 0.0], [0.0, 0.0]],
            [255; 3],
        ),
        // 4: the crate's front, top and left side.
        Model {
            positions: vec![
                [1.0, -1.0, 5.0],
                [2.0, -1.0, 5.0],
                [2.0, 0.0, 5.0],
                [1.0, 0.0, 5.0],
                [1.0, 0.0, 5.0],
                [2.0, 0.0, 5.0],
                [2.0, 0.0, 6.0],
                [1.0, 0.0, 6.0],
                [1.0, -1.0, 6.0],
                [1.0, -1.0, 5.0],
                [1.0, 0.0, 5.0],
                [1.0, 0.0, 6.0],
            ],
            normals: [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]]
                .iter()
                .flat_map(|n| [*n; 4])
                .collect(),
            uvs: [[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]].repeat(3),
            colors: vec![[200, 160, 110]; 12],
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11],
            len: 8 + 12 * 36 + 36,
        },
        // 5: the box at the eye: its front, top and left side.
        Model {
            positions: vec![
                [0.2, -0.3, 0.5],
                [0.3, -0.3, 0.5],
                [0.3, -0.2, 0.5],
                [0.2, -0.2, 0.5],
                [0.2, -0.2, 0.5],
                [0.3, -0.2, 0.5],
                [0.3, -0.2, 0.9],
                [0.2, -0.2, 0.9],
                [0.2, -0.3, 0.9],
                [0.2, -0.3, 0.5],
                [0.2, -0.2, 0.5],
                [0.2, -0.2, 0.9],
            ],
            normals: [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]]
                .iter()
                .flat_map(|n| [*n; 4])
                .collect(),
            uvs: vec![[0.0, 0.0]; 12],
            colors: vec![[60, 60, 64]; 12],
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11],
            len: 8 + 12 * 36 + 36,
        },
    ];
    for m in models {
        images.models.add(m).unwrap();
    }
    // 6: with a scale, a low table on the left of the street, 30 cm over
    // the cobbles: the floor under it is seen through the gap in front.
    if scale.is_some() {
        images
            .models
            .add(quad(
                [
                    [-2.5, -0.7, 3.0],
                    [-0.8, -0.7, 3.0],
                    [-0.8, -0.7, 6.0],
                    [-2.5, -0.7, 6.0],
                ],
                [0.0, 1.0, 0.0],
                [[0.0, 0.0]; 4],
                [170, 170, 170],
            ))
            .unwrap();
    }
    let mut scene = Scene {
        view: IDENTITY,
        focal: 320.0,
        centre: [320.0, 200.0],
        near: 0.1,
        far: 100.0,
        sun_dir: sun,
        sun: [1.6, 1.5, 1.3],
        sky: [0.35, 0.42, 0.55],
        ground: [0.2, 0.18, 0.15],
        fog: [0.6, 0.65, 0.7],
        fog_start: 20.0,
        fog_full: 60.0,
        fog_most: 0.4,
        shadow_centre: [0.0, 0.0, 8.0],
        shadow_radius: 14.0,
        shadow_reach: 30.0,
        clear: [0.5, 0.6, 0.75],
    };
    let mesh = |model: u32, image: u16, gloss: f32, flags: u8| Mesh {
        model,
        matrix: IDENTITY,
        image,
        tint: [1.0; 3],
        gloss,
        flags,
    };
    // The same eye at scale `k`: every depth `k` times, and the fog and
    // the clipping with them, so that the picture is the same (SPEC-D.7.1,
    // SPEC-D.7.6); the shadow map is in the world and does not change.
    if let Some(k) = scale {
        for (i, v) in scene.view.iter_mut().enumerate() {
            if i % 4 != 3 {
                *v *= k;
            }
        }
        scene.near *= k;
        scene.far *= k;
        scene.fog_start *= k;
        scene.fog_full *= k;
    }
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene).unwrap();
    let mut meshes = vec![
        (mesh(1, 2, 0.04, 4), 2, 4),
        (mesh(2, 1, 0.04, 6), 2, 4),
        (mesh(3, 1, 0.04, 6), 2, 4),
        (mesh(4, 0, 0.1, 6), 6, 12),
        (mesh(5, 0, 0.3, 4), 6, 12),
    ];
    if scale.is_some() {
        meshes.push((mesh(6, 0, 0.0, 6), 2, 4));
    }
    for (m, tris, verts) in meshes {
        dl.mesh(&m, tris, verts).unwrap();
    }
    dl.look(&Look {
        exposure: 1.0,
        bloom: 0.3,
        bloom_from: 1.0,
        haze: 0.3,
    })
    .unwrap();
    dl.shade(&shade).unwrap();
    if let Some(g) = grade {
        dl.grade(&g).unwrap();
    }
    for image in [1, 2] {
        dl.relief(&Relief { image, depth }).unwrap();
    }
    dl.end().unwrap();
    (dl.bytes().to_vec(), images)
}

/// The cases: what each is, its list and its images.
fn cases() -> Vec<Case> {
    let arena = Shade {
        ao_radius: 1.0,
        ao_strength: 1.0,
        soft: 2,
        sharp: 8,
        shafts: 0.7,
    };
    let arena_grade = Grade {
        saturation: 1.1,
        contrast: 1.08,
        warmth: 0.2,
        vignette: 0.22,
        sharpen: 0.35,
    };
    let strongest = Shade {
        ao_radius: 1.0,
        ao_strength: 1.0,
        soft: 4,
        sharp: 16,
        shafts: 4.0,
    };
    let strongest_grade = Grade {
        saturation: 2.0,
        contrast: 2.0,
        warmth: -1.0,
        vignette: 1.0,
        sharpen: 1.0,
    };
    let only_relief = Shade {
        ao_radius: 1.0,
        ao_strength: 0.0,
        soft: 0,
        sharp: 1,
        shafts: 0.0,
    };
    let ahead = [0.15, 0.25, 1.0];
    let behind = [0.4, 0.7, -0.5];
    let side = [1.0, 0.35, 0.2];
    let mut out = Vec::new();
    for (what, sun, shade, grade, depth) in [
        (
            "arena's values, the sun ahead",
            ahead,
            arena,
            Some(arena_grade),
            0.06,
        ),
        (
            "arena's values, the sun behind",
            behind,
            arena,
            Some(arena_grade),
            0.06,
        ),
        (
            "the strongest values",
            ahead,
            strongest,
            Some(strongest_grade),
            1.0,
        ),
        (
            "relief 1 m deep in light from the side",
            side,
            only_relief,
            None,
            1.0,
        ),
        (
            "relief 6 cm deep in light from the side",
            side,
            only_relief,
            None,
            0.06,
        ),
    ] {
        let (list, images) = street(sun, shade, grade, depth, None);
        out.push((what, list, images));
    }
    // The control of fynd 2: the street with a table, at full scale.
    let (list, images) = street(behind, arena, Some(arena_grade), 0.06, Some(1.0));
    out.push(("a table, the view at full scale", list, images));
    out
}

/// Fynd 2: the street with a table, the view at half scale and the shadow
/// in corners with half the radius: the same picture as at full scale
/// but for the shadow in corners. In the reference the floor's `N` is
/// (0, 0.5, 0), `A × N` is 0 and the points round a floor pixel lie along
/// `N`, where the table and the box at the eye hide some of them; on the
/// GPU `normalize` of the zero vector is undefined (not a number on Mesa),
/// and every point that is not a number is passed over. Measured with
/// Mesa llvmpipe: 0.627 % of the pixels more than 16 off, the worst 68;
/// at full scale 0.053 %.
fn half_scale() -> Vec<Case> {
    let shade = Shade {
        ao_radius: 0.5,
        ao_strength: 1.0,
        soft: 2,
        sharp: 8,
        shafts: 0.0,
    };
    let (list, images) = street([0.4, 0.7, -0.5], shade, None, 0.06, Some(0.5));
    vec![("a table, the view at half scale", list, images)]
}

/// Each case drawn on `ctx` and by the reference: a line each, and the
/// cases over the tolerance.
fn run(ctx: &mut GlContext, cases: Vec<Case>) -> Result<(Vec<String>, Vec<String>), String> {
    let (w, h) = (640u32, 400u32);
    let (mut lines, mut over) = (Vec::new(), Vec::new());
    for (what, list, images) in cases {
        let mut text = TextEngine::new();
        let want =
            vy_render::render(&list, w, h, 1.0, &mut text, &images).map_err(|e| e.to_string())?;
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
        if !r.info().gpu {
            return Err(format!(
                "{what}: drawn by the CPU ({:?})",
                ctx.raster.layer3d_failed()
            ));
        }
        if report != want.report {
            over.push(format!(
                "{what}: the report {report:?} is not the reference's {:?}",
                want.report
            ));
        }
        let mut worst = 0u8;
        let mut off = 0usize;
        for (a, b) in got
            .data
            .chunks_exact(4)
            .zip(want.image.data.chunks_exact(4))
        {
            let d = (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap();
            worst = worst.max(d);
            if d > LAYER_STEP {
                off += 1;
            }
        }
        let share = off as f64 / f64::from(w * h);
        let line = format!(
            "{what}: {:.3} % more than {LAYER_STEP} off, the worst {worst}",
            share * 100.0
        );
        if share > LAYER_SHARE {
            over.push(line.clone());
        }
        if let Some(dir) = std::env::var_os("VY_GL_DUMP") {
            let dir = std::path::PathBuf::from(dir);
            let name = what.replace([' ', ','], "-");
            std::fs::write(
                dir.join(format!("r84-{name}-gl.png")),
                got.encode_png().unwrap(),
            )
            .unwrap();
            std::fs::write(
                dir.join(format!("r84-{name}-ref.png")),
                want.image.encode_png().unwrap(),
            )
            .unwrap();
        }
        lines.push(line);
    }
    Ok((lines, over))
}

enum Found {
    NoContext(String),
    Broke(String),
    Ran(Vec<String>, Vec<String>),
}

struct App {
    cases: fn() -> Vec<Case>,
    window: Option<Window>,
    found: Option<Found>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.found.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_visible(false)
            .with_inner_size(winit::dpi::PhysicalSize::new(800, 600))
            .with_title("vy granskning 0084");
        self.found = Some(match vy_shell::gl::open(el, attrs) {
            Ok((window, mut ctx)) => {
                let out = run(&mut ctx, (self.cases)());
                drop(ctx);
                self.window = Some(window);
                match out {
                    Ok((lines, over)) => Found::Ran(lines, over),
                    Err(e) => Found::Broke(e),
                }
            }
            Err(e) => Found::NoContext(format!("no GL context: {}", e.why)),
        });
        el.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

/// The cases of `cases` on a hidden window: skipped without a GL context
/// unless `VY_GL_REQUIRED` is set; the lines, and the cases over the
/// tolerance. One event loop a process: run the tests here one at a time
/// (the ignored one with `--ignored`, alone).
fn on_a_window(cases: fn() -> Vec<Case>) -> Option<Vec<String>> {
    let required = std::env::var_os("VY_GL_REQUIRED").is_some();
    let skip = |why: String| {
        assert!(!required, "VY_GL_REQUIRED is set and {why}");
        eprintln!("review_0084: skipped, {why}");
        None
    };
    let mut builder = EventLoop::builder();
    winit::platform::x11::EventLoopBuilderExtX11::with_any_thread(&mut builder, true);
    winit::platform::wayland::EventLoopBuilderExtWayland::with_any_thread(&mut builder, true);
    let el = match builder.build() {
        Ok(el) => el,
        Err(e) => return skip(format!("no event loop: {e}")),
    };
    let mut app = App {
        cases,
        window: None,
        found: None,
    };
    if let Err(e) = el.run_app(&mut app) {
        return skip(format!("event loop: {e}"));
    }
    match app.found {
        None => skip("the event loop never resumed".into()),
        Some(Found::NoContext(why)) => skip(why),
        Some(Found::Broke(why)) => panic!("{why}"),
        Some(Found::Ran(lines, over)) => {
            for l in &lines {
                eprintln!("  {l}");
            }
            Some(over)
        }
    }
}

/// SPEC-11.3.3 for ABI 1.6 with images like Arena's, Arena's values, the
/// strongest values, a box at the eye and a floor seen far away, and a
/// table at full scale: all within the tolerance (measured with Mesa
/// llvmpipe: at most 0.107 % of the pixels more than 16 off).
///
/// After the fix of fynd 2 (the pass's normal normed, SPEC-I.3.1) the
/// view at half scale is among them: one event loop a process, so one
/// test draws them all.
#[test]
fn review_0084_the_gpu_draws_harder_lists_within_the_tolerance() {
    if let Some(over) = on_a_window(all_cases) {
        assert!(over.is_empty(), "over the tolerance: {over:#?}");
    }
}

/// Every case: the harder lists and the view at half scale.
fn all_cases() -> Vec<Case> {
    let mut all = cases();
    all.extend(half_scale());
    all
}

/// Fynd 2: the same street with its table, the view at half scale, is
/// drawn by the test above with the others.
#[test]
fn review_0084_the_gpu_and_the_reference_part_on_a_view_at_half_scale() {
    let names: Vec<&str> = all_cases().iter().map(|c| c.0).collect();
    for (name, _, _) in half_scale() {
        assert!(names.contains(&name), "{name}");
    }
}
