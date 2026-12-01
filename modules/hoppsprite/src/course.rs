//! A course ("bana"): the platforms of the way, what hangs over them,
//! who walks there and what is only there to be seen.
//!
//! The first course is made by hand and stands here as tables. The
//! others are built from their number ([`Course::build`]): the same
//! number gives the same course on every machine, for the numbers it is
//! drawn from are whole and what is done with them is additions and
//! multiplications in a fixed order (SPEC-2.1.5). A course is data the
//! world and the picture read; nothing in it changes while it is played.
//!
//! What makes a built course one that can be finished is not argued
//! here but tried: a player made of code walks every one of them to its
//! beacon in the tests, with every coin and every heart, without a fall
//! and without being hit.

use crate::view::{sqrt, Aabb, V3};
use crate::world::{GRAVITY, JUMP, RUN, THICK};
use alloc::vec;
use alloc::vec::Vec;

/// How many courses there are.
pub const COURSES: u8 = 24;
/// How many looks the courses have between them; six courses share one.
pub const LOOKS: u8 = 4;

/// What a platform is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Stands still.
    Ground,
    /// Moves there and back.
    Mover,
    /// Throws the figure up.
    Spring,
    /// The last island, with the beacon.
    Goal,
}

/// A platform: where its top's middle is at rest, how wide and deep it
/// is, and how it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slab {
    /// The middle of the top, across.
    pub x: f32,
    /// The height of the top.
    pub top: f32,
    /// The middle of the top, away.
    pub z: f32,
    /// Width, along x.
    pub w: f32,
    /// Depth, along z.
    pub d: f32,
    /// What it is.
    pub kind: Kind,
    /// Landing here makes it the place to start again from.
    pub check: bool,
    /// How far it moves from rest, there and back.
    pub travel: V3,
    /// The time there and back; 0 for a platform that stands still.
    pub period_ms: i32,
}

const fn slab(x: f32, top: f32, z: f32, w: f32, d: f32, kind: Kind, check: bool) -> Slab {
    Slab {
        x,
        top,
        z,
        w,
        d,
        kind,
        check,
        travel: [0.0; 3],
        period_ms: 0,
    }
}

const fn mover(x: f32, top: f32, z: f32, w: f32, d: f32, travel: V3, period_ms: i32) -> Slab {
    Slab {
        x,
        top,
        z,
        w,
        d,
        kind: Kind::Mover,
        check: false,
        travel,
        period_ms,
    }
}

/// The first course, made by hand, in the order it is walked: every
/// platform is reached from the one before it, except the side platform
/// 7, which is reached from 6 and left the same way.
const FIRST_SLABS: [Slab; 16] = [
    slab(0.0, 0.0, 0.0, 6.0, 6.0, Kind::Ground, true),
    slab(0.0, 0.0, 5.2, 2.4, 2.4, Kind::Ground, false),
    slab(0.0, 0.7, 8.4, 2.4, 2.4, Kind::Ground, false),
    slab(2.9, 1.4, 10.9, 2.2, 2.2, Kind::Ground, false),
    slab(5.8, 1.4, 13.4, 2.2, 2.2, Kind::Ground, false),
    mover(5.8, 1.4, 16.6, 2.4, 2.2, [-5.8, 0.0, 0.0], 6000),
    slab(0.0, 1.4, 20.4, 5.0, 4.0, Kind::Ground, true),
    slab(4.4, 1.4, 21.0, 1.8, 1.8, Kind::Ground, false),
    slab(-3.6, 2.1, 23.2, 1.8, 1.8, Kind::Ground, false),
    slab(-5.8, 2.8, 25.6, 1.8, 1.8, Kind::Ground, false),
    slab(-3.4, 3.5, 28.0, 1.8, 1.8, Kind::Ground, false),
    slab(0.2, 3.5, 30.6, 4.4, 3.0, Kind::Ground, true),
    slab(3.6, 3.5, 31.0, 1.4, 1.4, Kind::Spring, false),
    slab(3.6, 6.6, 34.4, 2.8, 2.8, Kind::Ground, false),
    mover(3.6, 6.6, 37.9, 2.4, 2.4, [0.0, 0.0, 4.6], 6500),
    slab(3.6, 6.6, 47.0, 5.0, 4.4, Kind::Goal, false),
];

/// The first course's coins: where the middle of each hangs.
const FIRST_COINS: [V3; 12] = [
    [0.0, 1.0, 5.2],
    [0.0, 1.7, 8.4],
    [2.9, 2.4, 10.9],
    [5.8, 2.4, 13.4],
    [4.6, 2.4, 16.6],
    [0.0, 2.4, 20.4],
    [4.4, 2.4, 21.0],
    [-5.8, 3.8, 25.6],
    [0.2, 4.5, 30.6],
    [3.6, 7.6, 32.5],
    [3.6, 7.6, 40.2],
    [3.6, 7.6, 34.4],
];

/// How far along its way something is that goes there and back in
/// `period_ms`: 0 at rest, 1 at the far end, eased, with a rest at each
/// end.
pub fn sway(clock_ms: i32, period_ms: i32) -> f32 {
    let t = clock_ms.rem_euclid(period_ms) as f32 / period_ms as f32;
    let there = if t < 0.5 { 2.0 * t } else { 2.0 - 2.0 * t };
    let v = ((there - 0.1) / 0.8).clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// How far `slab` is from rest at `clock_ms`.
pub fn offset(slab: &Slab, clock_ms: i32) -> V3 {
    if slab.period_ms == 0 {
        return [0.0; 3];
    }
    let eased = sway(clock_ms, slab.period_ms);
    [
        slab.travel[0] * eased,
        slab.travel[1] * eased,
        slab.travel[2] * eased,
    ]
}

/// What a foe is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Foe {
    /// Walks an island from side to side. A jump on its head is the end
    /// of it.
    Walker,
    /// Walks like the walker, with spikes on its back: nothing to jump on.
    Spike,
    /// Hovers across a gap. A jump on it is the end of it and a step up.
    Flyer,
}

/// A foe: where its feet are at rest and how it goes there and back.
/// Where it is is a function of the clock alone, like a platform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mob {
    /// What it is.
    pub kind: Foe,
    /// The middle of its feet at rest.
    pub at: V3,
    /// How far it goes from rest, there and back.
    pub travel: V3,
    /// The time there and back.
    pub period_ms: i32,
    /// Where in its period it is when the clock starts.
    pub phase_ms: i32,
}

impl Mob {
    /// Half its width and depth.
    pub fn half(&self) -> f32 {
        match self.kind {
            Foe::Walker => 0.34,
            Foe::Spike | Foe::Flyer => 0.38,
        }
    }

    /// Its height.
    pub fn tall(&self) -> f32 {
        match self.kind {
            Foe::Walker => 0.6,
            Foe::Spike => 0.56,
            Foe::Flyer => 0.42,
        }
    }

    /// A jump on it is the end of it.
    pub fn soft(&self) -> bool {
        self.kind != Foe::Spike
    }

    /// The middle of its feet at `clock_ms`.
    pub fn place(&self, clock_ms: i32) -> V3 {
        let e = sway(clock_ms.wrapping_add(self.phase_ms), self.period_ms);
        [
            self.at[0] + self.travel[0] * e,
            self.at[1] + self.travel[1] * e,
            self.at[2] + self.travel[2] * e,
        ]
    }

    /// 1 on its way out, -1 on its way back.
    pub fn heading(&self, clock_ms: i32) -> f32 {
        let t = clock_ms
            .wrapping_add(self.phase_ms)
            .rem_euclid(self.period_ms);
        if 2 * t < self.period_ms {
            1.0
        } else {
            -1.0
        }
    }

    /// Its box at `clock_ms`.
    pub fn body(&self, clock_ms: i32) -> Aabb {
        let [x, y, z] = self.place(clock_ms);
        let h = self.half();
        Aabb {
            min: [x - h, y, z - h],
            max: [x + h, y + self.tall(), z + h],
        }
    }
}

/// An island that is only there to be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Isle {
    /// Its middle across.
    pub x: f32,
    /// The height of its top.
    pub top: f32,
    /// Its middle away.
    pub z: f32,
    /// Its size across.
    pub w: f32,
    /// Its size away.
    pub d: f32,
}

const fn isle_at(x: f32, top: f32, z: f32, w: f32, d: f32) -> Isle {
    Isle { x, top, z, w, d }
}

/// How thick an island that is only seen is.
pub const ISLE_THICK: f32 = 0.6;
/// The first course's islands that are only there to be seen: the first
/// [`FIRST_NEAR`] beside the way, where no jump lands on them (a test
/// measures it), the rest far below it.
const FIRST_NEAR: usize = 12;
const FIRST_ISLES: [Isle; 24] = [
    isle_at(-10.0, -1.2, 6.0, 2.6, 2.6),
    isle_at(10.5, 0.4, 3.5, 2.2, 3.0),
    isle_at(-10.5, 0.6, 15.0, 3.0, 2.4),
    isle_at(14.1, 2.4, 20.0, 2.8, 2.8),
    isle_at(-11.0, 3.8, 33.0, 3.2, 2.6),
    isle_at(12.5, 4.4, 30.0, 2.0, 2.0),
    isle_at(-5.6, 5.2, 41.0, 2.6, 2.6),
    isle_at(12.5, 7.4, 44.0, 3.0, 3.0),
    isle_at(-9.0, 7.0, 52.0, 3.4, 3.0),
    isle_at(3.0, 8.4, 58.0, 4.0, 3.0),
    isle_at(16.0, -2.0, 12.0, 2.0, 2.0),
    isle_at(-14.0, 1.5, 24.0, 2.4, 2.4),
    isle_at(-13.0, -10.0, 10.0, 6.0, 5.0),
    isle_at(9.0, -11.5, 16.0, 7.0, 6.0),
    isle_at(-4.0, -12.5, 30.0, 8.0, 6.0),
    isle_at(17.0, -10.5, 34.0, 6.0, 6.0),
    isle_at(-19.0, -11.0, 40.0, 7.0, 7.0),
    isle_at(6.0, -13.0, 50.0, 9.0, 7.0),
    isle_at(-9.0, -10.5, 58.0, 6.0, 5.0),
    isle_at(20.0, -12.0, 60.0, 8.0, 6.0),
    isle_at(-22.0, -12.5, 70.0, 8.0, 8.0),
    isle_at(3.0, -11.0, 74.0, 7.0, 6.0),
    isle_at(14.0, -13.0, 84.0, 9.0, 8.0),
    isle_at(-10.0, -12.0, 88.0, 8.0, 6.0),
];

/// A tree: where it stands, how big it is, whether it is in bloom, the
/// lowest level it is drawn at, and the island of [`Course::isles`] it
/// stands on when it is not on the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    /// Its foot.
    pub at: V3,
    /// Its size; one is about as tall as the figure and a half.
    pub size: f32,
    /// In bloom.
    pub bloom: bool,
    /// The lowest level it is drawn at.
    pub from: u8,
    /// The island it stands on, or [`ON_THE_WAY`].
    pub isle: u8,
}

const fn tree_at(at: V3, size: f32, bloom: bool, from: u8, isle: u8) -> Tree {
    Tree {
        at,
        size,
        bloom,
        from,
        isle,
    }
}

/// The island of a tree that stands on the way.
pub const ON_THE_WAY: u8 = u8::MAX;
/// The first course's trees. The first [`FIRST_WAY_TREES`] stand on the
/// way: things of their own in the order of drawing, for the figure runs
/// around them (and through them: they are not in the rules), at the far
/// corners, where the figure is seldom behind them. Then those on the
/// islands beside the way (from level 3) and far below (4), drawn with
/// their island; of two on one island the far one stands first.
const FIRST_WAY_TREES: usize = 9;
const FIRST_TREES: [Tree; 28] = [
    tree_at([2.4, 0.0, 2.4], 1.15, false, 2, ON_THE_WAY),
    tree_at([-2.5, 0.0, 0.6], 0.9, false, 2, ON_THE_WAY),
    tree_at([2.5, 0.0, -1.0], 0.75, true, 2, ON_THE_WAY),
    tree_at([2.0, 1.4, 21.9], 1.0, false, 2, ON_THE_WAY),
    tree_at([-2.05, 1.4, 19.4], 0.7, true, 2, ON_THE_WAY),
    tree_at([0.4, 3.5, 31.75], 0.85, false, 2, ON_THE_WAY),
    tree_at([4.6, 6.6, 35.4], 0.7, false, 2, ON_THE_WAY),
    tree_at([1.6, 6.6, 48.7], 1.1, true, 2, ON_THE_WAY),
    tree_at([5.6, 6.6, 48.7], 1.1, true, 2, ON_THE_WAY),
    tree_at([-10.0, -1.2, 6.3], 1.0, false, 3, 0),
    tree_at([-10.9, 0.6, 15.3], 1.2, true, 3, 2),
    tree_at([14.4, 2.4, 20.4], 1.1, false, 3, 3),
    tree_at([-11.3, 3.8, 33.2], 1.0, false, 3, 4),
    tree_at([12.7, 7.4, 44.3], 1.2, true, 3, 7),
    tree_at([-9.2, 7.0, 52.3], 1.3, false, 3, 8),
    tree_at([4.2, 8.4, 58.4], 0.8, true, 3, 9),
    tree_at([2.4, 8.4, 58.2], 1.2, false, 3, 9),
    tree_at([-14.0, 1.5, 24.2], 0.9, false, 3, 11),
    tree_at([-14.0, -10.0, 10.5], 2.0, false, 4, 12),
    tree_at([10.0, -11.5, 17.0], 2.2, false, 4, 13),
    tree_at([7.5, -11.5, 15.0], 1.6, true, 4, 13),
    tree_at([-5.0, -12.5, 31.0], 2.4, false, 4, 14),
    tree_at([18.0, -10.5, 35.0], 2.0, true, 4, 15),
    tree_at([-20.0, -11.0, 41.0], 2.2, false, 4, 16),
    tree_at([7.0, -13.0, 51.0], 2.5, false, 4, 17),
    tree_at([4.0, -13.0, 49.0], 1.8, true, 4, 17),
    tree_at([21.0, -12.0, 61.0], 2.2, false, 4, 19),
    tree_at([3.5, -11.0, 74.5], 2.4, false, 4, 21),
];

/// One course.
#[derive(Clone, PartialEq)]
pub struct Course {
    /// Its number, from 1.
    pub number: u8,
    /// The platforms of the way.
    pub slabs: Vec<Slab>,
    /// The platform with the beacon.
    pub goal: usize,
    /// The coins: where the middle of each hangs. At most 32.
    pub coins: Vec<V3>,
    /// The islands that are only seen: the first `near_isles` beside the
    /// way, the rest far below it.
    pub isles: Vec<Isle>,
    /// See `isles`.
    pub near_isles: usize,
    /// The trees: the first `way_trees` on the way, the rest on `isles`.
    pub trees: Vec<Tree>,
    /// See `trees`.
    pub way_trees: usize,
    /// The foes. At most 16.
    pub mobs: Vec<Mob>,
    /// The hearts to pick up: where the middle of each hangs. At most 8.
    pub hearts: Vec<V3>,
    /// Which of the [`LOOKS`] it has.
    pub look: u8,
    /// The time a run that earns no more for its speed takes.
    pub par_ms: i32,
}

/// A course is said by its number: what is in it is too much to read.
impl core::fmt::Debug for Course {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "Course {}", self.number)
    }
}

impl Course {
    /// The first course.
    pub fn first() -> Self {
        Self {
            number: 1,
            slabs: FIRST_SLABS.to_vec(),
            goal: FIRST_SLABS.len() - 1,
            coins: FIRST_COINS.to_vec(),
            isles: FIRST_ISLES.to_vec(),
            near_isles: FIRST_NEAR,
            trees: FIRST_TREES.to_vec(),
            way_trees: FIRST_WAY_TREES,
            mobs: Vec::new(),
            hearts: Vec::new(),
            look: 0,
            par_ms: 45_000,
        }
    }

    /// The box of platform `i` at `clock_ms`.
    pub fn box_of(&self, i: usize, clock_ms: i32) -> Aabb {
        let s = &self.slabs[i];
        let o = offset(s, clock_ms);
        let (x, y, z) = (s.x + o[0], s.top + o[1], s.z + o[2]);
        Aabb {
            min: [x - s.w / 2.0, y - THICK, z - s.d / 2.0],
            max: [x + s.w / 2.0, y, z + s.d / 2.0],
        }
    }
}

/// How far across the figure gets in a jump that starts with `speed`
/// up, before it is back down at a height `rise` above where it left;
/// 0 when it never gets that high.
pub fn reach(speed: f32, rise: f32) -> f32 {
    let under = speed * speed - 2.0 * GRAVITY * rise;
    if under <= 0.0 {
        return 0.0;
    }
    RUN * (speed + sqrt(under)) / GRAVITY
}

/// Whole numbers that look drawn by chance, the same on every machine.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// A whole number from 0 up to `n`.
    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 8) % n
    }

    fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent
    }

    /// From `lo` to `hi` in steps of a tenth.
    fn tenths(&mut self, lo: f32, hi: f32) -> f32 {
        let steps = ((hi - lo) * 10.0 + 0.5) as u32;
        lo + self.below(steps + 1) as f32 / 10.0
    }

    fn side(&mut self) -> f32 {
        if self.below(2) == 0 {
            -1.0
        } else {
            1.0
        }
    }
}

/// `v` cut down to whole tenths.
fn in_tenths(v: f32) -> f32 {
    ((v * 10.0) as u32) as f32 / 10.0
}

/// What a hop leaves from: a footprint and the height of its top. For a
/// platform that moves it is where it turns.
#[derive(Clone, Copy)]
struct From {
    x: f32,
    z: f32,
    w: f32,
    d: f32,
    top: f32,
}

impl From {
    fn of(s: &Slab) -> Self {
        Self {
            x: s.x + s.travel[0],
            z: s.z + s.travel[2],
            w: s.w,
            d: s.d,
            top: s.top + s.travel[1],
        }
    }
}

/// The most coins a course has: the world keeps a bit for each.
pub const MOST_COINS: usize = 32;
/// The most foes.
pub const MOST_MOBS: usize = 16;
/// Nothing that is only seen is nearer the way than this, across and
/// away; a test measures that no jump gets there.
const CLEAR: f32 = 8.5;
/// And no nearer where a foe goes: its head is a place to jump from.
const CLEAR_OF_FOES: f32 = 7.0;

/// A course while it is built: every piece is put a hop on from the
/// last, further away, so no two platforms are ever over each other.
struct Builder {
    c: Course,
    rng: Rng,
    /// 0 for the second course, 1 for the last.
    hard: f32,
    /// Islands to rest on so far.
    rests: u32,
    /// The next thing to pick up is a heart.
    heart: bool,
}

impl Builder {
    fn last(&self) -> From {
        From::of(&self.c.slabs[self.c.slabs.len() - 1])
    }

    /// The middle of a platform `w` by `d` a hop of `gap` on from `f`:
    /// straight on with a step to the side, or, when `slant` is -1 or 1,
    /// off to that side, three parts across to four away.
    fn on_from(&mut self, f: &From, w: f32, d: f32, gap: f32, slant: f32) -> (f32, f32) {
        // Not further out than the eye follows.
        let slant = if (f.x + slant * 4.0).abs() > 8.0 {
            -slant
        } else {
            slant
        };
        if slant == 0.0 {
            let room = in_tenths(((f.w + w) / 2.0 - 0.9).clamp(0.0, 1.2));
            let shift = self.rng.tenths(-room, room);
            (f.x + shift, f.z + f.d / 2.0 + gap + d / 2.0)
        } else {
            (
                f.x + slant * ((f.w + w) / 2.0 + 0.6 * gap),
                f.z + f.d / 2.0 + 0.8 * gap + d / 2.0,
            )
        }
    }

    /// How wide a gap to hop: a part of what a jump with `speed` up
    /// covers on its way to `rise` higher, a larger part the harder the
    /// course, in tenths.
    fn gap(&mut self, speed: f32, rise: f32) -> f32 {
        let most = 0.34 + 0.36 * self.hard;
        let part = 0.24 + (most - 0.24) * self.rng.below(11) as f32 / 10.0;
        in_tenths(part * reach(speed, rise)).max(0.5)
    }

    /// How much higher the next platform is, from a top at `top`.
    fn rise(&mut self, top: f32) -> f32 {
        let r = self.rng.below(100);
        let up = if self.hard > 0.6 && r.is_multiple_of(3) {
            1.3
        } else if self.hard > 0.3 && r.is_multiple_of(2) {
            1.0
        } else {
            0.7
        };
        if top > 7.0 {
            if r < 50 {
                -0.7
            } else {
                -1.4
            }
        } else if r < 40 {
            0.0
        } else if r < 75 || top < 1.4 {
            up
        } else if r < 90 {
            -0.7
        } else {
            -1.4
        }
    }

    /// Something to pick up at `at`: a coin, or the heart when it is due.
    fn pick(&mut self, at: V3) {
        if self.heart {
            self.heart = false;
            self.c.hearts.push(at);
        } else if self.c.coins.len() < MOST_COINS {
            self.c.coins.push(at);
        }
    }

    /// A small island a hop on, and from the ninth course now and then
    /// someone who hovers across the gap.
    fn hop(&mut self) {
        let f = self.last();
        let rise = self.rise(f.top);
        let gap = self.gap(JUMP, rise);
        let least = in_tenths(2.4 - 0.8 * self.hard);
        let (w, d) = (
            self.rng.tenths(least, least + 0.4),
            self.rng.tenths(least, least + 0.4),
        );
        let slant = if self.rng.chance(35) {
            self.rng.side()
        } else {
            0.0
        };
        let (x, z) = self.on_from(&f, w, d, gap, slant);
        let top = f.top + rise;
        self.c
            .slabs
            .push(slab(x, top, z, w, d, Kind::Ground, false));
        let often = 20 + (25.0 * self.hard) as u32;
        if slant == 0.0
            && self.c.number >= 9
            && gap >= 1.2
            && self.c.mobs.len() < MOST_MOBS
            && self.rng.chance(often)
        {
            let period_ms = 3400 - (800.0 * self.hard) as i32;
            self.c.mobs.push(Mob {
                kind: Foe::Flyer,
                at: [
                    (f.x + x) / 2.0 - 1.8,
                    f.top.max(top) + 0.35,
                    f.z + f.d / 2.0 + gap / 2.0,
                ],
                travel: [3.6, 0.0, 0.0],
                period_ms,
                phase_ms: self.rng.below(period_ms as u32) as i32,
            });
        }
        self.pick([x, top + 1.0, z]);
    }

    /// A platform that moves, away, across or up, and an island where
    /// it turns.
    fn ride(&mut self) {
        let f = self.last();
        let gap = self.rng.tenths(0.9, 1.2);
        let (w, d) = (2.4, 2.2);
        let (x, z) = (f.x, f.z + f.d / 2.0 + gap + d / 2.0);
        let far = self.rng.tenths(3.5, 6.0);
        let r = self.rng.below(100);
        let travel = if r < 40 {
            [0.0, 0.0, far]
        } else if r < 78 {
            [if f.x > 0.0 { -far } else { far }, 0.0, 0.0]
        } else if self.hard > 0.2 && f.top < 6.0 {
            [0.0, self.rng.tenths(2.4, 3.4), 0.0]
        } else {
            [0.0, 0.0, far]
        };
        let period_ms = 6800 - (1600.0 * self.hard) as i32;
        self.c
            .slabs
            .push(mover(x, f.top, z, w, d, travel, period_ms));
        // Coins where it is sure to carry the figure through them.
        let along = |part: f32| {
            [
                x + travel[0] * part,
                f.top + travel[1] * part + 1.0,
                z + travel[2] * part,
            ]
        };
        if travel[2] != 0.0 {
            self.pick(along(0.3));
            self.pick(along(0.65));
        } else if travel[1] != 0.0 {
            self.pick(along(0.3));
        }
        // One that goes across can be boarded and left anywhere on its
        // way: nothing hangs over it.
        let turn = self.last();
        let gap = self.rng.tenths(0.9, 1.2);
        let (lw, ld) = (2.8, 2.6);
        let lz = turn.z + d / 2.0 + gap + ld / 2.0;
        self.c
            .slabs
            .push(slab(turn.x, turn.top, lz, lw, ld, Kind::Ground, false));
        self.pick([turn.x, turn.top + 1.0, lz]);
    }

    /// A spring and, high over it, an island to come down on.
    fn spring(&mut self) {
        let f = self.last();
        let gap = self.rng.tenths(0.6, 0.9);
        let slant = if self.rng.chance(50) {
            self.rng.side()
        } else {
            0.0
        };
        let (x, z) = self.on_from(&f, 1.4, 1.4, gap, slant);
        self.c
            .slabs
            .push(slab(x, f.top, z, 1.4, 1.4, Kind::Spring, false));
        let rise = self.rng.tenths(2.6, 3.2);
        let gap = self.gap(crate::world::SPRING, rise).min(1.6);
        let (w, d) = (2.8, 2.8);
        let lz = z + 0.7 + gap + d / 2.0;
        let top = f.top + rise;
        self.c
            .slabs
            .push(slab(x, top, lz, w, d, Kind::Ground, false));
        self.pick([x, top + 1.0, lz]);
    }

    /// A large island with a flag, and from the second course someone
    /// who walks it from side to side: in the far half, and on the later
    /// courses in the near half too. The middle is free to stand in.
    fn rest(&mut self) {
        let f = self.last();
        let r = self.rng.below(4);
        let rise = if f.top > 7.0 {
            -0.7
        } else if r == 1 {
            0.7
        } else if r == 3 && f.top >= 0.7 {
            -0.7
        } else {
            0.0
        };
        let gap = self.gap(JUMP, rise).min(1.6);
        let (w, d) = (self.rng.tenths(5.0, 6.0), self.rng.tenths(4.6, 5.2));
        let (x, z) = self.on_from(&f, w, d, gap, 0.0);
        let top = f.top + rise;
        self.c.slabs.push(slab(x, top, z, w, d, Kind::Ground, true));
        self.pick([x, top + 1.0, z]);
        self.rests += 1;
        let n = self.c.number;
        let lanes = if n >= 12 && self.rests.is_multiple_of(2) {
            2
        } else if n >= 6 || self.rests % 2 == 1 {
            1
        } else {
            0
        };
        for lane in 0..lanes {
            if self.c.mobs.len() >= MOST_MOBS {
                break;
            }
            let lz = if lane == 0 { z + d / 4.0 } else { z - d / 4.0 };
            let kind = if n >= 5 && self.rng.chance(35) {
                Foe::Spike
            } else {
                Foe::Walker
            };
            let speed = 1.4 + 1.2 * self.hard;
            let (x0, x1) = (x - w / 2.0 + 1.2, x + w / 2.0 - 1.6);
            // Four fifths of its time it is on its way.
            let period_ms = (2500.0 * (x1 - x0) / speed) as i32;
            self.c.mobs.push(Mob {
                kind,
                at: [x0, top, lz],
                travel: [x1 - x0, 0.0, 0.0],
                period_ms,
                phase_ms: self.rng.below(period_ms as u32) as i32,
            });
        }
    }

    /// The last island, with the beacon.
    fn goal(&mut self) {
        let f = self.last();
        let gap = self.rng.tenths(0.9, 1.2);
        let (w, d) = (5.0, 4.4);
        self.c.slabs.push(slab(
            f.x,
            f.top,
            f.z + f.d / 2.0 + gap + d / 2.0,
            w,
            d,
            Kind::Goal,
            false,
        ));
        self.c.goal = self.c.slabs.len() - 1;
    }

    /// True when an island `w` by `d` at (`x`, `z`) is far from every
    /// platform of the way, wherever it is on its way.
    fn clear(&self, x: f32, z: f32, w: f32, d: f32) -> bool {
        self.c.slabs.iter().all(|s| {
            let (x0, x1) = (
                s.x.min(s.x + s.travel[0]) - s.w / 2.0,
                s.x.max(s.x + s.travel[0]) + s.w / 2.0,
            );
            let (z0, z1) = (
                s.z.min(s.z + s.travel[2]) - s.d / 2.0,
                s.z.max(s.z + s.travel[2]) + s.d / 2.0,
            );
            let gx = (x0 - (x + w / 2.0)).max(x - w / 2.0 - x1).max(0.0);
            let gz = (z0 - (z + d / 2.0)).max(z - d / 2.0 - z1).max(0.0);
            gx * gx + gz * gz >= CLEAR * CLEAR
        }) && self.c.mobs.iter().all(|m| {
            // A foe's head is a place to jump from too.
            let h = m.half();
            let (x0, x1) = (
                m.at[0].min(m.at[0] + m.travel[0]) - h,
                m.at[0].max(m.at[0] + m.travel[0]) + h,
            );
            let gx = (x0 - (x + w / 2.0)).max(x - w / 2.0 - x1).max(0.0);
            let gz = (m.at[2] - h - (z + d / 2.0))
                .max(z - d / 2.0 - m.at[2] - h)
                .max(0.0);
            gx * gx + gz * gz >= CLEAR_OF_FOES * CLEAR_OF_FOES
        })
    }

    /// What is only seen: islands beside the way, out of every jump's
    /// reach, islands far below it, and trees.
    fn scenery(&mut self) {
        let end = self.c.slabs[self.c.goal].z;
        for k in 0..12 {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let z = -2.0 + (end + 14.0) * (k as f32 + 0.5) / 12.0 + self.rng.tenths(-1.5, 1.5);
            // The platform of the way nearest in how far away it is.
            let mut near = self.c.slabs[0];
            for s in &self.c.slabs {
                if (s.z - z).abs() < (near.z - z).abs() {
                    near = *s;
                }
            }
            let (w, d) = (self.rng.tenths(2.0, 3.4), self.rng.tenths(2.0, 3.0));
            let top = near.top + self.rng.tenths(-1.5, 2.5);
            let mut x = near.x + side * self.rng.tenths(9.0, 13.0);
            for _ in 0..24 {
                if self.clear(x, z, w, d) {
                    break;
                }
                x += side;
            }
            self.c.isles.push(Isle { x, top, z, w, d });
        }
        self.c.near_isles = self.c.isles.len();
        for k in 0..12 {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let z = 8.0 + (end + 40.0) * (k as f32 + 0.5) / 12.0;
            let x = side * self.rng.tenths(7.0, 22.0);
            let top = -self.rng.tenths(10.0, 13.0);
            let (w, d) = (self.rng.tenths(6.0, 9.0), self.rng.tenths(5.0, 8.0));
            self.c.isles.push(Isle { x, top, z, w, d });
        }

        // On the way: the first island as on the first course, one at
        // the far right corner of each island with a flag, two behind
        // the beacon.
        let way = |at: V3, size: f32, bloom: bool| Tree {
            at,
            size,
            bloom,
            from: 2,
            isle: ON_THE_WAY,
        };
        self.c.trees.push(way([2.4, 0.0, 2.4], 1.15, false));
        self.c.trees.push(way([-2.5, 0.0, 0.6], 0.9, false));
        self.c.trees.push(way([2.5, 0.0, -1.0], 0.75, true));
        for i in 1..self.c.slabs.len() {
            let s = self.c.slabs[i];
            if s.check {
                let size = self.rng.tenths(0.7, 1.1);
                let bloom = self.rng.chance(30);
                self.c.trees.push(way(
                    [s.x + s.w / 2.0 - 0.7, s.top, s.z + s.d / 2.0 - 0.7],
                    size,
                    bloom,
                ));
            }
        }
        let g = self.c.slabs[self.c.goal];
        self.c
            .trees
            .push(way([g.x - 2.0, g.top, g.z + 1.7], 1.1, true));
        self.c
            .trees
            .push(way([g.x + 2.0, g.top, g.z + 1.7], 1.1, true));
        self.c.way_trees = self.c.trees.len();
        for n in 0..self.c.isles.len() {
            let i = self.c.isles[n];
            let low = n >= self.c.near_isles;
            let size = if low {
                self.rng.tenths(1.8, 2.5)
            } else {
                self.rng.tenths(0.9, 1.3)
            };
            let bloom = self.rng.chance(30);
            self.c.trees.push(Tree {
                at: [i.x + 0.1, i.top, i.z + 0.2],
                size,
                bloom,
                from: if low { 4 } else { 3 },
                isle: n as u8,
            });
        }
    }
}

impl Course {
    /// Course `number`, from 1 to [`COURSES`].
    pub fn build(number: u8) -> Self {
        let number = number.clamp(1, COURSES);
        if number == 1 {
            return Self::first();
        }
        let mut b = Builder {
            c: Self {
                number,
                slabs: vec![slab(0.0, 0.0, 0.0, 6.0, 6.0, Kind::Ground, true)],
                goal: 0,
                coins: Vec::new(),
                isles: Vec::new(),
                near_isles: 0,
                trees: Vec::new(),
                way_trees: 0,
                mobs: Vec::new(),
                hearts: Vec::new(),
                look: (number - 1) / (COURSES / LOOKS) % LOOKS,
                par_ms: 0,
            },
            rng: Rng(0x9E37_79B9u32.wrapping_mul(u32::from(number)) | 1),
            hard: f32::from(number - 2) / f32::from(COURSES - 2),
            rests: 0,
            heart: false,
        };
        let pieces = 8 + u32::from(number) / 2;
        let mut since = 0;
        for k in 0..pieces {
            if number.is_multiple_of(3) && k == pieces / 2 {
                b.heart = true;
            }
            if since >= 3 {
                b.rest();
                since = 0;
                continue;
            }
            let r = b.rng.below(100);
            let ride = 18 + (14.0 * b.hard) as u32;
            if r < ride {
                b.ride();
            } else if r < ride + 14 && b.last().top <= 6.0 {
                b.spring();
            } else {
                b.hop();
            }
            since += 1;
        }
        b.goal();
        let movers = b.c.slabs.iter().filter(|s| s.period_ms != 0).count();
        b.c.par_ms = 2500 * (b.c.slabs.len() + movers) as i32;
        b.scenery();
        b.c
    }
}
