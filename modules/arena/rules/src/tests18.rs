//! Arena 18: the grenade launcher and its rounds, and the smoke that
//! goes off where it lies.

use crate::geo::M;
use crate::nade::{self, Nade};
use crate::{hap, shot, weapons, Hap, Input, Setup, State, FREEZE, HAPS};

/// A room of two on the first map, in play, nobody else in it.
fn two() -> (State, usize, usize) {
    let mut s = State::new();
    s.open(8);
    let setup = Setup {
        map: 0,
        fill: false,
        ..Setup::DEFAULT
    };
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let b = s.join(b"Tva").unwrap();
    s.advance(FREEZE + 500);
    (s, a, b)
}

fn last(s: &State, kind: u8) -> Option<Hap> {
    (0..HAPS as u32)
        .map(|k| s.haps[s.hap_seq.wrapping_sub(k + 1) as usize % HAPS])
        .take(s.hap_seq.min(HAPS as u32) as usize)
        .find(|h| h.kind == kind)
}

/// A launcher's round of `by`'s at `p`, flying at `v`.
fn round(s: &mut State, by: usize, p: (i32, i32, i32), v: (i32, i32, i32)) {
    s.nades[0] = Nade {
        kind: nade::SHELL,
        by: by as u8,
        team: s.fig[by].team,
        id: 7,
        p,
        v,
        step_at: s.t + nade::BEAT,
        fuse: s.t + nade::SHELL_LIFE,
    };
}

/// The launcher is a long weapon of four rounds, for 3 200; its rounds
/// are no kind of grenade a figure carries (`nade::KINDS` stays four).
#[test]
fn the_launcher_is_a_long_weapon_of_four_rounds() {
    let w = weapons::get(weapons::LAUNCHER);
    assert_eq!(w.name, "Granatkastare");
    assert_eq!(
        (w.slot, w.price, w.magazine),
        (weapons::Slot::Primary, 3_200, 4)
    );
    // (Sixteen since the factions' own, Arena 25.)
    assert_eq!(weapons::WEAPONS.len(), 16);
    assert!(usize::from(nade::SHELL) >= nade::KINDS);
}

/// Fired, the launcher puts a round in the air along the aim, from
/// before the eye, at `SHELL_SPEED`, takes a round from the drum, and is
/// heard as a shot that meets nothing.
#[test]
fn a_launcher_fires_a_round_that_flies() {
    let (mut s, a, _) = two();
    s.fig[a].primary = weapons::LAUNCHER;
    s.fig[a].mag[0] = 4;
    s.fig[a].hand = 0;
    s.fig[a].ready = s.t;
    s.fig[a].next_shot = s.t;
    let t = s.t;
    s.input(
        a,
        Input::Shot {
            seq: 1,
            t,
            yaw: 0,
            pitch: 1_000,
            force: 0,
        },
    );
    let n = s
        .nades
        .iter()
        .find(|n| n.kind == nade::SHELL)
        .copied()
        .expect("a round in the air");
    assert_eq!(n.by, a as u8);
    assert_eq!(s.fig[a].mag[0], 3);
    let speed = ((i64::from(n.v.0).pow(2) + i64::from(n.v.1).pow(2) + i64::from(n.v.2).pow(2))
        as f64)
        .sqrt();
    assert!(
        (speed - f64::from(nade::SHELL_SPEED)).abs() < 20.0,
        "{speed}"
    );
    assert!(n.v.2 > 0, "up a little, as aimed: {n:?}");
    let h = last(&s, hap::SHOT).expect("heard");
    assert_eq!((h.a, h.b, h.c), (a as u8, crate::NOBODY, weapons::LAUNCHER));
}

/// A round bursts on the first figure it meets, there, and harms as a
/// grenade's burst does: the figure it struck most.
#[test]
fn a_round_bursts_on_the_figure_it_meets() {
    let (mut s, a, b) = two();
    let chest = shot::chest_of(&s.fig[b].body(s.t));
    // Two metres over its head, falling onto it.
    let p = (chest.0 as i32, chest.1 as i32, chest.2 as i32 + 2 * M);
    round(&mut s, a, p, (0, 0, -nade::SHELL_SPEED));
    let t = s.t;
    s.advance(t + 200);
    let h = last(&s, hap::BANG).expect("it burst");
    assert_eq!((h.a, h.b), (a as u8, nade::SHELL));
    assert!(s.nades.iter().all(|n| n.kind == nade::FREE));
    // Where it met the figure: above its chest, by its head.
    assert!(
        (h.at.0 - p.0).abs() < M / 4 && (h.at.1 - p.1).abs() < M / 4,
        "{h:?}"
    );
    assert!(h.at.2 > chest.2 as i32 && h.at.2 < p.2, "{h:?}");
    assert!(s.fig[b].hp < 40, "hp {}", s.fig[b].hp);
}

/// A round that meets the floor bursts there, and not where it bounces
/// to.
#[test]
fn a_round_bursts_where_it_meets_the_floor() {
    let (mut s, a, b) = two();
    let at = s.fig[b].pos(s.t);
    let p = (at.0 + M, at.1, 3 * M / 2);
    round(&mut s, a, p, (0, 0, -nade::SHELL_SPEED));
    let t = s.t;
    s.advance(t + 200);
    let h = last(&s, hap::BANG).expect("it burst");
    assert_eq!(h.b, nade::SHELL);
    assert!(h.at.2 <= nade::R + M / 20, "on the floor: {h:?}");
    assert!(
        (h.at.0 - p.0).abs() < M / 20 && (h.at.1 - p.1).abs() < M / 20,
        "{h:?}"
    );
    // The figure a metre off is harmed.
    assert!(s.fig[b].hp < 100);
}

/// A round passes its own shooter in its first `SHELL_SAFE`: fired from
/// inside the shooter's body, it does not burst in its face.
#[test]
fn a_round_passes_its_shooter_at_first() {
    let (mut s, a, _) = two();
    let eye = shot::eye_of(&s.fig[a].body(s.t));
    round(
        &mut s,
        a,
        (eye.0 as i32, eye.1 as i32, eye.2 as i32),
        (0, nade::SHELL_SPEED, 300),
    );
    let t = s.t;
    s.advance(t + nade::BEAT);
    assert!(
        s.nades.iter().any(|n| n.kind == nade::SHELL),
        "still flying past its shooter"
    );
}

/// Staden's props (`maps::Prop`): the solids of each of its trees, cars,
/// its bus and its van, planters and hedges, as many as its kind is made
/// of and of the looks it is made of, and no other map has any. A car,
/// the bus and the van are painted as the look of their body.
#[test]
fn staden_s_props_are_its_trees_and_vehicles() {
    use crate::maps::{look, prop, MAPS};
    // (Skärgården's, Arena 31, are its cairns: `tests31`.)
    for map in MAPS
        .iter()
        .filter(|m| !["Staden", "Fjället", "Skärgården"].contains(&m.name))
    {
        assert!(map.props.is_empty(), "{}", map.name);
    }
    // (Fjället's, Arena 30, are its firs and the cars by the valley
    // station, made as Staden's.)
    let fjallet = MAPS.iter().find(|m| m.name == "Fjället").unwrap();
    assert!(!fjallet.props.is_empty());
    for p in fjallet.props {
        let first = usize::from(p.first);
        let looks: Vec<u8> = fjallet.solids[first..first + usize::from(p.solids)]
            .iter()
            .map(|s| s.look)
            .collect();
        let want: &[u8] = match p.kind {
            prop::TREE => &[look::WOOD, look::LEAVES, look::LEAVES],
            prop::CAR => &[p.tint, look::METAL, look::METAL, look::ROCK],
            k => panic!("kind {k}"),
        };
        assert_eq!(looks, want, "{p:?}");
    }
    assert!(fjallet.loot.len() + 2 <= crate::drops::DROPS);
    let map = MAPS.iter().find(|m| m.name == "Staden").unwrap();
    let mut kinds = [0usize; prop::KINDS];
    let mut end = 0;
    for p in map.props {
        let first = usize::from(p.first);
        assert!(first >= end, "props in order and apart: {p:?}");
        end = first + usize::from(p.solids);
        assert!(end <= map.solids.len());
        let looks: Vec<u8> = map.solids[first..end].iter().map(|s| s.look).collect();
        let want: &[u8] = match p.kind {
            prop::TREE => &[look::WOOD, look::LEAVES, look::LEAVES],
            prop::CAR => &[p.tint, look::METAL, look::METAL, look::ROCK],
            prop::BUS => &[look::CONTAINER_GREEN, look::METAL, look::ROCK],
            prop::VAN => &[p.tint, look::METAL, look::ROCK],
            prop::PLANTER => &[look::CONCRETE, look::LEAVES],
            prop::HEDGE => &[look::LEAVES],
            k => panic!("kind {k}"),
        };
        assert_eq!(looks, want, "{p:?}");
        kinds[usize::from(p.kind)] += 1;
    }
    // (Every kind but the archipelago's cairns, Arena 31.)
    assert!(
        kinds[..usize::from(prop::CAIRN)].iter().all(|&n| n > 0),
        "{kinds:?}"
    );
    assert!(kinds[usize::from(prop::CAR)] >= 10, "{kinds:?}");
    // Every leaf of the town is a prop's.
    for (i, s) in map.solids.iter().enumerate() {
        if s.look == look::LEAVES {
            assert!(map.props.iter().any(|p| {
                let first = usize::from(p.first);
                (first..first + usize::from(p.solids)).contains(&i)
            }));
        }
    }
    // Its weapons fit in the room's drops with room to spare for those
    // dropped, as Byn's do.
    assert!(map.loot.len() + 2 <= crate::drops::DROPS);
}
