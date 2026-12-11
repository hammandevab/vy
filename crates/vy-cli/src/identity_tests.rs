//! The shell's part in identity (SPEC appendix G): the question, the
//! login, and who decides what. Each test runs a shell whose tabs are
//! threads, a wallet over an ID service in this process
//! (`vy_id::wallet::world::World`), and a page that asks at every press
//! and logs what it is told. They stand here and not in `vy-shell`
//! because that crate is near its size (SPEC-12.3.1) and they need
//! nothing of the shell that it does not show anybody.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vy_abi::err::{E_DENIED, E_GESTURE, E_RATE};
use vy_abi::{button, key, modifier};
use vy_id::keep::Keep;
use vy_id::wallet::world::{World, HOST, NOW, PASSWORD};
use vy_manifest::{Draft, Grant, SigningKey};
use vy_shell::chrome::Rect;
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::LoadedPage;
use vy_shell::process::Inbound;
use vy_shell::shell::{hid, Incoming, Shell, DIALOG_ARM_MS};

const TIMEOUT: Duration = Duration::from_secs(60);
const QUESTION: &[u8] = b"question-from-the-server";

/// A page that asks for an assertion over [`QUESTION`] at every
/// `POINTER_DOWN` and logs, each line a letter and bytes in hexadecimal:
/// `s` what `id_sign` returned, `c` the `a` and `b` of a `CAPABILITY`,
/// `a` the `a` and `b` of an `ID_SIGNED` and `v` its assertion; and `k`
/// for a `KEY_DOWN` and `t` for a `TEXT_INPUT`, with nothing after.
fn asking_wasm() -> Vec<u8> {
    wat::parse_str(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
            (memory (export "memory") 2)
            (data (i32.const 16) "question-from-the-server")
            (data (i32.const 64) "0123456789abcdef")
            (func $say (param $tag i32) (param $src i32) (param $len i32)
                (local $i i32) (local $b i32) (local $at i32)
                (i32.store8 (i32.const 2048) (local.get $tag))
                (block (loop
                    (br_if 1 (i32.ge_u (local.get $i) (local.get $len)))
                    (local.set $b (i32.load8_u (i32.add (local.get $src) (local.get $i))))
                    (local.set $at (i32.add (i32.const 2049) (i32.shl (local.get $i) (i32.const 1))))
                    (i32.store8 (local.get $at) (i32.load8_u
                        (i32.add (i32.const 64) (i32.shr_u (local.get $b) (i32.const 4)))))
                    (i32.store8 (i32.add (local.get $at) (i32.const 1)) (i32.load8_u
                        (i32.add (i32.const 64) (i32.and (local.get $b) (i32.const 15)))))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br 0)))
                (drop (call $log (i32.const 1) (i32.const 2048)
                    (i32.add (i32.const 1) (i32.shl (local.get $len) (i32.const 1))))))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $dl_end))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (i32.store (i32.const 1000) (call $sign (i32.const 16) (i32.const 24)))
                    (call $say (i32.const 115) (i32.const 1000) (i32.const 4))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then
                    (call $say (i32.const 107) (i32.const 1000) (i32.const 0))))
                (if (i32.eq (local.get 0) (i32.const 7)) (then
                    (call $say (i32.const 116) (i32.const 1000) (i32.const 0))))
                (i32.store (i32.const 1000) (local.get 1))
                (i32.store (i32.const 1004) (local.get 2))
                (if (i32.eq (local.get 0) (i32.const 32)) (then
                    (call $say (i32.const 99) (i32.const 1000) (i32.const 8))))
                (if (i32.eq (local.get 0) (i32.const 21)) (then
                    (call $say (i32.const 97) (i32.const 1000) (i32.const 8))
                    (if (i32.eqz (local.get 2)) (then
                        (call $say (i32.const 118) (local.get 3) (local.get 4))))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 65536))"#,
    )
    .unwrap()
}

/// The asking page at `vy://<authority>/`, signed with a test key and
/// verified: trusted, with `identity` the question the default policy
/// makes it (SPEC-8.2.5). With `identity` false its manifest asks for
/// nothing.
fn page_at(authority: &str, identity: bool) -> LoadedPage {
    let caps = if identity {
        r#", "capabilities": {"identity": {}}"#
    } else {
        ""
    };
    page_with(authority, caps)
}

/// The asking page with the manifest's `capabilities` as `caps` says
/// them, written as the end of the draft.
fn page_with(authority: &str, caps: &str) -> LoadedPage {
    let wasm = asking_wasm();
    let draft = Draft::from_json(&format!(
        r#"{{"abi": "1.4", "name": "Frågar", "summary": "s", "lang": "sv", "memory_max": 32, "published": "2026-12-10"{caps}}}"#
    ))
    .unwrap();
    let mut manifest = draft.finish(&wasm, &[]);
    let key = SigningKey::from_seed(&[3; 32]);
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

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-shell-id-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Handle what comes in until `done`, ticking the tabs as a window does.
fn until(shell: &mut Shell, what: &str, done: impl Fn(&Shell) -> bool) {
    let deadline = Instant::now() + TIMEOUT;
    while !done(shell) {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        if shell.wants_tick() && !shell.tick_pending() {
            shell.tick();
        }
        if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
            shell.handle(m);
        }
    }
    shell.drain();
}

/// A request goes to the main process and its answer back to the page,
/// whose log comes back after: a few rounds, and whatever the wallet has
/// to say in between.
fn pump(shell: &mut Shell) {
    for _ in 0..4 {
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
        std::thread::sleep(Duration::from_millis(15));
        shell.drain();
    }
}

/// A headless shell that holds an identity, as a window's does: its
/// wallet over `world`, kept under `dir`.
fn shell_over(world: &World, dir: &Path) -> Shell {
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    shell.start_wallet(
        Keep::at(dir.join("identity")),
        world.connect(),
        world.clock(),
    );
    until(&mut shell, "the wallet to say who is kept", |s| {
        s.wallet_known()
    });
    shell.set_focused(true);
    shell
}

fn click_at(shell: &mut Shell, r: Rect) {
    shell.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
}

/// A press in the page, away from anything the shell lays over it.
fn press_in_page(shell: &mut Shell) {
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.bottom() - 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    pump(shell);
}

/// Make the account `name` through the panel, as a user does: the
/// button, the three fields, "Skapa konto".
fn register(shell: &mut Shell, name: &str) {
    shell.toggle_panel();
    let parts = shell.layout().panel_parts;
    click_at(shell, parts.fields[0]);
    shell.text_input(HOST);
    assert!(shell.key(key::TAB, true, 0, false));
    shell.text_input(name);
    assert!(shell.key(key::TAB, true, 0, false));
    shell.text_input(PASSWORD);
    click_at(shell, parts.register);
    until(shell, "the new account", |s| s.who().is_some());
    assert!(
        shell.layout().panel.is_none(),
        "the panel has done its work"
    );
}

/// Everything the page has logged, without the log's own prefix.
fn lines(shell: &Shell, tab: u32) -> Vec<String> {
    shell
        .tab_logs(tab)
        .iter()
        .filter_map(|l| l.strip_prefix("[module info] ").map(str::to_string))
        .collect()
}

/// What the page has logged since `seen`.
fn said(shell: &Shell, tab: u32, seen: &mut usize) -> Vec<String> {
    let lines = lines(shell, tab);
    let new = lines[*seen..].to_vec();
    *seen = lines.len();
    new
}

/// What the page has logged since `seen`, once that is at least `n`
/// lines: an answer that the wallet's thread makes comes when it comes.
fn said_at_least(shell: &mut Shell, tab: u32, seen: &mut usize, n: usize) -> Vec<String> {
    let want = *seen + n;
    until(shell, "the page to be told", |s| {
        lines(s, tab).len() >= want
    });
    pump(shell);
    said(shell, tab, seen)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn returned(code: i32) -> String {
    format!("s{}", hex(&code.to_le_bytes()))
}

fn two(tag: char, a: i32, b: i32) -> String {
    format!("{tag}{}{}", hex(&a.to_le_bytes()), hex(&b.to_le_bytes()))
}

fn answer(shell: &mut Shell, allow: bool) {
    shell.advance_clock(DIALOG_ARM_MS);
    shell.frame();
    let layout = shell.layout().clone();
    let r = if allow { layout.allow } else { layout.deny };
    click_at(shell, r.expect("a question is shown"));
    pump(shell);
}

/// SPEC-G.2.1, SPEC-G.2.4, SPEC-G.2.5: nothing is asked when a page
/// loads. At the page's first request the user is asked, in the shell's
/// own surface, with the site's name and what it is told; a yes is told
/// the page with `CAPABILITY` 7 and then comes the assertion, which a
/// server takes for the origin the shell fetched the page from and for
/// no other. The answer is kept for the origin: another tab of it is not
/// asked, and a page of another origin is.
#[test]
fn spec_g_2_1_the_user_is_asked_at_the_first_request_and_the_answer_is_the_origins() {
    let dir = scratch("asked");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("spel.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    assert_eq!(shell.question(), None, "nothing is asked at the load");
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    let mut seen = 0;

    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    let question = shell.question().expect("the user is asked");
    assert!(
        question.contains("spel.example") && question.contains("ada") && question.contains(HOST),
        "{question}"
    );
    assert!(
        question.contains("kontonummer"),
        "what the site is told: {question}"
    );
    // The question is the shell's: in its own row, and armed late.
    shell.frame();
    let allow = shell.layout().allow.unwrap();
    click_at(&mut shell, allow);
    pump(&mut shell);
    assert!(shell.question().is_some(), "a click right away is no yes");
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);

    answer(&mut shell, true);
    assert_eq!(shell.question(), None);
    assert_eq!(shell.tab_badges(tab), [("identity", true)]);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [two('c', 7, 1), two('a', 1, 0)], "{lines:?}");
    let assertion = unhex(lines[2].strip_prefix('v').expect("the assertion"));
    let trusted = world.trusted();
    let who = vy_id::verify_assertion(&assertion, "vy://spel.example", QUESTION, NOW, &trusted)
        .expect("a server takes it for the page's origin");
    assert_eq!(who.name, "ada");
    assert_eq!(Some(who.uid), shell.who().map(|w| w.account));
    assert!(
        vy_id::verify_assertion(&assertion, "vy://annan.example", QUESTION, NOW, &trusted).is_err()
    );

    // Granted: the next request needs no question.
    press_in_page(&mut shell);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [returned(2), two('a', 2, 0)], "{lines:?}");
    assert_eq!(shell.question(), None);

    // Another tab of the same origin starts with it.
    let again = shell.open_tab_loaded(page_at("spel.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_badges(again), [("identity", true)]);
    let mut seen_again = 0;
    press_in_page(&mut shell);
    let lines = said_at_least(&mut shell, again, &mut seen_again, 3);
    assert_eq!(lines[..2], [returned(1), two('a', 1, 0)], "{lines:?}");
    assert_eq!(shell.question(), None);

    // A page of another origin is asked, and its assertion is its own.
    let other = shell.open_tab_loaded(page_at("annan.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_badges(other), [("identity", false)]);
    let mut seen_other = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, other, &mut seen_other), [returned(1)]);
    assert!(shell
        .question()
        .is_some_and(|q| q.contains("annan.example")));
    answer(&mut shell, true);
    let lines = said_at_least(&mut shell, other, &mut seen_other, 3);
    let theirs = unhex(lines[2].strip_prefix('v').expect("the assertion"));
    assert!(
        vy_id::verify_assertion(&theirs, "vy://annan.example", QUESTION, NOW, &trusted).is_ok()
    );
    assert!(
        vy_id::verify_assertion(&theirs, "vy://spel.example", QUESTION, NOW, &trusted).is_err()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.5: the main process decides, and takes nothing a tab process
/// says for granted. A request for a page whose manifest does not ask
/// for `identity` is answered no. A request that comes with no press the
/// shell itself delivered, or from a tab that is not the one shown, or
/// in a window without the focus, raises no question: nobody is asked,
/// the answer is no, and nothing is kept. A press is one the user made
/// and the page was given as that event: not a key the window system
/// made up, and not a Tab. After such a press a request is a request,
/// whoever made it: the user is asked, once (that a press is good for
/// one question is the runtime's to show, review 0068:2).
#[test]
fn spec_g_2_5_the_main_process_decides_and_asks_only_after_its_own_press() {
    let dir = scratch("decides");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let forge = |shell: &mut Shell, tab: u32, id: i32| {
        let generation = shell.tab_generation(tab);
        shell.handle(Incoming::Tab(
            tab,
            generation,
            Inbound::Message(ToShell::IdRequest {
                id,
                challenge: QUESTION.to_vec(),
            }),
        ));
        pump(shell);
    };
    let denied = |shell: &Shell, tab: u32| {
        shell
            .tab_logs(tab)
            .iter()
            .filter(|l| l.contains("E_DENIED (") && l.starts_with("[host] id_sign"))
            .count()
    };

    // A page that does not ask for `identity`.
    let plain = shell.open_tab_loaded(page_at("utan.example", false));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_badges(plain), [] as [(&str, bool); 0]);
    let mut seen = 0;
    press_in_page(&mut shell);
    assert_eq!(
        said(&shell, plain, &mut seen),
        [returned(E_DENIED)],
        "its own runtime says no"
    );
    forge(&mut shell, plain, 1);
    assert_eq!(shell.question(), None);
    assert_eq!(denied(&shell, plain), 1, "and so does the main process");
    shell.close_tab(plain);

    // A page that may ask, and a tab process that asks without a press.
    let tab = shell.open_tab_loaded(page_at("spel.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    forge(&mut shell, tab, 1);
    assert_eq!(shell.question(), None, "no press: nobody is asked");
    assert_eq!(denied(&shell, tab), 1);
    // A press in a window without the focus.
    let mut seen = 0;
    shell.set_focused(false);
    press_in_page(&mut shell);
    assert_eq!(
        shell.question(),
        None,
        "a window without the focus asks nothing"
    );
    said(&shell, tab, &mut seen);
    shell.set_focused(true);
    // A press, but too long ago.
    shell.advance_clock(vy_runtime::GESTURE_WINDOW_MS + 1);
    forge(&mut shell, tab, 7);
    assert_eq!(shell.question(), None, "the press is over a second old");
    // A key the window system made up when the window got the focus,
    // and a Tab, which is never a press (SPEC-G.2.2): not when the host
    // takes it (SPEC-10.3.1), and not when the page is given it while
    // the mouse is locked (SPEC-E.2.6; granskning 0076, fynd 1, and its
    // test `review_0076_a_tab_under_the_lock_reaches_the_page_and_is_no_press`).
    shell.key_synthetic(0x04, true, 0);
    forge(&mut shell, tab, 8);
    assert_eq!(shell.question(), None, "a made-up key is no press");
    shell.key_synthetic(0x04, false, 0);
    shell.key(key::TAB, true, 0, false);
    shell.key(key::TAB, false, 0, false);
    forge(&mut shell, tab, 9);
    assert_eq!(shell.question(), None, "a Tab is no press");
    assert_eq!(denied(&shell, tab), 5);

    // A key the user pressed in the page: the user is asked.
    shell.key(0x04, true, 0, false);
    shell.key(0x04, false, 0, false);
    forge(&mut shell, tab, 10);
    let question = shell.question().expect("asked after the user's press");
    assert!(question.contains("spel.example"), "{question}");
    // While the user is asked, a second request is nobody's to make,
    // and after a no neither is any.
    forge(&mut shell, tab, 11);
    assert_eq!(denied(&shell, tab), 6);
    assert_eq!(shell.question().as_deref(), Some(question.as_str()));
    answer(&mut shell, false);
    assert_eq!(shell.question(), None);
    shell.key(0x04, true, 0, false);
    shell.key(0x04, false, 0, false);
    forge(&mut shell, tab, 12);
    assert_eq!(shell.question(), None, "a no is kept");
    assert_eq!(denied(&shell, tab), 7);

    // The tab is not the one shown.
    let front = shell.open_tab_loaded(page_at("fram.example", false));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    let other = shell.open_tab_loaded(page_at("bakom.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.switch_tab(false);
    assert!(shell.active_tab() == Some(front));
    press_in_page(&mut shell);
    forge(&mut shell, other, 1);
    assert_eq!(shell.question(), None);
    assert_eq!(denied(&shell, other), 1);
    // Nothing was kept of any of it, and no page was told who.
    for id in [tab, other] {
        assert_eq!(shell.tab_badges(id), [("identity", false)]);
    }
    assert!(lines(&shell, tab)
        .iter()
        .all(|l| !l.starts_with('c') && !l.starts_with('v')));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.5: the user is asked one thing at a time. A request that
/// comes while another question about the page waits for its answer
/// raises none of its own: it is answered no, and nothing is kept, so
/// that the page may ask again when the user has answered the first.
#[test]
fn spec_g_2_5_nothing_is_asked_while_another_question_waits() {
    let dir = scratch("waits");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_with(
        "spel.example",
        r#", "capabilities": {"identity": {}, "clipboard": {}}"#,
    ));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let first = shell.question().expect("the question of the load");
    assert!(first.contains("clipboard"), "{first}");
    let mut seen = 0;
    press_in_page(&mut shell);
    assert_eq!(
        said(&shell, tab, &mut seen),
        [returned(1), two('a', 1, E_DENIED)]
    );
    assert_eq!(shell.question().as_deref(), Some(first.as_str()));
    answer(&mut shell, false);
    assert_eq!(shell.question(), None);
    // Not kept: with nothing else waiting, the page's next request is
    // the user's to answer.
    press_in_page(&mut shell);
    assert_eq!(
        said(&shell, tab, &mut seen),
        [two('c', 3, 0), returned(2)],
        "the no to the clipboard, and a request that waits"
    );
    assert!(shell.question().is_some_and(|q| q.contains("ada")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.1, SPEC-G.2.3: the question is put also when nobody is
/// logged in to the client, and can then be answered with a no, or with
/// a login and then the question about the page: logging in is not
/// saying yes. A no is `E_DENIED` and is kept: the page's next `id_sign`
/// is refused and the user is not asked again, in this page or a new one
/// of the origin. It is kept the same whoever gives it, so a page sees
/// the same after the no of somebody with an identity and of somebody
/// without (review 0068:1). Closing the login is no answer: the question
/// stays. No answer tells the page that `identity` was taken back, for
/// it never had it.
#[test]
fn spec_g_2_1_a_no_is_anybodys_and_a_login_is_not_a_yes() {
    let dir = scratch("no");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);

    // Nobody is logged in, and the user says no.
    let first = shell.open_tab_loaded(page_at("annan.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen_first = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, first, &mut seen_first), [returned(1)]);
    let question = shell.question().expect("asked, with nobody logged in");
    assert!(
        question.contains("annan.example") && question.contains("inte inloggad"),
        "{question}"
    );
    shell.frame();
    assert!(shell.layout().panel.is_none(), "no login opens by itself");
    answer(&mut shell, false);
    let with_nobody = said(&shell, first, &mut seen_first);
    assert_eq!(with_nobody, [two('a', 1, E_DENIED)]);
    press_in_page(&mut shell);
    press_in_page(&mut shell);
    let after_nobodys_no = said(&shell, first, &mut seen_first);
    assert_eq!(after_nobodys_no, [returned(E_DENIED), returned(E_DENIED)]);
    assert_eq!(shell.question(), None, "kept: nobody is asked again");
    shell.close_tab(first);

    // Nobody is logged in, and the user chooses to log in.
    let tab = shell.open_tab_loaded(page_at("spel.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    assert!(shell
        .question()
        .is_some_and(|q| q.contains("inte inloggad")));
    answer(&mut shell, true);
    shell.frame();
    assert!(
        shell.layout().panel.is_some(),
        "\"Logga in\" opens the login"
    );
    assert!(shell.question().is_some(), "and the question stays");
    assert!(
        shell.key(key::ESCAPE, true, 0, false),
        "Escape is the panel's"
    );
    pump(&mut shell);
    assert!(shell.layout().panel.is_none());
    assert!(shell.question().is_some(), "closing the login is no answer");
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);
    // While it waits the page can ask nothing more.
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(E_RATE)]);
    answer(&mut shell, true);
    shell.frame();
    let parts = shell.layout().panel_parts;
    assert!(shell.layout().panel.is_some());
    // This time the user makes an account, and is then asked about the
    // page.
    click_at(&mut shell, parts.fields[0]);
    // The page's own host is filled in as the service; this test's
    // service is another.
    assert!(shell.key(vy_shell::shell::hid::A, true, vy_abi::modifier::CTRL, false));
    shell.text_input(HOST);
    assert!(shell.key(key::TAB, true, 0, false));
    shell.text_input("ada");
    assert!(shell.key(key::TAB, true, 0, false));
    shell.text_input(PASSWORD);
    // Enter logs in, and there is no such account: the panel stays and
    // says why, and the page is told nothing yet.
    assert!(shell.key(key::ENTER, true, 0, false));
    until(&mut shell, "the service's no", |s| {
        s.panel_note().is_some_and(|n| !n.is_empty())
    });
    assert_eq!(shell.panel_note(), Some("Fel namn eller lösenord."));
    assert!(shell.who().is_none());
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);
    // The password field is empty again: typed anew, and the account made.
    click_at(&mut shell, parts.fields[2]);
    shell.text_input(PASSWORD);
    click_at(&mut shell, parts.register);
    until(&mut shell, "the new account", |s| s.who().is_some());
    pump(&mut shell);
    assert!(shell.layout().panel.is_none());
    let question = shell.question().expect("asked about the page now");
    assert!(
        question.contains("spel.example") && question.contains("ada"),
        "{question}"
    );
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    // A new question, armed anew: the click that made the account, or
    // one right after it, is no yes to the page.
    shell.frame();
    let allow = shell.layout().allow.unwrap();
    click_at(&mut shell, allow);
    pump(&mut shell);
    assert!(shell.question().is_some(), "a click right away is no yes");

    answer(&mut shell, false);
    assert_eq!(shell.question(), None);
    assert_eq!(
        said(&shell, tab, &mut seen),
        with_nobody,
        "the no of somebody with an identity, as the page sees it"
    );
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    press_in_page(&mut shell);
    press_in_page(&mut shell);
    assert_eq!(
        said(&shell, tab, &mut seen),
        after_nobodys_no,
        "kept, and the same as after the no of nobody"
    );
    assert_eq!(shell.question(), None);
    let again = shell.open_tab_loaded(page_at("spel.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen_again = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, again, &mut seen_again), [returned(E_DENIED)]);
    // The no that was given with nobody logged in holds for whoever is.
    let back = shell.open_tab_loaded(page_at("annan.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen_back = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, back, &mut seen_back), [returned(E_DENIED)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.6, SPEC-9.5.5: while a page has `identity` the shell's own
/// surface says so, and a click there takes it back: the page is told
/// `CAPABILITY` 7 with 0, the yes is forgotten, and the page is asked
/// about as the first time. The badge says what the page has and gives
/// nothing itself: a click on it where the page has nothing puts the
/// question, also over a no that was kept (review 0068:3). Logging out
/// of the client takes `identity` back from every page and forgets
/// every yes: whoever logs in after is asked again.
#[test]
fn spec_g_2_6_taken_back_at_the_badge_and_by_logging_out() {
    let dir = scratch("back");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("spel.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen = 0;
    press_in_page(&mut shell);
    answer(&mut shell, true);
    said_at_least(&mut shell, tab, &mut seen, 4);
    let badge = |shell: &mut Shell| {
        shell.frame();
        let r = shell.layout().badges[0].1;
        click_at(shell, r);
        pump(shell);
    };

    // Taken back: told, and asked about as the first time.
    badge(&mut shell);
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    assert_eq!(said(&shell, tab, &mut seen), [two('c', 7, 0)]);
    assert_eq!(shell.question(), None);
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(2)]);
    assert!(shell.question().is_some_and(|q| q.contains("ada")));
    answer(&mut shell, false);
    assert_eq!(said(&shell, tab, &mut seen), [two('a', 2, E_DENIED)]);
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(E_DENIED)]);

    // The badge over a no that was kept: the question, from the client,
    // and nothing given by the click itself.
    badge(&mut shell);
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    assert!(shell.question().is_some_and(|q| q.contains("ada")));
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);
    answer(&mut shell, true);
    assert_eq!(shell.tab_badges(tab), [("identity", true)]);
    assert_eq!(
        said(&shell, tab, &mut seen),
        [two('c', 7, 1)],
        "told, and no assertion nobody asked for"
    );
    press_in_page(&mut shell);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [returned(3), two('a', 3, 0)], "{lines:?}");

    // Logged out, through the panel.
    shell.toggle_panel();
    shell.frame();
    let logout = shell.layout().panel_parts.logout;
    click_at(&mut shell, logout);
    until(&mut shell, "the logout", |s| s.who().is_none());
    pump(&mut shell);
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    assert_eq!(said(&shell, tab, &mut seen), [two('c', 7, 0)]);
    assert!(!dir.join("identity").exists(), "nothing is kept on disk");
    // Who the user is is asked anew, and so is the page: the yes went
    // with the logout.
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(4)]);
    assert!(shell
        .question()
        .is_some_and(|q| q.contains("inte inloggad")));
    answer(&mut shell, true);
    shell.frame();
    let parts = shell.layout().panel_parts;
    click_at(&mut shell, parts.fields[1]);
    shell.text_input("ada");
    assert!(shell.key(key::TAB, true, 0, false));
    shell.text_input(PASSWORD);
    assert!(shell.key(key::ENTER, true, 0, false));
    until(&mut shell, "the login", |s| s.who().is_some());
    pump(&mut shell);
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    assert!(
        shell.question().is_some_and(|q| q.contains("ada")),
        "logged in again, and asked again"
    );
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.5, SPEC-9.5.5: a password is typed in the shell's own surface
/// and nowhere else. While the login form is open, no key, no text and
/// no press reaches the page; the panel lies over the shell's own rows, opaque, and
/// a press on it is not the page's; and what is drawn of the password
/// is a dot for each character.
#[test]
fn spec_g_2_5_what_is_typed_in_the_panel_never_reaches_a_page() {
    let dir = scratch("typed");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    let tab = shell.open_tab_loaded(page_at("spel.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen = 0;
    // The page hears a key and a text when it has them.
    shell.key(0x04, true, 0, false);
    shell.key(0x04, false, 0, false);
    shell.text_input("a");
    pump(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), ["k", "t"]);

    shell.toggle_panel();
    shell.frame();
    let layout = shell.layout().clone();
    let panel = layout.panel.expect("the login form");
    assert!(panel.bottom() <= layout.page.y, "in the shell's own rows");
    let parts = layout.panel_parts;
    click_at(&mut shell, parts.fields[2]);
    for c in PASSWORD.chars() {
        shell.key(0x04, true, 0, false);
        shell.text_input(&c.to_string());
        shell.key(0x04, false, 0, false);
    }
    // A press on the panel is the shell's.
    click_at(
        &mut shell,
        Rect::new(panel.x + 4.0, panel.y + 4.0, 2.0, 2.0),
    );
    pump(&mut shell);
    assert_eq!(
        said(&shell, tab, &mut seen),
        [] as [String; 0],
        "nothing of it reached the page"
    );
    // Opaque, where the page would be.
    let frame = shell.frame().clone();
    let at = |x: f32, y: f32| frame.pixel(x as u32, y as u32).unwrap();
    assert_eq!(at(panel.x + 6.0, panel.y + 6.0)[3], 0xFF);
    assert_ne!(
        at(panel.x + 6.0, panel.y + 6.0),
        at(layout.page.x + 6.0, layout.page.bottom() - 6.0),
        "the panel's own ground, not the page's"
    );
    // While the form is open the page gets no press and no key, also
    // after a press where the page shows: the form covers a corner of
    // the page and the page draws the rest (review 0069:1, 0069:2). A
    // click in the form beside its fields leaves the keys with the
    // field that had them.
    press_in_page(&mut shell);
    click_at(
        &mut shell,
        Rect::new(parts.fields[2].x + 4.0, parts.fields[2].y - 10.0, 2.0, 2.0),
    );
    shell.key(0x04, true, 0, false);
    shell.text_input("a");
    shell.key(0x04, false, 0, false);
    pump(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);
    assert_eq!(shell.question(), None, "and so the page asked nothing");
    shell.frame();
    assert_eq!(shell.layout().panel, Some(panel), "the same panel");
    // Closed, the page has its keys and its presses again.
    shell.close_panel();
    shell.key(0x04, true, 0, false);
    shell.text_input("a");
    shell.key(0x04, false, 0, false);
    pump(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), ["k", "t"]);
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.7: a page whose publisher DNS does not confirm, signed by
/// the key its origin serves, is asked about as any page is, and the
/// question says that the publisher is not confirmed. The answer is
/// kept for the origin and that key together: the same origin under
/// another key is asked again. A page restricted for any other reason
/// is never asked about and never told who the user is.
#[test]
fn spec_g_2_7_an_unconfirmed_publisher_is_said_in_the_question() {
    let dir = scratch("unconfirmed");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let unconfirmed = |key: &str| {
        let mut page = page_at("spel.example", true);
        page.trusted = false;
        page.restriction = Some(vy_proto::Restriction::DnsNoRecord {
            name: "_vy.spel.example".into(),
        });
        page.unconfirmed = Some(key.to_string());
        for (name, grant) in &mut page.verdicts {
            *grant = if *name == "identity" {
                Grant::Ask
            } else {
                Grant::Denied
            };
        }
        page
    };
    let key_a = "a".repeat(64);
    let tab = shell.open_tab_loaded(unconfirmed(&key_a));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    let question = shell.question().expect("asked");
    assert!(question.contains("Obekräftad utgivare"), "{question}");
    answer(&mut shell, true);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [two('c', 7, 1), two('a', 1, 0)], "{lines:?}");

    // Another key at the same origin: asked again.
    let other = shell.open_tab_loaded(unconfirmed(&"b".repeat(64)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_badges(other), [("identity", false)]);
    let mut seen_other = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, other, &mut seen_other), [returned(1)]);
    assert!(shell.question().is_some_and(|q| q.contains("bekräftad")));
    answer(&mut shell, false);

    // Restricted for another reason: nothing, whatever is on file.
    let mut stranger = page_at("spel.example", true);
    stranger.trusted = false;
    stranger.restriction = Some(vy_proto::Restriction::DnsMismatch {
        name: "_vy.spel.example".into(),
    });
    for (_, grant) in &mut stranger.verdicts {
        *grant = Grant::Denied;
    }
    let restricted = shell.open_tab_loaded(stranger);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen_restricted = 0;
    press_in_page(&mut shell);
    assert_eq!(
        said(&shell, restricted, &mut seen_restricted),
        [returned(E_DENIED)]
    );
    assert_eq!(shell.question(), None);
    let _ = E_GESTURE;
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-11.3.8, SPEC-G.2.5: a yes counts only when the question has been
/// in sight for a moment and the pointer is not where it stood when the
/// question came. The question lies over the shell's own row, so what
/// the user was about to click is under it: a click that was on its way
/// there, however late it lands, is no yes; a click after the pointer
/// has been moved to "Tillåt" is. A no counts at once.
#[test]
fn spec_11_3_8_a_click_where_the_pointer_stood_is_no_yes() {
    let dir = scratch("stood");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("spel.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    shell.frame();
    let allow = shell.layout().allow.expect("the question");
    let (x, y) = (allow.x + allow.w / 2.0, allow.y + allow.h / 2.0);
    let press = |shell: &mut Shell| {
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        pump(shell);
    };
    // Too soon, though the pointer has moved there.
    shell.pointer_move(x, y);
    press(&mut shell);
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    // The user types an address, which puts the question out of sight,
    // and moves the pointer meanwhile; Escape brings the question back,
    // with "Tillåt" under a pointer that then stays where it is.
    shell.key(hid::L, true, modifier::CTRL, false);
    shell.key(hid::L, false, modifier::CTRL, false);
    shell.frame();
    assert_eq!(shell.layout().allow, None, "out of sight");
    shell.pointer_move(x, y);
    shell.key(key::ESCAPE, true, 0, false);
    shell.key(key::ESCAPE, false, 0, false);
    shell.frame();
    assert_eq!(shell.layout().allow, Some(allow), "back in sight");
    shell.advance_clock(10 * DIALOG_ARM_MS);
    press(&mut shell);
    assert_eq!(
        (shell.tab_badges(tab), shell.question().is_some()),
        (vec![("identity", false)], true),
        "a late click where the pointer stood when the question came"
    );
    // Moved, the same click is a yes.
    shell.pointer_move(x + 6.0, y);
    press(&mut shell);
    assert_eq!(shell.tab_badges(tab), [("identity", true)]);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
