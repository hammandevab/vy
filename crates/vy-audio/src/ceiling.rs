//! Who gives way when all that plays is too loud together (SPEC-11.3.6):
//! the loudest. A ceiling over each sound comes down until the sum fits,
//! and what is under it is heard as it is: music and speech go on under a
//! bang. The [`Limiter`](crate::Limiter) holds the sum itself, sample for
//! sample, until the ceiling has come down, which is within two blocks.
//!
//! Only `+`, `-`, `*`, `/` of `f32` are used: the same bits on every
//! machine. While the sum fits there is no ceiling, and nothing is
//! multiplied with anything.

/// Frames between two looks at the sum: 5 ms.
pub const LOOK: usize = 240;
/// How much of a sound's loudness is left a look later, when it has
/// fallen: a ceiling that followed the wave would bend it.
const FALLS: f32 = 0.9;
/// Looks the sum is well under before the ceiling goes up, and how much it
/// goes up each look: 50 ms, and some 65 dB a second.
const WAITS: u8 = 10;
const RISES: f32 = 1.04;
/// Well under: a sum this much of the most there is room for.
const NEAR: f32 = 0.9;
/// What the sum is to be when it was over: the limiter has nothing left
/// to do.
const AIM: f32 = 0.97;
/// How far over the sum is before there is a ceiling.
const SLACK: f32 = 1.1;
/// It comes no lower than this part of the most: 36 dB down.
const LEAST: f32 = 1.0 / 64.0;

/// How loud a sound is, over some looks, and what is left of it.
#[derive(Clone, Copy, Debug)]
pub struct Yield {
    loud: f32,
    pub gain: f32,
    /// The most it is multiplied with in this look.
    most: f32,
}

impl Yield {
    /// A sound that begins: it is under the ceiling from its first sample.
    pub fn new() -> Yield {
        Yield {
            loud: 0.0,
            gain: 1.0,
            most: 1.0,
        }
    }

    /// It was `loud` in the look that has gone by, and gave way to nothing.
    pub fn begin(&mut self, loud: f32) {
        (self.loud, self.gain, self.most) = (loud, 1.0, 1.0);
    }

    /// The next look, in which it is `peak` at most, under `ceiling`: what
    /// it is to be multiplied with at the end of it. `begins` when nothing
    /// of it is heard yet.
    pub fn look(&mut self, peak: f32, ceiling: f32, begins: bool) -> f32 {
        self.loud = peak.max(self.loud * FALLS);
        let to = if self.loud > ceiling {
            ceiling / self.loud
        } else {
            1.0
        };
        if begins {
            self.gain = to;
        }
        self.most = self.gain.max(to);
        to
    }

    /// The loudest it is in this look, or was in the one that has gone by.
    pub fn heard(&self) -> f32 {
        self.loud * self.most
    }
}

/// The ceiling, in what the sum is counted in.
#[derive(Clone, Copy, Debug)]
pub struct Ceiling {
    most: f32,
    at: f32,
    waits: u8,
}

impl Ceiling {
    /// None, over a sum that has room for `most`.
    pub fn new(most: f32) -> Ceiling {
        Ceiling {
            most,
            at: f32::INFINITY,
            waits: 0,
        }
    }

    /// Where it is: infinite when there is none.
    pub fn at(&self) -> f32 {
        self.at
    }

    pub fn is_none(&self) -> bool {
        self.at == f32::INFINITY
    }

    /// A look has gone by, in which the sum was `sum` at most before the
    /// limiter, and its loudest sound `loudest`.
    pub fn look(&mut self, sum: f32, loudest: f32) {
        // A little over is the limiter's alone: the edge of one loud sound.
        if sum > self.most * if self.is_none() { SLACK } else { 1.0 } {
            let to = (loudest * AIM * (self.most / sum)).max(self.most * LEAST);
            self.at = self.at.min(to);
            self.waits = WAITS;
        } else if self.is_none() {
            // Nothing to do.
        } else if sum > self.most * NEAR {
            self.waits = WAITS;
        } else if self.waits > 0 {
            self.waits -= 1;
        } else {
            self.at *= RISES;
            // A single sound is no louder than the most.
            if self.at >= self.most * 1.05 {
                self.at = f32::INFINITY;
            }
        }
    }
}
