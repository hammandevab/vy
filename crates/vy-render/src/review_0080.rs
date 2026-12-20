//! Granskning 0080 (PR #33, SPEC-9.3.3: ett ljus kostar bara där det når):
//! tests the reviewer wrote, each named for the finding on
//! `docs/reviews/0080-ljus-rackvidd.md` it shows. They test the code as it
//! is; where the code and SPEC.md part, the comment says what the
//! sentences give.

use std::time::Instant;

use vy_abi::m3;
use vy_dl::{DisplayList, Glass, Light, Mesh, Scene};

use crate::raster::{render, OP_UNITS};
use crate::scene3d::{charge, layer, reaching};
use crate::{ImageCache, Model, RgbaImage, TextEngine};

const SIDE: u32 = 32;

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// An eye at the origin along +z, 32 x 32 at focal 32: at z = 5 a pixel
/// is 5/32 of a metre. No sun, sky, ground or fog, and black `clear`, so
/// that a wall is black but for the point lights.
fn dark() -> Scene {
    Scene {
        view: IDENTITY,
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.0, 0.0, -1.0],
        sun: [0.0; 3],
        sky: [0.0; 3],
        ground: [0.0; 3],
        fog: [0.0; 3],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 5.0],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.0; 3],
    }
}

/// A white quad facing the eye, two triangles: (0, 1, 2) and (0, 2, 3).
fn quad(corners: [[f32; 3]; 4]) -> Model {
    Model {
        positions: corners.to_vec(),
        normals: vec![[0.0, 0.0, -1.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![[255; 3]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
        skin: None,
    }
}

/// One small triangle facing the eye, drawn `times` times over.
fn many(times: usize) -> Model {
    Model {
        positions: vec![[0.0, 0.0, 5.0], [0.1, 0.0, 5.0], [0.0, 0.1, 5.0]],
        normals: vec![[0.0, 0.0, -1.0]; 3],
        uvs: vec![[0.0, 0.0]; 3],
        colors: vec![[255; 3]; 3],
        indices: (0..times).flat_map(|_| [0u16, 1, 2]).collect(),
        len: (8 + 3 * 36 + 6 * times) as u64,
        skin: None,
    }
}

fn lit(model: u32, dx: f32) -> Mesh {
    let mut matrix = IDENTITY;
    matrix[3] = dx;
    Mesh {
        model,
        matrix,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: 0,
    }
}

fn light(at: [f32; 3], reach: f32) -> Light {
    Light {
        at,
        color: [64.0; 3],
        reach,
    }
}

fn list(sc: &Scene, meshes: &[(Mesh, u64)], lights: &[Light], glass: &[(Glass, u64)]) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(sc).unwrap();
    for (m, triangles) in meshes {
        dl.mesh(m, *triangles, 4).unwrap();
    }
    for l in lights {
        dl.light(l).unwrap();
    }
    for (g, triangles) in glass {
        dl.glass(g, *triangles, 4).unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

fn picture(list: &[u8], images: &ImageCache) -> RgbaImage {
    render(list, SIDE, SIDE, 1.0, &mut TextEngine::new(), images)
        .unwrap()
        .image
}

fn units(list: &[u8], images: &ImageCache) -> u64 {
    let ops = vy_dl::decode(list).unwrap();
    let lay = layer(&ops, images).unwrap();
    charge(&lay, SIDE, SIDE, 1.0, u64::MAX).units
}

/// H.3.1's weight of a light at distance `d` with reach `reach`.
fn weight(d: f32, reach: f32) -> f32 {
    (1.0 - (d / reach).powi(4)).max(0.0).powi(2) / (1.0 + d * d)
}

/// Fynd 1. SPEC-D.7.2 (frozen) computes a pixel's colour "i pixelns mitt
/// ... också när mitten ligger utanför triangeln", and SPEC-H.3.1 adds
/// each light's `w` at that point `p`. A centre outside the triangle can
/// be outside its box too, and nearer a light than its reach when the box
/// is not: the reference left that light out there, the rules (and the
/// GPU path, which interpolates at the centre and loops over every light)
/// do not.
///
/// A white wall ends at x = 1/32 m (16.2 in the window, z = 5). Pixel
/// (16, 15) has one of its four samples, (2, 6)/16, on the wall; its
/// centre, (16.5, 15.5), is the point (0.078125, 0.078125, 5), off the
/// wall. A light 0.1 m in front of that point is 0.1104 m from the wall's
/// box. With reach 0.110 it reaches the centre (w ≈ 0.0995, times colour
/// 64 is more than 1: the sample is 255) but not the box; with reach 0.111
/// it reaches both. By the rules the pixel is (255 + 2) / 4 = 64 either
/// way. The reference gives 0 with 0.110 and 64 with 0.111: a thousandth
/// of a metre more reach moves it 64 levels, past SPEC-11.3.3's 16.
#[test]
fn review_0080_a_light_short_of_the_box_still_reaches_a_centre_outside_it() {
    let edge = 1.0 / 32.0;
    let mut images = ImageCache::empty(0);
    images
        .models
        .add(quad([
            [-9.0, -9.0, 5.0],
            [edge, -9.0, 5.0],
            [edge, 9.0, 5.0],
            [-9.0, 9.0, 5.0],
        ]))
        .unwrap();
    let centre = [0.078125f32, 0.078125, 5.0];
    let at = [centre[0], centre[1], 4.9];
    // The light from the box: 0.046875 across, 0.1 in front.
    let from_box = (0.046875f32 * 0.046875 + 0.1 * 0.1).sqrt();
    assert!(0.110 < from_box && from_box < 0.111, "{from_box}");
    let tri = [[-9.0, -9.0, 5.0], [edge, -9.0, 5.0], [edge, 9.0, 5.0]];
    assert_eq!(reaching(&[light(at, 0.110)], tri), 0, "short of the box");
    assert_eq!(reaching(&[light(at, 0.111)], tri), 1, "into the box");
    // By H.3.1 at the centre: d = 0.1, and 64 · w saturates the sample.
    for reach in [0.110, 0.111] {
        assert!(64.0 * weight(0.1, reach) > 1.0);
    }
    let by_the_rules = ((255u16 + 2) / 4) as u8;
    let px = |reach: f32| {
        let l = list(&dark(), &[(lit(1, 0.0), 2)], &[light(at, reach)], &[]);
        picture(&l, &images).pixel(16, 15).unwrap()[0]
    };
    let without = {
        let l = list(&dark(), &[(lit(1, 0.0), 2)], &[], &[]);
        picture(&l, &images).pixel(16, 15).unwrap()[0]
    };
    assert_eq!(without, 0, "the wall is black without the light");
    assert_eq!(
        px(0.111),
        by_the_rules,
        "reaching the box: lit by the rules"
    );
    // The finding: the rules give 64 here too, and the reference gave 0.
    // Rättat (byggagenten): a pixel with fewer than four samples on its
    // triangle is lit by every light, so it is 64.
    assert_eq!(
        px(0.110),
        by_the_rules,
        "short of the box: lit at the centre"
    );
}

/// Fråga 3. `charge` counts large layers on several threads; the lights'
/// share must not depend on that. 60 meshes of 1 000 triangles (60 000,
/// past the 50 000 where it splits) at different places among lights of
/// different reach cost what each costs alone, summed in order.
#[test]
fn review_0080_the_charge_on_threads_is_the_sum_of_the_meshes() {
    let mut images = ImageCache::empty(0);
    images.models.add(many(1000)).unwrap();
    let lights = [
        light([0.0, 0.0, 4.5], 1.0),
        light([0.5, 0.0, 4.5], 0.6),
        light([1.0, 0.05, 5.0], 0.2),
        light([-1.0, 0.0, 4.0], 1.2),
        light([2.0, 0.0, 5.0], 0.01),
    ];
    let meshes: Vec<(Mesh, u64)> = (0..60)
        .map(|i| (lit(1, -1.5 + 0.05 * i as f32), 1000))
        .collect();
    let whole = list(&dark(), &meshes, &lights, &[]);
    let together = units(&whole, &images);
    assert_eq!(together, units(&whole, &images), "the same twice");
    let ops = OP_UNITS * (1 + lights.len() as u64);
    let alone: u64 = meshes
        .iter()
        .map(|m| units(&list(&dark(), &[*m], &lights, &[]), &images) - ops)
        .sum();
    assert_eq!(together, ops + alone);
    // The lights matter: not what no light costs, nor all five everywhere.
    let none = units(&list(&dark(), &meshes, &[], &[]), &images);
    assert!(none + ops - OP_UNITS < together, "{none} {together}");
    let boxes = none - OP_UNITS - 60 * OP_UNITS;
    assert!(together < OP_UNITS * (1 + 5 + 60) + boxes * 9 / 4);
}

/// Fråga 5. The cap stays: sixteen lights that reach every triangle make a
/// lit wall cost five times its boxes, and sixteen that reach none cost
/// only their ops; a GLASS that is not `olyst` is counted the same way,
/// one that is is not. No value can make `reaching` wrong: SPEC-H.2.3
/// keeps `at` and `reach` finite with magnitudes up to 2^20, and the
/// world within 3 · 2^40 + 2^20, so the squares stay finite in `f32`.
#[test]
fn review_0080_sixteen_lights_cost_at_most_five_times() {
    let mut images = ImageCache::empty(0);
    let wall = quad([
        [-9.0, -9.0, 5.0],
        [9.0, -9.0, 5.0],
        [9.0, 9.0, 5.0],
        [-9.0, 9.0, 5.0],
    ]);
    images.models.add(wall.clone()).unwrap();
    images.models.add(wall).unwrap();
    let far_and_wide = vec![light([5.0e5, -5.0e5, 5.0e5], m3::MAX_MAGNITUDE); 16];
    let tiny = vec![light([0.0, 0.0, 4.9], 1.0 / 1_048_576.0); 16];
    let boxes = 2 * u64::from(SIDE * SIDE);
    let ops = |lights: u64| OP_UNITS * (2 + lights);
    let wall_with =
        |lights: &[Light]| units(&list(&dark(), &[(lit(1, 0.0), 2)], lights, &[]), &images);
    assert_eq!(wall_with(&[]), ops(0) + boxes);
    assert_eq!(wall_with(&far_and_wide), ops(16) + 5 * boxes);
    assert_eq!(wall_with(&tiny), ops(16) + boxes);
    let pane = |flags: i32| Glass {
        model: 2,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        opacity: 0.5,
        flags: flags as u8,
    };
    let glass_with = |flags: i32, lights: &[Light]| {
        units(&list(&dark(), &[], lights, &[(pane(flags), 2)]), &images)
    };
    assert_eq!(glass_with(m3::ADDITIVE, &far_and_wide), ops(16) + 5 * boxes);
    assert_eq!(glass_with(m3::ADDITIVE, &tiny), ops(16) + boxes);
    assert_eq!(glass_with(m3::UNLIT, &far_and_wide), ops(16) + boxes);
}

/// Fynd 2. The charge is worked out for every mesh in every frame, before
/// any is cut, and now tests every light against every triangle: with a
/// million triangles and sixteen lights that is sixteen million box tests
/// a frame in the process that draws the window. Out of reach the lights
/// add only their ops to the units; the time, which the units do not
/// show, is printed for the review page (in release on two cores: 3–6 ms
/// without a light, 11–18 with four, 22–35 with sixteen). Rättat
/// (byggagenten): each light is tried against each mesh's box first, and
/// a triangle only against those that reach its mesh; out of reach the
/// lights add no time (about 3–6 ms with sixteen).
#[test]
fn review_0080_a_million_lit_triangles_are_charged_with_every_light() {
    let mut images = ImageCache::empty(0);
    images.models.add(many(1000)).unwrap();
    let meshes: Vec<(Mesh, u64)> = (0..1000).map(|_| (lit(1, 0.0), 1000)).collect();
    let far = vec![light([100.0, 100.0, 100.0], 1.0); 16];
    let timed = |lights: &[Light]| {
        let l = list(&dark(), &meshes, lights, &[]);
        let ops = vy_dl::decode(&l).unwrap();
        let lay = layer(&ops, &images).unwrap();
        let started = Instant::now();
        let got = charge(&lay, 1280, 800, 1.0, u64::MAX).units;
        (got, started.elapsed())
    };
    let (none, t0) = timed(&[]);
    let (four, t4) = timed(&far[..4]);
    let (sixteen, t16) = timed(&far);
    eprintln!("charge of 10^6 triangles: no light {t0:?}, 4 lights {t4:?}, 16 lights {t16:?}");
    assert_eq!(four, none + 4 * OP_UNITS, "out of reach: only their ops");
    assert_eq!(
        sixteen,
        none + 16 * OP_UNITS,
        "out of reach: only their ops"
    );
}
