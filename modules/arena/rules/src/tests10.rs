//! Arena 10: the host starts the match afresh.

use crate::*;

/// The host may start the match afresh, with what the room plays; the
/// others may not; and in the lobby there is nothing to start again.
#[test]
fn the_host_starts_the_match_afresh() {
    let mut s = State::new();
    s.open(3);
    let host = s.join(b"Ett").unwrap();
    let other = s.join(b"Tva").unwrap();
    assert_eq!(s.host(), Some(host));
    s.advance(FREEZE + 120_000);
    let (matches, setup) = (s.matches, s.setup);
    assert!(s.round >= 2, "rounds were played: {}", s.round);
    s.input(other, Input::Restart { seq: 1 });
    assert_eq!(s.matches, matches, "not by another");
    let seen = s.hap_seq;
    s.input(host, Input::Restart { seq: 1 });
    assert_eq!(s.matches, matches.wrapping_add(1));
    assert_eq!(
        (s.round, s.score),
        (1, [0, 0]),
        "the first round of a new match"
    );
    assert_eq!(s.phase, Phase::Freeze);
    assert_eq!(s.setup, setup, "it plays what it played");
    let h = s.haps[seen as usize % HAPS];
    assert_eq!((h.kind, usize::from(h.a)), (hap::RESTART, host));
    // Over the wire as the page asks it.
    let mut buf = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), &[Input::Restart { seq: 9 }], &mut buf);
    let mut got = Vec::new();
    assert!(wire::read_ask(&buf[..n], |i| got.push(i)));
    assert_eq!(got[0], Input::Restart { seq: 9 });
}
