//! The two who fight on the deck: a swordsman near the eye and a mage at
//! the mast, drawn figures with skeletons and clips as glTF 2.0
//! (`res/FIGURER.md`), brought in by `vy-dev import` (`res/*.vyt`, their
//! images `res/*-0.png`). Their skeletons are posed here, in the page, from
//! their clips at the frame's time, and the client bends them (`BEND`, ABI
//! 1.9, SPEC bilaga L). A figure is uploaded a part a frame.
//!
//! The mage throws a fireball every cycle of its clip; sparks trail it and
//! burst where it lands, with smoke; the sword leaves a pale arc through
//! its swing. The fire is balls of `GLASS` that add their light, with a
//! point light (SPEC bilaga H); the sparks, the smoke, the fire's streak
//! and the sword's arc are `SPARKS` and `TRAIL`, which the client makes
//! (ABI 1.9, SPEC bilaga L.4). Every spark's way is a hash of its number:
//! the same time gives the same frame.

use alloc::vec::Vec;
use vy_sdk::asset::{Asset, Pose};
use vy_sdk::m3::{Glass, Light, Mesh, ModelId, Spark, Sparks, Trail, TrailPoint};
use vy_sdk::prelude::*;

use crate::geo::*;
use crate::world::DECK;
use crate::{BAND, GNISTA, KAMPE_BILD, KAPTEN_BILD, MAGIKER_BILD, MATROS_BILD, PIRAT_BILD};

static KAMPE: &[u8] = include_bytes!("../res/svardsman.vyt");
static MAGIKER: &[u8] = include_bytes!("../res/magiker.vyt");
static KAPTEN: &[u8] = include_bytes!("../res/kapten.vyt");
static MATROS: &[u8] = include_bytes!("../res/matros.vyt");
static PIRAT: &[u8] = include_bytes!("../res/pirat.vyt");

/// How many figures there are: the two who fight, and the captain, the
/// sailor and the pirate round them.
pub(crate) const FIGURES: usize = 5;

/// The swordsman's swing and the mage's throw, in seconds: their clips'
/// lengths.
pub(crate) const SWING: f32 = 1.533_333_3;
pub(crate) const THROW: f32 = 2.7;
/// When in its clip the mage lets the fire go, and how long it flies.
const RELEASE: f32 = 0.9;
const FLIGHT: f32 = 0.75;
/// How long the burst where it lands lasts.
const BURST: f32 = 0.6;
/// Where the sword's blade starts and ends in the sword's own space.
const HILT: V3 = [0.0, -0.05, 0.1];
const TIP: V3 = [0.0, -0.05, 0.86];

/// One figure: its asset, its parts uploaded so far, its clip, where it
/// stands and its image.
pub(crate) struct Figure {
    asset: Asset<'static>,
    ids: Vec<ModelId>,
    clip: usize,
    at: M34,
    image: ResourceId,
}

impl Figure {
    /// The swordsman near the eye, facing the mast.
    pub(crate) fn kampe() -> Result<Self, VyError> {
        Figure::new(KAMPE, "Hugg", place([0.6, DECK, 3.2], -0.35), KAMPE_BILD)
    }

    /// Figure `k` of [`FIGURES`], in the order they are read: the
    /// swordsman, the mage, the captain, the sailor, the pirate.
    pub(crate) fn read(k: usize) -> Result<Self, VyError> {
        match k {
            0 => Figure::kampe(),
            1 => Figure::magiker(),
            // The captain behind the wheel on the raised deck at the bow,
            // calling his orders towards the eye.
            2 => Figure::new(
                KAPTEN,
                "Ropa",
                place([0.0, DECK + 0.6, 16.3], PI),
                KAPTEN_BILD,
            ),
            // The sailor hauling on a rope by the mast.
            3 => Figure::new(MATROS, "Dra", place([1.3, DECK, 9.7], -2.0), MATROS_BILD),
            // The pirate come over the starboard rail, at the swordsman.
            _ => Figure::new(PIRAT, "Anfall", place([2.5, DECK, 4.7], -2.21), PIRAT_BILD),
        }
    }

    /// The mage by the mast, facing him.
    pub(crate) fn magiker() -> Result<Self, VyError> {
        Figure::new(
            MAGIKER,
            "Kast",
            place([-1.6, DECK, 6.2], PI + 0.45),
            MAGIKER_BILD,
        )
    }

    fn new(bytes: &'static [u8], clip: &str, at: M34, image: ResourceId) -> Result<Self, VyError> {
        let asset = Asset::parse(bytes).map_err(|_| VyError::Arg)?;
        let clip = asset.clip(clip).ok_or(VyError::Arg)?;
        Ok(Figure {
            asset,
            ids: Vec::new(),
            clip,
            at,
            image,
        })
    }

    /// Every part is uploaded.
    pub(crate) fn ready(&self) -> bool {
        self.ids.len() == self.asset.parts.len()
    }

    /// Uploads the next part, if there is one: one a frame keeps each
    /// frame within its budget (SPEC-5.3.3).
    pub(crate) fn upload_next(&mut self) -> Result<(), VyError> {
        self.asset.upload_next(&mut self.ids).map(|_| ())
    }

    /// Every node in the asset's space at clip time `t`.
    fn world(&self, t: f32) -> Vec<M34> {
        let mut pose: Pose = self.asset.rest();
        self.asset.sample(self.clip, t, &mut pose);
        self.asset.world(&pose)
    }

    /// A point in node `name`'s space, in the world, at clip time `t`.
    fn point(&self, name: &str, p: V3, t: f32) -> V3 {
        self.points(name, [p], t)[0]
    }

    /// Points in node `name`'s space, in the world, at clip time `t`: the
    /// skeleton posed once for all of them.
    fn points<const N: usize>(&self, name: &str, ps: [V3; N], t: f32) -> [V3; N] {
        let world = self.world(t);
        let node = self.asset.node(name).unwrap_or(0);
        let m = mul(&self.at, &world[node]);
        ps.map(|p| apply(&m, p))
    }

    fn material(&self, part: &vy_sdk::asset::Part<'_>, m: M34) -> Mesh {
        let mut mesh = Mesh::new(m);
        mesh.tint = part.tint;
        mesh.gloss = part.gloss;
        mesh.unlit = part.unlit;
        if part.image.is_some() {
            mesh.image = Some(self.image);
        }
        mesh
    }
}

/// The fight: the two figures, the others round them with the length of
/// each one's clip, and the shapes its fire is made of.
pub(crate) struct Fight {
    pub(crate) kampe: Figure,
    pub(crate) magiker: Figure,
    others: Vec<(Figure, f32)>,
    ball: ModelId,
}

/// A fireball's state at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fire {
    /// Flying, `u` 0–1 of its way from `from` to `to`.
    Flying { n: u32, u: f32, from: V3, to: V3 },
    /// Burst at `at`, `age` seconds ago.
    Burst { n: u32, age: f32, at: V3 },
}

/// Where a fireball is `u` of its way: a low arc.
fn arc(from: V3, to: V3, u: f32) -> V3 {
    add(lerp(from, to, u), [0.0, 0.45 * sin(PI * u), 0.0])
}

impl Fight {
    /// The fight of the two figures, with the shapes its fire is made of;
    /// `ball` is the world's.
    pub(crate) fn build(ball: ModelId, mut figures: Vec<Figure>) -> Result<Self, VyError> {
        if figures.len() != FIGURES {
            return Err(VyError::Arg);
        }
        let others = figures
            .split_off(2)
            .into_iter()
            .map(|f| {
                let period = f.asset.clips[f.clip].duration.max(0.1);
                (f, period)
            })
            .collect();
        let magiker = figures.pop().ok_or(VyError::Arg)?;
        let kampe = figures.pop().ok_or(VyError::Arg)?;
        Ok(Fight {
            kampe,
            magiker,
            others,
            ball,
        })
    }

    /// Every figure with the length of its clip.
    fn each(&self) -> impl Iterator<Item = (&Figure, f32)> {
        [(&self.kampe, SWING), (&self.magiker, THROW)]
            .into_iter()
            .chain(self.others.iter().map(|(f, p)| (f, *p)))
    }

    /// Uploads a part of the first figure not yet whole, the swordsman's
    /// first; false when both are.
    pub(crate) fn upload_step(&mut self) -> Result<bool, VyError> {
        for fig in [&mut self.kampe, &mut self.magiker]
            .into_iter()
            .chain(self.others.iter_mut().map(|(f, _)| f))
        {
            if !fig.ready() {
                fig.upload_next()?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The rigid parts, the sword in the swordsman's hand: laid with the
    /// meshes (SPEC-D.4.2).
    pub(crate) fn meshes(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        for (fig, period) in self.each() {
            let world = fig.world(t % period);
            fig.asset
                .meshes(f, &fig.ids, &fig.at, &world, |_, part, m| {
                    fig.material(part, m)
                })?;
        }
        Ok(())
    }

    /// The skinned bodies, bent by their skeletons at time `t`: laid after
    /// the reliefs and before the glass (SPEC-L.2.3).
    pub(crate) fn bends(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        for (fig, period) in self.each() {
            let world = fig.world(t % period);
            fig.asset
                .bends(f, &fig.ids, &fig.at, &world, |_, part, m| {
                    fig.material(part, m)
                })?;
        }
        Ok(())
    }

    /// The fireballs in the air or burst at time `t`: those let go in this
    /// cycle of the mage's clip and the one before.
    pub(crate) fn fires(&self, t: f32) -> Vec<Fire> {
        let mut out = Vec::new();
        let cycle = libm::floorf((t - RELEASE) / THROW);
        for k in [cycle - 1.0, cycle] {
            if k < 0.0 {
                continue;
            }
            let n = k as u32;
            let age = t - (k * THROW + RELEASE);
            if age < 0.0 {
                continue;
            }
            let from = lerp(
                self.magiker.point("LeftHand", [0.0, -0.07, 0.0], RELEASE),
                self.magiker.point("RightHand", [0.0, -0.07, 0.0], RELEASE),
                0.5,
            );
            let to = apply(&self.kampe.at, [0.0, 1.25, 0.05]);
            if age < FLIGHT {
                out.push(Fire::Flying {
                    n,
                    u: age / FLIGHT,
                    from,
                    to,
                });
            } else if age < FLIGHT + BURST {
                out.push(Fire::Burst {
                    n,
                    age: age - FLIGHT,
                    at: to,
                });
            }
        }
        out
    }

    /// The lights of the fire at time `t`: each fireball, each burst, and
    /// the mage's hands while the fire gathers in them.
    pub(crate) fn lights(&self, t: f32) -> Vec<Light> {
        let mut out = Vec::new();
        for fire in self.fires(t) {
            match fire {
                Fire::Flying { u, from, to, .. } => out.push(Light {
                    at: arc(from, to, u),
                    color: [14.0, 6.0, 1.8],
                    reach: 7.0,
                }),
                Fire::Burst { age, at, .. } => {
                    let k = 1.0 - age / BURST;
                    out.push(Light {
                        at,
                        color: scale([24.0, 10.0, 3.0], k * k),
                        reach: 8.0,
                    })
                }
            }
        }
        let c = t % THROW;
        if (0.3..RELEASE).contains(&c) {
            let k = (c - 0.3) / (RELEASE - 0.3);
            let hands = self.hands(c);
            out.push(Light {
                at: hands,
                color: scale([2.0, 3.0, 9.0], k),
                reach: 4.0,
            });
        }
        out
    }

    fn hands(&self, c: f32) -> V3 {
        lerp(
            self.magiker.point("LeftHand", [0.0, -0.07, 0.0], c),
            self.magiker.point("RightHand", [0.0, -0.07, 0.0], c),
            0.5,
        )
    }

    /// A ball of `radius` at `at`, adding its light.
    fn glow(
        &self,
        f: &mut Frame,
        at: V3,
        radius: f32,
        tint: V3,
        opacity: f32,
    ) -> Result<(), VyError> {
        let m = columns(
            [radius, 0.0, 0.0],
            [0.0, radius, 0.0],
            [0.0, 0.0, radius],
            at,
        );
        let mut g = Glass::new(m, opacity.clamp(0.0, 1.0));
        g.additive = true;
        g.tint = tint;
        f.glass(self.ball, &g)
    }

    /// The fire, the sparks, the glow in the mage's hands and the sword's
    /// arc at time `t`: balls of glass that add their light, then the
    /// sparks, the smoke and the trails the client makes (`SPARKS` and
    /// `TRAIL`, ABI 1.9, SPEC bilaga L.4), all among the glass.
    pub(crate) fn glass(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        let mut fire: Vec<Spark> = Vec::new();
        let mut blue: Vec<Spark> = Vec::new();
        let mut smoke: Vec<Spark> = Vec::new();
        // The fire gathering in the mage's hands, blue: a ball, and glints
        // that circle in to it.
        let c = t % THROW;
        if (0.3..RELEASE).contains(&c) {
            let k = (c - 0.3) / (RELEASE - 0.3);
            let at = self.hands(c);
            self.glow(f, at, 0.06 + 0.1 * k, [2.0, 3.0, 8.0], 0.9)?;
            for i in 0..28u32 {
                let a = TAU * chance(i, 7, 1) + (4.0 + 4.0 * chance(i, 10, 1)) * c;
                let r = (0.1 + 0.3 * chance(i, 8, 1)) * (1.0 - 0.8 * k);
                let p = add(at, [r * cos(a), 0.25 * (chance(i, 9, 1) - 0.5), r * sin(a)]);
                blue.push(spark(p, 0.05 + 0.05 * chance(i, 11, 1), i, k, 1 + i % 2));
            }
        }
        let mut trails: Vec<Vec<TrailPoint>> = Vec::new();
        for fire_now in self.fires(t) {
            match fire_now {
                Fire::Flying { n, u, from, to } => {
                    let at = arc(from, to, u);
                    self.glow(f, at, 0.13, [14.0, 6.0, 1.6], 1.0)?;
                    self.glow(f, at, 0.32, [3.0, 1.2, 0.3], 0.55)?;
                    // The streak it leaves, fading behind it.
                    let streak: Vec<TrailPoint> = (0..16)
                        .map(|j| {
                            let back = j as f32 / 15.0;
                            let p = arc(from, to, (u - 0.25 * back).max(0.0));
                            TrailPoint {
                                at: p,
                                width: 0.2 * (1.0 - back) + 0.02,
                                rgba: [255, 200, 140, (220.0 * (1.0 - back)) as u8],
                            }
                        })
                        .collect();
                    trails.push(streak);
                    // Sparks shed along the way, each falling from where
                    // the fire was when it left.
                    for i in 0..90u32 {
                        let g = i as f32 * 0.009;
                        let shed = u - g / FLIGHT;
                        if shed < 0.0 {
                            break;
                        }
                        let v = [
                            2.0 * (chance(n, i, 2) - 0.5),
                            1.2 * chance(n, i, 3),
                            2.0 * (chance(n, i, 4) - 0.5),
                        ];
                        let p = add(
                            add(arc(from, to, shed), scale(v, g)),
                            [0.0, -4.9 * g * g, 0.0],
                        );
                        let fade = 1.0 - g / 0.8;
                        let size = 0.04 + 0.07 * chance(n, i, 5);
                        fire.push(spark(p, size, n * 977 + i, fade, 2 * (i % 2)));
                    }
                }
                Fire::Burst { n, age, at } => {
                    let k = 1.0 - age / BURST;
                    self.glow(f, at, 0.12 + 0.3 * age, [3.0, 1.1, 0.25], 0.25 * k * k)?;
                    for i in 0..160u32 {
                        let th = PI * chance(n, i, 11);
                        let ph = TAU * chance(n, i, 12);
                        let speed = 1.5 + 3.5 * chance(n, i, 13);
                        let d = [sin(th) * cos(ph), cos(th).abs(), sin(th) * sin(ph)];
                        let p = add(add(at, scale(d, speed * age)), [0.0, -4.9 * age * age, 0.0]);
                        if p[1] < DECK {
                            continue;
                        }
                        let size = 0.03 + 0.06 * chance(n, i, 14);
                        let cell = if i % 5 == 0 { 1 } else { 2 };
                        fire.push(spark(p, size, n * 977 + i, k, cell));
                    }
                    // Smoke rising where it struck, slow and widening.
                    for i in 0..18u32 {
                        let a = TAU * chance(n, i, 21);
                        let r = 0.1 + 0.35 * chance(n, i, 22) * (0.3 + age);
                        let p = add(
                            at,
                            [r * cos(a), 0.15 + 0.8 * age * chance(n, i, 23), r * sin(a)],
                        );
                        let size = 0.3 + 0.9 * age * (0.5 + chance(n, i, 24));
                        let mut s = spark(p, size, n * 977 + i, 0.55 * k, 3);
                        s.rgba = [120, 112, 108, s.rgba[3]];
                        smoke.push(s);
                    }
                }
            }
        }
        if !smoke.is_empty() {
            f.sparks(
                &Sparks {
                    image: Some(GNISTA),
                    tint: [0.6, 0.55, 0.52],
                    cells: 2,
                    additive: false,
                },
                &smoke,
            )?;
        }
        if !fire.is_empty() {
            f.sparks(
                &Sparks {
                    image: Some(GNISTA),
                    tint: [10.0, 4.5, 1.3],
                    cells: 2,
                    additive: true,
                },
                &fire,
            )?;
        }
        if !blue.is_empty() {
            f.sparks(
                &Sparks {
                    image: Some(GNISTA),
                    tint: [2.5, 3.5, 11.0],
                    cells: 2,
                    additive: true,
                },
                &blue,
            )?;
        }
        for streak in &trails {
            f.trail(
                &Trail {
                    image: Some(BAND),
                    tint: [9.0, 3.6, 0.9],
                    additive: true,
                },
                streak,
            )?;
        }
        // The sword's arc through the strike: where its tip and the middle
        // of its blade were over the last moments, two bands that fade
        // behind it.
        // The blade is posed once a step, for both bands: sixteen steps
        // over the last third of a second, each the skeleton once.
        let s = t % SWING;
        if (0.5..0.98).contains(&s) {
            let steps = 16;
            let blade: Vec<Option<[V3; 2]>> = (0..steps)
                .map(|j| {
                    let c = s - j as f32 * 0.02;
                    (c >= 0.45).then(|| self.kampe.points("svärd", [HILT, TIP], c))
                })
                .collect();
            for (along, width, tint, alpha) in [
                (1.0f32, 0.07f32, [2.0f32, 2.4, 3.2], 255.0f32),
                (0.6, 0.42, [0.9, 1.2, 1.8], 110.0),
            ] {
                let mut points = Vec::with_capacity(steps);
                for j in (0..steps).rev() {
                    let Some([hilt, tip]) = blade[j] else {
                        continue;
                    };
                    let p = lerp(hilt, tip, along);
                    let new = 1.0 - j as f32 / steps as f32;
                    points.push(TrailPoint {
                        at: p,
                        width: width * (0.3 + 0.7 * new),
                        rgba: [220, 235, 255, (alpha * new * new) as u8],
                    });
                }
                if points.len() >= 2 {
                    f.trail(
                        &Trail {
                            image: Some(BAND),
                            tint,
                            additive: true,
                        },
                        &points,
                    )?;
                }
            }
        }
        Ok(())
    }
}

/// A spark at `at`, `size` across, its alpha `fade` (0–1), turned by its
/// number `i` and in `cell` of the sparks' image: cell 0 a soft glow, 1 a
/// glint, 2 a hot dot, 3 a puff of smoke (`res/bilder.py`).
fn spark(at: V3, size: f32, i: u32, fade: f32, cell: u32) -> Spark {
    Spark {
        at,
        size,
        rgba: [255, 255, 255, (255.0 * fade.clamp(0.0, 1.0)) as u8],
        cell: cell as u8,
        turn: (chance(i, 31, 7) * 65_535.0) as u16,
    }
}
