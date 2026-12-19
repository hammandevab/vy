//! A letter's payload (beslut 23, SPEC-J.2.9): its art in one byte, then
//! its text. The payload is what the Double Ratchet seals, so the art is
//! sealed and authenticated with the text: what the sender's client was
//! given is what the recipient's client reads, and nobody on the way can
//! change it.
//!
//! Text ([`TEXT`]) is for the user to read; the page's data ([`DATA`]) is
//! for the page. In steg 1 both go to the page as they are; with sealed
//! text (bilaga K, docs/brev/bilaga-K-forslag.md) a client keeps text from
//! the page and never draws data as a letter.

use crate::Error;
use zeroize::Zeroizing;

/// The art of text, for the user to read.
pub const TEXT: u8 = 0;
/// The art of the page's own data.
pub const DATA: u8 = 1;
/// The art of text the user's client sends on from another account
/// (SPEC-K.2.16): that account's name and ID service, each with its length
/// in one byte, then the text. Only a client seals it, never a page.
pub const FORWARD: u8 = 2;
/// The most bytes of a letter's text, after its art.
pub const MAX_TEXT: usize = 32 * 1024;

/// A letter opened: its art and its text, which is wiped when it is let
/// go of.
#[derive(Debug, PartialEq, Eq)]
pub struct Opened {
    /// [`TEXT`] or [`DATA`].
    pub art: u8,
    /// The text.
    pub text: Zeroizing<Vec<u8>>,
}

/// Whether `art` is one of the three, and a forward's text begins with
/// an account of the form a certificate names.
fn known(art: u8, text: &[u8]) -> bool {
    match art {
        TEXT | DATA => true,
        FORWARD => first_account(text).is_some(),
        _ => false,
    }
}

/// The name and the ID service's host a forward's text begins with, each
/// with its length in one byte, when they have the form a Vy-ID
/// certificate gives them (SPEC-K.2.16): a name of 3 to 20 of `a`–`z`,
/// `0`–`9` and `_`, the first a letter (`vy_id::name_ok`), and a host of
/// labels of `a`–`z`, `0`–`9` and `-`, none empty or longer than 63 and
/// none beginning or ending with `-`, at most 253 bytes, with a port after
/// a colon at most. Anything else in them is the sender's own text, which
/// the client would show in its line (granskning 0142, fynd B).
pub fn first_account(text: &[u8]) -> Option<(&str, &str)> {
    let (&n, rest) = text.split_first()?;
    let (name, rest) = rest.split_at_checked(usize::from(n))?;
    let (&s, rest) = rest.split_first()?;
    let (service, _) = rest.split_at_checked(usize::from(s))?;
    let name_ok = (3..=20).contains(&name.len())
        && name[0].is_ascii_lowercase()
        && name
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_');
    let (host, port) = match service.iter().position(|c| *c == b':') {
        Some(at) => (&service[..at], Some(&service[at + 1..])),
        None => (service, None),
    };
    let label_ok = |l: &[u8]| {
        (1..=63).contains(&l.len())
            && l.iter()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
            && l[0] != b'-'
            && l[l.len() - 1] != b'-'
    };
    let host_ok = (1..=253).contains(&host.len()) && host.split(|c| *c == b'.').all(label_ok);
    let port_ok =
        port.is_none_or(|p| (1..=5).contains(&p.len()) && p.iter().all(u8::is_ascii_digit));
    let text = |b| std::str::from_utf8(b).ok();
    (name_ok && host_ok && port_ok).then(|| Some((text(name)?, text(service)?)))?
}

/// The payload of `text` of `art`: [`Error::Malformed`] for an art that
/// is none of the three, or a forward without [`first_account`];
/// [`Error::TooLarge`] for a text over [`MAX_TEXT`].
pub fn write(art: u8, text: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    if !known(art, text) {
        return Err(Error::Malformed);
    }
    if text.len() > MAX_TEXT {
        return Err(Error::TooLarge);
    }
    let mut out = Zeroizing::new(Vec::with_capacity(1 + text.len()));
    out.push(art);
    out.extend_from_slice(text);
    Ok(out)
}

/// The art and the text of `payload`: [`Error::Malformed`] for none, for
/// an art that is none of the three, or for a forward without
/// [`first_account`]: such a letter does not open, and changes nothing.
pub fn read(payload: &[u8]) -> Result<(u8, &[u8]), Error> {
    match payload.split_first() {
        Some((&art, text)) if known(art, text) && text.len() <= MAX_TEXT => Ok((art, text)),
        _ => Err(Error::Malformed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beslut 23, SPEC-K.2.16: the art comes first, it is one of the two a
    /// page may seal (text and its data) or a forward, which only a client
    /// seals, and the text after it is as long as a letter's may be.
    #[test]
    fn the_art_comes_first_and_is_one_of_two() {
        for (art, text) in [
            (TEXT, &b"hej"[..]),
            (DATA, b"hej"),
            (FORWARD, b"\x05cilla\x0fid.exempel.test:443hej"),
        ] {
            let p = write(art, text).unwrap();
            assert_eq!(&p[..], [&[art][..], text].concat());
            assert_eq!(read(&p), Ok((art, text)));
        }
        // Granskning 0142, fynd B: a forward's first account has the form
        // a certificate gives it, or the letter does not open.
        for bad in [
            &b""[..],
            b"\x02bo\x0aid.exempel",
            b"\x05Cilla\x0aid.exempel",
            b"\x051illa\x0aid.exempel",
            b"\x05ci@la\x0aid.exempel",
            b"\x05cilla\x0bid.exempel\xe2",
            b"\x05cilla\x0bid..exempel",
            b"\x05cilla\x0bid.-exempel",
            b"\x05cilla\x0did.exempel:x1",
            b"\x05cilla\x09id exempel",
            b"\x05cilla\x00",
        ] {
            assert_eq!(write(FORWARD, bad).err(), Some(Error::Malformed), "{bad:?}");
            assert_eq!(
                read(&[&[FORWARD][..], bad].concat()).err(),
                Some(Error::Malformed)
            );
        }
        assert_eq!(read(&write(TEXT, b"").unwrap()), Ok((TEXT, &b""[..])));
        for art in [3, 0x80, 0xFF] {
            assert_eq!(write(art, b"hej").err(), Some(Error::Malformed));
            assert_eq!(read(&[art, b'h']).err(), Some(Error::Malformed));
        }
        assert_eq!(read(&[]).err(), Some(Error::Malformed));
        let longest = vec![b'x'; MAX_TEXT];
        assert_eq!(write(DATA, &longest).unwrap().len(), crate::MAX_PLAINTEXT);
        assert_eq!(
            write(TEXT, &[longest, vec![b'y']].concat()).err(),
            Some(Error::TooLarge)
        );
    }
}
