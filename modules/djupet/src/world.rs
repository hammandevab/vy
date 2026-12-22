//! The hall and the deck: a ship's deck sunk in a hall of arches under the
//! sea, with the light broken by the waves far above.

use alloc::vec::Vec;
use vy_sdk::m3::{self, Glass, Instance, Light, Many, Mesh, Model, ModelId, Spark, Sparks};
use vy_sdk::prelude::*;

use crate::geo::*;
use crate::ting::{self, Ting, LANTERNS};
use crate::{BAND, GNISTA, HALL, PLANKOR, STEN, TANG, TRA, VANT};

/// Towards the sun, through the hall's broken roof: high, a little ahead
/// and to the right.
pub(crate) const SUN: V3 = [0.35, 1.0, 0.42];

/// What the world draws, built once.
pub(crate) struct World {
    meshes: Vec<(ModelId, Mesh)>,
    hall: Option<ModelId>,
    /// A square, for the shafts of light.
    pub(crate) square: Option<ModelId>,
    /// The same, its light fading out towards both its ends.
    shaft: Option<ModelId>,
    pub(crate) ball: Option<ModelId>,
    /// A ring of radius 1 and a disc, on the floor: what the crab warns
    /// with.
    pub(crate) ring: Option<ModelId>,
    pub(crate) disc: Option<ModelId>,
    /// A fan before the crab, for its sweep, a quarter turn and more.
    pub(crate) fan: Option<ModelId>,
    /// A wall round a ring of radius 1, a metre high: the wave.
    pub(crate) wall: Option<ModelId>,
    kelp: Option<ModelId>,
    kelps: Vec<Instance>,
    things: Vec<Ting>,
    many: Vec<(ModelId, Mesh, Vec<Instance>)>,
    settled: bool,
}

fn upload(m: &Model) -> Result<ModelId, VyError> {
    m3::upload(&m.to_bytes())
}

/// A mesh that takes shadows and casts none.
fn ground(image: Option<ResourceId>) -> Mesh {
    let mut m = Mesh::new(IDENTITY);
    m.image = image;
    m.gloss = 0.0;
    m.casts = false;
    m
}

fn solid(image: Option<ResourceId>) -> Mesh {
    let mut m = Mesh::new(IDENTITY);
    m.image = image;
    m.gloss = 0.0;
    m
}

/// A flat ring from `r0` to 1, `from` to `to` round it (0 at +z, towards
/// +x), facing up.
fn band_round(r0: f32, from: f32, to: f32, n: u16) -> Model {
    let mut m = Model::new();
    for i in 0..=n {
        let a = from + (to - from) * i as f32 / n as f32;
        for r in [r0, 1.0] {
            m.vertex(
                [r * sin(a), 0.0, r * cos(a)],
                [0.0, 1.0, 0.0],
                [0.5, 0.5],
                [255; 3],
            );
        }
    }
    for i in 0..n {
        let a = 2 * i;
        m.triangle(a, a + 1, a + 3);
        m.triangle(a, a + 3, a + 2);
    }
    m
}

impl World {
    pub(crate) fn new() -> Self {
        World {
            meshes: Vec::new(),
            hall: None,
            square: None,
            shaft: None,
            ball: None,
            ring: None,
            disc: None,
            fan: None,
            wall: None,
            kelp: None,
            kelps: Vec::new(),
            things: Vec::new(),
            many: Vec::new(),
            settled: false,
        }
    }

    /// Builds part `k`, a frame's work at most (SPEC-5.3.3); true when the
    /// world is built.
    pub(crate) fn step(&mut self, k: u32) -> Result<bool, VyError> {
        match k {
            0 => self.deck()?,
            1 => self.sea_floor()?,
            2 => self.wreck()?,
            3 => self.shapes()?,
            4 => self.hall()?,
            _ => self.things = ting::all()?,
        }
        Ok(!self.things.is_empty())
    }

    pub(crate) fn upload_step(&mut self) -> Result<bool, VyError> {
        for t in &mut self.things {
            if !t.ready() {
                t.upload_next()?;
                return Ok(true);
            }
        }
        if !self.settled {
            for t in &self.things {
                self.many.extend(t.many());
            }
            self.settled = true;
        }
        Ok(false)
    }

    /// The deck: plank by plank, each ending where it broke, a few lifted
    /// or gone at the edge, on beams.
    fn deck(&mut self) -> Result<(), VyError> {
        let mut m = Model::new();
        let wide = 0.78f32;
        for i in 0..27u32 {
            let x = (i as f32 - 13.0) * wide;
            let half = 10.4f32 * 10.4 - x * x;
            if half <= 1.0 {
                continue;
            }
            let half = sqrt(half);
            let (z0, z1) = (
                -half + 1.6 * chance(i, 1, 9) - 0.6,
                half - 1.6 * chance(i, 2, 9) + 0.6,
            );
            // In two or three lengths, each its own shade.
            let cut = z0 + (z1 - z0) * (0.3 + 0.4 * chance(i, 3, 9));
            for (j, (a, b)) in [(z0, cut), (cut, z1)].into_iter().enumerate() {
                let g = 150.0 + 60.0 * chance(i, j as u32, 11);
                // Grey-green of the sea, not the wood's own yellow.
                let rgb = [(g * 0.6) as u8, (g * 0.86) as u8, (g * 1.02) as u8];
                cuboid(
                    &mut m,
                    [x - 0.5 * wide, -0.14, a],
                    [x + 0.5 * wide, 0.0, b],
                    rgb,
                    0.5,
                );
            }
        }
        let id = upload(&m)?;
        let mut deck = ground(Some(PLANKOR));
        deck.tint = [0.74, 0.92, 1.4];
        self.meshes.push((id, deck));
        // The beams under it, seen at its broken edge.
        let mut beams = Model::new();
        for i in 0..7 {
            let z = -9.0 + 3.0 * i as f32;
            let half = sqrt((10.2f32 * 10.2 - z * z).max(0.0));
            cuboid(
                &mut beams,
                [-half, -0.5, z - 0.18],
                [half, -0.16, z + 0.18],
                [120, 124, 112],
                1.0,
            );
        }
        let id = upload(&beams)?;
        self.meshes.push((id, ground(Some(TRA))));
        Ok(())
    }

    /// The hall's floor far under the deck: old slabs, sunk and uneven.
    fn sea_floor(&mut self) -> Result<(), VyError> {
        let mut m = Model::new();
        grid(&mut m, 30, 30, |u, v| {
            let (x, z) = (-48.0 + 96.0 * u, -48.0 + 96.0 * v);
            let (i, j) = ((30.0 * u) as u32, (30.0 * v) as u32);
            let y = -2.6 + 0.9 * (chance(i, j, 21) - 0.5);
            let g = 0.75 + 0.35 * chance(i, j, 22);
            let rgb = [(110.0 * g) as u8, (150.0 * g) as u8, (140.0 * g) as u8];
            ([x, y, z], [0.0, 1.0, 0.0], [x * 0.22, z * 0.22], rgb)
        });
        let id = upload(&m)?;
        self.meshes.push((id, ground(Some(STEN))));
        Ok(())
    }

    /// What is left of the ship: the stump of the mast, a fallen one over
    /// the edge, a piece of the rail and the shrouds' net.
    fn wreck(&mut self) -> Result<(), VyError> {
        let mut wood = Model::new();
        lathe(
            &mut wood,
            [-6.9, 0.0, 11.4],
            &[
                (-2.7, 0.46, [130, 124, 106]),
                (5.6, 0.36, [150, 140, 118]),
                (6.3, 0.2, [120, 112, 96]),
                (6.9, 0.05, [110, 100, 86]),
            ],
            12,
            0.25,
        );
        // Posts of the rail that still stand.
        for (i, a) in [0.62f32, 0.92, 1.25, 2.2, 2.45, 4.05, 4.4, 5.3, 5.62]
            .into_iter()
            .enumerate()
        {
            let r = 9.5;
            let h = 0.55 + 0.45 * chance(i as u32, 5, 31);
            let (x, z) = (r * sin(a), r * cos(a));
            cuboid(
                &mut wood,
                [x - 0.1, -0.1, z - 0.1],
                [x + 0.1, h, z + 0.1],
                [150, 142, 120],
                1.0,
            );
        }
        let id = upload(&wood)?;
        self.meshes.push((id, solid(Some(TRA))));
        // The fallen mast, from the floor of the hall over the deck's edge.
        let mut spar = Model::new();
        lathe(
            &mut spar,
            [0.0; 3],
            &[
                (0.0, 0.3, [140, 130, 110]),
                (11.0, 0.22, [150, 140, 118]),
                (13.0, 0.12, [130, 120, 100]),
            ],
            12,
            0.25,
        );
        let id = upload(&spar)?;
        let (a, b) = ([12.5f32, -2.4, 6.0], [7.2f32, 5.2, 14.5]);
        let d = unit(sub(b, a));
        let x = unit(cross(d, [0.0, 0.0, 1.0]));
        let mut fallen = solid(Some(TRA));
        fallen.matrix = columns(x, d, cross(x, d), a);
        self.meshes.push((id, fallen));
        // The net from the stump to the deck.
        let mut net = Model::new();
        let (top, left, right) = (
            [-6.9f32, 5.4, 11.4],
            [-8.6f32, 0.0, 5.4],
            [-6.4f32, 0.0, 8.0],
        );
        grid(&mut net, 6, 10, |u, v| {
            let foot = lerp(left, right, u);
            let head = add(top, [0.25 * (u - 0.5), 0.0, 0.25 * (u - 0.5)]);
            let mut p = lerp(foot, head, v);
            p[1] -= 0.5 * sin(PI * v);
            (p, unit([0.6, 0.2, -0.75]), [3.2 * u, 9.0 * v], [150; 3])
        });
        let id = upload(&net)?;
        self.meshes.push((id, solid(Some(VANT))));
        // The kelp: a blade a metre high, in twelve pieces, wavy.
        let mut blade = Model::new();
        grid(&mut blade, 1, 12, |u, v| {
            let w = 0.11 * (1.0 - v * v) + 0.02;
            let side = 0.05 * sin(9.0 * v) * v;
            let x = side + (u - 0.5) * 2.0 * w;
            let z = 0.03 * cos(12.0 * v) * v;
            ([x, v, z], unit([0.0, 0.35, -1.0]), [u, 1.0 - v], [255; 3])
        });
        self.kelp = Some(upload(&blade)?);
        for i in 0..150u32 {
            // In stands outside the deck, thin where the eye looks out.
            let stand = i / 6;
            let a = TAU * chance(stand, 7, 41) + 0.09 * (chance(i, 8, 41) - 0.5);
            let r = 13.0 + 7.0 * chance(stand, 9, 41) + 1.2 * chance(i, 10, 41);
            let h = 2.6 + 6.4 * chance(i, 11, 41);
            let turn = TAU * chance(i, 12, 41);
            let k = 1.3 + 1.6 * chance(i, 13, 41);
            let (s, c) = (sin(turn), cos(turn));
            let g = 0.7 + 0.5 * chance(i, 14, 41);
            self.kelps.push(Instance {
                matrix: columns(
                    [k * c, 0.0, -k * s],
                    [0.0, h, 0.0],
                    [k * s, 0.0, k * c],
                    [r * sin(a), -2.6, r * cos(a)],
                ),
                tint: [g, g, 0.9 * g],
            });
        }
        Ok(())
    }

    fn shapes(&mut self) -> Result<(), VyError> {
        let mut m = Model::new();
        square(&mut m, [255; 3]);
        self.square = Some(upload(&m)?);
        let mut m = Model::new();
        grid(&mut m, 8, 1, |u, v| {
            let k = sin(PI * u);
            let g = (255.0 * k * sqrt(k.max(0.0))) as u8;
            ([u - 0.5, v - 0.5, 0.0], [0.0, 0.0, 1.0], [u, v], [g; 3])
        });
        self.shaft = Some(upload(&m)?);
        let mut m = Model::new();
        ball(&mut m, 10, 16, [255; 3]);
        self.ball = Some(upload(&m)?);
        self.ring = Some(upload(&band_round(0.94, 0.0, TAU, 72))?);
        self.disc = Some(upload(&band_round(0.0, 0.0, TAU, 48))?);
        self.fan = Some(upload(&band_round(0.3, -1.25, 1.25, 40))?);
        let mut m = Model::new();
        grid(&mut m, 72, 5, |u, v| {
            let a = TAU * u;
            let out = 1.0 + 0.05 * v * v;
            // Thick at its foot, its crest thin and lighter.
            let g = (90.0 + 165.0 * (1.0 - v)) as u8;
            (
                [out * sin(a), v, out * cos(a)],
                [sin(a), 0.0, cos(a)],
                [0.5, 0.5],
                [g, g, g],
            )
        });
        self.wall = Some(upload(&m)?);
        Ok(())
    }

    /// The hall painted round it all, the picture once to the right and
    /// once back, so that its edges meet.
    fn hall(&mut self) -> Result<(), VyError> {
        let mut m = Model::new();
        grid(&mut m, 48, 14, |u, v| {
            let el = -0.42 + 1.95 * v;
            let az = TAU * u;
            let d = [cos(el) * sin(az), sin(el), cos(el) * cos(az)];
            let side = 2.0 * u;
            let across = if side > 1.0 { 2.0 - side } else { side };
            let row = 1.0 - ((el + 0.42) / 1.75).clamp(0.0, 1.0);
            (
                scale(d, 300.0),
                scale(d, -1.0),
                [0.02 + 0.96 * across, 0.01 + 0.98 * row],
                [255; 3],
            )
        });
        self.hall = Some(upload(&m)?);
        Ok(())
    }

    pub(crate) fn meshes(&self, f: &mut Frame, eye: V3) -> Result<(), VyError> {
        if let Some(id) = self.hall {
            let mut m = Mesh::new(columns(
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                eye,
            ));
            m.unlit = true;
            m.casts = false;
            m.receives = false;
            m.image = Some(HALL);
            m.tint = [0.8, 0.95, 1.0];
            f.mesh(id, &m)?;
        }
        for (id, m) in &self.meshes {
            f.mesh(*id, m)?;
        }
        Ok(())
    }

    /// The things and the kelp, each part once with all its places
    /// (SPEC-L.16).
    pub(crate) fn many(&self, f: &mut Frame) -> Result<(), VyError> {
        for (id, m, instances) in &self.many {
            f.many(
                *id,
                &Many {
                    image: m.image,
                    gloss: m.gloss,
                    unlit: m.unlit,
                    casts: m.casts,
                    receives: m.receives,
                    instances,
                },
            )?;
        }
        if let Some(id) = self.kelp {
            f.many(
                id,
                &Many {
                    image: Some(TANG),
                    gloss: 0.0,
                    unlit: false,
                    casts: false,
                    receives: true,
                    instances: &self.kelps,
                },
            )?;
        }
        Ok(())
    }

    /// The lanterns' light, that still burns.
    pub(crate) fn lights(&self, t: f32) -> Vec<Light> {
        LANTERNS
            .iter()
            .enumerate()
            .map(|(i, &at)| Light {
                at: add(at, [0.0, 0.32, 0.0]),
                color: scale([5.0, 3.0, 1.1], 1.0 + 0.08 * sin(7.0 * t + 2.0 * i as f32)),
                reach: 5.5,
            })
            .collect()
    }

    /// The light's shafts from the broken roof, the bubbles and what
    /// drifts in the water, at time `t`.
    pub(crate) fn glass(&self, f: &mut Frame, t: f32, eye: V3, right: V3) -> Result<(), VyError> {
        // The shafts lean as the sun does and stand turned to the eye.
        let along = unit(SUN);
        if let Some(id) = self.shaft {
            for i in 0..9u32 {
                let a = TAU * chance(i, 1, 51);
                let r = 2.0 + 11.0 * chance(i, 2, 51);
                let foot = [r * sin(a), -1.0, r * cos(a) + 3.0];
                let long = 26.0;
                let wide = 0.9 + 2.2 * chance(i, 3, 51);
                let mid = add(foot, scale(along, 0.5 * long));
                if length(sub(foot, eye)) < 5.0 {
                    continue;
                }
                let breath = 0.5 + 0.5 * sin(0.35 * t + 5.0 * chance(i, 4, 51));
                let m = columns(
                    scale(along, long),
                    scale(right, wide),
                    scale(cross(along, right), 1.0),
                    mid,
                );
                let mut g = Glass::new(m, 0.05 + 0.1 * breath);
                g.additive = true;
                g.image = Some(BAND);
                g.tint = [0.5, 0.95, 0.95];
                f.glass(id, &g)?;
            }
        }
        // Bubbles in strings from the hall's floor and the deck's cracks.
        let mut bubbles = Vec::new();
        for i in 0..84u32 {
            let string = i / 7;
            let a = TAU * chance(string, 1, 61);
            let r = 3.0 + 10.0 * chance(string, 2, 61);
            let speed = 0.7 + 0.5 * chance(string, 3, 61);
            let way = 9.0;
            let up = (t * speed + way * chance(i, 4, 61)) % way;
            let sway = 0.12 * sin(3.0 * up + i as f32);
            bubbles.push(Spark {
                at: [
                    r * sin(a) + sway,
                    up - 0.4,
                    r * cos(a) + 0.1 * cos(2.3 * up + i as f32),
                ],
                size: 0.05 + 0.08 * chance(i, 5, 61),
                rgba: [220, 255, 255, (190.0 * (1.0 - up / way)) as u8],
                cell: 0,
                turn: 0,
            });
        }
        // Motes that drift in the light.
        for i in 0..90u32 {
            let p = [
                16.0 * (chance(i, 1, 71) - 0.5) + 0.5 * sin(0.2 * t + i as f32),
                0.3 + 5.0 * ((chance(i, 2, 71) + 0.012 * t) % 1.0),
                18.0 * (chance(i, 3, 71) - 0.4) + 0.5 * cos(0.17 * t + 2.0 * i as f32),
            ];
            bubbles.push(Spark {
                at: p,
                size: 0.03 + 0.03 * chance(i, 4, 71),
                rgba: [200, 255, 240, 120],
                cell: 0,
                turn: 0,
            });
        }
        f.sparks(
            &Sparks {
                image: Some(GNISTA),
                tint: [0.9, 1.3, 1.3],
                cells: 2,
                additive: true,
            },
            &bubbles,
        )?;
        let halos: Vec<Spark> = LANTERNS
            .iter()
            .map(|&at| Spark {
                at: add(at, [0.0, 0.3, 0.0]),
                size: 1.3,
                rgba: [255, 255, 255, 170],
                cell: 0,
                turn: 0,
            })
            .collect();
        f.sparks(
            &Sparks {
                image: Some(GNISTA),
                tint: [3.0, 1.7, 0.55],
                cells: 2,
                additive: true,
            },
            &halos,
        )
    }
}
