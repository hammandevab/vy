//! Arena 20: the sprint and its breath, the slide, and climbing onto an
//! edge with a jump.

use crate::geo::P;
use crate::geo::{self, Body, Ground, Solid, Want, DUCK, JUMP, M, MANTLE_SPEEDS, STAND, STEP};
use crate::maps::MAPS;
use crate::motion::{self, Motion, REST_MS, SLIDE_MS, SPRINT_SPEED, STAMINA, START_BREATH};
use crate::weapons::{self, KNIFE};
use crate::{mode, want_of, wire, Input, Phase, Setup, State, FREEZE};

const NEVER: i64 = i64::MAX;

fn staden() -> u8 {
    MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

/// A room on Staden with one person in it and no bots, the game on.
fn room() -> (State, usize) {
    let mut s = State::new();
    s.open(20);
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

fn go(seq: u16, t: i64, dir: u8, duck: bool, jump: bool, sprint: bool) -> Input {
    Input::Move {
        seq,
        t,
        dir,
        moving: true,
        walking: false,
        duck,
        jump,
        sprint,
        slide: duck,
    }
}

fn dist(a: P, b: P) -> i64 {
    let (dx, dy) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    crate::geo::isqrt(dx * dx + dy * dy)
}

/// A place on the map of `s` from which a figure with the knife runs
/// `ms` at a sprint the way `dir` says with nothing in its way, on the
/// ground: the first such of a grid over the map.
fn open_run(s: &State, dir: u8, ms: i64) -> P {
    let g = s.ground();
    let keys = want_of(KNIFE, dir, true, false, false, false);
    let m = Motion {
        sprint: true,
        ..Motion::REST
    };
    let w = m.want(0, KNIFE, keys);
    let want = i64::from(weapons::get(KNIFE).speed) * i64::from(SPRINT_SPEED) / 1000 * ms;
    let map = &MAPS[usize::from(s.map)];
    let step = 4 * M;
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
            x += step;
        }
        y += step;
    }
    panic!("no open run on {}", map.name);
}

/// A sprint goes 1.35 times as far as a run, and the breath goes down
/// one a ms while it lasts.
#[test]
fn a_sprint_is_faster_than_a_run_and_costs_breath() {
    let (mut s, me) = room();
    let p = open_run(&s, 64, 1_200);
    s.fig[me].primary = weapons::NONE;
    s.place_on(me, p, 0, 64 << 8);
    s.input(me, Input::Hand { seq: 1, slot: 2 });
    assert_eq!(s.fig[me].weapon(), KNIFE);
    let t = s.t;
    s.input(me, go(2, t, 64, false, false, false));
    s.advance(t + 500);
    let ran = dist(p, s.fig[me].body(s.t).p);
    s.place_on(me, p, 0, 64 << 8);
    let t = s.t;
    assert_eq!(s.fig[me].motion.stamina_at(t), STAMINA);
    s.input(me, go(3, t, 64, false, false, true));
    assert!(s.fig[me].motion.sprint);
    s.advance(t + 500);
    let sprinted = dist(p, s.fig[me].body(s.t).p);
    assert_eq!(ran, i64::from(weapons::get(KNIFE).speed) * 500);
    assert!(
        (sprinted - ran * 1_350 / 1_000).abs() <= 2_000,
        "{sprinted} against {ran}"
    );
    assert_eq!(s.fig[me].motion.stamina_at(s.t), STAMINA - 500);
}

/// The breath runs out: the sprint ends then by itself, at the very ms,
/// and the figure runs on at its running speed; the breath begins to
/// come back [`REST_MS`] later, one every two ms, and the sprint is not
/// begun again until there is some.
#[test]
fn the_sprint_ends_when_the_breath_does_and_the_breath_comes_back() {
    let (mut s, me) = room();
    let p = open_run(&s, 64, 1_200);
    s.place_on(me, p, 0, 64 << 8);
    let t = s.t;
    s.fig[me].motion = Motion {
        stamina: 600,
        since: t,
        ..Motion::REST
    };
    s.input(me, go(1, t, 64, false, false, true));
    assert_eq!(s.fig[me].motion.next_change(t), t + 600);
    s.advance(t + 599);
    assert!(s.fig[me].motion.sprint);
    s.advance(t + 600);
    // (The end of the breath is worked out from the last move, not kept.)
    let m = s.fig[me].motion.settled(s.t);
    assert!(!m.sprint, "{m:?}");
    assert_eq!((m.stamina, m.since), (0, t + 600));
    let run = weapons::get(KNIFE).speed;
    assert_eq!(
        s.fig[me].want.d[0].0.abs().max(s.fig[me].want.d[0].1.abs()),
        run
    );
    // Asked again at once: no breath, no sprint.
    let t2 = s.t + 100;
    s.advance(t2);
    s.input(me, go(2, t2, 64, false, false, true));
    assert!(!s.fig[me].motion.sprint);
    // The breath comes back after the rest.
    let back = t + 600 + REST_MS;
    assert_eq!(m.stamina_at(back), 0);
    assert_eq!(m.stamina_at(back + 2_000), 1_000);
    assert_eq!(m.stamina_at(back + 20_000), STAMINA);
    // And with enough of it the sprint begins.
    let t3 = back + 2 * i64::from(START_BREATH);
    s.advance(t3);
    s.place_on(me, p, 0, 64 << 8);
    s.fig[me].motion = m;
    s.input(me, go(3, s.t, 64, false, false, true));
    assert!(s.fig[me].motion.sprint);
}

/// Ducking in a sprint is a slide: low and fast the way the figure was
/// going, about five metres with the knife over 0.8 s, whatever the
/// keys ask meanwhile; then it ducks on as the keys ask.
#[test]
fn ducking_in_a_sprint_is_a_slide_that_goes_its_own_way() {
    let (mut s, me) = room();
    let p = open_run(&s, 64, 1_500);
    s.place_on(me, p, 0, 64 << 8);
    let t = s.t;
    s.input(me, go(1, t, 64, false, false, true));
    s.advance(t + 300);
    let at = s.fig[me].body(s.t).p;
    let t = s.t;
    s.input(me, go(2, t, 64, true, false, true));
    let m = s.fig[me].motion;
    assert_eq!((m.slide, m.sprint, m.slide_dir), (t, false, 64));
    // The keys turn the other way: the slide goes on its way.
    s.advance(t + 100);
    s.input(me, go(3, t + 100, 192, true, false, true));
    s.advance(t + SLIDE_MS);
    let b = s.fig[me].body(s.t);
    assert!(b.ducked);
    let slid = dist(at, b.p);
    let run = i64::from(weapons::get(KNIFE).speed);
    let want: i64 = motion::SLIDE
        .iter()
        .map(|&(ms, k)| ms * run * i64::from(k) / 1000)
        .sum();
    assert!(
        (slid - want).abs() <= 3 * M as i64 / 100,
        "{slid} of {want}"
    );
    assert!(
        slid > 45 * M as i64 / 10 && slid < 55 * M as i64 / 10,
        "{slid}"
    );
    // After it the figure ducks and goes the way its keys ask.
    assert_eq!(s.fig[me].motion.settled(s.t).slide, NEVER);
    let w = s.fig[me].want;
    assert!(w.duck);
    assert_eq!(w.d[1], want_of(KNIFE, 192, true, false, false, true).d[1]);
}

/// The room skips the ticks between what changes: sprints, slides and
/// breath that runs out give the same as every tick taken, in a room
/// with a player who does all of them over and over.
#[test]
fn sprints_and_slides_are_the_same_skipped_and_ticked() {
    let (base, me) = room();
    let mut a = base.clone();
    let mut b = base;
    let mut seq = 0u16;
    let mut dice = 77u64;
    let mut roll = |n: u64| {
        dice = dice
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (dice >> 33) % n
    };
    for _ in 0..400 {
        let next = a.t + 1 + roll(400) as i64;
        a.advance(next);
        b.advance_by_ticks(next);
        assert_eq!(a.fig[me].body(a.t), b.fig[me].body(b.t));
        assert_eq!(a.fig[me].motion, b.fig[me].motion);
        seq += 1;
        let back = roll(300) as i64;
        let input = go(
            seq,
            a.t - back,
            roll(256) as u8,
            roll(4) == 0,
            roll(6) == 0,
            roll(3) != 0,
        );
        a.input(me, input);
        b.input(me, input);
    }
    assert_eq!(a.fig[me].body(a.t), b.fig[me].body(b.t));
}

/// A plain ground of 20 m square with a crate `h` high, 2 m wide, whose
/// near face is 1 m north of the middle.
fn crate_of(h: i32) -> [Solid; 1] {
    [Solid {
        x0: -M,
        y0: M,
        x1: M,
        y1: 3 * M,
        z0: 0,
        z1: h,
        look: 0,
    }]
}

/// A figure running north from the middle that jumps half a metre in
/// front of the crate (its middle 0.9 m from the face): the speed its
/// jump begins with, and where it first stands on something again, or
/// where it is a second and a half later.
fn jump_at_crate(solids: &[Solid]) -> (i32, Body) {
    let g = Ground::plain(solids, 10 * M, 10 * M);
    let w = want_of(KNIFE, 0, true, false, false, false);
    let mut b = g.stand((0, M / 10), 0);
    let vz = g.leap_speed(&b, w.d[0]);
    g.leap(&mut b, w.d[0]);
    for _ in 0..1_500 {
        b = g.walk(b, &w, 1);
        if !b.air {
            break;
        }
    }
    (vz, b)
}

/// A jump against an edge between one and 1.9 metres over the feet
/// climbs onto it; a jump against a lower one is a jump, and against a
/// higher one too, which climbs nothing.
#[test]
fn a_jump_against_an_edge_climbs_onto_it() {
    for cm in [110, 130, 150, 170, 190] {
        let h = cm * M / 100;
        let (vz, b) = jump_at_crate(&crate_of(h));
        assert!(MANTLE_SPEEDS.contains(&vz), "{cm} cm: {vz}");
        assert_eq!((b.z, b.air), (h, false), "{cm} cm: {b:?}");
        assert!(b.p.1 > M, "{cm} cm: on top, {b:?}");
        // The slowest speed that does it.
        let k = MANTLE_SPEEDS.iter().position(|&v| v == vz).unwrap();
        if k > 0 {
            assert!(geo::rise(MANTLE_SPEEDS[k - 1]) < h - STEP / 2, "{cm} cm");
        }
    }
    // A low one is jumped over, as ever.
    let (vz, _) = jump_at_crate(&crate_of(60 * M / 100));
    assert_eq!(vz, JUMP);
    let (vz, b) = jump_at_crate(&crate_of(220 * M / 100));
    assert_eq!(vz, JUMP);
    assert_eq!(b.z, 0, "too high: {b:?}");
}

/// No climb where there is no room on top: a crate under a roof a
/// metre over it, and none for a figure that stands still.
#[test]
fn no_climb_without_room_on_top_or_without_going() {
    let h = 150 * M / 100;
    let mut solids = crate_of(h).to_vec();
    solids.push(Solid {
        x0: -2 * M,
        y0: M,
        x1: 2 * M,
        y1: 4 * M,
        z0: h + DUCK - M / 10,
        z1: h + DUCK + M,
        look: 0,
    });
    let (vz, _) = jump_at_crate(&solids);
    assert_eq!(vz, JUMP);
    let g = Ground::plain(&solids[..1], 10 * M, 10 * M);
    let mut b = g.stand((0, M / 10), 0);
    assert_eq!(g.leap_speed(&b, (0, 0)), JUMP);
    b.air = true;
    assert_eq!(g.leap_speed(&b, (0, 320)), JUMP);
}

/// In the room a player's jump against an edge climbs it; a bot's is a
/// jump as before.
#[test]
fn the_room_climbs_for_players_only() {
    let (mut s, me) = room();
    let g = s.ground();
    // An edge on the map a figure can run at from the south and climb.
    let map = &MAPS[usize::from(s.map)];
    let mut found = None;
    'all: for w in map.solids {
        let h = w.z1;
        if w.z0 > M / 2 || h <= 120 * M / 100 || h > 180 * M / 100 {
            continue;
        }
        let (cx, cy) = ((w.x0 + w.x1) / 2, (w.y0 + w.y1) / 2);
        for dir in [0u8, 64, 128, 192] {
            let d = want_of(KNIFE, dir, true, false, false, false).d[0];
            let back = |v: i32, lo: i32, hi: i32| -> i32 {
                if v > 0 {
                    lo - 9 * M / 10
                } else if v < 0 {
                    hi + 9 * M / 10
                } else {
                    (lo + hi) / 2
                }
            };
            let p = (back(d.0, w.x0, w.x1), back(d.1, w.y0, w.y1));
            let _ = (cx, cy);
            let b = g.stand(p, 0);
            if b.z == 0 && g.fits(p, 0, STAND) && g.leap_speed(&b, d) != JUMP {
                found = Some((p, h, dir));
                break 'all;
            }
        }
    }
    let (p, h, dir) = found.expect("an edge to climb on Staden");
    s.place_on(me, p, 0, 64 << 8);
    let t = s.t;
    s.input(me, go(1, t, dir, false, true, false));
    assert!(s.fig[me].b.vz > JUMP || s.fig[me].course().b.vz > JUMP);
    let mut on = false;
    for k in 1..=150 {
        s.advance(t + 10 * k);
        let b = s.fig[me].body(s.t);
        // (Up on it, or a step higher on what stands next to it.)
        if !b.air {
            on = b.z >= h && b.z <= h + STEP;
            break;
        }
    }
    assert!(on, "on the edge");
    // The same for a bot: a plain jump.
    s.fig[me].bot = true;
    s.place_on(me, p, 0, 64 << 8);
    let t = s.t;
    s.moved(me, t, (dir, true, false, false), true, false);
    assert_eq!(s.fig[me].course().b.vz, JUMP);
    assert!(!s.fig[me].sprint);
}

/// Raising the scope ends a sprint, as does taking a bike and being put
/// out; a sprint is never begun walking or with the scope up.
#[test]
fn the_scope_walking_and_the_end_stop_a_sprint() {
    let (mut s, me) = room();
    let p = open_run(&s, 64, 600);
    s.place_on(me, p, 0, 64 << 8);
    s.fig[me].primary = weapons::SNIPER;
    s.fig[me].mag[0] = 5;
    s.input(me, Input::Hand { seq: 1, slot: 0 });
    let t = s.t;
    s.input(me, go(2, t, 64, false, false, true));
    assert!(s.fig[me].motion.sprint);
    s.input(me, Input::Scope { seq: 3, on: true });
    assert!(s.fig[me].scoped);
    assert!(!s.fig[me].motion.sprint);
    s.input(me, go(4, s.t, 64, false, false, true));
    assert!(!s.fig[me].motion.sprint, "not with the scope up");
    s.input(me, Input::Scope { seq: 5, on: false });
    s.input(
        me,
        Input::Move {
            seq: 6,
            t: s.t,
            dir: 64,
            moving: true,
            walking: true,
            duck: false,
            jump: false,
            sprint: true,
            slide: false,
        },
    );
    assert!(!s.fig[me].motion.sprint, "not walking");
    s.input(me, go(7, s.t, 64, false, false, true));
    assert!(s.fig[me].motion.sprint);
}

/// A view carries every figure's breath and whether it sprints or
/// slides, and a move whether its player asks for a sprint.
#[test]
fn the_wire_carries_the_breath_and_the_sprint() {
    let (mut s, me) = room();
    let p = open_run(&s, 64, 600);
    s.place_on(me, p, 0, 64 << 8);
    let t = s.t;
    s.input(me, go(1, t, 64, false, false, true));
    s.advance(t + 200);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut buf);
    let world = wire::read_view(&buf[..n]).unwrap();
    let f = world.me().unwrap();
    assert_eq!(f.motion, s.fig[me].motion);
    assert!(f.sprint);
    let mut ask = [0u8; wire::MAX_ASK];
    let input = go(9, 1_000, 3, true, false, true);
    let n = wire::write_ask((0, 0), &[input], &mut ask);
    let mut got = Vec::new();
    assert!(wire::read_ask(&ask[..n], |i| {
        if matches!(i, Input::Move { .. }) {
            got.push(i)
        }
    }));
    assert_eq!(got, [input]);
}

/// What a slide wants is the room's and the page's alike, and a sprint
/// wants nothing when the keys want to stand.
#[test]
fn a_sprint_standing_still_goes_nowhere() {
    let m = Motion {
        sprint: true,
        ..Motion::REST
    };
    assert_eq!(m.want(0, KNIFE, Want::NOTHING), Want::NOTHING);
    let still = Motion::REST.take(
        0,
        motion::Ask {
            sprint: true,
            may: false,
            duck: false,
            pressed: false,
            may_slide: false,
            dir: 0,
        },
    );
    assert!(!still.sprint);
}
