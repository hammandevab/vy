//! What a model costs at the most (`rough.rs`) against what it costs, as
//! the reference counts it (SPEC-9.3.3): never less, whatever the scene;
//! and that a window that asks this way draws what the reference draws.

use vy_abi::m3;
use vy_dl::{Bend, Far, Glass, Light, Many, Mesh, Mirror, Op, Scene, Shade, Water, Wind};

use crate::counted::Counted;
use crate::model::rough::{Rough, Stand};
use crate::model::Skin;
use crate::raster::OP_UNITS;
use crate::scene3d::{charge, layer, Counting, Drawn, BOTH};
use crate::stage::{look, models, stage, IDENTITY};
use crate::{ImageCache, Model, RgbaImage};

/// What the triangles in part `k` of `d`'s model cost.
fn counted(counting: &Counting, d: &Drawn, rough: &Rough, k: u32) -> u64 {
    match rough.halves(k) {
        Some((a, b)) => counted(counting, d, rough, a) + counted(counting, d, rough, b),
        None => counting.boxes(d, Some(rough.few(k)), BOTH, &mut Default::default()),
    }
}

/// Numbers that are the same each time.
pub(crate) struct Dice(pub(crate) u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }

    /// Between `-most` and `most`.
    fn upto(&mut self, most: f32) -> f32 {
        ((self.next() % 20_001) as f32 / 10_000.0 - 1.0) * most
    }

    fn point(&mut self, most: f32) -> [f32; 3] {
        core::array::from_fn(|_| self.upto(most))
    }

    /// A turn, made `size` times as large, and in some of them pulled out
    /// or pushed askew, with its middle within `out`.
    fn matrix(&mut self, size: f32, out: f32) -> [f32; 12] {
        let [a, b, c] = self.point(3.2);
        let (sa, ca) = a.sin_cos();
        let (sb, cb) = b.sin_cos();
        let (sc, cc) = c.sin_cos();
        let turn = [
            [cb * cc, sa * sb * cc - ca * sc, ca * sb * cc + sa * sc],
            [cb * sc, sa * sb * sc + ca * cc, ca * sb * sc - sa * cc],
            [-sb, sa * cb, ca * cb],
        ];
        let pull = if self.one_in(3) {
            core::array::from_fn(|_| 0.2 + self.upto(1.0).abs() * 2.0)
        } else {
            [1.0; 3]
        };
        let askew = if self.one_in(4) { self.upto(1.0) } else { 0.0 };
        let at = self.point(out);
        core::array::from_fn(|k| match (k / 4, k % 4) {
            (r, 3) => at[r],
            (r, 1) => size * (turn[r][1] * pull[1] + askew * turn[r][0]),
            (r, c) => size * turn[r][c] * pull[c],
        })
    }

    /// A surface of `side` x `side` squares, or as many loose triangles,
    /// about two across; with `joints` over 0, a skin.
    fn model(&mut self, side: usize, joints: usize) -> Model {
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        if self.one_in(3) {
            for _ in 0..2 * side * side {
                let (at, wide) = (self.point(1.0), self.upto(0.7));
                for _ in 0..3 {
                    indices.push(positions.len() as u16);
                    let by = self.point(wide);
                    positions.push(core::array::from_fn(|k| at[k] + by[k]));
                }
            }
        } else {
            let (bump, thin) = (self.upto(0.4), 0.02 + self.upto(1.0).abs());
            for y in 0..=side {
                for x in 0..=side {
                    let [u, v] = [x, y].map(|k| 2.0 * k as f32 / side as f32 - 1.0);
                    positions.push([u, v * thin, bump * (3.0 * u).sin() * (2.0 * v).cos()]);
                }
            }
            for y in 0..side {
                for x in 0..side {
                    let a = (y * (side + 1) + x) as u16;
                    let b = a + side as u16 + 1;
                    indices.extend([a, a + 1, b + 1, a, b + 1, b]);
                }
            }
        }
        let n = positions.len();
        let skin = (joints > 0).then(|| {
            // Each joint has its place, and moves most what is nearest it.
            let places: Vec<[f32; 3]> = (0..joints).map(|_| self.point(1.0)).collect();
            let loose = self.one_in(4);
            let mut skin = Skin {
                joints: joints as u32,
                of: Vec::new(),
                weights: Vec::new(),
            };
            for p in &positions {
                let away = |j: &usize| {
                    let q = places[*j];
                    (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>()
                };
                let mut its: Vec<usize> = (0..joints).collect();
                its.sort_by(|a, b| away(a).total_cmp(&away(b)));
                its.resize(4, its[0]);
                if loose {
                    its = (0..4).map(|_| self.below(joints)).collect();
                }
                let (mut left, mut of, mut weights) = (255u8, [0; 4], [0; 4]);
                for k in 0..4 {
                    of[k] = its[k] as u8;
                    weights[k] = if k == 3 {
                        left
                    } else {
                        self.below(usize::from(left) + 1) as u8
                    };
                    left -= weights[k];
                }
                skin.of.push(of);
                skin.weights.push(weights);
            }
            skin
        });
        Model {
            normals: vec![[0.0, 0.0, -1.0]; n],
            uvs: vec![[0.0, 0.0]; n],
            colors: vec![[255; 3]; n],
            len: (12 + 44 * n + 2 * indices.len()) as u64,
            positions,
            indices,
            skin,
        }
    }
}

const JOINTS: [usize; 8] = [0, 0, 0, 0, 1, 2, 7, 20];

/// Models 1 to 8, the last four with a skin, and two pictures.
pub(crate) fn cache(dice: &mut Dice) -> ImageCache {
    let mut all = Vec::new();
    for joints in JOINTS {
        let side = 1 + dice.below(14);
        all.push(dice.model(side, joints));
    }
    let png = RgbaImage::new(4, 4).encode_png().unwrap();
    let mut images = ImageCache::from_bytes(vec![png.clone(), png]);
    images.ensure(1);
    images.ensure(2);
    images.models = models(all).models;
    images
}

fn scene(dice: &mut Dice, w: f32, h: f32) -> Scene {
    let far = 6.0 + dice.upto(1.0).abs() * 60.0;
    Scene {
        view: dice.matrix(1.0, 3.0),
        focal: 0.4 * w + dice.upto(1.0).abs() * w,
        centre: [0.5 * w + dice.upto(0.6 * w), 0.5 * h + dice.upto(0.6 * h)],
        near: 0.02 + dice.upto(0.5).abs(),
        far,
        sun_dir: dice.point(1.0),
        shadow_centre: dice.point(4.0),
        shadow_radius: 1.0 + dice.upto(20.0).abs(),
        shadow_reach: 1.0 + dice.upto(20.0).abs(),
        ..stage()
    }
}

/// A list of all that is counted, some of it left out.
pub(crate) fn list(dice: &mut Dice, w: f32, h: f32) -> Vec<Op> {
    let flags = [
        0,
        m3::CASTS,
        m3::RECEIVES,
        m3::CASTS | m3::RECEIVES,
        m3::UNLIT,
    ];
    let out = [4.0, 12.0, 60.0][dice.below(3)];
    let mesh = |dice: &mut Dice, model: usize| Mesh {
        model: model as u32,
        matrix: {
            let size = [0.05, 1.0, 1.0, 8.0][dice.below(4)];
            dice.matrix(size, out)
        },
        image: dice.below(3) as u16,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: flags[dice.below(flags.len())] as u8,
    };
    let mut ops = vec![Op::Scene(scene(dice, w, h))];
    for _ in 0..dice.below(6) {
        let model = 1 + dice.below(4);
        ops.push(Op::Mesh(mesh(dice, model)));
    }
    if dice.one_in(2) {
        let model = 1 + dice.below(4);
        let one = mesh(dice, model);
        let instances = (0..1 + dice.below(9)).map(|_| (dice.matrix(1.0, out), [1.0; 3]));
        ops.push(Op::Many(Many {
            model: one.model,
            image: one.image,
            gloss: 0.0,
            flags: one.flags,
            instances: instances.collect(),
        }));
    }
    for _ in 0..dice.below(4) {
        let model = 4 + dice.below(4);
        // A body's joints stay near where they were; some do not.
        let (size, wide) = if dice.one_in(4) {
            (1.0, 3.0)
        } else {
            (0.0, 0.4)
        };
        let joints = (0..JOINTS[model]).map(|_| {
            let by = dice.matrix(if size > 0.0 { size } else { 0.25 }, wide);
            core::array::from_fn(|k| by[k] + if size > 0.0 { 0.0 } else { IDENTITY[k] })
        });
        let joints = joints.collect();
        ops.push(Op::Bend(Bend {
            mesh: mesh(dice, model + 1),
            joints,
        }));
    }
    for _ in 0..dice.below(3) {
        let model = 1 + dice.below(4);
        let its = mesh(dice, model);
        ops.push(Op::Glass(Glass {
            model: its.model,
            matrix: its.matrix,
            image: its.image,
            tint: its.tint,
            gloss: 0.0,
            opacity: 0.5,
            flags: its.flags,
        }));
    }
    let dressed = dice.one_in(2);
    if dressed {
        ops.push(Op::Look(look()));
    }
    for _ in 0..dice.below(4) {
        ops.push(Op::Light(Light {
            at: dice.point(out),
            color: [1.0; 3],
            reach: 0.5 + dice.upto(out).abs(),
        }));
    }
    if dressed && dice.one_in(2) {
        ops.push(Op::Shade(Shade {
            ao_radius: 1.0,
            ao_strength: 0.5,
            soft: 0,
            sharp: 1,
            shafts: 0.0,
        }));
    }
    if dressed && dice.one_in(2) {
        let waves = [[0.2, 3.0, 0.08, 1.0]; 4];
        ops.push(Op::Water(Water {
            model: 1,
            matrix: dice.matrix(4.0, out),
            colour: [0.1; 3],
            time: 0.0,
            waves,
        }));
        ops.push(Op::Mirror(Mirror {
            height: dice.upto(3.0),
            ripple: 0.0,
        }));
    }
    if dice.one_in(3) {
        ops.push(Op::Far(Far {
            centre: dice.point(5.0),
            radius: 30.0,
            reach: 40.0,
        }));
    }
    if dice.one_in(3) {
        let [x, _, z] = dice.point(1.0);
        ops.push(Op::Wind(Wind {
            image: 1,
            x,
            z,
            phase: dice.upto(6.2).abs(),
        }));
    }
    // All of it far away from the middle of the world, the eye too, where
    // the numbers no longer hold a hundredth.
    if dice.one_in(5) {
        let by = dice.point(200_000.0);
        let to = |m: &mut [f32; 12]| (0..3).for_each(|r| m[4 * r + 3] += by[r]);
        for op in &mut ops {
            match op {
                Op::Scene(sc) => {
                    let v = &mut sc.view;
                    for r in 0..3 {
                        v[4 * r + 3] -= (0..3).map(|c| v[4 * r + c] * by[c]).sum::<f32>();
                        sc.shadow_centre[r] += by[r];
                    }
                }
                Op::Mesh(m) => to(&mut m.matrix),
                Op::Bend(b) => to(&mut b.mesh.matrix),
                Op::Glass(g) => to(&mut g.matrix),
                Op::Water(w) => to(&mut w.matrix),
                Op::Many(m) => m.instances.iter_mut().for_each(|i| to(&mut i.0)),
                Op::Light(l) => (0..3).for_each(|k| l.at[k] += by[k]),
                Op::Far(f) => (0..3).for_each(|k| f.centre[k] += by[k]),
                _ => {}
            }
        }
    }
    // In the order the ops must have (SPEC-L.1.2).
    ops.sort_by_key(|op| match op {
        Op::Scene(_) => 0,
        Op::Mesh(_) => 1,
        Op::Look(_) => 2,
        Op::Light(_) => 3,
        Op::Shade(_) => 4,
        Op::Mirror(_) => 5,
        Op::Far(_) => 6,
        Op::Wind(_) => 7,
        Op::Bend(_) | Op::Many(_) => 8,
        Op::Water(_) => 9,
        _ => 10,
    });
    ops
}

pub(crate) const SIZES: [(u32, u32, f32); 3] = [(320, 200, 1.0), (96, 160, 2.0), (640, 48, 1.5)];

/// SPEC-9.3.3: a part of a mesh never costs more than is said without a
/// look at its triangles, and what its parts cost is what the mesh costs.
#[test]
fn spec_9_3_3_no_part_costs_more_than_its_most() {
    let mut dice = Dice(0x5EED_2024_1224);
    let (mut parts, mut seen, mut over) = (0, 0, Vec::new());
    for round in 0..300 {
        let images = cache(&mut dice);
        for _ in 0..8 {
            let (w, h, scale) = SIZES[dice.below(3)];
            let ops = list(&mut dice, w as f32 / scale, h as f32 / scale);
            let lay = layer(&ops, &images).expect("a layer that holds");
            let counting = Counting::new(&lay, scale, w as usize, h as usize);
            for d in &lay.meshes {
                let rough = images.models.rough(d.mesh.model).unwrap();
                let stand = Stand::new(&d.mesh.matrix, d.joints);
                let mut left = vec![0u32];
                let mut whole = 0;
                while let Some(k) = left.pop() {
                    let its = counted(&counting, d, rough, k);
                    let at_most = counting.at_most(d, rough, k, &stand).unwrap();
                    assert!(
                        its as f64 <= at_most,
                        "round {round}, model {}, part {k}: {its} of {at_most}, {ops:?}",
                        d.mesh.model
                    );
                    parts += 1;
                    seen += usize::from(its > 0);
                    match rough.halves(k) {
                        Some((a, b)) => left.extend([a, b]),
                        None => {
                            whole += its;
                            if its > 0 {
                                over.push((at_most / its as f64 * 100.0) as u64);
                            }
                        }
                    }
                }
                let bent = if d.joints.is_some() {
                    rough.vertices()
                } else {
                    0
                };
                assert_eq!(
                    counting.mesh(d, &mut Default::default()),
                    OP_UNITS + bent + whole / counting.share,
                    "round {round}: the parts are the mesh"
                );
            }
        }
    }
    assert!(seen > parts / 5, "{seen} of {parts} seen");
    // And it says something: half of the least parts that are seen are
    // said to cost less than this many times what they do.
    over.sort_unstable();
    let half = over[over.len() / 2];
    assert!(half < 1_200, "{half} in a hundred, of {} parts", over.len());
}

/// SPEC-D.4.1, SPEC-9.3.3: what a window is told fits does, with as much
/// over as it asked for and at a cost that is never said too low; and it is
/// told nothing when the layer does not fit.
#[test]
fn spec_9_3_3_what_is_said_to_fit_does() {
    let mut dice = Dice(0xF175);
    let (mut fits, mut not) = (0, 0);
    for _ in 0..60 {
        let images = cache(&mut dice);
        for _ in 0..8 {
            let (w, h, scale) = SIZES[dice.below(3)];
            let ops = list(&mut dice, w as f32 / scale, h as f32 / scale);
            let lay = layer(&ops, &images).unwrap();
            let all = charge(&lay, w, h, scale, u64::MAX);
            for (more, spare) in [(0, 0), (1, 0), (all.units, 0), (all.units, all.units / 2)] {
                let budget = all.units + more - u64::from(more == 0);
                let exact = charge(&lay, w, h, scale, budget);
                let of = (1, &images.models);
                let (said, about) =
                    Counted::default().charge(&lay, of, (w, h, scale), (budget, spare));
                if about {
                    assert_eq!((exact.cut, said.cut), (None, None));
                    assert_eq!(said.meshes, exact.meshes);
                    assert!(said.units >= exact.units, "{said:?} of {exact:?}");
                    assert!(said.units <= budget - spare);
                    fits += 1;
                } else {
                    // Counted to the last fiftieth before it is given up, but
                    // for a MANY's 64 units an instance.
                    let many = 64 * lay.meshes.len() as u64 + budget / 50;
                    assert!(exact.units + many + spare >= budget || exact.cut.is_some());
                    assert_eq!(said, exact);
                    not += 1;
                }
            }
        }
    }
    assert!(fits > 400 && not > 400, "{fits} and {not}");
}

/// SPEC-9.3.3: nor with numbers chosen for it. A joint that pulls out a
/// thousand times or a million what the mesh's matrix pushes in as much
/// again: the numbers on the way are far larger than the triangles, and so
/// is what they are off by (review 0199, finding 2).
#[test]
fn spec_9_3_3_a_joint_that_pulls_out_what_the_matrix_pushes_in() {
    let mut dice = Dice(0x199);
    let (mut positions, mut indices) = (Vec::new(), Vec::new());
    for _ in 0..900 {
        let at = dice.point(1.0);
        for _ in 0..3 {
            indices.push(positions.len() as u16);
            let by = dice.point(0.001);
            positions.push(core::array::from_fn(|k| at[k] + by[k]));
        }
    }
    let n = positions.len();
    let images = models(vec![Model {
        normals: vec![[0.0, 0.0, -1.0]; n],
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![[255; 3]; n],
        len: (12 + 44 * n + 2 * indices.len()) as u64,
        positions,
        indices,
        skin: Some(Skin {
            joints: 1,
            of: vec![[0; 4]; n],
            weights: vec![[255, 0, 0, 0]; n],
        }),
    }]);
    // As much longer along a way that is none of the axes.
    let u = [0.6f64, 0.48, 0.64];
    let along = |much: f64, z: f32| -> [f32; 12] {
        core::array::from_fn(|k| match (k / 4, k % 4) {
            (r, 3) => [0.0, 0.0, z][r],
            (r, c) => (f64::from(u8::from(r == c)) + (much - 1.0) * u[r] * u[c]) as f32,
        })
    };
    let mut worst = 0.0f64;
    for much in [1.0, 1e2, 1e3, 1e4, 1e5, 1e6] {
        let ops = [
            Op::Scene(Scene {
                focal: 800.0,
                centre: [640.0, 400.0],
                near: 0.1,
                ..stage()
            }),
            Op::Bend(Bend {
                mesh: Mesh {
                    matrix: along(1.0 / much, 3.0),
                    ..crate::stage::mesh()
                },
                joints: vec![along(much, 0.0)],
            }),
        ];
        worst = worst.max(dearest(&ops, &images, 1280, 800));
    }
    assert!(worst <= 1.0, "{worst}");
}

/// Nor one that goes through a `near` that is next to nothing beside its
/// numbers: what is cut there lands anywhere (the same finding).
#[test]
fn spec_9_3_3_triangles_through_a_near_that_is_next_to_nothing() {
    let mut dice = Dice(0x0EA2);
    let mut worst = 0.0f64;
    for near in [0.1f32, 1e-2, 1e-3, 1e-4, 1e-5, vy_abi::m3::MIN_NEAR] {
        for deep in [10.0f32, 1e2, 1e3, 1e5] {
            let (mut positions, mut indices) = (Vec::new(), Vec::new());
            for _ in 0..200 {
                for z in [-deep, deep, deep] {
                    indices.push(positions.len() as u16);
                    // All of it to the right of the window.
                    let x = deep * (3.0 + dice.upto(0.1).abs());
                    let far = z * (0.5 + dice.upto(0.5).abs());
                    positions.push([x, dice.upto(0.1 * deep), far]);
                }
            }
            let n = positions.len();
            let images = models(vec![Model {
                normals: vec![[0.0, 0.0, -1.0]; n],
                uvs: vec![[0.0, 0.0]; n],
                colors: vec![[255; 3]; n],
                len: (8 + 36 * n + 2 * indices.len()) as u64,
                positions,
                indices,
                skin: None,
            }]);
            let ops = [
                Op::Scene(Scene {
                    focal: 800.0,
                    centre: [640.0, 400.0],
                    near,
                    far: 1e6,
                    ..stage()
                }),
                Op::Mesh(crate::stage::mesh()),
            ];
            worst = worst.max(dearest(&ops, &images, 1280, 800));
        }
    }
    assert!(worst <= 1.0, "{worst}");
}

/// The most a part of what is drawn costs beside what is said of it.
fn dearest(ops: &[Op], images: &ImageCache, w: usize, h: usize) -> f64 {
    let lay = layer(ops, images).expect("a layer that holds");
    let counting = Counting::new(&lay, 1.0, w, h);
    let mut worst = 0.0f64;
    for d in &lay.meshes {
        let rough = images.models.rough(d.mesh.model).unwrap();
        let stand = Stand::new(&d.mesh.matrix, d.joints);
        let mut left = vec![0u32];
        while let Some(k) = left.pop() {
            let its = counted(&counting, d, rough, k) as f64;
            let most = counting.at_most(d, rough, k, &stand);
            let most = most.unwrap_or(f64::INFINITY);
            if its > 0.0 {
                worst = worst.max(its / most.max(1e-9));
            }
            if let Some((a, b)) = rough.halves(k) {
                left.extend([a, b]);
            }
        }
    }
    worst
}
