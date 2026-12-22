//! What stands still: the ship's deck, its sides, the mast, the sail and
//! the ropes, the lanterns' posts, the sea, the quay and the town on the
//! left, a ship in the haze, the painted sky and the sun, and the things
//! of `ting.rs` (barrels, crates, lanterns, rope, the wheel, cannons, a
//! fishing boat and the lighthouse). Built a part a frame, and laid every
//! frame with a matrix each.
//!
//! The ship lies along z: its deck from z = −10 to 18 and x = −4 to 4,
//! its top at y = 0.3. The sun is low ahead, a little to the right.

use alloc::vec::Vec;
use vy_sdk::m3::{self, Glass, Instance, Light, Many, Mesh, Model, ModelId, Spark, Sparks, Water};
use vy_sdk::prelude::*;

use crate::geo::*;
use crate::ting::{self, Ting};
use crate::{FASAD_KORSVIRKE, FASAD_TRA, GNISTA, HIMMEL, KAJ, PLANKOR, SEGEL, STEN, TRA, VANT};

/// The deck's top.
pub(crate) const DECK: f32 = 0.3;
/// Towards the sun, from the scene: low ahead and to the right.
pub(crate) const SUN: V3 = [0.32, 0.16, 1.0];

/// What the world draws, built once.
pub(crate) struct World {
    /// Models drawn as they are, with their matrix and material.
    meshes: Vec<(ModelId, Mesh)>,
    /// The sky's dome, moved with the eye; built last.
    sky: Option<ModelId>,
    /// The sea, drawn as water (ABI 1.9, SPEC-L.14).
    sea: Option<ModelId>,
    /// A square, for the sun's disc.
    square: Option<ModelId>,
    /// A ball, for the lanterns' glow.
    ball: Option<ModelId>,
    /// Where the lanterns hang.
    lanterns: Vec<V3>,
    /// The things, read; their meshes go into `meshes` once every part is
    /// uploaded.
    things: Vec<Ting>,
    /// The things' parts, each with every place it stands, laid once
    /// every part is uploaded (ABI 1.9, SPEC-L.16).
    many: Vec<(ModelId, Mesh, Vec<Instance>)>,
    /// The things are in `many`.
    settled: bool,
}

/// The second shadow map's middle, radius and reach: the quay, its houses
/// and the ship from bow to stern, beyond the first map round the deck
/// (SPEC-L.24).
pub(crate) const FAR_SHADOWS: ([f32; 3], f32, f32) = ([-12.0, 1.0, 40.0], 60.0, 150.0);

/// The sea's middle, under the swells (`World::sea`): the plane it
/// mirrors in (SPEC-L.22).
pub(crate) const SEA_LEVEL: f32 = -1.2;

fn mesh(matrix: M34, image: Option<ResourceId>, gloss: f32) -> Mesh {
    let mut m = Mesh::new(matrix);
    m.image = image;
    m.gloss = gloss;
    m
}

/// A mesh that takes shadows and casts none: what is large and flat or
/// far, whose shadow falls on nothing that shows. A shadow costs the
/// texels of its triangles' boxes in the sun's map (SPEC-9.3.3), and the
/// deck's two would cost two million.
fn ground(matrix: M34, image: Option<ResourceId>, gloss: f32) -> Mesh {
    let mut m = mesh(matrix, image, gloss);
    m.casts = false;
    m
}

fn upload(m: &Model) -> Result<ModelId, VyError> {
    m3::upload(&m.to_bytes())
}

/// A rope or a spar from `a` to `b` of radius `r`: the unit cylinder
/// (radius 1, from y = 0 to 1) put there.
fn between(a: V3, b: V3, r: f32) -> M34 {
    let d = sub(b, a);
    let side = if d[1].abs() > 0.9 * length(d) {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let x = scale(unit(cross(d, side)), r);
    let z = scale(unit(cross(x, d)), r);
    columns(x, d, z, a)
}

impl World {
    /// Nothing built yet: [`World::step`] builds it a part a frame.
    pub(crate) fn new() -> Self {
        World {
            meshes: Vec::new(),
            sky: None,
            sea: None,
            ball: None,
            lanterns: Vec::new(),
            square: None,
            things: Vec::new(),
            many: Vec::new(),
            settled: false,
        }
    }

    /// Builds part `k` of the world: the ship, the sea, the town, the
    /// sky, and the things read. Each is a frame's work at most
    /// (SPEC-5.3.3); true when the world is built.
    pub(crate) fn step(&mut self, k: u32) -> Result<bool, VyError> {
        match k {
            0 => self.ship()?,
            1 => self.sea()?,
            2 => self.town()?,
            3 => self.sky()?,
            _ => self.things = ting::all()?,
        }
        Ok(!self.things.is_empty())
    }

    /// Uploads a part of the first thing not yet whole, a part a frame;
    /// when all are, lays their meshes with the world's once. True when a
    /// part was uploaded.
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

    fn ship(&mut self) -> Result<(), VyError> {
        let meshes = &mut self.meshes;
        // The deck: the painted planks, the image over two metres.
        let mut deck = Model::new();
        cuboid(
            &mut deck,
            [-4.0, 0.0, -10.0],
            [4.0, DECK, 18.0],
            [255; 3],
            0.5,
        );
        // A raised deck at the bow, with its step.
        cuboid(
            &mut deck,
            [-4.0, DECK, 14.0],
            [4.0, DECK + 0.6, 18.0],
            [235; 3],
            0.5,
        );
        // No gloss: drawn, the sun's gloss on the planks would be a hard
        // pale disc (SPEC-L.7.1).
        let id = upload(&deck)?;
        meshes.push((id, ground(IDENTITY, Some(PLANKOR), 0.0)));

        // The ship's sides, their rail and the bow's wall, of planks too,
        // darker, and the hull below the deck.
        let mut sides = Model::new();
        let mut hull = Model::new();
        for s in [-1.0f32, 1.0] {
            let (x0, x1) = if s < 0.0 { (-4.35, -4.0) } else { (4.0, 4.35) };
            cuboid(
                &mut sides,
                [x0, DECK, -10.0],
                [x1, DECK + 0.85, 18.0],
                [190, 150, 120],
                1.0,
            );
            cuboid(
                &mut sides,
                [x0 - 0.08, DECK + 0.85, -10.0],
                [x1 + 0.08, DECK + 0.97, 18.0],
                [150, 110, 80],
                1.0,
            );
            cuboid(
                &mut hull,
                [x0, -2.6, -10.0],
                [x1, DECK, 18.0],
                [150, 112, 84],
                1.0,
            );
        }
        cuboid(
            &mut sides,
            [-4.35, DECK + 0.6, 17.7],
            [4.35, DECK + 1.6, 18.05],
            [180, 140, 110],
            1.0,
        );
        let id = upload(&sides)?;
        meshes.push((id, mesh(IDENTITY, Some(TRA), 0.2)));
        let id = upload(&hull)?;
        meshes.push((id, ground(IDENTITY, Some(TRA), 0.2)));

        // The mast, its yards and the bowsprit.
        let mut rig = Model::new();
        lathe(
            &mut rig,
            [0.0, DECK, 9.0],
            &[
                (0.0, 0.26, [170, 125, 85]),
                (15.0, 0.17, [160, 118, 80]),
                (15.6, 0.12, [140, 100, 70]),
            ],
            12,
            0.25,
        );
        lathe(
            &mut rig,
            [0.0, DECK + 15.6, 9.0],
            &[(0.0, 0.18, [60, 50, 40]), (0.3, 0.18, [60, 50, 40])],
            10,
            1.0,
        );
        let rig_id = upload(&rig)?;
        meshes.push((rig_id, mesh(IDENTITY, Some(TRA), 0.15)));
        let mut spar = Model::new();
        lathe(
            &mut spar,
            [0.0; 3],
            &[(0.0, 1.0, [150, 110, 76]), (1.0, 1.0, [150, 110, 76])],
            8,
            1.0,
        );
        let spar_id = upload(&spar)?;
        for (y, half) in [(8.6f32, 5.4f32), (3.9, 5.8)] {
            let m = between([-half, DECK + y, 9.25], [half, DECK + y, 9.25], 0.11);
            meshes.push((spar_id, mesh(m, Some(TRA), 0.1)));
        }
        let bowsprit = between([0.0, DECK + 1.3, 17.5], [0.0, DECK + 3.8, 25.0], 0.16);
        meshes.push((spar_id, mesh(bowsprit, Some(TRA), 0.1)));

        // The sail: canvas hung from the upper yard to the lower, bellied
        // forward by the wind from behind.
        let mut sail = Model::new();
        grid(&mut sail, 18, 12, |u, v| {
            let x = -5.0 + 10.0 * u;
            let y = DECK + 8.45 - 4.4 * v;
            let belly = 1.1 * sin(PI * u) * sin(PI * (0.15 + 0.85 * v));
            let z = 9.45 + belly;
            // The normal of the bellied surface, towards the stern and the
            // eye: the sun ahead comes through the canvas (SPEC-L.26).
            let dzdu = 1.1 * PI * cos(PI * u) * sin(PI * (0.15 + 0.85 * v)) / 10.0;
            let dzdv = 1.1 * 0.85 * PI * sin(PI * u) * cos(PI * (0.15 + 0.85 * v)) / -4.4;
            let n = unit([dzdu, dzdv, -1.0]);
            ([x, y, z], n, [u * 2.0, v * 1.5], [245, 236, 214])
        });
        let id = upload(&sail)?;
        let mut m = mesh(IDENTITY, Some(SEGEL), 0.05);
        m.casts = true;
        meshes.push((id, m));

        // Ropes from the mast's top and the yards to the rails, each in
        // eight pieces: a long thin triangle across the window costs the
        // box round it (SPEC-9.3.3), and eight short ones an eighth of
        // that. Their shadows are too thin to see.
        let mut rope = Model::new();
        lathe(
            &mut rope,
            [0.0; 3],
            &[(0.0, 1.0, [70, 58, 44]), (1.0, 1.0, [70, 58, 44])],
            6,
            1.0,
        );
        let rope_id = upload(&rope)?;
        let top = [0.0, DECK + 15.4, 9.0];
        let mut ropes = Vec::new();
        for s in [-1.0f32, 1.0] {
            for z in [4.0f32, 6.0, 12.5, 14.5] {
                ropes.push((top, [s * 4.2, DECK + 0.95, z], 0.022));
            }
            ropes.push((
                [s * 5.3, DECK + 8.6, 9.25],
                [s * 4.2, DECK + 0.95, 7.5],
                0.02,
            ));
        }
        ropes.push((top, [0.0, DECK + 3.8, 25.0], 0.025));
        for (a, b, r) in ropes {
            for k in 0..8 {
                let m = between(
                    lerp(a, b, k as f32 / 8.0),
                    lerp(a, b, (k + 1) as f32 / 8.0),
                    r,
                );
                meshes.push((rope_id, ground(m, None, 0.0)));
            }
        }

        // The shrouds: on each side a net of ropes from the rail to high on
        // the mast, its shrouds narrowing upwards and its ratlines across,
        // a cut-out of `vant.png` (ABI 1.9, SPEC-L.20), whose net of a
        // shadow falls on the deck. Four shrouds and 28 ratlines, in cells
        // of a few triangles each so that no box is large (SPEC-9.3.3).
        for s in [-1.0f32, 1.0] {
            let (low, high) = ([4.1 * s, DECK + 0.95], [0.32 * s, DECK + 11.6]);
            let slope = [high[0] - low[0], high[1] - low[1]];
            let n = unit([slope[1] * s, -slope[0] * s, 0.0]);
            let mut net = Model::new();
            grid(&mut net, 4, 12, |u, v| {
                let w = 1.0 - v;
                let x = low[0] + (high[0] - low[0]) * w;
                let y = low[1] + (high[1] - low[1]) * w;
                // Along the rail 7.2 to 10.8 at the foot, 8.85 to 9.15 at the
                // mast.
                let z = 9.0 + (u - 0.5) * (3.6 + (0.3 - 3.6) * w);
                ([x, y, z], n, [u * 4.0, v * 28.0], [255, 255, 255])
            });
            let id = upload(&net)?;
            let mut m = mesh(IDENTITY, Some(VANT), 0.0);
            m.casts = true;
            meshes.push((id, m));
        }

        // Posts at the rails with an arm, each with a lantern under it
        // (`ting.rs`); its glow and light are laid every frame.
        let mut post = Model::new();
        cuboid(
            &mut post,
            [-0.06, 0.0, -0.06],
            [0.06, 2.1, 0.06],
            [80, 60, 44],
            2.0,
        );
        cuboid(
            &mut post,
            [-0.04, 1.95, -0.04],
            [0.45, 2.03, 0.04],
            [80, 60, 44],
            2.0,
        );
        let post_id = upload(&post)?;
        let mut lanterns = Vec::new();
        for (x, z, a) in ting::POSTS {
            let m = place([x, DECK + 0.9, z], a);
            meshes.push((post_id, mesh(m, Some(TRA), 0.2)));
            lanterns.push(apply(&m, ting::LANTERN_MIDDLE));
        }

        self.lanterns = lanterns;
        Ok(())
    }

    fn sea(&mut self) -> Result<(), VyError> {
        // The sea: a wide grid of slow swells round the ship, drawn as
        // water, whose waves carry the sky and the sun (SPEC-L.14).
        // Its cells grow with the distance from the ship, so that each is
        // about as large in the window; under the hull there are none.
        let mut sea = Model::new();
        let spread = |s: f32| {
            let c = 2.0 * s - 1.0;
            320.0 * c * c.abs()
        };
        grid(&mut sea, 44, 44, |u, v| {
            let (x, z) = (spread(u), 4.0 + spread(v));
            let k = (0.17, 0.11);
            let h = 0.25 * sin(k.0 * x + 0.3 * z) + 0.18 * sin(k.1 * z - 0.2 * x);
            let dx = 0.25 * k.0 * cos(k.0 * x + 0.3 * z) - 0.18 * 0.2 * cos(k.1 * z - 0.2 * x);
            let dz = 0.25 * 0.3 * cos(k.0 * x + 0.3 * z) + 0.18 * k.1 * cos(k.1 * z - 0.2 * x);
            let deep = (sqrt(x * x + z * z) / 300.0).min(1.0);
            let rgb = [
                (34.0 + 10.0 * deep) as u8,
                (78.0 - 18.0 * deep) as u8,
                (92.0 - 10.0 * deep) as u8,
            ];
            ([x, SEA_LEVEL + h, z], unit([-dx, 1.0, -dz]), [u, v], rgb)
        });
        // The triangles wholly under the hull go.
        let mut kept = Vec::new();
        for t in sea.indices.chunks_exact(3) {
            let under = t.iter().all(|&i| {
                let p = sea.positions[usize::from(i)];
                p[0].abs() < 4.2 && (-9.8..17.8).contains(&p[2])
            });
            if !under {
                kept.extend_from_slice(t);
            }
        }
        sea.indices = kept;
        self.sea = Some(upload(&sea)?);
        Ok(())
    }

    fn town(&mut self) -> Result<(), VyError> {
        let meshes = &mut self.meshes;
        // The quay on the left, of cobbles, its houses and a lighthouse,
        // and a ship at anchor in the haze on the right.
        // Its wall of stone, and cobbles on top.
        let mut quay = Model::new();
        cuboid(
            &mut quay,
            [-60.0, -3.0, -40.0],
            [-9.5, 1.38, 140.0],
            [200, 190, 172],
            0.25,
        );
        let quay_id = upload(&quay)?;
        meshes.push((quay_id, ground(IDENTITY, Some(STEN), 0.0)));
        let mut cobbles = Model::new();
        cuboid(
            &mut cobbles,
            [-60.0, 1.38, -40.0],
            [-9.5, 1.4, 140.0],
            [200, 190, 172],
            0.25,
        );
        let cobbles_id = upload(&cobbles)?;
        meshes.push((cobbles_id, ground(IDENTITY, Some(KAJ), 0.0)));
        // The houses: painted fronts, timber-framed ones of two floors and
        // rows of narrow wooden ones of four, each with a gable roof.
        let mut framed = Model::new();
        let mut wooden = Model::new();
        let mut roofs = Model::new();
        for i in 0..9 {
            let z = -12.0 + 15.0 * i as f32 + 3.0 * chance(i, 1, 3);
            let w = 7.0 + 3.0 * chance(i, 2, 3);
            let x0 = -24.0 - 4.0 * chance(i, 4, 3);
            let h = if i % 2 == 0 {
                6.0 + 1.5 * chance(i, 3, 3)
            } else {
                10.0 + 2.0 * chance(i, 3, 3)
            };
            let shade = [255, 255 - (i * 5 % 20) as u8, 250 - (i * 7 % 24) as u8];
            if i % 2 == 0 {
                front(
                    &mut framed,
                    [x0, 1.4, z],
                    [x0 + 9.0, 1.4 + h, z + w],
                    0.96,
                    shade,
                );
            } else {
                front(
                    &mut wooden,
                    [x0, 1.4, z],
                    [x0 + 9.0, 1.4 + h, z + w],
                    0.32,
                    shade,
                );
            }
            // A gable roof along z.
            let (y0, y1) = (1.4 + h, 1.4 + h + 3.0);
            let mid = x0 + 4.5;
            let roof = [150, 66 + (i * 7 % 30) as u8, 50];
            for (a, b, n) in [
                (
                    [x0 - 0.4, y0, z - 0.4],
                    [mid, y1, z - 0.4],
                    [-0.55, 0.83, 0.0],
                ),
                (
                    [mid, y1, z - 0.4],
                    [x0 + 9.4, y0, z - 0.4],
                    [0.55, 0.83, 0.0],
                ),
            ] {
                let a2 = add(a, [0.0, 0.0, w + 0.8]);
                let b2 = add(b, [0.0, 0.0, w + 0.8]);
                let v = [a, b, b2, a2].map(|p| roofs.vertex(p, n, [0.0, 0.0], roof).unwrap_or(0));
                roofs.triangle(v[0], v[1], v[2]);
                roofs.triangle(v[0], v[2], v[3]);
            }
        }
        // The other ship: a hull, two masts and their sails.
        cuboid(
            &mut roofs,
            [40.0, -1.2, 80.0],
            [47.0, 2.4, 108.0],
            [70, 50, 38],
            1.0,
        );
        for z in [88.0f32, 99.0] {
            cuboid(
                &mut roofs,
                [43.3, 2.4, z],
                [43.7, 20.0, z + 0.4],
                [90, 70, 52],
                1.0,
            );
            cuboid(
                &mut roofs,
                [39.0, 9.0, z + 0.6],
                [48.0, 17.0, z + 0.7],
                [226, 214, 190],
                1.0,
            );
        }
        // The houses cast their shadows on the quay and on each other,
        // from the second shadow map (`FAR`, SPEC-L.24): the first reaches
        // the deck alone.
        for (model, image) in [(&framed, FASAD_KORSVIRKE), (&wooden, FASAD_TRA)] {
            let id = upload(model)?;
            meshes.push((id, mesh(IDENTITY, Some(image), 0.0)));
        }
        let roofs_id = upload(&roofs)?;
        meshes.push((roofs_id, mesh(IDENTITY, None, 0.2)));

        Ok(())
    }

    fn sky(&mut self) -> Result<(), VyError> {
        // The sky: a dome with the painted sky round it, its glow at the
        // bottom of the picture towards the sun, its stars at the top. The
        // picture goes once round, its two edges meeting behind the eye.
        let mut sky = Model::new();
        let sun_az = libm::atan2f(SUN[0], SUN[2]);
        grid(&mut sky, 48, 20, |u, v| {
            let el = -0.08 + 1.65 * v;
            let az = sun_az - PI + TAU * u;
            let d = [cos(el) * sin(az), sin(el), cos(el) * cos(az)];
            // From the horizon (the picture's bottom) to straight up (its
            // top), the lower sky given more of the picture.
            let up = ((el + 0.08) / 1.65).clamp(0.0, 1.0);
            let row = 1.0 - sqrt(up);
            (scale(d, 500.0), scale(d, -1.0), [u, row], [255; 3])
        });
        let sky = upload(&sky)?;
        let mut square_m = Model::new();
        square(&mut square_m, [255; 3]);
        let square = upload(&square_m)?;
        let mut ball_m = Model::new();
        crate::geo::ball(&mut ball_m, 8, 12, [255; 3]);
        let ball = upload(&ball_m)?;
        self.sky = Some(sky);
        self.square = Some(square);
        self.ball = Some(ball);
        Ok(())
    }

    /// Its meshes, the sky's dome about the eye at `eye` with them.
    pub(crate) fn meshes(&self, f: &mut Frame, eye: V3) -> Result<(), VyError> {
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
        sky.tint = [1.1, 1.05, 1.0];
        if let Some(id) = self.sky {
            f.mesh(id, &sky)?;
        }
        for (id, m) in &self.meshes {
            f.mesh(*id, m)?;
        }
        Ok(())
    }

    /// The lanterns' light, flickering a little with time `t`.
    pub(crate) fn lights(&self, t: f32) -> Vec<Light> {
        self.lanterns
            .iter()
            .enumerate()
            .map(|(i, &at)| {
                let flicker = 1.0 + 0.08 * sin(9.0 * t + 2.0 * i as f32) * sin(5.3 * t + i as f32);
                Light {
                    at,
                    color: scale([4.0, 2.4, 0.9], flicker),
                    reach: 5.0,
                }
            })
            .collect()
    }

    /// The things, each part once with all its places (ABI 1.9,
    /// SPEC-L.16), where the bent figures stand in the list.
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
                    lined: true,
                    instances,
                },
            )?;
        }
        Ok(())
    }

    /// The sea as water at time `t` in seconds: four waves, the long ones
    /// from the sun's side, so that its glitter runs towards the eye
    /// (ABI 1.9, SPEC-L.15).
    pub(crate) fn water(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        let Some(sea) = self.sea else {
            return Ok(());
        };
        f.water(
            sea,
            &Water {
                matrix: IDENTITY,
                colour: [0.035, 0.085, 0.1],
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

    /// The sun's disc far along `SUN`, facing the eye's `right` and `up`,
    /// and the lanterns' glow.
    pub(crate) fn glass(&self, f: &mut Frame, eye: V3, right: V3, up: V3) -> Result<(), VyError> {
        let at = add(eye, scale(unit(SUN), 470.0));
        for (size, tint, opacity) in [
            (60.0f32, [3.0f32, 1.6, 0.6], 0.35f32),
            (18.0, [40.0, 26.0, 12.0], 1.0),
        ] {
            let m = columns(
                scale(right, size),
                scale(up, size),
                scale(unit(SUN), -1.0),
                at,
            );
            let mut g = Glass::new(m, opacity);
            g.additive = true;
            g.tint = tint;
            if let Some(id) = self.square {
                f.glass(id, &g)?;
            }
        }
        for &at in &self.lanterns {
            let m = columns([0.09, 0.0, 0.0], [0.0, 0.11, 0.0], [0.0, 0.0, 0.09], at);
            let mut g = Glass::new(m, 1.0);
            g.additive = true;
            g.tint = [12.0, 7.0, 2.5];
            if let Some(id) = self.ball {
                f.glass(id, &g)?;
            }
        }
        // A halo round each lantern, in the air about it (SPEC-L.5.1).
        let halos: Vec<Spark> = self
            .lanterns
            .iter()
            .map(|&at| Spark {
                at,
                size: 0.9,
                rgba: [255, 255, 255, 150],
                cell: 0,
                turn: 0,
            })
            .collect();
        if !halos.is_empty() {
            f.sparks(
                &Sparks {
                    image: Some(GNISTA),
                    tint: [3.0, 1.7, 0.55],
                    cells: 2,
                    additive: true,
                },
                &halos,
            )?;
        }
        Ok(())
    }

    /// The ball, for the fight's fire.
    pub(crate) fn ball(&self) -> Option<ModelId> {
        self.ball
    }
}
