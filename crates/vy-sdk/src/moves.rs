//! How a body moves that fights ([`Fighter`]): which of a figure's clips it
//! is in and when, what its weight does to it, and how it goes from one
//! thing to the next.
//!
//! A clip alone is a recording: played as it is it knows nothing of when the
//! rules say that a blow bites, how fast one runs or that something hard was
//! struck. All that is laid on the clips here, and it is what makes a figure
//! feel alive in the hand:
//!
//! - **A blow** is drawn back quickly, held for a breath, let go faster and
//!   faster until it bites, just when the rules say so, carried through and
//!   gathered in ([`Cut`]). The hips go before the shoulders, the weight goes
//!   back and then ahead, and the feet stay where they stand.
//! - **A run** goes from a walk to a rush by how fast the body is, driven by
//!   how far it comes; it leans into a turn and ahead as it starts.
//! - **A landing** is taken with the knees, a blow that is met with the back,
//!   and one that hurts throws the body the way it came.
//! - **At ease** it breathes and looks about.
//!
//! It is one call a frame, [`Moves::frame`], for a figure whose joints have
//! the usual names (`Hips`, `Spine02`, `Spine`, `Head`, `RightArm`,
//! `LeftUpLeg` …) and whose clips are named in [`Clips`].

use vy_rules::fight::{self, Arms, Does, Fighter};
use vy_rules::math::{exp, floor, sin, sin_cos, sqrt};
use vy_rules::walk::V2;

use crate::asset::{Asset, Pose, M34};
use crate::error::VyError;
use crate::figure::Figure;
use crate::gait::{Feet, Legs, On, Stride};
use crate::limb::{self, after, back, even, Quat, STILL};
use crate::space::{add, columns, sub, V3};

const PI: f32 = core::f32::consts::PI;
/// How fast it leaves the ground, metres a second: for how far on it is in a
/// leap.
const LEAPS: f32 = 5.4;
/// How long a landing is taken with the knees, and is seen.
const SOFT: f32 = 0.34;
const LANDS: f32 = 0.55;
/// How long one who parries and one who bears a blow is seen in it.
const PARRIES: f32 = 0.62;
const BORNE: f32 = 0.5;
/// How quickly it comes round to where a blow goes, radians a second: the
/// rules turn it at once.
const ROUND: f32 = 30.0;
/// How far its upper lids turn to shut its eyes, radians.
const LID: f32 = 0.61;

fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// How far shut its eyes are, 0 to 1: a blink now and then, and at times two
/// in a row. For a figure that has a joint `lock` between its eyes, which
/// both its upper lids hang on.
fn blink(time: f32) -> f32 {
    let t = time % 7.9;
    let at = |begins: f32| {
        let u = (t - begins) / 0.18;
        if (0.0..1.0).contains(&u) {
            sin(PI * u)
        } else {
            0.0
        }
    };
    at(1.3).max(at(4.6)).max(at(4.95))
}

/// The turn `a` less whole rounds, −π to π.
fn wrap(a: f32) -> f32 {
    a - 2.0 * PI * floor(a / (2.0 * PI) + 0.5)
}

/// Turned `x` about what goes across (ahead and down), then `z` about what
/// goes ahead, then `y` about the plumb line.
fn turned(x: f32, y: f32, z: f32) -> Quat {
    let half = |v: f32| match v {
        0.0 => (0.0, 1.0),
        _ => sin_cos(0.5 * v),
    };
    let ((sx, cx), (sy, cy), (sz, cz)) = (half(x), half(y), half(z));
    after(
        after([0.0, sy, 0.0, cy], [0.0, 0.0, sz, cz]),
        [sx, 0.0, 0.0, cx],
    )
}

/// What all above node `n` have turned together.
fn above(asset: &Asset<'_>, pose: &Pose, n: usize) -> Quat {
    let mut all = STILL;
    let mut up = asset.nodes[n].parent;
    while let Some(k) = up.map(usize::from) {
        all = after(pose.local[k].r, all);
        up = asset.nodes[k].parent;
    }
    even(all)
}

/// Turns the joint `name` by `q` about the axes of the figure's own room: x
/// to its left, y up and z ahead. A joint it does not have is let be.
pub fn turn(pose: &mut Pose, asset: &Asset<'_>, name: &str, x: f32, y: f32, z: f32) {
    if let Some(n) = asset.node(name) {
        let over = above(asset, pose, n);
        let q = after(back(over), after(turned(x, y, z), over));
        pose.local[n].r = after(q, pose.local[n].r);
    }
}

/// `pose` moved `w`, 0 to 1, of the way to `other`, with every turn whole
/// after it: halfway between two it is less than one, and a foot that is
/// reckoned with such is some fingers over where it is drawn.
pub fn blends(pose: &mut Pose, other: &Pose, w: f32) {
    pose.blend(other, w);
    for l in &mut pose.local {
        l.r = even(l.r);
    }
}

/// Does `what` to a pose, and has both feet where they were before it, turned
/// as they were: a body that leans, sinks and turns over feet that stand.
pub fn planted(pose: &mut Pose, asset: &Asset<'_>, legs: &Legs, what: impl FnOnce(&mut Pose)) {
    let had = legs.legs.map(|l| {
        let n = l.end();
        let turns = after(above(asset, pose, n), pose.local[n].r);
        (l.points(asset, pose), turns)
    });
    what(pose);
    for (leg, (at, turns)) in legs.legs.iter().zip(had) {
        // The knee goes the way it went, and a straight leg's goes ahead.
        let out = sub(at[1], at[0]);
        let pole = add(out, [0.0, 0.0, 0.2 * crate::space::length(out)]);
        leg.reach(asset, pose, at[2], pole, 0.0);
        let n = leg.end();
        pose.local[n].r = after(back(above(asset, pose, n)), turns);
    }
}

/// One blow in its clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// The clip.
    pub clip: &'static str,
    /// Where in it the blow begins, is all drawn back, bites, has gone as far
    /// as it goes, and is over, in seconds.
    pub at: [f32; 5],
    /// Which way it winds up: 1 with its right shoulder back, −1 with that
    /// ahead, and less where it goes straight down.
    pub side: f32,
    /// How much of it is downwards.
    pub down: f32,
    /// What part of the time to its bite it lets go after, and how suddenly.
    pub lets: [f32; 2],
}

const LETS: [f32; 2] = [0.60, 0.4];
/// What part of the time until it lets go one takes to draw it back; and
/// what part of the rest it is carried through in, and held.
const DRAWN: f32 = 0.7;
const THROUGH: f32 = 0.30;
const HELD: f32 = 0.50;

/// Where in a blow one is: between which two of its five moments, and how
/// far; how much it is wound up, and how much of its weight is in it.
#[derive(Clone, Copy, Debug)]
struct Now {
    k: usize,
    u: f32,
    winds: f32,
    /// How far its hips have come round, and its shoulders after them.
    leads: f32,
    comes: f32,
    hits: f32,
    since: f32,
    /// How far it has come back to how it stands.
    ends: f32,
    rate: f32,
}

impl Now {
    /// `t` seconds into a blow that bites at `bite` and is `long`; `held` if
    /// it was drawn back before that.
    fn of(c: &Cut, t: f32, (bite, long): (f32, f32), held: bool) -> Now {
        let [lets, sudden] = c.lets;
        let (lets, drawn) = (lets * bite, DRAWN * lets * bite);
        let part = |a: f32, z: f32| ((t - a) / (z - a).max(1e-3)).clamp(0.0, 1.0);
        let rest = long - bite;
        let mut n = Now {
            k: 0,
            u: 0.0,
            winds: 1.0,
            leads: 0.0,
            comes: 0.0,
            hits: 0.0,
            since: t - bite,
            ends: 0.0,
            rate: 30.0,
        };
        if t < lets {
            let u = part(0.0, drawn);
            let drawn = 1.0 - (1.0 - u) * (1.0 - u);
            if held {
                // A little farther back still, and up on its toes.
                (n.u, n.winds) = (1.0, 1.0 + 0.7 * sin(0.5 * PI * u));
            } else {
                // It never quite stands still.
                let creeps = part(DRAWN * lets, lets);
                (n.u, n.winds) = (0.86 * drawn + 0.14 * creeps, drawn);
            }
        } else if t < bite {
            let u = part(lets, bite);
            (n.k, n.u) = (1, u * mix(1.0, u, sudden));
            n.leads = 1.0 - (1.0 - u) * (1.0 - u);
            n.comes = n.u;
            n.winds = (1.0 - n.u) * if held { 1.7 } else { 1.0 };
            n.hits = u * u * u;
            n.rate = 150.0;
        } else {
            let ends = ease(part(bite + HELD * rest, long));
            n.winds = 0.0;
            n.hits = (1.0 - 0.25 * part(bite, bite + HELD * rest)) * (1.0 - ends);
            (n.leads, n.comes) = (1.0 - ends, 1.0 - ends);
            if t < bite + THROUGH * rest {
                let u = 1.0 - part(bite, bite + THROUGH * rest);
                (n.k, n.u) = (2, 1.0 - u * u * sqrt(u));
                n.rate = 150.0;
            } else {
                // Held where it came to, and then gathered in.
                let creeps = 0.12 * part(bite + THROUGH * rest, bite + HELD * rest);
                (n.k, n.u) = (3, creeps + 0.88 * ends);
                (n.ends, n.rate) = (ends, 40.0);
            }
        }
        n
    }

    /// Held back, `t` seconds into that, the more the longer.
    fn held(t: f32) -> Now {
        let more = (t / 0.9).min(1.2);
        Now {
            k: 0,
            u: 0.8 * ease(t / 0.22) + 0.2 * more.min(1.0),
            winds: ease(t / 0.22) * (0.75 + 0.45 * more),
            leads: 0.0,
            comes: 0.0,
            hits: 0.0,
            since: -1.0,
            ends: 0.0,
            rate: 26.0,
        }
    }

    fn at(&self, m: &[f32; 5]) -> f32 {
        mix(m[self.k], m[(self.k + 1).min(4)], self.u)
    }
}

/// The weight in a blow: back on its heels, the hips round before the
/// shoulders, ahead and down as it bites; and its eyes on who it strikes.
fn bears(pose: &mut Pose, asset: &Asset<'_>, c: &Cut, n: &Now, hard: f32, hand: f32) {
    let (w, h) = (hard * n.winds, hard * n.hits);
    // What is left of the shock after it bit.
    let rings = if n.since > 0.0 {
        exp(-13.0 * n.since) * sin(46.0 * n.since)
    } else {
        0.0
    };
    let by = [
        0.0,
        -0.045 * w - 0.10 * h * c.down.max(0.25) + 0.03 * hard * rings,
        -0.09 * w + 0.13 * h,
    ];
    shift(pose, asset, "Hips", by);
    let side = hand * c.side * hard;
    let hips = side * (-0.24 * n.winds + 0.22 * n.leads);
    let round = side * (-0.26 * n.winds + 0.24 * n.comes);
    let on = -0.13 * w * (0.4 + c.down.max(0.0)) + 0.20 * c.down * h + 0.05 * hard * rings;
    turn(pose, asset, "Hips", 0.3 * on, hips, 0.0);
    turn(pose, asset, "Spine02", 0.4 * on, 0.4 * round, 0.0);
    turn(pose, asset, "Spine", 0.5 * on, 0.7 * round, 0.0);
    turn(
        pose,
        asset,
        "Head",
        -0.8 * on,
        -0.75 * (hips + 1.1 * round),
        0.0,
    );
}

fn shift(pose: &mut Pose, asset: &Asset<'_>, name: &str, by: V3) {
    if let Some(n) = asset.node(name) {
        limb::shift(asset, pose, n, by);
    }
}

/// What the clips of a figure are called, and how its blows go in them. One
/// it does not have is stood in for by [`Clips::ready`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clips {
    /// On its guard, and at ease when nothing has happened for a while.
    pub ready: &'static str,
    /// At ease.
    pub idle: &'static str,
    /// The three gaits: all with the left foot down at the same part of a
    /// round.
    pub walk: &'static str,
    /// A run.
    pub run: &'static str,
    /// A rush.
    pub rush: &'static str,
    /// With its guard up, and where in the clip that is.
    pub guard: (&'static str, f32),
    /// A leap: from where to where it is in the air, and from the landing on.
    pub leap: (&'static str, [f32; 4]),
    /// A roll: where it goes down, is on its way round, is round, and is up.
    pub roll: (&'static str, [f32; 4]),
    /// Down out of a leap: in the air, where it strikes, and up again.
    pub slam: (&'static str, [f32; 3]),
    /// Struck to the ground: what is kept of its beginning, from where it
    /// goes on, and where it lies.
    pub falls: (&'static str, [f32; 3]),
    /// The quick blows in a row.
    pub quick: &'static [Cut],
    /// The heavy one.
    pub heavy: Cut,
    /// A blow thrown aside. Without one its guard's clip is bent to it.
    pub parry: Option<&'static str>,
    /// The clips are made in the rules' own time, with their weight in them
    /// (`verktyg/svard.py` in the client's own repository writes such): each
    /// is played as it is from where the rules begin, and is gone on with
    /// after them for as long as nothing else is done. A blow bites at the
    /// third of its moments, the heavy one is held at the first of its, and
    /// the last of a clip's is where it ends.
    pub own: bool,
}

impl Clips {
    /// The clips of a swordsman as the large game has them.
    pub const SWORD: Clips = Clips {
        ready: "Vakt",
        idle: "Star",
        walk: "Ga",
        run: "Spring",
        rush: "Rusa",
        guard: ("Skydd", 0.4),
        leap: ("Hopp", [0.56, 1.12, 1.26, 1.8]),
        roll: ("Rulla", [0.56, 0.80, 1.52, 1.84]),
        slam: ("Nedslag", [1.0, 1.27, 2.1]),
        falls: ("Faller", [0.44, 1.42, 2.95]),
        quick: &[
            Cut {
                clip: "Hugg",
                at: [0.30, 0.42, 0.56, 0.78, 1.15],
                side: 1.0,
                down: 0.35,
                lets: LETS,
            },
            Cut {
                clip: "Hugg2",
                at: [1.00, 1.10, 1.38, 1.56, 1.80],
                side: -1.0,
                down: 0.2,
                lets: LETS,
            },
            Cut {
                clip: "Snurr",
                at: [0.30, 0.45, 0.97, 1.18, 1.60],
                side: 0.4,
                down: 0.5,
                lets: [0.36, 0.7],
            },
        ],
        heavy: Cut {
            clip: "Slag",
            at: [0.95, 1.32, 1.56, 1.68, 1.87],
            side: 0.25,
            down: 0.6,
            lets: [0.60, 0.5],
        },
        parry: None,
        own: false,
    };
}

/// How far a round of each gait brings the body, and how long it is, metres
/// and seconds: `vy-dev gait` measures it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steps {
    /// Of the walk.
    pub walk: [f32; 2],
    /// Of the run.
    pub run: [f32; 2],
    /// Of the rush.
    pub rush: [f32; 2],
}

/// Where a body is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stands {
    /// Where on the ground.
    pub at: V2,
    /// How high over it.
    pub y: f32,
    /// Nothing threatens it: it may be at ease.
    pub calm: bool,
}

/// How a pose is to be gone over to: the clip it is in, how much of the way
/// in a second, how high the body is, and how tall.
struct To {
    clip: &'static str,
    pose: Pose,
    rate: f32,
    high: f32,
    tall: f32,
    cuts: bool,
}

/// What is remembered of one from frame to frame.
pub struct Moves {
    clips: &'static Clips,
    steps: Steps,
    legs: Legs,
    feet: Feet,
    stride: Stride,
    was: Option<(V2, f32, f32)>,
    faces: f32,
    /// Metres a second, which way, how quickly that grows, and radians.
    speed: f32,
    goes: V2,
    push: f32,
    turns: f32,
    rises: f32,
    /// How much of a rush, and how much of a walk.
    rush: f32,
    slow: f32,
    aloft: f32,
    landed: f32,
    hard: f32,
    idle: f32,
    /// What it did in the last frame, how far on it was, and for how long.
    did: (&'static str, f32, f32),
    fell: Option<usize>,
    cuts: bool,
    /// The clip it goes on with after what the rules have done, and where in
    /// it it is.
    tail: Option<(&'static str, f32)>,
    /// How much shorter it came in a blow than its clip steps: somebody
    /// stands in its way.
    short: f32,
    /// How fast it went since the last frame.
    raw: f32,
    /// 1 when its left is along x, as a figure read as it was drawn has it,
    /// and −1 when it is turned as in a mirror, and right-handed on screen.
    hand: f32,
}

impl Moves {
    /// For the figure of `asset`. `None` when its hips and legs do not have
    /// the usual names, or it has no clip to stand ready in ([`Clips::ready`]),
    /// which is what is seen in the place of others it lacks.
    pub fn new(asset: &Asset<'_>, clips: &'static Clips, steps: Steps) -> Option<Self> {
        let legs = Legs::usual(asset)?;
        asset.clip(clips.ready)?;
        let hips = legs.legs.map(|l| l.points(asset, &asset.rest())[0][0]);
        Some(Moves {
            clips,
            steps,
            legs,
            feet: Feet::new(legs),
            stride: Stride::default(),
            was: None,
            faces: 0.0,
            speed: 0.0,
            goes: [0.0; 2],
            push: 0.0,
            turns: 0.0,
            rises: 0.0,
            rush: 0.0,
            slow: 1.0,
            aloft: 0.0,
            landed: 9.0,
            hard: 0.0,
            idle: 0.0,
            did: ("", 0.0, 0.0),
            fell: None,
            cuts: false,
            tail: None,
            short: 0.0,
            raw: 0.0,
            hand: if hips[0] < hips[1] { -1.0 } else { 1.0 },
        })
    }

    /// What it has in its hand cuts through the air just now: for the light
    /// behind a blade.
    pub fn cuts(&self) -> bool {
        self.cuts
    }

    /// The foot that came down in this frame, the left one 0: for a step to
    /// be heard and dust to rise.
    pub fn fell(&self) -> Option<usize> {
        self.fell
    }

    /// How fast it goes, metres a second.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// How hard it came down if that was in this frame, 0 to 1.
    pub fn landed(&self) -> Option<f32> {
        (self.landed == 0.0).then_some(self.hard)
    }

    /// Forgets how it went: it is somewhere else, as another.
    pub fn forget(&mut self) {
        self.feet.forget();
        self.stride = Stride::default();
        (self.was, self.did, self.fell) = (None, ("", 0.0, 0.0), None);
        (self.speed, self.goes, self.push, self.turns) = (0.0, [0.0; 2], 0.0, 0.0);
        (self.aloft, self.landed, self.idle) = (0.0, 9.0, 0.0);
        (self.tail, self.short, self.raw) = (None, 0.0, 0.0);
    }

    /// A frame more: `f` as the rules have it, `b` where it is drawn. `fig`
    /// is posed and put there, with its feet on `ground`. `time` is the
    /// page's, for what only goes on, and `dt` what has gone since the last
    /// frame.
    pub fn frame(
        &mut self,
        fig: &mut Figure<'_>,
        (f, arms): (&Fighter, &Arms),
        b: &Stands,
        ground: &dyn Fn(V2) -> f32,
        (time, dt): (f32, f32),
    ) -> Result<(), VyError> {
        let dt = dt.max(0.001);
        self.feels(f, b, dt);
        if self.clips.own {
            self.goes_on(fig, f, arms, dt);
        }
        let yaw = self.faces;
        let mut to = self.to(fig, f, arms, b, time)?;
        self.cuts = to.cuts;
        let asset = fig.asset();
        let c = self.clips;
        let lifted = b.y > 0.02 || matches!(f.does, Does::Dives);
        if lifted {
            // The rules say how high it is, and not the clip.
            let n = self.legs.hips;
            let rest = asset.rest().local[n].t[1];
            to.pose.local[n].t[1] = to.pose.local[n].t[1].min(rest);
            if to.clip == c.leap.0 {
                self.floats(&mut to.pose, asset, b.y);
            }
        }
        let still = f.does == Does::Goes && self.speed < 0.3 || f.does == Does::Guards;
        if still && !lifted {
            if self.landed >= LANDS {
                // It breathes; and leans back out of a run.
                turn(
                    &mut to.pose,
                    asset,
                    "Spine01",
                    -0.012 * sin(2.4 * time),
                    0.0,
                    0.0,
                );
                let leans = (0.012 * self.push).clamp(-0.22, 0.0);
                turn(&mut to.pose, asset, "Hips", leans, 0.0, 0.0);
            }
            let thrown = c.parry.is_some() && f.met[0] < PARRIES;
            if !thrown && (f.met[0] < PARRIES || f.met[1] < BORNE || f.does == Does::Guards) {
                planted(&mut to.pose, asset, &self.legs, |p| {
                    meets(p, asset, f, self.hand)
                });
            }
            if f.met[0] < 0.3 || f.met[1] < 0.2 {
                to.rate = 90.0;
            }
        }
        let shut = if f.does == Does::Lies {
            1.0
        } else {
            blink(time)
        };
        if shut > 0.0 {
            turn(&mut to.pose, asset, "lock", LID * shut, 0.0, 0.0);
        }
        // It goes over to what it does, and is then all in it: one that was
        // always on the way there would slip with its feet and strike short.
        let (did, moment, since) = self.did;
        let since = if did == to.clip && f.t >= moment {
            since + dt
        } else {
            0.0
        };
        self.did = (to.clip, f.t, since);
        let w = (1.0 - exp(-to.rate * dt)).max(ease(0.3 * since * to.rate - 0.4));
        let y = ground(b.at) + b.y + to.high;
        let (s, cs) = sin_cos(yaw);
        // As much narrower as it is taller.
        let (wide, tall) = (1.0 / sqrt(to.tall), to.tall);
        let at: M34 = columns(
            [cs * wide, 0.0, -s * wide],
            [0.0, tall, 0.0],
            [s * wide, 0.0, cs * wide],
            [b.at[0], y, b.at[1]],
        );
        let rolls = matches!(f.does, Does::Rolls | Does::Lies | Does::Slams);
        if lifted || rolls || to.high > 0.01 {
            self.feet.forget();
            fig.go(to.pose, w, at);
            return Ok(());
        }
        let on = On {
            at: b.at,
            yaw,
            goes: self.goes,
            turns: self.turns,
            // One who cannot come where his blow would take him keeps his feet
            // where they are.
            stands: still || self.short > 0.10 || matches!(f.does, Does::Hurts | Does::Holds),
        };
        fig.stands(to.pose, w, at, &mut self.feet, &on, ground, dt);
        Ok(())
    }

    /// What its way since the last frame does to it.
    fn feels(&mut self, f: &Fighter, b: &Stands, dt: f32) {
        self.fell = None;
        let Some((at, y, yaw)) = self.was.replace((b.at, b.y, f.yaw)) else {
            self.faces = f.yaw;
            return;
        };
        let (dx, dz) = (b.at[0] - at[0], b.at[1] - at[1]);
        let far = sqrt(dx * dx + dz * dz);
        if far > 2.0 {
            // It is somewhere else at once: nothing of that was walked.
            self.forget();
            (self.was, self.faces) = (Some((b.at, b.y, f.yaw)), f.yaw);
            return;
        }
        let most = ROUND * dt;
        self.faces += wrap(f.yaw - self.faces).clamp(-most, most);
        self.raw = far / dt;
        let w = 1.0 - exp(-14.0 * dt);
        let was = self.speed;
        self.speed += (far / dt - self.speed) * w;
        for (v, d) in self.goes.iter_mut().zip([dx, dz]) {
            *v += (d / dt - *v) * w;
        }
        let push = ((self.speed - was) / dt).clamp(-24.0, 24.0);
        self.push += (push - self.push) * (1.0 - exp(-11.0 * dt));
        self.turns += (wrap(f.yaw - yaw) / dt - self.turns) * w;
        // Which gait, and how far a round of it brings it.
        let s = &self.steps;
        let rush = ((self.speed - 5.9) / 1.2).clamp(0.0, 1.0);
        self.rush += (rush - self.rush) * w;
        let walks = s.walk[0] / s.walk[1];
        self.slow = 1.0 - ((self.speed / walks - 1.6) / 1.1).clamp(0.0, 1.0);
        let way = mix(mix(s.run[0], s.rush[0], self.rush), s.walk[0], self.slow);
        let before = self.stride.0;
        self.stride.goes(far, way);
        let runs = f.does == Does::Goes && b.y <= 0.02 && self.speed > 0.6;
        self.fell = runs.then(|| self.stride.fell(before, [0.0, 0.5])).flatten();
        if b.y > 0.0 {
            let up = (b.y - y) / dt;
            self.rises = if self.aloft == 0.0 {
                LEAPS
            } else {
                mix(self.rises, up, 1.0 - exp(-40.0 * dt))
            };
            self.aloft += dt;
            self.landed += dt;
        } else {
            self.landed += dt;
            if self.aloft > 0.12 {
                (self.landed, self.hard) = (0.0, (self.aloft / 0.7).min(1.0));
            }
            (self.aloft, self.rises) = (0.0, 0.0);
        }
        self.idle = if b.calm && f.does == Does::Goes && self.speed < 0.3 {
            self.idle + dt
        } else {
            0.0
        };
    }

    /// What its own clips are gone on with when the rules are done with them,
    /// and how much shorter a blow brings it than they step.
    fn goes_on(&mut self, fig: &Figure<'_>, f: &Fighter, arms: &Arms, dt: f32) {
        let c = self.clips;
        let blow = match f.does {
            Does::Hews => Some(arms.swing(usize::from(f.n))),
            Does::Heavy => Some(arms.heavy),
            _ => None,
        };
        match blow {
            Some(s) if f.t < s.bite && f.stop <= 0.0 => {
                self.short = (self.short + (s.lunge / s.bite - self.raw) * dt).max(0.0);
            }
            Some(_) => {}
            None => self.short = 0.0,
        }
        self.tail = match f.does {
            Does::Hews | Does::Heavy => {
                let cut = self.cut(f);
                Some((cut.clip, self.moment(f, &cut)))
            }
            Does::Rolls => Some((c.roll.0, f.t)),
            Does::Slams => Some((c.slam.0, c.slam.1[1] + f.t)),
            Does::Goes if self.speed < 0.6 && self.aloft == 0.0 => self
                .tail
                .map(|(clip, t)| (clip, t + dt))
                .filter(|(clip, t)| *t < long(fig.asset(), clip)),
            _ => None,
        };
    }

    /// The blow it strikes.
    fn cut(&self, f: &Fighter) -> Cut {
        let c = self.clips;
        match f.does {
            Does::Hews => {
                let n = usize::from(f.n) % c.quick.len().max(1);
                c.quick.get(n).copied().unwrap_or(c.heavy)
            }
            _ => c.heavy,
        }
    }

    /// Where in its own clip it is in a blow.
    fn moment(&self, f: &Fighter, cut: &Cut) -> f32 {
        match f.does {
            Does::Holds => f.t.min(cut.at[0]),
            _ => cut.at[0] + f.t,
        }
    }

    /// How far its knees give after a fall, 0 to 1.
    fn gives(&self) -> f32 {
        let u = self.landed / SOFT;
        if u < 1.0 {
            self.hard * sin(PI * sqrt(u.max(0.0)))
        } else {
            0.0
        }
    }

    fn clip(&self, fig: &Figure<'_>, name: &str, t: f32) -> Result<Pose, VyError> {
        let name = if fig.asset().clip(name).is_some() {
            name
        } else {
            self.clips.ready
        };
        fig.clip(name, t, None)
    }

    fn ready(&self, fig: &Figure<'_>, time: f32) -> Result<Pose, VyError> {
        let long = long(fig.asset(), self.clips.ready);
        self.clip(fig, self.clips.ready, time % long)
    }

    #[inline(never)]
    fn runs(&self, fig: &Figure<'_>) -> Result<Pose, VyError> {
        let c = self.clips;
        let asset = fig.asset();
        let at = |name: &str| self.clip(fig, name, self.stride.0 * long(asset, name));
        let mut pose = if self.slow > 0.98 {
            at(c.walk)?
        } else {
            let mut run = at(c.run)?;
            if self.rush > 0.02 {
                blends(&mut run, &at(c.rush)?, self.rush);
            }
            if self.slow > 0.02 {
                blends(&mut run, &at(c.walk)?, self.slow);
            }
            run
        };
        // Into the turn with all of it, and ahead the faster it goes.
        let side = (0.012 * self.turns * self.speed).clamp(-0.3, 0.3);
        let ahead = (0.012 * self.push).clamp(-0.2, 0.16) * (1.0 - 0.5 * self.slow);
        turn(&mut pose, asset, "Hips", ahead, 0.0, -side);
        turn(&mut pose, asset, "Head", -0.6 * ahead, 0.0, 0.7 * side);
        Ok(pose)
    }

    #[inline(never)]
    fn to(
        &self,
        fig: &Figure<'_>,
        f: &Fighter,
        arms: &Arms,
        b: &Stands,
        time: f32,
    ) -> Result<To, VyError> {
        let c = self.clips;
        let asset = fig.asset();
        let to = |clip: &'static str, pose: Pose, rate: f32| To {
            clip,
            pose,
            rate,
            high: 0.0,
            tall: 1.0,
            cuts: false,
        };
        let still = b.y <= 0.02 && self.speed <= 0.3;
        match f.does {
            Does::Goes | Does::Guards if c.own && still && f.met[0] < PARRIES => {
                let clip = c.parry.unwrap_or(c.guard.0);
                Ok(to(clip, self.clip(fig, clip, f.met[0])?, 90.0))
            }
            Does::Goes if b.y > 0.02 => {
                // Up with stretched legs, drawn in at the top, and reaching
                // for the ground.
                let u = 0.5 - 0.5 * (self.rises / LEAPS).clamp(-1.0, 1.0);
                let (clip, at) = c.leap;
                let mut t = to(clip, self.clip(fig, clip, mix(at[0], at[1], u))?, 20.0);
                t.tall = 1.0 + 0.05 * (1.0 - u);
                Ok(t)
            }
            Does::Goes if self.speed > 0.3 => {
                // Out of a guard or a stand it takes a step to be in it.
                let rate = mix(11.0, 20.0, (self.speed / 4.0).min(1.0));
                let mut t = to(c.run, self.runs(fig)?, rate);
                (t.high, t.tall) = (-0.16 * self.gives(), 1.0 - 0.05 * self.gives());
                Ok(t)
            }
            Does::Goes if self.tail.is_some() => {
                let (clip, t) = self.tail.unwrap_or((c.ready, time));
                Ok(to("Gathers", self.clip(fig, clip, t)?, 90.0))
            }
            Does::Goes if self.landed < LANDS => {
                let (clip, at) = c.leap;
                let u = self.landed / LANDS;
                // By a name of its own: it is gone over to out of the air.
                Ok(to(
                    "Lands",
                    self.clip(fig, clip, mix(at[2], at[3], u))?,
                    24.0,
                ))
            }
            Does::Goes if self.idle > 1.2 => {
                let mut pose = self.clip(fig, c.idle, time % long(asset, c.idle))?;
                // It looks about, now and then: the shoulders a little too.
                let (up, aside) = glance(time, 0.37);
                turn(&mut pose, asset, "Spine", 0.0, 0.2 * aside, 0.0);
                turn(&mut pose, asset, "neck", 0.4 * up, 0.3 * aside, 0.0);
                turn(&mut pose, asset, "Head", 0.6 * up, 0.5 * aside, 0.0);
                Ok(to(c.idle, pose, 5.0))
            }
            Does::Goes => Ok(to(c.ready, self.ready(fig, time)?, 12.0)),
            Does::Guards => {
                // Up at once, and then with a life of its own.
                let (clip, at) = c.guard;
                let at = if c.own {
                    time % long(asset, clip)
                } else {
                    at + 0.3 * sin(2.0 * time)
                };
                let pose = self.clip(fig, clip, at)?;
                Ok(to(clip, pose, 20.0))
            }
            Does::Rolls => {
                let u = (f.t / fight::ROLL).min(1.0);
                let (clip, [a, b, d, e]) = c.roll;
                // Down at once, round with speed, and up on its feet.
                let at = if c.own {
                    f.t
                } else if u < 0.14 {
                    mix(a, b, u / 0.14)
                } else if u < 0.76 {
                    mix(b, d, (u - 0.14) / 0.62)
                } else {
                    mix(d, e, ease((u - 0.76) / 0.24))
                };
                let mut t = to(clip, self.clip(fig, clip, at)?, 38.0);
                // It throws itself at it.
                t.high = 0.11 * sin(PI * (u / 0.3).min(1.0)).max(0.0);
                Ok(t)
            }
            Does::Hews | Does::Holds | Does::Heavy => self.strikes(fig, f, arms, time),
            Does::Dives => {
                let (clip, at) = c.slam;
                let up = if c.own { f.t.min(at[0]) } else { at[0] };
                let mut t = to(clip, self.clip(fig, clip, up)?, 34.0);
                (t.tall, t.cuts) = (1.08, true);
                Ok(t)
            }
            Does::Slams => {
                let (clip, at) = c.slam;
                let up = ((f.t - 0.2) / (fight::SLAM - 0.2)).clamp(0.0, 1.0);
                let (at, rate, gives) = if c.own {
                    (at[1] + f.t, 80.0, 0.04)
                } else {
                    (mix(at[1], at[2], up * up), 40.0, 0.12)
                };
                let mut t = to(clip, self.clip(fig, clip, at)?, rate);
                t.tall = 1.0 - gives * sin(PI * (f.t / 0.16).min(1.0));
                t.cuts = f.t < 0.1;
                Ok(t)
            }
            Does::Hurts => Ok(to("", self.hurt(fig, f, time)?, 60.0)),
            Does::Lies => {
                let (clip, [kept, goes, lies]) = c.falls;
                if c.own {
                    return Ok(to(clip, self.clip(fig, clip, f.t.min(lies))?, 60.0));
                }
                // Between the two the clip gets up again and looks about.
                let first = 0.34;
                let then = (goes + 1.1 * (f.t - first)).min(lies);
                let pose = if f.t < first {
                    self.clip(fig, clip, kept * f.t / first)?
                } else {
                    let mut from = self.clip(fig, clip, kept)?;
                    let u = ease((f.t - first) / 0.26);
                    blends(&mut from, &self.clip(fig, clip, then)?, u);
                    from
                };
                Ok(to(clip, pose, 30.0))
            }
        }
    }

    #[inline(never)]
    fn strikes(
        &self,
        fig: &Figure<'_>,
        f: &Fighter,
        arms: &Arms,
        time: f32,
    ) -> Result<To, VyError> {
        let c = self.clips;
        let asset = fig.asset();
        if c.own {
            return self.strikes_so(fig, f);
        }
        let n = usize::from(f.n);
        let last = n + 1 == arms.quick.len();
        let (cut, now, hard, name) = match f.does {
            Does::Hews => {
                let cut = c.quick.get(n % c.quick.len().max(1)).copied();
                let cut = cut.unwrap_or(c.heavy);
                let s = arms.swing(n);
                let hard = if last { 1.0 } else { 0.72 };
                // Each blow of a row is one of its own.
                let name = ["Quick0", "Quick1", "Quick2", "Quick3"][n % 4];
                (cut, Now::of(&cut, f.t, (s.bite, s.long), false), hard, name)
            }
            Does::Holds => (c.heavy, Now::held(f.t), 1.15, "Holds"),
            _ => {
                let s = arms.heavy;
                let now = Now::of(&c.heavy, f.t, (s.bite, s.long), true);
                (c.heavy, now, 1.15 + 0.35 * f.power, "Heavy")
            }
        };
        let mut pose = self.clip(fig, cut.clip, now.at(&cut.at))?;
        planted(&mut pose, asset, &self.legs, |p| {
            bears(p, asset, &cut, &now, hard, self.hand)
        });
        if now.ends > 0.0 && !f.goes_on() {
            // Up again, and on its guard. Between two of a row it is not.
            blends(&mut pose, &self.ready(fig, time)?, 0.9 * now.ends);
        }
        shakes(&mut pose, asset, f, hard);
        Ok(To {
            clip: name,
            pose,
            rate: now.rate,
            high: 0.0,
            tall: 1.0,
            cuts: matches!(now.k, 1 | 2),
        })
    }

    /// A blow whose clip is in the rules' own time.
    fn strikes_so(&self, fig: &Figure<'_>, f: &Fighter) -> Result<To, VyError> {
        let cut = self.cut(f);
        let t = self.moment(f, &cut);
        let mut pose = self.clip(fig, cut.clip, t)?;
        let (name, rate, hard) = match f.does {
            Does::Hews => {
                let n = usize::from(f.n) % 4;
                // Out of what it did before into what it winds up to.
                let rate = if f.t < 0.05 { 38.0 } else { 150.0 };
                (["Quick0", "Quick1", "Quick2", "Quick3"][n], rate, 0.8)
            }
            Does::Holds => ("Holds", 26.0, 1.15),
            _ => ("Heavy", if f.t < 0.05 { 38.0 } else { 150.0 }, 1.2),
        };
        shakes(&mut pose, fig.asset(), f, hard);
        Ok(To {
            clip: name,
            pose,
            rate,
            high: 0.0,
            tall: 1.0,
            cuts: f.does != Does::Holds && t > cut.at[1] && t < cut.at[3],
        })
    }

    /// Hit: out of its guard, its head first and then the rest of it, the way
    /// the blow went, and round to a side. Then it gathers itself again. Its
    /// feet stay under it: one who only is hit does not fall.
    #[inline(never)]
    fn hurt(&self, fig: &Figure<'_>, f: &Fighter, time: f32) -> Result<Pose, VyError> {
        let (t, long) = (f.t, fight::HURT);
        let (s, c) = sin_cos(f.yaw);
        let (x, z) = (f.way[0] * c - f.way[1] * s, f.way[0] * s + f.way[1] * c);
        let aside = if sin(7.7 * f.life) < 0.0 { -1.0 } else { 1.0 };
        let asset = fig.asset();
        let mut pose = self.ready(fig, time)?;
        // Back at once, held there for a breath, and home before it is over.
        let ends = 1.0 - ease((t / long - 0.35) / 0.65);
        let k = (t / 0.05).min(1.0) * ends;
        let late = ((t - 0.04) / 0.07).clamp(0.0, 1.0) * ends;
        let rings = exp(-11.0 * t) * sin(40.0 * t);
        planted(&mut pose, asset, &self.legs, |p| {
            shift(p, asset, "Hips", [0.13 * x * k, -0.07 * k, 0.15 * z * k]);
            // From the side it is bent over it, and hardly turned.
            let aside = aside * (0.35 + 0.65 * z.abs());
            let mut bent = |name: &str, much: f32, round: f32| {
                turn(
                    p,
                    asset,
                    name,
                    z * much * k,
                    round * aside * k,
                    -x * much * k,
                );
            };
            bent("Hips", 0.10, 0.14);
            bent("Spine02", 0.16, 0.22);
            bent("Spine", 0.18 + 0.10 * rings, 0.30);
            // The head is left behind, and then thrown after.
            let whips = 0.22 * k - 0.40 * late;
            let roll = 0.16 * aside * late + x * whips;
            turn(p, asset, "Head", -z * whips, -0.45 * aside * k, roll);
            // Its arms are flung out: the guard is open.
            let hand = self.hand;
            turn(p, asset, "RightArm", 0.30 * late, 0.0, -0.35 * hand * k);
            turn(p, asset, "LeftArm", 0.36 * late, 0.0, 0.42 * hand * k);
        });
        Ok(pose)
    }

    /// Longer in the air than a leap is: it has time to look about, its arms
    /// out for its balance and its legs one before the other. Near the
    /// ground, `high` over it, it is ready.
    fn floats(&self, pose: &mut Pose, asset: &Asset<'_>, high: f32) {
        let falls = (-self.rises / LEAPS).clamp(0.0, 1.0);
        let near = 1.0 - falls * (1.0 - ease((high - 0.2) / 0.9));
        let much = ease((self.aloft - 0.42) / 0.5) * near;
        if much <= 0.0 {
            return;
        }
        let t = self.aloft;
        let on = 0.10 * (self.speed / 5.0).min(1.0);
        let sways = sin(2.3 * t);
        turn(pose, asset, "Hips", much * on, 0.0, 0.05 * much * sways);
        turn(pose, asset, "Head", 0.16 * falls * much, 0.0, 0.0);
        let sides = [
            (1.0f32, "LeftArm", "LeftUpLeg", "LeftLeg"),
            (-1.0, "RightArm", "RightUpLeg", "RightLeg"),
        ];
        for (k, arm, thigh, shin) in sides {
            let out = 0.34 + 0.16 * sin(2.9 * t + 1.3 * k);
            turn(
                pose,
                asset,
                arm,
                0.16 * much * k * sways,
                0.0,
                self.hand * much * k * out,
            );
            let leg = much * (0.30 - 0.22 * k * sin(2.6 * t));
            turn(pose, asset, thigh, -leg, 0.0, 0.0);
            let knee = much * 0.18 * (1.0 + k * sin(2.6 * t + 0.7));
            turn(pose, asset, shin, knee, 0.0, 0.0);
        }
    }
}

/// Steel in something hard; and one held back that can hardly be held.
fn shakes(pose: &mut Pose, asset: &Asset<'_>, f: &Fighter, hard: f32) {
    if f.stop > 0.0 {
        let shakes = 0.035 * hard * sin(150.0 * f.stop);
        turn(pose, asset, "Spine", shakes, 0.6 * shakes, 0.0);
        turn(pose, asset, "RightArm", 1.4 * shakes, 0.0, 0.0);
    }
    if f.does == Does::Holds {
        let k = 0.016 * (f.t / 0.9).min(1.0);
        let (x, y) = (k * sin(61.0 * f.t), k * sin(47.0 * f.t));
        turn(pose, asset, "Spine", x, y, 0.0);
    }
}

/// How long clip `name` is, in seconds.
fn long(asset: &Asset<'_>, name: &str) -> f32 {
    let clip = asset.clip(name).map(|k| asset.clips[k].duration);
    clip.unwrap_or(1.0).max(0.1)
}

/// Where one at ease looks `t` seconds on, up and aside: at something for a
/// while, and then at something else. `who` tells one from another.
pub fn glance(t: f32, who: f32) -> (f32, f32) {
    let at = |k: f32| {
        // Half the time straight ahead.
        let r = sin(12.99 * k + 78.2 * who) * 437.58;
        let r = r - floor(r);
        if r < 0.45 {
            (0.0, 0.0)
        } else {
            let a = (r - 0.725) / 0.275;
            (0.10 * sin(5.0 * a), 0.62 * a)
        }
    };
    let t = t / 2.7 + who;
    let k = floor(t);
    let u = ease((t - k) / 0.17);
    let (a, b) = (at(k - 1.0), at(k));
    (mix(a.0, b.0, u), mix(a.1, b.1, u))
}

/// What the arms and the back do as a blow is met: thrown aside when it is
/// parried, and only pushed back when it is borne; and how a guard comes up.
fn meets(pose: &mut Pose, asset: &Asset<'_>, f: &Fighter, hand: f32) {
    let [parried, struck] = f.met;
    if parried < PARRIES {
        // It steps into it, throws it off with all its back, is held there
        // for a breath by what it struck, and comes home.
        let t = parried;
        let u = 1.0 - (t / 0.07).min(1.0);
        let k = (1.0 - u * u) * (1.0 - ease((t - 0.2) / 0.4));
        let rings = exp(-14.0 * t) * sin(60.0 * t);
        shift(pose, asset, "Hips", [0.0, -0.09 * k, 0.15 * k]);
        turn(pose, asset, "Hips", 0.06 * k, hand * 0.28 * k, 0.0);
        turn(pose, asset, "Spine02", -0.06 * k, hand * 0.30 * k, 0.0);
        turn(
            pose,
            asset,
            "Spine",
            -0.16 * k + 0.1 * rings,
            hand * 0.42 * k,
            0.0,
        );
        turn(pose, asset, "Head", 0.12 * k, hand * -0.85 * k, 0.0);
        turn(pose, asset, "RightArm", -0.3 * k + 0.2 * rings, 0.0, 0.0);
        // The blade up and over, so that what it met goes past.
        turn(pose, asset, "RightHand", 0.0, 0.0, hand * k);
        turn(pose, asset, "LeftArm", 0.3 * k, 0.0, hand * 0.45 * k);
    } else if struck < BORNE {
        // Down in its knees and back, and up again behind its guard.
        let t = struck;
        let k = (t / 0.035).min(1.0) * exp(-5.0 * t);
        let rings = exp(-10.0 * t) * sin(44.0 * t);
        shift(
            pose,
            asset,
            "Hips",
            [0.0, -0.21 * k + 0.02 * rings, -0.24 * k],
        );
        turn(pose, asset, "Hips", -0.14 * k, hand * 0.12 * k, 0.0);
        turn(pose, asset, "Spine02", -0.20 * k, hand * 0.14 * k, 0.0);
        turn(
            pose,
            asset,
            "Spine",
            -0.16 * k + 0.10 * rings,
            hand * 0.14 * k,
            0.0,
        );
        turn(pose, asset, "Head", 0.50 * k, hand * -0.34 * k, 0.0);
        turn(pose, asset, "RightArm", -0.55 * k, 0.0, 0.0);
        turn(pose, asset, "LeftArm", -0.55 * k, 0.0, 0.0);
    } else if f.does == Does::Guards && f.t < 0.4 {
        // Its guard comes up: down in its knees with it, and up a little.
        let k = exp(-9.0 * f.t) * sin(18.0 * f.t);
        shift(pose, asset, "Hips", [0.0, -0.10 * k, 0.03 * k]);
        turn(pose, asset, "Spine", 0.14 * k, 0.0, 0.0);
        turn(pose, asset, "Head", -0.10 * k, 0.0, 0.0);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
