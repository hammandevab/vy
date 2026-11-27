//! Vy example page `hopp` ("Hopp"): a small platform game in 3D.
//!
//! A little robot runs and jumps over islands in the sky, rides platforms
//! that move, is thrown up by a spring, takes coins and reaches a beacon.
//! What it shows beyond the other pages:
//!
//! - **A game loop on `dt_ms`.** While the game runs every frame asks for
//!   the next (SPEC-5.2.2); the world moves in fixed steps of 4 ms however
//!   long the frames are (`world.rs`), so the same keys in the same
//!   frames give the same run and the same display lists (SPEC-2.1.5). At rest
//!   (before the start, paused, at the beacon) the page asks for nothing
//!   (SPEC-6.2.2).
//! - **Held keys and pressed keys.** The arrows or WASD are polled with
//!   `key_down` each frame; the jump is the `KEY_DOWN` event, remembered
//!   for a moment so a press just before landing still jumps, and how
//!   long the key is held decides how high (SPEC-5.2.6).
//! - **A 3D world without a 3D API.** Boxes are projected from a camera
//!   that follows the figure, clipped at the near plane and drawn as
//!   filled `PATH`s (SPEC-C.1.2). There is no depth buffer: whole boxes
//!   are put in an order where the hidden come first (`view.rs`). That is
//!   exact for boxes along the axes that do not reach into each other and
//!   do not hide each other in a ring, which is the platforms. What is
//!   drawn with less care: a flag is drawn with its island, so the figure
//!   behind the pole is drawn over the flag; a coin whose box the
//!   figure's box reaches into comes before the figure, and the beacon
//!   after it; and the figure's own parts go by the depth of their
//!   middles, the head last.
//! - **Less when the host says so.** A `BUDGET` event drops the clouds,
//!   then the seams and the trim, so the next frames cost less
//!   (SPEC-5.3.3). They do not come back until the page is loaded again.
//!
//! Hidden (`VISIBILITY`, `vy_suspend`) the game pauses. The page asks for
//! no capability and saves nothing.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod view;
mod world;

use alloc::string::String;
use alloc::vec::Vec;
use view::{clip_near, Aabb, Camera, FAR, NEAR, V3};
use vy_sdk::event::{button, key};
use vy_sdk::key_down;
use vy_sdk::math::floor;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Palette, Response, Theme};
use world::{box_of, Kind, World, COINS, GOAL, SLABS};

const KEY_W: i32 = 0x1A;
const KEY_S: i32 = 0x16;
const KEY_D: i32 = 0x07;

const ID_MAIN: i32 = -10;
const ID_AGAIN: i32 = -11;
const ID_PAUSE: i32 = -12;

type Rgb = (u8, u8, u8);

const SKY: Rgb = (0x8F, 0xD3, 0xFF);
const SKY_LOW: Color = Color::rgb(0xB4, 0xE2, 0xFF);
const SKY_LOWEST: Color = Color::rgb(0xD3, 0xEE, 0xFF);
const CLOUD: Color = Color::rgba(0xFF, 0xFF, 0xFF, 0xD8);
const SHADOW: Color = Color::rgba(0x10, 0x16, 0x30, 0x48);
const CARD: Color = Color::rgba(0x10, 0x16, 0x30, 0xC4);
const BAR: Color = Color::rgba(0x10, 0x16, 0x30, 0x8C);
const PALETTE: Palette = Palette::DARK;

/// A platform's colours: top, the trim on the top, the side towards the
/// eye, the sides to the left and right.
struct Look {
    top: Rgb,
    trim: Rgb,
    front: Rgb,
    side: Rgb,
}

const GROUND: Look = Look {
    top: (0x6E, 0xD3, 0xA8),
    trim: (0x8A, 0xDF, 0xBB),
    front: (0x5B, 0x5F, 0x97),
    side: (0x47, 0x4A, 0x7A),
};
const MOVER: Look = Look {
    top: (0xFF, 0xB4, 0x54),
    trim: (0xFF, 0xC9, 0x80),
    front: (0xC7, 0x77, 0x2E),
    side: (0x9C, 0x5B, 0x22),
};
const SPRING: Look = Look {
    top: (0xFF, 0x6F, 0xA3),
    trim: (0xFF, 0xD1, 0xE1),
    front: (0xB8, 0x44, 0x6F),
    side: (0x8E, 0x30, 0x55),
};
const GOAL_LOOK: Look = Look {
    top: (0xC9, 0xB8, 0xFF),
    trim: (0xDD, 0xD1, 0xFF),
    front: (0x6E, 0x5B, 0xB8),
    side: (0x55, 0x45, 0x94),
};

const BODY: Rgb = (0x19, 0xA7, 0xA0);
const HEAD: Rgb = (0xFF, 0xF3, 0xD6);
const FOOT: Rgb = (0xF2, 0x6B, 0x3A);
const PACK: Rgb = (0xFF, 0xB4, 0x54);
const EYE: Color = Color::rgb(0x1B, 0x1B, 0x2F);
const GOLD: Rgb = (0xFF, 0xC9, 0x3C);
const GOLD_RIM: Rgb = (0xE0, 0xA1, 0x00);
const GOLD_LIGHT: Rgb = (0xFF, 0xE9, 0x9C);
const FLAG_ON: Rgb = (0xFF, 0x6F, 0xA3);
const FLAG_OFF: Rgb = (0xF4, 0xF6, 0xFF);
const POLE: Rgb = (0x3A, 0x3D, 0x66);
const PEDESTAL: Rgb = (0x6E, 0x5B, 0xB8);

/// Towards the light: up, to the left and towards the eye. Unit length.
const LIGHT: V3 = [-0.399_5, 0.799_0, -0.449_4];
const AMBIENT: f32 = 0.52;
const DIRECT: f32 = 0.48;
/// A face is stroked in its own colour this wide, so two faces that meet
/// do not show the sky through the seam.
const SEAM_W: f32 = 1.0;
/// Where the fog begins and how far it then takes to reach its most.
const FOG_FROM: f32 = 16.0;
const FOG_OVER: f32 = 46.0;
const FOG_MOST: f32 = 0.55;
/// The eye: this far behind and above what the camera looks at, which is
/// a little above and ahead of the figure. 9 back and 4.8 up is the tilt
/// of 8 in 15 that `view` has.
const EYE_BACK: f32 = 9.0;
const EYE_UP: f32 = 4.8;
const LOOK_UP: f32 = 1.0;
const LOOK_AHEAD: f32 = 1.2;

/// The corners of an octagon around the origin, radius one.
const OCTAGON: [(f32, f32); 8] = [
    (1.0, 0.0),
    (DIAGONAL, DIAGONAL),
    (0.0, 1.0),
    (-DIAGONAL, DIAGONAL),
    (-1.0, 0.0),
    (-DIAGONAL, -DIAGONAL),
    (0.0, -1.0),
    (DIAGONAL, -DIAGONAL),
];
const DIAGONAL: f32 = core::f32::consts::FRAC_1_SQRT_2;

/// The faces of a box: four corners each (bit 0 of a corner's number is
/// its side across, bit 1 up, bit 2 away) and the way the face looks.
const FACES: [([usize; 4], V3); 6] = [
    ([1, 3, 7, 5], [1.0, 0.0, 0.0]),
    ([0, 4, 6, 2], [-1.0, 0.0, 0.0]),
    ([2, 6, 7, 3], [0.0, 1.0, 0.0]),
    ([0, 1, 5, 4], [0.0, -1.0, 0.0]),
    ([4, 5, 7, 6], [0.0, 0.0, 1.0]),
    ([0, 2, 3, 1], [0.0, 0.0, -1.0]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Before the first start.
    Ready,
    Running,
    Paused,
    /// At the beacon.
    Won,
}

/// What is drawn as one whole, in the order `view::order` gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    Slab(usize),
    Coin(usize),
    Figure,
    Beacon,
}

struct Styles {
    title: StyleId,
    big: StyleId,
    read: StyleId,
    hint: StyleId,
}

struct Layout {
    window: Rect,
    /// The bar with the count, the time and the pause button.
    bar: Rect,
    pause: Rect,
    /// The card in the middle when the game is at rest.
    card: Rect,
    main: Rect,
    again: Rect,
    narrow: bool,
}

struct Page {
    window: Window,
    theme: Theme,
    s: Styles,
    world: World,
    phase: Phase,
    /// The last frame asked for the next: `dt_ms` is time to play.
    animating: bool,
    /// 2 everything, 1 without clouds, 0 also without seams and trim.
    detail: u8,
    main: Button,
    again: Button,
    pause: Button,
    things: Vec<Thing>,
    boxes: Vec<Aabb>,
    order: Vec<u16>,
}

fn cat(parts: &[&str]) -> String {
    let mut s = String::new();
    for part in parts {
        s.push_str(part);
    }
    s
}

fn number(n: u32) -> String {
    let mut s = String::new();
    vy_sdk::num::push_int(&mut s, i64::from(n));
    s
}

/// `ms` as minutes and seconds, `1:05`.
fn clock(ms: i32) -> String {
    let seconds = (ms.max(0) / 1000) as u32;
    let mut s = number(seconds / 60);
    s.push(':');
    if seconds % 60 < 10 {
        s.push('0');
    }
    s.push_str(&number(seconds % 60));
    s
}

/// `c` in light `shade`, 0 to 1.
fn lit(c: Rgb, shade: f32) -> Rgb {
    let part = |v: u8| (f32::from(v) * shade.clamp(0.0, 1.0)) as u8;
    (part(c.0), part(c.1), part(c.2))
}

/// `c` as it looks `depth` away: further off it fades into the sky.
fn fog(c: Rgb, depth: f32) -> Color {
    let t = ((depth - FOG_FROM) / FOG_OVER).clamp(0.0, 1.0) * FOG_MOST;
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t) as u8;
    Color::rgb(mix(c.0, SKY.0), mix(c.1, SKY.1), mix(c.2, SKY.2))
}

/// A wave from 0 up to 1 and back, once in `period` of `t`.
fn wave(t: i32, period: i32) -> f32 {
    let p = t.rem_euclid(period) as f32 / period as f32;
    if p < 0.5 {
        2.0 * p
    } else {
        2.0 - 2.0 * p
    }
}

/// What draws the world: the frame, the camera and how much detail.
struct Pen<'a> {
    f: &'a mut Frame,
    cam: Camera,
    detail: u8,
    /// The platform the figure's shadow falls on and how far down it is.
    under: Option<(usize, f32)>,
}

impl Pen<'_> {
    /// A flat face with four corners in the world: clipped at the near
    /// plane, filled, and stroked in its own colour when `seam`.
    fn quad(&mut self, corners: [V3; 4], color: Color, seam: bool) -> Result<(), VyError> {
        let eye = corners.map(|c| self.cam.to_eye(c));
        let mut seen = [[0.0f32; 3]; 6];
        let n = clip_near(&eye, &mut seen);
        if n < 3 {
            return Ok(());
        }
        let mut path = Path::new();
        for (i, e) in seen[..n].iter().enumerate() {
            let (x, y) = self.cam.to_window(*e);
            if i == 0 {
                path.move_to(x, y);
            } else {
                path.line_to(x, y);
            }
        }
        path.close();
        self.f.path(&path, color, 0.0)?;
        if seam && self.detail >= 1 {
            self.f.path(&path, color, SEAM_W)?;
        }
        Ok(())
    }

    /// A polygon given in the window.
    fn shape(&mut self, at: &[(f32, f32)], color: Color) -> Result<(), VyError> {
        let mut path = Path::new();
        path.move_to(at[0].0, at[0].1);
        for &(x, y) in &at[1..] {
            path.line_to(x, y);
        }
        path.close();
        self.f.path(&path, color, 0.0)
    }

    /// Where a point of the world is in the window and how far off, or
    /// nothing when it is too near or too far to draw.
    fn point(&self, p: V3) -> Option<(f32, f32, f32)> {
        let e = self.cam.to_eye(p);
        if e[2] < NEAR || e[2] > FAR {
            return None;
        }
        let (x, y) = self.cam.to_window(e);
        Some((x, y, e[2]))
    }

    /// A platform: the sides the eye is on the outside of, the top with
    /// its trim, the flag of a place to start again from, and the
    /// figure's shadow when it falls here.
    fn slab(&mut self, i: usize, b: &Aabb, world: &World) -> Result<(), VyError> {
        let look = match SLABS[i].kind {
            Kind::Ground => &GROUND,
            Kind::Mover => &MOVER,
            Kind::Spring => &SPRING,
            Kind::Goal => &GOAL_LOOK,
        };
        let eye = self.cam.eye;
        let ([x0, y0, z0], [x1, y1, z1]) = (b.min, b.max);
        let middle = [(x0 + x1) / 2.0, y1, (z0 + z1) / 2.0];
        let depth = self.cam.to_eye(middle)[2];
        if eye[2] > z1 {
            let far = [[x1, y0, z1], [x0, y0, z1], [x0, y1, z1], [x1, y1, z1]];
            self.quad(far, fog(look.front, depth), true)?;
        }
        if eye[0] < x0 {
            let left = [[x0, y0, z1], [x0, y0, z0], [x0, y1, z0], [x0, y1, z1]];
            self.quad(left, fog(look.side, depth), true)?;
        }
        if eye[0] > x1 {
            let right = [[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]];
            self.quad(right, fog(look.side, depth), true)?;
        }
        if eye[2] < z0 {
            let near = [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]];
            self.quad(near, fog(look.front, depth), true)?;
        }
        if eye[1] < y0 {
            let under = [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]];
            self.quad(under, fog(lit(look.side, 0.7), depth), true)?;
        }
        if eye[1] <= y1 {
            return Ok(());
        }
        let top = |inset: f32, lift: f32| {
            [
                [x0 + inset, y1 + lift, z0 + inset],
                [x1 - inset, y1 + lift, z0 + inset],
                [x1 - inset, y1 + lift, z1 - inset],
                [x0 + inset, y1 + lift, z1 - inset],
            ]
        };
        self.quad(top(0.0, 0.0), fog(look.top, depth), true)?;
        if self.detail >= 2 {
            self.quad(top(0.18, 0.0), fog(look.trim, depth), false)?;
            if SLABS[i].kind == Kind::Spring {
                self.quad(top(0.42, 0.0), fog(look.top, depth), false)?;
            }
        }
        if SLABS[i].check {
            self.flag(
                [x0 + 0.5, y1, z1 - 0.5],
                world.check as usize == i,
                world.clock_ms,
            )?;
        }
        if let Some((under, down)) = self.under {
            if under == i {
                self.shadow(world.pos, b, down)?;
            }
        }
        Ok(())
    }

    /// The figure's shadow on the top of `b`, `down` below its feet:
    /// smaller the higher it is, and never past the platform's edge.
    fn shadow(&mut self, pos: V3, b: &Aabb, down: f32) -> Result<(), VyError> {
        let r = 0.34 * (1.0 - (down / 7.0).clamp(0.0, 0.65));
        let mut at = [(0.0f32, 0.0f32); 8];
        for (slot, (ox, oz)) in at.iter_mut().zip(OCTAGON) {
            let p = [
                (pos[0] + ox * r).clamp(b.min[0], b.max[0]),
                b.max[1],
                (pos[2] + oz * r).clamp(b.min[2], b.max[2]),
            ];
            let Some((x, y, _)) = self.point(p) else {
                return Ok(());
            };
            *slot = (x, y);
        }
        self.shape(&at, SHADOW)
    }

    /// A flag on a pole standing at `foot`; `on` when it marks the place
    /// to start again from.
    fn flag(&mut self, foot: V3, on: bool, clock_ms: i32) -> Result<(), VyError> {
        let top = [foot[0], foot[1] + 1.15, foot[2]];
        let (Some(a), Some(b)) = (self.point(foot), self.point(top)) else {
            return Ok(());
        };
        let mut pole = Path::new();
        pole.move_to(a.0, a.1).line_to(b.0, b.1);
        self.f.path(&pole, fog(POLE, a.2), 2.0)?;
        let flutter = (wave(clock_ms, 900) - 0.5) * 0.08;
        let tip = [foot[0] + 0.5, foot[1] + 0.95 + flutter, foot[2]];
        let low = [foot[0], foot[1] + 0.75, foot[2]];
        let (Some(t), Some(l)) = (self.point(tip), self.point(low)) else {
            return Ok(());
        };
        let color = if on { FLAG_ON } else { FLAG_OFF };
        self.shape(&[(b.0, b.1), (t.0, t.1), (l.0, l.1)], fog(color, a.2))
    }

    /// A coin: a disc that turns, seen as an octagon that narrows and
    /// widens, a little up and down.
    fn coin(&mut self, i: usize, clock_ms: i32) -> Result<(), VyError> {
        let turn = clock_ms + i as i32 * 137;
        let c = COINS[i];
        let bob = (wave(turn, 1600) - 0.5) * 0.16;
        let Some((x, y, depth)) = self.point([c[0], c[1] + bob, c[2]]) else {
            return Ok(());
        };
        let r = 0.27 * self.cam.focal / depth;
        let wide = 0.14 + 0.86 * wave(turn, 1100);
        let ring =
            |scale: f32| OCTAGON.map(|(ox, oy)| (x + ox * r * wide * scale, y + oy * r * scale));
        self.shape(&ring(1.0), fog(GOLD_RIM, depth))?;
        self.shape(&ring(0.74), fog(GOLD, depth))?;
        if self.detail >= 2 {
            self.shape(&ring(0.36), fog(GOLD_LIGHT, depth))?;
        }
        Ok(())
    }

    /// A box standing at `base`, turned to face (`face.0`, `face.1`): its
    /// middle and half its sizes are given in its own space, x to its
    /// right, z the way it faces. Faces turned away from the eye are left
    /// out and the others lit by where they look. True when the face it
    /// looks out of (its +z) is seen.
    fn part(
        &mut self,
        base: V3,
        face: (f32, f32),
        middle: V3,
        half: V3,
        tint: Rgb,
    ) -> Result<bool, VyError> {
        let (fx, fz) = face;
        let turn = |l: V3| [l[0] * fz + l[2] * fx, l[1], l[2] * fz - l[0] * fx];
        let mut corners = [[0.0f32; 3]; 8];
        for (n, corner) in corners.iter_mut().enumerate() {
            let sign = |bit: usize| if n >> bit & 1 == 1 { 1.0 } else { -1.0 };
            let local = [
                middle[0] + sign(0) * half[0],
                middle[1] + sign(1) * half[1],
                middle[2] + sign(2) * half[2],
            ];
            let w = turn(local);
            *corner = [base[0] + w[0], base[1] + w[1], base[2] + w[2]];
        }
        let eye = self.cam.eye;
        let mut front = false;
        for (n, (around, normal)) in FACES.iter().enumerate() {
            let out = turn(*normal);
            let c = corners[around[0]];
            let to = [c[0] - eye[0], c[1] - eye[1], c[2] - eye[2]];
            if out[0] * to[0] + out[1] * to[1] + out[2] * to[2] >= 0.0 {
                continue;
            }
            front |= n == 4;
            let light = out[0] * LIGHT[0] + out[1] * LIGHT[1] + out[2] * LIGHT[2];
            let depth = self.cam.to_eye(c)[2];
            let color = fog(lit(tint, AMBIENT + DIRECT * light.max(0.0)), depth);
            self.quad(around.map(|k| corners[k]), color, true)?;
        }
        Ok(front)
    }

    /// The figure: two feet, a body, a head with eyes and an antenna.
    fn figure(&mut self, world: &World) -> Result<(), VyError> {
        let base = world.pos;
        let face = world.face;
        let tall = world.squash;
        let wide = 1.0 + (1.0 - tall) * 0.5;
        // The feet swing while it runs and are tucked in while it is in
        // the air.
        let (swing, lift) = if world.ground.is_some() {
            let speed2 = world.vel[0] * world.vel[0] + world.vel[2] * world.vel[2];
            let stride = if speed2 > 0.25 {
                (wave((world.stride * 1000.0) as i32, 1000) - 0.5) * 0.36
            } else {
                0.0
            };
            (stride, 0.0)
        } else {
            (-0.06, 0.07)
        };
        let foot = [0.085 * wide, 0.07, 0.13];
        let feet = [
            ([-0.13 * wide, 0.07 + lift, swing], foot),
            ([0.13 * wide, 0.07 + lift, -swing], foot),
        ];
        let body = (
            [0.0, 0.14 + 0.19 * tall, 0.0],
            [0.24 * wide, 0.19 * tall, 0.2 * wide],
        );
        // What it carries on its back shows which way it faces when it is
        // seen from behind, which is most of the time.
        let pack = (
            [0.0, 0.14 + 0.22 * tall, -0.2 * wide - 0.06],
            [0.15 * wide, 0.13 * tall, 0.06],
        );
        // The parts that can cover each other: the furthest first.
        let mut low = [(feet[0], FOOT), (feet[1], FOOT), (body, BODY), (pack, PACK)];
        let depth = |m: V3| {
            let w = [
                base[0] + m[0] * face.1 + m[2] * face.0,
                base[1] + m[1],
                base[2] + m[2] * face.1 - m[0] * face.0,
            ];
            self.cam.to_eye(w)[2]
        };
        let mut keys = low.map(|((m, _), _)| depth(m));
        for a in 0..low.len() {
            for b in a + 1..low.len() {
                if keys[b] > keys[a] {
                    keys.swap(a, b);
                    low.swap(a, b);
                }
            }
        }
        for ((middle, half), tint) in low {
            self.part(base, face, middle, half, tint)?;
        }
        let head_y = 0.14 + 0.38 * tall + 0.18;
        let head = [0.21 * wide, 0.18, 0.2 * wide];
        let seen = self.part(base, face, [0.0, head_y, 0.0], head, HEAD)?;
        let turn = |l: V3| {
            [
                base[0] + l[0] * face.1 + l[2] * face.0,
                base[1] + l[1],
                base[2] + l[2] * face.1 - l[0] * face.0,
            ]
        };
        if seen {
            for side in [-1.0f32, 1.0] {
                let (x, z) = (side * 0.09 * wide, head[2] + 0.004);
                let eye = [
                    turn([x - 0.035, head_y - 0.03, z]),
                    turn([x + 0.035, head_y - 0.03, z]),
                    turn([x + 0.035, head_y + 0.09, z]),
                    turn([x - 0.035, head_y + 0.09, z]),
                ];
                self.quad(eye, EYE, false)?;
            }
        }
        let root = turn([0.0, head_y + head[1], 0.0]);
        let tip = turn([0.0, head_y + head[1] + 0.2, -0.05]);
        if let (Some(a), Some(b)) = (self.point(root), self.point(tip)) {
            let mut stalk = Path::new();
            stalk.move_to(a.0, a.1).line_to(b.0, b.1);
            self.f.path(&stalk, EYE, 2.0)?;
            let r = 0.055 * self.cam.focal / b.2;
            let knob = [
                (b.0, b.1 - r),
                (b.0 + r, b.1),
                (b.0, b.1 + r),
                (b.0 - r, b.1),
            ];
            self.shape(&knob, fog(GOLD, b.2))?;
        }
        Ok(())
    }

    /// The beacon on the last island: a pedestal and a gem that turns
    /// above it.
    fn beacon(&mut self, world: &World) -> Result<(), VyError> {
        let g = &SLABS[GOAL];
        let base = [g.x, g.top, g.z];
        self.part(base, (0.0, 1.0), [0.0, 0.2, 0.0], [0.4, 0.2, 0.4], PEDESTAL)?;
        let bob = (wave(world.clock_ms, 2200) - 0.5) * 0.24;
        let Some((x, y, depth)) = self.point([g.x, g.top + 1.45 + bob, g.z]) else {
            return Ok(());
        };
        let r = 0.36 * self.cam.focal / depth;
        let wide = 0.3 + 0.7 * wave(world.clock_ms, 1400);
        let gem = |s: f32| {
            [
                (x, y - 1.35 * r * s),
                (x + r * wide * s, y),
                (x, y + 1.35 * r * s),
                (x - r * wide * s, y),
            ]
        };
        self.shape(&gem(1.0), fog(GOLD, depth))?;
        self.shape(&gem(0.5), fog(GOLD_LIGHT, depth))
    }
}

impl Page {
    fn layout(&self) -> Layout {
        let (w, h) = (self.window.width, self.window.height);
        let narrow = w < 560.0;
        let bar = Rect::new(12.0, 12.0, w - 24.0, 40.0);
        let pause = Rect::new(bar.x + bar.w - 92.0, bar.y + 4.0, 88.0, 32.0);
        let card_w = (w - 32.0).min(440.0);
        let card_h = if narrow { 236.0 } else { 204.0 };
        // Under the bar, so the figure in the middle of the window is seen.
        let card = Rect::new((w - card_w) / 2.0, bar.y + bar.h + 16.0, card_w, card_h);
        let button_w = ((card_w - 60.0) / 2.0).min(170.0);
        let row = card.y + card.h - 56.0;
        let two = self.phase == Phase::Paused;
        let (main, again) = if two {
            (
                Rect::new(card.x + card.w / 2.0 - button_w - 6.0, row, button_w, 36.0),
                Rect::new(card.x + card.w / 2.0 + 6.0, row, button_w, 36.0),
            )
        } else {
            (
                Rect::new(card.x + (card.w - button_w) / 2.0, row, button_w, 36.0),
                Rect::new(0.0, 0.0, 0.0, 0.0),
            )
        };
        Layout {
            window: Rect::new(0.0, 0.0, w, h),
            bar,
            pause,
            card,
            main,
            again,
            narrow,
        }
    }

    fn camera(&self) -> Camera {
        let (w, h) = (self.window.width, self.window.height);
        let c = self.world.cam;
        Camera {
            eye: [c[0], c[1] + LOOK_UP + EYE_UP, c[2] + LOOK_AHEAD - EYE_BACK],
            focal: 1.07 * h.min(w * 0.85),
            centre: (w / 2.0, h * 0.52),
        }
    }

    /// The keys held, as the world wants them.
    fn held() -> world::Input {
        let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
        world::Input {
            x: axis(
                key_down(key::RIGHT) || key_down(KEY_D),
                key_down(key::LEFT) || key_down(key::A),
            ),
            z: axis(
                key_down(key::UP) || key_down(KEY_W),
                key_down(key::DOWN) || key_down(KEY_S),
            ),
            hold: key_down(key::SPACE),
        }
    }

    fn start(&mut self) {
        if self.phase == Phase::Won {
            self.world = World::new();
        }
        self.phase = Phase::Running;
    }

    fn restart(&mut self) {
        self.world = World::new();
        self.phase = Phase::Running;
    }

    fn pause(&mut self) -> bool {
        let was = self.phase == Phase::Running;
        if was {
            self.phase = Phase::Paused;
            self.animating = false;
            self.world.forget_jump();
        }
        was
    }

    fn sky(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        let (w, h) = (l.window.w, l.window.h);
        f.rect(l.window, 0.0, Color::rgb(SKY.0, SKY.1, SKY.2))?;
        f.rect(Rect::new(0.0, h * 0.5, w, h * 0.5), 0.0, SKY_LOW)?;
        f.rect(Rect::new(0.0, h * 0.76, w, h * 0.24), 0.0, SKY_LOWEST)?;
        if self.detail < 2 {
            return Ok(());
        }
        // Clouds: they stand still in the sky, so they drift across the
        // window as the camera moves, the nearer ones more.
        const CLOUDS: [(f32, f32, f32, f32); 5] = [
            (0.08, 0.16, 150.0, 1.0),
            (0.42, 0.09, 110.0, 0.6),
            (0.70, 0.22, 170.0, 1.3),
            (0.93, 0.13, 120.0, 0.8),
            (0.27, 0.30, 96.0, 0.5),
        ];
        let span = w + 240.0;
        for (x, y, size, near) in CLOUDS {
            let drift = (self.world.cam[0] * 14.0 + self.world.cam[2] * 3.0) * near;
            let along = x * span - drift;
            let left = along - span * floor(along / span) - 200.0;
            let top = y * h + self.world.cam[1] * 6.0 * near;
            f.rect(Rect::new(left, top, size, size * 0.3), size * 0.15, CLOUD)?;
            let puff = Rect::new(
                left + size * 0.22,
                top - size * 0.14,
                size * 0.5,
                size * 0.34,
            );
            f.rect(puff, size * 0.17, CLOUD)?;
        }
        Ok(())
    }

    /// The world: every thing the eye can see, the hidden first.
    fn scene(&mut self, f: &mut Frame) -> Result<(), VyError> {
        let cam = self.camera();
        let world = &self.world;
        let (w, h) = (self.window.width, self.window.height);
        self.things.clear();
        self.boxes.clear();
        // Seen: some corner of the box is in front of the eye, not all of
        // them too far, and the box is not wholly off one side of the
        // window.
        let seen = |b: &Aabb| {
            let (mut near, mut far) = (f32::MAX, f32::MIN);
            let (mut left, mut right, mut over, mut under) = (true, true, true, true);
            for n in 0..8 {
                let pick = |k: usize| if n >> k & 1 == 1 { b.max[k] } else { b.min[k] };
                let e = cam.to_eye([pick(0), pick(1), pick(2)]);
                near = near.min(e[2]);
                far = far.max(e[2]);
                if e[2] >= NEAR {
                    let (x, y) = cam.to_window(e);
                    left &= x < 0.0;
                    right &= x > w;
                    over &= y < 0.0;
                    under &= y > h;
                } else {
                    (left, right, over, under) = (false, false, false, false);
                }
            }
            far >= NEAR && near <= FAR && !(left || right || over || under)
        };
        for i in 0..SLABS.len() {
            let b = box_of(i, world.clock_ms);
            if seen(&b) {
                self.things.push(Thing::Slab(i));
                self.boxes.push(b);
            }
        }
        for (i, c) in COINS.iter().enumerate() {
            let b = Aabb {
                min: [c[0] - 0.3, c[1] - 0.4, c[2] - 0.1],
                max: [c[0] + 0.3, c[1] + 0.4, c[2] + 0.1],
            };
            if world.taken >> i & 1 == 0 && seen(&b) {
                self.things.push(Thing::Coin(i));
                self.boxes.push(b);
            }
        }
        let mut body = world.body();
        body.max[1] += 0.3;
        self.things.push(Thing::Figure);
        self.boxes.push(body);
        let g = &SLABS[GOAL];
        let beacon = Aabb {
            min: [g.x - 0.45, g.top, g.z - 0.45],
            max: [g.x + 0.45, g.top + 2.2, g.z + 0.45],
        };
        if seen(&beacon) {
            self.things.push(Thing::Beacon);
            self.boxes.push(beacon);
        }
        view::order(&self.boxes, cam.eye, &mut self.order);
        let mut pen = Pen {
            f,
            cam,
            detail: self.detail,
            under: world.under(),
        };
        for &n in &self.order {
            let n = usize::from(n);
            match self.things[n] {
                Thing::Slab(i) => pen.slab(i, &self.boxes[n], world)?,
                Thing::Coin(i) => pen.coin(i, world.clock_ms)?,
                Thing::Figure => pen.figure(world)?,
                Thing::Beacon => pen.beacon(world)?,
            }
        }
        Ok(())
    }

    /// What the game says about itself in words.
    fn status(&self) -> String {
        cat(&[
            "Mynt ",
            &number(self.world.coins()),
            " av ",
            &number(COINS.len() as u32),
            " · Tid ",
            &clock(self.world.clock_ms),
            " · Fall ",
            &number(self.world.falls),
        ])
    }

    fn hud(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        f.rect(l.bar, 10.0, BAR)?;
        let title = f.text(l.bar.x + 14.0, l.bar.y + 8.0, 0.0, self.s.title, "Hopp")?;
        let at = Rect::new(l.bar.x + 14.0, l.bar.y + 8.0, title.w, title.h);
        f.sem.node(Role::Heading, at, "Hopp")?;
        // A narrow window has room for the count and the time; the node
        // says all of it either way.
        let status = self.status();
        let short = cat(&[
            &number(self.world.coins()),
            "/",
            &number(COINS.len() as u32),
            " · ",
            &clock(self.world.clock_ms),
        ]);
        let shown = if l.narrow { &short } else { &status };
        let x = at.x + at.w + 16.0;
        let size = f.text(x, l.bar.y + 11.0, 0.0, self.s.read, shown)?;
        f.sem.node(
            Role::Text,
            Rect::new(x, l.bar.y + 11.0, size.w, size.h),
            &status,
        )?;
        if self.phase == Phase::Running {
            self.pause.draw(f, l.pause, &self.theme, "Paus")?;
        }
        Ok(())
    }

    /// The card over the scene when the game is at rest.
    fn card(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        let (heading, lines, main): (&str, [String; 2], &str) = match self.phase {
            Phase::Running => return Ok(()),
            Phase::Ready => (
                "Hopp",
                [
                    String::from("Spring med piltangenterna eller WASD."),
                    String::from("Hoppa med mellanslag; håll in för ett högre hopp."),
                ],
                "Börja",
            ),
            Phase::Paused => (
                "Paus",
                [self.status(), String::from("Esc eller Enter fortsätter.")],
                "Fortsätt",
            ),
            Phase::Won => (
                "Framme!",
                [self.status(), String::from("Enter spelar en gång till.")],
                "Spela igen",
            ),
        };
        let c = l.card;
        f.rect(c, 14.0, CARD)?;
        let line = Rect::new(c.x, c.y + 18.0, c.w, 36.0);
        f.text_centred(line, self.s.big, heading)?;
        f.sem.node(Role::Heading, line, heading)?;
        let mut y = c.y + 66.0;
        for text in &lines {
            let size = f.text(c.x + 20.0, y, c.w - 40.0, self.s.hint, text)?;
            f.sem.node(
                Role::Text,
                Rect::new(c.x + 20.0, y, c.w - 40.0, size.h),
                text,
            )?;
            y += size.h + 4.0;
        }
        self.main.draw(f, l.main, &self.theme, main)?;
        if self.phase == Phase::Paused {
            self.again.draw(f, l.again, &self.theme, "Börja om")?;
        }
        Ok(())
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let theme = Theme::custom(PALETTE, Font::Sans, 15.0)?;
        Ok(Self {
            window,
            theme,
            s: Styles {
                title: text_style(Font::Sans, 17.0, 700, Color::rgb(0xFF, 0xFF, 0xFF))?,
                big: text_style(Font::Sans, 26.0, 700, Color::rgb(0xFF, 0xFF, 0xFF))?,
                read: text_style(Font::Sans, 14.0, 500, Color::rgb(0xEA, 0xEE, 0xFF))?,
                hint: text_style(Font::Sans, 14.0, 400, Color::rgb(0xD5, 0xDB, 0xF5))?,
            },
            world: World::new(),
            phase: Phase::Ready,
            animating: false,
            detail: 2,
            main: Button::new(ID_MAIN),
            again: Button::secondary(ID_AGAIN),
            pause: Button::secondary(ID_PAUSE),
            things: Vec::new(),
            boxes: Vec::new(),
            order: Vec::new(),
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        // `dt_ms` is time to play only when the last frame asked for this
        // one; after a rest it is the time the page stood still.
        let running = self.phase == Phase::Running;
        let ran = core::mem::replace(&mut self.animating, running);
        if running {
            if ran {
                self.world.advance(dt_ms, Self::held());
            }
            if self.world.won {
                self.phase = Phase::Won;
                self.animating = false;
            } else {
                request_frame();
            }
        }
        let l = self.layout();
        self.sky(f, &l)?;
        self.scene(f)?;
        f.group(Role::Main, l.window, "", |f| {
            let seen = cat(&[
                "Plattformsspel i 3D: en liten robot på öar i himlen. ",
                &self.status(),
            ]);
            f.sem.node(Role::Image, l.window, &seen)?;
            self.hud(f, &l)?;
            self.card(f, &l)
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let l = self.layout();
        let t = self.theme;
        match event {
            Event::Visibility { visible } => {
                // Hidden, the page gets no frames and the game waits;
                // shown again it draws its pause.
                self.pause();
                return visible;
            }
            Event::Budget { .. } => {
                self.detail = self.detail.saturating_sub(1);
                return false;
            }
            _ => {}
        }
        let mut ui = Input::new(event);
        if let Event::Focus { .. } = event {
            // Every button hears where the focus went, drawn or not.
            self.main.event(&mut ui, l.main, &t);
            self.again.event(&mut ui, l.again, &t);
            self.pause.event(&mut ui, l.pause, &t);
            return ui.redraw();
        }
        // The keys of the game come before the buttons: while it runs
        // Space jumps whatever has the focus.
        if let Some(Event::KeyDown { code, repeat, .. }) = ui.unhandled() {
            match (self.phase, code) {
                (Phase::Running, key::SPACE) => {
                    if !repeat {
                        self.world.press_jump();
                    }
                    ui.take();
                }
                (Phase::Running, key::ESCAPE) => {
                    self.pause();
                    ui.take();
                    ui.set_redraw();
                }
                (Phase::Paused, key::ESCAPE) if !repeat => {
                    self.start();
                    ui.take();
                    ui.set_redraw();
                }
                _ => {}
            }
        }
        if self.phase == Phase::Running {
            if self.pause.event(&mut ui, l.pause, &t) == Response::Activated {
                self.pause();
                ui.set_redraw();
            }
        } else {
            if self.main.event(&mut ui, l.main, &t) == Response::Activated {
                self.start();
                ui.set_redraw();
            }
            if self.phase == Phase::Paused
                && self.again.event(&mut ui, l.again, &t) == Response::Activated
            {
                self.restart();
                ui.set_redraw();
            }
        }
        // At rest Enter and Space do the card's main thing wherever the
        // focus is, and so does a press anywhere on the first card.
        let go = match ui.unhandled() {
            Some(Event::KeyDown {
                code: key::ENTER,
                repeat: false,
                ..
            }) => self.phase != Phase::Running,
            Some(Event::KeyDown {
                code: key::SPACE,
                repeat: false,
                ..
            }) => matches!(self.phase, Phase::Ready | Phase::Paused),
            Some(Event::PointerDown { button, .. }) => {
                button == button::PRIMARY && self.phase == Phase::Ready
            }
            _ => false,
        };
        if go {
            ui.take();
            self.start();
            ui.set_redraw();
        }
        ui.redraw()
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }

    fn suspend(&mut self) -> i32 {
        self.pause();
        0
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod tests;
