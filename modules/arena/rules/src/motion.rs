//! Running harder than running: the sprint, which costs breath, and the
//! slide a sprint can end in (Arena 20). The room's and the page's.
//!
//! A figure's breath ([`Motion::stamina`]) is a count of milliseconds of
//! sprint: full it is [`STAMINA`]. It goes down one a millisecond while
//! the figure sprints and, [`REST_MS`] after the sprint ended, comes back
//! one every [`REGAIN_EVERY`] ms. The sprint ends when the breath does,
//! or when the player stops asking for it or does something a sprint
//! leaves no room for. Ducking while sprinting on the ground is a slide:
//! low and fast the way the figure was going, slower and slower, for
//! [`SLIDE_MS`], whatever the keys say meanwhile.
//!
//! Everything here is a function of time between the moments the
//! player asks for something, so the room can skip the ticks between
//! them as it does for a run ([`Motion::next_change`]).

use crate::geo::{Want, P};
use crate::{step_of, weapons};

const NEVER: i64 = i64::MAX;

/// A full breath: this many ms of sprint.
pub const STAMINA: i32 = 5_000;
/// The breath begins to come back this long after a sprint or a slide
/// ended,
pub const REST_MS: i64 = 1_200;
/// one ms of sprint every this many ms: a whole breath in ten seconds.
pub const REGAIN_EVERY: i64 = 2;
/// A sprint begins only with at least this much breath: one that just
/// ran out is not started again at once by a page that keeps asking.
pub const START_BREATH: i32 = 500;
/// A sprint's speed, in 1000ths of the figure's running speed with what
/// it has in hand.
pub const SPRINT_SPEED: i32 = 1_350;
/// A slide in three parts: how long each lasts and how fast it goes, in
/// 1000ths of the running speed with what is in hand. About five metres
/// with the knife.
pub const SLIDE: [(i64, i32); 3] = [(300, 1_700), (250, 1_250), (250, 800)];
/// How long a slide lasts.
pub const SLIDE_MS: i64 = SLIDE[0].0 + SLIDE[1].0 + SLIDE[2].0;

/// How a figure runs: its breath, and whether it sprints or slides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motion {
    /// Its breath at `since`,
    pub stamina: i16,
    /// the moment it last sprinted, stopped, slid or stopped sliding:
    /// from then the breath goes down, waits or comes back.
    pub since: i64,
    /// It sprints from `since`.
    pub sprint: bool,
    /// It slides from `slide`, the way `slide_dir` says (256 to the
    /// turn); `NEVER` when it does not.
    pub slide: i64,
    pub slide_dir: u8,
}

impl Motion {
    /// A full breath, neither sprinting nor sliding.
    pub const REST: Motion = Motion {
        stamina: STAMINA as i16,
        since: 0,
        sprint: false,
        slide: NEVER,
        slide_dir: 0,
    };

    /// Its breath at `t`, no earlier than `since`.
    pub fn stamina_at(&self, t: i64) -> i32 {
        let s = i64::from(self.stamina);
        let gone = (t - self.since).max(0);
        let v = if self.sprint {
            s - gone
        } else if self.sliding_at(t) {
            s
        } else {
            let rest_from = if self.slide != NEVER {
                self.slide + SLIDE_MS
            } else {
                self.since
            };
            let back = (t - rest_from - REST_MS).max(0) / REGAIN_EVERY;
            s + back
        };
        v.clamp(0, i64::from(STAMINA)) as i32
    }

    /// Whether it slides at `t`.
    pub fn sliding_at(&self, t: i64) -> bool {
        self.slide != NEVER && t >= self.slide && t < self.slide + SLIDE_MS
    }

    /// The part of its slide at `t` (0 to 2), if it slides.
    pub fn slide_part(&self, t: i64) -> Option<usize> {
        if !self.sliding_at(t) {
            return None;
        }
        let mut end = self.slide;
        for (k, (ms, _)) in SLIDE.iter().enumerate() {
            end += ms;
            if t < end {
                return Some(k);
            }
        }
        None
    }

    /// The first moment after `t` at which what it wants of the ground
    /// changes by itself: its breath runs out, or its slide goes on to
    /// its next part or ends. `NEVER` if none.
    pub fn next_change(&self, t: i64) -> i64 {
        let mut next = NEVER;
        if self.sprint {
            let out = self.since + i64::from(self.stamina.max(0));
            if out > t {
                next = next.min(out);
            }
        }
        if self.slide != NEVER {
            let mut end = self.slide;
            for (ms, _) in SLIDE {
                end += ms;
                if end > t {
                    next = next.min(end);
                    break;
                }
            }
        }
        next
    }

    /// It as it is at `t`: a sprint whose breath ran out has ended when
    /// it did, and a slide that is over is forgotten.
    pub fn settled(mut self, t: i64) -> Motion {
        if self.sprint {
            let out = self.since + i64::from(self.stamina.max(0));
            if out <= t {
                self = Motion {
                    stamina: 0,
                    since: out,
                    sprint: false,
                    ..self
                };
            }
        }
        if self.slide != NEVER && t >= self.slide + SLIDE_MS {
            let end = self.slide + SLIDE_MS;
            self = Motion {
                stamina: self.stamina,
                since: end,
                sprint: false,
                slide: NEVER,
                slide_dir: self.slide_dir,
            };
        }
        self
    }

    /// It at `t` (no earlier than `since`) after its player asked for a
    /// sprint or not (`sprint`), given whether the figure may sprint then
    /// at all (`may`: it runs, with no scope up and no bike) and whether
    /// it stands on the ground, and whether the player asked to duck: a
    /// sprint goes on or begins, ends, or on the ground becomes a slide
    /// the way `dir` says. A slide goes on whatever is asked.
    pub fn take(
        self,
        t: i64,
        sprint: bool,
        may: bool,
        grounded: bool,
        duck: bool,
        dir: u8,
    ) -> Motion {
        let m = self.settled(t);
        if m.sliding_at(t) {
            return m;
        }
        let breath = m.stamina_at(t);
        if m.sprint && duck && may && grounded {
            return Motion {
                stamina: breath as i16,
                since: t,
                sprint: false,
                slide: t,
                slide_dir: dir,
            };
        }
        let goes_on = sprint && may && !duck && breath > 0;
        if m.sprint == goes_on {
            return m;
        }
        if goes_on && breath < START_BREATH {
            return m;
        }
        Motion {
            stamina: breath as i16,
            since: t,
            sprint: goes_on,
            slide: NEVER,
            slide_dir: m.slide_dir,
        }
    }

    /// It at `t` when the figure can no longer sprint or slide: it falls,
    /// is put out or takes a bike.
    pub fn stopped(self, t: i64) -> Motion {
        let m = self.settled(t);
        if !m.sprint && m.slide == NEVER {
            return m;
        }
        Motion {
            stamina: m.stamina_at(t) as i16,
            since: t,
            sprint: false,
            slide: NEVER,
            slide_dir: m.slide_dir,
        }
    }

    /// What it wants of the ground at `t` with weapon `w` in hand, given
    /// what the player's keys want (`keys`): a sprint is the keys' run
    /// made faster, a slide goes its own way low, whatever the keys say.
    pub fn want(&self, t: i64, w: u8, keys: Want) -> Want {
        if let Some(k) = self.slide_part(t) {
            let run = weapons::get(w).speed;
            let d = step_of(self.slide_dir, run * SLIDE[k].1 / 1000);
            return Want {
                d: [d, d],
                duck: true,
            };
        }
        if self.sprint && keys.d[0] != (0, 0) {
            return Want {
                d: [faster(keys.d[0]), keys.d[1]],
                duck: keys.duck,
            };
        }
        keys
    }
}

/// A step made a sprint's.
fn faster(d: P) -> P {
    (d.0 * SPRINT_SPEED / 1000, d.1 * SPRINT_SPEED / 1000)
}
