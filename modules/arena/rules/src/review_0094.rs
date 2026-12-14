//! Granskning 0094 (PR 51, Arena 21): the slide asked for with two quick
//! presses of the duck, and the bike that goes sideways, in the room;
//! tried by someone who did not write them. A test that is red on the
//! branch as reviewed is ignored and names its finding in
//! `docs/reviews/0094-cykelglid.md`.

use crate::geo::{self, Want, M, STAND};
use crate::maps::MAPS;
use crate::motion::SLIDE_MS;
use crate::weapons::{self, KNIFE};
use crate::{mode, Input, Phase, Setup, State, FREEZE};

fn staden() -> u8 {
    MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

/// A room on Staden with one player and nobody else, the game on.
fn alone() -> (State, usize) {
    let mut s = State::new();
    s.open(94);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: staden(),
                bots: 1,
                fill: false,
                takeover: false,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 5_000);
    assert_eq!(s.phase, Phase::Play);
    (s, me)
}

/// A move east at the room's present moment: running, the duck held or
/// not, a sprint asked for or not, and the slide's flag.
fn east(seq: u16, t: i64, duck: bool, sprint: bool, slide: bool) -> Input {
    Input::Move {
        seq,
        t,
        dir: 64,
        moving: true,
        walking: false,
        duck,
        jump: false,
        sprint,
        slide,
    }
}

fn dist(a: geo::P, b: geo::P) -> i64 {
    let (dx, dy) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    geo::isqrt(dx * dx + dy * dy)
}

/// A place from which a figure with the knife goes `ms` east at 1.7
/// times its running speed with nothing in its way (as 0092's).
fn open_run(s: &State, ms: i64) -> geo::P {
    let g = s.ground();
    let run = weapons::get(KNIFE).speed;
    let w = Want {
        d: [crate::step_of(64, run * 17 / 10); 2],
        duck: false,
    };
    let want = i64::from(run) * 17 / 10 * ms;
    let map = &MAPS[usize::from(s.map)];
    let mut y = -map.hy + 2 * M;
    while y < map.hy - 2 * M {
        let mut x = -map.hx + 2 * M;
        while x < map.hx - 2 * M {
            let b = g.stand((x, y), 0);
            if b.z == 0 && g.fits((x, y), 0, STAND) {
                let e = g.walk(b, &w, ms);
                if !e.air && e.z == 0 && dist(b.p, e.p) >= want * 99 / 100 {
                    return (x, y);
                }
            }
            x += 2 * M;
        }
        y += 2 * M;
    }
    panic!("no open run of {ms} ms");
}

/// The figure runs east from an open place, with a whole breath; the
/// room at that moment.
fn running() -> (State, usize, geo::P) {
    let (mut s, me) = alone();
    let p = open_run(&s, 3_000);
    s.place_on(me, p, 0, 64 << 8);
    let t = s.t;
    s.input(me, east(1, t, false, false, false));
    s.advance(t + 400);
    (s, me, p)
}

/// The room's half of the owner's first wish: a duck pressed in a run
/// without the flag is a duck, not a slide; let go and pressed again
/// with the flag, it is a slide. (Every test of the branch that ducks
/// sets the flag with the duck, `slide: duck`; none shows the first
/// half.)
#[test]
fn review_0094_a_duck_without_the_flag_is_no_slide_and_the_flagged_one_is() {
    let (mut s, me, _) = running();
    let t = s.t;
    s.input(me, east(2, t, true, false, false));
    s.advance(t + 100);
    let f = &s.fig[me];
    assert!(!f.motion.sliding_at(s.t), "one press: {:?}", f.motion);
    assert!(f.body(s.t).ducked, "one press ducks");
    let t = s.t;
    s.input(me, east(3, t, false, false, false));
    s.advance(t + 60);
    let t = s.t;
    s.input(me, east(4, t, true, false, true));
    s.advance(t + 10);
    assert!(s.fig[me].motion.sliding_at(s.t), "the second, flagged");
}

/// Fynd 1. The room takes the page's word for the two presses: the flag
/// on any press of the duck in a run is a slide, also on the first press
/// after a long run and on a second press a second after the first. The
/// room sees every press as a move (the duck goes from let go to held,
/// with its stamp), so it could count them as the page does.
#[test]
#[ignore = "granskning 0094, fynd 1"]
fn review_0094_the_room_slides_only_on_a_second_press_within_0_3_s() {
    // The first press of the duck after a long run, with the flag.
    let (mut s, me, _) = running();
    let t = s.t;
    s.input(me, east(2, t, true, false, true));
    s.advance(t + 10);
    assert!(
        !s.fig[me].motion.sliding_at(s.t),
        "a first press is no slide, flag or not"
    );
    // A second press a second after the first.
    let (mut s, me, _) = running();
    let t = s.t;
    s.input(me, east(2, t, true, false, false));
    s.advance(t + 900);
    s.input(me, east(3, t + 900, false, false, false));
    s.advance(t + 1_000);
    s.input(me, east(4, t + 1_000, true, false, true));
    s.advance(t + 1_010);
    assert!(
        !s.fig[me].motion.sliding_at(s.t),
        "a press a second after the last is no slide"
    );
}

/// What a page gains from fynd 1, as things are: a slide straight out
/// of a sprint on one press, against an honest double tap (pressed, let
/// go after 90 ms, pressed again after 180 ms, the first press ending
/// the sprint as the page has it). The slide is as fast from a run as
/// from a sprint, so the gain is the ducked moment between the presses:
/// well under a metre, and the slide begins 180 ms sooner.
#[test]
fn review_0094_one_flagged_press_gains_little_over_two_honest_ones() {
    let (mut s, me, _) = running();
    let t = s.t;
    s.input(me, east(2, t, false, true, false));
    s.advance(t + 600);
    assert!(s.fig[me].motion.sprints_at(s.t));
    let start = s.fig[me].body(s.t).p;
    let t0 = s.t;
    let mut cheat = s.clone();
    let mut honest = s;
    cheat.input(me, east(3, t0, true, true, true));
    for (k, (at, duck, sprint, slide)) in [
        (0, true, true, false),
        (90, false, false, false),
        (180, true, false, true),
    ]
    .into_iter()
    .enumerate()
    {
        honest.advance(t0 + at);
        honest.input(me, east(3 + k as u16, t0 + at, duck, sprint, slide));
    }
    assert!(cheat.fig[me].motion.sliding_at(t0 + 10));
    honest.advance(t0 + 190);
    assert!(honest.fig[me].motion.sliding_at(t0 + 190));
    // Each lets go of the duck as its slide ends, and runs on.
    cheat.advance(t0 + SLIDE_MS);
    cheat.input(me, east(4, t0 + SLIDE_MS, false, false, false));
    honest.advance(t0 + 180 + SLIDE_MS);
    honest.input(me, east(6, t0 + 180 + SLIDE_MS, false, false, false));
    let end = t0 + 180 + SLIDE_MS + 300;
    cheat.advance(end);
    honest.advance(end);
    let a = dist(start, cheat.fig[me].body(end).p);
    let b = dist(start, honest.fig[me].body(end).p);
    let gain = (a - b) as f64 / f64::from(M);
    assert!(
        gain > 0.0 && gain < 0.6,
        "one flagged press {:.2} m, two honest {:.2} m: {gain:.2} m",
        a as f64 / f64::from(M),
        b as f64 / f64::from(M)
    );
    // The breath is the same either way, within the 180 ms of sprint
    // the cheat did not run.
    let (ba, bb) = (
        cheat.fig[me].motion.stamina_at(end),
        honest.fig[me].motion.stamina_at(end),
    );
    assert!((ba - bb).abs() <= 200, "breath {ba} and {bb}");
}

/// A rider who goes sideways goes no faster than a bike, whichever way
/// the room had it face when the move came, and back at half: the
/// strafe the owner wanted is bounded as forward is (a page of its own
/// making gets the bike's speed and no more).
#[test]
fn review_0094_a_rider_goes_no_faster_than_a_bike_any_way() {
    let (mut s, me) = alone();
    let p = open_run(&s, 3_000);
    s.fig[me].hand = weapons::BIKE_HAND;
    let bike = i64::from(weapons::BIKE_SPEED);
    for (k, dir) in (0u8..=255).step_by(8).enumerate() {
        s.place_on(me, p, 0, 64 << 8);
        let t = s.t;
        s.input(
            me,
            Input::Move {
                seq: 2 * k as u16 + 1,
                t,
                dir,
                moving: true,
                walking: false,
                duck: true,
                jump: false,
                sprint: true,
                slide: true,
            },
        );
        s.advance(t + 100);
        let went = dist(p, s.fig[me].body(s.t).p);
        assert!(went <= bike * 100 * 101 / 100, "dir {dir}: {went}");
        let back = crate::motion::within(dir.wrapping_add(128), 64 << 8, 48);
        if back {
            assert!(
                went <= bike * 100 / 2 * 101 / 100,
                "back, dir {dir}: {went}"
            );
        }
        assert!(!s.fig[me].motion.sliding_at(s.t) && !s.fig[me].body(s.t).ducked);
        let t = s.t;
        s.input(
            me,
            Input::Move {
                seq: 2 * k as u16 + 2,
                t,
                dir,
                moving: false,
                walking: false,
                duck: false,
                jump: false,
                sprint: false,
                slide: false,
            },
        );
        s.advance(t + 50);
    }
}

/// Fynd 8, the state of things: a slide comes from a run any way, back
/// too. A figure that faces west and runs east (backwards) and presses
/// the duck twice slides east, as fast as one that slides forward: 2.5 m
/// in its first 0.3 s, faster than anything else on foot.
#[test]
fn review_0094_a_slide_goes_the_way_the_run_does_back_too() {
    let (mut s, me) = alone();
    let p = open_run(&s, 3_000);
    s.place_on(me, p, 0, 192 << 8);
    let t = s.t;
    s.input(me, east(1, t, false, false, false));
    s.advance(t + 400);
    let t = s.t;
    s.input(me, east(2, t, true, false, false));
    s.advance(t + 80);
    s.input(me, east(3, t + 80, false, false, false));
    s.advance(t + 160);
    s.input(me, east(4, t + 160, true, false, true));
    let from = s.fig[me].body(s.t).p;
    s.advance(t + 460);
    assert!(s.fig[me].motion.sliding_at(s.t), "a slide backwards");
    let went = dist(from, s.fig[me].body(s.t).p);
    assert!(
        went > 24 * i64::from(M) / 10,
        "{} m in 0.3 s",
        went as f64 / f64::from(M)
    );
}
