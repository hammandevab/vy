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
//! The manifest must ask for the capability `identity` and say
//! `"abi": "1.4"` or later (SPEC-8.2.5).

use crate::error::{check, VyError};
use crate::raw;

/// `id_sign`: ask the client to assert who the user is, to the page's
/// server (SPEC-G.2.2; capability `identity`, else `Denied`).
/// `challenge` is what the server sent to be signed, 1 to 1 024 bytes,
/// else `Arg`; `Rate` while an earlier request waits for its answer or
/// after 30 in a minute; `Gesture` when the client would have to ask the
/// user something and no press came within the last second. `Ok` is the
/// request's id: the answer comes as [`crate::Event::IdSigned`] with
/// that id.
pub fn sign(challenge: &[u8]) -> Result<i32, VyError> {
    if challenge.is_empty() || challenge.len() > vy_abi::id::MAX_CHALLENGE as usize {
        return Err(VyError::Arg);
    }
    // SAFETY: the pointer is valid for the length for the duration of
    // the call.
    check(unsafe { raw::id_sign(challenge.as_ptr(), challenge.len() as i32) })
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
    if cert.len() != 64 {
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
