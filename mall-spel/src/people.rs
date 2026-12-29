//! The figures: which pose each has now, and where its feet are. They follow
//! the rules' world and never change it.
//!
//! A pose is a clip of the figure's file at a time. What strikes is stretched
//! so that the clip's blow lands as the rules' does, and what runs is driven
//! by how far it has come, so that no foot slides (`vy_sdk::gait`).

use alloc::vec::Vec;
use rules::hill::height;
use rules::{far, Act, Does, World, GUARDS, GUARD_HEW, HEW, HURTS, ROLL, SEATS};
use vy_sdk::beat::Beat;
use vy_sdk::figure::Figure;
use vy_sdk::gait::{Feet, Legs, Measure, On, Stride};
use vy_sdk::math::{exp, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::space::{place, turn, V3};
use vy_sdk::store::Store;

use crate::steg::{GUARD_RUNS, HERO_RUNS};
use crate::world::on;

/// Where in the clip of a blow it begins, bites and ends.
const HERO_BLOW: [f32; 3] = [0.26, 0.56, 1.05];
const GUARD_BLOW: [f32; 3] = [0.1, 0.87, 1.5];

/// A foot that came down in this frame: whose, and where.
pub(crate) struct Fell {
    pub(crate) who: usize,
    pub(crate) at: V3,
}

struct One {
    figure: Figure<'static>,
    feet: Feet,
    stride: Stride,
    /// Where it is drawn: a room's word may move it, and then it slides there.
    at: [f32; 2],
    yaw: f32,
    seen: bool,
    time: f32,
}

/// The heroes first, then the guards.
pub(crate) struct People {
    all: Vec<One>,
    fell: Vec<Fell>,
}

/// What one of them does, as the rules have it.
struct Doing {
    at: [f32; 2],
    up: f32,
    yaw: f32,
    goes: [f32; 2],
    clip: &'static str,
    t: f32,
    /// It runs, by this measure.
    runs: Option<Measure>,
    /// Its feet are held where they stand.
    stands: bool,
    /// How fast it goes over into the pose.
    quick: f32,
}

/// The time in a clip for a blow `t` seconds in: `clip` is where it begins,
/// bites and ends.
fn blow(beat: &Beat, t: f32, clip: [f32; 3]) -> f32 {
    let mix = |a: f32, b: f32, u: f32| a + (b - a) * u.clamp(0.0, 1.0);
    if t < beat.warn {
        // Most of the warning it is drawn back, and then it comes at once.
        let u = t / beat.warn;
        mix(
            clip[0],
            clip[1],
            if beat.warn > 0.5 { u * u * u } else { u },
        )
    } else {
        mix(clip[1], clip[2], (t - beat.warn) / (beat.blow + beat.open))
    }
}

impl People {
    /// Of the bodies the store has read. `None` before it has.
    pub(crate) fn of(store: &Store) -> Option<Self> {
        let mut all = Vec::new();
        for k in 0..SEATS + GUARDS {
            let name = if k < SEATS { "hero" } else { "guard" };
            let figure = Figure::of(store.body(name)?);
            let legs = Legs::usual(figure.asset())?;
            all.push(One {
                feet: Feet::new(legs),
                figure,
                stride: Stride::default(),
                at: [0.0; 2],
                yaw: 0.0,
                seen: false,
                time: 0.3 * k as f32,
            });
        }
        Some(People {
            all,
            fell: Vec::new(),
        })
    }

    /// A frame: everyone posed. `me` is the seat of the one who plays here.
    #[inline(never)]
    pub(crate) fn pose(&mut self, w: &World, me: usize, dt: f32) -> Result<(), VyError> {
        self.fell.clear();
        for (k, one) in self.all.iter_mut().enumerate() {
            let doing = if k < SEATS {
                let h = &w.heroes[k];
                if !h.here {
                    one.seen = false;
                    continue;
                }
                hero(h)
            } else {
                guard(&w.guards[k - SEATS])
            };
            one.goes(&doing, k == me, dt)?;
            if let Some(foot) = one.steps(&doing, dt) {
                let at = on(one.at, 0.05);
                let side = if foot == 0 { 0.1 } else { -0.1 };
                self.fell.push(Fell {
                    who: k,
                    at: [at[0] + side, at[1], at[2]],
                });
            }
        }
        Ok(())
    }

    /// The feet that came down in this frame.
    pub(crate) fn fell(&self) -> &[Fell] {
        &self.fell
    }

    /// Where a hero is drawn, for the eye and for the name over his head.
    pub(crate) fn place(&self, seat: usize) -> Option<[f32; 2]> {
        self.all.get(seat).filter(|o| o.seen).map(|o| o.at)
    }

    /// A point on the hero's blade, from its hilt (0) to its tip (1).
    pub(crate) fn blade(&self, seat: usize, u: f32) -> V3 {
        self.all[seat]
            .figure
            .point("svärd", [0.0, -0.05, 0.1 + 0.76 * u])
    }

    pub(crate) fn meshes(&self, f: &mut Frame) -> Result<(), VyError> {
        for one in self.all.iter().filter(|o| o.seen) {
            one.figure.meshes(f)?;
        }
        Ok(())
    }

    /// Draws them, each hero in a shade of its own.
    pub(crate) fn bends(&self, f: &mut Frame, w: &World) -> Result<(), VyError> {
        const SHADES: [V3; SEATS] = [
            [1.0, 1.0, 1.0],
            [0.72, 0.95, 1.25],
            [0.8, 1.2, 0.75],
            [1.3, 1.05, 0.6],
        ];
        for (k, one) in self.all.iter().enumerate().filter(|(_, o)| o.seen) {
            let mut tint = if k < SEATS { SHADES[k] } else { [1.0; 3] };
            // Struck, it is light for a moment.
            let (stop, hurt) = if k < SEATS {
                (w.heroes[k].stop, w.heroes[k].act == Act::Hurts)
            } else {
                let g = &w.guards[k - SEATS];
                (g.stop, g.does == Does::Hurts || g.does == Does::Lies)
            };
            if stop > 0.0 && hurt {
                tint = tint.map(|v| (1.9 * v).min(2.0));
            }
            one.figure.bends(f, tint)?;
        }
        Ok(())
    }
}

fn hero(h: &rules::Hero) -> Doing {
    let speed = sqrt(h.goes[0] * h.goes[0] + h.goes[1] * h.goes[1]);
    let runs = h.act == Act::Goes && speed > 0.4;
    let (clip, t, quick) = match h.act {
        Act::Goes if h.body.y > 0.25 => ("Rulla", 0.42, 9.0),
        Act::Goes if runs => ("Spring", 0.0, 13.0),
        Act::Goes => ("Vakt", 0.0, 11.0),
        Act::Hews => ("Hugg", blow(&HEW, h.t, HERO_BLOW), 34.0),
        Act::Rolls => ("Rulla", 0.5 + 1.22 * h.t / ROLL, 24.0),
        Act::Hurts => ("Traff", 0.15 + 0.6 * h.t / HURTS, 24.0),
        Act::Lies => ("Faller", (0.2 + 1.3 * h.t).min(2.95), 16.0),
    };
    Doing {
        at: h.body.at,
        up: h.body.y,
        yaw: h.yaw,
        goes: h.goes,
        clip,
        t,
        runs: (runs && h.body.y <= 0.25).then_some(HERO_RUNS),
        stands: h.act == Act::Goes && !runs && h.body.y == 0.0,
        quick,
    }
}

fn guard(g: &rules::Guard) -> Doing {
    let speed = sqrt(g.goes[0] * g.goes[0] + g.goes[1] * g.goes[1]);
    let walks = matches!(g.does, Does::Stands | Does::Hunts);
    let runs = walks && speed > 1.5;
    let (clip, t, quick) = match g.does {
        Does::Hews => ("Hugg", blow(&GUARD_HEW, g.t, GUARD_BLOW), 22.0),
        Does::Hurts => ("Traff", 0.15 + 0.6 * g.t / HURTS, 24.0),
        Does::Lies => ("Faller", (0.2 + 1.3 * g.t).min(2.95), 16.0),
        _ if runs => ("Spring", 0.0, 11.0),
        _ => ("Vakt", 0.0, 9.0),
    };
    Doing {
        at: g.body.at,
        up: g.body.y,
        yaw: g.yaw,
        goes: g.goes,
        clip,
        t,
        runs: runs.then_some(GUARD_RUNS),
        stands: walks && !runs,
        quick,
    }
}

impl One {
    fn goes(&mut self, d: &Doing, mine: bool, dt: f32) -> Result<(), VyError> {
        let near = |rate: f32| 1.0 - exp(-rate * dt);
        let leaps = !self.seen || far(self.at, d.at) > 2.5;
        if leaps {
            (self.at, self.yaw) = (d.at, d.yaw);
            self.feet.forget();
            self.figure.forget();
        }
        self.seen = true;
        self.time += dt;
        // One's own is where the rules have it at once; the others slide.
        let w = if mine { 1.0 } else { near(24.0) };
        for k in 0..2 {
            self.at[k] += (d.at[k] - self.at[k]) * w;
        }
        let turns = turn(self.yaw, d.yaw);
        self.yaw = turn(0.0, self.yaw + turns * near(20.0));
        let t = match (d.clip, d.runs) {
            (_, Some(runs)) => self.stride.0 * runs.long,
            ("Vakt", _) => self.time % 1.7,
            _ => d.t,
        };
        let pose = self.figure.clip(d.clip, t, Some("Hips"))?;
        let at = on(self.at, d.up);
        let on = On {
            at: self.at,
            yaw: self.yaw,
            goes: d.goes,
            turns: turns * near(20.0) / dt.max(1.0e-3),
            stands: d.stands,
        };
        let place = place(at, self.yaw);
        if d.up > 0.0 || matches!(d.clip, "Rulla" | "Faller") {
            // Off the ground, or all over it: its feet are the clip's.
            self.feet.forget();
            self.figure.go(pose, near(d.quick), place);
        } else {
            let feet = &mut self.feet;
            self.figure
                .stands(pose, near(d.quick), place, feet, &on, &height, dt);
        }
        Ok(())
    }

    /// Which foot came down, as it has run on.
    fn steps(&mut self, d: &Doing, dt: f32) -> Option<usize> {
        let runs = d.runs?;
        let speed = sqrt(d.goes[0] * d.goes[0] + d.goes[1] * d.goes[1]);
        let was = self.stride.goes(speed * dt, runs.round);
        self.stride.fell(was, runs.falls)
    }
}
