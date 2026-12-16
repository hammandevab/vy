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

/// An answer of `msg_open`, as the client gives it (SPEC-J.2.4): a letter
/// of the art text.
fn opened(session: u8, status: u8, name: &str, text: &str) -> Vec<u8> {
    opened_as(msg::ART_TEXT, session, status, name, text)
}

/// An answer of `msg_open` for a letter of `art` (beslut 23).
fn opened_as(art: u8, session: u8, status: u8, name: &str, text: &str) -> Vec<u8> {
    let mut b = vec![session; 16];
    b.push(status);
    b.push(15);
    b.extend_from_slice(b"id.exempel.test");
    b.extend_from_slice(&[9; 16]);
    b.push(name.len() as u8);
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&[8; 16]);
    b.push(art);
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
    expected.push(msg::ART_TEXT);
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
/// had no room to wait) is followed by a pause, five seconds and then
/// twice as long each time; an empty answer after the relay's whole wait
/// by the next round at once.
#[test]
fn an_empty_answer_at_once_is_followed_by_a_pause() {
    let mut p = ready();
    mock::with(|h| h.now_ms = 1_000);
    relay_says(&mut p, 200, &[1, 0, 0]);
    let asked = posted();
    for t in [2_000, 4_000, 5_999] {
        frame_at(&mut p, t);
        assert_eq!(posted(), asked, "at {t}");
    }
    frame_at(&mut p, 6_000);
    assert_eq!(round(&mut p), 0);
    mock::with(|h| h.now_ms = 7_000);
    relay_says(&mut p, 200, &[1, 0, 0]);
    frame_at(&mut p, 16_999);
    assert_eq!(posted(), asked + 2, "ten seconds the second time");
    frame_at(&mut p, 17_000);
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
            .filter(|(name, _)| *name == "msg_open")
            .count()
    });
    assert_eq!(opens, MAX_ASKS);
    assert_eq!(p.cursor, 16);
    let first = mock::with(|h| h.msg_requests.len() as i32) - 15;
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
        (String::from("ack"), relay::ack(&NONCE, &[6; 80], &ids))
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
        answer: Ok(&opened(4, msg::NEW, "bosse", "andra")),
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
    assert_eq!((import, bytes.as_slice()), ("msg_open", &b"aaaa"[..]));
}

/// Fynd 1: a letter from a device of a contact that is not the one the
/// client knew (`CHANGED`) marks the contact "ny enhet, bekräfta" until
/// the user has written to it, which the client asks about first; a no
/// leaves the mark.
#[test]
fn a_new_device_is_marked_until_the_user_has_written() {
    let mut p = ready();
    relay_says(&mut p, 200, &queue(&[(5, b"aaaa")]));
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&opened(4, msg::CHANGED, "bosse", "det ar jag")),
    });
    assert_eq!(p.contacts[0].note, Note::Changed);
    assert_eq!(p.contacts[0].second_line(), "ny enhet, bekräfta");
    mock::with(|h| h.new_frame());
    mock::run_frame(&mut p, 16).unwrap();
    let shown = mock::with(|h| h.sem.iter().any(|n| n.text.contains("ny enhet")));
    assert!(shown);
    p.event(Event::Focus {
        node: NodeId(ID_COMPOSER),
        gained: true,
        keyboard: true,
    });
    for answer in [Err(VyError::Denied), Ok(&[4u8; 40][..])] {
        p.event(Event::TextInput { text: "vem?" });
        p.event(Event::KeyDown {
            code: key::ENTER,
            modifiers: Modifiers(0),
            repeat: false,
        });
        let (import, _, id) = last_ask();
        assert_eq!(import, "msg_seal");
        let still = answer.is_err();
        p.event(Event::MsgDone {
            request: id,
            answer,
        });
        assert_eq!(p.contacts[0].note == Note::Changed, still);
    }
}

/// Fynd 1: the relay says 410 to a letter for a device that has been
/// replaced. The letter is not sent, its text is back in the composer,
/// the account's new bundle is fetched, and the contact is marked as a
/// new device: the next letter goes to the bundle, which the client asks
/// about.
#[test]
fn a_letter_to_a_replaced_device_fetches_the_new_bundle() {
    let mut p = ready();
    relay_says(&mut p, 200, &queue(&[(5, b"aaaa")]));
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&opened(4, msg::KNOWN, "bosse", "hej")),
    });
    p.event(Event::Focus {
        node: NodeId(ID_COMPOSER),
        gained: true,
        keyboard: true,
    });
    p.event(Event::TextInput { text: "svar" });
    p.event(Event::KeyDown {
        code: key::ENTER,
        modifiers: Modifiers(0),
        repeat: false,
    });
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[4u8; 40]),
    });
    assert_eq!(last_post().0, "send");
    relay_says(&mut p, 410, b"replaced by a new device\n");
    assert!(matches!(
        p.contacts[0].letters[1].state,
        State::Failed("mottagaren har en ny enhet: skicka igen")
    ));
    assert_eq!(p.input, "svar");
    assert_eq!(last_post(), (String::from("keys"), b"\x01bosse".to_vec()));
    relay_says(&mut p, 200, b"\x01the new bundle");
    let c = &p.contacts[0];
    assert_eq!((c.session, c.note), (None, Note::Changed));
    p.event(Event::KeyDown {
        code: key::ENTER,
        modifiers: Modifiers(0),
        repeat: false,
    });
    let (import, bytes, _) = last_ask();
    assert_eq!((import, bytes[0]), ("msg_seal", TO_BUNDLE));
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
    let first = mock::with(|h| h.msg_requests.len() as i32) - 1;
    for (request, name) in [(first, "bosse"), (first + 1, "cyrus")] {
        // Two accounts: the account's number after the service's host.
        let mut letter = opened(request as u8, msg::NEW, name, "hej");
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
    // A button's ring, and Enter on it.
    p.event(Event::Focus {
        node: NodeId(ID_SEND),
        gained: true,
        keyboard: true,
    });
    mock::run_frame(&mut p, 16).unwrap();
    assert!(ring(p.layout().send.inset(-4.0)));
    p.input = String::from("hej cyrus");
    p.event(Event::KeyDown {
        code: key::ENTER,
        modifiers: Modifiers(0),
        repeat: false,
    });
    let (import, bytes, _) = last_ask();
    assert_eq!((import, bytes[0]), ("msg_seal", TO_SESSION));
}

/// Beslut 23, the half of `page_data_never_draws_as_a_letter_and_text_
/// never_reaches_the_page` that steg 1 can have: another page's data,
/// which the client says is of the art data, is never drawn as a letter,
/// nor made a conversation or a request; it is acknowledged like any
/// envelope. A letter of the art text from the same sender right after
/// is one. (That text never reaches the page is steg 2, bilaga K.)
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
    assert_eq!(import, "msg_open");
    let data = opened_as(msg::ART_DATA, 4, msg::NEW, "bosse", "{\"kvitto\": 1}");
    p.event(Event::MsgDone {
        request: second - 1,
        answer: Ok(&data),
    });
    assert!(p.contacts.is_empty(), "no conversation and no request");
    assert_eq!(p.selected, None);
    let letter = opened(4, msg::NEW, "bosse", "Hej Ada!");
    p.event(Event::MsgDone {
        request: second,
        answer: Ok(&letter),
    });
    assert_eq!(p.contacts.len(), 1);
    let texts: Vec<&str> = p.contacts[0]
        .letters
        .iter()
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(texts, ["Hej Ada!"]);
    // Both are acknowledged.
    relay_says(&mut p, 200, &nonce_answer());
    let (_, _, id) = last_ask();
    p.event(Event::MsgDone {
        request: id,
        answer: Ok(&[6; 80]),
    });
    assert_eq!(
        last_post(),
        (String::from("ack"), relay::ack(&NONCE, &[6; 80], &[77, 78]))
    );
}
