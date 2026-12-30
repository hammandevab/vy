//! Brev (ABI 1.7, SPEC appendix J): letters sealed and opened by the
//! client, with keys that never come into the page (docs/brev/README.md).
//!
//! A page asks; the client answers later with
//! [`crate::Event::MsgDone`], one answer for each request that got an id.
//! The page moves what the client gives it between the client and its
//! relay, and reads nothing of an envelope:
//!
//! 1. [`publish`] the device, over a challenge from the relay, from the
//!    handler of a click or a key: the first time, the client asks the
//!    user whether the site may send and receive letters in their name.
//!    The answer's bytes go to the relay as they are.
//! 2. [`seal_to`] a bundle the relay handed out for an account, or
//!    [`seal_in`] a session the page has the id of, with the letter's art:
//!    [`ART_TEXT`] for what the user wrote, [`ART_DATA`] for the page's
//!    own data (beslut 23); [`sealed`] reads the answer. The envelope goes
//!    to the relay.
//! 3. [`prove`] the device to fetch its queue; [`open`] each envelope;
//!    [`opened`] reads who it is from, its art and what it says.
//!
//! The manifest must ask for the capability `messaging` and say
//! `"abi": "1.7"` or later (SPEC-8.2.6). A page that keeps no `storage`
//! keeps no letter: what [`opened`] gives lives in the page's memory only.

use crate::error::{check, VyError};
use crate::raw;
use alloc::vec::Vec;
use vy_abi::msg;

/// What [`Opened::status`] says (SPEC-J.2.4): an account the user has
/// written to, with the same key and device; one the user has not written
/// to, a request from its first letter of any art; and one with another
/// key or device than before.
pub use vy_abi::msg::{CHANGED, KNOWN, NEW};

/// A letter's art (SPEC-J.2.3, beslut 23): text, which the user wrote and
/// reads, or the page's own data. The other side's page is told the art
/// the letter was sealed with ([`Opened::art`]).
pub use vy_abi::msg::{ART_DATA, ART_TEXT};

fn device(op: u8, challenge: &[u8]) -> Result<i32, VyError> {
    let mut bytes = Vec::with_capacity(1 + challenge.len());
    bytes.push(op);
    bytes.extend_from_slice(challenge);
    ask(Import::Device, &bytes)
}

/// Which of the three imports.
#[derive(Clone, Copy)]
enum Import {
    Device,
    Seal,
    Open,
}

fn ask(import: Import, bytes: &[u8]) -> Result<i32, VyError> {
    // A length that is no `i32` is one the client refuses (`Arg`).
    let len = i32::try_from(bytes.len()).unwrap_or(-1);
    let ptr = bytes.as_ptr();
    // SAFETY: the pointer is valid for the length for the duration of
    // the call.
    check(unsafe {
        match import {
            Import::Device => raw::msg_device(ptr, len),
            Import::Seal => raw::msg_seal(ptr, len),
            Import::Open => raw::msg_open(ptr, len),
        }
    })
}

/// `msg_device` with the action *publish* (SPEC-J.2.2): the device's
/// publication for the relay that gave `challenge` (1 to 1 024 bytes).
/// `Denied` without `messaging` or after the user's no; `Arg` for a
/// challenge of no bytes or too many; `Rate` with 16 waiting or 600 in a
/// minute; `Gesture` when the client would have to ask the user and the
/// page has had no unused press within the second. `Ok` is the
/// request's id.
pub fn publish(challenge: &[u8]) -> Result<i32, VyError> {
    device(msg::OP_PUBLISH, challenge)
}

/// `msg_device` with the action *prove* (SPEC-J.2.2): the device's proof
/// for the relay that gave `challenge`, to fetch or empty its queue.
pub fn prove(challenge: &[u8]) -> Result<i32, VyError> {
    device(msg::OP_PROVE, challenge)
}

fn seal(to: &[u8], art: u8, text: &str) -> Result<i32, VyError> {
    let mut bytes = Vec::with_capacity(to.len() + 5 + text.len());
    bytes.extend_from_slice(to);
    bytes.push(art);
    bytes.extend_from_slice(&(text.len() as u32).to_le_bytes());
    bytes.extend_from_slice(text.as_bytes());
    ask(Import::Seal, &bytes)
}

/// `msg_seal` to the device of a bundle the relay handed out (SPEC-J.2.3):
/// `text` of `art` ([`ART_TEXT`] or [`ART_DATA`]), at most 32 768 bytes,
/// sealed by the client. To an account the user has not said yes to, the
/// client asks first, and only right after a press. The answer, read with
/// [`sealed`], is the session and the envelope.
pub fn seal_to(bundle: &[u8], art: u8, text: &str) -> Result<i32, VyError> {
    let Ok(len) = u16::try_from(bundle.len()) else {
        return Err(VyError::Arg);
    };
    let mut to = Vec::with_capacity(3 + bundle.len());
    to.push(msg::TO_BUNDLE);
    to.extend_from_slice(&len.to_le_bytes());
    to.extend_from_slice(bundle);
    seal(&to, art, text)
}

/// `msg_seal` in a session the page has the id of (SPEC-J.2.3), as
/// [`sealed`] or [`opened`] gave it, with the letter's art as in
/// [`seal_to`].
pub fn seal_in(session: &[u8; 16], art: u8, text: &str) -> Result<i32, VyError> {
    let mut to = [0u8; 17];
    to[0] = msg::TO_SESSION;
    to[1..].copy_from_slice(session);
    seal(&to, art, text)
}

/// `msg_open` (SPEC-J.2.4): what an envelope from the relay says. Never a
/// question to the user. The answer, read with [`opened`], is who it is
/// from and the text; `Arg` when it does not open, for whatever reason;
/// `Net` when the sender's certificate has run out and the client does
/// not know the account yet: keep the envelope and try again later.
pub fn open(envelope: &[u8]) -> Result<i32, VyError> {
    ask(Import::Open, envelope)
}

/// What [`seal_to`] and [`seal_in`] are answered with (SPEC-J.2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sealed<'a> {
    /// The session: what [`seal_in`] takes from now on.
    pub session: [u8; 16],
    /// The recipient's device, whose queue the envelope goes to.
    pub device: [u8; 16],
    /// The envelope, for the relay.
    pub envelope: &'a [u8],
}

/// A `msg_seal` answer read, or `None` for bytes of another form.
pub fn sealed(answer: &[u8]) -> Option<Sealed<'_>> {
    let (session, rest) = answer.split_first_chunk::<16>()?;
    let (device, envelope) = rest.split_first_chunk::<16>()?;
    (!envelope.is_empty()).then_some(Sealed {
        session: *session,
        device: *device,
        envelope,
    })
}

/// What [`open`] is answered with (SPEC-J.2.4): who the letter is from,
/// as the client vouches for it, and the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opened<'a> {
    /// The session, for an answer with [`seal_in`].
    pub session: [u8; 16],
    /// [`KNOWN`], [`NEW`] (an account the user has not written to: a
    /// request, also after a letter of page data) or [`CHANGED`] (another
    /// key or device than before).
    pub status: u8,
    /// The account's ID service: its host.
    pub service: &'a str,
    /// The account's number at the service.
    pub account: [u8; 16],
    /// The account's name.
    pub name: &'a str,
    /// The sender's device.
    pub device: [u8; 16],
    /// The art the sender's page sealed it with: [`ART_TEXT`] or
    /// [`ART_DATA`].
    pub art: u8,
    /// The text.
    pub text: &'a str,
}

/// A text with its length in one byte before it, and what follows.
fn text8(bytes: &[u8]) -> Option<(&str, &[u8])> {
    let (len, rest) = bytes.split_first()?;
    let (text, rest) = rest.split_at_checked(*len as usize)?;
    Some((core::str::from_utf8(text).ok()?, rest))
}

/// A `msg_open` answer read, or `None` for bytes of another form or a
/// text that is not UTF-8.
pub fn opened(answer: &[u8]) -> Option<Opened<'_>> {
    let (session, rest) = answer.split_first_chunk::<16>()?;
    let (status, rest) = rest.split_first()?;
    let (service, rest) = text8(rest)?;
    let (account, rest) = rest.split_first_chunk::<16>()?;
    let (name, rest) = text8(rest)?;
    let (device, rest) = rest.split_first_chunk::<16>()?;
    let (&art, rest) = rest.split_first()?;
    let (len, rest) = rest.split_first_chunk::<4>()?;
    let len = u32::from_le_bytes(*len) as usize;
    if rest.len() != len {
        return None;
    }
    Some(Opened {
        session: *session,
        status: *status,
        service,
        account: *account,
        name,
        device: *device,
        art,
        text: core::str::from_utf8(rest).ok()?,
    })
}
