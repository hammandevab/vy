//! The reference's part of the rim light (SPEC appendix L.10 and L.11):
//! where the edge is, that only the image's surfaces have it, what a `RIM`
//! costs, and that the one who draws does not trust it.

use vy_dl::{DisplayList, Look, Mesh, Op, Rim, Scene};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, layer};
use crate::{ImageCache, Model, RgbaImage, TextEngine};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The sun straight ahead of the eye, a little high: behind what it sees.
fn scene() -> Scene {
    Scene {
        view: IDENTITY,
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.0, 0.3, 1.0],
        sun: [1.0, 0.9, 0.7],
        sky: [0.2, 0.2, 0.25],
        ground: [0.1, 0.1, 0.1],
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

/// A ball of radius 3 at depth 10, its normals smooth, dark grey.
fn ball() -> Model {
    let (rings, around) = (24u16, 32u16);
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    for r in 0..=rings {
        let phi = std::f32::consts::PI * f32::from(r) / f32::from(rings);
        for a in 0..=around {
            let theta = 2.0 * std::f32::consts::PI * f32::from(a) / f32::from(around);
            let n = [phi.sin() * theta.cos(), phi.cos(), phi.sin() * theta.sin()];
            positions.push([3.0 * n[0], 3.0 * n[1], 10.0 + 3.0 * n[2]]);
            normals.push(n);
        }
    }
    let row = around + 1;
    for r in 0..rings {
        for a in 0..around {
            let (p, q) = (r * row + a, (r + 1) * row + a);
            indices.extend([p, p + 1, q, p + 1, q + 1, q]);
        }
    }
    let n = positions.len();
    Model {
        uvs: vec![[0.5, 0.5]; n],
        colors: vec![[60, 60, 60]; n],
        len: 8 + 36 * n as u64 + 2 * indices.len() as u64,
        positions,
        normals,
        indices,
        skin: None,
    }
}

fn mesh(image: u16) -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: 0,
    }
}

fn cache() -> ImageCache {
    let mut white = RgbaImage::new(2, 2);
    white.data.fill(255);
    let png = white.encode_png().unwrap();
    let mut images = ImageCache::from_bytes(vec![png.clone(), png]);
    for id in [1, 2] {
        images.ensure(id);
    }
    images.models.add(ball()).unwrap();
    images
}

fn rim(image: u16) -> Rim {
    Rim {
        image,
        strength: 3.0,
        width: 0.4,
    }
}

fn list(image: u16, rims: &[Rim]) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(image), 24 * 32 * 2, 25 * 33).unwrap();
    dl.look(&look()).unwrap();
    for r in rims {
        dl.rim(r).unwrap();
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

fn lum(p: &[u8], x: usize, y: usize) -> u32 {
    let at = 4 * (y * 32 + x);
    u32::from(p[at]) + u32::from(p[at + 1]) + u32::from(p[at + 2])
}

/// SPEC-L.11.1: with the sun behind the ball, a `RIM` for its image makes
/// its outline light and leaves its middle, which faces the eye, as it
/// is; a `RIM` for another image leaves it all as it is.
#[test]
fn spec_l_11_1_the_edge_is_light_where_the_ball_turns_away() {
    let plain = picture(&list(1, &[]));
    let rimmed = picture(&list(1, &[rim(1)]));
    let other = picture(&list(1, &[rim(2)]));
    assert_eq!(other, plain);
    // The ball's middle, facing the eye: no edge.
    assert_eq!(lum(&rimmed, 16, 16), lum(&plain, 16, 16));
    // Its outline, ten pixels from the middle (radius 3 at depth 10 is
    // 32 · 3 / √91, ten pixels): light.
    for (x, y) in [(6, 16), (25, 16), (9, 8), (22, 8)] {
        assert!(
            lum(&rimmed, x, y) > lum(&plain, x, y) + 60,
            "({x}, {y}): {} against {}",
            lum(&rimmed, x, y),
            lum(&plain, x, y)
        );
    }
    // Outside the ball: the sky as it was.
    assert_eq!(lum(&rimmed, 1, 1), lum(&plain, 1, 1));
}

/// SPEC-L.11.1: with the sun before the eye, at its back, there is no
/// backlight and no edge.
#[test]
fn spec_l_11_1_no_edge_with_the_sun_at_the_eye_s_back() {
    let images = cache();
    let mut sc = scene();
    sc.sun_dir = [0.0, 0.3, -1.0];
    let draw = |rims: &[Rim]| {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&sc).unwrap();
        dl.mesh(&mesh(1), 24 * 32 * 2, 25 * 33).unwrap();
        dl.look(&look()).unwrap();
        for r in rims {
            dl.rim(r).unwrap();
        }
        dl.end().unwrap();
        crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image
            .data
    };
    assert_eq!(draw(&[rim(1)]), draw(&[]));
}

/// SPEC-L.10.4: the one who draws does not trust the list: a `RIM`
/// without a `LOOK`, two for one image, one out of place or with a value
/// out of range, and there is no layer.
#[test]
fn spec_l_10_4_the_drawer_does_not_trust_a_rim() {
    let images = cache();
    let sc = scene();
    let ok = [
        Op::Scene(sc),
        Op::Mesh(mesh(1)),
        Op::Look(look()),
        Op::Rim(rim(1)),
        Op::Rim(rim(2)),
    ];
    assert!(layer(&ok, &images).is_some());
    let no_look = [Op::Scene(sc), Op::Mesh(mesh(1)), Op::Rim(rim(1))];
    assert!(layer(&no_look, &images).is_none());
    let twice = [
        Op::Scene(sc),
        Op::Mesh(mesh(1)),
        Op::Look(look()),
        Op::Rim(rim(1)),
        Op::Rim(rim(1)),
    ];
    assert!(layer(&twice, &images).is_none());
    let before_look = [
        Op::Scene(sc),
        Op::Mesh(mesh(1)),
        Op::Rim(rim(1)),
        Op::Look(look()),
    ];
    assert!(layer(&before_look, &images).is_none());
    let mut many = vec![Op::Scene(sc), Op::Mesh(mesh(1)), Op::Look(look())];
    many.extend((1..=65).map(|i| Op::Rim(rim(i))));
    assert!(layer(&many, &images).is_none());
    for broken in [
        Rim { image: 0, ..rim(1) },
        Rim {
            width: 0.0,
            ..rim(1)
        },
        Rim {
            strength: f32::NAN,
            ..rim(1)
        },
    ] {
        let ops = [
            Op::Scene(sc),
            Op::Mesh(mesh(1)),
            Op::Look(look()),
            Op::Rim(broken),
        ];
        assert!(layer(&ops, &images).is_none(), "{broken:?}");
    }
}

/// SPEC-L.10.5, SPEC-9.3.3: each `RIM` costs an op.
#[test]
fn spec_l_10_5_what_a_rim_costs() {
    let images = cache();
    let units = |bytes: &[u8]| {
        let ops = vy_dl::decode(bytes).unwrap();
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let plain = units(&list(1, &[]));
    assert_eq!(units(&list(1, &[rim(1)])), plain + OP_UNITS);
    assert_eq!(units(&list(1, &[rim(1), rim(2)])), plain + 2 * OP_UNITS);
}

/// SPEC-L.11.1: a surface seen from its back, its normal pointing away
/// from the eye, has no edge light.
#[test]
fn spec_l_11_1_no_edge_on_a_surface_seen_from_its_back() {
    let mut images = cache();
    let mut inside = ball();
    for n in &mut inside.normals {
        *n = n.map(|v| -v);
    }
    let id = images.models.add(inside).unwrap();
    let draw = |rims: &[Rim]| {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&scene()).unwrap();
        let m = Mesh {
            model: id,
            ..mesh(1)
        };
        dl.mesh(&m, 24 * 32 * 2, 25 * 33).unwrap();
        dl.look(&look()).unwrap();
        for r in rims {
            dl.rim(r).unwrap();
        }
        dl.end().unwrap();
        crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image
            .data
    };
    assert_eq!(lum(&draw(&[rim(1)]), 16, 16), lum(&draw(&[]), 16, 16));
}
