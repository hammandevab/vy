//! The page against the SDK's mock: what it asks the site and the client,
//! in what order, and what it shows of the answers.

use super::*;
use vy_sdk::event::Modifiers;
use vy_sdk::mock;

const TICKET_BYTES: [u8; TICKET] = [9; TICKET];
const NONCE_BYTES: [u8; NONCE] = [7; NONCE];

fn page() -> Page {
    mock::reset();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.identity = true;
    });
    let mut p = Page::init(
        Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        },
        4,
    )
    .unwrap();
    let (_, url, _) = last_fetch();
    assert_eq!(url, "http://localhost:8080/_vy/sidor/on");
    answer(&mut p, 200, [&[1u8, 13][..], b"sidor.vy.test"].concat());
    assert_eq!(p.step, Step::Idle);
    p
}

/// The state as `sidor.rs` writes it.
fn state(key: bool, tokens: &[[u8; 8]], pages: &[&str], flags: u8) -> Vec<u8> {
    state_with(key, tokens, pages, flags, &[])
}

/// The same, with assistants: their ids and the hosts their tokens go to.
fn state_with(
    key: bool,
    tokens: &[[u8; 8]],
    pages: &[&str],
    flags: u8,
    assistants: &[([u8; 8], &str)],
) -> Vec<u8> {
    let mut out = Vec::new();
    for s in ["ada", "sidor.vy.test"] {
        out.push(s.len() as u8);
        out.extend_from_slice(s.as_bytes());
    }
    out.push(flags);
    if key {
        out.push(1);
        out.extend_from_slice(&[0xAB; 32]);
    } else {
        out.push(0);
    }
    out.push(tokens.len() as u8);
    for id in tokens {
        out.extend_from_slice(id);
        out.extend_from_slice(&1_797_724_800u64.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
    }
    out.push(pages.len() as u8);
    for p in pages {
        out.push(p.len() as u8);
        out.extend_from_slice(p.as_bytes());
        out.extend_from_slice(&2048u32.to_le_bytes());
        out.extend_from_slice(&1_797_724_800u64.to_le_bytes());
    }
    out.push(assistants.len() as u8);
    for (id, client) in assistants {
        out.extend_from_slice(id);
        out.extend_from_slice(&1_797_724_800u64.to_le_bytes());
        out.extend_from_slice(&0u64.to_le_bytes());
        out.push(client.len() as u8);
        out.extend_from_slice(client.as_bytes());
    }
    out
}

/// The request the page opened last: its id, URL and body.
fn last_fetch() -> (i32, String, Vec<u8>) {
    mock::with(|h| {
        let f = h.fetches.last().expect("a request").clone();
        (f.id, f.url, f.body)
    })
}

/// Give the last request `body` with `status`.
fn answer(p: &mut Page, status: i32, body: Vec<u8>) {
    let (id, ..) = last_fetch();
    mock::with(|h| assert!(h.answer_fetch(id, body.clone())));
    p.event(Event::FetchDone {
        request: id,
        status,
        bytes: body.len() as i32,
    });
}

/// Press the button with node id `id`.
fn press(p: &mut Page, id: i32) -> bool {
    let items = p.layout().unwrap();
    let rect = items
        .iter()
        .find_map(|i| match i {
            Item::Button { rect, button, .. } if button.id().0 == id => Some(*rect),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no button {id}"));
    p.event(Event::PointerDown {
        x: rect.x + 4.0,
        y: rect.y + rect.h / 2.0,
        button: 1,
        modifiers: Modifiers(0),
    })
}

fn texts(p: &mut Page) -> Vec<String> {
    p.layout()
        .unwrap()
        .into_iter()
        .filter_map(|i| match i {
            Item::Text { text, .. } => Some(text),
            Item::Button { .. } => None,
        })
        .collect()
}

/// A page with a session open on `state`.
fn opened(state_bytes: Vec<u8>) -> Page {
    let mut p = page();
    press(&mut p, ID_MAIN);
    answer(&mut p, 200, [&[1u8][..], &NONCE_BYTES, &[0; 12]].concat());
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"VYA1 an assertion"),
    });
    answer(
        &mut p,
        200,
        [&[1u8][..], &TICKET_BYTES, &state_bytes].concat(),
    );
    assert!(
        matches!(p.step, Step::Open { busy: None, .. }),
        "{:?}",
        p.step
    );
    p
}

/// A press asks the site for a nonce, the client to sign it, and the
/// site to open a session with the assertion, at the page's own origin
/// alone; the session shows the account's address and what it has.
#[test]
fn a_press_asks_the_site_then_the_client_then_the_site() {
    let mut p = page();
    assert!(press(&mut p, ID_MAIN));
    let (_, url, body) = last_fetch();
    assert_eq!(url, "http://localhost:8080/_vy/id/nonce");
    assert_eq!(body, [1]);
    answer(&mut p, 200, [&[1u8][..], &NONCE_BYTES, &[0; 12]].concat());
    assert_eq!(p.step, Step::Signing(1, NONCE_BYTES));
    mock::with(|h| assert_eq!(h.id_challenges, [NONCE_BYTES.to_vec()]));
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"intyget"),
    });
    let (_, url, body) = last_fetch();
    assert_eq!(url, "http://localhost:8080/_vy/sidor/open");
    assert_eq!(body, [&[1u8][..], &NONCE_BYTES, b"intyget"].concat());
    answer(
        &mut p,
        200,
        [
            &[1u8][..],
            &TICKET_BYTES,
            &state(true, &[[1; 8]], &["spel"], 0),
        ]
        .concat(),
    );
    let shown = texts(&mut p);
    assert!(
        shown.contains(&String::from("vy://ada.sidor.vy.test/")),
        "{shown:?}"
    );
    assert!(
        shown.iter().any(|t| t.contains("abababababababab")),
        "the signing key's id: {shown:?}"
    );
    assert!(shown.contains(&String::from(
        "0101010101010101 · gjord 2026-12-20 · aldrig använd"
    )));
    assert!(shown.contains(&String::from("spel · 2 kB · 2026-12-20")));
    // Every node of a frame has an id of its own (SPEC-5.2.13).
    let ids: Vec<i32> = p
        .layout()
        .unwrap()
        .iter()
        .filter_map(|i| match i {
            Item::Button { button, .. } => Some(button.id().0),
            _ => None,
        })
        .collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
}

/// When the client must ask the user and no press is fresh, the nonce
/// waits for one; a no from the client ends with words and no session.
#[test]
fn the_nonce_waits_for_a_press_and_a_no_is_said() {
    let mut p = page();
    mock::with(|h| h.id_refusal = VyError::Gesture.code());
    press(&mut p, ID_MAIN);
    answer(&mut p, 200, [&[1u8][..], &NONCE_BYTES, &[0; 12]].concat());
    assert_eq!(p.step, Step::Ready(NONCE_BYTES));
    mock::with(|h| h.id_refusal = 0);
    press(&mut p, ID_MAIN);
    assert_eq!(p.step, Step::Signing(1, NONCE_BYTES));
    p.event(Event::IdSigned {
        request: 1,
        assertion: Err(VyError::Denied),
    });
    assert_eq!(p.step, Step::Idle);
    assert!(p.note.contains("svarade nej"), "{}", p.note);
    // A site with no users' pages.
    let mut p = opened_failing(404);
    assert_eq!(p.step, Step::Idle);
    assert!(texts(&mut p).iter().any(|t| t.contains("tar inte emot")));
}

fn opened_failing(status: i32) -> Page {
    let mut p = page();
    press(&mut p, ID_MAIN);
    answer(&mut p, 200, [&[1u8][..], &NONCE_BYTES, &[0; 12]].concat());
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"x"),
    });
    answer(&mut p, status, b"not found\n".to_vec());
    p
}

/// A new key is shown once, as its text form, and Ctrl+C copies it
/// under the copy gesture (SPEC-8.2.4) without the capability.
#[test]
fn a_new_key_is_shown_and_ctrl_c_copies_it() {
    let mut p = opened(state(false, &[], &[], 0));
    press(&mut p, ID_CREATE);
    let (_, url, body) = last_fetch();
    assert_eq!(url, "http://localhost:8080/_vy/sidor/create");
    assert_eq!(body, [&[1u8][..], &TICKET_BYTES].concat());
    answer(
        &mut p,
        200,
        [
            &[1u8][..],
            &[0x5A; TOKEN],
            &state(false, &[[0x5A; 8]], &[], 0),
        ]
        .concat(),
    );
    let key = format!("vypk_{}", "5a".repeat(32));
    assert_eq!(p.fresh.as_deref(), Some(key.as_str()));
    assert!(texts(&mut p).contains(&key));
    mock::with(|h| h.caps.clipboard = false);
    let copied = mock::as_copy_gesture(|| {
        p.event(Event::KeyDown {
            code: key::C,
            modifiers: Modifiers(2), // Ctrl (SPEC bilaga A, modifierarbitar)
            repeat: false,
        })
    });
    assert!(copied);
    mock::with(|h| assert_eq!(h.clipboard, key));
    // Too many keys: said.
    press(&mut p, ID_CREATE);
    answer(&mut p, 409, b"too many\n".to_vec());
    assert!(p.note.contains("så många nycklar"), "{}", p.note);
}

/// "Ta bort" on a row sends that row's key id or page name; "Börja om"
/// takes two presses and forgets the key shown.
#[test]
fn rows_are_removed_and_starting_over_takes_two_presses() {
    let mut p = opened(state(true, &[[1; 8], [2; 8]], &["a", "spel"], 0));
    press(&mut p, ID_TOKEN - 1);
    let (_, url, body) = last_fetch();
    assert_eq!(url, "http://localhost:8080/_vy/sidor/revoke");
    assert_eq!(body, [&[1u8][..], &TICKET_BYTES, &[2; 8]].concat());
    answer(
        &mut p,
        200,
        [&[1u8][..], &state(true, &[[1; 8]], &["a", "spel"], 0)].concat(),
    );
    assert_eq!(p.state.as_ref().unwrap().tokens.len(), 1);

    press(&mut p, ID_PAGE - 1);
    let (_, url, body) = last_fetch();
    assert_eq!(url, "http://localhost:8080/_vy/sidor/remove");
    assert_eq!(body, [&[1u8][..], &TICKET_BYTES, b"spel"].concat());
    answer(
        &mut p,
        200,
        [&[1u8][..], &state(true, &[[1; 8]], &["a"], 0)].concat(),
    );

    let asked = mock::with(|h| h.fetches.len());
    press(&mut p, ID_RESTART);
    assert!(p.confirm);
    assert_eq!(mock::with(|h| h.fetches.len()), asked, "nothing yet");
    press(&mut p, ID_RESTART);
    let (_, url, _) = last_fetch();
    assert_eq!(url, "http://localhost:8080/_vy/sidor/restart");
    answer(
        &mut p,
        200,
        [&[1u8][..], &state(false, &[[1; 8]], &[], 0)].concat(),
    );
    assert!(texts(&mut p).iter().any(|t| t.contains("Ingen än")));
}

/// A session that ran out goes back to the start, with words; a blocked
/// account and a reserved name have no button to make a key.
#[test]
fn an_old_session_and_an_account_that_may_not_publish() {
    let mut p = opened(state(false, &[], &[], 0));
    press(&mut p, ID_CREATE);
    answer(&mut p, 403, b"no such session\n".to_vec());
    assert_eq!(p.step, Step::Idle);
    assert!(p.note.contains("gick ut"));
    for flags in [1, 2] {
        let mut p = opened(state(false, &[], &[], flags));
        let has_create = p
            .layout()
            .unwrap()
            .iter()
            .any(|i| matches!(i, Item::Button { button, .. } if button.id().0 == ID_CREATE));
        assert!(!has_create, "{flags}");
    }
}

#[test]
fn the_state_is_read_whole_or_not_at_all() {
    let s = state(true, &[[3; 8]], &["spel"], 3);
    let read = read_state(&s).unwrap();
    assert!(read.blocked && read.reserved);
    assert_eq!(read.pages[0].name, "spel");
    assert_eq!(read_state(&s[..s.len() - 1]), None);
    assert_eq!(read_state(&[s.as_slice(), &[0]].concat()), None);
}

#[test]
fn dates_and_the_origin_block() {
    assert_eq!(date(0), "1970-01-01");
    assert_eq!(date(951_782_400), "2000-02-29");
    assert_eq!(date(1_797_724_800), "2026-12-20");
    assert_eq!(origin(), DEFAULT_ORIGIN);
    let mut block = *b"VY-SITE-ORIGIN https://www.vyber.se";
    assert_eq!(parse_origin(&block), "https://www.vyber.se");
    block[15] = b'f';
    assert_eq!(parse_origin(&block), DEFAULT_ORIGIN);
}

/// Granskning 0147, fynd 7: while the site takes no users' pages, the page
/// says so and has nothing to press.
#[test]
fn a_site_without_users_pages_says_so_first() {
    mock::reset();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.identity = true;
    });
    let mut p = Page::init(
        Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        },
        4,
    )
    .unwrap();
    answer(&mut p, 404, b"not found\n".to_vec());
    assert_eq!(p.step, Step::Off);
    assert!(texts(&mut p).contains(&String::from("Inte påslaget än")));
    let buttons = p
        .layout()
        .unwrap()
        .iter()
        .filter(|i| matches!(i, Item::Button { .. }))
        .count();
    assert_eq!(buttons, 0);
    mock::with(|h| assert!(h.id_challenges.is_empty()));
}

/// Granskning 0147, fynd 3: "Börja om" says what it does to the keys and
/// to those who have visited the pages.
#[test]
fn starting_over_says_what_it_costs() {
    let mut p = opened(state(true, &[[1; 8]], &["spel"], 0));
    let shown = texts(&mut p).join(" ");
    assert!(
        shown.contains("tar tillbaka alla publiceringsnycklar"),
        "{shown}"
    );
    assert!(shown.contains("utan rättigheter, för alltid"), "{shown}");
    assert!(shown.contains("en kopia"), "{shown}");
}

/// docs/bygg/README.md, steg 3: the account's assistants are listed with
/// who gets their tokens, and one is removed by its id; none, and the
/// page is as it was. A key the site keeps for the account is said to be
/// so.
#[test]
fn the_assistants_are_listed_and_removed() {
    let mut p = opened(state(true, &[], &[], 0));
    let shown = texts(&mut p);
    assert!(!shown.iter().any(|t| t == "Assistenter"));
    assert!(shown.iter().any(|t| t.contains("publish.key")));
    let mut p = opened(state_with(
        true,
        &[],
        &["spel"],
        4,
        &[([5; 8], "claude.ai"), ([6; 8], "localhost")],
    ));
    let shown = texts(&mut p);
    assert!(shown.iter().any(|t| t == "Assistenter"));
    assert!(shown
        .iter()
        .any(|t| t == "claude.ai · kopplad 2026-12-20 · aldrig använd"));
    assert!(shown.iter().any(|t| t.contains("som sajten håller åt dig")));
    assert!(!shown.iter().any(|t| t.contains("Spara den, publish.key")));
    press(&mut p, ID_ASSISTANT - 1);
    let (_, url, body) = last_fetch();
    assert_eq!(url, "http://localhost:8080/_vy/sidor/disconnect");
    assert_eq!(&body[1 + 32..], &[6; 8]);
    answer(
        &mut p,
        200,
        [
            &[1u8][..],
            &state_with(true, &[], &["spel"], 4, &[([5; 8], "claude.ai")]),
        ]
        .concat(),
    );
    assert_eq!(p.state.as_ref().unwrap().assistants.len(), 1);
    let s = state_with(false, &[], &[], 0, &[([5; 8], "claude.ai")]);
    assert_eq!(read_state(&s[..s.len() - 1]), None);
}
