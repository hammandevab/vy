//! What moves in the world: the figure, the foes, the coins, the hearts
//! and the beacon. The first four are sprites (`sprites.rs`): pictures of
//! the bodies `hopp` draws, chosen for the way a thing faces and the step
//! it is in. The beacon is drawn as in `hopp`.

use crate::course::{Course, Foe, Mob};
use crate::gfx::{glass, lit, mix, solid, Pen, Rgb, BOTTOM, RING16};
use crate::sprites::{self, FIGURE, FOE, THING};
use crate::view::{swing, turn, wave, Aabb, V3};
use crate::world::World;
use vy_sdk::prelude::*;

const GOLD_RIM: Rgb = (0xE0, 0xA1, 0x00);
const GOLD_LIGHT: Rgb = (0xFF, 0xE9, 0x9C);
const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
const PEDESTAL: Rgb = (0x6E, 0x5B, 0xB8);

/// Towards the light: up, to the left and towards the eye. Unit length.
const LIGHT: V3 = [-0.399_5, 0.799_0, -0.449_4];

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

/// A coin: the step of its turn, a little up and down.
pub fn coin(pen: &mut Pen, at: V3, i: usize, clock_ms: i32) -> Result<(), VyError> {
    let spin = clock_ms.wrapping_add(i as i32 * 137);
    let bob = (wave(spin, 1600) - 0.5) * 0.16;
    let Some((x, y, depth)) = pen.point([at[0], at[1] + bob, at[2]]) else {
        return Ok(());
    };
    let (cos, sin) = turn(spin, 2200);
    let k = pen.px(depth) / sprites::UNIT;
    let src = sprites::source(THING, sprites::coin_step(cos, sin), 0);
    pen.sprite((x, y), (k, k), sprites::THING_SHEET, THING, src, false)
}

/// The box of a foe at `clock_ms`, with what sticks out of it.
pub fn mob_box(m: &Mob, clock_ms: i32) -> Aabb {
    let mut b = m.body(clock_ms);
    match m.kind {
        Foe::Walker => b.max[1] += 0.08,
        Foe::Spike => b.max[1] += 0.24,
        Foe::Flyer => {
            b.min[0] -= 0.34;
            b.max[0] += 0.34;
            b.min[1] -= 0.06;
            b.max[1] += 0.26;
        }
    }
    b
}

/// The box of a heart at `at`.
pub fn heart_box(at: V3) -> Aabb {
    Aabb {
        min: [at[0] - 0.32, at[1] - 0.4, at[2] - 0.1],
        max: [at[0] + 0.32, at[1] + 0.4, at[2] + 0.1],
    }
}

/// A heart to pick up, towards the eye, a little up and down; it beats,
/// a little larger twice in a row, then still.
pub fn heart(pen: &mut Pen, at: V3, i: usize, clock_ms: i32) -> Result<(), VyError> {
    let beat = clock_ms.wrapping_add(i as i32 * 311);
    let bob = (wave(beat, 1400) - 0.5) * 0.14;
    let Some((x, y, depth)) = pen.point([at[0], at[1] + bob, at[2]]) else {
        return Ok(());
    };
    let t = beat.rem_euclid(1100);
    let swell = if t < 240 { 0.1 * wave(t, 120) } else { 0.0 };
    let k = (1.0 + swell) * pen.px(depth) / sprites::UNIT;
    let src = sprites::source(THING, sprites::HEART_CELL, 0);
    pen.sprite((x, y), (k, k), sprites::THING_SHEET, THING, src, false)
}

/// A foe. It looks at the eye, whichever way it goes, and the way it
/// heads: the sheet has it looking to the right, and to the left is the
/// same picture mirrored. The one that walks steps, the spiked one
/// stands, the one that hovers beats its wings and bobs.
pub fn mob(pen: &mut Pen, m: &Mob, i: usize, clock_ms: i32) -> Result<(), VyError> {
    let clock = clock_ms.wrapping_add(i as i32 * 211);
    let [x, y, z] = m.place(clock_ms);
    let (col, row, bob) = match m.kind {
        Foe::Walker => (
            sprites::nearest(swing(clock, 440), &sprites::WALKER_STEPS),
            0,
            0.0,
        ),
        Foe::Spike => (0, 1, 0.0),
        Foe::Flyer => (
            sprites::nearest(swing(clock, 240) * 0.2, &sprites::FLAPS),
            2,
            (wave(clock, 900) - 0.5) * 0.08,
        ),
    };
    let Some((sx, sy, depth)) = pen.point([x, y + bob, z]) else {
        return Ok(());
    };
    let k = pen.px(depth) / sprites::UNIT;
    let src = sprites::source(FOE, col, row);
    let left = m.heading(clock_ms) < 0.0;
    pen.sprite((sx, sy), (k, k), sprites::FOE_SHEET, FOE, src, left)
}

/// The figure: the side it is seen from and the step it is in, standing
/// where it stands, as large as a unit is at its middle, and as it lands
/// as much lower as `hopp`'s, which loses height in its body only
/// ([`sprites::squashed`]; here the whole picture is pressed down to that
/// height). Just hit or put back, it blinks: seen and not seen by turns.
pub fn figure(pen: &mut Pen, world: &World) -> Result<(), VyError> {
    if world.hurt_ms > 0 && world.hurt_ms / 90 % 2 == 0 {
        return Ok(());
    }
    let Some((x, y, _)) = pen.point(world.pos) else {
        return Ok(());
    };
    let tall = world.squash;
    let wide = 1.0 + (1.0 - tall) * 0.5;
    let col = if world.ground.is_none() {
        sprites::AIR
    } else if world.vel[0] * world.vel[0] + world.vel[2] * world.vel[2] > 0.25 {
        // The swing `hopp` gives the feet, and the step that shows it.
        let swing = (wave((world.stride * 1000.0) as i32, 1000) - 0.5) * 0.36;
        1 + sprites::nearest(swing, &sprites::RUN_SWINGS)
    } else {
        sprites::STAND
    };
    let row = sprites::side(world.face);
    // As large as a unit is at the middle of the figure, not at its feet:
    // its head is nearer the eye than its feet are (granskning 0032:11).
    let mid = [world.pos[0], world.pos[1] + sprites::MIDDLE, world.pos[2]];
    let k = pen.px(pen.depth(mid)) / sprites::UNIT;
    let src = sprites::source(FIGURE, col, row);
    pen.sprite(
        (x, y),
        (k * wide, k * sprites::squashed(tall)),
        sprites::FIGURE_SHEET,
        FIGURE,
        src,
        false,
    )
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
            pen.face(&at, pen.tone(tint, far))?;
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
