//! Identity (ABI 1.4, SPEC appendix G).
//!
//! The user has an identity in the client: a key, and a certificate from
//! an ID service that says whose it is. A page never gets the key. It
//! gets an assertion: the client's signature, with that key, over the
//! page's own origin and a question the page's server made up. The page
//! sends the assertion to its server, and the server checks it
//! (`vy_id::verify_assertion`) and then knows who is there. An assertion
//! made for one site and one question is worth nothing anywhere else.
//!
//! How a page uses it:
//!
//! 1. Get a question from the page's server: fresh random bytes, taken
//!    once.
//! 2. [`sign`] it, from the handler of a click or a key. The client asks
//!    the user, the first time, whether the page may know who they are.
//! 3. The answer comes as [`crate::Event::IdSigned`]: send the assertion
//!    in it to the server before the handler returns, or copy it.
//!
//! A page with rooms needs no server of its own for this: the question is
//! the site's (`POST /_vy/id/nonce`), the answer goes to the page's rooms
//! (`who`), and the room's module is told who the player is by `room_who`
//! (docs/multiplayer/README.md, "Vem en spelare är").
//!
//! The manifest must ask for the capability `identity` and say
//! `"abi": "1.4"` or later (SPEC-8.2.5).

use crate::error::{check, VyError};
use crate::raw;

/// `id_sign`: ask the client to assert who the user is, to the page's
/// server (SPEC-G.2.2; capability `identity`, else `Denied`).
/// `challenge` is what the server sent to be signed, 1 to 1 024 bytes,
/// else `Arg`; `Rate` while an earlier request waits for its answer or
/// after 30 in a minute; `Gesture` when the client would have to ask the
/// user something and the page has had no press within the last second
/// that it has not already asked with: one press, one question. `Ok` is
/// the request's id: the answer comes as [`crate::Event::IdSigned`] with
/// that id.
///
/// The client tries these in that order and the SDK tries nothing
/// before it: a page without the capability is told `Denied` whatever
/// it asks.
pub fn sign(challenge: &[u8]) -> Result<i32, VyError> {
    // A length that is no `i32` is one the client refuses (`Arg`).
    let len = i32::try_from(challenge.len()).unwrap_or(-1);
    // SAFETY: the pointer is valid for the length for the duration of
    // the call.
    check(unsafe { raw::id_sign(challenge.as_ptr(), len) })
}

/// What an assertion says about who it is from, as [`said`] reads it:
/// **nothing here is checked**. A page may show it; only the page's
/// server, which checks the signatures, may act on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Said<'a> {
    /// The account's name.
    pub name: &'a str,
    /// The account's number at its service: what stays the same if the
    /// name is ever given to somebody else.
    pub account: [u8; 16],
    /// The ID service that vouches for the account: its host.
    pub service: &'a str,
    /// How sure the service is of who the account is; 1 is a name and a
    /// password and nothing known of the person.
    pub level: u8,
    /// Until when the certificate holds, in seconds since 1970.
    pub expires: u64,
}

/// What an assertion of the form `VYA1` says (SPEC-G.2.4), or `None`
/// for bytes of another form. No signature is checked: a page cannot
/// tell an assertion from bytes somebody put together, and must not let
/// what this returns decide anything.
///
/// A name is one an account can have and a service is a host, as the
/// sentence says, so that what a page shows is not a text somebody made
/// to look like something else: no line break, no capitals, no
/// character that turns the reading direction.
pub fn said(assertion: &[u8]) -> Option<Said<'_>> {
    let rest = assertion.strip_prefix(&vy_abi::id::ASSERTION_MAGIC)?;
    let (len, rest) = rest.split_first_chunk::<2>()?;
    let len = u16::from_le_bytes(*len) as usize;
    // The certificate, and after it the identity key's signature.
    if rest.len() != len + 64 {
        return None;
    }
    let cert = rest[..len].strip_prefix(b"VYC1")?;
    let (level, cert) = cert.split_first()?;
    let (account, cert) = cert.split_first_chunk::<16>()?;
    let (_key, cert) = cert.split_first_chunk::<32>()?;
    let (_issued, cert) = cert.split_first_chunk::<8>()?;
    let (expires, cert) = cert.split_first_chunk::<8>()?;
    let (name, cert) = text8(cert)?;
    let (service, cert) = text8(cert)?;
    // What is left is the service's signature.
    if cert.len() != 64 || !name_ok(name) || !host_ok(service) {
        return None;
    }
    Some(Said {
        name,
        account: *account,
        service,
        level: *level,
        expires: u64::from_le_bytes(*expires),
    })
}

/// A text with its length in one byte before it, and what follows.
fn text8(bytes: &[u8]) -> Option<(&str, &[u8])> {
    let (len, rest) = bytes.split_first()?;
    let (text, rest) = rest.split_at_checked(*len as usize)?;
    Some((core::str::from_utf8(text).ok()?, rest))
}

/// A name an account can have (SPEC-G.2.4): 3 to 20 of `a`–`z`, `0`–`9`
/// and `_`, the first a letter.
fn name_ok(name: &str) -> bool {
    let b = name.as_bytes();
    (3..=20).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}

/// A host as a certificate names one (SPEC-G.2.4): visible ASCII, no
/// space and no capital.
fn host_ok(host: &str) -> bool {
    !host.is_empty()
        && host
            .bytes()
            .all(|c| c.is_ascii_graphic() && !c.is_ascii_uppercase())
}
