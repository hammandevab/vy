//! The ground the game is played on, and the exact questions the engine
//! asks of it.
//!
//! A length is an `i32` of units, 64 000 to the metre; a time is whole
//! milliseconds. Everything that moves takes one step of whole units per
//! millisecond, so where a thing is after `k` steps is `a + k * s`
//! exactly, and "the first step at which ..." has one answer, found here
//! without taking the steps.

/// Units to the metre.
pub const M: i32 = 64_000;

/// A point or a step, in units.
pub type P = (i32, i32);

/// Half the side of the arena: it is a square around the origin.
pub const HALF: i32 = 24 * M;

/// Half the side of the square a figure fills against walls, and the
/// radius of the circle it is hit within.
pub const FIGURE: i32 = 45 * M / 100;

/// The radius of a shot.
pub const SHOT: i32 = 12 * M / 100;

/// A wall: the box from (`x0`, `y0`) to (`x1`, `y1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wall {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

const fn wall(x0: i32, y0: i32, x1: i32, y1: i32) -> Wall {
    // Tenths of a metre, so the layout reads as a drawing.
    Wall {
        x0: x0 * (M / 10),
        y0: y0 * (M / 10),
        x1: x1 * (M / 10),
        y1: y1 * (M / 10),
    }
}

/// The walls, in tenths of a metre: a block in the middle, four low walls
/// around it, four bars half way out and a pillar towards each corner.
/// The layout is the same turned a quarter and mirrored, so no starting
/// place is better than another.
pub const WALLS: [Wall; 13] = [
    wall(-20, -20, 20, 20),
    wall(65, 84, 115, 96),
    wall(-115, 84, -65, 96),
    wall(65, -96, 115, -84),
    wall(-115, -96, -65, -84),
    wall(144, -30, 156, 30),
    wall(-156, -30, -144, 30),
    wall(-30, 144, 30, 156),
    wall(-30, -156, 30, -144),
    wall(160, 160, 180, 180),
    wall(-180, 160, -160, 180),
    wall(160, -180, 180, -160),
    wall(-180, -180, -160, -160),
];

const NEVER: i64 = i64::MAX;
const ALWAYS: i64 = i64::MIN;

fn div_floor(a: i64, b: i64) -> i64 {
    let (q, r) = (a / b, a % b);
    if r != 0 && ((r < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

fn div_ceil(a: i64, b: i64) -> i64 {
    let (q, r) = (a / b, a % b);
    if r != 0 && ((r < 0) == (b < 0)) {
        q + 1
    } else {
        q
    }
}

/// The steps `j` with `lo < a + j * s < hi`, as a closed range of whole
/// numbers; empty when the first is greater than the second.
fn strictly_between(a: i64, s: i64, lo: i64, hi: i64) -> (i64, i64) {
    if s == 0 {
        return if lo < a && a < hi {
            (ALWAYS, NEVER)
        } else {
            (1, 0)
        };
    }
    if s > 0 {
        (div_floor(lo - a, s) + 1, div_ceil(hi - a, s) - 1)
    } else {
        (div_floor(hi - a, s) + 1, div_ceil(lo - a, s) - 1)
    }
}

/// The steps `j` with `lo <= a + j * s <= hi`.
fn between(a: i64, s: i64, lo: i64, hi: i64) -> (i64, i64) {
    if s == 0 {
        return if lo <= a && a <= hi {
            (ALWAYS, NEVER)
        } else {
            (1, 0)
        };
    }
    if s > 0 {
        (div_ceil(lo - a, s), div_floor(hi - a, s))
    } else {
        (div_ceil(hi - a, s), div_floor(lo - a, s))
    }
}

fn both(a: (i64, i64), b: (i64, i64)) -> (i64, i64) {
    (a.0.max(b.0), a.1.min(b.1))
}

/// The steps at which `a + j * s` is strictly inside `w` grown by `margin`.
fn inside_wall(a: P, s: P, w: &Wall, margin: i32) -> (i64, i64) {
    let m = i64::from(margin);
    both(
        strictly_between(
            i64::from(a.0),
            i64::from(s.0),
            i64::from(w.x0) - m,
            i64::from(w.x1) + m,
        ),
        strictly_between(
            i64::from(a.1),
            i64::from(s.1),
            i64::from(w.y0) - m,
            i64::from(w.y1) + m,
        ),
    )
}

/// The steps at which `a + j * s` is on the arena's floor, `margin` from
/// its edge or more.
fn on_floor(a: P, s: P, margin: i32) -> (i64, i64) {
    let b = i64::from(HALF - margin);
    both(
        between(i64::from(a.0), i64::from(s.0), -b, b),
        between(i64::from(a.1), i64::from(s.1), -b, b),
    )
}

/// A floor with walls on it: the arena's, or a layout of a test's own.
#[derive(Clone, Copy, Debug)]
pub struct Ground<'a>(pub &'a [Wall]);

/// The arena.
pub const ARENA: Ground<'static> = Ground(&WALLS);

/// How a figure takes its next step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    /// It does not move: it wants to stand still, or everything is in the way.
    Stay = 0,
    /// The whole step.
    Full = 1,
    /// Along x only: a wall is in the way of the whole step.
    AlongX = 2,
    /// Along y only.
    AlongY = 3,
}

impl Mode {
    /// The step a figure that wants `d` takes in this mode.
    pub fn step(self, d: P) -> P {
        match self {
            Mode::Stay => (0, 0),
            Mode::Full => d,
            Mode::AlongX => (d.0, 0),
            Mode::AlongY => (0, d.1),
        }
    }
}

fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}

fn least(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, None) => a,
        (None, b) => b,
    }
}

impl Ground<'_> {
    /// Whether a thing of half-width `margin` may have its middle at `p`:
    /// on the floor and in no wall. Touching a wall is allowed.
    pub fn free(&self, p: P, margin: i32) -> bool {
        let b = HALF - margin;
        if p.0 < -b || p.0 > b || p.1 < -b || p.1 > b {
            return false;
        }
        self.0.iter().all(|w| {
            !(p.0 > w.x0 - margin
                && p.0 < w.x1 + margin
                && p.1 > w.y0 - margin
                && p.1 < w.y1 + margin)
        })
    }

    /// The first step `j >= from` at which `a + j * s` is not free.
    pub fn first_blocked(&self, a: P, s: P, from: i64, margin: i32) -> Option<i64> {
        let mut first = NEVER;
        let (lo, hi) = on_floor(a, s, margin);
        if lo > hi || from < lo || from > hi {
            return Some(from);
        }
        if hi != NEVER {
            first = hi + 1;
        }
        for w in self.0 {
            let (lo, hi) = inside_wall(a, s, w, margin);
            if lo <= hi && hi >= from {
                first = first.min(lo.max(from));
            }
        }
        (first != NEVER).then_some(first)
    }

    /// The first step `j >= from` at which `a + j * s` is free.
    pub fn first_free(&self, a: P, s: P, from: i64, margin: i32) -> Option<i64> {
        let (lo, hi) = on_floor(a, s, margin);
        if lo > hi {
            return None;
        }
        let mut j = from.max(lo);
        // Each pass leaves one wall behind for good: a thing on a
        // straight line is inside a box for one unbroken stretch.
        for _ in 0..=self.0.len() {
            if j > hi {
                return None;
            }
            let mut moved = false;
            for w in self.0 {
                let (lo, hi) = inside_wall(a, s, w, margin);
                if lo <= j && j <= hi {
                    if hi == NEVER {
                        return None;
                    }
                    j = hi + 1;
                    moved = true;
                }
            }
            if !moved {
                return Some(j);
            }
        }
        None
    }

    /// The walking rule: a figure at `p` that wants the step `d` takes
    /// all of it when the place is free, else slides along x, else along
    /// y, else stays.
    pub fn choose(&self, p: P, d: P) -> Mode {
        if d == (0, 0) {
            return Mode::Stay;
        }
        if self.free(add(p, d), FIGURE) {
            return Mode::Full;
        }
        if d.0 != 0 && d.1 != 0 {
            if self.free(add(p, (d.0, 0)), FIGURE) {
                return Mode::AlongX;
            }
            if self.free(add(p, (0, d.1)), FIGURE) {
                return Mode::AlongY;
            }
        }
        Mode::Stay
    }

    /// For a figure that began at `p` wanting `d`, with `mode` the rule's
    /// choice there: the first number of steps `j >= 1` after which the
    /// rule chooses otherwise. `None`: it never does.
    pub fn mode_ends(&self, p: P, d: P, mode: Mode) -> Option<i64> {
        let s = mode.step(d);
        match mode {
            Mode::Stay => None,
            // The whole step is taken from `p + j * d` while
            // `p + (j + 1) * d` is free.
            Mode::Full => self.first_blocked(p, d, 2, FIGURE).map(|m| m - 1),
            // Along x until the whole step is free again, or x is not.
            Mode::AlongX => least(
                self.first_free(add(p, d), s, 1, FIGURE),
                self.first_blocked(add(p, (d.0, 0)), s, 1, FIGURE),
            ),
            // Along y until the whole step is free again, or y is not.
            // The step along x cannot come free first: from where the
            // figure is after a step along y, it leads to the place the
            // whole step led to a step earlier, and that was not free.
            Mode::AlongY => least(
                self.first_free(add(p, d), s, 1, FIGURE),
                self.first_blocked(add(p, (0, d.1)), s, 1, FIGURE),
            ),
        }
    }

    /// Where a figure that starts at `p` and wants `d` is after `ms`
    /// steps of the walking rule.
    pub fn walk(&self, mut p: P, d: P, mut ms: i64) -> P {
        while ms > 0 {
            let mode = self.choose(p, d);
            if mode == Mode::Stay {
                break;
            }
            let run = self.mode_ends(p, d, mode).map_or(ms, |j| j.min(ms));
            let s = mode.step(d);
            p = (
                p.0 + (i64::from(s.0) * run) as i32,
                p.1 + (i64::from(s.1) * run) as i32,
            );
            ms -= run;
        }
        p
    }
}

/// [`Ground::free`] in the arena.
pub fn free(p: P, margin: i32) -> bool {
    ARENA.free(p, margin)
}

/// [`Ground::first_blocked`] in the arena.
pub fn first_blocked(a: P, s: P, from: i64, margin: i32) -> Option<i64> {
    ARENA.first_blocked(a, s, from, margin)
}

/// [`Ground::choose`] in the arena.
pub fn choose(p: P, d: P) -> Mode {
    ARENA.choose(p, d)
}

/// [`Ground::mode_ends`] in the arena.
pub fn mode_ends(p: P, d: P, mode: Mode) -> Option<i64> {
    ARENA.mode_ends(p, d, mode)
}

/// [`Ground::walk`] in the arena.
pub fn walk(p: P, d: P, ms: i64) -> P {
    ARENA.walk(p, d, ms)
}

/// The whole square root, rounded down.
pub fn isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    let mut x = n;
    let mut y = (x + 1) / 2;
    while y < x {
        x = y;
        y = (x + n / x) / 2;
    }
    x
}

/// `d` as a step of `speed` units: the same direction, the length `speed`
/// to the nearest unit on each axis. No direction gives no step.
pub fn step_towards(d: P, speed: i32) -> P {
    let (mut x, mut y) = (i64::from(d.0), i64::from(d.1));
    // A short direction is made long first, so that the whole square
    // root loses nothing that shows.
    if x.abs() <= 1 << 15 && y.abs() <= 1 << 15 {
        x <<= 14;
        y <<= 14;
    }
    let len = isqrt(x * x + y * y);
    if len == 0 {
        return (0, 0);
    }
    let part = |v: i64| -> i32 {
        let n = v * i64::from(speed) * 2;
        let q = if n >= 0 {
            (n + len) / (2 * len)
        } else {
            -((-n + len) / (2 * len))
        };
        q as i32
    };
    (part(x), part(y))
}

/// The square of the distance between two points.
pub fn dist2(a: P, b: P) -> i64 {
    let (x, y) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    x * x + y * y
}

/// `a * k * k + b * k + c`.
fn quad(a: i64, b: i64, c: i64, k: i64) -> i64 {
    (a * k + b) * k + c
}

/// The first `k` in `lo..=hi` at which `holds(k)` is true, for a `holds`
/// that is false and then true.
fn first_true(mut lo: i64, mut hi: i64, holds: impl Fn(i64) -> bool) -> i64 {
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if holds(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// Two things `dp` apart, drawing nearer by `-du` each step: the first
/// step `k` in `lo..=hi` at which they are `reach` apart or less.
pub fn first_within(dp: P, du: P, reach: i32, lo: i64, hi: i64) -> Option<i64> {
    if lo > hi {
        return None;
    }
    let (px, py) = (i64::from(dp.0), i64::from(dp.1));
    let (ux, uy) = (i64::from(du.0), i64::from(du.1));
    let a = ux * ux + uy * uy;
    let b = 2 * (px * ux + py * uy);
    let c = px * px + py * py - i64::from(reach) * i64::from(reach);
    let near = |k: i64| quad(a, b, c, k) <= 0;
    if near(lo) {
        return Some(lo);
    }
    if a == 0 {
        return None;
    }
    // Nearest at the whole step on either side of -b / 2a; before it the
    // distance only falls.
    let turn = div_floor(-b, 2 * a);
    if turn < lo {
        return None;
    }
    let low = turn.min(hi);
    let high = (turn + 1).min(hi);
    let best = if quad(a, b, c, high) < quad(a, b, c, low) {
        high
    } else {
        low
    };
    if !near(best) {
        return None;
    }
    Some(first_true(lo, best, near))
}

/// A thing `dp` from the middle of a ring, moving `du` each step, and a
/// ring of radius `r` that loses `shrink` each step: the first step `k`
/// in `lo..=hi` at which "the thing is outside the ring" is not `outside`.
pub fn first_crossing(
    dp: P,
    du: P,
    r: i64,
    shrink: i64,
    outside: bool,
    lo: i64,
    hi: i64,
) -> Option<i64> {
    if lo > hi {
        return None;
    }
    let (px, py) = (i64::from(dp.0), i64::from(dp.1));
    let (ux, uy) = (i64::from(du.0), i64::from(du.1));
    // |dp + k du|^2 - (r - k shrink)^2
    let a = ux * ux + uy * uy - shrink * shrink;
    let b = 2 * (px * ux + py * uy + r * shrink);
    let c = px * px + py * py - r * r;
    let differs = |k: i64| (quad(a, b, c, k) > 0) != outside;
    // On each side of the turn the expression only rises or only falls,
    // so "differs" changes at most once there.
    let piece = |lo: i64, hi: i64| -> Option<i64> {
        if lo > hi {
            None
        } else if differs(lo) {
            Some(lo)
        } else if !differs(hi) {
            None
        } else {
            Some(first_true(lo, hi, differs))
        }
    };
    if a == 0 {
        return piece(lo, hi);
    }
    let (n, d) = if a > 0 { (-b, 2 * a) } else { (b, -2 * a) };
    let turn = div_floor(n, d);
    piece(lo, turn.min(hi)).or_else(|| piece(lo.max(turn + 1), hi))
}
