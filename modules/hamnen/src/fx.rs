//! What the fight shows besides its figures: the red on the ground before
//! a shadow's blow, sparks where the blade strikes, the smoke they rise
//! from and turn into, and the light he calls. All is glass, `SPARKS` and
//! `TRAIL` (SPEC bilaga H and L.4), and all follows from the fight as it
//! stands.

use alloc::vec::Vec;
use vy_sdk::m3::{Glass, Light, Spark, Sparks, Trail};
use vy_sdk::math::{cos, exp, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::space::{add, chance, place_sized, TAU, V3};

use crate::figures::Figures;
use crate::sim::{self, Does, Fight, What};
use crate::world::World;
use crate::{BAND, GNISTA};

fn on(p: sim::V2, y: f32) -> V3 {
    [p[0], y, p[1]]
}

fn spark(at: V3, size: f32, i: u32, fade: f32, cell: u8) -> Spark {
    Spark {
        at,
        size,
        rgba: [255, 255, 255, (255.0 * fade.clamp(0.0, 1.0)) as u8],
        cell,
        turn: (chance(i, 31, 7) * 65_535.0) as u16,
    }
}

/// `n` sparks thrown from `at` `age` seconds ago, for `long` seconds.
fn burst(
    out: &mut Vec<Spark>,
    at: V3,
    seed: u32,
    age: f32,
    (n, long, speed, size): (u32, f32, f32, f32),
) {
    let k = 1.0 - age / long;
    if k <= 0.0 {
        return;
    }
    let far = (1.0 - exp(-5.0 * age)) / 5.0;
    for i in 0..n {
        let j = seed.wrapping_mul(977).wrapping_add(i);
        let up = 1.7 * chance(j, 11, 1) - 0.5;
        let ph = TAU * chance(j, 12, 1);
        let flat = sqrt((1.0 - (0.75 * up) * (0.75 * up)).max(0.0));
        let v = speed * (0.35 + 0.65 * chance(j, 13, 1));
        let p = add(
            at,
            [
                v * far * flat * cos(ph),
                v * far * up - 2.6 * age * age,
                v * far * flat * sin(ph),
            ],
        );
        if p[1] > 0.02 {
            let cell = if i % 4 == 0 { 1 } else { 2 };
            out.push(spark(
                p,
                size * (0.5 + chance(j, 14, 1)) * (0.4 + 0.6 * k),
                j,
                k,
                cell,
            ));
        }
    }
}

pub(crate) fn lights(fight: &Fight) -> Vec<Light> {
    let mut out = Vec::new();
    // His own, over his shoulder: the sun stands against him.
    out.push(Light {
        at: on([fight.hero.at[0], fight.hero.at[1] - 1.8], 2.8),
        color: [2.3, 1.9, 1.5],
        reach: 4.4,
    });
    if let Some(t) = fight.light {
        let k = (1.0 - t / 1.2).max(0.0);
        out.push(Light {
            at: on(fight.hero.at, 1.6),
            color: [30.0 * k * k, 22.0 * k * k, 11.0 * k * k],
            reach: 13.0,
        });
    }
    for h in fight
        .happened
        .iter()
        .rev()
        .filter(|h| h.what == What::Cut)
        .take(3)
    {
        let k = 1.0 - (fight.time - h.when) / 0.16;
        if k > 0.0 {
            out.push(Light {
                at: on(h.at, 1.2),
                color: [3.4 * k, 2.2 * k, 4.6 * k],
                reach: 3.4,
            });
        }
    }
    out
}

pub(crate) fn glass(
    f: &mut Frame,
    world: &World,
    fight: &Fight,
    figures: &Figures,
) -> Result<(), VyError> {
    let now = fight.time;
    let (mut smoke, mut violet, mut gold) = (Vec::new(), Vec::new(), Vec::new());
    let mut dust = Vec::new();
    for s in &fight.shades {
        match s.does {
            // The ground before it goes red, filling as the blow comes.
            Does::Warns => {
                if let Some(fan) = world.fan {
                    let u = s.t / sim::WARN;
                    let seen = (u / 0.15).min(1.0);
                    for (k, much, y) in [(1.0, 0.3, 0.03), (0.25 + 0.75 * u, 0.5, 0.04)] {
                        let r = (sim::REACH + 0.2) * k;
                        let mut g = Glass::new(place_sized(on(s.at, y), s.yaw, r), much * seen);
                        g.tint = [1.9, 0.07, 0.05];
                        f.glass(fan, &g)?;
                    }
                }
                let hand = on(sim::add(s.at, sim::ahead(s.yaw), -0.3), 1.75);
                violet.push(spark(hand, 0.8, s.n, 0.8 * s.t / sim::WARN, 0));
            }
            Does::Rises => {
                let k = 1.0 - s.t / sim::RISE;
                for i in 0..5u32 {
                    let j = s.n * 31 + i;
                    let a = TAU * chance(j, 1, 61);
                    let r = 0.2 + 0.7 * chance(j, 2, 61) * (1.4 - k);
                    let p = on(
                        [s.at[0] + r * cos(a), s.at[1] + r * sin(a)],
                        0.15 + 1.1 * (1.0 - k) * chance(j, 3, 61),
                    );
                    smoke.push(spark(p, 0.9, j, 0.55 * k, 3));
                    violet.push(spark(p, 0.12, j + 7, k, 2));
                }
            }
            Does::Goes => {
                let u = s.t / sim::GONE;
                for i in 0..7u32 {
                    let j = s.n * 37 + i;
                    let a = TAU * chance(j, 4, 61) + 1.4 * u;
                    let r = 0.15 + 0.55 * chance(j, 5, 61);
                    let p = on(
                        [s.at[0] + r * cos(a), s.at[1] + r * sin(a)],
                        0.2 + 2.3 * u * (0.4 + chance(j, 6, 61)),
                    );
                    smoke.push(spark(
                        p,
                        0.5 + 0.7 * u,
                        j,
                        0.6 * (1.0 - u) * (4.0 * u).min(1.0),
                        3,
                    ));
                    violet.push(spark(
                        p,
                        0.13,
                        j + 3,
                        1.0 - u,
                        if i % 3 == 0 { 1 } else { 2 },
                    ));
                }
            }
            _ => {}
        }
    }
    for h in &fight.happened {
        let age = now - h.when;
        match h.what {
            What::Cut => {
                burst(&mut violet, on(h.at, 1.25), h.n, age, (14, 0.45, 9.0, 0.1));
                if age < 0.1 {
                    gold.push(spark(on(h.at, 1.25), 1.5 * (1.0 - 5.0 * age), h.n, 1.0, 1));
                }
            }
            What::Hurt | What::Fell => {
                burst(&mut gold, on(h.at, 1.2), h.n, age, (22, 0.45, 8.0, 0.09));
            }
            What::Roll => {
                for i in 0..7u32 {
                    let a = TAU * chance(h.n, i, 63);
                    let k = 1.0 - age / 0.5;
                    if k > 0.0 {
                        let r = 0.3 + 0.8 * (1.0 - k);
                        let at = [h.at[0] + r * cos(a), h.at[1] + r * sin(a)];
                        dust.push(spark(on(at, 0.2), 0.6 + 0.4 * (1.0 - k), i, 0.3 * k, 3));
                    }
                }
            }
            _ => {}
        }
    }
    // The light he calls: rings over the ground, a glow and its sparks.
    if let Some(t) = fight.light {
        let (far, long) = sim::LIGHT;
        let u = (t / long).min(1.0);
        let r = far * u;
        let k = (1.0 - t / 1.2).max(0.0);
        if let Some(ring) = world.ring {
            for (wide, y, much) in [(1.0, 0.05, 1.0), (0.94, 0.4, 0.55), (0.86, 0.8, 0.3)] {
                let mut g = Glass::new(
                    place_sized(on(fight.hero.at, y), 0.0, (r * wide).max(0.01)),
                    much * k,
                );
                g.additive = true;
                g.tint = [7.0, 4.4, 1.7];
                f.glass(ring, &g)?;
            }
        }
        // The light itself, over him and out over the stones.
        for (size, y, much) in [(3.4, 1.3, 0.8), (7.0, 0.9, 0.3)] {
            gold.push(spark(on(fight.hero.at, y), size, 0, much * k, 0));
        }
        for i in 0..130u32 {
            let a = TAU * chance(i, 1, 81);
            let q = r * (0.75 + 0.3 * chance(i, 2, 81));
            let y = 0.1 + 2.4 * chance(i, 3, 81) * (0.3 + t);
            gold.push(spark(
                on(
                    [fight.hero.at[0] + q * cos(a), fight.hero.at[1] + q * sin(a)],
                    y,
                ),
                0.12 + 0.2 * chance(i, 4, 81),
                i,
                k,
                if i % 5 == 0 { 1 } else { 2 },
            ));
        }
    }
    // Embers that drift over the quay in the low sun.
    for i in 0..70u32 {
        let p = [
            30.0 * (chance(i, 1, 71) - 0.5) + 0.8 * sin(0.3 * now + i as f32),
            0.4 + 6.0 * ((chance(i, 2, 71) + 0.02 * now) % 1.0),
            -8.0 + 24.0 * ((chance(i, 3, 71) + 0.012 * now) % 1.0),
        ];
        gold.push(spark(p, 0.04 + 0.04 * chance(i, 4, 71), i, 0.35, 2));
    }
    for (sparks, tint, additive) in [
        (&dust, [0.7, 0.56, 0.42], false),
        (&smoke, [0.2, 0.09, 0.3], false),
        (&violet, [4.0, 1.5, 7.5], true),
        (&gold, [7.0, 4.2, 1.6], true),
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
                tint: [2.6, 1.8, 1.05],
                additive: true,
            },
            &band,
        )?;
    }
    Ok(())
}
