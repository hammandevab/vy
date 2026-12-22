//! The 2D lists the GL test (`crates/vy-shell/tests/gl.rs`) draws on the
//! GPU and with the reference: random pages, strokes, polygons, lists that
//! span the window, sprites, and the user's script of vy-cli's page test.
//! Kept here, beside the 3D cases, so that the window's crate stays under
//! SPEC-12.3.1's cap.

use vy_abi::{button, event as kind};
use vy_dl::{DisplayList, Fit, PathCmd};
use vy_render::{ImageCache, RgbaImage};

/// A deterministic generator (xorshift).
pub struct Gen(pub u64);

impl Gen {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    pub fn coord(&mut self, max: f32) -> f32 {
        let whole = self.below(max as u64 + 20) as f32 - 10.0;
        match self.below(4) {
            0 | 1 => whole,
            2 => whole + 0.5,
            _ => whole + self.below(1000) as f32 / 1000.0,
        }
    }
    pub fn length(&mut self, max: f32) -> f32 {
        match self.below(3) {
            0 => (1 + self.below(max as u64)) as f32,
            _ => self.below((max * 1000.0) as u64) as f32 / 1000.0 + 0.5,
        }
    }
    pub fn color(&mut self) -> u32 {
        let rgb = (self.next() as u32) & 0xFFFF_FF00;
        match self.below(10) {
            0..=5 => rgb | 0xFF,
            _ => rgb | (1 + self.below(254)) as u32,
        }
    }
}

/// A random page-like list: rectangles plain and rounded, nested plain and
/// rounded clips, text in three styles, images in three fits, paths.
pub fn random_list(g: &mut Gen, styles: &[u16; 3], w: f32, h: f32) -> Vec<u8> {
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
pub fn stroke_list(g: &mut Gen, w: f32, h: f32, stroke: f32) -> Vec<u8> {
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
pub fn polygon_list(g: &mut Gen, w: f32, h: f32) -> Vec<u8> {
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
                let mut angles: Vec<f32> = (0..n).map(|_| g.below(6283) as f32 / 1000.0).collect();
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
pub fn spanning_list(w: f32, h: f32, count: u32) -> Vec<u8> {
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
pub fn spanning_hexagons(w: f32, h: f32, count: u32) -> Vec<u8> {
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
pub fn picture() -> ImageCache {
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
pub fn sprite_sheet(soft: bool) -> ImageCache {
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
pub fn sprite_list(g: &mut Gen, w: f32, h: f32, plain: bool) -> Vec<u8> {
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

/// A list of `PICTURE`s (SPEC-L.34) from a 64 by 48 sheet, image 1, over a
/// page of `w` by `h`: in their own size, enlarged, shrunk, tinted, off the
/// edges and larger than the page, between clips and rectangles.
pub fn picture_list(g: &mut Gen, w: f32, h: f32) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.rect(0.0, 0.0, w, h, 0.0, 0x24_30_48_FF).unwrap();
    let mut depth = 0;
    for _ in 0..28 {
        match g.below(8) {
            0 if depth < 3 => {
                let (x, y) = (g.coord(w), g.coord(h));
                let radius = [0.0, 0.0, 9.0][g.below(3) as usize];
                dl.clip_push(x, y, g.length(w), g.length(h), radius)
                    .unwrap();
                depth += 1;
            }
            1 if depth > 0 => {
                dl.clip_pop().unwrap();
                depth -= 1;
            }
            2 => {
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
                    0 => (f32::from(sw), f32::from(sh)),
                    1 => (f32::from(sw) / 2.5, f32::from(sh) / 2.5),
                    2 => (g.length(w * 1.4), g.length(h * 1.4)),
                    _ => (g.length(w / 2.0), g.length(h / 2.0)),
                };
                let tint = match g.below(3) {
                    0 => g.color(),
                    1 => 0xFFFF_FF00 | g.below(256) as u32,
                    _ => u32::MAX,
                };
                dl.picture(x, y, dw, dh, 1, [sx, sy, sw, sh], tint).unwrap();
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
pub fn script(w: f32, h: f32) -> Vec<(i32, i32, i32, i32, i32)> {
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
