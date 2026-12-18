//! Granskning 0134 (docs/reviews/0134-brev-0116.md): Brev's clipboard
//! before appendix K is frozen. A copied letter reaches no page, from the
//! input method (fynd 2) or of another site (fynd 3, beslut 40). The
//! window's tests use the shell, the wallet and the page of `review_0116`.

use crate::review_0116::{self as r, LETTER, V};
use std::time::Duration;
use vy_abi::modifier;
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
