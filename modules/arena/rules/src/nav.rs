//! The way to the places worth going to, for the bots.
//!
//! The floor is cut into squares a metre wide. A square is open when a
//! figure can stand in its middle. For every spot of the map (a place
//! worth going to, `Map::spots`) the number of squares to it is worked out
//! once, when a match begins, so a bot finds the next square on its way
//! by looking at its neighbours.

use crate::geo::{Ground, FIGURE, M, P};
use crate::maps::Map;

/// The most squares a floor has: 64 by 64.
pub const CELLS: usize = 64 * 64;
/// The most spots, turned ones included.
pub const SPOTS: usize = 12;
/// No way there.
pub const FAR: u16 = u16::MAX;
/// What a square that has no way to a spot holds: the squares are kept
/// one more than they are, so that a new room is all zeros.
const NONE: u16 = 0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Nav {
    pub w: u16,
    pub h: u16,
    hx: i32,
    hy: i32,
    open: [bool; CELLS],
    /// For each spot, one more than the squares to it from every square,
    /// once it is worked out: the first time a bot heads there.
    dist: [[u16; CELLS]; SPOTS],
    built: [bool; SPOTS],
    starts: [u16; SPOTS],
    spots: u8,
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
            open: [false; CELLS],
            dist: [[NONE; CELLS]; SPOTS],
            built: [false; SPOTS],
            starts: [u16::MAX; SPOTS],
            spots: 0,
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

    pub fn open(&self, c: usize) -> bool {
        self.open[c]
    }

    /// Work out the squares and the ways for a map.
    pub fn build(&mut self, map: &Map) {
        let ground: Ground<'_> = map.ground();
        self.hx = map.hx;
        self.hy = map.hy;
        self.w = ((2 * map.hx / M) as u16).min(64);
        self.h = ((2 * map.hy / M) as u16).min(64);
        let n = usize::from(self.w) * usize::from(self.h);
        // Every middle is on the floor, half a metre from its edge; a
        // square is shut by each solid that stops a figure and holds its
        // middle strictly inside, grown by a figure's half-width: the
        // squares `ground.free` says are not, found box by box.
        for c in 0..CELLS {
            self.open[c] = c < n;
        }
        let (w, h) = (i64::from(self.w), i64::from(self.h));
        let m = i64::from(M);
        // The squares `k` whose middle `edge + k·M + M/2` lies strictly
        // between `lo` and `hi`.
        let range = |edge: i64, lo: i64, hi: i64, n: i64| -> (i64, i64) {
            let first = (lo - edge - m / 2).div_euclid(m) + 1;
            let last = (hi - edge - m / 2 - 1).div_euclid(m);
            (first.max(0), last.min(n - 1))
        };
        let f = i64::from(FIGURE);
        for s in ground.all().filter(|s| s.blocks()) {
            let (x0, x1) = range(
                -i64::from(self.hx),
                i64::from(s.x0) - f,
                i64::from(s.x1) + f,
                w,
            );
            let (y0, y1) = range(
                -i64::from(self.hy),
                i64::from(s.y0) - f,
                i64::from(s.y1) + f,
                h,
            );
            for y in y0..=y1 {
                for x in x0..=x1 {
                    self.open[(y * w + x) as usize] = false;
                }
            }
        }
        self.spots = map.spot_count().min(SPOTS) as u8;
        for k in 0..SPOTS {
            self.built[k] = false;
            self.starts[k] = u16::MAX;
        }
        for k in 0..usize::from(self.spots) {
            if let Some(c) = self.nearest_open(map.spot(k)) {
                self.starts[k] = c as u16;
            }
        }
    }

    /// Work out the way to spot `k`, if it is not worked out yet.
    fn fill(&mut self, k: usize) {
        if self.built[k] {
            return;
        }
        self.built[k] = true;
        let field = &mut self.dist[k];
        field.fill(NONE);
        let start = self.starts[k];
        if start == u16::MAX {
            return;
        }
        let (w, h) = (usize::from(self.w), usize::from(self.h));
        let open = &self.open;
        let mut queue = [0u16; CELLS];
        let (mut head, mut tail) = (0, 0);
        field[usize::from(start)] = 1;
        queue[tail] = start;
        tail += 1;
        while head < tail {
            let c = usize::from(queue[head]);
            head += 1;
            let next = field[c] + 1;
            let (x, y) = (c % w, c / w);
            let (l, r, d, u) = (x > 0, x + 1 < w, y > 0, y + 1 < h);
            let (ol, or, od, ou) = (
                l && open[c - 1],
                r && open[c + 1],
                d && open[c - w],
                u && open[c + w],
            );
            let mut visit = |nb: usize, ok: bool| {
                if ok && field[nb] == NONE {
                    field[nb] = next;
                    queue[tail] = nb as u16;
                    tail += 1;
                }
            };
            visit(c.wrapping_sub(1), ol);
            visit(c + 1, or);
            visit(c.wrapping_sub(w), od);
            visit(c + w, ou);
            visit(c.wrapping_sub(w + 1), ol && od && open[c - w - 1]);
            visit(
                c.wrapping_sub(w).wrapping_add(1),
                or && od && open[c - w + 1],
            );
            visit((c + w).wrapping_sub(1), ol && ou && open[c + w - 1]);
            visit(c + w + 1, or && ou && open[c + w + 1]);
        }
    }

    /// The open neighbours of a square: four straight, and four on the
    /// slant where both straight ones beside it are open.
    fn around(w: u16, h: u16, open: &[bool; CELLS], c: usize) -> [Option<usize>; 8] {
        let (w, h) = (i32::from(w), i32::from(h));
        let (x, y) = ((c as i32) % w, (c as i32) / w);
        let at = |dx: i32, dy: i32| -> Option<usize> {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                return None;
            }
            let k = (ny * w + nx) as usize;
            open[k].then_some(k)
        };
        let mut out = [None; 8];
        let straight = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        for (k, (dx, dy)) in straight.into_iter().enumerate() {
            out[k] = at(dx, dy);
        }
        let slant = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
        for (k, (dx, dy)) in slant.into_iter().enumerate() {
            if at(dx, 0).is_some() && at(0, dy).is_some() {
                out[4 + k] = at(dx, dy);
            }
        }
        out
    }

    /// The open square nearest to a point, looking a few squares around.
    pub fn nearest_open(&self, p: P) -> Option<usize> {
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

    /// Where to head from `p` on the way to spot `k`: the middle of the
    /// square `ahead` squares further down the way, or the spot itself
    /// when it is nearer. `None` when there is no way.
    pub fn toward(&mut self, p: P, k: usize, ahead: usize) -> Option<P> {
        if k >= usize::from(self.spots) {
            return None;
        }
        self.fill(k);
        let field = &self.dist[k];
        let mut c = self.nearest_open(p)?;
        if field[c] == NONE {
            return None;
        }
        for _ in 0..ahead {
            if field[c] == 1 {
                break;
            }
            let mut best = c;
            for nb in Self::around(self.w, self.h, &self.open, c)
                .into_iter()
                .flatten()
            {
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
