//! The page against the SDK's mock host: what it asks the relay and the
//! client, in what order, and what it does with the answers. The mock
//! keeps no text: the page gets handles (SPEC-K.2.2), and a test delivers
//! the client's answers itself.

use super::*;
use alloc::vec;
use vy_sdk::event::Modifiers;
use vy_sdk::mock;
use vy_sdk::NodeId;

const NONCE: [u8; relay::NONCE] = [0x5A; relay::NONCE];
/// The bytes of appendix J the page hands the client (SPEC-J.2.2,
/// SPEC-J.2.3): the SDK writes them, and the tests read them.
const OP_PUBLISH: u8 = 1;
const OP_PROVE: u8 = 2;
const TO_BUNDLE: u8 = 1;
const TO_SESSION: u8 = 2;

fn page(messaging: bool) -> Page {
    mock::reset();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.messaging = messaging;
    });
    Page::init(
        Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        },
        8,
    )
    .unwrap()
}

/// The newest request to the relay: its verb and body.
fn last_post() -> (String, Vec<u8>) {
    mock::with(|h| {
        let f = h.fetches.last().expect("a request to the relay");
        assert_eq!(f.method, Method::Post as i32, "every verb is a POST");
        let verb = f.url.strip_prefix(RELAY).expect("the relay's own origin");
        (String::from(verb), f.body.clone())
    })
}

/// Answer the newest request to the relay with `body` and deliver it.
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

fn nonce_answer() -> Vec<u8> {
    [&[1][..], &NONCE].concat()
}

/// The newest request to the client: the import and the bytes.
fn last_ask() -> (&'static str, Vec<u8>, i32) {
    mock::with(|h| {
        let (name, bytes) = h
            .msg_requests
            .last()
            .expect("a request to the client")
            .clone();
        (name, bytes, h.msg_requests.len() as i32)
    })
}

fn press(page: &mut Page, part: impl Fn(&Layout) -> Rect) -> bool {
    let r = part(&page.layout());
    page.event(Event::PointerDown {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
        button: 1,
        modifiers: Modifiers(0),
    })
}

/// An answer of `msg_hold`, as the client gives it (SPEC-K.2.3): who a
/// letter of text is from, and its handle; nothing of the text.
fn held(session: u8, status: u8, name: &str, handle: i32) -> Vec<u8> {
    let mut b = who(session, status, name);
    b.push(msg::ART_TEXT);
    b.extend_from_slice(&handle.to_le_bytes());
    b
}

/// An answer of `msg_hold` for the page's own data (art 1, beslut 23).
fn held_data(session: u8, status: u8, name: &str, data: &[u8]) -> Vec<u8> {
    let mut b = who(session, status, name);
    b.push(msg::ART_DATA);
    b.extend_from_slice(&(data.len() as u32).to_le_bytes());
    b.extend_from_slice(data);
    b
}

/// The part of an answer of `msg_hold` up to the sender's device: the
/// session, the status, the service, the account, the name.
fn who(session: u8, status: u8, name: &str) -> Vec<u8> {
    let mut b = vec![session; 16];
    b.push(status);
    b.push(15);
    b.extend_from_slice(b"id.exempel.test");
    b.extend_from_slice(&[9; 16]);
    b.push(name.len() as u8);
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&[8; 16]);
    b
}

/// The calls of sealed text the page has made, by import.
fn calls(import: &str) -> Vec<(Vec<f64>, Vec<u8>)> {
    mock::with(|h| {
        h.sealed_calls
            .iter()
            .filter(|(name, _, _)| *name == import)
            .map(|(_, nums, bytes)| (nums.clone(), bytes.clone()))
            .collect()
    })
}

/// The id of the newest request of `import`.
fn request_of(import: &str) -> i32 {
    mock::with(|h| {
        h.msg_requests
            .iter()
            .rposition(|(name, _)| *name == import)
            .expect("a request of the import") as i32
            + 1
    })
}

/// A frame, with the answers the client gives before it delivered first.
fn frame(page: &mut Page) {
    mock::with(|h| h.new_frame());
    mock::run_frame(page, 16).unwrap();
}

/// The client's answer to the newest `msg_measure`: `height` at the
/// width it was asked for.
fn measured(page: &mut Page, height: f32) -> bool {
    let (nums, _) = calls("msg_measure").pop().expect("a measure");
    page.event(Event::MsgSize {
        request: request_of("msg_measure"),
        height: Ok(height),
        width: nums[1] as i32,
    })
}

/// Press the composer of the conversation shown, and let the client give
/// the talk `talk`.
fn talk(page: &mut Page, talk: i32) {
    assert!(press(page, |l| l.field));
    let id = request_of("msg_talk");
    let mut answer = talk.to_le_bytes().to_vec();
    answer.extend_from_slice(&[8; 16]);
    page.event(Event::MsgDone {
        request: id,
        answer: Ok(&answer),
    });
}

/// What the client's compose box sent, as `MSG_SENT` bears it: the
/// session, the sent letter's handle, the device and the envelope.
fn sent_answer(session: u8, letter: i32, envelope: &[u8]) -> Vec<u8> {
    let mut b = vec![session; 16];
    b.extend_from_slice(&letter.to_le_bytes());
    b.extend_from_slice(&[8; 16]);
    b.extend_from_slice(&(envelope.len() as u16).to_le_bytes());
    b.extend_from_slice(envelope);
    b
}

/// A page that has said who it is to the relay: `Ready`, with its first
/// `fetch` asked for.
fn ready() -> Page {
    let mut p = page(true);
    assert_eq!(last_post(), (String::from("nonce"), vec![1]));
    relay_says(&mut p, 200, &nonce_answer());
    let (import, bytes, id) = last_ask();
    assert_eq!(import, "msg_device");
    assert_eq!(bytes, [&[OP_PUBLISH][..], &NONCE].concat());
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(b"the publication"),
    });
    assert_eq!(
        last_post(),
        (
            String::from("device"),
            [&[1][..], &NONCE, b"the publication"].concat()
        ),
        "the challenge and the publication, as the client gave it"
    );
    relay_says(&mut p, 200, &[1, 10]);
    assert_eq!(p.phase, Phase::Ready);
    assert_eq!(last_post().0, "nonce");
    relay_says(&mut p, 200, &nonce_answer());
    let (import, bytes, id) = last_ask();
    assert_eq!((import, bytes[0]), ("msg_device", OP_PROVE));
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[3; 80]),
    });
    let (verb, body) = last_post();
    assert_eq!(verb, "fetch");
    assert_eq!(
        body,
        relay::fetch(&NONCE, &[3; 80], 0, relay::WAIT | relay::NEXT)
    );
    p
}

/// Beslut 1 (hotanalysen punkt 1, 11): the page keeps nothing. Its
/// manifest asks for no `storage`, and what it has lives in its memory.
#[test]
fn manifest_asks_for_no_storage() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../conformance/manifests/brev.json"
    );
    let draft = std::fs::read_to_string(path).unwrap();
    assert!(!draft.contains("storage"), "{draft}");
    for cap in ["\"messaging\"", "\"net\"", "\"ime\""] {
        assert!(draft.contains(cap), "{cap}");
    }
    assert!(draft.contains("\"abi\": \"1.8\""));
    assert!(
        draft.contains("\"messaging\": {\"sealed\": true}"),
        "a sealed page (SPEC-K.2.1)"
    );
    assert!(
        !draft.contains("clipboard"),
        "never with sealed (SPEC-8.2.7)"
    );
    assert!(draft.contains("https://brev.exempel.test"));
    assert_eq!(relay(), RELAY);
}

/// A site publishes the page with its own origin over the block
/// (`vy-publish build --origin`, tools/publish_site.sh), and the relay is
/// under it; an unfitted module keeps the conformance cases' site, and a
/// block that holds no origin is read as that too.
#[test]
fn the_relay_is_under_the_origin_the_site_wrote() {
    let block = |text: &str| {
        let mut raw = [b' '; ORIGIN_LEN];
        raw[..text.len()].copy_from_slice(text.as_bytes());
        raw
    };
    for (written, read) in [
        (
            "VY-SITE-ORIGIN https://vy-production-d83b.up.railway.app",
            "https://vy-production-d83b.up.railway.app",
        ),
        (
            "VY-SITE-ORIGIN http://127.0.0.1:20123",
            "http://127.0.0.1:20123",
        ),
        ("VY-SITE-ORIGIN ", DEFAULT_ORIGIN),
        ("VY-SITE-ORIGIN ftp://x", DEFAULT_ORIGIN),
    ] {
        assert_eq!(parse_origin(&block(written)), read, "{written}");
    }
    assert_eq!(origin(), DEFAULT_ORIGIN);
    let marker = b"VY-SITE-ORIGIN ";
    assert_eq!(&ORIGIN[..MARKER_LEN], marker);
}

/// The first time, the client must ask the user, and only on a press:
/// the page shows "Anslut till Brev" and asks again from its click, with
/// the challenge it holds. A no is shown as one, and nothing more is
/// asked.
#[test]
fn the_page_asks_on_a_press_and_takes_a_no() {
    let mut p = page(true);
    mock::with(|h| h.msg_refusal = VyError::Gesture.code());
    relay_says(&mut p, 200, &nonce_answer());
    assert_eq!(p.phase, Phase::Connect);
    mock::with(|h| h.msg_refusal = 0);
    assert!(press(&mut p, |l| l.connect));
    assert_eq!(p.phase, Phase::Connecting);
    let (_, bytes, id) = last_ask();
    assert_eq!(bytes[1..], NONCE, "the challenge it held");
    p.event(Event::MsgDone {
        request: id,
        answer: Err(VyError::Denied),
    });
    assert_eq!(p.phase, Phase::Denied);
    let asked = mock::with(|h| h.fetches.len());
    assert!(!press(&mut p, |l| l.connect));
    assert_eq!(mock::with(|h| h.fetches.len()), asked);

    // Without `messaging` granted or asked about: a no at once.
    let mut p = page(false);
    relay_says(&mut p, 200, &nonce_answer());
    assert_eq!(p.phase, Phase::Denied);
}

/// A letter from bosse: held by the client, a new conversation with its
/// handle, and acknowledged with a proof of its own; the next fetch goes
/// on from its id. The client measures it before it is drawn, and draws
/// it; the page never asks for the text. The answer is written in the
/// client's box of a talk in the session the letter came in, and its
/// envelope goes to the relay as the client gave it.
#[test]
fn a_letter_comes_and_an_answer_goes() {
    let mut p = ready();
    let mut queue = vec![1, 1, 0];
    queue.extend_from_slice(&77u64.to_le_bytes());
    queue.extend_from_slice(&8u16.to_le_bytes());
    queue.extend_from_slice(b"envelope");
    relay_says(&mut p, 200, &queue);
    let (import, bytes, id) = last_ask();
    assert_eq!((import, bytes.as_slice()), ("msg_hold", &b"envelope"[..]));
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&held(4, msg::NEW, "bosse", 1)),
    });
    assert_eq!(p.contacts.len(), 1);
    let c = &p.contacts[0];
    assert_eq!(
        (c.name.as_str(), c.note, c.session),
        ("bosse", Note::New, Some([4; 16]))
    );
    assert_eq!(c.letters[0].handle, 1);
    assert_eq!(p.selected, Some(0));
    // Measured in the next frame, at a width of 64s, in the fixed look;
    // not drawn before it is.
    frame(&mut p);
    let (nums, _) = calls("msg_measure").pop().unwrap();
    assert_eq!(nums, [1.0, 320.0, LOOK as f64]);
    assert!(calls("dl_letter").is_empty());
    assert!(measured(&mut p, 40.0));
    frame(&mut p);
    let (nums, _) = calls("dl_letter").pop().unwrap();
    assert_eq!((nums[0], nums[3], nums[4]), (1.0, 320.0, LOOK as f64));
    assert_eq!(nums[5] as u32 as i32, INK.0 as i32, "in the page's colour");
    let (nums, _) = calls("sem_letter").pop().unwrap();
    assert_eq!(nums, [ID_LETTER as f64, 1.0]);
    // Measured once at a width: the next frame asks nothing.
    frame(&mut p);
    assert_eq!(calls("msg_measure").len(), 1);

    // Acknowledged: a challenge, a proof, the id.
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    assert_eq!(
        last_post(),
        (
            String::from("ack"),
            relay::ack(&NONCE, &[6; 80], &[77], false)
        )
    );
    relay_says(&mut p, 200, &[1]);
    assert_eq!(last_post().0, "nonce", "and the next fetch");

    // The answer: a talk in the session, on a press in the composer.
    talk(&mut p, 2);
    let (_, bytes) = calls("msg_talk").pop().unwrap();
    assert_eq!(bytes, [&[TO_SESSION][..], &[4; 16]].concat());
    assert_eq!(p.contacts[0].talk, Some(2));
    assert_eq!(p.contacts[0].note, Note::None, "the client has asked");
    frame(&mut p);
    let (nums, _) = calls("dl_compose").pop().unwrap();
    assert_eq!((nums[0], nums[1]), (2.0, ID_COMPOSER as f64));
    // Enter in the client's box: the page gets the envelope.
    assert!(p.event(Event::MsgSent {
        talk: 2,
        answer: Ok(&sent_answer(4, 3, b"sealed envelope")),
    }));
    assert_eq!(
        last_post(),
        (
            String::from("send"),
            [&[1][..], b"sealed envelope"].concat()
        )
    );
    assert_eq!(p.contacts[0].letters[1].handle, 3);
    assert_eq!(p.contacts[0].letters[1].state, State::Sending);
    relay_says(&mut p, 200, &[1, 0, 0, 0, 0, 0, 0, 0, 9]);
    assert_eq!(p.contacts[0].letters[1].state, State::Sent);
    let asked: Vec<&str> = mock::with(|h| h.msg_requests.iter().map(|r| r.0).collect());
    assert!(
        !asked.contains(&"msg_open") && !asked.contains(&"msg_seal"),
        "no plain text asked for: {asked:?}"
    );
}

/// A contact by name: the relay's bundle, and a talk to its device on a
/// press; an account the relay does not know is said to be one. A no
/// from the client leaves the contact without a talk, and the next press
/// asks again.
#[test]
fn a_contact_by_name_and_a_first_letter() {
    let mut p = ready();
    p.event(Event::Focus {
        node: NodeId(ID_NAME),
        gained: true,
        keyboard: true,
    });
    p.event(Event::TextInput { text: "cyrus" });
    assert!(press(&mut p, |l| l.add));
    assert_eq!(last_post(), (String::from("keys"), b"\x01cyrus".to_vec()));
    relay_says(&mut p, 404, b"no such account");
    assert_eq!(p.contacts[0].note, Note::Missing);
    assert!(!press(&mut p, |l| l.field), "no bundle, no talk");

    p.event(Event::TextInput { text: "bosse" });
    p.event(Event::KeyDown {
        code: key::ENTER,
        modifiers: Modifiers(0),
        repeat: false,
    });
    relay_says(&mut p, 200, b"\x01the bundle");
    assert_eq!(p.selected, Some(1));
    assert_eq!(p.contacts[1].bundle.as_deref(), Some(&b"the bundle"[..]));
    assert!(press(&mut p, |l| l.field));
    let (import, bytes, id) = last_ask();
    assert_eq!(import, "msg_talk");
    assert_eq!(bytes[..3], [TO_BUNDLE, 10, 0]);
    assert_eq!(&bytes[3..], b"the bundle");
    assert!(p.contacts[1].talking);
    assert!(!press(&mut p, |l| l.field), "one at a time");
    p.event(Event::MsgDone {
        request: id,
        answer: Err(VyError::Denied),
    });
    let c = &p.contacts[1];
    assert_eq!((c.talk, c.talking), (None, false));
    assert!(c.problem.is_some_and(|w| w.contains("nej")));
    talk(&mut p, 1);
    assert_eq!(p.contacts[1].talk, Some(1));
    assert_eq!(p.contacts[1].problem, None);
}

/// An envelope whose sender's certificate has run out (`Net`) is not
/// acknowledged: it stays in the queue and opens later (beslut 17). One
/// that never opens (`Arg`) is.
#[test]
fn a_letter_the_client_cannot_vouch_for_yet_stays() {
    let mut p = ready();
    let mut queue = vec![1, 2, 0];
    for (id, env) in [(5u64, b"aaaa"), (6, b"bbbb")] {
        queue.extend_from_slice(&id.to_le_bytes());
        queue.extend_from_slice(&4u16.to_le_bytes());
        queue.extend_from_slice(env);
    }
    relay_says(&mut p, 200, &queue);
    let first = request_of("msg_hold") - 1;
    p.event(Event::MsgDone {
        request: first,
        answer: Err(VyError::Net),
    });
    p.event(Event::MsgDone {
        request: first + 1,
        answer: Err(VyError::Arg),
    });
    assert_eq!(p.done, [6]);
    assert_eq!(p.cursor, 6);
    assert!(p.contacts.is_empty());
}

/// The client's compose box takes at most `MAX_INPUT` bytes: a first
/// letter with who it is from must fit in a body the relay reads (beslut
/// 18). What the user types into the composer before the box is there is
/// not the page's to keep.
#[test]
fn the_composer_has_a_limit() {
    let mut p = ready();
    p.contacts.push(Contact::new("bosse"));
    p.contacts[0].session = Some([4; 16]);
    p.selected = Some(0);
    p.event(Event::Focus {
        node: NodeId(ID_COMPOSER),
        gained: true,
        keyboard: true,
    });
    assert!(!p.event(Event::TextInput { text: "hej" }));
    talk(&mut p, 1);
    frame(&mut p);
    let (nums, _) = calls("dl_compose").pop().unwrap();
    assert_eq!(nums[8], MAX_INPUT as f64);
    assert_eq!(nums[6], LOOK as f64);
    // The box is inside the field's frame, whose line is the accent while
    // it has the focus (SPEC-K.4.2).
    let field = p.layout().field;
    assert!(nums[2] > field.x as f64 && nums[4] < field.w as f64);
}

/// How many requests the page has begun, all told.
fn posted() -> i32 {
    mock::with(|h| h.last_fetch)
}

/// One frame at `ms` on the host's clock.
fn frame_at(page: &mut Page, ms: i64) {
    mock::with(|h| h.now_ms = ms);
    mock::run_frame(page, 16).unwrap();
}

/// A round with the relay from its challenge: the challenge answered, the
/// proof given, and the `fetch` asked for: its cursor.
fn round(page: &mut Page) -> u64 {
    assert_eq!(last_post().0, "nonce");
    relay_says(page, 200, &nonce_answer());
    let (import, _, id) = last_ask();
    assert_eq!(import, "msg_device");
    page.event(Event::MsgDone {
        request: id,
        answer: Ok(&[3; 80]),
    });
    let (verb, body) = last_post();
    assert_eq!(verb, "fetch");
    let at = 1 + relay::NONCE + 80;
    u64::from_le_bytes(body[at..at + 8].try_into().unwrap())
}

/// A queue as the relay answers `fetch`: ids and envelopes.
fn queue(envelopes: &[(u64, &[u8])]) -> Vec<u8> {
    let mut q = vec![1];
    q.extend_from_slice(&(envelopes.len() as u16).to_le_bytes());
    for (id, e) in envelopes {
        q.extend_from_slice(&id.to_le_bytes());
        q.extend_from_slice(&(e.len() as u16).to_le_bytes());
        q.extend_from_slice(e);
    }
    q
}

/// Granskning 0109, fynd 4: an empty answer that came at once (the relay
/// had no room to wait) is followed by a pause, two seconds and then four
/// at most (granskning 0113, fynd 5: a minute was too long for a letter
/// between two windows on one computer); an empty answer after the
/// relay's whole wait by the next round at once.
#[test]
fn an_empty_answer_at_once_is_followed_by_a_pause() {
    let mut p = ready();
    mock::with(|h| h.now_ms = 1_000);
    relay_says(&mut p, 200, &[1, 0, 0]);
    let asked = posted();
    for t in [1_500, 2_000, 2_999] {
        frame_at(&mut p, t);
        assert_eq!(posted(), asked, "at {t}");
    }
    frame_at(&mut p, 3_000);
    assert_eq!(round(&mut p), 0);
    mock::with(|h| h.now_ms = 4_000);
    relay_says(&mut p, 200, &[1, 0, 0]);
    frame_at(&mut p, 7_999);
    assert_eq!(posted(), asked + 2, "four seconds the second time");
    frame_at(&mut p, 8_000);
    round(&mut p);
    mock::with(|h| h.now_ms = 9_000);
    relay_says(&mut p, 200, &[1, 0, 0]);
    frame_at(&mut p, 12_999);
    assert_eq!(posted(), asked + 4, "and four at most");
    frame_at(&mut p, 13_000);
    round(&mut p);
    mock::with(|h| h.now_ms = 37_000);
    relay_says(&mut p, 200, &[1, 0, 0]);
    assert_eq!(last_post().0, "nonce", "the relay waited: at once");
}

/// Fynd 4: a relay that answers 429 or 503, or is gone for a moment, makes
/// the page offline for a while, not for good: it tries again after two
/// seconds, then four, and at once when the user presses "Försök igen
/// nu". (The review's own test of this begins from an empty answer that
/// came at once, which is not asked again at once; here the clock moves
/// before the error.)
#[test]
fn an_offline_page_tries_again_after_a_pause_and_at_a_press() {
    let mut p = ready();
    mock::with(|h| h.now_ms = 30_000);
    relay_says(&mut p, 429, b"too many requests\n");
    assert!(matches!(p.phase, Phase::Offline(_)));
    let asked = posted();
    frame_at(&mut p, 31_999);
    assert_eq!(posted(), asked);
    frame_at(&mut p, 32_000);
    assert_eq!(p.phase, Phase::Ready);
    round(&mut p);
    relay_says(&mut p, 503, b"busy\n");
    assert!(matches!(p.phase, Phase::Offline(_)));
    let asked = posted();
    frame_at(&mut p, 35_999);
    assert_eq!(posted(), asked, "four seconds the second time");
    mock::with(|h| h.new_frame());
    mock::run_frame(&mut p, 16).unwrap();
    let button = mock::with(|h| {
        h.sem
            .iter()
            .any(|n| n.id == ID_CONNECT && n.text == "Försök igen nu")
    });
    assert!(button);
    assert!(press(&mut p, |l| l.connect));
    assert_eq!(p.phase, Phase::Ready);
    assert_eq!(round(&mut p), 0, "at once, from where it was");
}

/// Fynd 4: the page opens no more envelopes than the client takes (16
/// waiting, SPEC-J.2.6), and the next fetch starts after the last it took:
/// the rest come again.
#[test]
fn every_envelope_is_fetched_also_past_sixteen() {
    let mut p = ready();
    let many: Vec<(u64, &[u8])> = (1..=20u64).map(|id| (id, &b"envl"[..])).collect();
    relay_says(&mut p, 200, &queue(&many));
    let opens = mock::with(|h| {
        h.msg_requests
            .iter()
            .filter(|(name, _)| *name == "msg_hold")
            .count()
    });
    assert_eq!(opens, MAX_ASKS);
    assert_eq!(p.cursor, 16);
    let first = request_of("msg_hold") - 15;
    for request in first..first + 16 {
        p.event(Event::MsgDone {
            request,
            answer: Err(VyError::Arg),
        });
    }
    // Acknowledged, and then the rest from 17 on.
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    let ids: Vec<u64> = (1..=16).collect();
    assert_eq!(
        last_post(),
        (
            String::from("ack"),
            relay::ack(&NONCE, &[6; 80], &ids, false)
        )
    );
    relay_says(&mut p, 200, &[1]);
    assert_eq!(round(&mut p), 16);
}

/// Beslut 17 with fynd 4: an envelope whose sender's certificate had run
/// out (`Net`) stays in the queue, and once a letter has opened it is
/// fetched and opened again: the sender may have renewed.
#[test]
fn a_held_letter_is_fetched_again_once_a_letter_opens() {
    let mut p = ready();
    relay_says(&mut p, 200, &queue(&[(5, b"aaaa")]));
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Err(VyError::Net),
    });
    assert_eq!(round(&mut p), 5);
    relay_says(&mut p, 200, &queue(&[(6, b"bbbb")]));
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&held(4, msg::NEW, "bosse", 1)),
    });
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    relay_says(&mut p, 200, &[1]);
    assert_eq!(round(&mut p), 4, "from before the held one");
    relay_says(&mut p, 200, &queue(&[(5, b"aaaa")]));
    let (import, bytes, _) = last_ask();
    assert_eq!((import, bytes.as_slice()), ("msg_hold", &b"aaaa"[..]));
}

/// Fynd 1: a letter from a device of a contact that is not the one the
/// client knew (`CHANGED`) marks the contact "ny enhet, bekräfta" until
/// the user has a talk with it, which the client asks about first; a no
/// leaves the mark. The talk the contact had is dropped: it sealed to the
/// old device.
#[test]
fn a_new_device_is_marked_until_the_user_has_written() {
    let mut p = ready();
    relay_says(&mut p, 200, &queue(&[(5, b"aaaa"), (6, b"bbbb")]));
    let first = request_of("msg_hold") - 1;
    p.event(Event::MsgDone {
        request: first,
        answer: Ok(&held(4, msg::KNOWN, "bosse", 1)),
    });
    talk(&mut p, 2);
    p.event(Event::MsgDone {
        request: first + 1,
        answer: Ok(&held(5, msg::CHANGED, "bosse", 3)),
    });
    assert_eq!(p.contacts[0].note, Note::Changed);
    assert_eq!(p.contacts[0].second_line(), "ny enhet, bekräfta");
    assert_eq!(p.contacts[0].talk, None);
    assert_eq!(calls("msg_drop").pop().unwrap().0, [2.0]);
    frame(&mut p);
    let shown = mock::with(|h| h.sem.iter().any(|n| n.text.contains("ny enhet")));
    assert!(shown);
    let talked = [&4i32.to_le_bytes()[..], &[8; 16]].concat();
    for answer in [Err(VyError::Denied), Ok(&talked[..])] {
        assert!(press(&mut p, |l| l.field));
        let (import, bytes, id) = last_ask();
        assert_eq!(import, "msg_talk");
        assert_eq!(bytes, [&[TO_SESSION][..], &[5; 16]].concat());
        let still = answer.is_err();
        p.event(Event::MsgDone {
            request: id,
            answer,
        });
        assert_eq!(p.contacts[0].note == Note::Changed, still);
    }
}

/// Fynd 1: the relay says 410 to a letter for a device that has been
/// replaced. The letter is not sent and the page never had its text: it
/// says so. The account's new bundle is fetched, the talk is dropped, and
/// the contact is marked as a new device: the next talk is to the bundle,
/// which the client asks about.
#[test]
fn a_letter_to_a_replaced_device_fetches_the_new_bundle() {
    let mut p = ready();
    relay_says(&mut p, 200, &queue(&[(5, b"aaaa")]));
    p.event(Event::MsgDone {
        request: request_of("msg_hold"),
        answer: Ok(&held(4, msg::KNOWN, "bosse", 1)),
    });
    talk(&mut p, 2);
    p.event(Event::MsgSent {
        talk: 2,
        answer: Ok(&sent_answer(4, 3, &[4u8; 40])),
    });
    assert_eq!(last_post().0, "send");
    relay_says(&mut p, 410, b"replaced by a new device\n");
    assert!(matches!(
        p.contacts[0].letters[1].state,
        State::Failed("mottagaren har en ny enhet: skriv igen")
    ));
    assert_eq!(last_post(), (String::from("keys"), b"\x01bosse".to_vec()));
    relay_says(&mut p, 200, b"\x01the new bundle");
    let c = &p.contacts[0];
    assert_eq!((c.session, c.note, c.talk), (None, Note::Changed, None));
    assert!(press(&mut p, |l| l.field));
    let (import, bytes, _) = last_ask();
    assert_eq!((import, bytes[0]), ("msg_talk", TO_BUNDLE));
}

/// Fynd 1: the relay says 410 to the page's own fetch when another device
/// of the account has taken over. The page says so, and "Använd Brev här"
/// publishes its device again.
#[test]
fn a_replaced_device_says_so_and_can_take_it_back() {
    let mut p = ready();
    relay_says(&mut p, 410, b"replaced by a new device\n");
    assert_eq!(p.phase, Phase::Replaced);
    mock::with(|h| h.new_frame());
    mock::run_frame(&mut p, 16).unwrap();
    let said = mock::with(|h| {
        h.sem
            .iter()
            .any(|n| n.text == "Brev används på en annan enhet")
            && h.sem.iter().any(|n| n.text == "Använd Brev här")
    });
    assert!(said);
    assert!(press(&mut p, |l| l.connect));
    assert_eq!(last_post().0, "nonce");
    relay_says(&mut p, 200, &nonce_answer());
    let (import, bytes, _) = last_ask();
    assert_eq!((import, bytes[0]), ("msg_device", OP_PUBLISH));
}

/// Fynd 5: every contact is a button with an id of its own, so Tab
/// reaches it; Enter or the space bar on it opens its conversation; and
/// the focus is drawn, on a contact and on a button (SPEC-10.3).
#[test]
fn contacts_are_chosen_with_the_keyboard_and_the_focus_is_drawn() {
    let mut p = ready();
    relay_says(&mut p, 200, &queue(&[(5, b"aaaa"), (6, b"bbbb")]));
    let first = request_of("msg_hold") - 1;
    for (request, name) in [(first, "bosse"), (first + 1, "cyrus")] {
        // Two accounts: the account's number after the service's host.
        let mut letter = held(request as u8, msg::NEW, name, request);
        letter[33..49].fill(request as u8);
        p.event(Event::MsgDone {
            request,
            answer: Ok(&letter),
        });
    }
    assert_eq!(p.selected, Some(0));
    mock::with(|h| h.new_frame());
    mock::run_frame(&mut p, 16).unwrap();
    let buttons: Vec<i32> = mock::with(|h| {
        h.sem
            .iter()
            .filter(|n| n.role == Role::Button as i32 && n.text.starts_with("cyrus"))
            .map(|n| n.id)
            .collect()
    });
    assert_eq!(buttons, [ID_CONTACT - 1]);
    p.event(Event::Focus {
        node: NodeId(ID_CONTACT - 1),
        gained: true,
        keyboard: true,
    });
    assert!(p.contacts[1].unread);
    assert!(p.event(Event::KeyDown {
        code: key::SPACE,
        modifiers: Modifiers(0),
        repeat: false,
    }));
    assert_eq!(p.selected, Some(1));
    assert!(!p.contacts[1].unread);
    // The ring: a line of the accent along the top of the row.
    mock::run_frame(&mut p, 16).unwrap();
    let row = Rect::new(0.0, p.layout().list.y + ROW_H, p.layout().side.w, ROW_H).inset(1.0);
    let ring = |r: Rect| {
        mock::with(|h| {
            h.frame_ops().iter().any(|o| {
                matches!(o, mock::Op::Rect { x, y, w, h, color, .. }
                    if (*x, *y, *w, *h) == (r.x, r.y, r.w, r.h) && *color == ACCENT.0)
            })
        })
    };
    assert!(ring(Rect::new(row.x, row.y, row.w, 2.0)));
    // The composer's ring, and Enter on it: a talk in cyrus's session.
    p.event(Event::Focus {
        node: NodeId(ID_COMPOSER),
        gained: true,
        keyboard: true,
    });
    mock::run_frame(&mut p, 16).unwrap();
    assert!(ring(p.layout().field));
    p.event(Event::KeyDown {
        code: key::ENTER,
        modifiers: Modifiers(0),
        repeat: false,
    });
    let (import, bytes, _) = last_ask();
    assert_eq!((import, bytes[0]), ("msg_talk", TO_SESSION));
}

/// SPEC-K.2.4: the client measures a letter at no more than four pairs
/// of width and look. The page lays letters out at a multiple of 64 from
/// 192 to 384 in one look, so a window of any width, and any number of
/// resizes, needs no fifth.
#[test]
fn a_letter_is_measured_at_four_widths_at_most() {
    let mut p = ready();
    relay_says(&mut p, 200, &queue(&[(5, b"aaaa")]));
    p.event(Event::MsgDone {
        request: request_of("msg_hold"),
        answer: Ok(&held(4, msg::KNOWN, "bosse", 1)),
    });
    for width in [800.0, 480.0, 640.0, 1920.0, 3000.0, 400.0, 720.0, 800.0] {
        p.resize(Window {
            width,
            height: 600.0,
            scale: 1.0,
        });
        frame(&mut p);
        if p.contacts[0].letters[0].measuring {
            measured(&mut p, 60.0);
        }
        frame(&mut p);
    }
    let widths: Vec<f64> = calls("msg_measure").iter().map(|c| c.0[1]).collect();
    let mut seen = widths.clone();
    seen.sort_by(f64::total_cmp);
    seen.dedup();
    assert_eq!(widths.len(), seen.len(), "a width once: {widths:?}");
    assert!(seen.len() <= 4, "{seen:?}");
    assert!(seen
        .iter()
        .all(|w| (192.0..=384.0).contains(w) && w % 64.0 == 0.0));
    assert!(calls("msg_measure").iter().all(|c| c.0[2] == LOOK as f64));
}

/// Beslut 23, the page's half of `page_data_never_draws_as_a_letter_
/// and_text_never_reaches_the_page`: another page's data, which the
/// client says is of the art data, is never drawn as a letter, nor made a
/// conversation or a request; it is acknowledged like any envelope. A
/// letter of the art text from the same sender right after is one, as a
/// handle: its text never reaches the page (SPEC-K.2.3).
#[test]
fn page_data_never_draws_as_a_letter() {
    let mut p = ready();
    relay_says(
        &mut p,
        200,
        &queue(&[(77, b"envelope"), (78, b"envelope2")]),
    );
    // Both are asked at once: the last two requests.
    let (import, _, second) = last_ask();
    assert_eq!(import, "msg_hold");
    let data = held_data(4, msg::NEW, "bosse", b"{\"kvitto\": 1}");
    p.event(Event::MsgDone {
        request: second - 1,
        answer: Ok(&data),
    });
    assert!(p.contacts.is_empty(), "no conversation and no request");
    assert_eq!(p.selected, None);
    p.event(Event::MsgDone {
        request: second,
        answer: Ok(&held(4, msg::NEW, "bosse", 1)),
    });
    assert_eq!(p.contacts.len(), 1);
    let handles: Vec<i32> = p.contacts[0].letters.iter().map(|l| l.handle).collect();
    assert_eq!(handles, [1]);
    // Both are acknowledged.
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    assert_eq!(
        last_post(),
        (
            String::from("ack"),
            relay::ack(&NONCE, &[6; 80], &[77, 78], false)
        )
    );
}

// ---- granskning 0119 ------------------------------------------------

/// The most challenges and bundles one address may ask Brev's relay for
/// in a minute (`PER_MINUTE` in crates/vy-serve/src/brev.rs).
const RELAY_PER_MINUTE: usize = 120;

/// What a page asks the relay in one of the relay's minutes.
#[derive(Debug, Default)]
struct Minute {
    /// Fetches: rounds.
    rounds: usize,
    /// Requests the relay counts per address: `nonce` (and `keys`, which
    /// a page that only waits for letters never asks).
    counted: usize,
    /// Requests of every kind.
    calls: usize,
}

/// The relay's empty answer to the fetch in `body`, as `crates/vy-serve`
/// gives it (granskning 0119, fynd 1): no envelopes, and the next
/// challenge after them when the fetch asked for it with `relay::NEXT`.
fn nothing_for(body: &[u8]) -> Vec<u8> {
    let mut answer = vec![1, 0, 0];
    if body.last().is_some_and(|asks| asks & relay::NEXT != 0) {
        answer.extend_from_slice(&NONCE);
    }
    answer
}

/// How many requests to the client the page has made, all told.
fn asked() -> usize {
    mock::with(|h| h.msg_requests.len())
}

/// Granskning 0119: what a page asks the relay in one of the relay's
/// minutes (60 s to 120 s on the clock: it counts by the clock's
/// minute), when every fetch is answered empty `after` ms after it began:
/// 20 000 when the relay let it wait, 100 when it did not. The relay
/// answers as `crates/vy-serve` does now (`nothing_for`). A challenge and
/// its proof take 50 ms, and a frame comes every 16 ms.
fn a_minute(after: i64) -> Minute {
    let mut p = ready();
    let mut t = 0;
    let mut m = Minute::default();
    loop {
        t += after;
        mock::with(|h| h.now_ms = t);
        let (verb, body) = last_post();
        assert_eq!(verb, "fetch");
        let (posts, asks) = (posted(), asked());
        relay_says(&mut p, 200, &nothing_for(&body));
        // The next round: at once, or at the first frame after the pause;
        // a request to the relay, or to the client for a proof.
        while posted() == posts && asked() == asks {
            assert!(t < 200_000, "the page goes on");
            t += 16;
            frame_at(&mut p, t);
        }
        if t >= 120_000 {
            return m;
        }
        let this_minute = usize::from(t >= 60_000);
        t += 50;
        mock::with(|h| h.now_ms = t);
        if posted() > posts {
            assert_eq!(last_post().0, "nonce");
            m.counted += this_minute;
            m.calls += this_minute;
            relay_says(&mut p, 200, &nonce_answer());
        }
        let (import, bytes, id) = last_ask();
        assert_eq!((import, bytes[0]), ("msg_device", OP_PROVE));
        p.event(Event::MsgDone {
            request: id,
            answer: Ok(&[3; 80]),
        });
        assert_eq!(last_post().0, "fetch");
        m.rounds += this_minute;
        m.calls += this_minute;
    }
}

/// Granskning 0119: two windows on one computer share an address at the
/// relay. One waits (three rounds a minute), the other is answered at
/// once and goes round every four seconds: together well under the 120
/// the relay lets one address ask for. Since fynd 1 was mended each
/// round's challenge comes in the answer to the one before, and the
/// relay counts none of them per address.
#[test]
fn review_0119_two_windows_on_one_address_ask_well_under_the_relays_limit() {
    let waits = a_minute(20_000);
    let at_once = a_minute(100);
    assert_eq!(waits.rounds, 3);
    assert!((14..=15).contains(&at_once.rounds), "{at_once:?}");
    assert!(waits.counted + at_once.counted <= RELAY_PER_MINUTE / 4);
}

/// Granskning 0119, fynd 1: the relay lets one fetch from an address
/// wait, and counts `nonce` per address. Ten pages behind one address
/// (an office, a school's wifi, a mobile operator's CGNAT): at best one
/// waits and nine are answered at once, and go round every four seconds.
/// When every round began with `nonce` the ten asked for 138 a minute,
/// past 120 (with the 4 s pause the limit was passed at nine): past it
/// `nonce` and `keys` answer 429 until the minute is over, every page
/// behind the address says "Ingen kontakt", and a contact added then is
/// "reläet känner inget sådant konto". Now the answer to each fetch
/// carries the next round's challenge, which the relay counts per device
/// (`crates/vy-serve/src/review_0119.rs`), and the ten ask for none. (Ten
/// is the reviewer's number.)
#[test]
fn review_0119_ten_pages_behind_one_address_stay_under_the_relays_limit() {
    let waits = a_minute(20_000);
    let at_once = a_minute(100);
    let ten = waits.counted + 9 * at_once.counted;
    assert!(
        ten <= RELAY_PER_MINUTE,
        "ten pages behind one address ask for {ten} challenges a minute; \
         the relay answers 429 past {RELAY_PER_MINUTE}"
    );
    assert_eq!((waits.counted, at_once.counted), (0, 0), "{at_once:?}");
}

/// Granskning 0119, fynd 2: a round was two requests, `nonce` and
/// `fetch`; now it is one, so a page the relay cannot let wait asks 15
/// times a minute, not 30.
#[test]
fn review_0119_a_round_is_one_request() {
    let at_once = a_minute(100);
    assert_eq!(at_once.calls, at_once.rounds, "{at_once:?}");
    assert!(at_once.calls <= 15, "{at_once:?}");
}

/// Granskning 0119, fynd 1, at a letter: the relay's answer to a fetch
/// with an envelope ends with a challenge, and the page acknowledges over
/// it, asking for the next one (`relay::NEXT` after the ids); the answer
/// to that is the next fetch's. No `nonce` between, and no proof over a
/// challenge twice.
#[test]
fn review_0119_a_letter_is_fetched_and_acknowledged_without_nonce() {
    let mut p = ready();
    let given = [0x11; relay::NONCE];
    let after = [0x22; relay::NONCE];
    relay_says(
        &mut p,
        200,
        &[&queue(&[(77, b"envelope")])[..], &given].concat(),
    );
    let (import, _, id) = last_ask();
    assert_eq!(import, "msg_hold");
    let posts = posted();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&held(4, msg::NEW, "bosse", 1)),
    });
    assert_eq!(posted(), posts, "no nonce");
    let (import, bytes, id) = last_ask();
    assert_eq!(
        (import, &bytes[..]),
        ("msg_device", &[&[OP_PROVE][..], &given].concat()[..])
    );
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    assert_eq!(
        last_post(),
        (
            String::from("ack"),
            relay::ack(&given, &[6; 80], &[77], true)
        )
    );
    relay_says(&mut p, 200, &[&[1][..], &after].concat());
    assert_eq!(posted(), posts + 1, "no nonce");
    let (_, bytes, id) = last_ask();
    assert_eq!(bytes, [&[OP_PROVE][..], &after].concat());
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[7; 80]),
    });
    assert_eq!(
        last_post(),
        (
            String::from("fetch"),
            relay::fetch(&after, &[7; 80], 77, relay::WAIT | relay::NEXT)
        )
    );
    // An answer without one, as a relay of before gives: a `nonce` first.
    relay_says(&mut p, 200, &[1, 0, 0]);
    frame_at(&mut p, 10_000);
    assert_eq!(last_post().0, "nonce");
}

/// Granskning 0119: a challenge from an answer that waited longer than
/// `NEXT_MS` (a page in a hidden tab gets no frames, SPEC-6.2.1, and the
/// relay holds a challenge two minutes) is not used: the page asks
/// `nonce` for a fresh one, and does not show "Ingen kontakt" for a 403.
#[test]
fn review_0119_a_stale_challenge_from_an_answer_is_not_used() {
    let mut p = ready();
    mock::with(|h| h.now_ms = 1_000);
    relay_says(
        &mut p,
        200,
        &[&[1, 0, 0][..], &[0x33; relay::NONCE]].concat(),
    );
    let posts = posted();
    frame_at(&mut p, 1_000 + NEXT_MS);
    assert_eq!(posted(), posts + 1);
    assert_eq!(last_post().0, "nonce");
    // One that is fresh is used.
    let mut p = ready();
    mock::with(|h| h.now_ms = 1_000);
    relay_says(
        &mut p,
        200,
        &[&[1, 0, 0][..], &[0x33; relay::NONCE]].concat(),
    );
    let posts = posted();
    frame_at(&mut p, 1_000 + NEXT_MS - 1);
    assert_eq!(posted(), posts, "a proof, no nonce");
    let (_, bytes, _) = last_ask();
    assert_eq!(bytes, [&[OP_PROVE][..], &[0x33; relay::NONCE]].concat());
}

/// Granskning 0139, fynd 2: the relay keeps its challenges in memory. A
/// page that holds one from an answer when the relay starts again gets
/// 403 over it: the page asks `nonce` at once, once, and never shows
/// "Ingen kontakt" for it; a 403 over that challenge is an error, as
/// before. The same for an acknowledgement, whose ids go in the new one.
#[test]
fn review_0139_a_relay_that_started_again_costs_no_contact() {
    let mut p = ready();
    let given = [0x44; relay::NONCE];
    mock::with(|h| h.now_ms = 100);
    relay_says(&mut p, 200, &[&[1, 0, 0][..], &given].concat());
    frame_at(&mut p, 3_000);
    let (import, bytes, id) = last_ask();
    assert_eq!(import, "msg_device");
    assert_eq!(bytes, [&[OP_PROVE][..], &given].concat());
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[3; 80]),
    });
    assert_eq!(last_post().0, "fetch");
    let posts = posted();
    relay_says(&mut p, 403, b"refused\n");
    assert_eq!(p.phase, Phase::Ready, "no Ingen kontakt");
    assert_eq!(
        (posted(), last_post().0),
        (posts + 1, String::from("nonce"))
    );
    assert_eq!(round(&mut p), 0, "from where it was");
    relay_says(&mut p, 403, b"refused\n");
    assert!(matches!(p.phase, Phase::Offline(_)), "{:?}", p.phase);

    // An acknowledgement over a challenge from an answer.
    let mut p = ready();
    relay_says(
        &mut p,
        200,
        &[&queue(&[(77, b"envelope")])[..], &given].concat(),
    );
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&held(4, msg::NEW, "bosse", 1)),
    });
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    assert_eq!(
        last_post(),
        (
            String::from("ack"),
            relay::ack(&given, &[6; 80], &[77], true)
        )
    );
    relay_says(&mut p, 403, b"refused\n");
    assert_eq!(p.phase, Phase::Ready, "no Ingen kontakt");
    assert_eq!(last_post().0, "nonce");
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    assert_eq!(
        last_post(),
        (
            String::from("ack"),
            relay::ack(&NONCE, &[6; 80], &[77], false)
        ),
        "the same envelope, over the new challenge"
    );
}

/// Granskning 0119: 66232ac shortens the pause after an empty answer
/// that came at once, not the one after an error. After 503 and 429 in
/// turn the page still tries again after 2, 4, 8, 16, 32 and then 60
/// seconds, and no sooner.
#[test]
fn review_0119_the_pause_after_an_error_still_doubles_to_a_minute() {
    let mut p = ready();
    let mut t = 1_000;
    mock::with(|h| h.now_ms = t);
    relay_says(&mut p, 503, b"busy\n");
    let pauses = [2_000, 4_000, 8_000, 16_000, 32_000, 60_000, 60_000];
    for (i, pause) in pauses.into_iter().enumerate() {
        assert!(matches!(p.phase, Phase::Offline(_)), "offline before {i}");
        let asked = posted();
        frame_at(&mut p, t + pause - 1);
        assert_eq!(posted(), asked, "no new try before {pause} ms");
        t += pause;
        frame_at(&mut p, t);
        assert_eq!(posted(), asked + 1, "a new try after {pause} ms");
        assert_eq!(last_post().0, "nonce");
        let (status, body) = if i % 2 == 0 {
            (429, &b"too many requests\n"[..])
        } else {
            (503, &b"busy\n"[..])
        };
        relay_says(&mut p, status, body);
    }
}

/// A relay with no room for one more user's device says so (503, its own
/// words), and the page says plainly that Brev is full right now, not
/// "no contact", and tries again after a pause by itself (granskning
/// 0138, fynd 2). Another 503 is still a no contact.
#[test]
fn a_full_relay_is_said_as_such() {
    let mut p = page(true);
    relay_says(&mut p, 200, &nonce_answer());
    assert_eq!(p.phase, Phase::Connecting);
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[7u8; 16][..]),
    });
    let asked = posted();
    relay_says(&mut p, 503, b"the relay is full\n");
    assert_eq!(p.phase, Phase::Offline(RELAY_FULL));
    mock::with(|h| h.new_frame());
    mock::run_frame(&mut p, 16).unwrap();
    let said = mock::with(|h| {
        h.sem.iter().any(|n| n.text == "Brev är fullt just nu")
            && h.sem.iter().any(|n| n.text.contains("inte plats för fler"))
            && !h.sem.iter().any(|n| n.text == "Ingen kontakt")
    });
    assert!(said);
    frame_at(&mut p, 600_000);
    assert!(posted() > asked, "a new try of its own after a pause");

    let mut p = page(true);
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[7u8; 16][..]),
    });
    relay_says(&mut p, 503, b"the keys could not be kept\n");
    assert!(matches!(p.phase, Phase::Offline(why) if why != RELAY_FULL));
}

/// A Vy-ID that is not an account of the site's ID service (made at the
/// local test server, or before the service kept its accounts): the relay
/// says so (403), and the page says what to do instead of a vague "no
/// contact", tries nothing by itself, and tries again at a press.
#[test]
fn a_vy_id_from_another_service_is_named_as_such() {
    let mut p = page(true);
    relay_says(&mut p, 200, &nonce_answer());
    assert_eq!(p.phase, Phase::Connecting);
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[7u8; 16][..]),
    });
    let asked = posted();
    relay_says(&mut p, 403, b"not an account of this ID service\n");
    assert_eq!(p.phase, Phase::NotHere(NotHere::Elsewhere));
    frame_at(&mut p, 600_000);
    assert_eq!(posted(), asked, "no try of its own");
    mock::with(|h| h.new_frame());
    mock::run_frame(&mut p, 16).unwrap();
    let said = mock::with(|h| {
        h.sem
            .iter()
            .any(|n| n.text == "Ditt Vy-ID fungerar inte här")
            && h.sem
                .iter()
                .any(|n| n.id == ID_CONNECT && n.text == "Försök igen")
    });
    assert!(said);
    assert!(press(&mut p, |l| l.connect));
    assert_eq!(p.phase, Phase::Start);
    assert!(posted() > asked, "a new challenge at the press");

    // A certificate that ran out is named too; any other no is still a
    // no contact, tried again after a pause.
    let mut p = page(true);
    relay_says(&mut p, 200, &nonce_answer());
    assert_eq!(p.phase, Phase::Connecting);
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[7u8; 16][..]),
    });
    relay_says(&mut p, 403, b"the account's certificate has run out\n");
    assert_eq!(p.phase, Phase::NotHere(NotHere::RunOut));
    // Logging out takes `messaging` back: the page keeps saying what to do.
    p.event(Event::Capability {
        cap: Capability::Messaging,
        granted: false,
    });
    assert_eq!(p.phase, Phase::NotHere(NotHere::RunOut));

    // A plain no (a challenge gone stale) is tried once more at once; the
    // second is a no contact, tried again after a pause.
    let mut p = page(true);
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[7u8; 16][..]),
    });
    let asked = posted();
    relay_says(&mut p, 403, b"refused\n");
    assert!(posted() > asked, "a new challenge");
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[7u8; 16][..]),
    });
    relay_says(&mut p, 403, b"refused\n");
    assert!(matches!(p.phase, Phase::Offline(_)));
}
