//! The arena in the 3D layer (SPEC appendix D): the eye, the models and
//! what is drawn of them each frame.
//!
//! The eye looks down at the floor from behind and above, never turned:
//! up on the screen is the same way in the arena for everyone. That is
//! what lets the pointer aim: where it points on the floor is worked out
//! here, by the same numbers the layer draws with.

use crate::math::{heading, mul, shift, sized, turn_x, turn_y, M34, V3};
use crate::models;
use alloc::vec::Vec;
use vy_sdk::m3::{self, Mesh, ModelId};
use vy_sdk::prelude::*;

/// The eye's tilt: the sine and cosine of 55 degrees down.
const TILT: (f32, f32) = (0.819_152, 0.573_576);
/// How far the eye is from what it looks at when the player is in the game.
pub const NEAR_BY: f32 = 31.0;
/// And when the player only watches.
pub const FAR_OFF: f32 = 52.0;
const NEAR: f32 = 0.5;
const FAR: f32 = 400.0;
/// The height at which the pointer aims: where a figure holds its blaster.
pub const AIM_HEIGHT: f32 = 0.93;

/// A player's colour, as the 3D layer tints with it and as the page
/// writes with it.
pub const COLOURS: [(V3, Color); 10] = [
    ([1.00, 0.30, 0.27], Color::rgb(0xF0, 0x4A, 0x42)),
    ([0.28, 0.50, 1.00], Color::rgb(0x46, 0x80, 0xF5)),
    ([0.28, 0.82, 0.38], Color::rgb(0x45, 0xC8, 0x60)),
    ([1.00, 0.84, 0.22], Color::rgb(0xF2, 0xCE, 0x38)),
    ([0.70, 0.40, 1.00], Color::rgb(0xAE, 0x66, 0xF2)),
    ([1.00, 0.56, 0.18], Color::rgb(0xF2, 0x8C, 0x2E)),
    ([0.22, 0.86, 0.90], Color::rgb(0x38, 0xD2, 0xDC)),
    ([1.00, 0.48, 0.76], Color::rgb(0xF2, 0x78, 0xBE)),
    ([0.68, 0.94, 0.28], Color::rgb(0xA8, 0xE6, 0x46)),
    ([0.90, 0.90, 0.94], Color::rgb(0xE4, 0xE4, 0xEC)),
];

/// The eye as `SCENE` has it (SPEC-D.6.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub at: V3,
    pub focal: f32,
    pub centre: [f32; 2],
}

impl Eye {
    /// The eye that looks at `look` from `away`, in a window of `w` x `h`.
    pub fn over(look: V3, away: f32, w: f32, h: f32) -> Eye {
        let (s, c) = TILT;
        Eye {
            at: [look[0], look[1] + away * s, look[2] - away * c],
            // The same stretch of floor in a window of any shape, and
            // never so narrow that the sides are lost. From further off
            // the eye sees more.
            focal: 1.42 * h.min(w * 0.72),
            centre: [w / 2.0, h * 0.5],
        }
    }

    /// World to eye: tilted down about x, not turned.
    pub fn view(&self) -> M34 {
        let (s, c) = TILT;
        let e = self.at;
        [
            1.0,
            0.0,
            0.0,
            -e[0],
            0.0,
            c,
            s,
            -(c * e[1] + s * e[2]),
            0.0,
            -s,
            c,
            s * e[1] - c * e[2],
        ]
    }

    /// Where in the window the point `p` of the world is seen, if it is
    /// in front of the eye (SPEC-D.7.1).
    pub fn project(&self, p: V3) -> Option<(f32, f32)> {
        let e = crate::math::place(&self.view(), p);
        (e[2] > NEAR).then(|| {
            (
                self.centre[0] + self.focal * e[0] / e[2],
                self.centre[1] - self.focal * e[1] / e[2],
            )
        })
    }

    /// The point at height `y` that is seen at (`px`, `py`) in the
    /// window: its x and z. `None` when the eye looks over it there.
    pub fn floor(&self, px: f32, py: f32, y: f32) -> Option<(f32, f32)> {
        let (s, c) = TILT;
        let dx = (px - self.centre[0]) / self.focal;
        let dy = -(py - self.centre[1]) / self.focal;
        // The line of sight through that point of the window, in the world.
        let d = [dx, c * dy - s, s * dy + c];
        if d[1] > -1e-3 {
            return None;
        }
        let t = (y - self.at[1]) / d[1];
        Some((self.at[0] + t * d[0], self.at[2] + t * d[2]))
    }
}

/// A figure as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub slot: u8,
    pub x: f32,
    pub z: f32,
    /// The way it faces: 0 is +z, a quarter turn is +x.
    pub facing: f32,
    /// The way it goes, in metres a second.
    pub going: (f32, f32),
    pub alive: bool,
    /// It takes part in what is going on; one that only watches is not drawn.
    pub here: bool,
    pub mine: bool,
}

/// A shot as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bolt {
    pub x: f32,
    pub z: f32,
    pub facing: f32,
    pub owner: u8,
}

/// Everything the layer draws in a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub figures: Vec<Shown>,
    pub bolts: Vec<Bolt>,
    /// The ring's middle and radius, when there is one to see.
    pub ring: Option<(f32, f32, f32)>,
    /// The radius the ring is on its way to.
    pub next_ring: Option<f32>,
    /// Flashes: where, how far gone (0 to 1) and whose.
    pub flashes: Vec<(f32, f32, f32, u8)>,
    /// The page's clock, for what bobs.
    pub clock: f32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Floor = 0,
    Walls,
    Figure,
    Ball,
    Band,
    Outside,
    Mark,
}

const KEYS: [Key; 7] = [
    Key::Floor,
    Key::Walls,
    Key::Figure,
    Key::Ball,
    Key::Band,
    Key::Outside,
    Key::Mark,
];

/// The models, and what the eye looks at.
pub struct Three {
    models: [Option<ModelId>; KEYS.len()],
    pub look: V3,
    pub away: f32,
    set: bool,
}

impl Default for Three {
    fn default() -> Self {
        Self::new()
    }
}

impl Three {
    pub fn new() -> Three {
        Three {
            models: [None; KEYS.len()],
            look: [0.0, 0.0, 0.0],
            away: FAR_OFF,
            set: false,
        }
    }

    /// Work out and hand over the next model that is missing, one a
    /// frame. True once all are there.
    pub fn build(&mut self) -> Result<bool, VyError> {
        let Some(i) = self.models.iter().position(Option::is_none) else {
            return Ok(true);
        };
        let model = match KEYS[i] {
            Key::Floor => models::floor(),
            Key::Walls => models::walls(),
            Key::Figure => models::figure(),
            Key::Ball => models::ball(),
            Key::Band => models::band(),
            Key::Outside => models::washer(1.0, 3.0, 96),
            Key::Mark => models::washer(0.56, 0.74, 28),
        };
        self.models[i] = Some(m3::upload(&model.to_bytes())?);
        Ok(self.models.iter().all(Option::is_some))
    }

    /// Turn the eye's attention to `to` from `away`: at once, or a part
    /// of the way for the `dt_ms` that have passed.
    pub fn follow(&mut self, to: V3, away: f32, dt_ms: i32, at_once: bool) {
        if at_once || !self.set {
            self.look = to;
            self.away = away;
            self.set = true;
            return;
        }
        let part = (dt_ms.clamp(0, 100) as f32 / 140.0).min(1.0);
        for (at, to) in self.look.iter_mut().zip(to) {
            *at += (to - *at) * part;
        }
        self.away += (away - self.away) * part * 0.5;
    }

    pub fn eye(&self, w: f32, h: f32) -> Eye {
        Eye::over(self.look, self.away, w, h)
    }

    fn mesh(&self, f: &mut Frame, key: Key, mesh: &Mesh) -> Result<(), VyError> {
        match self.models[key as usize] {
            Some(id) => f.mesh(id, mesh),
            None => Ok(()),
        }
    }

    /// Draw the arena as `p` has it, in a window of `w` x `h`.
    pub fn draw(&self, f: &mut Frame, p: &Picture, w: f32, h: f32) -> Result<(), VyError> {
        let eye = self.eye(w, h);
        let ground = [0.17, 0.19, 0.25];
        f.scene(&m3::Scene {
            view: eye.view(),
            focal: eye.focal,
            centre: eye.centre,
            near: NEAR,
            far: FAR,
            sun_dir: [-0.5, 1.0, -0.4],
            sun: [0.80, 0.76, 0.68],
            sky: [0.50, 0.54, 0.62],
            ground: [0.38, 0.40, 0.48],
            fog: ground,
            fog_start: 60.0,
            fog_full: 260.0,
            fog_most: 0.7,
            shadow_centre: [self.look[0], 0.0, self.look[2]],
            shadow_radius: 0.9 * self.away,
            shadow_reach: 80.0,
            clear: ground,
        })?;
        let glow = |m: M34, c: V3| Mesh {
            tint: c,
            unlit: true,
            casts: false,
            receives: false,
            ..Mesh::new(m)
        };
        let still = Mesh::IDENTITY;
        self.mesh(
            f,
            Key::Floor,
            &Mesh {
                casts: false,
                ..Mesh::new(still)
            },
        )?;
        self.mesh(f, Key::Walls, &Mesh::new(still))?;

        // Outside the ring the floor is dark: flat rings, each three times
        // as wide as the one inside it, as far as the floor goes.
        if let Some((cx, cz, r)) = p.ring {
            let r = r.max(0.02);
            let mut at = r;
            for layer in 0..5 {
                if at > 120.0 {
                    break;
                }
                let dark = Mesh {
                    tint: [0.36, 0.14, 0.30],
                    casts: false,
                    ..Mesh::new(mul(
                        &shift([cx, 0.012 + 0.002 * layer as f32, cz]),
                        &sized([at, 1.0, at]),
                    ))
                };
                self.mesh(f, Key::Outside, &dark)?;
                at *= 3.0;
            }
            let pulse = 0.85 + 0.15 * crate::math::sin(p.clock / 180.0);
            self.mesh(
                f,
                Key::Band,
                &glow(
                    mul(&shift([cx, 0.0, cz]), &sized([r, 0.9, r])),
                    [1.0 * pulse, 0.25 * pulse, 0.62 * pulse],
                ),
            )?;
            if let Some(next) = p.next_ring.filter(|n| *n < r - 0.05 && *n > 0.05) {
                self.mesh(
                    f,
                    Key::Band,
                    &glow(
                        mul(&shift([cx, 0.0, cz]), &sized([next, 0.06, next])),
                        [0.95, 0.95, 1.0],
                    ),
                )?;
            }
        }

        for s in p.figures.iter().filter(|s| s.here) {
            let colour = COLOURS[s.slot as usize % COLOURS.len()].0;
            let speed = crate::math::sqrt(s.going.0 * s.going.0 + s.going.1 * s.going.1);
            let place = if s.alive {
                // It floats, bobbing, and leans the way it goes.
                let bob = 0.05 * crate::math::sin(p.clock / 210.0 + s.slot as f32 * 1.7);
                let lean = if speed > 0.1 {
                    let way = heading(s.going.0, s.going.1);
                    mul(&turn_y(way), &mul(&turn_x(0.16), &turn_y(-way)))
                } else {
                    Mesh::IDENTITY
                };
                mul(&shift([s.x, bob, s.z]), &mul(&lean, &turn_y(s.facing)))
            } else {
                // Out: on its back on the floor.
                mul(
                    &shift([s.x, 0.42, s.z]),
                    &mul(&turn_y(s.facing), &turn_x(-1.5)),
                )
            };
            let tint = if s.alive {
                colour
            } else {
                [
                    colour[0] * 0.35 + 0.12,
                    colour[1] * 0.35 + 0.12,
                    colour[2] * 0.35 + 0.12,
                ]
            };
            self.mesh(
                f,
                Key::Figure,
                &Mesh {
                    tint,
                    gloss: if s.alive { 0.35 } else { 0.0 },
                    ..Mesh::new(place)
                },
            )?;
            if s.mine && s.alive {
                self.mesh(
                    f,
                    Key::Mark,
                    &glow(shift([s.x, 0.03, s.z]), [1.0, 1.0, 1.0]),
                )?;
            }
        }

        for b in &p.bolts {
            let colour = COLOURS[b.owner as usize % COLOURS.len()].0;
            // Its owner's colour, lighter.
            let bright = [
                0.22 + colour[0] * 0.92,
                0.22 + colour[1] * 0.92,
                0.22 + colour[2] * 0.92,
            ];
            // Longer than it is wide, along its way.
            let place = mul(
                &shift([b.x, AIM_HEIGHT, b.z]),
                &mul(&turn_y(b.facing), &sized([0.11, 0.11, 0.42])),
            );
            self.mesh(f, Key::Ball, &glow(place, bright))?;
        }
        for &(x, z, gone, by) in &p.flashes {
            let colour = COLOURS[by as usize % COLOURS.len()].0;
            // A burst that swells and is gone: the layer has no
            // see-through, so it ends by shrinking to nothing.
            let size = 0.62 * crate::math::sin(core::f32::consts::PI * (0.15 + 0.85 * gone));
            self.mesh(
                f,
                Key::Ball,
                &glow(
                    mul(&shift([x, AIM_HEIGHT, z]), &sized([size, size, size])),
                    [0.5 + colour[0], 0.5 + colour[1], 0.5 + colour[2]],
                ),
            )?;
        }
        Ok(())
    }
}
