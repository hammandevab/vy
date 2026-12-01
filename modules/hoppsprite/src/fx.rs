//! What flies: the dust under the figure's feet, the sparks of a coin, of
//! the spring and of the platforms' flames, the paper at the beacon, and
//! the motes in the air.
//!
//! The specks are the one part of the picture that has a state of its
//! own. It moves with the frames' `dt_ms` and draws its chances from a
//! number that starts the same in every game, so the same keys in the
//! same frames still give the same display lists (SPEC-2.1.5). The motes
//! have none: where each one is, is worked out from the game's clock.

use crate::gfx::{solid, Pen, Rgb};
use crate::view::{hash, swing, V3};
use vy_sdk::math::floor;
use vy_sdk::prelude::*;

/// Most specks in the air at once; a new one takes the place of the
/// oldest.
pub const MOST: usize = 192;

const DUST: [Rgb; 2] = [(0xF4, 0xF6, 0xFF), (0xD9, 0xF2, 0xE6)];
/// The colours of a coin's sparks; a test looks for the first two.
pub const GOLD: [Rgb; 3] = [(0xFF, 0xC9, 0x3C), (0xFF, 0xE9, 0x9C), (0xFF, 0xFF, 0xFF)];
const PINK: [Rgb; 3] = [(0xFF, 0x6F, 0xA3), (0xFF, 0xD1, 0xE1), (0xFF, 0xFF, 0xFF)];
const COLD: [Rgb; 3] = [(0xBF, 0xE6, 0xFF), (0xFF, 0xFF, 0xFF), (0x8F, 0xD3, 0xFF)];
const FIRE: [Rgb; 2] = [(0xFF, 0x9A, 0x3C), (0xFF, 0xE9, 0x9C)];
const PAPER: [Rgb; 6] = [
    (0xFF, 0x6F, 0xA3),
    (0xFF, 0xC9, 0x3C),
    (0x6E, 0xD3, 0xA8),
    (0xFF, 0xFF, 0xFF),
    (0xFF, 0xB4, 0x54),
    (0xC9, 0xB8, 0xFF),
];
const POP: [Rgb; 3] = [(0xFF, 0xFF, 0xFF), (0xFF, 0xE9, 0x9C), (0xFF, 0xB4, 0x54)];
const RED: [Rgb; 3] = [(0xFF, 0x4D, 0x6A), (0xFF, 0xB0, 0xBE), (0xFF, 0xFF, 0xFF)];
/// The colours of the motes in the air; the first is theirs alone, and a
/// test looks for it.
pub const MOTE: [Rgb; 2] = [(0xFF, 0xFB, 0xE0), (0xFF, 0xFF, 0xFF)];

/// One speck.
#[derive(Clone, Copy)]
struct Speck {
    pos: V3,
    vel: V3,
    /// Milliseconds it has left, and had from the start.
    left: i32,
    span: i32,
    /// Its size in the world.
    size: f32,
    color: Rgb,
    /// How hard it falls and how much the air slows it.
    fall: f32,
    drag: f32,
}

const NONE: Speck = Speck {
    pos: [0.0; 3],
    vel: [0.0; 3],
    left: 0,
    span: 1,
    size: 0.0,
    color: (0, 0, 0),
    fall: 0.0,
    drag: 0.0,
};

/// A kind of burst: how many specks at level 3, how fast they leave
/// sideways and upwards, their size, how long they live, how they fall.
struct Burst {
    count: u32,
    out: f32,
    up: f32,
    size: f32,
    life_ms: i32,
    fall: f32,
    drag: f32,
}

/// The specks in the air.
#[derive(Clone)]
pub struct Fx {
    specks: [Speck; MOST],
    next: usize,
    seed: u32,
    /// Time since the last dust under the feet and the last sparks of
    /// the flames.
    dust_ms: i32,
    flame_ms: i32,
}

impl Fx {
    /// No specks.
    pub fn new() -> Self {
        Self {
            specks: [NONE; MOST],
            next: 0,
            seed: 0x2545_F491,
            dust_ms: 0,
            flame_ms: 0,
        }
    }

    /// The next number drawn by chance, from 0 up to 1.
    fn roll(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / 16_777_216.0
    }

    /// How many specks are in the air.
    #[cfg(test)]
    pub fn live(&self) -> usize {
        self.specks.iter().filter(|s| s.left > 0).count()
    }

    /// `count` of a burst at level `q`: none at 1, half at 2, more at 4
    /// and 5.
    fn scaled(count: u32, q: u8) -> u32 {
        match q {
            0 | 1 => 0,
            2 => count.div_ceil(2),
            3 => count,
            4 => count * 3 / 2,
            _ => count * 2,
        }
    }

    fn burst(&mut self, at: V3, kind: &Burst, colors: &[Rgb], q: u8) {
        for _ in 0..Self::scaled(kind.count, q) {
            // A way out, evenly over the square around; near enough to
            // round for dust.
            let (a, b) = (self.roll() * 2.0 - 1.0, self.roll() * 2.0 - 1.0);
            let speed = kind.out * (0.4 + 0.6 * self.roll());
            let life = (kind.life_ms as f32 * (0.6 + 0.4 * self.roll())) as i32;
            let color = colors[(self.roll() * colors.len() as f32) as usize % colors.len()];
            self.specks[self.next] = Speck {
                pos: [at[0] + a * 0.12, at[1], at[2] + b * 0.12],
                vel: [a * speed, kind.up * (0.5 + 0.5 * self.roll()), b * speed],
                left: life,
                span: life,
                size: kind.size * (0.7 + 0.6 * self.roll()),
                color,
                fall: kind.fall,
                drag: kind.drag,
            };
            self.next = (self.next + 1) % MOST;
        }
    }

    /// Dust where the figure left the ground or came down on it; `hard`
    /// is how fast it fell, 0 to 1.
    pub fn puff(&mut self, at: V3, hard: f32, q: u8) {
        let kind = Burst {
            count: 5 + (hard * 7.0) as u32,
            out: 1.3 + 1.6 * hard,
            up: 0.7,
            size: 0.085,
            life_ms: 420,
            fall: 1.5,
            drag: 3.0,
        };
        self.burst(at, &kind, &DUST, q);
    }

    /// The sparks of a coin that was taken.
    pub fn coin(&mut self, at: V3, q: u8) {
        let kind = Burst {
            count: 12,
            out: 2.4,
            up: 3.4,
            size: 0.075,
            life_ms: 620,
            fall: 9.0,
            drag: 1.2,
        };
        self.burst(at, &kind, &GOLD, q);
    }

    /// The sparks of the spring as it throws.
    pub fn spring(&mut self, at: V3, q: u8) {
        let kind = Burst {
            count: 14,
            out: 2.0,
            up: 5.5,
            size: 0.08,
            life_ms: 560,
            fall: 12.0,
            drag: 0.8,
        };
        self.burst(at, &kind, &PINK, q);
    }

    /// The light the figure comes back in after a fall, and a flag that
    /// was reached.
    pub fn glow(&mut self, at: V3, q: u8) {
        let kind = Burst {
            count: 14,
            out: 1.6,
            up: 2.6,
            size: 0.08,
            life_ms: 700,
            fall: -1.0,
            drag: 1.6,
        };
        self.burst(at, &kind, &COLD, q);
    }

    /// What is left of a foe that was jumped on.
    pub fn pop(&mut self, at: V3, q: u8) {
        let kind = Burst {
            count: 16,
            out: 2.8,
            up: 2.4,
            size: 0.1,
            life_ms: 520,
            fall: 5.0,
            drag: 2.0,
        };
        self.burst(at, &kind, &POP, q);
    }

    /// The figure was hit, or a heart was picked up: red either way.
    pub fn heart(&mut self, at: V3, q: u8) {
        let kind = Burst {
            count: 12,
            out: 2.0,
            up: 3.0,
            size: 0.085,
            life_ms: 640,
            fall: 6.0,
            drag: 1.4,
        };
        self.burst(at, &kind, &RED, q);
    }

    /// Paper in every colour over the beacon.
    pub fn paper(&mut self, at: V3, q: u8) {
        let kind = Burst {
            count: 56,
            out: 2.8,
            up: 6.5,
            size: 0.1,
            life_ms: 2600,
            fall: 6.0,
            drag: 1.4,
        };
        self.burst(at, &kind, &PAPER, q);
    }

    /// Dust under the feet of a figure that runs: `dt_ms` more of it.
    pub fn run(&mut self, feet: V3, dt_ms: i32, q: u8) {
        self.dust_ms += dt_ms;
        if self.dust_ms < 90 || q < 2 {
            return;
        }
        self.dust_ms = 0;
        let kind = Burst {
            count: 1,
            out: 0.5,
            up: 0.9,
            size: 0.07,
            life_ms: 360,
            fall: 1.0,
            drag: 3.0,
        };
        self.burst(feet, &kind, &DUST, q.min(3));
    }

    /// Sparks out of the flames under the platforms that move: `dt_ms`
    /// more of them, from each place in `under`.
    pub fn flames(&mut self, under: &[V3], dt_ms: i32, q: u8) {
        self.flame_ms += dt_ms;
        if self.flame_ms < 130 || q < 3 {
            return;
        }
        self.flame_ms = 0;
        let kind = Burst {
            count: 1,
            out: 0.5,
            up: -1.8,
            size: 0.06,
            life_ms: 520,
            fall: 4.0,
            drag: 0.5,
        };
        for at in under {
            self.burst(*at, &kind, &FIRE, q.min(4));
        }
    }

    /// Let `dt_ms` pass.
    pub fn advance(&mut self, dt_ms: i32) {
        let dt_ms = dt_ms.clamp(0, 48);
        let dt = dt_ms as f32 / 1000.0;
        for s in self.specks.iter_mut().filter(|s| s.left > 0) {
            s.left -= dt_ms;
            s.vel[1] -= s.fall * dt;
            let keep = (1.0 - s.drag * dt).max(0.0);
            for k in 0..3 {
                s.vel[k] *= keep;
                s.pos[k] += s.vel[k] * dt;
            }
        }
    }

    /// Draw the specks: squares that shrink as their time runs out. They
    /// come after everything else; they are small and short-lived, and
    /// nearly always in front of what is around them.
    pub fn draw(&self, pen: &mut Pen) -> Result<(), VyError> {
        if pen.q < 2 {
            return Ok(());
        }
        for s in self.specks.iter().filter(|s| s.left > 0) {
            let size = s.size * (0.3 + 0.7 * s.left as f32 / s.span as f32);
            pen.speck(s.pos, size, 1.5, solid(s.color))?;
        }
        Ok(())
    }
}

/// `v` wrapped into 0 up to `span`.
fn wrap(v: f32, span: f32) -> f32 {
    v - span * floor(v / span)
}

/// The motes in the air around `middle`, the place the eye follows: each
/// has its place in a box that repeats in every direction, drifts with
/// the wind and rises and sinks.
pub fn motes(pen: &mut Pen, middle: V3, clock_ms: i32) -> Result<(), VyError> {
    const SPAN: V3 = [18.0, 6.0, 24.0];
    let count: u32 = match pen.q {
        3 => 24,
        4 => 60,
        5 => 140,
        _ => return Ok(()),
    };
    let t = clock_ms as f32 / 1000.0;
    let low = [middle[0] - 9.0, middle[1] + 0.2, middle[2] - 3.0];
    for k in 0..count {
        if !pen.room() {
            return Ok(());
        }
        let n = hash(k.wrapping_mul(0x9E37_79B1).wrapping_add(17));
        let part = |shift: u32| (n >> shift & 0x3FF) as f32 / 1024.0;
        let home = [
            part(0) * SPAN[0] + t * (0.25 + 0.2 * part(10)),
            part(10) * SPAN[1] + 0.2 * swing(clock_ms.wrapping_add((n >> 12 & 0xFFF) as i32), 3100),
            part(20) * SPAN[2],
        ];
        let p = [
            low[0] + wrap(home[0] - low[0], SPAN[0]),
            low[1] + wrap(home[1] - low[1], SPAN[1]),
            low[2] + wrap(home[2] - low[2], SPAN[2]),
        ];
        pen.speck(p, 0.045, 1.5, solid(MOTE[(n & 1) as usize]))?;
    }
    Ok(())
}
