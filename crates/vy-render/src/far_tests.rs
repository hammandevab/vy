//! The reference's part of the far shadows (SPEC appendix L.24 and L.25):
//! a second shadow map where the first does not reach, what a `FAR`
//! costs, and that the one who draws does not trust it.

use vy_abi::m3;
use vy_dl::{Far, Mesh, Op, Scene};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, draw, far_scene, layer};
use crate::{ImageCache, Model};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The eye 200 above the ground looking straight down, x to the right and
/// z up the window, 100 units each way in view; the sun up and to the
/// right, so that what stands 10 high throws its shadow 10 to the left.
/// The first shadow map reaches 20 round the middle.
fn scene() -> Scene {
    Scene {
        view: [
            1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 200.0,
        ],
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 1.0,
        far: 400.0,
        sun_dir: [1.0, 1.0, 0.0],
        sun: [0.5, 0.5, 0.5],
        sky: [0.25, 0.25, 0.25],
        ground: [0.25, 0.25, 0.25],
        fog: [0.0, 0.0, 0.0],
        fog_start: 500.0,
        fog_full: 600.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 0.0],
        shadow_radius: 20.0,
        shadow_reach: 60.0,
        clear: [0.0, 0.0, 0.0],
    }
}

/// A box from `lo` to `hi`, each face its own four corners.
fn cuboid(lo: [f32; 3], hi: [f32; 3]) -> Model {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    for axis in 0..3 {
        for side in [0, 1] {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let first = positions.len() as u16;
            for (s, t) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                let mut p = [0.0; 3];
                p[axis] = if side == 0 { lo[axis] } else { hi[axis] };
                p[a] = if s == 0 { lo[a] } else { hi[a] };
                p[b] = if t == 0 { lo[b] } else { hi[b] };
                positions.push(p);
                let mut n = [0.0; 3];
                n[axis] = if side == 0 { -1.0 } else { 1.0 };
                normals.push(n);
            }
            indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    let n = positions.len();
    Model {
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![[255; 3]; n],
        len: 8 + 36 * n as u64 + 2 * indices.len() as u64,
        skin: None,
        positions,
        normals,
        indices,
    }
}

/// Model 1 the ground, 2 a box at the middle and 3 a box 60 to the right,
/// both 10 high.
fn cache() -> ImageCache {
    let mut images = ImageCache::empty(0);
    images
        .models
        .add(Model {
            positions: vec![
                [-150.0, 0.0, -150.0],
                [150.0, 0.0, -150.0],
                [150.0, 0.0, 150.0],
                [-150.0, 0.0, 150.0],
            ],
            normals: vec![[0.0, 1.0, 0.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            colors: vec![[255; 3]; 4],
            len: 8 + 36 * 4 + 2 * 6,
            skin: None,
            indices: vec![0, 2, 1, 0, 3, 2],
        })
        .unwrap();
    images
        .models
        .add(cuboid([-5.0, 0.0, -5.0], [5.0, 10.0, 5.0]))
        .unwrap();
    images
        .models
        .add(cuboid([55.0, 0.0, -5.0], [65.0, 10.0, 5.0]))
        .unwrap();
    images
}

fn mesh(model: u32, flags: i32) -> Mesh {
    Mesh {
        model,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: flags as u8,
    }
}

fn ops(far: Option<Far>) -> Vec<Op> {
    let mut ops = vec![
        Op::Scene(scene()),
        Op::Mesh(mesh(1, m3::RECEIVES)),
        Op::Mesh(mesh(2, m3::CASTS | m3::RECEIVES)),
        Op::Mesh(mesh(3, m3::CASTS | m3::RECEIVES)),
    ];
    ops.extend(far.map(Op::Far));
    ops
}

fn picture(ops: &[Op]) -> Vec<u8> {
    let images = cache();
    let l = layer(ops, &images).unwrap();
    draw(&l, 32, 32, 1.0, l.meshes.len())
}

fn px(p: &[u8], x: usize, y: usize) -> [u8; 3] {
    let i = 4 * (y * 32 + x);
    [p[i], p[i + 1], p[i + 2]]
}

const FAR: Far = Far {
    centre: [20.0, 0.0, 0.0],
    radius: 70.0,
    reach: 120.0,
};

/// SPEC-L.25.1, SPEC-L.25.2: the box 60 to the right is outside the first
/// map, and throws no shadow without a `FAR`; with one its shadow falls
/// left of it, from the second map. The box at the middle has the first
/// map's shadow either way, and the rest of the ground is lit.
#[test]
fn spec_l_25_2_the_second_map_shades_where_the_first_does_not_reach() {
    let first = picture(&ops(None));
    let both = picture(&ops(Some(FAR)));
    // Column 24 is the ground 50 to the right: left of the far box.
    let lum = |c: [u8; 3]| u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]);
    let (lit, shaded) = (px(&first, 24, 16), px(&both, 24, 16));
    assert!(
        lum(shaded) + 60 < lum(lit),
        "the far box's shadow: {shaded:?}, none: {lit:?}"
    );
    assert_eq!(shaded, px(&first, 14, 16), "as dark as the near shadow");
    // Column 14 is the ground 10 left of the middle, in the first map.
    assert_eq!(px(&both, 14, 16), px(&first, 14, 16));
    // The ground far from both boxes is lit as before.
    for x in [2, 8, 20, 30] {
        assert_eq!(px(&both, x, 16), px(&first, x, 16), "column {x}");
    }
}

/// SPEC-L.25.1, SPEC-L.21.2: a `CUT`'s holes are holes in the second map
/// too: the box out there, all of it cut away, throws no shadow.
#[test]
fn spec_l_25_1_a_cut_has_its_holes_in_the_second_map() {
    let mut images = cache();
    images = {
        let mut with = ImageCache::empty(1);
        with.models = images.models;
        let mut clear = crate::RgbaImage::new(4, 4);
        clear.data.fill(0);
        assert!(with.set_decoded(1, clear));
        with
    };
    let with = |far: Option<Far>, cut: bool| {
        let mut ops = vec![
            Op::Scene(scene()),
            Op::Mesh(mesh(1, m3::RECEIVES)),
            Op::Mesh(Mesh {
                image: 1,
                ..mesh(3, m3::CASTS | m3::RECEIVES)
            }),
        ];
        if cut {
            ops.push(Op::Cut(vy_dl::Cut {
                image: 1,
                edge: 0.5,
            }));
        }
        ops.extend(far.map(Op::Far));
        let l = layer(&ops, &images).unwrap();
        px(&draw(&l, 32, 32, 1.0, l.meshes.len()), 24, 16)
    };
    assert_ne!(
        with(Some(FAR), false),
        with(None, false),
        "whole, it shades"
    );
    assert_eq!(
        with(Some(FAR), true),
        with(None, true),
        "cut away, it does not"
    );
}

/// SPEC-L.24.4: the one who draws does not trust the list: two `FAR`, one
/// out of place or with a value out of range, and there is no layer; one
/// needs no `LOOK`.
#[test]
fn spec_l_24_4_the_drawer_does_not_trust_a_far() {
    let images = cache();
    assert_eq!(layer(&ops(Some(FAR)), &images).unwrap().far, Some(FAR));
    let mut twice = ops(Some(FAR));
    twice.push(Op::Far(FAR));
    assert!(layer(&twice, &images).is_none(), "two");
    let early = [Op::Scene(scene()), Op::Far(FAR), Op::Mesh(mesh(1, 0))];
    assert!(layer(&early, &images).is_none(), "before a MESH");
    for broken in [
        Far { radius: 0.0, ..FAR },
        Far {
            reach: f32::NAN,
            ..FAR
        },
        Far {
            centre: [3.0e6, 0.0, 0.0],
            ..FAR
        },
    ] {
        assert!(layer(&ops(Some(broken)), &images).is_none(), "{broken:?}");
    }
}

/// SPEC-L.24.5, SPEC-9.3.3: a `FAR` costs an op, and what casts a shadow
/// costs its boxes in the second map too; without anything that casts,
/// the op alone.
#[test]
fn spec_l_24_5_what_a_far_costs() {
    let images = cache();
    let units = |ops: &[Op]| {
        let l = layer(ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    // What casts costs its boxes in the map: those of FAR's are what a
    // scene with that map as its first has.
    let casts = |sc: Scene, flags: i32| {
        units(&[
            Op::Scene(sc),
            Op::Mesh(mesh(2, flags)),
            Op::Mesh(mesh(3, flags)),
        ])
    };
    let sc = far_scene(&scene(), &FAR);
    let texels = casts(sc, m3::CASTS | m3::RECEIVES) - casts(sc, m3::RECEIVES);
    assert!(texels > 100, "{texels}");
    assert_eq!(
        units(&ops(Some(FAR))),
        units(&ops(None)) + OP_UNITS + texels
    );
    let ground = |far: Option<Far>| {
        let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(1, m3::RECEIVES))];
        ops.extend(far.map(Op::Far));
        units(&ops)
    };
    assert_eq!(ground(Some(FAR)), ground(None) + OP_UNITS);
}
