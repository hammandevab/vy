//! Full screen in the shell's window (SPEC-11.3.9), tried through the
//! shell's model without a window and through the chrome's own drawing.
//! The helpers are those of `review_0070.rs`, copied. The tests stand
//! here and not in `vy-shell` because that crate is near its size
//! (SPEC-12.3.1).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vy_abi::{button, key};
use vy_id::keep::Keep;
use vy_id::wallet::world::World;
use vy_manifest::{Draft, SigningKey};
use vy_render::TextEngine;
use vy_shell::address::AddressField;
use vy_shell::chrome::{
    bare_line, draw, Layout, PageView, Rect, Styles, TabInfo, View, LOCKED, SOUNDS, TAB_STRIP_H,
};
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::LoadedPage;
use vy_shell::process::Inbound;
use vy_shell::shell::{hid, Incoming, Shell};

const TIMEOUT: Duration = Duration::from_secs(60);
/// What the page of these tests paints everywhere it can.
const RED: [u8; 4] = [0xFF, 0, 0, 0xFF];
const W: f32 = 800.0;
const H: f32 = 600.0;

/// A page that paints all it can red and asks who the user is at every
/// event of the kind `ask` (5: a `KEY_DOWN`; 0: never).
fn asking_wasm(ask: u8) -> Vec<u8> {
    let wat = r#"(module
        (import "vy" "dl_begin" (func $dl_begin (result i32)))
        (import "vy" "dl_end" (func $dl_end (result i32)))
        (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
        (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
        (memory (export "memory") 2)
        (data (i32.const 16) "question-from-the-server")
        (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
        (func (export "vy_frame") (param i32) (result i32)
            (drop (call $dl_begin))
            (drop (call $dl_rect (f32.const -4000) (f32.const -4000) (f32.const 12000)
                (f32.const 12000) (f32.const 0) (i32.const 0xFF0000FF)))
            (drop (call $dl_end))
            i32.const 0)
        (func (export "vy_event") (param $k i32) (param i32 i32 i32 i32) (result i32)
            (if (i32.eq (local.get $k) (i32.const ASK)) (then
                (drop (call $sign (i32.const 16) (i32.const 24)))))
            i32.const 0)
        (func (export "vy_resize") (param i32 i32 f32))
        (func (export "vy_suspend") (result i32) i32.const 0)
        (func (export "vy_alloc") (param i32) (result i32) i32.const 65536))"#;
    wat::parse_str(wat.replace("ASK", &ask.to_string())).unwrap()
}

fn page_at(authority: &str, ask: u8) -> LoadedPage {
    let wasm = asking_wasm(ask);
    let draft = Draft::from_json(
        r#"{"abi": "1.4", "name": "Spel", "summary": "s", "lang": "sv", "memory_max": 32,
            "published": "2026-12-11", "capabilities": {"identity": {}}}"#,
    )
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
    let dir = std::env::temp_dir().join(format!("vy-helskarm-{tag}-{}", std::process::id()));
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

/// A shell 800 wide that holds an identity, with the page at
/// `spel.example` in a tab.
fn shell_with_page(tag: &str, ask: u8) -> (Shell, u32, PathBuf) {
    let dir = scratch(tag);
    let world = World::new();
    let mut shell = headless_shell(None, W, H, 1.0).unwrap();
    shell.start_wallet(
        Keep::at(dir.join("identity")),
        world.connect(),
        world.clock(),
    );
    until(&mut shell, "the wallet", |s| s.wallet_known());
    shell.set_focused(true);
    let tab = shell.open_tab_loaded(page_at("spel.example", ask));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    pump(&mut shell);
    (shell, tab, dir)
}

fn done(shell: Shell, dir: &Path) {
    shell.shutdown();
    let _ = std::fs::remove_dir_all(dir);
}

fn click(shell: &mut Shell, x: f32, y: f32) {
    shell.pointer_move(x, y);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
}

fn click_at(shell: &mut Shell, r: Rect) {
    click(shell, r.x + r.w / 2.0, r.y + r.h / 2.0);
}

fn tap(shell: &mut Shell, code: i32) {
    shell.key(code, true, 0, false);
    shell.key(code, false, 0, false);
}

fn say(shell: &mut Shell, tab: u32, message: Inbound) {
    let generation = shell.tab_generation(tab);
    shell.handle(Incoming::Tab(tab, generation, message));
    pump(shell);
}

fn seen(shell: &mut Shell) -> Layout {
    shell.frame();
    shell.layout().clone()
}

/// The page is given the mouse lock: a press in it and its request, and
/// the window holds the pointer.
fn locked(shell: &mut Shell, tab: u32) {
    let page = seen(shell).page;
    click(shell, page.x + 40.0, page.bottom() - 40.0);
    pump(shell);
    say(shell, tab, Inbound::Message(ToShell::PointerLock(true)));
    assert!(shell.pointer_locked(), "the lock is given");
    shell.lock_held();
    pump(shell);
}

/// SPEC-11.3.9: F11 and the button at the right of the tab strip take
/// the window to full screen and back; a key held down is one press.
#[test]
fn spec_11_3_9_the_user_goes_to_full_screen_and_back() {
    let (mut shell, _, dir) = shell_with_page("keys", 0);
    assert!(!shell.fullscreen());
    tap(&mut shell, hid::F11);
    assert!(shell.fullscreen());
    shell.key(hid::F11, true, 0, true);
    assert!(shell.fullscreen(), "a held F11 is one press");
    tap(&mut shell, hid::F11);
    assert!(!shell.fullscreen());
    let b = seen(&mut shell).fullscreen;
    assert!(
        b.w > 0.0 && b.right() <= W && b.bottom() <= TAB_STRIP_H,
        "the button in the tab strip: {b:?}"
    );
    click_at(&mut shell, b);
    assert!(shell.fullscreen());
    let b = seen(&mut shell).fullscreen;
    click_at(&mut shell, b);
    assert!(!shell.fullscreen());
    done(shell, &dir);
}

/// SPEC-11.3.9, SPEC-E.2.5: in full screen with the mouse locked the
/// page has the whole window, and the line at the top names the page's
/// host and says that the mouse is locked and Escape lets it go; the
/// page's red is everywhere but there. Escape gives the rows back, and
/// with them the button that leaves full screen. Out of full screen a
/// lock leaves the rows where they are.
#[test]
fn spec_11_3_9_in_full_screen_the_locked_page_has_the_window() {
    let (mut shell, tab, dir) = shell_with_page("lock", 0);
    locked(&mut shell, tab);
    let rows = seen(&mut shell);
    assert!(
        rows.chrome_h > 0.0 && rows.bare.is_none(),
        "not in full screen"
    );
    tap(&mut shell, key::ESCAPE);
    pump(&mut shell);
    tap(&mut shell, hid::F11);
    let open = seen(&mut shell);
    assert_eq!(open.chrome_h, rows.chrome_h, "unlocked, the rows stand");
    locked(&mut shell, tab);
    let bare = seen(&mut shell);
    assert_eq!(bare.chrome_h, 0.0);
    assert_eq!(bare.page, Rect::new(0.0, 0.0, W, H));
    let (line_at, line) = bare.bare.clone().expect("the line at the top");
    assert!(
        line.starts_with("spel.example") && line.contains(LOCKED),
        "{line}"
    );
    assert_eq!(bare.locked, Some(line_at));
    assert!(line_at.y < 10.0 && (line_at.x + line_at.w / 2.0 - W / 2.0).abs() < 1.0);
    // The page's own pixels where the rows were, and the shell's line
    // over them where it stands.
    let frame = shell.frame().clone();
    assert_eq!(frame.pixel(4, 4), Some(RED), "the page at the top left");
    assert_eq!(
        frame.pixel((W - 4.0) as u32, 40),
        Some(RED),
        "and at the right"
    );
    let (cx, cy) = (line_at.x + 3.0, line_at.y + line_at.h / 2.0);
    assert_ne!(
        frame.pixel(cx as u32, cy as u32),
        Some(RED),
        "the line over the page"
    );
    // Escape: the lock is the user's again, and the rows are back.
    tap(&mut shell, key::ESCAPE);
    pump(&mut shell);
    assert!(!shell.pointer_locked());
    let back = seen(&mut shell);
    assert_eq!(back.chrome_h, rows.chrome_h);
    assert!(back.bare.is_none());
    click_at(&mut shell, back.fullscreen);
    assert!(!shell.fullscreen(), "the button leaves full screen");
    done(shell, &dir);
}

/// SPEC-11.3.9, SPEC-11.3.8: a question the shell asks brings the rows
/// back, even in full screen with the page holding the lock: the
/// question stands in its row, where no page draws.
#[test]
fn spec_11_3_9_a_question_brings_the_rows_back() {
    let (mut shell, tab, dir) = shell_with_page("question", 5);
    tap(&mut shell, hid::F11);
    locked(&mut shell, tab);
    assert_eq!(seen(&mut shell).chrome_h, 0.0);
    // A key: the page asks who the user is.
    tap(&mut shell, 0x04);
    pump(&mut shell);
    assert!(shell.question().is_some(), "the page asked");
    let asked = seen(&mut shell);
    assert!(asked.chrome_h > 0.0 && asked.bare.is_none());
    assert!(asked.dialog.is_some_and(|d| d.bottom() <= asked.page.y));
    done(shell, &dir);
}

/// SPEC-11.3.9, SPEC-F.2.8: the line says that the page sounds, or that
/// it is silenced, as the mark in the address row does; the chrome under
/// it draws nothing of the rows, and the line fits a narrow window.
#[test]
fn spec_11_3_9_the_line_says_what_the_rows_would() {
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    let tabs = vec![TabInfo {
        id: 1,
        title: "Spel".into(),
        loading: false,
    }];
    let mut address = AddressField::default();
    address.set_committed("vy://spel.example/");
    for width in [480.0, W, 1920.0] {
        let view = View {
            listening: None,
            volume: 100,
            width,
            height: H,
            tabs: &tabs,
            active: 0,
            address: &address,
            can_back: false,
            can_forward: false,
            restricted: false,
            restriction: None,
            sandbox: None,
            inaccessible: false,
            needs_gpu: false,
            too_slow: false,
            locked: true,
            sealed_box: false,
            withheld: None,
            close_again: false,
            sound: Some(false),
            loading: false,
            badges: &[],
            ask: None,
            page: PageView::Page,
            zoom: 1.0,
            find: false,
            devtools: false,
            account: None,
            panel: None,
            fullscreen: true,
            bare: Some("spel.example"),
        };
        let (_, layout) = draw(&view, &mut text, &styles);
        let (r, line) = layout.bare.expect("the line");
        assert_eq!(line, bare_line("spel.example", Some(false), false));
        assert!(line.contains(SOUNDS), "{line}");
        assert!(r.x >= 0.0 && r.right() <= width, "{width}: {r:?}");
        assert_eq!(layout.page, Rect::new(0.0, 0.0, width, H));
        assert!(layout.tabs.is_empty(), "no tab strip under the line");
    }
    assert_ne!(
        bare_line("a", Some(true), false),
        bare_line("a", Some(false), false)
    );
    assert!(bare_line("a", None, true).ends_with("begränsat läge"));
    assert_eq!(bare_line("a", None, false), format!("a · {LOCKED}"));
}
