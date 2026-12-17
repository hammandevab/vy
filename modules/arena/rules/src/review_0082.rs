//! Granskning 0082 (PR #35, Arena 17): the bots' lattice in bytes against
//! the same lattice worked out in whole units, with nothing rounded and
//! nothing clamped.
//!
//! Written by the reviewer of PR 35, who did not write the code. The test
//! is green on the branch as reviewed (`docs/reviews/0082-arena-17.md`).

use crate::geo::{FIGURE, M, STAND, STEP};
use crate::maps::{Map, MAPS};
use crate::mode;
use crate::nav::Nav;

extern crate std;
use std::boxed::Box;
use std::println;
use std::vec;
use std::vec::Vec;

const WAYS: [(i64, i64); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// The ways out of every square, as `nav::Nav::build` lays them, but with
/// every height kept in the rules' own units (no fortieths, no ceiling
/// at six metres and a third), and the room over a figure's head as the
/// height of the underside itself. With `ceilings` false, the rule
/// before Arena 17: down goes anywhere.
fn exact_ways(map: &Map, ceilings: bool) -> (usize, usize, Vec<u8>, Vec<Option<i64>>) {
    let (w, h) = ((2 * map.hx / M) as usize, (2 * map.hy / M) as usize);
    let side = 2 * w + 1;
    let mut level: Vec<Option<i64>> = vec![Some(0); side * (2 * h + 1)];
    for j in 0..=2 * h {
        for i in 0..=2 * w {
            if i == 0 || j == 0 || i == 2 * w || j == 2 * h {
                level[j * side + i] = None;
            }
        }
    }
    let mut ceiling: Vec<Option<i64>> = vec![None; level.len()];
    let solids = map.solids;
    let mut order: Vec<usize> = (0..solids.len()).filter(|&k| solids[k].z0 == 0).collect();
    let mut rest: Vec<usize> = (0..solids.len()).filter(|&k| solids[k].z0 != 0).collect();
    rest.sort_by_key(|&k| solids[k].z0);
    order.extend(rest);
    let half = i64::from(M / 2);
    let f = i64::from(FIGURE);
    let range = |edge: i64, lo: i64, hi: i64, most: i64| -> (i64, i64) {
        let first = (lo - edge).div_euclid(half) + 1;
        let last = (hi - edge - 1).div_euclid(half);
        (first.max(0), last.min(most))
    };
    let (step, stand) = (i64::from(STEP), i64::from(STAND));
    let (hx, hy) = (i64::from(map.hx), i64::from(map.hy));
    for k in order {
        let s = &solids[k];
        // (A barricade not built is no wall to the ways, Arena 22.)
        if s.look == crate::maps::look::BARRICADE {
            continue;
        }
        let (z0, z1) = (i64::from(s.z0), i64::from(s.z1));
        let (i0, i1) = range(-hx, i64::from(s.x0) - f, i64::from(s.x1) + f, 2 * w as i64);
        let (j0, j1) = range(-hy, i64::from(s.y0) - f, i64::from(s.y1) + f, 2 * h as i64);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let point = j as usize * side + i as usize;
                let Some(l) = level[point] else {
                    continue;
                };
                if z1 <= l {
                    continue;
                }
                if z1 <= l + step || z0 < l + stand {
                    level[point] = Some(z1);
                } else {
                    let c = &mut ceiling[point];
                    *c = Some(c.map_or(z0, |c| c.min(z0)));
                }
            }
        }
    }
    let rise = |a: usize, b: usize| -> bool {
        let (Some(la), Some(lb)) = (level[a], level[b]) else {
            return false;
        };
        lb - la <= step && (!ceilings || ceiling[b].is_none_or(|c| c >= la.max(lb) + stand))
    };
    let mut ways = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let mid = ((2 * y + 1) * side + 2 * x + 1) as i64;
            let mut out = 0u8;
            for (k, (dx, dy)) in WAYS.into_iter().enumerate() {
                let (nx, ny) = (x as i64 + dx, y as i64 + dy);
                if nx < 0 || ny < 0 || nx >= w as i64 || ny >= h as i64 {
                    continue;
                }
                let one = (mid + dy * side as i64 + dx) as usize;
                let two = (mid + 2 * (dy * side as i64 + dx)) as usize;
                if rise(mid as usize, one) && rise(one, two) {
                    out |= 1 << k;
                }
            }
            for (k, (dx, dy)) in WAYS.into_iter().enumerate().skip(4) {
                let sx = if dx > 0 { 0 } else { 1 };
                let sy = if dy > 0 { 2 } else { 3 };
                if out & (1 << sx) == 0 || out & (1 << sy) == 0 {
                    out &= !(1 << k);
                }
            }
            ways[y * w + x] = out;
        }
    }
    let middles = (0..w * h)
        .map(|c| level[(2 * (c / w) + 1) * side + 2 * (c % w) + 1])
        .collect();
    (w, h, ways, middles)
}

/// The squares the teams can walk to from where they begin by `ways`.
fn reached(nav: &Nav, map: &Map, w: usize, ways: &[u8]) -> Vec<bool> {
    let mut reach = vec![false; ways.len()];
    let mut queue = Vec::new();
    for team in 0..2u8 {
        for j in 0..5 {
            if let Some(c) = nav.cell(map.spawn(team, j)) {
                if !reach[c] {
                    reach[c] = true;
                    queue.push(c);
                }
            }
        }
    }
    while let Some(c) = queue.pop() {
        for (way, (dx, dy)) in WAYS.into_iter().enumerate() {
            if ways[c] & (1 << way) != 0 {
                let n = (c as i64 + dy * w as i64 + dx) as usize;
                if !reach[n] {
                    reach[n] = true;
                    queue.push(n);
                }
            }
        }
    }
    reach
}

/// The heights in fortieths of a metre in a byte, up to six metres and a
/// third, lose nothing on the maps of the two teams: the squares a team
/// can walk to are the same as with the heights in whole units and
/// nothing clamped, every way out of each of them is the same, and each
/// stands where the exact lattice says. Only squares nobody walks to
/// differ (Kvarteret's roofs, over six metres and a third). Each map's
/// floor fits the lattice whole. The room over a figure's head only
/// takes ways away, and none on the maps before Arena 17 from a square a
/// team walks to.
#[test]
fn review_0082_the_lattice_in_bytes_is_the_lattice_in_units() {
    let mut nav = Box::new(Nav::new());
    let mut maps = 0;
    // (The race's track has no lattice: its bots ride the racing line,
    // Arena 32.)
    for (k, map) in MAPS
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.plays(crate::mode::RACE))
    {
        if map.plays(mode::LAST) {
            continue;
        }
        maps += 1;
        for s in map.solids {
            assert!(
                s.z0 % (M / 40) == 0 && s.z1 % (M / 40) == 0,
                "{}: {s:?} is off the fortieths",
                map.name
            );
        }
        assert!(map.solids.len() <= 512, "{}", map.name);
        nav.build_for(k as u8, map);
        let (w, h, ways, middles) = exact_ways(map, true);
        assert_eq!(
            (usize::from(nav.w), usize::from(nav.h)),
            (w, h),
            "{}",
            map.name
        );
        // The squares the teams can walk to, by the exact ways.
        let reach = reached(&nav, map, w, &ways);
        let (mut open, mut highest, mut other, mut lowest_other) = (0, 0, 0, i64::MAX);
        for c in 0..w * h {
            assert_eq!(nav.open(c), reach[c], "{}: square {c}", map.name);
            let same = (0..8).all(|way| nav.way(c, way) == (ways[c] & (1 << way) != 0));
            if reach[c] {
                assert!(
                    same,
                    "{}: square {c}, {:08b} for {:08b}",
                    map.name,
                    (0..8).fold(0u8, |b, k| b | (u8::from(nav.way(c, k)) << k)),
                    ways[c]
                );
                open += 1;
                let exact = middles[c].expect("an open square is on the floor");
                assert_eq!(i64::from(nav.height(c)), exact, "{}: square {c}", map.name);
                highest = highest.max(exact);
            } else if !same {
                other += 1;
                lowest_other = lowest_other.min(middles[c].unwrap_or(i64::MAX));
            }
        }
        // How many ways the room over a figure's head took away.
        let (_, _, before, _) = exact_ways(map, false);
        let was = reached(&nav, map, w, &before);
        let taken: u32 = (0..w * h)
            .filter(|&c| was[c])
            .map(|c| (before[c] & !ways[c]).count_ones())
            .sum();
        let lost = (0..w * h).filter(|&c| was[c] && !reach[c]).count();
        assert!((0..w * h).all(|c| !reach[c] || was[c]));
        assert_eq!(lost, 0, "{}", map.name);
        // (The maps before Kanalen, from which the rule took no way, are
        // gone since Arena 19.)
        let added: u32 = (0..w * h)
            .map(|c| (ways[c] & !before[c]).count_ones())
            .sum();
        assert_eq!(added, 0, "{}: the rule only takes ways away", map.name);
        println!(
            "{}: {w} x {h}, {open} open squares, the highest at {} cm, {taken} ways from squares walked to before taken away, {lost} squares no longer walked to; {other} squares nobody walks to with other ways, the lowest at {} cm",
            map.name,
            highest * 100 / i64::from(M),
            if other > 0 { lowest_other * 100 / i64::from(M) } else { 0 }
        );
    }
    // (Kanalen and Varvet since Arena 19; the eight maps of two teams
    // before; Gården since Arena 26, Fabriken since Arena 28,
    // Djungeln since Arena 29, and Skärgården since Arena 31.)
    assert_eq!(maps, 6);
}
