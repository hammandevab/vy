//! Weapons on the ground: what a figure lets fall when it is put out or
//! when its player drops what is in hand, and takes up again, its own or
//! another's.
//!
//! A figure that is put out lets fall its long weapon, or its pistol when
//! it has no long one; the knife it keeps. A player drops the weapon in
//! hand with a key, an arm's length before the figure where there is room.
//! A weapon on the ground keeps its rounds, and lies there until the round
//! is over; with [`DROPS`] of them lying, the next takes the place of the
//! one that has lain longest.
//!
//! The room has no ticks, so it does not see a figure walk over a weapon:
//! the player's page asks for it when its figure stands at one with that
//! slot empty, and when the player presses to take it ([`State::pick`]);
//! a bot takes one where it stands when it thinks. A figure that already
//! has a weapon of that slot gives it for the one it takes, which lies
//! where the other lay.
//!
//! Where everyone is on their own (`crate::mode::LAST`) weapons lie where
//! the map has places for them when a game begins ([`loot`]), and so do
//! grenades and vests with helmets: a figure takes one of those when it
//! has none of it, and leaves it when it has.

use crate::geo::M;
use crate::shot::{self, V};
use crate::weapons::{self, gear, Slot, NONE};
use crate::{nade, Phase, State, NOBODY};

/// How many mines a figure finds where mines lie (Arena 24).
pub const MINES_FOUND: u8 = 2;

/// Whether what lies is gear and not a weapon: a grenade, or a vest with
/// a helmet.
pub fn is_gear(what: u8) -> bool {
    what == gear::VEST_HELMET
        || what == gear::BIKE
        || (gear::NADE..gear::NADE + nade::KINDS as u8).contains(&what)
}

/// What a place for weapons holds when a game begins, from `chance`: a
/// weapon with a full magazine and the rounds it is bought with, a
/// grenade or a vest with a helmet; at a place for something better, a
/// rifle more often than not.
pub fn loot(chance: u64, good: bool) -> (u8, u8, u8) {
    use weapons::*;
    const COMMON: [(u8, u16); 15] = [
        (PISTOL, 14),
        (REVOLVER, 8),
        (HEAVY_PISTOL, 10),
        (SMG, 12),
        (SHOTGUN, 9),
        (RIFLE, 8),
        (AUTO_RIFLE, 6),
        (LMG, 2),
        (HUNTER, 5),
        (SNIPER, 1),
        (gear::NADE + nade::HE, 5),
        (gear::NADE + nade::FLASH, 5),
        (gear::NADE + nade::SMOKE, 4),
        (gear::VEST_HELMET, 11),
        // Mines, two at a place (Arena 24).
        (gear::NADE + nade::MINE, 3),
    ];
    const GOOD: [(u8, u16); 9] = [
        (RIFLE, 20),
        (AUTO_RIFLE, 18),
        (SNIPER, 14),
        (HUNTER, 14),
        (LMG, 8),
        (SMG, 6),
        (HEAVY_PISTOL, 5),
        (gear::VEST_HELMET, 10),
        (gear::NADE + nade::HE, 5),
    ];
    let table: &[(u8, u16)] = if good { &GOOD } else { &COMMON };
    let all: u32 = table.iter().map(|&(_, w)| u32::from(w)).sum();
    let mut pick = (((chance >> 32) * u64::from(all)) >> 32) as u32;
    let mut what = table[0].0;
    for &(item, w) in table {
        if pick < u32::from(w) {
            what = item;
            break;
        }
        pick -= u32::from(w);
    }
    if is_gear(what) {
        (what, 0, 0)
    } else {
        let w = get(what);
        (what, w.magazine, w.spare)
    }
}

/// The most weapons that lie at once. (80 since Staden's bikes of Arena
/// 19 stand among them; 64 since Byn's church, house, cottages and shed
/// of Arena 13 have their own; 48 before.)
pub const DROPS: usize = 80;
/// How near a figure's middle must be to a weapon to take it, along the
/// floor and up or down. Its page asks a little later than it stood
/// there, so this is somewhat more than a figure's own size.
pub const REACH: i32 = 12 * M / 10;
pub const REACH_UP: i32 = M;
/// How far before the figure a dropped weapon falls.
pub const AHEAD: i32 = 9 * M / 10;

/// A weapon on the ground. `weapon` [`NONE`]: the place is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drop {
    /// Its number, never 0, new each time a weapon falls.
    pub id: u16,
    pub weapon: u8,
    pub mag: u8,
    pub spare: u8,
    /// Who it fell from, and when.
    pub by: u8,
    pub t: i64,
    /// Where it lies, on what is under it.
    pub p: (i32, i32, i32),
}

impl Drop {
    pub const NONE: Drop = Drop {
        id: 0,
        weapon: NONE,
        mag: 0,
        spare: 0,
        by: NOBODY,
        t: 0,
        p: (0, 0, 0),
    };

    pub fn lies(&self) -> bool {
        self.weapon != NONE
    }
}

/// The slot a weapon is carried in: 0 the long one, 1 the pistol.
pub fn slot_of(weapon: u8) -> usize {
    match weapons::get(weapon).slot {
        Slot::Primary => 0,
        _ => 1,
    }
}

/// Whether a figure whose middle is at `p`, its feet at `z`, is near
/// enough to `d` to take it.
pub fn within(p: (i32, i32), z: i32, d: &Drop) -> bool {
    let (dx, dy) = (i64::from(d.p.0 - p.0), i64::from(d.p.1 - p.1));
    dx * dx + dy * dy <= i64::from(REACH).pow(2) && (d.p.2 - z).abs() <= REACH_UP
}

impl State {
    /// The weapon of figure `i`'s `slot` falls to the ground at `p`, with
    /// its rounds; the figure has none there any more.
    pub(crate) fn let_fall(&mut self, i: usize, slot: usize, p: (i32, i32, i32)) {
        let f = &self.fig[i];
        let weapon = if slot == 0 { f.primary } else { f.secondary };
        if weapon == NONE {
            return;
        }
        let k = self
            .drops
            .iter()
            .position(|d| !d.lies())
            .unwrap_or_else(|| {
                // The one that has lain longest.
                (0..DROPS).min_by_key(|&k| self.drops[k].t).unwrap_or(0)
            });
        self.drop_seq = self.drop_seq.wrapping_add(1).max(1);
        self.drops[k] = Drop {
            id: self.drop_seq,
            weapon,
            mag: f.mag[slot],
            spare: f.spare[slot],
            by: i as u8,
            t: self.t,
            p,
        };
        let f = &mut self.fig[i];
        if slot == 0 {
            f.primary = NONE;
        } else {
            f.secondary = NONE;
        }
        f.mag[slot] = 0;
        f.spare[slot] = 0;
    }

    /// Figure `i` gets off the bike it rides: the bike stands at its feet
    /// the way the figure faces, and the figure takes its weapon in hand
    /// (Arena 19).
    pub(crate) fn alight(&mut self, i: usize) {
        let now = self.t;
        let f = self.fig[i];
        if !f.riding() || self.roll_off(i) {
            return;
        }
        let b = f.body(now);
        let feet = self.ground().stand(b.p, b.z).z;
        let k = self
            .drops
            .iter()
            .position(|d| !d.lies())
            .unwrap_or_else(|| (0..DROPS).min_by_key(|&k| self.drops[k].t).unwrap_or(0));
        self.drop_seq = self.drop_seq.wrapping_add(1).max(1);
        self.drops[k] = Drop {
            id: self.drop_seq,
            weapon: gear::BIKE,
            mag: (f.yaw >> 8) as u8,
            spare: f.hand - weapons::BIKE_HAND,
            by: i as u8,
            t: now,
            p: (b.p.0, b.p.1, feet),
        };
        self.in_hand_after_drop(i);
    }

    /// Figure `i`, put out, lets fall its long weapon, or its pistol
    /// when it has none, where it stood; and the bike it rode stands
    /// there.
    pub(crate) fn fall_from(&mut self, i: usize) {
        // A bike of a race falls with its two and is back with them, what
        // they had with them (Arena 32).
        if self.race() {
            return;
        }
        if self.fig[i].riding() {
            self.alight(i);
        }
        // In the game of the flag what it had comes back with it (Arena 26).
        if self.flag_game() {
            return;
        }
        let f = &self.fig[i];
        let slot = if f.primary != NONE {
            0
        } else if f.secondary != NONE {
            1
        } else {
            return;
        };
        let b = f.body(self.t);
        let feet = self.ground().stand(b.p, b.z).z;
        self.let_fall(i, slot, (b.p.0, b.p.1, feet));
        // What is left in hand: never a slot that is empty.
        let f = &mut self.fig[i];
        if f.hand == slot as u8 {
            f.hand = f.armed_hand();
        }
    }

    /// Figure `i`'s player drops the weapon in hand: before the figure
    /// where there is room, else at its feet. The figure takes the other
    /// one in hand, or the knife.
    pub(crate) fn drop_held(&mut self, i: usize) {
        let now = self.t;
        let f = self.fig[i];
        // Off a bike: it stands where it was ridden (Arena 19).
        if f.alive && f.riding() {
            self.alight(i);
            return;
        }
        if !f.alive || !(self.phase == Phase::Freeze || self.may_fight()) || f.hand > 1 {
            return;
        }
        let slot = usize::from(f.hand);
        let b = f.body(now);
        let ground = self.ground();
        let d = crate::trig::flat(f.yaw);
        let one = i64::from(crate::trig::ONE);
        let ahead = (
            b.p.0 + (i64::from(d.0) * i64::from(AHEAD) / one) as i32,
            b.p.1 + (i64::from(d.1) * i64::from(AHEAD) / one) as i32,
        );
        let waist = i64::from(b.z + M / 2);
        let from: V = (i64::from(b.p.0), i64::from(b.p.1), waist);
        let to: V = (i64::from(ahead.0), i64::from(ahead.1), waist);
        let at = if ground.fits(ahead, b.z, M / 3) && shot::clear(&ground, from, to) {
            ahead
        } else {
            b.p
        };
        let feet = ground.stand(at, b.z).z;
        self.let_fall(i, slot, (at.0, at.1, feet));
        self.in_hand_after_drop(i);
    }

    /// What a figure takes in hand when the weapon it held is gone.
    pub(crate) fn in_hand_after_drop(&mut self, i: usize) {
        let now = self.t;
        let f = &mut self.fig[i];
        f.hand = f.armed_hand();
        f.ready = now + i64::from(weapons::get(f.weapon()).draw);
        f.reload_end = i64::MAX;
        f.burst = 0;
        f.scoped = false;
        self.rewalk(i);
    }

    /// Figure `i` takes up the weapon `id` from the ground, if it stands
    /// at it: into its empty slot, or for the one it has there, which
    /// then lies where the other lay; then it has what it took in hand.
    /// A weapon taken into an empty slot while the figure holds another
    /// stays where it is carried.
    pub fn pick(&mut self, i: usize, id: u16) {
        let now = self.t;
        let f = self.fig[i];
        if !f.alive || !(self.phase == Phase::Freeze || self.may_fight()) || id == 0 {
            return;
        }
        let Some(k) = self.drops.iter().position(|d| d.lies() && d.id == id) else {
            return;
        };
        let d = self.drops[k];
        let b = f.body(now);
        if !within(b.p, b.z, &d) {
            return;
        }
        // On a bike, by its player's own word (`Input::Pick`): nobody
        // takes one by walking over it, and no bot rides (Arena 19).
        if d.weapon == gear::BIKE {
            if !f.riding() {
                self.drops[k] = Drop::NONE;
                let f = &mut self.fig[i];
                f.hand = weapons::BIKE_HAND + d.spare.min(weapons::BIKE_PAINTS - 1);
                f.ready = now;
                f.reload_end = i64::MAX;
                f.burst = 0;
                f.scoped = false;
                // Nobody sprints or slides on a bike (Arena 20).
                f.motion = f.motion.stopped(now);
                self.rewalk(i);
            }
            return;
        }
        // Hands on the bar: one who rides takes up nothing, as its page
        // offers nothing (granskning 0088, fynd 5).
        if f.riding() {
            return;
        }
        if is_gear(d.weapon) {
            if self.wants_gear(i, d.weapon) {
                self.drops[k] = Drop::NONE;
                let f = &mut self.fig[i];
                if d.weapon == gear::VEST_HELMET {
                    f.armour = 100;
                    f.helmet = true;
                } else {
                    let k = usize::from(d.weapon - gear::NADE);
                    f.nades[k] = if k == usize::from(nade::MINE) {
                        (f.nades[k] + MINES_FOUND).min(nade::MINES_BOUGHT)
                    } else {
                        1
                    };
                }
            }
            return;
        }
        let slot = slot_of(d.weapon);
        let have = if slot == 0 { f.primary } else { f.secondary };
        self.drops[k] = Drop::NONE;
        if have != NONE {
            self.let_fall(i, slot, d.p);
        }
        let f = &mut self.fig[i];
        if slot == 0 {
            f.primary = d.weapon;
        } else {
            f.secondary = d.weapon;
        }
        f.mag[slot] = d.mag;
        f.spare[slot] = d.spare;
        // Taken into an empty slot it is carried, and what is in hand
        // stays there, also where everyone is on their own; taken in
        // exchange for one of its own, it is in hand.
        let f = &mut self.fig[i];
        if have != NONE || f.hand == slot as u8 {
            f.hand = slot as u8;
            f.ready = now + i64::from(weapons::get(d.weapon).draw);
            f.reload_end = i64::MAX;
            f.burst = 0;
            f.scoped = false;
            self.rewalk(i);
        }
    }

    /// Whether figure `i` takes the gear `what`: a vest with a helmet
    /// when it has less, a grenade of a kind it has none of, mines when
    /// it has fewer than it may carry.
    pub fn wants_gear(&self, i: usize, what: u8) -> bool {
        let f = &self.fig[i];
        if what == gear::BIKE {
            return false;
        }
        // (A bot lays no mines, and goes for none.)
        if what == gear::NADE + nade::MINE {
            return !f.bot && f.nades[usize::from(nade::MINE)] < nade::MINES_BOUGHT;
        }
        if what == gear::VEST_HELMET {
            f.armour < 100 || !f.helmet
        } else {
            f.nades
                .get(usize::from(what.wrapping_sub(gear::NADE)))
                .is_some_and(|&n| n == 0)
        }
    }

    /// A weapon lying where figure `i` stands that it has no weapon of
    /// that slot for, or gear it has none of: what its page asks for by
    /// itself, and a bot takes.
    pub fn drop_for(&self, i: usize) -> Option<u16> {
        let f = &self.fig[i];
        let b = f.body(self.t);
        self.drops
            .iter()
            .filter(|d| d.lies() && within(b.p, b.z, d))
            .find(|d| {
                if is_gear(d.weapon) {
                    return self.wants_gear(i, d.weapon);
                }
                // A bot does not take up a launcher: it would fire it as a
                // rifle, at a foe close by (granskning 0086, fynd 3); nor a
                // staff, whose bolts burst as the launcher's rounds do, nor
                // an axe (granskning 0102, fynd 6).
                if f.bot
                    && matches!(
                        d.weapon,
                        crate::weapons::LAUNCHER | crate::weapons::STAFF | crate::weapons::AXE
                    )
                {
                    return false;
                }
                let slot = slot_of(d.weapon);
                (if slot == 0 { f.primary } else { f.secondary }) == NONE
            })
            .map(|d| d.id)
    }
}
