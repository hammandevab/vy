//! The sound list of a page (SPEC appendix M) as it is heard: its voices,
//! what they are at and how they sound. The mixer has one [`Stage`] for
//! each tab with a list, and takes its frames as it takes its own plays'.
//!
//! Time goes in blocks of [`BLOCK`] frames whatever is asked for at a
//! time, so that the same lists at the same blocks are the same bits.
//! Where a voice is in its sound is whole numbers and never depends on
//! whether it is heard: voices that begin together stay together. What is
//! heard is `f32`, with nothing but `+`, `-`, `*`, `/` and square roots.

use crate::ceiling::Yield;
use crate::ear::{self, Ears, HARMONICS, LATEST};
use crate::echo::Echo;
use crate::qoa::{ahead, Band, Sound};
use crate::RATE;
use std::collections::HashMap;
use vy_abi::scene::{Head, Scene, Voice as Wish, MAX_HEARD};

/// Frames of a block: 5 ms.
pub const BLOCK: usize = 240;
pub type Block = [f32; BLOCK];

/// How much of the way to its new value a value goes in a block: most of
/// it in 12 ms, and 99 parts of 100 in 50.
const GLIDE: f32 = 0.35;
/// Frames over which a voice comes in or goes out where its sound is cut.
const JOIN: f32 = 240.0;
/// Frames over which a voice the page takes away goes out: 20 ms.
const LEAVE: f32 = 960.0;
/// The most voices on their way out that are no longer in the list.
const MOST_LEAVING: usize = MAX_HEARD;
/// The most far places in files a block looks up, where a voice is or
/// where its loop begins: each goes through up to 256 slices to get there.
/// The other voices wait a block.
const MOST_SOUGHT: usize = 8;
/// The most a stage gives the mixer: far over what the limiter turns down.
const LOUDEST: f32 = 400_000.0;
/// How far to a side speakers have a voice go: the other one has it too,
/// 12 dB weaker. All of it in one ear is no place, and hurts in the
/// headphones of someone who has not said so.
const ASIDE: f32 = 0.88;
/// The most frames a stage lets go by at once: a year.
const LONGEST: u64 = 366 * 86_400 * RATE as u64;

/// How the user listens (SPEC-11.3.15).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Listening {
    /// A place is a difference between left and right.
    #[default]
    Speakers,
    /// A place is what a head does to it.
    Headphones,
    /// Both sides are the same: for one ear, or one speaker.
    Mono,
}

impl Listening {
    /// The word a client keeps the user's choice as.
    pub fn name(self) -> &'static str {
        match self {
            Listening::Speakers => "speakers",
            Listening::Headphones => "headphones",
            Listening::Mono => "mono",
        }
    }

    /// The one after it, around: what a key press chooses.
    pub fn next(self) -> Listening {
        match self {
            Listening::Speakers => Listening::Headphones,
            Listening::Headphones => Listening::Mono,
            Listening::Mono => Listening::Speakers,
        }
    }

    /// The one [`Listening::name`] says.
    pub fn named(name: &str) -> Option<Listening> {
        [Listening::Speakers, Listening::Headphones, Listening::Mono]
            .into_iter()
            .find(|l| l.name() == name)
    }
}

/// Where a voice is in its life, whether or not it is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Life {
    /// It waits for another.
    Waiting,
    /// It plays, from this frame of the block that is being made.
    Playing(usize),
    /// It has ended.
    Over,
}

/// How a voice sounds: what it glides between.
#[derive(Clone, Copy, Default)]
struct Tone {
    /// Through the filters of the ears.
    ears: [f32; HARMONICS],
    /// How far to the left it is in the ears.
    left: f32,
    /// Straight to the left and the right.
    sides: [f32; 2],
    echo: f32,
    /// How open it is: 1 lets everything through.
    open: f32,
}

impl Tone {
    fn is_silent(&self) -> bool {
        self.ears[0] == 0.0 && self.sides == [0.0; 2] && self.echo == 0.0
    }

    fn glide(&mut self, to: &Tone) {
        let go = |now: &mut f32, to: f32| {
            let way = to - *now;
            // All the way in the end, so that what is silent is.
            if way.abs() < 0.000_05 {
                *now = to;
            } else {
                *now += way * GLIDE;
            }
        };
        for (now, to) in self.ears.iter_mut().zip(to.ears) {
            go(now, to);
        }
        for (now, to) in self.sides.iter_mut().zip(to.sides) {
            go(now, to);
        }
        go(&mut self.left, to.left);
        go(&mut self.echo, to.echo);
        go(&mut self.open, to.open);
    }
}

/// How loud a voice is over a cut: 0 to 1, and how much it changes each
/// frame.
#[derive(Clone, Copy)]
struct Envelope {
    at: f32,
    change: f32,
}

impl Envelope {
    fn is_still(self) -> bool {
        self.change == 0.0
    }

    fn is_out(self) -> bool {
        self.at <= 0.0 && self.change <= 0.0
    }

    fn next(&mut self) -> f32 {
        let now = self.at;
        self.at += self.change;
        if self.at >= 1.0 {
            *self = Envelope {
                at: 1.0,
                change: 0.0,
            };
        } else if self.at <= 0.0 {
            *self = Envelope {
                at: 0.0,
                change: 0.0,
            };
        }
        now
    }
}

/// What a voice needs only while it is heard.
struct Heard {
    band: [Vec<f32>; 2],
    source: Band,
    /// None until its first block.
    tone: Option<Tone>,
    envelope: Envelope,
    /// It has gone out, and so has what the ears had left of it.
    done: bool,
    /// The two steps of the filter that muffles, for each channel.
    dull: [[f32; 2]; 2],
    /// How much it gives way to the others.
    gives: Yield,
}

struct Voice {
    wish: Wish,
    sound: Sound,
    life: Life,
    /// Where it is in its sound, in samples times 2^32, and how far it
    /// goes for each frame.
    pos: u64,
    step: u64,
    /// Where in the list the voice it waits for is.
    after: Option<usize>,
    /// Waiting, it will begin: it is not in a ring, nor after a place that
    /// is never reached.
    comes: bool,
    /// How it is to sound, and how strong that is.
    to: Tone,
    level: f32,
    heard: Option<Box<Heard>>,
}

/// How far a sound of `rate` goes for each frame at `pitch`.
fn step(rate: u32, pitch: u16) -> u64 {
    ((u64::from(rate) * u64::from(pitch)) << 32) / (u64::from(RATE) * 1000)
}

impl Voice {
    fn new(wish: Wish, sound: Sound) -> Voice {
        Voice {
            step: step(sound.rate, wish.pitch),
            pos: u64::from(wish.from) << 32,
            wish,
            sound,
            life: Life::Waiting,
            after: None,
            comes: false,
            to: Tone::default(),
            level: 0.0,
            heard: None,
        }
    }

    /// The place after the last sample of the loop, when the voice is on
    /// its way to it.
    fn turns(&self) -> Option<u64> {
        let to = u64::from(self.wish.loop_to) << 32;
        (self.pos < to).then_some(to)
    }

    /// The loop it goes round in, 0 for none: past its end it is out of
    /// it.
    fn turn(&self) -> (u32, u32) {
        self.turns()
            .map_or((0, 0), |_| (self.wish.loop_from, self.wish.loop_to))
    }

    /// How far it is to sample `to` as the voice goes, its loop counted
    /// (SPEC-M.3.5); none when it never comes there.
    fn way_to(&self, to: u32) -> Option<u64> {
        let to = u64::from(to) << 32;
        let turn = self.turns();
        if to >= self.pos && turn.is_none_or(|end| to <= end) {
            return Some(to - self.pos);
        }
        let (end, from) = (turn?, u64::from(self.wish.loop_from) << 32);
        (to >= from && to <= end).then(|| end - self.pos + (to - from))
    }

    /// How far it is to where it ends (SPEC-M.3.4); none when it goes
    /// round for good.
    fn way_to_end(&self) -> Option<u64> {
        let until = self.wish.until;
        if until != 0 {
            if let Some(way) = self.way_to(until) {
                return Some(way);
            }
        }
        if self.turns().is_some() {
            return None;
        }
        // Past where it was to end, it has.
        let end = if until != 0 { 0 } else { self.sound.samples };
        Some((u64::from(end) << 32).saturating_sub(self.pos))
    }

    /// `frames` further on, its loop counted.
    fn go(&mut self, frames: u64) {
        let mut to = u128::from(self.pos) + u128::from(self.step) * u128::from(frames);
        if let Some(end) = self.turns() {
            let from = u128::from(self.wish.loop_from) << 32;
            let end = u128::from(end);
            if to >= end {
                to = from + (to - end) % (end - from);
            }
        }
        // Past the end of a sound there is only more of the same.
        self.pos = u64::try_from(to).unwrap_or(u64::MAX).min(u64::MAX / 2);
    }

    /// Whether it plays or will.
    fn goes_on(&self) -> bool {
        self.plays() || self.life == Life::Waiting && self.comes
    }

    fn plays(&self) -> bool {
        matches!(self.life, Life::Playing(_))
    }

    /// Gone from the list: it goes out from where it is.
    fn leaves(&mut self, frames: f32) {
        if let Some(h) = &mut self.heard {
            let change = -1.0 / frames;
            if h.envelope.is_still() || h.envelope.change > change {
                h.envelope.change = change;
            }
        }
    }

    fn is_out(&self) -> bool {
        self.heard.as_ref().is_none_or(|h| h.done)
    }
}

/// How the listener hears places: the axes of the head.
struct Listener {
    at: [f32; 3],
    /// Forward, left and up, each of length one.
    axes: [[f32; 3]; 3],
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `v` of length one, and how long it was. What has no length has no
/// direction.
fn unit(v: [f32; 3]) -> ([f32; 3], f32) {
    let most = v[0].abs().max(v[1].abs()).max(v[2].abs());
    if most <= 0.0 {
        return ([0.0; 3], 0.0);
    }
    // By the largest first: the square of a small number is none.
    let v = v.map(|c| c / most);
    let len = dot(v, v).sqrt();
    (v.map(|c| c / len), len * most)
}

impl Listener {
    fn of(head: &Head) -> Listener {
        let (forward, _) = unit(head.forward);
        let (up, _) = unit(head.up);
        let (right, _) = unit(vy_abi::scene::right(up, forward));
        Listener {
            at: head.at,
            axes: [
                forward,
                right.map(|c| -c),
                vy_abi::scene::right(forward, right),
            ],
        }
    }

    /// How `wish` sounds here.
    fn hears(&self, wish: &Wish, listening: Listening) -> Tone {
        let strength = f32::from(wish.strength) * 0.001;
        let wall = f32::from(wish.muffle) * 0.001;
        let echo = f32::from(wish.echo) * 0.001;
        // A wall takes the treble, and half of the rest.
        let through = strength * (1.0 - 0.5 * wall);
        let open = |clear: f32| 0.03 + 0.97 * clear * clear * clear;
        let mut tone = Tone {
            ears: [0.0; HARMONICS],
            left: 0.0,
            sides: [0.0; 2],
            echo: through * echo,
            open: if wall == 0.0 { 1.0 } else { open(1.0 - wall) },
        };
        if !wish.placed {
            let b = wish.place[0];
            tone.sides = [(1.0 - b).min(1.0), (1.0 + b).min(1.0)].map(|s| s * through);
            return tone;
        }
        let way = std::array::from_fn(|k| wish.place[k] - self.at[k]);
        let (way, distance) = unit(way);
        if distance >= wish.far {
            tone.echo = 0.0;
            return tone;
        }
        let gain = if distance <= wish.near {
            1.0
        } else {
            // As a sound in the open, and to nothing at `far`.
            let t = (distance - wish.near) / (wish.far - wish.near);
            let end = 1.0 - t * t * t * t;
            wish.near / distance * end * end
        };
        let direction = self.axes.map(|a| dot(a, way));
        // Close to the head it comes from everywhere.
        let near = (distance / (wish.near * 0.25)).min(1.0);
        let air = 1.0 - 0.3 * (distance / wish.far);
        tone.echo *= gain.sqrt();
        let [forward, left, _] = direction.map(|v| v * near);
        match listening {
            Listening::Headphones => {
                let all = through * gain;
                tone.ears = ear::harmonics(direction, near).map(|w| w * all);
                tone.left = left;
                tone.open = open((1.0 - wall) * air);
            }
            Listening::Speakers | Listening::Mono => {
                // As much in all, wherever it is.
                tone.sides = [left, -left]
                    .map(|s| ((1.0 + ASIDE * s) * 0.5).max(0.0).sqrt())
                    .map(|s| s * through * gain);
                let behind = (-forward).max(0.0);
                tone.open = open((1.0 - wall) * air * (1.0 - 0.2 * behind));
            }
        }
        tone
    }
}

/// How strong a tone is, for who is heard.
fn level(wish: &Wish, tone: &Tone) -> f32 {
    if wish.placed {
        // The first weight is the strength at the listener.
        tone.ears[0].max(tone.sides[0]).max(tone.sides[1])
    } else {
        f32::from(wish.strength) * 0.001
    }
}

/// What a block is made in.
struct Desk {
    ears: Ears,
    echo: Echo,
    out: [Block; 2],
}

/// The list of a tab, and what is heard of it.
pub struct Stage {
    head: Option<Head>,
    voices: Vec<Voice>,
    /// Voices no longer in the list, on their way out.
    leaving: Vec<Voice>,
    listening: Listening,
    /// Whether the tab is heard now.
    on: bool,
    /// How loud the whole is, on its way out when it is not.
    whole: Envelope,
    desk: Box<Desk>,
    /// Whether there is anything in `desk.out`, and how many frames of it
    /// are taken.
    full: bool,
    taken: usize,
    /// Frames gone by since the voices were last seen to, when nothing is
    /// heard.
    owed: u64,
    /// What no voice is louder than, and the loudest of this block and of
    /// those before it.
    ceiling: f32,
    loudest: f32,
    before: f32,
    /// How much the echo gives way, as a voice does.
    echo: Yield,
    /// What it was turned down when it went out.
    went: f32,
}

impl Stage {
    /// No list yet, of a tab that is heard now or is not.
    pub fn new(listening: Listening, on: bool) -> Stage {
        Stage {
            head: None,
            voices: Vec::new(),
            leaving: Vec::new(),
            listening,
            on,
            whole: Envelope {
                at: f32::from(u8::from(on)),
                change: 0.0,
            },
            desk: Box::new(Desk {
                ears: Ears::new(),
                echo: Echo::new(),
                out: [[0.0; BLOCK]; 2],
            }),
            full: false,
            taken: BLOCK,
            owed: 0,
            ceiling: f32::INFINITY,
            loudest: 0.0,
            before: 0.0,
            echo: Yield::new(),
            went: 1.0,
        }
    }

    pub fn set_listening(&mut self, listening: Listening) {
        self.listening = listening;
        self.see();
    }

    /// The list is `list` from now (SPEC-M.3.1), of the sounds `sounds`
    /// has. A voice whose sound is not there, or that does not fit in it,
    /// is as one that is not in the list (SPEC-M.3.9).
    pub fn set(&mut self, list: &Scene, sounds: impl Fn(u32) -> Option<Sound>) {
        self.settle();
        self.head = Some(list.head());
        let mut old: HashMap<u32, Voice> = std::mem::take(&mut self.voices)
            .into_iter()
            .map(|v| (v.wish.key, v))
            .collect();
        for wish in list.voices() {
            let fitting = |s: &Sound| wish.fits(s.samples, s.channels);
            let Some(sound) = sounds(wish.sound).filter(fitting) else {
                continue;
            };
            let voice = match old.remove(&wish.key) {
                Some(mut v) if v.wish.sound == wish.sound => {
                    let turned = (v.wish.loop_from, v.wish.loop_to);
                    if turned != (wish.loop_from, wish.loop_to) {
                        if let Some(h) = &mut v.heard {
                            h.source.leave();
                        }
                    }
                    // Read when the voice is new, and only then.
                    v.wish = Wish {
                        after: v.wish.after,
                        at: v.wish.at,
                        from: v.wish.from,
                        ..wish
                    };
                    v
                }
                was => {
                    self.leaving.extend(was);
                    Voice::new(wish, sound)
                }
            };
            self.voices.push(voice);
        }
        self.leaving.extend(old.into_values());
        self.see_off();
        self.find_afters();
        self.see();
    }

    /// Sound `id` is dropped: its voices are gone from the list.
    pub fn drop_sound(&mut self, id: u32) {
        self.settle();
        let (gone, kept) = std::mem::take(&mut self.voices)
            .into_iter()
            .partition(|v| v.wish.sound == id);
        self.voices = kept;
        self.leaving.extend(gone);
        self.see_off();
        self.find_afters();
    }

    /// Those that leave go out, the ones that are not heard at once.
    fn see_off(&mut self) {
        self.leaving.retain(|v| !v.is_out());
        for v in &mut self.leaving {
            v.leaves(LEAVE);
        }
        // The same order whatever a map gave them in, so that the same
        // lists are the same sums.
        self.leaving
            .sort_by_key(|v| (v.wish.key, v.wish.sound, v.pos));
        let over = self.leaving.len().saturating_sub(MOST_LEAVING);
        self.leaving.drain(..over);
    }

    fn find_afters(&mut self) {
        let at: HashMap<u32, usize> = self
            .voices
            .iter()
            .enumerate()
            .map(|(k, v)| (v.wish.key, k))
            .collect();
        for v in &mut self.voices {
            v.after = at.get(&v.wish.after).copied();
        }
        self.find_who_comes();
        // Those that begin at once have begun.
        self.begin(1);
    }

    /// Say which of those that wait will ever begin (SPEC-M.3.5). What is
    /// so now is so until the list is another.
    fn find_who_comes(&mut self) {
        let mut said = vec![None; self.voices.len()];
        let mut way = Vec::new();
        for k in 0..self.voices.len() {
            let mut next = Some(k);
            let comes = loop {
                let Some(k) = next else { break true };
                if let Some(comes) = said[k] {
                    break comes;
                }
                // Until it is known it does not: so one in a ring.
                said[k] = Some(false);
                way.push(k);
                let v = &self.voices[k];
                let other = v.after.map(|a| &self.voices[a]);
                next = match (v.life, other) {
                    (Life::Waiting, Some(o)) if o.life != Life::Over => {
                        if o.way_to(v.wish.at).or(o.way_to_end()).is_none() {
                            break false;
                        }
                        v.after
                    }
                    _ => None,
                };
            };
            for k in way.drain(..) {
                said[k] = Some(comes);
            }
        }
        for (v, said) in self.voices.iter_mut().zip(said) {
            v.comes = said == Some(true);
        }
    }

    /// The tab is heard from now, or no longer (SPEC-M.3.7): the list goes
    /// on either way. What goes out was turned down to `gain` and stays so.
    pub fn set_on(&mut self, on: bool, gain: f32) {
        if self.on == on {
            return;
        }
        self.settle();
        self.on = on;
        if on {
            // From here the mixer turns it down again.
            let back = 1.0 / self.went.max(1e-3);
            self.whole.at = (self.whole.at * back).min(1.0);
            self.turn(back);
            self.whole.change = if self.whole.at >= 1.0 {
                0.0
            } else {
                1.0 / JOIN
            };
        } else {
            self.whole.change = -1.0 / LEAVE;
            // The gain is what the mixer saw, which was no more than this.
            let loudest = |most: f32, s: &f32| most.max(s.abs());
            let loudest = self.desk.out.iter().flatten().fold(LOUDEST, loudest);
            self.went = gain * (LOUDEST / loudest);
            self.whole.at *= self.went;
            // And what is left of the block that is made.
            self.turn(self.went);
        }
    }

    fn turn(&mut self, gain: f32) {
        self.desk.out.iter_mut().flatten().for_each(|s| *s *= gain);
    }

    /// Whether the tab is heard; if not, what is left of it is on its way
    /// out, as loud as it was.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Whether its blocks are made, heard or on their way out.
    pub fn is_live(&self) -> bool {
        self.on || self.whole.at > 0.0
    }

    /// Whether nothing more of it is heard, now that it is not on.
    pub fn is_over(&self) -> bool {
        !self.on && !self.busy()
    }

    /// Whether anything in the list plays or waits to, so that it may be
    /// heard later though the page does nothing.
    pub fn is_going(&mut self) -> bool {
        self.settle();
        self.voices.iter().any(Voice::goes_on)
    }

    /// Whether any of the voices sounds where the listener is, heard or
    /// not (SPEC-F.2.8).
    pub fn sounding(&mut self) -> bool {
        self.settle();
        self.voices.iter().any(|v| v.plays() && v.level > 0.0)
    }

    /// Whether the next frames have anything in them, or later ones may
    /// without the page doing anything.
    pub fn busy(&self) -> bool {
        let going = (self.full && self.taken < BLOCK)
            || !self.leaving.is_empty()
            || !self.desk.echo.is_silent()
            || !self.desk.ears.is_silent()
            || self.voices.iter().any(|v| !v.is_out());
        if self.on {
            going || self.voices.iter().any(|v| v.goes_on() && v.level > 0.0)
        } else {
            self.whole.at > 0.0 && going
        }
    }

    /// Let `frames` go by unheard.
    pub fn skip(&mut self, frames: u64) {
        self.hush();
        self.owed = self.owed.saturating_add(frames);
        if self.on {
            self.settle();
        }
    }

    /// Nothing is on its way to be heard any more.
    fn hush(&mut self) {
        // Made and not taken: the voices are that much ahead, which is
        // less than anyone hears.
        self.taken = BLOCK;
        self.leaving.clear();
        (self.before, self.loudest, self.echo) = (0.0, 0.0, Yield::new());
        self.desk.ears.silence();
        self.desk.echo.silence();
        for v in &mut self.voices {
            v.heard = None;
        }
        if !self.on {
            self.whole = Envelope {
                at: 0.0,
                change: 0.0,
            };
        }
    }

    /// Have the voices where they are now, when frames have gone by
    /// unseen.
    fn settle(&mut self) {
        let frames = std::mem::take(&mut self.owed).min(LONGEST);
        if frames > 0 {
            for v in &mut self.voices {
                v.step = step(v.sound.rate, v.wish.pitch);
            }
            self.begin(frames);
            self.pass(frames);
        }
    }

    /// Begin the voices that begin within the next `frames` frames, each
    /// at its own (SPEC-M.3.5).
    fn begin(&mut self, frames: u64) {
        for v in &mut self.voices {
            if v.plays() {
                v.life = Life::Playing(0);
            }
        }
        loop {
            let mut more = false;
            for k in 0..self.voices.len() {
                if self.voices[k].life != Life::Waiting {
                    continue;
                }
                let mine = self.voices[k].step;
                // Which frame it begins at, and how far past its first
                // sample it is then: the other one came to its place
                // between two frames.
                let begins = match self.voices[k].after.map(|a| &self.voices[a]) {
                    None => Some((0, 0)),
                    Some(other) => match other.life {
                        Life::Over => Some((0, 0)),
                        Life::Waiting => None,
                        Life::Playing(from) => {
                            let ways = [other.way_to(self.voices[k].wish.at), other.way_to_end()];
                            ways.into_iter().flatten().min().map(|way| {
                                let after = way.div_ceil(other.step);
                                let past = u128::from(after * other.step - way);
                                let past = past * u128::from(mine) / u128::from(other.step);
                                (from as u64 + after, past as u64)
                            })
                        }
                    },
                };
                if let Some((frame, past)) = begins.filter(|(frame, _)| *frame < frames) {
                    let v = &mut self.voices[k];
                    v.pos += past;
                    v.life = Life::Playing(frame as usize);
                    more = true;
                }
            }
            if !more {
                return;
            }
        }
    }

    /// `frames` go by for the voices that play, which [`Stage::begin`]
    /// has begun: the ones that end in them are over.
    fn pass(&mut self, frames: u64) {
        for v in &mut self.voices {
            if let Life::Playing(from) = v.life {
                let left = frames - from as u64;
                let ends = v
                    .way_to_end()
                    .is_some_and(|way| way.div_ceil(v.step) <= left);
                v.go(left);
                v.life = if ends { Life::Over } else { Life::Playing(0) };
            }
        }
    }

    /// Say how each voice is to sound where the listener is.
    fn see(&mut self) {
        if let Some(head) = &self.head {
            let listener = Listener::of(head);
            for v in &mut self.voices {
                v.to = listener.hears(&v.wish, self.listening);
                v.level = level(&v.wish, &v.to);
            }
        }
    }

    /// The next `left.len()` frames, added in thousandths of a sample as
    /// the mixer's own plays are.
    /// None of its voices is louder than `ceiling`, in the mixer's
    /// measure too.
    pub fn mix(&mut self, left: &mut [i32], right: &mut [i32], ceiling: f32) {
        if !self.is_live() {
            self.skip(left.len() as u64);
            return;
        }
        if self.on {
            // One on its way out keeps the ceiling it went out under.
            self.ceiling = ceiling / 1000.0;
        }
        let mut done = 0;
        while done < left.len() {
            if self.taken == BLOCK {
                self.block();
                self.taken = 0;
            }
            let n = (left.len() - done).min(BLOCK - self.taken);
            for (to, from) in [&mut *left, &mut *right].into_iter().zip(&self.desk.out) {
                let from = &from[self.taken..self.taken + n];
                for (to, from) in to[done..done + n].iter_mut().zip(from) {
                    let from = from.clamp(-LOUDEST, LOUDEST);
                    *to = to.saturating_add((from * 1000.0) as i32);
                }
            }
            self.taken += n;
            done += n;
        }
    }

    /// Whether anything that goes on in it has a place.
    pub fn has_places(&self) -> bool {
        self.voices.iter().any(|v| v.goes_on() && v.wish.placed)
    }

    /// The loudest a voice has been since this was last asked, and may
    /// still be in what is left of the block.
    pub fn loudest(&mut self) -> f32 {
        let most = self.before.max(self.loudest);
        self.before = self.loudest;
        most
    }

    /// Make the next block.
    fn block(&mut self) {
        (self.before, self.loudest) = (self.before.max(self.loudest), 0.0);
        self.desk.out = [[0.0; BLOCK]; 2];
        let Some(head) = self.head else {
            return;
        };
        for v in &mut self.voices {
            let to = step(v.sound.rate, v.wish.pitch);
            // Alike for every voice, heard or not: those that go together
            // still do.
            let way = to as i64 - v.step as i64;
            v.step = if way.unsigned_abs() < 1 << 12 || !v.plays() {
                to
            } else {
                (v.step as i64 + way / 4) as u64
            };
        }
        self.begin(BLOCK as u64);
        self.choose();

        let mut send = [0.0; BLOCK];
        let mut sought = 0;
        // The ceiling, and the loudest under it.
        let mut under = (self.ceiling, 0.0);
        self.full = false;
        for v in self.leaving.iter_mut().chain(&mut self.voices) {
            self.full |= v.heard.is_some();
            v.sound_out(&mut self.desk, &mut send, &mut sought, &mut under);
        }
        // What is left goes to the loops, long before they go round.
        for v in &mut self.voices {
            let turn = v.turn();
            let round = v.plays() && v.way_to_end().is_none();
            if let Some(h) = v.heard.as_mut().filter(|_| round) {
                if sought < MOST_SOUGHT && h.source.is_unlearned(&v.sound, turn) {
                    h.source.learn(&v.sound, turn);
                    sought += 1;
                }
            }
        }
        for v in &mut self.leaving {
            v.go(BLOCK as u64);
        }
        self.leaving.retain(|v| !v.is_out());
        for v in &mut self.voices {
            if v.life == Life::Over && v.heard.is_some() {
                // What is heard as it goes out goes on.
                v.go(BLOCK as u64);
            }
        }
        self.pass(BLOCK as u64);
        for v in &mut self.voices {
            let gone =
                |h: &Heard| h.done || (v.level <= 0.0 && h.tone.is_some_and(|t| t.is_silent()));
            if v.heard.as_ref().is_some_and(|h| gone(h)) {
                v.heard = None;
            }
        }
        let desk = &mut *self.desk;
        self.full |= !desk.ears.is_silent() || !desk.echo.is_silent();
        desk.ears.mix(&mut desk.out);
        let mut echo = [[0.0; BLOCK]; 2];
        desk.echo.mix(&send, head.decay, head.damp, &mut echo);
        // The echo of all that was loud is as one more voice.
        let peak = |most: f32, s: &f32| most.max(s.abs());
        let peak = echo.iter().flatten().fold(0.0, peak);
        let to = self.echo.look(peak, under.0, false);
        self.loudest = under.1.max(self.echo.heard());
        let give = std::mem::replace(&mut self.echo.gain, to);
        for (out, echo) in desk.out.iter_mut().zip(&echo) {
            for ((o, e), t) in out.iter_mut().zip(echo).zip(&RAMP) {
                *o += e * (give + (to - give) * t);
            }
        }
        if !self.whole.is_still() || self.whole.at < 1.0 {
            let [left, right] = &mut desk.out;
            for (l, r) in left.iter_mut().zip(right) {
                let whole = self.whole.next();
                *l *= whole;
                *r *= whole;
            }
            if self.whole.at <= 0.0 && !self.on {
                self.owed = 0;
                self.quiet();
            }
        }
    }

    /// The whole has gone out: its last block is still to be taken.
    fn quiet(&mut self) {
        let (out, taken) = (self.desk.out, self.taken);
        self.hush();
        (self.desk.out, self.taken) = (out, taken);
    }

    /// Say who is heard in this block (SPEC-M.3.7).
    fn choose(&mut self) {
        let mut wanted: Vec<usize> = (0..self.voices.len())
            .filter(|k| {
                let v = &self.voices[*k];
                v.plays() && (v.level > 0.0 || v.heard.is_some())
            })
            .collect();
        if wanted.len() > MAX_HEARD {
            // Who is heard already gives way only to one that is clearly
            // stronger.
            let strength = |v: &Voice| v.level * if v.heard.is_some() { 1.25 } else { 1.0 };
            wanted.sort_by(|a, b| {
                let (a, b) = (&self.voices[*a], &self.voices[*b]);
                (b.wish.priority.cmp(&a.wish.priority))
                    .then(strength(b).total_cmp(&strength(a)))
                    .then(a.wish.key.cmp(&b.wish.key))
            });
            for k in wanted.drain(MAX_HEARD..) {
                self.voices[k].leaves(JOIN);
            }
        }
        // One that is on its way out has its place until it is.
        let mut free = MAX_HEARD - self.voices.iter().filter(|v| v.heard.is_some()).count();
        for k in wanted {
            let v = &mut self.voices[k];
            match &mut v.heard {
                Some(h) => {
                    // Chosen again before it was out.
                    if h.envelope.at < 1.0 && h.envelope.change <= 0.0 {
                        h.envelope.change = 1.0 / JOIN;
                    }
                }
                None if free > 0 => {
                    free -= 1;
                    // From its sound's first sample as it is, and anywhere
                    // else over a few milliseconds.
                    let whole = v.pos < v.step;
                    v.heard = Some(Box::new(Heard {
                        band: [vec![0.0; LATEST + BLOCK], vec![0.0; LATEST + BLOCK]],
                        source: Band::new(),
                        tone: None,
                        done: false,
                        envelope: Envelope {
                            at: f32::from(u8::from(whole)),
                            change: if whole { 0.0 } else { 1.0 / JOIN },
                        },
                        dull: [[0.0; 2]; 2],
                        gives: Yield::new(),
                    }));
                }
                None => {}
            }
        }
    }
}

impl Voice {
    /// The voice's block, added to the desk and to what goes to the echo.
    fn sound_out(
        &mut self,
        desk: &mut Desk,
        send: &mut Block,
        sought: &mut usize,
        under: &mut (f32, f32),
    ) {
        let from = match self.life {
            Life::Playing(from) => from,
            // It has ended, and what is left of it goes out.
            Life::Over => 0,
            Life::Waiting => return,
        };
        let ends = match self.life {
            Life::Playing(_) => self.way_to_end().map(|way| way.div_ceil(self.step)),
            _ => None,
        };
        let turn = self.turn();
        let Some(h) = &mut self.heard else {
            return;
        };
        let place = (self.pos >> 32) as u32;
        let frames = BLOCK - from;
        let (frac, step) = (self.pos as u32, self.step);
        let ahead = ahead(frac, step, frames);
        let round = turn.1 != 0 && place as usize + ahead > turn.1 as usize;
        let seeks = usize::from(h.source.is_far(&self.sound, place))
            + usize::from(round && h.source.is_unlearned(&self.sound, turn));
        if seeks > 0 {
            if *sought + seeks > MOST_SOUGHT {
                h.source.leave();
                // Its turn comes: it is silent until then, and comes in
                // where it is. One that is to go out has.
                h.done = h.envelope.change < 0.0;
                h.envelope = Envelope {
                    at: 0.0,
                    change: 1.0 / JOIN,
                };
                h.band.iter_mut().for_each(|b| b.fill(0.0));
                return;
            }
            *sought += seeks;
        }

        if self.life == Life::Over && h.envelope.change >= 0.0 {
            // It ended with the block before.
            h.envelope.change = -1.0 / JOIN;
        }
        h.done = h.envelope.is_out();
        let begins = h.tone.is_none();
        let was = h.tone.unwrap_or(self.to);
        let mut is = was;
        is.glide(&self.to);
        h.tone = Some(is);

        // The samples, and past the end of the sound silence.
        let channels = usize::from(self.sound.channels);
        h.source.fill(&self.sound, turn, place, ahead);
        let mut raw = [0i16; BLOCK];
        let mut peak = 0;
        for (c, band) in h.band.iter_mut().enumerate().take(channels) {
            h.source.read(c, frac, step, &mut raw[from..]);
            peak = raw.iter().fold(peak, |most, s| most.max(s.unsigned_abs()));
            band.copy_within(BLOCK.., 0);
            for (b, r) in band[LATEST..].iter_mut().zip(raw) {
                *b = f32::from(r);
            }
        }
        // The loudest give way, before anything else is done to them.
        let strong = |t: &Tone| t.ears[0].max(t.sides[0]).max(t.sides[1]);
        let to = h.gives.look(
            f32::from(peak) * strong(&was).max(strong(&is)),
            under.0,
            begins,
        );
        under.1 = under.1.max(h.gives.heard());
        let give = std::mem::replace(&mut h.gives.gain, to);
        if (give, to) != (1.0, 1.0) {
            for band in &mut h.band[..channels] {
                for (x, t) in band[LATEST..].iter_mut().zip(&RAMP) {
                    *x *= give + (to - give) * t;
                }
            }
        }
        h.source
            .go(((u64::from(frac) + step * frames as u64) >> 32) as usize);

        let ends = ends.map_or(BLOCK, |e| from + e.min(BLOCK as u64) as usize);
        let cut = ends < BLOCK;
        if cut || !h.envelope.is_still() || h.done {
            // The last sample of a sound has nothing after it, and needs
            // no going out; the filters do.
            let mut loud = [1.0f32; BLOCK];
            for (n, l) in loud.iter_mut().enumerate().skip(from) {
                if n == ends {
                    h.envelope.change = -1.0 / JOIN;
                }
                *l = h.envelope.next();
            }
            for band in &mut h.band[..channels] {
                for (b, l) in band[LATEST..].iter_mut().zip(loud) {
                    *b *= l;
                }
            }
        }

        if was.open < 1.0 || is.open < 1.0 {
            for (band, dull) in h.band.iter_mut().zip(&mut h.dull).take(channels) {
                let [mut a, mut b] = *dull;
                let change = (is.open - was.open) * (1.0 / BLOCK as f32);
                let mut open = was.open;
                for x in &mut band[LATEST..] {
                    open += change;
                    a += (*x - a) * open;
                    b += (a - b) * open;
                    *x = b;
                }
                // A number too small to hear is slow to count with.
                *dull = [a, b].map(|v| if v.abs() < 1e-6 { 0.0 } else { v });
            }
        } else {
            for (band, dull) in h.band.iter().zip(&mut h.dull) {
                *dull = [band[LATEST + BLOCK - 1]; 2];
            }
        }

        let [first, second] = &h.band;
        if was.ears[0] != 0.0 || is.ears[0] != 0.0 {
            let (old, new) = (ear::late(was.left), ear::late(is.left));
            for ear in 0..2 {
                if old[ear] == new[ear] && was.ears == is.ears {
                    if let Some(all) = late(first, old[ear]) {
                        desk.ears.add(ear, all, &is.ears);
                    }
                } else {
                    let [a, b] = halves(first, old[ear], new[ear]);
                    desk.ears.add(ear, &a, &was.ears);
                    desk.ears.add(ear, &b, &is.ears);
                }
            }
        }
        let bands = [first, if channels == 2 { second } else { first }];
        if was.sides != [0.0; 2] || is.sides != [0.0; 2] {
            for ((band, out), (was, is)) in bands
                .into_iter()
                .zip(&mut desk.out)
                .zip(was.sides.into_iter().zip(is.sides))
            {
                add(out, band, was, is);
            }
        }
        if was.echo != 0.0 || is.echo != 0.0 {
            for band in bands {
                add(send, band, was.echo * 0.5, is.echo * 0.5);
            }
        }
    }
}

/// The block of `band`, `by` samples late.
fn late(band: &[f32], by: usize) -> Option<&Block> {
    band.get(LATEST - by..)?.first_chunk()
}

/// The glide of a block: what is as it was goes out, and what is as it
/// will be comes in.
fn halves(band: &[f32], old: usize, new: usize) -> [Block; 2] {
    let mut out = [[0.0; BLOCK]; 2];
    if let (Some(a), Some(b)) = (late(band, old), late(band, new)) {
        for n in 0..BLOCK {
            out[0][n] = a[n] * (1.0 - RAMP[n]);
            out[1][n] = b[n] * RAMP[n];
        }
    }
    out
}

/// The block of `band` as strong as it goes from `was` to `is`.
fn add(to: &mut Block, band: &[f32], was: f32, is: f32) {
    let Some(from) = late(band, 0) else {
        return;
    };
    if was == is {
        for (to, from) in to.iter_mut().zip(from) {
            *to += from * is;
        }
    } else {
        for ((to, from), t) in to.iter_mut().zip(from).zip(&RAMP) {
            *to += from * (was + (is - was) * t);
        }
    }
}

/// How far through a block each frame is.
static RAMP: Block = ramp();

const fn ramp() -> Block {
    let mut out = [0.0; BLOCK];
    let mut n = 0;
    while n < BLOCK {
        out[n] = (n + 1) as f32 / BLOCK as f32;
        n += 1;
    }
    out
}

#[cfg(test)]
#[path = "stage_tests.rs"]
mod tests;
