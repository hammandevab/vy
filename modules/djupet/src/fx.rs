//! What the fight shows besides its figures: the red marks the crab warns
//! with, the wave, the blade's arc, sparks and bubbles where something
//! struck, the whale's water and the bubbles that heal. All is glass,
//! `SPARKS` and `TRAIL` (SPEC bilaga H and L.4), and all follows from the
//! fight as it stands: every spark's way is a hash of its number.

use alloc::vec::Vec;
use vy_sdk::m3::{Glass, Light, Spark, Sparks, Trail, TrailPoint};
use vy_sdk::prelude::*;

use crate::figures::Figures;
use crate::geo::*;
use crate::sim::{self, beats, Act, Fight, What};
use crate::world::World;
use crate::{BAND, GNISTA};

/// The marks lie this far over the planks.
const FLOOR: f32 = 0.05;
const RED: V3 = [1.9, 0.07, 0.05];

/// The water beam: from when to when in the whale's visit.
const BEAM: (f32, f32) = (sim::WHALE_STRIKES - 0.18, sim::WHALE_STRIKES + 0.65);

fn on(p: sim::V2, y: f32) -> V3 {
    [p[0], y, p[1]]
}

/// Turned to `yaw` at `at`, `x` wide and `z` deep.
fn laid(at: V3, yaw: f32, x: f32, z: f32) -> M34 {
    let (s, c) = (sin(yaw), cos(yaw));
    columns(
        [x * c, 0.0, -x * s],
        [0.0, 1.0, 0.0],
        [z * s, 0.0, z * c],
        at,
    )
}

/// Red laid over the deck at `opacity`: a warning.
fn warned(m: M34, opacity: f32) -> Glass {
    let mut g = Glass::new(m, opacity.clamp(0.0, 1.0));
    g.tint = RED;
    g
}

/// Light added over the deck, `opacity` of `tint`.
fn mark(m: M34, tint: V3, opacity: f32) -> Glass {
    let mut g = Glass::new(m, opacity.clamp(0.0, 1.0));
    g.additive = true;
    g.tint = tint;
    g
}

/// A spark at `at`, `size` across, `fade` (0–1) of its light, in `cell` of
/// the sparks' image: 0 a soft glow, 1 a glint, 2 a hot dot, 3 a puff.
fn spark(at: V3, size: f32, i: u32, fade: f32, cell: u8) -> Spark {
    Spark {
        at,
        size,
        rgba: [255, 255, 255, (255.0 * fade.clamp(0.0, 1.0)) as u8],
        cell,
        turn: (chance(i, 31, 7) * 65_535.0) as u16,
    }
}

/// A burst's sparks: how many, how long they last, how fast they fly at
/// most, in metres a second, and how large they are.
type Burst = (u32, f32, f32, f32);

/// The sparks of a burst at `at`, `age` seconds ago, slowed by the water
/// and risen a little.
fn burst(out: &mut Vec<Spark>, at: V3, seed: u32, age: f32, (n, long, speed, size): Burst) {
    let k = 1.0 - age / long;
    if k <= 0.0 {
        return;
    }
    let far = (1.0 - libm::expf(-4.0 * age)) / 4.0;
    for i in 0..n {
        let j = seed.wrapping_mul(977).wrapping_add(i);
        let up = 2.0 * chance(j, 11, 1) - 0.7;
        let ph = TAU * chance(j, 12, 1);
        let flat = sqrt((1.0 - (up * 0.7) * (up * 0.7)).max(0.0));
        let v = speed * (0.35 + 0.65 * chance(j, 13, 1));
        let p = add(
            at,
            [
                v * far * flat * cos(ph),
                v * far * up + 0.5 * age * age,
                v * far * flat * sin(ph),
            ],
        );
        if p[1] < 0.02 {
            continue;
        }
        out.push(spark(
            p,
            size * (0.5 + chance(j, 14, 1)) * (0.4 + 0.6 * k),
            j,
            k,
            if i % 4 == 0 { 1 } else { 2 },
        ));
    }
}

/// The lights of what happens now.
pub(crate) fn lights(fight: &Fight, figures: &Figures) -> Vec<Light> {
    let mut out = Vec::new();
    for h in &fight.happened {
        let age = fight.time - h.when;
        let (color, long, y, reach) = match h.what {
            What::Cut => ([5.0, 7.0, 9.0], 0.18, 1.5, 4.0),
            What::Slam => ([9.0, 4.0, 1.6], 0.25, 0.8, 5.0),
            What::Water => ([1.6, 4.4, 5.2], 0.7, 3.4, 8.0),
            _ => continue,
        };
        if age < long {
            let k = 1.0 - age / long;
            out.push(Light {
                at: on(h.at, y),
                color: scale(color, k * k),
                reach,
            });
        }
    }
    // A light of his own, over his shoulder, so that he is seen in the
    // crab's shadow.
    let h = &fight.hero;
    let eye = sim::ahead(fight.eye);
    out.push(Light {
        at: on(sim::add(h.at, eye, -1.6), 2.6),
        color: [1.5, 1.45, 1.3],
        reach: 3.6,
    });
    if let Some(t) = fight.whale {
        let k = (t / 0.6).min((sim::WHALE - t) / 0.8).clamp(0.0, 1.0);
        out.push(Light {
            at: add(figures.mouth(), [0.0, -0.6, 0.0]),
            color: scale([1.2, 5.0, 6.0], k),
            reach: 8.0,
        });
    }
    for (k, (at, _)) in sim::BUBBLES.iter().enumerate() {
        if fight.bubble(k) {
            out.push(Light {
                at: on(*at, 0.9),
                color: [0.8, 3.4, 2.2],
                reach: 4.0,
            });
        }
    }
    out
}

/// The crab's warnings: red on the deck, filling as the blow comes.
fn warnings(f: &mut Frame, world: &World, fight: &Fight) -> Result<(), VyError> {
    let (Some(ring), Some(disc), Some(fan), Some(square)) =
        (world.ring, world.disc, world.fan, world.square)
    else {
        return Ok(());
    };
    let b = &fight.boss;
    let (warn, _, _) = beats(b.act, b.angry);
    if b.t >= warn {
        return Ok(());
    }
    let u = b.t / warn;
    // In quickly, and beating faster towards the end.
    let seen = (u / 0.12).min(1.0) * (0.8 + 0.2 * sin(30.0 * u * u));
    let at = on(b.at, FLOOR);
    match b.act {
        Act::Slam { at, .. } => {
            let r = sim::SLAM;
            let p = on(at, FLOOR);
            f.glass(ring, &warned(laid(p, 0.0, r, r), seen))?;
            f.glass(disc, &warned(laid(p, 0.0, r, r), 0.3 * seen))?;
            f.glass(
                disc,
                &warned(
                    laid(add(p, [0.0, 0.01, 0.0]), 0.0, r * u, r * u),
                    0.45 * seen,
                ),
            )?;
        }
        Act::Sweep => {
            let r = sim::SWEEP;
            f.glass(fan, &warned(laid(at, b.yaw, r, r), 0.2 * seen))?;
            let k = 0.3 + 0.7 * u;
            f.glass(
                fan,
                &warned(
                    laid(add(at, [0.0, 0.01, 0.0]), b.yaw, r * k, r * k),
                    0.3 * seen,
                ),
            )?;
        }
        Act::Rush { way } => {
            // The square stands in x and y: laid down along the way.
            let long = 0.75 * sim::RUSH;
            let half = sim::RUSH_HALF;
            let z = [way[0], 0.0, way[1]];
            let x = [way[1], 0.0, -way[0]];
            for (reach, wide, much, y) in [(1.0, 1.0, 0.2, 0.0), (u, 1.0, 0.3, 0.01)] {
                let mid = add(at, scale(z, 0.5 * long * reach));
                let m = columns(
                    scale(x, 2.0 * half * wide),
                    scale(z, long * reach),
                    [0.0, 1.0, 0.0],
                    add(mid, [0.0, y, 0.0]),
                );
                f.glass(square, &warned(m, much * seen))?;
            }
        }
        Act::Stomp => {
            for k in 0..3 {
                let r = sim::WAVE.0 + 2.4 * k as f32 + 2.4 * ((1.6 * u) % 1.0);
                let fade = 1.0 - (r - sim::WAVE.0) / 7.2;
                f.glass(ring, &warned(laid(at, 0.0, r, r), 0.8 * seen * fade))?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Everything here, among the glass, at the fight's time.
pub(crate) fn glass(
    f: &mut Frame,
    world: &World,
    fight: &Fight,
    figures: &Figures,
) -> Result<(), VyError> {
    warnings(f, world, fight)?;
    let now = fight.time;
    let b = &fight.boss;
    let mut hot = Vec::new();
    let mut cold = Vec::new();
    let mut foam: Vec<Spark> = Vec::new();
    let mut dust = Vec::new();
    let mut green = Vec::new();

    // The wave over the deck: a wall of water round, and its foam.
    if let (Act::Stomp, Some(wall)) = (b.act, world.wall) {
        let (warn, blow, _) = beats(b.act, b.angry);
        let age = b.t - warn;
        if (0.0..blow).contains(&age) {
            let r = sim::WAVE.0 + sim::WAVE.1 * age;
            let k = (1.0 - age / blow).max(0.0);
            let high = 1.05 * k.min(0.5) * 2.0;
            for (wide, tall, much) in [(1.0, 1.0, 0.75), (0.93, 0.6, 0.5)] {
                let m = columns(
                    [r * wide, 0.0, 0.0],
                    [0.0, high * tall, 0.0],
                    [0.0, 0.0, r * wide],
                    on(b.at, 0.0),
                );
                f.glass(wall, &mark(m, [0.5, 1.9, 2.1], much * k.min(0.4) * 2.5))?;
            }
            for i in 0..150u32 {
                let a = TAU * chance(i, 1, 81) + 0.4 * age;
                let q = r * (0.9 + 0.12 * chance(i, 2, 81));
                let y = high * (0.15 + 1.0 * chance(i, 3, 81));
                foam.push(spark(
                    add(on(b.at, y), [q * sin(a), 0.0, q * cos(a)]),
                    0.1 + 0.2 * chance(i, 4, 81),
                    i,
                    0.8 * k.min(0.4) * 2.5,
                    if i % 3 == 0 { 0 } else { 2 },
                ));
            }
        }
    }

    // What struck.
    for h in &fight.happened {
        let age = now - h.when;
        match h.what {
            What::Cut => {
                let at = on(h.at, 1.35);
                burst(&mut cold, at, h.n, age, (34, 0.5, 11.0, 0.11));
                if age < 0.12 {
                    cold.push(spark(at, 2.4 * (1.0 - 4.0 * age), h.n, 1.0, 1));
                    cold.push(spark(at, 1.5, h.n + 1, 0.8, 0));
                }
            }
            What::Slam => {
                let at = on(h.at, 0.15);
                burst(&mut hot, at, h.n, age, (40, 0.55, 12.0, 0.12));
                burst(&mut foam, at, h.n + 7, age, (46, 1.1, 9.0, 0.17));
                puffs(&mut dust, h.at, h.n, 22, age, 0.9, 2.4);
                if let (Some(ring), true) = (world.ring, age < 0.4) {
                    let r = sim::SLAM * (0.8 + 2.2 * age);
                    let k = 1.0 - age / 0.4;
                    f.glass(
                        ring,
                        &mark(laid(on(h.at, 0.06), 0.0, r, r), [2.6, 1.5, 0.7], k),
                    )?;
                }
            }
            What::Sweep => {
                let ahead = sim::ahead(b.yaw);
                let at = sim::add(h.at, ahead, 3.0);
                burst(&mut foam, on(at, 0.8), h.n, age, (60, 0.8, 11.0, 0.15));
            }
            What::Rush => puffs(&mut dust, h.at, h.n, 26, age, 1.1, 3.0),
            What::Wave => {
                puffs(&mut dust, h.at, h.n, 30, age, 1.0, 4.4);
                burst(&mut foam, on(h.at, 0.2), h.n, age, (50, 1.2, 14.0, 0.2));
            }
            What::Hurt | What::Fell => {
                burst(&mut hot, on(h.at, 1.1), h.n, age, (26, 0.45, 8.0, 0.1));
            }
            What::Water => {
                let at = add(on(h.at, 1.9), [0.0, 0.0, 0.0]);
                burst(&mut foam, at, h.n, age, (150, 1.5, 17.0, 0.26));
                burst(&mut cold, at, h.n + 3, age, (70, 0.9, 20.0, 0.16));
                if age < 0.3 {
                    cold.push(spark(
                        add(at, [0.0, 0.9, 0.0]),
                        3.6,
                        h.n,
                        0.7 * (1.0 - 3.3 * age),
                        0,
                    ));
                }
            }
            What::Bubble => burst(&mut green, on(h.at, 1.0), h.n, age, (44, 1.0, 5.0, 0.14)),
            What::Roll => {
                puffs(&mut dust, h.at, h.n, 8, age, 0.5, 0.8);
                burst(&mut foam, on(h.at, 0.3), h.n, age, (14, 0.9, 2.6, 0.1));
            }
            What::Won => {
                burst(&mut foam, on(h.at, 1.6), h.n, age, (130, 2.4, 12.0, 0.24));
                puffs(&mut dust, h.at, h.n, 30, age - 1.4, 1.2, 4.0);
            }
            What::Roar | What::Swing | What::Call => {}
        }
    }
    // It runs in a cloud.
    if let Act::Rush { .. } = b.act {
        if b.pace > 0.0 {
            for i in 0..34u32 {
                let j = i + (now * 60.0) as u32 * 7;
                let back = -1.0 - 2.6 * chance(j, 1, 91);
                let a = sim::ahead(b.yaw);
                let side = 2.4 * (chance(j, 2, 91) - 0.5);
                let p = [
                    b.at[0] + back * a[0] + side * a[1],
                    0.1 + 0.9 * chance(j, 3, 91),
                    b.at[1] + back * a[1] - side * a[0],
                ];
                foam.push(spark(p, 0.12 + 0.2 * chance(j, 4, 91), j, 0.7, 2));
            }
        }
    }
    // The roar: rings that run out over the deck.
    if let (Act::Roar, Some(ring)) = (b.act, world.ring) {
        let (warn, blow, _) = beats(b.act, b.angry);
        let age = b.t - warn;
        if (0.0..blow).contains(&age) {
            for k in 0..4 {
                let u = age * 1.5 - 0.2 * k as f32;
                if (0.0..1.0).contains(&u) {
                    let r = 1.5 + 9.0 * u;
                    let m = laid(on(b.at, FLOOR), 0.0, r, r);
                    f.glass(ring, &mark(m, [2.4, 0.7, 0.3], 0.7 * (1.0 - u)))?;
                }
            }
        }
    }
    // Dizzy: glints that circle over its hat.
    if let Act::Stunned(_) = b.act {
        let top = figures.crown();
        for i in 0..7u32 {
            let a = 3.4 * b.t + TAU * i as f32 / 7.0;
            let p = add(top, [1.35 * sin(a), 0.1 * sin(3.0 * a), 1.35 * cos(a)]);
            cold.push(spark(p, 0.5, i, 1.0, 1));
            cold.push(spark(p, 0.3, i, 1.0, 2));
        }
    }
    // Healing bubbles.
    if let Some(ball) = world.ball {
        for (k, (at, _)) in sim::BUBBLES.iter().enumerate() {
            if !fight.bubble(k) {
                continue;
            }
            let p = on(*at, 0.95 + 0.12 * sin(2.0 * now + k as f32));
            let r = 0.55 + 0.02 * sin(5.0 * now);
            let m = columns([r, 0.0, 0.0], [0.0, r, 0.0], [0.0, 0.0, r], p);
            f.glass(ball, &mark(m, [0.4, 1.7, 1.1], 0.35))?;
            green.push(spark(p, 1.7, 1, 0.4, 0));
            green.push(spark(add(p, [-0.2, 0.22, -0.2]), 0.35, 2, 1.0, 1));
            for i in 0..16u32 {
                let u = (0.5 * now + chance(i, 1, 95)) % 1.0;
                let a = TAU * chance(i, 2, 95) + now;
                let q = 0.7 * (1.0 - 0.6 * u);
                green.push(spark(
                    on([at[0] + q * sin(a), at[1] + q * cos(a)], 0.05 + 1.9 * u),
                    0.09,
                    i,
                    1.0 - u,
                    2,
                ));
            }
        }
    }
    // The whale's water: a stream from its mouth into the crab, and the
    // light that follows it.
    if let Some(t) = fight.whale {
        let mouth = figures.mouth();
        for i in 0..60u32 {
            let u = (0.7 * t + chance(i, 1, 97)) % 1.0;
            let a = TAU * chance(i, 2, 97);
            let r = 0.6 + 1.3 * chance(i, 3, 97);
            let p = add(
                mouth,
                [r * cos(a), r * sin(a) - 0.6, 4.0 * (chance(i, 4, 97) - 0.8)],
            );
            cold.push(spark(
                p,
                0.12,
                i,
                0.7 * (1.0 - u),
                if i % 5 == 0 { 1 } else { 2 },
            ));
        }
        if (BEAM.0..BEAM.1).contains(&t) {
            // It breaks against the front of the hat.
            let top = add(figures.crown(), [0.0, -0.7, 0.0]);
            let to = add(top, scale(unit(sub(mouth, top)), 0.9));
            let k = ((t - BEAM.0) / 0.12).min(1.0) * ((BEAM.1 - t) / 0.2).min(1.0);
            let reach = ((t - BEAM.0) / 0.16).min(1.0);
            for (wide, tint, much) in [
                (2.3f32, [0.12f32, 0.7, 1.0], 150.0f32),
                (1.1, [0.35, 1.3, 1.7], 210.0),
                (0.4, [1.3, 2.3, 2.6], 255.0),
            ] {
                let points: Vec<TrailPoint> = (0..18)
                    .map(|i| {
                        let u = i as f32 / 17.0 * reach;
                        let p = lerp(mouth, to, u);
                        let wave = 0.09 * sin(17.0 * u - 40.0 * t) * wide;
                        TrailPoint {
                            at: add(p, [wave, 0.6 * wave, 0.0]),
                            width: wide * (0.45 + 0.55 * u) * k,
                            rgba: [235, 250, 255, (much * k) as u8],
                        }
                    })
                    .collect();
                f.trail(
                    &Trail {
                        image: Some(BAND),
                        tint,
                        additive: true,
                    },
                    &points,
                )?;
            }
            for i in 0..90u32 {
                let u = (chance(i, 5, 97) + 2.6 * t) % 1.0 * reach;
                let j = [
                    0.9 * (chance(i, 6, 97) - 0.5),
                    0.9 * (chance(i, 7, 97) - 0.5),
                    0.9 * (chance(i, 8, 97) - 0.5),
                ];
                foam.push(spark(
                    add(lerp(mouth, to, u), scale(j, 0.5 + u)),
                    0.1 + 0.16 * chance(i, 9, 97),
                    i,
                    k,
                    2,
                ));
            }
        }
    }

    for (sparks, tint, additive) in [
        (&dust, [0.62, 0.78, 0.74], false),
        (&foam, [1.3, 2.3, 2.4], true),
        (&cold, [3.0, 5.0, 6.2], true),
        (&hot, [9.0, 3.6, 1.2], true),
        (&green, [1.0, 4.6, 2.6], true),
    ] {
        if !sparks.is_empty() {
            f.sparks(
                &Sparks {
                    image: Some(GNISTA),
                    tint,
                    cells: 2,
                    additive,
                },
                sparks,
            )?;
        }
    }
    for band in figures.arcs(fight) {
        f.trail(
            &Trail {
                image: Some(BAND),
                tint: [1.6, 2.6, 3.2],
                additive: true,
            },
            &band,
        )?;
    }
    Ok(())
}

/// Silt whirled up round `at`, `age` seconds ago, out to `r` metres.
fn puffs(out: &mut Vec<Spark>, at: sim::V2, seed: u32, n: u32, age: f32, long: f32, r: f32) {
    let k = 1.0 - age / long;
    if k <= 0.0 || age < 0.0 {
        return;
    }
    let far = 1.0 - k * k;
    for i in 0..n {
        let j = seed.wrapping_mul(613).wrapping_add(i);
        let a = TAU * chance(j, 21, 1);
        let q = r * (0.25 + 0.75 * far) * (0.5 + 0.5 * chance(j, 22, 1));
        let y = 0.2 + 0.9 * far * chance(j, 23, 1);
        let mut s = spark(
            on([at[0] + q * cos(a), at[1] + q * sin(a)], y),
            0.5 + 1.3 * far * (0.4 + chance(j, 24, 1)),
            j,
            0.42 * k,
            3,
        );
        s.rgba = [205, 220, 205, s.rgba[3]];
        out.push(s);
    }
}
