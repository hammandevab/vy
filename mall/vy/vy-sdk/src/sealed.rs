//! Sealed text (ABI 1.8, SPEC appendix K): letters the page holds as
//! handles and the client draws, and the client's own compose and search
//! boxes in the page's surface. No byte of a text ever comes into the page
//! (SPEC-K.2.13).
//!
//! The manifest asks for `messaging` with `sealed` and says `"abi": "1.8"`
//! (SPEC-8.2.7). Then [`crate::msg::open`] and text with
//! [`crate::msg::seal_to`] are refused, and the page works with these:
//!
//! 1. [`hold`] each envelope from the relay; [`held`] reads the answer:
//!    who it is from, and a letter's handle for text or the page's data.
//! 2. [`measure`] a letter at a width and one of the four fixed looks
//!    (at most four pairs a letter); the height comes as
//!    [`crate::Event::MsgSize`]. Then [`letter`] draws it in the frame at a
//!    pair it measured, and [`describe`] gives a node of the semantic tree
//!    its text for the screen reader.
//! 3. [`talk`] to an account (the client asks the user, as for
//!    `msg_seal`); [`talked`] reads the answer. [`compose`] puts the
//!    client's compose box for the talk in the frame: what the user writes
//!    there is the client's, and Enter comes back as
//!    [`crate::Event::MsgSent`], read with [`sent`].
//! 4. [`find`] puts the client's search box in the frame; the page is told
//!    only the hit the user goes to ([`crate::Event::MsgShow`]).

use crate::error::{check, VyError};
use crate::raw;
use crate::sem::NodeId;
use crate::Color;
use alloc::vec::Vec;
use vy_abi::msg;

/// The four fixed looks a sealed text is laid out in (SPEC-K.2.4): the
/// client's `ui` role at 14, 16, 20 or 24 logical pixels, for `look` 0 to
/// 3. A page's own fonts never lay out a sealed text.
pub use vy_abi::sealed::LOOK_SIZES;

fn status(code: i32) -> Result<(), VyError> {
    check(code).map(|_| ())
}

fn len_of(bytes: &[u8]) -> i32 {
    // A length that is no `i32` is one the client refuses (`Arg`).
    i32::try_from(bytes.len()).unwrap_or(-1)
}

/// `msg_hold` (SPEC-K.2.3): an envelope from the relay, opened by the
/// client. The answer, read with [`held`], is who it is from and a
/// letter's handle, or the page's data.
pub fn hold(envelope: &[u8]) -> Result<i32, VyError> {
    // SAFETY: the pointer is valid for the length during the call.
    check(unsafe { raw::msg_hold(envelope.as_ptr(), len_of(envelope)) })
}

/// What a `msg_hold` envelope held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content<'a> {
    /// Text, for the user: the letter's handle, which [`letter`] draws.
    Letter(i32),
    /// The page's own data (art 1, beslut 23).
    Data(&'a [u8]),
}

/// A `msg_hold` answer read (SPEC-K.2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held<'a> {
    /// The session, for an answer with `msg::seal_in` (data) or [`talk`].
    pub session: [u8; 16],
    /// `msg::KNOWN`, `msg::NEW` (a request) or `msg::CHANGED`.
    pub status: u8,
    /// The account's ID service.
    pub service: &'a str,
    /// The account's number at the service.
    pub account: [u8; 16],
    /// The account's name.
    pub name: &'a str,
    /// The sender's device.
    pub device: [u8; 16],
    /// The letter's handle, or the page's data.
    pub content: Content<'a>,
}

fn text8(bytes: &[u8]) -> Option<(&str, &[u8])> {
    let (len, rest) = bytes.split_first()?;
    let (text, rest) = rest.split_at_checked(*len as usize)?;
    Some((core::str::from_utf8(text).ok()?, rest))
}

/// A `msg_hold` answer read, or `None` for bytes of another form.
pub fn held(answer: &[u8]) -> Option<Held<'_>> {
    let (session, rest) = answer.split_first_chunk::<16>()?;
    let (status, rest) = rest.split_first()?;
    let (service, rest) = text8(rest)?;
    let (account, rest) = rest.split_first_chunk::<16>()?;
    let (name, rest) = text8(rest)?;
    let (device, rest) = rest.split_first_chunk::<16>()?;
    let (&art, rest) = rest.split_first()?;
    let (four, rest) = rest.split_first_chunk::<4>()?;
    let content = match art {
        msg::ART_TEXT if rest.is_empty() => Content::Letter(i32::from_le_bytes(*four)),
        msg::ART_DATA if rest.len() == u32::from_le_bytes(*four) as usize => Content::Data(rest),
        _ => return None,
    };
    Some(Held {
        session: *session,
        status: *status,
        service,
        account: *account,
        name,
        device: *device,
        content,
    })
}

/// `msg_measure` (SPEC-K.2.4): the height of `letter` at `w` logical
/// pixels (rounded down to 64, at least 192) in fixed look `look` (0 to
/// 3). `Quota` for a fifth pair. The height comes as
/// [`crate::Event::MsgSize`].
pub fn measure(letter: i32, w: f32, look: i32) -> Result<i32, VyError> {
    // SAFETY: no pointer.
    check(unsafe { raw::msg_measure(letter, w, look) })
}

/// `dl_letter` (SPEC-K.2.5): `letter` drawn by the client with its top
/// left at `(x, y)`, at a width and look it was measured at, in `color`;
/// with `select` the user may select in it and copy (SPEC-K.4.3).
pub fn letter(
    letter: i32,
    x: f32,
    y: f32,
    w: f32,
    look: i32,
    color: Color,
    select: bool,
) -> Result<(), VyError> {
    let flags = if select {
        vy_abi::sealed::FLAG_SELECT
    } else {
        0
    };
    // SAFETY: no pointer.
    status(unsafe { raw::dl_letter(letter, x, y, w, look, color.0 as i32, flags) })
}

/// `sem_letter` (SPEC-K.2.6): the node gets the letter's text in the tree
/// the client gives the screen reader; the page's own tree keeps none.
pub fn describe(node: NodeId, letter: i32) -> Result<(), VyError> {
    // SAFETY: no pointer.
    status(unsafe { raw::sem_letter(node.0, letter) })
}

/// `msg_talk` to the device of a bundle the relay handed out
/// (SPEC-K.2.7). The client asks the user first for an account they have
/// not written to. The answer, read with [`talked`], is the talk's handle.
pub fn talk_to(bundle: &[u8]) -> Result<i32, VyError> {
    let Ok(len) = u16::try_from(bundle.len()) else {
        return Err(VyError::Arg);
    };
    let mut to = Vec::with_capacity(3 + bundle.len());
    to.push(msg::TO_BUNDLE);
    to.extend_from_slice(&len.to_le_bytes());
    to.extend_from_slice(bundle);
    // SAFETY: the pointer is valid for the length during the call.
    check(unsafe { raw::msg_talk(to.as_ptr(), len_of(&to)) })
}

/// `msg_talk` in a session the page has the id of, as [`held`] gave it.
pub fn talk_in(session: &[u8; 16]) -> Result<i32, VyError> {
    let mut to = [0u8; 17];
    to[0] = msg::TO_SESSION;
    to[1..].copy_from_slice(session);
    // SAFETY: the pointer is valid for the length during the call.
    check(unsafe { raw::msg_talk(to.as_ptr(), 17) })
}

/// A `msg_talk` answer read: the talk's handle and the recipient's
/// device.
pub fn talked(answer: &[u8]) -> Option<(i32, [u8; 16])> {
    let (handle, rest) = answer.split_first_chunk::<4>()?;
    let device: [u8; 16] = rest.try_into().ok()?;
    Some((i32::from_le_bytes(*handle), device))
}

/// The client's compose box for `talk` in the box `(x, y, w, h)`, bound
/// to the page's `textbox` node `node` (SPEC-K.2.8), for at most `max`
/// bytes.
#[allow(clippy::too_many_arguments)]
pub fn compose(
    talk: i32,
    node: NodeId,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    look: i32,
    color: Color,
    max: i32,
) -> Result<(), VyError> {
    // SAFETY: no pointer.
    status(unsafe { raw::dl_compose(talk, node.0, x, y, w, h, look, color.0 as i32, max) })
}

/// What the compose box sent (SPEC-K.2.8): the session, a handle for the
/// sent letter, the recipient's device and the envelope for the relay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sent<'a> {
    /// The session.
    pub session: [u8; 16],
    /// The sent letter's handle: the page draws it as its own.
    pub letter: i32,
    /// The recipient's device, whose queue the envelope goes to.
    pub device: [u8; 16],
    /// The envelope.
    pub envelope: &'a [u8],
}

/// A `MSG_SENT` answer read, or `None` for bytes of another form.
pub fn sent(answer: &[u8]) -> Option<Sent<'_>> {
    let (session, rest) = answer.split_first_chunk::<16>()?;
    let (letter, rest) = rest.split_first_chunk::<4>()?;
    let (device, rest) = rest.split_first_chunk::<16>()?;
    let (len, envelope) = rest.split_first_chunk::<2>()?;
    if envelope.len() != usize::from(u16::from_le_bytes(*len)) {
        return None;
    }
    Some(Sent {
        session: *session,
        letter: i32::from_le_bytes(*letter),
        device: *device,
        envelope,
    })
}

/// The client's search box in the box `(x, y, w, h)`, bound to the page's
/// `textbox` node `node` (SPEC-K.2.9).
pub fn find(
    node: NodeId,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    look: i32,
    color: Color,
) -> Result<(), VyError> {
    // SAFETY: no pointer.
    status(unsafe { raw::dl_find(node.0, x, y, w, h, look, color.0 as i32) })
}

/// `msg_forward` (SPEC-K.2.10): `letter` to `talk`, after the user's yes
/// in the client's row; from the handler of a press.
pub fn forward(letter: i32, talk: i32) -> Result<i32, VyError> {
    // SAFETY: no pointer.
    check(unsafe { raw::msg_forward(letter, talk) })
}

/// `msg_copy` (SPEC-K.2.11): the client puts the letter's text on the
/// system's clipboard; from the handler of a press or a key.
pub fn copy(letter: i32) -> Result<(), VyError> {
    // SAFETY: no pointer.
    status(unsafe { raw::msg_copy(letter) })
}

/// `msg_drop` (SPEC-K.2.12): the client forgets a letter or a talk.
pub fn drop_handle(handle: i32) -> Result<(), VyError> {
    // SAFETY: no pointer.
    status(unsafe { raw::msg_drop(handle) })
}
