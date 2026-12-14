//! The ground the game is played on, and the exact questions the engine
//! asks of it.
//!
//! A length is an `i32` of units, 64 000 to the metre; a time is whole
//! milliseconds. Everything that moves takes one step of whole units per
//! millisecond, so where a figure is after `k` steps is `a + k * s`
//! exactly, and "the first step at which ..." has one answer, found here
//! without taking the steps.
//!
//! The ground is a rectangle of floor with solids on it: boxes with a
//! bottom and a top. A figure is a square column, its feet at a height. It
//! walks on the floor and on the tops of solids, steps up what is no
//! higher than [`STEP`] above its feet (a stair), is stopped by what is
//! higher, and walks under what is over its head: lower when it ducks.
//! Off an edge it falls, and it can jump. In the air its speed upwards
//! changes every [`BEAT`] ms and not between, so that its way is a
//! straight line from one beat to the next and every question about it
//! has an exact answer in whole numbers. A shot is stopped by every solid
//! (`crate::shot`).

/// Units to the metre.
pub const M: i32 = 64_000;

/// A point or a step on the floor, in units.
pub type P = (i32, i32);

/// Half the side of the square a figure fills against solids.
pub const FIGURE: i32 = 40 * M / 100;
/// What a figure steps up without a jump.
pub const STEP: i32 = 30 * M / 100;
/// How tall a figure is standing, and ducking.
pub const STAND: i32 = 180 * M / 100;
pub const DUCK: i32 = 125 * M / 100;
/// How far a figure that ducks in the air draws its feet up, and lets
/// them down again when it stands up there: half of what ducking takes
/// off its height. A jump that ducks at its top reaches that much
/// higher.
pub const TUCK: i32 = (STAND - DUCK) / 2;
/// In the air a figure's speed upwards changes this often, in ms,
pub const BEAT: u8 = 50;
/// by this much, in units a ms: 12.5 m/s² in all.
pub const FALL: i32 = 40;
/// The speed upwards a jump begins with: it rises one metre in 400 ms.
pub const JUMP: i32 = 300;
/// Nothing falls faster.
pub const FASTEST_FALL: i32 = -1_600;
/// A jump against an edge as high as this over the feet, or lower, and
/// higher than [`MANTLE_FROM`], climbs onto it (Arena 20): the jump
/// begins faster, enough to bring the feet within a step of its top.
pub const MANTLE_TOP: i32 = 190 * M / 100;
pub const MANTLE_FROM: i32 = 100 * M / 100;
/// How far ahead of a figure's middle, beyond its half width, an edge is
/// looked for.
pub const MANTLE_REACH: i32 = 30 * M / 100;
/// The speeds upwards a climb may begin with, the slowest first: each a
/// beat longer in the air than the one before.
pub const MANTLE_SPEEDS: [i32; 3] = [JUMP + FALL, JUMP + 2 * FALL, JUMP + 3 * FALL];

/// How high feet that leave the ground at speed `vz` upwards rise.
pub const fn rise(vz: i32) -> i32 {
    let mut v = vz;
    let mut up = 0;
    while v > 0 {
        up += v * BEAT as i32;
        v -= FALL;
    }
    up
}

/// What a shot ended in ([`Ground::struck`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Struck {
    Air,
    Floor,
    Solid(u8),
}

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
    pub const EMPTY: Solid = Solid {
        x0: 0,
        y0: 0,
        x1: 0,
        y1: 0,
        z0: 0,
        z1: 0,
        look: 0,
    };

    /// The same box turned half a turn about the middle of the ground.
    pub const fn turned(self) -> Solid {
        Solid {
            x0: -self.x1,
            y0: -self.y1,
            x1: -self.x0,
            y1: -self.y0,
            look: crate::maps::look::turned(self.look),
            ..self
        }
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

/// The heights of the feet at which [`Ground::clear`] may say otherwise
/// of `w` for a body `h` tall: where `w` comes to be under the feet within
/// a step, well over them, over the head, and under the feet at all.
fn turning(w: &Solid, h: i32) -> [i32; 4] {
    [w.z1 - STEP, w.z1 - 2 * STEP, w.z0 - h, w.z1]
}

/// The first step `k >= 2` at which feet at `z + (k - 1)·vz` before it
/// have come within a unit of the height `c` or past it; never for feet
/// that go the other way or stay.
fn crosses(c: i32, z: i32, vz: i32) -> i64 {
    let (gap, vz) = (i64::from(c) - i64::from(z), i64::from(vz));
    if vz == 0 || (gap.abs() > 1 && (gap > 0) != (vz > 0)) {
        NEVER
    } else if gap.abs() <= 1 {
        2
    } else {
        1 + div_ceil(gap.abs() - 1, vz.abs())
    }
}

/// The first step `k >= 2` at which a place on a line is in the range of
/// steps `r` where it was not at step 1, or out of it where it was.
fn edge_of(r: (i64, i64)) -> i64 {
    let (lo, hi) = r;
    if lo > hi || hi < 1 {
        NEVER
    } else if lo <= 1 {
        if hi == NEVER {
            NEVER
        } else {
            hi + 1
        }
    } else {
        lo
    }
}

/// How a figure takes its next step on the floor.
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

fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

/// A figure as the ground sees it: where it is, how high its feet are,
/// and whether it stands, ducks or is in the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    pub p: P,
    /// The height of its feet.
    pub z: i32,
    /// In the air: its speed upwards in units a ms, and the ms left until
    /// that speed next changes.
    pub vz: i32,
    pub air: bool,
    pub beat: u8,
    pub ducked: bool,
}

impl Body {
    /// A body standing on the floor at the middle of the ground.
    pub const REST: Body = Body {
        p: (0, 0),
        z: 0,
        vz: 0,
        air: false,
        beat: 0,
        ducked: false,
    };

    /// How tall it is.
    pub fn height(&self) -> i32 {
        if self.ducked {
            DUCK
        } else {
            STAND
        }
    }

    /// The body `k` steps of a run on: nothing of it changes but where it
    /// is and how long its beat has left.
    pub fn on(&self, s: P, vz: i32, k: i64) -> Body {
        Body {
            p: (
                self.p.0 + (i64::from(s.0) * k) as i32,
                self.p.1 + (i64::from(s.1) * k) as i32,
            ),
            z: self.z + (i64::from(vz) * k) as i32,
            beat: if self.air {
                (i64::from(self.beat) - k) as u8
            } else {
                self.beat
            },
            ..*self
        }
    }

    /// Leave the ground upwards, if it stands on it.
    pub fn jump(&mut self) {
        self.jump_at(JUMP);
    }

    /// Leave the ground upwards at speed `vz`, if it stands on it.
    pub fn jump_at(&mut self, vz: i32) {
        if !self.air {
            self.air = true;
            self.vz = vz;
            self.beat = BEAT;
        }
    }
}

/// What a figure's player wants of it: the step a ms standing and the
/// step ducking, and whether to duck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Want {
    pub d: [P; 2],
    pub duck: bool,
}

impl Want {
    /// To stand still.
    pub const NOTHING: Want = Want {
        d: [(0, 0); 2],
        duck: false,
    };
}

/// A stretch of steps that are all alike: `s` along the floor and `vz`
/// upwards each, for `n` steps, and nothing else about the body changes
/// in them. After them comes a step that has to be taken ([`Ground::step`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub s: P,
    pub vz: i32,
    pub n: i64,
}

/// What a solid is to a body, by how high the body's feet are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// In its way: above a step from its feet and below its head.
    Wall,
    /// In its way wherever its feet come to be within a step up or down:
    /// what a way that is shut stays shut by.
    Sure,
    /// A step up: its top above the feet, no more than a step.
    Up,
    /// What it stands on: its top at the feet.
    On,
    /// On the ground, anything it meets: in its way, or a step up.
    Meet,
    /// In the air, anything it meets: in its way, what it comes down
    /// on, what it is lifted onto.
    Fall,
    /// What its head meets on the way up.
    Roof,
}

impl Kind {
    /// Whether the edge of the floor is of the kind too.
    fn edge(self) -> bool {
        matches!(self, Kind::Wall | Kind::Sure | Kind::Meet | Kind::Fall)
    }
}

/// The heights of a body's feet before a step at which `w` is of `kind`
/// to it, the body `h` tall and rising `vz` a step: from the first to the
/// last, none when the first is above the last.
fn band(w: &Solid, kind: Kind, h: i32, vz: i64) -> (i64, i64) {
    let (z0, z1) = (i64::from(w.z0), i64::from(w.z1));
    let (h, step) = (i64::from(h), i64::from(STEP));
    match kind {
        Kind::Wall => (z0 - h + 1, z1 - step - 1),
        Kind::Sure => (z0 - h + step + 1, z1 - 2 * step - 1),
        Kind::Up => (z1 - step, z1 - 1),
        Kind::On => (z1, z1),
        Kind::Meet => (z0 - h + 1, z1 - 1),
        Kind::Fall => (z0 - h + 1, if vz > 0 { z1 - 1 } else { z1 - vz }),
        Kind::Roof => (z0 - h - vz + 1, z0 - h),
    }
}

/// A line of steps: after step `i` the body is over `a + i·s`, and before
/// it its feet were at `zb + i·vz`.
#[derive(Clone, Copy)]
struct Line {
    a: P,
    s: P,
    zb: i64,
    vz: i64,
}

/// The steps of a line at which `w` is of `kind` to the body and under,
/// around or over it.
fn when(l: &Line, w: &Solid, kind: Kind, h: i32) -> (i64, i64) {
    let (lo, hi) = band(w, kind, h, l.vz);
    // On the ground the feet stay where they are: most solids are not
    // of the kind at all, found without a division.
    if l.vz == 0 {
        if l.zb < lo || l.zb > hi {
            return (1, 0);
        }
        return inside(l.a, l.s, w, FIGURE);
    }
    if lo > hi {
        return (1, 0);
    }
    let across = inside(l.a, l.s, w, FIGURE);
    if across.0 > across.1 {
        return across;
    }
    both(across, between(l.zb, l.vz, lo, hi))
}

/// The side of a square of the index, and how many squares a side it has
/// at most.
pub const CELL: i32 = 8 * M;
/// How far past its square a body is still at home in it: its list of
/// solids holds everything it can meet there.
const SLACK: i32 = M;
/// How near a square a solid is in its list.
const REACH: i32 = 2 * M;

/// Which solids are near each square of the floor, so that a body is held
/// against those around it and not against all. It changes no answer:
/// only how many solids are asked. The lists of all the squares lie one
/// after the other in `ids`, square `c`'s from `start[c]` to
/// `start[c + 1]`; [`index_cells`] and [`index_ids`] say how long the two
/// are, and [`index_start`] and [`index_list`] make them.
///
/// `masks` has a word for each square: a bit for each solid that can
/// break in its list, by its number among those ([`Ground::breaks`]), so
/// that a square near nothing that is gone is asked as fast as where
/// nothing is (granskning 0095, fynd 3). Empty, every square may list
/// any of them.
#[derive(Clone, Copy, Debug)]
pub struct Index {
    nx: u8,
    ny: u8,
    start: &'static [u16],
    ids: &'static [u16],
    masks: &'static [u64],
}

/// The squares of a floor of `2·hx` by `2·hy`, along x and y.
const fn squares(hx: i32, hy: i32) -> (i32, i32) {
    let nx = (2 * hx + CELL - 1) / CELL;
    let ny = (2 * hy + CELL - 1) / CELL;
    assert!(nx <= 255 && ny <= 255, "the floor is too wide");
    (nx, ny)
}

/// Whether solid `w` is near square `(i, j)` of a floor of `2·hx` by
/// `2·hy`.
const fn near_square(w: &Solid, i: i32, j: i32, hx: i32, hy: i32) -> bool {
    let (x0, y0) = (-hx + i * CELL - REACH, -hy + j * CELL - REACH);
    let (x1, y1) = (x0 + CELL + 2 * REACH, y0 + CELL + 2 * REACH);
    w.x1 > x0 && w.x0 < x1 && w.y1 > y0 && w.y0 < y1
}

/// The length of an index's `start`: one more than its squares.
pub const fn index_cells(hx: i32, hy: i32) -> usize {
    let (nx, ny) = squares(hx, hy);
    (nx * ny) as usize + 1
}

/// The length of an index's `ids`: every solid once for each square it
/// is near.
pub const fn index_ids(solids: &[Solid], hx: i32, hy: i32, skip: u8) -> usize {
    assert!(solids.len() <= u16::MAX as usize, "too many solids");
    let (nx, ny) = squares(hx, hy);
    let mut n = 0;
    let mut j = 0;
    while j < ny {
        let mut i = 0;
        while i < nx {
            let mut k = 0;
            while k < solids.len() {
                if solids[k].look != skip && near_square(&solids[k], i, j, hx, hy) {
                    n += 1;
                }
                k += 1;
            }
            i += 1;
        }
        j += 1;
    }
    assert!(n <= u16::MAX as usize, "too many solids near the squares");
    n
}

/// Where each square's list begins in `ids`, and the end of the last.
pub const fn index_start<const C: usize>(solids: &[Solid], hx: i32, hy: i32, skip: u8) -> [u16; C] {
    let (nx, ny) = squares(hx, hy);
    assert!(C == (nx * ny) as usize + 1, "index_cells says how many");
    let mut out = [0u16; C];
    let mut n = 0u16;
    let mut j = 0;
    while j < ny {
        let mut i = 0;
        while i < nx {
            out[(j * nx + i) as usize] = n;
            let mut k = 0;
            while k < solids.len() {
                if solids[k].look != skip && near_square(&solids[k], i, j, hx, hy) {
                    n += 1;
                }
                k += 1;
            }
            i += 1;
        }
        j += 1;
    }
    out[C - 1] = n;
    out
}

/// Each solid's number among those of `solids` that can break, or
/// [`NOT_BREAK`], as [`break_numbers`] counts them: for a list that is
/// not an array.
const fn break_number(solids: &[Solid], k: usize) -> u8 {
    if crate::maps::look::breaks(solids[k].look).is_none() {
        return NOT_BREAK;
    }
    let mut n = 0;
    let mut i = 0;
    while i < k {
        if crate::maps::look::breaks(solids[i].look).is_some() {
            n += 1;
        }
        i += 1;
    }
    n
}

/// The breaking solids near each square, a bit for each by its number
/// ([`Index`]'s `masks`): `C` is one less than [`index_cells`].
pub const fn index_masks<const C: usize>(solids: &[Solid], hx: i32, hy: i32, skip: u8) -> [u64; C] {
    let (nx, ny) = squares(hx, hy);
    assert!(C == (nx * ny) as usize, "a word for each square");
    let mut out = [0u64; C];
    let mut k = 0;
    while k < solids.len() {
        let b = break_number(solids, k);
        if b != NOT_BREAK && solids[k].look != skip {
            let mut j = 0;
            while j < ny {
                let mut i = 0;
                while i < nx {
                    if near_square(&solids[k], i, j, hx, hy) {
                        out[(j * nx + i) as usize] |= 1 << b;
                    }
                    i += 1;
                }
                j += 1;
            }
        }
        k += 1;
    }
    out
}

/// The solids near each square, square by square.
pub const fn index_list<const N: usize>(solids: &[Solid], hx: i32, hy: i32, skip: u8) -> [u16; N] {
    let (nx, ny) = squares(hx, hy);
    let mut out = [0u16; N];
    let mut n = 0;
    let mut j = 0;
    while j < ny {
        let mut i = 0;
        while i < nx {
            let mut k = 0;
            while k < solids.len() {
                if solids[k].look != skip && near_square(&solids[k], i, j, hx, hy) {
                    out[n] = k as u16;
                    n += 1;
                }
                k += 1;
            }
            i += 1;
        }
        j += 1;
    }
    assert!(n == N, "index_ids says how many");
    out
}

impl Index {
    /// The index of a floor of `2·hx` by `2·hy` from its two lists.
    pub const fn of(hx: i32, hy: i32, start: &'static [u16], ids: &'static [u16]) -> Index {
        let (nx, ny) = squares(hx, hy);
        assert!(
            start.len() == (nx * ny) as usize + 1,
            "a start for each square"
        );
        Index {
            nx: nx as u8,
            ny: ny as u8,
            start,
            ids,
            masks: &[],
        }
    }

    /// The same index with a word for each square of what can break in
    /// its list ([`Index`]).
    pub const fn with_masks(self, masks: &'static [u64]) -> Index {
        assert!(
            masks.len() + 1 == self.start.len(),
            "a word for each square"
        );
        Index { masks, ..self }
    }

    /// What of `gone` square `c`'s list can hold.
    #[inline(always)]
    fn gone_in(&self, c: usize, gone: u64) -> u64 {
        if gone == 0 {
            return 0;
        }
        match self.masks.get(c) {
            Some(m) => gone & m,
            None => gone,
        }
    }

    /// The fine index of a floor of `2·hx` by `2·hy` from its two lists.
    pub const fn fine_of(hx: i32, hy: i32, start: &'static [u16], ids: &'static [u16]) -> Index {
        let (nx, ny) = fine_squares(hx, hy);
        assert!(
            start.len() == (nx * ny) as usize + 1,
            "a start for each square"
        );
        Index {
            nx: nx as u8,
            ny: ny as u8,
            start,
            ids,
            masks: &[],
        }
    }

    /// The solids near square `c`.
    fn list(&self, c: usize) -> &'static [u16] {
        let (a, b) = (usize::from(self.start[c]), usize::from(self.start[c + 1]));
        &self.ids[a..b]
    }

    /// Whether each square's word says just what can break in its list,
    /// of solids whose numbers among those are `breaks`.
    #[cfg(test)]
    pub(crate) fn masks_hold(&self, breaks: &[u8]) -> bool {
        self.masks.len() + 1 == self.start.len()
            && (0..self.masks.len()).all(|c| {
                let of_list =
                    self.list(c)
                        .iter()
                        .fold(0u64, |m, &k| match breaks.get(usize::from(k)) {
                            Some(&b) if b != NOT_BREAK => m | 1 << b,
                            _ => m,
                        });
                of_list == self.masks[c]
            })
    }

    /// The most solids near one square.
    pub fn most(&self) -> usize {
        (0..self.start.len() - 1)
            .map(|c| self.list(c).len())
            .max()
            .unwrap_or(0)
    }
}

/// The index of `solids` on a floor of `2·hx` by `2·hy`, made as the
/// program runs, for the tests' own layouts.
#[cfg(test)]
pub fn index(solids: &[Solid], hx: i32, hy: i32) -> Index {
    extern crate std;
    use std::boxed::Box;
    use std::vec::Vec;
    let (nx, ny) = squares(hx, hy);
    let mut start = Vec::new();
    let mut ids = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            start.push(ids.len() as u16);
            for (k, w) in solids.iter().enumerate() {
                if near_square(w, i, j, hx, hy) {
                    ids.push(k as u16);
                }
            }
        }
    }
    start.push(ids.len() as u16);
    Index::of(
        hx,
        hy,
        Box::leak(start.into_boxed_slice()),
        Box::leak(ids.into_boxed_slice()),
    )
}

/// The index of a map: its two lists made at compile time, named after
/// the map, and the index of them.
#[macro_export]
macro_rules! index_of {
    ($vis:vis $index:ident, $solids:expr, $hx:expr, $hy:expr) => {
        $crate::index_of!($vis $index, $solids, $hx, $hy, without u8::MAX);
    };
    // Without the solids of one look (the barricades: what the map's
    // ground asks while none is built, Arena 22).
    ($vis:vis $index:ident, $solids:expr, $hx:expr, $hy:expr, without $skip:expr) => {
        $vis const $index: $crate::geo::Index = {
            const START: [u16; $crate::geo::index_cells($hx, $hy)] =
                $crate::geo::index_start($solids, $hx, $hy, $skip);
            const IDS: [u16; $crate::geo::index_ids($solids, $hx, $hy, $skip)] =
                $crate::geo::index_list($solids, $hx, $hy, $skip);
            const MASKS: [u64; $crate::geo::index_cells($hx, $hy) - 1] =
                $crate::geo::index_masks($solids, $hx, $hy, $skip);
            $crate::geo::Index::of($hx, $hy, &START, &IDS).with_masks(&MASKS)
        };
    };
}

/// The side of a square of the fine index ([`Ground::fine`]): which
/// solids a figure's middle over a place of the square can stand under,
/// on or in, for the questions about one place.
pub const FINE: i32 = 3 * M;

/// The squares of the fine index of a floor of `2·hx` by `2·hy`.
const fn fine_squares(hx: i32, hy: i32) -> (i32, i32) {
    let nx = (2 * hx + FINE - 1) / FINE;
    let ny = (2 * hy + FINE - 1) / FINE;
    assert!(nx <= 255 && ny <= 255, "the floor is too wide");
    (nx, ny)
}

/// The squares along one side, of `n`, a figure's middle can be in over
/// solid from `lo` to `hi` along that side (within half its width of
/// it), on a floor whose half is `half`: as a middle's square is found,
/// those at the edges standing for everything past them.
const fn fine_range(lo: i32, hi: i32, half: i32, n: i32) -> (i32, i32) {
    let a = (lo - FIGURE + half).div_euclid(FINE);
    let b = (hi + FIGURE + half).div_euclid(FINE);
    (clamp_to(a, n), clamp_to(b, n))
}

/// `v` held to the squares 0 to `n − 1`.
const fn clamp_to(v: i32, n: i32) -> i32 {
    if v < 0 {
        0
    } else if v > n - 1 {
        n - 1
    } else {
        v
    }
}

/// The length of a fine index's `start`.
pub const fn fine_cells(hx: i32, hy: i32) -> usize {
    let (nx, ny) = fine_squares(hx, hy);
    (nx * ny) as usize + 1
}

/// The length of a fine index's `ids`: every solid once for each square
/// a middle over it can be in.
pub const fn fine_ids(solids: &[Solid], hx: i32, hy: i32, skip: u8) -> usize {
    let (nx, ny) = fine_squares(hx, hy);
    let mut n = 0;
    let mut k = 0;
    while k < solids.len() {
        let w = &solids[k];
        k += 1;
        if w.look == skip {
            continue;
        }
        let (i0, i1) = fine_range(w.x0, w.x1, hx, nx);
        let (j0, j1) = fine_range(w.y0, w.y1, hy, ny);
        n += ((i1 - i0 + 1) * (j1 - j0 + 1)) as usize;
    }
    assert!(n <= u16::MAX as usize, "too many in the fine index");
    n
}

/// Where each square's list begins in a fine index's `ids`.
pub const fn fine_start<const C: usize>(solids: &[Solid], hx: i32, hy: i32, skip: u8) -> [u16; C] {
    let (nx, ny) = fine_squares(hx, hy);
    let mut count = [0u16; C];
    let mut k = 0;
    while k < solids.len() {
        let w = &solids[k];
        k += 1;
        if w.look == skip {
            continue;
        }
        let (i0, i1) = fine_range(w.x0, w.x1, hx, nx);
        let (j0, j1) = fine_range(w.y0, w.y1, hy, ny);
        let mut j = j0;
        while j <= j1 {
            let mut i = i0;
            while i <= i1 {
                count[(j * nx + i) as usize + 1] += 1;
                i += 1;
            }
            j += 1;
        }
    }
    let mut c = 1;
    while c < C {
        count[c] += count[c - 1];
        c += 1;
    }
    count
}

/// The lists of a fine index, square after square, each in the order of
/// the ground's solids.
pub const fn fine_list<const C: usize, const N: usize>(
    solids: &[Solid],
    hx: i32,
    hy: i32,
    start: &[u16; C],
    skip: u8,
) -> [u16; N] {
    let (nx, ny) = fine_squares(hx, hy);
    let mut out = [0u16; N];
    let mut at = *start;
    let mut k = 0;
    while k < solids.len() {
        let w = &solids[k];
        k += 1;
        if w.look == skip {
            continue;
        }
        let (i0, i1) = fine_range(w.x0, w.x1, hx, nx);
        let (j0, j1) = fine_range(w.y0, w.y1, hy, ny);
        let mut j = j0;
        while j <= j1 {
            let mut i = i0;
            while i <= i1 {
                let c = (j * nx + i) as usize;
                out[at[c] as usize] = (k - 1) as u16;
                at[c] += 1;
                i += 1;
            }
            j += 1;
        }
    }
    out
}

/// The breaking solids of each square of a fine index, a bit for each
/// by its number ([`Index`]'s `masks`).
pub const fn fine_masks<const C: usize>(solids: &[Solid], hx: i32, hy: i32, skip: u8) -> [u64; C] {
    let (nx, ny) = fine_squares(hx, hy);
    assert!(C == (nx * ny) as usize, "a word for each square");
    let mut out = [0u64; C];
    let mut k = 0;
    while k < solids.len() {
        let b = break_number(solids, k);
        let w = &solids[k];
        k += 1;
        if b == NOT_BREAK || w.look == skip {
            continue;
        }
        let (i0, i1) = fine_range(w.x0, w.x1, hx, nx);
        let (j0, j1) = fine_range(w.y0, w.y1, hy, ny);
        let mut j = j0;
        while j <= j1 {
            let mut i = i0;
            while i <= i1 {
                out[(j * nx + i) as usize] |= 1 << b;
                i += 1;
            }
            j += 1;
        }
    }
    out
}

/// The fine index of a map, as [`index_of!`] makes the other.
#[macro_export]
macro_rules! fine_of {
    ($vis:vis $index:ident, $solids:expr, $hx:expr, $hy:expr) => {
        $crate::fine_of!($vis $index, $solids, $hx, $hy, without u8::MAX);
    };
    ($vis:vis $index:ident, $solids:expr, $hx:expr, $hy:expr, without $skip:expr) => {
        $vis const $index: $crate::geo::Index = {
            const START: [u16; $crate::geo::fine_cells($hx, $hy)] =
                $crate::geo::fine_start($solids, $hx, $hy, $skip);
            const IDS: [u16; $crate::geo::fine_ids($solids, $hx, $hy, $skip)] =
                $crate::geo::fine_list($solids, $hx, $hy, &START, $skip);
            const MASKS: [u64; $crate::geo::fine_cells($hx, $hy) - 1] =
                $crate::geo::fine_masks($solids, $hx, $hy, $skip);
            $crate::geo::Index::fine_of($hx, $hy, &START, &IDS).with_masks(&MASKS)
        };
    };
}

/// The fine index of `solids` made as the program runs, for the tests.
#[cfg(test)]
pub fn fine(solids: &'static [Solid], hx: i32, hy: i32) -> &'static Index {
    extern crate std;
    use std::boxed::Box;
    use std::vec;
    let (nx, ny) = fine_squares(hx, hy);
    let mut lists = vec![vec![]; (nx * ny) as usize];
    for (k, w) in solids.iter().enumerate() {
        let (i0, i1) = fine_range(w.x0, w.x1, hx, nx);
        let (j0, j1) = fine_range(w.y0, w.y1, hy, ny);
        for j in j0..=j1 {
            for i in i0..=i1 {
                lists[(j * nx + i) as usize].push(k as u16);
            }
        }
    }
    let mut start = vec![0u16];
    let mut ids = vec![];
    let mut masks = vec![];
    for l in lists {
        let mask = l
            .iter()
            .fold(0u64, |m, &k| match break_number(solids, usize::from(k)) {
                NOT_BREAK => m,
                b => m | 1 << b,
            });
        masks.push(mask);
        ids.extend(l);
        start.push(ids.len() as u16);
    }
    Box::leak(Box::new(
        Index::fine_of(
            hx,
            hy,
            Box::leak(start.into_boxed_slice()),
            Box::leak(ids.into_boxed_slice()),
        )
        .with_masks(Box::leak(masks.into_boxed_slice())),
    ))
}

/// Words of the bits a set of solids is kept in ([`Ground::set_along`]):
/// room for as many as a map has at most (`byn::MOST`, 2 304: Staden has
/// over 2 000, and a shot or a look on it asked them all, Arena 18).
pub const SET_WORDS: usize = 36;
const _: () = assert!(64 * SET_WORDS >= crate::byn::MOST);

/// The most solids of a square a run sorts out the few it asks from.
const FEW: usize = 160;

/// The solids a run asks: a few by their numbers, or those near a place.
#[derive(Clone, Copy)]
enum Few<'a> {
    Of(&'a [u16]),
    Near(P),
}

/// The solids near a place: those of its square of the index, or all;
/// then the ground's few that come and go ([`Ground::extra`]).
pub struct Near<'a> {
    solids: &'a [Solid],
    ids: Option<&'a [u16]>,
    k: usize,
    extra: &'a [Solid],
    breaks: &'a [u8],
    gone: u64,
}

impl<'a> Iterator for Near<'a> {
    type Item = &'a Solid;

    // Where nothing is gone, as on a map with no barricade places all the
    // time, the list as it is and nothing more: the walking of figures
    // asks it more than anything else, and a larger `next` is not inlined
    // there (a room's calls cost half as much again, Arena 22).
    #[inline(always)]
    fn next(&mut self) -> Option<&'a Solid> {
        if self.gone != 0 {
            return self.next_there();
        }
        let k = self.k;
        self.k += 1;
        let n = self.ids.map_or(self.solids.len(), <[u16]>::len);
        if k >= n {
            return self.extra.get(k - n);
        }
        match self.ids {
            Some(ids) => self.solids.get(usize::from(ids[k])),
            None => self.solids.get(k),
        }
    }
}

impl<'a> Near<'a> {
    /// [`Iterator::next`] past the solids that are gone.
    #[inline(never)]
    fn next_there(&mut self) -> Option<&'a Solid> {
        loop {
            let k = self.k;
            self.k += 1;
            let n = self.ids.map_or(self.solids.len(), <[u16]>::len);
            if k >= n {
                return self.extra.get(k - n);
            }
            let id = match self.ids {
                Some(ids) => usize::from(ids[k]),
                None => k,
            };
            if is_gone(self.breaks, self.gone, id) {
                continue;
            }
            return self.solids.get(id);
        }
    }
}

/// What a solid that can break is not: one of the map's
/// ([`Ground::breaks`]).
pub const NOT_BREAK: u8 = u8::MAX;

/// The most solids of a map that can break, both sides together: one bit
/// each in [`Ground::gone`].
pub const MOST_BREAKS: usize = 64;

/// Whether solid `id` is gone: one that can break and has, or a
/// barricade not built (Arena 22).
#[inline]
fn is_gone(breaks: &[u8], gone: u64, id: usize) -> bool {
    gone != 0
        && breaks
            .get(id)
            .is_some_and(|&b| b != NOT_BREAK && gone & (1 << b) != 0)
}

/// The barricades of a list of solids, which are not there until built: a
/// bit for each by its number among those that break (Arena 22).
pub const fn unbuilt_of<const N: usize>(solids: &[Solid; N]) -> u64 {
    let mut out = 0;
    let mut i = 0;
    let mut n = 0;
    while i < N {
        if crate::maps::look::breaks(solids[i].look).is_some() {
            if solids[i].look == crate::maps::look::BARRICADE {
                out |= 1 << n;
            }
            n += 1;
        }
        i += 1;
    }
    out
}

/// Each solid's number among those that can break, or [`NOT_BREAK`]: by
/// its look ([`crate::maps::look::breaks`]), in the order of the list.
pub const fn break_numbers<const N: usize>(solids: &[Solid; N]) -> [u8; N] {
    let mut out = [NOT_BREAK; N];
    let mut i = 0;
    let mut n = 0;
    while i < N {
        if crate::maps::look::breaks(solids[i].look).is_some() {
            assert!(n < MOST_BREAKS, "at most 64 solids that break");
            out[i] = n as u8;
            n += 1;
        }
        i += 1;
    }
    out
}

/// A floor of `2·hx` by `2·hy` about the origin with solids on it: a
/// map's, or a layout of a test's own.
#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    pub solids: &'a [Solid],
    pub hx: i32,
    pub hy: i32,
    pub index: Option<&'a Index>,
    /// The fine index ([`FINE`]): a figure's middle over a place of one
    /// of its squares can stand under, on or in only the solids of its
    /// list. Like the other it changes no answer; the room's rules have
    /// it, and a page's need not carry it.
    pub fine: Option<&'a Index>,
    /// Where the first team begins (x0, y0, x1, y1), the other at the
    /// same turned: what touches either stops every shot
    /// ([`Ground::guards`]).
    pub yard: Option<(i32, i32, i32, i32)>,
    /// A few solids more that are in no index: the other figures a
    /// figure's course has in its way (`Course::blocks`). Every question
    /// of where a figure can be asks them after the map's; no shot does.
    pub extra: &'a [Solid],
    /// Each solid's number among those that can break, or [`NOT_BREAK`]
    /// (empty where none can), and which of them are gone: a bit for each
    /// by its number (Arena 22). A solid that is gone is in no answer of
    /// the ground, though it stays in the index.
    pub breaks: &'a [u8],
    pub gone: u64,
    /// A map's indexes with its barricades and without them
    /// ([`Indexes`]), and the barricades the index in use leaves out: the
    /// near lists ask no more of what is gone than what that leaves.
    pub indexes: Option<&'a Indexes<'a>>,
    pub open: u64,
}

/// A map's indexes with its barricades (`all`) and without them (`open`,
/// for while none of `unbuilt` is built), so that its ground asks nothing
/// more of every solid near a place while no barricade stands, as is the
/// case most of the time (Arena 22).
#[derive(Clone, Copy, Debug)]
pub struct Indexes<'a> {
    pub all: &'a Index,
    pub fine_all: Option<&'a Index>,
    pub open: &'a Index,
    pub fine_open: Option<&'a Index>,
    pub unbuilt: u64,
}

impl<'a> Ground<'a> {
    /// A ground without an index: every solid is asked every time.
    pub fn plain(solids: &'a [Solid], hx: i32, hy: i32) -> Ground<'a> {
        Ground {
            solids,
            hx,
            hy,
            index: None,
            fine: None,
            yard: None,
            extra: &[],
            breaks: &[],
            gone: 0,
            indexes: None,
            open: 0,
        }
    }

    /// The same ground with the solids of `gone` gone ([`Ground::gone`]),
    /// asked through the index without barricades while none is built.
    pub fn without(self, gone: u64) -> Ground<'a> {
        let mut g = Ground { gone, ..self };
        if let Some(x) = self.indexes {
            if gone & x.unbuilt == x.unbuilt {
                (g.index, g.fine, g.open) = (Some(x.open), x.fine_open, x.unbuilt);
            } else {
                (g.index, g.fine, g.open) = (Some(x.all), x.fine_all, 0);
            }
        }
        g
    }

    /// Whether solid `id` of the list is there: not one that is gone.
    pub fn present(&self, id: usize) -> bool {
        !is_gone(self.breaks, self.gone, id)
    }

    /// What is gone of the solids the index in use lists: not the
    /// barricades it leaves out ([`Ground::open`]).
    #[inline(always)]
    fn near_gone(&self) -> u64 {
        self.gone & !self.open
    }

    /// The same ground with `extra` in it as well ([`Ground::extra`]).
    pub fn with<'b>(&self, extra: &'b [Solid]) -> Ground<'b>
    where
        'a: 'b,
    {
        Ground { extra, ..*self }
    }

    /// Whether `p` lies in a yard where a team begins.
    pub fn in_yard(&self, p: P) -> bool {
        let Some((x0, y0, x1, y1)) = self.yard else {
            return false;
        };
        let inside = |(a0, b0, a1, b1): (i32, i32, i32, i32)| {
            p.0 >= a0 && p.0 <= a1 && p.1 >= b0 && p.1 <= b1
        };
        inside((x0, y0, x1, y1)) || inside((-x1, -y1, -x0, -y0))
    }

    /// Whether `s` stands about a yard where a team begins: within a
    /// metre of it. No shot goes through that, so that nobody is shot
    /// blind from the other yard, which nobody there can see into.
    pub fn guards(&self, s: &Solid) -> bool {
        let Some((x0, y0, x1, y1)) = self.yard else {
            return false;
        };
        let near = |(a0, b0, a1, b1): (i32, i32, i32, i32)| {
            s.x0 < a1 + M && s.x1 > a0 - M && s.y0 < b1 + M && s.y1 > b0 - M
        };
        near((x0, y0, x1, y1)) || near((-x1, -y1, -x0, -y0))
    }

    /// Every solid of the ground that is there.
    pub fn all(&self) -> impl Iterator<Item = Solid> + 'a {
        let (breaks, gone) = (self.breaks, self.gone);
        self.solids
            .iter()
            .enumerate()
            .filter(move |&(k, _)| !is_gone(breaks, gone, k))
            .map(|(_, s)| *s)
    }

    /// The square of the index a place is in.
    fn square(&self, ix: &Index, p: P) -> (i32, i32) {
        let at = |v: i32, half: i32, n: u8| -> i32 {
            ((i64::from(v) + i64::from(half)).div_euclid(i64::from(CELL)) as i32)
                .clamp(0, i32::from(n) - 1)
        };
        (at(p.0, self.hx, ix.nx), at(p.1, self.hy, ix.ny))
    }

    /// Whether `keep` holds for every solid that a line along the floor
    /// from `a` to `b` can meet: those in the lists of the squares of the
    /// index it crosses (some asked more than once), or every solid on a
    /// ground without an index. A solid the line meets holds a point of
    /// the line, which is in some square, and the solid is near that
    /// square: it is in its list. The squares are taken a column at a
    /// time, from where the line comes into the column to where it leaves
    /// it, a unit wider on either side for the rounding.
    pub fn all_along(
        &self,
        a: (i64, i64),
        b: (i64, i64),
        mut keep: impl FnMut(&Solid) -> bool,
    ) -> bool {
        if self.index.is_none() {
            return self.all().all(|s| keep(&s));
        }
        self.lists_along(a, b, |list| {
            let gone = self.near_gone();
            list.iter().all(|&k| {
                is_gone(self.breaks, gone, usize::from(k)) || keep(&self.solids[usize::from(k)])
            })
        })
    }

    /// The solids a line along the floor from `a` to `b` can meet, as
    /// [`Ground::all_along`] finds them, each once: a bit for each solid by
    /// its number, so that they are gone through in the order of the
    /// ground's list. None without an index or with more solids than
    /// bits.
    pub fn set_along(&self, a: (i64, i64), b: (i64, i64)) -> Option<[u64; SET_WORDS]> {
        if self.index.is_none() || self.solids.len() > 64 * SET_WORDS {
            return None;
        }
        let mut set = [0u64; SET_WORDS];
        self.lists_along(a, b, |list| {
            let gone = self.near_gone();
            for &k in list {
                if !is_gone(self.breaks, gone, usize::from(k)) {
                    set[usize::from(k) / 64] |= 1 << (k % 64);
                }
            }
            true
        });
        Some(set)
    }

    /// Whether `each` holds for the list of every square of the index a
    /// line along the floor from `a` to `b` crosses: a column at a time,
    /// from where the line comes into the column to where it leaves it, a
    /// unit wider on either side for the rounding. A solid the line meets
    /// holds a point of the line, which is in some square, and the solid
    /// is near that square: it is in its list. True without an index.
    fn lists_along(
        &self,
        a: (i64, i64),
        b: (i64, i64),
        mut each: impl FnMut(&[u16]) -> bool,
    ) -> bool {
        let Some(ix) = self.index else {
            return true;
        };
        let cell = |v: i64, half: i32, n: u8| -> usize {
            (v + i64::from(half))
                .div_euclid(i64::from(CELL))
                .clamp(0, i64::from(n) - 1) as usize
        };
        let (a, b) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        let (i0, i1) = (cell(a.0, self.hx, ix.nx), cell(b.0, self.hx, ix.nx));
        // In whole numbers of 64 bits where they are enough, as they are
        // for anything on a floor (whose sides are under 2^31 units).
        let small = |v: i64| v.unsigned_abs() < 1 << 31;
        let narrow = small(b.1 - a.1) && small(b.0 - a.0);
        let y_at = |x: i64| -> i64 {
            if narrow {
                a.1 + ((b.1 - a.1) * (x - a.0)).div_euclid(b.0 - a.0)
            } else {
                let num = i128::from(b.1 - a.1) * i128::from(x - a.0);
                a.1 + num.div_euclid(i128::from(b.0 - a.0)) as i64
            }
        };
        for i in i0..=i1 {
            let left = -i64::from(self.hx) + i as i64 * i64::from(CELL);
            let x0 = if i == i0 { a.0 } else { left.max(a.0) };
            let x1 = if i == i1 {
                b.0
            } else {
                (left + i64::from(CELL)).min(b.0)
            };
            let (ya, yb) = if b.0 == a.0 {
                (a.1, b.1)
            } else {
                (y_at(x0), y_at(x1))
            };
            let (lo, hi) = (ya.min(yb) - 1, ya.max(yb) + 1);
            for j in cell(lo, self.hy, ix.ny)..=cell(hi, self.hy, ix.ny) {
                if !each(ix.list(j * usize::from(ix.nx) + i)) {
                    return false;
                }
            }
        }
        true
    }

    /// The solids that can hold any point of the box from `lo` to `hi`
    /// along the floor, in the order of the ground's list: those of the
    /// square of the index the box lies in, when it lies within a square
    /// grown by how near a solid is to be in its list, or else all.
    pub fn near_box(&self, lo: (i64, i64), hi: (i64, i64)) -> Near<'a> {
        let all = Near {
            solids: self.solids,
            ids: None,
            k: 0,
            extra: self.extra,
            breaks: self.breaks,
            gone: self.gone,
        };
        let Some(ix) = self.index else {
            return all;
        };
        let mid = (((lo.0 + hi.0) / 2) as i32, ((lo.1 + hi.1) / 2) as i32);
        let (i, j) = self.square(ix, mid);
        let (x0, y0) = (
            -i64::from(self.hx) + i64::from(i) * i64::from(CELL) - i64::from(REACH),
            -i64::from(self.hy) + i64::from(j) * i64::from(CELL) - i64::from(REACH),
        );
        let side = i64::from(CELL) + 2 * i64::from(REACH);
        // Strictly inside: a solid that touches the box overlaps the
        // grown square, as its list asks.
        if lo.0 <= x0 || lo.1 <= y0 || hi.0 >= x0 + side || hi.1 >= y0 + side {
            return all;
        }
        let c = (j * i32::from(ix.nx) + i) as usize;
        Near {
            solids: self.solids,
            ids: Some(ix.list(c)),
            k: 0,
            extra: self.extra,
            breaks: self.breaks,
            gone: ix.gone_in(c, self.near_gone()),
        }
    }

    /// The solids a figure whose middle is over `q` can stand under, on
    /// or in: those of its square of the fine index, or those near it.
    fn near_point(&self, q: P) -> Near<'a> {
        let Some(fx) = self.fine else {
            return self.near(q);
        };
        let at = |v: i32, half: i32, n: u8| -> usize {
            (i64::from(v) + i64::from(half))
                .div_euclid(i64::from(FINE))
                .clamp(0, i64::from(n) - 1) as usize
        };
        let (i, j) = (at(q.0, self.hx, fx.nx), at(q.1, self.hy, fx.ny));
        let c = j * usize::from(fx.nx) + i;
        Near {
            solids: self.solids,
            ids: Some(fx.list(c)),
            k: 0,
            extra: self.extra,
            breaks: self.breaks,
            gone: fx.gone_in(c, self.near_gone()),
        }
    }

    /// The solids a body at home about `p` can meet.
    pub fn near(&self, p: P) -> Near<'a> {
        // (Every solid where there is no index: all that is gone.)
        let (ids, gone) = match self.index {
            Some(ix) => {
                let (i, j) = self.square(ix, p);
                let c = (j * i32::from(ix.nx) + i) as usize;
                (Some(ix.list(c)), ix.gone_in(c, self.near_gone()))
            }
            None => (None, self.gone),
        };
        Near {
            solids: self.solids,
            ids,
            k: 0,
            extra: self.extra,
            breaks: self.breaks,
            gone,
        }
    }

    /// The steps for which `a + i·s` stays where the solids near `a` are
    /// all it can meet: the last of them, or never an end.
    fn at_home(&self, a: P, s: P) -> i64 {
        let Some(ix) = self.index else {
            return NEVER;
        };
        let (i, j) = self.square(ix, a);
        let (x0, y0) = (-self.hx + i * CELL - SLACK, -self.hy + j * CELL - SLACK);
        let (x1, y1) = (x0 + CELL + 2 * SLACK, y0 + CELL + 2 * SLACK);
        both(
            between(i64::from(a.0), i64::from(s.0), i64::from(x0), i64::from(x1)),
            between(i64::from(a.1), i64::from(s.1), i64::from(y0), i64::from(y1)),
        )
        .1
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

    /// Whether a figure's middle may be over `q` at all: on the floor,
    /// half its width from the edge.
    fn on_area(&self, q: P) -> bool {
        let (bx, by) = (self.hx - FIGURE, self.hy - FIGURE);
        q.0 >= -bx && q.0 <= bx && q.1 >= -by && q.1 <= by
    }

    /// What a figure whose feet are at `z` has under it over `q`: the
    /// highest top no more than a step above its feet, or the floor.
    pub fn support(&self, q: P, z: i32) -> i32 {
        let mut top = 0;
        for w in self.near_point(q) {
            if w.z1 > top && w.z1 <= z + STEP && over(q, w) {
                top = w.z1;
            }
        }
        top
    }

    /// What the feet of a figure at `z` over `q` stand on, for the page
    /// to make its steps heard: the look of the solid whose top is under
    /// them ([`Ground::support`]), the one under its middle where there
    /// are two, or `None` on the floor.
    pub fn underfoot(&self, q: P, z: i32) -> Option<u8> {
        let top = self.support(q, z);
        if top == 0 {
            return None;
        }
        let mut found = None;
        for w in self.near_point(q) {
            if w.z1 == top && over(q, w) {
                if q.0 >= w.x0 && q.0 <= w.x1 && q.1 >= w.y0 && q.1 <= w.y1 {
                    return Some(w.look);
                }
                found.get_or_insert(w.look);
            }
        }
        found
    }

    /// The look of the lowest solid over the point `q` whose bottom is at
    /// `z` or higher: what is over a figure's head, for the page to know
    /// a room's floor from the open ground.
    pub fn above(&self, q: P, z: i32) -> Option<u8> {
        let mut low: Option<(i32, u8)> = None;
        for w in self.near_point(q) {
            let over = q.0 >= w.x0 && q.0 <= w.x1 && q.1 >= w.y0 && q.1 <= w.y1;
            if over && w.z0 >= z && low.is_none_or(|l| w.z0 < l.0) {
                low = Some((w.z0, w.look));
            }
        }
        low.map(|l| l.1)
    }

    /// What a shot that ended at `p` (along the floor, then up) ended in,
    /// for the page to make it heard: a solid it is at, within a
    /// centimetre; the floor; or neither, in the air at the end of its
    /// reach.
    pub fn struck(&self, p: (i64, i64, i64)) -> Struck {
        let e = i64::from(M / 100);
        let narrow = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        for w in self.near_point((narrow(p.0), narrow(p.1))) {
            if p.0 >= i64::from(w.x0) - e
                && p.0 <= i64::from(w.x1) + e
                && p.1 >= i64::from(w.y0) - e
                && p.1 <= i64::from(w.y1) + e
                && p.2 >= i64::from(w.z0) - e
                && p.2 <= i64::from(w.z1) + e
            {
                return Struck::Solid(w.look);
            }
        }
        if p.2 <= e {
            Struck::Floor
        } else {
            Struck::Air
        }
    }

    /// Whether a figure `h` tall fits with its feet at `z` over `q`: on
    /// the floor's area, and no solid between a step above its feet and
    /// its head. Touching one is allowed.
    pub fn fits(&self, q: P, z: i32, h: i32) -> bool {
        self.on_area(q)
            && self
                .near_point(q)
                .all(|w| !(w.z0 < z + h && w.z1 > z + STEP && over(q, w)))
    }

    /// The speed upwards a jump of `b` begins with when it goes the way
    /// of the step `d`: [`JUMP`], or, against an edge between
    /// [`MANTLE_FROM`] and [`MANTLE_TOP`] over its feet with room on top
    /// for a figure ducking, the slowest of [`MANTLE_SPEEDS`] that brings
    /// its feet within half a step of a step under the top, so that it
    /// stands up on it as on a stair (Arena 20). A figure that stands
    /// still, or is in the air, jumps as ever.
    pub fn leap_speed(&self, b: &Body, d: P) -> i32 {
        if b.air || d == (0, 0) {
            return JUMP;
        }
        let ahead = step_towards(d, FIGURE + MANTLE_REACH);
        let q = (b.p.0 + ahead.0, b.p.1 + ahead.1);
        let top = self.support(q, b.z + MANTLE_TOP - STEP);
        let high = top - b.z;
        if !(MANTLE_FROM < high && high <= MANTLE_TOP) || !self.fits(q, top, DUCK) {
            return JUMP;
        }
        let need = high - STEP + STEP / 2;
        MANTLE_SPEEDS
            .iter()
            .copied()
            .find(|&v| rise(v) >= need)
            .unwrap_or(JUMP)
    }

    /// Jump the body `b` going the way of `d`: [`Ground::leap_speed`].
    pub fn leap(&self, b: &mut Body, d: P) {
        let vz = self.leap_speed(b, d);
        b.jump_at(vz);
    }

    /// Where the feet of the ducked body `b` are when it stands up, if it
    /// can: in the air it lets them down again by [`TUCK`] where there is
    /// room under them, else it stands up where it is where there is room
    /// over it.
    fn stand_up(&self, b: &Body) -> Option<i32> {
        if b.air {
            let low = b.z - TUCK;
            if low >= 0 && self.support(b.p, low) <= low && self.fits(b.p, low, STAND) {
                return Some(low);
            }
        }
        self.fits(b.p, b.z, STAND).then_some(b.z)
    }

    /// What a body `h` tall has under it over `q`: [`Ground::support`],
    /// but no step up to where it would not fit, under something low.
    fn under(&self, q: P, b: &Body, h: i32) -> i32 {
        let s = self.support(q, b.z);
        if s > b.z && !self.fits(q, s, h) {
            self.support(q, b.z - STEP)
        } else {
            s
        }
    }

    /// Whether a body may go to `q`: it fits there at the height it will
    /// have, on what is under it there if that is within a step, in the
    /// air never lower than it is.
    fn clear(&self, q: P, b: &Body, h: i32) -> bool {
        if !self.on_area(q) {
            return false;
        }
        // One look at the solids over and under `q`: what is under the
        // feet, the lowest of what is well over a step, and whether
        // anything ends between one step and two above the feet, which
        // is in the way or not by where the feet will be.
        let (mut s, mut lowest, mut between) = (0, i32::MAX, false);
        for w in self.near_point(q) {
            if !over(q, w) {
                continue;
            }
            if w.z1 <= b.z + STEP {
                s = s.max(w.z1);
            } else if w.z1 > b.z + 2 * STEP {
                lowest = lowest.min(w.z0);
            } else {
                between = true;
            }
        }
        let z = if b.air {
            b.z.max(s)
        } else if s >= b.z - STEP {
            s
        } else {
            b.z
        };
        if between {
            return self.fits(q, z, h);
        }
        lowest >= z + h
    }

    /// The walking rule: a body that wants the step `d` takes all of it
    /// when that way is clear, else slides along x, else along y, else
    /// stays.
    pub(crate) fn choose(&self, b: &Body, d: P, h: i32) -> Mode {
        if d == (0, 0) {
            return Mode::Stay;
        }
        if self.clear(add(b.p, d), b, h) {
            return Mode::Full;
        }
        if d.0 != 0 && d.1 != 0 {
            if self.clear(add(b.p, (d.0, 0)), b, h) {
                return Mode::AlongX;
            }
            if self.clear(add(b.p, (0, d.1)), b, h) {
                return Mode::AlongY;
            }
        }
        Mode::Stay
    }

    /// A body standing over `p` on what is under feet at `z` there.
    pub fn stand(&self, p: P, z: i32) -> Body {
        Body {
            p,
            z: self.support(p, z),
            ..Body::REST
        }
    }

    /// One millisecond of a body: the definition of how figures move.
    ///
    /// It ducks when it is asked to and stands up when it is not and has
    /// the room. It takes its step along the floor by the walking rule.
    /// On the ground it then stands on what is under it there, a step up
    /// or down at most, or begins to fall. In the air it rises or falls
    /// by its speed, stopped by what is over its head and by what it
    /// comes down on, and every [`BEAT`] ms its speed changes.
    pub fn step(&self, b: &mut Body, w: &Want) {
        if w.duck {
            // In the air it draws its feet up ([`TUCK`]).
            if !b.ducked && b.air && self.fits(b.p, b.z + TUCK, DUCK) {
                b.z += TUCK;
            }
            b.ducked = true;
        } else if b.ducked {
            if let Some(z) = self.stand_up(b) {
                b.z = z;
                b.ducked = false;
            }
        }
        let h = b.height();
        let d = w.d[usize::from(b.ducked)];
        let s = self.choose(b, d, h).step(d);
        let p = add(b.p, s);
        let under = self.under(p, b, h);
        b.p = p;
        if !b.air {
            if under >= b.z - STEP {
                b.z = under;
            } else {
                b.air = true;
                b.vz = -FALL / 2;
                b.beat = BEAT;
            }
            return;
        }
        let mut z = b.z + b.vz;
        if b.vz > 0 {
            // What is over its head: it fitted under it before the step.
            let from = b.z.max(under) + h;
            let mut roof = i32::MAX;
            for w in self.near_point(p) {
                if w.z0 >= from && w.z0 < roof && over(p, w) {
                    roof = w.z0;
                }
            }
            if z > roof - h {
                z = roof - h;
                b.vz = 0;
            }
        }
        if z <= under {
            z = under;
            if b.vz <= 0 {
                b.z = z;
                b.air = false;
                b.vz = 0;
                b.beat = 0;
                return;
            }
        }
        b.z = z;
        b.beat -= 1;
        if b.beat == 0 {
            b.vz = (b.vz - FALL).max(FASTEST_FALL);
            b.beat = BEAT;
        }
    }

    /// The solids a run asks: its few, or those near its place.
    fn among<'b>(&'b self, few: Few<'b>) -> Near<'b> {
        match few {
            // (The few are of those that are there: [`Ground::few`].)
            Few::Of(ids) => Near {
                solids: self.solids,
                ids: Some(ids),
                k: 0,
                extra: self.extra,
                breaks: self.breaks,
                gone: 0,
            },
            Few::Near(home) => self.near(home),
        }
    }

    /// Of the solids near `p`, those a run from there with steps `s`,
    /// at home for `n` of them, can come near (into `ids`): those whose
    /// box, grown by a figure's half width, the step `d` the run may be
    /// tried along, a step and a little more, meets the box of the
    /// middles `p + k·s` for `k` from −2 to `n + 1`. A solid the run's
    /// lines meet at a step up to `n` holds the figure's middle grown so
    /// at that step: it is one of them. What a line meets after step `n`
    /// is past the end of the run and changes nothing
    /// (`a_run_asks_few_solids_and_finds_what_asking_all_found`). None
    /// when there is no index, the run is at home for ever, or the
    /// square has more solids than room for them.
    fn few<'b>(&self, p: P, s: P, d: P, n: i64, ids: &'b mut [u16; FEW]) -> Option<&'b [u16]> {
        let ix = self.index?;
        if n == NEVER || n < 0 {
            return None;
        }
        let (i, j) = self.square(ix, p);
        let c = (j * i32::from(ix.nx) + i) as usize;
        let list = ix.list(c);
        if list.len() > FEW {
            return None;
        }
        let gone = ix.gone_in(c, self.near_gone());
        let ends = |a: i32, v: i32| {
            let (u, w) = (
                i64::from(a) - 2 * i64::from(v),
                i64::from(a) + (n + 1) * i64::from(v),
            );
            (u.min(w), u.max(w))
        };
        let ((x0, x1), (y0, y1)) = (ends(p.0, s.0), ends(p.1, s.1));
        let mx = i64::from(FIGURE) + i64::from(d.0.abs()) + i64::from(s.0.abs()) + 2;
        let my = i64::from(FIGURE) + i64::from(d.1.abs()) + i64::from(s.1.abs()) + 2;
        let mut k = 0;
        for &id in list {
            if is_gone(self.breaks, gone, usize::from(id)) {
                continue;
            }
            let w = &self.solids[usize::from(id)];
            if i64::from(w.x1) + mx >= x0
                && i64::from(w.x0) - mx <= x1
                && i64::from(w.y1) + my >= y0
                && i64::from(w.y0) - my <= y1
            {
                ids[k] = id;
                k += 1;
            }
        }
        Some(&ids[..k])
    }

    /// The first step `i >= from` of a line at which some solid is of
    /// `kind`; for walls, the edge of the floor too.
    fn any(&self, few: Few<'_>, l: &Line, from: i64, kind: Kind, h: i32) -> i64 {
        let mut first = NEVER;
        if kind.edge() {
            let (lo, hi) = self.on_floor(l.a, l.s, FIGURE);
            if lo > hi || from < lo || from > hi {
                return from;
            }
            if hi != NEVER {
                first = hi + 1;
            }
        }
        for w in self.among(few) {
            let (lo, hi) = when(l, w, kind, h);
            if lo <= hi && hi >= from {
                first = first.min(lo.max(from));
            }
        }
        first
    }

    /// The first step `i >= from` of a line at which no solid is of
    /// `kind`; for walls, on the floor's area too. Never, when there is
    /// no such step.
    fn none(&self, few: Few<'_>, l: &Line, from: i64, kind: Kind, h: i32) -> i64 {
        let (mut j, mut last) = (from, NEVER);
        if kind.edge() {
            let (lo, hi) = self.on_floor(l.a, l.s, FIGURE);
            if lo > hi {
                return NEVER;
            }
            j = j.max(lo);
            last = hi;
        }
        // Each pass leaves one solid behind for good: a thing on a
        // straight line is inside a box for one unbroken stretch.
        for _ in 0..=self.solids.len() + self.extra.len() {
            if j > last {
                return NEVER;
            }
            let mut moved = false;
            for w in self.among(few) {
                let (lo, hi) = when(l, w, kind, h);
                if lo <= j && j <= hi {
                    if hi == NEVER {
                        return NEVER;
                    }
                    j = hi + 1;
                    moved = true;
                }
            }
            if !moved {
                return j;
            }
        }
        NEVER
    }

    /// The steps from `b` on that are all alike, found without taking
    /// them: for each `k` up to `n`, `k` steps of [`Ground::step`] leave
    /// the body at `b.on(s, vz, k)`.
    ///
    /// The stretch ends before the first step at which anything else
    /// could happen: the walking rule choosing otherwise, a stair, an
    /// edge, a landing, a roof, the beat, standing up. It may end sooner
    /// than it has to; the step after it is taken by [`Ground::step`],
    /// which is always right.
    pub fn run(&self, b: &Body, w: &Want) -> Run {
        self.run_with(b, w, true)
    }

    /// [`Ground::run`], asking its few solids or (`few` false) all those
    /// near its place, as it did before.
    pub(crate) fn run_with(&self, b: &Body, w: &Want, few: bool) -> Run {
        // Ducking or standing up is the first thing a step does.
        if w.duck != b.ducked && (w.duck || self.stand_up(b).is_some()) {
            return Run {
                s: (0, 0),
                vz: 0,
                n: 0,
            };
        }
        // On a stair a figure stands on the highest step under it: one
        // that is not there yet gets there step by step.
        let h = b.height();
        if !b.air && self.under(b.p, b, h) != b.z {
            return Run {
                s: (0, 0),
                vz: 0,
                n: 0,
            };
        }
        let d = w.d[usize::from(b.ducked)];
        let mode = self.choose(b, d, h);
        let s = mode.step(d);
        let vz = if b.air { b.vz } else { 0 };
        if !b.air && mode == Mode::Stay {
            return Run { s, vz, n: NEVER };
        }
        let p = b.p;
        let line = Line {
            a: p,
            s,
            zb: i64::from(b.z) - i64::from(vz),
            vz: i64::from(vz),
        };
        // The first step that has to be taken for itself.
        let home = self.at_home(p, s);
        let mut first = home.saturating_add(1);
        let mut ids = [0u16; FEW];
        let few = match self.few(p, s, d, home, &mut ids).filter(|_| few) {
            Some(ids) => Few::Of(ids),
            None => Few::Near(p),
        };
        if b.air {
            first = first.min(i64::from(b.beat));
            first = first.min(self.any(few, &line, 1, Kind::Fall, h));
            if vz > 0 {
                first = first.min(self.any(few, &line, 1, Kind::Roof, h));
            }
            if vz < 0 {
                // The floor: the first step that ends at it or under.
                first = first.min((div_ceil(line.zb, -line.vz) - 1).max(1));
            }
        } else {
            first = first.min(self.any(few, &line, 1, Kind::Meet, h));
            if b.z > 0 {
                first = first.min(self.none(few, &line, 1, Kind::On, h));
            }
        }
        if b.ducked && !w.duck {
            // Where it has the room after a step, the next stands it up.
            let after = Line {
                zb: line.zb + line.vz,
                ..line
            };
            first = first.min(
                self.none(few, &after, 1, Kind::Wall, STAND)
                    .saturating_add(1),
            );
            // In the air it may stand up with its feet let down by
            // [`TUCK`] ([`Ground::stand_up`]): not before its feet would
            // be above the floor, nothing under them would be a step up
            // and it would have the room, each of which is a step found
            // here. Before this every step of such a body was taken for
            // itself.
            if b.air {
                let low = Line {
                    zb: after.zb - i64::from(TUCK),
                    ..after
                };
                let above = if low.zb + low.vz >= 0 {
                    1
                } else if low.vz > 0 {
                    div_ceil(-low.zb, low.vz).max(1)
                } else {
                    NEVER
                };
                let both = above
                    .max(self.none(few, &low, 1, Kind::Up, STAND))
                    .max(self.none(few, &low, 1, Kind::Wall, STAND));
                first = first.min(both.saturating_add(1));
            }
        }
        // A slide goes on while the ways it did not take are shut for
        // sure: by something that is in the way wherever the feet would
        // come to be.
        let mut shut = |to: P| {
            let l = Line {
                a: sub(add(p, to), s),
                ..line
            };
            let mut open = self.none(few, &l, 2, Kind::Sure, h);
            if open < first {
                // Or by something in the way of feet that stay as high
                // as they are: with no step up there, and on the ground
                // the same ground under them.
                let mut plain = self.none(few, &l, 2, Kind::Wall, h);
                plain = plain.min(self.any(few, &l, 2, Kind::Up, h));
                if !b.air && b.z > 0 {
                    plain = plain.min(self.none(few, &l, 2, Kind::On, h));
                }
                open = open.max(plain);
                // Or, reckoned exactly, while nothing about the way
                // changes at all: a step up the body does not fit on (a
                // sill under a lintel, a stair under the floor above) is
                // no opening, and was taken for one each millisecond
                // (granskning 0072, fynd 1 and 3).
                if open < first {
                    open = open.max(self.changes(few, &l, b.z, vz, h));
                }
            }
            first = first.min(open);
        };
        match mode {
            Mode::AlongX => shut(d),
            Mode::AlongY => {
                shut(d);
                shut((d.0, 0));
            }
            _ => {}
        }
        // In the air what is in the way now may not be a moment on. A
        // body that stays where it is only rises or falls, and the
        // walking rule can choose otherwise only where its feet come to
        // a height at which something over a way it wants changes what
        // it is to it ([`Ground::turns`]). Reckoned from the kinds alone,
        // a step up that opened the way was taken for an opening even
        // where the body does not fit on it: under the lintel of a
        // window a ducked body pressed to it took every millisecond for
        // itself, and the page that walks it again each frame from the
        // room's last word went over its budget.
        if mode == Mode::Stay && d != (0, 0) {
            let n = if d.0 != 0 && d.1 != 0 { 3 } else { 1 };
            for &to in &[d, (d.0, 0), (0, d.1)][..n] {
                first = first.min(self.turns(add(p, to), b.z, vz, h));
            }
        }
        Run {
            s,
            vz,
            n: if first == NEVER { NEVER } else { first - 1 },
        }
    }

    /// The first step `k >= 2` of a body that stays where it is and
    /// rises or falls `vz` a step from feet at `z`, `h` tall, at which
    /// [`Ground::clear`] may say otherwise of `q`: where its feet, at
    /// `z + (k - 1)·vz` before the step, have come within a unit of or
    /// past a height at which a solid over `q` changes what it is to
    /// them. What `clear` asks of each solid changes only there: whether
    /// it is under the feet within a step (`z1 - STEP`), well over them
    /// (`z1 - 2·STEP`), over the head (`z0 - h`), and whether the feet
    /// are above what is under them (`z1`).
    fn turns(&self, q: P, z: i32, vz: i32, h: i32) -> i64 {
        // A body that neither rises nor falls stays where it is: nothing
        // changes, even with its feet at one of those heights (its head
        // against a roof until the next beat, granskning 0072, fynd 2).
        if vz == 0 {
            return NEVER;
        }
        let mut first = NEVER;
        for w in self.near_point(q) {
            if over(q, w) {
                for c in turning(w, h) {
                    first = first.min(crosses(c, z, vz));
                }
            }
        }
        first
    }

    /// The first step `k >= 2` of a line at which [`Ground::clear`] may
    /// say otherwise of the place `a + k·s` than of `a + s`, for a body
    /// `h` tall whose feet are at `z + (k - 1)·vz` before the step: where
    /// the place comes onto or off the floor's area or a solid, grown by
    /// half a figure, or the feet come to a height at which a solid over
    /// it changes what it is to them ([`Ground::turns`]). What `clear`
    /// asks of each solid changes only there.
    fn changes(&self, few: Few<'_>, l: &Line, z: i32, vz: i32, h: i32) -> i64 {
        let mut first = edge_of(self.on_floor(l.a, l.s, FIGURE));
        for w in self.among(few) {
            let across = inside(l.a, l.s, w, FIGURE);
            first = first.min(edge_of(across));
            if across.0 <= 1 && 1 <= across.1 && vz != 0 {
                for c in turning(w, h) {
                    first = first.min(crosses(c, z, vz));
                }
            }
        }
        first
    }

    /// Where a body that starts as `b` and wants `w` is after `ms` steps.
    pub fn walk(&self, mut b: Body, w: &Want, mut ms: i64) -> Body {
        while ms > 0 {
            let run = self.run(&b, w);
            let k = run.n.min(ms);
            b = b.on(run.s, run.vz, k);
            ms -= k;
            if ms == 0 {
                break;
            }
            self.step(&mut b, w);
            ms -= 1;
        }
        b
    }
}

/// Whether a figure's square about `q` lies over or under any of `w`.
fn over(q: P, w: &Solid) -> bool {
    q.0 > w.x0 - FIGURE && q.0 < w.x1 + FIGURE && q.1 > w.y0 - FIGURE && q.1 < w.y1 + FIGURE
}

/// The whole square root, rounded down.
pub fn isqrt(n: i64) -> i64 {
    if n <= 0 {
        return 0;
    }
    // A first guess from the bit length, at or above the root, then
    // Newton from above: a handful of steps where starting from `n` took
    // dozens. From anywhere at or above the root the steps come down to
    // it and stop there (`isqrt_is_the_root_rounded_down`).
    let bits = 64 - n.leading_zeros();
    let mut x: i64 = 1 << bits.div_ceil(2);
    let mut y = (x + n / x) / 2;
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
