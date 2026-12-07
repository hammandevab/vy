//! The rules of Arena: two teams, rounds, money and weapons, and shots
//! that reach their mark at once.
//!
//! Time is whole milliseconds, and the world is defined as if it were
//! stepped once for each: [`State::tick`] is that step, and it is the
//! definition. Nothing here runs it for every millisecond, though.
//! Between two ticks at which something changes every figure goes in a
//! straight line, on the ground and in the air ([`geo::Ground::run`]), so
//! [`State::advance`] works out the first tick at which anything can
//! change ([`State::next_event`]), goes straight to it and runs that one
//! tick. A room that nobody asks about is not computed at all.
//!
//! A player's moves and shots are stamped with the room's time as the
//! player's page saw it, at most [`LAG`] ms ago. The room walks the
//! figure from that moment, and a shot is tested against where everyone
//! was at that moment: what the player saw when they pulled the trigger
//! is what the shot meets. Every figure keeps its course for the last
//! moments ([`Course`]) for that.
//!
//! Integers only, no allocation, no dependencies, nothing from outside
//! but the calls: the same calls give the same world on every machine.

#![cfg_attr(not(test), no_std)]

mod bot;
pub mod geo;
pub mod maps;
pub mod nav;
pub mod shot;
pub mod trig;
pub mod weapons;
pub mod wire;

#[cfg(test)]
mod review;
#[cfg(test)]
mod tests;

use geo::{Body, Ground, Want, M, P};
use maps::Map;
use shot::{Frac, Zone, V};
use weapons::{gear, Slot, NONE, WEAPONS};

/// Places in a room: two teams of [`TEAM`].
pub const SLOTS: usize = 10;
/// Places in a team.
pub const TEAM: usize = 5;
/// How many of the latest happenings a room remembers.
pub const HAPS: usize = 48;
/// Bytes of a name.
pub const NAME: usize = 12;
/// How many changes of course a figure remembers.
pub const HIST: usize = 24;
/// A figure that goes on as it was is remembered anew this often, in ms,
/// so that where it was a moment ago is never far to work out.
pub const KEEP_MS: i64 = 200;
/// How far back a player's moves and shots may reach, in ms.
pub const LAG: i64 = 400;
/// A shot this much sooner than the weapon allows still counts: the
/// clocks of page and room are not the same to the ms.
pub const RATE_SLACK: i64 = 20;

/// The start of a round: everyone stands at their place, turns, buys.
pub const FREEZE: i64 = 6_000;
/// From the start of a round, how long buying is allowed.
pub const BUY_TIME: i64 = 20_000;
/// How long a round goes on after the freeze.
pub const ROUND_TIME: i64 = 105_000;
/// After a round.
pub const ROUND_END: i64 = 5_000;
/// After a match.
pub const MATCH_END: i64 = 10_000;
/// Rounds a team needs to win the match.
pub const WIN: u8 = 5;

pub const START_MONEY: u16 = 800;
pub const MAX_MONEY: u16 = 16_000;
pub const WIN_MONEY: u16 = 3_250;
pub const LOSS_MONEY: u16 = 1_400;
pub const LOSS_STEP: u16 = 500;
pub const LOSS_MAX: u16 = 3_400;

/// Full strength.
pub const FULL: u8 = 100;

/// No tick is skipped over further than this.
const HORIZON: i64 = 30_000;
const NEVER: i64 = i64::MAX;

/// Nobody: the value of a slot that names no figure.
pub const NOBODY: u8 = 255;

/// What a room is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    /// No player is here. Nothing moves.
    Lobby = 0,
    /// A round has begun: everyone stands at their place and may buy.
    Freeze = 1,
    /// A round.
    Play = 2,
    /// A round is over.
    RoundEnd = 3,
    /// A match is over.
    MatchEnd = 4,
}

/// A figure's course from one moment: the body it was then and what its
/// player wanted of it; the ground takes it from there
/// ([`geo::Ground::walk`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Course {
    pub t: i64,
    pub b: Body,
    pub w: Want,
}

impl Course {
    pub const EMPTY: Course = Course {
        t: 0,
        b: Body::REST,
        w: Want::NOTHING,
    };
}

/// What a bot has in mind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mind {
    /// When it next makes up its mind.
    pub think_at: i64,
    /// The figure it fights, and since when it has seen it.
    pub foe: u8,
    pub seen: i64,
    /// Where it saw a foe last, and when.
    pub lead: P,
    pub lead_t: i64,
    /// The spot it is going to.
    pub goal: u8,
    /// Shots left of the burst it fires.
    pub burst: u8,
    /// Which way it steps aside, and how well it aims: an error that
    /// shrinks while it looks at the same foe.
    pub side: i8,
    pub skill: u8,
    /// The next figure it looks for when it sees no foe: two a time.
    pub look: u8,
    /// Where it was when it last made up its mind to go somewhere, and
    /// how many times in a row it had not got further.
    pub was: P,
    pub stuck: u8,
}

impl Mind {
    const EMPTY: Mind = Mind {
        think_at: 0,
        foe: NOBODY,
        seen: 0,
        lead: (0, 0),
        lead_t: 0,
        goal: 0,
        burst: 0,
        side: 1,
        skill: 1,
        look: 0,
        was: (0, 0),
        stuck: 0,
    };
}

/// One place in the room and the figure in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figure {
    /// Someone has the place.
    pub present: bool,
    /// The rules play it.
    pub bot: bool,
    /// 0 or 1.
    pub team: u8,
    pub name: [u8; NAME],
    pub name_len: u8,
    /// It stands; a figure that comes in during a round waits for the next.
    pub alive: bool,
    pub hp: u8,
    pub armour: u8,
    pub helmet: bool,
    pub money: u16,
    pub kills: u8,
    pub deaths: u8,

    /// The body it was at `t`. Since then it has gone `run` each ms,
    /// along the floor and upwards, wanting `want`; at the tick `run_end`
    /// its step is taken for itself ([`geo::Ground::step`]). The run is
    /// found ahead, and used only to know which ticks can be skipped.
    pub b: Body,
    pub t: i64,
    pub want: Want,
    pub run: (P, i32),
    pub run_end: i64,
    /// What its player asks for: a direction of 256 to the turn, whether
    /// to move at all, whether to walk instead of run, and whether to
    /// duck.
    pub dir: u8,
    pub moving: bool,
    pub walking: bool,
    pub duck: bool,
    /// Its latest courses, the newest at `hist_at`.
    pub hist: [Course; HIST],
    pub hist_at: u8,
    pub hist_len: u8,
    /// No move of its player may reach back before this.
    pub settled: i64,

    /// The way it faces.
    pub yaw: u16,
    pub pitch: i16,
    pub scoped: bool,

    /// The weapons it carries, `weapons::NONE` for none, and which is in
    /// hand.
    pub primary: u8,
    pub secondary: u8,
    pub hand: u8,
    /// Rounds in the magazine and spare, of the primary and the secondary.
    pub mag: [u8; 2],
    pub spare: [u8; 2],
    /// It may fire from `ready` and again from `next_shot`.
    pub ready: i64,
    pub next_shot: i64,
    /// A reload ends then.
    pub reload_end: i64,
    /// Shots in the burst it fires, and when the last of them was fired.
    pub burst: u8,
    pub last_shot: i64,
    /// Every shot it has fired: which way each strays.
    pub shots: u16,
    /// The time its player's page stamped the last shot with: shots are
    /// spaced by their stamps, whatever the network did to them.
    pub last_stamp: i64,
    /// A bot holds the trigger.
    pub trigger: bool,

    /// The number of the last input of its player the room has taken.
    pub ack: u16,
    pub mind: Mind,
}

impl Figure {
    const EMPTY: Figure = Figure {
        present: false,
        bot: false,
        team: 0,
        name: [0; NAME],
        name_len: 0,
        alive: false,
        hp: FULL,
        armour: 0,
        helmet: false,
        money: START_MONEY,
        kills: 0,
        deaths: 0,
        b: Body::REST,
        t: 0,
        want: Want::NOTHING,
        run: ((0, 0), 0),
        run_end: NEVER,
        dir: 0,
        moving: false,
        walking: false,
        duck: false,
        hist: [Course::EMPTY; HIST],
        hist_at: 0,
        hist_len: 0,
        settled: 0,
        yaw: 0,
        pitch: 0,
        scoped: false,
        primary: NONE,
        secondary: weapons::PISTOL,
        hand: Slot::Secondary as u8,
        mag: [0, 20],
        spare: [0, 100],
        ready: 0,
        next_shot: 0,
        reload_end: NEVER,
        burst: 0,
        last_shot: i64::MIN / 2,
        shots: 0,
        last_stamp: i64::MIN / 2,
        trigger: false,
        ack: 0,
        mind: Mind::EMPTY,
    };

    /// The step it takes along the floor each ms.
    pub fn step(&self) -> P {
        self.run.0
    }

    /// The body it is at `at`, a time not before `t` and before its run
    /// ends.
    pub fn body(&self, at: i64) -> Body {
        self.b.on(self.run.0, self.run.1, at - self.t)
    }

    /// Where it is at `at`, a time not before `t`.
    pub fn pos(&self, at: i64) -> P {
        self.body(at).p
    }

    /// The weapon in its hand.
    pub fn weapon(&self) -> u8 {
        match self.hand {
            0 => self.primary,
            1 => self.secondary,
            _ => weapons::KNIFE,
        }
    }

    /// Its newest course.
    pub fn course(&self) -> Course {
        self.hist[usize::from(self.hist_at)]
    }

    /// The course it was on at `at`, as far back as it remembers.
    fn course_at(&self, at: i64) -> Course {
        let mut k = usize::from(self.hist_at);
        for _ in 1..self.hist_len {
            if self.hist[k].t <= at {
                break;
            }
            k = (k + HIST - 1) % HIST;
        }
        self.hist[k]
    }

    /// Its running speed now.
    pub fn speed(&self) -> i32 {
        speed_of(self.weapon(), self.walking, self.scoped)
    }
}

/// The speed of a figure with weapon `w` in hand, walking or running,
/// with the scope up or not: the room's and the page's.
pub fn speed_of(w: u8, walking: bool, scoped: bool) -> i32 {
    let mut s = weapons::get(w).speed;
    if walking {
        s = s * weapons::WALK_SPEED / 1000;
    }
    if scoped {
        s = s * weapons::SCOPED_SPEED / 1000;
    }
    s
}

/// The step of a figure that moves in direction `dir` (256 to the turn)
/// at `speed`.
pub fn step_of(dir: u8, speed: i32) -> P {
    geo::step_towards(trig::flat(u16::from(dir) << 8), speed)
}

/// What a figure wants of the ground: with weapon `w` in hand, going in
/// direction `dir` or standing, walking or running, the scope up or not,
/// ducking or not. The room's and the page's.
pub fn want_of(w: u8, dir: u8, moving: bool, walking: bool, scoped: bool, duck: bool) -> Want {
    if !moving {
        return Want {
            d: [(0, 0); 2],
            duck,
        };
    }
    let speed = speed_of(w, walking, scoped);
    Want {
        d: [
            step_of(dir, speed),
            step_of(dir, speed * weapons::DUCK_SPEED / 1000),
        ],
        duck,
    }
}

/// Kinds of happening.
pub mod hap {
    /// `a` fired; the shot ended at `at`, in `b` or in nothing (`NOBODY`);
    /// `c` is the weapon.
    pub const SHOT: u8 = 1;
    /// `a` put out `b` with weapon `c`; `at.2` is 1 for the head.
    pub const OUT: u8 = 2;
    /// Team `a` won the round, or nobody did; `b` is why: 0 the other team
    /// is out, 1 the time ran out.
    pub const ROUND: u8 = 3;
    /// Team `a` won the match.
    pub const MATCH: u8 = 4;
    /// `a` came in, to team `b`.
    pub const JOIN: u8 = 5;
    /// `a` left.
    pub const LEAVE: u8 = 6;
    /// `a` hit `b` for `c` points; `at` is where.
    pub const HIT: u8 = 7;
}

/// Something that happened at one moment, for the page to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hap {
    pub t: i64,
    pub kind: u8,
    pub a: u8,
    pub b: u8,
    pub c: u8,
    pub at: (i32, i32, i32),
}

impl Hap {
    const EMPTY: Hap = Hap {
        t: 0,
        kind: 0,
        a: 0,
        b: 0,
        c: 0,
        at: (0, 0, 0),
    };
}

/// What can be bought: a weapon by its number, or gear.
pub mod item {
    pub use crate::weapons::gear::{VEST, VEST_HELMET};
}

/// What a player asks for. Everything but `Aim` carries a number: the room
/// takes each number once, in order, so a question that is asked again
/// after it was lost does nothing twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// From `t`, move in direction `dir` (256 to the turn, 0 along +y),
    /// or stand; walk instead of run; duck; and jump at `t`.
    Move {
        seq: u16,
        t: i64,
        dir: u8,
        moving: bool,
        walking: bool,
        duck: bool,
        jump: bool,
    },
    /// Face this way.
    Aim {
        yaw: u16,
        pitch: i16,
    },
    /// One pull of the trigger at `t`, facing this way.
    Shot {
        seq: u16,
        t: i64,
        yaw: u16,
        pitch: i16,
    },
    Reload {
        seq: u16,
    },
    /// Take the weapon of a slot in hand (`weapons::Slot`).
    Hand {
        seq: u16,
        slot: u8,
    },
    /// Raise or lower the scope.
    Scope {
        seq: u16,
        on: bool,
    },
    /// Buy a weapon by its number, or gear (`weapons::gear`).
    Buy {
        seq: u16,
        item: u8,
    },
}

impl Input {
    fn seq(&self) -> Option<u16> {
        match *self {
            Input::Aim { .. } => None,
            Input::Move { seq, .. }
            | Input::Shot { seq, .. }
            | Input::Reload { seq }
            | Input::Hand { seq, .. }
            | Input::Scope { seq, .. }
            | Input::Buy { seq, .. } => Some(seq),
        }
    }
}

/// Whether `seq` comes after `ack`, counting round.
pub fn newer(seq: u16, ack: u16) -> bool {
    let d = seq.wrapping_sub(ack);
    d != 0 && d < 0x8000
}

/// A room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The last tick that has been run.
    pub t: i64,
    rng: u64,
    /// The chance of shots: fixed for the room.
    pub seed: u64,
    pub phase: Phase,
    /// When the phase ends by itself; never for the lobby and for play.
    pub phase_end: i64,
    /// The map played, and how many matches have been.
    pub map: u8,
    pub matches: u16,
    /// Rounds played this match, and when the one on began.
    pub round: u8,
    pub round_t0: i64,
    /// Rounds each team has won this match, and how many in a row each
    /// has lost.
    pub score: [u8; 2],
    pub losses: [u8; 2],
    /// Who won the last round, or the match once it is over.
    pub winner: u8,
    pub fig: [Figure; SLOTS],
    /// The latest happenings, the one numbered `n` at `n % HAPS`.
    pub haps: [Hap; HAPS],
    /// How many happenings there have been.
    pub hap_seq: u32,
    pub nav: nav::Nav,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

/// Splitmix: a number from a number.
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl State {
    /// A room nobody has opened.
    pub const fn new() -> State {
        State {
            t: 0,
            rng: 0,
            seed: 0,
            phase: Phase::Lobby,
            phase_end: NEVER,
            map: 0,
            matches: 0,
            round: 0,
            round_t0: 0,
            score: [0; 2],
            losses: [0; 2],
            winner: NOBODY,
            fig: [Figure::EMPTY; SLOTS],
            haps: [Hap::EMPTY; HAPS],
            hap_seq: 0,
            nav: nav::Nav::new(),
        }
    }

    /// Open the room. `seed` is all the chance it will ever have.
    pub fn open(&mut self, seed: u64) {
        *self = State::new();
        self.rng = seed;
        self.seed = mix(seed ^ 0x5EED);
        self.map = (mix(seed) % maps::MAPS.len() as u64) as u8;
    }

    fn rand(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.rng)
    }

    /// A number from 0 up to but not `n`.
    pub(crate) fn below(&mut self, n: u32) -> u32 {
        (((self.rand() >> 32) * u64::from(n)) >> 32) as u32
    }

    /// The map played.
    pub fn the_map(&self) -> &'static Map {
        maps::get(self.map)
    }

    /// Its ground.
    pub fn ground(&self) -> Ground<'static> {
        self.the_map().ground()
    }

    fn happened(&mut self, kind: u8, a: u8, b: u8, c: u8, at: (i32, i32, i32)) {
        self.haps[self.hap_seq as usize % HAPS] = Hap {
            t: self.t,
            kind,
            a,
            b,
            c,
            at,
        };
        self.hap_seq = self.hap_seq.wrapping_add(1);
    }

    /// Those who have a place, and those of them who are people.
    pub fn present(&self) -> usize {
        self.fig.iter().filter(|f| f.present).count()
    }

    pub fn people(&self) -> usize {
        self.fig.iter().filter(|f| f.present && !f.bot).count()
    }

    fn standing(&self, team: u8) -> usize {
        self.fig
            .iter()
            .filter(|f| f.present && f.alive && f.team == team)
            .count()
    }

    fn members(&self, team: u8) -> usize {
        self.fig
            .iter()
            .filter(|f| f.present && f.team == team)
            .count()
    }

    /// Whether figures may walk now.
    fn may_walk(&self) -> bool {
        self.phase == Phase::Play || self.phase == Phase::RoundEnd
    }

    /// The body figure `i` was at `at`, a time no earlier than what it
    /// remembers: back to [`LAG`] at least.
    pub fn body_at(&self, i: usize, at: i64) -> Body {
        let f = &self.fig[i];
        if at >= f.t {
            return f.body(at);
        }
        let c = f.course_at(at);
        self.ground().walk(c.b, &c.w, (at - c.t).max(0))
    }

    /// Where figure `i` was at `at`.
    pub fn pos_at(&self, i: usize, at: i64) -> P {
        self.body_at(i, at).p
    }

    /// Whether figure `i` can take a new course from `from` on and still
    /// know where it was [`LAG`] ago. It remembers [`HIST`] courses, and
    /// a shot is tried against where it was up to [`LAG`] back: a course
    /// that would push one that young out of memory is not taken, so
    /// that moves, weapons taken and scopes raised faster than any hand
    /// does it do not make a figure hard to hit. A course that only
    /// replaces later ones takes no room.
    fn remembers_after(&self, i: usize, from: i64) -> bool {
        let f = &self.fig[i];
        if usize::from(f.hist_len) < HIST || from <= f.hist[usize::from(f.hist_at)].t {
            return true;
        }
        let next_oldest = (usize::from(f.hist_at) + 2) % HIST;
        f.hist[next_oldest].t <= self.t - LAG
    }

    fn remember(&mut self, i: usize, c: Course) {
        let f = &mut self.fig[i];
        if f.hist_len > 0 && f.hist[usize::from(f.hist_at)].t >= c.t {
            // A course from the same moment, or one a move reaches back
            // past, is replaced.
            while f.hist_len > 1 && f.hist[usize::from(f.hist_at)].t > c.t {
                f.hist_at = ((usize::from(f.hist_at) + HIST - 1) % HIST) as u8;
                f.hist_len -= 1;
            }
            if f.hist[usize::from(f.hist_at)].t >= c.t {
                f.hist[usize::from(f.hist_at)] = c;
                return;
            }
        }
        // No room (see `remembers_after`), and the course is one the room
        // itself starts and cannot leave out, as when a reload lowers the
        // scope: the newest course gives way and not the oldest. Where
        // the figure was in the few ms the newest stood for is then told
        // by the course before it, which is a little off; where it was
        // [`LAG`] ago is still known.
        if usize::from(f.hist_len) == HIST {
            let next_oldest = (usize::from(f.hist_at) + 2) % HIST;
            if f.hist[next_oldest].t > self.t - LAG {
                f.hist[usize::from(f.hist_at)] = c;
                return;
            }
        }
        f.hist_at = ((usize::from(f.hist_at) + 1) % HIST) as u8;
        f.hist[usize::from(f.hist_at)] = c;
        f.hist_len = (f.hist_len + 1).min(HIST as u8);
    }

    /// What figure `i` wants of the ground: its player's direction at
    /// its speed, or to stand while it may not move.
    fn wanted(&self, i: usize) -> Want {
        let f = &self.fig[i];
        if !f.present || !f.alive {
            return Want::NOTHING;
        }
        let moving = f.moving && self.may_walk();
        want_of(f.weapon(), f.dir, moving, f.walking, f.scoped, f.duck)
    }

    /// Start figure `i` afresh from where it is now, with what it wants;
    /// nothing it was asked before now may change it after.
    fn rewalk(&mut self, i: usize) {
        let now = self.t;
        let b = self.fig[i].body(now);
        self.set_course(i, now, b);
        self.fig[i].settled = now;
    }

    /// Figure `i` is the body `b` at `from`, a moment no later than now
    /// and no earlier than its last course, and wants what it wants: take
    /// it to now.
    fn set_course(&mut self, i: usize, from: i64, b: Body) {
        let now = self.t;
        let w = self.wanted(i);
        self.remember(i, Course { t: from, b, w });
        let ground = self.ground();
        let at = ground.walk(b, &w, now - from);
        self.fig[i].want = w;
        self.anchor(i, at);
    }

    /// Figure `i` is the body `b` now: find its run from here.
    fn anchor(&mut self, i: usize, b: Body) {
        let now = self.t;
        let ground = self.ground();
        let f = &mut self.fig[i];
        let run = ground.run(&b, &f.want);
        f.b = b;
        f.t = now;
        f.run = (run.s, run.vz);
        f.run_end = if run.n == NEVER {
            NEVER
        } else {
            now + run.n + 1
        };
    }

    /// Stand figure `i` at `p` facing `yaw`.
    fn place(&mut self, i: usize, p: P, yaw: u16) {
        let now = self.t;
        let b = self.ground().stand(p, self.the_map().spawn_z);
        let f = &mut self.fig[i];
        f.b = b;
        f.t = now;
        f.run = ((0, 0), 0);
        f.duck = false;
        f.hist_len = 0;
        f.yaw = yaw;
        f.pitch = 0;
        f.scoped = false;
        f.burst = 0;
        f.reload_end = NEVER;
        f.ready = now;
        f.next_shot = now;
        f.trigger = false;
        self.rewalk(i);
    }

    /// A figure's arms as at the start of a match, or after it was put out.
    fn bare(f: &mut Figure) {
        f.primary = NONE;
        f.secondary = weapons::PISTOL;
        f.hand = Slot::Secondary as u8;
        let p = weapons::get(weapons::PISTOL);
        f.mag = [0, p.magazine];
        f.spare = [0, p.spare];
        f.armour = 0;
        f.helmet = false;
    }

    fn start_match(&mut self) {
        self.matches = self.matches.wrapping_add(1);
        self.round = 0;
        self.score = [0; 2];
        self.losses = [0; 2];
        self.winner = NOBODY;
        self.nav.build(self.the_map());
        for f in self.fig.iter_mut() {
            f.money = START_MONEY;
            f.kills = 0;
            f.deaths = 0;
            f.alive = false;
            Self::bare(f);
        }
        self.start_round();
    }

    fn start_round(&mut self) {
        let now = self.t;
        self.round = self.round.saturating_add(1);
        self.phase = Phase::Freeze;
        self.phase_end = now + FREEZE;
        self.round_t0 = now;
        self.winner = NOBODY;
        let map = self.the_map();
        for team in 0..2u8 {
            // The places of the team, dealt anew.
            let mut order = [0usize, 1, 2, 3, 4];
            for k in (1..5).rev() {
                let j = self.below(k as u32 + 1) as usize;
                order.swap(k, j);
            }
            let mut n = 0;
            for i in 0..SLOTS {
                let f = &self.fig[i];
                if !f.present || f.team != team {
                    continue;
                }
                let p = map.spawn(team, order[n % 5]);
                n += 1;
                let f = &mut self.fig[i];
                if !f.alive {
                    Self::bare(f);
                }
                f.alive = true;
                f.hp = FULL;
                let face = map.facing(team);
                self.place(i, p, face);
                if self.fig[i].bot {
                    bot::buy(self, i);
                    self.fig[i].mind.think_at = now + 200 + i64::from(self.below(600));
                    self.fig[i].mind.foe = NOBODY;
                    let spots = map.spot_count() as u32;
                    self.fig[i].mind.goal = self.below(spots) as u8;
                }
            }
        }
    }

    fn end_round(&mut self, winner: u8, why: u8) {
        self.phase = Phase::RoundEnd;
        self.phase_end = self.t + ROUND_END;
        self.winner = winner;
        for team in 0..2u8 {
            let won = winner == team;
            let pay = if won {
                self.losses[usize::from(team)] = 0;
                self.score[usize::from(team)] += 1;
                WIN_MONEY
            } else {
                let streak = u16::from(self.losses[usize::from(team)]);
                self.losses[usize::from(team)] = self.losses[usize::from(team)].saturating_add(1);
                (LOSS_MONEY + LOSS_STEP * streak).min(LOSS_MAX)
            };
            for f in self.fig.iter_mut() {
                if f.present && f.team == team {
                    f.money = f.money.saturating_add(pay).min(MAX_MONEY);
                }
            }
        }
        for f in self.fig.iter_mut() {
            f.trigger = false;
        }
        self.happened(hap::ROUND, winner, why, 0, (0, 0, 0));
    }

    fn end_match(&mut self, winner: u8) {
        self.phase = Phase::MatchEnd;
        self.phase_end = self.t + MATCH_END;
        self.winner = winner;
        self.happened(hap::MATCH, winner, 0, 0, (0, 0, 0));
    }

    fn enter_lobby(&mut self) {
        self.phase = Phase::Lobby;
        self.phase_end = NEVER;
        for i in 0..SLOTS {
            self.fig[i].trigger = false;
            if self.fig[i].present {
                self.rewalk(i);
            }
        }
    }

    /// Phases that end by themselves, and rounds that end because a team
    /// is out or the time is up.
    fn settle(&mut self) {
        let now = self.t;
        if self.phase != Phase::Lobby && self.people() == 0 {
            self.enter_lobby();
            return;
        }
        match self.phase {
            Phase::Lobby => {
                if self.people() > 0 {
                    self.start_match();
                }
            }
            Phase::Freeze if now >= self.phase_end => {
                self.phase = Phase::Play;
                self.phase_end = now + ROUND_TIME;
                for i in 0..SLOTS {
                    if self.fig[i].present {
                        self.rewalk(i);
                    }
                }
            }
            Phase::Play => {
                let (a, b) = (self.standing(0), self.standing(1));
                if a == 0 && self.members(0) > 0 {
                    self.end_round(1, 0);
                } else if b == 0 && self.members(1) > 0 {
                    self.end_round(0, 0);
                } else if now >= self.phase_end {
                    let winner = match a.cmp(&b) {
                        core::cmp::Ordering::Greater => 0,
                        core::cmp::Ordering::Less => 1,
                        core::cmp::Ordering::Equal => NOBODY,
                    };
                    self.end_round(winner, 1);
                }
            }
            Phase::RoundEnd if now >= self.phase_end => {
                if let Some(t) = (0..2u8).find(|&t| self.score[usize::from(t)] >= WIN) {
                    self.end_match(t);
                } else {
                    self.start_round();
                }
            }
            Phase::MatchEnd if now >= self.phase_end => {
                self.map = (self.map + 1) % maps::MAPS.len() as u8;
                self.start_match();
            }
            _ => {}
        }
    }

    /// One millisecond. This is what the rules are; everything else in
    /// the crate is a way of not having to run it.
    ///
    /// In order: every figure takes its step, reloads end, bots holding
    /// the trigger fire, the phase moves on, and the bots make up their
    /// minds.
    pub fn tick(&mut self) {
        let was = self.t;
        let now = was + 1;
        self.t = now;
        let ground = self.ground();

        // Steps. Every figure takes one ([`geo::Ground::step`]); until
        // `run_end` its step is the one its run was found to be, and
        // taking it for itself would give the same.
        for i in 0..SLOTS {
            let f = &self.fig[i];
            if !f.present || now < f.run_end {
                continue;
            }
            let mut b = f.body(was);
            let w = f.want;
            ground.step(&mut b, &w);
            self.anchor(i, b);
            // Only with room for it: what is remembered here spares
            // work and is nothing the past needs.
            if now - self.fig[i].course().t >= KEEP_MS && self.remembers_after(i, now) {
                self.remember(i, Course { t: now, b, w });
            }
        }

        // Reloads.
        for f in self.fig.iter_mut() {
            if f.reload_end == now {
                f.reload_end = NEVER;
                let slot = usize::from(f.hand.min(1));
                let w = weapons::get(f.weapon());
                let need = w.magazine.saturating_sub(f.mag[slot]);
                let take = need.min(f.spare[slot]);
                f.mag[slot] += take;
                f.spare[slot] -= take;
            }
        }

        // Bots holding the trigger.
        if self.phase == Phase::Play {
            for i in 0..SLOTS {
                let f = &self.fig[i];
                if f.present && f.bot && f.trigger && self.can_fire(i) && now >= self.fire_at(i) {
                    let (yaw, pitch) = (f.yaw, f.pitch);
                    self.fire(i, now, yaw, pitch);
                    bot::fired(self, i);
                }
            }
        }

        self.settle();

        for i in 0..SLOTS {
            let f = &self.fig[i];
            if f.present && f.bot && now >= f.mind.think_at {
                bot::think(self, i);
            }
        }
    }

    /// The first moment figure `i` may fire.
    fn fire_at(&self, i: usize) -> i64 {
        let f = &self.fig[i];
        f.ready.max(f.next_shot)
    }

    /// Whether figure `i` stands with a weapon that has a round in it
    /// and is not being reloaded.
    fn can_fire(&self, i: usize) -> bool {
        let f = &self.fig[i];
        let w = weapons::get(f.weapon());
        f.alive
            && f.reload_end == NEVER
            && (w.magazine == 0 || f.mag[usize::from(f.hand.min(1))] > 0)
    }

    /// The first tick after the last one run at which anything may
    /// change. Every tick before it would leave the state as it is.
    pub fn next_event(&self) -> i64 {
        let t = self.t;
        let soonest = |at: i64| at.max(t + 1);
        let mut next = t + HORIZON;
        // Nothing moves in the lobby but those already walking.
        if self.phase == Phase::Lobby && self.people() > 0 {
            return t + 1;
        }
        if self.phase_end != NEVER {
            next = next.min(soonest(self.phase_end));
        }
        let play = self.phase == Phase::Play;
        // A team put out between two ticks ends the round at the next.
        if play && (0..2u8).any(|team| self.standing(team) == 0 && self.members(team) > 0) {
            return t + 1;
        }
        for (i, f) in self.fig.iter().enumerate().filter(|(_, f)| f.present) {
            if f.run_end != NEVER {
                next = next.min(soonest(f.run_end));
            }
            if f.reload_end != NEVER {
                next = next.min(soonest(f.reload_end));
            }
            if f.bot && self.phase != Phase::Lobby {
                next = next.min(soonest(f.mind.think_at));
                if play && f.trigger && self.can_fire(i) {
                    next = next.min(soonest(self.fire_at(i)));
                }
            }
        }
        next
    }

    /// Bring the room to `now` by running only the ticks at which
    /// something changes.
    pub fn advance(&mut self, now: i64) {
        while self.t < now {
            let next = self.next_event();
            if next > now {
                self.t = now;
                break;
            }
            self.t = next - 1;
            self.tick();
        }
    }

    /// Bring the room to `now` one millisecond at a time: the definition,
    /// for the tests to hold [`State::advance`] against.
    pub fn advance_by_ticks(&mut self, now: i64) {
        while self.t < now {
            self.tick();
        }
    }

    // ---- what figures do --------------------------------------------------

    /// Where figure `i`'s eye was at `at`.
    pub fn eye_at(&self, i: usize, at: i64) -> V {
        shot::eye_of(&self.body_at(i, at))
    }

    /// How far a shot of figure `i` at `at` strays, in 65 536ths of a
    /// turn: less ducking, more running, much more in the air.
    pub fn spread(&self, i: usize, at: i64) -> i32 {
        let f = &self.fig[i];
        let b = self.body_at(i, at);
        let step = if at >= f.t {
            f.step()
        } else {
            f.course_at(at).w.d[usize::from(b.ducked)]
        };
        let speed = geo::isqrt(i64::from(step.0).pow(2) + i64::from(step.1).pow(2)) as i32;
        weapons::spread(f.weapon(), f.scoped, speed, f.burst, b.ducked, b.air)
    }

    /// One pull of figure `i`'s trigger at `at`, facing `yaw` and `pitch`:
    /// every shot of it is followed to what it meets first, among the
    /// solids and the other team's figures where they were at `at`.
    fn fire(&mut self, i: usize, at: i64, yaw: u16, pitch: i16) {
        let now = self.t;
        let wid = self.fig[i].weapon();
        let w = *weapons::get(wid);
        let slot = usize::from(self.fig[i].hand.min(1));
        {
            let f = &mut self.fig[i];
            if at - f.last_shot > i64::from(w.interval) + weapons::SETTLE_MS {
                f.burst = 0;
            } else {
                f.burst = (f.burst + 1).min(29);
            }
            f.last_shot = at;
            f.next_shot = at + i64::from(w.interval);
            f.yaw = yaw;
            f.pitch = pitch;
            if w.magazine > 0 {
                f.mag[slot] -= 1;
            }
        }
        let spread = self.spread(i, at);
        let kick = weapons::kick(&w, self.fig[i].burst);
        let eye = self.eye_at(i, at);
        let ground = self.ground();
        let team = self.fig[i].team;
        // The others as they were at `at`.
        let mut at_pos = [Body::REST; SLOTS];
        for (j, slot_pos) in at_pos.iter_mut().enumerate() {
            let g = &self.fig[j];
            if j != i && g.present && g.alive && g.team != team {
                *slot_pos = self.body_at(j, at);
            }
        }
        let shots = self.fig[i].shots;
        self.fig[i].shots = shots.wrapping_add(1);
        let mut struck = [0u16; SLOTS];
        let mut head = [false; SLOTS];
        let mut armour_off = [0u16; SLOTS];
        for pellet in 0..w.pellets {
            let k = mix(self.seed ^ (i as u64) << 40 ^ u64::from(shots) << 8 ^ u64::from(pellet));
            let (sx, sy) = weapons::STRAY[(k & 31) as usize];
            let y = i32::from(yaw) + kick.0 + i32::from(sx) * spread / 1000;
            let p = i32::from(pitch) + kick.1 + i32::from(sy) * spread / 1000;
            let p = p.clamp(-i32::from(trig::PITCH_MAX), i32::from(trig::PITCH_MAX));
            let d = trig::dir(y as u16, p as i16);
            let wall = shot::ray_ground(&ground, eye, d, i64::from(w.reach)).unwrap_or(Frac::ZERO);
            let mut best: Option<(Frac, usize, Zone)> = None;
            for (j, pos) in at_pos.iter().enumerate() {
                let g = &self.fig[j];
                if j == i || !g.present || !g.alive || g.team == team {
                    continue;
                }
                if let Some((t, zone)) = shot::ray_figure(eye, d, pos) {
                    if t.lt(wall) && best.is_none_or(|(b, _, _)| t.lt(b)) {
                        best = Some((t, j, zone));
                    }
                }
            }
            let (end, victim) = match best {
                Some((t, j, zone)) => {
                    let g = &self.fig[j];
                    let (hp, ar) = shot::harm(&w, zone, t.units(), g.armour, g.helmet);
                    struck[j] += u16::from(hp);
                    armour_off[j] += u16::from(ar);
                    head[j] |= zone == Zone::Head;
                    (t, j as u8)
                }
                None => (wall, NOBODY),
            };
            if pellet < 3 {
                let e = end.at(eye, d);
                self.happened(
                    hap::SHOT,
                    i as u8,
                    victim,
                    wid,
                    (e.0 as i32, e.1 as i32, e.2 as i32),
                );
            }
        }
        for j in 0..SLOTS {
            if struck[j] == 0 && armour_off[j] == 0 {
                continue;
            }
            let g = &mut self.fig[j];
            g.armour = (u16::from(g.armour).saturating_sub(armour_off[j])) as u8;
            if g.armour == 0 {
                g.helmet = false;
            }
            let hp = u16::from(g.hp).saturating_sub(struck[j]) as u8;
            g.hp = hp;
            let p = g.pos(now);
            self.happened(
                hap::HIT,
                i as u8,
                j as u8,
                struck[j].min(255) as u8,
                (p.0, p.1, i32::from(head[j])),
            );
            if hp == 0 {
                self.put_out(j, i, wid, head[j]);
            } else {
                bot::hurt(self, j, i);
            }
        }
        // An empty magazine reloads by itself.
        let f = &self.fig[i];
        if w.magazine > 0 && f.mag[slot] == 0 && f.spare[slot] > 0 {
            self.reload(i);
        }
    }

    fn put_out(&mut self, j: usize, by: usize, weapon: u8, head: bool) {
        let p = self.fig[j].pos(self.t);
        {
            let g = &mut self.fig[j];
            g.alive = false;
            g.hp = 0;
            g.deaths = g.deaths.saturating_add(1);
            g.trigger = false;
            g.reload_end = NEVER;
            g.scoped = false;
        }
        self.rewalk(j);
        let reward = weapons::get(weapon).reward;
        let b = &mut self.fig[by];
        b.kills = b.kills.saturating_add(1);
        b.money = b.money.saturating_add(reward).min(MAX_MONEY);
        self.happened(
            hap::OUT,
            by as u8,
            j as u8,
            weapon,
            (p.0, p.1, i32::from(head)),
        );
    }

    fn reload(&mut self, i: usize) {
        let now = self.t;
        let f = &mut self.fig[i];
        let w = weapons::get(f.weapon());
        let slot = usize::from(f.hand.min(1));
        if !f.alive
            || w.magazine == 0
            || f.reload_end != NEVER
            || f.mag[slot] >= w.magazine
            || f.spare[slot] == 0
        {
            return;
        }
        f.reload_end = now + i64::from(w.reload);
        f.burst = 0;
        if f.scoped {
            f.scoped = false;
            self.rewalk(i);
        }
    }

    fn take(&mut self, i: usize, slot: u8) {
        let now = self.t;
        let f = &mut self.fig[i];
        let has = match slot {
            0 => f.primary != NONE,
            1 => f.secondary != NONE,
            2 => true,
            _ => false,
        };
        if !f.alive || !has || f.hand == slot {
            return;
        }
        f.hand = slot;
        f.ready = now + i64::from(weapons::get(f.weapon()).draw);
        f.reload_end = NEVER;
        f.burst = 0;
        f.scoped = false;
        self.rewalk(i);
    }

    fn scope(&mut self, i: usize, on: bool) {
        let f = &mut self.fig[i];
        let on = on && f.alive && f.weapon() == weapons::SNIPER && f.reload_end == NEVER;
        if f.scoped != on {
            f.scoped = on;
            self.rewalk(i);
        }
    }

    /// Whether figure `i` may buy now.
    pub fn may_buy(&self, i: usize) -> bool {
        let f = &self.fig[i];
        let time = match self.phase {
            Phase::Freeze => true,
            Phase::Play => self.t < self.round_t0 + BUY_TIME,
            _ => false,
        };
        time && f.alive && self.the_map().may_buy(f.team, f.pos(self.t))
    }

    /// What `item` costs figure `i`, or `None` when it cannot have it.
    pub fn price(&self, i: usize, item: u8) -> Option<u16> {
        let f = &self.fig[i];
        match item {
            gear::VEST => (f.armour < FULL).then_some(gear::VEST_PRICE),
            gear::VEST_HELMET => {
                if f.armour >= FULL && f.helmet {
                    None
                } else if f.armour >= FULL {
                    Some(gear::HELMET_PRICE)
                } else {
                    Some(gear::VEST_HELMET_PRICE)
                }
            }
            1..=6 => {
                let w = weapons::get(item);
                let have = match w.slot {
                    Slot::Primary => f.primary,
                    _ => f.secondary,
                };
                (have != item).then_some(w.price)
            }
            _ => None,
        }
    }

    pub(crate) fn buy(&mut self, i: usize, item: u8) {
        if !self.may_buy(i) {
            return;
        }
        let Some(price) = self.price(i, item) else {
            return;
        };
        if self.fig[i].money < price {
            return;
        }
        let now = self.t;
        let f = &mut self.fig[i];
        f.money -= price;
        match item {
            gear::VEST => f.armour = FULL,
            gear::VEST_HELMET => {
                f.armour = FULL;
                f.helmet = true;
            }
            _ => {
                let w = weapons::get(item);
                let slot = match w.slot {
                    Slot::Primary => 0,
                    _ => 1,
                };
                if slot == 0 {
                    f.primary = item;
                } else {
                    f.secondary = item;
                }
                f.mag[slot] = w.magazine;
                f.spare[slot] = w.spare;
                f.hand = slot as u8;
                f.ready = now + i64::from(w.draw);
                f.reload_end = NEVER;
                f.burst = 0;
                f.scoped = false;
                self.rewalk(i);
            }
        }
    }

    /// Figure `i`'s player moves from `at`: the figure is taken on from
    /// the body it was then, no earlier than [`LAG`] ago or its last
    /// change of course that was not its player's. `go` is the direction,
    /// whether to move, to walk and to duck; with `jump` it leaves the
    /// ground at that moment, if it stood on it.
    fn moved(&mut self, i: usize, at: i64, go: (u8, bool, bool, bool), jump: bool) {
        let now = self.t;
        let from = at.clamp(self.fig[i].settled.max(now - LAG), now);
        // A move that the figure's memory has no room for is not taken;
        // the page says a move again when the room does not have it.
        if !self.remembers_after(i, from) {
            return;
        }
        let mut b = self.body_at(i, from);
        let may = self.may_walk();
        let f = &mut self.fig[i];
        (f.dir, f.moving, f.walking, f.duck) = go;
        f.settled = from;
        if jump && f.alive && may {
            b.jump();
        }
        self.set_course(i, from, b);
    }

    /// A pull of the trigger at `at` by figure `i`'s player. Its stamp
    /// says when the player pulled it, and shots are spaced by their
    /// stamps: each takes the weapon's time after the one before, never
    /// less, so that a page whose answers came late can catch up but none
    /// can fire faster than the weapon. A stamp counts from [`LAG`] ago at
    /// the earliest, and the shot is tested where the others were then.
    fn pulled(&mut self, i: usize, at: i64, yaw: u16, pitch: i16) {
        let now = self.t;
        let f = &self.fig[i];
        if self.phase != Phase::Play || !f.alive {
            return;
        }
        let w = weapons::get(f.weapon());
        let slot = usize::from(f.hand.min(1));
        let loaded = w.magazine == 0 || f.mag[slot] > 0;
        let stamp = at.clamp(now - LAG, now);
        let due = f.last_stamp + i64::from(w.interval);
        let spaced = stamp >= due - RATE_SLACK;
        let ready = stamp >= f.ready - RATE_SLACK;
        if !loaded || f.reload_end != NEVER || !spaced || !ready {
            return;
        }
        // Never earlier than the last shot, whatever the page's clock says.
        let at = stamp.max(f.last_shot);
        self.fire(i, at, yaw, pitch);
        // The next shot is due a whole interval after this one was due: a
        // shot let in a little early does not make the next one early.
        self.fig[i].last_stamp = stamp.max(due);
    }

    fn free_slot(&self, team: u8) -> Option<usize> {
        (0..SLOTS).find(|&i| !self.fig[i].present && i % 2 == usize::from(team))
    }

    fn seat(&mut self, i: usize, bot: bool, name: &[u8]) {
        let mut clean = [0u8; NAME];
        let n = wire::clean_name(name, &mut clean);
        let team = (i % 2) as u8;
        let f = &mut self.fig[i];
        *f = Figure::EMPTY;
        f.present = true;
        f.bot = bot;
        f.team = team;
        f.name = clean;
        f.name_len = n as u8;
        f.alive = false;
        f.mind.skill = 1;
        let t = self.t;
        let map = self.the_map();
        self.fig[i].b = self.ground().stand(map.spawn(team, i / 2), map.spawn_z);
        self.fig[i].t = t;
        self.fig[i].yaw = map.facing(team);
        self.rewalk(i);
        // A figure that comes in while the round has not begun yet stands
        // in it at once.
        if self.phase == Phase::Freeze {
            let p = self.the_map().spawn(team, i / 2);
            let face = self.the_map().facing(team);
            let f = &mut self.fig[i];
            f.alive = true;
            f.hp = FULL;
            self.place(i, p, face);
            if self.fig[i].bot {
                bot::buy(self, i);
            }
        }
    }

    fn unseat(&mut self, i: usize) {
        self.fig[i] = Figure::EMPTY;
    }

    /// Fill both teams with bots to [`TEAM`] while there are people.
    fn fill(&mut self) {
        if self.people() == 0 {
            return;
        }
        for i in 0..SLOTS {
            if !self.fig[i].present {
                let name = bot::name(i);
                self.seat(i, true, name);
                self.fig[i].mind.skill = (self.below(3) + 1) as u8;
            }
        }
    }

    /// A player comes in with `name`: its place, or `None` when the room
    /// has no place for another person. It goes to the team with fewer
    /// people, in place of one of its bots.
    pub fn join(&mut self, name: &[u8]) -> Option<usize> {
        let people = |s: &State, team: u8| {
            s.fig
                .iter()
                .filter(|f| f.present && !f.bot && f.team == team)
                .count()
        };
        let team = if people(self, 0) <= people(self, 1) {
            0
        } else {
            1
        };
        let mut order = [team, 1 - team];
        if people(self, order[0]) >= TEAM {
            order.swap(0, 1);
        }
        for team in order {
            let i = self.free_slot(team).or_else(|| {
                (0..SLOTS).find(|&i| {
                    let f = &self.fig[i];
                    f.present && f.bot && f.team == team && !f.alive
                })
            });
            let i = i.or_else(|| {
                (0..SLOTS).find(|&i| {
                    let f = &self.fig[i];
                    f.present && f.bot && f.team == team
                })
            });
            if let Some(i) = i {
                self.unseat(i);
                self.seat(i, false, name);
                self.happened(hap::JOIN, i as u8, team, 0, (0, 0, 0));
                self.fill();
                if self.phase == Phase::Lobby {
                    self.settle();
                }
                return Some(i);
            }
        }
        None
    }

    /// The player at `i` leaves; a bot takes the place while others play.
    pub fn leave(&mut self, i: usize) {
        if i >= SLOTS || !self.fig[i].present || self.fig[i].bot {
            return;
        }
        self.unseat(i);
        self.happened(hap::LEAVE, i as u8, 0, 0, (0, 0, 0));
        if self.people() == 0 {
            for k in 0..SLOTS {
                self.unseat(k);
            }
            self.enter_lobby();
        } else {
            self.fill();
        }
    }

    /// What player `i` asks for, taken at the room's present moment.
    pub fn input(&mut self, i: usize, input: Input) {
        if i >= SLOTS || !self.fig[i].present || self.fig[i].bot {
            return;
        }
        if let Some(seq) = input.seq() {
            if !newer(seq, self.fig[i].ack) {
                return;
            }
            self.fig[i].ack = seq;
        }
        match input {
            Input::Move {
                t,
                dir,
                moving,
                walking,
                duck,
                jump,
                ..
            } => self.moved(i, t, (dir, moving, walking, duck), jump),
            Input::Aim { yaw, pitch } => {
                let f = &mut self.fig[i];
                f.yaw = yaw;
                f.pitch = pitch.clamp(-trig::PITCH_MAX, trig::PITCH_MAX);
            }
            Input::Shot { t, yaw, pitch, .. } => self.pulled(i, t, yaw, pitch),
            Input::Reload { .. } => self.reload(i),
            // Each of these can change how fast the figure goes, which
            // is a new course: none is taken without room for it. The
            // page takes the room's word for what is in hand, so a
            // player whose key was not taken sees it and presses again.
            Input::Hand { slot, .. } if self.remembers_after(i, self.t) => self.take(i, slot),
            Input::Scope { on, .. } if self.remembers_after(i, self.t) => self.scope(i, on),
            Input::Buy { item, .. } if self.remembers_after(i, self.t) => self.buy(i, item),
            Input::Hand { .. } | Input::Scope { .. } | Input::Buy { .. } => {}
        }
    }

    /// The weapons in the game, for the page.
    pub fn weapons() -> &'static [weapons::Weapon] {
        &WEAPONS
    }

    /// Units in a metre.
    pub const METRE: i32 = M;
}
