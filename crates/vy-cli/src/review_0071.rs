//! Review 0071 (docs/reviews/0071-allt-i-klientens-yta.md): the login
//! over the shell's own rows, and every question the shell asks in its
//! row. Tried as review 0070 tried the step before: through the shell's
//! model without a window (its tabs on threads, a wallet over an ID
//! service in this process) and through the chrome's own drawing. The
//! helpers are those of `review_0070.rs`, copied; the page of these
//! tests also says what events it is given. The tests stand here and
//! not in `vy-shell` because that crate is near its size (SPEC-12.3.1).
//!
//! A test that is ignored is red on the branch and names its finding; it
//! asks for the right behaviour, and turns green when the finding is
//! fixed. The others hold, and are the evidence for what the review page
//! says holds.

use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vy_abi::{button, key, modifier};
use vy_id::keep::Keep;
use vy_id::wallet::world::{World, HOST, PASSWORD};
use vy_manifest::{Draft, Grant, SigningKey};
use vy_render::{RgbaImage, TextEngine};
use vy_shell::address::AddressField;
use vy_shell::chrome::{
    draw, draw_dialog, draw_panel, panel_parts, Ask, Layout, PageView, PanelView, Rect, Styles,
    TabInfo, View, CLOSE_AGAIN, DIALOG_H, MIN_WINDOW_W, PANEL_H, SOUNDS,
};
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::LoadedPage;
use vy_shell::process::Inbound;
use vy_shell::shell::{hid, Incoming, Shell, DIALOG_ARM_MS};

const TIMEOUT: Duration = Duration::from_secs(60);
/// What the page of these tests paints everywhere it can.
const RED: [u8; 4] = [0xFF, 0, 0, 0xFF];
const IDENTITY: &str = r#""identity": {}"#;
/// A name as long as an account's may be.
const LONG_NAME: &str = "abcdefghijklmnopqrst";
/// The events a page must not be given while the login form is open: a
/// press and its release, a key and its release, text, a composition and
/// a change of focus (their bits by `vy_abi::event`).
const PRESSES_AND_KEYS: u32 = 1 << 2 | 1 << 3 | 1 << 5 | 1 << 6 | 1 << 7 | 1 << 8 | 1 << 10;

// ---- a shell, a page and a user ---------------------------------------

/// A page that paints all it can red, far beyond its own area, has one
/// button in its semantic tree (node 2), logs the kind of every event
/// whose bit is in `log` ("e05" for a `KEY_DOWN`), and asks who the user
/// is at every event of the kind `ask`: 2 is a `POINTER_DOWN`, 5 a
/// `KEY_DOWN`, 0 never.
fn witness_wasm(ask: u8, log: u32) -> Vec<u8> {
    let wat = r#"(module
        (import "vy" "dl_begin" (func $dl_begin (result i32)))
        (import "vy" "dl_end" (func $dl_end (result i32)))
        (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
        (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
        (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
        (import "vy" "sem_node"
            (func $sem (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
        (memory (export "memory") 2)
        (data (i32.const 16) "question-from-the-server")
        (data (i32.const 48) "Knapp")
        (data (i32.const 64) "e00e01e02e03e04e05e06e07e08e09e10e11e12e13e14e15")
        (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
        (func (export "vy_frame") (param i32) (result i32)
            (drop (call $dl_begin))
            (drop (call $dl_rect (f32.const -4000) (f32.const -4000) (f32.const 12000)
                (f32.const 12000) (f32.const 0) (i32.const 0xFF0000FF)))
            (drop (call $sem (i32.const 2) (i32.const 0) (i32.const 4) (f32.const 10)
                (f32.const 200) (f32.const 100) (f32.const 30) (i32.const 48) (i32.const 5)))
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
            i32.const 0)
        (func (export "vy_resize") (param i32 i32 f32))
        (func (export "vy_suspend") (result i32) i32.const 0)
        (func (export "vy_alloc") (param i32) (result i32) i32.const 65536))"#;
    wat::parse_str(
        wat.replace("ASK", &ask.to_string())
            .replace("LOG", &log.to_string()),
    )
    .unwrap()
}

/// The witness page at `vy://<authority>/`, signed and verified: trusted,
/// with the manifest's capabilities as `caps` says them.
fn page_of(authority: &str, ask: u8, log: u32, caps: &str) -> LoadedPage {
    let wasm = witness_wasm(ask, log);
    let draft = Draft::from_json(&format!(
        r#"{{"abi": "1.4", "name": "Frågar", "summary": "s", "lang": "sv", "memory_max": 32,
            "published": "2026-12-10", "capabilities": {{{caps}}}}}"#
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

/// The page that asks at the kind `ask` and logs nothing.
fn page_at(authority: &str, ask: u8, caps: &str) -> LoadedPage {
    page_of(authority, ask, 0, caps)
}

/// The page as the fetch gives one SPEC-7.4.7 covers: its publisher is
/// not confirmed, and `net` to its own server is a question.
fn unconfirmed_page(authority: &str) -> LoadedPage {
    let caps = format!(r#""net": {{"origins": ["https://{authority}"]}}"#);
    let mut page = page_at(authority, 0, &caps);
    page.trusted = false;
    page.restriction = Some(vy_proto::Restriction::DnsNoRecord {
        name: format!("_vy.{authority}"),
    });
    page.unconfirmed = Some("a".repeat(64));
    for (name, grant) in &mut page.verdicts {
        *grant = if *name == "net" {
            Grant::Ask
        } else {
            Grant::Denied
        };
    }
    page
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-review-0071-{tag}-{}", std::process::id()));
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

/// A request goes to the main process and its answer back to the page:
/// a few rounds.
fn pump(shell: &mut Shell) {
    for _ in 0..4 {
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
        std::thread::sleep(Duration::from_millis(15));
        shell.drain();
    }
}

/// A headless shell `width` wide that holds an identity, as a window's
/// does: its wallet over `world`, kept under `dir`.
fn shell_over(world: &World, dir: &Path, width: f32) -> Shell {
    let mut shell = headless_shell(None, width, 600.0, 1.0).unwrap();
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

fn done(shell: Shell, dir: &Path) {
    shell.shutdown();
    let _ = std::fs::remove_dir_all(dir);
}

fn click(shell: &mut Shell, x: f32, y: f32) {
    shell.pointer_move(x, y);
    press(shell);
}

/// The primary button down and up where the pointer is.
fn press(shell: &mut Shell) {
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
}

fn middle(r: Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn click_at(shell: &mut Shell, r: Rect) {
    let (x, y) = middle(r);
    click(shell, x, y);
}

/// A press in the page, away from anything the shell lays over it.
fn press_in_page(shell: &mut Shell) {
    let page = shell.layout().page;
    click(shell, page.x + 40.0, page.bottom() - 40.0);
    pump(shell);
}

/// A key down and up, as the user's hand makes it.
fn tap(shell: &mut Shell, code: i32, modifiers: i32) {
    shell.key(code, true, modifiers, false);
    shell.key(code, false, modifiers, false);
}

/// Make the account `name` through the panel, as a user does.
fn register(shell: &mut Shell, name: &str) {
    shell.toggle_panel();
    shell.frame();
    let parts = shell.layout().panel_parts;
    click_at(shell, parts.fields[0]);
    shell.key(hid::A, true, modifier::CTRL, false);
    shell.text_input(HOST);
    shell.key(key::TAB, true, 0, false);
    shell.text_input(name);
    shell.key(key::TAB, true, 0, false);
    shell.text_input(PASSWORD);
    click_at(shell, parts.register);
    until(shell, "the new account", |s| s.who().is_some());
}

/// Log out through the panel: the account stays with its service.
fn log_out(shell: &mut Shell) {
    shell.toggle_panel();
    let logout = seen(shell).panel_parts.logout;
    click_at(shell, logout);
    until(shell, "nobody logged in", |s| s.who().is_none());
    pump(shell);
}

/// What the tab's process says to the main process: here what one that
/// runs a page's code can make it say.
fn say(shell: &mut Shell, tab: u32, message: Inbound) {
    let generation = shell.tab_generation(tab);
    shell.handle(Incoming::Tab(tab, generation, message));
    pump(shell);
}

/// The layout of the frame the user sees now.
fn seen(shell: &mut Shell) -> Layout {
    shell.frame();
    shell.layout().clone()
}

/// True when the frame the user sees has the question in the shell's
/// row, with no login lying over it.
fn in_sight(shell: &mut Shell) -> bool {
    let layout = seen(shell);
    layout.panel.is_none() && layout.dialog.is_some_and(|d| d.bottom() <= layout.page.y)
}

/// The events the page of `tab` has logged, in order.
fn events(shell: &Shell, tab: u32) -> Vec<String> {
    shell
        .tab_logs(tab)
        .iter()
        .filter_map(|l| l.strip_prefix("[module info] ").map(str::to_string))
        .collect()
}

/// What a click on the login must leave as it is: the question, the
/// address field, the find bar, the page, the tabs, what the page has,
/// who is logged in, and whether the login is open.
fn state(shell: &Shell, tab: u32) -> String {
    format!(
        "{:?} {} {} {} {:?} {:?} {:?} {:?} {}",
        shell.question(),
        shell.address().focused(),
        shell.find_open(),
        shell.tab_generation(tab),
        shell.tab_ids(),
        shell.active_tab(),
        shell.tab_badges(tab),
        shell.who().map(|w| w.name.clone()),
        shell.panel_note().is_some(),
    )
}

// ---- the chrome's own drawing -----------------------------------------

fn chrome() -> (TextEngine, Styles) {
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    (text, styles)
}

fn one_tab() -> Vec<TabInfo> {
    vec![TabInfo {
        id: 1,
        title: "Sida".into(),
        loading: false,
    }]
}

fn committed(text: &str) -> AddressField {
    let mut field = AddressField::default();
    field.set_committed(text);
    field
}

/// The chrome of a window `width` wide with a page in it and nothing
/// else: the tests add what they try.
fn view<'a>(tabs: &'a [TabInfo], address: &'a AddressField, width: f32) -> View<'a> {
    View {
        listening: None,
        volume: 100,
        width,
        height: 600.0,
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
        account: Some("Vy-ID: ada"),
        panel: None,
        fullscreen: false,
        bare: None,
    }
}

/// The texts of a display list in order.
fn texts(list: &[u8]) -> Vec<String> {
    vy_dl::decode(list)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
            _ => None,
        })
        .collect()
}

/// The two lines of a question as a window `width` wide shows them; they
/// end before the first answer begins.
fn row(text: &mut TextEngine, styles: &Styles, ask: &Ask<'_>, width: f32) -> (String, String) {
    let (list, w, h) = draw_dialog(text, styles, ask, width - 8.0);
    assert_eq!((w, h), (width - 8.0, DIALOG_H));
    let lines: Vec<(u16, String)> = vy_dl::decode(&list)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text { style_id, text, .. } => {
                Some((*style_id, String::from_utf8_lossy(text).into_owned()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 4, "two lines and two answers: {lines:?}");
    let (yes, no) = ask.answers();
    assert_eq!((lines[2].1.as_str(), lines[3].1.as_str()), (yes, no));
    // The first answer's left edge in the question's own coordinates,
    // and the lines start 12 in.
    let room = w - 168.0 - 12.0;
    for (style, line) in &lines[..2] {
        let wide = text.measure(*style, 0.0, line).unwrap().w;
        assert!(wide <= room, "{width}: {line:?} reaches the answers");
    }
    (lines[0].1.clone(), lines[1].1.clone())
}

/// What the form draws in a window `width` wide, with `service` and
/// `name` in their fields, nothing typed in the password and no field
/// with the keys.
fn form_drawn(
    text: &mut TextEngine,
    styles: &Styles,
    width: f32,
    (service, name): (&str, &str),
    asked_by: Option<&str>,
    note: &str,
) -> Vec<String> {
    let (service, name) = (committed(service), committed(name));
    let form = PanelView::Form {
        service: &service,
        name: &name,
        password_chars: 0,
        password_focused: false,
        asked_by,
        note,
        busy: false,
    };
    texts(&draw_panel(text, styles, &form, width).0)
}

/// The rows of `frame` above row `top`: with `top` the first row of the
/// page's area, the tab strip and the address row, where the login lies.
fn rows_above(frame: &RgbaImage, top: u32) -> &[u8] {
    &frame.data[..(top * frame.width * 4) as usize]
}

/// The rows of `frame` from row `top` on.
fn rows_from(frame: &RgbaImage, top: u32) -> &[u8] {
    &frame.data[(top * frame.width * 4) as usize..]
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

// ---- what does not hold ------------------------------------------------

/// Finding 1. SPEC-G.2.5, SPEC-11.3.8: the login lies over the tab strip
/// and the address row. Where the window draws the page itself, under
/// the shell's frame (the GL path, which a window with a graphics card
/// takes), the shell leaves its frame alone when the chrome's own list
/// is the one it drew last and nothing lies over the page. The login is
/// not in the chrome's list and not over the page, so a login opened
/// from the account button, with no question standing, changes nothing
/// the shell looks at: the frame handed to the window is the one without
/// it. The form is open and has every key, and is not on the screen;
/// nor is anything typed in it. (In a debug build the shell's own check
/// of a frame left alone fails first, and the client stops.) The typing
/// half is older than the branch: the button used to light, which made
/// the chrome's list another and the panel appear.
#[test]
fn review_0071_the_login_shows_where_the_window_draws_the_page() {
    let dir = scratch("gl");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    shell.open_tab_loaded(page_at("spel.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    pump(&mut shell);
    let top = PANEL_H as u32;
    // The shell draws the page: the rows with the form, and without it.
    shell.toggle_panel();
    let form = rows_above(shell.frame(), top).to_vec();
    shell.text_input("ada");
    let typed = rows_above(shell.frame(), top).to_vec();
    shell.close_panel();
    let closed = rows_above(shell.frame(), top).to_vec();
    assert!(
        form != closed && typed != form,
        "the form, and what is typed"
    );
    // The window draws the page, under the frame.
    shell.set_page_layer(true);
    assert!(rows_above(shell.frame(), top) == closed.as_slice());
    shell.toggle_panel();
    assert!(shell.panel_note().is_some(), "the form is open");
    let shown = catch_unwind(AssertUnwindSafe(|| rows_above(shell.frame(), top).to_vec()));
    assert!(
        shown.is_ok_and(|rows| rows == form),
        "the form is open and has the keys, and the frame the window is given does not show it"
    );
    shell.text_input("ada");
    let shown = catch_unwind(AssertUnwindSafe(|| rows_above(shell.frame(), top).to_vec()));
    assert!(
        shown.is_ok_and(|rows| rows == typed),
        "what is typed in the form is not in the frame the window is given"
    );
    done(shell, &dir);
}

/// Finding 2. SPEC-11.3.8: a name too long for the row is shown by its
/// end, from a dot, "så att slutet av ett namn inte kan läsas som en
/// annan sajts namn"; the start of a name is the part anybody chooses
/// (review 0069:5). When the last label of the name is itself long (a
/// long top domain, or any name with a port after it), `host_tail` has
/// no room for the end and falls back to the start of the whole name:
/// in a window 480 wide `bank.example.attacker.international` asks as
/// "bank.example.at… frågar vem du är." The rule is from the step
/// before; the branch brings every question under it, and the login
/// form's own line. Here every first line must show the name's last
/// label, whole.
#[test]
fn review_0071_a_name_is_never_shown_by_its_start() {
    let (mut text, styles) = chrome();
    let mut read = BTreeSet::new();
    for host in [
        "bank.example.attacker.international",
        "bank.example.attacker.test:8443",
        "storbanken.se.kundservice.solutions",
    ] {
        let end = host.rsplit('.').next().unwrap();
        let origin = format!("vy://{host}");
        for width in (480..=640).step_by(40) {
            let asks = [
                Ask::Identity {
                    host,
                    name: "ada",
                    service: HOST,
                    unconfirmed: false,
                },
                Ask::Identity {
                    host,
                    name: "ada",
                    service: HOST,
                    unconfirmed: true,
                },
                Ask::Login {
                    host,
                    unconfirmed: false,
                },
                Ask::Capability(host, "clipboard"),
                Ask::Capability(host, "persist_frame"),
                Ask::Unconfirmed(host),
                Ask::ClearStorage(&origin),
            ];
            for ask in asks {
                let (list, _, _) = draw_dialog(&mut text, &styles, &ask, width as f32 - 8.0);
                let line = texts(&list).swap_remove(0);
                if !line.contains(end) {
                    read.insert(format!("{width}: {line}"));
                }
            }
        }
        // The login form says who asked, by the same rule.
        let form = form_drawn(&mut text, &styles, 480.0, (HOST, "ada"), Some(host), "");
        for line in form.iter().filter(|l| l.contains("frågar")) {
            if !line.contains(end) {
                read.insert(format!("the form at 480: {line}"));
            }
        }
    }
    assert!(
        read.is_empty(),
        "a name is shown by its start, which anybody chooses: {read:#?}"
    );
}

/// Finding 3. SPEC-11.3.8: "Kom frågan fram under pekaren efter ett
/// tryck som inte var ett svar på en fråga räknas ett ja dessutom först
/// när pekaren har flyttats". The shell remembers that the last press
/// was an answer (`answering`) until the next press of a button, through
/// any time, any travel of the pointer, any key and any page. So after
/// one answer, to anything, the rule is off for the next question
/// whenever no button has been pressed between: here a no to the
/// clipboard, two minutes, the pointer taken to the end of the address
/// field, and a key in the page, which asks. The question comes forth
/// with "Tillåt" under the pointer, and a click there without a move is
/// a yes. (With no answer before, the same click is none:
/// `spec_11_3_8_a_click_where_the_pointer_stood_is_no_yes`.)
#[test]
fn review_0071_an_answer_long_ago_does_not_stand_in_for_a_move_of_the_pointer() {
    let dir = scratch("old-answer");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    register(&mut shell, "ada");
    let caps = r#""identity": {}, "clipboard": {}"#;
    let tab = shell.open_tab_loaded(page_at("spel.example", 5, caps));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    pump(&mut shell);
    assert!(shell.question().is_some_and(|q| q.contains("urklipp")));
    shell.advance_clock(DIALOG_ARM_MS);
    let layout = seen(&mut shell);
    let (allow, deny) = (layout.allow.unwrap(), layout.deny.unwrap());
    click_at(&mut shell, deny);
    pump(&mut shell);
    assert_eq!(shell.question(), None, "answered: no");
    // Two minutes on the pointer goes to the row and rests there.
    shell.advance_clock(120_000);
    shell.pointer_move(400.0, 300.0);
    let (x, y) = middle(allow);
    shell.pointer_move(x, y);
    shell.frame();
    // A key in the page, and the page asks who the user is.
    tap(&mut shell, hid::A, 0);
    pump(&mut shell);
    assert!(shell.question().is_some_and(|q| q.contains("vem du är")));
    assert_eq!(seen(&mut shell).allow, Some(allow), "under the pointer");
    shell.advance_clock(10 * DIALOG_ARM_MS);
    shell.frame();
    press(&mut shell);
    pump(&mut shell);
    assert_eq!(
        shell.tab_badges(tab),
        [("clipboard", false), ("identity", false)],
        "a click where the pointer stood when the question came forth told the page who the user is"
    );
    done(shell, &dir);
}

/// Finding 4. SPEC-11.3.8: "ett nej räknas genast". The login's fields
/// stand in its second line, and the password's field lies over both
/// answers of the question in the row, at every width. A user who
/// answers "Logga in", clicks in the password field, types and presses
/// Enter has the pointer where an answer is when the login goes and the
/// question about the page comes forth: with the pointer in the right
/// half of the field, the next click there is "Neka", at once, and the
/// site the user logged in for is kept a no.
#[test]
fn review_0071_a_click_where_the_password_was_typed_answers_nothing() {
    let dir = scratch("password-field");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    register(&mut shell, "ada");
    log_out(&mut shell);
    let tab = shell.open_tab_loaded(page_at("spel.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    shell.advance_clock(DIALOG_ARM_MS);
    let layout = seen(&mut shell);
    let (login, no) = (layout.allow.unwrap(), layout.deny.unwrap());
    click_at(&mut shell, login);
    // Changed by the author after the review: the password's field lay
    // over both answers, and the test clicked in it at the middle of
    // "Neka". No field and no button of the form lies over an answer
    // now, so the test holds that, and clicks in the field where it is.
    let parts = seen(&mut shell).panel_parts;
    let password = parts.fields[2];
    for answer in [login, no] {
        for part in parts
            .fields
            .into_iter()
            .chain([parts.login, parts.register, parts.close])
        {
            assert!(!overlap(part, answer), "{part:?} lies over an answer");
        }
    }
    click_at(&mut shell, parts.fields[1]);
    shell.text_input("ada");
    click_at(&mut shell, password);
    shell.text_input(PASSWORD);
    tap(&mut shell, key::ENTER, 0);
    until(&mut shell, "the login", |s| s.who().is_some());
    pump(&mut shell);
    assert!(in_sight(&mut shell), "the question about the page");
    let asked = shell.question().expect("asked");
    assert!(asked.contains("vem du är"), "{asked}");
    // The pointer is where the user typed the password. One click.
    press(&mut shell);
    pump(&mut shell);
    assert_eq!(
        (shell.question(), shell.tab_badges(tab)),
        (Some(asked), vec![("identity", false)]),
        "a click where the password field stood answered the question"
    );
    done(shell, &dir);
}

/// Finding 5. SPEC-E.2.4, SPEC-E.2.5 (frozen with ABI 1.2); the threat
/// analysis, point 6: "Medan den är öppen går ingen tangent, ingen text
/// och inget tryck till någon sida". The shell takes the mouse back
/// when the form opens and gives no lock while a question stands, but a
/// lock is given while the form is open: a page that was given a key a
/// moment before asks for the mouse and gets it. The pointer is then
/// the page's: a click on "Avbryt" is a press in the page, and the form
/// stays. And the mark that says the mouse is locked and that Escape
/// lets it go, which SPEC-E.2.5 has the client show for as long as the
/// lock is held, stands in the address field, under the form. (The lock
/// is older than the branch; the mark under the form is new.)
#[test]
fn review_0071_no_page_takes_the_mouse_while_the_login_is_open() {
    let dir = scratch("lock");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    let tab = shell.open_tab_loaded(page_of("spel.example", 0, PRESSES_AND_KEYS, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    tap(&mut shell, hid::A, 0);
    pump(&mut shell);
    shell.toggle_panel();
    let close = seen(&mut shell).panel_parts.close;
    assert!(shell.panel_note().is_some(), "the form is open");
    let before = events(&shell, tab).len();
    say(
        &mut shell,
        tab,
        Inbound::Message(ToShell::PointerLock(true)),
    );
    let locked = shell.pointer_locked();
    shell.lock_held();
    let layout = seen(&mut shell);
    let hidden = layout
        .locked
        .zip(layout.panel)
        .is_some_and(|(mark, form)| overlap(mark, form));
    click_at(&mut shell, close);
    pump(&mut shell);
    let given = events(&shell, tab).split_off(before);
    let open = shell.panel_note().is_some();
    assert!(
        !locked && given.is_empty() && !open,
        "with the form open the page was given the mouse ({locked}), with the mark that says so under the form ({hidden}); the click on \"Avbryt\" gave the page {given:?} and left the form open ({open})"
    );
    done(shell, &dir);
}

/// Finding 6. SPEC-G.2.5; the threat analysis, point 6: what is typed
/// "hamnar alltid i ett fält som syns", and no press goes to a page
/// while the form is open. Both hold for the keyboard and the mouse, and
/// neither for what an assistive technology asks. Its tree has the
/// address field and the page, and not the form: a request to focus the
/// address field gives that field the keys while the form lies over it,
/// so what is typed is typed unseen, in the clear, and Enter loads it;
/// and a click on a node of the page is a press in the page.
#[test]
fn review_0071_the_keys_stay_with_the_login_whatever_asks_for_them() {
    let dir = scratch("a11y");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    let tab = shell.open_tab_loaded(page_of("spel.example", 0, PRESSES_AND_KEYS, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    pump(&mut shell);
    assert_eq!(shell.tab_semantic(tab).len(), 1, "the page's button");
    shell.toggle_panel();
    let panel = seen(&mut shell).panel.expect("the form");
    let mut wrong = Vec::new();
    shell.activate_node(2);
    pump(&mut shell);
    let given = events(&shell, tab);
    if !given.is_empty() {
        wrong.push(format!(
            "a click on the page's button gave the page {given:?}"
        ));
    }
    shell.a11y_action(&accesskit::ActionRequest {
        action: accesskit::Action::Focus,
        target_tree: accesskit::TreeId::ROOT,
        target_node: vy_shell::a11y::ADDRESS_ID,
        data: None,
    });
    shell.text_input("hemligt");
    let layout = seen(&mut shell);
    let (x, y) = middle(layout.address);
    if shell.address().focused() && layout.panel == Some(panel) && panel.contains(x, y) {
        wrong.push(format!(
            "the address field has the keys under the form, and reads {:?}",
            shell.address().text()
        ));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    done(shell, &dir);
}

/// Finding 7. The notes on the branch: the same two lines at every
/// width, and who is logged in "lika stort". In the narrowest window
/// the form opened from the button cuts its own first line ("Logga in
/// eller skapa ett ko…"); the longest name an account may have
/// (SPEC-G.2.4: 20 characters) is cut where it is said who is logged in,
/// and the form's own field shows 13 of its characters when it does not
/// have the keys; and what is wrong with an account whose service gives
/// it no certificate is cut before it says what to do. (The password's
/// field there has room for 17 dots: of a longer password the dots say
/// nothing more.)
#[test]
fn review_0071_the_narrowest_login_says_what_it_says_whole() {
    let (mut text, styles) = chrome();
    let mut cut = Vec::new();
    let form = form_drawn(
        &mut text,
        &styles,
        MIN_WINDOW_W,
        (HOST, LONG_NAME),
        None,
        "",
    );
    if !form.iter().any(|t| t == LONG_NAME) {
        cut.push(format!("the name in the form: {form:?}"));
    }
    // Changed by the author after the review: the form no longer says
    // "Logga in eller skapa ett konto.", which had no room. Its title,
    // the names of its fields and its buttons are whole.
    for part in [
        "Vy-ID hos",
        "Namn",
        "Lösenord (bara här)",
        "Logga in",
        "Skapa konto",
    ] {
        if !form.iter().any(|t| t == part) {
            cut.push(format!("{part}: {form:?}"));
        }
    }
    // What the wallet says of an account whose service gives it no new
    // certificate, and what to do about it.
    let trouble = "ID-tjänsten ger inget nytt certifikat för kontot: ID-tjänsten gick inte att nå. Logga ut och in igen.";
    let who = PanelView::Who {
        name: LONG_NAME,
        service: HOST,
        account: "0123 4567 89ab cdef …",
        note: trouble,
    };
    let who = texts(&draw_panel(&mut text, &styles, &who, MIN_WINDOW_W).0);
    if !who.iter().any(|t| t.ends_with(LONG_NAME)) {
        cut.push(format!("who is logged in: {:?}", who[0]));
    }
    // Changed by the author after the review: a hundred characters
    // have no room in one line of a window 480 wide, so what is wrong
    // with the account stands in two lines, broken at a space.
    if !who
        .windows(2)
        .any(|t| format!("{} {}", t[0], t[1]) == trouble)
    {
        cut.push(format!("what is wrong with the account: {who:?}"));
    }
    assert!(cut.is_empty(), "{cut:#?}");
}

/// Finding 8. The login lies over the tab strip, and its buttons over
/// the tabs. A second click where the first closed it is a click on
/// what lay under: in a window 480 wide with three tabs the left of
/// "Avbryt" lies over the cross of the third tab, and a double click
/// there closes the login and the tab. (The question in the row is held
/// against a second click, SPEC-11.3.8; the tabs are not.)
#[test]
fn review_0071_a_second_click_on_avbryt_is_not_a_click_on_what_lies_under() {
    let dir = scratch("second-click");
    let mut shell = shell_over(&World::new(), &dir, 480.0);
    // As many tabs as it takes for a tab's cross, or "+", to lie under the
    // button (the third tab's cross when this was written; how wide a
    // tab is changed with the button of full screen, SPEC-11.3.9, and
    // "+" lies there now, granskning 0073:3): a second click on either
    // would change the tabs.
    let mut found = None;
    for _ in 0..6 {
        shell.open_tab(None);
        let layout = seen(&mut shell);
        let mut crosses: Vec<Rect> = layout.tabs.iter().map(|t| t.2).collect();
        crosses.push(layout.new_tab);
        shell.toggle_panel();
        let close = seen(&mut shell).panel_parts.close;
        shell.toggle_panel();
        let point = |c: &Rect| {
            let (x, y) = (c.x.max(close.x) + 1.0, c.y.max(close.y) + 1.0);
            (c.contains(x, y) && close.contains(x, y)).then_some((x, y))
        };
        if let Some(at) = crosses.iter().find_map(point) {
            found = Some(at);
            break;
        }
    }
    let (x, y) = found.expect("a cross or \"+\" lies under the button");
    let tabs = shell.tab_ids();
    shell.toggle_panel();
    seen(&mut shell);
    click(&mut shell, x, y);
    assert_eq!(shell.panel_note(), None, "closed by its own button");
    press(&mut shell);
    assert_eq!(shell.tab_ids(), tabs, "the second click closed a tab");
    done(shell, &dir);
}

/// Finding 9. SPEC-F.2.8 (frozen with ABI 1.3): while something of a
/// page's sounds the client shows it in its own surface, "och
/// användaren kan där tysta fliken"; SPEC-11.3.7: after a first Ctrl+W
/// the address field says that a second closes the tab. Both marks
/// stand in the address field, and a question in the row lies over the
/// field from edge to edge, as the login does: while either is there
/// the marks are not in sight and cannot be clicked. That was so for a
/// question about identity, which comes at a press. The branch brings
/// there the questions of a page's load, which need no press and stand
/// for as long as the user leaves them, over a page that runs and
/// sounds as ever; and the login, which with who is logged in leaves
/// the page its keys and presses.
#[test]
fn review_0071_the_marks_of_the_row_are_in_sight_while_the_shell_asks() {
    let (mut text, styles) = chrome();
    let (tabs, address) = (one_tab(), committed("vy://spel.example/"));
    let mut hidden = BTreeSet::new();
    for width in [480.0, 800.0, 1920.0] {
        for (what, ask, panel) in [
            (
                "a question",
                Some(Ask::Capability("spel.example", "clipboard")),
                None,
            ),
            ("who is logged in", None, Some(false)),
        ] {
            let mut v = view(&tabs, &address, width);
            (v.sound, v.close_again, v.ask, v.panel) = (Some(false), true, ask, panel);
            let (list, layout) = draw(&v, &mut text, &styles);
            let over = layout.dialog.or(layout.panel).expect("it lies in the row");
            let sounds = layout.sound.expect("the mark of a page that sounds");
            if overlap(sounds, over) {
                hidden.insert(format!("under {what}: {SOUNDS:?}"));
            }
            for op in vy_dl::decode(&list).unwrap() {
                match op {
                    vy_dl::Op::Text { x, y, text, .. }
                        if text == CLOSE_AGAIN.as_bytes() && over.contains(x, y + 6.0) =>
                    {
                        hidden.insert(format!("under {what}: {CLOSE_AGAIN:?}"));
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(hidden.is_empty(), "{hidden:#?}");
}

// ---- what holds ---------------------------------------------------------

/// SPEC-G.2.5, SPEC-11.3.8: nothing of the login stands where a page
/// paints. With the form (its fields overfull, text selected, the caret
/// at the end of a long password) and with who is logged in, in windows
/// from 480 to 1920 wide at scales from 1 to 3, with devtools and with
/// the page zoomed: every part of it lies in the tab strip and the
/// address row; the rows there are opaque and hold nothing the page
/// painted, with the login and without; and from the first row of the
/// page's area down the frame is the same with the login as without, so
/// no pixel of the login is below, and the page keeps its place. Where
/// the window draws the page (the GL path, as the model has it) and a
/// question stands, the rows are those the shell draws itself.
#[test]
fn review_0071_nothing_of_the_login_stands_where_a_page_paints() {
    for logged_in in [false, true] {
        let dir = scratch(if logged_in { "area-who" } else { "area-form" });
        let mut shell = shell_over(&World::new(), &dir, 800.0);
        if logged_in {
            register(&mut shell, "ada");
        }
        shell.open_tab_loaded(page_at("spel.example", 0, IDENTITY));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        for (width, height, scale, devtools, zoom) in [
            (480.0, 300.0, 1.0, false, 0),
            (480.0, 300.0, 1.25, true, 0),
            (480.0, 240.0, 3.0, false, 0),
            (640.0, 300.0, 2.0, false, 2),
            (800.0, 600.0, 1.0, true, -2),
            (1920.0, 400.0, 1.5, false, 0),
        ] {
            let at = format!("logged in {logged_in}, {width} wide at {scale}");
            shell.resize(width, height, scale);
            if devtools {
                shell.toggle_devtools();
            }
            for _ in 0..i32::abs(zoom) {
                shell.zoom_step(i32::signum(zoom));
            }
            settle(&mut shell, 1, TIMEOUT).unwrap();
            let without = seen(&mut shell);
            let plain = shell.frame().clone();
            let top = (without.page.y * scale).round() as u32;
            assert_eq!(without.page.y, PANEL_H, "{at}");
            assert_eq!(plain.pixel(1, top + 1), Some(RED), "{at}: the page");
            assert!(
                rows_above(&plain, top).chunks_exact(4).all(|p| p != RED),
                "{at}: the page painted above its area"
            );
            shell.toggle_panel();
            let parts = seen(&mut shell).panel_parts;
            if !logged_in {
                // Fields with more in them than they have room for.
                click_at(&mut shell, parts.fields[0]);
                shell.text_input(&format!("id.{}.exempel.test", "a".repeat(80)));
                tap(&mut shell, hid::A, modifier::CTRL);
                tap(&mut shell, key::TAB, 0);
                shell.text_input(&"namn".repeat(20));
                tap(&mut shell, key::TAB, 0);
                shell.text_input(&"x".repeat(200));
            }
            let with = seen(&mut shell);
            let panel = with.panel.expect("the login");
            assert_eq!(panel, Rect::new(0.0, 0.0, width, PANEL_H), "{at}");
            assert_eq!(with.page, without.page, "{at}: the page keeps its place");
            assert_eq!(with.panel_parts, parts, "{at}");
            let mut inside = vec![parts.close];
            if logged_in {
                inside.push(parts.logout);
            } else {
                inside.extend(parts.fields);
                inside.extend([parts.login, parts.register]);
            }
            for r in inside {
                assert!(r.w > 0.0 && r.x >= 0.0 && r.right() <= width, "{at}: {r:?}");
                assert!(r.y >= 0.0 && r.bottom() <= with.page.y, "{at}: {r:?}");
            }
            let frame = shell.frame().clone();
            let above = rows_above(&frame, top);
            assert!(above != rows_above(&plain, top), "{at}: the login is drawn");
            assert!(
                above.chunks_exact(4).all(|p| p != RED && p[3] == 0xFF),
                "{at}: the page shows in the login's rows"
            );
            assert!(
                rows_from(&frame, top) == rows_from(&plain, top),
                "{at}: the login reaches into the page's area"
            );
            shell.close_panel();
            if devtools {
                shell.toggle_devtools();
            }
            shell.zoom_step(0);
        }
        done(shell, &dir);
    }
    // The GL path with a question standing: the form over the question.
    let dir = scratch("area-gl");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    shell.open_tab_loaded(page_at("spel.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    shell.advance_clock(DIALOG_ARM_MS);
    let login = seen(&mut shell).allow.expect("\"Logga in\"");
    click_at(&mut shell, login);
    assert!(shell.panel_note().is_some() && shell.question().is_some());
    let top = PANEL_H as u32;
    let drawn = shell.frame().clone();
    shell.set_page_layer(true);
    let layered = shell.frame().clone();
    assert!(rows_above(&layered, top) == rows_above(&drawn, top));
    assert_eq!(layered.pixel(1, top + 1), Some([0; 4]), "the page's place");
    shell.text_input("ada");
    let typed = shell.frame().clone();
    assert!(rows_above(&typed, top) != rows_above(&layered, top));
    shell.set_page_layer(false);
    assert!(rows_above(shell.frame(), top) == rows_above(&typed, top));
    done(shell, &dir);
}

/// SPEC-G.2.5: a click on the login reaches its own parts and nothing
/// that lies under it. With the form and with who is logged in, at 480,
/// 800 and 1920, over three tabs, the row and a question standing in it:
/// a click at every third point of every row of the login that is not
/// one of its buttons leaves everything as it was: no answer, no tab
/// changed or closed, no page loaded again, no field of the row with the
/// keys, and the login open. Its own buttons do what they say. While the
/// form is open a press in the page is not the page's, nor is one that
/// begins on the form and ends in the page or the other way; with who is
/// logged in the page is clicked as ever and the login stays.
#[test]
fn review_0071_a_click_on_the_login_reaches_its_own_parts_and_nothing_under() {
    for logged_in in [false, true] {
        let dir = scratch(if logged_in { "grid-who" } else { "grid-form" });
        let mut shell = shell_over(&World::new(), &dir, 800.0);
        if logged_in {
            register(&mut shell, "ada");
        }
        let caps = r#""identity": {}, "clipboard": {}"#;
        let presses = 1 << 2 | 1 << 3;
        let tab = shell.open_tab_loaded(page_of("spel.example", 0, presses, caps));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.open_tab(None);
        shell.open_tab(None);
        let (_, strip, _) = seen(&mut shell).tabs[0];
        click(&mut shell, strip.x + 10.0, strip.y + 10.0);
        pump(&mut shell);
        assert_eq!(shell.active_tab(), Some(tab));
        assert!(shell.question().is_some(), "a question, under the login");
        shell.advance_clock(10 * DIALOG_ARM_MS);
        for width in [480.0_f32, 800.0, 1920.0] {
            shell.resize(width, 600.0, 1.0);
            shell.toggle_panel();
            let layout = seen(&mut shell);
            let parts = layout.panel_parts;
            let own = [parts.close, parts.logout, parts.login, parts.register];
            let before = state(&shell, tab);
            let given = events(&shell, tab).len();
            let mut tried = 0;
            for y in 0..PANEL_H as u32 {
                for x in (0..width as u32).step_by(3) {
                    let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
                    if own.iter().any(|r| r.contains(x, y)) {
                        continue;
                    }
                    click(&mut shell, x, y);
                    tried += 1;
                    assert_eq!(state(&shell, tab), before, "({x}, {y}) of {width}");
                }
            }
            assert!(tried > 10_000, "{tried}");
            let page = layout.page;
            let (px, py) = (page.x + 60.0, page.y + 60.0);
            if logged_in {
                // Who is logged in: the page is the user's to click.
                click(&mut shell, px, py);
                pump(&mut shell);
                assert_eq!(events(&shell, tab)[given..], ["e02", "e03"], "{width}");
                assert_eq!(state(&shell, tab), before, "{width}: and it stays");
                click_at(&mut shell, parts.close);
                assert_eq!(shell.panel_note(), None, "{width}: \"Stäng\"");
                assert!(shell.who().is_some(), "{width}");
            } else {
                // The form: no press is a page's.
                let (fx, fy) = (20.0, 60.0);
                click(&mut shell, px, py);
                shell.pointer_move(fx, fy);
                shell.pointer_button(button::PRIMARY, true);
                shell.pointer_move(px, py);
                shell.pointer_button(button::PRIMARY, false);
                shell.pointer_button(button::PRIMARY, true);
                shell.pointer_move(fx, fy);
                shell.pointer_button(button::PRIMARY, false);
                pump(&mut shell);
                assert_eq!(events(&shell, tab).len(), given, "{width}");
                assert_eq!(state(&shell, tab), before, "{width}");
                // Its own buttons: with nothing typed, what is missing.
                click_at(&mut shell, parts.login);
                assert!(shell.panel_note().is_some_and(|n| n.starts_with("Skriv")));
                click_at(&mut shell, parts.register);
                assert_eq!(state(&shell, tab), before, "{width}");
                click_at(&mut shell, parts.close);
                assert_eq!(shell.panel_note(), None, "{width}: \"Avbryt\"");
            }
            assert!(shell.question().is_some() && shell.active_tab() == Some(tab));
            assert_eq!(shell.tab_ids().len(), 3, "{width}");
        }
        done(shell, &dir);
    }
}

/// SPEC-11.3.8: the login's buttons stand in its first line and the
/// answers of a question in the row under them, so no button of the
/// login lies over an answer: at every width from 480 to 1920, with the
/// form and with who is logged in. A click that closes the login, or
/// logs out, is never a click on where an answer is. The form's fields
/// are another matter: at every width the password's field lies over
/// the middle of both answers (finding 4).
#[test]
fn review_0071_the_logins_buttons_stand_clear_of_the_answers() {
    let (mut text, styles) = chrome();
    let (tabs, address) = (one_tab(), committed("vy://spel.example/"));
    for width in 480..=1920 {
        let width = width as f32;
        let mut v = view(&tabs, &address, width);
        v.ask = Some(Ask::Capability("spel.example", "clipboard"));
        let (_, layout) = draw(&v, &mut text, &styles);
        let answers = [layout.allow.unwrap(), layout.deny.unwrap()];
        for form in [true, false] {
            let parts = panel_parts(width, form);
            for own in [parts.close, parts.logout, parts.login, parts.register] {
                for answer in answers {
                    assert!(!overlap(own, answer), "{width}: {own:?} over {answer:?}");
                    assert!(own.bottom() <= answer.y, "{width}: {own:?}");
                }
            }
        }
        // Changed by the author after the review (finding 4): the
        // password's field lay over the middle of both answers, and the
        // test held that it did. No field lies over an answer now.
        for field in panel_parts(width, true).fields {
            for answer in answers {
                assert!(!overlap(field, answer), "{width}: {field:?}");
            }
        }
    }
}

/// SPEC-G.2.5, SPEC-11.3.8: a question that the login lay over is new
/// when the login goes. With who is logged in open, a page that is
/// pressed asks, and its question waits under the login, unseen, for as
/// long as the login is open. Closed by its own button: a click on
/// "Tillåt" at once is nothing, and one after `DIALOG_ARM_MS` is a yes.
/// Closed by Escape with the pointer where "Tillåt" comes forth: no
/// click there is a yes, however late, until the pointer has moved. And
/// when the login goes because it is done (the form, a name, a password,
/// Enter), with the pointer where "Tillåt" comes forth: the same.
#[test]
fn review_0071_a_question_under_the_login_is_new_when_the_login_goes() {
    let dir = scratch("under");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    register(&mut shell, "ada");
    let no_yes = |shell: &mut Shell, tab: u32, when: &str| {
        pump(shell);
        assert_eq!(shell.tab_badges(tab), [("identity", false)], "{when}");
        assert!(shell.question().is_some(), "{when}");
    };
    // Closed by its own button.
    let first = shell.open_tab_loaded(page_at("spel.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.toggle_panel();
    press_in_page(&mut shell);
    assert!(shell.question().is_some() && !in_sight(&mut shell));
    shell.advance_clock(60_000);
    let layout = seen(&mut shell);
    let allow = layout.allow.expect("the question, under the login");
    click_at(&mut shell, allow);
    no_yes(
        &mut shell,
        first,
        "a click on the login, where the answer is",
    );
    assert!(shell.panel_note().is_some(), "and the login is open");
    click_at(&mut shell, layout.panel_parts.close);
    assert!(in_sight(&mut shell));
    click_at(&mut shell, allow);
    no_yes(&mut shell, first, "a click at once");
    shell.advance_clock(DIALOG_ARM_MS);
    click_at(&mut shell, allow);
    pump(&mut shell);
    assert_eq!(shell.tab_badges(first), [("identity", true)]);
    // Closed by Escape, the pointer where "Tillåt" comes forth.
    let second = shell.open_tab_loaded(page_at("annan.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.toggle_panel();
    press_in_page(&mut shell);
    assert!(shell.question().is_some() && !in_sight(&mut shell));
    let (x, y) = middle(allow);
    shell.pointer_move(x, y);
    shell.advance_clock(60_000);
    shell.frame();
    tap(&mut shell, key::ESCAPE, 0);
    assert!(in_sight(&mut shell));
    press(&mut shell);
    no_yes(&mut shell, second, "a click at once, after Escape");
    shell.advance_clock(10 * DIALOG_ARM_MS);
    shell.frame();
    press(&mut shell);
    no_yes(&mut shell, second, "a late click where the pointer stood");
    shell.pointer_move(x + 6.0, y);
    press(&mut shell);
    pump(&mut shell);
    assert_eq!(shell.tab_badges(second), [("identity", true)]);
    // The login goes because it is done.
    log_out(&mut shell);
    let third = shell.open_tab_loaded(page_at("tredje.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    shell.advance_clock(DIALOG_ARM_MS);
    let login = seen(&mut shell).allow.expect("\"Logga in\"");
    click_at(&mut shell, login);
    let parts = seen(&mut shell).panel_parts;
    click_at(&mut shell, parts.fields[1]);
    shell.text_input("ada");
    tap(&mut shell, key::TAB, 0);
    shell.text_input(PASSWORD);
    shell.pointer_move(x, y);
    tap(&mut shell, key::ENTER, 0);
    until(&mut shell, "the login", |s| s.who().is_some());
    pump(&mut shell);
    assert!(in_sight(&mut shell), "the question about the page");
    press(&mut shell);
    no_yes(&mut shell, third, "a click at once, after the login");
    shell.advance_clock(10 * DIALOG_ARM_MS);
    shell.frame();
    press(&mut shell);
    no_yes(&mut shell, third, "a late click where the pointer stood");
    shell.pointer_move(x + 6.0, y);
    press(&mut shell);
    pump(&mut shell);
    assert_eq!(shell.tab_badges(third), [("identity", true)]);
    done(shell, &dir);
}

/// SPEC-G.2.5: while the form is open the keys are its own. No key, no
/// text and no release reaches a page, the one shown or another: letters,
/// Enter, Tab and Shift+Tab, Backspace, the arrows, Ctrl with A, C, X
/// and V. Nothing of a password goes to the clipboard. Enter with a
/// field empty says which and sends nothing. Ctrl+Tab shows another tab
/// under the form, and Ctrl+W closes the tab shown: the form stays and
/// keeps the keys. Escape closes it, and neither its release nor that of
/// a key held since before reaches the page. Ctrl+L, Ctrl+F and Ctrl+T
/// close it, and what is typed then is in a field in sight: the address
/// field, the find bar, the new tab's address field. A form opened for
/// a page stays, as the user's own, when that page's tab is closed
/// under it.
#[test]
fn review_0071_the_keys_are_the_logins_while_it_is_open() {
    let dir = scratch("keys");
    let world = World::new();
    let mut shell = shell_over(&world, &dir, 800.0);
    let caps = IDENTITY;
    let first = shell.open_tab_loaded(page_of("spel.example", 0, PRESSES_AND_KEYS, caps));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let second = shell.open_tab_loaded(page_of("annan.example", 0, PRESSES_AND_KEYS, caps));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let third = shell.open_tab_loaded(page_of("tredje.example", 0, PRESSES_AND_KEYS, caps));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    pump(&mut shell);
    let quiet = |shell: &mut Shell, when: &str| {
        for _ in 0..3 {
            shell.drain();
            std::thread::sleep(Duration::from_millis(15));
        }
        shell.drain();
        for tab in [first, second, third] {
            assert_eq!(events(shell, tab), [""; 0], "{when}: tab {tab}");
        }
    };
    shell.toggle_panel();
    let parts = seen(&mut shell).panel_parts;
    click_at(&mut shell, parts.fields[0]);
    shell.text_input(HOST);
    for (code, modifiers) in [
        (hid::A, 0),
        (key::TAB, 0),
        (key::TAB, modifier::SHIFT),
        (hid::BACKSPACE, 0),
        (hid::LEFT, 0),
        (hid::RIGHT, modifier::SHIFT),
        (hid::HOME, 0),
        (hid::END, 0),
        (hid::DELETE, 0),
        (hid::A, modifier::CTRL),
        (hid::C, modifier::CTRL),
        (hid::X, modifier::CTRL),
        (hid::V, modifier::CTRL),
        (key::ENTER, 0),
    ] {
        tap(&mut shell, code, modifiers);
        shell.text_input("a");
    }
    quiet(&mut shell, "keys in the form");
    assert!(
        shell.panel_note().is_some_and(|n| n.starts_with("Skriv")),
        "Enter with a field empty: {:?}",
        shell.panel_note()
    );
    assert_eq!(world.asked.load(std::sync::atomic::Ordering::SeqCst), 0);
    // The password and the clipboard.
    shell.set_clipboard_text("före");
    click_at(&mut shell, parts.fields[2]);
    shell.text_input(PASSWORD);
    for code in [hid::A, hid::C, hid::X] {
        tap(&mut shell, code, modifier::CTRL);
    }
    assert_eq!(shell.clipboard_text().as_deref(), Some("före"));
    // Another tab under the form, and the tab shown closed.
    assert_eq!(shell.active_tab(), Some(third));
    tap(&mut shell, key::TAB, modifier::CTRL);
    assert_eq!(shell.active_tab(), Some(first));
    shell.text_input("b");
    tap(&mut shell, hid::A, 0);
    tap(&mut shell, hid::W, modifier::CTRL);
    assert_eq!(shell.tab_ids(), [second, third]);
    shell.text_input("c");
    tap(&mut shell, hid::A, 0);
    assert!(shell.panel_note().is_some(), "the form stays");
    quiet(&mut shell, "another tab under the form");
    // Escape, with a key still down.
    shell.key(hid::A, true, 0, false);
    shell.key(key::ESCAPE, true, 0, false);
    assert_eq!(shell.panel_note(), None, "Escape");
    shell.key(key::ESCAPE, false, 0, false);
    shell.key(hid::A, false, 0, false);
    quiet(&mut shell, "the releases after Escape");
    assert_eq!(shell.clipboard_text().as_deref(), Some("före"));
    // The three commands that take the keys elsewhere.
    for (code, what) in [(hid::L, "Ctrl+L"), (hid::F, "Ctrl+F"), (hid::T, "Ctrl+T")] {
        shell.toggle_panel();
        assert!(shell.panel_note().is_some(), "{what}: the form");
        shell.key(hid::CTRL_LEFT, true, modifier::CTRL, false);
        tap(&mut shell, code, modifier::CTRL);
        shell.key(hid::CTRL_LEFT, false, 0, false);
        assert_eq!(shell.panel_note(), None, "{what} closes the form");
        shell.text_input("hej");
        let layout = seen(&mut shell);
        assert_eq!(layout.panel, None, "{what}");
        if code == hid::F {
            assert!(shell.find_open() && layout.find.is_some(), "{what}");
            assert!(!shell.address().focused(), "{what}");
            shell.close_find();
        } else {
            assert!(shell.address().focused(), "{what}");
            assert_eq!(shell.address().text(), "hej", "{what}");
            tap(&mut shell, key::ESCAPE, 0);
        }
    }
    assert_eq!(shell.tab_ids().len(), 3, "Ctrl+T opened a tab");
    // A form opened for a page, and the page's tab closed under it.
    let asking = shell.open_tab_loaded(page_at("fjarde.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    shell.advance_clock(DIALOG_ARM_MS);
    let login = seen(&mut shell).allow.expect("\"Logga in\"");
    click_at(&mut shell, login);
    assert!(shell.panel_note().is_some() && shell.question().is_some());
    tap(&mut shell, hid::W, modifier::CTRL);
    assert!(!shell.tab_ids().contains(&asking));
    assert!(shell.panel_note().is_some(), "the form is the user's own");
    assert_eq!(shell.question(), None, "and its question went with it");
    shell.text_input("d");
    tap(&mut shell, key::ESCAPE, 0);
    assert_eq!(shell.panel_note(), None);
    done(shell, &dir);
}

/// SPEC-G.2.5: what stands in the form's fields and over them. What an
/// ID service answers is one of the wallet's own eight sentences
/// (`vy_id::wallet`): the service chooses which, and a number in one of
/// them. Each is drawn whole over the fields in the narrowest window, in
/// place of the fields' names. A field that has the keys keeps its caret
/// in sight, also at the end of a name far longer than the field; one
/// that has not shows a long service by its end. Through the shell: a
/// wrong password and a service that cannot be reached say so in the
/// form, which stays open, and the service the form logs in to is the
/// one the user chose last, not the site that asks.
#[test]
fn review_0071_the_form_says_what_the_wallet_says_and_whole() {
    let (mut text, styles) = chrome();
    // Changed by the author after the review: the service's field
    // stands in the first line after the words "Vy-ID hos", which are
    // its name; it was "ID-tjänst", over the field.
    let names = ["Vy-ID hos", "Namn", "Lösenord (bara här)"];
    let plain = form_drawn(&mut text, &styles, MIN_WINDOW_W, (HOST, "ada"), None, "");
    for name in names {
        assert!(plain.iter().any(|t| t == name), "{name}: {plain:?}");
    }
    for said in [
        "Namnet ska vara 3–20 tecken: a–z, 0–9 och _, med en bokstav först.",
        "Lösenordet ska vara minst 10 tecken och inte vara namnet.",
        "Namnet är upptaget hos den här tjänsten.",
        "Fel namn eller lösenord.",
        "För många försök. Vänta en stund och försök igen.",
        "ID-tjänsten gick inte att nå.",
        "ID-tjänsten svarade nej (503).",
        "ID-tjänsten svarade något som inte stämmer. Ingenting är sparat.",
    ] {
        let form = form_drawn(&mut text, &styles, MIN_WINDOW_W, (HOST, "ada"), None, said);
        assert!(form.iter().any(|t| t == said), "{said}: {form:?}");
        // The names of the two fields under it give way; the first
        // line stands (changed with the names above).
        let gone = |n: &&str| !form.iter().any(|t| t == *n);
        assert!(names[1..].iter().all(gone) && !gone(&names[0]), "{said}");
    }
    // A field with the keys, and one without.
    let long = format!("id.{}.exempel.test", "a".repeat(80));
    let mut service = committed(&long);
    let name = committed("ada");
    for focused in [false, true] {
        if focused {
            service.focus_at(long.len());
        }
        let form = PanelView::Form {
            service: &service,
            name: &name,
            password_chars: 0,
            password_focused: false,
            asked_by: None,
            note: "",
            busy: false,
        };
        let (list, _, _) = draw_panel(&mut text, &styles, &form, MIN_WINDOW_W);
        let field = panel_parts(MIN_WINDOW_W, true).fields[0];
        let (mut clip, mut caret) = (None, None);
        for op in vy_dl::decode(&list).unwrap() {
            match op {
                vy_dl::Op::ClipPush { x, w, .. } if clip.is_none() => clip = Some((x, x + w)),
                vy_dl::Op::Rect { x, w, .. } if clip.is_some() && w == 1.0 => caret = Some(x),
                vy_dl::Op::ClipPop if clip.is_some() => break,
                _ => {}
            }
        }
        let (left, right) = clip.expect("the field's text is cut to the field");
        assert!(left >= field.x && right <= field.right());
        if focused {
            let caret = caret.expect("the caret");
            assert!(caret >= left && caret < right, "{caret} in {left}..{right}");
        } else {
            assert_eq!(caret, None);
            assert!(texts(&list).iter().any(|t| t == "….exempel.test"));
        }
    }
    // Through the shell: the service's word, and whose service.
    let dir = scratch("said");
    let world = World::new();
    let mut shell = shell_over(&world, &dir, 800.0);
    register(&mut shell, "ada");
    log_out(&mut shell);
    shell.resize(MIN_WINDOW_W, 600.0, 1.0);
    shell.open_tab_loaded(page_at("spel.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    shell.advance_clock(DIALOG_ARM_MS);
    let login = seen(&mut shell).allow.expect("\"Logga in\"");
    click_at(&mut shell, login);
    assert_eq!(shell.panel_note(), Some(""), "the form, for the page");
    // The name's field has the keys: the service's is filled in.
    shell.text_input("ada");
    tap(&mut shell, key::TAB, 0);
    shell.text_input("fel lösenord här");
    tap(&mut shell, key::ENTER, 0);
    until(&mut shell, "the service's answer", |s| {
        s.panel_note().is_some_and(|n| !n.is_empty())
    });
    assert_eq!(shell.panel_note(), Some("Fel namn eller lösenord."));
    assert!(shell.who().is_none() && seen(&mut shell).panel.is_some());
    *world.down.lock().unwrap() = true;
    shell.text_input(PASSWORD);
    tap(&mut shell, key::ENTER, 0);
    until(&mut shell, "no answer", |s| {
        s.panel_note().is_some_and(|n| n.contains("nå"))
    });
    assert_eq!(shell.panel_note(), Some("ID-tjänsten gick inte att nå."));
    *world.down.lock().unwrap() = false;
    shell.text_input(PASSWORD);
    tap(&mut shell, key::ENTER, 0);
    until(&mut shell, "the login", |s| s.who().is_some());
    let who = shell.who().expect("logged in");
    assert_eq!((who.name.as_str(), who.service.as_str()), ("ada", HOST));
    done(shell, &dir);
}

/// SPEC-11.3.8, SPEC-8.2.3, SPEC-7.4.7: every question the shell asks
/// stands in its own row, and says of which site. Through the shell, in
/// a window 480 wide and one 1920: a question about a capability at the
/// load, one about a publisher that is not confirmed, one about clearing
/// what a page has saved, and one about identity each lie over the
/// address row from edge to edge and above the page's area, name the
/// site, and are drawn there and nowhere in the page's area; the one
/// about the publisher says that it is not confirmed. A page that is a
/// file is asked about nothing. A page that asks for two things asks
/// twice, and the user leaves without an answer by closing the tab at
/// its cross, by Ctrl+W, or by looking at the address with Ctrl+L:
/// nothing is kept, and the site asks again the next time.
#[test]
fn review_0071_every_question_stands_in_the_row_and_names_its_site() {
    let dir = scratch("row");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    // A tab that stays, so that closing the others closes no window.
    shell.open_tab(None);
    let two = r#""clipboard": {}, "persist_frame": {}"#;
    let yellow = [0xFF, 0xF4, 0xD6, 0xFF];
    for width in [480.0_f32, 1920.0] {
        shell.resize(width, 600.0, 1.0);
        let standing = |shell: &mut Shell, site: &str, word: &str| {
            let asked = shell.question().unwrap_or_default();
            assert!(asked.contains(site) && asked.contains(word), "{asked}");
            let layout = seen(shell);
            let dialog = Rect::new(4.0, 36.0, width - 8.0, DIALOG_H);
            assert_eq!(layout.dialog, Some(dialog), "{width}: {asked}");
            assert!(dialog.bottom() <= layout.page.y, "{width}");
            let frame = shell.frame();
            assert_eq!(frame.pixel(12, 40), Some(yellow), "{width}: {asked}");
            let top = layout.page.y as u32;
            assert!(
                rows_from(frame, top).chunks_exact(4).all(|p| p != yellow),
                "{width}: the question's colour in the page's area"
            );
        };
        // A capability, at the load.
        let tab = shell.open_tab_loaded(page_at("spel.example", 0, two));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        standing(&mut shell, "spel.example", "urklippet");
        // Clearing what the page has saved comes before it.
        shell.ask_clear_storage();
        standing(&mut shell, "vy://spel.example", "Rensa");
        shell.advance_clock(DIALOG_ARM_MS);
        let cancel = seen(&mut shell).deny.unwrap();
        click_at(&mut shell, cancel);
        standing(&mut shell, "spel.example", "urklippet");
        shell.close_tab(tab);
        // A publisher that is not confirmed.
        let tab = shell.open_tab_loaded(unconfirmed_page("ny.example"));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        standing(&mut shell, "ny.example", "inte bekräftad");
        shell.close_tab(tab);
        // Identity.
        let tab = shell.open_tab_loaded(page_at("vem.example", 2, IDENTITY));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        press_in_page(&mut shell);
        standing(&mut shell, "vem.example", "vem du är");
        shell.close_tab(tab);
    }
    shell.resize(800.0, 600.0, 1.0);
    // A file.
    let mut file = page_at("spel.example", 0, two);
    file.origin = None;
    file.display = "/home/ada/sida.vyp".into();
    let tab = shell.open_tab_loaded(file);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.question(), None, "a file is asked about nothing");
    shell.close_tab(tab);
    // Two questions, and three ways out without an answer.
    for way in ["the cross", "Ctrl+W", "Ctrl+L"] {
        let tab = shell.open_tab_loaded(page_at("spel.example", 0, two));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert!(
            shell.question().is_some_and(|q| q.contains("urklippet")),
            "{way}: asked again, as the first time"
        );
        match way {
            "the cross" => {
                let layout = seen(&mut shell);
                let (_, _, cross) = *layout.tabs.iter().find(|t| t.0 == tab).unwrap();
                click_at(&mut shell, cross);
            }
            "Ctrl+W" => tap(&mut shell, hid::W, modifier::CTRL),
            _ => {
                tap(&mut shell, hid::L, modifier::CTRL);
                assert!(shell.address().focused() && seen(&mut shell).dialog.is_none());
                assert_eq!(shell.address().text(), "vy://spel.example/");
                tap(&mut shell, key::ESCAPE, 0);
                assert!(in_sight(&mut shell), "{way}: and back");
                shell.close_tab(tab);
            }
        }
        assert!(!shell.tab_ids().contains(&tab), "{way}");
    }
    // One answered, the next stands in the same place.
    let tab = shell.open_tab_loaded(page_at("spel.example", 0, two));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.advance_clock(DIALOG_ARM_MS);
    let layout = seen(&mut shell);
    click_at(&mut shell, layout.deny.unwrap());
    assert!(shell.question().is_some_and(|q| q.contains("bakgrunden")));
    assert_eq!(seen(&mut shell).dialog, layout.dialog);
    assert_eq!(
        shell.tab_badges(tab),
        [("clipboard", false), ("persist_frame", false)]
    );
    done(shell, &dir);
}

/// SPEC-11.3.8: the words of the three questions that came to the row
/// with this branch. From 480 wide and up, for a short name, a long one
/// of many labels, one in punycode, and addresses with a port: the first
/// line is one of the question's wordings, whole, and shows the end of
/// the site's name (its last label, or the whole of a name without a
/// dot); the question about a publisher says in every wording that it is
/// not confirmed; the second line is a whole wording; and both end
/// before the answers begin. (A name whose last label is long is finding
/// 2; a name of wide letters loses the end of its first line at 480.)
#[test]
fn review_0071_the_other_questions_name_the_site_from_480_up() {
    let (mut text, styles) = chrome();
    let long = format!("spel.example.{}.annan.test", "a".repeat(56));
    let hosts = [
        "spel.example",
        long.as_str(),
        "a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q.r.s.t.u.v.x.y.z.annan.test",
        "xn--bcher-kva.example",
        "127.0.0.1:8443",
        "localhost:20555",
    ];
    let caps = [
        "net",
        "storage",
        "clipboard",
        "hires_time",
        "ime",
        "persist_frame",
    ];
    for width in [480.0, 560.0, 640.0, 800.0, 1024.0, 1280.0, 1920.0] {
        for host in hosts {
            let end = host.rsplit('.').next().unwrap();
            let origin = format!("vy://{host}");
            let mut asks = vec![Ask::Unconfirmed(host), Ask::ClearStorage(&origin)];
            asks.extend(caps.map(|cap| Ask::Capability(host, cap)));
            for ask in asks {
                let (who, what) = ask.row_lines();
                let shown = row(&mut text, &styles, &ask, width);
                let at = format!("{width}: {} / {}", shown.0, shown.1);
                assert!(who.contains(&shown.0) && what.contains(&shown.1), "{at}");
                assert!(shown.0.contains(end), "{at}: the end of {host}");
                let says = shown.0.to_lowercase().contains("bekräftad");
                assert_eq!(says, matches!(ask, Ask::Unconfirmed(_)), "{at}");
            }
        }
    }
    for line in Ask::Unconfirmed("spel.example").row_lines().0 {
        assert!(line.to_lowercase().contains("bekräftad"), "{line}");
    }
}
