//! The reference's part of skin and joints (SPEC appendix L): a `BEND` is
//! drawn as its `MESH` with the model's vertices bent (SPEC-L.3.1), the
//! drawer does not trust it (SPEC-L.2.5), and it is charged for where it
//! is bent, after the `MESH` and before the `GLASS` (SPEC-L.2.6,
//! SPEC-9.3.3).

use std::sync::Arc;

use vy_abi::m3;
use vy_dl::{Bend, DisplayList, Glass, Mesh, Op, Scene};

use crate::model::Skin;
use crate::scene3d::{bent, charge, layer};
use crate::{ImageCache, Model, TextEngine};

/// An eye at the origin looking along +z, 32 x 32 pixels, focal 32; a
/// white sun from behind the eye.
fn scene() -> Scene {
    Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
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
        clear: [0.0, 0.0, 0.0],
    }
}

/// A strip of three quads along x, from -1.5 to 1.5 at y -0.5 to 0.5 and
/// distance 5, facing the eye: its left column of vertices on joint 0,
/// its right on joint 1, the two between shared, a third and two thirds.
fn arm() -> Model {
    let xs = [-1.5f32, -0.5, 0.5, 1.5];
    let mut positions = Vec::new();
    let mut of = Vec::new();
    let mut weights = Vec::new();
    for (i, &x) in xs.iter().enumerate() {
        let w1 = [0u8, 85, 170, 255][i];
        for y in [-0.5f32, 0.5] {
            positions.push([x, y, 5.0]);
            of.push([0, 1, 0, 0]);
            weights.push([255 - w1, w1, 0, 0]);
        }
    }
    let mut indices = Vec::new();
    for q in 0..3u16 {
        let a = 2 * q;
        indices.extend_from_slice(&[a, a + 2, a + 3, a, a + 3, a + 1]);
    }
    let n = positions.len();
    Model {
        normals: vec![[0.0, 0.0, -1.0]; n],
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![[220, 180, 120]; n],
        len: (12 + 44 * n + 2 * indices.len()) as u64,
        skin: Some(Skin {
            joints: 2,
            of,
            weights,
        }),
        positions,
        indices,
    }
}

fn mesh(model: u32) -> Mesh {
    Mesh {
        model,
        matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        image: 0,
        tint: [1.0; 3],
        gloss: 0.3,
        flags: (m3::CASTS | m3::RECEIVES) as u8,
    }
}

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// Joint 1 turned a quarter about z round the point (0.5, 0, 5), as an
/// elbow bends a forearm.
fn elbow() -> [f32; 12] {
    // x' = -(y) + 0.5, y' = (x - 0.5)
    [0.0, -1.0, 0.0, 0.5, 1.0, 0.0, 0.0, -0.5, 0.0, 0.0, 1.0, 0.0]
}

fn bend(model: u32, joints: Vec<[f32; 12]>) -> Bend {
    Bend {
        mesh: mesh(model),
        joints,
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
            Op::Mesh(m) => dl.mesh(m, 6, 8).unwrap(),
            Op::Bend(b) => dl.bend(b, 6, 8).unwrap(),
            Op::Glass(g) => dl.glass(g, 6, 8).unwrap(),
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

/// SPEC-L.3.1: each vertex's matrix is its joints' weighted over 255, its
/// position that matrix times it, its normal the matrix's cofactors
/// times it, turned over where the matrix mirrors and divided by its
/// length, however long; and a `BEND` is drawn
/// exactly as the `MESH` of a model whose vertices are bent so, the
/// shadow map and the pass before the layer included.
#[test]
fn spec_l_3_1_a_bend_is_its_mesh_with_the_vertices_bent() {
    let m = arm();
    let b = bent(&m, &[IDENTITY, elbow()]);
    // The left column stays; the right turns about the elbow.
    assert_eq!(b.positions[0], [-1.5, -0.5, 5.0]);
    let close = |a: [f32; 3], e: [f32; 3]| a.iter().zip(&e).all(|(x, y)| (x - y).abs() < 1e-5);
    assert!(
        close(b.positions[6], [1.0, 1.0, 5.0]),
        "{:?}",
        b.positions[6]
    );
    // A vertex shared 170 and 85: its matrix is the blend, not its result.
    let w = [85.0f32 / 255.0, 170.0 / 255.0];
    let p = [0.5f32, 0.5, 5.0];
    let shared = [
        p[0] * w[0] + (0.5 - p[1]) * w[1],
        p[1] * w[0] + (p[0] - 0.5) * w[1],
        5.0,
    ];
    assert!(close(b.positions[5], shared), "{:?}", b.positions[5]);
    // A quarter turn about z leaves a normal along z as it was; a mirror
    // in x keeps it facing the same way, by the rule for a negative
    // determinant (SPEC-D.7.4).
    assert!(close(b.normals[7], [0.0, 0.0, -1.0]));
    let mirror = [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let flipped = bent(&m, &[mirror, mirror]);
    assert!(
        close(flipped.normals[0], [0.0, 0.0, -1.0]),
        "{:?}",
        flipped.normals[0]
    );
    assert_eq!(flipped.positions[0], [1.5, -0.5, 5.0]);
    // A joint of 2^20 times a normal of 2^20: 2^60 before it is divided,
    // and its length's square past what an f32 holds; divided, 1
    // (granskning 0150, fynd 5). A blend that flattens everything: 0.
    let mut long = arm();
    long.normals = vec![[0.6 * 1_048_576.0, 0.0, -0.8 * 1_048_576.0]; 8];
    let huge = [
        1_048_576.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1_048_576.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1_048_576.0,
        0.0,
    ];
    let unit = bent(&long, &[huge, huge]);
    assert!(
        close(unit.normals[0], [0.6, 0.0, -0.8]),
        "{:?}",
        unit.normals[0]
    );
    let flat = [0.0; 12];
    assert_eq!(bent(&long, &[flat, flat]).normals[0], [0.0; 3]);
    assert_eq!(
        crate::scene3d::unit_bounded([f32::INFINITY, 0.0, 0.0]),
        [0.0; 3]
    );
    assert_eq!(
        crate::scene3d::unit_bounded([0.0, -3.0e38, 0.0]),
        [0.0, -1.0, 0.0]
    );
    // The texture coordinates, colours and triangles are the model's.
    assert_eq!(
        (b.uvs.clone(), b.colors.clone(), b.indices.clone()),
        (m.uvs.clone(), m.colors.clone(), m.indices.clone())
    );

    // Drawn: the BEND's picture is the MESH's of the bent model, with a
    // shadow cast on a wall behind it.
    let mut wall = arm();
    wall.skin = None;
    wall.positions = vec![
        [-9.0, -9.0, 9.0],
        [9.0, -9.0, 9.0],
        [9.0, 9.0, 9.0],
        [-9.0, 9.0, 9.0],
    ];
    wall.normals.truncate(4);
    wall.uvs.truncate(4);
    wall.colors.truncate(4);
    wall.indices = vec![0, 1, 2, 0, 2, 3];
    wall.len = 8 + 4 * 36 + 12;
    let joints = vec![IDENTITY, elbow()];
    let with_bend = cache(vec![wall.clone(), arm()]);
    let bytes = list(&[
        Op::Scene(scene()),
        Op::Mesh(mesh(1)),
        Op::Bend(bend(2, joints.clone())),
    ]);
    let mut plain = bent(&arm(), &joints);
    plain.len = 8 + 36 * 8 + 2 * 18;
    let with_mesh = cache(vec![wall, plain]);
    let same = list(&[Op::Scene(scene()), Op::Mesh(mesh(1)), Op::Mesh(mesh(2))]);
    let a = picture(&bytes, &with_bend);
    assert_eq!(a, picture(&same, &with_mesh));
    // And it is not the model at rest.
    let rest = list(&[
        Op::Scene(scene()),
        Op::Mesh(mesh(1)),
        Op::Bend(bend(2, vec![IDENTITY, IDENTITY])),
    ]);
    assert_ne!(a, picture(&rest, &with_bend));
    // A MESH of the skinned model draws it at rest, unbent (SPEC-L.2.1).
    let as_mesh = list(&[Op::Scene(scene()), Op::Mesh(mesh(1)), Op::Mesh(mesh(2))]);
    assert_eq!(picture(&as_mesh, &with_bend), picture(&rest, &with_bend));
}

/// SPEC-L.2.5: the drawer checks each `BEND` again. One whose model has no
/// skin, or a skin of other joints, or a joint that is not finite is not
/// drawn, and the rest of the layer is; a list whose `BEND` stand out of
/// order, are more than 1 024, have more than 65 536 joints or a `BEND`
/// of no joints or more than 256 has no layer.
#[test]
fn spec_l_2_5_the_drawer_does_not_trust_a_bend() {
    let mut plain = arm();
    plain.skin = None;
    plain.len = 8 + 36 * 8 + 2 * 18;
    let images = cache(vec![arm(), plain]);
    let joints = vec![IDENTITY, elbow()];
    let drawn = |ops: Vec<Op>| layer(&ops, &images).map(|l| l.meshes.len());
    let ok = || Op::Bend(bend(1, joints.clone()));
    assert_eq!(drawn(vec![Op::Scene(scene()), ok()]), Some(1));
    // No skin, a skin of two joints given three, a joint not finite.
    let mut nan = bend(1, joints.clone());
    nan.joints[1][3] = f32::NAN;
    for bad in [
        bend(2, joints.clone()),
        bend(1, vec![IDENTITY; 3]),
        nan,
        bend(9, joints.clone()),
    ] {
        assert_eq!(
            drawn(vec![Op::Scene(scene()), Op::Bend(bad), ok()]),
            Some(1)
        );
    }
    // Out of order: a MESH after a BEND, a BEND after a GLASS.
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
        drawn(vec![Op::Scene(scene()), ok(), Op::Mesh(mesh(2))]),
        None
    );
    assert_eq!(drawn(vec![Op::Scene(scene()), glass.clone(), ok()]), None);
    assert_eq!(drawn(vec![Op::Scene(scene()), ok(), glass]), Some(2));
    // Counts: 1 025 BEND, 257 of 256 joints, one of none or 257.
    let many = |n: usize, j: usize| {
        let mut ops = vec![Op::Scene(scene())];
        ops.extend((0..n).map(|_| Op::Bend(bend(1, vec![IDENTITY; j]))));
        ops
    };
    assert!(drawn(many(1024, 2)).is_some());
    assert_eq!(drawn(many(1025, 2)), None);
    assert_eq!(
        drawn(many(256, 256)),
        Some(0),
        "of 256 joints, not the model's 2"
    );
    assert_eq!(drawn(many(257, 256)), None);
    assert_eq!(drawn(many(1, 0)), None);
    assert_eq!(drawn(many(1, 257)), None);
}

/// SPEC-D.4.3, SPEC-L.3.1: a `BEND` counts as a `MESH` toward the list's
/// million vertices, and a list past them bends nothing: 1 024 `BEND` of a
/// model of 65 536 vertices on four joints would be 67 million to bend,
/// seconds here, and are refused at once.
#[test]
fn spec_l_3_1_a_list_past_the_vertices_bends_nothing() {
    let n = m3::MAX_VERTICES as usize;
    let big = Model {
        positions: (0..n).map(|i| [i as f32 * 1e-4, 0.0, 5.0]).collect(),
        normals: vec![[0.0, 0.0, -1.0]; n],
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![[200, 200, 200]; n],
        indices: vec![0, 1, 2],
        len: (12 + 44 * n + 2 * 3) as u64,
        skin: Some(Skin {
            joints: 4,
            of: vec![[0, 1, 2, 3]; n],
            weights: vec![[64, 64, 64, 63]; n],
        }),
    };
    let images = cache(vec![big]);
    let bends = |count: usize| {
        let mut ops = vec![Op::Scene(scene())];
        ops.extend((0..count).map(|_| Op::Bend(bend(1, vec![elbow(); 4]))));
        ops
    };
    let fifteen = bends(15);
    let within = layer(&fifteen, &images).expect("983 040 vertices");
    assert_eq!(within.meshes.len(), 15);
    // Bent where it is counted: a unit a vertex, and the boxes of the
    // bent positions (SPEC-9.3.3).
    let mut bent = Vec::new();
    crate::scene3d::bent_positions(&within.meshes[0].model, &[elbow(); 4], &mut bent);
    let p = bent[1];
    assert!((p[0] - 0.5).abs() < 1e-5 && (p[1] + 0.4999).abs() < 1e-5 && (p[2] - 5.0).abs() < 1e-5);
    let c = charge(&within, 32, 32, 1.0, u64::MAX);
    assert!(c.units > 15 * n as u64, "{}", c.units);
    assert!(layer(&bends(16), &images).is_none(), "1 048 576 vertices");
    let at = std::time::Instant::now();
    assert!(layer(&bends(1024), &images).is_none());
    let took = at.elapsed();
    assert!(took.as_secs_f64() < 1.0, "refused in {took:?}");
}

/// SPEC-L.2.6, SPEC-9.3.3: a `BEND` is charged as the `MESH` of its bent
/// model, a unit a vertex more, after the list's `MESH` and before its
/// `GLASS`; one stretched over the window pays for the window, and one
/// that does not fit is not drawn, nor anything after it.
#[test]
fn spec_9_3_3_a_bend_is_charged_for_where_it_is_bent() {
    let joints = vec![IDENTITY, elbow()];
    let mut plain = bent(&arm(), &joints);
    plain.len = 8 + 36 * 8 + 2 * 18;
    let images = cache(vec![arm(), plain]);
    let cost = |ops: Vec<Op>| {
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let as_bend = cost(vec![Op::Scene(scene()), Op::Bend(bend(1, joints.clone()))]);
    let as_mesh = cost(vec![Op::Scene(scene()), Op::Mesh(mesh(2))]);
    assert_eq!(as_bend, as_mesh + 8, "a unit for each of its 8 vertices");
    // Stretched ten times along x by both joints: its boxes are the
    // window's, not its rest's.
    let wide = [10.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let stretched = cost(vec![
        Op::Scene(scene()),
        Op::Bend(bend(1, vec![wide, wide])),
    ]);
    let rest = cost(vec![
        Op::Scene(scene()),
        Op::Bend(bend(1, vec![IDENTITY; 2])),
    ]);
    assert!(stretched > 2 * rest, "{stretched} against {rest}");
    // Cut: a budget that holds the SCENE and the MESH but not the BEND.
    let ops = vec![
        Op::Scene(scene()),
        Op::Mesh(mesh(2)),
        Op::Bend(bend(1, joints.clone())),
        Op::Glass(Glass {
            model: 2,
            matrix: IDENTITY,
            image: 0,
            tint: [1.0; 3],
            gloss: 0.0,
            opacity: 0.5,
            flags: 0,
        }),
    ];
    let l = layer(&ops, &images).unwrap();
    let all = charge(&l, 32, 32, 1.0, u64::MAX);
    assert_eq!((all.meshes, all.cut), (3, None));
    let just_mesh = cost(vec![Op::Scene(scene()), Op::Mesh(mesh(2))]);
    let c = charge(&l, 32, 32, 1.0, just_mesh);
    assert_eq!((c.meshes, c.cut, c.units), (1, Some(2), just_mesh));
    // The layer keeps the living model: the GPU bends it, and the
    // reference where it draws and counts it (granskning 0150, fynd 3).
    let d = &l.meshes[1];
    let source = d.source.unwrap();
    assert!(Arc::ptr_eq(source, images.models.get(1).unwrap()));
    assert!(Arc::ptr_eq(&d.model, source));
    assert!(d.model.skin.is_some() && d.joints.is_some_and(|j| j.len() == 2));
}

/// SPEC-L.3.2: a `BEND` whose normals point away from the eye, as the
/// inside of cloth, is lit as one whose normals point at it; the `MESH` of
/// the same model is lit on its other side, in the dark.
#[test]
fn spec_l_3_2_a_bend_is_lit_on_the_side_the_eye_sees() {
    let mut inside = arm();
    inside.normals = vec![[0.0, 0.0, 1.0]; 8];
    let images = cache(vec![arm(), inside]);
    let joints = || vec![IDENTITY, IDENTITY];
    let draw = |op: Op| picture(&list(&[Op::Scene(scene()), op]), &images);
    let middle = |p: Vec<u8>| p[4 * (16 * 32 + 16)];
    let facing = middle(draw(Op::Bend(bend(1, joints()))));
    let away = middle(draw(Op::Bend(bend(2, joints()))));
    let mesh = middle(draw(Op::Mesh(mesh(2))));
    assert!(facing.abs_diff(away) <= 2, "{facing} {away}");
    assert!(mesh + 40 < away, "{mesh} {away}");
}
