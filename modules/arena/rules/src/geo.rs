//! The ground the game is played on, and the exact questions the engine
//! asks of it.
//!
//! A length is an `i32` of units, 64 000 to the metre; a time is whole
//! milliseconds. Everything that walks takes one step of whole units per
//! millisecond, so where a figure is after `k` steps is `a + k * s`
//! exactly, and "the first step at which ..." has one answer, found here
//! without taking the steps.
//!
//! The ground is a rectangle of floor with solids on it: boxes with a
//! bottom and a top. A figure walks on the floor and is stopped by every
//! solid whose bottom is below its head; one higher up (a roof, the top of
//! an arch) it walks under. A shot is stopped by every solid (`crate::shot`).

/// Units to the metre.
pub const M: i32 = 64_000;

/// A point or a step on the floor, in units.
pub type P = (i32, i32);

/// Half the side of the square a figure fills against solids.
pub const FIGURE: i32 = 40 * M / 100;

/// A solid whose bottom is this high or higher stops no figure: it is
/// over their heads.
pub const HEADROOM: i32 = 2 * M;

/// A box from (`x0`, `y0`, `z0`) to (`x1`, `y1`, `z1`); `look` is what it
/// is made of, for the page to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Solid {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub z0: i32,
    pub z1: i32,
    pub look: u8,
}

impl Solid {
    /// The same box turned half a turn about the middle of the ground.
    pub const fn turned(self) -> Solid {
        Solid {
            x0: -self.x1,
            y0: -self.y1,
            x1: -self.x0,
            y1: -self.y0,
            ..self
        }
    }

    /// Whether it stands in a figure's way.
    pub const fn blocks(&self) -> bool {
        self.z0 < HEADROOM
    }
}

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
fn inside(a: P, s: P, w: &Solid, margin: i32) -> (i64, i64) {
    // A box behind, or beside a line that runs past it, is never entered:
    // found without dividing.
    let (lo_x, hi_x) = (w.x0 - margin, w.x1 + margin);
    let (lo_y, hi_y) = (w.y0 - margin, w.y1 + margin);
    let never = |p: i32, d: i32, lo: i32, hi: i32| match d.signum() {
        1 => p >= hi,
        -1 => p <= lo,
        _ => p <= lo || p >= hi,
    };
    if never(a.0, s.0, lo_x, hi_x) || never(a.1, s.1, lo_y, hi_y) {
        return (1, 0);
    }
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

/// How a figure takes its next step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Mode {
    /// It does not move: it wants to stand still, or everything is in the way.
    Stay = 0,
    /// The whole step.
    Full = 1,
    /// Along x only: a solid is in the way of the whole step.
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

/// A floor of `2·hx` by `2·hy` about the origin with solids on it: a
/// map's, or a layout of a test's own. `walls` are those of the solids
/// that stop a figure ([`Solid::blocks`]).
#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    pub solids: &'a [Solid],
    pub walls: &'a [Solid],
    pub hx: i32,
    pub hy: i32,
}

impl<'a> Ground<'a> {
    /// Every solid of the ground.
    pub fn all(&self) -> core::iter::Copied<core::slice::Iter<'a, Solid>> {
        self.solids.iter().copied()
    }

    /// The solids that stop a figure.
    fn walls(&self) -> core::iter::Copied<core::slice::Iter<'a, Solid>> {
        self.walls.iter().copied()
    }

    /// The steps at which `a + j * s` is on the floor, `margin` from its
    /// edge or more.
    fn on_floor(&self, a: P, s: P, margin: i32) -> (i64, i64) {
        let bx = i64::from(self.hx - margin);
        let by = i64::from(self.hy - margin);
        both(
            between(i64::from(a.0), i64::from(s.0), -bx, bx),
            between(i64::from(a.1), i64::from(s.1), -by, by),
        )
    }

    /// Whether a thing of half-width `margin` may have its middle at `p`:
    /// on the floor and in no solid that blocks. Touching one is allowed.
    pub fn free(&self, p: P, margin: i32) -> bool {
        let (bx, by) = (self.hx - margin, self.hy - margin);
        if p.0 < -bx || p.0 > bx || p.1 < -by || p.1 > by {
            return false;
        }
        self.walls().all(|w| {
            !(p.0 > w.x0 - margin
                && p.0 < w.x1 + margin
                && p.1 > w.y0 - margin
                && p.1 < w.y1 + margin)
        })
    }

    /// The first step `j >= from` at which `a + j * s` is not free.
    pub fn first_blocked(&self, a: P, s: P, from: i64, margin: i32) -> Option<i64> {
        let mut first = NEVER;
        let (lo, hi) = self.on_floor(a, s, margin);
        if lo > hi || from < lo || from > hi {
            return Some(from);
        }
        if hi != NEVER {
            first = hi + 1;
        }
        for w in self.walls() {
            let (lo, hi) = inside(a, s, &w, margin);
            if lo <= hi && hi >= from {
                first = first.min(lo.max(from));
            }
        }
        (first != NEVER).then_some(first)
    }

    /// The first step `j >= from` at which `a + j * s` is free.
    pub fn first_free(&self, a: P, s: P, from: i64, margin: i32) -> Option<i64> {
        let (lo, hi) = self.on_floor(a, s, margin);
        if lo > hi {
            return None;
        }
        let mut j = from.max(lo);
        let n = self.walls.len();
        // Each pass leaves one solid behind for good: a thing on a
        // straight line is inside a box for one unbroken stretch.
        for _ in 0..=n {
            if j > hi {
                return None;
            }
            let mut moved = false;
            for w in self.walls() {
                let (lo, hi) = inside(a, s, &w, margin);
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

/// The whole square root of a big number, rounded down.
pub fn isqrt128(n: i128) -> i128 {
    if n <= 0 {
        return 0;
    }
    // A first guess from the bit length, then Newton from above.
    let bits = 128 - n.leading_zeros();
    let mut x: i128 = 1 << bits.div_ceil(2);
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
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

/// The solids of a map's side and the same turned half a turn, those that
/// stop a figure first: `M` must be twice `N`.
pub const fn both_sides<const N: usize, const M: usize>(side: [Solid; N]) -> [Solid; M] {
    assert!(M == 2 * N, "twice as many");
    let empty = Solid {
        x0: 0,
        y0: 0,
        x1: 0,
        y1: 0,
        z0: 0,
        z1: 0,
        look: 0,
    };
    let mut out = [empty; M];
    let mut k = 0;
    let mut pass = 0;
    while pass < 2 {
        let mut i = 0;
        while i < N {
            if side[i].blocks() == (pass == 0) {
                out[k] = side[i];
                out[k + 1] = side[i].turned();
                k += 2;
            }
            i += 1;
        }
        pass += 1;
    }
    out
}

/// How many of a list from [`both_sides`] stop a figure: they come first.
pub const fn blocking(all: &[Solid]) -> usize {
    let mut n = 0;
    while n < all.len() && all[n].blocks() {
        n += 1;
    }
    n
}
