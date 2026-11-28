//! What moves in the world: the figure, the coins and the beacon.

use crate::course::Course;
use crate::gfx::{fog, glass, lit, mix, solid, Pen, Rgb, BACK, BOTTOM, FRONT, RING16, RING8};
use crate::view::{turn, wave, Aabb, V3};
use crate::world::World;
use vy_sdk::prelude::*;

const BODY: Rgb = (0x19, 0xA7, 0xA0);
const BELT: Rgb = (0x12, 0x7E, 0x80);
const HEAD: Rgb = (0xFF, 0xF3, 0xD6);
const FOOT: Rgb = (0xF2, 0x6B, 0x3A);
const PACK: Rgb = (0xFF, 0xB4, 0x54);
const DARK: Rgb = (0x1B, 0x1B, 0x2F);
/// The colour of the eyes and of the antenna; a test looks for it.
pub const EYE: Color = solid(DARK);
const EYE_LIT: Rgb = (0x8A, 0xF7, 0xE8);
const GOLD: Rgb = (0xFF, 0xC9, 0x3C);
const GOLD_RIM: Rgb = (0xE0, 0xA1, 0x00);
const GOLD_DARK: Rgb = (0xB4, 0x7C, 0x00);
const GOLD_LIGHT: Rgb = (0xFF, 0xE9, 0x9C);
const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
const PEDESTAL: Rgb = (0x6E, 0x5B, 0xB8);

/// Towards the light: up, to the left and towards the eye. Unit length.
const LIGHT: V3 = [-0.399_5, 0.799_0, -0.449_4];
const AMBIENT: f32 = 0.52;
const DIRECT: f32 = 0.48;
/// The way each face of a box looks, in the order of [`FACES`].
const OUT: [V3; 6] = [
    [1.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, -1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
];

/// The box of coin `i`.
pub fn coin_box(course: &Course, i: usize) -> Aabb {
    let c = course.coins[i];
    Aabb {
        min: [c[0] - 0.3, c[1] - 0.4, c[2] - 0.1],
        max: [c[0] + 0.3, c[1] + 0.4, c[2] + 0.1],
    }
}

/// The box of the beacon.
pub fn beacon_box(course: &Course) -> Aabb {
    let g = &course.slabs[course.goal];
    Aabb {
        min: [g.x - 0.48, g.top, g.z - 0.48],
        max: [g.x + 0.48, g.top + 2.3, g.z + 0.48],
    }
}

/// A coin: a disc that turns, with an edge that shows as it does, a
/// little up and down.
pub fn coin(pen: &mut Pen, at: V3, i: usize, clock_ms: i32) -> Result<(), VyError> {
    let spin = clock_ms.wrapping_add(i as i32 * 137);
    let c = at;
    let bob = (wave(spin, 1600) - 0.5) * 0.16;
    let Some((x, y, depth)) = pen.point([c[0], c[1] + bob, c[2]]) else {
        return Ok(());
    };
    let r = 0.27 * pen.px(depth);
    let (cos, sin) = turn(spin, 2200);
    let wide = cos.abs().max(0.14);
    // Sixteen corners where eight would show.
    let ring: &[(f32, f32)] = if pen.q >= 4 && 0.27 * pen.fine(depth) >= 16.0 {
        &RING16
    } else {
        &RING8
    };
    if pen.q >= 4 {
        pen.round((x, y), r * 1.7, r * 1.7, &RING8, glass(GOLD_LIGHT, 0x36))?;
    }
    // The edge is seen on the side that is turned away.
    let thick = 0.2 * r * sin.abs();
    if pen.q >= 3 && thick > 0.5 {
        let side = if cos * sin > 0.0 { thick } else { -thick };
        pen.round(
            (x - side, y),
            r * wide,
            r,
            ring,
            solid(fog(GOLD_DARK, depth)),
        )?;
    }
    pen.round((x, y), r * wide, r, ring, solid(fog(GOLD_RIM, depth)))?;
    pen.round(
        (x, y),
        r * wide * 0.76,
        r * 0.76,
        ring,
        solid(fog(GOLD, depth)),
    )?;
    if pen.q >= 2 {
        let (a, b) = (0.3 * r * wide, 0.42 * r);
        pen.poly(
            &[(x, y - b), (x + a, y), (x, y + b), (x - a, y)],
            solid(fog(GOLD_LIGHT, depth)),
            0.0,
        )?;
    }
    if pen.q >= 3 {
        // A glint when its face is towards the eye.
        let shine = (wide - 0.8) / 0.2;
        if shine > 0.0 {
            let s = r * 0.42 * shine;
            let (gx, gy) = (x + 0.42 * r * wide, y - 0.5 * r);
            pen.rect(gx - s, gy - 0.75, 2.0 * s, 1.5, solid(WHITE))?;
            pen.rect(gx - 0.75, gy - s, 1.5, 2.0 * s, solid(WHITE))?;
        }
    }
    Ok(())
}

/// A body made of boxes that stands at `base` and faces `face`.
struct Limbs<'p, 'f> {
    pen: &'p mut Pen<'f>,
    base: V3,
    face: (f32, f32),
}

impl Limbs<'_, '_> {
    /// A place given in the body's own space, x to its right and z the
    /// way it faces, in the world.
    fn place(&self, l: V3) -> V3 {
        let (fx, fz) = self.face;
        [
            self.base[0] + l[0] * fz + l[2] * fx,
            self.base[1] + l[1],
            self.base[2] + l[2] * fz - l[0] * fx,
        ]
    }

    /// A box around `middle`, `half` its sizes, in the body's space: the
    /// faces the eye is on the outside of, lit by where they look. A bit
    /// for each face that was drawn, in the order of [`crate::gfx::FACES`].
    fn part(&mut self, middle: V3, half: V3, tint: Rgb) -> Result<u8, VyError> {
        let mut corners = [[0.0f32; 3]; 8];
        for (n, corner) in corners.iter_mut().enumerate() {
            let sign = |bit: usize| if n >> bit & 1 == 1 { 1.0 } else { -1.0 };
            *corner = self.place([
                middle[0] + sign(0) * half[0],
                middle[1] + sign(1) * half[1],
                middle[2] + sign(2) * half[2],
            ]);
        }
        let depth = self.pen.depth(self.place(middle));
        let (fx, fz) = self.face;
        let light = OUT.map(|o| {
            let out = [o[0] * fz + o[2] * fx, o[1], o[2] * fz - o[0] * fx];
            let towards = out[0] * LIGHT[0] + out[1] * LIGHT[1] + out[2] * LIGHT[2];
            AMBIENT + DIRECT * towards.max(0.0)
        });
        self.pen.hexa(&corners, tint, &light, depth, 0)
    }

    /// A flat mark on the body: its corners in the body's space.
    fn mark(&mut self, at: [V3; 4], color: Color) -> Result<(), VyError> {
        let at = at.map(|l| self.place(l));
        self.pen.flat(&at, color, 0.0)
    }
}

/// The figure: two feet, a body with arms and something on its back, a
/// head with a face and an antenna.
pub fn figure(pen: &mut Pen, world: &World) -> Result<(), VyError> {
    let q = pen.q;
    let clock = world.clock_ms;
    let tall = world.squash;
    let wide = 1.0 + (1.0 - tall) * 0.5;
    // The feet swing while it runs and are tucked in while it is in the
    // air; the arms go the other way, and up in the air.
    let grounded = world.ground.is_some();
    let (swing, lift) = if grounded {
        let speed2 = world.vel[0] * world.vel[0] + world.vel[2] * world.vel[2];
        let stride = if speed2 > 0.25 {
            (wave((world.stride * 1000.0) as i32, 1000) - 0.5) * 0.36
        } else {
            0.0
        };
        (stride, 0.0)
    } else {
        (-0.06, 0.07)
    };
    let foot = [0.085 * wide, 0.07, 0.13];
    let body_y = 0.14 + 0.19 * tall;
    let arm = [0.05, 0.12 * tall, 0.06];
    let arm_x = 0.24 * wide + 0.055;
    let arm_y = body_y + 0.02 + if grounded { 0.0 } else { 0.1 };
    // The parts that can cover each other, with what they carry on the
    // back last: it shows which way the figure faces when it is seen
    // from behind, which is most of the time.
    let mut parts = [
        ([-0.13 * wide, 0.07 + lift, swing], foot, FOOT),
        ([0.13 * wide, 0.07 + lift, -swing], foot, FOOT),
        (
            [0.0, body_y, 0.0],
            [0.24 * wide, 0.19 * tall, 0.2 * wide],
            BODY,
        ),
        (
            [0.0, 0.14 + 0.22 * tall, -0.2 * wide - 0.06],
            [0.15 * wide, 0.13 * tall, 0.06],
            PACK,
        ),
        ([-arm_x, arm_y, -swing * 0.8], arm, BODY),
        ([arm_x, arm_y, swing * 0.8], arm, BODY),
    ];
    let count = if q >= 2 { 6 } else { 4 };
    let mut limbs = Limbs {
        pen,
        base: world.pos,
        face: world.face,
    };
    // The furthest first.
    let mut keys = parts.map(|(m, _, _)| limbs.pen.depth(limbs.place(m)));
    for a in 0..count {
        for b in a + 1..count {
            if keys[b] > keys[a] {
                keys.swap(a, b);
                parts.swap(a, b);
            }
        }
    }
    for (middle, half, tint) in &parts[..count] {
        let drawn = limbs.part(*middle, *half, *tint)?;
        if *tint == BODY && half[0] > 0.1 && q >= 3 {
            // A belt around the body, on the sides that are seen.
            let (hx, hz) = (half[0] + 0.004, half[2] + 0.004);
            let (lo, hi) = (middle[1] - 0.05 * tall, middle[1] + 0.01 * tall);
            let belt = solid(BELT);
            if drawn >> BACK & 1 == 1 {
                limbs.mark(
                    [[-hx, lo, hz], [hx, lo, hz], [hx, hi, hz], [-hx, hi, hz]],
                    belt,
                )?;
            }
            if drawn & 1 == 1 {
                limbs.mark(
                    [[hx, lo, -hz], [hx, lo, hz], [hx, hi, hz], [hx, hi, -hz]],
                    belt,
                )?;
            }
            if drawn >> 1 & 1 == 1 {
                limbs.mark(
                    [[-hx, lo, -hz], [-hx, lo, hz], [-hx, hi, hz], [-hx, hi, -hz]],
                    belt,
                )?;
            }
        }
        if *tint == PACK && q >= 3 && drawn >> FRONT & 1 == 1 {
            // A lamp on its back that beats.
            let z = middle[2] - half[2] - 0.004;
            let (y, r) = (middle[1] + 0.03, 0.045);
            let glow = mix(FOOT, GOLD_LIGHT, wave(clock, 700));
            limbs.mark(
                [[-r, y - r, z], [r, y - r, z], [r, y + r, z], [-r, y + r, z]],
                solid(glow),
            )?;
        }
    }
    let head_y = 0.14 + 0.38 * tall + 0.18;
    let head = [0.21 * wide, 0.18, 0.2 * wide];
    let seen = limbs.part([0.0, head_y, 0.0], head, HEAD)?;
    if seen >> BACK & 1 == 1 {
        let z = head[2] + 0.004;
        if q >= 3 {
            // A dark glass with two lit eyes that blink now and then.
            let (gx, lo, hi) = (0.16 * wide, head_y - 0.07, head_y + 0.11);
            limbs.mark([[-gx, lo, z], [gx, lo, z], [gx, hi, z], [-gx, hi, z]], EYE)?;
            let open = if clock.rem_euclid(3400) < 130 {
                0.012
            } else {
                0.05
            };
            for side in [-1.0f32, 1.0] {
                let x = side * 0.08 * wide;
                let (z, y) = (z + 0.003, head_y + 0.025);
                limbs.mark(
                    [
                        [x - 0.032, y - open, z],
                        [x + 0.032, y - open, z],
                        [x + 0.032, y + open, z],
                        [x - 0.032, y + open, z],
                    ],
                    solid(EYE_LIT),
                )?;
            }
        } else {
            for side in [-1.0f32, 1.0] {
                let x = side * 0.09 * wide;
                limbs.mark(
                    [
                        [x - 0.035, head_y - 0.03, z],
                        [x + 0.035, head_y - 0.03, z],
                        [x + 0.035, head_y + 0.09, z],
                        [x - 0.035, head_y + 0.09, z],
                    ],
                    EYE,
                )?;
            }
        }
    }
    let root = limbs.place([0.0, head_y + head[1], 0.0]);
    let tip = limbs.place([0.0, head_y + head[1] + 0.2, -0.05]);
    if let (Some(a), Some(b)) = (limbs.pen.point(root), limbs.pen.point(tip)) {
        limbs.pen.line(&[(a.0, a.1), (b.0, b.1)], EYE, 2.0)?;
        let r = 0.055 * limbs.pen.px(b.2);
        if q >= 4 {
            let beat = 1.5 + 0.5 * wave(clock, 900);
            limbs.pen.round(
                (b.0, b.1),
                r * beat,
                r * beat,
                &RING8,
                glass(GOLD_LIGHT, 0x50),
            )?;
        }
        let knob = [
            (b.0, b.1 - r),
            (b.0 + r, b.1),
            (b.0, b.1 + r),
            (b.0 - r, b.1),
        ];
        limbs.pen.poly(&knob, solid(fog(GOLD, b.2)), 0.0)?;
    }
    Ok(())
}

/// The beacon on the last island: two steps and over them a gem with
/// eight sides that turns, in its light.
pub fn beacon(pen: &mut Pen, world: &World) -> Result<(), VyError> {
    let g = &world.course.slabs[world.course.goal];
    let (x, y, z) = (g.x, g.top, g.z);
    let clock = world.clock_ms;
    let depth = pen.depth([x, y + 1.0, z]);
    pen.block(
        [x - 0.46, y, z - 0.46],
        [x + 0.46, y + 0.16, z + 0.46],
        PEDESTAL,
        depth,
        1 << BOTTOM,
    )?;
    pen.block(
        [x - 0.32, y + 0.16, z - 0.32],
        [x + 0.32, y + 0.42, z + 0.32],
        lit(PEDESTAL, 1.18),
        depth,
        1 << BOTTOM,
    )?;
    let bob = (wave(clock, 2200) - 0.5) * 0.24;
    let c = [x, y + 1.45 + bob, z];
    let Some((sx, sy, far)) = pen.point(c) else {
        return Ok(());
    };
    let k = pen.px(far);
    if pen.q >= 4 {
        // A beam of light straight up.
        let beam = |wide: f32, high: f32| {
            [
                (sx - wide * k, sy),
                (sx + wide * k, sy),
                (sx + wide * k * 0.35, sy - high * k),
                (sx - wide * k * 0.35, sy - high * k),
            ]
        };
        if pen.q >= 5 {
            pen.poly(&beam(0.34, 3.4), glass(GOLD_LIGHT, 0x24), 0.0)?;
        }
        pen.poly(&beam(0.16, 4.4), glass(GOLD_LIGHT, 0x44), 0.0)?;
    }
    if pen.q >= 3 {
        let r = (0.56 + 0.1 * wave(clock, 1300)) * k;
        pen.round((sx, sy), r, r, &RING16, glass(GOLD_LIGHT, 0x4A))?;
    }
    // The gem: four corners around its middle, one above and one below.
    let (cos, sin) = turn(clock, 2600);
    let (r, tall) = (0.34, 0.5);
    let ring = [
        [c[0] + r * cos, c[1], c[2] + r * sin],
        [c[0] - r * sin, c[1], c[2] + r * cos],
        [c[0] - r * cos, c[1], c[2] - r * sin],
        [c[0] + r * sin, c[1], c[2] - r * cos],
    ];
    let (up, down) = ([c[0], c[1] + tall, c[2]], [c[0], c[1] - tall, c[2]]);
    for n in 0..4 {
        let (a, b) = (ring[n], ring[(n + 1) % 4]);
        // Each side looks out over the middle of its edge and up or down.
        let reach = r * core::f32::consts::FRAC_1_SQRT_2;
        let out = [
            ((a[0] + b[0]) / 2.0 - c[0]) / reach,
            ((a[2] + b[2]) / 2.0 - c[2]) / reach,
        ];
        let level = 0.9 * (out[0] * LIGHT[0] + out[1] * LIGHT[2]);
        for (apex, rise) in [(up, 0.43), (down, -0.43)] {
            let light = (level + rise * LIGHT[1]).max(0.0);
            let tint = mix(GOLD_RIM, GOLD_LIGHT, light);
            let at = if rise > 0.0 {
                [b, a, apex]
            } else {
                [a, b, apex]
            };
            pen.face(&at, solid(fog(tint, far)))?;
        }
    }
    if pen.q >= 5 {
        // Sparks that go round it.
        for n in 0..6 {
            let (cos, sin) = turn(clock.wrapping_add(n * 300), 1800);
            let high = 0.3 * (wave(clock.wrapping_add(n * 410), 1500) - 0.5);
            let p = [c[0] + 0.62 * cos, c[1] + high, c[2] + 0.62 * sin];
            pen.speck(p, 0.05, 2.0, solid(WHITE))?;
        }
    }
    Ok(())
}
