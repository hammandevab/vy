//! Arena 33: Lavinen, the race's second track (`lavinen`, `race::Track`):
//! skis and sleds, the climb, the crest, the bridge of ice, the gorge,
//! the serpentines, the tunnel and the mine's passage.

use std::vec::Vec;

use crate::geo::{Body, Ground, M, P, STAND};
use crate::lavinen::{BOXES, COINS, CUT, CUT_AT, GATES, GRID, JOIN_CUT, LINE, PADS, PITS, TOLL};
use crate::maps::{look, Map, MAPS};
use crate::race::{self, item, BIKES, DOWNHILL, LAPS, UPHILL};
use crate::{hap, mode, shot, trig, weapons, wire, Input, Phase, Setup, State, FREEZE, NOBODY};

const NEVER: i64 = i64::MAX;

fn lavinen() -> u8 {
    MAPS.iter().position(|m| m.name == "Lavinen").unwrap() as u8
}

fn map() -> &'static Map {
    &MAPS[usize::from(lavinen())]
}

fn setup(bots: u8) -> Setup {
    Setup {
        mode: mode::RACE,
        map: lavinen(),
        bots,
        fill: true,
        takeover: false,
    }
}

/// A room racing on map `map`, a person in it in the seat asked for; at
/// the start of the race's play.
fn racing_on(map: u8, seed: u64, seat: u8, bots: u8) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    let i = s
        .join_seat(b"Spelare", Some(Setup { map, ..setup(bots) }), false, seat)
        .unwrap();
    s.advance(FREEZE + race::HOLD_FIRE + 1);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.map, map);
    (s, i)
}

/// The same on Lavinen.
fn racing(seed: u64, seat: u8, bots: u8) -> (State, usize) {
    racing_on(lavinen(), seed, seat, bots)
}

/// What has happened in the room since `from`.
fn haps_since(s: &State, from: u32) -> Vec<crate::Hap> {
    let n = (s.hap_seq.wrapping_sub(from) as usize).min(crate::HAPS);
    (0..n)
        .map(|k| s.haps[(s.hap_seq as usize - n + k) % crate::HAPS])
        .collect()
}

/// The bots do nothing more.
fn calm(s: &mut State) {
    for f in s.fig.iter_mut() {
        if f.bot {
            f.mind.think_at = NEVER;
            f.trigger = false;
            f.moving = false;
        }
    }
}

fn m(v: i32) -> f64 {
    f64::from(v) / f64::from(M)
}

fn apart(a: P, b: P) -> f64 {
    m(a.0 - b.0).hypot(m(a.1 - b.1))
}

fn show(p: P, z: i32) -> std::string::String {
    std::format!("({:.1}, {:.1}, {:.2})", m(p.0), m(p.1), m(z))
}

/// A person's move for figure `i` towards `q`, with what it presses.
fn toward(s: &State, i: usize, q: P, seq: u16, jump: bool) -> (Input, u16) {
    let p = s.fig[i].pos(s.t);
    let yaw = trig::yaw_of(i64::from(q.0 - p.0), i64::from(q.1 - p.1));
    let dir = (yaw.wrapping_add(128) >> 8) as u8;
    (
        Input::Move {
            seq,
            t: s.t,
            dir,
            moving: true,
            walking: false,
            duck: false,
            jump,
            sprint: false,
            slide: false,
        },
        yaw,
    )
}

/// The person who came in at `slot` rides as a bot of the room's level
/// would when it is at the bar (or as the bots' best when `sure`),
/// boosting where they would, a press at a time, and sits still behind.
/// When it comes back after a fall it takes up the line from there, as a
/// bot does (`State::race_back`). `was` is whether it rode at the last
/// call.
fn person_rides(s: &mut State, slot: usize, seq: &mut u16, sure: bool, was: &mut bool) {
    let me = s.seat_of(slot);
    let rides = s.fig[me].alive && race::rides(me) && s.phase == Phase::Play;
    if rides && !*was {
        let p = s.fig[me].pos(s.t);
        s.fig[me].mind.way = race::line_after(s.track(), p) as u16;
    }
    *was = rides;
    if !rides {
        return;
    }
    let (dir, jump, boost) = crate::race_bot::steer(s, me, sure);
    *seq = seq.wrapping_add(1);
    let t = s.t;
    s.input(
        slot,
        Input::Move {
            seq: *seq,
            t,
            dir,
            moving: true,
            walking: false,
            duck: false,
            jump,
            sprint: sure && boost && seq.is_multiple_of(2),
            slide: false,
        },
    );
}

/// Bike 0's rider, a person, rides along `ways` from where it stands, a
/// step every 30 ms, until its bike has passed gate `gate` or `most` ms
/// are gone: the ms it took, or none.
fn ride_ways(s: &mut State, ways: &[P], gate: u8, most: i64) -> Option<i64> {
    let start = s.t;
    let mut k = 0;
    let mut seq = 1000u16;
    let next = (usize::from(gate) + 1) % GATES.len();
    while s.t < start + most {
        if usize::from(s.race.gate[0]) == next {
            return Some(s.t - start);
        }
        let p = s.fig[0].pos(s.t);
        while k + 1 < ways.len() {
            let (a, b) = (ways[k], ways[k + 1]);
            let past = i64::from(p.0 - a.0) * i64::from(b.0 - a.0)
                + i64::from(p.1 - a.1) * i64::from(b.1 - a.1)
                > 0;
            if apart(a, p) < 3.0 || past {
                k += 1;
            } else {
                break;
            }
        }
        seq = seq.wrapping_add(1);
        let (mv, yaw) = toward(s, 0, ways[k], seq, false);
        s.input(0, Input::Aim { yaw, pitch: 0 });
        s.input(0, mv);
        let t = s.t + 30;
        s.advance(t);
    }
    None
}

/// What a bike at `pace` (1000ths of a bike's speed) wants going the way
/// `dir` (256 to the turn).
fn bike_want(dir: u8, pace: i32) -> crate::geo::Want {
    race::paced(
        crate::want_of(weapons::BIKE, dir, true, false, false, false),
        pace,
    )
}

/// Whether a body standing at `z` over `p` stands on the track: the
/// floor, a ramp, the crest, the shelf or the hairpin of snow, or the
/// bridge's deck; not the top of a rock, the forest, the bank of snow
/// along the crest or the bridge's walls.
fn on_track(g: &Ground<'_>, p: P, z: i32) -> bool {
    let levels = [0, 2 * M, 4 * M, 8 * M];
    match g.underfoot(p, z) {
        None => z == 0,
        Some(l) if look::ramp(l).is_some() => true,
        Some(look::SNOW) | Some(look::ICE) => levels.contains(&z),
        _ => false,
    }
}

/// Where a bike stands on Lavinen, on a lattice `step` apart: each height
/// it stands at over each place, from the floor to the crest.
fn lattice(step: i32) -> Vec<(P, i32)> {
    let map = map();
    let g = map.ground();
    let mut out = Vec::new();
    let mut x = -map.hx + step / 2;
    while x < map.hx {
        let mut y = -map.hy + step / 2;
        while y < map.hy {
            let mut seen: Vec<i32> = Vec::new();
            // Every height a ramp's step or a level may have.
            for q in 0..=36 {
                let top = g.support((x, y), q * M / 4 + M / 8);
                if seen.contains(&top) {
                    continue;
                }
                seen.push(top);
                if g.fits((x, y), top, STAND) && on_track(&g, (x, y), top) {
                    out.push(((x, y), top));
                }
            }
            y += step;
        }
        x += step;
    }
    out
}

// ---- the map and its track ----------------------------------------------------

/// The race is ridden on Virveln and Lavinen, the one after the other
/// match by match when the host names no map, and on the one it names
/// when it does (the owner, 17 December: "Gör en till race-karta!").
#[test]
fn the_race_rides_virveln_and_lavinen_by_turns() {
    let race_maps: Vec<&str> = crate::maps::for_game(mode::RACE)
        .map(|k| MAPS[usize::from(k)].name)
        .collect();
    assert_eq!(race_maps, ["Virveln", "Lavinen"]);
    let tracks = [crate::virveln::TRACK, *map().track.unwrap()];
    assert_eq!(tracks.map(|t| t.skis), [false, true]);
    assert_eq!(map().theme, crate::maps::SKI_THEME);
    // A room with no map named: Virveln first, then Lavinen, then Virveln.
    let mut s = State::new();
    s.open(1);
    let any = Setup {
        map: crate::ANY_MAP,
        ..setup(1)
    };
    s.join_seat(b"Spelare", Some(any), false, 1).unwrap();
    let mut seen = Vec::new();
    for _ in 0..3 {
        s.advance(s.t + FREEZE + 100);
        assert_eq!(s.phase, Phase::Play);
        seen.push(s.the_map().name);
        // Bike 2 is on its last lap and crosses the line.
        let gates = s.track().gates;
        s.race.lap[2] = LAPS - 1;
        s.race.gate[2] = 0;
        s.place(4, gates[0].at, gates[0].yaw);
        s.advance(s.t + 2 * race::BEAT);
        assert_eq!(s.phase, Phase::MatchEnd);
        s.advance(s.t + crate::MATCH_END + 10);
    }
    assert_eq!(seen, ["Virveln", "Lavinen", "Virveln"]);
    // A host who names Lavinen races there match after match.
    let (mut s, _) = racing(2, 1, 1);
    s.race.lap[0] = LAPS - 1;
    s.race.gate[0] = 0;
    s.place(0, GATES[0].at, GATES[0].yaw);
    s.advance(s.t + 2 * race::BEAT);
    s.advance(s.t + crate::MATCH_END + 10);
    assert_eq!(s.the_map().name, "Lavinen");
}

/// The grid, the gates' places to begin again, the pads, the coins and
/// the boxes are where a bike stands, at the height it stands there; the
/// coins over the gorge are where a bike that jumps it goes.
#[test]
fn what_lies_on_lavinen_lies_on_the_track() {
    let g = map().ground();
    for &p in GRID.iter() {
        let b = g.stand(p, M);
        assert_eq!(b.z, 0, "the grid at {}", show(p, b.z));
        assert!(g.fits(p, 0, STAND));
    }
    for (k, gate) in GATES.iter().enumerate() {
        let b = g.stand(gate.at, gate.z + M);
        assert!(
            (b.z - gate.z).abs() <= M / 4 && g.fits(gate.at, b.z, STAND),
            "gate {k} at {}",
            show(gate.at, b.z)
        );
        assert!(gate.has(gate.at), "gate {k} has its own place");
    }
    for pad in PADS.iter() {
        let mid = ((pad.x0 + pad.x1) / 2, (pad.y0 + pad.y1) / 2);
        let z = g.stand(mid, pad.z + M).z;
        assert!(pad.has(mid, z), "a pad at {}", show(mid, z));
    }
    let over_gorge = |p: P| {
        PITS.iter()
            .any(|&(x0, y0, x1, y1, _)| p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1)
    };
    for &(x, y, z) in COINS.iter().chain(BOXES.iter()) {
        if over_gorge((x, y)) {
            assert!(
                z > crate::lavinen::GATES[4].z,
                "a coin over the gorge hangs high"
            );
            continue;
        }
        let under = g.stand((x, y), z + M / 4).z;
        assert!(
            (z - under).abs() <= M / 4 && g.fits((x, y), under, STAND),
            "a coin or box at {} over {}",
            show((x, y), z),
            m(under)
        );
    }
    // The toll is in the mine's passage, the shortcut's way through it.
    let (x0, y0, x1, y1) = TOLL;
    assert!(CUT
        .iter()
        .any(|w| w.p.0 > x0 && w.p.0 < x1 && w.p.1 > y0 && w.p.1 < y1));
}

const _: () = assert!(CUT_AT < JOIN_CUT);

/// From every place on the track a bike that jumps, boosted and at a
/// slope's pace, in any of eight directions, comes down on the track: on
/// no rock, no tree and no bank of snow. And from the crest it comes down
/// on the crest, the shelf the gorge's jump lands on, or into the gorge:
/// nobody jumps off it into the valley below.
#[test]
fn nobody_leaves_the_track_with_a_jump() {
    let map = map();
    let g = map.ground();
    let pace = race::BOOST_PACE * DOWNHILL / 1000;
    let all = lattice(2 * M);
    let mut out = Vec::new();
    for &(p, z) in &all {
        for d in 0..8u8 {
            let w = bike_want(d * 32, pace);
            // (Until it first comes down.)
            let mut b = g.stand(p, z);
            b.jump();
            for _ in 0..100 {
                b = g.walk(b, &w, 25);
                if !b.air {
                    break;
                }
            }
            let in_gorge = PITS.iter().any(|&(x0, y0, x1, y1, _)| {
                b.p.0 >= x0 && b.p.0 <= x1 && b.p.1 >= y0 && b.p.1 <= y1
            });
            let fine = in_gorge || (on_track(&g, b.p, b.z) && !b.air);
            // (Over the gorge onto the shelf or the head of the first leg
            // is where the crest leads.)
            let from_crest = z == 8 * M;
            let down = from_crest && b.z < 3 * M && !in_gorge;
            if !fine || down {
                out.push(std::format!("{} way {d} to {}", show(p, z), show(b.p, b.z)));
            }
        }
    }
    println!("{} places on the track", all.len());
    assert!(
        out.is_empty(),
        "{} left it: {:?}",
        out.len(),
        &out[..out.len().min(12)]
    );
}

// ---- the skis ---------------------------------------------------------------

/// On skis a bike goes faster down a slope and slower up one, a step of
/// it at each beat; on the flat it comes back to its own pace. On
/// Virveln, on bikes, a ramp is the flat.
#[test]
fn on_skis_down_a_slope_is_faster_and_up_one_slower() {
    let (mut s, i) = racing(3, 1, 1);
    assert_eq!(i, 0);
    calm(&mut s);
    // Up the climb, north, past its first pad and west of its first rock.
    let foot = (56 * M, -27 * M);
    s.place_on(0, foot, 3 * M, 0);
    let mut seq = 0;
    let mut ride = |s: &mut State, to: P, ms: i64| {
        let until = s.t + ms;
        while s.t < until {
            seq += 1;
            let (mv, yaw) = toward(s, 0, to, seq, false);
            s.input(0, Input::Aim { yaw, pitch: 0 });
            s.input(0, mv);
            let t = s.t + 50;
            s.advance(t);
        }
    };
    ride(&mut s, (56 * M, -15 * M), 700);
    assert_eq!(s.race.hill[0], UPHILL, "up the climb");
    assert_eq!(s.race_pace(0, s.t), race::PACE * UPHILL / 1000);
    // Down the first leg of the serpentines, north.
    s.race.gate[0] = 6;
    let head = (-61 * M, 22 * M);
    s.place_on(0, head, 5 * M, 0);
    ride(&mut s, (-61 * M, 39 * M), 700);
    assert_eq!(s.race.hill[0], DOWNHILL, "down the leg");
    // Its pace as the room has it, and as a page has it from a view.
    let pace = s.race_pace(0, s.t);
    assert_eq!(pace, race::PACE * DOWNHILL / 1000);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, 0, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.race.hill, s.race.hill);
    // On the flat of the hairpin it comes back to its own.
    s.place_on(0, (-56 * M, 45 * M), 3 * M, 16_384);
    ride(&mut s, (-48 * M, 45 * M), 600);
    assert_eq!(s.race.hill[0], 1000, "on the flat");
    // Virveln: up the bridge's ramp at a bike's pace.
    let virveln = MAPS.iter().position(|m| m.name == "Virveln").unwrap() as u8;
    let (mut v, _) = racing_on(virveln, 3, 1, 1);
    calm(&mut v);
    v.place(0, crate::virveln::BRIDGE[0].p, 49_152);
    for _ in 0..20 {
        let t = v.t + 50;
        v.advance(t);
        assert_eq!(v.race.hill[0], 1000);
    }
}

// ---- the gorge -------------------------------------------------------------

/// A bike on the crest that rides west over its edge: jumping just
/// before it, it lands on the shelf after more than a second in the air;
/// riding off it, it falls into the gorge; boosted, it is over without a
/// jump. Returns where it came down and how long it flew.
fn over_the_gorge(jump_before: Option<i32>, pace: i32) -> (Body, i64) {
    let g = map().ground();
    let edge = PITS[0].2;
    let mut b = g.stand((edge + 6 * M, 15 * M), 9 * M);
    assert_eq!(b.z, 8 * M);
    let w = bike_want(192, pace);
    let mut flew = 0;
    let mut jumped = false;
    for _ in 0..400 {
        if let Some(d) = jump_before {
            if !jumped && b.p.0 <= edge + d {
                b.jump();
                jumped = true;
            }
        }
        b = g.walk(b, &w, 10);
        if b.air {
            flew += 10;
        } else if flew > 0 {
            break;
        }
    }
    (b, flew)
}

#[test]
fn a_jump_at_the_edge_clears_the_gorge_and_a_ride_off_it_falls_in() {
    let (x0, _, x1, _, _) = PITS[0];
    for (before, pace, over) in [
        (Some(M / 2), race::PACE, true),
        (Some(M), race::PACE * 925 / 1000, true),
        (Some(M), race::PACE * 870 / 1000, true),
        (None, race::PACE, false),
        (None, race::BOOST_PACE, true),
    ] {
        let (b, flew) = over_the_gorge(before, pace);
        println!(
            "jump {:?} m before the edge at {pace}: down at {} after {flew} ms",
            before.map(m),
            show(b.p, b.z)
        );
        if over {
            assert!(b.p.0 < x0 && b.z == 4 * M, "over the gorge");
        } else {
            assert!(b.p.0 >= x0 && b.p.0 <= x1 && b.z == 0, "into the gorge");
        }
        if before.is_some() {
            assert!(flew >= 1_000, "a long flight: {flew} ms");
        }
    }
}

/// Bike 0's rider, a person, rides the racing line along the whole crest
/// from its head (gate 2 passed) at its own pace, pressing no boost, and
/// the last stretch to the gorge in the lane `lane` metres north of the
/// floor's middle; it jumps when it is `jump` metres or less from the
/// edge, or not at all. Its pace when it comes to the edge, and the room
/// a second and a half after.
fn crest_to_the_gorge(lane: i32, jump: Option<i32>) -> (i32, State) {
    let (mut s, i) = racing(11, 1, 1);
    assert_eq!(i, 0);
    calm(&mut s);
    s.race.gate[0] = 3;
    s.race.boosts[0] = 0;
    s.place_on(0, GATES[2].at, 9 * M, GATES[2].yaw);
    let b = s.fig[0].body(s.t);
    s.race.was[0] = (b.p.0, b.p.1, b.z);
    let edge = PITS[0].2;
    let from = LINE
        .iter()
        .position(|w| w.p == (480 * M / 10, 175 * M / 10))
        .unwrap();
    let to = LINE.iter().position(|w| w.p == (-22 * M, 14 * M)).unwrap();
    let mut ways: Vec<P> = LINE[from..=to].iter().map(|w| w.p).collect();
    ways.extend([(-30 * M, lane * M), (-60 * M, lane * M)]);
    let (mut k, mut seq, mut pace) = (0, 1000u16, 0);
    while s.t < 20_000 + s.round_t0 + 40_000 {
        let p = s.fig[0].pos(s.t);
        if p.0 <= edge {
            break;
        }
        while k + 1 < ways.len() {
            let (a, b) = (ways[k], ways[k + 1]);
            let past = i64::from(p.0 - a.0) * i64::from(b.0 - a.0)
                + i64::from(p.1 - a.1) * i64::from(b.1 - a.1)
                > 0;
            if apart(a, p) < 2.0 || past {
                k += 1;
            } else {
                break;
            }
        }
        pace = s.race_pace(0, s.t);
        let leap = jump.is_some_and(|j| p.0 - edge <= j * M / 10);
        seq = seq.wrapping_add(1);
        let (mv, yaw) = toward(&s, 0, ways[k], seq, leap);
        s.input(0, Input::Aim { yaw, pitch: 0 });
        s.input(0, mv);
        let t = s.t + 30;
        s.advance(t);
    }
    assert!(s.fig[0].pos(s.t).0 <= edge, "came to the edge");
    let t = s.t + 1_500;
    s.advance(t);
    (pace, s)
}

/// Granskning 0123, fynd 1: no boost pad carries a bike over the gorge.
/// One that rides the whole crest at its own pace without jumping, in
/// five lanes across it, comes to the edge at its own pace and falls in;
/// one that jumps at the edge lands on the shelf, in every lane. (A boost
/// of its own, from the key, may still carry it over without a jump:
/// `a_jump_at_the_edge_clears_the_gorge_and_a_ride_off_it_falls_in`.)
#[test]
fn only_a_jump_takes_a_bike_over_the_gorge() {
    for lane in [11, 13, 15, 17, 19] {
        let (pace, s) = crest_to_the_gorge(lane, None);
        assert_eq!(pace, race::PACE, "lane {lane}: at its own pace at the edge");
        assert!(!s.fig[0].alive, "lane {lane}: into the gorge and out");
        let (pace, s) = crest_to_the_gorge(lane, Some(7));
        assert_eq!(pace, race::PACE, "lane {lane}: at its own pace at the edge");
        let b = s.fig[0].body(s.t);
        assert!(
            s.fig[0].alive && b.z == 4 * M && b.p.0 < PITS[0].0,
            "lane {lane}: on the shelf, at {}",
            show(b.p, b.z)
        );
    }
}

/// The pad past the gorge, on the shelf: who has landed takes its boost
/// down the serpentines.
#[test]
fn the_pad_past_the_gorge_boosts_who_has_landed() {
    let pad = PADS
        .iter()
        .find(|p| p.x1 < PITS[0].0 && p.y0 >= PITS[0].1 && p.y1 <= PITS[0].3)
        .expect("a pad on the shelf");
    assert_eq!(pad.z, 4 * M);
    let (_, mut s) = crest_to_the_gorge(15, Some(7));
    // It has landed short of the pad, and rides on west over it.
    assert!(s.fig[0].pos(s.t).0 > pad.x1);
    let mut boosted = false;
    for _ in 0..15 {
        let t = s.t + 100;
        s.advance(t);
        boosted |= s.race_pace(0, s.t) == race::BOOST_PACE;
    }
    assert!(boosted, "boosted on the shelf");
}

/// A bike that comes down into the gorge falls with both on it, and is
/// back on the crest before it a moment later.
#[test]
fn who_lands_in_the_gorge_is_out_and_back_before_it() {
    let (mut s, _) = racing(4, 1, 1);
    calm(&mut s);
    s.race.gate[0] = 5;
    let (x0, y0, x1, y1, _) = PITS[0];
    s.place(0, ((x0 + x1) / 2, (y0 + y1) / 2), 49_152);
    s.advance(s.t + 2 * race::BEAT);
    assert!(!s.fig[0].alive && !s.fig[1].alive, "out in the gorge");
    s.advance(s.t + race::RESPAWN + race::BEAT);
    assert!(s.fig[0].alive);
    let b = s.fig[0].body(s.t);
    assert_eq!(b.z, GATES[4].z, "on the crest at {}", show(b.p, b.z));
    assert!(apart(b.p, GATES[4].at) < 4.0);
}

// ---- the mine's passage ----------------------------------------------------

/// Bike 0 alone from the north valley (gate 7 passed) to gate 8 after the
/// tunnel: along the racing line through the S, or through the mine's
/// passage with money for the toll and without.
fn through_toppen(seed: u64, cut: bool, money: u16) -> (i64, State) {
    let (mut s, i) = racing(seed, 1, 1);
    assert_eq!(i, 0);
    calm(&mut s);
    s.fig[1].money = money;
    s.race.gate[0] = 8;
    s.race.tolled = 0;
    // (No coins: what the bike has is what it had.)
    s.race.coin_at = [NEVER; race::COUNT_COINS];
    let from = LINE[CUT_AT - 1].p;
    s.place(0, from, 16_384);
    s.race.was[0] = (from.0, from.1, 0);
    let mut ways: Vec<P> = std::vec![LINE[CUT_AT].p];
    if cut {
        ways.extend(CUT.iter().map(|w| w.p));
    } else {
        ways.extend(LINE[CUT_AT + 1..JOIN_CUT].iter().map(|w| w.p));
    }
    ways.extend(LINE[JOIN_CUT..JOIN_CUT + 3].iter().map(|w| w.p));
    let took = ride_ways(&mut s, &ways, 8, 30_000).expect("the bike reached gate 8");
    (took, s)
}

/// The shortcut costs: paid it is a little faster than the S, without
/// money slower, and it harms.
#[test]
fn the_mine_s_passage_paid_is_a_little_faster_and_unpaid_slower() {
    let (s_bend, _) = through_toppen(5, false, 300);
    let (paid, s) = through_toppen(5, true, 300);
    assert_eq!(s.purse(0), 300 - race::TOLL_PRICE, "it paid");
    let (broke, s) = through_toppen(5, true, 0);
    assert_eq!(s.fig[0].hp, crate::FULL - race::TOLL_HARM, "it was harmed");
    println!(
        "to gate 8: the S {:.2} s, the passage paid {:.2} s, without money {:.2} s",
        s_bend as f64 / 1000.0,
        paid as f64 / 1000.0,
        broke as f64 / 1000.0
    );
    assert!(
        paid < s_bend && s_bend - paid < 1_500,
        "paid {paid}, the S {s_bend}"
    );
    assert!(broke > s_bend, "without money {broke}, the S {s_bend}");
}

// ---- the bots -------------------------------------------------------------

/// What happened in a whole race of bots on Lavinen, a person riding as a
/// bot would at the bar and sitting still behind.
#[derive(Debug, Default)]
struct Ride {
    took: i64,
    winner: u8,
    laps: [u8; BIKES],
    /// Bots that fell into the gorge, and bikes that came over it (passed
    /// gate 5, the head of the first leg past the shelf).
    pits: u32,
    over: u32,
    stuck: u32,
    cut: u32,
    outs: u32,
}

fn bots_race(seed: u64, bots: u8) -> Ride {
    let (mut s, me) = racing(seed, 2, bots);
    let start = s.t;
    let matches = s.matches;
    let mut r = Ride::default();
    let mut seq = s.hap_seq;
    let (mut moves, mut was) = (0u16, false);
    let mut gates = s.race.gate;
    while s.t < start + 11 * 60_000 {
        person_rides(&mut s, me, &mut moves, false, &mut was);
        let t = s.t + 100;
        s.advance(t);
        for (was, &now) in gates.iter().zip(s.race.gate.iter()) {
            r.over += u32::from(*was == 5 && now == 6);
        }
        gates = s.race.gate;
        for h in haps_since(&s, seq) {
            match h.kind {
                hap::RACE if h.b == race::what::TOLL => r.cut += 1,
                hap::OUT => {
                    r.outs += 1;
                    if h.a == h.b && h.c == weapons::BLAST {
                        let p = (h.at.0, h.at.1);
                        let pit = PITS.iter().any(|&(x0, y0, x1, y1, _)| {
                            p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1
                        });
                        if pit {
                            r.pits += u32::from(s.fig[usize::from(h.b)].bot);
                        } else {
                            r.stuck += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        seq = s.hap_seq;
        if s.phase == Phase::MatchEnd && s.matches == matches {
            r.took = s.t - start;
            r.winner = s.winner;
            r.laps = s.race.lap;
            return r;
        }
    }
    r.took = 11 * 60_000;
    r.winner = NOBODY;
    r.laps = s.race.lap;
    r
}

/// Bots ride whole races on Lavinen: up the climb, over the gorge, down
/// the serpentines and through the tunnel or the passage, and one wins.
/// Few fall into the gorge (they jump it at their own pace, granskning
/// 0123, fynd 1), and none is stuck.
#[test]
fn bots_ride_whole_races_on_lavinen() {
    let t0 = std::time::Instant::now();
    let (mut pits, mut over) = (0, 0);
    for seed in 7..13 {
        let r = bots_race(seed, 1);
        println!("{r:?}");
        assert!(usize::from(r.winner) < BIKES, "nobody won: {r:?}");
        assert!(
            (200_000..540_000).contains(&r.took),
            "a race of {} ms",
            r.took
        );
        for (b, &l) in r.laps.iter().enumerate() {
            assert!(l >= LAPS - 3, "bike {b}: {l} laps");
        }
        assert_eq!(r.stuck, 0, "stuck: {r:?}");
        pits += r.pits;
        over += r.over;
    }
    println!("bots fell into the gorge {pits} times; bikes came over it {over} times");
    assert!(over >= 6 * 40, "{over} times over the gorge");
    assert!(
        pits * 10 <= over,
        "{pits} fell into the gorge, {over} came over"
    );
    println!("worked out in {} ms", t0.elapsed().as_millis());
}

// ---- what a bike sees ----------------------------------------------------------

/// How open Lavinen is, measured as Virveln was (granskning 0117, fynd 2):
/// of the pairs of places on the track three metres apart that are thirty
/// metres or more apart, the share that see each other eye to eye; and
/// the longest lines.
type Line = (f64, (P, i32), (P, i32));

fn openness() -> (f64, Vec<Line>) {
    let g = map().ground();
    let all = lattice(3 * M);
    let eye = |(p, z): (P, i32)| (i64::from(p.0), i64::from(p.1), i64::from(z) + shot::EYE);
    let (mut pairs, mut seen) = (0u64, 0u64);
    let mut lines = Vec::new();
    for (i, &a) in all.iter().enumerate() {
        for &b in &all[i + 1..] {
            pairs += 1;
            let d = apart(a.0, b.0);
            if d < 30.0 || !shot::clear(&g, eye(a), eye(b)) {
                continue;
            }
            seen += 1;
            lines.push((d, a, b));
        }
    }
    lines.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    let share = 100.0 * seen as f64 / pairs as f64;
    println!(
        "Lavinen: {} places, {share:.2} % of the pairs 30 m or more apart see each other ({seen} of {pairs}); \
         over 60 m {}",
        all.len(),
        lines.iter().filter(|l| l.0 > 60.0).count()
    );
    for (d, a, b) in lines.iter().take(4) {
        println!("  {d:.1} m: {} - {}", show(a.0, a.1), show(b.0, b.1));
    }
    (share, lines)
}

/// No great open spaces to shoot over (the owner): Lavinen is far less
/// open than Virveln (14.4 %), and no line of sight is as long as one of
/// Virveln's straights.
#[test]
fn lavinen_is_closed_but_for_short_stretches() {
    let (share, lines) = openness();
    assert!(share < 2.0, "{share:.2} %");
    let longest = lines.first().map_or(0.0, |l| l.0);
    assert!(longest < 75.0, "the longest line is {longest:.1} m");
}

// ---- the race on the wire and in the room ------------------------------------

/// The room is the same worked out in one sweep and a millisecond at a
/// time on Lavinen, its skis, its gorge and its toll as well.
#[test]
fn a_race_on_lavinen_is_the_same_skipped_and_ticked() {
    let (mut a, _) = racing(9, 2, 1);
    let mut b = a.clone();
    for k in 0..60 {
        let t = a.t + 250 + 17 * (k % 5);
        a.advance(t);
        b.advance_by_ticks(t);
        assert_eq!(a.race, b.race, "at {t}");
        for i in 0..crate::SLOTS {
            assert_eq!(a.fig[i].body(t), b.fig[i].body(t), "figure {i} at {t}");
        }
    }
}

/// A view of a race on Lavinen carries its map, each bike's pace by the
/// slope, and the coins and boxes of its track.
#[test]
fn a_view_of_a_race_on_lavinen_says_what_its_track_has() {
    let (mut s, i) = racing(10, 1, 1);
    s.race.hill = [1000, UPHILL, DOWNHILL, 1075, 925, 1000];
    s.race.coin_at[COINS.len() - 1] = s.t + 1_000;
    s.race.box_at[BOXES.len() - 1] = s.t + 1_000;
    s.race.item[2] = item::OIL;
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, i as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(MAPS[usize::from(w.map)].name, "Lavinen");
    assert_eq!(w.race.hill, s.race.hill);
    assert_eq!(w.race.coin_at[COINS.len() - 1], NEVER);
    assert_eq!(w.race.coin_at[0], 0);
    assert_eq!(w.race.box_at[BOXES.len() - 1], NEVER);
    // Nothing past the track's own counts.
    assert_eq!(w.race.coin_at[COINS.len()], NEVER);
    assert_eq!(w.race.item[2], item::OIL);
}

/// A player who rides as the bots' best when it is at the bar and shoots
/// without missing when it sits behind (`tests32::a_player_can_win_against_the_bots`,
/// on Virveln), its partner a medium bot, against five bikes of medium
/// bots: how often it wins on Lavinen, in forty races (granskning 0123,
/// fynd 7: eight were too few to hold a bound).
#[test]
fn a_player_wins_some_races_on_lavinen() {
    let mut wins = 0;
    for seed in 20..60 {
        let (mut s, i) = racing(seed, 1, 1);
        assert_eq!(i, 0);
        s.fig[0].mind.way = race::line_after(s.track(), s.fig[0].pos(s.t)) as u16;
        let (mut seq, mut pressed, mut next_shot, mut was) = (0u16, false, 0, true);
        let start = s.t;
        while s.t < start + 11 * 60_000 {
            let me = s.seat_of(0);
            if s.fig[me].alive && !race::rides(me) && s.t >= next_shot {
                next_shot = s.t + 100;
                seq = seq.wrapping_add(1);
                crate::review_0117::shoot_true(&mut s, 0, seq);
            }
            let rides = s.fig[me].alive && race::rides(me);
            if rides && !was {
                let p = s.fig[me].pos(s.t);
                s.fig[me].mind.way = race::line_after(s.track(), p) as u16;
            }
            was = rides;
            if rides {
                let (dir, jump, boost) = crate::race_bot::steer(&mut s, me, true);
                pressed = boost && !pressed;
                seq = seq.wrapping_add(1);
                let t = s.t;
                s.input(
                    0,
                    Input::Move {
                        seq,
                        t,
                        dir,
                        moving: true,
                        walking: false,
                        duck: false,
                        jump,
                        sprint: pressed,
                        slide: false,
                    },
                );
            }
            let t = s.t + 60;
            s.advance(t);
            if s.phase == Phase::MatchEnd {
                break;
            }
        }
        println!(
            "seed {seed}: winner {}, laps {:?}, {} ms, out {:?}",
            s.winner,
            s.race.lap,
            s.t - start,
            (0..BIKES).map(|k| s.fig[2 * k].deaths).collect::<Vec<_>>()
        );
        wins += usize::from(s.winner == 0);
    }
    println!("the player won {wins} of 40");
    assert!(wins >= 15, "the player won {wins} of 40");
}
