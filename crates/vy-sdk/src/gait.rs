//! Feet that stand where they are put.
//!
//! A clip's step is never exactly as long as the game moves its body, and
//! then the feet slide; and one that turns on the spot or stands on a stair
//! has no clip at all. Three things mend it, each of use alone:
//!
//! - [`Stride`]: where in a round of steps a body is, by the metres it has
//!   gone and not by the clock, and when a foot comes down, for its sound.
//!   How far a round brings it is measured in the clip, with `vy-dev gait`
//!   ([`measure`]).
//! - [`Stance`]: where the ankles of one that stands, turns or shuffles are
//!   to be: a foot stays where it is until the body has gone too far from
//!   it, and then takes one step.
//! - [`Feet`]: both of them on a figure's own legs ([`Legs`]).
//!
//! ```ignore
//! // Once: let legs = Legs::find(asset, "Hips", ["LeftUpLeg", "LeftLeg", "LeftFoot"],
//! //                             ["RightUpLeg", "RightLeg", "RightFoot"])?;
//! let was = self.stride.goes(metres, WALK.round);
//! if let Some(foot) = self.stride.fell(was, WALK.falls) { self.step_sound(foot); }
//! let mut pose = figure.clip("Walk", self.stride.0 * WALK.long, Some("Hips"))?;
//! self.feet.stand(figure.asset(), &mut pose, &On { at, yaw, goes, turns, stands: !walks }, &height, dt);
//! figure.go(pose, w, place([at[0], height(at), at[1]], yaw));
//! ```

use alloc::vec::Vec;

use crate::asset::{Asset, Pose};
use crate::limb::{self, Limb};
use crate::math;
use crate::space::{self, PI, V3};

/// A place on the ground, `[x, z]`, and a point `[x, up, z]`. Metres; one turned to 0 looks along +z.
pub type V2 = [f32; 2];

fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// What is left of `v` when all whole ones are taken away, 0 to 1.
fn part(v: f32) -> f32 {
    v - math::floor(v)
}

/// `a` as the least turn, −π to π.
fn wrap(a: f32) -> f32 {
    let round = core::f32::consts::TAU;
    a - round * math::round(a / round)
}

/// From a body's own room, turned to `yaw`, to the world, and back.
fn out_of(v: V2, yaw: f32) -> V2 {
    let (s, c) = math::sin_cos(yaw);
    [v[0] * c + v[1] * s, v[1] * c - v[0] * s]
}

fn into(v: V2, yaw: f32) -> V2 {
    out_of(v, -yaw)
}

/// Where a body is in a round of its steps, 0 to 1 from where its left foot comes down.
///
/// A foot that bears slides by as much as the clip and the way it goes differ. So the round is driven by how far the
/// body has gone, and how far one round brings it is measured in the clip itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stride(pub f32);

impl Stride {
    /// `far` metres on, where a round of this gait brings a body of this size `round` metres. Returns where it was.
    pub fn goes(&mut self, far: f32, round: f32) -> f32 {
        let was = self.0;
        if round > 0.0 {
            self.0 = part(was + far / round);
        }
        was
    }

    /// Which foot came down on the way here from `was`: `falls` is where in the round each does, measured in the
    /// clip. One that is pushed back a little has not gone nearly all the way round, and is not heard.
    pub fn fell(&self, was: f32, falls: [f32; 2]) -> Option<usize> {
        let round = |to: f32| part(to - was);
        let went = round(self.0);
        if went >= 0.5 {
            return None;
        }
        falls
            .iter()
            .position(|&f| (1.0e-6..=went).contains(&round(f)))
    }
}

/// A foot: from where it steps and to where, turned which way, and how far on it is, 1 when it bears.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Foot {
    from: (V2, f32),
    to: (V2, f32),
    u: f32,
}

/// From where in a step the foot goes straight down.
const DOWN: f32 = 0.86;

impl Foot {
    fn now(&self) -> (V2, f32) {
        // Up first, then on, and down where it is to be.
        let u = ease((self.u - (1.0 - DOWN)) / (2.0 * DOWN - 1.0));
        let ((a, was), (b, yaw)) = (self.from, self.to);
        let at = [mix(a[0], b[0], u), mix(a[1], b[1], u)];
        (at, was + u * wrap(yaw - was))
    }
}

/// The body in this frame, as the rules have it and as its clip poses it.
#[derive(Clone, Copy, Debug)]
pub struct Posture {
    /// Where it is, and which way it is turned: 0 looks along +z.
    pub at: V2,
    /// See `at`.
    pub yaw: f32,
    /// How it goes over the ground, metres a second, and how it turns, radians a second.
    pub goes: V2,
    /// See `goes`.
    pub turns: f32,
    /// It stands, turns or shuffles in its guard: its feet are held. Else its clip carries them.
    pub stands: bool,
    /// Where the clip has its ankles and its hips, the left first, in its own room; up from the ground at `at`.
    pub ankles: [V3; 2],
    /// See `ankles`: where each leg begins.
    pub hips: [V3; 2],
    /// From hip to ankle when it is straight.
    pub leg: f32,
}

/// Where the feet are to be, in the body's own room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The left first.
    pub ankles: [V3; 2],
    /// How much further round than the body each foot is turned.
    pub yaw: [f32; 2],
    /// Move the hips so before the legs are bent.
    pub hips: V3,
}

/// The feet of one body from frame to frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stance {
    feet: Option<[Foot; 2]>,
    /// How far from its clip each was as it was let go, and seconds since.
    loose: ([V3; 2], f32),
}

/// The leg the measures below were found with.
const LEG: f32 = 0.72;
/// The most a foot goes up or down for the ground.
const STEEP: f32 = 0.35;
/// Seconds to go over from where the feet stood to where the clip has them.
const LETS_GO: f32 = 0.16;

impl Stance {
    /// It is in the air, lies down or is suddenly somewhere else: nothing of it stands.
    pub fn forget(&mut self) {
        *self = Stance {
            feet: None,
            loose: ([[0.0; 3]; 2], LETS_GO),
        };
    }

    /// Whether both feet bear.
    pub fn rests(&self) -> bool {
        self.feet.is_some_and(|f| f.iter().all(|f| f.u >= 1.0))
    }

    /// A frame, `dt` seconds on. `ground` is how high it is at a place.
    pub fn step(&mut self, b: &Posture, ground: &dyn Fn(V2) -> f32, dt: f32) -> Placed {
        let own = ground(b.at);
        let under = |p: V3| {
            let q = out_of([p[0], p[2]], b.yaw);
            [b.at[0] + q[0], b.at[1] + q[1]]
        };
        if !b.stands {
            return self.carried(b, dt, &|p| ground(under(p)) - own);
        }
        let much = b.leg / LEG;
        let quick = math::sqrt(much.max(0.0)).clamp(0.4, 1.1);
        let speed = math::sqrt(b.goes[0] * b.goes[0] + b.goes[1] * b.goes[1]);
        let pace = speed.min(3.0);
        // Seconds a step takes, and how far a foot may be from where the clip has it before it takes one.
        let long = quick * mix(0.27, 0.19, (pace + 0.25 * b.turns.abs()).min(1.0));
        let far = if pace > 0.3 {
            0.4 * pace * long
        } else {
            0.12 * much
        };
        let wants = b.ankles.map(under);
        let mut feet = self.feet.unwrap_or_else(|| {
            wants.map(|w| Foot {
                from: (w, b.yaw),
                to: (w, b.yaw),
                u: 1.0,
            })
        });
        let off = |k: usize| {
            let ((p, yaw), w) = (feet[k].to, wants[k]);
            let (dx, dz) = (w[0] - p[0], w[1] - p[1]);
            math::sqrt(dx * dx + dz * dz) / far + wrap(b.yaw - yaw).abs() / 0.6
        };
        // One at a time, the one that is farthest off.
        let k = usize::from(off(1) > off(0));
        if feet.iter().all(|f| f.u >= 1.0) && off(k) > 1.0 {
            feet[k].from = feet[k].to;
            feet[k].u = 0.0;
        }
        let mut low = 0.0f32;
        for (f, w) in feet.iter_mut().zip(wants) {
            if f.u < 1.0 {
                f.u = (f.u + dt / long).min(1.0);
                if f.u < DOWN {
                    // To where it will be under the body halfway through the step that comes after. Once it is on
                    // its way straight down that is settled.
                    let on = long * (1.0 - f.u + 0.55);
                    f.to = ([w[0] + on * b.goes[0], w[1] + on * b.goes[1]], b.yaw);
                }
            }
            low = low.min(ground(f.now().0) - own);
        }
        let lifts = feet.map(|f| 0.075 * much * math::sin(PI * f.u).max(0.0));
        // The hips go over the foot that bears, and down to the lower one.
        let left = (b.hips[0][0] - b.hips[1][0]).signum();
        let over = 0.35 * left * (lifts[1] - lifts[0]);
        let down = low.max(-STEEP) - 0.25 * (lifts[0] + lifts[1]);
        let ankles: [V3; 2] = core::array::from_fn(|k| {
            let at = feet[k].now().0;
            let q = into([at[0] - b.at[0], at[1] - b.at[1]], b.yaw);
            let up = (ground(at) - own).clamp(-STEEP, STEEP) + lifts[k];
            [q[0], b.ankles[k][1] + up, q[1]]
        });
        // And so much lower that both reach where they stand.
        let mut short = 0.0f32;
        for (hip, to) in b.hips.iter().zip(ankles) {
            let (x, z) = (hip[0] + over - to[0], hip[2] - to[2]);
            let long = 0.992 * b.leg;
            let reach = math::sqrt((long * long - x * x - z * z).max(0.0));
            short = short.max(hip[1] + down - to[1] - reach);
        }
        for ((o, to), was) in self.loose.0.iter_mut().zip(ankles).zip(b.ankles) {
            *o = core::array::from_fn(|i| to[i] - was[i]);
        }
        self.loose.1 = 0.0;
        self.feet = Some(feet);
        Placed {
            ankles,
            yaw: feet.map(|f| wrap(f.now().1 - b.yaw)),
            hips: [over, down - short.min(0.12 * much), 0.0],
        }
    }

    /// Its clip carries the feet: only up and down with the ground, and softly over from where they stood.
    fn carried(&mut self, b: &Posture, dt: f32, up: &dyn Fn(V3) -> f32) -> Placed {
        self.feet = None;
        let (off, since) = self.loose;
        let k = 1.0 - ease(since / LETS_GO);
        self.loose.1 = (since + dt).min(LETS_GO);
        let ups = b.ankles.map(|p| up(p).clamp(-STEEP, STEEP));
        let low = ups[0].min(ups[1]).min(0.0);
        Placed {
            ankles: core::array::from_fn(|f| {
                let (p, o) = (b.ankles[f], off[f]);
                // What it stood lower or higher for the ground is in `ups`.
                [p[0] + k * o[0], p[1] + ups[f], p[2] + k * o[2]]
            }),
            yaw: [0.0; 2],
            hips: [0.0, 0.8 * low, 0.0],
        }
    }
}

/// A figure's two legs and what carries them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Legs {
    pub(crate) hips: usize,
    /// The left first.
    pub(crate) legs: [Limb; 2],
}

impl Legs {
    /// By the names of the joints: the hips, and each leg's thigh, shin and
    /// foot. `None` when it has no such joint, or they do not hang on each
    /// other.
    pub fn find(asset: &Asset<'_>, hips: &str, left: [&str; 3], right: [&str; 3]) -> Option<Self> {
        Some(Legs {
            hips: asset.node(hips)?,
            legs: [Limb::find(asset, left)?, Limb::find(asset, right)?],
        })
    }

    /// By the names the usual tools give them: those that rig a figure by
    /// themselves, and Blender's.
    pub fn usual(asset: &Asset<'_>) -> Option<Self> {
        const NAMES: [(&str, [&str; 3], [&str; 3]); 4] = [
            (
                "Hips",
                ["LeftUpLeg", "LeftLeg", "LeftFoot"],
                ["RightUpLeg", "RightLeg", "RightFoot"],
            ),
            (
                "mixamorig:Hips",
                [
                    "mixamorig:LeftUpLeg",
                    "mixamorig:LeftLeg",
                    "mixamorig:LeftFoot",
                ],
                [
                    "mixamorig:RightUpLeg",
                    "mixamorig:RightLeg",
                    "mixamorig:RightFoot",
                ],
            ),
            (
                "spine",
                ["thigh.L", "shin.L", "foot.L"],
                ["thigh.R", "shin.R", "foot.R"],
            ),
            (
                "pelvis",
                ["thigh_l", "calf_l", "foot_l"],
                ["thigh_r", "calf_r", "foot_r"],
            ),
        ];
        NAMES
            .iter()
            .find_map(|(hips, left, right)| Self::find(asset, hips, *left, *right))
    }
}

/// Where the rules have a body in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct On {
    /// Where on the ground.
    pub at: V2,
    /// Which way it is turned: 0 looks along +z.
    pub yaw: f32,
    /// How it goes over the ground, metres a second.
    pub goes: V2,
    /// How it turns, radians a second.
    pub turns: f32,
    /// It stands, turns or shuffles: its feet are held where they are. Else
    /// its clip carries them, and they only follow the ground.
    pub stands: bool,
}

/// The feet of one figure, from frame to frame.
#[derive(Clone, Copy, Debug)]
pub struct Feet {
    legs: Legs,
    stance: Stance,
    /// How many times its own size the figure is drawn.
    pub size: f32,
}

impl Feet {
    /// Of a figure with these legs.
    pub fn new(legs: Legs) -> Self {
        Feet {
            legs,
            stance: Stance::default(),
            size: 1.0,
        }
    }

    /// See [`Stance::forget`].
    pub fn forget(&mut self) {
        self.stance.forget();
    }

    /// See [`Stance::rests`].
    pub fn rests(&self) -> bool {
        self.stance.rests()
    }

    /// Bends the legs of `pose` so that the feet are where they are to be.
    /// The figure is then drawn at `on.at`, at the ground's height there.
    pub fn stand(
        &mut self,
        asset: &Asset<'_>,
        pose: &mut Pose,
        on: &On,
        ground: &dyn Fn(V2) -> f32,
        dt: f32,
    ) {
        let size = self.size.max(1.0e-3);
        let big = |p: V3| p.map(|v| v * size);
        let small = |p: V3| p.map(|v| v / size);
        let chains = self.legs.legs.map(|l| l.points(asset, pose));
        let posture = Posture {
            at: on.at,
            yaw: on.yaw,
            goes: on.goes,
            turns: on.turns,
            stands: on.stands,
            ankles: chains.map(|c| big(c[2])),
            hips: chains.map(|c| big(c[0])),
            leg: size * limb::long(&chains[0]),
        };
        let placed = self.stance.step(&posture, ground, dt);
        limb::shift(asset, pose, self.legs.hips, small(placed.hips));
        for (k, leg) in self.legs.legs.iter().enumerate() {
            // The knee goes the way it goes in the clip, or ahead.
            let [hip, knee, ankle] = chains[k];
            let middle = space::scale(space::add(hip, ankle), 0.5);
            let pole = space::add(space::sub(knee, middle), [0.0, 0.0, 0.02]);
            leg.reach(asset, pose, small(placed.ankles[k]), pole, placed.yaw[k]);
        }
    }
}

/// What a clip that walks or runs is, for one figure: measured, not guessed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// Seconds a round takes.
    pub long: f32,
    /// Metres a round brings it over the ground.
    pub round: f32,
    /// Where in the round each foot comes down, the left first, 0 to 1.
    pub falls: [f32; 2],
    /// How fast a foot that bears slides when the body goes at the clip's own
    /// even speed, metres a second: what is left to see with [`Stride`].
    pub slips: f32,
    /// How low and how high over the ground the soles are.
    pub sole: [f32; 2],
}

/// A foot is on the ground while it is no higher over its lowest than this
/// much of how high it goes, or than [`LEAST`] metres.
const BEARS: f32 = 0.08;
const LEAST: f32 = 0.015;

/// The middle one of them, in order.
fn middle(mut all: Vec<f32>) -> f32 {
    all.sort_unstable_by(f32::total_cmp);
    let n = all.len();
    if n == 0 {
        return 0.0;
    }
    0.5 * (all[(n - 1) / 2] + all[n / 2])
}

/// Which of them is lowest.
fn lowest(points: &[V3]) -> Option<usize> {
    let by = |a: &(usize, &V3), b: &(usize, &V3)| a.1[1].total_cmp(&b.1[1]);
    points.iter().enumerate().min_by(by).map(|(k, _)| k)
}

/// Measures clip `clip` of `asset`, in the steps of a sixtieth of a second a
/// game draws it in. `None` for a clip it does not have, or of no length. The
/// soles are the corners the feet move, bent as they are drawn; a figure
/// without any there is measured by its ankles.
///
/// It takes too much for a page's frame: `vy-dev gait` prints it, for the
/// page to have as numbers.
pub fn measure(asset: &Asset<'_>, clip: &str, legs: &Legs) -> Option<Measure> {
    let clip = asset.clip(clip)?;
    let long = asset.clips[clip].duration;
    if !(long > 0.05 && long < 60.0) {
        return None;
    }
    let steps = (math::ceil(60.0 * long) as usize).max(8);
    // How low each foot is in every step, and how its sole goes under the
    // hips from there to the next.
    let mut lows: [Vec<f32>; 2] = [Vec::new(), Vec::new()];
    let mut goes: [Vec<V2>; 2] = [Vec::new(), Vec::new()];
    let corners = legs.legs.map(|l| limb::corners(asset, l.end()));
    let mut was: [(Vec<V3>, V3); 2] = [(Vec::new(), [0.0; 3]), (Vec::new(), [0.0; 3])];
    let dt = long / steps as f32;
    for k in 0..=steps {
        let mut pose = asset.rest();
        asset.sample(clip, dt * k as f32, &mut pose);
        let world = asset.world(&pose);
        let origin = |n: usize| [world[n][3], world[n][7], world[n][11]];
        let hips = origin(legs.hips);
        for f in 0..2 {
            let mut sole: Vec<V3> = corners[f].iter().map(|c| c.at(asset, &world)).collect();
            if sole.is_empty() {
                sole.push(origin(legs.legs[f].end()));
            }
            // The corner that was lowest, and where the same one is now: the
            // lowest itself leaps from heel to toe.
            if let Some(low) = lowest(&was[f].0) {
                let d = space::sub(sole[low], was[f].0[low]);
                let d = space::sub(d, space::sub(hips, was[f].1));
                goes[f].push([-d[0] / dt, -d[2] / dt]);
            }
            lows[f].push(lowest(&sole).map_or(0.0, |k| sole[k][1]));
            was[f] = (sole, hips);
        }
    }
    let all = || lows.iter().flatten().copied();
    let sole = [
        all().fold(f32::MAX, f32::min),
        all().fold(f32::MIN, f32::max),
    ];
    // On the ground is as near its lowest as the way it goes up says: a
    // runner's foot is down for a frame or three.
    let most = lows.each_ref().map(|l| {
        let (lo, hi) = l
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
        lo + (BEARS * (hi - lo)).max(LEAST)
    });
    let bears = |f: usize, k: usize| lows[f][k] <= most[f];
    let mut speeds: Vec<V2> = Vec::new();
    for (f, goes) in goes.iter().enumerate() {
        let held = |k: &usize| bears(f, *k) && bears(f, *k + 1);
        let had = speeds.len();
        speeds.extend((0..steps).filter(held).map(|k| goes[k]));
        if speeds.len() == had {
            // It touches the ground and is gone: to there and from there.
            let by = |a: &usize, b: &usize| lows[f][*a].total_cmp(&lows[f][*b]);
            let at = (0..steps).min_by(by).unwrap_or(0);
            speeds.extend([goes[(at + steps - 1) % steps], goes[at]]);
        }
    }
    // The middle one, not the mean: at both ends of a step the foot is low
    // but on its way, and those few would weigh as much as all the rest.
    let mean = [0, 1].map(|k| middle(speeds.iter().map(|v| v[k]).collect()));
    let off = |v: &V2| {
        let (x, z) = (v[0] - mean[0], v[1] - mean[1]);
        math::sqrt(x * x + z * z)
    };
    let slips = middle(speeds.iter().map(off).collect());
    let falls = [0, 1].map(|f| {
        // The step that begins to bear after the longest time in the air.
        let mut best = (0, 0);
        let mut air = 0;
        for k in 0..2 * steps {
            if bears(f, k % steps) {
                if air > best.0 {
                    best = (air, k % steps);
                }
                air = 0;
            } else {
                air += 1;
            }
        }
        best.1 as f32 / steps as f32
    });
    Some(Measure {
        long,
        round: math::sqrt(mean[0] * mean[0] + mean[1] * mean[1]) * long,
        falls,
        slips,
        sole,
    })
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
