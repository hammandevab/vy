//! The reference's part of the cut-outs (SPEC appendix L.20 and L.21):
//! holes where an image's alpha is below its `CUT`'s edge, in the picture,
//! the pass before the layer and the shadow map; what a `CUT` costs; and
//! that the one who draws does not trust it.

use vy_abi::m3;
use vy_dl::{Cut, DisplayList, Many, Mesh, Op, Scene};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, layer, Depths};
use crate::{ImageCache, Model, RgbaImage, TextEngine};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The eye 10 above the floor looking straight down, x to the right and z
/// up the window; the sun up and to the right, so that what stands 2
/// above the floor throws its shadow 2 to the left.
fn scene() -> Scene {
    Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 10.0],
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [1.0, 1.0, 0.0],
        sun: [0.5, 0.5, 0.5],
        sky: [0.25, 0.25, 0.25],
        ground: [0.25, 0.25, 0.25],
        fog: [0.0, 0.0, 0.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 0.0],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.0, 0.0, 0.0],
    }
}

/// A square at height `y` facing up, `r` from the middle, the image along
/// x from its left edge (u 0) to its right (u 1).
fn square(y: f32, r: f32) -> Model {
    Model {
        positions: vec![[-r, y, -r], [r, y, -r], [r, y, r], [-r, y, r]],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        colors: vec![[255; 3]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

/// Image 1, 8 x 8 and red: its left half has alpha 0 and its right half
/// 255. Model 1 the floor, model 2 a lid 2 above it.
fn cache() -> ImageCache {
    let mut half = RgbaImage::new(8, 8);
    for (i, px) in half.data.chunks_exact_mut(4).enumerate() {
        let a = if i % 8 < 4 { 0 } else { 255 };
        px.copy_from_slice(&[255, 0, 0, a]);
    }
    let mut images = ImageCache::from_bytes(vec![half.encode_png().unwrap()]);
    images.ensure(1);
    images.models.add(square(0.0, 9.0)).unwrap();
    images.models.add(square(2.0, 2.0)).unwrap();
    images
}

fn floor() -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: (m3::RECEIVES | m3::CASTS) as u8,
    }
}

fn lid() -> Mesh {
    Mesh {
        model: 2,
        image: 1,
        ..floor()
    }
}

fn cut(edge: f32) -> Cut {
    Cut { image: 1, edge }
}

/// The floor and the lid, with `cuts` after them.
fn ops(cuts: &[Cut]) -> Vec<Op> {
    let mut ops = vec![Op::Scene(scene()), Op::Mesh(floor()), Op::Mesh(lid())];
    ops.extend(cuts.iter().map(|c| Op::Cut(*c)));
    ops
}

fn draw(dl: &DisplayList) -> Vec<u8> {
    crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &cache())
        .unwrap()
        .image
        .data
}

/// The floor and the lid, the lid with the image's `CUT` when `edge` is
/// one.
fn picture(edge: Option<f32>) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&floor(), 2, 4).unwrap();
    dl.mesh(&lid(), 2, 4).unwrap();
    if let Some(edge) = edge {
        dl.cut(&cut(edge)).unwrap();
    }
    dl.end().unwrap();
    draw(&dl)
}

fn px(p: &[u8], x: usize, y: usize) -> [u8; 3] {
    let i = 4 * (y * 32 + x);
    [p[i], p[i + 1], p[i + 2]]
}

/// SPEC-L.21.1: where the image's alpha is below the edge the lid is not
/// there and the floor shows through; where it is above, the lid is
/// drawn as without the `CUT`. A lid drawn as an instance of a `MANY` is
/// cut the same.
#[test]
fn spec_l_21_1_the_surface_is_not_there_below_the_edge() {
    let whole = picture(None);
    let cut = picture(Some(0.5));
    // Column 11 is over the lid's left half, column 21 over its right.
    let red = |c: [u8; 3]| c[0] > 40 && c[1] == 0 && c[2] == 0;
    assert!(red(px(&whole, 11, 16)), "{:?}", px(&whole, 11, 16));
    let through = px(&cut, 11, 16);
    assert!(
        through[0] == through[1] && through[1] == through[2] && through[0] > 0,
        "the floor through the hole: {through:?}"
    );
    assert_eq!(px(&cut, 21, 16), px(&whole, 21, 16), "the lid's right half");
    // Beyond the lid nothing changes but the shadow (SPEC-L.21.2).
    assert_eq!(px(&cut, 28, 16), px(&whole, 28, 16));
    // The highest edge keeps only what is fully there.
    assert_eq!(px(&picture(Some(1.0)), 21, 16), px(&whole, 21, 16));
    // The lid as an instance.
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&floor(), 2, 4).unwrap();
    dl.cut(&cut_of(1, 0.5)).unwrap();
    let many = Many {
        model: 2,
        image: 1,
        gloss: 0.0,
        flags: (m3::RECEIVES | m3::CASTS) as u8,
        instances: vec![(IDENTITY, [1.0; 3])],
    };
    dl.many(&many, 2, 4).unwrap();
    dl.end().unwrap();
    assert_eq!(draw(&dl), cut, "a MANY's instance");
}

fn cut_of(image: u16, edge: f32) -> Cut {
    Cut { image, edge }
}

/// SPEC-L.21.2: the lid's hole is a hole in the shadow map too, so the
/// floor below the hole's own shadow is lit, while the shadow of the
/// part that is there falls where it did, seen through the hole; and in
/// the pass before the layer the hole has the floor's depth.
#[test]
fn spec_l_21_2_the_hole_is_in_the_shadow_and_the_pass() {
    let whole = picture(None);
    let cut = picture(Some(0.5));
    let lum = |c: [u8; 3]| u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2]);
    // Column 6 is the floor 3 to the left: in the whole lid's shadow, and
    // lit when the lid's left half is not there.
    let (dark, lit) = (px(&whole, 6, 16), px(&cut, 6, 16));
    assert!(lum(lit) > lum(dark) + 60, "{lit:?} {dark:?}");
    assert_eq!(lit, px(&cut, 2, 16), "as the floor far from the lid");
    // Column 11 shows the floor through the hole, in the shadow of the
    // lid's right half.
    assert_eq!(px(&cut, 11, 16), dark, "the shadow seen through the hole");
    // The pass: the lid's depth 8 where it is there, the floor's 10
    // through the hole.
    let images = cache();
    for (cuts, left) in [(vec![], 8.0), (vec![cut_of(1, 0.5)], 10.0)] {
        let ops = ops(&cuts);
        let l = layer(&ops, &images).unwrap();
        let dp = Depths::draw(&l.meshes, l.scene, 32, 32, 1.0, Some(&l));
        let z = |x: usize| dp.z[16 * 32 + x];
        assert!((z(11) - left).abs() < 1e-3, "{cuts:?}: {}", z(11));
        assert!((z(21) - 8.0).abs() < 1e-3, "{cuts:?}: {}", z(21));
    }
}

/// SPEC-L.20.4: the one who draws does not trust the list: two `CUT` for
/// one image, more than 64, one out of place, with image 0 or an edge out
/// of range, and there is no layer. A `CUT` needs no `LOOK`; one whose
/// image is not there holds for no `MESH`.
#[test]
fn spec_l_20_4_the_drawer_does_not_trust_a_cut() {
    let images = cache();
    let c = cut(0.5);
    assert_eq!(layer(&ops(&[c]), &images).unwrap().cut_of(1), Some(0.5));
    assert!(layer(&ops(&[c, c]), &images).is_none(), "two for one image");
    let many: Vec<Cut> = (1..=65).map(|i| cut_of(i, 0.5)).collect();
    assert!(layer(&ops(&many), &images).is_none(), "65");
    assert!(layer(&ops(&many[..64]), &images).is_some(), "64");
    for broken in [
        cut_of(0, 0.5),
        cut(0.0),
        cut(0.005),
        cut(1.5),
        cut(f32::NAN),
        cut(f32::INFINITY),
    ] {
        assert!(layer(&ops(&[broken]), &images).is_none(), "{broken:?}");
    }
    let mut late = ops(&[]);
    late.push(Op::Many(Many {
        model: 2,
        image: 1,
        gloss: 0.0,
        flags: 0,
        instances: vec![(IDENTITY, [1.0; 3])],
    }));
    late.push(Op::Cut(c));
    assert!(layer(&late, &images).is_none(), "after a MANY");
    let mut first = vec![Op::Scene(scene()), Op::Cut(c), Op::Mesh(floor())];
    assert!(layer(&first, &images).is_none(), "before a MESH");
    first.remove(2);
    assert!(layer(&first, &images).is_some(), "with no MESH");
    // Image 9 is not there: the CUT holds for none.
    let missing = ops(&[cut_of(9, 0.5)]);
    let gone = layer(&missing, &images).unwrap();
    assert_eq!(gone.cut_of(9), None);
    assert!(gone.meshes.iter().all(|d| gone.cut_for(d).is_none()));
}

/// SPEC-L.20.5, SPEC-9.3.3: each `CUT` costs an op, one that does not
/// hold too.
#[test]
fn spec_l_20_5_what_a_cut_costs() {
    let images = cache();
    let units = |cuts: &[Cut]| {
        let ops = ops(cuts);
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let plain = units(&[]);
    assert_eq!(units(&[cut(0.5)]), plain + OP_UNITS);
    assert_eq!(
        units(&[cut(0.5), cut_of(9, 0.5)]),
        plain + 2 * OP_UNITS,
        "one whose image is not there"
    );
}

/// SPEC-L.21.2, SPEC-L.7.3: a drawing's lines follow the holes, since
/// they come from the pass before the layer: the edge of the lid's hole
/// is a line, where the whole lid has none.
#[test]
fn spec_l_21_2_a_drawings_lines_follow_the_holes() {
    use crate::scene3d::ink_lines;
    use vy_dl::{Look, Toon};
    let images = cache();
    let toon = Toon {
        bands: 3,
        soft: 0.08,
        shadow: [0.55, 0.45, 0.65],
        flat: 0.6,
        ink: 1.0,
        ink_rgb: [0.0; 3],
        edge: 0.03,
        crease: 0.0,
    };
    let lines = |cuts: &[Cut]| {
        let mut ops = vec![
            Op::Scene(scene()),
            Op::Mesh(floor()),
            Op::Mesh(lid()),
            Op::Look(Look {
                exposure: 1.0,
                bloom: 0.0,
                bloom_from: 1.0,
                haze: 0.0,
            }),
            Op::Toon(toon),
        ];
        ops.extend(cuts.iter().map(|c| Op::Cut(*c)));
        let l = layer(&ops, &images).unwrap();
        let dp = Depths::draw(&l.meshes, l.scene, 32, 32, 1.0, Some(&l));
        ink_lines(&dp, &toon, 32, 32, 1.0)
    };
    let row = |on: &[f32]| {
        (0..32)
            .filter(|&x| on[16 * 32 + x] > 0.0)
            .collect::<Vec<_>>()
    };
    let whole = lines(&[]);
    let cut = lines(&[cut(0.5)]);
    assert!(!row(&whole).contains(&16), "{:?}", row(&whole));
    assert!(row(&cut).contains(&16), "{:?}", row(&cut));
    // The lid as an instance of a MANY, after the CUT.
    let ops = vec![
        Op::Scene(scene()),
        Op::Mesh(floor()),
        Op::Look(Look {
            exposure: 1.0,
            bloom: 0.0,
            bloom_from: 1.0,
            haze: 0.0,
        }),
        Op::Toon(toon),
        Op::Cut(cut_of(1, 0.5)),
        Op::Many(Many {
            model: 2,
            image: 1,
            gloss: 0.0,
            flags: (m3::RECEIVES | m3::CASTS) as u8,
            instances: vec![(IDENTITY, [1.0; 3])],
        }),
    ];
    let l = layer(&ops, &images).unwrap();
    let dp = Depths::draw(&l.meshes, l.scene, 32, 32, 1.0, Some(&l));
    let many = ink_lines(&dp, &toon, 32, 32, 1.0);
    assert_eq!(row(&many), row(&cut), "a MANY's instance");
}

/// A grating 64 x 64, red, of upright bars: `on` of every `of` columns.
fn grating(on: usize, of: usize) -> RgbaImage {
    let mut img = RgbaImage::new(64, 64);
    for (i, px) in img.data.chunks_exact_mut(4).enumerate() {
        let a = if i % 64 % of < on { 255 } else { 0 };
        px.copy_from_slice(&[255, 0, 0, a]);
    }
    img
}

/// SPEC-L.21.1: the edge in each size of an image leaves as large a part
/// of it, as it is read, as there is of the image's own: a whole image is
/// whole with room to spare, and one with nothing at its edge has nothing
/// in any size.
#[test]
fn spec_l_21_1_the_edge_of_each_size_keeps_the_part_that_is_there() {
    let edges = |img: RgbaImage, edge: f32| {
        let mut images = ImageCache::empty(1);
        assert!(images.set_decoded(1, img));
        let t = images.mips(1).unwrap();
        let holes = t.holes(edge);
        // The part of each size that is there, read at 256 x 256 places.
        let parts: Vec<f32> = (0..t.levels())
            .map(|l| {
                let at = |i: usize| (i as f32 + 0.5) / 256.0;
                let there = (0..256 * 256)
                    .filter(|i| {
                        let a = t.sample4(at(i % 256), at(i / 256), l as f32, false)[3];
                        a >= holes.edges[l]
                    })
                    .count();
                there as f32 / 65_536.0
            })
            .collect();
        (holes.edges, parts)
    };
    // Bars two wide of six, and one of three: a third, down to where a
    // texel holds more than one bar and the space beside it.
    for (on, of) in [(2, 6), (1, 3), (2, 8), (4, 8), (6, 8)] {
        let (e, parts) = edges(grating(on, of), 0.5);
        assert_eq!(e[0], 0.5, "the image's own size has the CUT's edge");
        for l in 0..2 {
            assert!(
                (parts[l] - parts[0]).abs() < 0.12,
                "{on} of {of}, size {l}: {parts:?}"
            );
        }
        assert!(parts.iter().all(|&p| p > 0.0), "{on} of {of}: {parts:?}");
    }
    let (e, parts) = edges(grating(3, 3), 0.9);
    assert_eq!(e[1..], [0.5; 10]);
    assert!(parts.iter().all(|&p| p == 1.0));
    let (e, parts) = edges(grating(0, 3), 0.01);
    assert_eq!(e, [0.01; 11]);
    assert!(parts.iter().all(|&p| p == 0.0));
}

/// SPEC-L.21.1: far away, where a pixel holds several of its bars, a
/// grating that is an eighth there is still there, in the picture and in
/// the pass before the layer: with one edge for all sizes none of it is.
#[test]
fn spec_l_21_1_a_sparse_grating_does_not_vanish_far_away() {
    let mut images = ImageCache::empty(1);
    assert!(images.set_decoded(1, grating(1, 8)));
    images.models.add(square(0.0, 9.0)).unwrap();
    images.models.add(square(2.0, 2.0)).unwrap();
    // The lid is 4 across seen from 8: 16 pixels, four columns in each.
    let ops = ops(&[cut_of(1, 0.5)]);
    let l = layer(&ops, &images).unwrap();
    let dp = Depths::draw(&l.meshes, l.scene, 32, 32, 1.0, Some(&l));
    let there = dp.z.iter().filter(|&&z| (z - 8.0).abs() < 1e-3).count();
    assert!(
        (16..=128).contains(&there),
        "{there} of the lid's 256 pixels"
    );
    let p = crate::scene3d::draw(&l, 32, 32, 1.0, l.meshes.len());
    let red = p
        .chunks_exact(4)
        .filter(|c| c[0] > 40 && c[1] == 0 && c[2] == 0)
        .count();
    assert!((16..=128).contains(&red), "{red} red of 256");
}
