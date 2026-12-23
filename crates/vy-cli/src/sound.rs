//! `vy-cli sound`: what a page sounds like, without a sound device.
//!
//! A conformance case is run as `conformance` runs it, and what its page
//! asks of sound goes through the client's own mixer (`vy-audio`,
//! SPEC-11.3.6) by the headless clock. What comes out is what a user of
//! the client would have heard: it can be written to a file, and is
//! measured as broadcast and games measure sound (ITU-R BS.1770: how loud
//! it is all together, and its true peak, between the samples too).
//!
//! It is a tool for the one who makes a page, and no part of the client.

use crate::{drive_watching, RenderRequest};
use anyhow::Result;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use vy_abi::scene::{Scene, Voice};
use vy_runtime::Sound;
use vy_shell::audio::{Listening, Mixer, RATE};

/// The one page there is.
const TAB: u64 = 1;
/// After its last frame a page is heard until it is silent, or so long:
/// ten seconds.
const AFTER: usize = 10 * RATE as usize;

/// What was heard of a page.
pub struct Heard {
    /// Left and right in turn, [`RATE`] a second.
    pub pcm: Vec<i16>,
    /// Sounds the page made.
    pub sounds: usize,
    /// Bytes of them all.
    pub bytes: usize,
    /// Sound lists it was answered 0 for (`snd_scene`).
    pub lists: usize,
    /// Plays it was answered 0 for.
    pub plays: usize,
    /// The most plays that sounded at once.
    pub at_once: usize,
    /// The files the page opened and its lists, in words.
    pub score: String,
}

/// Run `req` and hear it,
/// as someone who listens so (SPEC-11.3.15).
pub fn hear(req: &RenderRequest<'_>, listening: Listening) -> Result<Heard> {
    let mut mixer = Mixer::new();
    mixer.choose_listening(Some(listening));
    mixer.set_audible(Some(TAB));
    let set_files = |mixer: &mut Mixer| {
        let files = req.resources.iter().map(|r| &r.bytes[..]);
        mixer.set_files(TAB, (1..).zip(files));
    };
    set_files(&mut mixer);
    let mut heard = Heard {
        pcm: Vec::new(),
        sounds: 0,
        bytes: 0,
        lists: 0,
        plays: 0,
        at_once: 0,
        score: String::new(),
    };
    // The voices of the page's last list, each as the score has it.
    let mut voices = BTreeMap::new();
    // Where the page's own clock began, and what it last said: a page that
    // is loaded anew has it from 0, and nothing of the one before.
    let (mut began, mut last) = (0, 0);
    drive_watching(req, &mut |_| {}, &mut |ms, asked| {
        if ms < last {
            mixer.forget(TAB);
            set_files(&mut mixer);
            began = heard.pcm.len();
            voices.clear();
            heard.score += "loaded anew\n";
        }
        last = ms;
        let now = began + ms.max(0) as usize * RATE as usize / 1000 * 2;
        let from = heard.pcm.len();
        if now > from {
            heard.pcm.resize(now, 0);
            mixer.mix(&mut heard.pcm[from..]);
        }
        for sound in asked {
            match sound {
                Sound::Sample { id, rate, bytes } => {
                    heard.sounds += 1;
                    heard.bytes += bytes.len();
                    mixer.add(TAB, id, rate, &bytes);
                }
                Sound::Open { id, resource } => {
                    heard.sounds += 1;
                    let _ = writeln!(heard.score, "{ms} ms: sound {id} is resource {resource}");
                    mixer.open_file(TAB, id, resource);
                }
                Sound::Scene { bytes } => {
                    heard.lists += 1;
                    write_list(&mut heard.score, &mut voices, ms, &bytes);
                    mixer.scene(TAB, &bytes);
                }
                Sound::Drop { id } => mixer.drop_sound(TAB, id),
                Sound::Play {
                    id,
                    left,
                    right,
                    pitch,
                } => {
                    heard.plays += 1;
                    mixer.play(TAB, id, left, right, pitch);
                }
            }
        }
        heard.at_once = heard.at_once.max(mixer.plays(TAB));
    })?;
    let mut left = AFTER;
    while mixer.busy() && left > 0 {
        let from = heard.pcm.len();
        heard.pcm.resize(from + 960, 0);
        mixer.mix(&mut heard.pcm[from..]);
        left = left.saturating_sub(480);
    }
    Ok(heard)
}

/// A list in words: the head, the voices that are new or not as they were
/// in the list before, and those that are gone. A number is written with
/// the digits that make it that `f32` and no other.
fn write_list(score: &mut String, voices: &mut BTreeMap<u32, String>, ms: i64, bytes: &[u8]) {
    let Some(list) = Scene::read(bytes) else {
        // The runtime has tried it.
        *score += "not a list\n";
        return;
    };
    let h = list.head();
    let _ = writeln!(
        score,
        "{ms} ms: at {:?} forward {:?} up {:?} decay {} damp {}",
        h.at, h.forward, h.up, h.decay, h.damp
    );
    let mut before = std::mem::take(voices);
    for v in list.voices() {
        let line = voice_line(&v);
        if before.remove(&v.key).as_ref() != Some(&line) {
            let _ = writeln!(score, "  {line}");
        }
        voices.insert(v.key, line);
    }
    for key in before.keys() {
        let _ = writeln!(score, "  {key} gone");
    }
}

/// A voice in words, without what is as for a voice nothing is said of.
fn voice_line(v: &Voice) -> String {
    let mut line = format!("{} sound {}", v.key, v.sound);
    if v.after != 0 {
        let _ = write!(line, " after {} at {}", v.after, v.at);
    }
    if v.from != 0 || v.until != 0 {
        let _ = write!(line, " from {} until {}", v.from, v.until);
    }
    if v.loop_to != 0 {
        let _ = write!(line, " loop {}-{}", v.loop_from, v.loop_to);
    }
    let _ = write!(line, " strength {}", v.strength);
    let of = [
        ("pitch", v.pitch, 1_000),
        ("muffle", v.muffle, 0),
        ("echo", v.echo, 0),
        ("priority", u16::from(v.priority), 0),
    ];
    for (name, value, plain) in of {
        if value != plain {
            let _ = write!(line, " {name} {value}");
        }
    }
    if v.placed {
        let _ = write!(line, " at {:?} within {:?}-{:?}", v.place, v.near, v.far);
    } else if v.place[0] != 0.0 {
        let _ = write!(line, " pan {:?}", v.place[0]);
    }
    line
}

/// What a conformance case's page asks of sound, list by list, and what
/// Vy's own mixer makes of it: the first is what every client gets and
/// mixes as it will (SPEC-M.3.8), the second is this client's
/// (SPEC-11.3.15), the same bits everywhere.
pub fn score(req: &RenderRequest<'_>) -> Result<String> {
    let mut out = String::new();
    for way in [Listening::Speakers, Listening::Headphones] {
        let heard = hear(req, way)?;
        if out.is_empty() {
            out = heard.score;
        }
        // FNV-1a, 64 bits.
        let hash = heard
            .pcm
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
        let _ = writeln!(
            out,
            "Vy in {}: {} samples, {hash:016x}",
            way.name(),
            heard.pcm.len() / 2
        );
    }
    Ok(out)
}

/// How loud a sound is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// All together, gated: LUFS (ITU-R BS.1770-5). `None` when it is
    /// shorter than the 0.4 s that are measured at a time, or nowhere
    /// louder than -70.
    pub whole: Option<f64>,
    /// The loudest 0.4 s, the same way.
    pub most: Option<f64>,
    /// The highest peak, read four times between the samples: dB of the
    /// device's full swing (dBTP). `None` for silence.
    pub peak: Option<f64>,
}

/// Measure `pcm`, left and right in turn, [`RATE`] a second.
pub fn measure(pcm: &[i16]) -> Loudness {
    // The two filters of BS.1770 at 48 000 samples a second (its tables 1
    // and 2): the head's own lift of the treble, and less of the bass.
    const FILTERS: [([f64; 3], [f64; 2]); 2] = [
        (
            [1.53512485958697, -2.69169618940638, 1.19839281085285],
            [-1.69065929318241, 0.73248077421585],
        ),
        ([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621]),
    ];
    // Power in each tenth of a second, both sides together.
    const TENTH: usize = RATE as usize / 10;
    let frames = pcm.len() / 2;
    let mut tenths = vec![0.0f64; frames / TENTH];
    for side in 0..2 {
        let mut state = [[0.0f64; 2]; 2];
        for (i, s) in pcm.iter().skip(side).step_by(2).enumerate() {
            let mut x = f64::from(*s) / 32_768.0;
            for ((b, a), z) in FILTERS.iter().zip(&mut state) {
                let y = b[0] * x + z[0];
                z[0] = b[1] * x - a[0] * y + z[1];
                z[1] = b[2] * x - a[1] * y;
                x = y;
            }
            if let Some(t) = tenths.get_mut(i / TENTH) {
                *t += x * x / TENTH as f64;
            }
        }
    }
    // Blocks of 0.4 s, a tenth apart: those over -70, and then those not
    // 10 under what these are together.
    let lufs = |power: f64| -0.691 + 10.0 * power.log10();
    let blocks: Vec<f64> = tenths
        .windows(4)
        .map(|w| w.iter().sum::<f64>() / 4.0)
        .filter(|p| *p > 0.0 && lufs(*p) > -70.0)
        .collect();
    let mean = |over: f64| {
        let kept: Vec<f64> = blocks.iter().copied().filter(|p| lufs(*p) > over).collect();
        (!kept.is_empty()).then(|| lufs(kept.iter().sum::<f64>() / kept.len() as f64))
    };
    let whole = mean(-70.0).and_then(|all| mean(all - 10.0));
    let most = blocks.iter().copied().reduce(f64::max).map(lufs);
    let peak = peak(pcm);
    Loudness {
        whole,
        most,
        peak: (peak > 0.0).then(|| 20.0 * peak.log10()),
    }
}

/// The highest the wave goes, read at four places for each sample.
fn peak(pcm: &[i16]) -> f64 {
    const HALF: isize = 12;
    let taps: Vec<Vec<f64>> = (1..4)
        .map(|quarter| {
            (1 - HALF..=HALF)
                .map(|k| {
                    let x = std::f64::consts::PI * (k as f64 - f64::from(quarter) / 4.0);
                    let window = (x / HALF as f64 / 2.0).cos();
                    x.sin() / x * window * window
                })
                .collect()
        })
        .collect();
    let most = pcm.iter().map(|s| f64::from(*s).abs()).fold(0.0, f64::max);
    let mut high = most;
    for side in 0..2 {
        let wave: Vec<f64> = pcm
            .iter()
            .skip(side)
            .step_by(2)
            .map(|s| f64::from(*s))
            .collect();
        for w in wave.windows(2 * HALF as usize) {
            // Between two low samples there is no high peak.
            let (a, b) = (w[HALF as usize - 1].abs(), w[HALF as usize].abs());
            if a.max(b) < most / 2.0 {
                continue;
            }
            for t in &taps {
                high = high.max(w.iter().zip(t).map(|(s, t)| s * t).sum::<f64>().abs());
            }
        }
    }
    high / 32_768.0
}

/// `pcm` as a WAV file.
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + pcm.len() * 2);
    out.extend(b"RIFF");
    out.extend((36 + len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(len.to_le_bytes());
    out.extend(pcm.iter().flat_map(|s| s.to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(seconds: f64, hz: f64, phase: f64, db: f64) -> Vec<i16> {
        let level = 32_768.0 * 10f64.powf(db / 20.0);
        (0..(seconds * f64::from(RATE)) as usize)
            .flat_map(|i| {
                let at = std::f64::consts::TAU * hz * i as f64 / f64::from(RATE) + phase;
                [(level * at.sin()).round() as i16; 2]
            })
            .collect()
    }

    /// SPEC-11.3.6: the measure is the one others have. A tone of 1 kHz on
    /// both sides at -23 dB of full swing is -23 LUFS, and what is much
    /// quieter around it counts for nothing (EBU Tech 3341, cases 1 and
    /// 3); a peak between two samples is found.
    #[test]
    fn spec_11_3_6_loudness_is_measured_as_others_do() {
        let at = |pcm: &[i16]| measure(pcm).whole.unwrap();
        assert!((at(&tone(5.0, 1_000.0, 0.0, -23.0)) + 23.0).abs() < 0.1);
        let mut pcm = tone(3.0, 1_000.0, 0.0, -36.0);
        pcm.extend(tone(12.0, 1_000.0, 0.0, -23.0));
        pcm.extend(tone(3.0, 1_000.0, 0.0, -36.0));
        assert!((at(&pcm) + 23.0).abs() < 0.1);
        // A quarter of the rate, 45 degrees on: no sample is higher than
        // 3 dB under the wave's own peak.
        let pcm = tone(1.0, 12_000.0, std::f64::consts::FRAC_PI_4, -6.0);
        assert!((measure(&pcm).peak.unwrap() + 6.0).abs() < 0.3);
        let silent = measure(&[0; 96_000]);
        assert_eq!((silent.whole, silent.peak), (None, None));
    }

    /// SPEC-M.3.1: a list in words has the voices that are new or changed,
    /// and those that are gone.
    #[test]
    fn spec_m_3_1_a_list_in_words_says_what_changed() {
        let head = vy_abi::scene::Head {
            at: [0.0, 1.5, 0.0],
            forward: [0.0, 0.0, 1.0],
            up: [0.0, 1.0, 0.0],
            decay: 0,
            damp: 0,
        };
        let voice = |key, strength, x: f32| {
            let (sound, pitch) = (7u32, 1_000u16);
            let mut b = [0u8; 64];
            b[0..4].copy_from_slice(&u32::to_le_bytes(key));
            b[4..8].copy_from_slice(&sound.to_le_bytes());
            b[32..34].copy_from_slice(&u16::to_le_bytes(strength));
            b[34..36].copy_from_slice(&pitch.to_le_bytes());
            b[44..48].copy_from_slice(&x.to_le_bytes());
            b
        };
        let (mut score, mut voices) = (String::new(), BTreeMap::new());
        let mut list = |ms, of: &[[u8; 64]]| {
            let bytes = [&head.bytes()[..], &of.concat()].concat();
            score.clear();
            write_list(&mut score, &mut voices, ms, &bytes);
            score.lines().skip(1).map(str::to_owned).collect::<Vec<_>>()
        };
        let (a, b) = (voice(1, 500, 0.0), voice(2, 800, -0.5));
        assert_eq!(
            list(0, &[a, b]),
            [
                "  1 sound 7 strength 500",
                "  2 sound 7 strength 800 pan -0.5"
            ]
        );
        assert!(list(16, &[a, b]).is_empty());
        assert_eq!(
            list(32, &[voice(1, 400, 0.0)]),
            ["  1 sound 7 strength 400", "  2 gone"]
        );
    }

    /// SPEC-F.2.7, SPEC-11.3.6: a page is heard as the window's mixer
    /// mixes it, by the page's own clock, and twice the same.
    #[test]
    fn spec_11_3_6_a_page_is_heard_headless() {
        let wasm = wat::parse_str(
            r#"(module
              (import "vy" "snd_sample" (func $sample (param i32 i32 i32) (result i32)))
              (import "vy" "snd_play" (func $play (param i32 i32 i32 i32) (result i32)))
              (memory (export "memory") 1)
              (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (memory.fill (i32.const 0) (i32.const 0x20) (i32.const 9600))
                (drop (call $sample (i32.const 0) (i32.const 9600) (i32.const 48000)))
                i32.const 0)
              (func (export "vy_frame") (param i32) (result i32) i32.const 0)
              (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (drop (call $play (i32.const 1) (i32.const 1000) (i32.const 500) (i32.const 1000)))
                i32.const 0)
              (func (export "vy_alloc") (param i32) (result i32) i32.const 1024)
              (func (export "vy_resize") (param i32 i32 f32))
              (func (export "vy_suspend") (result i32) i32.const 0))"#,
        )
        .unwrap();
        let events = [crate::ScriptedEvent::KeyDown {
            code: 44,
            modifiers: 0,
            repeat: false,
        }
        .into()];
        let req = RenderRequest {
            events: &events,
            frames: 4,
            ..RenderRequest::new(&wasm, 64, 64)
        };
        let a = hear(&req, Listening::Speakers).unwrap();
        assert_eq!((a.sounds, a.bytes, a.plays, a.at_once), (1, 9_600, 1, 1));
        let on = a.pcm.chunks(2).filter(|f| **f == [0x2020 / 2, 0x2020 / 4]);
        assert_eq!(on.count(), 4_800, "0.1 s at half the device's swing");
        assert!(a.pcm == hear(&req, Listening::Speakers).unwrap().pcm);
        // Loaded anew half-way: the new page has its sound 1 and a clock
        // from 0, and is heard after the old.
        let key = events[0].clone();
        let twice = [key.clone(), crate::ScriptedEvent::Reinit.into(), key];
        let b = hear(
            &RenderRequest {
                events: &twice,
                ..req
            },
            Listening::Speakers,
        )
        .unwrap();
        assert_eq!((b.sounds, b.plays, b.at_once), (2, 2, 1));
        // The first page ran for one frame of 16 ms; then all of the other.
        assert_eq!(b.pcm.len(), 2 * 768 + a.pcm.len());
        assert_eq!(wav(&a.pcm).len(), 44 + a.pcm.len() * 2);
    }
}
