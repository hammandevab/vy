//! What the window's process keeps of sealed text, and how it answers
//! (SPEC appendix K).

use crate::*;
use vy_abi::{err, sealed};
use zeroize::Zeroizing;

fn text(s: &str) -> Zeroizing<String> {
    Zeroizing::new(s.to_string())
}

/// SPEC-K.2.2: handles are 1, 2, 3 in the order they are made, letters
/// and talks together, never used twice, also after a drop; a dropped one
/// and one never made are `E_ARG`.
#[test]
fn handles_are_numbered_in_order_and_never_twice() {
    let mut store = Store::new();
    assert_eq!(store.hold(text("ett")), Ok(1));
    assert_eq!(store.talk(vec![2; 17], [7; 16]), Ok(2));
    assert_eq!(store.hold(text("tre")), Ok(3));
    assert_eq!(store.drop_handle(1), Ok(()));
    assert_eq!(store.drop_handle(1), Err(Refusal::Arg));
    assert_eq!(store.drop_handle(99), Err(Refusal::Arg));
    assert_eq!(store.hold(text("fyra")), Ok(4));
    assert!(store.is_talk(2) && !store.is_letter(2));
    assert_eq!(store.text(3), Some("tre"));
    assert_eq!(store.text(1), None);
    assert_eq!(Refusal::Arg.code(), err::E_ARG);
    assert_eq!(Refusal::Quota.code(), err::E_QUOTA);
}

/// SPEC-K.2.2: 4 096 letters, 64 talks and 16 MiB of text, and then
/// `E_QUOTA` with nothing held.
#[test]
fn an_instance_holds_at_most_its_quota() {
    let mut store = Store::new();
    for _ in 0..sealed::MAX_LETTERS {
        store.hold(text("x")).unwrap();
    }
    assert_eq!(store.hold(text("x")), Err(Refusal::Quota));
    for _ in 0..sealed::MAX_TALKS {
        store.talk(vec![2; 17], [1; 16]).unwrap();
    }
    assert_eq!(store.talk(vec![2; 17], [1; 16]), Err(Refusal::Quota));
    let mut store = Store::new();
    let big = "x".repeat(sealed::MAX_TEXT_BYTES / 2);
    store.hold(text(&big)).unwrap();
    store.hold(text(&big)).unwrap();
    assert_eq!(store.hold(text("x")), Err(Refusal::Quota));
    store.drop_handle(1).unwrap();
    assert!(store.hold(text("x")).is_ok(), "a drop gives the room back");
}

/// SPEC-K.2.4: the width is rounded down to 64 and is 192 to 16 384, the
/// look is 0 to 3, a letter is measured at four pairs at most, and a pair
/// measured before answers again without counting.
#[test]
fn a_letter_is_measured_at_four_pairs_in_a_fixed_look() {
    assert_eq!(width_of(191.9), None);
    assert_eq!(width_of(192.0), Some(192));
    assert_eq!(width_of(255.9), Some(192));
    assert_eq!(width_of(256.0), Some(256));
    assert_eq!(width_of(16_384.0), Some(16_384));
    assert_eq!(width_of(16_385.0), None);
    assert_eq!(width_of(f32::NAN), None);
    assert_eq!(width_of(f32::INFINITY), None);
    assert_eq!(
        (look_of(0), look_of(3), look_of(4), look_of(-1)),
        (Some(0), Some(3), None, None)
    );

    let mut looks = Looks::new();
    let mut store = Store::new();
    let h = store.hold(text("hej, det här är ett brev")).unwrap();
    let first = store.measure(&mut looks, h, 300.0, 1).unwrap();
    assert_eq!((first.width, first.look), (256, 1));
    assert!(first.height_x100 > 0);
    for (w, look) in [(512.0, 1), (192.0, 0), (1024.0, 3)] {
        store.measure(&mut looks, h, w, look).unwrap();
    }
    assert_eq!(
        store.measure(&mut looks, h, 300.0, 1),
        Ok(first),
        "again, free"
    );
    assert_eq!(store.measure(&mut looks, h, 700.0, 2), Err(Refusal::Quota));
    assert_eq!(store.measure(&mut looks, h, 100.0, 1), Err(Refusal::Arg));
    assert_eq!(store.measure(&mut looks, h, 300.0, 4), Err(Refusal::Arg));
    assert_eq!(store.measure(&mut looks, 99, 300.0, 1), Err(Refusal::Arg));
    assert_eq!(store.measured(h, 319.0, 1), Some(first));
    assert_eq!(store.measured(h, 300.0, 2), None);
}

/// SPEC-K.2.4, beslut 35 (granskning 0111, fynd 3): a sealed letter is
/// laid out in the client's own look and nothing else: two engines give
/// the same heights, a longer text is never lower, and the heights grow
/// with the look's size. No call here takes a page's font.
#[test]
fn a_sealed_letter_is_measured_with_the_clients_font() {
    let line = "ord ".repeat(60);
    let (mut a, mut b) = (Looks::new(), Looks::new());
    for look in 0..4u8 {
        for width in [192, 256, 640] {
            assert_eq!(a.height(look, width, &line), b.height(look, width, &line));
        }
        assert!(a.height(look, 192, &line) >= a.height(look, 192, "ord"));
    }
    assert!(a.height(3, 256, &line) > a.height(0, 256, &line));
    assert_eq!(Looks::size_px(0), 14.0);
    assert_eq!(Looks::size_px(3), 24.0);
}

/// SPEC-K.3.1: the one that draws trusts nothing in the list: a letter is
/// drawn only at a measured pair and at the height it was measured to.
#[test]
fn a_letter_is_drawn_only_as_it_was_measured() {
    let mut looks = Looks::new();
    let mut store = Store::new();
    let h = store.hold(text("ett brev")).unwrap();
    assert!(!store.may_draw(h, 256.0, 0, 20.0), "not measured");
    let pair = store.measure(&mut looks, h, 256.0, 0).unwrap();
    let height = pair.height_x100 as f32 / 100.0;
    assert!(store.may_draw(h, 256.0, 0, height));
    assert!(!store.may_draw(h, 256.0, 0, height + 1.0), "another height");
    assert!(!store.may_draw(h, 256.0, 1, height), "another look");
    assert!(!store.may_draw(h + 1, 256.0, 0, height), "another handle");
}

/// SPEC-K.2.8: the compose box takes text up to its `max` in whole
/// characters, edits at the caret, and Enter takes the draft once and
/// leaves the box empty; white space alone is not sent, and a text that
/// was not sent goes back.
#[test]
fn the_compose_box_keeps_the_draft_until_enter() {
    let mut d = Draft::default();
    assert!(d.insert("hej", 10));
    assert!(d.insert(" på dig", 10));
    assert_eq!(d.text(), "hej på di");
    assert!(!d.insert("x", 10), "full");
    d.left();
    d.left();
    assert!(d.backspace());
    assert_eq!(d.text(), "hej pådi");
    d.home();
    assert!(d.delete());
    assert_eq!(d.text(), "ej pådi");
    d.end();
    assert_eq!(d.caret(), d.text().len());
    let sent = d.take().unwrap();
    assert_eq!(sent.as_str(), "ej pådi");
    assert_eq!((d.text(), d.caret()), ("", 0));
    assert!(d.insert("   ", 10));
    assert!(d.take().is_none(), "white space is not a letter");
    d.restore(sent);
    assert_eq!(d.text(), "ej pådi");
    // A multi-byte character is not cut in two.
    let mut d = Draft::default();
    assert!(!d.insert("é", 1));
    assert!(d.insert("aé", 2));
    assert_eq!(d.text(), "a");
}

/// SPEC-K.2.9: the search looks in every letter without regard to case,
/// and steps through the hits both ways; the page is told only the hit the
/// user goes to.
#[test]
fn the_search_steps_through_the_hits() {
    let mut store = Store::new();
    let a = store.hold(text("Hej Bo, hej igen")).unwrap();
    let _talk = store.talk(vec![2; 17], [1; 16]).unwrap();
    let b = store.hold(text("Inget här")).unwrap();
    let c = store.hold(text("HEJ")).unwrap();
    let mut find = Find::default();
    find.set(&store, text("hej"));
    assert_eq!(find.count(), 3);
    assert_eq!(
        find.hits()
            .iter()
            .map(|h| (h.letter, h.start, h.end))
            .collect::<Vec<_>>(),
        [(a, 0, 3), (a, 8, 11), (c, 0, 3)]
    );
    assert_eq!(find.next_hit().map(|h| (h.letter, h.start)), Some((a, 0)));
    assert_eq!(find.next_hit().map(|h| (h.letter, h.start)), Some((a, 8)));
    assert_eq!(find.next_hit().map(|h| h.letter), Some(c));
    assert_eq!(
        find.next_hit().map(|h| (h.letter, h.start)),
        Some((a, 0)),
        "round"
    );
    assert_eq!(find.previous_hit().map(|h| h.letter), Some(c));
    find.set(&store, text("här"));
    assert_eq!(
        find.hits().iter().map(|h| h.letter).collect::<Vec<_>>(),
        [b]
    );
    find.set(&store, text(""));
    assert_eq!((find.count(), find.next_hit()), (0, None));
}

/// SPEC-K.2.9: a hit's y is that of its line: 0 on the first, more on a
/// later line of a letter that wraps.
#[test]
fn a_hit_is_shown_at_its_line() {
    let mut looks = Looks::new();
    let words = "ett två tre fyra fem sex sju åtta nio tio ".repeat(8);
    assert_eq!(looks.y_of(0, 192, &words, 0), 0.0);
    assert_eq!(looks.y_of(0, 192, &words, 4), 0.0);
    let late = words.len() - 4;
    assert!(looks.y_of(0, 192, &words, late) > 0.0);
}
