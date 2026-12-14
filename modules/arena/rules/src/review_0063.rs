//! Granskning 0063 (Arena 9): figures in each other's way, one on
//! another's head, the knife's swing and the bots' chance fire.
//!
//! Written by the reviewer of PR 16, who did not write the code. A test
//! that is red on the branch as reviewed is ignored and names its finding
//! in `docs/reviews/0063-arena-9.md`.

use crate::*;
use geo::STAND;

/// A room with two players in it, in play, everyone else out and still
/// (as in `tests9`).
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

/// A place on the level floor with ten metres free along y, a metre to
/// either side, outside the yards where the teams begin if the map has
/// one there: nobody stands on a head in a yard (as in `tests9`;
/// granskning 0063, fynd 5).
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

/// Middles of two figures that touch are this far apart.
const TOUCH: i32 = geo::FIGURE + BLOCK_HALF;

/// How far figure `a` is inside figure `b` now along the floor (the
/// lesser of the two ways), where their heights overlap; 0 if not.
fn depth(s: &State, a: usize, b: usize) -> i32 {
    let (p, q) = (s.fig[a].body(s.t), s.fig[b].body(s.t));
    let (dx, dy) = ((p.p.0 - q.p.0).abs(), (p.p.1 - q.p.1).abs());
    let over = p.z < q.z + q.height() - geo::STEP && q.z < p.z + p.height() - geo::STEP;
    if !over {
        return 0;
    }
    (TOUCH - dx).min(TOUCH - dy).max(0)
}

/// The direction (256 to the turn) from `a` towards `b`.
fn towards(a: P, b: P) -> u8 {
    let yaw = trig::yaw_of(
        i64::from(b.0) - i64::from(a.0),
        i64::from(b.1) - i64::from(a.1),
    );
    (yaw.wrapping_add(128) >> 8) as u8
}

/// Dice that are the same every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// Two players walk about each other on open floor for `ms`, each
/// heading near the other every 40 to 120 ms, the first one's moves
/// reaching back `lag` ms as from a page that far off: the most ms in a
/// row and in all that one was more than five centimetres inside the
/// other, and how deep it went.
fn crowd(seed: u64, lag: i64, ms: i64) -> (i64, i64, i32) {
    let (mut s, a, b) = room(seed);
    let p = open_place(&s);
    s.place(a, (p.0, p.1 - 2 * M), 0);
    s.place(b, (p.0, p.1 + 2 * M), 0);
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let end = s.t + ms;
    let mut seq = [1u16; 2];
    let mut next = [s.t; 2];
    let (mut inside, mut run, mut most_run, mut deepest) = (0i64, 0i64, 0i64, 0i32);
    while s.t < end {
        let now = s.t;
        for (k, (i, other, back)) in [(a, b, lag), (b, a, 0)].into_iter().enumerate() {
            if now < next[k] {
                continue;
            }
            // Near the other, and near where they began.
            let (q, r) = (s.fig[i].pos(now), s.fig[other].pos(now));
            let to = if geo::dist2(q, p) > i64::from(4 * M).pow(2) {
                p
            } else {
                r
            };
            let dir = towards(q, to)
                .wrapping_add(dice.roll(48) as u8)
                .wrapping_sub(24);
            s.input(
                i,
                Input::Move {
                    seq: seq[k],
                    t: now - back,
                    dir,
                    moving: true,
                    walking: false,
                    duck: false,
                    jump: false,
                    sprint: false,
                    slide: false,
                },
            );
            seq[k] = seq[k].wrapping_add(1);
            next[k] = now + 40 + dice.roll(80) as i64;
        }
        s.advance(now + 1);
        let d = depth(&s, a, b);
        if d > M / 20 {
            inside += 1;
            run += 1;
            most_run = most_run.max(run);
        } else {
            run = 0;
        }
        deepest = deepest.max(d);
    }
    (most_run, inside, deepest)
}

/// Figure `i` stands, ducking or not, jumping or not, from now.
fn stand(s: &mut State, i: usize, duck: bool, jump: bool) {
    let t = s.t;
    s.moved(i, t, (0, false, false, duck), jump, false);
}

/// `top` on the head of `under`, who stands, on open floor at `p` (as
/// in `tests9::one_stands_on_another_s_head`).
fn on_head(s: &mut State, top: usize, under: usize, p: P) {
    try_on_head(s, top, under, p);
    assert_eq!(
        s.fig[top].body(s.t).z,
        STAND,
        "on the head of one who stands"
    );
}

/// `top` jumps onto the head of `under`, who ducks at `p`, and stands
/// there while `under` stands up, if it may.
fn try_on_head(s: &mut State, top: usize, under: usize, p: P) {
    s.place(under, p, 0);
    stand(s, under, true, false);
    s.advance(s.t + 300);
    s.place(top, (p.0, p.1 - 12 * M / 10), 0);
    let ahead = towards(s.fig[top].pos(s.t), p);
    s.moved(top, s.t, (ahead, true, false, false), true, false);
    s.advance(s.t + 450);
    stand(s, top, false, false);
    s.advance(s.t + 1_500);
    stand(s, under, false, false);
    s.advance(s.t + 500);
}

// ---- what holds ------------------------------------------------------------

/// `State::advance` is `State::advance_by_ticks` with others in the
/// way: a room of bots and a player who goes for the nearest of its team,
/// its moves reaching back as far as `LAG`, ducking and jumping, through
/// two minutes and the rounds in them. Every course and body at every
/// moment asked, and the last answer to the page, are the same.
#[test]
fn review_0063_advance_is_ticks_with_others_in_the_way() {
    for seed in 1..4u64 {
        let open = || {
            let mut s = State::new();
            s.open(seed);
            let me = s.join(b"Ett").unwrap();
            (s, me)
        };
        let (mut fast, me) = open();
        let (mut slow, _) = open();
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (mut seq, mut now, mut rounds, mut seen) = (1u16, 0i64, 0u32, fast.hap_seq);
        while now < 120_000 {
            now += 1 + dice.roll(60) as i64;
            fast.advance(now);
            slow.advance_by_ticks(now);
            for i in 0..SLOTS {
                assert_eq!(
                    fast.fig[i].body(now),
                    slow.fig[i].body(now),
                    "{seed}: {i} at {now}"
                );
                assert_eq!(
                    fast.fig[i].course(),
                    slow.fig[i].course(),
                    "{seed}: {i} at {now}"
                );
            }
            let p = fast.fig[me].pos(now);
            let team = fast.fig[me].team;
            let mate = (0..SLOTS)
                .filter(|&j| j != me && fast.fig[j].alive && fast.fig[j].team == team)
                .min_by_key(|&j| geo::dist2(p, fast.fig[j].pos(now)));
            let dir = match mate {
                Some(j) => towards(p, fast.fig[j].pos(now))
                    .wrapping_add(dice.roll(64) as u8)
                    .wrapping_sub(32),
                None => dice.roll(256) as u8,
            };
            let input = Input::Move {
                seq,
                t: now - dice.roll(LAG as u64 + 1) as i64,
                dir,
                moving: dice.roll(5) != 0,
                walking: dice.roll(4) == 0,
                duck: dice.roll(4) == 0,
                jump: dice.roll(8) == 0,
                sprint: false,
                slide: dice.roll(4) == 0,
            };
            seq = seq.wrapping_add(1);
            fast.input(me, input);
            slow.input(me, input);
            while seen != fast.hap_seq {
                let h = fast.haps[seen as usize % HAPS];
                seen = seen.wrapping_add(1);
                rounds += u32::from(h.kind == hap::ROUND);
            }
        }
        assert!(rounds >= 1, "{seed}: {rounds} rounds");
        let (mut a, mut b) = ([0u8; wire::MAX_VIEW], [0u8; wire::MAX_VIEW]);
        let n = wire::write_view(&fast, me as u8, &mut a);
        let m = wire::write_view(&slow, me as u8, &mut b);
        assert_eq!(&a[..n], &b[..m]);
    }
}

/// A crowd takes no room from a player's moves (`BLOCK_SPARE`): with
/// four bots of its team milling about it, a page that sends a move
/// every 30 ms, reaching back as far as `LAG`, has no more of them left
/// untaken than alone. (After the review a move that reaches back past
/// where another has since come is taken from a little later: taken.)
#[test]
fn review_0063_a_crowd_takes_no_room_from_a_player_s_moves() {
    for lag in [0i64, 200, 400] {
        let mut untaken = [0u32; 2];
        for (k, crowd) in [false, true].into_iter().enumerate() {
            let mut s = State::new();
            s.open(3);
            let me = s.join(b"Ett").unwrap();
            s.advance(FREEZE + 10);
            let team = s.fig[me].team;
            let p = open_place(&s);
            s.place(me, p, 0);
            let near = [(M, 0), (-M, 0), (0, M), (0, -M)];
            let mut n = 0;
            for j in 0..SLOTS {
                if j == me {
                    continue;
                }
                s.fig[j].mind.think_at = i64::MAX;
                s.fig[j].trigger = false;
                if s.fig[j].team != team {
                    continue;
                }
                if !crowd || n == near.len() {
                    s.fig[j].alive = false;
                    continue;
                }
                s.place(j, (p.0 + near[n].0, p.1 + near[n].1), 0);
                n += 1;
            }
            let mut dice = Dice(77);
            let mut seq = 1u16;
            let end = s.t + 30_000;
            while s.t < end && s.phase == Phase::Play {
                let now = s.t;
                for j in 0..SLOTS {
                    let f = &s.fig[j];
                    if j != me && f.alive && f.team == team && dice.roll(4) == 0 {
                        let dir = towards(f.pos(now), s.fig[me].pos(now))
                            .wrapping_add(dice.roll(128) as u8)
                            .wrapping_sub(64);
                        let go = (dir, dice.roll(3) != 0, false, dice.roll(6) == 0);
                        s.moved(j, now, go, dice.roll(20) == 0, false);
                    }
                }
                let at = s.fig[me].pos(now);
                let dir = if geo::dist2(at, p) > i64::from(3 * M).pow(2) {
                    towards(at, p)
                } else {
                    dice.roll(256) as u8
                };
                let t = now - lag;
                let input = Input::Move {
                    seq,
                    t,
                    dir,
                    moving: true,
                    walking: false,
                    duck: dice.roll(5) == 0,
                    jump: dice.roll(10) == 0,
                    sprint: false,
                    slide: dice.roll(5) == 0,
                };
                s.input(me, input);
                seq = seq.wrapping_add(1);
                // Taken from a little later, where another has come to
                // where it was (`State::around`), is taken.
                untaken[k] += u32::from(s.fig[me].settled < t.clamp(now - LAG, now));
                s.advance(now + 30);
            }
        }
        assert!(
            untaken[1] <= untaken[0],
            "page {lag} ms off: alone, crowded {untaken:?}"
        );
    }
}

/// One that stands on another's head comes down when the one under it
/// leaves the room (it holds on the branch).
#[test]
fn review_0063_one_on_a_head_comes_down_when_the_one_under_leaves() {
    let (mut s, a, b) = room(3);
    let p = open_place(&s);
    on_head(&mut s, a, b, p);
    s.leave(b);
    s.advance(s.t + 2_000);
    let top = s.fig[a].body(s.t);
    assert_eq!(top.z, 0, "still up where the head was: {top:?}");
}

// ---- the findings ----------------------------------------------------------

/// Finding 2. Two figures that walk about each other are never more
/// than a few centimetres inside one another, whether a page's moves
/// reach back or not (`Course::blocks`). On the branch a course taken
/// afresh while the other is a few millimetres in leaves it out, as "one
/// it is already in, so that the two can part" (`blocks_among`), and the
/// two then walk through each other. A few millimetres in comes of the
/// other's course changing after one's own was taken, or of a move that
/// reaches back: with moves on time one run in five here had them in each
/// other for 3.6 s; a page 100 ms off has them in each other two thirds
/// of the time.
#[test]
fn review_0063_two_that_walk_about_each_other_stay_out_of_each_other() {
    for (lag, seeds) in [(0, 1..6), (100, 1..3)] {
        for seed in seeds {
            let (longest, all, deepest) = crowd(seed, lag, 20_000);
            assert!(
                deepest <= M / 20,
                "page {lag} ms off, seed {seed}: in each other {all} ms of 20 000, \
                 at most {longest} ms in a row, {} cm deep",
                deepest * 100 / M
            );
        }
    }
}

/// Finding 4. A bot that fires where a foe it just lost was
/// (`bot::spray`) holds its fire while one of its own team stands in the
/// line, as its aimed fire does (`FRIEND_ROOM`). On the branch it does
/// not look: here a teammate stands half way to the place, and the bot
/// fires through it about one time in two. In rooms of bots alone (both
/// games, every map, 480 rounds) bots put out 36 of their own team, one
/// in 13 rounds, against 2 before the branch, and two thirds of the shots
/// that met a teammate were fired with no foe in sight.
#[test]
fn review_0063_a_bot_holds_its_chance_fire_with_a_teammate_in_the_line() {
    let (mut s, a, _) = room(4);
    let p = open_place(&s);
    let team = s.fig[a].team;
    let mut bots = (0..SLOTS).filter(|&j| s.fig[j].bot && s.fig[j].team != team);
    let (bot, mate) = (bots.next().unwrap(), bots.next().unwrap());
    for j in [bot, mate] {
        s.fig[j].alive = true;
        s.fig[j].hp = FULL;
    }
    s.place(bot, (p.0, p.1 - 3 * M), 0);
    s.place(mate, (p.0, p.1), 0);
    // (The clock stands: with a out, a round could end.)
    s.fig[a].alive = false;
    let mut fired = 0;
    for _ in 0..40 {
        let f = &mut s.fig[bot];
        f.trigger = false;
        f.mind.foe = NOBODY;
        f.mind.lead = (p.0, p.1 + 3 * M);
        f.mind.lead_t = s.t - 300;
        f.mag[1] = weapons::get(f.secondary).magazine;
        f.hand = 1;
        f.reload_end = i64::MAX;
        f.nades = [0; nade::KINDS];
        bot::think(&mut s, bot);
        fired += u32::from(s.fig[bot].trigger);
    }
    assert_eq!(fired, 0, "fired through its teammate {fired} of 40 times");
}

/// Finding 5, the lift. One on the head of another is lifted by at most
/// `LIFT` (0.6 m, "one that stands up from ducking"), as the notes say.
/// On the branch one on the head of one who jumps goes up with it the
/// whole metre of the jump, a renewal at a time; with a jump of its own
/// at the top, ducked, its feet reach 4.07 m.
#[test]
fn review_0063_a_jump_under_lifts_no_more_than_lift() {
    let (mut s, a, b) = room(3);
    let p = open_place(&s);
    on_head(&mut s, a, b, p);
    stand(&mut s, b, false, true);
    let mut top = 0;
    for _ in 0..1_500 {
        let t = s.t;
        s.advance(t + 1);
        top = top.max(s.fig[a].body(s.t).z);
    }
    assert!(
        top <= STAND + LIFT,
        "lifted to {} cm, from {} cm",
        top * 100 / M,
        STAND * 100 / M
    );
}

/// Finding 5, the yards. What the maps promise, "nobody in one team's
/// yard sees into the other's", held by earlier reviewers' tests for
/// jumps and crates (`review::seen_across`), for one standing on a
/// teammate's head in the yard and jumping from there. On the branch, on
/// Ruinen one standing on a head saw heads standing in the other yard,
/// and jumping from a head one did on Hamnen and Lagret too. A shot
/// goes the same way: the yard stops only shots through its walls.
///
/// After the review the owner's word is no boost in a yard (the review
/// gave it as one way out): here, on every map with yards, one who jumps
/// onto a teammate's head in its yard does not stay up there, so no eye
/// there is higher than jumps and crates take it. That the eyes jumps and
/// crates give see nothing is `review::seen_across`'s.
#[test]
fn review_0063_no_one_in_a_yard_sees_into_the_other_from_a_teammate_s_head() {
    let mut stood = Vec::new();
    for (k, map) in maps::MAPS.iter().enumerate() {
        if map.plays(mode::LAST) {
            continue;
        }
        let game = if map.plays(mode::OUT) {
            mode::OUT
        } else {
            mode::ZONES
        };
        let mut s = State::new();
        s.open(3);
        let setup = Setup {
            mode: game,
            map: k as u8,
            bots: 1,
            fill: false,
            takeover: true,
        };
        let a = s.join_with(b"Ett", Some(setup)).unwrap();
        let b = s.join(b"Tva").unwrap();
        s.advance(FREEZE + 10);
        assert_eq!(s.phase, Phase::Play);
        let p = yard_place(&s);
        try_on_head(&mut s, a, b, p);
        let top = s.fig[a].body(s.t);
        if top.z > geo::STEP {
            stood.push((map.name, top.z * 100 / M));
        }
    }
    assert!(
        stood.is_empty(),
        "stood on a head in a yard (cm up): {stood:?}"
    );
}

/// A place in the first team's yard with level floor from a metre and a
/// half before it along y to half a metre after, half a metre to either
/// side.
fn yard_place(s: &State) -> P {
    let ground = s.ground();
    let (x0, y0, x1, y1) = s.the_map().buy;
    let step = M / 4;
    let mut y = y0 + 3 * M / 2;
    while y < y1 - M / 2 {
        let mut x = x0 + M / 2;
        while x < x1 - M / 2 {
            let flat = (-6..=2).all(|ky| {
                (-2..=2).all(|kx| {
                    let q = (x + kx * M / 4, y + ky * M / 4);
                    ground.in_yard(q) && ground.fits(q, 0, STAND) && ground.support(q, 0) == 0
                })
            });
            if flat {
                return (x, y);
            }
            x += step;
        }
        y += step;
    }
    panic!("a place in the yard");
}

/// Finding 6. One that stands on another's head comes down onto it when
/// the one under it ducks. On the branch the course it takes afresh then
/// has the one under as it was a moment before, standing (its box from
/// that moment is in `sweep`), and as neither of the two goes anywhere
/// it is not taken afresh again (`State::plan_renew`): it stands on the
/// air 0.55 m over the ducked head until one of them moves.
#[test]
fn review_0063_one_on_a_head_comes_down_when_the_one_under_ducks() {
    let (mut s, a, b) = room(3);
    let p = open_place(&s);
    on_head(&mut s, a, b, p);
    stand(&mut s, b, true, false);
    s.advance(s.t + 2_000);
    let (top, under) = (s.fig[a].body(s.t), s.fig[b].body(s.t));
    assert!(under.ducked);
    assert_eq!(
        top.z,
        under.z + geo::DUCK,
        "on the air over the ducked head: {} cm",
        top.z * 100 / M
    );
}

/// Finding 7. A knife's swing that misses both lands on a foe within the
/// swing rather than on a teammate in it. On the branch it lands on the
/// nearest figure in the swing whatever its team: here a teammate 0.8 m
/// off, 25 degrees to one side, takes it, and the foe 1.4 m off, 15
/// degrees to the other side and nearer the aim, does not.
#[test]
fn review_0063_a_forgiving_swing_takes_the_foe_not_a_teammate() {
    let mut s = State::new();
    s.open(3);
    let me = s.join(b"Prov").unwrap();
    s.advance(FREEZE + 10);
    let team = s.fig[me].team;
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == team)
        .unwrap();
    let foe = (0..SLOTS).find(|&j| s.fig[j].team != team).unwrap();
    for j in 0..SLOTS {
        if j != me && j != mate && j != foe {
            s.fig[j].alive = false;
        }
        s.fig[j].mind.think_at = i64::MAX;
        s.fig[j].trigger = false;
        s.fig[j].armour = 0;
    }
    s.fig[me].hand = weapons::Slot::Knife as u8;
    let p = open_place(&s);
    // The player faces along y.
    let at = |r: f64, deg: f64| {
        let a = deg.to_radians();
        (
            p.0 + (r * a.sin() * f64::from(M)) as i32,
            p.1 + (r * a.cos() * f64::from(M)) as i32,
        )
    };
    s.place(me, p, 0);
    s.place(foe, at(1.4, -15.0), 0);
    s.place(mate, at(0.8, 25.0), 0);
    s.advance(s.t + 10);
    let t = s.t;
    let eye = s.eye_at(me, t);
    let chest = shot::chest_of(&s.fig[foe].body(t));
    let flat = geo::isqrt((chest.0 - eye.0).pow(2) + (chest.1 - eye.1).pow(2));
    s.input(
        me,
        Input::Shot {
            seq: 1,
            t,
            yaw: 0,
            pitch: trig::pitch_of(flat, chest.2 - eye.2),
            force: 0,
        },
    );
    let (foe_hp, mate_hp) = (s.fig[foe].hp, s.fig[mate].hp);
    assert!(
        foe_hp < FULL && mate_hp == FULL,
        "the foe has {foe_hp}, the teammate {mate_hp}"
    );
}
