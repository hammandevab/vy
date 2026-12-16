//! The ring of the game where the last one standing wins
//! ([`crate::mode::LAST`]): it covers the whole map when the game begins,
//! and in [`PHASES`] steps it waits a while and then closes in, each time
//! about a new middle inside the ring it closes from, to a smaller ring.
//! Every [`BEAT`] it harms each figure outside it, the more the further
//! the game has gone, through any armour; the last ring is none at all,
//! so a game always ends.
//!
//! The whole plan is made when the game begins, from the room's chance:
//! where each ring will be and when. A page works out the ring at any
//! moment from the plan as the room does.

use crate::geo::{self, M, P};

/// The steps of the ring.
pub const PHASES: usize = 5;
/// For each step: how long the ring stands before it closes, and how long
/// it takes to close, in ms.
pub const WAIT: [i64; PHASES] = [60_000, 40_000, 30_000, 25_000, 20_000];
pub const CLOSE: [i64; PHASES] = [40_000, 30_000, 25_000, 22_000, 20_000];
/// The radius of the ring when the game begins and after each step.
pub const RADIUS: [i32; PHASES + 1] = [105 * M, 55 * M, 30 * M, 15 * M, 6 * M, 0];
/// The harm a figure outside the ring takes each beat, while the ring
/// stands or closes in step `k`, and after the last.
pub const HARM: [u8; PHASES + 1] = [1, 2, 4, 7, 10, 15];
/// How often the ring harms those outside it.
pub const BEAT: i64 = 1_000;

/// The plan of a game's ring: when the game began, and the middle of the
/// ring then and after each step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Storm {
    pub t0: i64,
    pub c: [P; PHASES + 1],
}

/// What the ring is doing at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    /// It stands in step `k` until the time given.
    Stands(usize, i64),
    /// It closes in step `k` until the time given.
    Closes(usize, i64),
    /// The last step is over: no ring is left.
    Gone,
}

impl Storm {
    pub const NONE: Storm = Storm {
        t0: 0,
        c: [(0, 0); PHASES + 1],
    };

    /// A plan for a floor `2·half` square, from `chance`, for a game that
    /// begins at `t0`: each middle is a point of the ring before it that
    /// leaves the next ring inside it, and on the floor as far as it can.
    pub fn plan(t0: i64, half: i32, chance: u64) -> Storm {
        let mut c = [(0, 0); PHASES + 1];
        let mut z = chance;
        for k in 0..PHASES {
            let room = i64::from(RADIUS[k] - RADIUS[k + 1]);
            // Two numbers from the chance, each from −room to +room, until
            // the point is in the circle (at most a few times).
            let mut p = c[k];
            for _ in 0..16 {
                z = crate::mix(z);
                let dx = (z & 0xFFFF) as i64 * 2 * room / 0xFFFF - room;
                let dy = (z >> 16 & 0xFFFF) as i64 * 2 * room / 0xFFFF - room;
                if dx * dx + dy * dy > room * room {
                    continue;
                }
                let edge = i64::from(half - RADIUS[k + 1]).max(0);
                let x = (i64::from(c[k].0) + dx).clamp(-edge, edge);
                let y = (i64::from(c[k].1) + dy).clamp(-edge, edge);
                p = (x as i32, y as i32);
                break;
            }
            c[k + 1] = p;
        }
        Storm { t0, c }
    }

    /// The plan with its last ring where there is room to stand
    /// (granskning 0108, fynd 4): where no point of the ring before the
    /// last, a metre apart, is one that `stands` says a figure stands on,
    /// its middle and the last go to the one of `places` nearest to it
    /// that leaves the ring inside the one before it; where none does,
    /// the ring before it goes there too, as near as leaves that inside
    /// the one before it. On a map with room everywhere, as Staden, it is
    /// the plan unchanged.
    pub fn with_room(
        mut self,
        stands: impl Fn(P) -> bool,
        places: impl Iterator<Item = P> + Clone,
    ) -> Storm {
        let k = PHASES - 1;
        let (c, r) = (self.c[k], RADIUS[k] / M);
        let room = (-r..=r).any(|i| {
            (-r..=r).any(|j| i * i + j * j <= r * r && stands((c.0 + i * M, c.1 + j * M)))
        });
        if room {
            return self;
        }
        // The place nearest to the middle of ring `k` of those that leave
        // ring `j` about them inside the ring before it.
        let nearest = |j: usize| {
            let reach = i64::from(RADIUS[j - 1] - RADIUS[j]).pow(2);
            let before = self.c[j - 1];
            places
                .clone()
                .filter(|&q| geo::dist2(q, before) <= reach)
                .min_by_key(|&q| geo::dist2(q, c))
        };
        if let Some(q) = nearest(k) {
            self.c[k] = q;
            self.c[k + 1] = q;
        } else if let Some(q) = nearest(k - 1) {
            self.c[k - 1] = q;
            self.c[k] = q;
            self.c[k + 1] = q;
        }
        self
    }

    /// What the ring does at `t`.
    pub fn doing(&self, t: i64) -> Doing {
        let mut at = self.t0;
        for k in 0..PHASES {
            at += WAIT[k];
            if t < at {
                return Doing::Stands(k, at);
            }
            at += CLOSE[k];
            if t < at {
                return Doing::Closes(k, at);
            }
        }
        Doing::Gone
    }

    /// The middle and the radius of the ring at `t`.
    pub fn ring(&self, t: i64) -> (P, i32) {
        match self.doing(t) {
            Doing::Stands(k, _) => (self.c[k], RADIUS[k]),
            Doing::Closes(k, end) => {
                let (a, b) = (end - CLOSE[k], end);
                let part = |from: i64, to: i64| from + (to - from) * (t - a) / (b - a);
                let c = (
                    part(i64::from(self.c[k].0), i64::from(self.c[k + 1].0)) as i32,
                    part(i64::from(self.c[k].1), i64::from(self.c[k + 1].1)) as i32,
                );
                let r = part(i64::from(RADIUS[k]), i64::from(RADIUS[k + 1])) as i32;
                (c, r)
            }
            Doing::Gone => (self.c[PHASES], RADIUS[PHASES]),
        }
    }

    /// The ring the step now under way closes to: the middle and the
    /// radius it will have when it next stands still.
    pub fn next(&self, t: i64) -> (P, i32) {
        match self.doing(t) {
            Doing::Stands(k, _) | Doing::Closes(k, _) => (self.c[k + 1], RADIUS[k + 1]),
            Doing::Gone => (self.c[PHASES], RADIUS[PHASES]),
        }
    }

    /// Whether `p` is outside the ring at `t`.
    pub fn outside(&self, t: i64, p: P) -> bool {
        let (c, r) = self.ring(t);
        geo::dist2(p, c) > i64::from(r).pow(2)
    }

    /// The harm a beat at `t` does to a figure outside the ring.
    pub fn harm(&self, t: i64) -> u8 {
        match self.doing(t) {
            Doing::Stands(k, _) | Doing::Closes(k, _) => HARM[k],
            Doing::Gone => HARM[PHASES],
        }
    }
}
