//! What the window's process keeps of sealed text, and how it answers
//! (SPEC appendix K).

use crate::*;
use vy_abi::{err, sealed};
use vy_dl::Op;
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

/// What the wallet's `msg_open` gives for a letter of `art` (SPEC-J.2.4).
pub(crate) fn opened(art: u8, body: &[u8]) -> Vec<u8> {
    let mut b = vec![7; 16];
    b.push(0);
    b.push(10);
    b.extend_from_slice(b"id.exempel");
    b.extend_from_slice(&[8; 16]);
    b.push(2);
    b.extend_from_slice(b"bo");
    b.extend_from_slice(&[9; 16]);
    b.push(art);
    b.extend_from_slice(&(body.len() as u32).to_le_bytes());
    b.extend_from_slice(body);
    b
}

fn measure(i: &mut Instance, h: i32, w: i32, look: u8) -> Result<[u8; 8], Refusal> {
    let mut r = h.to_le_bytes().to_vec();
    r.extend_from_slice(&w.to_le_bytes());
    r.push(look);
    i.measure(&r)
}

fn compose(talk: u32) -> vy_dl::Compose {
    vy_dl::Compose {
        x: 0.0,
        y: 400.0,
        w: 400.0,
        h: 40.0,
        talk,
        node: 9,
        look: 1,
        color: 0x1020_30FF,
        max: 280,
    }
}

/// Beslut 23 and SPEC-K.2.3: text (art 0) never reaches the page, which
/// gets the same bytes up to the art and a handle; the page's data (art 1)
/// is never held as a letter and goes to the page as it is.
#[test]
fn page_data_never_draws_as_a_letter_and_text_never_reaches_the_page() {
    let mut i = Instance::new();
    let letter = opened(0, "hemligt brev\r\nrad två".as_bytes());
    let answer = i.hold(&letter).unwrap();
    let at = letter.len() - 5 - 22;
    assert_eq!(answer[..at], letter[..at]);
    assert_eq!(answer[at..], [&[0][..], &1i32.to_le_bytes()].concat());
    assert!(!answer.windows(7).any(|w| w == b"hemligt"));
    assert_eq!(i.store().text(1), Some("hemligt brev\nrad två"));
    let data = opened(1, b"{\"typ\":\"kvitto\"}");
    assert_eq!(i.hold(&data).unwrap(), data);
    assert!(!i.store().is_letter(2));
    assert_eq!(i.hold(&data[..20]), Err(Refusal::Arg));
}

/// SPEC-K.2.8: Enter in the compose box takes the draft as art 0 for the
/// talk's recipient and empties the box; what the wallet sealed becomes
/// `MSG_SENT`'s bytes with a handle for the sent letter, and the talk goes
/// on in its session. With `E_NET` the text is in the box again.
#[test]
fn spec_k_2_8_enter_in_the_compose_box_seals_as_text() {
    let mut i = Instance::new();
    let to = [&[2u8][..], &[4; 16]].concat();
    let answer = i.talk(to.clone(), [5; 16], true).unwrap();
    assert_eq!(answer, [&1i32.to_le_bytes()[..], &[5; 16]].concat());
    let c = compose(1);
    assert_eq!(i.compose_input(&c, Input::Text("hej Ada")), Typed::Redraw);
    assert_eq!(i.draft(1), Some("hej Ada"));
    let Typed::Send {
        talk,
        text,
        recipient,
        approved,
        from,
    } = i.compose_input(&c, Input::Key(vy_abi::key::ENTER, 0))
    else {
        panic!("Enter sends");
    };
    assert_eq!(
        (talk, text.as_str(), &recipient, approved, from),
        (1, "hej Ada", &to, true, None)
    );
    assert_eq!(i.draft(1), Some(""));
    i.unsent(1, text);
    assert_eq!(i.draft(1), Some("hej Ada"), "E_NET: the text stays");
    let Typed::Send { text, .. } = i.compose_input(&c, Input::Key(vy_abi::key::ENTER, 0)) else {
        panic!();
    };
    let sealed = [&[6u8; 16][..], &[5; 16], b"kuvert"].concat();
    let sent = i.sent(1, text, None, &sealed).unwrap();
    assert_eq!(
        sent,
        [
            &[6u8; 16][..],
            &2i32.to_le_bytes(),
            &[5; 16],
            &6u16.to_le_bytes(),
            b"kuvert"
        ]
        .concat()
    );
    assert_eq!(i.store().text(2), Some("hej Ada"));
    assert_eq!(
        i.store().talk_of(1).unwrap().recipient,
        [&[vy_abi::msg::TO_SESSION][..], &[6; 16]].concat()
    );
    assert_eq!(
        i.compose_input(&c, Input::Key(vy_abi::key::ENTER, 0)),
        Typed::Nothing
    );
    assert_eq!(
        i.compose_input(&compose(7), Input::Text("x")),
        Typed::Nothing
    );
}

/// The compose box seals to its talk's recipient and nobody else's, and a
/// forward to the recipient of the talk it names (hotanalysen, punkt 1).
#[test]
fn sealed_send_goes_only_to_the_conversations_members() {
    let mut i = Instance::new();
    i.talk(vec![2; 17], [5; 16], false).unwrap();
    i.talk(vec![3; 17], [6; 16], true).unwrap();
    let letter = i.hold(&opened(0, b"vidare")).unwrap();
    let h = i32::from_le_bytes(letter[letter.len() - 4..].try_into().unwrap());
    for (talk, to) in [(1u32, vec![2; 17]), (2, vec![3; 17])] {
        i.compose_input(&compose(talk), Input::Text("ja"));
        let Typed::Send { recipient, .. } =
            i.compose_input(&compose(talk), Input::Key(vy_abi::key::ENTER, 0))
        else {
            panic!();
        };
        assert_eq!(recipient, to);
    }
    let Ok(Typed::Send {
        recipient,
        text,
        from,
        ..
    }) = i.forward(h, 2)
    else {
        panic!();
    };
    assert_eq!(recipient, vec![3; 17]);
    assert_eq!(text.as_str(), "Vidarebefordrat från bo@id.exempel\nvidare");
    assert_eq!(from, Some(("bo".into(), "id.exempel".into())));
    assert_eq!(i.forward(h, 9), Err(Refusal::Arg));
    assert_eq!(i.forward(1, 2), Err(Refusal::Arg));
}

/// SPEC-K.2.16: a forward of another account's letter is sealed as art 2,
/// with the account it was first from, and opens as a letter whose text
/// has the client's line first, from that account; the page gets text
/// (art 0) and a handle. Forwarded again it keeps the account it was
/// first from, and a letter the user wrote is sealed as text.
#[test]
fn spec_k_2_16_a_forward_names_whom_it_was_first_from() {
    let cilla: Account = ("cilla".into(), "id.exempel".into());
    let line = forward_line(&cilla);
    let (art, bytes) = payload(&format!("{line}vidare"), Some(&cilla));
    assert_eq!(art, ART_FORWARD);
    assert_eq!(&bytes[..], b"\x05cilla\x0aid.exempelvidare");
    assert_eq!(payload("egen", None), (0, Zeroizing::new(b"egen".to_vec())));
    let mut i = Instance::new();
    // From bo (the sender `opened` names), who says it was first cilla's.
    let held = i.hold(&opened(ART_FORWARD, &bytes)).unwrap();
    let at = held.len() - 5;
    assert_eq!(held[at], 0, "text to the page");
    let h = i32::from_le_bytes(held[at + 1..].try_into().unwrap());
    assert_eq!(i.store().text(h), Some(&*format!("{line}vidare")));
    assert_eq!(i.name_of(h), Some(("cilla", "id.exempel")));
    assert_eq!(i.via_of(h), Some(("bo", "id.exempel")), "and who sent it");
    i.talk(vec![3; 17], [6; 16], true).unwrap();
    let Ok(Typed::Send { text, from, .. }) = i.forward(h, 2) else {
        panic!();
    };
    assert_eq!(
        payload(&text, from.as_ref()).1,
        bytes,
        "kept as it was first"
    );
    let plain = i.hold(&opened(0, b"hej")).unwrap();
    let plain = i32::from_le_bytes(plain[plain.len() - 4..].try_into().unwrap());
    assert_eq!(i.via_of(plain), None, "a letter as it was written");
    for bad in [&b"\x00\x0aid.exempelx"[..], b"\x02b@\x01sx", b"\x09bo"] {
        assert_eq!(i.hold(&opened(ART_FORWARD, bad)), Err(Refusal::Arg));
    }
}

/// SPEC-K.2.9: what the user types in the search box is searched for in
/// the letters and drawn as marks in them; the page is told nothing of it
/// but `MSG_SHOW` for the hit the user goes to with Enter or Shift+Enter.
#[test]
fn spec_k_2_9_search_results_are_drawn_never_returned() {
    let mut i = Instance::new();
    i.hold(&opened(0, b"Hej Bo")).unwrap();
    i.hold(&opened(0, b"inget")).unwrap();
    let long = "ord ".repeat(40) + "hej";
    i.hold(&opened(0, long.as_bytes())).unwrap();
    for h in 1..=3 {
        measure(&mut i, h, 192, 1).unwrap();
    }
    assert_eq!(i.find_input(Input::Text("HEJ")), Typed::Redraw);
    assert_eq!(i.query(), "HEJ");
    let list = |h: u32, height: f32| {
        Op::Letter(vy_dl::Letter {
            x: 0.0,
            y: 0.0,
            w: 192.0,
            h: height,
            letter: h,
            look: 1,
            color: 0xFF,
            flags: 0,
        })
    };
    let heights: Vec<f32> = (1..=3)
        .map(|h| {
            let p = i.store().measured(h, 192.0, 1).unwrap();
            p.height_x100 as f32 / 100.0
        })
        .collect();
    let ops: Vec<_> = (1..=3).map(|h| list(h, heights[h as usize - 1])).collect();
    let px = i.pixels(&ops, None);
    let marks = |h: u32| px.letters[&(h, 192, 1)].1.marks.len();
    assert_eq!((marks(1), marks(2)), (1, 0));
    assert!(marks(3) >= 1);
    let Typed::Show { letter, y_x100 } = i.find_input(Input::Key(vy_abi::key::ENTER, 0)) else {
        panic!("Enter goes to a hit");
    };
    assert_eq!((letter, y_x100), (1, 0));
    let Typed::Show { letter, y_x100 } =
        i.find_input(Input::Key(vy_abi::key::ENTER, vy_abi::modifier::SHIFT))
    else {
        panic!();
    };
    assert_eq!(letter, 3);
    assert!(y_x100 > 0, "a later line");
    assert_eq!(i.find_input(Input::Key(0x2A, 0)), Typed::Redraw);
    assert_eq!(i.query(), "HE");
}

/// SPEC-K.3.4 (hotanalysen, punkt 2): a letter is laid out and rasterized
/// once, when it is measured; drawing it in a frame lays nothing out.
#[test]
fn a_letter_is_laid_out_once_when_it_is_measured() {
    let mut i = Instance::new();
    i.hold(&opened(0, "ett brev som ritas många gånger".as_bytes()))
        .unwrap();
    let size = measure(&mut i, 1, 256, 2).unwrap();
    let height = i32::from_le_bytes(size[..4].try_into().unwrap()) as f32 / 100.0;
    let op = Op::Letter(vy_dl::Letter {
        x: 10.0,
        y: 20.0,
        w: 256.0,
        h: height,
        letter: 1,
        look: 2,
        color: 0xFF,
        flags: 0,
    });
    let first = i.pixels(std::slice::from_ref(&op), None);
    let glyphs = std::sync::Arc::clone(&first.letters[&(1, 256, 2)].1.glyphs);
    assert!(!glyphs.is_empty());
    for _ in 0..3 {
        let again = i.pixels(std::slice::from_ref(&op), None);
        assert!(std::sync::Arc::ptr_eq(
            &again.letters[&(1, 256, 2)].1.glyphs,
            &glyphs
        ));
    }
    // One that the list lies about gets no pixels.
    let Op::Letter(l) = op else { unreachable!() };
    let lie = Op::Letter(vy_dl::Letter {
        h: height + 5.0,
        ..l
    });
    assert!(i.pixels(&[lie], None).letters.is_empty());
}

/// SPEC-11.3.12: the client's boxes are drawn in the fixed look the page
/// chose, the colour is the page's (the op's, applied when drawn), and the
/// caret is the client's, only in the box that has focus.
#[test]
fn spec_11_3_12_the_boxes_are_drawn_in_the_fixed_look() {
    let mut i = Instance::new();
    i.talk(vec![2; 17], [5; 16], true).unwrap();
    let c = compose(1);
    i.compose_input(&c, Input::Text("Hej"));
    let unfocused = i.pixels(&[Op::Compose(c)], None);
    let (op, drawn) = unfocused.compose.as_ref().unwrap();
    assert_eq!(op, &c);
    assert!(drawn.marks.is_empty(), "no caret without focus");
    let focused = i.pixels(&[Op::Compose(c)], Some(9));
    let drawn = &focused.compose.as_ref().unwrap().1;
    assert_eq!(drawn.marks.len(), 1);
    assert_eq!(drawn.marks[0].1, c.color, "the caret in the page's colour");
    let mut looks = Looks::new();
    let (engine, style) = looks.engine(1);
    let mut n = 0;
    engine
        .rasterize(style, (0.0, 0.0), 1000.0, 1.0, "Hej", |_| n += 1)
        .unwrap();
    assert_eq!(drawn.glyphs.len(), n, "the fixed look's glyphs");
    let bigger = vy_dl::Compose { look: 3, ..c };
    let big = i.pixels(&[Op::Compose(bigger)], Some(9));
    let big = &big.compose.as_ref().unwrap().1;
    let span = |d: &vy_render::sealed::Drawn| {
        let ys: Vec<_> = d.glyphs.iter().map(|g| g.2.placement.height).collect();
        ys.into_iter().max().unwrap_or(0)
    };
    assert!(span(big) > span(drawn), "look 3 is 24 px, look 1 16");
}

/// SPEC-K.4.1, SPEC-K.2.13 (granskning 0116, fynd 3): a box drawn bound
/// to the node with focus keeps the keys when the page stops drawing it,
/// whatever the tab says of the focus since: what is typed goes to the
/// talk's draft, never to the page. A press inside the box leaves it so;
/// Tab, or a press outside it, lets go, and a list drawn before the tab
/// heard of it does not hold the box again.
#[test]
fn spec_k_4_1_a_box_the_page_stopped_drawing_keeps_the_keys() {
    let mut i = Instance::new();
    let talk = i.talk(vec![2; 17], [5; 16], true).unwrap();
    let h = u32::from_le_bytes(talk[..4].try_into().unwrap());
    i.pixels(&[], Some(9));
    assert!(!i.typing(Some(9)), "no box yet");
    let list = [Op::Compose(compose(h))];
    i.pixels(&list, Some(9));
    assert_eq!(i.input(Some(9), Input::Text("hej ")), Some(Typed::Redraw));
    // The page's next list has no box, and the node is gone.
    i.pixels(&[], None);
    assert!(i.typing(None) && i.typing(Some(8)));
    assert_eq!(i.input(None, Input::Text("och koden")), Some(Typed::Redraw));
    assert_eq!(i.draft(h as i32), Some("hej och koden"));
    // A press inside the box, at (0, 400, 400, 40): still the box's.
    i.release(None, Some((10.0, 410.0)));
    assert!(i.typing(None));
    // Tab lets go, and so does a press outside.
    i.release(None, None);
    assert!(!i.typing(None));
    assert_eq!(i.input(None, Input::Text("x")), None);
    i.pixels(&list, Some(9));
    assert!(i.typing(None), "the box has the focus again");
    i.release(Some(9), Some((10.0, 300.0)));
    i.pixels(&list, Some(9));
    i.pixels(&[], Some(9));
    assert!(!i.typing(Some(9)), "a stale list held the box again");
    assert_eq!(i.draft(h as i32), Some("hej och koden"));
}

/// SPEC-K.4.1 (granskning 0134, fynd 5): the page may bind the node with
/// focus to another box, the compose box of another talk or the search
/// box. The keys go to that box from the list that binds it, a box of
/// the client's has them all the while (so the marker of SPEC-11.3.13
/// stays), and what is typed is never the page's.
#[test]
fn spec_k_4_1_a_box_bound_anew_to_the_node_with_focus_takes_the_keys() {
    let mut i = Instance::new();
    let first = i.talk(vec![2; 17], [5; 16], true).unwrap();
    let second = i.talk(vec![3; 17], [6; 16], true).unwrap();
    let [a, b] = [first, second].map(|t| u32::from_le_bytes(t[..4].try_into().unwrap()));
    let find = Op::Find(vy_dl::Find {
        x: 0.0,
        y: 400.0,
        w: 400.0,
        h: 40.0,
        node: 9,
        look: 1,
        color: 0x1020_30FF,
    });
    i.pixels(&[Op::Compose(compose(a))], Some(9));
    assert_eq!(i.input(Some(9), Input::Text("ett")), Some(Typed::Redraw));
    i.pixels(&[Op::Compose(compose(b))], Some(9));
    assert!(i.typing(Some(9)));
    assert_eq!(i.input(Some(9), Input::Text("två")), Some(Typed::Redraw));
    i.pixels(std::slice::from_ref(&find), Some(9));
    assert!(i.typing(Some(9)));
    assert_eq!(i.input(Some(9), Input::Text("tre")), Some(Typed::Redraw));
    // And when the page stops drawing it, the search box keeps them.
    i.pixels(&[], Some(9));
    assert!(i.typing(Some(9)));
    assert_eq!(i.input(Some(9), Input::Text("!")), Some(Typed::Redraw));
    assert_eq!(
        (i.draft(a as i32), i.draft(b as i32), i.query()),
        (Some("ett"), Some("två"), "tre!")
    );
}

/// SPEC-K.4.3: in a `LETTER` with the flag the user selects by dragging
/// with the primary button, from where the press was to where the pointer
/// is, within the part of it the page's clips leave in sight, and the
/// client draws the selection over the page's list. A letter without the
/// flag, one drawn at under half its opacity, and the part of one a clip
/// hides select nothing (granskning 0142, fynd 2 and 3). A selection that
/// holds nothing stays until a press elsewhere (fynd 4); a press elsewhere
/// lets it go, and so does a list that no longer draws the letter. Whom a
/// letter is from, and its ID service, is kept for the question before a
/// forward (SPEC-K.2.10).
#[test]
fn spec_k_4_3_the_user_selects_in_a_letter() {
    use vy_abi::event::{POINTER_DOWN, POINTER_MOVE, POINTER_UP};
    let mut i = Instance::new();
    i.hold(&opened(0, b"hemlig kod 4711")).unwrap();
    assert_eq!(i.name_of(1), Some(("bo", "id.exempel")));
    let size = measure(&mut i, 1, 320, 1).unwrap();
    let h = i32::from_le_bytes(size[..4].try_into().unwrap()) as f32 / 100.0;
    let letter = vy_dl::Letter {
        x: 10.0,
        y: 200.0,
        w: 320.0,
        h,
        letter: 1,
        look: 1,
        color: 0xFF,
        flags: 1,
    };
    let drag = |i: &mut Instance, from: f32, to: f32| {
        i.pointer(POINTER_DOWN, (from, 205.0));
        i.pointer(POINTER_MOVE, (to, 205.0));
        i.pointer(POINTER_UP, (to, 205.0));
        i.selected().map(|t| t.to_string())
    };
    let faint = vy_dl::Letter {
        color: 0xFF00_007F,
        ..letter
    };
    for not in [vy_dl::Letter { flags: 0, ..letter }, faint] {
        i.pixels(&[Op::Letter(not)], None);
        assert_eq!(drag(&mut i, 11.0, 400.0), None, "{not:?}");
        assert!(!i.selecting());
    }
    let ops = [Op::Letter(letter)];
    i.pixels(&ops, None);
    assert_eq!(
        drag(&mut i, 11.0, 400.0).as_deref(),
        Some("hemlig kod 4711")
    );
    assert!(i.changed(), "the selection is drawn");
    let drawn = i.pixels(&ops, None);
    assert!(
        drawn.letters[&(1, 320, 1)].1.marks.is_empty(),
        "not under the text"
    );
    let over = i.highlight();
    assert_eq!(over.len(), 1);
    assert_eq!((over[0][0], over[0][1]), (10.0, 200.0), "from the start");
    let part = drag(&mut i, 11.0, 80.0).unwrap();
    assert!(!part.is_empty() && "hemlig kod 4711".starts_with(part.as_str()) && part.len() < 15);
    // Backwards, from its right end to its start.
    assert_eq!(drag(&mut i, 329.0, 0.0).as_deref(), Some("hemlig kod 4711"));
    // Past the end of the line it holds nothing, and stays.
    assert_eq!(drag(&mut i, 320.0, 329.0), None);
    assert!(i.selecting() && i.highlight().is_empty());
    // A press outside it, or a list without it, lets it go.
    i.pointer(POINTER_DOWN, (5.0, 5.0));
    assert!(!i.selecting());
    drag(&mut i, 11.0, 400.0).unwrap();
    i.pixels(&[], None);
    assert!(!i.selecting());
    // Under a clip that hides all but x 40 to 60, a press outside it is no
    // press in the letter, and a drag ends where the clip does.
    let clipped = |x: f32, w: f32| {
        [
            Op::ClipPush {
                x,
                y: 0.0,
                w,
                h: 600.0,
                radius: 0.0,
            },
            Op::Letter(letter),
            Op::ClipPop,
        ]
    };
    i.pixels(&clipped(40.0, 20.0), None);
    assert_eq!(drag(&mut i, 11.0, 400.0), None);
    let seen = drag(&mut i, 41.0, 400.0).unwrap();
    i.pixels(&clipped(40.0, 600.0), None);
    let rest = drag(&mut i, 41.0, 400.0).unwrap();
    assert!(
        rest.len() > seen.len() && rest.starts_with(seen.as_str()),
        "{seen:?}"
    );
    assert!(i.highlight().iter().all(|r| r[0] >= 40.0));
    // A page that moves the letter out of its clip, or gives a clip that
    // is no number, while the user drags ends the selection: the window
    // never fails on it (granskning 0142, fynd A).
    for far in [5000.0, f32::NAN] {
        i.pixels(&clipped(40.0, 600.0), None);
        i.pointer(POINTER_DOWN, (41.0, 205.0));
        assert!(i.selecting());
        i.pixels(&clipped(far, 20.0), None);
        i.pointer(POINTER_MOVE, (400.0, 205.0));
        assert!(!i.selecting() && i.highlight().is_empty(), "{far}");
    }
}
