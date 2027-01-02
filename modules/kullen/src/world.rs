//! What the hill looks like. Where things stand is the rules' to say
//! (`rules::hill`): here they get their models and the ground its pictures.

use alloc::vec::Vec;
use core::cell::Cell;
use rules::hill::{self, height};
use vy_sdk::figure::{Body, Things};
use vy_sdk::follow::{Shape, Veil};
use vy_sdk::m3::{
    self, Cut, Glass, Instance, Many, Matter, Mesh, Mirror, Model, ModelId, Relief, Sheer, Water,
    Wind,
};
use vy_sdk::math::{cos, floor, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::res;
use vy_sdk::shapes::{cuboid, grid, lathe, ring};
use vy_sdk::sight::{self, Sight};
use vy_sdk::space::{chance, length, place, place_sized, stretch, M34, TAU, V3};
use vy_sdk::store::Store;

use crate::{
    CLIFF, EARTH, GRASS, HEAVEN, LOW_FILE, MARK_FILE, PLANTS, PLANTS_FILE, ROCKS_FILE, SAND,
    SHALLOWS, SKY_FILE, STONES_FILE, WOOD_FILE,
};
use vy_place::sky::{Light, Sky};
use vy_place::thrift::{self, Thrift, INSTANCE, THING};
use vy_place::{Ball, Bed, Block, Form, Forms, Grove, Grown, Meadow, Opening, Pack};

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
    (SAND, 1.3, 1.0),
    (CLIFF, 1.15, 0.10),
];
/// A point of the rules' ground, `y` over it.
pub(crate) fn on(p: [f32; 2], y: f32) -> V3 {
    [p[0], height(p) + y, p[1]]
}

/// The sorts of things there are a model for, by the store's names.
const SORTS: [&str; 1] = ["fyr"];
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
/// How large a stone is in the window when it is left out, and how large one is
/// whose shadow is followed from beside it: pixels, and metres. Which form it
/// has says `thrift::stone`.
const SPECK: f32 = 10.0;
/// How much darker the rock's picture is than a crag's own.
const DARKER: f32 = 1.3;
const SHADES: f32 = 0.6;
/// How much sooner a tree is plain, metres, where there is least fuel for it
/// ([`Thrift::ease`]).
const SOONER: f32 = 8.0;
/// What a frame costs besides the ground, the figures and what is green: the
/// rules, the sky, the sea and what stands on the screen.
const REST: f32 = 750_000.0;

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
/// How far a tree has its first form, and from how far off its plain one: it
/// goes over between the two, some of its twigs at a time.
const COARSE: (f32, f32) = (16.0, 25.0);
/// And from how far off it is one plain model: a fourth of a window high there.
const FAR: f32 = 48.0;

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
    /// The file that is open and how many of its models are handed over; and
    /// how many files are done.
    open: Option<(Pack, usize)>,
    opened: usize,
    opening: Opening,
    /// The ground, a square of a coat at a time, and the ball round each.
    ground: Vec<(usize, Form, Block)>,
    sky: Sky,
    /// The water in its rings ([`SEA`]).
    sea: Vec<ModelId>,
    shallow: Option<ModelId>,
    /// The plain forms: a tree, a stone, and a wall a metre each way.
    forms: Vec<Shape>,
    things: Vec<Thing>,
    /// Stones that only are seen: small ones, and those in the steep places.
    rocks: Vec<(usize, M34, V3, (Ball, Block))>,
    /// Brushwood, and trunks and stumps that lie: as `rocks`, of the wood.
    wild: Vec<(usize, M34, V3)>,
    /// What grows, what all that is green may cost, and what the ground did.
    meadow: Meadow,
    thrift: Cell<Thrift>,
    laid: Cell<f32>,
    /// The trees' forms, two trees of each sort; and one that is being made of
    /// two models.
    wood: Vec<Forms>,
    trees: usize,
    half: Option<(Form, Block)>,
    /// The stones' forms, each whole, plain and plainest.
    stones: Vec<(Form, Block)>,
    /// On the ground: a fan as wide as a guard's blow, its edge, and a ring.
    marks: [Option<ModelId>; 3],
    built: u32,
}

/// How many frames it takes.
pub(crate) const STEPS: u32 = 5 + ROUNDS + STREWS + STAND + 1;
/// How many things the rules have: one a frame, since each goes through its
/// model to find how far it reaches.
const STAND: u32 = (hill::TREES.len() + hill::STONES.len() + hill::WALLS.len()) as u32 + 1;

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

/// The hill, for what grows on it and lies there.
struct Hill;

impl Bed for Hill {
    fn height(&self, p: [f32; 2]) -> f32 {
        height(p)
    }

    fn half(&self) -> f32 {
        36.0
    }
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
        const ABOVE: u32 = STANDS + 1;
        const SOWN: u32 = ABOVE + 1;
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
            k if k < ABOVE => {
                if !self.sky.builds()? {
                    return Ok(false);
                }
            }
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
        let Some((pack, done)) = &mut self.open else {
            let Some(file) = FILES.get(self.opened) else {
                return Ok(true);
            };
            if self.opened == 0 {
                self.sky = Sky::new(res::read(SKY_FILE)?)?;
            }
            self.open = Some((Pack::new(res::read(*file)?), 0));
            return Ok(false);
        };
        let mut spent = 0;
        while let Some((sort, model)) = pack.get(*done) {
            if spent > 0 && spent + model.len() > PORTION {
                return Ok(false);
            }
            // A tree is made here, one of its forms a frame.
            if let Some(tree) = Grown::read(model) {
                if spent > 0 {
                    return Ok(false);
                }
                if self.wood.len() == self.trees {
                    self.wood.push(Forms::default());
                }
                if self.wood[self.trees].grows(&tree)? {
                    self.wood[self.trees].simplifies(&tree, false)?;
                    (self.trees, *done) = (self.trees + 1, *done + 1);
                }
                return Ok(false);
            }
            let Some((id, block)) = self.opening.goes_on(model)? else {
                return Ok(false);
            };
            match (self.opened, self.half.take()) {
                (0, _) => self.ground.push((sort, id, block)),
                (1, _) => self.meadow.takes(id, model)?,
                (2, None) => self.half = Some((id, block)),
                (2, Some((near, block))) => {
                    self.wood.push(Forms::two(near, id, block));
                    self.trees += 1;
                }
                _ => self.stones.push((id, block)),
            }
            spent += model.len();
            *done += 1;
        }
        self.open = None;
        self.opened += 1;
        Ok(false)
    }

    /// The light it lies in.
    pub(crate) fn light(&self) -> &Light {
        self.sky.light()
    }

    /// How much of it is there.
    pub(crate) fn share(&self) -> f32 {
        // The files are most of it.
        let part = |(pack, done): &(Pack, usize)| *done as f32 / pack.len().max(1) as f32;
        let left = self.open.as_ref().map_or(0.0, part);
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
                SORTS.len() + 2 * TREES[n] + n % 2,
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

    /// The stones out of `stenar.bin` (`stenlista` in the smithy):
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
                    let one = usize::from(b[1] % 2);
                    let mut m = place_sized(on(p, 0.0), turn, size[0] / 1.62);
                    if !STANDS.contains(&(k - 10)) {
                        m = Hill.leaned(m, p);
                    }
                    self.wild.push((2 * (k - 10) + one, m, tint));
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
        self.meadow.grows(|| res::read(PLANTS_FILE), &Hill)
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
        self.sky.meshes(f, sight, &HEAVEN)?;
        let mut laid = 0.0;
        for (coat, (id, fuel), block) in &self.ground {
            let (image, tint, gloss) = COATS[*coat % COATS.len()];
            let shade = BODIES.contains(coat) && sight.sees_block_shadow(block);
            if !(shade || sight.sees_block(block)) {
                continue;
            }
            let mut mesh = Mesh::new(place([0.0; 3], 0.0));
            (mesh.image, mesh.gloss, mesh.tint) = (Some(image), gloss, [tint; 3]);
            // What lies on the ground throws no shadow of its own.
            mesh.casts = BODIES.contains(coat);
            f.mesh(*id, &mesh)?;
            laid += fuel + THING;
        }
        self.laid.set(laid);
        Ok(())
    }

    /// What the surfaces are made of: after the look, before what stands on it.
    pub(crate) fn matters(&self, f: &mut Frame, now: f32) -> Result<(), VyError> {
        vy_sdk::span!("matters");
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
        f.air(&self.light().air())?;
        for (image, map) in [
            (crate::HERO_IMAGE, crate::HERO_MATTER),
            (crate::GUARD_IMAGE, crate::GUARD_MATTER),
            (crate::HERO_CLOTH, crate::HERO_WEAVE),
            (crate::GUARD_CLOTH, crate::GUARD_WEAVE),
            (crate::BEACON, crate::BEACON_MATTER),
            (crate::SWORD_IMAGE, crate::SWORD_MATTER),
            (crate::MAUL_IMAGE, crate::MAUL_MATTER),
            // Sand is dull, and shines where the sea has just been.
            (SAND, crate::SAND_MATTER),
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
            // Hair and beards: cards with strands.
            (crate::HERO_IMAGE, 0.22),
            (crate::GUARD_IMAGE, 0.22),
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
        self.sky.glass(f, &HEAVEN, now)?;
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
        (dt, figures): (f32, f32),
    ) -> Result<(), VyError> {
        vy_sdk::span!("trees");
        // The figures take what they need of what a frame may cost: a tree is
        // plain sooner then, a stone too, and the grass ends nearer.
        let mut left = self.thrift.get();
        left.begins(dt, REST + self.laid.get() + figures);
        self.thrift.set(left);
        let sooner = SOONER * left.ease();
        let mut beds: [Vec<Instance>; 3 * ROCKS.len()] = Default::default();
        let mut grove = Grove::new(self.wood.len());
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
                        let off = long(d) + sooner;
                        self.stems(&mut grove, sight, (*k, at, *tint), off);
                    }
                }
            }
        }
        vy_sdk::span!("stones");
        for (k, at, tint) in &self.wild {
            let d = long([at[3] - eye[0], at[11] - eye[2]]);
            if d < 45.0 {
                self.stems(&mut grove, sight, (*k, at, *tint), d + sooner);
            }
        }
        grove.draws(f, &mut left, |k| {
            Some((self.wood.get(k)?, WOODS[k / 2 % WOODS.len()]))
        })?;
        for (k, at, tint, ball) in &self.rocks {
            self.lays(&mut beds, sight, eye, (*k, at, *tint, *ball));
        }
        for (k, instances) in beds.iter().enumerate().filter(|b| !b.1.is_empty()) {
            let Some(((id, fuel), _)) = self.stones.get(k) else {
                break;
            };
            left.spends(THING + (fuel + INSTANCE) * instances.len() as f32);
            f.many(
                *id,
                &Many {
                    image: Some(if k % 3 > 0 && (CRAG..WALL).contains(&(k / 3)) {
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
        let fuel = left.left();
        self.thrift.set(left);
        self.meadow.draws(f, sight, eye, PLANTS, (dt, fuel, far))
    }

    /// A tree, or what else is of wood, as it is `off` metres away.
    fn stems(
        &self,
        grove: &mut Grove,
        sight: &Sight,
        (k, at, tint): (usize, &M34, V3),
        off: f32,
    ) {
        let Some(forms) = self.wood.get(k) else {
            return;
        };
        let block = sight::moved_block(at, forms.block());
        let seen = sight.sees_block(&block);
        if seen || sight.sees_block_shadow(&block) {
            let one = Instance { matrix: *at, tint };
            if off > FAR + 0.5 * (at[3].abs() % 7.0) {
                grove.plainly(k, forms, one);
            } else {
                grove.stands(k, forms, off, (COARSE, seen), one);
            }
        }
    }

    /// The ball and the box round a stone of this form where `at` puts it.
    fn round(&self, form: usize, at: &M34) -> (Ball, Block) {
        let (mid, half) = self.stones.get(3 * form).map_or(Block::default(), |s| s.1);
        let ball = sight::moved(at, (mid, length(half)));
        (ball, sight::moved_block(at, (mid, half)))
    }

    /// A stone among those of its form, whole or plain, if it or its shadow is
    /// seen.
    fn lays(
        &self,
        beds: &mut [Vec<Instance>],
        sight: &Sight,
        eye: V3,
        (form, at, tint, ((mid, r), block)): (usize, &M34, V3, (Ball, Block)),
    ) {
        let d = [mid[0] - eye[0], mid[1] - eye[1], mid[2] - eye[2]];
        let far = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        // As large as it is in a window 690 pixels high.
        let size = 770.0 * r;
        if size * size < SPECK * SPECK * far {
            return;
        }
        if !(sight.sees_block(&block) || r > SHADES && sight.sees_block_shadow(&block)) {
            return;
        }
        let wide = size / sqrt(far).max(0.1);
        let (crag, ease) = ((CRAG..WALL).contains(&form), self.thrift.get().ease());
        let plain = thrift::stone(crag, wide, ease);
        // A crag's plain forms have the picture of the rock they lie on, which
        // is darker than its own.
        let light = if crag && plain > 0 { DARKER } else { 1.0 };
        beds[3 * form + plain].push(Instance {
            matrix: *at,
            tint: tint.map(|v| (light * v).min(2.0)),
        });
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
            Hill.leaned(place_sized(on(at, 0.07), yaw, wide), at)
        };
        let mut glass = Glass::new(m, much.min(1.0));
        glass.tint = tint;
        f.glass(id, &glass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vy_place::SQUARE;

    /// The files the smithy writes are what this page reads: as many sorts and
    /// forms as it counts with, and each model whole.
    #[test]
    fn the_files_of_the_place_are_what_the_page_reads() {
        let sorts = |bytes: &[u8]| {
            let pack = Pack::new(bytes.to_vec());
            for k in 0..pack.len() {
                let (_, b) = pack.get(k).expect("each is there");
                let word =
                    |k: usize| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]) as usize;
                if Grown::read(b).is_none() {
                    let whole = 48 + 16 * word(0) + 2 * word(4);
                    assert_eq!(whole.next_multiple_of(4), b.len());
                    assert!(word(0) > 2 && word(4) % 3 == 0);
                }
            }
            (pack.get(pack.len() - 1).unwrap().0 + 1, pack.len())
        };
        let mark = sorts(include_bytes!("../res/mark.bin"));
        assert_eq!(mark.0, COATS.len());
        let low = sorts(include_bytes!("../res/orter.bin"));
        assert_eq!(low, (11, 3 * 11));
        let wood = sorts(include_bytes!("../res/trad.bin"));
        // Two trees of each of the first six, and two of two models of the rest.
        assert_eq!(wood, (WOODS.len(), 2 * 6 + 4 * 3));
        let stone = sorts(include_bytes!("../res/sten.bin"));
        assert_eq!(stone, (ROCKS.len(), 3 * ROCKS.len()));
    }

    /// Every plant is in the square it is listed under, of a sort there is.
    #[test]
    fn what_grows_stands_in_its_square() {
        let bytes = include_bytes!("../res/vaxter.bin");
        const SQUARES: usize = 26;
        assert_eq!(bytes[..4], (SQUARES as u32).to_le_bytes());
        let (head, rest) = bytes[4..].split_at(2 * SQUARES * SQUARES);
        let mut plants = rest.chunks_exact(11);
        for (k, n) in head.chunks_exact(2).enumerate() {
            for _ in 0..u16::from_le_bytes([n[0], n[1]]) {
                let b = plants.next().expect("as many as it says");
                assert!(b[0] < 11);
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
