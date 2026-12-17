//! Granskning 0100 (Arena 24, grenen landminor): the rules' side of the
//! mines, tried by someone who did not write them. A test that is red on
//! the branch as reviewed is ignored and names its finding
//! (docs/reviews/0100-landminor.md).

use crate::geo::{FIGURE, M, P};
use crate::maps::{look, MAPS};
use crate::nade::{
    self, Landmine, MINE, MINES_BOUGHT, MINE_AGAIN, MINE_AHEAD, MINE_ARM, MINE_BEAT,
};
use crate::weapons;
use crate::{hap, mode, trig, wire, Input, Phase, Setup, State, FREEZE, FULL, SLOTS};

const QUAY: i32 = 50 * M / 20;
const T: i32 = M / 10;
const MINES: usize = MINE as usize;

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn kanalen(game: u8) -> Setup {
    Setup {
        mode: game,
        map: MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8,
        bots: 1,
        fill: false,
        takeover: false,
    }
}

/// As `tests24::room`: four people on Kanalen of `game`, the round on,
/// everyone at full health without a vest, along the quay; the first
/// with three mines. The first person, one of its team, two of the
/// other.
fn room(game: u8) -> (State, usize, usize, [usize; 2]) {
    let mut s = State::new();
    s.open(100);
    let me = s.join_with(b"Prov", Some(kanalen(game))).unwrap();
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
    for (k, &j) in others.iter().enumerate() {
        s.place_on(j, at(-75, 40 + 20 * k as i32), QUAY, 16_384);
    }
    s.place_on(me, at(-95, 140), QUAY, 16_384);
    (s, me, mate, foes)
}

/// Figure `i` takes a mine in hand and, once it may, lays it the way
/// `yaw` says. Where the new one lies, if one was laid.
fn lay(s: &mut State, i: usize, seq: u16, yaw: u16) -> Option<(i32, i32, i32)> {
    let before: Vec<Landmine> = s.mines.iter().copied().filter(|m| m.lies()).collect();
    s.input(
        i,
        Input::Hand {
            seq,
            slot: weapons::nade::SLOT + MINE,
        },
    );
    s.advance(s.t + MINE_AGAIN + 100);
    let t = s.t;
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
    s.mines
        .iter()
        .find(|m| m.lies() && !before.contains(m))
        .map(|m| m.p)
}

fn view(s: &State, who: usize) -> wire::World {
    let mut out = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(s, who as u8, &mut out);
    assert!(n > 0);
    wire::read_view(&out[..n]).unwrap()
}

fn apart(a: (i32, i32), b: (i32, i32)) -> f64 {
    f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1)) / f64::from(M)
}

fn walk(s: &mut State, i: usize, seq: u16, dir: u8, moving: bool) {
    let t = s.t;
    s.input(
        i,
        Input::Move {
            seq,
            t,
            dir,
            moving,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
}

/// Fynd 1. The other team's answers say when a mine was laid, and so
/// where: the laying is blanked for them, but it keeps its time and its
/// place among the happenings, and the layer's course is taken afresh
/// at that very millisecond, from where it stood, facing the way it laid
/// it. Half a metre that way is the mine, within a few centimetres.
#[test]
fn review_0100_the_other_team_cannot_tell_when_and_where_a_mine_was_laid() {
    let (mut s, me, _, foes) = room(mode::OUT);
    let p = lay(&mut s, me, 1, 16_384).expect("laid");
    let laid_at = s.t;
    s.advance(s.t + 50);
    let w = view(&s, foes[0]);
    assert_eq!(w.n_mines, 0, "the mine itself is not told");
    // What a page of the other team that reads the answer can take: a
    // happening of nothing at the moment of laying, and the figure whose
    // course began then, where it stood and the way it faced.
    let blank = w.haps[..w.n_haps]
        .iter()
        .find(|h| h.kind == 0 && h.t == laid_at);
    let layer = w
        .fig
        .iter()
        .find(|f| f.present && f.course.t == laid_at && f.hand == weapons::nade::SLOT + MINE);
    let guess = layer.map(|f| {
        let d = trig::dir(f.yaw, 0);
        let o = f.course.b.p;
        (
            o.0 + d.0 * MINE_AHEAD / trig::ONE,
            o.1 + d.1 * MINE_AHEAD / trig::ONE,
        )
    });
    let off = guess.map(|g| apart(g, (p.0, p.1)));
    assert!(
        blank.is_none() && layer.is_none(),
        "the other team's answer marks the laying (a blank happening at its ms: {}, the \
         layer's course from then: {}), and the mine is {:?} m from half a metre before it",
        blank.is_some(),
        layer.is_some(),
        off
    );
}

/// Fynd 2. A mine's happening is blanked by the team of whoever has the
/// layer's place now. When the layer leaves, its place is empty, and an
/// empty place is of the first team: to that team the laying is no
/// longer blank, and says where the mine lies.
#[test]
fn review_0100_a_mine_stays_hidden_from_the_other_team_when_its_layer_leaves() {
    let (mut s, me, _, foes) = room(mode::OUT);
    assert_eq!(s.fig[me].team, 0, "the first team looks");
    let layer = foes[0];
    s.fig[layer].nades[MINES] = MINES_BOUGHT;
    let p = lay(&mut s, layer, 1, 0).expect("laid");
    // (Since the rectification of fynd 1 nothing happens that tells of
    // the laying, and the first team stands further off than it sees.)
    let told = |s: &State| {
        let w = view(s, me);
        w.n_mines > 0 || w.haps[..w.n_haps].iter().any(|h| h.at == p)
    };
    assert!(!told(&s), "hidden while it is there");
    s.leave(layer);
    s.advance(s.t + 50);
    assert!(
        !told(&s),
        "the layer left: the other team is told of its mine at {p:?}"
    );
}

/// The thin wall of plaster across the alley on Kanalen (Arena 22), the
/// first of the two, and its floor.
fn panel(s: &State) -> crate::geo::Solid {
    *s.the_map()
        .solids
        .iter()
        .find(|w| w.look == look::PANEL && w.y1 - w.y0 == 2 * T)
        .expect("a panel across y")
}

/// Figure `i` walks up to the panel from the south (−y) at its middle and
/// stands against it: where it stands.
fn up_to_the_panel(s: &mut State, i: usize, seq: u16) -> P {
    let w = panel(s);
    let x = (w.x0 + w.x1) / 2;
    s.place_on(i, (x, w.y0 - M), w.z0, 0);
    walk(s, i, seq, 0, true);
    s.advance(s.t + 600);
    walk(s, i, seq + 1, 0, false);
    s.advance(s.t + 50);
    let b = s.fig[i].body(s.t);
    assert_eq!(b.z, w.z0, "on the alley's floor");
    assert!(
        (b.p.1 + FIGURE - w.y0).abs() < M / 50,
        "against the panel: {} m off",
        f64::from(w.y0 - b.p.1 - FIGURE) / f64::from(M)
    );
    b.p
}

/// Fynd 3. A figure that stands against a wall and faces it lays its mine
/// half a metre before its middle: a tenth of a metre into the wall,
/// whose top is too high to stand on, so on the floor under it, in the
/// wall. Here the panel of plaster on Kanalen, 0.2 m: the mine lies in it, and
/// one of the other team on the far side sets it off, and the burst,
/// from within the wall, harms nobody on either side.
#[test]
fn review_0100_a_mine_is_not_laid_inside_a_thin_wall() {
    let (mut s, me, _, foes) = room(mode::OUT);
    let w = panel(&s);
    up_to_the_panel(&mut s, me, 1);
    let p = lay(&mut s, me, 3, 0).expect("laid");
    // And then: one of the other team against the north side, across
    // from it, the layer still against the south side.
    let mut then = s.clone();
    then.place_on(foes[0], (p.0, w.y1 + FIGURE + 10), w.z0, 32_768);
    then.advance(then.t + MINE_ARM + 3 * MINE_BEAT);
    let went = !then.mines.iter().any(|m| m.lies() && m.p == p);
    assert!(
        p.1 < w.y0,
        "the mine lies {} m into the panel ({} m thick); one of the other team against its \
         other side, {} m from it, sets it off: {went}, and has {} hp left; the layer {}",
        f64::from(p.1 - w.y0) / f64::from(M),
        f64::from(w.y1 - w.y0) / f64::from(M),
        apart(then.fig[foes[0]].pos(then.t), (p.0, p.1)),
        then.fig[foes[0]].hp,
        then.fig[me].hp
    );
}

/// Fynd 3 too. A mine goes off for anyone of the other team within 0.7 m
/// of it, with nothing asked of what is between: laid against the panel
/// at an angle (on the layer's side), it goes off for one who stands on
/// the other side, and the burst, which does ask, harms nobody there.
#[test]
fn review_0100_a_mine_is_not_set_off_through_a_wall() {
    let (mut s, me, _, foes) = room(mode::OUT);
    let w = panel(&s);
    up_to_the_panel(&mut s, me, 1);
    // An eighth of a turn to the east of facing it.
    let p = lay(&mut s, me, 3, 8_192).expect("laid");
    assert!(p.1 < w.y0, "on the layer's side");
    s.place_on(me, at(-95, 140), QUAY, 16_384);
    // One of the other team against the panel on the north side, across
    // from the mine.
    s.place_on(foes[0], (p.0, w.y1 + FIGURE + 10), w.z0, 32_768);
    s.advance(s.t + MINE_ARM + 3 * MINE_BEAT);
    let lies = s.mines.iter().any(|m| m.lies() && m.p == p);
    assert!(
        lies,
        "it went off for one {} m away through the panel, who has {} of {FULL}",
        apart(s.fig[foes[0]].pos(s.t), (p.0, p.1)),
        s.fig[foes[0]].hp
    );
}

/// Fynd 7. A mine's kill is its layer's while someone of the layer's
/// team has the layer's place: after the layer has left, the newcomer in
/// that place, who is out until the next round, is given the kill and
/// its reward.
#[test]
fn review_0100_a_mine_of_one_who_left_is_not_the_newcomer_s() {
    let (mut s, me, _, foes) = room(mode::OUT);
    let layer = foes[0];
    s.fig[layer].nades[MINES] = MINES_BOUGHT;
    // (Clear of the house whose corner is at x -9.5: a figure in it lays
    // its mine where nothing reaches it since fynd 3.)
    s.place_on(layer, at(-85, 100), QUAY, 16_384);
    let p = lay(&mut s, layer, 1, 16_384).expect("laid");
    s.leave(layer);
    let new = s.join(b"Ny").unwrap();
    assert_eq!(new, layer, "the newcomer has the layer's place");
    assert!(!s.fig[new].alive, "out until the next round");
    let (kills, money) = (s.fig[new].kills, s.fig[new].money);
    s.advance(s.t + MINE_ARM);
    s.fig[me].hp = 10;
    s.place_on(me, (p.0, p.1), p.2, 0);
    s.advance(s.t + 2 * MINE_BEAT);
    assert!(!s.fig[me].alive, "put out by the mine");
    assert_eq!(
        (s.fig[new].kills, s.fig[new].money),
        (kills, money),
        "the newcomer was given the kill"
    );
}

/// Fynd 5. Twelve mines lie in a room at most, of both teams together:
/// a team that has laid twelve leaves the other none to lay, and the
/// thirteenth is not laid and stays in the hand, with nothing said (the
/// page plays the laying as it is asked for).
#[test]
fn review_0100_each_team_may_lay_its_mines() {
    let (mut s, me, _, foes) = room(mode::OUT);
    for k in 0..nade::MINES {
        s.mines[k] = Landmine {
            p: (k as i32 * M, 0, 1_000 * M),
            by: me as u8,
            team: s.fig[me].team,
            armed: s.t,
            since: s.fig[me].since,
        };
    }
    s.mine_at = s.t;
    let layer = foes[0];
    s.fig[layer].nades[MINES] = MINES_BOUGHT;
    let laid = lay(&mut s, layer, 1, 16_384);
    assert!(
        laid.is_some(),
        "with the other team's twelve lying, none is laid; {} still carried",
        s.fig[layer].nades[MINES]
    );
}

/// What a mine does, for the review's word on balance (fynd 4): under a
/// figure at full health, at its middle and at the edge of its reach,
/// with and without a vest and helmet, one mine and two laid on the same
/// spot. One alone puts nobody at full health out; two on one spot put
/// out anyone.
#[test]
fn review_0100_what_a_mine_does() {
    let mut said = Vec::new();
    for (vest, off, two) in [
        (false, 0, false),
        (true, 0, false),
        (false, 69 * M / 100, false),
        (true, 69 * M / 100, false),
        (false, 0, true),
        (true, 0, true),
    ] {
        let (mut s, me, _, foes) = room(mode::OUT);
        let p = lay(&mut s, me, 1, 16_384).expect("laid");
        if two {
            let q = lay(&mut s, me, 3, 16_384).expect("laid");
            assert_eq!(q, p, "the second on the first: the layer did not move");
        }
        s.place_on(me, at(-95, 60), QUAY, 16_384);
        s.advance(s.t + MINE_ARM);
        let foe = foes[0];
        if vest {
            s.fig[foe].armour = FULL;
            s.fig[foe].helmet = true;
        }
        s.place_on(foe, (p.0, p.1 + off), p.2, 0);
        s.advance(s.t + MINE_BEAT + 1);
        let f = &s.fig[foe];
        let left = if f.alive { f.hp } else { 0 };
        said.push(format!(
            "{} mine(s), {} m off, vest {vest}: {} hp left, armour {}",
            1 + usize::from(two),
            f64::from(off) / f64::from(M),
            left,
            f.armour
        ));
        if two {
            assert!(!f.alive, "{said:#?}");
        } else {
            assert!(f.alive && f.hp < FULL, "{said:#?}");
        }
    }
    println!("{said:#?}");
}

/// Figure `i` runs from `from` the way `dir` says for `ms`, the room
/// advanced by events; whether the mine at `p` went off.
fn run_over(
    s: &mut State,
    i: usize,
    from: P,
    z: i32,
    dir: u8,
    ms: i64,
    p: (i32, i32, i32),
) -> bool {
    s.place_on(i, from, z, u16::from(dir) << 8);
    let seq = s.fig[i].ack.wrapping_add(1);
    walk(s, i, seq, dir, true);
    s.advance(s.t + ms);
    walk(s, i, seq.wrapping_add(1), dir, false);
    !s.mines.iter().any(|m| m.lies() && m.p == p)
}

/// The beat of the mines and a figure that passes quickly: a mine is
/// looked at every 100 ms, and one who goes by fast near the edge of its
/// reach can be past it between two looks. Through its middle a figure
/// on a bike and one who runs with the knife always set it off; how
/// often near the edge is printed for the review (fynd 9).
#[test]
fn review_0100_a_bike_over_a_mine() {
    let mut said = Vec::new();
    for bike in [false, true] {
        for off in [0, 50, 60, 65, 69] {
            let mut went = 0;
            for phase in 0..10 {
                let (mut s, me, _, foes) = room(mode::OUT);
                let p = lay(&mut s, me, 1, 16_384).expect("laid");
                s.place_on(me, at(-95, 60), QUAY, 16_384);
                s.advance(s.t + MINE_ARM + phase * 10);
                let foe = foes[0];
                if bike {
                    s.fig[foe].hand = weapons::BIKE_HAND;
                }
                // From three metres west of it, eastwards, past it.
                let from = (p.0 - 3 * M, p.1 + off * M / 100);
                if run_over(&mut s, foe, from, p.2, 64, 900, p) {
                    went += 1;
                }
                assert!(
                    s.fig[foe].pos(s.t).0 > p.0 + M,
                    "past it: {}",
                    apart(s.fig[foe].pos(s.t), (p.0, p.1))
                );
            }
            said.push(format!(
                "{}, {} cm to the side: went off {went} times of 10",
                if bike { "bike" } else { "knife" },
                off
            ));
            if off == 0 {
                assert_eq!(went, 10, "{said:#?}");
            }
        }
    }
    println!("{said:#?}");
}

/// Figure-less ticks: the room advanced by events from `s` to `until`,
/// counting the ticks it runs.
fn ticks(s: &mut State, until: i64) -> u32 {
    let mut n = 0;
    while s.t < until {
        let next = s.next_event();
        if next > until {
            s.t = until;
            break;
        }
        s.t = next - 1;
        s.tick();
        n += 1;
    }
    n
}

/// What mines lying cost the room (a beat every 100 ms while one lies):
/// three minutes of a full room of bots, ten seconds at a time (what a
/// call catches up at most, `Limits::idle_ms`), and a minute of four
/// people who stand still, with twelve armed mines out of everyone's
/// reach and without. The state is the same either way; the ticks are
/// ten a second more. Printed for the review: the ticks, and the time
/// here of the dearest ten seconds and of all (the least of three runs).
#[test]
fn review_0100_mines_lying_cost_ten_ticks_a_second() {
    use std::time::{Duration, Instant};
    let mut said = Vec::new();
    for bots in [true, false] {
        let mut s = if bots {
            let mut s = State::new();
            s.open(100);
            let mut setup = kanalen(mode::OUT);
            setup.fill = true;
            s.join_with(b"Prov", Some(setup)).unwrap();
            s.advance(FREEZE + 1_000);
            s
        } else {
            room(mode::OUT).0
        };
        assert_eq!(s.phase, Phase::Play);
        // (Laid again whenever a round has begun and taken them.)
        let lay_all = |with: &mut State| {
            if with.mines.iter().all(|m| m.lies()) {
                return;
            }
            for k in 0..nade::MINES {
                with.mines[k] = Landmine {
                    p: (k as i32 * M, 0, 1_000 * M),
                    by: 0,
                    team: 0,
                    armed: with.t,
                    since: 0,
                };
            }
            with.mine_at = with.t;
        };
        let mut with = s.clone();
        let (chunks, chunk) = if bots { (18, 10_000) } else { (6, 10_000) };
        let (mut n0, mut n1) = (0, 0);
        let (mut all0, mut all1) = (Duration::ZERO, Duration::ZERO);
        let (mut dear0, mut dear1) = (Duration::ZERO, Duration::ZERO);
        for _ in 0..chunks {
            lay_all(&mut with);
            let until = s.t + chunk;
            let (mut d0, mut d1) = (Duration::MAX, Duration::MAX);
            let (mut a, mut b) = (s.clone(), with.clone());
            let (mut k0, mut k1) = (0, 0);
            for _ in 0..3 {
                a = s.clone();
                let t = Instant::now();
                k0 = ticks(&mut a, until);
                d0 = d0.min(t.elapsed());
                b = with.clone();
                let t = Instant::now();
                k1 = ticks(&mut b, until);
                d1 = d1.min(t.elapsed());
            }
            (s, with) = (a, b);
            (n0, n1) = (n0 + k0, n1 + k1);
            (all0, all1) = (all0 + d0, all1 + d1);
            if d0 > dear0 {
                (dear0, dear1) = (d0, d1);
            }
        }
        let mut same = with.clone();
        same.mines = s.mines;
        same.mine_at = s.mine_at;
        assert_eq!(same, s, "the same room");
        said.push(format!(
            "{}: {n0} ticks in {all0:?} without mines, {n1} in {all1:?} with twelve; \
             the dearest ten seconds {dear0:?} without, {dear1:?} with",
            if bots {
                "ten with bots, three minutes"
            } else {
                "four people, a minute"
            }
        ));
        assert!(
            n1 <= n0 + 10 * (chunks * chunk / 1_000) as u32 + 1,
            "{said:#?}"
        );
    }
    println!("{said:#?}");
}

/// The engine without ticks with three mines of one figure, laid at
/// different times and places, and three others walking about over and
/// past them, one of them on a bike: [`State::advance`] and
/// [`State::advance_by_ticks`] give the same room every 37 ms, and the
/// mines go off in both. (Green: what the branch's test holds for one
/// mine and one walker holds here.)
#[test]
fn review_0100_the_engine_is_the_definition_with_three_mines_and_walkers() {
    let (mut slow, me, mate, foes) = room(mode::OUT);
    slow.fig[foes[1]].hand = weapons::BIKE_HAND;
    let mut fast = slow.clone();
    let mut t = slow.t;
    let mut seq = [1u16; SLOTS];
    let mut gone = 0;
    for step in 0..300 {
        t += 37;
        for s in [&mut slow, &mut fast] {
            // Three mines laid a second and a half apart, the layer
            // walking a little between them.
            if step % 40 == 0 && step < 120 {
                s.input(
                    me,
                    Input::Hand {
                        seq: seq[me],
                        slot: weapons::nade::SLOT + MINE,
                    },
                );
            }
            if step % 40 == 20 && step < 120 {
                s.input(
                    me,
                    Input::Shot {
                        seq: seq[me] + 1,
                        t,
                        yaw: 16_384,
                        pitch: 0,
                        force: 0,
                    },
                );
            }
            if step % 40 == 25 && step < 120 {
                walk_at(s, me, seq[me] + 2, t, 64, true);
            }
            if step % 40 == 30 && step < 120 {
                walk_at(s, me, seq[me] + 3, t, 64, false);
            }
            // The others back and forth along the quay, over where the
            // mines lie.
            for (k, &j) in [mate, foes[0], foes[1]].iter().enumerate() {
                if step % (23 + 6 * k) == 0 {
                    let dir = if (step / (23 + 6 * k)) % 2 == 0 {
                        0
                    } else {
                        128
                    };
                    walk_at(s, j, seq[j], t, dir, true);
                }
            }
        }
        if step % 40 == 30 {
            seq[me] += 4;
        }
        for (k, &j) in [mate, foes[0], foes[1]].iter().enumerate() {
            if step % (23 + 6 * k) == 0 {
                seq[j] += 1;
            }
        }
        if step == 0 {
            for &j in &[mate, foes[0], foes[1]] {
                let x = -95 + 5 * j as i32;
                for s in [&mut slow, &mut fast] {
                    s.place_on(j, at(x, 120), QUAY, 0);
                }
            }
        }
        slow.advance_by_ticks(t);
        fast.advance(t);
        assert_eq!(slow, fast, "at {t}");
        gone = gone.max(
            (0..crate::HAPS)
                .filter(|&k| slow.haps[k].kind == hap::BANG)
                .count(),
        );
    }
    println!(
        "laid {}, lying {}, bangs seen {gone}",
        3 - slow.fig[me].nades[MINES],
        slow.mines.iter().filter(|m| m.lies()).count()
    );
}

fn walk_at(s: &mut State, i: usize, seq: u16, t: i64, dir: u8, moving: bool) {
    s.input(
        i,
        Input::Move {
            seq,
            t,
            dir,
            moving,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
}

/// The fullest answer with mines: as `review_0088`'s, and twelve mines
/// of the viewer's team. It is written whole, with room to spare.
#[test]
fn review_0100_the_fullest_answer_has_room_for_the_mines() {
    let mut s = State::new();
    s.open(100);
    let mut setup = kanalen(mode::OUT);
    setup.fill = true;
    let me = s.join_with(b"Prov", Some(setup)).unwrap();
    s.advance(FREEZE + 1_000);
    for f in s.fig.iter_mut().take(crate::SIDES) {
        assert!(f.present);
        f.name = [b'W'; crate::NAME];
        f.name_len = crate::NAME as u8;
        let c = &mut f.hist[usize::from(f.hist_at)];
        c.blocks.n = crate::BLOCKS as u8;
    }
    for k in 0..crate::HAPS as u8 {
        s.happened(hap::HIT, k, 1, 2, (3, 4, 5));
    }
    for (k, n) in s.nades.iter_mut().enumerate() {
        *n = nade::Nade {
            kind: nade::HE,
            id: k as u16,
            fuse: i64::MAX - 1,
            ..nade::Nade::NONE
        };
    }
    let until = s.t + 1_000;
    for c in s.clouds.iter_mut() {
        c.until = until;
    }
    for f in s.fires.iter_mut() {
        f.until = until;
    }
    for (k, d) in s.drops.iter_mut().enumerate() {
        *d = crate::drops::Drop {
            id: 1_000 + k as u16,
            weapon: weapons::RIFLE,
            mag: 30,
            spare: 90,
            by: 0,
            t: 0,
            p: (k as i32, -(k as i32), 7),
        };
    }
    let mut without = [0u8; wire::MAX_VIEW];
    let n0 = wire::write_view(&s, me as u8, &mut without);
    for k in 0..nade::MINES {
        s.mines[k] = Landmine {
            p: (k as i32, 1, 2),
            by: me as u8,
            team: s.fig[me].team,
            armed: s.t,
            since: s.fig[me].since,
        };
    }
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut buf);
    assert!(n > 0, "written whole");
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.n_mines, nade::MINES);
    println!(
        "the fullest answer on Kanalen: {n0} bytes without mines, {n} with twelve, of {}",
        wire::MAX_VIEW
    );
    assert!(n + 1_000 < wire::MAX_VIEW, "{n}");
}
