//! The rules held against themselves: the engine against the definition,
//! the walking rule against stepping, shots against plain geometry, and
//! the game's own promises (money, rounds, buying, lag).

use crate::geo::{self, Ground, Mode, Solid, FIGURE, M, P};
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

fn at(a: P, s: P, j: i64) -> P {
    (
        a.0 + (i64::from(s.0) * j) as i32,
        a.1 + (i64::from(s.1) * j) as i32,
    )
}

// ---- the maps --------------------------------------------------------------

/// Every map: its starting places and spots are free and reachable from
/// each other, its buy zone holds its starting places, and no two solids
/// that stop a figure leave it shut in.
#[test]
fn the_maps_are_open_where_they_have_to_be() {
    for (k, map) in maps::MAPS.iter().enumerate() {
        let ground = map.ground();
        let mut nav = nav::Nav::new();
        nav.build(map);
        for team in 0..2u8 {
            for j in 0..5 {
                let p = map.spawn(team, j);
                assert!(
                    ground.free(p, FIGURE),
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
            assert!(ground.free(p, FIGURE), "{}: spot {s} {p:?}", map.name);
        }
        // The open squares are those whose middle is free.
        for c in 0..usize::from(nav.w) * usize::from(nav.h) {
            assert_eq!(
                nav.open(c),
                ground.free(nav.middle(c), FIGURE),
                "{}: square {c}",
                map.name
            );
        }
        // The solids of one side and the turned ones do not overlap in a
        // way that leaves one inside another unseen.
        assert!(map.solids.len() > 40, "map {k}");
        assert!(map.solids[..map.walls].iter().all(Solid::blocks));
        assert!(!map.solids[map.walls..].iter().any(Solid::blocks));
        assert!(map.hx <= 32 * M && map.hy <= 32 * M);
    }
}

// ---- the walking rule ------------------------------------------------------

fn layout(dice: &mut Dice) -> Vec<Solid> {
    let mut walls: Vec<Solid> = Vec::new();
    for _ in 0..dice.between(1, 6) {
        let (w, h) = (
            dice.between(1, 80) as i32 * 2_000,
            dice.between(1, 80) as i32 * 2_000,
        );
        let (x0, y0) = match walls.last().filter(|_| dice.below(2) == 0) {
            Some(last) => {
                let gap = 2 * FIGURE + dice.between(-300, 300) as i32;
                if dice.below(2) == 0 {
                    (last.x1 + gap, last.y0 + dice.between(-9, 9) as i32 * 1_000)
                } else {
                    (last.x0 + dice.between(-9, 9) as i32 * 1_000, last.y1 + gap)
                }
            }
            None => (
                dice.between(-8 * i64::from(M), 8 * i64::from(M)) as i32,
                dice.between(-8 * i64::from(M), 8 * i64::from(M)) as i32,
            ),
        };
        walls.push(Solid {
            x0,
            y0,
            x1: x0 + w,
            y1: y0 + h,
            z0: if dice.below(8) == 0 { 3 * M } else { 0 },
            z1: 4 * M,
            look: 0,
        });
    }
    walls
}

#[test]
fn the_walking_rule_is_followed_exactly_among_any_solids() {
    let mut dice = Dice(8);
    let mut seen = [[0u32; 4]; 4];
    for _ in 0..2_000 {
        let walls = layout(&mut dice);
        let blocking: Vec<Solid> = walls.iter().copied().filter(Solid::blocks).collect();
        let ground = Ground {
            solids: &walls,
            walls: &blocking,
            hx: 20 * M,
            hy: 14 * M,
        };
        let w = walls[dice.below(walls.len() as u64) as usize];
        let p = (
            dice.between(i64::from(w.x0 - FIGURE), i64::from(w.x1 + FIGURE)) as i32,
            if dice.below(2) == 0 {
                w.y0 - FIGURE
            } else {
                w.y1 + FIGURE
            },
        );
        if !ground.free(p, FIGURE) {
            continue;
        }
        let d = dice.step(384);
        let mut p = p;
        let mut left = 5_000i64;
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
        let start = p;
        let mut q = start;
        for _ in 0..400 {
            let s = ground.choose(q, d).step(d);
            q = (q.0 + s.0, q.1 + s.1);
        }
        assert_eq!(ground.walk(start, d, 400), q);
    }
    let (stay, full, x, y) = (0, 1, 2, 3);
    for (from, to) in [(full, x), (full, y), (full, stay), (x, full), (y, full)] {
        assert!(seen[from][to] > 0, "{from} to {to}: {seen:?}");
    }
}

#[test]
fn a_solid_over_the_heads_stops_no_one() {
    let roof = [Solid {
        x0: -M,
        y0: -M,
        x1: M,
        y1: M,
        z0: geo::HEADROOM,
        z1: 3 * M,
        look: 0,
    }];
    let ground = Ground {
        solids: &roof,
        walls: &[],
        hx: 10 * M,
        hy: 10 * M,
    };
    assert!(ground.free((0, 0), FIGURE));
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

#[test]
fn a_shot_meets_head_body_and_legs_where_they_are() {
    let m = i64::from(M);
    let eye = (0, 0, shot::EYE);
    let target = (0, 10 * M);
    // Straight ahead at eye height: the head.
    let d = trig::dir(0, trig::pitch_of(10 * m, shot::HEAD_Z - shot::EYE));
    let (t, zone) = shot::ray_figure(eye, d, target).unwrap();
    assert_eq!(zone, Zone::Head);
    assert!((t.units() - (10 * m - shot::HEAD_R)).abs() < m / 20);
    // Down at the chest, the stomach, the legs.
    for (z, want) in [
        (125 * m / 100, Zone::Chest),
        (95 * m / 100, Zone::Stomach),
        (50 * m / 100, Zone::Legs),
    ] {
        let d = trig::dir(0, trig::pitch_of(10 * m, z - shot::EYE));
        assert_eq!(shot::ray_figure(eye, d, target).unwrap().1, want, "{z}");
    }
    // A little to the side of the body misses it.
    let d = trig::dir(trig::yaw_of(45 * m / 100, 10 * m), 0);
    assert!(shot::ray_figure(eye, d, target).is_none());
    // Behind the shooter is never hit.
    assert!(shot::ray_figure(eye, trig::dir(32_768, 0), target).is_none());
}

#[test]
fn harm_follows_zone_armour_and_distance() {
    let rifle = weapons::get(weapons::RIFLE);
    let (hp, ar) = shot::harm(rifle, Zone::Head, 5 * i64::from(M), 0, false);
    assert!(
        hp >= 100,
        "a rifle kills with one shot to a bare head: {hp}"
    );
    assert_eq!(ar, 0);
    let (hp, _) = shot::harm(rifle, Zone::Head, 5 * i64::from(M), 100, true);
    assert!(hp >= 100, "and through a helmet: {hp}");
    let (hp, ar) = shot::harm(rifle, Zone::Chest, 5 * i64::from(M), 100, false);
    assert!(
        hp < 30 && ar > 0,
        "armour takes part of a body shot: {hp} {ar}"
    );
    let pistol = weapons::get(weapons::PISTOL);
    let (near, _) = shot::harm(pistol, Zone::Chest, 2 * i64::from(M), 0, false);
    let (far, _) = shot::harm(pistol, Zone::Chest, 40 * i64::from(M), 0, false);
    assert!(far < near, "{far} {near}");
    let sniper = weapons::get(weapons::SNIPER);
    let (hp, _) = shot::harm(sniper, Zone::Chest, 40 * i64::from(M), 100, true);
    assert!(hp >= 100, "the heavy rifle kills with one body shot: {hp}");
}

// ---- a room ----------------------------------------------------------------

fn room(seed: u64) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    let me = s.join(b"Prov").unwrap();
    (s, me)
}

#[test]
fn a_room_fills_with_bots_and_begins_a_round() {
    let (mut s, me) = room(1);
    assert_eq!(s.present(), SLOTS);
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
            if ground.free(a, FIGURE)
                && ground.free(b, FIGURE)
                && shot::clear(&ground, eye_a, eye_b)
            {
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
    let pitch = trig::pitch_of(flat, shot::HEAD_Z - shot::EYE);
    let before = s.hap_seq;
    s.input(
        me,
        Input::Shot {
            seq: 1,
            t: t0,
            yaw,
            pitch,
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

/// Everything of a room but its clock and its ways, which never change
/// within a match.
fn moment(s: &State) -> (Vec<Figure>, Vec<Hap>, u32, Phase, i64, u8, [u8; 2], u8, u64) {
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
                },
                4..=6 => Input::Shot {
                    seq,
                    t: now - dice.between(0, 300),
                    yaw: dice.below(65_536) as u16,
                    pitch: dice.between(-2_000, 2_000) as i16,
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
    assert_ne!(s.map, map, "the next map");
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
        },
        Input::Shot {
            seq: 8,
            t: 1300,
            yaw: 40_000,
            pitch: -300,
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
    // The page walks a figure from its course; so does the room.
    let (mut s, me) = room(6);
    s.advance(FREEZE + 100);
    s.input(
        me,
        Input::Move {
            seq: 1,
            t: s.t,
            dir: 40,
            moving: true,
            walking: false,
        },
    );
    let c = s.fig[me].course();
    let later = s.t + 3_000;
    s.advance(later);
    let ground = s.ground();
    assert_eq!(ground.walk(c.p, c.d, later - c.t), s.fig[me].pos(later));
    assert_eq!(s.fig[me].mode == Mode::Stay, s.fig[me].step() == (0, 0));
}
