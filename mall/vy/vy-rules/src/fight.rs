//! A fight with a weapon in the hand: blows in a row, one that is held back
//! and let go, a guard that parries, a roll, a rush, a blow down out of a
//! leap, and the breath: a roll, a rush, a heavy blow and what a guard bears
//! cost of it, and quick blows do not.
//!
//! The numbers are those of a large game that has been played for long: they
//! are where to begin, and not where one arrives. [`Fighter::step`] says what
//! a body wants to do and [`Walker::step`](crate::walk::Walker::step) where
//! that takes it; [`Fighter::takes`] says what a blow comes to. Nothing here
//! knows who the others are: the game asks whom a [`Hit`] reaches.
//!
//! What makes it answer the hand:
//!
//! - What is pressed a little early waits ([`EARLY`]), and is not lost.
//! - A roll, a leap and a guard get one out of a blow that has not bitten.
//! - A blow is over for the hand when it has bitten; the rest of it is only
//!   seen.
//! - The next blow in a row begins before the last has come home.
//!
//! ```
//! use vy_rules::fight::{self, Arms, Ask, Does, Fighter};
//! let mut f = Fighter::new();
//! let hew = Ask { press: fight::HEWS, ..Ask::default() };
//! f.step(&Arms::SWORD, &hew, true, 1.0 / 60.0);
//! assert_eq!(f.does, Does::Hews);
//! let mut bites = 0;
//! for _ in 0..30 {
//!     let out = f.step(&Arms::SWORD, &Ask::default(), true, 1.0 / 60.0);
//!     bites += usize::from(out.hit.is_some());
//! }
//! assert_eq!((bites, f.does), (1, Does::Goes));
//! ```

use core::f32::consts::PI;

use crate::beat;
use crate::math::{atan2, sin_cos, sqrt};
use crate::walk::V2;

/// A blow is asked for: in [`Ask::press`], as the ones after it.
pub const HEWS: u8 = 1;
/// A roll.
pub const ROLLS: u8 = 2;
/// A leap.
pub const LEAPS: u8 = 4;
/// The guard is held up: in [`Ask::hold`], as the ones after it.
pub const GUARDS: u8 = 1;
/// A heavy blow is held back.
pub const HEAVY: u8 = 2;
/// It rushes.
pub const RUSHES: u8 = 4;

/// How fast one runs and rushes, metres a second.
pub const RUN: f32 = 5.2;
/// How fast one rushes.
pub const RUSH: f32 = 7.6;
/// How fast one goes behind a guard, and with a blow held back.
const GUARDED: f32 = 1.9;
const HELD: f32 = 1.6;
/// How long a roll is, and how far it goes.
pub const ROLL: f32 = 0.5;
const ROLL_WAY: f32 = 4.0;
/// So far into it nothing hurts, and so early it is a perfect one.
const SAFE: f32 = 0.35;
const GLINT: f32 = 0.15;
/// When what comes after a roll and a slam may begin.
const ROLLED: f32 = 0.36;
const KNELT: f32 = 0.24;
/// Seconds into a guard in which it parries, and how long it has to have been
/// down before that: one who raises it again and again bears, and no more.
pub const PARRY: f32 = 0.2;
const FRESH: f32 = 0.4;
/// How long a blow is held to be full.
pub const CHARGE: f32 = 0.9;
/// One that is let go before this was not held at all: it is a quick one.
pub const TAP: f32 = 0.15;
/// So much of a blow is over before another begins. A roll and a guard need
/// not wait.
const AROUND: f32 = 0.82;
/// How long one is out of it who was struck, and unhurt after that.
pub const HURT: f32 = 0.38;
const MERCY: f32 = 0.7;
/// How long the blow out of a leap is on the ground.
pub const SLAM: f32 = 0.46;
/// How early what is wanted may be pressed.
pub const EARLY: f32 = 0.22;
/// What a whole breath is.
pub const BREATH: f32 = 100.0;
/// What comes back of it a second, and what a roll, a dive and a second of
/// rushing cost.
const MENDS: f32 = 24.0;
const ROLL_COSTS: f32 = 16.0;
const DIVE_COSTS: f32 = 12.0;
const HEAVY_COSTS: f32 = 10.0;
const RUSH_COSTS: f32 = 11.0;
/// How much of it there has to be before a rush begins.
const RUSH_NEEDS: f32 = 25.0;
/// A guard that is up lets one get so much of it back.
const GUARD_MENDS: f32 = 0.3;
/// What one gets back who rolls or parries in the right moment.
const RIGHT: f32 = 25.0;
/// How long one is spent who has none left.
const WINDED: f32 = 1.6;

/// One blow of a weapon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    /// How long it is, and when in it it bites, in seconds.
    pub long: f32,
    /// When in it it bites.
    pub bite: f32,
    /// How far it reaches, and half of how wide, in radians.
    pub reach: f32,
    /// Half of how wide it is, in radians; [`ROUND`] is all the way round.
    pub half: f32,
    /// What it takes of a life.
    pub harm: f32,
    /// And of a footing ([`Poise`]).
    pub shake: f32,
    /// How far it steps ahead until it bites.
    pub lunge: f32,
}

/// Half of a blow that goes all the way round.
pub const ROUND: f32 = 4.0;

impl Swing {
    /// Its numbers in the order they are declared.
    pub const fn new(n: [f32; 7]) -> Self {
        let [long, bite, reach, half, harm, shake, lunge] = n;
        Swing {
            long,
            bite,
            reach,
            half,
            harm,
            shake,
            lunge,
        }
    }
}

/// What a weapon can do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arms {
    /// Its quick blows, in a row; after the last comes the first again.
    pub quick: &'static [Swing],
    /// The one that is held back: seven tenths of this when it has hardly been
    /// held, and nearly twice it after [`CHARGE`].
    pub heavy: Swing,
    /// How hard its quick ones are felt, 0 to 1, and the last of them.
    pub heft: [f32; 2],
}

impl Arms {
    /// A sword: three quick ones, the last all the way round.
    pub const SWORD: Arms = Arms {
        quick: &[
            Swing::new([0.4, 0.15, 2.5, 1.1, 8.0, 3.0, 0.5]),
            Swing::new([0.4, 0.15, 2.5, 1.2, 9.0, 3.0, 0.5]),
            Swing::new([0.62, 0.26, 2.8, 1.4, 15.0, 6.0, 0.9]),
        ],
        heavy: Swing::new([0.72, 0.3, 3.0, 1.0, 26.0, 12.0, 1.2]),
        heft: [0.3, 0.6],
    };
    /// A sword for both hands: slow, wide and hard.
    pub const GREATSWORD: Arms = Arms {
        quick: &[
            Swing::new([0.7, 0.32, 3.1, 1.4, 16.0, 8.0, 0.8]),
            Swing::new([0.84, 0.4, 3.3, 1.8, 21.0, 11.0, 1.0]),
        ],
        heavy: Swing::new([0.95, 0.42, 3.6, 1.4, 35.0, 18.0, 1.2]),
        heft: [0.6, 0.85],
    };
    /// A hammer: it shakes more than it harms.
    pub const HAMMER: Arms = Arms {
        quick: &[
            Swing::new([0.66, 0.3, 2.5, 1.1, 11.0, 9.0, 0.5]),
            Swing::new([0.8, 0.37, 2.7, 1.4, 15.0, 14.0, 0.7]),
        ],
        heavy: Swing::new([0.95, 0.44, 3.0, 1.2, 26.0, 32.0, 0.8]),
        heft: [0.65, 0.9],
    };
    /// A spear: long and narrow.
    pub const SPEAR: Arms = Arms {
        quick: &[
            Swing::new([0.42, 0.16, 3.2, 0.7, 8.0, 3.0, 0.7]),
            Swing::new([0.42, 0.16, 3.2, 0.7, 9.0, 3.0, 0.7]),
            Swing::new([0.6, 0.25, 3.5, 0.8, 14.0, 6.0, 1.2]),
        ],
        heavy: Swing::new([0.78, 0.34, 3.9, 0.6, 27.0, 13.0, 1.8]),
        heft: [0.3, 0.6],
    };
    /// Bare fists: the quickest there is.
    pub const FISTS: Arms = Arms {
        quick: &[
            Swing::new([0.27, 0.1, 2.1, 0.9, 5.5, 3.0, 0.5]),
            Swing::new([0.27, 0.1, 2.1, 0.9, 5.5, 3.0, 0.5]),
            Swing::new([0.48, 0.2, 2.3, 1.1, 12.0, 7.0, 0.9]),
        ],
        heavy: Swing::new([0.62, 0.26, 2.6, 0.9, 22.0, 15.0, 1.6]),
        heft: [0.2, 0.6],
    };

    /// Its quick blow `n` of a row. One without quick ones has the heavy.
    pub fn swing(&self, n: usize) -> Swing {
        let k = n % self.quick.len().max(1);
        self.quick.get(k).copied().unwrap_or(self.heavy)
    }
}

/// What one does who fights.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Does {
    /// Stands, runs or is in the air.
    #[default]
    Goes,
    /// Quick blow [`Fighter::n`] of its row.
    Hews,
    /// Holds a heavy one back.
    Holds,
    /// Lets it go, with [`Fighter::power`] in it.
    Heavy,
    /// Has its guard up.
    Guards,
    /// Rolls the way [`Fighter::way`].
    Rolls,
    /// Down out of a leap.
    Dives,
    /// Where that struck the ground.
    Slams,
    /// Was struck, and thrown the way [`Fighter::way`].
    Hurts,
    /// Lies.
    Lies,
}
crate::wire!(enum Does {
    0 => Goes, 1 => Hews, 2 => Holds, 3 => Heavy, 4 => Guards, 5 => Rolls,
    6 => Dives, 7 => Slams, 8 => Hurts, 9 => Lies,
});

/// What is asked of a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ask {
    /// Which way to go, 1 at most.
    pub go: V2,
    /// What was pressed since the last step: [`HEWS`], [`ROLLS`], [`LEAPS`].
    pub press: u8,
    /// What is held: [`GUARDS`], [`HEAVY`], [`RUSHES`].
    pub hold: u8,
    /// Which way a blow that begins now goes, if it is to be another than
    /// the one it is turned: see [`aims`].
    pub aim: Option<f32>,
}

/// A blow that bites.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// How far it reaches and half of how wide, as a [`Swing`]'s.
    pub reach: f32,
    /// Half of how wide it is.
    pub half: f32,
    /// What it takes of a life, and of a footing.
    pub harm: f32,
    /// What it takes of a footing ([`Poise`]).
    pub shake: f32,
    /// How hard it is felt, 0 to 1: for [`beat::stop`], the shake of the
    /// picture and the sound.
    pub hard: f32,
}

impl Hit {
    /// Whether it reaches one who is at `there` and `wide` about, from one
    /// at `at` turned to `yaw`.
    pub fn reaches(&self, at: V2, yaw: f32, there: V2, wide: f32) -> bool {
        let d = [there[0] - at[0], there[1] - at[1]];
        let far = sqrt(d[0] * d[0] + d[1] * d[1]);
        far < self.reach + wide
            && (far < 0.6 || self.half >= PI || round(yaw, atan2(d[0], d[1])).abs() < self.half)
    }
}

/// What came of a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Out {
    /// Which way its body is to go and how fast: for
    /// [`walk::Ask::go`](crate::walk::Ask).
    pub go: V2,
    /// It leaps: for [`walk::Ask::leap`](crate::walk::Ask).
    pub leap: bool,
    /// What it began in this step.
    pub begins: Option<Does>,
    /// A blow of its bites now.
    pub hit: Option<Hit>,
}

/// A blow on its way to one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    /// Where it comes from.
    pub from: V2,
    /// What it takes.
    pub harm: f32,
    /// It may be parried.
    pub parry: bool,
    /// No guard helps against it, only a roll.
    pub void: bool,
}

/// What a blow came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Took {
    /// It went past: a roll, or it has just been struck.
    Past,
    /// It went past at the last moment. Who strikes may be slowed for that.
    Glint,
    /// It was thrown off. Who struck loses its footing.
    Parried,
    /// The guard took most of it.
    Borne,
    /// It hurt.
    Hurt,
    /// It was the last.
    Fell,
}

/// One who fights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fighter {
    /// What it does, and for how long it has.
    pub does: Does,
    /// Seconds since it began to.
    pub t: f32,
    /// Which blow of its row it is in.
    pub n: u8,
    /// How much there is in a heavy blow, 0 to 1.
    pub power: f32,
    /// Which way it is turned: 0 is along +z.
    pub yaw: f32,
    /// Which way it rolls, or was thrown.
    pub way: V2,
    /// What is left of its life, and of its breath ([`BREATH`]).
    pub life: f32,
    /// What is left of its breath.
    pub breath: f32,
    /// For how long yet it has no breath at all.
    pub winded: f32,
    /// For how long yet it holds still, because something bit.
    pub stop: f32,
    /// Seconds since it parried, and since something struck its guard.
    pub met: [f32; 2],
    /// It rushes.
    pub rush: bool,
    /// A heavy blow is asked for, and waits for what it does to be over.
    draws: bool,
    /// Seconds since its guard was up, and whether the one that is may parry.
    rested: f32,
    parries: bool,
    bitten: bool,
    next: bool,
    glinted: bool,
    held: u8,
    mercy: f32,
    wants: [f32; 3],
}
crate::wire!(struct Fighter {
    does, t, n, power, yaw, way, life, breath, winded, stop, met, rush, draws, rested,
    parries, bitten, next, glinted, held, mercy, wants
});

impl Default for Fighter {
    fn default() -> Self {
        Self::new()
    }
}

/// The turn from `a` to `b`, −π to π; none to what is no way.
fn round(a: f32, b: f32) -> f32 {
    let d = (b - a) % (2.0 * PI);
    if d > PI {
        d - 2.0 * PI
    } else if d < -PI {
        d + 2.0 * PI
    } else if d.is_finite() {
        d
    } else {
        0.0
    }
}

fn towards(a: f32, b: f32, most: f32) -> f32 {
    a + round(a, b).clamp(-most, most)
}

fn times(v: V2, k: f32) -> V2 {
    [k * v[0], k * v[1]]
}

/// Which way a blow goes that is meant the way `want`: to the one it means of
/// `foes`, where each is and how wide, or straight on. The near and the ones
/// ahead come first; one that is behind is only struck when it is close.
pub fn aims(at: V2, want: f32, reach: f32, foes: impl Iterator<Item = (V2, f32)>) -> f32 {
    let mut best = (f32::MAX, want);
    for (there, wide) in foes {
        let d = [there[0] - at[0], there[1] - at[1]];
        let far = sqrt(d[0] * d[0] + d[1] * d[1]) - wide;
        let way = atan2(d[0], d[1]);
        let off = round(want, way).abs();
        if far > reach + 2.5 || off > 1.2 && far > 1.2 {
            continue;
        }
        let dear = far + 2.5 * off;
        if dear < best.0 {
            best = (dear, way);
        }
    }
    best.1
}

/// Which way a guard is to be held by one at `at`: towards the blow that bites
/// first of `blows`, where each comes from and in how many seconds. `None`
/// when there is none. One who holds a guard means the one who strikes, and
/// has not always said whom that is.
pub fn wards(at: V2, blows: impl Iterator<Item = (V2, f32)>) -> Option<f32> {
    let first = blows.min_by(|a, b| a.1.total_cmp(&b.1))?.0;
    Some(atan2(first[0] - at[0], first[1] - at[1]))
}

/// The way `go` of one at `at`, metres a second, where nobody goes through
/// another: `solid` is where each stands, and nobody comes nearer to one than
/// `apart`. It is a way to go and not a place, so that walls and edges hold
/// one who is pushed as well (`walk::Walker::step`).
pub fn round_about(at: V2, mut go: V2, solid: impl Iterator<Item = V2>, apart: f32, dt: f32) -> V2 {
    for there in solid {
        let d = [at[0] - there[0], at[1] - there[1]];
        let far = sqrt(d[0] * d[0] + d[1] * d[1]);
        if far < 1.0e-3 {
            continue;
        }
        let out = times(d, 1.0 / far);
        // How fast one may come nearer, and out again at most as fast as one runs.
        let most = ((far - apart) / dt).max(-5.0);
        let nears = -(go[0] * out[0] + go[1] * out[1]);
        if nears > most {
            go = [
                go[0] + (nears - most) * out[0],
                go[1] + (nears - most) * out[1],
            ];
        }
    }
    go
}

impl Fighter {
    /// Whole, and turned along +z.
    pub const fn new() -> Self {
        Fighter {
            does: Does::Goes,
            t: 0.0,
            n: 0,
            power: 0.0,
            yaw: 0.0,
            way: [0.0; 2],
            life: 100.0,
            breath: BREATH,
            winded: 0.0,
            stop: 0.0,
            met: [9.0; 2],
            rush: false,
            draws: false,
            rested: 9.0,
            parries: false,
            bitten: false,
            next: false,
            glinted: false,
            held: 0,
            mercy: 0.0,
            wants: [0.0; 3],
        }
    }

    /// It stands up to being struck: it does not lie.
    pub fn up(&self) -> bool {
        self.does != Does::Lies
    }

    /// It may begin something: nothing holds it, or what it does has bitten
    /// and is only ending.
    pub fn free(&self) -> bool {
        match self.does {
            Does::Goes | Does::Guards | Does::Holds => true,
            Does::Hews | Does::Heavy => self.bitten,
            Does::Rolls => self.t > ROLLED,
            Does::Slams => self.t > KNELT,
            Does::Dives | Does::Hurts | Does::Lies => false,
        }
    }

    /// The blow it is in, and whether it has bitten.
    pub fn swing(&self, arms: &Arms) -> Option<(Swing, bool)> {
        match self.does {
            Does::Hews => Some((arms.swing(usize::from(self.n)), self.bitten)),
            Does::Heavy => Some((arms.heavy, self.bitten)),
            _ => None,
        }
    }

    /// Whether the next blow of its row is asked for already.
    pub fn goes_on(&self) -> bool {
        self.next
    }

    /// Does `what` from now on.
    pub fn now(&mut self, what: Does) {
        (self.does, self.t, self.bitten, self.next) = (what, 0.0, false, false);
    }

    fn raises(&mut self) {
        self.parries = self.rested >= FRESH;
        self.now(Does::Guards);
    }

    fn spends(&mut self, much: f32) {
        self.breath -= much;
        if self.breath <= 0.0 {
            (self.breath, self.winded) = (0.0, WINDED);
        }
    }

    /// Whether one of [`HEWS`], [`ROLLS`] and [`LEAPS`] waits to be done.
    fn wants(&self, what: u8) -> bool {
        self.wants[what.trailing_zeros() as usize] > 0.0
    }

    fn done(&mut self, what: u8) {
        self.wants[what.trailing_zeros() as usize] = 0.0;
    }

    /// A step of `dt` seconds; `footed` is whether it has the ground under
    /// its feet.
    pub fn step(&mut self, arms: &Arms, ask: &Ask, footed: bool, dt: f32) -> Out {
        // What is no way at all is none.
        let ask = &Ask {
            go: ask.go.map(|v| if v.is_finite() { v } else { 0.0 }),
            aim: ask.aim.filter(|a| a.is_finite()).map(|a| round(0.0, a)),
            ..*ask
        };
        for (k, want) in self.wants.iter_mut().enumerate() {
            *want = if ask.press & (1 << k) != 0 {
                EARLY
            } else {
                (*want - dt).max(0.0)
            };
        }
        let mut out = Out::default();
        if self.stop > 0.0 {
            self.stop -= dt;
            return out;
        }
        self.t += dt;
        for v in &mut self.met {
            *v = (*v + dt).min(9.0);
        }
        self.mercy = (self.mercy - dt).max(0.0);
        self.rested = if self.does == Does::Guards {
            0.0
        } else {
            (self.rested + dt).min(9.0)
        };
        if self.winded > 0.0 {
            self.winded -= dt;
        } else if !self.rush {
            // Behind a guard one breathes less, and in a rush not at all.
            let guards = self.does == Does::Guards;
            let mends = MENDS * if guards { GUARD_MENDS } else { 1.0 };
            self.breath = (self.breath + mends * dt).min(BREATH);
        }
        let was = (self.does, self.t);
        self.begins(arms, ask, footed, &mut out);
        if (self.does, self.t) != was {
            out.begins = Some(self.does);
        }
        let rushed = core::mem::take(&mut self.rush);
        self.goes(arms, ask, (footed, rushed), dt, &mut out);
        // It never grows out of hand.
        self.yaw = round(0.0, self.yaw);
        out
    }

    fn begins(&mut self, arms: &Arms, ask: &Ask, footed: bool, out: &mut Out) {
        let raises = ask.hold & GUARDS != 0 && self.held & GUARDS == 0;
        self.draws |= ask.hold & HEAVY != 0 && self.held & HEAVY == 0;
        // Of a guard and a held blow, the last one asked for is meant.
        self.draws &= !raises;
        if self.draws && ask.hold & HEAVY == 0 {
            // Let go before its time came: it is a quick one that waits.
            self.draws = false;
            self.wants[HEWS.trailing_zeros() as usize] = EARLY;
        }
        self.held = ask.hold;
        let winds_up = matches!(self.does, Does::Hews | Does::Heavy) && !self.bitten;
        if !self.free() && !winds_up {
            return;
        }
        let whole = self.winded <= 0.0;
        let aim = |f: &mut Self| {
            if let Some(yaw) = ask.aim {
                f.yaw = yaw;
            }
        };
        if self.wants(ROLLS) && whole && footed {
            self.done(ROLLS);
            let long = sqrt(ask.go[0] * ask.go[0] + ask.go[1] * ask.go[1]);
            // Backwards, away from what it faces, when no way is said.
            self.way = if long > 0.1 {
                times(ask.go, 1.0 / long)
            } else {
                let (s, c) = sin_cos(self.yaw);
                [-s, -c]
            };
            self.glinted = false;
            self.now(Does::Rolls);
            self.spends(ROLL_COSTS);
            return;
        }
        if self.wants(LEAPS) && footed {
            self.done(LEAPS);
            out.leap = true;
            if self.does != Does::Goes {
                self.now(Does::Goes);
            }
            return;
        }
        if !self.free() {
            if raises && whole && footed {
                aim(self);
                self.raises();
            }
            return;
        }
        if !footed {
            // A blow in the air is one down on them.
            if (self.wants(HEWS) || self.draws) && whole && self.does == Does::Goes {
                self.done(HEWS);
                self.draws = false;
                aim(self);
                self.now(Does::Dives);
                self.spends(DIVE_COSTS);
            }
            return;
        }
        // After a blow the arm has to come round before the next.
        let swings = self.swing(arms);
        let swings = swings.is_some_and(|(s, _)| self.t < AROUND * s.long);
        if self.wants(HEWS) && !swings && self.does != Does::Hews {
            self.done(HEWS);
            aim(self);
            self.n = 0;
            self.now(Does::Hews);
            return;
        }
        if self.draws && whole && !swings && self.does != Does::Holds {
            self.draws = false;
            self.now(Does::Holds);
        } else if ask.hold & GUARDS != 0
            && whole
            && self.does != Does::Guards
            && (raises || self.does != Does::Holds)
        {
            aim(self);
            self.raises();
        }
    }

    fn goes(
        &mut self,
        arms: &Arms,
        ask: &Ask,
        (footed, rushed): (bool, bool),
        dt: f32,
        out: &mut Out,
    ) {
        let long = sqrt(ask.go[0] * ask.go[0] + ask.go[1] * ask.go[1]);
        let moving = long > 0.1;
        let (s, c) = sin_cos(self.yaw);
        match self.does {
            Does::Goes => {
                if moving {
                    let has = if rushed { 0.0 } else { RUSH_NEEDS };
                    self.rush = ask.hold & RUSHES != 0 && self.winded <= 0.0 && self.breath > has;
                    if self.rush {
                        self.spends(RUSH_COSTS * dt);
                    }
                    out.go = times(ask.go, if self.rush { RUSH } else { RUN });
                    self.yaw = towards(self.yaw, atan2(ask.go[0], ask.go[1]), 16.0 * dt);
                }
            }
            Does::Guards => {
                // One who is spent cannot hold it up.
                if ask.hold & GUARDS == 0 || self.winded > 0.0 {
                    self.now(Does::Goes);
                    return;
                }
                out.go = times(ask.go, GUARDED);
                if let Some(yaw) = ask.aim {
                    self.yaw = towards(self.yaw, yaw, 12.0 * dt);
                }
            }
            Does::Rolls => {
                // Quick at first, slow at the end.
                let u = (self.t / ROLL).min(1.0);
                out.go = times(self.way, ROLL_WAY / ROLL * (1.5 - u));
                self.yaw = atan2(self.way[0], self.way[1]);
                if self.t >= ROLL {
                    self.now(Does::Goes);
                }
            }
            Does::Hews => {
                let swing = arms.swing(usize::from(self.n));
                self.next |= self.wants(HEWS) && self.t > 0.08;
                let last = usize::from(self.n) + 1 == arms.quick.len();
                self.strikes(&swing, (1.0, arms.heft[usize::from(last)]), out);
                if self.next && self.t >= AROUND * swing.long {
                    self.done(HEWS);
                    let n = (usize::from(self.n) + 1) % arms.quick.len().max(1);
                    if let Some(yaw) = ask.aim {
                        self.yaw = yaw;
                    }
                    self.now(Does::Hews);
                    self.n = n as u8;
                    out.begins = Some(Does::Hews);
                } else if self.t >= swing.long {
                    self.now(Does::Goes);
                }
            }
            Does::Holds => {
                out.go = times(ask.go, HELD);
                if let Some(yaw) = ask.aim {
                    self.yaw = towards(self.yaw, yaw, 8.0 * dt);
                }
                if ask.hold & HEAVY == 0 && self.t < TAP {
                    self.yaw = ask.aim.unwrap_or(self.yaw);
                    self.now(Does::Hews);
                    self.n = 0;
                    out.begins = Some(Does::Hews);
                } else if ask.hold & HEAVY == 0 || self.t >= CHARGE + 0.5 {
                    self.spends(HEAVY_COSTS);
                    self.power = ((self.t - TAP) / (CHARGE - TAP)).clamp(0.0, 1.0);
                    self.yaw = ask.aim.unwrap_or(self.yaw);
                    self.now(Does::Heavy);
                    out.begins = Some(Does::Heavy);
                }
            }
            Does::Heavy => {
                let more = 0.7 + 1.2 * self.power;
                self.strikes(&arms.heavy, (more, 0.6 + 0.4 * self.power), out);
                if self.t >= arms.heavy.long {
                    self.now(Does::Goes);
                }
            }
            Does::Dives => {
                out.go = times([s, c], 3.2);
                if footed && self.t > 0.05 {
                    self.now(Does::Slams);
                    out.begins = Some(Does::Slams);
                    out.go = [0.0; 2];
                    out.hit = Some(Hit {
                        reach: 3.1,
                        half: ROUND,
                        harm: arms.heavy.harm,
                        shake: 1.2 * arms.heavy.shake,
                        hard: 0.8,
                    });
                }
            }
            Does::Slams => {
                if self.t >= SLAM {
                    self.now(Does::Goes);
                }
            }
            Does::Hurts => {
                out.go = times(self.way, 3.4 * (1.0 - self.t / HURT).max(0.0));
                if self.t >= HURT {
                    self.now(Does::Goes);
                }
            }
            Does::Lies => {}
        }
    }

    /// Steps into a blow, and bites when it is time.
    fn strikes(&mut self, swing: &Swing, (more, hard): (f32, f32), out: &mut Out) {
        if self.bitten {
            return;
        }
        let (s, c) = sin_cos(self.yaw);
        out.go = times([s, c], swing.lunge / swing.bite);
        if self.t >= swing.bite {
            self.bitten = true;
            out.hit = Some(Hit {
                reach: swing.reach,
                half: swing.half,
                harm: more * swing.harm,
                shake: more * swing.shake,
                hard,
            });
        }
    }

    /// Its blow bit something, `hard`: it holds still for a breath.
    pub fn bites(&mut self, hard: f32) {
        self.stop = self.stop.max(beat::stop(hard));
    }

    /// `blow` comes to it where it is, `at`.
    pub fn takes(&mut self, at: V2, blow: &Blow) -> Took {
        if self.does == Does::Lies {
            return Took::Past;
        }
        if self.does == Does::Rolls && self.t < SAFE {
            if self.t < GLINT && !self.glinted {
                self.glinted = true;
                self.breath = (self.breath + RIGHT).min(BREATH);
                return Took::Glint;
            }
            return Took::Past;
        }
        if self.mercy > 0.0 {
            return Took::Past;
        }
        let d = [blow.from[0] - at[0], blow.from[1] - at[1]];
        let far = sqrt(d[0] * d[0] + d[1] * d[1]);
        let faces = far < 0.4 || round(self.yaw, atan2(d[0], d[1])).abs() < 1.5;
        let guards = self.does == Does::Guards && faces && !blow.void;
        if guards && blow.parry && self.parries && self.t < PARRY {
            self.breath = (self.breath + RIGHT).min(BREATH);
            self.met[0] = 0.0;
            self.bites(0.5);
            return Took::Parried;
        }
        let (mut harm, mut bears) = (blow.harm, 0.0);
        if guards {
            // The breath takes it, and what is left over comes through.
            let most = 1.2 * blow.harm;
            bears = (self.breath / most.max(1.0e-3)).min(1.0);
            self.spends(most.min(self.breath + 0.01));
            harm *= 1.0 - 0.85 * bears;
        }
        self.life = (self.life - harm).max(0.0);
        if self.life <= 0.0 {
            self.way = times(d, -1.0 / far.max(0.01));
            self.now(Does::Lies);
            return Took::Fell;
        }
        // One without the breath for it is struck through it.
        if guards && bears >= 1.0 {
            self.met[1] = 0.0;
            self.bites(0.4);
            return Took::Borne;
        }
        self.way = times(d, -1.0 / far.max(0.01));
        self.now(Does::Hurts);
        self.mercy = MERCY;
        Took::Hurt
    }
}

/// How firmly one stands who is struck: a footing that blows shake, that
/// comes back when it is left alone, and that is gone for a while when it
/// gives way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Poise {
    /// What is left of it, and what a whole one is.
    pub left: f32,
    /// What a whole one is.
    pub most: f32,
    /// For how long yet it is shaken: open to everything.
    pub shaken: f32,
    calm: f32,
}
crate::wire!(struct Poise { left, most, shaken, calm });

impl Default for Poise {
    fn default() -> Self {
        Self::new(40.0)
    }
}

/// How long one is open whose footing gave way.
pub const SHAKEN: f32 = 3.0;
/// What a parry takes of a footing.
pub const PARRIED: f32 = 40.0;

impl Poise {
    /// A whole one.
    pub const fn new(most: f32) -> Self {
        Poise {
            left: most,
            most,
            shaken: 0.0,
            calm: 0.0,
        }
    }

    /// Time goes. True in the step it finds its feet again.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.shaken > 0.0 {
            self.shaken -= dt;
            if self.shaken <= 0.0 {
                (self.shaken, self.left) = (0.0, self.most);
                return true;
            }
            return false;
        }
        self.calm += dt;
        if self.calm > 2.5 {
            self.left = (self.left + 0.25 * self.most * dt).min(self.most);
        }
        false
    }

    /// A blow shakes it, `much`. True when that was what it took.
    pub fn shakes(&mut self, much: f32) -> bool {
        if self.shaken > 0.0 {
            return false;
        }
        (self.left, self.calm) = (self.left - much, 0.0);
        if self.left > 0.0 {
            return false;
        }
        (self.left, self.shaken) = (0.0, SHAKEN);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn asks(press: u8, hold: u8) -> Ask {
        Ask {
            press,
            hold,
            ..Ask::default()
        }
    }

    fn waits(f: &mut Fighter, hold: u8, seconds: f32) -> usize {
        let steps = (seconds / DT) as usize;
        let step = |f: &mut Fighter| f.step(&Arms::SWORD, &asks(0, hold), true, DT);
        (0..steps).filter(|_| step(f).hit.is_some()).count()
    }

    const CLAW: Blow = Blow {
        from: [0.0, 1.0],
        harm: 20.0,
        parry: true,
        void: false,
    };

    #[test]
    fn three_blows_in_a_row_and_each_bites_once() {
        let mut f = Fighter::new();
        let (mut hits, mut row) = (0, [false; 3]);
        for _ in 0..100 {
            let out = f.step(&Arms::SWORD, &asks(HEWS, 0), true, DT);
            row[usize::from(f.n)] = true;
            hits += usize::from(out.hit.is_some());
        }
        assert_eq!(row, [true; 3]);
        // 0.33 + 0.33 + 0.51 s, one and a third times round.
        assert!((4..=5).contains(&hits), "{hits}");
    }

    #[test]
    fn a_press_a_little_early_is_not_lost_and_one_long_before_is() {
        for (early, comes) in [(0.15, true), (0.3, false)] {
            let mut f = Fighter::new();
            f.step(&Arms::SWORD, &asks(ROLLS, 0), true, DT);
            waits(&mut f, 0, ROLLED - early);
            f.step(&Arms::SWORD, &asks(HEWS, 0), true, DT);
            let hits = waits(&mut f, 0, 0.9);
            assert_eq!(hits, usize::from(comes), "{early}");
        }
    }

    #[test]
    fn a_roll_gets_one_out_of_a_blow_that_has_not_bitten() {
        let mut f = Fighter::new();
        f.step(&Arms::SWORD, &asks(HEWS, 0), true, DT);
        f.step(&Arms::SWORD, &asks(ROLLS, 0), true, DT);
        assert_eq!(f.does, Does::Rolls);
        assert_eq!(f.takes([0.0; 2], &CLAW), Took::Glint);
        assert_eq!(f.takes([0.0; 2], &CLAW), Took::Past);
    }

    #[test]
    fn a_guard_parries_at_once_and_bears_later() {
        let mut f = Fighter::new();
        f.step(&Arms::SWORD, &asks(0, GUARDS), true, DT);
        assert_eq!(f.takes([0.0; 2], &CLAW), Took::Parried);
        waits(&mut f, GUARDS, 0.5);
        let life = f.life;
        assert_eq!(f.takes([0.0; 2], &CLAW), Took::Borne);
        assert!((life - f.life - 3.0).abs() < 0.1, "{}", f.life);
        // From behind it is no guard, and nothing helps against the void.
        let behind = Blow {
            from: [0.0, -1.0],
            ..CLAW
        };
        assert_eq!(f.takes([0.0; 2], &behind), Took::Hurt);
    }

    #[test]
    fn a_guard_without_breath_lets_it_through() {
        let mut f = Fighter::new();
        f.step(&Arms::SWORD, &asks(0, GUARDS), true, DT);
        waits(&mut f, GUARDS, 0.5);
        f.breath = 0.1;
        assert_eq!(f.takes([0.0; 2], &CLAW), Took::Hurt);
        assert!(f.life < 81.0 && f.winded > 1.0);
        // And one who is spent has none.
        waits(&mut f, GUARDS, HURT + 0.1);
        f.step(&Arms::SWORD, &asks(0, 0), true, DT);
        f.step(&Arms::SWORD, &asks(0, GUARDS), true, DT);
        assert_eq!(f.does, Does::Goes);
    }

    #[test]
    fn a_blow_held_back_is_harder_the_longer() {
        let harm = |held: f32| {
            let mut f = Fighter::new();
            f.step(&Arms::SWORD, &asks(0, HEAVY), true, DT);
            waits(&mut f, HEAVY, held);
            (0..60)
                .find_map(|_| f.step(&Arms::SWORD, &asks(0, 0), true, DT).hit)
                .map(|h| h.harm)
        };
        let (short, long) = (harm(0.1).unwrap(), harm(1.0).unwrap());
        // Hardly held it is a quick one, and else it grows.
        assert_eq!(short, 8.0);
        let some = harm(0.2).unwrap();
        assert!((18.0..22.0).contains(&some), "{some}");
        assert!((49.0..50.0).contains(&long), "{long}");
    }

    #[test]
    fn out_of_a_leap_it_comes_down_on_all_of_them() {
        let mut f = Fighter::new();
        assert!(f.step(&Arms::SWORD, &asks(LEAPS, 0), true, DT).leap);
        f.step(&Arms::SWORD, &asks(HEWS, 0), false, DT);
        assert_eq!(f.does, Does::Dives);
        for _ in 0..20 {
            f.step(&Arms::SWORD, &asks(0, 0), false, DT);
        }
        let hit = f.step(&Arms::SWORD, &asks(0, 0), true, DT).hit.unwrap();
        assert!(hit.reaches([0.0; 2], 0.0, [0.0, -2.0], 0.3));
        assert_eq!(f.does, Does::Slams);
    }

    #[test]
    fn a_blow_goes_to_the_one_that_is_meant() {
        let foes = [([0.0, 3.0], 0.4), ([3.0, 0.0], 0.4), ([0.0, -1.0], 0.4)];
        let to = |want: f32| aims([0.0; 2], want, 2.5, foes.iter().copied());
        assert!(to(0.2).abs() < 0.01);
        assert!((to(1.4) - PI / 2.0).abs() < 0.01);
        // What is close behind is struck when nothing is ahead.
        assert!((to(-1.9) + PI).abs() < 0.01 || (to(-1.9) - PI).abs() < 0.01);
        assert_eq!(aims([50.0; 2], 0.3, 2.5, foes.iter().copied()), 0.3);
    }

    #[test]
    fn a_footing_gives_way_and_comes_back() {
        let mut p = Poise::new(30.0);
        assert!(!p.shakes(20.0));
        assert!(p.shakes(12.0));
        assert!(!p.shakes(12.0));
        let steps = (0..400).position(|_| p.step(DT)).unwrap();
        assert!((170..190).contains(&steps), "{steps}");
        assert_eq!(p.left, 30.0);
    }

    #[test]
    fn it_goes_over_the_wire_whole() {
        use crate::wire::Wire;
        let mut f = Fighter::new();
        f.step(&Arms::SWORD, &asks(HEWS, RUSHES), true, DT);
        assert_eq!(Fighter::from_bytes(&f.to_bytes()), Some(f));
    }

    /// What is pressed again and again is never the best there is: the one
    /// held back is, for as long as there is breath.
    #[test]
    fn a_heavy_blow_is_worth_its_wait_and_no_more() {
        let harm = |holds: usize, rests: usize| {
            let mut f = Fighter::new();
            let mut sum = 0.0;
            for k in 0..60 * 20 {
                let hold = if k % (holds + rests) < holds {
                    HEAVY
                } else {
                    0
                };
                let out = f.step(&Arms::SWORD, &asks(0, hold), true, DT);
                sum += out.hit.map_or(0.0, |h| h.harm);
            }
            sum / 20.0
        };
        let row = {
            let mut f = Fighter::new();
            let step = |_| f.step(&Arms::SWORD, &asks(HEWS, 0), true, DT).hit;
            (0..60 * 20).filter_map(step).map(|h| h.harm).sum::<f32>() / 20.0
        };
        // As quick as a finger goes, at every pace.
        let taps = (2..14).flat_map(|h| (2..50).map(move |r| (h, r)));
        let best = taps.map(|(h, r)| harm(h, r)).fold(0.0, f32::max);
        let full = harm(56, 38);
        assert!(best < 1.25 * row, "tapped {best}, a row {row}");
        assert!((row..1.8 * row).contains(&full), "full {full}, a row {row}");
    }

    #[test]
    fn a_heavy_blow_pressed_early_waits() {
        for first in [HEWS, ROLLS] {
            let mut f = Fighter::new();
            f.step(&Arms::SWORD, &asks(first, 0), true, DT);
            waits(&mut f, HEAVY, 0.9);
            assert_eq!(f.does, Does::Holds, "after {first}");
        }
    }

    #[test]
    fn a_rush_takes_the_breath_and_one_rests_before_the_next() {
        let mut f = Fighter::new();
        let ask = Ask {
            go: [0.0, 1.0],
            hold: RUSHES,
            ..Ask::default()
        };
        let mut rushed = std::vec::Vec::new();
        for _ in 0..60 * 60 {
            f.step(&Arms::SWORD, &ask, true, DT);
            rushed.push(f.rush);
        }
        let first = rushed.iter().take_while(|r| **r).count() as f32 * DT;
        assert!((8.0..10.0).contains(&first), "{first}");
        let share = rushed.iter().filter(|r| **r).count() as f32 / rushed.len() as f32;
        assert!((0.35..0.65).contains(&share), "{share}");
        // It is on or off for a while, and does not flicker.
        assert!(rushed.windows(2).filter(|w| w[0] != w[1]).count() < 40);
    }

    #[test]
    fn a_guard_is_held_towards_the_one_who_strikes_first() {
        let blows = [([0.0, 3.0], 0.6), ([-2.0, 0.0], 0.1)];
        let yaw = wards([0.0; 2], blows.into_iter()).unwrap();
        assert!((yaw + PI / 2.0).abs() < 0.01);
        assert_eq!(wards([0.0; 2], [].into_iter()), None);
        // Raised at the last moment it is that way at once.
        let mut f = Fighter::new();
        let ask = Ask {
            aim: Some(yaw),
            ..asks(0, GUARDS)
        };
        f.step(&Arms::SWORD, &ask, true, DT);
        let from = Blow {
            from: [-2.0, 0.0],
            ..CLAW
        };
        assert_eq!(f.takes([0.0; 2], &from), Took::Parried);
    }

    #[test]
    fn a_guard_that_is_raised_again_and_again_only_bears() {
        let mut f = Fighter::new();
        f.breath = 100.0;
        let mut parried = 0;
        for k in 0..60 * 20 {
            let hold = if k % 12 < 6 { GUARDS } else { 0 };
            f.step(&Arms::SWORD, &asks(0, hold), true, DT);
            if k % 60 == 50 {
                (f.breath, f.life) = (100.0, 100.0);
                parried += usize::from(f.takes([0.0; 2], &CLAW) == Took::Parried);
            }
        }
        assert_eq!(parried, 0);
        // One that has been down for a while is as good as the first.
        waits(&mut f, 0, 0.5);
        f.step(&Arms::SWORD, &asks(0, GUARDS), true, DT);
        assert_eq!(f.takes([0.0; 2], &CLAW), Took::Parried);
    }

    #[test]
    fn what_makes_no_sense_does_no_harm() {
        let bare = Arms {
            quick: &[],
            ..Arms::SWORD
        };
        for wild in [f32::NAN, f32::INFINITY, -1.0e9, 1.0e30] {
            for hold in 0..8 {
                let mut f = Fighter::new();
                for k in 0..400 {
                    // Rolls for a while, and then only blows.
                    let ask = Ask {
                        go: [wild.clamp(-1.0, 1.0), 0.0],
                        press: if k < 100 { HEWS | ROLLS } else { HEWS },
                        hold,
                        aim: Some(wild),
                    };
                    let out = f.step(&bare, &ask, true, DT);
                    assert!(out.go.iter().all(|v| v.is_finite()));
                    assert!(f.yaw.is_finite() && f.yaw.abs() < 3.2);
                }
            }
        }
    }

    /// Nobody goes through another: straight at one he stops, askew he goes
    /// round, and one who stands in another comes out.
    #[test]
    fn nobody_goes_through_another() {
        let there = [0.0, 5.0];
        for (at, go, passes) in [
            ([0.0, 0.0], [0.0, 6.0], false),
            ([0.4, 0.0], [0.0, 6.0], true),
            ([0.1, 5.1], [0.0, 0.0], false),
        ] {
            let mut at: V2 = at;
            for k in 0..180 {
                let v = round_about(at, go, [there].into_iter(), 0.85, DT);
                at = [at[0] + DT * v[0], at[1] + DT * v[1]];
                let d = [at[0] - there[0], at[1] - there[1]];
                let far = sqrt(d[0] * d[0] + d[1] * d[1]);
                assert!(far > 0.849 || k < 30, "{far} at {k}");
            }
            assert_eq!(at[1] > 6.0, passes, "{at:?}");
        }
    }
}
