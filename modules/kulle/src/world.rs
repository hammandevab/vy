//! What the hill looks like. Where things stand is the rules' to say
//! (`rules::hill`): here they get a form and a colour.
//!
//! All of it is built from shapes in the page, a piece a frame, so that no
//! frame takes too long. A figure or a house of your own comes from a file
//! instead: `vy-dev import` and the store in `lib.rs`.

use alloc::vec::Vec;
use rules::hill::{self, height};
use vy_sdk::follow::{Shape, Veil};
use vy_sdk::m3::{self, Glass, Instance, Many, Mesh, Model, ModelId};
use vy_sdk::math::{cos, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::shapes::{cuboid, grid, lathe, ring};
use vy_sdk::space::{chance, place, place_sized, stretch, unit, M34, TAU, V3};

/// How far out the ground is drawn, and in how many pieces it is built.
const WIDE: f32 = 60.0;
const PIECES: u32 = 8;
const CELLS: u16 = 96;
/// How many trees stand over the ledge, where nobody comes.
const WOOD: u32 = 150;
/// How many tufts of grass there are on the hill.
const GRASS_TUFTS: u32 = 1_600;
/// How far off grass is seen.
const SEEN: f32 = 17.0;
/// Half as wide as the path is.
const PATH: f32 = 1.1;

/// A point of the rules' ground, `y` over it.
pub(crate) fn on(p: [f32; 2], y: f32) -> V3 {
    [p[0], height(p) + y, p[1]]
}

/// Something that stands on the hill, and that may stand in the way.
struct Thing {
    kind: usize,
    at: M34,
    tint: V3,
}

#[derive(Default)]
pub(crate) struct World {
    ground: Vec<ModelId>,
    sky: Option<ModelId>,
    /// A tree, a stone, and a wall a metre each way.
    kinds: Vec<(ModelId, Shape)>,
    things: Vec<Thing>,
    wood: Vec<Instance>,
    tufts: Vec<Instance>,
    grass: Option<ModelId>,
    bowl: Option<ModelId>,
    /// A fan as wide as a guard's blow, and a ring.
    fan: Option<ModelId>,
    ring: Option<ModelId>,
    built: u32,
}

/// How many frames it takes.
pub(crate) const STEPS: u32 = PIECES + 6;

fn upload(m: &Model) -> Result<ModelId, VyError> {
    m3::upload(&m.to_bytes())
}

fn mixed(a: V3, b: V3, u: f32) -> V3 {
    let u = u.clamp(0.0, 1.0);
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * u)
}

fn rgb(c: V3) -> [u8; 3] {
    c.map(|v| v.clamp(0.0, 255.0) as u8)
}

/// How far `p` is from the path.
fn from_path(p: [f32; 2]) -> f32 {
    let mut best = f32::MAX;
    for w in hill::PATH.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let u = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / (dx * dx + dz * dz);
        let u = u.clamp(0.0, 1.0);
        let (x, z) = (a[0] + u * dx - p[0], a[1] + u * dz - p[1]);
        best = best.min(x * x + z * z);
    }
    sqrt(best)
}

const GRASS: V3 = [104.0, 156.0, 74.0];
const DRY: V3 = [150.0, 168.0, 84.0];
const EARTH: V3 = [168.0, 124.0, 80.0];
const ROCK: V3 = [142.0, 138.0, 130.0];

fn ground(piece: u32) -> Model {
    let mut m = Model::new();
    let rows = CELLS / PIECES as u16;
    let wide = 2.0 * WIDE;
    grid(&mut m, CELLS, rows, |u, v| {
        let v = (piece as f32 + v) / PIECES as f32;
        let p = [wide * u - WIDE, wide * v - WIDE];
        let y = height(p);
        let e = 0.6;
        let slope = [
            (height([p[0] + e, p[1]]) - y) / e,
            (height([p[0], p[1] + e]) - y) / e,
        ];
        let n = unit([-slope[0], 1.0, -slope[1]]);
        let spot = chance((p[0] * 7.0) as i32 as u32, (p[1] * 7.0) as i32 as u32, 3);
        let mut c = mixed(GRASS, DRY, 0.7 * spot + 0.05 * y);
        let off = from_path(p) + 0.5 * (spot - 0.5);
        c = mixed(EARTH, c, (off - PATH) / 0.4);
        let r = sqrt(p[0] * p[0] + p[1] * p[1]) - hill::EDGE;
        if (-0.7..1.3).contains(&r) {
            c = ROCK.map(|v| v * (0.8 + 0.3 * spot));
        }
        ([p[0], y, p[1]], n, [0.5; 2], rgb(c))
    });
    m
}

/// A tree of size 1: a trunk and three skirts of needles.
fn tree() -> Model {
    let mut m = Model::new();
    let bark = [112, 82, 58];
    let r = hill::TRUNK;
    let trunk = [(-0.4, 1.3 * r, bark), (0.3, r, bark), (2.2, 0.6 * r, bark)];
    lathe(&mut m, [0.0; 3], &trunk, 8, 0.0);
    for (y, wide, tall, k) in [
        (1.5, 1.7, 2.0, 0.86),
        (2.6, 1.35, 1.8, 1.0),
        (3.7, 0.95, 1.7, 1.14),
    ] {
        let c = |k: f32| rgb([58.0 * k, 122.0 * k, 72.0 * k]);
        let rings = [
            (y, 0.25 * wide, c(0.6 * k)),
            (y + 0.12, wide, c(0.8 * k)),
            (y + tall, 0.0, c(1.2 * k)),
        ];
        lathe(&mut m, [0.0; 3], &rings, 11, 0.0);
    }
    m
}

/// A tuft of grass: seven blades that lean out.
fn tuft() -> Model {
    let mut m = Model::new();
    for i in 0..7u32 {
        let c = |k: u32| chance(i, k, 51);
        let a = TAU * (i as f32 + c(1)) / 7.0;
        let (out, side) = ([sin(a), cos(a)], [cos(a), -sin(a)]);
        let (foot, tall, lean) = (0.09 * c(2), 0.26 + 0.2 * c(3), 0.1 + 0.12 * c(4));
        let at = |along: f32, up: f32, wide: f32| {
            let far = foot + along;
            [
                far * out[0] + wide * side[0],
                up,
                far * out[1] + wide * side[1],
            ]
        };
        let up = [0.0, 1.0, 0.0];
        let (dark, light) = ([92, 146, 62], [176, 208, 104]);
        let v = [
            (at(0.0, 0.0, 0.03), dark),
            (at(0.0, 0.0, -0.03), dark),
            (at(lean, tall, 0.0), light),
        ]
        .map(|(p, rgb)| m.vertex(p, up, [0.5; 2], rgb).unwrap_or(0));
        // Seen from both sides.
        m.triangle(v[0], v[1], v[2]);
        m.triangle(v[1], v[0], v[2]);
    }
    m
}

/// A stone of radius 1, and no two sides alike.
fn stone() -> Model {
    let mut m = Model::new();
    grid(&mut m, 9, 6, |u, v| {
        let (up, round) = (0.5 * TAU * v, TAU * u);
        let (i, j) = ((u * 9.0 + 0.5) as u32 % 9, (v * 6.0 + 0.5) as u32);
        let r = 0.86 + 0.26 * chance(i, j, 11);
        let n = [sin(up) * cos(round), cos(up), sin(up) * sin(round)];
        let k = 0.8 + 0.3 * chance(i, j, 12);
        let p = [n[0] * r, 0.72 * n[1] * r + 0.25, n[2] * r];
        (p, n, [u, v], rgb([150.0 * k, 146.0 * k, 138.0 * k]))
    });
    m
}

fn bowl() -> Model {
    let mut m = Model::new();
    let (a, b) = ([128, 124, 118], [96, 90, 86]);
    let rings = [
        (-0.3, 0.62, a),
        (0.15, 0.5, a),
        (0.6, 0.3, b),
        (0.8, 0.42, a),
        (1.05, hill::BOWL, a),
        (1.0, 0.5, b),
        (0.92, 0.0, [44, 34, 30]),
    ];
    lathe(&mut m, [0.0; 3], &rings, 16, 0.0);
    m
}

impl World {
    /// The next piece of it; true when there is no more to build.
    #[inline(never)]
    pub(crate) fn builds(&mut self) -> Result<bool, VyError> {
        match self.built {
            k if k < PIECES => self.ground.push(upload(&ground(k))?),
            k if k < PIECES + 3 => {
                let m = match k - PIECES {
                    0 => tree(),
                    1 => stone(),
                    _ => {
                        let mut wall = Model::new();
                        let rgb = [168, 160, 148];
                        cuboid(&mut wall, [-1.0, 0.0, -1.0], [1.0; 3], rgb, 0.0);
                        wall
                    }
                };
                let bytes = m.to_bytes();
                self.kinds.push((m3::upload(&bytes)?, Shape::of(&bytes)));
            }
            k if k < PIECES + 4 => self.stands(),
            k if k < PIECES + 5 => {
                self.grass = Some(upload(&tuft())?);
                self.grows();
            }
            k if k < STEPS => {
                self.bowl = Some(upload(&bowl())?);
                let mut m = Model::new();
                ring(&mut m, 0.15, -1.1, 1.1, 24, [255; 3]);
                self.fan = Some(upload(&m)?);
                let mut m = Model::new();
                ring(&mut m, 0.9, 0.0, TAU, 40, [255; 3]);
                self.ring = Some(upload(&m)?);
                // The sky is a bowl over it all: light at its edge, deep above.
                let mut m = Model::new();
                let sky = [
                    (-60.0, 150.0, [226, 236, 226]),
                    (6.0, 150.0, [226, 236, 226]),
                    (34.0, 142.0, [160, 212, 236]),
                    (84.0, 112.0, [92, 172, 232]),
                    (130.0, 0.0, [58, 132, 218]),
                ];
                lathe(&mut m, [0.0; 3], &sky, 24, 0.0);
                self.sky = Some(upload(&m)?);
            }
            _ => return Ok(true),
        }
        self.built += 1;
        Ok(self.built == STEPS)
    }

    /// How much of it is there.
    pub(crate) fn share(&self) -> f32 {
        self.built as f32 / STEPS as f32
    }

    /// Everything where the rules have it, and a wood round it.
    fn stands(&mut self) {
        let many = |n: usize, k: u32| chance(n as u32, k, 21);
        self.wood = (0..WOOD)
            .map(|n| {
                let c = |k: u32| chance(n, k, 33);
                let a = TAU * (n as f32 + 0.8 * c(1)) / WOOD as f32;
                let r = hill::EDGE + 2.0 + 17.0 * c(2) * c(2);
                let at = [r * sin(a), r * cos(a)];
                let k = 0.8 + 0.3 * c(5);
                Instance {
                    matrix: place_sized(on(at, -0.1), TAU * c(4), 1.0 + 0.9 * c(3)),
                    tint: [0.8 * k, k, 0.95 * k],
                }
            })
            .collect();
        for (n, (p, size)) in hill::TREES.iter().enumerate() {
            self.things.push(Thing {
                kind: 0,
                at: place_sized(on(*p, 0.0), TAU * many(n, 1), *size),
                tint: [0.85 + 0.3 * many(n, 2), 0.9 + 0.2 * many(n, 3), 0.9],
            });
        }
        for (n, (p, wide)) in hill::STONES.iter().enumerate() {
            self.things.push(Thing {
                kind: 1,
                at: place_sized(on(*p, 0.0), TAU * many(n, 4), *wide),
                tint: [0.9 + 0.2 * many(n, 5); 3],
            });
        }
        for (p, half) in hill::WALLS {
            // From under the lowest of its corners.
            self.things.push(Thing {
                kind: 2,
                at: stretch(on(p, -0.8), [half[0], hill::WALL_HIGH + 0.8, half[1]]),
                tint: [1.0; 3],
            });
        }
    }

    /// Grass where nobody has trodden: more of it a little way from the path.
    fn grows(&mut self) {
        self.tufts = (0..GRASS_TUFTS)
            .filter_map(|n| {
                let c = |k: u32| chance(n, k, 57);
                let a = TAU * c(1);
                let r = (hill::EDGE - 1.0) * sqrt(c(2));
                let at = [r * sin(a), r * cos(a)];
                let off = from_path(at);
                (off > PATH + 0.3 && c(3) > 0.02 * off).then(|| Instance {
                    matrix: place_sized(on(at, -0.02), TAU * c(4), 0.8 + 0.9 * c(5)),
                    tint: [0.9 + 0.3 * c(6), 0.95 + 0.15 * c(7), 0.85],
                })
            })
            .collect();
    }

    /// Which of them stand between the eye and `what`.
    pub(crate) fn veils(&self, veil: &mut Veil, dt: f32, eye: V3, what: V3) {
        let things: Vec<(M34, &Shape)> = self
            .things
            .iter()
            .map(|t| (t.at, &self.kinds[t.kind].1))
            .collect();
        veil.step(dt, eye, what, &things);
    }

    pub(crate) fn meshes(&self, f: &mut Frame, veil: &Veil) -> Result<(), VyError> {
        if let Some(id) = self.sky {
            let mut sky = Mesh::new(place([0.0; 3], 0.0));
            (sky.unlit, sky.casts, sky.receives) = (true, false, false);
            f.mesh(id, &sky)?;
        }
        for id in &self.ground {
            let mut mesh = Mesh::new(place([0.0; 3], 0.0));
            mesh.casts = false;
            f.mesh(*id, &mesh)?;
        }
        for (k, t) in self.things.iter().enumerate() {
            if veil.left(k) >= 1.0 {
                let mut mesh = Mesh::new(t.at);
                mesh.tint = t.tint;
                f.mesh(self.kinds[t.kind].0, &mesh)?;
            }
        }
        if let Some(id) = self.bowl {
            f.mesh(id, &Mesh::new(place(on(hill::TOP, 0.0), 0.0)))?;
        }
        Ok(())
    }

    /// The wood over the ledge and the grass, each in one go: after the
    /// frame's look.
    pub(crate) fn many(&self, f: &mut Frame, eye: V3) -> Result<(), VyError> {
        let tree = self.kinds.first().map(|k| k.0);
        // Grass far off is a few points: not worth its price.
        let near = |i: &&Instance| {
            let (x, z) = (i.matrix[3] - eye[0], i.matrix[11] - eye[2]);
            x * x + z * z < SEEN * SEEN
        };
        let tufts: Vec<Instance> = self.tufts.iter().filter(near).copied().collect();
        for (id, instances, lined) in [
            (tree, &self.wood, true),
            // A line round each blade would be a scribble.
            (self.grass, &tufts, false),
        ] {
            if let Some(id) = id.filter(|_| !instances.is_empty()) {
                let many = Many {
                    image: None,
                    gloss: 0.0,
                    unlit: false,
                    casts: false,
                    receives: !lined,
                    lined,
                    instances,
                };
                f.many(id, &many)?;
            }
        }
        Ok(())
    }

    /// Those that stand in the way, seen through.
    pub(crate) fn glass(&self, f: &mut Frame, veil: &Veil) -> Result<(), VyError> {
        for (k, t) in self.things.iter().enumerate() {
            let left = veil.left(k);
            if left < 1.0 {
                let mut glass = Glass::new(t.at, left);
                (glass.unlit, glass.receives) = (false, true);
                glass.tint = t.tint;
                f.glass(self.kinds[t.kind].0, &glass)?;
            }
        }
        Ok(())
    }

    /// Light laid on the ground: a fan before a guard that is about to strike,
    /// and a ring round the beacon. `much` of it, 0 to 1.
    pub(crate) fn mark(
        &self,
        f: &mut Frame,
        fan: bool,
        (at, yaw, wide): ([f32; 2], f32, f32),
        (tint, much): (V3, f32),
    ) -> Result<(), VyError> {
        let id = if fan { self.fan } else { self.ring };
        let Some(id) = id.filter(|_| much > 0.0) else {
            return Ok(());
        };
        // It lies along the slope.
        let (y, e) = (height(at), 0.8);
        let sx = (height([at[0] + e, at[1]]) - y) / e;
        let sz = (height([at[0], at[1] + e]) - y) / e;
        let mut m = place_sized([at[0], y + 0.07, at[1]], yaw, wide);
        for k in 0..3 {
            m[4 + k] += sx * m[k] + sz * m[8 + k];
        }
        let mut glass = Glass::new(m, much.min(1.0));
        glass.tint = tint;
        f.glass(id, &glass)
    }
}
