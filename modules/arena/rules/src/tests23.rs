//! Arena 23: the factions, their gifts and their abilities.

use crate::faction::{self, BARBARIANS, CHEMISTS, CYBORGS, INFILTRATORS, MAGES};
use crate::geo::{M, P};
use crate::maps::MAPS;
use crate::wire::{self, fx};
use crate::{hap, mode, nade, weapons, Input, Phase, Setup, State, FREEZE, FULL, SLOTS};

/// The quay of Kanalen by the north bridge, 2.5 m up, and a tenth of a
/// metre as the maps are written.
const QUAY: i32 = 50 * M / 20;
const T: i32 = M / 10;

fn kanalen() -> u8 {
    MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8
}

fn setup(game: u8) -> Setup {
    Setup {
        mode: game,
        map: kanalen(),
        bots: 1,
        fill: false,
        takeover: false,
    }
}

/// A room on Kanalen with four people and no bots, the round on, the
/// first team of faction `a` and the second of `b`: the first person,
/// one of its team and two of the other.
fn room(a: u8, b: u8) -> (State, usize, usize, [usize; 2]) {
    let mut s = State::new();
    s.open(23);
    let me = s.join_with(b"Prov", Some(setup(mode::OUT))).unwrap();
    for name in [b"Bo", b"Cy", b"Di"] {
        s.join(name).unwrap();
    }
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    let team = s.fig[me].team;
    s.faction[usize::from(team)] = a;
    s.faction[usize::from(1 - team)] = b;
    let now = s.t;
    for f in s.fig.iter_mut() {
        f.hp = FULL;
        f.armour = 0;
        f.helmet = false;
        f.ability_ready = now;
    }
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].present && s.fig[j].team == team)
        .unwrap();
    let mut foes = (0..SLOTS).filter(|&j| s.fig[j].present && s.fig[j].team != team);
    let foes = [foes.next().unwrap(), foes.next().unwrap()];
    (s, me, mate, foes)
}

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn ability(s: &mut State, i: usize, seq: u16) {
    let (yaw, pitch) = (s.fig[i].yaw, s.fig[i].pitch);
    s.input(i, Input::Ability { seq, yaw, pitch });
}

fn used(s: &State, i: usize) -> usize {
    s.haps
        .iter()
        .filter(|h| h.kind == hap::ABILITY && usize::from(h.a) == i && h.t > 0)
        .count()
}

/// The fx of figure `i` as the page reads them from the answer.
fn fx_of(s: &State, you: usize, i: usize) -> u8 {
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(s, you as u8, &mut buf);
    wire::read_view(&buf[..n]).unwrap().fig[i].fx
}

#[test]
fn each_team_has_a_faction_of_its_own_for_the_match() {
    let mut seen = [false; faction::COUNT as usize];
    for seed in 0..60 {
        let mut s = State::new();
        s.open(seed);
        s.join_with(b"Prov", Some(setup(mode::OUT))).unwrap();
        let [a, b] = s.faction;
        assert!(
            a < faction::COUNT && b < faction::COUNT && a != b,
            "{seed}: {a} {b}"
        );
        seen[usize::from(a)] = true;
        seen[usize::from(b)] = true;
        // The same through the rounds of the match.
        s.advance(FREEZE + 200_000);
        assert_eq!(s.faction, [a, b]);
        let mut wire_buf = [0u8; wire::MAX_VIEW];
        let n = wire::write_view(&s, 0, &mut wire_buf);
        assert_eq!(wire::read_view(&wire_buf[..n]).unwrap().faction, [a, b]);
    }
    assert!(seen.iter().all(|&k| k), "every faction comes: {seen:?}");
    // Where everyone is on their own nobody is of any.
    let mut s = State::new();
    s.open(5);
    let last = MAPS.iter().position(|m| m.plays(mode::LAST)).unwrap() as u8;
    s.join_with(
        b"Prov",
        Some(Setup {
            map: last,
            ..setup(mode::LAST)
        }),
    )
    .unwrap();
    assert_eq!(s.faction, [faction::NONE; 2]);
    assert_eq!(s.faction_of(0), faction::NONE);
}

#[test]
fn a_barbarian_begins_with_more_health_and_a_cyborg_in_armour() {
    let (mut s, me, _, [foe, _]) = room(BARBARIANS, CYBORGS);
    s.start_round();
    assert_eq!(s.fig[me].hp, faction::full(BARBARIANS));
    assert!(faction::full(BARBARIANS) > FULL);
    assert_eq!((s.fig[me].armour, s.fig[me].helmet), (0, false));
    assert_eq!(s.fig[foe].hp, FULL);
    assert_eq!((s.fig[foe].armour, s.fig[foe].helmet), (FULL, true));
    // Ready when the play begins, not before.
    assert_eq!(s.fig[me].ability_ready, s.round_t0 + FREEZE);
}

#[test]
fn the_ability_waits_for_the_play_and_then_for_its_time() {
    let (mut s, me, _, _) = room(INFILTRATORS, MAGES);
    s.start_round();
    assert_eq!(s.phase, Phase::Freeze);
    ability(&mut s, me, 1);
    assert_eq!(used(&s, me), 0, "not in the freeze");
    s.advance(s.round_t0 + FREEZE + 100);
    ability(&mut s, me, 2);
    assert_eq!(used(&s, me), 1);
    assert!(s.shadowed(me));
    ability(&mut s, me, 3);
    assert_eq!(used(&s, me), 1, "not again at once");
    let ready = s.fig[me].ability_ready;
    assert_eq!(ready, s.t + faction::wait(INFILTRATORS));
    s.advance(ready);
    ability(&mut s, me, 4);
    assert_eq!(used(&s, me), 2, "again when it is ready");
}

#[test]
fn a_war_cry_makes_those_of_the_team_near_tougher_for_a_while() {
    let (mut s, me, mate, [foe, far]) = room(BARBARIANS, MAGES);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    s.place_on(mate, at(-75, 60), QUAY, 16_384);
    s.place_on(far, at(-75, 100), QUAY, 16_384);
    ability(&mut s, me, 1);
    let until = s.t + faction::lasts(BARBARIANS);
    assert_eq!(s.fig[me].tough_until, until);
    assert_eq!(s.fig[mate].tough_until, until, "eight metres off");
    assert!(s.fig[far].tough_until < s.t, "not the other team");
    assert!(fx_of(&s, foe, me) & fx::TOUGH != 0);
    assert_eq!(s.tough(me, 60), 40);
    s.advance(until);
    assert_eq!(s.tough(me, 60), 60, "over");
    assert!(fx_of(&s, foe, me) & fx::TOUGH == 0);
}

#[test]
fn a_scan_shows_the_other_team_near_and_not_far() {
    let (mut s, me, _, [near, far]) = room(CYBORGS, CHEMISTS);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    s.place_on(near, at(150, 140), QUAY, 16_384);
    s.place_on(far, at(320, -200), 0, 16_384);
    ability(&mut s, me, 1);
    assert!(fx_of(&s, me, near) & fx::SCANNED != 0, "22 m off");
    assert!(fx_of(&s, me, far) & fx::SCANNED == 0, "over 30 m off");
    s.advance(s.t + faction::lasts(CYBORGS));
    assert!(fx_of(&s, me, near) & fx::SCANNED == 0, "over");
}

#[test]
fn a_shot_ends_a_shadow() {
    let (mut s, me, _, [foe, _]) = room(INFILTRATORS, BARBARIANS);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    ability(&mut s, me, 1);
    assert!(s.shadowed(me));
    assert!(fx_of(&s, foe, me) & fx::SHADOW != 0);
    let t = s.t + 300;
    s.advance(t);
    s.input(
        me,
        Input::Shot {
            seq: 2,
            t,
            yaw: 16_384,
            pitch: 0,
            force: 0,
        },
    );
    assert!(!s.shadowed(me), "it fired");
    assert!(fx_of(&s, foe, me) & fx::SHADOW == 0);
}

#[test]
fn a_fireball_bursts_where_it_meets_something_and_leaves_a_fire() {
    let (mut s, me, _, [foe, _]) = room(MAGES, BARBARIANS);
    // On the quay, the other on it twelve metres east.
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    s.place_on(foe, at(45, 140), QUAY, 49_152);
    s.fig[me].pitch = 0;
    ability(&mut s, me, 1);
    assert!(s.nades.iter().any(|n| n.kind == nade::FIREBALL));
    s.advance(s.t + 2_000);
    assert!(s.nades.iter().all(|n| n.kind != nade::FIREBALL), "it burst");
    let bang = s
        .haps
        .iter()
        .any(|h| h.kind == hap::BANG && h.b == nade::FIREBALL);
    assert!(bang);
    assert!(s.fires.iter().any(|f| f.until > s.t), "a fire");
    assert!(s.fig[foe].hp < FULL, "it harmed the one it met");
}

#[test]
fn gas_harms_the_other_team_in_it_and_not_its_own() {
    let (mut s, me, mate, [foe, _]) = room(CHEMISTS, CYBORGS);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    ability(&mut s, me, 1);
    s.advance(s.t + 3_000);
    let c = *s
        .clouds
        .iter()
        .find(|c| c.gas && c.until > s.t)
        .expect("a cloud of gas");
    let p = (c.p.0, c.p.1);
    s.place(foe, p, 0);
    s.place_on(foe, p, c.p.2 - nade::CLOUD_UP, 0);
    s.place_on(mate, (p.0 + M / 2, p.1), c.p.2 - nade::CLOUD_UP, 0);
    let (foe_hp, mate_hp) = (s.fig[foe].hp, s.fig[mate].hp);
    s.advance(s.t + 2_000);
    assert!(s.fig[foe].hp < foe_hp, "the other team: {}", s.fig[foe].hp);
    assert_eq!(s.fig[mate].hp, mate_hp, "its own");
}

#[test]
fn fire_does_not_burn_a_chemist() {
    let (mut s, me, _, [foe, _]) = room(CHEMISTS, BARBARIANS);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    s.place_on(foe, at(-75, 130), QUAY, 16_384);
    let o = (-75 * T, 135 * T, QUAY);
    s.fires[0] = nade::Fire {
        p: o,
        t0: s.t - 2_000,
        until: s.t + 5_000,
        by: foe as u8,
        team: s.fig[foe].team,
    };
    s.fire_at = s.t;
    let (mine, theirs) = (s.fig[me].hp, s.fig[foe].hp);
    s.advance(s.t + 2_000);
    assert_eq!(s.fig[me].hp, mine, "the chemist");
    assert!(s.fig[foe].hp < theirs, "the barbarian in it burns");
}

#[test]
fn a_barbarian_s_knife_cuts_deeper() {
    let cut = |a: u8| {
        let (mut s, me, _, [foe, _]) = room(a, MAGES);
        s.place_on(me, at(-75, 140), QUAY, 16_384);
        s.place_on(foe, at(-67, 140), QUAY, 49_152);
        s.input(me, Input::Hand { seq: 1, slot: 2 });
        s.advance(s.t + 1_000);
        assert_eq!(s.fig[me].weapon(), weapons::KNIFE);
        let t = s.t;
        s.input(
            me,
            Input::Shot {
                seq: 2,
                t,
                yaw: 16_384,
                pitch: 0,
                force: 0,
            },
        );
        FULL - s.fig[foe].hp
    };
    let (plain, barbarian) = (cut(CYBORGS), cut(BARBARIANS));
    assert!(plain > 0);
    assert_eq!(
        u32::from(barbarian),
        (u32::from(plain) * u32::from(faction::BARBARIAN_KNIFE) / 1000).min(u32::from(FULL))
    );
}

/// The engine without ticks is the definition through the abilities: a
/// room of bots of every faction, run by [`State::advance`] and by
/// [`State::advance_by_ticks`], is the same room every tenth of a second
/// for a minute, and the bots use what they have.
#[test]
fn the_engine_is_the_definition_with_the_abilities() {
    for (a, b) in [
        (BARBARIANS, MAGES),
        (CHEMISTS, CYBORGS),
        (INFILTRATORS, CHEMISTS),
    ] {
        let mut slow = State::new();
        slow.open(u64::from(a) * 7 + u64::from(b));
        slow.join_with(
            b"Prov",
            Some(Setup {
                fill: true,
                bots: 2,
                ..setup(mode::OUT)
            }),
        )
        .unwrap();
        slow.faction = [a, b];
        let mut fast = slow.clone();
        let mut t = slow.t;
        let end = t + FREEZE + 60_000;
        let (mut seen, mut uses) = (slow.hap_seq, 0);
        while t < end {
            t += 100;
            slow.advance_by_ticks(t);
            fast.advance(t);
            assert_eq!(slow, fast, "at {t}");
            // (The happenings are kept a few at a time: counted as they
            // come.)
            while seen != slow.hap_seq {
                let h = slow.haps[seen as usize % crate::HAPS];
                uses += usize::from(h.kind == hap::ABILITY);
                seen = seen.wrapping_add(1);
            }
        }
        assert!(uses > 0, "{a} and {b}: the bots use their abilities");
    }
}
