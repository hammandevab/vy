//! The reference's part of the wind (SPEC appendix L.28 and L.29): each
//! vertex of a `MESH` or instance whose image has a `WIND` moved by its
//! height over the matrix's translation, the same in the picture, the pass
//! before it and the shadow map; what a `WIND` costs; and that the one who
//! draws does not trust it.

use vy_abi::m3;
use vy_dl::{Look, Many, Mesh, Op, Scene, Shade, Wind};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, draw, layer, sway, swayed};
use crate::{ImageCache, Model, RgbaImage};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The eye at z = −6 and a little up, looking along +z; the sun high and to
/// the side, so that the pole's shadow falls on the floor.
fn scene() -> Scene {
    Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 1.0, 6.0],
        focal: 32.0,
        centre: [24.0, 24.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [-0.6, 1.0, -0.3],
        sun: [1.0, 0.95, 0.9],
        sky: [0.3, 0.35, 0.4],
        ground: [0.2, 0.2, 0.2],
        fog: [0.0, 0.0, 0.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 0.0],
        shadow_radius: 6.0,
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

/// A thin pole from y = 0 to y = 2.4 at x = 0, facing the eye, in six
/// pieces so that it bends.
fn pole() -> Model {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    for i in 0..=6 {
        let y = 2.4 * i as f32 / 6.0;
        positions.push([-0.12, y, 0.0]);
        positions.push([0.12, y, 0.0]);
        uvs.push([0.0, 1.0 - i as f32 / 6.0]);
        uvs.push([1.0, 1.0 - i as f32 / 6.0]);
    }
    let mut indices = Vec::new();
    for i in 0..6u16 {
        let a = 2 * i;
        indices.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
    }
    let n = positions.len();
    Model {
        positions,
        normals: vec![[0.0, 0.0, -1.0]; n],
        uvs,
        colors: vec![[255; 3]; n],
        len: (8 + 36 * n + 2 * indices.len()) as u64,
        skin: None,
        indices,
    }
}

/// A floor at y = 0 round the pole.
fn floor() -> Model {
    Model {
        positions: vec![
            [-4.0, 0.0, -3.0],
            [4.0, 0.0, -3.0],
            [4.0, 0.0, 4.0],
            [-4.0, 0.0, 4.0],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![[200, 190, 170]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        indices: vec![0, 2, 1, 0, 3, 2],
    }
}

/// Image 1 a green; models 1 the pole, 2 the floor, then `more`.
fn cache(more: &[Model]) -> ImageCache {
    let mut green = RgbaImage::new(2, 2);
    for px in green.data.chunks_exact_mut(4) {
        px.copy_from_slice(&[90, 170, 80, 255]);
    }
    let png = green.encode_png().unwrap();
    let mut images = ImageCache::from_bytes(vec![png.clone(), png]);
    images.ensure(1);
    images.ensure(2);
    images.models.add(pole()).unwrap();
    images.models.add(floor()).unwrap();
    for m in more {
        images.models.add(m.clone()).unwrap();
    }
    images
}

fn mesh(model: u32, matrix: [f32; 12], image: u16) -> Mesh {
    Mesh {
        model,
        matrix,
        image,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: (m3::CASTS | m3::RECEIVES) as u8,
    }
}

/// The pole at `x`, 1.2 up from the floor's level and leaning nowhere.
fn at(x: f32) -> [f32; 12] {
    [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]
}

const BREEZE: Wind = Wind {
    image: 1,
    x: 0.6,
    z: 0.2,
    phase: 1.3,
};

/// SPEC-L.29.1: a vertex `h` over the matrix's translation goes to
/// `p + (x, 0, z) · h · s`, with `s` from where it lies along the wind;
/// the foot, what lies below it and everything in a still wind stay; the
/// normals are the model's turned into the world.
#[test]
fn spec_l_29_1_a_vertex_sways_by_its_height() {
    let model = Model {
        positions: vec![[0.0, 0.0, 0.0], [0.0, 2.0, 0.5], [1.0, -1.0, 0.0]],
        normals: vec![[0.0, 0.0, -2.0]; 3],
        uvs: vec![[0.0; 2]; 3],
        colors: vec![[255; 3]; 3],
        len: 8 + 36 * 3 + 6,
        skin: None,
        indices: vec![0, 1, 2],
    };
    let m = [1.0, 0.0, 0.0, 3.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, -2.0];
    let wind = Wind {
        image: 1,
        x: 0.3,
        z: -0.4,
        phase: 2.5,
    };
    let out = swayed(&model, &m, &wind);
    assert_eq!(out.positions[0], [3.0, 1.0, -2.0], "the foot");
    assert_eq!(out.positions[2], [4.0, 0.0, -2.0], "below the foot");
    let (p, h) = ([3.0f32, 3.0, -1.5], 2.0f32);
    let a = (0.3 * p[0] - 0.4 * p[2]) / 0.5;
    let s = 0.5 + 0.35 * (2.5 - 0.8 * a).sin() + 0.15 * (7.5 - 2.3 * a + 1.7).sin();
    let want = [p[0] + 0.3 * h * s, p[1], p[2] - 0.4 * h * s];
    for (got, want) in out.positions[1].iter().zip(want) {
        assert!((got - want).abs() < 1e-5, "{:?} {want:?}", out.positions[1]);
    }
    assert!(s > 0.5, "the test's vertex moves: {s}");
    assert_eq!(out.normals, vec![[0.0, 0.0, -1.0]; 3]);
    let still = swayed(
        &model,
        &m,
        &Wind {
            x: 0.0,
            z: 0.0,
            ..wind
        },
    );
    assert_eq!(still.positions[1], p);
    // The swing stays in 0–1.
    for i in 0..64 {
        for j in -32..32 {
            let s = sway(i as f32 * 0.1, j as f32 * 0.7);
            assert!((0.0..=1.0).contains(&s), "{s}");
        }
    }
}

/// SPEC-L.29.1: a `MESH` and each instance of a `MANY` with the image sway,
/// each from its own translation; one of another image does not.
#[test]
fn spec_l_29_1_meshes_and_instances_sway() {
    let images = cache(&[]);
    let many = Many {
        model: 1,
        image: 1,
        gloss: 0.0,
        flags: m3::CASTS as u8,
        instances: vec![(at(-1.0), [1.0; 3]), (at(1.0), [1.0; 3])],
    };
    let ops = [
        Op::Scene(scene()),
        Op::Mesh(mesh(1, at(0.0), 1)),
        Op::Mesh(mesh(2, IDENTITY, 2)),
        Op::Wind(BREEZE),
        Op::Many(many),
    ];
    let l = layer(&ops, &images).unwrap();
    let swaying: Vec<bool> = l.meshes.iter().map(|d| l.wind_for(d).is_some()).collect();
    assert_eq!(swaying, [true, false, true, true]);
}

fn picture(ops: &[Op], images: &ImageCache) -> Vec<u8> {
    let l = layer(ops, images).unwrap();
    draw(&l, 48, 48, 1.0, l.meshes.len())
}

/// SPEC-L.29.2: the swayed vertex is the vertex in the picture, the pass
/// before it and the shadow map: the pole with a `WIND` is drawn as the
/// model whose vertices already stand where the wind put them, and not as
/// the pole standing still.
#[test]
fn spec_l_29_2_the_swayed_vertex_is_everywhere() {
    let placed = at(0.4);
    let bent = swayed(&pole(), &placed, &BREEZE);
    let images = cache(&[bent]);
    let shade = Shade {
        ao_radius: 0.5,
        ao_strength: 0.6,
        soft: 1,
        sharp: 1,
        shafts: 0.0,
    };
    let list = |pole: Mesh, wind: bool| {
        let mut ops = vec![
            Op::Scene(scene()),
            Op::Mesh(pole),
            Op::Mesh(mesh(2, IDENTITY, 0)),
            Op::Look(look()),
            Op::Shade(shade),
        ];
        if wind {
            ops.push(Op::Wind(BREEZE));
        }
        ops
    };
    let windy = picture(&list(mesh(1, placed, 1), true), &images);
    let made = picture(&list(mesh(3, IDENTITY, 1), false), &images);
    let still = picture(&list(mesh(1, placed, 1), false), &images);
    assert_eq!(windy, made);
    let differ = windy
        .chunks_exact(4)
        .zip(still.chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        differ > 20,
        "the wind moves the pole and its shadow: {differ}"
    );
}

/// SPEC-L.28.4: the one who draws does not trust the list: two `WIND` for
/// an image, more than 64, or one with a value out of range, and there is
/// no layer; one needs no `LOOK`; one whose image is not there holds for
/// none.
#[test]
fn spec_l_28_4_the_drawer_does_not_trust_a_wind() {
    let images = cache(&[]);
    let with = |winds: &[Wind]| {
        let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(1, at(0.0), 1))];
        ops.extend(winds.iter().map(|w| Op::Wind(*w)));
        ops
    };
    let ops = with(&[BREEZE]);
    let l = layer(&ops, &images).unwrap();
    assert!(l.wind_for(&l.meshes[0]).is_some(), "no LOOK needed");
    assert!(layer(&with(&[BREEZE, BREEZE]), &images).is_none(), "two");
    let many: Vec<Wind> = (1..=65).map(|image| Wind { image, ..BREEZE }).collect();
    assert!(layer(&with(&many), &images).is_none(), "65");
    for broken in [
        Wind { image: 0, ..BREEZE },
        Wind { x: 1.5, ..BREEZE },
        Wind { z: -1.5, ..BREEZE },
        Wind {
            phase: 7.0,
            ..BREEZE
        },
        Wind {
            phase: f32::NAN,
            ..BREEZE
        },
    ] {
        assert!(layer(&with(&[broken]), &images).is_none(), "{broken:?}");
    }
    let gone = with(&[Wind { image: 9, ..BREEZE }]);
    let l = layer(&gone, &images).unwrap();
    assert!(l.winds.is_empty());
}

/// SPEC-L.28.5, SPEC-9.3.3: each `WIND` costs an op, one that does not
/// hold too, and the boxes are counted where it has the vertices: a sheet
/// it blows into the window costs the window.
#[test]
fn spec_l_28_5_what_a_wind_costs() {
    let images = cache(&[]);
    let units = |winds: &[Wind]| {
        let mut ops = vec![
            Op::Scene(scene()),
            Op::Mesh(mesh(1, at(0.0), 1)),
            Op::Mesh(mesh(2, IDENTITY, 0)),
        ];
        ops.extend(winds.iter().map(|w| Op::Wind(*w)));
        let l = layer(&ops, &images).unwrap();
        charge(&l, 48, 48, 1.0, u64::MAX).units
    };
    let plain = units(&[]);
    let strong = Wind {
        x: 1.0,
        z: 1.0,
        ..BREEZE
    };
    // What the same vertices cost where the wind has them, from a list
    // without one.
    let blown = |w: &Wind| {
        let images = cache(&[swayed(&pole(), &at(0.0), w)]);
        let ops = [
            Op::Scene(scene()),
            Op::Mesh(mesh(3, IDENTITY, 1)),
            Op::Mesh(mesh(2, IDENTITY, 0)),
        ];
        let l = layer(&ops, &images).unwrap();
        charge(&l, 48, 48, 1.0, u64::MAX).units
    };
    assert_ne!(blown(&strong), plain);
    assert_eq!(units(&[strong]), blown(&strong) + OP_UNITS);
    let gone = Wind { image: 9, ..BREEZE };
    assert_eq!(units(&[BREEZE, gone]), blown(&BREEZE) + 2 * OP_UNITS);
    // A sheet out of the window to the left, a thousand over its foot, each
    // corner where the wind takes it to one of the window's.
    let wind = Wind {
        x: 1.0,
        z: 0.0,
        ..BREEZE
    };
    let from = |to: f32, h: f32| {
        let (mut lo, mut hi) = (-1100.0f32, to);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if mid + h * sway(wind.phase, mid) < to {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    };
    let corner = |x: f32, y: f32| [from(x, 1000.0 + y), 1000.0 + y, -1.0];
    let sheet = Model {
        positions: vec![
            corner(-9.0, -9.0),
            corner(9.0, -9.0),
            corner(9.0, 9.0),
            corner(-9.0, 9.0),
        ],
        ..floor()
    };
    let foot = [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1000.0, 0.0, 0.0, 1.0, 0.0,
    ];
    let images = cache(&[sheet]);
    let cost = |winds: &[Wind]| {
        let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(3, foot, 1))];
        ops.extend(winds.iter().map(|w| Op::Wind(*w)));
        let l = layer(&ops, &images).unwrap();
        charge(&l, 48, 48, 1.0, u64::MAX).units
    };
    let map = cost(&[]) - 2 * OP_UNITS;
    assert_eq!(map, 0, "outside the window and the shadow map");
    assert!(
        cost(&[wind]) >= 3 * OP_UNITS + 2 * 48 * 48,
        "over all of it"
    );
}
