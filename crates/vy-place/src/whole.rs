//! A whole place made from a recipe, drawn with a few calls.
//!
//! The project's smithy makes the files and lists them in
//! the page's manifest, in the order [`FILES`] counts them. The page says
//! where the first of them is, and has the ground to walk on, the sky, what
//! grows and the water:
//!
//! ```ignore
//! let mut place = Place::new(ResourceId(5));
//! // In each frame until it is there:
//! if !place.builds()? { return self.curtain(f, place.share()); }
//! place.frames(dt, (eye, chest), hero.fuel());
//! // Then, in the list's order:
//! let scene = place.light().scene(view, focal, size, middle);
//! f.scene(&scene)?;
//! let sight = Sight::new(&scene, size);
//! place.meshes(f, &sight)?;
//! f.look(&place.light().look())?;
//! place.lights(f, eye)?;
//! place.matters(f, now, &[])?;
//! hero.bends(f, [1.0; 3])?;
//! place.many(f, &sight, eye)?;
//! place.waters(f, &sight, now)?;
//! ```

use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;

use vy_rules::place::Ground;
use vy_rules::walk::V2;

use super::built::{about, among, Built};
use super::sky::{Light, Sky, SkyImages};
use super::weather::Weather;
use super::{number, round, strewn, word};
use super::{Ball, Bed, Block, Form, Forms, Grove, Grown, Meadow, Opening, Pack};
use vy_sdk::error::VyError;
use vy_sdk::follow::{Shape, Veil};
use vy_sdk::frame::Frame;
use vy_sdk::m3::{
    Cut, Instance, Light as Lamp, Many, Matter, Mesh, Mirror, Model, ModelId, Relief, Sheer, Water,
    Wind,
};
use vy_sdk::math::{sin, sqrt};
use vy_sdk::prelude::ResourceId;
use vy_sdk::res;
use vy_sdk::shapes::lathe;
use vy_sdk::sight::{self, Sight};
use vy_sdk::space::{place, sub, M34, TAU, V3};
use vy_sdk::thrift::{self, Thrift, INSTANCE, THING};

/// How many files a place is.
pub const FILES: u16 = 32;

// Where each lies after the first, as `FILER` in the smithy has them.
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
const BODIES: [usize; 3] = [0, 3, 4];
const WATERS: usize = 5;

/// The trees' pictures in the order of `trad.bin`: five trees, and then
/// brushwood, a trunk that lies, a stump, driftwood, a pine bent by the wind and
/// the top of a fir.
const WOODS: [u16; 11] = [
    OAK, BIRCH, ROWAN, PINE, FIR, BIRCH, PINE, OAK, BIRCH, PINE, FIR,
];
/// How far a tree has its first form, and from how far off its plain one.
const COARSE: (f32, f32) = (14.0, 23.0);
/// The stones' pictures in the order of `sten.bin`.
const ROCKS: [u16; 4] = [BLOCK, BLOCK, CRAG, CRAG];
/// How large a stone is in the window when it is left out, and how large one is
/// whose shadow is followed from beside it: pixels, and metres. Which form it
/// has says `thrift::stone`.
const SPECK: f32 = 10.0;
/// Which of the stones are crags from, and how much darker the rock's picture
/// is than their own.
const CRAGS: usize = 2;
const DARKER: f32 = 1.3;
const SHADES: f32 = 0.6;
/// From how far off it is one model of a few hundred triangles, where the
/// place has those (one whose crowns never come near), and from how far off at
/// least when there is least fuel for it.
const PLAIN: (f32, f32) = (24.0, 9.0);
/// The same where crowns do come near: so far off that a tree is a fourth of a
/// window high, and a third when there is least fuel.
const FAR: (f32, f32) = (46.0, 38.0);
/// How wide the squares are that what stands is gathered in, metres: one that is
/// not seen is asked about once and not each thing in it.
const YARD: f32 = 9.0;
/// How much sooner a tree is plain, metres, where there is least fuel for it
/// ([`Thrift::ease`]).
const SOONER: f32 = 8.0;
/// What a frame costs besides the ground, the figures and what is green: the
/// page's own, the sky, the water and what stands on the screen.
const REST: f32 = 600_000.0;
/// How much of the files is handed to the client in a frame.
const PORTION: usize = 110_000;

/// A tree or a stone where it stands.
struct Thing {
    /// Which of the wood's forms, or of the stones'.
    form: usize,
    wood: bool,
    at: M34,
    tint: V3,
    block: Block,
    ball: Ball,
    /// Which of the veil's things it is, for one that may hide the hero.
    hides: Option<usize>,
    /// Where it is in the file, for what is seen from where.
    nth: usize,
}

/// A place: its ground, its sky, what stands and grows on it and its water.
#[derive(Default)]
pub struct Place {
    first: u16,
    files: &'static [u16],
    ground: Ground,
    lowest: f32,
    sky: Sky,
    step: usize,
    /// The file that is open, and how many of its models are handed over.
    open: Option<(Pack, usize)>,
    opening: Opening,
    coats: Vec<(usize, Form, Block)>,
    /// Which sort each of the wood is of, and its forms; and one that is made
    /// of two models, when the first of them has come.
    wood: Vec<(usize, Forms)>,
    half: Option<(Form, Block)>,
    stones: Vec<(Form, Block)>,
    /// What stands, a [`YARD`] after the other, and for each the box round all
    /// in it, whether anything in it throws a shadow far, and where it ends.
    things: Vec<Thing>,
    yards: Vec<(Block, usize)>,
    waters: Vec<(ModelId, V3, [[f32; 4]; 4])>,
    /// Where water that runs lies, and how far each piece reaches; and how high
    /// what is seen of it lies in this frame.
    shores: Vec<V3>,
    pools: Vec<Block>,
    mirror: Cell<Option<f32>>,
    streams: Vec<(V3, [[f32; 4]; 4])>,
    lamps: Vec<Lamp>,
    weather: Weather,
    /// How high the water lies that is frozen or still as a mirror.
    still: Option<f32>,
    /// How much of [`COARSE`] holds here: less where no crown comes near.
    close: f32,
    /// What grows, what all that is green may cost, and what the ground did.
    meadow: Meadow,
    built: Built,
    thrift: Cell<Thrift>,
    laid: Cell<f32>,
    dt: f32,
    figures: f32,
    veil: Veil,
    shape: Option<Shape>,
}

/// How far what is mirrored in running water is moved by its waves, pixels.
const RIPPLE: f32 = 40.0;

/// How much lower than the lowest of the ground one walks on the land beyond it
/// may lie, metres.
const BEYOND: f32 = 0.5;

/// The steps it is built in; each takes one frame or more.
const STEPS: usize = 10;
/// How many lanterns are lit at once: a list has room for sixteen lights, and
/// two are left for the page's own.
const MOST_LAMPS: usize = 14;

impl Bed for Ground {
    fn height(&self, p: V2) -> f32 {
        Ground::height(self, p)
    }

    fn half(&self) -> f32 {
        Ground::half(self)
    }
}

impl Place {
    /// The place whose files begin at `first` in the package.
    pub fn new(first: ResourceId) -> Self {
        Place {
            first: first.0,
            ..Self::default()
        }
    }

    /// One whose files do not lie in a row: the number of each, in the order the
    /// smithy has them. So two places of one page share the pictures they have
    /// in common.
    pub fn listed(files: &'static [u16]) -> Self {
        Place {
            files,
            ..Self::default()
        }
    }

    fn id(&self, k: u16) -> ResourceId {
        ResourceId(
            self.files
                .get(usize::from(k))
                .copied()
                .unwrap_or(self.first + k),
        )
    }

    /// Some more of it, as much as a frame has room for; true when all of it
    /// is there.
    #[inline(never)]
    pub fn builds(&mut self) -> Result<bool, VyError> {
        let done = match self.step {
            0 => self.stands()?,
            1 => {
                self.sky = Sky::new(res::read(self.id(HEAVEN))?)?;
                if !self.built.none() {
                    self.sky.weather(self.built.weather());
                }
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
            9 => {
                self.built.before = self.coats.len();
                self.built.builds(PORTION)?
            }
            _ => return Ok(true),
        };
        self.step += usize::from(done);
        // Where nothing is built there is nothing to wait for.
        if self.step == 9 && self.built.none() {
            self.step = STEPS;
        }
        Ok(self.step == STEPS)
    }

    /// About what it took to draw in the frame before, all but what grows on
    /// the ground: a page that loads something else beside it has the rest.
    pub fn cost(&self) -> f32 {
        self.laid.get() + self.thrift.get().spent() + REST
    }

    /// How much of it is there, 0 to 1.
    pub fn share(&self) -> f32 {
        let part = |(pack, done): &(Pack, usize)| *done as f32 / pack.len().max(1) as f32;
        let part = self.open.as_ref().map_or(0.0, part);
        (self.step as f32 + part) / STEPS as f32
    }

    /// The ground: to walk on ([`vy_sdk::walk`]), and to keep the eye out of.
    pub fn ground(&self) -> &Ground {
        &self.ground
    }

    /// How high the ground is at `p`.
    pub fn height(&self, p: V2) -> f32 {
        self.ground.height(p)
    }

    /// Whether an eye may be at `p` that looks at someone who stands at `who`:
    /// over the ground, in no wall, and not over the ceiling of the house the
    /// one it looks at is in.
    pub fn open(&self, p: V3, who: V3) -> bool {
        self.ground.open(p) && self.weather.ceiling(who).is_none_or(|y| p[1] < y - 0.25)
    }

    /// How high the ceiling is over who is at `p`, in a house.
    pub fn ceiling(&self, p: V3) -> Option<f32> {
        self.weather.ceiling(p)
    }

    /// The light it lies in, for the scene and the look.
    pub fn light(&self) -> &Light {
        self.sky.light()
    }

    /// Its lanterns, for a page that has lights of its own to choose among.
    pub fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    /// How high the water lies that is seen in this frame, after
    /// [`Place::meshes`]: what stands by it is seen in it, and a page that leaves
    /// out what is not seen does not leave that out ([`Sight::mirrored`]).
    pub fn mirror(&self) -> Option<f32> {
        self.mirror.get()
    }

    /// How high the water lies that is seen from where `sight` is, if any is:
    /// what a list's mirror goes by. A stream runs downhill, and a mirror is
    /// level, so it lies as the nearest of the stream does.
    fn level(&self, sight: &Sight) -> Option<f32> {
        if self.still.is_some() || !self.pools.iter().any(|pool| sight.sees_block(pool)) {
            return self.still;
        }
        let eye = sight.eye();
        let (mut all, mut high) = (0.0, 0.0);
        for p in &self.shores {
            let d = [p[0] - eye[0], p[2] - eye[2]];
            let near = 1.0 / (4.0 + d[0] * d[0] + d[1] * d[1]);
            let much = near * near;
            all += much;
            high += much * p[1];
        }
        (all > 0.0).then(|| high / all)
    }

    /// The same sight here: what its water mirrors is seen too, and no shadow
    /// falls further down than the ground lies.
    fn seen_here(&self, sight: &Sight) -> Sight {
        let sight = sight.above(self.lowest);
        self.mirror.get().map_or(sight, |y| sight.mirrored(y))
    }

    /// Lights the lanterns nearest `eye`, and the last of them less, so that
    /// none goes out at once: right after the look.
    pub fn lights(&self, f: &mut Frame, eye: V3) -> Result<(), VyError> {
        let off = |l: &&Lamp| {
            let d = [l.at[0] - eye[0], l.at[1] - eye[1], l.at[2] - eye[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        };
        let mut near: Vec<&Lamp> = self.lamps.iter().filter(|l| off(l) < 1_600.0).collect();
        near.sort_by(|a, b| off(a).total_cmp(&off(b)));
        // The first that has no room, or so far off that it lights nothing.
        let end = near.get(MOST_LAMPS).map_or(1_600.0, off);
        near.iter().take(MOST_LAMPS).try_for_each(|l| {
            let much = ((1.0 - off(l) / end) * 4.0).clamp(0.0, 1.0);
            let color = l.color.map(|v| v * much);
            f.light(&Lamp { color, ..**l })
        })
    }

    fn on(&self, p: V2, y: f32) -> V3 {
        [p[0], self.ground.height(p) + y, p[1]]
    }

    /// The ground, what stands on it and how the water runs, out of
    /// `plats.bin`.
    fn stands(&mut self) -> Result<bool, VyError> {
        const EACH: usize = 16;
        let bytes = res::read(self.id(GROUND_FILE))?;
        self.ground = Ground::read(&bytes).ok_or(VyError::Resource)?;
        let close = number(&bytes, 4 * 11);
        self.close = if close > 0.0 { close } else { 1.0 };
        // How far on from its own files those of what is built begin, or 0.
        let built = number(&bytes, 4 * 9) as u16;
        if built > 0 {
            self.built = Built::new(self.first + built, self.files.get(usize::from(built)..));
        }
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
                at = self.ground.leaned(at, p);
            }
            let hide = (b[3] & 1 != 0).then_some(hides);
            hides += usize::from(hide.is_some());
            self.things.push(Thing {
                form: usize::from(b[1]),
                wood,
                at,
                tint: [b[13], b[14], b[15]].map(|v| f32::from(v) / 128.0),
                block: Block::default(),
                ball: Ball::default(),
                hides: hide,
                nth: self.things.len(),
            });
        }
        let b = b.get(end..).unwrap_or_default();
        for k in 0..word(b, 0).min(16) as usize {
            let n = |i: usize| number(b, 4 + 4 * (19 * k + i));
            let wave = |i: usize| [n(3 + 4 * i), n(4 + 4 * i), n(5 + 4 * i), n(6 + 4 * i)];
            let waves = [wave(0), wave(1), wave(2), wave(3)];
            self.streams.push(([n(0), n(1), n(2)], waves));
        }
        // The lanterns, in a file that has them.
        let b = b.get(4 + 76 * self.streams.len()..).unwrap_or_default();
        for b in b
            .get(4..)
            .unwrap_or_default()
            .chunks_exact(28)
            .take(word(b, 0).min(64) as usize)
        {
            let n = |k: usize| number(b, 4 * k);
            self.lamps.push(Lamp {
                at: [n(0), n(1), n(2)],
                color: [n(3), n(4), n(5)],
                reach: n(6).max(0.1),
            });
        }
        // And what is in the air, in a file that says it.
        self.weather = Weather::read(b, 4 + 28 * self.lamps.len());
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
                        forms.simplifies(&tree, self.close < 1.0)?;
                        *done += 1;
                    }
                }
                return Ok(false);
            }
            let Some((id, block)) = self.opening.goes_on(model)? else {
                return Ok(false);
            };
            match (file, self.half.take()) {
                (MARK, _) if sort == WATERS => {
                    let k = self.waters.len();
                    let (colour, waves) = self.streams.get(k).copied().unwrap_or_default();
                    if waves.iter().all(|w| w[2] == 0.0) {
                        self.still = Some(block.0[1]);
                    } else {
                        self.shores.extend(strewn(model, 48));
                        self.pools.push(block);
                    }
                    self.waters.push((id.0, colour, waves));
                }
                (MARK, _) => self.coats.push((sort, id, block)),
                (LOW, _) => self.meadow.takes(id, model)?,
                (WOOD, None) => self.half = Some((id, block)),
                (WOOD, Some((near, block))) => {
                    self.wood.push((sort, Forms::two(near, id, block)));
                }
                _ => self.stones.push((id, block)),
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
        self.lowest = self.ground.lowest() - BEYOND;
        let mut begins = vec![0; WOODS.len()];
        for (k, begin) in begins.iter_mut().enumerate() {
            *begin = self.wood.iter().take_while(|w| w.0 < k).count();
        }
        for t in &mut self.things {
            let block = if t.wood {
                t.form = begins
                    .get(t.form / 2)
                    .map_or(usize::MAX, |b| b + t.form % 2);
                self.wood.get(t.form).map(|w| w.1.block())
            } else {
                self.stones.get(3 * t.form).map(|s| s.1)
            };
            let block = block.unwrap_or_default();
            t.ball = sight::moved(&t.at, round(block));
            t.block = sight::moved_block(&t.at, block);
        }
        self.gathers();
    }

    /// Puts what stands in the order of the yards it is in.
    fn gathers(&mut self) {
        let half = self.ground.half();
        let across = (2.0 * half / YARD) as usize + 1;
        let k = |v: f32| (((v + half) / YARD).max(0.0) as usize).min(across - 1);
        let yard = |t: &Thing| k(t.ball.0[2]) * across + k(t.ball.0[0]);
        self.things.sort_by_key(yard);
        // (The veil is told of them in this order from now on.)
        let hides = self.things.iter_mut().filter_map(|t| t.hides.as_mut());
        hides.enumerate().for_each(|(k, hide)| *hide = k);
        let mut from = 0;
        for all in self.things.chunk_by(|a, b| yard(a) == yard(b)) {
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            for (mid, half) in all.iter().map(|t| t.block) {
                for k in 0..3 {
                    low[k] = low[k].min(mid[k] - half[k]);
                    high[k] = high[k].max(mid[k] + half[k]);
                }
            }
            from += all.len();
            let block = super::boxed(low, sub(high, low));
            self.yards.push((block, from));
        }
    }

    /// Some more of what grows, out of `vaxter.bin`.
    fn grows(&mut self) -> Result<bool, VyError> {
        let file = self.id(PLANTS_FILE);
        self.meadow.grows(|| res::read(file), &self.ground)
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
        vy_sdk::span!("place: ground");
        self.mirror.set(self.level(sight));
        let sight = &self.seen_here(sight);
        self.sky.meshes(f, sight, &self.heaven())?;
        let mut laid = 0.0;
        let (parts, here) = (self.built.seen.from(sight.eye()), place([0.0; 3], 0.0));
        for (k, (coat, (id, fuel), block)) in self.coats.iter().enumerate() {
            let Some(&(image, tint, gloss)) = COATS.get(*coat) else {
                continue;
            };
            let shades = BODIES.contains(coat);
            let shade = || sight.sees_block_shadow(block) || parts.is_some() && about(sight, block);
            if !(among(parts, k) && (sight.sees_block(block) || shades && shade())) {
                continue;
            }
            let mut mesh = Mesh::new(here);
            (mesh.image, mesh.gloss, mesh.tint) = (Some(self.id(image)), gloss, [tint; 3]);
            // What lies on the ground throws no shadow of its own.
            mesh.casts = shades;
            f.mesh(*id, &mesh)?;
            laid += fuel + THING;
        }
        vy_sdk::span!("place: built");
        let own = [CLIFF, BED, BOTTOM].map(|k| self.id(k));
        laid += self.built.meshes(f, sight, own, self.light().bowl)?;
        self.laid.set(laid);
        Ok(())
    }

    /// What its surfaces are made of, its haze and its wind at `now` seconds:
    /// after the look, before what bends and what there is many of. A list has
    /// them in one order, so `own` is what the page's own images are made of:
    /// the figures', for one.
    pub fn matters(&self, f: &mut Frame, now: f32, own: &[Matter]) -> Result<(), VyError> {
        self.matters_cut(f, now, own, &[])
    }

    /// The same, and which of the page's own images have holes in them: a
    /// figure whose hair is cards with strands.
    pub fn matters_cut(
        &self,
        f: &mut Frame,
        now: f32,
        own: &[Matter],
        holes: &[Cut],
    ) -> Result<(), VyError> {
        vy_sdk::span!("place: matters");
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
        self.built.reliefs(f)?;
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
        for cut in holes {
            f.cut(cut)?;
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
            // What lies on the ice is seen through, and not cut out.
            if image == BED && self.still.is_some() {
                continue;
            }
            // And a path trodden in snow has no holes: snow that had would be
            // taken for a leaf.
            if image == TRAIL && self.weather.snow > 0.0 {
                continue;
            }
            f.cut(&Cut {
                image: self.id(image),
                edge,
            })?;
        }
        self.built.cuts(f)?;
        if let Some(height) = self.mirror.get() {
            let ripple = if self.still.is_some() { 0.0 } else { RIPPLE };
            f.mirror(&Mirror { height, ripple })?;
        }
        for (image, amount) in [
            (PLANTS, 0.26),
            (OAK, 0.80),
            (BIRCH, 0.95),
            (ROWAN, 0.85),
            (FIR, 0.20),
            (PINE, 0.28),
            (BOTTOM, self.weather.snow),
            (TRAIL, self.weather.snow),
        ] {
            // (Ground that is not snow lets nothing through.)
            if amount <= 0.0 {
                continue;
            }
            f.sheer(&Sheer {
                image: self.id(image),
                amount,
            })?;
        }
        self.built.sheers(f)?;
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
        self.built.sways(f, wind, (1.7 * now) % TAU)?;
        Ok(())
    }

    /// A frame of `dt` seconds begins, before [`Place::many`]. The trees that
    /// stand between `eye` and `what` are taken away, and `figures` is what
    /// the page's own figures cost ([`vy_sdk::figure::Figure::fuel`]): what is
    /// green has the fuel they leave ([`vy_sdk::thrift`]).
    pub fn frames(&mut self, dt: f32, (eye, what): (V3, V3), figures: f32) {
        (self.dt, self.figures) = (dt, figures);
        let Some(shape) = &self.shape else { return };
        let hide = self.things.iter().filter(|t| t.hides.is_some());
        let things: Vec<(M34, &Shape)> = hide.map(|t| (t.at, shape)).collect();
        self.veil.step(dt, eye, what, &things);
    }

    /// Everything that stands and grows, as far as it is seen from `eye`.
    pub fn many(&self, f: &mut Frame, sight: &Sight, eye: V3) -> Result<(), VyError> {
        vy_sdk::span!("place: trees");
        let mut left = self.thrift.get();
        left.begins(self.dt, REST + self.laid.get() + self.figures);
        let ease = left.ease();
        let sight = &self.seen_here(sight);
        let mut beds: [Vec<Instance>; 3 * ROCKS.len()] = Default::default();
        let mut grove = Grove::new(self.wood.len());
        let parts = self.built.seen.from(eye);
        let mut from = 0;
        for (yard, to) in &self.yards {
            let all = from..*to;
            from = *to;
            let (one, shade) = (sight.sees_block(yard), sight.sees_block_shadow(yard));
            if !(one || shade) {
                continue;
            }
            for t in self.things.get(all).unwrap_or_default() {
                let k = t.nth;
                if t.hides.is_some_and(|k| self.veil.left(k) < 0.5)
                    || !among(parts, self.built.parts() + k)
                {
                    continue;
                }
                let (mid, r) = t.ball;
                let d = [mid[0] - eye[0], mid[1] - eye[1], mid[2] - eye[2]];
                let seen = one && sight.sees_block(&t.block);
                let shade = || shade && sight.sees_block_shadow(&t.block);
                let here = Instance {
                    matrix: t.at,
                    tint: t.tint,
                };
                if t.wood {
                    let off = sqrt(d[0] * d[0] + d[2] * d[2]);
                    if !(seen || off < 45.0 && shade()) {
                        continue;
                    }
                    let Some((_, forms)) = self.wood.get(t.form) else {
                        continue;
                    };
                    // (Not all at once: each has its own place to go over.)
                    let plain = if self.close < 1.0 { PLAIN } else { FAR };
                    let plain = plain.0 + (plain.1 - plain.0) * ease;
                    if off > plain + 0.5 * (k % 7) as f32 {
                        grove.plainly(t.form, forms, here);
                    } else {
                        let off = off / self.close + SOONER * ease;
                        grove.stands(t.form, forms, off, (COARSE, seen), here);
                    }
                    continue;
                }
                // As large as it is in a window 690 pixels high.
                let far = sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).max(0.1);
                let wide = 770.0 * r / far;
                if wide < SPECK || !(seen || r > SHADES && shade()) {
                    continue;
                }
                let crag = t.form >= CRAGS;
                let form = thrift::stone(crag, wide, ease);
                // A crag's plain forms have the picture of the rock they lie on,
                // which is darker than its own.
                let light = if crag && form > 0 { DARKER } else { 1.0 };
                if let Some(bed) = beds.get_mut(3 * t.form + form) {
                    bed.push(Instance {
                        tint: t.tint.map(|v| (light * v).min(2.0)),
                        ..here
                    });
                }
            }
        }
        vy_sdk::span!("place: trees listed");
        grove.draws(f, &mut left, |k| {
            let (sort, forms) = self.wood.get(k)?;
            Some((forms, self.id(WOODS[*sort % WOODS.len()])))
        })?;
        for (k, instances) in beds.iter().enumerate().filter(|b| !b.1.is_empty()) {
            let Some(((id, fuel), _)) = self.stones.get(k) else {
                break;
            };
            left.spends(THING + (fuel + INSTANCE) * instances.len() as f32);
            let image = if k % 3 > 0 && k / 3 >= CRAGS {
                CLIFF
            } else {
                ROCKS[k / 3]
            };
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
        let fuel = left.left();
        self.thrift.set(left);
        let image = self.id(PLANTS);
        // Where nothing grows but tufts in the rock's cracks they are not
        // missed a little way off.
        let best = if self.close < 1.0 { 0.6 } else { 1.0 };
        self.meadow
            .draws(f, sight, eye, image, (self.dt, fuel, best))
    }

    /// The water at `now` seconds, and the clouds and the sun behind it: after
    /// everything that is solid, before the page's own glass.
    pub fn waters(&self, f: &mut Frame, sight: &Sight, now: f32) -> Result<(), VyError> {
        vy_sdk::span!("place: water and sky");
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
        self.sky.glass(f, &self.heaven(), now)?;
        self.built.glass(f, sight, self.id(BED))?;
        if self.built.none() {
            return Ok(());
        }
        // What floats in the air is lit by all of the sky and some of the sun.
        let light = self.light();
        let lit = core::array::from_fn(|k| {
            1.1 * light.sky[k] + 0.5 * light.ground[k] + 0.45 * light.sun[k]
        });
        let image = self.built.weather();
        let air = (now, light.wind, lit);
        vy_sdk::span!("place: weather");
        self.weather.draws(f, sight, image, air, &self.lamps, &|p| {
            self.ground.height(p)
        })
    }
}
