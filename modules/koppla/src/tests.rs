//! `koppla` against the SDK's recording host: what it sends the site's ID
//! service and the client, and what it says (docs/webb/W4.md, step C;
//! SPEC-7.2.7).

use super::*;
use vy_sdk::event::Modifiers;
use vy_sdk::mock;

/// 2026-12-19 in milliseconds since 1970.
const NOW: i64 = 1_797_638_400_000;

fn page() -> Page {
    mock::reset();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.ime = true;
        h.caps.identity = true;
        h.now_ms = NOW;
    });
    Page::init(
        Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        },
        4,
    )
    .unwrap()
}

/// The requests the page has open: their ids, URLs and bodies.
fn open() -> Vec<(i32, String, Vec<u8>)> {
    mock::with(|h| {
        h.fetches
            .iter()
            .filter(|f| f.answer.is_none())
            .map(|f| (f.id, f.url.clone(), f.body.clone()))
            .collect()
    })
}

/// Answer the open request whose URL ends in `verb` with `status` and
/// `body`.
fn answer(p: &mut Page, verb: &str, status: i32, body: Vec<u8>) -> Vec<u8> {
    let (id, _, sent) = open()
        .into_iter()
        .find(|(_, url, _)| url.ends_with(&format!("/_vy/id/{verb}")))
        .unwrap_or_else(|| panic!("no request of {verb}: {:?}", open()));
    let n = body.len() as i32;
    mock::with(|h| h.answer_fetch(id, body));
    p.event(Event::FetchDone {
        request: id,
        status,
        bytes: n,
    });
    sent
}

/// A nonce of the service as it answers one: the version, 88 bytes of
/// `fill` and the cost of a password.
fn nonce_answer(fill: u8) -> Vec<u8> {
    let mut b = vec![VERSION];
    b.extend([fill; NONCE]);
    b.extend([0u8; 12]);
    b
}

fn click(p: &mut Page, r: Rect) -> bool {
    p.event(Event::PointerDown {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
        button: 1,
        modifiers: Modifiers(0),
    });
    p.event(Event::PointerUp {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
        button: 1,
        modifiers: Modifiers(0),
    })
}

fn type_code(p: &mut Page, text: &str) {
    // The host gives the field its focus, as at a press on it (SPEC-10.3.1).
    let node = p.code.id();
    p.event(Event::Focus {
        node,
        gained: true,
        keyboard: false,
    });
    for c in text.chars() {
        let s = c.to_string();
        p.event(Event::TextInput { text: &s });
    }
}

fn texts(p: &Page) -> Vec<String> {
    p.layout()
        .unwrap()
        .blocks
        .into_iter()
        .map(|b| b.text)
        .collect()
}

/// SPEC-7.2.7: a code is eight of the 32 letters, typed in any case,
/// with the browser's space or a dash in the middle; nothing else is one.
#[test]
fn spec_7_2_7_a_code_is_eight_letters_of_the_alphabet() {
    assert_eq!(code_of("ABCD 2345"), Some(*b"ABCD2345"));
    assert_eq!(code_of("abcd-2345"), Some(*b"ABCD2345"));
    for bad in [
        "ABCD234",
        "ABCD23456",
        "ABCDI234",
        "ABCD0234",
        "ÅBCD2345",
        "",
    ] {
        assert_eq!(code_of(bad), None, "{bad}");
    }
    assert_eq!(day_of(0), "1970-01-01");
    assert_eq!(day_of(NOW as u64 / 1000), "2026-12-19");
    assert_eq!(day_of(951_782_400), "2000-02-29");
}

/// SPEC-7.2.7, granskning 0146 fynd 2: the whole approval. The page has
/// a nonce from the start; a press on the button asks the client to sign
/// it, and the assertion goes with the code to webb-code, whose answer is
/// shown with the warning; then Godkänn signs a new nonce, and that
/// assertion goes with the code to webb-approve; the service's yes is
/// said, the field is emptied, and the next nonce is asked for.
#[test]
fn spec_7_2_7_a_code_is_approved_with_an_assertion() {
    let mut p = page();
    let sent = answer(&mut p, "nonce", 200, nonce_answer(6));
    assert_eq!(sent, [VERSION]);
    type_code(&mut p, "abcd 2345");
    assert_eq!(p.primary(), INSPECT);
    let approve = p.layout().unwrap().approve;
    click(&mut p, approve);
    assert_eq!(p.status, Status::Waiting);
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"VYA1 inspect"),
    });
    let sent = answer(&mut p, "webb-code", 200, vec![VERSION, 12, 0, 0, 0, 0]);
    let mut want = vec![VERSION];
    want.extend(b"ABCD2345");
    want.extend([6u8; NONCE]);
    want.extend(b"VYA1 inspect");
    assert_eq!(sent, want);
    assert_eq!(
        p.status,
        Status::Inspected {
            age: 12,
            same: false
        }
    );
    let shown = texts(&p);
    assert_eq!(shown[2], "Koden är från ett annat nätverk");
    assert!(
        shown[3].contains("för 12 sekunder sedan") && shown[3].contains(WARNING),
        "{}",
        shown[3]
    );
    assert_eq!(p.primary(), APPROVE);
    answer(&mut p, "nonce", 200, nonce_answer(7));
    mock::with(|h| h.id_waiting = false);
    click(&mut p, approve);
    assert_eq!(p.status, Status::Waiting);
    mock::with(|h| assert_eq!(h.id_challenges, [vec![6u8; NONCE], vec![7u8; NONCE]]));
    let assertion = b"VYA1 an assertion".to_vec();
    p.event(Event::IdSigned {
        request: 2,
        assertion: Ok(&assertion),
    });
    let mut want = vec![VERSION];
    want.extend(b"ABCD2345");
    want.extend([7u8; NONCE]);
    want.extend(&assertion);
    let sent = answer(&mut p, "webb-approve", 200, vec![VERSION]);
    assert_eq!(sent, want);
    assert_eq!(p.status, Status::Approved);
    assert_eq!(p.code.text(), "");
    assert_eq!(texts(&p)[2], "Webbläsaren är kopplad");
    assert!(open().iter().any(|(_, u, _)| u.ends_with("/_vy/id/nonce")));
    // The URL is the site's, from the origin block.
    mock::with(|h| {
        assert!(h
            .fetches
            .iter()
            .all(|f| f.url.starts_with("http://localhost:8080/_vy/id/")))
    });
}

/// SPEC-7.2.7: what the service and the client say is said plainly, and
/// a code that is none asks nobody anything.
#[test]
fn spec_7_2_7_every_answer_has_its_words() {
    for (status, head) in [
        (404, "Koden finns inte"),
        (409, "Fem webbläsare är kopplade"),
        (429, "För många försök"),
        (503, "Sajten kopplar inga webbläsare"),
    ] {
        let mut p = page();
        answer(&mut p, "nonce", 200, nonce_answer(1));
        type_code(&mut p, "ABCD2345");
        let approve = p.layout().unwrap().approve;
        click(&mut p, approve);
        p.event(Event::IdSigned {
            request: 1,
            assertion: Ok(b"VYA1"),
        });
        answer(&mut p, "webb-code", status, b"why".to_vec());
        assert_eq!(texts(&p)[2], head, "{status}");
        assert_eq!(p.primary(), INSPECT, "{status}: nothing to approve");
    }
    // The user says no: nothing is sent.
    let mut p = page();
    answer(&mut p, "nonce", 200, nonce_answer(1));
    type_code(&mut p, "ABCD2345");
    let approve = p.layout().unwrap().approve;
    click(&mut p, approve);
    p.event(Event::IdSigned {
        request: 1,
        assertion: Err(VyError::Denied),
    });
    assert_eq!(texts(&p)[2], "Inget intyg");
    assert!(open()
        .iter()
        .all(|(_, u, _)| !u.ends_with("/_vy/id/webb-approve")));
    // Seven letters: no question to the client.
    let mut p = page();
    answer(&mut p, "nonce", 200, nonce_answer(1));
    type_code(&mut p, "ABCD234");
    let approve = p.layout().unwrap().approve;
    click(&mut p, approve);
    assert_eq!(p.status, Status::BadCode);
    mock::with(|h| assert!(h.id_challenges.is_empty()));
    // A nonce that is too old is fetched anew, and the user presses again.
    let mut p = page();
    answer(&mut p, "nonce", 200, nonce_answer(1));
    type_code(&mut p, "ABCD2345");
    mock::with(|h| h.now_ms = NOW + FRESH_MS + 1);
    let approve = p.layout().unwrap().approve;
    click(&mut p, approve);
    assert_eq!(p.status, Status::Again);
    mock::with(|h| assert!(h.id_challenges.is_empty()));
}

/// SPEC-7.2.7: the account's browsers are listed with when each was
/// approved and when it ends, and one is removed by its id, each with an
/// assertion of its own.
#[test]
fn spec_7_2_7_the_browsers_are_listed_and_removed() {
    let mut p = page();
    answer(&mut p, "nonce", 200, nonce_answer(2));
    let list = p.layout().unwrap().list;
    click(&mut p, list);
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"VYA1 list"),
    });
    let day = (NOW / 1000) as u64;
    let mut listed = vec![VERSION, 2];
    for (id, at) in [([1u8; 8], day), ([2u8; 8], day - 86_400)] {
        listed.extend(id);
        listed.extend(at.to_le_bytes());
        listed.extend((at + 30 * 86_400).to_le_bytes());
    }
    listed.push(1);
    let sent = answer(&mut p, "webb-list", 200, listed);
    let mut want = vec![VERSION];
    want.extend([2u8; NONCE]);
    want.extend(b"VYA1 list");
    assert_eq!(sent, want);
    assert_eq!(p.status, Status::Listed(2, 1));
    let l = p.layout().unwrap();
    assert_eq!(l.rows.len(), 3);
    assert_eq!(l.rows[2].2, "En passnyckel");
    assert_eq!(l.rows[0].2, "Kopplad 2026-12-19, gäller till 2027-01-18");
    answer(&mut p, "nonce", 200, nonce_answer(3));
    // The client answered the first request: a second may be asked.
    mock::with(|h| h.id_waiting = false);
    click(&mut p, l.rows[1].1);
    p.event(Event::IdSigned {
        request: 2,
        assertion: Ok(b"VYA1 remove"),
    });
    let sent = answer(&mut p, "webb-remove", 200, vec![VERSION]);
    assert_eq!(&sent[..9], &[VERSION, 2, 2, 2, 2, 2, 2, 2, 2]);
    assert_eq!(p.status, Status::Removed);
    assert_eq!(p.paired.as_ref().map(Vec::len), Some(1));
    // The passkeys go with one press, and every browser with them
    // (granskning 0207, fynd 10).
    answer(&mut p, "nonce", 200, nonce_answer(4));
    mock::with(|h| h.id_waiting = false);
    let l = p.layout().unwrap();
    assert_eq!(l.rows.len(), 2);
    click(&mut p, l.rows[1].1);
    p.event(Event::IdSigned {
        request: 3,
        assertion: Ok(b"VYA1 passkeys"),
    });
    let sent = answer(&mut p, "webb-passkeys", 200, vec![VERSION]);
    let mut want = vec![VERSION];
    want.extend([4u8; NONCE]);
    want.extend(b"VYA1 passkeys");
    assert_eq!(sent, want);
    assert_eq!(p.status, Status::PasskeysRemoved);
    assert!(p.layout().unwrap().rows.is_empty());
}

/// The page as a frame at 800 and at 400 wide: the card inside the
/// window, the field and its buttons as nodes, and a row per browser.
#[test]
fn the_page_draws_at_two_widths() {
    for width in [800.0, 400.0] {
        let mut p = page();
        p.resize(Window {
            width,
            height: 700.0,
            scale: 1.0,
        });
        p.paired = Some(vec![Paired {
            id: [1; 8],
            approved: 1_797_638_400,
            ends: 1_797_638_400 + 30 * 86_400,
        }]);
        let l = p.layout().unwrap();
        assert!(l.card.x + l.card.w <= width - MARGIN + 0.5);
        assert!(l.approve.x + l.approve.w <= l.card.x + l.card.w);
        mock::run_frame(&mut p, 0).unwrap();
        let buttons = mock::with(|h| {
            h.sem
                .iter()
                .filter(|n| n.role == vy_sdk::sem::Role::Button as i32)
                .count()
        });
        assert_eq!(buttons, 3, "Godkänn, Visa kopplade and Ta bort");
    }
}

/// Granskning 0146, fynd 2: the same network is said as plainly as
/// another; and a code changed after it was granskad is granskad again
/// before Godkänn approves anything.
#[test]
fn review_0146_finding_2_the_code_is_granskad_before_it_is_approved() {
    let mut p = page();
    answer(&mut p, "nonce", 200, nonce_answer(1));
    type_code(&mut p, "ABCD2345");
    let approve = p.layout().unwrap().approve;
    click(&mut p, approve);
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"VYA1"),
    });
    answer(&mut p, "webb-code", 200, vec![VERSION, 200, 0, 0, 0, 1]);
    let shown = texts(&p);
    assert_eq!(shown[2], "Koden är från samma nätverk");
    assert!(
        shown[3].contains("för 3 minuter sedan") && shown[3].contains(WARNING),
        "{}",
        shown[3]
    );
    assert_eq!(p.primary(), APPROVE);
    // Another letter: granskad again, not approved.
    p.event(Event::TextInput { text: "x" });
    assert_eq!(p.primary(), INSPECT);
    // The warning stands on the page from the start too.
    assert!(texts(&page())[1].contains(WARNING));
    assert!(texts(&page())[1].contains("lägga till en passnyckel att logga in med sedan"));
}

/// Granskning 0146, fynd 6: in the web view the page says plainly to open
/// it in VyberWeb, at once: its first request is made for nobody there
/// (FETCH_DONE with E_DENIED), and the service answers it in VyberWeb.
#[test]
fn review_0146_finding_6_the_web_view_says_open_vyberweb() {
    let mut p = page();
    let probe = open()
        .into_iter()
        .find(|(_, url, _)| url == "http://localhost:8080/_vy/id/")
        .expect("the first request");
    mock::with(|h| {
        assert!(h
            .fetches
            .iter()
            .any(|f| f.id == probe.0 && f.method == Method::Get as i32))
    });
    answer(&mut p, "", VyError::Denied.code(), Vec::new());
    assert_eq!(p.status, Status::WebView);
    assert_eq!(texts(&p)[2], "Öppna sidan i VyberWeb");
    // In VyberWeb the service answers it (405), and nothing is said.
    let mut p = page();
    answer(&mut p, "", 405, b"method not allowed".to_vec());
    assert_eq!(p.status, Status::Idle);
}

/// docs/bygg/README.md, steg 3: an assistant's code. The site's answer to
/// webb-code says who gets it and where it may publish, and the page says
/// exactly that before Godkänn; webb-approve's `[1, 1]` says it is the
/// account's, and where to remove it.
#[test]
fn an_assistants_code_says_what_is_approved() {
    let said = |age: u8, same: u8| {
        let mut b = vec![VERSION, age, 0, 0, 0, same, 1, 9];
        b.extend(b"claude.ai");
        b.push(18);
        b.extend(b"ada.sidor.vyber.se");
        b
    };
    // A host's length is what follows it, no more and no less.
    let mut p = page();
    answer(&mut p, "nonce", 200, nonce_answer(6));
    type_code(&mut p, "WXYZ 2345");
    let approve = p.layout().unwrap().approve;
    click(&mut p, approve);
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"VYA1"),
    });
    let mut wrong = said(40, 1);
    wrong.push(b'x');
    answer(&mut p, "webb-code", 200, wrong);
    assert_eq!(p.status, Status::Service(500));

    let mut p = page();
    answer(&mut p, "nonce", 200, nonce_answer(6));
    type_code(&mut p, "WXYZ 2345");
    click(&mut p, approve);
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"VYA1 inspect"),
    });
    answer(&mut p, "webb-code", 200, said(40, 1));
    let shown = texts(&p);
    assert_eq!(shown[2], "En assistent vill kopplas till ditt konto");
    assert!(
        shown[3].starts_with(
            "En assistent (claude.ai) får bygga och publicera sidor på ada.sidor.vyber.se tills du tar bort den."
        ),
        "{}",
        shown[3]
    );
    assert!(shown[3].contains("för 40 sekunder sedan från samma nätverk"));
    assert_eq!(p.primary(), APPROVE);
    answer(&mut p, "nonce", 200, nonce_answer(7));
    mock::with(|h| h.id_waiting = false);
    click(&mut p, approve);
    p.event(Event::IdSigned {
        request: 2,
        assertion: Ok(b"VYA1 approve"),
    });
    let sent = answer(&mut p, "webb-approve", 200, vec![VERSION, 1]);
    let mut want = vec![VERSION];
    want.extend(b"WXYZ2345");
    want.extend([7u8; NONCE]);
    want.extend(b"VYA1 approve");
    assert_eq!(sent, want);
    let shown = texts(&p);
    assert_eq!(shown[2], "Assistenten är kopplad");
    assert!(shown[3].contains("på sidan publicera"), "{}", shown[3]);
    assert_eq!(p.code.text(), "");

    // Five already: said, and Godkänn stays for when one is removed.
    let mut p = page();
    answer(&mut p, "nonce", 200, nonce_answer(6));
    type_code(&mut p, "WXYZ 2345");
    click(&mut p, approve);
    p.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"VYA1"),
    });
    answer(&mut p, "webb-code", 200, said(0, 0));
    assert!(texts(&p)[3].contains("Har någon bett dig"));
    answer(&mut p, "nonce", 200, nonce_answer(7));
    mock::with(|h| h.id_waiting = false);
    click(&mut p, approve);
    p.event(Event::IdSigned {
        request: 2,
        assertion: Ok(b"VYA1"),
    });
    answer(&mut p, "webb-approve", 409, b"five".to_vec());
    assert_eq!(texts(&p)[2], "Fem assistenter är kopplade");
    assert_eq!(p.primary(), APPROVE);
}
