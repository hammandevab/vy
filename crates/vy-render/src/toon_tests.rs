//! The reference's part of the drawn layer (SPEC appendix L.6 and L.7):
//! the tones, the shadow side, the ink lines and their width, what a
//! `TOON` costs, and that the one who draws does not trust it.

use vy_abi::m3;
use vy_dl::{DisplayList, Glass, Grade, Many, Mesh, Op, Scene, Shade, Toon};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, hard, layer, toned};
use crate::stage::{facing, look, mesh, models, picture, pixel, stage, IDENTITY};
use crate::{ImageCache, Model, TextEngine};

fn scene() -> Scene {
    Scene {
        fog: [0.0, 0.0, 1.0],
        shadow_centre: [0.0, 0.0, 5.0],
        clear: [0.6, 0.7, 0.9],
        ..stage()
    }
}

fn toon(bands: u8, ink: f32) -> Toon {
    Toon {
        bands,
        soft: 0.0,
        shadow: [0.5, 0.4, 0.8],
        flat: 0.0,
        ink,
        ink_rgb: [0.0; 3],
        edge: 0.02,
        crease: 0.0,
    }
}

/// A square facing the eye at depth 8, from pixel 8 to 24 across and down
/// in a 32 x 32 window.
fn square() -> Model {
    facing(2.0, 8.0, [200, 160, 120])
}

fn cache() -> ImageCache {
    models(vec![square()])
}

fn list(toon: Option<Toon>, shade: Option<Shade>) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(), 2, 4).unwrap();
    dl.look(&look()).unwrap();
    if let Some(sh) = shade {
        dl.shade(&sh).unwrap();
    }
    if let Some(t) = toon {
        dl.toon(&t).unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// SPEC-L.7.1: `T` gives `k` tones, the step at the half way between two,
/// softened over `soft · k` in `u`; the gloss is all or none.
#[test]
fn spec_l_7_1_the_light_falls_in_tones() {
    let t = |bands, soft| Toon {
        soft,
        ..toon(bands, 0.0)
    };
    for (x, want) in [(0.0, 0.0), (0.49, 0.0), (0.5, 1.0), (0.9, 1.0), (1.0, 1.0)] {
        assert_eq!(toned(x, &t(1, 0.0)), want, "one tone at {x}");
    }
    for (x, want) in [(0.24, 0.0), (0.26, 0.5), (0.74, 0.5), (0.76, 1.0)] {
        assert_eq!(toned(x, &t(2, 0.0)), want, "two tones at {x}");
    }
    // Soft: one tone over 0.1 in u, which ends at the step.
    assert!((toned(0.45, &t(1, 0.1)) - 0.5).abs() < 1e-6);
    assert_eq!(toned(0.39, &t(1, 0.1)), 0.0);
    assert_eq!(toned(0.5, &t(1, 0.1)), 1.0);
    for bands in 1..=4 {
        for i in 0..=100 {
            let x = i as f32 / 100.0;
            let y = toned(x, &t(bands, 0.25));
            assert!((0.0..=1.0).contains(&y), "{bands} {x} {y}");
        }
    }
    assert_eq!((hard(0.49), hard(0.5), hard(1.0)), (0.0, 1.0, 1.0));
    // In the picture: one tone lights the square fully, where n·l is 0.89.
    let plain = picture(&list(None, None), &cache());
    let toned_up = picture(&list(Some(toon(1, 0.0)), None), &cache());
    let (a, b) = (pixel(&plain, 16, 16), pixel(&toned_up, 16, 16));
    assert!(b.iter().zip(&a).all(|(b, a)| b >= a), "{a:?} {b:?}");
    assert_ne!(a, b);
}

/// SPEC-L.7.2: with tones the sky's light on the shadow side takes the
/// shadow's colour: a square facing away from the sun is darker in red
/// than in blue with a bluish shadow.
#[test]
fn spec_l_7_2_the_shadow_side_has_its_colour() {
    let mut sc = scene();
    sc.sun_dir = [0.0, 0.0, 1.0];
    let bytes = |t: Option<Toon>| {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&sc).unwrap();
        dl.mesh(&mesh(), 2, 4).unwrap();
        dl.look(&look()).unwrap();
        if let Some(t) = t {
            dl.toon(&t).unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    };
    let plain = picture(&bytes(None), &cache());
    let shaded = picture(&bytes(Some(toon(2, 0.0))), &cache());
    let (a, b) = (pixel(&plain, 16, 16), pixel(&shaded, 16, 16));
    // Shadow 0.5, 0.4, 0.8: every channel darker, blue the least.
    assert!(b[0] < a[0] && b[1] < a[1] && b[2] <= a[2], "{a:?} {b:?}");
    let drop = |c: usize| f32::from(a[c]) - f32::from(b[c]);
    assert!(drop(2) < drop(0), "{a:?} {b:?}");
}

/// SPEC-L.7.3, SPEC-L.7.4: a line where the square ends against nothing,
/// in the ink's colour, `W` pixels wide; none inside it, and none
/// without ink.
#[test]
fn spec_l_7_3_lines_where_a_shape_ends() {
    let none = picture(&list(Some(toon(0, 0.0)), None), &cache());
    let thin = picture(&list(Some(toon(0, 1.0)), None), &cache());
    let wide = picture(&list(Some(toon(0, 3.0)), None), &cache());
    // The square's left edge is column 8: its neighbour 7 has no surface.
    assert_ne!(pixel(&none, 8, 16), [0, 0, 0]);
    assert_eq!(pixel(&thin, 8, 16), [0, 0, 0]);
    assert_ne!(pixel(&thin, 7, 16), [0, 0, 0], "one pixel wide");
    assert_ne!(pixel(&thin, 9, 16), [0, 0, 0], "one pixel wide");
    assert_ne!(pixel(&thin, 16, 16), [0, 0, 0], "no line inside");
    // Three wide: from one before the edge to one after it.
    for x in 7..=9 {
        assert_eq!(pixel(&wide, x, 16), [0, 0, 0], "column {x}");
    }
    assert_ne!(pixel(&wide, 6, 16), [0, 0, 0]);
    assert_ne!(pixel(&wide, 10, 16), [0, 0, 0]);
    // The right edge, column 23, and the rows 8 and 23 likewise.
    assert_eq!(pixel(&thin, 23, 16), [0, 0, 0]);
    assert_eq!(pixel(&thin, 16, 8), [0, 0, 0]);
    assert_eq!(pixel(&thin, 16, 23), [0, 0, 0]);
    // Only the square is drawn as a drawing: the sky around it is not.
    assert_eq!(pixel(&thin, 2, 2), pixel(&none, 2, 2));
}

/// SPEC-L.7.4: a line stands at the depth of its edge. An unlit wall
/// behind the square leaves its line whole, also where it is widened out
/// over the wall; one before it covers the line; a pane before it is laid
/// over the line, and one behind it is not.
#[test]
fn spec_l_7_4_a_line_stands_where_its_edge_does() {
    // As wide as the window, at the depth `z`.
    let wall = |z: f32| -> [f32; 12] {
        let k = 0.5 * z;
        [k, 0.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 0.0, 1.0, z - 8.0]
    };
    let red = |z: f32, unlit: bool, opacity: Option<f32>, ink: f32| {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&scene()).unwrap();
        // First in the list: it is drawn after the lines all the same.
        if opacity.is_none() {
            let m = Mesh {
                matrix: wall(z),
                tint: [1.0, 0.0, 0.0],
                flags: if unlit { m3::UNLIT as u8 } else { 0 },
                ..mesh()
            };
            dl.mesh(&m, 2, 4).unwrap();
        }
        dl.mesh(&mesh(), 2, 4).unwrap();
        dl.look(&look()).unwrap();
        dl.toon(&toon(0, ink)).unwrap();
        if let Some(opacity) = opacity {
            let g = Glass {
                model: 1,
                matrix: wall(z),
                image: 0,
                tint: [1.0, 0.0, 0.0],
                gloss: 0.0,
                opacity,
                flags: m3::UNLIT as u8,
            };
            dl.glass(&g, 2, 4).unwrap();
        }
        dl.end().unwrap();
        picture(dl.bytes(), &cache())
    };
    let ink = [0, 0, 0];
    // An unlit wall behind: three wide, the line reaches column 7, over it.
    let behind = red(16.0, true, None, 3.0);
    for x in 7..=9 {
        assert_eq!(pixel(&behind, x, 16), ink, "column {x}");
    }
    let [r, g, b] = pixel(&behind, 6, 16);
    assert!(r > 100 && g < 10 && b < 10, "the wall");
    // And before: nothing of the square or its line is seen.
    let before = red(4.0, true, None, 3.0);
    for x in 0..32 {
        assert_eq!(pixel(&before, x, 16), pixel(&before, 0, 16), "column {x}");
    }
    // A pane before the line reddens it; one behind leaves it.
    let before = red(4.0, true, Some(0.5), 3.0);
    let behind = red(16.0, true, Some(0.5), 3.0);
    for x in 7..=9 {
        let [r, g, b] = pixel(&before, x, 16);
        assert!(r > 100 && g < 10 && b < 10, "column {x}: {r} {g} {b}");
        assert_eq!(pixel(&behind, x, 16), ink, "column {x}");
    }
}

/// SPEC-L.7.3: a floor the eye sees at a slant all the way to the horizon
/// has no line on it, though its depth grows by far more than `edge` from
/// one pixel to the next there; a wall standing on it has one where it ends
/// against the floor behind it, and one along its foot where the surface
/// folds, near and far off alike.
#[test]
fn spec_l_7_3_a_floor_to_the_horizon_has_no_lines() {
    let quad = |p: [[f32; 3]; 4], n: [f32; 3]| Model {
        positions: p.to_vec(),
        normals: vec![n; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![[200, 160, 120]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        indices: vec![0, 1, 2, 0, 2, 3],
    };
    // The eye is one over the floor and sees it from row 24 down to the
    // horizon at row 16; row 17 is 13 to 40 away.
    let floor = quad(
        [
            [-90.0, -1.0, 0.6],
            [90.0, -1.0, 0.6],
            [90.0, -1.0, 95.0],
            [-90.0, -1.0, 95.0],
        ],
        [0.0, 1.0, 0.0],
    );
    let far = 14.0;
    let wall = quad(
        [
            [1.0, -1.0, far],
            [5.0, -1.0, far],
            [5.0, -0.2, far],
            [1.0, -0.2, far],
        ],
        [0.0, 0.0, -1.0],
    );
    let mut images = ImageCache::empty(0);
    images.models.add(floor).unwrap();
    images.models.add(wall).unwrap();
    let draws = |walls: bool| {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&scene()).unwrap();
        dl.mesh(&mesh(), 2, 4).unwrap();
        if walls {
            dl.mesh(&Mesh { model: 2, ..mesh() }, 2, 4).unwrap();
        }
        dl.look(&look()).unwrap();
        dl.toon(&Toon {
            crease: 40.0,
            ..toon(0, 1.0)
        })
        .unwrap();
        dl.end().unwrap();
        crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image
            .data
    };
    let plain = draws(false);
    // The depth in row y is 32 / (y + 1/2 - 16): from row 24 to 23 it grows
    // by a seventh, from 18 to 17 by two thirds, far over `edge`.
    for y in 18..32 {
        for x in 0..32 {
            assert_ne!(pixel(&plain, x, y), [0, 0, 0], "({x}, {y})");
        }
    }
    // Where it ends against nothing, at the horizon, it has its line.
    assert!((16..18).any(|y| pixel(&plain, 16, y) == [0, 0, 0]));
    // The wall stands 14 away, its foot in row 18, whose middle is on the
    // floor: there the surface folds up into it, and has its line.
    let folds = draws(true);
    assert_eq!(pixel(&folds, 22, 18), [0, 0, 0]);
    assert_ne!(pixel(&folds, 4, 18), [0, 0, 0], "not beside the wall");
    assert_ne!(pixel(&folds, 22, 19), [0, 0, 0], "nor before it");
}

/// SPEC-L.17.2: a `MANY` without lines has none of its own, and what
/// stands before it has its line against it: a square before a larger
/// one, the larger as a `MANY` with the bit and without.
#[test]
fn spec_l_17_2_a_many_without_lines_has_none_of_its_own() {
    let images = cache();
    // The square as it is, from pixel 8 to 24, behind a quarter as large
    // at half the depth, from pixel 12 to 20.
    let small = |k: f32| [k, 0.0, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0];
    let draws = |flags: i32| {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&scene()).unwrap();
        let near = Mesh {
            matrix: small(0.25),
            ..mesh()
        };
        dl.mesh(&near, 2, 4).unwrap();
        dl.look(&look()).unwrap();
        dl.toon(&toon(0, 1.0)).unwrap();
        let grass = Many {
            model: 1,
            image: 0,
            gloss: 0.0,
            flags: flags as u8,
            instances: vec![(IDENTITY, [1.0; 3])],
        };
        dl.many(&grass, 2, 4).unwrap();
        dl.end().unwrap();
        crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image
            .data
    };
    let (lined, grass) = (draws(0), draws(vy_abi::m3::UNLINED));
    // The far one's rim is a line, and without lines it is not.
    assert_eq!(pixel(&lined, 8, 16), [0, 0, 0]);
    assert_ne!(pixel(&grass, 8, 16), [0, 0, 0]);
    // The near one's rim is a line before either.
    assert_eq!(pixel(&lined, 12, 16), [0, 0, 0]);
    assert_eq!(pixel(&grass, 12, 16), [0, 0, 0]);
    // Every other pixel is the same.
    for y in 9..23 {
        for x in 9..23 {
            assert_eq!(pixel(&lined, x, y), pixel(&grass, x, y), "({x}, {y})");
        }
    }
}

/// SPEC-L.6.4: the one who draws does not trust the list: a `TOON`
/// without a `LOOK`, two of them, one out of place or with a value out of
/// range, and there is no layer.
#[test]
fn spec_l_6_4_the_drawer_does_not_trust_a_toon() {
    let images = cache();
    let sc = scene();
    let ok = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Look(look()),
        Op::Toon(toon(2, 1.0)),
    ];
    assert!(layer(&ok, &images).is_some());
    let no_look = [Op::Scene(sc), Op::Mesh(mesh()), Op::Toon(toon(2, 1.0))];
    assert!(layer(&no_look, &images).is_none());
    let twice = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Look(look()),
        Op::Toon(toon(2, 1.0)),
        Op::Toon(toon(2, 1.0)),
    ];
    assert!(layer(&twice, &images).is_none());
    let before_look = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Toon(toon(2, 1.0)),
        Op::Look(look()),
    ];
    assert!(layer(&before_look, &images).is_none());
    for broken in [
        Toon {
            bands: 5,
            ..toon(2, 1.0)
        },
        Toon {
            edge: 0.0,
            ..toon(2, 1.0)
        },
        Toon {
            ink: f32::NAN,
            ..toon(2, 1.0)
        },
    ] {
        let ops = [
            Op::Scene(sc),
            Op::Mesh(mesh()),
            Op::Look(look()),
            Op::Toon(broken),
        ];
        assert!(layer(&ops, &images).is_none(), "{broken:?}");
    }
}

/// SPEC-L.7.5: the picture of a list with a `TOON` that changes nothing
/// else is that of the list without it, evened, with a `GRADE` or without:
/// after the colour of the picture and its sharpness.
#[test]
fn spec_l_7_5_a_list_with_a_toon_is_evened() {
    let drawn = |toon: Option<Toon>, grade: Option<Grade>| {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&scene()).unwrap();
        let (s, c) = 0.17f32.sin_cos();
        let turned = Mesh {
            matrix: [c, -s, 0.0, 0.0, s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            ..mesh()
        };
        dl.mesh(&turned, 2, 4).unwrap();
        dl.look(&look()).unwrap();
        if let Some(g) = grade {
            dl.grade(&g).unwrap();
        }
        if let Some(t) = toon {
            dl.toon(&t).unwrap();
        }
        dl.end().unwrap();
        picture(dl.bytes(), &cache())
    };
    let nothing = Toon {
        soft: 0.0,
        shadow: [1.0; 3],
        flat: 0.0,
        ..toon(0, 0.0)
    };
    let strong = Grade {
        saturation: 1.4,
        contrast: 1.2,
        warmth: 0.2,
        vignette: 0.4,
        sharpen: 0.8,
    };
    for grade in [None, Some(strong)] {
        let without = drawn(None, grade);
        let mut evened = without.clone();
        crate::even::evened(&mut evened, 32, 32);
        assert!(evened != without, "there is an edge to even: {grade:?}");
        assert!(drawn(Some(nothing), grade) == evened, "{grade:?}");
        // And lines on it: whole pixels of ink, but for the evening.
        assert!(drawn(Some(toon(0, 1.0)), grade) != evened);
    }
}

/// SPEC-L.6.5, SPEC-9.3.3: a `TOON` costs an op and a unit a pixel for its
/// evened edges; with lines a unit a pixel more and the pass before the
/// layer, as a `SHADE` that has the pass.
#[test]
fn spec_l_6_5_what_a_toon_costs() {
    let images = cache();
    let units = |bytes: &[u8]| {
        let ops = vy_dl::decode(bytes).unwrap();
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let plain = units(&list(None, None));
    let edges = 32 * 32;
    let without_lines = units(&list(Some(toon(2, 0.0)), None));
    assert_eq!(without_lines, plain + OP_UNITS + edges);
    let shade = Shade {
        ao_radius: 0.5,
        ao_strength: 0.5,
        soft: 0,
        sharp: 1,
        shafts: 0.0,
    };
    // A SHADE with its pass costs what a TOON's lines do.
    assert_eq!(
        units(&list(Some(toon(2, 1.0)), None)),
        units(&list(None, Some(shade))) + edges
    );
    // Both: the pass once, each op, and for each its units a pixel.
    assert_eq!(
        units(&list(Some(toon(2, 1.0)), Some(shade))),
        units(&list(None, Some(shade))) + OP_UNITS + 2 * edges
    );
}
