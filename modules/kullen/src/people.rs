//! The figures: which pose each has now, and where its feet are. They follow
//! the rules' world and never change it.
//!
//! The heroes move by `vy_sdk::moves`: what they do in the rules' fight is
//! posed there, weight and all. The guards are simpler, and stand here: a
//! pose is a clip of the figure's file at a time. What strikes is stretched
//! so that the clip's blow lands as the rules' does, and what runs is driven
//! by how far it has come, so that no foot slides (`vy_sdk::gait`).

use alloc::vec::Vec;
use rules::hill::height;
use rules::{far, Does, World, GUARDS, GUARD_HEW, HURTS, SEATS, SWORD};
use vy_place::thrift;
use vy_sdk::beat::Beat;
use vy_sdk::fight::Does as Fights;
use vy_sdk::figure::{Body, Figure, Things};
use vy_sdk::gait::{Feet, Legs, Measure, On, Stride};
use vy_sdk::math::{exp, sqrt};
use vy_sdk::moves::{Moves, Stands};
use vy_sdk::prelude::*;
use vy_sdk::sight::Sight;
use vy_sdk::space::{place, turn, V3};
use vy_sdk::store::Store;

use crate::steg::{BLADE, GUARD_RUNS, GUARD_WALKS, HERO};
use crate::world::on;
use crate::{GUARD_CLOTH, GUARD_IMAGE, HERO_CLOTH, HERO_IMAGE};

/// The blows of a guard: the clip, and where in it it begins, bites and ends.
/// The first is over its head, and may be parried; the other goes all round.
const GUARD_BLOWS: [(&str, [f32; 3]); 2] =
    [("Hugg", [0.0, 1.17, 2.2]), ("Hugg2", [0.0, 0.79, 1.75])];

/// How far from the eye a hero and a guard are drawn in their simpler shape,
/// and how far from the one who plays a guard is posed every other frame.
const FAR: [f32; 2] = [5.5, 11.0];
const REMOTE: f32 = 15.0;
/// How far from its middle anything of a figure reaches, what it holds with it.
const TALL: f32 = 2.2;

/// A guard's pictures: its body, and what it wears.
const GUARDS_IMAGES: [ResourceId; 2] = [GUARD_IMAGE, GUARD_CLOTH];
/// A hero's.
const HEROES_IMAGES: [ResourceId; 2] = [HERO_IMAGE, HERO_CLOTH];

/// Where the light of the embers in a guard's crown is set, on the guard as
/// its skin was bound: over its brow and a step ahead, as [`crate::LANTERN`]
/// is, so that it falls on the dome, the face and the shoulders.
const EMBERS: V3 = [0.0, 2.30, 0.34];
/// How near the eye a guard is whose embers light what is round them.
const GLOWS: f32 = 16.0;

/// How long a round of reeling is.
const REELS: f32 = 2.4;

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
    /// How a hero moves.
    moves: Option<Moves>,
    /// What is in its hand cuts through the air.
    cuts: bool,
    /// The time it has not been posed for.
    owed: f32,
}

/// The heroes first, then the guards.
pub(crate) struct People {
    all: Vec<One>,
    fell: Vec<Fell>,
    /// What a hero and a guard hold.
    held: [Things<'static>; 2],
    /// A hero and a guard far off.
    far: [Body<'static>; 2],
    frame: usize,
}

/// What one of them does, as the rules have it.
struct Doing {
    at: [f32; 2],
    up: f32,
    yaw: f32,
    goes: [f32; 2],
    clip: &'static str,
    t: f32,
    /// How long a round of standing still takes.
    rest: f32,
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
        mix(clip[0], clip[1], t / beat.warn)
    } else {
        mix(clip[1], clip[2], (t - beat.warn) / (beat.blow + beat.open))
    }
}

impl People {
    /// Of the bodies the store has read. `None` before it has.
    pub(crate) fn of(store: &Store) -> Option<Self> {
        let held = |name: &str| {
            Some(Things::of(
                store.body(name)?,
                alloc::vec![(place([0.0; 3], 0.0), [1.0; 3])],
            ))
        };
        let mut all = Vec::new();
        for k in 0..SEATS + GUARDS {
            let name = if k < SEATS { "hero" } else { "guard" };
            let figure = Figure::of(store.body(name)?.painted(if k < SEATS {
                &HEROES_IMAGES
            } else {
                &GUARDS_IMAGES
            }));
            let legs = Legs::usual(figure.asset())?;
            all.push(One {
                feet: Feet::new(legs),
                stride: Stride::default(),
                at: [0.0; 2],
                yaw: 0.0,
                seen: false,
                time: 0.3 * k as f32,
                moves: if k < SEATS {
                    Some(Moves::new(figure.asset(), &BLADE, HERO)?)
                } else {
                    None
                },
                figure,
                cuts: false,
                owed: 0.0,
            });
        }
        Some(People {
            all,
            fell: Vec::new(),
            held: [held("svard")?, held("slagga")?],
            far: [
                store.body("hero-far")?.painted(&HEROES_IMAGES),
                store.body("guard-far")?.painted(&GUARDS_IMAGES),
            ],
            frame: 0,
        })
    }

    /// A frame: everyone posed. `me` is the seat of the one who plays here.
    #[inline(never)]
    pub(crate) fn pose(&mut self, w: &World, me: usize, dt: f32) -> Result<(), VyError> {
        self.fell.clear();
        self.frame += 1;
        let here = w.heroes[me].body.at;
        for (k, one) in self.all.iter_mut().enumerate() {
            if k < SEATS {
                let h = &w.heroes[k];
                if !h.here {
                    one.seen = false;
                    continue;
                }
                let calm = w.guards.iter().all(|g| {
                    matches!(g.does, Does::Stands | Does::Lies) || far(g.body.at, h.body.at) > 12.0
                });
                if let Some(foot) = one.fights(h, calm, k == me, dt)? {
                    self.fell.push(foot_of(k, one.at, foot));
                }
                continue;
            }
            let doing = guard(&w.guards[k - SEATS]);
            one.owed += dt;
            if one.seen && far(here, doing.at) > REMOTE && (self.frame + k).is_multiple_of(2) {
                one.figure.moves_to(place(on(one.at, doing.up), one.yaw));
                continue;
            }
            let dt = core::mem::take(&mut one.owed);
            one.goes(&doing, dt)?;
            if let Some(foot) = one.steps(&doing, dt) {
                self.fell.push(foot_of(k, one.at, foot));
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

    /// Where the fire is that each hero carries, in the lantern at the hip.
    pub(crate) fn lanterns(&self) -> impl Iterator<Item = V3> + '_ {
        self.all
            .iter()
            .take(SEATS)
            .filter(|o| o.seen)
            .map(|o| o.figure.point("lykta0_0", crate::LANTERN))
    }

    /// Where the embers shine from, in the crowns of the guards nearest `eye`:
    /// the nearest first, and only those that light something one can see.
    pub(crate) fn embers(&self, eye: V3) -> impl Iterator<Item = V3> + '_ {
        let mut near = [(GLOWS, None); 2];
        for o in self.all.iter().skip(SEATS).filter(|o| o.seen) {
            let it = (far(o.at, [eye[0], eye[2]]), Some(o));
            if it.0 < near[0].0 {
                near = [it, near[0]];
            } else if it.0 < near[1].0 {
                near[1] = it;
            }
        }
        let at = place(EMBERS, 0.0);
        near.into_iter()
            .filter_map(move |(_, o)| o?.figure.worn("Head", &at))
            .map(|m| [m[3], m[7], m[11]])
    }

    /// Whether the hero's blade cuts through the air just now.
    pub(crate) fn cuts(&self, seat: usize) -> bool {
        self.all[seat].cuts
    }

    /// A point on the hero's blade, from its hilt (0) to its tip (1).
    pub(crate) fn blade(&self, seat: usize, u: f32) -> V3 {
        self.all[seat]
            .figure
            .point("grepp", [0.0, 0.05 + 0.76 * u, 0.0])
    }

    /// Those that are seen, or whose shadow is, and their numbers. One the eye
    /// is in, or as good as, is left out: there is nothing to see but the
    /// inside of it.
    fn drawn<'a>(&'a self, eye: V3, sight: &'a Sight) -> impl Iterator<Item = (usize, &'a One)> {
        let near = move |o: &One| far(o.at, [eye[0], eye[2]]) < 0.8 && eye[1] < on(o.at, 2.6)[1];
        let seen = |o: &One| {
            let mid = on(o.at, 1.2);
            sight.sees(mid, TALL) || sight.sees_shadow(mid, TALL)
        };
        let all = self.all.iter().enumerate();
        all.filter(move |(_, o)| o.seen && !near(o) && seen(o))
    }

    /// Whether the `k`th of them is so far off that its simpler shape does.
    fn plain(k: usize, one: &One, eye: V3) -> bool {
        far(one.at, [eye[0], eye[2]]) > FAR[usize::from(k >= SEATS)]
    }

    /// About how much fuel they cost in this frame: each a pose, and those
    /// that are drawn their shape and what they hold. What is green has what
    /// they leave (`vy_place::thrift`).
    pub(crate) fn fuel(&self, eye: V3, sight: &Sight) -> f32 {
        let posed = self.all.iter().filter(|o| o.seen).count() as f32 * thrift::POSE;
        let drawn = self.drawn(eye, sight).map(|(k, one)| {
            let shape = if Self::plain(k, one, eye) {
                self.far[usize::from(k >= SEATS)].fuel()
            } else {
                one.figure.fuel() - thrift::POSE
            };
            shape + self.held[usize::from(k >= SEATS)].fuel()
        });
        posed + drawn.sum::<f32>()
    }

    pub(crate) fn meshes(&self, f: &mut Frame, eye: V3, sight: &Sight) -> Result<(), VyError> {
        for (k, one) in self.drawn(eye, sight) {
            // Where the hand's grip is, and which way its own ways point.
            let p = |v: V3| one.figure.point("grepp", v);
            let (o, x, y, z) = (
                p([0.0; 3]),
                p([1.0, 0.0, 0.0]),
                p([0.0, 1.0, 0.0]),
                p([0.0, 0.0, 1.0]),
            );
            let m = core::array::from_fn(|i| match i % 4 {
                0 => x[i / 4] - o[i / 4],
                1 => y[i / 4] - o[i / 4],
                2 => z[i / 4] - o[i / 4],
                _ => o[i / 4],
            });
            self.held[usize::from(k >= SEATS)].meshes_at(f, &m)?;
        }
        Ok(())
    }

    /// Draws them, each hero in a shade of its own.
    pub(crate) fn bends(
        &self,
        f: &mut Frame,
        w: &World,
        eye: V3,
        sight: &Sight,
    ) -> Result<(), VyError> {
        const SHADES: [V3; SEATS] = [
            [1.0, 1.0, 1.0],
            [0.72, 0.95, 1.25],
            [0.8, 1.2, 0.75],
            [1.3, 1.05, 0.6],
        ];
        for (k, one) in self.drawn(eye, sight) {
            let mut tint = if k < SEATS { SHADES[k] } else { [1.0; 3] };
            // Struck, it is light for a moment.
            let (stop, hurt) = if k < SEATS {
                {
                    let f = &w.heroes[k].fight;
                    (f.stop, matches!(f.does, Fights::Hurts | Fights::Lies))
                }
            } else {
                let g = &w.guards[k - SEATS];
                // Whatever stops it has struck it.
                (g.stop, true)
            };
            if stop > 0.0 && hurt {
                tint = tint.map(|v| (1.9 * v).min(2.0));
            }
            if Self::plain(k, one, eye) {
                one.figure
                    .bends_as(f, &self.far[usize::from(k >= SEATS)], tint)?;
            } else {
                one.figure.bends(f, tint)?;
            }
        }
        Ok(())
    }
}

/// Where foot `foot` of the one at `at` came down.
fn foot_of(who: usize, at: [f32; 2], foot: usize) -> Fell {
    let at = on(at, 0.05);
    // Its left is where x is less: see `verktyg/till_glb.py`.
    let side = if foot == 0 { -0.1 } else { 0.1 };
    Fell {
        who,
        at: [at[0] + side, at[1], at[2]],
    }
}

fn guard(g: &rules::Guard) -> Doing {
    let speed = sqrt(g.goes[0] * g.goes[0] + g.goes[1] * g.goes[1]);
    let walks = matches!(g.does, Does::Stands | Does::Hunts);
    let runs = walks && speed > 1.9;
    let goes = walks && speed > 0.3;
    let (clip, t, quick) = match g.does {
        Does::Hews => {
            let (clip, at) = GUARD_BLOWS[usize::from(g.void)];
            (clip, blow(&GUARD_HEW, g.t, at), 20.0)
        }
        // Out of its footing it hangs over its maul and gets its breath.
        Does::Reels => ("Vacklar", g.t % REELS, 9.0),
        Does::Hurts => ("Traff", 0.02 + 0.75 * g.t / HURTS, 28.0),
        Does::Lies => ("Faller", g.t.min(1.48), 20.0),
        _ if runs => ("Spring", 0.0, 11.0),
        _ if goes => ("Ga", 0.0, 10.0),
        _ => ("Vakt", 0.0, 9.0),
    };
    Doing {
        at: g.body.at,
        up: g.body.y,
        yaw: g.yaw,
        goes: g.goes,
        clip,
        t,
        rest: 2.0,
        runs: if runs {
            Some(GUARD_RUNS)
        } else {
            goes.then_some(GUARD_WALKS)
        },
        stands: walks && !goes || g.does == Does::Reels,
        quick,
    }
}

impl One {
    /// A frame of a hero; the foot that came down in it.
    fn fights(
        &mut self,
        h: &rules::Hero,
        calm: bool,
        mine: bool,
        dt: f32,
    ) -> Result<Option<usize>, VyError> {
        let Some(moves) = &mut self.moves else {
            return Ok(None);
        };
        self.time += dt;
        if !self.seen || far(self.at, h.body.at) > 2.5 {
            self.at = h.body.at;
            moves.forget();
            self.figure.forget();
        }
        self.seen = true;
        // One's own is where the rules have it at once; the others slide.
        let w = if mine { 1.0 } else { 1.0 - exp(-24.0 * dt) };
        for k in 0..2 {
            self.at[k] += (h.body.at[k] - self.at[k]) * w;
        }
        let stands = Stands {
            at: self.at,
            y: h.body.y,
            calm,
        };
        let time = (self.time, dt);
        moves.frame(&mut self.figure, (&h.fight, &SWORD), &stands, &height, time)?;
        self.cuts = moves.cuts();
        Ok(moves.fell())
    }

    fn goes(&mut self, d: &Doing, dt: f32) -> Result<(), VyError> {
        let near = |rate: f32| 1.0 - exp(-rate * dt);
        let leaps = !self.seen || far(self.at, d.at) > 2.5;
        if leaps {
            (self.at, self.yaw) = (d.at, d.yaw);
            self.feet.forget();
            self.figure.forget();
        }
        self.seen = true;
        self.time += dt;
        let w = near(24.0);
        for k in 0..2 {
            self.at[k] += (d.at[k] - self.at[k]) * w;
        }
        let turns = turn(self.yaw, d.yaw);
        self.yaw = turn(0.0, self.yaw + turns * near(20.0));
        let t = match (d.clip, d.runs) {
            (_, Some(runs)) => self.stride.0 * runs.long,
            ("Vakt", _) => self.time % d.rest,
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
