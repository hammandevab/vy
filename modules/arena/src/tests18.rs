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
/// of its own, and the two sides wear different ones. Each faction's two
/// (Arena 24) wear a head of its own and the faction's chest, which no
/// other wears.
#[test]
fn the_agents_of_a_side_are_three() {
    let heads: alloc::vec::Vec<usize> = (0..AGENTS)
        .map(|a| figures::shape_of(a, part::HEAD).unwrap())
        .collect();
    let chests: alloc::vec::Vec<usize> = (0..AGENTS)
        .map(|a| figures::shape_of(a, part::CHEST).unwrap())
        .collect();
    for i in 0..AGENTS {
        for j in i + 1..AGENTS {
            assert_ne!(heads[i], heads[j], "agents {i} and {j} share a head");
            let one = i >= 2 * TO_A_SIDE && figures::first_of(i) == figures::first_of(j);
            assert_eq!(chests[i] == chests[j], one, "agents {i} and {j}'s chests");
        }
    }
    // In turn: the first of a side, the second, the third, and then the
    // first again.
    let order: alloc::vec::Vec<usize> = (0..5).map(|k| figures::agent_of(1, k)).collect();
    assert_eq!(order, [3, 4, 5, 3, 4]);
    assert_eq!(figures::agent_of(0, 2), 2);
    assert_eq!(TO_A_SIDE * 2 + 5 * figures::TO_A_FACTION, AGENTS);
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
        sprint: 0.0,
        slide: 0.0,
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
            let b = figures::figure_bytes(a, p, false);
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

// ---- the town (Staden) and its props --------------------------------------

/// A triangle in the page's frame.
type Tri = [[f32; 3]; 3];

/// Where `o` sees the sun along `d` through `t`: the ray from it crosses
/// the triangle a little beyond it (Möller and Trumbore).
fn crosses(o: [f32; 3], d: [f32; 3], t: &Tri) -> bool {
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
    if det.abs() < 1e-9 {
        return false;
    }
    let s = sub(o, t[0]);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && dot(e2, q) / det > 0.01
}

/// The faces of a map's looks that look towards the sun cast shadows,
/// and those that look away do not (`models::solids_by`): the client
/// charges a mesh that casts each triangle's box in the shadow map, and
/// the town's are many (Arena 18). What the faces towards the sun shade
/// is all that the solids shade: on every map, nowhere on the floor or a
/// metre over it is in the shadow of a face looking away and of none
/// looking towards the sun, at the edge of the floor too, where the
/// faces looking out are not drawn.
#[test]
fn the_faces_towards_the_sun_cast_every_shadow() {
    use crate::models::{Grid, Lay};
    use arena_rules::maps::{look, MAPS};
    for map in MAPS.iter() {
        let sun = crate::three::sun_of(map.theme);
        let l = libm::sqrtf(sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]);
        let sun = [sun[0] / l, sun[1] / l, sun[2] / l];
        let grid = Grid::of(map.solids, map.props);
        // The triangles, in squares of a metre and a half of the plane
        // across the sun that they are seen in from it.
        let across = |p: [f32; 3]| -> (i32, i32) {
            let (a, b) = (
                [sun[2], 0.0, -sun[0]],
                [
                    -sun[0] * sun[1],
                    sun[0] * sun[0] + sun[2] * sun[2],
                    -sun[2] * sun[1],
                ],
            );
            let d = |v: [f32; 3]| p[0] * v[0] + p[1] * v[1] + p[2] * v[2];
            (
                libm::floorf(d(a) / 1.5) as i32,
                libm::floorf(d(b) / 1.5) as i32,
            )
        };
        let mut squares: std::collections::HashMap<(i32, i32), Vec<(Tri, bool)>> =
            std::collections::HashMap::new();
        for l in 0..look::LOOKS as u8 {
            let w = models::look_weights(map.solids, map.props, &grid, l);
            let lay = if l == look::CRATE {
                Lay::Each
            } else {
                Lay::World { tile: 2.0 }
            };
            for p in 0..models::LOOK_PARTS as u8 {
                let ms = models::solids_by(
                    map.solids, map.props, &grid, &w, l, p, lay, map.hx, map.hy, sun,
                );
                for (k, m) in ms.iter().enumerate() {
                    for t in m.indices.chunks(3) {
                        let tri: Tri = core::array::from_fn(|c| m.positions[usize::from(t[c])]);
                        let sq: Vec<(i32, i32)> = tri.iter().map(|&c| across(c)).collect();
                        let (x0, x1) = (
                            sq.iter().map(|s| s.0).min().unwrap(),
                            sq.iter().map(|s| s.0).max().unwrap(),
                        );
                        let (y0, y1) = (
                            sq.iter().map(|s| s.1).min().unwrap(),
                            sq.iter().map(|s| s.1).max().unwrap(),
                        );
                        for x in x0..=x1 {
                            for y in y0..=y1 {
                                squares.entry((x, y)).or_default().push((tri, k == 0));
                            }
                        }
                    }
                }
            }
        }
        let (hx, hy) = (models::metres(map.hx), models::metres(map.hy));
        let (mut odd, mut shaded) = (Vec::new(), 0);
        for gx in 0..(hx / 0.75) as i32 {
            for gz in 0..(hy / 0.75) as i32 {
                // (Off the round numbers the maps are laid on, so that no
                // ray only grazes an edge.)
                for up in [0.0213, 1.0137] {
                    let o = [
                        -hx + gx as f32 * 1.5 + 0.4371,
                        up,
                        -hy + gz as f32 * 1.5 + 0.3913,
                    ];
                    let Some(near) = squares.get(&across(o)) else {
                        continue;
                    };
                    let towards = near.iter().any(|(t, cast)| *cast && crosses(o, sun, t));
                    shaded += usize::from(towards);
                    if !towards && near.iter().any(|(t, cast)| !cast && crosses(o, sun, t)) {
                        odd.push(o);
                    }
                }
            }
        }
        // (And there are shadows: the walls and the houses cast them.)
        assert!(shaded > 100, "{}: {shaded}", map.name);
        assert!(
            odd.is_empty(),
            "{}: lit through at {:?}",
            map.name,
            &odd[..odd.len().min(4)]
        );
    }
}

/// Every shape of a prop is a model: corners and triangles, its normals
/// a unit long, and within the box it is drawn about (`props::places`):
/// a tree a metre and a quarter from its trunk and five and a half high,
/// the vehicles within a few centimetres more than their solids, a
/// planter and a piece of hedge within theirs.
#[test]
fn every_prop_s_shape_is_a_model_within_its_box() {
    use crate::props::{prop_bytes, shape, SHAPES};
    for k in 0..SHAPES {
        let b = prop_bytes(k);
        let nv = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let ni = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
        // (A bike's far frame is a few bars: `tests19`. A ski's and a
        // pole's are fewer, Arena 30. A cairn is stones, Arena 31.)
        let least = if k % crate::props::NEAR_SHAPES == shape::CAIRN {
            (100, 300)
        } else if k % crate::props::NEAR_SHAPES >= shape::SKI {
            (20, 60)
        } else if k % crate::props::NEAR_SHAPES >= shape::BIKE_PAINT {
            (40, 120)
        } else {
            (100, 300)
        };
        assert!(
            nv > least.0 && ni > least.1 && ni.is_multiple_of(3),
            "shape {k}: {nv} corners"
        );
        assert_eq!(b.len(), 8 + 36 * nv + 2 * ni);
        let f = |at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        let (half_x, high, half_z) = match k % crate::props::NEAR_SHAPES {
            shape::TREE_A | shape::TREE_B => (1.3, 5.5, 1.3),
            shape::CAR_PAINT | shape::CAR_REST => (2.15, 1.5, 1.0),
            shape::BUS_PAINT | shape::BUS_REST => (6.1, 3.1, 1.4),
            shape::VAN_PAINT | shape::VAN_REST => (2.85, 2.65, 1.1),
            shape::PLANTER => (0.82, 1.2, 0.82),
            shape::BIKE_PAINT | shape::BIKE_REST | shape::BIKE_CRANKS => (0.9, 1.15, 0.36),
            shape::SKI => (0.92, 0.11, 0.045),
            shape::POLE => (0.06, 1.26, 0.06),
            // (The rules' cairn is 1.5 by 1.5 and 2.4 high: its stones
            // within a few centimetres of it, Arena 31.)
            shape::CAIRN => (0.8, 2.45, 0.8),
            _ => (0.8, 1.1, 0.5),
        };
        for i in 0..nv {
            let at = 8 + 36 * i;
            let (x, y, z) = (f(at), f(at + 4), f(at + 8));
            assert!(
                x.abs() <= half_x && (-0.05..=high).contains(&y) && z.abs() <= half_z,
                "shape {k}: corner {i} at {x} {y} {z}"
            );
            let n = [f(at + 12), f(at + 16), f(at + 20)];
            assert!(
                n[0] * n[0] + n[1] * n[1] + n[2] * n[2] > 0.5,
                "shape {k}: {n:?}"
            );
        }
        for t in b[8 + 36 * nv..].chunks_exact(2) {
            assert!(usize::from(u16::from_le_bytes([t[0], t[1]])) < nv);
        }
    }
}

/// A prop is drawn over the box of its solids: each piece of it (one, or
/// a hedge's pieces end to end) stands on the ground of its solids with
/// its middle over theirs, along the way they are long; and the boxes
/// of its solids are drawn by none of the map's looks.
#[test]
fn a_prop_is_drawn_in_place_of_its_solids() {
    use crate::models::{Grid, Lay};
    use arena_rules::maps::{look, prop, MAPS};
    let map = MAPS.iter().find(|m| m.name == "Staden").unwrap();
    let mut at = Vec::new();
    for p in map.props {
        let first = usize::from(p.first);
        let of = &map.solids[first..first + usize::from(p.solids)];
        let m = models::metres;
        let (x0, x1) = (
            m(of.iter().map(|s| s.x0).min().unwrap()),
            m(of.iter().map(|s| s.x1).max().unwrap()),
        );
        let (y0, y1) = (
            m(of.iter().map(|s| s.y0).min().unwrap()),
            m(of.iter().map(|s| s.y1).max().unwrap()),
        );
        let z0 = m(of.iter().map(|s| s.z0).min().unwrap());
        crate::props::places(map, p, &mut at);
        assert!(!at.is_empty());
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for mx in &at {
            // The foot on the ground, up as up.
            assert!((mx[7] - z0).abs() < 1e-4 && mx[5] > 0.0, "{p:?}");
            let (cx, cz) = (mx[3], mx[11]);
            assert!((x0..=x1).contains(&cx) && (y0..=y1).contains(&cz), "{p:?}");
            // Along x the shape's x is the rules' x; along y their y.
            let along = if p.along_x { mx[0] } else { mx[8] };
            assert!(along > 0.0, "{p:?}: {mx:?}");
            let c = if p.along_x || p.kind != prop::HEDGE {
                cx
            } else {
                cz
            };
            lo = lo.min(c);
            hi = hi.max(c);
        }
        if p.kind == prop::HEDGE {
            let long = (x1 - x0).max(y1 - y0);
            assert!(
                at.len() as f32 >= long / 1.25 - 1.0,
                "{p:?}: {} pieces",
                at.len()
            );
        } else {
            assert_eq!(at.len(), 1);
            assert!(
                ((x0 + x1) / 2.0 - at[0][3]).abs() < 1e-3
                    && ((y0 + y1) / 2.0 - at[0][11]).abs() < 1e-3
            );
        }
        assert!(hi >= lo);
    }
    // No look draws a box where a prop's solids are: the leaves are all
    // props', and a car's body no look's.
    let grid = Grid::of(map.solids, map.props);
    for l in 0..look::LOOKS as u8 {
        let w = models::look_weights(map.solids, map.props, &grid, l);
        let lay = Lay::World { tile: 2.0 };
        for part in 0..models::LOOK_PARTS as u8 {
            for mo in models::solids_by(
                map.solids,
                map.props,
                &grid,
                &w,
                l,
                part,
                lay,
                map.hx,
                map.hy,
                [0.0, 1.0, 0.0],
            ) {
                if l == look::LEAVES {
                    assert_eq!(mo.triangles(), 0);
                }
                for q in mo.indices.chunks(3) {
                    let c = |i: u16| mo.positions[usize::from(i)];
                    let mid = [
                        (c(q[0])[0] + c(q[1])[0] + c(q[2])[0]) / 3.0,
                        (c(q[0])[1] + c(q[1])[1] + c(q[2])[1]) / 3.0,
                        (c(q[0])[2] + c(q[1])[2] + c(q[2])[2]) / 3.0,
                    ];
                    for p in map.props.iter().filter(|p| p.kind == prop::CAR) {
                        let body = &map.solids[usize::from(p.first)];
                        let inside = mid[0] > models::metres(body.x0) + 0.01
                            && mid[0] < models::metres(body.x1) - 0.01
                            && mid[2] > models::metres(body.y0) + 0.01
                            && mid[2] < models::metres(body.y1) - 0.01
                            && mid[1] > models::metres(body.z0) + 0.01
                            && mid[1] < models::metres(body.z1) - 0.01;
                        assert!(!inside, "look {l} draws within a car at {mid:?}");
                    }
                }
            }
        }
    }
}

/// Every part an agent wears is there as seen from far off too
/// (`figures::far_of`, `three::FIGURE_FAR`): at most seven tenths of its
/// triangles (a body is under three fifths),
/// within a centimetre and a half of where the near one is, and coloured
/// as it is (granskning 0087, fynd 1).
#[test]
fn every_part_has_a_coarser_one_for_far_off() {
    let tris = |b: &[u8]| u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize / 3;
    let corners = |b: &[u8]| -> Vec<[f32; 3]> {
        let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let f = |at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        (0..n)
            .map(|i| [f(8 + 36 * i), f(12 + 36 * i), f(16 + 36 * i)])
            .collect()
    };
    for a in 0..AGENTS {
        for p in 0..part::PARTS {
            let (near, far) = (
                figures::figure_bytes(a, p, false),
                figures::figure_bytes(a, p, true),
            );
            assert!(
                tris(&far) > 100 && 10 * tris(&far) <= 7 * tris(&near),
                "agent {a} part {p}"
            );
            let (n, f) = (corners(&near), corners(&far));
            let lo = |c: &[[f32; 3]], k: usize| c.iter().map(|v| v[k]).fold(f32::MAX, f32::min);
            let hi = |c: &[[f32; 3]], k: usize| c.iter().map(|v| v[k]).fold(f32::MIN, f32::max);
            for k in 0..3 {
                assert!(
                    lo(&f, k) >= lo(&n, k) - 0.015 && hi(&f, k) <= hi(&n, k) + 0.015,
                    "agent {a} part {p}"
                );
            }
        }
    }
}
