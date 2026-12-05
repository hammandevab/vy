//! The rules of Arena.
//!
//! Time is whole milliseconds, and the world is defined as if it were
//! stepped once for each: [`State::tick`] is that step, and it is the
//! definition. Nothing here runs it for every millisecond, though.
//! Between two ticks at which something changes, every figure and shot
//! moves in a straight line, so [`State::advance`] works out the first
//! tick at which anything can change ([`State::next_event`]), goes
//! straight to it and runs that one tick. A room that nobody asks about
//! is not computed at all, and one that is asked after a minute of two
//! figures standing still costs a handful of ticks.
//!
//! The tests hold the two against each other: the same keys through
//! `advance` and through one `tick` per millisecond give the same state,
//! field for field.
//!
//! Integers only, no allocation, no dependencies, nothing from outside
//! but the calls: the same calls give the same world on every machine.

#![cfg_attr(not(test), no_std)]

mod bot;
pub mod geo;
pub mod wire;

#[cfg(test)]
mod review;
#[cfg(test)]
mod tests;

use geo::{Mode, FIGURE, M, P, SHOT};

/// Places in a room.
pub const SLOTS: usize = 10;
/// Shots in the air at once.
pub const MAX_SHOTS: usize = 64;
/// How many of the latest happenings a room remembers.
pub const HAPS: usize = 16;
/// Bytes of a name.
pub const NAME: usize = 12;

/// A figure's step: 6 m/s.
pub const SPEED: i32 = 384;
/// A shot's step: 22 m/s.
pub const SHOT_SPEED: i32 = 1408;
/// How long a shot flies, in ms: 27,5 m.
pub const SHOT_LIFE: i64 = 1250;
/// From one shot to the same figure's next, in ms.
pub const COOLDOWN: i64 = 300;
/// A figure's strength at the start of a round. A thousand to the point
/// the page shows, so that the ring can take a whole number each ms.
pub const FULL: i32 = 100_000;
/// What a hit takes.
pub const DAMAGE: i32 = 25_000;
/// What a ms outside the ring takes.
pub const DRAIN: i32 = 12;
/// How near the middle of a figure a shot hits.
pub const REACH: i32 = FIGURE + SHOT;

/// Before a round: everyone stands at their place.
pub const COUNTDOWN: i64 = 4_000;
/// After a round.
pub const ROUND_END: i64 = 4_000;
/// After a match.
pub const MATCH_END: i64 = 10_000;
/// Rounds in a match.
pub const ROUNDS: u8 = 5;

/// The ring's radius when a round begins: it holds the whole arena
/// wherever its middle falls.
pub const RING: i64 = 46 * M as i64;
/// How far from the middle of the arena the ring's middle may fall, on
/// each axis.
pub const RING_DRIFT: i32 = 8 * M;
/// The ring's stages: it waits, then shrinks for a time by so many units
/// a ms. 46 m to 22, to 11, to 4, to nothing.
pub const STAGES: [(i64, i64, i64); 4] = [
    (8_000, 16_000, 96),
    (8_000, 11_000, 64),
    (6_000, 8_000, 56),
    (5_000, 8_000, 32),
];

/// No tick is skipped over further than this, so that no stretch of
/// straight motion is longer than the arithmetic has room for.
const HORIZON: i64 = 30_000;

const NEVER: i64 = i64::MAX;

/// Nobody: the value of a slot that names no figure.
pub const NOBODY: u8 = 255;

/// Where the figures stand when a round begins, in tenths of a metre:
/// ten places on a circle, dealt anew for each round.
const SPAWNS: [(i32, i32); SLOTS] = [
    (195, 63),
    (120, 166),
    (0, 205),
    (-120, 166),
    (-195, 63),
    (-195, -63),
    (-120, -166),
    (0, -205),
    (120, -166),
    (195, -63),
];

fn spawn(i: usize) -> P {
    (SPAWNS[i].0 * (M / 10), SPAWNS[i].1 * (M / 10))
}

/// What a room is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    /// Fewer than two are here. Those who are run about; nothing hurts.
    Lobby = 0,
    /// A round is about to begin: everyone stands at their place.
    Countdown = 1,
    /// A round.
    Play = 2,
    /// A round is over.
    RoundEnd = 3,
    /// A match is over.
    MatchEnd = 4,
}

/// One place in the room and the figure in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figure {
    /// Someone has the place.
    pub present: bool,
    /// The rules play it.
    pub bot: bool,
    /// It takes part in the round that is on or about to begin.
    pub in_round: bool,
    /// It stands.
    pub alive: bool,
    pub name: [u8; NAME],
    pub name_len: u8,
    /// Rounds won this match.
    pub score: u8,
    /// Figures it has put out this match.
    pub outs: u8,

    /// Where it was at `t`; since then it has taken `mode`'s step each ms.
    pub p: P,
    pub t: i64,
    /// The step its player asks for.
    pub want: P,
    /// The step it tries to take: `want`, or nothing while it may not move.
    pub d: P,
    pub mode: Mode,
    /// The tick at which the walking rule chooses another mode; found
    /// ahead, and used only to know which ticks can be skipped.
    pub mode_end: i64,

    /// The way it faces and shoots.
    pub aim: (i16, i16),
    pub trigger: bool,
    /// The first tick at which it may shoot again.
    pub next_shot: i64,

    /// Its strength at `hp_t`; while `drain`, it has lost [`DRAIN`] each ms since.
    pub hp: i32,
    pub hp_t: i64,
    pub drain: bool,
    /// Who hit it last.
    pub last_hit: u8,

    /// The number of the last `Move` its player sent.
    pub ack: u16,
    /// When a bot next makes up its mind.
    pub think_at: i64,
    /// Which way round a bot circles.
    pub turn: i8,
}

impl Figure {
    const EMPTY: Figure = Figure {
        present: false,
        bot: false,
        in_round: false,
        alive: false,
        name: [0; NAME],
        name_len: 0,
        score: 0,
        outs: 0,
        p: (0, 0),
        t: 0,
        want: (0, 0),
        d: (0, 0),
        mode: Mode::Stay,
        mode_end: NEVER,
        aim: (0, 1),
        trigger: false,
        next_shot: 0,
        hp: FULL,
        hp_t: 0,
        drain: false,
        last_hit: NOBODY,
        ack: 0,
        think_at: 0,
        turn: 1,
    };

    /// The step it takes each ms.
    pub fn step(&self) -> P {
        self.mode.step(self.d)
    }

    /// Where it is at `at`, a time not before its last change of step.
    pub fn pos(&self, at: i64) -> P {
        let (s, k) = (self.step(), at - self.t);
        (
            self.p.0 + (i64::from(s.0) * k) as i32,
            self.p.1 + (i64::from(s.1) * k) as i32,
        )
    }

    /// Its strength at `at`.
    pub fn strength(&self, at: i64) -> i32 {
        if self.drain {
            (i64::from(self.hp) - i64::from(DRAIN) * (at - self.hp_t)).max(i64::from(i32::MIN))
                as i32
        } else {
            self.hp
        }
    }
}

/// A shot in the air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    pub id: u16,
    pub owner: u8,
    /// Where it was fired, and when.
    pub q: P,
    pub t0: i64,
    /// Its step.
    pub u: P,
    /// The tick at which it is spent or in a wall; found when it is
    /// fired, and used only to know which ticks can be skipped.
    pub end: i64,
}

impl Shot {
    const EMPTY: Shot = Shot {
        id: 0,
        owner: 0,
        q: (0, 0),
        t0: 0,
        u: (0, 0),
        end: 0,
    };

    pub fn pos(&self, at: i64) -> P {
        let k = at - self.t0;
        (
            self.q.0 + (i64::from(self.u.0) * k) as i32,
            self.q.1 + (i64::from(self.u.1) * k) as i32,
        )
    }
}

/// Kinds of happening.
pub mod hap {
    /// A shot of `a`'s hit `b`.
    pub const HIT: u8 = 1;
    /// `a` is out; `b` put it out, or nobody: the ring did.
    pub const OUT: u8 = 2;
    /// `a` won the round, or nobody did.
    pub const ROUND: u8 = 3;
    /// `a` won the match, or nobody alone.
    pub const MATCH: u8 = 4;
}

/// Something that happened at one moment, for the page to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hap {
    pub t: i64,
    pub kind: u8,
    pub a: u8,
    pub b: u8,
    pub at: P,
}

impl Hap {
    const EMPTY: Hap = Hap {
        t: 0,
        kind: 0,
        a: 0,
        b: 0,
        at: (0, 0),
    };
}

/// What a player asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// Run this way; (0, 0) is stand still. `seq` comes back as the
    /// view's `ack`, so the page knows which of its moves the room has.
    Move { seq: u16, d: (i16, i16) },
    /// Face this way.
    Aim(i16, i16),
    /// Hold or let go of the trigger, facing this way.
    Trigger { on: bool, aim: (i16, i16) },
    /// One more bot, if there is a place.
    AddBot,
    /// One bot fewer.
    RemoveBot,
}

/// A room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// The last tick that has been run.
    pub t: i64,
    /// Counts the times anything a page is told has changed.
    pub rev: u32,
    dirty: bool,
    rng: u64,
    pub phase: Phase,
    /// When the phase ends by itself; never, for the lobby and for play.
    pub phase_end: i64,
    /// Rounds played this match.
    pub round: u8,
    /// When the round on began.
    pub round_t0: i64,
    /// The middle of the ring.
    pub ring_c: P,
    /// Who won the last round, or the match once it is over.
    pub winner: u8,
    pub fig: [Figure; SLOTS],
    pub shots: [Shot; MAX_SHOTS],
    pub n_shots: usize,
    next_id: u16,
    /// The latest happenings, the one numbered `n` at `n % HAPS`.
    pub haps: [Hap; HAPS],
    /// How many happenings there have been.
    pub hap_seq: u32,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

/// The ring `e` ms into a round: its radius, what it loses each ms, and
/// for how many ms more it goes on so ([`i64::MAX`] once it is gone).
/// The radius is right to the end of the stretch, its last ms included.
pub fn ring_at(e: i64) -> (i64, i64, i64) {
    let mut r = RING;
    let mut e = e.max(0);
    for (hold, shrink, rate) in STAGES {
        if e < hold {
            return (r, 0, hold - e);
        }
        e -= hold;
        if e < shrink {
            return (r - rate * e, rate, shrink - e);
        }
        e -= shrink;
        r -= rate * shrink;
    }
    (r, 0, NEVER)
}

/// The radius the ring is on its way to when it is `r` and shrinking,
/// or will shrink to next when it waits: what a page draws as the next
/// ring.
pub fn ring_after(r: i64) -> i64 {
    let mut edge = RING;
    for (_, shrink, rate) in STAGES {
        edge -= rate * shrink;
        if edge < r {
            return edge;
        }
    }
    0
}

impl State {
    /// A room nobody has opened.
    pub const fn new() -> State {
        State {
            t: 0,
            rev: 1,
            dirty: false,
            rng: 0,
            phase: Phase::Lobby,
            phase_end: NEVER,
            round: 0,
            round_t0: 0,
            ring_c: (0, 0),
            winner: NOBODY,
            fig: [Figure::EMPTY; SLOTS],
            shots: [Shot::EMPTY; MAX_SHOTS],
            n_shots: 0,
            next_id: 1,
            haps: [Hap::EMPTY; HAPS],
            hap_seq: 0,
        }
    }

    /// Open the room. `seed` is all the chance it will ever have.
    pub fn open(&mut self, seed: u64) {
        *self = State::new();
        self.rng = seed;
    }

    fn rand(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 up to but not `n`.
    pub(crate) fn below(&mut self, n: u32) -> u32 {
        (((self.rand() >> 32) * u64::from(n)) >> 32) as u32
    }

    fn happened(&mut self, kind: u8, a: u8, b: u8, at: P) {
        self.haps[self.hap_seq as usize % HAPS] = Hap {
            t: self.t,
            kind,
            a,
            b,
            at,
        };
        self.hap_seq += 1;
        self.dirty = true;
    }

    fn commit(&mut self) {
        if self.dirty {
            self.dirty = false;
            self.rev = self.rev.wrapping_add(1);
        }
    }

    /// Those who have a place.
    pub fn present(&self) -> usize {
        self.fig.iter().filter(|f| f.present).count()
    }

    fn standing(&self) -> usize {
        self.fig
            .iter()
            .filter(|f| f.present && f.in_round && f.alive)
            .count()
    }

    /// The ring at `at`: radius and loss per ms. Outside a round it is
    /// whole.
    pub fn ring(&self, at: i64) -> (i64, i64, i64) {
        match self.phase {
            Phase::Play | Phase::RoundEnd => ring_at(at - self.round_t0),
            _ => (RING, 0, NEVER),
        }
    }

    fn outside(&self, p: P, at: i64) -> bool {
        let r = self.ring(at).0;
        geo::dist2(p, self.ring_c) > r * r
    }

    /// Start figure `i` afresh from where it is: it takes the step it
    /// wants if it may move, and none if it may not.
    fn rewalk(&mut self, i: usize) {
        let now = self.t;
        let may = self.phase != Phase::Countdown;
        let f = &mut self.fig[i];
        let d = if f.present && f.alive && may {
            f.want
        } else {
            (0, 0)
        };
        f.p = f.pos(now);
        f.t = now;
        f.d = d;
        f.mode = geo::choose(f.p, d);
        f.mode_end = geo::mode_ends(f.p, d, f.mode).map_or(NEVER, |j| now + j + 1);
        self.dirty = true;
    }

    /// Stand figure `i` at `p`, whole.
    fn place(&mut self, i: usize, p: P) {
        let now = self.t;
        let f = &mut self.fig[i];
        f.p = p;
        f.t = now;
        f.mode = Mode::Stay;
        f.d = (0, 0);
        f.hp = FULL;
        f.hp_t = now;
        f.drain = false;
        f.last_hit = NOBODY;
        f.next_shot = now;
        self.rewalk(i);
    }

    fn enter_lobby(&mut self) {
        self.phase = Phase::Lobby;
        self.phase_end = NEVER;
        self.round = 0;
        self.winner = NOBODY;
        for i in 0..SLOTS {
            let now = self.t;
            let f = &mut self.fig[i];
            if !f.present {
                continue;
            }
            f.score = 0;
            f.outs = 0;
            f.in_round = false;
            f.alive = true;
            f.hp = FULL;
            f.hp_t = now;
            f.drain = false;
            self.rewalk(i);
        }
        self.dirty = true;
    }

    fn start_countdown(&mut self) {
        self.phase = Phase::Countdown;
        self.phase_end = self.t + COUNTDOWN;
        self.n_shots = 0;
        let drift = RING_DRIFT as u32 * 2 + 1;
        self.ring_c = (
            self.below(drift) as i32 - RING_DRIFT,
            self.below(drift) as i32 - RING_DRIFT,
        );
        // Deal the places.
        let mut order = [0usize, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        for i in (1..SLOTS).rev() {
            let j = self.below(i as u32 + 1) as usize;
            order.swap(i, j);
        }
        let mut next = 0;
        for i in 0..SLOTS {
            if !self.fig[i].present {
                continue;
            }
            self.fig[i].in_round = true;
            self.fig[i].alive = true;
            self.place(i, spawn(order[next]));
            next += 1;
        }
        self.dirty = true;
    }

    fn start_play(&mut self) {
        self.phase = Phase::Play;
        self.phase_end = NEVER;
        self.round_t0 = self.t;
        for i in 0..SLOTS {
            if self.fig[i].present {
                self.fig[i].next_shot = self.t;
                self.rewalk(i);
            }
        }
        self.dirty = true;
    }

    fn end_round(&mut self) {
        let now = self.t;
        self.phase = Phase::RoundEnd;
        self.phase_end = now + ROUND_END;
        let mut winner = NOBODY;
        for (i, f) in self.fig.iter_mut().enumerate() {
            if !f.present {
                continue;
            }
            // The ring takes nothing after the round.
            f.hp = f.strength(now);
            f.hp_t = now;
            f.drain = false;
            if f.in_round && f.alive {
                winner = i as u8;
            }
        }
        if winner != NOBODY {
            let f = &mut self.fig[winner as usize];
            f.score = f.score.saturating_add(1);
        }
        self.winner = winner;
        let at = if winner == NOBODY {
            self.ring_c
        } else {
            self.fig[winner as usize].pos(now)
        };
        self.happened(hap::ROUND, winner, NOBODY, at);
    }

    fn end_match(&mut self) {
        self.phase = Phase::MatchEnd;
        self.phase_end = self.t + MATCH_END;
        let best = self
            .fig
            .iter()
            .filter(|f| f.present)
            .map(|f| f.score)
            .max()
            .unwrap_or(0);
        let mut top = self
            .fig
            .iter()
            .enumerate()
            .filter(|(_, f)| f.present && f.score == best);
        self.winner = match (top.next(), top.next()) {
            (Some((i, _)), None) => i as u8,
            _ => NOBODY,
        };
        self.happened(hap::MATCH, self.winner, NOBODY, self.ring_c);
    }

    /// Move the room on to the phase it should be in at this tick.
    fn settle(&mut self) {
        loop {
            let now = self.t;
            match self.phase {
                Phase::Lobby if self.present() >= 2 => self.start_countdown(),
                Phase::Countdown if now >= self.phase_end => {
                    if self.present() >= 2 {
                        self.start_play();
                    } else {
                        self.enter_lobby();
                    }
                }
                Phase::Play if self.standing() <= 1 => self.end_round(),
                Phase::RoundEnd if now >= self.phase_end => {
                    self.round += 1;
                    if self.round >= ROUNDS {
                        self.end_match();
                    } else if self.present() >= 2 {
                        self.start_countdown();
                    } else {
                        self.enter_lobby();
                    }
                }
                Phase::MatchEnd if now >= self.phase_end => self.enter_lobby(),
                _ => return,
            }
        }
    }

    fn may_fire(&self) -> bool {
        matches!(self.phase, Phase::Lobby | Phase::Play | Phase::RoundEnd)
    }

    fn fire(&mut self, i: usize) {
        let now = self.t;
        let f = &mut self.fig[i];
        f.next_shot = now + COOLDOWN;
        let u = geo::step_towards((i32::from(f.aim.0), i32::from(f.aim.1)), SHOT_SPEED);
        if u == (0, 0) || self.n_shots == MAX_SHOTS {
            return;
        }
        let q = f.pos(now);
        let wall = geo::first_blocked(q, u, 1, SHOT).map_or(NEVER, |k| now + k);
        self.shots[self.n_shots] = Shot {
            id: self.next_id,
            owner: i as u8,
            q,
            t0: now,
            u,
            end: wall.min(now + SHOT_LIFE),
        };
        self.n_shots += 1;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.dirty = true;
    }

    fn drop_shot(&mut self, at: usize) {
        self.shots.copy_within(at + 1..self.n_shots, at);
        self.n_shots -= 1;
        self.dirty = true;
    }

    /// The figure a shot at `q` hits: the nearest that stands within
    /// reach and did not fire it, the lowest place among equals.
    fn struck(&self, q: P, owner: u8, at: i64) -> Option<usize> {
        let reach = i64::from(REACH) * i64::from(REACH);
        let mut best: Option<(i64, usize)> = None;
        for (i, f) in self.fig.iter().enumerate() {
            if !f.present || !f.alive || i as u8 == owner {
                continue;
            }
            let d = geo::dist2(q, f.pos(at));
            if d <= reach && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// One millisecond. This is what the rules are; everything else in
    /// the crate is a way of not having to run it.
    ///
    /// In order: every figure takes its step, the ring finds who is
    /// outside it, every shot takes its step and hits or is spent, those
    /// with no strength left are out, those holding the trigger fire, the
    /// phase moves on, and the bots make up their minds.
    pub fn tick(&mut self) {
        let was = self.t;
        let now = was + 1;
        self.t = now;

        // Steps. A figure's mode is the walking rule's choice where it
        // stood before the step.
        for f in self.fig.iter_mut() {
            if !f.present || f.mode == Mode::Stay {
                continue;
            }
            let before = f.pos(was);
            let mode = geo::choose(before, f.d);
            if mode != f.mode {
                f.p = before;
                f.t = was;
                f.mode = mode;
                f.mode_end = geo::mode_ends(before, f.d, mode).map_or(NEVER, |j| was + j + 1);
                self.dirty = true;
            }
        }

        // The ring.
        if self.phase == Phase::Play {
            for i in 0..SLOTS {
                let f = &self.fig[i];
                if !f.present || !f.alive {
                    continue;
                }
                let out = self.outside(f.pos(now), now);
                if out != f.drain {
                    let f = &mut self.fig[i];
                    f.hp = f.strength(was);
                    f.hp_t = was;
                    f.drain = out;
                    self.dirty = true;
                }
            }
        }

        // Shots.
        let mut s = 0;
        while s < self.n_shots {
            let shot = self.shots[s];
            let q = shot.pos(now);
            if now - shot.t0 >= SHOT_LIFE || !geo::free(q, SHOT) {
                self.drop_shot(s);
                continue;
            }
            if let Some(i) = self.struck(q, shot.owner, now) {
                if self.phase == Phase::Play {
                    let f = &mut self.fig[i];
                    f.hp = f.strength(now) - DAMAGE;
                    f.hp_t = now;
                    f.last_hit = shot.owner;
                }
                self.happened(hap::HIT, shot.owner, i as u8, q);
                self.drop_shot(s);
                continue;
            }
            s += 1;
        }

        // Out.
        if self.phase == Phase::Play {
            for i in 0..SLOTS {
                let f = &self.fig[i];
                if !f.present || !f.alive || f.strength(now) > 0 {
                    continue;
                }
                // Put out by a shot when the shot was the last thing to
                // take from it, else by the ring.
                let by = if f.hp_t == now { f.last_hit } else { NOBODY };
                let at = f.pos(now);
                let f = &mut self.fig[i];
                f.hp = 0;
                f.hp_t = now;
                f.drain = false;
                f.alive = false;
                if by != NOBODY && self.fig[by as usize].present {
                    let b = &mut self.fig[by as usize];
                    b.outs = b.outs.saturating_add(1);
                }
                self.rewalk(i);
                self.happened(hap::OUT, i as u8, by, at);
            }
        }

        // Triggers.
        if self.may_fire() {
            for i in 0..SLOTS {
                let f = &self.fig[i];
                if f.present && f.alive && f.trigger && now >= f.next_shot {
                    self.fire(i);
                }
            }
        }

        self.settle();

        for i in 0..SLOTS {
            let f = &self.fig[i];
            if f.present && f.bot && now >= f.think_at {
                bot::think(self, i);
            }
        }
        self.commit();
    }

    /// The first tick after the last one run at which anything may
    /// change. Every tick before it would leave the state as it is.
    pub fn next_event(&self) -> i64 {
        let t = self.t;
        let soonest = |at: i64| at.max(t + 1);
        let mut next = t + HORIZON;
        if self.phase_end != NEVER {
            next = next.min(soonest(self.phase_end));
        }
        let (ring_r, ring_loss, ring_left) = self.ring(t);
        if ring_left != NEVER {
            next = next.min(t + ring_left);
        }
        let play = self.phase == Phase::Play;
        let fire = self.may_fire();
        for f in self.fig.iter().filter(|f| f.present) {
            if f.mode != Mode::Stay {
                next = next.min(soonest(f.mode_end));
            }
            if f.bot {
                next = next.min(soonest(f.think_at));
            }
            if !f.alive {
                continue;
            }
            if fire && f.trigger {
                next = next.min(soonest(f.next_shot));
            }
            if play && f.drain {
                // The first ms at which nothing is left.
                let left = i64::from(f.hp.max(0));
                let gone = f.hp_t + (left + i64::from(DRAIN) - 1) / i64::from(DRAIN);
                next = next.min(soonest(gone));
            }
        }
        for s in &self.shots[..self.n_shots] {
            next = next.min(soonest(s.end));
        }

        // What depends on where two moving things are: looked for only as
        // far ahead as the nearest thing found so far.
        let mut span = next - t;
        if play {
            for f in self.fig.iter().filter(|f| f.present && f.alive) {
                let p = f.pos(t);
                let dp = (p.0 - self.ring_c.0, p.1 - self.ring_c.1);
                if let Some(k) =
                    geo::first_crossing(dp, f.step(), ring_r, ring_loss, f.drain, 1, span)
                {
                    span = k;
                }
            }
        }
        for s in &self.shots[..self.n_shots] {
            let q = s.pos(t);
            for (i, f) in self.fig.iter().enumerate() {
                if !f.present || !f.alive || i as u8 == s.owner {
                    continue;
                }
                let p = f.pos(t);
                let step = f.step();
                let dp = (q.0 - p.0, q.1 - p.1);
                let du = (s.u.0 - step.0, s.u.1 - step.1);
                if let Some(k) = geo::first_within(dp, du, REACH, 1, span) {
                    span = k;
                }
            }
        }
        t + span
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

    fn free_slot(&self) -> Option<usize> {
        self.fig.iter().position(|f| !f.present)
    }

    fn seat(&mut self, i: usize, bot: bool, name: &[u8]) {
        let now = self.t;
        let mut f = Figure::EMPTY;
        f.present = true;
        f.bot = bot;
        let n = name.len().min(NAME);
        f.name[..n].copy_from_slice(&name[..n]);
        f.name_len = n as u8;
        // In the lobby it runs about at once; in a countdown it is in
        // the round about to begin; in a round it waits for the next.
        let counting = self.phase == Phase::Countdown;
        f.alive = self.phase == Phase::Lobby || counting;
        f.in_round = counting;
        f.t = now;
        f.hp_t = now;
        f.think_at = now;
        // A starting place nobody stands at.
        let taken = |s: &State, p: P| s.fig.iter().any(|g| g.present && g.pos(now) == p);
        let at = (0..SLOTS)
            .map(|k| spawn((i + k) % SLOTS))
            .find(|p| !taken(self, *p))
            .unwrap_or(spawn(i));
        self.fig[i] = f;
        self.place(i, at);
        self.dirty = true;
    }

    /// The figure at `i` is gone, and what it did goes with it: its shots
    /// in the air, and the mark it left on whoever it hit last. Whoever
    /// has the place next fired none of them.
    fn unseat(&mut self, i: usize) {
        self.fig[i] = Figure::EMPTY;
        let mut s = 0;
        while s < self.n_shots {
            if usize::from(self.shots[s].owner) == i {
                self.drop_shot(s);
            } else {
                s += 1;
            }
        }
        for f in &mut self.fig {
            if usize::from(f.last_hit) == i {
                f.last_hit = NOBODY;
            }
        }
        self.dirty = true;
    }

    /// A player comes in at the tick last run. Its place, or `None` when
    /// every place is a player's. A bot gives up its place for a player.
    pub fn join(&mut self, name: &[u8]) -> Option<usize> {
        let i = match self.free_slot() {
            Some(i) => i,
            None => {
                // A bot gives up its place, and rather one that does not
                // stand in a round than one that does.
                let playing = self.phase == Phase::Play;
                let standing = |f: &Figure| playing && f.alive && f.in_round;
                let i = self
                    .fig
                    .iter()
                    .rposition(|f| f.bot && !standing(f))
                    .or_else(|| self.fig.iter().rposition(|f| f.bot))?;
                self.unseat(i);
                i
            }
        };
        let mut clean = [0u8; NAME];
        let n = wire::clean_name(name, &mut clean);
        if n == 0 {
            let fallback = b"Spelare";
            self.seat(i, false, fallback);
        } else {
            self.seat(i, false, &clean[..n]);
        }
        self.settle();
        self.commit();
        Some(i)
    }

    /// The player at `i` leaves at the tick last run.
    pub fn leave(&mut self, i: usize) {
        if i < SLOTS && self.fig[i].present {
            self.unseat(i);
            self.settle();
            self.commit();
        }
    }

    pub(crate) fn set_want(&mut self, i: usize, d: (i16, i16)) {
        let want = geo::step_towards((i32::from(d.0), i32::from(d.1)), SPEED);
        if want != self.fig[i].want {
            self.fig[i].want = want;
            self.rewalk(i);
        }
    }

    pub(crate) fn set_aim(&mut self, i: usize, aim: (i16, i16)) {
        if aim != (0, 0) && aim != self.fig[i].aim {
            self.fig[i].aim = aim;
            self.dirty = true;
        }
    }

    pub(crate) fn set_trigger(&mut self, i: usize, on: bool) {
        if on != self.fig[i].trigger {
            self.fig[i].trigger = on;
            self.dirty = true;
        }
    }

    /// What the player at `i` asks for, at the tick last run.
    pub fn input(&mut self, i: usize, input: Input) {
        if i >= SLOTS || !self.fig[i].present || self.fig[i].bot {
            return;
        }
        match input {
            Input::Move { seq, d } => {
                self.fig[i].ack = seq;
                self.set_want(i, d);
            }
            Input::Aim(x, y) => self.set_aim(i, (x, y)),
            Input::Trigger { on, aim } => {
                self.set_aim(i, aim);
                self.set_trigger(i, on);
            }
            Input::AddBot => {
                if let Some(b) = self.free_slot() {
                    let name = bot::name(b);
                    self.seat(b, true, name);
                    self.fig[b].think_at = self.t + 1;
                    self.settle();
                }
            }
            Input::RemoveBot => {
                // One that stands in a round is not taken out of it by a
                // key: that would be a way to decide the round.
                let playing = self.phase == Phase::Play;
                let standing = |f: &Figure| playing && f.alive && f.in_round;
                if let Some(b) = self.fig.iter().rposition(|f| f.bot && !standing(f)) {
                    self.unseat(b);
                    self.settle();
                }
            }
        }
        self.commit();
    }
}
