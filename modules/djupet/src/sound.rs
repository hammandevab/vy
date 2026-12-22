//! The fight's sounds and its music, worked out here: no recording is in
//! the page (ABI 1.3, SPEC appendix F). The sounds are made a
//! little in each frame while the page builds its world; the music is single notes,
//! played as their time comes.

use alloc::vec::Vec;
use vy_sdk::snd::{self, SoundId};

use crate::sim::{Fight, What};
use vy_sdk::math::{cos, exp, floor, pow, sin};
use vy_sdk::space::{chance, TAU};

const RATE: f32 = 16_000.0;

/// The sounds, in the order they are made.
#[derive(Clone, Copy, PartialEq, Eq)]
enum S {
    Swing,
    Cut,
    Slam,
    Surf,
    Roar,
    Whale,
    Hurt,
    Bubble,
    Drum,
    Note,
    Bass,
}

const ALL: [S; 11] = [
    S::Swing,
    S::Cut,
    S::Slam,
    S::Surf,
    S::Roar,
    S::Whale,
    S::Hurt,
    S::Bubble,
    S::Drum,
    S::Note,
    S::Bass,
];

fn fall(t: f32, rate: f32) -> f32 {
    exp(-rate * t)
}

/// Noise, -1 to 1, by its sample's number.
fn noise(i: u32) -> f32 {
    2.0 * chance(i, 5, 77) - 1.0
}

/// How long each sound is, in seconds.
fn long(s: S) -> f32 {
    match s {
        S::Swing => 0.26,
        S::Cut => 0.3,
        S::Slam => 0.7,
        S::Surf => 1.1,
        S::Roar => 1.15,
        S::Whale => 1.5,
        S::Hurt => 0.3,
        S::Bubble => 0.6,
        S::Drum => 0.3,
        S::Note => 0.6,
        S::Bass => 0.45,
    }
}

/// A sound being made: its samples so far, 16 000 a second, and the state
/// of its filters and its oscillator.
struct Making {
    s: S,
    out: Vec<i16>,
    low: f32,
    low2: f32,
    phase: f32,
}

impl Making {
    fn new(s: S) -> Self {
        Making {
            s,
            out: Vec::with_capacity((long(s) * RATE) as usize),
            low: 0.0,
            low2: 0.0,
            phase: 0.0,
        }
    }

    /// Makes `count` samples more; true when the sound is whole.
    fn work(&mut self, count: u32) -> bool {
        let long = long(self.s);
        let n = (long * RATE) as u32;
        let from = self.out.len() as u32;
        let to = n.min(from + count);
        let (mut low, mut low2, mut phase) = (self.low, self.low2, self.phase);
        let s = self.s;
        for i in from..to {
            let t = i as f32 / RATE;
            let u = t / long;
            // In over 4 ms and out over the last tenth, so that nothing clicks.
            let edge = (t / 0.004).min(1.0) * ((1.0 - u) / 0.1).min(1.0);
            let mut turn = |hz: f32| {
                phase += hz / RATE;
                if phase > 1.0 {
                    phase -= 1.0;
                }
                phase
            };
            let v = match s {
                S::Swing => {
                    // Air over a blade: noise that opens and shuts.
                    let k = 0.08 + 0.5 * sin(0.5 * TAU * u);
                    low += k * (noise(i) - low);
                    low2 += 0.06 * (low - low2);
                    1.5 * (low - low2) * sin(0.5 * TAU * u)
                }
                S::Cut => {
                    low += 0.5 * (noise(i) - low);
                    let ring = sin(TAU * 1870.0 * t) + 0.6 * sin(TAU * 2630.0 * t);
                    0.9 * low * fall(t, 32.0) + 0.16 * ring * fall(t, 16.0)
                }
                S::Slam => {
                    let p = turn(38.0 + 70.0 * fall(t, 14.0));
                    low += 0.09 * (noise(i) - low);
                    1.05 * sin(TAU * p) * fall(t, 5.0) + 2.4 * low * fall(t, 8.0)
                }
                S::Surf => {
                    let k = sin(0.5 * TAU * u);
                    low += (0.05 + 0.22 * k) * (noise(i) - low);
                    1.3 * low * k
                }
                S::Roar => {
                    let p = turn(74.0 + 26.0 * sin(0.5 * TAU * u) + 5.0 * sin(TAU * 27.0 * t));
                    let saw = 2.0 * p - 1.0 + 0.5 * noise(i);
                    low += (0.08 + 0.12 * sin(0.5 * TAU * u)) * (saw - low);
                    1.15 * low * sin(0.5 * TAU * u)
                }
                S::Whale => {
                    // A call that climbs, hangs and sinks.
                    let hz = 210.0 + 230.0 * sin(0.5 * TAU * u) + 9.0 * sin(TAU * 5.5 * t);
                    let p = turn(hz);
                    let k = sin(0.5 * TAU * u);
                    (0.62 * sin(TAU * p) + 0.2 * sin(2.0 * TAU * p)) * k
                }
                S::Hurt => {
                    let p = turn(230.0 - 420.0 * t);
                    low += 0.2 * (noise(i) - low);
                    0.7 * sin(TAU * p) * fall(t, 11.0) + 0.7 * low * fall(t, 20.0)
                }
                S::Bubble => {
                    let step = floor(u * 4.0);
                    let hz = [523.0, 659.0, 784.0, 1047.0][(step as usize).min(3)];
                    0.5 * sin(TAU * hz * t) * fall(t - 0.25 * step * long, 9.0)
                }
                S::Drum => {
                    let p = turn(62.0 + 120.0 * fall(t, 28.0));
                    low += 0.3 * (noise(i) - low);
                    sin(TAU * p) * fall(t, 12.0) + 0.35 * low * fall(t, 45.0)
                }
                // A in the middle: a wooden bar's tone and its fourth partial.
                S::Note => {
                    0.62 * sin(TAU * 440.0 * t) * fall(t, 7.5)
                        + 0.22 * sin(TAU * 1760.0 * t) * fall(t, 20.0)
                }
                S::Bass => (0.7 * sin(TAU * 110.0 * t) + 0.2 * sin(TAU * 220.0 * t)) * fall(t, 5.5),
            };
            self.out
                .push((v * edge * 26_000.0).clamp(-32_000.0, 32_000.0) as i16);
        }
        (self.low, self.low2, self.phase) = (low, low2, phase);
        to == n
    }
}

/// Samples made in a frame: a few of its eight milliseconds.
const PACE: u32 = 3_000;

/// The melody: eighths over four bars, in half tones from A; 99 is a rest.
const TUNE: [i8; 32] = [
    0, 99, 3, 99, 7, 5, 3, 99, 0, 99, 3, 5, 99, 3, 0, 99, //
    -4, 99, 0, 99, 3, 0, -4, 99, -2, 99, 2, 5, 99, 7, 5, 2,
];
/// The bass under it, a note a bar.
const GROUND: [i8; 4] = [0, 0, -4, -2];

/// The sounds as the client has them, and where the music is.
pub(crate) struct Sounds {
    ids: Vec<Option<SoundId>>,
    making: Option<Making>,
    /// The last thing that happened that has been heard.
    heard: u32,
    /// The music's next eighth, and seconds until it.
    beat: u32,
    wait: f32,
}

/// `2^(n/12)`: `n` half tones up.
fn tones(n: i8) -> f32 {
    pow(2.0, f32::from(n) / 12.0)
}

impl Sounds {
    pub(crate) fn new() -> Self {
        Sounds {
            ids: Vec::new(),
            making: None,
            heard: 0,
            beat: 0,
            wait: 0.0,
        }
    }

    /// Makes a little more of the next sound; false when all are made. A
    /// client that will not have one plays the fight without it.
    pub(crate) fn make_next(&mut self) -> bool {
        let Some(&s) = ALL.get(self.ids.len()) else {
            return false;
        };
        let mut making = self.making.take().unwrap_or_else(|| Making::new(s));
        if making.work(PACE) {
            self.ids.push(snd::sample(&making.out, RATE as u32).ok());
        } else {
            self.making = Some(making);
        }
        true
    }

    /// Plays `s`, `loud` strong, `side` −1 (left) to 1, at `pitch`. What
    /// the client does not play is silent, and no fault.
    fn play(&self, s: S, loud: f32, side: f32, pitch: f32) {
        let at = ALL.iter().position(|&a| a == s);
        if let Some(Some(id)) = at.and_then(|i| self.ids.get(i)) {
            let side = side.clamp(-0.8, 0.8);
            let _ = snd::play(
                *id,
                loud * (1.0 - side.max(0.0)),
                loud * (1.0 + side.min(0.0)),
                pitch,
            );
        }
    }

    pub(crate) fn afresh(&mut self) {
        self.heard = 0;
    }

    /// What has happened since the last frame, heard from where the eye is.
    pub(crate) fn fight(&mut self, fight: &Fight) {
        let (s, c) = (sin(fight.eye), cos(fight.eye));
        for h in &fight.happened {
            if h.n <= self.heard {
                continue;
            }
            self.heard = h.n;
            let d = [h.at[0] - fight.hero.at[0], h.at[1] - fight.hero.at[1]];
            let side = (d[0] * c - d[1] * s) / 9.0;
            // Never twice the very same.
            let p = 0.94 + 0.12 * chance(h.n, 9, 9);
            match h.what {
                What::Swing => self.play(S::Swing, 0.5, side, p),
                What::Cut => self.play(S::Cut, 0.7, side, p),
                What::Slam => self.play(S::Slam, 0.95, side, p),
                What::Sweep => self.play(S::Swing, 0.9, side, 0.45 * p),
                What::Rush => {
                    self.play(S::Surf, 0.8, side, 1.2 * p);
                    self.play(S::Drum, 0.9, side, 0.6);
                }
                What::Wave => {
                    self.play(S::Slam, 1.0, side, 0.8);
                    self.play(S::Surf, 0.9, side, 0.9);
                }
                What::Roar => self.play(S::Roar, 1.0, side, 1.0),
                What::Hurt => self.play(S::Hurt, 0.8, side, p),
                What::Fell => {
                    self.play(S::Hurt, 0.9, side, 0.6);
                    self.play(S::Whale, 0.5, 0.0, 0.5);
                }
                What::Water => {
                    self.play(S::Slam, 0.9, side, 1.1);
                    self.play(S::Surf, 1.0, side, 1.0);
                }
                What::Call => self.play(S::Whale, 0.9, 0.0, 1.0),
                What::Bubble => self.play(S::Bubble, 0.7, side, 1.0),
                What::Roll => self.play(S::Swing, 0.35, side, 0.6 * p),
                What::Won => {
                    self.play(S::Roar, 0.9, side, 0.7);
                    self.play(S::Bubble, 0.8, 0.0, 0.5);
                }
            }
        }
    }

    /// The music for `dt` seconds more: with drums while they fight,
    /// quicker when the crab is angry, and only its tune else.
    pub(crate) fn music(&mut self, dt: f32, fights: bool, angry: bool) {
        self.wait -= dt;
        if self.wait > 0.0 {
            return;
        }
        let eighth = if !fights {
            0.42
        } else if angry {
            0.19
        } else {
            0.225
        };
        // A frame that came late is not caught up with.
        self.wait = (self.wait + eighth).max(0.5 * eighth);
        let i = self.beat;
        self.beat = (self.beat + 1) % (4 * TUNE.len() as u32);
        let at = (i as usize) % TUNE.len();
        let bar = at / 8;
        // The tune rests every other time round while they fight.
        let sings = !fights || (i / TUNE.len() as u32) % 2 == 1;
        if sings && TUNE[at] != 99 {
            let side = 0.3 * sin(1.7 * i as f32);
            self.play(
                S::Note,
                if fights { 0.2 } else { 0.26 },
                side,
                tones(TUNE[at]),
            );
        }
        if at.is_multiple_of(8) || (fights && matches!(at % 8, 3 | 6)) {
            self.play(S::Bass, 0.34, 0.0, tones(GROUND[bar]));
        }
        if fights {
            let hard = match at % 8 {
                0 => 0.42,
                3 | 6 => 0.3,
                4 if angry => 0.32,
                2 | 5 | 7 if angry => 0.16,
                _ => 0.0,
            };
            if hard > 0.0 {
                self.play(
                    S::Drum,
                    hard,
                    0.0,
                    if at.is_multiple_of(8) { 0.85 } else { 1.15 },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sound is heard, does not clip hard and ends in silence.
    #[test]
    fn every_sound_is_a_sound() {
        for s in ALL {
            let mut making = Making::new(s);
            while !making.work(777) {}
            let pcm = making.out;
            let most = pcm.iter().map(|v| i32::from(*v).abs()).max().unwrap_or(0);
            assert!(most > 5_000, "too quiet: {most}");
            let clipped = pcm.iter().filter(|v| v.unsigned_abs() >= 32_000).count();
            assert!(clipped * 50 < pcm.len(), "{clipped} of {}", pcm.len());
            assert!(pcm.last().is_some_and(|v| v.abs() < 600));
        }
    }
}
