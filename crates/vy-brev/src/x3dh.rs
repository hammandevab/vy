//! X3DH ("The X3DH Key Agreement Protocol", Signal, revision 1, 2016),
//! section 3.3 for the one who writes first and 3.4 for the one who
//! answers, with X25519 and SHA-256:
//!
//! - DH1 = DH(IK_A, SPK_B), DH2 = DH(EK_A, IK_B), DH3 = DH(EK_A, SPK_B),
//!   and DH4 = DH(EK_A, OPK_B) when the bundle had a one-time prekey.
//! - SK = HKDF(salt = 32 zero bytes, input = 32 bytes of 0xFF and the DH
//!   outputs in that order, info = [`tag::X3DH`]), 32 bytes.
//! - AD = [`tag::AD`], IK_A and IK_B.
//!
//! The same input with the info [`tag::SESSION`] gives the session's id,
//! 16 bytes that both ends know and a relay sees: it says which messages
//! belong together and nothing of the key.
//!
//! The signed prekey's signature is checked before this, by the device
//! key that the account certifies ([`crate::Device::initiate`]); that is
//! where this departs from section 3.3, which signs with XEdDSA.

use crate::keys::{hkdf, KeyPair, Secret};
use crate::{tag, Error, SESSION_ID};
use zeroize::Zeroizing;

/// What X3DH gives both ends.
pub(crate) struct Shared {
    /// SK, the first root key of the Double Ratchet.
    pub(crate) sk: Secret<32>,
    /// The session's id.
    pub(crate) id: [u8; SESSION_ID],
    /// The associated data of every message in the session.
    pub(crate) ad: Vec<u8>,
}

/// The F of section 2.2 for X25519: 32 bytes of 0xFF.
const F: [u8; 32] = [0xFF; 32];

fn derive(dh: &[Secret<32>], ik_a: &[u8; 32], ik_b: &[u8; 32]) -> Shared {
    let mut ikm = Zeroizing::new(Vec::with_capacity(32 * 5));
    ikm.extend_from_slice(&F);
    for out in dh {
        ikm.extend_from_slice(&out.0);
    }
    let sk = hkdf::<32>(&[0u8; 32], &ikm, tag::X3DH);
    let id = hkdf::<SESSION_ID>(&[0u8; 32], &ikm, tag::SESSION);
    Shared {
        sk,
        id: id.0,
        ad: [tag::AD, &ik_a[..], &ik_b[..]].concat(),
    }
}

/// X3DH for the one who writes first: `identity` is IK_A, `base` EK_A,
/// and the rest the bundle's keys.
pub(crate) fn initiator(
    identity: &KeyPair,
    base: &KeyPair,
    their_identity: &[u8; 32],
    their_signed: &[u8; 32],
    their_one_time: Option<&[u8; 32]>,
) -> Result<Shared, Error> {
    // Room for all four first: a vector that grew would leave a copy of
    // a secret behind in the memory it let go of.
    let mut dh = Vec::with_capacity(4);
    dh.push(identity.dh(their_signed)?);
    dh.push(base.dh(their_identity)?);
    dh.push(base.dh(their_signed)?);
    if let Some(key) = their_one_time {
        dh.push(base.dh(key)?);
    }
    Ok(derive(&dh, &identity.public(), their_identity))
}

/// X3DH for the one who answers: `identity` is IK_B, `signed` SPK_B,
/// `one_time` OPK_B, and the rest the first message's keys.
pub(crate) fn responder(
    identity: &KeyPair,
    signed: &KeyPair,
    one_time: Option<&KeyPair>,
    their_identity: &[u8; 32],
    their_base: &[u8; 32],
) -> Result<Shared, Error> {
    let mut dh = Vec::with_capacity(4);
    dh.push(signed.dh(their_identity)?);
    dh.push(identity.dh(their_base)?);
    dh.push(signed.dh(their_base)?);
    if let Some(pair) = one_time {
        dh.push(pair.dh(their_base)?);
    }
    Ok(derive(&dh, their_identity, &identity.public()))
}
