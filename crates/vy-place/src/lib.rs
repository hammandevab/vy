//! A place out of files: ground, trees, stones and what grows, made by the
//! tools of the project's smithy and drawn by any page.
//!
//! The files are small because they say what a thing is and not every corner
//! of it. A [`Pack`] holds many models, tightly written, which an [`Opening`]
//! hands to the client a portion at a time. A [`Grown`] is a tree written as
//! its limbs and twigs: the page makes both the form for close by and the one
//! for far off from the same numbers, so that the two stand in the same place
//! and one can go over into the other a few twigs at a time.

#![no_std]
#![deny(missing_docs)]

extern crate alloc;
#[cfg(test)]
extern crate std;

use alloc::vec;
use alloc::vec::Vec;

mod built;
mod heard;
mod meadow;
pub mod sky;
mod weather;
mod whole;

pub use built::BUILT_FILES;
pub use heard::{Around, Foot, Heard};
pub use meadow::{Bed, Meadow, SQUARE};
pub use vy_rules::place::Ground;
pub use vy_sdk::thrift;
pub use whole::{Place, FILES};

use vy_sdk::error::VyError;
use vy_sdk::frame::Frame;
use vy_sdk::m3::{self, Instance, Many, ModelId, RawModel};
use vy_sdk::math::{cos, exp, sin, sqrt};
use vy_sdk::prelude::ResourceId;
use vy_sdk::sight;
use vy_sdk::space::{add, cross, dot, scale, sub, unit, TAU, V3};
use vy_sdk::thrift::{Thrift, INSTANCE, THING};

/// The ball round a model: its middle, and how far from it any corner is.
pub type Ball = (V3, f32);
pub use vy_sdk::sight::Block;
/// A model at the client, and the fuel its triangles cost each time it is
/// drawn ([`thrift`]).
pub type Form = (ModelId, f32);

fn word(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4)
        .and_then(|b| b.first_chunk::<4>())
        .map_or(0, |b| u32::from_le_bytes(*b))
}

fn number(b: &[u8], at: usize) -> f32 {
    f32::from_bits(word(b, at))
}

/// Two bytes as a whole number, for places and sizes kept as shares.
fn half(b: &[u8], at: usize) -> f32 {
    match b.get(at..at + 2) {
        Some(b) => f32::from(u16::from_le_bytes([b[0], b[1]])),
        None => 0.0,
    }
}

/// A direction out of two bytes: the eight sides of a ball folded flat
/// (`vikt` in the smithy).
fn unfold(x: u8, z: u8) -> V3 {
    let (x, z) = (f32::from(x as i8), f32::from(z as i8));
    let y = 127.0 - x.abs() - z.abs();
    let under = (-y).max(0.0);
    let back = |v: f32| if v >= 0.0 { v - under } else { v + under };
    let (x, z) = (back(x), back(z));
    let l = 1.0 / sqrt(x * x + y * y + z * z).max(1.0e-6);
    [x * l, y * l, z * l]
}

/// Many models in one file (`packa` in the smithy): a number for how
/// many sorts there are, one for how many models each has, one for how long
/// each is, and then the models.
#[derive(Clone, Debug, Default)]
pub struct Pack {
    bytes: Vec<u8>,
    lies: Vec<(usize, usize, usize)>,
}

impl Pack {
    /// What `bytes` hold; none of it is read through yet.
    pub fn new(bytes: Vec<u8>) -> Self {
        let sorts = (word(&bytes, 0) as usize).min(1024);
        let many = |k: usize| word(&bytes, 4 * (1 + k)) as usize;
        let all: usize = (0..sorts).map(many).sum::<usize>().min(65_536);
        let (mut at, mut k) = (4 * (1 + sorts + all), 1 + sorts);
        let mut lies = Vec::with_capacity(all);
        for sort in 0..sorts {
            for _ in 0..many(sort).min(all) {
                let long = word(&bytes, 4 * k) as usize;
                lies.push((sort, at, at.saturating_add(long)));
                (at, k) = (at.saturating_add(long), k + 1);
            }
        }
        Pack { bytes, lies }
    }

    /// How many models it holds.
    pub fn len(&self) -> usize {
        self.lies.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.lies.is_empty()
    }

    /// Model `k`: which sort it is of, and its bytes.
    pub fn get(&self, k: usize) -> Option<(usize, &[u8])> {
        let &(sort, from, to) = self.lies.get(k)?;
        Some((sort, self.bytes.get(from..to)?))
    }
}

/// How many corners are opened in a frame.
const CORNERS: usize = 9_000;

/// A model of a [`Pack`] on its way to the client. In the file a corner is
/// sixteen bytes (`modell` in the smithy): where it is and its place in
/// the picture as shares of a box, its normal folded into two bytes, and its
/// colour. The client takes thirty-six (SPEC-D.5.1).
#[derive(Default)]
pub struct Opening {
    out: Vec<u8>,
    done: usize,
}

impl Opening {
    /// Some more of the model `b`, as much as a frame has room for; the model
    /// and the ball round it when all of it is over.
    pub fn goes_on(&mut self, b: &[u8]) -> Result<Option<(Form, Block)>, VyError> {
        const HEAD: usize = 48;
        const TIGHT: usize = 16;
        let (n, turns) = (word(b, 0) as usize, word(b, 4) as usize);
        let mut h = [0.0f32; 10];
        for (k, v) in h.iter_mut().enumerate() {
            *v = number(b, 8 + 4 * k);
        }
        let end = HEAD.saturating_add(TIGHT.saturating_mul(n));
        let (Some(corners), Some(order)) = (
            b.get(HEAD..end),
            b.get(end..end.saturating_add(turns.saturating_mul(2))),
        ) else {
            return Err(VyError::Resource);
        };
        if self.done == 0 {
            self.out = Vec::with_capacity(8 + 36 * n + 2 * turns);
            self.out.extend_from_slice(&b[..8]);
        }
        let k = 1.0 / 65_535.0;
        let (wide, high) = ([k * h[3], k * h[4], k * h[5]], [k * h[8], k * h[9]]);
        let to = (self.done + CORNERS).min(n);
        for c in corners[TIGHT * self.done..TIGHT * to].chunks_exact(TIGHT) {
            let word = |a: u8, b: u8| f32::from(u16::from_le_bytes([a, b]));
            let normal = unfold(c[10], c[11]);
            let v = [
                h[0] + wide[0] * word(c[0], c[1]),
                h[1] + wide[1] * word(c[2], c[3]),
                h[2] + wide[2] * word(c[4], c[5]),
                normal[0],
                normal[1],
                normal[2],
                h[6] + high[0] * word(c[6], c[7]),
                h[7] + high[1] * word(c[8], c[9]),
            ];
            let mut corner = [[0u8; 4]; 9];
            for (to, v) in corner.iter_mut().zip(v) {
                *to = v.to_le_bytes();
            }
            corner[8] = [c[12], c[13], c[14], 0];
            self.out.extend_from_slice(corner.as_flattened());
        }
        self.done = to;
        if to < n {
            return Ok(None);
        }
        self.out.extend_from_slice(order);
        let form = (m3::upload(&self.out)?, fuel(turns / 3));
        *self = Opening::default();
        Ok(Some((form, boxed([h[0], h[1], h[2]], [h[3], h[4], h[5]]))))
    }
}

/// Some of the corners of the model `b`, evenly through it: where it lies.
fn strewn(b: &[u8], most: usize) -> Vec<V3> {
    const HEAD: usize = 48;
    const TIGHT: usize = 16;
    let n = word(b, 0) as usize;
    let h: [f32; 6] = core::array::from_fn(|k| number(b, 8 + 4 * k));
    let corners = b.get(HEAD..).unwrap_or_default().chunks_exact(TIGHT);
    let each = n.div_ceil(most.max(1)).max(1);
    let at =
        |c: &[u8]| core::array::from_fn(|k| h[k] + h[3 + k] * half(c, 2 * k) * (1.0 / 65_535.0));
    corners.take(n).step_by(each).map(at).collect()
}

/// A small tightly written model twice over, the other one `off` metres along
/// its x, turned and a little smaller: two plants that are drawn as one.
fn twice(b: &[u8], off: f32) -> RawModel {
    const HEAD: usize = 48;
    const TIGHT: usize = 16;
    let (n, turns) = (word(b, 0) as usize, word(b, 4) as usize);
    let h: [f32; 10] = core::array::from_fn(|k| number(b, 8 + 4 * k));
    let end = HEAD.saturating_add(TIGHT.saturating_mul(n));
    let corners = b.get(HEAD..end).unwrap_or_default();
    let order = b.get(end..).unwrap_or_default();
    let mut m = RawModel::with_room(2 * n, 2 * turns / 3);
    let (s, c, size) = (sin(2.4), cos(2.4), 0.92);
    for other in [false, true] {
        let mut first = None;
        for b in corners.chunks_exact(TIGHT) {
            let along = |k: usize, i: usize| h[k] + h[k + 3] * half(b, 2 * i) / 65_535.0;
            let mut p = [along(0, 0), along(1, 1), along(2, 2)];
            let mut normal = unfold(b[10], b[11]);
            if other {
                let [x, y, z] = p;
                p = [
                    off + size * (c * x + s * z),
                    size * y,
                    size * (c * z - s * x),
                ];
                let [x, y, z] = normal;
                normal = [c * x + s * z, y, c * z - s * x];
            }
            let uv = [6, 7].map(|k| h[k] + h[k + 2] * half(b, 2 * (k - 3)) / 65_535.0);
            let id = m.vertex(p, normal, uv, [b[12], b[13], b[14]]);
            first = first.or(id);
        }
        let first = first.unwrap_or(0);
        for t in order.chunks_exact(6).take(turns / 3) {
            let [i, j, k] = [0, 2, 4].map(|k| first + u16::from_le_bytes([t[k], t[k + 1]]));
            m.triangle(i, j, k);
        }
    }
    m
}

/// What so many triangles cost.
fn fuel(triangles: usize) -> f32 {
    thrift::TRIANGLE * triangles as f32
}

/// The box from `low`, so wide each way.
fn boxed(low: V3, wide: V3) -> Block {
    let half = scale(wide, 0.5);
    (add(low, half), half)
}

/// The ball round a box.
fn round((mid, half): Block) -> Ball {
    (mid, sqrt(dot(half, half)))
}

/// In how many parts a tree's twigs go over from one form to the other.
pub const PARTS: usize = 6;

/// A tree as its limbs and its twigs (`vaxt` in the smithy): the limbs
/// as lines with a thickness, the thickest first, and the twigs in no order,
/// so that the first of them are spread as all are. Those are the ones that
/// are there far off, and larger.
#[derive(Clone, Copy, Debug)]
pub struct Grown<'a> {
    low: V3,
    wide: V3,
    /// The bark's own radius, how much the foot spreads, the thickest limb and
    /// the longest twig.
    bark: f32,
    foot: f32,
    thick: f32,
    long: f32,
    /// How thin a limb may be far off, how many twigs there are there, and how
    /// much longer and wider those are, for each of the two pictures.
    thin: f32,
    few: usize,
    grows: [[f32; 2]; 2],
    limbs: &'a [u8],
    rings: &'a [u8],
    twigs: &'a [u8],
}

impl<'a> Grown<'a> {
    const HEAD: usize = 16 + 16 * 4;
    const TWIG: usize = 20;

    /// The tree in `b`, or `None` when it is a model and no tree.
    pub fn read(b: &'a [u8]) -> Option<Self> {
        if word(b, 0) != 0xFFFF_0001 {
            return None;
        }
        let [limbs, rings, twigs] = [4, 8, 12].map(|at| word(b, at) as usize);
        let h = |k: usize| number(b, 16 + 4 * k);
        let one = Self::HEAD.checked_add(limbs.checked_mul(4)?)?;
        let two = one.checked_add(rings.checked_mul(8)?)?;
        let end = two.checked_add(twigs.checked_mul(Self::TWIG)?)?;
        // Whole parts, so that each goes over into as much of the other form.
        let few = (h(11).clamp(0.0, 1.0) * (twigs / PARTS) as f32) as usize * PARTS;
        Some(Grown {
            low: [h(0), h(1), h(2)],
            wide: [h(3), h(4), h(5)],
            bark: h(6).max(1.0e-3),
            foot: h(7),
            thick: h(8),
            long: h(9),
            thin: h(10),
            few,
            grows: [[h(12), h(13)], [h(14), h(15)]],
            limbs: b.get(Self::HEAD..one)?,
            rings: b.get(one..two)?,
            twigs: b.get(two..end)?,
        })
    }

    /// An empty model with room for so much of it.
    pub fn room(&self, fine: Fine, parts: usize) -> RawModel {
        let twigs = self.twigs.len() / Self::TWIG;
        let rings = self.rings.len() / 8;
        let (rings, twigs, each) = match fine {
            Fine::Near => (rings, twigs, 9),
            Fine::Mid => (rings / 2, twigs, 4),
            Fine::Far => (rings / 2, self.few, 4),
        };
        let twigs = twigs * parts.min(PARTS) / PARTS;
        RawModel::with_room(9 * rings + each * twigs, 16 * rings + 4 * twigs)
    }

    fn at(&self, b: &[u8]) -> V3 {
        let k = 1.0 / 65_535.0;
        [0, 1, 2].map(|i| self.low[i] + self.wide[i] * k * half(b, 2 * i))
    }

    /// Its trunk and limbs: pipes that grow thinner, with the bark as large
    /// on all of them, and the trunk's foot spread into roots.
    pub fn wood(&self, m: &mut RawModel, fine: Fine) {
        self.pipes(m, fine, 1.0);
    }

    /// The same, without what is not `least` times as thick as it has to be to
    /// be seen far off.
    fn pipes(&self, m: &mut RawModel, fine: Fine, least: f32) {
        let far = fine == Fine::Far;
        let mut from = 0;
        for (which, limb) in self.limbs.chunks_exact(4).enumerate() {
            let n = usize::from(limb[0]);
            let rings = self.rings.get(8 * from..8 * (from + n)).unwrap_or_default();
            from += n;
            let r = |b: &[u8]| self.thick * half(b, 6) / 65_535.0;
            let first = rings.chunks_exact(8).take(3).map(r).fold(0.0, f32::max);
            if n < 2 || far && first < least * self.thin {
                continue;
            }
            let sides = match fine {
                Fine::Far => limb[1] / 2 + 1,
                Fine::Mid if which > 0 => (2 * limb[1] + 2) / 3,
                _ => limb[1],
            }
            .max(3);
            let every = if far && n > 5 { 2 } else { 1 };
            let kept = (0..n).filter(|k| k % every == 0 || k + 1 == n);
            let mut line: Vec<(V3, f32)> = kept
                .filter_map(|k| rings.get(8 * k..8 * k + 8))
                .map(|b| (self.at(b), r(b)))
                .collect();
            if fine == Fine::Mid {
                line = straightened(&line, if sides == 3 { THIN } else { BENDS });
            }
            let foot = if which == 0 { self.foot } else { 0.0 };
            self.pipe(m, &line, sides, foot, f32::from(limb[2]) / 200.0);
        }
    }

    fn pipe(&self, m: &mut RawModel, line: &[(V3, f32)], sides: u8, foot: f32, tone: f32) {
        let last = line.len() - 1;
        let ahead = |i: usize| unit(sub(line[(i + 1).min(last)].0, line[i.saturating_sub(1)].0));
        // Once round for one as thick as the bark is made for, and a quarter,
        // a half or three quarters of the picture for a thinner one.
        let quarters = (4.0 * line[0].1 / self.bark + 0.5) as u32;
        let round = 0.25 * quarters.clamp(1, 4) as f32;
        let mut side = unit(cross(ahead(0), [0.3, 0.1, 1.0]));
        let mut along = 0.0;
        let turns: Vec<(f32, f32)> = (0..=sides)
            .map(|k| TAU * f32::from(k) / f32::from(sides))
            .map(|a| (sin(a), cos(a)))
            .collect();
        let mut before: Option<u16> = None;
        for (i, &(at, r)) in line.iter().enumerate() {
            let d = ahead(i);
            side = unit(sub(side, scale(d, dot(side, d))));
            let other = cross(d, side);
            if i > 0 {
                let step = sub(at, line[i - 1].0);
                along += sqrt(dot(step, step));
            }
            let spread = if foot > 0.0 {
                foot * exp(-at[1].max(0.0) / 0.32)
            } else {
                0.0
            };
            let u = ((at[1] + 0.1) / 1.2).clamp(0.0, 1.0);
            let light = 255.0 * tone * (0.62 + 0.38 * u * u * (3.0 - 2.0 * u));
            let colour = [light.clamp(0.0, 255.0) as u8; 3];
            let mut first = None;
            for (k, &(s, c)) in turns.iter().enumerate() {
                let out = add(scale(side, c), scale(other, s));
                let wide = if spread > 0.01 {
                    let a = TAU * k as f32 / f32::from(sides);
                    let roots = 0.55 + 0.45 * cos(5.0 * a + 1.3) + 0.25 * cos(3.0 * a);
                    r * (1.0 + spread * roots)
                } else {
                    r
                };
                let uv = [
                    0.004 + 0.492 * round * k as f32 / f32::from(sides),
                    -along / (2.0 * TAU * self.bark),
                ];
                let id = m.vertex(add(at, scale(out, wide)), out, uv, colour);
                if k == 0 {
                    first = id;
                }
            }
            if let (Some(a), Some(b)) = (before, first) {
                for k in 0..u16::from(sides) {
                    m.triangle(a + k, b + k, a + k + 1);
                    m.triangle(a + k + 1, b + k, b + k + 1);
                }
            }
            before = first;
        }
    }

    /// How many twigs it has near or far off, all of them or in one part.
    pub fn count(&self, fine: Fine, part: Option<usize>) -> usize {
        let all = if fine == Fine::Far {
            self.few
        } else {
            self.twigs.len() / Self::TWIG
        };
        part.map_or(all, |k| (all + PARTS - 1 - k % PARTS) / PARTS)
    }

    /// Its twigs with their leaves, all of them or one of its [`PARTS`].
    pub fn leaves(&self, m: &mut RawModel, fine: Fine, part: Option<usize>) {
        self.some(m, fine, part, (0, usize::MAX));
    }

    /// `most` of its twigs after the first `done`; how many there were.
    fn some(
        &self,
        m: &mut RawModel,
        fine: Fine,
        part: Option<usize>,
        (done, most): (usize, usize),
    ) -> usize {
        let (from, step) = part.map_or((0, 1), |k| (k % PARTS, PARTS));
        let many = self.count(fine, part).saturating_sub(done).min(most);
        for b in self
            .twigs
            .chunks_exact(Self::TWIG)
            .skip(from + step * done)
            .step_by(step)
            .take(many)
        {
            self.twig(m, b, fine, 1.0);
        }
        many
    }

    /// All of it as one model of a few hundred triangles, for one that is far
    /// off among many: its trunk, its thickest limbs, and a third of the twigs
    /// it has far off, larger.
    pub fn simplest(&self) -> RawModel {
        let few = (self.few / 3).max(1);
        let mut m = self.room(Fine::Far, PARTS);
        self.pipes(&mut m, Fine::Far, 2.0);
        for b in self.twigs.chunks_exact(Self::TWIG).take(few) {
            self.twig(&mut m, b, Fine::Far, 1.55);
        }
        m
    }

    /// The same for one that stands out against the sky: every other of the twigs
    /// it has far off, counted from its foot up, so that none of it is bare, and
    /// its top as it is.
    pub fn sparer(&self) -> RawModel {
        let mut m = self.room(Fine::Far, PARTS);
        self.pipes(&mut m, Fine::Far, 2.0);
        let all = self.twigs.chunks_exact(Self::TWIG).take(self.few);
        let mut all: Vec<(u16, &[u8])> =
            all.map(|b| (u16::from_le_bytes([b[2], b[3]]), b)).collect();
        all.sort_by_key(|t| t.0);
        let top = all.len().saturating_sub(TOP);
        for (k, (_, b)) in all.iter().enumerate() {
            if k >= top {
                self.twig(&mut m, b, Fine::Far, 1.0);
            } else if k % 2 == 0 {
                self.twig(&mut m, b, Fine::Far, 1.36);
            }
        }
        m
    }

    fn twig(&self, m: &mut RawModel, b: &[u8], fine: Fine, more: f32) {
        let far = fine == Fine::Far;
        let at = self.at(b);
        let (way, up) = (unfold(b[6], b[7]), unfold(b[8], b[9]));
        let ball = unfold(b[10], b[11]);
        let picture = usize::from(b[19] & 1);
        let [longer, wider] = if far { self.grows[picture] } else { [1.0; 2] }.map(|v| more * v);
        let size = self.long * f32::from(b[12]) / 255.0;
        let (long, wide) = (size * longer, 0.5 * size * wider * f32::from(b[13]) / 100.0);
        let hangs = long * f32::from(b[14]) / 100.0;
        let fold = 0.5 * size * f32::from(b[15]) / 100.0;
        // One that is not folded lies in the middle of where it was.
        let (fold, sinks) = match fine {
            Fine::Near => (fold, 0.0),
            Fine::Mid => (0.0, 0.5 * fold),
            Fine::Far => (0.0, 0.0),
        };
        let side = unit(cross(way, up));
        let face = cross(side, way);
        // Lit as a part of the crown, and a little as the leaf it is.
        let turned = if face[1] > -0.2 { 0.35 } else { -0.35 };
        let lit = add(
            add(scale(ball, 0.75), scale(face, turned)),
            [0.0, 0.25, 0.0],
        );
        let rows = if fine != Fine::Near || b[19] & 2 == 0 {
            1
        } else {
            2
        };
        let columns: &[f32] = if fold > 0.0 {
            &[-1.0, 0.0, 1.0]
        } else {
            &[-1.0, 1.0]
        };
        let colour = [b[16], b[17], b[18]].map(|v| (u16::from(v) * 51 / 40).min(255) as u8);
        let lights = [-1.0, if fold > 0.0 { 0.0 } else { 1.0 }, 1.0]
            .map(|x: f32| unit(add(lit, scale(side, 0.45 * x * wide))));
        let mut before: Option<u16> = None;
        for row in 0..=rows {
            let u = row as f32 / rows as f32;
            let mut c = add(at, scale(way, long * u));
            c[1] -= hangs * u * u;
            let mut first = None;
            for (k, &x) in columns.iter().enumerate() {
                let down = x.abs() * fold + sinks;
                let p = add(c, sub(scale(side, x * wide), scale(face, down)));
                let normal = lights[k];
                let uv = [
                    0.5 + 0.5 * (0.004 + 0.496 * (x + 1.0)),
                    0.5 * (picture as f32 + 0.997 - 0.994 * u),
                ];
                let id = m.vertex(p, normal, uv, colour);
                if k == 0 {
                    first = id;
                }
            }
            let across = columns.len() as u16;
            if let (Some(a), Some(b)) = (before, first) {
                for k in 0..across - 1 {
                    m.triangle(a + k, a + k + 1, b + k);
                    m.triangle(b + k, a + k + 1, b + k + 1);
                }
            }
            before = first;
        }
    }
}

/// How finely a tree is drawn: as it is; with each of its twigs, but flat, and
/// no bend in its limbs that is not seen some metres off; and with a few twigs
/// that are larger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fine {
    /// As it is.
    Near,
    /// See [`Fine`].
    Mid,
    /// See [`Fine`].
    Far,
}

/// How far a limb may be from where it is, metres, when it is seen some metres
/// off: one that is round, and one so thin that it has three sides.
const BENDS: f32 = 0.03;
/// How many twigs are the top of a tree that is drawn with half of them.
const TOP: usize = 24;
const THIN: f32 = 0.08;

/// The rings of a limb without those that it bends less than `most` at, or
/// grows thinner at.
fn straightened(line: &[(V3, f32)], most: f32) -> Vec<(V3, f32)> {
    let mut kept: Vec<(V3, f32)> = line.first().copied().into_iter().collect();
    let mut from = 0;
    while from + 1 < line.len() {
        let straight = |to: usize| {
            let (a, b) = (line[from], line[to]);
            let way = sub(b.0, a.0);
            let long = dot(way, way).max(1.0e-9);
            line[from + 1..to].iter().all(|(p, r)| {
                let d = sub(*p, a.0);
                let t = dot(d, way) / long;
                let off = sub(d, scale(way, t));
                let thick = a.1 + (b.1 - a.1) * t;
                dot(off, off) < most * most && (thick - r).abs() < 0.25 * most
            })
        };
        let mut to = from + 1;
        while to + 1 < line.len() && straight(to + 1) {
            to += 1;
        }
        kept.push(line[to]);
        from = to;
    }
    kept
}

/// A tree's forms at the client: its wood at each [`Fine`], its twigs at the two
/// plainer ones, and the twigs once more a part at a time, for near by and for
/// between two of them.
#[derive(Default)]
pub struct Forms {
    models: [Option<Form>; MODELS],
    /// How low and how high its corners go, when some are there.
    fills: Option<(V3, V3)>,
    /// How many of its models are made, and the one that is being made, with
    /// how many of its twigs are in it.
    built: usize,
    making: Option<(RawModel, usize)>,
    /// All of it as one, where a place asks for that ([`Grown::simplest`]).
    pub(crate) plain: Option<Form>,
}

/// How many models a tree is: wood, all twigs, and then the parts, each with its
/// three forms; and how many twigs are laid out in a frame.
const MODELS: usize = PART + 3 * PARTS;
const LEAVES: usize = 3;
const PART: usize = 5;
const TWIGS: usize = 1_300;
/// From what share of the distance to where it begins to go over into its last
/// form a tree is no longer as fine as it can be, and from what share it is all
/// the middle one.
const MIDDLE: (f32, f32) = (0.35, 0.6);
/// How much further off a tree is taken to be, metres, when only its shadow is
/// seen.
const SHADE: f32 = 7.0;

/// How far the wind may take the top of one, metres.
const SWAYS: f32 = 0.3;

impl Forms {
    /// One that is a model near and another far off, and no tree.
    pub fn two(near: Form, far: Form, block: Block) -> Self {
        let mut models = [None; MODELS];
        (models[0], models[1], models[2]) = (Some(near), Some(near), Some(far));
        let (mid, half) = block;
        Forms {
            models,
            fills: Some((sub(mid, half), add(mid, half))),
            built: MODELS,
            ..Self::default()
        }
    }

    /// Some more of them, as much as a frame has room for; true when all are
    /// there.
    pub fn grows(&mut self, tree: &Grown) -> Result<bool, VyError> {
        const FINE: [Fine; 3] = [Fine::Near, Fine::Mid, Fine::Far];
        let mut left = TWIGS;
        while self.built < MODELS {
            let k = self.built;
            let (fine, part, room) = match k {
                0..LEAVES => (FINE[k], None, 0),
                LEAVES..PART => (FINE[k - LEAVES + 1], None, PARTS),
                _ => (FINE[(k - PART) % 3], Some((k - PART) / 3), 1),
            };
            let (mut m, mut done) = match self.making.take() {
                Some(making) => making,
                None if left < TWIGS / 4 => return Ok(false),
                None => (tree.room(fine, room), 0),
            };
            if k < LEAVES {
                tree.wood(&mut m, fine);
                left = left.saturating_sub(TWIGS / 4 + m.vertices() / 8);
            } else {
                let took = tree.some(&mut m, fine, part, (done, left));
                done += took;
                left -= took;
                if done < tree.count(fine, part) {
                    self.making = Some((m, done));
                    return Ok(false);
                }
            }
            // A bush has no limb that is seen far off.
            if m.triangles() > 0 {
                let bytes = m.to_bytes();
                self.models[k] = Some((m3::upload(&bytes)?, fuel(m.triangles())));
                // (Its parts are in the same place as all of them.)
                if k < PART {
                    self.holds(&bytes);
                }
            }
            self.built += 1;
        }
        Ok(true)
    }

    /// Makes it as one model as well, for where many stand close.
    /// `thick` is where they stand so close that nobody sees one by itself.
    pub fn simplifies(&mut self, tree: &Grown, thick: bool) -> Result<(), VyError> {
        let m = if thick {
            tree.simplest()
        } else {
            tree.sparer()
        };
        let bytes = m.to_bytes();
        self.plain = Some((m3::upload(&bytes)?, fuel(m.triangles())));
        self.holds(&bytes);
        Ok(())
    }

    /// Whether all of its models are made.
    pub fn whole(&self) -> bool {
        self.built == MODELS
    }

    /// Its box holds the corners of this model too.
    fn holds(&mut self, model: &[u8]) {
        let (mid, half) = sight::block(model);
        let (mut low, mut high) = (sub(mid, half), add(mid, half));
        if let Some((a, b)) = self.fills {
            for k in 0..3 {
                (low[k], high[k]) = (low[k].min(a[k]), high[k].max(b[k]));
            }
        }
        self.fills = Some((low, high));
    }

    /// The box round all of its forms, for [`vy_sdk::sight::moved_block`], with
    /// room for the wind to take it a little to the side.
    pub fn block(&self) -> Block {
        let (low, high) = self.fills.unwrap_or_default();
        let (mid, half) = boxed(low, sub(high, low));
        (mid, add(half, [SWAYS; 3]))
    }

    /// Which of its models to draw `off` metres away, when it begins to go over
    /// into its last form at `from` and has gone over at `to`. Between two forms
    /// each part of its twigs goes over at a distance of its own.
    pub fn each(&self, off: f32, over: (f32, f32), draw: &mut dyn FnMut(usize, Form)) {
        seen_from(off, over, &mut |k| {
            if let Some(form) = self.models[k] {
                draw(k, form);
            }
        });
    }
}

/// The trees that are seen, gathered by model: one call for all that have the
/// same costs far less than one each.
pub struct Grove {
    /// For each sort of tree each of its models, and last the plain one.
    beds: Vec<Vec<Instance>>,
}

impl Grove {
    const EACH: usize = MODELS + 1;

    /// One with room for so many sorts of tree, and none there yet.
    pub fn new(sorts: usize) -> Self {
        Grove {
            beds: vec![Vec::new(); Self::EACH * sorts],
        }
    }

    /// One of sort `k` stands `off` metres away: see [`Forms::each`]. Of one that
    /// is not seen itself only the shadow is: nobody can tell its folded twigs
    /// from flat ones there, nor, a little way off, all of them from fewer.
    pub fn stands(
        &mut self,
        k: usize,
        forms: &Forms,
        off: f32,
        (over, seen): ((f32, f32), bool),
        one: Instance,
    ) {
        let near = MIDDLE.1 * over.0;
        let off = match seen {
            true => off,
            false if off < near => near,
            false => off + SHADE,
        };
        if let Some(beds) = self.beds.get_mut(Self::EACH * k..Self::EACH * (k + 1)) {
            forms.each(off, over, &mut |k, _| beds[k].push(one));
        }
    }

    /// One of sort `k` stands so far off that it is one plain model, if it has
    /// one: if not it is as it is far off.
    pub fn plainly(&mut self, k: usize, forms: &Forms, one: Instance) {
        if forms.plain.is_none() {
            self.stands(k, forms, f32::MAX, ((1.0, 2.0), true), one);
        } else if let Some(bed) = self.beds.get_mut(Self::EACH * k + MODELS) {
            bed.push(one);
        }
    }

    /// Draws them all. `sort` says the forms of one and its picture, and what
    /// it costs is spent of `thrift`.
    pub fn draws<'a>(
        &self,
        f: &mut Frame,
        thrift: &mut Thrift,
        sort: impl Fn(usize) -> Option<(&'a Forms, ResourceId)>,
    ) -> Result<(), VyError> {
        for (k, instances) in self.beds.iter().enumerate().filter(|b| !b.1.is_empty()) {
            let Some((forms, image)) = sort(k / Self::EACH) else {
                continue;
            };
            let form = forms.models.get(k % Self::EACH).unwrap_or(&forms.plain);
            let Some((id, fuel)) = *form else { continue };
            thrift.spends(THING + (fuel + INSTANCE) * instances.len() as f32);
            f.many(
                id,
                &Many {
                    image: Some(image),
                    gloss: 0.12,
                    unlit: false,
                    casts: true,
                    receives: true,
                    lined: false,
                    instances,
                },
            )?;
        }
        Ok(())
    }
}

/// The models of [`Forms`] that are a whole tree `off` metres away.
fn seen_from(off: f32, (from, to): (f32, f32), one: &mut dyn FnMut(usize)) {
    let over = |from: f32, to: f32| ((off - from) / (to - from).max(1.0e-3)).clamp(0.0, 1.0);
    let plainer = [over(MIDDLE.0 * from, MIDDLE.1 * from), over(from, to)];
    // How plain what goes over so far on the way is: 0 to 2.
    let form = |goes: f32| plainer.iter().filter(|v| **v > goes).count();
    one(form(0.5));
    if plainer[1] >= 1.0 {
        one(LEAVES + 1);
    } else if plainer[0] >= 1.0 && plainer[1] <= 0.0 {
        one(LEAVES);
    } else {
        for k in 0..PARTS {
            one(PART + 3 * k + form((k as f32 + 0.5) / PARTS as f32));
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// A trunk of three rings and twelve twigs.
    fn tree() -> Vec<u8> {
        let mut b = Vec::new();
        for v in [0xFFFF_0001u32, 1, 3, 12] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        let head = [
            -1.0f32, 0.0, -1.0, 2.0, 4.0, 2.0, 0.2, 0.5, 0.2, 1.0, 0.05, 0.5, 2.0, 2.0, 2.0, 2.0,
        ];
        for v in head {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[3, 8, 200, 0]);
        for k in 0..3u16 {
            for v in [32_768, 30_000 * k, 32_768, 65_535 - 20_000 * k] {
                b.extend_from_slice(&u16::to_le_bytes(v));
            }
        }
        for k in 0..12u16 {
            for v in [5_000 * k, 60_000, 32_768] {
                b.extend_from_slice(&u16::to_le_bytes(v));
            }
            b.extend_from_slice(&[127, 0, 0, 0, 0, 0, 255, 100, 20, 25]);
            b.extend_from_slice(&[200, 200, 200, (k % 2) as u8]);
        }
        b
    }

    #[test]
    fn a_tree_has_all_of_itself_near_and_some_of_it_far_off() {
        let b = tree();
        let tree = Grown::read(&b).expect("a tree");
        let mut near = tree.room(Fine::Near, PARTS);
        tree.leaves(&mut near, Fine::Near, None);
        assert_eq!((near.vertices(), near.triangles()), (12 * 6, 12 * 4));
        let mut mid = tree.room(Fine::Mid, PARTS);
        tree.leaves(&mut mid, Fine::Mid, None);
        assert_eq!((mid.vertices(), mid.triangles()), (12 * 4, 12 * 2));
        let mut far = tree.room(Fine::Far, PARTS);
        tree.leaves(&mut far, Fine::Far, None);
        assert_eq!((far.vertices(), far.triangles()), (6 * 4, 6 * 2));
        // And as one model, a trunk with a third of those.
        let one = tree.simplest();
        assert!(one.triangles() > 4 && one.triangles() < 2 * 16 + 6 * 2);
        // One that stands alone has its whole top, however few it is made of.
        assert_eq!(tree.sparer().triangles() - one.triangles(), 2 * (6 - 2));
        // The parts are all of it, once each.
        let parts: usize = (0..PARTS)
            .map(|k| {
                let mut m = tree.room(Fine::Near, 1);
                tree.leaves(&mut m, Fine::Near, Some(k));
                m.vertices()
            })
            .sum();
        assert_eq!(parts, near.vertices());
        let mut wood = tree.room(Fine::Near, 0);
        tree.wood(&mut wood, Fine::Near);
        assert_eq!((wood.vertices(), wood.triangles()), (3 * 9, 2 * 16));
        // Its trunk is straight and thins evenly: one ring less.
        let mut wood = tree.room(Fine::Mid, 0);
        tree.wood(&mut wood, Fine::Mid);
        assert_eq!((wood.vertices(), wood.triangles()), (2 * 9, 16));
    }

    /// A limb keeps its ends and each of its bends, and nothing else.
    #[test]
    fn a_limb_is_straightened_where_it_is_straight() {
        let ring = |x: f32, y: f32, r: f32| ([x, y, 0.0], r);
        let line: Vec<(V3, f32)> = (0..9)
            .map(|k| ring(0.3 * (k as f32 - 4.0).max(0.0), 0.5 * k as f32, 0.1))
            .collect();
        let kept = straightened(&line, 0.03);
        assert_eq!(kept, [line[0], line[4], line[8]]);
        // One that swells in the middle keeps that.
        let thick = [
            ring(0.0, 0.0, 0.1),
            ring(0.0, 1.0, 0.2),
            ring(0.0, 2.0, 0.1),
        ];
        assert_eq!(straightened(&thick, 0.03).len(), 3);
        assert_eq!(straightened(&line[..1], 0.03).len(), 1);
        assert!(straightened(&[], 0.03).is_empty());
    }

    /// However far off it is, each twig is drawn once, in one form, and it never
    /// grows finer again further off.
    #[test]
    fn a_tree_goes_over_a_part_at_a_time() {
        let mut before = [0; 1 + PARTS];
        for step in 0..300 {
            let mut now = [usize::MAX; 1 + PARTS];
            let mut puts = |k: usize, form: usize| {
                assert_eq!(now[k], usize::MAX, "twice at {step}");
                now[k] = form;
            };
            seen_from(0.1 * step as f32, (14.0, 23.0), &mut |k| match k {
                0..LEAVES => puts(0, k),
                LEAVES..PART => (0..PARTS).for_each(|i| puts(1 + i, k - LEAVES + 1)),
                _ => puts(1 + (k - PART) / 3, (k - PART) % 3),
            });
            let goes: usize = now.iter().zip(before).map(|(a, b)| a - b).sum();
            assert!(goes <= 2, "{now:?} after {before:?}");
            before = now;
        }
        assert_eq!(before, [2; 1 + PARTS]);
    }

    #[test]
    fn what_is_cut_short_is_no_tree() {
        let b = tree();
        assert!(Grown::read(&b[..b.len() - 1]).is_none());
        assert!(Grown::read(&[]).is_none());
        assert!(Grown::read(&[0; 200]).is_none());
    }

    #[test]
    fn a_pack_tells_its_models_apart() {
        let mut b = Vec::new();
        for v in [2u32, 1, 2, 4, 8, 4] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[1; 4]);
        b.extend_from_slice(&[2; 8]);
        b.extend_from_slice(&[3; 4]);
        let pack = Pack::new(b);
        assert_eq!(pack.len(), 3);
        assert_eq!(pack.get(1), Some((1, &[2u8; 8][..])));
        assert_eq!(pack.get(2), Some((1, &[3u8; 4][..])));
        assert_eq!(pack.get(3), None);
        assert!(Pack::new(Vec::new()).is_empty());
    }
}
