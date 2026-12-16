//! Brev: the envelope and the session crypto of a messenger on Vy
//! (docs/brev/README.md).
//!
//! **A spike. This code has had no external cryptographic review and must
//! get one before any real use.** The product specification asks for the
//! same ("extern kryptografisk granskning före publik lansering"). Until
//! then nothing here protects a real message.
//!
//! What is here, and nothing more:
//!
//! - [`Device`]: the keys of one device, as the wallet in a client would
//!   hold them (`vy_id::wallet`): an X25519 identity key, an Ed25519 key
//!   that signs for the device, a signed prekey and one-time prekeys, and
//!   a certificate ([`DeviceCert`]) in which the account's key (the Vy-ID
//!   identity key) vouches for the device.
//! - The X3DH handshake as Signal published it ("The X3DH Key Agreement
//!   Protocol", revision 1, 2016): [`Device::initiate`] for the one who
//!   writes first, [`Device::accept`] for the one who answers.
//! - The Double Ratchet as Signal published it ("The Double Ratchet
//!   Algorithm", section 3; revision 4 of 2025 adds a post-quantum part in
//!   section 5, which is not here), with the KDFs its section 7.2
//!   recommends: [`Session`].
//! - A versioned envelope whose every length is checked ([`envelope`]),
//!   what a device publishes for a relay ([`Device::publication`]), the
//!   bundle a relay hands out ([`Published::bundle`]) and the proof a
//!   device gives a relay to fetch its queue ([`Device::prove`]).
//! - A letter's payload ([`payload`], beslut 23): its art, text or the
//!   page's data, sealed with its text.
//! - Sealed sender (steg 1b, beslut 8), as Signal's sealed sender v2 does
//!   it for one recipient: every envelope is sealed to the recipient
//!   device's identity key with the sender's certificates inside, so that
//!   a relay reads the recipient and the length and nothing of who sent
//!   it ([`Device::seal`], [`Device::unseal`], [`Unsealed`]).
//!
//! No primitive is made here. X25519 is curve25519-dalek's clamped
//! Montgomery multiplication (RFC 7748); HKDF, HMAC, SHA-256 and
//! ChaCha20-Poly1305 are ring's; Ed25519 is ed25519-dalek's, verified
//! strictly. Where this code departs from the two specifications it says
//! so where it does it, and docs/brev/README.md lists every departure for
//! the review:
//!
//! 1. A signed prekey is signed by the device's Ed25519 key, which the
//!    account's key certifies, not by the X25519 identity key with XEdDSA.
//! 2. A message key becomes a ChaCha20-Poly1305 key and nonce through
//!    HKDF. Section 3.1 allows a nonce derived with the key, since each
//!    message key is used once; section 7.2 recommends SIV or CBC with
//!    HMAC, which survive a repeated nonce. A point for the review.
//! 3. The Double Ratchet's headers are not encrypted with its section 4's
//!    variant: the whole inner message is sealed in the envelope's outer
//!    layer instead (sealed sender), so that a relay sees the recipient
//!    device and the number of blocks only. The recipient's device id is
//!    in the inner authenticated header and in the outer layer's
//!    associated data, so a first message passed on to another device
//!    does not open there: the misbinding X3DH's section 4.8 warns of.
//! 4. No post-quantum part (PQXDH, SPQR): that is the owner's decision.
//! 5. Sealed sender departs from Signal's as docs/brev/README.md lists:
//!    the sender's certificate is its device certificate and its Vy-ID
//!    certificate, not one the relay issues; the content is sealed with
//!    ChaCha20-Poly1305 and E is fresh rather than derived from a random
//!    M, as there is one recipient; and there is no delivery token: the
//!    relay counts `send` per address, as before.
//!
//! Every signed or derived thing begins with a tag of its own ([`tag`]),
//! so that a signature or a key made for one purpose is never one for
//! another, nor one of Vy-ID's (whose tags begin `vy-id `).
//!
//! Secrets are wiped when they are let go of ([`zeroize`]). What the
//! compiler copies when it moves a value, and what ring keeps inside its
//! own key schedules, is not: zeroize can wipe only the places it is
//! called on.

#![forbid(unsafe_code)]

mod device;
pub mod envelope;
mod keys;
pub mod payload;
mod ratchet;
mod sealed;
mod wire;
mod x3dh;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod review_0111;

pub use device::{bundle_peer, verify_proof, verify_publication, Device, DeviceCert, Published};
pub use envelope::{peek, Lookup};
pub use keys::seeded;
pub use ratchet::Session;
pub use sealed::Unsealed;

/// The first bytes of everything that is signed or derived, one for each
/// purpose. None is a prefix of another or of a Vy-ID tag.
pub mod tag {
    /// A device's certificate, signed by the account's key.
    pub const DEVICE: &[u8] = b"brev device 1\0";
    /// What a device's id is the hash of.
    pub const DEVICE_ID: &[u8] = b"brev device id 1\0";
    /// A signed prekey, signed by the device's key.
    pub const PREKEY: &[u8] = b"brev prekey 1\0";
    /// What a device publishes to a relay, signed by the device's key.
    pub const PUBLISH: &[u8] = b"brev publish 1\0";
    /// A device's proof to a relay that it is the device, by its key.
    pub const RELAY: &[u8] = b"brev relay 1\0";
    /// HKDF info: X3DH's shared secret.
    pub const X3DH: &[u8] = b"brev x3dh 1\0";
    /// HKDF info: a session's id, from the same secret.
    pub const SESSION: &[u8] = b"brev session id 1\0";
    /// The first bytes of a session's associated data.
    pub const AD: &[u8] = b"brev ad 1\0";
    /// HKDF info: the root chain (KDF_RK).
    pub const RATCHET: &[u8] = b"brev ratchet 1\0";
    /// HKDF info: a message key's cipher key and nonce.
    pub const MESSAGE: &[u8] = b"brev message 1\0";
    /// HKDF info: an envelope's content key and nonce, from its ephemeral
    /// key and the recipient's identity key (sealed sender).
    pub const SEALED: &[u8] = b"brev sealed 1\0";
    /// HKDF info: the key of an envelope's sender's tag, from the sender's
    /// identity key and the recipient's.
    pub const SENDER: &[u8] = b"brev sender 1\0";
    /// The key of the generator of a host without a user
    /// ([`crate::seeded`]), before its seed.
    pub const SEEDED: &[u8] = b"brev seeded 1\0";
    /// A device as the wallet keeps it in its file.
    pub const DEVICE_FILE: &[u8; 4] = b"BRD1";
    /// A session as the wallet keeps it in its file: since steg 1b
    /// without the introduction a first message carried (`BRS1`).
    pub const SESSION_FILE: &[u8; 4] = b"BRS2";
}

/// The version of every format here: the first byte of each.
pub const VERSION: u8 = 1;
/// The length of a device's id.
pub const DEVICE_ID: usize = 16;
/// The length of a session's id.
pub const SESSION_ID: usize = 16;
/// The most bytes of what a message seals: a letter's payload, its art
/// and at most [`payload::MAX_TEXT`] bytes of text (beslut 23).
pub const MAX_PLAINTEXT: usize = payload::MAX_TEXT + 1;
/// A sealed message is padded to a whole number of these, so that its
/// length says less of the text.
pub const PAD_BLOCK: usize = 160;
/// The most message keys one received message may skip in a chain
/// (MAX_SKIP in the Double Ratchet).
pub const MAX_SKIP: u32 = 1000;
/// The most skipped message keys a session keeps: a new one takes the
/// place of the oldest.
pub const MAX_SKIPPED: usize = 1000;
/// The most one-time prekeys a device holds unused.
pub const MAX_ONE_TIME: usize = 100;
/// The longest origin a proof or a publication is made for.
pub const MAX_ORIGIN: usize = 255;
/// The longest challenge from a relay.
pub const MAX_CHALLENGE: usize = 1024;
/// The longest Vy-ID certificate a device carries.
pub const MAX_ACCOUNT_CERT: usize = 1024;

/// Why something was not done. No variant carries a secret or a byte of
/// a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not of the form: a length does not hold, a field is
    /// out of its range, or there is more or less than there should be.
    Malformed,
    /// A version this code does not read.
    Version,
    /// The envelope is for another device.
    WrongRecipient,
    /// The envelope is for another session of this device.
    WrongSession,
    /// A signature does not hold.
    Signature,
    /// The signed or the one-time prekey a first message names is not
    /// held, or no longer.
    UnknownPreKey,
    /// A first message whose base key this device has already taken.
    Replay,
    /// A public key that gives a shared secret of zeros (a point of low
    /// order).
    BadKey,
    /// The message does not open: it was changed, or is not for this key.
    Decrypt,
    /// The message's key was used already, or was dropped: a message seen
    /// before, or one too old.
    OldMessage,
    /// Opening the message would skip more than [`MAX_SKIP`] keys.
    TooManySkipped,
    /// The text is longer than [`MAX_PLAINTEXT`], or an origin or a
    /// challenge longer than its limit.
    TooLarge,
    /// The session cannot send yet, or has sent all it can.
    NotReady,
    /// The operating system gave no randomness.
    Random,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::Malformed => "malformed",
            Error::Version => "a version this code does not read",
            Error::WrongRecipient => "the envelope is for another device",
            Error::WrongSession => "the envelope is for another session",
            Error::Signature => "a signature does not hold",
            Error::UnknownPreKey => "the prekey is not held",
            Error::Replay => "a first message seen before",
            Error::BadKey => "a public key of low order",
            Error::Decrypt => "the message does not open",
            Error::OldMessage => "the message's key is used or dropped",
            Error::TooManySkipped => "too many skipped messages",
            Error::TooLarge => "too large",
            Error::NotReady => "the session cannot send",
            Error::Random => "no randomness",
        })
    }
}

impl std::error::Error for Error {}
