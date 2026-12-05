//! The tests of the rules. The ones that carry the crate hold the engine
//! against the definition: whatever is found ahead in closed form is also
//! found by taking every step.

use crate::geo::{self, Ground, Mode, Wall, FIGURE, HALF, M, P, SHOT, WALLS};
use crate::wire::{self, World};
use crate::*;

/// Chance for the tests, apart from the room's own.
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
        self.next() % n
    }
    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }
    fn point(&mut self) -> P {
        (
            self.between(-i64::from(HALF), i64::from(HALF)) as i32,
            self.between(-i64::from(HALF), i64::from(HALF)) as i32,
        )
    }
    fn free_point(&mut self) -> P {
        loop {
            let p = self.point();
            if geo::free(p, FIGURE) {
                return p;
            }
        }
    }
    fn step(&mut self, speed: i32) -> P {
        loop {
            let d = (
                self.between(-100, 100) as i32,
                self.between(-100, 100) as i32,
            );
            if d != (0, 0) {
                return geo::step_towards(d, speed);
            }
        }
    }
}

fn at(a: P, s: P, j: i64) -> P {
    (
        a.0 + (i64::from(s.0) * j) as i32,
        a.1 + (i64::from(s.1) * j) as i32,
    )
}

#[test]
fn the_starting_places_are_free_and_inside_the_first_ring() {
    for i in 0..SLOTS {
        let p = spawn(i);
        assert!(geo::free(p, FIGURE), "place {i}");
        for cx in [-RING_DRIFT, RING_DRIFT] {
            for cy in [-RING_DRIFT, RING_DRIFT] {
                assert!(geo::dist2(p, (cx, cy)) <= RING * RING);
            }
        }
    }
    // And so is every corner of the floor.
    let far = (HALF + RING_DRIFT, HALF + RING_DRIFT);
    assert!(geo::dist2(far, (0, 0)) <= RING * RING);
}

#[test]
fn the_ring_shrinks_to_nothing_and_stays_there() {
    assert_eq!(ring_at(0), (RING, 0, 8_000));
    assert_eq!(ring_at(8_000), (RING, 96, 16_000));
    assert_eq!(ring_at(24_000), (22 * i64::from(M), 0, 8_000));
    let total: i64 = STAGES.iter().map(|s| s.0 + s.1).sum();
    assert_eq!(ring_at(total - 1).0, 32);
    assert_eq!(ring_at(total), (0, 0, i64::MAX));
    // One piece hands over to the next without a jump.
    let mut e = 0;
    while e < total {
        let (r, loss, left) = ring_at(e);
        assert_eq!(ring_at(e + left).0, r - loss * left, "at {e}");
        e += left;
    }
}

#[test]
fn a_blocked_or_free_step_is_found_where_stepping_finds_it() {
    let mut dice = Dice(1);
    for round in 0..4_000 {
        let margin = if round % 2 == 0 { FIGURE } else { SHOT };
        let a = dice.point();
        let s = match round % 5 {
            0 => (dice.between(-400, 400) as i32, 0),
            1 => (0, dice.between(-400, 400) as i32),
            _ => dice.step(if round % 2 == 0 { SPEED } else { SHOT_SPEED }),
        };
        let from = dice.between(0, 3);
        let limit = 9_000;
        let slow_blocked = (from..limit).find(|&j| !geo::free(at(a, s, j), margin));
        let slow_free = (from..limit).find(|&j| geo::free(at(a, s, j), margin));
        let fast_blocked = geo::first_blocked(a, s, from, margin).filter(|&j| j < limit);
        let fast_free = geo::ARENA
            .first_free(a, s, from, margin)
            .filter(|&j| j < limit);
        assert_eq!(
            fast_blocked, slow_blocked,
            "blocked: {a:?} {s:?} from {from}"
        );
        assert_eq!(fast_free, slow_free, "free: {a:?} {s:?} from {from}");
    }
}

#[test]
fn a_change_of_mode_is_found_where_stepping_finds_it() {
    let mut dice = Dice(2);
    let mut seen = [0u32; 4];
    for _ in 0..4_000 {
        let p = dice.free_point();
        let d = dice.step(SPEED);
        let mode = geo::choose(p, d);
        seen[mode as usize] += 1;
        let s = mode.step(d);
        let slow = (1..20_000).find(|&j| geo::choose(at(p, s, j), d) != mode);
        let fast = geo::mode_ends(p, d, mode);
        if mode == Mode::Stay {
            assert_eq!(fast, None);
        } else {
            assert_eq!(fast, slow, "{p:?} {d:?} {mode:?}");
            // And no step on the way leaves the floor or enters a wall.
            for j in 0..=fast.unwrap() {
                assert!(geo::free(at(p, s, j), FIGURE), "{p:?} {d:?} step {j}");
            }
        }
    }
    assert!(seen[Mode::Full as usize] > 3_000);
}

#[test]
fn sliding_along_a_wall_is_found_too() {
    let mut dice = Dice(3);
    let mut seen = [0u32; 4];
    for _ in 0..2_000 {
        let w = WALLS[dice.below(WALLS.len() as u64) as usize];
        // A place touching one of the wall's four sides, wanting into it.
        let side = dice.below(4);
        let (p, d) = match side {
            0 => (
                (w.x0 - FIGURE, dice.between(w.y0.into(), w.y1.into()) as i32),
                (dice.between(1, 300) as i32, dice.between(-300, 300) as i32),
            ),
            1 => (
                (w.x1 + FIGURE, dice.between(w.y0.into(), w.y1.into()) as i32),
                (-dice.between(1, 300) as i32, dice.between(-300, 300) as i32),
            ),
            2 => (
                (dice.between(w.x0.into(), w.x1.into()) as i32, w.y0 - FIGURE),
                (dice.between(-300, 300) as i32, dice.between(1, 300) as i32),
            ),
            _ => (
                (dice.between(w.x0.into(), w.x1.into()) as i32, w.y1 + FIGURE),
                (dice.between(-300, 300) as i32, -dice.between(1, 300) as i32),
            ),
        };
        if !geo::free(p, FIGURE) {
            continue;
        }
        let mode = geo::choose(p, d);
        seen[mode as usize] += 1;
        let s = mode.step(d);
        let slow = (1..40_000).find(|&j| geo::choose(at(p, s, j), d) != mode);
        let fast = geo::mode_ends(p, d, mode).filter(|&j| j < 40_000);
        assert_eq!(fast, slow, "{p:?} {d:?} {mode:?}");
    }
    assert!(seen[Mode::AlongX as usize] > 100, "{seen:?}");
    assert!(seen[Mode::AlongY as usize] > 100, "{seen:?}");
}

/// A layout of a test's own: a few boxes anywhere, some of them made to
/// touch or to leave a gap narrower than a step, which the arena's own
/// walls never do.
fn layout(dice: &mut Dice) -> Vec<Wall> {
    let mut walls: Vec<Wall> = Vec::new();
    for _ in 0..dice.between(1, 6) {
        let (w, h) = (
            dice.between(1, 80) as i32 * 2_000,
            dice.between(1, 80) as i32 * 2_000,
        );
        let (x0, y0) = match walls.last().filter(|_| dice.below(2) == 0) {
            // Beside or above the last one, a hair's breadth away or less.
            Some(last) => {
                let gap = 2 * FIGURE + dice.between(-300, 300) as i32;
                if dice.below(2) == 0 {
                    (last.x1 + gap, last.y0 + dice.between(-9, 9) as i32 * 1_000)
                } else {
                    (last.x0 + dice.between(-9, 9) as i32 * 1_000, last.y1 + gap)
                }
            }
            None => {
                let p = dice.point();
                (p.0 / 2, p.1 / 2)
            }
        };
        walls.push(Wall {
            x0,
            y0,
            x1: x0 + w,
            y1: y0 + h,
        });
    }
    walls
}

#[test]
fn the_walking_rule_is_followed_exactly_among_any_walls() {
    let mut dice = Dice(8);
    let mut seen = [[0u32; 4]; 4];
    for _ in 0..3_000 {
        let walls = layout(&mut dice);
        let ground = Ground(&walls);
        // Start beside a wall as often as anywhere.
        let w = walls[dice.below(walls.len() as u64) as usize];
        let mut p = if dice.below(3) == 0 {
            dice.point()
        } else {
            (
                dice.between(i64::from(w.x0 - FIGURE), i64::from(w.x1 + FIGURE)) as i32,
                if dice.below(2) == 0 {
                    w.y0 - FIGURE
                } else {
                    w.y1 + FIGURE
                },
            )
        };
        if dice.below(2) == 0 {
            p = (
                if dice.below(2) == 0 {
                    w.x0 - FIGURE
                } else {
                    w.x1 + FIGURE
                },
                dice.between(i64::from(w.y0 - FIGURE), i64::from(w.y1 + FIGURE)) as i32,
            );
        }
        if !ground.free(p, FIGURE) {
            continue;
        }
        let d = dice.step(SPEED);
        // Follow it for a while through the changes of mode, each found
        // ahead and by stepping.
        let mut left = 6_000i64;
        while left > 0 {
            let mode = ground.choose(p, d);
            let s = mode.step(d);
            let fast = ground.mode_ends(p, d, mode);
            let slow = (1..=left).find(|&j| ground.choose(at(p, s, j), d) != mode);
            assert_eq!(
                fast.filter(|&j| j <= left),
                slow,
                "{walls:?} {p:?} {d:?} {mode:?}"
            );
            let Some(j) = slow else { break };
            for k in 0..=j {
                assert!(ground.free(at(p, s, k), FIGURE));
            }
            p = at(p, s, j);
            seen[mode as usize][ground.choose(p, d) as usize] += 1;
            left -= j;
        }
        // And the whole walk at once ends where the steps end.
        let start = p;
        let mut q = start;
        for _ in 0..500 {
            let s = ground.choose(q, d).step(d);
            q = (q.0 + s.0, q.1 + s.1);
        }
        assert_eq!(ground.walk(start, d, 500), q);
    }
    // Every change the rule can make was made. It never goes from
    // sliding one way to sliding the other: the step that would be free
    // then is the whole step of a moment before, which was not.
    let (stay, full, x, y) = (0, 1, 2, 3);
    for (from, to) in [
        (full, x),
        (full, y),
        (full, stay),
        (x, full),
        (x, stay),
        (y, full),
        (y, stay),
    ] {
        assert!(seen[from][to] > 0, "{from} to {to}: {seen:?}");
    }
    assert_eq!(seen[x][y] + seen[y][x], 0);
}

#[test]
fn walking_far_is_the_same_as_walking_step_by_step() {
    let mut dice = Dice(4);
    for _ in 0..600 {
        let mut p = dice.free_point();
        let d = dice.step(SPEED);
        let ms = dice.between(0, 12_000);
        let far = geo::walk(p, d, ms);
        for _ in 0..ms {
            let s = geo::choose(p, d).step(d);
            p = (p.0 + s.0, p.1 + s.1);
        }
        assert_eq!(far, p);
    }
}

#[test]
fn a_meeting_is_found_where_stepping_finds_it() {
    let mut dice = Dice(5);
    let mut hits = 0;
    for _ in 0..20_000 {
        let dp = (
            dice.between(-12 * i64::from(M), 12 * i64::from(M)) as i32,
            dice.between(-12 * i64::from(M), 12 * i64::from(M)) as i32,
        );
        let du = if dice.below(8) == 0 {
            (0, 0)
        } else {
            // Aimed roughly at the other, as a shot is.
            let aim = (
                -dp.0 / 64 + dice.between(-300, 300) as i32,
                -dp.1 / 64 + dice.between(-300, 300) as i32,
            );
            let u = geo::step_towards(aim, SHOT_SPEED);
            let v = dice.step(SPEED);
            (u.0 - v.0, u.1 - v.1)
        };
        let lo = dice.between(1, 3);
        let hi = lo + dice.between(0, 1_500);
        let reach = i64::from(REACH) * i64::from(REACH);
        let slow = (lo..=hi).find(|&k| geo::dist2(at(dp, du, k), (0, 0)) <= reach);
        let fast = geo::first_within(dp, du, REACH, lo, hi);
        assert_eq!(fast, slow, "{dp:?} {du:?} {lo}..={hi}");
        hits += u32::from(fast.is_some());
    }
    assert!(hits > 1_000, "{hits}");
}

#[test]
fn a_crossing_of_the_ring_is_found_where_stepping_finds_it() {
    let mut dice = Dice(6);
    let mut found = 0;
    for round in 0..20_000 {
        let r = dice.between(0, RING);
        let loss = [0, 32, 56, 64, 96][dice.below(5) as usize];
        // Near the edge more often than not: that is where crossings are.
        let dp = if round % 3 == 0 {
            dice.point()
        } else {
            let a = dice.step(1000);
            let d = r + dice.between(-40_000, 40_000);
            (
                (i64::from(a.0) * d / 1000) as i32,
                (i64::from(a.1) * d / 1000) as i32,
            )
        };
        let du = match dice.below(4) {
            0 => (0, 0),
            _ => dice.step(SPEED),
        };
        let lo = 1;
        let hi = (dice.between(1, 4_000)).min(if loss > 0 { r / loss } else { i64::MAX });
        if hi < lo {
            continue;
        }
        let out = |k: i64| {
            let rk = r - loss * k;
            geo::dist2(at(dp, du, k), (0, 0)) > rk * rk
        };
        for outside in [false, true] {
            let slow = (lo..=hi).find(|&k| out(k) != outside);
            let fast = geo::first_crossing(dp, du, r, loss, outside, lo, hi);
            assert_eq!(fast, slow, "{dp:?} {du:?} r {r} loss {loss} {outside}");
            found += u32::from(fast.is_some_and(|k| k > 1));
        }
    }
    assert!(found > 2_000, "{found}");
}

#[test]
fn a_step_has_its_speed_in_every_direction() {
    let mut dice = Dice(7);
    for _ in 0..2_000 {
        let d = (
            dice.between(-32_768, 32_767) as i32,
            dice.between(-32_768, 32_767) as i32,
        );
        for speed in [SPEED, SHOT_SPEED] {
            let s = geo::step_towards(d, speed);
            if d == (0, 0) {
                assert_eq!(s, (0, 0));
                continue;
            }
            let len = geo::isqrt(geo::dist2(s, (0, 0)));
            assert!((len - i64::from(speed)).abs() <= 1, "{d:?} gives {s:?}");
            // The same way: the cross product is small beside the lengths.
            let cross = i64::from(d.0) * i64::from(s.1) - i64::from(d.1) * i64::from(s.0);
            let dl = geo::isqrt(geo::dist2(d, (0, 0)));
            assert!(cross.abs() <= dl, "{d:?} gives {s:?}");
        }
    }
    assert_eq!(geo::step_towards((1, 0), SPEED), (SPEED, 0));
    assert_eq!(geo::step_towards((-3, 0), SPEED), (-SPEED, 0));
    assert_eq!(geo::step_towards((1, 1), SPEED), (272, 272));
}

/// What a script does to a room at one moment.
#[derive(Clone, Copy, Debug)]
enum Act {
    Join,
    Leave(usize),
    Input(usize, Input),
}

fn random_input(dice: &mut Dice, seq: &mut u16) -> Input {
    match dice.below(12) {
        0..=4 => {
            *seq = seq.wrapping_add(1);
            let d = if dice.below(5) == 0 {
                (0, 0)
            } else {
                (dice.between(-3, 3) as i16, dice.between(-3, 3) as i16)
            };
            Input::Move { seq: *seq, d }
        }
        5..=6 => Input::Aim(
            dice.between(-500, 500) as i16,
            dice.between(-500, 500) as i16,
        ),
        7..=9 => Input::Trigger {
            on: dice.below(4) != 0,
            aim: (
                dice.between(-500, 500) as i16,
                dice.between(-500, 500) as i16,
            ),
        },
        10 => Input::AddBot,
        _ => Input::RemoveBot,
    }
}

fn apply(s: &mut State, act: Act) {
    match act {
        Act::Join => {
            s.join(b"Prov");
        }
        Act::Leave(i) => s.leave(i),
        Act::Input(i, input) => s.input(i, input),
    }
}

/// Run one script through the engine and through the definition, and
/// hold them against each other after every act. Returns the room, and
/// how many ticks the engine ran.
fn both_ways(seed: u64, length: i64, bots: usize, humans: usize, busy: u64) -> (State, u64) {
    let mut dice = Dice(seed);
    let mut fast = State::new();
    let mut slow = State::new();
    fast.open(seed ^ 0xA5A5);
    slow.open(seed ^ 0xA5A5);
    let mut ticks = 0u64;
    let mut seq = 0u16;
    let mut now = 0i64;
    let mut acts: Vec<Act> = Vec::new();
    for _ in 0..humans {
        acts.push(Act::Join);
    }
    for _ in 0..bots {
        acts.push(Act::Input(0, Input::AddBot));
    }
    loop {
        for act in acts.drain(..) {
            apply(&mut fast, act);
            apply(&mut slow, act);
        }
        assert_eq!(fast, slow, "seed {seed} at {now}");
        if now >= length {
            break;
        }
        now += dice.between(1, busy as i64);
        // The engine, counting the ticks it runs.
        while fast.t < now {
            let next = fast.next_event();
            assert!(next > fast.t, "seed {seed}: no progress at {}", fast.t);
            if next > now {
                fast.t = now;
                break;
            }
            fast.t = next - 1;
            fast.tick();
            ticks += 1;
        }
        slow.advance_by_ticks(now);
        assert_eq!(fast, slow, "seed {seed} at {now}");
        // What happens now.
        match dice.below(40) {
            0 => acts.push(Act::Join),
            1 => acts.push(Act::Leave(dice.below(SLOTS as u64) as usize)),
            _ => {
                let who = dice.below(humans.max(1) as u64) as usize;
                acts.push(Act::Input(who, random_input(&mut dice, &mut seq)));
            }
        }
    }
    (fast, ticks)
}

#[test]
fn the_engine_and_the_definition_agree_with_players_only() {
    for seed in 0..6 {
        both_ways(seed, 60_000, 0, 4, 400);
    }
}

#[test]
fn the_engine_and_the_definition_agree_through_matches_with_bots() {
    let mut matches = 0;
    let mut outs = 0;
    for seed in 10..14 {
        let (room, ticks) = both_ways(seed, 500_000, 7, 2, 900);
        // Far fewer ticks than milliseconds, even with nine figures at it.
        assert!(ticks < 500_000 / 4, "seed {seed}: {ticks} ticks");
        matches += room.hap_seq;
        outs += room.fig.iter().map(|f| u32::from(f.outs)).sum::<u32>();
    }
    assert!(matches > 100);
    let _ = outs;
}

#[test]
fn the_engine_and_the_definition_agree_when_asked_every_few_ms() {
    for seed in 20..23 {
        both_ways(seed, 40_000, 5, 3, 12);
    }
}

#[test]
fn a_room_at_rest_costs_next_to_nothing() {
    let mut s = State::new();
    s.open(1);
    s.join(b"A");
    // One figure, standing: nothing can happen but the horizon.
    let mut ticks = 0;
    while s.t < 600_000 {
        let next = s.next_event();
        s.t = next - 1;
        s.tick();
        ticks += 1;
    }
    assert!(ticks <= 600_000 / 30_000 + 1, "{ticks}");
}

fn room(humans: usize, seed: u64) -> State {
    let mut s = State::new();
    s.open(seed);
    for i in 0..humans {
        assert_eq!(s.join(format!("P{i}").as_bytes()), Some(i));
    }
    s
}

#[test]
fn one_alone_runs_about_and_two_begin_a_round() {
    let mut s = room(1, 3);
    assert_eq!(s.phase, Phase::Lobby);
    assert!(s.fig[0].alive);
    s.input(0, Input::Move { seq: 1, d: (0, -1) });
    assert_eq!(s.fig[0].ack, 1);
    s.advance(1_000);
    let p = s.fig[0].pos(s.t);
    assert_eq!(p, (spawn(0).0, spawn(0).1 - 1_000 * SPEED));

    assert_eq!(s.join(b"Two"), Some(1));
    assert_eq!(s.phase, Phase::Countdown);
    assert_eq!(s.phase_end, 1_000 + COUNTDOWN);
    // Everyone stands at a place of their own and does not move.
    let (a, b) = (s.fig[0].pos(s.t), s.fig[1].pos(s.t));
    assert_ne!(a, b);
    assert!((0..SLOTS).any(|i| spawn(i) == a) && (0..SLOTS).any(|i| spawn(i) == b));
    s.advance(1_000 + COUNTDOWN - 1);
    assert_eq!(s.fig[0].pos(s.t), a);
    assert_eq!(s.phase, Phase::Countdown);
    // The step asked for before the round is taken when it begins.
    s.advance(1_000 + COUNTDOWN + 100);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.round_t0, 1_000 + COUNTDOWN);
    assert_ne!(s.fig[0].pos(s.t), a);
    assert_eq!(s.fig[1].pos(s.t), b);
}

#[test]
fn four_hits_put_a_figure_out_and_the_other_wins_the_round() {
    let mut s = room(2, 5);
    s.advance(COUNTDOWN);
    assert_eq!(s.phase, Phase::Play);
    // Stand them four metres apart in the open, 0 facing 1.
    let now = s.t;
    s.fig[0].p = (-22 * M, -22 * M);
    s.fig[0].t = now;
    s.fig[1].p = (-18 * M, -22 * M);
    s.fig[1].t = now;
    s.input(
        0,
        Input::Trigger {
            on: true,
            aim: (1, 0),
        },
    );
    // The first shot leaves at the next tick and is 4 m minus the reach away.
    let flight = i64::from((4 * M - REACH) / SHOT_SPEED) + 1;
    s.advance(now + 1 + flight - 1);
    assert_eq!(s.fig[1].hp, FULL);
    s.advance(now + 1 + flight);
    assert_eq!(s.fig[1].hp, FULL - DAMAGE);
    assert_eq!(s.fig[1].last_hit, 0);
    assert_eq!(s.hap_seq, 1);
    assert_eq!(s.haps[0].kind, hap::HIT);
    assert_eq!((s.haps[0].a, s.haps[0].b), (0, 1));
    // Three more, one every COOLDOWN.
    s.advance(now + 1 + 3 * COOLDOWN + flight - 1);
    assert!(s.fig[1].alive);
    assert_eq!(s.phase, Phase::Play);
    s.advance(now + 1 + 3 * COOLDOWN + flight);
    assert!(!s.fig[1].alive);
    assert_eq!(s.fig[0].outs, 1);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, 0);
    assert_eq!(s.fig[0].score, 1);
    let kinds: Vec<u8> = (0..s.hap_seq as usize).map(|k| s.haps[k].kind).collect();
    assert_eq!(
        kinds,
        [hap::HIT, hap::HIT, hap::HIT, hap::HIT, hap::OUT, hap::ROUND]
    );
    assert_eq!((s.haps[4].a, s.haps[4].b), (1, 0));
    // The next round begins by itself, and the one who was out stands again.
    s.advance(s.phase_end);
    assert_eq!(s.phase, Phase::Countdown);
    assert_eq!(s.round, 1);
    assert!(s.fig[1].alive);
    assert_eq!(s.fig[1].hp, FULL);
}

#[test]
fn a_wall_stops_a_shot() {
    let mut s = room(2, 5);
    s.advance(COUNTDOWN);
    let now = s.t;
    // On either side of the middle block.
    s.fig[0].p = (-6 * M, 0);
    s.fig[0].t = now;
    s.fig[1].p = (6 * M, 0);
    s.fig[1].t = now;
    s.input(
        0,
        Input::Trigger {
            on: true,
            aim: (1, 0),
        },
    );
    s.advance(now + 2);
    assert_eq!(s.n_shots, 1);
    // 4 m to the wall, less the shot's own radius.
    let gone = s.shots[0].end;
    assert_eq!(gone, now + 1 + i64::from((4 * M - SHOT) / SHOT_SPEED) + 1);
    s.input(
        0,
        Input::Trigger {
            on: false,
            aim: (1, 0),
        },
    );
    s.advance(gone);
    assert_eq!(s.n_shots, 0);
    assert_eq!(s.fig[1].hp, FULL);
    assert_eq!(s.hap_seq, 0);
}

#[test]
fn the_ring_puts_out_those_who_stay_outside() {
    let mut s = room(2, 9);
    s.advance(COUNTDOWN);
    // Both stand still: the ring passes one of them first, takes DRAIN
    // each ms, and the other has the round.
    while s.phase == Phase::Play {
        s.advance(s.t + 100);
        assert!(s.t < 100_000);
    }
    assert_eq!(s.phase, Phase::RoundEnd);
    let out = s.haps[0];
    assert_eq!((out.kind, out.b), (hap::OUT, NOBODY));
    assert_eq!(s.winner, 1 - out.a);
    assert_eq!(s.fig[s.winner as usize].score, 1);
    assert_eq!(s.fig[out.a as usize].outs, 0);
    assert_eq!(s.haps[1].kind, hap::ROUND);
}

#[test]
fn nobody_wins_a_round_that_ends_for_all_at_once() {
    let mut s = room(2, 9);
    s.advance(COUNTDOWN);
    s.ring_c = (0, 0);
    let now = s.t;
    // As far from the middle as each other.
    s.fig[0].p = (-12 * M, 5 * M);
    s.fig[0].t = now;
    s.fig[1].p = (12 * M, 5 * M);
    s.fig[1].t = now;
    assert!(geo::free(s.fig[0].p, FIGURE) && geo::free(s.fig[1].p, FIGURE));
    while s.phase == Phase::Play {
        s.advance(s.t + 100);
        assert!(s.t < 100_000);
    }
    assert_eq!(s.winner, NOBODY);
    assert!(s.fig.iter().all(|f| f.score == 0));
    let kinds: Vec<u8> = (0..3).map(|k| s.haps[k].kind).collect();
    assert_eq!(kinds, [hap::OUT, hap::OUT, hap::ROUND]);
    assert_eq!(s.haps[0].t, s.haps[1].t);
}

#[test]
fn the_ring_takes_strength_by_the_millisecond() {
    let mut s = room(2, 9);
    s.advance(COUNTDOWN);
    let t0 = s.round_t0;
    s.ring_c = (0, 0);
    let now = s.t;
    // 30 m out: the ring is 46 m and loses 96 units a ms from 8 s on.
    s.fig[0].p = (0, 0);
    s.fig[0].t = now;
    s.fig[1].p = (-23 * M, -19 * M);
    s.fig[1].t = now;
    let d = geo::isqrt(geo::dist2(s.fig[1].p, (0, 0)));
    // The first ms at which the ring is smaller than the distance.
    let passes = t0 + 8_000 + (RING - d) / 96 + 1;
    s.advance(passes - 1);
    assert!(!s.fig[1].drain);
    assert_eq!(s.fig[1].strength(s.t), FULL);
    s.advance(passes);
    assert!(s.fig[1].drain);
    assert_eq!(s.fig[1].strength(s.t), FULL - DRAIN);
    s.advance(passes + 999);
    assert_eq!(s.fig[1].strength(s.t), FULL - 1_000 * DRAIN);
    // Out when nothing is left, and the one inside has the round.
    let gone = passes - 1 + i64::from((FULL + DRAIN - 1) / DRAIN);
    s.advance(gone - 1);
    assert!(s.fig[1].alive);
    s.advance(gone);
    assert!(!s.fig[1].alive);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, 0);
}

#[test]
fn a_match_is_five_rounds_and_then_a_new_one_begins() {
    let mut s = room(1, 11);
    s.input(0, Input::AddBot);
    s.input(0, Input::AddBot);
    s.input(0, Input::AddBot);
    assert_eq!(s.present(), 4);
    assert_eq!(s.phase, Phase::Countdown);
    let mut rounds = 0;
    let mut matches = 0;
    let mut seen = 0;
    while matches == 0 {
        s.advance(s.t + 250);
        while seen < s.hap_seq {
            // Read each happening while the room still remembers it.
            assert!(s.hap_seq - seen <= HAPS as u32, "happenings were lost");
            let h = s.haps[seen as usize % HAPS];
            rounds += u32::from(h.kind == hap::ROUND);
            matches += u32::from(h.kind == hap::MATCH);
            seen += 1;
        }
        assert!(s.t < 1_000_000);
    }
    assert_eq!(rounds, u32::from(ROUNDS));
    assert_eq!(s.phase, Phase::MatchEnd);
    let wins: u32 = s.fig.iter().map(|f| u32::from(f.score)).sum();
    assert!(wins <= u32::from(ROUNDS));
    s.advance(s.phase_end);
    assert_eq!(s.phase, Phase::Countdown);
    assert_eq!(s.round, 0);
    assert!(s.fig.iter().all(|f| f.score == 0 && f.outs == 0));
}

#[test]
fn who_comes_in_during_a_round_watches_until_the_next() {
    let mut s = room(2, 13);
    s.advance(COUNTDOWN + 500);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.join(b"Late"), Some(2));
    assert!(!s.fig[2].alive && !s.fig[2].in_round);
    // It cannot move, shoot or be hit.
    s.input(2, Input::Move { seq: 1, d: (1, 0) });
    s.input(
        2,
        Input::Trigger {
            on: true,
            aim: (1, 0),
        },
    );
    s.advance(s.t + 2_000);
    assert_eq!(s.fig[2].pos(s.t), spawn(2));
    assert_eq!(s.n_shots, 0);
    // One of the two leaves: the other has the round, and the next has all.
    s.leave(0);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, 1);
    s.advance(s.phase_end);
    assert_eq!(s.phase, Phase::Countdown);
    assert!(s.fig[2].alive && s.fig[2].in_round);
}

#[test]
fn who_comes_in_during_a_countdown_is_in_the_round_at_a_place_of_its_own() {
    let mut s = room(2, 13);
    s.advance(COUNTDOWN / 2);
    assert_eq!(s.phase, Phase::Countdown);
    let end = s.phase_end;
    for _ in 0..8 {
        s.input(0, Input::AddBot);
    }
    assert_eq!(s.present(), SLOTS);
    // The countdown goes on as it was, and everyone stands apart.
    assert_eq!(s.phase_end, end);
    let mut places: Vec<P> = s.fig.iter().map(|f| f.pos(s.t)).collect();
    places.sort();
    places.dedup();
    assert_eq!(places.len(), SLOTS);
    assert!(s.fig.iter().all(|f| f.alive && f.in_round));
    s.advance(end);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(
        s.fig.iter().filter(|f| f.in_round && f.alive).count(),
        SLOTS
    );
}

#[test]
fn a_full_room_gives_a_bot_s_place_to_a_player_and_then_is_full() {
    let mut s = room(1, 17);
    for _ in 0..12 {
        s.input(0, Input::AddBot);
    }
    assert_eq!(s.present(), SLOTS);
    for k in 0..9 {
        let i = s.join(b"New").unwrap();
        assert!(!s.fig[i].bot, "join {k}");
    }
    assert_eq!(s.fig.iter().filter(|f| f.bot).count(), 0);
    assert_eq!(s.join(b"Extra"), None);
    // A bot does not take orders, and nobody speaks for another place.
    s.leave(9);
    s.input(0, Input::AddBot);
    assert!(s.fig[9].bot);
    let before = s.clone();
    s.input(9, Input::Move { seq: 5, d: (1, 0) });
    s.input(12, Input::AddBot);
    assert_eq!(s, before);
}

#[test]
fn names_are_cleaned() {
    let mut out = [0u8; NAME];
    let n = wire::clean_name("  Åsa <b>&\u{7}\n".as_bytes(), &mut out);
    assert_eq!(&out[..n], "Åsa b".as_bytes());
    let n = wire::clean_name("abcdefghijklmnop".as_bytes(), &mut out);
    assert_eq!(&out[..n], b"abcdefghijkl");
    // A character is kept whole or not at all.
    let n = wire::clean_name("aaaaaaaaaaaå".as_bytes(), &mut out);
    assert_eq!(&out[..n], b"aaaaaaaaaaa");
    assert_eq!(wire::clean_name(&[0xFF, 0xFE], &mut out), 0);
    let mut s = room(0, 1);
    let i = s.join(&[0xFF]).unwrap();
    assert_eq!(&s.fig[i].name[..s.fig[i].name_len as usize], b"Spelare");
    // A long name is a name, wherever a character of it happens to
    // fall: what comes before bytes that are no text is kept.
    let long = "ååååååååååååååååååååååååå";
    for cut in 1..long.len() {
        let n = wire::clean_name(&long.as_bytes()[..cut], &mut out);
        assert_eq!(n, (cut / 2).min(NAME / 2) * 2, "cut at {cut}");
    }
    let n = wire::clean_name(b"Ada\xFFLovelace", &mut out);
    assert_eq!(&out[..n], b"Ada");
    let i = s.join(&long.as_bytes()[..23]).unwrap();
    assert_eq!(
        &s.fig[i].name[..s.fig[i].name_len as usize],
        "åååååå".as_bytes()
    );
}

#[test]
fn who_leaves_takes_its_shots_and_its_mark_along() {
    // 0 has hit 1 three times and has a fourth shot in the air when it
    // leaves, and someone else comes in at its place. The shot is gone,
    // and whoever puts 1 out now, the newcomer did not.
    let mut s = room(3, 5);
    s.advance(COUNTDOWN);
    let now = s.t;
    for (i, x) in [(0usize, -22), (1, -18), (2, 20)] {
        s.fig[i].p = (x * M, -22 * M);
        s.fig[i].t = now;
    }
    s.input(
        0,
        Input::Trigger {
            on: true,
            aim: (1, 0),
        },
    );
    let flight = i64::from((4 * M - REACH) / SHOT_SPEED) + 1;
    s.advance(now + 1 + 2 * COOLDOWN + flight);
    assert_eq!(s.fig[1].hp, FULL - 3 * DAMAGE);
    assert_eq!(s.fig[1].last_hit, 0);
    // The fourth is fired and on its way.
    s.advance(now + 1 + 3 * COOLDOWN + 1);
    assert_eq!(s.n_shots, 1);
    s.leave(0);
    assert_eq!(s.n_shots, 0);
    assert_eq!(s.fig[1].last_hit, NOBODY);
    assert_eq!(s.join(b"Ny"), Some(0));
    s.advance(now + 1 + 3 * COOLDOWN + flight + 50);
    assert!(s.fig[1].alive);
    assert_eq!(s.fig[1].hp, FULL - 3 * DAMAGE);
    assert_eq!(s.fig[0].outs, 0);
    // The same for a bot that is taken away, and for one that gives its
    // place to a player.
    let mut s = room(1, 6);
    for _ in 0..9 {
        s.input(0, Input::AddBot);
    }
    s.advance(COUNTDOWN + 3_000);
    assert_eq!(s.phase, Phase::Play);
    assert!(s.n_shots > 0, "the bots are at it");
    let gone = s.join(b"Ny").unwrap();
    assert!(s.shots[..s.n_shots]
        .iter()
        .all(|shot| usize::from(shot.owner) != gone));
    assert!(s.fig.iter().all(|f| usize::from(f.last_hit) != gone));
}

#[test]
fn a_bot_that_stands_in_a_round_is_not_taken_out_of_it() {
    let mut s = room(1, 7);
    s.input(0, Input::AddBot);
    s.input(0, Input::AddBot);
    assert_eq!(s.present(), 3);
    // Before the round, a bot goes when it is asked to.
    s.input(0, Input::RemoveBot);
    assert_eq!(s.present(), 2);
    s.input(0, Input::AddBot);
    s.advance(COUNTDOWN);
    assert_eq!(s.phase, Phase::Play);
    // In it, the two that stand stay: taking one away would be a way to
    // decide the round.
    let before = s.clone();
    s.input(0, Input::RemoveBot);
    assert_eq!(s.present(), 3);
    assert_eq!(s.fig, before.fig);
    // One that came in to watch goes first.
    s.input(0, Input::AddBot);
    assert_eq!(s.present(), 4);
    s.input(0, Input::RemoveBot);
    assert_eq!(s.present(), 3);
    assert!(s.fig[1].bot && s.fig[2].bot && !s.fig[3].present);
    // And one that has been put out.
    s.fig[2].hp = 0;
    s.fig[2].hp_t = s.t;
    // By the definition: the engine was not told of a change made by hand.
    s.tick();
    assert!(!s.fig[2].alive);
    assert_eq!(s.phase, Phase::Play, "two still stand");
    s.input(0, Input::RemoveBot);
    assert!(!s.fig[2].present && s.fig[1].present);
    // The last bot stands, and stays.
    s.input(0, Input::RemoveBot);
    assert!(s.fig[1].present);

    // A player who comes in to a full room gets a bot's place, and
    // rather that of one that is out of the round than of one that
    // stands in it.
    let mut s = room(1, 8);
    for _ in 0..9 {
        s.input(0, Input::AddBot);
    }
    s.advance(COUNTDOWN);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.present(), 10);
    s.fig[4].hp = 0;
    s.fig[4].hp_t = s.t;
    s.tick();
    assert!(!s.fig[4].alive && s.phase == Phase::Play);
    assert_eq!(s.join(b"Ny"), Some(4));
    // With every bot standing, the last one's all the same: a player is
    // not kept out.
    let standing = (0..SLOTS)
        .filter(|&i| s.fig[i].bot && s.fig[i].alive && s.fig[i].in_round)
        .count();
    assert_eq!(standing, 8);
    assert_eq!(s.join(b"En till"), Some(9));
}

#[test]
fn a_question_is_read_as_it_was_written() {
    let inputs = [
        Input::Move {
            seq: 513,
            d: (-1, 1),
        },
        Input::Aim(-300, 7),
        Input::Trigger {
            on: true,
            aim: (5, -6),
        },
        Input::AddBot,
        Input::RemoveBot,
    ];
    let mut buf = [0u8; 64];
    let n = wire::write_ask(77, &inputs, &mut buf);
    let mut read = Vec::new();
    assert_eq!(wire::read_ask(&buf[..n], |i| read.push(i)), 77);
    assert_eq!(read, inputs);
    // Cut short or followed by something else, what came before still counts.
    let mut read = Vec::new();
    assert_eq!(wire::read_ask(&buf[..n - 20], |i| read.push(i)), 77);
    assert!(read.len() < inputs.len());
    assert_eq!(wire::read_ask(&[1, 2], |_| panic!()), 0);
    buf[4] = 99;
    assert_eq!(wire::read_ask(&buf[..n], |_| panic!()), 77);
}

#[test]
fn an_answer_is_read_as_it_was_written() {
    let (s, _) = both_ways(31, 30_000, 6, 2, 300);
    assert!(s.n_shots > 0 || s.hap_seq > 0);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, 1, 0, &mut buf);
    let mut w = World::new();
    let head = wire::read_view(&buf[..n], &mut w).unwrap();
    assert_eq!(
        (head.you, head.fresh, head.now, head.rev),
        (1, true, s.t, s.rev)
    );
    assert_eq!(head.ack, s.fig[1].ack);
    assert_eq!(w.phase, s.phase);
    assert_eq!(
        (w.round, w.winner, w.phase_end),
        (s.round, s.winner, s.phase_end)
    );
    assert_eq!(w.n_fig, s.present());
    for f in &w.fig[..w.n_fig] {
        let g = &s.fig[f.slot as usize];
        for at in [s.t, s.t + 1, s.t + 40] {
            if g.mode_end > at {
                assert_eq!(f.pos(at), g.pos(at));
            }
            assert_eq!(f.strength(at), g.strength(at).max(0));
        }
        assert_eq!(f.name().as_bytes(), &g.name[..g.name_len as usize]);
        assert_eq!(f.is(wire::flag::ALIVE), g.alive);
        assert_eq!(f.is(wire::flag::BOT), g.bot);
        assert_eq!((f.score, f.outs, f.aim), (g.score, g.outs, g.aim));
    }
    assert_eq!(w.n_shots, s.n_shots);
    for (a, b) in w.shots[..w.n_shots].iter().zip(&s.shots) {
        assert_eq!((a.id, a.owner, a.end), (b.id, b.owner, b.end));
        assert_eq!(a.pos(s.t + 3), b.pos(s.t + 3));
    }
    assert_eq!(w.n_haps, (s.hap_seq as usize).min(HAPS));
    for h in &w.haps[..w.n_haps] {
        let g = &s.haps[h.seq as usize % HAPS];
        assert_eq!((h.t, h.kind, h.a, h.b, h.at), (g.t, g.kind, g.a, g.b, g.at));
    }
    let (r, _, _) = s.ring(s.t);
    assert_eq!(w.ring(s.t), r);
    assert_eq!(w.ring_c, s.ring_c);

    // A page that has the revision is told only that it has.
    let kept = w.clone();
    let m = wire::write_view(&s, 1, s.rev, &mut buf);
    assert_eq!(m, 13);
    let head = wire::read_view(&buf[..m], &mut w).unwrap();
    assert!(!head.fresh);
    assert_eq!(w, kept);
}

#[test]
fn the_ring_a_page_draws_is_the_ring_of_the_rules() {
    let mut s = room(2, 9);
    s.advance(COUNTDOWN + 7_990);
    let mut buf = [0u8; wire::MAX_VIEW];
    let mut w = World::new();
    for _ in 0..40 {
        let n = wire::write_view(&s, 0, 0, &mut buf);
        wire::read_view(&buf[..n], &mut w).unwrap();
        // Right for every ms up to the end of the ring's stretch.
        for at in [s.t, s.t + 1, w.ring_until.min(s.t + 5_000)] {
            assert_eq!(w.ring(at), ring_at(at - s.round_t0).0, "at {at}");
        }
        if s.phase != Phase::Play {
            break;
        }
        s.advance(s.t + 1_777);
    }
}

#[test]
fn no_answer_is_longer_than_its_buffer_and_no_bytes_break_the_reader() {
    // The fullest room: ten names of twelve bytes, every shot, every happening.
    let mut s = room(SLOTS, 23);
    for f in s.fig.iter_mut() {
        f.name = *b"MMMMMMMMMMMM";
        f.name_len = NAME as u8;
    }
    s.n_shots = MAX_SHOTS;
    s.hap_seq = 1_000;
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, 0, 0, &mut buf);
    assert!(n < wire::MAX_VIEW - 1_000, "{n}");
    let mut w = World::new();
    assert!(wire::read_view(&buf[..n], &mut w).is_some());
    // Every cut of it, and noise, is refused or read; nothing panics.
    for cut in 0..n {
        let _ = wire::read_view(&buf[..cut], &mut w);
    }
    let mut dice = Dice(99);
    for _ in 0..3_000 {
        let at = dice.below(n as u64) as usize;
        let mut noisy = buf;
        noisy[at] = dice.below(256) as u8;
        let _ = wire::read_view(&noisy[..n], &mut w);
        let mut ask = [0u8; 40];
        for b in ask.iter_mut() {
            *b = dice.below(256) as u8;
        }
        let _ = wire::read_ask(&ask, |_| {});
    }
}

#[test]
fn no_question_however_wrong_breaks_a_room() {
    // Whatever bytes a player sends are read as far as they make sense
    // and acted on: the extremes of every number, at every phase.
    let mut dice = Dice(77);
    let mut s = room(2, 77);
    for _ in 0..4 {
        s.input(0, Input::AddBot);
    }
    let mut now = 0;
    let mut acted = 0u32;
    for round in 0..6_000 {
        now += dice.between(0, 40);
        s.advance(now);
        let mut ask = [0u8; 64];
        for b in ask.iter_mut() {
            *b = match dice.below(4) {
                0 => 0x00,
                1 => 0x80,
                2 => 0xFF,
                _ => dice.below(256) as u8,
            };
        }
        // Most begin with something a room understands.
        if round % 3 != 0 {
            ask[4] = dice.between(1, 5) as u8;
        }
        let who = dice.below(3) as usize;
        wire::read_ask(&ask[..dice.between(0, 64) as usize], |input| {
            acted += 1;
            s.input(who, input)
        });
        let mut view = [0u8; wire::MAX_VIEW];
        let n = wire::write_view(&s, who as u8, 0, &mut view);
        let mut w = World::new();
        assert!(wire::read_view(&view[..n], &mut w).is_some());
        // Nobody is anywhere but on the floor, whatever was asked.
        for f in s.fig.iter().filter(|f| f.present) {
            assert!(geo::free(f.pos(s.t), FIGURE), "{:?}", f.pos(s.t));
        }
    }
    assert!(acted > 2_000, "{acted}");
    assert!(s.hap_seq > 20, "a game went on all the while");
}
