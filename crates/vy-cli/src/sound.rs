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
        mixer.set_files(TAB, vy_shell::audio::files((1..).zip(files)));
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(
            vy_shell::audio::measure::wav(&a.pcm).len(),
            44 + a.pcm.len() * 2
        );
    }
}
