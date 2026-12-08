//! Review 0050 (`docs/reviews/0050-arena-hojd.md`): the reviewer's own
//! trials of the ground with heights.
//!
//! They hold the engine against one step a millisecond on the three maps
//! as they are played and at heights where things only just fit, a whole
//! room against a shadow of every figure stepped for itself, and the
//! promises a player could try to break: no figure is ever in a solid,
//! off the floor or lifted by more than its jump and a stair's step, and
//! a jump asked for in the freeze, in the air or by a figure that is out
//! is none. They walk the bots' ways on foot, and look from one team's
//! yard into the other's.
//!
//! Three of them are ignored and red. They show what the review found
//! and did not mend: a jump or a crate in a yard of Hamnen shows the
//! other yard, a bot can walk to and fro at a stair, and many moves at
//! once make the room forget where a figure was.

use crate::geo::{self, Body, Ground, Solid, Want, FIGURE, JUMP, M, P, STEP};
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
    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
    /// What a player with any weapon could want of the ground.
    fn want(&mut self) -> Want {
        want_of(
            self.below(WEAPONS.len() as u64) as u8,
            self.below(256) as u8,
            !self.one_in(6),
            self.one_in(5),
            self.one_in(9),
            self.one_in(4),
        )
    }
}

/// Whether a figure's square about `q` lies over or under any of `w`:
/// written out again here, not taken from the ground.
fn over(q: P, w: &Solid) -> bool {
    q.0 > w.x0 - FIGURE && q.0 < w.x1 + FIGURE && q.1 > w.y0 - FIGURE && q.1 < w.y1 + FIGURE
}

/// The solid a body shares room with, if any: every solid is asked. One
/// whose top is no more than `slack` above the feet does not count.
fn inside(ground: &Ground<'_>, b: &Body, slack: i32) -> Option<Solid> {
    ground
        .solids
        .iter()
        .find(|w| over(b.p, w) && w.z1 > b.z + slack && w.z0 < b.z + b.height())
        .copied()
}

/// What a body may never be, whatever was asked of it: off the floor,
/// under it, or sharing room with a solid.
fn holds(ground: &Ground<'_>, b: &Body, what: &str) {
    let (bx, by) = (ground.hx - FIGURE, ground.hy - FIGURE);
    assert!(
        b.p.0.abs() <= bx && b.p.1.abs() <= by,
        "{what}: off the floor: {b:?}"
    );
    assert!(b.z >= 0, "{what}: under the floor: {b:?}");
    if let Some(w) = inside(ground, b, STEP) {
        panic!("{what}: {b:?} is in {w:?}");
    }
}

/// How a body got as high as it is: the rise of the jump it is in, and
/// whether it is in one.
#[derive(Clone, Copy, Default)]
struct Rise {
    jumped: bool,
    by_speed: i32,
}

impl Rise {
    /// A step took `before` to `after`; `jump` says the body was told to
    /// jump just before it. No step lifts a body more than a stair's
    /// step besides its own speed, only a jump from the ground gives it
    /// speed upwards, and a jump's speed lifts it a metre and no more.
    fn step(&mut self, before: &Body, jump: bool, after: &Body, what: &str) {
        if jump && !before.air {
            *self = Rise {
                jumped: true,
                by_speed: 0,
            };
        }
        let start = if jump && !before.air { JUMP } else { before.vz };
        let dz = after.z - before.z;
        if before.air || (jump && !before.air) {
            let by = start.max(0);
            assert!(
                dz <= by.max(STEP),
                "{what}: lifted {dz} at speed {start}: {before:?} to {after:?}"
            );
            self.by_speed += dz.min(by).max(0);
        } else {
            assert!(
                dz <= STEP,
                "{what}: up {dz} in a step: {before:?} to {after:?}"
            );
        }
        if after.air && after.vz > 0 {
            assert!(self.jumped, "{what}: rising without a jump: {after:?}");
            assert!(after.vz <= JUMP, "{what}: {after:?}");
        }
        assert!(
            self.by_speed <= M,
            "{what}: a jump rose {} units: {after:?}",
            self.by_speed
        );
        if !after.air {
            *self = Rise::default();
        }
    }
}

/// A body somewhere on a map where it fits: on the floor or on a solid,
/// near a solid more often than not, ducking where it cannot stand.
fn somewhere(dice: &mut Dice, ground: &Ground<'_>) -> Option<Body> {
    let p = if dice.one_in(3) {
        (
            dice.between(-i64::from(ground.hx), i64::from(ground.hx)) as i32,
            dice.between(-i64::from(ground.hy), i64::from(ground.hy)) as i32,
        )
    } else {
        let w = ground.solids[dice.below(ground.solids.len() as u64) as usize];
        let reach = i64::from(2 * FIGURE);
        (
            dice.between(i64::from(w.x0) - reach, i64::from(w.x1) + reach) as i32,
            dice.between(i64::from(w.y0) - reach, i64::from(w.y1) + reach) as i32,
        )
    };
    let mut b = ground.stand(p, dice.between(0, 6 * i64::from(M)) as i32);
    if !ground.fits(b.p, b.z, geo::STAND) {
        b.ducked = true;
    }
    if inside(ground, &b, 0).is_some() || !ground.fits(b.p, b.z, b.height()) {
        return None;
    }
    Some(b)
}

/// On the three maps as they are played: every run the ground finds is
/// the steps taken one by one, a walk by runs ends where a walk by steps
/// ends, and no body is ever in a solid, off the floor, or lifted by
/// more than its jump and a stair's step.
///
/// A body's feet may be in a solid no higher than a step for a moment:
/// over two steps of a stair at once it is on the lower one first and on
/// the higher the next millisecond. Counted once by the reviewer: 18 of
/// the trial's 1.9 million steps, never two in a row.
#[test]
fn review_runs_are_steps_on_the_maps_as_played() {
    let mut dice = Dice(50);
    let (mut runs, mut steps) = (0u64, 0u64);
    let (mut jumps, mut landings, mut kept_down, mut stairs) = (0u32, 0u32, 0u32, 0u32);
    for map in maps::MAPS.iter() {
        let ground = map.ground();
        let mut rounds = 0;
        while rounds < 260 {
            let Some(mut b) = somewhere(&mut dice, &ground) else {
                continue;
            };
            rounds += 1;
            let mut slow = b;
            let mut rise = Rise::default();
            let mut left = 2_400i64;
            while left > 0 {
                let want = dice.want();
                let jump = dice.one_in(3);
                let span = dice.between(1, 700).min(left);
                let began = b;
                if jump {
                    jumps += u32::from(!b.air);
                    b.jump();
                    slow.jump();
                }
                let start = b;
                // The first step of the stretch is the one a jump shows in.
                let mut told = jump;
                let mut todo = span;
                let mut seen = |before: Body, after: &Body, told: &mut bool| {
                    let from = if *told { began } else { before };
                    rise.step(&from, *told, after, map.name);
                    *told = false;
                    holds(&ground, after, map.name);
                    landings += u32::from(before.air && !after.air && after.z > 0);
                    kept_down += u32::from(before.ducked && after.ducked && !want.duck);
                    stairs += u32::from(!before.air && !after.air && after.z > before.z);
                };
                while todo > 0 {
                    let run = ground.run(&b, &want);
                    runs += 1;
                    let n = run.n.min(todo);
                    for k in 1..=n {
                        let before = slow;
                        ground.step(&mut slow, &want);
                        steps += 1;
                        assert_eq!(
                            slow,
                            b.on(run.s, run.vz, k),
                            "{}: step {k} of a run of {} from {b:?} wanting {want:?}",
                            map.name,
                            run.n
                        );
                        seen(before, &slow, &mut told);
                    }
                    b = b.on(run.s, run.vz, n);
                    todo -= n;
                    if todo == 0 {
                        break;
                    }
                    // The step after a run is taken for itself.
                    let before = slow;
                    ground.step(&mut b, &want);
                    ground.step(&mut slow, &want);
                    steps += 1;
                    todo -= 1;
                    assert_eq!(b, slow, "{}: the step after a run", map.name);
                    seen(before, &slow, &mut told);
                }
                // The same stretch by runs, from the body it began as.
                assert_eq!(ground.walk(start, &want, span), slow, "{}", map.name);
                left -= span;
            }
        }
    }
    for (what, n) in [
        ("jumps", jumps),
        ("landings on a solid", landings),
        ("ms kept down under something", kept_down),
        ("steps up a stair", stairs),
    ] {
        assert!(n >= 100, "{what}: {n}");
    }
    assert!(runs * 6 < steps, "{runs} runs for {steps} steps");
}

/// A room with two players in it, on the map numbered `map`.
fn room_on(map: u8) -> (State, [usize; 2]) {
    let setup = Setup::on(map);
    let mut s = State::new();
    s.open(u64::from(map));
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let b = s.join(b"Tva").unwrap();
    assert_eq!(s.map, map);
    (s, [a, b])
}

/// How many of the latest milliseconds of each figure the trial keeps.
const PAST: usize = 1 << 10;

/// A whole room against a shadow of every figure. The shadow takes one
/// [`Ground::step`] a millisecond and nothing else: no runs, no courses.
/// Two players head for places on the map by the bots' own ways, up the
/// stairs and onto the ledges, jumping and ducking as they go, with moves
/// stamped up to half a second back and a little ahead. Every
/// millisecond every figure of the room is where its shadow is; a move
/// that reaches back starts from the body the shadow was at that moment;
/// the room brought forward by [`State::advance`] is the room ticked;
/// and nobody is ever in a solid or off the floor.
#[test]
fn review_a_room_moves_every_figure_one_step_a_millisecond() {
    let (mut bot_jumps, mut back, mut player_jumps, mut high) = (0u32, 0u32, 0u32, 0u32);
    let mut walked = 0u32;
    for map in 0..maps::MAPS.len() as u8 {
        let (mut slow, players) = room_on(map);
        let mut fast = slow.clone();
        let mut dice = Dice(500 + u64::from(map));
        let the_map = slow.the_map();
        let ground = slow.ground();
        // (Arena 7: on a map where everyone is on their own the players
        // head for the places of its ways, which go up the stairs of its
        // houses; the lattice does not hold so large a map.)
        let alone = the_map.plays(mode::LAST);
        let mut nav = nav::Nav::new();
        if !alone {
            nav.build(the_map);
        }
        let the_ways = ways::of(map);
        let place = |k: usize| {
            if alone {
                let a = the_ways.at[k % the_ways.len()];
                (a.0, a.1)
            } else {
                the_map.spot(k)
            }
        };
        let mut shadow = [Body::REST; SLOTS];
        let mut want = [Want::NOTHING; SLOTS];
        for i in 0..SLOTS {
            shadow[i] = slow.fig[i].body(0);
            want[i] = slow.fig[i].want;
        }
        let mut past = vec![[Body::REST; SLOTS]; PAST];
        past[0] = shadow;
        let mut goal = [0usize; 2];
        let mut seq = [0u16; 2];
        let mut now = 0i64;
        while now < 48_000 {
            let stop = now + dice.between(1, 90);
            while slow.t < stop {
                let round = (slow.round, slow.matches);
                slow.tick();
                let t = slow.t;
                let fresh = (slow.round, slow.matches) != round;
                for i in 0..SLOTS {
                    let f = &slow.fig[i];
                    let got = f.body(t);
                    if fresh {
                        shadow[i] = got;
                    } else {
                        let mut b = shadow[i];
                        ground.step(&mut b, &want[i]);
                        if got != b && f.bot {
                            // A bot that is stuck jumps as it thinks.
                            b.jump();
                            bot_jumps += 1;
                        }
                        assert_eq!(got, b, "{}: figure {i} at {t}", the_map.name);
                        shadow[i] = b;
                    }
                    want[i] = f.want;
                    holds(&ground, &got, the_map.name);
                    high += u32::from(!got.air && got.z >= M);
                }
                past[t as usize % PAST] = shadow;
            }
            now = stop;
            fast.advance(now);
            assert_eq!(fast, slow, "{} at {now}", the_map.name);
            for (k, &i) in players.iter().enumerate() {
                // The players are here to walk: nothing puts them out.
                slow.fig[i].hp = FULL;
                fast.fig[i].hp = FULL;
                walked += u32::from(slow.fig[i].alive && slow.phase == Phase::Play);
                if dice.one_in(3) {
                    continue;
                }
                seq[k] = seq[k].wrapping_add(1);
                let seq = seq[k];
                let f = &slow.fig[i];
                let p = f.body(now).p;
                let spots = if alone {
                    the_ways.len()
                } else {
                    the_map.spot_count()
                };
                if dice.one_in(60) || geo::dist2(p, place(goal[k])) < i64::from(2 * M).pow(2) {
                    goal[k] = dice.below(spots as u64) as usize;
                }
                let q = if alone {
                    place(goal[k])
                } else {
                    nav.toward(p, goal[k], 3).unwrap_or(place(goal[k]))
                };
                let yaw = trig::yaw_of(i64::from(q.0 - p.0), i64::from(q.1 - p.1));
                let dir = ((yaw >> 8) as i64 + dice.between(-12, 12)) as u8;
                let input = match dice.below(12) {
                    0..=7 => Input::Move {
                        seq,
                        t: now - dice.between(-30, 500),
                        dir,
                        moving: !dice.one_in(8),
                        walking: dice.one_in(7),
                        duck: dice.one_in(5),
                        jump: dice.one_in(3),
                    },
                    8 => Input::Hand {
                        seq,
                        slot: dice.below(3) as u8,
                    },
                    9 => Input::Buy {
                        seq,
                        item: [1u8, 3, 4, 5, 6, 100, 101][dice.below(7) as usize],
                    },
                    10 => Input::Scope {
                        seq,
                        on: dice.one_in(2),
                    },
                    _ => Input::Shot {
                        seq,
                        t: now - dice.between(0, 300),
                        yaw,
                        pitch: dice.between(-2_000, 2_000) as i16,
                        force: 0,
                    },
                };
                // What the move must start from: the body the shadow was
                // at the moment the room takes it from.
                let mut start = None;
                if let Input::Move { t, jump, .. } = input {
                    let from = t.clamp(f.settled.max(now - LAG), now);
                    let mut b = past[from as usize % PAST][i];
                    if jump && f.alive && slow.may_walk() {
                        player_jumps += u32::from(!b.air);
                        b.jump();
                    }
                    back += u32::from(from < now);
                    start = Some((from, b));
                }
                slow.input(i, input);
                fast.input(i, input);
                if let Some((from, start)) = start {
                    let c = slow.fig[i].course();
                    assert_eq!(
                        (c.t, c.b),
                        (from, start),
                        "{}: a move at {now}",
                        the_map.name
                    );
                    assert_eq!(c.w, slow.fig[i].want);
                    let mut b = start;
                    past[from as usize % PAST][i] = b;
                    for t in from + 1..=now {
                        ground.step(&mut b, &c.w);
                        holds(&ground, &b, the_map.name);
                        past[t as usize % PAST][i] = b;
                    }
                    shadow[i] = b;
                }
                // A shot may have put someone out: it stops where it is.
                for j in 0..SLOTS {
                    let g = &slow.fig[j];
                    assert_eq!(g.body(now), shadow[j], "{}: after {input:?}", the_map.name);
                    want[j] = g.want;
                }
            }
        }
        assert!(slow.round >= 1 && slow.phase != Phase::Lobby);
    }
    assert!(
        back > 500 && player_jumps > 100 && high > 5_000 && walked > 2_000,
        "{back} moves reached back, {player_jumps} jumps, {high} ms on something a metre up, \
         {walked} moments of a player in play"
    );
    // Bots jump only when they are stuck; the trial need not see it.
    let _ = bot_jumps;
}

/// A page of a player's own making asks for jumps the rules do not give.
/// In the freeze a jump is none, and none is saved up for when the round
/// begins; a figure that is out does not jump or walk; and a player who
/// asks for a jump in every question, stamped anywhere from long ago to
/// a little ahead, is never higher over level ground than one jump.
#[test]
fn review_a_jump_is_none_in_the_freeze_when_out_or_in_the_air() {
    for map in 0..maps::MAPS.len() as u8 {
        let (mut s, players) = room_on(map);
        let me = players[0];
        let ground = s.ground();
        // The first of the team's places on level ground: the trial
        // below asks for that.
        let side = s.side(s.fig[me].team);
        let m = s.the_map();
        let flat = |p: P| {
            (-3..=3).all(|dx| {
                (-3..=3).all(|dy| ground.support((p.0 + dx * M / 4, p.1 + dy * M / 4), 3 * M) == 0)
            })
        };
        // (Arena 7: where everyone is on their own, the places they wake.)
        let home = (0..m.wake.len().max(5))
            .map(|k| {
                if m.plays(mode::LAST) {
                    (m.wake[k % m.wake.len()].0, m.wake[k % m.wake.len()].1)
                } else {
                    m.spawn(side, k)
                }
            })
            .find(|&p| flat(p))
            .expect("a place on level ground");
        let yaw = s.fig[me].yaw;
        s.place(me, home, yaw);
        let mut dice = Dice(9 + u64::from(map));
        let mut seq = 0u16;
        let mut ask = |s: &mut State, back: i64, moving: bool, duck: bool| {
            seq = seq.wrapping_add(1);
            let t = s.t - back;
            s.input(
                me,
                Input::Move {
                    seq,
                    t,
                    dir: 64,
                    moving,
                    walking: false,
                    duck,
                    jump: true,
                },
            );
        };
        // The freeze: asked every few ms, the figure stays on the ground
        // where it stands.
        assert_eq!(s.phase, Phase::Freeze);
        let at = s.fig[me].body(s.t);
        while s.t < FREEZE - 1 {
            ask(&mut s, dice.between(-20, 600), true, false);
            let b = s.fig[me].body(s.t);
            assert_eq!(
                (b.p, b.z, b.air),
                (at.p, at.z, false),
                "in the freeze at {}",
                s.t
            );
            let next = s.t + dice.between(1, 40);
            s.advance(next.min(FREEZE - 1));
        }
        // The round begins: no jump was saved, and none can be stamped
        // back into the freeze.
        s.advance(FREEZE);
        assert_eq!(s.phase, Phase::Play);
        assert!(!s.fig[me].body(s.t).air);
        s.advance(FREEZE + 10);
        ask(&mut s, 300, false, false);
        let b = s.fig[me].body(s.t);
        assert!(
            b.air && b.z - at.z <= 10 * geo::JUMP,
            "a jump stamped into the freeze begins when the round does: {b:?}"
        );
        // Keep the bots from ending the round.
        for j in 0..SLOTS {
            if j != me {
                s.fig[j].trigger = false;
                s.fig[j].mind.think_at = i64::MAX;
            }
        }
        // Level ground about the figure: a jump in every question, and
        // the feet are never more than a metre up, nor rising but by a
        // jump from the ground.
        let level = (-3..=3).all(|dx| {
            (-3..=3)
                .all(|dy| ground.support((at.p.0 + dx * M / 4, at.p.1 + dy * M / 4), 3 * M) == 0)
        });
        assert!(
            level,
            "{}: the first place is on level ground",
            s.the_map().name
        );
        let mut top = 0;
        let mut flights = 0;
        let mut was = s.fig[me].body(s.t);
        for _ in 0..4_000 {
            ask(&mut s, dice.between(-20, 600), false, dice.one_in(3));
            let next = s.t + dice.between(1, 3);
            s.advance(next);
            let b = s.fig[me].body(s.t);
            assert_eq!(b.p, at.p);
            assert!(b.z <= at.z + M, "{b:?}");
            top = top.max(b.z - at.z);
            flights += u32::from(!was.air && b.air);
            was = b;
        }
        assert_eq!(top, M, "it did jump");
        // A flight takes 800 ms: asked without end, no more of them fit.
        assert!(
            flights > 3 && i64::from(flights) <= (s.t - FREEZE) / 800 + 1,
            "{flights}"
        );
        // Out: it neither jumps nor walks, whatever its page asks.
        s.advance(s.t + 1_000);
        let foe = (0..SLOTS)
            .find(|&j| s.fig[j].team != s.fig[me].team)
            .unwrap();
        s.put_out(me, foe, weapons::PISTOL, 0);
        let lies = s.fig[me].body(s.t);
        assert!(!lies.air);
        for _ in 0..300 {
            ask(&mut s, dice.between(-20, 600), true, dice.one_in(2));
            let next = s.t + dice.between(1, 5);
            s.advance(next);
            let b = s.fig[me].body(s.t);
            assert_eq!((b.p, b.z, b.air), (lies.p, lies.z, false), "out at {}", s.t);
        }
    }
}

/// The eyes of a figure in the yard a team begins in, and the heads of
/// figures standing on the ground of the other team's yard: `eyes` gives
/// the heights of the eye over each place of the yard.
fn seen_across(
    map: &maps::Map,
    eyes: impl Fn(&Ground<'_>, P) -> Vec<i64>,
) -> (u32, Option<(P, i64, P)>) {
    let ground = map.ground();
    let (x0, y0, x1, y1) = map.buy;
    let step = M / 2;
    let mut places = Vec::new();
    let mut y = y0 + step / 2;
    while y < y1 {
        let mut x = x0 + step / 2;
        while x < x1 {
            places.push((x, y));
            x += step;
        }
        y += step;
    }
    let stands = |p: &P| ground.fits(*p, 0, geo::STAND) && ground.support(*p, 0) == 0;
    let heads: Vec<P> = places.iter().copied().filter(stands).collect();
    let (mut seen, mut first) = (0, None);
    for a in &places {
        for z in eyes(&ground, *a) {
            let eye = (i64::from(a.0), i64::from(a.1), z);
            for b in &heads {
                let head = (-i64::from(b.0), -i64::from(b.1), shot::UP.head);
                if shot::clear(&ground, eye, head) {
                    seen += 1;
                    first.get_or_insert((*a, z, (-b.0, -b.1)));
                }
            }
        }
    }
    (seen, first)
}

/// What the maps promise ("nobody in one team's yard sees into the
/// other's") is tried by the author's test for eyes and heads of figures
/// standing on the ground. A figure in its yard can also jump, and stand
/// on the crates there. This holds the promise for those: an eye at the
/// top of a jump from the ground, and an eye standing on anything in the
/// yard a jump gets a figure onto, see no head of a figure standing on
/// the ground of the other yard.
///
/// It does not hold on Hamnen: the row of containers before each yard is
/// 2.5 m high, an eye at the top of a jump is at 2.6 m and one on a
/// yard's crate at 2.8 m, and both look over the row and through the
/// gaps of the other team's.
#[test]
fn review_no_one_in_a_yard_sees_into_the_other_from_a_jump_or_a_crate() {
    for map in maps::MAPS.iter() {
        let (seen, first) = seen_across(map, |ground, p| {
            let mut eyes = Vec::new();
            if ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0 {
                eyes.push(shot::EYE + i64::from(M));
            }
            // What a jump from the ground gets it onto here.
            let top = ground.support(p, M);
            if top > 0 && ground.fits(p, top, geo::STAND) {
                eyes.push(i64::from(top) + shot::EYE);
            }
            eyes
        });
        assert_eq!(seen, 0, "{}: e.g. {first:?}", map.name);
    }
}

/// The same trial as the one above for what does hold today, so that it
/// stays so: on Kvarteret and Ruinen neither a jump nor a crate in the
/// yard shows a head standing in the other yard, and on no map does an
/// eye standing on the ground, on a grid twice as fine as the author's.
#[test]
fn review_the_yards_are_hidden_from_the_ground_and_two_of_them_from_a_jump() {
    for map in maps::MAPS.iter() {
        let jumps = map.name != "Hamnen";
        let (seen, first) = seen_across(map, |ground, p| {
            let mut eyes = Vec::new();
            if ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0 {
                eyes.push(shot::EYE);
                if jumps {
                    eyes.push(shot::EYE + i64::from(M));
                }
            }
            let top = ground.support(p, M);
            if jumps && top > 0 && ground.fits(p, top, geo::STAND) {
                eyes.push(i64::from(top) + shot::EYE);
            }
            eyes
        });
        assert_eq!(seen, 0, "{}: e.g. {first:?}", map.name);
    }
}

/// A weapon's running speed, in units a millisecond.
fn arena_speed(weapon: u8) -> i32 {
    crate::speed_of(weapon, false, false)
}

/// A figure that heads where [`nav::Nav`] sends it as a bot does: it
/// thinks every `think` ms (a bot: 180 to 279) or when it is where it
/// was sent, whichever comes first, turns to one of 64 ways,
/// and jumps every other time it has not got a quarter of a metre
/// further. How long it takes from place `k` of `team` to within three
/// metres of `spot`, or `None` when it is not there in a minute.
fn on_foot(
    map: &maps::Map,
    nav: &mut nav::Nav,
    (team, k, spot): (u8, usize, usize),
    weapon: u8,
    mut think: impl FnMut() -> i64,
) -> Option<i64> {
    let ground = map.ground();
    let goal = map.spot(spot);
    let mut b = ground.stand(map.spawn(team, k), map.spawn_z);
    let (mut ms, mut was, mut stuck) = (0i64, b.p, 0u32);
    while geo::dist2(b.p, goal) >= i64::from(3 * M).pow(2) {
        if ms >= 60_000 {
            return None;
        }
        let q = nav.toward(b.p, spot, 3)?;
        let yaw = trig::yaw_of(i64::from(q.0 - b.p.0), i64::from(q.1 - b.p.1));
        let dir = ((yaw.wrapping_add(512) >> 10) << 2) as u8;
        if ms > 0 && geo::dist2(b.p, was) < i64::from(M / 4).pow(2) {
            stuck += 1;
            if stuck.is_multiple_of(2) {
                b.jump();
            }
        } else {
            stuck = 0;
        }
        was = b.p;
        let want = want_of(weapon, dir, true, false, false, false);
        // As a bot since the review: it thinks again when it is where
        // the way sent it, and no sooner than 80 ms on.
        let speed = i64::from(arena_speed(weapon));
        let arrive = (geo::isqrt(geo::dist2(b.p, q)) / speed.max(1)).max(80);
        let n = think().min(arrive);
        b = ground.walk(b, &want, n);
        holds(&ground, &b, map.name);
        ms += n;
    }
    Some(ms)
}

/// The bots' ways are ways on foot, not only on the lattice they are
/// worked out on: from every place a team begins at, a figure led as a
/// bot is led comes to every spot of the map, with every weapon's speed.
/// On Hamnen and Kvarteret every one of them is there within 25 s. On
/// Ruinen all but a few are: see the trial below.
#[test]
fn review_the_ways_of_the_bots_lead_to_the_spots_on_foot() {
    let mut dice = Dice(7);
    for map in maps::MAPS.iter() {
        let mut nav = nav::Nav::new();
        nav.build(map);
        let (mut walks, mut there, mut longest) = (0u32, 0u32, 0i64);
        for weapon in [weapons::KNIFE, weapons::PISTOL, weapons::SNIPER] {
            for team in 0..2u8 {
                for k in 0..5 {
                    for spot in 0..map.spot_count() {
                        let ms = on_foot(map, &mut nav, (team, k, spot), weapon, || {
                            dice.between(180, 279)
                        });
                        walks += 1;
                        there += u32::from(ms.is_some());
                        longest = longest.max(ms.unwrap_or(0));
                    }
                }
            }
        }
        assert_eq!(there, walks, "{}", map.name);
        assert!(longest < 25_000, "{}: {longest} ms", map.name);
    }
}

/// Where a way goes up a stair and turns at its top, a bot led by
/// [`nav::Nav::toward`] can walk to and fro for as long as it is not
/// disturbed. The way is told three squares ahead "over open ground",
/// and a square of a stair counts as open because down goes anywhere:
/// the straight line cuts the stair's corner, the figure's middle comes
/// over the square beside the stair, whose way leads back down and round
/// to the stair's foot, and from there the same again.
///
/// Seen at the temple's west stair on Ruinen, on the way to the spots
/// south-east of it (a few walks in a thousand never arrive), and at the
/// west stair of the square on Kvarteret for a figure that thinks at an
/// even pace. Every walk should arrive.
#[test]
fn review_no_bot_walks_to_and_fro_at_a_stair() {
    let mut dice = Dice(7);
    for map in maps::MAPS.iter() {
        let mut nav = nav::Nav::new();
        nav.build(map);
        for round in 0..12 {
            for team in 0..2u8 {
                for k in 0..5 {
                    for spot in 0..map.spot_count() {
                        let weapon = [weapons::KNIFE, weapons::PISTOL, weapons::RIFLE][round % 3];
                        let even = round < 3;
                        let ms = on_foot(map, &mut nav, (team, k, spot), weapon, || {
                            if even {
                                230
                            } else {
                                dice.between(180, 279)
                            }
                        });
                        assert!(
                            ms.is_some(),
                            "{}: from place {team}/{k} to spot {spot} {:?}, round {round}",
                            map.name,
                            map.spot(spot)
                        );
                    }
                }
            }
        }
    }
}

/// Heights at which things only just fit or only just do not: a step,
/// two, a figure standing or ducking, a jump, and those less or more a
/// step, each now and then a unit off.
fn edge_height(dice: &mut Dice) -> i32 {
    let base = [
        STEP,
        2 * STEP,
        3 * STEP,
        geo::DUCK - STEP,
        geo::DUCK,
        geo::DUCK + STEP,
        geo::STAND - STEP,
        geo::STAND,
        geo::STAND + STEP,
        geo::STAND + 2 * STEP,
        M,
        M + STEP,
        M + geo::DUCK,
        M + geo::STAND,
    ][dice.below(14) as usize];
    base + [0, 0, 0, 1, -1, 20, -20][dice.below(7) as usize]
}

/// The author's trial of runs against steps lays out solids whose
/// heights are quarters and eighths of a metre, and the maps' are
/// twentieths. A step is 0.3 m and a figure 1.8 or 1.25, so "exactly a
/// step up", "exactly as high as the room under it" and the units either
/// side of them come up in neither. Here they are all there is: boxes
/// that touch and pile, with bottoms and tops at the heights where a run
/// has to end one millisecond sooner or later.
#[test]
fn review_runs_are_steps_at_heights_that_only_just_fit() {
    let mut dice = Dice(1_050);
    let (mut runs, mut steps, mut roofs, mut kept_down, mut stairs) =
        (0u64, 0u64, 0u32, 0u32, 0u32);
    for round in 0..2_500 {
        let mut solids: Vec<Solid> = Vec::new();
        let half = M / 2;
        for _ in 0..dice.between(3, 9) {
            let x0 = dice.between(-6, 5) as i32 * half;
            let y0 = dice.between(-6, 5) as i32 * half;
            let (w, d) = (
                dice.between(1, 4) as i32 * half,
                dice.between(1, 4) as i32 * half,
            );
            // A little off the lattice now and then, so that edges meet a
            // figure's side at any unit.
            let off = if dice.one_in(3) {
                dice.between(-400, 400) as i32
            } else {
                0
            };
            let (z0, z1) = match dice.below(4) {
                0 | 1 => (0, edge_height(&mut dice)),
                2 => {
                    let z0 = edge_height(&mut dice);
                    (z0, z0 + edge_height(&mut dice))
                }
                _ => {
                    let z0 = edge_height(&mut dice);
                    (z0, z0 + dice.between(1, 3) as i32 * STEP)
                }
            };
            solids.push(Solid {
                x0: x0 + off,
                y0,
                x1: x0 + off + w,
                y1: y0 + d,
                z0,
                z1,
                look: 0,
            });
        }
        let ground = Ground::plain(&solids, 5 * M, 5 * M);
        let Some(mut b) = somewhere(&mut dice, &ground) else {
            continue;
        };
        let mut slow = b;
        let mut left = 1_500i64;
        while left > 0 {
            let want = dice.want();
            if dice.one_in(3) {
                b.jump();
                slow.jump();
            }
            let mut todo = dice.between(1, 500).min(left);
            left -= todo;
            while todo > 0 {
                let run = ground.run(&b, &want);
                runs += 1;
                let n = run.n.min(todo);
                for k in 1..=n {
                    ground.step(&mut slow, &want);
                    steps += 1;
                    assert_eq!(
                        slow,
                        b.on(run.s, run.vz, k),
                        "round {round}: step {k} of a run of {} from {b:?} wanting {want:?} among {solids:?}",
                        run.n
                    );
                }
                b = b.on(run.s, run.vz, n);
                todo -= n;
                if todo == 0 {
                    break;
                }
                let before = slow;
                ground.step(&mut b, &want);
                ground.step(&mut slow, &want);
                steps += 1;
                todo -= 1;
                assert_eq!(b, slow, "round {round}");
                assert!(
                    inside(&ground, &slow, STEP).is_none(),
                    "round {round}: {slow:?} among {solids:?}"
                );
                roofs += u32::from(before.air && before.vz > 0 && slow.vz == 0 && slow.air);
                kept_down += u32::from(before.ducked && slow.ducked && !want.duck);
                stairs += u32::from(!before.air && !slow.air && slow.z > before.z);
            }
        }
    }
    for (what, n, least) in [
        ("met a roof", roofs, 100),
        ("kept down under something", kept_down, 100),
        ("stepped up", stairs, 20),
    ] {
        assert!(n >= least, "{what}: {n}");
    }
    assert!(runs * 4 < steps, "{runs} runs for {steps} steps");
}

/// A shot is tested against where the others were when it was fired, up
/// to [`LAG`] back, and for that a figure keeps its last [`HIST`] courses.
/// Every move of its player is a course. A page of a player's own making
/// that says "go on as I do" once a millisecond fills the list in 24 ms,
/// and the room no longer knows where the figure was before that: asked
/// for 300 ms back it answers with where the figure was 24 ms ago, more
/// than a metre on, and a shot aimed at what its shooter saw misses.
///
/// This was so in v0.5.0 too; it is not of this change. A figure's own
/// moves should not make the room forget what it needs for the shots of
/// others.
#[test]
fn review_a_figure_s_past_is_not_forgotten_for_its_own_moves() {
    let (mut s, players) = room_on(0);
    let other = players[1];
    s.advance(FREEZE + 1_000);
    for j in 0..SLOTS {
        s.fig[j].trigger = false;
        s.fig[j].mind.think_at = i64::MAX;
    }
    let go = |seq: u16, t: i64| Input::Move {
        seq,
        t,
        dir: 0,
        moving: true,
        walking: false,
        duck: false,
        jump: false,
    };
    // It runs for half a second, as any page would have it.
    let t0 = s.t;
    s.input(other, go(1, t0));
    let mut honest = s.clone();
    honest.advance(t0 + 500);
    // The same, but through the last 30 ms it says so again every ms.
    s.advance(t0 + 470);
    for k in 0..30u16 {
        s.advance(t0 + 471 + i64::from(k));
        let t = s.t;
        s.input(other, go(2 + k, t));
    }
    assert_eq!(s.t, honest.t);
    assert_eq!(s.fig[other].body(s.t), honest.fig[other].body(s.t));
    // Where it was 300 ms ago is the same in both rooms.
    let (then, told) = (honest.body_at(other, t0 + 200), s.body_at(other, t0 + 200));
    assert_eq!(
        told.p,
        then.p,
        "{} units apart",
        geo::isqrt(geo::dist2(then.p, told.p))
    );
}

// ---- the second round: the mending of findings 1 to 3 (095d343) -----------

/// Every height a figure could stand at over `p` in a yard, whether or
/// not it can get there: the ground, and the top of anything up to two
/// jumps high that it fits on.
fn standing_heights(ground: &Ground<'_>, p: P) -> Vec<i32> {
    let mut all = Vec::new();
    if ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0 {
        all.push(0);
    }
    for w in ground.solids {
        if over(p, w)
            && w.z1 <= 2 * (M + STEP)
            && ground.support(p, w.z1) == w.z1
            && ground.fits(p, w.z1, geo::STAND)
            && !all.contains(&w.z1)
        {
            all.push(w.z1);
        }
    }
    all
}

/// What is seen of the other yard from every height a figure could
/// stand at in its own, standing there and at the top of a jump from
/// there (a jump from a yard's crate has the eye 3.8 m up): pairs of an
/// eye and the head of a figure standing on the ground of the other
/// yard, and one of them.
fn seen_from_every_height(map: &maps::Map) -> (u32, Option<(P, i64, P)>) {
    seen_across(map, |ground, p| {
        let mut eyes = Vec::new();
        for z in standing_heights(ground, p) {
            eyes.push(i64::from(z) + shot::EYE);
            eyes.push(i64::from(z) + shot::EYE + i64::from(M));
        }
        eyes
    })
}

/// Finding 1 once more, wider than the first trial. With the second row
/// of containers nobody on Hamnen sees a head standing in the other yard
/// from any height it could stand at in its own, nor from a jump there;
/// on Kvarteret nobody did.
#[test]
fn review_hamnen_s_and_kvarteret_s_yards_are_hidden_from_every_height_and_jump() {
    for map in maps::MAPS.iter().filter(|m| m.name != "Ruinen") {
        let (seen, first) = seen_from_every_height(map);
        assert_eq!(seen, 0, "{}: e.g. {first:?}", map.name);
    }
}

/// On Ruinen the broken wall before each yard is 2.8 to 3.5 m high and
/// the blocks in the yard 1.2 m. Standing on a block the eye is at 2.8 m
/// and sees nothing; at the top of a jump from one it is at 3.8 m, over
/// the wall, and sees heads standing in the other yard. It was so before
/// the mending of Hamnen too; the first trial did not jump from a block.
#[test]
fn review_ruinen_s_yards_are_hidden_from_every_height_and_jump() {
    let map = &maps::MAPS[2];
    assert_eq!(map.name, "Ruinen");
    let (seen, first) = seen_from_every_height(map);
    assert_eq!(seen, 0, "e.g. {first:?}");
}

/// The upper row of containers on Hamnen lies over the three ways out of
/// each yard, 2.5 m up. A figure still walks out by each of them
/// standing, and jumping as it goes: its head meets the container and it
/// goes on. (That the bots find their way out is the trial of their ways
/// on foot, above.)
#[test]
fn review_the_ways_out_of_hamnen_s_yards_are_walked_standing_and_jumping() {
    let map = &maps::MAPS[0];
    assert_eq!(map.name, "Hamnen");
    let ground = map.ground();
    let east = want_of(weapons::KNIFE, 64, true, false, false, false);
    for gap in [-14, 0, 14] {
        for jumping in [false, true] {
            let mut b = ground.stand((-23 * M, gap * M), 0);
            for _ in 0..12 {
                if jumping {
                    b.jump();
                }
                b = ground.walk(b, &east, 250);
                assert!(!b.ducked, "{b:?}");
            }
            // Past the row, whose far side is 18.5 m from the middle.
            assert!(
                b.p.0 > -18 * M,
                "the way out at y {gap}, jumping {jumping}: {b:?}"
            );
        }
    }
}

/// A page of a player's own making sends something every one to three
/// ms for a while: by `ways` moves only (0), the knife and the pistol in
/// turn only (1), or both (2). The moves are stamped now, ahead and far
/// back, with jumps and ducks. After each, a figure whose memory is full
/// must still remember a course from [`LAG`] ago or before: a shot
/// stamped that far back is tried against where the figure was.
fn full_memory_reaches_back(ways: u8, rounds: u8) {
    let mut dice = Dice(3 + u64::from(ways));
    for round in 0..rounds {
        let (mut s, players) = room_on(round % 3);
        let other = players[1];
        s.advance(FREEZE + 1_000);
        for j in 0..SLOTS {
            s.fig[j].trigger = false;
            s.fig[j].mind.think_at = i64::MAX;
        }
        let mut seq = 0u16;
        for _ in 0..1_500 {
            let next = s.t + dice.between(1, 3);
            s.advance(next);
            let now = s.t;
            seq += 1;
            let input = if ways == 1 || (ways == 2 && dice.one_in(2)) {
                Input::Hand {
                    seq,
                    slot: 1 + (seq % 2) as u8,
                }
            } else {
                Input::Move {
                    seq,
                    t: now - dice.between(-20, 600),
                    dir: dice.below(256) as u8,
                    moving: !dice.one_in(5),
                    walking: dice.one_in(4),
                    duck: dice.one_in(4),
                    jump: dice.one_in(3),
                }
            };
            s.input(other, input);
            let f = &s.fig[other];
            if usize::from(f.hist_len) == HIST {
                let oldest = f.hist[(usize::from(f.hist_at) + 1) % HIST].t;
                assert!(
                    oldest <= now - LAG,
                    "round {round}: after {input:?} at {now} the oldest course it remembers \
                     is from {oldest}, {} ms ago",
                    now - oldest
                );
            }
        }
    }
}

/// Finding 3 once more: `State::moved` now refuses a move that would
/// push a course younger than [`LAG`] out of a figure's memory. It holds
/// against moves of every kind, on every map.
#[test]
fn review_a_full_memory_reaches_back_a_lag_whatever_moves_a_page_sends() {
    full_memory_reaches_back(0, 9);
}

/// But a move is not the only thing that makes a course: so does taking
/// another weapon in hand (`State::take`, and `scope` and `buy`, by way
/// of `rewalk`), and those are not held back. The knife and the pistol
/// in turn, 24 times a few ms apart, and the oldest course the room
/// remembers is some 50 ms old: a shot stamped 400 ms back is tried
/// against where the figure was 50 ms ago, up to 1.8 m on. The figure
/// cannot fire while it does this, but it can cross open ground.
#[test]
fn review_a_full_memory_reaches_back_a_lag_when_weapons_are_taken_in_turn() {
    full_memory_reaches_back(1, 3);
    full_memory_reaches_back(2, 3);
}

// ---- the third round: the mending of the second round's findings (ba99b69) --

/// One way to a new course is still open to a player: reloading with the
/// scope up lowers the scope (`State::reload`), which changes how fast
/// the figure goes and so begins a course, and nothing asks whether the
/// figure's memory has room for it. One such course is enough. Moves a
/// millisecond apart fill the memory until the room refuses them, with a
/// single course left from before; the reload then pushes that one out,
/// and the room no longer knows where the figure was [`LAG`] ago.
///
/// It takes the heavy rifle with a round fired, and works once for each
/// reload: far less than what the review first found, but not nothing.
#[test]
fn review_a_full_memory_reaches_back_a_lag_after_a_reload_with_the_scope_up() {
    let (mut s, players) = room_on(0);
    let other = players[1];
    s.advance(FREEZE + 1_000);
    for j in 0..SLOTS {
        s.fig[j].trigger = false;
        s.fig[j].mind.think_at = i64::MAX;
    }
    {
        let f = &mut s.fig[other];
        let w = weapons::get(weapons::SNIPER);
        f.primary = weapons::SNIPER;
        f.hand = 0;
        f.mag[0] = w.magazine - 1;
        f.spare[0] = w.spare;
        f.scoped = true;
    }
    let mut seq = 0u16;
    for k in 0..40 {
        s.advance(s.t + 1);
        seq += 1;
        s.input(
            other,
            Input::Move {
                seq,
                t: s.t,
                dir: k as u8,
                moving: true,
                walking: false,
                duck: false,
                jump: false,
            },
        );
    }
    let oldest = |s: &State| {
        let f = &s.fig[other];
        assert_eq!(usize::from(f.hist_len), HIST);
        f.hist[(usize::from(f.hist_at) + 1) % HIST].t
    };
    // So far the room has kept what it needs.
    assert!(oldest(&s) <= s.t - LAG);
    s.advance(s.t + 1);
    s.input(other, Input::Reload { seq: seq + 1 });
    assert!(s.fig[other].reload_end != NEVER, "it reloads");
    assert!(
        oldest(&s) <= s.t - LAG,
        "after the reload the oldest course it remembers is {} ms old",
        s.t - oldest(&s)
    );
}

// ---- Review 0054 (`docs/reviews/0054-arena-4.md`) ----------------------------

/// A room with one person in it and bots filling the teams, the round
/// on, with everyone but the person and one figure of the other team
/// out of the way; the two a metre apart on level ground, the person
/// with the knife in hand facing the other.
fn review_0054_knife_duel() -> (State, usize, usize) {
    let mut s = State::new();
    s.open(5);
    let me = s.join(b"Prov").unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    let foe = (0..SLOTS)
        .find(|&j| s.fig[j].team != s.fig[me].team)
        .unwrap();
    for j in 0..SLOTS {
        if j != me && j != foe {
            s.fig[j].alive = false;
            s.fig[j].trigger = false;
        }
    }
    s.fig[foe].bot = false;
    s.fig[foe].trigger = false;
    s.fig[foe].armour = 0;
    let ground = s.ground();
    let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
    let (a, b) = (-15..15)
        .flat_map(|y| (-25..25).map(move |x| ((x * M, y * M), (x * M + M, y * M))))
        .find(|&(a, b)| flat(a) && flat(b))
        .expect("level ground");
    s.place(me, a, 16_384);
    s.place(foe, b, 49_152);
    s.fig[me].hand = 2;
    s.fig[me].ready = 0;
    s.fig[me].last_stamp = -10_000;
    s.fig[me].last_shot = -10_000;
    (s, me, foe)
}

/// A pull of the knife by `me` at the chest of `foe`, now, with `force`;
/// whether the room took it.
fn review_0054_strike(s: &mut State, me: usize, foe: usize, seq: u16, force: u8) -> bool {
    let eye = s.eye_at(me, s.t);
    let q = s.pos_at(foe, s.t);
    let (dx, dy) = (i64::from(q.0) - eye.0, i64::from(q.1) - eye.1);
    let yaw = trig::yaw_of(dx, dy);
    let flat = geo::isqrt(dx * dx + dy * dy);
    let pitch = trig::pitch_of(flat, (shot::UP.top + shot::UP.stomach) / 2 - shot::EYE);
    let before = s.fig[me].shots;
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw,
            pitch,
            force,
        },
    );
    s.fig[me].shots != before
}

/// Finding 1, the room's half. The heavy blow is "slower" (an interval
/// of 1 000 ms against the slash's 450), but the room counts a pull's
/// interval from the pull before it to this one, with this pull's
/// weapon: the wait is before a heavy blow, not after it. So a slash
/// 460 ms after a heavy blow is taken, and the two take 105 of a figure
/// without armour, which is out, in under half a second. The page waits
/// the whole second after a heavy blow (`Client::pull_with`); a page of
/// one's own does not have to.
#[test]
fn review_0054_after_the_heavy_blow_the_knife_waits_its_time() {
    let (mut s, me, foe) = review_0054_knife_duel();
    assert!(
        review_0054_strike(&mut s, me, foe, 1, FORCE),
        "the heavy blow"
    );
    let after_heavy = s.fig[foe].hp;
    assert_eq!(FULL - after_heavy, 65);
    let t = s.t;
    s.advance(t + 460);
    let took = review_0054_strike(&mut s, me, foe, 2, 0);
    assert!(
        !took,
        "a slash 460 ms after the heavy blow was taken: the other figure has {} left, alive: {}",
        s.fig[foe].hp, s.fig[foe].alive
    );
}

/// The take-over, from every slot a page can name: nothing in the
/// freeze, nothing while the player stands, nothing after the round is
/// decided, nothing in a room that does not allow it; and while out in a
/// round that is on, a bot of the player's own team that stands, and no
/// other figure. A take-over never makes more of a team stand than stood
/// before, and the next round both the player and the bot stand again.
#[test]
fn review_0054_a_take_over_is_of_a_standing_bot_of_the_team_and_nothing_else() {
    let alive = |s: &State| -> Vec<(bool, u8)> { s.fig.iter().map(|f| (f.alive, f.hp)).collect() };
    let standing = |s: &State, team: u8| {
        s.fig
            .iter()
            .filter(|f| f.present && f.alive && f.team == team)
            .count()
    };
    for takeover in [true, false] {
        let mut s = State::new();
        s.open(11);
        let setup = Setup {
            takeover,
            ..Setup::DEFAULT
        };
        let me = s.join_with(b"Prov", Some(setup)).unwrap();
        // A second person, who goes to the other team: no bot, and not
        // the player's to take.
        let other = s.join(b"Tva").unwrap();
        let team = s.fig[me].team;
        assert_ne!(s.fig[other].team, team);
        let mut seq = 0u16;
        let mut every_slot = |s: &mut State, what: &str| {
            for slot in 0..=255u8 {
                let before = alive(s);
                seq = seq.wrapping_add(1);
                s.input(me, Input::Take { seq, slot });
                assert_eq!(alive(s), before, "{what}: slot {slot}");
            }
        };
        // In the freeze, out or not.
        every_slot(&mut s, "standing in the freeze");
        s.fig[me].alive = false;
        every_slot(&mut s, "out in the freeze");
        s.fig[me].alive = true;
        s.advance(FREEZE + 1);
        assert_eq!(s.phase, Phase::Play);
        every_slot(&mut s, "standing in the round");
        // Out, in the round: each slot in a room of its own.
        s.fig[me].alive = false;
        s.fig[me].hp = 0;
        // One bot of the team out already.
        let fallen = (0..SLOTS)
            .find(|&j| j != me && s.fig[j].bot && s.fig[j].team == team)
            .unwrap();
        s.fig[fallen].alive = false;
        s.fig[fallen].hp = 0;
        let mut taken = 0;
        for slot in 0..=255u8 {
            let mut t = s.clone();
            let before = (standing(&t, 0), standing(&t, 1));
            t.input(me, Input::Take { seq: 9_000, slot });
            let j = usize::from(slot);
            let may = takeover
                && j < SLOTS
                && j != me
                && s.fig[j].present
                && s.fig[j].bot
                && s.fig[j].alive
                && s.fig[j].team == team;
            assert_eq!(t.fig[me].alive, may, "slot {slot}, takeover {takeover}");
            assert_eq!((standing(&t, 0), standing(&t, 1)), before, "slot {slot}");
            if may {
                taken += 1;
                assert!(!t.fig[j].alive);
                // The next round both stand.
                let end = t.phase_end;
                for f in t.fig.iter_mut() {
                    if f.team != team {
                        f.alive = false;
                        f.hp = 0;
                    }
                }
                t.advance(end.min(t.t + 1));
                let mut at = t.t;
                while t.phase != Phase::Freeze && at < t.t + 60_000 {
                    at += 500;
                    t.advance(at);
                }
                assert_eq!(t.phase, Phase::Freeze, "a new round");
                assert!(t.fig[me].alive && t.fig[j].alive, "both stand again");
            } else if j < SLOTS && j != me {
                assert_eq!(t.fig[j].alive, s.fig[j].alive);
            }
        }
        assert_eq!(
            taken,
            if takeover { 3 } else { 0 },
            "the team's standing bots"
        );
        // After the round is decided: nothing.
        let mut t = s.clone();
        for f in t.fig.iter_mut() {
            if f.team != team {
                f.alive = false;
                f.hp = 0;
            }
        }
        let now = t.t;
        t.advance(now + 1);
        assert_ne!(t.phase, Phase::Play);
        for slot in 0..=255u8 {
            let before = alive(&t);
            t.input(
                me,
                Input::Take {
                    seq: 20_000 + u16::from(slot),
                    slot,
                },
            );
            assert_eq!(alive(&t), before, "after the round: slot {slot}");
        }
    }
}

/// What any four bytes of a setup make: the game played, a map of that
/// game or each in turn, a level of bots the room has, and a room that a
/// page joins with it plays its game on a map of that game.
#[test]
fn review_0054_any_setup_bytes_make_a_room_of_one_game_on_its_own_maps() {
    for mode_b in 0..=255u8 {
        for map_b in 0..=255u8 {
            for (bots, flags) in [(0u8, 0u8), (1, 1), (2, 2), (3, 3), (255, 255), (7, 0xFC)] {
                let s = wire::setup_of(&[mode_b, map_b, bots, flags]);
                assert!(s.mode == mode::OUT || s.mode == mode::ZONES || s.mode == mode::LAST);
                assert!(s.map == ANY_MAP || maps::get(s.map).plays(s.mode), "{s:?}");
                assert!(s.bots <= 2);
                assert_eq!(s.clean(), s);
                assert_eq!(s.takeover, flags & 2 != 0);
            }
        }
    }
    for mode_b in [0u8, 1, 2, 255] {
        for map_b in 0..=8u8 {
            let mut s = State::new();
            s.open(u64::from(map_b) * 7 + u64::from(mode_b));
            let setup = wire::setup_of(&[mode_b, map_b, 1, 3]);
            s.join_with(b"Prov", Some(setup)).unwrap();
            assert!(s.the_map().plays(s.setup.mode), "{setup:?} on {}", s.map);
            // Through two matches: the maps the room goes to are of its
            // game.
            for _ in 0..3 {
                s.phase = Phase::MatchEnd;
                s.phase_end = s.t + 1;
                let t = s.t;
                s.advance(t + 2);
                assert!(s.the_map().plays(s.setup.mode), "{setup:?} on {}", s.map);
            }
        }
    }
}

/// Questions a page of one's own could send, of every kind and with any
/// values: a take-over of any slot, a pull with any force and any pitch
/// (the one that says no aim among them), a setup of any bytes, and
/// bytes that are no question at all. The room takes them without a
/// panic; no figure stands with no health, none that is not in the room
/// stands, and within a round that is played no team has more standing
/// than it had: a take-over trades a bot for its player.
#[test]
fn review_0054_questions_of_any_kind_leave_the_room_whole() {
    let standing = |s: &State, team: u8| {
        s.fig
            .iter()
            .filter(|f| f.present && f.alive && f.team == team)
            .count()
    };
    for seed in 0..6u64 {
        let mut dice = Dice(0x0054 + seed);
        let mut s = State::new();
        s.open(seed);
        let setup = Setup {
            mode: if seed % 2 == 0 {
                mode::OUT
            } else {
                mode::ZONES
            },
            ..Setup::DEFAULT
        };
        let people: Vec<usize> = [b"Ett".as_slice(), b"Tva", b"Tre", b"Fyr"]
            .iter()
            .map(|n| s.join_with(n, Some(setup)).unwrap())
            .collect();
        let mut seq = [0u16; SLOTS];
        let mut now = s.t;
        let mut last = (s.round, s.phase, standing(&s, 0), standing(&s, 1));
        let mut q = [0u8; wire::MAX_ASK];
        for _ in 0..4_000 {
            now += dice.between(1, 60);
            s.advance(now);
            let who = people[dice.below(people.len() as u64) as usize];
            // Out now and then, so that there is something to take over.
            if dice.one_in(40) && s.phase == Phase::Play {
                s.fig[who].alive = false;
                s.fig[who].hp = 0;
            }
            let mut inputs = Vec::new();
            for _ in 0..dice.between(1, 4) {
                seq[who] = seq[who].wrapping_add(1);
                let sq = seq[who];
                let pitch = match dice.below(4) {
                    0 => wire::NO_AIM,
                    1 => i16::MAX,
                    _ => dice.between(-20_000, 20_000) as i16,
                };
                inputs.push(match dice.below(8) {
                    0 | 1 => Input::Take {
                        seq: sq,
                        slot: dice.below(256) as u8,
                    },
                    2 | 3 => Input::Shot {
                        seq: sq,
                        t: now - dice.between(-500, 1_500),
                        yaw: dice.below(65_536) as u16,
                        pitch,
                        force: dice.below(256) as u8,
                    },
                    4 => Input::Setup {
                        seq: sq,
                        setup: wire::setup_of(&[
                            dice.below(256) as u8,
                            dice.below(256) as u8,
                            dice.below(256) as u8,
                            dice.below(256) as u8,
                        ]),
                    },
                    5 => Input::Hand {
                        seq: sq,
                        slot: dice.below(8) as u8,
                    },
                    6 => Input::Buy {
                        seq: sq,
                        item: dice.below(256) as u8,
                    },
                    _ => Input::Move {
                        seq: sq,
                        t: now - dice.between(0, 300),
                        dir: dice.below(256) as u8,
                        moving: dice.one_in(2),
                        walking: dice.one_in(3),
                        duck: dice.one_in(3),
                        jump: dice.one_in(5),
                    },
                });
            }
            let aim = (
                dice.below(65_536) as u16,
                if dice.one_in(3) { wire::NO_AIM } else { 0 },
            );
            let n = wire::write_ask(aim, &inputs, &mut q);
            if dice.one_in(10) {
                // Bytes that are no question, after a right first byte.
                for b in q[1..n].iter_mut() {
                    if dice.one_in(4) {
                        *b = dice.below(256) as u8;
                    }
                }
            }
            let _ = wire::read_ask(&q[..n], |i| s.input(who, i));
            for f in s.fig.iter() {
                assert!(!f.alive || f.hp > 0, "standing with no health");
                assert!(!f.alive || f.present, "standing and not in the room");
            }
            let now_is = (s.round, s.phase, standing(&s, 0), standing(&s, 1));
            if now_is.0 == last.0 && now_is.1 == Phase::Play && last.1 == Phase::Play {
                assert!(
                    now_is.2 <= last.2 && now_is.3 <= last.3,
                    "more stand than stood: {last:?} -> {now_is:?}"
                );
            }
            last = now_is;
        }
    }
}

/// What a shot through walls reaches of the other team's start, from
/// one's own, at the start of a round: for each map and each gun, of the
/// 25 pairs of a place to start on and a place the other team starts on,
/// those where a shot from the eye to the head goes through something
/// and still reaches the head, and the most it takes of a head with a
/// helmet then. Nobody sees anybody there (the yards are hidden,
/// `review_the_yards_are_hidden_from_the_ground_and_two_of_them_from_a_jump`);
/// this is what a shot fired blind does.
fn review_0054_yard_to_yard(map: &maps::Map, weapon: u8, whole_yards: bool) -> (u32, u32, u8) {
    let ground = map.ground();
    let w = *weapons::get(weapon);
    let places: Vec<P> = if whole_yards {
        // The yard a team begins in, every two metres, where a figure
        // stands on the ground.
        let (x0, y0, x1, y1) = map.buy;
        let mut all = Vec::new();
        let mut y = y0 + M;
        while y < y1 {
            let mut x = x0 + M;
            while x < x1 {
                if ground.fits((x, y), 0, geo::STAND) && ground.support((x, y), 0) == 0 {
                    all.push((x, y));
                }
                x += 2 * M;
            }
            y += 2 * M;
        }
        all
    } else {
        (0..5).map(|k| map.spawn(0, k)).collect()
    };
    let (mut pairs, mut reached, mut most) = (0u32, 0u32, 0u8);
    for a in &places {
        for b in &places {
            let b = (-b.0, -b.1);
            pairs += 1;
            let eye = (i64::from(a.0), i64::from(a.1), shot::EYE);
            let head = (i64::from(b.0), i64::from(b.1), shot::UP.head);
            let (dx, dy, dz) = (head.0 - eye.0, head.1 - eye.1, head.2 - eye.2);
            let flat = geo::isqrt(dx * dx + dy * dy);
            let dist = geo::isqrt(dx * dx + dy * dy + dz * dz);
            if dist > i64::from(w.reach) || shot::clear(&ground, eye, head) {
                continue;
            }
            let d = trig::dir(trig::yaw_of(dx, dy), trig::pitch_of(flat, dz));
            let c = shot::crossings(&ground, eye, d, i64::from(w.reach));
            let (stop, kept, through) = shot::pierced(&c, w.pierce);
            let t = shot::Frac {
                n: i128::from(dist),
                d: i128::from(trig::ONE),
            };
            if through == 0 || !t.lt(stop) {
                continue;
            }
            let left = shot::kept_at(&c, &kept, through, t);
            let (hp, _) = shot::harm(&w, shot::Zone::Head, dist, 100, true, left);
            reached += 1;
            most = most.max(hp);
        }
    }
    (pairs, reached, most)
}

/// Finding 2. The maps promise that nobody in one team's yard sees into
/// the other's (`review_the_yards_are_hidden_from_the_ground_and_two_of_them_from_a_jump`
/// holds it, and holds on the new maps too). A shot now goes where the
/// eye does not: from the yard a team begins in, through the rows of
/// containers on Hamnen, to the head of a figure standing in the other
/// team's. This counts, by map and gun, the pairs of a place in one yard
/// and one in the other (every two metres, and the five places the teams
/// begin on) where a shot from the eye reaches the head through
/// something, and the most it takes of a head with a helmet. It holds
/// that there are none. On Hamnen the sniper's rifle reaches 7 of the 25
/// pairs of places to begin on, and 1 992 of 4 761 in the yards, and
/// puts out what it reaches; on Ruinen a rifle reaches 16 pairs.
#[test]
fn review_0054_no_blind_shot_from_one_yard_reaches_the_other() {
    let mut found = Vec::new();
    for whole_yards in [false, true] {
        for map in maps::MAPS.iter() {
            for weapon in 1..=6u8 {
                let (pairs, n, most) = review_0054_yard_to_yard(map, weapon, whole_yards);
                if n > 0 {
                    found.push(std::format!(
                        "{} {}: {n} of {pairs}, at most {most} of a head with a helmet{}",
                        map.name,
                        weapons::get(weapon).name,
                        if whole_yards {
                            " (the yards)"
                        } else {
                            " (the places to begin on)"
                        }
                    ));
                }
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

// ---- granskning 0055 (docs/reviews/0055-arena-5.md) -------------------------
//
// Written by the reviewer of PR 55, who did not write the rules. A test
// that is red on the branch as reviewed is ignored and names its finding.

/// Two people in a room of bots, the round on, everyone else out of the
/// way and nothing on the ground; a place on level ground with room for
/// a metre and a half to the east.
fn review_0055_two_in_a_round() -> (State, usize, usize, P) {
    let mut s = State::new();
    s.open(5);
    let a = s.join(b"Ett").unwrap();
    let b = s.join(b"Tva").unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    for j in 0..SLOTS {
        s.fig[j].trigger = false;
        if j != a && j != b {
            s.fig[j].alive = false;
        }
    }
    s.drops = [drops::Drop::NONE; drops::DROPS];
    let ground = s.ground();
    let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
    let at = (-15..15)
        .flat_map(|y| (-25..25).map(move |x| (x * M, y * M)))
        .find(|&p| (0..=4).all(|k| flat((p.0 + k * M / 2, p.1))))
        .expect("level ground");
    (s, a, b, at)
}

fn review_0055_ask(s: &mut State, i: usize, f: impl FnOnce(u16) -> Input) {
    let seq = s.fig[i].ack.wrapping_add(1);
    s.input(i, f(seq));
}

/// Lay `weapon` on the ground at `p`, as the room would; its id.
fn review_0055_lay(s: &mut State, weapon: u8, p: (i32, i32, i32)) -> u16 {
    s.drop_seq = s.drop_seq.wrapping_add(1).max(1);
    let k = s.drops.iter().position(|d| !d.lies()).expect("room");
    s.drops[k] = drops::Drop {
        id: s.drop_seq,
        weapon,
        mag: 7,
        spare: 21,
        by: NOBODY,
        t: s.t,
        p,
    };
    s.drop_seq
}

/// `Input::Pick` from a page of one's own: nothing farther than the
/// reach along the floor or up, nothing for one who is out, nothing once
/// the round is decided, nothing for an id that does not lie; and a
/// weapon two ask for in the same moment goes to one of them.
#[test]
fn review_0055_a_weapon_is_taken_only_by_one_who_stands_at_it_in_a_round() {
    use drops::{REACH, REACH_UP};
    let rifle = |s: &State, i: usize| s.fig[i].primary == weapons::RIFLE;
    // Along the floor and up: as the rule says, a fiftieth of a metre
    // either side of it.
    for (dx, up, taken) in [
        (REACH + M / 50, 0, false),
        (REACH - M / 50, 0, true),
        (0, REACH_UP + M / 50, false),
        (0, REACH_UP - M / 50, true),
    ] {
        let (mut s, a, _, at) = review_0055_two_in_a_round();
        s.place(a, at, 0);
        let id = review_0055_lay(&mut s, weapons::RIFLE, (at.0 + dx, at.1, up));
        review_0055_ask(&mut s, a, |seq| Input::Pick { seq, id });
        assert_eq!(rifle(&s, a), taken, "{dx} along, {up} up");
        assert_eq!(s.drops.iter().any(|d| d.lies()), !taken);
    }
    // An id of nothing, 0, and one who is out.
    let (mut s, a, b, at) = review_0055_two_in_a_round();
    s.place(a, at, 0);
    let id = review_0055_lay(&mut s, weapons::RIFLE, (at.0, at.1, 0));
    for wrong in [0, id.wrapping_add(1), u16::MAX] {
        review_0055_ask(&mut s, a, |seq| Input::Pick { seq, id: wrong });
        assert!(!rifle(&s, a));
    }
    s.fig[a].alive = false;
    review_0055_ask(&mut s, a, |seq| Input::Pick { seq, id });
    assert!(!rifle(&s, a), "out");
    // Two at it in the same moment: one has it, and it lies no more.
    s.fig[a].alive = true;
    s.place(a, at, 0);
    s.place(b, (at.0 + M / 2, at.1), 0);
    review_0055_ask(&mut s, b, |seq| Input::Pick { seq, id });
    review_0055_ask(&mut s, a, |seq| Input::Pick { seq, id });
    assert!(rifle(&s, b) && !rifle(&s, a));
    assert!(!s.drops.iter().any(|d| d.lies()));
    // The round decided: nothing is taken, and nothing dropped.
    let (mut s, a, b, at) = review_0055_two_in_a_round();
    s.place(a, at, 0);
    let id = review_0055_lay(&mut s, weapons::RIFLE, (at.0, at.1, 0));
    s.put_out(b, a, weapons::PISTOL, 0);
    s.advance(s.t + 1);
    assert_eq!(s.phase, Phase::RoundEnd);
    review_0055_ask(&mut s, a, |seq| Input::Pick { seq, id });
    review_0055_ask(&mut s, a, |seq| Input::Drop { seq });
    assert!(!rifle(&s, a));
    assert_eq!(s.fig[a].secondary, weapons::PISTOL);
}

/// A knife of another make is not bought by one who is out, out of the
/// yard, after the buying time or without the money for it; and no item
/// past the three knives is anything.
#[test]
fn review_0055_a_knife_is_bought_only_by_one_who_may_buy() {
    let (mut s, a, _, at) = review_0055_two_in_a_round();
    let yard = s.fig[a].pos(s.t);
    // Without the money, by a hundredth.
    s.fig[a].money = 99;
    review_0055_ask(&mut s, a, |seq| Input::Buy {
        seq,
        item: weapons::gear::BLADE + 1,
    });
    assert_eq!((s.fig[a].blade, s.fig[a].money), (0, 99));
    // Out of the yard.
    s.fig[a].money = 10_000;
    s.place(a, at, 0);
    if !s.the_map().may_buy(s.side(s.fig[a].team), at) {
        review_0055_ask(&mut s, a, |seq| Input::Buy {
            seq,
            item: weapons::gear::BLADE + 2,
        });
        assert_eq!(s.fig[a].blade, 0, "out of the yard");
    }
    // Out.
    s.place(a, yard, 0);
    s.fig[a].alive = false;
    review_0055_ask(&mut s, a, |seq| Input::Buy {
        seq,
        item: weapons::gear::BLADE + 2,
    });
    assert_eq!(s.fig[a].blade, 0, "out");
    s.fig[a].alive = true;
    // Past the knives, and the knife every figure has: nothing at all.
    // (Arena 6: the knives go to `LAST_BLADE`, no longer to 123.)
    for item in (weapons::gear::LAST_BLADE + 1..=255).chain([weapons::gear::BLADE, 0, 11, 113]) {
        assert_eq!(s.price(a, item), None, "{item}");
        review_0055_ask(&mut s, a, |seq| Input::Buy { seq, item });
    }
    assert_eq!((s.fig[a].blade, s.fig[a].money), (0, 10_000));
    // In the yard and in time it is bought.
    review_0055_ask(&mut s, a, |seq| Input::Buy {
        seq,
        item: weapons::gear::BLADE + 2,
    });
    assert_eq!((s.fig[a].blade, s.fig[a].money), (2, 9_750));
}

/// The weapons a room has, carried and on the ground, and the rounds in
/// them.
fn review_0055_weapons(s: &State) -> (u32, u32) {
    let (mut w, mut r) = (0u32, 0u32);
    for f in s.fig.iter() {
        for (slot, wid) in [f.primary, f.secondary].into_iter().enumerate() {
            if wid != weapons::NONE {
                w += 1;
                r += u32::from(f.mag[slot]) + u32::from(f.spare[slot]);
            }
        }
    }
    for d in s.drops.iter().filter(|d| d.lies()) {
        w += 1;
        r += u32::from(d.mag) + u32::from(d.spare);
    }
    (w, r)
}

/// What is on the ground and in the figures' hands is whole: ids that
/// are no two alike, weapons that are weapons, slots that hold what they
/// are for, a hand on something carried, and no more rounds than a
/// weapon holds.
fn review_0055_whole(s: &State) {
    let lying: Vec<&drops::Drop> = s.drops.iter().filter(|d| d.lies()).collect();
    for (k, d) in lying.iter().enumerate() {
        assert!(d.id != 0, "{d:?}");
        assert!(
            lying[k + 1..].iter().all(|e| e.id != d.id),
            "two with id {}",
            d.id
        );
        assert!(
            d.weapon >= 1 && usize::from(d.weapon) < weapons::WEAPONS.len(),
            "{d:?}"
        );
        let w = weapons::get(d.weapon);
        assert!(d.mag <= w.magazine && d.spare <= w.spare, "{d:?}");
    }
    for (i, f) in s.fig.iter().enumerate() {
        assert!(usize::from(f.blade) < weapons::blade::KINDS);
        assert!(f.primary == weapons::NONE || weapons::get(f.primary).slot == Slot::Primary);
        assert!(f.secondary == weapons::NONE || weapons::get(f.secondary).slot == Slot::Secondary);
        for (slot, wid) in [f.primary, f.secondary].into_iter().enumerate() {
            if wid != weapons::NONE {
                let w = weapons::get(wid);
                assert!(
                    f.mag[slot] <= w.magazine && f.spare[slot] <= w.spare,
                    "{i}: {f:?}"
                );
            }
        }
        if f.alive {
            assert!(f.hand <= 5, "{i}");
            assert!(
                f.hand != 0 || f.primary != weapons::NONE,
                "{i}: the long one in hand, none carried"
            );
            // (Finding 3: with neither gun, a throw or a new round puts the
            // hand on the empty pistol slot; `review_0055_with_no_gun_the_hand_holds_the_knife`
            // shows it. Set this to false when it is mended.)
            const FINDING_3_OPEN: bool = false;
            assert!(
                f.hand != 1 || f.secondary != weapons::NONE || FINDING_3_OPEN,
                "{i}: the pistol in hand, none carried"
            );
        }
    }
}

/// Twenty thousand questions from four players, with drops and picks of
/// any id, purchases of any item, moves, shots and figures put out:
/// nothing panics; what lies and what is carried stays whole; a drop or
/// a pick makes no weapon and no round and changes no money; and a
/// weapon is only ever taken by one that stood within reach of it.
#[test]
fn review_0055_drops_and_picks_of_any_kind_make_no_weapon_and_no_rounds() {
    let mut dice = Dice(55);
    let mut taken = 0u32;
    for game in [mode::OUT, mode::ZONES] {
        let mut s = State::new();
        s.open(dice.next());
        let setup = Setup {
            mode: game,
            ..Setup::DEFAULT
        };
        let people: Vec<usize> = [b"Ett".as_slice(), b"Tva", b"Tre", b"Fyr"]
            .iter()
            .map(|n| s.join_with(n, Some(setup)).unwrap())
            .collect();
        let mut now = s.t;
        for _ in 0..10_000 {
            now += dice.between(1, 40);
            s.advance(now);
            review_0055_whole(&s);
            let who = people[dice.below(people.len() as u64) as usize];
            // Now and then one put out, so that something falls; or a
            // player set down where something lies.
            if dice.one_in(30) && s.phase == Phase::Play {
                let j = dice.below(SLOTS as u64) as usize;
                if s.fig[j].alive {
                    s.put_out(j, who, weapons::PISTOL, 0);
                }
            }
            if dice.one_in(6) && s.fig[who].alive {
                if let Some(d) = s.drops.iter().find(|d| d.lies()).copied() {
                    let p = (d.p.0 + dice.between(-90_000, 90_000) as i32, d.p.1);
                    if s.ground().fits(p, d.p.2, geo::STAND) {
                        s.place(who, p, 0);
                    }
                }
            }
            let lying: Vec<u16> = s.drops.iter().filter(|d| d.lies()).map(|d| d.id).collect();
            let seq = s.fig[who].ack.wrapping_add(1);
            let input = match dice.below(10) {
                0..=2 => Input::Pick {
                    seq,
                    id: if !lying.is_empty() && !dice.one_in(4) {
                        lying[dice.below(lying.len() as u64) as usize]
                    } else {
                        dice.below(65_536) as u16
                    },
                },
                3 | 4 => Input::Drop { seq },
                5 => Input::Buy {
                    seq,
                    item: match dice.below(3) {
                        0 => dice.below(256) as u8,
                        1 => weapons::gear::BLADE + dice.below(6) as u8,
                        _ => dice.below(12) as u8,
                    },
                },
                6 => Input::Hand {
                    seq,
                    slot: dice.below(7) as u8,
                },
                7 => Input::Shot {
                    seq,
                    t: now - dice.between(0, 200),
                    yaw: dice.below(65_536) as u16,
                    pitch: dice.between(-3_000, 3_000) as i16,
                    force: 0,
                },
                _ => Input::Move {
                    seq,
                    t: now - dice.between(0, 200),
                    dir: dice.below(256) as u8,
                    moving: !dice.one_in(4),
                    walking: dice.one_in(4),
                    duck: dice.one_in(5),
                    jump: dice.one_in(5),
                },
            };
            let before = review_0055_weapons(&s);
            let money = s.fig[who].money;
            let body = s.fig[who].body(s.t);
            let had: Vec<drops::Drop> = s.drops.iter().filter(|d| d.lies()).copied().collect();
            s.input(who, input);
            review_0055_whole(&s);
            if matches!(input, Input::Drop { .. } | Input::Pick { .. }) {
                let after = review_0055_weapons(&s);
                assert!(
                    after.0 <= before.0 && after.1 <= before.1,
                    "{input:?}: {before:?} -> {after:?}"
                );
                assert_eq!(s.fig[who].money, money);
            }
            if let Input::Pick { id, .. } = input {
                if let Some(d) = had.iter().find(|d| d.id == id) {
                    if !s.drops.iter().any(|e| e.lies() && e.id == id) {
                        taken += 1;
                        assert!(drops::within(body.p, body.z, d), "taken from afar: {d:?}");
                    }
                }
            }
        }
    }
    assert!(taken > 50, "{taken} taken");
}

/// The fullest answer there can be with twelve weapons on the ground:
/// ten players with the longest names, every grenade in the air, every
/// cloud, the most happenings, the zone game. It still has room, and
/// reads back.
#[test]
fn review_0055_the_fullest_view_with_weapons_on_the_ground_has_room() {
    let mut s = State::new();
    s.open(9);
    let setup = Setup {
        mode: mode::ZONES,
        ..Setup::DEFAULT
    };
    let name = "ÅÄÖåäö".as_bytes();
    assert_eq!(name.len(), NAME);
    let mut me = 0;
    for _ in 0..SLOTS {
        if let Some(i) = s.join_with(name, Some(setup)) {
            me = i;
        }
    }
    s.advance(FREEZE + 3_000);
    for k in 0..HAPS as u8 {
        s.happened(hap::HIT, k, 1, 2, (3, 4, 5));
    }
    for (k, n) in s.nades.iter_mut().enumerate() {
        *n = nade::Nade {
            kind: nade::HE,
            id: k as u16,
            fuse: i64::MAX - 1,
            ..nade::Nade::NONE
        };
    }
    for c in s.clouds.iter_mut() {
        c.until = s.t + 1;
    }
    for k in 0..drops::DROPS {
        s.drops[k] = drops::Drop {
            id: 60_000 + k as u16,
            weapon: weapons::LMG,
            mag: 100,
            spare: 200,
            by: k as u8,
            t: s.t,
            p: (i32::MIN, i32::MAX, -1),
        };
    }
    for f in s.fig.iter_mut() {
        f.nade_match = u16::MAX;
        f.blade = 3;
    }
    let mut buf = [0u8; wire::MAX_VIEW];
    let full = wire::write_view(&s, me as u8, &mut buf);
    assert!(full > 0);
    println!("the fullest answer: {full} of {} bytes", wire::MAX_VIEW);
    assert!(full < wire::MAX_VIEW - 500, "{full}");
    let w = wire::read_view(&buf[..full]).unwrap();
    assert_eq!(w.n_drops, drops::DROPS);
    assert_eq!(w.drops[11].p, (i32::MIN, i32::MAX, -1));
}

/// The readers take any bytes with weapons on the ground in the answer:
/// an answer cut short anywhere is none, one that says more weapons than
/// lie at most is none, and one with bytes changed is an answer or none;
/// a question with a drop or a pick cut short or changed is read without
/// a panic.
#[test]
fn review_0055_the_readers_take_any_bytes_with_weapons_on_the_ground() {
    let (mut s, a, _, at) = review_0055_two_in_a_round();
    for k in 0..drops::DROPS {
        review_0055_lay(&mut s, 1 + (k % 10) as u8, (at.0 + k as i32, at.1, 0));
    }
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, a as u8, &mut buf);
    assert_eq!(wire::read_view(&buf[..n]).unwrap().n_drops, drops::DROPS);
    for cut in 0..n {
        assert!(wire::read_view(&buf[..cut]).is_none(), "cut at {cut}");
    }
    // The count of weapons on the ground is the byte before the first
    // one's id: 13 is too many.
    let first = s.drops[0].id.to_le_bytes();
    let at_count = (0..n - 2)
        .find(|&k| buf[k] == drops::DROPS as u8 && buf[k + 1..k + 3] == first)
        .expect("the count");
    let mut b = buf[..n].to_vec();
    b[at_count] = drops::DROPS as u8 + 1;
    assert!(wire::read_view(&b).is_none());
    let mut dice = Dice(0x55);
    for _ in 0..20_000 {
        let mut b = buf[..n].to_vec();
        for _ in 0..1 + dice.below(4) {
            let k = dice.below(n as u64) as usize;
            b[k] = dice.below(256) as u8;
        }
        if let Some(w) = wire::read_view(&b) {
            assert!(w.n_drops <= drops::DROPS);
        }
    }
    // Questions.
    let asked = [Input::Drop { seq: 1 }, Input::Pick { seq: 2, id: 0xBEEF }];
    let mut q = [0u8; wire::MAX_ASK];
    let m = wire::write_ask((1, 2), &asked, &mut q);
    for cut in 0..m {
        let mut got = Vec::new();
        let _ = wire::read_ask(&q[..cut], |i| got.push(i));
        assert!(got.len() <= 2);
    }
    for _ in 0..20_000 {
        let len = dice.below(40) as usize;
        let mut b: Vec<u8> = (0..len).map(|_| dice.below(256) as u8).collect();
        if !b.is_empty() {
            b[0] = q[0];
        }
        for k in (1..b.len()).step_by(4) {
            if dice.one_in(2) {
                b[k] = [wire::ask::DROP, wire::ask::PICK][dice.below(2) as usize];
            }
        }
        let _ = wire::read_ask(&b, |i| s.input(a, i));
    }
    review_0055_whole(&s);
}

/// Finding 3. A figure that has dropped its pistol and has no long
/// weapon holds the knife. A grenade it then throws puts its hand on the
/// pistol's slot, which is empty, and so does a new round that finds it
/// with a grenade in hand: it holds weapon `NONE`. The room strikes with
/// it as with the knife; the page, which does the same after a throw
/// (`Client::fire`), draws the last weapon's model for it (the hunting
/// rifle) and names it "Kniv".
#[test]
fn review_0055_with_no_gun_the_hand_holds_the_knife() {
    let (mut s, a, _, at) = review_0055_two_in_a_round();
    s.place(a, at, 0);
    assert_eq!(s.fig[a].primary, weapons::NONE);
    review_0055_ask(&mut s, a, |seq| Input::Drop { seq });
    assert_eq!((s.fig[a].secondary, s.fig[a].hand), (weapons::NONE, 2));
    s.fig[a].nades = [1, 0, 0];
    review_0055_ask(&mut s, a, |seq| Input::Hand {
        seq,
        slot: nade::SLOT,
    });
    s.advance(s.t + 1_000);
    let t = s.t;
    review_0055_ask(&mut s, a, |seq| Input::Shot {
        seq,
        t,
        yaw: 0,
        pitch: 0,
        force: FORCE,
    });
    assert_eq!(s.fig[a].nades, [0, 0, 0], "thrown");
    let mut wrong = Vec::new();
    let f = s.fig[a];
    if f.weapon() != weapons::KNIFE {
        wrong.push(format!(
            "after the throw: hand {}, weapon {}",
            f.hand,
            f.weapon()
        ));
    }
    // The same when a round begins with a grenade in such a hand.
    let (mut s, a, b, at) = review_0055_two_in_a_round();
    s.place(a, at, 0);
    review_0055_ask(&mut s, a, |seq| Input::Drop { seq });
    s.fig[a].nades = [0, 0, 1];
    review_0055_ask(&mut s, a, |seq| Input::Hand {
        seq,
        slot: nade::SLOT + 2,
    });
    s.put_out(b, a, weapons::PISTOL, 0);
    let round = s.round;
    let mut now = s.t;
    while s.round == round || s.phase != Phase::Freeze {
        now += 500;
        s.advance(now);
    }
    let f = s.fig[a];
    assert!(f.alive && f.secondary == weapons::NONE);
    if f.weapon() != weapons::KNIFE {
        wrong.push(format!(
            "a new round: hand {}, weapon {}",
            f.hand,
            f.weapon()
        ));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Finding 4. The map test counts a gap as filled when anything stands
/// in the floor plan of the gap, at any height: also the floor both
/// things stand on. Asked that what fills the gap be there at the height
/// the two share, it finds three narrow ways on two maps (and each again
/// turned): containers 40 cm apart on two coupled wagons on Bangården, a
/// 50 cm notch between the covered wagon and the box by the second
/// track, and 1.2 m between the low wall and the stall's post on the
/// square of Kvarteret.
#[test]
fn review_0055_no_slit_hides_behind_what_stands_under_it() {
    use crate::geo::{STAND, STEP};
    let narrowest = 15 * M / 10;
    let (seam, low) = (M / 20, 125 * M / 100);
    let over = |a0: i32, a1: i32, b0: i32, b1: i32| a0 < b1 && b0 < a1;
    let apart = |a0: i32, a1: i32, b0: i32, b1: i32| {
        if a1 <= b0 {
            (b0 - a1, a1, b0)
        } else if b1 <= a0 {
            (a0 - b1, b1, a0)
        } else {
            (0, a0.max(b0), a1.min(b1))
        }
    };
    let dm = |s: &Solid| {
        let t = M / 10;
        format!("({}, {}, {}, {})", s.x0 / t, s.y0 / t, s.x1 / t, s.y1 / t)
    };
    let mut bad = Vec::new();
    for map in maps::MAPS.iter() {
        let all: Vec<Solid> = map
            .ground()
            .all()
            .filter(|s| s.z0 < STAND && s.z1 > STEP)
            .collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let band = (a.z0.max(b.z0).max(0), a.z1.min(b.z1).min(STAND));
                if band.0 >= band.1 || (a.z0 == 0 && a.z1 <= low && b.z0 == 0 && b.z1 <= low) {
                    continue;
                }
                let (gx, x0, x1) = apart(a.x0, a.x1, b.x0, b.x1);
                let (gy, y0, y1) = apart(a.y0, a.y1, b.y0, b.y1);
                let g = gx.max(gy);
                if g <= seam || g >= narrowest {
                    continue;
                }
                // As the map test has it, and at the height the two share.
                let filled = all.iter().any(|o| {
                    o != a
                        && o != b
                        && over(o.z0, o.z1, band.0, band.1)
                        && (o.x0 < x1 && x0 < o.x1 || x0 == x1 && o.x0 <= x0 && x0 <= o.x1)
                        && (o.y0 < y1 && y0 < o.y1 || y0 == y1 && o.y0 <= y0 && y0 <= o.y1)
                });
                if !filled {
                    bad.push(format!(
                        "{}: {} | {} ({} cm, {:.2}..{:.2} m up)",
                        map.name,
                        dm(a),
                        dm(b),
                        g * 100 / M,
                        f64::from(band.0) / f64::from(M),
                        f64::from(band.1) / f64::from(M)
                    ));
                }
            }
        }
    }
    assert!(bad.is_empty(), "too narrow:\n{}", bad.join("\n"));
}

/// Finding 6. Bangården's rounds of bots with thirty other chances than
/// the test's (`examples/rounds.rs`, its third number): the test's
/// bounds (`rounds_of_bots_last_a_while_and_either_side_wins`) hold for
/// 28. With chance 16, 27 of 120 rounds are over within 15 s (24 is the
/// bound); with 19 the middle round lasts 17.8 s (18 is the bound).
///
/// Arena 6: the bounds are those of the thirty together: the middle round
/// of each in the middle, the rounds the time runs out of on the whole,
/// and at most 20 of 120 rounds over within 15 s on the whole, 600 of
/// 3600 (granskning 0057: 24 a run would let them rise by a third). One of
/// thirty went over the bounds of one with every change to how the bots'
/// fights go, a shot through two figures (`BODY_PIERCE`) as much as a
/// stack of sleepers more or less: how many of 120 rounds are short
/// swings by five or more from one chance to the next, and the thirty
/// together say what the map is like.
#[test]
fn review_0055_bangarden_s_rounds_with_thirty_chances() {
    let (mut under, mut by_time, mut medians) = (0, 0, Vec::new());
    for other in 0..30u64 {
        let map = 3u8;
        assert_eq!(maps::MAPS[usize::from(map)].name, "Bangården");
        let s = sim::play(
            Setup {
                mode: mode::OUT,
                map,
                bots: 1,
                fill: true,
                takeover: true,
            },
            7 + u64::from(map) + 1000 * other,
            120,
        );
        under += s.under(15_000);
        by_time += s.by_time;
        medians.push(s.median());
    }
    medians.sort_unstable();
    let median = medians[medians.len() / 2];
    assert!(
        median >= 18_000 && under <= 20 * 30 && by_time <= 12 * 30,
        "middle of the middle rounds {median} ms, {under} of 3600 under 15 s, {by_time} by time"
    );
}

/// `nothing_on_a_map_hangs_in_the_air` asks of each thing that it is held
/// at both ends by something; two things off the floor could hold each
/// other. Here what holds must itself be held, back to the floor: on
/// every map everything off the floor is.
#[test]
fn review_0055_everything_off_the_floor_is_held_from_the_floor() {
    let over = |a0: i32, a1: i32, b0: i32, b1: i32| a0 < b1 && b0 < a1;
    for map in maps::MAPS.iter() {
        let all: Vec<Solid> = map.ground().all().collect();
        let mut held: Vec<bool> = all.iter().map(|s| s.z0 <= 0).collect();
        // Whether `s` is held between `lo` and `hi` along its longer
        // side by something held, as the map test has it.
        let held_at = |held: &[bool], s: &Solid, along_x: bool, lo: i32, hi: i32| {
            all.iter().enumerate().any(|(k, o)| {
                if o == s || !held[k] {
                    return false;
                }
                let (ox0, ox1, oy0, oy1) = if along_x {
                    (o.x0.max(lo), o.x1.min(hi), o.y0, o.y1)
                } else {
                    (o.x0, o.x1, o.y0.max(lo), o.y1.min(hi))
                };
                let (sx0, sx1, sy0, sy1) = if along_x {
                    (lo, hi, s.y0, s.y1)
                } else {
                    (s.x0, s.x1, lo, hi)
                };
                let under = o.z0 < s.z1
                    && o.z1 >= s.z0
                    && ox0 < ox1
                    && oy0 < oy1
                    && over(sx0, sx1, ox0, ox1)
                    && over(sy0, sy1, oy0, oy1);
                let touch_x = (o.x1 == s.x0 || o.x0 == s.x1) && over(sy0, sy1, o.y0, o.y1);
                let touch_y = (o.y1 == s.y0 || o.y0 == s.y1) && over(sx0, sx1, o.x0, o.x1);
                under || (over(s.z0, s.z1, o.z0, o.z1) && (touch_x || touch_y))
            })
        };
        loop {
            let mut more = false;
            for i in 0..all.len() {
                if held[i] {
                    continue;
                }
                let s = &all[i];
                let along_x = s.x1 - s.x0 >= s.y1 - s.y0;
                let (a0, a1) = if along_x { (s.x0, s.x1) } else { (s.y0, s.y1) };
                let end = (a1 - a0).min(M);
                if held_at(&held, s, along_x, a0, a0 + end)
                    && held_at(&held, s, along_x, a1 - end, a1)
                {
                    held[i] = true;
                    more = true;
                }
            }
            if !more {
                break;
            }
        }
        let loose: Vec<&Solid> = all
            .iter()
            .zip(&held)
            .filter(|(_, h)| !**h)
            .map(|(s, _)| s)
            .collect();
        assert!(loose.is_empty(), "{}: {loose:?}", map.name);
    }
}

// ---- granskning 0057 (docs/reviews/0057-arena-6.md) -------------------------
//
// Written by the reviewer of PR 57, who did not write the rules. A test
// that is red on the branch as reviewed is ignored and names its finding.

/// A room on map `map` with one person in it and bots filling the teams,
/// the round on, nobody firing and nobody wearing anything: the person
/// and the figures of the other team, in the order of their places.
fn review_0057_room(map: u8, seed: u64) -> (State, usize, Vec<usize>) {
    let mut s = State::new();
    s.open(seed);
    let me = s.join_with(b"Prov", Some(Setup::on(map))).unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    for j in 0..SLOTS {
        s.fig[j].trigger = false;
        s.fig[j].armour = 0;
        s.fig[j].helmet = false;
    }
    let team = s.fig[me].team;
    let foes = (0..SLOTS).filter(|&j| s.fig[j].team != team).collect();
    (s, me, foes)
}

/// The way from the eye of `me` to the chest of `j`.
fn review_0057_at_chest(s: &State, me: usize, j: usize) -> (u16, i16) {
    let eye = s.eye_at(me, s.t);
    let q = s.pos_at(j, s.t);
    let (dx, dy) = (i64::from(q.0) - eye.0, i64::from(q.1) - eye.1);
    let flat = geo::isqrt(dx * dx + dy * dy);
    let up = (shot::UP.top + shot::UP.stomach) / 2 - shot::EYE;
    (trig::yaw_of(dx, dy), trig::pitch_of(flat, up))
}

/// One pull by `me` with `weapon` the way `aim` says, the scope up or
/// down; the happenings it made.
fn review_0057_pull(
    s: &mut State,
    me: usize,
    weapon: u8,
    aim: (u16, i16),
    scoped: bool,
) -> Vec<Hap> {
    let f = &mut s.fig[me];
    let w = weapons::get(weapon);
    if weapon == weapons::KNIFE {
        f.hand = 2;
    } else if w.slot == weapons::Slot::Secondary {
        f.secondary = weapon;
        f.hand = 1;
        f.mag[1] = w.magazine.max(1);
    } else {
        f.primary = weapon;
        f.hand = 0;
        f.mag[0] = w.magazine.max(1);
    }
    f.ready = 0;
    f.next_shot = 0;
    f.last_stamp = -10_000;
    f.last_shot = -10_000;
    f.reload_end = i64::MAX;
    f.scoped = scoped && weapons::scoped(weapon);
    let seq = f.ack.wrapping_add(1);
    let first = s.hap_seq;
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw: aim.0,
            pitch: aim.1,
            force: 0,
        },
    );
    (first..s.hap_seq)
        .map(|n| s.haps[n as usize % HAPS])
        .collect()
}

/// Finding 1. A shot that goes through a figure and then a wall is
/// followed through the wall as if the figure had taken nothing
/// (`shot::pierced` knows only the walls), and what is left for the one
/// behind the wall, `after_walls - BODY_PIERCE · k`, goes below nothing:
/// `(900 · rest / pierce) as u16` turns it into some 65 000 thousandths,
/// 65 times the shot's harm. A pistol through a figure and a container puts
/// out whoever stands behind the container, at full health, in one shot.
/// The one behind is to be hurt no more than it is when nobody stands
/// in front.
#[test]
fn review_0057_a_shot_through_a_figure_and_a_wall_hurts_the_one_behind_no_more() {
    // A container between two places on level ground, two metres from it.
    let (k, pa, pb) = maps::MAPS
        .iter()
        .enumerate()
        .find_map(|(k, map)| {
            [
                maps::look::CONTAINER_BLUE,
                maps::look::CONTAINER_RED,
                maps::look::CONTAINER_GREEN,
            ]
            .iter()
            .find_map(|&kind| crate::tests3::across(map, kind, 3 * M))
            .map(|(a, b, _)| (k as u8, a, b))
        })
        .expect("a container to shoot through");
    let step = ((pb.0 - pa.0).signum() * M, (pb.1 - pa.1).signum() * M);
    let mut worse = Vec::new();
    for weapon in 1..weapons::WEAPONS.len() as u8 {
        if i64::from(weapons::get(weapon).pierce) <= BODY_PIERCE {
            continue;
        }
        // The person two metres before the container, `front` a metre
        // before it in the line, `behind` two metres behind it.
        let lost = |with_front: bool| {
            let (mut s, me, foes) = review_0057_room(k, 21);
            let (front, behind) = (foes[0], foes[1]);
            for j in 0..SLOTS {
                if j != me && j != front && j != behind {
                    s.fig[j].alive = false;
                }
            }
            s.fig[front].alive = with_front;
            s.fig[front].bot = false;
            s.fig[behind].bot = false;
            s.place(me, pa, 0);
            s.place(front, (pa.0 + step.0, pa.1 + step.1), 0);
            s.place(behind, pb, 0);
            let aim = review_0057_at_chest(&s, me, behind);
            let haps = review_0057_pull(&mut s, me, weapon, aim, true);
            let hp = if s.fig[behind].alive {
                s.fig[behind].hp
            } else {
                0
            };
            (FULL - hp, haps)
        };
        let (alone, _) = lost(false);
        let (through, haps) = lost(true);
        if through > alone {
            worse.push(format!(
                "{}: {alone} alone, {through} through a figure first ({:?})",
                weapons::get(weapon).name,
                haps.iter()
                    .filter(|h| h.kind == hap::HIT)
                    .map(|h| (h.b, h.c))
                    .collect::<Vec<_>>()
            ));
        }
    }
    assert!(worse.is_empty(), "{worse:#?}");
}

/// What the notes say a shot keeps through figures, held: no more than
/// [`BODIES`] are reached, the shot is seen to end in the last, and each
/// after the first is said to be put out through another figure. Four in
/// a row and the heavy rifle in the head: three are out, the fourth is
/// not touched.
#[test]
fn review_0057_a_shot_goes_through_three_figures_at_most() {
    let (mut s, me, foes) = review_0057_room(0, 22);
    let row = [foes[0], foes[1], foes[2], foes[3]];
    for j in 0..SLOTS {
        if j != me && !row.contains(&j) {
            s.fig[j].alive = false;
        }
        s.fig[j].bot = false;
    }
    let ground = s.ground();
    let eye = |p: P| (i64::from(p.0), i64::from(p.1), shot::EYE);
    let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
    let at = (-15..15)
        .flat_map(|y| (-25..20).map(move |x| (x * M, y * M)))
        .find(|&p| {
            (0..=10).all(|k| flat((p.0 + k * M, p.1)))
                && shot::clear(&ground, eye(p), eye((p.0 + 10 * M, p.1)))
        })
        .expect("an open row");
    s.place(me, at, 0);
    for (k, &j) in row.iter().enumerate() {
        s.place(j, (at.0 + (2 + 2 * k as i32) * M, at.1), 0);
    }
    let haps = review_0057_pull(&mut s, me, weapons::SNIPER, (trig::yaw_of(1, 0), 0), true);
    let outs: Vec<&Hap> = haps.iter().filter(|h| h.kind == hap::OUT).collect();
    assert_eq!(outs.len(), BODIES, "{haps:?}");
    for (k, &j) in row.iter().enumerate().take(BODIES) {
        assert!(!s.fig[j].alive, "{k}");
        let o = outs.iter().find(|h| usize::from(h.b) == j).unwrap();
        assert_eq!(out::how(o.at.2) & out::BODY != 0, k > 0, "{k}");
        assert_ne!(out::how(o.at.2) & out::HEAD, 0, "{k}");
    }
    assert_eq!(s.fig[row[3]].hp, FULL);
    let shot = haps.iter().find(|h| h.kind == hap::SHOT).unwrap();
    assert_eq!(usize::from(shot.b), row[2]);
    assert_eq!(s.fig[me].kills, BODIES as u8);
}

/// One who both took more than `ASSIST_HP` and blinded the one put out
/// is named as both and counted once.
#[test]
fn review_0057_one_who_hurt_and_blinded_is_counted_once() {
    let (mut s, me, foes) = review_0057_room(0, 23);
    let victim = foes[0];
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == s.fig[me].team)
        .unwrap();
    s.dealt(mate, victim, 50);
    let now = s.t;
    s.fig[victim].blind_t = now;
    s.fig[victim].blind = now + 2_000;
    s.fig[victim].blind_by = mate as u8;
    s.put_out(victim, me, weapons::PISTOL, 0);
    let o = s.haps[(s.hap_seq as usize + HAPS - 1) % HAPS];
    assert_eq!(o.kind, hap::OUT);
    assert_eq!(out::assist(o.at.2), mate as u8);
    assert_eq!(out::flash(o.at.2), mate as u8);
    assert_ne!(out::how(o.at.2) & out::BLIND_OUT, 0);
    assert_eq!(s.fig[mate].assists, 1);
    assert_eq!(s.fig[me].assists, 0);
    assert_eq!(s.fig[me].kills, 1);
}

/// Finding 2, the take-over. Health taken from a player before it was
/// put out helps put out the bot it then takes over: `take_over` keeps
/// the larger of the two (`row[i].max(row[j])`) where the notes say the
/// bot's is moved to the player. Here a foe took 60 of the player's
/// health and is counted for the player's first time out; the player
/// takes over a bot nobody touched and is put out again, and the same 60
/// count once more.
#[test]
fn review_0057_what_a_player_was_dealt_before_it_took_over_helps_only_once() {
    let (mut s, me, foes) = review_0057_room(0, 24);
    let (hurt_by, put_out_by) = (foes[0], foes[1]);
    s.dealt(hurt_by, me, 60);
    s.put_out(me, put_out_by, weapons::PISTOL, 0);
    assert_eq!(s.fig[hurt_by].assists, 1);
    let team = s.fig[me].team;
    let bot = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == team && s.fig[j].bot && s.fig[j].alive)
        .unwrap();
    review_0055_ask(&mut s, me, |seq| Input::Take {
        seq,
        slot: bot as u8,
    });
    assert!(s.fig[me].alive, "took over the bot");
    s.put_out(me, put_out_by, weapons::PISTOL, 0);
    let o = s.haps[(s.hap_seq as usize + HAPS - 1) % HAPS];
    assert_eq!(o.kind, hap::OUT);
    assert_eq!(
        out::assist(o.at.2),
        NOBODY,
        "the bot was not touched; harm of the foe on it {}",
        s.harm[hurt_by][me]
    );
    assert_eq!(s.fig[hurt_by].assists, 1);
}

/// Finding 2, a place taken. What a bot took from the other team stays
/// with its place (`State::harm` is not cleared in `seat`): a person who
/// comes in during a round in place of a bot that is out is counted for
/// what the bot did, with nothing taken by itself (`dmg_round` 0).
#[test]
fn review_0057_one_who_comes_in_is_not_counted_for_what_a_bot_did() {
    let mut s = State::new();
    s.open(25);
    let me = s.join(b"Ett").unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    for j in 0..SLOTS {
        s.fig[j].trigger = false;
    }
    // The newcomer goes to the other team, in place of a bot that is out.
    let other = 1 - s.fig[me].team;
    let bots: Vec<usize> = (0..SLOTS)
        .filter(|&j| s.fig[j].team == other && s.fig[j].bot)
        .collect();
    let (gone, finisher) = (bots[0], bots[1]);
    s.dealt(gone, me, 60);
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == s.fig[me].team)
        .unwrap();
    s.put_out(gone, mate, weapons::PISTOL, 0);
    for &j in &bots[2..] {
        s.fig[j].alive = true;
    }
    let new = s.join(b"Tva").unwrap();
    assert_eq!(new, gone, "in the place of the bot that is out");
    assert_eq!(s.fig[new].dmg_round, 0);
    s.put_out(me, finisher, weapons::PISTOL, 0);
    let o = s.haps[(s.hap_seq as usize + HAPS - 1) % HAPS];
    assert_eq!(o.kind, hap::OUT);
    assert_eq!(out::assist(o.at.2), NOBODY);
    assert_eq!(s.fig[new].assists, 0);
}

/// Finding 6. The page says "Genom två!" in the middle when the last of
/// the player's own outs in an answer went through another figure: the
/// lines in the middle replace each other (`Client::happenings`). The
/// rules put out the figures a shot struck in the order of their places
/// (`for j in 0..SLOTS` in `State::fire`), not along the shot, so when
/// the farther has the lower place its out comes first, the nearer's
/// last, and the page says "Huvudskott! Du slog ut …" of the nearer
/// instead; the feed has the farther above the nearer. Along the shot,
/// the one put out through another is told last.
#[test]
fn review_0057_one_put_out_through_another_is_told_last() {
    let (mut s, me, foes) = review_0057_room(0, 26);
    // The farther has the lower place.
    let (far, near) = (foes[0], foes[1]);
    assert!(far < near);
    for j in 0..SLOTS {
        if j != me && j != far && j != near {
            s.fig[j].alive = false;
        }
        s.fig[j].bot = false;
    }
    let ground = s.ground();
    let eye = |p: P| (i64::from(p.0), i64::from(p.1), shot::EYE);
    let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
    let at = (-15..15)
        .flat_map(|y| (-25..20).map(move |x| (x * M, y * M)))
        .find(|&p| {
            (0..=8).all(|k| flat((p.0 + k * M, p.1)))
                && shot::clear(&ground, eye(p), eye((p.0 + 8 * M, p.1)))
        })
        .expect("an open row");
    s.place(me, at, 0);
    s.place(near, (at.0 + 3 * M, at.1), 0);
    s.place(far, (at.0 + 6 * M, at.1), 0);
    let haps = review_0057_pull(&mut s, me, weapons::SNIPER, (trig::yaw_of(1, 0), 0), true);
    let outs: Vec<&Hap> = haps.iter().filter(|h| h.kind == hap::OUT).collect();
    assert_eq!(outs.len(), 2, "{haps:?}");
    assert_eq!(
        outs.iter().map(|h| usize::from(h.b)).collect::<Vec<_>>(),
        [near, far],
        "the outs in the order told"
    );
    assert_ne!(out::how(outs[1].at.2) & out::BODY, 0);
}
