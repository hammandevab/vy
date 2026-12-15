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

fn build(seq: u16, t: i64, on: bool) -> Input {
    Input::Build { seq, t, on }
}

/// The barricade at the town end of the north bridge on `s`'s map, by
/// its number and its place in the map's list.
fn north_bridge(s: &State) -> (usize, usize) {
    piece(s, look::BARRICADE, -62)
}

/// A player of the first team on the quay by the north bridge holds the
/// key: three seconds later the barricade stands, the room tells of it,
/// and it stops the player walking onto the bridge. Let go before then,
/// it is not built.
#[test]
fn a_player_builds_a_barricade_by_holding_the_key() {
    let (mut s, me) = room();
    assert_eq!(s.side(s.fig[me].team), 0, "the first team, at the west end");
    let (b, k) = north_bridge(&s);
    let bar = s.the_map().solids[k];
    s.place_on(me, at(-75, 140), 50 * M / 20, 16_384);
    assert_eq!(s.buildable(me).map(|(n, _)| n), Some(b));
    // Let go after a second: nothing.
    let t = s.t;
    s.input(me, build(1, t, true));
    s.advance(t + 1_000);
    s.input(me, build(2, s.t, false));
    s.advance(t + 4_000);
    assert!(s.gone & 1 << b != 0, "let go: not built");
    // Held for three seconds: built.
    let t = s.t;
    s.input(me, build(3, t, true));
    assert_eq!(s.fig[me].build, b as u8);
    s.advance(t + crate::BUILD_MS - 1);
    assert!(s.gone & 1 << b != 0, "not yet");
    s.advance(t + crate::BUILD_MS);
    assert!(s.gone & 1 << b == 0, "built");
    assert!(s
        .haps
        .iter()
        .any(|h| h.kind == hap::BUILT && h.a == b as u8 && h.b == me as u8));
    assert_eq!(s.fig[me].build, crate::NO_BUILD);
    // It stops the player going east onto the bridge.
    let t = s.t;
    s.input(
        me,
        Input::Move {
            seq: 4,
            t,
            dir: 64,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    s.advance(t + 2_000);
    let x = s.fig[me].body(s.t).p.0;
    assert!(
        x < bar.x0,
        "stopped by the barricade: {x} against {}",
        bar.x0
    );
}

/// Barricades are the defenders' at the start of a round: the other
/// team's half has none a player may build, none may be begun past
/// [`crate::BUILD_WINDOW`] into the round, and a shot ends a building.
#[test]
fn barricades_are_built_on_one_s_own_half_at_the_start_of_a_round() {
    let (mut s, me) = room();
    // The other half: the same place turned.
    s.place_on(me, at(75, -140), 50 * M / 20, 49_152);
    assert_eq!(s.buildable(me), None, "the other team's half");
    s.place_on(me, at(-75, 140), 50 * M / 20, 16_384);
    assert!(s.buildable(me).is_some());
    // A shot ends it.
    let t = s.t;
    s.input(me, build(1, t, true));
    s.advance(t + 500);
    s.input(
        me,
        Input::Shot {
            seq: 2,
            t: s.t,
            yaw: 0,
            pitch: 0,
            force: 0,
        },
    );
    assert_eq!(s.fig[me].build, crate::NO_BUILD);
    // Too late in the round.
    let late = s.round_t0 + FREEZE + crate::BUILD_WINDOW;
    s.advance(late);
    s.place_on(me, at(-75, 140), 50 * M / 20, 16_384);
    assert!(!s.may_build());
    assert_eq!(s.buildable(me), None);
}

/// Bots go where barricades may stand (none does when a round begins),
/// and one of the other team's built across a bot's way it blows up with
/// explosive and goes on, or goes another way (Arena 27: a shot barely
/// wears one): with every barricade of Kanalen built as each round's play
/// begins, and every bot with explosive, rounds of bots still end with a
/// side put out, and barricades are broken.
#[test]
fn bots_blow_up_barricades_across_their_way() {
    let mut s = State::new();
    s.open(7);
    s.join_with(
        b"Prov",
        Some(Setup {
            mode: mode::OUT,
            map: kanalen(),
            bots: 1,
            fill: true,
            takeover: false,
        }),
    )
    .unwrap();
    let me = s.fig.iter().position(|f| f.present && !f.bot).unwrap();
    let (mut rounds, mut by_time, mut broken) = (0, 0, 0);
    let mut seen = s.hap_seq;
    let mut round = 0;
    while rounds < 6 && s.t < 20 * 60_000 {
        let t = s.t + 100;
        s.advance(t);
        // The player stands aside in its yard, out of the game.
        s.fig[me].alive = false;
        if s.round != round && s.phase == Phase::Play {
            round = s.round;
            s.gone = 0;
            for i in 0..crate::SLOTS {
                if s.fig[i].present && s.fig[i].alive {
                    s.rewalk_for_tests(i);
                    s.fig[i].c4 = u8::from(s.fig[i].bot);
                }
            }
        }
        while seen != s.hap_seq {
            let h = s.haps[seen as usize % crate::HAPS];
            if h.kind == hap::BROKE && h.c == look::BARRICADE {
                broken += 1;
            }
            if h.kind == hap::ROUND {
                rounds += 1;
                by_time += u32::from(h.b == 1);
            }
            seen = seen.wrapping_add(1);
        }
    }
    assert_eq!(rounds, 6, "rounds in 20 minutes");
    assert!(broken >= 1, "{broken} barricades blown up");
    assert!(by_time <= 3, "{by_time} of 6 rounds ran out of time");
}

/// Varvet: a door in the boat hall's third doorway, and places for
/// barricades in its other two and in the tunnel into the dock. In the
/// zone game only the defenders build them, by the zones on their half.
#[test]
fn in_the_zone_game_the_defenders_build() {
    let mut s = State::new();
    s.open(22);
    let varvet = MAPS.iter().position(|m| m.name == "Varvet").unwrap() as u8;
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::ZONES,
                map: varvet,
                bots: 1,
                fill: false,
                takeover: false,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 2_000);
    let map = s.the_map();
    let count = |l: u8| {
        map.break_ids()
            .filter(|&(_, k)| map.solids[k].look == l)
            .count()
    };
    assert_eq!((count(look::DOOR), count(look::BARRICADE)), (2, 6));
    // Inside the hall on the defenders' half, a metre from its doorway.
    s.attack = 1 - s.fig[me].team;
    assert_eq!(s.side(s.fig[me].team), 1);
    s.place_on(me, at(345, 248), 0, 16_384);
    let (_, k) = s.buildable(me).expect("a defender at the doorway");
    assert_eq!(s.the_map().solids[k].look, look::BARRICADE);
    // The same place as an attacker: nothing.
    s.attack = s.fig[me].team;
    assert_eq!(s.buildable(me), None);
}

/// Those further from what broke or was built than [`crate::NEAR_CHANGE`]
/// keep their moves in flight (granskning 0095, fynd 4): that is safe
/// only while it is more than twice what the fastest figure goes in
/// [`crate::LAG`], and its half width. The fastest is a slide begun with
/// the fastest weapon in hand, or a bike.
#[test]
fn near_change_is_more_than_the_fastest_goes_twice_in_lag() {
    let run = crate::weapons::WEAPONS
        .iter()
        .map(|w| w.speed)
        .max()
        .unwrap();
    let slide = crate::motion::SLIDE
        .iter()
        .map(|&(_, k)| run * k / 1000)
        .max()
        .unwrap();
    let sprint = run * crate::motion::SPRINT_SPEED / 1000;
    let fastest = [slide, sprint, crate::weapons::BIKE_SPEED, run]
        .into_iter()
        .max()
        .unwrap();
    let far = 2 * i64::from(fastest) * crate::LAG + i64::from(crate::geo::FIGURE);
    assert!(
        far < i64::from(crate::NEAR_CHANGE),
        "{far} against {}",
        crate::NEAR_CHANGE
    );
}

/// Each square of a map's indexes knows what in its list can break
/// (granskning 0095, fynd 3): with that a square near nothing that is
/// gone is asked as fast as one where nothing is. Every index of every
/// map (the fine ones too where they are built, as in the room), and
/// Staden's, where nothing breaks.
#[test]
fn each_square_knows_what_in_it_can_break() {
    let mut tried = 0;
    for map in MAPS.iter() {
        let g = map.ground();
        let mut ixs = vec![map.index];
        if let Some(x) = map.indexes {
            ixs.extend([x.all, x.open]);
            ixs.extend(x.fine_all);
            ixs.extend(x.fine_open);
        }
        ixs.extend(g.fine);
        for ix in ixs {
            assert!(ix.masks_hold(g.breaks), "{}", map.name);
            tried += 1;
        }
    }
    // Three on each of the two maps that break, and Staden's.
    assert!(tried >= 7, "{tried}");
}
