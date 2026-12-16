//! The ways across a ground of the game where the last one standing wins
//! ([`crate::mode::LAST`]), for the bots.
//!
//! The grounds of that game are larger than the lattice of [`crate::nav`]
//! holds, and their houses have floors over floors, which a lattice of
//! heights does not see. So the bots go by places a walk leads to and the
//! straight walks between them: the places the buildings name (doors,
//! the foot and head of each stair, the rooms) and a lattice of places
//! out in the open every [`LATTICE`]; between two of them, near enough,
//! there is a way where a figure walking straight from the one gets to
//! the other by the rules of the ground ([`walks`]). The ways of each
//! map are worked out once, by `examples/ways.rs`, and kept with it; a
//! test works them out again and holds them to what is kept.
//!
//! A bot goes to a place by the places its way passes: for each of a few
//! goals at a time the room keeps how far every place is from it along
//! the ways ([`Paths`]), the first time a bot heads there.

use crate::byn::Spot;
use crate::geo::{self, Body, Ground, Want, M, STAND, STEP};

/// The places of the lattice out in the open are this far apart.
pub const LATTICE: i32 = 6 * M;
/// Two places further apart than this along the floor have no way
/// between them of their own, nor two that are further apart upwards.
pub const REACH: i32 = 95 * M / 10;
pub const REACH_UP: i32 = 35 * M / 10;
/// A walk ends at the place it went to when it is this near it along the
/// floor and a step from its height.
pub const NEAR: i32 = M / 2;
/// The speed a walk is tried at: the knife's, the quickest.
const SPEED: i32 = 320;

/// The places and the ways of a map: place `k` is `at[k]`, the places a
/// way leads to from it are `to[start[k]..start[k + 1]]`, and those from
/// which a way leads to it `back[back_start[k]..back_start[k + 1]]`, the
/// lengths of those ways ([`length`]) in `back_len` beside them.
#[derive(Clone, Copy, Debug)]
pub struct Ways {
    pub at: &'static [Spot],
    pub start: &'static [u16],
    pub to: &'static [u16],
    pub back_start: &'static [u16],
    pub back: &'static [u16],
    pub back_len: &'static [u16],
}

impl Ways {
    /// No places: the maps of the other games.
    pub const NONE: Ways = Ways {
        at: &[],
        start: &[0],
        to: &[],
        back_start: &[0],
        back: &[],
        back_len: &[],
    };

    pub fn len(&self) -> usize {
        self.at.len()
    }

    pub fn is_empty(&self) -> bool {
        self.at.is_empty()
    }

    /// The places a way leads to from place `k`.
    pub fn from(&self, k: usize) -> &'static [u16] {
        let (a, b) = (usize::from(self.start[k]), usize::from(self.start[k + 1]));
        &self.to[a..b]
    }

    /// The places from which a way leads to place `k`.
    pub fn into(&self, k: usize) -> &'static [u16] {
        let (a, b) = (
            usize::from(self.back_start[k]),
            usize::from(self.back_start[k + 1]),
        );
        &self.back[a..b]
    }

    /// The lengths of the ways into place `k`, beside [`Ways::into`].
    pub fn into_len(&self, k: usize) -> &'static [u16] {
        let (a, b) = (
            usize::from(self.back_start[k]),
            usize::from(self.back_start[k + 1]),
        );
        &self.back_len[a..b]
    }

    /// The place nearest `p` with its feet at `z`, among those on about
    /// the same height (within a storey), or of all when none is.
    pub fn nearest(&self, p: geo::P, z: i32) -> Option<usize> {
        let mut best: Option<(i64, usize)> = None;
        for level in [true, false] {
            for (k, s) in self.at.iter().enumerate() {
                if level && (s.2 - z).abs() > 2 * M {
                    continue;
                }
                let d = geo::dist2(p, (s.0, s.1));
                if best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, k));
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|(_, k)| k)
    }
}

/// The ways of map `k`: those of Staden and of Fjället, none on the
/// other maps.
pub fn of(k: u8) -> &'static Ways {
    match crate::maps::get(k).name {
        "Staden" => &crate::ways_staden::STADEN_WAYS,
        "Fjället" => &crate::ways_fjallet::FJALLET_WAYS,
        _ => &Ways::NONE,
    }
}

/// The places of the lattice of a floor `2·half` square: every
/// [`LATTICE`] from half of it in from the edge.
pub fn lattice(half: i32) -> impl Iterator<Item = geo::P> {
    let n = (2 * half / LATTICE) as usize;
    let first = -half + (2 * half - (n as i32 - 1) * LATTICE) / 2;
    (0..n * n).map(move |k| {
        let (i, j) = ((k % n) as i32, (k / n) as i32);
        (first + i * LATTICE, first + j * LATTICE)
    })
}

/// A place of the lattice where a figure stands on the floor: its feet,
/// on whatever low thing is there; none where it does not fit.
pub fn on_floor(ground: &Ground<'_>, p: geo::P) -> Option<Spot> {
    on_level(ground, p, 0)
}

/// The same on the ground `z` up: what a figure stands on there is
/// within a step of it.
pub fn on_level(ground: &Ground<'_>, p: geo::P, z: i32) -> Option<Spot> {
    let b = ground.stand(p, z);
    ((b.z - z).abs() <= STEP && ground.fits(p, b.z, STAND)).then_some((p.0, p.1, b.z))
}

/// The heights of the open ground of the map named `name` that the
/// lattice of places is laid on: the floor, and on Staden its height in
/// the north too (Arena 18).
pub fn levels(name: &str) -> &'static [i32] {
    match name {
        "Staden" => &[0, crate::staden::HEIGHT * crate::byn::Z],
        "Fjället" => &[
            0,
            crate::fjallet::PLATEAU * crate::byn::Z,
            crate::fjallet::SUMMIT * crate::byn::Z,
        ],
        _ => &[0],
    }
}

/// Whether a figure standing at `a` and walking straight towards `b`
/// gets there by the rules of the ground: within [`NEAR`] of it along the
/// floor and a step of its height, when it has walked as long as the way
/// takes (and a tenth more).
pub fn walks(ground: &Ground<'_>, a: Spot, b: Spot) -> bool {
    let d = (b.0 - a.0, b.1 - a.1);
    let far = geo::isqrt(i64::from(d.0).pow(2) + i64::from(d.1).pow(2));
    if far == 0 {
        return true;
    }
    let start = ground.stand((a.0, a.1), a.2);
    if start.z != a.2 || !ground.fits((a.0, a.1), a.2, STAND) {
        return false;
    }
    let s = geo::step_towards(d, SPEED);
    let w = Want {
        d: [s, s],
        duck: false,
    };
    let ms = far * 11 / 10 / i64::from(SPEED) + 1;
    let end: Body = ground.walk(start, &w, ms);
    // Past it, it walks on: it is near it at some moment of the walk,
    // which is where it is when it has walked the way's length.
    let at = ground.walk(start, &w, far / i64::from(SPEED));
    let near = |e: &Body| {
        geo::dist2(e.p, (b.0, b.1)) <= i64::from(NEAR).pow(2) && (e.z - b.2).abs() <= STEP
    };
    !at.air && (near(&at) || near(&end))
}

/// The places of a map whose buildings name `marks`, on a floor `2·half`
/// square: the marks, and the places of the lattice where a figure stands
/// on the floor that are not within a metre and a half of a mark.
pub fn places<'a>(
    ground: &'a Ground<'a>,
    marks: &'a [Spot],
    half: i32,
    levels: &'a [i32],
) -> impl Iterator<Item = Spot> + 'a {
    let open = lattice(half)
        .flat_map(move |p| levels.iter().filter_map(move |&z| on_level(ground, p, z)))
        .filter(move |s| {
            marks
                .iter()
                .all(|m| geo::dist2((m.0, m.1), (s.0, s.1)) > i64::from(15 * M / 10).pow(2))
        });
    marks.iter().copied().chain(open)
}

/// The places a way leads to from place `k` of `at`: those near enough
/// that a figure walking straight from it gets to.
pub fn ways_from<'a>(
    ground: &'a Ground<'a>,
    at: &'a [Spot],
    k: usize,
) -> impl Iterator<Item = u16> + 'a {
    let a = at[k];
    at.iter().enumerate().filter_map(move |(j, &b)| {
        let near = j != k
            && geo::dist2((a.0, a.1), (b.0, b.1)) <= i64::from(REACH).pow(2)
            && (a.2 - b.2).abs() <= REACH_UP;
        (near && walks(ground, a, b)).then_some(j as u16)
    })
}

/// How many goals the room keeps the ways to at once.
pub const GOALS: usize = 12;
/// The most places a map has.
pub const MOST: usize = 1024;
/// No way there.
pub const FAR: u16 = u16::MAX;

/// For a few goals, how far each place is from it along the ways, in
/// tenths of a metre: the place a bot is at goes on to the place a way leads to
/// whose distance plus the way to it is least.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    goal: [u16; GOALS],
    used: [i64; GOALS],
    dist: [[u16; MOST]; GOALS],
    n: usize,
}

impl Default for Paths {
    fn default() -> Self {
        Self::new()
    }
}

impl Paths {
    pub const fn new() -> Paths {
        Paths {
            goal: [u16::MAX; GOALS],
            used: [i64::MIN; GOALS],
            dist: [[FAR; MOST]; GOALS],
            n: 0,
        }
    }

    /// Forget every goal: another map.
    pub fn clear(&mut self) {
        self.goal = [u16::MAX; GOALS];
        self.used = [i64::MIN; GOALS];
        self.n = 0;
    }

    /// How far each place is from `goal` along the ways, worked out the
    /// first time it is asked for; `now` marks it used, and the goal used
    /// longest ago gives its room to a new one.
    pub fn to(&mut self, ways: &Ways, goal: usize, now: i64) -> &[u16; MOST] {
        let g = goal as u16;
        if let Some(k) = self.goal.iter().position(|&x| x == g) {
            self.used[k] = now;
            return &self.dist[k];
        }
        let k = if self.n < GOALS {
            self.n += 1;
            self.n - 1
        } else {
            (0..GOALS).min_by_key(|&k| self.used[k]).unwrap_or(0)
        };
        self.goal[k] = g;
        self.used[k] = now;
        fill(ways, goal, &mut self.dist[k]);
        &self.dist[k]
    }
}

/// The length of the way from `a` to `b`, along the floor and up, in
/// tenths of a metre.
pub fn length(a: Spot, b: Spot) -> u16 {
    let far = geo::isqrt(
        i64::from(a.0 - b.0).pow(2) + i64::from(a.1 - b.1).pow(2) + i64::from(a.2 - b.2).pow(2),
    );
    (far / i64::from(M / 10)).clamp(1, i64::from(FAR - 1)) as u16
}

/// The most a way is long, in tenths of a metre: a way reaches 9.5
/// metres along the floor and 3.5 up ([`REACH`], [`REACH_UP`]).
const LONGEST: u16 = 102;
/// Buckets of places by their distance, round: more than [`LONGEST`].
const BUCKETS: usize = 128;
const _: () = assert!((LONGEST as usize) < BUCKETS);

/// Whether every way of `ways` is as long as [`length`] says and no
/// longer than the buckets of [`fill`] allow.
pub fn lengths_hold(ways: &Ways) -> bool {
    (0..ways.len()).all(|k| {
        ways.into(k)
            .iter()
            .zip(ways.into_len(k))
            .all(|(&j, &len)| len == length(ways.at[usize::from(j)], ways.at[k]) && len <= LONGEST)
    })
}

/// How far every place is from `goal` along the ways that lead there:
/// the least of the lengths of the ways from it, found from the goal
/// backwards, the nearest place not yet settled each time. The places
/// reached and not settled wait in buckets by their distance, a bucket
/// for each tenth of a metre, round: none waiting is further than the
/// longest way past the nearest, so the buckets ahead of it are enough.
/// Each bucket is a chain both ways (`next`, `prev`), so that a nearer way
/// to a place moves it to another bucket.
fn fill(ways: &Ways, goal: usize, dist: &mut [u16; MOST]) {
    const NIL: u16 = u16::MAX;
    let n = ways.len().min(MOST);
    dist.fill(FAR);
    if goal >= n {
        return;
    }
    let mut head = [NIL; BUCKETS];
    let mut next = [NIL; MOST];
    let mut prev = [NIL; MOST];
    let mut waiting = [false; MOST];
    let bucket = |d: u16| usize::from(d) % BUCKETS;
    let link = |head: &mut [u16; BUCKETS],
                next: &mut [u16; MOST],
                prev: &mut [u16; MOST],
                k: usize,
                d: u16| {
        let b = bucket(d);
        next[k] = head[b];
        prev[k] = NIL;
        if head[b] != NIL {
            prev[usize::from(head[b])] = k as u16;
        }
        head[b] = k as u16;
    };
    dist[goal] = 0;
    link(&mut head, &mut next, &mut prev, goal, 0);
    waiting[goal] = true;
    let mut left = 1usize;
    let mut d = 0u16;
    while left > 0 {
        // The nearest bucket with a place in it.
        let b = bucket(d);
        let Some(k) = (head[b] != NIL).then(|| usize::from(head[b])) else {
            d += 1;
            continue;
        };
        // Off its chain: settled at `d`.
        head[b] = next[k];
        if next[k] != NIL {
            prev[usize::from(next[k])] = NIL;
        }
        waiting[k] = false;
        left -= 1;
        // Every place a way leads from to `k`.
        for (&j, &len) in ways.into(k).iter().zip(ways.into_len(k)) {
            let j = usize::from(j);
            if j >= n {
                continue;
            }
            let via = d.saturating_add(len);
            if via >= dist[j] {
                continue;
            }
            if waiting[j] {
                // From its bucket to a nearer one.
                let (p, q) = (prev[j], next[j]);
                if p == NIL {
                    head[bucket(dist[j])] = q;
                } else {
                    next[usize::from(p)] = q;
                }
                if q != NIL {
                    prev[usize::from(q)] = p;
                }
            } else if dist[j] != FAR {
                // Settled: no shorter way is found to a settled place.
                continue;
            } else {
                waiting[j] = true;
                left += 1;
            }
            dist[j] = via;
            link(&mut head, &mut next, &mut prev, j, via);
        }
    }
}

/// The fill as it was before the buckets: every place asked each time for
/// the nearest not settled. What the tests hold [`fill`] to.
#[cfg(test)]
pub fn fill_slowly(ways: &Ways, goal: usize, dist: &mut [u16; MOST]) {
    let n = ways.len().min(MOST);
    dist.fill(FAR);
    let mut done = [false; MOST];
    if goal >= n {
        return;
    }
    dist[goal] = 0;
    for _ in 0..n {
        // The nearest place not settled.
        let mut best: Option<(u16, usize)> = None;
        for k in 0..n {
            if !done[k] && dist[k] != FAR && best.is_none_or(|(d, _)| dist[k] < d) {
                best = Some((dist[k], k));
            }
        }
        let Some((d, k)) = best else {
            break;
        };
        done[k] = true;
        // Every place a way leads from to `k`.
        for &j in ways.into(k) {
            let j = usize::from(j);
            if j >= n || done[j] {
                continue;
            }
            let via = d.saturating_add(length(ways.at[j], ways.at[k]));
            if via < dist[j] {
                dist[j] = via;
            }
        }
    }
}

/// What [`fill`] gives for `goal`, for the tests.
#[cfg(test)]
pub fn filled(ways: &Ways, goal: usize) -> [u16; MOST] {
    let mut d = [FAR; MOST];
    fill(ways, goal, &mut d);
    d
}

/// What [`fill_slowly`] gives for `goal`.
#[cfg(test)]
pub fn filled_slowly(ways: &Ways, goal: usize) -> [u16; MOST] {
    let mut d = [FAR; MOST];
    fill_slowly(ways, goal, &mut d);
    d
}
