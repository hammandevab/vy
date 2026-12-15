//! Arena 28: Fabriken, and steel doors welded shut, which only explosive
//! opens.

use crate::geo::{M, P};
use crate::maps::{look, MAPS};
use crate::nade::{self, C4, C4_BREAKS, C4_FUSE};
use crate::weapons::{self, gear, C4_HAND};
use crate::{hap, mode, shot, Input, Phase, Setup, State, FREEZE};

const T: i32 = M / 10;

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn fabriken() -> u8 {
    MAPS.iter().position(|m| m.name == "Fabriken").unwrap() as u8
}

/// A room on Fabriken with one person and no bots, in the time to buy.
fn room() -> (State, usize) {
    let mut s = State::new();
    s.open(28);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::OUT,
                map: fabriken(),
                bots: 1,
                fill: false,
                takeover: false,
            }),
        )
        .unwrap();
    assert_eq!(s.phase, Phase::Freeze);
    assert_eq!(s.map, fabriken());
    (s, me)
}

/// The welded door from Förrådet into the middle, of the first team's
/// half: its number among what breaks and its place.
fn middle(s: &State) -> (usize, usize) {
    let map = s.the_map();
    map.break_ids()
        .find(|&(_, k)| map.solids[k].look == look::WELDED && map.solids[k].x0 == -130 * T)
        .unwrap()
}

fn pull(s: &mut State, i: usize, seq: u16, yaw: u16, pitch: i16) {
    let t = s.t;
    s.input(
        i,
        Input::Shot {
            seq,
            t,
            yaw,
            pitch,
            force: 0,
        },
    );
}

/// At the waist through that door, from a metre inside Förrådet to two
/// metres out in the middle: whether nothing stands between.
fn through_the_middle(s: &State) -> bool {
    let (m, waist) = (i64::from(M), i64::from(M));
    shot::clear(
        &s.ground(),
        (-14 * m, 8 * m, waist),
        (-10 * m, 8 * m, waist),
    )
}

/// Fabriken has what only explosive breaks, two welded doors on each
/// team's half, and two places for planks; it is played where one team
/// puts out the other, and nowhere else.
#[test]
fn the_factory_has_its_welded_doors_and_its_barricades() {
    let map = &MAPS[usize::from(fabriken())];
    let count = |l: u8| map.solids.iter().filter(|s| s.look == l).count();
    assert_eq!(count(look::WELDED), 4);
    assert_eq!(count(look::BARRICADE), 4);
    assert!(map.plays(mode::OUT));
    for game in [mode::ZONES, mode::LAST, mode::FLAG] {
        assert!(!map.plays(game), "{game}");
    }
    assert!(look::blast_only(look::WELDED));
    for l in 0..look::LOOKS as u8 {
        assert_eq!(look::blast_only(l), l == look::WELDED, "{l}");
    }
}

/// A welded door takes nothing of a rifle's magazine, of grenades or of
/// fire: it stands whole. Explosive within its reach takes it away, and
/// then the way from Förrådet into the middle is open.
#[test]
fn a_welded_door_holds_against_all_but_explosive() {
    let (mut s, me) = room();
    let (b, k) = middle(&s);
    assert!(!through_the_middle(&s));
    s.give(me, weapons::RIFLE);
    s.advance(FREEZE + 500);
    s.place_on(me, at(-170, 80), 0, 16_384);
    s.advance(s.t + 1_000);
    let w = weapons::get(weapons::RIFLE);
    for n in 0..w.magazine {
        let f = s.fig[me];
        s.fig[me].ready = s.t;
        s.fig[me].next_shot = s.t;
        pull(&mut s, me, 10 + u16::from(n), f.yaw, 0);
        s.advance(s.t + i64::from(w.interval) + 10);
    }
    assert!(s.fig[me].mag[0] < w.magazine, "it fired");
    // At the door: the shots end there, and leave it whole.
    let at_it = s
        .haps
        .iter()
        .filter(|h| h.kind == hap::SHOT && usize::from(h.a) == me)
        .filter(|h| (-140 * T..=-120 * T).contains(&h.at.0))
        .count();
    assert!(at_it > 0, "the shots end at it");
    assert_eq!(s.wear[b], 0);
    let wall = s.the_map().solids[k];
    let before = (
        i64::from(wall.x0 - M),
        i64::from((wall.y0 + wall.y1) / 2),
        i64::from(M / 2),
    );
    for _ in 0..6 {
        s.burst_walls(before, nade::HE_REACH);
    }
    for _ in 0..40 {
        s.burn_walls((wall.x0 - M, (wall.y0 + wall.y1) / 2, 0));
    }
    assert!(s.gone & 1 << b == 0, "it stands");
    assert_eq!(s.wear[b], 0, "and is not worn");
    assert!(!through_the_middle(&s));
    s.blast_walls(before, C4_BREAKS);
    assert!(s.gone & 1 << b != 0, "explosive takes it away");
    assert!(through_the_middle(&s), "the second half with it");
}

/// Explosive set against the welded door opens it; the one who set it
/// and went eleven metres off is whole.
#[test]
fn explosive_set_at_the_welded_door_opens_it() {
    let (mut s, me) = room();
    s.fig[me].money = 16_000;
    s.input(
        me,
        Input::Buy {
            seq: 1,
            item: gear::C4,
        },
    );
    assert_eq!(s.fig[me].c4, 1);
    s.advance(FREEZE + 500);
    s.place_on(me, at(-138, 80), 0, 16_384);
    s.input(
        me,
        Input::Hand {
            seq: 2,
            slot: C4_HAND,
        },
    );
    s.advance(s.t + 600);
    pull(&mut s, me, 3, 16_384, 0);
    let set = s.t;
    assert!(s.nades.iter().any(|n| n.kind == C4), "set");
    s.place_on(me, at(-250, 70), 0, 16_384);
    s.advance(set + C4_FUSE + 10);
    let (b, _) = middle(&s);
    assert!(s.gone & 1 << b != 0, "open");
    assert!(through_the_middle(&s));
    assert!(s.fig[me].alive, "eleven metres off");
}
