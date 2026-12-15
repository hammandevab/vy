//! Granskning 0106 (Arena 28, grenen fabriken): what the page draws of
//! Fabriken against what the rules hold, and what it costs to build. A
//! test marked `#[ignore = "fynd N"]` fails on the branch as reviewed and
//! shows finding N of `docs/reviews/0106-fabriken.md`; the others hold on
//! it, and those that measure print what they found.

use crate::models::{self, Grid, Lay};
use crate::three::Three;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::geo::{Solid, M};
use arena_rules::maps::{self, look, MAPS};
use vy_sdk::m3::Model;

fn fabriken() -> usize {
    MAPS.iter().position(|m| m.name == "Fabriken").unwrap()
}

/// The models the page makes of every solid of `l` on map `k`, all
/// their parts.
fn drawn(k: usize, l: u8) -> Vec<Model> {
    let map = &MAPS[k];
    let grid = Grid::of(map.solids, map.props);
    let w = models::look_weights(map.solids, map.props, &grid, l);
    let mut out = Vec::new();
    for part in 0..models::LOOK_PARTS as u8 {
        for m in models::solids_by(
            map.solids,
            map.props,
            &grid,
            &w,
            l,
            part,
            Lay::World { tile: 2.0 },
            map.hx,
            map.hy,
            crate::three::sun_of(map.theme),
        ) {
            out.push(m);
        }
    }
    out
}

fn metres(u: i32) -> f32 {
    u as f32 / M as f32
}

/// Of the face of solid `s` that looks along y (its long side lies along
/// x), between `lo` and `hi` metres up, the share that what is drawn of
/// it covers, looking straight across it: the faces of the models that
/// look along the page's z (the rules' y) within its box, laid on the
/// face in squares of two centimetres.
fn covered(models: &[Model], s: &Solid, lo: f32, hi: f32) -> f32 {
    let (x0, x1) = (metres(s.x0), metres(s.x1));
    let (z0, z1) = (metres(s.y0), metres(s.y1));
    const CELL: f32 = 0.02;
    let nx = ((x1 - x0) / CELL).round() as usize;
    let ny = ((hi - lo) / CELL).round() as usize;
    let mut cov = alloc::vec![false; nx * ny];
    for m in models {
        for t in m.indices.chunks(3) {
            let n = m.normals[usize::from(t[0])];
            if n[2].abs() < 0.99 {
                continue;
            }
            let p: [[f32; 3]; 3] = core::array::from_fn(|c| m.positions[usize::from(t[c])]);
            // Within the solid's box.
            if p.iter().any(|q| q[2] < z0 - 0.01 || q[2] > z1 + 0.01) {
                continue;
            }
            if p.iter().all(|q| q[0] < x0 - 0.01 || q[0] > x1 + 0.01) {
                continue;
            }
            let uv = |q: &[f32; 3]| (q[0], q[1]);
            let (a, b, c) = (uv(&p[0]), uv(&p[1]), uv(&p[2]));
            let side = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
                (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
            };
            let x_lo = a.0.min(b.0).min(c.0);
            let x_hi = a.0.max(b.0).max(c.0);
            let y_lo = a.1.min(b.1).min(c.1);
            let y_hi = a.1.max(b.1).max(c.1);
            let i0 = (((x_lo - x0) / CELL).floor().max(0.0)) as usize;
            let i1 = (((x_hi - x0) / CELL).ceil().max(0.0) as usize).min(nx);
            let j0 = (((y_lo - lo) / CELL).floor().max(0.0)) as usize;
            let j1 = (((y_hi - lo) / CELL).ceil().max(0.0) as usize).min(ny);
            for j in j0..j1 {
                for i in i0..i1 {
                    let q = (x0 + (i as f32 + 0.5) * CELL, lo + (j as f32 + 0.5) * CELL);
                    let (d0, d1, d2) = (side(a, b, q), side(b, c, q), side(c, a, q));
                    let inside = (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0)
                        || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0);
                    if inside {
                        cov[j * nx + i] = true;
                    }
                }
            }
        }
    }
    cov.iter().filter(|&&c| c).count() as f32 / cov.len().max(1) as f32
}

/// The solids of `l` on Fabriken whose long side lies along x.
fn along_x(l: u8) -> Vec<Solid> {
    MAPS[fabriken()]
        .solids
        .iter()
        .copied()
        .filter(|s| s.look == l && s.x1 - s.x0 > s.y1 - s.y0)
        .collect()
}

/// Fynd 3. The rail along a balcony is a plate a metre high in the rules,
/// which stops a pistol's shot, takes most of a rifle's and every line of
/// sight (`review_0106_the_rail_hides_no_more_than_it_shows` in the
/// rules); the page draws posts and two bars, which cover a small part of
/// it: the figure behind is seen whole. Held: what is drawn covers nine
/// tenths of the plate, as a kick plate or a solid parapet would.
#[test]
#[ignore = "fynd 3"]
fn review_0106_the_rail_drawn_covers_the_plate_the_rules_hold() {
    let k = fabriken();
    let models = drawn(k, look::RAIL);
    let rails = along_x(look::RAIL);
    assert!(!rails.is_empty());
    let mut shares = Vec::new();
    for s in &rails {
        shares.push(covered(&models, s, metres(s.z0), metres(s.z1)));
    }
    std::println!("the rails drawn cover of their plates: {shares:?}");
    assert!(shares.iter().all(|&c| c >= 0.9), "{shares:?}");
}

/// Fynd 4. A rack of goods is a block four and a half metres high and a
/// metre deep in the rules, which stops every line of sight and all but
/// the strongest shots; the page draws uprights, shelves and goods with
/// gaps between them, above the goods on each shelf and beside them at
/// the uprights. Looking straight across, at the heights where a figure
/// is (up to 1.8 m), part of each rack is open: a figure behind it is
/// seen through it, and cannot be shot, nor sees the bots it sees. Held:
/// what is drawn covers 98 % of the block's face up to 1.8 m.
#[test]
#[ignore = "fynd 4"]
fn review_0106_a_rack_drawn_hides_what_its_block_stops() {
    let k = fabriken();
    let models = drawn(k, look::RACK);
    let racks = along_x(look::RACK);
    assert_eq!(racks.len(), 12);
    let mut shares = Vec::new();
    for s in &racks {
        shares.push((
            covered(&models, s, 0.0, 1.8),
            covered(&models, s, 0.0, metres(s.z1)),
        ));
    }
    let least = shares.iter().map(|s| s.0).fold(1.0f32, f32::min);
    let mean = shares.iter().map(|s| s.0).sum::<f32>() / shares.len() as f32;
    std::println!(
        "the racks drawn cover of their faces up to 1.8 m (and to the top): {shares:?}; \
         the least {least:.3}, on the mean {mean:.3}"
    );
    assert!(least >= 0.98, "{least}");
}

/// How many frames the page takes to build Fabriken (`Three::build`, one
/// part a frame), against Kanalen, the map it begins on: printed. A room
/// on Fabriken is seen that many frames after the page knows the map,
/// once Kanalen is built. (Green.)
#[test]
fn review_0106_the_frames_to_build_the_factory() {
    let mut rows: Vec<String> = Vec::new();
    for name in ["Kanalen", "Fabriken"] {
        let k = MAPS.iter().position(|m| m.name == name).unwrap();
        let mut three = Three::new();
        let mut n = 0;
        while !three.ready(k) {
            assert!(three.build(k, false).unwrap(), "something left");
            n += 1;
            assert!(n < 1_000);
        }
        rows.push(alloc::format!("{name}: {n} frames"));
    }
    std::println!("built in: {}", rows.join(", "));
    assert!(maps::for_game(arena_rules::mode::OUT).any(|k| usize::from(k) == fabriken()));
}
