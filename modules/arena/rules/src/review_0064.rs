//! Granskning 0064 (Arena 10): the host's restart, and what the wire
//! says of it.
//!
//! Written by the reviewer of PR 17, who did not write the code. A test
//! that is red on the branch as reviewed is ignored and names its finding
//! in `docs/reviews/0064-arena-10.md`.

use crate::*;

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

/// What a host asks for: each game, on any map, with bots.
fn setups() -> [Setup; 3] {
    let with = |mode, map| Setup {
        mode,
        map,
        bots: 2,
        fill: true,
        takeover: true,
    };
    [
        with(mode::OUT, ANY_MAP),
        with(mode::ZONES, ANY_MAP),
        with(mode::LAST, maps::first_for(mode::LAST)),
    ]
}

/// The engine and the definition agree through a host's restarts: two
/// rooms of each game, one run by `advance` and one by
/// `advance_by_ticks`, get the same moves (reaching back as far as
/// `LAG`) and the same restarts, now and then two at one moment, for a
/// minute and a half. Every figure's body and course are the same at
/// every question, and so is the answer to the page at the end.
#[test]
fn review_0064_advance_is_ticks_with_restarts() {
    for (k, setup) in setups().into_iter().enumerate() {
        for seed in 1..3u64 {
            let open = || {
                let mut s = State::new();
                s.open(seed + 10 * k as u64);
                let me = s.join_with(b"Ett", Some(setup)).unwrap();
                (s, me)
            };
            let (mut fast, me) = open();
            let (mut slow, _) = open();
            assert_eq!(fast.host(), Some(me));
            let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
            let (mut seq, mut now, mut next_restart) = (1u16, 0i64, 4_000i64);
            let matches = fast.matches;
            let mut restarts = 0u16;
            while now < 90_000 {
                now += 1 + dice.roll(60) as i64;
                fast.advance(now);
                slow.advance_by_ticks(now);
                for i in 0..SLOTS {
                    assert_eq!(
                        fast.fig[i].body(now),
                        slow.fig[i].body(now),
                        "{k}/{seed}: {i} at {now}"
                    );
                    assert_eq!(
                        fast.fig[i].course(),
                        slow.fig[i].course(),
                        "{k}/{seed}: {i} at {now}"
                    );
                }
                assert_eq!(fast.matches, slow.matches, "{k}/{seed} at {now}");
                let mut inputs = vec![Input::Move {
                    seq,
                    t: now - dice.roll(LAG as u64 + 1) as i64,
                    dir: dice.roll(256) as u8,
                    moving: dice.roll(5) != 0,
                    walking: dice.roll(4) == 0,
                    duck: dice.roll(4) == 0,
                    jump: dice.roll(8) == 0,
                    sprint: false,
                    slide: dice.roll(4) == 0,
                }];
                seq = seq.wrapping_add(1);
                if now >= next_restart {
                    // One restart, or two at once.
                    for _ in 0..1 + dice.roll(2) {
                        inputs.push(Input::Restart { seq });
                        seq = seq.wrapping_add(1);
                        restarts += 1;
                    }
                    next_restart = now + 6_000 + dice.roll(20_000) as i64;
                }
                for input in inputs {
                    fast.input(me, input);
                    slow.input(me, input);
                }
            }
            assert_eq!(
                fast.matches.wrapping_sub(matches),
                restarts,
                "{k}/{seed}: every restart began a match"
            );
            assert!(restarts >= 4, "{k}/{seed}: {restarts} restarts");
            let (mut a, mut b) = ([0u8; wire::MAX_VIEW], [0u8; wire::MAX_VIEW]);
            let n = wire::write_view(&fast, me as u8, &mut a);
            let m = wire::write_view(&slow, me as u8, &mut b);
            assert_eq!(&a[..n], &b[..m], "{k}/{seed}");
        }
    }
}

/// A restart said again, as a page says what the room has not yet
/// acknowledged, restarts once; nobody's restart counts in a public
/// room; another's restart is taken (acknowledged) and does nothing.
#[test]
fn review_0064_a_restart_counts_once_and_only_from_the_host_of_a_room_of_one_s_own() {
    let mut s = State::new();
    s.open(5);
    let host = s.join_with(b"Ett", Some(setups()[0])).unwrap();
    let other = s.join(b"Tva").unwrap();
    s.advance(FREEZE + 20_000);
    let m = s.matches;
    s.input(host, Input::Restart { seq: 5 });
    s.input(host, Input::Restart { seq: 5 });
    assert_eq!(s.matches, m.wrapping_add(1), "said twice, taken once");
    s.input(other, Input::Restart { seq: 1 });
    assert_eq!((s.matches, s.fig[other].ack), (m.wrapping_add(1), 1));
    s.advance(s.t + 10_000);
    s.input(host, Input::Restart { seq: 6 });
    assert_eq!(s.matches, m.wrapping_add(2), "a newer one is another");

    // A public room has no host: nobody in it starts the match again.
    let mut s = State::new();
    s.open(6);
    let public = Setup {
        mode: mode::OUT,
        ..Setup::DEFAULT
    };
    let a = s.join_as(b"Ett", Some(public), true).unwrap();
    let b = s.join_as(b"Tva", Some(public), true).unwrap();
    s.advance(FREEZE + 20_000);
    let m = s.matches;
    for (k, i) in [a, b].into_iter().enumerate() {
        s.input(i, Input::Restart { seq: 1 + k as u16 });
    }
    assert_eq!(s.matches, m);
    assert_eq!(s.host(), None);
}

/// After a restart in the middle of a round everyone of the two teams
/// stands again with the match's money and nothing of the round before:
/// no grenade in the air, no weapon on the ground from before, nobody's
/// kills, and the freeze of a first round, timed from the restart.
#[test]
fn review_0064_a_restart_leaves_nothing_of_the_match_before() {
    let mut s = State::new();
    s.open(9);
    let host = s.join_with(b"Ett", Some(setups()[0])).unwrap();
    s.advance(FREEZE + 40_000);
    s.fig[host].alive = false;
    s.fig[host].money = 5_000;
    s.fig[host].kills = 3;
    let t = s.t;
    s.input(host, Input::Restart { seq: 1 });
    assert_eq!(
        (s.phase, s.phase_end, s.round_t0),
        (Phase::Freeze, t + FREEZE, t)
    );
    assert!(s.nades.iter().all(|n| *n == nade::Nade::NONE));
    // (What the bots let fall as they buy at the start lies there.)
    assert!(s.drops.iter().all(|d| !d.lies() || d.t == t));
    for (i, f) in s.fig.iter().enumerate().filter(|(_, f)| f.present) {
        // (A barbarian with more, Arena 23.)
        let full = crate::faction::full(s.faction_of(i));
        assert!(f.alive && f.hp == full, "everyone stands");
        assert_eq!((f.kills, f.deaths), (0, 0));
        // The bots have bought already, of the match's money.
        assert!(f.money == START_MONEY || f.bot && f.money < START_MONEY);
    }
}

/// Finding 4. A question that says it is of the wire's version 9 holds
/// only what a room of version 9 reads: the inputs numbered 1 to 10. A
/// room of Arena 9 stops reading a question at an input it does not
/// know, so a restart from a page of the branch is never taken there,
/// the page says it again in every question, and nothing after it (the
/// player's moves, where it looks) is taken either. On the branch the
/// restart is input 11 and the version is still 9, so neither side can
/// tell the other is of another version.
#[test]
fn review_0064_a_question_of_wire_9_holds_only_what_wire_9_reads() {
    // Version 9, no aim, one input: kind 11 (the restart), seq 1.
    let asked = [9u8, 0, 0, 0, 0, 1, 11, 1, 0];
    let mut read = Vec::new();
    let understood = wire::read_ask(&asked, |i| read.push(i));
    assert!(
        !understood && !read.contains(&Input::Restart { seq: 1 }),
        "a question of version 9 with a restart in it was read as {read:?}"
    );
}

/// Finding 6. Where everyone is on their own each game is a match, and
/// the wins are counted over the room's games (granskning 0058, fynd
/// 7). A host who starts the game afresh starts that game, and the wins
/// of the games before are kept, as at the end of a game. On the branch
/// a restart takes everyone's wins (`start_match(false)`).
#[test]
fn review_0064_a_restart_of_the_last_one_standing_keeps_the_wins_of_the_games_before() {
    let mut s = State::new();
    s.open(11);
    let host = s.join_with(b"Ett", Some(setups()[2])).unwrap();
    s.advance(FREEZE + 5_000);
    assert!(s.alone());
    // Two games won before.
    s.fig[host].mvps = 2;
    s.input(host, Input::Restart { seq: 1 });
    assert_eq!(s.fig[host].mvps, 2);
}
