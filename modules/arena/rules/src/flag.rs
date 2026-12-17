//! The game of the flag (Arena 26, [`crate::mode::FLAG`]): one against
//! one on a small map. The flag stands in the middle; the one who comes
//! to it takes it, and the one who brings it to its own start, where it
//! buys, wins the round. One put out lets the flag fall where it fell,
//! and comes back at its start [`RESPAWN`] after, with what it had when
//! the round's play began; a flag left lying goes back to the middle
//! [`RETURNS`] after. Four rounds of seven win the match (the owner, 14
//! December).
//!
//! The flag is looked at in beats ([`BEAT`]), as the mines are; the ones
//! put out come back at their own moments (`Figure::back_at`).

use crate::geo::M;
use crate::weapons::{self, Slot, NONE};
use crate::{faction, hap, mode, Phase, State, NOBODY, SLOTS};

const NEVER: i64 = i64::MAX;

/// The places of each team: one player against one.
pub const PLACES: usize = 1;
/// Rounds won that win the match: four of seven; and the most rounds a
/// match has.
pub const WIN: u8 = 4;
pub const ROUNDS: u8 = 7;
/// How long the play of a round lasts; nobody wins one in which nobody
/// brought the flag home.
pub const ROUND_TIME: i64 = 180_000;
/// One put out comes back this long after.
pub const RESPAWN: i64 = 3_000;
/// The flag is taken by one standing within this of it along the floor,
/// and less than [`REACH_UP`] above or below it.
pub const REACH: i32 = M;
pub const REACH_UP: i32 = 2 * M;
/// Left lying away from the middle this long, the flag goes back there.
pub const RETURNS: i64 = 15_000;
/// The flag is looked at this often in a round's play.
pub const BEAT: i64 = 100;
/// A bot further than this from one of the other team who carries the
/// flag goes to that one's start to meet it there, rather than after it.
pub const MEET: i32 = 15 * M;

/// What happened to the flag, as said in a happening of
/// [`hap::FLAG`]: `a` the one it happened by, `b` which.
pub mod what {
    pub const TAKEN: u8 = 0;
    pub const DROPPED: u8 = 1;
    pub const RETURNED: u8 = 2;
    pub const BROUGHT: u8 = 3;
}

/// The flag: where it stands or lies, on the floor; who carries it, or
/// [`NOBODY`]; and since when it lies away from the middle, never when
/// it stands there or is carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flag {
    pub p: (i32, i32, i32),
    pub by: u8,
    pub since: i64,
}

impl Flag {
    pub const NONE: Flag = Flag {
        p: (0, 0, 0),
        by: NOBODY,
        since: NEVER,
    };

    /// Whether it stands in the middle, where a round begins with it.
    pub fn home(&self) -> bool {
        self.by == NOBODY && self.since == NEVER
    }
}

impl State {
    /// Whether the room plays the game of the flag.
    pub fn flag_game(&self) -> bool {
        self.setup.mode == mode::FLAG
    }

    /// The places of each team in the game played.
    pub fn places(&self) -> usize {
        if self.flag_game() {
            PLACES
        } else {
            crate::TEAM
        }
    }

    /// Where the flag stands when a round begins: the middle of the map's
    /// first zone, on what is there.
    pub fn flag_home(&self) -> (i32, i32, i32) {
        let p = self.the_map().zones[0];
        (p.0, p.1, self.ground().stand(p, 0).z)
    }

    /// A round begins: the flag in the middle, nobody to come back.
    pub(crate) fn flag_round(&mut self) {
        self.flag = Flag {
            p: self.flag_home(),
            ..Flag::NONE
        };
        self.flag_at = NEVER;
        for f in self.fig.iter_mut() {
            f.back_at = NEVER;
        }
    }

    /// The play of a round begins: the flag is looked at.
    pub(crate) fn flag_play(&mut self) {
        self.flag_at = self.t + BEAT;
    }

    /// Figure `j` is put out: the flag it carries falls where it stood,
    /// and it comes back a while after.
    pub(crate) fn flag_out(&mut self, j: usize) {
        if !self.flag_game() || self.phase != Phase::Play {
            return;
        }
        let now = self.t;
        self.flag_falls(j);
        self.fig[j].back_at = now + RESPAWN;
    }

    /// The flag figure `j` carries, if it does, falls to what is under it
    /// where it is, and the room says so: when it is put out, and when it
    /// leaves or its place is taken (granskning 0103, fynd 3).
    pub(crate) fn flag_falls(&mut self, j: usize) {
        if usize::from(self.flag.by) != j {
            return;
        }
        let now = self.t;
        let b = self.fig[j].body(now);
        let feet = self.ground().stand(b.p, b.z).z;
        self.flag = Flag {
            p: (b.p.0, b.p.1, feet),
            by: NOBODY,
            since: now,
        };
        self.happened(hap::FLAG, j as u8, what::DROPPED, 0, self.flag.p);
    }

    /// One who comes in during a round's play in the game of the flag
    /// (a person in a bot's place, a bot in the place of one who left) is
    /// at its start at once, as one put out comes back (granskning 0103,
    /// fynd 1).
    pub(crate) fn flag_comes_in(&mut self, i: usize) {
        if self.flag_game() && self.phase == Phase::Play && !self.fig[i].alive {
            self.fig[i].back_at = self.t;
        }
    }

    /// Whether the match of the flag is over after this round: one has
    /// four, or seven rounds are played, and then the one with more won
    /// it, or nobody (granskning 0103, fynd 7, the builder's decision:
    /// rounds whose time ran out are nobody's, and a match did not end).
    pub(crate) fn flag_match_over(&self) -> Option<u8> {
        let [a, b] = self.score;
        if a >= WIN {
            Some(0)
        } else if b >= WIN {
            Some(1)
        } else if self.round >= ROUNDS {
            Some(match a.cmp(&b) {
                core::cmp::Ordering::Greater => 0,
                core::cmp::Ordering::Less => 1,
                core::cmp::Ordering::Equal => NOBODY,
            })
        } else {
            None
        }
    }

    /// The soonest one put out comes back.
    pub(crate) fn back_at(&self) -> i64 {
        self.fig
            .iter()
            .filter(|f| f.present)
            .map(|f| f.back_at)
            .min()
            .unwrap_or(NEVER)
    }

    /// Those whose moment has come are back at their start: whole, with
    /// what they had when they last bought, or began the round with.
    pub(crate) fn come_back(&mut self) {
        let now = self.t;
        for i in 0..SLOTS {
            let f = &self.fig[i];
            if !f.present || f.alive || now < f.back_at {
                continue;
            }
            if self.race() {
                self.race_back(i);
                continue;
            }
            self.fig[i].back_at = NEVER;
            if self.phase != Phase::Play {
                continue;
            }
            let side = self.side(self.fig[i].team);
            let map = self.the_map();
            let p = map.spawn(side, self.below(5) as usize);
            let face = map.facing(side);
            let ready = self.fig[i].ability_ready;
            self.fig[i].alive = true;
            self.with_kit(i);
            self.gifts(i);
            // Its ability is as it was: coming back does not make it ready.
            self.fig[i].ability_ready = ready;
            self.place(i, p, face);
        }
    }

    /// Figure `i` with its kit (`Figure::kit`): both weapons loaded and
    /// full, the faction's pistol for none, and nothing else.
    pub(crate) fn with_kit(&mut self, i: usize) {
        let fac = self.faction_of(i);
        let f = &mut self.fig[i];
        let [primary, secondary] = f.kit;
        f.primary = primary;
        f.secondary = if secondary == NONE {
            faction::first_pistol(fac)
        } else {
            secondary
        };
        for (slot, id) in [(0, f.primary), (1, f.secondary)] {
            let w = weapons::get(id);
            f.mag[slot] = if id == NONE { 0 } else { w.magazine };
            f.spare[slot] = if id == NONE { 0 } else { w.spare };
        }
        f.hand = if f.primary != NONE {
            Slot::Primary as u8
        } else {
            Slot::Secondary as u8
        };
        f.armour = 0;
        f.helmet = false;
        f.nades = [0; crate::nade::KINDS];
        f.c4 = 0;
        f.blind = 0;
        f.blind_t = 0;
        f.blind_by = NOBODY;
        f.reload_end = NEVER;
    }

    /// What figure `i` will come back with: what it holds now.
    pub(crate) fn keep_kit(&mut self, i: usize) {
        let f = &mut self.fig[i];
        f.kit = [f.primary, f.secondary];
    }

    /// A beat of the flag: taken by one at it, brought home by the one
    /// carrying it, and back in the middle when it has lain too long.
    pub(crate) fn flag_beat(&mut self) {
        let now = self.t;
        self.flag_at = NEVER;
        if !self.flag_game() || self.phase != Phase::Play {
            return;
        }
        let carrier = usize::from(self.flag.by);
        if carrier < SLOTS {
            let f = self.fig[carrier];
            if !f.present || !f.alive {
                // (Not carried any more: it falls where it was.)
                self.flag_falls(carrier);
            } else {
                let b = f.body(now);
                self.flag.p = (b.p.0, b.p.1, b.z);
                if self.the_map().may_buy(self.side(f.team), b.p) {
                    self.happened(hap::FLAG, carrier as u8, what::BROUGHT, 0, self.flag.p);
                    self.end_round(f.team, 3);
                    return;
                }
            }
        }
        if self.flag.by == NOBODY {
            let p = self.flag.p;
            let near = (0..SLOTS)
                .filter(|&j| self.fig[j].present && self.fig[j].alive)
                .map(|j| {
                    let b = self.fig[j].body(now);
                    let (dx, dy) = (i64::from(b.p.0 - p.0), i64::from(b.p.1 - p.1));
                    (dx * dx + dy * dy, j, (b.z - p.2).abs())
                })
                .filter(|&(d, _, up)| d <= i64::from(REACH).pow(2) && up <= REACH_UP)
                .min();
            if let Some((_, j, _)) = near {
                self.flag.by = j as u8;
                self.flag.since = NEVER;
                self.happened(hap::FLAG, j as u8, what::TAKEN, 0, p);
            } else if self.flag.since != NEVER && now >= self.flag.since + RETURNS {
                self.flag = Flag {
                    p: self.flag_home(),
                    ..Flag::NONE
                };
                self.happened(hap::FLAG, NOBODY, what::RETURNED, 0, self.flag.p);
            }
        }
        self.flag_at = now + BEAT;
    }

    /// Where a bot of figure `i` goes in the game of the flag: home with
    /// the flag it carries; after one of the other team who carries it
    /// when near it and in sight, else to that one's start to meet it
    /// there; after its own who carries it; or to the flag where it lies
    /// or stands. And whether it carries it. (In sight since Arena 31:
    /// on Skärgården a bot after the carrier round the bends seldom saw
    /// it to fire, and won a round of 25, granskning 0110, fynd 2.)
    pub(crate) fn flag_goal(&self, i: usize) -> ((i32, i32), bool) {
        let by = usize::from(self.flag.by);
        if by == i {
            let side = self.side(self.fig[i].team);
            (self.the_map().spawn(side, 2), true)
        } else if by < SLOTS {
            let them = self.fig[by].body(self.t);
            let me = self.fig[i].body(self.t);
            let (dx, dy) = (i64::from(them.p.0 - me.p.0), i64::from(them.p.1 - me.p.1));
            let eye = |b: crate::geo::Body| {
                (
                    i64::from(b.p.0),
                    i64::from(b.p.1),
                    i64::from(b.z) + crate::shot::EYE,
                )
            };
            let near = dx * dx + dy * dy <= i64::from(MEET).pow(2)
                && crate::shot::clear(&self.ground(), eye(me), eye(them));
            let them = them.p;
            if self.fig[by].team != self.fig[i].team && !near {
                let side = self.side(self.fig[by].team);
                (self.the_map().spawn(side, 2), false)
            } else {
                (them, false)
            }
        } else {
            ((self.flag.p.0, self.flag.p.1), false)
        }
    }
}
