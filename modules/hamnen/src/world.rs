//! The quay at sunset: cobbles down to the sea, painted houses on both
//! sides with market stalls before them, boats at the quay, a lighthouse
//! and an airship against the sun, and flags across it all. The eye always
//! looks out over the sea, so what is behind it is not built.

use alloc::vec::Vec;
use vy_sdk::figure::Things;
use vy_sdk::m3::{self, Glass, Instance, Light, Many, Mesh, Model, ModelId, Spark, Sparks, Water};
use vy_sdk::math::{atan2, cos, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::shapes::{ball, cuboid, grid, lathe, ring};
use vy_sdk::space::{
    add, chance, columns, length, lerp, place, place_sized, scale, sub, unit, IDENTITY, M34, PI,
    TAU, V3,
};

use crate::{
    BAT_BILD, FASAD_KORSVIRKE, FASAD_TRA, FYR_BILD, GNISTA, HIMMEL, KAJ, LADA_BILD, LUFTSKEPP_BILD,
    LYKTA_BILD, REP_BILD, STAND_BILD, STEN, TRA, TUNNA_BILD,
};

static TUNNA: &[u8] = include_bytes!("../../dacket/res/tunna.vyt");
static LADA: &[u8] = include_bytes!("../../dacket/res/lada.vyt");
static LYKTA: &[u8] = include_bytes!("../../dacket/res/lykta.vyt");
static REP: &[u8] = include_bytes!("../../dacket/res/rep.vyt");
static BAT: &[u8] = include_bytes!("../../dacket/res/bat.vyt");
static FYR: &[u8] = include_bytes!("../../dacket/res/fyr.vyt");
static STAND: &[u8] = include_bytes!("../res/stand.vyt");
static LUFTSKEPP: &[u8] = include_bytes!("../res/luftskepp.vyt");

/// Towards the sun: low over the sea, a little to the right.
pub(crate) const SUN: V3 = [0.28, 0.24, 1.0];
/// The sea under the quay's edge, which is at z = `EDGE`.
pub(crate) const SEA_LEVEL: f32 = -1.5;
const EDGE: f32 = 13.6;
/// The houses' fronts stand this far to each side.
const STREET: f32 = 15.2;

/// The lamp posts: where, and which way their arm points.
const POSTS: [(f32, f32, f32); 5] = [
    (-11.6, 12.4, 0.8),
    (11.6, 12.4, -2.4),
    (-11.8, 3.2, 0.0),
    (11.8, 1.0, PI),
    (-11.8, -5.6, 0.0),
];
const ARM: V3 = [0.5, 2.32, 0.0];

pub(crate) struct World {
    meshes: Vec<(ModelId, Mesh)>,
    sky: Option<ModelId>,
    sea: Option<ModelId>,
    pub(crate) ball: Option<ModelId>,
    pub(crate) ring: Option<ModelId>,
    /// A fan of radius 1 as wide as a shadow's blow.
    pub(crate) fan: Option<ModelId>,
    things: Vec<Things<'static>>,
    airship: Option<Things<'static>>,
    /// A flag, and where each hangs: its two corners on the rope and its
    /// colour.
    flag: Option<ModelId>,
    hung: Vec<(V3, V3, V3)>,
}

fn upload(m: &Model) -> Result<ModelId, VyError> {
    m3::upload(&m.to_bytes())
}

fn solid(image: Option<ResourceId>) -> Mesh {
    let mut m = Mesh::new(IDENTITY);
    m.image = image;
    m.gloss = 0.0;
    m
}

fn ground(image: Option<ResourceId>) -> Mesh {
    let mut m = solid(image);
    m.casts = false;
    m
}

/// A house's walls towards the street and the sea, from `lo` to `hi`, its
/// painted front once from the ground to the eaves and as many times across
/// as keeps it near `aspect`.
fn house(m: &mut Model, lo: V3, hi: V3, aspect: f32, rgb: [u8; 3]) {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let walls: [(V3, [V3; 2]); 4] = [
        ([1.0, 0.0, 0.0], [[x1, 0.0, z1], [x1, 0.0, z0]]),
        ([-1.0, 0.0, 0.0], [[x0, 0.0, z0], [x0, 0.0, z1]]),
        ([0.0, 0.0, 1.0], [[x0, 0.0, z1], [x1, 0.0, z1]]),
        ([0.0, 0.0, -1.0], [[x1, 0.0, z0], [x0, 0.0, z0]]),
    ];
    for (n, [a, b]) in walls {
        let wide = length(sub(b, a));
        let across = vy_sdk::math::round(wide / ((y1 - y0) * aspect)).max(1.0);
        let v = [
            (a, y0, 0.0, 1.0),
            (a, y1, 0.0, 0.0),
            (b, y1, across, 0.0),
            (b, y0, across, 1.0),
        ]
        .map(|(p, y, u, v)| m.vertex([p[0], y, p[2]], n, [u, v], rgb).unwrap_or(0));
        m.triangle(v[0], v[1], v[2]);
        m.triangle(v[0], v[2], v[3]);
    }
}

fn kind(
    bytes: &'static [u8],
    image: ResourceId,
    at: impl IntoIterator<Item = M34>,
) -> Result<Things<'static>, VyError> {
    Things::new(
        bytes,
        image,
        at.into_iter().map(|m| (m, [1.0; 3])).collect(),
    )
}

impl World {
    pub(crate) fn new() -> Self {
        World {
            meshes: Vec::new(),
            sky: None,
            sea: None,
            ball: None,
            ring: None,
            fan: None,
            things: Vec::new(),
            airship: None,
            flag: None,
            hung: Vec::new(),
        }
    }

    /// Builds part `k`, a frame's work at most (SPEC-5.3.3); true when the
    /// world is built.
    pub(crate) fn step(&mut self, k: u32) -> Result<bool, VyError> {
        match k {
            0 => self.quay()?,
            1 => self.houses()?,
            2 => self.sea()?,
            3 => self.sky()?,
            4 => self.flags()?,
            5 => self.small_things()?,
            _ => self.large_things()?,
        }
        Ok(k >= 6)
    }

    pub(crate) fn upload_step(&mut self) -> Result<bool, VyError> {
        for t in self.things.iter_mut().chain(&mut self.airship) {
            if !t.ready() {
                t.upload_next()?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn quay(&mut self) -> Result<(), VyError> {
        // The cobbles, in cells whose shade differs a little, so that the
        // picture does not show where it repeats.
        let mut m = Model::new();
        grid(&mut m, 34, 30, |u, v| {
            let (x, z) = (-34.0 + 68.0 * u, -26.0 + (EDGE + 26.0) * v);
            let (i, j) = ((34.0 * u) as u32, (30.0 * v) as u32);
            let g = 172.0 + 62.0 * chance(i, j, 41);
            let rgb = [g as u8, (0.95 * g) as u8, (0.88 * g) as u8];
            ([x, 0.0, z], [0.0, 1.0, 0.0], [0.24 * x, 0.24 * z], rgb)
        });
        let id = upload(&m)?;
        self.meshes.push((id, ground(Some(KAJ))));
        // Its edge of large stones, a step up, and the wall down to the sea.
        let mut m = Model::new();
        for i in 0..23u32 {
            let x = -34.5 + 3.0 * i as f32;
            let g = 150 + (70.0 * chance(i, 2, 43)) as u8;
            cuboid(
                &mut m,
                [x + 0.02, -0.2, EDGE - 0.9],
                [x + 2.98, 0.16 + 0.05 * chance(i, 3, 43), EDGE + 0.12],
                [g, g - 6, g - 16],
                0.4,
            );
        }
        cuboid(
            &mut m,
            [-34.5, -4.0, EDGE - 0.6],
            [34.5, -0.2, EDGE],
            [128, 120, 112],
            0.3,
        );
        // Two jetties out into the water.
        let id = upload(&m)?;
        self.meshes.push((id, solid(Some(STEN))));
        let mut m = Model::new();
        for x in [-6.6f32, 5.2] {
            for i in 0..16u32 {
                let z = EDGE + 0.1 + 0.62 * i as f32;
                let g = 150 + (60.0 * chance(i, x.abs() as u32, 45)) as u8;
                cuboid(
                    &mut m,
                    [x - 1.0 - 0.1 * chance(i, 4, 45), -0.28, z],
                    [x + 1.0 + 0.1 * chance(i, 5, 45), -0.16, z + 0.56],
                    [g, g - 14, g - 34],
                    0.6,
                );
            }
            for z in [EDGE + 2.6, EDGE + 6.0, EDGE + 9.6] {
                for side in [-1.05f32, 1.05] {
                    lathe(
                        &mut m,
                        [x + side, 0.0, z],
                        &[
                            (-4.0, 0.14, [96, 76, 58]),
                            (0.55, 0.14, [130, 104, 78]),
                            (0.62, 0.05, [140, 116, 90]),
                        ],
                        8,
                        0.5,
                    );
                }
            }
        }
        // Bollards along the edge, and the lamp posts.
        for i in 0..7 {
            let x = -9.6 + 3.2 * i as f32;
            lathe(
                &mut m,
                [x, 0.0, EDGE - 0.45],
                &[
                    (0.0, 0.2, [66, 58, 56]),
                    (0.5, 0.16, [74, 66, 62]),
                    (0.56, 0.24, [84, 74, 70]),
                    (0.7, 0.2, [92, 82, 76]),
                    (0.74, 0.02, [92, 82, 76]),
                ],
                10,
                0.5,
            );
        }
        for (x, z, a) in POSTS {
            lathe(
                &mut m,
                [x, 0.0, z],
                &[
                    (0.0, 0.16, [74, 54, 42]),
                    (0.3, 0.09, [84, 62, 48]),
                    (2.6, 0.06, [84, 62, 48]),
                    (2.68, 0.02, [84, 62, 48]),
                ],
                8,
                1.0,
            );
            let (s, c) = (sin(a), cos(a));
            let tip = [x + 0.55 * c, 2.52, z - 0.55 * s];
            let foot = [x, 2.52, z];
            let (lo, hi) = (
                core::array::from_fn(|k| foot[k].min(tip[k]) - 0.03),
                core::array::from_fn(|k| foot[k].max(tip[k]) + 0.03),
            );
            cuboid(&mut m, lo, hi, [84, 62, 48], 1.0);
        }
        let id = upload(&m)?;
        self.meshes.push((id, solid(Some(TRA))));
        Ok(())
    }

    /// Two rows of houses along the quay and a second row behind each,
    /// timber-framed and tall narrow ones by turns, with gable roofs.
    fn houses(&mut self) -> Result<(), VyError> {
        let (mut framed, mut wooden, mut roofs) = (Model::new(), Model::new(), Model::new());
        for side in [-1.0f32, 1.0] {
            for row in 0..2u32 {
                for i in 0..7u32 {
                    let j = i + 10 * row + if side > 0.0 { 40 } else { 0 };
                    let z = -14.0 + 6.6 * i as f32 + 1.0 * chance(j, 1, 3);
                    // The last ones step back round the harbour.
                    let out = STREET
                        + 10.0 * row as f32
                        + 1.2 * chance(j, 4, 3)
                        + 2.6 * (i as f32 - 4.0).max(0.0);
                    let wide = 5.4 + 1.0 * chance(j, 2, 3);
                    let tall = (j + row) % 2 == 1;
                    let h = if tall { 9.0 } else { 6.0 } + 2.2 * chance(j, 3, 3) + 2.5 * row as f32;
                    let shade = [255, 240 + (j * 7 % 15) as u8, 226 + (j * 11 % 28) as u8];
                    let (x0, x1) = if side < 0.0 {
                        (-out - 7.0, -out)
                    } else {
                        (out, out + 7.0)
                    };
                    let (m, aspect) = if tall {
                        (&mut wooden, 0.32)
                    } else {
                        (&mut framed, 0.96)
                    };
                    house(m, [x0, 0.0, z], [x1, h, z + wide], aspect, shade);
                    let (y0, y1) = (h - 0.05, h + 2.6 + 0.6 * chance(j, 5, 3));
                    let mid = 0.5 * (x0 + x1);
                    let rgb = [156, 70 + (j * 13 % 34) as u8, 52];
                    let slope = unit([y1 - y0, 0.5 * (x1 - x0), 0.0]);
                    for (a, b, n) in [
                        (
                            [x0 - 0.5, y0 - 0.25, z - 0.4],
                            [mid, y1, z - 0.4],
                            [-slope[0], slope[1], 0.0],
                        ),
                        (
                            [mid, y1, z - 0.4],
                            [x1 + 0.5, y0 - 0.25, z - 0.4],
                            [slope[0], slope[1], 0.0],
                        ),
                    ] {
                        let along = [0.0, 0.0, wide + 0.8];
                        let v = [a, b, add(b, along), add(a, along)]
                            .map(|p| roofs.vertex(p, n, [0.0; 2], rgb).unwrap_or(0));
                        roofs.triangle(v[0], v[1], v[2]);
                        roofs.triangle(v[0], v[2], v[3]);
                    }
                    // The gable towards the sea and the one towards the eye.
                    for (zz, nz) in [(z, -1.0f32), (z + wide, 1.0)] {
                        let v = [[x0, y0, zz], [x1, y0, zz], [mid, y1 - 0.1, zz]].map(|p| {
                            roofs
                                .vertex(p, [0.0, 0.0, nz], [0.0; 2], [206, 184, 156])
                                .unwrap_or(0)
                        });
                        roofs.triangle(v[0], v[1], v[2]);
                    }
                    let c = [mid + 1.4 * side, 0.0, z + 0.3 * wide];
                    cuboid(
                        &mut roofs,
                        [c[0] - 0.35, y0 + 0.6, c[2] - 0.35],
                        [c[0] + 0.35, y1 + 0.7, c[2] + 0.35],
                        [150, 96, 78],
                        1.0,
                    );
                }
            }
        }
        for (model, image) in [
            (&framed, Some(FASAD_KORSVIRKE)),
            (&wooden, Some(FASAD_TRA)),
            (&roofs, None),
        ] {
            let id = upload(model)?;
            self.meshes.push((id, solid(image)));
        }
        Ok(())
    }

    fn sea(&mut self) -> Result<(), VyError> {
        let mut m = Model::new();
        grid(&mut m, 40, 40, |u, v| {
            let c = 2.0 * u - 1.0;
            let x = 380.0 * c * c.abs();
            let z = EDGE - 0.4 + 420.0 * v * v;
            ([x, SEA_LEVEL, z], [0.0, 1.0, 0.0], [u, v], [40, 76, 90])
        });
        self.sea = Some(upload(&m)?);
        Ok(())
    }

    fn sky(&mut self) -> Result<(), VyError> {
        let mut m = Model::new();
        let sun = atan2(SUN[0], SUN[2]);
        grid(&mut m, 48, 20, |u, v| {
            let el = -0.08 + 1.65 * v;
            let az = sun - PI + TAU * u;
            let d = [cos(el) * sin(az), sin(el), cos(el) * cos(az)];
            let up = ((el + 0.08) / 1.65).clamp(0.0, 1.0);
            (
                scale(d, 500.0),
                scale(d, -1.0),
                [u, 1.0 - sqrt(up)],
                [255; 3],
            )
        });
        self.sky = Some(upload(&m)?);
        let mut m = Model::new();
        ball(&mut m, 8, 14, [255; 3]);
        self.ball = Some(upload(&m)?);
        let mut m = Model::new();
        ring(&mut m, 0.93, 0.0, TAU, 72, [255; 3]);
        self.ring = Some(upload(&m)?);
        let mut m = Model::new();
        let half = crate::sim::HALF + 0.15;
        ring(&mut m, 0.18, -half, half, 16, [255; 3]);
        self.fan = Some(upload(&m)?);
        Ok(())
    }

    /// Ropes with flags from house to house over the quay.
    fn flags(&mut self) -> Result<(), VyError> {
        let mut m = Model::new();
        // Tints are light, not the bytes of a colour (SPEC-H.3).
        let colours: [V3; 5] = [
            [0.68, 0.04, 0.03],
            [0.87, 0.55, 0.09],
            [0.85, 0.77, 0.63],
            [0.05, 0.18, 0.35],
            [0.12, 0.29, 0.1],
        ];
        for (i, (a, b)) in [
            ([-15.2f32, 6.6, 2.0], [15.2f32, 7.2, 6.0]),
            ([-15.2, 7.4, 9.0], [15.4, 6.8, 11.5]),
            ([-15.2, 6.4, 13.4], [15.6, 7.4, 3.5]),
        ]
        .into_iter()
        .enumerate()
        {
            let at = |u: f32| {
                let mut p = lerp(a, b, u);
                p[1] -= 2.1 * 4.0 * u * (1.0 - u);
                p
            };
            for k in 0..34u32 {
                let (u0, u1) = (k as f32 / 34.0, (k + 1) as f32 / 34.0);
                let (p, q) = (at(u0), at(u1));
                // The rope, a thin band seen from the quay.
                let up = [0.0, 0.035, 0.0];
                let v = [p, add(p, up), add(q, up), q].map(|p| {
                    m.vertex(p, [0.0, 0.0, -1.0], [0.0; 2], [74, 58, 46])
                        .unwrap_or(0)
                });
                m.triangle(v[0], v[1], v[2]);
                m.triangle(v[0], v[2], v[3]);
                // A flag hangs from it.
                let rgb = colours[((k as usize) + 2 * i) % colours.len()];
                self.hung.push((lerp(p, q, 0.12), lerp(p, q, 0.88), rgb));
            }
        }
        let id = upload(&m)?;
        self.meshes.push((id, solid(None)));
        // One flag, a unit wide and long, down from between x = 0 and 1.
        let mut m = Model::new();
        let v = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 1.0, 0.0]].map(|p| {
            m.vertex(p, [0.0, 0.0, 1.0], [0.0; 2], [255; 3])
                .unwrap_or(0)
        });
        m.triangle(v[0], v[1], v[2]);
        self.flag = Some(upload(&m)?);
        Ok(())
    }

    /// The flags, each swinging about its rope in the wind that comes in
    /// from the sea, a wave along the rope.
    fn flutter(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        let Some(flag) = self.flag else {
            return Ok(());
        };
        let instances: Vec<Instance> = self
            .hung
            .iter()
            .zip(0u32..)
            .map(|(&(a, b, tint), k)| {
                let along = sub(b, a);
                let ph = 2.6 * t - 0.55 * a[0] + 1.3 * chance(k, 1, 47);
                let turn = -0.22 + 0.3 * sin(ph) + 0.12 * sin(2.3 * ph);
                let down = [0.0, -0.62 * cos(turn), 0.62 * sin(turn)];
                Instance {
                    matrix: columns(along, down, [0.0, 0.0, -1.0], a),
                    tint,
                }
            })
            .collect();
        f.many(
            flag,
            &Many {
                image: None,
                gloss: 0.0,
                unlit: false,
                casts: true,
                receives: true,
                lined: true,
                instances: &instances,
            },
        )
    }

    fn small_things(&mut self) -> Result<(), VyError> {
        let on = |list: &[(f32, f32, f32, f32)]| -> Vec<M34> {
            list.iter()
                .map(|&(x, y, z, a)| place([x, y, z], a))
                .collect()
        };
        self.things.push(kind(
            TUNNA,
            TUNNA_BILD,
            on(&[
                (-12.6, 0.0, -1.4, 0.3),
                (-13.2, 0.0, -0.5, 1.4),
                (-12.7, 0.0, 0.4, 2.2),
                (12.7, 0.0, 9.9, 0.2),
                (13.3, 0.0, 10.7, 1.7),
                (12.5, 0.0, 11.0, 2.9),
                (12.9, 1.0, 10.4, 0.9),
                (-8.3, 0.0, 12.5, 0.4),
                (-13.0, 0.0, 9.0, 0.4),
                (13.0, 0.0, -3.2, 1.1),
                (8.0, -0.16, 19.0, 0.3),
            ]),
        )?);
        self.things.push(kind(
            LADA,
            LADA_BILD,
            on(&[
                (-12.8, 0.0, 10.4, 0.3),
                (-12.6, 0.0, 11.2, 0.9),
                (-12.8, 0.72, 10.7, 0.5),
                (12.9, 0.0, -1.9, 0.2),
                (13.0, 0.0, -1.0, 0.1),
                (12.9, 0.72, -1.5, 0.6),
                (2.0, 0.0, 12.6, 0.4),
                (2.9, 0.0, 12.5, 1.2),
                (-7.4, -0.16, 17.6, 0.6),
                (-13.0, 0.0, -7.2, 0.6),
            ]),
        )?);
        self.things.push(kind(
            REP,
            REP_BILD,
            on(&[
                (-3.6, 0.0, 12.4, 0.2),
                (7.6, 0.0, 12.5, 1.2),
                (-6.0, -0.16, 21.0, 0.7),
            ]),
        )?);
        self.things.push(kind(
            LYKTA,
            LYKTA_BILD,
            Self::lanterns().map(|p| place_sized(add(p, [0.0, -0.42, 0.0]), 0.4, 1.2)),
        )?);
        Ok(())
    }

    fn large_things(&mut self) -> Result<(), VyError> {
        let half = 0.5 * PI;
        self.things.push(kind(
            STAND,
            STAND_BILD,
            [
                (-13.4, 6.2, -half),
                (-13.6, 2.0 - 5.2, -half),
                (13.5, 7.0, half),
                (13.6, 3.2, half),
                (13.4, -5.4, half),
            ]
            .map(|(x, z, a)| place([x, 0.0, z], a)),
        )?);
        let mut boats = kind(
            BAT,
            BAT_BILD,
            [
                (-2.6, 18.5, 0.3, 1.0),
                (-11.5, 19.0, -0.4, 1.1),
                (10.5, 20.5, 2.6, 1.0),
                (1.5, 34.0, 1.2, 1.2),
                (24.0, 46.0, 0.7, 1.4),
            ]
            .map(|(x, z, a, k)| place_sized([x, SEA_LEVEL - 0.35, z], a, k)),
        )?;
        boats.casts = false;
        self.things.push(boats);
        let mut tower = kind(FYR, FYR_BILD, [place([-31.0, -1.5, 92.0], 0.4)])?;
        tower.casts = false;
        self.things.push(tower);
        self.airship = Some(kind(LUFTSKEPP, LUFTSKEPP_BILD, [IDENTITY])?);
        Ok(())
    }

    fn lanterns() -> [V3; 5] {
        POSTS.map(|(x, z, a)| {
            let (s, c) = (sin(a), cos(a));
            [x + ARM[0] * c, ARM[1], z - ARM[0] * s]
        })
    }

    pub(crate) fn meshes(&self, f: &mut Frame, eye: V3, t: f32) -> Result<(), VyError> {
        if let Some(id) = self.sky {
            let mut sky = Mesh::new(columns(
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
                eye,
            ));
            sky.unlit = true;
            sky.casts = false;
            sky.receives = false;
            sky.image = Some(HIMMEL);
            sky.tint = [1.12, 1.05, 1.0];
            f.mesh(id, &sky)?;
        }
        for (id, m) in &self.meshes {
            f.mesh(*id, m)?;
        }
        // The airship crosses the harbour, slowly up and down.
        if let Some(ship) = &self.airship {
            let x = 34.0 - (0.9 * t) % 90.0;
            let at = place([x, 17.0 + 0.6 * sin(0.4 * t), 58.0], -0.5 * PI + 0.35);
            ship.meshes_at(f, &at)?;
        }
        Ok(())
    }

    pub(crate) fn many(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        for thing in &self.things {
            thing.draw(f)?;
        }
        self.flutter(f, t)
    }

    pub(crate) fn lights(&self, t: f32) -> Vec<Light> {
        Self::lanterns()
            .iter()
            .enumerate()
            .map(|(i, &at)| Light {
                at,
                color: scale([5.0, 2.9, 1.0], 1.0 + 0.07 * sin(8.0 * t + 2.0 * i as f32)),
                reach: 6.0,
            })
            .collect()
    }

    pub(crate) fn water(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        let Some(sea) = self.sea else {
            return Ok(());
        };
        f.water(
            sea,
            &Water {
                matrix: IDENTITY,
                colour: [0.04, 0.085, 0.1],
                time: t,
                waves: [
                    [1.35, 2.6, 0.05, 1.1],
                    [1.95, 1.3, 0.025, 0.8],
                    [0.7, 4.1, 0.06, 1.4],
                    [2.6, 0.7, 0.012, 0.5],
                ],
            },
        )
    }

    /// The sun's disc and the lanterns' halos.
    pub(crate) fn glass(&self, f: &mut Frame, eye: V3, right: V3, up: V3) -> Result<(), VyError> {
        let at = add(eye, scale(unit(SUN), 470.0));
        for (size, tint, opacity) in [
            (80.0f32, [3.0f32, 1.5, 0.55], 0.4f32),
            (20.0, [40.0, 26.0, 12.0], 1.0),
        ] {
            // A disc: the ball, flat towards the eye.
            let r = 0.5 * size;
            let m = columns(scale(right, r), scale(up, r), scale(unit(SUN), -1.0), at);
            let mut g = Glass::new(m, opacity);
            g.additive = true;
            g.tint = tint;
            if let Some(id) = self.ball {
                f.glass(id, &g)?;
            }
        }
        let halos: Vec<Spark> = Self::lanterns()
            .iter()
            .map(|&at| Spark {
                at: add(at, [0.0, -0.16, 0.0]),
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
