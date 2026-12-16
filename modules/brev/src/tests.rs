//! The page against the SDK's mock host: what it asks the relay and the
//! client, in what order, and what it does with the answers.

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
        7,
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

/// An answer of `msg_open`, as the client gives it (SPEC-J.2.4).
fn opened(session: u8, status: u8, name: &str, text: &str) -> Vec<u8> {
    let mut b = vec![session; 16];
    b.push(status);
    b.push(15);
    b.extend_from_slice(b"id.exempel.test");
    b.extend_from_slice(&[9; 16]);
    b.push(name.len() as u8);
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&[8; 16]);
    b.extend_from_slice(&(text.len() as u32).to_le_bytes());
    b.extend_from_slice(text.as_bytes());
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
    assert_eq!(body, relay::fetch(&NONCE, &[3; 80], 0, true));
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
    assert!(draft.contains("\"abi\": \"1.7\""));
    assert!(draft.contains("https://brev.exempel.test"));
    assert!(RELAY.starts_with("https://brev.exempel.test/"));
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

/// A letter from bosse: opened by the client, a new conversation, and
/// acknowledged with a proof of its own; the next fetch goes on from its
/// id. The answer goes in the session the letter came in, and the
/// envelope to the relay as the client gave it.
#[test]
fn a_letter_comes_and_an_answer_goes() {
    let mut p = ready();
    let mut queue = vec![1, 1, 0];
    queue.extend_from_slice(&77u64.to_le_bytes());
    queue.extend_from_slice(&8u16.to_le_bytes());
    queue.extend_from_slice(b"envelope");
    relay_says(&mut p, 200, &queue);
    let (import, bytes, id) = last_ask();
    assert_eq!((import, bytes.as_slice()), ("msg_open", &b"envelope"[..]));
    let letter = opened(4, msg::NEW, "bosse", "Hej Ada!");
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&letter),
    });
    assert_eq!(p.contacts.len(), 1);
    let c = &p.contacts[0];
    assert_eq!(
        (c.name.as_str(), c.note, c.session),
        ("bosse", Note::New, Some([4; 16]))
    );
    assert_eq!(c.letters[0].text, "Hej Ada!");
    assert_eq!(p.selected, Some(0));
    // Acknowledged: a challenge, a proof, the id.
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    assert_eq!(
        last_post(),
        (String::from("ack"), relay::ack(&NONCE, &[6; 80], &[77]))
    );
    relay_says(&mut p, 200, &[1]);
    assert_eq!(last_post().0, "nonce", "and the next fetch");

    // The answer.
    p.event(Event::Focus {
        node: NodeId(ID_COMPOSER),
        gained: true,
        keyboard: false,
    });
    p.event(Event::TextInput { text: "Hej Bosse!" });
    p.event(Event::KeyDown {
        code: key::ENTER,
        modifiers: Modifiers(0),
        repeat: false,
    });
    let (import, bytes, id) = last_ask();
    assert_eq!(import, "msg_seal");
    let mut expected = vec![TO_SESSION];
    expected.extend_from_slice(&[4; 16]);
    expected.extend_from_slice(&10u32.to_le_bytes());
    expected.extend_from_slice(b"Hej Bosse!");
    assert_eq!(bytes, expected);
    assert_eq!(p.contacts[0].letters[1].state, State::Sending);
    let mut sealed = vec![4u8; 16];
    sealed.extend_from_slice(&[8; 16]);
    sealed.extend_from_slice(b"sealed envelope");
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&sealed),
    });
    assert_eq!(
        last_post(),
        (
            String::from("send"),
            [&[1][..], b"sealed envelope"].concat()
        )
    );
    relay_says(&mut p, 200, &[1, 0, 0, 0, 0, 0, 0, 0, 9]);
    assert_eq!(p.contacts[0].letters[1].state, State::Sent);
    assert!(p.input.is_empty());
}

/// A contact by name: the relay's bundle for the first letter, sealed to
/// it; an account the relay does not know is said to be one. A no from
/// the client to the first letter leaves it unsent.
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

    p.event(Event::TextInput { text: "bosse" });
    p.event(Event::KeyDown {
        code: key::ENTER,
        modifiers: Modifiers(0),
        repeat: false,
    });
    relay_says(&mut p, 200, b"\x01the bundle");
    assert_eq!(p.selected, Some(1));
    assert_eq!(p.contacts[1].bundle.as_deref(), Some(&b"the bundle"[..]));
    p.event(Event::Focus {
        node: NodeId(ID_COMPOSER),
        gained: true,
        keyboard: true,
    });
    p.event(Event::TextInput { text: "Hej" });
    assert!(press(&mut p, |l| l.send));
    let (import, bytes, id) = last_ask();
    assert_eq!(import, "msg_seal");
    assert_eq!(bytes[..3], [TO_BUNDLE, 10, 0]);
    assert_eq!(&bytes[3..13], b"the bundle");
    p.event(Event::MsgDone {
        request: id,
        answer: Err(VyError::Denied),
    });
    assert_eq!(
        p.contacts[1].letters[0].state,
        State::Failed("inte skickat")
    );
    assert_eq!(p.contacts[1].session, None);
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
    let first = mock::with(|h| h.msg_requests.len() as i32) - 1;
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

/// The composer takes at most `MAX_INPUT` bytes: a first letter with who
/// it is from must fit in a body the relay reads (beslut 18).
#[test]
fn the_composer_has_a_limit() {
    let mut p = ready();
    p.contacts.push(Contact::new("bosse"));
    p.selected = Some(0);
    p.event(Event::Focus {
        node: NodeId(ID_COMPOSER),
        gained: true,
        keyboard: true,
    });
    let long = "x".repeat(MAX_INPUT);
    assert!(p.event(Event::TextInput { text: &long }));
    assert!(!p.event(Event::TextInput { text: "y" }));
    assert_eq!(p.input.len(), MAX_INPUT);
}
