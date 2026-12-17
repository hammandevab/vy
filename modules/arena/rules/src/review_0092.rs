//! Granskning 0092 (PR 47, Arena 20): the sprint, its breath, the slide
//! and the climb, tried by someone who did not write them.

use crate::geo::{self, Body, Ground, Want, JUMP, M, MANTLE_SPEEDS, MANTLE_TOP, STAND, STEP};
use crate::maps::{self, MAPS};
use crate::motion::{Motion, SLIDE_MS, SPRINT_SPEED, STAMINA};
use crate::weapons::{self, KNIFE};
use crate::{mix, mode, shot, want_of, Input, Phase, Setup, State, FREEZE, FULL, HIST, LAG, SLOTS};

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

fn staden() -> u8 {
    MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

/// A room on Staden with one player and nobody else, the game on.
fn alone() -> (State, usize) {
    let mut s = State::new();
    s.open(92);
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

fn dist(a: geo::P, b: geo::P) -> i64 {
    let (dx, dy) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    geo::isqrt(dx * dx + dy * dy)
}

/// A place on the map of `s` from which a figure with the knife goes
/// `ms` at 1.7 times its running speed the way `dir` says with nothing
/// in its way, on the ground.
fn open_run(s: &State, dir: u8, ms: i64) -> geo::P {
    let g = s.ground();
    let run = weapons::get(KNIFE).speed;
    let w = Want {
        d: [crate::step_of(dir, run * 17 / 10); 2],
        duck: false,
    };
    let want = i64::from(run) * 17 / 10 * ms;
    let map = &MAPS[usize::from(s.map)];
    let step = 2 * M;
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
    panic!("no open run of {ms} ms on {}", map.name);
}

/// A room on map `map` as a page would have it played: two players, and
/// bots filling the teams.
fn room_on(map: u8) -> (State, [usize; 2]) {
    let setup = Setup::on(map);
    let mut s = State::new();
    s.open(9_200 + u64::from(map));
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let b = s.join(b"Tva").unwrap();
    (s, [a, b])
}

/// What a player of a page of its own making could send: moves with
/// sprints asked for any way and at any moment, ducks in them, jumps,
/// moves stamped far back and a little ahead; the scope, shots, hands,
/// bikes taken where they lie.
fn anything(dice: &mut Dice, s: &State, i: usize, seq: u16) -> Input {
    let now = s.t;
    match dice.below(14) {
        0..=7 => Input::Move {
            seq,
            t: now - dice.between(-30, 600),
            dir: dice.below(256) as u8,
            moving: !dice.one_in(8),
            walking: dice.one_in(9),
            duck: dice.one_in(4),
            jump: dice.one_in(5),
            sprint: !dice.one_in(3),
            slide: dice.one_in(4),
        },
        8 => Input::Scope {
            seq,
            on: dice.one_in(2),
        },
        9 => Input::Hand {
            seq,
            slot: dice.below(3) as u8,
        },
        10 => Input::Pick {
            seq,
            id: s.drop_for(i).unwrap_or(0),
        },
        11 => Input::Reload { seq },
        _ => Input::Shot {
            seq,
            t: now - dice.between(0, 300),
            yaw: dice.below(65_536) as u16,
            pitch: dice.between(-2_000, 2_000) as i16,
            force: dice.below(256) as u8,
        },
    }
}

/// The engine and the definition agree with sprints, slides and climbs:
/// on every map, two players who sprint any way, duck in their sprints,
/// jump at edges, raise scopes, fire, take bikes and are put out, among
/// bots, through rounds and their ends. Through `advance` and through a
/// `tick` a millisecond the room is the same, field for field. (The
/// author's test holds one player alone on Staden and looks at its body
/// and breath only.)
#[test]
fn review_0092_the_engine_and_the_definition_agree_with_sprints_among_bots() {
    let (mut slides, mut sprints, mut climbs, mut rounds) = (0u32, 0u32, 0u32, 0u32);
    for map in 0..MAPS.len() as u8 {
        let (mut fast, players) = room_on(map);
        let mut slow = fast.clone();
        let mut dice = Dice(92 + u64::from(map));
        let mut seq = [0u16; 2];
        let mut now = 0i64;
        let round0 = fast.round;
        while now < 300_000 {
            now += dice.between(1, 120);
            fast.advance(now);
            slow.advance_by_ticks(now);
            assert_eq!(fast, slow, "{} at {now}", MAPS[usize::from(map)].name);
            for (k, &i) in players.iter().enumerate() {
                if dice.one_in(3) {
                    continue;
                }
                // Kept standing for most of the time, put out now and then.
                if now % 30_000 < 20_000 {
                    fast.fig[i].hp = FULL;
                    slow.fig[i].hp = FULL;
                }
                seq[k] = seq[k].wrapping_add(1);
                let input = anything(&mut dice, &fast, i, seq[k]);
                let vz = fast.fig[i].course().b.vz;
                fast.input(i, input);
                slow.input(i, input);
                let f = &fast.fig[i];
                sprints += u32::from(f.motion.sprint);
                slides += u32::from(f.motion.sliding_at(now));
                climbs += u32::from(f.course().b.vz > JUMP && f.course().b.vz != vz);
            }
        }
        rounds += u32::from(fast.round - round0) + u32::from(fast.matches);
    }
    println!("{sprints} sprinting, {slides} sliding, {climbs} climbs, {rounds} rounds");
    // (Fewer sprints since finding 1: a sprint goes the way the figure
    // faces, and these moves go any way.)
    assert!(sprints > 100 && slides > 100 && climbs > 0 && rounds >= 3);
}

/// A page of a player's own making sends a move every one to three ms,
/// stamped now, ahead and far back, asking for a sprint and ducking in
/// it: after each, a figure whose memory is full still remembers a
/// course from [`LAG`] ago (as `review::full_memory_reaches_back`, with
/// sprints: a move that reaches back and begins a slide takes up to four
/// courses, one for each part of it that is over).
#[test]
fn review_0092_a_full_memory_reaches_back_in_sprints_and_slides() {
    let mut dice = Dice(920);
    for round in 0..3u8 {
        let (mut s, players) = room_on(round % 3);
        let other = players[1];
        s.advance(FREEZE + 1_000);
        for j in 0..SLOTS {
            s.fig[j].trigger = false;
            s.fig[j].mind.think_at = i64::MAX;
        }
        for seq in 1..=3_000u16 {
            let next = s.t + dice.between(1, 3);
            s.advance(next);
            let now = s.t;
            s.fig[other].hp = FULL;
            let input = Input::Move {
                seq,
                t: now - dice.between(-20, 600),
                dir: dice.below(256) as u8,
                moving: !dice.one_in(9),
                walking: dice.one_in(9),
                duck: dice.one_in(2),
                jump: dice.one_in(6),
                sprint: !dice.one_in(4),
                slide: dice.one_in(2),
            };
            s.input(other, input);
            let f = &s.fig[other];
            if usize::from(f.hist_len) == HIST {
                let oldest = f.hist[(usize::from(f.hist_at) + 1) % HIST].t;
                assert!(
                    oldest <= now - LAG,
                    "round {round}: after {input:?} at {now} the oldest course it remembers \\
                     is from {oldest}, {} ms ago",
                    now - oldest
                );
            }
        }
    }
}

/// Every height a figure could stand at over `p`, whether or not it can
/// get there: the ground, and the top of anything up to `most` high that
/// it fits on.
fn heights(ground: &Ground<'_>, p: geo::P, most: i32) -> Vec<i32> {
    let mut all = Vec::new();
    if ground.fits(p, 0, STAND) && ground.support(p, 0) == 0 {
        all.push(0);
    }
    for w in ground.solids {
        let over = p.0 > w.x0 - geo::FIGURE
            && p.0 < w.x1 + geo::FIGURE
            && p.1 > w.y0 - geo::FIGURE
            && p.1 < w.y1 + geo::FIGURE;
        if over
            && w.z1 <= most
            && ground.support(p, w.z1) == w.z1
            && ground.fits(p, w.z1, STAND)
            && !all.contains(&w.z1)
        {
            all.push(w.z1);
        }
    }
    all
}

/// Pairs of an eye in the first team's yard, at the heights `most` and
/// a jump from them allow, and the head of a figure standing on the
/// ground of the other yard, that see each other.
fn seen_across(map: &maps::Map, most: i32) -> (u32, Option<(geo::P, i64, geo::P)>) {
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
    // (The yard's ground is where the team begins: a metre up on
    // Skärgården's home islands, granskning 0110, fynd 7.)
    let lvl = map.spawn_z;
    let stands = |p: &geo::P| ground.fits(*p, lvl, STAND) && ground.support(*p, lvl) == lvl;
    let heads: Vec<geo::P> = places.iter().copied().filter(stands).collect();
    let (mut seen, mut first) = (0, None);
    for a in &places {
        for z in heights(&ground, *a, most + lvl) {
            for eye in [
                i64::from(z) + shot::EYE,
                i64::from(z) + shot::EYE + i64::from(M),
            ] {
                let e = (i64::from(a.0), i64::from(a.1), eye);
                for b in &heads {
                    let head = (
                        -i64::from(b.0),
                        -i64::from(b.1),
                        i64::from(lvl) + shot::UP.head,
                    );
                    if shot::clear(&ground, e, head) {
                        seen += 1;
                        first.get_or_insert((*a, eye, (-b.0, -b.1)));
                    }
                }
            }
        }
    }
    (seen, first)
}

/// The places a figure with the knife can get to on `map` from its
/// ground, by walking, jumping, and with `climb` climbing: a grid of
/// `grid` over the map, with the height it stands at at each. Each is a
/// place and the solid it stands on (`usize::MAX` the ground).
fn reached(
    map: &maps::Map,
    grid: i32,
    climb: bool,
) -> std::collections::HashMap<(i32, i32, i32), (geo::P, usize)> {
    use std::collections::{HashMap, VecDeque};
    let g = map.ground();
    let mut seen: HashMap<(i32, i32, i32), (geo::P, usize)> = HashMap::new();
    let mut todo = VecDeque::new();
    let key = |p: geo::P, z: i32| (p.0.div_euclid(grid), p.1.div_euclid(grid), z);
    let on = |p: geo::P, z: i32| -> usize {
        g.solids
            .iter()
            .position(|w| {
                w.z1 == z
                    && p.0 >= w.x0 - geo::FIGURE
                    && p.0 <= w.x1 + geo::FIGURE
                    && p.1 >= w.y0 - geo::FIGURE
                    && p.1 <= w.y1 + geo::FIGURE
            })
            .unwrap_or(usize::MAX)
    };
    let mut y = -map.hy + grid / 2;
    while y < map.hy {
        let mut x = -map.hx + grid / 2;
        while x < map.hx {
            let b = g.stand((x, y), 0);
            if b.z == 0 && g.fits((x, y), 0, STAND) {
                seen.insert(key((x, y), 0), ((x, y), usize::MAX));
                todo.push_back(((x, y), 0));
            }
            x += grid;
        }
        y += grid;
    }
    let land = |mut b: Body, w: &Want| -> Option<Body> {
        for _ in 0..40 {
            b = g.walk(b, w, 40);
            if !b.air {
                return Some(b);
            }
        }
        None
    };
    while let Some((p, z)) = todo.pop_front() {
        for k in 0..8u8 {
            let w = want_of(KNIFE, k * 32, true, false, false, false);
            let b = g.stand(p, z);
            if b.z != z {
                continue;
            }
            let mut ends = Vec::new();
            ends.push(land(g.walk(b, &w, 250), &w));
            let mut j = b;
            j.jump();
            ends.push(land(j, &w));
            if climb && g.leap_speed(&b, w.d[0]) != JUMP {
                let mut c = b;
                g.leap(&mut c, w.d[0]);
                ends.push(land(c, &w));
            }
            for e in ends.into_iter().flatten() {
                if e.p.0.abs() >= map.hx || e.p.1.abs() >= map.hy {
                    continue;
                }
                let kk = key(e.p, e.z);
                if let std::collections::hash_map::Entry::Vacant(v) = seen.entry(kk) {
                    v.insert((e.p, on(e.p, e.z)));
                    todo.push_back((e.p, e.z));
                }
            }
        }
    }
    seen
}

/// What two climbs and a jump can lift an eye to in a yard does not see
/// into the other yard: `review_the_yards_are_hidden_from_every_height_
/// and_jump` takes the tops of everything up to two plain jumps high
/// (2.6 m); a climb goes up 1.9 m, so two of them, after a plain jump
/// onto a crate, reach 3.2 m and two climbs 3.8 m. Every top that high
/// in a yard, and a jump from it, is tried, whether or not a figure can
/// get there.
#[test]
fn review_0092_the_yards_are_hidden_from_every_height_two_climbs_reach() {
    let mut tried = 0;
    for map in MAPS.iter() {
        if map.buy.0 == map.buy.2 {
            continue;
        }
        tried += 1;
        for most in [M + STEP + MANTLE_TOP, 2 * MANTLE_TOP] {
            let (seen, first) = seen_across(map, most);
            assert_eq!(seen, 0, "{} up to {most}: e.g. {first:?}", map.name);
        }
    }
    // (And Gården since Arena 26, its starts behind their screens,
    // Fabriken since Arena 28, Djungeln since Arena 29, and Skärgården,
    // its home islands, since Arena 31.)
    assert_eq!(
        tried, 6,
        "Kanalen, Varvet, Gården, Fabriken, Djungeln and Skärgården have yards"
    );
}

/// A climb takes nobody higher than walking and jumping did, and to few
/// places they did not: on a grid of a metre over each map, the places
/// a figure gets to from the ground by walking, jumping and climbing,
/// against those without climbing. (0.2 to 0.3 % more on each map: the
/// tops of walls, posts and a few crates; the highest place is the same.)
#[test]
fn review_0092_a_climb_takes_nobody_higher_than_a_jump_did() {
    // (Not the race's track: everyone there rides, and a bike jumps and
    // climbs nothing, Arena 32.)
    for map in MAPS.iter().filter(|m| !m.plays(crate::mode::RACE)) {
        let plain = reached(map, M, false);
        let climbed = reached(map, M, true);
        let new = climbed.keys().filter(|k| !plain.contains_key(k)).count();
        let high = |r: &std::collections::HashMap<(i32, i32, i32), (geo::P, usize)>| {
            r.keys().map(|k| k.2).max().unwrap()
        };
        println!(
            "{}: {} places walking and jumping, {new} more climbing, the highest {} cm",
            map.name,
            plain.len(),
            high(&climbed) * 100 / M
        );
        assert_eq!(high(&plain), high(&climbed), "{}", map.name);
        assert!(new * 100 < plain.len(), "{}: {new} new places", map.name);
    }
}

/// Fynd 1. The room sprints whichever way the page says: a page of its
/// own making sprints backwards and sideways, 35 % faster than anyone
/// runs, while it faces and fires the other way. The page asks for a
/// sprint only with forward held, but the room does not hold it to that
/// (`State::may_sprint` asks whether the figure moves, not which way).
#[test]

fn review_0092_the_room_sprints_only_the_way_the_figure_faces() {
    for (off, may) in [
        (0u8, true),
        (32, true),
        (64, false),
        (128, false),
        (192, false),
    ] {
        let dir = 64u8.wrapping_add(off);
        let (mut s, me) = alone();
        let p = open_run(&s, dir, 1_000);
        // Facing east (64), going `off` from there.
        s.place_on(me, p, 0, 64 << 8);
        let t = s.t;
        s.input(me, go(1, t, dir, false, false, true));
        s.advance(t + 500);
        let went = dist(p, s.fig[me].body(s.t).p);
        let run = i64::from(weapons::get(KNIFE).speed) * 500;
        assert_eq!(
            s.fig[me].motion.sprint,
            may,
            "{off} off the way it faces: {} m in half a second, a run {} m",
            went as f64 / f64::from(M),
            run as f64 / f64::from(M)
        );
    }
}

/// Fynd 1. A shot does not end a sprint in the room. EXEMPEL.md says the
/// sprint ends when the player fires; the page stops asking for it while
/// the trigger is held, but the room fires from a sprint and sprints on.
/// A sprint's shot strays no more than a run's (`weapons::spread` takes
/// the speed no higher than the running speed).
#[test]

fn review_0092_a_shot_ends_a_sprint_in_the_room() {
    let (mut s, me) = alone();
    let p = open_run(&s, 64, 1_500);
    s.place_on(me, p, 0, 64 << 8);
    s.fig[me].secondary = weapons::PISTOL;
    s.fig[me].mag[1] = 12;
    s.input(me, Input::Hand { seq: 1, slot: 1 });
    let t = s.t;
    s.input(me, go(2, t, 64, false, false, true));
    s.advance(t + 800);
    assert!(s.fig[me].motion.sprint);
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq: 3,
            t,
            yaw: 64 << 8,
            pitch: 0,
            force: 0,
        },
    );
    assert_eq!(s.fig[me].mag[1], 11, "it fired");
    assert!(
        !s.fig[me].motion.sprint,
        "fired, and sprints on: {:?}",
        s.fig[me].motion
    );
}

/// How far a figure with the knife gets in `ms` going east, its page
/// sending a move every 16 ms as `how` has it from the figure's motion,
/// and its breath at the end. It is set on an open run every two
/// seconds, with its breath kept.
fn twenty_seconds(ms: i64, how: impl Fn(&Motion, i64, u16) -> Input) -> (i64, i32) {
    let (mut s, me) = alone();
    let t0 = s.t;
    let (mut t, mut seq, mut went) = (t0, 0u16, 0i64);
    let mut last = s.fig[me].body(t).p;
    while t < t0 + ms {
        if (t - t0) % 2_000 == 0 {
            let q = open_run(&s, 64, 2_500);
            let (m, sprint) = (s.fig[me].motion, s.fig[me].sprint);
            s.place_on(me, q, 0, 64 << 8);
            s.fig[me].motion = m;
            s.fig[me].sprint = sprint;
            last = q;
        }
        seq += 1;
        let input = how(&s.fig[me].motion, t, seq);
        s.input(me, input);
        t += 16;
        s.advance(t);
        let b = s.fig[me].body(t).p;
        went += dist(last, b);
        last = b;
    }
    (went, s.fig[me].motion.stamina_at(t))
}

/// Fynd 2. Slides one after the other cost next to no breath and go
/// further than a sprint does. A slide begins from a sprint of any
/// length, goes 1.28 times as fast as a run on the whole, and the breath
/// stands still in it: sprint one frame, duck, slide 0.8 s, stand up,
/// sprint a frame, duck again. In 20 s that is 128 m, against 113 m for
/// a page that keeps asking for a sprint and 100 m running, and 4 568 of
/// the 5 000 of breath are left: the meter the owner asked for holds
/// back nobody who slides.
#[test]

fn review_0092_slides_in_a_row_go_no_further_than_a_sprint() {
    let ms = 20_000;
    let (ran, _) = twenty_seconds(ms, |_, t, seq| go(seq, t, 64, false, false, false));
    let (sprinted, _) = twenty_seconds(ms, |_, t, seq| go(seq, t, 64, false, false, true));
    let (slid, breath) = twenty_seconds(ms, |m, t, seq| {
        if m.sliding_at(t) {
            go(seq, t, 64, true, false, false)
        } else if m.sprint {
            go(seq, t, 64, true, false, true)
        } else {
            go(seq, t, 64, false, false, true)
        }
    });
    let m = |u: i64| u / i64::from(M);
    println!(
        "in 20 s: running {} m, sprinting {} m, sliding in a row {} m with {breath} breath left",
        m(ran),
        m(sprinted),
        m(slid)
    );
    assert!(
        slid <= sprinted,
        "slides in a row {} m, a sprint {} m, a run {} m; {breath} of {STAMINA} breath left",
        m(slid),
        m(sprinted),
        m(ran)
    );
}

/// The same moves taken by a room as they are stamped, and by one that
/// has each `late` ms after its stamp: where the figure is at the end
/// of each, and the moves.
fn on_time_and_late(
    late: i64,
    stamina: i16,
    moves: &[(i64, u8, bool, bool, bool)],
) -> (Body, Body) {
    let (mut a, me) = alone();
    let p = open_run(&a, 64, 4_000);
    a.place_on(me, p, 0, 64 << 8);
    let t0 = a.t;
    a.fig[me].motion = Motion {
        stamina,
        since: t0,
        ..Motion::REST
    };
    let mut b = a.clone();
    for (k, &(at, dir, duck, jump, sprint)) in moves.iter().enumerate() {
        let m = go(k as u16 + 1, t0 + at, dir, duck, jump, sprint);
        a.advance(t0 + at);
        a.input(me, m);
        b.advance(t0 + at + late);
        b.input(me, m);
    }
    a.advance(t0 + 3_000);
    b.advance(t0 + 3_000);
    (a.fig[me].body(a.t), b.fig[me].body(b.t))
}

/// Fynd 5. The moments the room's motion changes by itself close the
/// way back for the player's moves. A move that comes late is taken
/// where its stamp says (up to [`LAG`] back), as if it had come in time,
/// and the page shows it so; but the end of the breath and each part of
/// a slide are courses the room starts itself (`State::tick` takes
/// them with `rewalk`, which sets `settled`), and a move stamped before
/// such a moment that comes after it is taken from that moment. So a
/// jump out of a slide 100 ms before its second part, heard 150 ms
/// later, is a jump 100 ms later than the player made it and the page
/// showed: 35 cm off, at a run. A turn in the last tenth of a second of
/// breath, heard 100 ms later, is 12 cm off. A slide begun and jumped
/// out of 40 ms later, both heard 350 ms late (the room takes moves up
/// to 400 ms back), slides on for 300 ms: 1.6 m off. Before Arena 20
/// nothing the room did by itself came between a running figure's moves.
#[test]

fn review_0092_a_late_move_goes_as_one_in_time_past_the_room_s_own_moments() {
    // Sprint, slide at 300, jump out of it at 500 (the second part
    // begins at 600), sprint again later.
    let slide = [
        (0, 64, false, false, true),
        (300, 64, true, false, true),
        (316, 64, true, false, false),
        (500, 64, false, true, false),
        (1_200, 64, false, false, true),
    ];
    let (a, b) = on_time_and_late(150, STAMINA as i16, &slide);
    let off_slide = dist(a.p, b.p);
    // 600 ms of breath, and eight turns in the last 100 ms of it.
    let mut turns = vec![(0, 64, false, false, true)];
    for k in 0..8u8 {
        turns.push((500 + 16 * i64::from(k), 64 + 8 * k, false, false, true));
    }
    let (a2, b2) = on_time_and_late(100, 600, &turns);
    let off_breath = dist(a2.p, b2.p);
    // A slide begun and at once jumped out of, both moves 350 ms late:
    // the room has taken the slide's first part (`motion_since` sets
    // `settled` too) when the jump comes, and jumps 260 ms late.
    let short = [
        (0, 64, false, false, true),
        (200, 64, true, false, true),
        (240, 70, true, true, false),
        (1_400, 80, false, false, false),
    ];
    let (a3, b3) = on_time_and_late(350, STAMINA as i16, &short);
    let off_short = dist(a3.p, b3.p);
    let cm = |u: i64| u * 100 / i64::from(M);
    assert!(
        off_slide == 0 && off_breath == 0 && off_short == 0,
        "a jump out of a slide {} cm off, turns at the end of the breath {} cm off, \
         a jump at once out of a slide begun late {} cm off",
        cm(off_slide),
        cm(off_breath),
        cm(off_short)
    );
}

/// Fynd 6 (ägarens beslut). Until the author decided it, one on a bike
/// climbed an edge as one on foot does: its jump against a crate 1.75 m
/// high began at 420 and it landed on the crate, bike and all. Since, a
/// bike jumps as ever and climbs nothing.
#[test]
fn review_0092_a_rider_climbs_an_edge_as_one_on_foot() {
    let (mut s, me) = alone();
    let map = &MAPS[usize::from(s.map)];
    let g = s.ground();
    let mut found = None;
    'all: for w in map.solids {
        let h = w.z1;
        if w.z0 > M / 2 || h <= 120 * M / 100 || h > 180 * M / 100 {
            continue;
        }
        for dir in [0u8, 64, 128, 192] {
            let d = want_of(weapons::BIKE, dir, true, false, false, false).d[0];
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
            let b = g.stand(p, 0);
            if b.z == 0 && g.fits(p, 0, STAND) && g.leap_speed(&b, d) != JUMP {
                found = Some((p, h, dir));
                break 'all;
            }
        }
    }
    let (p, h, dir) = found.expect("an edge on Staden");
    s.place_on(me, p, 0, u16::from(dir) << 8);
    s.fig[me].hand = weapons::BIKE_HAND;
    assert!(s.fig[me].riding());
    let t = s.t;
    s.input(me, go(1, t, dir, false, true, false));
    assert_eq!(s.fig[me].course().b.vz, JUMP);
    let mut on = None;
    for k in 1..=150 {
        s.advance(t + 10 * k);
        let b = s.fig[me].body(s.t);
        if !b.air {
            on = Some(b.z);
            break;
        }
    }
    let on = on.expect("down again");
    assert!(on < h, "a rider up on an edge {} cm high", h * 100 / M);
}

/// What the numbers of Arena 20 come to, with the knife: as EXEMPEL.md
/// says them, and what the review page says of how they feel.
#[test]
fn review_0092_the_numbers_of_the_sprint_and_the_slide() {
    let run = weapons::get(KNIFE).speed;
    let mps = |u: i64| u as f64 * 1000.0 / f64::from(M);
    // 5 m/s running, 6.75 m/s sprinting, 34 m in a whole breath.
    assert_eq!(mps(i64::from(run)), 5.0);
    assert_eq!(mps(i64::from(run * SPRINT_SPEED / 1000)), 6.75);
    let breath_m = i64::from(run * SPRINT_SPEED / 1000) * i64::from(STAMINA);
    assert_eq!(breath_m / i64::from(M), 33);
    // A slide: 5.1 m in 0.8 s, 2.55 of them in its first 0.3 s (8.5 m/s).
    let parts: Vec<i64> = crate::motion::SLIDE
        .iter()
        .map(|&(ms, k)| ms * i64::from(run) * i64::from(k) / 1000)
        .collect();
    assert_eq!(SLIDE_MS, 800);
    assert_eq!(parts.iter().sum::<i64>() * 100 / i64::from(M), 511);
    assert_eq!(parts[0] * 100 / i64::from(M), 255);
    // A whole breath back ten seconds after the rest of 1.2 s.
    let m = Motion {
        stamina: 0,
        since: 0,
        ..Motion::REST
    };
    assert_eq!(m.stamina_at(1_200 + 10_000), STAMINA);
    assert_eq!(m.stamina_at(1_200 + 999), 499);
    // A climb: the three speeds rise 1.27, 1.56 and 1.89 m; a jump 1.0.
    let rises: Vec<i32> = MANTLE_SPEEDS
        .iter()
        .map(|&v| geo::rise(v) * 100 / M)
        .collect();
    assert_eq!(rises, [126, 156, 189]);
    assert_eq!(geo::rise(JUMP), M);
}

/// What `State::motion_since` is for holds: a move that comes up to
/// 350 ms late and begins a slide, whose first part is then over when
/// the room hears of it, leaves the figure where the same move in time
/// does, to the unit; so does a sprint begun late whose breath ran out
/// before the room heard of it.
#[test]
fn review_0092_a_late_move_that_begins_a_slide_goes_as_one_in_time() {
    let slide = [
        (0, 64, false, false, true),
        (300, 64, true, false, true),
        (316, 64, true, false, false),
        (1_400, 80, false, false, false),
    ];
    let out = [
        (0, 64, false, false, true),
        (1_400, 80, false, false, false),
    ];
    for late in [0, 60, 150, 350] {
        for (what, moves, stamina) in [
            ("slide", &slide[..], STAMINA as i16),
            ("out", &out[..], 700),
        ] {
            let (a, b) = on_time_and_late(late, stamina, moves);
            assert_eq!(a, b, "{what}, {late} ms late");
        }
    }
}

/// Fynd 8, as fynd 1 but so it was before Arena 20: a bike went forward
/// and back only on the page, and sideways as fast as forward in the
/// room. Since Arena 21 the owner wants a bike to strafe: the room and
/// the page both let it go sideways as fast as forward (4 m in half a
/// second), and back at half the speed.
#[test]
fn review_0092_the_room_rides_a_bike_sideways_in_full_and_back_at_half() {
    let (mut s, me) = alone();
    let p = open_run(&s, 128, 1_000);
    s.place_on(me, p, 0, 64 << 8);
    s.fig[me].hand = weapons::BIKE_HAND;
    let t = s.t;
    // Facing east, riding south.
    s.input(me, go(1, t, 128, false, false, false));
    s.advance(t + 500);
    let went = dist(p, s.fig[me].body(s.t).p);
    assert!(
        went >= 4 * i64::from(M) - i64::from(M) / 10,
        "sideways on a bike: {} m in half a second",
        went as f64 / f64::from(M)
    );
    // Back: at half the speed.
    let p = s.fig[me].body(s.t).p;
    let t = s.t;
    s.input(me, go(2, t, 192, false, false, false));
    s.advance(t + 500);
    let back = dist(p, s.fig[me].body(s.t).p);
    assert!(back * 10 < went * 6, "back {back}, sideways {went}");
}
