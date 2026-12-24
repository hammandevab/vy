//! The shell's tests of the mouse lock, the keys under it and sound
//! (SPEC appendix E and F, granskning 0051 and 0056), moved here from `vy-shell`'s
//! `lib.rs` as they were, so that `vy-shell` with `SPEC.md` and `CLAUDE.md`
//! stays under SPEC-12.3.1's 400 000 tokens when appendix J came in. They
//! need nothing of the shell that it does not show anybody, as the
//! identity tests here (identity_tests.rs).

use std::path::{Path, PathBuf};
use std::time::Duration;
use vy_abi::{button, key};
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::{LoadedPage, Source};
use vy_shell::process::Inbound;
use vy_shell::shell::Incoming;

const TIMEOUT: Duration = Duration::from_secs(60);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn module_path(name: &str) -> PathBuf {
    let p = root().join(format!("target/wasm/{name}.wasm"));
    assert!(p.is_file(), "{}: run tools/build_modules.sh", p.display());
    p
}

/// A page from a module and its draft, signed with a test key and
/// verified, so it is trusted and the default policy applies
/// (SPEC-8.2.3); `extra` adds capabilities to the draft's request. The
/// page is at `vy://<name>.example/`.
fn trusted_page(name: &str, extra: &[&str]) -> LoadedPage {
    let authority = format!("{name}.example");
    let wasm = std::fs::read(module_path(name)).unwrap();
    let draft_path = root().join(format!("conformance/manifests/{name}.json"));
    let draft =
        vy_manifest::Draft::from_json(&std::fs::read_to_string(&draft_path).unwrap()).unwrap();
    let inputs = draft.load_resources(draft_path.parent().unwrap()).unwrap();
    let mut manifest = draft.finish(&wasm, &inputs);
    for cap in extra {
        match *cap {
            "clipboard" => manifest.capabilities.clipboard = Some(vy_manifest::Empty {}),
            other => panic!("{other}"),
        }
    }
    let own = [format!("https://{authority}")];
    let key = vy_manifest::SigningKey::from_seed(&[3; 32]);
    manifest.sign(&key);
    let trust = manifest.verify(&key.public()).expect("signed by the key");
    let verdicts = manifest
        .capabilities
        .default_grants(Some(&trust), |n| n.origins.iter().all(|o| own.contains(o)));
    let resources = inputs
        .into_iter()
        .zip(&manifest.resources)
        .map(|(i, r)| (i.bytes, vy_render::Resource::declared(&r.mime, r.w, r.h)))
        .collect();
    LoadedPage {
        display: format!("vy://{authority}/"),
        origin: Some(format!("vy://{authority}")),
        sha256: manifest.module.hash.0,
        manifest: Some(manifest),
        wasm,
        resources,
        trusted: true,
        restriction: None,
        unconfirmed: None,
        verdicts,
        is_localhost: false,
        net_class: vy_proto::NetClass::Public,
    }
}

fn texts(dl: &[u8]) -> Vec<String> {
    vy_dl::decode(dl)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
            _ => None,
        })
        .collect()
}

/// A page that asks for the mouse lock on a click and logs what it
/// hears of it: "lock a b" for `POINTER_LOCK` and "delta x" with the
/// tens digit of dx for `POINTER_DELTA`.
fn locking_page(dir: &Path) -> Source {
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "lock 0 ?")
            (data (i32.const 32) "delta ?")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (drop (call $lock (i32.const 1)))))
                (if (i32.eq (local.get 0) (i32.const 11)) (then
                    (i32.store8 (i32.const 21) (i32.add (i32.const 48) (local.get 1)))
                    (i32.store8 (i32.const 23) (i32.add (i32.const 48) (local.get 2)))
                    (drop (call $log (i32.const 1) (i32.const 16) (i32.const 8)))))
                (if (i32.eq (local.get 0) (i32.const 12)) (then
                    (i32.store8 (i32.const 38) (i32.add (i32.const 48)
                        (i32.div_s (local.get 1) (i32.const 1000))))
                    (drop (call $log (i32.const 1) (i32.const 32) (i32.const 7)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("locker.wasm");
    std::fs::write(&path, &wasm).unwrap();
    Source::File { path, draft: None }
}

/// A page that asks for the mouse lock on a click and logs the keys
/// it is sent: "down cc m" and "up cc m" with the key's code in two
/// decimal digits (codes under 100) and its modifiers in one, and
/// "text" for a `TEXT_INPUT`.
fn key_logging_page(dir: &Path) -> Source {
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "down ?? ?")
            (data (i32.const 32) "up ?? ?")
            (data (i32.const 48) "text")
            (func $digits (param $at i32) (param $code i32) (param $mods i32)
                (i32.store8 (local.get $at)
                    (i32.add (i32.const 48) (i32.div_u (local.get $code) (i32.const 10))))
                (i32.store8 (i32.add (local.get $at) (i32.const 1))
                    (i32.add (i32.const 48) (i32.rem_u (local.get $code) (i32.const 10))))
                (i32.store8 (i32.add (local.get $at) (i32.const 3))
                    (i32.add (i32.const 48) (local.get $mods))))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (drop (call $lock (i32.const 1)))))
                (if (i32.and (i32.eq (local.get 0) (i32.const 5))
                             (i32.lt_u (local.get 1) (i32.const 100))) (then
                    (call $digits (i32.const 21) (local.get 1) (local.get 2))
                    (drop (call $log (i32.const 1) (i32.const 16) (i32.const 9)))))
                (if (i32.and (i32.eq (local.get 0) (i32.const 6))
                             (i32.lt_u (local.get 1) (i32.const 100))) (then
                    (call $digits (i32.const 35) (local.get 1) (local.get 2))
                    (drop (call $log (i32.const 1) (i32.const 32) (i32.const 7)))))
                (if (i32.eq (local.get 0) (i32.const 7)) (then
                    (drop (call $log (i32.const 1) (i32.const 48) (i32.const 4)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("keys.wasm");
    std::fs::write(&path, &wasm).unwrap();
    Source::File { path, draft: None }
}

/// SPEC-F.3.1: while the mouse is locked a key pressed with Ctrl is
/// the page's. It reaches the page as `KEY_DOWN` and `KEY_UP` with
/// the Ctrl bit, and the client makes no command of its own of it:
/// no tab is closed, opened or switched to, the address and find
/// fields are not opened, the zoom stays, and nothing is pasted. The
/// key that silences the tab is the client's all the same
/// (SPEC-F.2.8), and Escape lets go of the lock (SPEC-E.2.4), after
/// which the client's commands are as before.
#[test]
fn spec_f_3_1_a_key_with_ctrl_is_the_pages_under_the_lock() {
    use vy_abi::modifier::{CTRL, SHIFT};
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-lock-keys-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let first = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let tab = shell.open_tab(Some(key_logging_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let pump = |shell: &mut vy_shell::shell::Shell| {
        for _ in 0..3 {
            settle(shell, 1, TIMEOUT).unwrap();
            shell.drain();
        }
    };
    let heard = |shell: &mut vy_shell::shell::Shell| -> Vec<String> {
        for _ in 0..3 {
            settle(shell, 1, TIMEOUT).unwrap();
            shell.drain();
        }
        shell
            .tab_logs(tab)
            .iter()
            .filter(|l| l.contains("down ") || l.contains("up ") || l.contains("text"))
            .map(|l| l.rsplit("] ").next().unwrap_or(l).trim().to_string())
            .collect()
    };
    shell.set_clipboard_text("pasted");
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.y + 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    pump(&mut shell);
    assert!(shell.pointer_locked());
    shell.lock_held();
    pump(&mut shell);
    let zoom = shell.zoom();

    // Duck and walk forward: Ctrl goes down, then W with it. Each
    // key the client has a command on with Ctrl follows.
    let ctrl = hid::CTRL_LEFT;
    assert!(ctrl >= 100, "the Ctrl key itself is not logged by the page");
    shell.key(ctrl, true, CTRL, false);
    let keys = [
        hid::W,
        hid::T,
        hid::L,
        hid::F,
        hid::V,
        hid::A,
        hid::EQUAL,
        hid::MINUS,
        hid::DIGIT0,
        vy_abi::key::TAB,
    ];
    for code in keys {
        assert!(
            !shell.key(code, true, CTRL, false),
            "key {code} is the page's"
        );
        assert!(!shell.key(code, false, CTRL, false));
    }
    assert!(!shell.key(vy_abi::key::TAB, true, CTRL | SHIFT, false));
    assert!(!shell.key(vy_abi::key::TAB, false, CTRL | SHIFT, false));
    let got = heard(&mut shell);
    let mut want = Vec::new();
    for code in keys {
        want.push(format!("down {code:02} {CTRL}"));
        want.push(format!("up {code:02} {CTRL}"));
    }
    want.push(format!("down {:02} {}", vy_abi::key::TAB, CTRL | SHIFT));
    want.push(format!("up {:02} {}", vy_abi::key::TAB, CTRL | SHIFT));
    assert_eq!(
        got, want,
        "every key reached the page, and no text was pasted"
    );
    assert_eq!(shell.tab_ids(), [first, tab], "no tab closed or opened");
    assert_eq!(shell.active_tab(), Some(tab), "no other tab shown");
    assert!(shell.pointer_locked());
    assert!(!shell.address().focused() && !shell.find_open());
    assert_eq!(shell.zoom(), zoom);

    // The key that silences the tab is the client's, also with the
    // other fingers down, and once for a press.
    assert!(!shell.sound_silenced());
    assert!(shell.key(hid::M, true, CTRL, false));
    assert!(
        shell.key(hid::M, true, CTRL, true),
        "a repeat is the client's too"
    );
    // Its release goes where every release goes: a key the page
    // saw go down without Ctrl is one it sees come up.
    assert!(!shell.key(hid::M, false, CTRL, false));
    assert!(shell.sound_silenced());
    want.push(format!("up {:02} {CTRL}", hid::M));
    assert_eq!(heard(&mut shell), want, "the press was not the page's");
    assert!(shell.pointer_locked());
    // With Shift down, as for a player who runs, it silences all the
    // same: under the lock there is no other way (review 0194:7).
    let listening = shell.listening();
    for silenced in [false, true] {
        assert!(shell.key(hid::M, true, CTRL | SHIFT, false));
        shell.key(hid::M, false, CTRL, false);
        want.push(format!("up {:02} {CTRL}", hid::M));
        assert_eq!(shell.sound_silenced(), silenced);
    }
    assert_eq!(shell.listening(), listening);

    // Escape lets go. The Ctrl that was held through it comes up,
    // and then Ctrl+W is the client's again: on a page that has held
    // the lock, the first press asks for a second, which closes the
    // tab (SPEC-11.3.7).
    assert!(shell.key(vy_abi::key::ESCAPE, true, CTRL, false));
    shell.key(vy_abi::key::ESCAPE, false, CTRL, false);
    pump(&mut shell);
    assert!(!shell.pointer_locked());
    shell.key(ctrl, false, 0, false);
    shell.key(ctrl, true, CTRL, false);
    assert!(shell.key(hid::W, true, CTRL, false), "the client's again");
    shell.key(hid::W, false, CTRL, false);
    assert_eq!(shell.tab_ids(), [first, tab], "once is not enough");
    assert!(shell.key(hid::W, true, CTRL, false));
    assert_eq!(shell.tab_ids(), [first]);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-E.2.4, SPEC-E.2.5, SPEC-E.2.7, SPEC-E.2.3, SPEC-E.2.2: the
/// main process gives the lock only after its own checks: a press it
/// delivered to the page within the second and since the last
/// release, the tab shown, the window focused and no question
/// waiting. A request the tab forges without one is answered `b = 3`.
/// The page is told once the window holds the pointer, and once.
/// Under the lock the chrome says so, the mouse's movement reaches the
/// page as one `POINTER_DELTA` a frame, and Escape, a lost focus,
/// another tab and a question let go, with Escape and its release
/// kept from the page; a key held across the release is no new press.
/// Leaving the page lets go without an event, and its press is not the
/// next page's.
#[test]
fn spec_e_2_7_the_main_process_decides_the_lock() {
    let dir = std::env::temp_dir().join(format!("vy-lock-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(locking_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    let logged = |shell: &vy_shell::shell::Shell, what: &str| {
        shell
            .tab_logs(tab)
            .iter()
            .filter(|l| l.contains(what))
            .count()
    };
    // A request goes to the main process and its answer back to the
    // page, whose log comes back after: a few rounds.
    let pump = |shell: &mut vy_shell::shell::Shell| {
        for _ in 0..3 {
            settle(shell, 1, TIMEOUT).unwrap();
            shell.drain();
        }
    };
    let page = shell.layout().page;
    let click = |shell: &mut vy_shell::shell::Shell| {
        shell.pointer_move(page.x + 40.0, page.y + 40.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        pump(shell);
    };
    let forge = |shell: &mut vy_shell::shell::Shell| {
        let generation = shell.tab_generation(tab);
        shell.handle(Incoming::Tab(
            tab,
            generation,
            Inbound::Message(ToShell::PointerLock(true)),
        ));
        pump(shell);
    };

    // The window holds the pointer, and says so.
    let held = |shell: &mut vy_shell::shell::Shell| {
        shell.lock_held();
        pump(shell);
    };

    // Nothing given before a click, whatever the tab says; the answer
    // is dropped by the tab's runtime, for its page asked nothing.
    forge(&mut shell);
    assert!(!shell.pointer_locked());
    assert_eq!(logged(&shell, "lock"), 0);

    click(&mut shell);
    assert!(shell.pointer_locked());
    assert_eq!(
        logged(&shell, "lock"),
        0,
        "not told before the window holds it"
    );
    held(&mut shell);
    held(&mut shell);
    assert_eq!(logged(&shell, "lock 1 0"), 1, "told once");
    shell.frame();
    assert!(shell.layout().locked.is_some(), "the chrome says so");

    // Movement: summed, one event before the next frame.
    shell.pointer_delta(20.0, 1.0);
    shell.pointer_delta(15.0, -1.0);
    pump(&mut shell);
    assert_eq!(logged(&shell, "delta 3"), 1, "35 pixels: one event");
    assert_eq!(logged(&shell, "delta"), 1);

    // Escape lets go; it and its release are the shell's.
    assert!(shell.key(key::ESCAPE, true, 0, false));
    assert!(shell.key(key::ESCAPE, false, 0, false));
    pump(&mut shell);
    assert!(!shell.pointer_locked());
    assert_eq!(logged(&shell, "lock 0 1"), 1);
    shell.frame();
    assert!(shell.layout().locked.is_none());
    // The click before the Escape is spent.
    forge(&mut shell);
    assert!(!shell.pointer_locked());
    assert_eq!(logged(&shell, "lock 0 3"), 0);
    // Movement without a lock is nobody's.
    shell.pointer_delta(50.0, 0.0);
    pump(&mut shell);
    assert_eq!(logged(&shell, "delta"), 1);

    // A key held across Escape is no new press when it comes up.
    click(&mut shell);
    held(&mut shell);
    assert!(shell.pointer_locked());
    shell.key(vy_shell::shell::hid::W, true, 0, false);
    shell.key(key::ESCAPE, true, 0, false);
    shell.key(key::ESCAPE, false, 0, false);
    shell.key(vy_shell::shell::hid::W, false, 0, false);
    pump(&mut shell);
    assert_eq!(logged(&shell, "lock 0 1"), 2);
    forge(&mut shell);
    assert!(!shell.pointer_locked(), "W's release is no press");

    // A lost focus lets go, and an unfocused window gives none; the
    // keys the window lets up as it loses focus are no presses.
    click(&mut shell);
    held(&mut shell);
    assert!(shell.pointer_locked());
    shell.key(vy_shell::shell::hid::W, true, 0, false);
    shell.set_focused(false);
    shell.key(vy_shell::shell::hid::W, false, 0, false);
    pump(&mut shell);
    assert!(!shell.pointer_locked());
    assert_eq!(logged(&shell, "lock 0 2"), 1);
    click(&mut shell);
    assert!(!shell.pointer_locked());
    assert_eq!(logged(&shell, "lock 0 3"), 1, "asked, and not given");
    shell.set_focused(true);
    // "Not now" spends nothing: asked again with focus, the same
    // click counts.
    forge(&mut shell);
    assert!(shell.pointer_locked(), "b = 3 needs no new press");
    shell.key(key::ESCAPE, true, 0, false);
    shell.key(key::ESCAPE, false, 0, false);
    assert!(!shell.pointer_locked());

    // A click a second old is no gesture any more.
    click(&mut shell);
    held(&mut shell);
    assert!(shell.pointer_locked());
    shell.key(key::ESCAPE, true, 0, false);
    shell.key(key::ESCAPE, false, 0, false);
    shell.pointer_move(page.x + 40.0, page.y + 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.advance_clock(vy_shell::shell::GESTURE_WINDOW_MS + 1);
    pump(&mut shell);
    assert!(!shell.pointer_locked(), "the tab's runtime refused it");
    forge(&mut shell);
    assert!(!shell.pointer_locked(), "and so does the main process");
    shell.pointer_button(button::PRIMARY, false);
    settle(&mut shell, 1, TIMEOUT).unwrap();

    // Another tab: the lock goes with the one that had it.
    click(&mut shell);
    held(&mut shell);
    assert!(shell.pointer_locked());
    let other = shell.open_tab(None);
    assert_ne!(shell.active_tab(), Some(tab));
    assert!(!shell.pointer_locked());
    shell.close_tab(other);

    // Leaving the page lets go, and the press was that page's: the
    // next one, loaded within the second, cannot use it.
    click(&mut shell);
    held(&mut shell);
    assert!(shell.pointer_locked());
    shell.navigate_tab(tab, locking_page(&dir), true);
    assert!(!shell.pointer_locked());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    forge(&mut shell);
    assert!(!shell.pointer_locked(), "the old page's press");

    // While the shell asks the user something, no lock: a page that
    // waits for an answer on `clipboard` is not given one after a
    // click in it.
    let asking = shell.open_tab_loaded(trusted_page("chat", &["clipboard"]));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(shell.question().is_some());
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.bottom() - 40.0);
    shell.pointer_button(button::PRIMARY, true);
    let generation = shell.tab_generation(asking);
    shell.handle(Incoming::Tab(
        asking,
        generation,
        Inbound::Message(ToShell::PointerLock(true)),
    ));
    assert!(!shell.pointer_locked());
    shell.answer_ask(false);
    shell.handle(Incoming::Tab(
        asking,
        generation,
        Inbound::Message(ToShell::PointerLock(true)),
    ));
    assert!(shell.pointer_locked(), "answered: the click counts");
    // A question lets go before it is shown.
    shell.lock_held();
    shell.ask_clear_storage();
    assert!(shell.question().is_some());
    assert!(!shell.pointer_locked());
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.2.6, SPEC-F.2.8, SPEC-F.2.9: sound in the main process. What a
/// tab process asks is tried again and taken only from the tab that
/// is shown in a window with the focus; what plays falls silent, and
/// stays so, when the focus is lost, another tab is shown, or the
/// page is left. While something of the shown page sounds the chrome
/// says so in the address field, and Ctrl+M or a click on the marker
/// silences the tab and lets it sound again, without its page being
/// told. Headless there is no sound device and all of it is the same.
#[test]
fn spec_f_2_6_only_the_shown_tab_in_a_focused_window_is_heard() {
    use vy_abi::modifier::CTRL;
    use vy_runtime::Sound;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-sound-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    let ask = |shell: &mut vy_shell::shell::Shell, tab, sound: Sound| {
        let generation = shell.tab_generation(tab);
        shell.handle(Incoming::Tab(
            tab,
            generation,
            Inbound::Message(as_sent(sound)),
        ));
    };
    // Two seconds of sound, and a play of it.
    let long = |id| Sound::Sample {
        id,
        rate: 8_000,
        bytes: vec![0; 32_000],
    };
    let play = |id| Sound::Play {
        id,
        left: 1000,
        right: 1000,
        pitch: 1000,
    };
    ask(&mut shell, tab, long(1));
    assert!(!shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), None);
    // Nobody has pressed in the page: whatever its process says, it
    // is not heard (SPEC-F.2.9). After a press it is.
    ask(&mut shell, tab, play(1));
    assert!(!shell.tab_sounds(tab), "before a press in the page");
    assert_eq!(shell.sound_marker(), None);
    press_in_the_page(&mut shell);
    ask(&mut shell, tab, play(1));
    assert!(shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), Some(false));
    shell.frame();
    let marker = shell.layout().sound.expect("the chrome says so");
    assert!(shell
        .layout()
        .address
        .contains(marker.x + 1.0, marker.y + 1.0));

    // Ctrl+M is the client's: the tab is silenced, its plays go on
    // unheard, and the same key lets it sound again. So does a click
    // on the marker.
    assert!(shell.key(hid::M, true, CTRL, false));
    assert!(shell.sound_silenced());
    assert_eq!(shell.sound_marker(), Some(true));
    assert!(shell.tab_sounds(tab), "silenced, not stopped");
    ask(&mut shell, tab, play(1));
    assert_eq!(shell.sound_marker(), Some(true));
    shell.frame();
    let marker = shell.layout().sound.expect("the marker of a silenced tab");
    shell.pointer_move(marker.x + 2.0, marker.y + 2.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    assert!(!shell.sound_silenced());
    assert_eq!(shell.sound_marker(), Some(false));

    // What the tab process sends is tried again (SPEC-F.2.9): an id
    // twice, bytes that are no sound, a play of nothing, strengths
    // and a pitch out of range. None is taken, and a line says so.
    let before = shell.tab_logs(tab).len();
    ask(&mut shell, tab, long(1));
    ask(
        &mut shell,
        tab,
        Sound::Sample {
            id: 2,
            rate: 8_000,
            bytes: vec![0; 3],
        },
    );
    ask(
        &mut shell,
        tab,
        Sound::Sample {
            id: 2,
            rate: 96_000,
            bytes: vec![0; 4],
        },
    );
    let refused = shell.tab_logs(tab)[before..]
        .iter()
        .filter(|l| l.contains("a sound was not taken"))
        .count();
    assert_eq!(refused, 3);

    // The window loses the focus: silence, and the marker goes. With
    // the focus back nothing goes on, and a play asked for while it
    // was away played nothing.
    shell.set_focused(false);
    assert!(!shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), None);
    ask(&mut shell, tab, play(1));
    assert!(!shell.tab_sounds(tab), "not heard: nothing plays");
    shell.set_focused(true);
    assert!(!shell.tab_sounds(tab), "what fell silent does not go on");
    ask(&mut shell, tab, play(1));
    assert!(shell.tab_sounds(tab));

    // Another tab is shown: the first falls silent and plays nothing
    // from the background; the new one has sounds and ids of its own,
    // and needs a press of its own.
    let other = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(!shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), None);
    ask(&mut shell, tab, play(1));
    assert!(!shell.tab_sounds(tab), "a tab in the background");
    ask(&mut shell, other, long(1));
    ask(&mut shell, other, play(1));
    assert!(!shell.tab_sounds(other), "the press was the other tab's");
    press_in_the_page(&mut shell);
    ask(&mut shell, other, play(2));
    assert!(!shell.tab_sounds(other), "it has no sound 2");
    ask(&mut shell, other, play(1));
    assert!(shell.tab_sounds(other));
    assert_eq!(shell.sound_marker(), Some(false));
    // Back to the first: the other falls silent in its turn.
    shell.switch_tab(false);
    assert!(!shell.tab_sounds(other) && !shell.tab_sounds(tab));
    ask(&mut shell, tab, play(1));
    assert!(shell.tab_sounds(tab));

    // The page is left: its sounds go with it, and the next page's
    // play of the same id is a play of nothing.
    shell.navigate_tab(tab, quiet_page(&dir), true);
    assert!(!shell.tab_sounds(tab));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    ask(&mut shell, tab, play(1));
    assert!(!shell.tab_sounds(tab));
    ask(&mut shell, tab, long(1));
    ask(&mut shell, tab, play(1));
    assert!(!shell.tab_sounds(tab), "the press was the page's before");
    press_in_the_page(&mut shell);
    ask(&mut shell, tab, play(1));
    assert!(shell.tab_sounds(tab), "a new page, a new sound 1");
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- granskning 0051 (docs/reviews/0051-abi-1.3-ljud.md) --------------

/// A page that does nothing: no imports, an empty frame.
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

/// The message a tab process sends for `sound`: a play goes with those
/// asked for next to it, here alone.
fn as_sent(sound: vy_runtime::Sound) -> ToShell {
    match sound {
        vy_runtime::Sound::Play {
            id,
            left,
            right,
            pitch,
        } => ToShell::Plays(vec![(id, [left, right, pitch])]),
        other => ToShell::Sound(other),
    }
}

/// SPEC-11.3.6, SPEC-F.2.9: a page in a process of its own is heard: what
/// it plays on a press reaches the window's mixer.
#[test]
fn spec_11_3_6_a_page_in_its_own_process_is_heard() {
    let dir = std::env::temp_dir().join(format!("vy-heard-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "snd_sample" (func $sample (param i32 i32 i32) (result i32)))
            (import "vy" "snd_play" (func $play (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (drop (call $sample (i32.const 0) (i32.const 32000) (i32.const 8000)))
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (drop (call $play (i32.const 1) (i32.const 9) (i32.const 9) (i32.const 1000)))
                (drop (call $play (i32.const 1) (i32.const 9) (i32.const 9) (i32.const 1000)))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    let path = dir.join("heard.wasm");
    std::fs::write(&path, &wasm).unwrap();
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(Source::File { path, draft: None }));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(!shell.tab_sounds(tab));
    press_in_the_page(&mut shell);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(shell.tab_sounds(tab));
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-M.3.7, SPEC-M.3.9, SPEC-11.3.15: a sound list is taken by the
/// window only after a press it delivered itself, goes on while its page
/// is not heard, is heard again after, and ends with its page; the user
/// says how they listen, and no page is told.
#[test]
fn spec_m_3_9_a_list_is_tried_again_and_goes_on_unheard() {
    use vy_abi::modifier;
    use vy_runtime::Sound;
    use vy_shell::audio::Listening;
    use vy_shell::shell::hid;
    const CTRL: i32 = modifier::CTRL;
    let dir = std::env::temp_dir().join(format!("vy-list-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let ask = |shell: &mut vy_shell::shell::Shell, sound: Sound| {
        let generation = shell.tab_generation(tab);
        ask_sound(shell, tab, generation, sound);
    };
    let list = |end: u32| {
        let head = vy_abi::scene::Head {
            at: [0.0; 3],
            forward: [0.0, 0.0, 1.0],
            up: [0.0, 1.0, 0.0],
            decay: 0,
            damp: 0,
        };
        let mut bytes = head.bytes().to_vec();
        // One voice of sound 1, in a loop: key, sound, loop, strength.
        let mut voice = [0u8; vy_abi::scene::VOICE_BYTES];
        voice[..4].copy_from_slice(&1u32.to_le_bytes());
        voice[4..8].copy_from_slice(&1u32.to_le_bytes());
        voice[28..32].copy_from_slice(&end.to_le_bytes());
        voice[32..34].copy_from_slice(&1000u16.to_le_bytes());
        voice[34..36].copy_from_slice(&1000u16.to_le_bytes());
        bytes.extend(voice);
        Sound::Scene { bytes }
    };
    let logged = |shell: &vy_shell::shell::Shell, what: &str| {
        shell
            .tab_logs(tab)
            .iter()
            .filter(|l| l.contains(what))
            .count()
    };
    ask(&mut shell, a_sound(1, 2.0));
    ask(&mut shell, list(16_000));
    assert!(!shell.tab_sounds(tab), "before a press in the page");
    assert_eq!(logged(&shell, "a sound list was not taken"), 1);
    press_in_the_page(&mut shell);
    // Bytes that are no list, and a file its package does not have.
    ask(&mut shell, Sound::Scene { bytes: vec![0; 41] });
    assert_eq!(logged(&shell, "a sound list was not taken"), 2);
    ask(&mut shell, Sound::Open { id: 2, resource: 1 });
    assert_eq!(logged(&shell, "no such file in the package"), 1);
    assert!(!shell.tab_sounds(tab));

    ask(&mut shell, list(16_000));
    assert!(shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), Some(false));
    // Without the focus it goes on, unheard and without the marker.
    shell.set_focused(false);
    assert!(shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), None);
    shell.set_focused(true);
    assert!(shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), Some(false));
    // Silenced, and heard again.
    assert!(shell.key(hid::M, true, CTRL, false));
    assert_eq!(shell.sound_marker(), Some(true));
    assert!(shell.key(hid::M, true, CTRL, false));

    // The first place there is has the client say how they listen, once.
    assert!(!shell.says_listening());
    let Sound::Scene { mut bytes } = list(16_000) else {
        unreachable!()
    };
    let voice = bytes.len() - vy_abi::scene::VOICE_BYTES;
    bytes[voice + 41] = vy_abi::scene::PLACED;
    bytes[voice + 56..voice + 60].copy_from_slice(&1f32.to_le_bytes());
    bytes[voice + 60..].copy_from_slice(&9f32.to_le_bytes());
    ask(&mut shell, Sound::Scene { bytes });
    std::thread::sleep(std::time::Duration::from_millis(300));
    shell.poll();
    assert!(shell.says_listening());
    // How the user listens is the client's, with a word in its own row.
    assert_eq!(shell.listening(), Listening::Speakers);
    assert!(shell.key(hid::M, true, CTRL | modifier::SHIFT, false));
    assert_eq!(shell.listening(), Listening::Headphones);
    assert!(!shell.sound_silenced());
    shell.frame();
    assert!(shell.poll_in().is_some(), "the word goes by itself");
    for next in [Listening::Mono, Listening::Speakers] {
        assert!(shell.key(hid::M, true, CTRL | modifier::SHIFT, false));
        assert_eq!(shell.listening(), next);
    }
    // And so is how much of the tab they hear.
    for (key, volume) in [(hid::COMMA, 90), (hid::PERIOD, 100), (hid::PERIOD, 100)] {
        assert!(shell.key(key, true, CTRL | modifier::SHIFT, false));
        assert_eq!(shell.volume(), volume);
    }
    let mark = shell.layout().sound.unwrap();
    shell.pointer_move(mark.x + 2.0, mark.y + 2.0);
    (0..19).for_each(|_| shell.scroll(0.0, 1.0, false));
    assert_eq!(shell.volume(), 91, "a touchpad, a little at a time");
    shell.scroll(0.0, -1.0, true);
    assert_eq!(shell.volume(), 100);

    // The page is left, and its list with it.
    shell.navigate_tab(tab, quiet_page(&dir), true);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(!shell.tab_sounds(tab));
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// What tab `tab`'s process, as it was at `generation`, asks of sound.
fn ask_sound(
    shell: &mut vy_shell::shell::Shell,
    tab: u32,
    generation: u64,
    sound: vy_runtime::Sound,
) {
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Message(as_sent(sound)),
    ));
}

/// `seconds` of sound under `id`, and a play of it at full strength.
fn a_sound(id: u32, seconds: f32) -> vy_runtime::Sound {
    vy_runtime::Sound::Sample {
        id,
        rate: 8_000,
        bytes: vec![0; 2 * (seconds * 8_000.0) as usize],
    }
}

fn a_play(id: u32) -> vy_runtime::Sound {
    vy_runtime::Sound::Play {
        id,
        left: 1000,
        right: 1000,
        pitch: 1000,
    }
}

/// A click in the middle of the shown page, delivered and answered:
/// the press without which a page plays nothing (SPEC-F.2.5).
fn press_in_the_page(shell: &mut vy_shell::shell::Shell) {
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.y + 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    settle(shell, 1, TIMEOUT).unwrap();
    shell.drain();
}

fn sounds_not_taken(shell: &vy_shell::shell::Shell, tab: u32) -> usize {
    shell
        .tab_logs(tab)
        .iter()
        .filter(|l| l.contains("a sound was not taken"))
        .count()
}

/// SPEC-F.2.6, SPEC-F.2.9 (granskning 0051): sound ends with its page,
/// however the page ends, and nothing of the old page reaches the
/// next. F5 silences at once and forgets the page's sounds, and what
/// the old page's process still sends is not taken; a page that is
/// stopped falls silent at once; one whose process is gone is silent
/// when the window next settles; and a closed tab leaves nothing that
/// sounds and takes nothing more.
#[test]
fn review_0051_sound_ends_with_its_page_however_the_page_ends() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-sound-ends-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    let now = |shell: &vy_shell::shell::Shell| shell.tab_generation(tab);

    // F5 while it sounds. (Every page here is pressed in first, so
    // that the plays are ones a page may ask for, SPEC-F.2.5.)
    press_in_the_page(&mut shell);
    let old = now(&shell);
    ask_sound(&mut shell, tab, old, a_sound(1, 2.0));
    ask_sound(&mut shell, tab, old, a_play(1));
    assert!(shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), Some(false));
    assert!(shell.key(hid::F5, true, 0, false));
    assert!(!shell.tab_sounds(tab), "silent at once");
    // What the old page's process sends after it was let go of.
    ask_sound(&mut shell, tab, old, a_sound(2, 2.0));
    ask_sound(&mut shell, tab, old, a_play(2));
    ask_sound(&mut shell, tab, old, a_play(1));
    assert!(!shell.tab_sounds(tab), "the old process is not listened to");
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    assert_ne!(now(&shell), old);
    // The marker follows within its quarter of a second.
    shell.advance_clock(300);
    shell.poll();
    assert_eq!(shell.sound_marker(), None);
    // The new page: the old page's sounds are not its own, and the
    // ids are free again (none is "an id twice").
    press_in_the_page(&mut shell);
    let fresh = now(&shell);
    ask_sound(&mut shell, tab, fresh, a_play(1));
    ask_sound(&mut shell, tab, fresh, a_play(2));
    assert!(!shell.tab_sounds(tab), "sounds of the page before");
    ask_sound(&mut shell, tab, fresh, a_sound(1, 2.0));
    ask_sound(&mut shell, tab, fresh, a_sound(2, 2.0));
    assert_eq!(sounds_not_taken(&shell, tab), 0);
    ask_sound(&mut shell, tab, fresh, a_play(2));
    assert!(shell.tab_sounds(tab));

    // The page stops (SPEC-5.3.3): silent at once, and what its
    // process asks after that plays nothing.
    shell.handle(Incoming::Tab(
        tab,
        fresh,
        Inbound::Message(ToShell::Stopped {
            reason: "stopped by the review".into(),
        }),
    ));
    assert!(!shell.tab_sounds(tab), "a stopped page is silent");
    ask_sound(&mut shell, tab, fresh, a_sound(3, 2.0));
    ask_sound(&mut shell, tab, fresh, a_play(3));
    assert!(!shell.tab_sounds(tab), "and stays so");

    // The process is gone: silent when the window next settles
    // (`pointer_locked` is what it asks then).
    shell.navigate_tab(tab, quiet_page(&dir), false);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    press_in_the_page(&mut shell);
    let third = now(&shell);
    ask_sound(&mut shell, tab, third, a_sound(1, 2.0));
    ask_sound(&mut shell, tab, third, a_play(1));
    assert!(shell.tab_sounds(tab));
    shell.handle(Incoming::Tab(tab, third, Inbound::Gone { error: None }));
    assert!(shell.tab_status(tab).starts_with("gone"));
    shell.pointer_locked();
    assert!(!shell.tab_sounds(tab), "a page without a process");
    ask_sound(&mut shell, tab, third, a_play(1));
    assert!(!shell.tab_sounds(tab));

    // A tab is closed while it sounds: the one shown after it is not
    // the one that sounded, and the closed tab's process is not
    // listened to.
    let second = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_the_page(&mut shell);
    let generation = shell.tab_generation(second);
    ask_sound(&mut shell, second, generation, a_sound(1, 2.0));
    ask_sound(&mut shell, second, generation, a_play(1));
    assert!(shell.tab_sounds(second));
    assert!(shell.key(hid::W, true, CTRL, false));
    assert_eq!(shell.active_tab(), Some(tab));
    assert!(!shell.tab_sounds(second) && !shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), None);
    ask_sound(&mut shell, second, generation, a_play(1));
    ask_sound(&mut shell, second, generation, a_sound(2, 2.0));
    ask_sound(&mut shell, second, generation, a_play(2));
    assert!(!shell.tab_sounds(second), "a closed tab");
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.2.8, SPEC-E.2.4 (granskning 0051): with the mouse locked,
/// as in a game, the marker cannot be clicked: Ctrl+M is the way to
/// silence the tab, and it is the client's under a lock too. The lock
/// stays, and Escape still lets go of it and silences nothing.
#[test]
fn review_0051_ctrl_m_silences_under_a_lock() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-sound-lock-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(locking_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let pump = |shell: &mut vy_shell::shell::Shell| {
        for _ in 0..3 {
            settle(shell, 1, TIMEOUT).unwrap();
            shell.drain();
        }
    };
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.y + 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    pump(&mut shell);
    assert!(shell.pointer_locked());
    shell.lock_held();
    pump(&mut shell);
    let generation = shell.tab_generation(tab);
    ask_sound(&mut shell, tab, generation, a_sound(1, 2.0));
    ask_sound(&mut shell, tab, generation, a_play(1));
    assert_eq!(shell.sound_marker(), Some(false));
    shell.frame();
    assert!(shell.layout().locked.is_some() && shell.layout().sound.is_some());

    assert!(shell.key(hid::M, true, CTRL, false), "the client's key");
    shell.key(hid::M, false, CTRL, false);
    assert!(shell.sound_silenced());
    assert_eq!(shell.sound_marker(), Some(true));
    assert!(shell.pointer_locked(), "the lock is not let go of");
    assert!(shell.tab_sounds(tab), "silenced, not stopped");

    // Escape is the lock's: it silences nothing and lets nothing
    // sound again.
    assert!(shell.key(key::ESCAPE, true, 0, false));
    assert!(shell.key(key::ESCAPE, false, 0, false));
    assert!(!shell.pointer_locked());
    assert!(shell.sound_silenced() && shell.tab_sounds(tab));
    assert!(shell.key(hid::M, true, CTRL, false));
    assert!(!shell.sound_silenced());
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.2.9, SPEC-F.2.5 (granskning 0051, fynd 1): the process that
/// has the window "does not trust what a tab process sends: a play
/// that does not hold SPEC-F.2.4 is not taken", and SPEC-F.2.4 has
/// the press of SPEC-F.2.5 in it. So a play from a tab process whose
/// page the main process has delivered no press to is not heard, as
/// a lock is not given without one (SPEC-E.2.7); a press it delivered
/// counts for that page, and not for the next one in the tab.
#[test]
fn review_0051_a_play_the_tab_forges_without_a_press_is_not_heard() {
    let dir = std::env::temp_dir().join(format!("vy-sound-forged-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    // Shown, focused, running: and nobody has pressed anything in it.
    let generation = shell.tab_generation(tab);
    ask_sound(&mut shell, tab, generation, a_sound(1, 2.0));
    ask_sound(&mut shell, tab, generation, a_play(1));
    assert!(
        !shell.tab_sounds(tab),
        "a page nobody has pressed in is heard"
    );
    // A press the shell itself delivered to the page.
    press_in_the_page(&mut shell);
    ask_sound(&mut shell, tab, generation, a_play(1));
    assert!(shell.tab_sounds(tab), "after a press in the page");
    // The press was that page's (SPEC-F.2.5: a page loaded anew
    // needs its own).
    shell.reload();
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let generation = shell.tab_generation(tab);
    ask_sound(&mut shell, tab, generation, a_sound(1, 2.0));
    ask_sound(&mut shell, tab, generation, a_play(1));
    assert!(!shell.tab_sounds(tab), "the old page's press");
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.2.8, SPEC-F.2.7, SPEC-11.3.6 (granskning 0051, fynd 2): the
/// marker shows while something of the page sounds, and a play ends
/// when its sound does, also where nothing is heard: in a client
/// without a sound device, where none opens, and on macOS. There
/// nobody runs the mix, so a play never ends: the address field says
/// "ljud" for as long as the page is shown and the shell is woken
/// four times a second to look again.
#[test]
fn review_0051_a_play_ends_and_its_marker_goes_where_nothing_is_heard() {
    let dir = std::env::temp_dir().join(format!("vy-sound-mark-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_the_page(&mut shell);
    let generation = shell.tab_generation(tab);
    // A tenth of a second of sound.
    ask_sound(&mut shell, tab, generation, a_sound(1, 0.1));
    ask_sound(&mut shell, tab, generation, a_play(1));
    assert_eq!(shell.sound_marker(), Some(false));
    assert!(shell.poll_in().is_some(), "looked at again while it shows");
    // Two seconds later, looked at eight times.
    for _ in 0..8 {
        shell.advance_clock(250);
        shell.poll();
    }
    assert!(!shell.tab_sounds(tab), "a tenth of a second, 2 s ago");
    assert_eq!(shell.sound_marker(), None);
    assert!(shell.poll_in().is_none(), "nothing left to look at");
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.2.8 (granskning 0051, fynd 7 and U2): the marker says "ljud"
/// while the shown page sounds and a moment after, so that it does
/// not blink with every short sound, and "tystad" for as long as the
/// tab that is shown is one the user has silenced, whether or not
/// anything plays: the way back to sound is always shown for the
/// tab one looks at. A silent, silenced tab gives the shell nothing
/// to look at again.
#[test]
fn spec_f_2_8_the_marker_is_steady_and_a_silenced_tab_shows() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-sound-steady-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_the_page(&mut shell);
    let generation = shell.tab_generation(tab);
    // A step every 400 ms, each a tenth of a second long.
    ask_sound(&mut shell, tab, generation, a_sound(1, 0.1));
    for _ in 0..4 {
        ask_sound(&mut shell, tab, generation, a_play(1));
        assert_eq!(shell.sound_marker(), Some(false));
        for _ in 0..4 {
            shell.advance_clock(100);
            shell.poll();
            assert_eq!(shell.sound_marker(), Some(false), "between two steps");
        }
    }
    assert!(!shell.tab_sounds(tab), "the last step has ended");
    // Still for a moment, and then no more.
    shell.advance_clock(1_000);
    shell.poll();
    assert_eq!(shell.sound_marker(), Some(false));
    shell.advance_clock(500);
    shell.poll();
    assert_eq!(shell.sound_marker(), None);
    assert!(shell.poll_in().is_none());

    // Silenced while nothing plays: the marker says so and stays.
    assert!(shell.key(hid::M, true, CTRL, false));
    shell.key(hid::M, false, CTRL, false);
    assert_eq!(shell.sound_marker(), Some(true));
    assert!(shell.poll_in().is_none(), "nothing that changes by itself");
    shell.advance_clock(60_000);
    shell.poll();
    assert_eq!(shell.sound_marker(), Some(true));
    shell.frame();
    assert!(shell.layout().sound.is_some(), "drawn, to be clicked on");
    // What it plays goes on unheard and ends; the marker is the same.
    ask_sound(&mut shell, tab, generation, a_play(1));
    assert!(shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), Some(true));
    for _ in 0..8 {
        shell.advance_clock(250);
        shell.poll();
    }
    assert!(!shell.tab_sounds(tab));
    assert_eq!(shell.sound_marker(), Some(true));
    assert!(shell.poll_in().is_none());
    // The tab stays silenced when its page is loaded anew.
    shell.reload();
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.sound_marker(), Some(true));
    // The marker is the shown tab's: with another tab shown it says
    // nothing of this one, and says it again when this one is shown.
    let other = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.sound_marker(), None, "the other tab is not silenced");
    shell.close_tab(other);
    assert_eq!(shell.active_tab(), Some(tab));
    assert_eq!(
        shell.sound_marker(),
        Some(true),
        "shown again, still silenced"
    );
    // The key lets it sound again.
    assert!(shell.key(hid::M, true, CTRL, false));
    assert_eq!(shell.sound_marker(), None);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.2.8 (granskning 0051, fynd 8): Ctrl+M silences the tab or
/// lets it sound again once for each time the key is pressed. A key
/// held down repeats, and the repeats are not presses.
#[test]
fn review_0051_a_held_ctrl_m_toggles_once() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-sound-held-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(shell.key(hid::M, true, CTRL, false));
    assert!(shell.sound_silenced());
    for _ in 0..3 {
        assert!(shell.key(hid::M, true, CTRL, true), "still the client's");
        assert!(shell.sound_silenced(), "a repeat is no new press");
    }
    shell.key(hid::M, false, CTRL, false);
    assert!(shell.sound_silenced());
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- granskning 0051, uppföljning (9efd504) ---------------------------

/// SPEC-F.2.9, SPEC-F.2.5 (granskning 0051, uppföljning): what the
/// main process counts as a press it has left with the page is what
/// the runtime counts (SPEC-E.2.1), and nothing else. A pointer that
/// moves, a wheel, a key that comes up, a key that repeats, text,
/// and what is typed in the address field are none: a play the tab
/// process sends after them is not heard. A click made while the
/// next page is still loading is not that page's. A key that goes
/// down in the page is one, and so is a click in it.
#[test]
fn review_0051_what_the_main_process_counts_as_a_press_in_the_page() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-sound-press-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    let page = shell.layout().page;
    let heard = |shell: &mut vy_shell::shell::Shell, why: &str, want: bool| {
        let generation = shell.tab_generation(tab);
        ask_sound(shell, tab, generation, a_play(1));
        assert_eq!(shell.tab_sounds(tab), want, "{why}");
    };
    let generation = shell.tab_generation(tab);
    ask_sound(&mut shell, tab, generation, a_sound(1, 2.0));

    // In the page, and no press.
    shell.pointer_move(page.x + 40.0, page.y + 40.0);
    shell.pointer_move(page.x + 90.0, page.y + 60.0);
    heard(&mut shell, "the pointer moved over the page", false);
    shell.scroll(0.0, 3.0, true);
    heard(&mut shell, "the wheel", false);
    shell.key(hid::W, false, 0, false);
    heard(&mut shell, "a key came up", false);
    shell.key(hid::W, true, 0, true);
    heard(&mut shell, "a key repeated", false);
    shell.text_input("w");
    heard(&mut shell, "text", false);
    // In the client's own surface: the address field has the keys.
    assert!(shell.key(hid::L, true, CTRL, false));
    shell.key(hid::L, false, CTRL, false);
    shell.key(hid::A, true, 0, false);
    shell.key(hid::A, false, 0, false);
    shell.text_input("a");
    heard(&mut shell, "typed in the address field", false);
    let before = shell.tab_logs(tab).len();
    heard(&mut shell, "still", false);
    assert!(
        shell.tab_logs(tab)[before..]
            .iter()
            .any(|l| l.contains("a play was not taken")),
        "the tab's log says why nothing is heard"
    );

    // A click while the next page loads is not that page's.
    shell.navigate_tab(tab, quiet_page(&dir), true);
    shell.pointer_move(page.x + 40.0, page.y + 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    shell.key(hid::W, true, 0, false);
    shell.key(hid::W, false, 0, false);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    let generation = shell.tab_generation(tab);
    ask_sound(&mut shell, tab, generation, a_sound(1, 2.0));
    heard(&mut shell, "pressed while the page was loading", false);

    // A key that goes down in the page.
    shell.key(hid::W, true, 0, false);
    shell.key(hid::W, false, 0, false);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    heard(&mut shell, "a key went down in the page", true);
    // And for the page after it, a click.
    shell.reload();
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let generation = shell.tab_generation(tab);
    ask_sound(&mut shell, tab, generation, a_sound(1, 2.0));
    heard(&mut shell, "the key was the page's before", false);
    press_in_the_page(&mut shell);
    heard(&mut shell, "a click in the page", true);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.2.6, SPEC-F.2.8, SPEC-11.3.6 (granskning 0051, uppföljning):
/// the marker is held a moment after a sound that ended, and not at
/// all after one that was cut off. When the window loses the focus,
/// when the page is loaded anew, when it stops and when its process
/// is gone, the marker goes in the same moment, without the shell
/// being asked to look again, and does not come back when the focus
/// does. A tab that is silenced says so through all of it.
#[test]
fn review_0051_the_marker_goes_at_once_when_the_sound_is_cut_off() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-sound-cut-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(quiet_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    // A page that sounds, in the tab: pressed in, a sound, a play.
    let sounding = |shell: &mut vy_shell::shell::Shell| {
        assert_eq!(shell.tab_status(tab), "running");
        press_in_the_page(shell);
        let generation = shell.tab_generation(tab);
        ask_sound(shell, tab, generation, a_sound(1, 2.0));
        ask_sound(shell, tab, generation, a_play(1));
        assert_eq!(shell.sound_marker(), Some(false));
        generation
    };

    // The focus is lost, and comes back.
    sounding(&mut shell);
    shell.set_focused(false);
    assert_eq!(shell.sound_marker(), None, "no focus: gone at once");
    assert!(shell.poll_in().is_none(), "and nothing to look at again");
    shell.set_focused(true);
    assert_eq!(shell.sound_marker(), None, "what was cut does not go on");

    // F5.
    sounding(&mut shell);
    assert!(shell.key(hid::F5, true, 0, false));
    assert_eq!(shell.sound_marker(), None, "loaded anew: gone at once");
    settle(&mut shell, 1, TIMEOUT).unwrap();

    // The page stops.
    let generation = sounding(&mut shell);
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Message(ToShell::Stopped {
            reason: "stopped by the review".into(),
        }),
    ));
    assert_eq!(shell.sound_marker(), None, "stopped: gone at once");

    // Its process is gone: silent and unmarked in the same moment.
    shell.navigate_tab(tab, quiet_page(&dir), false);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let generation = sounding(&mut shell);
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Gone { error: None },
    ));
    assert!(!shell.tab_sounds(tab), "no process: silent at once");
    assert_eq!(shell.sound_marker(), None, "and unmarked");

    // Silenced, the tab says so whatever becomes of its sound.
    shell.navigate_tab(tab, quiet_page(&dir), false);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    sounding(&mut shell);
    assert!(shell.key(hid::M, true, CTRL, false));
    shell.key(hid::M, false, CTRL, false);
    assert_eq!(shell.sound_marker(), Some(true));
    shell.set_focused(false);
    assert_eq!(shell.sound_marker(), Some(true));
    shell.set_focused(true);
    assert!(shell.key(hid::F5, true, 0, false));
    assert_eq!(shell.sound_marker(), Some(true));
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- granskning 0051, andra uppföljningen (4337573) -------------------

/// A page that asks for the mouse lock on a click and logs every key
/// it is sent, whatever its code: "down ccc m" and "up ccc m" with
/// the key's code in three decimal digits and its modifiers in one,
/// and "text" for a `TEXT_INPUT`. When B (USB HID 5) goes down it
/// lets go of the lock, as a game that opens its shop does.
fn every_key_logging_page(dir: &Path) -> Source {
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "down ??? ?")
            (data (i32.const 32) "up ??? ?")
            (data (i32.const 48) "text")
            (func $digits (param $at i32) (param $code i32) (param $mods i32)
                (i32.store8 (local.get $at)
                    (i32.add (i32.const 48) (i32.div_u (local.get $code) (i32.const 100))))
                (i32.store8 (i32.add (local.get $at) (i32.const 1))
                    (i32.add (i32.const 48)
                        (i32.rem_u (i32.div_u (local.get $code) (i32.const 10)) (i32.const 10))))
                (i32.store8 (i32.add (local.get $at) (i32.const 2))
                    (i32.add (i32.const 48) (i32.rem_u (local.get $code) (i32.const 10))))
                (i32.store8 (i32.add (local.get $at) (i32.const 4))
                    (i32.add (i32.const 48) (local.get $mods))))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (drop (call $lock (i32.const 1)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then
                    (call $digits (i32.const 21) (local.get 1) (local.get 2))
                    (drop (call $log (i32.const 1) (i32.const 16) (i32.const 10)))
                    (if (i32.eq (local.get 1) (i32.const 5)) (then
                        (drop (call $lock (i32.const 0)))))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then
                    (call $digits (i32.const 35) (local.get 1) (local.get 2))
                    (drop (call $log (i32.const 1) (i32.const 32) (i32.const 8)))))
                (if (i32.eq (local.get 0) (i32.const 7)) (then
                    (drop (call $log (i32.const 1) (i32.const 48) (i32.const 4)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("every-key.wasm");
    std::fs::write(&path, &wasm).unwrap();
    Source::File { path, draft: None }
}

/// A shell with a quiet page in its first tab and the page that logs
/// every key in its second, shown, with the mouse locked for it.
fn locked_for_the_key_logger(dir: &Path) -> (vy_shell::shell::Shell, u32, u32) {
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let first = shell.open_tab(Some(quiet_page(dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let tab = shell.open_tab(Some(every_key_logging_page(dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    lock_with_a_click(&mut shell);
    (shell, first, tab)
}

/// A click in the shown page, which asks for the lock on it, and the
/// window holding the pointer.
fn lock_with_a_click(shell: &mut vy_shell::shell::Shell) {
    let page = shell.layout().page;
    shell.pointer_move(page.x + 40.0, page.y + 40.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
    for _ in 0..3 {
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
    }
    assert!(shell.pointer_locked(), "the click gave the page the lock");
    shell.lock_held();
    keys_heard(shell, shell.active_tab().unwrap());
}

/// What the key-logging page in `tab` has logged of keys and text.
fn keys_heard(shell: &mut vy_shell::shell::Shell, tab: u32) -> Vec<String> {
    for _ in 0..3 {
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
    }
    shell
        .tab_logs(tab)
        .iter()
        .filter(|l| l.contains("down ") || l.contains("up ") || l.contains("text"))
        .map(|l| l.rsplit("] ").next().unwrap_or(l).trim().to_string())
        .collect()
}

/// SPEC-F.3.1, SPEC-8.2.4 (granskning 0051, andra uppföljningen): the
/// parts of the sentence no test tried. Under the lock the Ctrl keys
/// themselves reach the page as any key, the left one and the right
/// one; Ctrl+C and Ctrl+X reach it as keys and are no copying
/// gesture, so a write to the clipboard the tab process sends after
/// them is not taken; and a key with AltGr (Ctrl and Alt, as Windows
/// and X11 report it) reaches the page with both bits as it does
/// without a lock: it silences nothing, closes nothing and pastes
/// nothing.
#[test]
fn review_0051_under_the_lock_the_ctrl_keys_copying_and_altgr() {
    use vy_abi::modifier::{ALT, CTRL};
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-lock-ctrl-{}", std::process::id()));
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    shell.set_clipboard_text("kept");
    let zoom = shell.zoom();
    let mut want = Vec::new();
    let mut press = |shell: &mut vy_shell::shell::Shell, code: i32, mods: i32, up: i32| {
        assert!(!shell.key(code, true, mods, false), "key {code} down");
        assert!(!shell.key(code, false, up, false), "key {code} up");
        want.push(format!("down {code:03} {mods}"));
        want.push(format!("up {code:03} {up}"));
    };
    // The Ctrl keys themselves, and what is copied with them.
    assert!(!shell.key(hid::CTRL_LEFT, true, CTRL, false));
    press(&mut shell, hid::C, CTRL, CTRL);
    press(&mut shell, hid::X, CTRL, CTRL);
    assert!(!shell.key(hid::CTRL_LEFT, false, 0, false));
    press(&mut shell, hid::CTRL_RIGHT, CTRL, 0);
    // AltGr.
    for code in [hid::W, hid::T, hid::L, hid::M, hid::V, hid::DIGIT0] {
        press(&mut shell, code, CTRL | ALT, CTRL | ALT);
    }
    let mut whole = vec![format!("down {:03} {CTRL}", hid::CTRL_LEFT)];
    whole.extend(want[..4].iter().cloned());
    whole.push(format!("up {:03} 0", hid::CTRL_LEFT));
    whole.extend(want[4..].iter().cloned());
    assert_eq!(keys_heard(&mut shell, tab), whole);
    // No copying gesture was made of Ctrl+C: a write is not taken.
    let generation = shell.tab_generation(tab);
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Message(ToShell::Clipboard(b"taken".to_vec())),
    ));
    assert_eq!(shell.clipboard_text().as_deref(), Some("kept"));
    assert_eq!(shell.tab_ids(), [first, tab]);
    assert!(shell.pointer_locked() && !shell.sound_silenced());
    assert!(!shell.address().focused() && shell.zoom() == zoom);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.3.1 (granskning 0051, andra uppföljningen): what the client
/// does under the lock, said as it is. Ctrl makes no key the
/// client's: a key pressed with Ctrl goes where the same key goes
/// without it. The keys that are the client's without Ctrl are the
/// client's with it too, and do not reach the page: F12 opens and
/// closes the devtools, Alt+Left goes back also when AltGr is what
/// holds Alt, and F5 loads the page anew. The sentence as it stands
/// says that two keys are the client's with Ctrl, Escape and the one
/// that silences; these are three more.
#[test]
fn review_0051_under_the_lock_a_key_goes_where_it_goes_without_ctrl() {
    use vy_abi::modifier::{ALT, CTRL};
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-lock-f5-{}", std::process::id()));
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    for mods in [0, CTRL] {
        // F12: the devtools, opened and closed.
        assert!(shell.key(hid::F12, true, mods, false), "F12 with {mods}");
        shell.key(hid::F12, false, mods, false);
        assert!(shell.devtools_pane().is_some(), "F12 with {mods}");
        assert!(shell.key(hid::F12, true, mods, false));
        shell.key(hid::F12, false, mods, false);
        assert!(shell.devtools_pane().is_none());
        // Alt+Left: back, where there is nowhere to go back to.
        assert!(shell.key(hid::LEFT, true, mods | ALT, false));
        assert!(shell.pointer_locked(), "still locked, with {mods}");
    }
    let got = keys_heard(&mut shell, tab);
    assert!(
        !got.iter().any(|l| l.starts_with("down")),
        "the page was sent none of them: {got:?}"
    );
    // F5: the page is loaded anew, and the lock goes with the old one.
    for mods in [0, CTRL] {
        let generation = shell.tab_generation(tab);
        assert!(shell.key(hid::F5, true, mods, false), "F5 with {mods}");
        shell.key(hid::F5, false, mods, false);
        assert_ne!(shell.tab_generation(tab), generation, "F5 with {mods}");
        assert!(!shell.pointer_locked());
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        lock_with_a_click(&mut shell);
    }
    assert_eq!(shell.tab_ids(), [first, tab]);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.3.1 (granskning 0051, andra uppföljningen): a Ctrl that
/// went down under the lock is the player's duck, and it is still
/// held when the lock is let go: by the page (a game opens its shop
/// and gives the mouse back) or by Escape. The key pressed next with
/// it is not a command the user meant: W, to walk on, closes the tab.
/// A Ctrl held since the lock makes no command of the client's until
/// it has come up; one that goes down after the lock does, as ever.
/// (SPEC-11.3.7 is the sentence this holds.)
#[test]
fn review_0051_a_ctrl_held_since_the_lock_makes_no_command_when_the_lock_is_let_go() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-lock-held-{}", std::process::id()));
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    for by_escape in [false, true] {
        // Duck and walk: Ctrl down, W down.
        shell.key(hid::CTRL_LEFT, true, CTRL, false);
        assert!(!shell.key(hid::W, true, CTRL, false));
        // The lock is let go with both held: by Escape, or by the
        // page when B goes down (its shop).
        if by_escape {
            assert!(shell.key(vy_abi::key::ESCAPE, true, CTRL, false));
            shell.key(vy_abi::key::ESCAPE, false, CTRL, false);
        } else {
            assert!(!shell.key(5, true, CTRL, false), "B is the page's");
            shell.key(5, false, CTRL, false);
        }
        keys_heard(&mut shell, tab);
        assert!(!shell.pointer_locked());
        // W comes up and goes down again: a step, not a command.
        shell.key(hid::W, false, CTRL, false);
        let consumed = shell.key(hid::W, true, CTRL, false);
        assert_eq!(
            shell.tab_ids(),
            [first, tab],
            "by Escape: {by_escape}; the tab was closed under the player"
        );
        assert!(!consumed, "W is still the page's");
        shell.key(hid::W, false, CTRL, false);
        // Ctrl comes up; the lock is taken again for the next turn.
        shell.key(hid::CTRL_LEFT, false, 0, false);
        lock_with_a_click(&mut shell);
    }
    // A Ctrl that goes down without a lock is the client's as ever
    // (on a page that has held the lock, Ctrl+W twice closes its tab:
    // SPEC-11.3.7 since the fix of Ctrl+D+W).
    assert!(shell.key(vy_abi::key::ESCAPE, true, 0, false));
    shell.key(vy_abi::key::ESCAPE, false, 0, false);
    shell.key(hid::CTRL_LEFT, true, CTRL, false);
    assert!(shell.key(hid::W, true, CTRL, false));
    shell.key(hid::W, false, CTRL, false);
    assert!(shell.key(hid::W, true, CTRL, false));
    assert_eq!(shell.tab_ids(), [first]);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-11.3.7: a tab whose page has held the mouse lock since it was
/// loaded is closed with Ctrl+W only by a second press within
/// [`vy_shell::shell::CLOSE_AGAIN_MS`] of the first. The first says so in
/// the address field, where the page cannot draw, and the words go
/// when the time is out; a press after that asks again. A game that
/// lost the lock without its player noticing is not closed under
/// fingers on Ctrl, D and W, and with the last tab the whole client.
/// A tab whose page never held the lock closes at once, as ever, and
/// so does one with Cmd+W; a page loaded anew in the tab has not held
/// it.
#[test]
fn spec_11_3_7_ctrl_w_twice_closes_a_tab_whose_page_held_the_lock() {
    use vy_abi::modifier::{CTRL, META};
    use vy_shell::chrome::CLOSE_AGAIN;
    use vy_shell::shell::{hid, CLOSE_AGAIN_MS};
    let dir = std::env::temp_dir().join(format!("vy-close-again-{}", std::process::id()));
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    // The lock is let go, as by the game's own menu or a moment
    // without the window's focus.
    shell.set_focused(false);
    shell.set_focused(true);
    assert!(!shell.pointer_locked());
    let w = |shell: &mut vy_shell::shell::Shell, mods: i32| {
        let consumed = shell.key(hid::W, true, mods, false);
        shell.key(hid::W, false, mods, false);
        consumed
    };
    let marked = |shell: &mut vy_shell::shell::Shell| {
        texts(&shell.chrome_display_list()).contains(&CLOSE_AGAIN.to_string())
    };
    // Ctrl, D and W: the tab stays, and the address field says how to
    // close it.
    shell.key(hid::CTRL_LEFT, true, CTRL, false);
    shell.key(7, true, CTRL, false);
    assert!(w(&mut shell, CTRL), "the client's command");
    assert_eq!(shell.tab_ids(), [first, tab]);
    assert!(marked(&mut shell));
    // Too late for the second: the words go, and a press asks again.
    shell.advance_clock(CLOSE_AGAIN_MS + 1);
    shell.poll();
    assert!(!marked(&mut shell));
    assert!(w(&mut shell, CTRL));
    assert_eq!(shell.tab_ids(), [first, tab]);
    // In time: closed.
    shell.advance_clock(CLOSE_AGAIN_MS - 10);
    assert!(w(&mut shell, CTRL));
    assert_eq!(shell.tab_ids(), [first]);
    assert!(!marked(&mut shell));
    shell.key(7, false, CTRL, false);
    shell.key(hid::CTRL_LEFT, false, 0, false);
    // A page that never held the lock: once closes, as ever.
    let other = shell.open_tab(Some(key_logging_page(&dir)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(w(&mut shell, CTRL));
    assert_eq!(shell.tab_ids(), [first]);
    let _ = other;
    shell.shutdown();

    // Cmd+W is no key of a game: once closes, also a page that held
    // the lock. And a page loaded anew in the tab has not held it.
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    shell.set_focused(false);
    shell.set_focused(true);
    assert!(w(&mut shell, META));
    assert_eq!(shell.tab_ids(), [first]);
    let _ = tab;
    shell.shutdown();
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    shell.set_focused(false);
    shell.set_focused(true);
    shell.navigate_tab(tab, key_logging_page(&dir), true);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(w(&mut shell, CTRL));
    assert_eq!(shell.tab_ids(), [first]);
    shell.shutdown();

    // The last tab: twice closes it, and the client with it.
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    shell.close_tab(first);
    shell.set_focused(false);
    shell.set_focused(true);
    assert!(w(&mut shell, CTRL));
    assert!(!shell.quit(), "one Ctrl+W does not close the client");
    assert!(w(&mut shell, CTRL));
    assert!(shell.quit());
    let _ = tab;
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.3.1, SPEC-5.2.6 (granskning 0051, andra uppföljningen): the
/// key that silences the tab is the client's with Ctrl, down and up.
/// When it went down without Ctrl it went to the page, and its
/// release is the page's too, whatever is held by then: a key the
/// page was told went down is a key it is told came up.
#[test]
fn review_0051_a_key_the_page_saw_go_down_it_sees_come_up() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-lock-m-{}", std::process::id()));
    let (mut shell, _, tab) = locked_for_the_key_logger(&dir);
    // M goes down by itself: the page's. Then Ctrl; then M comes up.
    assert!(!shell.key(hid::M, true, 0, false));
    shell.key(hid::CTRL_LEFT, true, CTRL, false);
    shell.key(hid::M, false, CTRL, false);
    shell.key(hid::CTRL_LEFT, false, 0, false);
    let got = keys_heard(&mut shell, tab);
    assert!(
        got.contains(&format!("down {:03} 0", hid::M)) && !shell.sound_silenced(),
        "{got:?}"
    );
    assert!(
        got.iter()
            .any(|l| l.starts_with(&format!("up {:03}", hid::M))),
        "the page was never told that M came up: {got:?}"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-F.3.1 (granskning 0051, andra uppföljningen): the sentence
/// gives the page the keys pressed with Ctrl. Cmd on a Mac is Meta,
/// another key and another bit, and no key of a game: what the
/// client does with it is as without a lock, so that Cmd+W still
/// closes the tab.
/// (SPEC-11.3.7 is the sentence this holds.)
#[test]
fn review_0051_under_the_lock_cmd_is_the_clients_as_ever() {
    use vy_abi::modifier::META;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-lock-cmd-{}", std::process::id()));
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    assert!(
        shell.key(hid::W, true, META, false),
        "Cmd+W is the client's"
    );
    assert_eq!(shell.tab_ids(), [first], "and closes the tab");
    let _ = tab;
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- granskning 0056 (docs/reviews/0056-ctrl-w.md) ----

/// SPEC-11.3.7 (granskning 0056, fynd 1): a held key is one press.
/// A player whose lock went without notice holds Ctrl, D and W, and
/// W, the key pressed last, repeats: about 30 times a second after
/// half a second on Windows, each a down with `repeat`. The first
/// press asks for a second; the repeats of it are no second press,
/// and the tab stays for as long as W is held. W let up and pressed
/// again within two seconds closes it, as the sentence says.
#[test]
fn review_0056_a_held_ctrl_w_repeats_but_is_one_press() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-0056-repeat-{}", std::process::id()));
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    shell.set_focused(false);
    shell.set_focused(true);
    assert!(!shell.pointer_locked());
    shell.key(hid::CTRL_LEFT, true, CTRL, false);
    shell.key(7, true, CTRL, false);
    assert!(shell.key(hid::W, true, CTRL, false), "the first press");
    assert_eq!(shell.tab_ids(), [first, tab]);
    shell.advance_clock(500);
    for i in 0..30 {
        shell.key(hid::W, true, CTRL, true);
        assert_eq!(
            shell.tab_ids(),
            [first, tab],
            "repeat {i} of the held W closed the tab"
        );
        shell.advance_clock(33);
    }
    // Let up and pressed again, in time: closed.
    shell.key(hid::W, false, CTRL, false);
    assert!(shell.key(hid::W, true, CTRL, false));
    assert_eq!(shell.tab_ids(), [first]);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-11.3.7, first sentence (granskning 0056, fynd 2): a Ctrl that
/// is held when the client lets go of the lock is the page's until it
/// comes up. Here the client lets go because the window lost the
/// focus a moment, and the events come in the order winit 0.30 sends
/// them on Windows (`platform_impl/windows`: `WM_KILLFOCUS` first
/// synthesizes a release of every held key, Ctrl first, with the
/// modifiers as they were, then `ModifiersChanged(empty)`, then
/// `Focused(false)`; `WM_SETFOCUS` synthesizes a press of every held
/// key, Ctrl last, with the modifiers still empty, then
/// `ModifiersChanged` and `Focused(true)`). The player never let Ctrl
/// up, and W, pressed last, repeats with Ctrl as before: it is a step
/// of the game, not the client's Ctrl+W, and the tab stays. This is
/// a way the owner's Ctrl+D+W closed the window before the branch,
/// and with the branch the second repeat does.
#[test]
fn review_0056_a_ctrl_held_through_a_moment_without_focus_is_the_pages() {
    use vy_abi::modifier::CTRL;
    use vy_shell::shell::hid;
    let dir = std::env::temp_dir().join(format!("vy-0056-focus-{}", std::process::id()));
    let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
    // Duck, strafe right and walk, under the lock.
    shell.set_modifiers(CTRL);
    for code in [hid::CTRL_LEFT, 7, hid::W] {
        assert!(
            !shell.key(code, true, CTRL, false),
            "key {code} is the page's"
        );
    }
    // WM_KILLFOCUS, as winit sends it: the releases are marked
    // synthetic, and the window hands them on as such.
    for code in [hid::CTRL_LEFT, 7, hid::W] {
        shell.key_synthetic(code, false, CTRL);
    }
    shell.set_modifiers(0);
    shell.set_focused(false);
    assert!(!shell.pointer_locked(), "the client let go of the lock");
    // WM_SETFOCUS, as winit sends it: the presses are synthetic too.
    for code in [7, hid::W, hid::CTRL_LEFT] {
        shell.key_synthetic(code, true, 0);
    }
    shell.set_modifiers(CTRL);
    shell.set_focused(true);
    assert!(!shell.pointer_locked());
    // W, held, repeats with Ctrl.
    for i in 0..10 {
        let consumed = shell.key(hid::W, true, CTRL, true);
        assert_eq!(
            shell.tab_ids(),
            [first, tab],
            "repeat {i} of W closed the tab under the player"
        );
        assert!(!consumed, "repeat {i} of W is the page's (SPEC-11.3.7)");
        shell.advance_clock(33);
    }
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
