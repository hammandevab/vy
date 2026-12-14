//! Running harder than running: the sprint, which costs breath, and the
//! slide a sprint can end in (Arena 20). The room's and the page's.
//!
//! A figure's breath ([`Motion::stamina`]) is a count of milliseconds of
//! sprint: full it is [`STAMINA`]. It goes down one a millisecond while
//! the figure sprints and, [`REST_MS`] after the sprint ended, comes back
//! one every [`REGAIN_EVERY`] ms. The sprint ends when the breath does,
//! or when the player stops asking for it or does something a sprint
//! leaves no room for. Two quick presses of the duck while sprinting or
//! running are a slide: low and fast the way the figure was going,
//! slower and slower, for [`SLIDE_MS`], whatever the keys say meanwhile.
//!
//! Everything here is a function of time between the moments the
//! player asks for something, so the room can skip the ticks between
//! them as it does for a run ([`Motion::next_change`]). What the breath
//! running out and the parts of a slide change is worked out from the
//! last word of the player ([`Motion::settled`]) and never kept: a move
//! that comes late reaches back past those moments as if it had come in
//! time (granskning 0092, fynd 5).
//!
//! A slide costs breath ([`SLIDE_BREATH`]), and is begun by the second
//! of two quick presses of the duck in a sprint or in a run, as the
//! owner asked (granskning 0092, fynd 2 and 6; Arena 21): the page counts
//! the presses and says so with the move. In the air as on the ground,
//! so that the room and the page, which does not know where its figure
//! is when it asks, agree (fynd 3).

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
/// What a slide costs of the breath, or all that is left of it: slides
/// one after the other go no further than a sprint (granskning 0092,
/// fynd 2).
pub const SLIDE_BREATH: i32 = 1_200;
/// How far, in 256ths of a turn, the way a figure goes may be from the
/// way it faces for it to sprint: forward and the two diagonals forward,
/// and a little for a mouse that turned between a move and the aim
/// (granskning 0092, fynd 1).
pub const SPRINT_ANGLE: u8 = 48;

/// Whether going `dir` (256 to the turn) is within `most` of facing
/// `yaw` (65 536 to the turn).
pub fn within(dir: u8, yaw: u16, most: u8) -> bool {
    let off = dir.wrapping_sub((yaw.wrapping_add(128) >> 8) as u8) as i8;
    off.unsigned_abs() <= most
}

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
        self.settled(t).breath(t)
    }

    /// Whether it sprints at `t`, no earlier than `since`: it asked to,
    /// and its breath has not run out.
    pub fn sprints_at(&self, t: i64) -> bool {
        self.settled(t).sprint
    }

    /// Its breath at `t` as it is kept, settled or not.
    fn breath(&self, t: i64) -> i32 {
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

    /// It at `t` (no earlier than `since`) after its player asked what
    /// `ask` says: a sprint goes on or begins, ends, or becomes a slide
    /// the way the figure goes. A slide goes on whatever is asked.
    pub fn take(self, t: i64, ask: Ask) -> Motion {
        let m = self.settled(t);
        if m.sliding_at(t) {
            return m;
        }
        let breath = m.breath(t);
        // A duck pressed in a sprint, or in a run where a slide may be.
        if ask.pressed && breath > 0 && ((m.sprint && ask.may) || ask.may_slide) {
            return Motion {
                stamina: (breath - breath.min(SLIDE_BREATH)) as i16,
                since: t,
                sprint: false,
                slide: t,
                slide_dir: ask.dir,
            };
        }
        let (sprint, may, duck) = (ask.sprint, ask.may, ask.duck);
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
            stamina: m.breath(t) as i16,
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
        let m = self.settled(t);
        if let Some(k) = m.slide_part(t) {
            let run = weapons::get(w).speed;
            let d = step_of(m.slide_dir, run * SLIDE[k].1 / 1000);
            return Want {
                d: [d, d],
                duck: true,
            };
        }
        if m.sprint && keys.d[0] != (0, 0) {
            return Want {
                d: [faster(keys.d[0]), keys.d[1]],
                duck: keys.duck,
            };
        }
        keys
    }
}

/// What a figure's player asks for at a moment, for [`Motion::take`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    /// It asks to sprint,
    pub sprint: bool,
    /// and may: it runs the way it faces, alive, in a round, with no
    /// scope up and no bike.
    pub may: bool,
    /// It holds the duck, and has just pressed it for the second time in
    /// quick succession (Arena 21),
    pub duck: bool,
    pub pressed: bool,
    /// and may slide from a run: a player's figure that runs, alive, in
    /// a round, with no scope up and no bike.
    pub may_slide: bool,
    /// The way it goes.
    pub dir: u8,
}

/// A step made a sprint's.
fn faster(d: P) -> P {
    (d.0 * SPRINT_SPEED / 1000, d.1 * SPRINT_SPEED / 1000)
}
