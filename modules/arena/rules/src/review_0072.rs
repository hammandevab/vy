//! Granskning 0072 (Arena 11): runs at windows, walls, roofs and stairs,
//! what they cost, the windows of Byn, and the seconds after a round.
//! (On Staden's since Arena 19, when Byn was taken away: its rows of
//! houses have the windows, the tables, the doorways and the stairs
//! Byn's houses had.)
//!
//! Written by the reviewer of PR 24, who did not write the code. A test
//! that is red on the branch as reviewed is ignored and names its finding
//! in `docs/reviews/0072-arena-11.md`.

use crate::geo::{self, Body, Ground, Solid, Want, DUCK, FIGURE, M, P, STAND, STEP, TUCK};
use crate::*;

/// Staden's ground as the room has it (with its fine index where the
/// rules are built with one, as `cargo test --workspace` builds them),
/// and its number.
fn town() -> (u8, Ground<'static>) {
    let k = maps::MAPS
        .iter()
        .position(|m| m.name == "Staden")
        .expect("the map Staden") as u8;
    (k, maps::get(k).ground())
}

/// A walk one [`Ground::step`] a millisecond: the definition.
fn stepped(g: &Ground<'_>, mut b: Body, w: &Want, ms: i64) -> Body {
    for _ in 0..ms {
        g.step(&mut b, w);
    }
    b
}

/// Every run of a walk of `ms` checked against the steps it stands for,
/// one by one, and the step after each; the first that is not, said.
fn runs_are_steps(g: &Ground<'_>, mut b: Body, w: &Want, ms: i64) -> Result<u32, String> {
    let (mut left, mut runs) = (ms, 0);
    let mut slow = b;
    while left > 0 {
        let run = g.run(&b, w);
        runs += 1;
        let n = run.n.min(left);
        for k in 1..=n.min(5_000) {
            let before = slow;
            g.step(&mut slow, w);
            if slow != b.on(run.s, run.vz, k) {
                return Err(format!(
                    "step {k} of a run of {} from {b:?} wanting {w:?}: the step from \
                     {before:?} gives {slow:?}, the run {:?}",
                    run.n,
                    b.on(run.s, run.vz, k)
                ));
            }
        }
        if n > 5_000 {
            slow = b.on(run.s, run.vz, n);
        }
        b = b.on(run.s, run.vz, n);
        left -= n;
        if left == 0 {
            break;
        }
        g.step(&mut b, w);
        g.step(&mut slow, w);
        left -= 1;
        if b != slow {
            return Err(format!("the step after a run: {b:?} and {slow:?}"));
        }
    }
    Ok(runs)
}

/// The runs of a walk of `ms` that are one or two steps long: each is a
/// question of the ground for a millisecond or two, which a page asks
/// again every frame for every millisecond since the room's last word
/// (`client::walk_among`).
fn short_runs(g: &Ground<'_>, mut b: Body, w: &Want, ms: i64) -> u32 {
    let (mut left, mut short) = (ms, 0);
    while left > 0 {
        let r = g.run(&b, w);
        short += u32::from(r.n <= 2 && left > 2);
        let k = r.n.min(left);
        b = b.on(r.s, r.vz, k);
        left -= k;
        if left == 0 {
            break;
        }
        g.step(&mut b, w);
        left -= 1;
    }
    short
}

/// Dice that are the same every run.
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
    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

// ---- a run is what the steps say ---------------------------------------------

/// On every map, as the room has it and as a page has it (no fine
/// index): a figure somewhere near a solid runs at it in any direction,
/// walking or running, ducking or not, for 0.4 s, then jumps, ducking in
/// the air or not and letting the duck go at any moment. Every run of the
/// jump is the steps it stands for, and the two grounds walk the same.
/// (Green; run once with ten times as many places, green too.)
#[test]
fn review_0072_runs_are_steps_where_figures_jump_at_walls_on_every_map() {
    let mut dice = Dice(72);
    let mut bad = Vec::new();
    for map in maps::MAPS.iter() {
        let g = map.ground();
        let page = Ground { fine: None, ..g };
        let mut tries = 0;
        while tries < 1_500 {
            let w = g.solids[dice.below(g.solids.len() as u64) as usize];
            let reach = i64::from(2 * FIGURE);
            let p = (
                dice.between(i64::from(w.x0) - reach, i64::from(w.x1) + reach) as i32,
                dice.between(i64::from(w.y0) - reach, i64::from(w.y1) + reach) as i32,
            );
            let mut b = g.stand(p, dice.between(0, 6 * i64::from(M)) as i32);
            if !g.fits(b.p, b.z, STAND) {
                b.ducked = true;
                if !g.fits(b.p, b.z, DUCK) {
                    continue;
                }
            }
            tries += 1;
            let dir = dice.below(256) as u8;
            let walking = dice.one_in(4);
            let duck = dice.one_in(3);
            let go = want_of(0, dir, true, walking, false, b.ducked);
            b = g.walk(b, &go, 400);
            b.jump();
            let let_go = if duck && dice.one_in(2) {
                dice.between(1, 600)
            } else {
                1_200
            };
            let tuck = Want { duck, ..go };
            let plain = Want { duck: false, ..go };
            let what = format!(
                "{} from {b:?} dir {dir} walking {walking} duck {duck} let go {let_go}",
                map.name
            );
            for (name, ground) in [("room", &g), ("page", &page)] {
                if let Err(e) = runs_are_steps(ground, b, &tuck, let_go) {
                    bad.push(format!("{name}: {what}: {e}"));
                }
            }
            let mid = g.walk(b, &tuck, let_go);
            if let Err(e) = runs_are_steps(&g, mid, &plain, 1_200 - let_go) {
                bad.push(format!("room, let go: {what}: {e}"));
            }
            if page.walk(mid, &plain, 1_200 - let_go) != g.walk(mid, &plain, 1_200 - let_go) {
                bad.push(format!("page and room: {what}"));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// A wall with a window in it, as the generator of
/// [`review_0072_runs_are_steps_at_windows_walls_and_roofs`] makes them:
/// the sill and the lintel at heights about those at which a figure,
/// standing, ducking or tucked in the air, only just fits; now and then
/// a wall across at one side of it (a corner), a ceiling over one side,
/// a crate under the window.
fn window_layout(dice: &mut Dice) -> (Vec<Solid>, (i32, i32, i32, i32)) {
    let mut all = Vec::new();
    let thick = [M / 5, 3 * M / 10, 2 * M / 5][dice.below(3) as usize];
    let width = [4 * M / 5, M, 6 * M / 5, 8 * M / 5, 2 * M][dice.below(5) as usize];
    let a = dice.between(-i64::from(M), i64::from(M)) as i32;
    let near = |dice: &mut Dice, v: i32| v + dice.between(-2, 2) as i32;
    let sill = match dice.below(6) {
        0 => 0,
        1 => near(dice, STEP),
        2 => near(dice, 2 * STEP),
        3 => 9 * M / 10,
        4 => near(dice, M),
        _ => dice.between(1, 2 * i64::from(M)) as i32,
    };
    let room = match dice.below(8) {
        0 => near(dice, DUCK),
        1 => near(dice, DUCK + TUCK),
        2 => 13 * M / 10,
        3 => 12 * M / 10,
        4 => near(dice, STAND),
        5 => near(dice, STAND - STEP),
        6 => near(dice, DUCK + STEP),
        _ => dice.between(i64::from(M), 2 * i64::from(STAND)) as i32,
    };
    let lintel = sill + room.max(1);
    let top = lintel + 6 * M / 10;
    let wall = |x0: i32, x1: i32, z0: i32, z1: i32| Solid {
        x0,
        y0: 0,
        x1,
        y1: thick,
        z0,
        z1,
        look: 0,
    };
    all.push(wall(-5 * M, a, 0, top));
    all.push(wall(a + width, 5 * M, 0, top));
    if sill > 0 {
        all.push(wall(a, a + width, 0, sill));
    }
    all.push(wall(a, a + width, lintel, top));
    if dice.one_in(3) {
        // A wall across, at one side of the window or a little off it.
        let x = if dice.one_in(2) { a } else { a + width }
            + dice.between(-i64::from(M), i64::from(M)) as i32;
        let (y0, y1) = if dice.one_in(2) {
            (-3 * M, 0)
        } else {
            (thick, 3 * M)
        };
        all.push(Solid {
            x0: x - M / 5,
            y0,
            x1: x,
            y1,
            z0: 0,
            z1: top,
            look: 0,
        });
    }
    if dice.one_in(3) {
        // A ceiling over one side, about the height of a head.
        let z0 = match dice.below(4) {
            0 => near(dice, STAND),
            1 => near(dice, STAND + M),
            2 => near(dice, lintel),
            _ => dice.between(i64::from(DUCK), 3 * i64::from(M)) as i32,
        };
        let (y0, y1) = if dice.one_in(2) {
            (-3 * M, thick)
        } else {
            (0, 3 * M)
        };
        all.push(Solid {
            x0: -5 * M,
            y0,
            x1: 5 * M,
            y1,
            z0,
            z1: z0 + M / 5,
            look: 0,
        });
    }
    if dice.one_in(3) {
        // A crate under the window, on one side.
        let h = [STEP, 2 * STEP, M / 2, 3 * M / 4, sill][dice.below(5) as usize].max(1);
        let (y0, y1) = if dice.one_in(2) {
            (-M, 0)
        } else {
            (thick, thick + M)
        };
        all.push(Solid {
            x0: a,
            y0,
            x1: a + width,
            y1,
            z0: 0,
            z1: h,
            look: 0,
        });
    }
    (all, (a, width, thick, sill))
}

/// The heart of the engine at what this branch changed: for any wall
/// with a window, a corner, a ceiling or a crate about it, a figure on
/// either side of it, on the ground or in the air at any height and
/// speed, standing, ducking, ducking in the air and letting it go,
/// going straight at the wall, at a slant or along it, the steps a run
/// says are alike are those [`Ground::step`] takes one by one; with and
/// without a fine index and with another figure in the way. (Green: no
/// such run was found; run once with ten times as many rounds, green
/// too.)
#[test]
fn review_0072_runs_are_steps_at_windows_walls_and_roofs() {
    let mut dice = Dice(7_200);
    let (mut rounds, mut runs, mut steps, mut stood_in_air, mut slid_in_air) =
        (0, 0u64, 0u64, 0u32, 0u32);
    let (hx, hy) = (8 * M, 8 * M);
    while rounds < 2_500 {
        let (mut solids, (a, width, thick, sill)) = window_layout(&mut dice);
        // Another figure, now and then, in the window or beside it.
        let other = dice.one_in(4).then(|| {
            let x = dice.between(i64::from(a), i64::from(a + width)) as i32;
            let y = if dice.one_in(2) {
                -FIGURE - 1
            } else {
                thick + FIGURE + 1
            };
            Solid {
                x0: x - FIGURE,
                y0: y - FIGURE,
                x1: x + FIGURE,
                y1: y + FIGURE,
                z0: 0,
                z1: STAND,
                look: 0,
            }
        });
        if let (Some(o), true) = (other, dice.one_in(2)) {
            solids.push(o);
        }
        let leaked: &'static [Solid] = Box::leak(solids.clone().into_boxed_slice());
        let ix = geo::index(leaked, hx, hy);
        let fx = geo::fine(leaked, hx, hy);
        let plain = Ground::plain(leaked, hx, hy);
        let page = Ground {
            index: Some(&ix),
            ..plain
        };
        let room = Ground {
            fine: Some(fx),
            ..page
        };
        let extra: Vec<Solid> = other.into_iter().collect();
        let crowd = page.with(&extra);
        // A body about the window: in front of it, behind it, on its
        // sill, at any height, ducking or not, in the air or not.
        let x = dice.between(i64::from(a - M), i64::from(a + width + M)) as i32;
        let y = match dice.below(3) {
            0 => -(dice.between(i64::from(FIGURE), 2 * i64::from(M)) as i32),
            1 => thick + dice.between(i64::from(FIGURE), 2 * i64::from(M)) as i32,
            _ => dice.between(0, i64::from(thick)) as i32,
        };
        let mut b = page.stand(
            (x, y),
            dice.between(0, i64::from(sill) + i64::from(M)) as i32,
        );
        b.ducked = dice.one_in(3);
        if dice.one_in(2) {
            b.air = true;
            b.z = match dice.below(4) {
                0 => b.z,
                1 => sill + dice.between(-2, 2) as i32,
                2 => sill - TUCK + dice.between(-2, 2) as i32,
                _ => b.z + dice.between(0, 2 * i64::from(M)) as i32,
            }
            .max(0);
            b.vz = match dice.below(6) {
                0 => geo::JUMP,
                1 => 0,
                2 => -geo::FALL / 2,
                3 => geo::FASTEST_FALL,
                4 => dice.between(-1, 1) as i32,
                _ => dice.between(i64::from(geo::FASTEST_FALL), i64::from(geo::JUMP)) as i32,
            };
            b.beat = dice.between(1, i64::from(geo::BEAT)) as u8;
        }
        if !page.fits(b.p, b.z, b.height()) || !crowd.fits(b.p, b.z, b.height()) {
            continue;
        }
        // In the air on the floor with no speed: no step makes such a body
        // (a roof that stops a jump there lands it in the same step).
        if b.air && b.z == 0 && b.vz == 0 {
            continue;
        }
        rounds += 1;
        let mut left = 1_500i64;
        while left > 0 {
            let toward = if b.p.1 < 0 { 1 } else { -1 };
            let d = match dice.below(5) {
                0 => (0, toward),
                1 => (dice.between(-1000, 1000) as i32, toward * 1000),
                2 => (
                    dice.between(-1000, 1000) as i32,
                    toward * dice.between(1, 300) as i32,
                ),
                3 => (
                    dice.between(-1000, 1000) as i32,
                    dice.between(-1000, 1000) as i32,
                ),
                _ => (0, 0),
            };
            let speed = [384, 250, 110, 37, 1][dice.below(5) as usize];
            let want = Want {
                d: [
                    geo::step_towards(d, speed),
                    geo::step_towards(d, speed * 450 / 1000),
                ],
                duck: dice.one_in(2),
            };
            if dice.one_in(3) {
                b.jump();
            }
            if b.air && b.z == 0 && b.vz == 0 {
                break;
            }
            let span = dice.between(1, 600).min(left);
            stood_in_air += u32::from(b.air && b.ducked && !want.duck);
            for (what, g) in [
                ("page", &page),
                ("room", &room),
                ("plain", &plain),
                ("crowd", &crowd),
            ] {
                if let Err(e) = runs_are_steps(g, b, &want, span) {
                    panic!("round {rounds} ({what}) among {solids:?}: {e}");
                }
            }
            let start = b;
            let after = stepped(&page, start, &want, span);
            for g in [&room, &plain] {
                assert_eq!(
                    g.walk(start, &want, span),
                    after,
                    "round {rounds} among {solids:?}"
                );
            }
            let mut q = start;
            let mut left_here = span;
            while left_here > 0 {
                let r = page.run(&q, &want);
                runs += 1;
                slid_in_air +=
                    u32::from(q.air && r.s != (0, 0) && r.s != want.d[usize::from(q.ducked)]);
                let k = r.n.min(left_here);
                q = q.on(r.s, r.vz, k);
                left_here -= k;
                if left_here > 0 {
                    page.step(&mut q, &want);
                    left_here -= 1;
                }
            }
            steps += span as u64;
            b = after;
            left -= span;
        }
    }
    assert!(
        stood_in_air > 500 && slid_in_air > 500,
        "{stood_in_air} {slid_in_air}"
    );
    assert!(runs * 4 < steps, "{runs} runs for {steps} steps");
}

/// Bodies at the edges of what the numbers hold: feet far up, speeds far
/// beyond a jump's or a fall's, beats of any length, ducking or not,
/// wanting to stand up or not, against the windows of Staden and on a plain
/// floor. Nothing the new parts of a run reckon (`Ground::turns`, the
/// stand-up in the air) overflows (the test profile checks every
/// addition), and the runs are the steps for as long as a step's own
/// arithmetic holds. (Green.)
#[test]
fn review_0072_a_run_of_a_body_at_the_edges_of_the_numbers_is_its_steps() {
    let (_, g) = town();
    let empty = Ground::plain(&[], 60 * M, 60 * M);
    let window = ground_windows()[0];
    let (p, d) = before_window(&window, -1, 0, 0, 250);
    let mut dice = Dice(0x72);
    for _ in 0..3_000 {
        let z = [0, 1, M, 1 << 20, 1 << 26, i32::MAX / 4][dice.below(6) as usize];
        let vz = [
            i32::MIN / 8,
            -100_000,
            geo::FASTEST_FALL,
            -1,
            0,
            1,
            geo::JUMP,
            100_000,
            i32::MAX / 8,
        ][dice.below(9) as usize];
        let b = Body {
            p: (p.0 + dice.between(-1_000, 1_000) as i32, p.1),
            z,
            vz,
            air: !dice.one_in(4),
            beat: dice.between(1, 255) as u8,
            ducked: dice.one_in(2),
        };
        // (In the air on the floor with no speed: no step makes such a
        // body, as in the test before.)
        if b.air && b.z == 0 && b.vz == 0 {
            continue;
        }
        let d = if dice.one_in(3) { (d.0 + 200, d.1) } else { d };
        let w = Want {
            d: [d, geo::step_towards(d, 110)],
            duck: dice.one_in(2),
        };
        for ground in [&g, &empty] {
            let r = ground.run(&b, &w);
            assert!(r.n >= 0, "{b:?}: {r:?}");
            // A step adds the speed to the feet in an `i32`: only as long
            // as that holds is there a step to compare with.
            let ms = if i64::from(z).abs() + 60 * i64::from(vz).abs() < i64::from(i32::MAX) / 2 {
                50
            } else {
                0
            };
            if let Err(e) = runs_are_steps(ground, b, &w, ms) {
                panic!("{e}");
            }
        }
    }
}

// ---- the windows of Staden (of Byn until Arena 19) ---------------------------

/// A window of Staden's houses: its opening (the box of its lintel along the floor,
/// from the top of its sill to the bottom of its lintel), and whether its
/// wall runs along x.
#[derive(Clone, Copy, Debug)]
struct Window {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    sill: i32,
    lintel: i32,
    along_x: bool,
}

/// Every window of Staden's houses on the floor of the town, found from
/// its solids (those on the height stand 3.5 metres higher): a lintel 1.2 metres wide in
/// a wall 0.3 thick, over a sill (or the floor) 1.3 metres below it.
fn windows_of_town() -> Vec<Window> {
    let (_, g) = town();
    let mut out = Vec::new();
    for w in g.solids {
        let (lx, ly) = (w.x1 - w.x0, w.y1 - w.y0);
        let wide = 12 * M / 10;
        let thick = 3 * M / 10;
        if !((lx == wide && ly == thick) || (lx == thick && ly == wide)) {
            continue;
        }
        // A lintel: a sill under it in the same box, ending 1.3 metres
        // below it, 0.9 metres over a floor (the ground, or the floor
        // above at 3 metres).
        let sill = w.z0 - 13 * M / 10;
        let under = g
            .solids
            .iter()
            .any(|s| (s.x0, s.y0, s.x1, s.y1) == (w.x0, w.y0, w.x1, w.y1) && s.z1 == sill);
        let seen = out
            .iter()
            .any(|o: &Window| (o.x0, o.y0, o.sill) == (w.x0, w.y0, sill));
        if under && (sill == 18 * M / 20 || sill == 78 * M / 20) && !seen {
            out.push(Window {
                x0: w.x0,
                y0: w.y0,
                x1: w.x1,
                y1: w.y1,
                sill,
                lintel: w.z0,
                along_x: lx == wide,
            });
        }
    }
    out
}

/// Where a figure stands to run at window `w` from side `side` (−1 or
/// +1 along the wall's normal), `back` from the wall, `off` along it from
/// its middle; and the step a millisecond towards the window at `speed`.
fn before_window(w: &Window, side: i32, back: i32, off: i32, speed: i32) -> (P, P) {
    if w.along_x {
        let x = (w.x0 + w.x1) / 2 + off;
        let y = if side < 0 {
            w.y0 - FIGURE - back
        } else {
            w.y1 + FIGURE + back
        };
        ((x, y), (0, -side * speed))
    } else {
        let y = (w.y0 + w.y1) / 2 + off;
        let x = if side < 0 {
            w.x0 - FIGURE - back
        } else {
            w.x1 + FIGURE + back
        };
        ((x, y), (-side * speed, 0))
    }
}

/// How far past the wall of `w` a figure is, on the side away from
/// `side`: more than a figure's half width when it is through.
fn past(w: &Window, side: i32, p: P) -> i32 {
    if w.along_x {
        if side < 0 {
            p.1 - w.y1
        } else {
            w.y0 - p.1
        }
    } else if side < 0 {
        p.0 - w.x1
    } else {
        w.x0 - p.0
    }
}

/// The windows of the ground floors.
fn ground_windows() -> Vec<Window> {
    windows_of_town()
        .into_iter()
        .filter(|w| w.sill < M)
        .collect()
}

/// Every window of Staden's houses on the floor of the town (Byn's 132
/// until Arena 19, 104 when it was written), from either
/// side where a figure can stand at it on the floor and run straight at it
/// unhindered: a jump from half a metre or a metre off, ducking at the
/// jump, 60 or 150 ms after it, or ducked from the start, goes through,
/// from the middle of the window or a fifth of a metre to either side; no
/// figure is ever left in the wall; and a jump that does not duck never
/// goes through. (Green. From two metres off, a duck before 150 ms falls
/// short: ducking slows a figure in the air to the speed of one ducking.)
#[test]
fn review_0072_every_window_of_the_town_is_jumped_through_ducking_from_either_side() {
    let (_, g) = town();
    let all = windows_of_town();
    assert_eq!(all.len(), 114);
    assert!(all
        .iter()
        .all(|w| w.lintel - w.sill == 13 * M / 10 && w.lintel - w.sill > DUCK));
    let (mut tried, mut sides) = (0, 0);
    let mut wrong = Vec::new();
    for w in &all {
        for side in [-1, 1] {
            // The ground or the floor above; inside a house of Arena 13 a
            // floor of boards a twentieth of a metre up on either.
            let base = if w.sill > M { 3 * M } else { 0 };
            // Straight at it from two metres, nothing in the way: at the
            // wall at the floor's height.
            let (p, d) = before_window(w, side, 2 * M, 0, 250);
            let go = Want {
                d: [d, geo::step_towards(d, 110)],
                duck: false,
            };
            let b = g.stand(p, base + M / 20);
            let floor = b.z;
            if floor != base && floor != base + M / 20 {
                continue;
            }
            let thick = (w.x1 - w.x0).min(w.y1 - w.y0);
            let at_wall = g.walk(b, &go, 1_500);
            if b.z != floor
                || !g.fits(p, b.z, STAND)
                || at_wall.z != floor
                || past(w, side, at_wall.p) != -thick - FIGURE
            {
                continue;
            }
            sides += 1;
            for back in [M / 2, M] {
                for off in [0, -M / 5, M / 5] {
                    for (tuck_at, ducked_first) in
                        [(0, false), (60, false), (150, false), (0, true)]
                    {
                        let (p, d) = before_window(w, side, back, off, 250);
                        let mut b = g.stand(p, floor);
                        if b.z != floor || !g.fits(p, b.z, STAND) {
                            continue;
                        }
                        let go = Want {
                            d: [d, geo::step_towards(d, 110)],
                            duck: ducked_first,
                        };
                        b = g.walk(b, &go, 120);
                        b.jump();
                        let b = g.walk(b, &go, tuck_at);
                        let end = g.walk(b, &Want { duck: true, ..go }, 2_500);
                        tried += 1;
                        let how = format!("{w:?} side {side} back {back} off {off} duck at {tuck_at} first {ducked_first}");
                        if past(w, side, end.p) <= FIGURE {
                            wrong.push(format!("not through: {how}: {end:?}"));
                        }
                        let standing = g.walk(b, &Want { duck: false, ..go }, 2_500);
                        let k = past(w, side, standing.p);
                        if !ducked_first && k > -thick - FIGURE {
                            wrong.push(format!("standing, in or through: {how}: {standing:?}"));
                        }
                    }
                }
            }
        }
    }
    assert!(sides >= 140, "{sides} sides of windows to run at");
    assert!(
        wrong.is_empty() && tried > 3_000,
        "{tried} jumps: {wrong:#?}"
    );
}

// ---- what a run costs --------------------------------------------------------

/// A jump that meets a roof while the figure presses on a wall (on the
/// table in the corner of a house, against its wall; in a doorway,
/// against its side; beside the stair, against it under the floor
/// above; in a house of Staden's row south of the main street, Byn's
/// until Arena 19): after the roof stops it, its speed upwards is nothing
/// until the beat, and `Ground::turns` says that the walking rule may
/// choose otherwise at the next step when the feet are within a unit of
/// a height that matters, which they are (the roof's, less the figure's
/// height), however long they stay there. Every millisecond to the beat
/// is a run of its own: 23 for the table. With no speed the feet do not
/// move, and nothing `Ground::clear` asks can change: `turns` could say
/// never. (Before the branch the same jump on the table cost the page's
/// costliest frame 88 % of its budget, on the branch 111 %: measured with
/// the client, the server quiet after the jump, as in the case
/// `arena-1280x800@1-fonsterhopp`.)
#[test]
fn review_0072_a_jump_that_meets_a_roof_at_a_wall_is_reckoned_in_few_runs() {
    let (_, g) = town();
    let mut worst = Vec::new();
    // (x, y, floor, the way pressed): on the table of the second house
    // of the row at (−30, −24.5), against the wall between it and the
    // first; in its front door, against the door's side; and upstairs in
    // the doorway from the first house into the second, against its
    // side. (Byn's: on the table, in a door and on a stair, (392, 168,
    // 48 000), (427, 86, 0) and (468, 150, 64 000); Staden's stairs have
    // nothing over them.)
    for (x, y, z, d) in [
        (-385, -209, 48_000, (-250, 0)),
        (-376, -288, 0, (-250, 0)),
        (-392, -273, 192_000, (0, -250)),
    ] {
        let mut b = g.stand((x * M / 10, y * M / 10), z);
        let w = Want {
            d: [d, geo::step_towards(d, 110)],
            duck: false,
        };
        b = g.walk(b, &w, 300);
        assert!(!b.air && g.fits(b.p, b.z, STAND), "{x}, {y}: {b:?}");
        b.jump();
        // The roof stops it: its feet come no higher than under it, lower
        // than the same jump with nothing over it goes.
        let open = Ground::plain(&[], 80 * M, 80 * M);
        let apex = |g: &Ground<'_>| (1..60).map(|k| g.walk(b, &w, 10 * k).z).max().unwrap();
        assert!(apex(&g) + M / 20 < apex(&open), "({x}, {y}): no roof met");
        let n = short_runs(&g, b, &w, 1_000);
        if n > 4 {
            worst.push(format!("({x}, {y}): {n} runs of a step or two in a jump"));
        }
    }
    assert!(worst.is_empty(), "{worst:#?}");
}

/// A jump without ducking at a window of Staden (Byn's until Arena 19),
/// at a slant, as a player
/// runs at it: the figure slides along the wall in the air, and while
/// its feet are between 0.6 and 0.7 metres up the sill is a step up and
/// the lintel, now 2.2 metres up, does not yet shut the way for sure.
/// The slide's run ([`Ground::run`], the ways not taken, `shut`) is
/// reckoned from the kinds of the solids alone, as the run of a figure
/// that stays was before the branch: the step up is taken for an
/// opening, though the figure does not fit on it, and every millisecond
/// is a run of its own (17 in a jump, 1 with the windows as they were).
/// The page, walking its player again each frame from the room's last
/// word, went over its budget two frames in a row with the client and
/// was stopped (SPEC-5.3.3): at 5 000 and 6 000 of 65 536 of a turn from
/// straight at it; on the branch before it, at the same windows 1.2
/// metres high, its costliest frame took 83 %.
#[test]
fn review_0072_a_jump_at_a_window_at_a_slant_is_reckoned_in_few_runs() {
    let (_, g) = town();
    let all = ground_windows();
    let (mut most, mut at) = (0, String::new());
    for w in &all {
        for side in [-1, 1] {
            for slant in [3_000i32, 4_000, 5_000, 6_000] {
                for sign in [-1, 1] {
                    let (p, d) = before_window(w, side, M / 2, -sign * 3 * M / 10, 250);
                    // The way at a slant: turned `slant` from straight at it.
                    let yaw = trig::yaw_of(i64::from(d.0), i64::from(d.1))
                        .wrapping_add((sign * slant) as u16);
                    let go = want_of(0, (yaw >> 8) as u8, true, false, false, false);
                    let mut b = g.stand(p, 0);
                    if b.z != 0 || !g.fits(p, 0, STAND) {
                        continue;
                    }
                    b = g.walk(b, &go, 100);
                    b.jump();
                    let n = short_runs(&g, b, &go, 1_200);
                    if n > most {
                        most = n;
                        at = format!("{w:?} side {side} slant {}", sign * slant);
                    }
                }
            }
        }
    }
    assert!(most <= 4, "{most} runs of a step or two in a jump at {at}");
}

/// A walk up the stair of a house at a slant, towards the side where the
/// floor above hangs over it (in Staden's rows of houses on the floor of
/// the town, Byn's houses until Arena 19): a step up there does not fit a
/// figure standing (its head would be in the floor above), the walking
/// rule slides it along the step instead, and the slide's run takes the
/// step for an opening (as in finding 1) every millisecond. Three to four
/// hundred runs in a second and a half, where walking straight up takes
/// nine. Not of the branch: it was so before it, and the client stopped
/// the page the same way there (two frames in a row over the budget, 118
/// and 127 %, the server quiet for half a second; the same on main).
#[test]
fn review_0072_a_walk_up_a_stair_at_a_slant_is_reckoned_in_few_runs() {
    let (_, g) = town();
    // The houses with a stair of Staden's rows on the floor of the town
    // (`staden::STADEN`, `Free::terrace`): the middle of each stair's
    // foot, as its row is turned. The stair runs along the house's wall
    // towards +x up from its foot at y −1.8 to the back wall, from x 4.7
    // to 5.7 of the house; the floor above at x under 4.7.
    let rows: [(i32, i32, u8, i32); 5] = [
        (-300, -110, 2, 5),
        (340, -110, 2, 3),
        (-300, -245, 0, 5),
        (340, -245, 0, 3),
        (-330, -400, 2, 4),
    ];
    let houses: Vec<(i32, i32, u8)> = rows
        .iter()
        .flat_map(|&(x, y, r, n)| {
            (0..n)
                .step_by(3)
                .map(move |k| (x, y, r, -30 * n + 60 * k + 52, -18))
        })
        .map(|(x, y, r, lx, ly)| {
            let (dx, dy) = match r % 4 {
                0 => (lx, ly),
                1 => (-ly, lx),
                2 => (-lx, -ly),
                _ => (ly, -lx),
            };
            (x + dx, y + dy, r)
        })
        .collect();
    assert_eq!(houses.len(), 8);
    let turn = |r: u8, (x, y): (i32, i32)| match r % 4 {
        0 => (x, y),
        1 => (-y, x),
        2 => (-x, -y),
        _ => (y, -x),
    };
    let mut worst = Vec::new();
    for (hx, hy, r) in houses {
        // (From the foot, as from Byn's (37, −14), (38, −14) and (37, 0).)
        for (start, way) in [
            ((0, -8), (-35, 100)),
            ((1, -8), (-25, 100)),
            ((0, 6), (-35, 100)),
        ] {
            let (sx, sy) = turn(r, start);
            let p = ((hx + sx) * M / 10, (hy + sy) * M / 10);
            let d = turn(r, way);
            let yaw = trig::yaw_of(i64::from(d.0), i64::from(d.1));
            for walking in [false, true] {
                let go = want_of(
                    weapons::PISTOL,
                    (yaw >> 8) as u8,
                    true,
                    walking,
                    false,
                    false,
                );
                let b = g.stand(p, M);
                if !g.fits(b.p, b.z, STAND) {
                    continue;
                }
                let n = short_runs(&g, b, &go, 1_500);
                if n > 10 {
                    worst.push(format!(
                        "house at ({hx}, {hy}), from {start:?}, walking {walking}: {n}"
                    ));
                }
            }
        }
    }
    assert!(
        worst.is_empty(),
        "runs of a step or two in a walk of 1.5 s: {worst:#?}"
    );
}

// ---- after the round ---------------------------------------------------------

/// A round of the game of two teams won by the time: the player and a
/// mate standing for its team, one foe for the other, everyone else out;
/// nobody is a bot, so that everyone does only what the test asks. The
/// three stand on level ground in a row, the foe three metres in front of
/// the player and facing it.
fn won_by_the_time(seed: u64) -> (State, usize, usize, usize) {
    let mut s = State::new();
    s.open(seed);
    let me = s.join(b"Prov").unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    let team = s.fig[me].team;
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].present && s.fig[j].team == team)
        .unwrap();
    let foe = (0..SLOTS)
        .find(|&j| s.fig[j].present && s.fig[j].team != team)
        .unwrap();
    for j in 0..SLOTS {
        s.fig[j].trigger = false;
        s.fig[j].mind.think_at = i64::MAX;
        s.fig[j].bot = false;
        s.fig[j].armour = 0;
        if j != me && j != mate && j != foe {
            s.fig[j].alive = false;
        }
    }
    let ground = s.ground();
    let flat = |p: P| ground.fits(p, 0, STAND) && ground.support(p, 0) == 0;
    let at = (-15..15)
        .flat_map(|y| (-25..25).map(move |x| (x * M, y * M)))
        .find(|&p| {
            (0..=8).all(|k| flat((p.0 + k * M / 2, p.1)) && flat((p.0 + k * M / 2, p.1 + M)))
        })
        .expect("level ground");
    s.place(me, at, trig::yaw_of(1, 0));
    s.place(foe, (at.0 + 3 * M, at.1), trig::yaw_of(-1, 0));
    s.place(mate, (at.0, at.1 + M), 0);
    s.phase_end = s.t + 1;
    let t = s.t;
    s.advance(t + 2);
    assert_eq!(
        (s.phase, s.winner),
        (Phase::RoundEnd, team),
        "two standing to one"
    );
    (s, me, mate, foe)
}

/// The way from the eye of `me` to the chest of `foe`.
fn aim(s: &State, me: usize, foe: usize) -> (u16, i16) {
    let eye = s.eye_at(me, s.t);
    let q = s.pos_at(foe, s.t);
    let yaw = trig::yaw_of(i64::from(q.0) - eye.0, i64::from(q.1) - eye.1);
    let flat = geo::isqrt((i64::from(q.0) - eye.0).pow(2) + (i64::from(q.1) - eye.1).pow(2));
    let pitch = trig::pitch_of(flat, (shot::UP.top + shot::UP.stomach) / 2 - shot::EYE);
    (yaw, pitch)
}

/// `who` fires a rifle at `at` until it is out, or twenty times.
fn fire_until_out(s: &mut State, who: usize, at: usize) -> u32 {
    s.fig[who].primary = weapons::RIFLE;
    s.fig[who].hand = 0;
    s.fig[who].mag[0] = 30;
    s.fig[who].ready = 0;
    let mut shots = 0;
    while s.fig[at].alive && shots < 20 {
        let (yaw, pitch) = aim(s, who, at);
        let (seq, t) = (s.fig[who].ack.wrapping_add(1), s.t);
        s.input(
            who,
            Input::Shot {
                seq,
                t,
                yaw,
                pitch,
                force: 0,
            },
        );
        shots += 1;
        let t = s.t;
        s.advance(t + 200);
    }
    shots
}

/// What a round's end said: who won, the score, the round, everyone's
/// money and wins of a round's best.
fn said(s: &State) -> (u8, [u8; 2], u16, Vec<u16>, Vec<u8>) {
    (
        s.winner,
        s.score,
        u16::from(s.round),
        s.fig.iter().map(|f| f.money).collect(),
        s.fig.iter().map(|f| f.mvps).collect(),
    )
}

/// A shot after the round puts out whom it hits, and changes nothing of
/// the round: who won it, the score, the round's number, what the round
/// paid and its best player. The one who put out is paid for it as in a
/// round (`weapons::Weapon::reward`); the one put out begins the next
/// round standing, with the knife and the pistol a round begins with,
/// having lost what it held: it was out (Arena 11's note). (Green.)
#[test]
fn review_0072_a_shot_after_the_round_puts_out_and_changes_nothing_of_the_round() {
    let (mut s, me, mate, foe) = won_by_the_time(11);
    let (winner, score, round, money, mvps) = said(&s);
    s.fig[me].primary = weapons::RIFLE;
    fire_until_out(&mut s, foe, me);
    assert!(!s.fig[me].alive, "put out after the round");
    assert_eq!(s.phase, Phase::RoundEnd);
    let after = said(&s);
    assert_eq!(
        (after.0, after.1, after.2, &after.4),
        (winner, score, round, &mvps)
    );
    for (j, (&now, &then)) in after.3.iter().zip(&money).enumerate() {
        let paid = if j == foe {
            weapons::get(weapons::RIFLE).reward
        } else {
            0
        };
        assert_eq!(now, (then + paid).min(MAX_MONEY), "money of {j}");
    }
    assert_eq!((s.fig[foe].kills, s.fig[me].deaths), (1, 1));
    // The next round: the player stands, bare; its mate keeps its own.
    let r = s.round;
    let mut now = s.t;
    while s.round == r {
        now += 250;
        s.advance(now);
    }
    assert_eq!(s.phase, Phase::Freeze);
    assert_eq!(s.score, score);
    assert!(s.fig[me].alive && s.fig[me].primary == weapons::NONE);
    assert!(s.fig[mate].alive);
}

/// One who is out after the round neither fires, nor takes up, nor drops,
/// nor throws. (Green.)
#[test]
fn review_0072_one_who_is_out_after_the_round_does_nothing() {
    let (mut s, me, _, foe) = won_by_the_time(12);
    s.fig[foe].primary = weapons::RIFLE;
    s.fig[foe].nades = [1, 1, 1, 0, 0];
    fire_until_out(&mut s, me, foe);
    assert!(!s.fig[foe].alive);
    let before = s.fig[foe];
    let p = s.pos_at(foe, s.t);
    s.drop_seq = s.drop_seq.wrapping_add(1).max(1);
    let k = s.drops.iter().position(|d| !d.lies()).unwrap();
    s.drops[k] = drops::Drop {
        id: s.drop_seq,
        weapon: weapons::SNIPER,
        mag: 5,
        spare: 10,
        by: NOBODY,
        t: s.t,
        p: (p.0, p.1, 0),
    };
    let id = s.drop_seq;
    let t = s.t;
    for input in [
        Input::Shot {
            seq: 0,
            t,
            yaw: 0,
            pitch: 0,
            force: 0,
        },
        Input::Pick { seq: 0, id },
        Input::Drop { seq: 0 },
        Input::Hand {
            seq: 0,
            slot: nade::SLOT,
        },
        Input::Shot {
            seq: 0,
            t,
            yaw: 0,
            pitch: 0,
            force: FORCE,
        },
    ] {
        let seq = s.fig[foe].ack.wrapping_add(1);
        let input = match input {
            Input::Shot {
                t,
                yaw,
                pitch,
                force,
                ..
            } => Input::Shot {
                seq,
                t,
                yaw,
                pitch,
                force,
            },
            Input::Pick { id, .. } => Input::Pick { seq, id },
            Input::Drop { .. } => Input::Drop { seq },
            Input::Hand { slot, .. } => Input::Hand { seq, slot },
            other => other,
        };
        s.input(foe, input);
        let t = s.t;
        s.advance(t + 50);
    }
    let f = s.fig[foe];
    assert_eq!(
        (f.primary, f.secondary, f.nades, f.mag),
        (before.primary, before.secondary, before.nades, before.mag)
    );
    assert!(
        s.drops.iter().any(|d| d.lies() && d.id == id),
        "still on the ground"
    );
    assert!(
        s.nades.iter().all(|n| n.kind == nade::FREE),
        "nothing thrown"
    );
}

/// The bots hold their fire after the round, whatever they were about:
/// the trigger is let go when the round ends, and a bot does not think
/// again until the next. (Green.)
#[test]
fn review_0072_bots_hold_their_fire_after_the_round() {
    for seed in 1..6u64 {
        let mut s = State::new();
        s.open(seed);
        let me = s.join(b"Prov").unwrap();
        // The round played out by the bots, the player out of it at once.
        s.advance(FREEZE + 1);
        s.fig[me].alive = false;
        let mut now = s.t;
        while s.phase == Phase::Play {
            now += 100;
            s.advance(now);
        }
        assert_eq!(s.phase, Phase::RoundEnd, "seed {seed}");
        let (from, end) = (s.phase_end - ROUND_END, s.phase_end);
        // Some of them about to fire when it ended.
        for j in 0..SLOTS {
            if s.fig[j].bot && s.fig[j].alive {
                s.fig[j].trigger = true;
                s.fig[j].mind.think_at = s.t;
            }
        }
        s.advance(end - 1);
        let fired: Vec<(i64, u8)> = s
            .haps
            .iter()
            // (The round ends at the end of the millisecond `from`: what
            // was fired in it was fired in the round.)
            .filter(|h| h.kind == hap::SHOT && h.t > from && h.t < end)
            .map(|h| (h.t, h.a))
            .collect();
        assert!(
            fired.is_empty(),
            "seed {seed}: shots after the round {fired:?}"
        );
    }
}

/// Nothing is fired, struck, thrown, taken up or dropped when the match
/// is over: the round that ended it is the last, and its seconds are
/// those of the table. (Green.)
#[test]
fn review_0072_nothing_is_done_when_the_match_is_over() {
    let (mut s, me, _, _) = won_by_the_time(13);
    s.score[usize::from(s.fig[me].team)] = WIN;
    let t = s.phase_end;
    s.advance(t + 1);
    assert_eq!(s.phase, Phase::MatchEnd);
    s.fig[me].primary = weapons::RIFLE;
    s.fig[me].hand = 0;
    s.fig[me].mag[0] = 30;
    s.fig[me].ready = 0;
    s.fig[me].nades = [1, 0, 0, 0, 0];
    let p = s.pos_at(me, s.t);
    s.drop_seq = s.drop_seq.wrapping_add(1).max(1);
    let k = s.drops.iter().position(|d| !d.lies()).unwrap();
    s.drops[k] = drops::Drop {
        id: s.drop_seq,
        weapon: weapons::SNIPER,
        mag: 5,
        spare: 10,
        by: NOBODY,
        t: s.t,
        p: (p.0, p.1, 0),
    };
    let id = s.drop_seq;
    let ask = |s: &mut State, make: &dyn Fn(u16, i64) -> Input| {
        let seq = s.fig[me].ack.wrapping_add(1);
        let t = s.t;
        s.input(me, make(seq, t));
        s.advance(t + 300);
    };
    ask(&mut s, &|seq, t| Input::Shot {
        seq,
        t,
        yaw: 0,
        pitch: 0,
        force: 0,
    });
    assert_eq!(s.fig[me].mag[0], 30, "no shot");
    ask(&mut s, &|seq, _| Input::Pick { seq, id });
    assert!(
        s.drops.iter().any(|d| d.lies() && d.id == id),
        "not taken up"
    );
    ask(&mut s, &|seq, _| Input::Drop { seq });
    assert_eq!(s.fig[me].primary, weapons::RIFLE, "not dropped");
    ask(&mut s, &|seq, _| Input::Hand {
        seq,
        slot: nade::SLOT,
    });
    ask(&mut s, &|seq, t| Input::Shot {
        seq,
        t,
        yaw: 0,
        pitch: 0,
        force: FORCE,
    });
    assert_eq!(s.fig[me].nades, [1, 0, 0, 0, 0], "not thrown");
    assert_eq!(s.phase, Phase::MatchEnd);
}

/// In the freeze that follows a round, as in the first, nobody fires; a
/// shot that reaches the room in the last millisecond of the seconds
/// after the round is taken, and one a millisecond later is not.
/// (Green.)
#[test]
fn review_0072_the_freeze_after_a_round_holds_fire_from_its_first_millisecond() {
    let (mut s, me, _, _) = won_by_the_time(14);
    s.fig[me].primary = weapons::RIFLE;
    s.fig[me].hand = 0;
    s.fig[me].mag[0] = 30;
    s.fig[me].ready = 0;
    let end = s.phase_end;
    s.advance(end - 1);
    assert_eq!(s.phase, Phase::RoundEnd);
    let (seq, t) = (s.fig[me].ack.wrapping_add(1), s.t);
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw: 0,
            pitch: 0,
            force: 0,
        },
    );
    assert_eq!(s.fig[me].mag[0], 29, "the last millisecond is the round's");
    s.advance(end);
    assert_eq!(s.phase, Phase::Freeze);
    let mag = s.fig[me].mag[0];
    for k in 0..3 {
        let (seq, t) = (s.fig[me].ack.wrapping_add(1), s.t);
        // Stamped in the seconds after the round, or now.
        let at = if k == 0 { end - 1 } else { t };
        s.input(
            me,
            Input::Shot {
                seq,
                t: at,
                yaw: 0,
                pitch: 0,
                force: 0,
            },
        );
        let t = s.t;
        s.advance(t + 400);
        assert_eq!(s.fig[me].mag[0], mag, "no shot in the freeze ({k})");
    }
}

/// A grenade thrown in the seconds after the round goes off as one in
/// the round does: a spränggranat harms whom it reaches, as a shot then
/// puts out whom it hits. On the branch it goes off, is gone from the
/// thrower's belt, and harms nobody (`nade.rs`: "One that goes off when
/// the round is decided harms nobody"), while a shot at the same moment
/// puts out.
#[test]
fn review_0072_an_he_after_the_round_harms_as_a_shot_does() {
    let (mut s, me, _, foe) = won_by_the_time(15);
    s.fig[foe].nades = [1, 0, 0, 0, 0];
    let ask = |s: &mut State, make: &dyn Fn(u16, i64) -> Input| {
        let seq = s.fig[foe].ack.wrapping_add(1);
        let t = s.t;
        s.input(foe, make(seq, t));
    };
    ask(&mut s, &|seq, _| Input::Hand {
        seq,
        slot: nade::SLOT,
    });
    let t = s.t;
    s.advance(t + 1_000);
    // Thrown softly at the player's feet, three metres off.
    let (yaw, _) = aim(&s, foe, me);
    ask(&mut s, &|seq, t| Input::Shot {
        seq,
        t,
        yaw,
        pitch: -4_000,
        force: 0,
    });
    assert_eq!(s.fig[foe].nades, [0, 0, 0, 0, 0], "thrown");
    let t = s.t;
    s.advance(t + nade::FUSE + 500);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert!(s.haps.iter().any(|h| h.kind == hap::BANG), "it went off");
    assert!(
        s.fig[me].hp < FULL,
        "the player three metres from it is unhurt: {}",
        s.fig[me].hp
    );
}

/// A grenade in the air when the next round begins is gone: it does not
/// go off in the freeze, and the thrower does not have it back. (Green:
/// as the note says nothing of it, said here.)
#[test]
fn review_0072_a_grenade_thrown_at_the_last_moment_is_gone_with_the_round() {
    let (mut s, me, _, _) = won_by_the_time(16);
    s.fig[me].nades = [0, 1, 0, 0, 0];
    let seq = s.fig[me].ack.wrapping_add(1);
    s.input(
        me,
        Input::Hand {
            seq,
            slot: nade::SLOT + 1,
        },
    );
    let end = s.phase_end;
    s.advance(end - 300);
    let (seq, t) = (s.fig[me].ack.wrapping_add(1), s.t);
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw: 0,
            pitch: 0,
            force: FORCE,
        },
    );
    assert_eq!(s.fig[me].nades, [0, 0, 0, 0, 0], "thrown");
    assert!(s.nades.iter().any(|n| n.kind != nade::FREE));
    s.advance(end + nade::FUSE + 100);
    assert_eq!(s.phase, Phase::Freeze);
    assert!(s.nades.iter().all(|n| n.kind == nade::FREE), "gone");
    assert!(
        !s.haps.iter().any(|h| h.kind == hap::BANG && h.t >= end),
        "nothing went off in the freeze"
    );
    assert_eq!(s.fig[me].nades, [0, 0, 0, 0, 0]);
    assert!(s.fig.iter().all(|f| f.blind <= s.t));
}
