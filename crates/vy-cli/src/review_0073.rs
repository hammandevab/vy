//! Review 0073 (docs/reviews/0073-helskarm.md): full screen in the
//! shell's window (SPEC-11.3.9). Tried through the shell's model without
//! a window, as the author's `fullscreen_tests.rs` and review 0071 try it,
//! and through the chrome's own drawing. The helpers are copied from
//! those files; the page of these tests paints its own area or all it
//! can, logs the kinds of events it is given, says when it is told a new
//! size, and asks who the user is when told to. The tests stand here and
//! not in `vy-shell` because that crate is near its size (SPEC-12.3.1).
//!
//! A test that is ignored is red on the branch and names its finding; it
//! asks for the right behaviour, and turns green when the finding is
//! fixed. The others hold, and are the evidence for what the review page
//! says holds.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vy_abi::{button, key, modifier};
use vy_id::keep::Keep;
use vy_id::wallet::world::World;
use vy_manifest::{Draft, SigningKey};
use vy_render::{RgbaImage, TextEngine};
use vy_shell::address::AddressField;
use vy_shell::chrome::{
    draw, Layout, PageView, Rect, Styles, TabInfo, View, ADDRESS_H, LOCKED, SILENCED, SOUNDS,
    TAB_STRIP_H,
};
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::LoadedPage;
use vy_shell::process::Inbound;
use vy_shell::shell::{hid, Incoming, Shell};

const TIMEOUT: Duration = Duration::from_secs(60);
/// What the page of these tests paints.
const RED: [u8; 4] = [0xFF, 0, 0, 0xFF];
const W: f32 = 800.0;
const H: f32 = 600.0;
/// The tab strip and the address row.
const ROWS_H: f32 = TAB_STRIP_H + ADDRESS_H;
/// The events the page logs: a press and its release, a key and its
/// release (their bits by `vy_abi::event`).
const PRESSES_AND_KEYS: u32 = 1 << 2 | 1 << 3 | 1 << 5 | 1 << 6;
/// A long name, as anybody can register one: what it starts with is the
/// part its owner chose to be read.
const LONG: &str = "bank.example.com.secure-login.attacker.example";
/// One longer: at 480 points the line is this name's start and nothing
/// else.
const LONGER: &str = "bank.example.com.secure-login.kundtjanst-och-support.attacker.example";
/// U, at which the page lets go of the lock itself.
const KEY_U: i32 = 0x18;

// ---- a page, a shell and a user ----------------------------------------

/// A page that paints red: all it can when `all`, else its own area as
/// it was last told it (`vy_init`, `vy_resize`). It asks for the mouse
/// lock at every press of a button in it, as a game does, and lets go
/// of it itself at the key U. It logs "full" when it is told a size as
/// high as the window and "rows" when told another, logs the kind of
/// every event whose bit is in `log` ("e05" for a `KEY_DOWN`), and asks
/// who the user is at every event of the kind `ask` (5: a `KEY_DOWN`;
/// 0: never).
fn page_wasm(all: bool, ask: u8, log: u32) -> Vec<u8> {
    let wat = r#"(module
        (import "vy" "dl_begin" (func $dl_begin (result i32)))
        (import "vy" "dl_end" (func $dl_end (result i32)))
        (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
        (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
        (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
        (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
        (memory (export "memory") 2)
        (data (i32.const 16) "question-from-the-server")
        (data (i32.const 48) "full")
        (data (i32.const 56) "rows")
        (data (i32.const 64) "e00e01e02e03e04e05e06e07e08e09e10e11e12e13e14e15")
        (global $w (mut i32) (i32.const 0))
        (global $h (mut i32) (i32.const 0))
        (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
            (global.set $w (local.get 1))
            (global.set $h (local.get 2))
            i32.const 0)
        (func (export "vy_frame") (param i32) (result i32)
            (drop (call $dl_begin))
            (if (i32.const ALL)
                (then (drop (call $dl_rect (f32.const -4000) (f32.const -4000)
                    (f32.const 12000) (f32.const 12000) (f32.const 0) (i32.const 0xFF0000FF))))
                (else (drop (call $dl_rect (f32.const 0) (f32.const 0)
                    (f32.convert_i32_s (global.get $w)) (f32.convert_i32_s (global.get $h))
                    (f32.const 0) (i32.const 0xFF0000FF)))))
            (drop (call $dl_end))
            i32.const 0)
        (func (export "vy_event") (param $k i32) (param i32 i32 i32 i32) (result i32)
            (if (i32.lt_u (local.get $k) (i32.const 16)) (then
                (if (i32.and (i32.shl (i32.const 1) (local.get $k)) (i32.const LOG))
                    (then (drop (call $log (i32.const 1)
                        (i32.add (i32.const 64) (i32.mul (local.get $k) (i32.const 3)))
                        (i32.const 3)))))))
            (if (i32.eq (local.get $k) (i32.const ASK)) (then
                (drop (call $sign (i32.const 16) (i32.const 24)))))
            (if (i32.eq (local.get $k) (i32.const 2)) (then
                (drop (call $lock (i32.const 1)))))
            (if (i32.and (i32.eq (local.get $k) (i32.const 5)) (i32.eq (local.get 1) (i32.const 0x18)))
                (then (drop (call $lock (i32.const 0)))))
            i32.const 0)
        (func (export "vy_resize") (param $width i32) (param $height i32) (param f32)
            (global.set $w (local.get $width))
            (global.set $h (local.get $height))
            (if (i32.eq (local.get $height) (i32.const HEIGHT))
                (then (drop (call $log (i32.const 1) (i32.const 48) (i32.const 4))))
                (else (drop (call $log (i32.const 1) (i32.const 56) (i32.const 4))))))
        (func (export "vy_suspend") (result i32) i32.const 0)
        (func (export "vy_alloc") (param i32) (result i32) i32.const 65536))"#;
    wat::parse_str(
        wat.replace("ALL", &u8::from(all).to_string())
            .replace("ASK", &ask.to_string())
            .replace("LOG", &log.to_string())
            .replace("HEIGHT", &(H as i32).to_string()),
    )
    .unwrap()
}

/// The page at `vy://<authority>/`, signed and verified: trusted, and
/// allowed to ask who the user is.
fn page(authority: &str, all: bool, ask: u8, log: u32) -> LoadedPage {
    let wasm = page_wasm(all, ask, log);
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

/// The page as one in restricted mode (SPEC-7.4.3), its publisher not
/// confirmed when `unconfirmed` (SPEC-7.4.7): what the fetch gives when
/// `_vy.<host>` has no record.
fn restricted(authority: &str, unconfirmed: bool) -> LoadedPage {
    let mut page = page(authority, true, 0, 0);
    page.trusted = false;
    page.restriction = Some(vy_proto::Restriction::DnsNoRecord {
        name: format!("_vy.{authority}"),
    });
    page.unconfirmed = unconfirmed.then(|| "a".repeat(64));
    for (_, grant) in &mut page.verdicts {
        *grant = vy_manifest::Grant::Denied;
    }
    page
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-review-0073-{tag}-{}", std::process::id()));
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

/// A headless shell `width` wide at `scale`, with the window's focus,
/// and `page` in a tab, running.
fn shell_with(page: LoadedPage, width: f32, scale: f32) -> (Shell, u32) {
    let mut shell = headless_shell(None, width, H, scale).unwrap();
    shell.set_focused(true);
    let tab = shell.open_tab_loaded(page);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    pump(&mut shell);
    assert_eq!(shell.tab_status(tab), "running");
    (shell, tab)
}

/// The same, with an identity held as a window's shell holds one: for
/// the login and a page that asks who the user is.
fn shell_with_id(tag: &str, page: LoadedPage) -> (Shell, u32, PathBuf) {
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
    let tab = shell.open_tab_loaded(page);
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

/// A key down and up, as the user's hand makes it.
fn tap(shell: &mut Shell, code: i32, modifiers: i32) {
    shell.key(code, true, modifiers, false);
    shell.key(code, false, modifiers, false);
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

/// What the window does before it draws: it asks whether the pointer is
/// still to be held, which lets go of a lock its tab may no longer hold
/// (SPEC-E.2.4), and then takes the frame.
fn settled(shell: &mut Shell) -> Layout {
    shell.pointer_locked();
    seen(shell)
}

/// The page is given the mouse lock: a press in it, the page's request,
/// and the window holds the pointer.
fn locked(shell: &mut Shell, tab: u32) {
    let page = seen(shell).page;
    click(shell, page.x + 40.0, page.bottom() - 40.0);
    pump(shell);
    assert!(shell.pointer_locked(), "the lock is given to tab {tab}");
    shell.lock_held();
    pump(shell);
}

/// The rows stand: the tab strip, the address row and the button.
fn rows(layout: &Layout) -> bool {
    layout.chrome_h >= ROWS_H
        && layout.bare.is_none()
        && !layout.tabs.is_empty()
        && layout.fullscreen.w > 0.0
}

/// The rows have given way and the line stands.
fn bare(layout: &Layout) -> bool {
    layout.chrome_h == 0.0 && layout.bare.is_some()
}

/// What the page of `tab` has logged, in order.
fn logged(shell: &Shell, tab: u32) -> Vec<String> {
    shell
        .tab_logs(tab)
        .iter()
        .filter_map(|l| l.strip_prefix("[module info] ").map(str::to_string))
        .collect()
}

/// How many `KEY_DOWN` the page of `tab` has been given.
fn keys_down(shell: &Shell, tab: u32) -> usize {
    logged(shell, tab).iter().filter(|l| *l == "e05").count()
}

/// The sizes the page of `tab` has been told since it was loaded.
fn sizes(shell: &Shell, tab: u32) -> Vec<String> {
    logged(shell, tab)
        .into_iter()
        .filter(|l| l == "full" || l == "rows")
        .collect()
}

/// Escape until the address field lets go of the keys: the first one
/// lets go of a lock, if there is one (SPEC-E.2.4).
fn blur_address(shell: &mut Shell) {
    for _ in 0..3 {
        if shell.address().focused() {
            tap(shell, key::ESCAPE, 0);
        }
    }
    assert!(!shell.address().focused());
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// The physical pixels of `r` at `scale`, `inset` pixels in from each
/// edge (negative: out).
fn physical_rect(r: Rect, scale: f32, inset: i64) -> (i64, i64, i64, i64) {
    (
        (r.x * scale).floor() as i64 + inset,
        (r.y * scale).floor() as i64 + inset,
        (r.right() * scale).ceil() as i64 - inset,
        (r.bottom() * scale).ceil() as i64 - inset,
    )
}

fn inside(x: i64, y: i64, (x0, y0, x1, y1): (i64, i64, i64, i64)) -> bool {
    x >= x0 && x < x1 && y >= y0 && y < y1
}

// ---- the chrome's own drawing -----------------------------------------

fn chrome() -> (TextEngine, Styles) {
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    (text, styles)
}

fn tabs(n: usize) -> Vec<TabInfo> {
    (1..=n)
        .map(|i| TabInfo {
            id: i as u32,
            title: format!("Flik {i}"),
            loading: false,
        })
        .collect()
}

fn committed(text: &str) -> AddressField {
    let mut field = AddressField::default();
    field.set_committed(text);
    field
}

/// The chrome of a window `width` wide in full screen, with a page in
/// it and nothing else: the tests add what they try.
fn view<'a>(tabs: &'a [TabInfo], address: &'a AddressField, width: f32) -> View<'a> {
    View {
        width,
        height: H,
        tabs,
        active: 0,
        address,
        can_back: false,
        can_forward: false,
        restricted: false,
        restriction: None,
        sandbox: None,
        inaccessible: false,
        needs_gpu: false,
        too_slow: false,
        locked: false,
        sealed_box: false,
        withheld: None,
        close_again: false,
        sound: None,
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
        bare: None,
    }
}

/// True when the name at the start of `line` is `host` whole, or its
/// end from a dot with the last label whole: never its start
/// (SPEC-11.3.8 for every other place that names the site).
fn names_by_end(host: &str, line: &str) -> bool {
    let shown = line.split(" · ").next().unwrap_or("");
    let last = host.rsplit('.').next().unwrap_or(host);
    // (Or as the address row shows a name too long for it, SPEC-11.3.8:
    // the end that names the site, and the start of its one label before
    // the top domain; changed by the author, who made the line show the
    // host as the row does.)
    shown == host
        || (shown.starts_with('…') && shown.ends_with(&format!(".{last}")))
        || (8..host.chars().count()).any(|k| vy_shell::chrome::host_tail(host, k) == shown)
}

// ---- what does not hold ------------------------------------------------

/// Finding 1. SPEC-11.3.9: "sidan får hela fönstret"; SPEC-5.1.4: the
/// page is told its new size. When the rows give way the page's area
/// grows from the rows down to the whole window, and back when they
/// return, but the page is not told (`show_active` is not called when
/// the lock comes or goes): it goes on drawing for the area under the
/// rows, and the window's lowest 78 points are left without it. The
/// page here paints its own area as it was told it; in full screen with
/// the lock its last size must be the window's ("full"), and the
/// window's bottom must be its red; after Escape it must be told the
/// smaller area again ("rows").
#[test]
fn review_0073_the_page_is_told_it_has_the_whole_window() {
    let (mut shell, tab) = shell_with(page("spel.example", false, 0, 0), W, 1.0);
    tap(&mut shell, hid::F11, 0);
    assert!(rows(&seen(&mut shell)));
    let frame = shell.frame().clone();
    assert_eq!(
        frame.pixel(4, H as u32 - 4),
        Some(RED),
        "with the rows the page reaches the window's bottom"
    );
    locked(&mut shell, tab);
    let layout = seen(&mut shell);
    assert!(bare(&layout));
    assert_eq!(layout.page, Rect::new(0.0, 0.0, W, H));
    let frame = shell.frame().clone();
    let told = sizes(&shell, tab);
    let bottom = frame.pixel(4, H as u32 - 4);
    let middle = frame.pixel(W as u32 / 2, (H - ROWS_H / 2.0) as u32);
    assert!(
        told.last().map(String::as_str) == Some("full") && bottom == Some(RED),
        "the rows have given way, and the page is told {told:?}; at the window's bottom left \
         {bottom:?}, at the middle of the lowest {ROWS_H} points {middle:?}"
    );
    tap(&mut shell, key::ESCAPE, 0);
    pump(&mut shell);
    assert!(rows(&seen(&mut shell)));
    let told = sizes(&shell, tab);
    assert_eq!(
        told.last().map(String::as_str),
        Some("rows"),
        "the rows are back, and the page is told {told:?}"
    );
    shell.shutdown();
}

/// Finding 2. SPEC-11.3.9 with SPEC-E.2.5 and SPEC-F.2.8 (both frozen):
/// the line says the page's host, that the mouse is locked and Escape
/// lets it go, and that the page sounds or is silenced. The line is cut
/// at its end to fit the window (`fit`), so a long host pushes out
/// first the sound and then "musen är låst · Esc släpper", and a host
/// longer still is shown by its start. SPEC-11.3.8 says of every other
/// place that names the site that a long name is shown by its end and
/// never by its start, "som vem som helst väljer". The line is the one
/// thing of the client's on the screen while the rows have given way.
/// Here every line, at every width from 480 and with each sound mark,
/// must hold both marks whole and name the host whole or by its end.
#[test]
fn review_0073_the_line_names_a_long_host_by_its_end_and_keeps_its_marks() {
    let (mut text, styles) = chrome();
    let tabs = tabs(1);
    let address = committed("vy://spel.example/");
    let long_label = format!("{}.example", "a".repeat(63));
    let longest = format!("{0}.{0}.{0}.{0}.example", "b".repeat(60));
    let hosts = [
        "spel.example",
        "spel.example:8443",
        LONG,
        LONGER,
        "konto.bank.example.verifiering-av-ditt-konto.example",
        &long_label,
        &longest,
    ];
    let mut wrong = Vec::new();
    for host in hosts {
        for width in [480.0, 640.0, 800.0, 1280.0, 1920.0] {
            for sound in [None, Some(false), Some(true)] {
                let mut v = view(&tabs, &address, width);
                v.locked = true;
                v.sound = sound;
                v.bare = Some(host);
                let (_, layout) = draw(&v, &mut text, &styles);
                let (r, line) = layout.bare.expect("the line");
                let mark = sound.map(|s| if s { SILENCED } else { SOUNDS });
                let whole = line.contains(LOCKED) && mark.is_none_or(|m| line.contains(m));
                if !whole || !names_by_end(host, &line) || r.x < 0.0 || r.right() > width {
                    wrong.push(format!("{width}: {line:?}"));
                }
            }
        }
    }
    // And through the shell, with the page at the longer name.
    let (mut shell, tab) = shell_with(page(LONGER, true, 0, 0), 480.0, 1.0);
    tap(&mut shell, hid::F11, 0);
    locked(&mut shell, tab);
    let (_, line) = seen(&mut shell).bare.expect("the line");
    if !line.contains(LOCKED) || !names_by_end(LONGER, &line) {
        wrong.push(format!("the shell, 480: {line:?}"));
    }
    shell.shutdown();
    assert!(
        wrong.is_empty(),
        "{} lines lose a mark or show the name by its start:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Finding 4. SPEC-11.3.9: "knappen längst till höger i flikraden".
/// The tabs leave 96 points at the right for "+" and the button, but
/// each tab takes 6 more for the gap after it, so from four tabs the
/// button is pushed right of where it belongs, and out of the window: at
/// 800 points with six tabs it is cut, with ten it is not there at all,
/// and at 1 920 points ten tabs of 182 points leave it outside. Only F11
/// is left then, and the owner asked for a way out from a menu. Here,
/// at every width from 480 and with as many tabs as have room at their
/// narrowest (60 points) beside "+" and the button, the button stands
/// wholly in the window and clear of every tab and of "+".
#[test]
fn review_0073_the_button_stands_in_the_window_whatever_the_tabs() {
    let (mut text, styles) = chrome();
    let address = committed("vy://spel.example/");
    let mut wrong = Vec::new();
    let mut gone = Vec::new();
    for width in (480..=1920).step_by(40) {
        let width = width as f32;
        // Tabs of 60 and their gaps, "+" and its gap, and the button.
        let room = ((width - 8.0 - 32.0 - 34.0) / 66.0).floor() as usize;
        for n in 1..=room {
            let tabs = tabs(n);
            let mut v = view(&tabs, &address, width);
            v.fullscreen = n % 2 == 0;
            let (_, layout) = draw(&v, &mut text, &styles);
            let b = layout.fullscreen;
            let clear = b.x >= 0.0
                && b.right() <= width
                && !overlap(b, layout.new_tab)
                && layout.tabs.iter().all(|(_, r, _)| !overlap(*r, b));
            if !clear {
                wrong.push(format!("{width} wide, {n} tabs: {b:?}"));
            }
            if b.x >= width {
                gone.push(format!("{width}/{n}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of the windows have the button cut or outside; wholly outside in {}: {}\n{}",
        wrong.len(),
        gone.len(),
        gone.join(" "),
        wrong[..wrong.len().min(12)].join("\n")
    );
}

/// Finding 5 (the owner's to decide). SPEC-7.4.3: a page without a
/// valid signature runs in restricted mode, and the address row says so
/// ("begränsat läge", with the reason when there is room); a page whose
/// publisher is not confirmed (SPEC-7.4.7) runs so too. While the rows
/// have given way the line names only the host: a page that the rows
/// mark as restricted looks in full screen as a signed one of the same
/// host does. SPEC-11.3.9 lists what the line says, and restricted mode
/// is not among it; here the line says it.
#[test]
fn review_0073_the_line_says_restricted_mode_as_the_row_does() {
    let mut said = Vec::new();
    for unconfirmed in [false, true] {
        let (mut shell, tab) = shell_with(restricted("spel.example", unconfirmed), W, 1.0);
        tap(&mut shell, hid::F11, 0);
        locked(&mut shell, tab);
        let (_, line) = seen(&mut shell).bare.expect("the line");
        said.push((unconfirmed, line));
        shell.shutdown();
    }
    assert!(
        said.iter().all(|(_, line)| line.contains("begränsat")),
        "the lines of restricted pages: {said:?}"
    );
}

/// Finding 6. SPEC-11.3.9: only the user turns full screen on and off.
/// The keys the window system makes up when the window gains the focus
/// (winit's presses of every key held then) are no press of the user's,
/// and the shell makes no command of them (`key_synthetic`, review
/// 0056:2): a made-up Ctrl+L focuses nothing. A made-up F11 turns full
/// screen on or off. (F5 and F12 do their commands too; that is older.)
#[test]
fn review_0073_a_made_up_f11_is_no_press_of_the_user() {
    let (mut shell, _) = shell_with(page("spel.example", true, 0, 0), W, 1.0);
    shell.key_synthetic(hid::L, true, modifier::CTRL);
    shell.key_synthetic(hid::L, false, modifier::CTRL);
    assert!(!shell.address().focused(), "a made-up Ctrl+L is no command");
    shell.key_synthetic(hid::F11, true, 0);
    shell.key_synthetic(hid::F11, false, 0);
    assert!(!shell.fullscreen(), "a made-up F11 turned full screen on");
    shell.shutdown();
}

/// Finding 7 (small; older than the branch). While the rows have given
/// way nothing of the shell's but the line is to stand over the page.
/// The address of a link under the pointer does: the pointer stands
/// where it was when the lock came, the page's links are looked up
/// there whenever the page sends new ones, and the pill at the window's
/// bottom shows the address the page chose, in the shell's own style,
/// with no pointer on the screen and no address row to read it against.
#[test]
fn review_0073_no_link_address_stands_over_a_page_with_the_whole_window() {
    let (mut shell, tab) = shell_with(page("spel.example", true, 0, 0), W, 1.0);
    tap(&mut shell, hid::F11, 0);
    locked(&mut shell, tab);
    assert!(bare(&seen(&mut shell)));
    say(
        &mut shell,
        tab,
        Inbound::Message(ToShell::Links(vec![vy_runtime::Link {
            id: 1,
            x: 0.0,
            y: 0.0,
            w: W,
            h: H,
            url: "vy://bank.example/konto".into(),
        }])),
    );
    let layout = seen(&mut shell);
    let (r, _) = layout.bare.clone().expect("the line");
    let line = physical_rect(r, 1.0, -2);
    let frame = shell.frame().clone();
    let mut shell_pixels = 0;
    for y in 0..frame.height {
        for x in 0..frame.width {
            if !inside(i64::from(x), i64::from(y), line) && frame.pixel(x, y) != Some(RED) {
                shell_pixels += 1;
            }
        }
    }
    assert_eq!(
        shell_pixels, 0,
        "pixels of the shell's over the page, outside the line"
    );
    shell.shutdown();
}

/// Finding 8 (small; older than the branch). Where the page composes
/// with an input method (`ime_begin`, SPEC-5.2.6) is the rectangle the
/// window gives the system, which draws its own window of candidates
/// there, over everything. The shell takes the page's rectangle as it
/// is, outside the page's area too: with the rows given way the page
/// can put it over the line, and with the rows over the address row.
/// Here it must stay in the page's area and clear of the line.
#[test]
#[ignore = "granskning 0073, fynd 8: sidan kan lägga inmatningsmetodens fönster över raden överst"]
fn review_0073_the_page_composes_in_its_own_area_and_not_on_the_line() {
    let (mut shell, tab) = shell_with(page("spel.example", true, 0, 0), W, 1.0);
    tap(&mut shell, hid::F11, 0);
    locked(&mut shell, tab);
    let layout = seen(&mut shell);
    let (line, _) = layout.bare.clone().expect("the line");
    let over = (line.x, line.y, line.w, line.h);
    say(&mut shell, tab, Inbound::Message(ToShell::Ime(Some(over))));
    let area = shell.ime_area().expect("the page composes");
    assert!(
        !overlap(area, line),
        "the input method's place {area:?} lies over the line {line:?}"
    );
    tap(&mut shell, key::ESCAPE, 0);
    pump(&mut shell);
    let layout = seen(&mut shell);
    say(
        &mut shell,
        tab,
        Inbound::Message(ToShell::Ime(Some((10.0, -ROWS_H + 40.0, 200.0, 20.0)))),
    );
    let area = shell.ime_area().expect("the page composes");
    assert!(
        area.y >= layout.page.y,
        "the input method's place {area:?} lies over the address row"
    );
    shell.shutdown();
}

// ---- what holds ---------------------------------------------------------

/// SPEC-11.3.9: "bara användaren slår på och av den; ingen sida kan
/// det". Whatever a tab's process makes the shell hear (a lock and its
/// release, links, a place to compose, focus, a log line, the
/// clipboard, a navigation) and every key the page is given under the
/// lock, with and without Ctrl, leaves full screen as it was, on and
/// off. The page is never given F11.
#[test]
fn review_0073_no_page_turns_full_screen_on_or_off() {
    let (mut shell, tab) = shell_with(page("spel.example", true, 0, PRESSES_AND_KEYS), W, 1.0);
    for on in [false, true, false] {
        if shell.fullscreen() != on {
            tap(&mut shell, hid::F11, 0);
        }
        for message in [
            ToShell::PointerLock(true),
            ToShell::PointerLock(false),
            ToShell::Links(Vec::new()),
            ToShell::Ime(Some((0.0, 0.0, 10.0, 10.0))),
            ToShell::Ime(None),
            ToShell::Focus(None),
            ToShell::Log {
                module: true,
                level: 1,
                message: "F11".into(),
            },
            ToShell::Clipboard(b"F11".to_vec()),
        ] {
            say(&mut shell, tab, Inbound::Message(message));
            assert_eq!(shell.fullscreen(), on);
        }
        locked(&mut shell, tab);
        // F11 under the lock: the user's, and no KEY_DOWN of the page's
        // (the shell keeps the last 200 lines of a page's log: looked at
        // while there are fewer).
        let before = logged(&shell, tab);
        if before.len() < 190 {
            tap(&mut shell, hid::F11, 0);
            assert_ne!(shell.fullscreen(), on);
            tap(&mut shell, hid::F11, 0);
            pump(&mut shell);
            let after = logged(&shell, tab);
            assert!(
                !after[before.len()..].contains(&"e05".to_string()),
                "F11 is never the page's: {:?}",
                &after[before.len()..]
            );
        }
        // Every key from A on but the shell's own without Ctrl (Escape,
        // F5, F11, F12), with and without Ctrl: the page's under the lock.
        let mut given = 0;
        for code in 0x04..=0x65 {
            // (U: the page lets go of the lock itself.)
            if [key::ESCAPE, hid::F5, hid::F11, hid::F12, KEY_U].contains(&code) {
                continue;
            }
            for modifiers in [0, modifier::CTRL] {
                if modifiers == modifier::CTRL && code == hid::M {
                    continue;
                }
                tap(&mut shell, code, modifiers);
                given += 1;
            }
        }
        pump(&mut shell);
        assert_eq!(shell.fullscreen(), on, "after the keys");
        assert!(shell.pointer_locked(), "the keys were the page's");
        // (The shell keeps the last 200 lines of a page's log.)
        assert!(given > 150);
        tap(&mut shell, key::ESCAPE, 0);
        pump(&mut shell);
    }
    // A navigation the page asks for: the next page is in full screen
    // as the last was, and only because the user put it there.
    say(
        &mut shell,
        tab,
        Inbound::Message(ToShell::Navigate {
            url: "vy://spel.example/annan".into(),
            replace: false,
        }),
    );
    assert!(!shell.fullscreen());
    shell.shutdown();
}

/// SPEC-11.3.9: F11 is the user's wherever the keys are: under the
/// lock, with every modifier, with the address field or the find field
/// typing, with the login form open and with a question standing. A
/// key held down is one press, and the page is not given it.
#[test]
fn review_0073_f11_is_the_users_wherever_the_keys_are() {
    let (mut shell, tab, dir) =
        shell_with_id("f11", page("spel.example", true, 5, PRESSES_AND_KEYS));
    let toggles = |shell: &mut Shell, what: &str| {
        let was = shell.fullscreen();
        for modifiers in [
            0,
            modifier::CTRL,
            modifier::SHIFT,
            modifier::ALT,
            modifier::META,
            modifier::CTRL | modifier::SHIFT,
        ] {
            shell.key(hid::F11, true, modifiers, false);
            assert_ne!(shell.fullscreen(), was, "{what}: F11 with {modifiers}");
            shell.key(hid::F11, true, modifiers, true);
            assert_ne!(shell.fullscreen(), was, "{what}: a held F11 is one press");
            shell.key(hid::F11, false, modifiers, false);
            tap(shell, hid::F11, modifiers);
            assert_eq!(shell.fullscreen(), was, "{what}: and back");
        }
    };
    toggles(&mut shell, "the page");
    // Under the lock (the page asks only at a key it is given).
    locked(&mut shell, tab);
    toggles(&mut shell, "under the lock");
    tap(&mut shell, key::ESCAPE, 0);
    // The address field and the find field, typing.
    tap(&mut shell, hid::L, modifier::CTRL);
    assert!(shell.address().focused());
    toggles(&mut shell, "the address field");
    blur_address(&mut shell);
    shell.open_find();
    toggles(&mut shell, "the find field");
    shell.close_find();
    // The login form open.
    shell.toggle_panel();
    assert!(shell.panel_note().is_some(), "the form is open");
    toggles(&mut shell, "the login form");
    shell.close_panel();
    // A question in the row: a key the page is given makes it ask.
    let page = seen(&mut shell).page;
    click(&mut shell, page.x + 40.0, page.bottom() - 40.0);
    tap(&mut shell, hid::A, 0);
    pump(&mut shell);
    assert!(shell.question().is_some(), "the page asked");
    toggles(&mut shell, "a question");
    let keys = logged(&shell, tab);
    assert_eq!(keys.iter().filter(|l| *l == "e05").count(), 1, "{keys:?}");
    done(shell, &dir);
}

/// SPEC-11.3.9: the rows give way only in full screen, with the mouse
/// locked, and with nothing of the shell's open: not out of full
/// screen, not without the lock (a press in the page alone, a lock the
/// page asks for without a press), and not with the address field, the
/// find field, devtools or the login open. Each of those, under the
/// lock in full screen, brings the rows back, and the line goes.
#[test]
fn review_0073_only_the_lock_in_full_screen_takes_the_rows_away() {
    let (mut shell, tab, dir) = shell_with_id("only", page("spel.example", true, 0, 0));
    locked(&mut shell, tab);
    assert!(rows(&seen(&mut shell)), "out of full screen");
    tap(&mut shell, key::ESCAPE, 0);
    tap(&mut shell, hid::F11, 0);
    assert!(rows(&seen(&mut shell)), "without the lock");
    tap(&mut shell, hid::A, 0);
    pump(&mut shell);
    assert!(rows(&settled(&mut shell)), "a key in the page alone");
    // Escape needs a new press before a new lock (SPEC-E.2.1).
    locked(&mut shell, tab);
    tap(&mut shell, key::ESCAPE, 0);
    pump(&mut shell);
    say(
        &mut shell,
        tab,
        Inbound::Message(ToShell::PointerLock(true)),
    );
    assert!(!shell.pointer_locked(), "no lock without a press");
    assert!(rows(&settled(&mut shell)));
    // Each of the shell's own, under the lock.
    type Open = fn(&mut Shell);
    let opens: [(&str, Open); 5] = [
        ("Cmd+L", |s| tap(s, hid::L, modifier::META)),
        ("Cmd+F", |s| tap(s, hid::F, modifier::META)),
        ("F12", |s| tap(s, hid::F12, 0)),
        ("the login", |s| s.toggle_panel()),
        ("the find field", |s| s.open_find()),
    ];
    for (what, open) in opens {
        locked(&mut shell, tab);
        let layout = settled(&mut shell);
        assert!(bare(&layout), "{what}: bare before");
        open(&mut shell);
        let layout = settled(&mut shell);
        assert!(rows(&layout), "{what}: the rows are back");
        assert!(layout.fullscreen.right() <= W, "{what}: with the button");
        // As it was.
        if shell.pointer_locked() {
            tap(&mut shell, key::ESCAPE, 0);
        }
        shell.close_find();
        shell.close_panel();
        if shell.devtools_pane().is_some() {
            tap(&mut shell, hid::F12, 0);
        }
        blur_address(&mut shell);
        pump(&mut shell);
    }
    done(shell, &dir);
}

/// SPEC-11.3.9 with SPEC-E.2.4, SPEC-11.3.8, SPEC-F.3.1, SPEC-11.3.7:
/// every way out of the lock brings the rows back, and the button with
/// them, in full screen still: Escape, the page letting go itself, the
/// window losing the focus, a reload (F5), the page stopping
/// (SPEC-5.3.3), Cmd+L, Cmd+T, another tab (Cmd+Tab), and the tab
/// closed (Cmd+W). Ctrl+L, Ctrl+F, Ctrl+T, Ctrl+W and Ctrl+Tab are the
/// page's under the lock (SPEC-F.3.1, frozen): they leave the rows
/// away, and the page is given them.
#[test]
fn review_0073_every_way_out_brings_the_rows_back() {
    let (mut shell, tab) = shell_with(page("spel.example", true, 0, PRESSES_AND_KEYS), W, 1.0);
    let other = shell.open_tab_loaded(page("annan.example", true, 0, 0));
    let third = shell.open_tab_loaded(page("tredje.example", true, 0, 0));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    pump(&mut shell);
    // Back to the first tab.
    tap(&mut shell, key::TAB, modifier::CTRL);
    pump(&mut shell);
    assert_eq!(shell.active_tab(), Some(tab));
    tap(&mut shell, hid::F11, 0);
    let back = |shell: &mut Shell, what: &str| {
        let layout = settled(shell);
        assert!(rows(&layout), "{what}: the rows are back");
        let b = layout.fullscreen;
        assert!(b.x >= 0.0 && b.right() <= W, "{what}: the button {b:?}");
        assert!(shell.fullscreen(), "{what}: still in full screen");
        assert!(!shell.pointer_locked(), "{what}: no lock");
    };
    // The page's own under the lock.
    locked(&mut shell, tab);
    let mut not_given = Vec::new();
    for code in [hid::L, hid::F, hid::T, hid::W, key::TAB] {
        let before = keys_down(&shell, tab);
        tap(&mut shell, code, modifier::CTRL);
        pump(&mut shell);
        if keys_down(&shell, tab) == before {
            not_given.push(code);
        }
    }
    assert!(bare(&settled(&mut shell)), "Ctrl and a key are the page's");
    assert_eq!(not_given, Vec::<i32>::new(), "keys not given to the page");
    assert_eq!(shell.tab_ids().len(), 3);
    // Escape.
    tap(&mut shell, key::ESCAPE, 0);
    back(&mut shell, "Escape");
    // The page lets go itself.
    locked(&mut shell, tab);
    tap(&mut shell, KEY_U, 0);
    pump(&mut shell);
    back(&mut shell, "the page lets go");
    // The window loses the focus.
    locked(&mut shell, tab);
    shell.set_focused(false);
    back(&mut shell, "the focus lost");
    shell.set_focused(true);
    // Cmd+L.
    locked(&mut shell, tab);
    tap(&mut shell, hid::L, modifier::META);
    let layout = settled(&mut shell);
    assert!(rows(&layout) && shell.address().focused(), "Cmd+L");
    blur_address(&mut shell);
    // Cmd+Tab, and back.
    locked(&mut shell, tab);
    tap(&mut shell, key::TAB, modifier::META);
    assert_eq!(shell.active_tab(), Some(other));
    back(&mut shell, "Cmd+Tab");
    tap(&mut shell, key::TAB, modifier::META | modifier::SHIFT);
    assert_eq!(shell.active_tab(), Some(tab));
    pump(&mut shell);
    // Cmd+T, and the new tab closed.
    locked(&mut shell, tab);
    tap(&mut shell, hid::T, modifier::META);
    back(&mut shell, "Cmd+T");
    let new = shell.active_tab().expect("the new tab");
    shell.close_tab(new);
    if shell.active_tab() != Some(tab) {
        tap(&mut shell, key::TAB, modifier::CTRL);
    }
    blur_address(&mut shell);
    pump(&mut shell);
    assert_eq!(shell.active_tab(), Some(tab));
    // Cmd+W: the tab goes, and the next is shown with its rows.
    locked(&mut shell, tab);
    tap(&mut shell, hid::W, modifier::META);
    assert_eq!(shell.tab_ids(), vec![other, third]);
    back(&mut shell, "Cmd+W");
    // The page stops (SPEC-5.3.3).
    locked(&mut shell, other);
    say(
        &mut shell,
        other,
        Inbound::Message(ToShell::Stopped {
            reason: "the budget".into(),
        }),
    );
    back(&mut shell, "the page stopped");
    // F5 (the page is fetched again, which here fails).
    tap(&mut shell, key::TAB, modifier::CTRL);
    assert_eq!(shell.active_tab(), Some(third));
    locked(&mut shell, third);
    tap(&mut shell, hid::F5, 0);
    back(&mut shell, "F5");
    shell.shutdown();
}

/// SPEC-11.3.9 with SPEC-9.6.1, SPEC-E.2.5 and SPEC-F.2.8: with the rows
/// given way every pixel outside the line is the page's, and none of
/// the line's is, at scales 1, 1.5 and 2. Where the window draws the
/// page under the frame (the GL path), the frame is transparent but for
/// the line, which is the same there as on the CPU path: also when a
/// new frame of the page leaves the shell's frame alone, and when the
/// sound mark comes, and when Ctrl+M silences the page. The line names
/// a file as a file, and a host with its port.
#[test]
fn review_0073_the_line_stands_over_the_page_on_both_paths() {
    for scale in [1.0, 1.5, 2.0] {
        let (mut shell, tab) = shell_with(page("spel.example", true, 0, 0), W, scale);
        tap(&mut shell, hid::F11, 0);
        locked(&mut shell, tab);
        let layout = seen(&mut shell);
        assert!(bare(&layout));
        let (r, line) = layout.bare.clone().unwrap();
        assert!(line.starts_with("spel.example · ") && line.contains(LOCKED));
        assert!(
            (r.x + r.w / 2.0 - W / 2.0).abs() <= 1.0 && r.y < 10.0,
            "{r:?}"
        );
        let cpu = shell.frame().clone();
        let (inner, outer) = (physical_rect(r, scale, 1), physical_rect(r, scale, -2));
        let (mut red_in_line, mut not_page) = (0, 0);
        for y in 0..cpu.height {
            for x in 0..cpu.width {
                let (x, y, p) = (i64::from(x), i64::from(y), cpu.pixel(x, y));
                if inside(x, y, inner) && p == Some(RED) {
                    red_in_line += 1;
                }
                if !inside(x, y, outer) && p != Some(RED) {
                    not_page += 1;
                }
            }
        }
        assert_eq!((red_in_line, not_page), (0, 0), "scale {scale}");
        // The GL path.
        shell.set_page_layer(true);
        let gl = shell.frame().clone();
        let line_pixels = |f: &RgbaImage| {
            let mut v = Vec::new();
            for y in inner.1..inner.3 {
                for x in inner.0..inner.2 {
                    v.push(f.pixel(x as u32, y as u32));
                }
            }
            v
        };
        assert_eq!(line_pixels(&gl), line_pixels(&cpu), "the line, both paths");
        let shows = |f: &RgbaImage| {
            f.data
                .chunks(4)
                .enumerate()
                .filter(|(i, p)| {
                    let (x, y) = ((*i as u32 % f.width) as i64, (*i as u32 / f.width) as i64);
                    p[3] != 0 && !inside(x, y, outer)
                })
                .count()
        };
        assert_eq!(
            shows(&gl),
            0,
            "nothing of the shell's over the page but the line"
        );
        // A new frame of the page: the shell's frame is left alone.
        let serial = shell.frame_serial();
        shell.pointer_delta(5.0, 0.0);
        until(&mut shell, "a frame of the page", |s| !s.wants_tick());
        pump(&mut shell);
        assert_eq!(shell.frame().data, gl.data, "left alone");
        assert_eq!(shell.frame_serial(), serial, "the frame was left alone");
        // The page sounds: the line says so, on the GL path too.
        let sample = vy_runtime::Sound::Sample {
            id: 1,
            rate: 8_000,
            bytes: vec![0; 32_000],
        };
        let play = vy_runtime::Sound::Play {
            id: 1,
            left: 1000,
            right: 1000,
            pitch: 1000,
        };
        say(&mut shell, tab, Inbound::Message(ToShell::Sound(sample)));
        say(&mut shell, tab, Inbound::Message(ToShell::Sound(play)));
        assert_eq!(shell.sound_marker(), Some(false));
        let (_, sounding) = seen(&mut shell).bare.expect("the line");
        assert!(
            sounding.ends_with(SOUNDS) && sounding.contains(LOCKED),
            "{sounding}"
        );
        let gl_sounding = shell.frame().clone();
        assert_ne!(gl_sounding.data, gl.data, "the line drawn anew");
        // Ctrl+M under the lock is the shell's (SPEC-F.3.1).
        tap(&mut shell, hid::M, modifier::CTRL);
        assert!(shell.pointer_locked());
        let (_, silenced) = seen(&mut shell).bare.expect("the line");
        assert!(silenced.ends_with(SILENCED), "{silenced}");
        assert_ne!(shell.frame().data, gl_sounding.data);
        shell.set_page_layer(false);
        let (_, cpu_line) = seen(&mut shell).bare.expect("the line");
        assert_eq!(cpu_line, silenced);
        shell.shutdown();
    }
    // A file, and a host with its port.
    let mut file = page("spel.example", true, 0, 0);
    file.origin = None;
    file.display = "/home/ada/spel.vyp".into();
    let mut port = page("spel.example:8443", true, 0, 0);
    port.is_localhost = false;
    for (page, name) in [(file, "en fil"), (port, "spel.example:8443")] {
        let (mut shell, tab) = shell_with(page, W, 1.0);
        tap(&mut shell, hid::F11, 0);
        locked(&mut shell, tab);
        let (_, line) = seen(&mut shell).bare.expect("the line");
        assert_eq!(line, format!("{name} · {LOCKED}"));
        shell.shutdown();
    }
}

/// SPEC-11.3.9: the button turns full screen on and off from where it
/// stands with one tab at every width from 480, and two clicks are on
/// and off again; the tabs are as wide as before the branch where three
/// or fewer have room at their widest.
#[test]
fn review_0073_the_button_turns_full_screen_on_and_off() {
    let (mut text, styles) = chrome();
    let address = committed("vy://spel.example/");
    for width in (480..=1920).step_by(80) {
        let width = width as f32;
        for n in 1..=3 {
            let tabs = tabs(n);
            let v = view(&tabs, &address, width);
            let (_, layout) = draw(&v, &mut text, &styles);
            let before = 184.0f32.min(((width - 60.0) / n as f32).max(60.0));
            // (As the author made the tabs after finding 4: room for "+",
            // the button and a gap after each tab.)
            let nf = n as f32;
            let now = 184.0f32.min(((width - 80.0 - 6.0 * nf) / nf).max(40.0));
            for (_, r, _) in &layout.tabs {
                assert_eq!(r.w, now);
            }
            if now == before {
                continue;
            }
            assert!(width < 3.0 * 184.0 + 96.0, "{width}/{n}: {before} -> {now}");
        }
    }
    let (mut shell, _) = shell_with(page("spel.example", true, 0, 0), 480.0, 1.0);
    for on in [true, false, true, false] {
        let b = seen(&mut shell).fullscreen;
        assert!(b.x >= 0.0 && b.right() <= 480.0, "{b:?}");
        click_at(&mut shell, b);
        assert_eq!(shell.fullscreen(), on);
    }
    shell.shutdown();
}

/// Finding 3: review 0071:8 after the tabs' new width. The branch makes the tabs
/// narrower to leave room for the button, and the test of that finding
/// (`review_0071_a_second_click_on_avbryt_is_not_a_click_on_what_lies_under`)
/// fails on the branch: in a window 480 wide with three tabs the third
/// tab's cross no longer lies under "Avbryt", which the test takes as
/// given. What it guards holds: wherever a tab's cross lies under the
/// login's button, with two to six tabs at 480 and 800 points, a second
/// click there closes no tab.
#[test]
fn review_0073_a_second_click_on_avbryt_still_closes_no_tab() {
    let mut tried = Vec::new();
    for width in [480.0, 800.0] {
        for n in 2..=6 {
            let dir = scratch(&format!("avbryt-{n}-{}", width as u32));
            let world = World::new();
            let mut shell = headless_shell(None, width, H, 1.0).unwrap();
            shell.start_wallet(
                Keep::at(dir.join("identity")),
                world.connect(),
                world.clock(),
            );
            until(&mut shell, "the wallet", |s| s.wallet_known());
            shell.set_focused(true);
            for _ in 0..n {
                shell.open_tab(None);
            }
            let tabs = shell.tab_ids();
            // (And "+": with the tabs as wide as the author left them,
            // it is "+" that lies under the button.)
            let layout = seen(&mut shell);
            let mut crosses: Vec<Rect> = layout.tabs.iter().map(|t| t.2).collect();
            crosses.push(layout.new_tab);
            shell.toggle_panel();
            let close = seen(&mut shell).panel_parts.close;
            let under = crosses.iter().find(|c| overlap(**c, close)).copied();
            if let Some(c) = under {
                let x = c.x.max(close.x) + 1.0;
                let y = c.y.max(close.y) + 1.0;
                assert!(c.contains(x, y) && close.contains(x, y));
                click(&mut shell, x, y);
                assert_eq!(shell.panel_note(), None, "closed by its own button");
                shell.pointer_button(button::PRIMARY, true);
                shell.pointer_button(button::PRIMARY, false);
                assert_eq!(shell.tab_ids(), tabs, "{width}/{n}: a tab closed");
                tried.push(format!("{width}/{n}"));
            }
            done(shell, &dir);
        }
    }
    assert!(!tried.is_empty(), "no cross under the button anywhere");
    eprintln!("a cross under Avbryt: {tried:?}");
}
