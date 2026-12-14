//! Granskning 0087 (PR #42, staden): Arena 18's town, Staden, in the
//! rules: its limits (`byn::MOST`, `geo::SET_WORDS`), its two levels and
//! what the bots make of them.
//!
//! Written by the reviewer of PR 42, who did not write the code. A test
//! marked `#[ignore = "granskning 0087, fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0087-staden.md`; the
//! others held on it, and hold what the review found to be right.

use crate::byn::{self, Spot};
use crate::geo::M;
use crate::{maps, mode, ways, Setup, State, SLOTS};

/// No map has more solids than the set of a shot's solids holds
/// (`geo::SET_WORDS`): a shot or a look on any of them asks only the
/// solids along its way (`Ground::set_along` gives a set), Staden too,
/// and its marks and props are within `byn::MARKS` and `byn::PROPS`.
#[test]
fn review_0087_every_map_s_solids_fit_in_a_shot_s_set() {
    for map in maps::MAPS.iter() {
        assert!(
            map.solids.len() <= 64 * crate::geo::SET_WORDS,
            "{}: {}",
            map.name,
            map.solids.len()
        );
        let g = map.ground();
        assert!(
            g.set_along((0, 0), (M as i64, M as i64)).is_some(),
            "{}",
            map.name
        );
    }
    let staden = byn::free_of("Staden").unwrap();
    assert!(staden.solids().len() <= byn::MOST);
    assert!(staden.marks().len() <= byn::MARKS);
    assert!(staden.props().len() <= byn::PROPS);
    std::println!(
        "Staden: {} solids of {}, {} marks of {}, {} props of {}, {} places of the ways of {}, {} weapons ({} good)",
        staden.solids().len(),
        byn::MOST,
        staden.marks().len(),
        byn::MARKS,
        staden.props().len(),
        byn::PROPS,
        ways::of(map_of("Staden")).len(),
        ways::MOST,
        staden.loot().len(),
        staden.loot().iter().filter(|c| c.good).count()
    );
}

fn map_of(name: &str) -> u8 {
    maps::MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

/// Bots on Staden go between its two levels: of those who wake on the
/// floor some are later on the height 3.5 m up (by the stair, a ramp,
/// the footbridge's stair or the yard's), and of those who wake on the
/// height some come down (`ways::levels`, Arena 18). Eight games of
/// bots, two minutes each.
#[test]
fn review_0087_bots_on_staden_go_up_to_the_height_and_down_from_it() {
    let k = map_of("Staden");
    let height = crate::staden::HEIGHT * byn::Z;
    let edge = 140 * byn::T;
    let (mut up, mut down) = (0, 0);
    // (Eight games since Arena 19: a place before each table with
    // something on it changed the bots' ways, and in the first three
    // none went up; in eight five did.)
    for seed in 0..8u64 {
        let mut s = State::new();
        s.open(seed);
        s.join_with(
            b"Ett",
            Some(Setup {
                mode: mode::LAST,
                map: k,
                bots: 1,
                fill: true,
                takeover: true,
            }),
        )
        .unwrap();
        let mut woke: [Option<bool>; SLOTS] = [None; SLOTS];
        let mut now = 0;
        while now < 120_000 {
            now += 250;
            s.advance(now);
            for (i, f) in s.fig.iter().enumerate() {
                if !f.present || !f.alive || !f.bot {
                    continue;
                }
                let b = f.body(now);
                // On the height: north of its edge and on its ground or
                // what stands on it.
                let high = b.p.1 > edge && b.z >= height - M / 2 && !b.air;
                let low = b.z < M && !b.air;
                match woke[i] {
                    None if high || low => woke[i] = Some(high),
                    Some(false) if high => {
                        up += 1;
                        woke[i] = Some(true);
                    }
                    Some(true) if low && b.p.1 < edge => {
                        down += 1;
                        woke[i] = Some(false);
                    }
                    _ => {}
                }
            }
        }
    }
    std::println!("up {up}, down {down}");
    assert!(up > 0 && down > 0, "up {up}, down {down}");
}

/// The places of the ways on one level are not thinned by the marks of
/// the other: `ways::places` leaves out a place of the lattice within a
/// metre and a half of a mark along the floor, whatever the heights,
/// so a mark in the tunnel or on the stair takes the places over it on
/// the height. Counted, not held: what is left still leads everywhere
/// (`every_place_of_byn_leads_to_every_other`).
#[test]
fn review_0087_how_many_places_a_mark_of_the_other_level_takes() {
    let k = map_of("Staden");
    let map = maps::get(k);
    let ground = map.ground();
    let marks = byn::free_of("Staden").unwrap().marks();
    let mut taken = 0;
    for p in ways::lattice(map.hx) {
        for &z in ways::levels(map.name) {
            let Some(s) = ways::on_level(&ground, p, z) else {
                continue;
            };
            let near = |m: &Spot| {
                crate::geo::dist2((m.0, m.1), (s.0, s.1)) <= i64::from(15 * M / 10).pow(2)
            };
            let same = marks.iter().any(|m| near(m) && (m.2 - s.2).abs() < 2 * M);
            let other = marks.iter().any(near);
            if other && !same {
                taken += 1;
            }
        }
    }
    std::println!("places taken by a mark of another level: {taken}");
    assert!(taken < 40, "{taken}");
}
