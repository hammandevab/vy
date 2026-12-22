//! The swordsman, his bear and the shadows, as pictures. He and the bear go
//! from pose to pose (`vy_sdk::figure::Figure`), and the bear's moves are
//! his, given to its own skeleton (`res/FIGURER.md`); the shadows share
//! their poses (`Crowd`). All stand on the ground as `world::height` says.

use alloc::vec::Vec;
use vy_sdk::figure::{Crowd, Figure};
use vy_sdk::m3::TrailPoint;
use vy_sdk::math::exp;
use vy_sdk::prelude::*;
use vy_sdk::space::{lerp, place, place_sized, M34, V3};

use crate::sim::{self, Bears, Does, Doing, Fight, Shade};
use crate::world::on;
use crate::{BJORN_BILD, KAMPE_BILD, SKUGGA_BILD};

static KAMPE: &[u8] = include_bytes!("../../djupet/res/svardsman.vyt");
static SKUGGA: &[u8] = include_bytes!("../../hamnen/res/skugga.vyt");
static BJORN: &[u8] = include_bytes!("../res/bjorn.vyt");

const HILT: V3 = [0.0, -0.05, 0.1];
const TIP: V3 = [0.0, -0.05, 0.86];
/// How many poses those that run share, and those that wait.
const RUNS: usize = 5;
const WAITS: usize = 4;
const RUN_LONG: f32 = 0.733;
const WAIT_LONG: f32 = 1.7;
const RUSH_LONG: f32 = 0.66;
/// How much larger the bear is than its file.
const BEAR: f32 = 1.3;

pub(crate) struct Figures {
    hero: Figure<'static>,
    bear: Figure<'static>,
    crowd: Crowd<'static>,
    /// Where each shadow is drawn, in which pose and how bright.
    drawn: Vec<(usize, M34, V3)>,
    blade: Vec<(f32, V3, V3)>,
}

fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

/// The moment in a clip from `c[0]` over `c[1]`, where it bites, to `c[2]`.
fn through(t: f32, bite: f32, long: f32, c: [f32; 3]) -> f32 {
    if t < bite {
        mix(c[0], c[1], t / bite)
    } else {
        mix(c[1], c[2], ((t - bite) / (long - bite)).min(1.0))
    }
}

impl Figures {
    pub(crate) fn hero() -> Result<Figure<'static>, VyError> {
        Figure::new(KAMPE, KAMPE_BILD)
    }

    pub(crate) fn bear() -> Result<Figure<'static>, VyError> {
        Figure::new(BJORN, BJORN_BILD)
    }

    pub(crate) fn new(hero: Figure<'static>, bear: Figure<'static>) -> Result<Self, VyError> {
        Ok(Figures {
            hero,
            bear,
            crowd: Crowd::new(SKUGGA, SKUGGA_BILD)?,
            drawn: Vec::with_capacity(sim::MOST),
            blade: Vec::new(),
        })
    }

    pub(crate) fn upload_step(&mut self) -> Result<bool, VyError> {
        if !self.hero.ready() {
            self.hero.upload_next()?;
            return Ok(true);
        }
        if !self.bear.ready() {
            self.bear.upload_next()?;
            return Ok(true);
        }
        if !self.crowd.ready() {
            self.crowd.upload_next()?;
            return Ok(true);
        }
        Ok(false)
    }

    pub(crate) fn afresh(&mut self) {
        self.hero.forget();
        self.bear.forget();
        self.blade.clear();
    }

    pub(crate) fn pose(&mut self, fight: &Fight, dt: f32) -> Result<(), VyError> {
        let w = 1.0 - exp(-24.0 * dt.max(0.001));
        self.pose_hero(fight, w)?;
        self.pose_bear(fight, 0.6 * w)?;
        self.pose_crowd(fight)
    }

    fn pose_hero(&mut self, fight: &Fight, w: f32) -> Result<(), VyError> {
        let h = &fight.hero;
        let (clip, t) = match h.doing {
            Doing::Stand => ("Vakt", fight.time % WAIT_LONG),
            Doing::Run => ("Spring", (1.1 * h.t) % RUN_LONG),
            Doing::Roll(_) => ("Rulla", mix(0.5, 1.72, (h.t / sim::ROLL).min(1.0))),
            Doing::Strike(0, _) => {
                let (long, bite, _) = sim::STRIKES[0];
                ("Hugg", through(h.t, bite, long, [0.26, 0.56, 1.05]))
            }
            Doing::Strike(_, _) => {
                let (long, bite, _) = sim::STRIKES[1];
                ("Hugg2", through(h.t, bite, long, [0.5, 0.87, 1.35]))
            }
            Doing::Hurt => ("Traff", 0.15 + 1.3 * h.t),
            Doing::Fallen => ("Faller", h.t.min(2.95)),
        };
        let fig = &mut self.hero;
        let pose = fig.clip(clip, t, Some("Hips"))?;
        fig.go(pose, w, place(on(h.at, 0.0), h.yaw));
        let blade = (
            fight.time,
            fig.point("svärd", HILT),
            fig.point("svärd", TIP),
        );
        if self.blade.last().is_none_or(|b| b.0 < blade.0) {
            self.blade.push(blade);
        }
        self.blade.retain(|b| fight.time - b.0 < 0.2);
        Ok(())
    }

    fn pose_bear(&mut self, fight: &Fight, w: f32) -> Result<(), VyError> {
        let b = &fight.bear;
        let (clip, t) = match b.does {
            Bears::Stands => ("Vakt", (0.7 * fight.time) % WAIT_LONG),
            Bears::Runs => ("Spring", (0.85 * b.t) % RUN_LONG),
            Bears::Slaps => {
                let (long, bite) = sim::SLAP;
                ("Hugg", through(b.t, bite, long, [0.3, 0.95, 1.7]))
            }
            Bears::Rushes(_) => ("Rusar", (1.15 * b.t) % RUSH_LONG),
        };
        let fig = &mut self.bear;
        let mut pose = fig.clip(clip, t, Some("Hips"))?;
        if clip == "Rusar" {
            // The clip runs ahead by itself; here the rules move it.
            if let Some(hips) = fig.asset().node("Hips") {
                let rest = fig.asset().rest();
                for k in [0, 2] {
                    pose.local[hips].t[k] = rest.local[hips].t[k];
                }
            }
        }
        // His stride is longer than its legs: it would run in the air.
        let low = match b.does {
            Bears::Runs | Bears::Rushes(_) => -0.2,
            _ => -0.04,
        };
        fig.go(pose, w, place_sized(on(b.at, low), b.yaw, BEAR));
        Ok(())
    }

    /// The crowd's poses for this frame, and who has which.
    fn pose_crowd(&mut self, fight: &Fight) -> Result<(), VyError> {
        let hips = Some("Hips");
        let crowd = &mut self.crowd;
        crowd.clear();
        for k in 0..RUNS {
            let t = (fight.time + RUN_LONG * k as f32 / RUNS as f32) % RUN_LONG;
            let pose = crowd.clip("Spring", t, hips)?;
            crowd.pose(&pose);
        }
        for k in 0..WAITS {
            let t = (fight.time + WAIT_LONG * k as f32 / WAITS as f32) % WAIT_LONG;
            let pose = crowd.clip("Vakt", t, hips)?;
            crowd.pose(&pose);
        }
        self.drawn.clear();
        for s in &fight.shades {
            let Shade { t, n, .. } = *s;
            let n_ = n as usize;
            // Down in the ground when it rises and when it is gone.
            let mut y = 0.0;
            let mut glow = 1.0;
            let pose = match s.does {
                Does::Rises => {
                    let u = (t / sim::RISE).min(1.0);
                    y = -2.0 * (1.0 - u) * (1.0 - u);
                    glow = 3.0 - 2.0 * u;
                    RUNS + n_ % WAITS
                }
                Does::Runs => n_ % RUNS,
                Does::Waits => RUNS + n_ % WAITS,
                Does::Warns => {
                    // The arm drawn back, and held there.
                    let u = (t / sim::WARN).min(1.0);
                    glow = 1.0 + 2.6 * u;
                    let pose = crowd.clip("Hugg", mix(0.0, 0.62, (1.6 * u).min(1.0)), hips)?;
                    crowd.pose(&pose)
                }
                Does::Strikes => {
                    glow = 2.0;
                    let pose = crowd.clip("Hugg", mix(0.62, 1.5, t / sim::BLOW), hips)?;
                    crowd.pose(&pose)
                }
                Does::Staggers(_) => {
                    glow = 1.0 + 3.0 * (1.0 - t / 0.12).max(0.0);
                    let pose = crowd.clip("Traff", 0.2 + t, hips)?;
                    crowd.pose(&pose)
                }
                Does::Goes => {
                    let u = (t / sim::GONE).min(1.0);
                    y = -1.2 * ((u - 0.55) / 0.45).max(0.0);
                    glow = 1.0 + 3.0 * (1.0 - t / 0.15).max(0.0);
                    let pose = crowd.clip("Faller", mix(1.35, 2.5, (1.7 * u).min(1.0)), hips)?;
                    crowd.pose(&pose)
                }
            };
            let k = if Fight::large(n) {
                1.42
            } else {
                0.94 + 0.012 * (n % 9) as f32
            };
            let at = place_sized(on(s.at, y), s.yaw, k);
            // A tint is at most 2 (SPEC-D.7).
            let tint = [(1.3 * glow).min(1.8), glow.min(1.6), (1.7 * glow).min(2.0)];
            self.drawn.push((pose, at, tint));
        }
        // Those with the same pose after one another.
        self.drawn.sort_by_key(|d| d.0);
        Ok(())
    }

    pub(crate) fn meshes(&self, f: &mut Frame) -> Result<(), VyError> {
        self.hero.meshes(f)?;
        self.bear.meshes(f)
    }

    pub(crate) fn bends(&self, f: &mut Frame) -> Result<(), VyError> {
        self.hero.bends(f, [1.0; 3])?;
        self.bear.bends(f, [1.12, 1.1, 1.05])?;
        for (pose, at, tint) in &self.drawn {
            self.crowd.draw(f, *pose, at, *tint)?;
        }
        Ok(())
    }

    /// The blade's arc while he strikes: bands side by side along it.
    pub(crate) fn arcs(&self, fight: &Fight) -> Vec<Vec<TrailPoint>> {
        let mut out = Vec::new();
        if !matches!(fight.hero.doing, Doing::Strike(..)) {
            return out;
        }
        let since = fight.time - fight.hero.t;
        let was: Vec<_> = self.blade.iter().filter(|b| b.0 >= since).collect();
        if was.len() < 3 {
            return out;
        }
        for (along, width, much) in [
            (1.02f32, 0.05f32, 255.0f32),
            (0.9, 0.22, 140.0),
            (0.72, 0.24, 80.0),
            (0.54, 0.24, 40.0),
        ] {
            let at = |i: usize| lerp(was[i].1, was[i].2, along);
            let mut band = Vec::with_capacity(4 * was.len());
            for i in 0..was.len() - 1 {
                let (p0, p1) = (at(i.saturating_sub(1)), at(i));
                let (p2, p3) = (at(i + 1), at((i + 2).min(was.len() - 1)));
                for j in 0..4 {
                    let u = j as f32 / 4.0;
                    let (u2, u3) = (u * u, u * u * u);
                    let p = core::array::from_fn(|k| {
                        0.5 * (2.0 * p1[k]
                            + (p2[k] - p0[k]) * u
                            + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * u2
                            + (3.0 * p1[k] - p0[k] - 3.0 * p2[k] + p3[k]) * u3)
                    });
                    let when = mix(was[i].0, was[i + 1].0, u);
                    let new = (1.0 - (fight.time - when) / 0.17).clamp(0.0, 1.0);
                    band.push(TrailPoint {
                        at: p,
                        width: width * (0.3 + 0.7 * new),
                        rgba: [255, 240, 220, (much * new * new) as u8],
                    });
                }
            }
            out.push(band);
        }
        out
    }
}
