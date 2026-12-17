//! Arena 26: the game of the flag, one against one on Gården.

use crate::flag::{self, what, Flag};
use crate::geo::{M, P};
use crate::maps::MAPS;
use crate::weapons::{self, gear, NONE};
use crate::{hap, mode, wire, Input, Phase, Setup, State, FREEZE, NOBODY, SLOTS};

const T: i32 = M / 10;

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn garden() -> u8 {
    MAPS.iter().position(|m| m.name == "Gården").unwrap() as u8
}

fn setup(fill: bool) -> Setup {
    Setup {
        mode: mode::FLAG,
        map: garden(),
        bots: 1,
        fill,
        takeover: false,
    }
}

/// A room of the game of the flag with two people, in the time to buy.
fn room() -> (State, usize, usize) {
    let mut s = State::new();
    s.open(26);
    let me = s.join_with(b"Prov", Some(setup(false))).unwrap();
    let foe = s.join(b"Bo").unwrap();
    assert_eq!(s.phase, Phase::Freeze);
    assert_ne!(s.fig[me].team, s.fig[foe].team);
    (s, me, foe)
}

fn play(s: &mut State) {
    s.advance(s.round_t0 + FREEZE + 200);
    assert_eq!(s.phase, Phase::Play);
}

fn flag_haps(s: &State, which: u8) -> Vec<u8> {
    let n = (s.hap_seq as usize).min(crate::HAPS);
    (0..n)
        .map(|k| s.haps[(s.hap_seq as usize - n + k) % crate::HAPS])
        .filter(|h| h.kind == hap::FLAG && h.b == which)
        .map(|h| h.a)
        .collect()
}

/// The game is played one against one on Gården: a room of it fills
/// one place of each team with a bot and no more, and takes no third
/// person, nor a second for a team whose place a person has.
#[test]
fn the_flag_game_is_one_against_one() {
    let mut s = State::new();
    s.open(26);
    let me = s.join_with(b"Prov", Some(setup(true))).unwrap();
    assert_eq!(s.map, garden());
    assert_eq!(s.fig.iter().filter(|f| f.present).count(), 2);
    assert!(s.fig.iter().filter(|f| f.present && f.bot).count() == 1);
    // A second person takes the bot's place; a third finds none.
    let foe = s.join(b"Bo").unwrap();
    assert_ne!(s.fig[me].team, s.fig[foe].team);
    assert_eq!(s.fig.iter().filter(|f| f.present).count(), 2);
    assert_eq!(s.join(b"Cy"), None);
    // Gården is the flag's only, and the flag's maps are Gården and,
    // since Arena 31, Skärgården.
    for m in MAPS.iter() {
        assert_eq!(
            m.plays(mode::FLAG),
            m.name == "Gården" || m.name == "Skärgården",
            "{}",
            m.name
        );
    }
    assert!(MAPS[usize::from(garden())].games == 1 << mode::FLAG);
    // A room of another game made one of the flag keeps its people, and
    // no more bots than places.
    let mut s = State::new();
    s.open(27);
    let host = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::OUT,
                ..setup(true)
            }),
        )
        .unwrap();
    assert_eq!(s.fig.iter().filter(|f| f.present).count(), crate::SIDES);
    s.input(
        host,
        Input::Setup {
            seq: 1,
            setup: setup(true),
        },
    );
    s.advance(s.t + 1);
    assert_eq!(s.setup.mode, mode::FLAG);
    assert_eq!(s.fig.iter().filter(|f| f.present).count(), 2);
}

/// The flag stands in the middle when a round begins; the one who comes
/// to it carries it, and brings it to its own start to win the round.
#[test]
fn the_flag_is_taken_and_brought_home() {
    let (mut s, me, foe) = room();
    assert!(s.flag.home());
    assert_eq!((s.flag.p.0, s.flag.p.1), (0, 0));
    play(&mut s);
    s.place_on(me, at(-5, 0), M, 16_384);
    s.advance(s.t + 2 * flag::BEAT);
    assert_eq!(s.flag.by, me as u8);
    assert_eq!(flag_haps(&s, what::TAKEN), vec![me as u8]);
    // Not taken from the one who carries it by the other at it.
    s.place_on(foe, at(5, 0), M, 0);
    s.advance(s.t + 2 * flag::BEAT);
    assert_eq!(s.flag.by, me as u8);
    // Home with it: at its own start the round is the team's.
    let team = s.fig[me].team;
    let side = s.side(team);
    let home = s.the_map().spawn(side, 0);
    s.place(me, home, 0);
    s.advance(s.t + 2 * flag::BEAT);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, team);
    assert_eq!(s.score[usize::from(team)], 1);
    assert_eq!(flag_haps(&s, what::BROUGHT), vec![me as u8]);
    // At the other's start it is nothing.
    let (mut s, me, _) = room();
    play(&mut s);
    s.place_on(me, at(0, 0), M, 0);
    s.advance(s.t + 2 * flag::BEAT);
    let other = s.the_map().spawn(s.side(1 - s.fig[me].team), 0);
    s.place(me, other, 0);
    s.advance(s.t + 2 * flag::BEAT);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.flag.by, me as u8);
}

/// One put out drops the flag where it fell and comes back at its start
/// a while after, whole and with the weapons it bought; the round goes
/// on. A flag left lying goes back to the middle.
#[test]
fn one_put_out_comes_back_and_the_flag_lies() {
    let (mut s, me, foe) = room();
    s.fig[me].money = 16_000;
    s.input(
        me,
        Input::Buy {
            seq: 1,
            item: weapons::SMG,
        },
    );
    s.input(
        me,
        Input::Buy {
            seq: 2,
            item: gear::VEST_HELMET,
        },
    );
    assert_eq!(s.fig[me].primary, weapons::SMG);
    play(&mut s);
    s.place_on(me, at(-60, 0), M, 16_384);
    s.advance(s.t + flag::BEAT);
    // Carried away from the middle, then put out.
    s.flag = Flag {
        by: me as u8,
        ..s.flag
    };
    s.advance(s.t + 2 * flag::BEAT);
    assert_eq!((s.flag.p.0, s.flag.p.1), at(-60, 0));
    let out_at = s.t;
    s.fig[me].mag = [3, 1];
    s.put_out(me, foe, weapons::PISTOL, 0);
    assert!(!s.fig[me].alive);
    assert_eq!(s.flag.by, NOBODY);
    assert_eq!((s.flag.p.0, s.flag.p.1), at(-60, 0));
    assert_eq!(flag_haps(&s, what::DROPPED), vec![me as u8]);
    assert_eq!(s.fig[me].back_at, out_at + flag::RESPAWN);
    // Nothing of its falls: what it had comes back with it.
    assert_eq!(s.drops.iter().filter(|d| d.lies()).count(), 0);
    // A team with nobody standing loses nothing in this game.
    s.advance(out_at + flag::RESPAWN - 1);
    assert_eq!(s.phase, Phase::Play);
    assert!(!s.fig[me].alive);
    s.advance(out_at + flag::RESPAWN);
    let f = s.fig[me];
    assert!(f.alive);
    assert_eq!(f.back_at, i64::MAX);
    assert_eq!(f.hp, crate::faction::full(s.faction_of(me)));
    assert_eq!(
        (f.primary, f.mag[0]),
        (weapons::SMG, weapons::get(weapons::SMG).magazine)
    );
    assert_eq!(
        f.armour,
        if s.faction_of(me) == crate::faction::CYBORGS {
            crate::FULL
        } else {
            0
        }
    );
    let side = s.side(f.team);
    assert!(s.the_map().may_buy(side, f.pos(s.t)));
    // The flag lies, nobody at it, and goes back to the middle.
    s.place_on(foe, at(150, 120), M, 0);
    s.place_on(me, at(-150, -120), M, 0);
    s.advance(out_at + flag::RETURNS + flag::BEAT);
    assert!(s.flag.home(), "{:?}", s.flag);
    assert_eq!(flag_haps(&s, what::RETURNED), vec![NOBODY]);
}

/// Four rounds of seven win the match; a round whose time runs out
/// without the flag brought home is nobody's.
#[test]
fn four_rounds_win_the_match_and_time_up_is_nobody_s() {
    let (mut s, me, _) = room();
    play(&mut s);
    s.advance(s.t + flag::ROUND_TIME);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, NOBODY);
    assert_eq!(s.score, [0, 0]);
    let team = s.fig[me].team;
    s.score[usize::from(team)] = flag::WIN - 1;
    s.advance(s.phase_end);
    play(&mut s);
    assert!(s.flag.home());
    s.place_on(me, at(0, 0), M, 0);
    s.advance(s.t + 2 * flag::BEAT);
    let home = s.the_map().spawn(s.side(team), 0);
    s.place(me, home, 0);
    s.advance(s.t + 2 * flag::BEAT);
    assert_eq!(s.score[usize::from(team)], flag::WIN);
    s.advance(s.phase_end);
    assert_eq!(s.phase, Phase::MatchEnd);
    assert_eq!(s.winner, team);
}

/// A view says where the flag is, who carries it, and when its player
/// comes back.
#[test]
fn a_view_says_the_flag_and_the_coming_back() {
    let (mut s, me, foe) = room();
    play(&mut s);
    s.place_on(me, at(0, 0), M, 0);
    s.advance(s.t + 2 * flag::BEAT);
    s.put_out(me, foe, weapons::PISTOL, 0);
    let mut buf = [0u8; 1 << 16];
    let n = wire::write_view(&s, me as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.flag, s.flag);
    assert_eq!(w.back_at, s.t + flag::RESPAWN);
    let n = wire::write_view(&s, foe as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.back_at, i64::MAX);
}

/// Bots play it: against a person who stands still far from the middle
/// a bot takes the flag and brings it home, and the room goes the same
/// tick by tick as by its events.
#[test]
fn a_bot_brings_the_flag_home_and_events_are_ticks() {
    let mut slow = State::new();
    slow.open(26);
    let me = slow.join_with(b"Prov", Some(setup(true))).unwrap();
    let bot = (0..SLOTS)
        .find(|&i| slow.fig[i].present && slow.fig[i].bot)
        .unwrap();
    slow.fig[me].primary = NONE;
    let mut fast = slow.clone();
    let mut t = slow.t;
    let mut stood = false;
    while t < 60_000 && slow.score == [0, 0] {
        t += 100;
        slow.advance_by_ticks(t);
        fast.advance(t);
        assert_eq!(slow, fast, "at {t}");
        // The person hides behind its start's low wall, out of the way.
        if slow.phase == Phase::Play && !stood {
            for s in [&mut slow, &mut fast] {
                let side = s.side(s.fig[me].team);
                let p = s.the_map().spawn(side, 0);
                s.place(me, p, 0);
            }
            stood = true;
        }
    }
    assert!(flag_haps(&slow, what::TAKEN).contains(&(bot as u8)));
    assert_eq!(
        slow.score[usize::from(slow.fig[bot].team)],
        1,
        "{:?}",
        slow.flag
    );
}
