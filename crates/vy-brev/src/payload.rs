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
/// (granskning 0142, fynd 8): that account's name and ID service, each with its length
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

/// Whether `art` is one of the three.
fn known(art: u8) -> bool {
    matches!(art, TEXT | DATA | FORWARD)
}

/// The payload of `text` of `art`: [`Error::Malformed`] for an art that
/// is none of the three, [`Error::TooLarge`] for a text over [`MAX_TEXT`].
pub fn write(art: u8, text: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    if !known(art) {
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

/// The art and the text of `payload`: [`Error::Malformed`] for none, or
/// for an art that is none of the three.
pub fn read(payload: &[u8]) -> Result<(u8, &[u8]), Error> {
    match payload.split_first() {
        Some((&art, text)) if known(art) && text.len() <= MAX_TEXT => Ok((art, text)),
        _ => Err(Error::Malformed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beslut 23, granskning 0142, fynd 8: the art comes first, it is one of the two a
    /// page may seal (text and its data) or a forward, which only a client
    /// seals, and the text after it is as long as a letter's may be.
    #[test]
    fn the_art_comes_first_and_is_one_of_two() {
        for art in [TEXT, DATA, FORWARD] {
            let p = write(art, b"hej").unwrap();
            assert_eq!(&p[..], [&[art][..], b"hej"].concat());
            assert_eq!(read(&p), Ok((art, &b"hej"[..])));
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
