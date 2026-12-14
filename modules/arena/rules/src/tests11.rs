//! Arena 11: a jump that ducks through a window, what such a jump costs to
//! reckon, and the seconds after a round is won.

use crate::geo::{self, Body, Ground, Want, DUCK, M, STAND};
use crate::*;

/// Staden's ground, and its map's number (Byn's until Arena 19).
fn town() -> (u8, Ground<'static>) {
    let k = maps::MAPS
        .iter()
        .position(|m| m.name == "Staden")
        .expect("the map Staden") as u8;
    (k, maps::get(k).ground())
}

/// A walk of `ms` as [`Ground::walk`] takes it, counting its runs.
fn walk_counted(g: &Ground<'_>, mut b: Body, w: &Want, ms: i64) -> (Body, u32) {
    let (mut left, mut runs) = (ms, 0);
    while left > 0 {
        let run = g.run(&b, w);
        runs += 1;
        let k = run.n.min(left);
        b = b.on(run.s, run.vz, k);
        left -= k;
        if left == 0 {
            break;
        }
        g.step(&mut b, w);
        left -= 1;
    }
    (b, runs)
}

/// The window below of the second house of Staden's row south of the
/// main street at (−30, −24.5) (`staden::STADEN`, `Free::terrace`): 1.2
/// metres wide from x −35.6 to −34.4, in its front wall from y −29.0 to
/// −28.7, its sill 0.9 metres up and its top at 2.2, the room behind it
/// to +y. (Byn's window of the first house of the north-east until Arena
/// 19, as large.)
const SILL_X: i32 = -350 * M / 10;
const WALL_NEAR: i32 = -290 * M / 10;
const WALL_FAR: i32 = -287 * M / 10;
/// The window of Byn's that the wall the test builds for itself has.
const OLD_SILL_X: i32 = 401 * M / 10;

/// A figure that runs at a window of a house, jumps and ducks goes
/// through it and lands in the room behind it; one that jumps and does
/// not duck stays outside. A ducked figure is 1.25 metres tall and the
/// window 1.3 (`byn::window`): it comes down on the sill, crosses it and
/// drops to the floor inside (of boards, a twentieth of a metre up, since
/// Arena 13).
#[test]
fn a_jump_that_ducks_goes_through_a_window() {
    let (_, g) = town();
    let go = |duck: bool| {
        let mut b = g.stand((SILL_X, WALL_NEAR - geo::FIGURE - M), 0);
        let w = Want {
            d: [(0, 250), (0, 110)],
            duck: false,
        };
        b = g.walk(b, &w, 120);
        b.jump();
        let tuck = Want { duck, ..w };
        g.walk(b, &tuck, 2_500)
    };
    let ducked = go(true);
    assert!(
        ducked.p.1 > WALL_FAR + geo::FIGURE && !ducked.air && ducked.z == geo::M / 20,
        "through, on the floor inside: {ducked:?}"
    );
    let plain = go(false);
    assert!(
        plain.p.1 < WALL_NEAR,
        "a figure standing up does not fit: {plain:?}"
    );
}

/// A figure pressed to a wall in the air, at a window or not, ducking or
/// not, letting its duck go in the air or not, is reckoned in runs of
/// many steps: the walking rule can only choose otherwise where its feet
/// come to a height at which something changes (`Ground::turns`), and a
/// ducked figure in the air can only stand up where its feet could be let
/// down or it has room (`Ground::run`). Before, a ducked figure pressed
/// to the lintel of a window took every millisecond for itself, and the
/// page, which walks its player again each frame from the room's last
/// word, went over its budget in the second frame of the jump: the page
/// was stopped (SPEC-5.3.3).
#[test]
fn a_figure_held_in_the_air_by_a_wall_is_reckoned_in_few_runs() {
    let (_, town) = town();
    // A wall with a window as Byn's were: 1.2 metres from 0.9 up, too low
    // for a ducked figure, from x 39.5 to 40.7 in the wall at y 8.5.
    let solid = |x0: i32, x1: i32, z0: i32, z1: i32| geo::Solid {
        x0: x0 * M / 10,
        y0: WALL_NEAR,
        x1: x1 * M / 10,
        y1: WALL_FAR,
        z0: z0 * M / 20,
        z1: z1 * M / 20,
        look: 0,
    };
    let low = [
        solid(350, 395, 0, 56),
        solid(407, 450, 0, 56),
        solid(395, 407, 0, 18),
        solid(395, 407, 42, 56),
    ];
    let old = Ground::plain(&low, 60 * M, 60 * M);
    let mut most = 0;
    for (g, x) in [
        (&town, SILL_X),
        (&town, SILL_X + M / 4),
        (&town, -331 * M / 10),
        (&old, OLD_SILL_X),
        (&old, OLD_SILL_X + M / 4),
    ] {
        for start in [M / 2, M, 2 * M] {
            for (duck, let_go) in [
                (false, None),
                (true, None),
                (true, Some(200)),
                (true, Some(30)),
            ] {
                let mut b = g.stand((x, WALL_NEAR - geo::FIGURE - start), 0);
                let w = Want {
                    d: [(0, 250), (0, 110)],
                    duck: false,
                };
                b.jump();
                let tuck = Want { duck, ..w };
                let (mid, a) = walk_counted(g, b, &tuck, let_go.unwrap_or(1_200));
                let (_, c) = walk_counted(g, mid, &w, 1_200 - let_go.unwrap_or(1_200));
                assert_eq!(
                    g.walk(b, &tuck, let_go.unwrap_or(1_200)),
                    mid,
                    "the counted walk is the walk"
                );
                most = most.max(a + c);
            }
        }
    }
    // 28 here; 61 before, at the low window, with the run reckoned from
    // the kinds of solids alone.
    assert!(most <= 40, "at most {most} runs for 1.2 seconds");
}

/// A room of the game the last one standing wins, on Staden, with the player
/// and one bot, everyone else out, nobody thinking or firing.
fn two_in_town() -> (State, usize, usize) {
    let (k, _) = town();
    let mut s = State::new();
    s.open(5);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: k,
                bots: 1,
                fill: true,
                takeover: false,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    let other = (0..SLOTS).find(|&j| j != me && s.fig[j].present).unwrap();
    for j in 0..SLOTS {
        s.fig[j].mind.think_at = i64::MAX;
        s.fig[j].trigger = false;
        if j != me && j != other {
            s.fig[j].alive = false;
        }
    }
    (s, me, other)
}

/// In the seconds after a round is won the players may still fire,
/// strike with the knife, take up and drop weapons, as in the game Arena
/// follows; the round's winner is what it was. Before the next round
/// begins (the freeze) they may not fire.
#[test]
fn a_round_won_leaves_its_seconds_to_fire_strike_take_up_and_drop() {
    let (mut s, me, other) = two_in_town();
    s.place(me, (0, 0), 0);
    s.fig[other].alive = false;
    let t = s.t;
    s.advance(t + 50);
    assert_eq!(s.phase, Phase::RoundEnd, "the last one standing won");
    let (winner, round) = (s.winner, s.round);
    let mut seq = 1;
    let mut input = |s: &mut State, make: &dyn Fn(u16, i64) -> Input| {
        seq += 1;
        let i = make(seq, s.t);
        s.input(me, i);
        let t = s.t;
        s.advance(t + 600);
    };
    // A weapon of its own to drop and take up again: a pistol, loaded.
    s.fig[me].secondary = weapons::PISTOL;
    s.fig[me].mag[1] = weapons::get(weapons::PISTOL).magazine;
    input(&mut s, &|seq, _| Input::Hand { seq, slot: 1 });
    assert_eq!(s.fig[me].weapon(), weapons::PISTOL);
    let mag = s.fig[me].mag[1];
    input(&mut s, &|seq, t| Input::Shot {
        seq,
        t,
        yaw: 0,
        pitch: 0,
        force: 0,
    });
    assert_eq!(s.fig[me].mag[1], mag - 1, "a shot after the round");
    input(&mut s, &|seq, _| Input::Drop { seq });
    let dropped = s
        .drops
        .iter()
        .find(|d| d.lies() && d.weapon == weapons::PISTOL && usize::from(d.by) == me);
    let id = dropped.expect("the pistol on the ground").id;
    assert_eq!(s.fig[me].secondary, weapons::NONE);
    input(&mut s, &|seq, _| Input::Pick { seq, id });
    assert_eq!(s.fig[me].secondary, weapons::PISTOL, "taken up again");
    input(&mut s, &|seq, _| Input::Hand { seq, slot: 2 });
    assert_eq!(s.fig[me].weapon(), weapons::KNIFE);
    let struck = s.fig[me].last_shot;
    input(&mut s, &|seq, t| Input::Shot {
        seq,
        t,
        yaw: 0,
        pitch: 0,
        force: FORCE,
    });
    assert!(s.fig[me].last_shot > struck, "a blow of the knife");
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(
        (s.winner, s.round),
        (winner, round),
        "the round as it was won"
    );
}

/// Within a freeze nobody fires: the seconds after a round are the
/// round's, and the freeze before a round is not. (This is the match's
/// first freeze; granskning 0072 holds the one after a round, from its
/// first millisecond: `review_0072_the_freeze_after_a_round_holds_fire_from_its_first_millisecond`.)
#[test]
fn nobody_fires_in_a_freeze() {
    let mut s = State::new();
    s.open(3);
    let a = s.join(b"Ett").unwrap();
    s.advance(FREEZE / 2);
    assert_eq!(s.phase, Phase::Freeze);
    s.fig[a].secondary = weapons::PISTOL;
    s.fig[a].hand = 1;
    s.fig[a].mag[1] = 5;
    s.fig[a].ready = 0;
    s.input(
        a,
        Input::Shot {
            seq: 1,
            t: s.t,
            yaw: 0,
            pitch: 0,
            force: 0,
        },
    );
    assert_eq!(s.fig[a].mag[1], 5);
    let _ = (DUCK, STAND);
}
