//! The reference's part of the water (SPEC appendix L.14 and L.15): the
//! waves' normal, the mirror and the glitter, the water drawn as a mesh,
//! what a `WATER` costs, and that the one who draws does not trust it.

use vy_dl::{DisplayList, Look, Mesh, Op, Scene, Water};

use crate::scene3d::{charge, layer, water_colour, wave_normal, wave_phase};
use crate::{ImageCache, Model, TextEngine};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The eye 2 above the water looking along it, the sun low ahead.
fn scene() -> Scene {
    Scene {
        view: [
            1.0, 0.0, 0.0, 0.0, 0.0, 0.9806, -0.1961, -1.9612, 0.0, 0.1961, 0.9806, 0.3922,
        ],
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.0, 0.2, 1.0],
        sun: [1.5, 1.3, 1.0],
        sky: [0.4, 0.45, 0.6],
        ground: [0.2, 0.15, 0.1],
        fog: [0.0, 0.0, 0.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 10.0],
        shadow_radius: 20.0,
        shadow_reach: 40.0,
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

/// A sheet at height 0 from −20 to 20 across and 0 to 40 ahead.
fn sheet() -> Model {
    let positions = vec![
        [-20.0, 0.0, 0.0],
        [20.0, 0.0, 0.0],
        [20.0, 0.0, 40.0],
        [-20.0, 0.0, 40.0],
    ];
    Model {
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![[255, 255, 255]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        positions,
        indices: vec![0, 2, 1, 0, 3, 2],
    }
}

fn cache() -> ImageCache {
    let mut images = ImageCache::empty(0);
    images.models.add(sheet()).unwrap();
    images
}

fn water(time: f32) -> Water {
    Water {
        model: 1,
        matrix: IDENTITY,
        colour: [0.05, 0.12, 0.15],
        time,
        waves: [
            [0.2, 3.0, 0.08, 1.0],
            [1.7, 1.3, 0.03, 0.7],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
        ],
    }
}

fn mesh() -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: vy_abi::m3::RECEIVES as u8,
    }
}

fn list(water: Option<Water>) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    if water.is_none() {
        dl.mesh(&mesh(), 2, 4).unwrap();
    }
    dl.look(&look()).unwrap();
    if let Some(w) = water {
        dl.water(&w, 2, 4).unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

fn picture(bytes: &[u8]) -> Vec<u8> {
    crate::raster::render(bytes, 32, 32, 1.0, &mut TextEngine::new(), &cache())
        .unwrap()
        .image
        .data
}

/// SPEC-L.15.2: without waves the normal is up; a wave tilts it against
/// its slope, along its direction, and moves with the time.
#[test]
fn spec_l_15_2_the_waves_give_the_normal() {
    let mut calm = water(0.0);
    calm.waves = [[0.0, 1.0, 0.0, 0.0]; 4];
    assert_eq!(wave_normal(&calm, [3.0, 0.0, 7.0]), [0.0, 1.0, 0.0]);
    let mut one = calm;
    one.waves[0] = [0.0, 4.0, 0.1, 1.0];
    // At x = 0 and time 0 the slope along x is height · k · cos 0.
    let k = 2.0 * core::f32::consts::PI / 4.0;
    let n = wave_normal(&one, [0.0, 0.0, 5.0]);
    let want = [-0.1 * k, 1.0, 0.0];
    let len = (want[0] * want[0] + 1.0).sqrt();
    assert!(
        (n[0] - want[0] / len).abs() < 1e-5 && n[2].abs() < 1e-6,
        "{n:?}"
    );
    // A quarter of a length on, or a quarter of a period later, flat.
    let flat = wave_normal(&one, [1.0, 0.0, 5.0]);
    assert!(flat[0].abs() < 1e-5, "{flat:?}");
    one.time = 1.0;
    let later = wave_normal(&one, [0.0, 0.0, 5.0]);
    assert!(later[0].abs() < 1e-5, "{later:?}");
}

/// SPEC-L.15.3: seen from above the water is mostly its own colour; seen
/// at a slant it mirrors the sky; and where the mirror points at the sun
/// it glitters.
#[test]
fn spec_l_15_3_the_mirror_and_the_glitter() {
    let sc = scene();
    let mut calm = water(0.0);
    calm.waves = [[0.0, 1.0, 0.0, 0.0]; 4];
    let l = {
        let d = sc.sun_dir;
        let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        [d[0] / n, d[1] / n, d[2] / n]
    };
    let above = water_colour(&calm, [0.0; 3], [0.0, 1.0, 0.0], l, 1.0, &sc, |_| None);
    let slant = water_colour(&calm, [0.0; 3], [0.0, 0.05, -0.9987], l, 0.0, &sc, |_| None);
    // From above: F is 0.02, the body is the most of it.
    assert!(above[2] < 0.15, "{above:?}");
    // At a slant: F near 0.8, the sky and the ground in the mirror.
    assert!(slant[2] > 0.25 && slant[2] > 2.0 * above[2], "{slant:?}");
    // The eye where the sun's mirror is: the glitter, eight suns.
    let towards = [-l[0], l[1], -l[2]];
    let glint = water_colour(&calm, [0.0; 3], towards, l, 1.0, &sc, |_| None);
    assert!(glint[0] > 8.0, "{glint:?}");
    let shaded = water_colour(&calm, [0.0; 3], towards, l, 0.0, &sc, |_| None);
    assert!(shaded[0] < 1.0, "{shaded:?}");
}

/// SPEC-L.15.1: a WATER is drawn where the MESH of its model would be,
/// with its own colour, and its waves move with the time.
#[test]
fn spec_l_15_1_the_water_is_drawn_as_a_mesh() {
    let plain = picture(&list(None));
    let now = picture(&list(Some(water(0.0))));
    let later = picture(&list(Some(water(0.7))));
    // The sheet covers the window's lower half; the sky (clear) the top.
    let at = |p: &[u8], x: usize, y: usize| {
        let i = 4 * (y * 32 + x);
        [p[i], p[i + 1], p[i + 2]]
    };
    assert_eq!(at(&now, 16, 2), at(&plain, 16, 2));
    assert_ne!(at(&now, 16, 28), at(&plain, 16, 28));
    assert_ne!(now, later);
}

/// SPEC-L.14.4: the one who draws does not trust the list: a `WATER`
/// without a `LOOK`, more than 16 or one out of place, and there is no
/// layer; one with a value out of range or a model that is not there is
/// not drawn, and the rest is.
#[test]
fn spec_l_14_4_the_drawer_does_not_trust_water() {
    let images = cache();
    let sc = scene();
    let w = water(0.0);
    let ok = [Op::Scene(sc), Op::Look(look()), Op::Water(w)];
    assert_eq!(layer(&ok, &images).unwrap().meshes.len(), 1);
    let no_look = [Op::Scene(sc), Op::Water(w)];
    assert!(layer(&no_look, &images).is_none());
    let mut many = vec![Op::Scene(sc), Op::Look(look())];
    many.extend((0..17).map(|_| Op::Water(w)));
    assert!(layer(&many, &images).is_none());
    let before_mesh = [
        Op::Scene(sc),
        Op::Look(look()),
        Op::Water(w),
        Op::Mesh(mesh()),
    ];
    assert!(layer(&before_mesh, &images).is_none());
    let mut bad = w;
    bad.waves[0][1] = 0.0;
    let mut gone = w;
    gone.model = 9;
    let some = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Look(look()),
        Op::Water(bad),
        Op::Water(gone),
        Op::Water(w),
    ];
    assert_eq!(layer(&some, &images).unwrap().meshes.len(), 2);
}

/// SPEC-L.14.5, SPEC-9.3.3: a `WATER` costs what the `MESH` of its model
/// that does not cast would, and more for its waves.
#[test]
fn spec_l_14_5_what_water_costs() {
    let images = cache();
    let units = |bytes: &[u8]| {
        let ops = vy_dl::decode(bytes).unwrap();
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    // The boxes of the sheet's polygons, from a list without a LOOK, where
    // a unit is a pixel: what is left without the two ops.
    let mut plain = DisplayList::new();
    plain.begin().unwrap();
    plain.scene(&scene()).unwrap();
    plain.mesh(&mesh(), 2, 4).unwrap();
    plain.end().unwrap();
    let boxes = units(plain.bytes()) - 2 * 64;
    assert!(boxes > 500, "{boxes}");
    // With one, an eighth of them, and of four more a pixel for the waves.
    let ops = 3 * 64 + 2 * 32 * 32;
    assert_eq!(units(&list(None)), ops + boxes / 8);
    assert_eq!(units(&list(Some(water(0.0)))), ops + 5 * boxes / 8);
}

/// SPEC-L.15.2: a wave's angle is what the rule says also when the time and
/// the speed are the largest a page may give, where `f32` has no part of a
/// turn left.
#[test]
fn spec_l_15_2_a_wave_far_gone_is_still_a_wave() {
    let tau = core::f32::consts::TAU;
    assert_eq!(wave_phase(4.0, 1.0, 1.0), tau / 4.0);
    assert_eq!(wave_phase(4.0, -1.0, 1.0), 3.0 * tau / 4.0);
    // A million and a quarter of a wave's length.
    assert!((wave_phase(4.0, 1.0, 4_000_001.0) - tau / 4.0).abs() < 1e-5);
    assert_eq!(wave_phase(4.0, 0.0, 1e6), 0.0);
}
