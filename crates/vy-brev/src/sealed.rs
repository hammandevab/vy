//! Sealed sender (docs/brev/README.md, steg 1b, beslut 8): the outer layer
//! of every envelope, which hides who sent it from the relay and proves it
//! to the recipient.
//!
//! As Signal's sealed sender v2 does it for one recipient
//! (`sealed_sender_multi_recipient_encrypt` in libsignal), with the
//! departures docs/brev/README.md lists:
//!
//! - E is a fresh X25519 key. The content (the sender's device
//!   certificate, its Vy-ID certificate and the inner message, padded) is
//!   sealed with ChaCha20-Poly1305 under a key and nonce from HKDF of
//!   DH(E, IK_R), the recipient's identity key; the envelope's head
//!   (version, kind, recipient, E) is its associated data.
//! - The sender's tag is 16 bytes of HMAC-SHA-256 over the head and the
//!   sealed content, under a key from HKDF of DH(IK_S, IK_R) with E, IK_S
//!   and IK_R in the info: only the holder of the sender's identity key (or
//!   the recipient's) makes it. The recipient reads IK_S from the device
//!   certificate in the content, and takes the envelope only when the tag
//!   holds and the certificate's signature does.
//!
//! What the relay reads is the recipient's device, E, the tag and the
//! number of blocks. Who sent it, the session and the inner header are in
//! the sealed content.

use crate::device::DeviceCert;
use crate::envelope::{self, Lookup};
use crate::keys::{open_content, same_tag, seal_content, sender_tag, KeyPair, Secret};
use crate::{Error, DEVICE_ID, VERSION};
use zeroize::Zeroizing;

/// An envelope whose outer layer its recipient has opened: who sent it,
/// as its certificates say and its tag proves, and the inner message, not
/// opened yet. Only [`crate::Device::unseal`] makes one, so a session that
/// is given one knows that the sender's tag held.
pub struct Unsealed {
    sender: DeviceCert,
    account_cert: Vec<u8>,
    inner: Zeroizing<Vec<u8>>,
    lookup: Lookup,
}

impl Unsealed {
    /// The sender's device: its certificate, whose signature by its
    /// account's key holds, and whose identity key sealed the envelope.
    /// Whether that account is who it should be is the caller's to check,
    /// against the Vy-ID certificate and what it has pinned.
    pub fn sender(&self) -> &DeviceCert {
        &self.sender
    }

    /// The sender's Vy-ID certificate, as the envelope carries it: unread
    /// here (`vy_id::verify_cert` reads it).
    pub fn account_cert(&self) -> &[u8] {
        &self.account_cert
    }

    /// How the recipient finds the session that opens the inner message.
    pub fn lookup(&self) -> Lookup {
        self.lookup
    }

    /// The inner message.
    pub(crate) fn inner(&self) -> &[u8] {
        &self.inner
    }
}

/// What sealing an envelope needs before anything else is changed: the
/// ephemeral key and the two X25519 outputs. Made first, so that a
/// failure leaves the session's chain where it was.
pub(crate) struct Wrap {
    ephemeral: KeyPair,
    to_recipient: Secret<32>,
    from_sender: Secret<32>,
}

/// The keys to seal an envelope from the device whose identity key is
/// `identity` to the device of `recipient`.
pub(crate) fn prepare(identity: &KeyPair, recipient: &DeviceCert) -> Result<Wrap, Error> {
    let ephemeral = KeyPair::generate()?;
    let to_recipient = ephemeral.dh(&recipient.identity)?;
    let from_sender = identity.dh(&recipient.identity)?;
    Ok(Wrap {
        ephemeral,
        to_recipient,
        from_sender,
    })
}

/// The envelope of the inner message `inner` from the device `sender`,
/// whose Vy-ID certificate is `account_cert` with the bytes it takes in
/// the content ([`envelope::pad`]), to the device `recipient`.
pub(crate) fn wrap(
    keys: Wrap,
    sender: &DeviceCert,
    account_cert: (&[u8], usize),
    recipient: &DeviceCert,
    inner: &[u8],
) -> Vec<u8> {
    let e = keys.ephemeral.public();
    let mut content = envelope::pad(&sender.to_bytes(), account_cert, inner);
    let mut out =
        Vec::with_capacity(envelope::SEALED_HEAD + envelope::SENDER_TAG + content.len() + 16);
    out.push(VERSION);
    out.push(envelope::KIND_SEALED);
    out.extend_from_slice(&recipient.id());
    out.extend_from_slice(&e);
    seal_content(
        &keys.to_recipient,
        &e,
        &recipient.identity,
        &out,
        &mut content,
    );
    let tag = sender_tag(
        &keys.from_sender,
        (&e, &sender.identity, &recipient.identity),
        &out,
        &content,
    );
    out.extend_from_slice(&tag);
    out.extend_from_slice(&content);
    out
}

/// The envelope `bytes`, opened by the device `me` whose identity key is
/// `identity`: it must be for `me`, its content must open, its device
/// certificate's signature must hold, its tag must be that certificate's
/// identity key's, and its inner message must be of the form, for `me`,
/// and, when it is a first message, from the same identity key. Nothing
/// is changed anywhere: what it opens to is for a session or the device to
/// take.
pub(crate) fn unwrap(
    identity: &KeyPair,
    me: &[u8; DEVICE_ID],
    bytes: &[u8],
) -> Result<Unsealed, Error> {
    let outer = envelope::parse_outer(bytes)?;
    if &outer.recipient != me {
        return Err(Error::WrongRecipient);
    }
    let to_recipient = identity.dh(&outer.ephemeral)?;
    let content = open_content(
        &to_recipient,
        &outer.ephemeral,
        &identity.public(),
        outer.head,
        outer.sealed,
    )?;
    let parts = envelope::unpad(&content)?;
    let sender = DeviceCert::verify(parts.cert)?;
    let from_sender = identity.dh(&sender.identity)?;
    let tag = sender_tag(
        &from_sender,
        (&outer.ephemeral, &sender.identity, &identity.public()),
        outer.head,
        outer.sealed,
    );
    if !same_tag(&tag, &outer.tag) {
        return Err(Error::Signature);
    }
    let parsed = envelope::parse(parts.inner)?;
    if &parsed.recipient != me {
        return Err(Error::WrongRecipient);
    }
    let lookup = match (parsed.prekey, parsed.session) {
        (Some(prekey), _) => {
            if prekey.identity != sender.identity {
                // X3DH would run with another identity key than the one
                // that sealed the envelope: nobody vouches for it.
                return Err(Error::Signature);
            }
            Lookup::BaseKey(prekey.base)
        }
        (None, Some(session)) => Lookup::Session(session),
        (None, None) => return Err(Error::Malformed),
    };
    Ok(Unsealed {
        sender,
        account_cert: parts.account_cert.to_vec(),
        inner: Zeroizing::new(parts.inner.to_vec()),
        lookup,
    })
}

/// For the tests: the content of an envelope sealed with the given keys,
/// whoever they are. A test makes one that a real sender would not, to see
/// that the recipient refuses it.
#[cfg(test)]
pub(crate) fn wrap_as(
    identity: &KeyPair,
    sender: &DeviceCert,
    account_cert: &[u8],
    recipient: &DeviceCert,
    inner: &[u8],
) -> Vec<u8> {
    wrap(
        prepare(identity, recipient).expect("keys of the form"),
        sender,
        (account_cert, account_cert.len()),
        recipient,
        inner,
    )
}
