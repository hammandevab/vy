//! What can be bought and carried, and what each thing does.
//!
//! The numbers follow the kind of game Arena is modelled on: a rifle kills
//! with one shot to an unprotected head and four to the body, a pistol
//! needs more, the heavy rifle kills with one shot to the body, and every
//! weapon is accurate standing still, more so ducking, much less so
//! running and hardly at all in the air. A figure runs five metres a
//! second with the knife out and less with anything heavier. The names
//! are plain words, not those of any real weapon.
//!
//! Twelve weapons: the knife; three pistols (the one every figure has, a
//! heavy one and a revolver); the machine pistol and the shotgun; two
//! rifles (the carbine, hard-hitting, and the automatic rifle, more
//! accurate and dearer); the light machine gun; two with a scope (the
//! hunting rifle, light and cheap, and the heavy rifle); and the grenade
//! launcher, whose rounds burst where they land (Arena 18).
//!
//! And four of the factions' own (Arena 25, `crate::faction::sells`): the
//! infiltrators' silenced pistol, the barbarians' battle axe, the mages'
//! staff, whose bolts fly and burst a little where they meet something,
//! and the cyborgs' rail gun, whose shot goes through most walls.

use crate::geo::M;

/// Where a weapon is carried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Slot {
    /// The one long weapon a figure may carry.
    Primary = 0,
    /// The pistol.
    Secondary = 1,
    /// The knife, always carried.
    Knife = 2,
}

/// A weapon's numbers. Angles are in 65 536ths of a turn (`crate::trig`),
/// speeds in units a millisecond, times in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weapon {
    pub name: &'static str,
    pub slot: Slot,
    pub price: u16,
    /// What a shot does to the body, before armour and distance.
    pub damage: u16,
    /// Shots in one pull: more than one for the shotgun.
    pub pellets: u8,
    /// How much of the damage goes through armour, in thousandths.
    pub through_armour: u16,
    /// What a metre of distance takes off the damage, in thousandths of
    /// it; never below `FLOOR` thousandths in all.
    pub falloff: u16,
    /// The farthest a shot reaches.
    pub reach: i32,
    /// From one shot to the next.
    pub interval: u16,
    /// It fires while the trigger is held.
    pub automatic: bool,
    pub magazine: u8,
    /// Rounds carried besides the magazine when bought.
    pub spare: u8,
    pub reload: u16,
    /// From taking it out to being able to fire.
    pub draw: u16,
    /// Running speed with it in hand.
    pub speed: i32,
    /// How far a shot may stray standing still.
    pub spread: u16,
    /// More at full speed.
    pub running: u16,
    /// More for each shot in a burst, up to ten.
    pub burst: u16,
    /// How hard each shot of a burst throws the aim, in sixteenths of the
    /// pattern ([`KICK`]).
    pub kick: u8,
    /// Money for putting someone out with it.
    pub reward: u16,
    /// How much a shot of it can go through: what the materials a shot
    /// crosses take of it (`maps::look::resist`) is counted against this,
    /// and a shot that has nothing left stops there. 0 for none.
    pub pierce: u16,
    /// How far a shot strays with the scope up, for a weapon that has a
    /// scope; 0 for one that has none.
    pub scope: u16,
}

/// The least of the damage distance leaves, in thousandths.
pub const FLOOR: i32 = 350;

/// Equipment that is not a weapon.
pub mod gear {
    /// A vest: 100 armour.
    pub const VEST: u8 = 100;
    /// A vest and a helmet.
    pub const VEST_HELMET: u8 = 101;
    /// A knife of another make (`super::blade`): this and its number,
    /// 1 to [`LAST_BLADE`] less this.
    pub const BLADE: u8 = 120;
    pub const LAST_BLADE: u8 = BLADE + super::blade::KINDS as u8 - 1;
    /// A bike standing where the last one standing is played (Arena 19):
    /// taken, it is ridden (`super::BIKE`). Lying, its `mag` is which way
    /// it stands, 256 to the turn.
    pub const BIKE: u8 = 130;
    /// Explosive to break with (Arena 27, `crate::nade::C4`): one is
    /// carried at most.
    pub const C4: u8 = 140;
    pub const C4_PRICE: u16 = 1_500;
    pub const VEST_PRICE: u16 = 650;
    pub const VEST_HELMET_PRICE: u16 = 1000;
    /// A helmet alone, with a vest already on.
    pub const HELMET_PRICE: u16 = 350;
    /// The grenades (`nade::HE`, `FLASH`, `SMOKE`, `FIRE` and `MINE` from
    /// here).
    pub const NADE: u8 = 110;
    /// The last grenade's item: the mines (`nade::MINE`).
    pub const LAST_NADE: u8 = NADE + super::nade::KINDS as u8 - 1;
}

/// The grenades: what each is, what it costs, and the number a figure
/// put out by one is said to have been put out with.
pub mod nade {
    /// It bursts and harms those near it.
    pub const HE: u8 = 0;
    /// It blinds those who see it go off.
    pub const FLASH: u8 = 1;
    /// It leaves a cloud nobody sees through.
    pub const SMOKE: u8 = 2;
    /// It bursts into a fire that spreads on the floor and burns a while
    /// (`nade::Fire`, Arena 14).
    pub const FIRE: u8 = 3;
    /// Mines (Arena 24): three at a time, each laid on the floor before
    /// the feet, where it bursts as a grenade does when one of the other
    /// team steps on it (`nade::Mine`).
    pub const MINE: u8 = 4;
    pub const KINDS: usize = 5;
    pub const PRICE: [u16; KINDS] = [300, 200, 300, 800, 3000];
    /// How many mines one buys, and the most a figure carries.
    pub const MINES_BOUGHT: u8 = 3;
    /// What a figure gets for putting someone out with one.
    pub const REWARD: u16 = 300;
    /// The weapon a figure put out by a grenade is said to be put out
    /// with: one past the weapons.
    pub const AS_WEAPON: u8 = super::WEAPONS.len() as u8;
    /// A figure takes this long to get one in hand, and holds one in
    /// each of these slots (`Figure::hand`): 3, 4, 5, 6 and 7.
    pub const DRAW: u16 = 350;
    pub const SLOT: u8 = 3;
}

const fn m(tenths: i32) -> i32 {
    tenths * (M / 10)
}

/// The knives a figure may buy for the round, besides the one it always
/// has: each cuts as that one does, and is only another make, kept until
/// the round is over whatever happens in it. By number, 0 the one every
/// figure has.
pub mod blade {
    pub const KINDS: usize = 8;
    pub const NAMES: [&str; KINDS] = [
        "Kniv",
        "Fällkniv",
        "Jaktkniv",
        "Böjd kniv",
        "Dolk",
        "Bajonett",
        "Machete",
        "Fjärilskniv",
    ];
    pub const PRICE: [u16; KINDS] = [0, 100, 250, 400, 150, 200, 300, 350];
}

/// What a figure the ring put out is said to have been put out with:
/// one past the grenade (`nade::AS_WEAPON`).
pub const STORM: u8 = WEAPONS.len() as u8 + 1;
/// What a figure put out by explosive, by a mine and by fire is said to
/// have been put out with: past the ring (granskning 0104, fynd 7; they
/// were all a grenade's).
pub const BLAST: u8 = WEAPONS.len() as u8 + 2;
pub const MINED: u8 = WEAPONS.len() as u8 + 3;
pub const BURNT: u8 = WEAPONS.len() as u8 + 4;
const _: () = assert!(BURNT < BIKE);

/// Every weapon, by number. 0 is the knife, 1 the pistol each figure
/// starts with.
pub const WEAPONS: [Weapon; 16] = [
    Weapon {
        name: "Kniv",
        slot: Slot::Knife,
        price: 0,
        damage: 40,
        pellets: 1,
        through_armour: 850,
        falloff: 0,
        reach: m(17),
        interval: 450,
        automatic: true,
        magazine: 0,
        spare: 0,
        reload: 0,
        draw: 300,
        speed: 320,
        spread: 0,
        running: 0,
        burst: 0,
        kick: 0,
        reward: 1500,
        pierce: 0,
        scope: 0,
    },
    Weapon {
        name: "Pistol",
        slot: Slot::Secondary,
        price: 200,
        damage: 30,
        pellets: 1,
        through_armour: 470,
        falloff: 22,
        reach: m(1500),
        interval: 150,
        automatic: false,
        magazine: 20,
        spare: 100,
        reload: 2200,
        draw: 450,
        speed: 308,
        spread: 70,
        running: 420,
        burst: 40,
        kick: 6,
        reward: 300,
        pierce: 600,
        scope: 0,
    },
    Weapon {
        name: "Tung pistol",
        slot: Slot::Secondary,
        price: 700,
        damage: 53,
        pellets: 1,
        through_armour: 930,
        falloff: 12,
        reach: m(2000),
        interval: 225,
        automatic: false,
        magazine: 7,
        spare: 35,
        reload: 2200,
        draw: 450,
        speed: 300,
        spread: 50,
        running: 600,
        burst: 90,
        kick: 14,
        reward: 300,
        pierce: 900,
        scope: 0,
    },
    Weapon {
        name: "K-pist",
        slot: Slot::Primary,
        price: 1250,
        damage: 26,
        pellets: 1,
        through_armour: 600,
        falloff: 16,
        reach: m(1500),
        interval: 75,
        automatic: true,
        magazine: 30,
        spare: 120,
        reload: 2100,
        draw: 500,
        speed: 308,
        spread: 120,
        running: 210,
        burst: 18,
        kick: 6,
        reward: 600,
        pierce: 700,
        scope: 0,
    },
    Weapon {
        name: "Hagelgevär",
        slot: Slot::Primary,
        price: 1050,
        damage: 24,
        pellets: 9,
        through_armour: 500,
        falloff: 45,
        reach: m(400),
        interval: 880,
        automatic: false,
        magazine: 8,
        spare: 32,
        reload: 2500,
        draw: 600,
        speed: 282,
        spread: 560,
        running: 180,
        burst: 0,
        kick: 20,
        reward: 900,
        pierce: 300,
        scope: 0,
    },
    Weapon {
        name: "Karbin",
        slot: Slot::Primary,
        price: 2700,
        damage: 35,
        pellets: 1,
        through_armour: 775,
        falloff: 4,
        reach: m(3000),
        interval: 100,
        automatic: true,
        magazine: 30,
        spare: 90,
        reload: 2400,
        draw: 600,
        speed: 276,
        spread: 20,
        running: 760,
        burst: 22,
        kick: 16,
        reward: 300,
        pierce: 1400,
        scope: 0,
    },
    Weapon {
        name: "Prickskyttegevär",
        slot: Slot::Primary,
        price: 4750,
        damage: 115,
        pellets: 1,
        through_armour: 975,
        falloff: 1,
        reach: m(4000),
        interval: 1460,
        automatic: false,
        magazine: 5,
        spare: 30,
        reload: 3600,
        draw: 800,
        speed: 256,
        spread: 900,
        running: 1200,
        burst: 0,
        kick: 30,
        reward: 100,
        pierce: 2500,
        scope: 6,
    },
    Weapon {
        name: "Revolver",
        slot: Slot::Secondary,
        price: 600,
        damage: 86,
        pellets: 1,
        through_armour: 930,
        falloff: 10,
        reach: m(2500),
        interval: 400,
        automatic: false,
        magazine: 8,
        spare: 32,
        reload: 2300,
        draw: 500,
        speed: 296,
        spread: 60,
        running: 640,
        burst: 120,
        kick: 22,
        reward: 300,
        pierce: 1000,
        scope: 0,
    },
    Weapon {
        name: "Automatkarbin",
        slot: Slot::Primary,
        price: 3100,
        damage: 33,
        pellets: 1,
        through_armour: 700,
        falloff: 5,
        reach: m(3000),
        interval: 90,
        automatic: true,
        magazine: 30,
        spare: 90,
        reload: 3100,
        draw: 600,
        speed: 285,
        spread: 16,
        running: 700,
        burst: 18,
        kick: 13,
        reward: 300,
        pierce: 1300,
        scope: 0,
    },
    Weapon {
        name: "Lätt kulspruta",
        slot: Slot::Primary,
        price: 5200,
        damage: 32,
        pellets: 1,
        through_armour: 800,
        falloff: 8,
        reach: m(3000),
        interval: 80,
        automatic: true,
        magazine: 100,
        spare: 200,
        reload: 5700,
        draw: 900,
        speed: 245,
        spread: 60,
        running: 900,
        burst: 30,
        kick: 10,
        reward: 300,
        pierce: 1400,
        scope: 0,
    },
    Weapon {
        name: "Jaktgevär",
        slot: Slot::Primary,
        price: 1700,
        damage: 88,
        pellets: 1,
        through_armour: 850,
        falloff: 2,
        reach: m(4000),
        interval: 1250,
        automatic: false,
        magazine: 10,
        spare: 90,
        reload: 2900,
        draw: 700,
        speed: 300,
        spread: 700,
        running: 900,
        burst: 0,
        kick: 24,
        reward: 300,
        pierce: 1500,
        scope: 10,
    },
    // Its rounds are grenades (`nade::SHELL`): `damage` is not used, the
    // burst is (`nade::SHELL_REACH`, `SHELL_MOST`); `reach` is how far
    // the bots shoot it (granskning 0086, fynd 4).
    Weapon {
        name: "Granatkastare",
        slot: Slot::Primary,
        price: 3200,
        damage: 0,
        pellets: 1,
        through_armour: 1000,
        falloff: 0,
        reach: m(4000),
        interval: 800,
        automatic: false,
        magazine: 4,
        spare: 8,
        reload: 3400,
        draw: 1000,
        speed: 280,
        spread: 260,
        running: 1400,
        burst: 0,
        kick: 40,
        reward: 300,
        pierce: 0,
        scope: 0,
    },
    // The infiltrators' (Arena 25): the pistol each of them starts with,
    // a little weaker, heard much less and its shot not seen
    // ([`quiet`]).
    Weapon {
        name: "Ljuddämpad pistol",
        slot: Slot::Secondary,
        price: 300,
        damage: 28,
        pellets: 1,
        through_armour: 470,
        falloff: 24,
        reach: m(1500),
        interval: 160,
        automatic: false,
        magazine: 16,
        spare: 80,
        reload: 2200,
        draw: 450,
        speed: 308,
        spread: 60,
        running: 420,
        burst: 40,
        kick: 5,
        reward: 300,
        pierce: 500,
        scope: 0,
    },
    // The barbarians' (Arena 25): a blade, as the knife ([`melee`]), that
    // reaches further and cuts through armour, slower; a barbarian's blow
    // with it puts out one at full health (granskning 0102, fynd 1).
    Weapon {
        name: "Stridsyxa",
        slot: Slot::Primary,
        price: 1500,
        damage: 70,
        pellets: 1,
        through_armour: 1000,
        falloff: 0,
        reach: m(22),
        interval: 600,
        automatic: true,
        magazine: 0,
        spare: 0,
        reload: 0,
        draw: 550,
        speed: 300,
        spread: 0,
        running: 0,
        burst: 0,
        kick: 0,
        reward: 900,
        pierce: 0,
        scope: 0,
    },
    // The mages' (Arena 25): its bolts fly as the launcher's rounds do,
    // slower and nearly straight, and burst a little where they meet
    // something (`nade::BOLT`): `damage` is not used.
    Weapon {
        name: "Stav",
        slot: Slot::Primary,
        price: 2500,
        damage: 0,
        pellets: 1,
        through_armour: 1000,
        falloff: 0,
        reach: m(3000),
        interval: 450,
        automatic: false,
        magazine: 6,
        spare: 24,
        reload: 2600,
        draw: 700,
        speed: 285,
        spread: 30,
        running: 600,
        burst: 20,
        kick: 12,
        reward: 300,
        pierce: 0,
        scope: 0,
    },
    // The cyborgs' (Arena 25): one slow shot that goes through what is
    // not stone or concrete, with little lost on the way.
    Weapon {
        name: "Rälsgevär",
        slot: Slot::Primary,
        price: 4200,
        damage: 95,
        pellets: 1,
        through_armour: 1000,
        falloff: 0,
        reach: m(4000),
        interval: 1600,
        automatic: false,
        magazine: 4,
        spare: 16,
        reload: 3200,
        draw: 900,
        speed: 260,
        spread: 10,
        running: 1000,
        burst: 0,
        kick: 30,
        reward: 200,
        pierce: 9000,
        scope: 0,
    },
];

pub const KNIFE: u8 = 0;
/// The bit that marks the knife's heavy blow where a weapon is told
/// (`hap::SHOT`): `KNIFE | HEAVY`.
pub const HEAVY: u8 = 0x80;
pub const PISTOL: u8 = 1;
pub const HEAVY_PISTOL: u8 = 2;
pub const SMG: u8 = 3;
pub const SHOTGUN: u8 = 4;
pub const RIFLE: u8 = 5;
pub const SNIPER: u8 = 6;
pub const REVOLVER: u8 = 7;
pub const AUTO_RIFLE: u8 = 8;
pub const LMG: u8 = 9;
pub const HUNTER: u8 = 10;
/// Its rounds are grenades that burst where they meet something
/// (`nade::SHELL`, Arena 18).
pub const LAUNCHER: u8 = 11;
/// The factions' own (Arena 25).
pub const SILENCED: u8 = 12;
pub const AXE: u8 = 13;
pub const STAFF: u8 = 14;
pub const RAIL: u8 = 15;

/// Whether weapon `id` is a blade that strikes, the knife's way: a
/// swing at whom is near, never empty (Arena 25: the axe too).
pub const fn melee(id: u8) -> bool {
    id == KNIFE || id == AXE
}

/// Whether a shot of weapon `id` is heard little and not seen (Arena
/// 25).
pub const fn quiet(id: u8) -> bool {
    id == SILENCED
}

/// The grenade kind weapon `id` fires, for one whose rounds fly
/// (`nade::SHELL`, `nade::BOLT`).
pub const fn flies(id: u8) -> Option<u8> {
    match id {
        LAUNCHER => Some(crate::nade::SHELL),
        STAFF => Some(crate::nade::BOLT),
        _ => None,
    }
}
/// What a figure riding a bike has in hand (Arena 19): no weapon of the
/// table (and none of the numbers past it, `nade::AS_WEAPON`, `STORM`),
/// but its speed (`BIKE_SPEED`); it fires nothing.
pub const BIKE: u8 = 40;
/// The hands of a figure riding a bike (`Figure::riding`): no slot, but
/// which of `BIKE_PAINTS` paints the bike is, from this on.
pub const BIKE_HAND: u8 = 9;
pub const BIKE_PAINTS: u8 = 8;
/// The paints from this on are skis' (Arena 30): on the snow a pair of
/// skis stands where a bike would, and a figure on them goes as on a
/// bike; the page draws skis and poles.
pub const SKIS: u8 = 6;
const _: () = assert!(SKIS < BIKE_PAINTS);

/// The hand that holds the explosive (Arena 27): between the grenades'
/// and a bike's. It moves as the knife does.
pub const C4_HAND: u8 = 8;
const _: () = assert!(nade::SLOT as usize + nade::KINDS == C4_HAND as usize);
const _: () = assert!(C4_HAND < BIKE_HAND);

/// Whether `hand` is a bike's (`BIKE_HAND`).
pub const fn rides(hand: u8) -> bool {
    hand >= BIKE_HAND && hand < BIKE_HAND + BIKE_PAINTS
}

/// Whether `hand` is a pair of skis' ([`SKIS`]).
pub const fn skis(hand: u8) -> bool {
    rides(hand) && hand - BIKE_HAND >= SKIS
}
/// How fast a bike goes: three fifths more than a figure runs with a
/// knife in hand.
pub const BIKE_SPEED: i32 = 512;
/// No weapon in a slot.
pub const NONE: u8 = 255;

/// Running speed with the scope up, in thousandths.
pub const SCOPED_SPEED: i32 = 520;
/// Walking speed, in thousandths of running.
pub const WALK_SPEED: i32 = 520;
/// Speed ducking, in thousandths.
pub const DUCK_SPEED: i32 = 450;
/// How far a shot strays ducking, in thousandths of what it strays
/// standing.
pub const DUCK_SPREAD: i32 = 620;
/// What being in the air adds to how far a shot strays.
pub const AIR_SPREAD: i32 = 1_300;

/// How far a shot of weapon `id` strays, in 65 536ths of a turn: with the
/// scope up or not, at `speed` units a ms along the floor, as shot
/// `burst` of a burst, ducking or not, in the air or not. The room's and
/// the page's.
pub fn spread(id: u8, scoped: bool, speed: i32, burst: u8, ducked: bool, air: bool) -> i32 {
    let w = get(id);
    let mut s = i32::from(w.spread);
    if w.scope > 0 && scoped {
        s = i32::from(w.scope);
    }
    s += i32::from(w.running) * speed.min(w.speed) / w.speed.max(1);
    s += i32::from(w.burst) * i32::from(burst.min(10));
    if ducked {
        s = s * DUCK_SPREAD / 1000;
    }
    if air && w.magazine > 0 {
        s += AIR_SPREAD;
    }
    s
}

/// The weapon `id` as a pull of the trigger with `force` uses it: the
/// knife's heavy blow when it is the knife and the pull is hard (half of
/// [`crate::FORCE`] or more), slower and harder and a little shorter;
/// every other weapon as it is.
pub fn pull(id: u8, force: u8) -> Weapon {
    let w = *get(id);
    if id == KNIFE && force >= crate::FORCE / 2 {
        Weapon {
            damage: 65,
            interval: 1_000,
            reach: m(15),
            ..w
        }
    } else {
        w
    }
}

/// Whether weapon `id` has a scope to raise.
pub fn scoped(id: u8) -> bool {
    get(id).scope > 0
}

/// A weapon by number, the knife for anything else.
pub fn get(id: u8) -> &'static Weapon {
    WEAPONS.get(usize::from(id)).unwrap_or(&WEAPONS[0])
}

/// The way a burst throws the aim: for each shot of it, how far up and
/// to the side, in 65 536ths of a turn at a `kick` of 16. It climbs for
/// the first ten shots and then wanders left and right.
pub const KICK: [(i16, i16); 30] = [
    (0, 0),
    (0, 70),
    (4, 150),
    (-6, 235),
    (8, 320),
    (-10, 395),
    (-28, 455),
    (-50, 500),
    (-66, 530),
    (-60, 550),
    (-30, 560),
    (14, 566),
    (56, 570),
    (84, 572),
    (90, 574),
    (64, 576),
    (20, 578),
    (-28, 580),
    (-70, 582),
    (-92, 584),
    (-80, 586),
    (-40, 588),
    (10, 590),
    (52, 592),
    (80, 594),
    (78, 596),
    (44, 598),
    (0, 600),
    (-44, 602),
    (-70, 604),
];

/// How far the `n`th shot of a burst throws the aim, as yaw and pitch.
pub fn kick(w: &Weapon, n: u8) -> (i32, i32) {
    let (x, y) = KICK[usize::from(n).min(KICK.len() - 1)];
    (
        i32::from(x) * i32::from(w.kick) / 16,
        i32::from(y) * i32::from(w.kick) / 16,
    )
}

/// A burst is over when the next shot comes this much later than the
/// weapon could have fired it.
pub const SETTLE_MS: i64 = 260;

/// Points in the round of radius 1000, for where a shot strays: the same
/// table on the server and the page.
pub const STRAY: [(i16, i16); 32] = [
    (0, 0),
    (412, -118),
    (-305, 377),
    (156, 689),
    (-702, -215),
    (880, 301),
    (-118, -553),
    (534, -640),
    (-460, 760),
    (231, 241),
    (-938, 102),
    (690, 512),
    (-36, 960),
    (-603, -480),
    (318, -905),
    (944, -144),
    (-215, -118),
    (-760, 336),
    (120, -312),
    (586, 98),
    (-410, -830),
    (802, -470),
    (-980, -120),
    (40, 470),
    (-560, 120),
    (360, 860),
    (-140, -980),
    (660, -230),
    (-330, 590),
    (850, 470),
    (-860, -470),
    (260, -620),
];
