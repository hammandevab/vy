//! Arena 19: the bikes on Staden, where the last one standing wins.

use crate::drops::{self, Drop, DROPS};
use crate::geo::{M, STAND};
use crate::maps::{self, MAPS};
use crate::weapons::{self, gear, KNIFE, NONE};
use crate::{mode, wire, Input, Phase, Setup, State, FREEZE};

fn staden() -> u8 {
    MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

/// A room on Staden with one person in it and no bots, the game on.
fn room() -> (State, usize) {
    room_with(false)
}

/// The same, with bots filling it when `fill`.
fn room_with(fill: bool) -> (State, usize) {
    let mut s = State::new();
    s.open(19);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: staden(),
                bots: 1,
                fill,
                takeover: false,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 5_000);
    assert_eq!(s.phase, Phase::Play);
    (s, me)
}

fn bikes(s: &State) -> Vec<Drop> {
    s.drops
        .iter()
        .copied()
        .filter(|d| d.lies() && d.weapon == gear::BIKE)
        .collect()
}

/// Figure `i` stands by the bike `d`, the way it stands.
fn by(s: &mut State, i: usize, d: &Drop) {
    s.place_on(i, (d.p.0, d.p.1), d.p.2, u16::from(d.mag) << 8);
}

/// Figure `i` stands by the bike `d`, and asks to take it.
fn mount(s: &mut State, i: usize, d: &Drop, seq: u16) {
    by(s, i, d);
    s.input(i, Input::Pick { seq, id: d.id });
}

/// How far figure `i` runs straight ahead in `ms`: half a second at
/// most, which the room remembers of a course without a word from its
/// player.
fn run(s: &mut State, i: usize, seq: u16, ms: i64) -> i64 {
    let a = s.fig[i].body(s.t).p;
    let t = s.t;
    s.input(
        i,
        Input::Move {
            seq,
            t,
            // (The way it faces: a bike goes no way sideways, Arena 20.)
            dir: ((s.fig[i].yaw.wrapping_add(128)) >> 8) as u8,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    s.advance(t + ms);
    let b = s.fig[i].body(s.t).p;
    let (dx, dy) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    ((dx * dx + dy * dy) as f64).sqrt() as i64
}

/// Staden has eight bikes, each where a figure could stand: on what is
/// under it at the height it is said to stand at, with room for it from
/// end to end. So have Fjället's ten pairs of skis (Arena 30). No other
/// map has any, and the bikes fit in the room's drops after the map's
/// weapons, with room to spare for those dropped.
#[test]
fn staden_s_bikes_stand_free() {
    for map in MAPS
        .iter()
        .filter(|m| m.name != "Staden" && m.name != "Fjället")
    {
        assert!(map.bikes.is_empty(), "{}", map.name);
    }
    for (name, n) in [("Staden", 8), ("Fjället", 10)] {
        let map = MAPS.iter().find(|m| m.name == name).unwrap();
        assert_eq!(map.bikes.len(), n);
        let ground = map.ground();
        for &(x, y, z, yaw) in map.bikes {
            let on = ground.support((x, y), z);
            assert!((on - z).abs() <= M / 10, "{:?}: {on}", (x / M, y / M));
            let (dx, dy) = crate::trig::flat(u16::from(yaw) << 8);
            for k in [-9, 0, 9] {
                let q = (
                    x + dx * k / crate::trig::ONE * M / 10,
                    y + dy * k / crate::trig::ONE * M / 10,
                );
                assert!(ground.fits(q, on, STAND), "{:?} at {k}", (x / M, y / M));
                assert_eq!(ground.support(q, on), on, "{:?} at {k}", (x / M, y / M));
            }
        }
        assert!(map.loot.len() + map.bikes.len() + 2 <= DROPS);
    }
}

/// When a game begins on Staden, each of its bikes stands where the map
/// says, the way it says.
#[test]
fn a_game_on_staden_lays_its_bikes() {
    let (s, _) = room();
    let map = maps::get(staden());
    let lying = bikes(&s);
    assert_eq!(lying.len(), map.bikes.len());
    for (k, (d, &(x, y, _, yaw))) in lying.iter().zip(map.bikes).enumerate() {
        assert_eq!((d.p.0, d.p.1, d.mag), (x, y, yaw));
        assert_eq!(d.by, crate::NOBODY);
        assert_eq!(usize::from(d.spare), k % usize::from(weapons::SKIS));
    }
}

/// A figure at a bike takes it by its own word and rides: the bike is
/// gone from the ground, the figure has it in hand and goes three fifths
/// faster than with a knife. It fires nothing and takes up no weapon
/// while it rides. Off again standing still, the bike stands at its feet
/// the way it faced, and it has its knife in hand.
#[test]
fn a_figure_rides_a_bike_and_gets_off_it() {
    let (mut s, me) = room();
    let d = bikes(&s)[3];
    by(&mut s, me, &d);
    let on_foot = run(&mut s, me, 1, 500);
    mount(&mut s, me, &d, 2);
    assert!(s.fig[me].riding());
    assert_eq!(s.fig[me].hand, weapons::BIKE_HAND + 3);
    assert_eq!(s.fig[me].weapon(), weapons::BIKE);
    assert!(!s.drops.iter().any(|x| x.lies() && x.id == d.id));
    let riding = run(&mut s, me, 3, 500);
    assert!(
        riding * 10 > on_foot * 15,
        "riding {riding}, on foot {on_foot}"
    );
    // A shot is not taken, and no weapon at its feet either.
    let shots = s.fig[me].shots;
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq: 4,
            t,
            yaw: 0,
            pitch: 0,
            force: 0,
        },
    );
    s.advance(t + 500);
    assert_eq!(s.fig[me].shots, shots);
    let b = s.fig[me].body(s.t);
    s.drops[DROPS - 1] = Drop {
        id: 999,
        weapon: weapons::RIFLE,
        mag: 30,
        spare: 90,
        by: crate::NOBODY,
        t: s.t,
        p: (b.p.0, b.p.1, b.z),
    };
    s.input(me, Input::Pick { seq: 5, id: 999 });
    assert!(s.fig[me].riding());
    assert_eq!(s.fig[me].primary, NONE);
    assert!(s.drops[DROPS - 1].lies());
    // Off, standing still (one left at speed rolls on, Arena 24:
    // `tests_ride`).
    let t = s.t;
    s.input(
        me,
        Input::Move {
            seq: 6,
            t,
            dir: 0,
            moving: false,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    s.advance(t + 100);
    s.fig[me].yaw = 64 << 8;
    let b = s.fig[me].body(s.t);
    s.input(me, Input::Drop { seq: 7 });
    assert!(!s.fig[me].riding());
    assert_eq!(s.fig[me].weapon(), KNIFE);
    let left = bikes(&s);
    let it = left
        .iter()
        .find(|x| x.by == me as u8)
        .expect("the bike where it got off");
    assert_eq!((it.p.0, it.p.1, it.mag), (b.p.0, b.p.1, 64));
    // Its paint went with it.
    assert_eq!(it.spare, d.spare);
    assert_eq!(left.len(), maps::get(staden()).bikes.len());
    // And on again.
    mount(&mut s, me, it, 8);
    assert!(s.fig[me].riding());
}

/// A figure on a bike that takes a weapon in hand gets off first: the
/// bike stands where it was.
#[test]
fn a_rider_who_takes_a_weapon_gets_off() {
    let (mut s, me) = room();
    let d = bikes(&s)[2];
    mount(&mut s, me, &d, 1);
    assert!(s.fig[me].riding());
    s.input(me, Input::Hand { seq: 2, slot: 2 });
    assert!(!s.fig[me].riding());
    assert_eq!(s.fig[me].weapon(), KNIFE);
    assert_eq!(bikes(&s).len(), maps::get(staden()).bikes.len());
}

/// A figure put out on a bike leaves it where it fell.
#[test]
fn a_rider_put_out_leaves_the_bike() {
    let (mut s, me) = room_with(true);
    let other = (0..crate::SLOTS)
        .find(|&j| j != me && s.fig[j].present && s.fig[j].alive)
        .expect("someone else");
    let d = bikes(&s)[1];
    mount(&mut s, me, &d, 1);
    let b = s.fig[me].body(s.t);
    s.put_out(me, other, KNIFE, 0);
    assert!(!s.fig[me].alive);
    assert!(!s.fig[me].riding());
    let left = bikes(&s);
    assert_eq!(left.len(), maps::get(staden()).bikes.len());
    assert!(left.iter().any(|x| (x.p.0, x.p.1) == (b.p.0, b.p.1)));
}

/// Nobody takes a bike by walking over it: no bot rides, and it is no
/// gear a figure wants.
#[test]
fn no_bot_takes_a_bike() {
    let (mut s, me) = room();
    let d = bikes(&s)[0];
    s.place_on(me, (d.p.0, d.p.1), d.p.2, 0);
    assert!(!s.wants_gear(me, gear::BIKE));
    assert_ne!(s.drop_for(me), Some(d.id));
    assert!(drops::is_gear(gear::BIKE));
}

/// The answer tells everyone who rides: the figure's hand says so, and
/// what it holds is the bike.
#[test]
fn the_answer_says_who_rides() {
    let (mut s, me) = room();
    let d = bikes(&s)[0];
    mount(&mut s, me, &d, 1);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    let f = &w.fig[me];
    assert!(f.riding());
    assert_eq!(f.weapon(), weapons::BIKE);
    assert!(w.drops[..w.n_drops]
        .iter()
        .all(|x| !(x.weapon == gear::BIKE && x.id == d.id)));
}

/// Riding, a figure does not duck, and walking it goes at half speed.
#[test]
fn nobody_ducks_on_a_bike() {
    let w = crate::want_of(weapons::BIKE, 1, true, false, false, true);
    assert!(!w.duck);
    assert_eq!(
        crate::speed_of(weapons::BIKE, true, false) * 2,
        crate::speed_of(weapons::BIKE, false, false)
    );
    assert!(crate::speed_of(weapons::BIKE, false, false) > crate::speed_of(KNIFE, false, false));
}

/// Bots that are fighting nobody do not run the same way back and forth
/// (the owner, 14 December): where everyone is on their own on Staden,
/// of the spells of ten seconds in which a bot saw nobody and moved all
/// the while, few have it walk over twenty metres and end within three of
/// where it began (before: two in five, under a weapon on a floor they
/// found no way up to, and between two weapons, one up and one down).
#[test]
fn bots_that_fight_nobody_do_not_run_back_and_forth() {
    let mut spells = 0;
    let mut to_and_fro = 0;
    for seed in [7u64, 38] {
        let mut s = State::new();
        s.open(seed);
        s.join_with(
            b"Prov",
            Some(Setup {
                mode: crate::mode::LAST,
                map: staden(),
                bots: 1,
                fill: true,
                takeover: false,
            }),
        )
        .unwrap();
        let mut track: Vec<Vec<(i32, i32, bool)>> = vec![Vec::new(); crate::SLOTS];
        let end = s.t + 200_000;
        let mut t = s.t + crate::FREEZE;
        while t < end {
            t += 250;
            s.advance(t);
            for (i, tr) in track.iter_mut().enumerate() {
                let f = &s.fig[i];
                let calm = f.mind.foe == crate::NOBODY && t - f.mind.lead_t > 4_000 && !f.trigger;
                if f.present && f.bot && f.alive && calm && s.phase == Phase::Play {
                    let p = f.pos(t);
                    tr.push((p.0, p.1, f.moving));
                } else {
                    tr.clear();
                }
                if tr.len() == 40 {
                    let walked: f64 = tr
                        .windows(2)
                        .map(|w| f64::from(w[1].0 - w[0].0).hypot(f64::from(w[1].1 - w[0].1)))
                        .sum::<f64>()
                        / f64::from(M);
                    let (a, b) = (tr[0], tr[39]);
                    let came = f64::from(b.0 - a.0).hypot(f64::from(b.1 - a.1)) / f64::from(M);
                    let moving = tr.iter().filter(|x| x.2).count();
                    spells += 1;
                    if walked > 20.0 && came < 3.0 && moving > 30 {
                        to_and_fro += 1;
                    }
                    tr.clear();
                }
            }
        }
    }
    assert!(spells >= 40, "{spells} spells");
    assert!(
        to_and_fro * 10 <= spells,
        "{to_and_fro} of {spells} spells back and forth"
    );
}
