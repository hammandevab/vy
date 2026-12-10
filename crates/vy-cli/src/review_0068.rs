//! Review 0068 (docs/reviews/0068-vy-id-2.md): what the reviewer tried
//! against the headless client's answers to `id_sign` (SPEC-G.2.8). A
//! test that is ignored is red on the branch and names its finding; it
//! asks for the right behaviour, and turns green when the finding is
//! fixed. The others hold, and are the evidence for what the review page
//! says holds.

use crate::conformance::parse_cases;
use crate::{render, Persona, RenderRequest, ScriptedEvent, Step, Who};
use vy_abi::err::{E_DENIED, E_GESTURE, E_RATE};

/// A page that asks for an assertion at every `POINTER_DOWN` and
/// `POINTER_MOVE` and says what it is told, a line each: `s` and what
/// `id_sign` returned, `c` and the `a` and `b` of a `CAPABILITY`, `a`
/// and the `a` and `b` of an `ID_SIGNED`, the numbers as eight
/// hexadecimal digits. With `again`, the handler of the answer to
/// request 1 asks once more, as a page does whose server wants a second
/// question answered. The question is the 24 bytes at 16.
fn page(again: bool) -> Vec<u8> {
    let again = i32::from(again);
    wat::parse_str(format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
            (memory (export "memory") 2)
            (data (i32.const 16) "question-from-the-server")
            (data (i32.const 64) "0123456789abcdef")
            (func $hex (param $at i32) (param $v i32)
                (local $i i32)
                (block (loop
                    (br_if 1 (i32.ge_u (local.get $i) (i32.const 8)))
                    (i32.store8 (i32.add (local.get $at) (local.get $i))
                        (i32.load8_u (i32.add (i32.const 64) (i32.and (i32.const 15)
                            (i32.shr_u (local.get $v)
                                (i32.sub (i32.const 28) (i32.shl (local.get $i) (i32.const 2))))))))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br 0))))
            (func $say (param $tag i32) (param $x i32) (param $y i32)
                (i32.store8 (i32.const 2048) (local.get $tag))
                (call $hex (i32.const 2049) (local.get $x))
                (call $hex (i32.const 2057) (local.get $y))
                (drop (call $log (i32.const 1) (i32.const 2048) (i32.const 17))))
            (func $ask
                (call $say (i32.const 115) (call $sign (i32.const 16) (i32.const 24)) (i32.const 0)))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $dl_end))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.le_u (i32.sub (local.get 0) (i32.const 1)) (i32.const 1)) (then
                    (call $ask)))
                (if (i32.eq (local.get 0) (i32.const 32)) (then
                    (call $say (i32.const 99) (local.get 1) (local.get 2))))
                (if (i32.eq (local.get 0) (i32.const 21)) (then
                    (call $say (i32.const 97) (local.get 1) (local.get 2))
                    (if (i32.and (i32.const {again}) (i32.eq (local.get 1) (i32.const 1))) (then
                        (call $ask)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 65536))"#
    ))
    .unwrap()
}

/// What `id_sign` returned, as the page says it.
fn returned(code: i32) -> String {
    format!("s{:08x}{:08x}", code as u32, 0)
}

/// An `ID_SIGNED`, as the page says it.
fn answered(id: i32, code: i32) -> String {
    format!("a{:08x}{:08x}", id as u32, code as u32)
}

/// A `CAPABILITY`, as the page says it.
fn told(cap: i32, granted: i32) -> String {
    format!("c{:08x}{:08x}", cap as u32, granted as u32)
}

fn down() -> ScriptedEvent {
    ScriptedEvent::PointerDown {
        x: 1.0,
        y: 1.0,
        button: 1,
        modifiers: 0,
    }
}

fn moved() -> ScriptedEvent {
    ScriptedEvent::PointerMove {
        x: 2.0,
        y: 2.0,
        buttons: 0,
        modifiers: 0,
    }
}

/// The user of a case, with keys made up here, who answers `yes`.
fn persona(yes: bool) -> Persona {
    let said = vy_id::Cert {
        level: vy_id::level::PASSWORD,
        uid: [7; 16],
        key: [0; 32],
        issued: 1_800_000_000,
        expires: 1_800_086_400,
        name: "ada".into(),
        issuer: "id.example".into(),
    };
    Persona {
        identity: vy_id::client::Identity::told(said, [5; 32], &[3; 32]).unwrap(),
        origin: "vy://spel.example".into(),
        yes,
    }
}

/// What the page said in a run of `events`.
fn said(wasm: &[u8], who: Who<'_>, events: Vec<ScriptedEvent>) -> Vec<String> {
    let events: Vec<Step> = events.into_iter().map(Step::from).collect();
    let mut req = RenderRequest::new(wasm, 64, 64);
    req.events = &events;
    req.identity = who;
    let out = render(&req).unwrap();
    out.logs
        .iter()
        .filter(|l| l.source == vy_runtime::LogSource::Module)
        .map(|l| l.message.clone())
        .collect()
}

/// Finding 1. The threat analysis (point 8) says that a page reads
/// nothing from the answers before a yes: not whether the user has a
/// Vy-ID at all. Up to the first answer that holds: without a press
/// `E_GESTURE`, with one an id and then `E_DENIED`, the same for a user
/// who says no and for a client with no identity. After it, it does not:
/// the no is kept and `id_sign` is `E_DENIED` at once, and where there is
/// no identity the page is given a new id. In this client only somebody
/// with an identity can say no, so the one thing the page learns is the
/// thing the user declined to tell it: that there is a Vy-ID here.
#[test]
#[ignore = "granskning 0068, fynd 1: efter ett nej ser sidan att användaren har ett Vy-ID"]
fn review_0068_a_no_tells_the_page_nothing_about_the_user() {
    let wasm = page(false);
    let no = persona(false);
    let with_nobody = said(&wasm, Who::Nobody, vec![moved(), down(), down()]);
    let with_a_no = said(&wasm, Who::Is(&no), vec![moved(), down(), down()]);
    let first = [returned(E_GESTURE), returned(1), answered(1, E_DENIED)];
    assert_eq!(with_nobody[..3], first);
    assert_eq!(with_a_no[..3], first);
    assert_eq!(
        with_a_no, with_nobody,
        "a user who said no, and a client with no identity"
    );
}

/// Finding 6. SPEC-G.2.8: the answer comes before the next event or
/// frame. A page that asks again from the handler of an answer (its
/// server wanted a second question answered) gets an id, and the answer
/// to that request comes after the next event, which meanwhile is told
/// `E_RATE`; when the run ends there, it never comes (SPEC-G.2.3: a
/// request with an id gets exactly one answer). `answer_lock`, beside
/// it, goes round until the page asks nothing more.
#[test]
#[ignore = "granskning 0068, fynd 6: en begäran som görs i svaret på en annan får sitt svar för sent eller aldrig"]
fn review_0068_a_request_made_in_an_answer_is_answered_before_the_next_event() {
    let wasm = page(true);
    let ada = persona(true);
    let both = [
        returned(1),
        told(7, 1),
        answered(1, 0),
        returned(2),
        answered(2, 0),
    ];
    assert_eq!(
        said(&wasm, Who::Is(&ada), vec![down()]),
        both,
        "the run ends with request 2 answered"
    );
    let mut with_a_move = both.to_vec();
    with_a_move.extend([returned(3), answered(3, 0)]);
    assert_eq!(
        said(&wasm, Who::Is(&ada), vec![down(), moved()]),
        with_a_move,
        "request 2 is answered before the next event"
    );
}

/// Finding 8. SPEC-G.2.2: `E_RATE` when the page has got 30 ids in the
/// last minute. The runtime counts for the instance: a page that is
/// loaded again (it can navigate to itself, SPEC-5.2.10) starts from
/// nothing within the same minute.
#[test]
#[ignore = "granskning 0068, fynd 8: en sida som laddas om får 30 nya id samma minut"]
fn review_0068_thirty_ids_a_minute_also_for_a_page_that_is_loaded_again() {
    let wasm = page(false);
    let ada = persona(true);
    let mut events = vec![down()];
    events.extend((0..30).map(|_| moved()));
    events.push(ScriptedEvent::Reinit);
    events.push(moved());
    let run = said(&wasm, Who::Is(&ada), events);
    let returns: Vec<&String> = run.iter().filter(|l| l.starts_with('s')).collect();
    assert_eq!(returns.len(), 32);
    assert_eq!(*returns[29], returned(30));
    assert_eq!(*returns[30], returned(E_RATE), "the thirty-first");
    assert_eq!(
        *returns[31],
        returned(E_RATE),
        "the thirty-first, from the page loaded again in the same minute"
    );
}

/// Finding 9. SPEC-G.2.4: the origin of an assertion is `vy://` and the
/// host and port the client fetched the page from, the port left out
/// when it is 443. In a case the origin is a text that is held to
/// `vy://` and to having no `/`: a case can have the headless client
/// sign for an origin no client that fetches a page would ever write,
/// and no test anywhere holds an origin to the sentence.
#[test]
#[ignore = "granskning 0068, fynd 9: ett fall får ange en origin som ingen klient skulle skriva"]
fn review_0068_a_case_names_an_origin_a_client_would_sign_for() {
    let case = |origin: &str| {
        format!(
            concat!(
                "[[case]]\nname = \"x\"\nmodule = \"intyg\"\nwidth = 8\nheight = 8\n",
                "identity = {{name = \"ada\", account = \"000102030405060708090a0b0c0d0e0f\", ",
                "key = \"1111111111111111111111111111111111111111111111111111111111111111\", ",
                "service = \"id.exempel.test\", ",
                "service_key = \"2222222222222222222222222222222222222222222222222222222222222222\", ",
                "issued = 1800000000, expires = 1800086400, origin = \"{}\", answer = \"yes\"}}\n"
            ),
            origin
        )
    };
    for good in ["vy://exempel.test", "vy://exempel.test:8443"] {
        assert!(parse_cases(&case(good)).is_ok(), "{good}");
    }
    for bad in [
        "vy://exempel.test:443",
        "vy://exempel.test:",
        "vy://exempel.test:port",
        "vy://Exempel.Test",
        "vy://exempel test",
    ] {
        assert!(parse_cases(&case(bad)).is_err(), "{bad} was taken");
    }
}

/// Holds. What a page is told is the same in every run of the same case,
/// and a yes is told once: `CAPABILITY` 7 before the first assertion and
/// not before a later one, not even in a new instance (SPEC-G.2.6,
/// SPEC-G.2.8). The page gets nothing between a request and its answer.
#[test]
fn review_0068_a_yes_is_told_once_and_every_request_is_answered_in_turn() {
    let wasm = page(false);
    let ada = persona(true);
    let events = || vec![down(), moved(), ScriptedEvent::Reinit, moved(), moved()];
    let run = said(&wasm, Who::Is(&ada), events());
    assert_eq!(
        run,
        [
            returned(1),
            told(7, 1),
            answered(1, 0),
            returned(2),
            answered(2, 0),
            // The new instance: its ids begin at 1 again (SPEC-G.2.2).
            returned(1),
            answered(1, 0),
            returned(2),
            answered(2, 0),
        ]
    );
    assert_eq!(said(&wasm, Who::Is(&ada), events()), run);
}
