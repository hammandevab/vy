//! Granskning 0142 (docs/reviews/0142-brev-steg2.md): what a send holds of
//! the instance's quota of 16 MiB (SPEC-K.2.2) while the wallet seals it.

use crate::tests::opened;
use crate::{Input, Instance, Refusal, Typed};
use vy_abi::sealed::MAX_TEXT_BYTES as MAX;

/// Fynd 5: a draft taken to be sealed holds its bytes until the wallet
/// answers. Sent, they are the sent letter's; back after `E_NET`, the
/// draft's. Nothing fills the room meanwhile, so the draft that comes back
/// never takes the instance past its 16 MiB. A forward holds the room for
/// the copy the page gets a handle for, and gives it back when it is not
/// sealed.
#[test]
fn a_send_holds_its_bytes_until_the_wallet_answers() {
    let mut i = Instance::new();
    i.talk(vec![2; 17], [5; 16], true).unwrap();
    let c = vy_dl::Compose {
        x: 0.0,
        y: 400.0,
        w: 400.0,
        h: 40.0,
        talk: 1,
        node: 9,
        look: 1,
        color: 0xFF,
        max: 2000,
    };
    let enter = |i: &mut Instance| {
        let Typed::Send { text, .. } = i.compose_input(&c, Input::Key(vy_abi::key::ENTER, 0))
        else {
            panic!("Enter sends");
        };
        text
    };
    i.compose_input(&c, Input::Text(&"x".repeat(1000)));
    let text = enter(&mut i);
    assert!(!i.may_hold(MAX - 999), "held while it is sealed");
    // The page fills all that is left meanwhile.
    i.hold(&opened(0, &vec![b'z'; MAX - 1000])).unwrap();
    assert!(!i.may_hold(1));
    i.unsent(1, text);
    assert!(
        i.may_hold(0) && !i.may_hold(1),
        "back in the box, within the quota"
    );
    let text = enter(&mut i);
    let sealed = [vec![1; 16], vec![2; 16], vec![3; 200]].concat();
    i.sent(1, text, None, &sealed).unwrap();
    assert!(
        i.may_hold(0) && !i.may_hold(1),
        "the sent letter takes them"
    );
    // A forward of the page's letter (handle 2) has no room for its copy.
    assert_eq!(i.forward(2, 1), Err(Refusal::Quota));
    i.drop_handle(2).unwrap();
    let Ok(Typed::Send { text, .. }) = i.forward(3, 1) else {
        panic!("the letter sent, forwarded");
    };
    assert_eq!(text.len(), 1000);
    assert!(i.may_hold(MAX - 2000) && !i.may_hold(MAX - 1999));
    i.let_go(text.len());
    assert!(i.may_hold(MAX - 1000) && !i.may_hold(MAX - 999));
}

/// The reviewer's gap after fynd 5: a send holds a place among the 4 096
/// letters too, so that the page cannot fill them while the wallet seals
/// and have the sent text lost. With no place left, Enter sends nothing
/// and the draft stays, and a forward is `Quota`.
#[test]
fn a_send_holds_a_place_among_the_letters() {
    use vy_abi::sealed::MAX_LETTERS;
    let mut i = Instance::new();
    i.talk(vec![2; 17], [5; 16], true).unwrap();
    let c = vy_dl::Compose {
        x: 0.0,
        y: 400.0,
        w: 400.0,
        h: 40.0,
        talk: 1,
        node: 9,
        look: 1,
        color: 0xFF,
        max: 2000,
    };
    for _ in 1..MAX_LETTERS {
        i.hold(&opened(0, b"x")).unwrap();
    }
    i.compose_input(&c, Input::Text("hej"));
    let Typed::Send { text, .. } = i.compose_input(&c, Input::Key(vy_abi::key::ENTER, 0)) else {
        panic!("Enter sends");
    };
    assert!(!i.may_hold(0), "the last place is the sent letter's");
    let sealed = [vec![1; 16], vec![2; 16], vec![3; 200]].concat();
    i.sent(1, text, None, &sealed).unwrap();
    i.compose_input(&c, Input::Text("igen"));
    let enter = i.compose_input(&c, Input::Key(vy_abi::key::ENTER, 0));
    assert_eq!(enter, Typed::Nothing);
    assert_eq!(i.draft(1), Some("igen"), "the draft stays");
    assert_eq!(i.forward(2, 1), Err(Refusal::Quota));
}
