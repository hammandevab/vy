//! The reference's part of the clouds' shadow (SPEC appendix L.30 and
//! L.31): an image over the sun's light, laid along the sun onto the
//! ground, that takes the sun from what receives shadow where it is dark,
//! with or without a shadow map; what a `CLOUDS` costs; and that the one
//! who draws does not trust it.

use vy_abi::m3;
use vy_dl::{Clouds, Look, Mesh, Op, Scene};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, cloud_factor, draw, layer};
use crate::{ImageCache, Model, RgbaImage};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The eye 6 up, looking straight down at the floor; the sun straight
/// above.
fn scene() -> Scene {
    Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 6.0],
        focal: 16.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [1.0, 1.0, 1.0],
        sky: [0.1, 0.1, 0.1],
        ground: [0.1, 0.1, 0.1],
        fog: [0.0, 0.0, 0.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 0.0],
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

/// A floor at y = 0, 8 on a side, facing up.
fn floor() -> Model {
    Model {
        positions: vec![
            [-4.0, 0.0, -4.0],
            [4.0, 0.0, -4.0],
            [4.0, 0.0, 4.0],
            [-4.0, 0.0, 4.0],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0; 2]; 4],
        colors: vec![[255; 3]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        indices: vec![0, 2, 1, 0, 3, 2],
    }
}

/// Image 1 two stripes, the left half dark (0) and the right light
/// (255), 4 x 4; image 2 the same 4 x 2, not square.
fn cache() -> ImageCache {
    let stripes = |w: u32, h: u32| {
        let mut img = RgbaImage::new(w, h);
        for (i, px) in img.data.chunks_exact_mut(4).enumerate() {
            let v = if (i as u32 % w) < w / 2 { 0 } else { 255 };
            px.copy_from_slice(&[v, v, v, 255]);
        }
        img.encode_png().unwrap()
    };
    let mut images = ImageCache::from_bytes(vec![stripes(4, 4), stripes(4, 2)]);
    images.ensure(1);
    images.ensure(2);
    images.models.add(floor()).unwrap();
    images
}

fn mesh(flags: i32) -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: flags as u8,
    }
}

const OVER: Clouds = Clouds {
    image: 1,
    scale: 8.0,
    x: 0.5,
    z: 0.0,
    strength: 0.8,
};

fn picture(flags: i32, clouds: Option<Clouds>) -> Vec<u8> {
    let images = cache();
    let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(flags)), Op::Look(look())];
    ops.extend(clouds.map(Op::Clouds));
    let l = layer(&ops, &images).unwrap();
    draw(&l, 32, 32, 1.0, l.meshes.len())
}

/// The red of the pixel at `(x, 16)`.
fn red(p: &[u8], x: usize) -> u8 {
    p[4 * (16 * 32 + x)]
}

/// SPEC-L.31.1, SPEC-L.31.2: `k` is `1 − strength · (1 − m)`, with `m` the
/// image's mean read along the sun onto y = 0, in its widths, repeated and
/// bilinear in its own size; the sun's height counts as at least 1/16.
#[test]
fn spec_l_31_1_the_share_the_clouds_let_through() {
    let images = cache();
    let t = images.mips(1).unwrap();
    let c = Clouds {
        x: 0.0,
        strength: 1.0,
        ..OVER
    };
    let up = [0.0, 1.0, 0.0];
    // u = 1/8 and 5/8: the middle of the dark half and of the light.
    assert_eq!(cloud_factor(&c, &t, up, [1.0, 0.0, 0.0]), 0.0);
    assert_eq!(cloud_factor(&c, &t, up, [5.0, 3.0, 0.0]), 1.0);
    // Repeated: a width further is the same.
    assert_eq!(cloud_factor(&c, &t, up, [9.0, 0.0, 9.0]), 0.0);
    // Between the two halves, bilinear.
    let edge = cloud_factor(&c, &t, up, [4.0, 0.0, 0.0]);
    assert!((edge - 0.5).abs() < 1e-6, "{edge}");
    // Half strength takes half.
    let half = cloud_factor(&Clouds { strength: 0.5, ..c }, &t, up, [1.0, 0.0, 0.0]);
    assert!((half - 0.5).abs() < 1e-6, "{half}");
    // Along the sun: a point 2 up under a sun at 45 degrees towards +x
    // reads 2 back along x.
    let slant = [
        core::f32::consts::FRAC_1_SQRT_2,
        core::f32::consts::FRAC_1_SQRT_2,
        0.0,
    ];
    let a = cloud_factor(&c, &t, slant, [7.0, 2.0, 0.0]);
    assert_eq!(a, cloud_factor(&c, &t, up, [5.0, 0.0, 0.0]));
    // A sun on the horizon counts as 1/16 high.
    let low = cloud_factor(&c, &t, [1.0, 0.0, 0.0], [17.0, 1.0, 0.0]);
    assert_eq!(low, cloud_factor(&c, &t, up, [1.0, 0.0, 0.0]));
}

/// SPEC-L.31.1: what receives shadow loses the sun where the image is
/// dark, also in a list with nothing that casts; what does not receive
/// keeps it, and without `CLOUDS` the floor is even.
#[test]
fn spec_l_31_1_the_clouds_darken_what_receives() {
    let receives = m3::RECEIVES;
    let plain = picture(receives, None);
    assert_eq!(red(&plain, 10), red(&plain, 21));
    let clouded = picture(receives, Some(OVER));
    // Pixel 10 sees x = −2.1 on the floor, u = 0.24: the dark half; pixel
    // 21 sees x = 2.1, u = 0.76: the light half, which lets all through.
    assert!(
        u32::from(red(&clouded, 10)) + 40 < u32::from(red(&clouded, 21)),
        "{} {}",
        red(&clouded, 10),
        red(&clouded, 21)
    );
    assert_eq!(red(&clouded, 21), red(&plain, 21), "the light half");
    assert_eq!(picture(0, Some(OVER)), picture(0, None), "not receiving");
}

/// SPEC-L.30.4: the one who draws does not trust the list: two `CLOUDS`
/// or one with a value out of range, and there is no layer; one whose
/// image is not there or not square does not hold.
#[test]
fn spec_l_30_4_the_drawer_does_not_trust_clouds() {
    let images = cache();
    let with = |clouds: &[Clouds]| {
        let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(m3::RECEIVES))];
        ops.extend(clouds.iter().map(|c| Op::Clouds(*c)));
        ops
    };
    let ops = with(&[OVER]);
    assert_eq!(
        layer(&ops, &images).unwrap().clouds,
        Some(OVER),
        "no LOOK needed"
    );
    assert!(layer(&with(&[OVER, OVER]), &images).is_none(), "two");
    for broken in [
        Clouds { image: 0, ..OVER },
        Clouds { scale: 0.0, ..OVER },
        Clouds { x: 1.5, ..OVER },
        Clouds {
            strength: f32::NAN,
            ..OVER
        },
    ] {
        assert!(layer(&with(&[broken]), &images).is_none(), "{broken:?}");
    }
    for image in [2, 9] {
        let ops = with(&[Clouds { image, ..OVER }]);
        assert_eq!(layer(&ops, &images).unwrap().clouds, None, "image {image}");
    }
}

/// SPEC-L.30.5, SPEC-9.3.3: a `CLOUDS` costs an op, one that does not
/// hold too.
#[test]
fn spec_l_30_5_what_clouds_cost() {
    let images = cache();
    let units = |clouds: Option<Clouds>| {
        let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(m3::RECEIVES))];
        ops.extend(clouds.map(Op::Clouds));
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let plain = units(None);
    assert_eq!(units(Some(OVER)), plain + OP_UNITS);
    assert_eq!(units(Some(Clouds { image: 2, ..OVER })), plain + OP_UNITS);
}
