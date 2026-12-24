//! ABI 1.9 (SPEC bilaga L.28 and L.29, vind): the GPU sways a `WIND`'s
//! vertices as the reference does, within SPEC-11.3.3's tolerance, in the
//! picture, the shadow map and the pass before it. ritstil.rs's floor and
//! wall, a meadow of grass blades drawn as a `MANY` and a tall reed as a
//! `MESH`, all of one image, in a wind across the eye; then with soft
//! shadows and the shadow in corners, so that the pass before the layer
//! sways too; and with ink lines, which the meadow has none of its own
//! of (SPEC-L.17.2). Drawn by [`crate::motor2::run`].

use vy_dl::{DisplayList, Look, Many, Shade, Toon, Wind};
use vy_render::{ImageCache, Model, RgbaImage};

use crate::ritstil::{mesh, scene, IDENTITY};
use crate::Case;

/// A blade of grass from y = 0 to y = 1, narrowing to its tip, in four
/// pieces so that it bends, facing −z.
fn blade() -> Model {
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut colors = Vec::new();
    for i in 0..=4 {
        let t = i as f32 / 4.0;
        let half = 0.06 * (1.0 - 0.85 * t);
        positions.push([-half, t, 0.0]);
        positions.push([half, t, 0.0]);
        uvs.push([0.0, 1.0 - t]);
        uvs.push([1.0, 1.0 - t]);
        let g = (150.0 + 90.0 * t) as u8;
        colors.push([g / 2, g, g / 3]);
        colors.push([g / 2, g, g / 3]);
    }
    let mut indices = Vec::new();
    for i in 0..4u16 {
        let a = 2 * i;
        indices.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
    }
    let n = positions.len();
    Model {
        positions,
        normals: vec![[0.0, 0.2, -0.98]; n],
        uvs,
        colors,
        len: (8 + 36 * n + 2 * indices.len()) as u64,
        skin: None,
        indices,
    }
}

/// Image 1 a pale green; models 1 to 4 ritstil.rs's, 5 the blade.
fn images() -> ImageCache {
    let mut green = RgbaImage::new(4, 4);
    for (i, px) in green.data.chunks_exact_mut(4).enumerate() {
        let g = if i % 3 == 0 { 210 } else { 235 };
        px.copy_from_slice(&[g - 40, g, g - 90, 255]);
    }
    let mut images = ImageCache::from_bytes(vec![green.encode_png().unwrap()]);
    images.ensure(1);
    for m in crate::ritstil::models() {
        images.models.add(m).unwrap();
    }
    images.models.add(blade()).unwrap();
    images
}

/// A blade at `(x, z)`, `tall` high, turned `turn` radians about y.
fn placed(x: f32, z: f32, tall: f32, turn: f32) -> [f32; 12] {
    let (s, c) = turn.sin_cos();
    [c, 0.0, s, x, 0.0, tall, 0.0, 0.0, -s, 0.0, c, z]
}

/// The floor, the wall, the meadow and the reed of image 1, the `LOOK`,
/// `shaded` soft shadows and the shadow in corners, and the `WIND`.
fn list(shaded: bool, lined: bool) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(1, IDENTITY, 0.1), 2, 4).unwrap();
    dl.mesh(&mesh(2, IDENTITY, 0.1), 2, 4).unwrap();
    let mut reed = mesh(5, placed(1.4, 0.6, 2.6, 0.3), 0.0);
    reed.image = 1;
    dl.mesh(&reed, 8, 10).unwrap();
    dl.look(&Look {
        exposure: 1.1,
        bloom: 0.3,
        bloom_from: 1.0,
        haze: 0.6,
    })
    .unwrap();
    if shaded {
        dl.shade(&Shade {
            ao_radius: 0.4,
            ao_strength: 0.5,
            soft: 2,
            sharp: 1,
            shafts: 0.0,
        })
        .unwrap();
    }
    if lined {
        dl.toon(&Toon {
            bands: 2,
            soft: 0.05,
            shadow: [0.6, 0.55, 0.85],
            flat: 0.6,
            ink: 1.0,
            ink_rgb: [0.03, 0.02, 0.04],
            edge: 0.02,
            crease: 50.0,
        })
        .unwrap();
    }
    dl.wind(&Wind {
        image: 1,
        x: 0.35,
        z: 0.12,
        phase: 1.1,
    })
    .unwrap();
    let mut instances = Vec::new();
    for row in 0..5 {
        for col in 0..9 {
            let (x, z) = (-2.0 + 0.45 * col as f32, -1.5 + 0.5 * row as f32);
            let wobble = ((row * 9 + col) as f32 * 1.7).sin();
            let x = x + 0.12 * wobble;
            let tall = 0.6 + 0.35 * (0.5 + 0.5 * wobble);
            instances.push((placed(x, z, tall, 0.4 * wobble), [1.0; 3]));
        }
    }
    let meadow = Many {
        model: 5,
        image: 1,
        gloss: 0.0,
        flags: (vy_abi::m3::CASTS
            | vy_abi::m3::RECEIVES
            | if lined { vy_abi::m3::UNLINED } else { 0 }) as u8,
        instances,
    };
    dl.many(&meadow, 8, 10).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// The cases of WIND.
pub fn cases() -> Vec<Case> {
    vec![
        (
            "a meadow and a reed in the wind",
            list(false, false),
            images(),
        ),
        (
            "the same with soft shadows and the shadow in corners",
            list(true, false),
            images(),
        ),
        (
            "the same with lines, none on the meadow",
            list(true, true),
            images(),
        ),
    ]
}
