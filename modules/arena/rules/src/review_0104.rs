//! Granskning 0104 (Arena 27, grenen c4): explosive, and barricades that
//! hold, tried by someone who did not write them. A test marked
//! `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0104-sprangdeg.md`; the others hold on it.

use crate::geo::{M, P};
use crate::maps::{look, MAPS};
use crate::nade::{self, Nade, C4, C4_BREAKS, C4_REACH};
use crate::weapons::{self, gear, C4_HAND};
use crate::{
    box_apart, hap, mix, mode, shot, Hap, Input, Phase, Setup, State, BARRICADE_SHOT, FREEZE,
    NOBODY, SLOTS,
};

const NEVER: i64 = i64::MAX;
const T: i32 = M / 10;
/// The quay of Kanalen by the north bridge, 2.5 m up (as `tests27`).
const QUAY: i32 = 50 * M / 20;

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

fn map_named(name: &str) -> u8 {
    MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

fn setup(game: u8, fill: bool, takeover: bool) -> Setup {
    let map = match game {
        mode::OUT => "Kanalen",
        mode::ZONES => "Varvet",
        mode::LAST => "Staden",
        _ => "Gården",
    };
    Setup {
        mode: game,
        map: map_named(map),
        bots: 1,
        fill,
        takeover,
    }
}

/// A room of `game` with `people` people and no bots, in the time to buy.
fn room_of(game: u8, people: usize, seed: u64) -> State {
    let mut s = State::new();
    s.open(seed);
    s.join_with(b"P0", Some(setup(game, false, false))).unwrap();
    for k in 1..people {
        s.join(format!("P{k}").as_bytes()).unwrap();
    }
    s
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

/// The barricades of the map: their numbers among what breaks, and their
/// places among the solids.
fn barricades(s: &State) -> Vec<(usize, usize)> {
    let map = s.the_map();
    map.break_ids()
        .filter(|&(_, k)| map.solids[k].look == look::BARRICADE)
        .collect()
}

/// Every barricade of the map built (the first team's half `x < 0`):
/// those of `half`, or all with `None`.
fn build_all(s: &mut State, half: Option<u8>) {
    for (b, k) in barricades(s) {
        let w = s.the_map().solids[k];
        if half.is_none_or(|h| u8::from(w.x0 + w.x1 > 0) == h) {
            s.gone &= !(1 << b);
        }
    }
}

/// Explosive set by figure `by` at `p` on what is under it, going off
/// at `fuse`, as `examples/moment.rs` sets it.
fn set_at(s: &mut State, by: usize, p: P, z: i32, fuse: i64) {
    let on = s.ground().stand(p, z);
    let k = s.nades.iter().position(|n| n.kind == nade::FREE).unwrap();
    s.nades[k] = Nade {
        kind: C4,
        by: by as u8,
        team: s.fig[by].team,
        id: s.nade_seq,
        p: (on.p.0, on.p.1, on.z),
        v: (0, 0, 0),
        step_at: NEVER,
        fuse,
    };
    s.nade_seq = s.nade_seq.wrapping_add(1);
}

fn seq(s: &State, i: usize) -> u16 {
    s.fig[i].ack.wrapping_add(1)
}

fn pull(s: &mut State, i: usize, yaw: u16, pitch: i16, force: u8) {
    let (t, q) = (s.t, seq(s, i));
    s.input(
        i,
        Input::Shot {
            seq: q,
            t,
            yaw,
            pitch,
            force,
        },
    );
}

fn hand(s: &mut State, i: usize, slot: u8) {
    let q = seq(s, i);
    s.input(i, Input::Hand { seq: q, slot });
}

fn buy(s: &mut State, i: usize, item: u8) {
    let q = seq(s, i);
    s.input(i, Input::Buy { seq: q, item });
}

fn cm(v: i64) -> i64 {
    v * 100 / i64::from(M)
}

// ---- 1. The engine without ticks -----------------------------------------

/// What a player's page could send with explosive about: buys of it and
/// of weapons, its hand and the others, pulls of the trigger, moves.
fn anything(dice: &mut Dice, s: &State, i: usize) -> Input {
    let now = s.t;
    let seq = seq(s, i);
    match dice.below(16) {
        0..=6 => Input::Move {
            seq,
            t: now - dice.between(-30, 500),
            dir: dice.below(256) as u8,
            moving: !dice.one_in(4),
            walking: dice.one_in(9),
            duck: dice.one_in(6),
            jump: dice.one_in(5),
            sprint: !dice.one_in(3),
            slide: dice.one_in(8),
        },
        7 | 8 => Input::Hand {
            seq,
            slot: [0, 1, 2, C4_HAND, C4_HAND, nade::SLOT][dice.below(6) as usize],
        },
        9 | 10 => Input::Buy {
            seq,
            item: [gear::C4, gear::C4, weapons::RIFLE, gear::VEST_HELMET][dice.below(4) as usize],
        },
        11 => Input::Take {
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

/// The engine and the definition agree with explosive in play: eighteen
/// rooms of Utslagning, Zoner and Flaggan, four minutes each, every
/// barricade built at each round's play and half the bots given
/// explosive. The people buy it, take it and set it where they like;
/// now and then two set it at the same moment, one who set it is put
/// out or leaves before it goes off, a team is put out while it lies, and
/// explosive is set to go off right as a round ends or the next begins.
/// The moments are taken at its going off as often as between. Through
/// `advance` and a `tick` a millisecond the room is the same, field for
/// field. (Green.)
#[test]
fn review_0104_the_engine_and_the_definition_agree_with_explosive() {
    let (mut set, mut bangs, mut twin, mut after_out, mut after_leave) = (0u32, 0u32, 0, 0, 0);
    let (mut at_end, mut at_start, mut in_round_end, mut broke) = (0u32, 0u32, 0u32, 0u32);
    for seed in 0..18u64 {
        let game = [mode::OUT, mode::ZONES, mode::FLAG][(seed % 3) as usize];
        let mut dice = Dice(10_400 + seed);
        let mut fast = State::new();
        fast.open(10_400 + seed);
        fast.join_with(b"Ett", Some(setup(game, true, seed % 2 == 0)))
            .unwrap();
        fast.join(b"Tva").unwrap();
        let mut slow = fast.clone();
        let mut last = fast.hap_seq;
        let mut now = fast.t;
        let mut round = fast.round;
        let end = now + 240_000;
        // Explosive lying, by its id: who set it, whether the setter was
        // put out or left since.
        let mut lying: Vec<(u16, u8, bool, bool)> = Vec::new();
        while now < end {
            now += dice.between(1, 150);
            // Right at explosive going off, or at the end of a phase.
            if dice.one_in(3) {
                let fuse = fast
                    .nades
                    .iter()
                    .filter(|n| n.kind == C4)
                    .map(|n| n.fuse)
                    .min()
                    .unwrap_or(NEVER);
                let beat = fuse.min(fast.phase_end);
                if beat != NEVER && beat > fast.t && beat <= now + 2_000 {
                    now = (beat - 1 + dice.below(3) as i64).max(fast.t + 1);
                }
            }
            fast.advance(now);
            slow.advance_by_ticks(now);
            assert_eq!(fast, slow, "seed {seed} at {now}");
            let mut bang_at: Vec<i64> = Vec::new();
            for h in haps_since(&fast, last) {
                if h.kind == hap::THROW && h.b == C4 {
                    set += 1;
                }
                if h.kind == hap::BANG && h.b == C4 {
                    bangs += 1;
                    if bang_at.contains(&h.t) {
                        twin += 1;
                    }
                    bang_at.push(h.t);
                    in_round_end += u32::from(fast.phase == Phase::RoundEnd);
                }
                if h.kind == hap::BROKE && h.c == look::BARRICADE && !bang_at.is_empty() {
                    broke += 1;
                }
            }
            last = fast.hap_seq;
            // What lies and what went off.
            let ids: Vec<u16> = fast
                .nades
                .iter()
                .filter(|n| n.kind == C4)
                .map(|n| n.id)
                .collect();
            for l in lying.iter().filter(|l| !ids.contains(&l.0)) {
                after_out += u32::from(l.2);
                after_leave += u32::from(l.3);
            }
            lying.retain(|l| ids.contains(&l.0));
            for n in fast.nades.iter().filter(|n| n.kind == C4) {
                if !lying.iter().any(|l| l.0 == n.id) {
                    lying.push((n.id, n.by, false, false));
                }
            }
            // A new round: every barricade built when it is played, and
            // half the bots with explosive.
            if fast.round != round && fast.phase == Phase::Play {
                round = fast.round;
                for s in [&mut fast, &mut slow] {
                    build_all(s, None);
                    for i in 0..SLOTS {
                        if s.fig[i].present && s.fig[i].bot && i % 2 == 0 {
                            s.fig[i].c4 = 1;
                        }
                    }
                }
            }
            let persons: Vec<usize> = (0..SLOTS)
                .filter(|&i| fast.fig[i].present && !fast.fig[i].bot)
                .collect();
            for &i in &persons {
                if dice.one_in(3) {
                    continue;
                }
                if dice.one_in(6) {
                    for s in [&mut fast, &mut slow] {
                        s.fig[i].money = 16_000;
                    }
                }
                let input = anything(&mut dice, &fast, i);
                fast.input(i, input);
                slow.input(i, input);
            }
            let playing = fast.may_fight();
            let standing: Vec<usize> = (0..SLOTS)
                .filter(|&i| fast.fig[i].present && fast.fig[i].alive)
                .collect();
            let alive_persons: Vec<usize> = persons
                .iter()
                .copied()
                .filter(|&i| fast.fig[i].alive)
                .collect();
            // Two set explosive at the same moment, near each other.
            if playing && alive_persons.len() >= 2 && dice.one_in(60) {
                let (a, b) = (alive_persons[0], alive_persons[1]);
                let p = fast.fig[a].pos(fast.t);
                let z = fast.fig[a].body(fast.t).z;
                let yaw = dice.below(65_536) as u16;
                for s in [&mut fast, &mut slow] {
                    s.place_on(b, (p.0 + M, p.1), z + M / 2, yaw);
                    for i in [a, b] {
                        s.fig[i].c4 = 1;
                        s.fig[i].hand = C4_HAND;
                        s.fig[i].ready = s.t;
                    }
                }
                for i in [a, b] {
                    let q = seq(&fast, i);
                    let input = Input::Shot {
                        seq: q,
                        t: fast.t,
                        yaw,
                        pitch: 0,
                        force: 0,
                    };
                    fast.input(i, input);
                    slow.input(i, input);
                }
            }
            // Explosive set to go off right at the end of the round, or
            // right as the next begins.
            if playing && !standing.is_empty() && dice.one_in(90) {
                let by = standing[dice.below(standing.len() as u64) as usize];
                let p = fast.fig[by].pos(fast.t);
                let z = fast.fig[by].body(fast.t).z;
                let fuse = fast.phase_end + dice.between(-1, 1);
                if fuse > fast.t {
                    if fast.phase == Phase::RoundEnd {
                        at_start += 1;
                    } else {
                        at_end += 1;
                    }
                    for s in [&mut fast, &mut slow] {
                        set_at(s, by, (p.0 + M / 2, p.1), z + M / 2, fuse);
                    }
                }
            }
            // One who set explosive put out while it lies, or a whole
            // team put out.
            if playing && !lying.is_empty() && standing.len() >= 2 && dice.one_in(15) {
                let l = lying[dice.below(lying.len() as u64) as usize];
                let j = usize::from(l.1);
                if j < SLOTS && fast.fig[j].alive {
                    let k = standing.iter().copied().find(|&k| k != j).unwrap();
                    for s in [&mut fast, &mut slow] {
                        s.put_out(j, k, weapons::PISTOL, 0);
                    }
                    for m in lying.iter_mut().filter(|m| m.1 == l.1) {
                        m.2 = true;
                    }
                }
                if dice.one_in(4) && game != mode::FLAG {
                    let team = dice.below(2) as u8;
                    let by = standing.iter().copied().find(|&k| fast.fig[k].team != team);
                    let theirs: Vec<usize> = standing
                        .iter()
                        .copied()
                        .filter(|&j| fast.fig[j].team == team)
                        .collect();
                    for j in theirs {
                        if let Some(by) = by {
                            if fast.fig[j].alive {
                                for s in [&mut fast, &mut slow] {
                                    s.put_out(j, by, weapons::PISTOL, 0);
                                }
                            }
                        }
                    }
                }
            }
            // A person who set explosive leaves, and one comes.
            if !lying.is_empty() && dice.one_in(40) {
                if let Some(&i) = persons
                    .iter()
                    .find(|&&i| lying.iter().any(|l| usize::from(l.1) == i))
                {
                    for s in [&mut fast, &mut slow] {
                        s.leave(i);
                    }
                    for m in lying.iter_mut().filter(|m| usize::from(m.1) == i) {
                        m.3 = true;
                    }
                }
            }
            if persons.len() < 2 && dice.one_in(30) {
                let a = fast.join(b"Ny");
                let b = slow.join(b"Ny");
                assert_eq!(a, b);
            }
        }
    }
    println!(
        "explosive set {set}, went off {bangs} ({in_round_end} as a round had ended), two at \
         once {twin}; after its setter was put out {after_out}, left {after_leave}; set to go \
         off at a round's end {at_end}, at the next's beginning {at_start}; barricades broken \
         {broke}"
    );
    assert!(set >= 50 && bangs >= 50, "{set} {bangs}");
    assert!(twin >= 3 && after_out >= 5 && after_leave >= 2);
    assert!(at_end >= 3 && at_start >= 3 && in_round_end >= 3);
}

// ---- 2. Explosive in the four games ---------------------------------------

/// Explosive in each of the four games: bought for 1 500 in Utslagning,
/// Zoner and Flaggan, one at a time, and not at all where everyone is on
/// their own; taken in hand and set only while a round is played; kept
/// to the next round by one who stands; and one put out does not let it
/// fall (as grenades are not let fall) and has none in the next round,
/// nor, in the flag game, when it comes back at its start. (Green.)
#[test]
fn review_0104_explosive_in_each_of_the_four_games() {
    // (Not in the flag game since fynd 8 was set right: nothing breaks on
    // Gården, and the shop sells none there.)
    let s = room_of(mode::FLAG, 2, 41);
    let a = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
    assert_eq!(s.price(a, gear::C4), None);
    for game in [mode::OUT, mode::ZONES] {
        let mut s = room_of(game, 2, 41);
        let people: Vec<usize> = (0..SLOTS).filter(|&i| s.fig[i].present).collect();
        let (a, b) = (people[0], people[1]);
        assert_ne!(s.fig[a].team, s.fig[b].team, "game {game}");
        for i in [a, b] {
            s.fig[i].money = 16_000;
            assert_eq!(s.price(i, gear::C4), Some(1_500), "game {game}");
            buy(&mut s, i, gear::C4);
            assert_eq!((s.fig[i].c4, s.fig[i].money), (1, 14_500), "game {game}");
            assert_eq!(s.price(i, gear::C4), None, "one at a time");
            buy(&mut s, i, gear::C4);
            assert_eq!((s.fig[i].c4, s.fig[i].money), (1, 14_500));
        }
        // In hand in the freeze, but the trigger sets nothing before the
        // round is played.
        hand(&mut s, a, C4_HAND);
        assert_eq!(s.fig[a].hand, C4_HAND, "game {game}");
        s.advance(s.t + 600);
        pull(&mut s, a, 0, 0, 0);
        assert!(s.nades.iter().all(|n| n.kind != C4), "set in the freeze");
        play(&mut s);
        s.fig[a].ready = s.t;
        pull(&mut s, a, 0, 0, 0);
        assert_eq!(s.fig[a].c4, 0, "game {game}");
        assert!(s.nades.iter().any(|n| n.kind == C4), "game {game}");
        // Another, bought while it may still buy.
        buy(&mut s, a, gear::C4);
        assert_eq!(s.fig[a].c4, 1, "game {game}: in the time to buy");
        // `a` put out with it: nothing falls, and it is gone when `a`
        // stands again; `b` stands and keeps its own.
        let lying = s.nades.iter().filter(|n| n.kind == C4).count();
        s.put_out(a, b, weapons::PISTOL, 0);
        assert!(s.drops.iter().all(|d| d.weapon != gear::C4), "game {game}");
        assert_eq!(s.nades.iter().filter(|n| n.kind == C4).count(), lying);
        if game == mode::FLAG {
            s.advance(s.t + crate::flag::RESPAWN + 100);
        } else {
            let round = s.round;
            while s.round == round {
                s.advance(s.t + 500);
            }
        }
        assert!(s.fig[a].alive, "game {game}");
        assert_eq!(s.fig[a].c4, 0, "game {game}: gone with the one put out");
        assert_eq!(s.fig[b].c4, 1, "game {game}: kept by one who stood");
    }
    // Where everyone is on their own: none to buy, none to take.
    let mut s = room_of(mode::LAST, 2, 41);
    let a = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
    s.fig[a].money = 16_000;
    assert_eq!(s.price(a, gear::C4), None);
    buy(&mut s, a, gear::C4);
    hand(&mut s, a, C4_HAND);
    assert_eq!((s.fig[a].c4, s.fig[a].hand == C4_HAND), (0, false));
}

/// Gården, where the flag is played, has nothing that breaks, so the
/// explosive the shop sells there breaks nothing; and the bots of the
/// flag game buy it as elsewhere. (Green: as it is; see the review.
/// Since fynd 8 was set right the shop sells none there.)
#[test]
fn review_0104_garden_has_nothing_to_break() {
    let garden = MAPS[usize::from(map_named("Gården"))];
    assert_eq!(garden.break_ids().count(), 0);
    let s = room_of(mode::FLAG, 1, 42);
    let a = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
    assert_eq!(s.price(a, gear::C4), None);
}

/// Fynd 3. One who takes over a bot of its team takes its body, weapons
/// and grenades, but not its explosive: a bot's explosive is lost, and a
/// bot holding it leaves the player holding a hand it cannot fire; and a
/// player put out with explosive of its own has it again in the bot's
/// body.
#[test]
fn review_0104_one_who_takes_over_a_bot_takes_its_explosive() {
    let mut got = Vec::new();
    for own in [false, true] {
        let mut s = State::new();
        s.open(44);
        let me = s
            .join_with(b"Prov", Some(setup(mode::OUT, true, true)))
            .unwrap();
        play(&mut s);
        let team = s.fig[me].team;
        let mate = (0..SLOTS)
            .find(|&j| j != me && s.fig[j].present && s.fig[j].bot && s.fig[j].team == team)
            .unwrap();
        let foe = (0..SLOTS)
            .find(|&j| s.fig[j].present && s.fig[j].team != team)
            .unwrap();
        // The player carried explosive of its own when put out, or the
        // bot holds some.
        s.fig[me].c4 = u8::from(own);
        s.put_out(me, foe, weapons::PISTOL, 0);
        s.fig[mate].c4 = u8::from(!own);
        if !own {
            s.fig[mate].hand = C4_HAND;
        }
        let q = seq(&s, me);
        s.input(
            me,
            Input::Take {
                seq: q,
                slot: mate as u8,
            },
        );
        assert!(s.fig[me].alive, "taken over");
        assert_eq!(s.fig[me].hand == C4_HAND, !own, "the bot's hand");
        s.fig[me].ready = s.t;
        pull(&mut s, me, 0, 0, 0);
        let set = s.nades.iter().any(|n| n.kind == C4);
        got.push((own, s.fig[me].c4, set));
    }
    // (Whether the player had its own; the explosive it has after a pull;
    // whether the pull set some.)
    assert_eq!(
        got,
        [(false, 0, true), (true, 0, false)],
        "the bot's explosive, not the player's own"
    );
}

// ---- 3. The blast ----------------------------------------------------------

/// Explosive going off breaks every door, plaster wall and barricade
/// within four metres of it, through anything, and nothing further: tried
/// at points round each of the things that break on Kanalen and Varvet,
/// with everything standing. What it does not break it does not wear
/// either: a door 4,5 m off is as it was, where a grenade would have
/// worn it. (Green.)
#[test]
fn review_0104_the_blast_breaks_what_breaks_within_four_metres_and_nothing_else() {
    let (mut tries, mut broke, mut kept, mut through) = (0u32, 0u32, 0u32, 0u32);
    for (game, seed) in [(mode::OUT, 51u64), (mode::ZONES, 52)] {
        let mut base = room_of(game, 2, seed);
        play(&mut base);
        base.gone = 0;
        let by = (0..SLOTS).find(|&i| base.fig[i].present).unwrap();
        let map = base.the_map();
        let breaks: Vec<(usize, usize)> = map.break_ids().collect();
        let mut dice = Dice(seed);
        for &(_, k) in &breaks {
            let w = map.solids[k];
            for _ in 0..24 {
                let d = dice.between(0, 7 * i64::from(M)) as i32;
                let yaw = dice.below(65_536) as u16;
                let dir = crate::trig::dir(yaw, 0);
                let mid = ((w.x0 + w.x1) / 2, (w.y0 + w.y1) / 2);
                let p = (
                    mid.0 + (i64::from(dir.0) * i64::from(d) / i64::from(crate::trig::ONE)) as i32,
                    mid.1 + (i64::from(dir.1) * i64::from(d) / i64::from(crate::trig::ONE)) as i32,
                );
                if p.0.abs() >= map.hx || p.1.abs() >= map.hy {
                    continue;
                }
                let mut s = base.clone();
                let fuse = s.t + 1;
                set_at(&mut s, by, p, w.z1 + M, fuse);
                let n = *s.nades.iter().find(|n| n.kind == C4).unwrap();
                let o = (
                    i64::from(n.p.0),
                    i64::from(n.p.1),
                    i64::from(n.p.2) + i64::from(M) / 4,
                );
                s.advance(s.t + 1);
                assert!(s.nades.iter().all(|n| n.kind != C4), "went off");
                tries += 1;
                for &(b, k2) in &breaks {
                    let solid = map.solids[k2];
                    let near = box_apart(o, &solid) < i64::from(C4_BREAKS);
                    let gone = s.gone & 1 << b != 0;
                    assert_eq!(gone, near, "{} at {:?}", solid.look, n.p);
                    if near {
                        broke += 1;
                        let c = (
                            i64::from((solid.x0 + solid.x1) / 2),
                            i64::from((solid.y0 + solid.y1) / 2),
                            i64::from((solid.z0 + solid.z1) / 2),
                        );
                        // Something between but the thing itself.
                        let others = map.ground().without(base.gone | 1 << b);
                        through += u32::from(!shot::clear(&others, o, c));
                    } else {
                        kept += 1;
                        assert_eq!(s.wear[b], 0, "not worn either");
                    }
                }
            }
        }
    }
    println!(
        "{tries} blasts: {broke} things broken within 4 m ({through} with something between), \
         {kept} kept further off"
    );
    assert!(tries >= 100 && broke >= 50 && kept >= 100);
}

/// A strip of the ground of `s`'s map at its ground height, open from
/// a metre before `p` to six metres past it along x and a metre to each
/// side: `p`.
fn open_strip(s: &State) -> P {
    let g = s.ground();
    let map = s.the_map();
    let z = map.spawn_z;
    let open = |p: P| {
        (-2..=12).all(|i| {
            (-2..=2).all(|j| {
                let q = (p.0 + i * M / 2, p.1 + j * M / 2);
                g.stand(q, z).z == z && g.fits(q, z, 2 * M)
            })
        })
    };
    for j in 0..(2 * map.hy / M) {
        for i in 0..(2 * map.hx / M) {
            let p = (-map.hx + 2 * M + i * M, -map.hy + 2 * M + j * M);
            if p.0 + 7 * M < map.hx && p.1 + 2 * M < map.hy && open(p) {
                return p;
            }
        }
    }
    panic!("no open strip");
}

/// What explosive set by `by` at `c` does to figure `j` standing at `p`
/// with `armour` (and a helmet with it): the harm it takes (of a health
/// of 255, so that none is cut off) and whether it would put out one of
/// a full health of 100. Everyone else stands at their starts.
fn blast_on(base: &State, by: usize, c: P, j: usize, p: P, armour: u8) -> (u8, bool) {
    let mut s = base.clone();
    let z = s.the_map().spawn_z;
    s.place_on(j, p, z, 0);
    s.fig[j].armour = armour;
    s.fig[j].helmet = armour > 0;
    s.fig[j].hp = 255;
    let fuse = s.t + 1;
    set_at(&mut s, by, c, z, fuse);
    s.advance(fuse);
    let harm = 255 - s.fig[j].hp;
    (harm, harm >= 100)
}

/// The blast harms as a grenade's does, more: the one who set it as
/// much as one of the other team, its own team 85 % of that, nobody
/// past five metres, nobody with a solid between, and also nobody behind
/// the barricade it breaks (it breaks after it has harmed). (Green.)
/// How far off it puts out in one blast is printed: see fynd 5.
#[test]
fn review_0104_the_blast_harms_the_setter_its_team_and_nobody_behind_a_wall() {
    let mut base = room_of(mode::OUT, 4, 61);
    play(&mut base);
    let people: Vec<usize> = (0..SLOTS).filter(|&i| base.fig[i].present).collect();
    let by = people[0];
    let mate = *people
        .iter()
        .find(|&&j| j != by && base.fig[j].team == base.fig[by].team)
        .unwrap();
    let foe = *people
        .iter()
        .find(|&&j| base.fig[j].team != base.fig[by].team)
        .unwrap();
    let c = open_strip(&base);
    let (mut bare_out, mut vest_out) = (0, 0);
    let mut table = Vec::new();
    for d in (0..=55).map(|k| k * T) {
        let p = (c.0 + d, c.1);
        let (bare, out) = blast_on(&base, by, c, foe, p, 0);
        let (vest, vout) = blast_on(&base, by, c, foe, p, 100);
        let (own, _) = blast_on(&base, by, c, by, p, 0);
        let (team, _) = blast_on(&base, by, c, mate, p, 0);
        if out {
            bare_out = d;
        }
        if vout {
            vest_out = d;
        }
        assert_eq!(own, bare, "the setter as the other team at {d}");
        assert_eq!(
            team,
            crate::team_harm(bare, crate::TEAM_HARM_NADE),
            "its team at {d}"
        );
        if d >= C4_REACH {
            assert_eq!(bare, 0);
        }
        if d % M == 0 {
            table.push(format!("{} m: {bare}/{vest}", d / M));
        }
    }
    println!(
        "harm without and with a vest, by metres off: {}; put out in one blast within {} cm \
         without a vest, {} cm with one",
        table.join(", "),
        cm(i64::from(bare_out)),
        cm(i64::from(vest_out))
    );
    // Behind the barricade at the north bridge: set on the town side of
    // it, one on the bridge a metre off takes nothing while it stands,
    // and the barricade is gone after.
    let (b, k) = *barricades(&base)
        .iter()
        .find(|&&(_, k)| base.the_map().solids[k].x0 == -62 * T)
        .unwrap();
    let w = base.the_map().solids[k];
    let y = (w.y0 + w.y1) / 2;
    for built in [true, false] {
        let mut s = base.clone();
        if built {
            s.gone &= !(1 << b);
        } else {
            s.gone |= 1 << b;
        }
        s.place_on(foe, (w.x1 + M / 2, y), QUAY + M / 2, 0);
        s.fig[foe].armour = 0;
        let fuse = s.t + 1;
        set_at(&mut s, by, (w.x0 - M / 2, y), QUAY + M / 2, fuse);
        s.advance(s.t + 1);
        assert!(s.gone & 1 << b != 0);
        println!(
            "one a metre off behind the barricade, {}: took {}",
            if built { "built" } else { "not built" },
            100 - s.fig[foe].hp
        );
        // (Since fynd 5 was set right it takes the barricade away first,
        // and harms one behind it as one where none stood.)
        assert!(s.fig[foe].hp < 100, "built {built}");
    }
}

/// Fynd 5. "The one who stands within two metres is put out" (the note
/// and EXEMPEL.md): one without a vest 1,9 m off, and one with a vest a
/// metre off, are put out by the blast.
#[test]
fn review_0104_the_blast_puts_out_within_two_metres() {
    let mut base = room_of(mode::OUT, 2, 62);
    play(&mut base);
    let by = (0..SLOTS).find(|&i| base.fig[i].present).unwrap();
    let foe = (0..SLOTS)
        .find(|&i| base.fig[i].present && base.fig[i].team != base.fig[by].team)
        .unwrap();
    let c = open_strip(&base);
    let (_, bare) = blast_on(&base, by, c, foe, (c.0 + 19 * T, c.1), 0);
    let (_, vest) = blast_on(&base, by, c, foe, (c.0 + M, c.1), 100);
    assert!(
        bare && vest,
        "without a vest at 1.9 m {bare}, with one at 1 m {vest}"
    );
}

// ---- 4. Barricades ---------------------------------------------------------

/// What one pull of weapon `wid` (with `force`, for the knife's heavy
/// blow) takes of the barricade at the north bridge, of the door at the
/// court and of the plaster wall of the alley, fired at the middle of
/// each from a metre and a half off (a blade's from 0,6 m).
fn one_pull(wid: u8, force: u8) -> (u16, u16, u16) {
    let mut s = room_of(mode::OUT, 2, 71);
    let me = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
    play(&mut s);
    s.gone = 0;
    if wid != weapons::KNIFE {
        s.give(me, wid);
    } else {
        s.fig[me].hand = 2;
    }
    let near = weapons::melee(wid);
    let map = s.the_map();
    let find = |look: u8| {
        map.break_ids()
            .find(|&(_, k)| {
                map.solids[k].look == look
                    && (look != look::BARRICADE || map.solids[k].x0 == -62 * T)
            })
            .unwrap()
    };
    let mut wear = [0u16; 3];
    for (n, look) in [look::BARRICADE, look::DOOR, look::PANEL]
        .into_iter()
        .enumerate()
    {
        let (b, k) = find(look);
        let w = map.solids[k];
        let mut t = s.clone();
        // Before one of its faces, nearer with a blade, aiming at its
        // middle.
        let off = if near { 6 * T } else { 15 * T };
        let mid = ((w.x0 + w.x1) / 2, (w.y0 + w.y1) / 2);
        let along_x = w.x1 - w.x0 < w.y1 - w.y0;
        let spots = if along_x {
            [(w.x0 - off, mid.1), (w.x1 + off, mid.1)]
        } else {
            [(mid.0, w.y0 - off), (mid.0, w.y1 + off)]
        };
        for p in spots {
            t.place_on(me, p, w.z0 + M / 2, 0);
            if t.fig[me].body(t.t).z == w.z0 && t.ground().fits(p, w.z0, 2 * M) {
                break;
            }
        }
        let p = t.fig[me].pos(t.t);
        let yaw = crate::trig::yaw_of(i64::from(mid.0 - p.0), i64::from(mid.1 - p.1));
        t.place_on(me, p, w.z0 + M / 2, yaw);
        assert_eq!(t.fig[me].body(t.t).z, w.z0, "{look}");
        t.advance(t.t + 1_000);
        t.fig[me].ready = t.t;
        t.fig[me].next_shot = t.t;
        let yaw = t.fig[me].yaw;
        pull(&mut t, me, yaw, 0, force);
        wear[n] = t.wear[b];
    }
    (wear[0], wear[1], wear[2])
}

/// Every weapon against a barricade, a door and a plaster wall, one pull
/// each fired at it: the barricade takes a tenth (rounded down) of what
/// it took, the door and the wall what they took. No weapon leaves it
/// untouched; how many pulls and magazines it takes is printed. (Green.)
#[test]
fn review_0104_every_weapon_wears_a_barricade_a_tenth() {
    let most = look::breaks(look::BARRICADE).unwrap();
    let mut rows = Vec::new();
    for wid in 0..weapons::WEAPONS.len() as u8 {
        if matches!(wid, weapons::LAUNCHER | weapons::STAFF) {
            continue;
        }
        for force in [0u8, crate::FORCE] {
            if force > 0 && wid != weapons::KNIFE {
                continue;
            }
            let w = weapons::pull(wid, force);
            let per = shot::wall_harm(&w, wid);
            let (bar, door, panel) = one_pull(wid, force);
            assert!(bar > 0, "{} leaves a barricade untouched", w.name);
            assert_eq!(bar % (per / BARRICADE_SHOT), 0, "{}", w.name);
            assert!(
                bar <= u16::from(w.pellets) * (per / BARRICADE_SHOT),
                "{}",
                w.name
            );
            assert_eq!(door % per, 0, "{} at a door", w.name);
            assert!(door > 0 && panel > 0, "{}: {bar} {door} {panel}", w.name);
            let pulls = most.div_ceil(bar);
            let before = most.div_ceil(door.min(most).max(1));
            let rounds = u16::from(w.magazine) + u16::from(w.spare);
            rows.push(format!(
                "{}{}: {bar} a pull, {pulls} pulls{} (before {before})",
                w.name,
                if force > 0 { " (hugg)" } else { "" },
                if w.magazine > 0 {
                    format!(" of {rounds} carried")
                } else {
                    String::new()
                }
            ));
        }
    }
    println!("{}", rows.join("\n"));
}

/// Fynd 4. "Napalm burns as before, but one fire is not enough" (the
/// note): one napalm grenade gone off a metre before a barricade burns it
/// away in five and a half seconds of its seven, as it did before.
#[test]
fn review_0104_one_napalm_fire_does_not_break_a_barricade() {
    let mut s = room_of(mode::OUT, 2, 81);
    play(&mut s);
    let by = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
    let (b, k) = *barricades(&s)
        .iter()
        .find(|&&(_, k)| s.the_map().solids[k].x0 == -62 * T)
        .unwrap();
    s.gone &= !(1 << b);
    let w = s.the_map().solids[k];
    let fuse = s.t + 1;
    set_at(
        &mut s,
        by,
        (w.x0 - M, (w.y0 + w.y1) / 2),
        QUAY + M / 2,
        fuse,
    );
    let n = s.nades.iter().position(|n| n.kind == C4).unwrap();
    s.nades[n].kind = nade::FIRE;
    let t0 = s.t;
    let mut gone_at = None;
    while s.t < t0 + nade::FIRE_MS + 1_000 {
        s.advance(s.t + 50);
        if gone_at.is_none() && s.gone & 1 << b != 0 {
            gone_at = Some(s.t - t0);
        }
    }
    assert_eq!(gone_at, None, "one fire broke it after {gone_at:?} ms");
}

/// A bursting grenade within two metres takes a hundred of a barricade's
/// 260 (it took 400, all), a launcher's round the same; three are needed.
/// A door and a plaster wall take all 400 as before. (Green.)
#[test]
fn review_0104_grenades_wear_a_barricade_a_quarter_and_doors_as_before() {
    let mut s = room_of(mode::OUT, 2, 82);
    play(&mut s);
    s.gone = 0;
    let map = s.the_map();
    for (b, k) in map.break_ids() {
        let w = map.solids[k];
        let o = (
            i64::from(w.x0 - M),
            i64::from((w.y0 + w.y1) / 2),
            i64::from(w.z0 + M / 2),
        );
        for reach in [nade::HE_REACH, nade::SHELL_REACH] {
            let mut t = s.clone();
            t.burst_walls(o, reach);
            let want = if w.look == look::BARRICADE {
                crate::WALL_BURST / crate::BARRICADE_BURST
            } else {
                crate::WALL_BURST.min(look::breaks(w.look).unwrap())
            };
            assert_eq!(t.wear[b], want, "{} with reach {reach}", w.look);
        }
    }
}

// ---- 5. Bots ---------------------------------------------------------------

#[derive(Default, Debug)]
struct Run {
    rounds: u32,
    by_time: u32,
    /// Rounds the attackers won, in the zone game.
    attackers: u32,
    broken: u32,
    set: u32,
    /// Harmed by explosive of its own team: the setter itself, and others.
    own_hurt: u32,
    mates_hurt: u32,
    /// Put out by explosive of its own team.
    own_out: u32,
    mates_out: u32,
    foes_out: u32,
    /// The longest a bot stood at a barricade of the other team, and how
    /// many times one stood there ten seconds or more.
    longest: i64,
    long_stands: u32,
    /// Explosive the bots had at the start of each round's play, and the
    /// rounds' bots.
    carried: u32,
    bot_rounds: u32,
}

/// Rounds of bots for `minutes`: Utslagning on Kanalen with every
/// barricade built at each round's play, or Zoner on Varvet with the
/// defenders' built; the player who made the room stands aside out of
/// the game. With `c4` every bot has explosive at each round's play;
/// without, none has, whatever it bought; with `None` they buy as they do
/// and nothing is built.
fn bot_rounds(game: u8, c4: Option<bool>, minutes: i64, seed: u64) -> Run {
    let mut s = State::new();
    s.open(seed);
    s.join_with(b"Prov", Some(setup(game, true, false)))
        .unwrap();
    let me = s.fig.iter().position(|f| f.present && !f.bot).unwrap();
    let mut run = Run::default();
    let mut seen = s.hap_seq;
    let mut round = 0;
    let mut near_since = [NEVER; SLOTS];
    while s.t < minutes * 60_000 {
        let t = s.t + 100;
        s.advance(t);
        s.fig[me].alive = false;
        if s.round != round && s.phase == Phase::Play {
            round = s.round;
            match c4 {
                Some(c4) => {
                    let half = (game == mode::ZONES).then(|| s.side(1 - s.attack));
                    build_all(&mut s, half);
                    for i in 0..SLOTS {
                        if s.fig[i].present && s.fig[i].alive && s.fig[i].bot {
                            s.fig[i].c4 = u8::from(c4);
                            s.rewalk_for_tests(i);
                        }
                    }
                }
                None => {
                    for i in 0..SLOTS {
                        if s.fig[i].present && s.fig[i].bot {
                            run.bot_rounds += 1;
                            run.carried += u32::from(s.fig[i].c4);
                        }
                    }
                }
            }
        }
        // Bots at a barricade of the other team that stands.
        let map = s.the_map();
        for (f, since) in s.fig.iter().zip(near_since.iter_mut()) {
            let near = f.present && f.alive && f.bot && s.phase == Phase::Play && {
                let b = f.body(s.t);
                barricades(&s).iter().any(|&(n, k)| {
                    let w = map.solids[k];
                    let theirs = u8::from(w.x0 + w.x1 > 0) != s.side(f.team);
                    let r = 3 * M / 2;
                    s.gone & 1 << n == 0
                        && theirs
                        && b.p.0 > w.x0 - r
                        && b.p.0 < w.x1 + r
                        && b.p.1 > w.y0 - r
                        && b.p.1 < w.y1 + r
                        && b.z < w.z1
                        && b.z + M > w.z0
                })
            };
            if near {
                *since = (*since).min(s.t);
                run.longest = run.longest.max(s.t - *since);
            } else {
                if *since != NEVER && s.t - *since >= 10_000 {
                    run.long_stands += 1;
                }
                *since = NEVER;
            }
        }
        let haps = haps_since(&s, seen);
        seen = s.hap_seq;
        let bangs: Vec<(i64, u8)> = haps
            .iter()
            .filter(|h| h.kind == hap::BANG && h.b == C4)
            .map(|h| (h.t, s.fig[usize::from(h.a)].team))
            .collect();
        for h in &haps {
            match h.kind {
                hap::BROKE if h.c == look::BARRICADE => run.broken += 1,
                hap::THROW if h.b == C4 => run.set += 1,
                hap::ROUND => {
                    run.rounds += 1;
                    run.by_time += u32::from(h.b == 1);
                    run.attackers += u32::from(
                        game == mode::ZONES && h.b != 1 && h.a != NOBODY && {
                            // (The attackers of the round that ended.)
                            h.a == s.attack
                        },
                    );
                }
                _ => {}
            }
            let Some(&(_, team)) = bangs.iter().find(|b| b.0 == h.t) else {
                continue;
            };
            let victim = usize::from(h.b).min(SLOTS - 1);
            let ours = s.fig[victim].team == team;
            match h.kind {
                hap::HIT if ours && h.a == h.b => run.own_hurt += 1,
                hap::HIT if ours => run.mates_hurt += 1,
                hap::OUT if h.c == weapons::nade::AS_WEAPON && ours && h.a == h.b => {
                    run.own_out += 1
                }
                hap::OUT if h.c == weapons::nade::AS_WEAPON && ours => run.mates_out += 1,
                hap::OUT if h.c == weapons::nade::AS_WEAPON => run.foes_out += 1,
                _ => {}
            }
        }
    }
    run
}

/// Fynd 1. A bot without explosive at a barricade of the other team
/// "goes another way" (the note). In Utslagning on Kanalen, with every
/// barricade built at each round's play, it does: rounds end by bots, and
/// none stands at a barricade ten seconds. In Zoner on Varvet, with the
/// defenders' barricades built, the attacking bots stand at them for a
/// minute and more, round after round: they go for their place at the
/// zone whatever other spot they choose, and their way there is through
/// the barricade. (On the branch flaggan, where they shot it down, the
/// longest was 0,6 s for the same rooms.)
#[test]
fn review_0104_a_bot_without_explosive_gets_past_a_barricade() {
    let mut stands = Vec::new();
    for seed in [7, 8, 9] {
        let out = bot_rounds(mode::OUT, Some(false), 20, seed);
        let zones = bot_rounds(mode::ZONES, Some(false), 20, seed);
        println!("without explosive, seed {seed}: Utslagning {out:?}\nZoner {zones:?}");
        assert!(out.rounds >= 6 && out.by_time * 2 <= out.rounds, "{out:?}");
        assert_eq!(out.long_stands, 0, "Utslagning {out:?}");
        stands.push((zones.long_stands, zones.longest));
        assert!(zones.attackers > 0, "Zoner {zones:?}");
    }
    // (Since fynd 1 was set right an attacker goes for the other zone
    // once a round, and where that way is barred too it shoots the
    // barricade down: a tenth of each shot, some twenty seconds alone.
    // The builder's decision: barricades are to hold, as the owner asked,
    // so that stand is kept, but none for a minute.)
    assert!(
        stands.iter().all(|&(_, longest)| longest < 30_000),
        "Zoner: stood 10 s or more, and the longest, by room: {stands:?}"
    );
}

/// Fynd 2. A bot's own explosive puts out none of its own team: with
/// every bot carrying explosive and every barricade built, as in
/// `tests22`, for twenty minutes of Utslagning and of Zoner.
#[test]
fn review_0104_bots_put_out_none_of_their_own_with_explosive() {
    let out = bot_rounds(mode::OUT, Some(true), 20, 7);
    let zones = bot_rounds(mode::ZONES, Some(true), 20, 7);
    println!("with explosive: Utslagning {out:?}\nZoner {zones:?}");
    for r in [&out, &zones] {
        assert!(r.set >= 5);
        assert_eq!((r.own_out, r.mates_out), (0, 0), "{r:?}");
    }
}

/// How bots buy explosive when nothing is built for them to break, as
/// in a room of bots (bots never build), and in the flag game, where
/// nothing breaks: printed. None of it is set. (Green: see fynd 8.)
#[test]
fn review_0104_how_bots_buy_explosive() {
    for game in [mode::OUT, mode::ZONES, mode::FLAG] {
        let r = bot_rounds(game, None, 25, 9);
        println!(
            "game {game}: {} rounds; explosive at play in {} of {} bot rounds, set {}, \
             barricades broken {}",
            r.rounds, r.carried, r.bot_rounds, r.set, r.broken
        );
        assert_eq!((r.broken, r.set), (0, 0));
    }
}
