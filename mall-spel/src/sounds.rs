//! What is heard. The page has no recordings: each sound is worked out from a
//! few numbers, a bit in each frame while the hill is built. Put your own in
//! instead with `Clip::open(ResourceId(n))`, one `.qoa` file each or many in
//! one (`Voice::part`).

use alloc::vec::Vec;
use rules::{Happened, What};
use vy_sdk::math::{exp, sin};
use vy_sdk::once::Takes;
use vy_sdk::sound::{Bus, Clip, Desk, DuckTimes, Listener, Voice};
use vy_sdk::space::{chance, TAU, V3};

use crate::world::on;

/// The buses, each with a strength of its own in the pause.
pub(crate) const WORLD: Bus = Bus(0);
pub(crate) const MUSIC: Bus = Bus(1);
/// What the player is to hear over all else: a warning.
const TELLS: Bus = Bus(2);

const RATE: u32 = 24_000;
/// So many samples are made in a frame.
const A_FRAME: u32 = 4_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum S {
    Step,
    Swing,
    Cut,
    Hurt,
    Warn,
    Thud,
    Fire,
    Chord,
    Wind,
    Rings,
}

const ALL: [S; 10] = [
    S::Step,
    S::Swing,
    S::Cut,
    S::Hurt,
    S::Warn,
    S::Thud,
    S::Fire,
    S::Chord,
    S::Wind,
    S::Rings,
];

/// How long each is, in seconds.
fn long(s: S) -> f32 {
    match s {
        S::Step => 0.11,
        S::Swing => 0.24,
        S::Cut => 0.28,
        S::Hurt => 0.3,
        S::Warn => 0.5,
        S::Thud => 0.45,
        S::Fire => 1.6,
        S::Chord => 3.2,
        S::Wind => 4.0,
        S::Rings => 0.9,
    }
}

pub(crate) struct Sounds {
    pub(crate) desk: Desk,
    clips: Vec<Clip>,
    making: Vec<i16>,
    low: f32,
    takes: Takes,
}

impl Sounds {
    pub(crate) fn new() -> Self {
        let mut desk = Desk::new();
        // Everything steps back a little for a warning.
        desk.duck_over(TELLS, WORLD, 0.6, DuckTimes::QUICK);
        desk.duck_over(TELLS, MUSIC, 0.5, DuckTimes::QUICK);
        desk.set_bus(WORLD, 0.8);
        desk.set_bus(MUSIC, 0.5);
        Sounds {
            desk,
            clips: Vec::new(),
            making: Vec::new(),
            low: 0.0,
            takes: Takes::default(),
        }
    }

    /// The next bit of what is not made yet; true when there is no more.
    pub(crate) fn makes(&mut self) -> bool {
        let Some(&s) = ALL.get(self.clips.len()) else {
            return true;
        };
        let all = (long(s) * RATE as f32) as u32;
        let from = self.making.len() as u32;
        for i in from..all.min(from + A_FRAME) {
            let v = self.sample(s, i, all);
            self.making.push((v.clamp(-1.0, 1.0) * 26_000.0) as i16);
        }
        if self.making.len() as u32 == all {
            // One it could not have is silent.
            let clip = Clip::sample(&self.making, RATE).unwrap_or_default();
            self.clips.push(clip);
            self.making.clear();
            self.low = 0.0;
        }
        false
    }

    fn sample(&mut self, s: S, i: u32, all: u32) -> f32 {
        let (t, u) = (i as f32 / RATE as f32, i as f32 / all as f32);
        let noise = 2.0 * chance(i, 5, 77) - 1.0;
        let mut soft = |k: f32| {
            self.low += k * (noise - self.low);
            self.low
        };
        let tone = |hz: f32| sin(TAU * hz * t);
        // In over 3 ms and out over the last tenth: nothing clicks.
        let edge = (t / 0.003).min(1.0) * ((1.0 - u) / 0.1).min(1.0);
        edge * match s {
            S::Step => 1.6 * soft(0.22) * exp(-34.0 * t) + 0.5 * tone(74.0) * exp(-40.0 * t),
            S::Swing => 1.7 * soft(0.05 + 0.3 * sin(0.5 * TAU * u)) * sin(0.5 * TAU * u),
            S::Cut => {
                let ring = tone(1_870.0) + 0.7 * tone(2_610.0) + 0.5 * tone(3_490.0);
                0.8 * soft(0.7) * exp(-26.0 * t) + 0.16 * ring * exp(-15.0 * t)
            }
            // Steel on steel, and it sings on.
            S::Rings => {
                let ring = tone(1_430.0) + 0.8 * tone(2_235.0) + 0.6 * tone(3_810.0);
                0.9 * soft(0.8) * exp(-40.0 * t) + 0.22 * ring * exp(-6.0 * t)
            }
            S::Hurt => {
                1.3 * soft(0.12) * exp(-14.0 * t) + 0.7 * tone(96.0 - 90.0 * t) * exp(-9.0 * t)
            }
            S::Warn => {
                let hz = 170.0 + 120.0 * u;
                0.32 * (tone(hz) + 0.5 * tone(2.01 * hz) + 0.3 * tone(3.0 * hz))
                    * sin(0.5 * TAU * u)
            }
            S::Thud => 0.9 * tone(58.0) * exp(-8.0 * t) + 1.1 * soft(0.06) * exp(-10.0 * t),
            // It goes round: as strong at its end as at its beginning.
            S::Fire | S::Wind => {
                let k = if s == S::Fire { 0.18 } else { 0.012 };
                let round = (u / 0.12).min(1.0) * ((1.0 - u) / 0.12).min(1.0);
                let crackle = if s == S::Fire && chance(i / 40, 9, 3) > 0.975 {
                    0.5 * noise
                } else {
                    0.0
                };
                let much = if s == S::Fire { 0.5 } else { 2.6 };
                (much * soft(k) + crackle) * (0.55 + 0.45 * round)
            }
            S::Chord => {
                // Five notes, one after the other, that ring out together.
                const HZ: [f32; 5] = [261.6, 329.6, 392.0, 523.3, 659.3];
                const AFTER: f32 = 0.11;
                let rings = exp(-1.5 * t);
                let notes = HZ.iter().enumerate().map(|(n, hz)| {
                    let at = t - AFTER * n as f32;
                    if at > 0.0 {
                        sin(TAU * hz * at) * (at / 0.02).min(1.0)
                    } else {
                        0.0
                    }
                });
                0.24 * rings * notes.sum::<f32>()
            }
        }
    }

    fn voice(&self, s: S) -> Voice {
        let k = ALL.iter().position(|a| *a == s).unwrap_or(0);
        Voice::new(self.clips.get(k).copied().unwrap_or_default())
    }

    /// Something that happened, by the room's own word: once each.
    pub(crate) fn hears(&mut self, h: &Happened) {
        let (s, loud) = match h.what {
            What::Leaps => (S::Step, 0.6),
            What::Lands => (S::Thud, 0.35),
            What::Swings => (S::Swing, 0.7),
            What::Bites => (S::Cut, 0.9),
            What::Rolls => (S::Swing, 0.4),
            What::Warns => (S::Warn, 0.8),
            What::Strikes => (S::Swing, 0.9),
            What::Hurt => (S::Hurt, 1.0),
            What::Parries => (S::Rings, 1.0),
            What::Bears => (S::Rings, 0.55),
            What::Glints => (S::Swing, 1.0),
            What::Slams => (S::Thud, 1.0),
            What::Reels => (S::Thud, 0.8),
            What::Falls | What::Beaten => (S::Thud, 1.0),
            What::Lit => (S::Chord, 1.0),
            What::Rises | What::Again => return,
        };
        let pitch = self.takes.next(s as u32, 1).1;
        let bus = if h.what == What::Warns { TELLS } else { WORLD };
        let voice = self
            .voice(s)
            .strength(loud)
            .pitch(pitch)
            .echo(0.15)
            .bus(bus);
        self.desk.shot(voice.at(on(h.at, 1.0)).reach(3.0, 45.0));
    }

    /// A foot that came down.
    pub(crate) fn step(&mut self, at: V3, loud: f32) {
        let pitch = self.takes.next(100, 1).1;
        let voice = self.voice(S::Step).strength(loud).pitch(pitch);
        self.desk.shot(voice.at(at).reach(2.0, 25.0));
    }

    /// A frame of it: `ears` where the eye is and the way it looks.
    pub(crate) fn frame(&mut self, ears: (V3, V3), fire: f32) {
        self.desk.listener = Listener {
            at: ears.0,
            forward: ears.1,
            up: [0.0, 1.0, 0.0],
        };
        if self.clips.len() < ALL.len() {
            return;
        }
        // What lasts is held in every frame, and goes on by itself.
        self.desk
            .hold(1, self.voice(S::Wind).looped().strength(0.35).bus(MUSIC));
        if fire > 0.0 {
            let at = on([0.0; 2], 1.5);
            let voice = self.voice(S::Fire).looped().strength(fire).echo(0.1);
            self.desk.hold(2, voice.at(at).reach(2.5, 30.0));
        }
    }

    /// Hands the client the frame's sounds.
    pub(crate) fn send(&mut self) {
        // `Gesture` until something has been pressed: it begins then.
        let _ = self.desk.send();
    }
}
