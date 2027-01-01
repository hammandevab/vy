//! What a 3D game takes from the SDK: the mathematics `core` lacks, places
//! and turns, shapes, and figures, crowds and things
//! ([`crate::figure`]), held to `std` and to what the client was sent.

use std::panic;
use std::vec::Vec;

use crate::error::VyError;
use crate::figure::{Body, Crowd, Figure, Things};
use crate::frame::Frame;
use crate::m3::{Mesh, Model, Scene};
use crate::mock::Op;
use crate::space::{self, V3};
use crate::{math, shapes, ResourceId};

/// How many f32 there are between two.
fn steps(a: f32, b: f32) -> u32 {
    let key = |v: f32| {
        let i = v.to_bits() as i32;
        if i < 0 {
            i32::MIN.wrapping_sub(i)
        } else {
            i
        }
    };
    key(a).abs_diff(key(b))
}

/// The mathematics is `std`'s to within a step of f32, over what a page
/// uses it for, and says so plainly where there is no answer.
#[test]
fn the_mathematics_is_right_to_the_last_step() {
    let f = |v: f32| f64::from(v);
    for i in -60_000..=60_000 {
        let v = i as f32 * 0.001_7;
        let (s, c) = math::sin_cos(v);
        assert!(steps(s, f(v).sin() as f32) <= 1, "sin {v}: {s}");
        assert!(steps(c, f(v).cos() as f32) <= 1, "cos {v}: {c}");
        assert!(steps(math::exp(v), f(v).exp() as f32) <= 1, "exp {v}");
        let p = v.abs() * 37.0;
        assert!(steps(math::sqrt(p), p.sqrt()) == 0, "sqrt {p}");
        if p > 0.0 {
            assert!(steps(math::ln(p), f(p).ln() as f32) <= 2, "ln {p}");
        }
        let (y, x) = (math::sin(v) * p, math::cos(3.0 * v) * p);
        let want = f(y).atan2(f(x)) as f32;
        assert!(steps(math::atan2(y, x), want) <= 2, "atan2 {y} {x}");
    }
    for v in [1e-30f32, 1e-6, 0.25, 2.0, 1e10, f32::MAX, f32::MIN_POSITIVE] {
        assert_eq!(math::sqrt(v), v.sqrt(), "sqrt {v}");
        assert!(steps(math::ln(v), f(v).ln() as f32) <= 2, "ln {v}");
    }
    assert_eq!(math::sqrt(0.0), 0.0);
    assert_eq!(math::sqrt(f32::INFINITY), f32::INFINITY);
    assert!(math::sqrt(-1.0).is_nan() && math::ln(-1.0).is_nan());
    assert!(math::sin(f32::NAN).is_nan() && math::cos(f32::INFINITY).is_nan());
    assert_eq!(math::sin_cos(1e20), (0.0, 1.0));
    assert_eq!(math::ln(0.0), f32::NEG_INFINITY);
    assert_eq!((math::exp(200.0), math::exp(-200.0)), (f32::INFINITY, 0.0));
    assert_eq!(math::atan2(0.0, 0.0), 0.0);
    assert_eq!(math::atan2(0.0, -1.0), space::PI);
    assert!((math::pow(2.0, 7.0 / 12.0) - 1.498_307).abs() < 1e-5);
    assert_eq!((math::pow(0.0, 2.0), math::pow(5.0, 0.0)), (0.0, 1.0));
}

fn near(a: V3, b: V3) -> bool {
    space::length(space::sub(a, b)) < 1e-5
}

/// A turn takes +z towards +x, facing and turning agree on it, and the
/// eye's matrix puts what it looks at straight ahead, x to the right.
#[test]
fn places_turn_as_they_say() {
    let quarter = 0.5 * space::PI;
    let m = space::place([5.0, 0.0, 1.0], quarter);
    assert!(near(space::apply(&m, [0.0, 2.0, 3.0]), [8.0, 2.0, 1.0]));
    let m = space::place_sized([0.0; 3], quarter, 2.0);
    assert!(near(space::apply(&m, [0.0, 1.0, 3.0]), [6.0, 2.0, 0.0]));
    let m = space::stretch([1.0, 2.0, 3.0], [2.0, 3.0, 4.0]);
    assert!(near(space::apply(&m, [1.0; 3]), [3.0, 5.0, 7.0]));
    for i in -31..=31 {
        let yaw = 0.1 * i as f32;
        assert!(space::turn(space::yaw_of(space::ahead(yaw)), yaw).abs() < 1e-5);
    }
    assert!((space::turn(3.0, -3.0) - (space::TAU - 6.0)).abs() < 1e-5);
    let view = space::look([1.0, 2.0, 3.0], [1.0, 2.0, 9.0]);
    assert!(near(space::apply(&view, [1.0, 2.0, 9.0]), [0.0, 0.0, 6.0]));
    assert!(near(space::apply(&view, [2.0, 2.0, 3.0]), [1.0, 0.0, 0.0]));
    let many: Vec<f32> = (0..1000).map(|i| space::chance(i, 7, 3)).collect();
    assert!(many.iter().all(|v| (0.0..=1.0).contains(v)));
    let mean = many.iter().sum::<f32>() / 1000.0;
    assert!((0.45..0.55).contains(&mean), "{mean}");
}

/// Every shape is a model the client takes: its triangles face the way
/// their normals do, and the round ones have the size they were asked for.
#[test]
fn shapes_are_whole() {
    type Lays = fn(&mut Model);
    let all: [(&str, Lays); 7] = [
        ("cuboid", |m| {
            shapes::cuboid(m, [-1.0, 0.0, -2.0], [1.0, 3.0, 2.0], [9; 3], 1.0)
        }),
        ("lathe", |m| {
            let rings = [(0.0, 1.0, [9; 3]), (2.0, 0.5, [9; 3]), (3.0, 0.0, [9; 3])];
            shapes::lathe(m, [0.0; 3], &rings, 12, 0.5)
        }),
        ("ball", |m| shapes::ball(m, 8, 12, [9; 3])),
        ("square", |m| shapes::square(m, [9; 3])),
        ("ring", |m| {
            shapes::ring(m, 0.8, 0.0, space::TAU, 24, [9; 3])
        }),
        ("fan", |m| shapes::ring(m, 0.0, -0.5, 0.5, 6, [9; 3])),
        ("sheet", |m| {
            shapes::grid(m, 3, 0, |u, v| {
                ([u, 0.0, -v], [0.0, 1.0, 0.0], [u, v], [9; 3])
            })
        }),
    ];
    for (name, lay) in all {
        crate::mock::reset();
        let mut m = Model::new();
        lay(&mut m);
        let b = m.to_bytes();
        crate::m3::upload(&b).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let f = |at: usize| f32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        let v =
            |i: usize, k: usize| -> V3 { core::array::from_fn(|c| f(8 + 36 * i + 4 * (k + c))) };
        let first = 8 + 36 * m.vertices();
        let ix = |i: usize| -> usize {
            usize::from(u16::from_le_bytes([b[first + 2 * i], b[first + 2 * i + 1]]))
        };
        let mut faces = 0;
        for t in 0..m.triangles() {
            let [a, b, c] = [ix(3 * t), ix(3 * t + 1), ix(3 * t + 2)];
            let n = space::cross(space::sub(v(b, 0), v(a, 0)), space::sub(v(c, 0), v(a, 0)));
            if space::length(n) < 1e-6 {
                continue;
            }
            let out = space::add(space::add(v(a, 3), v(b, 3)), v(c, 3));
            // All of a shape's triangles are wound the same way.
            let way = space::dot(n, out);
            assert!(way.abs() > 0.0, "{name}: triangle {t}");
            faces += if way > 0.0 { 1 } else { -1i32 };
        }
        assert!(faces != 0, "{name}");
    }
    // Nothing is nothing, not a panic.
    let mut m = Model::new();
    shapes::lathe(&mut m, [0.0; 3], &[], 12, 1.0);
    shapes::lathe(&mut m, [0.0; 3], &[(0.0, 1.0, [9; 3])], 12, 1.0);
    assert_eq!(m.vertices(), 0);
}

/// A figure of Kullen's, or a file that only the tests read.
fn figure(name: &str) -> Vec<u8> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = if matches!(name, "hjalte.vyt" | "vakt.vyt") {
        "modules/kulle/res"
    } else {
        "conformance/figurer"
    };
    let path = root.join(dir).join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub(crate) fn scene() -> Scene {
    Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    }
}

/// How the client sees a bend: its matrix's place and its joints' bytes.
fn bends(ops: &[Op]) -> Vec<([f32; 3], Vec<u8>)> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Bend { args, .. } => {
                let f = |i: usize| f32::from_le_bytes(args[4 * i..4 * i + 4].try_into().unwrap());
                Some(([f(3), f(7), f(11)], args[72..].to_vec()))
            }
            _ => None,
        })
        .collect()
}

/// A figure goes part of the way to a pose and all of it the first time,
/// stands where the page says though its clip was drawn to the side, knows
/// where its hand is, and is sent as its parts: the sword a mesh, the skin
/// bends.
#[test]
fn a_figure_goes_from_pose_to_pose() {
    crate::mock::reset();
    let bytes = figure("hjalte.vyt");
    let mut fig = Figure::new(&bytes, ResourceId(1)).unwrap();
    assert!(Figure::new(&bytes[..40], ResourceId(1)).is_err());
    let mut uploads = 1;
    while fig.upload_next().unwrap() {
        uploads += 1;
    }
    assert!(fig.ready() && uploads == fig.asset().parts.len());
    assert_eq!(fig.clip("Simma", 0.0, None).unwrap_err(), VyError::Arg);
    // The shadow's guard was drawn a step to the side; held over its mark it
    // is on it, wherever the page puts it.
    let hips = |fig: &Figure| fig.point("Hips", [0.0; 3]);
    let shadow = figure("vakt.vyt");
    let mut aside = Figure::new(&shadow, ResourceId(2)).unwrap();
    for (root, from, to) in [(None, 0.3, 0.5), (Some("Hips"), 0.0, 1.0e-3)] {
        let pose = aside.clip("Vakt", 0.0, root).unwrap();
        aside.go(pose, 1.0, Mesh::IDENTITY);
        let x = hips(&aside)[0].abs();
        assert!((from..to).contains(&x), "{root:?}: {x}");
    }
    let held = fig.clip("Vakt", 0.0, Some("Hips")).unwrap();
    let at = space::place([3.0, 0.0, 4.0], 1.0);
    fig.forget();
    fig.go(held.clone(), 0.1, at);
    let there = hips(&fig);
    assert!((there[0] - 3.0).abs() < 1e-3 && (there[2] - 4.0).abs() < 1e-3);
    assert_eq!(fig.at(), &at);
    // Half way to another pose is between the two.
    let hand = |fig: &Figure| fig.point("RightHand", [0.0; 3]);
    let strike = fig.clip("Hugg", 0.5, Some("Hips")).unwrap();
    let from = hand(&fig);
    fig.go(strike.clone(), 0.5, at);
    let half = hand(&fig);
    fig.go(strike, 1.0, at);
    let to = hand(&fig);
    let far = |a, b| space::length(space::sub(a, b));
    assert!(far(from, half) > 0.02 && far(half, to) > 0.02);
    assert!(far(half, to) < far(from, to));
    let mut f = Frame::begin();
    f.scene(&scene()).unwrap();
    fig.meshes(&mut f).unwrap();
    fig.bends(&mut f, [1.0; 3]).unwrap();
    f.end().unwrap();
    let ops = crate::mock::with(|h| h.ops.clone());
    let skin = fig
        .asset()
        .parts
        .iter()
        .filter(|p| p.skin.is_some())
        .count();
    let rigid = fig.asset().parts.len() - skin;
    assert!(skin > 0 && rigid > 0);
    let meshes = ops.iter().filter(|o| matches!(o, Op::Mesh { .. })).count();
    assert_eq!((meshes, bends(&ops).len()), (rigid, skin));
}

/// Two in the same body: what is uploaded once is drawn twice, each where
/// it stands, and each part in the tint the page says.
#[test]
fn a_body_is_shared_and_each_part_has_its_tint() {
    crate::mock::reset();
    let bytes = figure("hjalte.vyt");
    let mut one = Figure::new(&bytes, ResourceId(1)).unwrap();
    let mut two = one.again();
    while one.upload_next().unwrap() {}
    assert!(two.ready(), "what one uploads the other has");
    assert!(!two.upload_next().unwrap());
    let pose = one.clip("Vakt", 0.0, Some("Hips")).unwrap();
    one.go(pose.clone(), 1.0, space::place([1.0, 0.0, 0.0], 0.0));
    assert_eq!(
        one.again().worn("Head", &Mesh::IDENTITY),
        None,
        "another one stands nowhere yet"
    );
    two.go(pose, 1.0, space::place([5.0, 0.0, 0.0], 0.0));
    let mut f = Frame::begin();
    f.scene(&scene()).unwrap();
    one.bends(&mut f, [1.0; 3]).unwrap();
    two.bends_by(&mut f, |k, part| {
        assert_eq!(part.model, two.asset().parts[k].model, "the part it is");
        [0.25 * (k + 1) as f32, 0.5, 1.0]
    })
    .unwrap();
    f.end().unwrap();
    let ops = crate::mock::with(|h| h.ops.clone());
    let sent: Vec<(i32, f32, f32)> = ops
        .iter()
        .filter_map(|o| match o {
            Op::Bend { model, args, .. } => {
                let f = |i: usize| f32::from_le_bytes(args[i..i + 4].try_into().unwrap());
                Some((*model, f(12), f(52)))
            }
            _ => None,
        })
        .collect();
    let parts = sent.len() / 2;
    assert!(parts > 0 && sent.len() == 2 * parts);
    for (k, (a, b)) in sent[..parts].iter().zip(&sent[parts..]).enumerate() {
        assert_eq!(a.0, b.0, "the same model");
        assert_eq!((a.1, b.1), (1.0, 5.0));
        let own = one.asset().parts[k].tint[0];
        assert_eq!((a.2, b.2), (own, own * 0.25 * (k + 1) as f32));
    }
}

/// A hat is measured against the head it was drawn with, and goes with it.
#[test]
fn what_is_worn_goes_with_the_joint() {
    let bytes = figure("hjalte.vyt");
    let mut fig = Figure::new(&bytes, ResourceId(1)).unwrap();
    let hat = space::place([0.0, 1.6, 0.0], 0.0);
    assert_eq!(fig.worn("Head", &hat), None, "before it stands anywhere");
    // At rest it is where it was put.
    let rest = fig.asset().rest();
    fig.go(rest, 1.0, Mesh::IDENTITY);
    let at = fig.worn("Head", &hat).unwrap();
    for (k, (a, b)) in at.iter().zip(&hat).enumerate() {
        assert!((a - b).abs() < 1e-4, "{k}: {at:?}");
    }
    // In a stride it keeps its way from the head, wherever that is.
    let far = |fig: &Figure| {
        let hat = space::apply(&fig.worn("Head", &hat).unwrap(), [0.0; 3]);
        space::length(space::sub(hat, fig.point("Head", [0.0; 3])))
    };
    let was = far(&fig);
    let run = fig.clip("Spring", 0.3, Some("Hips")).unwrap();
    fig.go(run, 1.0, space::place([7.0, 0.0, 2.0], 1.2));
    assert!((far(&fig) - was).abs() < 1e-3);
    assert_eq!(fig.worn("Hatt", &hat), None);
}

/// A crowd sends each one where it stands with the joints of the pose it
/// shares, and has no pose it was not given this frame.
#[test]
fn a_crowd_shares_its_poses() {
    crate::mock::reset();
    let bytes = figure("hjalte.vyt");
    let mut crowd = Crowd::new(&bytes, ResourceId(1)).unwrap();
    while crowd.upload_next().unwrap() {}
    assert!(crowd.ready());
    let run = crowd.clip("Spring", 0.2, Some("Hips")).unwrap();
    let guard = crowd.clip("Vakt", 0.2, Some("Hips")).unwrap();
    crowd.clear();
    let (run, guard) = (crowd.pose(&run), crowd.pose(&guard));
    let mut f = Frame::begin();
    f.scene(&scene()).unwrap();
    for (i, pose) in [run, guard, run].into_iter().enumerate() {
        let at = space::place([i as f32, 0.0, 0.0], 0.3);
        crowd.draw(&mut f, pose, &at, [1.0; 3]).unwrap();
    }
    assert_eq!(
        crowd.draw(&mut f, 2, &Mesh::IDENTITY, [1.0; 3]),
        Err(VyError::Arg)
    );
    f.end().unwrap();
    let sent = bends(&crate::mock::with(|h| h.ops.clone()));
    let parts = sent.len() / 3;
    assert!(parts > 0 && sent.len() == 3 * parts);
    assert_eq!(
        sent[0].1,
        sent[2 * parts].1,
        "the first and the third alike"
    );
    assert_ne!(sent[0].1, sent[parts].1);
    let x: Vec<f32> = sent.iter().step_by(parts).map(|s| s.0[0]).collect();
    assert_eq!(x, [0.0, 1.0, 2.0]);
    crowd.clear();
    crate::mock::with(|h| h.ops.clear());
    let mut f = Frame::begin();
    f.scene(&scene()).unwrap();
    assert!(crowd.draw(&mut f, run, &Mesh::IDENTITY, [1.0; 3]).is_err());
    f.end().unwrap();
    // It may go again, and leaves nothing behind.
    let models = || crate::mock::with(|h| (h.models.len(), h.skins.len()));
    assert!(models().0 >= parts);
    crowd.drop_models().unwrap();
    assert_eq!(models(), (0, 0));
}

/// One body in two coats: the same parts and joints, another image.
#[test]
fn one_of_a_crowd_wears_another_coat() {
    crate::mock::reset();
    let bytes = figure("hjalte.vyt");
    let mut crowd = Crowd::new(&bytes, ResourceId(1)).unwrap();
    while crowd.upload_next().unwrap() {}
    let rest = crowd.asset().rest();
    let pose = crowd.pose(&rest);
    let mut f = Frame::begin();
    f.scene(&scene()).unwrap();
    crowd.draw(&mut f, pose, &Mesh::IDENTITY, [1.0; 3]).unwrap();
    crowd
        .draw_as(&mut f, pose, &Mesh::IDENTITY, [1.0; 3], ResourceId(7))
        .unwrap();
    f.end().unwrap();
    let images: Vec<u16> = crate::mock::with(|h| h.ops.clone())
        .iter()
        .filter_map(|o| match o {
            // The image follows the matrix.
            Op::Bend { args, .. } => Some(u16::from_le_bytes([args[48], args[49]])),
            _ => None,
        })
        .collect();
    let half = images.len() / 2;
    assert!(half > 0 && images[..half].contains(&1));
    for (own, other) in images[..half].iter().zip(&images[half..]) {
        // What has no image has none in the other coat either.
        assert_eq!(*other, if *own == 1 { 7 } else { *own });
    }
}

/// Of the things that stand round the eye those are sent that it sees.
#[test]
fn things_behind_the_eye_are_not_sent() {
    crate::mock::reset();
    let bytes = figure("valv-langt.vyt");
    let at = [[0.0, 0.0, 40.0], [0.0, 0.0, -40.0], [-60.0, 0.0, 40.0]]
        .map(|p| (space::place(p, 0.0), [1.0; 3]))
        .into();
    let mut arches = Things::new(&bytes, ResourceId(1), at).unwrap();
    while arches.upload_next().unwrap() {}
    let sight = crate::sight::Sight::new(&scene(), (100.0, 100.0));
    crate::mock::with(|h| h.ops.clear());
    let mut f = Frame::begin();
    f.scene(&scene()).unwrap();
    arches.draw_seen(&mut f, &sight).unwrap();
    f.end().unwrap();
    let sent: Vec<i32> = crate::mock::with(|h| {
        h.ops
            .iter()
            .filter_map(|o| match o {
                Op::Many { count, .. } => Some(*count),
                _ => None,
            })
            .collect()
    });
    assert_eq!(sent, [1]);
}

/// Things that stand still are one `MANY` a part, each with all its places,
/// or a `MESH` each for ABI 1.1, and nothing before they are uploaded.
#[test]
fn things_are_sent_once_a_part() {
    crate::mock::reset();
    let bytes = figure("valv-langt.vyt");
    let at = (0..5)
        .map(|i| (space::place([i as f32, 0.0, 9.0], 0.0), [1.0, 0.5, 0.25]))
        .collect();
    let mut arches = Things::new(&bytes, ResourceId(1), at).unwrap();
    let count = |arches: &Things| {
        crate::mock::with(|h| h.ops.clear());
        let mut f = Frame::begin();
        f.scene(&scene()).unwrap();
        arches.draw(&mut f).unwrap();
        f.end().unwrap();
        crate::mock::with(|h| {
            h.ops
                .iter()
                .filter_map(|o| match o {
                    Op::Many { count, .. } => Some(*count),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(count(&arches), [0i32; 0]);
    while arches.upload_next().unwrap() {}
    assert!(arches.ready());
    assert_eq!(count(&arches), [5]);
    crate::mock::with(|h| h.ops.clear());
    let mut f = Frame::begin();
    f.scene(&scene()).unwrap();
    arches.meshes(&mut f).unwrap();
    // And all of them moved as one.
    let moved = space::place([0.0, 7.0, 0.0], 0.0);
    arches.meshes_at(&mut f, &moved).unwrap();
    f.end().unwrap();
    let high: Vec<f32> = crate::mock::with(|h| {
        h.ops
            .iter()
            .filter_map(|o| match o {
                Op::Mesh { args, .. } => Some(f32::from_le_bytes(args[28..32].try_into().unwrap())),
                _ => None,
            })
            .collect()
    });
    assert_eq!(high.len(), 10);
    for k in 0..5 {
        assert!((high[5 + k] - high[k] - 7.0).abs() < 1e-4);
    }
}

/// One far off is drawn in a simpler shape, bent just as the near one would
/// be, for less than half the triangles; and a file that is another figure's is
/// refused and not drawn askew.
#[test]
fn one_far_off_is_drawn_in_the_near_ones_pose() {
    crate::mock::reset();
    let read = |name: &str| {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let bytes = std::fs::read(root.join("modules/kullen/res").join(name)).unwrap();
        &*Vec::leak(bytes)
    };
    let mut near = Figure::new(read("glodvakt.vyt"), ResourceId(1)).unwrap();
    let far = Body::new(read("glodvakt-mellan.vyt"), ResourceId(1)).unwrap();
    let other = Body::new(read("hjalte.vyt"), ResourceId(1)).unwrap();
    while near.upload_next().unwrap() {}
    while far.upload_next().unwrap() {}
    let many = |b: &crate::asset::Asset<'_>| b.parts.iter().map(|p| p.triangles()).sum::<usize>();
    assert!(2 * many(far.asset()) < many(near.asset()));

    let at = space::place([3.0, 0.5, -2.0], 0.7);
    let pose = near.clip("Hugg", 1.1, Some("Hips")).unwrap();
    near.go(pose, 1.0, at);
    let mut f = Frame::begin();
    f.scene(&scene()).unwrap();
    near.bends(&mut f, [1.0; 3]).unwrap();
    near.bends_as(&mut f, &far, [1.0; 3]).unwrap();
    assert_eq!(near.bends_as(&mut f, &other, [1.0; 3]), Err(VyError::Arg));
    f.end().unwrap();
    let ops = crate::mock::with(|h| h.ops.clone());
    let all = bends(&ops);
    assert_eq!(
        all.len(),
        near.asset().parts.len() + far.asset().parts.len()
    );
    assert!(all.iter().all(|b| b.0 == all[0].0), "one place");
    // Each part is sent the joints it hangs on, and wherever a joint is sent it
    // is in the same pose.
    let parts = [near.asset(), far.asset()];
    let parts = parts
        .iter()
        .flat_map(|a| a.parts.iter().map(move |p| (a, p)));
    let mut poses = std::collections::BTreeMap::new();
    for ((asset, part), (_, sent)) in parts.zip(&all) {
        let skin = &asset.skins[usize::from(part.skin.unwrap())];
        assert_eq!(sent.len(), 48 * skin.joints.len());
        for (&joint, m) in skin.joints.iter().zip(sent.chunks(48)) {
            let name = asset.nodes[usize::from(joint)].name;
            assert_eq!(*poses.entry(name).or_insert(m), m, "{name}: one pose");
        }
    }
    assert!(poses.len() > 60);
}
