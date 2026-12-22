//! What the fight shows besides its figures: the red over the grass before a
//! blow and before thorns, sparks where the blade strikes, the smoke the
//! shadows rise from and turn into, the bear's rush, the bloom that goes
//! out from a beaten heart, and the seeds that drift over the meadow. All
//! is glass, `SPARKS` and `TRAIL` (SPEC bilaga H and L.4), and all follows
//! from the fight as it stands.

use alloc::vec::Vec;
use vy_sdk::m3::{Glass, Light, Spark, Sparks, Trail};
use vy_sdk::math::{cos, exp, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::space::{add, chance, place_sized, TAU, V3};

use crate::figures::Figures;
use crate::sim::{self, Bears, Does, Fight, What};
use crate::world::{on, World};
use crate::BAND;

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
    // The heart he is after, and a beaten one as it blooms.
    for h in &fight.hearts {
        let at = on(h.at, 1.5);
        match h.gone {
            None if h.awake => out.push(Light {
                at,
                color: [3.4, 0.5, 2.6],
                reach: 7.0,
            }),
            Some(t) if t < sim::BLOOM => {
                let k = 1.0 - t / sim::BLOOM;
                out.push(Light {
                    at: on(h.at, 2.2),
                    color: [16.0 * k * k, 15.0 * k * k, 7.0 * k * k],
                    reach: 15.0,
                });
            }
            _ => {}
        }
    }
    if let Bears::Rushes(_) = fight.bear.does {
        out.push(Light {
            at: on(fight.bear.at, 1.2),
            color: [2.4, 4.2, 1.2],
            reach: 5.0,
        });
    }
    for h in fight
        .happened
        .iter()
        .rev()
        .filter(|h| matches!(h.what, What::Cut | What::Chop))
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

#[inline(never)]
pub(crate) fn glass(
    f: &mut Frame,
    world: &World,
    fight: &Fight,
    figures: &Figures,
) -> Result<(), VyError> {
    let now = fight.time;
    let (mut smoke, mut violet, mut gold) = (Vec::new(), Vec::new(), Vec::new());
    let (mut dust, mut leaves, mut seeds) = (Vec::new(), Vec::new(), Vec::new());
    for s in &fight.shades {
        match s.does {
            // The ground before it goes red, filling as the blow comes.
            Does::Warns => {
                if let Some(fan) = world.fan {
                    let u = s.t / sim::WARN;
                    let seen = (u / 0.15).min(1.0);
                    for (k, much, y) in [(1.0, 0.3, 0.2), (0.25 + 0.75 * u, 0.5, 0.22)] {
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
            What::Chop => {
                burst(&mut violet, on(h.at, 1.2), h.n, age, (18, 0.5, 8.0, 0.11));
                burst(&mut smoke, on(h.at, 1.1), h.n + 7, age, (6, 0.5, 3.0, 0.5));
                if age < 0.1 {
                    gold.push(spark(on(h.at, 1.2), 1.7 * (1.0 - 5.0 * age), h.n, 1.0, 1));
                }
            }
            What::Thorns => {
                burst(&mut dust, on(h.at, 0.3), h.n, age, (10, 0.5, 5.0, 0.5));
            }
            What::Slap => {
                let fast = sim::SLAP.1;
                if age > fast {
                    let at = add(on(h.at, 1.0), [0.0, 0.0, 0.0]);
                    burst(&mut leaves, at, h.n, age - fast, (12, 0.5, 7.0, 0.1));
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
                        leaves.push(spark(on(at, 0.3), 0.09 + 0.05 * (1.0 - k), i, k, 2));
                    }
                }
            }
            _ => {}
        }
    }
    // Where the thorns will come up: red, filling.
    for th in &fight.thorns {
        if let Some(disc) = world
            .disc
            .filter(|_| (0.0..sim::THORN_WARN).contains(&th.t))
        {
            let u = th.t / sim::THORN_WARN;
            let seen = (u / 0.12).min(1.0);
            for (k, much, y) in [(1.0, 0.28, 0.24), (0.2 + 0.8 * u, 0.45, 0.26)] {
                let r = sim::THORN_WIDE * k;
                let mut g = Glass::new(place_sized(on(th.at, y), 0.0, r), much * seen);
                g.tint = [1.9, 0.07, 0.05];
                f.glass(disc, &g)?;
            }
        }
    }
    // The bear's rush: grass and earth thrown up behind it.
    if let Bears::Rushes(way) = fight.bear.does {
        for i in 0..26u32 {
            let back = 3.4 * chance(i, 1, 83);
            let side = 1.5 * (chance(i, 2, 83) - 0.5);
            let p = sim::add(
                sim::add(fight.bear.at, way, -back),
                [way[1], -way[0]],
                side * (1.0 + back),
            );
            let y = 0.2 + back * 0.4 * chance(i, 3, 83);
            let k = (1.0 - back / 3.4) * (8.0 * fight.bear.t).min(1.0);
            leaves.push(spark(on(p, y), 0.1 + 0.08 * chance(i, 4, 83), i, k, 2));
            if i % 3 == 0 {
                dust.push(spark(on(p, 0.4 * y + 0.2), 0.8, i, 0.4 * k, 3));
            }
        }
    }
    // The bloom: a ring over the grass, with petals and light along it.
    for h in &fight.hearts {
        let Some(t) = h.gone.filter(|t| *t < sim::BLOOM) else {
            continue;
        };
        let u = t / sim::BLOOM;
        let (r, k) = (15.0 * u, 1.0 - u);
        if let Some(ring) = world.ring {
            for (wide, y, much) in [(1.0, 0.5, 0.9), (0.95, 0.75, 0.45), (0.88, 1.0, 0.25)] {
                let at = place_sized(on(h.at, y), 0.0, (r * wide).max(0.01));
                let mut g = Glass::new(at, much * k);
                g.additive = true;
                g.tint = [3.4, 4.0, 1.6];
                f.glass(ring, &g)?;
            }
        }
        gold.push(spark(on(h.at, 1.4), 6.0, 0, k * k, 0));
        for i in 0..150u32 {
            let a = TAU * chance(i, 1, 87) + 0.5 * u;
            let q = r * (0.55 + 0.5 * chance(i, 2, 87));
            let p = [h.at[0] + q * cos(a), h.at[1] + q * sin(a)];
            let y = 0.4 + 2.6 * u * chance(i, 3, 87) + 0.3 * sin(5.0 * t + i as f32);
            let s = spark(
                on(p, y),
                0.1 + 0.1 * chance(i, 4, 87),
                i,
                (3.0 * k).min(1.0),
                2,
            );
            if i % 3 == 0 {
                gold.push(s);
            } else {
                seeds.push(s);
            }
        }
    }
    // Seeds and pollen that drift over the meadow, round where he is.
    let hero = fight.hero.at;
    for i in 0..90u32 {
        let c = |k: u32| chance(i, k, 71);
        let round = |v: f32, by: f32| {
            let u = v / by;
            (u - vy_sdk::math::floor(u) - 0.5) * by
        };
        let p = [
            hero[0] + round(26.0 * c(1) + 0.5 * now - hero[0], 26.0),
            hero[1] + round(26.0 * c(3) + 0.22 * now - hero[1], 26.0),
        ];
        let y = 0.5 + 3.4 * c(2) + 0.3 * sin(0.7 * now + i as f32);
        let s = spark(on(p, y), 0.035 + 0.045 * c(4), i, 0.75, 0);
        if i % 4 == 0 {
            gold.push(s);
        } else {
            seeds.push(s);
        }
    }
    for (sparks, tint, additive) in [
        (&dust, [0.7, 0.56, 0.42], false),
        (&smoke, [0.2, 0.09, 0.3], false),
        (&violet, [4.0, 1.5, 7.5], true),
        (&leaves, [0.42, 0.72, 0.2], false),
        (&seeds, [1.5, 1.45, 1.35], false),
        (&gold, [6.0, 4.6, 1.8], true),
    ] {
        if !sparks.is_empty() {
            f.sparks(
                &Sparks {
                    image: Some(World::SPARKS),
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
