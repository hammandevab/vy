//! The race (Arena 32, [`crate::mode::RACE`]): six bikes with two on
//! each ride eight laps of Virveln ([`crate::virveln`]), and the first
//! over the line after the eighth wins (the owner, 17 December). Since
//! Arena 33 also on Lavinen ([`crate::lavinen`]), on the snow, where each
//! rider is on skis and its passenger on a sled behind: a race's track is
//! its map's ([`Track`]), and the race goes as on Virveln but where the
//! track says otherwise (skis faster down a slope and slower up one, and
//! a gorge whose floor puts out who lands on it).
//!
//! Each bike is a team of two: its rider in the even place, `2·k`, who
//! steers, jumps and boosts, and its passenger in the odd one, `2·k + 1`,
//! who sits on the carrier, looks and shoots where it likes, uses the
//! bike's item and buys for the bike's money. The passenger goes where
//! the bike goes: its body is the rider's, kept with it at every change
//! of course ([`State::carry`]), and no shot or blast finds it; the
//! bike's health is its rider's, and a bike put out falls with both,
//! and is back on the track [`RESPAWN`] later at the last gate it
//! passed. The bikes ride through each other: none is in another's way.
//!
//! A lap is the gates in order ([`Track::gates`]), so nobody cuts
//! across. On the track lie coins, the bike's money, which its
//! passenger spends in the shop while it rides; item boxes, each an item
//! for the bike that has none; and boost pads. The toll in the shortcut
//! takes money, or slows and harms a bike that has none.
//!
//! Everything is looked at in beats ([`BEAT`]), as the flag is, from
//! where each rider was at the last beat to where it is now; a bike's
//! pace (a boost, a slip) is a span of time, and the rider takes its
//! course afresh at each end of one, as at the moments of its breath
//! (`State::motion_since`).

use crate::geo::{isqrt, Body, Want, M, P, STEP};
use crate::nade::{self, Landmine, Nade};
use crate::weapons::{self, gear, Slot, NONE};
use crate::{hap, mode, shot, trig, Phase, State, FULL, MAX_MONEY, NOBODY, SLOTS};

const NEVER: i64 = i64::MAX;

/// Bikes in a race, two places each.
pub const BIKES: usize = SLOTS / 2;
/// Laps to ride.
pub const LAPS: u8 = 8;
/// The bikes are looked at this often while they race.
pub const BEAT: i64 = 100;
/// A bike put out is back on the track this long after.
pub const RESPAWN: i64 = 3_000;
/// The longest a race goes on: the bike furthest round then wins.
pub const RACE_TIME: i64 = 600_000;

/// How long after the lights go green nobody fires or uses an item: the
/// bikes leave the grid side by side.
pub const HOLD_FIRE: i64 = 3_000;

/// A bike's pace, in 1000ths of a bike's speed (`weapons::BIKE_SPEED`):
/// as it rides, boosted and slipping.
pub const PACE: i32 = 1_500;
pub const BOOST_PACE: i32 = 2_100;
pub const SLIP_PACE: i32 = 450;
/// A bot rides at this part of its bike's pace, in 1000ths, by the
/// room's level of bots: an easy one slower, a hard one as fast as a
/// player (`Setup::bots`).
pub const BOT_PACE: [i32; 3] = [870, 925, 1000];
/// How long a boost lasts, from the bike's own and from a pad; the most
/// a bike carries, and how many it begins with.
pub const BOOST_MS: i64 = 1_600;
pub const PAD_MS: i64 = 1_100;
pub const MOST_BOOSTS: u8 = 5;
pub const START_BOOSTS: u8 = 1;
/// How long a bike slips on oil, and how long a jammer holds the others.
pub const SLIP_MS: i64 = 1_300;
pub const JAM_MS: i64 = 2_500;

/// The money a bike begins with, a coin's, and what a bike put out
/// gives the one who did it.
pub const START_MONEY: u16 = 300;
pub const COIN_MONEY: u16 = 25;
pub const OUT_MONEY: u16 = 150;
pub const BAG_MONEY: u16 = 300;
/// A coin is taken by a bike whose rider passes within this of it, and
/// less than [`TAKE_UP`] above or below; it is back after
/// [`COIN_BACK`]. A box the same.
pub const COIN_REACH: i32 = M;
pub const BOX_REACH: i32 = 13 * M / 10;
pub const TAKE_UP: i32 = 12 * M / 10;
pub const COIN_BACK: i64 = 15_000;
pub const BOX_BACK: i64 = 6_000;
/// A boost pad is taken by a rider on the ground within this of its
/// height.
pub const PAD_UP: i32 = M / 2;
/// After the two on a bike change places, for so long neither shoots,
/// boosts or uses the bike's item (the owner's wish, Arena 32: they
/// change places after every lap).
pub const SWAP_HOLD: i64 = 500;
/// What the toll takes, and what it does to a bike without it.
pub const TOLL_PRICE: u16 = 150;
pub const TOLL_HARM: u8 = 30;
/// How long a bike goes at the slip's pace through the toll's barrier:
/// one that pays, and one that cannot, for longer (granskning 0117,
/// fynd 1: paid, the shortcut is a little faster than the turn; unpaid,
/// slower).
pub const TOLL_PAID_MS: i64 = 2_300;
pub const TOLL_BROKE_MS: i64 = 4_300;

/// Oil on the track: how many lie at most, how long one lies, and how
/// near a rider slips on it.
pub const OILS: usize = 8;
pub const OIL_MS: i64 = 25_000;
pub const OIL_R: i32 = 16 * M / 10;
/// A bike's own oil and mine do nothing to it this long after they are
/// laid.
pub const OWN_SAFE: i64 = 1_200;
/// What a bike lays behind it lies this far back.
pub const BEHIND: i32 = 2 * M;

/// The drone: its speed in units a ms, how long it flies, how
/// near it bursts at its mark, and how far it sees its mark from.
pub const DRONE_SPEED: i32 = 1_400;
pub const DRONE_LIFE: i64 = 6_000;
pub const DRONE_NEAR: i32 = 13 * M / 10;
pub const DRONE_SEES: i32 = 30 * M;
/// How high over the ground it flies.
pub const DRONE_UP: i32 = 7 * M / 10;

/// The items a bike carries, one at a time: from a box, or bought.
pub mod item {
    pub const NONE: u8 = 0;
    /// Oil laid behind: who rides over it slips.
    pub const OIL: u8 = 1;
    /// A mine laid behind (`crate::nade::Landmine`).
    pub const MINE: u8 = 2;
    /// A radio-controlled drone: it flies along the track to the bike
    /// ahead and bursts at it.
    pub const DRONE: u8 = 3;
    /// A vest and a helmet for the rider.
    pub const SHIELD: u8 = 4;
    /// Two boosts.
    pub const NITRO: u8 = 5;
    /// A bag of money.
    pub const BAG: u8 = 6;
    /// A jammer: every other bike loses its power for a while (it goes
    /// as on oil, and its boost is cut).
    pub const JAMMER: u8 = 7;
    pub const KINDS: u8 = 8;
}

/// What a race's happening says ([`hap::RACE`]): `b` what, `a` and `c`
/// as each says.
pub mod what {
    /// Bike `a` finished lap `c`.
    pub const LAP: u8 = 0;
    /// Bike `a` crossed the line after the last lap.
    pub const FINISH: u8 = 1;
    /// Bike `a` took item `c` from a box.
    pub const ITEM: u8 = 2;
    /// Figure `a` used item `c`.
    pub const USED: u8 = 3;
    /// Bike `a` slipped.
    pub const SLIP: u8 = 4;
    /// Bike `a` came through the toll: `c` 1 paid, 0 could not.
    pub const TOLL: u8 = 5;
    /// The race begins: the lights go green.
    pub const GO: u8 = 6;
    /// The two on bike `a` changed places.
    pub const SWAP: u8 = 7;
    /// A person came over from bike `c` to ride bike `a` with the person
    /// on it, in its bot's place, and the bot went to bike `c` (Arena 34).
    pub const PAIR: u8 = 8;
}

/// What the passenger buys while the bike rides ([`State::race_price`]):
/// weapons by their number, the grenades and the vest as elsewhere, and
/// these, which are the bike's item.
pub mod shop {
    pub const NITRO: u8 = 150;
    pub const OIL: u8 = 151;
    pub const MINE: u8 = 152;
    pub const DRONE: u8 = 153;
}

/// What the race's shop sells, and for how much: weapons, grenades and
/// the rider's vest and helmet, and the bike's own (`shop`).
pub fn price_of(it: u8) -> Option<u16> {
    let nade = |kind: u8| gear::NADE + kind;
    Some(match it {
        weapons::HEAVY_PISTOL => 150,
        weapons::SMG => 250,
        weapons::SHOTGUN => 300,
        weapons::AUTO_RIFLE => 450,
        weapons::LAUNCHER => 700,
        gear::VEST_HELMET => 200,
        _ if it == nade(weapons::nade::HE) => 100,
        _ if it == nade(weapons::nade::FLASH) => 80,
        _ if it == nade(weapons::nade::FIRE) => 150,
        shop::NITRO => 120,
        shop::OIL => 100,
        shop::MINE => 150,
        shop::DRONE => 350,
        _ => return None,
    })
}

/// A gate across the track, which a bike passes when its rider stands
/// in it at a beat: deeper along the track than a boosted bike goes in a
/// beat. Where a bike that falls after it begins again, on the floor how
/// high there (Lavinen's crest, Arena 33), and which way it faces then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub at: P,
    pub z: i32,
    pub yaw: u16,
}

impl Gate {
    pub fn has(&self, p: P) -> bool {
        p.0 >= self.x0 && p.0 <= self.x1 && p.1 >= self.y0 && p.1 <= self.y1
    }

    /// Its middle.
    pub fn middle(&self) -> P {
        ((self.x0 + self.x1) / 2, (self.y0 + self.y1) / 2)
    }
}

/// A gate in tenths of a metre, on the floor.
pub const fn gate(x0: i32, y0: i32, x1: i32, y1: i32, x: i32, y: i32, yaw: u16) -> Gate {
    gate_up(x0, y0, x1, y1, x, y, 0, yaw)
}

/// A gate in tenths of a metre, where a bike begins again `z`
/// twentieths up.
#[allow(clippy::too_many_arguments)]
pub const fn gate_up(x0: i32, y0: i32, x1: i32, y1: i32, x: i32, y: i32, z: i32, yaw: u16) -> Gate {
    let t = M / 10;
    Gate {
        x0: x0 * t,
        y0: y0 * t,
        x1: x1 * t,
        y1: y1 * t,
        at: (x * t, y * t),
        z: z * (M / 20),
        yaw,
    }
}

/// A point of the racing line, and what a bot does there ([`JUMP`],
/// [`BOOST`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub p: P,
    pub flags: u8,
}

pub const JUMP: u8 = 1;
pub const BOOST: u8 = 2;
/// A point a bot jumps at as it reaches it (Lavinen, Arena 33): it lies
/// past the edge of a gap, so that one riding at it jumps just before
/// the edge.
pub const LEAP: u8 = 4;
/// A point of a hairpin, or in the gap beside a rock (Lavinen, Arena
/// 33): a bot has reached it only when it comes near it, not when it is
/// past it along the way to the next (in a hairpin the lane before lies
/// beside the lane after), nor when it is still a few metres off (before
/// a rock it would turn into it).
pub const TURN: u8 = 8;

pub const fn way(x: i32, y: i32, flags: u8) -> Way {
    Way {
        p: (x * (M / 10), y * (M / 10)),
        flags,
    }
}

/// A boost pad: a box on the floor at height `z`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pad {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
    pub z: i32,
}

impl Pad {
    pub fn has(&self, p: P, z: i32) -> bool {
        p.0 >= self.x0
            && p.0 <= self.x1
            && p.1 >= self.y0
            && p.1 <= self.y1
            && (z - self.z).abs() <= PAD_UP
    }
}

pub const fn pad(x0: i32, y0: i32, x1: i32, y1: i32, z: i32) -> Pad {
    let t = M / 10;
    Pad {
        x0: x0 * t,
        y0: y0 * t,
        x1: x1 * t,
        y1: y1 * t,
        z: z * (M / 20),
    }
}

/// Oil lying on the track: where, until when, which bike laid it and
/// when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Oil {
    pub p: (i32, i32, i32),
    pub t: i64,
    pub until: i64,
    pub by: u8,
}

impl Oil {
    pub const NONE: Oil = Oil {
        p: (0, 0, 0),
        t: 0,
        until: 0,
        by: NOBODY,
    };

    pub fn lies(&self, now: i64) -> bool {
        self.until > now
    }
}

/// A race's track (Arena 33): its map's ([`crate::maps::Map::track`]).
/// What lies on it and how it is ridden: the gates in order, the racing
/// line the bots ride, a fork from the line and back (Virveln's bridge)
/// and the shortcut through the toll, the boost pads, the coins and the
/// item boxes, the toll, the grid; whether the bikes are skis, faster
/// down a slope and slower up one ([`DOWNHILL`], [`UPHILL`]); and the
/// pits, whose floor puts out a bike that stands on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub gates: &'static [Gate],
    pub line: &'static [Way],
    /// The fork: its way, the point of the line it leaves after and the
    /// one it comes back to.
    pub fork: &'static [Way],
    pub fork_at: usize,
    pub fork_join: usize,
    /// The shortcut through the toll, the same.
    pub cut: &'static [Way],
    pub cut_at: usize,
    pub cut_join: usize,
    pub pads: &'static [Pad],
    pub coins: &'static [(i32, i32, i32)],
    pub boxes: &'static [(i32, i32, i32)],
    pub toll: (i32, i32, i32, i32),
    pub grid: [(i32, i32); BIKES],
    pub skis: bool,
    /// x0, y0, x1, y1 and how high over the floor still counts.
    pub pits: &'static [(i32, i32, i32, i32, i32)],
}

/// The most coins and boxes a track has: as many as a view has bits for
/// (`wire::write_race`).
pub const COUNT_COINS: usize = 64;
pub const COUNT_BOXES: usize = 32;

impl Track {
    /// Whether the track's coins and boxes fit in a view.
    pub const fn fits(&self) -> bool {
        self.coins.len() <= COUNT_COINS && self.boxes.len() <= COUNT_BOXES
    }
}

/// On skis (Lavinen, Arena 33): the pace a slope gives, in 1000ths of the
/// bike's, going down it and going up it; and how much of the way there
/// a bike's pace comes at each beat, so that it gathers speed down a
/// slope and keeps a little of it after.
pub const DOWNHILL: i32 = 1_250;
pub const UPHILL: i32 = 800;
pub const HILL_STEP: i32 = 75;

/// The race: each bike's laps and gate, its boosts and slips, its item,
/// and what lies on the track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Race {
    /// The laps each bike has ridden, and the gate it passes next.
    pub lap: [u8; BIKES],
    pub gate: [u8; BIKES],
    /// When it passed its last gate.
    pub gate_t: [i64; BIKES],
    /// Where its rider was at the last beat.
    pub was: [(i32, i32, i32); BIKES],
    /// The boosts it carries; the boost it rides on, from and until.
    pub boosts: [u8; BIKES],
    pub boost: [(i64, i64); BIKES],
    /// It slips from and until.
    pub slip: [(i64, i64); BIKES],
    /// The item it carries ([`item`]).
    pub item: [u8; BIKES],
    /// When it crossed the line after its last lap; never before.
    pub done: [i64; BIKES],
    /// The pace its rider's course was last taken with.
    pub pace: [i32; BIKES],
    /// A bit for each bike: its rider pressed the boost since the last
    /// beat; it has come through the toll this lap.
    pub asked: u8,
    pub tolled: u8,
    /// When each coin and box is back; one that lies, not later than
    /// now.
    pub coin_at: [i64; COUNT_COINS],
    pub box_at: [i64; COUNT_BOXES],
    pub oil: [Oil; OILS],
    /// The drones in flight, by their place among the grenades:
    /// the rider they make for, and the point of the line they fly to.
    pub drones: [(u8, u8); nade::NADES],
    /// Where each sits, by the place the room's server knows it by (the
    /// one it came in at): the two on a bike change places after every
    /// lap, and a person who rides with a bot goes over to another who
    /// does (Arena 34, `State::seat_of`). When each bike's two last
    /// changed.
    pub seat: [u8; SLOTS],
    pub swap_t: [i64; BIKES],
    /// On skis: each bike's pace by the slope, in 1000ths ([`DOWNHILL`]),
    /// since when, and what it was before then.
    pub hill: [i32; BIKES],
    pub hill_t: [i64; BIKES],
    pub hill_was: [i32; BIKES],
}

impl Race {
    pub const NEW: Race = Race {
        lap: [0; BIKES],
        gate: [1; BIKES],
        gate_t: [0; BIKES],
        was: [(0, 0, 0); BIKES],
        boosts: [START_BOOSTS; BIKES],
        boost: [(0, 0); BIKES],
        slip: [(0, 0); BIKES],
        item: [item::NONE; BIKES],
        done: [NEVER; BIKES],
        pace: [0; BIKES],
        asked: 0,
        tolled: 0,
        coin_at: [0; COUNT_COINS],
        box_at: [0; COUNT_BOXES],
        oil: [Oil::NONE; OILS],
        drones: [(NOBODY, 0); nade::NADES],
        seat: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
        swap_t: [0; BIKES],
        hill: [1000; BIKES],
        hill_t: [0; BIKES],
        hill_was: [1000; BIKES],
    };

    /// How far round bike `k` is on a track of `n` gates: laps and gates,
    /// the most first.
    pub fn progress(&self, k: usize, n: usize) -> u32 {
        let n = n as u32;
        let g = (u32::from(self.gate[k]) + n - 1) % n;
        u32::from(self.lap[k]) * n + g
    }

    /// Bike `k`'s pace by the slope at `t`, in 1000ths.
    pub fn hill_at(&self, k: usize, t: i64) -> i32 {
        if t >= self.hill_t[k] {
            self.hill[k]
        } else {
            self.hill_was[k]
        }
    }
}

/// A bike's pace at `t`, of its boost and its slip: the room's and the
/// page's.
pub fn pace_at(boost: (i64, i64), slip: (i64, i64), t: i64) -> i32 {
    if t >= slip.0 && t < slip.1 {
        SLIP_PACE
    } else if t >= boost.0 && t < boost.1 {
        BOOST_PACE
    } else {
        PACE
    }
}

/// How many of the racing line's next points a drone looks at.
const DRONE_LOOKS: usize = 4;

/// The first of the racing line's points from `w` on, of the next few,
/// that a drone at `from` sees at its own height.
fn line_in_sight(
    track: &Track,
    ground: &crate::geo::Ground<'_>,
    from: (i32, i32, i32),
    w: usize,
) -> Option<usize> {
    let line = track.line;
    let a = (i64::from(from.0), i64::from(from.1), i64::from(from.2));
    (0..DRONE_LOOKS).map(|j| (w + j) % line.len()).find(|&c| {
        let p = line[c].p;
        shot::clear(ground, a, (i64::from(p.0), i64::from(p.1), a.2))
    })
}

/// How far `p` is over the finishing line, along the way the race goes
/// through it.
fn over_line(track: &Track, p: P) -> i64 {
    let g = track.gates[0];
    let (fx, fy) = crate::trig::flat(g.yaw);
    i64::from(p.0 - g.at.0) * i64::from(fx) + i64::from(p.1 - g.at.1) * i64::from(fy)
}

/// The first moment after `t` at which a bike's pace may change.
pub fn change_after(boost: (i64, i64), slip: (i64, i64), t: i64) -> i64 {
    [boost.0, boost.1, slip.0, slip.1]
        .into_iter()
        .filter(|&m| m > t && m != 0)
        .min()
        .unwrap_or(NEVER)
}

/// What a figure wants with its bike at `pace`: the steps sped up or
/// slowed. The room's and the page's.
pub fn paced(w: Want, pace: i32) -> Want {
    let s = |d: P| (d.0 * pace / 1000, d.1 * pace / 1000);
    Want {
        d: [s(w.d[0]), s(w.d[1])],
        duck: w.duck,
    }
}

/// A passenger's eye: over its rider's and behind it, the way it looks.
/// Within the rider's square along the floor, so that it is never in a
/// wall the rider is not in; the room's and the page's (its camera).
pub const SEAT_BACK: i64 = 35 * M as i64 / 100;
pub const SEAT_UP: i64 = 30 * M as i64 / 100;

pub fn seat_eye(eye: (i64, i64, i64), yaw: u16) -> (i64, i64, i64) {
    let f = trig::flat(yaw);
    let one = i64::from(trig::ONE);
    (
        eye.0 - i64::from(f.0) * SEAT_BACK / one,
        eye.1 - i64::from(f.1) * SEAT_BACK / one,
        eye.2 + SEAT_UP,
    )
}

/// The places of the bikes of `race`, first to last, with each rider
/// at `at`: by laps and gates, then by how near each is to its next
/// gate. The room's and the page's.
pub fn order_of(track: &Track, race: &Race, at: impl Fn(usize) -> P) -> [u8; BIKES] {
    let mut order = [0u8, 1, 2, 3, 4, 5];
    let gates = track.gates;
    let key = |k: usize| {
        let g = gates[usize::from(race.gate[k]) % gates.len()];
        (
            core::cmp::Reverse(race.done[k] != NEVER),
            race.done[k],
            core::cmp::Reverse(race.progress(k, gates.len())),
            apart(at(k), g.middle()),
            k,
        )
    };
    order.sort_unstable_by_key(|&k| key(usize::from(k)));
    order
}

/// The bike of the place `i`, and whether `i` is its rider.
pub fn bike_of(i: usize) -> usize {
    i / 2
}

pub fn rides(i: usize) -> bool {
    i.is_multiple_of(2)
}

/// The hand of the rider of bike `k`: a bike in its paint.
pub fn hand_of(k: usize) -> u8 {
    weapons::BIKE_HAND + k as u8
}

/// How near `q` came to the way from `a` to `b` along the floor,
/// squared.
fn near_way(a: P, b: P, q: P) -> i64 {
    let (dx, dy) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    let (qx, qy) = (i64::from(q.0 - a.0), i64::from(q.1 - a.1));
    let len = dx * dx + dy * dy;
    if len == 0 {
        return qx * qx + qy * qy;
    }
    let t = i128::from((qx * dx + qy * dy).clamp(0, len));
    let along = |d: i64| (i128::from(d) * t / i128::from(len)) as i64;
    let (cx, cy) = (along(dx) - qx, along(dy) - qy);
    cx * cx + cy * cy
}

/// The distance along the floor.
fn apart(a: P, b: P) -> i64 {
    let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    isqrt(dx * dx + dy * dy)
}

/// The point of the racing line a bike at `p` makes for: the one after
/// the nearest.
pub fn line_after(track: &Track, p: P) -> usize {
    let line = track.line;
    let k = (0..line.len())
        .min_by_key(|&k| apart(line[k].p, p))
        .unwrap_or(0);
    (k + 1) % line.len()
}

/// The point `w` of the bots' ways: of the line, the fork's way
/// ([`Track::fork`], from 256) or the shortcut's ([`Track::cut`], from
/// 512).
pub fn way_at(track: &Track, w: u16) -> Way {
    let line = track.line;
    match w >> 8 {
        1 if !track.fork.is_empty() => track.fork[usize::from(w & 255).min(track.fork.len() - 1)],
        2 if !track.cut.is_empty() => track.cut[usize::from(w & 255).min(track.cut.len() - 1)],
        _ => line[usize::from(w & 255) % line.len()],
    }
}

/// The way after `w`: along its own, and from the last of a fork's back
/// to the line.
pub fn way_next(track: &Track, w: u16) -> u16 {
    let k = usize::from(w & 255);
    let n = track.line.len();
    match w >> 8 {
        1 if k + 1 >= track.fork.len() => (track.fork_join % n) as u16,
        2 if k + 1 >= track.cut.len() => (track.cut_join % n) as u16,
        1 | 2 => w + 1,
        _ => ((k + 1) % n) as u16,
    }
}

impl State {
    /// Whether the room races.
    pub fn race(&self) -> bool {
        self.setup.mode == mode::RACE
    }

    /// The track of the race: its map's, or Virveln's on a map without
    /// one (Arena 33).
    pub fn track(&self) -> &'static Track {
        self.the_map().track.unwrap_or(&crate::virveln::TRACK)
    }

    /// Whether figure `i` is a passenger, carried by its bike's rider.
    pub fn carried(&self, i: usize) -> bool {
        self.race() && !rides(i) && self.fig[i].present && self.fig[i ^ 1].present
    }

    /// Whether the race is in its first seconds, when nobody fires
    /// ([`HOLD_FIRE`]).
    pub fn holds_fire(&self) -> bool {
        self.race()
            && self.phase == Phase::Play
            && self.t < self.round_t0 + crate::FREEZE + HOLD_FIRE
    }

    /// Whether figure `i` may not shoot, boost or use its bike's item
    /// now: at the start, or just after the two on its bike changed
    /// places.
    pub fn holds_fire_at(&self, i: usize) -> bool {
        self.holds_fire()
            || (self.race() && i < SLOTS && self.t < self.race.swap_t[bike_of(i)] + SWAP_HOLD)
    }

    /// The place in the room of the person the room's server knows by
    /// `slot` (the place it came in at): its own, or in a race where the
    /// race has seated it (`Race::seat`).
    pub fn seat_of(&self, slot: usize) -> usize {
        if slot < SLOTS {
            usize::from(self.race.seat[slot])
        } else {
            slot
        }
    }

    /// The place the room's server knows the one in place `i` by: the
    /// other way of [`State::seat_of`].
    pub fn slot_of(&self, i: usize) -> usize {
        (0..SLOTS)
            .find(|&slot| usize::from(self.race.seat[slot]) == i)
            .unwrap_or(i)
    }

    /// The two on bike `k` change places: who they are (their names,
    /// whether they are bots, their scores and what their pages have
    /// sent) goes over to the other place; what the place has (the
    /// body and the bike under it, what is in its hands, its health, the
    /// bike's money) stays. A bot that comes to the bar rides on from
    /// where the bike is; for a moment neither shoots or boosts.
    pub(crate) fn race_swap(&mut self, k: usize, told: bool) {
        let now = self.t;
        let here = self.fig[2 * k].body(now);
        self.race_trade(2 * k, 2 * k + 1);
        if told {
            self.race.swap_t[k] = now;
            self.race.asked &= !(1 << k);
            self.happened(
                hap::RACE,
                k as u8,
                what::SWAP,
                0,
                (here.p.0, here.p.1, here.z),
            );
        }
    }

    /// The ones in places `x` and `y` change places, as the two on a
    /// bike do ([`State::race_swap`]): who they are goes over, what the
    /// places have stays, and the room's server knows each by the place
    /// it came in at as before (`Race::seat`). A bot that comes to a bar
    /// rides on from where its bike is.
    pub(crate) fn race_trade(&mut self, x: usize, y: usize) {
        let now = self.t;
        let (mut a, mut b) = (self.fig[x], self.fig[y]);
        macro_rules! trade {
            ($($f:ident),*) => {
                $(core::mem::swap(&mut a.$f, &mut b.$f);)*
            };
        }
        trade!(
            bot,
            name,
            name_len,
            kills,
            deaths,
            assists,
            dmg_round,
            dmg_match,
            kills_round,
            zone_round,
            mvps,
            nade_round,
            nade_match,
            last_stamp,
            ack,
            since
        );
        for (f, i) in [(&mut a, x), (&mut b, y)] {
            f.trigger = false;
            f.mind.think_at = now;
            if rides(i) {
                let here = self.fig[i].body(now);
                f.mind.way = line_after(self.track(), here.p) as u16;
                f.mind.track = (here.p.0, here.p.1, here.z);
                f.mind.track_t = now;
                f.mind.stuck = 0;
            }
        }
        (self.fig[x], self.fig[y]) = (a, b);
        let (sx, sy) = (self.slot_of(x), self.slot_of(y));
        self.race.seat[sx] = y as u8;
        self.race.seat[sy] = x as u8;
    }

    /// Everyone back in the place they came in at (before a race, and
    /// when the room leaves the race).
    pub(crate) fn race_unswap(&mut self) {
        for slot in 0..SLOTS {
            let i = self.seat_of(slot);
            if i != slot {
                self.race_trade(i, slot);
            }
        }
        self.race.swap_t = [0; BIKES];
    }

    /// The person who rides bike `k` with a bot: its place.
    pub(crate) fn alone_on(&self, k: usize) -> Option<usize> {
        let (r, p) = (self.fig[2 * k], self.fig[2 * k + 1]);
        let person = |f: &crate::Figure| f.present && !f.bot;
        match (person(&r), person(&p)) {
            (true, false) if p.present => Some(2 * k),
            (false, true) if r.present => Some(2 * k + 1),
            _ => None,
        }
    }

    /// Bike `k` is at its line, where its two have just changed places,
    /// and on the ground. When a person rides it with a bot, and another
    /// person rides with a bot on another bike on the ground, the one of
    /// the two on the bike further back in the race (`race_order`) goes
    /// over to the bike ahead, in that bot's place, and the bot goes back
    /// to the bike it left (the owner, granskning 0121, fynd 1; 0136,
    /// fynd 1): pairing never costs the pair the place in the race the
    /// one ahead had. Never onto or off a bike in the air or one that has
    /// finished; then at the next line, of either bike. The one who stays
    /// is not touched: it shoots on.
    pub(crate) fn race_pair(&mut self, k: usize) {
        let now = self.t;
        let ground = |s: &State, j: usize| {
            let d = &s.fig[2 * j];
            d.present && d.alive && !d.body(now).air && s.race.done[j] == NEVER
        };
        if self.alone_on(k).is_none() || !ground(self, k) {
            return;
        }
        let Some(j) = (0..BIKES)
            .filter(|&j| j != k && ground(self, j))
            .find(|&j| self.alone_on(j).is_some())
        else {
            return;
        };
        let order = self.race_order();
        let place = |b: usize| order.iter().position(|&o| usize::from(o) == b);
        let (back, ahead) = if place(k) > place(j) { (k, j) } else { (j, k) };
        let (Some(me), Some(mate)) = (self.alone_on(back), self.alone_on(ahead)) else {
            return;
        };
        let bot = mate ^ 1;
        // What each asked of its bike's boost goes with it: the person's
        // from the bike it leaves, when it rode it, and the bot's from the
        // bike ahead, when the bot rode it, not the one who stays
        // (granskning 0136, fynd 2).
        if rides(me) {
            self.race.asked &= !(1 << back);
        }
        if rides(bot) {
            self.race.asked &= !(1 << ahead);
        }
        self.race_trade(me, bot);
        let here = self.fig[2 * ahead].body(now);
        self.happened(
            hap::RACE,
            ahead as u8,
            what::PAIR,
            back as u8,
            (here.p.0, here.p.1, here.z),
        );
    }

    /// Whether figure `i` is in the world for shots and blasts: present,
    /// standing, and not carried.
    pub fn target(&self, i: usize) -> bool {
        self.fig[i].present && self.fig[i].alive && !self.carried(i)
    }

    /// The bike's money: its passenger's.
    pub fn purse(&self, k: usize) -> u16 {
        self.fig[2 * k + 1].money
    }

    fn pay(&mut self, k: usize, add: i32) {
        let f = &mut self.fig[2 * k + 1];
        f.money = (i32::from(f.money) + add).clamp(0, i32::from(MAX_MONEY)) as u16;
    }

    /// The passenger of the rider `i` goes as the rider does: its body
    /// and its courses are the rider's.
    pub(crate) fn carry(&mut self, i: usize) {
        if !self.race() || !rides(i) || i + 1 >= SLOTS || !self.fig[i + 1].present {
            return;
        }
        let d = self.fig[i];
        let p = &mut self.fig[i + 1];
        p.b = d.b;
        p.t = d.t;
        p.want = d.want;
        p.run = d.run;
        p.run_end = d.run_end;
        p.hist = d.hist;
        p.hist_at = d.hist_at;
        p.hist_len = d.hist_len;
        p.settled = d.settled;
        p.renew_at = NEVER;
    }

    /// The pace of figure `i`'s bike at `t`, when it is a rider in a race:
    /// else none (1000).
    pub(crate) fn race_pace(&self, i: usize, t: i64) -> i32 {
        if !self.race() || !rides(i) || !self.fig[i].riding() {
            return 1000;
        }
        let k = bike_of(i);
        let pace =
            pace_at(self.race.boost[k], self.race.slip[k], t) * self.race.hill_at(k, t) / 1000;
        if self.fig[i].bot {
            pace * BOT_PACE[usize::from(self.setup.bots.min(2))] / 1000
        } else {
            pace
        }
    }

    /// The first moment after `t` at which the pace of figure `i`'s bike
    /// changes.
    pub(crate) fn race_change(&self, i: usize, t: i64) -> i64 {
        if !self.race() || !rides(i) {
            return NEVER;
        }
        let k = bike_of(i);
        let hill = self.race.hill_t[k];
        change_after(self.race.boost[k], self.race.slip[k], t).min(if hill > t {
            hill
        } else {
            NEVER
        })
    }

    /// A race begins: everyone on the grid, the riders on their bikes
    /// and the passengers with a pistol behind them.
    pub(crate) fn race_start(&mut self) {
        let now = self.t;
        // Everyone in the place it came in at, as it chose (to ride or
        // to sit behind), but two who would ride with a bot each ride one
        // bike: the one on the bike of the higher number goes to the
        // other's, in its bot's place (granskning 0121, fynd 1 och 2;
        // 0136, fynd 3). The places on the grid are dealt after.
        self.race_unswap();
        self.race = Race::NEW;
        self.race_at = NEVER;
        let mut alone = [0; BIKES];
        let mut n = 0;
        for k in 0..BIKES {
            if let Some(i) = self.alone_on(k) {
                alone[n] = i;
                n += 1;
            }
        }
        for two in alone[..n].chunks_exact(2) {
            self.race_trade(two[1], two[0] ^ 1);
        }
        // The places on the grid, dealt anew.
        let mut order = [0usize, 1, 2, 3, 4, 5];
        for k in (1..BIKES).rev() {
            let j = self.below(k as u32 + 1) as usize;
            order.swap(k, j);
        }
        for (k, &place) in order.iter().enumerate() {
            let (d, p) = (2 * k, 2 * k + 1);
            let at = self.track().grid[place];
            for i in [d, p] {
                let f = &mut self.fig[i];
                if !f.present {
                    continue;
                }
                f.alive = true;
                f.hp = FULL;
                f.armour = 0;
                f.helmet = false;
                f.nades = [0; nade::KINDS];
                f.c4 = 0;
                f.blind = 0;
                f.blind_t = 0;
                f.blind_by = NOBODY;
                f.reload_end = NEVER;
                f.back_at = NEVER;
                f.scoped = false;
                f.money = 0;
                if rides(i) {
                    f.primary = NONE;
                    f.secondary = NONE;
                    f.mag = [0; 2];
                    f.spare = [0; 2];
                    f.hand = hand_of(k);
                } else {
                    let w = weapons::get(weapons::PISTOL);
                    f.primary = NONE;
                    f.secondary = weapons::PISTOL;
                    f.mag = [0, w.magazine];
                    f.spare = [0, w.spare];
                    f.hand = Slot::Secondary as u8;
                    f.money = START_MONEY;
                }
            }
            if self.fig[d].present {
                self.place(d, at, 16_384);
            }
            let b = self.fig[d].body(now);
            self.race.was[k] = (b.p.0, b.p.1, b.z);
            let way = line_after(self.track(), at) as u16;
            for i in [d, p] {
                if self.fig[i].present && self.fig[i].bot {
                    let m = &mut self.fig[i].mind;
                    m.think_at = now + 100 + 37 * i as i64;
                    m.foe = NOBODY;
                    m.way = way;
                    m.stuck = 0;
                    m.track = (at.0, at.1, b.z);
                    m.track_t = now;
                    m.lead_t = 0;
                }
            }
        }
    }

    /// The race's play begins: the lights go green.
    pub(crate) fn race_play(&mut self) {
        let now = self.t;
        self.phase_end = now + RACE_TIME;
        self.race_at = now + BEAT;
        // The bots have not been stuck through the wait on the grid.
        for f in self.fig.iter_mut() {
            f.mind.track_t = now;
        }
        self.happened(hap::RACE, NOBODY, what::GO, 0, (0, 0, 0));
    }

    /// The bike furthest round: the first over the line, else the one
    /// with the most laps and gates, and of those the one that passed
    /// its last gate first.
    pub fn race_leader(&self) -> u8 {
        let mut best: Option<(usize, (bool, u32, i64))> = None;
        for k in 0..BIKES {
            if !self.fig[2 * k].present {
                continue;
            }
            let key = (
                self.race.done[k] != NEVER,
                self.race.progress(k, self.track().gates.len()),
                -self.race.gate_t[k],
            );
            if best.is_none_or(|(_, b)| key > b) {
                best = Some((k, key));
            }
        }
        best.map_or(NOBODY, |(k, _)| k as u8)
    }

    /// The places of the bikes, first to last: by laps and gates, then by
    /// how near each is to its next gate.
    pub fn race_order(&self) -> [u8; BIKES] {
        let now = self.t;
        order_of(self.track(), &self.race, |k| self.fig[2 * k].pos(now))
    }

    /// A beat of the race: each bike that rides passes its gate, takes
    /// pads, coins and boxes, slips on oil and comes through the toll,
    /// and the riders whose pace changed take their courses afresh.
    pub(crate) fn race_beat(&mut self) {
        let now = self.t;
        self.race_at = NEVER;
        if !self.race() || self.phase != Phase::Play {
            return;
        }
        let mut first: Option<(i64, usize, P)> = None;
        for k in 0..BIKES {
            let d = 2 * k;
            let f = self.fig[d];
            if !f.present || !f.alive || self.race.done[k] != NEVER {
                continue;
            }
            let b = f.body(now);
            let p = (b.p.0, b.p.1, b.z);
            if self.race_gate(k, b.p) {
                // Of those over the line in the same beat, the one
                // furthest over it wins, not the lowest number
                // (granskning 0117, fynd 5).
                let over = over_line(self.track(), b.p);
                if first.is_none_or(|(o, _, _)| over > o) {
                    first = Some((over, k, b.p));
                }
                continue;
            }
            if self.race_pit(k, &b) {
                continue;
            }
            self.race_pads(k, &b);
            self.race_coins(k, p);
            self.race_slips(k, p, b.air);
            self.race_toll(k, b.p);
            self.race_hill(k, &b);
            self.race.was[k] = p;
        }
        if let Some((_, k, p)) = first {
            self.happened(hap::RACE, k as u8, what::FINISH, LAPS, (p.0, p.1, 0));
            self.end_match(k as u8);
            return;
        }
        // Oil that has dried.
        for o in self.race.oil.iter_mut() {
            if o.by != NOBODY && !o.lies(now) {
                *o = Oil::NONE;
            }
        }
        self.race_paces();
        let mut next = now + BEAT;
        for k in 0..BIKES {
            next = next.min(change_after(self.race.boost[k], self.race.slip[k], now));
        }
        self.race_at = next;
    }

    /// Each rider whose pace is not the one its course was taken with
    /// takes it afresh from now.
    pub(crate) fn race_paces(&mut self) {
        let now = self.t;
        for k in 0..BIKES {
            let d = 2 * k;
            if !self.fig[d].present || !self.fig[d].alive {
                continue;
            }
            let pace = self.race_pace(d, now);
            if pace != self.race.pace[k] {
                self.race.pace[k] = pace;
                let b = self.fig[d].body(now);
                self.set_course(d, now, b);
            }
        }
    }

    /// Bike `k`'s rider is at `p`: it passes its next gate there, and
    /// the line after its last lap. Whether it has finished.
    fn race_gate(&mut self, k: usize, p: P) -> bool {
        let now = self.t;
        let gates = self.track().gates;
        let g = usize::from(self.race.gate[k]) % gates.len();
        if !gates[g].has(p) {
            return false;
        }
        self.race.gate[k] = ((g + 1) % gates.len()) as u8;
        self.race.gate_t[k] = now;
        if g != 0 {
            return false;
        }
        self.race.lap[k] = self.race.lap[k].saturating_add(1);
        self.race.tolled &= !(1 << k);
        let at = (p.0, p.1, 0);
        if self.race.lap[k] >= LAPS {
            self.race.done[k] = now;
            return true;
        }
        self.happened(hap::RACE, k as u8, what::LAP, self.race.lap[k], at);
        // After every lap the two on the bike change places (the owner,
        // Arena 32), and one who rides with a bot goes over to another
        // who does (Arena 34).
        self.race_swap(k, true);
        self.race_pair(k);
        false
    }

    /// Bike `k`'s rider asked for a boost, or rides over a pad.
    fn race_pads(&mut self, k: usize, b: &Body) {
        let now = self.t;
        let bit = 1u8 << k;
        let (from, until) = self.race.boost[k];
        let boosted = now >= from && now < until;
        if !b.air && self.track().pads.iter().any(|pad| pad.has(b.p, b.z)) {
            self.race.boost[k] = if boosted {
                (from, until.max(now + PAD_MS))
            } else {
                (now, now + PAD_MS)
            };
        }
        // (Not just after the two changed places; boosting is free at the
        // start, when nobody shoots.)
        let changing = now < self.race.swap_t[k] + SWAP_HOLD;
        if self.race.asked & bit != 0 && self.race.boosts[k] > 0 && !changing {
            // (A boost asked for on a boost makes it longer.)
            let (from, until) = self.race.boost[k];
            self.race.boosts[k] -= 1;
            self.race.boost[k] = if now >= from && now < until {
                (from, until + BOOST_MS)
            } else {
                (now, now + BOOST_MS)
            };
        }
        self.race.asked &= !bit;
    }

    /// Bike `k`'s rider went from where it was to `p`: the coins and the
    /// boxes it passed are its.
    fn race_coins(&mut self, k: usize, p: (i32, i32, i32)) {
        let now = self.t;
        let was = self.race.was[k];
        let near = |c: &(i32, i32, i32), reach: i32| {
            near_way((was.0, was.1), (p.0, p.1), (c.0, c.1)) <= i64::from(reach).pow(2)
                && (c.2 - p.2).abs() <= TAKE_UP
        };
        let track = self.track();
        for (c, coin) in track.coins.iter().enumerate() {
            if self.race.coin_at[c] <= now && near(coin, COIN_REACH) {
                self.race.coin_at[c] = now + COIN_BACK;
                self.pay(k, i32::from(COIN_MONEY));
            }
        }
        for (c, b) in track.boxes.iter().enumerate() {
            if self.race.box_at[c] <= now && near(b, BOX_REACH) {
                self.race.box_at[c] = now + BOX_BACK;
                if self.race.item[k] == item::NONE {
                    let it = self.roll_item(k);
                    self.race.item[k] = it;
                    self.happened(hap::RACE, k as u8, what::ITEM, it, *b);
                }
            }
        }
    }

    /// The item a box gives bike `k`: better the further back it is.
    fn roll_item(&mut self, k: usize) -> u8 {
        let order = self.race_order();
        let place = order.iter().position(|&b| usize::from(b) == k).unwrap_or(0);
        let roll = self.below(100);
        // The front gets what is laid behind; the back what goes forward.
        let table: [(u32, u8); 7] = if place < 2 {
            [
                (30, item::OIL),
                (55, item::MINE),
                (72, item::SHIELD),
                (86, item::NITRO),
                (96, item::BAG),
                (100, item::DRONE),
                (100, item::JAMMER),
            ]
        } else if place < 4 {
            [
                (16, item::OIL),
                (30, item::MINE),
                (55, item::DRONE),
                (70, item::SHIELD),
                (88, item::NITRO),
                (96, item::BAG),
                (100, item::JAMMER),
            ]
        } else {
            [
                (5, item::OIL),
                (10, item::MINE),
                (45, item::DRONE),
                (55, item::SHIELD),
                (80, item::NITRO),
                (90, item::BAG),
                (100, item::JAMMER),
            ]
        };
        table
            .iter()
            .find(|(top, _)| roll < *top)
            .map_or(item::NITRO, |&(_, it)| it)
    }

    /// Bike `k`'s rider at `p` slips on oil it rides over.
    fn race_slips(&mut self, k: usize, p: (i32, i32, i32), air: bool) {
        let now = self.t;
        if air || now < self.race.slip[k].1 {
            return;
        }
        // Along the whole way since the last beat, as the coins are
        // (granskning 0117, fynd 8).
        let was = self.race.was[k];
        let hit = self.race.oil.iter().any(|o| {
            o.lies(now)
                && !(usize::from(o.by) == k && now < o.t + OWN_SAFE)
                && near_way((was.0, was.1), (p.0, p.1), (o.p.0, o.p.1)) <= i64::from(OIL_R).pow(2)
                && (o.p.2 - p.2).abs() <= TAKE_UP
        });
        if hit {
            self.race.slip[k] = (now, now + SLIP_MS);
            self.race.boost[k] = (0, 0);
            self.happened(hap::RACE, k as u8, what::SLIP, 0, p);
        }
    }

    /// Bike `k`'s rider at `p` comes through the toll: once a lap it pays,
    /// or slips and is harmed.
    fn race_toll(&mut self, k: usize, p: P) {
        let now = self.t;
        let bit = 1u8 << k;
        // The lane and the tyres a metre high on each side of it, which a
        // bike jumps up on: none rides past the gantry without paying
        // (granskning 0117, fynd 4). (Six metres deep, more than a boosted
        // bike goes in a beat.)
        let (x0, y0, x1, y1) = self.track().toll;
        let (x0, x1) = (x0 - M, x1 + M);
        if self.race.tolled & bit != 0 || p.0 < x0 || p.0 > x1 || p.1 < y0 || p.1 > y1 {
            return;
        }
        self.race.tolled |= bit;
        let at = (p.0, p.1, 0);
        // Through the barrier at the slip's pace, and no boost.
        self.race.boost[k] = (0, 0);
        if self.purse(k) >= TOLL_PRICE {
            self.pay(k, -i32::from(TOLL_PRICE));
            self.race.slip[k] = (now, now + TOLL_PAID_MS);
            self.happened(hap::RACE, k as u8, what::TOLL, 1, at);
            return;
        }
        self.happened(hap::RACE, k as u8, what::TOLL, 0, at);
        self.race.slip[k] = (now, now + TOLL_BROKE_MS);
        let d = 2 * k;
        let hp = self.fig[d].hp;
        if hp <= TOLL_HARM {
            self.put_out(d, d, weapons::BLAST, 0);
        } else {
            self.fig[d].hp = hp - TOLL_HARM;
        }
    }

    /// Bike `k`'s rider `b` stands on the floor of one of the track's
    /// pits (Lavinen's gorge, Arena 33): it is out. Whether it was.
    fn race_pit(&mut self, k: usize, b: &Body) -> bool {
        let pits = self.track().pits;
        if b.air || pits.is_empty() {
            return false;
        }
        let p = b.p;
        let fell = pits.iter().any(|&(x0, y0, x1, y1, z)| {
            p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1 && b.z <= z
        });
        if fell {
            let d = 2 * k;
            self.put_out(d, d, weapons::BLAST, 0);
        }
        fell
    }

    /// On skis, bike `k`'s rider `b` on a ramp going up it or down it: its
    /// pace comes a step nearer [`UPHILL`] or [`DOWNHILL`] at each beat,
    /// and on the flat back to its own. In the air it keeps what it had.
    fn race_hill(&mut self, k: usize, b: &Body) {
        if !self.track().skis || b.air {
            return;
        }
        let now = self.t;
        let step = self.fig[2 * k].step();
        let way = self
            .ground()
            .underfoot(b.p, b.z)
            .and_then(crate::maps::look::ramp);
        let up = match way {
            Some(0) => step.0,
            Some(1) => -step.0,
            Some(2) => step.1,
            Some(_) => -step.1,
            None => 0,
        };
        let want = match up {
            0 => 1000,
            u if u > 0 => UPHILL,
            _ => DOWNHILL,
        };
        let h = self.race.hill[k];
        let next = h + (want - h).clamp(-HILL_STEP, HILL_STEP);
        if next != h {
            self.race.hill_was[k] = h;
            self.race.hill[k] = next;
            self.race.hill_t[k] = now;
        }
    }

    /// Figure `j` is put out in a race: its bike falls, with both on it,
    /// and is back [`RESPAWN`] later.
    pub(crate) fn race_out(&mut self, j: usize) {
        if !self.race() || self.phase != Phase::Play {
            return;
        }
        let now = self.t;
        let k = bike_of(j);
        for i in [2 * k, 2 * k + 1] {
            let f = &mut self.fig[i];
            if !f.present {
                continue;
            }
            if f.alive {
                f.alive = false;
                f.hp = 0;
                f.trigger = false;
                f.reload_end = NEVER;
                f.scoped = false;
                f.sprint = false;
            }
            f.back_at = now + RESPAWN;
        }
        self.race.boost[k] = (0, 0);
        self.race.slip[k] = (0, 0);
        self.race.pace[k] = 0;
        self.race.hill[k] = 1000;
        self.race.hill_was[k] = 1000;
        self.race.hill_t[k] = 0;
        for i in [2 * k, 2 * k + 1] {
            if self.fig[i].present {
                self.rewalk(i);
            }
        }
    }

    /// Figure `i`, whose moment has come, is back on its bike at the
    /// last gate it passed, a little to the side by its bike's number.
    pub(crate) fn race_back(&mut self, i: usize) {
        let now = self.t;
        let k = bike_of(i);
        {
            let f = &mut self.fig[i];
            f.back_at = NEVER;
            if self.phase != Phase::Play {
                return;
            }
            f.alive = true;
            f.hp = FULL;
            f.blind = 0;
            f.blind_t = 0;
            f.blind_by = NOBODY;
            f.reload_end = NEVER;
            if rides(i) {
                f.armour = 0;
                f.helmet = false;
                f.hand = hand_of(k);
            }
        }
        if rides(i) {
            let gates = self.track().gates;
            let n = gates.len();
            let g = gates[(usize::from(self.race.gate[k]) + n - 1) % n];
            // A little to the side by its number, where a bike fits: in
            // the tunnel nearer the middle.
            let side = trig::flat(g.yaw.wrapping_add(16_384));
            let ground = self.ground();
            let off = (k as i32 * 2 - 5) * M * 7 / 10;
            let p = [off, off / 2, 0]
                .into_iter()
                .map(|o| {
                    (
                        g.at.0 + (i64::from(side.0) * i64::from(o) / i64::from(trig::ONE)) as i32,
                        g.at.1 + (i64::from(side.1) * i64::from(o) / i64::from(trig::ONE)) as i32,
                    )
                })
                .find(|&p| {
                    // (On the floor as high as the gate's, Arena 33.)
                    let z = ground.stand(p, g.z + M).z;
                    z <= g.z + M && ground.fits(p, z, crate::geo::STAND)
                })
                .unwrap_or(g.at);
            self.place_on(i, p, g.z + M, g.yaw);
            let b = self.fig[i].body(now);
            self.race.was[k] = (b.p.0, b.p.1, b.z);
            let way = line_after(self.track(), p) as u16;
            if self.fig[i].bot {
                let m = &mut self.fig[i].mind;
                m.way = way;
                m.track = (p.0, p.1, b.z);
                m.track_t = now;
                m.stuck = 0;
            }
        } else {
            self.carry(i - 1);
        }
    }

    /// Figure `i` uses its bike's item.
    pub(crate) fn race_use(&mut self, i: usize) {
        if !self.race() || !self.may_fight() || !self.fig[i].alive || self.holds_fire_at(i) {
            return;
        }
        let now = self.t;
        let k = bike_of(i);
        let it = self.race.item[k];
        if it == item::NONE {
            return;
        }
        let d = 2 * k;
        let b = self.fig[d].body(now);
        // Behind the bike: back the way it goes, or the way it faces.
        let step = self.fig[d].step();
        let back = if step != (0, 0) {
            let s = apart(step, (0, 0)).max(1);
            (
                -(i64::from(step.0) * i64::from(BEHIND) / s) as i32,
                -(i64::from(step.1) * i64::from(BEHIND) / s) as i32,
            )
        } else {
            let f = trig::flat(self.fig[d].yaw);
            (
                -(i64::from(f.0) * i64::from(BEHIND) / i64::from(trig::ONE)) as i32,
                -(i64::from(f.1) * i64::from(BEHIND) / i64::from(trig::ONE)) as i32,
            )
        };
        let ground = self.ground();
        let q = (b.p.0 + back.0, b.p.1 + back.1);
        let q = if ground.fits(q, b.z, M) { q } else { b.p };
        let floor = ground.stand(q, b.z + STEP).z;
        match it {
            item::OIL => {
                let slot = (0..OILS)
                    .find(|&o| !self.race.oil[o].lies(now))
                    .unwrap_or_else(|| (0..OILS).min_by_key(|&o| self.race.oil[o].t).unwrap_or(0));
                self.race.oil[slot] = Oil {
                    p: (q.0, q.1, floor),
                    t: now,
                    until: now + OIL_MS,
                    by: k as u8,
                };
            }
            item::MINE => {
                let slot = (0..nade::MINES)
                    .find(|&m| !self.mines[m].lies())
                    .unwrap_or_else(|| {
                        (0..nade::MINES)
                            .min_by_key(|&m| self.mines[m].armed)
                            .unwrap_or(0)
                    });
                self.mines[slot] = Landmine {
                    p: (q.0, q.1, floor),
                    by: i as u8,
                    team: k as u8,
                    armed: now + OWN_SAFE,
                    since: self.fig[i].since,
                };
                self.mine_at = self.mine_at.min(now + OWN_SAFE);
            }
            item::DRONE => self.launch_drone(i),
            item::SHIELD => {
                let f = &mut self.fig[d];
                f.armour = FULL;
                f.helmet = true;
            }
            item::NITRO => {
                self.race.boosts[k] = (self.race.boosts[k] + 2).min(MOST_BOOSTS);
            }
            item::BAG => self.pay(k, i32::from(BAG_MONEY)),
            item::JAMMER => {
                for o in 0..BIKES {
                    if o != k && self.fig[2 * o].present && self.fig[2 * o].alive {
                        self.race.slip[o] = (now, now + JAM_MS);
                        self.race.boost[o] = (0, 0);
                    }
                }
                self.race_paces();
                self.race_at = self.race_at.min(now + JAM_MS);
            }
            _ => {}
        }
        self.race.item[k] = item::NONE;
        self.happened(hap::RACE, i as u8, what::USED, it, (b.p.0, b.p.1, b.z));
    }

    /// The rider the drone of bike `k` makes for: of the bikes
    /// that ride ahead, the nearest in the race; else the first behind.
    fn drone_mark(&self, k: usize) -> u8 {
        let order = self.race_order();
        let riding = |b: &&u8| usize::from(**b) != k && self.target(2 * usize::from(**b));
        let at = order.iter().position(|&b| usize::from(b) == k).unwrap_or(0);
        let ahead = order[..at].iter().rev().find(riding);
        let mark = ahead.or_else(|| order[at..].iter().find(riding));
        mark.map_or(NOBODY, |&b| 2 * b)
    }

    /// Figure `i` sends off its bike's drone, from over its bike.
    fn launch_drone(&mut self, i: usize) {
        let now = self.t;
        let Some(n) = self.nades.iter().position(|n| n.kind == nade::FREE) else {
            return;
        };
        let k = bike_of(i);
        let d = 2 * k;
        let b = self.fig[d].body(now);
        let mark = self.drone_mark(k);
        // The first point of the line it sees; in the shortcut's lane,
        // where the line's next point is behind the tyres, none: then on
        // the way the bike faces, out of the lane (granskning 0117, fynd
        // 6: it burst at the lane's tyres, beside its own bike).
        let from = (b.p.0, b.p.1, b.z + DRONE_UP);
        let track = self.track();
        let after = line_after(track, b.p);
        let (w, to) = match line_in_sight(track, &self.ground(), from, after) {
            Some(c) => (c, track.line[c].p),
            None => {
                let f = trig::flat(self.fig[d].yaw);
                (after, (b.p.0 + f.0, b.p.1 + f.1))
            }
        };
        let s = apart(to, b.p).max(1);
        let v = (
            (i64::from(to.0 - b.p.0) * i64::from(DRONE_SPEED) / s) as i32,
            (i64::from(to.1 - b.p.1) * i64::from(DRONE_SPEED) / s) as i32,
        );
        self.nades[n] = Nade {
            kind: nade::DRONE,
            by: i as u8,
            team: k as u8,
            id: self.nade_seq,
            p: (b.p.0, b.p.1, b.z + DRONE_UP),
            v: (v.0, v.1, 0),
            step_at: now + nade::BEAT,
            fuse: now + DRONE_LIFE,
        };
        self.race.drones[n] = (mark, w as u8);
        self.nade_seq = self.nade_seq.wrapping_add(1);
    }

    /// A beat of the drone at place `n` among the grenades: on
    /// along the line, or at its mark when it sees it near, over the
    /// ground; it bursts at a wall, at its mark, or when its time is up.
    pub(crate) fn drone_step(&mut self, n: usize) {
        let now = self.t;
        let mut s = self.nades[n];
        let (mark, mut w) = self.race.drones[n];
        let ground = self.ground();
        let burst = |st: &mut State, s: &Nade| {
            st.nades[n] = Nade::NONE;
            st.race.drones[n] = (NOBODY, 0);
            let shell = Nade {
                kind: nade::SHELL,
                fuse: now,
                ..*s
            };
            st.goes_off(&shell);
        };
        if now >= s.fuse {
            burst(self, &s);
            return;
        }
        let m = usize::from(mark);
        let eye = |p: (i32, i32, i32)| (i64::from(p.0), i64::from(p.1), i64::from(p.2));
        // Its mark, when it stands, is near and in sight: straight at it.
        let at_mark = (m < SLOTS && self.fig[m].present && self.fig[m].alive).then(|| {
            let b = self.fig[m].body(now);
            (b.p.0, b.p.1, b.z + DRONE_UP)
        });
        let sees = at_mark.filter(|t| {
            apart((t.0, t.1), (s.p.0, s.p.1)) <= i64::from(DRONE_SEES)
                && shot::clear(&ground, eye(s.p), eye(*t))
        });
        let to = match sees {
            Some(t) => (t.0, t.1),
            None => {
                let line = self.track().line;
                if apart(line[usize::from(w)].p, (s.p.0, s.p.1)) < i64::from(5 * M) {
                    w = ((usize::from(w) + 1) % line.len()) as u8;
                }
                // The first of the line's next points it sees, or straight
                // on until it sees one.
                match line_in_sight(self.track(), &ground, s.p, usize::from(w)) {
                    Some(c) => {
                        w = c as u8;
                        line[c].p
                    }
                    None => (s.p.0 + s.v.0, s.p.1 + s.v.1),
                }
            }
        };
        let far = apart(to, (s.p.0, s.p.1)).max(1);
        s.v = (
            (i64::from(to.0 - s.p.0) * i64::from(DRONE_SPEED) / far) as i32,
            (i64::from(to.1 - s.p.1) * i64::from(DRONE_SPEED) / far) as i32,
            0,
        );
        let q = (
            s.p.0 + s.v.0 * nade::BEAT as i32,
            s.p.1 + s.v.1 * nade::BEAT as i32,
        );
        let floor = ground.stand(q, s.p.2 - DRONE_UP + STEP).z;
        let next = (q.0, q.1, floor + DRONE_UP);
        if !ground.fits(q, floor, M / 2) || !shot::clear(&ground, eye(s.p), eye(next)) {
            burst(self, &s);
            return;
        }
        s.p = next;
        // At a bike of another: it bursts there.
        let hits = (0..BIKES).any(|o| {
            let r = 2 * o;
            o != usize::from(s.team) && self.target(r) && {
                let b = self.fig[r].body(now);
                apart(b.p, q) <= i64::from(DRONE_NEAR) && (b.z + DRONE_UP - next.2).abs() <= M
            }
        });
        if hits {
            burst(self, &s);
            return;
        }
        s.step_at = now + nade::BEAT;
        self.nades[n] = s;
        self.race.drones[n] = (mark, w);
    }

    /// Whether figure `i` may buy now: a passenger that rides, before the
    /// race and in it.
    pub(crate) fn race_may_buy(&self, i: usize) -> bool {
        !rides(i) && self.fig[i].alive && matches!(self.phase, Phase::Freeze | Phase::Play)
    }

    /// What `item` costs figure `i` in a race, or `None` when it cannot
    /// have it: a passenger's, of what it and its bike do not have.
    pub(crate) fn race_price(&self, i: usize, it: u8) -> Option<u16> {
        if rides(i) {
            return None;
        }
        let f = &self.fig[i];
        let k = bike_of(i);
        let free = self.race.item[k] == item::NONE;
        let rider = &self.fig[2 * k];
        let has = match it {
            weapons::HEAVY_PISTOL => f.secondary == it,
            gear::VEST_HELMET => rider.armour >= FULL && rider.helmet,
            gear::NADE..=gear::LAST_NADE => f.nades[usize::from(it - gear::NADE)] > 0,
            shop::NITRO => self.race.boosts[k] >= MOST_BOOSTS,
            shop::OIL | shop::MINE | shop::DRONE => !free,
            _ => f.primary == it,
        };
        price_of(it).filter(|_| !has)
    }

    /// Figure `i` buys `it` in a race: a weapon in its hand, a grenade,
    /// the vest and helmet on its rider, a boost or the bike's item.
    pub(crate) fn race_buy(&mut self, i: usize, it: u8) {
        if !self.race_may_buy(i) {
            return;
        }
        let Some(price) = self.race_price(i, it) else {
            return;
        };
        let k = bike_of(i);
        if self.purse(k) < price {
            return;
        }
        self.pay(k, -i32::from(price));
        match it {
            gear::VEST_HELMET => {
                let r = &mut self.fig[2 * k];
                r.armour = FULL;
                r.helmet = true;
            }
            gear::NADE..=gear::LAST_NADE => {
                let n = usize::from(it - gear::NADE);
                self.fig[i].nades[n] = 1;
            }
            shop::NITRO => self.race.boosts[k] = (self.race.boosts[k] + 1).min(MOST_BOOSTS),
            shop::OIL => self.race.item[k] = item::OIL,
            shop::MINE => self.race.item[k] = item::MINE,
            shop::DRONE => self.race.item[k] = item::DRONE,
            _ => self.give(i, it),
        }
    }

    /// The place a person who comes into a race takes, as it asked: `seat`
    /// 1 a rider's, 2 a passenger's, 0 either. A place a bot has, or none
    /// has; one whose other is a person first, so that two people ride
    /// together before either rides with a bot (the owner, 17 December:
    /// people fill the bikes together first, whatever seat they asked
    /// for, and they change seats each lap anyway); then a seat as asked,
    /// then a rider's before a passenger's.
    pub(crate) fn race_place_for(&self, seat: u8) -> Option<usize> {
        (0..SLOTS)
            .filter(|&i| !self.fig[i].present || self.fig[i].bot)
            .max_by_key(|&i| {
                let mate = &self.fig[i ^ 1];
                let asked = match seat {
                    1 => rides(i),
                    2 => !rides(i),
                    _ => true,
                };
                (
                    mate.present && !mate.bot,
                    asked,
                    seat != 0 || rides(i),
                    core::cmp::Reverse(i),
                )
            })
    }

    /// A person takes place `i` of a race, where a bot was: what the bot
    /// had (its bike, its place in the race) goes on as the person's.
    pub(crate) fn race_take_place(&mut self, i: usize, name: &[u8]) {
        let mut clean = [0u8; crate::NAME];
        let n = crate::wire::clean_name(name, &mut clean);
        self.joins = self.joins.wrapping_add(1);
        let since = self.joins;
        let now = self.t;
        let f = &mut self.fig[i];
        f.bot = false;
        f.name = clean;
        f.name_len = n as u8;
        f.since = since;
        f.kills = 0;
        f.deaths = 0;
        f.assists = 0;
        f.dmg_match = 0;
        f.nade_match = 0;
        f.mvps = 0;
        f.ack = 0;
        f.trigger = false;
        f.sprint = false;
        f.settled = now;
        f.mind = crate::Mind::EMPTY;
        for k in 0..SLOTS {
            self.harm[i][k] = 0;
            self.harm[k][i] = 0;
        }
    }

    /// The person at `i` leaves a race: a bot rides on in its place.
    pub(crate) fn race_leave(&mut self, i: usize) {
        let now = self.t;
        let track = self.track();
        let name = crate::bot::name(i);
        let mut clean = [0u8; crate::NAME];
        let n = crate::wire::clean_name(name, &mut clean);
        let f = &mut self.fig[i];
        f.bot = true;
        f.name = clean;
        f.name_len = n as u8;
        f.trigger = false;
        f.sprint = false;
        f.mind = crate::Mind::EMPTY;
        f.mind.think_at = now + 100;
        f.mind.skill = 1;
        if f.alive {
            let p = f.pos(now);
            f.mind.way = line_after(track, p) as u16;
            f.mind.track = (p.0, p.1, f.b.z);
            f.mind.track_t = now;
        }
    }
}
