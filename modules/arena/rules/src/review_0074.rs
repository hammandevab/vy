//! Granskning 0074 (Arena 12 och 13): the bots and the weapons on the
//! new grounds, and what the page asks the ground of them.
//!
//! Written by the reviewer of PR 26, who did not write the code. A test
//! that is red on the branch as reviewed is ignored and names its finding
//! in `docs/reviews/0074-arena-ljud-banor.md`.

use crate::geo::{Struck, M, STAND, STEP};
use crate::*;

/// The maps of the last one standing: Byn and Bruket.
fn last_maps() -> Vec<(u8, &'static maps::Map)> {
    maps::for_game(mode::LAST)
        .map(|k| (k, maps::get(k)))
        .collect()
}

/// A room of the last one standing on map `k`, in play, with one person
/// and bots. Only a rifle lies, at `at`; every figure but one bot stands
/// still, the person at `away`; the bot, with nothing but its knife, is
/// put at `from`. `None` when the bot would not go for the rifle at all
/// (more than 4 m above or below it, or outside the ring a little later:
/// `bot::wanted_drop`); else whether it has the rifle within `ms`, and
/// where it is then.
fn a_bot_fetches(
    k: u8,
    at: byn::Spot,
    from: geo::P,
    away: geo::P,
    ms: i64,
) -> Option<(bool, geo::P)> {
    let mut s = State::new();
    s.open(1);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: k,
                bots: 1,
                fill: true,
                takeover: true,
            }),
        )
        .unwrap();
    assert_eq!(s.map, k);
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    if at.2 > 4 * M || s.storm.outside(s.t + ms + 5_000, (at.0, at.1)) {
        return None;
    }
    let b = (0..SLOTS).find(|&i| i != me && s.fig[i].bot).unwrap();
    s.drops = [drops::Drop::NONE; drops::DROPS];
    let w = weapons::get(weapons::RIFLE);
    s.drops[0] = drops::Drop {
        id: 1,
        weapon: weapons::RIFLE,
        mag: w.magazine,
        spare: w.spare,
        by: NOBODY,
        t: s.t,
        p: at,
    };
    for j in 0..SLOTS {
        if j != b {
            s.fig[j].mind.think_at = i64::MAX;
            s.fig[j].trigger = false;
        }
    }
    s.place(me, away, 0);
    s.place(b, from, 0);
    let start = s.t;
    while s.t < start + ms {
        let t = s.t + 100;
        s.advance(t);
        if s.fig[b].primary == weapons::RIFLE {
            return Some((true, s.fig[b].pos(s.t)));
        }
    }
    Some((false, s.fig[b].pos(s.t)))
}

/// Fynd 1. A bot of the last one standing goes for the nearest weapon it
/// wants: to the place of the map's ways nearest the weapon, and from
/// there straight to it (`bot::step_alone`). Every weapon a bot goes for
/// on Bruket is to be reached so, from open floor 8 m off on each side.
/// Two are not: the bot comes to stand outside the church's wall, or
/// beside the hall's crates, and is still there a minute later:
///
/// - the church's place by its door wall, inside (Bruket 15.0, 11.2 m):
///   the place of the ways nearest it is outside the wall, at (15.0,
///   9.0), as it was for the cottages' crates on Byn before Arena 13
///   gave them a mark inside (`Free::cottage`); on Byn the church is
///   the same and has a place inside nearer;
/// - the hall's stack of crates (Bruket −31.5, −55.0 m, 0.75 m up), 3 by
///   4 m with the weapon in its middle: out of reach from the floor (1.2
///   m along it), and no bot jumps onto anything. (The author's test of
///   reach counts a figure standing on the crates.)
///
/// From the side of the hall's machines a bot is put on top of one and
/// walks off onto the crates; from the church's sides the way leads in
/// by the door. Weapons up in the tower (more than 4 m) and outside the
/// ring are not gone for at all, and not tried. (On Byn the same holds
/// but for one place in the open in its north-west corner, from the
/// east: the same on main, and not of this branch.)
#[test]
#[ignore = "granskning 0074, fynd 1: bots on Bruket stand against the church wall and the hall's crates"]
fn review_0074_a_bot_reaches_every_weapon_it_goes_for_on_bruket() {
    let t = M / 10;
    let mut missed = Vec::new();
    let mut tried = 0;
    for (k, map) in last_maps().into_iter().filter(|m| m.1.name == "Bruket") {
        let g = map.ground();
        for (i, c) in map.loot.iter().enumerate() {
            for d in [(0, -80), (80, 0), (0, 80), (-80, 0)] {
                let from = (c.at.0 + d.0 * t, c.at.1 + d.1 * t);
                let b = g.stand(from, 0);
                if from.0.abs() > 700 * t
                    || from.1.abs() > 700 * t
                    || b.z > STEP
                    || !g.fits(from, b.z, STAND)
                {
                    continue;
                }
                let away = (
                    if c.at.0 > 0 { -660 * t } else { 660 * t },
                    if c.at.1 > 0 { -660 * t } else { 660 * t },
                );
                let Some((got, p)) = a_bot_fetches(k, c.at, from, away, 30_000) else {
                    continue;
                };
                tried += 1;
                if !got {
                    missed.push((
                        map.name,
                        i,
                        (c.at.0 / t, c.at.1 / t, c.at.2 / (M / 20)),
                        d,
                        (p.0 / t, p.1 / t),
                    ));
                }
            }
        }
    }
    assert!(tried > 120, "{tried}");
    assert!(
        missed.is_empty(),
        "weapons a bot went for and did not reach in 30 s (map, which, where in tenths \
         and twentieths, from which side, where the bot stood at the end): {missed:?}"
    );
}

/// What the page asks the ground of the new buildings (Arena 12 and
/// 13): a foot on the church's boards, on the hall's concrete and on its
/// catwalk, on a stall's paving; under the church's loft and the hall's
/// roof; and a shot into each wall. (Green.)
#[test]
fn review_0074_the_ground_tells_the_new_buildings_floors_and_walls() {
    use crate::maps::look;
    let t = M / 10;
    let z = M / 20;
    let map = |name: &str| maps::MAPS.iter().find(|m| m.name == name).unwrap();
    let bruket = map("Bruket").ground();
    let byn = map("Byn").ground();
    // Bruket's church at (180, 200) and Byn's at (-180, 520): the boards
    // in the aisle, a hand up; the loft three metres up, and under it.
    for (g, c) in [(&bruket, (180, 200)), (&byn, (-180, 520))] {
        let aisle = (c.0 * t, (c.1 - 20) * t);
        assert_eq!(g.underfoot(aisle, z), Some(look::FLOOR));
        let loft = (c.0 * t, (c.1 + 80) * t);
        assert_eq!(g.underfoot(loft, 60 * z), Some(look::FLOOR));
        assert_eq!(g.above(loft, z + STAND), Some(look::FLOOR));
        // Its west wall, a metre up between two tall windows.
        let wall = (
            i64::from((c.0 - 49) * t),
            i64::from((c.1 - 40) * t),
            i64::from(M),
        );
        assert_eq!(g.struck(wall), Struck::Solid(look::PLASTER));
    }
    // Bruket's hall at (−350, −470): its concrete, its catwalk along the
    // +x wall, its metal roof over all, and its brick.
    let floor = (-350 * t, -440 * t);
    assert_eq!(bruket.underfoot(floor, z), Some(look::CONCRETE));
    assert_eq!(bruket.above(floor, z + STAND), Some(look::METAL));
    let catwalk = (-263 * t, -440 * t);
    assert_eq!(bruket.underfoot(catwalk, 60 * z), Some(look::METAL));
    let wall = (i64::from(-449 * t), i64::from(-440 * t), i64::from(3 * M));
    assert_eq!(bruket.struck(wall), Struck::Solid(look::BRICK));
    // A stall on Byn's square stands on the paving, its cloth over it.
    let stall = (-60 * t, 57 * t);
    assert_eq!(byn.underfoot(stall, z), Some(look::PAVING));
    assert_eq!(byn.above(stall, z + STAND), Some(look::HAY));
}
