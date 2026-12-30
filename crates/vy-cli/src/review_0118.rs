//! Granskning 0118 (docs/reviews/0118-vyberweb-utseende.md): VyberWeb's
//! window, and the welcome of an empty tab. The tests stand here and not
//! in `vy-shell`, which is near its size under SPEC-12.3.1, as the
//! branch's own (`shell_welcome_tests.rs`). Four hold, fynd 3 and 4 among
//! them since they were mended; fynd 2 is ignored until it is.

use std::path::{Path, PathBuf};
use std::time::Duration;
use vy_abi::{button, key, modifier};
use vy_render::TextEngine;
use vy_shell::address::AddressField;
use vy_shell::chrome::{
    draw, draw_bare, draw_dialog, draw_find, draw_panel, draw_status, Ask, PageView, PanelView,
    Rect, Styles, TabInfo, View, SHORTCUTS,
};
use vy_shell::headless::{headless_shell, settle};
use vy_shell::page::Source;
use vy_shell::shell::{hid, Shell};

const TIMEOUT: Duration = Duration::from_secs(60);
/// WCAG 2.2 AA for text (1.4.3).
const AA: f64 = 4.5;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A page that does nothing: no imports, an empty frame, no tree.
fn quiet_page(dir: &Path) -> Source {
    let wasm = wat::parse_str(
        r#"(module
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("quiet.wasm");
    std::fs::write(&path, &wasm).unwrap();
    Source::File { path, draft: None }
}

/// A shell `w` × `h` with one empty tab, drawn.
fn empty_tab(w: f32, h: f32) -> Shell {
    let mut shell = headless_shell(None, w, h, 1.0).unwrap();
    shell.open_tab(None);
    shell.frame();
    shell
}

fn click_at(shell: &mut Shell, r: Rect) {
    shell.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
}

fn tap(shell: &mut Shell, code: i32, modifiers: i32) {
    shell.key(code, true, modifiers, false);
    shell.key(code, false, modifiers, false);
}

/// Relative luminance of `0xRRGGBBAA` (WCAG 2.2).
fn luminance(c: u32) -> f64 {
    let channel = |shift: u32| {
        let v = f64::from((c >> shift) & 0xFF) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(24) + 0.7152 * channel(16) + 0.0722 * channel(8)
}

fn ratio(a: u32, b: u32) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Each text of `list` with its contrast against what lies under its
/// first letter: the rectangles drawn before it there, each over the
/// last by its alpha, on white.
fn contrasts(list: &[u8], text: &TextEngine) -> Vec<(String, f64)> {
    let ops = vy_dl::decode(list).unwrap();
    let mut out = Vec::new();
    for (i, op) in ops.iter().enumerate() {
        let vy_dl::Op::Text {
            x,
            y,
            style_id,
            text: words,
            ..
        } = op
        else {
            continue;
        };
        let style = text.get_style(*style_id).unwrap();
        let (px, py) = (x + 2.0, y + style.size_px * 0.6);
        let mut ground = [255.0_f64; 3];
        for o in &ops[..i] {
            if let vy_dl::Op::Rect {
                x, y, w, h, color, ..
            } = o
            {
                if px >= *x && px < x + w && py >= *y && py < y + h {
                    let a = f64::from(color & 0xFF) / 255.0;
                    for (g, shift) in ground.iter_mut().zip([24, 16, 8]) {
                        *g = *g * (1.0 - a) + f64::from((color >> shift) & 0xFF) * a;
                    }
                }
            }
        }
        let [r, g, b] = ground.map(|v| v.round() as u32);
        let under = (r << 24) | (g << 16) | (b << 8) | 0xFF;
        let said = String::from_utf8_lossy(words).into_owned();
        out.push((said, ratio(style.color, under)));
    }
    out
}

/// A view of the rows with everything they can carry.
fn view<'a>(
    address: &'a AddressField,
    tabs: &'a [TabInfo],
    badges: &'a [(&'static str, bool)],
    page: PageView<'a>,
) -> View<'a> {
    View {
        listening: None,
        volume: 100,
        width: 1400.0,
        height: 800.0,
        tabs,
        active: 1,
        address,
        can_back: true,
        can_forward: true,
        restricted: true,
        restriction: Some("utgivaren är inte bekräftad"),
        sandbox: Some("sandlåda: delvis"),
        inaccessible: true,
        needs_gpu: true,
        too_slow: false,
        locked: false,
        sealed_box: false,
        withheld: None,
        close_again: false,
        sound: Some(false),
        loading: true,
        badges,
        ask: None,
        page,
        zoom: 1.25,
        find: false,
        devtools: false,
        account: Some("Vy-ID: logga in"),
        panel: None,
        fullscreen: false,
        bare: None,
    }
}

/// Fråga 1 (SPEC-9.6.1, SPEC-11.3.11): a page is never shown as an empty
/// tab. With a page in the tab the welcome is gone from the layout, the
/// address row says whose the page is and not "Skriv en vy://-adress",
/// and clicks where an empty tab has its shortcuts and field reach the
/// page: nothing opens. Tab, Enter and Escape are the page's as before,
/// and in the address field of a page's tab Tab does nothing, as on main:
/// only an empty tab's field gives the keys to the shortcuts.
#[test]
fn review_0118_a_page_is_never_an_empty_tab() {
    let (w, h) = (1024.0, 720.0);
    let empty = empty_tab(w, h);
    let tiles = empty.layout().shortcuts.clone();
    let field = empty.layout().welcome_field.expect("the field");
    assert_eq!(tiles.len(), SHORTCUTS.len());
    empty.shutdown();

    let dir = std::env::temp_dir().join(format!("vy-review-0118-{}", std::process::id()));
    let mut shell = headless_shell(None, w, h, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.frame();
    assert_eq!(shell.tab_status(tab), "running");
    let generation = shell.tab_generation(tab);
    let layout = shell.layout().clone();
    assert!(layout.shortcuts.is_empty() && layout.welcome_field.is_none());
    let shows = |shell: &Shell| {
        let snap = shell.a11y_snapshot();
        (snap.address, snap.sem.len(), snap.focus)
    };
    assert_eq!(shows(&shell), ("quiet.wasm".to_string(), 0, None));
    assert_eq!(shell.title(), "quiet.wasm – VyberWeb");

    for r in tiles.iter().chain([&field]) {
        click_at(&mut shell, *r);
        settle(&mut shell, 1, TIMEOUT).unwrap();
    }
    for code in [key::TAB, key::TAB, key::ENTER, key::ESCAPE] {
        tap(&mut shell, code, 0);
    }
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.frame();
    assert_eq!(shell.tab_status(tab), "running");
    assert_eq!(shell.tab_generation(tab), generation, "nothing opened");
    assert_eq!(shows(&shell), ("quiet.wasm".to_string(), 0, None));
    assert!(!shell.address().focused());

    tap(&mut shell, hid::L, modifier::CTRL);
    assert!(shell.address().focused());
    tap(&mut shell, key::TAB, 0);
    assert!(shell.address().focused(), "Tab in a page's address field");
    tap(&mut shell, key::ESCAPE, 0);
    assert!(!shell.address().focused());
    assert_eq!(shell.tab_generation(tab), generation);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fråga 5: every text in the rows, in the welcome, and in what lies over
/// the page (the question, the find bar, the status line, the line in
/// full screen) is at least 4.5:1 against what is drawn under it: tabs,
/// address, selection, every marker, the account button, the hero, the
/// field, the tiles and the keys. The arrows that cannot be pressed are
/// left out (WCAG 1.4.3 exempts inactive controls); here both can.
#[test]
fn review_0118_the_rows_and_the_welcome_read_at_aa() {
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    let tabs: Vec<TabInfo> = ["Arena", "Hopp 3D", ""]
        .iter()
        .enumerate()
        .map(|(i, t)| TabInfo {
            id: i as u32 + 1,
            title: t.to_string(),
            loading: i == 2,
        })
        .collect();
    let badges = [("net", true), ("storage", false), ("identity", false)];
    let mut shown = AddressField::new();
    shown.set_committed("vy://www.vyber.se/arena");
    let mut selected = shown.clone();
    selected.focus_all();
    let mut typing = AddressField::new();
    typing.focus_all();
    typing.insert("vy://www.vyber.se/");
    let mut lists = Vec::new();
    for (address, page) in [
        (&shown, PageView::Page),
        (&selected, PageView::Page),
        (&shown, PageView::Loading { here: false }),
        (&AddressField::new(), PageView::Empty(Some(1))),
        (&typing, PageView::Empty(None)),
    ] {
        let v = view(address, &tabs, &badges, page);
        lists.push(("rows", draw(&v, &mut text, &styles).0));
        let v = View {
            locked: true,
            close_again: true,
            width: 800.0,
            ..view(address, &tabs, &badges, page)
        };
        lists.push(("rows, narrow", draw(&v, &mut text, &styles).0));
    }
    let ask = Ask::Capability("conformance.example", "net");
    lists.push(("question", draw_dialog(&mut text, &styles, &ask, 800.0).0));
    let mut find = AddressField::new();
    lists.push(("find", draw_find(&mut text, &styles, &find, "", 360.0).0));
    find.focus_all();
    find.insert("bana");
    lists.push((
        "find",
        draw_find(&mut text, &styles, &find, "2 av 7", 360.0).0,
    ));
    let status = draw_status(&mut text, &styles, "vy://www.vyber.se/arena", 600.0);
    lists.push(("status", status.0));
    let line = vy_shell::chrome::bare_line("www.vyber.se", Some(false), true);
    lists.push(("full screen", draw_bare(&mut text, &styles, &line).0));
    let mut low = Vec::new();
    let mut seen = 0;
    for (what, list) in &lists {
        for (said, r) in contrasts(list, &text) {
            seen += 1;
            if r < AA {
                low.push(format!("{what}: {said:?} {r:.2}"));
            }
        }
    }
    assert!(seen > 60, "the texts are read: {seen}");
    assert_eq!(low, Vec::<String>::new());
}

/// Fynd 2: the tile Racet says "i Arenas meny" and opens Arena, but
/// Arena then had no Racet: it was on the branch `racet`. A tile names
/// what its address opens; Racet is in Arena's menu since PR #72.
#[test]
fn review_0118_every_tile_names_what_it_opens() {
    let menu = std::fs::read_to_string(root().join("modules/arena/src/menu.rs")).unwrap();
    for s in SHORTCUTS {
        if s.line.contains("Arenas meny") {
            assert!(
                menu.contains(&format!("\"{}\"", s.name)),
                "{} is not a game in Arena's menu here",
                s.name
            );
        }
    }
}

/// Fynd 3: in a low window the tiles lay under the bottom of the page
/// area, where no pointer reached them, but Tab ringed them and Enter
/// opened them unseen: in a quarter of a 1366 × 768 screen (683 × 384)
/// and at 480 × 360. Every tile lies whole in the page area, as
/// `spec_9_6_1_an_empty_tab_welcomes` asks for its three sizes; a low
/// window leaves out the line under the name and the keys.
#[test]
fn review_0118_every_shortcut_is_in_sight_in_a_low_window() {
    for (w, h) in [(683.0, 384.0), (480.0, 360.0)] {
        let shell = empty_tab(w, h);
        let layout = shell.layout().clone();
        let page = layout.page;
        let hidden: Vec<&str> = layout
            .shortcuts
            .iter()
            .zip(SHORTCUTS)
            .filter(|(r, _)| r.bottom() > page.bottom())
            .map(|(_, s)| s.name)
            .collect();
        shell.shutdown();
        assert!(hidden.is_empty(), "{w} × {h}: {hidden:?}");
    }
}

/// Fynd 4: the account panel lies over the rows and is light. What it
/// says in red (what the last login said, what is wrong with the
/// account) is 4.25:1 against the panel, under WCAG AA for text of 12
/// points; the rest of the panel reads.
#[test]
fn review_0118_the_account_panel_reads_at_aa() {
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    let (service, name) = (AddressField::new(), AddressField::new());
    let views = [
        PanelView::Who {
            name: "Bosse",
            service: "www.vyber.se",
            account: "1234 5678",
            note: "Tjänsten ger inget intyg. Logga in igen.",
        },
        PanelView::Form {
            service: &service,
            name: &name,
            password_chars: 4,
            password_focused: false,
            asked_by: Some("www.vyber.se"),
            note: "Fel namn eller lösenord.",
            busy: false,
        },
    ];
    let mut low = Vec::new();
    for v in &views {
        let (list, _, _) = draw_panel(&mut text, &styles, v, 800.0);
        for (said, r) in contrasts(&list, &text) {
            if r < AA {
                low.push(format!("{said:?} {r:.2}"));
            }
        }
    }
    assert_eq!(low, Vec::<String>::new());
}
