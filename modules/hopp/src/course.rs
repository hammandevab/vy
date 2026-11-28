//! A course ("bana"): the platforms of the way, what hangs over them
//! and what is only there to be seen.
//!
//! The first course is made by hand and stands here as tables. A course
//! is data the world and the picture read; nothing in it changes while
//! it is played.

use crate::view::{Aabb, V3};
use crate::world::THICK;
use alloc::vec::Vec;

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

/// How far `slab` is from rest at `clock_ms`: there and back in its
/// period, eased, with a rest at each end.
pub fn offset(slab: &Slab, clock_ms: i32) -> V3 {
    if slab.period_ms == 0 {
        return [0.0; 3];
    }
    let t = clock_ms.rem_euclid(slab.period_ms) as f32 / slab.period_ms as f32;
    let there = if t < 0.5 { 2.0 * t } else { 2.0 - 2.0 * t };
    let v = ((there - 0.1) / 0.8).clamp(0.0, 1.0);
    let eased = v * v * (3.0 - 2.0 * v);
    [
        slab.travel[0] * eased,
        slab.travel[1] * eased,
        slab.travel[2] * eased,
    ]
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
#[derive(Clone, Debug, PartialEq)]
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
