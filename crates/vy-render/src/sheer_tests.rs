//! The reference's part of the translucency (SPEC appendix L.26 and
//! L.27): the sun's light through a surface's back, held back by what
//! shades the back, only for the image's surfaces; what a `SHEER` costs;
//! and that the one who draws does not trust it.

use vy_abi::m3;
use vy_dl::{Bend, Clouds, Look, Mesh, Op, Scene, Sheer};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, draw, layer};
use crate::{ImageCache, Model, RgbaImage, Skin};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The eye at z = −5 looking along +z; the sun behind the sail, a little
/// up.
fn scene() -> Scene {
    Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 5.0],
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.0, 0.3, 1.0],
        sun: [1.0, 0.8, 0.6],
        sky: [0.2, 0.2, 0.25],
        ground: [0.1, 0.1, 0.1],
        fog: [0.0, 0.0, 0.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 1.0],
        shadow_radius: 8.0,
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

/// A square at z = `z`, `r` from the middle, facing the eye.
fn square(z: f32, r: f32) -> Model {
    Model {
        positions: vec![[-r, -r, z], [r, -r, z], [r, r, z], [-r, r, z]],
        normals: vec![[0.0, 0.0, -1.0]; 4],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        colors: vec![[255; 3]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

/// Image 1 a light canvas, image 2 the same and image 3 black; model 1 the
/// sail at z = 0, model 2 a board behind it, between it and the sun, and
/// model 3 the sail with a joint.
fn cache() -> ImageCache {
    let mut canvas = RgbaImage::new(4, 4);
    for px in canvas.data.chunks_exact_mut(4) {
        px.copy_from_slice(&[240, 230, 210, 255]);
    }
    let png = canvas.encode_png().unwrap();
    canvas.data.chunks_exact_mut(4).for_each(|px| {
        px.copy_from_slice(&[0, 0, 0, 255]);
    });
    let black = canvas.encode_png().unwrap();
    let mut images = ImageCache::from_bytes(vec![png.clone(), png, black]);
    images.ensure(1);
    images.ensure(2);
    images.ensure(3);
    images.models.add(square(0.0, 2.0)).unwrap();
    images
        .models
        .add(Model {
            positions: vec![
                [-4.0, -3.0, 3.0],
                [4.0, -3.0, 3.0],
                [4.0, 5.0, 3.0],
                [-4.0, 5.0, 3.0],
            ],
            ..square(3.0, 4.0)
        })
        .unwrap();
    images
        .models
        .add(Model {
            skin: Some(Skin {
                joints: 1,
                of: vec![[0; 4]; 4],
                weights: vec![[255, 0, 0, 0]; 4],
            }),
            ..square(0.0, 2.0)
        })
        .unwrap();
    images
}

fn sail(image: u16) -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: m3::RECEIVES as u8,
    }
}

fn board() -> Mesh {
    Mesh {
        model: 2,
        image: 0,
        flags: (m3::CASTS | m3::RECEIVES) as u8,
        ..sail(0)
    }
}

/// The sail of `image`, `shaded` the board behind it, the `LOOK` and
/// `sheers`.
fn ops(image: u16, shaded: bool, sheers: &[Sheer]) -> Vec<Op> {
    let mut ops = vec![Op::Scene(scene()), Op::Mesh(sail(image))];
    if shaded {
        ops.push(Op::Mesh(board()));
    }
    ops.push(Op::Look(look()));
    ops.extend(sheers.iter().map(|s| Op::Sheer(*s)));
    ops
}

fn picture(ops: &[Op]) -> Vec<u8> {
    let images = cache();
    let l = layer(ops, &images).unwrap();
    draw(&l, 32, 32, 1.0, l.meshes.len())
}

fn px(p: &[u8]) -> [u8; 3] {
    let i = 4 * (16 * 32 + 16);
    [p[i], p[i + 1], p[i + 2]]
}

const THROUGH: Sheer = Sheer {
    image: 1,
    amount: 1.0,
};

/// SPEC-L.27.1: the sail, seen from the side away from the sun, is lit by
/// the sky alone without a `SHEER`, and warm and bright with one, more
/// with a larger amount; a sail of another image is as without.
#[test]
fn spec_l_27_1_the_sun_comes_through_the_back() {
    let dark = px(&picture(&ops(1, false, &[])));
    let lit = px(&picture(&ops(1, false, &[THROUGH])));
    let lum = |c: [u8; 3]| u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]);
    assert!(lum(lit) > lum(dark) + 150, "{lit:?} {dark:?}");
    assert!(lit[0] > lit[2], "the sun's warm colour: {lit:?}");
    let more = px(&picture(&ops(
        1,
        false,
        &[Sheer {
            amount: 2.0,
            ..THROUGH
        }],
    )));
    assert!(lum(more) > lum(lit), "{more:?} {lit:?}");
    assert_eq!(px(&picture(&ops(2, false, &[THROUGH]))), dark);
}

/// SPEC-L.27.1: what shades the sail's back from the sun holds the light
/// back: with the board between them the sail is as without a `SHEER`.
#[test]
fn spec_l_27_1_a_shaded_back_lets_nothing_through() {
    let dark = picture(&ops(1, true, &[]));
    let shaded = picture(&ops(1, true, &[THROUGH]));
    assert_eq!(px(&shaded), px(&dark));
}

/// SPEC-L.27.1: the shadow on the back is read with the point moved out on
/// that side: a sail that casts a shadow does not lie in its own.
#[test]
fn spec_l_27_1_a_sail_does_not_shade_its_own_back() {
    let casting = |sheers: &[Sheer]| {
        let mut ops = ops(1, false, sheers);
        ops[1] = Op::Mesh(Mesh {
            flags: (m3::CASTS | m3::RECEIVES) as u8,
            ..sail(1)
        });
        px(&picture(&ops))
    };
    assert_eq!(
        casting(&[THROUGH]),
        px(&picture(&ops(1, false, &[THROUGH])))
    );
    assert_ne!(casting(&[THROUGH]), casting(&[]));
}

/// SPEC-L.27.1, SPEC-L.31.1: what the clouds keep of the sun does not come
/// through either: under a black sky of full strength the sail is as
/// without a `SHEER`.
#[test]
fn spec_l_27_1_the_clouds_shade_what_comes_through() {
    let under = |strength: f32| {
        let mut ops = ops(1, false, &[THROUGH]);
        ops.push(Op::Clouds(Clouds {
            image: 3,
            scale: 8.0,
            x: 0.0,
            z: 0.0,
            strength,
        }));
        px(&picture(&ops))
    };
    assert_eq!(under(1.0), px(&picture(&ops(1, false, &[]))));
    assert_eq!(under(0.0), px(&picture(&ops(1, false, &[THROUGH]))));
}

/// SPEC-L.27.1: a `BEND` is let through as a `MESH` is.
#[test]
fn spec_l_27_1_a_bent_sail_lets_the_sun_through() {
    let bent = |sheers: &[Sheer]| {
        let mut ops = vec![Op::Scene(scene()), Op::Look(look())];
        ops.extend(sheers.iter().map(|s| Op::Sheer(*s)));
        ops.push(Op::Bend(Bend {
            mesh: Mesh {
                model: 3,
                ..sail(1)
            },
            joints: vec![IDENTITY],
        }));
        px(&picture(&ops))
    };
    let (dark, lit) = (bent(&[]), bent(&[THROUGH]));
    let sum = |c: [u8; 3]| c.map(u32::from).iter().sum::<u32>();
    assert!(sum(lit) > sum(dark) + 150, "{lit:?} {dark:?}");
}

/// SPEC-L.26.4: the one who draws does not trust the list: a `SHEER`
/// without a `LOOK`, two for one image, more than 64, or one with a value
/// out of range, and there is no layer; one whose image is not there holds
/// for none.
#[test]
fn spec_l_26_4_the_drawer_does_not_trust_a_sheer() {
    let images = cache();
    assert_eq!(
        layer(&ops(1, false, &[THROUGH]), &images)
            .unwrap()
            .sheer_of(1),
        Some(1.0)
    );
    let no_look = [Op::Scene(scene()), Op::Mesh(sail(1)), Op::Sheer(THROUGH)];
    assert!(layer(&no_look, &images).is_none(), "no LOOK");
    assert!(
        layer(&ops(1, false, &[THROUGH, THROUGH]), &images).is_none(),
        "two"
    );
    let many: Vec<Sheer> = (1..=65).map(|image| Sheer { image, ..THROUGH }).collect();
    assert!(layer(&ops(1, false, &many[..64]), &images).is_some());
    assert!(layer(&ops(1, false, &many), &images).is_none(), "65");
    for broken in [
        Sheer {
            image: 0,
            amount: 1.0,
        },
        Sheer {
            amount: 5.0,
            ..THROUGH
        },
        Sheer {
            amount: f32::NAN,
            ..THROUGH
        },
    ] {
        assert!(
            layer(&ops(1, false, &[broken]), &images).is_none(),
            "{broken:?}"
        );
    }
    let gone = Sheer {
        image: 9,
        amount: 1.0,
    };
    let list = ops(1, false, &[gone]);
    assert_eq!(layer(&list, &images).unwrap().sheer_of(9), None);
}

/// SPEC-L.26.5, SPEC-9.3.3: each `SHEER` costs an op, one that does not
/// hold too.
#[test]
fn spec_l_26_5_what_a_sheer_costs() {
    let images = cache();
    let units = |sheers: &[Sheer]| {
        let ops = ops(1, false, sheers);
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let plain = units(&[]);
    assert_eq!(units(&[THROUGH]), plain + OP_UNITS);
    let gone = Sheer {
        image: 9,
        amount: 1.0,
    };
    assert_eq!(units(&[THROUGH, gone]), plain + 2 * OP_UNITS);
}
