//! Arena 18: the agents, sculpted (`figures`, `res/make_figures.py`).

use crate::figures::{self, AGENTS, TO_A_SIDE};
use crate::models::{self, part};

/// Every agent wears every part: a model with corners and triangles, its
/// normals a unit long and its triangles within its corners, a head to
/// wear under a helmet, and one colour for each stuff it is made of.
#[test]
fn every_agent_wears_every_part() {
    for a in 0..AGENTS {
        for p in 0..part::PARTS {
            let m = models::figure_part(p, a);
            assert!(
                m.triangles() > 200 && m.vertices() > 100,
                "agent {a} part {p}: {} corners, {} triangles",
                m.vertices(),
                m.triangles()
            );
            for n in &m.normals {
                let l = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
                assert!((l - 1.0).abs() < 1e-3, "agent {a} part {p}: normal {n:?}");
            }
            assert!(m.indices.iter().all(|&i| usize::from(i) < m.vertices()));
            // In its part's frame: within a metre of the joint.
            for q in &m.positions {
                assert!(q.iter().all(|v| v.abs() < 0.7), "agent {a} part {p}: {q:?}");
            }
        }
    }
}

/// The three agents of a side are three: each wears a head and a chest
/// of its own, and the two sides wear different ones.
#[test]
fn the_agents_of_a_side_are_three() {
    for p in [part::HEAD, part::CHEST] {
        let shapes: alloc::vec::Vec<usize> = (0..AGENTS)
            .map(|a| figures::shape_of(a, p).unwrap())
            .collect();
        for i in 0..AGENTS {
            for j in i + 1..AGENTS {
                assert_ne!(shapes[i], shapes[j], "agents {i} and {j} share part {p}");
            }
        }
    }
    // In turn: the first of a side, the second, the third, and then the
    // first again.
    let order: alloc::vec::Vec<usize> = (0..5).map(|k| figures::agent_of(1, k)).collect();
    assert_eq!(order, [3, 4, 5, 3, 4]);
    assert_eq!(figures::agent_of(0, 2), 2);
    assert_eq!(TO_A_SIDE * 2, AGENTS);
}

/// The sculpted hand closes where `models::FINGERS` bends its fingers:
/// the weapon is put in the hand by them (`three.rs`, the grips), and a
/// finger that is not where they say would go through what it holds or
/// hang in the air beside it. Each joint of each finger, and its tip,
/// has the glove about it.
#[test]
fn the_sculpted_hand_closes_where_its_fingers_bend() {
    for (shape, fore) in [(part::HAND, false), (part::HAND_ON_FORE, true)] {
        let m = models::figure_part(shape, 0);
        for (k, f) in models::FINGERS.iter().enumerate() {
            let f = if fore && k == 0 {
                models::Finger {
                    bends: models::ROUND_FIRST,
                    ..*f
                }
            } else {
                *f
            };
            for (j, at) in f.joints().iter().enumerate().skip(1) {
                let near = m
                    .positions
                    .iter()
                    .map(|q| {
                        let d = [q[0] - at[0], q[1] - at[1], q[2] - at[2]];
                        libm::sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
                    })
                    .fold(f32::MAX, f32::min);
                assert!(
                    near < f.r * 1.6,
                    "hand {shape}, finger {k}, joint {j} at {at:?}: the nearest corner {near:.4} m"
                );
            }
        }
    }
}

/// A limb is modelled as the right one, with what is on its outside on
/// +x: the left one is drawn mirrored (`rig::sided`), and the hand, a
/// left hand, the other way about.
#[test]
fn the_left_limbs_are_the_right_ones_mirrored() {
    use crate::rig::{pose, Hold, Stance};
    let s = Stance {
        speed: 0.0,
        heading: 0.0,
        stride: 0.0,
        low: 0.0,
        air: 0.0,
        rise: 0.0,
        landed: 1000.0,
        pitch: 0.0,
        hold: Hold::Long,
        fired: 1000.0,
        hurt: 1000.0,
        reloading: false,
        out: -1.0,
        t: 0.0,
    };
    let det = |m: &[f32; 12]| {
        m[0] * (m[5] * m[10] - m[6] * m[9]) - m[1] * (m[4] * m[10] - m[6] * m[8])
            + m[2] * (m[4] * m[9] - m[5] * m[8])
    };
    let p = pose(&s);
    // Left leg, right leg, left arm, right arm, as the rig lists them.
    let left = [3, 4, 5, 9, 10];
    let right = [6, 7, 8, 12, 13];
    for k in left {
        assert!(det(&p.parts[k].1) < 0.0, "part {k} of the left side");
    }
    for k in right {
        assert!(det(&p.parts[k].1) > 0.0, "part {k} of the right side");
    }
    assert!(
        det(&p.parts[11].1) > 0.0,
        "the left hand is the model as it is"
    );
    assert!(det(&p.parts[14].1) < 0.0, "the right hand is it mirrored");
    // The cargo pocket of a right thigh is on its outside, +x: the thigh
    // stands out further that way where the pocket is.
    let thigh = models::figure_part(part::THIGH, 0);
    let band = thigh
        .positions
        .iter()
        .filter(|q| q[1] > -0.28 && q[1] < -0.16);
    let (out, inside) = band.fold((0.0f32, 0.0f32), |(o, i), q| (o.max(q[0]), i.max(-q[0])));
    assert!(out > inside + 0.008, "out {out}, in {inside}");
}

/// What is uploaded for a part (`figures::figure_bytes`, written straight
/// from the file) is the part as `models::figure_part` builds it: the same
/// corners and triangles, its normals the same way, its colours within one.
#[test]
fn a_part_is_uploaded_as_it_is_built() {
    let f32_at = |b: &[u8], at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    for a in 0..AGENTS {
        for p in 0..part::PARTS {
            let m = models::figure_part(p, a);
            let b = figures::figure_bytes(a, p);
            let (n, k) = (m.vertices(), m.indices.len());
            assert_eq!(b.len(), 8 + 36 * n + 2 * k, "agent {a} part {p}");
            for i in 0..n {
                let at = 8 + 36 * i;
                for c in 0..3 {
                    assert_eq!(f32_at(&b, at + 4 * c), m.positions[i][c]);
                }
                let v = [
                    f32_at(&b, at + 12),
                    f32_at(&b, at + 16),
                    f32_at(&b, at + 20),
                ];
                let l = libm::sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
                for c in 0..3 {
                    assert!((v[c] / l - m.normals[i][c]).abs() < 1e-4);
                    assert!(b[at + 32 + c].abs_diff(m.colors[i][c]) <= 1);
                }
                assert_eq!(f32_at(&b, at + 24), m.uvs[i][0]);
            }
            let idx: alloc::vec::Vec<u16> = b[8 + 36 * n..]
                .chunks_exact(2)
                .map(|w| u16::from_le_bytes([w[0], w[1]]))
                .collect();
            assert_eq!(idx, m.indices);
        }
    }
}
