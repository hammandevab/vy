//! Granskning 0116 (docs/reviews/0116-brev-steg-2.md): the store's count
//! of the bytes an instance holds (SPEC-K.2.2), which the quota of 16 MiB
//! is held to.

use crate::{Input, Instance, Typed};
use vy_abi::sealed;

/// Fynd 5: what the user writes in the compose box counts once, as the
/// draft while it is written and as the sent letter once it is sent. A
/// sent draft of 1 000 bytes leaves room for all but 1 000 bytes of the
/// instance's 16 MiB.
#[test]
#[ignore = "fynd 5"]
fn a_sent_draft_counts_once_in_the_quota() {
    let mut i = Instance::new();
    let talked = i.talk(vec![2; 17], [5; 16], true).unwrap();
    let talk = i32::from_le_bytes(talked[..4].try_into().unwrap());
    let c = vy_dl::Compose {
        x: 0.0,
        y: 400.0,
        w: 400.0,
        h: 40.0,
        talk: talk as u32,
        node: 9,
        look: 1,
        color: 0x1020_30FF,
        max: 2000,
    };
    let text = "x".repeat(1000);
    assert_eq!(i.compose_input(&c, Input::Text(&text)), Typed::Redraw);
    assert!(i.may_hold(sealed::MAX_TEXT_BYTES - 1000), "the draft, once");
    let Typed::Send { text, .. } = i.compose_input(&c, Input::Key(vy_abi::key::ENTER, 0)) else {
        panic!("Enter sends");
    };
    // What the wallet sealed: the session, the device and an envelope.
    let sealed = [vec![1; 16], vec![2; 16], vec![3; 200]].concat();
    i.sent(talk, text, &sealed).unwrap();
    assert_eq!(i.draft(talk), Some(""));
    assert!(
        i.may_hold(sealed::MAX_TEXT_BYTES - 1000),
        "the sent letter, once, and an empty draft"
    );
}
