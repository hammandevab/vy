//! What the fight shows besides its figures: the red fan before a guard that
//! is about to strike, the blade's sweep, sparks and dust where something
//! struck, and the fire. All of it follows from what the rules tell of, so
//! nothing is remembered here but the blade's last places.

use alloc::vec::Vec;
use rules::{Does, What, World as Rules, GUARD_HEW, LIGHTS, SEATS};
use vy_sdk::burst::{burst, puffs, spark, Burst};
use vy_sdk::m3::{Light, Spark, Sparks, Trail, TrailPoint};
use vy_sdk::math::sin;
use vy_sdk::prelude::*;
use vy_sdk::space::{add, chance, dot, length, lerp, scale, sub, unit, V3};

use crate::people::People;
use crate::world::{on, World, EDGE, FAN, RING};
use crate::SPARK;

/// A blow one may throw off, and one that no guard helps against.
const RED: V3 = [2.6, 0.62, 0.08];
const VOID: V3 = [1.5, 0.10, 2.6];
/// How long the light behind a blade is seen, and in how many pieces it goes
/// between two frames.
const FADES: f32 = 0.12;
const BOW: usize = 5;
const FIRE: V3 = [9.0, 3.6, 0.9];

/// Where a hero's blade has been this last while.
#[derive(Default)]
pub(crate) struct Fx {
    blades: [Vec<(f32, V3, V3)>; SEATS],
}

impl Fx {
    /// A frame: `now` seconds by the page.
    pub(crate) fn frame(&mut self, w: &Rules, people: &People, now: f32) {
        for (seat, blade) in self.blades.iter_mut().enumerate() {
            blade.retain(|b| now - b.0 < FADES);
            let h = &w.heroes[seat];
            // It is seen while the blow is on its way.
            if h.here && people.cuts(seat) {
                let (hilt, tip) = (people.blade(seat, 0.35), people.blade(seat, 1.0));
                // Where it turns the light of the way there ends.
                let ways = blade
                    .last_chunk::<2>()
                    .map(|[a, b]| (sub(b.2, a.2), sub(tip, b.2)));
                if ways.is_some_and(|(was, goes)| dot(was, goes) < 0.0) {
                    blade.drain(..blade.len() - 1);
                }
                blade.push((now, hilt, tip));
            }
        }
    }

    /// The lights of it: what the heroes carry, the fire, a flash where a blow
    /// bit, and the embers in the crowns of the guards that are near `eye`.
    pub(crate) fn lights(&self, w: &Rules, people: &People, eye: V3, now: f32) -> Vec<Light> {
        let mut out: Vec<Light> = people
            .lanterns()
            .zip(0..)
            .map(|(at, k)| {
                let flares = 0.88 + 0.12 * sin(9.0 * now + k as f32) * sin(5.7 * now);
                Light {
                    at,
                    color: [1.7, 0.72, 0.20].map(|v| v * flares),
                    reach: 2.6,
                }
            })
            .collect();
        let burns = fire(w);
        if burns > 0.0 {
            let flares = 0.85 + 0.15 * sin(11.0 * now) * sin(7.3 * now);
            out.push(Light {
                at: on([0.0; 2], 2.1),
                color: FIRE.map(|v| 0.8 * v * burns * flares),
                reach: 5.0 + 9.0 * burns,
            });
        }
        for h in w
            .happened
            .iter()
            .filter(|h| matches!(h.what, What::Bites | What::Parries))
        {
            let k = 1.0 - w.since(h) / 0.16;
            if k > 0.0 {
                out.push(Light {
                    at: on(h.at, 1.2),
                    color: [5.0 * k, 3.4 * k, 1.6 * k],
                    reach: 4.0,
                });
            }
        }
        for (at, k) in people.embers(eye).zip(0..) {
            let flares = 0.85 + 0.15 * sin(7.0 * now + 2.0 * k as f32) * sin(4.3 * now);
            out.push(Light {
                at,
                color: [0.70, 0.23, 0.05].map(|v| v * flares),
                reach: 1.6,
            });
        }
        out
    }

    /// Light on the ground, then sparks, smoke and the blades' sweeps: all of
    /// it after the figures.
    pub(crate) fn draws(
        &self,
        f: &mut Frame,
        w: &Rules,
        world: &World,
        now: f32,
    ) -> Result<(), VyError> {
        for g in w.guards.iter().filter(|g| g.does == Does::Hews) {
            // It fills as the blow comes, and is gone as it has bitten.
            let u = g.t / GUARD_HEW.warn;
            if u < 1.12 {
                let hue = if g.void { VOID } else { RED };
                let u = u.min(1.0);
                let within = (g.body.at, g.yaw, 2.5 * (0.2 + 0.8 * u));
                world.mark(f, FAN, within, (hue, 0.05 + 0.12 * u * u))?;
                world.mark(f, EDGE, (g.body.at, g.yaw, 2.5), (hue, 0.25 + 0.35 * u))?;
            }
        }
        if w.lit == 0 && w.left() == 0 {
            // Here one is to stand: it closes as the time goes.
            let much = 0.35 + 0.12 * sin(4.0 * now);
            let wide = 2.1 - 1.2 * (w.lights / LIGHTS).min(1.0);
            world.mark(f, RING, ([0.0; 2], 0.0, wide), ([2.4, 1.5, 0.5], much))?;
        }

        let (mut gold, mut hot, mut dust) = (Vec::new(), Vec::new(), Vec::new());
        for h in &w.happened {
            let age = w.since(h);
            let ground = on(h.at, 0.0);
            match h.what {
                What::Bites => {
                    let at = on(h.at, 1.15);
                    over(&mut gold, at, h.n, age, &Burst::air(24, 0.45, 8.5, 0.09));
                }
                What::Hurt => {
                    let at = on(h.at, 1.15);
                    over(&mut hot, at, h.n, age, &Burst::air(16, 0.4, 6.0, 0.08));
                }
                What::Beaten => {
                    let at = on(h.at, 0.9);
                    over(&mut hot, at, h.n, age, &Burst::air(40, 0.9, 7.0, 0.12));
                    puffs(&mut dust, ground, h.n, 18, age, 1.0, 2.2);
                }
                What::Parries => {
                    let at = on(h.at, 1.3);
                    over(&mut gold, at, h.n, age, &Burst::air(46, 0.5, 9.5, 0.10));
                }
                What::Bears => {
                    let at = on(h.at, 1.2);
                    over(&mut gold, at, h.n, age, &Burst::air(10, 0.3, 5.0, 0.07));
                }
                What::Glints => {
                    let at = on(h.at, 0.9);
                    over(&mut gold, at, h.n, age, &Burst::air(18, 0.6, 3.0, 0.06));
                }
                What::Slams => puffs(&mut dust, ground, h.n, 26, age, 0.8, 2.6),
                What::Lands => puffs(&mut dust, ground, h.n, 9, age, 0.5, 0.9),
                What::Rolls => puffs(&mut dust, ground, h.n, 10, age, 0.6, 1.0),
                What::Lit => over(
                    &mut gold,
                    on([0.0; 2], 1.2),
                    h.n,
                    age,
                    &Burst::air(90, 1.4, 9.0, 0.12),
                ),
                _ => {}
            }
        }
        flames(&mut hot, fire(w), now);

        for (list, tint, additive) in [
            (&dust, [0.75, 0.68, 0.55], false),
            (&gold, [7.0, 4.6, 1.9], true),
            (&hot, [6.5, 2.2, 0.7], true),
        ] {
            if !list.is_empty() {
                let look = Sparks {
                    image: Some(SPARK),
                    tint,
                    cells: 2,
                    additive,
                };
                f.sparks(&look, list)?;
            }
        }
        for blade in &self.blades {
            if blade.len() < 2 {
                continue;
            }
            // A blow is over in a few frames: between them the blade went in
            // a bow, and not from corner to corner.
            let n = blade.len();
            let mut points: Vec<TrailPoint> = Vec::with_capacity(BOW * n);
            for k in 0..(n - 1) * BOW + 1 {
                let (a, u) = (k / BOW, (k % BOW) as f32 / BOW as f32);
                let b = |k: isize| &blade[(a as isize + k).clamp(0, n as isize - 1) as usize];
                let (p, q, r, s) = (b(-1), b(0), b(1), b(2));
                let bow = |of: fn(&(f32, V3, V3)) -> V3| -> V3 {
                    let (p, q, r, s) = (of(p), of(q), of(r), of(s));
                    core::array::from_fn(|i| {
                        let (p, q, r, s) = (p[i], q[i], r[i], s[i]);
                        q + 0.5
                            * u
                            * (r - p
                                + u * (2.0 * p - 5.0 * q + 4.0 * r - s
                                    + u * (3.0 * (q - r) + s - p)))
                    })
                };
                // About the hand, so that it is a bow however far it went.
                let hilt = bow(|b| b.1);
                let way = unit(bow(|b| unit(sub(b.2, b.1))));
                let tip = add(hilt, scale(way, length(sub(q.2, q.1))));
                let age = now - (q.0 + (r.0 - q.0) * u);
                let left = (1.0 - age / FADES).clamp(0.0, 1.0);
                // From nothing where it began, however short a while ago.
                let thin = (1.4 * k as f32 / ((n - 1) * BOW) as f32).min(1.0);
                points.push(TrailPoint {
                    // The tip alone, thin where it ends.
                    at: lerp(hilt, tip, 0.93),
                    width: 0.006 + 0.06 * left * thin,
                    rgba: [255, 240, 214, (120.0 * left * left * thin) as u8],
                });
            }
            let look = Trail {
                image: None,
                tint: [0.42, 0.38, 0.31],
                additive: true,
            };
            f.trail(&look, &points)?;
        }
        Ok(())
    }
}

/// How much the beacon burns, 0 to 1.
fn fire(w: &Rules) -> f32 {
    if w.lit == 0 {
        return 0.12 * (w.lights / LIGHTS).min(1.0);
    }
    ((w.step.saturating_sub(w.lit)) as f32 / 70.0).min(1.0)
}

/// Sparks thrown from `at`, as if the ground were flat where they fly.
fn over(out: &mut Vec<Spark>, at: V3, seed: u32, age: f32, b: &Burst) {
    let from = out.len();
    // `burst` knows of a ground at 0, and the hill is higher than that.
    let up = 1.0f32.min(at[1]);
    burst(out, [at[0], up, at[2]], seed, age, b);
    for s in &mut out[from..] {
        s.at[1] += at[1] - up;
    }
}

/// The fire: every flame's way is its number's.
fn flames(out: &mut Vec<Spark>, burns: f32, now: f32) {
    let n = (54.0 * burns) as u32;
    for i in 0..n {
        let c = |k: u32| chance(i, k, 61);
        let long = 0.55 + 0.5 * c(1);
        let u = (now / long + c(2)) % 1.0;
        let wide = 0.42 * (1.0 - 0.7 * u);
        let a = core::f32::consts::TAU * c(3) + 1.5 * u;
        let (s, k) = vy_sdk::math::sin_cos(a);
        let up = 1.0 + 1.9 * u * (0.6 + 0.6 * c(4));
        let at = on([wide * c(5) * k, wide * c(5) * s], up);
        out.push(spark(at, 0.62 * (1.0 - 0.6 * u), i, 0.5 * (1.0 - u), 0));
    }
}
