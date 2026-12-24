//! The reference's part of sparks and trails (SPEC appendix L.4 and L.5):
//! a spark is a square facing the eye and a trail a band facing it
//! (SPEC-L.5.1, SPEC-L.5.2), both drawn as the `GLASS` they would be with
//! the vertices' alpha (SPEC-L.5.3); the drawer does not trust them and
//! makes nothing for a list past the limits (SPEC-L.4.5); and they are
//! charged with the `GLASS` (SPEC-L.4.6, SPEC-9.3.3).

use std::sync::Arc;

use vy_abi::m3;
use vy_dl::{DisplayList, Glass, Mesh, Op, Scene, Spark, Sparks, Trail, TrailPoint};

use crate::scene3d::{charge, layer, sparks_model, trail_model, MADE};
use crate::{ImageCache, Model, TextEngine};

/// An eye at the origin looking along +z, 32 x 32 pixels, focal 32, as
/// `skin_tests.rs` has it; `view` given.
fn scene_with(view: [f32; 12]) -> Scene {
    Scene {
        view,
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.3, 0.4, -1.0],
        sun: [0.5, 0.5, 0.5],
        sky: [0.25, 0.25, 0.3],
        ground: [0.2, 0.15, 0.1],
        fog: [0.0, 0.0, 1.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 5.0],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1, 0.1, 0.1],
    }
}

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn scene() -> Scene {
    scene_with(IDENTITY)
}

fn spark(at: [f32; 3], size: f32, rgba: [u8; 4]) -> Spark {
    Spark {
        at,
        size,
        rgba,
        cell: 0,
        zero: 0,
        turn: 0,
    }
}

fn sparks(list: Vec<Spark>, flags: u8) -> Sparks {
    Sparks {
        image: 0,
        tint: [1.0; 3],
        cells: 1,
        flags,
        sparks: list,
    }
}

fn trail(points: &[([f32; 3], f32, [u8; 4])]) -> Trail {
    Trail {
        image: 0,
        tint: [1.0; 3],
        flags: 0,
        points: points
            .iter()
            .map(|&(at, width, rgba)| TrailPoint { at, width, rgba })
            .collect(),
    }
}

fn cache(models: Vec<Model>) -> ImageCache {
    let mut images = ImageCache::empty(0);
    for m in models {
        images.models.add(m).unwrap();
    }
    images
}

fn list(ops: &[Op]) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    for op in ops {
        match op {
            Op::Scene(sc) => dl.scene(sc).unwrap(),
            Op::Mesh(m) => dl.mesh(m, 2, 4).unwrap(),
            Op::Glass(g) => dl.glass(g, 2, 4).unwrap(),
            Op::Sparks(s) => dl.sparks(s).unwrap(),
            Op::Trail(t) => dl.trail(t).unwrap(),
            other => panic!("{other:?}"),
        }
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

fn picture(bytes: &[u8], images: &ImageCache) -> Vec<u8> {
    crate::raster::render(bytes, 32, 32, 1.0, &mut TextEngine::new(), images)
        .unwrap()
        .image
        .data
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-5)
}

/// A wall behind everything: a lit quad at distance 8 across the window.
fn wall() -> Model {
    let positions = vec![
        [-6.0, -6.0, 8.0],
        [6.0, -6.0, 8.0],
        [6.0, 6.0, 8.0],
        [-6.0, 6.0, 8.0],
    ];
    Model {
        normals: vec![[0.0, 0.0, -1.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![[90, 120, 160]; 4],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
        positions,
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn mesh(model: u32) -> Mesh {
    Mesh {
        model,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: (m3::CASTS | m3::RECEIVES) as u8,
    }
}

/// The model `made` is, uploaded as a plain model: what a `GLASS` of it
/// draws.
fn as_model(made: &Model) -> Model {
    let mut m = made.clone();
    m.len = (8 + 36 * m.positions.len() + 2 * m.indices.len()) as u64;
    m
}

/// SPEC-L.5.1: a spark's corners are its middle plus half its size along
/// the view's first two rows, turned by `turn`; its image coordinates are
/// its cell's in the grid, with `v` growing downwards; its colour and
/// alpha are each corner's; and its triangles are (0, 1, 2) and (0, 2, 3).
#[test]
fn spec_l_5_1_a_spark_is_a_square_facing_the_eye() {
    let mut s = sparks(vec![spark([1.0, 2.0, 5.0], 2.0, [10, 20, 30, 40])], 0);
    let (m, alphas) = sparks_model(&s, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let want = [
        [0.0, 1.0, 5.0],
        [2.0, 1.0, 5.0],
        [2.0, 3.0, 5.0],
        [0.0, 3.0, 5.0],
    ];
    for (got, want) in m.positions.iter().zip(want) {
        assert!(close(*got, want), "{got:?} {want:?}");
    }
    assert_eq!(m.uvs, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
    assert_eq!(m.colors, [[10, 20, 30]; 4]);
    assert_eq!(alphas, [40; 4]);
    assert_eq!(m.indices, [0, 1, 2, 0, 2, 3]);
    // A quarter turn: corner 0 at (1, -1) of the middle, anticlockwise.
    s.sparks[0].turn = 16_384;
    let (m, _) = sparks_model(&s, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert!(
        close(m.positions[0], [2.0, 1.0, 5.0]),
        "{:?}",
        m.positions[0]
    );
    assert!(
        close(m.positions[1], [2.0, 3.0, 5.0]),
        "{:?}",
        m.positions[1]
    );
    // An eye turned: the square lies along its right and up.
    let (right, up) = ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);
    s.sparks[0].turn = 0;
    let (m, _) = sparks_model(&s, right, up);
    assert!(close(m.positions[0], [1.0, 1.0, 6.0]));
    assert!(close(m.positions[2], [1.0, 3.0, 4.0]));
    // Cell 5 of a grid of four along a side: column 1, row 1.
    s.cells = 4;
    s.sparks[0].cell = 5;
    let (m, _) = sparks_model(&s, right, up);
    assert_eq!(m.uvs, [[0.25, 0.5], [0.5, 0.5], [0.5, 0.25], [0.25, 0.25]]);
    // Two sparks: four vertices and two triangles each, in order.
    let two = sparks(
        vec![
            spark([0.0, 0.0, 5.0], 1.0, [255; 4]),
            spark([1.0, 0.0, 5.0], 1.0, [255; 4]),
        ],
        0,
    );
    let (m, alphas) = sparks_model(&two, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert_eq!((m.positions.len(), alphas.len()), (8, 8));
    assert_eq!(m.indices[6..], [4, 5, 6, 4, 6, 7]);
}

/// SPEC-L.5.2: a trail's two vertices at each point lie across the way it
/// runs and the way to the eye, half its width each side, with `u` along
/// it and `v` 0 and 1; its triangles run (A_i, B_i, B_i+1), (A_i, B_i+1,
/// A_i+1); and where the way is nothing the band has no width.
#[test]
fn spec_l_5_2_a_trail_is_a_band_facing_the_eye() {
    // Along x at distance 5, the eye at the origin: across is ±y.
    let t = trail(&[
        ([0.0, 0.0, 5.0], 2.0, [1, 2, 3, 255]),
        ([1.0, 0.0, 5.0], 1.0, [4, 5, 6, 128]),
        ([2.0, 0.0, 5.0], 0.5, [7, 8, 9, 0]),
    ]);
    let (m, alphas) = trail_model(&t, [0.0, 0.0, 0.0]);
    // d × (o − p) = (1, 0, 0) × (0, 0, −5) = (0, 5, 0): A is +y.
    let want = [
        [0.0, 1.0, 5.0],
        [0.0, -1.0, 5.0],
        [1.0, 0.5, 5.0],
        [1.0, -0.5, 5.0],
        [2.0, 0.25, 5.0],
        [2.0, -0.25, 5.0],
    ];
    for (got, want) in m.positions.iter().zip(want) {
        assert!(close(*got, want), "{got:?} {want:?}");
    }
    assert_eq!(
        m.uvs,
        [
            [0.0, 0.0],
            [0.0, 1.0],
            [0.5, 0.0],
            [0.5, 1.0],
            [1.0, 0.0],
            [1.0, 1.0]
        ]
    );
    assert_eq!(m.colors[2], [4, 5, 6]);
    assert_eq!(alphas, [255, 255, 128, 128, 0, 0]);
    assert_eq!(m.indices, [0, 1, 3, 0, 3, 2, 2, 3, 5, 2, 5, 4]);
    // Every point in one place: the band has no width.
    let still = trail(&[([1.0, 1.0, 5.0], 2.0, [255; 4]); 3]);
    let (m, _) = trail_model(&still, [0.0, 0.0, 0.0]);
    assert!(m.positions.iter().all(|p| close(*p, [1.0, 1.0, 5.0])));
    // A trail running straight at the eye has no width either.
    let at_eye = trail(&[
        ([0.0, 0.0, 5.0], 2.0, [255; 4]),
        ([0.0, 0.0, 3.0], 2.0, [255; 4]),
    ]);
    let (m, _) = trail_model(&at_eye, [0.0, 0.0, 0.0]);
    assert!(close(m.positions[0], m.positions[1]));
}

/// SPEC-L.5.3: a `SPARKS` or `TRAIL` draws exactly the `GLASS` it would be
/// with the model the client makes of it, unlit, with its vertices' alpha
/// for the opacity: with every alpha 255 the `GLASS` of opacity 1, laid
/// over or adding; and a trail fading along it covers less where its
/// alpha is less.
#[test]
fn spec_l_5_3_sparks_and_a_trail_are_drawn_as_glass() {
    let near = sparks(
        vec![
            spark([-1.0, 0.5, 5.0], 1.5, [255, 140, 40, 255]),
            spark([0.5, -0.5, 4.0], 1.0, [90, 200, 255, 255]),
        ],
        0,
    );
    let band = trail(&[
        ([-2.0, -1.5, 6.0], 0.8, [255, 255, 255, 255]),
        ([0.0, -1.0, 6.0], 0.8, [200, 230, 255, 255]),
        ([2.0, -1.5, 6.0], 0.8, [150, 200, 255, 255]),
    ]);
    let (sm, _) = sparks_model(&near, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let (tm, _) = trail_model(&band, [0.0, 0.0, 0.0]);
    let images = cache(vec![wall(), as_model(&sm), as_model(&tm)]);
    for additive in [false, true] {
        let flags = if additive { m3::ADDITIVE as u8 } else { 0 };
        let mut s = near.clone();
        s.flags = flags;
        let mut t = band.clone();
        t.flags = flags;
        let glass = |model: u32| Glass {
            model,
            matrix: IDENTITY,
            image: 0,
            tint: [1.0; 3],
            gloss: 0.0,
            opacity: 1.0,
            flags: m3::UNLIT as u8 | flags,
        };
        let made = picture(
            &list(&[
                Op::Scene(scene()),
                Op::Mesh(mesh(1)),
                Op::Sparks(s),
                Op::Trail(t),
            ]),
            &images,
        );
        let as_glass = picture(
            &list(&[
                Op::Scene(scene()),
                Op::Mesh(mesh(1)),
                Op::Glass(glass(2)),
                Op::Glass(glass(3)),
            ]),
            &images,
        );
        let plain = picture(&list(&[Op::Scene(scene()), Op::Mesh(mesh(1))]), &images);
        assert_ne!(made, plain, "additive {additive}: something is drawn");
        assert_eq!(made, as_glass, "additive {additive}");
    }
    // Half the alpha: between the wall and the opaque trail.
    let mut faded = band.clone();
    for p in &mut faded.points {
        p.rgba[3] = 128;
    }
    let draw = |t: Trail| {
        picture(
            &list(&[Op::Scene(scene()), Op::Mesh(mesh(1)), Op::Trail(t)]),
            &images,
        )
    };
    let (full, half) = (draw(band.clone()), draw(faded));
    let plain = picture(&list(&[Op::Scene(scene()), Op::Mesh(mesh(1))]), &images);
    // The pixel in the trail's middle, at (16, 16 + 32 · 1 / 6) ≈ row 21.
    let px = |img: &[u8]| -> [i32; 3] {
        let i = (21 * 32 + 16) * 4;
        [img[i] as i32, img[i + 1] as i32, img[i + 2] as i32]
    };
    let (f, h, w) = (px(&full), px(&half), px(&plain));
    assert_ne!(f, w);
    for c in 0..3 {
        let mid = (f[c] + w[c]) / 2;
        assert!(
            (h[c] - mid).abs() <= 2,
            "{c}: {h:?} between {f:?} and {w:?}"
        );
    }
}

/// SPEC-L.4.5: no layer when a `SPARKS` or `TRAIL` stands out of order,
/// the list has more than 65 536 sparks, or a count is out of range; a
/// `SPARKS` or `TRAIL` with a value out of range or an image the drawer
/// does not have is not drawn, and the rest is.
#[test]
fn spec_l_4_5_the_drawer_does_not_trust_sparks_or_a_trail() {
    let images = cache(vec![wall()]);
    let drawn = |ops: Vec<Op>| layer(&ops, &images).map(|l| l.meshes.len());
    let ok = || Op::Sparks(sparks(vec![spark([0.0, 0.0, 5.0], 1.0, [255; 4])], 0));
    let band = || Op::Trail(trail(&[([0.0, 0.0, 5.0], 1.0, [255; 4]); 2]));
    let glass = Op::Glass(Glass {
        model: 1,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        opacity: 0.5,
        flags: 0,
    });
    assert_eq!(
        drawn(vec![Op::Scene(scene()), ok(), glass.clone(), band(), ok()]),
        Some(4)
    );
    // Out of order: a MESH after a SPARKS or a TRAIL.
    assert_eq!(
        drawn(vec![Op::Scene(scene()), ok(), Op::Mesh(mesh(1))]),
        None
    );
    assert_eq!(
        drawn(vec![Op::Scene(scene()), band(), Op::Mesh(mesh(1))]),
        None
    );
    // Counts: no sparks, 16 385, a trail of 1 or 257 points.
    let many = |n: usize| Op::Sparks(sparks(vec![spark([0.0, 0.0, 5.0], 1.0, [255; 4]); n], 0));
    assert_eq!(drawn(vec![Op::Scene(scene()), many(0)]), None);
    assert_eq!(drawn(vec![Op::Scene(scene()), many(16_385)]), None);
    assert_eq!(drawn(vec![Op::Scene(scene()), many(16_384)]), Some(1));
    let points = |n: usize| Op::Trail(trail(&vec![([0.0, 0.0, 5.0], 1.0, [255; 4]); n]));
    assert_eq!(drawn(vec![Op::Scene(scene()), points(1)]), None);
    assert_eq!(drawn(vec![Op::Scene(scene()), points(257)]), None);
    assert_eq!(drawn(vec![Op::Scene(scene()), points(256)]), Some(1));
    // 65 536 sparks a list, and not one more.
    let mut ops = vec![Op::Scene(scene())];
    ops.extend((0..4).map(|_| many(16_384)));
    assert_eq!(drawn(ops.clone()), Some(4));
    ops.push(many(1));
    assert_eq!(drawn(ops), None);
    // Values out of range, or an image that is not there: not drawn.
    let bad: [fn(&mut Sparks); 5] = [
        |s| s.tint[0] = 65.0,
        |s| s.cells = 0,
        |s| s.flags = 1,
        |s| s.sparks[0].zero = 7,
        |s| s.image = 9,
    ];
    for f in bad {
        let mut s = sparks(vec![spark([0.0, 0.0, 5.0], 1.0, [255; 4])], 0);
        f(&mut s);
        assert_eq!(
            drawn(vec![Op::Scene(scene()), Op::Sparks(s), ok()]),
            Some(1)
        );
    }
    let mut t = trail(&[([0.0, 0.0, 5.0], 1.0, [255; 4]); 2]);
    t.points[1].width = -1.0;
    assert_eq!(
        drawn(vec![Op::Scene(scene()), Op::Trail(t), band()]),
        Some(1)
    );
    let mut t = trail(&[([0.0, 0.0, 5.0], 1.0, [255; 4]); 2]);
    t.image = 3;
    assert_eq!(
        drawn(vec![Op::Scene(scene()), Op::Trail(t), band()]),
        Some(1)
    );
}

/// SPEC-L.4.5, SPEC-D.4.3: a `SPARKS` and a `TRAIL` count as a `MESH` of
/// their triangles and vertices toward the list's million, and the
/// client makes no vertex of a list past them: fifteen `MESH` of 65 536
/// vertices and four `SPARKS` of 16 384 sparks are 1 245 184 vertices, and
/// none is made; with eleven `MESH` they are 983 040, and every one is.
#[test]
fn spec_l_4_5_a_list_past_the_limits_makes_no_vertices() {
    let n = m3::MAX_VERTICES as usize;
    let big = Model {
        positions: (0..n).map(|i| [i as f32 * 1e-4, 0.0, 5.0]).collect(),
        normals: vec![[0.0, 0.0, -1.0]; n],
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![[200, 200, 200]; n],
        indices: vec![0, 1, 2],
        len: (8 + 36 * n + 2 * 3) as u64,
        skin: None,
    };
    let images = cache(vec![big]);
    let ops = |meshes: usize| {
        let mut ops = vec![Op::Scene(scene())];
        ops.extend((0..meshes).map(|_| Op::Mesh(mesh(1))));
        let s = sparks(vec![spark([0.0, 0.0, 5.0], 0.1, [255; 4]); 16_384], 0);
        ops.extend((0..4).map(|_| Op::Sparks(s.clone())));
        ops
    };
    MADE.with(|c| c.set(0));
    // 15 · 65 536 + 4 · 65 536 vertices: over a million.
    assert!(layer(&ops(15), &images).is_none());
    assert_eq!(
        MADE.with(|c| c.get()),
        0,
        "nothing made for a list past them"
    );
    // 11 · 65 536 + 262 144 = 983 040: within, and every vertex made.
    let within = ops(11);
    let l = layer(&within, &images).expect("983 040 vertices");
    assert_eq!(l.meshes.len(), 15);
    assert_eq!(MADE.with(|c| c.get()), 4 * 4 * 16_384);
    // A list of trails past the million: 1 954 of 256 points are
    // 1 000 448 vertices.
    let points = vec![([0.0, 0.0, 5.0], 0.1, [255; 4]); 256];
    let mut ops = vec![Op::Scene(scene())];
    ops.extend((0..1954).map(|_| Op::Trail(trail(&points))));
    MADE.with(|c| c.set(0));
    assert!(layer(&ops, &images).is_none());
    assert_eq!(MADE.with(|c| c.get()), 0);
    ops.pop();
    assert!(layer(&ops, &images).is_some());
    assert_eq!(MADE.with(|c| c.get()), 1953 * 512);
}

/// SPEC-L.4.6, SPEC-9.3.3: a `SPARKS` or `TRAIL` is charged as the `GLASS`
/// it would be and a unit for each vertex the client makes, with the
/// list's `GLASS` in the list's order: one that does not fit is not drawn,
/// nor any `GLASS`, `SPARKS` or `TRAIL` after it.
#[test]
fn spec_l_4_6_sparks_and_a_trail_are_charged_as_glass() {
    let s = sparks(
        vec![
            spark([-1.0, 0.5, 5.0], 1.5, [255, 140, 40, 255]),
            spark([0.5, -0.5, 4.0], 1.0, [90, 200, 255, 200]),
        ],
        m3::ADDITIVE as u8,
    );
    let t = trail(&[
        ([-2.0, -1.5, 6.0], 0.8, [255; 4]),
        ([0.0, -1.0, 6.0], 0.8, [255; 4]),
        ([2.0, -1.5, 6.0], 0.8, [255; 4]),
    ]);
    let (sm, _) = sparks_model(&s, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let (tm, _) = trail_model(&t, [0.0, 0.0, 0.0]);
    let images = cache(vec![wall(), as_model(&sm), as_model(&tm)]);
    let glass = |model: u32| {
        Op::Glass(Glass {
            model,
            matrix: IDENTITY,
            image: 0,
            tint: [1.0; 3],
            gloss: 0.0,
            opacity: 1.0,
            flags: m3::UNLIT as u8,
        })
    };
    let cost = |ops: Vec<Op>| {
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let as_sparks = cost(vec![Op::Scene(scene()), Op::Sparks(s.clone())]);
    let as_glass = cost(vec![Op::Scene(scene()), glass(2)]);
    assert_eq!(as_sparks, as_glass + 8, "a unit for each of its 8 vertices");
    let as_trail = cost(vec![Op::Scene(scene()), Op::Trail(t.clone())]);
    let as_glass = cost(vec![Op::Scene(scene()), glass(3)]);
    assert_eq!(as_trail, as_glass + 6, "a unit for each of its 6 vertices");
    // A spark as large as the window pays for the window.
    let big = sparks(vec![spark([0.0, 0.0, 5.0], 20.0, [255; 4])], 0);
    let small = sparks(vec![spark([0.0, 0.0, 5.0], 0.2, [255; 4])], 0);
    let (b, sm) = (
        cost(vec![Op::Scene(scene()), Op::Sparks(big)]),
        cost(vec![Op::Scene(scene()), Op::Sparks(small)]),
    );
    assert!(b > sm + 32 * 32, "{b} against {sm}");
    // Cut at the TRAIL: the MESH and the GLASS before it fit, the SPARKS
    // after it is not drawn.
    let ops = vec![
        Op::Scene(scene()),
        Op::Mesh(mesh(1)),
        glass(2),
        Op::Trail(t),
        Op::Sparks(s),
    ];
    let l = layer(&ops, &images).unwrap();
    let all = charge(&l, 32, 32, 1.0, u64::MAX);
    assert_eq!((all.meshes, all.cut), (4, None));
    let upto_glass = cost(vec![Op::Scene(scene()), Op::Mesh(mesh(1)), glass(2)]);
    let c = charge(&l, 32, 32, 1.0, upto_glass);
    assert_eq!((c.meshes, c.cut, c.units), (2, Some(3), upto_glass));
    // The layer holds no living model for them: the GPU draws what the
    // client made.
    assert!(l.meshes[2].source.is_none() && l.meshes[2].made.is_some());
    assert!(Arc::ptr_eq(
        l.meshes[0].source.unwrap(),
        images.models.get(1).unwrap()
    ));
}
