//! Granskning 0110 (Arena 31, grenen skargarden): the page's side of
//! Skärgården, its pines and its cairns drawn as piles of stones, tried
//! by someone who did not write it. A test marked `#[ignore = "fynd N"]`
//! fails on the branch as reviewed and shows finding N of
//! `docs/reviews/0110-skargarden.md`; the others hold on it, and those
//! that measure print what they found.

use alloc::vec::Vec;
use arena_rules::maps::{look, MAPS};

use crate::models;
use crate::props::{prop_bytes, shape, NEAR_SHAPES};

type Tri = [[f32; 3]; 3];

/// Shape `k`'s triangles, in metres: x and z across the prop's foot,
/// y up from the ground it stands on (`props::places`, scale one).
fn triangles(k: usize) -> Vec<Tri> {
    let b = prop_bytes(k);
    let nv = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let ni = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
    let at = |i: usize| -> [f32; 3] {
        let c = 8 + 36 * i;
        core::array::from_fn(|j| {
            f32::from_le_bytes([
                b[c + 4 * j],
                b[c + 4 * j + 1],
                b[c + 4 * j + 2],
                b[c + 4 * j + 3],
            ])
        })
    };
    let ix = 8 + 36 * nv;
    (0..ni / 3)
        .map(|t| {
            core::array::from_fn(|c| {
                let o = ix + 2 * (3 * t + c);
                at(usize::from(u16::from_le_bytes([b[o], b[o + 1]])))
            })
        })
        .collect()
}

/// Whether the ray from `o` along `d` meets triangle `t` (Möller and
/// Trumbore).
fn meets(o: [f32; 3], d: [f32; 3], t: &Tri) -> bool {
    let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-12 {
        return false;
    }
    let s = sub(o, t[0]);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && dot(e2, q) / det > 0.0
}

/// Fynd 1. The rules' cairn is a block of granite 1.5 by 1.5 m and 2.4 m
/// high, which stops figures and shots; the page draws a pile of rounded
/// stones over it. The notes say the stones fill the block to within a
/// few centimetres up to over the height of a head on the skerry (2.1
/// m). Level rays through the block a centimetre apart and every five
/// centimetres up, from the side, a sixteenth of a turn off and from the
/// corner: of the block's outline the stones leave 16, 34 and 38 % open,
/// and at the edges they stand up to 0.40, 0.56 and 0.66 m inside it,
/// most between the courses and at the top. Where they leave it open one
/// sees past the stones and is stopped by what is not drawn. Held: up to
/// 2.1 m, no edge more than 10 cm from the stones, near and far.
#[test]
#[ignore = "fynd 1"]
fn review_0110_the_cairn_s_stones_fill_its_block() {
    let mut worst: f32 = 0.0;
    for (k, which) in [(shape::CAIRN, "near"), (shape::CAIRN + NEAR_SHAPES, "far")] {
        let tris = triangles(k);
        for deg in [0.0f32, 22.5, 45.0] {
            let a = deg.to_radians();
            let (c, s) = (libm::cosf(a), libm::sinf(a));
            let (d, side) = ([c, 0.0, s], [-s, 0.0, c]);
            // How wide the block is, seen this way.
            let half = 0.75 * (c.abs() + s.abs());
            let (mut open, mut all) = (0usize, 0usize);
            let mut gaps = Vec::new();
            for h in (1..48).map(|i| i as f32 * 0.05) {
                let n = (2.0 * half / 0.01) as usize;
                let hit: Vec<bool> = (0..n)
                    .map(|i| {
                        let off = -half + 0.005 + i as f32 * 0.01;
                        let o = [-2.0 * d[0] + off * side[0], h, -2.0 * d[2] + off * side[2]];
                        tris.iter().any(|t| meets(o, d, t))
                    })
                    .collect();
                all += n;
                open += hit.iter().filter(|&&x| !x).count();
                let first = hit.iter().position(|&x| x);
                let last = hit.iter().rposition(|&x| x);
                let gap = match (first, last) {
                    (Some(f), Some(l)) => (f.max(n - 1 - l)) as f32 * 0.01,
                    _ => half,
                };
                gaps.push((h, gap));
                if h <= 2.1 {
                    worst = worst.max(gap);
                }
            }
            let most = gaps
                .iter()
                .fold((0.0f32, 0.0f32), |m, &g| if g.1 > m.1 { g } else { m });
            let low: Vec<(f32, f32)> = gaps.iter().copied().step_by(4).collect();
            std::println!(
                "{which}, {deg}° off its side: {:.0} % of the outline open; the widest gap at an \
                 edge {:.2} m, {:.2} m up; by height {low:.2?}",
                100.0 * open as f32 / all as f32,
                most.1,
                most.0,
            );
        }
    }
    assert!(
        worst <= 0.10,
        "{worst:.2} m between the block's edge and the stones"
    );
}

/// The pines' tops (`models::pine_top`) stand out of the thickets' edges
/// over the ways, but no lower than 6.15 m: higher than any head (5.8 m,
/// at the top of a jump on the ridge three metres up), so that they hide
/// nothing that the rules see, and no shot between two figures goes
/// through one. How far they lean out over the ways is printed: up to
/// about 1.3 m, where the function's comment says half a metre. (Green.)
#[test]
fn review_0110_the_pine_tops_hide_nothing_the_rules_see() {
    use crate::models::{Grid, Lay};
    let map = MAPS.iter().find(|m| m.name == "Skärgården").unwrap();
    let sun = crate::three::sun_of(map.theme);
    let grid = Grid::of(map.solids, map.props);
    let w = models::look_weights(map.solids, map.props, &grid, look::PINES);
    let pines: Vec<[f32; 4]> = map
        .solids
        .iter()
        .filter(|s| s.look == look::PINES)
        .map(|s| {
            [
                models::metres(s.x0),
                models::metres(s.y0),
                models::metres(s.x1),
                models::metres(s.y1),
            ]
        })
        .collect();
    // How far a point of the rules' floor (x, y) is from the nearest
    // thicket: nothing within one.
    let out_of = |x: f32, y: f32| {
        pines
            .iter()
            .map(|r| {
                let dx = (r[0] - x).max(x - r[2]).max(0.0);
                let dy = (r[1] - y).max(y - r[3]).max(0.0);
                libm::sqrtf(dx * dx + dy * dy)
            })
            .fold(f32::MAX, f32::min)
    };
    let (mut lowest, mut lean, mut tops) = (f32::MAX, 0.0f32, 0usize);
    for p in 0..models::LOOK_PARTS as u8 {
        let ms = models::solids_by(
            map.solids,
            map.props,
            &grid,
            &w,
            look::PINES,
            p,
            Lay::World { tile: 3.0 },
            map.hx,
            map.hy,
            sun,
        );
        for m in &ms {
            for v in &m.positions {
                // (The model's x is the rules' x, its y up and its z the
                // rules' y; the thickets' tops are at 6 m.)
                if v[1] <= 6.01 {
                    continue;
                }
                tops += 1;
                let out = out_of(v[0], v[2]);
                if out > 0.0 {
                    lowest = lowest.min(v[1]);
                    lean = lean.max(out);
                }
            }
        }
    }
    std::println!(
        "{tops} corners of the pines' tops; out over the ways as far as {lean:.2} m, no lower \
         there than {lowest:.2} m"
    );
    assert!(tops > 1000);
    assert!(lowest > 5.8, "{lowest:.2} m");
}
