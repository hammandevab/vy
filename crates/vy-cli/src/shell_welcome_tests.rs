//! The welcome of an empty tab in VyberWeb's window
//! (docs/notes/vyberweb-utseende.md): the name, what it is, a field that
//! gives the address field the keys, and shortcuts to pages on
//! www.vyber.se that are plain `vy://` addresses, opened as if typed. The
//! tests stand here and not in `vy-shell`, which is near its size
//! (SPEC-12.3.1). With `VY_SHOT_DIR` set they also write what the window
//! shows there, as PNG.

use vy_abi::{button, key, modifier, role};
use vy_render::TextEngine;
use vy_shell::address::AddressField;
use vy_shell::chrome::{draw, PageView, Rect, Styles, TabInfo, View, MIN_WINDOW_W, SHORTCUTS};
use vy_shell::headless::headless_shell;
use vy_shell::shell::{hid, Cursor, Shell};

/// The window's frame into `VY_SHOT_DIR/<name>`, when it is set.
fn shot(shell: &mut Shell, name: &str) {
    if let Some(dir) = std::env::var_os("VY_SHOT_DIR") {
        let png = shell.frame().encode_png().unwrap();
        std::fs::write(std::path::Path::new(&dir).join(name), png).unwrap();
    }
}

/// A shell `w` × `h` with one empty tab.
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

/// The texts of the chrome's own list for an empty tab `w` × `h`.
fn welcome_texts(w: f32, h: f32, address: &AddressField, focus: Option<usize>) -> Vec<String> {
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    let tabs = [TabInfo {
        id: 1,
        title: String::new(),
        loading: false,
    }];
    let view = View {
        listening: None,
        volume: 100,
        width: w,
        height: h,
        tabs: &tabs,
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
        page: PageView::Empty(focus),
        zoom: 1.0,
        find: false,
        devtools: false,
        account: None,
        panel: None,
        fullscreen: false,
        bare: None,
    };
    let (list, _) = draw(&view, &mut text, &styles);
    assert_eq!(list, draw(&view, &mut text, &styles).0, "deterministic");
    vy_dl::decode(&list)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
            _ => None,
        })
        .collect()
}

/// The address the active tab shows and its state.
fn opened(shell: &Shell) -> (String, String) {
    let id = shell.active_tab().unwrap();
    (
        shell.address().committed().to_string(),
        shell.tab_status(id),
    )
}

/// SPEC-9.6.1: an empty tab is the client's own view. It names VyberWeb
/// and says what it is, and has the field and the four shortcuts, each
/// whole in the page area, below the field and apart from the others, in
/// windows from the narrowest and lowest up.
#[test]
fn spec_9_6_1_an_empty_tab_welcomes() {
    let sizes = [
        (1024.0, 720.0),
        (MIN_WINDOW_W, 600.0),
        (MIN_WINDOW_W, 360.0),
        (1920.0, 1080.0),
    ];
    for (w, h) in sizes {
        let mut shell = empty_tab(w, h);
        let layout = shell.layout().clone();
        let page = layout.page;
        let field = layout.welcome_field.expect("the field");
        assert!(field.x >= page.x && field.right() <= page.right(), "{w}");
        assert_eq!(layout.shortcuts.len(), SHORTCUTS.len(), "{w}");
        for (i, r) in layout.shortcuts.iter().enumerate() {
            assert!(r.x >= page.x && r.right() <= page.right(), "{w}: {i}");
            assert!(
                r.y > field.bottom() && r.bottom() <= page.bottom(),
                "{w}: {i}"
            );
            for o in &layout.shortcuts[i + 1..] {
                let apart =
                    r.right() <= o.x || o.right() <= r.x || r.bottom() <= o.y || o.bottom() <= r.y;
                assert!(apart, "{w}: {r:?} and {o:?}");
            }
        }
        shot(&mut shell, &format!("welcome-{w}x{h}.png"));
        shell.shutdown();
    }
    let said = welcome_texts(1024.0, 720.0, &AddressField::new(), None);
    // The name is set letter by letter, tight: one word in its order.
    assert!(said.concat().contains("VyberWeb"), "{said:?}");
    for words in [
        "Webben utan HTML, CSS och JavaScript.",
        "Skriv en vy://-adress",
        "Ctrl+L",
    ] {
        assert!(said.iter().any(|t| t == words), "{words}: {said:?}");
    }
    for s in SHORTCUTS {
        assert!(s.address.starts_with("vy://www.vyber.se/"), "{s:?}");
        assert!(said.iter().any(|t| t == s.name) && said.iter().any(|t| t == s.line));
    }
    // Racet is a game in Arena: its tile says so, and opens Arena.
    assert_eq!(SHORTCUTS[1].name, "Racet");
    assert_eq!(SHORTCUTS[1].address, SHORTCUTS[0].address);
}

/// A shortcut is the address it names and nothing more: the pointer on
/// it shows the address and the hand, as on a link, and a click opens it
/// in the tab as if it had been typed. A click on the field in the middle
/// gives the address field the keys, and what is typed shows there too.
#[test]
fn a_shortcut_opens_its_plain_address() {
    let mut shell = empty_tab(1024.0, 720.0);
    let layout = shell.layout().clone();
    click_at(&mut shell, layout.welcome_field.unwrap());
    assert!(shell.address().focused(), "the field gives the keys");
    shell.text_input("vy://www.vyber.se/");
    shot(&mut shell, "welcome-typing-1024x720.png");
    let mut typing = AddressField::new();
    typing.focus_all();
    typing.insert("vy://www.vyber.se/");
    let said = welcome_texts(1024.0, 720.0, &typing, Some(2));
    assert!(said.iter().any(|t| t == "vy://www.vyber.se/"), "{said:?}");
    tap(&mut shell, key::ESCAPE, 0);
    assert!(!shell.address().focused());

    let r = layout.shortcuts[1];
    shell.pointer_move(r.x + 4.0, r.y + 4.0);
    assert_eq!(shell.cursor(), Cursor::Hand);
    shell.pointer_move(r.x - 8.0, r.y - 8.0);
    assert_eq!(shell.cursor(), Cursor::Arrow);
    click_at(&mut shell, r);
    assert_eq!(
        opened(&shell),
        (SHORTCUTS[1].address.to_string(), "loading".to_string())
    );
    shell.frame();
    assert!(shell.layout().shortcuts.is_empty(), "the welcome is gone");
    assert!(shell.layout().welcome_field.is_none());
    shell.shutdown();
}

/// Tab and Shift+Tab go round the shortcuts, from the address field of a
/// new tab too, and Enter opens the one with the keyboard; a screen reader
/// sees them as links with their addresses and can move to them and press
/// them (SPEC-10.2.1). Nothing else is a node of an empty tab.
#[test]
fn the_shortcuts_answer_tab_enter_and_a_screen_reader() {
    let mut shell = empty_tab(1024.0, 720.0);
    tap(&mut shell, hid::T, modifier::CTRL);
    assert!(
        shell.address().focused(),
        "a new tab's address field has the keys"
    );
    let focus = |shell: &Shell| shell.a11y_snapshot().focus;
    tap(&mut shell, key::TAB, 0);
    assert!(!shell.address().focused());
    assert_eq!(focus(&shell), Some(1));
    tap(&mut shell, key::TAB, 0);
    assert_eq!(focus(&shell), Some(2));
    tap(&mut shell, key::TAB, modifier::SHIFT);
    tap(&mut shell, key::TAB, modifier::SHIFT);
    assert_eq!(focus(&shell), Some(4), "round");
    shot(&mut shell, "welcome-keys-1024x720.png");
    tap(&mut shell, key::ESCAPE, 0);
    assert_eq!(focus(&shell), None);

    let sem = shell.a11y_snapshot().sem;
    assert_eq!(sem.len(), SHORTCUTS.len());
    for (i, (n, s)) in sem.iter().zip(SHORTCUTS).enumerate() {
        assert_eq!((n.id, n.role), (i as i32 + 1, role::LINK));
        assert!(
            n.text.contains(s.name) && n.text.contains(s.address),
            "{n:?}"
        );
    }
    assert!(!shell.focus_node(5) && !shell.activate_node(0));
    assert!(shell.focus_node(3));
    assert_eq!(focus(&shell), Some(3));
    tap(&mut shell, key::ENTER, 0);
    assert_eq!(
        opened(&shell),
        (SHORTCUTS[2].address.to_string(), "loading".to_string())
    );
    assert!(shell.a11y_snapshot().sem.is_empty());

    shell.open_tab(None);
    shell.frame();
    assert!(shell.activate_node(4));
    assert_eq!(opened(&shell).0, SHORTCUTS[3].address);
    shell.shutdown();
}
