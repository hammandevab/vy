//! The sky over a place, and the light it gives: pictures the project's smithy counted, in three layers. The air and the high thin
//! clouds stand still on a bowl outside everything, the mountains far off
//! stand before it, and the clouds drift between the two.

use alloc::vec::Vec;

use super::{Block, Opening, Pack};
use vy_sdk::error::VyError;
use vy_sdk::frame::Frame;
use vy_sdk::m3::{self, Air, Glass, Look, Mesh, Model, ModelId, Scene, Shade};
use vy_sdk::math::{cos, sin};
use vy_sdk::prelude::ResourceId;
use vy_sdk::shapes::grid;
use vy_sdk::sight::Sight;
use vy_sdk::space::{place, unit, M34, TAU, V3};

/// The light of a place, counted from its sky: what the sun, the sky, the
/// ground and the haze give, and how all of it is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Towards the sun, and its colour.
    pub sun_at: V3,
    /// See `sun_at`.
    pub sun: V3,
    /// The light from above, from below, and the colour of the air far off.
    pub sky: V3,
    /// See `sky`.
    pub ground: V3,
    /// See `sky`.
    pub fog: V3,
    /// How bright the pictures of the sky are shown.
    pub bowl: f32,
    /// How the whole is exposed.
    pub exposure: f32,
    /// Where the haze begins and where it is full, metres, how much of it
    /// there is then, up to how high it is as thick as on the ground, and over
    /// how many metres more it thins.
    pub haze: [f32; 5],
    /// How fast the clouds go round, radians a second.
    pub drift: f32,
    /// How much of the sun's own shine the haze has.
    pub shine: f32,
    /// How much of the sun is seen as shafts between the trees.
    pub shafts: f32,
    /// How hard it blows: 1 is an evening by the sea.
    pub wind: f32,
    /// What is seen when the sun is down; `sun_at` is the moon then.
    pub night: Option<Night>,
}

/// The sky of a dusk or a night (`smide/natt.py`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Night {
    /// How bright the stars are, 0 to 1.
    pub stars: f32,
    /// How bright the northern lights are, 0 to 1.
    pub aurora: f32,
}

impl Default for Light {
    fn default() -> Self {
        Light {
            sun_at: [-0.6, 0.6, -0.5],
            sun: [1.6, 1.4, 1.1],
            sky: [0.3, 0.35, 0.45],
            ground: [0.2, 0.18, 0.14],
            fog: [0.5, 0.52, 0.55],
            bowl: 1.0,
            exposure: 1.4,
            haze: [40.0, 620.0, 0.9, 2.0, 12.0],
            drift: 0.0,
            shine: 0.16,
            shafts: 0.0,
            wind: 1.0,
            night: None,
        }
    }
}

impl Light {
    const NUMBERS: usize = 24;

    fn read(b: &[u8]) -> Option<Self> {
        if b.len() < 4 * Self::NUMBERS {
            return None;
        }
        let n = |k: usize| super::number(b, 4 * k);
        let three = |k: usize| [n(k), n(k + 1), n(k + 2)];
        Some(Light {
            sun_at: unit(three(0)),
            sun: three(3),
            sky: three(6),
            ground: three(9),
            fog: three(12),
            bowl: n(15),
            exposure: n(16),
            haze: [n(17), n(18), n(19), n(20), n(21)],
            drift: n(22),
            shine: n(23),
            // Two that came later: a sky without them has none and as before.
            shafts: n(24),
            wind: if b.len() < 104 { 1.0 } else { n(25) },
            night: (n(26) > 0.0).then(|| Night {
                stars: n(27).clamp(0.0, 4.0),
                aurora: n(29).clamp(0.0, 4.0),
            }),
        })
    }

    /// The scene in this light, seen through `view` ([`vy_sdk::space::look`])
    /// in a window of `size` logical pixels, `focal` as in [`Scene`]. The
    /// sharp shadows are about `middle`.
    pub fn scene(&self, view: M34, focal: f32, size: (f32, f32), middle: V3) -> Scene {
        Scene {
            view,
            focal: focal.max(1.0),
            centre: [0.5 * size.0, 0.5 * size.1],
            near: 0.12,
            far: 700.0,
            sun_dir: self.sun_at,
            sun: self.sun,
            sky: self.sky,
            ground: self.ground,
            fog: self.fog,
            fog_start: self.haze[0],
            fog_full: self.haze[1],
            fog_most: self.haze[2],
            shadow_centre: middle,
            shadow_radius: 17.0,
            shadow_reach: 60.0,
            clear: self.fog,
        }
    }

    /// How the picture is made of the light.
    pub fn look(&self) -> Look {
        Look {
            exposure: self.exposure,
            bloom: 0.2,
            bloom_from: 1.2,
            haze: self.shine,
        }
    }

    /// How light falls: soft shadows, dark corners and the shafts.
    pub fn shade(&self) -> Shade {
        Shade {
            ao_radius: 0.6,
            ao_strength: 0.6,
            soft: 2,
            sharp: 8,
            shafts: self.shafts,
        }
    }

    /// How the haze thins upwards: among the matters.
    pub fn air(&self) -> Air {
        Air {
            base: self.haze[3],
            falloff: self.haze[4],
        }
    }
}

/// The sky's pictures in the page's package.
#[derive(Clone, Copy, Debug)]
pub struct SkyImages {
    /// `himmel-0` to `himmel-5`, and `himmel-topp`.
    pub bowl: [ResourceId; SIDES + 1],
    /// `himmel-berg`.
    pub hills: ResourceId,
    /// `himmel-moln-0` to `himmel-moln-2`.
    pub clouds: [ResourceId; SIDES / 2],
    /// A soft white spot on black, for the sun's shine.
    pub glow: ResourceId,
}

/// How far off the sky is, the clouds and the sun before it. The mountains
/// are at 604 (`bergen` in `himmel.py`), and the sea may go on to 600.
const FAR: f32 = 640.0;
const CLOUDS: f32 = 626.0;
const SUN: f32 = 610.0;
/// The pictures round it, each `SIZE` points wide of which `LAP` at either
/// side show what the next one does; and the one for what is above them.
const SIDES: usize = 6;
const SIZE: f32 = 1024.0;
const LAP: f32 = 6.0;
/// The pictures' lower and upper edge, radians over the horizon, and how
/// they are closer at the horizon: as `upp` in `himmel.py` has it.
const LOW: f32 = -0.027_925;
const HIGH: f32 = 1.012_291;
const DENSE: f32 = 0.42;
/// How far down from straight up the last picture goes.
const TOP: f32 = 0.593_412;
/// How high the drifting clouds go: as `MOLN_V` in `himmel.py` has it.
const HEAP: f32 = 0.802_851;

fn towards(round: f32, up: f32) -> V3 {
    [cos(up) * sin(round), sin(up), cos(up) * cos(round)]
}

fn bowl(far: f32, across: u16, rows: u16, at: &dyn Fn(f32, f32) -> (f32, f32, [f32; 2])) -> Model {
    let mut m = Model::new();
    grid(&mut m, across, rows, |u, v| {
        let (round, up, uv) = at(u, v);
        let d = towards(round, up);
        (d.map(|v| v * far), d.map(|v| -v), uv, [255; 3])
    });
    m
}

/// Across a picture, clear of what it shares with the next.
fn within(u: f32) -> f32 {
    (LAP + u * (SIZE - 2.0 * LAP)) / SIZE
}

/// One side of the bowl, or with `SIDES` its top.
fn piece(k: usize) -> Model {
    if k == SIDES {
        return bowl(FAR, 48, 8, &|u, v| {
            let (round, r) = (TAU * u, v);
            let at = [0.5 + 0.496 * r * sin(round), 0.5 - 0.496 * r * cos(round)];
            (round, 0.25 * TAU - TOP * 0.992 * r, at)
        });
    }
    bowl(FAR, 12, 28, &|u, v| {
        let v = 0.003 + 0.994 * v;
        let up = LOW + (HIGH - LOW) * (DENSE * v + (1.0 - DENSE) * v * v);
        (
            TAU * (k as f32 + u) / SIDES as f32,
            up,
            [within(u), 1.0 - v],
        )
    })
}

/// The clouds of one side: two sides share a picture, one above the other.
fn heap(k: usize) -> Model {
    bowl(CLOUDS, 10, 12, &|u, v| {
        let v = 0.004 + 0.992 * v;
        let up = HEAP * (0.55 * v + 0.45 * v * v);
        let row = (k % 2) as f32;
        (
            TAU * (k as f32 + u) / SIDES as f32,
            up,
            [within(u), 0.5 * (row + 1.0 - v)],
        )
    })
}

/// A square that faces the middle from where the sun is, and a larger one
/// that shines less round it.
fn face(d: V3) -> Model {
    let mut m = Model::new();
    let side = unit([d[2], 0.0, -d[0]]);
    let up = vy_sdk::space::cross(d, side);
    for wide in [11.0, 90.0] {
        grid(&mut m, 1, 1, |u, v| {
            let (x, y) = (wide * (2.0 * u - 1.0), wide * (2.0 * v - 1.0));
            let p = [0, 1, 2].map(|k| SUN * d[k] + x * side[k] + y * up[k]);
            let much = if wide < 20.0 { 255 } else { 26 };
            (p, d.map(|v| -v), [u, v], [much; 3])
        });
    }
    m
}

/// The moon, a square that faces the middle with its picture, and one with its
/// shine round it. The pictures are cells of `vader.webp`.
fn moon(d: V3, which: usize) -> Model {
    let mut m = Model::new();
    let side = unit([d[2], 0.0, -d[0]]);
    let up = vy_sdk::space::cross(d, side);
    let (wide, cell) = [(8.6, super::weather::MOON), (70.0, super::weather::SPOT)][which];
    let [left, top] = super::weather::corner(cell);
    grid(&mut m, 1, 1, |u, v| {
        let (x, y) = (wide * (2.0 * u - 1.0), wide * (1.0 - 2.0 * v));
        let p = [0, 1, 2].map(|k| SUN * d[k] + x * side[k] + y * up[k]);
        let uv = [left + 0.25 * u, top + 0.25 * v];
        (p, d.map(|v| -v), uv, [255; 3])
    });
    m
}

/// How many ways each curtain of northern lights has to hang: the page glides
/// from one to the next (`MONSTER` in `smide/natt.py`).
const HANGS: usize = 4;

/// How much of its way `k` a curtain hangs in at `turn` of its round: two of
/// them share it, and together they are as bright all the time.
fn hang(turn: f32, k: usize) -> f32 {
    let c = vy_sdk::math::cos(TAU * (turn - k as f32 / HANGS as f32));
    c.max(0.0) * c.max(0.0)
}

/// The sky, out of `himmel.bin` and its pictures.
#[derive(Default)]
pub struct Sky {
    light: Light,
    pack: Pack,
    opening: Opening,
    bowl: Vec<ModelId>,
    clouds: Vec<ModelId>,
    hills: Vec<(ModelId, Block)>,
    sun: Option<ModelId>,
    /// A night's: the moon and its shine, the stars in groups that twinkle each
    /// on its own, and each curtain in all its ways to hang.
    moon: Vec<ModelId>,
    stars: Vec<ModelId>,
    curtains: Vec<ModelId>,
    weather: Option<ResourceId>,
}

impl Sky {
    /// The sky in `bytes`, the package's `himmel.bin`: its light is there at
    /// once, and the rest after a few [`Sky::builds`].
    pub fn new(bytes: Vec<u8>) -> Result<Self, VyError> {
        let pack = Pack::new(bytes);
        let light = pack.get(0).and_then(|(_, b)| Light::read(b));
        Ok(Sky {
            light: light.ok_or(VyError::Resource)?,
            pack,
            ..Self::default()
        })
    }

    /// The picture of what is in the air (`vader.webp`), for a night's moon.
    pub fn weather(&mut self, image: ResourceId) {
        self.weather = Some(image);
    }

    /// The light it gives.
    pub fn light(&self) -> &Light {
        &self.light
    }

    /// The next piece of it, one a frame; true when all of it is there.
    pub fn builds(&mut self) -> Result<bool, VyError> {
        let up = |m: Model| m3::upload(&m.to_bytes());
        if self.bowl.len() <= SIDES {
            self.bowl.push(up(piece(self.bowl.len()))?);
        } else if self.clouds.len() < SIDES {
            self.clouds.push(up(heap(self.clouds.len()))?);
        } else if self.light.night.is_none() && self.sun.is_none() {
            self.sun = Some(up(face(self.light.sun_at))?);
        } else if self.light.night.is_some() && self.moon.len() < 2 {
            self.moon
                .push(up(moon(self.light.sun_at, self.moon.len()))?);
        } else if let Some((sort, b)) = self
            .pack
            .get(1 + self.hills.len() + self.stars.len() + self.curtains.len())
        {
            if let Some(((id, _), block)) = self.opening.goes_on(b)? {
                match sort {
                    2 => self.stars.push(id),
                    3 => self.curtains.push(id),
                    _ => self.hills.push((id, block)),
                }
            }
        } else {
            self.pack = Pack::default();
            return Ok(true);
        }
        Ok(false)
    }

    /// The air, and the mountains that are seen: among the meshes.
    pub fn meshes(&self, f: &mut Frame, sight: &Sight, images: &SkyImages) -> Result<(), VyError> {
        let mut mesh = Mesh::new(place([0.0; 3], 0.0));
        (mesh.casts, mesh.receives, mesh.unlit) = (false, false, true);
        // The pictures hold half of the light, to have room for the sun's.
        mesh.tint = [self.light.bowl; 3];
        let seen = self.hills.iter().filter(|h| sight.sees_block(&h.1));
        let hills = seen.map(|h| (&h.0, images.hills));
        for (id, image) in self.bowl.iter().zip(images.bowl).chain(hills) {
            mesh.image = Some(image);
            f.mesh(*id, &mesh)?;
        }
        Ok(())
    }

    /// What shines at night, at `now` seconds, behind the clouds.
    fn shines(&self, f: &mut Frame, night: Night, now: f32) -> Result<(), VyError> {
        let mut glass = Glass::new(place([0.0; 3], 0.0), 1.0);
        (glass.additive, glass.image) = (true, self.weather);
        for (k, id) in self.stars.iter().enumerate() {
            let k = k as f32;
            let twinkle = 0.86 + 0.14 * sin((1.7 + 0.6 * k) * now + 2.1 * k);
            glass.tint = [1.5 * night.stars * twinkle; 3];
            f.glass(*id, &glass)?;
        }
        // The disc is bright but not white, or nothing is seen on it.
        let shine = [[0.95, 0.97, 1.0], [0.035, 0.045, 0.06]];
        for (id, tint) in self.moon.iter().zip(shine) {
            glass.tint = tint;
            f.glass(*id, &glass)?;
        }
        glass.image = None;
        for (k, id) in self.curtains.iter().enumerate() {
            let which = (k / HANGS) as f32;
            let much = hang(0.021 * now + 0.37 * which, k % HANGS);
            if much < 0.004 {
                continue;
            }
            let breath = 0.82 + 0.18 * sin(0.23 * now + 2.4 * which);
            glass.tint = [0.20 * night.aurora * much * breath; 3];
            f.glass(*id, &glass)?;
        }
        Ok(())
    }

    /// The clouds at `now` seconds, and the sun: the first of the glass.
    pub fn glass(&self, f: &mut Frame, images: &SkyImages, now: f32) -> Result<(), VyError> {
        if let Some(night) = self.light.night {
            self.shines(f, night, now)?;
        }
        let mut glass = Glass::new(place([0.0; 3], (self.light.drift * now) % TAU), 1.0);
        glass.tint = [self.light.bowl; 3];
        for (k, id) in self.clouds.iter().enumerate() {
            glass.image = Some(images.clouds[k / 2]);
            f.glass(*id, &glass)?;
        }
        let Some(id) = self.sun else { return Ok(()) };
        let mut glass = Glass::new(place([0.0; 3], 0.0), 1.0);
        (glass.additive, glass.image) = (true, Some(images.glow));
        let sun = self.light.sun;
        let most = sun.iter().fold(0.01f32, |a, b| a.max(*b));
        glass.tint = sun.map(|c| 26.0 * (0.35 + 0.65 * c / most));
        f.glass(id, &glass)
    }
}
