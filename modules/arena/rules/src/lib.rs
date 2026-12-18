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
pub mod byn;
pub mod drops;
pub mod faction;
pub mod fjallet;
pub mod flag;
pub mod geo;
pub mod lavinen;
pub mod maps;
pub mod motion;
pub mod nade;
pub mod nav;
pub mod race;
mod race_bot;
pub mod ride;
pub mod shot;
pub mod staden;
pub mod storm;
pub mod trig;
pub mod virveln;
pub mod ways;
mod ways_fjallet;
mod ways_staden;
pub mod weapons;
pub mod wire;

#[cfg(test)]
mod review;
#[cfg(test)]
mod review_0061;
#[cfg(test)]
mod review_0063;
#[cfg(test)]
mod review_0064;
#[cfg(test)]
mod review_0072;
#[cfg(test)]
mod review_0074;
#[cfg(test)]
mod review_0082;
#[cfg(test)]
mod review_0086;
#[cfg(test)]
mod review_0087;
#[cfg(test)]
mod review_0088;
#[cfg(test)]
mod review_0090;
#[cfg(test)]
mod review_0092;
#[cfg(test)]
mod review_0094;
#[cfg(test)]
mod review_0095;
#[cfg(test)]
mod review_0096;
#[cfg(test)]
mod review_0097;
#[cfg(test)]
mod review_0100;
#[cfg(test)]
mod review_0101;
#[cfg(test)]
mod review_0102;
#[cfg(test)]
mod review_0103;
#[cfg(test)]
mod review_0104;
#[cfg(test)]
mod review_0106;
#[cfg(test)]
mod review_0107;
#[cfg(test)]
mod review_0108;
#[cfg(test)]
mod review_0110;
#[cfg(test)]
mod review_0112;
#[cfg(test)]
mod review_0117;
#[cfg(test)]
mod review_0121;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests10;
#[cfg(test)]
mod tests11;
#[cfg(test)]
mod tests12;
#[cfg(test)]
mod tests14;
#[cfg(test)]
mod tests18;
#[cfg(test)]
mod tests19;
#[cfg(test)]
mod tests2;
#[cfg(test)]
mod tests20;
#[cfg(test)]
mod tests22;
#[cfg(test)]
mod tests23;
#[cfg(test)]
mod tests24;
#[cfg(test)]
mod tests25;
#[cfg(test)]
mod tests26;
#[cfg(test)]
mod tests27;
#[cfg(test)]
mod tests28;
#[cfg(test)]
mod tests29;
#[cfg(test)]
mod tests3;
#[cfg(test)]
mod tests30;
#[cfg(test)]
mod tests31;
#[cfg(test)]
mod tests32;
#[cfg(test)]
mod tests33;
#[cfg(test)]
mod tests34;
#[cfg(test)]
mod tests4;
#[cfg(test)]
mod tests5;
#[cfg(test)]
mod tests6;
#[cfg(test)]
mod tests7;
#[cfg(test)]
mod tests8;
#[cfg(test)]
mod tests9;
#[cfg(test)]
mod tests_ride;

use geo::{Body, Ground, Solid, Want, M, P};
use maps::Map;
use shot::{Frac, Zone, V};
use weapons::{gear, Slot, NONE, WEAPONS};

/// Places in a room: two teams of [`TEAM`], and two more for the race,
/// whose six bikes have two each (Arena 32); the other games leave the
/// last two empty.
pub const SLOTS: usize = 12;
/// Places in a team.
pub const TEAM: usize = 5;
/// The places of a room of two teams: every game but the race.
pub const SIDES: usize = 2 * TEAM;

/// How many people a room of `game` takes (`mode`): two in the game of
/// the flag, twelve in a race, ten else.
pub const fn places_of(game: u8) -> usize {
    match game {
        mode::FLAG => 2 * flag::PLACES,
        mode::RACE => SLOTS,
        _ => SIDES,
    }
}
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
/// The most other figures a course has in its way ([`Blocks`]).
pub const BLOCKS: usize = 3;
/// Another figure whose middle is this near along the floor when a
/// course begins is in its way.
pub const BLOCK_NEAR: i64 = 2 * M as i64;
/// A course with others in its way is taken afresh this often while it
/// or they move; each holds the room they take until then.
pub const BLOCK_EVERY: i64 = 100;
/// Half the width of a figure as another meets it: the middles of two
/// figures side by side are this and [`geo::FIGURE`] apart.
pub const BLOCK_HALF: i32 = 25 * M / 100;
/// The host starts a match (afresh, or with another setup) at most this
/// often, in ms, after the first [`NEW_MATCHES`] in a row: each takes the
/// bots' ways to be worked out, and a page could ask for many in one
/// question (granskning 0064, fynd 2). A setup asked for sooner waits;
/// a restart asked for sooner is not taken.
pub const NEW_MATCH_EVERY: i64 = 1_000;
/// How many matches the host may start one after another.
pub const NEW_MATCHES: i64 = 2;
/// A course is taken afresh for another's change at most this often, in
/// ms, and only with room to spare in its memory: the moves of its
/// player come first.
pub const BLOCK_SOON: i64 = 50;
/// The courses a figure's memory keeps free for its player's moves.
const BLOCK_SPARE: usize = 6;
/// No figure on foot goes faster along the floor than this, in units a
/// ms (one on a bike goes `weapons::BIKE_SPEED`).
pub const FASTEST: i64 = 400;
/// A figure is lifted onto another that rises under its feet by this
/// much at most: one that stands up from ducking.
pub const LIFT: i32 = 60 * M / 100;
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
/// Rounds a team needs to win the match: the best of nineteen (the owner,
/// 15 December; five before Arena 26).
pub const WIN: u8 = 10;

pub const START_MONEY: u16 = 800;
pub const MAX_MONEY: u16 = 16_000;
pub const WIN_MONEY: u16 = 3_250;
pub const LOSS_MONEY: u16 = 1_400;
pub const LOSS_STEP: u16 = 500;
pub const LOSS_MAX: u16 = 3_400;

/// Full strength.
pub const FULL: u8 = 100;
/// Friendly fire: a shot or a blow takes this part (in hundredths) of
/// the health and armour it would take from the other team from one's
/// own team, and a grenade [`TEAM_HARM_NADE`].
pub const TEAM_HARM: u8 = 33;
pub const TEAM_HARM_NADE: u8 = 85;
/// How far off a knife's blow a figure may be and still be struck: the
/// cosine of the angle, in 1000ths (about 32 degrees).
pub const KNIFE_CONE: i64 = 850;
/// What putting out one of one's own team costs.
pub const TEAM_KILL_COST: u16 = 300;
/// A shot passes a teammate whose middle is nearer the shooter's eye
/// along the floor than this: two bodies' width. The two stand in each
/// other, and the shot begins inside him.
pub const MATE_ROOM: i64 = 2 * shot::BODY_R;

/// `hp` taken from one's own team: `part` hundredths of it, and at least
/// one when there was any.
pub(crate) fn team_harm(hp: u8, part: u8) -> u8 {
    if hp == 0 {
        0
    } else {
        ((u16::from(hp) * u16::from(part) / 100) as u8).max(1)
    }
}

/// The games a room can play.
pub mod mode {
    /// The team that puts the other out wins the round.
    pub const OUT: u8 = 0;
    /// One team attacks and one defends, in turn: the attackers win the
    /// round by holding one of the map's two zones for [`super::HOLD`],
    /// or by putting the defenders out; the defenders by putting the
    /// attackers out or lasting the round.
    pub const ZONES: u8 = 1;
    /// Everyone is on their own, on a large map: they wake in different
    /// places with a knife, find weapons where they lie, and the last one
    /// standing wins; a ring closes in on them and harms those outside it
    /// (`crate::storm`).
    pub const LAST: u8 = 2;
    /// One against one (Arena 26): the flag stands in the middle of a
    /// small map, and the one who takes it to its own start wins the
    /// round; one put out comes back at its start a while after. Four
    /// rounds of seven win.
    pub const FLAG: u8 = 3;
    /// The race (Arena 32, `crate::race`): six bikes, a rider and a
    /// passenger on each, ride eight laps; the first over the line wins.
    pub const RACE: u8 = 4;
}

/// A round of the zone game lasts this long, unless a zone is being
/// taken when it ends: then it goes on until that is over.
pub const ROUND_TIME_ZONES: i64 = 120_000;
/// And no longer than this past its time: a zone taken from nothing is
/// held within it, and two teams that take turns at the zones do not
/// keep a round going for ever.
pub const OVERTIME: i64 = 30_000;
/// How long a zone must be held, in ms of holding.
pub const HOLD: i32 = 25_000;
/// The zones are looked at this often. A zone with attackers and no
/// defender in it gains a beat each time; one with nobody of the
/// attackers loses [`ZONE_DRAIN`], or [`ZONE_RETAKE`] with a defender
/// standing in it; one with both in it stays.
pub const ZONE_BEAT: i64 = 100;
pub const ZONE_DRAIN: i32 = 50;
pub const ZONE_RETAKE: i32 = 200;

/// `Setup::map` for the maps each in turn.
pub const ANY_MAP: u8 = 255;

/// What a room plays: its host's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    /// A game of [`mode`].
    pub mode: u8,
    /// The map, or [`ANY_MAP`].
    pub map: u8,
    /// How good the bots are: 0 easy, 1 as most people, 2 hard.
    pub bots: u8,
    /// Whether bots fill the teams.
    pub fill: bool,
    /// Whether a player who is out may take over a bot of its team that
    /// stands (`Input::Take`).
    pub takeover: bool,
}

impl Setup {
    /// What a room plays until its host says otherwise.
    pub const DEFAULT: Setup = Setup {
        mode: mode::OUT,
        map: ANY_MAP,
        bots: 1,
        fill: true,
        takeover: true,
    };

    /// The default setup on `map`, of a game played there: the game where
    /// one team puts the other out, where it is.
    pub fn on(map: u8) -> Setup {
        let m = maps::get(map);
        let mode = if m.plays(mode::OUT) {
            mode::OUT
        } else if m.plays(mode::ZONES) {
            mode::ZONES
        } else if m.plays(mode::FLAG) {
            mode::FLAG
        } else if m.plays(mode::RACE) {
            mode::RACE
        } else {
            mode::LAST
        };
        Setup {
            mode,
            map,
            ..Setup::DEFAULT
        }
    }

    /// The same with everything that is not a choice made one.
    pub fn clean(self) -> Setup {
        let game = if matches!(
            self.mode,
            mode::ZONES | mode::LAST | mode::FLAG | mode::RACE
        ) {
            self.mode
        } else {
            mode::OUT
        };
        Setup {
            mode: game,
            // A map of the game, or each in turn.
            map: match maps::MAPS.get(usize::from(self.map)) {
                Some(m) if m.plays(game) => self.map,
                _ => ANY_MAP,
            },
            bots: self.bots.min(2),
            // Every seat of a race is ridden: bots fill those nobody has.
            fill: self.fill || game == mode::RACE,
            takeover: self.takeover,
        }
    }
}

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

/// A figure's course from one moment: the body it was then, what its
/// player wanted of it and the others in its way; the ground takes it
/// from there ([`geo::Ground::walk`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Course {
    pub t: i64,
    pub b: Body,
    pub w: Want,
    pub blocks: Blocks,
}

impl Course {
    pub const EMPTY: Course = Course {
        t: 0,
        b: Body::REST,
        w: Want::NOTHING,
        blocks: Blocks::NONE,
    };

    /// Its ground: the map's and the others in its way.
    pub fn ground<'a>(&'a self, map: &Ground<'a>) -> Ground<'a> {
        map.with(self.blocks.solids())
    }
}

/// The other figures in a course's way, nearest first: each as a box
/// that holds it from the course's moment to [`BLOCK_EVERY`] after, as
/// it was going then. Nobody walks through another, and one can stand on
/// another's head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocks {
    pub n: u8,
    pub s: [Solid; BLOCKS],
    /// Who each is: the room's to know, not the page's.
    pub who: [u8; BLOCKS],
}

impl Blocks {
    pub const NONE: Blocks = Blocks {
        n: 0,
        s: [Solid::EMPTY; BLOCKS],
        who: [NOBODY; BLOCKS],
    };

    pub fn solids(&self) -> &[Solid] {
        &self.s[..usize::from(self.n).min(BLOCKS)]
    }

    pub fn has(&self, j: usize) -> bool {
        self.who[..usize::from(self.n).min(BLOCKS)]
            .iter()
            .any(|&w| usize::from(w) == j)
    }

    pub fn push(&mut self, s: Solid, who: u8) {
        let k = usize::from(self.n);
        if k < BLOCKS {
            self.s[k] = s;
            self.who[k] = who;
            self.n += 1;
        }
    }
}

/// The box a figure that is the body `b` takes as another meets it.
pub fn block_of(b: &Body) -> Solid {
    Solid {
        x0: b.p.0 - BLOCK_HALF,
        y0: b.p.1 - BLOCK_HALF,
        x1: b.p.0 + BLOCK_HALF,
        y1: b.p.1 + BLOCK_HALF,
        z0: b.z,
        z1: b.z + b.height(),
        look: 0,
    }
}

/// The smallest box that holds both.
fn union(s: Solid, t: Solid) -> Solid {
    Solid {
        x0: s.x0.min(t.x0),
        y0: s.y0.min(t.y0),
        z0: s.z0.min(t.z0),
        x1: s.x1.max(t.x1),
        y1: s.y1.max(t.y1),
        z1: s.z1.max(t.z1),
        look: 0,
    }
}

/// The box a figure that is the body `a`, on the course `c`, takes from
/// then to [`BLOCK_EVERY`] after as it goes: where it is at each of
/// [`SWEEP_STEPS`] moments, its course walked on, and each box about it.
/// So it holds a jump's top and a figure standing up from ducking. It is
/// walked by at most [`SWEEP_RUNS`] stretches of steps that are alike
/// ([`geo::Ground::run`]), the first `run` when it is known; past them
/// the last goes on as it went (granskning 0063, fynd 1: one sliding
/// along another took a stretch of a step or two at a time).
pub fn sweep(map: &Ground<'_>, a: Body, c: &Course, run: Option<geo::Run>) -> Solid {
    let mut s = block_of(&a);
    // One that stands, as it is, stays as it is: nothing to walk
    // (granskning 0063, fynd 1).
    if !a.air && c.w.d == [(0, 0); 2] && c.w.duck == a.ducked {
        return s;
    }
    let every = BLOCK_EVERY / SWEEP_STEPS as i64;
    let ground = c.ground(map);
    let (mut b, mut t) = (a, 0);
    let mut stretch = run.unwrap_or_else(|| ground.run(&b, &c.w));
    let mut runs = 1;
    for k in 1..=SWEEP_STEPS as i64 {
        let to = every * k;
        while t < to {
            let left = to - t;
            if stretch.n >= left || runs >= SWEEP_RUNS {
                b = b.on(stretch.s, stretch.vz, left);
                stretch.n = stretch.n.saturating_sub(left);
                t = to;
            } else {
                b = b.on(stretch.s, stretch.vz, stretch.n);
                t += stretch.n;
                ground.step(&mut b, &c.w);
                t += 1;
                stretch = ground.run(&b, &c.w);
                runs += 1;
            }
        }
        s = union(s, block_of(&b));
    }
    s
}

/// The most stretches of steps a [`sweep`] finds.
const SWEEP_RUNS: usize = 3;

/// Where a figure is looked at on its way in a [`sweep`]: each half of
/// [`BLOCK_EVERY`]. A jump's top lies within a few centimetres of one of
/// them.
const SWEEP_STEPS: usize = 2;

/// Another figure as [`blocks_among`] has it: who it is, its body at the
/// moment a course begins, its course then, what is known of its steps
/// from that body on ([`sweep`]), and, for a course that begins in the
/// past, the box of where it has been since and goes next.
pub type Other = (u8, Body, Course, Option<geo::Run>, Option<Solid>);

/// The others in the way of a figure that is the body `b`: of `others`,
/// each standing figure with who it is, its body at the same moment, its
/// course then, what is known of its next steps ([`sweep`]) and, for a
/// course that begins in the past, the box of where it has been since and
/// goes next (it is in the way too), the nearest few whose middles are within
/// [`BLOCK_NEAR`] along the floor, each as its [`sweep`]; at most
/// [`BLOCKS`] boxes. Not one that stands on its head: that one goes up
/// with it. Of one it is already in, only what lies beyond it the way it
/// wants to go, `w` ([`beyond`]): the two can part, and neither goes
/// further in. Unless `b` stands and that one has risen under its feet by
/// [`LIFT`] at most: then `b` is lifted onto it. The room's rule, and the
/// page's for its own figure.
pub fn blocks_among(map: &Ground<'_>, b: &mut Body, w: &Want, others: &[Other]) -> Blocks {
    let mut out = Blocks::NONE;
    // The near ones by how near, each found where it is in `others`; its
    // sweep is walked only when it comes to be asked (granskning 0063,
    // fynd 1).
    let mut near = [(i64::MAX, 0usize); SLOTS];
    let mut n = 0;
    let h = b.height();
    let reach = i64::from(geo::FIGURE + BLOCK_HALF);
    for (at, &(_, a, _, _, later)) in others.iter().take(SLOTS).enumerate() {
        // How near: where it is, or where it is later if that is nearer.
        let far = |q: P| {
            let (dx, dy) = (
                i64::from(q.0) - i64::from(b.p.0),
                i64::from(q.1) - i64::from(b.p.1),
            );
            if dx.abs() > BLOCK_NEAR || dy.abs() > BLOCK_NEAR {
                i64::MAX
            } else {
                geo::isqrt(dx * dx + dy * dy)
            }
        };
        let d =
            far(a.p).min(later.map_or(i64::MAX, |l| far(((l.x0 + l.x1) / 2, (l.y0 + l.y1) / 2))));
        if d > BLOCK_NEAR {
            continue;
        }
        let (dx, dy) = (
            i64::from(a.p.0) - i64::from(b.p.0),
            i64::from(a.p.1) - i64::from(b.p.1),
        );
        // On its head: over it, its feet no lower than its head.
        if a.z >= b.z + h && dx.abs() < reach && dy.abs() < reach {
            continue;
        }
        let mut k = n;
        while k > 0 && near[k - 1].0 > d {
            near[k] = near[k - 1];
            k -= 1;
        }
        near[k] = (d, at);
        n += 1;
    }
    for &(_, at) in near.iter().take(n) {
        if usize::from(out.n) == BLOCKS {
            break;
        }
        let (j, a, ref c, run, later) = others[at];
        let grounded = !a.air;
        let mut s = sweep(map, a, c, run);
        if let Some(l) = later {
            s = union(s, l);
        }
        // Nobody stands on another in a yard where a team begins: from a
        // head the other yard is seen (granskning 0063, fynd 5). There a
        // figure is in the way as high as it need be.
        if map.in_yard(a.p) {
            s.z1 = s.z1.max(a.z + 3 * geo::STAND);
        }
        if touches(&s, b) {
            let mut both = out;
            both.push(s, j);
            let up = s.z1;
            // Lifted only by one that stands on the ground and rises
            // under the feet, as one standing up from ducking: not by a
            // jump (granskning 0063, fynd 5).
            if grounded
                && !b.air
                && up > b.z
                && up - b.z <= LIFT
                && map.with(both.solids()).fits(b.p, up, h)
            {
                b.z = up;
                b.air = false;
                b.vz = 0;
            } else {
                // Of what it is in, what lies beyond it the way it goes:
                // a box for each way along the floor, that it only
                // touches. It goes no further in, and away as it likes
                // (granskning 0063, fynd 2).
                for part in beyond(s, b.p, w) {
                    if usize::from(out.n) < BLOCKS {
                        out.push(part, j);
                    }
                }
                continue;
            }
        }
        out.push(s, j);
    }
    out
}

/// Whether the box `s` is in the way of the body `b`: over its square
/// and between a step over its feet and its head.
fn touches(s: &Solid, b: &Body) -> bool {
    let r = geo::FIGURE;
    s.x0 < b.p.0 + r
        && s.x1 > b.p.0 - r
        && s.y0 < b.p.1 + r
        && s.y1 > b.p.1 - r
        && s.z0 < b.z + b.height()
        && s.z1 > b.z + geo::STEP
}

/// Of the box `s`, which a figure whose middle is at `p` is in, the
/// parts beyond the figure along the floor the ways `w` goes, at most
/// one along x and one along y: each that the figure only touches.
fn beyond(s: Solid, p: P, w: &Want) -> impl Iterator<Item = Solid> {
    let r = geo::FIGURE;
    let d = if w.d[0] != (0, 0) { w.d[0] } else { w.d[1] };
    let along_x = match d.0.signum() {
        -1 if s.x0 < p.0 - r => Some(Solid {
            x1: s.x1.min(p.0 - r),
            ..s
        }),
        1 if s.x1 > p.0 + r => Some(Solid {
            x0: s.x0.max(p.0 + r),
            ..s
        }),
        _ => None,
    };
    let along_y = match d.1.signum() {
        -1 if s.y0 < p.1 - r => Some(Solid {
            y1: s.y1.min(p.1 - r),
            ..s
        }),
        1 if s.y1 > p.1 + r => Some(Solid {
            y0: s.y0.max(p.1 + r),
            ..s
        }),
        _ => None,
    };
    along_x.into_iter().chain(along_y)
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
    /// The zone it goes to in the zone game, and where about its middle
    /// it stands: an eighth of a turn for each number.
    pub zone: u8,
    pub post: u8,
    /// Where everyone is on their own: the place of the map's ways it is
    /// going to when it has nothing better to do (`ways::Ways`).
    pub way: u16,
    /// The spot it last went to by the ways, and the place of the ways
    /// nearest that spot (`u16::MAX` none yet): the same spot asks for
    /// no search of the places again.
    pub aim: (i32, i32, i32),
    pub aim_place: u16,
    /// The place of the ways it is making for (`u16::MAX` none), and one
    /// it got stuck making for, passed over until it is at a place.
    pub heading: u16,
    pub avoid: u16,
    /// Where everyone is on their own: where it was a while ago and since
    /// when it has gone about near there; and the place it gave up on,
    /// until when. One that goes about near one place for a while, moving,
    /// gives up on what it makes for (the owner, 14 December: bots ran
    /// the same way back and forth, under a weapon on a floor they found
    /// no way up to).
    pub track: (i32, i32, i32),
    pub track_t: i64,
    pub gave_up: (i32, i32),
    pub gave_up_until: i64,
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
        zone: 0,
        post: 0,
        way: 0,
        aim: (0, 0, 0),
        aim_place: u16::MAX,
        heading: u16::MAX,
        avoid: u16::MAX,
        track: (0, 0, i32::MIN),
        track_t: 0,
        gave_up: (0, 0),
        gave_up_until: 0,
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
    /// Those of the other team it helped put out this match: by taking
    /// more than [`ASSIST_HP`] of their health in the round, or by
    /// blinding them for the one who did (`State::put_out`).
    pub assists: u8,
    /// What it has done this round and this match, for the score table
    /// and the round's most valuable player: the health it took from the
    /// other team, those it put out this round, and how long it stood in
    /// a zone that was being taken, in ms.
    pub dmg_round: u16,
    pub dmg_match: u16,
    pub kills_round: u8,
    pub zone_round: u16,
    /// Rounds of this match it was the most valuable player of.
    pub mvps: u8,
    /// The health its grenades took from the other team this round and
    /// this match (counted in `dmg_round` and `dmg_match` too).
    pub nade_round: u16,
    pub nade_match: u16,
    /// The make of its knife (`weapons::blade`): the one every figure
    /// has, or the last it bought, kept from round to round.
    pub blade: u8,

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
    /// Its player asks it to sprint (Arena 20), and how it runs: its
    /// breath, and whether it sprints or slides.
    pub sprint: bool,
    pub motion: motion::Motion,
    /// Its latest courses, the newest at `hist_at`.
    pub hist: [Course; HIST],
    pub hist_at: u8,
    pub hist_len: u8,
    /// No move of its player may reach back before this.
    pub settled: i64,
    /// When its course is next taken afresh for the others about it
    /// ([`Blocks`]).
    pub renew_at: i64,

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
    /// The barricade it is building, by its number, or [`NO_BUILD`]; and
    /// when it began (Arena 22).
    pub build: u8,
    pub build_t0: i64,
    /// When its faction's ability is ready again, and when it was last
    /// used (Arena 23).
    pub ability_ready: i64,
    pub ability_t: i64,
    /// Until when a war cry makes it tougher, and until when the other
    /// team's scan shows it through walls (Arena 23).
    pub tough_until: i64,
    pub scanned_until: i64,
    /// When a bike last ran into it (`ride::RAM_AGAIN`); and how fast it
    /// went before it was stopped on a bike, while that is to be looked
    /// at (`ride::stopped`), else none.
    pub rammed: i64,
    pub ram_step: P,
    /// The game of the flag (Arena 26): when a figure put out comes back,
    /// and the weapons it comes back with (`flag`).
    pub back_at: i64,
    pub kit: [u8; 2],
    /// Explosive carried (Arena 27): none or one.
    pub c4: u8,
    /// How many times its building has waited for somebody in the way
    /// (granskning 0095, fynd 1).
    pub build_waits: u8,
    /// Shots in the burst it fires, and when the last of them was fired.
    pub burst: u8,
    pub last_shot: i64,
    /// Whether that shot was a quiet one (`weapons::quiet`): a mage hears
    /// the shot, not what is in hand after it (granskning 0102, fynd 7).
    pub quiet: bool,
    /// Every shot it has fired: which way each strays.
    pub shots: u16,
    /// The time its player's page stamped the last shot with: shots are
    /// spaced by their stamps, whatever the network did to them.
    pub last_stamp: i64,
    /// How long after the last pull the next is due, and of which weapon
    /// that pull was: the knife's heavy blow is followed by its whole
    /// second, whatever comes after it.
    pub gap: u16,
    pub gap_of: u8,
    /// A bot holds the trigger.
    pub trigger: bool,

    /// The number of the last input of its player the room has taken.
    pub ack: u16,
    pub mind: Mind,

    /// The grenades it carries, one of each at most (`weapons::nade`).
    pub nades: [u8; nade::KINDS],
    /// It was blinded at `blind_t` and sees again at `blind`.
    pub blind_t: i64,
    pub blind: i64,
    /// Whose grenade blinded it last.
    pub blind_by: u8,
    /// The number it came in with: the person with the lowest is the
    /// room's host.
    pub since: u32,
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
        assists: 0,
        dmg_round: 0,
        dmg_match: 0,
        kills_round: 0,
        zone_round: 0,
        mvps: 0,
        nade_round: 0,
        nade_match: 0,
        blade: 0,
        b: Body::REST,
        t: 0,
        want: Want::NOTHING,
        run: ((0, 0), 0),
        run_end: NEVER,
        dir: 0,
        moving: false,
        walking: false,
        duck: false,
        sprint: false,
        motion: motion::Motion::REST,
        hist: [Course::EMPTY; HIST],
        hist_at: 0,
        hist_len: 0,
        settled: 0,
        renew_at: NEVER,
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
        build: NO_BUILD,
        build_t0: NEVER,
        build_waits: 0,
        ability_ready: NEVER,
        ability_t: i64::MIN / 2,
        tough_until: i64::MIN / 2,
        scanned_until: i64::MIN / 2,
        rammed: i64::MIN / 2,
        ram_step: (0, 0),
        back_at: NEVER,
        kit: [NONE, weapons::PISTOL],
        c4: 0,
        burst: 0,
        last_shot: i64::MIN / 2,
        quiet: false,
        shots: 0,
        last_stamp: i64::MIN / 2,
        gap: 0,
        gap_of: weapons::NONE,
        trigger: false,
        ack: 0,
        mind: Mind::EMPTY,
        nades: [0; nade::KINDS],
        blind_t: 0,
        blind: 0,
        blind_by: NOBODY,
        since: 0,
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

    /// The weapon in its hand; with a grenade in hand it goes as with
    /// the knife.
    pub fn weapon(&self) -> u8 {
        match self.hand {
            0 => self.primary,
            1 => self.secondary,
            h if weapons::rides(h) => weapons::BIKE,
            _ => weapons::KNIFE,
        }
    }

    /// Whether it rides a bike (Arena 19).
    pub fn riding(&self) -> bool {
        weapons::rides(self.hand)
    }

    /// The slot it takes in hand when what it held is gone: the long
    /// weapon, else the pistol, else the knife (granskning 0055, fynd 3).
    pub fn armed_hand(&self) -> u8 {
        if self.primary != NONE {
            0
        } else if self.secondary != NONE {
            1
        } else {
            Slot::Knife as u8
        }
    }

    /// The grenade in its hand, if that is what it holds.
    pub fn nade_in_hand(&self) -> Option<u8> {
        let k = self.hand.checked_sub(weapons::nade::SLOT)?;
        (usize::from(k) < nade::KINDS).then_some(k)
    }

    /// Its newest course.
    pub fn course(&self) -> Course {
        self.hist[usize::from(self.hist_at)]
    }

    /// The course it was on at `at`, as far back as it remembers.
    pub(crate) fn course_at(&self, at: i64) -> Course {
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
    // On a bike, walking is riding slowly.
    if w == weapons::BIKE {
        return if walking {
            weapons::BIKE_SPEED / 2
        } else {
            weapons::BIKE_SPEED
        };
    }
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
    // Nobody ducks on a bike.
    let duck = duck && w != weapons::BIKE;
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
    /// `a` put out `b` with weapon `c`, where `at.0` and `at.1` say; `at.2`
    /// says how and who helped (`super::out`).
    pub const OUT: u8 = 2;
    /// Team `a` won the round, or nobody did; `b` is why: 0 the other team
    /// is out, 1 the time ran out; `c` is the round's most valuable
    /// player, or [`NOBODY`] (`State::mvp`).
    pub const ROUND: u8 = 3;
    /// Team `a` won the match.
    pub const MATCH: u8 = 4;
    /// `a` came in, to team `b`.
    pub const JOIN: u8 = 5;
    /// `a` left.
    pub const LEAVE: u8 = 6;
    /// `a` hit `b` for `c` points; `at` is where.
    pub const HIT: u8 = 7;
    /// `a` threw a grenade of kind `b` from `at`.
    pub const THROW: u8 = 8;
    /// A grenade of kind `b`, thrown by `a`, went off at `at`.
    pub const BANG: u8 = 9;
    /// The host `a` chose what the room plays: a new match begins.
    pub const SETUP: u8 = 10;
    /// Player `a`, who was out, took over the bot `b`, at `at`.
    pub const TAKE: u8 = 11;
    /// `a`, the host, started the match afresh.
    pub const RESTART: u8 = 12;
    /// What can break broke (Arena 22): number `a` of the map's
    /// (`Map::break_ids`), of look `c`, whose middle is `at`.
    pub const BROKE: u8 = 13;
    /// Barricade number `a` was built by `b`, of look `c`, its middle at
    /// `at` (Arena 22).
    pub const BUILT: u8 = 14;
    /// A figure (`a`) used its faction's (`b`) ability, where it stood
    /// (Arena 23).
    pub const ABILITY: u8 = 15;
    /// Something happened to the flag (Arena 26): `b` says what
    /// (`flag::what`), `a` by whom, or [`NOBODY`] for the flag gone back
    /// by itself; `at` is where.
    pub const FLAG: u8 = 16;
    /// Something happened in a race (Arena 32): `b` says what
    /// (`race::what`), and `a` and `c` as it says.
    pub const RACE: u8 = 17;
}

/// What a grenade bursting takes of what breaks near it, and a fire of
/// napalm each beat of the wood in it (Arena 22).
pub const WALL_BURST: u16 = 400;
pub const WALL_FIRE: u16 = 12;
/// What part of a shot's and of a grenade's harm a barricade takes: a
/// tenth and a quarter (Arena 27; the owner, 15 December: "it only takes
/// a couple of shots and you are past"). Explosive breaks it.
pub const BARRICADE_SHOT: u16 = 10;
pub const BARRICADE_BURST: u16 = 4;

/// A barricade (Arena 22): how long the key is held to build one, how
/// near its box a figure's middle is to build it, how long into a round
/// one may be begun, how long a building waits for somebody to step out
/// of where it is to stand, and how many times before it gives up: a
/// second in all (granskning 0095, fynd 1). What a figure builds is
/// nothing.
pub const BUILD_MS: i64 = 3_000;
pub const BUILD_REACH: i32 = 3 * M / 2;
pub const BUILD_WINDOW: i64 = 20_000;
pub const BUILD_WAIT: i64 = 250;
pub const BUILD_TRIES: u8 = 4;
pub const NO_BUILD: u8 = u8::MAX;
/// How near what broke or was built a figure's feet are, along the floor,
/// for none of its moves to reach back past the moment: twice what the
/// fastest goes in [`LAG`] (a slide, 8.5 m/s), and its half width, with
/// some to spare.
pub const NEAR_CHANGE: i32 = 8 * M;

/// Whether figure `g` stands where solid `s` is to stand, a figure's
/// breadth about its box: a barricade is not built through anybody.
fn in_the_way(g: &Figure, now: i64, s: &Solid) -> bool {
    let p = g.body(now);
    p.p.0 > s.x0 - geo::FIGURE
        && p.p.0 < s.x1 + geo::FIGURE
        && p.p.1 > s.y0 - geo::FIGURE
        && p.p.1 < s.y1 + geo::FIGURE
        && p.z < s.z1
        && p.z + p.height() > s.z0
}

/// How far a point is from the nearest of a solid's box, in units.
fn box_apart(o: (i64, i64, i64), s: &Solid) -> i64 {
    let off = |v: i64, lo: i32, hi: i32| (i64::from(lo) - v).max(v - i64::from(hi)).max(0);
    let (dx, dy, dz) = (
        off(o.0, s.x0, s.x1),
        off(o.1, s.y0, s.y1),
        off(o.2, s.z0, s.z1),
    );
    geo::isqrt(dx * dx + dy * dy + dz * dz)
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

/// How a figure was put out: the bits of `Hap::at.2` of a [`hap::OUT`],
/// and in the bits above them who helped.
pub mod out {
    /// A shot in the head.
    pub const HEAD: i32 = 1;
    /// The shot went through a wall or anything else solid first.
    pub const WALL: i32 = 2;
    /// The shot went through another figure first: one shot, two put out
    /// (or more).
    pub const BODY: i32 = 4;
    /// The shot went through smoke.
    pub const SMOKE: i32 = 8;
    /// From a weapon with a scope, without it up.
    pub const NOSCOPE: i32 = 16;
    /// The one who put it out was blinded.
    pub const BLIND_BY: i32 = 32;
    /// The one put out was blinded.
    pub const BLIND_OUT: i32 = 64;

    /// The word of `how`, an assist by `assist` and one by blinding by
    /// `flash` (each [`crate::NOBODY`] for none).
    pub fn word(how: i32, assist: u8, flash: u8) -> i32 {
        (how & 0xFF) | i32::from(assist) << 8 | i32::from(flash) << 16
    }

    /// The bits of how, of a word.
    pub fn how(word: i32) -> i32 {
        word & 0xFF
    }

    /// The figure that helped by taking health, or [`crate::NOBODY`].
    pub fn assist(word: i32) -> u8 {
        (word >> 8 & 0xFF) as u8
    }

    /// The figure that helped by blinding, or [`crate::NOBODY`].
    pub fn flash(word: i32) -> u8 {
        (word >> 16 & 0xFF) as u8
    }
}

/// A figure that took more than this of another's health in a round, of
/// the other team, and did not put it out, helped the one who did.
pub const ASSIST_HP: u8 = 40;

/// A shot goes through a figure as through a wall (`shot::pierced`): a
/// figure takes this much of what the weapon can go through
/// (`Weapon::pierce`), and a shot with nothing left stops in it. It stops
/// in the [`BODIES`]th figure in any case.
pub const BODY_PIERCE: i64 = 400;
pub const BODIES: usize = 3;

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
    /// or stand; walk instead of run; duck; and jump at `t`; and sprint
    /// while the breath lasts ([`motion`], Arena 20). With `slide`, the
    /// duck the move presses is the second of two quick ones: in a run
    /// it is a slide (Arena 21). A jump against an edge climbs it
    /// ([`geo::Ground::leap_speed`]).
    Move {
        seq: u16,
        t: i64,
        dir: u8,
        moving: bool,
        walking: bool,
        duck: bool,
        jump: bool,
        sprint: bool,
        slide: bool,
    },
    /// Face this way.
    Aim {
        yaw: u16,
        pitch: i16,
    },
    /// One pull of the trigger at `t`, facing this way, and how hard:
    /// for a grenade how far it is thrown, from a toss (0) to as far as
    /// an arm throws ([`FORCE`]); for the knife a quick slash (below half
    /// of it) or a heavy blow. A gun takes no notice.
    Shot {
        seq: u16,
        t: i64,
        yaw: u16,
        pitch: i16,
        force: u8,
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
    /// The host chooses what the room plays.
    Setup {
        seq: u16,
        setup: Setup,
    },
    /// A player who is out takes over the bot in `slot`, of its team and
    /// standing, when the room allows it (`Setup::takeover`).
    Take {
        seq: u16,
        slot: u8,
    },
    /// Drop the weapon in hand (`drops`).
    Drop {
        seq: u16,
    },
    /// Take up the weapon `id` that lies where the figure stands.
    Pick {
        seq: u16,
        id: u16,
    },
    /// The host starts the match afresh, with what the room plays.
    Restart {
        seq: u16,
    },
    /// From `t`, build the barricade nearest the figure, as the player
    /// holds the key; or stop (Arena 22).
    Build {
        seq: u16,
        t: i64,
        on: bool,
    },
    /// Use the ability of the figure's faction, looking as `yaw` and
    /// `pitch` say: the fireball and the gas go that way (Arena 23;
    /// granskning 0096, fynd 3).
    Ability {
        seq: u16,
        yaw: u16,
        pitch: i16,
    },
}

/// The hardest pull: a grenade thrown as far as an arm throws it, the
/// knife's heavy blow.
pub const FORCE: u8 = 255;

impl Input {
    fn seq(&self) -> Option<u16> {
        match *self {
            Input::Aim { .. } => None,
            Input::Move { seq, .. }
            | Input::Shot { seq, .. }
            | Input::Reload { seq }
            | Input::Hand { seq, .. }
            | Input::Scope { seq, .. }
            | Input::Buy { seq, .. }
            | Input::Setup { seq, .. }
            | Input::Take { seq, .. }
            | Input::Drop { seq }
            | Input::Pick { seq, .. }
            | Input::Restart { seq }
            | Input::Build { seq, .. }
            | Input::Ability { seq, .. } => Some(seq),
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

    /// What the room plays.
    pub setup: Setup,
    /// A public room: one that anyone comes into by asking for its game,
    /// and that plays what it began with. It has no host.
    pub public: bool,
    /// How many have come in, ever.
    joins: u32,
    /// The zone game: the team that attacks this round, the zone its
    /// bots go for, how long each zone has been held, whether each was
    /// being taken when last looked at, and when they are looked at next.
    pub attack: u8,
    pub plan: u8,
    pub zone: [i32; 2],
    pub zone_up: [bool; 2],
    pub zone_at: i64,
    /// The grenades in the air or lying, the clouds of smoke, and how
    /// many grenades have been thrown.
    pub nades: [nade::Nade; nade::NADES],
    pub clouds: [nade::Cloud; nade::CLOUDS],
    pub nade_seq: u16,
    /// The weapons on the ground, and how many have fallen.
    pub drops: [drops::Drop; drops::DROPS],
    pub drop_seq: u16,
    /// The health each figure has taken from each other this round, of
    /// the other team: `harm[i][j]` from `j` by `i`, up to 255.
    pub harm: [[u8; SLOTS]; SLOTS],
    /// Where everyone is on their own: the plan of the ring, when it next
    /// harms those outside it, and the ways the bots have been sent along.
    pub storm: storm::Storm,
    pub storm_at: i64,
    /// The fires of napalm burning, and when they next harm those in
    /// them (`nade::FIRE_BEAT`).
    pub fires: [nade::Fire; nade::FIRES],
    pub fire_at: i64,
    /// The mines lying (Arena 24), and when they are next looked at
    /// (`nade::MINE_BEAT`).
    pub mines: [nade::Landmine; nade::MINES],
    pub mine_at: i64,
    /// When the riders stopped since are looked at (`ride::stopped`):
    /// now, once one is; else never.
    pub ride_at: i64,
    /// The flag, and when it is next looked at (Arena 26, `flag::BEAT`).
    pub flag: flag::Flag,
    pub flag_at: i64,
    /// The race, and when it is next looked at (Arena 32, `race::BEAT`).
    pub race: race::Race,
    pub race_at: i64,
    pub paths: ways::Paths,
    /// How many woke when the game began.
    pub woke: u8,
    /// When the host may next start a match, and the host's setup that
    /// waits for it ([`NEW_MATCH_EVERY`]).
    pub match_due: i64,
    pub pending: Option<(u8, Setup)>,
    /// What of the map can break and is gone, a bit for each by its number
    /// (`Map::break_ids`), and what each has taken (Arena 22): at the
    /// start of a round all stands and no barricade is built.
    pub gone: u64,
    pub wear: [u16; geo::MOST_BREAKS],
    /// The faction of each team for the match (Arena 23, [`faction`]):
    /// [`faction::NONE`] where everyone is on their own.
    pub faction: [u8; 2],
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

/// Splitmix: a number from a number.
pub(crate) fn mix(mut z: u64) -> u64 {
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
            setup: Setup::DEFAULT,
            public: false,
            joins: 0,
            attack: 0,
            plan: 0,
            zone: [0; 2],
            zone_up: [false; 2],
            zone_at: NEVER,
            nades: [nade::Nade::NONE; nade::NADES],
            clouds: [nade::Cloud::NONE; nade::CLOUDS],
            nade_seq: 0,
            drops: [drops::Drop::NONE; drops::DROPS],
            drop_seq: 0,
            harm: [[0; SLOTS]; SLOTS],
            storm: storm::Storm::NONE,
            storm_at: NEVER,
            fires: [nade::Fire::NONE; nade::FIRES],
            fire_at: NEVER,
            mines: [nade::Landmine::NONE; nade::MINES],
            mine_at: NEVER,
            ride_at: NEVER,
            flag: flag::Flag::NONE,
            flag_at: NEVER,
            race: race::Race::NEW,
            race_at: NEVER,
            paths: ways::Paths::new(),
            woke: 0,
            match_due: i64::MIN / 4,
            pending: None,
            gone: 0,
            wear: [0; geo::MOST_BREAKS],
            faction: [faction::NONE; 2],
        }
    }

    /// Whether everyone is on their own: the game where the last one
    /// standing wins.
    pub fn alone(&self) -> bool {
        self.setup.mode == mode::LAST
    }

    /// Whether figures `i` and `j` fight each other: of two teams, or
    /// where everyone is on their own.
    pub fn foes(&self, i: usize, j: usize) -> bool {
        i != j && (self.alone() || self.fig[i].team != self.fig[j].team)
    }

    /// What figure `i`'s faction gives it when a round begins, or when it
    /// comes in before the play begins: its health and armour, its ability
    /// ready when the play begins, and nothing of the abilities on it
    /// (Arena 23; granskning 0096, fynd 2).
    pub fn gifts(&mut self, i: usize) {
        let fac = self.faction_of(i);
        let ready = self.round_t0 + FREEZE;
        let f = &mut self.fig[i];
        f.hp = faction::full(fac);
        if fac == faction::CYBORGS {
            f.armour = FULL;
            f.helmet = true;
        }
        // The pistol the faction begins with, for the one every figure
        // has (Arena 25).
        let first = faction::first_pistol(fac);
        if f.secondary == weapons::PISTOL && first != weapons::PISTOL {
            let w = weapons::get(first);
            f.secondary = first;
            f.mag[1] = w.magazine;
            f.spare[1] = w.spare;
        }
        f.ability_ready = ready;
        f.ability_t = i64::MIN / 2;
        f.tough_until = i64::MIN / 2;
        f.scanned_until = i64::MIN / 2;
    }

    /// The faction of figure `i`'s team (Arena 23): none where everyone
    /// is on their own.
    pub fn faction_of(&self, i: usize) -> u8 {
        if self.alone() || self.race() {
            faction::NONE
        } else {
            self.faction[usize::from(self.fig[i].team) & 1]
        }
    }

    /// Which end of the map `team` begins at: its own in a game where
    /// the teams do the same thing, the first for the attackers and the
    /// second for the defenders in the zone game, whose zones lie on the
    /// second's half.
    pub fn side(&self, team: u8) -> u8 {
        if self.setup.mode == mode::ZONES {
            u8::from(team != self.attack)
        } else {
            team
        }
    }

    /// Both teams have members and nobody of either stands: the last of
    /// each fell at once (to one grenade, say), and the round is
    /// nobody's.
    fn both_out(&self) -> bool {
        (0..2u8).all(|t| self.standing(t) == 0 && self.members(t) > 0)
    }

    /// The room's host: the person who has been here longest. A public
    /// room has none.
    pub fn host(&self) -> Option<usize> {
        if self.public {
            return None;
        }
        (0..SLOTS)
            .filter(|&i| self.fig[i].present && !self.fig[i].bot)
            .min_by_key(|&i| self.fig[i].since)
    }

    /// Take `setup` as what the room plays, and begin a match of it.
    /// Whether the host may start a match now ([`NEW_MATCH_EVERY`]); if
    /// so, it counts as started.
    fn may_start_match(&mut self) -> bool {
        let now = self.t;
        if self.match_due - now > (NEW_MATCHES - 1) * NEW_MATCH_EVERY {
            return false;
        }
        self.match_due = self.match_due.max(now) + NEW_MATCH_EVERY;
        true
    }

    /// When the host's setup that waits may be taken.
    fn pending_at(&self) -> i64 {
        self.match_due - (NEW_MATCHES - 1) * NEW_MATCH_EVERY
    }

    /// The host's setup that waited, if it may be taken now, and its
    /// host is still the host.
    fn take_pending(&mut self) {
        let Some((i, setup)) = self.pending else {
            return;
        };
        if self.t < self.pending_at() {
            return;
        }
        self.pending = None;
        if self.host() == Some(usize::from(i))
            && setup.clean() != self.setup
            && self.may_start_match()
        {
            self.happened(hap::SETUP, i, 0, 0, (0, 0, 0));
            self.set_up(setup);
        }
    }

    fn set_up(&mut self, setup: Setup) {
        let was_race = self.race();
        self.setup = setup.clean();
        self.pick_map();
        self.reteam(was_race);
        if !self.setup.fill {
            for i in 0..SLOTS {
                if self.fig[i].present && self.fig[i].bot {
                    self.unseat(i);
                }
            }
        }
        self.trim();
        self.fill();
        if self.people() > 0 {
            self.start_match(false);
        }
    }

    /// Each figure in the team of its place for the game now played: a
    /// bike in a race, else the half of the places (Arena 32). Into or out
    /// of a race the bots go, and those who come for the new game take
    /// their places; a person's figure stands out until the match begins.
    fn reteam(&mut self, was_race: bool) {
        let race = self.race();
        if race == was_race {
            return;
        }
        // Out of a race, everyone back in the place it came in at.
        if was_race {
            self.race_unswap();
        }
        for i in 0..SLOTS {
            if !self.fig[i].present {
                continue;
            }
            if self.fig[i].bot {
                self.unseat(i);
                continue;
            }
            let f = &mut self.fig[i];
            f.team = if race {
                race::bike_of(i) as u8
            } else {
                (i % 2) as u8
            };
            f.alive = false;
            f.back_at = NEVER;
            Self::bare(f);
        }
    }

    /// Open the room. `seed` is all the chance it will ever have.
    pub fn open(&mut self, seed: u64) {
        *self = State::new();
        self.rng = seed;
        self.seed = mix(seed ^ 0x5EED);
        let first = maps::for_game(self.setup.mode).count() as u64;
        self.map = maps::for_game(self.setup.mode)
            .nth((mix(seed) % first) as usize)
            .unwrap_or(0);
    }

    /// The map the setup names, or, when it names none, the one the room
    /// is on if the game is played there and else the next that it is.
    fn pick_map(&mut self) {
        if self.setup.map != ANY_MAP {
            self.map = self.setup.map;
        } else if !maps::get(self.map).plays(self.setup.mode) {
            self.map = maps::next_for(self.setup.mode, self.map);
        }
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
        self.the_map().ground().without(self.gone)
    }

    /// Solid `id` of the map takes `harm` (Arena 22): one that can break
    /// and is there breaks when it has taken what it can. Everyone takes
    /// their way afresh from now, for the ground has changed.
    fn wear_down(&mut self, id: usize, harm: u16) {
        let map = self.the_map();
        let Some(&b) = map.breaks.get(id) else {
            return;
        };
        if b == geo::NOT_BREAK || self.gone & 1 << b != 0 || harm == 0 {
            return;
        }
        let s = map.solids[id];
        let most = maps::look::breaks(s.look).unwrap_or(u16::MAX);
        let w = &mut self.wear[usize::from(b)];
        *w = w.saturating_add(harm).min(most);
        if *w < most {
            return;
        }
        self.gone |= 1 << b;
        let mid = ((s.x0 + s.x1) / 2, (s.y0 + s.y1) / 2, (s.z0 + s.z1) / 2);
        self.happened(hap::BROKE, b, NOBODY, s.look, mid);
        self.ground_changed(&s);
    }

    /// A grenade bursting at `o`, harming within `reach`, wears down what
    /// breaks about it: [`WALL_BURST`] within two sevenths of its reach,
    /// and less and less out to all of it, through anything (Arena 22).
    pub(crate) fn burst_walls(&mut self, o: (i64, i64, i64), reach: i32) {
        let map = self.the_map();
        let reach = i64::from(reach);
        let full = reach * 2 / 7;
        for (b, id) in map.break_ids() {
            if self.gone & 1 << b != 0 {
                continue;
            }
            let far = box_apart(o, &map.solids[id]);
            if far >= reach {
                continue;
            }
            let harm = if far <= full {
                WALL_BURST
            } else {
                (i64::from(WALL_BURST) * (reach - far) / (reach - full)) as u16
            };
            // A barricade holds against a grenade but a part (Arena 27),
            // and what is bricked up whole (Arena 28).
            let look = map.solids[id].look;
            let harm = if maps::look::blast_only(look) {
                0
            } else if look == maps::look::BARRICADE {
                harm / BARRICADE_BURST
            } else {
                harm
            };
            self.wear_down(id, harm);
        }
    }

    /// Explosive going off at `o` (Arena 27): everything that breaks
    /// within `reach` of it, through anything, is gone.
    pub(crate) fn blast_walls(&mut self, o: (i64, i64, i64), reach: i32) {
        let map = self.the_map();
        for (b, id) in map.break_ids() {
            if self.gone & 1 << b == 0 && box_apart(o, &map.solids[id]) < i64::from(reach) {
                self.wear_down(id, u16::MAX);
            }
        }
    }

    /// A fire of napalm on the floor at `p` burns the wood that breaks
    /// within its reach a little each beat (`nade::FIRE_BEAT`): a door or
    /// a barricade in it is gone in about five seconds (Arena 22).
    pub(crate) fn burn_walls(&mut self, p: (i32, i32, i32)) {
        let map = self.the_map();
        let o = (i64::from(p.0), i64::from(p.1), i64::from(p.2));
        for (b, id) in map.break_ids() {
            let s = map.solids[id];
            let wood = matches!(s.look, maps::look::DOOR | maps::look::BARRICADE);
            if !wood || self.gone & 1 << b != 0 {
                continue;
            }
            if box_apart(o, &s) < i64::from(nade::FIRE_R) {
                // A barricade holds against fire as against a grenade:
                // one fire does not take it (granskning 0104, fynd 4).
                let harm = if s.look == maps::look::BARRICADE {
                    WALL_FIRE / BARRICADE_BURST
                } else {
                    WALL_FIRE
                };
                self.wear_down(id, harm);
            }
        }
    }

    /// Solid `s` broke or was built now: everyone takes their way afresh
    /// from where they are. For those within [`NEAR_CHANGE`] of it no
    /// move reaches back past this moment; one further off cannot have
    /// come near it in the last [`LAG`] ms, nor can a move of its from
    /// then bring it there, so its moves reach back as before
    /// (granskning 0095, fynd 4).
    fn ground_changed(&mut self, s: &Solid) {
        let now = self.t;
        for i in 0..SLOTS {
            if !self.fig[i].present || !self.fig[i].alive {
                continue;
            }
            let b = self.fig[i].body(now);
            let off = |v: i32, lo: i32, hi: i32| i64::from((lo - v).max(v - hi).max(0));
            let (dx, dy) = (off(b.p.0, s.x0, s.x1), off(b.p.1, s.y0, s.y1));
            if dx * dx + dy * dy <= i64::from(NEAR_CHANGE).pow(2) {
                self.rewalk(i);
            } else {
                self.set_course(i, now, b);
            }
        }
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

    /// Whether a player may fire, strike, throw, take up and drop: in a
    /// round, and in the seconds after it was won, as in the game Arena
    /// follows. Who won a round is said when it ends; what is done after
    /// that counts for the players (who put out whom, what they hold)
    /// and changes nothing of the round.
    pub fn may_fight(&self) -> bool {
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
        c.ground(&self.ground()).walk(c.b, &c.w, (at - c.t).max(0))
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

    /// What figure `i` wants of the ground at `t`: its player's
    /// direction at its speed, or to stand while it may not move; faster
    /// in a sprint, and its own way in a slide ([`motion::Motion::want`]).
    fn wanted_at(&self, i: usize, t: i64) -> Want {
        let f = &self.fig[i];
        if !f.present || !f.alive {
            return Want::NOTHING;
        }
        let moving = f.moving && self.may_walk();
        let keys = want_of(f.weapon(), f.dir, moving, f.walking, f.scoped, f.duck);
        if !self.may_walk() {
            return keys;
        }
        // A bike in a race at its pace: boosted, slipping (Arena 32).
        let pace = self.race_pace(i, t);
        let w = f.motion.want(t, f.weapon(), keys);
        if pace == 1000 {
            w
        } else {
            race::paced(w, pace)
        }
    }

    /// Whether figure `i` may sprint: it runs, alive, in a round, with no
    /// scope up and no bike.
    fn may_sprint(&self, i: usize) -> bool {
        let f = &self.fig[i];
        f.alive
            && f.moving
            && !f.walking
            && !f.scoped
            && !f.riding()
            && self.may_walk()
            && motion::within(f.dir, f.yaw, motion::SPRINT_ANGLE)
    }

    /// Whether figure `i` may slide from a run: a player's, running, alive,
    /// in a round, with no scope up and no bike (bots duck as they run and
    /// do not slide).
    fn may_slide(&self, i: usize) -> bool {
        let f = &self.fig[i];
        !f.bot && f.alive && f.moving && !f.walking && !f.scoped && !f.riding() && self.may_walk()
    }

    /// Figure `i`'s breath at `t` after what its player asks for now
    /// ([`motion::Motion::take`]); `pressed` when the move pressed the
    /// duck for the second time in quick succession.
    fn take_motion(&mut self, i: usize, t: i64, pressed: bool) {
        let ask = motion::Ask {
            sprint: self.fig[i].sprint,
            may: self.may_sprint(i),
            duck: self.fig[i].duck,
            pressed,
            may_slide: self.may_slide(i),
            dir: self.fig[i].dir,
        };
        let f = &mut self.fig[i];
        f.motion = f.motion.take(t, ask);
    }

    /// Figure `i` takes its course afresh at each moment from `from` up
    /// to now at which its breath or slide changed what it wants: a move
    /// that reaches back may begin a slide whose first part is already
    /// over. Nothing of its motion is changed, and a later move may still
    /// reach back past these moments (granskning 0092, fynd 5).
    fn motion_since(&mut self, i: usize, from: i64) {
        let now = self.t;
        let mut t = from;
        loop {
            // (And the moments its bike's pace changes in a race.)
            let next = self.fig[i]
                .motion
                .next_change(t)
                .min(self.race_change(i, t));
            if next > now {
                break;
            }
            let b = self.body_at(i, next);
            self.set_course(i, next, b);
            t = next;
        }
    }

    /// The match without factions, as before Arena 23, for the tests
    /// (the page's too) of what every faction has: every weapon of the
    /// table that is nobody's own sold, and the plain pistol (Arena 25).
    /// No input does this.
    pub fn without_factions(&mut self) {
        self.faction = [faction::NONE; 2];
        for f in self.fig.iter_mut() {
            if f.secondary == weapons::SILENCED {
                let w = weapons::get(weapons::PISTOL);
                f.secondary = weapons::PISTOL;
                f.mag[1] = w.magazine;
                f.spare[1] = w.spare;
            }
        }
    }

    /// [`State::rewalk`], for the tests.
    #[cfg(test)]
    pub(crate) fn rewalk_for_tests(&mut self, i: usize) {
        self.rewalk(i);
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
    /// it to now. Those who had it in their way take theirs afresh.
    fn set_course(&mut self, i: usize, from: i64, b: Body) {
        self.course_from(i, from, b);
        let now = self.t;
        for k in 0..SLOTS {
            let g = &self.fig[k];
            if k == i || !g.present || !g.alive {
                continue;
            }
            // One that stands on the ground needs nothing of those about
            // it ([`State::plan_renew`]).
            // When another could come near it going its fastest is
            // already planned, whatever way that one goes.
            if !(g.course().blocks.has(i) && (self.goes(k) || self.on_another(k))) {
                continue;
            }
            let soon = g.course().t + BLOCK_SOON;
            if soon <= now {
                self.renew(k);
            } else {
                let g = &mut self.fig[k];
                g.renew_at = g.renew_at.min(soon);
            }
        }
    }

    /// Figure `i` takes its course afresh from now, with the others about
    /// it where they are now. A move of its player may still reach back
    /// past it. Without room to spare in its memory it waits a little.
    fn renew(&mut self, i: usize) {
        if self.carried(i) {
            self.carry(i - 1);
            return;
        }
        let now = self.t;
        let f = &self.fig[i];
        let spare = (usize::from(f.hist_at) + 2 + BLOCK_SPARE) % HIST;
        if usize::from(f.hist_len) == HIST && f.hist[spare].t > now - LAG {
            self.fig[i].renew_at = now + BLOCK_SOON;
            return;
        }
        let b = f.body(now);
        self.course_from(i, now, b);
    }

    /// [`State::set_course`], but nobody else's changes.
    fn course_from(&mut self, i: usize, from: i64, mut b: Body) {
        // A passenger goes as its bike does (Arena 32).
        if self.carried(i) {
            self.carry(i - 1);
            return;
        }
        let now = self.t;
        let w = self.wanted_at(i, from);
        let blocks = self.blocks_for(i, from, &mut b, &w);
        let c = Course {
            t: from,
            b,
            w,
            blocks,
        };
        self.remember(i, c);
        let map = self.ground();
        let at = c.ground(&map).walk(b, &w, now - from);
        self.fig[i].want = w;
        self.anchor(i, at);
        self.plan_renew(i, from);
    }

    /// Whether figure `i` goes anywhere: it wants to, is in the air, or
    /// is about to duck or stand up, which changes how high it is (one
    /// on its head comes down with it: granskning 0063, fynd 6).
    fn goes(&self, i: usize) -> bool {
        let f = &self.fig[i];
        f.present
            && f.alive
            && (f.want.d.iter().any(|d| *d != (0, 0)) || f.b.air || f.want.duck != f.b.ducked)
    }

    /// Whether figure `i` stands on another rather than on the map: on
    /// a head.
    fn on_another(&self, i: usize) -> bool {
        let b = self.fig[i].b;
        !b.air && self.ground().support(b.p, b.z) < b.z
    }

    /// The others in figure `i`'s way when it is the body `b` at `from`
    /// and wants `w` ([`blocks_among`]).
    fn blocks_for(&self, i: usize, from: i64, b: &mut Body, w: &Want) -> Blocks {
        let f = &self.fig[i];
        // The bikes of a race ride through each other (Arena 32).
        if !f.present || !f.alive || self.race() {
            return Blocks::NONE;
        }
        let now = self.t;
        let map = self.ground();
        let mut others = [(0u8, Body::REST, Course::EMPTY, None, None); SLOTS];
        let mut n = 0;
        for j in 0..SLOTS {
            let g = &self.fig[j];
            if j == i || !g.present || !g.alive {
                continue;
            }
            // What is left of the run it is on now.
            let run = geo::Run {
                s: g.run.0,
                vz: g.run.1,
                n: if g.run_end == NEVER {
                    NEVER
                } else {
                    g.run_end - 1 - now
                },
            };
            // A course that begins in the past (a player's move from a
            // page that far off) has the others where they were then, as
            // their courses then had them go; one that has gone otherwise
            // since is in its way where it has been since, and where it
            // goes from now (granskning 0063, fynd 2).
            let later = (from < now).then(|| {
                let mut l = sweep(&map, g.body(now), &g.course(), Some(run));
                let mut t = from + BLOCK_EVERY;
                while t < now {
                    l = union(l, block_of(&self.body_at(j, t)));
                    t += BLOCK_EVERY;
                }
                l
            });
            let run = (from == now).then_some(run);
            others[n] = (
                j as u8,
                self.body_at(j, from),
                g.course_at(from),
                run,
                later,
            );
            n += 1;
        }
        blocks_among(&map, b, w, &others[..n])
    }

    /// The soonest figure `i` and figure `j` could come into each
    /// other's way, going their fastest, in ms from now: never sooner
    /// than one. Two already over one another along the floor, one on
    /// the other's head or the two in each other, are looked at again
    /// every [`BLOCK_EVERY`].
    fn time_to_meet(&self, i: usize, j: usize) -> i64 {
        let now = self.t;
        let (a, b) = (self.fig[i].pos(now), self.fig[j].pos(now));
        let gap = (i64::from(a.0) - i64::from(b.0))
            .abs()
            .max((i64::from(a.1) - i64::from(b.1)).abs())
            - i64::from(geo::FIGURE + BLOCK_HALF);
        if gap <= 0 {
            return BLOCK_EVERY;
        }
        // (A bike goes faster than anyone on foot: two that ride come
        // together sooner, granskning 0101, fynd 2.)
        let top = |k: usize| {
            if self.fig[k].riding() {
                i64::from(weapons::BIKE_SPEED)
            } else {
                FASTEST
            }
        };
        (gap / (top(i) + top(j))).max(1)
    }

    /// When figure `i`, whose course began at `from`, takes it afresh:
    /// every [`BLOCK_EVERY`] while others in its way move and it moves or
    /// stands on one of them; else while it moves, when it could first
    /// come near one not in its way, going their fastest, whichever way
    /// they go; else never. One that stands on the ground needs nothing
    /// of those about it, and a still one in its way stays where its box
    /// is (granskning 0063, fynd 1): one that sets out again has it take
    /// its course afresh ([`State::set_course`]).
    fn plan_renew(&mut self, i: usize, from: i64) {
        let now = self.t;
        let c = self.fig[i].course();
        let moving = self.goes(i);
        let blockers_go = c.blocks.who[..usize::from(c.blocks.n)]
            .iter()
            .any(|&j| self.goes(usize::from(j)));
        // When one not in its way could first come near, going their
        // fastest, whichever way they go.
        let near = || {
            let mut soon = NEVER;
            for j in 0..SLOTS {
                let g = &self.fig[j];
                if j != i && g.present && g.alive && !c.blocks.has(j) {
                    soon = soon.min(now + self.time_to_meet(i, j));
                }
            }
            soon
        };
        // (One not in the way while others in it move is further than
        // they could come in that time, or past the most it may have.)
        let at = if self.race() {
            NEVER
        } else if blockers_go && (moving || self.on_another(i)) {
            from + BLOCK_EVERY
        } else if moving {
            near()
        } else {
            NEVER
        };
        self.fig[i].renew_at = if at == NEVER { NEVER } else { at.max(now + 1) };
    }

    /// Figure `i` is the body `b` now: find its run from here.
    fn anchor(&mut self, i: usize, b: Body) {
        let now = self.t;
        let map = self.ground();
        let c = self.fig[i].course();
        let ground = c.ground(&map);
        let f = &mut self.fig[i];
        let run = ground.run(&b, &f.want);
        let was = f.run.0;
        f.b = b;
        f.t = now;
        f.run = (run.s, run.vz);
        f.run_end = if run.n == NEVER {
            NEVER
        } else {
            now + run.n + 1
        };
        // A rider going fast that is stopped is looked at: it may have run
        // into someone (Arena 24; granskning 0101, fynd 2). Not in a race,
        // where the bikes ride through each other.
        let race = self.setup.mode == mode::RACE;
        let f = &mut self.fig[i];
        if f.riding() && f.alive && !race && ride::stopped(was, f.run.0) {
            f.ram_step = was;
            self.ride_at = self.ride_at.min(now);
        }
        self.carry(i);
    }

    /// Stand figure `i` at `p` facing `yaw`. No input does this: it is
    /// for setting a scene, in the tests and in the moments the page's
    /// conformance cases are made of (`examples/moment.rs`).
    pub fn place(&mut self, i: usize, p: P, yaw: u16) {
        self.place_on(i, p, self.the_map().spawn_z, yaw);
    }

    /// The same on what is under `p` at the height `z` or lower: on a
    /// floor of a house, say.
    pub fn place_on(&mut self, i: usize, p: P, z: i32, yaw: u16) {
        let now = self.t;
        let b = self.ground().stand(p, z);
        let f = &mut self.fig[i];
        f.b = b;
        f.t = now;
        f.run = ((0, 0), 0);
        f.duck = false;
        f.sprint = false;
        f.motion = motion::Motion {
            since: now,
            ..motion::Motion::REST
        };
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
        f.nades = [0; nade::KINDS];
        f.c4 = 0;
    }

    /// A new match, the wins of the last kept or not.
    fn start_match(&mut self, keep_wins: bool) {
        self.matches = self.matches.wrapping_add(1);
        self.round = 0;
        self.score = [0; 2];
        self.losses = [0; 2];
        self.winner = NOBODY;
        // The teams' factions (Arena 23): two that are not the same, not
        // from the room's chance, which deals as it always did.
        self.faction = if self.alone() || self.race() {
            [faction::NONE; 2]
        } else {
            let k = mix(self.seed ^ 0xFAC7_0000 ^ u64::from(self.matches) << 40);
            let a = (k % u64::from(faction::COUNT)) as u8;
            let b = (a + 1 + ((k >> 16) % u64::from(faction::COUNT - 1)) as u8) % faction::COUNT;
            [a, b]
        };
        // The bots' ways: the lattice of a map of two teams, the ways of
        // one where everyone is on their own, worked out as they go.
        if self.alone() || self.race() {
            // (The race's bots ride the racing line: `race_bot`.)
            self.paths.clear();
        } else {
            // The same map's ways are the same (granskning 0064, fynd 2).
            self.nav.build_for(self.map, self.the_map());
        }
        for f in self.fig.iter_mut() {
            f.money = START_MONEY;
            f.kills = 0;
            f.deaths = 0;
            f.assists = 0;
            f.dmg_match = 0;
            f.nade_match = 0;
            if !keep_wins {
                f.mvps = 0;
            }
            f.alive = false;
            Self::bare(f);
            f.kit = [NONE, weapons::PISTOL];
        }
        self.start_round();
    }

    pub(crate) fn start_round(&mut self) {
        let now = self.t;
        self.round = self.round.saturating_add(1);
        self.phase = Phase::Freeze;
        self.phase_end = now + FREEZE;
        self.round_t0 = now;
        self.winner = NOBODY;
        // The zone game: the teams attack in turn, and the attackers'
        // bots go for one zone together.
        self.attack = ((u16::from(self.round) + self.matches) % 2) as u8;
        // Not from the room's chance: the places are dealt from that,
        // as they always were.
        self.plan =
            (mix(self.seed ^ u64::from(self.round) ^ u64::from(self.matches) << 8) & 1) as u8;
        self.zone = [0; 2];
        self.zone_up = [false; 2];
        self.zone_at = NEVER;
        self.nades = [nade::Nade::NONE; nade::NADES];
        self.clouds = [nade::Cloud::NONE; nade::CLOUDS];
        self.fires = [nade::Fire::NONE; nade::FIRES];
        self.fire_at = NEVER;
        self.mines = [nade::Landmine::NONE; nade::MINES];
        self.mine_at = NEVER;
        self.drops = [drops::Drop::NONE; drops::DROPS];
        self.harm = [[0; SLOTS]; SLOTS];
        self.storm_at = NEVER;
        // Everything that breaks stands again, and no barricade is built
        // (Arena 22).
        self.gone = self.the_map().unbuilt();
        self.wear = [0; geo::MOST_BREAKS];
        self.flag_round();
        for f in self.fig.iter_mut() {
            f.dmg_round = 0;
            f.nade_round = 0;
            f.kills_round = 0;
            f.zone_round = 0;
            f.build = NO_BUILD;
            // A knife of another make is the figure's from when it is
            // bought: it is kept from round to round and match to match
            // (the owner: the knives went after a round).
        }
        if self.alone() {
            self.wake();
            return;
        }
        if self.race() {
            self.race_start();
            return;
        }
        let map = self.the_map();
        for team in 0..2u8 {
            let side = self.side(team);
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
                let p = map.spawn(side, order[n % 5]);
                // In the game of the flag one put out keeps what it had
                // (Arena 26).
                let flag = self.flag_game();
                if flag && !self.fig[i].alive {
                    self.with_kit(i);
                }
                let f = &mut self.fig[i];
                if !f.alive && !flag {
                    Self::bare(f);
                }
                // A new round: every weapon it kept is loaded and full,
                // and nothing is being reloaded.
                for (slot, id) in [(0, f.primary), (1, f.secondary)] {
                    if id != NONE {
                        let w = weapons::get(id);
                        f.mag[slot] = w.magazine;
                        f.spare[slot] = w.spare;
                    }
                }
                f.reload_end = NEVER;
                f.alive = true;
                f.blind = 0;
                f.blind_t = 0;
                f.blind_by = NOBODY;
                if f.nade_in_hand().is_some() {
                    f.hand = f.armed_hand();
                }
                self.gifts(i);
                if flag {
                    self.keep_kit(i);
                }
                let face = map.facing(side);
                self.place(i, p, face);
                if self.fig[i].bot {
                    bot::buy(self, i);
                    self.fig[i].mind.think_at = now + 200 + i64::from(self.below(600));
                    self.fig[i].mind.foe = NOBODY;
                    let spots = map.spot_count() as u32;
                    self.fig[i].mind.goal = self.below(spots) as u8;
                    // Attackers go for the zone of the round; defenders
                    // share the two between them, three and two.
                    self.fig[i].mind.zone = if side == 0 {
                        self.plan
                    } else {
                        ((n + usize::from(self.round)) % 2) as u8
                    };
                    self.fig[i].mind.post = (n * 3 + usize::from(team)) as u8;
                }
                n += 1;
            }
        }
    }

    /// A game where everyone is on their own begins: each figure wakes
    /// at a place of its own of the map's, dealt anew, with nothing but
    /// its knife, facing the middle; weapons lie where the map has places
    /// for them, each chosen by the room's chance (`drops::loot`).
    fn wake(&mut self) {
        let now = self.t;
        let map = self.the_map();
        let n = map.wake.len().clamp(1, 32);
        let mut order = [0usize; 32];
        for (k, o) in order.iter_mut().enumerate().take(n) {
            *o = k;
        }
        for k in (1..n).rev() {
            let j = self.below(k as u32 + 1) as usize;
            order.swap(k, j);
        }
        let mut m = 0;
        self.woke = 0;
        for i in 0..SLOTS {
            if !self.fig[i].present {
                continue;
            }
            let w = map.wake.get(order[m % n]).copied().unwrap_or((0, 0, 0));
            m += 1;
            {
                let f = &mut self.fig[i];
                Self::bare_alone(f);
                f.alive = true;
                f.hp = FULL;
                f.blind = 0;
                f.blind_t = 0;
                f.blind_by = NOBODY;
            }
            self.woke += 1;
            let yaw = trig::yaw_of(-i64::from(w.0), -i64::from(w.1));
            // On what is under the place at its own height: Staden's
            // places on its height are 3.5 m up (Arena 18).
            self.place_on(i, (w.0, w.1), w.2, yaw);
            if self.fig[i].bot {
                let ways = ways::of(self.map).len().max(1) as u32;
                let think = now + 200 + i64::from(self.below(600));
                let way = self.below(ways) as u16;
                let m = &mut self.fig[i].mind;
                m.think_at = think;
                m.foe = NOBODY;
                m.lead_t = 0;
                m.stuck = 0;
                m.way = way;
            }
        }
        for k in 0..map.loot.len().min(drops::DROPS) {
            let c = map.loot[k];
            let chance = self.rand();
            let (weapon, mag, spare) = drops::loot(chance, c.good);
            self.drop_seq = self.drop_seq.wrapping_add(1).max(1);
            self.drops[k] = drops::Drop {
                id: self.drop_seq,
                weapon,
                mag,
                spare,
                by: NOBODY,
                t: now,
                p: c.at,
            };
        }
        // And the bikes where they stand (Arena 19), after the weapons.
        let from = map.loot.len().min(drops::DROPS);
        // Each of its paints in turn (`weapons::BIKE_PAINTS`); on the
        // snow they are skis, of the two paints of skis by turns
        // (`weapons::SKIS`, Arena 30).
        let snow = map.theme == maps::SNOW_THEME;
        for (k, &(x, y, z, yaw)) in map.bikes.iter().enumerate() {
            if from + k >= drops::DROPS {
                break;
            }
            let z = self.ground().support((x, y), z);
            self.drop_seq = self.drop_seq.wrapping_add(1).max(1);
            self.drops[from + k] = drops::Drop {
                id: self.drop_seq,
                weapon: weapons::gear::BIKE,
                mag: yaw,
                spare: if snow {
                    weapons::SKIS + (k % usize::from(weapons::BIKE_PAINTS - weapons::SKIS)) as u8
                } else {
                    (k % usize::from(weapons::SKIS)) as u8
                },
                by: NOBODY,
                t: now,
                p: (x, y, z),
            };
        }
    }

    /// The game where everyone is on their own is over: `winner` is the
    /// last one standing, or nobody when the last fell together.
    fn end_alone(&mut self, winner: u8) {
        self.phase = Phase::RoundEnd;
        self.phase_end = self.t + ROUND_END;
        self.winner = winner;
        for f in self.fig.iter_mut() {
            f.trigger = false;
        }
        if let Some(f) = self.fig.get_mut(usize::from(winner)) {
            f.mvps = f.mvps.saturating_add(1);
        }
        self.happened(hap::ROUND, winner, 0, winner, (0, 0, 0));
    }

    /// The ring harms each figure outside it.
    fn storm_beat(&mut self) {
        let now = self.t;
        let harm = self.storm.harm(now);
        for j in 0..SLOTS {
            let g = &self.fig[j];
            if !g.present || !g.alive {
                continue;
            }
            let p = g.pos(now);
            if !self.storm.outside(now, p) {
                continue;
            }
            let taken = harm.min(g.hp);
            self.fig[j].hp -= taken;
            self.happened(hap::HIT, j as u8, j as u8, taken, (p.0, p.1, 0));
            if self.fig[j].hp == 0 {
                self.put_out(j, j, weapons::STORM, 0);
            } else {
                bot::hurt_by_storm(self, j);
            }
        }
        self.storm_at = now + storm::BEAT;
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
        let mvp = self.mvp(winner);
        if let Some(f) = self.fig.get_mut(usize::from(mvp)) {
            f.mvps = f.mvps.saturating_add(1);
        }
        self.happened(hap::ROUND, winner, why, mvp, (0, 0, 0));
    }

    /// What figure `i` did for its team this round, in points: a hundred
    /// for each of the other team put out, one for each point of health
    /// taken from them, and four for each second it stood in a zone while
    /// it was being taken.
    pub fn points(&self, i: usize) -> u32 {
        let f = &self.fig[i];
        u32::from(f.kills_round) * 100 + u32::from(f.dmg_round) + u32::from(f.zone_round) / 250
    }

    /// The round's most valuable player: of the team that won it (of
    /// both when nobody did), the one with the most [`State::points`],
    /// the first in the room of those with as many; nobody when no one
    /// has a point.
    pub fn mvp(&self, winner: u8) -> u8 {
        let mut best: Option<(u32, usize)> = None;
        for (i, f) in self.fig.iter().enumerate() {
            if !f.present || (winner < 2 && f.team != winner) {
                continue;
            }
            let p = self.points(i);
            if p > 0 && best.is_none_or(|(b, _)| p > b) {
                best = Some((p, i));
            }
        }
        best.map_or(NOBODY, |(_, i)| i as u8)
    }

    /// Figure `i` took `hp` of health from figure `j`: counted for `i`
    /// when `j` is of the other team.
    pub(crate) fn dealt(&mut self, i: usize, j: usize, hp: u16) {
        if !self.foes(i, j) {
            return;
        }
        let h = &mut self.harm[i][j];
        *h = h.saturating_add(hp.min(255) as u8);
        let f = &mut self.fig[i];
        f.dmg_round = f.dmg_round.saturating_add(hp);
        f.dmg_match = f.dmg_match.saturating_add(hp);
    }

    /// The same, for health a grenade of `i`'s took.
    pub(crate) fn dealt_by_nade(&mut self, i: usize, j: usize, hp: u16) {
        if !self.foes(i, j) {
            return;
        }
        self.dealt(i, j, hp);
        let f = &mut self.fig[i];
        f.nade_round = f.nade_round.saturating_add(hp);
        f.nade_match = f.nade_match.saturating_add(hp);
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
                    self.start_match(false);
                }
            }
            Phase::Freeze if now >= self.phase_end => {
                self.phase = Phase::Play;
                let zones = self.setup.mode == mode::ZONES;
                self.phase_end = now
                    + if zones {
                        ROUND_TIME_ZONES
                    } else if self.flag_game() {
                        flag::ROUND_TIME
                    } else {
                        ROUND_TIME
                    };
                self.zone_at = if zones { now + ZONE_BEAT } else { NEVER };
                if self.flag_game() {
                    self.flag_play();
                }
                if self.race() {
                    self.race_play();
                }
                if self.alone() {
                    // No time is up: the ring ends it.
                    self.phase_end = NEVER;
                    let chance = mix(self.seed ^ u64::from(self.matches) << 16 ^ 0x5707);
                    // (Its last ring where a figure has room to stand,
                    // by the places of the bots' ways: on Fjället it could
                    // fall in the firs, granskning 0108, fynd 4.)
                    let g = self.ground();
                    let levels = ways::levels(self.the_map().name);
                    let stands = |p: P| levels.iter().any(|&l| ways::on_level(&g, p, l).is_some());
                    let places = ways::of(self.map).at.iter().map(|s| (s.0, s.1));
                    self.storm = storm::Storm::plan(now, self.the_map().hx, chance)
                        .with_room(stands, places);
                    self.storm_at = now + storm::BEAT;
                }
                for i in 0..SLOTS {
                    if self.fig[i].present {
                        self.rewalk(i);
                    }
                }
            }
            Phase::Play if self.alone() => {
                let mut standing = (0..SLOTS).filter(|&i| self.fig[i].present && self.fig[i].alive);
                let (first, more) = (standing.next(), standing.next().is_some());
                if self.woke < 2 && self.fig.iter().filter(|f| f.present).count() >= 2 {
                    // A game of one that another has come to: over at once,
                    // won by nobody, so that the next is for both
                    // (granskning 0058, fynd 6).
                    self.end_alone(NOBODY);
                } else if first.is_none() || (!more && self.woke >= 2) {
                    self.end_alone(first.map_or(NOBODY, |i| i as u8));
                }
            }
            Phase::Play if self.race() => {
                // The first over the line after the last lap ends it
                // (`race::State::race_beat`); else the time, with the bike
                // furthest round the winner.
                if now >= self.phase_end {
                    let leader = self.race_leader();
                    self.end_match(leader);
                }
            }
            Phase::Play if self.flag_game() => {
                // Only the flag brought home ends a round before its time
                // (`flag::State::flag_beat`); one put out comes back.
                if now >= self.phase_end {
                    self.end_round(NOBODY, 1);
                }
            }
            Phase::Play if self.setup.mode == mode::ZONES => {
                let (att, def) = (self.attack, 1 - self.attack);
                if self.zone.iter().any(|z| *z >= HOLD) {
                    self.end_round(att, 2);
                } else if self.both_out() {
                    self.end_round(NOBODY, 0);
                } else if self.standing(def) == 0 && self.members(def) > 0 {
                    self.end_round(att, 0);
                } else if self.standing(att) == 0 && self.members(att) > 0 {
                    self.end_round(def, 0);
                } else if now >= self.phase_end
                    && (!self.zone_up.iter().any(|u| *u) || now >= self.phase_end + OVERTIME)
                {
                    // The time is up and no zone is being taken, or one
                    // has been for as long past the time as a round goes.
                    self.end_round(def, 1);
                }
            }
            Phase::Play => {
                let (a, b) = (self.standing(0), self.standing(1));
                if self.both_out() {
                    self.end_round(NOBODY, 0);
                } else if a == 0 && self.members(0) > 0 {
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
            Phase::RoundEnd if now >= self.phase_end && self.alone() => {
                self.end_match(self.winner);
            }
            Phase::RoundEnd if now >= self.phase_end => {
                let over = if self.flag_game() {
                    self.flag_match_over()
                } else {
                    (0..2u8).find(|&t| self.score[usize::from(t)] >= WIN)
                };
                if let Some(t) = over {
                    self.end_match(t);
                } else {
                    self.start_round();
                }
            }
            Phase::MatchEnd if now >= self.phase_end => {
                if self.setup.map == ANY_MAP {
                    self.map = maps::next_for(self.setup.mode, self.map);
                }
                // Where everyone is on their own each game is a match,
                // and the wins are counted over the room's games
                // (granskning 0058, fynd 7).
                self.start_match(self.alone());
            }
            _ => {}
        }
    }

    /// One millisecond. This is what the rules are; everything else in
    /// the crate is a way of not having to run it.
    ///
    /// In order: every figure takes its step, reloads end, bots holding
    /// the trigger fire, grenades fly and go off, the zones are looked
    /// at, the phase moves on, and the bots make up their minds.
    pub fn tick(&mut self) {
        let was = self.t;
        let now = was + 1;
        self.t = now;
        self.take_pending();
        let ground = self.ground();

        // Steps. Every figure takes one ([`geo::Ground::step`]); until
        // `run_end` its step is the one its run was found to be, and
        // taking it for itself would give the same.
        for i in 0..SLOTS {
            let f = &self.fig[i];
            if !f.present || now < f.run_end || self.carried(i) {
                continue;
            }
            let mut b = f.body(was);
            let w = f.want;
            let c = f.course();
            c.ground(&ground).step(&mut b, &w);
            self.anchor(i, b);
            // Only with room for it: what is remembered here spares
            // work and is nothing the past needs.
            if now - c.t >= KEEP_MS && self.remembers_after(i, now) {
                self.remember(
                    i,
                    Course {
                        t: now,
                        b,
                        w,
                        blocks: c.blocks,
                    },
                );
            }
        }

        // Breath that runs out, and slides that go on to their next part
        // or end: what is wanted changes, and the course with it.
        for i in 0..SLOTS {
            let f = &self.fig[i];
            if f.present && f.alive && f.motion.next_change(was) <= now {
                // (What the moment changes is worked out from the player's
                // last word, and a move may reach back past it.)
                let b = f.body(now);
                self.set_course(i, now, b);
            }
        }

        // Courses taken afresh for the others about them.
        for i in 0..SLOTS {
            let f = &self.fig[i];
            if f.present && f.renew_at <= now {
                if f.alive {
                    self.renew(i);
                } else {
                    self.fig[i].renew_at = NEVER;
                }
            }
        }

        // Barricades built (Arena 22).
        for i in 0..SLOTS {
            let f = &self.fig[i];
            if f.present && f.build != NO_BUILD && f.build_t0 + BUILD_MS <= now {
                self.built(i);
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
                    let w = *weapons::get(f.weapon());
                    self.fire(i, now, yaw, pitch, &w);
                    bot::fired(self, i);
                }
            }
        }

        // Grenades.
        for k in 0..nade::NADES {
            if self.nades[k].kind != nade::FREE {
                self.nade_tick(k);
            }
        }

        // The zones, and the ring.
        if self.phase == Phase::Play && now >= self.zone_at {
            self.zones_beat();
        }
        if self.phase == Phase::Play && now >= self.storm_at {
            self.storm_beat();
        }
        if now >= self.fire_at {
            self.fire_beat();
        }
        if now >= self.mine_at {
            self.mine_beat();
        }
        if now >= self.ride_at {
            self.ride_beat();
        }
        // The flag, and those who come back (Arena 26).
        if now >= self.flag_at {
            self.flag_beat();
        }
        if now >= self.race_at {
            self.race_beat();
        }
        if now >= self.back_at() {
            self.come_back();
        }

        self.settle();

        for i in 0..SLOTS {
            let f = &self.fig[i];
            if f.present && f.bot && now >= f.mind.think_at {
                bot::think(self, i);
            }
        }
    }

    /// Look at the zones: who stands in each, and what that does to how
    /// long it has been held.
    fn zones_beat(&mut self) {
        let now = self.t;
        let map = self.the_map();
        for k in 0..2 {
            let (mut att, mut def) = (0, 0);
            for f in self.fig.iter().filter(|f| f.present && f.alive) {
                let b = f.body(now);
                if map.in_zone(k, b.p, b.z) {
                    if f.team == self.attack {
                        att += 1;
                    } else {
                        def += 1;
                    }
                }
            }
            let up = att > 0 && def == 0;
            if up {
                let attack = self.attack;
                for f in self.fig.iter_mut() {
                    if f.present && f.alive && f.team == attack {
                        let b = f.body(now);
                        if map.in_zone(k, b.p, b.z) {
                            f.zone_round = f.zone_round.saturating_add(ZONE_BEAT as u16);
                        }
                    }
                }
            }
            let z = self.zone[k];
            self.zone[k] = if up {
                (z + ZONE_BEAT as i32).min(HOLD)
            } else if att == 0 {
                (z - if def > 0 { ZONE_RETAKE } else { ZONE_DRAIN }).max(0)
            } else {
                z
            };
            self.zone_up[k] = up;
        }
        self.zone_at = now + ZONE_BEAT;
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
        let play = self.phase == Phase::Play;
        // A round of the zone game that goes on past its time, a zone
        // being taken, ends when the zones are next looked at.
        let over = play && self.setup.mode == mode::ZONES && self.phase_end <= t;
        if self.phase_end != NEVER && !over {
            next = next.min(soonest(self.phase_end));
        }
        // And at the latest when it has gone on for as long as it may.
        if over {
            next = next.min(soonest(self.phase_end + OVERTIME));
        }
        if play && self.storm_at != NEVER {
            next = next.min(soonest(self.storm_at));
        }
        if play && self.zone_at != NEVER {
            next = next.min(soonest(self.zone_at));
        }
        if self.fire_at != NEVER {
            next = next.min(soonest(self.fire_at));
        }
        if self.mine_at != NEVER {
            next = next.min(soonest(self.mine_at));
        }
        if self.ride_at != NEVER {
            next = next.min(soonest(self.ride_at));
        }
        if self.flag_at != NEVER {
            next = next.min(soonest(self.flag_at));
        }
        if self.race_at != NEVER {
            next = next.min(soonest(self.race_at));
        }
        let back = self.back_at();
        if back != NEVER {
            next = next.min(soonest(back));
        }
        for n in self.nades.iter().filter(|n| n.kind != nade::FREE) {
            next = next.min(soonest(n.step_at.min(n.fuse)));
        }
        if self.pending.is_some() {
            next = next.min(soonest(self.pending_at()));
        }
        // A team put out between two ticks ends the round at the next;
        // where everyone is on their own, the last one standing (or none)
        // does, as `tick` has it. The teams there are only the halves of
        // the places, and one of them out ends nothing (granskning 0058,
        // fynd 3).
        if play && self.alone() {
            let standing = self.fig.iter().filter(|f| f.present && f.alive).count();
            let present = self.fig.iter().filter(|f| f.present).count();
            if standing == 0 || (standing == 1 && self.woke >= 2) || (self.woke < 2 && present >= 2)
            {
                return t + 1;
            }
        } else if play
            && !self.flag_game()
            && !self.race()
            && (0..2u8).any(|team| self.standing(team) == 0 && self.members(team) > 0)
        {
            return t + 1;
        }
        for (i, f) in self.fig.iter().enumerate().filter(|(_, f)| f.present) {
            if f.run_end != NEVER {
                next = next.min(soonest(f.run_end));
            }
            if f.renew_at != NEVER {
                next = next.min(soonest(f.renew_at));
            }
            if f.reload_end != NEVER {
                next = next.min(soonest(f.reload_end));
            }
            if f.build != NO_BUILD {
                next = next.min(soonest(f.build_t0 + BUILD_MS));
            }
            if f.alive {
                let m = f.motion.next_change(t);
                if m != NEVER {
                    next = next.min(soonest(m));
                }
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

    /// Whether figure `i` stood behind figure `j` at `at`: `j` faced away
    /// from it, within sixty degrees either way.
    fn stood_behind(&self, i: usize, j: usize, at: i64) -> bool {
        let (a, b) = (self.pos_at(i, at), self.pos_at(j, at));
        let v = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
        let far = geo::isqrt(v.0 * v.0 + v.1 * v.1);
        if far == 0 {
            return false;
        }
        let f = trig::dir(self.fig[j].yaw, 0);
        // The cosine of the angle between where j faces and the way from
        // i to j, in 1000ths: j faces the way i would go on.
        (v.0 * i64::from(f.0) + v.1 * i64::from(f.1)) * 1000 / (far * i64::from(trig::ONE)) >= 500
    }

    /// Where figure `i`'s eye was at `at`: on a ramp's slope, as it is
    /// seen ([`shot::shown`]).
    pub fn eye_at(&self, i: usize, at: i64) -> V {
        let eye = shot::eye_of(&self.shown_at(i, at));
        // A passenger looks over its rider's head (Arena 32).
        if self.carried(i) {
            race::seat_eye(eye, self.fig[i].yaw)
        } else {
            eye
        }
    }

    /// Figure `i` at `at` as it is seen and hit ([`shot::shown`]).
    pub fn shown_at(&self, i: usize, at: i64) -> Body {
        shot::shown(&self.ground(), &self.body_at(i, at))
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
    fn fire(&mut self, i: usize, at: i64, yaw: u16, pitch: i16, w: &weapons::Weapon) {
        let now = self.t;
        let wid = self.fig[i].weapon();
        let w = *w;
        // The knife's heavy blow is told apart in what is heard and seen.
        let shown = if wid == weapons::KNIFE && w.interval > weapons::get(wid).interval {
            wid | weapons::HEAVY
        } else {
            wid
        };
        let slot = usize::from(self.fig[i].hand.min(1));
        {
            let f = &mut self.fig[i];
            if at - f.last_shot > i64::from(w.interval) + weapons::SETTLE_MS {
                f.burst = 0;
            } else {
                f.burst = (f.burst + 1).min(29);
            }
            f.last_shot = at;
            f.quiet = weapons::quiet(wid);
            f.next_shot = at + i64::from(w.interval);
            f.yaw = yaw;
            f.pitch = pitch;
            if w.magazine > 0 {
                f.mag[slot] -= 1;
            }
        }
        // A launcher's round flies (`nade::SHELL`), and a staff's bolt
        // (`nade::BOLT`, Arena 25): it is no shot that reaches at once.
        // It is heard and seen fired as a shot that meets nothing, at the
        // eye.
        if let Some(kind) = weapons::flies(wid) {
            // It strays as the crosshair says, as a shot does (granskning
            // 0086, fynd 4).
            let kick = weapons::kick(&w, self.fig[i].burst);
            let spread = self.spread(i, at);
            let shots = self.fig[i].shots;
            self.fig[i].shots = shots.wrapping_add(1);
            let k = mix(self.seed ^ (i as u64) << 40 ^ u64::from(shots) << 8);
            let (sx, sy) = weapons::STRAY[(k & 31) as usize];
            let y = (i32::from(yaw) + kick.0 + i32::from(sx) * spread / 1000) as u16;
            let p = (i32::from(pitch) + kick.1 + i32::from(sy) * spread / 1000)
                .clamp(-i32::from(trig::PITCH_MAX), i32::from(trig::PITCH_MAX))
                as i16;
            self.launch_as(i, at, y, p, kind);
            let eye = self.eye_at(i, at);
            self.happened(
                hap::SHOT,
                i as u8,
                NOBODY,
                shown,
                (eye.0 as i32, eye.1 as i32, eye.2 as i32),
            );
            return;
        }
        let spread = self.spread(i, at);
        let kick = weapons::kick(&w, self.fig[i].burst);
        let eye = self.eye_at(i, at);
        let ground = self.ground();
        // The others as they were at `at`.
        let mut at_pos = [Body::REST; SLOTS];
        for (j, slot_pos) in at_pos.iter_mut().enumerate() {
            let g = &self.fig[j];
            // (A passenger is its bike, and the bike its rider: no shot
            // finds it, Arena 32.)
            if g.present && g.alive && j != i && !self.carried(j) {
                *slot_pos = shot::shown(&ground, &self.body_at(j, at));
            }
        }
        let shots = self.fig[i].shots;
        self.fig[i].shots = shots.wrapping_add(1);
        let mut struck = [0u16; SLOTS];
        let mut how = [0i32; SLOTS];
        let mut armour_off = [0u16; SLOTS];
        // The figures hit, in the order the shot reached them: they are
        // put out in that order (granskning 0057, fynd 6).
        let mut order = [0usize; SLOTS];
        let mut reached = [false; SLOTS];
        let mut n_order = 0;
        let noscope = if weapons::scoped(wid) && !self.fig[i].scoped {
            out::NOSCOPE
        } else {
            0
        };
        for pellet in 0..w.pellets {
            let k = mix(self.seed ^ (i as u64) << 40 ^ u64::from(shots) << 8 ^ u64::from(pellet));
            let (sx, sy) = weapons::STRAY[(k & 31) as usize];
            let y = i32::from(yaw) + kick.0 + i32::from(sx) * spread / 1000;
            let p = i32::from(pitch) + kick.1 + i32::from(sy) * spread / 1000;
            let p = p.clamp(-i32::from(trig::PITCH_MAX), i32::from(trig::PITCH_MAX));
            let d = trig::dir(y as u16, p as i16);
            // Through what it can go through, with less harm after it.
            let crossed = shot::crossings(&ground, eye, d, i64::from(w.reach));
            let (wall, kept, through) = shot::pierced(&crossed, w.pierce);
            // What breaks takes the harm of the shot: what it went
            // through, and what it stopped in (Arena 22).
            // What it stops in at last may be a figure before them: then
            // only what lies before the figure takes harm (granskning
            // 0095, fynd 7).
            let mut wears = [(0usize, 0u16, Frac::ZERO); shot::CROSSINGS];
            let mut n_wears = 0;
            for k in 0..crossed.n {
                let (a, _, look) = crossed.solid[k];
                let stopped_in = k == through && a.le(wall) && wall.le(a);
                if (k < through || stopped_in) && maps::look::breaks(look).is_some() {
                    wears[n_wears] = (usize::from(crossed.id[k]), shot::wall_harm(&w, wid), a);
                    n_wears += 1;
                }
            }
            // The figures in its way before the wall, nearest first: it
            // goes through each with less harm after it (`BODY_PIERCE`).
            let mut hits = [(Frac::ZERO, 0usize, Zone::Chest); SLOTS];
            let mut n = 0;
            // Friendly fire is on: a shot stops at whoever is in its
            // way, of either team ([`TEAM_HARM`]); but not at a teammate
            // the shooter stands in, whose body the eye may be inside
            // (`MATE_ROOM`, granskning 0061, fynd 1).
            for (j, pos) in at_pos.iter().enumerate() {
                let g = &self.fig[j];
                if !g.present || !g.alive || j == i || self.carried(j) {
                    continue;
                }
                let (dx, dy) = (i64::from(pos.p.0) - eye.0, i64::from(pos.p.1) - eye.1);
                if !self.foes(i, j) && dx * dx + dy * dy < MATE_ROOM * MATE_ROOM {
                    continue;
                }
                if let Some((t, zone)) = shot::ray_figure(eye, d, pos) {
                    if t.lt(wall) {
                        let mut k = n;
                        while k > 0 && t.lt(hits[k - 1].0) {
                            hits[k] = hits[k - 1];
                            k -= 1;
                        }
                        hits[k] = (t, j, zone);
                        n += 1;
                    }
                }
            }
            // A knife's blow is a swing, not a thread: one that misses by a
            // little still lands on the nearest figure before it within its
            // reach (`KNIFE_CONE`), where nothing stands between, on the
            // part of it nearest the aim.
            if w.magazine == 0 && n == 0 {
                let mut best: Option<(i64, usize, Zone)> = None;
                for (j, pos) in at_pos.iter().enumerate() {
                    let g = &self.fig[j];
                    if !g.present || !g.alive || j == i || self.carried(j) {
                        continue;
                    }
                    let (head, chest) = (shot::head_of(pos), shot::chest_of(pos));
                    let mut part: Option<(i64, i64, Zone)> = None;
                    for (to, zone) in [(chest, Zone::Chest), (head, Zone::Head)] {
                        let v = (to.0 - eye.0, to.1 - eye.1, to.2 - eye.2);
                        let far = geo::isqrt(v.0 * v.0 + v.1 * v.1 + v.2 * v.2);
                        if far == 0 || far > i64::from(w.reach) + shot::BODY_R {
                            continue;
                        }
                        // The cosine of the angle off the blow, in 1000ths.
                        let along =
                            (v.0 * i64::from(d.0) + v.1 * i64::from(d.1) + v.2 * i64::from(d.2))
                                * 1000
                                / (far * i64::from(trig::ONE));
                        if along < KNIFE_CONE || !shot::clear(&ground, eye, to) {
                            continue;
                        }
                        if part.is_none_or(|(a, _, _)| along > a) {
                            part = Some((along, far, zone));
                        }
                    }
                    // The nearest foe in the swing before the nearest of
                    // one's own (granskning 0063, fynd 6).
                    if let Some((_, far, zone)) = part {
                        let rank = (!self.foes(i, j), far);
                        if best.is_none_or(|(b, k, _)| rank < (!self.foes(i, k), b)) {
                            best = Some((far, j, zone));
                        }
                    }
                }
                if let Some((far, j, zone)) = best {
                    hits[0] = (
                        Frac {
                            n: i128::from(far),
                            d: i128::from(trig::ONE),
                        },
                        j,
                        zone,
                    );
                    n = 1;
                }
            }
            let (mut end, mut victim) = (wall, NOBODY);
            // Where it stops: in the wall, or in a figure before it.
            let mut stop = wall;
            let pierce = i64::from(w.pierce);
            for (k, &(t, j, zone)) in hits.iter().take(n).enumerate() {
                let g = &self.fig[j];
                let walls = shot::kept_at(&crossed, &kept, through, t);
                // What it can still go through when it reaches this one:
                // the walls before it and the figures before it taken.
                let after_walls = if walls >= 1000 {
                    pierce
                } else {
                    i64::from(walls) * pierce / 900
                };
                let rest = after_walls - BODY_PIERCE * k as i64;
                // Nothing left of it after the figures before and the
                // walls between: it does not reach this one (granskning
                // 0057, fynd 1).
                if k > 0 && rest <= 0 {
                    stop = hits[k - 1].0;
                    break;
                }
                let left = if k == 0 {
                    walls
                } else {
                    (900 * rest / pierce.max(1)) as u16
                };
                let (hp, ar) = shot::harm(&w, zone, t.units(), g.armour, g.helmet, left);
                // A knife in the back does twice the harm.
                let hp = if w.magazine == 0 && self.stood_behind(i, j, at) {
                    hp.saturating_mul(2)
                } else {
                    hp
                };
                // A barbarian's blade cuts deeper (Arena 23).
                let hp = if w.magazine == 0 && self.faction_of(i) == faction::BARBARIANS {
                    (u32::from(hp) * u32::from(faction::BARBARIAN_KNIFE) / 1000).min(255) as u8
                } else {
                    hp
                };
                let (hp, ar) = if self.foes(i, j) {
                    (hp, ar)
                } else {
                    (team_harm(hp, TEAM_HARM), team_harm(ar, TEAM_HARM))
                };
                let hp = self.tough(j, hp);
                struck[j] += u16::from(hp);
                armour_off[j] += u16::from(ar);
                if !reached[j] {
                    reached[j] = true;
                    order[n_order] = j;
                    n_order += 1;
                }
                how[j] |= noscope
                    | if zone == Zone::Head { out::HEAD } else { 0 }
                    | if walls < 1000 { out::WALL } else { 0 }
                    | if k > 0 { out::BODY } else { 0 }
                    | if self.smoked(eye, t.at(eye, d)) {
                        out::SMOKE
                    } else {
                        0
                    };
                // It is seen to end in the last figure it reaches: a shot
                // through two is seen to go through the first.
                (end, victim) = (t, j as u8);
                if rest <= BODY_PIERCE || k + 1 >= BODIES {
                    stop = t;
                    break;
                }
            }
            if pellet < 3 {
                let e = end.at(eye, d);
                self.happened(
                    hap::SHOT,
                    i as u8,
                    victim,
                    shown,
                    (e.0 as i32, e.1 as i32, e.2 as i32),
                );
            }
            for &(id, harm, a) in &wears[..n_wears] {
                if a.lt(stop) || stop == wall {
                    // A barricade holds against shots but a part
                    // (Arena 27), and what is bricked up whole (Arena 28).
                    let look = self.the_map().solids[id].look;
                    let harm = if maps::look::blast_only(look) {
                        0
                    } else if look == maps::look::BARRICADE {
                        harm / BARRICADE_SHOT
                    } else {
                        harm
                    };
                    self.wear_down(id, harm);
                }
            }
        }
        for &j in &order[..n_order] {
            if struck[j] == 0 && armour_off[j] == 0 {
                continue;
            }
            let g = &mut self.fig[j];
            g.armour = (u16::from(g.armour).saturating_sub(armour_off[j])) as u8;
            if g.armour == 0 {
                g.helmet = false;
            }
            let taken = struck[j].min(u16::from(g.hp));
            let hp = u16::from(g.hp).saturating_sub(struck[j]) as u8;
            g.hp = hp;
            let p = g.pos(now);
            self.dealt(i, j, taken);
            self.happened(
                hap::HIT,
                i as u8,
                j as u8,
                struck[j].min(255) as u8,
                (p.0, p.1, how[j] & out::HEAD),
            );
            if hp == 0 {
                self.put_out(j, i, wid, how[j]);
            } else if self.foes(i, j) {
                bot::hurt(self, j, i);
            }
        }
        // An empty magazine reloads by itself.
        let f = &self.fig[i];
        if w.magazine > 0 && f.mag[slot] == 0 && f.spare[slot] > 0 {
            self.reload(i);
        }
    }

    /// Figure `by` puts out figure `j` with `weapon`, as `how` says
    /// (`out`): who helped, and whether either was blinded, is found here.
    fn put_out(&mut self, j: usize, by: usize, weapon: u8, how: i32) {
        let now = self.t;
        let p = self.fig[j].pos(now);
        let mut how = how;
        if self.fig[by].blind > now && by != j {
            how |= out::BLIND_BY;
        }
        if self.fig[j].blind > now {
            how |= out::BLIND_OUT;
        }
        // Who helped: the one of the others who took the most of its
        // health this round, more than `ASSIST_HP`; and the one who
        // blinded it, when it is still blinded. Neither for a figure that
        // put out itself.
        let (mut assist, mut flash) = (NOBODY, NOBODY);
        if by != j {
            let mut most = ASSIST_HP;
            for k in 0..SLOTS {
                if k != by && k != j && self.harm[k][j] > most {
                    most = self.harm[k][j];
                    assist = k as u8;
                }
            }
            let f = usize::from(self.fig[j].blind_by);
            if self.fig[j].blind > now
                && f < SLOTS
                && f != by
                && f != j
                && self.fig[f].present
                && self.foes(f, j)
            {
                flash = f as u8;
            }
            for k in [assist, flash] {
                if let Some(g) = self.fig.get_mut(usize::from(k)) {
                    g.assists = g.assists.saturating_add(1);
                }
                if flash == assist {
                    break;
                }
            }
        }
        self.fall_from(j);
        {
            let g = &mut self.fig[j];
            g.alive = false;
            g.hp = 0;
            g.deaths = g.deaths.saturating_add(1);
            g.trigger = false;
            g.reload_end = NEVER;
            g.scoped = false;
            g.sprint = false;
            g.motion = g.motion.stopped(self.t);
        }
        self.rewalk(j);
        // A figure put out by its own grenade is nobody's; one put out by
        // its own team costs the one who did it a kill and money.
        if by != j && !self.foes(by, j) {
            let b = &mut self.fig[by];
            b.kills = b.kills.saturating_sub(1);
            b.kills_round = b.kills_round.saturating_sub(1);
            b.money = b.money.saturating_sub(TEAM_KILL_COST);
        } else if by != j {
            let reward = if self.race() {
                race::OUT_MONEY
            } else if matches!(
                weapon,
                nade::AS_WEAPON | weapons::BLAST | weapons::MINED | weapons::BURNT
            ) {
                nade::REWARD
            } else {
                weapons::get(weapon).reward
            };
            let b = &mut self.fig[by];
            b.kills = b.kills.saturating_add(1);
            b.kills_round = b.kills_round.saturating_add(1);
            b.money = b.money.saturating_add(reward).min(MAX_MONEY);
        }
        self.happened(
            hap::OUT,
            by as u8,
            j as u8,
            weapon,
            (p.0, p.1, out::word(how, assist, flash)),
        );
        self.flag_out(j);
        self.race_out(j);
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
        // Off a bike first: it stands where it was ridden.
        if self.fig[i].riding() && self.fig[i].alive {
            self.alight(i);
        }
        let f = &mut self.fig[i];
        let has = match slot {
            0 => f.primary != NONE,
            1 => f.secondary != NONE,
            2 => true,
            s if (nade::SLOT..nade::SLOT + nade::KINDS as u8).contains(&s) => {
                f.nades[usize::from(s - nade::SLOT)] > 0
            }
            weapons::C4_HAND => f.c4 > 0,
            _ => false,
        };
        if !f.alive || !has || f.hand == slot {
            return;
        }
        f.hand = slot;
        f.ready = now
            + i64::from(if slot >= nade::SLOT {
                nade::DRAW
            } else {
                weapons::get(f.weapon()).draw
            });
        f.reload_end = NEVER;
        f.burst = 0;
        f.scoped = false;
        self.rewalk(i);
    }

    fn scope(&mut self, i: usize, on: bool) {
        let f = &mut self.fig[i];
        let on = on && f.alive && weapons::scoped(f.weapon()) && f.reload_end == NEVER;
        if f.scoped != on {
            f.scoped = on;
            // Nobody sprints with the scope up.
            if on {
                f.motion = f.motion.stopped(self.t);
            }
            self.rewalk(i);
        }
    }

    /// Whether figure `i` may buy now.
    pub fn may_buy(&self, i: usize) -> bool {
        if self.alone() {
            return false;
        }
        if self.race() {
            return self.race_may_buy(i);
        }
        let f = &self.fig[i];
        let time = match self.phase {
            Phase::Freeze => true,
            Phase::Play => self.t < self.round_t0 + BUY_TIME,
            _ => false,
        };
        time && f.alive && self.the_map().may_buy(self.side(f.team), f.pos(self.t))
    }

    /// What `item` costs figure `i`, or `None` when it cannot have it.
    pub fn price(&self, i: usize, item: u8) -> Option<u16> {
        // Where everyone is on their own nothing is bought.
        if self.alone() {
            return None;
        }
        if self.race() {
            return self.race_price(i, item);
        }
        let f = &self.fig[i];
        // What the faction's shop sells (Arena 25).
        let fac = self.faction_of(i);
        if !faction::sells(fac, item) {
            return None;
        }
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
            gear::BLADE..=gear::LAST_BLADE => {
                let k = usize::from(item - gear::BLADE);
                (k > 0 && usize::from(f.blade) != k).then_some(weapons::blade::PRICE[k])
            }
            w if w > 0 && usize::from(w) < weapons::WEAPONS.len() => {
                let w = weapons::get(item);
                let have = match w.slot {
                    Slot::Primary => f.primary,
                    _ => f.secondary,
                };
                (have != item).then_some(w.price)
            }
            gear::NADE..=gear::LAST_NADE => {
                let k = usize::from(item - gear::NADE);
                (f.nades[k] == 0).then_some(faction::nade_price(fac, k))
            }
            // Not where nothing breaks, as on Gården (granskning 0104,
            // fynd 8).
            gear::C4 => {
                (f.c4 == 0 && self.the_map().break_ids().next().is_some()).then_some(gear::C4_PRICE)
            }
            _ => None,
        }
    }

    pub(crate) fn buy(&mut self, i: usize, item: u8) {
        if self.race() {
            self.race_buy(i, item);
            return;
        }
        if !self.may_buy(i) {
            return;
        }
        let Some(price) = self.price(i, item) else {
            return;
        };
        if self.fig[i].money < price {
            return;
        }
        let fac = self.faction_of(i);
        let f = &mut self.fig[i];
        f.money -= price;
        match item {
            gear::VEST => f.armour = FULL,
            gear::VEST_HELMET => {
                f.armour = FULL;
                f.helmet = true;
            }
            gear::NADE..=gear::LAST_NADE => {
                let k = usize::from(item - gear::NADE);
                f.nades[k] = faction::nades_bought(fac, k);
            }
            gear::BLADE..=gear::LAST_BLADE => f.blade = item - gear::BLADE,
            gear::C4 => f.c4 = 1,
            _ => self.give(i, item),
        }
        if self.flag_game() {
            self.keep_kit(i);
        }
    }

    /// Weapon `item` in figure `i`'s hand as one bought is, whatever its
    /// faction's shop sells: what a purchase does, and for the moments
    /// of the page's conformance cases and the tests (Arena 25). What
    /// it had in that slot falls at its feet.
    pub fn give(&mut self, i: usize, item: u8) {
        let now = self.t;
        let w = weapons::get(item);
        let slot = match w.slot {
            Slot::Primary => 0,
            _ => 1,
        };
        let f = &self.fig[i];
        let had = if slot == 0 { f.primary } else { f.secondary };
        // (In a race what was in the slot is gone: nothing lies on the
        // track but what the track has, Arena 32.)
        if had != NONE && !self.race() {
            let b = f.body(now);
            let feet = self.ground().stand(b.p, b.z).z;
            self.let_fall(i, slot, (b.p.0, b.p.1, feet));
        }
        let f = &mut self.fig[i];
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

    /// Figure `i`'s player moves from `at`: the figure is taken on from
    /// the body it was then, no earlier than [`LAG`] ago or its last
    /// change of course that was not its player's. `go` is the direction,
    /// whether to move, to walk and to duck; with `jump` it leaves the
    /// ground at that moment, if it stood on it.
    /// The moment a move of figure `i` that reaches back to `from` takes
    /// effect from: `from`, unless another has since come to where `i`
    /// was then, on a course taken while `i` went as it did. Its way held
    /// only as `i` went; from the latest such course on (granskning 0063,
    /// fynd 2).
    pub fn around(&self, i: usize, from: i64) -> i64 {
        let now = self.t;
        if from >= now {
            return from;
        }
        let b = self.body_at(i, from);
        let mut t = from;
        for (k, g) in self.fig.iter().enumerate() {
            if k == i || !g.present || !g.alive || g.course().t <= from {
                continue;
            }
            let q = g.body(now).p;
            if (i64::from(q.0) - i64::from(b.p.0)).abs() > BLOCK_NEAR
                || (i64::from(q.1) - i64::from(b.p.1)).abs() > BLOCK_NEAR
            {
                continue;
            }
            let mut at = from + BLOCK_EVERY / 2;
            let mut came = false;
            while at <= now && !came {
                came = touches(&block_of(&self.body_at(k, at)), &b);
                at += BLOCK_EVERY / 2;
            }
            if came || touches(&block_of(&g.body(now)), &b) {
                t = t.max(g.course().t);
            }
        }
        t
    }

    /// A move of figure `i`'s own, as a bot makes it: no slide.
    fn moved(&mut self, i: usize, at: i64, go: (u8, bool, bool, bool), jump: bool, sprint: bool) {
        self.moved_as(i, at, go, jump, (sprint, false));
    }

    fn moved_as(
        &mut self,
        i: usize,
        at: i64,
        go: (u8, bool, bool, bool),
        jump: bool,
        (sprint, slide): (bool, bool),
    ) {
        // A passenger goes where its bike goes (Arena 32).
        if self.carried(i) {
            return;
        }
        let now = self.t;
        let from = self.around(i, at.clamp(self.fig[i].settled.max(now - LAG), now));
        // A move that the figure's memory has no room for is not taken;
        // the page says a move again when the room does not have it.
        if !self.remembers_after(i, from) {
            return;
        }
        let mut b = self.body_at(i, from);
        let may = self.may_walk();
        let f = &mut self.fig[i];
        let (dir, moving, mut walking, duck) = go;
        // On a bike back slowly (granskning 0088, fynd 8; 0092, fynd 8);
        // sideways it goes as fast as forward, skidding (Arena 21).
        if f.riding()
            && moving
            && motion::within(dir.wrapping_add(128), f.yaw, motion::SPRINT_ANGLE)
        {
            walking = true;
        }
        // A slide is the second of two quick presses of the duck: the
        // page counts them and says so with the move (Arena 21).
        let pressed = duck && !f.duck && slide;
        (f.dir, f.moving, f.walking, f.duck) = (dir, moving, walking, duck);
        // Bots do not sprint (Arena 20). In a race a rider's press of
        // the sprint asks for a boost, once a press (Arena 32).
        let pressed_sprint = sprint && !f.sprint;
        f.sprint = sprint && !f.bot;
        if pressed_sprint && self.setup.mode == mode::RACE && race::rides(i) {
            self.race.asked |= 1 << race::bike_of(i);
        }
        f.settled = from;
        self.take_motion(i, from, pressed);
        let f = &self.fig[i];
        if jump && f.alive && may {
            // A jump ends a slide, and a player's jump against an edge
            // climbs it; a bot jumps as ever, and so does a bike
            // (granskning 0092, fynd 6).
            if f.motion.sliding_at(from) {
                self.fig[i].motion = self.fig[i].motion.stopped(from);
            }
            if self.fig[i].bot || self.fig[i].riding() {
                b.jump();
            } else {
                let w = self.wanted_at(i, from);
                let d = w.d[usize::from(b.ducked)];
                self.ground().leap(&mut b, d);
            }
        }
        self.set_course(i, from, b);
        self.motion_since(i, from);
    }

    /// A pull of the trigger at `at` by figure `i`'s player. Its stamp
    /// says when the player pulled it, and shots are spaced by their
    /// stamps: each takes the weapon's time after the one before, never
    /// less, so that a page whose answers came late can catch up but none
    /// can fire faster than the weapon. A stamp counts from [`LAG`] ago at
    /// the earliest, and the shot is tested where the others were then.
    fn pulled(&mut self, i: usize, at: i64, yaw: u16, pitch: i16, force: u8) {
        let now = self.t;
        let f = &self.fig[i];
        // Hands on the bar: one who rides fires nothing; and nobody in the
        // first seconds of a race (Arena 32).
        if !self.may_fight() || !f.alive || f.riding() || self.holds_fire_at(i) {
            return;
        }
        // A pull of the trigger ends a building (Arena 22), and a shadow
        // (Arena 23).
        self.fig[i].build = NO_BUILD;
        if self.shadowed(i) {
            self.fig[i].ability_t = now - faction::lasts(faction::INFILTRATORS);
        }
        let f = &self.fig[i];
        // A pull of the trigger ends a sprint (granskning 0092, fynd 1).
        if f.motion.sprints_at(now) {
            self.fig[i].motion = self.fig[i].motion.stopped(now);
            self.rewalk(i);
        }
        let f = &self.fig[i];
        // Explosive in hand: set on the floor (Arena 27).
        if f.hand == weapons::C4_HAND {
            let stamp = at.clamp(now - LAG, now);
            if f.c4 > 0 && stamp >= f.ready - RATE_SLACK && self.remembers_after(i, now) {
                self.set_c4(i, yaw);
            }
            return;
        }
        if f.nade_in_hand().is_some() {
            let stamp = at.clamp(now - LAG, now);
            // A throw changes what is in hand, and so how fast the
            // figure goes: a new course, taken only with room for it.
            if stamp >= f.ready - RATE_SLACK && self.remembers_after(i, now) {
                self.throw(i, yaw, pitch, force);
            }
            return;
        }
        let w = &weapons::pull(f.weapon(), force);
        let slot = usize::from(f.hand.min(1));
        let loaded = w.magazine == 0 || f.mag[slot] > 0;
        let stamp = at.clamp(now - LAG, now);
        // The wait is after a pull, the one of that pull's own: with the
        // same weapon, the last pull's; with another, this one's.
        let gap = if f.gap_of == f.weapon() {
            f.gap
        } else {
            w.interval
        };
        let due = f.last_stamp + i64::from(gap);
        let spaced = stamp >= due - RATE_SLACK;
        let ready = stamp >= f.ready - RATE_SLACK;
        if !loaded || f.reload_end != NEVER || !spaced || !ready {
            return;
        }
        // Never earlier than the last shot, whatever the page's clock says.
        let at = stamp.max(f.last_shot);
        let w = *w;
        self.fire(i, at, yaw, pitch, &w);
        // The next shot is due a whole interval after this one was due: a
        // shot let in a little early does not make the next one early.
        self.fig[i].last_stamp = stamp.max(due);
        self.fig[i].gap = w.interval;
        self.fig[i].gap_of = self.fig[i].weapon();
    }

    /// Player `i`, out, takes over the bot `j` of its team that stands:
    /// its body, health, armour, weapons and grenades become the
    /// player's, and the bot is out for the rest of the round without its
    /// being counted against it. What the player has earned (money, what
    /// it has put out and taken) stays its own. Only while the room
    /// allows it (`Setup::takeover`) and a round is played.
    fn take_over(&mut self, i: usize, j: usize) {
        if !self.setup.takeover || self.alone() || self.phase != Phase::Play || i == j || j >= SLOTS
        {
            return;
        }
        let (f, b) = (&self.fig[i], &self.fig[j]);
        if f.bot || f.alive || !b.present || !b.bot || !b.alive || b.team != f.team {
            return;
        }
        let now = self.t;
        let b = self.fig[j];
        let f = &mut self.fig[i];
        f.alive = true;
        f.hp = b.hp;
        f.armour = b.armour;
        f.helmet = b.helmet;
        f.b = b.b;
        f.t = b.t;
        f.want = b.want;
        f.run = b.run;
        f.run_end = b.run_end;
        f.dir = b.dir;
        f.hist = b.hist;
        f.hist_at = b.hist_at;
        f.hist_len = b.hist_len;
        f.yaw = b.yaw;
        f.pitch = b.pitch;
        f.scoped = false;
        f.primary = b.primary;
        f.secondary = b.secondary;
        f.hand = b.hand;
        f.mag = b.mag;
        f.spare = b.spare;
        f.ready = b.ready.max(now);
        f.next_shot = b.next_shot.max(now);
        f.reload_end = b.reload_end;
        f.burst = 0;
        f.last_shot = b.last_shot;
        f.last_stamp = b.last_stamp;
        f.gap = b.gap;
        f.gap_of = b.gap_of;
        f.trigger = false;
        f.nades = b.nades;
        // And its explosive (granskning 0104, fynd 3).
        f.c4 = b.c4;
        f.blind = b.blind;
        f.blind_t = b.blind_t;
        f.blind_by = b.blind_by;
        // What the abilities did to the bot, and when its own is ready
        // again, are the player's now (granskning 0096, fynd 7).
        f.ability_ready = b.ability_ready;
        f.ability_t = b.ability_t;
        f.tough_until = b.tough_until;
        f.scanned_until = b.scanned_until;
        // What the bot was dealt is the player's now: whoever helped put
        // it out helped put out the player.
        for row in self.harm.iter_mut() {
            row[i] = row[j];
            row[j] = 0;
        }
        let f = &mut self.fig[i];
        // It stands where the bot stood, wanting nothing until its player
        // says what; nothing the player asked before now moves it.
        f.moving = false;
        f.walking = false;
        f.duck = false;
        f.settled = now;
        let g = &mut self.fig[j];
        g.alive = false;
        g.hp = 0;
        g.trigger = false;
        g.reload_end = NEVER;
        g.scoped = false;
        g.nades = [0; nade::KINDS];
        g.c4 = 0;
        self.rewalk(i);
        self.rewalk(j);
        let p = self.fig[i].pos(now);
        self.happened(hap::TAKE, i as u8, j as u8, 0, (p.0, p.1, 0));
    }

    fn free_slot(&self, team: u8) -> Option<usize> {
        (0..2 * self.places()).find(|&i| !self.fig[i].present && i % 2 == usize::from(team))
    }

    fn seat(&mut self, i: usize, bot: bool, name: &[u8]) {
        let mut clean = [0u8; NAME];
        let n = wire::clean_name(name, &mut clean);
        // In a race a team is a bike, its two places side by side.
        let team = if self.race() {
            race::bike_of(i) as u8
        } else {
            (i % 2) as u8
        };
        let f = &mut self.fig[i];
        *f = Figure::EMPTY;
        f.present = true;
        f.bot = bot;
        f.team = team;
        f.name = clean;
        f.name_len = n as u8;
        f.alive = false;
        f.mind.skill = 1;
        self.joins = self.joins.wrapping_add(1);
        self.fig[i].since = self.joins;
        // Whoever had the place before: what it took and was dealt is not
        // the newcomer's (granskning 0057, fynd 2).
        for k in 0..SLOTS {
            self.harm[i][k] = 0;
            self.harm[k][i] = 0;
        }
        let t = self.t;
        let (p, z, face) = self.home(i);
        self.fig[i].b = self.ground().stand(p, z);
        self.fig[i].t = t;
        self.fig[i].yaw = face;
        self.rewalk(i);
        // A figure that comes in while the round has not begun yet stands
        // in it at once.
        if self.phase == Phase::Freeze {
            let alone = self.alone();
            let f = &mut self.fig[i];
            f.alive = true;
            f.hp = FULL;
            if alone {
                Self::bare_alone(f);
                self.woke = self.woke.saturating_add(1);
            } else {
                self.gifts(i);
            }
            self.place_on(i, p, z, face);
            if self.fig[i].bot && !self.alone() {
                bot::buy(self, i);
            }
        }
        self.flag_comes_in(i);
    }

    /// Where figure `i` stands when it comes in, and which way it faces:
    /// its team's place, or where everyone is on their own the place of
    /// the map's where figures wake that is furthest from everyone who
    /// stands (the first of them, when as far), facing the middle.
    fn home(&self, i: usize) -> (P, i32, u16) {
        let map = self.the_map();
        if self.race() {
            let at = self.track().grid[race::bike_of(i) % race::BIKES];
            return (at, 0, 16_384);
        }
        if self.alone() && !map.wake.is_empty() {
            let now = self.t;
            let apart = |w: &(i32, i32, i32)| {
                (0..SLOTS)
                    .filter(|&j| j != i && self.fig[j].present && self.fig[j].alive)
                    .map(|j| geo::dist2((w.0, w.1), self.fig[j].pos(now)))
                    .min()
                    .unwrap_or(i64::MAX)
            };
            let mut best = (map.wake[0], apart(&map.wake[0]));
            for w in &map.wake[1..] {
                let d = apart(w);
                if d > best.1 {
                    best = (*w, d);
                }
            }
            let w = best.0;
            (
                (w.0, w.1),
                w.2,
                trig::yaw_of(-i64::from(w.0), -i64::from(w.1)),
            )
        } else {
            let side = self.side(self.fig[i].team);
            (map.spawn(side, i / 2), map.spawn_z, map.facing(side))
        }
    }

    /// A figure as it wakes where everyone is on their own: its knife and
    /// nothing else.
    fn bare_alone(f: &mut Figure) {
        f.primary = NONE;
        f.secondary = NONE;
        f.hand = Slot::Knife as u8;
        f.mag = [0; 2];
        f.spare = [0; 2];
        f.armour = 0;
        f.helmet = false;
        f.nades = [0; nade::KINDS];
        f.c4 = 0;
        f.money = 0;
    }

    fn unseat(&mut self, i: usize) {
        // One who goes with the flag lets it fall (Arena 26).
        self.flag_falls(i);
        // One who goes on a bike leaves it where it was (granskning 0088,
        // fynd 3).
        if self.fig[i].riding() && self.fig[i].alive {
            self.alight(i);
        }
        // One who woke as the game was dealt and goes before it begins
        // was not there when it began: the one in its place is counted
        // instead (granskning 0058, fynd 4).
        let f = &self.fig[i];
        if self.phase == Phase::Freeze && self.alone() && f.present && f.alive {
            self.woke = self.woke.saturating_sub(1);
        }
        self.fig[i] = Figure::EMPTY;
    }

    /// No team with more than its places (`State::places`) while one of
    /// them is a bot: the last bots go. The people stay, more than the
    /// places or not.
    fn trim(&mut self) {
        if self.race() {
            return;
        }
        for i in (0..SLOTS).rev() {
            let f = &self.fig[i];
            if f.present && f.bot && self.members(f.team) > self.places() {
                self.unseat(i);
            }
        }
    }

    /// Fill both teams with bots to their places (`State::places`) while
    /// there are people, in a room that has bots.
    fn fill(&mut self) {
        if self.people() == 0 || !self.setup.fill {
            return;
        }
        for i in 0..SLOTS {
            if !self.fig[i].present && self.race() {
                let name = bot::name(i);
                self.seat(i, true, name);
                self.fig[i].mind.skill = (self.below(3) + 1) as u8;
                continue;
            }
            if !self.fig[i].present && self.members((i % 2) as u8) < self.places() {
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
        self.join_with(name, None)
    }

    /// As [`State::join`]; the first person into a room says what it
    /// plays, when the page said what that person wants.
    pub fn join_with(&mut self, name: &[u8], setup: Option<Setup>) -> Option<usize> {
        self.join_as(name, setup, false)
    }

    /// As [`State::join_with`]; with `public`, the first person makes
    /// the room a public one ([`State::public`]).
    ///
    /// A public room plays its game as everyone who asks for a public
    /// room of that game expects it: every map in turn, bots that fill
    /// the teams, at the level most people take; only the game is the
    /// first one's choice. And one who asks for a public room is not let
    /// into a room that is not public, or that plays another game: a
    /// room made by hand under a public room's code, or with a page of
    /// one's own, takes no one in who chose "play now" (the server says
    /// the room is full, and the page asks for the next).
    pub fn join_as(&mut self, name: &[u8], setup: Option<Setup>, public: bool) -> Option<usize> {
        self.join_seat(name, setup, public, 0)
    }

    /// As [`State::join_as`]; in a race the person first rides with a
    /// person who rides with a bot, and else takes the seat it asked for
    /// when one is free of people: 1 a rider's, 2 a passenger's, 0 either
    /// (`race::State::race_place_for`, Arena 32 and granskning 0121).
    /// Elsewhere `seat` is not looked at.
    pub fn join_seat(
        &mut self,
        name: &[u8],
        setup: Option<Setup>,
        public: bool,
        seat: u8,
    ) -> Option<usize> {
        let asked = setup.map(|s| {
            let s = s.clean();
            if public {
                Setup {
                    mode: s.mode,
                    ..Setup::DEFAULT
                }
            } else {
                s
            }
        });
        if self.people() == 0 {
            if let Some(setup) = asked {
                self.setup = setup;
                self.public = public;
                self.pick_map();
            }
        } else if public && !(self.public && asked.is_some_and(|s| s.mode == self.setup.mode)) {
            return None;
        }
        if self.race() {
            let i = self.race_place_for(seat)?;
            if self.fig[i].present {
                self.race_take_place(i, name);
            } else {
                self.seat(i, false, name);
            }
            self.happened(hap::JOIN, i as u8, race::bike_of(i) as u8, 0, (0, 0, 0));
            self.fill();
            if self.phase == Phase::Lobby {
                self.settle();
            }
            // The place the server knows it by: the one it sits in, as
            // the race has seated those who came before (`Race::seat`).
            return Some(self.slot_of(i));
        }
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
        if people(self, order[0]) >= self.places() {
            order.swap(0, 1);
        }
        for team in order {
            if people(self, team) >= self.places() {
                continue;
            }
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
                self.trim();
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
        let i = self.seat_of(i);
        if i >= SLOTS || !self.fig[i].present || self.fig[i].bot {
            return;
        }
        self.disown_rolling(i);
        // In a race a bot rides on in the place (Arena 32).
        if self.race() && self.people() > 1 {
            self.race_leave(i);
            self.happened(hap::LEAVE, i as u8, 0, 0, (0, 0, 0));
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
    ///
    /// `i` is the place the person came in at, as the room's server knows
    /// it; in a race it may sit in the other place on its bike, or on
    /// another bike ([`State::seat_of`]).
    pub fn input(&mut self, i: usize, input: Input) {
        let i = self.seat_of(i);
        if i >= SLOTS || !self.fig[i].present || self.fig[i].bot {
            return;
        }
        if let Some(seq) = input.seq() {
            if !newer(seq, self.fig[i].ack) {
                return;
            }
            self.fig[i].ack = seq;
        }
        // A rider in a race keeps its hands on the bar: it takes no
        // weapon, raises no scope, drops and takes up nothing, and takes
        // over nobody (Arena 32).
        if self.race()
            && matches!(
                input,
                Input::Hand { .. }
                    | Input::Scope { .. }
                    | Input::Drop { .. }
                    | Input::Pick { .. }
                    | Input::Take { .. }
                    | Input::Build { .. }
            )
            && (race::rides(i) || !matches!(input, Input::Hand { .. } | Input::Scope { .. }))
        {
            return;
        }
        match input {
            Input::Move {
                t,
                dir,
                moving,
                walking,
                duck,
                jump,
                sprint,
                slide,
                ..
            } => {
                // A step ends a building: the key is held standing
                // (granskning 0095, fynd 8).
                if moving {
                    self.fig[i].build = NO_BUILD;
                }
                self.moved_as(i, t, (dir, moving, walking, duck), jump, (sprint, slide))
            }
            Input::Aim { yaw, pitch } => {
                let now = self.t;
                let f = &mut self.fig[i];
                f.yaw = yaw;
                f.pitch = pitch.clamp(-trig::PITCH_MAX, trig::PITCH_MAX);
                // A sprint goes the way the figure faces: it ends when the
                // figure faces another way, and one asked for begins when
                // it faces the way it runs (granskning 0092, fynd 1). The
                // moves of a question are taken before its aim, so a move
                // made in a quick turn is taken with the aim before it;
                // this aim has the last word.
                if self.remembers_after(i, now) {
                    let was = self.fig[i].motion;
                    self.take_motion(i, now, false);
                    if self.fig[i].motion.settled(now) == was.settled(now) {
                        self.fig[i].motion = was;
                    } else {
                        self.rewalk(i);
                    }
                }
            }
            Input::Shot {
                t,
                yaw,
                pitch,
                force,
                ..
            } => self.pulled(i, t, yaw, pitch, force),
            Input::Take { slot, .. } => self.take_over(i, usize::from(slot)),
            Input::Reload { .. } => self.reload(i),
            // Each of these can change how fast the figure goes, which
            // is a new course: none is taken without room for it. The
            // page takes the room's word for what is in hand, so a
            // player whose key was not taken sees it and presses again.
            Input::Hand { slot, .. } if self.remembers_after(i, self.t) => self.take(i, slot),
            Input::Scope { on, .. } if self.remembers_after(i, self.t) => self.scope(i, on),
            Input::Buy { item, .. } if self.remembers_after(i, self.t) => self.buy(i, item),
            Input::Drop { .. } if self.remembers_after(i, self.t) => self.drop_held(i),
            Input::Pick { id, .. } if self.remembers_after(i, self.t) => self.pick(i, id),
            Input::Hand { .. }
            | Input::Scope { .. }
            | Input::Buy { .. }
            | Input::Drop { .. }
            | Input::Pick { .. } => {}
            // Only the host's word counts, and only for something else
            // than what is played.
            Input::Setup { setup, .. } => {
                if self.host() == Some(i) && setup.clean() != self.setup {
                    if self.may_start_match() {
                        self.happened(hap::SETUP, i as u8, 0, 0, (0, 0, 0));
                        self.set_up(setup);
                    } else {
                        self.pending = Some((i as u8, setup));
                    }
                }
            }
            // Only the host's, and not in the lobby, where nothing is
            // played to start again. Where everyone is on their own the
            // wins of the games before are kept, as when a game ends
            // (granskning 0064, fynd 6).
            Input::Restart { .. } => {
                if self.host() == Some(i) && self.phase != Phase::Lobby && self.may_start_match() {
                    self.happened(hap::RESTART, i as u8, 0, 0, (0, 0, 0));
                    self.pending = None;
                    self.start_match(self.alone());
                }
            }
            Input::Build { t, on, .. } => self.build_at(i, t, on),
            Input::Ability { yaw, pitch, .. } => {
                if self.fig[i].alive {
                    let f = &mut self.fig[i];
                    f.yaw = yaw;
                    f.pitch = pitch.clamp(-trig::PITCH_MAX, trig::PITCH_MAX);
                }
                // In a race the key uses the bike's item (Arena 32).
                if self.race() {
                    self.race_use(i);
                } else {
                    self.use_ability(i)
                }
            }
        }
    }

    /// The barricade figure `i` may build, by its number and its place in
    /// the map's list: the nearest not built within [`BUILD_REACH`] of its
    /// middle, on its own team's half, while barricades may be built
    /// ([`State::may_build`]), and not where the figure itself stands in
    /// its way. None where everyone is on their own.
    pub fn buildable(&self, i: usize) -> Option<(usize, usize)> {
        let f = &self.fig[i];
        if !self.may_build() || !f.alive || f.riding() {
            return None;
        }
        let b = f.body(self.t);
        let mid = (
            i64::from(b.p.0),
            i64::from(b.p.1),
            i64::from(b.z) + i64::from(M),
        );
        // In the zone game only the defenders build.
        if self.setup.mode == mode::ZONES && f.team == self.attack {
            return None;
        }
        let map = self.the_map();
        let half = self.side(f.team);
        map.break_ids()
            .filter(|&(n, k)| {
                let s = &map.solids[k];
                // The first side's half is where x is less than nothing.
                let ours = u8::from(s.x0 + s.x1 > 0) == half;
                s.look == maps::look::BARRICADE
                    && self.gone & 1 << n != 0
                    && ours
                    // Not from where it is to stand (granskning 0095,
                    // fynd 1).
                    && !in_the_way(f, self.t, s)
            })
            .map(|(n, k)| (box_apart(mid, &map.solids[k]), n, k))
            .filter(|&(far, _, _)| far <= i64::from(BUILD_REACH))
            .min()
            .map(|(_, n, k)| (n, k))
    }

    /// Whether barricades may be built now: in a game of teams, from the
    /// freeze before a round until [`BUILD_WINDOW`] into it (Arena 22).
    pub fn may_build(&self) -> bool {
        !self.alone()
            && match self.phase {
                Phase::Freeze => true,
                Phase::Play => self.t < self.round_t0 + FREEZE + BUILD_WINDOW,
                _ => false,
            }
    }

    /// Figure `i`'s player holds the key that builds from `t`, or lets it
    /// go: it begins on the barricade it may build, and is done
    /// [`BUILD_MS`] later if it is still within reach and holds on.
    fn build_at(&mut self, i: usize, t: i64, on: bool) {
        if !on {
            self.fig[i].build = NO_BUILD;
            return;
        }
        if self.fig[i].build != NO_BUILD {
            return;
        }
        let Some((n, _)) = self.buildable(i) else {
            return;
        };
        let now = self.t;
        let f = &mut self.fig[i];
        f.build = n as u8;
        f.build_t0 = t.clamp(now - LAG, now);
        f.build_waits = 0;
    }

    /// Figure `i`'s building is done, if it may be: the barricade stands
    /// when it is still not built, the figure still within reach, and
    /// nobody where it is to stand; with somebody there it waits
    /// [`BUILD_WAIT`] and tries again, [`BUILD_TRIES`] times at most.
    fn built(&mut self, i: usize) {
        let n = usize::from(self.fig[i].build);
        let Some((b, k)) = self.buildable(i).filter(|&(b, _)| b == n).or_else(|| {
            // (Past the time barricades may be begun, one begun in it is
            // finished.)
            let map = self.the_map();
            let f = &self.fig[i];
            let k = map.break_ids().find(|&(b, _)| b == n)?.1;
            let body = f.body(self.t);
            let mid = (
                i64::from(body.p.0),
                i64::from(body.p.1),
                i64::from(body.z) + i64::from(M),
            );
            (f.alive
                && self.gone & 1 << n != 0
                && box_apart(mid, &map.solids[k]) <= i64::from(BUILD_REACH))
            .then_some((n, k))
        }) else {
            self.fig[i].build = NO_BUILD;
            return;
        };
        let now = self.t;
        let s = self.the_map().solids[k];
        let in_way = self
            .fig
            .iter()
            .any(|g| g.present && g.alive && in_the_way(g, now, &s));
        if in_way {
            // It waits a second at most, and then the key is to be let go
            // and held again (granskning 0095, fynd 1).
            let f = &mut self.fig[i];
            if f.build_waits >= BUILD_TRIES {
                f.build = NO_BUILD;
            } else {
                f.build_waits += 1;
                f.build_t0 += BUILD_WAIT;
            }
            return;
        }
        self.fig[i].build = NO_BUILD;
        self.gone &= !(1 << b);
        self.wear[b] = 0;
        let mid = ((s.x0 + s.x1) / 2, (s.y0 + s.y1) / 2, (s.z0 + s.z1) / 2);
        self.happened(hap::BUILT, b as u8, i as u8, s.look, mid);
        self.ground_changed(&s);
    }

    /// Figure `i` uses its faction's ability now, if it may: alive, in a
    /// round's play, and ready again (Arena 23).
    pub(crate) fn use_ability(&mut self, i: usize) {
        let now = self.t;
        let fac = self.faction_of(i);
        let f = &self.fig[i];
        if fac == faction::NONE
            || !f.alive
            || self.phase != Phase::Play
            || now < f.ability_ready
            || f.riding()
        {
            return;
        }
        let me = f.body(now);
        let team = f.team;
        let f = &mut self.fig[i];
        f.ability_t = now;
        f.ability_ready = now + faction::wait(fac);
        match fac {
            // A war cry: those of its team within its reach take less
            // harm for a while.
            faction::BARBARIANS => {
                for g in self.fig.iter_mut() {
                    if !g.present || !g.alive || g.team != team {
                        continue;
                    }
                    let p = g.body(now).p;
                    let (dx, dy) = (
                        i64::from(p.0) - i64::from(me.p.0),
                        i64::from(p.1) - i64::from(me.p.1),
                    );
                    if dx * dx + dy * dy <= i64::from(faction::CRY_REACH).pow(2) {
                        g.tough_until = now + faction::lasts(fac);
                    }
                }
            }
            // A scan: those of the other team within its reach are shown
            // through walls to its team for a while.
            faction::CYBORGS => {
                for g in self.fig.iter_mut() {
                    if !g.present || !g.alive || g.team == team {
                        continue;
                    }
                    let p = g.body(now);
                    let (dx, dy, dz) = (
                        i64::from(p.p.0) - i64::from(me.p.0),
                        i64::from(p.p.1) - i64::from(me.p.1),
                        i64::from(p.z) - i64::from(me.z),
                    );
                    if dx * dx + dy * dy + dz * dz <= i64::from(faction::SCAN_REACH).pow(2) {
                        g.scanned_until = now + faction::lasts(fac);
                    }
                }
            }
            // A fireball the way it looks, and a cloud of gas thrown.
            faction::MAGES => {
                let (yaw, pitch) = (self.fig[i].yaw, self.fig[i].pitch);
                self.launch_as(i, now, yaw, pitch, nade::FIREBALL);
            }
            faction::CHEMISTS => self.toss_gas(i),
            _ => {}
        }
        let at = (me.p.0, me.p.1, me.z);
        self.happened(hap::ABILITY, i as u8, fac, 0, at);
    }

    /// Whether figure `i` is in its shadow now: an infiltrator in the
    /// seconds after it used its ability, until it fires (Arena 23).
    pub fn shadowed(&self, i: usize) -> bool {
        self.faction_of(i) == faction::INFILTRATORS
            && self.t < self.fig[i].ability_t + faction::lasts(faction::INFILTRATORS)
    }

    /// The harm `harm` that reaches figure `j`: a third less while a war
    /// cry holds (Arena 23).
    pub(crate) fn tough(&self, j: usize, harm: u8) -> u8 {
        if self.t < self.fig[j].tough_until {
            (u16::from(harm) * 2 / 3) as u8
        } else {
            harm
        }
    }

    /// The weapons in the game, for the page.
    pub fn weapons() -> &'static [weapons::Weapon] {
        &WEAPONS
    }

    /// Units in a metre.
    pub const METRE: i32 = M;
}

/// Rounds of bots alone, for the tests and for `examples/rounds.rs` to
/// see how a game goes: how long its rounds are and who wins them.
pub mod sim {
    use super::{hap, Phase, Setup, State, SLOTS};

    /// The most rounds that are played at once.
    pub const MOST: usize = 128;

    /// What some rounds came to.
    #[derive(Clone, Debug)]
    pub struct Rounds {
        /// How long each of the first `n` rounds was played, in ms, the
        /// freeze not counted.
        pub lengths: [i64; MOST],
        pub n: usize,
        /// Rounds the attackers won (the first team, where nobody
        /// attacks), rounds won by holding a zone, and rounds the time
        /// ran out of.
        pub attackers: usize,
        pub by_zone: usize,
        pub by_time: usize,
    }

    impl Rounds {
        /// The lengths of the rounds played.
        pub fn lengths(&self) -> &[i64] {
            &self.lengths[..self.n]
        }

        /// The middle one of the lengths.
        pub fn median(&self) -> i64 {
            let mut l = self.lengths;
            l[..self.n].sort_unstable();
            l[self.n / 2]
        }

        /// How many rounds were shorter than `ms`.
        pub fn under(&self, ms: i64) -> usize {
            self.lengths().iter().filter(|l| **l < ms).count()
        }
    }

    /// Play `rounds` rounds of `setup` in a room opened with `seed`. Two
    /// people are in it, one in each team, and stand out of every round:
    /// the teams are four bots each.
    pub fn play(setup: Setup, seed: u64, rounds: usize) -> Rounds {
        let mut s = State::new();
        s.open(seed);
        let a = s.join_with(b"Ett", Some(setup)).unwrap_or(0);
        let b = s.join(b"Tva").unwrap_or(1);
        let mut out = Rounds {
            lengths: [0; MOST],
            n: 0,
            attackers: 0,
            by_zone: 0,
            by_time: 0,
        };
        let rounds = rounds.min(MOST);
        let mut seen = s.hap_seq;
        let mut began = 0;
        let mut now = 0;
        while out.n < rounds && now < 3_600_000 * 4 {
            now += 50;
            s.advance(now);
            if s.phase == Phase::Freeze {
                for i in [a, b] {
                    if i < SLOTS && s.fig[i].alive {
                        s.fig[i].alive = false;
                        s.fig[i].hp = 0;
                    }
                }
                began = s.phase_end;
            }
            while seen != s.hap_seq {
                let h = s.haps[seen as usize % super::HAPS];
                seen = seen.wrapping_add(1);
                if h.kind == hap::ROUND && out.n < MOST {
                    out.lengths[out.n] = h.t - began;
                    out.n += 1;
                    out.attackers += usize::from(h.a == s.attack);
                    out.by_zone += usize::from(h.b == 2);
                    out.by_time += usize::from(h.b == 1);
                }
            }
        }
        out
    }
}
