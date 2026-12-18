//! Arena 34: two people who ride with a bot each, on two bikes, ride one
//! bike together from the next safe moment (granskning 0121, fynd 1 och
//! 2): at the start of a race, and at a line, where the two on a bike
//! change places anyway; never onto a bike in the air. The room's server
//! knows each by the place it came in at (`Race::seat`).

use std::vec::Vec;

use crate::race::{self, what, BIKES};
use crate::tests32::person_rides;
use crate::{hap, mode, wire, Input, Phase, Setup, State, FREEZE, SLOTS};

const NEVER: i64 = i64::MAX;

fn setup(game: u8) -> Setup {
    Setup {
        mode: game,
        map: crate::ANY_MAP,
        bots: 1,
        fill: true,
        takeover: false,
    }
}

fn name_at(s: &State, i: usize) -> Vec<u8> {
    s.fig[i].name[..usize::from(s.fig[i].name_len)].to_vec()
}

/// How many people ride each bike.
fn people_on(s: &State) -> [usize; BIKES] {
    let mut n = [0; BIKES];
    for i in 0..SLOTS {
        if s.fig[i].present && !s.fig[i].bot {
            n[race::bike_of(i)] += 1;
        }
    }
    n
}

/// The bikes a person rides with a bot.
fn alone(s: &State) -> usize {
    people_on(s).iter().filter(|&&n| n == 1).count()
}

/// What has happened in the room since `from`.
fn haps_since(s: &State, from: u32) -> Vec<crate::Hap> {
    let n = (s.hap_seq.wrapping_sub(from) as usize).min(crate::HAPS);
    (0..n)
        .map(|k| s.haps[(s.hap_seq as usize - n + k) % crate::HAPS])
        .collect()
}

/// The room's server knows each place by one seat, and each seat by one
/// place; each person sits where its place says, under its own name.
fn seated(s: &State, people: &[(usize, &[u8])]) {
    let mut taken = [false; SLOTS];
    for slot in 0..SLOTS {
        let i = s.seat_of(slot);
        assert!(!taken[i], "two in seat {i}");
        taken[i] = true;
        assert_eq!(s.slot_of(i), slot, "the same both ways");
    }
    for &(slot, name) in people {
        let i = s.seat_of(slot);
        assert!(
            s.fig[i].present && !s.fig[i].bot,
            "place {slot} lost its seat"
        );
        assert_eq!(name_at(s, i), name, "place {slot} in seat {i}");
    }
}

/// A race on the map the room picks, `Ett` riding bike 0; `Tva` comes
/// in behind it and `Tre` on bike 1, and `Ett` goes: `Tva` and `Tre`
/// ride with a bot each (granskning 0121, fynd 1). Their places.
fn two_apart(seed: u64) -> (State, usize, usize) {
    let mut s = State::new();
    s.open(seed);
    let a = s
        .join_seat(b"Ett", Some(setup(mode::RACE)), false, 1)
        .unwrap();
    s.advance(FREEZE + race::HOLD_FIRE + 1);
    assert_eq!(s.phase, Phase::Play);
    let b = s.join_seat(b"Tva", None, false, 1).unwrap();
    let c = s.join_seat(b"Tre", None, false, 1).unwrap();
    assert_eq!((a, b, c), (0, 1, 2));
    s.leave(a);
    assert_eq!(people_on(&s), [1, 1, 0, 0, 0, 0], "apart");
    (s, b, c)
}

/// The owner's wish: two who ride with a bot each are on one bike by
/// the next line one of them crosses where neither bike is in the air.
/// The one who came over took the bot's seat, the bot rode on the bike it
/// left, the room's server knows both by the places they came in at, and
/// each is told with happening 8 of the race.
#[test]
fn two_who_ride_with_bots_ride_one_bike_from_the_next_line() {
    for seed in 0..6u64 {
        let (mut s, b, c) = two_apart(seed);
        let people: [(usize, &[u8]); 2] = [(b, b"Tva"), (c, b"Tre")];
        let (mut qb, mut qc) = (0u16, 0u16);
        let from = s.hap_seq;
        let start = s.t;
        let mut lines = 0;
        while alone(&s) == 2 {
            assert!(s.t < start + 120_000, "seed {seed}: still apart");
            person_rides(&mut s, b, &mut qb);
            person_rides(&mut s, c, &mut qc);
            let laps = s.race.lap;
            let t = s.t + 50;
            s.advance(t);
            lines += (0..BIKES).filter(|&k| s.race.lap[k] != laps[k]).count();
            if alone(&s) != 2 {
                // At a line: the bike of one of the two has just been round.
                let (kb, kc) = (race::bike_of(s.seat_of(b)), race::bike_of(s.seat_of(c)));
                assert_eq!(kb, kc, "seed {seed}");
                let pair = haps_since(&s, from)
                    .into_iter()
                    .find(|h| h.kind == hap::RACE && h.b == what::PAIR)
                    .expect("told");
                assert_eq!(usize::from(pair.a), kb);
                let left = usize::from(pair.c);
                assert_ne!(s.race.lap[left], laps[left], "seed {seed}: not at a line");
                assert!(s.fig[2 * left].bot && s.fig[2 * left + 1].bot);
                assert!(s.fig[2 * left].present && s.fig[2 * left].alive);
            }
        }
        assert!(lines <= 12, "seed {seed}: {lines} lines before they met");
        assert_eq!(people_on(&s).iter().filter(|&&n| n == 2).count(), 1);
        seated(&s, &people);
        // The places they are known by bring their moves to their seats.
        for &(slot, _) in &people {
            let i = s.seat_of(slot);
            let ack = s.fig[i].ack;
            let t = s.t;
            s.input(
                slot,
                Input::Move {
                    seq: ack.wrapping_add(1),
                    t,
                    dir: 0,
                    moving: true,
                    walking: false,
                    duck: false,
                    jump: false,
                    sprint: false,
                    slide: false,
                },
            );
            assert_ne!(s.fig[i].ack, ack, "place {slot}");
            let mut view = [0u8; wire::MAX_VIEW];
            let n = wire::write_view(&s, slot as u8, &mut view);
            assert!(n > 2);
            assert_eq!(usize::from(view[1]), i, "its view says its seat");
        }
        // And they stay together, changing places after every lap.
        let together = race::bike_of(s.seat_of(b));
        let end = s.t + 60_000;
        while s.t < end && s.phase == Phase::Play {
            person_rides(&mut s, b, &mut qb);
            person_rides(&mut s, c, &mut qc);
            let t = s.t + 100;
            s.advance(t);
            assert_eq!(race::bike_of(s.seat_of(b)), together);
            assert_eq!(race::bike_of(s.seat_of(c)), together);
            seated(&s, &people);
        }
    }
}

/// Never onto a bike in the air, nor from one: then nothing moves, and
/// at a later line, on the ground, it does. The one who stays shoots on.
#[test]
fn nobody_goes_over_to_a_bike_in_the_air() {
    let (mut s, b, c) = two_apart(7);
    for f in s.fig.iter_mut() {
        if f.bot {
            f.mind.think_at = NEVER;
            f.trigger = false;
            f.moving = false;
        }
    }
    let t = s.t;
    let (kb, kc) = (race::bike_of(s.seat_of(b)), race::bike_of(s.seat_of(c)));
    let mut up = s.fig[2 * kc].body(t);
    up.jump();
    s.set_course(2 * kc, t, up);
    assert!(s.fig[2 * kc].body(t).air);
    s.race_pair(kb);
    assert_eq!(alone(&s), 2, "onto a bike in the air");
    s.race_pair(kc);
    assert_eq!(alone(&s), 2, "from a bike in the air");
    // Landed: the one on bike `kc` shoots, and goes on shooting.
    s.advance(t + 2_000);
    assert!(!s.fig[2 * kc].body(s.t).air);
    let shooter = s.seat_of(c);
    s.fig[shooter].trigger = true;
    s.race_pair(kb);
    assert_eq!(alone(&s), 0);
    assert_eq!(race::bike_of(s.seat_of(b)), kc);
    assert_eq!(s.seat_of(c), shooter, "the one who stays does not move");
    assert!(s.fig[shooter].trigger, "and shoots on");
    assert!(!s.fig[s.seat_of(b)].trigger);
}

/// At the start of a race, two who would each ride with a bot ride one
/// bike, the later going to the earlier's; four make two bikes, and three
/// make one and one alone. Everyone else is a bot.
#[test]
fn a_race_begins_with_people_two_by_two() {
    for people in 2..=5usize {
        let mut s = State::new();
        s.open(people as u64);
        let mut slots = std::vec![s
            .join_seat(b"P0", Some(setup(mode::OUT)), false, 0)
            .unwrap()];
        s.advance(FREEZE + 20_000);
        for n in 1..people {
            let name = [b'P', b'0' + n as u8];
            slots.push(s.join_seat(&name, None, false, 0).unwrap());
        }
        let t = s.t + 1_000;
        s.advance(t);
        s.input(
            slots[0],
            Input::Setup {
                seq: 1,
                setup: setup(mode::RACE),
            },
        );
        s.advance(t + 10);
        assert!(s.race());
        assert_eq!(s.phase, Phase::Freeze);
        assert_eq!(alone(&s), people % 2, "{people}: {:?}", people_on(&s));
        assert_eq!(
            people_on(&s).iter().filter(|&&n| n > 0).count(),
            people.div_ceil(2)
        );
        let named: Vec<(usize, Vec<u8>)> = slots
            .iter()
            .enumerate()
            .map(|(n, &slot)| (slot, std::vec![b'P', b'0' + n as u8]))
            .collect();
        let named: Vec<(usize, &[u8])> = named.iter().map(|(s, n)| (*s, &n[..])).collect();
        seated(&s, &named);
        assert!((0..SLOTS).all(|i| s.fig[i].present));
        // Out of the race again, everyone is in the place it came in at.
        s.input(
            slots[0],
            Input::Setup {
                seq: 2,
                setup: setup(mode::OUT),
            },
        );
        s.advance(s.t + 10);
        assert!(!s.race());
        for &(slot, name) in &named {
            assert_eq!(s.seat_of(slot), slot);
            assert_eq!(name_at(&s, slot), name);
        }
    }
}

/// The view of a race says where each sits by the place it came in at,
/// and a page that reads it has the room's seats; a seat past the room's
/// places is no view.
#[test]
fn a_view_says_where_each_sits() {
    let (mut s, b, c) = two_apart(8);
    s.race_pair(race::bike_of(s.seat_of(b)));
    assert_eq!(alone(&s), 0);
    assert_ne!(s.seat_of(b), b);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, c as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.race.seat, s.race.seat);
    assert_eq!(buf[0], wire::VERSION);
    let at = (0..n - SLOTS)
        .find(|&k| buf[k..k + SLOTS] == s.race.seat)
        .unwrap();
    buf[at + 3] = SLOTS as u8;
    assert!(wire::read_view(&buf[..n]).is_none());
}

/// A race is the same skipped and ticked with two who go over to one
/// bike in it.
#[test]
fn a_race_that_pairs_is_the_same_skipped_and_ticked() {
    let (mut a, b, c) = two_apart(9);
    let mut z = a.clone();
    let (mut qa, mut qz) = ([0u16; 2], [0u16; 2]);
    for k in 0..900 {
        person_rides(&mut a, b, &mut qa[0]);
        person_rides(&mut a, c, &mut qa[1]);
        person_rides(&mut z, b, &mut qz[0]);
        person_rides(&mut z, c, &mut qz[1]);
        let t = a.t + 90 + 7 * (k % 5);
        a.advance(t);
        z.advance_by_ticks(t);
        assert_eq!(a.race, z.race, "at {t}");
        for i in 0..SLOTS {
            assert_eq!(a.fig[i].body(t), z.fig[i].body(t), "figure {i} at {t}");
            assert_eq!(a.fig[i].bot, z.fig[i].bot, "figure {i} at {t}");
        }
    }
    assert_eq!(alone(&a), 0, "they met in the race");
}

/// People come and go at random through whole races, the two on a bike
/// changing places: a place is never given twice and each person sits
/// where its place says; at the start of every race at most one person
/// rides with a bot, and two who do never ride on so past three lines of
/// theirs that were on the ground.
#[test]
fn people_come_and_go_and_ride_two_by_two() {
    let (mut pairs, mut starts) = (0, 0);
    for seed in 0..8u64 {
        let mut dice = seed * 7 + 3;
        let mut roll = |n: u64| {
            dice = dice
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (dice >> 33) % n.max(1)
        };
        let mut s = State::new();
        s.open(seed);
        let first = s
            .join_seat(b"P", Some(setup(mode::RACE)), false, 1)
            .unwrap();
        let mut active = std::vec![first];
        let mut seqs = [0u16; SLOTS];
        let mut t = s.t;
        let mut apart_lines = 0;
        let mut from = s.hap_seq;
        for _ in 0..1_500 {
            for &slot in &active {
                person_rides(&mut s, slot, &mut seqs[slot]);
            }
            t += 50 + roll(300) as i64;
            let (m, laps) = (s.matches, s.race.lap);
            s.advance(t);
            if s.matches != m && s.phase == Phase::Freeze {
                starts += 1;
                assert!(alone(&s) <= 1, "seed {seed}: {:?}", people_on(&s));
                apart_lines = 0;
            }
            for h in haps_since(&s, from) {
                pairs += usize::from(h.kind == hap::RACE && h.b == what::PAIR);
            }
            from = s.hap_seq;
            if alone(&s) == 2 && s.phase == Phase::Play {
                apart_lines += (0..BIKES)
                    .filter(|&k| {
                        s.race.lap[k] != laps[k]
                            && people_on(&s)[k] == 1
                            && !s.fig[2 * k].body(s.t).air
                    })
                    .count();
                assert!(apart_lines <= 3, "seed {seed}: apart past three lines");
            } else {
                apart_lines = 0;
            }
            if roll(40) == 0 && active.len() < SLOTS {
                let slot = s.join_seat(b"P", None, false, roll(3) as u8).unwrap();
                assert!(!active.contains(&slot), "place {slot} given twice");
                active.push(slot);
                seqs[slot] = 0;
            } else if roll(50) == 0 && active.len() > 1 {
                let slot = active.swap_remove(roll(active.len() as u64) as usize);
                s.leave(slot);
            }
            let named: Vec<(usize, &[u8])> = active.iter().map(|&a| (a, &b"P"[..])).collect();
            seated(&s, &named);
        }
    }
    assert!(pairs > 5 && starts > 5, "{pairs} pairs, {starts} starts");
}
