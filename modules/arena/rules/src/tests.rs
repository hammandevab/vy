//! The rules held against themselves: the engine against the definition,
//! the walking rule against stepping, shots against plain geometry, and
//! the game's own promises (money, rounds, buying, lag).

use crate::geo::{self, Body, Ground, Solid, FIGURE, M, P};
use crate::shot::{self, Zone};
use crate::*;

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }
    fn step(&mut self, speed: i32) -> P {
        loop {
            let d = (
                self.between(-1000, 1000) as i32,
                self.between(-1000, 1000) as i32,
            );
            if d != (0, 0) {
                return geo::step_towards(d, speed);
            }
        }
    }
}

// ---- the maps --------------------------------------------------------------

/// Every map: its starting places fit a figure and are where the team
/// may buy; every spot is a square the teams can walk to, from every
/// starting place; the index of each names every solid a figure can meet
/// where it stands; and nobody in one team's yard sees into the other's.
#[test]
fn the_maps_are_open_where_they_have_to_be() {
    let mut dice = Dice(41);
    // (Where everyone is on their own there are no teams' places, and the
    // map is too large for the lattice: `tests7` holds those maps.)
    for map in maps::MAPS
        .iter()
        .filter(|m| !m.plays(mode::LAST) && !m.plays(mode::RACE))
    {
        let ground = map.ground();
        let mut nav = nav::Nav::new();
        nav.build(map);
        for team in 0..2u8 {
            for j in 0..5 {
                let p = map.spawn(team, j);
                let b = ground.stand(p, map.spawn_z);
                assert!(
                    ground.fits(p, b.z, geo::STAND),
                    "{}: spawn {team}/{j} {p:?}",
                    map.name
                );
                assert!(map.may_buy(team, p), "{}: spawn {team}/{j} buys", map.name);
                for s in 0..map.spot_count() {
                    assert!(
                        nav.distance(p, s) < nav::FAR,
                        "{}: spot {s} from spawn {team}/{j}",
                        map.name
                    );
                }
            }
        }
        for s in 0..map.spot_count() {
            let p = map.spot(s);
            let c = nav.cell(p).unwrap();
            assert!(nav.open(c), "{}: spot {s} {p:?}", map.name);
            assert!(
                ground.fits(p, nav.height(c), geo::STAND),
                "{}: spot {s} {p:?} at {}",
                map.name,
                nav.height(c)
            );
        }
        assert!(map.solids.len() > 60, "{}", map.name);
        // The bots' lattice holds the whole floor.
        let (w, h) = ((2 * map.hx / M) as usize, (2 * map.hy / M) as usize);
        assert!(w <= nav::SQUARES && h <= nav::SQUARES && w * h <= nav::CELLS);
        // The index leaves out nothing a figure can touch where it is.
        // (With what is gone as a round begins: no barricade, Arena 22.)
        let plain = Ground {
            breaks: map.breaks,
            gone: map.unbuilt(),
            ..Ground::plain(map.solids, map.hx, map.hy)
        };
        for _ in 0..4_000 {
            let p = (
                dice.between(-i64::from(map.hx), i64::from(map.hx)) as i32,
                dice.between(-i64::from(map.hy), i64::from(map.hy)) as i32,
            );
            let z = dice.between(0, 4 * i64::from(M)) as i32;
            assert_eq!(
                ground.support(p, z),
                plain.support(p, z),
                "{} {p:?}",
                map.name
            );
            assert_eq!(
                ground.fits(p, z, geo::STAND),
                plain.fits(p, z, geo::STAND),
                "{} {p:?} {z}",
                map.name
            );
        }
        // From where one team may buy, standing on the ground, nobody
        // sees the head of anyone where the other team may buy. (The
        // ground of the yard is where the team begins: on Skärgården its
        // home island, a metre up, Arena 31.)
        let (x0, y0, x1, y1) = map.buy;
        let lvl = map.spawn_z;
        let mut yard = Vec::new();
        let mut y = y0 + M / 2;
        while y < y1 {
            let mut x = x0 + M / 2;
            while x < x1 {
                if ground.fits((x, y), lvl, geo::STAND) && ground.support((x, y), lvl) == lvl {
                    yard.push((x, y));
                }
                x += M;
            }
            y += M;
        }
        assert!(yard.len() > 40, "{}: {} places", map.name, yard.len());
        for a in &yard {
            let eye = (i64::from(a.0), i64::from(a.1), i64::from(lvl) + shot::EYE);
            for b in &yard {
                let head = (
                    -i64::from(b.0),
                    -i64::from(b.1),
                    i64::from(lvl) + shot::UP.head,
                );
                assert!(
                    !shot::clear(&ground, eye, head),
                    "{}: {a:?} sees the other yard at {:?}",
                    map.name,
                    (-b.0, -b.1)
                );
            }
        }
    }
}

// ---- how figures move ------------------------------------------------------

/// A layout of the kinds of thing a ground has: walls, low walls, stairs,
/// blocks to stand on, things overhead at several heights.
fn layout(dice: &mut Dice) -> Vec<Solid> {
    let mut all: Vec<Solid> = Vec::new();
    let m = i64::from(M);
    for _ in 0..dice.between(1, 5) {
        let (w, h) = (
            dice.between(1, 60) as i32 * 2_000,
            dice.between(1, 60) as i32 * 2_000,
        );
        let (x0, y0) = match all.last().filter(|_| dice.below(2) == 0) {
            Some(last) => {
                let gap = if dice.below(3) == 0 {
                    0
                } else {
                    2 * FIGURE + dice.between(-300, 300) as i32
                };
                if dice.below(2) == 0 {
                    (last.x1 + gap, last.y0 + dice.between(-9, 9) as i32 * 1_000)
                } else {
                    (last.x0 + dice.between(-9, 9) as i32 * 1_000, last.y1 + gap)
                }
            }
            None => (
                dice.between(-6 * m, 6 * m) as i32,
                dice.between(-6 * m, 6 * m) as i32,
            ),
        };
        let quarter = M / 4;
        let (z0, z1) = match dice.below(8) {
            // A wall.
            0 | 1 => (0, 4 * M),
            // Something to stand on, or to duck behind.
            2 | 3 => (0, dice.between(1, 9) as i32 * quarter),
            // Over the head: of one standing, of one ducking, of neither.
            4 => (dice.between(5, 9) as i32 * quarter, 3 * M),
            5 => (dice.between(4, 14) as i32 * M / 8, 3 * M),
            // A slab in the air.
            6 => {
                let z = dice.between(2, 10) as i32 * quarter;
                (z, z + quarter)
            }
            // Thin and low: a step.
            _ => (0, dice.between(1, 3) as i32 * M / 8),
        };
        all.push(Solid {
            x0,
            y0,
            x1: x0 + w,
            y1: y0 + h,
            z0,
            z1,
            look: 0,
        });
        // A stair up to it, now and then.
        if z0 == 0 && z1 <= 2 * M && dice.below(2) == 0 {
            let steps = z1 / quarter;
            for k in 1..steps {
                all.push(Solid {
                    x0: x0 - (steps - k) * M / 2,
                    y0,
                    x1: x0 - (steps - k - 1) * M / 2,
                    y1: y0 + h,
                    z0: 0,
                    z1: k * quarter,
                    look: 0,
                });
            }
        }
    }
    all
}

/// What a step did, for counting that the test saw every kind.
#[derive(Default, Debug)]
struct Seen {
    up: u32,
    down: u32,
    fell: u32,
    landed: u32,
    high: u32,
    bumped: u32,
    ducked: u32,
    stood: u32,
    slid: u32,
    under: u32,
}

/// The heart of the engine: a run is what the steps say. For any solids,
/// any body and anything wanted of it, the steps [`Ground::run`] says are
/// alike are exactly those [`Ground::step`] takes, one by one; a walk by
/// runs ends where a walk by steps ends; and the index changes nothing.
#[test]
fn a_run_is_what_the_steps_say_among_any_solids() {
    let mut dice = Dice(8);
    let mut seen = Seen::default();
    let mut runs = 0u64;
    let mut steps = 0u64;
    for round in 0..1_500 {
        let solids = layout(&mut dice);
        let (hx, hy) = (16 * M, 12 * M);
        let ix = geo::index(&solids, hx, hy);
        let plain = Ground::plain(&solids, hx, hy);
        let ground = Ground {
            index: Some(&ix),
            ..plain
        };
        // A body somewhere it fits: near a solid more often than not.
        let w = solids[dice.below(solids.len() as u64) as usize];
        let p = (
            dice.between(i64::from(w.x0 - 2 * FIGURE), i64::from(w.x1 + 2 * FIGURE)) as i32,
            dice.between(i64::from(w.y0 - 2 * FIGURE), i64::from(w.y1 + 2 * FIGURE)) as i32,
        );
        let mut b = ground.stand(p, dice.between(0, 3 * i64::from(M)) as i32);
        if !ground.fits(b.p, b.z, geo::STAND) {
            b.ducked = true;
            if !ground.fits(b.p, b.z, geo::DUCK) {
                continue;
            }
        }
        let mut slow = b;
        let mut left = 4_000i64;
        // What it wants changes now and then, and it jumps now and then.
        let mut want = geo::Want::NOTHING;
        let mut change_at = 0;
        while left > 0 {
            if left <= change_at || change_at == 0 {
                let speed = [384, 346, 200, 0][dice.below(4) as usize];
                let d = if speed == 0 { (0, 0) } else { dice.step(speed) };
                want = geo::Want {
                    d: [d, geo::step_towards(d, speed * 450 / 1000)],
                    duck: dice.below(4) == 0,
                };
                if dice.below(3) == 0 {
                    b.jump();
                    slow.jump();
                }
                change_at = left - dice.between(1, 900);
            }
            // The index may end a run sooner, never later, and with the
            // same step.
            let run = ground.run(&b, &want);
            let whole = plain.run(&b, &want);
            assert!(
                run.n <= whole.n && (run.s, run.vz) == (whole.s, whole.vz),
                "round {round}: {run:?} with the index, {whole:?} without"
            );
            runs += 1;
            let n = run.n.min(left - change_at.max(0)).min(left);
            // Each of the run's steps, taken one by one.
            for k in 1..=n.min(3_000) {
                let before = slow;
                ground.step(&mut slow, &want);
                steps += 1;
                assert_eq!(
                    slow,
                    b.on(run.s, run.vz, k),
                    "round {round}: step {k} of a run of {} from {b:?} wanting {want:?} \
                     (before it {before:?}) among {solids:?}",
                    run.n
                );
            }
            if n > 3_000 {
                slow = b.on(run.s, run.vz, n);
            }
            b = b.on(run.s, run.vz, n);
            left -= n;
            if left == 0 || left <= change_at {
                continue;
            }
            // And the step after it, which is taken for itself.
            let before = b;
            ground.step(&mut b, &want);
            ground.step(&mut slow, &want);
            steps += 1;
            left -= 1;
            assert_eq!(b, slow);
            assert!(ground.fits(b.p, b.z, b.height()), "{b:?} among {solids:?}");
            seen.up += u32::from(!before.air && !b.air && b.z > before.z);
            seen.down += u32::from(!before.air && !b.air && b.z < before.z);
            seen.fell += u32::from(!before.air && b.air && before.vz == 0 && b.vz < 0);
            seen.landed += u32::from(before.air && !b.air);
            seen.high += u32::from(before.air && !b.air && b.z > 0);
            seen.bumped += u32::from(before.air && b.air && before.vz > 0 && b.vz == 0);
            seen.ducked += u32::from(!before.ducked && b.ducked);
            seen.stood += u32::from(before.ducked && !b.ducked);
            let d = want.d[usize::from(b.ducked)];
            let s = (b.p.0 - before.p.0, b.p.1 - before.p.1);
            seen.slid += u32::from(s != d && s != (0, 0));
            seen.under += u32::from(b.ducked && !want.duck && !ground.fits(b.p, b.z, geo::STAND));
        }
        // A walk by runs ends where a walk by steps ends.
        let start = b;
        let mut q = start;
        for _ in 0..600 {
            ground.step(&mut q, &want);
        }
        assert_eq!(ground.walk(start, &want, 600), q, "round {round}");
        assert_eq!(plain.walk(start, &want, 600), q, "round {round}");
    }
    for (what, n) in [
        ("stepped up", seen.up),
        ("stepped down", seen.down),
        ("fell off an edge", seen.fell),
        ("landed", seen.landed),
        ("landed on a solid", seen.high),
        ("met a roof", seen.bumped),
        ("ducked", seen.ducked),
        ("stood up", seen.stood),
        ("slid along a wall", seen.slid),
        ("stayed down under something", seen.under),
    ] {
        assert!(n >= 20, "{what}: {n} ({seen:?})");
    }
    // The runs are what makes the engine cheap: far fewer than steps.
    assert!(runs * 8 < steps, "{runs} runs for {steps} steps");
}

fn block(x0: i32, y0: i32, x1: i32, y1: i32, z0: i32, z1: i32) -> Solid {
    Solid {
        x0,
        y0,
        x1,
        y1,
        z0,
        z1,
        look: 0,
    }
}

/// The numbers a player feels: a jump rises a metre in 400 ms and is
/// down after 800; a stair of quarter metres is walked up; a crate of a
/// metre and a quarter is jumped onto and a wall of a metre and a half is
/// not; a beam a metre and a half up is ducked under, and under it
/// nobody stands up.
#[test]
fn a_figure_jumps_a_metre_walks_up_stairs_and_ducks_under_a_beam() {
    let cm = M / 100;
    let solids = [
        // A stair of four steps east of the middle, and a landing.
        block(2 * M, -M, 2 * M + 50 * cm, M, 0, 25 * cm),
        block(2 * M + 50 * cm, -M, 3 * M, M, 0, 50 * cm),
        block(3 * M, -M, 3 * M + 50 * cm, M, 0, 75 * cm),
        block(3 * M + 50 * cm, -M, 6 * M, M, 0, M),
        // A crate and a wall to the west.
        block(-3 * M, -M, -2 * M, M, 0, 125 * cm),
        block(-3 * M, 4 * M, -2 * M, 6 * M, 0, 150 * cm),
        // A beam to the north.
        block(-M, 3 * M, M, 4 * M, 150 * cm, 2 * M),
    ];
    let ground = Ground::plain(&solids, 12 * M, 12 * M);
    let stand = geo::Want::NOTHING;
    // A jump on the spot.
    let mut b = ground.stand((0, 0), 0);
    b.jump();
    assert_eq!(ground.walk(b, &stand, 400).z, M, "the top of a jump");
    assert!(ground.walk(b, &stand, 799).air);
    let down = ground.walk(b, &stand, 800);
    assert!(!down.air && down.z == 0, "{down:?}");
    // Up the stair at a run, without a jump.
    let east = geo::Want {
        d: [(384, 0), (173, 0)],
        duck: false,
    };
    let up = ground.walk(ground.stand((0, 0), 0), &east, 750);
    assert_eq!((up.z, up.air), (M, false), "{up:?}");
    assert!(up.p.0 > 4 * M && up.p.0 < 5 * M);
    // And off its end: a fall of a metre.
    let off = ground.walk(ground.stand((0, 0), 0), &east, 2_000);
    assert_eq!((off.z, off.air), (0, false), "{off:?}");
    assert!(off.p.0 > 6 * M);
    // Against the crate a walk stops; a jump gets onto it.
    let west = geo::Want {
        d: [(-384, 0), (-173, 0)],
        duck: false,
    };
    let stopped = ground.walk(ground.stand((0, 0), 0), &west, 6_000);
    let at_it = |x: i32| (-2 * M + FIGURE..-2 * M + FIGURE + 384).contains(&x);
    assert!(at_it(stopped.p.0) && stopped.z == 0, "{stopped:?}");
    let mut b = ground.stand((-M, 0), 0);
    b.jump();
    let on = ground.walk(b, &west, 560);
    assert_eq!((on.z, on.air), (125 * cm, false), "{on:?}");
    // The wall half a metre beside it is a quarter too high.
    let mut b = ground.stand((-M, 5 * M), 0);
    b.jump();
    let not = ground.walk(b, &west, 1_000);
    assert!(at_it(not.p.0) && not.z == 0 && !not.air, "{not:?}");
    // Under the beam: only ducking, and no standing up under it.
    let north = geo::Want {
        d: [(0, 384), (0, 173)],
        duck: false,
    };
    let kept = ground.walk(ground.stand((0, 0), 0), &north, 30_000);
    assert!(
        kept.p.1 <= 3 * M - FIGURE && kept.p.1 > 3 * M - FIGURE - 384,
        "a figure standing is stopped: {kept:?}"
    );
    let low = geo::Want {
        duck: true,
        ..north
    };
    let under = ground.walk(ground.stand((0, 0), 0), &low, 1_250);
    assert!(
        under.p.1 > 3 * M && under.p.1 < 4 * M && under.ducked,
        "{under:?}"
    );
    let still = ground.walk(under, &stand, 1_000);
    assert!(still.ducked, "no room to stand up");
    let through = ground.walk(under, &north, 10_000);
    assert!(
        !through.ducked && through.p.1 > 4 * M + FIGURE,
        "{through:?}"
    );
}

#[test]
fn a_solid_over_the_heads_stops_no_one() {
    let roof = [block(-M, -M, M, M, 2 * M, 3 * M)];
    let ground = Ground::plain(&roof, 10 * M, 10 * M);
    assert!(ground.fits((0, 0), 0, geo::STAND));
    // But a shot meets it.
    let d = trig::dir(0, 4_000);
    let t = shot::ray_ground(
        &ground,
        (0, -3 * i64::from(M), shot::EYE),
        d,
        100 * i64::from(M),
    );
    assert!(t.unwrap().units() < 5 * i64::from(M));
}

// ---- angles ----------------------------------------------------------------

#[test]
fn directions_have_their_length_and_their_angle() {
    assert_eq!(trig::sin(0), 0);
    assert_eq!(trig::sin(16_384), trig::ONE);
    assert_eq!(trig::sin(32_768), 0);
    assert_eq!(trig::sin(49_152), -trig::ONE);
    let mut dice = Dice(3);
    for _ in 0..5_000 {
        let yaw = dice.below(65_536) as u16;
        let pitch = dice.between(-15_000, 15_000) as i16;
        let (x, y, z) = trig::dir(yaw, pitch);
        let len = geo::isqrt(i64::from(x).pow(2) + i64::from(y).pow(2) + i64::from(z).pow(2));
        assert!(
            (len - i64::from(trig::ONE)).abs() <= 8,
            "{yaw} {pitch}: {len}"
        );
        let back = trig::yaw_of(i64::from(x), i64::from(y));
        let off = back.wrapping_sub(yaw) as i16;
        assert!(off.abs() <= 8 || pitch.abs() > 15_000, "{yaw}: {back}");
        let flat = geo::isqrt(i64::from(x).pow(2) + i64::from(y).pow(2));
        let p = trig::pitch_of(flat, i64::from(z));
        assert!((p - pitch).abs() <= 8, "{pitch}: {p}");
    }
}

// ---- shots -----------------------------------------------------------------

/// A body standing at `p` with its feet at `z`.
fn body(p: P, z: i32, ducked: bool) -> Body {
    Body {
        p,
        z,
        ducked,
        ..Body::REST
    }
}

#[test]
fn a_shot_meets_head_body_and_legs_where_they_are() {
    let m = i64::from(M);
    let eye = (0, 0, shot::EYE);
    for (z, ducked) in [(0, false), (0, true), (3 * M / 2, false), (M, true)] {
        let target = body((0, 10 * M), z, ducked);
        let k = shot::build(&target);
        let up = i64::from(z);
        // At the middle of its head: the head.
        let d = trig::dir(0, trig::pitch_of(10 * m, up + k.head - shot::EYE));
        let (t, zone) = shot::ray_figure(eye, d, &target).unwrap();
        assert_eq!(zone, Zone::Head, "{target:?}");
        let far = geo::isqrt((10 * m).pow(2) + (up + k.head - shot::EYE).pow(2));
        assert!((t.units() - (far - shot::HEAD_R)).abs() < m / 20);
        // At the chest, the stomach, the legs.
        for (h, want) in [
            ((k.stomach + k.top) / 2, Zone::Chest),
            ((k.legs + k.stomach) / 2, Zone::Stomach),
            (k.legs / 2, Zone::Legs),
        ] {
            let d = trig::dir(0, trig::pitch_of(10 * m, up + h - shot::EYE));
            assert_eq!(
                shot::ray_figure(eye, d, &target).unwrap().1,
                want,
                "{h} of {target:?}"
            );
        }
        // Over its head, and a little to the side of it, nothing.
        let d = trig::dir(
            0,
            trig::pitch_of(10 * m, up + k.head + 2 * shot::HEAD_R - shot::EYE),
        );
        assert!(shot::ray_figure(eye, d, &target).is_none(), "{target:?}");
        let d = trig::dir(
            trig::yaw_of(50 * m / 100, 10 * m),
            trig::pitch_of(10 * m, up + k.top / 2 - shot::EYE),
        );
        assert!(shot::ray_figure(eye, d, &target).is_none());
    }
    // Where a standing figure's head is, a ducking one has nothing.
    let d = trig::dir(0, trig::pitch_of(10 * m, shot::UP.head - shot::EYE));
    assert!(shot::ray_figure(eye, d, &body((0, 10 * M), 0, true)).is_none());
    // Behind the shooter is never hit.
    assert!(shot::ray_figure(eye, trig::dir(32_768, 0), &body((0, 10 * M), 0, false)).is_none());
}

#[test]
fn harm_follows_zone_armour_and_distance() {
    let rifle = weapons::get(weapons::RIFLE);
    let (hp, ar) = shot::harm(rifle, Zone::Head, 5 * i64::from(M), 0, false, 1000);
    assert!(
        hp >= 100,
        "a rifle kills with one shot to a bare head: {hp}"
    );
    assert_eq!(ar, 0);
    let (hp, _) = shot::harm(rifle, Zone::Head, 5 * i64::from(M), 100, true, 1000);
    assert!(hp >= 100, "and through a helmet: {hp}");
    let (hp, ar) = shot::harm(rifle, Zone::Chest, 5 * i64::from(M), 100, false, 1000);
    assert!(
        hp < 30 && ar > 0,
        "armour takes part of a body shot: {hp} {ar}"
    );
    let pistol = weapons::get(weapons::PISTOL);
    let (near, _) = shot::harm(pistol, Zone::Chest, 2 * i64::from(M), 0, false, 1000);
    let (far, _) = shot::harm(pistol, Zone::Chest, 40 * i64::from(M), 0, false, 1000);
    assert!(far < near, "{far} {near}");
    let sniper = weapons::get(weapons::SNIPER);
    let (hp, _) = shot::harm(sniper, Zone::Chest, 40 * i64::from(M), 100, true, 1000);
    assert!(hp >= 100, "the heavy rifle kills with one body shot: {hp}");
}

// ---- a room ----------------------------------------------------------------

fn room(seed: u64) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    // On Kanalen, as these were written (a seed opens Fabriken too since
    // Arena 28).
    s.map = 0;
    let me = s.join(b"Prov").unwrap();
    (s, me)
}

#[test]
fn a_room_fills_with_bots_and_begins_a_round() {
    let (mut s, me) = room(1);
    assert_eq!(s.present(), crate::SIDES);
    assert_eq!(s.people(), 1);
    assert_eq!(s.phase, Phase::Freeze);
    assert!(s.fig[me].alive);
    assert_eq!(s.fig[me].money, START_MONEY);
    assert_eq!(s.fig[me].weapon(), weapons::PISTOL);
    for team in 0..2 {
        assert_eq!(s.members(team), TEAM);
    }
    // Nobody walks in the freeze.
    s.input(
        me,
        Input::Move {
            seq: 1,
            t: 0,
            dir: 0,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    let p = s.fig[me].pos(s.t);
    s.advance(FREEZE - 10);
    assert_eq!(s.pos_at(me, s.t), p);
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    assert_ne!(s.pos_at(me, s.t), p, "and walks after it, still wanting to");
}

#[test]
fn buying_takes_money_and_gives_the_weapon() {
    let (mut s, me) = room(2);
    s.fig[me].money = 3_000;
    s.input(
        me,
        Input::Buy {
            seq: 1,
            item: weapons::RIFLE,
        },
    );
    assert_eq!(s.fig[me].primary, weapons::RIFLE);
    assert_eq!(s.fig[me].money, 300);
    assert_eq!(s.fig[me].mag[0], 30);
    assert_eq!(s.fig[me].weapon(), weapons::RIFLE);
    // The same number again does nothing; a dearer thing than the money
    // left is not bought.
    s.input(
        me,
        Input::Buy {
            seq: 1,
            item: gear::VEST,
        },
    );
    s.input(
        me,
        Input::Buy {
            seq: 2,
            item: gear::VEST_HELMET,
        },
    );
    assert_eq!(s.fig[me].armour, 0);
    s.fig[me].money = 700;
    s.input(
        me,
        Input::Buy {
            seq: 3,
            item: gear::VEST,
        },
    );
    assert_eq!((s.fig[me].armour, s.fig[me].money), (100, 50));
    // Past the buying time nothing is sold.
    s.advance(BUY_TIME + 1);
    s.fig[me].money = 5_000;
    s.input(
        me,
        Input::Buy {
            seq: 4,
            item: weapons::SNIPER,
        },
    );
    assert_eq!(s.fig[me].primary, weapons::RIFLE);
}

/// A player's shot is tested against where the other figure was when the
/// player saw it, up to [`LAG`] ms back.
#[test]
fn a_shot_meets_the_figure_where_it_was_when_fired() {
    let (mut s, me) = room(3);
    // Everyone else away; one foe placed in the open in front.
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    s.without_factions();
    let foe = (0..SLOTS)
        .find(|&j| s.fig[j].team != s.fig[me].team)
        .unwrap();
    for j in 0..SLOTS {
        if j != me && j != foe {
            s.fig[j].alive = false;
            s.fig[j].trigger = false;
        }
    }
    // Keep at least one of my team standing: me.
    let ground = s.ground();
    let mut spot = None;
    'find: for y in -15..15 {
        for x in -25..25 {
            let a = (x * M, y * M);
            let b = (x * M, (y + 6) * M);
            let eye_a = (i64::from(a.0), i64::from(a.1), shot::EYE);
            let eye_b = (i64::from(b.0), i64::from(b.1), shot::EYE);
            let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
            if flat(a) && flat(b) && shot::clear(&ground, eye_a, eye_b) {
                spot = Some((a, b));
                break 'find;
            }
        }
    }
    let (a, b) = spot.expect("an open stretch");
    s.place(me, a, 0);
    s.place(foe, b, 32_768);
    s.fig[foe].bot = false;
    s.fig[foe].armour = 0;
    // The foe walks sideways from now.
    let t0 = s.t;
    s.fig[foe].dir = 64;
    s.fig[foe].moving = true;
    s.rewalk(foe);
    s.advance(t0 + 200);
    // At t0 the foe stood straight ahead of me: a shot stamped then hits.
    let eye = s.eye_at(me, t0);
    let q = s.pos_at(foe, t0);
    assert_eq!(q, b);
    let yaw = trig::yaw_of(i64::from(q.0) - eye.0, i64::from(q.1) - eye.1);
    let flat = geo::isqrt((i64::from(q.0) - eye.0).pow(2) + (i64::from(q.1) - eye.1).pow(2));
    let pitch = trig::pitch_of(flat, shot::UP.head - shot::EYE);
    let before = s.hap_seq;
    s.input(
        me,
        Input::Shot {
            seq: 1,
            t: t0,
            yaw,
            pitch,
            force: 0,
        },
    );
    assert!(!s.fig[foe].alive, "a head shot at the pistol's distance");
    let out = (before..s.hap_seq).any(|k| s.haps[k as usize % HAPS].kind == hap::OUT);
    assert!(out);
    assert_eq!(s.fig[me].kills, 1);
    assert_eq!(
        s.fig[me].money,
        START_MONEY + weapons::get(weapons::PISTOL).reward
    );
    // And with nobody left on the foe's team the round is ours.
    s.advance(s.t + 1);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, s.fig[me].team);
}

#[test]
fn moves_reach_back_no_further_than_lag_allows() {
    let (mut s, me) = room(4);
    s.advance(FREEZE + 500);
    let t = s.t;
    let p0 = s.pos_at(me, t);
    s.input(
        me,
        Input::Move {
            seq: 1,
            t: t - 10_000,
            dir: 0,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    let p = s.fig[me].pos(s.t);
    let step = s.fig[me].speed();
    // At most LAG ms of walking at once.
    let moved = geo::isqrt(geo::dist2(p, p0));
    assert!(moved <= i64::from(step) * LAG + 1, "{moved}");
    // A move cannot reach back before the last one.
    s.advance(t + 100);
    s.input(
        me,
        Input::Move {
            seq: 2,
            t: t - 100,
            dir: 128,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    // Asked for 200 ms back, and taken from there: within LAG of the
    // room's moment and after the first move.
    assert_eq!(s.fig[me].settled, t - 100);
}

/// A page that stamps its shots closer than the weapon allows, or saves
/// them up and sends them at once, fires no faster than the weapon: each
/// shot is due an interval after the one before, and a stamp counts from
/// `LAG` ago at the earliest (granskning 0049, fynd 12).
#[test]
fn shots_are_no_faster_than_the_weapon_whatever_their_stamps() {
    let (mut s, me) = room(9);
    s.advance(FREEZE + 2_000);
    assert_eq!(s.phase, Phase::Play);
    for j in 0..SLOTS {
        if s.fig[j].team == s.fig[me].team && j != me {
            continue;
        }
        s.fig[j].trigger = false;
    }
    let interval = i64::from(weapons::get(weapons::PISTOL).interval);
    let shot = |s: &mut State, seq: u16, t: i64| {
        let before = s.fig[me].shots;
        s.input(
            me,
            Input::Shot {
                seq,
                t,
                yaw: 16_384,
                pitch: 3_000,
                force: 0,
            },
        );
        s.fig[me].shots != before
    };
    // Stamped 130 ms apart, sent as they are stamped: at most one in
    // every interval gets through.
    let start = s.t;
    let mut fired = 0;
    for k in 0..10 {
        s.advance(start + 130 * k);
        let t = s.t;
        fired += u32::from(shot(&mut s, k as u16 + 1, t));
    }
    let span = 130 * 9;
    assert!(
        i64::from(fired) <= span / interval + 1,
        "{fired} shots in {span} ms"
    );
    // A second of quiet, then eight shots stamped across it, sent at
    // once: only those inside the last LAG ms, an interval apart.
    s.fig[me].mag[1] = 20;
    s.advance(s.t + 1_000);
    let now = s.t;
    let mut fired = 0;
    for k in 0..8 {
        fired += u32::from(shot(&mut s, 100 + k, now - 1_000 + 125 * i64::from(k)));
    }
    assert!(
        i64::from(fired) <= LAG / interval + 1,
        "{fired} saved shots at once"
    );
}

type Moment = (Vec<Figure>, Vec<Hap>, u32, Phase, i64, u8, [u8; 2], u8, u64);

/// Everything of a room but its clock and its ways, which never change
/// within a match.
fn moment(s: &State) -> Moment {
    (
        s.fig.to_vec(),
        s.haps.to_vec(),
        s.hap_seq,
        s.phase,
        s.phase_end,
        s.round,
        s.score,
        s.winner,
        s.rng,
    )
}

/// The engine and the definition agree: the same inputs through
/// `advance` and through one `tick` per millisecond give the same room,
/// field for field, and every tick `next_event` says may be skipped
/// changes nothing.
#[test]
fn the_engine_and_the_definition_agree() {
    for seed in 0..4u64 {
        let (mut fast, me) = room(seed);
        let mut slow = fast.clone();
        let mut dice = Dice(seed ^ 77);
        let mut seq = 0u16;
        let mut now = 0i64;
        let end = 120_000 + 30_000 * seed as i64;
        while now < end {
            now += dice.between(1, 160);
            fast.advance(now);
            // The claim itself: skipped ticks are no-ops.
            while slow.t < now {
                let next = slow.next_event();
                if slow.t + 1 < next {
                    let before = moment(&slow);
                    slow.tick();
                    assert_eq!(
                        before,
                        moment(&slow),
                        "seed {seed}: tick {} changed the room",
                        slow.t
                    );
                } else {
                    slow.tick();
                }
            }
            assert_eq!(fast, slow, "seed {seed} at {now}");
            seq = seq.wrapping_add(1);
            let input = match dice.below(10) {
                0..=3 => Input::Move {
                    seq,
                    t: now - dice.between(0, 300),
                    dir: dice.below(256) as u8,
                    moving: dice.below(5) != 0,
                    walking: dice.below(6) == 0,
                    duck: dice.below(5) == 0,
                    jump: dice.below(3) == 0,
                    sprint: false,
                    slide: dice.below(5) == 0,
                },
                4..=6 => Input::Shot {
                    seq,
                    t: now - dice.between(0, 300),
                    yaw: dice.below(65_536) as u16,
                    pitch: dice.between(-2_000, 2_000) as i16,
                    force: 0,
                },
                7 => Input::Reload { seq },
                8 => Input::Hand {
                    seq,
                    slot: dice.below(3) as u8,
                },
                _ => Input::Buy {
                    seq,
                    item: [1u8, 3, 4, 5, 6, 100, 101][dice.below(7) as usize],
                },
            };
            fast.input(me, input);
            slow.input(me, input);
            fast.input(
                me,
                Input::Aim {
                    yaw: dice.below(65_536) as u16,
                    pitch: 0,
                },
            );
            slow.fig[me].yaw = fast.fig[me].yaw;
            slow.fig[me].pitch = fast.fig[me].pitch;
        }
        assert!(
            fast.round >= 2 || fast.matches >= 2,
            "seed {seed}: rounds were played: {} ({:?} until {}, now {}, standing {} {}, matches {}, score {:?})",
            fast.round,
            fast.phase,
            fast.phase_end,
            fast.t,
            fast.standing(0),
            fast.standing(1),
            fast.matches,
            fast.score
        );
    }
}

/// A whole match of bots alone with one player who stands still: rounds
/// end, money moves, and a match ends and the next map begins. And it
/// costs a few thousand ticks a minute, not sixty thousand.
#[test]
fn bots_play_matches_to_the_end() {
    let (mut s, _me) = room(11);
    let map = s.map;
    let mut ticks = 0u64;
    let mut kills = 0;
    let mut now = 0;
    while s.matches < 2 && now < 40 * 60_000 {
        now += 1_000;
        while s.t < now {
            let next = s.next_event();
            if next > now {
                s.t = now;
                break;
            }
            s.t = next - 1;
            s.tick();
            ticks += 1;
        }
        kills = s
            .fig
            .iter()
            .map(|f| u32::from(f.kills))
            .sum::<u32>()
            .max(kills);
    }
    assert!(s.matches >= 2, "a match ended: round {} at {now}", s.round);
    // The next map of the game: the same one while it has one map (since
    // Arena 19), another when it has more.
    assert_eq!(s.map, maps::next_for(s.setup.mode, map), "the next map");
    assert!(kills > 5, "bots fought: {kills}");
    let minutes = (now / 60_000).max(1) as u64;
    assert!(ticks / minutes < 25_000, "{ticks} ticks in {minutes} min");
}

#[test]
fn the_answer_reads_back_as_it_was_written() {
    let (mut s, me) = room(5);
    s.advance(FREEZE + 9_000);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut buf);
    assert!(n > 100 && n < 2_000, "{n}");
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.you, me as u8);
    assert_eq!(w.now, s.t);
    assert_eq!(w.phase, s.phase);
    for i in 0..SLOTS {
        let f = &s.fig[i];
        let v = &w.fig[i];
        assert_eq!(v.present, f.present);
        assert_eq!(v.course, f.course(), "{i}");
        assert_eq!(
            v.name(),
            core::str::from_utf8(&f.name[..usize::from(f.name_len)]).unwrap()
        );
        assert_eq!(v.alive(), f.alive);
        assert_eq!(v.team(), f.team);
    }
    assert!(wire::read_view(&buf[..n - 1]).is_none());
    // A question too.
    let inputs = [
        Input::Move {
            seq: 7,
            t: 1234,
            dir: 9,
            moving: true,
            walking: true,
            duck: true,
            jump: true,
            sprint: false,
            slide: true,
        },
        Input::Shot {
            seq: 8,
            t: 1300,
            yaw: 40_000,
            pitch: -300,
            force: 0,
        },
        Input::Buy { seq: 9, item: 101 },
    ];
    let mut q = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((5, -6), &inputs, &mut q);
    let mut got = Vec::new();
    assert!(wire::read_ask(&q[..n], |i| got.push(i)));
    assert_eq!(got[..3], inputs);
    assert_eq!(got[3], Input::Aim { yaw: 5, pitch: -6 });
}

#[test]
fn the_figure_walks_where_the_page_works_it_out() {
    // The page walks a figure from its course; so does the room. (On
    // the harbour, as before Arena 17 added a map and changed the map a
    // seed opens on. Where a bot walks into the figure its course is
    // worked out anew, and the page is sent the new one: the second
    // assertion.)
    let (mut s, me) = room(0);
    assert_eq!(s.map, 0);
    s.advance(FREEZE + 100);
    s.input(
        me,
        Input::Move {
            seq: 1,
            t: s.t,
            dir: 40,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    let c = s.fig[me].course();
    let later = s.t + 3_000;
    s.advance(later);
    let ground = s.ground();
    let c2 = s.fig[me].course();
    assert!(c2.t >= c.t);
    assert_eq!(ground.walk(c.b, &c.w, later - c.t), s.fig[me].body(later));
    assert_eq!(
        ground.walk(c2.b, &c2.w, later - c2.t),
        s.fig[me].body(later)
    );
}

/// A player jumps and ducks: the room takes the figure off the ground at
/// the moment the page stamped, a shot from the air strays far, one from
/// a duck less than one standing, and a ducking figure is not hit where
/// its head would have been.
#[test]
fn jumping_and_ducking_are_the_room_s_too() {
    let (mut s, me) = room(12);
    s.advance(FREEZE + 1);
    for j in 0..SLOTS {
        if j != me {
            s.fig[j].trigger = false;
            s.fig[j].mind.think_at = i64::MAX;
        }
    }
    let t0 = s.t;
    let z0 = s.fig[me].body(t0).z;
    let go = |seq: u16, t: i64, duck: bool, jump: bool| Input::Move {
        seq,
        t,
        dir: 0,
        moving: false,
        walking: false,
        duck,
        jump,
        sprint: false,
        slide: duck,
    };
    s.advance(t0 + 100);
    // Stamped 100 ms ago: it is 100 ms into the jump already.
    s.input(me, go(1, t0, false, true));
    let b = s.fig[me].body(s.t);
    assert!(b.air && b.z > z0 + M / 3, "{b:?}");
    let standing = weapons::spread(weapons::PISTOL, false, 0, 0, false, false);
    assert!(s.spread(me, s.t) > standing + 1_000);
    s.advance(t0 + 400);
    assert_eq!(s.fig[me].body(s.t).z, z0 + M);
    // A jump in the air is none.
    s.input(me, go(2, s.t, false, true));
    s.advance(t0 + 800);
    let b = s.fig[me].body(s.t);
    assert!(!b.air && b.z == z0, "{b:?}");
    assert_eq!(s.spread(me, s.t), standing);
    // Ducking: lower eye, tighter shots.
    s.input(me, go(3, s.t, true, false));
    s.advance(s.t + 5);
    assert!(s.fig[me].body(s.t).ducked);
    assert_eq!(s.eye_at(me, s.t).2, i64::from(z0) + shot::EYE_DUCKED);
    assert!(s.spread(me, s.t) < standing);
    // Where it was before it ducked, it was standing.
    assert!(!s.body_at(me, s.t - 50).ducked);
}
