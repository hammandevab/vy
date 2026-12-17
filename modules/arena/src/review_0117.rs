//! Granskning 0117 (Arena 32, grenen racet): the page's side of the
//! race, tried by someone who did not write it. A test marked
//! `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0117-racet.md`; the others hold on it, and
//! those that measure print what they found.

use alloc::vec::Vec;

use crate::props::{self, prop_bytes, shape, NEAR_SHAPES};
use crate::three;

type Tri = [[f32; 3]; 3];

/// Shape `k`'s triangles, in metres: x and z across the prop's foot,
/// y up from the ground it stands on (as `review_0110::triangles`).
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

/// The triangles of shape `k` inside a bike's wheels, between the hub
/// and the rim, in the wheel's plane: its spokes (`res/make_props.py`,
/// `wheel`: hubs at x 0.53 and -0.52, 0.34 m up, the rim at 0.29 m).
fn spokes(k: usize) -> usize {
    let hubs = [(0.53f32, 0.34f32), (-0.52, 0.34)];
    triangles(k)
        .iter()
        .filter(|t| {
            let c: [f32; 3] = core::array::from_fn(|j| (t[0][j] + t[1][j] + t[2][j]) / 3.0);
            c[2].abs() < 0.04
                && hubs.iter().any(|h| {
                    let r = libm::sqrtf((c[0] - h.0) * (c[0] - h.0) + (c[1] - h.1) * (c[1] - h.1));
                    r > 0.08 && r < 0.26
                })
        })
        .count()
}

/// Fynd 7. In a race a bike is drawn as its far shape from 9 m
/// (`three::RACE_BIKE_FAR`), and a figure as its far one from 7 m; the
/// far shapes are made for 18 and 12 m (`props::FAR`,
/// `three::FIGURE_FAR`). A far bike's wheels are a tyre and nothing
/// else: no rim, hub or spokes. From 9 m a wheel is some fifty pixels
/// across in a window 1 280 wide, and its sixteen spokes and silver rim
/// go as a bike passes 9 m: the review drew one pack twice, 0.6 m apart.
/// The figures change little at 7 m. Held: a bike drawn as its far shape nearer than
/// the far shapes are made for keeps its spokes.
#[test]
#[ignore = "fynd 7"]
fn review_0117_a_bike_drawn_far_in_a_race_keeps_its_spokes() {
    let near = spokes(shape::BIKE_REST);
    let far = spokes(shape::BIKE_REST + NEAR_SHAPES);
    std::println!(
        "spokes' triangles near {near}, far {far}; a race draws the far bike from {} m, \
         elsewhere from {} m",
        three::RACE_BIKE_FAR,
        props::FAR
    );
    assert!(near > 0);
    assert!(
        three::RACE_BIKE_FAR >= props::FAR || far > 0,
        "the far bike from {} m has no spokes",
        three::RACE_BIKE_FAR
    );
}
