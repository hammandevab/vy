//! Vy-ID: who the person in front of a Vy client is, said so that a
//! page's server can check it (docs/identitet/README.md).
//!
//! An identity is an Ed25519 key that the client holds, as a wallet holds
//! one. An account at an ID service keeps three things for it: the name
//! the person chose, the key sealed under the person's password so that
//! another computer can fetch and open it, and the service's word on who
//! the key belongs to, a certificate ([`Cert`]) that it signs and renews.
//! The service never sees the password or the key ([`client`]).
//!
//! A page that may know who its reader is asks the client to sign a
//! challenge from the page's server. What the server gets back is an
//! assertion: the certificate and the identity key's signature over the
//! page's origin and the challenge. [`verify_assertion`] is all a server
//! needs, with the keys of the ID services it trusts: no secret, no
//! account and no call to anyone.
//!
//! Every signed thing begins with a tag of its own ([`tag`]), so that a
//! signature made for one purpose is never one for another.

#![forbid(unsafe_code)]

#[cfg(feature = "client")]
pub mod brev;
#[cfg(feature = "client")]
pub mod client;
#[cfg(feature = "client")]
pub mod keep;
pub mod service;
#[cfg(feature = "client")]
pub mod wallet;
mod wire;

use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use wire::{R, W};

/// An account's number: 16 random bytes that never change, whatever
/// becomes of its name, its password or its key. What a page's server
/// keeps a person's things under.
pub type Uid = [u8; 16];

/// The fewest and the most characters of a name.
pub const NAME_MIN: usize = 3;
/// See [`NAME_MIN`].
pub const NAME_MAX: usize = 20;
/// The fewest characters of a password. A length, and nothing about which
/// characters: a long phrase is the strong password.
pub const PASSWORD_MIN: usize = 10;
/// The most bytes of a challenge in an assertion.
pub const CHALLENGE_MAX: usize = 1024;
/// How far behind a certificate's own clock a server's may be, in seconds.
pub const SKEW_S: u64 = 300;

/// Whether `name` may be an account's name: [`NAME_MIN`] to [`NAME_MAX`]
/// of `a`–`z`, `0`–`9` and `_`, the first a letter. One spelling a name:
/// no capitals and no letters that look like others.
pub fn name_ok(name: &str) -> bool {
    let b = name.as_bytes();
    (NAME_MIN..=NAME_MAX).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}

/// The first bytes of everything that is signed, one for each purpose.
pub mod tag {
    /// A certificate, by the service's key.
    pub const CERT: &[u8] = b"vy-id cert 1\0";
    /// An assertion, by the identity key.
    pub const ASSERT: &[u8] = b"vy-id assert 1\0";
    /// A nonce, by the service's key, for itself.
    pub const NONCE: &[u8] = b"vy-id nonce 1\0";
    /// A new account, by the identity key.
    pub const REGISTER: &[u8] = b"vy-id register 1\0";
    /// A login, by the key the password gives.
    pub const LOGIN: &[u8] = b"vy-id login 1\0";
    /// A certificate asked for again, by the identity key.
    pub const RENEW: &[u8] = b"vy-id renew 1\0";
    /// A new password, by the identity key.
    pub const PASSWORD: &[u8] = b"vy-id password 1\0";
    /// The account removed, by the identity key.
    pub const DELETE: &[u8] = b"vy-id delete 1\0";
    /// What a service answers about a name it does not have, by its key.
    pub const DECOY: &[u8] = b"vy-id decoy 1\0";
    /// What is sealed with the identity key (not signed: the seal's own
    /// associated data).
    pub const SEAL: &[u8] = b"vy-id seal 1\0";
    /// A browser asks for a code to be paired with an account, by its web
    /// key (docs/webb/W4.md, step C; SPEC-7.2.7).
    pub const WEBB_BEGIN: &[u8] = b"vy-id webb begin 1\0";
    /// A paired browser asks for a web certificate, by its web key.
    pub const WEBB_CERT: &[u8] = b"vy-id webb cert 1\0";
    /// A browser ends its pairing, by its web key.
    pub const WEBB_END: &[u8] = b"vy-id webb end 1\0";
    /// A browser asks for a name to be held while a passkey is made, by its
    /// web key, as the rest here (docs/identitet/README.md, SPEC-7.2.11).
    pub const PK_NAME: &[u8] = b"vy-id passkey name 1\0";
    /// An account with a passkey.
    pub const PK_REGISTER: &[u8] = b"vy-id passkey register 1\0";
    /// A passkey's answer, brought by the browser it logs in.
    pub const PK_LOGIN: &[u8] = b"vy-id passkey login 1\0";
    /// One more passkey is about to be made.
    pub const PK_ADDING: &[u8] = b"vy-id passkey adding 1\0";
    /// One more passkey.
    pub const PK_ADD: &[u8] = b"vy-id passkey add 1\0";
    /// What the account has.
    pub const PK_LIST: &[u8] = b"vy-id passkey list 1\0";
    /// A passkey or a browser removed.
    pub const PK_REMOVE: &[u8] = b"vy-id passkey remove 1\0";
    /// The account removed.
    pub const PK_DELETE: &[u8] = b"vy-id passkey delete 1\0";
    /// A code for the program VyberWeb to take an account with that was made
    /// in a browser, asked for by a browser of it.
    pub const PK_CODE: &[u8] = b"vy-id passkey code 1\0";
    /// The program takes it: a password and an identity, by that identity.
    pub const CLAIM: &[u8] = b"vy-id claim 1\0";
    /// What a page of the service's own site asks the site for, by the web
    /// key of a browser that is logged in there.
    pub const SITE: &[u8] = b"vy-id site 1\0";
    /// A pass for another site, by the service's key (SPEC-7.2.12).
    pub const PASS: &[u8] = b"vy-id pass 1\0";
}

/// How sure the service is of who holds the account.
pub mod level {
    /// A name and a password, and nothing known of the person.
    pub const PASSWORD: u8 = 1;
    /// A name and a passkey, and nothing known of the person.
    pub const PASSKEY: u8 = 2;
}

/// How a password becomes a key: Argon2id (RFC 9106, version 1.3) with
/// this much memory in KiB, this many passes and this many lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kdf {
    /// Memory in KiB.
    pub m_kib: u32,
    /// Passes.
    pub t: u32,
    /// Lanes.
    pub p: u32,
}

impl Kdf {
    /// What a new account gets: 64 MiB and three passes, RFC 9106's
    /// second recommendation with one lane.
    pub const DEFAULT: Kdf = Kdf {
        m_kib: 64 * 1024,
        t: 3,
        p: 1,
    };
    /// The least an account may have: 19 MiB and two passes.
    pub const LEAST: Kdf = Kdf {
        m_kib: 19 * 1024,
        t: 2,
        p: 1,
    };
    /// Its length in a message.
    pub const LEN: usize = 12;

    /// Whether a client works with it and a service keeps it: no weaker
    /// than [`Kdf::LEAST`], and no heavier than a gigabyte, ten passes
    /// and four lanes, so that neither side can be made to give a password
    /// away cheaply or to work without end.
    pub fn acceptable(&self) -> bool {
        (Kdf::LEAST.m_kib..=1024 * 1024).contains(&self.m_kib)
            && (Kdf::LEAST.t..=10).contains(&self.t)
            && (1..=4).contains(&self.p)
    }

    pub(crate) fn write(&self, w: &mut W) {
        w.u32(self.m_kib).u32(self.t).u32(self.p);
    }

    pub(crate) fn read(r: &mut R<'_>) -> Option<Kdf> {
        Some(Kdf {
            m_kib: r.u32()?,
            t: r.u32()?,
            p: r.u32()?,
        })
    }
}

/// Why something was not believed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The bytes are not what they should be.
    Malformed,
    /// A signature does not hold.
    Signature,
    /// The certificate's time is over.
    Expired,
    /// The certificate is from a time that has not come.
    Early,
    /// The certificate is by a service that is not among those trusted.
    Issuer,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::Malformed => "malformed",
            Error::Signature => "a signature does not hold",
            Error::Expired => "the certificate has expired",
            Error::Early => "the certificate is not valid yet",
            Error::Issuer => "the certificate's issuer is not trusted",
        })
    }
}

impl std::error::Error for Error {}

/// A service's word on an account: that the key `key` belongs to the
/// account `uid`, which goes by `name`, from `issued` to `expires`
/// (seconds since 1970), as sure as `level` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cert {
    /// How sure the service is ([`level`]).
    pub level: u8,
    /// The account.
    pub uid: Uid,
    /// The identity's public key.
    pub key: [u8; 32],
    /// From when it holds.
    pub issued: u64,
    /// Until when.
    pub expires: u64,
    /// The account's name.
    pub name: String,
    /// The service: its host, with the port when it is not 443.
    pub issuer: String,
}

/// The first bytes of a certificate.
const CERT_MAGIC: &[u8; 4] = b"VYC1";
/// The first bytes of an assertion.
const ASSERT_MAGIC: &[u8; 4] = b"VYA1";

impl Cert {
    /// The bytes the service signs.
    pub fn body(&self) -> Vec<u8> {
        let mut w = W::new();
        w.put(CERT_MAGIC)
            .u8(self.level)
            .put(&self.uid)
            .put(&self.key)
            .u64(self.issued)
            .u64(self.expires)
            .str8(self.name.as_bytes())
            .str8(self.issuer.as_bytes());
        w.0
    }

    /// The certificate as it travels: the body and the service's
    /// signature over [`tag::CERT`] and the body.
    pub fn signed(&self, issuer: &SigningKey) -> Vec<u8> {
        let mut out = self.body();
        let sig = issuer.sign(&[tag::CERT, &out].concat());
        out.extend_from_slice(&sig.to_bytes());
        out
    }

    /// What a signed certificate says, its body and its signature, with
    /// nothing checked but its form: whoever reads it has checked the
    /// signature already, or is about to ([`verify_cert`]).
    pub fn parse(signed: &[u8]) -> Result<(Cert, &[u8], [u8; 64]), Error> {
        let mut r = R(signed);
        let read = (|| {
            if r.take(4)? != CERT_MAGIC {
                return None;
            }
            let cert = Cert {
                level: r.u8()?,
                uid: r.arr()?,
                key: r.arr()?,
                issued: r.u64()?,
                expires: r.u64()?,
                name: String::from_utf8(r.str8()?.to_vec()).ok()?,
                issuer: String::from_utf8(r.str8()?.to_vec()).ok()?,
            };
            let sig: [u8; 64] = r.arr()?;
            (r.done() && name_ok(&cert.name)).then_some((cert, sig))
        })();
        let (cert, sig) = read.ok_or(Error::Malformed)?;
        Ok((cert, &signed[..signed.len() - 64], sig))
    }
}

/// Whether `sig` is `key`'s signature over the parts of `message` in a
/// row. Strict: no signature or key of a form that could be read two ways.
pub(crate) fn signed_by(key: &[u8; 32], message: &[&[u8]], sig: &[u8; 64]) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(key) else {
        return false;
    };
    let sig = ed25519_dalek::Signature::from_bytes(sig);
    key.verify_strict(&message.concat(), &sig).is_ok()
}

/// What a signed certificate says, when `issuer_key` signed it and `now`
/// (seconds since 1970) is within its time. A clock up to [`SKEW_S`]
/// behind the service's is allowed for.
pub fn verify_cert(signed: &[u8], issuer_key: &[u8; 32], now: u64) -> Result<Cert, Error> {
    let (cert, body, sig) = Cert::parse(signed)?;
    if !signed_by(issuer_key, &[tag::CERT, body], &sig) {
        return Err(Error::Signature);
    }
    if now.saturating_add(SKEW_S) < cert.issued {
        return Err(Error::Early);
    }
    if now >= cert.expires {
        return Err(Error::Expired);
    }
    Ok(cert)
}

/// A service a server trusts to say who people are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Issuer<'a> {
    /// Its host, as its certificates name it.
    pub host: &'a str,
    /// The key it signs them with.
    pub key: [u8; 32],
}

/// What the identity key signs in an assertion: the page's origin, the
/// server's challenge and the certificate it is shown with.
pub(crate) fn assert_message(origin: &str, challenge: &[u8], signed_cert: &[u8]) -> Vec<u8> {
    let mut w = W::new();
    w.put(tag::ASSERT)
        .str8(origin.as_bytes())
        .bytes16(challenge)
        .put(&Sha256::digest(signed_cert));
    w.0
}

/// An assertion of the identity `seed` with its certificate, for the page
/// at `origin` and its server's `challenge`. None for an origin or a
/// challenge a server would not take ([`verify_assertion`]): what does
/// not fit is not cut to fit, and a part of it signed.
#[cfg(feature = "client")]
pub(crate) fn assertion(
    seed: &[u8; 32],
    signed_cert: &[u8],
    origin: &str,
    challenge: &[u8],
) -> Option<Vec<u8>> {
    if origin.len() > 255 || challenge.is_empty() || challenge.len() > CHALLENGE_MAX {
        return None;
    }
    let sig = SigningKey::from_bytes(seed).sign(&assert_message(origin, challenge, signed_cert));
    let mut w = W::new();
    w.put(ASSERT_MAGIC)
        .bytes16(signed_cert)
        .put(&sig.to_bytes());
    Some(w.0)
}

/// Who an assertion is from, for a server to call when a page hands it
/// one. It holds when all of this does: its certificate is by one of
/// `issuers` and within its time at `now` (seconds since 1970), and the
/// certificate's key signed this server's `origin` (`vy://host[:port]`,
/// the address its pages are read at) and the `challenge` it gave the
/// page.
///
/// The challenge is the server's to make and to remember: fresh random
/// bytes for each question, taken once. That is what makes an assertion
/// somebody overheard worth nothing a second time.
pub fn verify_assertion(
    assertion: &[u8],
    origin: &str,
    challenge: &[u8],
    now: u64,
    issuers: &[Issuer<'_>],
) -> Result<Cert, Error> {
    if origin.len() > 255 || challenge.is_empty() || challenge.len() > CHALLENGE_MAX {
        return Err(Error::Malformed);
    }
    let mut r = R(assertion);
    let read = (|| {
        if r.take(4)? != ASSERT_MAGIC {
            return None;
        }
        let cert = r.bytes16()?;
        let sig: [u8; 64] = r.arr()?;
        r.done().then_some((cert, sig))
    })();
    let (signed_cert, sig) = read.ok_or(Error::Malformed)?;
    let (claimed, _, _) = Cert::parse(signed_cert)?;
    // By any of the trusted keys of the service it names: a service
    // that changes its key has two for a while.
    let mut said = Err(Error::Issuer);
    for issuer in issuers.iter().filter(|i| i.host == claimed.issuer) {
        said = verify_cert(signed_cert, &issuer.key, now);
        if !matches!(said, Err(Error::Signature)) {
            break;
        }
    }
    let cert = said?;
    if !signed_by(
        &cert.key,
        &[&assert_message(origin, challenge, signed_cert)],
        &sig,
    ) {
        return Err(Error::Signature);
    }
    Ok(cert)
}

/// Sixteen bytes as text: 32 hex digits.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// [`hex`] back: `N` bytes from 2 × `N` lower-case hex digits.
pub fn from_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let t = text.as_bytes();
    if t.len() != 2 * N {
        return None;
    }
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = digit(t[2 * i])? << 4 | digit(t[2 * i + 1])?;
    }
    Some(out)
}

/// The text a service has at `/.well-known/vy-id`: its host and the key
/// it signs with.
pub fn key_file(host: &str, key: &[u8; 32]) -> String {
    format!(
        "# vy-id: the host and the Ed25519 key this ID service signs certificates with\nvy-id1 {host} {}\n",
        hex(key)
    )
}

/// [`key_file`] read: the host and the key.
pub fn parse_key_file(text: &str) -> Option<(String, [u8; 32])> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))?;
    let mut parts = line.split(' ');
    if parts.next()? != "vy-id1" {
        return None;
    }
    let host = parts.next()?;
    let key = from_hex::<32>(parts.next()?)?;
    (parts.next().is_none() && !host.is_empty() && host.len() <= 255)
        .then(|| (host.to_string(), key))
}

/// Where a service is asked: `/_vy/id/<verb>`.
pub const PREFIX: &str = "/_vy/id/";
/// Where its key file is.
pub const WELL_KNOWN: &str = "/.well-known/vy-id";
/// The most bytes of a request to a service.
pub const MAX_BODY: usize = 1024;
/// The first byte of every request and answer.
pub const VERSION: u8 = 1;

#[cfg(test)]
mod brev_tests;
#[cfg(test)]
mod passkey_tests;
#[cfg(test)]
mod review_0065;
#[cfg(test)]
mod review_0068;
#[cfg(test)]
mod review_0069;
#[cfg(test)]
mod review_0109;
#[cfg(test)]
mod review_0111;
#[cfg(test)]
mod review_0113;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod webb_tests;
