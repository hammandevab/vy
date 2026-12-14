//! Arena 22: what breaks (doors, thin walls of plaster, barricades) and
//! the ground without what is gone.

use crate::geo::{M, P};
use crate::maps::{look, MAPS};
use crate::{hap, mode, nade, wire, Input, Phase, Setup, State, FREEZE};

/// A tenth of a metre, as the maps are written.
const T: i32 = M / 10;

fn kanalen() -> u8 {
    MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8
}

/// A room on Kanalen with one person in it and no bots, the round on.
fn room() -> (State, usize) {
    let mut s = State::new();
    s.open(22);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::OUT,
                map: kanalen(),
                bots: 1,
                fill: false,
                takeover: false,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 2_000);
    assert_eq!(s.phase, Phase::Play);
    (s, me)
}

/// The number and the place in the list of the first solid of `look` on
/// the map of `s` whose box begins at `x0` (in tenths of a metre).
fn piece(s: &State, l: u8, x0: i32) -> (usize, usize) {
    let map = s.the_map();
    map.break_ids()
        .find(|&(_, k)| map.solids[k].look == l && map.solids[k].x0 == x0 * T)
        .expect("the piece")
}

fn west(seq: u16, t: i64) -> Input {
    Input::Move {
        seq,
        t,
        dir: 192,
        moving: true,
        walking: false,
        duck: false,
        jump: false,
        sprint: false,
        slide: false,
    }
}

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

/// Kanalen has a gate where each culvert comes into its court, a thin
/// wall of plaster across an alley, and three places for barricades on
/// each side: none of them is built when a round begins, and the ground
/// has none of them. The bots' ways go through all of them.
#[test]
fn barricades_are_not_there_until_built() {
    let (s, _) = room();
    let map = s.the_map();
    let count = |l: u8| {
        map.break_ids()
            .filter(|&(_, k)| map.solids[k].look == l)
            .count()
    };
    assert_eq!(
        (
            count(look::DOOR),
            count(look::PANEL),
            count(look::BARRICADE)
        ),
        (2, 2, 6)
    );
    assert_eq!(s.gone, map.unbuilt());
    assert_eq!(s.gone.count_ones(), 6);
    let g = s.ground();
    for (b, k) in map.break_ids() {
        let barricade = map.solids[k].look == look::BARRICADE;
        assert_eq!(g.present(k), !barricade, "number {b}");
        assert_eq!(s.wear[b], 0);
    }
}

/// A gate of boards stops a figure that walks into it. Shot at with the
/// pistol it is worn down shot by shot and breaks: the room tells of it
/// (`hap::BROKE`), the ground has it no more, and the figure walks
/// through where it stood.
#[test]
fn a_gate_breaks_under_shots_and_lets_one_through() {
    let (mut s, me) = room();
    let (b, k) = piece(&s, look::DOOR, -232);
    let gate = s.the_map().solids[k];
    s.place_on(me, at(-200, -210), 0, 49_152);
    let t = s.t;
    s.input(me, west(1, t));
    s.advance(t + 1_500);
    let x = s.fig[me].body(s.t).p.0;
    assert!(x > gate.x1, "stopped by the gate: {x} against {}", gate.x1);
    // Stand still and shoot it.
    s.input(
        me,
        Input::Move {
            seq: 2,
            t: s.t,
            dir: 192,
            moving: false,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    let mut seq = 3;
    let mut shots = 0;
    while s.gone & 1 << b == 0 && shots < 40 {
        let t = s.t + 400;
        s.advance(t);
        s.input(
            me,
            Input::Shot {
                seq,
                t,
                yaw: 49_152,
                pitch: 0,
                force: 0,
            },
        );
        seq += 1;
        shots += 1;
        if s.fig[me].mag[1] == 0 {
            s.input(me, Input::Reload { seq });
            seq += 1;
            s.advance(s.t + 3_000);
        }
    }
    assert!(s.gone & 1 << b != 0, "broken after {shots} shots");
    assert!((5..=20).contains(&shots), "{shots} shots");
    assert!(s
        .haps
        .iter()
        .any(|h| h.kind == hap::BROKE && h.a == b as u8));
    assert!(!s.ground().present(k));
    let t = s.t;
    s.input(me, west(seq, t));
    s.advance(t + 1_500);
    let x = s.fig[me].body(s.t).p.0;
    assert!(x < gate.x0, "through where the gate stood: {x}");
}

/// A grenade that bursts by a gate and a wall of plaster breaks both: they
/// take all of [`crate::WALL_BURST`] within two metres. One that bursts
/// farther off wears them down a part.
#[test]
fn a_grenade_breaks_what_breaks_near_it() {
    let (mut s, _) = room();
    let (b, k) = piece(&s, look::PANEL, -240);
    let wall = s.the_map().solids[k];
    let mid = |w: &crate::geo::Solid| {
        (
            i64::from((w.x0 + w.x1) / 2),
            i64::from((w.y0 + w.y1) / 2),
            i64::from((w.z0 + w.z1) / 2),
        )
    };
    // Five metres north of it: a part.
    let o = mid(&wall);
    s.burst_walls((o.0, o.1 + i64::from(5 * M), o.2), nade::HE_REACH);
    assert!(s.wear[b] > 0 && s.gone & 1 << b == 0, "{}", s.wear[b]);
    // A metre off: gone.
    s.burst_walls((o.0, o.1 + i64::from(M), o.2), nade::HE_REACH);
    assert!(s.gone & 1 << b != 0);
}

/// Napalm burns a gate of boards in some seconds, and leaves a wall of
/// plaster standing.
#[test]
fn napalm_burns_wood_and_not_plaster() {
    let (mut s, _) = room();
    let (door, k) = piece(&s, look::DOOR, -232);
    let gate = s.the_map().solids[k];
    let foot = ((gate.x0 + gate.x1) / 2 + M, (gate.y0 + gate.y1) / 2, 0);
    let mut beats = 0;
    while s.gone & 1 << door == 0 && beats < 100 {
        s.burn_walls(foot);
        beats += 1;
    }
    let seconds = beats as i64 * nade::FIRE_BEAT;
    assert!((3_000..=7_000).contains(&seconds), "{seconds} ms");
    let (panel, k) = piece(&s, look::PANEL, -240);
    let wall = s.the_map().solids[k];
    for _ in 0..100 {
        s.burn_walls((
            (wall.x0 + wall.x1) / 2,
            (wall.y0 + wall.y1) / 2 + M,
            wall.z0,
        ));
    }
    assert_eq!((s.wear[panel], s.gone & 1 << panel), (0, 0));
}

/// The answer says what is gone and how worn each is; a new round makes
/// all whole again and takes the barricades away.
#[test]
fn the_answer_says_what_is_gone_and_a_round_mends_it() {
    let (mut s, me) = room();
    let (b, k) = piece(&s, look::DOOR, -232);
    let most = look::breaks(look::DOOR).unwrap();
    s.wear[b] = most / 2;
    let (p, _) = piece(&s, look::PANEL, -240);
    s.gone |= 1 << p;
    let mut out = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut out);
    let w = wire::read_view(&out[..n]).unwrap();
    assert_eq!(w.gone, s.gone);
    assert_eq!(w.wear[b], 127);
    assert!(!s
        .ground()
        .present(s.the_map().break_ids().find(|&(x, _)| x == p).unwrap().1));
    let _ = k;
    s.start_round();
    assert_eq!(s.gone, s.the_map().unbuilt());
    assert!(s.wear.iter().all(|&w| w == 0));
}
