//! Arena 9: figures in each other's way, and one on another's head.

use crate::*;
use geo::{DUCK, STAND};

/// A room with two players in it, in play, everyone else out and still.
fn room(seed: u64) -> (State, usize, usize) {
    let mut s = State::new();
    s.open(seed);
    let a = s.join(b"Ett").expect("a place");
    let b = s.join(b"Tva").expect("a place");
    s.advance(FREEZE + 10);
    assert_eq!(s.phase, Phase::Play);
    for j in 0..SLOTS {
        if j != a && j != b {
            s.fig[j].alive = false;
        }
        s.fig[j].mind.think_at = i64::MAX;
        s.fig[j].trigger = false;
    }
    (s, a, b)
}

/// A place on the level floor from which ten metres along y are free,
/// a metre to either side: the tests walk along y from three metres
/// before it. Outside the yards where the teams begin if the map has one
/// there: nobody stands on a head in a yard (granskning 0063, fynd 5).
fn open_place(s: &State) -> P {
    let ground = s.ground();
    let (hx, hy) = (ground.hx / M - 2, ground.hy / M - 2);
    for yards in [false, true] {
        for y in -hy..hy - 10 {
            for x in -hx..hx {
                let a = (x * M, (y + 3) * M);
                let flat = (0..=20).all(|k| {
                    (-2..=2).all(|dx| {
                        let p = (x * M + dx * M / 2, y * M + k * M / 2);
                        ground.fits(p, 0, STAND)
                            && ground.support(p, 0) == 0
                            && (yards || !ground.in_yard(p))
                    })
                });
                if flat {
                    return a;
                }
            }
        }
    }
    panic!("an open place");
}

/// The direction (256 to the turn) from `a` towards `b`.
fn towards(a: P, b: P) -> u8 {
    let yaw = trig::yaw_of(
        i64::from(b.0) - i64::from(a.0),
        i64::from(b.1) - i64::from(a.1),
    );
    (yaw.wrapping_add(128) >> 8) as u8
}

/// Figure `i` sets out in direction `dir` now, ducking or not, jumping
/// or not; or stands, with `dir` None.
fn go(s: &mut State, i: usize, dir: Option<u8>, duck: bool, jump: bool) {
    let t = s.t;
    s.moved(
        i,
        t,
        (dir.unwrap_or(0), dir.is_some(), false, duck),
        jump,
        false,
    );
}

/// How far apart two figures' middles are along the floor, the larger
/// of the two ways.
fn apart(s: &State, a: usize, b: usize) -> i32 {
    let (p, q) = (s.fig[a].pos(s.t), s.fig[b].pos(s.t));
    (p.0 - q.0).abs().max((p.1 - q.1).abs())
}

/// Middles of two figures that touch are this far apart.
const TOUCH: i32 = geo::FIGURE + BLOCK_HALF;

/// One that walks into another that stands stops at it, and still
/// stands there two seconds on; so does one walked into from behind, and
/// two that walk at each other stop where they meet.
#[test]
fn nobody_walks_through_another() {
    let (mut s, a, b) = room(1);
    let p = open_place(&s);
    s.place(a, (p.0, p.1 - 2 * M), 0);
    s.place(b, (p.0, p.1 + M), 0);
    let ahead = towards(s.fig[a].pos(s.t), s.fig[b].pos(s.t));
    go(&mut s, a, Some(ahead), false, false);
    s.advance(s.t + 2_000);
    let gap = apart(&s, a, b);
    assert!(gap >= TOUCH - 2, "walked into the other: {gap} apart");
    assert!(gap < TOUCH + M / 10, "stopped short: {gap} apart");
    assert!(s.fig[a].pos(s.t).1 < s.fig[b].pos(s.t).1, "went through");
    // At each other.
    s.place(a, (p.0, p.1 - 2 * M), 0);
    s.place(b, (p.0, p.1 + 2 * M), 0);
    go(&mut s, a, Some(ahead), false, false);
    go(&mut s, b, Some(ahead.wrapping_add(128)), false, false);
    s.advance(s.t + 2_000);
    let gap = apart(&s, a, b);
    assert!(gap >= TOUCH - 2, "walked into each other: {gap} apart");
    assert!(gap < TOUCH + M / 2, "stopped far apart: {gap}");
    assert!(s.fig[a].pos(s.t).1 < s.fig[b].pos(s.t).1, "went through");
    // The one ahead walks away, and the other follows on.
    go(&mut s, b, Some(ahead), false, false);
    let before = s.fig[a].pos(s.t);
    s.advance(s.t + 1_000);
    assert!(
        s.fig[a].pos(s.t).1 > before.1 + M,
        "the one behind follows on"
    );
}

/// One may stand on the head of another who ducks: it jumps up onto
/// it, stays there, is lifted with it when it stands up, and falls when
/// it walks away.
#[test]
fn one_stands_on_another_s_head() {
    let (mut s, a, b) = room(3);
    let p = open_place(&s);
    s.place(b, p, 0);
    go(&mut s, b, None, true, false);
    s.advance(s.t + 300);
    assert!(s.fig[b].body(s.t).ducked);
    s.place(a, (p.0, p.1 - 12 * M / 10), 0);
    let ahead = towards(s.fig[a].pos(s.t), p);
    go(&mut s, a, Some(ahead), false, true);
    s.advance(s.t + 450);
    go(&mut s, a, None, false, false);
    s.advance(s.t + 1_500);
    let (top, under) = (s.fig[a].body(s.t), s.fig[b].body(s.t));
    assert!(!top.air, "it stands");
    assert_eq!(top.z, under.z + DUCK, "on the head: {top:?}");
    // It stands up: up goes the other.
    go(&mut s, b, None, false, false);
    s.advance(s.t + 300);
    let (top, under) = (s.fig[a].body(s.t), s.fig[b].body(s.t));
    assert!(!under.ducked, "the one under stood up");
    assert_eq!(top.z, under.z + STAND, "lifted: {top:?}");
    s.advance(s.t + 2_000);
    assert_eq!(s.fig[a].body(s.t).z, STAND, "and stays up");
    // It walks away: down comes the other.
    go(&mut s, b, Some(ahead), false, false);
    s.advance(s.t + 2_000);
    let top = s.fig[a].body(s.t);
    assert_eq!(top.z, 0, "down on the floor: {top:?}");
    assert!(apart(&s, a, b) >= TOUCH - 2);
}

/// What a page reads of a course is what the room has: the others in
/// its way too.
#[test]
fn the_others_in_a_course_s_way_go_over_the_wire() {
    let (mut s, a, b) = room(3);
    let p = open_place(&s);
    s.place(a, (p.0, p.1 - M), 0);
    s.place(b, (p.0, p.1 + M), 0);
    go(&mut s, a, Some(towards((0, -M), (0, M))), false, false);
    s.advance(s.t + 50);
    assert!(s.fig[a].course().blocks.has(b), "b is in a's way");
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, a as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.fig[a].course, s.fig[a].course());
    // Walked by the page as the room walks it.
    let c = w.fig[a].course;
    let at = c.ground(&s.ground()).walk(c.b, &c.w, s.t - c.t);
    assert_eq!(at, s.fig[a].body(s.t));
}

/// A jump that ducks gets onto a crate a little higher than one that
/// does not ([`geo::TUCK`]).
#[test]
fn a_jump_that_ducks_reaches_higher() {
    // A jump lifts the feet a metre; a step more is still got onto.
    let high = M + geo::STEP + geo::TUCK / 2;
    let crate_ = [geo::Solid {
        x0: -M,
        y0: M,
        x1: M,
        y1: 9 * M,
        z0: 0,
        z1: high,
        look: 0,
    }];
    let ground = geo::Ground::plain(&crate_, 10 * M, 10 * M);
    let on = |duck_at: Option<i64>| {
        let mut b = ground.stand((0, 0), 0);
        b.jump();
        let go = geo::Want {
            d: [(0, 200); 2],
            duck: false,
        };
        let tuck = geo::Want { duck: true, ..go };
        let t = duck_at.unwrap_or(2_000);
        b = ground.walk(b, &go, t);
        b = ground.walk(b, &tuck, 2_000 - t);
        b
    };
    let plain = on(None);
    assert!(plain.z < high, "a plain jump stays below: {plain:?}");
    let ducked = on(Some(300));
    assert_eq!(ducked.z, high, "a jump that ducks gets up: {ducked:?}");
    assert!(!ducked.air);
}

/// Bots throw grenades of every kind in their rounds, as players do:
/// in a room of bots alone, a few a round.
#[test]
fn bots_throw_every_kind_of_grenade() {
    let setup = Setup {
        mode: mode::OUT,
        map: 0,
        bots: 1,
        fill: true,
        takeover: true,
    };
    let mut s = State::new();
    s.open(11);
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let mut seen = s.hap_seq;
    let (mut thrown, mut rounds) = ([0u32; nade::KINDS], 0u32);
    let mut now = 0;
    while rounds < 30 && now < 3_600_000 {
        now += 10;
        s.advance(now);
        if s.phase == Phase::Freeze {
            s.fig[a].alive = false;
            s.fig[a].hp = 0;
        }
        while seen != s.hap_seq {
            let h = s.haps[seen as usize % HAPS];
            seen = seen.wrapping_add(1);
            match h.kind {
                hap::ROUND => rounds += 1,
                hap::THROW => thrown[usize::from(h.b)] += 1,
                _ => {}
            }
        }
    }
    assert!(rounds >= 30);
    // Every kind they buy: napalm they do not (Arena 14: it is the
    // players', and a bot that bought it would change every match the
    // tests know).
    assert!(
        thrown[..usize::from(nade::FIRE)].iter().all(|&n| n > 0),
        "every kind: {thrown:?}"
    );
    assert_eq!(thrown[usize::from(nade::FIRE)], 0);
    let all: u32 = thrown.iter().sum();
    assert!(all >= rounds, "{all} grenades in {rounds} rounds");
}

/// A bot that has just lost sight of a foe sometimes fires where it was
/// on the chance it is still there; one that has just seen a foe
/// sometimes tries a shot before it has taken its aim.
#[test]
fn bots_take_chance_shots() {
    let (mut s, a, _) = room(4);
    let p = open_place(&s);
    let team = s.fig[a].team;
    let bot = (0..SLOTS)
        .find(|&j| s.fig[j].bot && s.fig[j].team != team)
        .unwrap();
    s.fig[bot].alive = true;
    s.fig[bot].hp = FULL;
    s.place(bot, (p.0, p.1 - 3 * M), 0);
    // (The clock stands: with a out, a round could end.)
    s.fig[a].alive = false;
    let mut sprayed = 0;
    for _ in 0..40 {
        let f = &mut s.fig[bot];
        f.trigger = false;
        f.mind.foe = NOBODY;
        f.mind.lead = (p.0, p.1 + 6 * M);
        f.mind.lead_t = s.t - 300;
        f.mag[1] = weapons::get(f.secondary).magazine;
        f.hand = 1;
        f.reload_end = i64::MAX;
        // (With a grenade it would throw that.)
        f.nades = [0; nade::KINDS];
        bot::think(&mut s, bot);
        sprayed += u32::from(s.fig[bot].trigger);
    }
    assert!(
        (5..35).contains(&sprayed),
        "fired where the foe was {sprayed} of 40 times"
    );
    // Just seen: not ready, yet now and then a shot.
    s.fig[a].alive = true;
    s.fig[a].hp = FULL;
    s.place(a, (p.0, p.1 + 5 * M), 32_768);
    let mut snapped = 0;
    for _ in 0..40 {
        let f = &mut s.fig[bot];
        f.trigger = false;
        f.yaw = 0;
        f.mind.foe = a as u8;
        f.mind.seen = s.t;
        bot::think(&mut s, bot);
        snapped += u32::from(s.fig[bot].trigger);
        s.fig[a].hp = FULL;
    }
    assert!(
        (2..30).contains(&snapped),
        "tried a shot {snapped} of 40 times"
    );
}
