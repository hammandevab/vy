//! An eye behind the back of the one who plays, and what stands in its way.
//!
//! [`Follow`] is turned by the player and finds its own place: over one
//! shoulder, as far back as there is room, over the other shoulder when
//! something is in the way, and up when there is no room at all. It asks one
//! thing of the page, `open(p)`: whether an eye may be there.
//!
//! [`Veil`] says which things stand between the eye and what it looks at, for
//! the page to draw as glass that long: a tree, a gate, a post.
//!
//! ```ignore
//! self.cam.turn(by);                                     // mouse, finger or stick
//! let eye = self.cam.step(dt, &Held::man(at), &|p| land.open(p));
//! let scene = Scene { view: look(eye.at, eye.target), focal: focal / eye.wide, .. };
//! self.veil.step(dt, &eye, chest, &things);              // (its place, its shape)
//! let left = self.veil.left(k);                          // 1: draw it whole
//! ```

use alloc::vec::Vec;

use crate::asset::M34;
use crate::math::{atan2, exp, sin_cos, sqrt};
use crate::space::{add, apply, dot, length, scale, sub, turn, V3};

/// The measures of a [`Follow`]: metres, radians and shares a second. The
/// usual ones suit one as tall as a man on foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ways {
    /// How far behind the shoulder.
    pub far: f32,
    /// How far to the side of the spine, and over the brow. Below 0 is the
    /// left shoulder.
    pub side: f32,
    /// See `side`.
    pub over: f32,
    /// How far down and up it may be turned to look.
    pub down: f32,
    /// See `down`.
    pub up: f32,
    /// How far from a wall it keeps when it can.
    pub keeps: f32,
    /// How fast it comes in, and goes out again.
    pub quick: f32,
    /// See `quick`.
    pub slow: f32,
    /// A thin post nearer the shoulder than this may be between them: to be
    /// pressed into his back is worse.
    pub post: f32,
    /// How much it rises when there is no room behind.
    pub rises: f32,
    /// Half of how much the picture shows from top to bottom, in radians.
    pub half: f32,
    /// For one who is tall: how far up it looks by itself, how much further
    /// back it goes, and how much wider the picture gets when it cannot.
    pub tilts: f32,
    /// See `tilts`.
    pub backs: f32,
    /// See `tilts`.
    pub widens: f32,
}

impl Default for Ways {
    fn default() -> Self {
        Ways {
            far: 4.4,
            side: 0.55,
            over: 0.2,
            down: 1.2,
            up: 0.6,
            keeps: 0.3,
            quick: 22.0,
            slow: 3.2,
            post: 2.2,
            rises: 1.3,
            half: 0.42,
            tilts: 0.34,
            backs: 3.2,
            widens: 1.35,
        }
    }
}

/// Whom it follows, now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    /// Where he stands.
    pub at: V3,
    /// How high over that his brow is, and his waist, which stays in the
    /// picture.
    pub brow: f32,
    /// See `brow`.
    pub waist: f32,
    /// The one he fights, who is to be in the picture up to the top: where it
    /// stands, and how tall it is.
    pub foe: Option<(V3, f32)>,
}

impl Held {
    /// One as tall as a man, who fights nobody.
    pub fn man(at: V3) -> Self {
        Held {
            at,
            brow: 1.56,
            waist: 0.9,
            foe: None,
        }
    }
}

/// Where the eye is in this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    /// Where it is, for [`look`](crate::space::look).
    pub at: V3,
    /// What it looks at.
    pub target: V3,
    /// How many times wider the picture is to be than usual: divide the
    /// scene's focal length by it.
    pub wide: f32,
    /// How far behind the shoulder it came. Nearer than about 0.8 his own
    /// back is in the way: draw him as glass.
    pub far: f32,
}

impl Eye {
    /// As it is while a blow of one's own is felt: `by` is how far in and how
    /// far down, metres ([`beat::jolt`](crate::beat::jolt)).
    pub fn jolted(mut self, by: [f32; 2]) -> Self {
        let sight = sub(self.target, self.at);
        let long = length(sight).max(0.01);
        self.at = add(self.at, scale(sight, by[0] / long));
        self.at[1] -= by[1];
        self.target[1] -= 2.0 * by[1];
        self
    }
}

/// How many places it tries on its way back.
const STEPS: usize = 16;
/// Where it tries for another place to look from, in shares of
/// [`Ways::side`]: its own shoulder first, then the nearest on either side, and
/// far aside at last. And how many in a frame: it asks all that stands about.
const TRIES: [f32; 11] = [
    1.0, 0.45, 0.0, -0.45, 1.65, -1.0, 2.3, -1.65, 2.9, -2.3, -2.9,
];
const A_FRAME: usize = 3;
/// So much of the whole way back is enough to stop looking for more, and so
/// much is to be free over its own shoulder for it to come back there.
const ENOUGH: f32 = 0.58;
const COMES_BACK: f32 = 0.7;

/// The eye behind someone's back, from frame to frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Follow {
    /// Which way it looks: 0 along +z, as [`ahead`](crate::space::ahead).
    pub yaw: f32,
    /// How far down it looks.
    pub pitch: f32,
    /// Its measures.
    pub ways: Ways,
    far: f32,
    back: f32,
    wide: f32,
    rise: f32,
    tilt: f32,
    side: f32,
    wants: f32,
    tries: usize,
    best: (f32, f32),
}

impl Follow {
    /// One that looks the way `yaw`, a little down.
    pub fn new(yaw: f32) -> Self {
        Self::by(yaw, Ways::default())
    }

    /// One with its own measures.
    pub fn by(yaw: f32, ways: Ways) -> Self {
        Follow {
            yaw,
            pitch: 0.18,
            ways,
            far: ways.far,
            back: 0.0,
            wide: 1.0,
            rise: 0.0,
            tilt: 0.0,
            side: ways.side,
            wants: ways.side,
            tries: 0,
            best: (0.0, 0.0),
        }
    }

    /// The player turns it: to the right and down, in radians.
    pub fn turn(&mut self, by: [f32; 2]) {
        self.yaw = turn(0.0, self.yaw + by[0]);
        self.pitch = (self.pitch + by[1]).clamp(-self.ways.up, self.ways.down);
    }

    /// A frame, `dt` seconds on. `open` says whether an eye may be at a
    /// place: over the ground and in no wall. It is asked some twenty times,
    /// and three times as often while something is in the way.
    pub fn step(&mut self, dt: f32, held: &Held, open: &dyn Fn(V3) -> bool) -> Eye {
        let w = self.ways;
        let near = |rate: f32| 1.0 - exp(-rate * dt.max(0.0));
        let (s, c) = sin_cos(self.yaw);
        let (sp, cp) = sin_cos(self.pitch);
        let way = [s * cp, -sp, c * cp];
        let right = [c, 0.0, -s];
        let brow = add(held.at, [0.0, held.brow + w.over, 0.0]);
        let over = |side: f32| add(brow, scale(right, side));
        let wanted = w.far + self.back;
        let room = |side: f32| {
            // The shoulder itself may be in a wall he stands along: some
            // room is to be left beside it too.
            let (long, sign) = (side.abs(), if side < 0.0 { -1.0 } else { 1.0 });
            let mut free = long;
            for k in 1..=4 {
                if !open(over(sign * (long + 0.2) * k as f32 / 4.0)) {
                    free = ((long + 0.2) * (k - 1) as f32 / 4.0 - 0.2).max(0.0);
                    break;
                }
            }
            let from = sign * free;
            (from, behind(over(from), way, wanted, w.post, open))
        };

        // Which shoulder. Another one only when it is much better.
        let free = room(self.wants).1.free;
        if free < ENOUGH * wanted {
            for _ in 0..A_FRAME {
                let side = w.side * TRIES[self.tries];
                let there = room(side).1.free;
                // So near that he would go out of the picture there: no.
                let fits = self.tries == 0 || side.abs() < 0.3 + 0.4 * there;
                if self.tries == 0 || fits && there > self.best.0 + 0.05 {
                    self.best = (there, side);
                }
                self.tries += 1;
                if self.tries == TRIES.len() || self.best.0 >= ENOUGH * wanted {
                    self.tries = 0;
                    if self.best.0 > free + 0.4 {
                        self.wants = self.best.1;
                    }
                    break;
                }
            }
        } else {
            self.tries = 0;
            // Back to its own shoulder when there is room for it.
            if self.wants != w.side && room(w.side).1.free >= COMES_BACK * wanted {
                self.wants = w.side;
            }
        }
        self.side += (self.wants - self.side) * near(9.0);

        // The nearer it is the less aside, or he is out of the picture. In
        // fast and out slowly, and never past a wall.
        let most = 0.06 + 0.42 * self.far;
        let (side, Back { free, post }) = room(self.side.clamp(-most, most));
        let goal = (free - w.keeps).max(0.6 * free).min(wanted);
        let rate = if goal < self.far { w.quick } else { w.slow };
        let was = self.far;
        self.far = (was + (goal - was) * near(rate)).min(free);
        // Through a post at once: never in it.
        if let Some((from, to)) = post.filter(|p| self.far > p.0 && self.far < p.1) {
            self.far = if goal < was { from } else { to };
        }
        let shoulder = over(side);
        let mut at = sub(shoulder, scale(way, self.far));
        // The corner of a wall may lie between two of the places it tried.
        for k in 0..8 {
            if open(at) {
                break;
            }
            self.far *= if k < 7 { 0.75 } else { 0.0 };
            at = sub(shoulder, scale(way, self.far));
        }

        // Up where there is no room behind.
        let press = (1.6 * (1.0 - self.far / w.far) - 0.6).clamp(0.0, 1.0);
        self.rise += (w.rises * press - self.rise) * near(6.0);
        let mut rise = 0.0;
        for k in 1..=4 {
            let up = self.rise * k as f32 / 4.0;
            if !open(add(at, [0.0, up, 0.0])) {
                break;
            }
            rise = up;
        }
        self.rise = rise;
        at[1] += rise;

        // Which way it looks: as it is turned, but his waist stays in the
        // picture, and the top of a tall foe if that can be.
        let below = |p: V3| {
            let d = sub(p, at);
            atan2(-d[1], sqrt(d[0] * d[0] + d[2] * d[2]).max(0.05))
        };
        let waist = below(add(held.at, [0.0, held.waist, 0.0]));
        let half = 0.92 * w.half * self.wide;
        let (mut tilt, mut back, mut wide) = (0.0, 0.0, 1.0);
        if let Some((foe, tall)) = held.foe {
            let top = below(add(foe, [0.0, tall, 0.0]));
            let much = (waist - top) / (2.0 * 0.92 * w.half);
            // It looks up so far that the top is in.
            tilt = (top + half - self.pitch).clamp(-w.tilts, 0.0);
            if much > 1.0 {
                back = ((much - 1.0) * wanted).min(w.backs);
                if free < wanted - 0.1 {
                    wide = much.min(w.widens);
                }
            }
        }
        self.tilt += (tilt - self.tilt) * near(4.0);
        self.back += (back - self.back) * near(1.8);
        self.wide += (wide - self.wide) * near(1.8);
        let looks = (self.pitch + self.tilt).max(waist - half).min(1.45);
        let (sl, cl) = sin_cos(looks);
        let sight = [s * cl, -sl, c * cl];
        Eye {
            at,
            target: add(at, scale(sight, 8.0)),
            wide: self.wide,
            far: self.far,
        }
    }

    /// He is suddenly somewhere else: it is behind him at once.
    pub fn leaps(&mut self) {
        *self = Follow {
            yaw: self.yaw,
            pitch: self.pitch,
            ..Self::by(self.yaw, self.ways)
        };
    }
}

/// How far back an eye may go, and between where and where the post is that it
/// went past.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Back {
    free: f32,
    post: Option<(f32, f32)>,
}

/// How far back from `from`, against `way`, an eye may go, `wanted` at most.
fn behind(from: V3, way: V3, wanted: f32, near: f32, open: &dyn Fn(V3) -> bool) -> Back {
    let at = |d: f32| sub(from, scale(way, d));
    let step = wanted / STEPS as f32;
    let mut free = 0.0;
    let mut post = None;
    let mut k = 1;
    while k <= STEPS {
        let d = step * k as f32;
        if open(at(d)) {
            free = d;
            k += 1;
            continue;
        }
        // Between the last free place and this one.
        let (mut lo, mut hi) = (free, d);
        for _ in 0..4 {
            let mid = 0.5 * (lo + hi);
            if open(at(mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        if post.is_some() || lo > near {
            return Back { free: lo, post };
        }
        // Something near: past it, if there is room behind and it is a post.
        // What is thin but long is a wall, whichever way it stands.
        let beyond = (k + 1..=STEPS)
            .take_while(|j| step * *j as f32 - lo < 0.75)
            .find(|j| open(at(step * *j as f32)));
        let slim = |mid: V3| {
            (0..8).all(|k| {
                let (s, c) = sin_cos(k as f32 * core::f32::consts::FRAC_PI_4);
                open(add(mid, [0.55 * s, 0.0, 0.55 * c]))
            })
        };
        match beyond {
            Some(j)
                if j < STEPS
                    && open(at(step * (j + 1) as f32))
                    && slim(at(0.5 * (lo + step * j as f32))) =>
            {
                free = step * j as f32;
                post = Some((lo, free));
                k = j + 1;
            }
            _ => return Back { free: lo, post },
        }
    }
    Back { free, post }
}

/// What a thing fills, for [`Veil`]: balls, six up and two across, so that a
/// gate is open in the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    balls: [(V3, f32); 12],
    /// How large its largest is.
    most: f32,
}

impl Shape {
    /// Of a model's bytes as `m3_model` reads them ([`asset::Part::model`]).
    /// It goes through every triangle once: do it when the thing is loaded.
    ///
    /// [`asset::Part::model`]: crate::asset::Part
    pub fn of(model: &[u8]) -> Self {
        Self::all(&[(model, crate::asset::IDENTITY)])
    }

    /// Of a whole asset at rest, all its parts together.
    pub fn whole(asset: &crate::asset::Asset<'_>) -> Self {
        let world = asset.world(&asset.rest());
        let parts: Vec<(&[u8], M34)> = asset
            .parts
            .iter()
            .map(|p| {
                let at = match p.skin {
                    Some(_) => crate::asset::IDENTITY,
                    None => world[usize::from(p.node)],
                };
                (p.model, at)
            })
            .collect();
        Self::all(&parts)
    }

    fn all(models: &[(&[u8], M34)]) -> Self {
        let mut points: Vec<V3> = Vec::new();
        for (model, at) in models {
            spread(model, at, &mut points);
        }
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &points {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        if points.is_empty() {
            return Shape::default();
        }
        // Across is the way it is widest.
        let size = sub(hi, lo);
        let across = if size[0] >= size[2] { 0 } else { 2 };
        let cell = |p: &V3| {
            let up = 6.0 * (p[1] - lo[1]) / size[1].max(1.0e-6);
            let side = 2.0 * (p[across] - lo[across]) / size[across].max(1.0e-6);
            2 * (up as usize).min(5) + (side as usize).min(1)
        };
        let mut boxes = [([f32::MAX; 3], [f32::MIN; 3]); 12];
        for p in &points {
            let (lo, hi) = &mut boxes[cell(p)];
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let mut out = Shape::default();
        for (ball, (lo, hi)) in out.balls.iter_mut().zip(boxes) {
            if lo[0] <= hi[0] {
                let size = sub(hi, lo);
                // A little wider than it is, so that two side by side have no
                // gap; one from corner to corner is far larger than the box.
                let r = 0.62 * size[0].max(size[1]).max(size[2]);
                *ball = (scale(add(lo, hi), 0.5), r);
                out.most = out.most.max(r);
            }
        }
        out
    }

    /// How much of the way from `eye` to `what` it is in, where `at` puts it:
    /// 0 when it is not, 1 when the middle of a ball is on the line.
    pub fn hides(&self, at: &M34, eye: V3, what: V3) -> f32 {
        let line = sub(what, eye);
        let long = length(line);
        if long < 1.0e-3 {
            return 0.0;
        }
        let way = scale(line, 1.0 / long);
        let mut most = 0.0f32;
        for &(mid, r) in self.balls.iter().filter(|b| b.1 > 0.0) {
            let (mid, r) = crate::sight::moved(at, (mid, r));
            let to = sub(mid, eye);
            let on = dot(to, way);
            // Neither behind the eye nor behind what it looks at.
            if on < -0.3 * r || on > long - 0.5 * r {
                continue;
            }
            let off = sub(to, scale(way, on));
            let off = sqrt(dot(off, off));
            // A slender one hides little, but one right before the eye much:
            // some room round the line, for he is not a line himself.
            let wide = r + 0.25 * (on / long).clamp(0.0, 1.0);
            most = most.max(1.0 - off / wide);
        }
        most
    }

    /// The balls where `at` puts them, to draw when a page looks for why
    /// something turned to glass.
    pub fn balls(&self, at: &M34) -> [(V3, f32); 12] {
        self.balls
            .map(|(mid, r)| (apply(at, mid), crate::sight::moved(at, (mid, r)).1))
    }
}

/// Points over every triangle of a model, no further apart than a sixth of
/// how large the model is: a tall wall has corners only at its ends.
fn spread(model: &[u8], at: &M34, out: &mut Vec<V3>) {
    let word = |k: usize| {
        let b = model.get(k..k + 4).and_then(|b| b.first_chunk::<4>());
        b.map_or(0, |b| u32::from_le_bytes(*b))
    };
    let (n, all) = (word(0) as usize, word(4) as usize);
    let corner = |k: usize| -> Option<V3> {
        let c = model.get(8 + 36 * k..)?.first_chunk::<12>()?;
        let (c, _) = c.as_chunks::<4>();
        Some(apply(at, [0, 1, 2].map(|i| f32::from_le_bytes(c[i]))))
    };
    let corners: Vec<V3> = (0..n).map_while(corner).collect();
    let (_, r) = crate::sight::ball(model);
    let size = crate::sight::moved(at, ([0.0; 3], r)).1;
    let most = (size / 4.0).max(1.0e-4);
    out.extend_from_slice(&corners);
    let indices = model.get(8 + 36 * n..).unwrap_or_default();
    let (indices, _) = indices.as_chunks::<2>();
    for t in indices.get(..all).unwrap_or_default().chunks_exact(3) {
        let at = |k: usize| corners.get(usize::from(u16::from_le_bytes(t[k])));
        let (Some(&a), Some(&b), Some(&c)) = (at(0), at(1), at(2)) else {
            continue;
        };
        let (ab, ac) = (sub(b, a), sub(c, a));
        let long = dot(ab, ab).max(dot(ac, ac));
        let long = sqrt(long.max(dot(sub(b, c), sub(b, c))));
        let parts = ((long / most) as usize).min(12);
        for i in 0..=parts {
            for j in 0..=parts - i {
                if parts > 0 {
                    let (u, v) = (i as f32 / parts as f32, j as f32 / parts as f32);
                    out.push(add(a, add(scale(ab, u), scale(ac, v))));
                }
            }
        }
    }
}

/// How much of a thing is left when it is in the way.
const LEFT: f32 = 0.24;
/// How much in the way it is to be before it is glass, and when it is whole
/// again: apart, so that it does not blink.
const HIDES: f32 = 0.1;
const FREES: f32 = 0.02;

/// Which things stand between the eye and what it looks at.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Veil {
    /// How much is left of each, and whether it is in the way.
    all: Vec<(f32, bool)>,
    turn: usize,
}

impl Veil {
    /// A frame, `dt` seconds on: `eye` looks at `what` (his chest), and
    /// `things` are where they are and what they fill, the same ones in the
    /// same order every frame. A fourth of them is asked each frame, those
    /// already in the way always.
    pub fn step(&mut self, dt: f32, eye: V3, what: V3, things: &[(M34, &Shape)]) {
        self.all.resize(things.len(), (1.0, false));
        self.turn = (self.turn + 1) % 4;
        let goes = 1.0 - exp(-9.0 * dt.max(0.0));
        for (k, ((at, shape), (left, hides))) in things.iter().zip(&mut self.all).enumerate() {
            if *hides || k % 4 == self.turn {
                // Those far off are most: they are not worth twelve balls.
                let far = length(sub([at[3], at[7], at[11]], what));
                let reach = length(sub(eye, what)) + 14.0 * shape.most;
                let much = if far > reach {
                    0.0
                } else {
                    shape.hides(at, eye, what)
                };
                *hides = much > if *hides { FREES } else { HIDES };
            }
            let goal = if *hides { LEFT } else { 1.0 };
            *left += (goal - *left) * goes;
            if (goal - *left).abs() < 0.01 {
                *left = goal;
            }
        }
    }

    /// How much to draw of thing `k`: 1 is whole, as a
    /// [`Mesh`](crate::m3::Mesh), and less as [`Glass`](crate::m3::Glass)
    /// with it as its opacity, and no mesh.
    pub fn left(&self, k: usize) -> f32 {
        self.all.get(k).map_or(1.0, |a| a.0)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
