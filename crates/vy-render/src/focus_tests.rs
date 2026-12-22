//! The reference's part of the layer's depth of field (SPEC appendix L.8
//! and L.9): how soft each pixel is, the soft part and its weights, what a
//! `FOCUS` costs, and that the one who draws does not trust it.

use vy_dl::{DisplayList, Focus, Look, Mesh, Op, Scene, Shade, Toon};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, focused, layer, softness, Depths};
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
        shadow_centre: [0.0, 0.0, 5.0],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.6, 0.7, 0.9],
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

fn focus(distance: f32, blur: f32) -> Focus {
    Focus {
        distance,
        sharp: 1.0,
        range: 4.0,
        blur,
        size: 2,
    }
}

/// Two squares facing the eye at depth 8, side by side: a red one from
/// pixel 8 to 16 across and a blue one from 16 to 24, from 8 to 24 down,
/// in a 32 x 32 window.
fn halves() -> Model {
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    for (left, rgb) in [(-2.0, [220, 40, 30]), (0.0, [30, 60, 220])] {
        for (x, y) in [(0.0, -2.0), (2.0, -2.0), (2.0, 2.0), (0.0, 2.0)] {
            positions.push([left + x, y, 8.0]);
            colors.push(rgb);
        }
    }
    Model {
        normals: vec![[0.0, 0.0, -1.0]; 8],
        uvs: vec![[0.0, 0.0]; 8],
        colors,
        len: 8 + 36 * 8 + 2 * 12,
        skin: None,
        positions,
        indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
    }
}

fn mesh() -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: 0,
    }
}

fn cache() -> ImageCache {
    let mut images = ImageCache::empty(0);
    images.models.add(halves()).unwrap();
    images
}

fn list(focus: Option<Focus>, shade: Option<Shade>, toon: Option<Toon>) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(), 4, 8).unwrap();
    dl.look(&look()).unwrap();
    if let Some(sh) = shade {
        dl.shade(&sh).unwrap();
    }
    if let Some(t) = toon {
        dl.toon(&t).unwrap();
    }
    if let Some(f) = focus {
        dl.focus(&f).unwrap();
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

fn pixel(p: &[u8], x: usize, y: usize) -> [u8; 3] {
    let at = 4 * (y * 32 + x);
    [p[at], p[at + 1], p[at + 2]]
}

/// SPEC-L.9.1: a pixel is soft by `blur · clamp((|d − distance| − sharp) /
/// range, 0, 1)`, with `d` the pass's depth, or the scene's `far` where
/// the pixel has no surface.
#[test]
fn spec_l_9_1_how_soft_a_pixel_is() {
    let dp = Depths {
        z: vec![8.0, f32::INFINITY, 20.0, 3.0, 9.5],
        n: vec![[0.0; 3]; 5],
        unlined: vec![false; 5],
    };
    let f = Focus {
        distance: 8.0,
        sharp: 2.0,
        range: 10.0,
        blur: 0.8,
        size: 1,
    };
    let t = softness(&dp, &f, 100.0);
    let want = [0.0, 0.8, 0.8, 0.8 * 0.3, 0.0];
    for (got, want) in t.iter().zip(want) {
        assert!((got - want).abs() < 1e-6, "{t:?}");
    }
}

/// SPEC-L.9.2, SPEC-L.9.3: the soft part is weighted by how soft each
/// pixel is: a sharp pixel stays as it is and gives nothing to the soft
/// ones beside it, so a soft half next to a sharp one keeps its own
/// colour; where all of it is soft a pattern is spread out; and a pixel
/// half soft moves half way.
#[test]
fn spec_l_9_2_the_soft_part_is_weighted() {
    let (w, h) = (16usize, 16usize);
    let red = [1.0, 0.0, 0.0];
    let blue = [0.0, 0.0, 1.0];
    // Left half sharp and red, right half soft and blue.
    let pixels: Vec<[f32; 3]> = (0..w * h)
        .map(|i| if i % w < 8 { red } else { blue })
        .collect();
    let t: Vec<f32> = (0..w * h)
        .map(|i| if i % w < 8 { 0.0 } else { 1.0 })
        .collect();
    for size in 1..=4u8 {
        let out = focused(&pixels, &t, size, w, h);
        for (i, (o, p)) in out.iter().zip(&pixels).enumerate() {
            for c in 0..3 {
                assert!((o[c] - p[c]).abs() < 1e-5, "size {size}, pixel {i}: {o:?}");
            }
        }
    }
    // Stripes one pixel wide, all soft: spread out to their mean.
    let stripes: Vec<[f32; 3]> = (0..w * h)
        .map(|i| if i % 2 == 0 { [1.0; 3] } else { [0.0; 3] })
        .collect();
    let out = focused(&stripes, &vec![1.0; w * h], 2, w, h);
    let mid = out[8 * w + 8][0];
    assert!((mid - 0.5).abs() < 0.02, "{mid}");
    // Half soft: half way from the pixel to the mean.
    let out = focused(&stripes, &vec![0.5; w * h], 2, w, h);
    let lit = out[8 * w + 8][0];
    assert!((lit - 0.75).abs() < 0.02, "{lit}");
}

/// SPEC-L.9.3, SPEC-L.9.4: with the squares at the distance they stay as
/// they are drawn without a `FOCUS`, and the sky around them, soft, takes
/// nothing of them; with the distance at the sky (`far`) the red and the
/// blue run into each other where they meet, and the sky, sharp now,
/// takes nothing of them. With `blur` 0 the layer is drawn as without.
#[test]
fn spec_l_9_3_sharp_at_the_distance_and_soft_away_from_it() {
    let plain = picture(&list(None, None, None));
    let sharp = picture(&list(Some(focus(8.0, 1.0)), None, None));
    let none = picture(&list(Some(focus(60.0, 0.0)), None, None));
    let soft = picture(&list(Some(focus(100.0, 1.0)), None, None));
    assert_eq!(sharp, plain);
    assert_eq!(none, plain);
    let (red, blue) = (pixel(&plain, 15, 16), pixel(&plain, 16, 16));
    assert!(red[0] > 100 && red[2] < 60, "{red:?}");
    assert!(blue[2] > 100 && blue[0] < 60, "{blue:?}");
    // Soft: each side takes of the other where they meet.
    let (a, b) = (pixel(&soft, 15, 16), pixel(&soft, 16, 16));
    assert!(a[2] > red[2] + 20 && a[0] < red[0], "{a:?} {red:?}");
    assert!(b[0] > blue[0] + 20 && b[2] < blue[2], "{b:?} {blue:?}");
    // The sky beside them, sharp, is the sky.
    assert_eq!(pixel(&soft, 6, 16), pixel(&plain, 6, 16));
    assert_eq!(pixel(&soft, 7, 16), pixel(&plain, 7, 16));
    assert_eq!(pixel(&soft, 16, 5), pixel(&plain, 16, 5));
}

/// SPEC-L.9.4: the glow is made of the soft picture: a bright pixel made
/// soft glows less than the same pixel sharp.
#[test]
fn spec_l_9_4_the_glow_is_made_of_the_soft_picture() {
    let (w, h) = (16usize, 16usize);
    let mut pixels = vec![[0.1f32; 3]; w * h];
    pixels[8 * w + 8] = [40.0; 3];
    let soft = focused(&pixels, &vec![1.0; w * h], 2, w, h);
    let glow = |p: &[[f32; 3]]| crate::scene3d::bloom(p, w, h, 1.0)[8 * w + 8][0];
    assert!(soft[8 * w + 8][0] < 10.0);
    assert!(glow(&soft) < glow(&pixels));
}

/// SPEC-L.8.4: the one who draws does not trust the list: a `FOCUS`
/// without a `LOOK`, two of them, one out of place or with a value out of
/// range, and there is no layer.
#[test]
fn spec_l_8_4_the_drawer_does_not_trust_a_focus() {
    let images = cache();
    let sc = scene();
    let f = focus(8.0, 1.0);
    let ok = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Look(look()),
        Op::Focus(f),
    ];
    assert!(layer(&ok, &images).is_some());
    let no_look = [Op::Scene(sc), Op::Mesh(mesh()), Op::Focus(f)];
    assert!(layer(&no_look, &images).is_none());
    let twice = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Look(look()),
        Op::Focus(f),
        Op::Focus(f),
    ];
    assert!(layer(&twice, &images).is_none());
    let before_look = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Focus(f),
        Op::Look(look()),
    ];
    assert!(layer(&before_look, &images).is_none());
    let toon = Toon {
        bands: 2,
        soft: 0.0,
        shadow: [0.5; 3],
        flat: 0.0,
        ink: 1.0,
        ink_rgb: [0.0; 3],
        edge: 0.02,
        crease: 0.0,
    };
    let before_toon = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Look(look()),
        Op::Focus(f),
        Op::Toon(toon),
    ];
    assert!(layer(&before_toon, &images).is_none());
    for broken in [
        Focus { size: 0, ..f },
        Focus { size: 5, ..f },
        Focus { range: 0.0, ..f },
        Focus { blur: 1.5, ..f },
        Focus {
            distance: f32::NAN,
            ..f
        },
    ] {
        let ops = [
            Op::Scene(sc),
            Op::Mesh(mesh()),
            Op::Look(look()),
            Op::Focus(broken),
        ];
        assert!(layer(&ops, &images).is_none(), "{broken:?}");
    }
}

/// SPEC-L.8.5, SPEC-9.3.3: a `FOCUS` costs an op; with `blur` over 0 a
/// unit a pixel more and the pass before the layer, as a `SHADE` that has
/// the pass, and the pass once with a `SHADE` or a `TOON` that has it.
#[test]
fn spec_l_8_5_what_a_focus_costs() {
    let images = cache();
    let units = |bytes: &[u8]| {
        let ops = vy_dl::decode(bytes).unwrap();
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let plain = units(&list(None, None, None));
    assert_eq!(
        units(&list(Some(focus(8.0, 0.0)), None, None)),
        plain + OP_UNITS
    );
    let shade = Shade {
        ao_radius: 0.5,
        ao_strength: 0.5,
        soft: 0,
        sharp: 1,
        shafts: 0.0,
    };
    assert_eq!(
        units(&list(Some(focus(8.0, 1.0)), None, None)),
        units(&list(None, Some(shade), None))
    );
    assert_eq!(
        units(&list(Some(focus(8.0, 1.0)), Some(shade), None)),
        units(&list(None, Some(shade), None)) + OP_UNITS + 32 * 32
    );
}
