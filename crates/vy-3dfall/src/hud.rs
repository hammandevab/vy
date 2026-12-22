//! ABI 1.9 (SPEC bilaga L): the GPU bends a `BEND` in its vertex
//! programs, the shadow map's and the pass before the layer's too, within
//! SPEC-11.3.3's tolerance of the reference, which bends on the CPU
//! (`scene3d::bent`). The cases: a tube of rings round a bent spine, as an
//! arm or a leg, in plain light and in linear light with the shadow in
//! corners; with a mirroring joint; with many `BEND` of one model; and
//! with the largest numbers the rules allow (granskning 0150, fynd 5).
//! Drawn by `motor2::run`.

use vy_dl::{Bend, DisplayList, Look, Mesh, Scene, Shade};
use vy_render::{ImageCache, Model, Skin};

use crate::Case;

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// A tube along y from 0 to 2, 16 rings of 12 vertices, on four joints
/// along it: each ring shared between the two joints nearest it.
fn tube() -> Model {
    let (rings, around) = (16usize, 12usize);
    let mut m = Model {
        positions: Vec::new(),
        normals: Vec::new(),
        uvs: Vec::new(),
        colors: Vec::new(),
        indices: Vec::new(),
        len: 0,
        skin: None,
    };
    let mut skin = Skin {
        joints: 4,
        of: Vec::new(),
        weights: Vec::new(),
    };
    for r in 0..rings {
        let y = 2.0 * r as f32 / (rings - 1) as f32;
        // Where along the four joints, 0 to 3.
        let at = y * 1.5;
        let j = (at as usize).min(2);
        let t = at - j as f32;
        let w1 = (t * 255.0).round() as u8;
        for k in 0..around {
            let a = k as f32 / around as f32 * std::f32::consts::TAU;
            let (s, c) = a.sin_cos();
            let radius = 0.22 - 0.04 * y;
            m.positions.push([radius * c, y, radius * s]);
            m.normals.push([c, 0.0, s]);
            m.uvs.push([k as f32 / around as f32, y]);
            m.colors.push([200, 150 + (k * 4) as u8, 110]);
            skin.of.push([j as u8, j as u8 + 1, 0, 0]);
            skin.weights.push([255 - w1, w1, 0, 0]);
        }
    }
    for r in 0..rings - 1 {
        for k in 0..around {
            let a = (r * around + k) as u16;
            let b = (r * around + (k + 1) % around) as u16;
            let (c, d) = (a + around as u16, b + around as u16);
            m.indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let n = m.positions.len();
    m.len = (12 + 44 * n + 2 * m.indices.len()) as u64;
    m.skin = Some(skin);
    m
}

/// A floor under it all, plain.
fn floor() -> Model {
    Model {
        positions: vec![
            [-6.0, 0.0, -6.0],
            [6.0, 0.0, -6.0],
            [6.0, 0.0, 6.0],
            [-6.0, 0.0, 6.0],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        colors: vec![[120, 110, 90]; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 4 * 36 + 12,
        skin: None,
    }
}

/// A turn of `deg` degrees about z round the point at height `y`, as a
/// 3 x 4 matrix.
fn turn_at(deg: f32, y: f32) -> [f32; 12] {
    let (s, c) = deg.to_radians().sin_cos();
    // x' = c x - s (y - h), y' = s x + c (y - h) + h.
    [c, -s, 0.0, s * y, s, c, 0.0, y - c * y, 0.0, 0.0, 1.0, 0.0]
}

/// 3 x 4 matrices multiplied, each with `0 0 0 1` under it.
fn mul(a: &[f32; 12], b: &[f32; 12]) -> [f32; 12] {
    let mut o = [0.0; 12];
    for r in 0..3 {
        for c in 0..4 {
            let mut v = (0..3).map(|k| a[4 * r + k] * b[4 * k + c]).sum::<f32>();
            if c == 3 {
                v += a[4 * r + 3];
            }
            o[4 * r + c] = v;
        }
    }
    o
}

/// The joints of an arm bent `deg` at each of its three inner joints.
fn bent_arm(deg: f32) -> Vec<[f32; 12]> {
    let mut joints = vec![IDENTITY];
    let mut m = IDENTITY;
    for k in 1..4 {
        m = mul(&m, &turn_at(deg, 2.0 * k as f32 / 3.0));
        joints.push(m);
    }
    joints
}

fn scene(sun: [f32; 3]) -> Scene {
    // The eye at (0, 1.5, -5) looking at (0, 0.8, 0).
    Scene {
        view: [
            1.0, 0.0, 0.0, 0.0, 0.0, 0.9903, 0.1386, -0.7925, 0.0, -0.1386, 0.9903, 5.1594,
        ],
        focal: 420.0,
        centre: [320.0, 200.0],
        near: 0.3,
        far: 60.0,
        sun_dir: sun,
        sun: [1.2, 1.0, 0.8],
        sky: [0.35, 0.4, 0.5],
        ground: [0.3, 0.25, 0.2],
        fog: [0.8, 0.7, 0.6],
        fog_start: 20.0,
        fog_full: 60.0,
        fog_most: 0.3,
        shadow_centre: [0.0, 0.0, 0.0],
        shadow_radius: 6.0,
        shadow_reach: 20.0,
        clear: [0.6, 0.6, 0.7],
    }
}

fn mesh(model: u32, matrix: [f32; 12]) -> Mesh {
    Mesh {
        model,
        matrix,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.4,
        flags: 6,
    }
}

/// A list of a floor and `arms` bent arms side by side, each bent by
/// `joints(i)`, with a look and a shade when `linear`.
fn arms(
    arms: usize,
    joints: impl Fn(usize) -> Vec<[f32; 12]>,
    linear: bool,
) -> (Vec<u8>, ImageCache) {
    let mut images = ImageCache::empty(0);
    images.models.add(floor()).unwrap();
    images.models.add(tube()).unwrap();
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene([0.5, 0.8, -0.4])).unwrap();
    dl.mesh(&mesh(1, IDENTITY), 2, 4).unwrap();
    if linear {
        dl.look(&Look {
            exposure: 1.2,
            bloom: 0.2,
            bloom_from: 1.5,
            haze: 0.6,
        })
        .unwrap();
        dl.shade(&Shade {
            ao_radius: 0.5,
            ao_strength: 0.8,
            soft: 2,
            sharp: 4,
            shafts: 0.0,
        })
        .unwrap();
    }
    for i in 0..arms {
        let x = (i as f32 - (arms as f32 - 1.0) / 2.0) * 0.9;
        let at = [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        dl.bend(
            &Bend {
                mesh: mesh(2, at),
                joints: joints(i),
            },
            360,
            192,
        )
        .unwrap();
    }
    dl.end().unwrap();
    (dl.bytes().to_vec(), images)
}

/// Granskning 0150, fynd 5: the largest numbers the rules allow. A quad
/// of half a unit made of positions of 2^-40, on one joint of 2^20 times
/// the identity, under a `MESH` matrix of 2^20, 2^20 and 2^-20 along its
/// axes: where it lands is ordinary, but its normals of 2^20 bent by the
/// joint are about 2^60, and after the matrix's cofactors about 2^100,
/// whose square no `f32` holds unless the bent normal is divided by its
/// length first (SPEC-L.3.1).
fn extreme() -> (Vec<u8>, ImageCache) {
    let tiny = 1.0 / 1_099_511_627_776.0;
    let big = 1_048_576.0f32;
    let mut images = ImageCache::empty(0);
    images.models.add(floor()).unwrap();
    let positions = vec![
        [-0.5 * tiny, -0.5 * tiny, 0.0],
        [0.5 * tiny, -0.5 * tiny, 0.0],
        [0.5 * tiny, 0.5 * tiny, 0.0],
        [-0.5 * tiny, 0.5 * tiny, 0.0],
    ];
    let normals = vec![
        [0.3 * big, 0.2 * big, -big],
        [-0.3 * big, 0.2 * big, -big],
        [-0.3 * big, -0.2 * big, -big],
        [0.3 * big, -0.2 * big, -big],
    ];
    images
        .models
        .add(Model {
            positions,
            normals,
            uvs: vec![[0.0, 0.0]; 4],
            colors: vec![[200, 180, 150]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            len: 12 + 4 * 44 + 12,
            skin: Some(Skin {
                joints: 1,
                of: vec![[0; 4]; 4],
                weights: vec![[255, 0, 0, 0]; 4],
            }),
        })
        .unwrap();
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene([0.5, 0.8, -0.4])).unwrap();
    dl.mesh(&mesh(1, IDENTITY), 2, 4).unwrap();
    for (x, mirror) in [(-0.7f32, 1.0f32), (0.7, -1.0)] {
        let joint = [
            big * mirror,
            0.0,
            0.0,
            0.0,
            0.0,
            big,
            0.0,
            0.0,
            0.0,
            0.0,
            big,
            0.0,
        ];
        let matrix = [
            big,
            0.0,
            0.0,
            x,
            0.0,
            big,
            0.0,
            1.0,
            0.0,
            0.0,
            1.0 / big,
            0.0,
        ];
        dl.bend(
            &Bend {
                mesh: mesh(2, matrix),
                joints: vec![joint],
            },
            2,
            4,
        )
        .unwrap();
    }
    dl.end().unwrap();
    (dl.bytes().to_vec(), images)
}

/// The cases of ABI 1.9.
pub fn cases() -> Vec<Case> {
    let (a, ia) = arms(3, |i| bent_arm(20.0 + 15.0 * i as f32), false);
    let (b, ib) = arms(3, |i| bent_arm(-25.0 * (i as f32 + 1.0)), true);
    // A joint that mirrors in x and stretches: the normals turned over by
    // the rule for a negative determinant (SPEC-L.3.1).
    let mirror = |_| {
        let mut j = bent_arm(30.0);
        j[3] = mul(
            &j[3],
            &[-1.2, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        );
        j
    };
    let (c, ic) = arms(2, mirror, true);
    let (d, id) = arms(24, |i| bent_arm(4.0 * i as f32 - 40.0), false);
    let (e, ie) = extreme();
    // The normals into the tube, as the inside of cloth: lit on the side
    // the eye sees (SPEC-L.3.2).
    let (f, _) = arms(3, |i| bent_arm(20.0 + 15.0 * i as f32), true);
    let mut inside = tube();
    for n in &mut inside.normals {
        *n = n.map(|v| -v);
    }
    let mut inner = ImageCache::empty(0);
    inner.models.add(floor()).unwrap();
    inner.models.add(inside).unwrap();
    vec![
        ("three arms bent in plain light", a, ia),
        ("three arms bent the other way in linear light", b, ib),
        ("an arm whose last joint mirrors", c, ic),
        ("24 BEND of one model", d, id),
        ("the largest numbers in a joint and a matrix", e, ie),
        ("three arms seen from their inside", f, inner),
    ]
}
