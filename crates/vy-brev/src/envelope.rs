//! The envelope: what a relay stores and forwards for a device, and
//! nothing a relay could open.
//!
//! Every number is little-endian, and every length is checked against
//! the bytes there are: an envelope is exactly as long as its fields say,
//! or it is [`Error::Malformed`].
//!
//! | Bytes | Field |
//! | --- | --- |
//! | 1 | version, [`crate::VERSION`] |
//! | 1 | kind: [`KIND_PREKEY`] for a first message, [`KIND_MESSAGE`] after |
//! | 16 | the recipient device's id |
//! | 32 | first message only: the sender's identity key (X25519) |
//! | 32 | first message only: the sender's base key, X3DH's ephemeral key |
//! | 4 | first message only: the id of the recipient's signed prekey |
//! | 4 | first message only: the id of its one-time prekey, 0 for none |
//! | 16 | later messages only: the session's id |
//! | 32 | the sender's ratchet key |
//! | 4 | the number of messages in the sender's previous chain (PN) |
//! | 4 | the message's number in its chain (N) |
//! | 4 | the length of what follows |
//! | rest | the sealed text: ChaCha20-Poly1305 with a 16-byte tag |
//!
//! Everything before the sealed text is the header. It is not encrypted,
//! but it is authenticated: the session's associated data and the whole
//! header are the AEAD's associated data, so a changed byte anywhere makes
//! the message not open.
//!
//! The sealed text is a whole number of [`PAD_BLOCK`] bytes and its tag:
//! in a first message the sender's device certificate ([`DeviceCert`])
//! and its Vy-ID certificate with its length in two bytes, which say who
//! wrote and which a relay must not see; then the length of the text in
//! four bytes, the text, and zeros.

use crate::device::DeviceCert;
use crate::keys::AEAD_TAG;
use crate::wire::{R, W};
use crate::{Error, DEVICE_ID, MAX_ACCOUNT_CERT, MAX_PLAINTEXT, PAD_BLOCK, SESSION_ID, VERSION};
use zeroize::Zeroizing;

/// The kind of a first message: it carries X3DH's part.
pub const KIND_PREKEY: u8 = 1;
/// The kind of every later message.
pub const KIND_MESSAGE: u8 = 2;
/// The bytes of the version, the kind and the recipient.
const COMMON: usize = 2 + DEVICE_ID;
/// The bytes of X3DH's part of a first message.
const PREKEY_PART: usize = 32 + 32 + 4 + 4;
/// The bytes of the ratchet's part, with the length of the sealed text.
const RATCHET_PART: usize = 32 + 4 + 4 + 4;
/// The most bytes of a first message's introduction: the device
/// certificate and the longest Vy-ID certificate with its length.
const MAX_INTRO: usize = DeviceCert::LEN + 2 + MAX_ACCOUNT_CERT;
/// The most bytes of a padded text: the longest text with the longest
/// introduction and the text's length, rounded up to a whole block.
pub const MAX_PADDED: usize = (MAX_INTRO + 4 + MAX_PLAINTEXT).div_ceil(PAD_BLOCK) * PAD_BLOCK;
/// The most bytes of an envelope: what a relay may refuse beyond.
pub const MAX_ENVELOPE: usize = COMMON + PREKEY_PART + RATCHET_PART + MAX_PADDED + AEAD_TAG;

/// X3DH's part of a first message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Prekey {
    /// The sender's identity key.
    pub(crate) identity: [u8; 32],
    /// The sender's base key.
    pub(crate) base: [u8; 32],
    /// The id of the recipient's signed prekey.
    pub(crate) signed: u32,
    /// The id of the recipient's one-time prekey, 0 for none.
    pub(crate) one_time: u32,
}

/// The ratchet's part of every message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ratchet {
    /// The sender's ratchet key.
    pub(crate) key: [u8; 32],
    /// The number of messages in the sender's previous chain.
    pub(crate) pn: u32,
    /// The message's number in its chain.
    pub(crate) n: u32,
}

/// An envelope read, with nothing opened.
pub(crate) struct Parsed<'a> {
    pub(crate) recipient: [u8; DEVICE_ID],
    /// A first message's X3DH part.
    pub(crate) prekey: Option<Prekey>,
    /// A later message's session id.
    pub(crate) session: Option<[u8; SESSION_ID]>,
    pub(crate) ratchet: Ratchet,
    /// Every byte before the sealed text.
    pub(crate) header: &'a [u8],
    /// The sealed text and its tag.
    pub(crate) sealed: &'a [u8],
}

/// Whether `len` bytes can be a sealed text: whole blocks and a tag,
/// within [`MAX_PADDED`].
fn sealed_len_ok(len: usize) -> bool {
    len >= PAD_BLOCK + AEAD_TAG
        && (len - AEAD_TAG).is_multiple_of(PAD_BLOCK)
        && len - AEAD_TAG <= MAX_PADDED
}

/// The envelope `bytes`, read and length-checked, with nothing opened.
pub(crate) fn parse(bytes: &[u8]) -> Result<Parsed<'_>, Error> {
    match bytes.first() {
        None => return Err(Error::Malformed),
        Some(&v) if v != VERSION => return Err(Error::Version),
        Some(_) => {}
    }
    if bytes.len() > MAX_ENVELOPE {
        return Err(Error::Malformed);
    }
    let mut r = R(bytes);
    let read = (|| {
        let _version = r.u8()?;
        let kind = r.u8()?;
        let recipient = r.arr()?;
        let (prekey, session) = match kind {
            KIND_PREKEY => (
                Some(Prekey {
                    identity: r.arr()?,
                    base: r.arr()?,
                    signed: r.u32()?,
                    one_time: r.u32()?,
                }),
                None,
            ),
            KIND_MESSAGE => (None, Some(r.arr()?)),
            _ => return None,
        };
        let ratchet = Ratchet {
            key: r.arr()?,
            pn: r.u32()?,
            n: r.u32()?,
        };
        let len = usize::try_from(r.u32()?).ok()?;
        let header_len = bytes.len() - r.left();
        let sealed = r.take(len)?;
        (r.done() && sealed_len_ok(len)).then_some(Parsed {
            recipient,
            prekey,
            session,
            ratchet,
            header: &bytes[..header_len],
            sealed,
        })
    })();
    read.ok_or(Error::Malformed)
}

/// The header of an envelope to `recipient` whose sealed text will be
/// `sealed_len` bytes: a first message when `prekey` is there, and a
/// later message of `session` when it is not.
pub(crate) fn header(
    recipient: &[u8; DEVICE_ID],
    prekey: Option<&Prekey>,
    session: &[u8; SESSION_ID],
    ratchet: &Ratchet,
    sealed_len: usize,
) -> Vec<u8> {
    let mut w = W::with_capacity(COMMON + PREKEY_PART + RATCHET_PART + sealed_len);
    w.u8(VERSION);
    match prekey {
        Some(p) => {
            w.u8(KIND_PREKEY)
                .put(recipient)
                .put(&p.identity)
                .put(&p.base)
                .u32(p.signed)
                .u32(p.one_time);
        }
        None => {
            w.u8(KIND_MESSAGE).put(recipient).put(session);
        }
    }
    let len = u32::try_from(sealed_len).expect("at most MAX_PADDED and a tag");
    w.put(&ratchet.key).u32(ratchet.pn).u32(ratchet.n).u32(len);
    w.0
}

/// Who wrote a first message: the sender's device certificate and its
/// Vy-ID certificate.
pub(crate) struct Intro<'a> {
    pub(crate) cert: &'a [u8],
    pub(crate) account_cert: &'a [u8],
}

/// The text to seal: a first message's introduction, the length of
/// `text`, `text`, and zeros to a whole number of blocks. Room is made for
/// the tag, so that sealing never moves the text.
pub(crate) fn pad(intro: Option<&Intro<'_>>, text: &[u8]) -> Zeroizing<Vec<u8>> {
    let head = intro.map_or(0, |i| i.cert.len() + 2 + i.account_cert.len()) + 4;
    let len = (head + text.len()).div_ceil(PAD_BLOCK).max(1) * PAD_BLOCK;
    let mut out = Zeroizing::new(Vec::with_capacity(len + AEAD_TAG));
    if let Some(intro) = intro {
        let mut w = W::with_capacity(head);
        w.put(intro.cert).bytes16(intro.account_cert);
        out.extend_from_slice(&w.0);
    }
    let n = u32::try_from(text.len()).expect("at most MAX_PLAINTEXT");
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(text);
    out.resize(len, 0);
    out
}

/// What [`pad`] made: the introduction of a first message (`prekey`),
/// and the text. The padding must be zeros.
pub(crate) fn unpad(prekey: bool, padded: &[u8]) -> Result<(Option<Intro<'_>>, &[u8]), Error> {
    let mut r = R(padded);
    let read = (|| {
        let intro = if prekey {
            let cert = r.take(DeviceCert::LEN)?;
            let account_cert = r.bytes16()?;
            if account_cert.len() > MAX_ACCOUNT_CERT {
                return None;
            }
            Some(Intro { cert, account_cert })
        } else {
            None
        };
        let n = usize::try_from(r.u32()?).ok()?;
        if n > MAX_PLAINTEXT {
            return None;
        }
        let text = r.take(n)?;
        r.0.iter().all(|b| *b == 0).then_some((intro, text))
    })();
    read.ok_or(Error::Malformed)
}

/// Where an envelope goes, as a relay and a wallet see it without
/// opening it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    /// The device whose queue it belongs in.
    pub recipient: [u8; DEVICE_ID],
    /// Which of the device's sessions opens it.
    pub lookup: Lookup,
}

/// How a device finds the session that opens an envelope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// A first message: the session whose X3DH used this base key, or
    /// none yet ([`crate::Device::accept`]).
    BaseKey([u8; 32]),
    /// A later message: the session with this id.
    Session([u8; SESSION_ID]),
}

/// Where the envelope `bytes` goes, when it is of the form. A relay
/// stores nothing that is not, and stores it in the recipient's queue.
pub fn peek(bytes: &[u8]) -> Result<Route, Error> {
    let p = parse(bytes)?;
    let lookup = match (p.prekey, p.session) {
        (Some(prekey), _) => Lookup::BaseKey(prekey.base),
        (None, Some(session)) => Lookup::Session(session),
        (None, None) => return Err(Error::Malformed),
    };
    Ok(Route {
        recipient: p.recipient,
        lookup,
    })
}
