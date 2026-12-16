//! Arena 30: Fjället, the mountain of the game where the last one
//! standing wins: a thicket of firs cut into ways and clearings
//! (`fjallet::FJALLET`, written by `tools/fjallet.py`), and its skis.

use crate::geo::{M, P, STAND};
use crate::maps::{Map, MAPS};
use crate::shot::{self, V};
use crate::weapons::{self, gear};
use crate::{mode, Input, Phase, Setup, State, FREEZE};

fn fjallet() -> (u8, &'static Map) {
    let k = MAPS.iter().position(|m| m.name == "Fjället").unwrap();
    (k as u8, &MAPS[k])
}

/// Where a figure stands on the ground of `map`, on a lattice `step`
/// apart, at each of the heights of its open ground (`ways::levels`).
fn places(map: &Map, step: i32) -> Vec<(P, i32)> {
    let g = map.ground();
    let mut out = Vec::new();
    let mut x = -map.hx + step / 2;
    while x < map.hx {
        let mut y = -map.hy + step / 2;
        while y < map.hy {
            for &l in crate::ways::levels(map.name) {
                let top = g.support((x, y), l + M / 4);
                if (top - l).abs() <= M / 4
                    && g.fits((x, y), top, STAND)
                    && !out.contains(&((x, y), top))
                {
                    out.push(((x, y), top));
                }
            }
            y += step;
        }
        x += step;
    }
    out
}

/// The mountain is no open field (the owner, 15 December: "alldeles för
/// öppen"): of the pairs of places every three metres on its floor,
/// plateau and summit, few are thirty metres apart or more and see each
/// other eye to eye, and fewer still of those off the piste, which is
/// open as a main street is. Its first draft had 13.5 % of all pairs so,
/// and Staden has 5.5 % (`docs/notes/arena-30.md`).
#[test]
fn the_mountain_is_closed_but_for_its_piste() {
    let (_, map) = fjallet();
    let g = map.ground();
    let at = places(map, 3 * M);
    let eye = |p: (P, i32)| -> V {
        (
            i64::from(p.0 .0),
            i64::from(p.0 .1),
            i64::from(p.1) + shot::EYE,
        )
    };
    let piste = |p: (P, i32)| p.0 .0 >= 12 * M && p.0 .0 < 24 * M;
    let far = i64::from(30 * M).pow(2);
    let (mut pairs, mut seen, mut off_pairs, mut off_seen) = (0u64, 0u64, 0u64, 0u64);
    for (i, &a) in at.iter().enumerate() {
        for &b in &at[i + 1..] {
            let off = !piste(a) && !piste(b);
            pairs += 1;
            off_pairs += u64::from(off);
            let d = i64::from(a.0 .0 - b.0 .0).pow(2) + i64::from(a.0 .1 - b.0 .1).pow(2);
            if d >= far && shot::clear(&g, eye(a), eye(b)) {
                seen += 1;
                off_seen += u64::from(off);
            }
        }
    }
    let share = 100.0 * seen as f64 / pairs as f64;
    let off_share = 100.0 * off_seen as f64 / off_pairs as f64;
    std::println!(
        "{} solids, {} places; of {pairs} pairs {seen} are thirty metres apart or more and see each \
         other ({share:.2} %), of {off_pairs} off the piste {off_seen} ({off_share:.2} %)",
        map.solids.len(),
        at.len()
    );
    assert!(at.len() > 800);
    assert!(share < 2.0, "{share}");
    assert!(off_share < 0.5, "{off_share}");
}

/// On the snow the bikes are skis (`weapons::SKIS`): when a game begins
/// on Fjället each of its pairs lies where the map says, of the two
/// paints of skis by turns, and a figure that takes a pair is on skis,
/// which go as a bike does.
#[test]
fn a_game_on_the_mountain_lays_its_skis_and_they_go_as_a_bike() {
    let (k, map) = fjallet();
    let mut s = State::new();
    s.open(30);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: k,
                bots: 1,
                fill: false,
                takeover: false,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 5_000);
    assert_eq!(s.phase, Phase::Play);
    let lying: Vec<_> = s
        .drops
        .iter()
        .copied()
        .filter(|d| d.lies() && d.weapon == gear::BIKE)
        .collect();
    assert_eq!(lying.len(), map.bikes.len());
    for (j, (d, &(x, y, _, yaw))) in lying.iter().zip(map.bikes).enumerate() {
        assert_eq!((d.p.0, d.p.1, d.mag), (x, y, yaw));
        assert_eq!(d.spare, weapons::SKIS + (j % 2) as u8);
    }
    let d = lying[0];
    s.place_on(me, (d.p.0, d.p.1), d.p.2, u16::from(d.mag) << 8);
    s.input(me, Input::Pick { seq: 1, id: d.id });
    let hand = s.fig[me].hand;
    assert!(weapons::rides(hand) && weapons::skis(hand), "{hand}");
    assert!(s.fig[me].riding());
    assert_eq!(s.fig[me].weapon(), weapons::BIKE);
    // Off the snow a bike is no pair of skis.
    for paint in 0..weapons::SKIS {
        assert!(!weapons::skis(weapons::BIKE_HAND + paint));
    }
}

/// The last ring, six metres, falls where a figure has room to stand
/// (granskning 0108, fynd 4): of two thousand plans on Fjället, where the
/// ring once fell in the firs, it always has a place of the ground to
/// stand on now; on Staden, which has room everywhere, every plan is as
/// it was.
#[test]
fn the_last_ring_falls_where_there_is_room_to_stand() {
    use crate::storm::{Storm, PHASES, RADIUS};
    for name in ["Fjället", "Staden"] {
        let k = MAPS.iter().position(|m| m.name == name).unwrap();
        let map = &MAPS[k];
        let g = map.ground();
        let levels = crate::ways::levels(name);
        let stands = |p: P| {
            levels
                .iter()
                .any(|&l| crate::ways::on_level(&g, p, l).is_some())
        };
        let ways = crate::ways::of(k as u8);
        let (mut moved, mut empty) = (0, 0);
        for c in 0..2_000u64 {
            let plan = Storm::plan(0, map.hx, crate::mix(c ^ 0xF1E1));
            let kept = plan.with_room(stands, ways.at.iter().map(|s| (s.0, s.1)));
            moved += usize::from(kept != plan);
            let (mid, r) = (kept.c[PHASES - 1], RADIUS[PHASES - 1] / M);
            let room = (-r..=r).any(|i| {
                (-r..=r).any(|j| i * i + j * j <= r * r && stands((mid.0 + i * M, mid.1 + j * M)))
            });
            empty += usize::from(!room);
            // Still inside the ring before it, and the last middle with it.
            let before = kept.c[PHASES - 2];
            let reach = i64::from(RADIUS[PHASES - 2] - RADIUS[PHASES - 1]);
            assert!(crate::geo::dist2(mid, before) <= reach * reach);
        }
        std::println!("{name}: of 2000 plans {moved} moved, {empty} with no room");
        assert_eq!(empty, 0, "{name}");
        if name == "Staden" {
            assert_eq!(moved, 0);
        }
    }
}
