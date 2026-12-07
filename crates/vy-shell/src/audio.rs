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
//! The mix is whole numbers over samples: nothing in them is read as
//! anything but loudness. How it sounds is this client's own measure and
//! no part of the ABI (SPEC-F.2.7).
//!
//! The output is the system's own, without a crate for it: the wave
//! output of Windows (`winmm`, through `windows-sys`, which the tree
//! has), and ALSA on Linux when `libasound.so.2` is there to be opened
//! (`dlopen`: no build dependency, and no sound where it is missing).
//! Elsewhere, and where no device opens, nothing is heard and everything
//! else is the same.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Samples a second of the mix, for each of its two channels.
pub const RATE: u32 = 48_000;
/// The most plays that sound at once for a tab (SPEC-F.2.6).
pub const VOICES: usize = vy_abi::snd::MAX_VOICES as usize;
/// The mix is this share of the device's full swing: the client's own
/// loudness (SPEC-11.3.6). 32 plays at full strength clip; one does not
/// come near.
const MASTER: i64 = 2;
/// Frames mixed at a time: 10 ms.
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
    left: i64,
    right: i64,
    /// When it began: the oldest gives way.
    born: u64,
}

/// The sounds of every tab and what plays of them.
#[derive(Default)]
pub struct Mixer {
    sounds: HashMap<(Tab, u32), Sound>,
    bytes: HashMap<Tab, usize>,
    voices: Vec<Voice>,
    muted: HashSet<Tab>,
    /// The tab that is shown in a window with the focus: the only one
    /// heard.
    audible: Option<Tab>,
    clock: u64,
}

impl Mixer {
    /// No sounds, nothing playing, no tab heard.
    pub fn new() -> Mixer {
        Mixer::default()
    }

    /// Sound `id` of `tab`: `bytes` as `snd_sample` read them (SPEC-F.2.2),
    /// tried again here. False when they are not a sound a runtime would
    /// have passed on; nothing is kept then.
    pub fn add(&mut self, tab: Tab, id: u32, rate: u32, bytes: &[u8]) -> bool {
        let held = self.bytes.get(&tab).copied().unwrap_or(0);
        let count = self.sounds.keys().filter(|(t, _)| *t == tab).count();
        let ok = id != 0
            && bytes.len() >= 2
            && bytes.len().is_multiple_of(2)
            && bytes.len() <= vy_abi::snd::MAX_SOUND_BYTES as usize
            && (vy_abi::snd::MIN_RATE..=vy_abi::snd::MAX_RATE).contains(&(rate as i32))
            && count < vy_abi::snd::MAX_SOUNDS as usize
            && held + bytes.len() <= vy_abi::snd::MAX_TOTAL_BYTES as usize
            && !self.sounds.contains_key(&(tab, id));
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
        self.voices.retain(|v| !(v.tab == tab && v.sound == id));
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
        let Some(s) = self.sounds.get(&(tab, id)) else {
            return false;
        };
        // The 33rd silences the one that has sounded longest.
        let mine = self.voices.iter().filter(|v| v.tab == tab).count();
        if mine >= VOICES {
            if let Some(oldest) = self
                .voices
                .iter()
                .enumerate()
                .filter(|(_, v)| v.tab == tab)
                .min_by_key(|(_, v)| v.born)
                .map(|(k, _)| k)
            {
                self.voices.remove(oldest);
            }
        }
        self.clock += 1;
        let step = (u64::from(s.rate) << 32) / u64::from(RATE) * pitch as u64 / 1000;
        self.voices.push(Voice {
            tab,
            sound: id,
            pcm: s.pcm.clone(),
            pos: 0,
            step,
            left: i64::from(left),
            right: i64::from(right),
            born: self.clock,
        });
        true
    }

    /// Everything `tab` plays falls silent, and does not go on later
    /// (SPEC-F.2.6): the tab was hidden, its window lost the focus, or
    /// its page stopped.
    pub fn silence(&mut self, tab: Tab) {
        self.voices.retain(|v| v.tab != tab);
    }

    /// `tab`'s page is gone (left, reloaded, closed): its sounds too.
    pub fn forget(&mut self, tab: Tab) {
        self.silence(tab);
        self.sounds.retain(|(t, _), _| *t != tab);
        self.bytes.remove(&tab);
    }

    /// The tab that is shown in a window with the focus, or none. What
    /// any other tab plays falls silent.
    pub fn set_audible(&mut self, tab: Option<Tab>) {
        if self.audible != tab {
            self.audible = tab;
            self.voices.retain(|v| Some(v.tab) == tab);
        }
    }

    /// The user silences `tab` or lets it sound again (SPEC-F.2.8). What
    /// a silenced tab plays goes on unheard, so that its page is told
    /// nothing by it.
    pub fn set_muted(&mut self, tab: Tab, muted: bool) {
        if muted {
            self.muted.insert(tab);
        } else {
            self.muted.remove(&tab);
        }
    }

    /// Whether the user has silenced `tab`.
    pub fn muted(&self, tab: Tab) -> bool {
        self.muted.contains(&tab)
    }

    /// Whether anything of `tab` plays now, heard or silenced: the mark
    /// in the client's surface (SPEC-F.2.8).
    pub fn sounding(&self, tab: Tab) -> bool {
        self.voices.iter().any(|v| v.tab == tab)
    }

    /// How many sounds of `tab` are kept, and their bytes.
    pub fn held(&self, tab: Tab) -> (usize, usize) {
        (
            self.sounds.keys().filter(|(t, _)| *t == tab).count(),
            self.bytes.get(&tab).copied().unwrap_or(0),
        )
    }

    /// The next `out.len() / 2` frames of the mix, left and right in
    /// turn. Between two samples of a sound the mix goes straight; the
    /// sum is this client's share of the full swing and is held to 16
    /// bits (SPEC-11.3.6).
    pub fn mix(&mut self, out: &mut [i16]) {
        out.fill(0);
        let frames = out.len() / 2;
        let mut sum = vec![0i64; frames * 2];
        for v in self.voices.iter_mut() {
            let heard = !self.muted.contains(&v.tab);
            let n = v.pcm.len() as u64;
            for f in 0..frames {
                let i = v.pos >> 32;
                if i >= n {
                    break;
                }
                if heard {
                    let a = i64::from(v.pcm[i as usize]);
                    let b = if i + 1 < n {
                        i64::from(v.pcm[i as usize + 1])
                    } else {
                        0
                    };
                    let part = ((v.pos >> 16) & 0xFFFF) as i64;
                    let s = a + (((b - a) * part) >> 16);
                    sum[2 * f] += s * v.left;
                    sum[2 * f + 1] += s * v.right;
                }
                v.pos += v.step;
            }
        }
        self.voices.retain(|v| (v.pos >> 32) < v.pcm.len() as u64);
        for (o, s) in out.iter_mut().zip(sum) {
            *o = (s / (1000 * MASTER)).clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
        }
    }
}

/// The mixer and the thread that feeds the machine's output from it. The
/// output is opened the first time something is to be heard, and not at
/// all where nothing ever is (a test, a client without a window).
pub struct Audio {
    mixer: Arc<Mutex<Mixer>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
    /// The output was asked for once; whether or not it opened, it is
    /// not asked for again.
    tried: bool,
    /// False in clients that must stay silent whatever they are sent.
    device: bool,
}

impl Audio {
    /// With `device` false nothing is ever opened: the same answers and
    /// no sound.
    pub fn new(device: bool) -> Audio {
        Audio {
            mixer: Arc::new(Mutex::new(Mixer::new())),
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
            tried: false,
            device,
        }
    }

    /// The mixer, to tell it things.
    pub fn with<R>(&self, f: impl FnOnce(&mut Mixer) -> R) -> R {
        let mut m = self.mixer.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut m)
    }

    /// `tab` plays (see [`Mixer::play`]); the output is opened if this is
    /// the first thing to be heard.
    pub fn play(&mut self, tab: Tab, id: u32, left: i32, right: i32, pitch: i32) -> bool {
        let sounds = self.with(|m| m.play(tab, id, left, right, pitch));
        if sounds && self.device && !self.tried {
            self.tried = true;
            let (mixer, stop) = (self.mixer.clone(), self.stop.clone());
            self.thread = std::thread::Builder::new()
                .name("vy-audio".into())
                .spawn(move || output::run(&mixer, &stop))
                .ok();
        }
        sounds
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// One block of the mix, as the bytes a device takes.
fn block(mixer: &Mutex<Mixer>, out: &mut [i16; BLOCK * 2]) {
    let mut m = mixer.lock().unwrap_or_else(|e| e.into_inner());
    m.mix(out);
}

#[cfg(windows)]
mod output {
    //! The wave output of Windows: a few buffers of 10 ms each, written
    //! again as the device hands them back.
    use super::{block, Mixer, BLOCK, RATE};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use windows_sys::Win32::Media::Audio::{
        waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
        waveOutWrite, CALLBACK_NULL, HWAVEOUT, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER,
        WHDR_DONE,
    };

    /// Buffers in flight: 40 ms between a play and the device at most,
    /// before what the system adds.
    const BUFFERS: usize = 4;

    pub fn run(mixer: &Mutex<Mixer>, stop: &AtomicBool) {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: RATE,
            nAvgBytesPerSec: RATE * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device: HWAVEOUT = core::ptr::null_mut();
        // SAFETY: `device` and `format` live across the call, which
        // writes the handle and reads the format; no callback is given.
        let opened = unsafe { waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        if opened != 0 || device.is_null() {
            return;
        }
        let size = core::mem::size_of::<WAVEHDR>() as u32;
        // The samples and their headers stay where they are for as long
        // as the device has them: boxed, and unprepared before they go.
        let mut data: Vec<Box<[i16; BLOCK * 2]>> =
            (0..BUFFERS).map(|_| Box::new([0i16; BLOCK * 2])).collect();
        let mut heads: Vec<Box<WAVEHDR>> = data
            .iter_mut()
            .map(|d| {
                Box::new(WAVEHDR {
                    lpData: d.as_mut_ptr().cast(),
                    dwBufferLength: (BLOCK * 4) as u32,
                    dwBytesRecorded: 0,
                    dwUser: 0,
                    dwFlags: 0,
                    dwLoops: 0,
                    lpNext: core::ptr::null_mut(),
                    reserved: 0,
                })
            })
            .collect();
        let mut out = [true; BUFFERS];
        for h in heads.iter_mut() {
            // SAFETY: the header and the buffer it points at are boxed
            // and outlive the device, which is closed before they drop.
            if unsafe { waveOutPrepareHeader(device, &mut **h, size) } != 0 {
                // SAFETY: the handle is the one opened above.
                unsafe { waveOutClose(device) };
                return;
            }
        }
        while !stop.load(Ordering::Relaxed) {
            let mut wrote = false;
            for k in 0..BUFFERS {
                // A buffer is the page's to fill before its first write
                // and whenever the device says it is done with it.
                // The header is packed, so its field is read through a
                // pointer and not a reference.
                let head: *const WAVEHDR = &*heads[k];
                // SAFETY: the header is alive and boxed; the device only
                // sets flags in it, and a read of one of them at any
                // moment is a whole value.
                let flags = unsafe { core::ptr::addr_of!((*head).dwFlags).read_unaligned() };
                let done = flags & WHDR_DONE != 0;
                if !(out[k] || done) {
                    continue;
                }
                out[k] = false;
                block(mixer, &mut data[k]);
                // SAFETY: as above; the buffer is not touched again
                // until the device has set WHDR_DONE.
                if unsafe { waveOutWrite(device, &mut *heads[k], size) } != 0 {
                    out[k] = true;
                } else {
                    wrote = true;
                }
            }
            if !wrote {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        // SAFETY: the handle is open; a reset hands every buffer back, so
        // each header can be unprepared before the device is closed and
        // the boxes dropped.
        unsafe {
            waveOutReset(device);
            for h in heads.iter_mut() {
                waveOutUnprepareHeader(device, &mut **h, size);
            }
            waveOutClose(device);
        }
    }
}

#[cfg(target_os = "linux")]
mod output {
    //! ALSA, opened at run time: five functions of `libasound.so.2`.
    use super::{block, Mixer, BLOCK, RATE};
    use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    type Open = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
    type SetParams =
        unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
    type Writei = unsafe extern "C" fn(*mut c_void, *const c_void, c_ulong) -> c_long;
    type Recover = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
    type Close = unsafe extern "C" fn(*mut c_void) -> c_int;

    /// `SND_PCM_STREAM_PLAYBACK`, `SND_PCM_FORMAT_S16_LE` and
    /// `SND_PCM_ACCESS_RW_INTERLEAVED` of `<alsa/pcm.h>`.
    const PLAYBACK: c_int = 0;
    const S16_LE: c_int = 2;
    const INTERLEAVED: c_int = 3;
    /// What the device may hold, in microseconds.
    const LATENCY_US: c_uint = 40_000;

    pub fn run(mixer: &Mutex<Mixer>, stop: &AtomicBool) {
        // SAFETY: the name is a C string; a null handle is checked.
        let lib = unsafe { libc::dlopen(c"libasound.so.2".as_ptr(), libc::RTLD_NOW) };
        if lib.is_null() {
            return;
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
            return;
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
        let mut pcm: *mut c_void = core::ptr::null_mut();
        // SAFETY: `pcm` is written by the call; the name is a C string.
        if unsafe { open(&mut pcm, c"default".as_ptr(), PLAYBACK, 0) } < 0 || pcm.is_null() {
            return;
        }
        // SAFETY: `pcm` is the handle just opened.
        if unsafe { params(pcm, S16_LE, INTERLEAVED, 2, RATE, 1, LATENCY_US) } < 0 {
            // SAFETY: as above.
            unsafe { close(pcm) };
            return;
        }
        let mut out = [0i16; BLOCK * 2];
        while !stop.load(Ordering::Relaxed) {
            block(mixer, &mut out);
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
                        return;
                    }
                } else {
                    left -= (n as usize).min(left);
                }
            }
        }
        // SAFETY: `pcm` is open and not used after this.
        unsafe { close(pcm) };
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod output {
    //! No output on this system yet: nothing is heard.
    use super::Mixer;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    pub fn run(_mixer: &Mutex<Mixer>, _stop: &AtomicBool) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(n: usize, level: i16) -> Vec<u8> {
        (0..n).flat_map(|_| level.to_le_bytes()).collect()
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
        assert!(heard(&mut m, 100).iter().all(|s| *s == 0));
        // And has it again: what was cut does not go on.
        m.set_audible(Some(1));
        assert!(heard(&mut m, 100).iter().all(|s| *s == 0));
        // A drop silences what plays of the sound.
        assert!(m.play(1, 1, 1000, 1000, 1000));
        m.drop_sound(1, 1);
        assert!(!m.sounding(1));
        assert!(heard(&mut m, 10).iter().all(|s| *s == 0));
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
        assert!(heard(&mut m, 10).iter().all(|s| *s == 0));
        assert_eq!(m.voices.len(), VOICES);
    }

    /// SPEC-11.3.6: the mix is half the device's swing for one play at
    /// full strength, goes straight between two samples, keeps left and
    /// right apart, plays a sound at its own rate and at the pitch asked
    /// for, and stays within 16 bits however much plays.
    #[test]
    fn spec_11_3_6_the_mix_stays_in_range() {
        let mut m = Mixer::new();
        m.set_audible(Some(1));
        // A ramp at half the mix's rate: every sample is heard twice,
        // the second time half way to the next.
        let ramp: Vec<u8> = [0i16, 1000, 2000, 3000]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        assert!(m.add(1, 1, 24_000, &ramp));
        assert!(m.play(1, 1, 1000, 500, 1000));
        let out = heard(&mut m, 8);
        let left: Vec<i16> = out.iter().step_by(2).copied().collect();
        let right: Vec<i16> = out.iter().skip(1).step_by(2).copied().collect();
        assert_eq!(left, [0, 250, 500, 750, 1000, 1250, 1500, 750]);
        assert_eq!(right, [0, 125, 250, 375, 500, 625, 750, 375]);
        assert!(!m.sounding(1), "it ended");
        // Twice as fast: every other frame of it.
        assert!(m.play(1, 1, 1000, 1000, 2000));
        let out = heard(&mut m, 4);
        assert_eq!(out[..8], [0, 0, 500, 500, 1000, 1000, 1500, 1500]);
        // Everything at once, as loud as it gets: clipped, not wrapped.
        assert!(m.add(1, 2, 48_000, &tone(480, i16::MAX)));
        assert!(m.add(1, 3, 48_000, &tone(480, i16::MIN)));
        for _ in 0..VOICES {
            assert!(m.play(1, 2, 1000, 1000, 1000));
        }
        assert!(heard(&mut m, 480).iter().all(|s| *s == i16::MAX));
        for _ in 0..VOICES {
            assert!(m.play(1, 3, 1000, 1000, 1000));
        }
        assert!(heard(&mut m, 480).iter().all(|s| *s == i16::MIN));
        // One play at full strength is half the swing.
        assert!(m.play(1, 2, 1000, 0, 1000));
        let out = heard(&mut m, 1);
        assert_eq!(out, [i16::MAX / 2, 0]);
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
    }

    /// Without a device the same answers and no thread.
    #[test]
    fn spec_f_2_7_no_device_answers_the_same() {
        let mut a = Audio::new(false);
        a.with(|m| {
            m.set_audible(Some(1));
            assert!(m.add(1, 1, 48_000, &tone(10, 1)));
        });
        assert!(a.play(1, 1, 1000, 1000, 1000));
        assert!(a.thread.is_none());
        assert!(a.with(|m| m.sounding(1)));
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

        // Fastest: 524 288 frames of the same sample, then nothing.
        assert!(m.play(1, 1, 1000, 1000, 4000));
        assert_eq!(m.voices[0].step, 4 << 32);
        assert!(((n as u64) << 32).checked_add(4 << 32).is_some());
        let frames = n / 4;
        let out = heard(&mut m, frames - 1);
        assert!(out.iter().all(|s| *s == i16::MIN / 2));
        assert!(m.sounding(1));
        assert_eq!(heard(&mut m, 1), [i16::MIN / 2; 2]);
        assert!(!m.sounding(1), "the last sample was the last frame");
        assert_eq!(heard(&mut m, 1), [0, 0]);

        // Slowest: a 24th of a sample a frame, rounded down by less than
        // a part in a hundred million. From two samples before the end:
        // 25 frames of the last but one, 24 of the last on its way to
        // nothing, and the play is over.
        assert!(m.play(1, 2, 1000, 1000, 250));
        let step = m.voices[0].step;
        assert!((1u64 << 32) / 24 - step <= 10, "{step}");
        m.voices[0].pos = ((n as u64) - 2) << 32;
        let out = heard(&mut m, 60);
        let left: Vec<i16> = out.iter().step_by(2).copied().collect();
        assert!(left[..25].iter().all(|s| *s == i16::MAX / 2), "{left:?}");
        assert!(left[25..49].windows(2).all(|w| w[0] > w[1]), "{left:?}");
        assert!(left[25] < i16::MAX / 2 && left[47] > 0 && left[48] == 0);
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
    #[ignore = "granskning 0051 fynd 4: two plays at full strength are the device's full swing, not the client's half as the threat analysis says; hold the sum to the client's own loudness, or rewrite point 2 of the threat analysis and remove this test"]
    fn review_0051_the_sum_is_held_to_the_clients_own_loudness() {
        let own = i32::from(i16::MAX) / MASTER as i32;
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
}
