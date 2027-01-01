//! A stag that keeps to a place: it grazes and chews, throws its head up when
//! somebody comes, looks at them with its ears, and is off when they come too
//! close. It goes round trunks and stones. Made by the project's smithy out of a recipe of 22 lines.

use vy_place::Ground;
use vy_sdk::error::VyError;
use vy_sdk::figure::Figure;
use vy_sdk::frame::Frame;
use vy_sdk::math::{atan2, cos, exp, sin, sqrt};
use vy_sdk::space::M34;
use vy_sdk::walk::Land;

/// A round of each gait in `dimhjort.txt` (the smithy's list): its clip, seconds and metres.
const WALK: (&str, f32, f32) = ("Ga", 1.12, 1.509);
const TROT: (&str, f32, f32) = ("Trava", 0.66, 2.501);
const GALLOP: (&str, f32, f32) = ("Galopp", 0.44, 4.598);
/// From its fore hoofs to its hind ones, half of it.
const HALF: f32 = 0.45;
/// How near somebody is when it hears them, and when it runs; how far off it
/// feels safe again; and how far from its place it grazes.
const HEARS: f32 = 15.0;
const RUNS: f32 = 7.5;
const SAFE: f32 = 24.0;
const ROAMS: f32 = 6.0;
/// How wide it is from its middle, and the turns it tries when something is in
/// the way, the least first.
const WIDE: f32 = 0.42;
const TURNS: [f32; 6] = [0.0, 0.3, 0.6, 0.95, 1.35, 1.8];

#[derive(Clone, Copy, PartialEq)]
enum Does {
    Grazes,
    Chews,
    Starts,
    Listens,
    Flees,
    Goes,
}

pub(crate) struct Deer {
    figure: Figure<'static>,
    steps: Steps,
}

/// Where it is and what it does.
struct Steps {
    home: [f32; 2],
    at: [f32; 2],
    yaw: f32,
    speed: f32,
    /// How far it has gone, in metres: the legs go by that.
    gone: f32,
    to: [f32; 2],
    does: Does,
    /// Seconds it has done that, and how many things it has done.
    since: f32,
    turn: u32,
}

fn far(a: [f32; 2], b: [f32; 2]) -> f32 {
    let [x, z] = [a[0] - b[0], a[1] - b[1]];
    sqrt(x * x + z * z)
}

impl Steps {
    fn new(home: [f32; 2], yaw: f32) -> Self {
        Steps {
            home,
            at: home,
            yaw,
            speed: 0.0,
            gone: 0.0,
            to: home,
            does: Does::Grazes,
            since: 0.0,
            turn: 0,
        }
    }

    fn now(&mut self, does: Does) {
        (self.does, self.since) = (does, 0.0);
        self.turn += 1;
    }

    /// Whether the next metres towards `yaw` are free of trunks and stones.
    fn free(&self, ground: &Ground, yaw: f32) -> bool {
        let long = 1.6 + 0.45 * self.speed;
        let way = [sin(yaw), cos(yaw)];
        let along = |k: f32| [self.at[0] + k * way[0], self.at[1] + k * way[1]];
        let mut free = true;
        ground.solids(along(0.5 * long), 0.5 * long + WIDE, &mut |solid| {
            for k in 1..=5 {
                let p = along(long * k as f32 / 5.0);
                free &= solid.out(p, WIDE) == p;
            }
        });
        free
    }

    /// The way nearest to `yaw` that is free, to either side; `yaw` when none
    /// is.
    fn round(&self, ground: &Ground, yaw: f32) -> f32 {
        // First the side it is turned to already, so that it does not waver.
        let off = self.yaw - yaw;
        let side = if sin(off) < 0.0 { -1.0 } else { 1.0 };
        TURNS
            .iter()
            .flat_map(|t| [yaw + side * t, yaw - side * t])
            .find(|a| self.free(ground, *a))
            .unwrap_or(yaw)
    }

    /// Out of whatever its fore hoofs or its hind ones have come into.
    fn out(&mut self, ground: &Ground) {
        for k in [HALF, -HALF] {
            let way = [k * sin(self.yaw), k * cos(self.yaw)];
            let was = [self.at[0] + way[0], self.at[1] + way[1]];
            let mut p = was;
            ground.solids(was, WIDE, &mut |solid| p = solid.out(p, WIDE - 0.1));
            self.at = [self.at[0] + p[0] - was[0], self.at[1] + p[1] - was[1]];
        }
    }

    /// A moment of it; `him` is where the one who walks there is.
    fn moves(&mut self, dt: f32, him: [f32; 2], ground: &Ground) {
        self.since += dt;
        let near = far(self.at, him);
        let calm = matches!(self.does, Does::Grazes | Does::Chews | Does::Goes);
        if near < RUNS && self.does != Does::Flees {
            // Away from him, and a little to the side it already looks at.
            let a = atan2(self.at[0] - him[0], self.at[1] - him[1]) + 0.35 * sin(9.0 * self.yaw);
            self.to = ground.keeps([him[0] + 1.3 * SAFE * sin(a), him[1] + 1.3 * SAFE * cos(a)]);
            self.now(Does::Flees);
        } else if calm && near < HEARS {
            self.now(if self.does == Does::Grazes {
                Does::Starts
            } else {
                Does::Listens
            });
        }
        match self.does {
            Does::Grazes if self.since > 12.0 => self.now(Does::Chews),
            Does::Chews if self.since > 6.4 => {
                let a = 2.4 * self.turn as f32;
                self.to =
                    ground.keeps([self.home[0] + ROAMS * sin(a), self.home[1] + ROAMS * cos(a)]);
                self.now(Does::Goes);
            }
            Does::Starts if self.since > 0.9 => self.now(Does::Listens),
            Does::Listens if self.since > 5.0 && near > HEARS + 1.0 => self.now(Does::Grazes),
            // Where it came to is its place from then on.
            Does::Flees if far(self.at, self.to) < 2.0 || self.since > 6.0 => {
                self.home = self.at;
                self.now(Does::Listens);
            }
            Does::Goes if far(self.at, self.to) < 0.5 || self.since > 9.0 => self.now(Does::Grazes),
            _ => {}
        }
        let left = far(self.at, self.to);
        let wants = match self.does {
            Does::Flees => (2.2 + 0.9 * left).min(10.0),
            Does::Goes => 1.35,
            _ => 0.0,
        };
        self.speed +=
            (wants - self.speed) * (1.0 - exp(-(if wants > self.speed { 3.5 } else { 5.0 }) * dt));
        if wants > 0.0 {
            let yaw = atan2(self.to[0] - self.at[0], self.to[1] - self.at[1]);
            let yaw = self.round(ground, yaw);
            let off = yaw - self.yaw;
            let off = atan2(sin(off), cos(off));
            let most = (1.6 + 0.25 * self.speed) * dt;
            self.yaw += off.clamp(-most, most);
        }
        let was = self.at;
        let on = self.speed * dt;
        self.at = ground.keeps([was[0] + on * sin(self.yaw), was[1] + on * cos(self.yaw)]);
        self.out(ground);
        self.gone += far(was, self.at);
    }
}

impl Deer {
    pub(crate) fn new(figure: Figure<'static>, home: [f32; 2], yaw: f32) -> Self {
        let steps = Steps::new(home, yaw);
        Deer { figure, steps }
    }

    /// `him` is where the one who walks there is.
    pub(crate) fn frame(&mut self, dt: f32, him: [f32; 2], ground: &Ground) -> Result<(), VyError> {
        self.steps.moves(dt, him, ground);
        self.poses(dt, ground)
    }

    fn poses(&mut self, dt: f32, ground: &Ground) -> Result<(), VyError> {
        let now = &self.steps;
        let (clip, t, quick) = if now.speed > 0.25 {
            let (clip, long, way) = match now.speed {
                v if v < 2.0 => WALK,
                v if v < 5.5 => TROT,
                _ => GALLOP,
            };
            (clip, now.gone / way % 1.0 * long, 9.0)
        } else {
            match now.does {
                Does::Grazes => ("Beta", now.since % 6.0, 3.0),
                Does::Starts => ("Rycker", now.since.min(0.9), 30.0),
                Does::Listens => ("Lyssna", now.since % 5.0, 9.0),
                _ => ("Star", now.since % 6.4, 3.0),
            }
        };
        let pose = self.figure.clip(clip, t, None)?;
        // On a slope it lies along it: fore hoofs and hind hoofs on the ground.
        let (s, c) = (sin(now.yaw), cos(now.yaw));
        let [x, z] = now.at;
        let fore = ground.height([x + HALF * s, z + HALF * c]);
        let hind = ground.height([x - HALF * s, z - HALF * c]);
        let up = ((fore - hind) / (2.0 * HALF)).clamp(-0.6, 0.6);
        let k = 1.0 / sqrt(1.0 + up * up);
        let at: M34 = [
            c,
            -s * up * k,
            s * k,
            x,
            0.0,
            k,
            up * k,
            0.5 * (fore + hind),
            -s,
            -c * up * k,
            c * k,
            z,
        ];
        self.figure.go(pose, 1.0 - exp(-quick * dt), at);
        Ok(())
    }

    /// About what it costs to draw.
    pub(crate) fn fuel(&self) -> f32 {
        self.figure.fuel()
    }

    pub(crate) fn bends(&self, f: &mut Frame) -> Result<(), VyError> {
        self.figure.bends(f, [1.0; 3])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vy_sdk::walk::Solid;

    /// It flees through the whole glade and is never in a trunk or a stone.
    #[test]
    fn it_goes_round_what_stands_in_its_way() {
        let ground = Ground::read(include_bytes!("../res/plats.bin")).unwrap();
        let mut worst = f32::MIN;
        for k in 0..24 {
            let a = 0.26 * k as f32;
            let mut at = ground.keeps([9.0 * sin(a), 9.0 * cos(a)]);
            ground.solids(at, 2.0, &mut |s| at = s.out(at, 1.0));
            let (mut deer, mut way) = (Steps::new(at, a), 0.0);
            // Somebody comes from somewhere, again and again.
            for n in 0..3000 {
                let b = 1.3 * k as f32 + 2.0 * (n / 600) as f32;
                let him = match n % 600 < 300 {
                    true => [deer.at[0] + 5.0 * sin(b), deer.at[1] + 5.0 * cos(b)],
                    false => [90.0; 2],
                };
                let was = deer.at;
                deer.moves(1.0 / 60.0, him, &ground);
                way += far(was, deer.at);
                ground.solids(deer.at, 1.0, &mut |s| {
                    if let Solid::Post(p, wide) = s {
                        worst = worst.max(wide - far(*p, deer.at));
                    }
                });
            }
            assert!(way > 20.0, "it stands still from {at:?}");
        }
        assert!(worst < 0.0, "{worst} m into something");
    }
}
