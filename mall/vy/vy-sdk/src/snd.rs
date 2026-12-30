//! Sound (ABI 1.3, SPEC appendix F).
//!
//! A page makes its sounds itself: it works them out or decodes them in
//! the module, hands each to the client once ([`sample`]) and has it
//! played as often as it likes ([`play`]), each time with its own
//! strength to the left and to the right and its own pitch. There is no
//! handle on what plays and no loop: a play begins now and ends when its
//! sound does. The client has no decoder for any sound format.
//!
//! No capability is needed. Nothing is played before the user has
//! pressed a button or a key in the page ([`VyError::Gesture`] until
//! then, SPEC-F.2.5), and a page is heard only while its tab is shown in
//! a window that has the focus (SPEC-F.2.6). Whether a play was heard is
//! not told: a page that is not heard, one the user has silenced and one
//! in a client without a sound device all get the answers of one that is
//! heard (SPEC-F.2.7).
//!
//! The module's manifest must say `"abi": "1.3"` or later (SPEC-4.3.4).

use crate::error::{check, VyError};
use crate::raw;
use crate::ResourceId;
use alloc::vec::Vec;
use vy_abi::{scene, snd};

/// A living sound; 0, the default, is none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SoundId(pub u32);

/// `snd_sample`: a sound of one channel, `pcm` played at `rate` samples a
/// second in its own time (8 000 to 48 000), and its id. `Arg` for no
/// samples, more than 4 MiB of them or a rate out of range; `Quota` past
/// 256 living sounds or 16 MiB together (SPEC-F.2.2). What it costs is
/// the client's own (SPEC-9.3.5): Vy's charges 4 fuel a byte, so a sound
/// of more than a megabyte is best made over a frame of its own.
pub fn sample(pcm: &[i16], rate: u32) -> Result<SoundId, VyError> {
    let len = pcm.len() * 2;
    if pcm.is_empty() || len > snd::MAX_SOUND_BYTES as usize || rate > snd::MAX_RATE as u32 {
        return Err(VyError::Arg);
    }
    // The samples as the bytes they are: 16 bits each, little-endian as
    // wasm's memory is.
    // SAFETY: `pcm` is valid for `len` bytes, and any byte is a valid u8.
    let id = unsafe { raw::snd_sample(pcm.as_ptr().cast(), len as i32, rate as i32) };
    check(id)?;
    Ok(SoundId(id as u32))
}

/// `snd_drop`: the sound is no longer living, its id never is again, and
/// what plays of it falls silent (SPEC-F.2.3).
pub fn drop_sound(id: SoundId) -> Result<(), VyError> {
    // SAFETY: no pointers.
    check(unsafe { raw::snd_drop(id.0 as i32) }).map(drop)
}

/// `snd_play`: the sound once from its start. `left` and `right` are the
/// strength in each channel, 0 to 1 of the sound's own, and `pitch` its
/// speed, 0.25 to 4 with 1 for the sound's own; each is brought into its
/// range. `Arg` for a sound that is not living, `Gesture` before the
/// user has pressed a button or a key in the page (SPEC-F.2.5), `Quota`
/// past 64 plays since the frame began (SPEC-F.2.4). At most 32 plays
/// sound at once: one more silences the one that has sounded longest
/// (SPEC-F.2.6).
pub fn play(id: SoundId, left: f32, right: f32, pitch: f32) -> Result<(), VyError> {
    let gain = |v: f32| (v * snd::MAX_GAIN as f32).clamp(0.0, snd::MAX_GAIN as f32) as i32;
    let pitch = (pitch * 1000.0).clamp(snd::MIN_PITCH as f32, snd::MAX_PITCH as f32) as i32;
    play_thousandths(id, gain(left), gain(right), pitch)
}

/// [`play`] with the numbers as the client takes them: the strengths 0
/// to 1 000 and the pitch 250 to 4 000, in thousandths; `Arg` outside
/// those.
pub fn play_thousandths(id: SoundId, left: i32, right: i32, pitch: i32) -> Result<(), VyError> {
    // SAFETY: no pointers.
    check(unsafe { raw::snd_play(id.0 as i32, left, right, pitch) }).map(drop)
}

/// `snd_open` (ABI 1.10): a QOA file of the package as a sound, of one
/// channel or two, without a byte of it through the module: the client
/// decodes it as it plays. It is played in a list ([`scene`]) and not by
/// [`play`]. `Resource` when the package has no raw data by that id,
/// `Arg` when it is no such file, `Quota` past 256 living sounds
/// (SPEC-M.2.2). [`crate::sound::Clip::open`] also tells how long it is.
pub fn open(id: ResourceId) -> Result<SoundId, VyError> {
    // SAFETY: no pointers.
    let id = check(unsafe { raw::snd_open(i32::from(id.0)) })?;
    Ok(SoundId(id as u32))
}

/// `snd_scene` (ABI 1.10): the page's whole sound from now, until the next
/// list: who listens, the echo and the voices (SPEC-M.3.1).
/// [`crate::sound::Desk`] keeps and writes one. `Arg` for a field outside
/// its values, `Gesture` before the user has pressed a button or a key in
/// the page (SPEC-F.2.5), `Quota` past eight lists since the frame began.
pub fn scene(head: &scene::Head, voices: &[scene::Voice]) -> Result<(), VyError> {
    if voices.len() > scene::MAX_VOICES as usize {
        return Err(VyError::Arg);
    }
    let mut list = Vec::with_capacity(scene::HEAD_BYTES + voices.len() * scene::VOICE_BYTES);
    list.extend_from_slice(&head.bytes());
    for v in voices {
        list.extend_from_slice(&v.bytes());
    }
    // SAFETY: `list` is as long as `voices.len()` voices are.
    check(unsafe { raw::snd_scene(list.as_ptr(), voices.len() as i32) }).map(drop)
}
