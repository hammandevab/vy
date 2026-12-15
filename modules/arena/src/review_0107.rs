//! Granskning 0107 (Arena 29, grenen djungeln): what the page draws of
//! Djungeln against what the rules hold, and what it costs to build. A
//! test marked `#[ignore = "fynd N"]` fails on the branch as reviewed and
//! shows finding N of `docs/reviews/0107-djungeln.md`; the others hold on
//! it, and those that measure print what they found.

use crate::models::{self, Grid, Lay};
use crate::three::Three;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::geo::{Solid, M, STAND};
use arena_rules::maps::{look, MAPS};
use vy_sdk::m3::Model;

fn djungeln() -> usize {
    MAPS.iter().position(|m| m.name == "Djungeln").unwrap()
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

/// The crowns over the jungle's blocks (`models::canopy`) hang lower than
/// the note says ("över sex meter"): their lowest round is 0.4 m under
/// the block's top, and a tall one's trunk begins 0.5 m under it, and
/// they lean out over the trails. But no lower than the highest head a
/// figure has where it stands: on the temple's top tier, 3.6 m up, 1.8 m
/// tall. So the crowns hide nothing the rules let one see, and nothing
/// is drawn in the way of a shot between two figures standing. Printed:
/// how low they come, over the blocks and over open ground. (Green.)
#[test]
fn review_0107_the_crowns_hang_over_every_head() {
    let k = djungeln();
    let map = &MAPS[k];
    let blocks: Vec<&Solid> = map
        .solids
        .iter()
        .filter(|s| s.look == look::JUNGLE)
        .collect();
    let over_block = |x: f32, z: f32| {
        blocks.iter().any(|s| {
            metres(s.x0) <= x && x <= metres(s.x1) && metres(s.y0) <= z && z <= metres(s.y1)
        })
    };
    let top = blocks.iter().map(|s| metres(s.z1)).fold(0.0f32, f32::max);
    let (mut lowest, mut lowest_open, mut faces, mut out_far) =
        (f32::MAX, f32::MAX, 0usize, 0.0f32);
    for m in drawn(k, look::JUNGLE) {
        for t in m.indices.chunks(3) {
            let n = m.normals[usize::from(t[0])];
            // A face of a block lies flat across an axis.
            if n.iter().filter(|c| c.abs() > 0.999).count() == 1 {
                continue;
            }
            faces += 1;
            for &v in t {
                let q = m.positions[usize::from(v)];
                lowest = lowest.min(q[1]);
                if !over_block(q[0], q[2]) {
                    lowest_open = lowest_open.min(q[1]);
                    // How far out over open ground: to the nearest block.
                    let d = blocks
                        .iter()
                        .map(|s| {
                            let dx = (metres(s.x0) - q[0]).max(q[0] - metres(s.x1)).max(0.0);
                            let dz = (metres(s.y0) - q[2]).max(q[2] - metres(s.y1)).max(0.0);
                            libm::sqrtf(dx * dx + dz * dz)
                        })
                        .fold(f32::MAX, f32::min);
                    out_far = out_far.max(d);
                }
            }
        }
    }
    // The highest a figure's feet are where it stands (the temple's top
    // tier, `review_0107_where_a_figure_gets_up` in the rules), and its
    // head.
    let head = 3.6 + metres(STAND);
    std::println!(
        "the jungle's top {top:.2} m; crowns and trunks, {faces} triangles: the lowest {lowest:.2} m, \
         over open ground {lowest_open:.2} m, as far as {out_far:.2} m out from a block; the highest head {head:.2} m"
    );
    assert!(faces > 0);
    assert!(lowest_open > head, "{lowest_open} {head}");
}

/// How many frames the page takes to build Djungeln (`Three::build`, one
/// part a frame), against Varvet, the other map of the zone game, and
/// Kanalen, the map it begins on: printed. (Green.)
#[test]
fn review_0107_the_frames_to_build_the_jungle() {
    let mut rows: Vec<String> = Vec::new();
    for name in ["Kanalen", "Varvet", "Djungeln"] {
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
}

/// Water on the floor sounds as grass does (the note says so); the
/// jungle's floor too. (Green: what the page plays is printed.)
#[test]
fn review_0107_the_sound_of_the_stream() {
    let water = crate::sound::ground_of(Some(look::WATER), 9);
    let floor = crate::sound::ground_of(None, 9);
    let grass = crate::sound::ground_of(Some(look::LEAVES), 9);
    std::println!("water {water}, the jungle's floor {floor}, leaves {grass}");
    assert_eq!(water, grass);
}
