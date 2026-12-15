//! The way to the places worth going to, for the bots.
//!
//! How high a figure stands is worked out on a lattice of half metres:
//! at each point, the top of what is piled under a figure there, and how
//! much room there is over its head. The
//! floor is cut into squares a metre wide, and from a square a figure can
//! walk to the next when no half metre of the way rises more than a step:
//! a stair is a way, a crate is not, and down goes anywhere. For every
//! spot of the map (a place worth going to, `Map::spots`) the number of
//! squares to it is worked out the first time a bot heads there, so a bot
//! finds the next square on its way by looking at its neighbours.

use crate::geo::{FIGURE, M, P, STAND, STEP};

// The lattice is half a metre: only its outermost points are nearer the
// floor's edge than half a figure.
const _: () = assert!(FIGURE < M / 2);
use crate::maps::Map;

/// The most squares a floor has: 96 by 80, or as many otherwise laid.
pub const CELLS: usize = 96 * 80;
/// The most squares along a side of a floor.
pub const SQUARES: usize = 96;
/// The most spots, turned ones included.
pub const SPOTS: usize = 14;
/// No way there.
pub const FAR: u16 = u16::MAX;
/// The field for a point that is no spot ([`Nav::toward_point`]).
const POINT: usize = SPOTS;
/// What a square that has no way to a spot holds: the squares are kept
/// one more than they are, so that a new room is all zeros.
const NONE: u16 = 0;

/// The lattice: a point at each corner and each middle of every square
/// and of every edge, `2·w + 1` by `2·h + 1` for `w` by `h` squares.
const POINTS: usize = 4 * CELLS + 4 * SQUARES + 1;
/// The most solids of a map it looks at.
const SOLIDS: usize = 512;
/// A height on the lattice is in units of this many: a fortieth of a
/// metre, which every height of the maps of the two teams is made of
/// (twentieths, and a ramp's steps half a twentieth off them), up to six
/// metres and a third: what is higher than that is a wall to the bots
/// as it is.
const FINE: i32 = M / 40;
/// No figure stands there: off the floor; or nothing over its head.
const OFF: u8 = u8::MAX;

/// The eight ways out of a square, the four straight ones first; way `k`
/// and way `BACK[k]` are each other's opposite.
const WAYS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];
const BACK: [usize; 8] = [1, 0, 3, 2, 7, 6, 5, 4];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nav {
    pub w: u16,
    pub h: u16,
    hx: i32,
    hy: i32,
    /// How high a figure stands at each point of the lattice, and how
    /// high over that the lowest of what it stands under begins ([`OFF`]
    /// for nothing); a row of the lattice is `side` points.
    level: [u8; POINTS],
    ceiling: [u8; POINTS],
    side: usize,
    /// For each square, the ways a figure can walk out of it: bit `k` for
    /// way `k`; and the ways by which one can walk into it: bit `k` for
    /// the square next to it by way `k`.
    ways: [u8; CELLS],
    from: [u8; CELLS],
    /// The squares a figure can walk to from where the teams begin.
    open: [bool; CELLS],
    /// For each spot, one more than the squares to it from every square,
    /// once it is worked out: the first time a bot heads there.
    /// The last of them, [`POINT`], is for one point that is no spot:
    /// the flag (Arena 26), worked out afresh when its square changes;
    /// `point` is that square, or none.
    dist: [[u16; CELLS]; SPOTS + 1],
    point: u16,
    built: [bool; SPOTS],
    starts: [u16; SPOTS],
    spots: u8,
    /// Where the teams begin and the spots, kept for [`Nav::ready`], and
    /// whether that is done.
    spawns: [P; 10],
    places: [P; SPOTS],
    ready: bool,
    /// The map it is worked out for ([`Nav::build_for`]), or none.
    map: u8,
}

impl Default for Nav {
    fn default() -> Self {
        Self::new()
    }
}

impl Nav {
    pub const fn new() -> Nav {
        Nav {
            w: 0,
            h: 0,
            hx: 0,
            hy: 0,
            level: [0; POINTS],
            ceiling: [0; POINTS],
            side: 1,
            ways: [0; CELLS],
            from: [0; CELLS],
            open: [false; CELLS],
            dist: [[NONE; CELLS]; SPOTS + 1],
            point: u16::MAX,
            built: [false; SPOTS],
            starts: [u16::MAX; SPOTS],
            spots: 0,
            spawns: [(0, 0); 10],
            places: [(0, 0); SPOTS],
            ready: false,
            map: u8::MAX,
        }
    }

    /// The square a point is in, if it is on the floor.
    pub fn cell(&self, p: P) -> Option<usize> {
        let x = (i64::from(p.0) + i64::from(self.hx)).div_euclid(i64::from(M));
        let y = (i64::from(p.1) + i64::from(self.hy)).div_euclid(i64::from(M));
        if x < 0 || y < 0 || x >= i64::from(self.w) || y >= i64::from(self.h) {
            return None;
        }
        Some((y * i64::from(self.w) + x) as usize)
    }

    /// The middle of a square.
    pub fn middle(&self, c: usize) -> P {
        let (x, y) = (
            (c % usize::from(self.w)) as i32,
            (c / usize::from(self.w)) as i32,
        );
        (-self.hx + x * M + M / 2, -self.hy + y * M + M / 2)
    }

    pub fn open(&mut self, c: usize) -> bool {
        self.ready();
        self.open[c]
    }

    /// How high a figure stands in the middle of a square, in units.
    pub fn height(&self, c: usize) -> i32 {
        let (x, y) = (c % usize::from(self.w), c / usize::from(self.w));
        i32::from(self.level[(2 * y + 1) * self.side + 2 * x + 1]) * FINE
    }

    /// Whether a figure can walk out of square `c` by way `k`.
    pub fn way(&self, c: usize, k: usize) -> bool {
        self.ways[c] & (1 << k) != 0
    }

    /// The square next to `c` by way `k`: only asked where there is one.
    fn next(&self, c: usize, k: usize) -> usize {
        (c as i32 + WAYS[k].1 * i32::from(self.w) + WAYS[k].0) as usize
    }

    /// [`Nav::build`] for map number `k`, unless it is worked out for it
    /// already: a map's ways are the same from one match to the next.
    pub fn build_for(&mut self, k: u8, map: &Map) {
        if self.map != k {
            self.build(map);
            self.map = k;
        }
    }

    /// Work out the heights and the ways for a map. What is worked out
    /// from them is left for the first time it is asked for
    /// ([`Nav::ready`]): a match begins in one call, and the bots first
    /// ask seconds later.
    pub fn build(&mut self, map: &Map) {
        self.map = u8::MAX;
        self.point = u16::MAX;
        self.hx = map.hx;
        self.hy = map.hy;
        let w = ((2 * map.hx / M) as usize).min(SQUARES);
        let h = ((2 * map.hy / M) as usize)
            .min(SQUARES)
            .min(CELLS / w.max(1));
        (self.w, self.h) = (w as u16, h as u16);
        let side = 2 * w + 1;
        self.side = side;
        let half = i64::from(M / 2);
        let (hx, hy) = (i64::from(map.hx), i64::from(map.hy));
        // The floor, where a figure's middle may be: all of the lattice
        // but its outermost points, which are nearer the edge than half
        // a figure.
        for j in 0..=2 * h {
            let row = &mut self.level[j * side..(j + 1) * side];
            row.fill(if j == 0 || j == 2 * h { OFF } else { 0 });
            row[0] = OFF;
            row[2 * w] = OFF;
        }
        self.ceiling[..(2 * h + 1) * side].fill(OFF);
        // The solids from the lowest bottom up, so that what is piled on
        // a thing is laid on it: those that stand on the floor as they
        // come, then the others in the order of their bottoms.
        let n = map.solids.len().min(SOLIDS);
        let mut order = [0u16; SOLIDS];
        let mut m = 0;
        for k in 0..n {
            if map.solids[k].z0 == 0 {
                order[m] = k as u16;
                m += 1;
            }
        }
        let floor = m;
        for k in 0..n {
            if map.solids[k].z0 != 0 {
                let mut j = m;
                while j > floor && map.solids[usize::from(order[j - 1])].z0 > map.solids[k].z0 {
                    order[j] = order[j - 1];
                    j -= 1;
                }
                order[j] = k as u16;
                m += 1;
            }
        }
        let (step, stand) = (STEP / FINE, STAND / FINE);
        let f = i64::from(FIGURE);
        // The points `k` of the lattice strictly between `lo` and `hi`.
        let range = |edge: i64, lo: i64, hi: i64, most: i64| -> (i64, i64) {
            let first = (lo - edge).div_euclid(half) + 1;
            let last = (hi - edge - 1).div_euclid(half);
            (first.max(0), last.min(most))
        };
        for &k in &order[..n] {
            let s = &map.solids[usize::from(k)];
            // The ways are the map's as a round begins: a door and a wall
            // of plaster stand, and no barricade is built. A bot whose way
            // a barricade comes across breaks it (Arena 22).
            if s.look == crate::maps::look::BARRICADE {
                continue;
            }
            // What is higher than the lattice's highest point and a figure
            // on it is nothing to any way: the factory's roof, beams and
            // lamps (granskning 0106, fynd 1: they made the lattice half as
            // dear again to lay).
            if s.z0 >= i32::from(OFF - 1) * FINE + STAND {
                continue;
            }
            let (z0, z1) = (s.z0 / FINE, s.z1 / FINE);
            let (i0, i1) = range(-hx, i64::from(s.x0) - f, i64::from(s.x1) + f, 2 * w as i64);
            let (j0, j1) = range(-hy, i64::from(s.y0) - f, i64::from(s.y1) + f, 2 * h as i64);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let point = j as usize * side + i as usize;
                    let at = &mut self.level[point];
                    let l = i32::from(*at);
                    if *at == OFF || z1 <= l {
                        continue;
                    }
                    // A step, or in the way: a figure stands on it if
                    // anywhere. Over its head: it stands under it, and
                    // the first such, the lowest, is what it stands
                    // under (nothing after it is laid on what is under
                    // the figure: it begins higher still).
                    if z1 <= l + step || z0 < l + stand {
                        *at = z1.min(i32::from(OFF) - 1) as u8;
                    } else {
                        let c = &mut self.ceiling[point];
                        *c = (*c).min((z0 - l).min(i32::from(OFF) - 1) as u8);
                    }
                }
            }
        }
        // The ways: no half metre of one rises more than a step, and
        // none goes from where a figure stands under something it would
        // walk into at that height: from a bridge, it walks onto it and
        // does not drop to the floor under it.
        let (level, ceiling) = (&self.level, &self.ceiling);
        let rise = |a: usize, b: usize| -> bool {
            let (la, lb) = (i32::from(level[a]), i32::from(level[b]));
            level[a] != OFF
                && level[b] != OFF
                && lb - la <= step
                && (ceiling[b] == OFF || lb + i32::from(ceiling[b]) >= la.max(lb) + stand)
        };
        for c in 0..w * h {
            self.ways[c] = 0;
        }
        for y in 0..h {
            for x in 0..w {
                let mid = (2 * y + 1) * side + 2 * x + 1;
                let mut ways = 0u8;
                for (k, (dx, dy)) in WAYS.into_iter().enumerate() {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let one = (mid as i32 + dy * side as i32 + dx) as usize;
                    let two = (mid as i32 + 2 * (dy * side as i32 + dx)) as usize;
                    if rise(mid, one) && rise(one, two) {
                        ways |= 1 << k;
                    }
                }
                // On the slant only where both straight ways beside it go.
                for (k, (dx, dy)) in WAYS.into_iter().enumerate().skip(4) {
                    let sx = if dx > 0 { 0 } else { 1 };
                    let sy = if dy > 0 { 2 } else { 3 };
                    if ways & (1 << sx) == 0 || ways & (1 << sy) == 0 {
                        ways &= !(1 << k);
                    }
                }
                self.ways[y * w + x] = ways;
            }
        }
        self.spots = map.spot_count().min(SPOTS) as u8;
        for team in 0..2u8 {
            for k in 0..5 {
                self.spawns[usize::from(team) * 5 + k] = map.spawn(team, k);
            }
        }
        for k in 0..SPOTS {
            self.built[k] = false;
            self.starts[k] = u16::MAX;
            self.places[k] = map.spot(k);
        }
        self.ready = false;
    }

    /// Work out, once for a map, who can walk into each square, the
    /// squares the teams can walk to from where they begin, and the
    /// square of each spot.
    fn ready(&mut self) {
        if self.ready {
            return;
        }
        self.ready = true;
        let (w, h) = (usize::from(self.w), usize::from(self.h));
        for c in 0..w * h {
            self.from[c] = 0;
            self.open[c] = false;
        }
        for c in 0..w * h {
            for (k, back) in BACK.iter().enumerate() {
                if self.ways[c] & (1 << k) != 0 {
                    let nb = self.next(c, k);
                    self.from[nb] |= 1 << back;
                }
            }
        }
        let mut queue = [0u16; CELLS];
        let (mut head, mut tail) = (0, 0);
        for k in 0..10 {
            if let Some(c) = self.cell(self.spawns[k]) {
                if !self.open[c] {
                    self.open[c] = true;
                    queue[tail] = c as u16;
                    tail += 1;
                }
            }
        }
        while head < tail {
            let c = usize::from(queue[head]);
            head += 1;
            for k in 0..8 {
                if !self.way(c, k) {
                    continue;
                }
                let nb = self.next(c, k);
                if !self.open[nb] {
                    self.open[nb] = true;
                    queue[tail] = nb as u16;
                    tail += 1;
                }
            }
        }
        for k in 0..usize::from(self.spots) {
            if let Some(c) = self.nearest_open(self.places[k]) {
                self.starts[k] = c as u16;
            }
        }
    }

    /// Work out the way to spot `k`, if it is not worked out yet: from
    /// the spot outwards, to every square a figure can walk from.
    fn fill(&mut self, k: usize) {
        if self.built[k] {
            return;
        }
        self.ready();
        self.built[k] = true;
        self.flood(k, self.starts[k]);
    }

    /// The squares to square `start` from every square, in field `k` (a
    /// spot's, or [`POINT`]'s).
    fn flood(&mut self, k: usize, start: u16) {
        let cells = usize::from(self.w) * usize::from(self.h);
        let w = i32::from(self.w);
        let offs: [i32; 8] = core::array::from_fn(|way| WAYS[way].1 * w + WAYS[way].0);
        let from = &self.from;
        let field = &mut self.dist[k];
        field[..cells].fill(NONE);
        if start == u16::MAX {
            return;
        }
        let mut queue = [0u16; CELLS];
        let (mut head, mut tail) = (0, 0);
        field[usize::from(start)] = 1;
        queue[tail] = start;
        tail += 1;
        while head < tail {
            let c = usize::from(queue[head]);
            head += 1;
            let next = field[c] + 1;
            // Those who can walk here: each bit of `from` is one.
            let mut left = from[c];
            while left != 0 {
                let way = left.trailing_zeros() as usize;
                left &= left - 1;
                let nb = (c as i32 + offs[way]) as usize;
                if field[nb] == NONE {
                    field[nb] = next;
                    queue[tail] = nb as u16;
                    tail += 1;
                }
            }
        }
    }

    /// The open square nearest to a point, looking a few squares around;
    /// asked once the map is ready.
    fn nearest_open(&self, p: P) -> Option<usize> {
        let c = self.cell(p)?;
        if self.open[c] {
            return Some(c);
        }
        let (w, h) = (i32::from(self.w), i32::from(self.h));
        let (x, y) = ((c as i32) % w, (c as i32) / w);
        for r in 1..4 {
            for dy in -r..=r {
                for dx in -r..=r {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= w || ny >= h {
                        continue;
                    }
                    let k = (ny * w + nx) as usize;
                    if self.open[k] {
                        return Some(k);
                    }
                }
            }
        }
        None
    }

    /// The squares from `p` to spot `k`, or [`FAR`].
    pub fn distance(&mut self, p: P, k: usize) -> u16 {
        if k < usize::from(self.spots) {
            self.fill(k);
        }
        match (self.nearest_open(p), k < usize::from(self.spots)) {
            (Some(c), true) if self.dist[k][c] != NONE => self.dist[k][c] - 1,
            _ => FAR,
        }
    }

    /// Whether square `c` is open all around, with every square about it
    /// at its own height.
    fn level_ground(&self, c: usize) -> bool {
        self.ways[c] == 0xFF && (0..8).all(|way| self.height(self.next(c, way)) == self.height(c))
    }

    /// Where to head from `p` on the way to spot `k`: the middle of the
    /// next square of the way, or over open ground of one up to `ahead`
    /// squares further down it. `None` when there is no way.
    pub fn toward(&mut self, p: P, k: usize, ahead: usize) -> Option<P> {
        if k >= usize::from(self.spots) {
            return None;
        }
        self.fill(k);
        self.walk(k, p, ahead)
    }

    /// The same on the way to point `goal`, which need be no spot (Arena
    /// 26: a bot after the flag wherever it lies; granskning 0103, fynd
    /// 2): its square's field is worked out when it is not the last one's.
    pub fn toward_point(&mut self, p: P, goal: P, ahead: usize) -> Option<P> {
        self.ready();
        let c = self.nearest_open(goal)? as u16;
        if self.point != c {
            self.point = c;
            self.flood(POINT, c);
        }
        let from = self.beside(POINT, p)?;
        self.walk_from(POINT, from, ahead)
    }

    /// The square one at `p` walks on by field `k`: the one it is in,
    /// when the teams walk there and it has a way; else the nearest such
    /// by its middle. By the face of a low wall a figure stands in a
    /// square whose middle is on the wall's top (the lattice keeps a
    /// figure off a wall by its width): the way from there went over the
    /// wall, and the bot after the flag walked into it (granskning 0103,
    /// fynd 4, by Gården's low wall in the middle).
    fn beside(&self, k: usize, p: P) -> Option<usize> {
        let field = &self.dist[k];
        let c = self.cell(p)?;
        if self.open[c] && field[c] != NONE {
            return Some(c);
        }
        let (w, h) = (i32::from(self.w), i32::from(self.h));
        let (x, y) = ((c as i32) % w, (c as i32) / w);
        let mut best: Option<(i64, usize)> = None;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let n = (ny * w + nx) as usize;
                if !self.open[n] || field[n] == NONE {
                    continue;
                }
                let m = self.middle(n);
                let d = (i64::from(m.0) - i64::from(p.0)).pow(2)
                    + (i64::from(m.1) - i64::from(p.1)).pow(2);
                if best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, n));
                }
            }
        }
        match best {
            Some((_, n)) => Some(n),
            None => self.nearest_open(p),
        }
    }

    /// Where to head from `p` by field `k`.
    fn walk(&self, k: usize, p: P, ahead: usize) -> Option<P> {
        let field = &self.dist[k];
        // The square it is in, when there is a way from it; else the
        // nearest the teams can walk to.
        let c = match self.cell(p) {
            Some(c) if field[c] != NONE => c,
            _ => self.nearest_open(p)?,
        };
        self.walk_from(k, c, ahead)
    }

    /// Where to head from square `c` by field `k`.
    fn walk_from(&self, k: usize, mut c: usize, ahead: usize) -> Option<P> {
        let field = &self.dist[k];
        if field[c] == NONE {
            return None;
        }
        let start = c;
        for k in 0..ahead {
            if field[c] == 1 {
                break;
            }
            // Further than the next square only over open, level ground:
            // where something stands beside the way, or the way goes up
            // or down a step, a straight line to a square further on may
            // not be a way at all (it cuts the corner of a stair).
            if k > 0 && !(self.level_ground(c) && self.level_ground(start)) {
                break;
            }
            let mut best = c;
            for way in 0..8 {
                if !self.way(c, way) {
                    continue;
                }
                let nb = self.next(c, way);
                if field[nb] != NONE && field[nb] < field[best] {
                    best = nb;
                }
            }
            if best == c {
                break;
            }
            c = best;
        }
        Some(self.middle(c))
    }

    pub fn spots(&self) -> usize {
        usize::from(self.spots)
    }
}
