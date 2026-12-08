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
        let mut nav = nav::Nav::new();
        nav.build(the_map);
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
                let spots = the_map.spot_count();
                if dice.one_in(60) || geo::dist2(p, the_map.spot(goal[k])) < i64::from(2 * M).pow(2)
                {
                    goal[k] = dice.below(spots as u64) as usize;
                }
                let q = nav.toward(p, goal[k], 3).unwrap_or(the_map.spot(goal[k]));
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
        let home = (0..5)
            .map(|k| m.spawn(side, k))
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
        s.put_out(me, foe, weapons::PISTOL, false);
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
