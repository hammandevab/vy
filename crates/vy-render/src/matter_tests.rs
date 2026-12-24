//! The reference's part of the material (SPEC appendix L.18 and L.19):
//! the map's red as the gloss and its blue as a glow, only for the image's
//! surfaces, what a `MATTER` costs, and that the one who draws does not
//! trust it.

use vy_dl::{DisplayList, Look, Matter, Mesh, Op, Scene};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, layer};
use crate::{ImageCache, Model, RgbaImage, TextEngine};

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
        sky: [0.5, 0.5, 0.6],
        ground: [0.2, 0.15, 0.1],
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

/// A square facing the eye at depth 8 over most of a 32 x 32 window.
fn square() -> Model {
    let positions = vec![
        [-3.0, -3.0, 8.0],
        [3.0, -3.0, 8.0],
        [3.0, 3.0, 8.0],
        [-3.0, 3.0, 8.0],
    ];
    Model {
        normals: vec![[0.0, 0.0, -1.0]; 4],
        uvs: vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        colors: vec![[160, 120, 90]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        positions,
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut img = RgbaImage::new(w, h);
    for px in img.data.chunks_exact_mut(4) {
        px.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
    }
    img.encode_png().unwrap()
}

/// Image 1 grey, the colour; image 2 a map that glows and does not shine;
/// image 3 a map that shines and does not glow; image 4 a map 4 x 2;
/// image 5 a map of metal that shines.
fn cache() -> ImageCache {
    let mut images = ImageCache::from_bytes(vec![
        png(4, 4, [200, 200, 200]),
        png(4, 4, [0, 0, 255]),
        png(4, 4, [255, 0, 0]),
        png(4, 2, [0, 0, 255]),
        png(4, 4, [255, 255, 0]),
    ]);
    for id in 1..=5 {
        images.ensure(id);
    }
    images.models.add(square()).unwrap();
    images
}

fn mesh(gloss: f32) -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image: 1,
        tint: [1.0; 3],
        gloss,
        flags: 0,
    }
}

fn matter(map: u16, glow: f32) -> Matter {
    Matter {
        image: 1,
        map,
        glow,
    }
}

fn picture(gloss: f32, matters: &[Matter]) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(gloss), 2, 4).unwrap();
    dl.look(&look()).unwrap();
    for m in matters {
        dl.matter(m).unwrap();
    }
    dl.end().unwrap();
    crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &cache())
        .unwrap()
        .image
        .data
}

fn lum(p: &[u8]) -> u32 {
    let i = 4 * (16 * 32 + 16);
    u32::from(p[i]) + u32::from(p[i + 1]) + u32::from(p[i + 2])
}

/// SPEC-L.19.1: where the map's blue is full the surface glows in its own
/// colour, more with a stronger `glow`; where its red is 0 the surface
/// does not shine, as with a gloss of 0, and where it is full it shines
/// as its gloss says.
#[test]
fn spec_l_19_1_the_map_glows_and_shines() {
    let plain = picture(0.0, &[]);
    let glow = picture(0.0, &[matter(2, 0.5)]);
    let brighter = picture(0.0, &[matter(2, 2.0)]);
    assert!(
        lum(&glow) > lum(&plain) + 30,
        "{} {}",
        lum(&glow),
        lum(&plain)
    );
    assert!(lum(&brighter) > lum(&glow));
    // A glossy surface whose map's red is 0 is as one with no gloss.
    let dull = picture(0.9, &[matter(2, 0.0)]);
    assert_eq!(dull, plain);
    // One whose map's red is full shines as its gloss says.
    assert_eq!(picture(0.9, &[matter(3, 0.0)]), picture(0.9, &[]));
}

/// SPEC-L.19.2: where the map's green is full the surface is metal: it
/// has no colour of its own lit by the sun and the sky, so that without
/// gloss it is dark, and with gloss it shines in its own colour.
#[test]
fn spec_l_19_2_metal_has_no_lit_colour_and_shines_in_its_own() {
    let plain = picture(0.0, &[]);
    let dull_metal = picture(0.0, &[matter(5, 0.0)]);
    assert!(
        lum(&dull_metal) * 4 < lum(&plain),
        "{} {}",
        lum(&dull_metal),
        lum(&plain)
    );
    let shiny = picture(0.9, &[]);
    let shiny_metal = picture(0.9, &[matter(5, 0.0)]);
    assert!(lum(&shiny_metal) < lum(&shiny));
    assert!(lum(&shiny_metal) > lum(&dull_metal));
}

/// SPEC-L.18.4: the one who draws does not trust the list: a `MATTER`
/// without a `LOOK`, two for one image, one out of place or with a value
/// out of range, and there is no layer; one whose map is not square does
/// not hold, and the surface is drawn as without it.
#[test]
fn spec_l_18_4_the_drawer_does_not_trust_a_matter() {
    let images = cache();
    let sc = scene();
    let m = matter(2, 1.0);
    let ok = [
        Op::Scene(sc),
        Op::Mesh(mesh(0.0)),
        Op::Look(look()),
        Op::Matter(m),
    ];
    assert_eq!(layer(&ok, &images).unwrap().matter_of(1), Some(m));
    let no_look = [Op::Scene(sc), Op::Mesh(mesh(0.0)), Op::Matter(m)];
    assert!(layer(&no_look, &images).is_none());
    let twice = [
        Op::Scene(sc),
        Op::Mesh(mesh(0.0)),
        Op::Look(look()),
        Op::Matter(m),
        Op::Matter(m),
    ];
    assert!(layer(&twice, &images).is_none());
    for broken in [
        Matter { map: 0, ..m },
        Matter {
            glow: f32::NAN,
            ..m
        },
        Matter { glow: 65.0, ..m },
    ] {
        let ops = [
            Op::Scene(sc),
            Op::Mesh(mesh(0.0)),
            Op::Look(look()),
            Op::Matter(broken),
        ];
        assert!(layer(&ops, &images).is_none(), "{broken:?}");
    }
    let oblong = [
        Op::Scene(sc),
        Op::Mesh(mesh(0.0)),
        Op::Look(look()),
        Op::Matter(matter(4, 1.0)),
    ];
    assert_eq!(layer(&oblong, &images).unwrap().matter_of(1), None);
    assert_eq!(picture(0.0, &[matter(4, 1.0)]), picture(0.0, &[]));
}

/// SPEC-L.18.5, SPEC-9.3.3: each `MATTER` costs an op, one that does not
/// hold too.
#[test]
fn spec_l_18_5_what_a_matter_costs() {
    let images = cache();
    let units = |matters: &[Matter]| {
        let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(0.0)), Op::Look(look())];
        ops.extend(matters.iter().map(|m| Op::Matter(*m)));
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let plain = units(&[]);
    assert_eq!(units(&[matter(2, 1.0)]), plain + OP_UNITS);
    let other = Matter {
        image: 3,
        ..matter(4, 1.0)
    };
    assert_eq!(units(&[matter(2, 1.0), other]), plain + 2 * OP_UNITS);
}
