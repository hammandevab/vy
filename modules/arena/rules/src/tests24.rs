//! Arena 24: mines, laid on the floor before the feet, that burst under
//! one of the other team.

use crate::geo::{M, P};
use crate::maps::MAPS;
use crate::nade::{MINE, MINES_BOUGHT, MINE_AHEAD, MINE_ARM, MINE_BEAT, MINE_SEEN};
use crate::weapons::{self, gear};
use crate::{hap, mode, wire, Input, Phase, Setup, State, FREEZE, FULL, SLOTS};

/// The quay of Kanalen by the north bridge, 2.5 m up, and a tenth of a
/// metre as the maps are written.
const QUAY: i32 = 50 * M / 20;
const T: i32 = M / 10;
const MINES: usize = MINE as usize;

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn setup(game: u8) -> Setup {
    let map = if game == mode::LAST {
        "Staden"
    } else {
        "Kanalen"
    };
    Setup {
        mode: game,
        map: MAPS.iter().position(|m| m.name == map).unwrap() as u8,
        bots: 1,
        fill: false,
        takeover: false,
    }
}

/// A room on Kanalen of `game` (on Staden for the last one standing) with
/// four people and no bots, the round on: the first person, one of its team and two of the other (where
/// everyone is on their own, the three others), each at full health and
/// without a vest, the first with three mines.
fn room(game: u8) -> (State, usize, usize, [usize; 2]) {
    let mut s = State::new();
    s.open(24);
    let me = s.join_with(b"Prov", Some(setup(game))).unwrap();
    for name in [b"Bo", b"Cy", b"Di"] {
        s.join(name).unwrap();
    }
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    for f in s.fig.iter_mut() {
        f.hp = FULL;
        f.armour = 0;
        f.helmet = false;
    }
    s.fig[me].nades[MINES] = MINES_BOUGHT;
    let team = s.fig[me].team;
    let others: Vec<usize> = (0..SLOTS)
        .filter(|&j| j != me && s.fig[j].present)
        .collect();
    let mate = others
        .iter()
        .copied()
        .find(|&j| s.fig[j].team == team)
        .unwrap_or(others[0]);
    let mut foes = others.iter().copied().filter(|&j| j != mate);
    let foes = [foes.next().unwrap(), foes.next().unwrap()];
    // Everyone else well away along the quay.
    for (k, &j) in others.iter().enumerate() {
        s.place_on(j, at(-75, 40 + 20 * k as i32), QUAY, 16_384);
    }
    s.place_on(me, at(-95, 140), QUAY, 16_384);
    (s, me, mate, foes)
}

/// Figure `i` takes a mine in hand and lays it the way it faces: where
/// it lies.
fn lay(s: &mut State, i: usize, seq: u16) -> (i32, i32, i32) {
    let before = s.mines.iter().filter(|m| m.lies()).count();
    s.input(
        i,
        Input::Hand {
            seq,
            slot: weapons::nade::SLOT + MINE,
        },
    );
    // (The next mine is in hand `MINE_AGAIN` after one is laid.)
    s.advance(s.t + crate::nade::MINE_AGAIN + 100);
    let (t, yaw) = (s.t, s.fig[i].yaw);
    s.input(
        i,
        Input::Shot {
            seq: seq + 1,
            t,
            yaw,
            pitch: 0,
            force: 0,
        },
    );
    let laid: Vec<_> = s.mines.iter().filter(|m| m.lies()).collect();
    assert_eq!(laid.len(), before + 1, "a mine is laid");
    let m = *laid.iter().max_by_key(|m| m.armed).unwrap();
    assert_eq!(m.armed, t + MINE_ARM);
    m.p
}

/// Whether a mine lies at `p`.
fn lies_at(s: &State, p: (i32, i32, i32)) -> bool {
    s.mines.iter().any(|m| m.lies() && m.p == p)
}

/// Three mines are bought at once for 3 000, and no more until they are
/// laid; each is laid half a metre before the feet, and the next is in
/// hand a moment after; after the third, the weapon.
#[test]
fn three_mines_are_bought_together_and_laid_one_by_one() {
    let mut s = State::new();
    s.open(24);
    let me = s.join_with(b"Prov", Some(setup(mode::OUT))).unwrap();
    s.fig[me].money = 4_000;
    assert!(s.may_buy(me));
    s.input(
        me,
        Input::Buy {
            seq: 1,
            item: gear::NADE + MINE,
        },
    );
    assert_eq!(s.fig[me].nades[MINES], MINES_BOUGHT);
    assert_eq!(s.fig[me].money, 1_000);
    s.fig[me].money = 4_000;
    s.input(
        me,
        Input::Buy {
            seq: 2,
            item: gear::NADE + MINE,
        },
    );
    assert_eq!(s.fig[me].money, 4_000, "not while it has mines");

    let (mut s, me, _, _) = room(mode::OUT);
    for k in 0..3u16 {
        let p = lay(&mut s, me, 10 + 2 * k);
        let b = s.fig[me].body(s.t);
        let d = (f64::from(p.0 - b.p.0)).hypot(f64::from(p.1 - b.p.1));
        assert!((d - f64::from(MINE_AHEAD)).abs() < f64::from(M / 20), "{d}");
        assert_eq!(p.2, QUAY, "on the quay");
        assert_eq!(s.fig[me].nades[MINES], 2 - k as u8);
    }
    assert_eq!(s.fig[me].hand, s.fig[me].armed_hand(), "the weapon again");
    assert_eq!(s.mines.iter().filter(|m| m.lies()).count(), 3);
}

/// An armed mine bursts under one of the other team who steps on it, as
/// a bursting grenade, and harms it much; not under one of its own team,
/// nor under anyone before it is armed.
#[test]
fn a_mine_bursts_under_one_of_the_other_team_once_it_is_armed() {
    let (mut s, me, mate, foes) = room(mode::OUT);
    let p = lay(&mut s, me, 1);
    s.place_on(me, at(-95, 60), QUAY, 16_384);
    // Before it is armed, one of the other team on it: nothing.
    s.place_on(foes[0], (p.0, p.1), p.2, 0);
    s.advance(s.t + MINE_ARM / 2);
    assert!(lies_at(&s, p), "not yet armed");
    s.place_on(foes[0], at(-75, 40), QUAY, 0);
    s.advance(s.t + MINE_ARM);
    // One of its own team on it: nothing.
    s.place_on(mate, (p.0, p.1), p.2, 0);
    s.advance(s.t + 5 * MINE_BEAT);
    assert!(lies_at(&s, p), "under its own team");
    assert_eq!(s.fig[mate].hp, FULL);
    s.place_on(mate, at(-75, 80), QUAY, 0);
    s.advance(s.t + MINE_BEAT);
    // One of the other team steps on it.
    let seen = s.hap_seq;
    s.place_on(foes[1], (p.0 + M / 4, p.1), p.2, 0);
    s.advance(s.t + 2 * MINE_BEAT);
    assert!(!lies_at(&s, p), "it went off");
    let f = &s.fig[foes[1]];
    assert!(!f.alive || f.hp < FULL - 60, "{} hp", f.hp);
    let bang = (seen..s.hap_seq)
        .map(|k| s.haps[k as usize % crate::HAPS])
        .find(|h| h.kind == hap::BANG)
        .expect("a bang");
    assert_eq!((bang.a, bang.b, bang.at), (me as u8, crate::nade::HE, p));
}

/// Where everyone is on their own, the one who laid it does not set it
/// off; anyone else does.
#[test]
fn where_everyone_is_on_their_own_a_mine_bursts_under_anyone_but_its_own() {
    let (mut s, me, _, foes) = room(mode::LAST);
    // (In Staden's main street.)
    assert_eq!(s.the_map().name, "Staden");
    s.place_on(me, at(-575, 10), 0, 16_384);
    let p = lay(&mut s, me, 1);
    s.advance(s.t + MINE_ARM + MINE_BEAT);
    s.place_on(me, (p.0, p.1), p.2, 0);
    s.advance(s.t + 5 * MINE_BEAT);
    assert!(lies_at(&s, p), "not under its own");
    s.place_on(me, at(-575, 60), 0, 0);
    s.place_on(foes[0], (p.0, p.1), p.2, 0);
    s.advance(s.t + 2 * MINE_BEAT);
    assert!(!lies_at(&s, p), "under another");
}

/// The page of its team is told of a mine, where it lies and when it is
/// armed; the other team's is not, so that nobody sees one by reading
/// the room's answers, but where one of it stands within `MINE_SEEN`
/// (granskning 0100, fynd 4). Nothing happens that tells of the laying
/// (fynd 1). The player's own view says how many it carries.
#[test]
fn a_mine_is_known_to_its_team_only() {
    let (mut s, me, mate, foes) = room(mode::OUT);
    let p = lay(&mut s, me, 1);
    let mut out = [0u8; wire::MAX_VIEW];
    let seen = |s: &State, who: usize, out: &mut [u8]| {
        let n = wire::write_view(s, who as u8, out);
        let w = wire::read_view(&out[..n]).unwrap();
        (w.n_mines, w.mines[0], w.mine.nades[MINES])
    };
    let (n, m, carried) = seen(&s, me, &mut out);
    assert_eq!((n, m.p, m.by, carried), (1, p, me as u8, 2));
    assert_eq!(m.armed, s.mines.iter().find(|m| m.lies()).unwrap().armed);
    assert_eq!(seen(&s, mate, &mut out).0, 1, "its team");
    for f in foes {
        assert_eq!(seen(&s, f, &mut out).0, 0, "not the other team");
        let n = wire::write_view(&s, f as u8, &mut out);
        let w = wire::read_view(&out[..n]).unwrap();
        assert!(w.haps[..w.n_haps].iter().all(|h| h.at != p));
    }
    // One of the other team two metres off sees it, and one a little
    // further does not.
    let foe = foes[0];
    s.place_on(foe, (p.0 + MINE_SEEN, p.1), p.2, 0);
    let (n, m, _) = seen(&s, foe, &mut out);
    assert_eq!((n, m.p, m.team), (1, p, s.fig[me].team));
    s.place_on(foe, (p.0 + MINE_SEEN + M / 10, p.1), p.2, 0);
    assert_eq!(seen(&s, foe, &mut out).0, 0);
}

/// The mines lying are gone when the next round begins.
#[test]
fn the_mines_are_gone_at_the_next_round() {
    let (mut s, me, _, _) = room(mode::OUT);
    lay(&mut s, me, 1);
    let round = s.round;
    s.start_round();
    assert_ne!(s.round, round);
    assert!(s.mines.iter().all(|m| !m.lies()));
    assert_eq!(s.mine_at, i64::MAX);
}

/// The engine without ticks is the definition with mines: a room where a
/// mine is laid and one of the other team walks over it, run by
/// [`State::advance`] and by [`State::advance_by_ticks`], is the same
/// room every 50 ms, and the mine goes off in both.
#[test]
fn the_engine_is_the_definition_with_mines() {
    let (mut slow, me, _, foes) = room(mode::OUT);
    let p = lay(&mut slow, me, 1);
    slow.place_on(me, at(-95, 60), QUAY, 16_384);
    // One of the other team two metres east of it, to walk west over it
    // once it is armed.
    slow.place_on(foes[0], (p.0 + 2 * M, p.1), p.2, 49_152);
    let mut fast = slow.clone();
    let t0 = slow.t;
    let go = t0 + MINE_ARM + 200;
    let mut t = t0;
    while t < t0 + MINE_ARM + 3_000 {
        t += 50;
        if t == go {
            for s in [&mut slow, &mut fast] {
                s.input(
                    foes[0],
                    Input::Move {
                        seq: 1,
                        t,
                        dir: 192,
                        moving: true,
                        walking: false,
                        duck: false,
                        jump: false,
                        sprint: false,
                        slide: false,
                    },
                );
            }
        }
        slow.advance_by_ticks(t);
        fast.advance(t);
        assert_eq!(slow, fast, "at {t}");
    }
    assert!(
        !lies_at(&slow, p),
        "it went off under the one who walked over it"
    );
}
