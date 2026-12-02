//! The foes and the hearts in 3D: Hopp's (`actors.rs` in `modules/hopp`)
//! made of rounded boxes in the same colours and sizes, each part a model
//! of its own, posed each frame as Hopp moves them.

use alloc::vec::Vec;
use libm::{atan2f, cosf, sinf};

use crate::course::{Foe, Mob};
use crate::look::Rgb;
use crate::models::{block, mesh_of, rgb, Mesh};
use crate::view::{swing, wave, V3};

const WALKER: Rgb = (0xEE, 0x6A, 0x4C);
const WALKER_DARK: Rgb = (0x8E, 0x32, 0x40);
const SPIKED: Rgb = (0x4C, 0x50, 0x86);
const SPIKED_DARK: Rgb = (0x2C, 0x2E, 0x56);
const SPIKE: Rgb = (0xF4, 0xF6, 0xFF);
const FLYER: Rgb = (0x8E, 0x6B, 0xE0);
const WING: Rgb = (0xE8, 0xDE, 0xFF);
const ANGRY: Rgb = (0xFF, 0xD2, 0x4A);
const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
const DARK: Rgb = (0x1B, 0x1B, 0x2F);
const HEART: Rgb = (0xFF, 0x4D, 0x6A);
const HEART_LIGHT: Rgb = (0xFF, 0xB0, 0xBE);

/// A part of a foe as it is planned: its shape, its gloss, and what moves
/// it. The model is made from the shape when the part is built
/// ([`Part::mesh`]), one part at a time, so that a frame that builds takes
/// as many as fit in its share of the budget.
#[derive(Clone, Copy)]
pub struct Part {
    pub shape: Shape,
    pub gloss: f32,
    pub moves: Moves,
}

/// What a part is made of.
#[derive(Clone, Copy)]
pub enum Shape {
    /// A rounded block: middle, half size, radius of its edges, colour and
    /// the step of its grid ([`block`]).
    Block([f64; 3], [f64; 3], f64, Rgb, f64),
    /// The spiked one's four spikes on a back at this height.
    Spikes(f64),
}

impl Part {
    /// The part's model.
    pub fn mesh(&self) -> Mesh {
        match self.shape {
            Shape::Block(centre, half, r, colour, step) => {
                block(centre, half, r, rgb(colour), step)
            }
            Shape::Spikes(top) => spikes(top),
        }
    }
}

/// How a part moves with the foe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moves {
    /// With the body: it rocks or bobs.
    Body,
    /// A foot on side -1 or 1: it steps.
    Foot(f32),
    /// A pupil: it looks the way the foe goes.
    Pupil(f32),
    /// A wing on side -1 or 1, from its root at x: it beats.
    Wing(f32, f32),
    /// Still.
    Still,
}

fn lighter(c: Rgb, k: f32) -> Rgb {
    let p = |v: u8| (f32::from(v) * k).clamp(0.0, 255.0) as u8;
    (p(c.0), p(c.1), p(c.2))
}

/// Two eyes and their pupils on the front of a foe, which is towards
/// `-z`: Hopp's `Eyes`.
fn eyes(out: &mut Vec<Part>, front: f64, y: f64, apart: f64, size: (f64, f64), white: Rgb) {
    let (w, h) = size;
    for side in [-1.0, 1.0] {
        let x = side * apart;
        out.push(Part {
            shape: Shape::Block([x, y, front - 0.01], [w, h, 0.012], 0.01, white, 0.1),
            gloss: 0.3,
            moves: Moves::Body,
        });
        let p = 0.45 * w;
        out.push(Part {
            shape: Shape::Block(
                [x, y, front - 0.026],
                [p, (h * 0.7).min(p * 1.4), 0.006],
                0.004,
                DARK,
                0.1,
            ),
            gloss: 0.6,
            moves: Moves::Pupil((w - p) as f32),
        });
    }
}

/// The parts of a foe of `kind`, in its own place: the middle of its feet
/// at the origin, its front towards `-z`. Planned, not built: cheap.
pub fn parts(kind: Foe) -> Vec<Part> {
    let mut out = Vec::new();
    match kind {
        Foe::Walker => {
            let (h, tall) = (0.34, 0.6);
            for side in [-1.0, 1.0] {
                out.push(Part {
                    shape: Shape::Block(
                        [side * 0.17, 0.065, -0.01],
                        [0.1, 0.065, 0.15],
                        0.035,
                        WALKER_DARK,
                        0.06,
                    ),
                    gloss: 0.2,
                    moves: Moves::Foot(side as f32),
                });
            }
            let (low, high) = (0.11, tall);
            let front = -0.8 * h;
            out.push(Part {
                shape: Shape::Block(
                    [0.0, (low + high) / 2.0, 0.0],
                    [0.9 * h, (high - low) / 2.0, 0.8 * h],
                    0.08,
                    WALKER,
                    0.06,
                ),
                gloss: 0.35,
                moves: Moves::Body,
            });
            out.push(Part {
                shape: Shape::Block(
                    [0.0, high + 0.04, 0.0],
                    [0.07, 0.04, 0.07],
                    0.025,
                    WALKER_DARK,
                    0.05,
                ),
                gloss: 0.2,
                moves: Moves::Body,
            });
            out.push(Part {
                shape: Shape::Block(
                    [0.0, low + 0.08, front - 0.004],
                    [0.2, 0.06, 0.008],
                    0.006,
                    lighter(WALKER, 1.18),
                    0.1,
                ),
                gloss: 0.2,
                moves: Moves::Body,
            });
            eyes(&mut out, front, low + 0.3, 0.13, (0.075, 0.085), WHITE);
        }
        Foe::Spike => {
            let (h, tall) = (0.38, 0.56);
            let top = tall - 0.2;
            let front = -0.8 * h;
            out.push(Part {
                shape: Shape::Block(
                    [0.0, top / 2.0, 0.0],
                    [0.92 * h, top / 2.0, 0.8 * h],
                    0.07,
                    SPIKED,
                    0.06,
                ),
                gloss: 0.4,
                moves: Moves::Still,
            });
            out.push(Part {
                shape: Shape::Block(
                    [0.0, 0.04, front - 0.004],
                    [0.92 * h, 0.04, 0.008],
                    0.006,
                    SPIKED_DARK,
                    0.1,
                ),
                gloss: 0.3,
                moves: Moves::Still,
            });
            out.push(Part {
                shape: Shape::Spikes(top),
                gloss: 0.7,
                moves: Moves::Still,
            });
            eyes(&mut out, front, 0.22, 0.15, (0.085, 0.04), ANGRY);
        }
        Foe::Flyer => {
            let (h, tall) = (0.38, 0.42);
            let (low, high) = (0.04, tall - 0.04);
            let mid = (low + high) / 2.0;
            out.push(Part {
                shape: Shape::Block(
                    [0.0, mid, 0.0],
                    [0.66 * h, (high - low) / 2.0, 0.6 * h],
                    0.08,
                    FLYER,
                    0.05,
                ),
                gloss: 0.45,
                moves: Moves::Body,
            });
            for side in [-1.0f64, 1.0] {
                let (root, tip) = (side * 0.62 * h, side * (h + 0.34));
                let half = (tip - root).abs() / 2.0;
                out.push(Part {
                    shape: Shape::Block(
                        [(root + tip) / 2.0, mid + 0.05, 0.01],
                        [half, 0.012, 0.15],
                        0.01,
                        WING,
                        0.08,
                    ),
                    gloss: 0.3,
                    moves: Moves::Wing(side as f32, root as f32),
                });
            }
            eyes(&mut out, -0.6 * h, low + 0.19, 0.11, (0.06, 0.07), WHITE);
        }
    }
    out
}

/// Four spikes on the spiked one's back: Hopp's `spike`, as pyramids.
fn spikes(top: f64) -> Mesh {
    let (mut p, mut n, mut c, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let colour = rgb(SPIKE);
    for (sx, sz) in [(-0.17, 0.13), (0.17, 0.13), (-0.17, -0.13), (0.17, -0.13)] {
        let (half, high) = (0.13, 0.44);
        let tip = [sx, top + high, sz];
        let corners = [
            [sx - half, top, sz - half],
            [sx + half, top, sz - half],
            [sx + half, top, sz + half],
            [sx - half, top, sz + half],
        ];
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [tip[0] - a[0], tip[1] - a[1], tip[2] - a[2]];
            let mut f = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            // Outwards: away from the spike's axis.
            let mid = [(a[0] + b[0]) / 2.0 - sx, 0.0, (a[2] + b[2]) / 2.0 - sz];
            if f[0] * mid[0] + f[2] * mid[2] < 0.0 {
                f = f.map(|x| -x);
            }
            let base = p.len() as u32;
            p.extend_from_slice(&[a, b, tip]);
            n.extend_from_slice(&[f, f, f]);
            c.extend_from_slice(&[colour; 3]);
            i.push([base, base + 1, base + 2]);
        }
    }
    mesh_of(p, n, c, i)
}

/// A heart to pick up: Hopp's shape, a little thick, red with a light
/// spot, its front towards `-z`.
pub fn heart() -> Mesh {
    const SHAPE: [(f64, f64); 12] = [
        (0.0, -0.95),
        (0.55, -0.42),
        (0.95, 0.08),
        (0.92, 0.55),
        (0.58, 0.86),
        (0.22, 0.78),
        (0.0, 0.5),
        (-0.22, 0.78),
        (-0.58, 0.86),
        (-0.92, 0.55),
        (-0.95, 0.08),
        (-0.55, -0.42),
    ];
    let (r, thick) = (0.3, 0.06);
    let colour = rgb(HEART);
    let (mut p, mut n, mut c, mut i) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // Front and back: a fan from the middle.
    for (z, nz) in [(-thick, -1.0), (thick, 1.0)] {
        let base = p.len() as u32;
        p.push([0.0, 0.05 * r, z]);
        n.push([0.0, 0.0, nz]);
        c.push(colour);
        for &(u, v) in &SHAPE {
            p.push([u * r, v * r, z]);
            n.push([0.0, 0.0, nz]);
            c.push(colour);
        }
        for k in 0..12u32 {
            i.push([base, base + 1 + k, base + 1 + (k + 1) % 12]);
        }
    }
    // The rim.
    for k in 0..12 {
        let (a, b) = (SHAPE[k], SHAPE[(k + 1) % 12]);
        let out = [b.1 - a.1, -(b.0 - a.0), 0.0];
        let base = p.len() as u32;
        for (u, v, z) in [
            (a.0, a.1, -thick),
            (b.0, b.1, -thick),
            (b.0, b.1, thick),
            (a.0, a.1, thick),
        ] {
            p.push([u * r, v * r, z]);
            n.push(out);
            c.push(colour);
        }
        i.push([base, base + 1, base + 2]);
        i.push([base, base + 2, base + 3]);
    }
    let mut m = mesh_of(p, n, c, i);
    m.parts.extend(
        block(
            [-0.13, 0.13, -thick - 0.006],
            [0.03, 0.03, 0.004],
            0.004,
            rgb(HEART_LIGHT),
            0.1,
        )
        .parts,
    );
    m
}

/// The matrix of part `k` of foe `i`, `mob`, at `clock_ms`: where it is
/// and how it moves, as Hopp's `actors::mob` moves it.
pub fn pose(mob: &Mob, parts: &[Moves], i: usize, k: usize, clock_ms: i32) -> [f32; 12] {
    let clock = clock_ms.wrapping_add(i as i32 * 211);
    let at: V3 = mob.place(clock_ms);
    let look = 0.8 * mob.heading(clock_ms);
    let moves = parts.get(k).copied().unwrap_or(Moves::Still);
    let t = |x: f32, y: f32, z: f32| {
        [
            1.0,
            0.0,
            0.0,
            at[0] + x,
            0.0,
            1.0,
            0.0,
            at[1] + y,
            0.0,
            0.0,
            1.0,
            at[2] + z,
        ]
    };
    let lift = match mob.kind {
        Foe::Walker => {
            let step = swing(clock, 440);
            0.03 * (1.0 - step * step)
        }
        Foe::Flyer => (wave(clock, 900) - 0.5) * 0.08,
        Foe::Spike => 0.0,
    };
    match moves {
        Moves::Still => t(0.0, 0.0, 0.0),
        Moves::Body => t(0.0, lift, 0.0),
        Moves::Pupil(room) => t(look * room, lift, 0.0),
        Moves::Foot(side) => {
            let step = swing(clock, 440);
            t(0.0, 0.07 * (side * step).max(0.0), 0.0)
        }
        Moves::Wing(side, root) => {
            // The tip goes up and down by `flap` over the wing's span:
            // a turn about the root, along z.
            let flap = swing(clock, 240) * 0.2;
            let span = 0.34 + 0.38 - 0.62 * 0.38;
            let a = side * atan2f(flap, span);
            let (c, s) = (cosf(a), sinf(a));
            // Rotate about (root, mid, 0): x' = root + c·(x - root) - s·(y - y0), …
            let y0 = 0.21 + 0.05;
            [
                c,
                -s,
                0.0,
                at[0] + root - c * root + s * y0,
                s,
                c,
                0.0,
                at[1] + lift + y0 - s * root - c * y0,
                0.0,
                0.0,
                1.0,
                at[2],
            ]
        }
    }
}
