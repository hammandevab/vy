//! A whole place made from a recipe, drawn with a few calls.
//!
//! `smide/recept.py` of the vy2 repository makes the files and lists them in
//! the page's manifest, in the order [`FILES`] counts them. The page says
//! where the first of them is, and has the ground to walk on, the sky, what
//! grows and the water:
//!
//! ```ignore
//! let mut place = Place::new(ResourceId(5));
//! // In each frame until it is there:
//! if !place.builds()? { return self.curtain(f, place.share()); }
//! // Then, in the list's order:
//! let scene = place.light().scene(view, focal, size, middle);
//! f.scene(&scene)?;
//! let sight = Sight::new(&scene, size);
//! place.meshes(f, &sight)?;
//! f.look(&place.light().look())?;
//! place.matters(f, now, &[])?;
//! hero.bends(f, [1.0; 3])?;
//! place.many(f, &sight, eye)?;
//! place.waters(f, now)?;
//! ```

use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use vy_rules::place::Ground;
use vy_rules::walk::V2;

use super::sky::{Light, Sky, SkyImages};
use super::{number, word, Ball, Forms, Grown, Opening, Pack};
use crate::error::VyError;
use crate::follow::{Shape, Veil};
use crate::frame::Frame;
use crate::m3::{Cut, Instance, Many, Matter, Mesh, Model, ModelId, Relief, Sheer, Water, Wind};
use crate::math::{sin, sqrt};
use crate::prelude::ResourceId;
use crate::res;
use crate::shapes::lathe;
use crate::sight::{self, Sight};
use crate::space::{place, place_sized, M34, TAU, V3};

/// How many files a place is.
pub const FILES: u16 = 32;

// Where each lies after the first, as `FILER` in `smide/recept.py` has them.
const GROUND_FILE: u16 = 0;
const MARK: u16 = 1;
const LOW: u16 = 2;
const WOOD: u16 = 3;
const STONES: u16 = 4;
const PLANTS_FILE: u16 = 5;
const HEAVEN: u16 = 6;
const BOTTOM: u16 = 7;
const TRAIL: u16 = 8;
const BED: u16 = 9;
const BED_SHINE: u16 = 10;
const CLIFF: u16 = 11;
const PLANTS: u16 = 12;
const BLOCK: u16 = 13;
const CRAG: u16 = 14;
const OAK: u16 = 15;
const BIRCH: u16 = 16;
const ROWAN: u16 = 17;
const PINE: u16 = 18;
const FIR: u16 = 19;
const SKY: u16 = 20;
const HILLS: u16 = 27;
const CLOUDS: u16 = 28;
const GLOW: u16 = 31;

/// The ground's coats in the order `mark.bin` has them: the picture of each,
/// its colour and how it shines.
const COATS: [(u16, f32, f32); 5] = [
    (BOTTOM, 1.0, 0.04),
    (CLIFF, 1.15, 0.10),
    (TRAIL, 1.3, 0.05),
    (BED, 1.3, 1.0),
    (CLIFF, 1.15, 0.10),
];
/// The coats that are bodies and throw shadows, and the one that is water.
const BODIES: [usize; 2] = [0, 4];
const WATERS: usize = 5;

/// The trees' pictures in the order of `trad.bin`: five trees, and then
/// brushwood, a trunk that lies, a stump and driftwood.
const WOODS: [u16; 9] = [OAK, BIRCH, ROWAN, PINE, FIR, BIRCH, PINE, OAK, BIRCH];
/// How far a tree has its first form, and from how far off its plain one.
const COARSE: (f32, f32) = (14.0, 23.0);
/// The stones' pictures in the order of `sten.bin`.
const ROCKS: [u16; 4] = [BLOCK, BLOCK, CRAG, CRAG];
/// How large a stone is in the window when it has its whole form and its plain
/// one, when it is left out, and how large one is whose shadow is followed
/// from beside it: pixels, and metres.
const WHOLE: f32 = 64.0;
const PLAIN: f32 = 26.0;
const SPECK: f32 = 10.0;
const SHADES: f32 = 0.6;

/// What is low and grows or lies on the ground, in the order of `orter.bin`:
/// to how far off it has its first form and its second, and where the last of
/// it is gone, metres.
const SORTS: [(f32, f32, f32); 11] = [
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
/// Those from here on have no picture and do not sway: sticks and gravel.
const BARE: usize = 9;
const FORMS: usize = 3;
/// How far off the last of it is seen.
const MOST: f32 = 50.0;
/// How wide the squares are that it is drawn and left out by.
const SQUARE: f32 = 2.6;
/// How much of what grows is read in a frame, and how much of the files is
/// handed to the client.
const SOWS: usize = 2400;
const PORTION: usize = 110_000;
/// How many of one sort go in one part of the list.
const MANY: usize = 1000;

/// How much there is of each sort so far off, how wide and high each is then,
/// its form, and how much of it still has the form before: a bed goes over
/// from one form to the next plant by plant. `FADES` steps to a metre.
type Fade = [(f32, f32, f32, usize, f32); SORTS.len()];
const FADES: f32 = 5.0;

fn fade(d: f32) -> Fade {
    SORTS.map(|(first, second, gone)| {
        let left = ((gone - d) / (gone - first)).clamp(0.0, 1.0);
        let share = left * (0.06 + 0.94 * left * left);
        // Over from a sixth before the bound to a sixth after it.
        let over = |at: f32| ((d / at - 0.84) / 0.32).clamp(0.0, 1.0);
        let (one, two) = (over(first), over(second));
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

/// A tree or a stone where it stands.
struct Thing {
    /// Which of the wood's forms, or of the stones'.
    form: usize,
    wood: bool,
    at: M34,
    tint: V3,
    ball: Ball,
    /// Which of the veil's things it is, for one that may hide the hero.
    hides: Option<usize>,
}

/// A place: its ground, its sky, what stands and grows on it and its water.
#[derive(Default)]
pub struct Place {
    first: u16,
    ground: Ground,
    sky: Sky,
    step: usize,
    /// The file that is open, and how many of its models are handed over.
    open: Option<(Pack, usize)>,
    opening: Opening,
    coats: Vec<(usize, ModelId, Ball)>,
    low: Vec<ModelId>,
    /// Which sort each of the wood is of, and its forms; and one that is made
    /// of two models, when the first of them has come.
    wood: Vec<(usize, Forms)>,
    half: Option<(ModelId, Ball)>,
    stones: Vec<(ModelId, Ball)>,
    things: Vec<Thing>,
    waters: Vec<(ModelId, V3, [[f32; 4]; 4])>,
    streams: Vec<(V3, [[f32; 4]; 4])>,
    /// What grows, a square after the other, with its sort and its turn when
    /// only a share of them is seen; where each square begins and its middle.
    plants: Vec<(Instance, u8, f32)>,
    squares: Vec<usize>,
    middles: Vec<V3>,
    fades: Vec<Fade>,
    sown: Option<(Vec<u8>, usize)>,
    /// What is drawn of each form this time, kept from frame to frame.
    beds: RefCell<Vec<Vec<Instance>>>,
    veil: Veil,
    shape: Option<Shape>,
}

/// The steps it is built in; each takes one frame or more.
const STEPS: usize = 9;

impl Place {
    /// The place whose files begin at `first` in the package.
    pub fn new(first: ResourceId) -> Self {
        Place {
            first: first.0,
            ..Self::default()
        }
    }

    fn id(&self, k: u16) -> ResourceId {
        ResourceId(self.first + k)
    }

    /// Some more of it, as much as a frame has room for; true when all of it
    /// is there.
    #[inline(never)]
    pub fn builds(&mut self) -> Result<bool, VyError> {
        let done = match self.step {
            0 => self.stands()?,
            1 => {
                self.sky = Sky::new(res::read(self.id(HEAVEN))?)?;
                true
            }
            2 => self.sky.builds()?,
            3 => self.lies(MARK)?,
            4 => self.lies(LOW)?,
            5 => self.lies(WOOD)?,
            6 => self.lies(STONES)?,
            7 => {
                self.measures();
                true
            }
            8 => self.grows()?,
            _ => return Ok(true),
        };
        self.step += usize::from(done);
        Ok(self.step == STEPS)
    }

    /// How much of it is there, 0 to 1.
    pub fn share(&self) -> f32 {
        let part = |(pack, done): &(Pack, usize)| *done as f32 / pack.len().max(1) as f32;
        let part = self.open.as_ref().map_or(0.0, part);
        (self.step as f32 + part) / STEPS as f32
    }

    /// The ground: to walk on ([`crate::walk`]), and to keep the eye out of.
    pub fn ground(&self) -> &Ground {
        &self.ground
    }

    /// How high the ground is at `p`.
    pub fn height(&self, p: V2) -> f32 {
        self.ground.height(p)
    }

    /// The light it lies in, for the scene and the look.
    pub fn light(&self) -> &Light {
        self.sky.light()
    }

    fn on(&self, p: V2, y: f32) -> V3 {
        [p[0], self.ground.height(p) + y, p[1]]
    }

    /// `m` leaned the way the ground does at `p`.
    fn leaned(&self, mut m: M34, p: V2) -> M34 {
        let e = 0.5;
        let y = self.ground.height(p);
        let sx = (self.ground.height([p[0] + e, p[1]]) - y) / e;
        let sz = (self.ground.height([p[0], p[1] + e]) - y) / e;
        for k in 0..3 {
            m[4 + k] += sx * m[k] + sz * m[8 + k];
        }
        m
    }

    /// The ground, what stands on it and how the water runs, out of
    /// `plats.bin`.
    fn stands(&mut self) -> Result<bool, VyError> {
        const EACH: usize = 16;
        let bytes = res::read(self.id(GROUND_FILE))?;
        self.ground = Ground::read(&bytes).ok_or(VyError::Resource)?;
        let b = bytes.get(self.ground.bytes()..).unwrap_or_default();
        let many = word(b, 0) as usize;
        let end = 4 + EACH * many.min(65_536);
        let half = self.ground.half();
        let mut hides = 0;
        for b in b.get(4..end).ok_or(VyError::Resource)?.chunks_exact(EACH) {
            let along = |k: usize| super::half(b, k) * (2.0 * half / 65_535.0) - half;
            let p = [along(4), along(6)];
            let y = 0.001 * f32::from(i16::from_le_bytes([b[8], b[9]]));
            let turn = TAU * f32::from(b[2]) / 256.0;
            let size = [b[10], b[11], b[12]].map(|v| f32::from(v) / 60.0);
            let wood = b[0] == 1;
            let mut at = place(self.on(p, y), turn);
            for (k, v) in at.iter_mut().enumerate().filter(|(k, _)| k % 4 < 3) {
                *v *= size[k % 4];
            }
            if b[3] & 2 != 0 {
                at = self.leaned(at, p);
            }
            let hide = (b[3] & 1 != 0).then_some(hides);
            hides += usize::from(hide.is_some());
            self.things.push(Thing {
                form: usize::from(b[1]),
                wood,
                at,
                tint: [b[13], b[14], b[15]].map(|v| f32::from(v) / 128.0),
                ball: ([0.0; 3], 0.0),
                hides: hide,
            });
        }
        let b = b.get(end..).unwrap_or_default();
        for k in 0..word(b, 0).min(16) as usize {
            let n = |i: usize| number(b, 4 + 4 * (19 * k + i));
            let wave = |i: usize| [n(3 + 4 * i), n(4 + 4 * i), n(5 + 4 * i), n(6 + 4 * i)];
            let waves = [wave(0), wave(1), wave(2), wave(3)];
            self.streams.push(([n(0), n(1), n(2)], waves));
        }
        // A tree of size 1 as the eye's way is tried against it.
        let mut m = Model::new();
        let trunk = [(-0.4, 0.2, [0; 3]), (4.4, 0.14, [0; 3])];
        lathe(&mut m, [0.0; 3], &trunk, 6, 0.0);
        let crown = [(3.6, 0.5, [0; 3]), (6.0, 2.0, [0; 3]), (11.0, 0.0, [0; 3])];
        lathe(&mut m, [0.0; 3], &crown, 7, 0.0);
        self.shape = Some(Shape::of(&m.to_bytes()));
        Ok(true)
    }

    /// The models of one file, a portion at a time; true when all lie there.
    fn lies(&mut self, file: u16) -> Result<bool, VyError> {
        let id = self.id(file);
        let Some((pack, done)) = &mut self.open else {
            self.open = Some((Pack::new(res::read(id)?), 0));
            return Ok(false);
        };
        let mut spent = 0;
        while let Some((sort, model)) = pack.get(*done) {
            if spent > 0 && spent + model.len() > PORTION {
                return Ok(false);
            }
            // A tree is made here, and takes the frame for itself.
            if let Some(tree) = Grown::read(model) {
                if spent > 0 {
                    return Ok(false);
                }
                if !matches!(self.wood.last(), Some((_, f)) if !f.whole()) {
                    self.wood.push((sort, Forms::default()));
                }
                if let Some((_, forms)) = self.wood.last_mut() {
                    if forms.grows(&tree)? {
                        *done += 1;
                    }
                }
                return Ok(false);
            }
            let Some((id, ball)) = self.opening.goes_on(model)? else {
                return Ok(false);
            };
            match (file, self.half.take()) {
                (MARK, _) if sort == WATERS => {
                    let k = self.waters.len();
                    let (colour, waves) = self.streams.get(k).copied().unwrap_or_default();
                    self.waters.push((id, colour, waves));
                }
                (MARK, _) => self.coats.push((sort, id, ball)),
                (LOW, _) => self.low.push(id),
                (WOOD, None) => self.half = Some((id, ball)),
                (WOOD, Some((near, ball))) => {
                    self.wood.push((sort, Forms::two(near, id, ball)));
                }
                _ => self.stones.push((id, ball)),
            }
            spent += model.len();
            *done += 1;
        }
        self.open = None;
        Ok(true)
    }

    /// How far each thing reaches, now that its form is there. A tree's form
    /// is the first or the second of its sort.
    fn measures(&mut self) {
        let mut begins = vec![0; WOODS.len()];
        for (k, begin) in begins.iter_mut().enumerate() {
            *begin = self.wood.iter().take_while(|w| w.0 < k).count();
        }
        for t in &mut self.things {
            let ball = if t.wood {
                t.form = begins
                    .get(t.form / 2)
                    .map_or(usize::MAX, |b| b + t.form % 2);
                self.wood.get(t.form).map(|w| w.1.ball())
            } else {
                self.stones.get(3 * t.form).map(|s| s.1)
            };
            t.ball = sight::moved(&t.at, ball.unwrap_or_default());
        }
    }

    /// Some more of what grows, out of `vaxter.bin`: how many squares there
    /// are each way, how many plants each has, and for each its sort, its
    /// turn, where, how large, its colour and how high over the ground.
    fn grows(&mut self) -> Result<bool, VyError> {
        const EACH: usize = 11;
        let Some((bytes, done)) = &mut self.sown else {
            let bytes = res::read(self.id(PLANTS_FILE))?;
            let across = (word(&bytes, 0) as usize).min(256);
            let mut at = 0;
            self.squares.push(0);
            let mid = |n: usize| (n as f32 + 0.5 - 0.5 * across as f32) * SQUARE;
            for k in 0..across * across {
                let p = [mid(k % across), mid(k / across)];
                self.middles.push([p[0], self.ground.height(p) + 0.3, p[1]]);
                at += super::half(&bytes, 4 + 2 * k) as usize;
                self.squares.push(at);
            }
            self.fades = (0..(MOST * FADES) as usize)
                .map(|k| fade((k as f32 + 0.5) / FADES))
                .collect();
            self.plants.reserve_exact(at.min(200_000));
            self.sown = Some((bytes, 0));
            return Ok(false);
        };
        let (bytes, from) = (core::mem::take(bytes), *done);
        let head = 4 + 2 * (self.squares.len() - 1);
        let rest = bytes.get(head + EACH * from..).unwrap_or_default();
        let half = self.ground.half();
        let mut square = self.squares.partition_point(|&at| at <= from) - 1;
        for (k, b) in rest.chunks_exact(EACH).take(SOWS).enumerate() {
            let k = from + k;
            while self.squares.get(square + 1).is_some_and(|&at| at <= k) {
                square += 1;
            }
            // They come in no order: the first share of them is spread as all
            // are, and what is drawn of a square is its first share.
            let begin = self.squares[square];
            let all = self.squares.get(square + 1).map_or(1, |to| to - begin);
            let along = |k: usize| super::half(b, k) * (2.0 * half / 65_535.0) - half;
            let p = [along(2), along(4)];
            let turn = TAU * f32::from(b[1]) / 256.0;
            let at = place_sized(
                self.on(p, 0.005 * f32::from(b[10])),
                turn,
                0.01 * f32::from(b[6]),
            );
            let plant = Instance {
                matrix: if b[10] > 0 { at } else { self.leaned(at, p) },
                tint: [b[7], b[8], b[9]].map(|v| f32::from(v) / 110.0),
            };
            let turn = (k - begin) as f32 / all.max(1) as f32;
            self.plants
                .push((plant, b[0].min(SORTS.len() as u8 - 1), turn));
        }
        let all = *self.squares.last().unwrap_or(&0);
        if self.plants.len() < all && !rest.is_empty() {
            self.sown = Some((bytes, from + SOWS));
            return Ok(false);
        }
        self.sown = None;
        Ok(true)
    }

    fn heaven(&self) -> SkyImages {
        SkyImages {
            bowl: core::array::from_fn(|k| self.id(SKY + k as u16)),
            hills: self.id(HILLS),
            clouds: core::array::from_fn(|k| self.id(CLOUDS + k as u16)),
            glow: self.id(GLOW),
        }
    }

    /// The sky and the ground: right after the scene.
    pub fn meshes(&self, f: &mut Frame, sight: &Sight) -> Result<(), VyError> {
        self.sky.meshes(f, &self.heaven())?;
        for (coat, id, (mid, r)) in &self.coats {
            let Some(&(image, tint, gloss)) = COATS.get(*coat) else {
                continue;
            };
            let shades = BODIES.contains(coat);
            if !(sight.sees(*mid, *r) || shades && sight.sees_shadow(*mid, *r)) {
                continue;
            }
            let mut mesh = Mesh::new(place([0.0; 3], 0.0));
            (mesh.image, mesh.gloss, mesh.tint) = (Some(self.id(image)), gloss, [tint; 3]);
            // What lies on the ground throws no shadow of its own.
            mesh.casts = shades;
            f.mesh(*id, &mesh)?;
        }
        Ok(())
    }

    /// What its surfaces are made of, its haze and its wind at `now` seconds:
    /// after the look, before what bends and what there is many of. A list has
    /// them in one order, so `own` is what the page's own images are made of:
    /// the figures', for one.
    pub fn matters(&self, f: &mut Frame, now: f32, own: &[Matter]) -> Result<(), VyError> {
        for (image, depth) in [
            (BOTTOM, 0.012),
            (TRAIL, 0.05),
            (BED, 0.05),
            (CLIFF, 0.06),
            (BLOCK, 0.012),
            (CRAG, 0.02),
            (OAK, 0.012),
            (BIRCH, 0.006),
            (PINE, 0.010),
            (FIR, 0.008),
        ] {
            f.relief(&Relief {
                image: self.id(image),
                depth,
            })?;
        }
        f.air(&self.light().air())?;
        // Gravel is dull, and shines where the water has just been.
        f.matter(&Matter {
            image: self.id(BED),
            map: self.id(BED_SHINE),
            glow: 0.0,
        })?;
        for matter in own {
            f.matter(matter)?;
        }
        for (image, edge) in [
            (TRAIL, 0.5),
            (BED, 0.5),
            (CLIFF, 0.12),
            (PLANTS, 0.4),
            (OAK, 0.45),
            (BIRCH, 0.45),
            (ROWAN, 0.45),
            (FIR, 0.4),
            (PINE, 0.4),
        ] {
            f.cut(&Cut {
                image: self.id(image),
                edge,
            })?;
        }
        for (image, amount) in [
            (PLANTS, 0.26),
            (OAK, 0.80),
            (BIRCH, 0.95),
            (ROWAN, 0.85),
            (FIR, 0.20),
            (PINE, 0.28),
        ] {
            f.sheer(&Sheer {
                image: self.id(image),
                amount,
            })?;
        }
        let wind = self.light().wind;
        let gust = wind * (0.6 + 0.4 * sin(0.37 * now) * sin(0.23 * now));
        for (image, x) in [
            (PLANTS, 0.32 * gust),
            (OAK, 0.010 * wind),
            (BIRCH, 0.011 * wind),
            (ROWAN, 0.010 * wind),
            (FIR, 0.005 * wind),
            (PINE, 0.006 * wind),
        ] {
            f.wind(&Wind {
                image: self.id(image),
                x,
                z: 0.55 * x,
                phase: (1.7 * now) % TAU,
            })?;
        }
        Ok(())
    }

    /// Takes away the trees that stand between `eye` and `what`: once a frame,
    /// before [`Place::many`].
    pub fn veils(&mut self, dt: f32, eye: V3, what: V3) {
        let Some(shape) = &self.shape else { return };
        let hide = self.things.iter().filter(|t| t.hides.is_some());
        let things: Vec<(M34, &Shape)> = hide.map(|t| (t.at, shape)).collect();
        self.veil.step(dt, eye, what, &things);
    }

    /// Everything that stands and grows, as far as it is seen from `eye`.
    pub fn many(&self, f: &mut Frame, sight: &Sight, eye: V3) -> Result<(), VyError> {
        crate::span!("place: trees");
        let mut beds: [Vec<Instance>; 3 * ROCKS.len()] = Default::default();
        for t in &self.things {
            if t.hides.is_some_and(|k| self.veil.left(k) < 0.5) {
                continue;
            }
            let (mid, r) = t.ball;
            let d = [mid[0] - eye[0], mid[1] - eye[1], mid[2] - eye[2]];
            if t.wood {
                let off = sqrt(d[0] * d[0] + d[2] * d[2]);
                if !(sight.sees(mid, r) || off < 45.0 && sight.sees_shadow(mid, r)) {
                    continue;
                }
                let Some((sort, forms)) = self.wood.get(t.form) else {
                    continue;
                };
                let many = Many {
                    image: Some(self.id(WOODS[*sort % WOODS.len()])),
                    gloss: 0.12,
                    unlit: false,
                    casts: true,
                    receives: true,
                    lined: false,
                    instances: &[Instance {
                        matrix: t.at,
                        tint: t.tint,
                    }],
                };
                forms.each(off, COARSE, &mut |id| f.many(id, &many))?;
                continue;
            }
            // As large as it is in a window 690 pixels high.
            let far = sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(0.1);
            let wide = 770.0 * r / far;
            if wide < SPECK || !(sight.sees(mid, r) || r > SHADES && sight.sees_shadow(mid, r)) {
                continue;
            }
            let form = usize::from(wide < WHOLE) + usize::from(wide < PLAIN);
            if let Some(bed) = beds.get_mut(3 * t.form + form) {
                bed.push(Instance {
                    matrix: t.at,
                    tint: t.tint,
                });
            }
        }
        for (k, instances) in beds.iter().enumerate().filter(|b| !b.1.is_empty()) {
            let Some((id, _)) = self.stones.get(k) else {
                break;
            };
            // The plain ones have the picture of the rock they lie on.
            let image = if k % 3 > 0 { CLIFF } else { ROCKS[k / 3] };
            f.many(
                *id,
                &Many {
                    image: Some(self.id(image)),
                    gloss: 0.10,
                    unlit: false,
                    casts: true,
                    receives: true,
                    lined: false,
                    instances,
                },
            )?;
        }
        self.meadow(f, sight, eye)
    }

    /// What grows: fewer of them further off, and each wider. One that is to
    /// go sinks into the ground on the way.
    fn meadow(&self, f: &mut Frame, sight: &Sight, eye: V3) -> Result<(), VyError> {
        crate::span!("place: plants");
        let mut beds = self.beds.borrow_mut();
        beds.resize(SORTS.len() * FORMS, Vec::new());
        beds.iter_mut().for_each(Vec::clear);
        for (k, mid) in self.middles.iter().enumerate() {
            let (from, to) = (self.squares[k], self.squares[k + 1]);
            if from == to {
                continue;
            }
            let d = [mid[0] - eye[0], mid[2] - eye[2]];
            let off = sqrt(d[0] * d[0] + d[1] * d[1]);
            if off > MOST || !sight.sees(*mid, 0.75 * SQUARE + 0.6) {
                continue;
            }
            // One measure for the whole square, so that a plant costs next to
            // nothing.
            let Some(seen) = self.fades.get((off * FADES) as usize) else {
                continue;
            };
            let share = seen.iter().fold(0.0f32, |most, s| most.max(s.0));
            let to = to.min(from + (share * (to - from) as f32) as usize + 1);
            for (plant, sort, turn) in self.plants.get(from..to).unwrap_or_default() {
                let sort = usize::from(*sort) % SORTS.len();
                let (share, wide, high, form, still) = seen[sort];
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
        for (k, bed) in beds.iter().enumerate() {
            let Some(id) = self.low.get(k) else { break };
            let image = (k / FORMS < BARE).then(|| self.id(PLANTS));
            for instances in bed.chunks(MANY) {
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

    /// The water at `now` seconds, and the clouds and the sun behind it: after
    /// everything that is solid, before the page's own glass.
    pub fn waters(&self, f: &mut Frame, now: f32) -> Result<(), VyError> {
        for (id, colour, waves) in &self.waters {
            f.water(
                *id,
                &Water {
                    matrix: place([0.0; 3], 0.0),
                    colour: *colour,
                    time: now % 1000.0,
                    waves: *waves,
                },
            )?;
        }
        self.sky.glass(f, &self.heaven(), now)
    }
}
