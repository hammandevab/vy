//! Granskning 0134 (docs/reviews/0134-brev-0116.md): Brev's clipboard
//! before appendix K is frozen. What the page can learn of the question
//! about a copy (fynd 1, SPEC-K.2.11); a copied letter reaches no page,
//! from the input method (fynd 2) or of another site (fynd 3, beslut 40);
//! and a run without a user copies without asking (fynd 5, SPEC-K.2.15).
//! The window's tests use the shell, the wallet and the page of
//! `review_0116`.

use crate::review_0116::{self as r, LETTER, ORIGIN, V};
use crate::{render, Letters, Persona, RenderRequest, ScriptedEvent, Step};
use std::time::Duration;
use vy_abi::err::{E_GESTURE, OK};
use vy_abi::{event, key, lock, modifier, msg};
use vy_manifest::{Draft, SigningKey};
use vy_shell::headless::settle;
use vy_shell::page::LoadedPage;
use vy_shell::shell::Shell;

const TIMEOUT: Duration = Duration::from_secs(60);

fn ctrl_v(shell: &mut Shell) {
    shell.key(V, true, modifier::CTRL, false);
    shell.key(V, false, modifier::CTRL, false);
    r::pump(shell);
}

/// Fynd 2: the text an input method commits is tried as a paste is. A
/// letter the client copied, given back by the input method's own
/// clipboard (fcitx5's history on Linux, Ctrl+;), does not reach the page,
/// and the tab's log says why; other text does.
#[test]
fn a_copied_letter_does_not_reach_the_page_from_the_input_method() {
    let (mut shell, tab, dir) = r::holding_a_letter("0134-ime");
    r::copied(&mut shell, tab);
    let before = r::lines(&shell, tab).len();
    shell.text_input(LETTER);
    shell.text_input(&format!("{LETTER}\r"));
    r::pump(&mut shell);
    assert_eq!(
        r::lines(&shell, tab).len(),
        before,
        "the page was given the letter's text"
    );
    assert!(shell
        .tab_logs(tab)
        .iter()
        .any(|l| l.contains("text_input: not given to the page")));
    // The page says a line for each text it is given.
    shell.text_input("ab12");
    r::pump(&mut shell);
    assert_eq!(r::lines(&shell, tab).len(), before + 1, "other text");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A page that logs `>` and the clipboard it reads at each press, `!` when
/// it may not read it, and `t` and each text it is given.
const READER_WAT: &str = r#"(module
    (import "vy" "dl_begin" (func $dl_begin (result i32)))
    (import "vy" "dl_end" (func $dl_end (result i32)))
    (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
    (import "vy" "clipboard_read" (func $read (param i32 i32) (result i32)))
    (memory (export "memory") 2)
    (func $echo (param $tag i32) (param $src i32) (param $len i32)
        (local $i i32)
        (i32.store8 (i32.const 4095) (local.get $tag))
        (block (loop
            (br_if 1 (i32.ge_u (local.get $i) (local.get $len)))
            (i32.store8 (i32.add (i32.const 4096) (local.get $i))
                (i32.load8_u (i32.add (local.get $src) (local.get $i))))
            (local.set $i (i32.add (local.get $i) (i32.const 1)))
            (br 0)))
        (drop (call $log (i32.const 1) (i32.const 4095)
            (i32.add (local.get $len) (i32.const 1)))))
    (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
    (func (export "vy_frame") (param i32) (result i32)
        (drop (call $dl_begin))
        (drop (call $dl_end))
        i32.const 0)
    (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
        (local $n i32)
        (if (i32.eq (local.get 0) (i32.const 2)) (then
            (local.set $n (call $read (i32.const 32768) (i32.const 16384)))
            (if (i32.lt_s (local.get $n) (i32.const 0))
                (then (call $echo (i32.const 33) (i32.const 0) (i32.const 0)))
                (else (call $echo (i32.const 62) (i32.const 32768) (local.get $n))))))
        (if (i32.eq (local.get 0) (i32.const 7)) (then
            (call $echo (i32.const 116) (local.get 1) (local.get 2))))
        i32.const 0)
    (func (export "vy_resize") (param i32 i32 f32))
    (func (export "vy_suspend") (result i32) i32.const 0)
    (func (export "vy_alloc") (param i32) (result i32) i32.const 65536))"#;

/// The page of [`READER_WAT`] at `vy://<authority>/`, signed and verified,
/// asking for `clipboard` and nothing else (ABI 1.0).
fn reader_at(authority: &str) -> LoadedPage {
    let wasm = wat::parse_str(READER_WAT).unwrap();
    let draft = Draft::from_json(
        r#"{"abi": "1.0", "name": "Läsaren", "summary": "s", "lang": "sv", "memory_max": 32, "published": "2026-12-18", "capabilities": {"clipboard": {}}}"#,
    )
    .unwrap();
    let mut manifest = draft.finish(&wasm, &[]);
    let key = SigningKey::from_seed(&[5; 32]);
    manifest.sign(&key);
    let trust = manifest.verify(&key.public()).expect("signed by the key");
    let verdicts = manifest.capabilities.default_grants(Some(&trust), |_| true);
    LoadedPage {
        display: format!("vy://{authority}/"),
        origin: Some(format!("vy://{authority}")),
        sha256: manifest.module.hash.0,
        manifest: Some(manifest),
        wasm,
        resources: Vec::new(),
        trusted: true,
        restriction: None,
        unconfirmed: None,
        verdicts,
        is_localhost: false,
        net_class: vy_proto::NetClass::Public,
    }
}

/// Fynd 3, beslut 40, SPEC-K.2.11 and SPEC-8.2.4: after the user's yes to
/// a copy, the letter is in the system's clipboard. A page of another site
/// that the user has given `clipboard` is handed the clipboard at each
/// press (SPEC-5.2.12), but never a letter the client copied, whatever its
/// origin: it reads an empty clipboard, and neither Ctrl+V nor the input
/// method gives it the letter. Any other text it gets as ever.
#[test]
fn a_page_of_another_site_gets_no_copied_letter() {
    let (mut shell, letters, dir) = r::holding_a_letter("0134-other");
    r::copied(&mut shell, letters);
    let tab = shell.open_tab_loaded(reader_at("andra.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    let question = shell.question().expect("the question about `clipboard`");
    assert!(question.contains("andra.example"), "{question}");
    shell.answer_ask(true);
    r::pump(&mut shell);
    r::press_in_page(&mut shell);
    assert_eq!(r::lines(&shell, tab), [">"], "the clipboard the page read");
    ctrl_v(&mut shell);
    shell.text_input(LETTER);
    r::pump(&mut shell);
    assert_eq!(r::lines(&shell, tab), [">"], "the letter reached the page");
    assert!(shell
        .tab_logs(tab)
        .iter()
        .any(|l| l.contains("paste: not given to the page")));

    shell.set_clipboard_text("annat");
    r::press_in_page(&mut shell);
    ctrl_v(&mut shell);
    shell.text_input("ab");
    r::pump(&mut shell);
    assert_eq!(r::lines(&shell, tab)[1..], [">annat", "tannat", "tab"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// USB HID L: the key on which the page of [`telling_wasm`] asks for the
/// mouse lock.
const L: i32 = 0x0F;

/// The page of `review_0116` that also logs every event it gets, before
/// anything else: `e` and its kind, `a` and `b` in hexadecimal. A text's
/// `a` and `b` are where it lies and how long it is, never the text. On
/// the key [`L`] it asks for the mouse lock (SPEC-E.2.1).
fn telling_wasm() -> Vec<u8> {
    let begin = r#"(import "vy" "dl_begin" (func $dl_begin (result i32)))"#;
    let head = r#"(func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)"#;
    let wat = crate::brev_shell_tests::LETTER_WAT
        .replacen(
            begin,
            &format!(
                r#"{begin}
            (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))"#
            ),
            1,
        )
        .replacen(
            head,
            &format!(
                "{head}
                (i32.store (i32.const 1008) (local.get 0))
                (i32.store (i32.const 1012) (local.get 1))
                (i32.store (i32.const 1016) (local.get 2))
                (call $say (i32.const 101) (i32.const 1008) (i32.const 12))
                (if (i32.and (i32.eq (local.get 0) (i32.const 5))
                        (i32.eq (local.get 1) (i32.const {L}))) (then
                    (drop (call $lock (i32.const 1)))))"
            ),
            1,
        );
    assert!(wat.contains("(i32.const 1016)") && wat.contains("call $lock"));
    wat::parse_str(wat).unwrap()
}

/// The events tab `tab`'s page of [`telling_wasm`] has logged, in order,
/// as kind, `a` and `b`.
fn events(shell: &Shell, tab: u32) -> Vec<[i32; 3]> {
    r::lines(shell, tab)
        .iter()
        .filter_map(|l| l.strip_prefix('e'))
        .map(|h| {
            let b: Vec<u8> = (0..12)
                .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
                .collect();
            std::array::from_fn(|k| i32::from_le_bytes(b[4 * k..4 * k + 4].try_into().unwrap()))
        })
        .collect()
}

/// The user presses [`L`], on which the page of [`telling_wasm`] asks for
/// the mouse lock; the window holds the pointer when the client gives it.
fn ask_for_the_lock(shell: &mut Shell) {
    shell.key(L, true, 0, false);
    shell.key(L, false, 0, false);
    r::pump(shell);
    shell.lock_held();
    r::pump(shell);
}

/// Granskning 0134, fynd 1, and 0135, fynd 1, SPEC-K.2.11: the page never
/// gets the letter's text and is told nothing of the question, but it can
/// learn that the client asked and what the user answered, and nothing
/// more. By the mouse lock: a page with it locked gets it taken back by
/// the client when the question comes (SPEC-11.3.8, SPEC-E.2.4), which is
/// all it gets of the question by itself; a request while the question
/// shows is answered `a = 0`, `b = 3` (SPEC-E.2.2), and one after it has
/// closed is granted, so the page can see when it closed. And by a paste:
/// after a yes, the user's Ctrl+V in the page gives it the release of V
/// and no text, where after a no it gets the text the clipboard held.
#[test]
fn spec_k_2_11_the_page_learns_no_text_only_that_it_was_asked_and_the_answer() {
    let (mut shell, tab, dir) = r::holding("0134-signs", telling_wasm());
    shell.set_clipboard_text("ab12");
    r::press_in_page(&mut shell);
    ask_for_the_lock(&mut shell);
    assert!(shell.pointer_locked());
    assert!(events(&shell, tab).contains(&[event::POINTER_LOCK, 1, 0]));
    let before = events(&shell, tab).len();
    r::copy_first(&mut shell, tab);
    assert!(shell.question().is_some(), "the client asks");
    assert!(!shell.pointer_locked());
    assert_eq!(
        events(&shell, tab)[before..],
        [[event::POINTER_LOCK, 0, lock::BY_CLIENT]],
        "the page was told more than that the lock was taken back"
    );

    // A request for the lock while the question shows, on a new press: not
    // now (SPEC-E.2.2).
    let before = events(&shell, tab).len();
    ask_for_the_lock(&mut shell);
    assert!(!shell.pointer_locked());
    let locks: Vec<[i32; 3]> = events(&shell, tab)[before..]
        .iter()
        .filter(|e| e[0] == event::POINTER_LOCK)
        .copied()
        .collect();
    assert_eq!(locks, [[event::POINTER_LOCK, 0, lock::UNAVAILABLE]]);

    // A no, and the next request is granted: the question has closed.
    r::answer_no(&mut shell);
    assert_eq!(shell.question(), None);
    let before = events(&shell, tab).len();
    ask_for_the_lock(&mut shell);
    assert!(shell.pointer_locked());
    assert!(events(&shell, tab)[before..].contains(&[event::POINTER_LOCK, 1, 0]));
    // Escape lets go of it (SPEC-E.2.4); under the lock Ctrl+V is a key
    // like any other (SPEC-8.2.4).
    shell.key(key::ESCAPE, true, 0, false);
    shell.key(key::ESCAPE, false, 0, false);
    r::pump(&mut shell);
    assert!(!shell.pointer_locked());

    // After the no, Ctrl+V gives the page the clipboard's text.
    let before = events(&shell, tab).len();
    ctrl_v(&mut shell);
    let kinds: Vec<i32> = events(&shell, tab)[before..].iter().map(|e| e[0]).collect();
    assert!(kinds.contains(&event::TEXT_INPUT), "{kinds:?}");

    // A yes: the release of V, and no text.
    r::copied(&mut shell, tab);
    let before = events(&shell, tab).len();
    ctrl_v(&mut shell);
    let after = events(&shell, tab);
    assert_eq!(
        after[before..]
            .iter()
            .filter(|e| matches!(e[0], event::KEY_DOWN | event::KEY_UP | event::TEXT_INPUT))
            .copied()
            .collect::<Vec<_>>(),
        [[event::KEY_UP, V, modifier::CTRL]]
    );
    assert!(
        r::lines(&shell, tab).iter().all(|l| !l.contains(LETTER)),
        "the letter's text in the page's log"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The page of `review_0116` with `msg_hold` as its import 4 and
/// `msg_copy` as its import 6, which it gives the four bytes after the
/// first as the handle.
fn copying_wasm() -> Vec<u8> {
    let talk = r#"(import "vy" "msg_talk" (func $talk (param i32 i32) (result i32)))"#;
    let call = "(local.set $r (call $talk (i32.const 8193) (local.get $n)))))";
    let wat = crate::brev_shell_tests::sealed_wat()
        .replacen(
            talk,
            &format!(
                r#"{talk}
            (import "vy" "msg_copy" (func $copy (param i32) (result i32)))"#
            ),
            1,
        )
        .replacen(
            call,
            &format!(
                "{call}
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 6)) (then
                    (local.set $r (call $copy (i32.load (i32.const 8193))))))"
            ),
            1,
        );
    assert!(wat.contains("call $copy"));
    wat::parse_str(wat).unwrap()
}

/// Fynd 5, SPEC-K.2.15: a run without a user has no answer to the
/// question about a copy (SPEC-K.2.11) and copies without asking. Ada's
/// page holds Bosse's letter, and `msg_copy` on a press puts its text in
/// the run's clipboard and returns 0, and the page is told nothing more;
/// without a press it is `E_GESTURE`, and the clipboard is as it was.
#[test]
fn spec_k_2_15_a_run_without_a_user_copies_without_asking() {
    let wasm = copying_wasm();
    let hex = |bytes: &[u8]| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
    let unhex = |text: &str| -> Vec<u8> {
        (0..text.len() / 2)
            .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
            .collect()
    };
    let give = |import: u8, bytes: &[u8]| {
        let mut all = vec![import];
        all.extend_from_slice(bytes);
        ScriptedEvent::TextInput(hex(&all))
    };
    let down = || ScriptedEvent::PointerDown {
        x: 1.0,
        y: 1.0,
        button: 1,
        modifiers: 0,
    };
    let challenge = b"challenge-of-the-relay";
    let persona = |name: &str, seed: u8| {
        let said = vy_id::Cert {
            level: vy_id::level::PASSWORD,
            uid: [seed; 16],
            key: [0; 32],
            issued: 1_800_000_000,
            expires: 1_800_086_400,
            name: name.into(),
            issuer: "id.example".into(),
        };
        Persona {
            identity: vy_id::client::Identity::told(said, [seed; 32], &[3; 32]).unwrap(),
            origin: ORIGIN.into(),
            yes: false,
        }
    };
    let ada = persona("ada", 5);
    let run = |events: Vec<ScriptedEvent>| -> (Vec<String>, Option<Vec<u8>>) {
        let events: Vec<Step> = events.into_iter().map(Step::from).collect();
        let mut req = RenderRequest::new(&wasm, 64, 64);
        req.abi_minor = 8;
        // Frames, so that the held letter reaches the page (SPEC-K.2.14).
        req.frames = 60;
        req.events = &events;
        req.clipboard = Some(&[]);
        req.messaging = Some(Letters {
            persona: Some(&ada),
            yes: true,
            peer: true,
            seed: [1; 32],
            sealed: true,
        });
        let out = render(&req).unwrap();
        let lines = out
            .logs
            .iter()
            .filter(|l| l.source == vy_runtime::LogSource::Module)
            .map(|l| l.message.clone())
            .collect();
        (lines, out.clipboard)
    };
    let returned = |code: i32| format!("s{}", hex(&code.to_le_bytes()));
    let mut publish = vec![msg::OP_PUBLISH];
    publish.extend_from_slice(challenge);
    let (lines, _) = run(vec![down(), give(1, &publish)]);
    let publication = unhex(lines[3].strip_prefix('v').expect("the publication"));
    let bundle = vy_brev::verify_publication(&publication, ORIGIN, challenge)
        .unwrap()
        .bundle();

    // Bosse's letter to Ada.
    let bosse = persona("bosse", 6);
    let mut his = vy_id::brev::Mailbox::new(&bosse.identity);
    let now = 1_800_000_000;
    his.device(&bosse.identity, ORIGIN, msg::OP_PUBLISH, challenge, now)
        .unwrap();
    let text = b"hemlig kod 4711";
    let sealed = his
        .seal(
            &bosse.identity,
            ORIGIN,
            vy_id::brev::Letter {
                to: msg::TO_BUNDLE,
                recipient: &bundle,
                art: msg::ART_TEXT,
                text,
                approved: true,
            },
            now,
        )
        .unwrap();
    let held = vec![down(), give(1, &publish), give(4, &sealed[32..])];

    let mut copy = held.clone();
    copy.extend([down(), give(6, &1i32.to_le_bytes())]);
    let (lines, clipboard) = run(copy);
    let at = lines
        .iter()
        .rposition(|l| l.starts_with('v'))
        .expect("the held letter");
    assert!(
        lines[at].ends_with(&hex(&1i32.to_le_bytes())),
        "handle 1: {lines:?}"
    );
    assert_eq!(lines[at + 1..], [returned(OK)], "{lines:?}");
    assert_eq!(
        clipboard.as_deref(),
        Some(&text[..]),
        "copied without asking"
    );

    let mut unpressed = held;
    unpressed.push(give(6, &1i32.to_le_bytes()));
    let (lines, clipboard) = run(unpressed);
    assert_eq!(lines.last(), Some(&returned(E_GESTURE)));
    assert_eq!(clipboard.as_deref(), Some(&[][..]));
}
