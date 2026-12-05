//! The reviewer's tests (granskning 0047, fynd 15), kept as they were
//! written: by the agent that reviewed the rules, not the one that wrote
//! them. Three faults planted in the engine went through the author's
//! tests in `tests.rs` and are caught here: a shot that reaches one unit
//! short, a shot that grazes between its first and second step, and a
//! figure that touches the ring's edge for a single step.
//!
//! The author's `both_ways` compares the engine and the definition only
//! at the moments a script acts. These go further in three ways:
//!
//! 1. Every millisecond that `next_event` says may be skipped is run with
//!    `tick` and must leave the state as it was (but for `t`): the claim
//!    itself, checked directly, so a missed event that later heals is
//!    still caught.
//! 2. Humans do things on purpose: hunt and shoot each other, hover at
//!    the ring's edge, slide along walls with steps slower than the ring,
//!    send the extremes of every number, come and go in the middle of a
//!    round, act several times in the same millisecond, and stay away for
//!    longer than the horizon.
//! 3. What was reached is counted, so that the report can say which
//!    situations were exercised and which never were.

use crate::geo::{self, Mode, FIGURE, HALF, M, P};
use crate::*;

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }
    fn chance(&mut self, one_in: u64) -> bool {
        self.below(one_in) == 0
    }
}

#[derive(Default, Debug, Clone)]
struct Seen {
    ms: u64,
    engine_ticks: u64,
    mode: [[u64; 4]; 4],
    drain_on: u64,
    drain_off: u64,
    drain_flip_moving: u64,
    /// The figure's step was no longer than the ring's loss: a <= 0 in
    /// `first_crossing`.
    drain_flip_slow_step: u64,
    drain_flip_exact: u64,
    out_ring: u64,
    out_shot: u64,
    hits: u64,
    shots_fired: u64,
    most_shots: usize,
    shots_full: u64,
    phase: [u64; 5],
    rounds: u64,
    matches: u64,
    most_present: usize,
    most_humans: usize,
    joins: u64,
    joins_refused: u64,
    leaves: u64,
    long_gaps: u64,
    horizon_ticks: u64,
    slow_modes: u64,
}

fn note(before: &State, after: &State, seen: &mut Seen) {
    seen.engine_ticks += 1;
    let mut changed = false;
    for i in 0..SLOTS {
        let (a, b) = (&before.fig[i], &after.fig[i]);
        if !a.present || !b.present {
            continue;
        }
        if a.mode != b.mode {
            seen.mode[a.mode as usize][b.mode as usize] += 1;
            changed = true;
        }
        if a.drain != b.drain && a.alive && b.alive {
            if b.drain {
                seen.drain_on += 1;
            } else {
                seen.drain_off += 1;
            }
            let s = a.step();
            if s != (0, 0) {
                seen.drain_flip_moving += 1;
            }
            let (_, loss, _) = before.ring(before.t);
            let s2 = i64::from(s.0) * i64::from(s.0) + i64::from(s.1) * i64::from(s.1);
            if s != (0, 0) && loss > 0 && s2 < loss * loss {
                seen.drain_flip_slow_step += 1;
            }
            if s != (0, 0) && loss > 0 && s2 == loss * loss {
                seen.drain_flip_exact += 1;
            }
            changed = true;
        }
        if a.alive && !b.alive && before.phase == Phase::Play {
            changed = true;
        }
    }
    for k in before.hap_seq..after.hap_seq {
        let h = after.haps[k as usize % HAPS];
        match h.kind {
            hap::HIT => seen.hits += 1,
            hap::OUT => {
                if h.b == NOBODY {
                    seen.out_ring += 1
                } else {
                    seen.out_shot += 1
                }
            }
            hap::ROUND => seen.rounds += 1,
            hap::MATCH => seen.matches += 1,
            _ => {}
        }
        changed = true;
    }
    if after.n_shots > before.n_shots {
        seen.shots_fired += (after.n_shots - before.n_shots) as u64;
    }
    seen.most_shots = seen.most_shots.max(after.n_shots);
    if after.n_shots == MAX_SHOTS {
        seen.shots_full += 1;
    }
    if before.phase != after.phase {
        seen.phase[after.phase as usize] += 1;
        changed = true;
    }
    if before.rev != after.rev {
        changed = true;
    }
    if !changed && after.t - before.t >= 30_000 {
        seen.horizon_ticks += 1;
    }
}

/// A vector of units as a direction that fits an input.
fn towards(mut v: (i64, i64)) -> (i16, i16) {
    while v.0.abs() > 30_000 || v.1.abs() > 30_000 {
        v = (v.0 / 2, v.1 / 2);
    }
    (v.0 as i16, v.1 as i16)
}

const EXTREME: [i16; 9] = [i16::MIN, -32767, -1, 0, 1, 2, 43, 32766, i16::MAX];

/// What the player at `i` does now, by its way of playing.
fn play(s: &State, i: usize, way: u8, dice: &mut Dice, seq: &mut u16, out: &mut Vec<Input>) {
    let me = &s.fig[i];
    let p = me.pos(s.t);
    let nearest = s
        .fig
        .iter()
        .enumerate()
        .filter(|(j, f)| *j != i && f.present && f.alive)
        .map(|(j, f)| (geo::dist2(p, f.pos(s.t)), j))
        .min();
    let mut mv = |d: (i16, i16), out: &mut Vec<Input>| {
        *seq = seq.wrapping_add(1);
        out.push(Input::Move { seq: *seq, d });
    };
    match way {
        // As the author's script: anything.
        0 => match dice.below(10) {
            0..=4 => {
                let d = if dice.chance(5) {
                    (0, 0)
                } else {
                    (dice.between(-3, 3) as i16, dice.between(-3, 3) as i16)
                };
                mv(d, out)
            }
            5..=6 => out.push(Input::Aim(
                dice.between(-500, 500) as i16,
                dice.between(-500, 500) as i16,
            )),
            _ => out.push(Input::Trigger {
                on: !dice.chance(4),
                aim: (
                    dice.between(-500, 500) as i16,
                    dice.between(-500, 500) as i16,
                ),
            }),
        },
        // A hunter: runs at the nearest and shoots at where it is.
        1 => {
            if let Some((d2, j)) = nearest {
                let q = s.fig[j].pos(s.t);
                let to = (i64::from(q.0 - p.0), i64::from(q.1 - p.1));
                let err = (dice.between(-20_000, 20_000), dice.between(-20_000, 20_000));
                let aim = towards((to.0 + err.0, to.1 + err.1));
                out.push(Input::Trigger { on: true, aim });
                let go = if d2 > (4 * i64::from(M)).pow(2) {
                    to
                } else if dice.chance(2) {
                    (-to.1, to.0)
                } else {
                    (0, 0)
                };
                if dice.chance(2) {
                    mv(towards(go), out);
                }
            } else {
                mv(
                    (dice.between(-3, 3) as i16, dice.between(-3, 3) as i16),
                    out,
                );
            }
        }
        // At the ring's edge: out when in, in when out, sometimes still
        // just beside it, sometimes slowly.
        2 => {
            let (r, _, _) = s.ring(s.t);
            let c = s.ring_c;
            let from_c = (i64::from(p.0 - c.0), i64::from(p.1 - c.1));
            let d = geo::isqrt(geo::dist2(p, c));
            let go = if d > r {
                (-from_c.0, -from_c.1)
            } else if d + 2 * i64::from(M) > r {
                if dice.chance(3) {
                    (0, 0)
                } else if dice.chance(2) {
                    from_c
                } else {
                    (-from_c.1, from_c.0)
                }
            } else {
                from_c
            };
            mv(towards(go), out);
            if dice.chance(4) {
                out.push(Input::Trigger {
                    on: dice.chance(2),
                    aim: towards((-from_c.0, -from_c.1)),
                });
            }
        }
        // Along walls: steep into one, so the slide is slow.
        3 => {
            let slow = [1i16, 1, 2, 3, 5, 8, 43, 100][dice.below(8) as usize];
            let fast = [384i16, 100, 32767, 371, 1000][dice.below(5) as usize];
            let sx = if dice.chance(2) { 1 } else { -1 };
            let sy = if dice.chance(2) { 1 } else { -1 };
            let d = if dice.chance(2) {
                (sx * slow, sy * fast)
            } else {
                (sx * fast, sy * slow)
            };
            mv(d, out);
        }
        // The extremes of every number.
        4 => match dice.below(3) {
            0 => mv(
                (
                    EXTREME[dice.below(9) as usize],
                    EXTREME[dice.below(9) as usize],
                ),
                out,
            ),
            1 => out.push(Input::Aim(
                EXTREME[dice.below(9) as usize],
                EXTREME[dice.below(9) as usize],
            )),
            _ => out.push(Input::Trigger {
                on: !dice.chance(3),
                aim: (
                    EXTREME[dice.below(9) as usize],
                    EXTREME[dice.below(9) as usize],
                ),
            }),
        },
        // Stands and holds the trigger at the nearest.
        5 => {
            if let Some((_, j)) = nearest {
                let q = s.fig[j].pos(s.t);
                out.push(Input::Trigger {
                    on: true,
                    aim: towards((i64::from(q.0 - p.0), i64::from(q.1 - p.1))),
                });
            }
        }
        // Slides so that its step is exactly the ring's loss on one axis.
        _ => {
            // step_towards((a, b), 384) with a small: x = round(384 a / len).
            // (96, 372), (64, 379), (56, 380), (32, 383) and their mirrors.
            let pairs = [(96i16, 372i16), (64, 379), (56, 380), (32, 383), (12, 384)];
            let (a, b) = pairs[dice.below(5) as usize];
            let sx = if dice.chance(2) { 1 } else { -1 };
            let sy = if dice.chance(2) { 1 } else { -1 };
            let d = if dice.chance(2) {
                (sx * a, sy * b)
            } else {
                (sx * b, sy * a)
            };
            mv(d, out);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Act {
    Join,
    Leave(usize),
    Input(usize, Input),
}

fn apply(s: &mut State, act: Act) -> Option<Option<usize>> {
    match act {
        Act::Join => Some(s.join(b"Prov")),
        Act::Leave(i) => {
            s.leave(i);
            None
        }
        Act::Input(i, input) => {
            s.input(i, input);
            None
        }
    }
}

struct Cfg {
    length: i64,
    humans: usize,
    bots: usize,
    /// The longest ordinary pause between moments, in ms.
    busy: i64,
    /// One moment in so many is followed by a pause of up to 70 s.
    long_gap: u64,
    /// One moment in so many has someone come or go.
    churn: u64,
    /// One moment in so many has a bot added or removed.
    bot_churn: u64,
}

fn both_ways(seed: u64, cfg: &Cfg, seen: &mut Seen) {
    let mut dice = Dice(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0xDEAD_BEEF);
    let mut def = State::new();
    let mut eng = State::new();
    def.open(seed ^ 0x5EED);
    eng.open(seed ^ 0x5EED);
    let mut ways = [0u8; SLOTS];
    for w in ways.iter_mut() {
        *w = dice.below(7) as u8;
    }
    let mut seq = 0u16;
    let mut now = 0i64;
    let mut acts: Vec<Act> = Vec::new();
    for _ in 0..cfg.humans {
        acts.push(Act::Join);
    }
    for _ in 0..cfg.bots {
        acts.push(Act::Input(0, Input::AddBot));
    }
    loop {
        for act in acts.drain(..) {
            let a = apply(&mut def, act);
            let b = apply(&mut eng, act);
            assert_eq!(a, b);
            if let Some(got) = a {
                if got.is_some() {
                    seen.joins += 1
                } else {
                    seen.joins_refused += 1
                }
            }
            assert!(def == eng, "seed {seed} at {now} after {act:?}");
        }
        let present = def.present();
        let humans = def.fig.iter().filter(|f| f.present && !f.bot).count();
        seen.most_present = seen.most_present.max(present);
        seen.most_humans = seen.most_humans.max(humans);
        if now >= cfg.length {
            break;
        }
        let gap = if dice.chance(cfg.long_gap) {
            seen.long_gaps += 1;
            dice.between(5_000, 70_000)
        } else if dice.chance(3) {
            dice.between(1, 3)
        } else {
            dice.between(1, cfg.busy)
        };
        now += gap;
        seen.ms += gap as u64;

        // The definition, one ms at a time, held against what the engine
        // says may be skipped.
        while def.t < now {
            let next = def.next_event();
            assert!(next > def.t, "seed {seed}: no progress at {}", def.t);
            let before = def.clone();
            let stop = (next - 1).min(now);
            while def.t < stop {
                def.tick();
                let t = def.t;
                def.t = before.t;
                assert!(
                    def == before,
                    "seed {seed}: the tick at {t} changed the room, but next_event at {} said {next}",
                    before.t
                );
                def.t = t;
            }
            if next <= now {
                let mut was = before;
                was.t = def.t;
                def.tick();
                note(&was, &def, seen);
            }
        }
        eng.advance(now);
        assert!(def == eng, "seed {seed} at {now}: advance differs");
        seen.phase[def.phase as usize] += 0;

        // What happens now: one thing, or several at the same moment.
        let n = if dice.chance(6) {
            dice.between(2, 5)
        } else {
            1
        };
        for _ in 0..n {
            if dice.chance(cfg.churn) {
                if dice.chance(2) {
                    acts.push(Act::Join);
                } else {
                    let i = dice.below(SLOTS as u64) as usize;
                    acts.push(Act::Leave(i));
                    seen.leaves += u64::from(def.fig[i].present);
                    // And sometimes straight back in, the same ms.
                    if dice.chance(3) {
                        acts.push(Act::Join);
                    }
                }
                continue;
            }
            let who = dice.below(SLOTS as u64) as usize;
            if dice.chance(cfg.bot_churn) {
                acts.push(Act::Input(
                    who,
                    if dice.chance(2) {
                        Input::AddBot
                    } else {
                        Input::RemoveBot
                    },
                ));
                continue;
            }
            if !def.fig[who].present || def.fig[who].bot {
                continue;
            }
            if dice.chance(60) {
                ways[who] = dice.below(7) as u8;
            }
            let mut inputs = Vec::new();
            play(&def, who, ways[who], &mut dice, &mut seq, &mut inputs);
            for input in inputs {
                acts.push(Act::Input(who, input));
            }
        }
    }
    for f in def.fig.iter().filter(|f| f.present) {
        assert!(geo::free(f.pos(def.t), FIGURE));
        let s = f.step();
        if s != (0, 0) && s.0.abs() < 96 && s.1.abs() < 96 {
            seen.slow_modes += 1;
        }
    }
}

fn seeds(var: &str, default: u64) -> u64 {
    std::env::var(var)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Many rooms of many kinds. `REVIEW_SEEDS` and `REVIEW_FIRST` choose
/// how many and which; `REVIEW_MS` how long each runs.
#[test]
fn review_no_tick_before_next_event_changes_anything() {
    let first = seeds("REVIEW_FIRST", 1);
    let count = seeds("REVIEW_SEEDS", 40);
    let length = seeds("REVIEW_MS", 400_000) as i64;
    let mut seen = Seen::default();
    for seed in first..first + count {
        let mut pick = Dice(seed ^ 0xC0FFEE);
        let cfg = Cfg {
            length,
            humans: pick.between(1, 10) as usize,
            bots: pick.between(0, 9) as usize,
            busy: [12, 60, 400, 900][pick.below(4) as usize],
            long_gap: [40, 200, 1_000_000][pick.below(3) as usize],
            churn: [15, 60, 400][pick.below(3) as usize],
            bot_churn: [12, 80, 1_000][pick.below(3) as usize],
        };
        both_ways(seed, &cfg, &mut seen);
    }
    println!("{seen:#?}");
}

fn at(a: P, s: P, j: i64) -> (i64, i64) {
    (
        i64::from(a.0) + i64::from(s.0) * j,
        i64::from(a.1) + i64::from(s.1) * j,
    )
}

/// `first_within` over the whole range a room can give it: two things
/// anywhere on the floor, any two steps, as far ahead as the horizon.
#[test]
fn review_meeting_over_the_whole_range() {
    let mut dice = Dice(41);
    let reach = i64::from(REACH) * i64::from(REACH);
    let mut hits = 0u32;
    for round in 0..40_000u32 {
        let span = i64::from(2 * HALF);
        let dp = match round % 4 {
            0 => (
                dice.between(-span, span) as i32,
                dice.between(-span, span) as i32,
            ),
            1 => (
                dice.between(-2 * i64::from(REACH), 2 * i64::from(REACH)) as i32,
                dice.between(-2 * i64::from(REACH), 2 * i64::from(REACH)) as i32,
            ),
            _ => (
                dice.between(-6 * i64::from(M), 6 * i64::from(M)) as i32,
                dice.between(-6 * i64::from(M), 6 * i64::from(M)) as i32,
            ),
        };
        let u = if dice.chance(3) {
            geo::step_towards(
                (
                    (-dp.0 / 16 + dice.between(-9_000, 9_000) as i32).clamp(-32_000, 32_000),
                    (-dp.1 / 16 + dice.between(-9_000, 9_000) as i32).clamp(-32_000, 32_000),
                ),
                SHOT_SPEED,
            )
        } else {
            geo::step_towards(
                (
                    dice.between(-32_768, 32_767) as i32,
                    dice.between(-32_768, 32_767) as i32,
                ),
                SHOT_SPEED,
            )
        };
        let v = match dice.below(4) {
            0 => (0, 0),
            1 => (dice.between(-384, 384) as i32, 0),
            2 => (0, dice.between(-384, 384) as i32),
            _ => geo::step_towards(
                (
                    dice.between(-32_768, 32_767) as i32,
                    dice.between(-32_768, 32_767) as i32,
                ),
                SPEED,
            ),
        };
        let du = if dice.chance(20) {
            (0, 0)
        } else {
            (u.0 - v.0, u.1 - v.1)
        };
        let lo = dice.between(1, 2);
        let hi = lo
            + if round % 16 == 0 {
                dice.between(0, 30_000)
            } else {
                dice.between(0, 1_300)
            };
        let slow = (lo..=hi).find(|&k| {
            let q = at(dp, du, k);
            q.0 * q.0 + q.1 * q.1 <= reach
        });
        let fast = geo::first_within(dp, du, REACH, lo, hi);
        assert_eq!(fast, slow, "{dp:?} {du:?} {lo}..={hi}");
        hits += u32::from(fast.is_some_and(|k| k > lo));
    }
    assert!(hits > 500, "{hits}");
}

/// `first_crossing` for every kind of step a figure can have, the slow
/// ones of a slide included: slower than the ring, and exactly as fast.
#[test]
fn review_crossing_for_slow_and_exact_steps() {
    let mut dice = Dice(43);
    let mut found = [0u32; 3];
    for round in 0..60_000u32 {
        let loss = [0i64, 32, 56, 64, 96][dice.below(5) as usize];
        let r = match dice.below(4) {
            0 => dice.between(0, 3_000),
            _ => dice.between(0, RING),
        };
        let du: P = match round % 6 {
            0 => (0, 0),
            1 => (loss as i32 * if dice.chance(2) { 1 } else { -1 }, 0),
            2 => (0, loss as i32 * if dice.chance(2) { 1 } else { -1 }),
            3 => (dice.between(-100, 100) as i32, 0),
            4 => (
                dice.between(-100, 100) as i32,
                dice.between(-100, 100) as i32,
            ),
            _ => geo::step_towards(
                (
                    dice.between(-32_768, 32_767) as i32,
                    dice.between(-32_768, 32_767) as i32,
                ),
                SPEED,
            ),
        };
        // Near the edge, anywhere on the floor seen from a drifted
        // middle, or exactly on the edge.
        let dp: P = match dice.below(4) {
            0 => (
                dice.between(-i64::from(HALF + RING_DRIFT), i64::from(HALF + RING_DRIFT)) as i32,
                dice.between(-i64::from(HALF + RING_DRIFT), i64::from(HALF + RING_DRIFT)) as i32,
            ),
            1 => (r as i32, 0),
            2 => (0, -(r as i32)),
            _ => {
                let a = geo::step_towards(
                    (
                        dice.between(-1_000, 1_000) as i32,
                        dice.between(-1_000, 1_000) as i32,
                    ),
                    1_000,
                );
                let d = r + dice.between(-30_000, 30_000);
                (
                    (i64::from(a.0) * d / 1_000) as i32,
                    (i64::from(a.1) * d / 1_000) as i32,
                )
            }
        };
        let lo = 1;
        let most = if round % 8 == 0 { 16_000 } else { 3_000 };
        let hi = dice
            .between(1, most)
            .min(if loss > 0 { r / loss } else { i64::MAX });
        if hi < lo {
            continue;
        }
        let out = |k: i64| {
            let rk = r - loss * k;
            let q = at(dp, du, k);
            q.0 * q.0 + q.1 * q.1 > rk * rk
        };
        let s2 = i64::from(du.0) * i64::from(du.0) + i64::from(du.1) * i64::from(du.1);
        let kind = match s2.cmp(&(loss * loss)) {
            std::cmp::Ordering::Less => 0,
            std::cmp::Ordering::Equal => 1,
            std::cmp::Ordering::Greater => 2,
        };
        for outside in [false, true] {
            let slow = (lo..=hi).find(|&k| out(k) != outside);
            let fast = geo::first_crossing(dp, du, r, loss, outside, lo, hi);
            assert_eq!(
                fast, slow,
                "{dp:?} {du:?} r {r} loss {loss} {outside} hi {hi}"
            );
            found[kind] += u32::from(fast.is_some_and(|k| k > 1));
        }
    }
    println!(
        "crossings found later than the first step: slower {}, exact {}, faster {}",
        found[0], found[1], found[2]
    );
    assert!(found.iter().all(|&n| n > 300), "{found:?}");
}

/// The walking rule with the slowest steps there are: a slide of one
/// unit a ms goes on for minutes.
#[test]
fn review_mode_ends_for_the_slowest_slides() {
    let mut dice = Dice(47);
    let mut seen = [0u32; 4];
    let mut longest = 0i64;
    for round in 0..400u32 {
        let w = geo::WALLS[dice.below(geo::WALLS.len() as u64) as usize];
        let slow = [1i32, 1, 2, 3, 7][dice.below(5) as usize];
        let fast = [384i32, 383, 300][dice.below(3) as usize];
        let sgn = |d: &mut Dice| if d.chance(2) { 1 } else { -1 };
        let (p, d): (P, P) = match round % 4 {
            0 => (
                (w.x0 - FIGURE, dice.between(w.y0.into(), w.y1.into()) as i32),
                (fast, slow * sgn(&mut dice)),
            ),
            1 => (
                (w.x1 + FIGURE, dice.between(w.y0.into(), w.y1.into()) as i32),
                (-fast, slow * sgn(&mut dice)),
            ),
            2 => (
                (dice.between(w.x0.into(), w.x1.into()) as i32, w.y0 - FIGURE),
                (slow * sgn(&mut dice), fast),
            ),
            _ => (
                (dice.between(w.x0.into(), w.x1.into()) as i32, w.y1 + FIGURE),
                (slow * sgn(&mut dice), -fast),
            ),
        };
        if !geo::free(p, FIGURE) {
            continue;
        }
        let mode = geo::choose(p, d);
        seen[mode as usize] += 1;
        let s = mode.step(d);
        let limit = 700_000;
        let slow_end = (1..limit).find(|&j| {
            let q = at(p, s, j);
            geo::choose((q.0 as i32, q.1 as i32), d) != mode
        });
        let fast_end = geo::mode_ends(p, d, mode).filter(|&j| j < limit);
        assert_eq!(fast_end, slow_end, "{p:?} {d:?} {mode:?}");
        longest = longest.max(fast_end.unwrap_or(0));
    }
    println!("modes {seen:?}, the longest slide {longest} ms");
    assert!(seen[Mode::AlongX as usize] > 20 && seen[Mode::AlongY as usize] > 20);
}

/// A step from any direction an input can carry.
#[test]
fn review_every_extreme_direction_gives_a_step() {
    for &x in &EXTREME {
        for &y in &EXTREME {
            for speed in [SPEED, SHOT_SPEED] {
                let s = geo::step_towards((i32::from(x), i32::from(y)), speed);
                if (x, y) == (0, 0) {
                    assert_eq!(s, (0, 0));
                    continue;
                }
                let len = geo::isqrt(geo::dist2(s, (0, 0)));
                assert!((len - i64::from(speed)).abs() <= 1, "{x} {y}: {s:?}");
            }
        }
    }
}

/// A room left alone for as long as a server keeps it, and then some:
/// the engine against the definition over six hours in one call.
#[test]
fn review_six_hours_in_one_call() {
    let mut eng = State::new();
    eng.open(5);
    eng.join(b"A");
    for _ in 0..9 {
        eng.input(0, Input::AddBot);
    }
    let mut ticks = 0u64;
    let end = 6 * 60 * 60 * 1000;
    while eng.t < end {
        let next = eng.next_event();
        eng.t = next - 1;
        eng.tick();
        ticks += 1;
    }
    println!(
        "six hours of one idle player and nine bots: {ticks} ticks, {} happenings, rev {}",
        eng.hap_seq, eng.rev
    );
}

/// A shot that only grazes: nearest between two steps, a few units
/// inside or outside the reach there. The corner neither the author's
/// random cases nor the reviewer's first ones reach (the planted fault
/// M14 in /tmp/review/mut went through all of them).
#[test]
fn review_grazing_meetings_right_after_the_first_step() {
    let mut dice = Dice(53);
    let reach2 = i64::from(REACH) * i64::from(REACH);
    let (mut hits, mut at_second, mut misses) = (0u32, 0u32, 0u32);
    for _ in 0..400_000u32 {
        // A relative step, and a line that passes the middle at about
        // the reach, nearest somewhere within the first few steps.
        let du = loop {
            let u = geo::step_towards(
                (
                    dice.between(-32_768, 32_767) as i32,
                    dice.between(-32_768, 32_767) as i32,
                ),
                SHOT_SPEED,
            );
            let v = if dice.chance(3) {
                (0, 0)
            } else {
                geo::step_towards(
                    (
                        dice.between(-32_768, 32_767) as i32,
                        dice.between(-32_768, 32_767) as i32,
                    ),
                    SPEED,
                )
            };
            let d = (u.0 - v.0, u.1 - v.1);
            if d != (0, 0) {
                break d;
            }
        };
        let len = geo::isqrt(geo::dist2(du, (0, 0))).max(1);
        // The foot of the perpendicular: `off` from the middle, to one side.
        let off = i64::from(REACH) + dice.between(-60, 60);
        let side = if dice.chance(2) { 1 } else { -1 };
        let foot = (
            -i64::from(du.1) * off * side / len,
            i64::from(du.0) * off * side / len,
        );
        // Nearest after `turn` thousandths of a step.
        let turn = dice.between(0, 4_000);
        let dp = (
            (foot.0 - i64::from(du.0) * turn / 1_000) as i32,
            (foot.1 - i64::from(du.1) * turn / 1_000) as i32,
        );
        let lo = dice.between(1, 2);
        let hi = lo + dice.between(0, 6);
        let slow = (lo..=hi).find(|&k| {
            let q = at(dp, du, k);
            q.0 * q.0 + q.1 * q.1 <= reach2
        });
        let fast = geo::first_within(dp, du, REACH, lo, hi);
        assert_eq!(fast, slow, "{dp:?} {du:?} {lo}..={hi}");
        match fast {
            Some(k) if k == lo + 1 => at_second += 1,
            Some(_) => hits += 1,
            None => misses += 1,
        }
    }
    println!("grazing: {hits} met at once or later, {at_second} at the second step looked at, {misses} never");
    assert!(at_second > 1_000 && misses > 1_000);
}

/// A figure that only touches the ring's edge: its path a tangent to the
/// ring a few units inside or outside it, nearest between two steps, so
/// that it is on the other side for a step or two or not at all. The
/// corner the planted fault M22 went through every other test by.
#[test]
fn review_grazing_crossings_of_the_ring() {
    let mut dice = Dice(59);
    let mut seen = [0u32; 4];
    for round in 0..600_000u32 {
        let loss = [0i64, 0, 0, 32, 56, 64, 96][dice.below(7) as usize];
        // Small rings as often as large ones: the smaller the ring, the
        // more a few steps bend away from it.
        let r = match dice.below(4) {
            0 => dice.between(500, 5_000),
            1 => dice.between(5_000, 60_000),
            2 => dice.between(60_000, 600_000),
            _ => dice.between(600_000, RING),
        };
        let du: P = match round % 3 {
            0 => (
                dice.between(-384, 384) as i32,
                dice.between(-384, 384) as i32,
            ),
            1 => (
                dice.between(-120, 120) as i32,
                dice.between(-120, 120) as i32,
            ),
            _ => geo::step_towards(
                (
                    dice.between(-32_768, 32_767) as i32,
                    dice.between(-32_768, 32_767) as i32,
                ),
                SPEED,
            ),
        };
        if du == (0, 0) {
            continue;
        }
        let len = geo::isqrt(geo::dist2(du, (0, 0))).max(1);
        let lo = 1;
        let hi = dice
            .between(1, 60)
            .min(if loss > 0 { r / loss } else { i64::MAX });
        if hi < lo {
            continue;
        }
        // How far the steps looked at bend away from a tangent, and the
        // foot of the perpendicular about that near the edge.
        let sag = (hi * len) * (hi * len) / (8 * r) + 3 + loss * hi;
        let off = (r + dice.between(-sag, sag)).max(0);
        let side = if dice.chance(2) { 1 } else { -1 };
        let foot = (
            -i64::from(du.1) * off * side / len,
            i64::from(du.0) * off * side / len,
        );
        let turn = dice.between(0, hi * 1_000);
        let dp = (
            (foot.0 - i64::from(du.0) * turn / 1_000) as i32,
            (foot.1 - i64::from(du.1) * turn / 1_000) as i32,
        );
        let out = |k: i64| {
            let rk = r - loss * k;
            let q = at(dp, du, k);
            q.0 * q.0 + q.1 * q.1 > rk * rk
        };
        // On the other side for one step only, somewhere in the middle.
        let blip = (lo + 1..hi).any(|k| out(k) != out(k - 1) && out(k) != out(k + 1));
        seen[3] += u32::from(blip);
        for outside in [false, true] {
            let slow = (lo..=hi).find(|&k| out(k) != outside);
            let fast = geo::first_crossing(dp, du, r, loss, outside, lo, hi);
            assert_eq!(
                fast, slow,
                "{dp:?} {du:?} r {r} loss {loss} {outside} hi {hi}"
            );
            match fast {
                Some(1) => seen[0] += 1,
                Some(_) => seen[1] += 1,
                None => seen[2] += 1,
            }
        }
    }
    println!(
        "grazing the ring: {} at the first step, {} later, {} never; {} paths were on the other side for a single step",
        seen[0], seen[1], seen[2], seen[3]
    );
    assert!(
        seen[1] > 20_000 && seen[2] > 20_000 && seen[3] > 1_000,
        "{seen:?}"
    );
}
