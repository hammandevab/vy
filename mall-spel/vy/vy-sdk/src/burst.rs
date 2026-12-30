//! Sparks that fly from where something struck, and dust that goes out over
//! the ground.
//!
//! Where a spark is follows from its number and its age, so nothing is
//! remembered between two frames: the rules' list of what happened is all
//! there is. [`burst`] and [`puffs`] fill a list, and a page draws one a
//! colour with [`Frame::sparks`](crate::Frame::sparks).
//!
//! ```ignore
//! let mut gold = Vec::new();
//! for h in &rules.happened {
//!     burst(&mut gold, h.at, h.n, now - h.time, &Burst::air(22, 0.45, 8.0, 0.09));
//! }
//! f.sparks(&Sparks { image: Some(SPARK), tint: [7.0, 4.6, 1.9], cells: 2, additive: true }, &gold)?;
//! ```
//!
//! The image has four cells, two by two: a soft glow, a glint, a hot dot and
//! a puff.

use alloc::vec::Vec;

use crate::m3::Spark;
use crate::math::{cos, exp, sin, sqrt};
use crate::space::{add, chance, TAU, V3};

/// How sparks fly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    /// How many.
    pub count: u32,
    /// How long they last, in seconds.
    pub seconds: f32,
    /// How fast the fastest goes at first, metres a second.
    pub speed: f32,
    /// How large they are, in metres.
    pub size: f32,
    /// How soon what they fly through stops them, a second.
    pub brakes: f32,
    /// How far they have fallen after a second, in metres; less than 0 and
    /// they rise.
    pub falls: f32,
    /// How steeply down and up they go: −1 straight down, 1 straight up.
    pub steep: (f32, f32),
    /// How much of what goes steeply is taken from what goes along the
    /// ground.
    pub round: f32,
}

impl Burst {
    /// `count` through the air, for `seconds`: they fall.
    pub const fn air(count: u32, seconds: f32, speed: f32, size: f32) -> Self {
        Burst {
            count,
            seconds,
            speed,
            size,
            brakes: 5.0,
            falls: 2.6,
            steep: (-0.5, 1.2),
            round: 0.75,
        }
    }

    /// `count` through water: they rise a little.
    pub const fn water(count: u32, seconds: f32, speed: f32, size: f32) -> Self {
        Burst {
            brakes: 4.0,
            falls: -0.5,
            steep: (-0.7, 1.3),
            round: 0.7,
            ..Self::air(count, seconds, speed, size)
        }
    }
}

/// Sparks nearer the ground than this are not drawn.
const FLOOR: f32 = 0.02;

/// A spark at `at`, `size` across, `fade` (0–1) of its light, in `cell` of
/// the sparks' image: 0 a soft glow, 1 a glint, 2 a hot dot, 3 a puff. `i` is
/// its number, by which it is turned.
pub fn spark(at: V3, size: f32, i: u32, fade: f32, cell: u8) -> Spark {
    Spark {
        at,
        size,
        rgba: [255, 255, 255, (255.0 * fade.clamp(0.0, 1.0)) as u8],
        cell,
        turn: (chance(i, 31, 7) * 65_535.0) as u16,
    }
}

/// The sparks thrown from `at` `age` seconds ago; `seed` is what struck's own
/// number. The ground is at 0: none is under it.
pub fn burst(out: &mut Vec<Spark>, at: V3, seed: u32, age: f32, b: &Burst) {
    let k = 1.0 - age / b.seconds;
    if k <= 0.0 || age < 0.0 {
        return;
    }
    let far = (1.0 - exp(-b.brakes * age)) / b.brakes;
    let (low, high) = b.steep;
    for i in 0..b.count {
        let j = seed.wrapping_mul(977).wrapping_add(i);
        let up = (high - low) * chance(j, 11, 1) + low;
        let ph = TAU * chance(j, 12, 1);
        let flat = sqrt((1.0 - (b.round * up) * (b.round * up)).max(0.0));
        let v = b.speed * (0.35 + 0.65 * chance(j, 13, 1));
        let p = add(
            at,
            [
                v * far * flat * cos(ph),
                v * far * up - b.falls * age * age,
                v * far * flat * sin(ph),
            ],
        );
        if p[1] > FLOOR {
            let size = b.size * (0.5 + chance(j, 14, 1)) * (0.4 + 0.6 * k);
            out.push(spark(p, size, j, k, if i % 4 == 0 { 1 } else { 2 }));
        }
    }
}

/// `n` puffs of dust from `at` on the ground, `age` seconds ago, out to `r`
/// metres in `seconds`: a foot that came down, something heavy that fell.
pub fn puffs(out: &mut Vec<Spark>, at: V3, seed: u32, n: u32, age: f32, seconds: f32, r: f32) {
    let k = 1.0 - age / seconds;
    if k <= 0.0 || age < 0.0 {
        return;
    }
    let far = 1.0 - k * k;
    for i in 0..n {
        let j = seed.wrapping_mul(613).wrapping_add(i);
        let a = TAU * chance(j, 21, 1);
        let q = r * (0.25 + 0.75 * far) * (0.5 + 0.5 * chance(j, 22, 1));
        let y = 0.2 + 0.9 * far * chance(j, 23, 1);
        let mut s = spark(
            [at[0] + q * cos(a), at[1] + y, at[2] + q * sin(a)],
            0.5 + 1.3 * far * (0.4 + chance(j, 24, 1)),
            j,
            0.42 * k,
            3,
        );
        s.rgba = [205, 220, 205, s.rgba[3]];
        out.push(s);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn sparks_follow_from_their_number_and_age() {
        for b in [
            Burst::air(40, 0.5, 9.0, 0.1),
            Burst::water(40, 0.5, 9.0, 0.1),
        ] {
            let at = |age: f32| {
                let mut out = Vec::new();
                burst(&mut out, [1.0, 0.3, 2.0], 7, age, &b);
                out
            };
            assert_eq!(at(0.2), at(0.2));
            for k in 0..30 {
                let all = at(k as f32 / 60.0);
                assert!(all.len() <= 40 && all.iter().all(|s| s.at[1] > FLOOR));
            }
            assert!(!at(0.0).is_empty() && at(0.5).is_empty() && at(-0.1).is_empty());
            // They fly apart, and in the air they come down.
            let wide = |age| {
                let far = |s: &Spark| (s.at[0] - 1.0).abs().max((s.at[2] - 2.0).abs());
                at(age).iter().map(far).fold(0.0, f32::max)
            };
            assert!(wide(0.3) > wide(0.05));
        }
    }

    #[test]
    fn dust_goes_out_over_the_ground() {
        let mut out = Vec::new();
        puffs(&mut out, [0.0, 1.0, 0.0], 3, 20, 0.6, 0.9, 2.0);
        assert_eq!(out.len(), 20);
        for s in &out {
            let far = sqrt(s.at[0] * s.at[0] + s.at[2] * s.at[2]);
            assert!(far <= 2.0 && (1.0..2.3).contains(&s.at[1]) && s.cell == 3);
        }
        out.clear();
        puffs(&mut out, [0.0; 3], 3, 20, 1.0, 0.9, 2.0);
        puffs(&mut out, [0.0; 3], 3, 20, -0.1, 0.9, 2.0);
        assert!(out.is_empty());
    }
}
