//! The factions (Arena 23): in the games of two teams each team is one
//! of five for a match, drawn by the room as the match begins, and the
//! two are not the same. A faction has a gift that always holds, an
//! ability on a key that is ready again a while after it is used, and its
//! own weapons: what its shop sells (Arena 25, [`sells`]). Where everyone
//! is on their own nobody is of any.

use crate::weapons::{self, nade};

/// The five, by their numbers.
pub const INFILTRATORS: u8 = 0;
pub const BARBARIANS: u8 = 1;
pub const MAGES: u8 = 2;
pub const CHEMISTS: u8 = 3;
pub const CYBORGS: u8 = 4;
pub const COUNT: u8 = 5;
/// No faction: where everyone is on their own, and before a match.
pub const NONE: u8 = u8::MAX;

/// A figure's health when a round begins: a barbarian's more.
pub const fn full(faction: u8) -> u8 {
    // (125 first; bots of it won 65 % of their rounds, granskning 0096,
    // fynd 9.)
    if faction == BARBARIANS {
        110
    } else {
        crate::FULL
    }
}

/// How long after it is used a faction's ability is ready again, in ms;
/// it is ready when the round's play begins.
pub const fn wait(faction: u8) -> i64 {
    match faction {
        INFILTRATORS => 30_000,
        BARBARIANS => 35_000,
        MAGES => 20_000,
        CHEMISTS => 35_000,
        CYBORGS => 30_000,
        _ => i64::MAX / 4,
    }
}

/// How long a faction's ability lasts once used, in ms: the shadow, the
/// war cry, the scan; the fireball and the cloud of gas go their own way
/// and last nothing on the figure.
pub const fn lasts(faction: u8) -> i64 {
    match faction {
        INFILTRATORS => 4_000,
        BARBARIANS => 5_000,
        CYBORGS => 3_000,
        _ => 0,
    }
}

/// How much harm a barbarian's knife does, in thousandths of the
/// knife's own.
pub const BARBARIAN_KNIFE: u16 = 1_500;

/// How near a barbarian its war cry reaches those of its team, and how
/// near a cyborg its scan finds those of the other, in units.
pub const CRY_REACH: i32 = 10 * crate::geo::M;
pub const SCAN_REACH: i32 = 30 * crate::geo::M;

/// The weapons a faction's shop sells (Arena 25): six or seven of the
/// table, each faction's own among them, so that no two play alike; with
/// no faction those that are nobody's own. A weapon found on the ground
/// is taken whoever's it is.
pub const fn arsenal(faction: u8) -> &'static [u8] {
    use weapons::*;
    match faction {
        INFILTRATORS => &[SILENCED, REVOLVER, SMG, SHOTGUN, RIFLE, HUNTER, SNIPER],
        BARBARIANS => &[PISTOL, HEAVY_PISTOL, SHOTGUN, LMG, LAUNCHER, AXE, RIFLE],
        MAGES => &[PISTOL, REVOLVER, SMG, AUTO_RIFLE, HUNTER, STAFF],
        CHEMISTS => &[PISTOL, HEAVY_PISTOL, SHOTGUN, SMG, LAUNCHER, RIFLE],
        CYBORGS => &[PISTOL, HEAVY_PISTOL, SMG, LMG, RIFLE, AUTO_RIFLE, RAIL],
        _ => &[
            PISTOL,
            HEAVY_PISTOL,
            REVOLVER,
            SMG,
            SHOTGUN,
            LMG,
            LAUNCHER,
            RIFLE,
            AUTO_RIFLE,
            HUNTER,
            SNIPER,
        ],
    }
}

/// Whether a faction's shop sells `item`: a weapon of its arsenal, or
/// anything that is not a weapon.
pub fn sells(faction: u8, item: u8) -> bool {
    if usize::from(item) < weapons::WEAPONS.len() {
        arsenal(faction).contains(&item)
    } else {
        true
    }
}

/// What grenade `k` costs one of a faction: the chemists half.
pub const fn nade_price(faction: u8, k: usize) -> u16 {
    let p = nade::PRICE[k];
    if faction == CHEMISTS && k != nade::MINE as usize {
        p / 2
    } else {
        p
    }
}

/// How many of grenade `k` one of a faction buys, and carries at most:
/// three mines, two napalm for a chemist, else one.
pub const fn nades_bought(faction: u8, k: usize) -> u8 {
    if k == nade::MINE as usize {
        nade::MINES_BOUGHT
    } else if faction == CHEMISTS && k == nade::FIRE as usize {
        2
    } else {
        1
    }
}

/// The pistol one of a faction begins with: the infiltrators' own.
pub const fn first_pistol(faction: u8) -> u8 {
    if faction == INFILTRATORS {
        weapons::SILENCED
    } else {
        weapons::PISTOL
    }
}
