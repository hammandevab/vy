//! What is made cheaper gives the same bits as what it was before.

use crate::m3::{Instance, Model, RawModel, TrailPoint};
use crate::{math, sight};
use core::mem::{offset_of, size_of};

fn lot(seed: &mut u32) -> u32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    *seed
}

/// What tests and tools work out is what a page's instruction gives: the
/// nearest f32. Here the machine's own stands in for the instruction.
#[test]
fn the_two_roots_are_one() {
    let mut seed = 7;
    for _ in 0..2_000_000 {
        let v = f32::from_bits(lot(&mut seed) & 0x7FFF_FFFF);
        let (a, b) = (math::worked_out(v), v.sqrt());
        assert!(
            a.to_bits() == b.to_bits() || v.is_nan(),
            "{v:e}: {a:e} {b:e}"
        );
        assert_eq!(math::sqrt(v).is_nan(), v.is_nan());
    }
    for v in [0.0, -0.0, 1.0, f32::MIN_POSITIVE, 1e-45, f32::MAX] {
        assert_eq!(math::sqrt(v).to_bits(), v.sqrt().to_bits(), "{v:e}");
    }
    for v in [-1.0, f32::NEG_INFINITY, -f32::NAN] {
        assert_eq!(math::sqrt(v).to_bits(), f32::NAN.to_bits());
    }
}

/// One alone is the one of both, also where there is no angle.
#[test]
fn a_sine_alone_is_the_one_of_both() {
    let mut seed = 11;
    let odd = [
        0.0,
        -0.0,
        f32::NAN,
        f32::INFINITY,
        3e9,
        -3e9,
        2_147_483_648.0,
    ];
    let some = (0..400_000).map(|k| match k % 2 {
        0 => (lot(&mut seed) as f32 / u32::MAX as f32 - 0.5) * 200.0,
        _ => f32::from_bits(lot(&mut seed)),
    });
    for v in odd.into_iter().chain(some) {
        let (s, c) = math::sin_cos(v);
        assert_eq!(math::sin(v).to_bits(), s.to_bits(), "sin {v:e}");
        assert_eq!(math::cos(v).to_bits(), c.to_bits(), "cos {v:e}");
    }
}

/// SPEC-L.16.2, SPEC-L.4.2: rows are handed over as they lie in memory, so
/// they must lie as the ABI reads them.
#[test]
fn rows_lie_as_the_abi_reads_them() {
    use vy_abi::m3;
    assert_eq!(size_of::<Instance>(), m3::INSTANCE_BYTES as usize);
    assert_eq!(
        (offset_of!(Instance, matrix), offset_of!(Instance, tint)),
        (0, 48)
    );
    assert_eq!(
        size_of::<TrailPoint>(),
        (m3::trail_arg_bytes(3) - m3::trail_arg_bytes(2)) as usize
    );
    assert_eq!(
        [
            offset_of!(TrailPoint, at),
            offset_of!(TrailPoint, width),
            offset_of!(TrailPoint, rgba)
        ],
        [0, 12, 16]
    );
}

/// A few corners of every sort, in both kinds of model.
fn both() -> (Model, RawModel) {
    let (mut a, mut b) = (Model::new(), RawModel::with_room(4, 2));
    for k in 0..4u8 {
        let f = f32::from(k);
        let corner = (
            [f - 1.5, 0.25 * f * f, -f],
            [0.0, 1.0, 0.1 * f],
            [f, 1.0 - f],
            [k, 255 - k, 128],
        );
        assert_eq!(
            a.vertex(corner.0, corner.1, corner.2, corner.3),
            b.vertex(corner.0, corner.1, corner.2, corner.3)
        );
    }
    for t in [[0, 1, 2], [2, 1, 3]] {
        a.triangle(t[0], t[1], t[2]);
        b.triangle(t[0], t[1], t[2]);
    }
    (a, b)
}

/// SPEC-D.5.1: the raw one is the same model, byte for byte.
#[test]
fn a_raw_model_is_the_same_bytes() {
    let (a, b) = both();
    assert_eq!(a.to_bytes(), b.to_bytes());
    assert_eq!((b.vertices(), b.triangles()), (4, 2));
    assert_eq!(RawModel::default().to_bytes(), Model::new().to_bytes());
}

/// Two of one model are where their matrices put them, with triangles of
/// their own corners; what does not fit is not added by half.
#[test]
fn a_raw_model_takes_in_others() {
    let (_, one) = both();
    let mut all = RawModel::with_room(8, 4);
    let still = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    // A quarter turn round y, twice as large, and moved.
    let moved = [0.0, 0.0, 2.0, 5.0, 0.0, 2.0, 0.0, 6.0, -2.0, 0.0, 0.0, 7.0];
    assert!(all.add(&one, &still, [1.0; 3]));
    assert!(all.add(&one, &moved, [0.5, 1.0, 2.0]));
    let mut by_hand = Model::new();
    let (model, _) = both();
    for (matrix, tint) in [(still, [1.0, 1.0, 1.0]), (moved, [0.5, 1.0, 2.0])] {
        let first = by_hand.vertices() as u16;
        for k in 0..model.vertices() {
            let way = |v: [f32; 3], w: f32| -> [f32; 3] {
                core::array::from_fn(|r| {
                    matrix[4 * r] * v[0]
                        + matrix[4 * r + 1] * v[1]
                        + matrix[4 * r + 2] * v[2]
                        + w * matrix[4 * r + 3]
                })
            };
            let colour = core::array::from_fn(|c| {
                (f32::from(model.colors[k][c]) * tint[c] + 0.5).min(255.0) as u8
            });
            by_hand.vertex(
                way(model.positions[k], 1.0),
                way(model.normals[k], 0.0),
                model.uvs[k],
                colour,
            );
        }
        for t in model.indices.chunks_exact(3) {
            by_hand.triangle(first + t[0], first + t[1], first + t[2]);
        }
    }
    assert_eq!(all.to_bytes(), by_hand.to_bytes());

    let mut full = RawModel::default();
    for _ in 0..65_534 {
        full.vertex([0.0; 3], [0.0; 3], [0.0; 2], [0; 3]).unwrap();
    }
    let before = full.clone();
    assert!(!full.add(&one, &still, [1.0; 3]));
    assert_eq!(full, before);
}

/// The ball is the one of the corners' box, whatever lies among them.
#[test]
fn a_ball_is_round_all_corners() {
    let (model, _) = both();
    let (mid, r) = sight::ball(&model.to_bytes());
    assert_eq!(mid, [0.0, 1.125, -1.5]);
    let far = model
        .positions
        .iter()
        .map(|p| (0..3).map(|k| (p[k] - mid[k]).powi(2)).sum::<f32>())
        .fold(0.0, f32::max);
    assert_eq!(r, far.sqrt());
    assert_eq!(sight::ball(&[]), ([0.0; 3], 0.0));
    assert_eq!(sight::ball(&Model::new().to_bytes()), ([0.0; 3], 0.0));
}
