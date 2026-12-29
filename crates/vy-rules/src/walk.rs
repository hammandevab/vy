//! How a body walks, slides, steps, leaps and falls on a ground given as
//! heights, sixty times a second, the same to the bit in a page and in its
//! room.
//!
//! Nothing here but `+ − × ÷` and a square root is used, and those are the
//! same on every machine. A turn is given as its sine and cosine
//! ([`Block::turned`] takes them): work them out with [`crate::math`], never
//! with the machine's own, which differs from one to the next.
//!
//! The ground is a height for each place ([`Land::ground`]): stairs, slopes,
//! low walls and tables are heights too, and one steps on them or leaps up on
//! them. What has no top one can stand on (a house, a tree) is a [`Solid`].
//! Rooms on top of each other are not covered: tell which floor one is on in
//! the `Land` that is handed in.
//!
//! ```
//! use vy_rules::walk::{Ask, Gait, Land, Solid, Walker, V2};
//!
//! struct Meadow;
//! impl Land for Meadow {
//!     fn ground(&self, p: V2) -> Option<f32> { Some(0.1 * p[0]) }
//!     fn water(&self, _: V2) -> f32 { -1.0 }
//!     fn solids(&self, _: V2, _: f32, each: &mut dyn FnMut(&Solid)) {
//!         each(&Solid::Post([3.0, 0.0], 0.4));
//!     }
//! }
//! let mut hero = Walker::new([0.0, 0.0]);
//! for _ in 0..120 {
//!     hero.step(&Meadow, &Gait::HUMAN, &Ask { go: [2.0, 0.0], ..Ask::default() });
//! }
//! assert!(hero.at[0] < 2.3, "the tree stands there: {:?}", hero.at);
//! ```
//!
//! What a step costs is mostly how many [`Solid`]s it is told of: some 14 000
//! fuel for sixty of them, in a page. Tell of those that are near.

use crate::math::{ceil, sqrt};

/// A place or a way on the ground: x and z.
pub type V2 = [f32; 2];

/// One step of the world, in seconds.
pub const DT: f32 = 1.0 / 60.0;
/// How many rounds one is pushed out of what stands about, at the most.
pub const ROUNDS: usize = 4;
/// In how many pieces a single move is taken, at the most.
const PIECES: f32 = 64.0;
/// How far ahead one looks for whether a slope is a wall.
const AHEAD: f32 = 0.6;
/// The least thickness, in metres, of a wall that is only a height of the
/// ground.
pub const THIN: f32 = 0.1;

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn add(a: V2, b: V2, k: f32) -> V2 {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}

fn len(a: V2) -> f32 {
    sqrt(a[0] * a[0] + a[1] * a[1])
}

/// `a` of length 1, or nothing when it has none.
fn unit(a: V2) -> V2 {
    let l = len(a);
    if l > 1.0e-6 {
        [a[0] / l, a[1] / l]
    } else {
        [0.0; 2]
    }
}

/// A box that is turned: a house, a counter, a wall. No one gets over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    /// Its middle.
    pub at: V2,
    /// Half its sides, along its own x and z.
    pub half: V2,
    sin: f32,
    cos: f32,
}

impl Block {
    /// One along the axes.
    pub const fn new(at: V2, half: V2) -> Self {
        Self::turned(at, half, (0.0, 1.0))
    }

    /// One that is turned by the angle with this sine and cosine, from +z
    /// towards +x.
    pub const fn turned(at: V2, half: V2, (sin, cos): (f32, f32)) -> Self {
        Block { at, half, sin, cos }
    }

    /// `p` out of it by its nearest side, for a body of radius `r`.
    fn out(&self, p: V2, r: f32) -> V2 {
        let d = sub(p, self.at);
        // Most of them are far away.
        if d[0].abs().max(d[1].abs()) > self.half[0] + self.half[1] + 2.0 * r {
            return p;
        }
        let (s, c) = (self.sin, self.cos);
        let (mut x, mut z) = (d[0] * c - d[1] * s, d[0] * s + d[1] * c);
        let deep = [self.half[0] + r - x.abs(), self.half[1] + r - z.abs()];
        if deep[0] <= 0.0 || deep[1] <= 0.0 {
            return p;
        }
        if deep[0] < deep[1] {
            x += if x < 0.0 { -deep[0] } else { deep[0] };
        } else {
            z += if z < 0.0 { -deep[1] } else { deep[1] };
        }
        [self.at[0] + x * c + z * s, self.at[1] - x * s + z * c]
    }
}

/// What stands on the ground and is not leapt up on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Solid {
    /// A box.
    Block(Block),
    /// A round one, a tree or a pillar: where, and its radius.
    Post(V2, f32),
}

impl Solid {
    /// `p` out of it, for a body of radius `r`; `p` itself when it is free.
    pub fn out(&self, p: V2, r: f32) -> V2 {
        match self {
            Solid::Block(b) => b.out(p, r),
            Solid::Post(at, wide) => {
                let (d, least) = (sub(p, *at), wide + r);
                let far = len(d);
                if far >= least {
                    p
                } else if far > 0.01 {
                    add(*at, d, least / far)
                } else {
                    add(*at, [0.0, -1.0], least)
                }
            }
        }
    }
}

/// The ground one walks on, and what stands on it.
pub trait Land {
    /// How high the ground is at `p`, the tops of low walls and tables with
    /// it; `None` over water, or where there is nothing.
    fn ground(&self, p: V2) -> Option<f32>;

    /// How high the water is at `p`, or how far down one falls where there is
    /// nothing.
    fn water(&self, p: V2) -> f32;

    /// Tells `each` of all that stands within `reach` of `p`, always in the
    /// same order, in a page and in its room. More than that may be told of:
    /// it only takes longer.
    fn solids(&self, p: V2, reach: f32, each: &mut dyn FnMut(&Solid));

    /// How high one stands at `p`: on the ground, or on the water.
    fn height(&self, p: V2) -> f32 {
        self.ground(p).unwrap_or_else(|| self.water(p))
    }
}

/// How a body moves. The numbers of [`Gait::HUMAN`] come from a game, where
/// they were played with until they felt right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gait {
    /// Half as wide as it is.
    pub radius: f32,
    /// How high a step it takes without a leap.
    pub step: f32,
    /// How steep a hill it climbs: up by so much for each metre.
    pub steep: f32,
    /// Down by less than this it stays on the ground, and does not fall.
    pub sticks: f32,
    /// How fast it falls: so much faster each second.
    pub gravity: f32,
    /// How fast up a leap is: it rises `leap² / 2 / gravity`.
    pub leap: f32,
    /// So high over the ground, on its way down, it still pushes off from it:
    /// down a slope no foot is ever quite on it.
    pub footed: f32,
    /// How long a leap that was asked for too early is remembered.
    pub early: f32,
    /// Nothing asked of it takes it on faster than this, metres a second: what
    /// is asked in a room is whatever somebody sent.
    pub fast: f32,
}

impl Gait {
    /// A grown human who is a little lighter on their feet than most.
    pub const HUMAN: Gait = Gait {
        radius: 0.35,
        step: 0.42,
        steep: 1.05,
        sticks: 0.3,
        gravity: 15.0,
        leap: 5.4,
        footed: 0.22,
        early: 0.35,
        fast: 20.0,
    };

    /// Nothing higher than this over the ground is ever come up on: a leap
    /// from as high as one still pushes off, and a step at the top of it.
    /// What is to be out of reach is to be higher.
    pub fn reach(&self) -> f32 {
        self.footed + self.leap * self.leap / (2.0 * self.gravity) + self.step
    }
}

/// What is asked of a body in one step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ask {
    /// Which way it goes and how fast, metres a second.
    pub go: V2,
    /// A leap is asked for: true in the step the key goes down, and no more.
    pub leap: bool,
    /// How what it stands on moves: a stream, a ferry. In the air it does
    /// nothing.
    pub carried: V2,
}

/// What came of a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Told {
    /// It pushed off.
    pub leapt: bool,
    /// It came down, so fast.
    pub landed: Option<f32>,
    /// It is in the water, or fell into nothing: the game says what then.
    pub wet: bool,
}

/// One that walks: where it is, how high over the ground, and how fast up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walker {
    /// Where it is on the ground.
    pub at: V2,
    /// How high over the ground.
    pub y: f32,
    /// How fast up.
    pub vy: f32,
    /// For how long yet a leap is wanted.
    wants: f32,
}

crate::wire!(struct Walker { at, y, vy, wants });

impl Walker {
    /// One that stands at `at`.
    pub fn new(at: V2) -> Self {
        Walker {
            at,
            ..Walker::default()
        }
    }

    /// It has the ground under its feet, or as good as.
    pub fn footed(&self, gait: &Gait) -> bool {
        self.y <= gait.footed && self.vy <= 0.0
    }

    /// Goes on by one step of [`DT`].
    pub fn step(&mut self, land: &impl Land, gait: &Gait, ask: &Ask) -> Told {
        let mut told = Told::default();
        self.wants = if ask.leap {
            gait.early
        } else {
            (self.wants - DT).max(0.0)
        };
        let flew = self.y > 0.0 || self.vy > 0.0;
        let mut fast = -self.vy;
        if flew {
            self.vy -= gait.gravity * DT;
            fast = -self.vy;
            self.y = (self.y + self.vy * DT).max(0.0);
        }
        if self.y == 0.0 {
            self.vy = 0.0;
        }
        if self.wants > 0.0 && self.footed(gait) {
            (self.wants, self.vy) = (0.0, gait.leap);
            told.leapt = true;
        }
        let mut to = add(self.at, tamed(ask.go, gait.fast), DT);
        if self.y < gait.sticks {
            to = add(to, tamed(ask.carried, gait.fast), DT);
        }
        if to != self.at {
            self.strides(land, gait, to);
        }
        if flew && self.y == 0.0 && !told.leapt {
            told.landed = Some(fast.max(0.0));
            self.vy = 0.0;
        }
        told.wet = self.y == 0.0 && self.vy <= 0.0 && land.ground(self.at).is_none();
        told
    }

    /// Towards `to`, as far as the land lets it, in pieces no longer than it
    /// is wide; and down from a ledge when there is nothing under it. Of a
    /// longer way than 64 such pieces it goes the first 64.
    pub fn strides(&mut self, land: &impl Land, gait: &Gait, to: V2) {
        let least = gait.radius.max(0.01);
        let way = tamed(sub(to, self.at), PIECES * least);
        let to = add(self.at, way, 1.0);
        let pieces = ceil(len(way) / least).clamp(1.0, PIECES);
        for k in 0..pieces as u32 {
            // The last goes the whole way, to the bit.
            let next = if pieces == 1.0 {
                to
            } else {
                add(self.at, way, 1.0 / pieces)
            };
            let was = self.at;
            self.at = moves(land, gait, was, next, self.y);
            let drop = land.height(was) - land.height(self.at);
            if self.y > 0.0 || self.vy > 0.0 || drop > gait.sticks {
                self.y = (self.y + drop).max(0.0);
            }
            if self.at == was && k > 0 {
                break;
            }
        }
    }
}

/// `v`, no longer than `most`; nothing at all when it is no way.
fn tamed(v: V2, most: f32) -> V2 {
    let long = len(v);
    if long <= most {
        v
    } else if long.is_finite() {
        v.map(|c| c * (most / long))
    } else {
        // Too long for its square to be a number, or none.
        let big = v[0].abs().max(v[1].abs());
        if big.is_finite() {
            let v = v.map(|c| c / big);
            let k = most / len(v);
            v.map(|c| c * k)
        } else {
            [0.0; 2]
        }
    }
}

/// Whether one whose feet are `feet` high at `from` may be at `to`, as far as
/// the ground goes. A wall of the ground's own (a height, and not a [`Solid`])
/// is to be at least [`THIN`] thick, or a quick one is past it between two
/// looks.
pub fn goes(land: &impl Land, gait: &Gait, from: V2, to: V2, feet: f32) -> bool {
    let Some(up) = land.ground(to) else {
        // Into the water one may always go.
        return true;
    };
    if up > feet + gait.step {
        return false;
    }
    // On the way there too: one who is quick goes further than a wall may be
    // thick.
    let way = sub(to, from);
    let looks = ceil(len(way) / THIN) as u32;
    for k in 1..looks.min(64) {
        let p = add(from, way, k as f32 / looks as f32);
        if land.ground(p).is_some_and(|up| up > feet + gait.step) {
            return false;
        }
    }
    // A wall of rock is no slope, however small a step up it is: looked at a
    // little further on.
    let here = land.height(from);
    if feet > here + gait.sticks {
        return true;
    }
    // But a ledge is all in one of the halves, and one goes up to that: it is
    // leapt, or its height stops one.
    let way = unit(sub(to, from));
    let half = land.height(add(from, way, 0.5 * AHEAD));
    let most = 0.5 * AHEAD * gait.steep;
    half - here < most || land.height(add(from, way, AHEAD)) - half < most
}

/// Whether a body of radius `r` is free of all that stands about at `p`.
pub fn free(land: &impl Land, p: V2, r: f32) -> bool {
    let mut free = true;
    // A hair less: it was pushed out just so far.
    let r = r - 1.0e-3;
    land.solids(p, r, &mut |s| free = free && s.out(p, r) == p);
    free
}

/// Whether a body may go straight from `from` to `to`, on foot: past what
/// stands about, up no ledge, over no hole and into no water deeper than
/// `deep`. For [`ways`](crate::ways).
pub fn clear(land: &impl Land, gait: &Gait, from: V2, to: V2, deep: f32) -> bool {
    let way = sub(to, from);
    let far = crate::math::sqrt(way[0] * way[0] + way[1] * way[1]);
    let n = crate::math::ceil(far / gait.radius.max(0.1)).clamp(1.0, 4096.0) as u32;
    let mut was = from;
    for k in 1..=n {
        let p = add(from, way, k as f32 / n as f32);
        let ok = land.ground(p).is_some()
            && land.water(p) - land.height(p) <= deep
            && free(land, p, gait.radius)
            && goes(land, gait, was, p, land.height(was));
        if !ok {
            return false;
        }
        was = p;
    }
    true
}

/// `to` as far as the land lets a body go from `from`, `y` over the ground:
/// along a wall when it meets one. One move, no longer than the body is wide.
pub fn moves(land: &impl Land, gait: &Gait, from: V2, to: V2, y: f32) -> V2 {
    let (r, feet) = (gait.radius, land.height(from) + y);
    let p = [to, [to[0], from[1]], [from[0], to[1]]]
        .into_iter()
        .find(|p| goes(land, gait, from, *p, feet))
        .unwrap_or(from);
    let mut q = p;
    for _ in 0..ROUNDS {
        let was = q;
        land.solids(was, 2.0 * r, &mut |s| q = s.out(q, r));
        if q == was {
            break;
        }
    }
    // Pushed out of one thing one is not pushed into another, nor up on what
    // is too high.
    let ends = q == p || goes(land, gait, from, q, feet);
    if ends && (q == p && p == from || free(land, q, r)) || !free(land, from, r) {
        q
    } else {
        from
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ground that is reckoned, and a list of what stands on it.
    struct Yard {
        ground: fn(V2) -> Option<f32>,
        solids: Vec<Solid>,
    }

    impl Land for Yard {
        fn ground(&self, p: V2) -> Option<f32> {
            (self.ground)(p)
        }
        fn water(&self, _: V2) -> f32 {
            -1.0
        }
        fn solids(&self, _: V2, _: f32, each: &mut dyn FnMut(&Solid)) {
            self.solids.iter().for_each(each);
        }
    }

    const G: Gait = Gait::HUMAN;

    fn yard(ground: fn(V2) -> Option<f32>) -> Yard {
        Yard {
            ground,
            solids: Vec::new(),
        }
    }

    fn with(solids: &[Solid]) -> Yard {
        Yard {
            ground: |_| Some(0.0),
            solids: solids.to_vec(),
        }
    }

    fn goes_on(land: &Yard, b: &mut Walker, go: V2, steps: u32) {
        let ask = Ask {
            go,
            ..Ask::default()
        };
        for _ in 0..steps {
            b.step(land, &G, &ask);
        }
    }

    fn leaps(land: &Yard, b: &mut Walker, go: V2) -> Told {
        let ask = Ask {
            go,
            leap: true,
            ..Ask::default()
        };
        b.step(land, &G, &ask)
    }

    /// A lot that looks thrown but is the same every time.
    fn lot(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        (*seed >> 8) as f32 / 16_777_216.0
    }

    #[test]
    fn it_goes_along_a_wall_and_not_through() {
        let land = with(&[Solid::Block(Block::new([0.0, 5.0], [20.0, 0.5]))]);
        let mut b = Walker::new([0.0, 0.0]);
        goes_on(&land, &mut b, [3.0, 4.0], 300);
        assert!((b.at[0] - 15.0).abs() < 0.01, "{:?}", b.at);
        assert!((b.at[1] - 4.15).abs() < 0.01, "{:?}", b.at);
    }

    #[test]
    fn it_slides_along_a_wall_that_is_turned() {
        // An eighth of a turn.
        let k = core::f32::consts::FRAC_1_SQRT_2;
        let wall = Block::turned([0.0, 5.0], [20.0, 0.5], (k, k));
        let land = with(&[Solid::Block(wall)]);
        let mut b = Walker::new([0.0, 0.0]);
        goes_on(&land, &mut b, [0.0, 5.0], 240);
        assert!(len(sub(b.at, [0.0, 0.0])) > 8.0, "{:?}", b.at);
        assert!(free(&land, b.at, G.radius));
        // Still on the side it came from.
        assert!(
            (b.at[0] - 0.0) * k + (b.at[1] - 5.0) * k < 0.0,
            "{:?}",
            b.at
        );
    }

    /// What is asked is whatever somebody sent: the body stays where a number
    /// is one.
    #[test]
    fn nothing_that_is_asked_takes_it_out_of_the_world() {
        let land = yard(|_| Some(0.0));
        for go in [
            [3.0e38, 0.0],
            [-3.0e38, 3.0e38],
            [f32::INFINITY, 1.0],
            [f32::NAN, 0.0],
            [1.0e20, -1.0],
        ] {
            let mut b = Walker::new([1.0, 1.0]);
            for k in 0..600 {
                let was = b.at;
                let ask = Ask {
                    go,
                    carried: go,
                    leap: k % 90 == 0,
                };
                b.step(&land, &G, &ask);
                let far = len(sub(b.at, was));
                assert!(far <= 2.0 * G.fast * DT + 1.0e-3, "{go:?}: {far}");
            }
            assert!(b.at.iter().all(|v| v.is_finite()) && b.y.is_finite());
        }
    }

    #[test]
    fn a_way_is_clear_when_one_can_walk_it() {
        let mut yard = yard(|p| (p[0] < 8.0).then_some(if p[1] > 3.0 { 1.5 } else { 0.0 }));
        yard.solids.push(Solid::Post([3.0, 0.0], 0.4));
        let clear = |a, b| clear(&yard, &Gait::HUMAN, a, b, 0.4);
        assert!(clear([0.0, 2.0], [6.0, 2.0]));
        assert!(!clear([0.0, 0.0], [6.0, 0.0]), "through the post");
        assert!(!clear([0.0, 0.0], [0.0, 5.0]), "up the ledge");
        assert!(!clear([0.0, 2.0], [9.0, 2.0]), "over the edge");
    }

    #[test]
    fn it_goes_round_a_post() {
        let land = with(&[Solid::Post([0.05, 3.0], 0.5)]);
        let mut b = Walker::new([0.0, 0.0]);
        goes_on(&land, &mut b, [0.0, 4.0], 180);
        assert!(b.at[1] > 6.0 && b.at[0] < 0.0, "{:?}", b.at);
    }

    #[test]
    fn a_step_is_taken_and_a_ledge_is_leapt() {
        let low = yard(|p| Some(if p[1] > 2.0 { 0.4 } else { 0.0 }));
        let mut b = Walker::new([0.0, 0.0]);
        goes_on(&low, &mut b, [0.0, 4.0], 60);
        assert!(b.at[1] > 3.9);
        let high = yard(|p| Some(if p[1] > 2.0 { 0.8 } else { 0.0 }));
        let mut b = Walker::new([0.0, 0.0]);
        goes_on(&high, &mut b, [0.0, 4.0], 60);
        assert!(b.at[1] <= 2.0 && b.at[1] > 1.9, "{:?}", b.at);
        assert!(leaps(&high, &mut b, [0.0, 4.0]).leapt);
        goes_on(&high, &mut b, [0.0, 4.0], 60);
        assert!(b.at[1] > 3.0 && b.y == 0.0, "{b:?}");
        // And what is over its leap it does not come up on.
        assert!((1.6..1.65).contains(&G.reach()));
        let wall = yard(|p| Some(if p[1] > 2.0 { 1.65 } else { 0.0 }));
        let mut b = Walker::new([0.0, 1.8]);
        for _ in 0..200 {
            leaps(&wall, &mut b, [0.0, 4.0]);
        }
        assert!(b.at[1] <= 2.0, "{b:?}");
    }

    #[test]
    fn a_hill_is_climbed_and_a_rock_is_not() {
        let hill = yard(|p| Some(p[1].max(0.0)));
        let mut b = Walker::new([0.0, -1.0]);
        goes_on(&hill, &mut b, [0.0, 4.0], 120);
        assert!(b.at[1] > 6.0, "{b:?}");
        let rock = yard(|p| Some(1.4 * p[1].max(0.0)));
        let mut b = Walker::new([0.0, -1.0]);
        goes_on(&rock, &mut b, [0.0, 4.0], 120);
        assert!(b.at[1] < 0.2, "{b:?}");
        // Aslant it goes along it.
        goes_on(&rock, &mut b, [3.0, 4.0], 60);
        assert!(b.at[0] > 2.9 && b.at[1] < 0.2, "{b:?}");
    }

    #[test]
    fn it_stays_on_a_slope_down_and_falls_from_a_ledge() {
        let hill = yard(|p| Some(-0.8 * p[1]));
        let mut b = Walker::new([0.0, 0.0]);
        for _ in 0..120 {
            goes_on(&hill, &mut b, [0.0, 6.0], 1);
            assert_eq!(b.y, 0.0);
        }
        let ledge = yard(|p| Some(if p[1] > 1.0 { -3.0 } else { 0.0 }));
        let (mut b, mut fell, mut most) = (Walker::new([0.0, 0.0]), 0, 0.0f32);
        let ask = Ask {
            go: [0.0, 4.0],
            ..Ask::default()
        };
        for _ in 0..120 {
            let told = b.step(&ledge, &G, &ask);
            most = most.max(b.y);
            if let Some(fast) = told.landed {
                fell += 1;
                // v² = 2 g h, but for the steps it is taken in.
                assert!((fast - (2.0 * 15.0 * 3.0f32).sqrt()).abs() < 0.4, "{fast}");
            }
        }
        assert_eq!(fell, 1);
        assert!(most > 2.9 && b.y == 0.0 && b.vy == 0.0);
    }

    #[test]
    fn a_leap_is_as_high_as_it_says_and_only_from_the_ground() {
        let land = with(&[]);
        let mut b = Walker::new([0.0; 2]);
        assert!(leaps(&land, &mut b, [0.0; 2]).leapt);
        let (mut most, mut again) = (0.0f32, 0);
        for k in 0..60 {
            // Asked for once in the middle of the air: far too early.
            let ask = Ask {
                leap: k == 5,
                ..Ask::default()
            };
            again += u32::from(b.step(&land, &G, &ask).leapt);
            most = most.max(b.y);
        }
        assert_eq!(again, 0);
        assert!((most - 5.4 * 5.4 / 30.0).abs() < 0.06, "{most}");
    }

    #[test]
    fn a_leap_asked_for_a_little_too_early_is_remembered() {
        let land = with(&[]);
        let mut b = Walker::new([0.0; 2]);
        leaps(&land, &mut b, [0.0; 2]);
        let mut again = 0;
        for k in 0..60 {
            let ask = Ask {
                leap: k == 30,
                ..Ask::default()
            };
            again += u32::from(b.step(&land, &G, &ask).leapt);
        }
        assert_eq!(again, 1);
    }

    #[test]
    fn a_dash_goes_through_nothing() {
        let land = with(&[
            Solid::Block(Block::new([0.0, 5.0], [20.0, 0.05])),
            Solid::Post([9.0, 2.0], 0.1),
        ]);
        let mut b = Walker::new([0.0, 0.0]);
        b.strides(&land, &G, [0.0, 12.0]);
        assert!(b.at[1] < 5.0, "{b:?}");
        // Nor over a wall of the ground's own.
        let ridge = yard(|p| {
            Some(if (4.0..4.11).contains(&p[1]) {
                2.0
            } else {
                0.0
            })
        });
        for k in 0..200 {
            let from = [0.0, 0.0171 * k as f32];
            let mut b = Walker::new(from);
            b.strides(&ridge, &G, [0.0, 12.0]);
            assert!(b.at[1] < 4.0, "{b:?} from {from:?}");
            // And at a run of any speed.
            let mut b = Walker::new(from);
            goes_on(&ridge, &mut b, [0.0, 4.0 + 0.09 * k as f32], 120);
            assert!(b.at[1] < 4.0, "{b:?} from {from:?}");
        }
        // Not through a block either, however far it is asked to.
        let mut b = Walker::new([0.0, 0.0]);
        b.strides(&land, &G, [0.0, 4_000.0]);
        assert!(b.at[1] < 5.0, "{b:?}");
    }

    #[test]
    fn who_begins_inside_something_comes_out() {
        let land = with(&[
            Solid::Block(Block::new([0.0, 0.0], [2.0, 1.0])),
            Solid::Post([8.0, 0.0], 1.0),
        ]);
        for at in [[0.3, 0.2], [8.0, 0.0], [-1.9, 0.0]] {
            let mut b = Walker::new(at);
            goes_on(&land, &mut b, [0.1, 0.0], 2);
            assert!(free(&land, b.at, G.radius), "{at:?} {b:?}");
        }
    }

    #[test]
    fn water_is_told_of_and_a_ferry_carries() {
        let shore = yard(|p| (p[1] < 2.0).then_some(0.0));
        let mut b = Walker::new([0.0, 0.0]);
        let ask = Ask {
            carried: [0.0, 1.5],
            ..Ask::default()
        };
        let mut wet = false;
        for k in 0..200 {
            wet = b.step(&shore, &G, &ask).wet;
            assert_eq!(wet, b.at[1] >= 2.0 && b.y == 0.0, "{k}");
            if wet {
                break;
            }
        }
        assert!(wet);
    }

    /// A yard with much in it: blocks that lean on each other, posts beside
    /// walls, stairs, a hill and a pool.
    fn full() -> Yard {
        let mut seed = 7;
        let mut land = yard(|p| {
            if len(sub(p, [-8.0, -8.0])) < 3.0 {
                return None;
            }
            let stair = ((p[0] - 6.0) * 2.0).floor().clamp(0.0, 6.0) * 0.3;
            let hill = 2.5 - 0.02 * (p[1] - 12.0) * (p[1] - 12.0) * 4.0;
            Some(if p[1] > 0.0 { stair } else { 0.0 }.max(hill.max(0.0)))
        });
        for k in 0..60 {
            let at = [40.0 * lot(&mut seed) - 20.0, 40.0 * lot(&mut seed) - 20.0];
            land.solids.push(if k % 2 == 0 {
                Solid::Post(at, 0.2 + lot(&mut seed))
            } else {
                // 3, 4, 5: a turn without a sine.
                let turn = [(0.0, 1.0), (0.6, 0.8), (-0.8, 0.6)][k % 3];
                let half = [0.2 + 2.0 * lot(&mut seed), 0.2 + lot(&mut seed)];
                Solid::Block(Block::turned(at, half, turn))
            });
        }
        land
    }

    /// Ten bodies run about for a minute each: every one's bits, put together.
    fn runs_about(watch: bool) -> u64 {
        let land = full();
        let (mut seed, mut all) = (99, 0xcbf2_9ce4_8422_2325u64);
        for _ in 0..10 {
            let mut b = Walker::new([0.0; 2]);
            while !free(&land, b.at, G.radius) || land.ground(b.at).is_none() {
                b.at = [30.0 * lot(&mut seed) - 15.0, 30.0 * lot(&mut seed) - 15.0];
            }
            let mut ask = Ask::default();
            for k in 0..3600 {
                if k % 40 == 0 {
                    ask.go = [14.0 * lot(&mut seed) - 7.0, 14.0 * lot(&mut seed) - 7.0];
                }
                ask.leap = lot(&mut seed) < 0.02;
                let was = b;
                b.step(&land, &G, &ask);
                if watch {
                    assert!(free(&land, b.at, G.radius), "{k}: in something {b:?}");
                    assert!(b.y >= 0.0 && b.at[0].is_finite() && b.at[1].is_finite());
                    let far = len(sub(b.at, was.at));
                    assert!(far < 1.0, "{k}: thrown {far} m");
                    let up = land.height(b.at) - land.height(was.at) - was.y;
                    assert!(up <= G.step + 0.05, "{k}: up {up} at once");
                }
                for v in [b.at[0], b.at[1], b.y, b.vy] {
                    all = (all ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
                }
            }
        }
        all
    }

    #[test]
    fn whoever_runs_about_is_never_in_anything() {
        runs_about(true);
    }

    /// The same on every machine: a page and its room must agree on each bit.
    /// Is the reckoning changed on purpose, the number is another; is it not,
    /// a page and a room of different builds have come apart.
    #[test]
    fn it_is_the_same_to_the_bit() {
        assert_eq!(runs_about(false), GOLD, "{:#x}", runs_about(false));
    }

    const GOLD: u64 = 0xa240_1178_b8b4_0a36;

    #[test]
    fn a_step_asks_the_ground_a_few_times() {
        use core::cell::Cell;
        struct Counts(Yard, Cell<u32>);
        impl Land for Counts {
            fn ground(&self, p: V2) -> Option<f32> {
                self.1.set(self.1.get() + 1);
                self.0.ground(p)
            }
            fn water(&self, p: V2) -> f32 {
                self.0.water(p)
            }
            fn solids(&self, p: V2, r: f32, each: &mut dyn FnMut(&Solid)) {
                self.0.solids(p, r, each);
            }
        }
        let land = Counts(full(), Cell::new(0));
        let (mut b, mut seed, mut most) = (Walker::new([0.0; 2]), 5, 0);
        for _ in 0..3600 {
            let go = [14.0 * lot(&mut seed) - 7.0, 14.0 * lot(&mut seed) - 7.0];
            land.1.set(0);
            b.step(
                &land,
                &G,
                &Ask {
                    go,
                    ..Ask::default()
                },
            );
            most = most.max(land.1.get());
        }
        assert!(most <= 16, "{most}");
    }
}
