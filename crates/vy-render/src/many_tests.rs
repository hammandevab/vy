//! The reference's part of many of the same (SPEC appendix L.16 and
//! L.17): the instances drawn as meshes, what a `MANY` costs and where the
//! budget cuts it, and that the one who draws does not trust it.

use vy_dl::{DisplayList, Look, Many, Mesh, Op, Scene};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, layer};
use crate::{ImageCache, Model, TextEngine};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn scene() -> Scene {
    Scene {
        view: IDENTITY,
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.3, 0.4, -1.0],
        sun: [0.8, 0.8, 0.8],
        sky: [0.3, 0.3, 0.35],
        ground: [0.2, 0.15, 0.1],
        fog: [0.0, 0.0, 1.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 8.0],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.0, 0.0, 0.0],
    }
}

fn look() -> Look {
    Look {
        exposure: 1.0,
        bloom: 0.0,
        bloom_from: 1.0,
        haze: 0.0,
    }
}

/// A square of side 1 facing the eye at depth 8, round the origin.
fn square() -> Model {
    let positions = vec![
        [-0.5, -0.5, 8.0],
        [0.5, -0.5, 8.0],
        [0.5, 0.5, 8.0],
        [-0.5, 0.5, 8.0],
    ];
    Model {
        normals: vec![[0.0, 0.0, -1.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![[200, 160, 120]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        positions,
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn cache() -> ImageCache {
    let mut images = ImageCache::empty(0);
    images.models.add(square()).unwrap();
    images
}

/// Three squares across the window, the middle one tinted.
fn many() -> Many {
    let at = |x: f32| [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    Many {
        model: 1,
        image: 0,
        gloss: 0.2,
        flags: vy_abi::m3::CASTS as u8 | vy_abi::m3::RECEIVES as u8,
        instances: vec![
            (at(-2.5), [1.0; 3]),
            (at(0.0), [0.5, 1.0, 1.5]),
            (at(2.5), [1.0; 3]),
        ],
    }
}

fn list(as_many: bool) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    let m = many();
    if !as_many {
        for i in 0..m.instances.len() {
            dl.mesh(&m.mesh(i), 2, 4).unwrap();
        }
    }
    dl.look(&look()).unwrap();
    if as_many {
        dl.many(&m, 2, 4).unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// SPEC-L.17.1: a `MANY` is drawn as a `MESH` for each instance: the
/// picture is the one the same `MESH` draw.
#[test]
fn spec_l_17_1_the_instances_are_drawn_as_meshes() {
    let draw = |b: &[u8]| {
        crate::raster::render(b, 32, 32, 1.0, &mut TextEngine::new(), &cache())
            .unwrap()
            .image
            .data
    };
    let (meshes, many) = (draw(&list(false)), draw(&list(true)));
    assert_eq!(many, meshes);
    // And all three are there: the middle one tinted, the others not.
    let at = |x: usize| {
        let i = 4 * (16 * 32 + x);
        [many[i], many[i + 1], many[i + 2]]
    };
    assert_ne!(at(6), [0, 0, 0]);
    assert_ne!(at(26), [0, 0, 0]);
    assert_ne!(at(16), at(6));
}

/// SPEC-L.16.4: the one who draws does not trust the list: a `MANY` out
/// of place, with no instances or with more than the list may have, and
/// there is no layer; one with a value out of range or a model that is not
/// there is not drawn, and the rest is.
#[test]
fn spec_l_16_4_the_drawer_does_not_trust_many() {
    let images = cache();
    let sc = scene();
    let ok = [Op::Scene(sc), Op::Look(look()), Op::Many(many())];
    assert_eq!(layer(&ok, &images).unwrap().meshes.len(), 3);
    let none = Many {
        instances: Vec::new(),
        ..many()
    };
    assert!(layer(&[Op::Scene(sc), Op::Many(none)], &images).is_none());
    let before_look = [Op::Scene(sc), Op::Many(many()), Op::Look(look())];
    assert!(layer(&before_look, &images).is_none());
    let mut lots = vec![Op::Scene(sc)];
    let big = Many {
        instances: vec![(IDENTITY, [1.0; 3]); 4096],
        ..many()
    };
    lots.extend((0..17).map(|_| Op::Many(big.clone())));
    assert!(layer(&lots, &images).is_none());
    let mut bad = many();
    bad.instances[1].1[0] = 3.0;
    let gone = Many { model: 9, ..many() };
    let some = [
        Op::Scene(sc),
        Op::Many(bad),
        Op::Many(gone),
        Op::Many(many()),
    ];
    assert_eq!(layer(&some, &images).unwrap().meshes.len(), 3);
}

/// SPEC-L.16.5, SPEC-9.3.3: a `MANY` costs what its instances as `MESH`
/// would, but its op's 64 units once; and a budget that does not hold
/// them all cuts at the first instance that does not fit.
#[test]
fn spec_l_16_5_what_many_costs() {
    let images = cache();
    let units = |bytes: &[u8], budget: u64| {
        let ops = vy_dl::decode(bytes).unwrap();
        let l = layer(&ops, &images).unwrap();
        let c = charge(&l, 32, 32, 1.0, budget);
        (c.units, c.meshes)
    };
    let (meshes, _) = units(&list(false), u64::MAX);
    let (many, drawn) = units(&list(true), u64::MAX);
    assert_eq!(many + 2 * OP_UNITS, meshes);
    assert_eq!(drawn, 3);
    let (_, cut) = units(&list(true), many - 1);
    assert_eq!(cut, 2);
    let mut m = Mesh {
        model: 1,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: 0,
    };
    m.gloss = 0.5;
    assert!(m.values_valid());
}
