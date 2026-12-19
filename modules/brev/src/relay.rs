//! The bodies of the relay's requests and answers
//! (`crates/vy-serve/src/brev.rs`): every request is a `POST` to
//! `/_vy/brev/<verb>` whose body begins with the version 1, and every
//! answer that holds begins with it too. Numbers are little-endian. What
//! the client gives the page (a publication, a proof, an envelope) goes
//! in as it is: the page reads none of it (SPEC-J.2.9).
//!
//! A `fetch` asks for the next challenge, and an `ack` does when its own
//! came in an answer: the relay ends its answer with it, so that a round
//! is one request, which the relay does not count per address (granskning
//! 0119, fynd 1). A relay of before gives none, and the page asks `nonce`.

use alloc::vec::Vec;

/// The version every body begins with.
pub const VERSION: u8 = 1;
/// The length of the relay's challenge.
pub const NONCE: usize = 32;
/// The most bytes of a body the relay reads (`docs/brev/README.md`,
/// beslut 18).
pub const MAX_BODY: usize = 1024;
/// The most envelopes one acknowledgement names.
pub const MAX_ACK: usize = 64;
/// The last byte of `fetch`: the relay may wait for an envelope.
pub const WAIT: u8 = 1;
/// The last byte of `fetch`, and the byte after an `ack`'s ids: the
/// answer ends with the next challenge.
pub const NEXT: u8 = 2;
/// The relay's answer (403) to a device whose Vy-ID is not an account of
/// the site's ID service: another service's, or one it no longer has.
pub const NOT_THIS_SERVICE: &[u8] = b"not an account of this ID service";
/// The relay's answer (403) to a device whose account certificate ran out
/// more than a day ago.
pub const CERT_RUN_OUT: &[u8] = b"the account's certificate has run out";
/// The relay's answer (503) when it has no room: to a device, when it
/// holds as many as it may and the account has none there (granskning
/// 0138, fynd 2).
pub const FULL: &[u8] = b"the relay is full";

fn body(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + parts.iter().map(|p| p.len()).sum::<usize>());
    out.push(VERSION);
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

/// What the page asks for a challenge with.
pub fn nonce() -> Vec<u8> {
    body(&[])
}

/// The challenge in the relay's answer to `nonce`, and to an `ack` that
/// asked for the next one.
pub fn nonce_of(answer: &[u8]) -> Option<[u8; NONCE]> {
    match answer.split_first() {
        Some((&VERSION, rest)) => rest.try_into().ok(),
        _ => None,
    }
}

/// `device`: the challenge and the client's publication over it.
pub fn device(nonce: &[u8; NONCE], publication: &[u8]) -> Vec<u8> {
    body(&[nonce, publication])
}

/// `keys`: an account's name.
pub fn keys(name: &str) -> Vec<u8> {
    body(&[name.as_bytes()])
}

/// The bundle in the relay's answer to `keys`.
pub fn bundle_of(answer: &[u8]) -> Option<&[u8]> {
    match answer.split_first() {
        Some((&VERSION, rest)) if !rest.is_empty() => Some(rest),
        _ => None,
    }
}

/// `send`: an envelope.
pub fn send(envelope: &[u8]) -> Vec<u8> {
    body(&[envelope])
}

/// `fetch`: the challenge, the client's proof over it, the last id the
/// page has seen, and what it asks for ([`WAIT`], [`NEXT`]).
pub fn fetch(nonce: &[u8; NONCE], proof: &[u8], cursor: u64, asks: u8) -> Vec<u8> {
    body(&[nonce, proof, &cursor.to_le_bytes(), &[asks]])
}

/// `ack`: the challenge, the proof, and the ids of the envelopes the page
/// is done with, at most [`MAX_ACK`]; then [`NEXT`] when it asks for the
/// next challenge, which only a relay that gave the challenge in an
/// answer reads.
pub fn ack(nonce: &[u8; NONCE], proof: &[u8], ids: &[u64], next: bool) -> Vec<u8> {
    let ids = &ids[..ids.len().min(MAX_ACK)];
    let mut listed = Vec::with_capacity(2 + 8 * ids.len());
    listed.push(ids.len() as u8);
    for id in ids {
        listed.extend_from_slice(&id.to_le_bytes());
    }
    if next {
        listed.push(NEXT);
    }
    body(&[nonce, proof, &listed])
}

/// What an answer to `fetch` holds: the envelopes with their ids, and the
/// next challenge after them when the relay gave one.
pub type Fetched<'a> = (Vec<(u64, &'a [u8])>, Option<[u8; NONCE]>);

/// The relay's answer to `fetch`, read; `None` for an answer of another
/// form.
pub fn queue_of(answer: &[u8]) -> Option<Fetched<'_>> {
    let (&VERSION, rest) = answer.split_first()? else {
        return None;
    };
    let (count, mut rest) = rest.split_first_chunk::<2>()?;
    let count = u16::from_le_bytes(*count);
    let mut out = Vec::with_capacity(usize::from(count));
    for _ in 0..count {
        let (id, after) = rest.split_first_chunk::<8>()?;
        let (len, after) = after.split_first_chunk::<2>()?;
        let (envelope, after) = after.split_at_checked(usize::from(u16::from_le_bytes(*len)))?;
        out.push((u64::from_le_bytes(*id), envelope));
        rest = after;
    }
    match rest.len() {
        0 => Some((out, None)),
        NONCE => Some((out, rest.try_into().ok())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn bodies_are_what_the_relay_reads() {
        assert_eq!(nonce(), [1]);
        let n = [7u8; NONCE];
        let mut answer = vec![1];
        answer.extend_from_slice(&n);
        assert_eq!(nonce_of(&answer), Some(n));
        assert_eq!(nonce_of(&answer[..32]), None);
        assert_eq!(nonce_of(&[2; 33]), None);
        assert_eq!(device(&n, b"pub")[..], [&[1][..], &n, b"pub"].concat()[..]);
        assert_eq!(keys("bosse"), b"\x01bosse");
        assert_eq!(bundle_of(b"\x01b"), Some(&b"b"[..]));
        assert_eq!(bundle_of(b"\x01"), None);
        let f = fetch(&n, &[9; 80], 0x0102, WAIT);
        assert_eq!(f.len(), 1 + 32 + 80 + 9);
        assert_eq!(f[113..], [2, 1, 0, 0, 0, 0, 0, 0, 1]);
        let f = fetch(&n, &[9; 80], 0x0102, WAIT | NEXT);
        assert_eq!(f[113..], [2, 1, 0, 0, 0, 0, 0, 0, 3]);
        let a = ack(&n, &[9; 80], &[5, 6], false);
        assert_eq!(a.len(), 1 + 32 + 80 + 1 + 16);
        assert_eq!(a[113], 2);
        let next = ack(&n, &[9; 80], &[5, 6], true);
        assert_eq!(next[..a.len()], a[..]);
        assert_eq!(next[a.len()..], [NEXT]);
        let many: Vec<u64> = (0..100).collect();
        let a = ack(&n, &[9; 80], &many, true);
        assert_eq!(a[113] as usize, MAX_ACK);
        assert!(a.len() <= MAX_BODY);
    }

    #[test]
    fn a_queue_is_read_whole_or_not_at_all() {
        let mut q = vec![1, 2, 0];
        q.extend_from_slice(&9u64.to_le_bytes());
        q.extend_from_slice(&3u16.to_le_bytes());
        q.extend_from_slice(b"abc");
        q.extend_from_slice(&10u64.to_le_bytes());
        q.extend_from_slice(&0u16.to_le_bytes());
        let two = vec![(9, &b"abc"[..]), (10, &b""[..])];
        assert_eq!(queue_of(&q), Some((two.clone(), None)));
        assert_eq!(queue_of(&q[..q.len() - 1]), None);
        let mut more = q.clone();
        more.push(0);
        assert_eq!(queue_of(&more), None);
        assert_eq!(queue_of(&[1, 0, 0]), Some((vec![], None)));
        assert_eq!(queue_of(&[2, 0, 0]), None);
        // The next challenge after the envelopes, whole or not at all.
        let next = [&q[..], &[7; NONCE]].concat();
        assert_eq!(queue_of(&next), Some((two, Some([7; NONCE]))));
        assert_eq!(queue_of(&next[..next.len() - 1]), None);
        let empty = [&[1, 0, 0][..], &[7; NONCE]].concat();
        assert_eq!(queue_of(&empty), Some((vec![], Some([7; NONCE]))));
    }
}
