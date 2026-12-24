//! What the fight sounds like: which of [`crate::synth`]'s sounds goes with
//! what happened.

use vy_sdk::math::{cos, sin};
use vy_sdk::space::chance;

use crate::sim::{Fight, What};
use crate::synth::{Sounds, S};

/// Plays what has happened since number `heard`, from where the eye is;
/// the number of the last of it.
pub(crate) fn hear(sounds: &Sounds, fight: &Fight, mut heard: u32) -> u32 {
    let (s, c) = (sin(fight.eye), cos(fight.eye));
    for h in &fight.happened {
        if h.n <= heard {
            continue;
        }
        heard = h.n;
        let d = [h.at[0] - fight.hero.at[0], h.at[1] - fight.hero.at[1]];
        let side = (d[0] * c - d[1] * s) / 9.0;
        // Never twice the very same.
        let p = 0.94 + 0.12 * chance(h.n, 9, 9);
        match h.what {
            What::Swing => sounds.play(S::Swing, 0.5, side, p),
            What::Cut => sounds.play(S::Cut, 0.7, side, p),
            What::Slam => sounds.play(S::Slam, 0.95, side, p),
            What::Sweep => sounds.play(S::Swing, 0.9, side, 0.45 * p),
            What::Rush => {
                sounds.play(S::Surf, 0.8, side, 1.2 * p);
                sounds.play(S::Drum, 0.9, side, 0.6);
            }
            What::Wave => {
                sounds.play(S::Slam, 1.0, side, 0.8);
                sounds.play(S::Surf, 0.9, side, 0.9);
            }
            What::Roar => sounds.play(S::Roar, 1.0, side, 1.0),
            What::Hurt => sounds.play(S::Hurt, 0.8, side, p),
            What::Fell => {
                sounds.play(S::Hurt, 0.9, side, 0.6);
                sounds.play(S::Whale, 0.5, 0.0, 0.5);
            }
            What::Water => {
                sounds.play(S::Slam, 0.9, side, 1.1);
                sounds.play(S::Surf, 1.0, side, 1.0);
            }
            What::Call => sounds.play(S::Whale, 0.9, 0.0, 1.0),
            What::Bubble => sounds.play(S::Bubble, 0.7, side, 1.0),
            What::Roll => sounds.play(S::Swing, 0.35, side, 0.6 * p),
            What::Won => {
                sounds.play(S::Roar, 0.9, side, 0.7);
                sounds.play(S::Bubble, 0.8, 0.0, 0.5);
            }
        }
    }
    heard
}
