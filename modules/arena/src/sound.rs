//! What the game sounds like: every sound is worked out here, by numbers,
//! when the page begins (SPEC appendix F). Nothing is recorded or fetched.
//!
//! A shot is a crack, a body and a thump with a tail; a step is a short
//! thud; the rest are clicks and tones. Each is one channel of 16 bits at
//! [`RATE`] samples a second, made the same on every machine: `f32`
//! arithmetic in a fixed order and `libm`.
//!
//! The page plays them where things happen ([`Ear`]): louder the nearer,
//! and more to the left or the right the further off to that side.

use alloc::vec::Vec;

/// Samples a second of every sound made here.
pub const RATE: u32 = 22_050;
const R: f32 = RATE as f32;
const TAU: f32 = core::f32::consts::TAU;

/// The sounds, by number.
pub mod cue {
    /// A shot of each weapon of the rules, by the weapon's number: the
    /// knife's is its swish.
    pub const SHOT: usize = 0;
    pub const STEP: usize = SHOT + arena_rules::weapons::WEAPONS.len();
    pub const STEP_B: usize = STEP + 1;
    pub const JUMP: usize = STEP + 2;
    pub const LAND: usize = STEP + 3;
    pub const RELOAD: usize = STEP + 4;
    /// The player's shot hit someone, and hit a head.
    pub const HIT: usize = STEP + 5;
    pub const HEAD: usize = STEP + 6;
    /// The player was hit.
    pub const HURT: usize = STEP + 7;
    /// An empty magazine; a weapon taken in hand.
    pub const CLICK: usize = STEP + 8;
    pub const BUY: usize = STEP + 9;
    /// A round begins; it was won; it was lost.
    pub const ROUND: usize = STEP + 10;
    pub const WON: usize = STEP + 11;
    pub const LOST: usize = STEP + 12;
    /// A shot ends in a wall.
    pub const IMPACT: usize = STEP + 13;
    /// Someone was put out.
    pub const OUT: usize = STEP + 14;
    /// A grenade is thrown; one bursts, one blinds, one begins to smoke.
    pub const THROW: usize = STEP + 15;
    pub const BOOM: usize = STEP + 16;
    pub const POP: usize = STEP + 17;
    pub const HISS: usize = STEP + 18;
    /// A zone is being taken: a tick for those who take it, and a call
    /// for those who are to stop them.
    pub const TICK: usize = STEP + 19;
    pub const ALARM: usize = STEP + 20;
    /// The ringing in the ears of one who was blinded.
    pub const RING: usize = STEP + 21;
    /// A weapon is taken up from the ground; one is dropped.
    pub const PICK: usize = STEP + 22;
    pub const DROP: usize = STEP + 23;
    pub const COUNT: usize = STEP + 24;
}

/// Chance, the same every time.
struct Noise(u32);

impl Noise {
    /// −1 to 1.
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x >> 8) as f32 / 8_388_608.0 - 1.0
    }
}

/// One turn of a tone, `p` from 0 to 1: a sine near enough for the ear,
/// from two parabolas, so that a long tone costs a page little.
fn wave(p: f32) -> f32 {
    let x = 2.0 * p - 1.0;
    let y = -4.0 * x * (1.0 - x.abs());
    0.225 * (y * y.abs() - y) + y
}

/// A sound being made: samples from −1 to 1 and beyond, brought into
/// range when it is done.
struct Take {
    s: Vec<f32>,
}

impl Take {
    fn new(seconds: f32) -> Take {
        Take {
            s: alloc::vec![0.0; (seconds * R) as usize],
        }
    }

    /// Noise from `from` seconds on, `level` loud at first and fading to
    /// a 1000th in `fade` seconds, with what is under `low` Hz and over
    /// `high` Hz taken out of it (one pole each way).
    fn noise(&mut self, seed: u32, from: f32, level: f32, fade: f32, low: f32, high: f32) {
        let mut n = Noise(seed | 1);
        let k = libm::powf(0.001, 1.0 / (fade * R));
        let a_high = 1.0 - libm::expf(-TAU * high / R);
        let a_low = 1.0 - libm::expf(-TAU * low / R);
        let (mut e, mut under_high, mut under_low) = (level, 0.0f32, 0.0f32);
        for v in self.s.iter_mut().skip((from * R) as usize) {
            let x = n.next();
            under_high += a_high * (x - under_high);
            under_low += a_low * (under_high - under_low);
            *v += (under_high - under_low) * e;
            e *= k;
            if e < 1e-4 {
                break;
            }
        }
    }

    /// A tone from `from` seconds on that goes from `f0` to `f1` Hz and
    /// fades to a 1000th in `fade` seconds.
    fn tone(&mut self, from: f32, level: f32, fade: f32, f0: f32, f1: f32) {
        let k = libm::powf(0.001, 1.0 / (fade * R));
        let n = (fade * R).max(1.0);
        let (mut e, mut phase) = (level, 0.0f32);
        for (i, v) in self.s.iter_mut().skip((from * R) as usize).enumerate() {
            let f = f0 + (f1 - f0) * (i as f32 / n).min(1.0);
            phase += f / R;
            if phase >= 1.0 {
                phase -= 1.0;
            }
            // A few ms to come in, so that it does not click.
            let rise = (i as f32 / (0.002 * R)).min(1.0);
            *v += wave(phase) * e * rise;
            e *= k;
            if e < 1e-4 {
                break;
            }
        }
    }

    /// A tone that stays at `hz` and fades to a 1000th in `fade` seconds,
    /// from the start: a sine made from its own two last values, which
    /// costs a fraction of what `tone` does a sample, for the sounds that
    /// are long.
    fn steady(&mut self, level: f32, fade: f32, hz: f32) {
        let k = libm::powf(0.001, 1.0 / (fade * R));
        let w = TAU * hz / R;
        let c = 2.0 * libm::cosf(w);
        let (mut y1, mut y2) = (0.0f32, -libm::sinf(w));
        let mut e = level;
        // A few ms to come in, so that it does not click.
        let rise = ((0.002 * R) as usize).min(self.s.len());
        let (first, rest) = self.s.split_at_mut(rise);
        for (i, v) in first.iter_mut().enumerate() {
            let y = c * y1 - y2;
            y2 = y1;
            y1 = y;
            *v += y * e * (i as f32 / rise as f32);
            e *= k;
        }
        for v in rest {
            let y = c * y1 - y2;
            y2 = y1;
            y1 = y;
            *v += y * e;
            e *= k;
        }
    }

    /// The sound as 16 bits: what is too loud is bent, not cut, and the
    /// last few ms fade out.
    fn done(mut self, loud: f32) -> Vec<i16> {
        let n = self.s.len();
        let tail = ((0.004 * R) as usize).min(n);
        for (i, v) in self.s[n - tail..].iter_mut().enumerate() {
            *v *= (tail - i) as f32 / tail as f32;
        }
        self.s
            .iter()
            .map(|v| {
                let x = *v * loud;
                (x / (1.0 + x.abs()) * 32_000.0) as i16
            })
            .collect()
    }
}

/// A shot: how long, how sharp its crack, how big its body and how deep
/// its thump, and how long it rings.
struct Shot {
    seconds: f32,
    crack: f32,
    body: f32,
    body_high: f32,
    thump: f32,
    thump_from: f32,
    ring: f32,
}

fn shot(seed: u32, p: &Shot) -> Vec<i16> {
    let mut t = Take::new(p.seconds);
    t.noise(seed, 0.0, p.crack, 0.012, 2_500.0, 9_000.0);
    t.noise(seed ^ 0x9E37, 0.0, p.body, 0.09, 180.0, p.body_high);
    t.tone(0.0, p.thump, 0.11, p.thump_from, p.thump_from * 0.35);
    t.noise(
        seed ^ 0x51ED,
        0.01,
        p.ring * 0.35,
        p.seconds * 0.9,
        120.0,
        1_400.0,
    );
    t.done(1.6)
}

/// Sound `k` of [`cue`].
pub fn make(k: usize) -> Vec<i16> {
    use cue::*;
    match k {
        // The knife: a swish.
        0 => {
            let mut t = Take::new(0.16);
            t.noise(7, 0.0, 0.5, 0.14, 900.0, 3_800.0);
            t.tone(0.0, 0.06, 0.1, 700.0, 300.0);
            t.done(1.0)
        }
        1 => shot(
            11,
            &Shot {
                seconds: 0.32,
                crack: 1.0,
                body: 0.9,
                body_high: 3_200.0,
                thump: 0.7,
                thump_from: 230.0,
                ring: 0.5,
            },
        ),
        2 => shot(
            12,
            &Shot {
                seconds: 0.42,
                crack: 1.1,
                body: 1.2,
                body_high: 2_400.0,
                thump: 1.1,
                thump_from: 170.0,
                ring: 0.7,
            },
        ),
        3 => shot(
            13,
            &Shot {
                seconds: 0.22,
                crack: 0.9,
                body: 0.8,
                body_high: 3_800.0,
                thump: 0.5,
                thump_from: 260.0,
                ring: 0.35,
            },
        ),
        4 => shot(
            14,
            &Shot {
                seconds: 0.6,
                crack: 0.9,
                body: 1.7,
                body_high: 1_900.0,
                thump: 1.4,
                thump_from: 140.0,
                ring: 1.0,
            },
        ),
        5 => shot(
            15,
            &Shot {
                seconds: 0.38,
                crack: 1.3,
                body: 1.1,
                body_high: 2_800.0,
                thump: 0.9,
                thump_from: 190.0,
                ring: 0.6,
            },
        ),
        6 => shot(
            16,
            &Shot {
                seconds: 0.8,
                crack: 1.6,
                body: 1.5,
                body_high: 2_200.0,
                thump: 1.5,
                thump_from: 120.0,
                ring: 1.3,
            },
        ),
        // The revolver: a heavy pistol's, deeper and longer.
        7 => shot(
            17,
            &Shot {
                seconds: 0.5,
                crack: 1.2,
                body: 1.3,
                body_high: 2_100.0,
                thump: 1.3,
                thump_from: 150.0,
                ring: 0.9,
            },
        ),
        // The automatic rifle: the carbine's, a little sharper and
        // shorter.
        8 => shot(
            18,
            &Shot {
                seconds: 0.32,
                crack: 1.2,
                body: 0.95,
                body_high: 3_300.0,
                thump: 0.75,
                thump_from: 210.0,
                ring: 0.5,
            },
        ),
        // The light machine gun: a full body and a deep thump.
        9 => shot(
            19,
            &Shot {
                seconds: 0.36,
                crack: 1.1,
                body: 1.3,
                body_high: 2_500.0,
                thump: 1.2,
                thump_from: 160.0,
                ring: 0.55,
            },
        ),
        // The hunting rifle: a sharp crack that rings.
        10 => shot(
            20,
            &Shot {
                seconds: 0.7,
                crack: 1.5,
                body: 1.2,
                body_high: 2_700.0,
                thump: 1.1,
                thump_from: 150.0,
                ring: 1.2,
            },
        ),
        STEP | STEP_B => {
            let mut t = Take::new(0.09);
            let (seed, high) = if k == STEP { (21, 700.0) } else { (22, 520.0) };
            t.noise(seed, 0.0, 0.9, 0.05, 60.0, high);
            t.noise(seed ^ 77, 0.004, 0.12, 0.03, 1_500.0, 4_000.0);
            t.done(1.2)
        }
        JUMP => {
            let mut t = Take::new(0.12);
            t.noise(31, 0.0, 0.35, 0.1, 500.0, 2_000.0);
            t.done(1.6)
        }
        LAND => {
            let mut t = Take::new(0.16);
            t.tone(0.0, 0.9, 0.12, 95.0, 48.0);
            t.noise(41, 0.0, 0.7, 0.07, 80.0, 900.0);
            t.done(1.2)
        }
        RELOAD => {
            // The magazine out, a new one in, the bolt.
            let mut t = Take::new(0.75);
            for (at, level, pitch) in [
                (0.0, 0.5, 1_900.0),
                (0.36, 0.7, 1_300.0),
                (0.62, 0.9, 2_400.0),
            ] {
                t.noise(51 + (at * 100.0) as u32, at, level, 0.03, 900.0, 6_000.0);
                t.tone(at, level * 0.4, 0.035, pitch, pitch * 0.7);
            }
            t.done(1.0)
        }
        HIT => {
            let mut t = Take::new(0.06);
            t.tone(0.0, 0.7, 0.05, 1_250.0, 900.0);
            t.noise(61, 0.0, 0.3, 0.01, 2_000.0, 8_000.0);
            t.done(1.0)
        }
        HEAD => {
            let mut t = Take::new(0.3);
            t.tone(0.0, 0.6, 0.26, 2_100.0, 2_080.0);
            t.tone(0.0, 0.35, 0.2, 3_170.0, 3_150.0);
            t.noise(62, 0.0, 0.5, 0.012, 2_500.0, 9_000.0);
            t.done(1.0)
        }
        HURT => {
            let mut t = Take::new(0.16);
            t.tone(0.0, 1.0, 0.12, 150.0, 70.0);
            t.noise(63, 0.0, 0.6, 0.05, 200.0, 1_800.0);
            t.done(1.3)
        }
        CLICK => {
            let mut t = Take::new(0.05);
            t.noise(64, 0.0, 0.5, 0.02, 1_200.0, 7_000.0);
            t.tone(0.0, 0.2, 0.03, 1_700.0, 1_200.0);
            t.done(1.0)
        }
        BUY => {
            let mut t = Take::new(0.3);
            t.tone(0.0, 0.4, 0.12, 1_320.0, 1_320.0);
            t.tone(0.09, 0.45, 0.2, 1_980.0, 1_980.0);
            t.noise(65, 0.0, 0.2, 0.02, 3_000.0, 9_000.0);
            t.done(1.0)
        }
        ROUND => {
            let mut t = Take::new(0.3);
            t.tone(0.0, 0.5, 0.28, 880.0, 880.0);
            t.tone(0.0, 0.2, 0.2, 1_760.0, 1_760.0);
            t.done(1.0)
        }
        WON | LOST => {
            // Three tones, up for a round won and down for one lost.
            let mut t = Take::new(0.72);
            let notes = if k == WON {
                [523.25, 659.25, 783.99]
            } else {
                [440.0, 349.23, 261.63]
            };
            // (A long sound is a frame's work for the page: one tone a
            // note, and no longer than they ring.)
            for (i, f) in notes.into_iter().enumerate() {
                t.tone(i as f32 * 0.16, 0.5, 0.3, f, f);
            }
            t.done(1.0)
        }
        IMPACT => {
            let mut t = Take::new(0.2);
            t.noise(66, 0.0, 0.9, 0.025, 700.0, 6_000.0);
            t.tone(0.005, 0.12, 0.18, 2_600.0, 1_300.0);
            t.done(1.0)
        }
        OUT => {
            // Put out: a low fall.
            let mut t = Take::new(0.3);
            t.tone(0.0, 0.7, 0.25, 220.0, 70.0);
            t.noise(67, 0.0, 0.4, 0.1, 100.0, 1_200.0);
            t.done(1.1)
        }
        THROW => {
            // The pin and the swing of an arm.
            let mut t = Take::new(0.22);
            t.noise(68, 0.0, 0.5, 0.012, 2_500.0, 9_000.0);
            t.noise(69, 0.03, 0.35, 0.16, 300.0, 1_800.0);
            t.done(1.0)
        }
        BOOM => {
            // A crack, a body that falls an octave, and a low tail. (A
            // sound is made within a frame, with the frame's drawing, so
            // none is long: a tone costs some hundred fuel a sample, and
            // no new sound costs more than the old ones did.)
            let mut t = Take::new(0.7);
            t.noise(70, 0.0, 1.2, 0.03, 900.0, 9_000.0);
            t.noise(71, 0.0, 1.1, 0.35, 60.0, 900.0);
            t.tone(0.0, 0.9, 0.3, 110.0, 38.0);
            t.noise(72, 0.05, 0.3, 0.5, 40.0, 300.0);
            t.done(1.5)
        }
        POP => {
            // A sharp bang with a bright ring.
            let mut t = Take::new(0.45);
            t.noise(73, 0.0, 1.2, 0.02, 1_500.0, 10_000.0);
            t.tone(0.0, 0.5, 0.1, 900.0, 300.0);
            t.tone(0.01, 0.25, 0.4, 3_900.0, 3_700.0);
            t.done(1.4)
        }
        HISS => {
            // A pop and gas that pours out.
            let mut t = Take::new(1.0);
            t.noise(74, 0.0, 0.7, 0.03, 600.0, 5_000.0);
            t.noise(75, 0.03, 0.4, 0.9, 2_000.0, 8_000.0);
            t.done(1.0)
        }
        TICK => {
            let mut t = Take::new(0.09);
            t.tone(0.0, 0.5, 0.07, 1_480.0, 1_480.0);
            t.done(1.0)
        }
        ALARM => {
            // Two falling calls.
            let mut t = Take::new(0.5);
            t.tone(0.0, 0.5, 0.2, 740.0, 560.0);
            t.tone(0.22, 0.5, 0.25, 740.0, 560.0);
            t.done(1.0)
        }
        PICK => {
            // A weapon taken up: a rattle and a click into place.
            let mut t = Take::new(0.32);
            t.noise(81, 0.0, 0.45, 0.08, 700.0, 4_500.0);
            t.noise(82, 0.2, 0.6, 0.03, 1_500.0, 7_000.0);
            t.tone(0.2, 0.3, 0.04, 1_500.0, 1_100.0);
            t.done(1.0)
        }
        DROP => {
            // A weapon on the ground: a dull clatter.
            let mut t = Take::new(0.22);
            t.noise(83, 0.0, 0.7, 0.06, 150.0, 1_800.0);
            t.noise(84, 0.07, 0.4, 0.05, 400.0, 3_000.0);
            t.done(1.2)
        }
        _ => {
            // Ringing: a high tone that dies slowly.
            let mut t = Take::new(1.0);
            t.steady(0.45, 0.9, 4_200.0);
            t.steady(0.15, 0.6, 6_300.0);
            t.done(1.0)
        }
    }
}

/// How loud a sound is at its source, in thousandths, and how far it
/// reaches, in metres: that far off it is a quarter as loud.
pub fn reach(k: usize) -> (f32, f32) {
    use cue::*;
    match k {
        0 => (500.0, 4.0),
        1..STEP => (1_000.0, 20.0),
        PICK => (500.0, 5.0),
        DROP => (500.0, 6.0),
        STEP | STEP_B => (420.0, 5.0),
        JUMP => (300.0, 5.0),
        LAND => (600.0, 6.0),
        RELOAD => (500.0, 5.0),
        IMPACT => (600.0, 7.0),
        OUT => (700.0, 10.0),
        THROW => (450.0, 5.0),
        BOOM => (1_000.0, 30.0),
        POP => (1_000.0, 22.0),
        HISS => (600.0, 10.0),
        _ => (700.0, 1.0),
    }
}

/// Where the player hears from: the eye, and which way it faces.
#[derive(Clone, Copy, Debug)]
pub struct Ear {
    pub at: [f32; 3],
    /// Radians, turned right from +z.
    pub yaw: f32,
}

impl Ear {
    /// How sound `k` from `from` is heard: the strength left and right,
    /// in thousandths, or `None` when it is too faint to play. A sound
    /// without a place (`None`) is heard as it is, in the middle.
    pub fn hear(&self, k: usize, from: Option<[f32; 3]>, gain: f32) -> Option<(i32, i32)> {
        let (loud, reach) = reach(k);
        let Some(p) = from else {
            let g = (loud * gain).clamp(0.0, 1_000.0) as i32;
            return Some((g, g));
        };
        let d = [p[0] - self.at[0], p[1] - self.at[1], p[2] - self.at[2]];
        let far = libm::sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
        let near = reach / (reach + far);
        let g = loud * gain * near * near;
        if g < 25.0 {
            return None;
        }
        // To the right of the way the ear faces: 1, to the left: −1.
        let flat = libm::sqrtf(d[0] * d[0] + d[2] * d[2]);
        let side = if flat < 0.3 {
            0.0
        } else {
            (d[0] * libm::cosf(self.yaw) - d[2] * libm::sinf(self.yaw)) / flat
        };
        let left = g * (1.0 - 0.75 * side.max(0.0));
        let right = g * (1.0 + 0.75 * side.min(0.0));
        Some((
            left.clamp(0.0, 1_000.0) as i32,
            right.clamp(0.0, 1_000.0) as i32,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every sound is made, has a length worth hearing, begins and ends
    /// near silence so that it does not click, uses the range it has
    /// without sticking to its limits, and is the same every time.
    #[test]
    fn every_sound_is_made_and_fits() {
        for k in 0..cue::COUNT {
            let s = make(k);
            assert!(
                (RATE as usize / 25..=RATE as usize).contains(&s.len()),
                "sound {k}: {} samples",
                s.len()
            );
            let peak = s.iter().map(|v| i32::from(*v).abs()).max().unwrap();
            assert!((6_000..=32_000).contains(&peak), "sound {k}: peak {peak}");
            let last = i32::from(*s.last().unwrap()).abs();
            assert!(last < 600, "sound {k}: ends at {last}");
            // It is sound, not a held level: it crosses zero often.
            let crossings = s.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count();
            assert!(crossings > 20, "sound {k}: {crossings} crossings");
            assert_eq!(s, make(k), "sound {k} is the same every time");
        }
        // The shots are not each other: a heavier weapon rings longer.
        assert!(make(6).len() > make(5).len() && make(5).len() > make(3).len());
    }

    /// A sound is louder the nearer it is, to the side it is on, and not
    /// played at all from far away; one without a place is in the middle.
    #[test]
    fn a_sound_is_heard_from_where_it_is() {
        let ear = Ear {
            at: [0.0, 1.6, 0.0],
            yaw: 0.0,
        };
        let near = ear.hear(1, Some([0.0, 1.6, 3.0]), 1.0).unwrap();
        let far = ear.hear(1, Some([0.0, 1.6, 30.0]), 1.0).unwrap();
        assert_eq!(near.0, near.1, "straight ahead");
        assert!(near.0 > 2 * far.0 && far.0 > 100, "{near:?} {far:?}");
        // +x is to the right of an ear that faces +z.
        let right = ear.hear(1, Some([5.0, 1.6, 0.0]), 1.0).unwrap();
        assert!(right.1 > 3 * right.0, "{right:?}");
        let left = ear.hear(1, Some([-5.0, 1.6, 0.0]), 1.0).unwrap();
        assert_eq!((left.0, left.1), (right.1, right.0));
        // Turned a quarter to the right, what was to the right is ahead.
        let turned = Ear {
            yaw: TAU / 4.0,
            ..ear
        };
        let ahead = turned.hear(1, Some([5.0, 1.6, 0.0]), 1.0).unwrap();
        assert!((ahead.0 - ahead.1).abs() <= 1, "{ahead:?}");
        // A step is not heard across the ground; a shot is.
        assert!(ear.hear(cue::STEP, Some([0.0, 0.0, 60.0]), 1.0).is_none());
        assert!(ear.hear(4, Some([0.0, 0.0, 60.0]), 1.0).is_some());
        assert_eq!(ear.hear(cue::HIT, None, 1.0), Some((700, 700)));
        // Never over full strength.
        let most = ear.hear(6, Some([0.0, 1.6, 0.0]), 3.0).unwrap();
        assert_eq!(most, (1_000, 1_000));
    }
}
