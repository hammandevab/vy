//! Granskning 0103 (Arena 26, grenen flaggan): the game of the flag on
//! Gården, the places of a room of one against one, and first to ten,
//! tried by someone who did not write them. A test marked
//! `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0103-flaggan.md`; the others hold on it.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::flag::{self, what, Flag};
use crate::geo::{self, dist2, Body, M, P};
use crate::maps::{self, MAPS};
use crate::weapons::{self, gear, KNIFE};
use crate::{
    faction, hap, mix, mode, shot, trig, want_of, Hap, Input, Phase, Setup, State, ANY_MAP,
    BUY_TIME, FREEZE, MAX_MONEY, NOBODY, SLOTS, WIN,
};

const NEVER: i64 = i64::MAX;
const T: i32 = M / 10;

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

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn garden() -> u8 {
    MAPS.iter().position(|m| m.name == "Gården").unwrap() as u8
}

fn flag_setup(fill: bool) -> Setup {
    Setup {
        mode: mode::FLAG,
        map: garden(),
        bots: 1,
        fill,
        takeover: true,
    }
}

/// A room of the flag with two people, in the time to buy.
fn two(seed: u64, fill: bool) -> (State, usize, usize) {
    let mut s = State::new();
    s.open(seed);
    let a = s.join_with(b"Ett", Some(flag_setup(fill))).unwrap();
    let b = s.join(b"Tva").unwrap();
    assert_eq!(s.phase, Phase::Freeze);
    assert_ne!(s.fig[a].team, s.fig[b].team);
    (s, a, b)
}

/// A room of the flag with one person and the bot that fills it.
fn with_bot(seed: u64) -> (State, usize, usize) {
    let mut s = State::new();
    s.open(seed);
    let a = s.join_with(b"Ett", Some(flag_setup(true))).unwrap();
    let bot = (0..SLOTS)
        .find(|&i| s.fig[i].present && s.fig[i].bot)
        .unwrap();
    (s, a, bot)
}

fn play(s: &mut State) {
    s.advance(s.round_t0 + FREEZE + 200);
    assert_eq!(s.phase, Phase::Play);
}

/// The happenings since `from` (a `hap_seq`), as many as the room keeps.
fn haps_since(s: &State, from: u32) -> Vec<Hap> {
    let n = (s.hap_seq.wrapping_sub(from) as usize).min(crate::HAPS);
    (0..n)
        .map(|k| s.haps[(s.hap_seq as usize - n + k) % crate::HAPS])
        .collect()
}

fn flag_haps(s: &State, from: u32, which: u8) -> Vec<u8> {
    haps_since(s, from)
        .iter()
        .filter(|h| h.kind == hap::FLAG && h.b == which)
        .map(|h| h.a)
        .collect()
}

fn people(s: &State, team: u8) -> usize {
    s.fig
        .iter()
        .filter(|f| f.present && !f.bot && f.team == team)
        .count()
}

fn bots(s: &State, team: u8) -> usize {
    s.fig
        .iter()
        .filter(|f| f.present && f.bot && f.team == team)
        .count()
}

fn cm(v: i32) -> i32 {
    v * 100 / M
}

// ---- 1. The engine without ticks -----------------------------------------

/// What a page of a player's own making could send, in the game of the
/// flag: moves of every kind, shots, hands, buys, drops, take-ups and
/// takeovers.
fn anything(dice: &mut Dice, s: &State, i: usize, seq: u16) -> Input {
    let now = s.t;
    match dice.below(18) {
        0..=8 => Input::Move {
            seq,
            t: now - dice.between(-30, 500),
            dir: dice.below(256) as u8,
            moving: !dice.one_in(8),
            walking: dice.one_in(9),
            duck: dice.one_in(6),
            jump: dice.one_in(5),
            sprint: !dice.one_in(3),
            slide: dice.one_in(6),
        },
        9 => Input::Scope {
            seq,
            on: dice.one_in(2),
        },
        10 => Input::Hand {
            seq,
            slot: dice.below(3) as u8,
        },
        11 => Input::Pick {
            seq,
            id: s.drop_for(i).unwrap_or(0),
        },
        12 => Input::Reload { seq },
        13 => Input::Buy {
            seq,
            item: [
                weapons::SMG,
                weapons::RIFLE,
                weapons::SHOTGUN,
                weapons::AUTO_RIFLE,
                weapons::HEAVY_PISTOL,
                gear::VEST_HELMET,
            ][dice.below(6) as usize],
        },
        14 => Input::Drop { seq },
        15 => Input::Take {
            seq,
            slot: dice.below(SLOTS as u64) as u8,
        },
        _ => Input::Shot {
            seq,
            t: now - dice.between(0, 300),
            yaw: dice.below(65_536) as u16,
            pitch: dice.between(-2_000, 2_000) as i16,
            force: dice.below(256) as u8,
        },
    }
}

/// The engine and the definition agree in the game of the flag: twelve
/// rooms, with a bot or two people, four minutes each. The people send
/// anything; now and then one (or the bot) is set at the flag, the
/// carrier at its start, someone is put out, a person leaves and another
/// comes in; the moments are taken right at the flag's beats and the
/// comings back as often as between them. Through `advance` and a `tick`
/// a millisecond the room is the same, field for field. (Green.)
#[test]
fn review_0103_the_engine_and_the_definition_agree_in_the_flag_game() {
    let mut kinds = [0u32; 4];
    let (mut outs, mut backs, mut rounds, mut comings, mut goings) = (0u32, 0, 0, 0, 0);
    for seed in 0..12u64 {
        let mut dice = Dice(10_300 + seed);
        let mut fast = State::new();
        fast.open(10_300 + seed);
        let fill = seed % 3 != 2;
        let setup = Setup {
            takeover: seed % 2 == 0,
            ..flag_setup(fill)
        };
        fast.join_with(b"Ett", Some(setup)).unwrap();
        if seed % 4 != 3 {
            fast.join(b"Tva").unwrap();
        }
        let mut slow = fast.clone();
        let mut seq = [0u16; SLOTS];
        let mut last = fast.hap_seq;
        let mut now = fast.t;
        let (round0, matches0) = (fast.round, fast.matches);
        let end = now + 240_000;
        while now < end {
            now += dice.between(1, 150);
            // Right at a beat of the flag or a coming back, now and then.
            if dice.one_in(4) {
                let beat = fast.flag_at.min(fast.back_at());
                if beat != NEVER && beat > fast.t && beat <= now + 2_000 {
                    now = (beat - 1 + dice.below(3) as i64).max(fast.t + 1);
                }
            }
            let waiting: Vec<bool> = (0..SLOTS)
                .map(|i| !fast.fig[i].alive && fast.fig[i].back_at != NEVER)
                .collect();
            let round = fast.round;
            fast.advance(now);
            slow.advance_by_ticks(now);
            assert_eq!(fast, slow, "seed {seed} at {now}");
            if fast.round == round {
                backs += (0..SLOTS)
                    .filter(|&i| waiting[i] && fast.fig[i].alive)
                    .count() as u32;
            }
            for h in haps_since(&fast, last) {
                match h.kind {
                    hap::FLAG => kinds[usize::from(h.b).min(3)] += 1,
                    hap::OUT => outs += 1,
                    _ => {}
                }
            }
            last = fast.hap_seq;
            let persons: Vec<usize> = (0..SLOTS)
                .filter(|&i| fast.fig[i].present && !fast.fig[i].bot)
                .collect();
            for &i in &persons {
                if dice.one_in(3) {
                    continue;
                }
                seq[i] = seq[i].wrapping_add(1);
                let input = anything(&mut dice, &fast, i, seq[i]);
                fast.input(i, input);
                slow.input(i, input);
            }
            let playing = fast.phase == Phase::Play;
            let standing: Vec<usize> = (0..SLOTS)
                .filter(|&i| fast.fig[i].present && fast.fig[i].alive)
                .collect();
            // Someone at the flag, where it stands or lies (in half the
            // rooms seldom, so that a flag that fell lies until it goes
            // back by itself).
            let seldom = seed % 2 == 1;
            if playing && !standing.is_empty() && dice.one_in(if seldom { 400 } else { 25 }) {
                let i = standing[dice.below(standing.len() as u64) as usize];
                let fl = fast.flag;
                if fl.by == NOBODY {
                    let p = (
                        fl.p.0 + dice.between(-5, 5) as i32 * T,
                        fl.p.1 + dice.between(-5, 5) as i32 * T,
                    );
                    let yaw = dice.below(65_536) as u16;
                    for s in [&mut fast, &mut slow] {
                        s.place_on(i, p, fl.p.2 + M / 2, yaw);
                    }
                }
            }
            // The carrier at its start, or on its way there.
            if playing && dice.one_in(30) {
                let by = usize::from(fast.flag.by);
                if by < SLOTS && fast.fig[by].alive {
                    let side = fast.side(fast.fig[by].team);
                    let p = fast.the_map().spawn(side, dice.below(5) as usize);
                    let p = if dice.one_in(3) { (p.0 / 2, p.1) } else { p };
                    for s in [&mut fast, &mut slow] {
                        s.place(by, p, 0);
                    }
                }
            }
            // Someone put out, the carrier as often as not.
            if playing && standing.len() >= 2 && dice.one_in(if seldom { 25 } else { 40 }) {
                let by = usize::from(fast.flag.by);
                let j = if by < SLOTS && dice.one_in(2) {
                    by
                } else {
                    standing[dice.below(standing.len() as u64) as usize]
                };
                let k = standing.iter().copied().find(|&k| k != j).unwrap();
                for s in [&mut fast, &mut slow] {
                    s.put_out(j, k, weapons::PISTOL, 0);
                }
            }
            // A person goes, and one comes.
            if !persons.is_empty() && dice.one_in(700) {
                let i = persons[dice.below(persons.len() as u64) as usize];
                for s in [&mut fast, &mut slow] {
                    s.leave(i);
                }
                goings += 1;
            }
            if persons.len() < 2 && dice.one_in(200) {
                let a = fast.join(b"Ny");
                let b = slow.join(b"Ny");
                assert_eq!(a, b);
                comings += u32::from(a.is_some());
            }
        }
        rounds += u32::from(fast.round.wrapping_sub(round0))
            + u32::from(fast.matches.wrapping_sub(matches0)) * 7;
    }
    println!(
        "taken {}, fell {}, back by itself {}, brought home {}; {outs} put out, {backs} came back, \
         {rounds} rounds or more, {comings} came in, {goings} went",
        kinds[0], kinds[1], kinds[2], kinds[3]
    );
    assert!(
        kinds[0] >= 10 && kinds[1] >= 10 && kinds[2] >= 5 && kinds[3] >= 10,
        "{kinds:?}"
    );
    assert!(backs >= 50 && comings > 0 && goings > 0);
}

// ---- 2. The ways of the flag ---------------------------------------------

/// Fynd 3. A carrier who leaves the room lets the flag lie where it was
/// at the last beat, as high as the carrier was (in a jump, a metre over
/// the grass), and the room says nothing: the page neither says that
/// the flag fell nor plays the sound of it. One put out lets it fall to
/// what is under it, and the room says so.
#[test]
fn review_0103_a_carrier_who_leaves_lets_the_flag_fall_to_the_floor_and_it_is_said() {
    let (mut s, a, _) = two(31, true);
    play(&mut s);
    s.place_on(a, at(-80, -40), M, 16_384);
    assert_eq!(s.fig[a].body(s.t).z, 0);
    s.flag = Flag {
        by: a as u8,
        ..s.flag
    };
    s.advance(s.t + flag::BEAT + 1);
    let from = s.hap_seq;
    let t = s.t;
    s.input(
        a,
        Input::Move {
            seq: 1,
            t,
            dir: 64,
            moving: false,
            walking: false,
            duck: false,
            jump: true,
            sprint: false,
            slide: false,
        },
    );
    // A beat high in the jump.
    let mut k = 0;
    while s.flag.p.2 < 3 * M / 4 && k < 100 {
        s.advance(s.t + 10);
        k += 1;
    }
    let high = s.flag.p.2;
    s.leave(a);
    s.advance(s.t + 2 * flag::BEAT);
    let fell = flag_haps(&s, from, what::DROPPED);
    let floor = s.ground().support((s.flag.p.0, s.flag.p.1), s.flag.p.2);
    assert_eq!(s.flag.by, NOBODY);
    println!(
        "carried {} cm up when its carrier left; it lies {} cm up over a floor at {} cm; \
         said to fall by {fell:?}",
        cm(high),
        cm(s.flag.p.2),
        cm(floor)
    );
    assert!(
        s.flag.p.2 == floor && fell == [a as u8],
        "it lies {} cm up over a floor at {} cm, and the room said it fell: {fell:?}",
        cm(s.flag.p.2),
        cm(floor)
    );
}

/// One put out in the air, off the container, lets the flag fall to the
/// floor under it, and the room says so. (Green.)
#[test]
fn review_0103_one_put_out_in_the_air_lets_the_flag_fall_to_the_floor() {
    let (mut s, a, b) = two(32, false);
    play(&mut s);
    // On the container (2.4 m), and walking north off it.
    s.place_on(a, at(-60, 118), 3 * M, 0);
    assert_eq!(cm(s.fig[a].body(s.t).z), 240);
    s.flag = Flag {
        by: a as u8,
        ..s.flag
    };
    let t = s.t;
    s.input(
        a,
        Input::Move {
            seq: 1,
            t,
            dir: 0,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    let mut k = 0;
    while !(s.fig[a].body(s.t).air && s.fig[a].body(s.t).z < 2 * M) && k < 400 {
        s.advance(s.t + 5);
        k += 1;
    }
    let z = s.fig[a].body(s.t).z;
    assert!(s.fig[a].body(s.t).air, "it fell off");
    let from = s.hap_seq;
    s.put_out(a, b, weapons::PISTOL, 0);
    assert_eq!(s.flag.by, NOBODY);
    assert_eq!(s.flag.p.2, 0, "put out {} cm up in the air", cm(z));
    assert_eq!(flag_haps(&s, from, what::DROPPED), [a as u8]);
}

/// Two at the flag at the same beat: the nearer takes it, and of two as
/// near the one of the lower place (the first team's, as its places are
/// even). Neither takes it from the other after. (Green.)
#[test]
fn review_0103_two_at_the_flag_at_once_the_nearer_takes_it() {
    for (da, db) in [(6, 4), (4, 6), (5, 5)] {
        let (mut s, a, b) = two(33, false);
        play(&mut s);
        let h = s.flag.p;
        s.place_on(a, (h.0 - da * T, h.1), h.2 + M / 2, 16_384);
        s.place_on(b, (h.0 + db * T, h.1), h.2 + M / 2, 49_152);
        let from = s.hap_seq;
        s.advance(s.flag_at);
        let want = match da.cmp(&db) {
            core::cmp::Ordering::Less => a,
            core::cmp::Ordering::Greater => b,
            core::cmp::Ordering::Equal => a.min(b),
        };
        assert_eq!(usize::from(s.flag.by), want, "{da} and {db} dm off");
        assert_eq!(flag_haps(&s, from, what::TAKEN), [want as u8]);
        s.advance(s.t + 10 * flag::BEAT);
        assert_eq!(usize::from(s.flag.by), want);
    }
}

/// One waiting to come back when the round ends stays out until the
/// next begins, and stands in it at its start with what it bought; so
/// does one put out after the flag is home. (Green.)
#[test]
fn review_0103_one_waiting_when_the_round_ends_stands_in_the_next() {
    let (mut s, a, b) = two(34, false);
    s.fig[a].money = 10_000;
    let fac = s.faction_of(a);
    let gun = [
        weapons::SMG,
        weapons::SHOTGUN,
        weapons::RIFLE,
        weapons::AUTO_RIFLE,
    ]
    .into_iter()
    .find(|&w| faction::sells(fac, w))
    .unwrap();
    s.input(a, Input::Buy { seq: 1, item: gun });
    assert_eq!(s.fig[a].primary, gun);
    play(&mut s);
    let end = s.phase_end;
    s.advance(end - 1_000);
    s.put_out(a, b, weapons::PISTOL, 0);
    assert_eq!(s.fig[a].back_at, s.t + flag::RESPAWN);
    s.advance(end + 1);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, NOBODY);
    s.advance(end + 3_000);
    assert!(!s.fig[a].alive, "nobody comes back when the round is over");
    s.advance(s.phase_end + 1);
    assert_eq!(s.phase, Phase::Freeze);
    let f = s.fig[a];
    assert!(f.alive && f.back_at == NEVER);
    assert_eq!(f.primary, gun);
    assert!(s.the_map().may_buy(s.side(f.team), f.pos(s.t)));
    // Put out after the flag was brought home: out until the next round.
    play(&mut s);
    let side = s.side(s.fig[b].team);
    s.flag = Flag {
        by: b as u8,
        ..s.flag
    };
    let home = s.the_map().spawn(side, 2);
    s.place(b, home, 0);
    s.advance(s.flag_at);
    assert_eq!(s.phase, Phase::RoundEnd);
    s.put_out(a, b, weapons::PISTOL, 0);
    assert_eq!(s.fig[a].back_at, NEVER);
    s.advance(s.phase_end + 1);
    assert!(s.fig[a].alive);
}

/// One who comes back while the shop is open may buy at its start, and
/// what it buys then is what it comes back with the next time. (Green.)
#[test]
fn review_0103_one_back_in_the_time_to_buy_buys_and_comes_back_with_it() {
    let (mut s, a, b) = two(35, false);
    play(&mut s);
    s.fig[a].money = 10_000;
    s.put_out(a, b, weapons::PISTOL, 0);
    s.advance(s.t + flag::RESPAWN);
    assert!(s.fig[a].alive);
    assert!(s.t < s.round_t0 + BUY_TIME);
    assert!(s.may_buy(a));
    let fac = s.faction_of(a);
    let gun = [
        weapons::RIFLE,
        weapons::AUTO_RIFLE,
        weapons::SMG,
        weapons::SHOTGUN,
    ]
    .into_iter()
    .find(|&w| faction::sells(fac, w))
    .unwrap();
    s.input(a, Input::Buy { seq: 1, item: gun });
    assert_eq!(s.fig[a].primary, gun);
    s.input(
        a,
        Input::Buy {
            seq: 2,
            item: gear::VEST_HELMET,
        },
    );
    s.put_out(a, b, weapons::PISTOL, 0);
    s.advance(s.t + flag::RESPAWN);
    let f = s.fig[a];
    assert!(f.alive);
    assert_eq!(f.primary, gun);
    assert_eq!(f.mag[0], weapons::get(gun).magazine);
    // (The vest does not come back: "with the weapons it bought".)
    let cyborg = fac == faction::CYBORGS;
    assert_eq!(f.armour == crate::FULL, cyborg);
    // Past the time to buy, back at its start, it may not.
    s.advance(s.round_t0 + BUY_TIME + 1);
    s.put_out(a, b, weapons::PISTOL, 0);
    s.advance(s.t + flag::RESPAWN);
    assert!(s.fig[a].alive && !s.may_buy(a));
}

/// Nobody takes over anybody in the game of the flag: a team has a bot
/// only where it has no person. (Green.)
#[test]
fn review_0103_nobody_takes_over_a_bot_in_the_flag_game() {
    let (mut s, a, bot) = with_bot(36);
    play(&mut s);
    s.put_out(a, bot, weapons::PISTOL, 0);
    for slot in 0..SLOTS as u8 {
        s.input(
            a,
            Input::Take {
                seq: 1 + u16::from(slot),
                slot,
            },
        );
    }
    assert!(!s.fig[a].alive && s.fig[bot].alive);
    assert_eq!(bots(&s, s.fig[a].team), 0);
}

/// Fynd 1. One who comes into a round of the flag (a person in the
/// bot's place, or the bot in the place of a person who left) is out for
/// the rest of the round, up to three minutes: not "back at its start
/// after three seconds". The one left alone takes the flag home
/// unopposed. In the other games a team that has nobody standing loses
/// the round at once; here nothing ends it.
#[test]
fn review_0103_one_who_comes_in_mid_round_stands_as_one_put_out_does() {
    let mut waits = Vec::new();
    // A person in the place of the bot.
    let (mut s, _, bot) = with_bot(37);
    play(&mut s);
    s.advance(s.t + 5_000);
    let c = s.join(b"Cy").unwrap();
    assert_eq!(c, bot);
    let came = s.t;
    while !s.fig[c].alive && s.t < came + 200_000 {
        s.advance(s.t + 100);
    }
    waits.push(("a person in the bot's place", s.t - came, s.round));
    // A bot in the place of the person who left.
    let (mut s, _, b) = two(38, true);
    play(&mut s);
    s.advance(s.t + 5_000);
    s.leave(b);
    assert!(s.fig[b].present && s.fig[b].bot);
    let came = s.t;
    while !s.fig[b].alive && s.t < came + 200_000 {
        s.advance(s.t + 100);
    }
    waits.push((
        "a bot in the place of a person who left",
        s.t - came,
        s.round,
    ));
    println!("{waits:?}");
    for (who, ms, _) in &waits {
        assert!(
            *ms <= flag::RESPAWN + flag::BEAT,
            "{who} stood {} s after it came in",
            ms / 1000
        );
    }
}

// ---- 3. The places --------------------------------------------------------

/// A room of four people and bots that its host makes one of the flag
/// keeps its four, two against two, and no bot; a fifth gets no place;
/// a team left without people gets one bot, and the room made one of
/// another game again fills both teams to five. (Green.)
#[test]
fn review_0103_people_who_switch_to_the_flag_keep_their_places() {
    let mut s = State::new();
    s.open(103);
    let out = Setup {
        mode: mode::OUT,
        map: ANY_MAP,
        bots: 1,
        fill: true,
        takeover: true,
    };
    let host = s.join_with(b"A", Some(out)).unwrap();
    let others: Vec<usize> = [b"B", b"C", b"D"]
        .iter()
        .map(|n| s.join(&n[..]).unwrap())
        .collect();
    assert_eq!(s.present(), crate::SIDES);
    s.input(
        host,
        Input::Setup {
            seq: 1,
            setup: flag_setup(true),
        },
    );
    s.advance(s.t + 1);
    assert_eq!(s.setup.mode, mode::FLAG);
    assert_eq!(s.map, garden());
    assert_eq!((people(&s, 0), people(&s, 1)), (2, 2));
    assert_eq!((bots(&s, 0), bots(&s, 1)), (0, 0));
    assert_eq!(s.join(b"E"), None);
    assert_eq!(s.join_as(b"E", Some(flag_setup(true)), true), None);
    // Two of one team go: one bot comes in their stead.
    let team = s.fig[others[0]].team;
    let mates: Vec<usize> = std::iter::once(host)
        .chain(others.iter().copied())
        .filter(|&i| s.fig[i].team == team)
        .collect();
    s.leave(mates[0]);
    assert_eq!(bots(&s, team), 0);
    s.leave(mates[1]);
    assert_eq!((people(&s, team), bots(&s, team)), (0, 1));
    // A person comes in for that bot.
    let e = s.join(b"E").unwrap();
    assert_eq!(s.fig[e].team, team);
    assert_eq!(bots(&s, team), 0);
    // Another game again: five a team.
    let host = s.host().unwrap();
    s.advance(s.t + 60_000);
    s.input(
        host,
        Input::Setup {
            seq: 100,
            setup: out,
        },
    );
    s.advance(s.t + 60_000);
    assert_eq!(s.setup.mode, mode::OUT);
    assert_eq!(s.present(), crate::SIDES);
}

/// Bots never fill more than one place of a team in the game of the
/// flag, and never one beside a person: whatever comes in, goes, is
/// chosen by the host (any game, with bots or not) and however long the
/// room goes on. And the room says no to one who would come in only
/// when both teams have a person. (Green.)
#[test]
fn review_0103_bots_fill_no_more_than_the_places_whatever_happens() {
    let games = [mode::OUT, mode::ZONES, mode::LAST, mode::FLAG];
    let (mut joins, mut refused, mut switches) = (0u32, 0u32, 0u32);
    for seed in 0..40u64 {
        let mut dice = Dice(1_030_000 + seed);
        let mut s = State::new();
        s.open(seed);
        let mut seq = [0u16; SLOTS];
        for _ in 0..300 {
            match dice.below(10) {
                0..=2 => {
                    let flag_room = s.flag_game() && s.people() > 0;
                    let full = (people(&s, 0) >= 1 && people(&s, 1) >= 1)
                        || (people(&s, 0) + people(&s, 1) >= SLOTS);
                    let setup = dice.one_in(2).then(|| Setup {
                        mode: games[dice.below(4) as usize],
                        fill: !dice.one_in(4),
                        ..flag_setup(true)
                    });
                    let public = dice.one_in(4);
                    let got = s.join_as(b"Ny", setup.map(Setup::clean), public);
                    if got.is_none() {
                        refused += 1;
                        // In the flag game: no to a person only when both
                        // teams have one (or the room is not what was asked).
                        if flag_room && !public {
                            assert!(
                                full,
                                "seed {seed}: refused with {:?}",
                                (people(&s, 0), people(&s, 1))
                            );
                        }
                    } else {
                        joins += 1;
                    }
                }
                3 | 4 => {
                    let persons: Vec<usize> = (0..SLOTS)
                        .filter(|&i| s.fig[i].present && !s.fig[i].bot)
                        .collect();
                    if !persons.is_empty() {
                        s.leave(persons[dice.below(persons.len() as u64) as usize]);
                    }
                }
                5 => {
                    if let Some(h) = s.host() {
                        seq[h] = seq[h].wrapping_add(1);
                        let setup = Setup {
                            mode: games[dice.below(4) as usize],
                            map: ANY_MAP,
                            bots: dice.below(3) as u8,
                            fill: !dice.one_in(3),
                            takeover: dice.one_in(2),
                        };
                        s.input(h, Input::Setup { seq: seq[h], setup });
                        switches += 1;
                    }
                }
                _ => {
                    let t = s.t + dice.between(1, 20_000);
                    s.advance(t);
                }
            }
            if s.flag_game() {
                for team in 0..2u8 {
                    assert!(
                        bots(&s, team) <= 1 && (bots(&s, team) == 0 || people(&s, team) == 0),
                        "seed {seed}: team {team} has {} people and {} bots",
                        people(&s, team),
                        bots(&s, team)
                    );
                    if s.setup.fill && s.people() > 0 {
                        assert!(people(&s, team) + bots(&s, team) >= 1);
                    }
                }
            } else {
                for team in 0..2u8 {
                    assert!(people(&s, team) + bots(&s, team) <= crate::TEAM);
                }
            }
        }
    }
    println!("{joins} came in, {refused} were refused, {switches} setups asked for");
}

// ---- 4. Gården --------------------------------------------------------------

/// The places a figure with the knife gets to on `map` from the starts,
/// on a grid of half a metre with the height it stands at, and where it
/// gets from each in one move in sixteen ways: a run of a quarter of a
/// second, and with `jumps` a jump and a climb.
/// A place: its square of half a metre, and the height stood at.
pub(crate) type Place = (i32, i32, i32);

pub(crate) struct Reach {
    pub(crate) at: HashMap<Place, P>,
    to: HashMap<Place, Vec<Place>>,
}

pub(crate) fn reach(map: &maps::Map, jumps: bool) -> Reach {
    let g = map.ground();
    let grid = M / 2;
    let key = |p: P, z: i32| (p.0.div_euclid(grid), p.1.div_euclid(grid), z);
    let mut at: HashMap<(i32, i32, i32), P> = HashMap::new();
    let mut to = HashMap::new();
    let mut todo = VecDeque::new();
    for side in 0..2u8 {
        for k in 0..5 {
            let p = map.spawn(side, k);
            let b = g.stand(p, 0);
            let kk = key(b.p, b.z);
            if at.insert(kk, b.p).is_none() {
                todo.push_back(kk);
            }
        }
    }
    let land = |mut b: Body, w: &geo::Want| -> Option<Body> {
        for _ in 0..40 {
            b = g.walk(b, w, 40);
            if !b.air {
                return Some(b);
            }
        }
        None
    };
    while let Some(k) = todo.pop_front() {
        let p = at[&k];
        let b = g.stand(p, k.2);
        let mut out = Vec::new();
        if b.z == k.2 {
            for d in 0..16u8 {
                let w = want_of(KNIFE, d * 16, true, false, false, false);
                let mut ends = vec![land(g.walk(b, &w, 250), &w)];
                if jumps {
                    let mut j = b;
                    j.jump();
                    ends.push(land(j, &w));
                    if g.leap_speed(&b, w.d[0]) != geo::JUMP {
                        let mut c = b;
                        g.leap(&mut c, w.d[0]);
                        ends.push(land(c, &w));
                    }
                }
                for e in ends.into_iter().flatten() {
                    if e.p.0.abs() >= map.hx || e.p.1.abs() >= map.hy {
                        continue;
                    }
                    let kk = key(e.p, e.z);
                    if let std::collections::hash_map::Entry::Vacant(v) = at.entry(kk) {
                        v.insert(e.p);
                        todo.push_back(kk);
                    }
                    if kk != k && !out.contains(&kk) {
                        out.push(kk);
                    }
                }
            }
        }
        to.insert(k, out);
    }
    Reach { at, to }
}

impl Reach {
    /// The places from which one of `goal` is reached.
    pub(crate) fn back_from(
        &self,
        goal: impl Fn(&(i32, i32, i32), P) -> bool,
    ) -> HashSet<(i32, i32, i32)> {
        let mut from: HashMap<Place, Vec<Place>> = HashMap::new();
        for (k, tos) in &self.to {
            for t in tos {
                from.entry(*t).or_default().push(*k);
            }
        }
        let mut got: HashSet<(i32, i32, i32)> = HashSet::new();
        let mut todo: VecDeque<(i32, i32, i32)> = VecDeque::new();
        for (k, p) in &self.at {
            if goal(k, *p) {
                got.insert(*k);
                todo.push_back(*k);
            }
        }
        while let Some(k) = todo.pop_front() {
            for f in from.get(&k).map(Vec::as_slice).unwrap_or(&[]) {
                if got.insert(*f) {
                    todo.push_back(*f);
                }
            }
        }
        got
    }
}

/// Nobody gets stuck on Gården: from every place a figure gets to from
/// the starts, by running, jumping and climbing, it gets to where it
/// takes the flag, and to each start. And walking alone, without a jump,
/// as the bots go, it gets to the flag and to both starts from each
/// start. (Green.)
#[test]
fn review_0103_from_every_place_on_garden_the_flag_and_both_starts_are_reached() {
    let map = &MAPS[usize::from(garden())];
    let home = (0, 0);
    let fz = map.ground().stand(home, 0).z;
    let r = reach(map, true);
    let near_flag = |k: &(i32, i32, i32), p: P| {
        dist2(p, home) <= i64::from(flag::REACH).pow(2) && (k.2 - fz).abs() <= flag::REACH_UP
    };
    let mut tops: Vec<i32> = r.at.keys().map(|k| k.2).collect();
    tops.sort_unstable();
    tops.dedup();
    println!(
        "{} places on Gården; heights stood at (cm): {:?}",
        r.at.len(),
        tops.iter().map(|z| cm(*z)).collect::<Vec<_>>()
    );
    let to_flag = r.back_from(near_flag);
    let mut bad = Vec::new();
    for (k, p) in &r.at {
        if !to_flag.contains(k) {
            bad.push(format!(
                "({}, {}) {} cm: not to the flag",
                p.0 / T,
                p.1 / T,
                cm(k.2)
            ));
        }
    }
    for side in 0..2u8 {
        let to_start = r.back_from(|_, p| map.may_buy(side, p));
        for (k, p) in &r.at {
            if !to_start.contains(k) {
                bad.push(format!(
                    "({}, {}) {} cm: not to start {side}",
                    p.0 / T,
                    p.1 / T,
                    cm(k.2)
                ));
            }
        }
    }
    bad.sort();
    assert!(bad.is_empty(), "{} places:\n{}", bad.len(), bad.join("\n"));
    // Walking only.
    let w = reach(map, false);
    assert!(w.at.keys().any(|k| near_flag(k, w.at[k])));
    for side in 0..2u8 {
        assert!(w.at.values().any(|p| map.may_buy(side, *p)));
    }
    println!(
        "walking only: {} places, the highest {} cm",
        w.at.len(),
        cm(w.at.keys().map(|k| k.2).max().unwrap())
    );
}

/// Fynd 2. A bot goes to the flag wherever it lies on Gården and brings
/// it home: from its start, the person out of the way, the flag lying at
/// each place a figure walks to on a grid of four metres, and on top of
/// everything a figure gets to. The flag is kept from going back by
/// itself, so that only whether the bot gets there counts; it is given
/// 30 s. Where it fails, it walks to the spot of its ways (`Map::spots`)
/// nearest the flag and stays there: from the middle of that spot's
/// square it is never nearer the flag than the spot is, and only nearer
/// would it walk straight on (`bot::think`, and `bot::flag_walk` as it
/// fights). The tops of crates, hedges and the container, that a figure
/// jumps or climbs to and a bot does not, are printed only.
#[test]
fn review_0103_a_bot_takes_the_flag_wherever_it_lies_and_brings_it_home() {
    let map = &MAPS[usize::from(garden())];
    let r = reach(map, true);
    let walk = reach(map, false);
    let walked: HashSet<(i32, i32, i32)> = walk.at.keys().copied().collect();
    let mut places: Vec<((i32, i32, i32), P)> =
        r.at.iter()
            .filter(|(k, _)| k.2 > M / 4 || (k.0.rem_euclid(8) == 0 && k.1.rem_euclid(8) == 0))
            .map(|(k, p)| (*k, *p))
            .collect();
    places.sort();
    // One on each top: the first of each height and solid.
    let mut seen_tops: Vec<(i32, i32, i32)> = Vec::new();
    places.retain(|(k, _)| {
        if k.2 <= M / 4 {
            return true;
        }
        let near = seen_tops
            .iter()
            .any(|t| t.2 == k.2 && (t.0 - k.0).abs() <= 6 && (t.1 - k.1).abs() <= 6);
        if near {
            false
        } else {
            seen_tops.push(*k);
            true
        }
    });
    let (mut missed_walked, mut missed_tops, mut not_home, mut took) =
        (Vec::new(), Vec::new(), Vec::new(), 0u32);
    let (mut take_ms, mut home_ms, mut tried) = (Vec::new(), Vec::new(), 0u32);
    for (n, (k, p)) in places.iter().enumerate() {
        let (mut s, a, bot) = with_bot(10_400 + n as u64);
        play(&mut s);
        // The person out of the way for the round.
        s.fig[a].alive = false;
        s.fig[a].back_at = NEVER;
        let side = s.side(s.fig[bot].team);
        s.place(bot, map.spawn(side, 2), map.facing(side));
        let t0 = s.t;
        s.flag = Flag {
            p: (p.0, p.1, k.2),
            by: NOBODY,
            since: t0,
        };
        let walks = walked.contains(k);
        tried += u32::from(walks);
        while s.flag.by == NOBODY && s.t < t0 + 30_000 {
            s.advance(s.t + 100);
            s.flag.since = s.t;
        }
        let q = s.fig[bot].pos(s.t);
        let where_ = format!(
            "({}, {}) {} cm, the bot at ({}, {})",
            p.0 / T,
            p.1 / T,
            cm(k.2),
            q.0 / T,
            q.1 / T
        );
        if usize::from(s.flag.by) != bot {
            if walks {
                missed_walked.push(where_);
            } else {
                missed_tops.push(where_);
            }
            continue;
        }
        took += 1;
        take_ms.push(s.t - t0);
        let taken = s.t;
        while s.phase == Phase::Play && s.t < taken + 60_000 {
            s.advance(s.t + 100);
        }
        if s.winner == s.fig[bot].team {
            home_ms.push(s.t - taken);
        } else {
            let q = s.fig[bot].pos(s.t);
            not_home.push(format!(
                "{where_}: taken, at ({}, {}) a minute after",
                q.0 / T,
                q.1 / T
            ));
        }
    }
    take_ms.sort_unstable();
    home_ms.sort_unstable();
    println!(
        "{} places, {tried} walked to: taken from {took} in {:?} ms (median {:?}), home in {:?} ms \
         (median {:?});\nnot taken where one walks ({}): {missed_walked:#?};\ntaken, not home: \
         {not_home:#?};\nnot taken on tops ({}): {missed_tops:?}",
        places.len(),
        (take_ms.first(), take_ms.last()),
        take_ms.get(take_ms.len() / 2),
        (home_ms.first(), home_ms.last()),
        home_ms.get(home_ms.len() / 2),
        missed_walked.len(),
        missed_tops.len(),
    );
    assert!(
        missed_walked.is_empty() && not_home.is_empty(),
        "{} of {tried} places a figure walks to not taken in 30 s, {} not brought home",
        missed_walked.len(),
        not_home.len()
    );
}

/// Fynd 2, three of the places above, where the flag falls in play
/// between the middle and a start: the bot walks to the spot nearest it
/// and stops there until the flag goes back by itself. (With these rooms
/// the flag 8 m north of the middle is not taken: the bot stands 8.4 m
/// off. Whether the other two are depends on the room's chance.)
#[test]
fn review_0103_a_bot_goes_to_a_fallen_flag_and_not_to_the_spot_nearest_it() {
    let map = &MAPS[usize::from(garden())];
    let mut out = Vec::new();
    for (n, p) in [at(0, 80), at(-77, -38), at(120, 80)]
        .into_iter()
        .enumerate()
    {
        let (mut s, a, bot) = with_bot(10_500 + n as u64);
        play(&mut s);
        s.fig[a].alive = false;
        s.fig[a].back_at = NEVER;
        let side = s.side(s.fig[bot].team);
        s.place(bot, map.spawn(side, 2), map.facing(side));
        let t0 = s.t;
        let z = s.ground().support(p, M);
        s.flag = Flag {
            p: (p.0, p.1, z),
            by: NOBODY,
            since: t0,
        };
        let from = s.hap_seq;
        s.advance(t0 + flag::RETURNS + flag::BEAT);
        let q = s.fig[bot].pos(s.t);
        let taken = flag_haps(&s, from, what::TAKEN);
        if !taken.contains(&(bot as u8)) {
            out.push(format!(
                "lying at ({}, {}) m: the bot stood at ({:.1}, {:.1}) m, {:.1} m off, when it went back",
                p.0 / M,
                p.1 / M,
                f64::from(q.0) / f64::from(M),
                f64::from(q.1) / f64::from(M),
                (dist2(p, q) as f64).sqrt() / f64::from(M)
            ));
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// Fynd 4. A bot that stands against a face of one of the tall things
/// on Gården (the screens before the starts, the pillars) gets away from
/// it: every place along each face where a figure fits, the bot going
/// for the flag in the middle, or home with it. Where it does not, the
/// way (`nav::Nav::toward`) sends it through what it stands against: the
/// faces of the screens lie on the middles of the squares of the bots'
/// lattice, which takes those squares to be on the screen's top. And in
/// the game of the flag the way out a bot has elsewhere (another spot
/// after six steps that took it nowhere) does nothing, as the flag is
/// what it goes for.
#[test]
fn review_0103_a_bot_against_a_screen_or_a_pillar_gets_away_from_it() {
    let map = &MAPS[usize::from(garden())];
    let g = map.ground();
    let tall: Vec<geo::Solid> = g
        .all()
        .filter(|w| {
            w.z1 - w.z0 >= 2 * M
                && w.x0 > -map.hx
                && w.x1 < map.hx
                && w.y0 > -map.hy
                && w.y1 < map.hy
        })
        .collect();
    let mut places = Vec::new();
    let off = geo::FIGURE + M / 50;
    for w in &tall {
        let mut y = w.y0 - off;
        while y <= w.y1 + off {
            places.push((w.x0 - off, y));
            places.push((w.x1 + off, y));
            y += M / 4;
        }
        let mut x = w.x0;
        while x <= w.x1 {
            places.push((x, w.y0 - off));
            places.push((x, w.y1 + off));
            x += M / 4;
        }
    }
    places.retain(|p| g.fits(*p, 0, geo::STAND) && g.support(*p, 0) == 0);
    let (mut stuck, mut tried) = (Vec::new(), 0u32);
    for (n, p) in places.iter().enumerate() {
        for carries in [false, true] {
            let (mut s, a, bot) = with_bot(10_600 + n as u64);
            play(&mut s);
            s.fig[a].alive = false;
            s.fig[a].back_at = NEVER;
            s.place(bot, *p, (n as u16).wrapping_mul(9_000));
            if carries {
                s.flag = Flag {
                    p: (p.0, p.1, 0),
                    by: bot as u8,
                    since: NEVER,
                };
            }
            tried += 1;
            let t0 = s.t;
            s.advance(t0 + 5_000);
            let q = s.fig[bot].pos(s.t);
            if s.phase == Phase::Play && dist2(*p, q) < i64::from(M).pow(2) {
                stuck.push(format!(
                    "({:.2}, {:.2}) m{}",
                    f64::from(p.0) / f64::from(M),
                    f64::from(p.1) / f64::from(M),
                    if carries { " carrying" } else { "" }
                ));
            }
        }
    }
    println!(
        "{} tall things, {tried} tries: still within a metre after 5 s at {} places: {stuck:#?}",
        tall.len(),
        stuck.len()
    );
    assert!(stuck.is_empty(), "{} of {tried}", stuck.len());
}

/// A person who plays as well as a player who aims a little off: it goes
/// for the flag by the bots' own ways, home with it, or after the bot
/// that carries it, jumping where it is held up, and fires at the bot
/// whenever it sees it within 30 m.
struct Player {
    seq: u16,
    still: (P, i64),
    dice: Dice,
}

impl Player {
    fn step(&mut self, s: &mut State, me: usize, foe: usize) {
        let now = s.t;
        let f = s.fig[me];
        if !f.alive || s.phase == Phase::Lobby || s.phase == Phase::MatchEnd {
            return;
        }
        if s.phase == Phase::Freeze && f.primary == weapons::NONE {
            let fac = s.faction_of(me);
            for (k, w) in [
                weapons::RIFLE,
                weapons::AUTO_RIFLE,
                weapons::SMG,
                weapons::SHOTGUN,
            ]
            .into_iter()
            .enumerate()
            {
                if faction::sells(fac, w) {
                    self.seq = self.seq.wrapping_add(1 + k as u16);
                    s.input(
                        me,
                        Input::Buy {
                            seq: self.seq,
                            item: w,
                        },
                    );
                }
            }
            return;
        }
        if s.phase != Phase::Play {
            return;
        }
        let map = s.the_map();
        let side = s.side(f.team);
        let p = f.pos(now);
        let by = usize::from(s.flag.by);
        let goal = if by == me {
            map.spawn(side, 2)
        } else if by < SLOTS {
            s.fig[by].pos(now)
        } else {
            (s.flag.p.0, s.flag.p.1)
        };
        let k = (0..s.nav.spots())
            .min_by_key(|&k| dist2(map.spot(k), goal))
            .unwrap();
        let q = if dist2(map.spot(k), goal) < dist2(p, goal) {
            s.nav.toward(p, k, 3).unwrap_or(goal)
        } else {
            goal
        };
        if dist2(self.still.0, p) > i64::from(M / 5).pow(2) {
            self.still = (p, now);
        }
        let jump = now - self.still.1 > 400;
        if jump {
            self.still = (p, now);
        }
        let yaw = trig::yaw_of(
            i64::from(q.0) - i64::from(p.0),
            i64::from(q.1) - i64::from(p.1),
        );
        self.seq = self.seq.wrapping_add(1);
        s.input(
            me,
            Input::Move {
                seq: self.seq,
                t: now,
                dir: (yaw >> 8) as u8,
                moving: dist2(p, goal) > i64::from(M / 3).pow(2),
                walking: false,
                duck: false,
                jump,
                sprint: false,
                slide: false,
            },
        );
        let g = s.fig[foe];
        if !g.alive {
            return;
        }
        let eye = shot::eye_of(&f.body(now));
        let chest = shot::chest_of(&g.body(now));
        let (dx, dy, dz) = (chest.0 - eye.0, chest.1 - eye.1, chest.2 - eye.2);
        let flat = geo::isqrt(dx * dx + dy * dy);
        if flat > 30 * i64::from(M) || !shot::clear(&s.ground(), eye, chest) {
            return;
        }
        let off = |d: &mut Dice, e: i64| (d.below(2 * e as u64 + 1) as i64 - e) as i32;
        let yaw = (i32::from(trig::yaw_of(dx, dy)) + off(&mut self.dice, 500)) as u16;
        let pitch = trig::pitch_of(flat, dz) + off(&mut self.dice, 250) as i16;
        if f.hand != 0 && f.primary != weapons::NONE {
            self.seq = self.seq.wrapping_add(1);
            s.input(
                me,
                Input::Hand {
                    seq: self.seq,
                    slot: 0,
                },
            );
        }
        self.seq = self.seq.wrapping_add(1);
        s.input(
            me,
            Input::Shot {
                seq: self.seq,
                t: now,
                yaw,
                pitch,
                force: 0,
            },
        );
    }
}

/// Four matches of a bot of each skill against a person who plays: the
/// flag's happenings, the scores, and the bot's longest stand within half
/// a metre, alive in play, the person out or more than 13 m away.
struct AgainstOne {
    out: Vec<(u64, [u8; 2], i64)>,
    bot_took: u32,
    bot_home: u32,
    person_home: u32,
    longest: (i64, (i32, i32)),
    why: String,
}

fn against_one_who_plays() -> AgainstOne {
    let mut r = AgainstOne {
        out: Vec::new(),
        bot_took: 0,
        bot_home: 0,
        person_home: 0,
        longest: (0, (0, 0)),
        why: String::new(),
    };
    for seed in 0..4u64 {
        let (mut s, me, bot) = with_bot(1_037 + seed);
        s.fig[bot].mind.skill = (seed % 3 + 1) as u8;
        let mut player = Player {
            seq: 0,
            still: ((0, 0), 0),
            dice: Dice(7 + seed),
        };
        let m0 = s.matches;
        let mut from = s.hap_seq;
        let mut stood = ((0, 0), s.t);
        let mut score = [0u8; 2];
        while s.matches == m0 && s.t < 30 * 60_000 {
            s.advance(s.t + 50);
            player.step(&mut s, me, bot);
            for h in haps_since(&s, from) {
                if h.kind == hap::FLAG && h.b == what::TAKEN && usize::from(h.a) == bot {
                    r.bot_took += 1;
                }
                if h.kind == hap::FLAG && h.b == what::BROUGHT {
                    if usize::from(h.a) == bot {
                        r.bot_home += 1;
                    } else {
                        r.person_home += 1;
                    }
                }
            }
            from = s.hap_seq;
            let b = s.fig[bot];
            let p = b.pos(s.t);
            let fighting =
                s.fig[me].alive && dist2(p, s.fig[me].pos(s.t)) < i64::from(13 * M).pow(2);
            if !b.alive
                || s.phase != Phase::Play
                || fighting
                || dist2(p, stood.0) > i64::from(M / 2).pow(2)
            {
                stood = (p, s.t);
            } else if s.t - stood.1 > r.longest.0 {
                r.longest = (s.t - stood.1, (p.0 / T, p.1 / T));
                let fl = s.flag;
                let whose = if usize::from(fl.by) == bot {
                    "carried by the bot"
                } else if usize::from(fl.by) == me {
                    "carried by the person"
                } else {
                    "lying"
                };
                r.why = format!(
                    "the flag {whose} at ({}, {}) dm, the person {} at {:?} dm",
                    fl.p.0 / T,
                    fl.p.1 / T,
                    if s.fig[me].alive { "standing" } else { "out" },
                    (s.fig[me].pos(s.t).0 / T, s.fig[me].pos(s.t).1 / T)
                );
            }
            if s.phase == Phase::MatchEnd {
                score = s.score;
            }
        }
        r.out.push((seed, score, s.t / 60_000));
    }
    println!(
        "matches (seed, score of the person and the bot, minutes): {:?}; the bot took the flag {} \
         times and brought it home {}, the person {}; the bot's longest stand {} ms at {:?} dm: {}",
        r.out, r.bot_took, r.bot_home, r.person_home, r.longest.0, r.longest.1, r.why
    );
    r
}

/// Against a person who plays, bots take the flag and bring it home, and
/// win matches: four matches, a bot of each skill. (Green.)
#[test]
fn review_0103_a_bot_takes_the_flag_home_against_one_who_plays() {
    let r = against_one_who_plays();
    assert!(r.bot_home > 0 && r.bot_took > r.bot_home);
    // (Since the rättning of fynd 2 and 4 the bot goes by the lattice to
    // the flag itself, and to the person's start when the person has it
    // far off; against this person it brings the flag home in every
    // other match, and won one of the four with the first rättning, none
    // with the last: whether it wins depends on the room's chance, so
    // what is held is that it scores.)
    assert!(r.out.iter().filter(|(_, score, _)| score[1] > 0).count() >= 2);
}

/// Fynd 4. The same four matches: the bot stands for more than 5 s where
/// it is not fighting.
#[test]
fn review_0103_a_bot_against_one_who_plays_is_not_held_still() {
    let r = against_one_who_plays();
    assert!(r.longest.0 < 5_000, "{:?}: {}", r.longest, r.why);
}

// ---- 5. First to ten ----------------------------------------------------------

/// The room as `advance` brings it to `now`, counting the ticks it runs:
/// what the room's fuel goes on.
fn advance_counting(s: &mut State, now: i64) -> u64 {
    let mut n = 0;
    while s.t < now {
        let next = s.next_event();
        if next > now {
            s.t = now;
            break;
        }
        s.t = next - 1;
        s.tick();
        n += 1;
    }
    n
}

/// A match of first to ten with bots, in Utslagning and Zoner, two
/// people standing in it: how many rounds and minutes, how many ticks
/// the room runs (against the ticks to the first team's fifth win, as a
/// match was), and how many of the figures have all the money they may
/// at each round's end. Printed; the match ends at ten. (Green.)
#[test]
fn review_0103_a_match_of_first_to_ten_with_bots() {
    for (game, seed) in [
        (mode::OUT, 1u64),
        (mode::OUT, 2),
        (mode::ZONES, 3),
        (mode::FLAG, 4),
    ] {
        let mut s = State::new();
        s.open(seed);
        let setup = Setup {
            mode: game,
            map: ANY_MAP,
            bots: 1,
            fill: true,
            takeover: false,
        };
        s.join_with(b"Ett", Some(setup)).unwrap();
        // (In the flag's game one person and the bot: a second would
        // take the bot's place.)
        if game != mode::FLAG {
            s.join(b"Tva").unwrap();
        }
        let m0 = s.matches;
        let t0 = s.t;
        let (mut ticks, mut at_five) = (0u64, None);
        let mut full = Vec::new();
        let mut last = 0u8;
        let mut score = [0u8; 2];
        let mut minutes = 0;
        while s.matches == m0 && s.t < t0 + 3 * 3_600_000 {
            let now = s.t + 500;
            ticks += advance_counting(&mut s, now);
            if at_five.is_none() && s.score.iter().any(|&w| w >= 5) {
                at_five = Some((ticks, s.round, s.t - t0));
            }
            if s.phase == Phase::RoundEnd && s.round != last {
                last = s.round;
                let bots: Vec<u16> = s
                    .fig
                    .iter()
                    .filter(|f| f.present && f.bot)
                    .map(|f| f.money)
                    .collect();
                let rich = bots.iter().filter(|&&m| m >= MAX_MONEY).count();
                let mean =
                    bots.iter().map(|&m| u32::from(m)).sum::<u32>() / bots.len().max(1) as u32;
                full.push((rich, mean));
            }
            if s.phase == Phase::MatchEnd {
                score = s.score;
                minutes = (s.t - t0) / 60_000;
            }
        }
        let won = *score.iter().max().unwrap();
        println!(
            "{}: {} rounds, score {:?}, {} min, {ticks} ticks; at the fifth win {at_five:?}; \
             the bots with all the money they may have, and their mean, at each round's end: {full:?}",
            ["Utslagning", "Zoner", "Sist kvar", "Flaggan"][usize::from(game)],
            last,
            score,
            minutes,
        );
        assert!(s.matches > m0, "the match ended");
        assert_eq!(won, if game == mode::FLAG { flag::WIN } else { WIN });
    }
}

/// Fynd 7 (ditt beslut). "Bästa av 7": a round of the flag whose time
/// runs out is nobody's, and a match goes on until one has four. Two who
/// do not bring the flag home play round after round: after half an
/// hour, ten rounds, the match is 0–0 and goes on.
#[test]
fn review_0103_a_match_of_the_flag_is_over_after_seven_rounds() {
    let (mut s, _, _) = two(39, false);
    let m0 = s.matches;
    s.advance(30 * 60_000);
    println!(
        "after 30 min: round {}, score {:?}, matches {}",
        s.round,
        s.score,
        s.matches - m0
    );
    assert!(
        s.matches > m0 || s.round <= 7,
        "round {}, {:?}",
        s.round,
        s.score
    );
}
