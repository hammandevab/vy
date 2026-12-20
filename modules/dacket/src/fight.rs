//! The two who fight on the deck: a swordsman near the eye and a mage at
//! the mast, figures made in a 3D program's way (`res/figurer.py`, glTF
//! 2.0) and brought in by `vy-dev import` (`res/*.vyt`). Their skeletons
//! are posed here, in the page, from their clips at the frame's time, and
//! the client bends them (`BEND`, ABI 1.9, SPEC bilaga L).
//!
//! The mage throws a fireball every cycle of its clip; sparks trail it and
//! burst where it lands; the sword leaves a pale arc through its swing.
//! All of it is laid as `GLASS` that adds its light, with a point light at
//! the fire (SPEC bilaga H). Every spark's way is a hash of its number:
//! the same time gives the same frame.

use alloc::vec::Vec;
use vy_sdk::asset::{Asset, Pose};
use vy_sdk::m3::{Glass, Light, Mesh, ModelId};
use vy_sdk::prelude::*;

use crate::geo::*;
use crate::world::DECK;

static KAMPE: &[u8] = include_bytes!("../res/kampe.vyt");
static MAGIKER: &[u8] = include_bytes!("../res/magiker.vyt");

/// The swordsman's swing and the mage's throw, in seconds.
pub(crate) const SWING: f32 = 1.4;
pub(crate) const THROW: f32 = 1.6;
/// When in its clip the mage lets the fire go, and how long it flies.
const RELEASE: f32 = 0.9;
const FLIGHT: f32 = 0.75;
/// How long the burst where it lands lasts.
const BURST: f32 = 0.6;
/// Where the sword's blade starts and ends in the sword's own space.
const HILT: V3 = [0.0, -0.05, 0.1];
const TIP: V3 = [0.0, -0.05, 0.86];

/// One figure: its asset, its uploaded parts, its clip and where it
/// stands.
pub(crate) struct Figure {
    asset: Asset<'static>,
    ids: Vec<ModelId>,
    clip: usize,
    at: M34,
}

impl Figure {
    /// The swordsman near the eye, facing the mast.
    pub(crate) fn kampe() -> Result<Self, VyError> {
        Figure::new(KAMPE, "Hugg", place([0.9, DECK, 1.2], -0.2))
    }

    /// The mage by the mast, facing him.
    pub(crate) fn magiker() -> Result<Self, VyError> {
        Figure::new(MAGIKER, "Kast", place([-1.5, DECK, 5.4], PI + 0.45))
    }

    fn new(bytes: &'static [u8], clip: &str, at: M34) -> Result<Self, VyError> {
        let asset = Asset::parse(bytes).map_err(|_| VyError::Arg)?;
        let ids = asset.upload()?;
        let clip = asset.clip(clip).ok_or(VyError::Arg)?;
        Ok(Figure {
            asset,
            ids,
            clip,
            at,
        })
    }

    /// Every node in the asset's space at clip time `t`.
    fn world(&self, t: f32) -> Vec<M34> {
        let mut pose: Pose = self.asset.rest();
        self.asset.sample(self.clip, t, &mut pose);
        self.asset.world(&pose)
    }

    /// A point in node `name`'s space, in the world, at clip time `t`.
    fn point(&self, name: &str, p: V3, t: f32) -> V3 {
        let world = self.world(t);
        let node = self.asset.node(name).unwrap_or(0);
        apply(&mul(&self.at, &world[node]), p)
    }

    fn material(part: &vy_sdk::asset::Part<'_>, m: M34) -> Mesh {
        let mut mesh = Mesh::new(m);
        mesh.tint = part.tint;
        mesh.gloss = part.gloss;
        mesh.unlit = part.unlit;
        mesh
    }
}

/// The fight: the two figures, and the shapes its fire is made of.
pub(crate) struct Fight {
    pub(crate) kampe: Figure,
    pub(crate) magiker: Figure,
    ball: ModelId,
    dot: ModelId,
    corner: ModelId,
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
    pub(crate) fn build(ball: ModelId, kampe: Figure, magiker: Figure) -> Result<Self, VyError> {
        let mut corner_m = vy_sdk::m3::Model::new();
        crate::geo::corner(&mut corner_m, [255; 3]);
        let corner = vy_sdk::m3::upload(&corner_m.to_bytes())?;
        // Sparks are round: an octagon, its rim darker so that the light
        // falls off towards it.
        let mut disc = vy_sdk::m3::Model::new();
        let n = [0.0, 0.0, -1.0];
        let centre = disc.vertex([0.0; 3], n, [0.5, 0.5], [255; 3]).unwrap_or(0);
        for k in 0..8u16 {
            let (a, b) = (TAU * f32::from(k) / 8.0, TAU * f32::from(k + 1) / 8.0);
            let va = disc
                .vertex(
                    [0.5 * cos(a), 0.5 * sin(a), 0.0],
                    n,
                    [0.0, 0.0],
                    [70, 50, 40],
                )
                .unwrap_or(0);
            let vb = disc
                .vertex(
                    [0.5 * cos(b), 0.5 * sin(b), 0.0],
                    n,
                    [0.0, 0.0],
                    [70, 50, 40],
                )
                .unwrap_or(0);
            disc.triangle(centre, va, vb);
        }
        let dot = vy_sdk::m3::upload(&disc.to_bytes())?;
        Ok(Fight {
            kampe,
            magiker,
            ball,
            dot,
            corner,
        })
    }

    /// The rigid parts, the sword in the swordsman's hand: laid with the
    /// meshes (SPEC-D.4.2).
    pub(crate) fn meshes(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        for (fig, period) in [(&self.kampe, SWING), (&self.magiker, THROW)] {
            let world = fig.world(t % period);
            fig.asset
                .meshes(f, &fig.ids, &fig.at, &world, |_, part, m| {
                    Figure::material(part, m)
                })?;
        }
        Ok(())
    }

    /// The skinned bodies, bent by their skeletons at time `t`: laid after
    /// the reliefs and before the glass (SPEC-L.2.3).
    pub(crate) fn bends(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        for (fig, period) in [(&self.kampe, SWING), (&self.magiker, THROW)] {
            let world = fig.world(t % period);
            fig.asset
                .bends(f, &fig.ids, &fig.at, &world, |_, part, m| {
                    Figure::material(part, m)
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
                self.magiker.point("hand.L", [0.0, -0.07, 0.0], RELEASE),
                self.magiker.point("hand.R", [0.0, -0.07, 0.0], RELEASE),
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
            self.magiker.point("hand.L", [0.0, -0.07, 0.0], c),
            self.magiker.point("hand.R", [0.0, -0.07, 0.0], c),
            0.5,
        )
    }

    /// A spark facing the eye at `at`, `size` across.
    fn spark(
        &self,
        f: &mut Frame,
        at: V3,
        size: f32,
        eye: (V3, V3),
        tint: V3,
        opacity: f32,
    ) -> Result<(), VyError> {
        let (right, up) = eye;
        let m = columns(scale(right, size), scale(up, size), cross(right, up), at);
        let mut g = Glass::new(m, opacity.clamp(0.0, 1.0));
        g.additive = true;
        g.tint = tint;
        f.glass(self.dot, &g)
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
    /// arc at time `t`, for an eye whose right and up are `eye`.
    pub(crate) fn glass(&self, f: &mut Frame, t: f32, eye: (V3, V3)) -> Result<(), VyError> {
        // The fire gathering in the mage's hands, blue.
        let c = t % THROW;
        if (0.3..RELEASE).contains(&c) {
            let k = (c - 0.3) / (RELEASE - 0.3);
            let at = self.hands(c);
            self.glow(f, at, 0.06 + 0.1 * k, [2.0, 3.0, 8.0], 0.9)?;
            for i in 0..10u32 {
                let a = TAU * chance(i, 7, 1) + 6.0 * c;
                let r = 0.12 + 0.18 * chance(i, 8, 1) * (1.0 - k);
                let p = add(at, [r * cos(a), 0.2 * (chance(i, 9, 1) - 0.5), r * sin(a)]);
                self.spark(f, p, 0.035, eye, [3.0, 4.0, 12.0], k)?;
            }
        }
        for fire in self.fires(t) {
            match fire {
                Fire::Flying { n, u, from, to } => {
                    let at = arc(from, to, u);
                    self.glow(f, at, 0.13, [14.0, 6.0, 1.6], 1.0)?;
                    self.glow(f, at, 0.32, [3.0, 1.2, 0.3], 0.55)?;
                    // Sparks shed along the way, each falling from where
                    // the fire was when it left.
                    for i in 0..40u32 {
                        let shed = u - i as f32 * 0.02 / FLIGHT;
                        if shed < 0.0 {
                            break;
                        }
                        let g = i as f32 * 0.02;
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
                        let size = 0.03 + 0.04 * chance(n, i, 5);
                        self.spark(f, p, size, eye, [12.0, 5.5, 1.6], fade)?;
                    }
                }
                Fire::Burst { n, age, at } => {
                    let k = 1.0 - age / BURST;
                    self.glow(f, at, 0.12 + 0.3 * age, [3.0, 1.1, 0.25], 0.25 * k * k)?;
                    for i in 0..48u32 {
                        let th = PI * chance(n, i, 11);
                        let ph = TAU * chance(n, i, 12);
                        let speed = 2.0 + 3.0 * chance(n, i, 13);
                        let d = [sin(th) * cos(ph), cos(th).abs(), sin(th) * sin(ph)];
                        let p = add(add(at, scale(d, speed * age)), [0.0, -4.9 * age * age, 0.0]);
                        if p[1] < DECK {
                            continue;
                        }
                        self.spark(f, p, 0.04, eye, [12.0, 6.0, 2.0], k)?;
                    }
                }
            }
        }
        // The sword's arc through the strike: where its blade was over the
        // last moments, a band that fades behind it.
        let s = t % SWING;
        if (0.5..0.98).contains(&s) {
            let blade = |c: f32| {
                (
                    self.kampe.point("svärd", HILT, c),
                    self.kampe.point("svärd", TIP, c),
                )
            };
            let steps = 9;
            let mut last = blade(s);
            for j in 1..=steps {
                let c = s - j as f32 * 0.03;
                if c < 0.45 {
                    break;
                }
                let next = blade(c);
                let fade = 0.45 * (1.0 - j as f32 / (steps + 1) as f32);
                for (a, b, d) in [(last.0, last.1, next.1), (last.0, next.1, next.0)] {
                    let m = columns(
                        sub(b, a),
                        sub(d, a),
                        scale(unit(cross(sub(b, a), sub(d, a))), 0.01),
                        a,
                    );
                    let mut g = Glass::new(m, fade);
                    g.additive = true;
                    g.tint = [1.3, 1.7, 2.4];
                    f.glass(self.corner, &g)?;
                }
                last = next;
            }
        }
        Ok(())
    }
}
