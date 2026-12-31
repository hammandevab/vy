//! What the hill looks like. Where things stand is the rules' to say
//! (`rules::hill`): here they get their models and the ground its pictures.

use alloc::vec::Vec;
use core::cell::RefCell;
use rules::hill::{self, height};
use vy_sdk::figure::{Body, Things};
use vy_sdk::follow::{Shape, Veil};
use vy_sdk::m3::{
    self, Air, Cut, Glass, Instance, Many, Matter, Mesh, Mirror, Model, ModelId, Relief, Sheer,
    Water, Wind,
};
use vy_sdk::math::{cos, floor, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::res;
use vy_sdk::shapes::{cuboid, grid, lathe, ring};
use vy_sdk::sight::{self, Sight};
use vy_sdk::space::{chance, place, place_sized, stretch, M34, TAU, V3};
use vy_sdk::store::Store;

use crate::sky::{self, Sky};
use crate::{
    CLIFF, EARTH, GRASS, LOW_FILE, MARK_FILE, PLANTS, PLANTS_FILE, ROCKS_FILE, SAND, SHALLOWS,
    SKY_IMAGES, STONES_FILE, WOOD_FILE,
};

/// The sea in rings from the shore out: how far out each goes, metres, and
/// the water's colour there.
const SEA: [(f32, V3); 6] = [
    (10.0, [0.0240, 0.0620, 0.0720]),
    (20.0, [0.0215, 0.0580, 0.0690]),
    (38.0, [0.0190, 0.0540, 0.0660]),
    (70.0, [0.0170, 0.0505, 0.0630]),
    (120.0, [0.0155, 0.0475, 0.0605]),
    (600.0, [0.0140, 0.0450, 0.0580]),
];
/// In how many goes the sea and what stands in it are built.
const ROUNDS: u32 = 3;
const STREWS: u32 = 1;
/// How much of the files of the place is handed to the client in a frame, bytes.
const PORTION: usize = 110_000;
/// The ground's coats in the order `mark.bin` has them: the picture of each,
/// its colour and how it shines.
/// The coats that are bodies and throw shadows: the ground, and the cliffs.
const BODIES: [usize; 2] = [0, 5];
const COATS: [(ResourceId, f32, f32); 6] = [
    (GRASS, 1.0, 0.04),
    (CLIFF, 1.15, 0.10),
    (EARTH, 1.3, 0.05),
    (EARTH, 1.3, 0.05),
    (SAND, 1.3, 0.08),
    (CLIFF, 1.15, 0.10),
];
/// A point of the rules' ground, `y` over it.
pub(crate) fn on(p: [f32; 2], y: f32) -> V3 {
    [p[0], height(p) + y, p[1]]
}

/// The sorts of things there are a model for, by the store's names.
const SORTS: [&str; 1] = ["fyr"];
/// What grows is drawn and left out by squares, this wide and so many each
/// way: `skriv` in `smide/kullen.py` has the same numbers.
const SQUARE: f32 = 2.6;
const SQUARES: usize = 26;
/// How much there is of each sort so far off, how wide and high each is then,
/// its form, and how much of it still has the form before: a bed goes over from
/// one form to the next plant by plant, and not all of it in one step.
/// `FADES` steps to a metre, worked out once.
type Fade = [(f32, f32, f32, usize, f32); LOW.len()];
const FADES: f32 = 5.0;
fn fade(d: f32) -> Fade {
    LOW.map(|(first, second, gone)| {
        let left = ((gone - d) / (gone - first)).clamp(0.0, 1.0);
        let share = left * (0.06 + 0.94 * left * left);
        // Over from a sixth before the bound to a sixth after it.
        let gone_over = |at: f32| ((d / at - 0.84) / 0.32).clamp(0.0, 1.0);
        let (one, two) = (gone_over(first), gone_over(second));
        let (form, still) = if two > 0.0 {
            (2, 1.0 - two)
        } else {
            (1, 1.0 - one)
        };
        (
            share,
            1.35 - 0.35 * share,
            1.15 - 0.15 * share,
            form,
            still * share,
        )
    })
}

/// What is low and grows or lies on the ground, in the order of `orter.bin`:
/// to how far off it has its first form and its second, and where the last
/// of it is gone, metres; and whether it is in the picture that sways.
const LOW: [(f32, f32, f32); 11] = [
    (5.5, 14.0, 44.0),
    (6.5, 16.0, 50.0),
    (5.5, 13.0, 46.0),
    (8.0, 20.0, 50.0),
    (8.0, 20.0, 42.0),
    (6.0, 16.0, 42.0),
    (6.0, 14.0, 34.0),
    (6.0, 13.0, 26.0),
    (5.0, 11.0, 24.0),
    (5.0, 9.0, 15.0),
    (6.0, 12.0, 22.0),
];
const FORMS: usize = 3;
/// How many of one sort go in one part of the list.
const BED: usize = 1000;

/// The marks on the ground, [`World::mark`].
pub(crate) const FAN: usize = 0;
pub(crate) const EDGE: usize = 1;
pub(crate) const RING: usize = 2;

/// A piece of wall: how long it is, how high, and which stand in each wall,
/// from the end that stands to the one that has fallen.
const PIECE: V3 = [1.8, 2.92, 0.7];
const PIECED: [&[usize]; 3] = [&[0, 1, 0, 2], &[1, 2], &[0, 2]];

/// What is of stone, in the order of `sten.bin`: two blocks, two crags and
/// three pieces of wall, each whole, plain and plainest; and their pictures.
const BLOCK: usize = 0;
const CRAG: usize = 2;
const WALL: usize = 4;
const ROCKS: [ResourceId; 7] = [
    crate::STONE,
    crate::STONE,
    crate::CRAG,
    crate::CRAG,
    crate::WALL,
    crate::WALL,
    crate::WALL,
];
/// How large a stone is in the window when it has its whole form and its plain
/// one, when it is left out, and how large one is whose shadow is followed
/// from beside it: pixels, and metres.
const WHOLE: f32 = 64.0;
const PLAIN: f32 = 26.0;
const SPECK: f32 = 10.0;
const SHADES: f32 = 0.6;

/// The sorts of trees in the order of `trad.bin`, and which the rules' trees
/// are of.
const OAK: usize = 0;
const BIRCH: usize = 1;
const ROWAN: usize = 2;
const PINE: usize = 3;
const FIR: usize = 4;
const WOODS: [ResourceId; 9] = [
    crate::OAK,
    crate::GOLD,
    crate::ROWAN,
    crate::PINE,
    crate::FIR,
    // Brushwood, and then what lies: a trunk, a stump and driftwood.
    crate::GOLD,
    crate::PINE,
    crate::OAK,
    crate::GOLD,
];
/// Those of the wood after the trees that stand up: brushwood and stumps.
const STANDS: [usize; 2] = [5, 7];
const TREES: [usize; hill::TREES.len()] = [
    OAK, ROWAN, BIRCH, BIRCH, BIRCH, PINE, PINE, OAK, ROWAN, PINE, FIR, FIR, FIR, OAK, BIRCH, BIRCH,
];
/// From how far off a tree has its plain form.
const COARSE: f32 = 21.0;

/// What a thing is drawn with: a body of the store, or a tree or a stone by
/// its place among theirs, where, and its colour.
enum Drawn {
    Body(Things<'static>),
    Tree(usize, M34, V3),
    Stone(usize, M34, V3),
}

/// Something that stands on the hill, and that may stand in the way: what it
/// is drawn with, and the plain form the eye's way is tried against.
struct Thing {
    drawn: Drawn,
    at: V3,
    /// Which plain form, and where.
    form: Option<(usize, M34)>,
    /// One the rules have nothing of is left out when the eye's way to the
    /// hero goes this near its middle; 0 for never.
    yields: f32,
    /// It is seen or not as the one before it: the rest of a wall.
    joins: bool,
}

#[derive(Default)]
pub(crate) struct World {
    /// What is still to be handed over of the file that is open: its bytes,
    /// and where each model lies in it; and how many files are done.
    open: Option<(Vec<u8>, Vec<Lies>)>,
    opened: usize,
    opening: Opening,
    /// The ground, a square of a coat at a time, and the ball round each.
    ground: Vec<(usize, ModelId, Ball)>,
    sky: Sky,
    /// The water in its rings ([`SEA`]).
    sea: Vec<ModelId>,
    shallow: Option<ModelId>,
    /// The plain forms: a tree, a stone, and a wall a metre each way.
    forms: Vec<Shape>,
    things: Vec<Thing>,
    /// Stones that only are seen: small ones, and those in the steep places.
    rocks: Vec<(usize, M34, V3, Ball)>,
    /// Brushwood, and trunks and stumps that lie: as `rocks`, of the wood.
    wild: Vec<(usize, M34, V3)>,
    /// What grows, a square of the hill after the other, with its sort and
    /// its turn when only a share of them is seen; where each square begins.
    plants: Vec<(Instance, u8, f32)>,
    squares: Vec<usize>,
    /// The middle of each square, a little over the ground.
    middles: Vec<V3>,
    fades: Vec<Fade>,
    /// What is drawn of each form this time; kept, so that the lists need not
    /// grow anew in every frame.
    beds: RefCell<Vec<Vec<Instance>>>,
    /// The file it is read from, and how many of it are read.
    sown: Option<(Vec<u8>, usize)>,
    /// Its forms, three of each sort.
    low: Vec<ModelId>,
    /// The trees' forms: for each sort two trees, each near and far off.
    wood: Vec<(ModelId, Ball)>,
    /// The stones' forms, each whole, plain and plainest.
    stones: Vec<(ModelId, Ball)>,
    /// On the ground: a fan as wide as a guard's blow, its edge, and a ring.
    marks: [Option<ModelId>; 3],
    built: u32,
}

/// How many frames it takes.
pub(crate) const STEPS: u32 = 5 + ROUNDS + STREWS + STAND + sky::STEPS as u32;
/// How much of what grows is read in a frame.
const SOWS: usize = 2400;
/// How many things the rules have: one a frame, since each goes through its
/// model to find how far it reaches.
const STAND: u32 = (hill::TREES.len() + hill::STONES.len() + hill::WALLS.len()) as u32 + 1;

/// The ball round a model: its middle, and how far from it any corner is.
type Ball = (V3, f32);
/// Which sort a model in a file is of, where it begins and where it ends.
type Lies = (usize, usize, usize);

/// Where each model lies in a file of many (`packa` in `smide/plats.py`): a
/// number for how many coats or sorts, one for how many models each has, one
/// for how long each is, and then the models. Which coat, from, and to.
fn packed(bytes: &[u8]) -> Vec<Lies> {
    let word = |k: usize| {
        let b = bytes
            .get(4 * k..4 * k + 4)
            .and_then(|b| b.first_chunk::<4>());
        b.map_or(0, |b| u32::from_le_bytes(*b) as usize)
    };
    let coats = word(0).min(64);
    let all: usize = (1..=coats).map(word).sum();
    let (mut at, mut k) = (4 * (1 + coats + all), 1 + coats);
    let mut found = Vec::with_capacity(all);
    for coat in 0..coats {
        for _ in 0..word(1 + coat) {
            found.push((coat, at, at + word(k)));
            (at, k) = (at + word(k), k + 1);
        }
    }
    found
}

/// How many corners are opened in a frame.
const CORNERS: usize = 9_000;

/// A model out of such a file on its way to the client. In the file a corner
/// is sixteen bytes (`modell` in `smide/plats.py`): where it is and its place
/// in the picture as shares of a box, its normal folded into two bytes, and
/// its colour. The client takes thirty-six (SPEC-D.5.1).
#[derive(Default)]
struct Opening {
    out: Vec<u8>,
    done: usize,
}

impl Opening {
    /// Some more of the model `b`; the model and the ball round it when all
    /// of it is over.
    fn goes_on(&mut self, b: &[u8]) -> Result<Option<(ModelId, Ball)>, VyError> {
        const HEAD: usize = 48;
        const TIGHT: usize = 16;
        let (Some(counts), Some(head)) = (b.get(..8), b.get(8..HEAD)) else {
            return Err(VyError::Resource);
        };
        let n = u32::from_le_bytes([counts[0], counts[1], counts[2], counts[3]]) as usize;
        let turns = u32::from_le_bytes([counts[4], counts[5], counts[6], counts[7]]) as usize;
        let mut h = [0.0f32; 10];
        for (v, w) in h.iter_mut().zip(head.chunks_exact(4)) {
            *v = f32::from_le_bytes([w[0], w[1], w[2], w[3]]);
        }
        let end = HEAD + TIGHT * n;
        let (Some(corners), Some(order)) = (b.get(HEAD..end), b.get(end..end + 2 * turns)) else {
            return Err(VyError::Resource);
        };
        if self.done == 0 {
            self.out = Vec::with_capacity(8 + 36 * n + 2 * turns);
            self.out.extend_from_slice(counts);
        }
        let k = 1.0 / 65_535.0;
        let (wide, high) = ([k * h[3], k * h[4], k * h[5]], [k * h[8], k * h[9]]);
        let to = (self.done + CORNERS).min(n);
        for c in corners[TIGHT * self.done..TIGHT * to].chunks_exact(TIGHT) {
            let word = |a: u8, b: u8| f32::from(u16::from_le_bytes([a, b]));
            let (x, z) = (f32::from(c[10] as i8), f32::from(c[11] as i8));
            let y = 127.0 - x.abs() - z.abs();
            let under = (-y).max(0.0);
            let back = |v: f32| if v >= 0.0 { v - under } else { v + under };
            let (x, z) = (back(x), back(z));
            let l = 1.0 / sqrt(x * x + y * y + z * z).max(1.0e-6);
            let v = [
                h[0] + wide[0] * word(c[0], c[1]),
                h[1] + wide[1] * word(c[2], c[3]),
                h[2] + wide[2] * word(c[4], c[5]),
                x * l,
                y * l,
                z * l,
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
        let id = m3::upload(&self.out)?;
        *self = Opening::default();
        let half = [0.5 * h[3], 0.5 * h[4], 0.5 * h[5]];
        let mid = [h[0] + half[0], h[1] + half[1], h[2] + half[2]];
        let r = sqrt(half[0] * half[0] + half[1] * half[1] + half[2] * half[2]);
        Ok(Some((id, (mid, r))))
    }
}

fn upload(m: &Model) -> Result<ModelId, VyError> {
    m3::upload(&m.to_bytes())
}

/// Even noise, 0 to 1.
pub(crate) fn noise(x: f32, y: f32, k: u32) -> f32 {
    let (i, j) = (floor(x), floor(y));
    let ease = |v: f32| v * v * (3.0 - 2.0 * v);
    let (u, v) = (ease(x - i), ease(y - j));
    let at = |a: f32, b: f32| chance((i + a) as i32 as u32, (j + b) as i32 as u32, k);
    let low = at(0.0, 0.0) + (at(1.0, 0.0) - at(0.0, 0.0)) * u;
    let high = at(0.0, 1.0) + (at(1.0, 1.0) - at(0.0, 1.0)) * u;
    low + (high - low) * v
}

/// How far `p` is from the way from `a` to `b`, seen from above.
fn beside(p: V3, a: V3, b: V3) -> f32 {
    let (dx, dz) = (b[0] - a[0], b[2] - a[2]);
    let u = ((p[0] - a[0]) * dx + (p[2] - a[2]) * dz) / (dx * dx + dz * dz).max(1e-6);
    let u = u.clamp(0.0, 1.0);
    long([a[0] + u * dx - p[0], a[2] + u * dz - p[2]])
}

fn long(p: [f32; 2]) -> f32 {
    sqrt(p[0] * p[0] + p[1] * p[1])
}

/// The shore at the turn `a` (0 at +z, towards +x), `o` metres out of it.
fn off_shore(a: f32, o: f32) -> [f32; 2] {
    let d = [sin(a), cos(a)];
    let r = hill::shore(d) + o;
    d.map(|v| v * r)
}

/// How far out the `k`th ring of the sea goes at the turn `a`: none of them
/// is a line along the shore.
fn reach(k: usize, a: f32) -> f32 {
    let (d, far) = ([sin(a), cos(a)], SEA[k].0);
    if k + 1 == SEA.len() {
        return far;
    }
    let n = |f: f32, seed: u32| noise(f * d[0] + 40.0, f * d[1] + 40.0, seed);
    far * (0.66 + 0.68 * (0.6 * n(9.0, 17 + k as u32) + 0.4 * n(26.0, 27)))
}

/// The `k`th ring of the sea ([`SEA`]), flat, about the island.
fn ring_of_sea(k: usize) -> Model {
    let mut m = Model::new();
    let last = k + 1 == SEA.len();
    grid(&mut m, 200, if last { 6 } else { 1 }, |u, v| {
        let a = TAU * u;
        // The first goes in under the sand.
        let from = if k == 0 { -1.4 } else { reach(k - 1, a) };
        let o = from + (reach(k, a) - from) * if last { v * v } else { v };
        let p = off_shore(a, o);
        ([p[0], 0.0, p[1]], [0.0, 1.0, 0.0], [0.0; 2], [255; 3])
    });
    m
}

/// How far out the bottom is seen.
const SHALLOW: f32 = 12.0;

/// The shallow water, which lies over the sea ([`SHALLOWS`]): the sand and
/// the green over it, and the foam. The image has more of what is near.
fn shallow() -> Model {
    let mut m = Model::new();
    grid(&mut m, 200, 10, |u, v| {
        // The first row lies in under the sand; the sea's edge is a little
        // within `shore`, where the ground is round.
        let v = (10.0 * v - 1.0) / 9.0;
        let p = off_shore(
            TAU * u,
            if v < 0.0 {
                -1.1
            } else {
                SHALLOW * v * v - 0.42
            },
        );
        let at = [22.0 * u, 0.004 + 0.992 * v.max(0.0)];
        ([p[0], 0.0, p[1]], [0.0, 1.0, 0.0], at, [255; 3])
    });
    m
}

/// The plain form of a tree of size 1: its trunk and its crown.
fn tree() -> Model {
    let mut m = Model::new();
    let r = hill::TRUNK;
    lathe(
        &mut m,
        [0.0; 3],
        &[(-0.4, r, [0; 3]), (3.4, 0.7 * r, [0; 3])],
        6,
        0.0,
    );
    lathe(
        &mut m,
        [0.0; 3],
        &[(3.6, 0.6, [0; 3]), (5.2, 2.2, [0; 3]), (8.6, 0.0, [0; 3])],
        7,
        0.0,
    );
    m
}

/// The plain form of a stone of radius 1.
fn stone() -> Model {
    let mut m = Model::new();
    grid(&mut m, 8, 5, |u, v| {
        let (up, round) = (0.5 * TAU * v, TAU * u);
        let n = [sin(up) * cos(round), cos(up), sin(up) * sin(round)];
        ([n[0], 0.72 * n[1] + 0.25, n[2]], n, [u, v], [0; 3])
    });
    m
}

/// `m` leaned the way the ground does at `p`.
fn leaned(mut m: M34, p: [f32; 2]) -> M34 {
    let e = 0.5;
    let y = height(p);
    let sx = (height([p[0] + e, p[1]]) - y) / e;
    let sz = (height([p[0], p[1] + e]) - y) / e;
    for k in 0..3 {
        m[4 + k] += sx * m[k] + sz * m[8 + k];
    }
    m
}

/// `m` made `s` times as large, a number for each of its own ways.
fn sized(mut m: M34, s: V3) -> M34 {
    for row in 0..3 {
        for k in 0..3 {
            m[row * 4 + k] *= s[k];
        }
    }
    m
}

impl World {
    /// The next piece of it; true when there is no more to build.
    #[inline(never)]
    pub(crate) fn builds(&mut self, store: &Store) -> Result<bool, VyError> {
        const FORMS: u32 = 3;
        const AROUND: u32 = FORMS + ROUNDS;
        const ROCKS: u32 = AROUND + STREWS;
        const STANDS: u32 = ROCKS + STAND;
        const HEAVEN: u32 = STANDS + sky::STEPS as u32;
        const SOWN: u32 = HEAVEN + 1;
        match self.built {
            0 => {
                if !self.lies()? {
                    return Ok(false);
                }
            }
            1 => {
                // The guards' map of the hill is made here, and not in the
                // frame when the first of them has somebody to go to.
                hill::WAYS.get();
            }
            2 => {
                let mut wall = Model::new();
                cuboid(&mut wall, [-1.0, 0.0, -1.0], [1.0; 3], [0; 3], 0.0);
                self.forms = [tree(), stone(), wall]
                    .iter()
                    .map(|m| Shape::of(&m.to_bytes()))
                    .collect();
            }
            k if k < AROUND => self.surrounds(k - FORMS)?,
            k if k < ROCKS => self.strewn()?,
            k if k < STANDS => self.stands(store, (k - ROCKS) as usize)?,
            k if k < HEAVEN => self.sky.builds()?,
            k if k < SOWN => {
                if !self.grows()? {
                    return Ok(false);
                }
            }
            k if k < STEPS => {
                for (from, half, round) in [(0.15, 1.1, 24), (0.965, 1.1, 24), (0.9, 0.0, 40)] {
                    let mut m = Model::new();
                    let to = if half > 0.0 { half } else { TAU };
                    ring(&mut m, from, -half, to, round, [255; 3]);
                    self.marks[self.built_marks()] = Some(upload(&m)?);
                }
            }
            _ => return Ok(true),
        }
        self.built += 1;
        Ok(self.built == STEPS)
    }

    /// Which of the marks is the next to be made.
    fn built_marks(&self) -> usize {
        self.marks.iter().take_while(|m| m.is_some()).count()
    }

    /// The ground, what grows on it and the trees, a portion at a time. True
    /// when all of it lies there.
    fn lies(&mut self) -> Result<bool, VyError> {
        const FILES: [ResourceId; 4] = [MARK_FILE, LOW_FILE, WOOD_FILE, STONES_FILE];
        let Some((bytes, left)) = &mut self.open else {
            let Some(file) = FILES.get(self.opened) else {
                return Ok(true);
            };
            let bytes = res::read(*file)?;
            let mut left = packed(&bytes);
            left.reverse();
            self.open = Some((bytes, left));
            return Ok(false);
        };
        let mut spent = 0;
        while let Some(&(sort, from, to)) = left.last() {
            if spent > 0 && spent + to - from > PORTION {
                return Ok(false);
            }
            let model = bytes.get(from..to).ok_or(VyError::Resource)?;
            let Some((id, ball)) = self.opening.goes_on(model)? else {
                return Ok(false);
            };
            match self.opened {
                0 => self.ground.push((sort, id, ball)),
                1 => self.low.push(id),
                2 => self.wood.push((id, ball)),
                _ => self.stones.push((id, ball)),
            }
            spent += to - from;
            left.pop();
        }
        self.open = None;
        self.opened += 1;
        Ok(false)
    }

    /// How much of it is there.
    pub(crate) fn share(&self) -> f32 {
        // The files are most of it.
        let left = self.open.as_ref().map_or(0.0, |(_, left)| {
            let had = [
                self.ground.len(),
                self.low.len(),
                self.wood.len(),
                self.stones.len(),
            ];
            let done = had.get(self.opened).copied().unwrap_or(0);
            done as f32 / (done + left.len()).max(1) as f32
        });
        0.15 * (self.opened as f32 + left) + 0.4 * self.built as f32 / STEPS as f32
    }

    /// The `which`th thing where the rules have it.
    fn stands(&mut self, store: &Store, which: usize) -> Result<(), VyError> {
        let body = |k: usize| -> Result<Body<'static>, VyError> {
            store.body(SORTS[k]).ok_or(VyError::Resource)
        };
        const STONY: usize = 100;
        let many = |n: usize, k: u32| chance(n as u32, k, 21);
        let mut put =
            |kind: usize, at: M34, tint: V3, form: Option<(usize, M34)>| -> Result<(), VyError> {
                let drawn = if kind < SORTS.len() {
                    Drawn::Body(Things::of(body(kind)?, alloc::vec![(at, tint)]))
                } else if kind >= STONY {
                    Drawn::Stone(kind - STONY, at, tint)
                } else {
                    Drawn::Tree(kind - SORTS.len(), at, tint)
                };
                self.things.push(Thing {
                    drawn,
                    at: [at[3], at[7], at[11]],
                    form,
                    yields: 0.0,
                    joins: kind >= STONY + WALL && form.is_none(),
                });
                Ok(())
            };
        let (trees, stones, walls) = (hill::TREES.len(), hill::STONES.len(), hill::WALLS.len());
        if let Some((n, (p, size))) = hill::TREES.iter().enumerate().nth(which) {
            let turn = 2.3 * n as f32;
            let k = 0.92 + 0.16 * many(n, 2);
            put(
                SORTS.len() + 4 * TREES[n] + 2 * (n % 2),
                place_sized(on(*p, -0.05), turn, *size),
                [k; 3],
                Some((0, place_sized(on(*p, 0.0), turn, *size))),
            )?;
        }
        if let Some((n, (p, wide))) = which
            .checked_sub(trees)
            .and_then(|k| hill::STONES.iter().enumerate().nth(k))
        {
            let turn = 1.7 * n as f32;
            let w = 1.62 * wide;
            put(
                STONY + BLOCK + n % 2,
                sized(place(on(*p, -0.22 * wide), turn), [w, 1.05 * w, 1.1 * w]),
                [0.95 + 0.1 * many(n, 5); 3],
                Some((1, place_sized(on(*p, 0.0), turn, *wide))),
            )?;
        }
        if let Some((n, (p, half))) = which
            .checked_sub(trees + stones)
            .and_then(|k| hill::WALLS.iter().enumerate().nth(k))
        {
            let lies = half[0] > half[1];
            let (turn, wide, deep) = if lies {
                (0.0, half[0], half[1])
            } else {
                (
                    if n == 1 { 0.25 * TAU } else { -0.25 * TAU },
                    half[1],
                    half[0],
                )
            };
            // Pieces side by side, whose courses go into each other.
            let pieces = PIECED[n % PIECED.len()];
            let long = 2.0 * wide / pieces.len() as f32;
            let whole = stretch(on(*p, -0.8), [half[0], hill::WALL_HIGH + 0.8, half[1]]);
            for (k, &kind) in pieces.iter().enumerate() {
                let along = (k as f32 + 0.5) * long - wide;
                let mid = on(*p, -0.25);
                let at = [
                    mid[0] + along * cos(turn),
                    mid[1],
                    mid[2] - along * sin(turn),
                ];
                let to = [
                    long / PIECE[0],
                    (hill::WALL_HIGH + 0.75) / PIECE[1],
                    2.0 * deep / PIECE[2],
                ];
                // The eye goes round the wall, not round each piece.
                let form = (k == 0).then_some((2, whole));
                put(
                    STONY + WALL + kind,
                    sized(place(at, turn), to),
                    [1.0; 3],
                    form,
                )?;
            }
        }
        if which == trees + stones + walls {
            put(0, place(on(hill::TOP, 0.0), 0.6), [1.0; 3], None)?;
        }
        Ok(())
    }

    /// The stones out of `stenar.bin` (`stenlista` in `smide/kullen.py`):
    /// twelve bytes each, for its form, its turn, where, how deep it sits, how
    /// large it is each way and how light.
    fn strewn(&mut self) -> Result<(), VyError> {
        let bytes = res::read(ROCKS_FILE)?;
        for b in bytes.chunks_exact(12) {
            let word = |k: usize| f32::from(u16::from_le_bytes([b[k], b[k + 1]]));
            let p = [2, 4].map(|k| word(k) * (72.0 / 65_535.0) - 36.0);
            let turn = TAU * f32::from(b[1]) / 256.0;
            let size = [b[8], b[9], b[10]].map(|v| 1.62 * f32::from(v) / 80.0);
            let m = sized(place(on(p, -0.001 * word(6)), turn), size);
            let tint = [f32::from(b[11]) / 128.0; 3];
            match usize::from(b[0]) {
                k if k < 10 => {
                    let ball = self.round(k % WALL, &m);
                    self.rocks.push((k % WALL, m, tint, ball));
                }
                // Wood: one of the two of its sort. What lies follows the slope.
                k => {
                    let one = 2 * usize::from(b[1] % 2);
                    let mut m = place_sized(on(p, 0.0), turn, size[0] / 1.62);
                    if !STANDS.contains(&(k - 10)) {
                        m = leaned(m, p);
                    }
                    self.wild.push((4 * (k - 10) + one, m, tint));
                }
            }
        }
        Ok(())
    }

    /// The sea and what stands in it: rocks off the shore, and land far off.
    fn surrounds(&mut self, which: u32) -> Result<(), VyError> {
        match which {
            0 => {
                let c = |n: u32, k: u32| chance(n, k, 33);
                for n in 0..46u32 {
                    let a = TAU * (n as f32 + 0.7 * c(n, 1)) / 46.0;
                    // In clusters, and none where one comes ashore.
                    let d = [sin(a), cos(a)];
                    let many = noise(2.2 * d[0] + 5.0, 2.2 * d[1] + 5.0, 14);
                    if many < 0.42 || d[1] < -0.9 {
                        continue;
                    }
                    let w = 1.1 + 2.7 * c(n, 3) * many;
                    let p = off_shore(a, hill::WADE + 0.8 + 0.95 * w + 3.5 * c(n, 2) * c(n, 6));
                    let foot = [p[0], hill::SEA - 0.45 * w, p[1]];
                    let at = sized(
                        place(foot, a + 1.2 * c(n, 4)),
                        [1.2 * w, (0.75 + 0.5 * c(n, 5)) * w, w],
                    );
                    let tint = [0.92 + 0.16 * c(n, 7); 3];
                    self.things.push(Thing {
                        drawn: Drawn::Stone(CRAG + n as usize % 2, at, tint),
                        at: foot,
                        form: None,
                        yields: 0.62 * w,
                        joins: false,
                    });
                }
            }
            1 => {
                for k in 0..SEA.len() {
                    self.sea.push(upload(&ring_of_sea(k))?);
                }
            }
            _ => self.shallow = Some(upload(&shallow())?),
        }
        Ok(())
    }

    /// Some more of what grows, out of `vaxter.bin`: how many each square
    /// has, and for each its sort, its turn, where, how large and its colour,
    /// in eleven bytes, the last for how high over the ground it
    /// stands, on a ledge of the cliff. True when all of it is there.
    fn grows(&mut self) -> Result<bool, VyError> {
        const EACH: usize = 11;
        const HEAD: usize = 2 * SQUARES * SQUARES;
        let Some((bytes, done)) = &mut self.sown else {
            let bytes = res::read(PLANTS_FILE)?;
            let mut at = 0;
            self.squares.push(0);
            let mid = |n: usize| (n as f32 + 0.5 - 0.5 * SQUARES as f32) * SQUARE;
            for k in 0..SQUARES * SQUARES {
                let p = [mid(k % SQUARES), mid(k / SQUARES)];
                self.middles.push(on(p, 0.3));
            }
            for b in bytes.get(..HEAD).unwrap_or_default().chunks_exact(2) {
                at += usize::from(u16::from_le_bytes([b[0], b[1]]));
                self.squares.push(at);
            }
            self.fades = (0..(50.0 * FADES) as usize)
                .map(|k| fade((k as f32 + 0.5) / FADES))
                .collect();
            self.plants.reserve_exact(at);
            self.sown = Some((bytes, 0));
            return Ok(false);
        };
        let rest = bytes.get(HEAD + EACH * *done..).unwrap_or_default();
        // Which square the first of them is in.
        let mut square = self.squares.partition_point(|&at| at <= *done) - 1;
        for (k, b) in rest.chunks_exact(EACH).take(SOWS).enumerate() {
            let k = *done + k;
            while self.squares.get(square + 1).is_some_and(|&at| at <= k) {
                square += 1;
            }
            // They come in no order: the first share of them is spread as all
            // are, and what is drawn of a square is its first share.
            let from = self.squares[square];
            let all = self.squares.get(square + 1).map_or(1, |to| to - from);
            let turn = (k - from) as f32 / all.max(1) as f32;
            let along =
                |a: u8, b: u8| f32::from(u16::from_le_bytes([a, b])) * (72.0 / 65_535.0) - 36.0;
            let p = [along(b[2], b[3]), along(b[4], b[5])];
            let size = 0.01 * f32::from(b[6]);
            let round = TAU * f32::from(b[1]) / 256.0;
            self.plants.push((
                Instance {
                    matrix: if b[10] > 0 {
                        place_sized(on(p, 0.005 * f32::from(b[10])), round, size)
                    } else {
                        leaned(place_sized(on(p, 0.0), round, size), p)
                    },
                    tint: [b[7], b[8], b[9]].map(|v| f32::from(v) / 110.0),
                },
                b[0].min(LOW.len() as u8 - 1),
                turn,
            ));
        }
        *done += SOWS;
        if self.plants.len() < *self.squares.last().unwrap_or(&0) && !rest.is_empty() {
            return Ok(false);
        }
        self.sown = None;
        Ok(true)
    }

    /// Which of them stand between the eye and `what`.
    pub(crate) fn veils(&self, veil: &mut Veil, dt: f32, eye: V3, what: V3) {
        let things: Vec<(M34, &Shape)> = self
            .things
            .iter()
            .filter_map(|t| t.form.map(|(k, at)| (at, &self.forms[k])))
            .collect();
        veil.step(dt, eye, what, &things);
    }

    pub(crate) fn meshes(&self, f: &mut Frame, sight: &Sight) -> Result<(), VyError> {
        vy_sdk::span!("ground");
        self.sky.meshes(f, &SKY_IMAGES)?;
        for (coat, id, (mid, r)) in &self.ground {
            let (image, tint, gloss) = COATS[*coat % COATS.len()];
            let shade = BODIES.contains(coat) && sight.sees_shadow(*mid, *r);
            if !(shade || sight.sees(*mid, *r)) {
                continue;
            }
            let mut mesh = Mesh::new(place([0.0; 3], 0.0));
            (mesh.image, mesh.gloss, mesh.tint) = (Some(image), gloss, [tint; 3]);
            // What lies on the ground throws no shadow of its own.
            mesh.casts = BODIES.contains(coat);
            f.mesh(*id, &mesh)?;
        }
        Ok(())
    }

    /// What the surfaces are made of: after the look, before what stands on it.
    pub(crate) fn matters(&self, f: &mut Frame, now: f32) -> Result<(), VyError> {
        vy_sdk::span!("matters, and then the figures");
        for (image, depth) in [
            (GRASS, 0.012),
            (EARTH, 0.05),
            (CLIFF, 0.06),
            (crate::OAK, 0.012),
            (crate::GOLD, 0.006),
            (crate::PINE, 0.010),
            (SAND, 0.03),
            (crate::STONE, 0.012),
            (crate::CRAG, 0.02),
            (crate::WALL, 0.02),
            (crate::BEACON, 0.01),
            (crate::HERO_IMAGE, 0.012),
            (crate::GUARD_IMAGE, 0.022),
            (crate::HERO_CLOTH, 0.012),
            (crate::GUARD_CLOTH, 0.022),
            (crate::SWORD_IMAGE, 0.004),
            (crate::MAUL_IMAGE, 0.012),
        ] {
            f.relief(&Relief { image, depth })?;
        }
        f.air(&Air {
            base: 2.0,
            falloff: 12.0,
        })?;
        for (image, map) in [
            (crate::HERO_IMAGE, crate::HERO_MATTER),
            (crate::GUARD_IMAGE, crate::GUARD_MATTER),
            (crate::HERO_CLOTH, crate::HERO_WEAVE),
            (crate::GUARD_CLOTH, crate::GUARD_WEAVE),
            (crate::BEACON, crate::BEACON_MATTER),
            (crate::SWORD_IMAGE, crate::SWORD_MATTER),
            (crate::MAUL_IMAGE, crate::MAUL_MATTER),
        ] {
            // The embers in a guard's helm and in the maul, and the fire in the hero's lantern.
            let burns = image == crate::GUARD_IMAGE
                || image == crate::MAUL_IMAGE
                || image == crate::HERO_IMAGE;
            f.matter(&Matter {
                image,
                map,
                glow: if burns { 9.0 } else { 0.0 },
            })?;
        }
        for (image, edge) in [
            (EARTH, 0.5),
            (SAND, 0.5),
            (CLIFF, 0.12),
            (PLANTS, 0.4),
            (crate::OAK, 0.45),
            (crate::GOLD, 0.45),
            (crate::ROWAN, 0.45),
            (crate::FIR, 0.4),
            (crate::PINE, 0.4),
        ] {
            f.cut(&Cut { image, edge })?;
        }
        // What the sea mirrors.
        f.mirror(&Mirror {
            height: hill::SEA,
            ripple: 26.0,
        })?;
        for (image, amount) in [
            (PLANTS, 0.26),
            (crate::OAK, 0.80),
            (crate::GOLD, 0.95),
            (crate::ROWAN, 0.85),
            (crate::FIR, 0.20),
            (crate::PINE, 0.28),
        ] {
            f.sheer(&Sheer { image, amount })?;
        }
        let gust = 0.6 + 0.4 * sin(0.37 * now) * sin(0.23 * now);
        for (image, x) in [
            (PLANTS, 0.32 * gust),
            (crate::OAK, 0.010),
            (crate::GOLD, 0.011),
            (crate::ROWAN, 0.010),
            (crate::FIR, 0.005),
            (crate::PINE, 0.006),
        ] {
            f.wind(&Wind {
                image,
                x,
                z: 0.55 * x,
                phase: (1.7 * now) % TAU,
            })?;
        }
        Ok(())
    }

    /// The sea, after everything but the glass. It breathes: the edge of it
    /// goes up the sand and back.
    pub(crate) fn waters(&self, f: &mut Frame, now: f32) -> Result<(), VyError> {
        vy_sdk::span!("sea");
        let breath = 0.035 * sin(0.8 * now) + 0.012 * sin(1.9 * now + 1.0);
        for (k, (id, (_, colour))) in self.sea.iter().zip(SEA).enumerate() {
            // Turn, length, height and speed. The small ones only near by:
            // far off they are less than a pixel, and would sparkle. There
            // the swell is longer, and comes from elsewhere.
            let small = [1.0, 0.75, 0.3, 0.0, 0.0, 0.0][k];
            let out = k.saturating_sub(1) as f32;
            f.water(
                *id,
                &Water {
                    matrix: place([0.0, hill::SEA + breath, 0.0], 0.0),
                    colour,
                    time: now % 1000.0,
                    waves: [
                        [0.5 + 0.3 * out, 21.0 + 5.0 * out, 0.062, 2.4],
                        [1.9 - 0.35 * out, 9.0 + 2.0 * out, 0.036, 1.7],
                        [-0.7, 3.9, 0.026 * small, 1.2],
                        [2.7, 1.6, 0.013 * small, 0.75],
                    ],
                },
            )?;
        }
        self.sky.sun(f, crate::SPARK)?;
        if let Some(shallow) = self.shallow {
            // The foam goes a little further up than the water under it.
            let s = 1.0 + 0.0035 * sin(0.8 * now - 0.5);
            let glass = Glass {
                matrix: sized(
                    place([0.0, hill::SEA + breath + 0.012, 0.0], 0.0),
                    [s, 1.0, s],
                ),
                image: Some(SHALLOWS),
                tint: [1.0; 3],
                gloss: 0.25,
                opacity: 1.0,
                unlit: false,
                additive: false,
                receives: true,
            };
            f.glass(shallow, &glass)?;
        }
        Ok(())
    }

    /// Everything that stands on the hill and round it, as far as it is seen.
    pub(crate) fn many(
        &self,
        f: &mut Frame,
        sight: &Sight,
        veil: &Veil,
        (eye, hero): (V3, V3),
        heroes: usize,
    ) -> Result<(), VyError> {
        vy_sdk::span!("trees");
        // Every hero more takes its share of what a frame may cost: the
        // grass ends nearer, and a tree is simple sooner.
        let more = heroes.saturating_sub(1).min(3) as f32;
        let coarse = COARSE - 2.5 * more;
        let mut beds: [Vec<Instance>; 3 * ROCKS.len()] = Default::default();
        // Which plain form it is, counted as `veils` does.
        let mut forms = 0;
        for t in &self.things {
            forms += usize::from(t.form.is_some());
            let shown = if t.form.is_some() || t.joins {
                veil.left(forms - 1) > 0.5
            } else {
                t.yields == 0.0 || beside(t.at, eye, hero) > t.yields
            };
            if shown {
                let d = [t.at[0] - eye[0], t.at[2] - eye[2]];
                match &t.drawn {
                    Drawn::Body(body) => body.draw_seen(f, sight)?,
                    Drawn::Stone(k, at, tint) => {
                        let ball = self.round(*k, at);
                        self.lays(&mut beds, sight, eye, (*k, at, *tint, ball));
                    }
                    Drawn::Tree(k, at, tint) => {
                        self.stems(f, sight, (*k, at, *tint), long(d) > coarse)?;
                    }
                }
            }
        }
        vy_sdk::span!("stones");
        for (k, at, tint) in &self.wild {
            let d = long([at[3] - eye[0], at[11] - eye[2]]);
            if d < 45.0 {
                self.stems(f, sight, (*k, at, *tint), d > coarse)?;
            }
        }
        for (k, at, tint, ball) in &self.rocks {
            self.lays(&mut beds, sight, eye, (*k, at, *tint, *ball));
        }
        for (k, instances) in beds.iter().enumerate().filter(|b| !b.1.is_empty()) {
            let Some((id, _)) = self.stones.get(k) else {
                break;
            };
            f.many(
                *id,
                &Many {
                    // The plain ones of the hill's own stones have the picture
                    // of the rock they lie on.
                    image: Some(if k % 3 > 0 && k / 3 < WALL {
                        CLIFF
                    } else {
                        ROCKS[k / 3]
                    }),
                    gloss: 0.10,
                    unlit: false,
                    casts: true,
                    receives: true,
                    lined: false,
                    instances,
                },
            )?;
        }
        // Who looks at the island from the sea has none of it close by, and is
        // to see that it is not bare.
        let off = long([eye[0] - hero[0], eye[2] - hero[2]]);
        let far = 1.0 + 0.35 * ((off - 14.0) / 16.0).clamp(0.0, 1.0);
        self.meadow(f, sight, eye, far - 0.13 * more)
    }

    /// A tree, or what else is of wood, in its first form or its plain one.
    fn stems(
        &self,
        f: &mut Frame,
        sight: &Sight,
        (k, at, tint): (usize, &M34, V3),
        plain: bool,
    ) -> Result<(), VyError> {
        let k = k + usize::from(plain);
        let Some((id, ball)) = self.wood.get(k) else {
            return Ok(());
        };
        let (mid, r) = sight::moved(at, *ball);
        if !(sight.sees(mid, r) || sight.sees_shadow(mid, r)) {
            return Ok(());
        }
        f.many(
            *id,
            &Many {
                image: Some(WOODS[k / 4 % WOODS.len()]),
                gloss: 0.12,
                unlit: false,
                casts: true,
                receives: true,
                lined: false,
                instances: &[Instance { matrix: *at, tint }],
            },
        )
    }

    /// The ball round a stone of this form where `at` puts it.
    fn round(&self, form: usize, at: &M34) -> Ball {
        let ball = self.stones.get(3 * form).map_or(([0.0; 3], 0.0), |s| s.1);
        sight::moved(at, ball)
    }

    /// A stone among those of its form, whole or plain, if it or its shadow is
    /// seen.
    fn lays(
        &self,
        beds: &mut [Vec<Instance>],
        sight: &Sight,
        eye: V3,
        (form, at, tint, (mid, r)): (usize, &M34, V3, Ball),
    ) {
        let d = [mid[0] - eye[0], mid[1] - eye[1], mid[2] - eye[2]];
        let far = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        // As large as it is in a window 690 pixels high.
        let size = 770.0 * r;
        if size * size < SPECK * SPECK * far {
            return;
        }
        if !(sight.sees(mid, r) || r > SHADES && sight.sees_shadow(mid, r)) {
            return;
        }
        let wide = size / sqrt(far).max(0.1);
        beds[3 * form + usize::from(wide < WHOLE) + usize::from(wide < PLAIN)]
            .push(Instance { matrix: *at, tint });
    }

    /// What grows, as far as it is seen, with all that is meant for near by
    /// taken `reach` times as far. Further off there are fewer of them, and
    /// each is wider: one that is to go sinks into the ground on the way, so
    /// that none is there at one step and gone at the next.
    fn meadow(&self, f: &mut Frame, sight: &Sight, eye: V3, reach: f32) -> Result<(), VyError> {
        vy_sdk::span!("meadow chosen");
        let mut beds = self.beds.borrow_mut();
        beds.resize(LOW.len() * FORMS, Vec::new());
        beds.iter_mut().for_each(Vec::clear);
        let (most, back) = (50.0 * reach, 1.0 / reach);
        for k in 0..self.squares.len().saturating_sub(1) {
            let (from, to) = (self.squares[k], self.squares[k + 1]);
            if from == to {
                continue;
            }
            let mid = self.middles[k];
            let off = long([mid[0] - eye[0], mid[2] - eye[2]]);
            if off > most || !sight.sees(mid, 0.75 * SQUARE + 0.6) {
                continue;
            }
            // Of each sort: how many of it, how wide and high, and its form.
            // One for the whole square, so that a plant costs next to nothing.
            let d = off * back;
            let Some(as_seen) = self.fades.get((d * FADES) as usize) else {
                continue;
            };
            let share = as_seen.iter().fold(0.0f32, |most, s| most.max(s.0));
            let to = to.min(from + (share * (to - from) as f32) as usize + 1);
            for (plant, sort, turn) in self.plants.get(from..to).unwrap_or_default() {
                let sort = usize::from(*sort) % LOW.len();
                let (share, wide, high, form, still) = as_seen[sort];
                let up = 7.0 * (share - turn);
                if up <= 0.0 {
                    continue;
                }
                let up = up.min(1.0);
                let (wide, high) = (wide * up, high * up);
                let [a, b, c, x, d, e, g, y, h, i, j, z] = plant.matrix;
                #[rustfmt::skip]
                let matrix = [
                    a * wide, b * high, c * wide, x,
                    d * wide, e * high, g * wide, y,
                    h * wide, i * high, j * wide, z,
                ];
                let form = form - usize::from(*turn < still);
                beds[FORMS * sort + form].push(Instance {
                    matrix,
                    tint: plant.tint,
                });
            }
        }
        vy_sdk::span!("meadow listed");
        for (k, bed) in beds.iter().enumerate() {
            let Some(id) = self.low.get(k) else { break };
            // Sticks and stones have no picture, and do not sway.
            let image = (k / FORMS < 9).then_some(PLANTS);
            for instances in bed.chunks(BED) {
                f.many(
                    *id,
                    &Many {
                        image,
                        gloss: 0.0,
                        unlit: false,
                        casts: false,
                        receives: true,
                        lined: false,
                        instances,
                    },
                )?;
            }
        }
        Ok(())
    }

    /// Light laid on the ground: a fan before a guard that is about to strike,
    /// and a ring round the beacon. `much` of it, 0 to 1.
    pub(crate) fn mark(
        &self,
        f: &mut Frame,
        which: usize,
        (at, yaw, wide): ([f32; 2], f32, f32),
        (tint, much): (V3, f32),
    ) -> Result<(), VyError> {
        let Some(id) = self.marks[which].filter(|_| much > 0.0) else {
            return Ok(());
        };
        // On the ground, or on the water where someone wades.
        let m = if height(at) < hill::SEA {
            place_sized([at[0], hill::SEA + 0.07, at[1]], yaw, wide)
        } else {
            leaned(place_sized(on(at, 0.07), yaw, wide), at)
        };
        let mut glass = Glass::new(m, much.min(1.0));
        glass.tint = tint;
        f.glass(id, &glass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files `smide/` writes are what this page reads: as many sorts and
    /// forms as it counts with, and each model whole.
    #[test]
    fn the_files_of_the_place_are_what_the_page_reads() {
        let sorts = |bytes: &[u8]| {
            let found = packed(bytes);
            assert_eq!(found.last().unwrap().2, bytes.len(), "nothing after it");
            for (_, from, to) in &found {
                let b = &bytes[*from..*to];
                let word =
                    |k: usize| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]) as usize;
                let whole = 48 + 16 * word(0) + 2 * word(4);
                assert_eq!(whole.next_multiple_of(4), b.len());
                assert!(word(0) > 2 && word(4) % 3 == 0);
            }
            let last = found.last().unwrap().0 + 1;
            (last, found.len())
        };
        let mark = sorts(include_bytes!("../res/mark.bin"));
        assert_eq!(mark.0, COATS.len());
        let low = sorts(include_bytes!("../res/orter.bin"));
        assert_eq!(low, (LOW.len(), FORMS * LOW.len()));
        let wood = sorts(include_bytes!("../res/trad.bin"));
        assert_eq!(wood, (WOODS.len(), 4 * WOODS.len()));
        let stone = sorts(include_bytes!("../res/sten.bin"));
        assert_eq!(stone, (ROCKS.len(), 3 * ROCKS.len()));
    }

    /// Every plant is in the square it is listed under, of a sort there is.
    #[test]
    fn what_grows_stands_in_its_square() {
        let bytes = include_bytes!("../res/vaxter.bin");
        let (head, rest) = bytes.split_at(2 * SQUARES * SQUARES);
        let mut plants = rest.chunks_exact(11);
        for (k, n) in head.chunks_exact(2).enumerate() {
            for _ in 0..u16::from_le_bytes([n[0], n[1]]) {
                let b = plants.next().expect("as many as it says");
                assert!(usize::from(b[0]) < LOW.len());
                let along = |k: usize| {
                    f32::from(u16::from_le_bytes([b[k], b[k + 1]])) * (72.0 / 65_535.0) - 36.0
                };
                let mid = |n: usize| (n as f32 + 0.5 - 0.5 * SQUARES as f32) * SQUARE;
                assert!((along(2) - mid(k % SQUARES)).abs() < 0.5 * SQUARE + 0.01);
                assert!((along(4) - mid(k / SQUARES)).abs() < 0.5 * SQUARE + 0.01);
            }
        }
        assert!(plants.next().is_none());
    }
}
