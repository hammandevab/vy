//! Kullen's rules: a hill, guards round the beacon at its top, and up to four
//! who light it again.
//!
//! The same code runs in the page and in the room on the server
//! (`vy_rules::room`), so nothing here draws, listens to a key or asks what
//! time it is. What a player sees follows from [`World`] alone.
//!
//! - `hill.rs` is the place.
//! - `guards.rs` is what those who guard it do.
//! - Here is the world, one step of it, and what the room needs to know.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod guards;
pub mod hill;
#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec::Vec;

pub use guards::{Does, Guard, GUARDS, GUARD_HEW, GUARD_LIFE};
use hill::Hill;
use vy_rules::beat::{self, Beat, Went};
use vy_rules::math::{atan2, sin_cos, sqrt};
use vy_rules::room::{Account, Rules};
use vy_rules::walk::{self, Gait, Walker, V2};
use vy_rules::wire;

/// How many may play.
pub const SEATS: usize = 4;
/// Seconds a step is.
pub const DT: f32 = 1.0 / 60.0;
/// How many blows one takes, and seconds one lies before one is back.
pub const LIFE: u8 = 5;
pub const LIES: f32 = 4.0;
/// Seconds one stands by the beacon before it burns.
pub const LIGHTS: f32 = 2.0;
/// Metres a second at a run.
pub const RUN: f32 = 4.7;
/// The hero's blow, how far it reaches, and the roll: how long and how fast.
pub const HEW: Beat = Beat {
    warn: 0.2,
    blow: 0.12,
    open: 0.2,
};
const REACH: f32 = 2.3;
pub const ROLL: f32 = 0.42;
const ROLL_FAST: f32 = 8.6;
/// Seconds one flinches.
pub const HURTS: f32 = 0.4;
/// Seconds a press is remembered while something else is done.
const WANTS: f32 = 0.25;
/// Steps the world tells of what has happened.
const TELLS: u32 = 90;

/// The presses of an [`Ask`].
pub const LEAPS: u8 = 1;
pub const HEWS: u8 = 2;
pub const ROLLS: u8 = 4;

/// What a player asks of a step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    /// Which way, along x and z: 100 is a run.
    pub go: [i8; 2],
    /// What was pressed: [`LEAPS`] and the others.
    pub press: u8,
}
wire!(struct Ask { go, press });

impl Ask {
    /// To go the way `go`, 1 at most.
    pub fn to(go: V2, press: u8) -> Self {
        let part = |v: f32| (100.0 * v.clamp(-1.0, 1.0)) as i8;
        Ask {
            go: go.map(part),
            press,
        }
    }
}

/// What a hero does now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Act {
    /// Stands or goes.
    #[default]
    Goes,
    Hews,
    Rolls,
    Hurts,
    Lies,
}
wire!(enum Act { 0 => Goes, 1 => Hews, 2 => Rolls, 3 => Hurts, 4 => Lies });

/// Someone who plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hero {
    /// Whether anyone sits here.
    pub here: bool,
    pub name: String,
    pub body: Walker,
    /// Which way he is turned: 0 is along +z.
    pub yaw: f32,
    /// Metres a second over the ground.
    pub goes: V2,
    pub act: Act,
    /// Seconds since he began to.
    pub t: f32,
    pub life: u8,
    /// Seconds he and whom he struck stand still.
    pub stop: f32,
    wants: u8,
    since: f32,
}
wire!(struct Hero { here, name, body, yaw, goes, act, t, life, stop, wants, since });

impl Hero {
    /// As hurt, and where, as when one went out.
    fn takes(&mut self, (body, life): (Walker, u8)) {
        (self.body, self.life) = (body, life.min(LIFE));
        if self.life == 0 {
            self.act = Act::Lies;
        }
    }
}

/// What can happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Leaps,
    Lands,
    Swings,
    /// A hero's blow bites.
    Bites,
    Rolls,
    /// A guard draws back to strike, and strikes.
    Warns,
    Strikes,
    /// A hero is struck, and falls.
    Hurt,
    Falls,
    /// A guard is beaten.
    Beaten,
    /// A hero stands up again at the foot of the hill.
    Rises,
    /// The beacon burns.
    Lit,
    /// It all begins again.
    Again,
}
wire!(enum What {
    0 => Leaps, 1 => Lands, 2 => Swings, 3 => Bites, 4 => Rolls, 5 => Warns, 6 => Strikes,
    7 => Hurt, 8 => Falls, 9 => Beaten, 10 => Rises, 11 => Lit, 12 => Again
});

/// Something that happened: what, where, by whom and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Happened {
    pub what: What,
    pub at: V2,
    /// The hero's seat, or 100 and the guard's number.
    pub who: u8,
    /// Its own number, from 1.
    pub n: u32,
    /// The step it happened in.
    pub step: u32,
}
wire!(struct Happened { what, at, who, n, step });

/// All there is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct World {
    pub seed: u64,
    pub step: u32,
    pub heroes: [Hero; SEATS],
    pub guards: [Guard; GUARDS],
    /// Seconds someone has stood by the beacon with nobody guarding it.
    pub lights: f32,
    /// The step it began to burn in, or 0, and the one this time up the hill
    /// began in.
    pub lit: u32,
    pub began: u32,
    pub count: u32,
    pub happened: Vec<Happened>,
}
wire!(struct World { seed, step, heroes, guards, lights, lit, began, count, happened });

impl World {
    /// Seconds since the world began.
    pub fn time(&self) -> f32 {
        self.step as f32 * DT
    }

    /// Seconds since `h` happened.
    pub fn since(&self, h: &Happened) -> f32 {
        self.step.saturating_sub(h.step) as f32 * DT
    }

    /// How many steps it has taken since they began, or took until the beacon
    /// was lit.
    pub fn took(&self) -> u32 {
        let now = if self.lit > 0 { self.lit } else { self.step };
        now.saturating_sub(self.began)
    }

    /// How many still guard the beacon.
    pub fn left(&self) -> usize {
        self.guards.iter().filter(|g| g.does != Does::Lies).count()
    }

    fn tells(&mut self, what: What, at: V2, who: u8) {
        self.count += 1;
        self.happened.push(Happened {
            what,
            at,
            who,
            n: self.count,
            step: self.step,
        });
    }

    fn begins(&mut self) {
        self.guards = guards::placed();
        (self.lights, self.lit, self.began) = (0.0, 0, self.step);
        for seat in 0..SEATS {
            self.stands(seat);
        }
    }

    /// Puts the hero of a seat at the foot of the hill, whole.
    fn stands(&mut self, seat: usize) {
        let hero = &mut self.heroes[seat];
        // Side by side.
        let at = [hill::START[0] + 1.3 * seat as f32 - 1.95, hill::START[1]];
        *hero = Hero {
            here: hero.here,
            name: core::mem::take(&mut hero.name),
            body: Walker::new(at),
            life: LIFE,
            ..Hero::default()
        };
    }

    /// Who strikes `seat` from `from`: whether it bit.
    fn hurts(&mut self, seat: usize, from: V2) -> bool {
        let hero = &mut self.heroes[seat];
        // One who rolls is not where the blow is, and one is not struck twice
        // by the same.
        if matches!(hero.act, Act::Rolls | Act::Lies | Act::Hurts) {
            return false;
        }
        hero.life = hero.life.saturating_sub(1);
        hero.yaw = yaw_to(hero.body.at, from);
        hero.act = if hero.life == 0 {
            Act::Lies
        } else {
            Act::Hurts
        };
        (hero.t, hero.stop, hero.wants) = (0.0, beat::stop(0.7), 0);
        let (at, fell) = (hero.body.at, hero.life == 0);
        self.tells(What::Hurt, at, seat as u8);
        if fell {
            self.tells(What::Falls, at, seat as u8);
        }
        true
    }

    fn hero_step(&mut self, seat: usize, ask: &Ask) {
        let hero = &mut self.heroes[seat];
        if ask.press != 0 {
            (hero.wants, hero.since) = (hero.wants | ask.press, 0.0);
        }
        hero.since += DT;
        if hero.since > WANTS {
            hero.wants = 0;
        }
        if hero.stop > 0.0 {
            hero.stop -= DT;
            return;
        }
        let was = hero.t;
        hero.t += DT;
        let mut go = ask.go.map(|v| 0.01 * f32::from(v));
        let long = sqrt(go[0] * go[0] + go[1] * go[1]);
        if long > 1.0 {
            go = go.map(|v| v / long);
        }
        let ahead = ahead(hero.yaw);
        let at = hero.body.at;
        let footed = hero.body.footed(&Gait::HUMAN);
        let mut moves = walk::Ask::default();
        let mut told = None;
        match hero.act {
            Act::Goes => {
                moves.go = go.map(|v| RUN * v);
                if long > 0.1 {
                    hero.yaw = turns(hero.yaw, atan2(go[0], go[1]), 12.0 * DT);
                }
                if hero.wants & ROLLS != 0 && footed {
                    if long > 0.1 {
                        hero.yaw = atan2(go[0], go[1]);
                    }
                    (hero.act, hero.t, hero.wants) = (Act::Rolls, 0.0, 0);
                    told = Some(What::Rolls);
                } else if hero.wants & HEWS != 0 && footed {
                    if long > 0.1 {
                        hero.yaw = atan2(go[0], go[1]);
                    }
                    (hero.act, hero.t, hero.wants) = (Act::Hews, 0.0, 0);
                    told = Some(What::Swings);
                } else if hero.wants & LEAPS != 0 {
                    // The body remembers a leap by itself.
                    (moves.leap, hero.wants) = (true, 0);
                }
            }
            Act::Hews => {
                // A step into it.
                if hero.t < HEW.warn {
                    moves.go = ahead.map(|v| 2.4 * v);
                }
                match HEW.went(was, hero.t) {
                    Went::Bites => return self.bites(seat),
                    Went::Over => (hero.act, hero.t) = (Act::Goes, 0.0),
                    Went::On => {}
                }
            }
            Act::Rolls => {
                moves.go = ahead.map(|v| ROLL_FAST * v);
                if hero.t >= ROLL {
                    (hero.act, hero.t) = (Act::Goes, 0.0);
                }
            }
            Act::Hurts => {
                moves.go = ahead.map(|v| -3.0 * beat::flinch(hero.t) * v);
                if hero.t >= HURTS {
                    (hero.act, hero.t) = (Act::Goes, 0.0);
                }
            }
            Act::Lies => {
                if hero.t >= LIES {
                    self.stands(seat);
                    let at = self.heroes[seat].body.at;
                    return self.tells(What::Rises, at, seat as u8);
                }
            }
        }
        hero.goes = moves.go;
        let came = hero.body.step(&Hill, &Gait::HUMAN, &moves);
        hero.body.at = hill::keeps(hero.body.at);
        if let Some(what) = told {
            self.tells(what, at, seat as u8);
        }
        if came.leapt {
            self.tells(What::Leaps, at, seat as u8);
        }
        if came.landed.is_some_and(|fast| fast > 2.0) {
            self.tells(What::Lands, at, seat as u8);
        }
    }

    /// A hero's blow: on the guards before him.
    fn bites(&mut self, seat: usize) {
        let (at, yaw) = (self.heroes[seat].body.at, self.heroes[seat].yaw);
        for k in 0..GUARDS {
            if !reaches(at, yaw, self.guards[k].body.at, REACH, 0.35) {
                continue;
            }
            if let Some(beaten) = self.guards[k].struck(at) {
                let there = self.guards[k].body.at;
                self.heroes[seat].stop = beat::stop(0.4);
                self.tells(What::Bites, there, seat as u8);
                if beaten {
                    self.tells(What::Beaten, there, 100 + k as u8);
                }
            }
        }
    }
}

/// The way one turned to `yaw` faces.
pub fn ahead(yaw: f32) -> V2 {
    let (s, c) = sin_cos(yaw);
    [s, c]
}

/// The turn from `at` to face `to`.
pub fn yaw_to(at: V2, to: V2) -> f32 {
    atan2(to[0] - at[0], to[1] - at[1])
}

/// How far it is between two places.
pub fn far(a: V2, b: V2) -> f32 {
    let (x, z) = (b[0] - a[0], b[1] - a[1]);
    sqrt(x * x + z * z)
}

/// `from` turned towards `to`, by `most` at most.
pub fn turns(from: f32, to: f32, most: f32) -> f32 {
    use core::f32::consts::{PI, TAU};
    let mut d = (to - from) % TAU;
    if d > PI {
        d -= TAU;
    } else if d < -PI {
        d += TAU;
    }
    let yaw = from + d.clamp(-most, most);
    // It never grows out of hand.
    if yaw > PI {
        yaw - TAU
    } else if yaw < -PI {
        yaw + TAU
    } else {
        yaw
    }
}

/// Whether a blow from `at` the way `yaw` reaches `to`: within `reach`, and
/// not further round than the cosine `side`.
fn reaches(at: V2, yaw: f32, to: V2, reach: f32, side: f32) -> bool {
    let (d, way) = (far(at, to), ahead(yaw));
    d < reach && (to[0] - at[0]) * way[0] + (to[1] - at[1]) * way[1] >= side * d
}

/// Something asked for once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// To begin again, when the beacon burns.
    Again,
}
wire!(enum Order { 0 => Again });

/// The game, for the page's table and for the room.
pub struct Game;

impl Rules<SEATS> for Game {
    /// Raise it with every change of a step or of what is written: a page and
    /// a room of different games find out at once.
    const VERSION: u8 = 1;
    type World = World;
    type Ask = Ask;
    type Order = Order;
    type News = Happened;
    /// Who goes out and comes in again is as hurt as before.
    type Kept = (Walker, u8);

    fn opens(seed: u64) -> World {
        let mut world = World {
            seed,
            ..World::default()
        };
        world.begins();
        world
    }

    fn step(world: &mut World, asks: &[Ask; SEATS]) {
        world.step += 1;
        let now = world.step;
        world.happened.retain(|h| now - h.step < TELLS);
        for (seat, ask) in asks.iter().enumerate() {
            if world.heroes[seat].here {
                world.hero_step(seat, ask);
            }
        }
        guards::step(world);
        // The beacon: someone stands by it, and nobody guards it any more.
        if world.lit == 0 && world.left() == 0 {
            let by = |h: &Hero| {
                h.here && h.act != Act::Lies && far(h.body.at, hill::TOP) < hill::BOWL + 1.4
            };
            let near = world.heroes.iter().any(by);
            world.lights = if near { world.lights + DT } else { 0.0 };
            if world.lights >= LIGHTS {
                world.lit = world.step;
                world.tells(What::Lit, hill::TOP, 0);
            }
        }
    }

    fn joins(world: &mut World, seat: usize, hello: &[u8], back: Option<Self::Kept>) {
        let hero = &mut world.heroes[seat];
        hero.here = true;
        hero.name = named(hello);
        world.stands(seat);
        if let Some(back) = back {
            world.heroes[seat].takes(back);
        }
    }

    /// The server has seen whose account it is (Vy-ID): the name is theirs.
    fn knows(world: &mut World, seat: usize, account: &Account, back: Option<Self::Kept>) {
        let hero = &mut world.heroes[seat];
        hero.name = named(account.name.as_bytes());
        if let Some(back) = back {
            hero.takes(back);
        }
    }

    fn leaves(world: &mut World, seat: usize) -> Self::Kept {
        let hero = &mut world.heroes[seat];
        let kept = (hero.body, hero.life);
        *hero = Hero::default();
        kept
    }

    fn does(world: &mut World, _: usize, order: Order) {
        match order {
            Order::Again if world.lit > 0 => {
                world.begins();
                world.tells(What::Again, hill::START, 0);
            }
            Order::Again => {}
        }
    }

    fn held(ask: Ask) -> Ask {
        Ask { press: 0, ..ask }
    }

    fn both(first: Ask, then: Ask) -> Ask {
        Ask {
            press: first.press | then.press,
            ..then
        }
    }

    fn count(world: &World) -> u32 {
        world.count
    }

    fn news(world: &World, after: u32, out: &mut Vec<Happened>) {
        out.extend(world.happened.iter().filter(|h| h.n > after));
    }

    fn info(world: &World, out: &mut Vec<u8>) {
        let here = world.heroes.iter().filter(|h| h.here).count();
        out.extend_from_slice(&[here as u8, world.left() as u8]);
    }
}

/// A name out of what a page said: a few letters, and none that do harm.
fn named(hello: &[u8]) -> String {
    let said = core::str::from_utf8(hello).unwrap_or("");
    let mut name: String = said.chars().filter(|c| !c.is_control()).take(16).collect();
    if name.trim().is_empty() {
        name = "Gäst".into();
    }
    name
}
