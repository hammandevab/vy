//! Granskning 0095 (Arena 22): what breaks, the ground without it, and
//! the barricades, tried by someone who did not write them.

use crate::geo::{Body, Ground, Want, M, P, STAND};
use crate::maps::{look, MAPS};
use crate::{
    bot, mix, mode, nade, shot, Input, Phase, Setup, State, BUILD_MS, BUILD_REACH, FREEZE, LAG,
    NO_BUILD, SLOTS,
};

/// A tenth of a metre, as the maps are written along the floor.
const T: i32 = M / 10;
/// The quay of Kanalen, by the north bridge: 50 twentieths up.
const QUAY: i32 = 50 * M / 20;

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1).max(1) as u64) as i64
    }
}

fn kanalen() -> u8 {
    MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8
}

/// A room on Kanalen with `people` persons in it and no bots, the round
/// on: the first is of the first team, which begins at the west end.
fn room_of(people: usize) -> (State, usize) {
    let mut s = State::new();
    s.open(95);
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
    for k in 1..people {
        s.join(if k == 1 { b"Bo" } else { b"Cy" }).unwrap();
    }
    s.advance(FREEZE + 2_000);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.side(s.fig[me].team), 0);
    (s, me)
}

/// The number and the place in the list of the first solid of `l` on
/// the map of `s` whose box begins at `x0` (tenths of a metre).
fn piece(s: &State, l: u8, x0: i32) -> (usize, usize) {
    let map = s.the_map();
    map.break_ids()
        .find(|&(_, k)| map.solids[k].look == l && map.solids[k].x0 == x0 * T)
        .expect("the piece")
}

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn go(seq: u16, t: i64, dir: u8, moving: bool) -> Input {
    Input::Move {
        seq,
        t,
        dir,
        moving,
        walking: false,
        duck: false,
        jump: false,
        sprint: false,
        slide: false,
    }
}

fn build(seq: u16, t: i64, on: bool) -> Input {
    Input::Build { seq, t, on }
}

fn built(s: &State, b: usize) -> bool {
    s.gone & 1 << b == 0
}

/// How far a figure's middle, a metre over its feet, is from a box.
fn apart(s: &State, i: usize, k: usize) -> i64 {
    let w = s.the_map().solids[k];
    let b = s.fig[i].body(s.t);
    let off = |v: i64, lo: i32, hi: i32| (i64::from(lo) - v).max(v - i64::from(hi)).max(0);
    let (dx, dy, dz) = (
        off(i64::from(b.p.0), w.x0, w.x1),
        off(i64::from(b.p.1), w.y0, w.y1),
        off(i64::from(b.z) + i64::from(M), w.z0, w.z1),
    );
    crate::geo::isqrt(dx * dx + dy * dy + dz * dz)
}

// ---- Fynd 1: a build that waits has no end -------------------------------

/// A defender who stands in the opening and holds the key is not in the
/// way of itself for good: the room waits [`crate::BUILD_WAIT`] and asks
/// again, for as long as the key is held, and the time a barricade may
/// be begun in is not asked again (`State::built`). So a barricade can
/// be kept ready all round and slammed shut when the other team comes:
/// here a minute into the round, three times [`crate::BUILD_WINDOW`].
///
/// Efter granskningen: nobody begins where it stands in the way, and a
/// building that waits gives up after [`crate::BUILD_TRIES`] tries; so
/// the one kept in the way here is somebody else, as it may be.
#[test]
fn review_0095_a_barricade_held_back_by_its_builder_is_not_built_past_the_window() {
    let (mut s, me) = room_of(2);
    let other = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].present)
        .expect("the second");
    let (b, _) = piece(&s, look::BARRICADE, -62);
    // In the opening at the town end of the north bridge, it begins
    // nothing.
    s.place_on(me, at(-61, 140), QUAY, 16_384);
    let t = s.t;
    s.input(me, build(1, t, true));
    assert_eq!(s.fig[me].build, NO_BUILD, "begun in the opening");
    s.input(me, build(2, t, false));
    // From the quay, with the other in the opening, it does.
    s.place_on(other, at(-61, 140), QUAY, 16_384);
    s.place_on(me, at(-70, 140), QUAY, 16_384);
    let t = s.t;
    s.input(me, build(3, t, true));
    assert_eq!(s.fig[me].build, b as u8, "begun");
    let late = s.round_t0 + FREEZE + 60_000;
    s.advance(late);
    assert_eq!(s.phase, Phase::Play);
    assert!(!built(&s, b), "not while the other stands in the opening");
    assert_eq!(s.fig[me].build, NO_BUILD, "still building a minute on");
    // The other steps out, and the barricade is not built.
    s.place_on(other, at(-80, 140), QUAY, 16_384);
    s.advance(late + 600);
    assert!(
        !built(&s, b),
        "built {} s into the round, the window is {} s",
        (s.t - s.round_t0 - FREEZE) / 1_000,
        crate::BUILD_WINDOW / 1_000
    );
}

// ---- Fynd 2: bots shoot down their own team's barricades -------------------

/// A barricade the first team built at the town end of its north bridge,
/// and a bot of the same team whose way goes east over the bridge, with
/// no foe in sight: it stands and shoots the barricade down
/// (`bot::barricade_ahead` asks nothing of whose half it is on). The
/// places are at the ends of each team's own bridges, where its bots go
/// out, so a person's barricade lasts until the first bot of its own
/// team comes by.
#[test]
fn review_0095_a_bot_leaves_its_own_team_s_barricade_standing() {
    let mut s = State::new();
    s.open(7);
    let me = s
        .join_with(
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
    s.advance(FREEZE + 2_000);
    assert_eq!(s.phase, Phase::Play);
    let team = s.fig[me].team;
    assert_eq!(s.side(team), 0);
    let (b, k) = piece(&s, look::BARRICADE, -62);
    // The first team's barricade stands (as if its player built it).
    s.gone &= !(1 << b);
    let bar = s.the_map().solids[k];
    let j = (0..SLOTS)
        .find(|&j| s.fig[j].present && s.fig[j].bot && s.fig[j].alive && s.fig[j].team == team)
        .expect("a bot of the first team");
    // Two metres west of it on the quay, going east.
    s.place_on(j, at(-80, 140), QUAY, 16_384);
    s.fig[j].dir = 64;
    s.fig[j].moving = true;
    s.fig[j].mind.foe = crate::NOBODY;
    // Nobody of the other team stands, for the moment it thinks.
    let others: Vec<usize> = (0..SLOTS)
        .filter(|&g| s.fig[g].present && s.fig[g].alive && s.fig[g].team != team)
        .collect();
    for &g in &others {
        s.fig[g].alive = false;
    }
    bot::think(&mut s, j);
    for &g in &others {
        s.fig[g].alive = true;
    }
    let f = s.fig[j];
    let mid = (
        i64::from((bar.x0 + bar.x1) / 2),
        i64::from((bar.y0 + bar.y1) / 2),
    );
    let eye = f.body(s.t).p;
    let aim = crate::trig::yaw_of(mid.0 - i64::from(eye.0), mid.1 - i64::from(eye.1));
    let at_it = (i32::from(f.yaw.wrapping_sub(aim) as i16)).abs() < 1_000;
    assert!(
        !(f.trigger && at_it),
        "a bot of the team that built it fires at the barricade (yaw {}, the barricade at {aim})",
        f.yaw
    );
}

// ---- Fynd 4: a break anywhere holds back every player's move in flight -----

/// A player walks south along the quay by the north bridge, and lets go
/// of the key 100 ms before the room hears of it, as a page 100 ms away
/// does. In one room nothing happens meanwhile; in the other a gate 31 m
/// off, in the court by the south culvert, is blown in. `ground_changed`
/// starts every figure afresh from the break and no move reaches back
/// past it (`settled`), so there the stop is taken 100 ms late and the
/// player stands half a metre further on than the page showed.
#[test]
fn review_0095_a_door_broken_far_off_does_not_hold_back_a_move_in_flight() {
    let (mut a, me) = room_of(1);
    a.place_on(me, at(-75, 100), QUAY, 32_768);
    let t0 = a.t;
    a.input(me, go(1, t0, 128, true));
    a.advance(t0 + 1_000);
    let walked = i64::from(at(-75, 100).1 - a.fig[me].body(a.t).p.1);
    assert!(walked > i64::from(2 * M), "it walks: {walked}");
    let mut b = a.clone();
    let (door, k) = piece(&b, look::DOOR, -232);
    let gate = b.the_map().solids[k];
    let mid = (
        i64::from((gate.x0 + gate.x1) / 2),
        i64::from((gate.y0 + gate.y1) / 2),
        i64::from((gate.z0 + gate.z1) / 2),
    );
    b.burst_walls(mid, nade::HE_REACH);
    assert!(b.gone & 1 << door != 0, "the gate is gone");
    let t = a.t;
    a.input(me, go(2, t - 100, 128, false));
    b.input(me, go(2, t - 100, 128, false));
    a.advance(t + 500);
    b.advance(t + 500);
    let (pa, pb) = (a.fig[me].body(a.t).p, b.fig[me].body(b.t).p);
    assert_eq!(
        pa,
        pb,
        "{} mm apart, for a gate 31 m off",
        (i64::from(pb.1) - i64::from(pa.1)).abs() * 1_000 / i64::from(M)
    );
}

// ---- Fynd 7: a blade stuck in a figure splits the door behind it ------------

/// A knife's blow that lands in a foe standing before a gate stops in the
/// foe (it goes through nothing), and still takes its three times out of
/// the gate behind (`fire`: what it stopped in is the wall, not the
/// figure). The same holds for a pellet of the shotgun, which stops in
/// the first figure.
#[test]
fn review_0095_a_blow_that_lands_in_a_figure_leaves_the_door_behind_it_whole() {
    let (mut s, me) = room_of(2);
    let foe = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].present)
        .expect("the other");
    assert!(s.foes(me, foe));
    let (door, _) = piece(&s, look::DOOR, -232);
    // The gate's west face is at x = −23.0 m, y from −23 to −19 m.
    s.place_on(me, at(-216, -210), 0, 49_152);
    s.place_on(foe, at(-224, -210), 0, 16_384);
    let t = s.t;
    s.input(me, Input::Hand { seq: 1, slot: 2 });
    s.advance(t + 1_000);
    assert_eq!(s.fig[me].weapon(), crate::weapons::KNIFE);
    let hp = s.fig[foe].hp;
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq: 2,
            t,
            yaw: 49_152,
            pitch: 0,
            force: 0,
        },
    );
    assert!(s.fig[foe].hp < hp, "the blow lands in the foe");
    assert_eq!(s.wear[door], 0, "and the gate behind it takes harm");
}

// ---- Fynd 8: walking off does not stop a building ----------------------------

/// Notes and EXEMPEL.md: whoever goes more than a metre and a half from
/// the place stops building. The room asks only when the three seconds
/// are up: one who walks six metres off and back within them builds,
/// and the page shows the bar filling all the while.
#[test]
fn review_0095_a_builder_who_walks_off_stops_building() {
    let (mut s, me) = room_of(1);
    let (b, k) = piece(&s, look::BARRICADE, -62);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    let t = s.t;
    s.input(me, build(1, t, true));
    s.input(me, go(2, t, 192, true));
    s.advance(t + 1_200);
    let off = apart(&s, me, k);
    assert!(off > 2 * i64::from(BUILD_REACH), "{off} off");
    assert_eq!(
        s.fig[me].build,
        NO_BUILD,
        "still building {} m from the place",
        off / i64::from(M)
    );
    let _ = b;
}

// ---- What holds ---------------------------------------------------------

/// The ground of a map with any of what breaks gone or standing, through
/// [`Ground::without`] (the index without barricades while none is built,
/// the one with them otherwise), answers as the same ground asked through
/// the index of all and as a ground without any index: where a figure
/// stands and fits, where a walk ends, what a shot crosses and whether a
/// line is clear. Everything gone, nothing gone, some barricades built,
/// a door broken, both.
#[test]
fn review_0095_the_ground_answers_alike_whatever_is_gone_and_whichever_index() {
    let mut dice = Dice(0x0095_0001);
    let mut tried = 0;
    for (k, map) in MAPS.iter().enumerate() {
        if map.unbuilt() == 0 {
            continue;
        }
        let breaks: Vec<(usize, usize)> = map.break_ids().collect();
        let doors = breaks
            .iter()
            .filter(|&&(_, id)| map.solids[id].look != look::BARRICADE)
            .fold(0u64, |m, &(b, _)| m | 1 << b);
        let one_built = map.unbuilt() & (map.unbuilt() - 1);
        let first_door = doors & doors.wrapping_neg();
        let all = breaks.iter().fold(0u64, |m, &(b, _)| m | 1 << b);
        for gone in [
            map.unbuilt(),
            0,
            one_built,
            map.unbuilt() | first_door,
            one_built | first_door,
            all,
            doors,
        ] {
            let quick = map.ground().without(gone);
            let wide = Ground {
                index: Some(map.index),
                fine: None,
                indexes: None,
                open: 0,
                ..quick
            };
            let plain = Ground {
                index: None,
                fine: None,
                indexes: None,
                open: 0,
                ..quick
            };
            assert_eq!(
                quick.index.map(|i| i as *const _),
                Some(if gone & map.unbuilt() == map.unbuilt() {
                    map.indexes.unwrap().open as *const _
                } else {
                    map.index as *const _
                }),
                "map {k}: the index of the ground with {gone:#x} gone"
            );
            // Near what breaks, where it matters, and anywhere.
            for n in 0..600 {
                let near = breaks[n % breaks.len()].1;
                let w = map.solids[near];
                let p: P = if n % 3 == 0 {
                    (
                        dice.between(-i64::from(map.hx), i64::from(map.hx)) as i32,
                        dice.between(-i64::from(map.hy), i64::from(map.hy)) as i32,
                    )
                } else {
                    (
                        dice.between(i64::from(w.x0 - 3 * M), i64::from(w.x1 + 3 * M)) as i32,
                        dice.between(i64::from(w.y0 - 3 * M), i64::from(w.y1 + 3 * M)) as i32,
                    )
                };
                let z = [0, w.z0, w.z0 + M / 2][n % 3];
                for g in [&wide, &plain] {
                    assert_eq!(quick.support(p, z), g.support(p, z), "support at {p:?}");
                    assert_eq!(
                        quick.fits(p, z, STAND),
                        g.fits(p, z, STAND),
                        "fits at {p:?}"
                    );
                }
                // A walk of a second from where it can stand.
                let body = quick.stand(p, z);
                if quick.fits(body.p, body.z, STAND) {
                    let yaw = (dice.next() % 256) as u8;
                    let step = crate::step_of(yaw, 260);
                    let want = Want {
                        d: [step, step],
                        duck: false,
                    };
                    let a: Body = quick.walk(body, &want, 1_000);
                    assert_eq!(a, wide.walk(body, &want, 1_000), "walk from {p:?}");
                    assert_eq!(a, plain.walk(body, &want, 1_000), "walk from {p:?}");
                }
                // A shot along the floor at eye height, through the piece.
                let eye = (i64::from(p.0), i64::from(p.1), i64::from(w.z0 + 3 * M / 2));
                let to = (
                    i64::from((w.x0 + w.x1) / 2) + dice.between(-i64::from(M), i64::from(M)),
                    i64::from((w.y0 + w.y1) / 2) + dice.between(-i64::from(M), i64::from(M)),
                    i64::from((w.z0 + w.z1) / 2),
                );
                let (dx, dy, dz) = (to.0 - eye.0, to.1 - eye.1, to.2 - eye.2);
                let long = crate::geo::isqrt(dx * dx + dy * dy + dz * dz).max(1);
                let one = i64::from(crate::trig::ONE);
                let d = (
                    (dx * one / long) as i32,
                    (dy * one / long) as i32,
                    (dz * one / long) as i32,
                );
                let reach = 40 * i64::from(M);
                let c = shot::crossings(&quick, eye, d, reach);
                for g in [&wide, &plain] {
                    let o = shot::crossings(g, eye, d, reach);
                    assert_eq!(c.n, o.n, "crossings from {eye:?}");
                    for i in 0..c.n {
                        assert_eq!(c.id[i], o.id[i]);
                        assert!(c.solid[i].0.le(o.solid[i].0) && o.solid[i].0.le(c.solid[i].0));
                    }
                    assert_eq!(
                        shot::clear(&quick, eye, to),
                        shot::clear(g, eye, to),
                        "clear from {eye:?}"
                    );
                    assert_eq!(
                        shot::ray_ground(&quick, eye, d, reach).map(|f| f.units()),
                        shot::ray_ground(g, eye, d, reach).map(|f| f.units())
                    );
                }
                for &(b, id) in &breaks {
                    assert_eq!(quick.present(id), gone & 1 << b == 0);
                }
                tried += 1;
            }
        }
    }
    assert!(tried >= 2 * 7 * 600, "{tried}");
}

/// Two of a team hold the key at the same place: one barricade is built,
/// once, by whoever began first, and the other's building ends with it.
/// A builder who dies stops building; a building stamped [`LAG`] or more
/// before the room hears of it is done at most that much sooner.
#[test]
fn review_0095_two_builders_build_once_and_an_early_stamp_gains_at_most_lag() {
    let (mut s, me) = room_of(3);
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].present && s.fig[j].team == s.fig[me].team)
        .expect("one of the same team");
    let (b, k) = piece(&s, look::BARRICADE, -62);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    s.place_on(mate, at(-75, 150), QUAY, 16_384);
    let t = s.t;
    s.input(me, build(1, t, true));
    s.input(mate, build(1, t - 2 * LAG, true));
    assert_eq!((s.fig[me].build, s.fig[mate].build), (b as u8, b as u8));
    // The mate's stamp counts from LAG ago at the earliest.
    assert_eq!(s.fig[mate].build_t0, t - LAG);
    s.advance(t - LAG + BUILD_MS - 1);
    assert!(!built(&s, b));
    s.advance(t - LAG + BUILD_MS);
    assert!(built(&s, b), "the mate's, LAG sooner");
    s.advance(t + BUILD_MS);
    assert_eq!(s.fig[me].build, NO_BUILD, "the other's ends with it");
    let builts = s
        .haps
        .iter()
        .filter(|h| h.kind == crate::hap::BUILT && h.a == b as u8)
        .count();
    assert_eq!(builts, 1);
    assert!(apart(&s, me, k) <= i64::from(BUILD_REACH));
    // On the south bridge: one who dies while building builds nothing.
    let (south, _) = s
        .the_map()
        .break_ids()
        .find(|&(_, id)| {
            let w = s.the_map().solids[id];
            w.look == look::BARRICADE && w.x0 == -62 * T && w.y0 < 0
        })
        .unwrap();
    s.place_on(me, at(-75, -140), QUAY, 16_384);
    let t = s.t;
    s.input(me, build(2, t, true));
    assert_eq!(s.fig[me].build, south as u8);
    s.advance(t + 1_000);
    s.fig[me].alive = false;
    s.fig[me].hp = 0;
    s.advance(t + BUILD_MS + 10);
    assert!(!built(&s, south), "the dead build nothing");
    assert_eq!(s.fig[me].build, NO_BUILD);
}

/// The engine without ticks is the definition through a building, a
/// barricade built and a gate blown in: a room of bots on Kanalen run by
/// [`State::advance`] and by [`State::advance_by_ticks`] is the same room
/// every tenth of a second, and both build and break.
#[test]
fn review_0095_the_engine_is_the_definition_through_a_build_and_a_break() {
    let mut slow = State::new();
    slow.open(9);
    let me = slow
        .join_with(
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
    slow.advance(FREEZE + 500);
    assert_eq!(slow.phase, Phase::Play);
    slow.place_on(me, at(-75, 140), QUAY, 16_384);
    let mut fast = slow.clone();
    let (b, _) = piece(&slow, look::BARRICADE, -62);
    let (door, k) = piece(&slow, look::DOOR, -232);
    let gate = slow.the_map().solids[k];
    let mid = (
        i64::from((gate.x0 + gate.x1) / 2),
        i64::from((gate.y0 + gate.y1) / 2),
        i64::from((gate.z0 + gate.z1) / 2),
    );
    let t0 = slow.t;
    for s in [&mut slow, &mut fast] {
        s.input(me, build(1, t0 - 30, true));
    }
    let mut t = t0;
    let (mut was_built, mut broke) = (false, false);
    while t < t0 + 12_000 {
        t += 100;
        slow.advance_by_ticks(t);
        fast.advance(t);
        if t == t0 + 6_000 {
            for s in [&mut slow, &mut fast] {
                s.burst_walls(mid, nade::HE_REACH);
            }
        }
        assert_eq!(slow, fast, "at {t}");
        was_built |= built(&slow, b);
        broke |= slow.gone & 1 << door != 0;
    }
    assert!(was_built && broke);
}
