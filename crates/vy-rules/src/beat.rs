//! The time of a blow: how long it warns, when it bites and how long it is
//! open after, and the curves that give it weight.
//!
//! The rules, the pose, the mark on the ground and the sound all read the
//! same [`Beat`], and so they agree. The rules ask [`Beat::went`], which
//! tells of a bite once, however long a step is; the picture asks
//! [`Beat::draws`], [`Beat::lands`] and [`Beat::rests`].
//!
//! ```
//! use vy_rules::beat::{Beat, Went};
//! let hew = Beat { warn: 0.95, blow: 0.14, open: 0.7 };
//! assert_eq!(hew.went(0.9, 1.4), Went::Bites);
//! assert_eq!(hew.went(1.4, 1.9), Went::Over);
//! ```

use crate::math::{cos, exp, sin, sqrt};
use crate::walk::V2;

/// An act in three times, in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Beat {
    /// How long it is seen coming.
    pub warn: f32,
    /// How long the blow itself is: it bites as this begins.
    pub blow: f32,
    /// How long who struck is open after it.
    pub open: f32,
}

/// What a step of time brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    /// Nothing new.
    On,
    /// It bites, in this step and no other.
    Bites,
    /// It is over.
    Over,
}

/// How far the blow has come as it bites: the rest is follow-through.
pub const BITES: f32 = 0.74;

fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

impl Beat {
    /// All of it.
    pub fn long(&self) -> f32 {
        self.warn + self.blow + self.open
    }

    /// What came between `before` and `now`, both seconds since it began;
    /// `before` is less than 0 in its very first step when it bites at once.
    pub fn went(&self, before: f32, now: f32) -> Went {
        if before < self.warn && now >= self.warn {
            Went::Bites
        } else if now >= self.long() {
            Went::Over
        } else {
            Went::On
        }
    }

    /// The same act `k` times as slow to warn, and never shorter to warn
    /// than `least`: for a level that is easier. The blow is as it is.
    pub fn slower(self, k: f32, least: f32) -> Beat {
        Beat {
            warn: (self.warn * k).max(least),
            ..self
        }
    }

    /// How long before the bite the weapon is let go.
    fn swing(&self) -> f32 {
        (0.35 * self.warn).min(0.16)
    }

    /// How far it is drawn back, 0 to 1: back softly, held trembling a
    /// little, and let go just before it bites.
    pub fn draws(&self, t: f32) -> f32 {
        let go = self.warn - self.swing();
        if t <= 0.0 || go <= 0.0 {
            return 0.0;
        }
        let held = |t: f32| {
            let shakes = ((t - 0.7 * go) / (0.3 * go)).clamp(0.0, 1.0);
            ease(t / (0.7 * go)) - 0.02 * shakes * (1.0 + sin(75.0 * t))
        };
        if t < go {
            return held(t);
        }
        let u = (t - go) / self.swing().max(1.0e-3);
        held(go) * (1.0 - u * u).max(0.0)
    }

    /// How far the blow has gone, 0 to 1: faster and faster until it bites,
    /// at [`BITES`] and at its fastest just then, and softly out.
    pub fn lands(&self, t: f32) -> f32 {
        let long = self.swing().max(1.0e-3);
        let u = (t - (self.warn - long)) / long;
        if u <= 0.0 {
            0.0
        } else if u <= 1.0 {
            BITES * u * u
        } else {
            // As fast as it came, and then ever slower.
            let left = 1.0 - BITES;
            let rest = 3.0 * left * long / (2.0 * BITES);
            let v = (1.0 - (t - self.warn) / rest).max(0.0);
            1.0 - left * v * v * v
        }
    }

    /// How far it has come back to where it began, 0 to 1, while it is open.
    pub fn rests(&self, t: f32) -> f32 {
        ease((t - self.warn - self.blow) / self.open.max(1.0e-3))
    }
}

/// How long both stand still as a blow bites, in seconds: `hard` 0 to 1.
/// Over a net it belongs to the rules, or the page and the room part.
pub fn stop(hard: f32) -> f32 {
    let h = hard.clamp(0.0, 1.0);
    0.036 + 0.02 * h + 0.076 * h * h
}

/// How far a body gives way `age` seconds after a blow, 0 to 1 and back: at
/// once, and softly home. One that strikes itself is best given half of it,
/// so that its warning can still be read.
pub fn flinch(age: f32) -> f32 {
    if age <= 0.0 {
        return 0.0;
    }
    // 1 where it is most, a twentieth of a second on.
    let u = age / 0.05;
    u * exp(1.0 - u.min(80.0))
}

/// How the eye shakes `age` seconds after a blow as hard as `hard` (0 to 1):
/// to the side and up, −1 to 1. Let the player turn it off.
pub fn shake(age: f32, hard: f32) -> V2 {
    if !(0.0..=1.0).contains(&age) {
        return [0.0; 2];
    }
    let k = sqrt(hard.clamp(0.0, 1.0)) * exp(-9.0 * age);
    [k * sin(71.0 * age + 0.6), k * sin(97.0 * age + 2.1)]
}

/// How long the eye feels a blow of one's own, seconds.
pub const JOLTS: f32 = 0.4;

/// What a blow of one's own does to the eye `age` seconds after it bit: how far
/// in it goes, and how far down, metres. One of middling force or less does
/// nothing: what every blow does nobody feels. Let the player turn it off.
pub fn jolt(age: f32, hard: f32) -> V2 {
    let much = ((hard - 0.45) / 0.55).clamp(0.0, 1.0);
    if much <= 0.0 || !(0.0..JOLTS).contains(&age) {
        return [0.0; 2];
    }
    let much = much * (age / 0.03).min(1.0) * (1.0 - age / JOLTS);
    [
        0.16 * much * exp(-7.0 * age),
        0.075 * much * exp(-9.0 * age) * cos(30.0 * age),
    ]
}

/// How many may strike at the same time: the others go round and wait.
///
/// Made anew each step from how many strike already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens(usize);

impl Tokens {
    /// `most` at a time, of which `busy` do already.
    pub fn new(most: usize, busy: usize) -> Self {
        Tokens(most.saturating_sub(busy))
    }

    /// Whether one more may; if so it is one fewer for the rest.
    pub fn take(&mut self) -> bool {
        let may = self.0 > 0;
        self.0 -= usize::from(may);
        may
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEW: Beat = Beat {
        warn: 0.95,
        blow: 0.14,
        open: 0.7,
    };

    #[test]
    fn it_bites_once_however_long_a_step_is() {
        for beat in [
            HEW,
            Beat {
                warn: 0.0,
                blow: 0.1,
                open: 0.0,
            },
        ] {
            for dt in [1.0 / 60.0, 0.05, 0.31, 1.0, 5.0] {
                let (mut bites, mut over, mut t) = (0, 0, -dt);
                while over == 0 {
                    match beat.went(t, t + dt) {
                        Went::Bites => bites += 1,
                        Went::Over => over += 1,
                        Went::On => {}
                    }
                    t += dt;
                }
                assert_eq!(bites, 1, "{beat:?} {dt}");
            }
        }
    }

    #[test]
    fn it_is_fastest_as_it_bites() {
        for warn in [0.2, 0.5, 0.95, 2.0] {
            let beat = Beat { warn, ..HEW };
            assert!((beat.lands(warn) - BITES).abs() < 1.0e-5);
            let at = |k: i32| k as f32 / 600.0;
            let fast = |k: i32| beat.lands(at(k + 1)) - beat.lands(at(k));
            let (mut best, mut was) = ((0.0, 0), 0.0);
            for k in 0..1800 {
                assert!(fast(k) >= 0.0, "it goes back at {}", at(k));
                if fast(k) > best.0 {
                    best = (fast(k), k);
                }
                assert!((beat.lands(at(k)) - was).abs() < 0.06, "leaps at {}", at(k));
                was = beat.lands(at(k));
            }
            assert!((at(best.1) - warn).abs() < 0.02, "{} {warn}", at(best.1));
            assert_eq!(beat.lands(warn + 1.0), 1.0);
        }
    }

    #[test]
    fn it_is_drawn_back_held_and_let_go() {
        assert_eq!(HEW.draws(0.0), 0.0);
        assert!(HEW.draws(0.75) > 0.95 && HEW.draws(0.95) < 1.0e-3);
        for k in 0..1200 {
            let t = k as f32 / 600.0;
            let (a, b) = (HEW.draws(t), HEW.draws(t + 1.0 / 600.0));
            assert!((0.0..=1.0).contains(&a) && (a - b).abs() < 0.03, "{t}");
        }
        assert!(HEW.rests(1.0) == 0.0 && HEW.rests(1.8) == 1.0);
        // On the easiest level nothing comes sooner than it can be seen.
        let easy = Beat { warn: 0.3, ..HEW }.slower(1.4, 0.9);
        assert_eq!((easy.warn, easy.blow), (0.9, HEW.blow));
    }

    #[test]
    fn the_harder_the_longer_and_all_of_it_ends() {
        assert!(stop(0.0) < stop(0.5) && stop(0.5) < stop(1.0) && stop(9.0) == stop(1.0));
        assert!((flinch(0.05) - 1.0).abs() < 1.0e-5 && flinch(0.6) < 0.01 && flinch(-1.0) == 0.0);
        let far = |hard: f32| {
            let all = (0..60).map(|k| shake(k as f32 / 60.0, hard));
            all.fold(0.0f32, |m, v| m.max(v[0].abs()).max(v[1].abs()))
        };
        assert!(far(1.0) > far(0.3) && far(1.0) <= 1.0 && far(0.0) == 0.0);
        assert_eq!(shake(1.5, 1.0), [0.0; 2]);
    }

    #[test]
    fn no_more_strike_than_may() {
        let mut may = Tokens::new(2, 1);
        assert_eq!([may.take(), may.take(), may.take()], [true, false, false]);
        assert!(!Tokens::new(1, 3).take());
    }

    #[test]
    fn only_a_hard_blow_is_felt_in_the_eye() {
        let most = |hard: f32| {
            let all = (0..60).map(|i| jolt(i as f32 / 120.0, hard));
            all.fold([0.0f32; 2], |m, j| [m[0].max(j[0]), m[1].max(j[1].abs())])
        };
        assert_eq!(most(0.2), [0.0; 2]);
        let (some, all) = (most(0.6), most(1.0));
        assert!(some[0] > 0.01 && all[0] > 2.0 * some[0], "{some:?} {all:?}");
        // Felt, but nobody is made seasick.
        assert!(all[0] < 0.2 && all[1] < 0.1, "{all:?}");
        assert_eq!(jolt(JOLTS, 1.0), [0.0; 2]);
    }
}
