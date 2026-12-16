//! Granskning 0113 (Brev på main, PR #68), fynd 8: beslut 36 lets a page
//! whose publisher DNS does not confirm (SPEC-7.4.7) be asked about
//! `messaging`, with the answer bound to the origin and the whole key.
//! The wallet's device and its sessions are the origin's alone
//! (SPEC-J.2.7). The helpers are those of `brev_shell_tests.rs`, copied,
//! since they are private there.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vy_abi::{button, key, msg};
use vy_id::keep::Keep;
use vy_id::wallet::world::{World, HOST, PASSWORD};
use vy_manifest::{Draft, SigningKey};
use vy_shell::chrome::Rect;
use vy_shell::headless::{headless_shell, settle};
use vy_shell::page::LoadedPage;
use vy_shell::shell::{Shell, DIALOG_ARM_MS};

const TIMEOUT: Duration = Duration::from_secs(60);
const CHALLENGE: &[u8] = b"challenge-of-the-relay";
const AUTHORITY: &str = "obekraftad.example";

/// The page of `vy://obekraftad.example/`, signed with the seed `seed`,
/// whose publisher DNS does not confirm: the verdicts are the policy's for
/// such a page (SPEC-7.4.7).
fn unconfirmed_page(seed: u8) -> LoadedPage {
    let wasm = crate::brev_shell_tests::letter_wasm();
    let draft = Draft::from_json(
        r#"{"abi": "1.7", "name": "Brev", "summary": "s", "lang": "sv", "memory_max": 32, "published": "2026-12-16", "capabilities": {"messaging": {}}}"#,
    )
    .unwrap();
    let mut manifest = draft.finish(&wasm, &[]);
    let signer = SigningKey::from_seed(&[seed; 32]);
    manifest.sign(&signer);
    let trust = manifest.verify(&signer.public()).unwrap();
    let verdicts = manifest.capabilities.unconfirmed_grants(&trust, |_| true);
    LoadedPage {
        display: format!("vy://{AUTHORITY}/"),
        origin: Some(format!("vy://{AUTHORITY}")),
        sha256: manifest.module.hash.0,
        manifest: Some(manifest),
        wasm,
        resources: Vec::new(),
        trusted: false,
        restriction: None,
        unconfirmed: Some(signer.public().to_string()),
        verdicts,
        is_localhost: false,
        net_class: vy_proto::NetClass::Public,
    }
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-review-0113-{tag}-{}", std::process::id()));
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

fn pump(shell: &mut Shell) {
    for _ in 0..4 {
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
        std::thread::sleep(Duration::from_millis(15));
        shell.drain();
    }
}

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

fn press_in_page(shell: &mut Shell) {
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.bottom() - 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    pump(shell);
}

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
}

fn lines(shell: &Shell, tab: u32) -> Vec<String> {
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

fn answer(shell: &mut Shell, allow: bool) {
    shell.advance_clock(DIALOG_ARM_MS);
    shell.frame();
    let layout = shell.layout().clone();
    let r = if allow { layout.allow } else { layout.deny };
    click_at(shell, r.expect("a question is shown"));
    pump(shell);
}

fn give(shell: &mut Shell, import: u8, bytes: &[u8]) {
    let mut all = vec![import];
    all.extend_from_slice(bytes);
    shell.text_input(&hex(&all));
    pump(shell);
}

/// The device the wallet publishes for the page in `tab`, after the
/// user's yes to the question, which says the publisher is not
/// confirmed: its id, read from the publication the page is given.
fn device_after_a_yes(shell: &mut Shell, tab: u32) -> [u8; 16] {
    press_in_page(shell);
    let mut publish = vec![msg::OP_PUBLISH];
    publish.extend_from_slice(CHALLENGE);
    give(shell, 1, &publish);
    let question = shell.question().expect("the user is asked");
    assert!(question.starts_with("Obekräftad"), "{question}");
    answer(shell, true);
    until(shell, "the publication", |s| {
        lines(s, tab).iter().any(|l| l.starts_with('v'))
    });
    let line = lines(shell, tab)
        .into_iter()
        .find(|l| l.starts_with('v'))
        .unwrap();
    let published =
        vy_brev::verify_publication(&unhex(&line[1..]), &format!("vy://{AUTHORITY}"), CHALLENGE)
            .expect("a publication for the origin");
    published.cert.id()
}

/// Fynd 8. A page signed with another key at the same unconfirmed origin
/// is asked anew (beslut 36), and one yes later it has the device the
/// first key's page had, with its sessions and the contacts it has said
/// yes to: in steg 1 it reads what comes and writes in the user's name
/// in every conversation without another question. The public server
/// signs with a new key at every build while `VY_KEY` is not set at
/// Railway, so a new key, and the question, is what users see every time;
/// a key put there by whoever takes the host over looks the same. The
/// device should be the origin's and the key's together, so that a new
/// key is a new device, which the contacts see (läge 2).
#[test]
#[ignore = "fynd 8"]
fn review_0113_another_key_at_an_unconfirmed_origin_gets_another_device() {
    let dir = scratch("key");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(unconfirmed_page(4));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let first = device_after_a_yes(&mut shell, tab);
    shell.close_tab(tab);
    let tab = shell.open_tab_loaded(unconfirmed_page(5));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let second = device_after_a_yes(&mut shell, tab);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
    assert_ne!(
        first, second,
        "the page of another key has the device of the first, its sessions and its contacts"
    );
}
