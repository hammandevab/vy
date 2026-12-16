//! The envelope: what a relay stores and forwards for a device, and
//! nothing a relay could open, nor anything that says who sent it (sealed
//! sender, docs/brev/README.md, steg 1b and beslut 8).
//!
//! Every number is little-endian, and every length is checked against
//! the bytes there are: an envelope is exactly as long as its fields say,
//! or it is [`Error::Malformed`].
//!
//! An envelope has two layers. The outer one is all a relay reads:
//!
//! | Bytes | Field |
//! | --- | --- |
//! | 1 | version, [`crate::VERSION`] |
//! | 1 | kind: [`KIND_SEALED`], the only one an envelope has |
//! | 16 | the recipient device's id |
//! | 32 | an ephemeral X25519 key, fresh for each envelope |
//! | 16 | the sender's tag: that the sender's identity key sealed it |
//! | rest | the sealed content: ChaCha20-Poly1305 with a 16-byte tag |
//!
//! The content is a whole number of [`PAD_BLOCK`] bytes: the sender's
//! device certificate ([`DeviceCert`]), its Vy-ID certificate with its
//! length in two bytes, the inner message with its length in four, and
//! zeros. A later message is padded as if its header were a first
//! message's, so that the two are as long for the same text and sender,
//! and every message as if its Vy-ID certificate took the room the wallet
//! gives ([`crate::Device::set_account_cert`]), so that two senders of one
//! ID service are as long for the same text whatever their names.
//! How it is sealed is in [`crate::sealed`].
//!
//! The inner message is the Double Ratchet's, unpadded, read only by the
//! recipient's wallet once the outer layer has opened:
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
//! Everything before the sealed text is the inner header. It is
//! authenticated: the session's associated data and the whole header are
//! the AEAD's associated data, so a changed byte anywhere makes the
//! message not open.

use crate::device::DeviceCert;
use crate::keys::AEAD_TAG;
use crate::wire::{R, W};
use crate::{Error, DEVICE_ID, MAX_ACCOUNT_CERT, MAX_PLAINTEXT, PAD_BLOCK, SESSION_ID, VERSION};
use zeroize::Zeroizing;

/// The kind of a first message: it carries X3DH's part.
pub const KIND_PREKEY: u8 = 1;
/// The kind of every later message.
pub const KIND_MESSAGE: u8 = 2;
/// The kind of an envelope: a message sealed with its sender inside.
pub const KIND_SEALED: u8 = 3;
/// The bytes of the version, the kind and the recipient.
const COMMON: usize = 2 + DEVICE_ID;
/// The bytes of X3DH's part of a first message.
pub(crate) const PREKEY_PART: usize = 32 + 32 + 4 + 4;
/// The bytes of the ratchet's part, with the length of the sealed text.
const RATCHET_PART: usize = 32 + 4 + 4 + 4;
/// The most bytes of an inner message: a first message with the longest
/// text.
pub(crate) const MAX_INNER: usize = COMMON + PREKEY_PART + RATCHET_PART + MAX_PLAINTEXT + AEAD_TAG;
/// The bytes of an envelope before its sender's tag: what the content's
/// AEAD authenticates with it.
pub(crate) const SEALED_HEAD: usize = COMMON + 32;
/// The length of the sender's tag.
pub(crate) const SENDER_TAG: usize = 16;
/// The most bytes of a padded content: the device certificate, the
/// longest Vy-ID certificate and inner message with their lengths,
/// rounded up to a whole block.
pub const MAX_PADDED: usize =
    (DeviceCert::LEN + 2 + MAX_ACCOUNT_CERT + 4 + MAX_INNER).div_ceil(PAD_BLOCK) * PAD_BLOCK;
/// The most bytes of an envelope: what a relay may refuse beyond.
pub const MAX_ENVELOPE: usize = SEALED_HEAD + SENDER_TAG + MAX_PADDED + AEAD_TAG;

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

/// An inner message read, with nothing opened.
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

/// The inner message `bytes`, read and length-checked, with nothing
/// opened: its sealed text is a text of at most [`MAX_PLAINTEXT`] bytes
/// and its tag.
pub(crate) fn parse(bytes: &[u8]) -> Result<Parsed<'_>, Error> {
    match bytes.first() {
        None => return Err(Error::Malformed),
        Some(&v) if v != VERSION => return Err(Error::Version),
        Some(_) => {}
    }
    if bytes.len() > MAX_INNER {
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
        (r.done() && (AEAD_TAG..=MAX_PLAINTEXT + AEAD_TAG).contains(&len)).then_some(Parsed {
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

/// The header of an inner message to `recipient` whose sealed text will
/// be `sealed_len` bytes: a first message when `prekey` is there, and a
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
    let len = u32::try_from(sealed_len).expect("at most MAX_PLAINTEXT and a tag");
    w.put(&ratchet.key).u32(ratchet.pn).u32(ratchet.n).u32(len);
    w.0
}

/// The content of an envelope, to seal: the sender's device certificate
/// `cert`, its Vy-ID certificate with the bytes `room` it takes, the
/// inner message `inner`, and zeros to a whole number of blocks. A later
/// message is padded as if its header were a first message's, so that a
/// relay cannot tell a new conversation from one that goes on by the
/// length; and as if the Vy-ID certificate took `room` bytes, so that a
/// shorter name is not a shorter envelope (granskning 0111, fynd 6). Room
/// is made for the tag, so that sealing never moves the content.
pub(crate) fn pad(
    cert: &[u8],
    (account_cert, room): (&[u8], usize),
    inner: &[u8],
) -> Zeroizing<Vec<u8>> {
    let later = inner.get(1) == Some(&KIND_MESSAGE);
    let as_first = if later { PREKEY_PART - SESSION_ID } else { 0 };
    let as_longest = room.saturating_sub(account_cert.len());
    let head = cert.len() + 2 + account_cert.len() + 4;
    let len = (head + inner.len() + as_first + as_longest)
        .div_ceil(PAD_BLOCK)
        .max(1)
        * PAD_BLOCK;
    let mut out = Zeroizing::new(Vec::with_capacity(len + AEAD_TAG));
    let mut w = W::with_capacity(head);
    w.put(cert).bytes16(account_cert);
    out.extend_from_slice(&w.0);
    let n = u32::try_from(inner.len()).expect("at most MAX_INNER");
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(inner);
    out.resize(len, 0);
    out
}

/// What [`pad`] made: the sender's device certificate, its Vy-ID
/// certificate and the inner message. The padding must be zeros.
pub(crate) struct Content<'a> {
    pub(crate) cert: &'a [u8],
    pub(crate) account_cert: &'a [u8],
    pub(crate) inner: &'a [u8],
}

/// [`pad`] undone.
pub(crate) fn unpad(padded: &[u8]) -> Result<Content<'_>, Error> {
    let mut r = R(padded);
    let read = (|| {
        let cert = r.take(DeviceCert::LEN)?;
        let account_cert = r.bytes16()?;
        if account_cert.len() > MAX_ACCOUNT_CERT {
            return None;
        }
        let n = usize::try_from(r.u32()?).ok()?;
        if n > MAX_INNER {
            return None;
        }
        let inner = r.take(n)?;
        r.0.iter().all(|b| *b == 0).then_some(Content {
            cert,
            account_cert,
            inner,
        })
    })();
    read.ok_or(Error::Malformed)
}

/// An envelope's outer layer read, with nothing opened.
pub(crate) struct Outer<'a> {
    pub(crate) recipient: [u8; DEVICE_ID],
    /// The ephemeral key.
    pub(crate) ephemeral: [u8; 32],
    /// The sender's tag.
    pub(crate) tag: [u8; SENDER_TAG],
    /// The version, the kind, the recipient and the ephemeral key: the
    /// content's associated data.
    pub(crate) head: &'a [u8],
    /// The sealed content and its tag.
    pub(crate) sealed: &'a [u8],
}

/// The envelope `bytes`, its outer layer read and length-checked, with
/// nothing opened: the sealed content is whole blocks and a tag, within
/// [`MAX_PADDED`].
pub(crate) fn parse_outer(bytes: &[u8]) -> Result<Outer<'_>, Error> {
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
        if r.u8()? != KIND_SEALED {
            return None;
        }
        let recipient = r.arr()?;
        let ephemeral = r.arr()?;
        let tag = r.arr()?;
        let len = r.left();
        let ok = len >= PAD_BLOCK + AEAD_TAG
            && (len - AEAD_TAG).is_multiple_of(PAD_BLOCK)
            && len - AEAD_TAG <= MAX_PADDED;
        ok.then_some(Outer {
            recipient,
            ephemeral,
            tag,
            head: &bytes[..SEALED_HEAD],
            sealed: r.0,
        })
    })();
    read.ok_or(Error::Malformed)
}

/// How a device finds the session that opens an envelope, once its outer
/// layer has opened ([`crate::Unsealed::lookup`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// A first message: the session whose X3DH used this base key, or
    /// none yet ([`crate::Device::accept_checked`]).
    BaseKey([u8; 32]),
    /// A later message: the session with this id.
    Session([u8; SESSION_ID]),
}

/// The device whose queue the envelope `bytes` belongs in, when it is of
/// the form: all a relay can read of it. A relay stores nothing that is
/// not of the form, and stores it in that device's queue. An inner
/// message on its own is not of the form: it would show its sender.
pub fn peek(bytes: &[u8]) -> Result<[u8; DEVICE_ID], Error> {
    parse_outer(bytes).map(|o| o.recipient)
}
