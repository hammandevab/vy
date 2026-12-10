//! Review 0070 (docs/reviews/0070-fragan-i-raden.md): the question about
//! identity in the shell's own row, tried through the shell's model
//! without a window (its tabs on threads, a wallet over an ID service in
//! this process) and through the chrome's own drawing. The tests stand
//! here and not in `vy-shell` because that crate is near its size
//! (SPEC-12.3.1) and nothing here needs more of the shell than it shows
//! anybody.
//!
//! A test that is ignored is red on the branch and names its finding; it
//! asks for the right behaviour, and turns green when the finding is
//! fixed. The others hold, and are the evidence for what the review page
//! says holds.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vy_abi::{button, key, modifier};
use vy_id::keep::Keep;
use vy_id::wallet::world::{World, HOST, PASSWORD};
use vy_manifest::{Draft, SigningKey};
use vy_render::TextEngine;
use vy_shell::address::AddressField;
use vy_shell::chrome::{
    draw, draw_dialog, host_tail, Ask, Layout, PageView, Rect, Styles, TabInfo, View, DIALOG_H,
    MIN_WINDOW_W, PANEL_H,
};
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::LoadedPage;
use vy_shell::process::Inbound;
use vy_shell::shell::{hid, Incoming, Shell, DIALOG_ARM_MS};

const TIMEOUT: Duration = Duration::from_secs(60);
/// What the page of these tests paints everywhere it can.
const RED: [u8; 4] = [0xFF, 0, 0, 0xFF];
/// The account button while its panel is open (`chrome::BUTTON_BG`).
const IDENTITY: &str = r#""identity": {}"#;
/// A name as long as an account's may be.
const LONG_NAME: &str = "abcdefghijklmnopqrst";

// ---- a shell, a page and a user ---------------------------------------

/// A page that paints all it can red, far beyond its own area, and asks
/// who the user is at every event of the kind `ask`: 2 is a
/// `POINTER_DOWN`, 5 a `KEY_DOWN`.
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

/// The asking page at `vy://<authority>/`, signed and verified: trusted,
/// with the manifest's capabilities as `caps` says them.
fn page_at(authority: &str, ask: u8, caps: &str) -> LoadedPage {
    let wasm = asking_wasm(ask);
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

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-review-0070-{tag}-{}", std::process::id()));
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

/// A shell 800 wide with the asking page at `spel.example` in a tab.
fn shell_with_page(tag: &str, ask: u8, name: Option<&str>) -> (Shell, u32, PathBuf) {
    let dir = scratch(tag);
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    if let Some(name) = name {
        register(&mut shell, name);
    }
    let tab = shell.open_tab_loaded(page_at("spel.example", ask, IDENTITY));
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

/// Ctrl+L as a keyboard gives it: Ctrl goes down first, and the page
/// that has the keys is told of it.
fn ctrl_l(shell: &mut Shell) {
    shell.key(hid::CTRL_LEFT, true, modifier::CTRL, false);
    tap(shell, hid::L, modifier::CTRL);
    shell.key(hid::CTRL_LEFT, false, 0, false);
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

/// True when the frame the user sees has the question in the shell's row.
fn in_sight(shell: &mut Shell) -> bool {
    let layout = seen(shell);
    layout.dialog.is_some_and(|d| d.bottom() <= layout.page.y)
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

fn committed(address: &str) -> AddressField {
    let mut field = AddressField::default();
    field.set_committed(address);
    field
}

/// The chrome of a window `width` wide with a page in it and nothing
/// else: the tests add what they try.
fn view<'a>(tabs: &'a [TabInfo], address: &'a AddressField, width: f32) -> View<'a> {
    View {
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
        locked: false,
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
    }
}

/// The texts of a display list in order, each with its style.
fn texts(list: &[u8]) -> Vec<(u16, String)> {
    vy_dl::decode(list)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text { style_id, text, .. } => {
                Some((*style_id, String::from_utf8_lossy(text).into_owned()))
            }
            _ => None,
        })
        .collect()
}

/// The two lines of a question about identity as a window `width` wide
/// shows them; they end before the first answer begins.
fn row(text: &mut TextEngine, styles: &Styles, ask: &Ask<'_>, width: f32) -> (String, String) {
    let (list, w, h) = draw_dialog(text, styles, ask, width - 8.0);
    assert_eq!((w, h), (width - 8.0, DIALOG_H));
    let shown = texts(&list);
    assert_eq!(shown.len(), 4, "two lines and two answers: {shown:?}");
    let (yes, no) = ask.answers();
    assert_eq!((shown[2].1.as_str(), shown[3].1.as_str()), (yes, no));
    let widest = shown[..2]
        .iter()
        .map(|(style, s)| text.measure(*style, 0.0, s).unwrap().w)
        .fold(0.0, f32::max);
    // The first answer's left edge in the question's own coordinates,
    // and the lines start 12 in.
    let room = w - 168.0 - 12.0;
    assert!(
        widest <= room,
        "{width}: a line {widest} wide reaches the answers"
    );
    (shown[0].1.clone(), shown[1].1.clone())
}

/// What the address field draws: its text, the room the text has, and
/// where the caret is drawn when the field has the keys.
fn address_drawn(list: &[u8], layout: &Layout) -> (String, f32, Option<f32>) {
    let mut room = None;
    let (mut shown, mut caret) = (None, None);
    for op in vy_dl::decode(list).unwrap() {
        match op {
            vy_dl::Op::ClipPush { x, w, .. } if room.is_none() && x == layout.address_text_x => {
                room = Some(w);
            }
            vy_dl::Op::Text { text, .. } if room.is_some() && shown.is_none() => {
                shown = Some(String::from_utf8_lossy(&text).into_owned());
            }
            vy_dl::Op::Rect { x, w, .. } if room.is_some() && caret.is_none() && w == 1.0 => {
                caret = Some(x - layout.address_text_x);
            }
            vy_dl::Op::ClipPop if room.is_some() => break,
            _ => {}
        }
    }
    (shown.unwrap_or_default(), room.expect("the field"), caret)
}

/// True when `line` names the site `host`: whole, or in one of the forms
/// a long name has in the row, which end at a dot or show a label by its
/// start (`host_tail`; finding 2).
fn names(line: &str, host: &str) -> bool {
    [48, 32, 24, 16, 12]
        .iter()
        .any(|most| line.contains(&host_tail(host, *most)))
}

fn identity<'a>(host: &'a str, name: &'a str, unconfirmed: bool) -> Ask<'a> {
    Ask::Identity {
        host,
        name,
        service: HOST,
        unconfirmed,
    }
}

// ---- what does not hold ------------------------------------------------

/// Finding 1. SPEC-G.2.5: the question cannot be answered by the press
/// that brought it up, and the client holds every question to more: a
/// click on "Tillåt" counts only when the question has been up for
/// `DIALOG_ARM_MS`, so that nobody answers what they have not seen. A
/// question about identity is out of sight while the address field has
/// the keys, and the time it waits there counts. Here the page asks at
/// the key the user presses on the way to the address field (Ctrl, of
/// Ctrl+L): the question is never in a frame. The user clicks the
/// account button to see who is logged in. That opens the panel, takes
/// the keys from the address field and puts the question in the row,
/// with "Tillåt" under the pointer; the click that closes the panel
/// again says yes.
#[test]
fn review_0070_no_click_answers_a_question_that_has_not_been_in_sight() {
    let (mut shell, tab, dir) = shell_with_page("unseen", 5, Some("ada_lovelace"));
    let button = seen(&mut shell).account.expect("the account button");
    // The left of the button: where "Tillåt" stands when a question does.
    let (x, y) = (button.x + 10.0, button.y + button.h / 2.0);
    ctrl_l(&mut shell);
    pump(&mut shell);
    assert!(shell.question().is_some(), "the page asked at the Ctrl");
    // How long the user has had the question in sight, at the least.
    let mut sight = 0;
    let before = in_sight(&mut shell);
    shell.advance_clock(5_000);
    if before && in_sight(&mut shell) {
        sight += 5_000;
    }
    click(&mut shell, x, y);
    let after = in_sight(&mut shell);
    shell.advance_clock(150);
    if after {
        sight += 150;
    }
    click(&mut shell, x, y);
    pump(&mut shell);
    let granted = shell.tab_badges(tab) == [("identity", true)];
    assert!(
        !granted || sight >= DIALOG_ARM_MS,
        "two clicks on the account button told the page who the user is: the question had been in sight for {sight} ms"
    );
    done(shell, &dir);
}

/// Finding 2. SPEC-G.2.1: a site with a long name is named by the end of
/// its name, for the end says whose the site is. The end is cut by the
/// count of characters (the question) or by what has room (the address
/// field), wherever that falls: inside a label too. A site whose name
/// ends with the letters of another's is then shown as "…" and the
/// other's whole name, which reads as a site under it.
#[test]
fn review_0070_a_long_name_is_not_cut_to_another_sites_name() {
    let (mut text, styles) = chrome();
    let host = format!("{}storbanken.test", "x".repeat(20));
    let mut read = Vec::new();
    for width in [480.0, 640.0, 800.0] {
        let asks = [
            identity(&host, "ada", false),
            Ask::Login {
                host: &host,
                unconfirmed: true,
            },
        ];
        for ask in asks {
            let who = row(&mut text, &styles, &ask, width).0;
            if who.contains("…storbanken.test") {
                read.push(format!("{width}: {who}"));
            }
        }
    }
    // The address field cuts by the same rule, to the room it has.
    let (tabs, address) = (one_tab(), committed(&format!("vy://{host}/")));
    for width in 340..1100 {
        let mut v = view(&tabs, &address, width as f32);
        v.badges = &[("identity", false)];
        let (list, layout) = draw(&v, &mut text, &styles);
        let shown = address_drawn(&list, &layout).0;
        if shown == "vy://…storbanken.test" {
            read.push(format!("{width}: {shown}"));
            break;
        }
    }
    assert!(
        read.is_empty(),
        "{host} is shown as a site of storbanken.test: {read:?}"
    );
}

/// Finding 3. SPEC-9.6.1: while the question stands the address is not
/// in sight, and the way to see it is Ctrl+L, which puts the question
/// away and gives the field the keys. A field that has the keys draws
/// the address from its start and has no way to show the rest: the
/// caret, at the end, is drawn outside it. Of a long name the user then
/// sees the start, which anybody can choose, and never the end.
#[test]
fn review_0070_an_address_being_edited_can_be_seen_to_its_end() {
    let (mut text, styles) = chrome();
    let host = format!("spel.example.{}.annan.test", "a".repeat(56));
    let tabs = one_tab();
    let mut address = committed(&format!("vy://{host}/"));
    address.focus_all();
    assert_eq!(address.caret(), address.text().len(), "Ctrl+L: at the end");
    let (list, layout) = draw(&view(&tabs, &address, 800.0), &mut text, &styles);
    let (_, room, caret) = address_drawn(&list, &layout);
    let caret = caret.expect("the caret");
    assert!(
        caret <= room,
        "the caret at the end of the address is drawn {caret} into a field that shows {room}: the end of the name cannot be seen"
    );
}

/// Finding 4. SPEC-G.2.1: the question says which site asks and what the
/// site is told (the name, the account's number, the ID service), and
/// when the publisher is not confirmed it says so (SPEC-G.2.7). A window
/// could be 320 wide, and under 480 the lines were cut: at 320 the
/// question of a site whose publisher is not confirmed named no site at
/// all, and at 480 an account with a long name lost the ID service.
///
/// Changed by the author after the review: the row has no room for the
/// question under 480, so the window is no narrower than that
/// (SPEC-11.3.8, `MIN_WINDOW_W`), and the test tries the widths from
/// there instead of from 320. A long name is named by one of the forms
/// `host_tail` gives it (finding 2), not by its last twelve characters.
#[test]
fn review_0070_the_question_is_whole_in_any_window() {
    let (mut text, styles) = chrome();
    let long = format!("spel.example.{}.annan.test", "a".repeat(56));
    let mut cut = Vec::new();
    assert_eq!(MIN_WINDOW_W, 480.0);
    for width in [MIN_WINDOW_W, 500.0, 540.0, 600.0] {
        for host in ["spel.example", long.as_str()] {
            for (name, unconfirmed) in [("ada", false), ("ada", true), (LONG_NAME, false)] {
                let ask = identity(host, name, unconfirmed);
                let (who, what) = ask.row_lines();
                let shown = row(&mut text, &styles, &ask, width);
                let named = names(&shown.0, host);
                if !who.contains(&shown.0) || !what.contains(&shown.1) || !named {
                    cut.push(format!("{width}: {} / {}", shown.0, shown.1));
                }
            }
        }
    }
    assert!(cut.is_empty(), "cut: {cut:#?}");
}

/// Finding 5. SPEC-9.6.1: the address field says where the user is. The
/// marks of the page stand in the same field and take their room first,
/// and how many there are is the page's to choose: a badge for each
/// capability its manifest asks for, a mark while it sounds, one when it
/// has no semantic tree. In a window of the size the client opens with,
/// what is left shows the name cut inside its last label, and in a
/// window of 800 nothing at all. (Older than this branch; the branch
/// made the field show the end of a name, where it has room.)
#[test]
fn review_0070_the_address_keeps_its_room_whatever_a_page_asks_for() {
    let (mut text, styles) = chrome();
    let (tabs, address) = (one_tab(), committed("vy://bank.example.attacker.test/"));
    let badges = [
        ("net", true),
        ("storage", true),
        ("clipboard", true),
        ("hires_time", true),
        ("ime", true),
        ("persist_frame", true),
        ("identity", false),
    ];
    let mut lost = Vec::new();
    for width in [800.0, 1024.0] {
        let mut v = view(&tabs, &address, width);
        v.badges = &badges;
        v.sound = Some(false);
        v.inaccessible = true;
        let (list, layout) = draw(&v, &mut text, &styles);
        let (shown, room, _) = address_drawn(&list, &layout);
        let wide = text.measure(styles.address(), 0.0, &shown).unwrap().w;
        if !shown.contains("attacker.test") || wide > room {
            lost.push(format!("{width}: {shown:?} in a room of {room}"));
        }
    }
    assert!(lost.is_empty(), "whose site it is cannot be read: {lost:?}");
}

/// Finding 6. SPEC-G.2.5; review 0069:2. The panel where a password is
/// typed does not move under the pointer when a question comes or goes:
/// so the notes and the threat analysis say. With the find bar open it
/// does. The bar moves down for a question that lies over the page, the
/// panel hangs under the bar, and a page makes such a question come by
/// going to a page that asks one at its load.
#[test]
fn review_0070_the_panel_does_not_move_when_a_question_comes() {
    let (mut text, styles) = chrome();
    let (tabs, address) = (one_tab(), committed("vy://spel.example/"));
    let asks = [
        None,
        Some(Ask::Capability("spel.example", "clipboard")),
        Some(Ask::Login {
            host: "spel.example",
            unconfirmed: false,
        }),
    ];
    let tops: Vec<f32> = asks
        .into_iter()
        .map(|ask| {
            let mut v = view(&tabs, &address, 800.0);
            (v.panel, v.find, v.ask) = (Some(true), true, ask);
            draw(&v, &mut text, &styles).1.panel.expect("the panel").y
        })
        .collect();
    assert!(
        tops.iter().all(|y| *y == tops[0]),
        "the panel's top with no question, one over the page and one in the row: {tops:?}"
    );
}

/// Finding 7. SPEC-G.2.5: the login opens only from the shell's row, and
/// what tells the shell's panel from one a page paints is the row above
/// it: the question there, or the account button, lit. A window under
/// 362 wide has no account button. There the panel is opened from the
/// question, and when the page that asked goes (it leaves, or its
/// process ends) the question goes with it and the panel stays, with
/// nothing in the row to say that it is the shell's.
///
/// Changed by the author after the review (finding 9): the panel no
/// longer hangs under the row with a sign above it. It lies over the
/// tab strip and the row themselves, where no page draws, and that is
/// what the test now holds it to.
#[test]
fn review_0070_an_open_panel_has_its_sign_in_the_row() {
    let dir = scratch("sign");
    let mut shell = shell_over(&World::new(), &dir, 340.0);
    let tab = shell.open_tab_loaded(page_at("spel.example", 2, IDENTITY));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    shell.advance_clock(DIALOG_ARM_MS);
    let login = seen(&mut shell).allow.expect("\"Logga in\"");
    click_at(&mut shell, login);
    assert!(seen(&mut shell).panel.is_some() && in_sight(&mut shell));
    say(&mut shell, tab, Inbound::Gone { error: None });
    let layout = seen(&mut shell);
    assert!(
        layout.panel.is_none_or(|p| p.bottom() <= layout.page.y),
        "the login form is open, and not in the shell's own rows"
    );
    done(shell, &dir);
}

/// Finding 8. SPEC-G.2.5: the account button is lit while its panel is
/// open, and is then the sign that the panel is the shell's. Its width is
/// measured for the words as they stand when it is not lit; lit, they
/// are bold and have no room, so the button that says "Vy-ID: ada" says
/// "Vy-ID: a…" for as long as the panel is open.
///
/// Changed by the author after the review (finding 9): the button no
/// longer lights, for the panel lies over it. The test still holds that
/// it says the same with the panel open as without.
#[test]
fn review_0070_the_lit_button_says_what_the_button_says() {
    let (mut text, styles) = chrome();
    let (tabs, address) = (one_tab(), committed("vy://spel.example/"));
    for label in ["Vy-ID: ada", "Vy-ID: logga in"] {
        let said: Vec<Vec<String>> = [None, Some(false)]
            .into_iter()
            .map(|panel| {
                let mut v = view(&tabs, &address, 800.0);
                (v.account, v.panel) = (Some(label), panel);
                let (list, _) = draw(&v, &mut text, &styles);
                let all = texts(&list).into_iter().map(|t| t.1);
                all.filter(|t| t.starts_with("Vy-ID")).collect()
            })
            .collect();
        assert_eq!(said[1], said[0], "lit, and not");
        assert_eq!(said[0], [label]);
    }
}

/// Finding 9, the half of review 0069:10 that is left. SPEC-G.2.5: "Ett
/// lösenord skrivs aldrig i en sidas yta." The question moved to the
/// row; the panel where the password is typed hangs under it, over the
/// page's area. A page cannot draw over the panel while it is there, and
/// draws in the same place when it is not: here it paints it red.
#[test]
fn review_0070_where_the_login_form_stands_is_not_the_pages_to_paint() {
    let (mut shell, _, dir) = shell_with_page("form", 2, None);
    shell.toggle_panel();
    let panel = seen(&mut shell).panel.expect("the login form");
    shell.toggle_panel();
    assert!(seen(&mut shell).panel.is_none());
    let (x, y) = (panel.x + panel.w / 2.0, panel.y + panel.h / 2.0);
    let painted = shell.frame().pixel(x as u32, y as u32).unwrap();
    assert_ne!(
        painted, RED,
        "with no panel open the page painted where the login form stands"
    );
    done(shell, &dir);
}

// ---- what holds ---------------------------------------------------------

/// SPEC-G.2.5, SPEC-9.6.1: the row under the tabs is never a page's to
/// draw in. A page that paints far beyond its area on every side leaves
/// no pixel above its area, in windows from 320 to 1920 wide at scales
/// from 1 to 3: with no question, with the question in the row, with the
/// address field in use, with the find bar, with devtools, with the
/// login form, and with the page zoomed. The same holds where the window
/// draws the page under the frame (the GL path, as the model has it):
/// the frame is opaque above the page's area, and the page's place
/// begins under it. The question stands wholly above the page's area.
#[test]
fn review_0070_no_page_draws_in_the_shells_row() {
    let (mut shell, _, dir) = shell_with_page("row", 2, None);
    let check = |shell: &mut Shell, state: &str| {
        for (width, scale) in [
            (320.0, 3.0),
            (480.0, 1.25),
            (640.0, 2.0),
            (800.0, 1.0),
            (1920.0, 1.5),
        ] {
            let at = format!("{state}, {width} wide at {scale}");
            shell.resize(width, 300.0, scale);
            settle(shell, 1, TIMEOUT).unwrap();
            let layout = seen(shell);
            let top = (layout.page.y * scale).round() as u32;
            assert_eq!(layout.page.y, 78.0, "{at}");
            if let Some(d) = layout.dialog {
                assert!(d.y >= 34.0 && d.bottom() <= layout.page.y, "{at}: {d:?}");
            }
            let frame = shell.frame().clone();
            assert_eq!(frame.pixel(1, top + 1), Some(RED), "{at}: the page");
            let above = &frame.data[..(top * frame.width * 4) as usize];
            assert!(above.chunks_exact(4).all(|p| p != RED), "{at}: red above");
            // The page drawn by the window, under the frame.
            shell.set_page_layer(true);
            let frame = shell.frame().clone();
            let above = &frame.data[..(top * frame.width * 4) as usize];
            assert!(above.chunks_exact(4).all(|p| p[3] == 0xFF), "{at}: a hole");
            assert_eq!(frame.pixel(1, top + 1), Some([0; 4]), "{at}");
            let place = shell.page_layer().expect("the page's place").place;
            assert!(
                place.at.1 >= i64::from(top) && place.clip.1 >= i64::from(top),
                "{at}: {place:?}"
            );
            shell.set_page_layer(false);
        }
        shell.resize(800.0, 600.0, 1.0);
        settle(shell, 1, TIMEOUT).unwrap();
    };
    check(&mut shell, "no question");
    press_in_page(&mut shell);
    assert!(in_sight(&mut shell));
    check(&mut shell, "the question");
    ctrl_l(&mut shell);
    assert!(!in_sight(&mut shell) && shell.address().focused());
    check(&mut shell, "the address in use");
    tap(&mut shell, key::ESCAPE, 0);
    tap(&mut shell, hid::F, modifier::CTRL);
    assert!(in_sight(&mut shell) && shell.find_open());
    check(&mut shell, "the find bar");
    tap(&mut shell, hid::F12, 0);
    assert!(seen(&mut shell).devtools.is_some());
    check(&mut shell, "devtools");
    shell.advance_clock(DIALOG_ARM_MS);
    let login = seen(&mut shell).allow.expect("\"Logga in\"");
    click_at(&mut shell, login);
    assert!(seen(&mut shell).panel.is_some());
    check(&mut shell, "the login form");
    shell.zoom_step(2);
    check(&mut shell, "zoomed");
    done(shell, &dir);
}

/// SPEC-G.2.5: a click on the question reaches its two answers and
/// nothing that lies under it. At 480, 640, 800, 1280 and 1920 a click
/// at every point of the row that is not one of the two answers changes
/// nothing: no answer, no field with the keys, no panel, no page loaded
/// again, no tab gone. Neither does a click right outside an answer's
/// edge or between the two, a click on "Tillåt" before the question has
/// been up for `DIALOG_ARM_MS` (the press that raised it and one right
/// after), or a press that starts in the page and is let up on "Tillåt".
/// Then "Tillåt" is yes.
#[test]
fn review_0070_a_click_on_the_question_reaches_its_answers_and_nothing_under() {
    let (mut shell, tab, dir) = shell_with_page("click", 2, Some("ada"));
    let state = |s: &Shell| {
        (
            s.question(),
            s.address().focused(),
            s.panel_note().is_some(),
            s.find_open(),
            s.tab_generation(tab),
            s.tab_ids(),
            s.tab_badges(tab),
        )
    };
    press_in_page(&mut shell);
    assert!(in_sight(&mut shell));
    let before = state(&shell);
    assert!(before.0.as_deref().is_some_and(|q| q.contains("ada")));
    // Not yet: the press that raised it was a moment ago.
    let allow = seen(&mut shell).allow.unwrap();
    click_at(&mut shell, allow);
    assert_eq!(state(&shell), before, "a click right away");
    // Down in the page, up on the answer.
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.bottom() - 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.advance_clock(DIALOG_ARM_MS);
    shell.pointer_move(allow.x + 5.0, allow.y + 5.0);
    shell.pointer_button(button::PRIMARY, false);
    pump(&mut shell);
    assert_eq!(state(&shell), before, "a press let up on the answer");
    for width in [480.0_f32, 640.0, 800.0, 1280.0, 1920.0] {
        shell.resize(width, 600.0, 1.0);
        let layout = seen(&mut shell);
        let (dialog, allow, deny) = (
            layout.dialog.unwrap(),
            layout.allow.unwrap(),
            layout.deny.unwrap(),
        );
        assert_eq!(
            (dialog.x, dialog.y, dialog.w, dialog.h),
            (4.0, 36.0, width - 8.0, 40.0),
            "from edge to edge, in the row"
        );
        for r in [allow, deny] {
            assert!(r.x >= dialog.x && r.right() <= dialog.right(), "{r:?}");
            assert!(r.y >= dialog.y && r.bottom() <= dialog.bottom(), "{r:?}");
        }
        assert!(allow.right() < deny.x);
        let mut points = Vec::new();
        for y in 34..78 {
            points.extend((0..width as u32).step_by(3).map(|x| (x as f32, y as f32)));
        }
        for r in [allow, deny] {
            let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            points.extend([(r.x - 0.5, cy), (r.right(), cy)]);
            points.extend([(cx, r.y - 0.5), (cx, r.bottom())]);
        }
        points.push(((allow.right() + deny.x) / 2.0, allow.y + 5.0));
        let mut tried = 0;
        for (x, y) in points {
            if allow.contains(x, y) || deny.contains(x, y) {
                continue;
            }
            click(&mut shell, x, y);
            tried += 1;
            assert_eq!(state(&shell), before, "a click at ({x}, {y}) of {width}");
        }
        assert!(tried > 3000, "{tried}");
    }
    let allow = seen(&mut shell).allow.unwrap();
    click(&mut shell, allow.x, allow.y);
    pump(&mut shell);
    assert_eq!(shell.question(), None);
    assert_eq!(shell.tab_badges(tab), [("identity", true)]);
    done(shell, &dir);
}

/// SPEC-G.2.5: while a question stands in the row the tabs are the
/// user's as ever. A new tab opens and has the keys in its address
/// field, and the question waits with its own tab; back there it is in
/// sight again and armed anew, so the click that brought it back, or one
/// right after, answers nothing. A tab closed while its question stands
/// takes the question with it and nothing is kept: its site is asked
/// about again.
#[test]
fn review_0070_the_tabs_are_the_users_while_a_question_stands() {
    let (mut shell, first, dir) = shell_with_page("tabs", 2, None);
    press_in_page(&mut shell);
    let asked = shell.question().expect("asked");
    assert!(asked.contains("spel.example"), "{asked}");
    let layout = seen(&mut shell);
    click_at(&mut shell, layout.new_tab);
    let new = shell.active_tab().expect("a new tab");
    assert_ne!(new, first);
    assert_eq!(shell.question(), None, "the new tab asks nothing");
    assert!(shell.address().focused() && !in_sight(&mut shell));
    // Back by a click on the first tab, and at once on "Logga in".
    let layout = seen(&mut shell);
    let (_, strip, _) = layout.tabs[0];
    click(&mut shell, strip.x + 10.0, strip.y + 10.0);
    assert_eq!(shell.active_tab(), Some(first));
    assert!(in_sight(&mut shell));
    let layout = seen(&mut shell);
    click_at(&mut shell, layout.allow.unwrap());
    pump(&mut shell);
    assert_eq!(shell.question(), Some(asked.clone()), "armed anew");
    assert_eq!(shell.panel_note(), None, "and no login opened");
    // The other tab is closed by its cross: the question stays.
    let (_, _, cross) = layout.tabs[1];
    click_at(&mut shell, cross);
    assert_eq!(shell.tab_ids(), [first]);
    assert_eq!(shell.question(), Some(asked.clone()));
    // A tab closed with its question.
    for _ in 0..2 {
        let other = shell.open_tab_loaded(page_at("annan.example", 2, IDENTITY));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        press_in_page(&mut shell);
        assert!(shell
            .question()
            .is_some_and(|q| q.contains("annan.example")));
        let layout = seen(&mut shell);
        let (_, _, cross) = *layout.tabs.iter().find(|t| t.0 == other).unwrap();
        click_at(&mut shell, cross);
        pump(&mut shell);
        assert_eq!(shell.tab_ids(), [first]);
        assert_eq!(shell.question(), Some(asked.clone()));
    }
    done(shell, &dir);
}

/// SPEC-G.2.5: no key answers a question about identity, in sight or
/// out of it. Enter, Escape, Tab, the space bar and a letter leave it
/// standing. Ctrl+L puts it out of the way for as long as the address
/// field has the keys, and there Tab, a typed space, and Enter in an
/// emptied field answer nothing either. It is in sight again when the
/// field is left: by Escape, by Enter in the emptied field, by a press
/// in the page, by a click on the tab. So a question waits unseen for as
/// long as the address field has the keys, and no longer.
#[test]
fn review_0070_no_key_answers_a_question_and_it_comes_back_when_the_address_is_left() {
    let (mut shell, tab, dir) = shell_with_page("keys", 2, None);
    press_in_page(&mut shell);
    let asked = shell.question().expect("asked");
    let standing = |shell: &mut Shell, when: &str| {
        pump(shell);
        assert_eq!(shell.question(), Some(asked.clone()), "{when}");
        assert_eq!(shell.panel_note(), None, "{when}: no login");
        assert_eq!(shell.tab_badges(tab), [("identity", false)], "{when}");
    };
    for code in [key::ENTER, key::ESCAPE, key::TAB, 0x2C, 0x0D] {
        tap(&mut shell, code, 0);
        shell.text_input(" ");
        standing(&mut shell, "a key with the question in sight");
        assert!(in_sight(&mut shell));
    }
    let hide = |shell: &mut Shell| {
        ctrl_l(shell);
        assert!(shell.address().focused() && !in_sight(shell));
    };
    hide(&mut shell);
    for code in [key::TAB, 0x2C, 0x0D] {
        tap(&mut shell, code, 0);
        shell.text_input(" ");
        standing(&mut shell, "a key with the question out of sight");
        assert!(
            !in_sight(&mut shell),
            "out of sight while the field is used"
        );
    }
    tap(&mut shell, key::ESCAPE, 0);
    standing(&mut shell, "Escape");
    assert!(in_sight(&mut shell), "back after Escape");
    hide(&mut shell);
    tap(&mut shell, hid::A, modifier::CTRL);
    tap(&mut shell, hid::BACKSPACE, 0);
    tap(&mut shell, key::ENTER, 0);
    standing(&mut shell, "Enter in an empty field");
    assert!(in_sight(&mut shell), "back after Enter");
    hide(&mut shell);
    press_in_page(&mut shell);
    standing(&mut shell, "a press in the page");
    assert!(in_sight(&mut shell), "back after a press in the page");
    hide(&mut shell);
    let (_, strip, _) = shell.layout().tabs[0];
    click(&mut shell, strip.x + 10.0, strip.y + 10.0);
    standing(&mut shell, "a click on the tab");
    assert!(in_sight(&mut shell), "back after a click on the tab");
    done(shell, &dir);
}

/// SPEC-G.2.5, SPEC-E.2.4: a page cannot keep the mouse from the
/// question. A page that holds the mouse lock and asks who the user is
/// loses the lock when the question is put, and is given no lock while
/// the question stands, though it has a fresh press: the pointer is the
/// user's, and a click on "Nej" is the answer.
#[test]
fn review_0070_a_question_takes_the_mouse_back_and_no_lock_is_given_under_it() {
    let (mut shell, tab, dir) = shell_with_page("lock", 5, None);
    let lock = |shell: &mut Shell| {
        press_in_page(shell);
        say(shell, tab, Inbound::Message(ToShell::PointerLock(true)));
        shell.pointer_locked()
    };
    assert!(lock(&mut shell), "a press and a request: the lock is given");
    shell.lock_held();
    assert_eq!(shell.question(), None);
    tap(&mut shell, 0x04, 0);
    pump(&mut shell);
    assert!(shell.question().is_some(), "the page asked at the key");
    assert!(!shell.pointer_locked(), "and the lock is the user's again");
    assert!(in_sight(&mut shell));
    assert!(!lock(&mut shell), "no lock under a question");
    let deny = seen(&mut shell).deny.unwrap();
    click_at(&mut shell, deny);
    pump(&mut shell);
    assert_eq!(shell.question(), None, "the click was the shell's");
    done(shell, &dir);
}

/// SPEC-G.2.1, SPEC-G.2.7: from 480 wide and up the first line of the
/// question is one of its wordings, whole, and names the site by the end
/// of its name: a short name, a long one, one of many labels, one in
/// punycode, an IPv4 and an IPv6 address with a port. It says that the
/// publisher is not confirmed exactly when it is not. From 640 the
/// second line is whole too, also for the longest name an account may
/// have. At every width a window may have, the lines end before the
/// answers begin (`row`). And the site's name is all a page chooses of
/// the question: what cannot be the host of an address is no address.
#[test]
fn review_0070_the_first_line_names_the_site_from_480_up() {
    let (mut text, styles) = chrome();
    let long = format!("spel.example.{}.annan.test", "a".repeat(56));
    let hosts = [
        "spel.example",
        long.as_str(),
        "a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q.r.s.t.u.v.x.y.z.annan.test",
        "xn--bcher-kva.example",
        "127.0.0.1:8443",
        "[2001:db8:0:0:0:0:0:1]:8443",
    ];
    for width in [320.0, 400.0, 480.0, 640.0, 800.0, 1024.0, 1280.0, 1920.0] {
        for host in hosts {
            for unconfirmed in [false, true] {
                for name in ["ada", LONG_NAME] {
                    let asks = [
                        identity(host, name, unconfirmed),
                        Ask::Login { host, unconfirmed },
                    ];
                    for ask in asks {
                        let (who, what) = ask.row_lines();
                        let shown = row(&mut text, &styles, &ask, width);
                        if width < 480.0 {
                            continue;
                        }
                        let at = format!("{width}: {}", shown.0);
                        assert!(who.contains(&shown.0), "{at}");
                        // Changed by the author after the review: by a
                        // form of `host_tail` (finding 2), where it was
                        // the name's last twelve characters.
                        assert!(names(&shown.0, host), "{at}");
                        let says = shown.0.to_lowercase().contains("bekräftad");
                        assert_eq!(says, unconfirmed, "{at}");
                        if width >= 640.0 {
                            assert!(what.contains(&shown.1), "{width}: {}", shown.1);
                        }
                    }
                }
            }
        }
    }
    for no_address in [
        "vy://bank.example@spel.example/",
        "vy://bank.example vill veta vem du är/",
        "vy://bänk.example/",
        "vy://bank.example\u{202e}/",
        "vy://bank.example%20/",
        "vy://bank.example#.spel.example/",
        "vy://bank_example/",
    ] {
        assert!(
            vy_proto::Address::parse(no_address).is_err(),
            "{no_address}"
        );
    }
    let address = vy_proto::Address::parse("vy://BANK.Example:443").unwrap();
    assert_eq!(address.to_string(), "vy://bank.example/");
}

/// SPEC-9.6.1: an address that has no room in its field is shown by its
/// host, whole, before anything of its path, and a host that has no room
/// by its end: a name made to begin as another site's is shown without
/// that beginning. A path that holds another address, or that is long,
/// is cut away; a port stays with its host. What is shown has room. A
/// field that has the keys draws the address as it is, to be edited.
#[test]
fn review_0070_the_address_field_shows_the_host_before_the_path() {
    let (mut text, styles) = chrome();
    let tabs = one_tab();
    let path = "p".repeat(300);
    let cases = [
        (
            "vy://spel.example/sida".to_string(),
            "vy://spel.example/sida",
        ),
        (
            "vy://bank.example.attacker.test/".to_string(),
            // Changed by the author after the review: cut at a dot
            // (finding 2), where it was "vy://…ample.attacker.test".
            "vy://….attacker.test",
        ),
        (
            "vy://attacker.test/vy://bank.example/".to_string(),
            "vy://attacker.test/…",
        ),
        (format!("vy://attacker.test/{path}"), "vy://attacker.test/…"),
        (
            format!("vy://attacker.test:8443/{path}"),
            "vy://attacker.test:8443/…",
        ),
    ];
    for (whole, want) in cases {
        let mut address = committed(&whole);
        let mut v = view(&tabs, &address, 480.0);
        v.badges = &[("identity", false)];
        let (list, layout) = draw(&v, &mut text, &styles);
        let (shown, room, _) = address_drawn(&list, &layout);
        assert_eq!(shown, want);
        assert!(text.measure(styles.address(), 0.0, &shown).unwrap().w <= room);
        address.focus_all();
        let mut v = view(&tabs, &address, 480.0);
        v.badges = &[("identity", false)];
        let (list, layout) = draw(&v, &mut text, &styles);
        assert_eq!(address_drawn(&list, &layout).0, whole, "being edited");
    }
}

/// SPEC-G.2.5: the login opens from the shell's row alone, from the
/// question there or from the account button. Nothing a page does opens
/// it: not its request, not a request its process makes without a
/// press, not a press or a key in it.
///
/// Changed by the author after the review (finding 9): the panel lay
/// under the row, with the question or a lit button above it as its
/// sign. It now lies over the tab strip and the row themselves, from
/// edge to edge, in the same place with a question and without one, and
/// with the form and with who is logged in. It covers the button, so it
/// is closed at its own button or with Escape.
#[test]
fn review_0070_the_login_opens_from_the_row_alone_and_the_row_says_so() {
    let (mut shell, tab, dir) = shell_with_page("opens", 2, None);
    let held = |shell: &mut Shell, when: &str| -> Option<Rect> {
        let layout = seen(shell);
        assert_eq!(
            layout.panel.is_some(),
            shell.panel_note().is_some(),
            "{when}"
        );
        if let Some(panel) = layout.panel {
            assert_eq!(panel, Rect::new(0.0, 0.0, 800.0, PANEL_H), "{when}");
            assert_eq!(panel.bottom(), layout.page.y, "{when}: above the page");
        }
        layout.panel
    };
    assert_eq!(held(&mut shell, "at the load"), None);
    let request = ToShell::IdRequest {
        id: 9,
        challenge: b"question".to_vec(),
    };
    say(&mut shell, tab, Inbound::Message(request));
    tap(&mut shell, 0x04, 0);
    assert_eq!(held(&mut shell, "a request without a press, a key"), None);
    assert_eq!(shell.question(), None);
    // The button, with no question in the row.
    let button = seen(&mut shell).account.expect("the account button");
    click_at(&mut shell, button);
    let plain = held(&mut shell, "the button").expect("the form");
    // The panel lies over the button: a click there is the panel's.
    click_at(&mut shell, button);
    assert_eq!(held(&mut shell, "the button again"), Some(plain));
    let close = seen(&mut shell).panel_parts.close;
    click_at(&mut shell, close);
    assert_eq!(held(&mut shell, "its own button"), None);
    // The page asks: a question, and no form until the user chooses it.
    press_in_page(&mut shell);
    assert!(in_sight(&mut shell));
    assert_eq!(held(&mut shell, "the question"), None);
    shell.advance_clock(DIALOG_ARM_MS);
    let login = seen(&mut shell).allow.unwrap();
    click_at(&mut shell, login);
    let asked = held(&mut shell, "\"Logga in\"").expect("the form");
    assert_eq!(asked, plain, "the panel lies where it lay");
    tap(&mut shell, key::ESCAPE, 0);
    assert_eq!(held(&mut shell, "Escape"), None);
    assert!(in_sight(&mut shell), "and the question is in the row again");
    // Somebody logged in: the same button, and the same place.
    let deny = seen(&mut shell).deny.unwrap();
    click_at(&mut shell, deny);
    register(&mut shell, "ada");
    pump(&mut shell);
    assert_eq!(held(&mut shell, "logged in"), None);
    let button = seen(&mut shell).account.unwrap();
    click_at(&mut shell, button);
    assert_eq!(held(&mut shell, "who is logged in"), Some(plain));
    done(shell, &dir);
}

/// SPEC-8.2.3, SPEC-G.2.5: the other questions stand in the row too.
///
/// Changed by the author after the review, which found that the shell
/// had two places for its questions and advised one: this test held
/// that a question about a capability lay over the top of the page's
/// area (it was `…_stand_where_they_stood`). It now holds that such a
/// question stands where the one about identity does, over the address
/// row and above the page; that a click where the address field lies
/// under it reaches nothing; that Ctrl+L puts it away and Escape brings
/// it back; that the find bar is where it is without a question; that
/// a page's request about identity raises no second question while it
/// waits; and that the panel lies over its answers, so that a click
/// there is the panel's and answers nothing until the panel is closed.
#[test]
fn review_0070_the_other_questions_stand_in_the_row_too() {
    let dir = scratch("others");
    let mut shell = shell_over(&World::new(), &dir, 800.0);
    let caps = r#""identity": {}, "clipboard": {}"#;
    let tab = shell.open_tab_loaded(page_at("spel.example", 2, caps));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let asked = shell.question().expect("the question of the load");
    assert!(
        asked.contains("spel.example") && asked.contains("urklipp"),
        "{asked}"
    );
    assert!(in_sight(&mut shell));
    let layout = seen(&mut shell);
    let (page, dialog) = (layout.page, layout.dialog.unwrap());
    assert_eq!(dialog, Rect::new(4.0, 36.0, 792.0, DIALOG_H));
    let (allow, deny) = (layout.allow.unwrap(), layout.deny.unwrap());
    click_at(&mut shell, layout.address);
    assert!(
        !shell.address().focused(),
        "the field is under the question"
    );
    assert_eq!(shell.question(), Some(asked.clone()));
    ctrl_l(&mut shell);
    assert!(shell.address().focused() && !in_sight(&mut shell));
    tap(&mut shell, key::ESCAPE, 0);
    assert_eq!(seen(&mut shell).dialog, Some(dialog), "in sight again");
    tap(&mut shell, hid::F, modifier::CTRL);
    let find = seen(&mut shell).find.expect("the find bar");
    assert_eq!(find.y, page.y + 8.0);
    tap(&mut shell, key::ESCAPE, 0);
    press_in_page(&mut shell);
    assert_eq!(shell.question(), Some(asked.clone()), "one at a time");
    // The panel over the question's answers.
    shell.advance_clock(DIALOG_ARM_MS);
    shell.toggle_panel();
    let panel = seen(&mut shell).panel.expect("the form");
    assert!(panel.contains(deny.x + 5.0, deny.y + 5.0), "{panel:?}");
    click_at(&mut shell, deny);
    click_at(&mut shell, allow);
    assert_eq!(shell.question(), Some(asked), "the panel's, not an answer");
    shell.toggle_panel();
    click_at(&mut shell, deny);
    pump(&mut shell);
    assert!(shell.tab_badges(tab).contains(&("clipboard", false)));
    // Now the page's request is the user's to answer, in the same row.
    press_in_page(&mut shell);
    assert!(shell.question().is_some_and(|q| q.contains("vem du är")));
    assert!(in_sight(&mut shell));
    assert_eq!(seen(&mut shell).dialog, Some(dialog));
    done(shell, &dir);
}
