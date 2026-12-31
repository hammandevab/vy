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

pub use guards::{Does, Guard, GUARDS, GUARD_HEW, GUARD_LIFE, HURTS};
use hill::Hill;
use vy_rules::fight::{self, aims, round_about, wards, Arms, Blow, Fighter, Hit, Took};
use vy_rules::math::{atan2, sin_cos, sqrt};
use vy_rules::room::{Account, Rules};
use vy_rules::walk::{self, Gait, Walker, V2};
use vy_rules::wire;

/// How many may play.
pub const SEATS: usize = 4;
/// Seconds a step is.
pub const DT: f32 = 1.0 / 60.0;
/// What a whole life is, and seconds one lies before one is back.
pub const LIFE: f32 = 100.0;
pub const LIES: f32 = 4.0;
/// What one who answers a blow at the last moment gets back of it.
const HEART: f32 = 8.0;
/// How near one another a hero and a guard can be.
const APART: f32 = 0.85;
/// Seconds one stands by the beacon before it burns.
pub const LIGHTS: f32 = 2.0;
/// What a hero carries: three blows in a row, and one that is held back.
pub const SWORD: Arms = Arms::SWORD;
/// Steps the world tells of what has happened.
const TELLS: u32 = 90;

/// What a player asks of a step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    /// Which way, along x and z: 100 is a run.
    pub go: [i8; 2],
    /// What was pressed: [`fight::HEWS`] and the others.
    pub press: u8,
    /// What is held: [`fight::GUARDS`] and the others.
    pub hold: u8,
    /// The guard whom the eye is on, from 1; 0 is nobody.
    pub on: u8,
}
wire!(struct Ask { go, press, hold, on });

impl Ask {
    /// To go the way `go`, 1 at most.
    pub fn to(go: V2, press: u8) -> Self {
        let part = |v: f32| (100.0 * v.clamp(-1.0, 1.0)) as i8;
        Ask {
            go: go.map(part),
            press,
            ..Ask::default()
        }
    }
}

/// Someone who plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hero {
    /// Whether anyone sits here.
    pub here: bool,
    pub name: String,
    pub body: Walker,
    /// What he does, how he is turned, his life and his breath.
    pub fight: Fighter,
    /// Metres a second over the ground.
    pub goes: V2,
}
wire!(struct Hero { here, name, body, fight, goes });

impl Hero {
    /// As hurt, and where, as when one went out.
    fn takes(&mut self, (body, life): (Walker, f32)) {
        (self.body, self.fight.life) = (body, life.clamp(0.0, LIFE));
        if life <= 0.0 {
            self.fight.now(fight::Does::Lies);
        }
    }

    /// He stands: he is here, and does not lie.
    pub fn up(&self) -> bool {
        self.here && self.fight.up()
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
    /// A hero throws a blow off, bears one behind the guard, and gets past
    /// one at the last moment.
    Parries,
    Bears,
    Glints,
    /// Down out of a leap, and it struck the ground.
    Slams,
    /// A guard lost its footing: it is open.
    Reels,
    /// A hero stands up again at the foot of the hill.
    Rises,
    /// The beacon burns.
    Lit,
    /// It all begins again.
    Again,
}
wire!(enum What {
    0 => Leaps, 1 => Lands, 2 => Swings, 3 => Bites, 4 => Rolls, 5 => Warns, 6 => Strikes,
    7 => Hurt, 8 => Falls, 9 => Beaten, 10 => Rises, 11 => Lit, 12 => Again,
    13 => Parries, 14 => Bears, 15 => Glints, 16 => Slams, 17 => Reels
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
            ..Hero::default()
        };
    }

    /// A guard strikes `seat` from `from`; `void` is a blow that no guard
    /// helps against. What it came to.
    fn hurts(&mut self, seat: usize, from: V2, void: bool) -> Took {
        let hero = &mut self.heroes[seat];
        let at = hero.body.at;
        let blow = Blow {
            from,
            harm: guards::HARM,
            parry: !void,
            void,
        };
        let took = hero.fight.takes(at, &blow);
        let what = match took {
            Took::Past => return took,
            Took::Glint => What::Glints,
            Took::Parried => What::Parries,
            Took::Borne => What::Bears,
            Took::Hurt | Took::Fell => What::Hurt,
        };
        match took {
            // The right answer at the right moment gives heart.
            Took::Glint | Took::Parried => {
                hero.fight.life = (hero.fight.life + HEART).min(LIFE);
            }
            Took::Hurt | Took::Fell => hero.fight.bites(0.7),
            _ => {}
        }
        self.tells(what, at, seat as u8);
        if took == Took::Fell {
            self.tells(What::Falls, at, seat as u8);
        }
        took
    }

    /// Which way a blow of `seat` goes that begins now: at the one the eye is
    /// on, or at whom he means.
    fn meant(&self, seat: usize, ask: &Ask) -> f32 {
        let hero = &self.heroes[seat];
        let at = hero.body.at;
        if ask.hold & fight::GUARDS != 0 {
            // A guard is held towards the one who strikes first.
            let blows = self.guards.iter().filter_map(|g| g.strikes(at));
            if let Some(yaw) = wards(at, blows) {
                return yaw;
            }
        }
        let on = usize::from(ask.on).checked_sub(1);
        if let Some(g) = on.and_then(|k| self.guards.get(k)) {
            if g.does != Does::Lies && far(at, g.body.at) < 12.0 {
                return yaw_to(at, g.body.at);
            }
        }
        let go = ask.go.map(f32::from);
        let want = if go[0] * go[0] + go[1] * go[1] > 100.0 {
            atan2(go[0], go[1])
        } else {
            hero.fight.yaw
        };
        let stand = self.guards.iter().filter(|g| g.does != Does::Lies);
        aims(at, want, 2.5, stand.map(|g| (g.body.at, 0.4)))
    }

    fn hero_step(&mut self, seat: usize, ask: &Ask) {
        let aim = self.meant(seat, ask);
        let hero = &mut self.heroes[seat];
        let mut go = ask.go.map(|v| 0.01 * f32::from(v));
        let long = sqrt(go[0] * go[0] + go[1] * go[1]);
        if long > 1.0 {
            go = go.map(|v| v / long);
        }
        let asks = fight::Ask {
            go,
            press: ask.press,
            hold: ask.hold,
            aim: Some(aim),
        };
        let held = hero.fight.stop > 0.0;
        let footed = hero.body.footed(&Gait::HUMAN);
        let out = hero.fight.step(&SWORD, &asks, footed, DT);
        if held {
            return;
        }
        let at = hero.body.at;
        if hero.fight.does == fight::Does::Lies && hero.fight.t >= LIES {
            self.stands(seat);
            let at = self.heroes[seat].body.at;
            return self.tells(What::Rises, at, seat as u8);
        }
        // A guard is as solid as he is: only a roll gets one past it.
        let past = hero.fight.does == fight::Does::Rolls || hero.body.y >= 1.0;
        let solid = self.guards.iter();
        let solid = solid.filter(|g| !past && g.does != Does::Lies);
        hero.goes = round_about(at, out.go, solid.map(|g| g.body.at), APART, DT);
        let moves = walk::Ask {
            go: hero.goes,
            leap: out.leap,
            ..walk::Ask::default()
        };
        let came = hero.body.step(&Hill, &Gait::HUMAN, &moves);
        hero.body.at = hill::keeps(hero.body.at);
        let began = out.begins.and_then(|d| match d {
            fight::Does::Hews | fight::Does::Heavy | fight::Does::Dives => Some(What::Swings),
            fight::Does::Rolls => Some(What::Rolls),
            fight::Does::Slams => Some(What::Slams),
            _ => None,
        });
        if let Some(what) = began {
            self.tells(what, at, seat as u8);
        }
        if came.leapt {
            self.tells(What::Leaps, at, seat as u8);
        }
        if came.landed.is_some_and(|fast| fast > 2.0) {
            self.tells(What::Lands, at, seat as u8);
        }
        if let Some(hit) = out.hit {
            self.bites(seat, &hit);
        }
    }

    /// A hero's blow: on the guards it reaches.
    fn bites(&mut self, seat: usize, hit: &Hit) {
        let (at, yaw) = (self.heroes[seat].body.at, self.heroes[seat].fight.yaw);
        for k in 0..GUARDS {
            if !hit.reaches(at, yaw, self.guards[k].body.at, 0.4) {
                continue;
            }
            if let Some(came) = self.guards[k].struck(at, hit) {
                let there = self.guards[k].body.at;
                self.heroes[seat].fight.bites(hit.hard);
                self.tells(What::Bites, there, seat as u8);
                if let Some(what) = came {
                    self.tells(what, there, 100 + k as u8);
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
    const VERSION: u8 = 2;
    type World = World;
    type Ask = Ask;
    type Order = Order;
    type News = Happened;
    /// Who goes out and comes in again is as hurt as before.
    type Kept = (Walker, f32);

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
            let by = |h: &Hero| h.up() && far(h.body.at, hill::TOP) < hill::BOWL + 1.4;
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
        let kept = (hero.body, hero.fight.life);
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
