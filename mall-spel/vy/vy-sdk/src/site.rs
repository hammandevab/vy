//! The site a page is published on.
//!
//! A page is never told where it was fetched from. One that talks with its
//! own server, or lets its user log in, has 128 bytes in its module that
//! `vy-publish build --origin` and `vy-dev host` write the site's address
//! over, and into the manifest's `net` with the same (SPEC-7.2.6). They are
//! here, in a page that calls [`origin`] and in no other.

use alloc::string::String;

/// The block's length, marker included.
const LEN: usize = 128;
const MARKER: &[u8] = b"VY-SITE-ORIGIN ";
/// The address of a page no one has published: a server on this machine, as
/// `vy-serve` starts from the beginning.
const HERE: &str = "http://localhost:8080";

const fn block() -> [u8; LEN] {
    let src = b"VY-SITE-ORIGIN http://localhost:8080";
    let mut out = [b' '; LEN];
    let mut i = 0;
    while i < src.len() {
        out[i] = src[i];
        i += 1;
    }
    out
}

static ORIGIN: [u8; LEN] = block();

/// The address in a block; [`HERE`] for anything else.
fn read(raw: &[u8]) -> &str {
    raw.strip_prefix(MARKER)
        .and_then(|rest| core::str::from_utf8(rest).ok())
        .and_then(|text| text.split_whitespace().next())
        .filter(|o| o.starts_with("http://") || o.starts_with("https://"))
        .unwrap_or(HERE)
}

/// The site's address, `https://games.example` with nothing after it:
/// what a page puts before `/_vy/room/…`. The manifest is to ask for `net`.
/// A page has one such block, so one that has its own does not call this.
pub fn origin() -> String {
    let mut raw = [0u8; LEN];
    let base = ORIGIN.as_ptr();
    for (i, b) in raw.iter_mut().enumerate() {
        // SAFETY: `i < LEN`, so the read stays inside the static, which is
        // never written while the page lives. Volatile, so that what stood
        // there when it was built is not what the compiler remembers.
        *b = unsafe { core::ptr::read_volatile(base.add(i)) };
    }
    read(&raw).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_is_what_was_written_over() {
        assert_eq!(origin(), HERE);
        let mut raw = [b' '; LEN];
        let said = b"VY-SITE-ORIGIN https://games.example";
        raw[..said.len()].copy_from_slice(said);
        assert_eq!(read(&raw), "https://games.example");
        assert_eq!(read(b"VY-SITE-ORIGIN ftp://x"), HERE);
        assert_eq!(read(b"VY-SITE-ORIGIN \xFF"), HERE);
        assert_eq!(read(b""), HERE);
    }
}
