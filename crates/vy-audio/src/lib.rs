//! What the pages play, mixed and sent to the machine's sound output
//! (SPEC appendix F, SPEC-11.3.6).
//!
//! A page uploads sounds and asks for them to be played (`snd_sample`,
//! `snd_play`); the runtime in the tab process holds the page to its
//! quotas and passes both on. This is the other end, in the process that
//! has the window: it tries what it is sent again ([`Mixer::add`],
//! [`Mixer::play`]: it does not trust a tab process, SPEC-F.2.9), keeps
//! the sounds, and mixes what plays into two channels of 16 bits at
//! 48 000 samples a second. Only the tab that is shown in a window with
//! the focus is heard (SPEC-F.2.6), and the user silences a tab from the
//! client's own surface (SPEC-F.2.8).
//!
//! A page may also hand over a list of all that sounds, with places,
//! loops and an echo (`snd_scene`, SPEC appendix M): [`stage`] makes that
//! into frames, and the mixer adds them to the plays.
//!
//! The mix is whole numbers over samples (and in a list sums and products
//! that are the same everywhere): nothing in them is read as anything but
//! loudness, and the same plays give the same bits on every machine,
//! however the mix is taken. How it sounds is this client's own
//! measure and no part of the ABI (SPEC-F.2.7).
//!
//! The output is the system's own, without a crate for it: WASAPI on
//! Windows (through `windows-sys`, which the tree has), an audio queue on
//! macOS (AudioToolbox, the system's), and ALSA on Linux when
//! `libasound.so.2` is there to be opened (`dlopen`: no build dependency,
//! and no sound where it is missing).
//! Elsewhere, and where no device opens, nothing is heard and everything
//! else is the same.

mod ceiling;
mod ear;
mod ear_table;
mod echo;
mod kernel;
pub mod measure;
mod qoa;
mod stage;

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ceiling::{Ceiling, Yield, LOOK};
pub use stage::Listening;
use stage::Stage;

/// The files of a package that its page may open as sounds, by resource.
pub type Files = HashMap<u32, Arc<[u8]>>;

/// Those of `all` that are sounds: the client's own copy, which it tried
/// against the package's hash. Made before the mixer is locked, for it can
/// be the whole of a package (review 0194:6).
pub fn files<'a>(all: impl Iterator<Item = (u32, &'a [u8])>) -> Files {
    all.filter(|(_, bytes)| vy_abi::scene::Shape::read(bytes).is_some())
        .map(|(id, bytes)| (id, bytes.into()))
        .collect()
}

/// Samples a second of the mix, for each of its two channels.
pub const RATE: u32 = 48_000;
/// The most plays that sound at once for a tab (SPEC-F.2.6).
pub const VOICES: usize = vy_abi::snd::MAX_VOICES as usize;
/// The client's own loudness (SPEC-11.3.6): one play at full strength is
/// one part in this many of the device's full swing, and the sum of all
/// that plays is held to the same ([`Limiter`]): no page is louder than
/// this however much it plays.
const MASTER: i32 = 2;
/// What one play at full strength of a full sample is in the sum of the
/// mix: a sample times thousandths. 32 of them, and a [`Fade`], are well
/// within 32 bits.
const MOST: i32 = 32_767 * 1000;
const LEAST: i32 = -32_768 * 1000;
/// With nothing played for this many frames, half a minute, the output
/// is closed; the next play opens it again. A machine is not kept awake
/// by a page that has fallen silent. (Like the block below, it is the
/// outputs' own: a system without one has no use for it.)
#[cfg(any(windows, target_os = "linux", target_os = "macos", test))]
const IDLE_FRAMES: u32 = 30 * RATE;
/// An output that did not open, or that failed, is not tried again
/// sooner than this, and for each time in a row it fails the wait is
/// twice as long, up to `RETRY_MOST`.
const RETRY: std::time::Duration = std::time::Duration::from_secs(5);
const RETRY_MOST: std::time::Duration = std::time::Duration::from_secs(300);
/// What the client's log was last told of the output: nothing, that one
/// is open, or that there is none. A line is written when it changes.
const SAID_OPEN: u8 = 1;
const SAID_NONE: u8 = 2;
/// Frames mixed at a time: 10 ms.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const BLOCK: usize = 480;

/// A tab, as the shell numbers it.
pub type Tab = u64;

struct Sound {
    rate: u32,
    pcm: Arc<[i16]>,
}

struct Voice {
    tab: Tab,
    sound: u32,
    pcm: Arc<[i16]>,
    /// Where it is in its sound, in samples times 2^32, and how far it
    /// goes for each frame of the mix.
    pos: u64,
    step: u64,
    /// Where it was when the look began.
    seen: u64,
    left: i16,
    right: i16,
    /// When it began: the oldest gives way.
    born: u64,
    /// How much it gives way to the others, and what it goes to within the
    /// look; `new` until something of it is heard.
    gives: Yield,
    to: f32,
    new: bool,
}

impl Voice {
    fn ended(&self) -> bool {
        (self.pos >> 32) >= self.pcm.len() as u64
    }

    /// Its next `out.len()` samples, and it goes on past them. Past its
    /// end it is silent. A sound at the mix's own rate is read as it is.
    fn read(&mut self, out: &mut [i16]) {
        let pcm = &self.pcm[..];
        if self.step == 1 << 32 && self.pos as u32 == 0 {
            let from = usize::try_from(self.pos >> 32).unwrap_or(usize::MAX);
            let rest = pcm.get(from..).unwrap_or_default();
            let n = rest.len().min(out.len());
            out[..n].copy_from_slice(&rest[..n]);
            out[n..].fill(0);
            self.pos += (out.len() as u64) << 32;
            return;
        }
        let table = kernel::table(self.step);
        // Near its ends the filter reads past the sound, where there is
        // silence; between them, which is nearly all of it, it does not.
        let last = pcm.len().saturating_sub(kernel::TAPS - kernel::BEFORE);
        let mut done = 0;
        while done < out.len() {
            let i = (self.pos >> 32) as usize;
            if i >= pcm.len() {
                // Its place stays where it ended.
                out[done..].fill(0);
                return;
            }
            if (kernel::BEFORE..=last).contains(&i) {
                // As many as have the whole filter within the sound.
                let end = (last as u64 + 1) << 32;
                let n = (end - self.pos).div_ceil(self.step);
                let n = (n.min((out.len() - done) as u64)) as usize;
                kernel::run(table, pcm, self.pos, self.step, &mut out[done..done + n]);
                self.pos += self.step * n as u64;
                done += n;
                continue;
            }
            let around = std::array::from_fn(|k| {
                (i + k)
                    .checked_sub(kernel::BEFORE)
                    .and_then(|j| pcm.get(j))
                    .copied()
                    .unwrap_or(0)
            });
            out[done] = kernel::at(table, &around, self.pos as u32);
            self.pos += self.step;
            done += 1;
        }
    }

    /// The loudest it is between two places, in the sum's measure.
    fn peak(&self, from: u64, to: u64) -> f32 {
        let [from, to] = [from, to].map(|p| (p >> 32) as usize);
        let part = self
            .pcm
            .get(from..=to.min(self.pcm.len().saturating_sub(1)));
        let most = part.into_iter().flatten().map(|s| s.unsigned_abs()).max();
        f32::from(most.unwrap_or(0)) * f32::from(self.left.max(self.right))
    }

    /// The loudest it was in the look that goes by, with no ceiling over
    /// it or with one.
    fn heard(&self, none: bool) -> f32 {
        if none {
            self.peak(self.seen, self.pos)
        } else {
            self.gives.heard()
        }
    }

    /// What it is multiplied with `phase` frames into the look.
    fn gain(&self, phase: usize) -> f32 {
        if self.gives.gain == self.to {
            return self.to;
        }
        self.gives.gain + (self.to - self.gives.gain) * (phase as f32 / LOOK as f32)
    }

    /// Look ahead at how loud it is, under `ceiling`.
    fn look(&mut self, ceiling: f32) {
        let next = self.pos.saturating_add(self.step * LOOK as u64);
        let peak = self.peak(self.pos, next);
        self.to = self.gives.look(peak, ceiling, self.new);
        self.new = false;
    }

    /// Let `frames` of the mix go by unheard.
    fn pass(&mut self, frames: u64) {
        self.pos = self.pos.saturating_add(self.step.saturating_mul(frames));
    }
}

/// What is left of plays that were cut off before their sounds ended: a
/// sum that stops in the middle of a wave is heard as a click, so where
/// it was left it goes to nothing instead, by a 64th each frame. It is
/// under one step of 16 bits in 13 ms at most. It costs the same however
/// many plays were cut, and nothing of them is kept.
#[derive(Clone, Copy, Default)]
struct Fade([i32; 2]);

impl Fade {
    /// The most frames until nothing at all is left.
    const FRAMES: u64 = 1_200;
    /// Twice the client's own loudness: what more there is has the ceiling
    /// or the limiter turned down already, and it is gone in 15 ms.
    const MOST: i32 = 1 << 26;

    fn is_over(self) -> bool {
        self.0 == [0, 0]
    }

    /// `v` is cut off where it is, `phase` frames into the look.
    fn cut(&mut self, v: &mut Voice, phase: usize) {
        let mut next = [0i16];
        v.read(&mut next);
        for (at, strength) in self.0.iter_mut().zip([v.left, v.right]) {
            let one = given(i32::from(next[0]) * i32::from(strength), v.gain(phase));
            *at = (*at + one).clamp(-Self::MOST, Self::MOST);
        }
    }

    /// Turned down as `gain` (of [`Limiter::ONE`]) has it, and no louder
    /// than the client's own loudness.
    fn turn(&mut self, gain: i64) {
        for at in &mut self.0 {
            *at = (i64::from(*at) * gain / Limiter::ONE) as i32;
            *at = (*at).clamp(LEAST, MOST);
        }
    }

    #[inline(always)]
    fn next(&mut self) -> [i32; 2] {
        let now = self.0;
        for at in &mut self.0 {
            // Toward nothing, and all the way there.
            *at -= (*at >> 6) + i32::from(*at > 0 && *at < 64);
        }
        now
    }
}

/// Holds the sum to the client's own loudness (SPEC-11.3.6) by turning
/// it down, not by cutting it flat: at once when it would go over, both
/// sides alike. Nothing is held back to look ahead: a play is heard as
/// soon as before. A sum that stays under is not touched. It has to do
/// only until the [`Ceiling`] has the loudest give way, and goes up again
/// as quickly.
#[derive(Clone, Copy)]
struct Limiter {
    /// What the sum is multiplied with, of [`Limiter::ONE`].
    gain: i64,
    /// Frames until it may go up, and what that is from when it was over.
    hold: u32,
    holds: u32,
    /// The most the sum has been since the last look, before it was turned
    /// down.
    most: i32,
    /// Frames in which the ceiling comes down and takes over from it: it
    /// goes up as fast as the sum comes down, so that nothing is turned
    /// down twice.
    handing: u32,
}

impl Limiter {
    const ONE: i64 = 1 << 30;
    /// 20 ms, so that a deep tone is not bent; a look when the ceiling has
    /// the loudest give way.
    const HOLD: u32 = RATE / 50;

    fn new() -> Limiter {
        Limiter {
            gain: Self::ONE,
            hold: 0,
            holds: Self::HOLD,
            most: 0,
            handing: 0,
        }
    }

    #[inline(always)]
    fn take(&mut self, sum: [i32; 2]) -> [i32; 2] {
        // How far over a sample is, below as above.
        let over = |s: i32| {
            if s < 0 {
                (i64::from(s), LEAST)
            } else {
                (i64::from(s), MOST)
            }
        };
        self.most = self.most.max(sum[0].abs()).max(sum[1].abs());
        for (s, most) in sum.map(over) {
            let most = i64::from(most);
            if (s * self.gain / Self::ONE).abs() > most.abs() {
                self.gain = (most * Self::ONE) / s;
                self.hold = self.holds;
            }
        }
        self.handing = self.handing.saturating_sub(1);
        if self.gain == Self::ONE {
            return sum;
        }
        let out = sum.map(|s| ((i64::from(s) * self.gain) >> 30) as i32);
        if self.handing > 0 {
            self.gain += ((Self::ONE - self.gain) >> 5) + 1;
        } else if self.hold > 0 {
            self.hold -= 1;
        } else {
            // Most of the way in 10 ms, and all the way.
            self.gain += ((Self::ONE - self.gain) >> 9) + 1;
        }
        out.map(|s| s.clamp(LEAST, MOST))
    }
}

/// What the user has done to all that is heard: both sides the same, and
/// how much of it. Each goes to what it is to be in some 20 ms.
struct Out {
    /// Of 1 024.
    mono: i32,
    /// Of 100 times 1 024.
    volume: i32,
}

impl Out {
    const ALL: i32 = 100 * 1024;

    fn new() -> Out {
        Out {
            mono: 0,
            volume: Self::ALL,
        }
    }

    /// There at once: nothing is heard that would jump.
    fn go(&mut self, mono: bool, volume: i32) {
        *self = Out {
            mono: if mono { 1024 } else { 0 },
            volume,
        };
    }

    /// The next frame of the way there.
    #[inline(always)]
    fn next(&mut self, mono: bool, volume: i32) {
        self.mono = (self.mono + if mono { 1 } else { -1 }).clamp(0, 1024);
        self.volume += (volume - self.volume).clamp(-100, 100);
    }

    /// Before the sum is held to the client's loudness.
    #[inline(always)]
    fn sides(&self, [l, r]: [i32; 2]) -> [i32; 2] {
        if self.mono == 0 {
            return [l, r];
        }
        let both = l / 2 + r / 2;
        [l, r].map(|s| {
            let way = i64::from(both) - i64::from(s);
            (i64::from(s) + way * i64::from(self.mono) / 1024) as i32
        })
    }

    /// After it.
    #[inline(always)]
    fn volume(&self, sum: [i32; 2]) -> [i32; 2] {
        if self.volume == Self::ALL {
            return sum;
        }
        let much = i64::from(self.volume);
        sum.map(|s| (i64::from(s) * much / i64::from(Self::ALL)) as i32)
    }
}

/// The sounds of every tab and what plays of them.
pub struct Mixer {
    sounds: HashMap<(Tab, u32), Sound>,
    bytes: HashMap<Tab, usize>,
    /// The files of each tab's package by resource, and the sounds that
    /// are one of them (`snd_open`).
    files: HashMap<Tab, Files>,
    opened: HashMap<(Tab, u32), qoa::Sound>,
    /// The sound list of each tab that has one.
    stages: HashMap<Tab, Stage>,
    /// Lists of pages that are gone, on their way out.
    ending: Vec<Stage>,
    /// How the user has said they listen, and what the output is.
    chosen: Option<Listening>,
    device: Listening,
    voices: Vec<Voice>,
    fade: Fade,
    limiter: Limiter,
    /// What is left of the plays of a tab that is not heard any more. It
    /// goes out as loud as it was, beside what the limiter and the volume
    /// do to the tab that is heard, as its list does; `last` holds the two
    /// to the client's loudness together.
    past: Fade,
    last: Limiter,
    /// The loudest play that ended or was cut off since the last look.
    gone: f32,
    ceiling: Ceiling,
    /// Frames until the next look at the sum.
    look: usize,
    muted: HashSet<Tab>,
    /// How much of a tab the user hears, in hundredths: all of one that is
    /// not here.
    volumes: HashMap<Tab, u8>,
    out: Out,
    /// The tab that is shown in a window with the focus: the only one
    /// heard.
    audible: Option<Tab>,
    clock: u64,
    /// Frames of the mix taken so far, heard or not.
    taken: u64,
}

impl Default for Mixer {
    fn default() -> Mixer {
        Mixer::new()
    }
}

impl Mixer {
    /// No sounds, nothing playing, no tab heard.
    pub fn new() -> Mixer {
        Mixer {
            sounds: HashMap::new(),
            bytes: HashMap::new(),
            files: HashMap::new(),
            opened: HashMap::new(),
            stages: HashMap::new(),
            ending: Vec::new(),
            chosen: None,
            device: Listening::default(),
            voices: Vec::new(),
            fade: Fade::default(),
            limiter: Limiter::new(),
            past: Fade::default(),
            last: Limiter::new(),
            gone: 0.0,
            ceiling: Ceiling::new(MOST as f32),
            look: LOOK,
            muted: HashSet::new(),
            volumes: HashMap::new(),
            out: Out::new(),
            audible: None,
            clock: 0,
            taken: 0,
        }
    }

    /// The plays `gone` says so of are cut off where they are.
    fn cut(&mut self, gone: impl Fn(&Voice) -> bool) {
        let (fade, muted, phase) = (&mut self.fade, &self.muted, LOOK - self.look);
        let (loudest, none) = (&mut self.gone, self.ceiling.is_none());
        self.voices.retain_mut(|v| {
            let goes = gone(v);
            if goes && !muted.contains(&v.tab) {
                *loudest = loudest.max(v.heard(none));
                fade.cut(v, phase);
            }
            !goes
        });
    }

    /// Whether `tab` may have a new sound `id`: a new number, and at most
    /// 256 in all (SPEC-F.2.2).
    fn takes(&self, tab: Tab, id: u32) -> bool {
        id != 0
            && self.held(tab).0 < vy_abi::snd::MAX_SOUNDS as usize
            && !self.sounds.contains_key(&(tab, id))
            && !self.opened.contains_key(&(tab, id))
    }

    /// The files of `tab`'s package that a page may open as sounds.
    pub fn set_files(&mut self, tab: Tab, files: Files) {
        if files.is_empty() {
            self.files.remove(&tab);
        } else {
            self.files.insert(tab, files);
        }
    }

    /// Resource `id` of `tab`'s package has come while the page runs
    /// (SPEC-M.4.2): a sound it may open from now on, if it is one.
    pub fn add_file(&mut self, tab: Tab, id: u32, bytes: &[u8]) {
        let one = files(std::iter::once((id, bytes)));
        if !one.is_empty() {
            self.files.entry(tab).or_default().extend(one);
        }
    }

    /// Sound `id` of `tab` is the file `resource` of its package
    /// (`snd_open`, SPEC-M.2.1). False when it is not, and nothing is kept.
    pub fn open_file(&mut self, tab: Tab, id: u32, resource: u32) -> bool {
        if !self.takes(tab, id) {
            return false;
        }
        let file = self.files.get(&tab).and_then(|f| f.get(&resource));
        let Some(sound) = file.cloned().and_then(qoa::Sound::file) else {
            return false;
        };
        self.opened.insert((tab, id), sound);
        true
    }

    /// `tab`'s sound list is `bytes` from now (`snd_scene`, SPEC-M.3.1).
    /// False when they are no list, and nothing is changed. A tab that is
    /// not heard has its list too: it goes on unheard (SPEC-M.3.7).
    pub fn scene(&mut self, tab: Tab, bytes: &[u8]) -> bool {
        let Some(list) = vy_abi::scene::Scene::read(bytes) else {
            return false;
        };
        // After silence nothing is turned down for what was loud before.
        if !self.busy() {
            self.turn_up();
            self.last = Limiter::new();
        }
        let on = self.audible == Some(tab) && !self.muted.contains(&tab);
        let (sounds, opened) = (&self.sounds, &self.opened);
        let sound = |id: u32| {
            let made = sounds.get(&(tab, id));
            made.map(|s| qoa::Sound::memory(s.rate, s.pcm.clone()))
                .or_else(|| opened.get(&(tab, id)).cloned())
        };
        self.stages
            .entry(tab)
            .or_insert_with(|| Stage::new(self.chosen.unwrap_or(self.device), on))
            .set(&list, sound);
        true
    }

    /// How the user says they listen, or `None` for what the output is
    /// (SPEC-11.3.15). What sounds glides over to it.
    pub fn choose_listening(&mut self, chosen: Option<Listening>) {
        self.chosen = chosen;
        self.tell_listening();
    }

    /// What the system says the output is.
    pub fn set_device(&mut self, device: Listening) {
        self.device = device;
        self.tell_listening();
    }

    fn tell_listening(&mut self) {
        let listening = self.listening();
        for stage in self.stages.values_mut() {
            stage.set_listening(listening);
        }
    }

    /// How the user listens now.
    pub fn listening(&self) -> Listening {
        self.chosen.unwrap_or(self.device)
    }

    /// Have each list heard or not as its tab is.
    fn tell_stages(&mut self) {
        let gain = self.leaves() as f32 / Limiter::ONE as f32;
        for (tab, stage) in &mut self.stages {
            stage.set_on(
                self.audible == Some(*tab) && !self.muted.contains(tab),
                gain,
            );
        }
    }

    /// Sound `id` of `tab`: `bytes` as `snd_sample` read them (SPEC-F.2.2),
    /// tried again here. False when they are not a sound a runtime would
    /// have passed on; nothing is kept then.
    pub fn add(&mut self, tab: Tab, id: u32, rate: u32, bytes: &[u8]) -> bool {
        let held = self.bytes.get(&tab).copied().unwrap_or(0);
        let ok = self.takes(tab, id)
            && bytes.len() >= 2
            && bytes.len().is_multiple_of(2)
            && bytes.len() <= vy_abi::snd::MAX_SOUND_BYTES as usize
            && (vy_abi::snd::MIN_RATE..=vy_abi::snd::MAX_RATE).contains(&(rate as i32))
            && held + bytes.len() <= vy_abi::snd::MAX_TOTAL_BYTES as usize;
        if !ok {
            return false;
        }
        let pcm: Arc<[i16]> = bytes
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        self.bytes.insert(tab, held + bytes.len());
        self.sounds.insert((tab, id), Sound { rate, pcm });
        true
    }

    /// Sound `id` of `tab` is dropped (`snd_drop`, SPEC-F.2.3): what
    /// plays of it falls silent.
    pub fn drop_sound(&mut self, tab: Tab, id: u32) {
        if let Some(s) = self.sounds.remove(&(tab, id)) {
            if let Some(held) = self.bytes.get_mut(&tab) {
                *held = held.saturating_sub(s.pcm.len() * 2);
            }
        }
        self.opened.remove(&(tab, id));
        if let Some(stage) = self.stages.get_mut(&tab) {
            stage.drop_sound(id);
        }
        self.cut(|v| v.tab == tab && v.sound == id);
    }

    /// `tab` plays sound `id` once from its start (`snd_play`,
    /// SPEC-F.2.4), the strengths and the pitch in thousandths. True when
    /// it sounds now. A tab that is not the one heard plays nothing
    /// (SPEC-F.2.6), and numbers a runtime would not have passed on play
    /// nothing either.
    pub fn play(&mut self, tab: Tab, id: u32, left: i32, right: i32, pitch: i32) -> bool {
        use vy_abi::snd::{MAX_GAIN, MAX_PITCH, MIN_PITCH};
        if self.audible != Some(tab)
            || !(0..=MAX_GAIN).contains(&left)
            || !(0..=MAX_GAIN).contains(&right)
            || !(MIN_PITCH..=MAX_PITCH).contains(&pitch)
        {
            return false;
        }
        let Some((rate, pcm)) = self.sounds.get(&(tab, id)).map(|s| (s.rate, s.pcm.clone())) else {
            return false;
        };
        // The 33rd silences the one that has sounded longest.
        if self.plays(tab) >= VOICES {
            if let Some(oldest) = self
                .voices
                .iter()
                .filter(|v| v.tab == tab)
                .map(|v| v.born)
                .min()
            {
                self.cut(|v| v.born == oldest);
            }
        }
        // After silence nothing is turned down for what was loud before.
        if !self.busy() {
            self.turn_up();
            self.last = Limiter::new();
        }
        self.clock += 1;
        let step = (u64::from(rate) << 32) / u64::from(RATE) * pitch as u64 / 1000;
        self.voices.push(Voice {
            tab,
            sound: id,
            pcm,
            pos: 0,
            step,
            seen: 0,
            // At most 1 000: tried above.
            left: left as i16,
            right: right as i16,
            born: self.clock,
            gives: Yield::new(),
            to: 1.0,
            new: true,
        });
        true
    }

    /// Nothing is turned down any more.
    fn turn_up(&mut self) {
        self.limiter = Limiter::new();
        self.ceiling = Ceiling::new(MOST as f32);
        self.look = LOOK;
        self.gone = 0.0;
        for v in &mut self.voices {
            v.gives.begin(0.0);
            v.to = 1.0;
            v.seen = v.pos;
        }
        let (mono, volume) = self.goes_to();
        self.out.go(mono, volume);
    }

    /// What the user has said is to be done to what is heard now.
    fn goes_to(&self) -> (bool, i32) {
        let volume = self.audible.map_or(100, |tab| self.volume(tab));
        (
            self.listening() == Listening::Mono,
            i32::from(volume) * 1024,
        )
    }

    /// What of a full sound is heard now, of [`Limiter::ONE`].
    fn leaves(&self) -> i64 {
        self.limiter.gain * i64::from(self.out.volume) / i64::from(Out::ALL)
    }

    /// Everything `tab` plays falls silent, and does not go on later
    /// (SPEC-F.2.6): the tab was hidden, its window lost the focus, or
    /// its page stopped.
    pub fn silence(&mut self, tab: Tab) {
        self.cut(|v| v.tab == tab);
    }

    /// `tab`'s page is gone (left, reloaded, closed): its sounds too.
    pub fn forget(&mut self, tab: Tab) {
        self.silence(tab);
        self.sounds.retain(|(t, _), _| *t != tab);
        self.opened.retain(|(t, _), _| *t != tab);
        self.bytes.remove(&tab);
        self.files.remove(&tab);
        let gain = self.leaves() as f32 / Limiter::ONE as f32;
        if let Some(mut stage) = self.stages.remove(&tab) {
            stage.set_on(false, gain);
            // A page loaded again and again leaves no more than this.
            if !stage.is_over() && self.ending.len() < 4 {
                self.ending.push(stage);
            }
        }
    }

    /// The tab that is shown in a window with the focus, or none. What
    /// any other tab plays falls silent. True when it was another.
    pub fn set_audible(&mut self, tab: Option<Tab>) -> bool {
        let other = self.audible != tab;
        if other {
            // What was cut off and has not faded while no mix was taken
            // is not heard now.
            if self.voices.is_empty() {
                (self.fade, self.past) = Default::default();
            }
            self.audible = tab;
            self.cut(|v| Some(v.tab) != tab);
            // The other tab is heard as loud as it is: what the last one
            // was turned down stays with what is left of that one.
            self.tell_stages();
            self.fade.turn(self.leaves());
            let left = std::mem::take(&mut self.fade).0;
            for (at, more) in self.past.0.iter_mut().zip(left) {
                *at = (*at + more).clamp(LEAST, MOST);
            }
            self.turn_up();
        }
        other
    }

    /// The user silences `tab` or lets it sound again (SPEC-F.2.8). What
    /// a silenced tab plays goes on unheard, so that its page is told
    /// nothing by it.
    pub fn set_muted(&mut self, tab: Tab, muted: bool) {
        if muted {
            if self.muted.insert(tab) {
                // Heard no longer, though it goes on: what was heard of
                // it fades as if it had been cut.
                for v in self.voices.iter_mut().filter(|v| v.tab == tab) {
                    let at = v.pos;
                    self.fade.cut(v, LOOK - self.look);
                    v.pos = at;
                }
            }
        } else {
            self.muted.remove(&tab);
        }
        self.tell_stages();
    }

    /// Whether the user has silenced `tab`.
    pub fn muted(&self, tab: Tab) -> bool {
        self.muted.contains(&tab)
    }

    /// Whether anything of `tab` plays now, heard or silenced: the mark
    /// in the client's surface (SPEC-F.2.8).
    pub fn sounding(&mut self, tab: Tab) -> bool {
        self.voices.iter().any(|v| v.tab == tab)
            || self.stages.get_mut(&tab).is_some_and(Stage::sounding)
    }

    /// Whether `tab` has a list in which anything plays or waits to: it
    /// may begin to sound though its page does nothing.
    pub fn going(&mut self, tab: Tab) -> bool {
        self.stages.get_mut(&tab).is_some_and(Stage::is_going)
    }

    /// How many plays of `tab` sound now, heard or silenced.
    pub fn plays(&self, tab: Tab) -> usize {
        self.voices.iter().filter(|v| v.tab == tab).count()
    }

    /// Whether taking the mix gives anything of `tab` now: something of
    /// it plays, or what was cut off of it is not yet silent.
    pub fn in_mix(&mut self, tab: Tab) -> bool {
        self.sounding(tab) || (self.audible == Some(tab) && self.busy())
    }

    /// How many sounds of `tab` are kept, and their bytes.
    pub fn held(&self, tab: Tab) -> (usize, usize) {
        (
            self.sounds.keys().filter(|(t, _)| *t == tab).count()
                + self.opened.keys().filter(|(t, _)| *t == tab).count(),
            self.bytes.get(&tab).copied().unwrap_or(0),
        )
    }

    /// Whether the mix has anything in it: something plays, of any tab,
    /// or what was cut off is not yet silent. A list that goes on unheard
    /// is not in the mix.
    pub fn busy(&self) -> bool {
        !self.voices.is_empty()
            || !self.fade.is_over()
            || !self.past.is_over()
            || self.stages.values().chain(&self.ending).any(Stage::busy)
    }

    /// The user hears `percent` of `tab`, at most all of it
    /// (SPEC-11.3.6). Its page is told nothing.
    pub fn set_volume(&mut self, tab: Tab, percent: u8) {
        if percent >= 100 {
            self.volumes.remove(&tab);
        } else {
            self.volumes.insert(tab, percent);
        }
    }

    /// How much of `tab` the user hears, in hundredths.
    pub fn volume(&self, tab: Tab) -> u8 {
        self.volumes.get(&tab).copied().unwrap_or(100)
    }

    /// Whether how the user listens is what they have said, and not what
    /// the system says or what is usual.
    pub fn is_chosen(&self) -> bool {
        self.chosen.is_some() || self.device == Listening::Headphones
    }

    /// Whether anything of `tab`'s list has a place: where it is heard
    /// depends on how the user listens.
    pub fn has_places(&self, tab: Tab) -> bool {
        self.stages.get(&tab).is_some_and(Stage::has_places)
    }

    /// Let `frames` of the mix go by unheard: what plays goes on and
    /// ends as if it were heard (SPEC-F.2.8).
    pub fn skip(&mut self, frames: u64) {
        for v in &mut self.voices {
            v.pass(frames);
        }
        self.voices.retain(|v| !v.ended());
        for _ in 0..frames.min(Fade::FRAMES) {
            if self.fade.is_over() && self.past.is_over() {
                break;
            }
            self.fade.next();
            self.past.next();
        }
        self.ending.clear();
        for stage in self.stages.values_mut() {
            stage.skip(frames);
        }
        self.turn_up();
        self.last = Limiter::new();
    }

    /// The next `out.len() / 2` frames of the mix, left and right in
    /// turn. A sound is read through a filter when its rate is not the
    /// mix's ([`kernel`]); one play at full strength is the client's own
    /// loudness, and the sum is held to that ([`Limiter`], SPEC-11.3.6).
    pub fn mix(&mut self, out: &mut [i16]) {
        self.taken += out.len() as u64 / 2;
        let mut out = out;
        while !out.is_empty() {
            // Never past a look, so that the mix is the same in however
            // many pieces it is taken.
            let n = (out.len() / 2).min(self.look);
            let (part, rest) = out.split_at_mut(2 * n);
            self.mix_part(part);
            out = rest;
        }
    }

    fn mix_part(&mut self, out: &mut [i16]) {
        let frames = out.len() / 2;
        // A list that is heard goes in blocks also while it is silent, so
        // that what begins later begins as it is.
        if !self.busy() && !self.stages.values().any(Stage::is_live) {
            out.fill(0);
            for stage in self.stages.values_mut() {
                stage.skip(frames as u64);
            }
            return;
        }
        let (mut left, mut right) = ([0i32; LOOK], [0i32; LOOK]);
        let mut one = [0i16; LOOK];
        let (phase, ceiling) = (LOOK - self.look, self.ceiling.at());
        for v in &mut self.voices {
            // What is not heard goes by without being worked out.
            if self.muted.contains(&v.tab) || (v.left, v.right) == (0, 0) {
                v.pass(frames as u64);
                continue;
            }
            if v.new && ceiling < f32::INFINITY {
                v.look(ceiling);
            }
            v.new = false;
            v.read(&mut one[..frames]);
            if v.gives.gain == 1.0 && v.to == 1.0 {
                add(&mut left[..frames], &one[..frames], v.left);
                add(&mut right[..frames], &one[..frames], v.right);
                continue;
            }
            for (n, one) in one[..frames].iter().enumerate() {
                let gain = v.gain(phase + n + 1);
                left[n] += given(i32::from(*one) * i32::from(v.left), gain);
                right[n] += given(i32::from(*one) * i32::from(v.right), gain);
            }
        }
        let none = self.ceiling.is_none();
        self.voices.retain(|v| {
            let goes = v.ended();
            if goes && !self.muted.contains(&v.tab) {
                self.gone = self.gone.max(v.heard(none));
            }
            !goes
        });
        if !self.fade.is_over() {
            for (l, r) in left[..frames].iter_mut().zip(&mut right[..frames]) {
                let now = self.fade.next();
                *l += now[0];
                *r += now[1];
            }
        }
        // Whole numbers that do not overflow: in any order the same sum.
        let mut beside = [[0i32; LOOK]; 2];
        let mut leaves = !self.past.is_over();
        for stage in self.stages.values_mut().chain(&mut self.ending) {
            let [l, r] = if stage.is_on() {
                [&mut left, &mut right]
            } else {
                leaves |= stage.is_live();
                beside.each_mut()
            };
            stage.mix(&mut l[..frames], &mut r[..frames], ceiling);
        }
        self.ending.retain(|s| !s.is_over());
        let (mono, volume) = self.goes_to();
        leaves |= self.last.gain != Limiter::ONE;
        for (n, o) in out.chunks_exact_mut(2).enumerate() {
            self.out.next(mono, volume);
            let s = self.limiter.take(self.out.sides([left[n], right[n]]));
            let mut s = self.out.volume(s);
            if leaves {
                let past = self.past.next();
                let more = self.out.sides([0, 1].map(|k| beside[k][n] + past[k]));
                s = self.last.take([s[0] + more[0], s[1] + more[1]]);
            }
            o[0] = (s[0] / (1000 * MASTER)) as i16;
            o[1] = (s[1] / (1000 * MASTER)) as i16;
        }
        self.look -= frames;
        if self.look == 0 {
            self.look_at_the_sum();
        }
    }

    /// A look has gone by: the loudest give way when the sum was over.
    fn look_at_the_sum(&mut self) {
        self.look = LOOK;
        let sum = std::mem::take(&mut self.limiter.most);
        for v in &mut self.voices {
            v.gives.gain = v.to;
        }
        let from_lists = self
            .stages
            .values_mut()
            .filter(|s| s.is_on())
            .fold(0.0, |most: f32, s| most.max(s.loudest()));
        let none = self.ceiling.is_none();
        // What ended before the look did was in the sum too.
        let mut loudest = std::mem::take(&mut self.gone).max(from_lists * 1000.0);
        if none && sum <= MOST {
            self.voices.iter_mut().for_each(|v| v.seen = v.pos);
            return;
        }
        for v in &mut self.voices {
            if none {
                // It was not looked at while there was no ceiling.
                v.gives.begin(v.heard(true));
            }
            if Some(v.tab) == self.audible && !self.muted.contains(&v.tab) {
                loudest = loudest.max(v.gives.heard());
            }
        }
        let was = self.ceiling.at();
        self.ceiling.look(sum as f32, loudest);
        self.limiter.holds = if self.ceiling.is_none() {
            Limiter::HOLD
        } else {
            LOOK as u32
        };
        if self.ceiling.at() < was {
            self.limiter.handing = 2 * LOOK as u32;
        }
        for v in &mut self.voices {
            v.look(self.ceiling.at());
            v.seen = v.pos;
        }
    }
}

/// `one` as much as `gain` leaves of it.
fn given(one: i32, gain: f32) -> i32 {
    if gain == 1.0 {
        one
    } else {
        (one as f32 * gain) as i32
    }
}

/// `one` at `strength` thousandths, into a side of the sum. Both are 16
/// bits, and are multiplied as that: a processor does eight at a time.
fn add(side: &mut [i32], one: &[i16], strength: i16) {
    for (s, o) in side.iter_mut().zip(one) {
        *s += i32::from(*o) * i32::from(strength);
    }
}

/// The mixer and the thread that feeds the machine's output from it. The
/// output is opened when something is to be heard, closed when nothing
/// has been for a while, and not opened at all where nothing ever is (a
/// test, a client without a window).
pub struct Audio {
    mixer: Arc<Mutex<Mixer>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// True from when an output is asked for until its thread has let
    /// go of it: while it is, the thread takes the mix.
    running: Arc<AtomicBool>,
    /// The thread that last had the output ended because there was none
    /// or it failed.
    failed: Arc<AtomicBool>,
    /// When the output was last asked for, and how long to wait from
    /// then before asking again.
    tried: Option<Instant>,
    wait: Duration,
    /// What the log was last told (`SAID_OPEN`, `SAID_NONE`).
    said: Arc<AtomicU8>,
    /// False in clients that must stay silent whatever they are sent.
    device: bool,
    /// The client's clock when the mix was last let go by unheard.
    clock_ms: Option<i64>,
    /// How much of the mix an output had taken ([`Mixer::taken`]), and
    /// the client's clock when that was last more than before.
    taken: (u64, i64),
}

impl Audio {
    /// With `device` false nothing is ever opened: the same answers and
    /// no sound.
    pub fn new(device: bool) -> Audio {
        Audio {
            mixer: Arc::new(Mutex::new(Mixer::new())),
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
            running: Arc::new(AtomicBool::new(false)),
            failed: Arc::new(AtomicBool::new(false)),
            tried: None,
            wait: Duration::ZERO,
            said: Arc::new(AtomicU8::new(0)),
            device,
            clock_ms: None,
            taken: (0, 0),
        }
    }

    /// The mixer, to tell it things.
    pub fn with<R>(&self, f: impl FnOnce(&mut Mixer) -> R) -> R {
        let mut m = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut m)
    }

    /// The client's clock is `now_ms`. Where no output takes the mix (no
    /// device, none that opens, a system without one) the time since
    /// the last call goes by for it here, so that a play ends when its
    /// sound does whether or not anything is heard (SPEC-F.2.8).
    pub fn run_to(&mut self, now_ms: i64) {
        let since = self
            .clock_ms
            .map_or(0, |was| (now_ms - was).clamp(0, LONGEST_MS));
        self.clock_ms = Some(now_ms);
        if self.running.load(Ordering::Relaxed) {
            let taken = self.with(|m| m.taken);
            if self.taken.0 != taken {
                self.taken = (taken, now_ms);
            } else if now_ms - self.taken.1 >= STALLED_MS {
                // It is open and takes nothing, and says nothing of it:
                // until it does again the clock takes the mix.
                self.with(|m| m.skip(since as u64 * u64::from(RATE) / 1000));
            }
            return;
        }
        // An output that closed just as something began to play.
        if self.with(|m| m.busy()) {
            self.open();
        }
        if since > 0 && !self.running.load(Ordering::Relaxed) {
            self.with(|m| m.skip(since as u64 * u64::from(RATE) / 1000));
        }
    }

    /// `tab` plays these, each a sound, its strength left and right and
    /// its pitch (see [`Mixer::play`]). No mix is taken in between, so they
    /// begin together (SPEC-11.3.6). The output is opened if nothing has
    /// it open. True when any of them sounds now.
    pub fn play(&mut self, tab: Tab, plays: &[(u32, [i32; 3])]) -> bool {
        let sounds = self.with(|m| {
            plays
                .iter()
                .filter(|(id, [left, right, pitch])| m.play(tab, *id, *left, *right, *pitch))
                .count()
                > 0
        });
        if sounds {
            self.open();
        }
        sounds
    }

    /// `tab`'s sound list is `bytes` from now ([`Mixer::scene`]), and the
    /// output is opened when there is something to hear. False when they
    /// are no list.
    pub fn scene(&mut self, tab: Tab, bytes: &[u8]) -> bool {
        let (taken, busy) = self.with(|m| (m.scene(tab, bytes), m.busy()));
        if busy {
            self.open();
        }
        taken
    }

    /// Ask for the output, unless a thread has it, this client has none,
    /// or it failed too recently.
    fn open(&mut self) {
        if !self.device || self.running.load(Ordering::Relaxed) {
            return;
        }
        if let Some(old) = self.thread.take() {
            // It has let go of its output and ends.
            let _ = old.join();
            self.wait = wait_after(self.wait, self.failed.swap(false, Ordering::Relaxed));
        }
        if self.tried.is_some_and(|at| at.elapsed() < self.wait) {
            return;
        }
        self.tried = Some(Instant::now());
        self.taken = (self.with(|m| m.taken), self.clock_ms.unwrap_or(0));
        self.running.store(true, Ordering::Relaxed);
        let (mixer, stop) = (self.mixer.clone(), self.stop.clone());
        let (running, failed, said) =
            (self.running.clone(), self.failed.clone(), self.said.clone());
        self.thread = std::thread::Builder::new()
            .name("vy-audio".into())
            .spawn(move || {
                // However the thread ends, the output is no longer its.
                let mut ended = Ended {
                    running,
                    failed,
                    ok: false,
                };
                // What became of the output, for the client's log: a
                // line when one opens and a line when there is none, and
                // neither twice in a row.
                let result = output::run(&mixer, &stop, &mut || {
                    if said.swap(SAID_OPEN, Ordering::Relaxed) != SAID_OPEN {
                        eprintln!("vy-shell: sound output open: {RATE} Hz, 2 channels, 16 bits");
                    }
                });
                match result {
                    Ok(()) => ended.ok = true,
                    Err(why) => {
                        if said.swap(SAID_NONE, Ordering::Relaxed) != SAID_NONE {
                            eprintln!("vy-shell: no sound output: {why}");
                        }
                    }
                }
            })
            .ok();
        if self.thread.is_none() {
            self.running.store(false, Ordering::Relaxed);
        }
    }
}

/// What the output's thread leaves behind when it ends, however it
/// ends: nothing has the output any more, and unless the output was
/// closed in good order it failed. A thread that fell (a write to a log
/// that is gone, say) is so one whose output failed, and not one that
/// has the output for good: the clock takes the mix again and a later
/// play asks for a new output (granskning 0051, U3).
struct Ended {
    running: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
    ok: bool,
}

impl Drop for Ended {
    fn drop(&mut self) {
        if !self.ok {
            self.failed.store(true, Ordering::Relaxed);
        }
        self.running.store(false, Ordering::Relaxed);
    }
}

/// An output that is open and has taken nothing of the mix for this long,
/// on the client's clock, stands still ([`Audio::run_to`]).
const STALLED_MS: i64 = 2_000;

/// The most time that goes by at once: a year. A list is where it would
/// have been however long nobody heard it (SPEC-M.3.7).
const LONGEST_MS: i64 = 365 * 86_400_000;

/// How long to wait before the output is asked for again, when the wait
/// before the last try was `wait` and that try ended with `failed`: not
/// at all after an output that was closed for being silent, five
/// seconds after one that failed, and twice as long for each failure in
/// a row, five minutes at most (SPEC-11.3.6).
fn wait_after(wait: Duration, failed: bool) -> Duration {
    if failed {
        (wait * 2).clamp(RETRY, RETRY_MOST)
    } else {
        Duration::ZERO
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // The thread sees `stop` within a block and closes its output.
        // One that stands in a device that takes nothing is left there:
        // the client is not kept from closing by its sound.
        let until = Instant::now() + Duration::from_millis(500);
        while self.running.load(Ordering::Relaxed) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        if let Some(t) = self.thread.take() {
            if !self.running.load(Ordering::Relaxed) {
                let _ = t.join();
            }
        }
    }
}

/// The next of the mix, as the samples a device takes; false when
/// nothing plays, and it is silence.
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn fill(mixer: &Mutex<Mixer>, out: &mut [i16]) -> bool {
    let mut m = mixer.lock().unwrap_or_else(|e| e.into_inner());
    let busy = m.busy();
    m.mix(out);
    busy
}

/// An output that has taken nothing for this long, in milliseconds, has
/// stopped: it is let go of, and asked for again later as one that failed.
#[cfg(any(windows, target_os = "macos"))]
const GONE_MS: u32 = 2_000;

#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod output;
#[cfg(windows)]
#[path = "wasapi.rs"]
mod output;

#[cfg(target_os = "linux")]
mod output {
    //! ALSA, opened at run time: five functions of `libasound.so.2`.
    use super::{fill, Mixer, BLOCK, IDLE_FRAMES, RATE};
    use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    type Open = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
    type SetParams =
        unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
    type Writei = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
    type Recover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
    type Close = unsafe extern "C" fn(*mut c_void) -> c_int;
    /// `snd_local_error_handler_t` and `snd_lib_error_set_local` of
    /// `<alsa/error.h>`. The handler's last argument is a `va_list`,
    /// which the Linux ABIs hand over as one pointer (an array on
    /// x86-64, a struct by reference on aarch64); it is not read.
    type Said = unsafe extern "C" fn(
        *const c_char,
        c_int,
        *const c_char,
        c_int,
        *const c_char,
        *mut c_void,
    );
    type SetLocal = unsafe extern "C" fn(Option<Said>) -> Option<Said>;

    /// What ALSA has to say about a device that does not open: nothing
    /// here. The client says it in one line of its own.
    unsafe extern "C" fn unsaid(
        _file: *const c_char,
        _line: c_int,
        _function: *const c_char,
        _err: c_int,
        _format: *const c_char,
        _args: *mut c_void,
    ) {
    }

    /// `SND_PCM_STREAM_PLAYBACK`, `SND_PCM_FORMAT_S16_LE` and
    /// `SND_PCM_ACCESS_RW_INTERLEAVED` of `<alsa/pcm.h>`.
    const PLAYBACK: c_int = 0;
    const S16_LE: c_int = 2;
    const INTERLEAVED: c_int = 3;
    /// What the device may hold, in microseconds.
    const LATENCY_US: c_uint = 40_000;

    /// Feed the device from the mix until `stop`, until nothing has
    /// played for a while (`Ok`), or until there is no device (`Err`,
    /// with why). `opened` is told once the device is open.
    pub fn run(
        mixer: &Mutex<Mixer>,
        stop: &AtomicBool,
        opened: &mut dyn FnMut(),
    ) -> Result<(), String> {
        // SAFETY: the name is a C string; a null handle is checked.
        let lib = unsafe { libc::dlopen(c"libasound.so.2".as_ptr(), libc::RTLD_NOW) };
        if lib.is_null() {
            return Err("libasound.so.2 is not there to be opened".into());
        }
        let sym = |name: &core::ffi::CStr| -> *mut c_void {
            // SAFETY: `lib` is an open library and the name a C string.
            unsafe { libc::dlsym(lib, name.as_ptr()) }
        };
        let (open, params, writei, recover, close) = (
            sym(c"snd_pcm_open"),
            sym(c"snd_pcm_set_params"),
            sym(c"snd_pcm_writei"),
            sym(c"snd_pcm_recover"),
            sym(c"snd_pcm_close"),
        );
        if [open, params, writei, recover, close]
            .iter()
            .any(|p| p.is_null())
        {
            return Err("libasound.so.2 lacks a function of ALSA's".into());
        }
        // SAFETY: each pointer is the address of the function of that
        // name in libasound, whose C signature is the type it is given
        // (`<alsa/pcm.h>`); the library stays open for the process.
        let (open, params, writei, recover, close): (Open, SetParams, Writei, Recover, Close) = unsafe {
            (
                core::mem::transmute::<*mut c_void, Open>(open),
                core::mem::transmute::<*mut c_void, SetParams>(params),
                core::mem::transmute::<*mut c_void, Writei>(writei),
                core::mem::transmute::<*mut c_void, Recover>(recover),
                core::mem::transmute::<*mut c_void, Close>(close),
            )
        };
        // ALSA writes several lines of its own on stderr when no device
        // opens. They are kept out for this thread, where the library
        // has the function for it.
        let local = sym(c"snd_lib_error_set_local");
        if !local.is_null() {
            // SAFETY: the address of `snd_lib_error_set_local`, whose C
            // signature is `SetLocal`; `unsaid` has the signature it
            // takes and lives for the process.
            unsafe {
                core::mem::transmute::<*mut c_void, SetLocal>(local)(Some(unsaid));
            }
        }
        let mut pcm: *mut c_void = core::ptr::null_mut();
        // SAFETY: `pcm` is written by the call; the name is a C string.
        let answer = unsafe { open(&mut pcm, c"default".as_ptr(), PLAYBACK, 0) };
        if answer < 0 || pcm.is_null() {
            return Err(format!("snd_pcm_open answered {answer}"));
        }
        // SAFETY: `pcm` is the handle just opened.
        let answer = unsafe { params(pcm, S16_LE, INTERLEAVED, 2, RATE, 1, LATENCY_US) };
        if answer < 0 {
            // SAFETY: as above.
            unsafe { close(pcm) };
            return Err(format!("snd_pcm_set_params answered {answer}"));
        }
        opened();
        let mut out = [0i16; BLOCK * 2];
        let mut silent = 0u32;
        while !stop.load(Ordering::Relaxed) && silent < IDLE_FRAMES {
            silent = if fill(mixer, &mut out) {
                0
            } else {
                silent + BLOCK as u32
            };
            let mut left = BLOCK;
            while left > 0 {
                let from = out[(BLOCK - left) * 2..].as_ptr().cast();
                // SAFETY: `from` points at `left` whole frames of `out`.
                let n = unsafe { writei(pcm, from, left as c_ulong) };
                if n < 0 {
                    // An underrun, or a suspend: carry on from here, or
                    // give up when the device is gone.
                    // SAFETY: `pcm` is open.
                    if unsafe { recover(pcm, n as c_int, 1) } < 0 {
                        // SAFETY: as above.
                        unsafe { close(pcm) };
                        return Err(format!("snd_pcm_writei answered {n}"));
                    }
                } else {
                    left -= (n as usize).min(left);
                }
            }
        }
        // SAFETY: `pcm` is open and not used after this.
        unsafe { close(pcm) };
        Ok(())
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod output {
    //! No output on this system yet: nothing is heard.
    use super::Mixer;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    /// There is none.
    pub fn run(
        _mixer: &Mutex<Mixer>,
        _stop: &AtomicBool,
        _opened: &mut dyn FnMut(),
    ) -> Result<(), String> {
        Err("this system has none yet".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-11.3.6 (granskning 0051, U3): a thread that falls with the
    /// output leaves it as one that failed: nothing has the output, so
    /// the clock takes the mix and a later play asks for a new one.
    #[test]
    fn spec_11_3_6_a_thread_that_falls_lets_go_of_the_output() {
        let running = Arc::new(AtomicBool::new(true));
        let failed = Arc::new(AtomicBool::new(false));
        for (falls, ok) in [(true, false), (false, false), (false, true)] {
            running.store(true, Ordering::Relaxed);
            failed.store(false, Ordering::Relaxed);
            let (r, f) = (running.clone(), failed.clone());
            let thread = std::thread::Builder::new()
                .spawn(move || {
                    let mut ended = Ended {
                        running: r,
                        failed: f,
                        ok: false,
                    };
                    if falls {
                        std::panic::resume_unwind(Box::new("the output's thread falls"));
                    }
                    ended.ok = ok;
                })
                .unwrap();
            assert_eq!(thread.join().is_err(), falls);
            assert!(!running.load(Ordering::Relaxed), "falls {falls}, ok {ok}");
            assert_eq!(
                failed.load(Ordering::Relaxed),
                !ok,
                "falls {falls}, ok {ok}"
            );
        }
    }

    /// SPEC-11.3.6: an output that did not open or that failed is asked
    /// for again no sooner than five seconds later, twice as long for
    /// each time in a row, five minutes at most; one that was closed for
    /// being silent is opened again at once, and a failure after it
    /// starts from five seconds.
    #[test]
    fn spec_11_3_6_an_output_that_fails_is_tried_less_and_less_often() {
        let s = Duration::from_secs;
        let mut wait = Duration::ZERO;
        let mut waits = Vec::new();
        for _ in 0..9 {
            wait = wait_after(wait, true);
            waits.push(wait.as_secs());
        }
        assert_eq!(waits, [5, 10, 20, 40, 80, 160, 300, 300, 300]);
        assert_eq!(wait_after(s(300), false), Duration::ZERO);
        assert_eq!(wait_after(Duration::ZERO, true), s(5));
        // Half a minute without a play closes an output.
        assert_eq!(IDLE_FRAMES, 30 * RATE);
    }

    /// SPEC-11.3.6, SPEC-F.2.8: with or without a sound device in the
    /// machine, a play that is let through sounds until its sound ends
    /// and then no longer. Where an output opens its thread takes the
    /// mix; where none does (this is so in CI) the client's clock does.
    /// Either way the client can be closed afterwards.
    #[test]
    fn spec_11_3_6_a_play_ends_with_or_without_an_output() {
        let mut a = Audio::new(true);
        a.with(|m| m.set_audible(Some(1)));
        assert!(a.with(|m| m.add(1, 1, 48_000, &tone(4_800, 0))));
        a.run_to(0);
        assert!(a.play(1, &[(1, [1000; 3])]));
        let began = Instant::now();
        let mut now = 0;
        while a.with(|m| m.sounding(1)) {
            assert!(began.elapsed() < Duration::from_secs(20), "0.1 s of sound");
            std::thread::sleep(Duration::from_millis(20));
            now += 20;
            a.run_to(now);
        }
        drop(a);
    }

    fn tone(n: usize, level: i16) -> Vec<u8> {
        (0..n).flat_map(|_| level.to_le_bytes()).collect()
    }

    /// Whether what was cut off at `level` goes from there to silence
    /// without a step, and is gone in 15 ms (SPEC-11.3.6).
    fn fades(m: &mut Mixer, level: i16) -> bool {
        let out = heard(m, 2 * RATE as usize / 100);
        let left: Vec<i16> = out.iter().step_by(2).copied().collect();
        let within = RATE as usize * 15 / 1000;
        left[0] == level
            && left
                .windows(2)
                .all(|w| w[1] <= w[0] && w[0] - w[1] <= level / 64 + 1)
            && left[within..].iter().all(|s| *s == 0)
    }

    fn heard(m: &mut Mixer, frames: usize) -> Vec<i16> {
        let mut out = vec![0i16; frames * 2];
        m.mix(&mut out);
        out
    }

    /// SPEC-F.2.9: what a tab process sends is tried again: a sound too
    /// long, of an odd length, at a rate out of range, an id twice, one
    /// sound too many or one byte too many are not kept; and a play of a
    /// sound that is not there, or with numbers out of range, plays
    /// nothing.
    #[test]
    fn spec_f_2_9_the_window_does_not_trust_the_tab() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        assert!(m.add(1, 1, 48_000, &tone(100, 1000)));
        assert!(!m.add(1, 1, 48_000, &tone(100, 1000)), "an id twice");
        assert!(!m.add(1, 0, 48_000, &tone(100, 1000)), "id 0");
        assert!(!m.add(1, 2, 48_000, &[1, 2, 3]), "an odd length");
        assert!(!m.add(1, 2, 48_000, &[]), "empty");
        assert!(!m.add(1, 2, 7_999, &tone(10, 1)), "too slow");
        assert!(!m.add(1, 2, 48_001, &tone(10, 1)), "too fast");
        let most = vy_abi::snd::MAX_SOUND_BYTES as usize;
        assert!(!m.add(1, 2, 48_000, &vec![0u8; most + 2]), "too long");
        assert_eq!(m.held(1), (1, 200));
        // The sum of a tab's sounds, and their number.
        for id in 2..=4 {
            assert!(m.add(1, id, 8_000, &vec![0u8; most]));
        }
        assert!(m.add(1, 5, 8_000, &vec![0u8; most - 200]), "to the byte");
        assert!(!m.add(1, 6, 8_000, &tone(1, 0)), "over the sum");
        assert_eq!(m.held(1).0, 5);
        // Another tab has its own quota.
        for id in 1..=vy_abi::snd::MAX_SOUNDS as u32 {
            assert!(m.add(2, id, 8_000, &tone(1, 0)));
        }
        assert!(!m.add(2, 1_000, 8_000, &tone(1, 0)), "one sound too many");
        // Plays.
        assert!(m.play(1, 1, 1000, 1000, 1000));
        assert!(!m.play(1, 77, 1000, 1000, 1000), "no such sound");
        assert!(!m.play(1, 1, 1001, 0, 1000), "too strong");
        assert!(!m.play(1, 1, -1, 0, 1000));
        assert!(!m.play(1, 1, 0, 0, 249), "too slow");
        assert!(!m.play(1, 1, 0, 0, 4001), "too fast");
        // A page that is gone leaves nothing.
        m.forget(1);
        assert_eq!(m.held(1), (0, 0));
        assert!(!m.sounding(1));
    }

    /// SPEC-F.2.6: only the tab shown in a window with the focus is
    /// heard; what plays falls silent when another tab is, or none, and
    /// does not go on when the tab is shown again. A dropped sound falls
    /// silent.
    #[test]
    fn spec_f_2_6_the_hidden_and_the_unfocused_are_silent() {
        let mut m = Mixer::new();
        assert!(m.add(1, 1, 48_000, &tone(48_000, 8_000)));
        assert!(m.add(2, 1, 48_000, &tone(48_000, 8_000)));
        // No tab is heard yet.
        assert!(!m.play(1, 1, 1000, 1000, 1000));
        m.set_audible(Some(1));
        assert!(m.play(1, 1, 1000, 1000, 1000));
        assert!(!m.play(2, 1, 1000, 1000, 1000), "a tab in the background");
        assert!(heard(&mut m, 100).iter().all(|s| *s == 4_000));
        // The window loses the focus.
        m.set_audible(None);
        assert!(!m.sounding(1));
        assert!(fades(&mut m, 4_000));
        // And has it again: what was cut does not go on.
        m.set_audible(Some(1));
        assert!(heard(&mut m, 100).iter().all(|s| *s == 0));
        // A drop silences what plays of the sound.
        assert!(m.play(1, 1, 1000, 1000, 1000));
        assert!(heard(&mut m, 100).iter().all(|s| *s == 4_000));
        m.drop_sound(1, 1);
        assert!(!m.sounding(1));
        assert!(fades(&mut m, 4_000));
        assert!(!m.play(1, 1, 1000, 1000, 1000), "the sound is gone");
    }

    /// SPEC-F.2.6: at most 32 plays sound at once for a tab; one more
    /// silences the one that has sounded longest.
    #[test]
    fn spec_f_2_6_the_oldest_gives_way() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        // The first sound is loud, the others silent: when the first play
        // gives way the mix falls silent.
        assert!(m.add(1, 1, 48_000, &tone(48_000, 20_000)));
        assert!(m.add(1, 2, 48_000, &tone(48_000, 0)));
        assert!(m.play(1, 1, 1000, 1000, 1000));
        for _ in 1..VOICES {
            assert!(m.play(1, 2, 1000, 1000, 1000));
        }
        assert!(heard(&mut m, 10).iter().all(|s| *s == 10_000));
        assert!(m.play(1, 2, 1000, 1000, 1000), "the 33rd");
        assert!(fades(&mut m, 10_000));
        assert_eq!(m.voices.len(), VOICES);
    }

    /// SPEC-11.3.6: the mix is half the device's swing for one play at
    /// full strength, keeps left and right apart, plays a sound at its own rate and at the pitch asked
    /// for, and is held to that half however much plays.
    #[test]
    fn spec_11_3_6_the_mix_stays_in_range() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        // At the mix's own rate a sound is what it is, sample by sample.
        let ramp: Vec<u8> = [0i16, 1000, 2000, 3000]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        assert!(m.add(1, 1, 48_000, &ramp));
        assert!(m.play(1, 1, 1000, 500, 1000));
        let out = heard(&mut m, 5);
        assert_eq!(out, [0, 0, 500, 250, 1000, 500, 1500, 750, 0, 0]);
        assert!(!m.sounding(1), "it ended");
        // Everything at once, as loud as it gets: held to what one play
        // at full strength is, not wrapped and not louder.
        assert!(m.add(1, 2, 48_000, &tone(480, i16::MAX)));
        assert!(m.add(1, 3, 48_000, &tone(480, i16::MIN)));
        for _ in 0..VOICES {
            assert!(m.play(1, 2, 1000, 1000, 1000));
        }
        let most = i16::MAX / 2;
        let near = |out: Vec<i16>, most: i16| {
            out.iter()
                .all(|s| (most / 2..=most).contains(s) || (most..=most / 2).contains(s))
        };
        assert!(near(heard(&mut m, 480), most));
        for _ in 0..VOICES {
            assert!(m.play(1, 3, 1000, 1000, 1000));
        }
        assert!(near(heard(&mut m, 480), i16::MIN / 2));
        // One play at full strength is half the swing.
        assert!(m.play(1, 2, 1000, 0, 1000));
        let out = heard(&mut m, 1);
        assert_eq!(out, [i16::MAX / 2, 0]);
    }

    /// SPEC-11.3.6: plays asked for right after one another begin on the
    /// same sample, whatever else takes the mix meanwhile.
    #[test]
    fn spec_11_3_6_plays_asked_for_together_begin_together() {
        let mut a = Audio::new(false);
        a.with(|m| {
            m.set_audible(Some(1));
            for id in 1..=8 {
                assert!(m.add(1, id, 48_000, &tone(48_000, 100)));
            }
        });
        let (mixer, stop) = (a.mixer.clone(), Arc::new(AtomicBool::new(false)));
        let ended = stop.clone();
        let device = std::thread::spawn(move || {
            while !ended.load(Ordering::Relaxed) {
                mixer.lock().unwrap().mix(&mut [0; 2]);
            }
        });
        // (Often, as another thread must come in between to be seen.)
        for _ in 0..4_000 {
            let run: Vec<_> = (0..32)
                .map(|k| 1 + k % 8)
                .map(|id| (id, [100, 100, 1000]))
                .collect();
            assert!(a.play(1, &run));
            a.with(|m| {
                assert_eq!(m.voices.len(), 32);
                assert!(m.voices.iter().all(|v| v.pos == m.voices[0].pos));
                m.voices.clear();
            });
        }
        stop.store(true, Ordering::Relaxed);
        device.join().unwrap();
    }

    /// SPEC-11.3.6: what is cut off a thousand times before any of the mix
    /// is taken is held within 32 bits, and gone in 15 ms like the rest.
    #[test]
    fn spec_11_3_6_much_that_is_cut_off_at_once_fades_all_the_same() {
        for level in [i16::MAX, i16::MIN] {
            let mut m = Mixer::new();
            m.set_audible(Some(1));
            for _ in 0..1_000 {
                assert!(m.add(1, 1, 48_000, &tone(100, level)));
                assert!(m.play(1, 1, 1000, 1000, 1000));
                m.drop_sound(1, 1);
            }
            let out = heard(&mut m, 2 * RATE as usize / 100);
            assert!(out[0] != 0);
            assert!(out.iter().all(|s| s.unsigned_abs() <= 16_384));
            assert!(out[2 * RATE as usize * 15 / 1000..].iter().all(|s| *s == 0));
            heard(&mut m, Fade::FRAMES as usize);
            assert!(!m.busy());
        }
    }

    /// SPEC-11.3.6: a tab is not turned down for what another was loud
    /// with just before: a sum that has room is not touched.
    #[test]
    fn spec_11_3_6_one_tab_is_not_turned_down_for_another() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        assert!(m.add(1, 1, 48_000, &tone(48_000, 30_000)));
        assert!(m.add(2, 1, 48_000, &tone(48_000, 2_000)));
        for _ in 0..32 {
            assert!(m.play(1, 1, 1000, 1000, 1000));
        }
        assert!(heard(&mut m, 480).iter().all(|s| *s <= 16_384));
        m.set_audible(Some(2));
        assert!(m.play(2, 1, 1000, 1000, 1000));
        let out = heard(&mut m, 1_440);
        // (With what is left of the first tab it does not quite have room.)
        assert!(out.iter().all(|s| (900..=16_384).contains(s)));
        assert!(out[1_440..].iter().all(|s| *s <= 1_000), "in 15 ms");
    }

    /// SPEC-F.2.8, SPEC-11.3.6: an output that is open and takes nothing,
    /// without a word of it, does not keep a play from ending.
    #[test]
    fn spec_11_3_6_an_output_that_stands_still_does_not_stop_the_clock() {
        let mut a = Audio::new(true);
        // One that has it, as `open` would leave it.
        a.running.store(true, Ordering::Relaxed);
        a.with(|m| {
            m.set_audible(Some(1));
            assert!(m.add(1, 1, 48_000, &tone(48_000, 100)));
        });
        a.run_to(0);
        assert!(a.play(1, &[(1, [1000; 3])]));
        let mut now = 0;
        // While it takes the mix the play is the output's to end.
        while now < 5_000 {
            now += 100;
            a.with(|m| m.mix(&mut [0; 2]));
            a.run_to(now);
        }
        assert!(a.with(|m| m.sounding(1)));
        // Then it stands still.
        while now < 5_000 + 2_800 {
            now += 100;
            a.run_to(now);
            assert!(a.with(|m| m.sounding(1)));
        }
        a.run_to(now + 200);
        assert!(!a.with(|m| m.sounding(1)));
        a.running.store(false, Ordering::Relaxed);
    }

    /// SPEC-F.2.8: a tab the user has silenced adds nothing to the mix,
    /// and everything else is the same for it: its plays begin, count,
    /// take their time and end, so that its page is told nothing.
    #[test]
    fn spec_f_2_8_a_silenced_tab_plays_unheard() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        assert!(m.add(1, 1, 48_000, &tone(100, 8_000)));
        m.set_muted(1, true);
        assert!(m.play(1, 1, 1000, 1000, 1000), "the same answer");
        assert!(m.sounding(1));
        assert!(heard(&mut m, 60).iter().all(|s| *s == 0));
        assert!(m.sounding(1));
        // Let sound again: the rest of it is heard.
        m.set_muted(1, false);
        let out = heard(&mut m, 60);
        assert!(out[..80].iter().all(|s| *s == 4_000));
        assert!(out[80..].iter().all(|s| *s == 0));
        assert!(!m.sounding(1));
        // Silenced while it sounds: it goes on, and what was heard fades.
        assert!(m.add(1, 2, 48_000, &tone(48_000, 8_000)));
        assert!(m.play(1, 2, 1000, 1000, 1000));
        assert!(heard(&mut m, 60).iter().all(|s| *s == 4_000));
        m.set_muted(1, true);
        assert!(fades(&mut m, 4_000));
        assert!(m.sounding(1));
    }

    /// Without a device the same answers and no thread.
    #[test]
    fn spec_f_2_7_no_device_answers_the_same() {
        let mut a = Audio::new(false);
        a.with(|m| {
            m.set_audible(Some(1));
            assert!(m.add(1, 1, 48_000, &tone(10, 1)));
        });
        assert!(a.play(1, &[(1, [1000; 3])]));
        assert!(a.thread.is_none());
        assert!(a.with(|m| m.sounding(1)));
    }

    /// A tone of `hz` at `rate`, `level` at its most.
    fn sine(n: usize, rate: u32, hz: f64, level: f64) -> Vec<u8> {
        (0..n)
            .map(|i| level * (std::f64::consts::TAU * hz * i as f64 / f64::from(rate)).sin())
            .flat_map(|v| (v.round() as i16).to_le_bytes())
            .collect()
    }

    /// How much of `out`'s left side is not a tone of `hz`, in dB under
    /// that tone: what is left when the best fit of it is taken away.
    fn beside(out: &[i16], hz: f64) -> f64 {
        let left: Vec<f64> = out.iter().step_by(2).map(|s| f64::from(*s)).collect();
        let turn = std::f64::consts::TAU * hz / f64::from(RATE);
        let wave = |i: usize| (turn * i as f64).sin_cos();
        let (mut ss, mut cc, mut sc, mut xs, mut xc) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (i, x) in left.iter().enumerate() {
            let (s, c) = wave(i);
            ss += s * s;
            cc += c * c;
            sc += s * c;
            xs += x * s;
            xc += x * c;
        }
        let det = ss * cc - sc * sc;
        let (a, b) = ((xs * cc - xc * sc) / det, (xc * ss - xs * sc) / det);
        let (mut rest, mut tone) = (0.0, 0.0);
        for (i, x) in left.iter().enumerate() {
            let (s, c) = wave(i);
            let fit = a * s + b * c;
            rest += (x - fit) * (x - fit);
            tone += fit * fit;
        }
        10.0 * (rest / tone).log10()
    }

    /// SPEC-11.3.6: a sound at another rate than the mix's is what it was
    /// recorded as. A tone at 24 000 or 44 100 samples a second comes out
    /// as that tone and next to nothing else (a straight line between the
    /// samples leaves 25 dB at 3 kHz), and what is too high for the mix
    /// when a sound goes faster is taken away, not folded back.
    #[test]
    fn spec_11_3_6_a_sound_at_another_rate_is_the_same_sound() {
        for (rate, hz, under) in [
            (24_000, 1_000.0, -65.0),
            (24_000, 3_000.0, -65.0),
            (24_000, 8_000.0, -60.0),
            (44_100, 3_000.0, -60.0),
            (44_100, 12_000.0, -55.0),
        ] {
            let mut m = Mixer::new();
            m.set_audible(Some(1));
            assert!(m.add(1, 1, rate, &sine(rate as usize, rate, hz, 24_000.0)));
            assert!(m.play(1, 1, 1000, 1000, 1000));
            let out = heard(&mut m, 24_000);
            let left = beside(&out[2_000..], hz);
            assert!(left < under, "{hz} Hz at {rate}: {left:.0} dB beside it");
        }
        // 20 kHz played twice as fast is 40 kHz, which the mix cannot
        // hold: it is gone, and not 8 kHz.
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        assert!(m.add(1, 1, 48_000, &sine(48_000, 48_000, 20_000.0, 24_000.0)));
        assert!(m.play(1, 1, 1000, 1000, 2000));
        let out = heard(&mut m, 10_000);
        let most = out[2_000..].iter().map(|s| s.abs()).max().unwrap();
        assert!(most < 120, "{most} of 12 000 is left");
    }

    /// SPEC-11.3.6: plays that together go over the client's own loudness
    /// are turned down and not cut flat: three loud tones stay three
    /// tones, the sum never passes the client's loudness, it is loud all
    /// the same, and it goes up again after. What stays under is not
    /// touched.
    #[test]
    fn spec_11_3_6_what_is_too_loud_is_turned_down_and_not_cut() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        assert!(m.add(1, 1, 48_000, &sine(120_000, 48_000, 200.0, 30_000.0)));
        for _ in 0..3 {
            assert!(m.play(1, 1, 1000, 1000, 1000));
        }
        let out = heard(&mut m, 48_000);
        let most = out.iter().map(|s| i32::from(*s).abs()).max().unwrap();
        assert!((16_000..=16_384).contains(&most), "{most}");
        // Cut flat, three times over is some -12 dB beside the tone.
        let left = beside(&out[4_800..], 200.0);
        assert!(left < -40.0, "{left:.0} dB beside it");
        // Two of the three end: a second later nothing is turned
        // down.
        m.voices.truncate(1);
        heard(&mut m, 48_000);
        let at = (m.voices[0].pos >> 32) as usize;
        let out = heard(&mut m, 480);
        let s = |i: usize| {
            i16::from_le_bytes(
                sine(at + 480, 48_000, 200.0, 30_000.0)[2 * i..][..2]
                    .try_into()
                    .unwrap(),
            )
        };
        for i in [0usize, 100, 479] {
            assert!((out[2 * i] - s(at + i) / 2).abs() <= 1);
        }
    }

    /// How much there is of a tone of `hz` in `out`'s left side.
    pub(crate) fn part(out: &[i16], hz: f64) -> f64 {
        let turn = std::f64::consts::TAU * hz / f64::from(RATE);
        let (mut a, mut b) = (0.0, 0.0);
        for (i, s) in out.iter().step_by(2).enumerate() {
            let (sin, cos) = (turn * i as f64).sin_cos();
            a += f64::from(*s) * sin;
            b += f64::from(*s) * cos;
        }
        a.hypot(b) * 4.0 / out.len() as f64
    }

    /// SPEC-11.3.6: when all together is too loud it is the loudest that
    /// gives way. Something quiet under six bangs is as strong as without
    /// them from 10 ms on, and the bangs are as loud as there is room for;
    /// when they are gone the mix is the same bits as if they had not been.
    #[test]
    fn spec_11_3_6_the_loudest_give_way() {
        let hear = |bangs: usize, list: bool| {
            let mut m = Mixer::new();
            m.set_audible(Some(1));
            assert!(m.add(1, 1, 48_000, &sine(96_000, 48_000, 3_000.0, 3_000.0)));
            assert!(m.add(1, 2, 48_000, &sine(9_600, 48_000, 100.0, 32_000.0)));
            assert!(m.play(1, 1, 1000, 1000, 1000));
            heard(&mut m, 4_800);
            if list {
                let mut bytes = vec![0u8; 40];
                bytes[20..24].copy_from_slice(&1.0f32.to_le_bytes());
                bytes[28..32].copy_from_slice(&1.0f32.to_le_bytes());
                for key in 1..=bangs as u32 {
                    let mut v = [0u8; vy_abi::scene::VOICE_BYTES];
                    v[..4].copy_from_slice(&key.to_le_bytes());
                    v[4] = 2;
                    v[32..34].copy_from_slice(&1000u16.to_le_bytes());
                    v[34..36].copy_from_slice(&1000u16.to_le_bytes());
                    bytes.extend(v);
                }
                assert!(m.scene(1, &bytes));
            } else {
                (0..bangs).for_each(|_| assert!(m.play(1, 2, 1000, 1000, 1000)));
            }
            heard(&mut m, 76_800)
        };
        let alone = hear(0, false);
        for list in [false, true] {
            let out = hear(6, list);
            assert!(out.iter().all(|s| s.unsigned_abs() <= 16_384));
            for at in [480, 960, 4_800] {
                let part = |of: &[i16]| part(&of[2 * at..2 * (at + 480)], 3_000.0);
                let left = part(&out) / part(&alone);
                assert!((0.8..1.1).contains(&left), "{list} at {at}: {left:.2}");
            }
            let most = |of: &[i16]| of.iter().map(|s| s.unsigned_abs()).max().unwrap();
            assert!(most(&out[2 * 1_200..2 * 2_400]) > 14_000);
            assert!(out[2 * 60_000..] == alone[2 * 60_000..]);
        }
    }

    /// SPEC-11.3.6: how much the user hears of a tab is that tab's, and
    /// both sides are the same for one who has said so; neither is heard
    /// as a jump.
    #[test]
    fn spec_11_3_6_the_user_turns_a_tab_down_and_hears_both_sides_alike() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        for tab in [1, 2] {
            assert!(m.add(tab, 1, 48_000, &tone(48_000, 10_000)));
        }
        assert!(m.play(1, 1, 1000, 0, 1000));
        assert_eq!(heard(&mut m, 1), [5_000, 0]);
        m.set_volume(1, 40);
        let out = heard(&mut m, 2_000);
        let left: Vec<i16> = out.iter().step_by(2).copied().collect();
        assert!(left.windows(2).all(|w| (0..=8).contains(&(w[0] - w[1]))));
        assert_eq!(out[3_998..], [2_000, 0]);
        m.choose_listening(Some(Listening::Mono));
        let out = heard(&mut m, 2_000);
        assert!(out[..2_000].chunks(2).all(|s| s[0] >= s[1]));
        assert_eq!(out[3_998..], [1_000, 1_000]);
        assert_eq!((m.volume(1), m.volume(2)), (40, 100));
        m.choose_listening(None);
        m.set_audible(Some(2));
        assert!(m.play(2, 1, 0, 1000, 1000));
        assert_eq!(heard(&mut m, 2_000)[3_998..], [0, 5_000]);
    }

    /// SPEC-11.3.6: the mix is the same however it is taken, in blocks of
    /// any size, and the same bits on every machine: plays at several
    /// rates and pitches, one cut off, more than there is room for.
    #[test]
    fn spec_11_3_6_the_mix_is_the_same_bits_however_it_is_taken() {
        let noise = |n: usize, mut x: u32| -> Vec<u8> {
            (0..n)
                .flat_map(|_| {
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    ((x >> 17) as i16).to_le_bytes()
                })
                .collect()
        };
        let taken = |blocks: &[usize]| -> Vec<i16> {
            let mut m = Mixer::new();
            m.set_audible(Some(1));
            assert!(m.add(1, 1, 24_000, &noise(9_000, 1)));
            assert!(m.add(1, 2, 44_100, &noise(20_000, 2)));
            assert!(m.add(1, 3, 48_000, &noise(20_000, 3)));
            for k in 0..40 {
                assert!(m.play(1, 1 + k % 3, 100 * (k as i32 % 9), 700, 700 + 40 * k as i32));
            }
            let mut out = Vec::new();
            let mut size = blocks.iter().cycle();
            for part in [3_000usize, 9_000] {
                let mut left = part;
                while left > 0 {
                    let n = (*size.next().unwrap()).min(left);
                    out.extend(heard(&mut m, n));
                    left -= n;
                }
                m.drop_sound(1, 3);
            }
            out
        };
        let whole = taken(&[12_000]);
        assert!(whole == taken(&[480]) && whole == taken(&[1, 7, 479, 1_000]));
        let h = whole.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, s| {
            (h ^ u64::from(*s as u16)).wrapping_mul(0x0000_0100_0000_01b3)
        });
        assert_eq!(h, 0x3d90_4570_1f79_5d07, "{h:#018x}");
    }

    // ---- granskning 0051 (docs/reviews/0051-abi-1.3-ljud.md) --------------

    /// SPEC-11.3.6, SPEC-F.2.4 (granskning 0051): the whole numbers of the
    /// mix hold at the edges. The longest sound there is (4 MiB) at the
    /// highest rate and pitch goes four samples a frame, exactly, and
    /// ends on the frame it should; at the lowest rate and pitch a sample
    /// lasts 24 frames, and the last one fades to nothing and not to
    /// what lies past the sound. No place in a sound comes near the end
    /// of 64 bits.
    #[test]
    fn review_0051_the_mix_holds_at_the_edges_of_length_rate_and_pitch() {
        let most = vy_abi::snd::MAX_SOUND_BYTES as usize;
        let n = most / 2;
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        assert!(m.add(1, 1, 48_000, &tone(n, i16::MIN)));
        assert!(m.add(1, 2, 8_000, &tone(n, i16::MAX)));

        // Fastest: 524 288 frames of the same level but where the filter
        // reads past the sound's ends, then nothing.
        assert!(m.play(1, 1, 1000, 1000, 4000));
        assert_eq!(m.voices[0].step, 4 << 32);
        assert!(((n as u64) << 32).checked_add(4 << 32).is_some());
        let frames = n / 4;
        let out = heard(&mut m, frames - 1);
        assert!(out[4..out.len() - 4].iter().all(|s| *s == i16::MIN / 2));
        assert!(m.sounding(1));
        assert!(heard(&mut m, 1)[0] < 0);
        assert!(!m.sounding(1), "the last sample was the last frame");
        assert_eq!(heard(&mut m, 1), [0, 0]);

        // Slowest: a 24th of a sample a frame, rounded down by less than
        // a part in a hundred million. From two samples before the end:
        // 49 frames that never leave the client's loudness and never go
        // the other way, and the play is over.
        assert!(m.play(1, 2, 1000, 1000, 250));
        let step = m.voices[0].step;
        assert!((1u64 << 32) / 24 - step <= 10, "{step}");
        m.voices[0].pos = ((n as u64) - 2) << 32;
        let out = heard(&mut m, 60);
        let left: Vec<i16> = out.iter().step_by(2).copied().collect();
        assert!(
            left[..49].iter().all(|s| (1..=i16::MAX / 2).contains(s)),
            "{left:?}"
        );
        assert!(left[49..].iter().all(|s| *s == 0), "{left:?}");
        assert!(!m.sounding(1));
        assert_eq!(m.voices.len(), 0);
    }

    /// SPEC-11.3.6, SPEC-F.2.4 (granskning 0051): a play takes the time
    /// its sound's length, rate and pitch say, to the frame, at every
    /// edge of rate and pitch: `n` samples at `rate` a second and `pitch`
    /// thousandths are `n * 48 000 000 / (rate * pitch)` frames of the
    /// mix, rounded up, or one more.
    #[test]
    fn review_0051_a_play_takes_the_time_its_rate_and_pitch_say() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        let mut id = 0;
        for rate in [8_000u32, 11_025, 22_050, 44_100, 48_000] {
            for n in [1usize, 2, 3, 100] {
                id += 1;
                assert!(m.add(1, id, rate, &tone(n, 1_000)));
                for pitch in [250, 251, 999, 1000, 1001, 3999, 4000] {
                    let exact = (n as u64 * 48_000_000).div_ceil(u64::from(rate) * pitch as u64);
                    assert!(m.play(1, id, 1000, 1000, pitch));
                    heard(&mut m, exact as usize - 1);
                    assert!(
                        m.sounding(1),
                        "{n} samples at {rate}, pitch {pitch}: over before frame {exact}"
                    );
                    heard(&mut m, 2);
                    assert!(
                        !m.sounding(1),
                        "{n} samples at {rate}, pitch {pitch}: not over after frame {}",
                        exact + 1
                    );
                }
            }
        }
    }

    /// SPEC-11.3.6 and `docs/reviews/hotanalys-ljud.md` (granskning 0051,
    /// fynd 4): the threat analysis answers "the loudest there is, in
    /// headphones" with a ceiling: the client keeps the sum "under its
    /// own loudness", which is half the device's full swing, so that 32
    /// plays at full strength "sound like one loud sound and not like
    /// 32". The mix holds one play to that, and the sum only to 16 bits:
    /// two plays at full strength are the device's full swing.
    #[test]
    fn review_0051_the_sum_is_held_to_the_clients_own_loudness() {
        let own = i32::from(i16::MAX) / MASTER;
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        assert!(m.add(1, 1, 48_000, &tone(480, i16::MAX)));
        for plays in [1, 2, VOICES] {
            for _ in 0..plays {
                assert!(m.play(1, 1, 1000, 1000, 1000));
            }
            let loudest = heard(&mut m, 480)
                .iter()
                .map(|s| i32::from(*s).abs())
                .max()
                .unwrap();
            assert!(
                loudest <= own,
                "{plays} plays at full strength reach {loudest} of 32767; the client's own loudness is {own}"
            );
        }
    }

    // ---- granskning 0051, uppföljning (9efd504) ---------------------------

    /// SPEC-F.2.8, SPEC-11.3.6 (granskning 0051, uppföljning): where no
    /// output takes the mix the clock does, and a play ends on the frame
    /// the mix would have ended it on, at every edge of rate and pitch,
    /// whether the time goes by at once or a frame at a time, and for a
    /// silenced tab as for any. In a client without a device the first
    /// reading of the clock lets nothing go by, a clock that goes
    /// backwards lets nothing go by, and a tenth of a second of sound
    /// is over after a tenth of a second and not before.
    #[test]
    fn review_0051_the_clock_ends_a_play_when_the_mix_would() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        let mut id = 0;
        for rate in [8_000u32, 22_050, 48_000] {
            for n in [1usize, 3, 100] {
                id += 1;
                assert!(m.add(1, id, rate, &tone(n, 1_000)));
                for pitch in [250, 1000, 4000] {
                    let exact = (n as u64 * 48_000_000).div_ceil(u64::from(rate) * pitch as u64);
                    let what = format!("{n} samples at {rate}, pitch {pitch}");
                    // At once.
                    assert!(m.play(1, id, 1000, 1000, pitch));
                    m.skip(exact - 1);
                    assert!(m.sounding(1), "{what}: over before frame {exact}");
                    m.skip(2);
                    assert!(!m.sounding(1), "{what}: not over after frame {}", exact + 1);
                    // A frame at a time, silenced.
                    m.set_muted(1, true);
                    assert!(m.play(1, id, 1000, 1000, pitch));
                    for _ in 1..exact {
                        m.skip(1);
                    }
                    assert!(m.sounding(1), "{what}, by the frame: over too soon");
                    m.skip(1);
                    m.skip(1);
                    assert!(!m.sounding(1), "{what}, by the frame: not over");
                    m.set_muted(1, false);
                }
            }
        }
        // Nothing playing: nothing happens, however long.
        m.skip(u64::MAX);
        assert!(!m.busy());

        // The client's clock, where there is no device.
        let mut a = Audio::new(false);
        a.with(|m| {
            m.set_audible(Some(1));
            assert!(m.add(1, 1, 48_000, &tone(4_800, 0)));
        });
        assert!(a.play(1, &[(1, [1000; 3])]));
        a.run_to(1_000_000);
        assert!(a.with(|m| m.sounding(1)), "the first reading is no time");
        a.run_to(999_000);
        a.run_to(999_050);
        assert!(a.with(|m| m.sounding(1)), "50 ms of 100");
        a.run_to(999_099);
        assert!(a.with(|m| m.sounding(1)), "99 ms of 100");
        a.run_to(999_101);
        assert!(!a.with(|m| m.sounding(1)), "101 ms of 100");
        assert!(a.thread.is_none(), "and no output was asked for");
    }

    /// SPEC-11.3.6 (granskning 0051, uppföljning): an output that does
    /// not open is not asked for at every play. On a machine without
    /// one, as in CI: the first play asks, and the client's log is told
    /// once that there is none; the next plays do not ask, and end by
    /// the clock; after the wait of five seconds one play asks again,
    /// and when that fails too the wait is ten. On a machine with an
    /// output there is nothing to try here, and the test ends.
    #[test]
    fn review_0051_an_output_that_does_not_open_is_asked_for_again_only_later() {
        let mut a = Audio::new(true);
        a.with(|m| {
            m.set_audible(Some(1));
            assert!(m.add(1, 1, 48_000, &tone(480, 0)));
        });
        a.run_to(0);
        // The thread that was asked for has let go, within ten seconds.
        let let_go = |a: &Audio| {
            let until = Instant::now() + Duration::from_secs(10);
            while a.running.load(Ordering::Relaxed) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            !a.running.load(Ordering::Relaxed)
        };
        assert!(a.play(1, &[(1, [1000; 3])]));
        assert!(a.thread.is_some(), "the first play asks for the output");
        if !let_go(&a) || !a.failed.load(Ordering::Relaxed) {
            return;
        }
        assert_eq!(a.said.load(Ordering::Relaxed), SAID_NONE);
        // The wait counts from the ask. On a loaded machine the output can
        // take longer than the wait to fail, and then the next play may ask
        // again; count it from now, as if the failure came at once.
        a.tried = Some(Instant::now());

        // At once after: not asked for, and what plays ends by the clock.
        assert!(a.play(1, &[(1, [1000; 3])]));
        assert!(a.thread.is_none() && !a.running.load(Ordering::Relaxed));
        assert_eq!(a.wait, RETRY);
        a.run_to(5);
        assert!(a.thread.is_none(), "nor by the clock while something plays");
        assert!(a.with(|m| m.sounding(1)));
        a.run_to(20);
        assert!(!a.with(|m| m.sounding(1)), "10 ms of sound, 20 ms on");

        // Six seconds after it was last asked for: asked for again.
        let Some(earlier) = a
            .tried
            .and_then(|at| at.checked_sub(Duration::from_secs(6)))
        else {
            return;
        };
        a.tried = Some(earlier);
        assert!(a.play(1, &[(1, [1000; 3])]));
        assert!(a.thread.is_some(), "asked for again after its wait");
        assert!(let_go(&a) && a.failed.load(Ordering::Relaxed));
        // And having failed twice in a row, not for ten seconds.
        assert!(a.play(1, &[(1, [1000; 3])]));
        assert!(a.thread.is_none());
        assert_eq!(a.wait, RETRY * 2);
        a.tried = a
            .tried
            .and_then(|at| at.checked_sub(Duration::from_secs(6)));
        assert!(a.play(1, &[(1, [1000; 3])]));
        assert!(a.thread.is_none(), "six seconds are not ten");
        assert_eq!(a.said.load(Ordering::Relaxed), SAID_NONE);
    }
}
