//! Granskning 0116 (docs/reviews/0116-brev-steg-2.md): the window's part
//! of `msg_copy` (SPEC-K.2.11, SPEC-K.2.13) and of its marker and
//! questions (SPEC-11.3.13). A shell whose tabs are
//! threads, a wallet over an ID service in this process, and the page of
//! `brev_shell_tests` under a manifest of ABI 1.8 with `messaging`
//! {sealed: true}. A request a tab process sends is forged where the test
//! needs one that the page's own runtime would not send: a tab process
//! that has been taken over can send anything (hotanalysen, punkt 8).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use vy_abi::{button, key, modifier, msg};
use vy_id::keep::Keep;
use vy_id::wallet::world::{World, HOST, PASSWORD};
use vy_id::wallet::{BrevAsk, Done, Wallet, Zeroizing};
use vy_manifest::{Draft, SigningKey};
use vy_runtime::MsgKind;
use vy_shell::chrome::Rect;
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::LoadedPage;
use vy_shell::process::Inbound;
use vy_shell::shell::{Incoming, Shell, DIALOG_ARM_MS};

const TIMEOUT: Duration = Duration::from_secs(60);
const CHALLENGE: &[u8] = b"challenge-of-the-relay";
pub(crate) const ORIGIN: &str = "vy://brev.example";
/// Bosse's letter. Hexadecimal, so that the page, which takes what it is
/// given as text for hexadecimal, calls no import with it: byte 0xFF and
/// "hemlig kod 4711".
pub(crate) const LETTER: &str = "ff68656d6c6967206b6f642034373131";
/// USB HID V, as Ctrl+V.
pub(crate) const V: i32 = 0x19;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-review-0116-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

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

pub(crate) fn pump(shell: &mut Shell) {
    for _ in 0..4 {
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
        std::thread::sleep(Duration::from_millis(15));
        shell.drain();
    }
}

pub(crate) fn click_at(shell: &mut Shell, r: Rect) {
    shell.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
}

pub(crate) fn press_in_page(shell: &mut Shell) {
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.bottom() - 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    pump(shell);
}

pub(crate) fn lines(shell: &Shell, tab: u32) -> Vec<String> {
    shell
        .tab_logs(tab)
        .iter()
        .filter_map(|l| l.strip_prefix("[module info] ").map(str::to_string))
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

pub(crate) fn answer_yes(shell: &mut Shell) {
    shell.advance_clock(DIALOG_ARM_MS);
    shell.frame();
    let r = shell.layout().allow.expect("a question is shown");
    click_at(shell, r);
    pump(shell);
}

pub(crate) fn answer_no(shell: &mut Shell) {
    shell.frame();
    let r = shell.layout().deny.expect("a question is shown");
    click_at(shell, r);
    pump(shell);
}

/// A request from the tab process, as a taken-over one could send it.
fn forge(shell: &mut Shell, tab: u32, id: i32, kind: MsgKind, bytes: Vec<u8>) {
    let generation = shell.tab_generation(tab);
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Message(ToShell::MsgRequest {
            id,
            kind: kind.code(),
            bytes,
        }),
    ));
    pump(shell);
}

/// `msg_copy` of the instance's first handle, as a tab process sends it:
/// id 0 and the handle.
pub(crate) fn copy_first(shell: &mut Shell, tab: u32) {
    forge(shell, tab, 0, MsgKind::Copy, 1i32.to_le_bytes().to_vec());
}

/// A press in the page, `msg_copy` on it, and the user's yes in the row.
pub(crate) fn copied(shell: &mut Shell, tab: u32) {
    // On a slow machine more than the gesture's second may go between the
    // press and the request: it is then pressed again, as a user would.
    for _ in 0..5 {
        press_in_page(shell);
        copy_first(shell, tab);
        shell.frame();
        if shell.layout().allow.is_some() {
            break;
        }
    }
    answer_yes(shell);
    assert_eq!(shell.clipboard_text().as_deref(), Some(LETTER), "copied");
}

/// Bosse's wallet, logged in, and what it answers.
fn bosse(world: &World, dir: &Path) -> (Wallet, Receiver<Done>) {
    let (said, heard) = channel();
    let keep = Keep::at(dir.join("bosse").join("identity"));
    let mut wallet = Wallet::start(keep, world.connect(), world.clock(), move |d| {
        let _ = said.send(d);
    });
    let next = |w: &mut Wallet, heard: &Receiver<Done>| {
        let done = heard.recv_timeout(TIMEOUT).expect("the wallet answers");
        w.heard(&done);
        done
    };
    next(&mut wallet, &heard);
    wallet.enter(true, HOST, "bosse", PASSWORD.to_string());
    assert!(matches!(next(&mut wallet, &heard), Done::Who(Some(_))));
    (wallet, heard)
}

fn brev(w: &mut Wallet, heard: &Receiver<Done>, ticket: u64, ask: BrevAsk) -> Vec<u8> {
    assert!(w.brev(ticket, ORIGIN, ask));
    let done = heard.recv_timeout(TIMEOUT).expect("the wallet answers");
    w.heard(&done);
    match done {
        Done::Brev { ticket: t, answer } if t == ticket => answer.expect("an answer"),
        other => panic!("{other:?}"),
    }
}

/// Ada's shell with the sealed page at `vy://brev.example`, `messaging`
/// granted and her device published, and Bosse's letter held by the
/// window under the instance's first handle, 1.
pub(crate) fn holding_a_letter(tag: &str) -> (Shell, u32, PathBuf) {
    holding(tag, crate::brev_shell_tests::letter_wasm())
}

/// [`holding_a_letter`] with the page `wasm`, which takes what it is given
/// as text as the page of `brev_shell_tests` does.
pub(crate) fn holding(tag: &str, wasm: Vec<u8>) -> (Shell, u32, PathBuf) {
    let dir = scratch(tag);
    let world = World::new();
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    shell.start_wallet(
        Keep::at(dir.join("identity")),
        world.connect(),
        world.clock(),
    );
    until(&mut shell, "the wallet", |s| s.wallet_known());
    shell.set_focused(true);
    shell.toggle_panel();
    let parts = shell.layout().panel_parts;
    click_at(&mut shell, parts.fields[0]);
    shell.text_input(HOST);
    assert!(shell.key(key::TAB, true, 0, false));
    shell.text_input("ada");
    assert!(shell.key(key::TAB, true, 0, false));
    shell.text_input(PASSWORD);
    click_at(&mut shell, parts.register);
    until(&mut shell, "the new account", |s| s.who().is_some());

    let draft = Draft::from_json(
        r#"{"abi": "1.8", "name": "Brev", "summary": "s", "lang": "sv", "memory_max": 32, "published": "2026-12-16", "capabilities": {"messaging": {"sealed": true}}}"#,
    )
    .unwrap();
    let mut manifest = draft.finish(&wasm, &[]);
    let key = SigningKey::from_seed(&[4; 32]);
    manifest.sign(&key);
    let trust = manifest.verify(&key.public()).expect("signed by the key");
    let verdicts = manifest.capabilities.default_grants(Some(&trust), |_| true);
    let tab = shell.open_tab_loaded(LoadedPage {
        display: format!("{ORIGIN}/"),
        origin: Some(ORIGIN.to_string()),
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
    });
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    press_in_page(&mut shell);
    let mut publish = vec![1, msg::OP_PUBLISH];
    publish.extend_from_slice(CHALLENGE);
    shell.text_input(&hex(&publish));
    pump(&mut shell);
    answer_yes(&mut shell);
    until(&mut shell, "the publication", |s| {
        lines(s, tab).iter().any(|l| l.starts_with('v'))
    });
    let publication = lines(&shell, tab)
        .iter()
        .find_map(|l| l.strip_prefix('v').map(unhex))
        .unwrap();
    let ada = vy_brev::verify_publication(&publication, ORIGIN, CHALLENGE)
        .unwrap()
        .bundle();

    let (mut bosse, heard) = bosse(&world, &dir);
    brev(
        &mut bosse,
        &heard,
        1,
        BrevAsk::Device {
            op: msg::OP_PUBLISH,
            challenge: CHALLENGE.to_vec(),
        },
    );
    let sealed = brev(
        &mut bosse,
        &heard,
        2,
        BrevAsk::Seal {
            to: msg::TO_BUNDLE,
            recipient: ada,
            art: msg::ART_TEXT,
            text: Zeroizing::new(LETTER.as_bytes().to_vec()),
            approved: true,
        },
    );
    // `msg_hold` with Bosse's envelope, as the page would ask: the window
    // opens it and keeps the text under the instance's first handle.
    forge(&mut shell, tab, 100, MsgKind::Hold, sealed[32..].to_vec());
    pump(&mut shell);
    assert_eq!(shell.question(), None);
    (shell, tab, dir)
}

/// Fynd 1: SPEC-K.2.13 has the window's process try SPEC-K.2.11 itself,
/// and `msg_copy` needs an unused press within 1 s. A request for a copy
/// that no press of the user's came before puts nothing in the system's
/// clipboard and asks nothing; after the user's press and yes the letter
/// is there.
#[test]
fn a_copy_without_a_gesture_leaves_the_clipboard_as_it_was() {
    let (mut shell, tab, dir) = holding_a_letter("copy");
    shell.advance_clock(5_000);
    shell.set_clipboard_text("något annat");
    copy_first(&mut shell, tab);
    assert_eq!(
        shell.clipboard_text().as_deref(),
        Some("något annat"),
        "a letter's text in the clipboard with no gesture"
    );
    assert_eq!(shell.question(), None);
    copied(&mut shell, tab);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-K.2.11, SPEC-11.3.13, beslut 37 (granskning 0116, fynd 2): the
/// client asks in its row each time, naming the site and that other
/// programs can read the clipboard. A no leaves the clipboard as it was;
/// the press is used, so the page cannot ask again on it; and the page
/// learns nothing of the answer, no or yes.
#[test]
fn a_copy_the_user_says_no_to_leaves_the_clipboard_and_tells_the_page_nothing() {
    let (mut shell, tab, dir) = holding_a_letter("copy-no");
    shell.set_clipboard_text("något annat");
    let said = lines(&shell, tab).len();
    press_in_page(&mut shell);
    copy_first(&mut shell, tab);
    let question = shell.question().expect("the client asks");
    assert!(
        question.contains("brev.example") && question.contains("urklippet"),
        "{question}"
    );
    answer_no(&mut shell);
    assert_eq!(shell.question(), None);
    assert_eq!(shell.clipboard_text().as_deref(), Some("något annat"));
    copy_first(&mut shell, tab);
    assert_eq!(shell.question(), None, "asked again on a used press");
    copied(&mut shell, tab);
    assert_eq!(lines(&shell, tab).len(), said, "the page was told");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fynd 2: hotanalysen, punkt 4, says a sealed page cannot read back what
/// `msg_copy` put in the clipboard. It can: after a press anywhere in the
/// page it copies a letter, and the next Ctrl+V the user makes in the
/// page outside the client's boxes gives it the text as `TEXT_INPUT`
/// (SPEC-8.2.4). The page here logs a line for each text it gets.
#[test]
fn a_copied_letter_does_not_reach_the_page_by_a_paste() {
    let (mut shell, tab, dir) = holding_a_letter("paste");
    copied(&mut shell, tab);
    let before = lines(&shell, tab).len();
    shell.key(V, true, modifier::CTRL, false);
    shell.key(V, false, modifier::CTRL, false);
    pump(&mut shell);
    let after = lines(&shell, tab);
    assert!(
        after[before..].is_empty(),
        "the page was given the letter's text: {:?}",
        &after[before..]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fynd 1, after the fix: what the window system makes up (a key it
/// sends when the window gets the focus back with a key held) is no
/// gesture of the user's, and neither is anything long past; the
/// window's own clock decides, not the tab's.
#[test]
fn a_key_the_window_system_made_up_is_no_gesture_for_a_copy() {
    let (mut shell, tab, dir) = holding_a_letter("made-up");
    shell.advance_clock(5_000);
    shell.set_clipboard_text("något annat");
    shell.key_synthetic(V, true, 0);
    shell.key_synthetic(V, false, 0);
    pump(&mut shell);
    copy_first(&mut shell, tab);
    assert_eq!(shell.clipboard_text().as_deref(), Some("något annat"));
    assert!(
        shell
            .tab_logs(tab)
            .iter()
            .any(|l| l.contains("msg_copy: refused by the main process")),
        "the refusal is said in the tab's log"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fynd 2, after the fix: only the letter the client copied is held
/// back. Another text in the clipboard is pasted into the page as ever
/// (SPEC-8.2.4), and so is the letter's text once the user has put
/// something else in the clipboard.
#[test]
fn other_text_is_pasted_into_the_page_as_ever() {
    let (mut shell, tab, dir) = holding_a_letter("other");
    copied(&mut shell, tab);
    shell.set_clipboard_text("ab12");
    let before = lines(&shell, tab).len();
    shell.key(V, true, modifier::CTRL, false);
    shell.key(V, false, modifier::CTRL, false);
    pump(&mut shell);
    // The page says a line for each text it is given.
    assert!(
        lines(&shell, tab).len() > before,
        "the pasted text did not reach the page"
    );
    // With `\r\n` for `\n`, as a clipboard may give it back, the letter
    // is still the one the client copied.
    shell.set_clipboard_text(&format!("{LETTER}\r"));
    let before = lines(&shell, tab).len();
    shell.key(V, true, modifier::CTRL, false);
    shell.key(V, false, modifier::CTRL, false);
    pump(&mut shell);
    assert_eq!(
        lines(&shell, tab).len(),
        before,
        "the letter came back with a \\r"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The conformance case `name`, run headless as the suite runs it.
fn run_case(name: &str) -> (crate::conformance::Case, crate::RenderOutput) {
    use crate::conformance::{self, CasePackage};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let case = conformance::load_cases(&root)
        .unwrap()
        .into_iter()
        .find(|c| c.name == name)
        .unwrap();
    let CasePackage {
        wasm,
        manifest,
        resources,
    } = conformance::load_case_package(&root, &case).unwrap();
    let net_origins = manifest
        .capabilities
        .net
        .as_ref()
        .map(|n| n.origins.clone())
        .unwrap_or_default();
    let persona = case
        .identity
        .as_ref()
        .map(conformance::CaseIdentity::persona)
        .transpose()
        .unwrap();
    let req = crate::RenderRequest {
        wasm: &wasm,
        width: case.width,
        height: case.height,
        scale: case.scale,
        frames: case.frames,
        abi_minor: manifest.abi.minor,
        memory_max_pages: manifest.memory_max,
        capabilities: case.capabilities,
        resources: &resources,
        events: &case.events,
        fetch: &case.fetch,
        state: &case.state,
        net_origins: &net_origins,
        storage_quota_bytes: vy_runtime::DEFAULT_STORAGE_QUOTA_BYTES,
        clipboard: Some(&[]),
        identity: conformance::who(&manifest.capabilities, persona.as_ref()),
        messaging: conformance::letters(
            &manifest.capabilities,
            persona.as_ref(),
            case.messaging.as_ref(),
        ),
    };
    let out = crate::render_watching(&req, &mut |_| {}).unwrap();
    (case, out)
}

/// Fynd 4: SPEC-K.3.2 and SPEC-11.3.12 draw the client's own caret in the
/// compose box that has the focus. In `brev2-800x600@1-skriv` the focus
/// is on Brev's composer, node -1003, and the keys go to the box; the
/// caret is a bar of the draft's colour as high as a line (20 pixels in
/// look 1), right after the draft. The rightmost dark column in the box
/// is the caret's. Both the run without a user and the window make the
/// node a `u32` with `try_from`, which a negative id fails: no caret.
#[test]
fn the_compose_box_of_brev_has_the_clients_caret() {
    let (case, out) = run_case("brev2-800x600@1-skriv");
    let c = vy_dl::decode(&out.display_list)
        .unwrap()
        .into_iter()
        .find_map(|op| match op {
            vy_dl::Op::Compose(c) => Some(c),
            _ => None,
        })
        .expect("the compose box");
    assert_eq!(c.node as i32, -1003, "Brev's composer");
    let img = &out.image;
    let s = case.scale;
    let (x0, y0) = ((c.x * s).ceil() as u32, (c.y * s).ceil() as u32);
    let (x1, y1) = (((c.x + c.w) * s) as u32, ((c.y + c.h) * s) as u32);
    let dark = |x: u32, y: u32| {
        let i = ((y * img.width + x) * 4) as usize;
        let p = &img.data[i..i + 3];
        u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) < 3 * 128
    };
    let right = (x0..x1)
        .rev()
        .find(|&x| (y0..y1).any(|y| dark(x, y)))
        .expect("the draft is drawn");
    let run = |x: u32| {
        let (mut best, mut now) = (0, 0);
        for y in y0..y1 {
            now = if dark(x, y) { now + 1 } else { 0 };
            best = best.max(now);
        }
        best
    };
    let tallest = (right.saturating_sub(2)..=right).map(run).max().unwrap();
    assert!(
        tallest >= 16,
        "no caret: the rightmost mark at x {right} is {tallest} pixels high"
    );
}

/// The texts a dialog's list draws, in order.
fn drawn(list: &[u8]) -> Vec<String> {
    vy_dl::decode(list)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
            _ => None,
        })
        .collect()
}

/// SPEC-11.3.13 (granskning 0116, fynd 3): the question about
/// `messaging` says, at every width and in every wording, whether the
/// page is sealed and never sees the letters' text or reads them; the
/// question about a copy names the site and says that other programs can
/// read the clipboard, and its answers are to copy and to cancel.
#[test]
fn spec_11_3_13_the_questions_say_what_the_page_sees() {
    use vy_shell::chrome::{draw_dialog, Ask, Styles};
    let mut text = vy_render::TextEngine::new();
    let styles = Styles::register(&mut text);
    let host = "brev.example";
    for sealed in [true, false] {
        for name in ["ada", &"a".repeat(40)] {
            let ask = Ask::Messaging {
                host,
                name,
                service: "id.exempel.test",
                unconfirmed: false,
                sealed,
            };
            for what in ask.row_lines().1 {
                let says = if sealed {
                    what.contains("aldrig texten") || what.contains("inte breven")
                } else {
                    what.contains("läser breven") || what.contains("och breven")
                };
                assert!(says, "sealed {sealed}: {what}");
            }
            for width in [1280.0, 800.0, 480.0] {
                let (list, _, _) = draw_dialog(&mut text, &styles, &ask, width);
                let shown = drawn(&list);
                assert!(ask.row_lines().1.contains(&shown[1]), "{width}: {shown:?}");
            }
        }
    }
    let ask = Ask::Copy { host };
    assert_eq!(ask.answers(), ("Kopiera", "Avbryt"));
    let (who, what) = ask.row_lines();
    assert!(who.iter().all(|w| w.contains(host)), "{who:?}");
    assert!(what.iter().all(|w| w.contains("program")), "{what:?}");
    for width in [1280.0, 800.0, 480.0] {
        let (list, _, _) = draw_dialog(&mut text, &styles, &ask, width);
        let shown = drawn(&list);
        assert!(
            who.contains(&shown[0]) && what.contains(&shown[1]),
            "{shown:?}"
        );
    }
}
