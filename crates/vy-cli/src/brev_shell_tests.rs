//! The shell's part in Brev (SPEC appendix J): the questions, the
//! wallet's answers, and who decides what. Each test runs a shell whose
//! tabs are threads, a wallet over an ID service in this process
//! (`vy_id::wallet::world::World`), and a page that hands the client
//! whatever it is given as text: hexadecimal, whose first byte says which
//! import (1 `msg_device`, 2 `msg_seal`, 3 `msg_open`) and the rest what
//! to give it. They stand here and not in `vy-shell`, as the tests of
//! identity do (identity_tests.rs), since that crate is near its size.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};
use vy_abi::err::{E_DENIED, E_GESTURE};
use vy_abi::{button, key, msg};
use vy_id::keep::Keep;
use vy_id::wallet::world::{World, HOST, PASSWORD};
use vy_id::wallet::{BrevAsk, Done, Wallet, Zeroizing};
use vy_manifest::{Draft, SigningKey};
use vy_shell::chrome::Rect;
use vy_shell::headless::settle;
use vy_shell::ipc::{ToShell, MSG_DEVICE, MSG_SEAL};
use vy_shell::page::{LoadedPage, Source};
use vy_shell::process::Inbound;
use vy_shell::shell::{Incoming, Shell, DIALOG_ARM_MS};

const TIMEOUT: Duration = Duration::from_secs(60);
const CHALLENGE: &[u8] = b"challenge-of-the-relay";
const ORIGIN: &str = "vy://brev.example";

/// A page that hands the client what it is given as text and logs, each
/// line a letter and bytes in hexadecimal: `s` what the import returned,
/// `c` the `a` and `b` of a `CAPABILITY`, `m` the `a` and `b` of a
/// `MSG_DONE` and `v` its bytes.
pub(crate) fn letter_wasm() -> Vec<u8> {
    wat::parse_str(LETTER_WAT).unwrap()
}

/// The page of [`letter_wasm`] with two imports of sealed text (ABI 1.8,
/// SPEC appendix K) besides: `4` `msg_hold` and `5` `msg_talk`.
fn sealed_wasm() -> Vec<u8> {
    wat::parse_str(sealed_wat()).unwrap()
}

/// The page of [`sealed_wasm`] with a `textbox`, node 2, at (0, 100, 300,
/// 40), whose frames bind the compose box of the instance's first handle
/// to it until the node gets the focus: then it draws no box, as a page
/// may (granskning 0116, fynd 3). It logs `f` with the `a` and `b` of a
/// `FOCUS`, and `x` with the bytes of a `MSG_SENT`; each event asks for a
/// frame.
fn boxed_wasm() -> Vec<u8> {
    wat::parse_str(boxed_wat()).unwrap()
}

fn boxed_wat() -> String {
    let wat = sealed_wat()
        .replacen(
            r#"(memory (export "memory") 2)"#,
            r#"(import "vy" "sem_node"
                (func $node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (import "vy" "dl_compose"
                (func $compose (param i32 i32 f32 f32 f32 f32 i32 i32 i32) (result i32)))
            (memory (export "memory") 2)
            (global $gone (mut i32) (i32.const 0))"#,
            1,
        )
        .replacen(
            "(drop (call $dl_begin))",
            "(drop (call $dl_begin))
                (drop (call $node (i32.const 2) (i32.const 0) (i32.const 5)
                    (f32.const 0) (f32.const 100) (f32.const 300) (f32.const 40)
                    (i32.const 0) (i32.const 0)))
                (if (i32.eqz (global.get $gone)) (then
                    (drop (call $compose (i32.const 1) (i32.const 2)
                        (f32.const 0) (f32.const 100) (f32.const 300) (f32.const 40)
                        (i32.const 1) (i32.const 0xff) (i32.const 280)))))",
            1,
        )
        .replacen(
            "(if (i32.eq (local.get 0) (i32.const 32)) (then",
            "(if (i32.and (i32.eq (local.get 0) (i32.const 10)) (i32.eq (local.get 2) (i32.const 1))) (then
                    (global.set $gone (i32.const 1))
                    (call $say (i32.const 102) (i32.const 1000) (i32.const 8))))
                (if (i32.and (i32.eq (local.get 0) (i32.const 24)) (i32.eqz (local.get 2))) (then
                    (call $say (i32.const 120) (local.get 3) (local.get 4))))
                (if (i32.eq (local.get 0) (i32.const 32)) (then",
            1,
        )
        .replacen(
            "i32.const 0)\n            (func (export \"vy_resize\")",
            "i32.const 1)\n            (func (export \"vy_resize\")",
            1,
        );
    assert!(
        wat.contains("$gone")
            && wat.contains("i32.const 1)\n            (func (export \"vy_resize\")")
    );
    wat
}

/// The text of the letter Cilla writes to Ada in [`letter_shown`].
const LETTER: &str = "hemlig kod 4711";

/// The page of [`boxed_wasm`] that also measures, draws and sends on a
/// letter it holds (SPEC appendix K): `6` `msg_measure` of a handle at a
/// width, in look 1; `7` `msg_forward` of a letter to a talk, each two
/// `i32`; `8` a handle, flags, a colour and a cover, four `i32`, for the
/// `LETTER` its frames draw at (0, 200), 320 wide, and over it a `RECT`
/// 40 high in the cover's colour unless that is 0. Its tree has a text
/// node, 3, "synlig kod 1234", at (0, 300). It logs `z` with the `a`, `b`
/// and `c` of a `MSG_SIZE`, and once it draws a letter, `p` with the `a`
/// and `b` of a `POINTER_DOWN`, `k` of a `KEY_DOWN` and `u` of a `KEY_UP`.
fn letter_page_wasm() -> Vec<u8> {
    let talk = r#"(import "vy" "msg_talk" (func $talk (param i32 i32) (result i32)))"#;
    let asked = "(local.set $r (call $talk (i32.const 8193) (local.get $n)))))";
    let wat = boxed_wat()
        .replacen(
            talk,
            &format!(
                r#"{talk}
            (import "vy" "msg_measure" (func $measure (param i32 f32 i32) (result i32)))
            (import "vy" "dl_letter"
                (func $letter (param i32 f32 f32 f32 i32 i32 i32) (result i32)))
            (import "vy" "msg_forward" (func $forward (param i32 i32) (result i32)))
            (import "vy" "dl_rect" (func $rect (param f32 f32 f32 f32 f32 i32) (result i32)))"#
            ),
            1,
        )
        .replacen(
            "(global $gone (mut i32) (i32.const 0))",
            "(global $gone (mut i32) (i32.const 0))
            (global $shown (mut i32) (i32.const 0))
            (global $flags (mut i32) (i32.const 0))
            (global $color (mut i32) (i32.const 0))
            (global $cover (mut i32) (i32.const 0))
            (data (i32.const 60000) \"synlig kod 1234\")",
            1,
        )
        .replacen(
            asked,
            &format!(
                "{asked}
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 6)) (then
                    (local.set $r (call $measure (i32.load (i32.const 8193))
                        (f32.convert_i32_s (i32.load (i32.const 8197))) (i32.const 1)))))
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 7)) (then
                    (local.set $r (call $forward
                        (i32.load (i32.const 8193)) (i32.load (i32.const 8197))))))
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 8)) (then
                    (global.set $shown (i32.load (i32.const 8193)))
                    (global.set $flags (i32.load (i32.const 8197)))
                    (global.set $color (i32.load (i32.const 8201)))
                    (global.set $cover (i32.load (i32.const 8205)))
                    (local.set $r (i32.const 0))))"
            ),
            1,
        )
        .replacen(
            "(drop (call $dl_begin))",
            "(drop (call $dl_begin))
                (drop (call $node (i32.const 3) (i32.const 0) (i32.const 1)
                    (f32.const 0) (f32.const 300) (f32.const 300) (f32.const 20)
                    (i32.const 60000) (i32.const 15)))
                (if (global.get $shown) (then
                    (drop (call $letter (global.get $shown) (f32.const 0) (f32.const 200)
                        (f32.const 320) (i32.const 1) (global.get $color) (global.get $flags)))
                    (if (global.get $cover) (then
                        (drop (call $rect (f32.const 0) (f32.const 200) (f32.const 320)
                            (f32.const 40) (f32.const 0) (global.get $cover)))))))",
            1,
        )
        .replacen(
            "(if (i32.eq (local.get 0) (i32.const 32)) (then",
            "(if (i32.eq (local.get 0) (i32.const 23)) (then
                    (i32.store (i32.const 1008) (local.get 3))
                    (call $say (i32.const 122) (i32.const 1000) (i32.const 12))))
                (if (i32.and (i32.ne (global.get $shown) (i32.const 0))
                        (i32.eq (local.get 0) (i32.const 2))) (then
                    (call $say (i32.const 112) (i32.const 1000) (i32.const 8))))
                (if (i32.and (i32.ne (global.get $shown) (i32.const 0))
                        (i32.eq (local.get 0) (i32.const 5))) (then
                    (call $say (i32.const 107) (i32.const 1000) (i32.const 8))))
                (if (i32.and (i32.ne (global.get $shown) (i32.const 0))
                        (i32.eq (local.get 0) (i32.const 6))) (then
                    (call $say (i32.const 117) (i32.const 1000) (i32.const 8))))
                (if (i32.eq (local.get 0) (i32.const 32)) (then",
            1,
        );
    assert!(wat.contains("call $measure") && wat.contains("call $letter"));
    assert!(wat.contains("(i32.const 23)") && wat.contains("$cover") && wat.contains("$rect"));
    wat::parse_str(wat).unwrap()
}

pub(crate) fn sealed_wat() -> String {
    let imports = r#"(import "vy" "msg_open" (func $open (param i32 i32) (result i32)))"#;
    let open = "(local.set $r (call $open (i32.const 8193) (local.get $n)))))";
    let wat = LETTER_WAT
        .replacen(
            imports,
            &format!(
                r#"{imports}
            (import "vy" "msg_hold" (func $hold (param i32 i32) (result i32)))
            (import "vy" "msg_talk" (func $talk (param i32 i32) (result i32)))"#
            ),
            1,
        )
        .replacen(
            open,
            &format!(
                "{open}
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 4)) (then
                    (local.set $r (call $hold (i32.const 8193) (local.get $n)))))
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 5)) (then
                    (local.set $r (call $talk (i32.const 8193) (local.get $n)))))"
            ),
            1,
        );
    assert!(wat.contains("$hold") && wat.contains("call $talk"));
    wat
}

pub(crate) const LETTER_WAT: &str = r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (import "vy" "msg_device" (func $device (param i32 i32) (result i32)))
            (import "vy" "msg_seal" (func $seal (param i32 i32) (result i32)))
            (import "vy" "msg_open" (func $open (param i32 i32) (result i32)))
            (memory (export "memory") 2)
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
            (func $nib (param $c i32) (result i32)
                (if (result i32) (i32.le_u (local.get $c) (i32.const 57))
                    (then (i32.sub (local.get $c) (i32.const 48)))
                    (else (i32.sub (local.get $c) (i32.const 87)))))
            (func $ask (param $src i32) (param $len i32)
                (local $i i32) (local $n i32) (local $r i32) (local $at i32)
                (local.set $n (i32.shr_u (local.get $len) (i32.const 1)))
                (block (loop
                    (br_if 1 (i32.ge_u (local.get $i) (local.get $n)))
                    (local.set $at (i32.add (local.get $src) (i32.shl (local.get $i) (i32.const 1))))
                    (i32.store8 (i32.add (i32.const 8192) (local.get $i))
                        (i32.or
                            (i32.shl (call $nib (i32.load8_u (local.get $at))) (i32.const 4))
                            (call $nib (i32.load8_u (i32.add (local.get $at) (i32.const 1))))))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br 0)))
                (local.set $r (i32.const -999))
                (local.set $n (i32.sub (local.get $n) (i32.const 1)))
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 1)) (then
                    (local.set $r (call $device (i32.const 8193) (local.get $n)))))
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 2)) (then
                    (local.set $r (call $seal (i32.const 8193) (local.get $n)))))
                (if (i32.eq (i32.load8_u (i32.const 8192)) (i32.const 3)) (then
                    (local.set $r (call $open (i32.const 8193) (local.get $n)))))
                (i32.store (i32.const 1000) (local.get $r))
                (call $say (i32.const 115) (i32.const 1000) (i32.const 4)))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $dl_end))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 7)) (then
                    (call $ask (local.get 1) (local.get 2))))
                (i32.store (i32.const 1000) (local.get 1))
                (i32.store (i32.const 1004) (local.get 2))
                (if (i32.eq (local.get 0) (i32.const 32)) (then
                    (call $say (i32.const 99) (i32.const 1000) (i32.const 8))))
                (if (i32.eq (local.get 0) (i32.const 22)) (then
                    (call $say (i32.const 109) (i32.const 1000) (i32.const 8))
                    (if (i32.eqz (local.get 2)) (then
                        (call $say (i32.const 118) (local.get 3) (local.get 4))))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 65536))"#;

/// The page at `vy://<authority>/`, signed with a test key and verified:
/// trusted, with `messaging` the question the default policy makes it
/// (SPEC-8.2.6) when `messaging`, else asking for nothing.
fn page_at(authority: &str, messaging: bool) -> LoadedPage {
    let caps = if messaging {
        r#", "capabilities": {"messaging": {}}"#
    } else {
        ""
    };
    page_of(authority, "1.7", caps, letter_wasm())
}

/// The page `wasm` at `vy://<authority>/`, with a manifest of `abi` that
/// asks for `caps`, signed and verified as [`page_at`]'s.
fn page_of(authority: &str, abi: &str, caps: &str, wasm: Vec<u8>) -> LoadedPage {
    let draft = Draft::from_json(&format!(
        r#"{{"abi": "{abi}", "name": "Brev", "summary": "s", "lang": "sv", "memory_max": 32, "published": "2026-12-16"{caps}}}"#
    ))
    .unwrap();
    let mut manifest = draft.finish(&wasm, &[]);
    let key = SigningKey::from_seed(&[4; 32]);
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
    let dir = std::env::temp_dir().join(format!("vy-shell-brev-{tag}-{}", std::process::id()));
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

/// A shell without a window whose own folder is `dir/data`, made as a
/// window makes it, with the wallet's identity kept there as a window keeps
/// it (`Shell::new`): what the client writes there is in sight of a test
/// (granskning 0142, fynd 6).
fn shell_over(world: &World, dir: &Path) -> Shell {
    use vy_shell::clipboard::MemoryClipboard;
    use vy_shell::external::RecordingOpener;
    use vy_shell::shell::{Config, Waker};
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let config = Config {
        exe: None,
        data_dir: data.clone(),
        headless: true,
        opener: Box::new(RecordingOpener::default()),
        clipboard: Box::new(MemoryClipboard::new()),
        waker: Waker::none(),
        code_cache: None,
    };
    let mut shell = Shell::new(config, 800.0, 600.0, 1.0).unwrap();
    shell.start_wallet(
        Keep::at(data.join("identity")),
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

fn said(shell: &Shell, tab: u32, seen: &mut usize) -> Vec<String> {
    let lines = lines(shell, tab);
    let new = lines[*seen..].to_vec();
    *seen = lines.len();
    new
}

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

/// The window's frame into `VY_SHOT_DIR/<name>`, when it is set
/// (docs/notes/vyberweb-utseende.md).
fn shot(shell: &mut Shell, name: &str) {
    if let Some(dir) = std::env::var_os("VY_SHOT_DIR") {
        let png = shell.frame().encode_png().unwrap();
        std::fs::write(Path::new(&dir).join(name), png).unwrap();
    }
}

fn answer(shell: &mut Shell, allow: bool) {
    shell.advance_clock(DIALOG_ARM_MS);
    shell.frame();
    let layout = shell.layout().clone();
    let r = if allow { layout.allow } else { layout.deny };
    click_at(shell, r.expect("a question is shown"));
    pump(shell);
}

/// The page is given `bytes` for the import `import` as text.
fn give(shell: &mut Shell, import: u8, bytes: &[u8]) {
    let mut all = vec![import];
    all.extend_from_slice(bytes);
    shell.text_input(&hex(&all));
    pump(shell);
}

fn publish() -> Vec<u8> {
    let mut b = vec![msg::OP_PUBLISH];
    b.extend_from_slice(CHALLENGE);
    b
}

fn seal(to: u8, recipient: &[u8], text: &str) -> Vec<u8> {
    let mut b = vec![to];
    if to == msg::TO_BUNDLE {
        b.extend_from_slice(&(recipient.len() as u16).to_le_bytes());
    }
    b.extend_from_slice(recipient);
    b.push(msg::ART_TEXT);
    b.extend_from_slice(&(text.len() as u32).to_le_bytes());
    b.extend_from_slice(text.as_bytes());
    b
}

/// A wallet of its own over `world`, logged in as `name`: the other side
/// of a conversation.
fn other(world: &World, dir: &Path, name: &str) -> (Wallet, Receiver<Done>) {
    let (said, heard) = channel();
    let keep = Keep::at(dir.join(name).join("identity"));
    let mut wallet = Wallet::start(keep, world.connect(), world.clock(), move |d| {
        let _ = said.send(d);
    });
    let next = |w: &mut Wallet, heard: &Receiver<Done>| {
        let done = heard.recv_timeout(TIMEOUT).expect("the wallet answers");
        w.heard(&done);
        done
    };
    next(&mut wallet, &heard);
    wallet.enter(true, HOST, name, PASSWORD.to_string());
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

/// SPEC-J.2.1, SPEC-J.2.2, SPEC-J.2.3, SPEC-J.2.4, SPEC-11.3.11: nothing
/// is asked when the page loads, and `msg_device` without a press is
/// `E_GESTURE`. At the first `msg_device` after a press the user is asked
/// in the shell's row, with the site and what a yes means; a yes is told
/// the page with `CAPABILITY` 8 before the publication, which the relay
/// takes for the origin the shell fetched the page from and no other. A
/// letter to an account the user has not written to is sealed only after
/// a second question, on a press of its own; the other side opens it, and
/// its answer opens in the page without any question. A logout takes
/// `messaging` back, and with nobody logged in the question is to log in
/// or say no.
#[test]
fn spec_j_2_1_asked_at_the_first_msg_device_and_answered_by_the_wallet() {
    let dir = scratch("asked");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("brev.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    assert_eq!(shell.question(), None, "nothing is asked at the load");
    assert_eq!(shell.tab_badges(tab), [("messaging", false)]);
    let mut seen = 0;

    give(&mut shell, 1, &publish());
    assert_eq!(said(&shell, tab, &mut seen), [returned(E_GESTURE)]);
    give(&mut shell, 3, b"envelope");
    assert_eq!(said(&shell, tab, &mut seen), [returned(E_DENIED)]);
    assert_eq!(shell.question(), None);

    press_in_page(&mut shell);
    give(&mut shell, 1, &publish());
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    let question = shell.question().expect("the user is asked");
    for part in [
        "brev.example",
        "krypterade brev",
        "ada",
        "Nycklarna stannar här",
    ] {
        assert!(question.contains(part), "{question}");
    }
    shot(&mut shell, "brev-fraga-800x600.png");
    answer(&mut shell, true);
    assert_eq!(shell.question(), None);
    assert_eq!(shell.tab_badges(tab), [("messaging", true)]);
    shot(&mut shell, "brev-beviljad-800x600.png");
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [two('c', 8, 1), two('m', 1, 0)], "{lines:?}");
    let publication = unhex(lines[2].strip_prefix('v').expect("the publication"));
    vy_brev::verify_publication(&publication, ORIGIN, CHALLENGE)
        .expect("the relay takes it for the page's origin");
    assert!(vy_brev::verify_publication(&publication, "vy://annan.example", CHALLENGE).is_err());

    // A letter to bosse, whom ada has not written to from the site.
    let (mut bosse, heard) = other(&world, &dir, "bosse");
    let theirs = brev(
        &mut bosse,
        &heard,
        1,
        BrevAsk::Device {
            op: msg::OP_PUBLISH,
            challenge: CHALLENGE.to_vec(),
        },
    );
    let bundle = vy_brev::verify_publication(&theirs, ORIGIN, CHALLENGE)
        .unwrap()
        .bundle();
    // Without a press the client may not ask: no.
    give(&mut shell, 2, &seal(msg::TO_BUNDLE, &bundle, "hej"));
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    assert_eq!(lines, [returned(2), two('m', 2, E_DENIED)]);
    press_in_page(&mut shell);
    give(&mut shell, 2, &seal(msg::TO_BUNDLE, &bundle, "hej"));
    assert_eq!(said(&shell, tab, &mut seen), [returned(3)]);
    until(&mut shell, "the question about bosse", |s| {
        s.question().is_some()
    });
    let question = shell.question().unwrap();
    assert!(
        question.contains("bosse") && question.contains(HOST),
        "{question}"
    );
    answer(&mut shell, true);
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    assert_eq!(lines[0], two('m', 3, 0));
    let sealed = unhex(lines[1].strip_prefix('v').unwrap());
    let opened = brev(
        &mut bosse,
        &heard,
        2,
        BrevAsk::Open {
            envelope: sealed[32..].to_vec(),
        },
    );
    assert!(opened.ends_with(b"hej"));
    assert_eq!(opened[16], msg::NEW, "a first letter from ada");

    // Bosse answers; the page opens it with no question and no press.
    let reply = brev(
        &mut bosse,
        &heard,
        3,
        BrevAsk::Seal {
            to: msg::TO_SESSION,
            recipient: opened[..16].to_vec(),
            art: msg::ART_TEXT,
            text: Zeroizing::new(b"hej da".to_vec()),
            approved: true,
        },
    );
    give(&mut shell, 3, &reply[32..]);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [returned(4), two('m', 4, 0)], "{lines:?}");
    let letter = unhex(lines[2].strip_prefix('v').unwrap());
    assert_eq!(&letter[..16], &sealed[..16], "the same session");
    assert_eq!(letter[16], msg::KNOWN, "ada has written to bosse");
    assert!(letter.ends_with(b"hej da"));
    assert!(letter.windows(5).any(|w| w == b"bosse"));
    assert_eq!(shell.question(), None);

    // Logged out: taken back from the page.
    shell.toggle_panel();
    shell.frame();
    let logout = shell.layout().panel_parts.logout;
    click_at(&mut shell, logout);
    until(&mut shell, "the logout", |s| s.who().is_none());
    pump(&mut shell);
    assert_eq!(shell.tab_badges(tab), [("messaging", false)]);
    assert_eq!(said(&shell, tab, &mut seen), [two('c', 8, 0)]);
    give(&mut shell, 3, &reply[32..]);
    assert_eq!(said(&shell, tab, &mut seen), [returned(E_DENIED)]);
    press_in_page(&mut shell);
    give(&mut shell, 1, &publish());
    assert_eq!(said(&shell, tab, &mut seen), [returned(5)]);
    assert!(shell
        .question()
        .is_some_and(|q| q.contains("inte inloggad")));
    answer(&mut shell, false);
    assert_eq!(said(&shell, tab, &mut seen), [two('m', 5, E_DENIED)]);
    // A no is anybody's and kept.
    press_in_page(&mut shell);
    give(&mut shell, 1, &publish());
    assert_eq!(said(&shell, tab, &mut seen), [returned(E_DENIED)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-J.2.7: the main process decides, and takes nothing a tab process
/// says for granted. A request for a page whose manifest does not ask
/// for `messaging`, a seal or an open before the user has said yes, a
/// request of another form, and a `msg_device` with no press the shell
/// itself delivered are answered no, and nobody is asked. After the
/// user's own press the user is asked, once; a no is kept.
#[test]
fn spec_j_2_7_the_main_process_decides_and_asks_only_after_its_own_press() {
    let dir = scratch("decides");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let forge = |shell: &mut Shell, tab: u32, id: i32, kind: u8, bytes: Vec<u8>| {
        let generation = shell.tab_generation(tab);
        shell.handle(Incoming::Tab(
            tab,
            generation,
            Inbound::Message(ToShell::MsgRequest { id, kind, bytes }),
        ));
        pump(shell);
    };
    let denied = |shell: &Shell, tab: u32| {
        shell
            .tab_logs(tab)
            .iter()
            .filter(|l| l.starts_with("[host] msg") && l.contains("E_DENIED ("))
            .count()
    };

    let plain = shell.open_tab_loaded(page_at("utan.example", false));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    forge(&mut shell, plain, 1, MSG_DEVICE, publish());
    assert_eq!(shell.question(), None);
    assert_eq!(denied(&shell, plain), 1);
    shell.close_tab(plain);

    let tab = shell.open_tab_loaded(page_at("brev.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    forge(&mut shell, tab, 1, MSG_DEVICE, publish());
    assert_eq!(shell.question(), None, "no press: nobody is asked");
    press_in_page(&mut shell);
    forge(
        &mut shell,
        tab,
        2,
        MSG_SEAL,
        seal(msg::TO_SESSION, &[1; 16], "hej"),
    );
    forge(&mut shell, tab, 3, MSG_DEVICE, vec![9, 1, 2, 3]);
    assert_eq!(shell.question(), None, "not granted, or not of the form");
    assert_eq!(denied(&shell, tab), 3);

    forge(&mut shell, tab, 4, MSG_DEVICE, publish());
    let question = shell.question().expect("asked after the user's press");
    assert!(question.contains("brev.example"), "{question}");
    forge(&mut shell, tab, 5, MSG_DEVICE, publish());
    assert_eq!(denied(&shell, tab), 4, "one question at a time");
    answer(&mut shell, false);
    assert_eq!(shell.question(), None);
    press_in_page(&mut shell);
    forge(&mut shell, tab, 6, MSG_DEVICE, publish());
    assert_eq!(shell.question(), None, "a no is kept");
    assert_eq!(denied(&shell, tab), 5);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Hotanalysen punkt 4, SPEC-J.2.3, SPEC-11.3.11: a letter to an account
/// the user has not written to from the site is sealed only after the
/// user's yes in the client's own row, which names the account and its
/// ID service. "Avbryt" seals nothing and is not kept: the next letter,
/// on a press of its own, is asked about again.
#[test]
fn brev_new_peer_needs_a_yes_in_the_clients_row() {
    let dir = scratch("peer");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("brev.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen = 0;
    press_in_page(&mut shell);
    give(&mut shell, 1, &publish());
    answer(&mut shell, true);
    said_at_least(&mut shell, tab, &mut seen, 4);

    let (mut bosse, heard) = other(&world, &dir, "bosse");
    let theirs = brev(
        &mut bosse,
        &heard,
        1,
        BrevAsk::Device {
            op: msg::OP_PUBLISH,
            challenge: CHALLENGE.to_vec(),
        },
    );
    let mut published = vy_brev::verify_publication(&theirs, ORIGIN, CHALLENGE).unwrap();
    let bundle = published.bundle();
    press_in_page(&mut shell);
    give(&mut shell, 2, &seal(msg::TO_BUNDLE, &bundle, "hej"));
    until(&mut shell, "the question about bosse", |s| {
        s.question().is_some()
    });
    let question = shell.question().unwrap();
    assert!(
        question.contains("bosse") && question.contains(HOST) && question.contains("brev.example"),
        "{question}"
    );
    answer(&mut shell, false);
    assert_eq!(shell.question(), None);
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    assert_eq!(lines, [returned(2), two('m', 2, E_DENIED)]);

    // Asked again, and sealed on the yes.
    press_in_page(&mut shell);
    give(
        &mut shell,
        2,
        &seal(msg::TO_BUNDLE, &published.bundle(), "hej"),
    );
    until(&mut shell, "the question again", |s| s.question().is_some());
    answer(&mut shell, true);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [returned(3), two('m', 3, 0)], "{lines:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A page of `obekraftad.example` whose publisher DNS does not confirm
/// (SPEC-7.4.7), served with the key `key`: its verdicts are the
/// policy's for such a page, and with `lookup_failed` those of a lookup
/// that failed (SPEC-7.4.8), where the protocol layer leaves `net` alone.
fn unconfirmed_page(key: &str, lookup_failed: bool) -> LoadedPage {
    let mut page = page_at("obekraftad.example", true);
    page.trusted = false;
    page.unconfirmed = Some(key.into());
    let manifest = page.manifest.clone().unwrap();
    let signer = SigningKey::from_seed(&[4; 32]);
    let trust = manifest.verify(&signer.public()).unwrap();
    page.verdicts = manifest.capabilities.unconfirmed_grants(&trust, |_| true);
    if lookup_failed {
        for (name, grant) in page.verdicts.iter_mut() {
            if *name != "net" {
                *grant = vy_manifest::Grant::Denied;
            }
        }
    }
    page
}

fn messaging_on(shell: &Shell, tab: u32) -> bool {
    shell
        .tab_badges(tab)
        .iter()
        .any(|(name, granted)| *name == "messaging" && *granted)
}

/// Hotanalysen punkt 12, SPEC-J.2.1: `messaging` is never granted in
/// restricted mode (SPEC-7.4.3) but for a page SPEC-7.4.7 covers, and not
/// after a lookup of `_vy.<host>` that failed (SPEC-7.4.8): `msg_device`
/// is `E_DENIED` after a press, nobody is asked, and a click on the badge
/// grants nothing.
#[test]
fn messaging_is_never_granted_in_restricted_mode() {
    let dir = scratch("restricted");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let restricted = LoadedPage {
        trusted: false,
        ..page_at("bakom.example", true)
    };
    let failed = unconfirmed_page("nyckel-1", true);
    assert!(failed
        .verdicts
        .contains(&("messaging", vy_manifest::Grant::Denied)));
    for page in [restricted, failed] {
        let tab = shell.open_tab_loaded(page);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let mut seen = 0;
        press_in_page(&mut shell);
        give(&mut shell, 1, &publish());
        assert_eq!(said(&shell, tab, &mut seen), [returned(E_DENIED)]);
        assert_eq!(shell.question(), None);
        shell.toggle_capability(tab, "messaging");
        pump(&mut shell);
        assert!(!messaging_on(&shell, tab));
        press_in_page(&mut shell);
        give(&mut shell, 1, &publish());
        assert_eq!(said(&shell, tab, &mut seen), [returned(E_DENIED)]);
        shell.close_tab(tab);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-J.2.1, SPEC-7.4.7, beslut 36: a page whose publisher DNS does not
/// confirm is asked about `messaging` as about `identity`. The question
/// says that the publisher is not confirmed; the answer holds for the
/// origin and the whole key together and is kept so: the same key again
/// is not asked, another key is asked anew.
#[test]
fn messaging_is_asked_for_an_unconfirmed_publisher_by_origin_and_key() {
    let dir = scratch("unconfirmed");
    let world = World::new();
    let mut shell = shell_over(&world, &dir);
    register(&mut shell, "ada");
    let page = unconfirmed_page("nyckel-1", false);
    assert!(
        page.verdicts
            .contains(&("messaging", vy_manifest::Grant::Ask)),
        "{:?}",
        page.verdicts
    );
    let tab = shell.open_tab_loaded(page);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen = 0;
    press_in_page(&mut shell);
    give(&mut shell, 1, &publish());
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    let question = shell.question().expect("the user is asked");
    assert!(
        question.starts_with("Obekräftad utgivare") && question.contains("obekraftad.example"),
        "{question}"
    );
    answer(&mut shell, true);
    assert_eq!(shell.question(), None);
    assert!(messaging_on(&shell, tab));
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [two('c', 8, 1), two('m', 1, 0)], "{lines:?}");
    shell.close_tab(tab);

    // The same origin and key: the yes stands.
    let tab = shell.open_tab_loaded(unconfirmed_page("nyckel-1", false));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(messaging_on(&shell, tab));
    shell.close_tab(tab);

    // Another key: asked anew, and a no is kept for it.
    let tab = shell.open_tab_loaded(unconfirmed_page("nyckel-2", false));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(!messaging_on(&shell, tab));
    let mut seen = 0;
    press_in_page(&mut shell);
    give(&mut shell, 1, &publish());
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    let question = shell.question().expect("asked anew for another key");
    assert!(question.starts_with("Obekräftad"), "{question}");
    answer(&mut shell, false);
    assert!(!messaging_on(&shell, tab));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The sealed page of [`sealed_wasm`] at `vy://brev.example`, ABI 1.8 with
/// `messaging` {sealed: true}, for ada, who has said yes to the site.
fn sealed_and_connected(world: &World, dir: &Path) -> (Shell, u32, usize) {
    sealed_page_connected(world, dir, sealed_wasm())
}

/// [`sealed_and_connected`] for the page `wasm`.
fn sealed_page_connected(world: &World, dir: &Path, wasm: Vec<u8>) -> (Shell, u32, usize) {
    let mut shell = shell_over(world, dir);
    register(&mut shell, "ada");
    let sealed = r#", "capabilities": {"messaging": {"sealed": true}}"#;
    let tab = shell.open_tab_loaded(page_of("brev.example", "1.8", sealed, wasm));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    let mut seen = 0;
    press_in_page(&mut shell);
    give(&mut shell, 1, &publish());
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    answer(&mut shell, true);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(lines[..2], [two('c', 8, 1), two('m', 1, 0)], "{lines:?}");
    (shell, tab, seen)
}

/// SPEC-K.2.1, beslut 24, in the window: a sealed page gets no plain text
/// (`msg_open`, and `msg_seal` with text, are answered `E_DENIED`), nor
/// does a later page of its origin that does not ask for `sealed`; and a
/// page that is not sealed gets `E_DENIED` from the imports of appendix K
/// at once.
#[test]
fn spec_k_2_1_a_sealed_origin_gets_no_plain_text() {
    let dir = scratch("sealed-origin");
    let world = World::new();
    let (mut shell, tab, mut seen) = sealed_and_connected(&world, &dir);
    give(&mut shell, 3, b"envelope");
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    assert_eq!(lines, [returned(2), two('m', 2, E_DENIED)]);
    give(&mut shell, 2, &seal(msg::TO_SESSION, &[7; 16], "hej"));
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    assert_eq!(lines, [returned(3), two('m', 3, E_DENIED)]);

    // A page of the origin without `sealed`, as an update could be.
    let plain = shell.open_tab_loaded(page_at("brev.example", true));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen = 0;
    give(&mut shell, 3, b"envelope");
    let lines = said_at_least(&mut shell, plain, &mut seen, 2);
    assert_eq!(lines, [returned(1), two('m', 1, E_DENIED)]);

    // A page of 1.8 that is not sealed: none of appendix K.
    let caps = r#", "capabilities": {"messaging": {}}"#;
    let other = shell.open_tab_loaded(page_of("annan.example", "1.8", caps, sealed_wasm()));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let mut seen = 0;
    give(&mut shell, 4, b"envelope");
    assert_eq!(said(&shell, other, &mut seen), [returned(E_DENIED)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-K.2.7, SPEC-11.3.11: `msg_talk` asks as `msg_seal` does. To an
/// account the user has not written to, without a press the answer is
/// `E_DENIED` and nobody is asked; on a press the client asks in its own
/// row, with the account's name and service, and a yes gives the page a
/// talk's handle (the instance's first, 1) and the recipient's device,
/// and nothing of a text.
#[test]
fn spec_k_2_7_msg_talk_asks_as_msg_seal_does() {
    let dir = scratch("sealed-talk");
    let world = World::new();
    let (mut shell, tab, mut seen) = sealed_and_connected(&world, &dir);
    let (mut bosse, heard) = other(&world, &dir, "bosse");
    let theirs = brev(
        &mut bosse,
        &heard,
        1,
        BrevAsk::Device {
            op: msg::OP_PUBLISH,
            challenge: CHALLENGE.to_vec(),
        },
    );
    let mut published = vy_brev::verify_publication(&theirs, ORIGIN, CHALLENGE).unwrap();
    let bundle = published.bundle();
    let mut to = vec![msg::TO_BUNDLE];
    to.extend_from_slice(&(bundle.len() as u16).to_le_bytes());
    to.extend_from_slice(&bundle);
    give(&mut shell, 5, &to);
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    assert_eq!(lines, [returned(2), two('m', 2, E_DENIED)]);
    assert_eq!(shell.question(), None);

    press_in_page(&mut shell);
    give(&mut shell, 5, &to);
    assert_eq!(said(&shell, tab, &mut seen), [returned(3)]);
    until(&mut shell, "the question about bosse", |s| {
        s.question().is_some()
    });
    let question = shell.question().unwrap();
    assert!(
        question.contains("bosse") && question.contains(HOST),
        "{question}"
    );
    answer(&mut shell, true);
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    assert_eq!(lines[0], two('m', 3, 0));
    let talked = unhex(lines[1].strip_prefix('v').unwrap());
    assert_eq!(talked.len(), 4 + 16, "a handle and a device");
    assert_eq!(
        talked[..4],
        1i32.to_le_bytes(),
        "the instance's first handle"
    );
    assert_eq!(talked[4..], published.cert.id(), "bosse's device");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Bosse's wallet, logged in and published, and a talk to him that Ada's
/// page asked for on a press and Ada said yes to: the instance's first
/// handle, 1.
fn talk_to_bosse(
    shell: &mut Shell,
    tab: u32,
    seen: &mut usize,
    world: &World,
    dir: &Path,
) -> (Wallet, Receiver<Done>) {
    let (mut bosse, heard) = other(world, dir, "bosse");
    let theirs = brev(
        &mut bosse,
        &heard,
        1,
        BrevAsk::Device {
            op: msg::OP_PUBLISH,
            challenge: CHALLENGE.to_vec(),
        },
    );
    let bundle = vy_brev::verify_publication(&theirs, ORIGIN, CHALLENGE)
        .unwrap()
        .bundle();
    let mut to = vec![msg::TO_BUNDLE];
    to.extend_from_slice(&(bundle.len() as u16).to_le_bytes());
    to.extend_from_slice(&bundle);
    press_in_page(shell);
    give(shell, 5, &to);
    until(shell, "the question about bosse", |s| {
        s.question().is_some()
    });
    answer(shell, true);
    let lines = said_at_least(shell, tab, seen, 3);
    assert!(lines.contains(&two('m', 2, 0)), "{lines:?}");
    (bosse, heard)
}

/// SPEC-K.4.1, SPEC-K.2.13, SPEC-11.3.13, granskning 0116 fynd 3, in the
/// window: the page binds the compose box to its `textbox` and stops
/// binding it as soon as the node gets the focus, with the node left in
/// place. What the user writes after that is still the client's,
/// whatever the tab process says of the focus: the page is given no
/// text, and Enter seals what was written to the talk's recipient, who
/// opens it. A press outside the box moves the focus from it, and the
/// page is given text as ever. While the box has the keys, and only
/// then, the client's row carries the marker of a sealed box.
#[test]
fn spec_k_4_1_the_keys_stay_with_the_box_the_page_stopped_drawing() {
    let dir = scratch("sealed-kept");
    let world = World::new();
    let (mut shell, tab, mut seen) = sealed_page_connected(&world, &dir, boxed_wasm());
    let (mut bosse, heard) = talk_to_bosse(&mut shell, tab, &mut seen, &world, &dir);
    shell.frame();
    assert_eq!(shell.layout().sealed_box, None, "no box has the keys");
    let page = shell.layout().page;
    click_at(&mut shell, Rect::new(page.x, page.y + 100.0, 300.0, 40.0));
    pump(&mut shell);
    let lines = said(&shell, tab, &mut seen);
    assert!(lines.contains(&two('f', 2, 1)), "{lines:?}");
    // The client's row says whose the keys are (SPEC-11.3.13), also in
    // full screen with the mouse locked, where the rows stay.
    shell.frame();
    assert!(shell.layout().sealed_box.is_some(), "no marker");
    shell.toggle_fullscreen();
    let generation = shell.tab_generation(tab);
    let lock = Inbound::Message(ToShell::PointerLock(true));
    shell.handle(Incoming::Tab(tab, generation, lock));
    pump(&mut shell);
    assert!(shell.pointer_locked(), "the lock is given");
    shell.frame();
    assert!(shell.layout().bare.is_none(), "the rows gave way");
    assert!(shell.layout().sealed_box.is_some());
    shell.key(key::ESCAPE, true, 0, false);
    shell.key(key::ESCAPE, false, 0, false);
    shell.toggle_fullscreen();
    pump(&mut shell);
    assert!(!shell.pointer_locked());
    // Nor does the tab process decide: one that says nothing has the
    // focus, as a taken-over one could, changes nothing.
    let generation = shell.tab_generation(tab);
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Message(ToShell::Focus(None)),
    ));

    shell.text_input("hemlig kod 4711");
    pump(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), Vec::<String>::new());
    shell.key(key::ENTER, true, 0, false);
    shell.key(key::ENTER, false, 0, false);
    let lines = said_at_least(&mut shell, tab, &mut seen, 1);
    let sent = unhex(lines[0].strip_prefix('x').expect("MSG_SENT"));
    let opened = brev(
        &mut bosse,
        &heard,
        2,
        BrevAsk::Open {
            envelope: sent[38..].to_vec(),
        },
    );
    assert!(opened.ends_with(b"hemlig kod 4711"));

    shell.frame();
    assert!(shell.layout().sealed_box.is_some(), "the marker went");

    // A press outside the box: the text is the page's again.
    press_in_page(&mut shell);
    said(&shell, tab, &mut seen);
    shell.frame();
    assert_eq!(shell.layout().sealed_box, None);
    shell.text_input("ab");
    let lines = said_at_least(&mut shell, tab, &mut seen, 1);
    assert_eq!(lines, [returned(-999)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A request for a copy of the letter `letter`, as a tab process sends it.
fn copy(shell: &mut Shell, tab: u32, letter: i32) {
    let generation = shell.tab_generation(tab);
    let bytes = letter.to_le_bytes().to_vec();
    let kind = vy_runtime::MsgKind::Copy.code();
    let ask = ToShell::MsgRequest { id: 0, kind, bytes };
    shell.handle(Incoming::Tab(tab, generation, Inbound::Message(ask)));
    pump(shell);
}

/// Granskning 0134, fynd 6, SPEC-K.4.1, SPEC-K.2.11: a press within the
/// client's box while it has the keys is the client's. The window does not
/// give it to the page, and does not count it as a press for the page, as
/// the page's runtime does not: a tab process that asks for a copy after
/// a click in the box gets no question, nor is the release a gesture to
/// open an address out of Vy. After a press outside the box it does.
#[test]
fn a_press_in_the_clients_box_is_no_press_for_the_page() {
    let dir = scratch("sealed-press");
    let world = World::new();
    let (mut shell, tab, mut seen) = sealed_page_connected(&world, &dir, boxed_wasm());
    let (mut bosse, heard) = talk_to_bosse(&mut shell, tab, &mut seen, &world, &dir);
    // Bosse writes to Ada, and her page holds the letter: handle 2.
    let ada = lines(&shell, tab)
        .iter()
        .find_map(|l| l.strip_prefix('v').map(unhex))
        .unwrap();
    let bundle = vy_brev::verify_publication(&ada, ORIGIN, CHALLENGE)
        .unwrap()
        .bundle();
    let ask = BrevAsk::Seal {
        to: msg::TO_BUNDLE,
        recipient: bundle,
        art: msg::ART_TEXT,
        text: Zeroizing::new(b"hemlig kod 4711".to_vec()),
        approved: true,
    };
    let sealed = brev(&mut bosse, &heard, 2, ask);
    give(&mut shell, 4, &sealed[32..]);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    let held = hex(&2i32.to_le_bytes());
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with('v') && l.ends_with(&held)),
        "{lines:?}"
    );

    // The press that gives the box the focus is the page's; then, when it
    // is long spent, a press within the box.
    let page = shell.layout().page;
    let r = Rect::new(page.x, page.y + 100.0, 300.0, 40.0);
    click_at(&mut shell, r);
    pump(&mut shell);
    shell.frame();
    assert!(shell.layout().sealed_box.is_some(), "the box has the keys");
    shell.advance_clock(2 * vy_shell::shell::GESTURE_WINDOW_MS);
    click_at(&mut shell, r);
    pump(&mut shell);
    // The release is no gesture for the page's `navigate` out of Vy
    // (granskning 0140, fynd 1).
    let generation = shell.tab_generation(tab);
    let url = "https://example.com/".to_string();
    let out = ToShell::Navigate {
        url,
        replace: false,
    };
    shell.handle(Incoming::Tab(tab, generation, Inbound::Message(out)));
    assert!(
        shell.external_opens().is_empty(),
        "opened after a click in the box"
    );
    copy(&mut shell, tab, 2);
    assert_eq!(shell.question(), None, "asked after a press in the box");
    assert!(shell
        .tab_logs(tab)
        .iter()
        .any(|l| l.contains("msg_copy: refused by the main process")));
    shell.frame();
    assert!(
        shell.layout().sealed_box.is_some(),
        "the press let the box go"
    );

    press_in_page(&mut shell);
    copy(&mut shell, tab, 2);
    assert!(
        shell.question().is_some(),
        "no question after a press outside"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A page of a file that logs a letter for each press, key and text it
/// is given: `B` a press, `E` a key down, `F` a key up, `G` a text (64 and
/// the event's kind).
fn telling_file(dir: &Path) -> Source {
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.or (i32.eq (local.get 0) (i32.const 2))
                        (i32.and (i32.ge_u (local.get 0) (i32.const 5))
                            (i32.le_u (local.get 0) (i32.const 7)))) (then
                    (i32.store8 (i32.const 16) (i32.add (i32.const 64) (local.get 0)))
                    (drop (call $log (i32.const 1) (i32.const 16) (i32.const 1)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("telling.wasm");
    std::fs::write(&path, &wasm).unwrap();
    Source::File { path, draft: None }
}

/// SPEC-K.4.1, granskning 0135, fynd 4, and 0140, fynd 1: the page leaves
/// itself while the client's box has the keys, as `navigate` does without
/// a press (SPEC-5.2.10). The box and its marker go at once, while the
/// next page loads; and what the user goes on writing must not reach the
/// next page: it gets no key but Tab, no text and no paste, also after a
/// move or a scroll of the pointer, until the user tabs or presses there.
#[test]
fn spec_k_4_1_the_next_page_gets_no_keys_until_the_user_presses_or_tabs() {
    for by_tab in [true, false] {
        let dir = scratch(if by_tab {
            "sealed-left-tab"
        } else {
            "sealed-left-press"
        });
        let world = World::new();
        let (mut shell, tab, mut seen) = sealed_page_connected(&world, &dir, boxed_wasm());
        talk_to_bosse(&mut shell, tab, &mut seen, &world, &dir);
        let page = shell.layout().page;
        click_at(&mut shell, Rect::new(page.x, page.y + 100.0, 300.0, 40.0));
        pump(&mut shell);
        shell.frame();
        assert!(shell.layout().sealed_box.is_some(), "the box has the keys");

        // The page's `navigate` comes to the window as this does.
        shell.navigate_tab(tab, telling_file(&dir), true);
        shell.frame();
        assert_eq!(shell.tab_status(tab), "loading");
        assert_eq!(shell.layout().sealed_box, None, "the box stayed");
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let mut seen = lines(&shell, tab).len();
        shell.text_input("hemlig kod 4711");
        shell.key(key::ENTER, true, 0, false);
        shell.key(key::ENTER, false, 0, false);
        shell.set_clipboard_text("ab");
        shell.key(0x19, true, vy_abi::modifier::CTRL, false);
        shell.key(0x19, false, vy_abi::modifier::CTRL, false);
        shell.pointer_move(page.x + 40.0, page.bottom() - 40.0);
        shell.scroll(0.0, 3.0, true);
        shell.text_input("ab");
        pump(&mut shell);
        assert_eq!(said(&shell, tab, &mut seen), Vec::<String>::new());

        // Tab, or a press, gives the next page the keys.
        if by_tab {
            shell.key(key::TAB, true, 0, false);
            shell.key(key::TAB, false, 0, false);
        } else {
            press_in_page(&mut shell);
        }
        shell.text_input("ab");
        pump(&mut shell);
        let given: &[&str] = if by_tab { &["G"] } else { &["B", "G"] };
        assert_eq!(said(&shell, tab, &mut seen), given, "by tab: {by_tab}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// [`letter_page_wasm`] connected for Ada, with a talk to Bosse (handle 1)
/// and a letter from Cilla the page holds (handle 2), measured at 320 and
/// drawn with `look`: flags, colour and cover; Bosse's wallet, and the
/// letter's height.
fn letter_shown(
    world: &World,
    dir: &Path,
    look: [i32; 3],
) -> (Shell, u32, usize, (Wallet, Receiver<Done>), f32) {
    letter_shown_as(world, dir, look, msg::ART_TEXT, LETTER.as_bytes())
}

/// [`letter_shown`] for a letter Cilla's client seals with `art` and
/// `text`.
fn letter_shown_as(
    world: &World,
    dir: &Path,
    look: [i32; 3],
    art: u8,
    text: &[u8],
) -> (Shell, u32, usize, (Wallet, Receiver<Done>), f32) {
    let (mut shell, tab, mut seen) = sealed_page_connected(world, dir, letter_page_wasm());
    let bosse = talk_to_bosse(&mut shell, tab, &mut seen, world, dir);
    let (mut cilla, heard) = other(world, dir, "cilla");
    let publish = BrevAsk::Device {
        op: msg::OP_PUBLISH,
        challenge: CHALLENGE.to_vec(),
    };
    brev(&mut cilla, &heard, 1, publish);
    let ada = lines(&shell, tab)
        .iter()
        .find_map(|l| l.strip_prefix('v').map(unhex))
        .unwrap();
    let bundle = vy_brev::verify_publication(&ada, ORIGIN, CHALLENGE)
        .unwrap()
        .bundle();
    let ask = BrevAsk::Seal {
        to: msg::TO_BUNDLE,
        recipient: bundle,
        art,
        text: Zeroizing::new(text.to_vec()),
        approved: true,
    };
    let sealed = brev(&mut cilla, &heard, 2, ask);
    give(&mut shell, 4, &sealed[32..]);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    let held = hex(&2i32.to_le_bytes());
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with('v') && l.ends_with(&held)),
        "{lines:?}"
    );
    give(
        &mut shell,
        6,
        &[2i32.to_le_bytes(), 320i32.to_le_bytes()].concat(),
    );
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    let size = lines
        .iter()
        .find_map(|l| l.strip_prefix('z').map(unhex))
        .expect("MSG_SIZE");
    assert_eq!(size[4..8], [0; 4], "{lines:?}");
    let h = i32::from_le_bytes(size[8..12].try_into().unwrap()) as f32 / 100.0;
    let shown: Vec<u8> = [2, look[0], look[1], look[2]]
        .iter()
        .flat_map(|v: &i32| v.to_le_bytes())
        .collect();
    give(&mut shell, 8, &shown);
    assert_eq!(said(&shell, tab, &mut seen), [returned(0)]);
    pump(&mut shell);
    (shell, tab, seen, bosse, h)
}

/// The pixels of the active tab where [`letter_page_wasm`] draws its
/// letter, `h` high.
fn letter_pixels(shell: &mut Shell, h: f32) -> Vec<u8> {
    let page = shell.layout().page;
    let f = shell.frame();
    let (x, y) = (page.x as usize, (page.y + 200.0) as usize);
    (y..y + h as usize)
        .flat_map(|row| {
            let at = (row * f.width as usize + x) * 4;
            f.data[at..at + 320 * 4].to_vec()
        })
        .collect()
}

/// A drag with the primary button over the line of the letter of
/// [`letter_page_wasm`], from `from` to `to` in the page.
fn drag(shell: &mut Shell, h: f32, from: f32, to: f32) {
    let page = shell.layout().page;
    let y = page.y + 200.0 + h / 2.0;
    shell.pointer_move(page.x + from, y);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_move(page.x + to, y);
    shell.pointer_button(button::PRIMARY, false);
    pump(shell);
}

/// The `KEY_DOWN` and `KEY_UP` of Ctrl+`code` as [`letter_page_wasm`]
/// logs them.
fn ctrl_key(code: i32) -> [String; 2] {
    let ctrl = vy_abi::modifier::CTRL;
    [two('k', code, ctrl), two('u', code, ctrl)]
}

/// Ctrl+`code`, down and up; whether the client took the press.
fn press_ctrl(shell: &mut Shell, code: i32) -> bool {
    let ctrl = vy_abi::modifier::CTRL;
    let taken = shell.key(code, true, ctrl, false);
    shell.key(code, false, ctrl, false);
    pump(shell);
    taken
}

/// What the client's row says, if anything, of a letter and the clipboard.
fn row_says(shell: &mut Shell) -> Option<&'static str> {
    shell.frame();
    shell.layout().withheld.map(|w| w.1)
}

/// SPEC-K.4.3, SPEC-K.2.11, SPEC-11.3.13, in the window: in a letter drawn
/// with the flag the user selects by dragging with the primary button, and
/// the client draws the selection over everything the page drew, here an
/// opaque rectangle over the letter. Ctrl+C then puts the selected text in
/// the system's clipboard, and the client's row says so; the page gets
/// neither the press nor the release of C, gets its presses as ever and
/// nothing of what is selected; and the text is one no page is given: Ctrl+V
/// in the page gives it nothing. In a letter without the flag, or drawn
/// with an alpha under half (granskning 0142, fynd 2), a drag selects
/// nothing and Ctrl+C is the page's.
#[test]
fn spec_k_4_3_a_selection_is_copied_by_the_client() {
    use vy_shell::chrome::{COPIED, COPIED_SHORT};
    use vy_shell::shell::hid;
    let cover = 0x8080_80FFu32 as i32;
    for (look, selects) in [
        ([0, 0xFF, 0], false),
        ([1, 0x0000_007F, 0], false),
        ([1, 0xFF, cover], true),
    ] {
        let dir = scratch(&format!("sealed-select-{}-{}", look[0], look[1]));
        let world = World::new();
        let (mut shell, tab, mut seen, _, h) = letter_shown(&world, &dir, look);
        let before = letter_pixels(&mut shell, h);
        let drawn = before.chunks(4).any(|p| p != &before[..4]);
        assert_eq!(drawn, look[2] == 0, "{look:?}: a letter, or the cover");
        shell.set_clipboard_text("tomt");
        drag(&mut shell, h, 1.0, 319.0);
        let selected = letter_pixels(&mut shell, h) != before;
        let copied = press_ctrl(&mut shell, hid::C);
        let lines = said(&shell, tab, &mut seen);
        assert!(
            lines[0].starts_with('p'),
            "the press is the page's: {lines:?}"
        );
        let text = hex(LETTER.as_bytes());
        assert!(lines.iter().all(|l| !l.contains(&text)), "{lines:?}");
        let c = ctrl_key(hid::C);
        if !selects {
            assert!(!selected && !copied, "{look:?}: selected");
            assert_eq!(shell.clipboard_text().as_deref(), Some("tomt"));
            assert!(lines.contains(&c[0]) && lines.contains(&c[1]), "{lines:?}");
            assert_eq!(row_says(&mut shell), None);
            let _ = std::fs::remove_dir_all(&dir);
            continue;
        }
        assert!(selected, "the selection is not drawn over the cover");
        assert!(copied, "Ctrl+C was the page's");
        assert_eq!(shell.clipboard_text().as_deref(), Some(LETTER));
        assert!(
            !lines.contains(&c[0]) && !lines.contains(&c[1]),
            "{lines:?}"
        );
        let says = row_says(&mut shell);
        assert!(
            says == Some(COPIED) || says == Some(COPIED_SHORT),
            "{says:?}"
        );
        // Pasted in the page, it gives the page nothing.
        shell.key(hid::V, true, vy_abi::modifier::CTRL, false);
        pump(&mut shell);
        assert_eq!(said(&shell, tab, &mut seen), Vec::<String>::new());
        // Escape lets the selection go, and Ctrl+C is the page's again.
        shell.key(key::ESCAPE, true, 0, false);
        assert_eq!(letter_pixels(&mut shell, h), before);
        assert!(!shell.key(hid::C, true, vy_abi::modifier::CTRL, false));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// SPEC-K.4.3 (granskning 0142, fynd 4 and 9): after a press in a letter
/// the user may select in, Ctrl+C is the client's, the press and the
/// release of C, whether the drag selected text or ended where there is
/// none: the page learns nothing of the text by what it is given. Ctrl+X
/// copies no letter and is the page's. And of a selection of the page's
/// text and one in a letter, Ctrl+C copies the latest.
#[test]
fn a_letter_selection_tells_the_page_nothing_and_the_latest_wins() {
    use vy_shell::shell::hid;
    let dir = scratch("sealed-select-latest");
    let world = World::new();
    let (mut shell, tab, mut seen, _, h) = letter_shown(&world, &dir, [1, 0xFF, 0]);
    shell.set_clipboard_text("tomt");
    // C down for the page first, then Ctrl while it repeats: the page saw
    // the press, so it gets the release (granskning 0142, fynd C).
    drag(&mut shell, h, 1.0, 319.0);
    assert!(!shell.key(hid::C, true, 0, false));
    assert!(!shell.key(hid::C, true, vy_abi::modifier::CTRL, true));
    shell.key(hid::C, false, vy_abi::modifier::CTRL, false);
    pump(&mut shell);
    let lines = said(&shell, tab, &mut seen);
    assert!(
        lines.contains(&ctrl_key(hid::C)[1]),
        "a key stuck: {lines:?}"
    );
    assert_eq!(shell.clipboard_text().as_deref(), Some("tomt"));
    // Past the end of the line: nothing is selected.
    drag(&mut shell, h, 300.0, 319.0);
    assert!(
        press_ctrl(&mut shell, hid::C),
        "the page would learn the line's end"
    );
    assert_eq!(shell.clipboard_text().as_deref(), Some("tomt"));
    assert_eq!(row_says(&mut shell), None);
    let lines = said(&shell, tab, &mut seen);
    let [down, up] = ctrl_key(hid::C);
    assert!(!lines.contains(&down) && !lines.contains(&up), "{lines:?}");
    drag(&mut shell, h, 1.0, 319.0);
    assert!(!press_ctrl(&mut shell, hid::X), "Ctrl+X copied the letter");
    assert_eq!(shell.clipboard_text().as_deref(), Some("tomt"));
    let lines = said(&shell, tab, &mut seen);
    assert!(lines.contains(&ctrl_key(hid::X)[0]), "{lines:?}");
    // The page's text selected after the letter: Ctrl+C copies it.
    assert!(press_ctrl(&mut shell, hid::A));
    assert!(press_ctrl(&mut shell, hid::C));
    assert_eq!(shell.clipboard_text().as_deref(), Some("synlig kod 1234"));
    // The letter selected after the page's text: Ctrl+C copies it.
    assert!(press_ctrl(&mut shell, hid::A));
    drag(&mut shell, h, 1.0, 319.0);
    assert!(press_ctrl(&mut shell, hid::C));
    assert_eq!(shell.clipboard_text().as_deref(), Some(LETTER));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The id of the request `msg_forward` returned in `lines`.
fn forward_id(lines: &[String]) -> i32 {
    let id = lines.iter().find_map(|l| l.strip_prefix('s')).map(unhex);
    let id = i32::from_le_bytes(id.unwrap().try_into().unwrap());
    assert!(id > 0, "{lines:?}");
    id
}

/// SPEC-K.2.10, SPEC-K.2.16, SPEC-11.3.13, SPEC-K.2.13, in the window:
/// `msg_forward` without an unused press is `E_GESTURE` and asks nothing.
/// On a press the client asks in its own row, naming the site, the account
/// the letter is from and the one it would go to, each with its ID service
/// (granskning 0142, fynd 1), and asks every time. A no is `E_DENIED`, and
/// a yes seals the letter to the talk's recipient as a forward, art 2,
/// naming the account it was first from (fynd 8), while the page gets the
/// bytes of `MSG_SENT` with a handle for the copy and none of the text.
/// The same forward right after is asked about again; after three no's in
/// the instance the client answers `E_DENIED` without asking (fynd 9).
#[test]
fn spec_k_2_10_forward_asks_in_the_clients_row_every_time() {
    let dir = scratch("sealed-forward");
    let world = World::new();
    let (mut shell, tab, mut seen, (mut bosse, heard), _) =
        letter_shown(&world, &dir, [1, 0xFF, 0]);
    let forward = [2i32.to_le_bytes(), 1i32.to_le_bytes()].concat();
    shell.advance_clock(2 * vy_shell::shell::GESTURE_WINDOW_MS);
    give(&mut shell, 7, &forward);
    assert_eq!(said(&shell, tab, &mut seen), [returned(E_GESTURE)]);
    assert_eq!(shell.question(), None);
    let asked = |shell: &mut Shell, seen: &mut usize| {
        press_in_page(shell);
        give(shell, 7, &forward);
        let id = forward_id(&said(shell, tab, seen));
        let question = shell.question().expect("asked");
        let (from, to) = (
            format!("från cilla hos {HOST}"),
            format!("bosse hos {HOST}"),
        );
        for part in ["brev.example", &from, &to] {
            assert!(question.contains(part), "{question}");
        }
        id
    };
    let no = |shell: &mut Shell, seen: &mut usize| {
        let id = asked(shell, seen);
        answer(shell, false);
        assert_eq!(said_at_least(shell, tab, seen, 1), [two('m', id, E_DENIED)]);
    };
    no(&mut shell, &mut seen);
    let id = asked(&mut shell, &mut seen);
    answer(&mut shell, true);
    let lines = said_at_least(&mut shell, tab, &mut seen, 2);
    assert_eq!(lines[0], two('m', id, 0));
    assert!(!lines[1].contains(&hex(LETTER.as_bytes())));
    let sent = unhex(lines[1].strip_prefix('v').expect("MSG_SENT's bytes"));
    assert_eq!(sent[16..20], 3i32.to_le_bytes(), "a handle for the copy");
    let envelope = sent[38..].to_vec();
    let opened = brev(&mut bosse, &heard, 2, BrevAsk::Open { envelope });
    let first = [&[5u8][..], b"cilla", &[HOST.len() as u8], HOST.as_bytes()].concat();
    let art = opened.len() - (4 + first.len() + LETTER.len()) - 1;
    assert_eq!(opened[art], vy_id::brev::ART_FORWARD, "not as Ada's own");
    assert!(opened.ends_with(&[&first[..], LETTER.as_bytes()].concat()));
    no(&mut shell, &mut seen);
    no(&mut shell, &mut seen);
    // Three no's: the client asks no more in this instance.
    press_in_page(&mut shell);
    give(&mut shell, 7, &forward);
    let lines = said_at_least(&mut shell, tab, &mut seen, 3);
    assert_eq!(shell.question(), None);
    assert_eq!(lines[2], two('m', forward_id(&lines), E_DENIED));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-K.2.16, SPEC-11.3.13 (granskning 0142, fynd B): the account a
/// forward the user got was first from is only its sender's word. The
/// question before it is forwarded again names the account that sent it
/// too.
#[test]
fn a_forward_forwarded_again_names_who_sent_it() {
    let dir = scratch("sealed-forward-again");
    let world = World::new();
    let first = [
        &[4u8][..],
        b"dora",
        &[HOST.len() as u8],
        HOST.as_bytes(),
        LETTER.as_bytes(),
    ];
    let art = vy_id::brev::ART_FORWARD;
    let (mut shell, _, _, _, _) = letter_shown_as(&world, &dir, [1, 0xFF, 0], art, &first.concat());
    press_in_page(&mut shell);
    give(
        &mut shell,
        7,
        &[2i32.to_le_bytes(), 1i32.to_le_bytes()].concat(),
    );
    let question = shell.question().expect("asked");
    let (first, sent) = (
        format!("från dora hos {HOST}"),
        format!("cilla hos {HOST} skickade"),
    );
    assert!(
        question.contains(&first) && question.contains(&sent),
        "{question}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-K.2.10, SPEC-K.2.13 (granskning 0142, fynd 7): the window tries the
/// press itself before it asks. A forward that a tab process asks for
/// without the user's press, as a taken-over one could, gets no question
/// and is refused; after the user's press in the page, the same asks.
#[test]
fn a_forward_a_tab_process_forges_without_a_press_asks_nothing() {
    let dir = scratch("sealed-forge");
    let world = World::new();
    let (mut shell, tab, _, _, _) = letter_shown(&world, &dir, [1, 0xFF, 0]);
    let forge = |shell: &mut Shell, id: i32| {
        let generation = shell.tab_generation(tab);
        let kind = vy_runtime::MsgKind::Forward.code();
        let bytes = [2i32.to_le_bytes(), 1i32.to_le_bytes()].concat();
        let ask = ToShell::MsgRequest { id, kind, bytes };
        shell.handle(Incoming::Tab(tab, generation, Inbound::Message(ask)));
        pump(shell);
    };
    shell.advance_clock(2 * vy_shell::shell::GESTURE_WINDOW_MS);
    forge(&mut shell, 900);
    assert_eq!(shell.question(), None, "asked without a press");
    assert!(shell
        .tab_logs(tab)
        .iter()
        .any(|l| l.contains("msg_forward 900: E_DENIED")));
    press_in_page(&mut shell);
    forge(&mut shell, 901);
    assert!(shell.question().is_some(), "no question after a press");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every file under `root`.
fn files(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => files(&e.path()),
            _ => vec![e.path()],
        })
        .collect()
}

/// SPEC-9.5.7, SPEC-K.2.2: sealed text is kept per instance, in the
/// window's process. A second tab of the same page, and the tab once the
/// page is left, get nothing of the instance's letter: a list from a tab
/// process that draws its handle anyway is drawn without it. No file in
/// the client's own folder, where it keeps the identity as a window does
/// (granskning 0142, fynd 6), or the other wallets', holds a letter's text
/// or a draft, nor does a tab's log in devtools or anything the page was
/// given, which is what a recording of devtools holds (it is written from
/// what the window sends the tab process, `process::write_from_shell`).
/// Which origins are sealed is kept beside the answers about capabilities,
/// in their file in that folder, and a logout, which forgets every yes
/// about who the user is, does not forget it.
#[test]
fn spec_9_5_7_sealed_text_is_never_on_disk() {
    const DRAFT: &str = "utkast 0815";
    let dir = scratch("sealed-disk");
    let world = World::new();
    let (mut shell, tab, _, _, h) = letter_shown(&world, &dir, [1, 0xFF, 0]);
    let page = shell.layout().page;
    click_at(&mut shell, Rect::new(page.x, page.y + 100.0, 300.0, 40.0));
    shell.text_input(DRAFT);
    pump(&mut shell);
    let mut logs = [shell.tab_logs(tab), lines(&shell, tab)].concat();
    let drawn = letter_pixels(&mut shell, h);
    assert!(drawn.chunks(4).any(|p| p != &drawn[..4]), "no letter drawn");
    let list = |shell: &mut Shell, tab: u32| {
        let mut dl = vy_dl::DisplayList::new();
        dl.begin().unwrap();
        let letter = vy_dl::Letter {
            x: 0.0,
            y: 200.0,
            w: 320.0,
            h,
            letter: 2,
            look: 1,
            color: 0xff,
            flags: 1,
        };
        dl.letter(&letter).unwrap();
        dl.end().unwrap();
        let frame = ToShell::Frame {
            display_list: dl.bytes().to_vec(),
            styles: Vec::new(),
            wants_more: false,
            over_budget: false,
        };
        let generation = shell.tab_generation(tab);
        shell.handle(Incoming::Tab(tab, generation, Inbound::Message(frame)));
        let pixels = letter_pixels(shell, h);
        assert!(pixels.chunks(4).all(|p| p == &pixels[..4]), "tab {tab}");
    };
    let sealed = r#", "capabilities": {"messaging": {"sealed": true}}"#;
    let second = shell.open_tab_loaded(page_of("brev.example", "1.8", sealed, letter_page_wasm()));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    list(&mut shell, second);
    logs.extend(shell.tab_logs(second));
    shell.close_tab(second);
    shell.navigate_tab(tab, telling_file(&dir), true);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    list(&mut shell, tab);

    let data = shell.recordings_dir().parent().unwrap().to_path_buf();
    assert_eq!(data, dir.join("data"));
    let written = files(&dir);
    assert!(
        written.contains(&data.join("identity")),
        "nothing of the client's in its folder: {written:?}"
    );
    for secret in [LETTER, DRAFT] {
        for path in &written {
            let bytes = std::fs::read(path).unwrap_or_default();
            let found = bytes.windows(secret.len()).any(|w| w == secret.as_bytes());
            assert!(!found, "{secret:?} in {}", path.display());
        }
        let text = hex(secret.as_bytes());
        assert!(
            logs.iter()
                .all(|l| !l.contains(secret) && !l.contains(&text)),
            "{logs:?}"
        );
    }

    let path = data.join("grants.txt");
    let mut grants = vy_shell::grants::GrantStore::open(&path);
    grants.set(ORIGIN, "net", true);
    grants.set_messaging(ORIGIN, Some([1; 16]));
    grants.seal(ORIGIN);
    grants.forget_identity_yeses();
    let again = vy_shell::grants::GrantStore::open(&path);
    assert!(again.is_sealed(ORIGIN), "forgotten at a logout");
    assert_eq!(again.messaging(ORIGIN, Some(&[1; 16])), None);
    assert_eq!(again.decision(ORIGIN, "net"), Some(true));
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains(&format!("{ORIGIN}\tsealed\n")), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-11.3.13, SPEC-K.2.16: the spec has the client's own words for the
/// row after a letter's selection is copied, for the answers before a
/// forward, and for the line a forward is shown with.
#[test]
fn the_spec_has_the_clients_words_for_a_copy_and_a_forward() {
    use vy_shell::chrome::{COPIED, COPIED_SHORT};
    let spec = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SPEC.md"))
        .unwrap();
    let line = |id: &str| {
        let start = format!("- **[{id}]**");
        spec.lines()
            .find(|l| l.starts_with(&start))
            .unwrap()
            .to_string()
    };
    let row = line("SPEC-11.3.13");
    for words in [COPIED, COPIED_SHORT, "att skicka och att avbryta"] {
        assert!(
            row.contains(&format!("\"{words}\"")) || row.contains(words),
            "{words}"
        );
    }
    let account = ("{namn}".to_string(), "{tjänst}".to_string());
    let first = vy_sealed::forward_line(&account);
    assert!(line("SPEC-K.2.16").contains(first.trim_end()), "{first}");
}
