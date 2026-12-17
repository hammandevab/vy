//! Granskning 0109 (Brev, steg 1): the page against the SDK's mock host,
//! as the review tried it. Each test here shows a finding of
//! `docs/reviews/0109-brev.md` and is ignored until it is mended.

use super::*;
use alloc::vec;
use vy_sdk::mock;

const NONCE: [u8; relay::NONCE] = [0x5A; relay::NONCE];

fn nonce_answer() -> Vec<u8> {
    [&[1][..], &NONCE].concat()
}

/// How many requests the page has begun, all told.
fn posts() -> i32 {
    mock::with(|h| h.last_fetch)
}

fn last_verb() -> String {
    mock::with(|h| {
        let f = h.fetches.last().expect("a request to the relay");
        String::from(f.url.strip_prefix(RELAY).unwrap())
    })
}

fn last_body() -> Vec<u8> {
    mock::with(|h| h.fetches.last().unwrap().body.clone())
}

fn relay_says(page: &mut Page, status: i32, body: &[u8]) -> bool {
    let id = mock::with(|h| {
        let id = h.fetches.last().unwrap().id;
        assert!(h.answer_fetch(id, body.to_vec()));
        id
    });
    page.event(Event::FetchDone {
        request: id,
        status,
        bytes: body.len() as i32,
    })
}

fn last_ask() -> i32 {
    mock::with(|h| h.msg_requests.len() as i32)
}

/// A page registered with the relay, its first `fetch` asked for.
fn ready() -> Page {
    mock::reset();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.messaging = true;
    });
    let mut p = Page::init(
        Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        },
        8,
    )
    .unwrap();
    relay_says(&mut p, 200, &nonce_answer());
    p.event(Event::MsgDone {
        request: last_ask(),
        answer: Ok(b"the publication"),
    });
    relay_says(&mut p, 200, &[1, 10]);
    relay_says(&mut p, 200, &nonce_answer());
    p.event(Event::MsgDone {
        request: last_ask(),
        answer: Ok(&[3; 80]),
    });
    assert_eq!(last_verb(), "fetch");
    assert_eq!(p.phase, Phase::Ready);
    p
}

/// The cursor of the newest `fetch` the page asked for.
fn fetch_cursor(page: &mut Page) -> u64 {
    assert_eq!(last_verb(), "nonce");
    relay_says(page, 200, &nonce_answer());
    page.event(Event::MsgDone {
        request: last_ask(),
        answer: Ok(&[3; 80]),
    });
    assert_eq!(last_verb(), "fetch");
    let body = last_body();
    let at = 1 + relay::NONCE + 80;
    u64::from_le_bytes(body[at..at + 8].try_into().unwrap())
}

/// An answer of `msg_hold` (SPEC-K.2.3): who, and the letter's handle.
/// (Steg 1 had the text of `msg_open` here; steg 2's page never has it.)
fn held(session: u8, name: &str, handle: i32) -> Vec<u8> {
    let mut b = vec![session; 16];
    b.push(msg::NEW);
    b.push(15);
    b.extend_from_slice(b"id.exempel.test");
    b.extend_from_slice(&[session; 16]);
    b.push(name.len() as u8);
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&[8; 16]);
    // The letter's art (beslut 23): text, as a handle.
    b.push(msg::ART_TEXT);
    b.extend_from_slice(&handle.to_le_bytes());
    b
}

/// Fynd 4. The relay waits with at most two fetches at a time; a third
/// is answered at once with nothing. The page then asks again at once: a
/// challenge, a proof and a fetch, round after round, until the relay's
/// 120 challenges a minute per address answer 429 and the page is offline
/// (the next test). An empty answer that came at once should be followed
/// by a pause.
#[test]
fn review_0109_an_empty_answer_at_once_is_not_asked_again_at_once() {
    let mut p = ready();
    mock::with(|h| h.now_ms = 1_000);
    let before = posts();
    relay_says(&mut p, 200, &[1, 0, 0]);
    assert_eq!(
        posts(),
        before,
        "the page asked the relay again at once: {}",
        last_verb()
    );
}

/// Fynd 4. A relay that answers 429 or 503 once, or is gone for the
/// moment a new version of the server starts (every push to main), leaves
/// the page offline for good: no new try, and no button to try again.
#[test]
#[ignore = "fynd 4"]
fn review_0109_an_offline_page_tries_again() {
    let mut p = ready();
    relay_says(&mut p, 200, &[1, 0, 0]);
    relay_says(&mut p, 429, b"too many requests\n");
    assert!(matches!(p.phase, Phase::Offline(_)));
    let before = posts();
    for second in 1..=120 {
        mock::with(|h| h.now_ms = second * 1_000);
        mock::run_frame(&mut p, 1_000).unwrap();
    }
    assert!(posts() > before, "two minutes offline, and nothing asked");
}

/// Fynd 4. The client takes at most 16 requests that wait (SPEC-J.2.6),
/// and a fetch hands out up to 64 envelopes. Those the client did not
/// take (`E_RATE`) are neither opened nor acknowledged, but the cursor
/// passes them: they are not fetched again while the page is open, and
/// they stay in the queue, where they count towards its 1 000.
#[test]
fn review_0109_an_envelope_not_taken_now_is_fetched_again() {
    let mut p = ready();
    // The client takes no more now: steg 2's `msg_hold` (steg 1 had
    // `msg_open` and `msg_refusal` here).
    mock::with(|h| h.sealed_refusal = VyError::Rate.code());
    let mut queue = vec![1, 1, 0];
    queue.extend_from_slice(&9u64.to_le_bytes());
    queue.extend_from_slice(&4u16.to_le_bytes());
    queue.extend_from_slice(b"envl");
    relay_says(&mut p, 200, &queue);
    mock::with(|h| h.sealed_refusal = 0);
    assert!(p.done.is_empty(), "not acknowledged");
    let cursor = fetch_cursor(&mut p);
    assert!(cursor < 9, "the next fetch starts after it: {cursor}");
}

/// Fynd 5. Contacts are list items, which take no focus (SPEC-10.3.2):
/// with letters from two people, a user without a mouse cannot open the
/// other conversation. The buttons take focus, but Enter on them does
/// nothing (only Enter in a field does).
#[test]
fn review_0109_a_conversation_can_be_chosen_without_a_mouse() {
    let mut p = ready();
    let mut queue = vec![1, 2, 0];
    for (id, env) in [(5u64, b"aaaa"), (6, b"bbbb")] {
        queue.extend_from_slice(&id.to_le_bytes());
        queue.extend_from_slice(&4u16.to_le_bytes());
        queue.extend_from_slice(env);
    }
    relay_says(&mut p, 200, &queue);
    let first = last_ask() - 1;
    p.event(Event::MsgDone {
        request: first,
        answer: Ok(&held(4, "bosse", 1)),
    });
    p.event(Event::MsgDone {
        request: first + 1,
        answer: Ok(&held(5, "cyrus", 2)),
    });
    assert_eq!(p.contacts.len(), 2);
    assert_eq!(p.selected, Some(0));
    mock::with(|h| h.new_frame());
    mock::run_frame(&mut p, 16).unwrap();
    let focusable = [
        Role::Link,
        Role::Button,
        Role::Textbox,
        Role::Checkbox,
        Role::Radio,
        Role::MenuItem,
        Role::Tab,
        Role::Slider,
    ]
    .map(|r| r as i32);
    let reachable = mock::with(|h| {
        h.sem
            .iter()
            .any(|n| focusable.contains(&n.role) && n.text.contains("cyrus"))
    });
    assert!(reachable, "no node for cyrus takes the focus");
}
