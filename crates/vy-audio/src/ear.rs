//! A place heard in headphones (SPEC-11.3.15): what a measured head does
//! to a sound from each direction, as sums of sixteen filters that are
//! the same for every voice. A voice costs its sixteen weights and a delay
//! for each ear, however exact the filters are, and all voices are heard
//! as well as the first.
//!
//! Only `+`, `-`, `*`, `/` and square roots of `f32` are used: the same
//! bits on every machine.

use crate::ear_table::{EAR, ONE, TAPS, TURN};
use crate::stage::{Block, BLOCK};

/// Filters for each ear.
pub const HARMONICS: usize = 16;
/// Those that change sign when left and right change place: the right ear
/// is the left one, mirrored.
const ODD: [bool; HARMONICS] = [
    false, false, true, false, true, true, false, false, false, true, true, false, false, true,
    false, false,
];
/// Samples a sound straight ahead is late.
const MIDDLE: f32 = 17.0;
/// The most samples a sound is late in one ear.
pub const LATEST: usize = 36;

/// The weights of the filters for the direction `d` (forward, left, up;
/// of length one), `near` (0 to 1) of it: at 0 the sound is in the middle
/// of the head and has no direction.
pub fn harmonics([x, y, z]: [f32; 3], near: f32) -> [f32; HARMONICS] {
    let mut out = [
        1.0,
        x,
        y,
        z,
        x * y,
        y * z,
        x * z,
        (x * x - y * y) * 0.5,
        (3.0 * z * z - 1.0) * 0.5,
        2.0 * x * y * z,
        y * (3.0 * x * x - y * y) * 0.5,
        x * (x * x - 3.0 * y * y) * 0.5,
        z * (x * x - y * y),
        y * (5.0 * z * z - 1.0) * 0.5,
        x * (5.0 * z * z - 1.0) * 0.5,
        z * (5.0 * z * z - 3.0) * 0.5,
    ];
    for v in &mut out[1..] {
        *v *= near;
    }
    out
}

/// How many samples late a sound is in the left and the right ear, when
/// its direction is `left` (−1 to 1) to the left.
pub fn late(left: f32) -> [usize; 2] {
    let s = left * left;
    let turn = left * (TURN[0] + s * (TURN[1] + s * TURN[2]));
    [MIDDLE - turn, MIDDLE + turn].map(|v| ((v + 0.5) as usize).min(LATEST))
}

/// What is on its way through the filters.
pub struct Ears {
    /// For each ear and filter: the end of the last block, and this one.
    into: Box<[[[f32; TAPS + BLOCK]; HARMONICS]; 2]>,
    /// Blocks until there is nothing of a voice here.
    left: u8,
}

impl Ears {
    pub fn new() -> Ears {
        Ears {
            into: Box::new([[[0.0; TAPS + BLOCK]; HARMONICS]; 2]),
            left: 0,
        }
    }

    pub fn is_silent(&self) -> bool {
        self.left == 0
    }

    pub fn silence(&mut self) {
        if self.left > 0 {
            *self.into = [[[0.0; TAPS + BLOCK]; HARMONICS]; 2];
            self.left = 0;
        }
    }

    /// Samples of a voice as they come to ear `ear`, with the weights of
    /// where it is.
    pub fn add(&mut self, ear: usize, from: &Block, weights: &[f32; HARMONICS]) {
        self.left = 2;
        for ((into, weight), odd) in self.into[ear].iter_mut().zip(weights).zip(ODD) {
            let weight = if ear == 1 && odd { -weight } else { *weight };
            for (into, from) in into[TAPS..].iter_mut().zip(from) {
                *into += from * weight;
            }
        }
    }

    /// What both ears hear of the block, added to `out`; and on to the
    /// next.
    pub fn mix(&mut self, out: &mut [Block; 2]) {
        if self.left == 0 {
            return;
        }
        for (into, out) in self.into.iter_mut().zip(out) {
            for (into, taps) in into.iter_mut().zip(&EAR) {
                for (k, tap) in taps.iter().enumerate() {
                    let tap = f32::from(*tap) * (1.0 / ONE);
                    let Some(late) = into[TAPS - k..].first_chunk::<BLOCK>() else {
                        continue;
                    };
                    for n in 0..BLOCK {
                        out[n] += late[n] * tap;
                    }
                }
                into.copy_within(BLOCK.., 0);
                into[TAPS..].fill(0.0);
            }
        }
        self.left -= 1;
    }
}
