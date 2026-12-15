//! Granskning 0101 (Arena 24, grenen cykeln): a bike ridden into someone
//! and a bike left rolling, tried by someone who did not write them. A
//! test that is red on the branch as reviewed is ignored and names its
//! finding (docs/reviews/0101-cykeln.md); the others held on it.

use crate::drops::{self, Drop, DROPS};
use crate::geo::{self, Want, M, P, STAND};
use crate::maps::MAPS;
use crate::nade::{Nade, BEAT, BIKE_ROLL, NADES};
use crate::ride::{RAM_MOST, ROLL_MOST};
use crate::weapons::{self, gear};
use crate::{hap, maps, mode, Input, Phase, Setup, State, FREEZE, FULL, HAPS, SLOTS};
use std::vec::Vec;

const EAST: u8 = 64;
const WEST: u8 = 192;
const NORTH: u8 = 0;
const SOUTH: u8 = 128;

fn map_of(name: &str) -> u8 {
    MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

/// A room of `game` on `map` with four people and no bots, the play on,
/// everyone at full health without a vest: their places.
fn room(map: &str, game: u8, seed: u64) -> (State, [usize; 4]) {
    let mut s = State::new();
    s.open(seed);
    let setup = Setup {
        mode: game,
        map: map_of(map),
        bots: 1,
        fill: false,
        takeover: false,
    };
    let a = s.join_with(b"Prov", Some(setup)).unwrap();
    let mut who = [a, 0, 0, 0];
    for (k, name) in [b"Bo", b"Cy", b"Di"].iter().enumerate() {
        who[k + 1] = s.join(*name).unwrap();
    }
    s.advance(s.t + FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    for f in s.fig.iter_mut() {
        f.hp = FULL;
        f.armour = 0;
        f.helmet = false;
    }
    (s, who)
}

fn dist(a: P, b: P) -> i64 {
    let (dx, dy) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    geo::isqrt(dx * dx + dy * dy)
}

/// A place on the floor (at height 0) from which a bike goes the way
/// `dir` for `ms` at its full speed with nothing in its way, and as far
/// with `side` to either side.
fn open_ride(s: &State, dir: u8, ms: i64, side: i32) -> P {
    let g = s.ground();
    let w = Want {
        d: [crate::step_of(dir, weapons::BIKE_SPEED); 2],
        duck: false,
    };
    let want = i64::from(weapons::BIKE_SPEED) * ms;
    let map = &MAPS[usize::from(s.map)];
    let across = crate::step_of(dir.wrapping_add(64), side);
    let mut y = -map.hy + 3 * M;
    while y < map.hy - 3 * M {
        let mut x = -map.hx + 3 * M;
        while x < map.hx - 3 * M {
            let ok = [(0, 0), across, (-across.0, -across.1)].iter().all(|o| {
                let p = (x + o.0, y + o.1);
                let b = g.stand(p, 0);
                if b.z != 0 || !g.fits(p, 0, STAND) {
                    return false;
                }
                let e = g.walk(b, &w, ms);
                !e.air && e.z == 0 && dist(b.p, e.p) >= want * 99 / 100
            });
            if ok {
                return (x, y);
            }
            x += M;
        }
        y += M;
    }
    panic!("no open ride");
}

fn go(s: &mut State, i: usize, seq: u16, dir: u8, moving: bool, walking: bool) {
    let t = s.t;
    s.input(
        i,
        Input::Move {
            seq,
            t,
            dir,
            moving,
            walking,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
}

/// Figure `i` on a bike of paint `paint`, by hand (no bike of the map).
fn on_bike(s: &mut State, i: usize, paint: u8) {
    s.fig[i].hand = weapons::BIKE_HAND + paint;
    s.rewalk_for_tests(i);
}

/// `p` moved `along` the way `dir` and `aside` a quarter turn on from it.
fn off(p: P, dir: u8, along: i32, aside: i32) -> P {
    let a = crate::step_of(dir, along);
    let b = crate::step_of(dir.wrapping_add(64), aside);
    (p.0 + a.0 + b.0, p.1 + a.1 + b.1)
}

fn rolling(s: &State) -> Vec<Nade> {
    s.nades
        .iter()
        .filter(|n| n.kind == BIKE_ROLL)
        .copied()
        .collect()
}

fn bikes(s: &State) -> Vec<Drop> {
    s.drops
        .iter()
        .filter(|d| d.lies() && d.weapon == gear::BIKE)
        .copied()
        .collect()
}

/// The bikes of the room, lying, ridden or rolling: their paints in
/// order (as `review_0088::tally`).
fn paints(s: &State) -> Vec<u8> {
    let mut p: Vec<u8> = bikes(s).iter().map(|d| d.spare).collect();
    for f in s.fig.iter().filter(|f| f.present && f.riding()) {
        p.push(f.hand - weapons::BIKE_HAND);
    }
    for n in rolling(s) {
        p.push(crate::ride::paint_of(&n));
    }
    p.sort_unstable();
    p
}

/// What came of a meeting on Kanalen (where everyone is on their own):
/// the first rides east at full speed; the third stands `along` east of
/// it and `aside` (south), and goes `their` way when given, on a bike when
/// `rides`. Whether their boxes met (within a centimetre or two), whether
/// the third rode through the first, and both healths after 1.5 s.
struct Met {
    met: bool,
    through: bool,
    rider: u8,
    other: u8,
}

fn meet(along: i32, aside: i32, their: Option<u8>, rides: bool) -> Met {
    let (mut s, who) = room("Kanalen", mode::LAST, 7);
    let start = open_ride(&s, EAST, 2_000, 3 * M);
    for (k, &j) in who.iter().enumerate().skip(1) {
        s.place_on(j, off(start, EAST, 0, -5 * M - 2 * M * k as i32), 0, 0);
    }
    s.place_on(who[0], start, 0, u16::from(EAST) << 8);
    on_bike(&mut s, who[0], 1);
    s.place_on(who[2], off(start, EAST, along, aside), 0, 0);
    if rides {
        on_bike(&mut s, who[2], 2);
    }
    go(&mut s, who[0], 1, EAST, true, false);
    if let Some(d) = their {
        go(&mut s, who[2], 1, d, true, false);
    }
    let t0 = s.t;
    let mut closest = i64::MAX;
    let touch = i64::from(geo::FIGURE + crate::BLOCK_HALF);
    for t in (t0 + 2..=t0 + 1_500).step_by(2) {
        s.advance(t);
        let (a, b) = (s.fig[who[0]].pos(t), s.fig[who[2]].pos(t));
        let cheb = i64::from((a.0 - b.0).abs()).max(i64::from((a.1 - b.1).abs()));
        closest = closest.min(cheb);
    }
    let (a, b) = (s.fig[who[0]].pos(s.t), s.fig[who[2]].pos(s.t));
    Met {
        met: closest <= touch + 1_024,
        through: their == Some(WEST) && a.0 > b.0,
        rider: s.fig[who[0]].hp,
        other: s.fig[who[2]].hp,
    }
}

/// Fynd 2 (a). One who runs at a rider coming at full speed meets it
/// head on and stops it: the rider ran into it, and it should lose some
/// health. On the branch it does in 11 of these 30 meetings: the rider is
/// stopped by the box of where the other will be in the next 100 ms
/// (`sweep`) and stands when they touch, and its course is taken afresh
/// only when they already touch, so the last ms before its run ends is
/// never looked at.
#[test]
#[ignore = "fynd 2: one who runs at a rider is mostly not harmed"]
fn review_0101_one_who_runs_at_a_rider_is_harmed() {
    let (mut met, mut harmed) = (0, 0);
    for k in 0..30 {
        let m = meet(6 * M + k * M / 10, 0, Some(WEST), false);
        met += u32::from(m.met);
        harmed += u32::from(m.other < FULL);
    }
    assert_eq!(met, 30);
    assert_eq!(harmed, 30, "harmed in {harmed} of 30 meetings");
}

/// Fynd 2 (b). Two riders come at each other at full speed: they should
/// stop where they meet, as anyone in the way does, and each has run
/// into the other. On the branch they ride through each other in all 30:
/// the room plans who could come into whose way as if nobody went faster
/// than `FASTEST` (400 a ms), and a bike goes 512 (so since Arena 19).
/// Whether either is harmed is left to where the 100 ms beat finds them:
/// here one or both in 22 of 30, both in 8.
#[test]
#[ignore = "fynd 2: two riders head on ride through each other"]
fn review_0101_two_riders_head_on_stop_and_both_are_harmed() {
    let (mut through, mut both) = (0, 0);
    for k in 0..30 {
        let m = meet(8 * M + k * M / 10, 0, Some(WEST), true);
        through += u32::from(m.through);
        both += u32::from(m.rider < FULL && m.other < FULL);
    }
    assert_eq!(through, 0, "rode through each other in {through} of 30");
    assert_eq!(both, 30, "both harmed in {both} of 30");
}

/// Fynd 2 (c). One standing whose middle is half a metre or a little
/// more off the rider's line stops the bike dead, as one in its middle
/// does; but it is harmed only within `RAM_WIDE`, 0.5 m, of the line,
/// and the two bodies stop each other out to 0.65 m.
#[test]
#[ignore = "fynd 2: run into off its middle, the bike stops and harms nobody"]
fn review_0101_one_that_stops_the_bike_off_its_middle_is_harmed() {
    for aside in [
        0,
        M / 4,
        50 * M / 100,
        55 * M / 100,
        60 * M / 100,
        64 * M / 100,
    ] {
        let m = meet(3 * M, aside, None, false);
        assert!(m.met, "{} cm off: met", aside * 100 / M);
        assert_eq!(
            m.other,
            FULL - RAM_MOST,
            "{} cm off the rider's line: stopped, and harmed?",
            aside * 100 / M
        );
    }
}

/// What the branch promises not to do, held: a rider passing close by
/// at full speed (its line 0.7 m off another's middle, out of its way)
/// harms nobody and is not stopped; one pushing on against another it
/// stands against, at full speed, harms nobody; and one coming up behind
/// another who runs the same way harms nobody (they close at under
/// `RAM_FAST`).
#[test]
fn review_0101_no_harm_passing_by_pushing_or_following() {
    // Passing by.
    let (mut s, who) = room("Kanalen", mode::LAST, 7);
    let start = open_ride(&s, EAST, 2_000, 3 * M);
    for (k, &j) in who.iter().enumerate().skip(1) {
        s.place_on(j, off(start, EAST, 0, -5 * M - 2 * M * k as i32), 0, 0);
    }
    s.place_on(who[0], start, 0, 16_384);
    on_bike(&mut s, who[0], 1);
    s.place_on(who[2], off(start, EAST, 4 * M, 70 * M / 100), 0, 0);
    go(&mut s, who[0], 1, EAST, true, false);
    let t0 = s.t;
    s.advance(t0 + 1_500);
    assert_eq!(s.fig[who[2]].hp, FULL);
    assert!(dist(start, s.fig[who[0]].pos(s.t)) > 11 * i64::from(M));

    // Up to it slowly, then on at full speed against it.
    let (mut s, who) = room("Kanalen", mode::LAST, 7);
    for (k, &j) in who.iter().enumerate().skip(1) {
        s.place_on(j, off(start, EAST, 0, -5 * M - 2 * M * k as i32), 0, 0);
    }
    s.place_on(who[0], start, 0, 16_384);
    on_bike(&mut s, who[0], 1);
    s.place_on(who[2], off(start, EAST, 2 * M, 0), 0, 0);
    go(&mut s, who[0], 1, EAST, true, true);
    let t0 = s.t;
    s.advance(t0 + 1_500);
    assert_eq!(s.fig[who[0]].step(), (0, 0), "against it");
    go(&mut s, who[0], 2, EAST, true, false);
    s.advance(t0 + 3_000);
    assert_eq!(s.fig[who[2]].hp, FULL, "pushing harms nobody");

    // Behind one who runs the same way.
    for along in [2 * M, 3 * M] {
        let m = meet(along, 0, Some(EAST), false);
        assert_eq!((m.rider, m.other), (FULL, FULL));
    }
}

/// Up Staden's two ramps to the height, and down them, into one standing
/// on them or at their feet: run into, harmed, every time.
#[test]
fn review_0101_rams_up_and_down_staden_s_ramps() {
    for x in [52 * M, -55 * M] {
        for (from, dir, at) in [
            (0, NORTH, 8),
            (0, NORTH, 10),
            (0, NORTH, 13),
            (0, NORTH, 17),
            (19, SOUTH, 2),
            (19, SOUTH, 10),
        ] {
            let (mut s, who) = room("Staden", mode::LAST, 7);
            for (k, &j) in who.iter().enumerate().skip(1) {
                s.place_on(j, (x - 6 * M * k as i32, -3 * M), 0, 0);
            }
            s.place_on(who[0], (x, from * M), 4 * M, u16::from(dir) << 8);
            on_bike(&mut s, who[0], 1);
            s.place_on(who[2], (x, at * M), 4 * M, 0);
            go(&mut s, who[0], 1, dir, true, false);
            let t0 = s.t;
            s.advance(t0 + 3_000);
            assert_eq!(
                s.fig[who[2]].hp,
                FULL - RAM_MOST,
                "ramp at {} m, from {from} to one at {at}",
                x / M
            );
        }
    }
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

/// The way (256 to the turn) from `a` to `b`.
fn way(a: P, b: P) -> u8 {
    let yaw = crate::trig::yaw_of(i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    ((u32::from(yaw) + 128) >> 8) as u8
}

/// Four on Staden, seed `seed`: two on the map's bikes ride at the
/// others, turn, now and then get off at speed and on again; the others
/// walk into their way and about; all at 45 health, so that bikes put
/// some out. Every 37 ms the room taken a tick at a time and the room
/// taken from event to event are the same, and the town has its eight
/// bikes. What happened: rams, rolls, outs by bike.
fn same_with_riders(seed: u64, ms: i64) -> (u32, u32, u32) {
    let (mut slow, who) = room("Staden", mode::LAST, seed);
    let start = open_ride(&slow, EAST, 1_500, 3 * M);
    let laid = paints(&slow);
    let mut dice = Dice(seed);
    for (k, &i) in who.iter().enumerate() {
        let p = off(
            start,
            EAST,
            (k as i32 % 2) * 6 * M,
            (k as i32 / 2) * 2 * M - M,
        );
        slow.place_on(i, p, 0, 0);
        slow.fig[i].hp = 45;
    }
    let mut seq = [0u16; 4];
    for k in 0..2 {
        let d = bikes(&slow)[k];
        slow.place_on(who[k], (d.p.0, d.p.1), d.p.2, 0);
        seq[k] += 1;
        slow.input(
            who[k],
            Input::Pick {
                seq: seq[k],
                id: d.id,
            },
        );
        assert!(slow.fig[who[k]].riding());
        slow.place_on(who[k], off(start, EAST, 0, k as i32 * 2 * M - M), 0, 16_384);
    }
    let mut fast = slow.clone();
    let t0 = slow.t;
    let mut t = t0;
    let (mut rams, mut rolls, mut outs) = (0u32, 0u32, 0u32);
    let mut seen_roll = [0u16; 2];
    let mut haps = slow.hap_seq;
    while t < t0 + ms {
        t += 37;
        for k in 0..4 {
            if dice.below(4) != 0 {
                continue;
            }
            let i = who[k];
            let f = fast.fig[i];
            if !f.alive {
                continue;
            }
            let p = f.pos(t - 37);
            let target = who[(k + 2 + dice.below(2) as usize) % 4];
            let q = fast.fig[target].pos(t - 37);
            seq[k] = seq[k].wrapping_add(1);
            let input = if f.riding() && dice.below(12) == 0 {
                Input::Drop { seq: seq[k] }
            } else if !f.riding() && k < 2 && dice.below(3) == 0 {
                // On again, when a bike lies within reach.
                let z = f.body(t - 37).z;
                match fast
                    .drops
                    .iter()
                    .find(|d| d.lies() && d.weapon == gear::BIKE && drops::within(p, z, d))
                {
                    Some(d) => Input::Pick {
                        seq: seq[k],
                        id: d.id,
                    },
                    None => continue,
                }
            } else {
                let dir = if dice.below(3) == 0 {
                    dice.below(256) as u8
                } else if k >= 2 {
                    // Across a rider's way.
                    way(p, q).wrapping_add(if dice.below(2) == 0 { 40 } else { 216 })
                } else {
                    way(p, q)
                };
                Input::Move {
                    seq: seq[k],
                    t: t - 37 - dice.below(60) as i64,
                    dir,
                    moving: dice.below(6) != 0,
                    walking: dice.below(8) == 0,
                    duck: false,
                    jump: dice.below(20) == 0,
                    sprint: false,
                    slide: false,
                }
            };
            for s in [&mut slow, &mut fast] {
                s.input(i, input);
            }
        }
        slow.advance_by_ticks(t);
        fast.advance(t);
        assert_eq!(slow, fast, "seed {seed} at {}", t - t0);
        assert_eq!(paints(&fast), laid, "seed {seed} at {}", t - t0);
        for n in rolling(&fast) {
            if !seen_roll.contains(&n.id) {
                seen_roll = [seen_roll[1], n.id];
                rolls += 1;
            }
        }
        while haps != fast.hap_seq {
            let h = fast.haps[haps as usize % HAPS];
            haps = haps.wrapping_add(1);
            let a = usize::from(h.a);
            if h.kind == hap::HIT && a < SLOTS && fast.fig[a].riding() {
                rams += 1;
            }
            if h.kind == hap::OUT && h.c == weapons::BIKE {
                outs += 1;
            }
        }
    }
    (rams, rolls, outs)
}

/// The engine without ticks holds with bikes: riders running into
/// people, people walking into their way, riders turning, bikes left
/// rolling, and people put out by both; six rooms of 12 s each.
#[test]
fn review_0101_advance_is_the_definition_with_riders_on_staden() {
    let (mut rams, mut rolls, mut outs) = (0, 0, 0);
    for seed in 1..=6 {
        let r = same_with_riders(seed, 12_000);
        rams += r.0;
        rolls += r.1;
        outs += r.2;
    }
    assert!(rams >= 10, "{rams} rams");
    assert!(rolls >= 3, "{rolls} rolls");
    assert!(outs >= 3, "{outs} put out by a bike");
}

/// Where a bike left at full speed at `p` (feet at `z`) going `dir`
/// lies with nobody about, and the most it fell in one beat.
fn roll_alone(s: &mut State, p: P, z: i32, dir: u8) -> (Drop, i32) {
    s.drops = [Drop::NONE; DROPS];
    let v = crate::step_of(dir, weapons::BIKE_SPEED);
    s.nades[0] = Nade {
        kind: BIKE_ROLL,
        by: 0,
        team: 0,
        id: 1,
        p: (p.0, p.1, z),
        v: (v.0, v.1, 1),
        step_at: s.t + BEAT,
        fuse: i64::MAX,
    };
    let mut fell = 0;
    for _ in 0..1_000 {
        let before = s.nades[0].p.2;
        s.t = s.nades[0].step_at;
        s.roll(0);
        if s.nades[0].kind != BIKE_ROLL {
            let d = *s.drops.iter().find(|d| d.lies()).unwrap();
            return (d, fell.max(before - d.p.2));
        }
        fell = fell.max(before - s.nades[0].p.2);
    }
    panic!("it never stopped");
}

/// A bike left at full speed anywhere on Staden a figure stands (every
/// 3 m, on the ground, the first floors and the height, eight ways)
/// lies on the map, where a bike has room, and where a figure can come
/// within reach of it. 15 152 rolls; 1 524 of them fall more than a step
/// in one beat of 20 ms, at most six metres (fynd 4).
#[test]
fn review_0101_a_rolling_bike_lies_where_it_can_be_taken() {
    let (mut s, _) = room("Staden", mode::LAST, 7);
    for f in s.fig.iter_mut() {
        f.alive = false;
    }
    let g = s.ground();
    let half = 60 * M;
    let (mut n, mut fell_far, mut most) = (0, 0, 0);
    let mut x = -half + M;
    while x < half {
        let mut y = -half + M;
        while y < half {
            for high in [0, 4 * M, 7 * M] {
                let b = g.stand((x, y), high);
                if b.z < high - 2 * M || !g.fits((x, y), b.z, STAND) {
                    continue;
                }
                for dir in (0..8).map(|k| k * 32u8) {
                    let (d, fell) = roll_alone(&mut s, (x, y), b.z, dir);
                    n += 1;
                    fell_far += u32::from(fell > geo::STEP);
                    most = most.max(fell);
                    let at = (d.p.0, d.p.1);
                    assert!(
                        g.fits(at, d.p.2, 9 * M / 10),
                        "from {:?} way {dir}: lies in something at {:?}",
                        (x, y, b.z),
                        d.p
                    );
                    // Somewhere about it a figure stands with it in reach.
                    let reach = g.fits(at, d.p.2, STAND)
                        || (0..16).any(|k| {
                            (1..=4).any(|r| {
                                let q = off(at, k * 16, r * drops::REACH / 5, 0);
                                let f = g.stand(q, d.p.2 + M);
                                g.fits(q, f.z, STAND) && drops::within(q, f.z, &d)
                            })
                        });
                    assert!(
                        reach,
                        "from {:?} way {dir}: out of reach at {:?}",
                        (x, y, b.z),
                        d.p
                    );
                }
            }
            y += 3 * M;
        }
        x += 3 * M;
    }
    assert_eq!(n, 15_152);
    assert_eq!((fell_far, most), (1_524, 6 * M));
}

/// No bike is lost or made: left at speed with the room's twelve
/// grenade places taken, it stands at the rider's feet as before; put
/// out at speed, the rider's bike rolls on; a game that ends while one
/// rolls begins with the eight where the map has them.
#[test]
fn review_0101_no_bike_is_lost_when_grenades_are_full_or_the_game_ends() {
    let (mut s, who) = room("Staden", mode::LAST, 3);
    let laid = paints(&s);
    let start = open_ride(&s, EAST, 1_500, 3 * M);
    for (k, &j) in who.iter().enumerate().skip(1) {
        s.place_on(j, off(start, EAST, 0, -5 * M - 2 * M * k as i32), 0, 0);
    }
    let d = bikes(&s)[0];
    s.place_on(who[0], (d.p.0, d.p.1), d.p.2, 0);
    s.input(who[0], Input::Pick { seq: 1, id: d.id });
    s.place_on(who[0], start, 0, 16_384);
    go(&mut s, who[0], 2, EAST, true, false);
    s.advance(s.t + 300);
    // The twelve places taken by smoke far off.
    let keep = s.nades;
    for k in 0..NADES {
        s.nades[k] = Nade {
            kind: crate::nade::SMOKE,
            by: who[1] as u8,
            team: 0,
            id: 900 + k as u16,
            p: (0, 0, 40 * M),
            v: (0, 0, 0),
            step_at: s.t + 10_000,
            fuse: s.t + 10_000,
        };
    }
    let at = s.fig[who[0]].pos(s.t);
    s.input(who[0], Input::Drop { seq: 3 });
    assert!(!s.fig[who[0]].riding());
    assert!(bikes(&s).iter().any(|b| dist((b.p.0, b.p.1), at) < 1_000));
    assert_eq!(paints(&s), laid);
    s.nades = keep;

    // Put out at speed: it rolls on.
    let d = *bikes(&s)
        .iter()
        .min_by_key(|b| dist((b.p.0, b.p.1), at))
        .unwrap();
    s.place_on(who[0], (d.p.0, d.p.1), d.p.2, 0);
    s.input(who[0], Input::Pick { seq: 4, id: d.id });
    assert!(s.fig[who[0]].riding());
    s.place_on(who[0], start, 0, 16_384);
    go(&mut s, who[0], 5, EAST, true, false);
    s.advance(s.t + 300);
    s.put_out(who[0], who[1], weapons::KNIFE, 0);
    assert_eq!(rolling(&s).len(), 1);
    assert_eq!(paints(&s), laid);

    // The game ends while it rolls.
    s.advance(s.t + 40);
    assert_eq!(rolling(&s).len(), 1);
    s.start_round();
    assert!(rolling(&s).is_empty());
    let lying = bikes(&s);
    assert_eq!(lying.len(), 8);
    for (b, &(x, y, _, yaw)) in lying.iter().zip(maps::get(map_of("Staden")).bikes) {
        assert_eq!((b.p.0, b.p.1, b.mag), (x, y, yaw));
    }
}

/// [`State::advance`], counting the ticks it runs and those it would not
/// run without the riders' beat (`ride_at`).
fn advance_counting(s: &mut State, now: i64) -> (u32, u32) {
    let (mut all, mut ride) = (0, 0);
    while s.t < now {
        let next = s.next_event();
        if next > now {
            s.t = now;
            break;
        }
        let at = s.ride_at;
        s.ride_at = i64::MAX;
        let without = s.next_event();
        s.ride_at = at;
        all += 1;
        ride += u32::from(without > next);
        s.t = next - 1;
        s.tick();
    }
    (all, ride)
}

/// Four on Staden for a minute, the first still on a bike or on foot:
/// the ticks the room runs, and those for the riders' beat.
fn still_minute(riding: bool) -> (u32, u32) {
    let (mut s, who) = room("Staden", mode::LAST, 5);
    let start = open_ride(&s, EAST, 1_500, 3 * M);
    for (k, &j) in who.iter().enumerate().skip(1) {
        s.place_on(j, off(start, EAST, 0, -10 * M * k as i32), 0, 0);
    }
    if riding {
        let d = bikes(&s)[0];
        s.place_on(who[0], (d.p.0, d.p.1), d.p.2, 0);
        s.input(who[0], Input::Pick { seq: 1, id: d.id });
        assert!(s.fig[who[0]].riding());
    }
    s.place_on(who[0], start, 0, 16_384);
    let t0 = s.t;
    let r = advance_counting(&mut s, t0 + 60_000);
    assert!(s.fig[who[0]].alive);
    r
}

/// Fynd 3. The riders are looked at every 100 ms while anyone sits on a
/// bike, though only one going at `RAM_FAST` or more can harm anyone: a
/// rider standing still makes the room run 600 ticks a minute where one
/// on foot makes it run 60 (the ring's beat).
#[test]
#[ignore = "fynd 3: a rider standing still costs the room ten times the ticks"]
fn review_0101_a_rider_standing_still_costs_the_room_no_more_than_one_on_foot() {
    let (foot, _) = still_minute(false);
    let (bike, beat) = still_minute(true);
    assert_eq!(foot, 60);
    assert!(
        bike <= foot + 10,
        "{bike} ticks a minute on a bike, {beat} of them the riders' beat, against {foot} on foot"
    );
}

/// Fynd 5. A bike left rolling by one who then leaves, and run into
/// someone by it, is nobody's (as a mine of one who left is since
/// granskning 0100, fynd 7): not the newcomer's who has the place now.
#[test]
#[ignore = "fynd 5: the newcomer in a leaver's place gets its rolling bike's hit"]
fn review_0101_a_rolling_bike_of_one_who_left_is_not_the_newcomer_s() {
    let (mut s, who) = room("Kanalen", mode::LAST, 7);
    let start = open_ride(&s, EAST, 2_000, 3 * M);
    for (k, &j) in who.iter().enumerate().skip(1) {
        s.place_on(j, off(start, EAST, 0, -5 * M - 2 * M * k as i32), 0, 0);
    }
    s.place_on(who[0], start, 0, 16_384);
    on_bike(&mut s, who[0], 1);
    s.place_on(who[2], off(start, EAST, 5 * M, 0), 0, 0);
    go(&mut s, who[0], 1, EAST, true, false);
    s.advance(s.t + 250);
    s.input(who[0], Input::Drop { seq: 2 });
    assert_eq!(rolling(&s).len(), 1);
    s.leave(who[0]);
    let new = s.join(b"Ny").unwrap();
    assert_eq!(new, who[0], "the newcomer has the place");
    let haps = s.hap_seq;
    s.advance(s.t + 2_000);
    assert!(rolling(&s).is_empty());
    let hits: Vec<_> = (haps..s.hap_seq)
        .map(|k| s.haps[k as usize % HAPS])
        .filter(|h| h.kind == hap::HIT && usize::from(h.b) == who[2])
        .collect();
    assert_eq!(hits.len(), 1, "the bike ran into it");
    assert!(hits[0].c > ROLL_MOST / 2);
    assert_ne!(usize::from(hits[0].a), new, "the newcomer's hit");
}
