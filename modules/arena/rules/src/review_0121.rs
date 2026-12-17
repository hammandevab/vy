//! Granskning 0121 (grenen racet-coop, commit 75a5ad9): två människor
//! fyller samma cykel i Racet innan någon kör med en bott, prövat av
//! någon som inte skrev det. A test marked `#[ignore = "fynd N"]` fails
//! on the commit as reviewed and shows finding N of
//! `docs/reviews/0121-racet-coop.md`; the others hold on it.

use crate::race::{self, BIKES};
use crate::{mode, wire, Input, Phase, Setup, State, FREEZE, SLOTS};

/// A little chance of the trial's own, the same on every machine.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

fn setup(game: u8) -> Setup {
    Setup {
        mode: game,
        map: crate::ANY_MAP,
        bots: 1,
        fill: true,
        takeover: false,
    }
}

/// A room racing with one person in it, in the seat asked for; in the
/// race's play when `play`, else just come in (the start's freeze).
fn racing(seed: u64, seat: u8, play: bool) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    let a = s
        .join_seat(b"Ett", Some(setup(mode::RACE)), false, seat)
        .unwrap();
    if play {
        s.advance(FREEZE + race::HOLD_FIRE + 1);
        assert_eq!(s.phase, Phase::Play);
    } else {
        assert_eq!(s.phase, Phase::Freeze);
    }
    (s, a)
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

/// The room's next race: the one now ends, and the next one's freeze.
fn next_race(s: &mut State) {
    let matches = s.matches;
    s.end_match(0);
    s.advance(s.phase_end + 10);
    assert_eq!(s.phase, Phase::Freeze);
    assert_ne!(s.matches, matches);
}

/// Question 1. The second person rides the first one's bike, whatever
/// either asked for (nine pairs of wishes), both when it comes in during
/// the start's freeze and in the race; the first has the seat it asked
/// for. (Green.)
#[test]
fn review_0121_two_ride_one_bike_whatever_they_asked() {
    for play in [false, true] {
        for first in 0..3u8 {
            for second in 0..3u8 {
                let (mut s, a) = racing(11, first, play);
                let wanted = match first {
                    2 => 1,
                    _ => 0,
                };
                assert_eq!(a, wanted, "the first has the seat it asked for");
                let b = s.join_seat(b"Tva", None, false, second).unwrap();
                assert_eq!(b, a ^ 1, "asked {first} then {second}, play {play}");
                assert!(!s.fig[a].bot && !s.fig[b].bot);
                assert_eq!(people_on(&s), [2, 0, 0, 0, 0, 0]);
            }
        }
    }
}

/// Question 2. Three to twelve people, each asking for any seat: after
/// every one comes in, at most one bike has a person alone with a bot,
/// the people ride as few bikes as they can, and the thirteenth is told
/// the room is full. (Green.)
#[test]
fn review_0121_three_to_twelve_fill_the_bikes_two_by_two() {
    for seed in 0..20u64 {
        let mut dice = Dice(seed + 1);
        let (mut s, a) = racing(seed, dice.below(3) as u8, seed % 2 == 0);
        let mut slots = vec![a];
        for n in 2..=SLOTS {
            let slot = s
                .join_seat(b"Fler", None, false, dice.below(3) as u8)
                .unwrap();
            assert!(!slots.contains(&slot));
            slots.push(slot);
            let on = people_on(&s);
            assert_eq!(on.iter().filter(|&&k| k == 1).count(), n % 2, "{on:?}");
            assert_eq!(on.iter().filter(|&&k| k > 0).count(), n.div_ceil(2));
        }
        assert_eq!(s.join_seat(b"Tretton", None, false, 1), None);
    }
}

/// Question 3. One of two leaves and comes back: it rides with the one
/// who stayed again, whatever it asks for, also when the two have changed
/// places on their bike since. (Green.)
#[test]
fn review_0121_one_who_leaves_and_comes_back_rides_with_its_mate() {
    for swap in [false, true] {
        for again in 0..3u8 {
            let (mut s, a) = racing(5, 1, true);
            let b = s.join_seat(b"Tva", None, false, 1).unwrap();
            assert_eq!(b, 1);
            if swap {
                s.race_swap(0, true);
            }
            s.leave(b);
            assert_eq!(people_on(&s), [1, 0, 0, 0, 0, 0]);
            let b = s.join_seat(b"Tva", None, false, again).unwrap();
            assert_eq!(b, 1, "the place the server knows it by is free again");
            assert_eq!(race::bike_of(s.seat_of(b)), race::bike_of(s.seat_of(a)));
            assert_eq!(people_on(&s), [2, 0, 0, 0, 0, 0]);
        }
    }
}

/// Fynd 1. Three friends: two ride one bike and the third another. One
/// of the two leaves, and the two left ride with a bot each, in this race
/// and in the next ones: nothing brings them together but a fourth who
/// comes in.
#[test]
#[ignore = "fynd 1"]
fn review_0121_two_left_apart_ride_together_by_the_next_race() {
    let (mut s, a) = racing(3, 1, true);
    let b = s.join_seat(b"Tva", None, false, 1).unwrap();
    let c = s.join_seat(b"Tre", None, false, 1).unwrap();
    assert_eq!((a, b, c), (0, 1, 2));
    s.leave(a);
    assert_eq!(people_on(&s), [1, 1, 0, 0, 0, 0], "apart in this race");
    next_race(&mut s);
    assert_eq!(
        people_on(&s).iter().filter(|&&k| k > 0).count(),
        1,
        "the two ride one bike by the next race: {:?}",
        people_on(&s)
    );
}

/// Fynd 2. Two people play Utslagning and the host turns the room to the
/// race: everyone keeps its place, a bike is two places side by side, and
/// the second person, who came in where a bot of its team was, often
/// rides another bike than the first, each with a bot.
#[test]
#[ignore = "fynd 2"]
fn review_0121_a_room_turned_to_the_race_seats_two_together() {
    let mut apart = Vec::new();
    for seed in 0..6u64 {
        let mut s = State::new();
        s.open(seed);
        let a = s
            .join_seat(b"Ett", Some(setup(mode::OUT)), false, 0)
            .unwrap();
        s.advance(FREEZE + 20_000);
        let b = s.join_seat(b"Tva", None, false, 0).unwrap();
        let t = s.t + 1000;
        s.advance(t);
        s.input(
            a,
            Input::Setup {
                seq: 1,
                setup: setup(mode::RACE),
            },
        );
        s.advance(t + 10);
        assert!(s.race());
        assert_eq!(s.people(), 2);
        if race::bike_of(s.seat_of(a)) != race::bike_of(s.seat_of(b)) {
            apart.push((seed, a, b));
        }
    }
    assert!(apart.is_empty(), "(seed, first, second) apart: {apart:?}");
}

/// Question 4. One comes in during the race onto the bike of one who is
/// alone, after the two on it have changed places: it takes the seat its
/// mate's bot has now, the room tells the server the other place (the
/// one it is known by), its inputs reach that seat, and at the next race
/// it begins in the place it is known by. (Green.)
#[test]
fn review_0121_one_who_comes_in_mid_race_after_the_two_changed_places() {
    let (mut s, a) = racing(9, 1, true);
    assert_eq!(a, 0);
    s.race_swap(0, true);
    assert_eq!(s.seat_of(a), 1, "the first sits behind now");
    let b = s.join_seat(b"Tva", None, false, 2).unwrap();
    assert_eq!(b, 1, "known by the passenger's place");
    assert_eq!(s.seat_of(b), 0, "and rides");
    assert_eq!(&s.fig[0].name[..3], b"Tva");
    assert!(!s.fig[0].bot && !s.fig[1].bot);
    assert!(s.fig[0].alive && s.fig[0].riding());
    let ack = s.fig[0].ack;
    let t = s.t;
    s.input(
        b,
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
    assert_ne!(s.fig[0].ack, ack, "its input reaches the rider's seat");
    next_race(&mut s);
    assert_eq!(s.seat_of(b), 1);
    assert_eq!(&s.fig[1].name[..3], b"Tva", "it begins as the passenger");
}

/// Question 5. People come and go at random through whole races, with
/// the two on a bike changing places now and then: a person is never
/// given a place another has (the server would close the room), each one
/// in has a seat of its own, one who comes while someone rides alone
/// rides with it, and the thirteenth is told no. (Green.)
#[test]
fn review_0121_nobody_without_a_bike_or_with_two() {
    let (mut joined, mut onto_swapped, mut full) = (0, 0, 0);
    for seed in 0..12u64 {
        let mut dice = Dice(seed * 7 + 3);
        let (mut s, a) = racing(seed, dice.below(3) as u8, false);
        let mut active = vec![a];
        let mut t = s.t;
        let mut races = 0;
        for _ in 0..700 {
            t += dice.below(4000) as i64;
            let m = s.matches;
            s.advance(t);
            races += usize::from(s.matches != m);
            if s.phase == Phase::Play && dice.one_in(4) {
                s.race_swap(dice.below(BIKES as u64) as usize, true);
            }
            if dice.one_in(2) || active.len() == 1 {
                let before = people_on(&s);
                let got = s.join_seat(b"Ny", None, false, dice.below(4) as u8);
                if active.len() == SLOTS {
                    assert_eq!(got, None);
                    full += 1;
                    continue;
                }
                let slot = got.expect("a place while one is free of people");
                assert!(!active.contains(&slot), "place {slot} given twice");
                let i = s.seat_of(slot);
                let k = race::bike_of(i);
                if before.contains(&1) {
                    assert_eq!(before[k], 1, "{before:?}, onto bike {k}");
                }
                onto_swapped += usize::from(s.race.swapped & 1 << k != 0);
                joined += 1;
                active.push(slot);
            } else {
                let slot = active.swap_remove(dice.below(active.len() as u64) as usize);
                s.leave(slot);
            }
            assert_eq!(s.people(), active.len());
            for &slot in &active {
                let f = &s.fig[s.seat_of(slot)];
                assert!(f.present && !f.bot, "place {slot}");
            }
        }
        assert!(races > 0);
    }
    assert!(joined > 1000 && onto_swapped > 50 && full > 10);
    println!(
        "{joined} came in, {onto_swapped} onto a bike whose two had changed places, {full} told no"
    );
}

/// Question 6. The page's wish goes through the wire as the room reads
/// it: in bits 2 and 3 of the setup's last byte, without touching the
/// setup; a page that says no setup asks for no seat, and still rides
/// with the one alone. (Green.)
#[test]
fn review_0121_the_page_s_wish_comes_through_the_wire() {
    let mut out = [0u8; 64];
    for seat in 0..3u8 {
        for open in [false, true] {
            let n = wire::write_join_seat(setup(mode::RACE), open, seat, b"Ada", &mut out);
            let said = &out[..n];
            assert_eq!(wire::join_seat(said), seat);
            assert_eq!(wire::join_is_open(said), open);
            let (got, name) = wire::read_join(said);
            assert_eq!(got, Some(setup(mode::RACE).clean()));
            assert_eq!(name, b"Ada");
        }
    }
    assert_eq!(wire::join_seat(b"Ada"), 0);
    let (mut s, a) = racing(2, 2, true);
    let (setup, name) = wire::read_join(b"Bo");
    let b = s
        .join_seat(name, setup, false, wire::join_seat(b"Bo"))
        .unwrap();
    assert_eq!(b, a ^ 1);
}
