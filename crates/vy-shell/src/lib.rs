//! Shell: window, tabs, address bar, history, capability dialogs (SPEC §9, §11).
//!
//! The main process draws the chrome and rasterizes (SPEC-9.1.2,
//! SPEC-9.6.1); every tab is a child process running one `vy_runtime::Runtime`
//! (SPEC-9.1.1), reached over the frames of [`ipc`]. Everything but the
//! window itself is platform-independent and runs without one:
//! [`headless::screenshot`] drives the same shell, tab processes and
//! compositing to a PNG. The client has no extension system (SPEC-11.5.1)
//! and never renders HTML (SPEC-1.1.1).
#![deny(missing_docs)]

pub mod a11y;
pub mod account;
pub mod address;
pub use vy_audio as audio;
pub mod chrome;
pub mod clipboard;
pub mod code_cache;
pub mod compose;
pub mod devtools;
pub mod external;
pub mod find;
#[cfg(all(feature = "gl", not(target_os = "macos")))]
pub mod gl;
pub mod grants;
pub mod headless;
pub mod history;
pub mod identity;
pub mod ipc;
#[cfg(feature = "window")]
pub mod keymap;
pub mod markdown;
pub mod netlimit;
pub mod pace;
pub mod page;
pub mod paths;
pub mod process;
pub mod sandbox;
pub mod selection;
pub mod shell;
pub mod storage;
pub mod tab;
#[cfg(feature = "window")]
pub mod window;

#[cfg(test)]
mod review_0069;
#[cfg(test)]
mod review_0093;

#[cfg(test)]
mod tests {
    use crate::headless::{headless_shell, settle};
    use crate::ipc::{ToShell, ToTab};
    use crate::page::{LoadedPage, Source};
    use crate::process::{channel_sink, spawn_process, Inbound, TabEvent};
    use crate::shell::{Cursor, Incoming};
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};
    use vy_abi::{button, event, key};
    use vy_manifest::{Draft, Empty, SigningKey};

    /// The Windows test build's `.cmd` (`tools/windows_prov/`) tells the
    /// owner who drew the page by searching the client's log for its own
    /// lines: every string it searches for is one the window or the GL
    /// path prints, so a reworded line cannot leave it searching for
    /// nothing (granskning 0031:3).
    #[test]
    fn the_windows_test_build_looks_for_lines_the_client_prints() {
        let printed = [
            "crates/vy-shell/src/window.rs",
            "crates/vy-shell/src/gl.rs",
            "crates/vy-shell/src/shell.rs",
            "crates/vy-render/src/gl.rs",
        ]
        .map(|p| {
            // The code the client runs: neither its tests nor comments.
            let s = std::fs::read_to_string(root().join(p)).unwrap();
            let code = s.split("#[cfg(test)]\nmod tests").next().unwrap();
            code.lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .concat();
        for (file, least, verdicts) in [
            (
                "Visa sprites.cmd",
                8,
                &[
                    "sprites drawn by the shader",
                    "sprites left to the software path",
                    "GL failed",
                    "presentation:",
                ][..],
            ),
            (
                "Spela Hopp 3D.cmd",
                5,
                &[
                    "GL failed",
                    "GL cannot draw the 3D layer",
                    "3D layer drawn by the GPU",
                    "3D layer left out",
                    "3D layer drawn by the CPU",
                    "3D layer on the GPU:",
                ][..],
            ),
        ] {
            let cmd =
                std::fs::read_to_string(root().join("tools/windows_prov").join(file)).unwrap();
            let sought: Vec<&str> = cmd
                .split("/c:\"")
                .skip(1)
                .map(|rest| rest.split('"').next().unwrap())
                .collect();
            assert!(sought.len() >= least, "{file}: {sought:?}");
            for s in &sought {
                assert!(
                    printed.contains(s),
                    "{file} looks for {s:?}, which the client never prints"
                );
            }
            for verdict in verdicts {
                assert!(sought.contains(verdict), "{file}: {verdict}");
            }
        }
    }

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

    /// The built `vy-shell` binary in the test binary's profile directory
    /// (`target/<profile>/deps/..`); `tests/bin.rs` makes cargo build it.
    fn shell_exe() -> PathBuf {
        let mut dir = std::env::current_exe().unwrap();
        dir.pop();
        if dir.ends_with("deps") {
            dir.pop();
        }
        let exe = dir.join(format!("vy-shell{}", std::env::consts::EXE_SUFFIX));
        assert!(exe.is_file(), "{}: cargo build -p vy-shell", exe.display());
        exe
    }

    fn local(name: &str) -> Source {
        Source::File {
            path: module_path(name),
            draft: Some(root().join(format!("conformance/manifests/{name}.json"))),
        }
    }

    const TIMEOUT: Duration = Duration::from_secs(60);

    /// A page from a module and its draft, signed with a test key and
    /// verified, so it is trusted and the default policy applies
    /// (SPEC-8.2.3); `extra` adds capabilities to the draft's request, and
    /// `net=<origin>` replaces the `net` origins with one treated as the
    /// page's own. The page is at `vy://<name>.example/`.
    fn trusted_page(name: &str, extra: &[&str]) -> LoadedPage {
        trusted_page_at(name, extra, &format!("{name}.example"))
    }

    /// [`trusted_page`] at `vy://<authority>/`: a `net` request for
    /// another authority than the page's own is then a question.
    fn trusted_page_at(name: &str, extra: &[&str], authority: &str) -> LoadedPage {
        let wasm = std::fs::read(module_path(name)).unwrap();
        let draft_path = root().join(format!("conformance/manifests/{name}.json"));
        let draft = Draft::from_json(&std::fs::read_to_string(&draft_path).unwrap()).unwrap();
        let inputs = draft.load_resources(draft_path.parent().unwrap()).unwrap();
        let mut manifest = draft.finish(&wasm, &inputs);
        let mut own = vec![format!("https://{authority}")];
        for cap in extra {
            match *cap {
                "clipboard" => manifest.capabilities.clipboard = Some(Empty {}),
                "persist_frame" => manifest.capabilities.persist_frame = Some(Empty {}),
                "hires_time" => manifest.capabilities.hires_time = Some(Empty {}),
                other => match other.strip_prefix("net=") {
                    Some(origin) => {
                        own = vec![origin.to_string()];
                        manifest.capabilities.net = Some(vy_manifest::NetRequest {
                            origins: own.clone(),
                        });
                    }
                    None => panic!("{other}"),
                },
            }
        }
        let key = SigningKey::from_seed(&[3; 32]);
        manifest.sign(&key);
        let trust = manifest.verify(&key.public()).expect("signed by the key");
        let verdicts = manifest
            .capabilities
            .default_grants(Some(&trust), |n| n.origins.iter().all(|o| own.contains(o)));
        let resources = inputs
            .into_iter()
            .zip(&manifest.resources)
            .map(|(i, r)| (i.bytes, r.w.zip(r.h)))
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

    /// The chrome alone for one page view, as a display list.
    fn chrome_for(page: crate::chrome::PageView<'_>, address: &str) -> Vec<u8> {
        let mut text = vy_render::TextEngine::new();
        let styles = crate::chrome::Styles::register(&mut text);
        let tabs = [crate::chrome::TabInfo {
            id: 1,
            title: "x".into(),
            loading: false,
        }];
        let mut field = crate::address::AddressField::new();
        field.set_committed(address);
        let view = crate::chrome::View {
            width: 800.0,
            height: 600.0,
            tabs: &tabs,
            active: 0,
            address: &field,
            can_back: false,
            can_forward: false,
            restricted: true,
            restriction: None,
            sandbox: None,
            inaccessible: true,
            needs_gpu: false,
            locked: false,
            close_again: false,
            sound: None,
            loading: false,
            badges: &[],
            ask: None,
            page,
            zoom: 1.0,
            find: false,
            devtools: false,
            account: None,
            panel: None,
            fullscreen: false,
            bare: None,
        };
        crate::chrome::draw(&view, &mut text, &styles).0
    }

    /// SPEC-1.1.2, SPEC-11.1.1: the crates are the ones the spec names
    /// with the dependencies CLAUDE.md gives them: the shell uses the
    /// runtime, renderer, protocol and manifest crates and never the SDK
    /// or a module; nothing below the shell depends on it; the SDK
    /// depends on the ABI alone.
    #[test]
    fn spec_11_1_1_crate_boundaries() {
        let deps = |name: &str| -> Vec<String> {
            let text =
                std::fs::read_to_string(root().join(format!("crates/{name}/Cargo.toml"))).unwrap();
            let mut out = Vec::new();
            let mut in_deps = false;
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('[') {
                    in_deps = line == "[dependencies]";
                    continue;
                }
                if in_deps {
                    if let Some((k, _)) = line.split_once('=') {
                        let k = k.trim();
                        let name = k.split(['.', ' ']).next().unwrap_or(k);
                        out.push(name.to_string());
                    }
                }
            }
            out
        };
        for name in [
            "vy-abi",
            "vy-manifest",
            "vy-proto",
            "vy-runtime",
            "vy-dl",
            "vy-render",
            "vy-shell",
            "vy-cli",
        ] {
            assert!(root().join("crates").join(name).is_dir(), "{name}");
        }
        let shell = deps("vy-shell");
        for needed in [
            "vy-abi",
            "vy-dl",
            "vy-manifest",
            "vy-proto",
            "vy-render",
            "vy-runtime",
        ] {
            assert!(
                shell.contains(&needed.to_string()),
                "vy-shell needs {needed}"
            );
        }
        assert!(
            !shell.contains(&"vy-sdk".to_string()),
            "no SDK in the client"
        );
        assert!(!shell.iter().any(|d| d.contains("modules")));
        for below in [
            "vy-abi",
            "vy-dl",
            "vy-manifest",
            "vy-proto",
            "vy-runtime",
            "vy-render",
        ] {
            assert!(
                !deps(below).contains(&"vy-shell".to_string()),
                "{below} must not depend on vy-shell"
            );
        }
        assert_eq!(
            deps("vy-abi"),
            Vec::<String>::new(),
            "the ABI crate stands alone"
        );
        assert_eq!(deps("vy-sdk"), vec!["vy-abi"], "the SDK sees only the ABI");
        assert!(!deps("vy-render").contains(&"vy-runtime".to_string()));
    }

    /// SPEC-2.1.7: an `https://` address typed in the address bar, called
    /// by a page through `navigate` on a user gesture, or clicked as a
    /// link the page registered goes to the system browser; the shell
    /// never loads it, and the page keeps running.
    #[test]
    fn spec_2_1_7_https_opens_externally() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(None);
        shell.navigate("https://example.test/a?b=c");
        assert_eq!(shell.external_opens(), ["https://example.test/a?b=c"]);
        assert_eq!(shell.tab_status(tab), "empty", "nothing was loaded");
        shell.navigate("http://example.test/");
        assert_eq!(shell.external_opens().len(), 1, "plain http is not opened");
        assert!(shell.tab_status(tab).starts_with("failed"));

        shell.navigate_tab(tab, local("document"), true);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        // The page's `navigate` on the user's key press (a gesture).
        shell.key(crate::shell::hid::END, true, 0, false);
        shell.key(crate::shell::hid::END, false, 0, false);
        shell.handle(Incoming::Tab(
            tab,
            shell.tab_generation(tab),
            Inbound::Message(ToShell::Navigate {
                url: "https://docs.example/vy/m1-bench.csv".into(),
                replace: false,
            }),
        ));
        assert_eq!(shell.external_opens().len(), 2);
        assert_eq!(shell.tab_status(tab), "running");
        // A registered https:// link, clicked in the page area: the
        // document's external links are in its notes, at the end (the
        // End key above scrolled there).
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let page = shell.layout().page;
        let link = shell
            .tab_links(tab)
            .into_iter()
            .find(|l| l.url.starts_with("https://") && l.y >= 0.0 && l.y + l.h <= page.h)
            .expect("the document has a visible external link");
        let (x, y) = (
            page.x + link.x + link.w / 2.0,
            page.y + link.y + link.h / 2.0,
        );
        shell.pointer_move(x, y);
        assert_eq!(shell.cursor(), Cursor::Hand);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(
            shell.external_opens().last().map(String::as_str),
            Some(link.url.as_str())
        );
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(shell.address().committed(), "document.wasm");
        shell.shutdown();
    }

    /// SPEC-2.1.7, SPEC-5.2.10, SPEC-5.2.12: a page's `navigate` to an
    /// `https://` address opens the system browser only on a user
    /// gesture in its tab (a pointer release or a key press delivered to
    /// the page) within the last second of the shell's clock, and once
    /// per gesture: a thousand calls after one click open one window,
    /// a call without a gesture, after the second has passed, or from a
    /// hidden tab opens nothing and is logged with the address. The
    /// address bar, which the user types in, needs no gesture.
    #[test]
    fn spec_2_1_7_page_opens_externally_once_per_gesture() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let navigate = |shell: &mut crate::shell::Shell, tab, url: &str| {
            let generation = shell.tab_generation(tab);
            shell.handle(Incoming::Tab(
                tab,
                generation,
                Inbound::Message(ToShell::Navigate {
                    url: url.into(),
                    replace: false,
                }),
            ));
        };
        let dropped = |shell: &crate::shell::Shell, tab| {
            shell
                .tab_logs(tab)
                .iter()
                .filter(|l| l.starts_with("[host info] not opened: https://"))
                .count()
        };
        // No gesture yet: nothing opens.
        navigate(&mut shell, tab, "https://spam.example/0");
        assert_eq!(shell.external_opens(), &[] as &[String]);
        assert_eq!(dropped(&shell, tab), 1);
        assert!(shell
            .tab_logs(tab)
            .iter()
            .any(|l| l.contains("https://spam.example/0")));
        // Pointer movement and scrolling are not gestures.
        let page = shell.layout().page;
        shell.pointer_move(page.x + 50.0, page.y + 50.0);
        shell.scroll(0.0, 10.0, true);
        navigate(&mut shell, tab, "https://spam.example/1");
        assert_eq!(shell.external_opens().len(), 0);
        assert_eq!(dropped(&shell, tab), 2);
        // One click: a thousand calls open one window.
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        for i in 0..1000 {
            navigate(&mut shell, tab, &format!("https://spam.example/{i}"));
        }
        assert_eq!(shell.external_opens(), ["https://spam.example/0"]);
        assert!(
            shell
                .tab_logs(tab)
                .last()
                .is_some_and(|l| l.starts_with("[host info] not opened: https://spam.example/999 ")),
            "{:?}",
            shell.tab_logs(tab).last()
        );
        // A key press is a gesture, but not after a second has passed.
        shell.key(0x2C, true, 0, false);
        shell.key(0x2C, false, 0, false);
        shell.advance_clock(crate::shell::GESTURE_WINDOW_MS + 1);
        navigate(&mut shell, tab, "https://late.example/");
        assert_eq!(shell.external_opens().len(), 1);
        shell.key(0x2C, true, 0, false);
        shell.advance_clock(crate::shell::GESTURE_WINDOW_MS);
        navigate(&mut shell, tab, "https://in-time.example/");
        assert_eq!(
            shell.external_opens().last().map(String::as_str),
            Some("https://in-time.example/")
        );
        // A gesture in one tab is not a gesture in another: the hidden
        // tab gets no events and its page opens nothing.
        let other = shell.open_tab(Some(local("text")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert!(shell.tab_hidden(tab) && shell.active_tab() == Some(other));
        shell.key(0x2C, true, 0, false);
        shell.key(0x2C, false, 0, false);
        navigate(&mut shell, tab, "https://hidden.example/");
        assert_eq!(shell.external_opens().len(), 2);
        navigate(&mut shell, other, "https://shown.example/");
        assert_eq!(shell.external_opens().len(), 3);
        // Typed by the user, no gesture is needed; the page runs on.
        shell.navigate("https://typed.example/");
        assert_eq!(shell.external_opens().len(), 4);
        assert_eq!(shell.tab_status(other), "running");
        shell.shutdown();
    }

    /// SPEC-8.2.3, SPEC-9.6.1: the capability question lies over the
    /// shell's own row, where no page draws, without moving the page,
    /// and a click on "Tillåt" counts only once the question has been up
    /// for `DIALOG_ARM_MS`; "Neka" counts at once. So a page that makes
    /// the shell ask right under the user's next click gets no grant
    /// from it, and a click aimed at page content lands where it was
    /// aimed.
    #[test]
    fn spec_8_2_3_a_capability_question_stands_in_the_row_and_arms_late() {
        use crate::chrome::{Rect, ADDRESS_H, DIALOG_H, TAB_STRIP_H};
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab_loaded(trusted_page("chat", &["clipboard"]));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.pending_ask(), Some("clipboard"));
        let frame = shell.frame().clone();
        let layout = shell.layout().clone();
        // The page area is where it is without a question; the question
        // covers the row above it and holds both buttons.
        let page = Rect::new(
            0.0,
            TAB_STRIP_H + ADDRESS_H,
            800.0,
            600.0 - TAB_STRIP_H - ADDRESS_H,
        );
        assert_eq!(layout.page, page);
        let dialog = layout.dialog.unwrap();
        assert_eq!(dialog, Rect::new(4.0, TAB_STRIP_H + 2.0, 792.0, DIALOG_H));
        assert!(dialog.bottom() <= page.y, "above the page");
        let (allow, deny) = (layout.allow.unwrap(), layout.deny.unwrap());
        assert!(dialog.contains(allow.x, allow.y) && dialog.contains(deny.x, deny.y));
        // The question's pixels are the shell's, over its own row.
        let dialog_bg = [0xFF, 0xF4, 0xD6, 0xFF];
        assert_eq!(frame.pixel(12, dialog.y as u32 + 4), Some(dialog_bg));
        assert_eq!(
            frame.pixel(400, dialog.y as u32 + 4),
            Some(dialog_bg),
            "opaque: nothing of the row shows through"
        );
        assert_ne!(
            frame.pixel(12, page.y as u32 + 4),
            Some(dialog_bg),
            "the page below is the page's"
        );
        // Over the question, the pointer is on no field.
        shell.pointer_move(allow.x + 5.0, allow.y + 5.0);
        assert_eq!(shell.cursor(), Cursor::Arrow);
        // A click on "Tillåt" right away is ignored and logged...
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(shell.pending_ask(), Some("clipboard"));
        assert_eq!(shell.tab_badges(tab)[1], ("clipboard", false));
        assert!(shell
            .tab_logs(tab)
            .iter()
            .any(|l| l.starts_with("[host info] click on Tillåt ignored")));
        // ...and again just before the arming time; then it counts.
        shell.advance_clock(crate::shell::DIALOG_ARM_MS - shell.now_ms() - 1);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(shell.pending_ask(), Some("clipboard"));
        shell.advance_clock(1);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(shell.pending_ask(), None);
        assert_eq!(shell.tab_badges(tab)[1], ("clipboard", true));
        let _ = shell.frame();
        assert!(shell.layout().dialog.is_none(), "the question is gone");
        assert_eq!(shell.layout().page, page, "and the page did not move");
        // "Neka" counts at once: a fresh question in a fresh tab.
        let other = shell.open_tab_loaded(trusted_page("chat", &["persist_frame"]));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.pending_ask(), Some("persist_frame"));
        let _ = shell.frame();
        let deny = shell.layout().deny.unwrap();
        shell.pointer_move(deny.x + 5.0, deny.y + 5.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(shell.pending_ask(), None);
        assert!(shell.tab_badges(other).contains(&("persist_frame", false)));
        // A page at another authority than its `net` origin has two
        // questions (SPEC-8.2.3). Switching to its tab shows the first
        // afresh: it arms from the switch, not from the load; and the
        // second arms from the moment the first was answered.
        let third = shell.open_tab_loaded(trusted_page_at(
            "chat",
            &["persist_frame"],
            "another.example",
        ));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.pending_ask(), Some("net"));
        shell.advance_clock(crate::shell::DIALOG_ARM_MS);
        shell.switch_tab(true);
        assert_ne!(shell.active_tab(), Some(third));
        assert_eq!(shell.pending_ask(), None, "the other tabs have no question");
        shell.switch_tab(false);
        assert_eq!(shell.active_tab(), Some(third));
        let _ = shell.frame();
        let allow = shell.layout().allow.unwrap();
        shell.pointer_move(allow.x + 5.0, allow.y + 5.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(
            shell.pending_ask(),
            Some("net"),
            "not armed since the switch"
        );
        shell.advance_clock(crate::shell::DIALOG_ARM_MS);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(
            shell.pending_ask(),
            Some("persist_frame"),
            "the next question"
        );
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(shell.pending_ask(), Some("persist_frame"), "not armed yet");
        shell.advance_clock(crate::shell::DIALOG_ARM_MS);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(shell.pending_ask(), None);
        assert!(shell.tab_badges(third).contains(&("net", true)));
        assert!(shell.tab_badges(third).contains(&("persist_frame", true)));
        shell.shutdown();
    }

    /// SPEC-9.1.1, SPEC-9.1.2: every tab is its own OS process, distinct
    /// from the shell's and from each other's; what crosses the boundary
    /// is a display list (bytes of appendix C), rasterized here.
    #[test]
    fn spec_9_1_1_process_isolation() {
        let exe = shell_exe();
        let mut shell = headless_shell(Some(exe), 800.0, 600.0, 1.0).unwrap();
        let a = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let b = shell.open_tab(Some(local("text")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let (pa, pb) = (shell.tab_pid(a).unwrap(), shell.tab_pid(b).unwrap());
        assert_ne!(pa, pb);
        assert_ne!(pa, std::process::id());
        assert_ne!(pb, std::process::id());
        assert_eq!(shell.tab_status(a), "running");
        assert_eq!(shell.tab_status(b), "running");
        assert!(shell.tab_frames(b) >= 1);
        // The frame on screen is this process's rasterization of the
        // text page's list: an opaque page below the chrome, different
        // from the chrome's own pixels.
        let frame = shell.frame().clone();
        let chrome_h = shell.layout().chrome_h as u32;
        assert_eq!(frame.pixel(400, chrome_h + 300).map(|p| p[3]), Some(255));
        assert_ne!(frame.pixel(400, chrome_h + 300), frame.pixel(400, 10));
        // Navigating a running tab starts a fresh process (SPEC-9.5.2:
        // nothing of the old page survives); the old process's end is
        // not mistaken for the new one's.
        shell.navigate_tab(b, local("hello"), true);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(b), "running");
        let pb2 = shell.tab_pid(b).unwrap();
        assert_ne!(pb2, pb);
        assert!(shell.tab_frames(b) >= 1);
        shell.drain();
        assert_eq!(
            shell.tab_status(b),
            "running",
            "a stale Gone changes nothing"
        );
        shell.shutdown();
    }

    /// SPEC-9.2.1, SPEC-8.2.3: a trusted page's requested capabilities
    /// are shown as badges in the address bar, an "ask" capability is a
    /// question the user answers, and any one of them can be revoked (and
    /// re-granted) by itself: the page hears `CAPABILITY` and the chat
    /// page goes offline when `net` is taken away.
    #[test]
    fn spec_9_2_1_capability_ui() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab_loaded(trusted_page("chat", &["clipboard"]));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(
            shell.tab_badges(tab),
            vec![("net", true), ("clipboard", false), ("ime", true)]
        );
        assert_eq!(shell.pending_ask(), Some("clipboard"));
        let _ = shell.frame();
        let layout = shell.layout().clone();
        assert!(layout.allow.is_some() && layout.deny.is_some());
        assert_eq!(
            layout.badges.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            ["net", "clipboard", "ime"]
        );
        // Allow by clicking the button, once the question has been up
        // long enough to be armed (`spec_8_2_3_capability_question_overlays_and_arms_late`).
        let allow = layout.allow.unwrap();
        shell.advance_clock(crate::shell::DIALOG_ARM_MS);
        shell.pointer_move(allow.x + 5.0, allow.y + 5.0);
        shell.pointer_button(button::PRIMARY, true);
        assert_eq!(shell.pending_ask(), None);
        assert_eq!(shell.tab_badges(tab)[1], ("clipboard", true));
        let _ = shell.frame();
        assert!(shell.layout().allow.is_none(), "the question is gone");
        // Revoke net with its badge: the page is told and goes offline.
        let net_badge = shell.layout().badges[0].1;
        shell.pointer_move(net_badge.x + 3.0, net_badge.y + 3.0);
        shell.pointer_button(button::PRIMARY, true);
        assert_eq!(shell.tab_badges(tab)[0], ("net", false));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert!(
            shell
                .tab_semantic(tab)
                .iter()
                .any(|n| n.text.ends_with("· offline")),
            "{:?}",
            shell.tab_semantic(tab)
        );
        // And back.
        shell.toggle_capability(tab, "net");
        assert_eq!(shell.tab_badges(tab)[0], ("net", true));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert!(shell
            .tab_semantic(tab)
            .iter()
            .any(|n| n.text.ends_with("· ansluten")));
        // An untrusted page has no grants and no question (SPEC-7.4.3).
        let local_tab = shell.open_tab(Some(local("chat")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(
            shell.tab_badges(local_tab),
            vec![("net", false), ("ime", false)]
        );
        assert_eq!(shell.pending_ask(), None);
        shell.shutdown();
    }

    /// SPEC-11.3.4: a window draws a page's 3D world without a GPU only
    /// when it is light. Hopp 3D's world at 800 x 600 is charged more than
    /// the window's pixels: the window leaves it out, its chrome says so
    /// from the next frame on, and the tab's log says so once; a headless
    /// shell draws it and says nothing.
    #[test]
    fn spec_11_3_4_the_window_leaves_a_heavy_world_out_and_says_so() {
        let shows = |shell: &mut crate::shell::Shell| {
            vy_dl::decode(&shell.chrome_display_list())
                .unwrap()
                .iter()
                .any(|op| matches!(op, vy_dl::Op::Text { text, .. } if text == crate::chrome::NEEDS_GPU.as_bytes()))
        };
        for window in [false, true] {
            let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
            shell.set_light_layers(window);
            let tab = shell.open_tab(Some(local("hopp3d")));
            settle(&mut shell, 1000, TIMEOUT).unwrap();
            let list = shell.tab_display_list(tab);
            assert_eq!(list.first(), Some(&vy_abi::op::SCENE), "a world");
            shell.frame();
            assert_eq!(shell.needs_redraw(), window, "the marker's frame");
            shell.frame();
            assert!(!shell.needs_redraw());
            assert_eq!(shows(&mut shell), window);
            let said = shell
                .tab_logs(tab)
                .iter()
                .filter(|l| l.contains("SPEC-11.3.4"))
                .count();
            assert_eq!(said, usize::from(window), "{:?}", shell.tab_logs(tab));
            // The window's line on stderr, once.
            use crate::shell::LayerDrawer;
            let drawer = if window {
                LayerDrawer::LeftOut
            } else {
                LayerDrawer::Cpu
            };
            assert_eq!(shell.layer_drawer(), Some(drawer));
            assert_eq!(shell.take_layer_line(), Some(drawer.line()));
            assert_eq!(shell.take_layer_line(), None);
            shell.shutdown();
        }
    }

    /// SPEC-D.4.4: a tab's model reaches the main process through
    /// `ipc::accept_model`: a forged one is refused and said in the tab's
    /// log, a good one lives there until the tab drops it (granskning
    /// 0037, fynd 4).
    #[test]
    fn spec_d_4_4_the_main_process_takes_a_tabs_model_through_accept_model() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let inject = |shell: &mut crate::shell::Shell, m: ToShell| {
            let generation = shell.tab_generation(tab);
            shell.handle(Incoming::Tab(tab, generation, Inbound::Message(m)));
        };
        let model = |index: u16| {
            let mut b = Vec::new();
            b.extend_from_slice(&3u32.to_le_bytes());
            b.extend_from_slice(&3u32.to_le_bytes());
            for p in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
                for v in p.iter().chain(&[0.0, 0.0, -1.0, 0.0, 0.0]) {
                    b.extend_from_slice(&v.to_le_bytes());
                }
                b.extend_from_slice(&[0x6E, 0xD3, 0xA8, 0]);
            }
            for i in [0, 1, index] {
                b.extend_from_slice(&i.to_le_bytes());
            }
            b
        };
        inject(
            &mut shell,
            ToShell::Model {
                id: 1,
                bytes: model(3),
            },
        );
        assert!(shell.tab_models(tab).is_empty());
        assert!(
            shell
                .tab_logs(tab)
                .iter()
                .any(|l| l.contains("model 1 from the tab refused")),
            "{:?}",
            shell.tab_logs(tab)
        );
        inject(
            &mut shell,
            ToShell::Model {
                id: 1,
                bytes: model(2),
            },
        );
        assert_eq!(shell.tab_models(tab), vec![1]);
        inject(&mut shell, ToShell::ModelDrop { id: 1 });
        assert!(shell.tab_models(tab).is_empty());
        shell.shutdown();
    }

    /// SPEC-5.2.8, SPEC-5.3.1, SPEC-9.3.1, SPEC-2.1.4: the main process
    /// decides a page's requests itself, since the tab process runs page
    /// code. A tab without `net` gets `E_DENIED`, one with `net` gets
    /// `E_ORIGIN` outside the manifest's origins, and neither reaches the
    /// loader; a request to a named origin does. A clipboard from a tab
    /// without `clipboard` is ignored, and storage from a tab without
    /// `storage` is not saved.
    #[test]
    fn spec_5_2_8_main_process_gates_page_requests() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let plain = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_badges(plain), vec![]);
        let inject = |shell: &mut crate::shell::Shell, tab, m: ToShell| {
            let generation = shell.tab_generation(tab);
            shell.handle(Incoming::Tab(tab, generation, Inbound::Message(m)));
        };
        // Anything the loader answers within `wait` (the inbox otherwise
        // only sees tab messages, which are handled on the way).
        let loader_answer =
            |shell: &mut crate::shell::Shell, wait: Duration| -> Option<(u32, i32, i32)> {
                let deadline = Instant::now() + wait;
                while Instant::now() < deadline {
                    match shell.inbox().recv_timeout(Duration::from_millis(20)) {
                        Ok(Incoming::Load(crate::page::Done::Request {
                            tab, id, status, ..
                        })) => return Some((tab, id, status)),
                        Ok(other) => shell.handle(other),
                        Err(_) => {}
                    }
                }
                None
            };
        let request = |url: &str| ToShell::FetchRequest {
            id: 7,
            method: vy_abi::method::GET,
            url: url.into(),
            body: Vec::new(),
        };
        inject(&mut shell, plain, request("https://127.0.0.1:1/anything"));
        assert!(
            shell
                .tab_logs(plain)
                .iter()
                .any(|l| l.contains("fetch 7: E_DENIED")),
            "{:?}",
            shell.tab_logs(plain)
        );
        assert_eq!(loader_answer(&mut shell, Duration::from_millis(300)), None);

        // A trusted page whose manifest names a loopback origin as its own.
        let tab = shell.open_tab_loaded(trusted_page("chat", &["net=https://127.0.0.1:1"]));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_badges(tab), vec![("net", true), ("ime", true)]);
        inject(&mut shell, tab, request("https://127.0.0.2:1/elsewhere"));
        assert!(shell
            .tab_logs(tab)
            .iter()
            .any(|l| l.contains("fetch 7: E_ORIGIN")));
        inject(&mut shell, tab, request("https://127.0.0.1:1@127.0.0.2:1/"));
        assert_eq!(
            shell
                .tab_logs(tab)
                .iter()
                .filter(|l| l.contains("E_ORIGIN"))
                .count(),
            2,
            "userinfo does not smuggle another host past the gate"
        );
        assert_eq!(loader_answer(&mut shell, Duration::from_millis(300)), None);
        inject(&mut shell, tab, request("https://127.0.0.1:1/api"));
        assert_eq!(
            loader_answer(&mut shell, Duration::from_secs(10)).map(|(t, id, _)| (t, id)),
            Some((tab, 7)),
            "a named origin reaches the loader (and port 1 refuses it)"
        );
        // Revoked, the same request is refused again.
        shell.toggle_capability(tab, "net");
        inject(&mut shell, tab, request("https://127.0.0.1:1/api"));
        assert!(shell
            .tab_logs(tab)
            .iter()
            .any(|l| l.contains("fetch 7: E_DENIED")));

        // A tab's `navigate` is `vy://` or `https://` (SPEC-5.2.10); a
        // path names a local file, which only the address bar opens.
        let generation = shell.tab_generation(plain);
        inject(
            &mut shell,
            plain,
            ToShell::Navigate {
                url: module_path("text").to_string_lossy().into_owned(),
                replace: false,
            },
        );
        assert_eq!(
            shell.tab_generation(plain),
            generation,
            "nothing was loaded"
        );
        assert!(shell
            .tab_logs(plain)
            .iter()
            .any(|l| l.starts_with("[host] navigate refused: ")));
        inject(
            &mut shell,
            plain,
            ToShell::Navigate {
                url: "http://x.example/".into(),
                replace: false,
            },
        );
        assert_eq!(shell.tab_generation(plain), generation);
        assert_eq!(shell.external_opens(), &[] as &[String]);

        // Clipboard and storage follow their grants.
        inject(
            &mut shell,
            plain,
            ToShell::Clipboard(b"not granted".to_vec()),
        );
        assert_eq!(shell.clipboard_text(), None);
        inject(
            &mut shell,
            plain,
            ToShell::Storage(vec![(b"k".to_vec(), b"v".to_vec())]),
        );
        assert!(shell
            .tab_logs(plain)
            .iter()
            .any(|l| l.contains("storage of 2 bytes not saved")));
        let clip = shell.open_tab_loaded(trusted_page("chat", &["clipboard"]));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.answer_ask(true);
        assert_eq!(shell.tab_badges(clip)[1], ("clipboard", true));
        inject(&mut shell, clip, ToShell::Clipboard(b"granted".to_vec()));
        assert_eq!(shell.clipboard_text().as_deref(), Some("granted"));
        shell.shutdown();
    }

    /// SPEC-5.2.12, SPEC-8.2.4, SPEC-5.1.6: the clipboard is the system's
    /// (memory here). Ctrl+V with focus in the page delivers its text to
    /// the page as `TEXT_INPUT`, as if typed, with `\n` line endings, and
    /// the form page's focused field takes it; Ctrl+V, Ctrl+C and Ctrl+X in
    /// the address bar paste, copy and cut through the same clipboard.
    /// Ctrl+C or Ctrl+X in the page is a copy gesture: the page's
    /// `clipboard_write` while handling that key succeeds without the
    /// capability and lands on the clipboard, once per gesture; a write on
    /// any other key is refused by the tab's runtime, and a second write
    /// the tab claims for the same gesture is refused by the shell.
    #[test]
    fn spec_5_2_12_clipboard_copy_paste_through_the_shell() {
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let form = shell.open_tab(Some(local("form")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(form), "running");
        // Tab to the name field, paste: the field holds the text, nothing
        // stripped. It is a one-line `ui::TextBox` (m5/sdk), which turns the
        // line break into a space; the shell's own normalisation of line
        // endings is `clipboard::tests` (`normalize_line_endings`).
        shell.key(key::TAB, true, 0, false);
        shell.key(key::TAB, false, 0, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.set_clipboard_text("Anna\r\nLind ");
        assert!(
            shell.key(hid::V, true, CTRL, false),
            "consumed by the shell"
        );
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let name_field = |shell: &crate::shell::Shell| {
            shell
                .tab_semantic(form)
                .into_iter()
                .find(|n| n.id == -10)
                .map(|n| n.text)
        };
        assert_eq!(name_field(&shell).as_deref(), Some("Anna Lind "));
        // An empty clipboard pastes nothing.
        shell.set_clipboard_text("");
        shell.key(hid::V, true, CTRL, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(name_field(&shell).as_deref(), Some("Anna Lind "));
        // The address bar: paste replaces the selection, copy and cut
        // write the clipboard.
        shell.set_clipboard_text("vy://docs.example/rapport");
        shell.key(hid::L, true, CTRL, false);
        shell.key(hid::V, true, CTRL, false);
        assert_eq!(shell.address().text(), "vy://docs.example/rapport");
        shell.key(hid::A, true, CTRL, false);
        shell.key(hid::C, true, CTRL, false);
        assert_eq!(
            shell.clipboard_text().as_deref(),
            Some("vy://docs.example/rapport")
        );
        shell.set_clipboard_text("other");
        shell.key(hid::X, true, CTRL, false);
        assert_eq!(shell.address().text(), "", "cut");
        assert_eq!(
            shell.clipboard_text().as_deref(),
            Some("vy://docs.example/rapport")
        );
        // A whole document pasted into the address bar is cut short.
        shell.set_clipboard_text(&"x".repeat(100_000));
        shell.key(hid::V, true, CTRL, false);
        assert_eq!(
            shell.address().text().len(),
            crate::clipboard::MAX_ADDRESS_PASTE_BYTES
        );
        shell.key(key::ESCAPE, true, 0, false);
        assert!(!shell.address().focused());

        // A page that writes the clipboard on every key it gets.
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "clipboard_write" (func $cw (param i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 16) "kopia")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const 5))
                        (then (drop (call $cw (i32.const 16) (i32.const 5)))))
                    i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let dir = std::env::temp_dir().join(format!("vy-clip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("copier.wasm");
        std::fs::write(&path, &wasm).unwrap();
        let copier = shell.open_tab(Some(Source::File { path, draft: None }));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(copier), "running");
        assert_eq!(shell.tab_badges(copier), vec![], "no capabilities at all");
        // A plain key: the write is refused in the tab, the clipboard stays.
        shell.set_clipboard_text("before");
        shell.key(0x05, true, 0, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.drain();
        assert_eq!(shell.clipboard_text().as_deref(), Some("before"));
        assert!(shell
            .tab_logs(copier)
            .iter()
            .any(|l| l.contains("clipboard_write: E_DENIED")));
        // Ctrl+C: a copy gesture; the page's write reaches the clipboard.
        assert!(
            !shell.key(hid::C, true, CTRL, false),
            "the key went to the page"
        );
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.drain();
        assert_eq!(shell.clipboard_text().as_deref(), Some("kopia"));
        // The same again with Ctrl+X, after the clipboard changed elsewhere.
        shell.set_clipboard_text("elsewhere");
        shell.key(hid::X, true, CTRL, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.drain();
        assert_eq!(shell.clipboard_text().as_deref(), Some("kopia"));
        // One write per gesture: a second `Clipboard` the tab claims for
        // the same gesture is refused by the shell and logged.
        shell.set_clipboard_text("elsewhere");
        let generation = shell.tab_generation(copier);
        shell.handle(Incoming::Tab(
            copier,
            generation,
            Inbound::Message(ToShell::Clipboard(b"forged".to_vec())),
        ));
        assert_eq!(shell.clipboard_text().as_deref(), Some("elsewhere"));
        assert!(shell
            .tab_logs(copier)
            .iter()
            .any(|l| l.starts_with("[host] clipboard ignored")));
        // And a gesture is not a grant for long: after a second, nothing.
        shell.key(hid::C, true, CTRL, false);
        shell.advance_clock(crate::shell::GESTURE_WINDOW_MS + 1);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.drain();
        assert_eq!(shell.clipboard_text().as_deref(), Some("elsewhere"));
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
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
        use crate::shell::hid;
        use vy_abi::modifier::{CTRL, SHIFT};
        let dir = std::env::temp_dir().join(format!("vy-lock-keys-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let first = shell.open_tab(Some(quiet_page(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let tab = shell.open_tab(Some(key_logging_page(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let pump = |shell: &mut crate::shell::Shell| {
            for _ in 0..3 {
                settle(shell, 1, TIMEOUT).unwrap();
                shell.drain();
            }
        };
        let heard = |shell: &mut crate::shell::Shell| -> Vec<String> {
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
        let logged = |shell: &crate::shell::Shell, what: &str| {
            shell
                .tab_logs(tab)
                .iter()
                .filter(|l| l.contains(what))
                .count()
        };
        // A request goes to the main process and its answer back to the
        // page, whose log comes back after: a few rounds.
        let pump = |shell: &mut crate::shell::Shell| {
            for _ in 0..3 {
                settle(shell, 1, TIMEOUT).unwrap();
                shell.drain();
            }
        };
        let page = shell.layout().page;
        let click = |shell: &mut crate::shell::Shell| {
            shell.pointer_move(page.x + 40.0, page.y + 40.0);
            shell.pointer_button(button::PRIMARY, true);
            shell.pointer_button(button::PRIMARY, false);
            pump(shell);
        };
        let forge = |shell: &mut crate::shell::Shell| {
            let generation = shell.tab_generation(tab);
            shell.handle(Incoming::Tab(
                tab,
                generation,
                Inbound::Message(ToShell::PointerLock(true)),
            ));
            pump(shell);
        };

        // The window holds the pointer, and says so.
        let held = |shell: &mut crate::shell::Shell| {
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
        shell.key(crate::shell::hid::W, true, 0, false);
        shell.key(key::ESCAPE, true, 0, false);
        shell.key(key::ESCAPE, false, 0, false);
        shell.key(crate::shell::hid::W, false, 0, false);
        pump(&mut shell);
        assert_eq!(logged(&shell, "lock 0 1"), 2);
        forge(&mut shell);
        assert!(!shell.pointer_locked(), "W's release is no press");

        // A lost focus lets go, and an unfocused window gives none; the
        // keys the window lets up as it loses focus are no presses.
        click(&mut shell);
        held(&mut shell);
        assert!(shell.pointer_locked());
        shell.key(crate::shell::hid::W, true, 0, false);
        shell.set_focused(false);
        shell.key(crate::shell::hid::W, false, 0, false);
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
        shell.advance_clock(crate::shell::GESTURE_WINDOW_MS + 1);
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        use vy_runtime::Sound;
        let dir = std::env::temp_dir().join(format!("vy-sound-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(quiet_page(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let ask = |shell: &mut crate::shell::Shell, tab, sound: Sound| {
            let generation = shell.tab_generation(tab);
            shell.handle(Incoming::Tab(
                tab,
                generation,
                Inbound::Message(ToShell::Sound(sound)),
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

    /// What tab `tab`'s process, as it was at `generation`, asks of sound.
    fn ask_sound(
        shell: &mut crate::shell::Shell,
        tab: u32,
        generation: u64,
        sound: vy_runtime::Sound,
    ) {
        shell.handle(Incoming::Tab(
            tab,
            generation,
            Inbound::Message(ToShell::Sound(sound)),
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
    fn press_in_the_page(shell: &mut crate::shell::Shell) {
        let page = shell.layout().page;
        shell.pointer_move(page.x + 40.0, page.y + 40.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
    }

    fn sounds_not_taken(shell: &crate::shell::Shell, tab: u32) -> usize {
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        let dir = std::env::temp_dir().join(format!("vy-sound-ends-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(quiet_page(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let now = |shell: &crate::shell::Shell| shell.tab_generation(tab);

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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        let dir = std::env::temp_dir().join(format!("vy-sound-lock-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(locking_page(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let pump = |shell: &mut crate::shell::Shell| {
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

    /// SPEC-F.2.9 (granskning 0051, U4): a play that is not taken for
    /// want of a press is said in the tab's log each time, since an
    /// honest page never asks for one (its runtime answers `E_GESTURE`
    /// first). The replay of a recording is the exception: its presses
    /// come from the file and not from the shell, so every play of it is
    /// one the shell did not see a press for. It plays unheard, and its
    /// log is told so once and keeps the rest of what it holds.
    #[test]
    fn spec_f_2_9_a_replay_is_told_once_that_its_plays_are_not_taken() {
        let dir = std::env::temp_dir().join(format!("vy-sound-replay-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(quiet_page(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let generation = shell.tab_generation(tab);
        ask_sound(&mut shell, tab, generation, a_sound(1, 2.0));
        let told = |shell: &crate::shell::Shell| {
            shell
                .tab_logs(tab)
                .iter()
                .filter(|l| l.contains("a play was not taken"))
                .count()
        };
        for _ in 0..3 {
            ask_sound(&mut shell, tab, generation, a_play(1));
        }
        assert!(!shell.tab_sounds(tab));
        assert_eq!(told(&shell), 3, "a page: each time");
        shell.as_replay(tab);
        for _ in 0..200 {
            ask_sound(&mut shell, tab, generation, a_play(1));
        }
        assert!(!shell.tab_sounds(tab), "a replay plays unheard");
        assert_eq!(told(&shell), 4, "a replay: once");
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        let dir = std::env::temp_dir().join(format!("vy-sound-press-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(quiet_page(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let page = shell.layout().page;
        let heard = |shell: &mut crate::shell::Shell, why: &str, want: bool| {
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        let dir = std::env::temp_dir().join(format!("vy-sound-cut-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(quiet_page(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        // A page that sounds, in the tab: pressed in, a sound, a play.
        let sounding = |shell: &mut crate::shell::Shell| {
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
    fn locked_for_the_key_logger(dir: &Path) -> (crate::shell::Shell, u32, u32) {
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
    fn lock_with_a_click(shell: &mut crate::shell::Shell) {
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
    fn keys_heard(shell: &mut crate::shell::Shell, tab: u32) -> Vec<String> {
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
        use crate::shell::hid;
        use vy_abi::modifier::{ALT, CTRL};
        let dir = std::env::temp_dir().join(format!("vy-lock-ctrl-{}", std::process::id()));
        let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
        shell.set_clipboard_text("kept");
        let zoom = shell.zoom();
        let mut want = Vec::new();
        let mut press = |shell: &mut crate::shell::Shell, code: i32, mods: i32, up: i32| {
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
        use crate::shell::hid;
        use vy_abi::modifier::{ALT, CTRL};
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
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
    /// [`crate::shell::CLOSE_AGAIN_MS`] of the first. The first says so in
    /// the address field, where the page cannot draw, and the words go
    /// when the time is out; a press after that asks again. A game that
    /// lost the lock without its player noticing is not closed under
    /// fingers on Ctrl, D and W, and with the last tab the whole client.
    /// A tab whose page never held the lock closes at once, as ever, and
    /// so does one with Cmd+W; a page loaded anew in the tab has not held
    /// it.
    #[test]
    fn spec_11_3_7_ctrl_w_twice_closes_a_tab_whose_page_held_the_lock() {
        use crate::chrome::CLOSE_AGAIN;
        use crate::shell::{hid, CLOSE_AGAIN_MS};
        use vy_abi::modifier::{CTRL, META};
        let dir = std::env::temp_dir().join(format!("vy-close-again-{}", std::process::id()));
        let (mut shell, first, tab) = locked_for_the_key_logger(&dir);
        // The lock is let go, as by the game's own menu or a moment
        // without the window's focus.
        shell.set_focused(false);
        shell.set_focused(true);
        assert!(!shell.pointer_locked());
        let w = |shell: &mut crate::shell::Shell, mods: i32| {
            let consumed = shell.key(hid::W, true, mods, false);
            shell.key(hid::W, false, mods, false);
            consumed
        };
        let marked = |shell: &mut crate::shell::Shell| {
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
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
        use crate::shell::hid;
        use vy_abi::modifier::META;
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

    /// SPEC-8.2.4, SPEC-5.1.6, SPEC-5.2.12 (granskning 0006:2): pasting
    /// with Ctrl+V is the user's input and reaches the page as `TEXT_INPUT`
    /// even in restricted mode, with no capability at all; the page still
    /// cannot read the clipboard itself without `clipboard`, not even right
    /// after the paste, with a key press as its gesture.
    #[test]
    fn spec_8_2_4_paste_is_user_input_even_restricted() {
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        // Logs the text of every TEXT_INPUT; tries `clipboard_read` on
        // every KEY_DOWN.
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
                (import "vy" "clipboard_read" (func $read (param i32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const 7))
                        (then (drop (call $log (i32.const 1) (local.get 1) (local.get 2)))))
                    (if (i32.eq (local.get 0) (i32.const 5))
                        (then (drop (call $read (i32.const 8192) (i32.const 4096)))))
                    i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 4096))"#,
        )
        .unwrap();
        let dir = std::env::temp_dir().join(format!("vy-paste-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("paste.wasm");
        std::fs::write(&path, &wasm).unwrap();
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(Source::File { path, draft: None }));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert!(texts(&shell.chrome_display_list()).contains(&"begränsat läge".to_string()));
        assert_eq!(shell.tab_badges(tab), vec![], "no capabilities at all");
        shell.set_clipboard_text("klistrat in");
        assert!(
            shell.key(hid::V, true, CTRL, false),
            "consumed by the shell"
        );
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.drain();
        let logs = shell.tab_logs(tab);
        assert!(
            logs.contains(&"[module info] klistrat in".to_string()),
            "{logs:?}"
        );
        assert!(
            !logs.iter().any(|l| l.contains("clipboard_read")),
            "Ctrl+V itself never reaches the page as a key: {logs:?}"
        );
        shell.key(0x04, true, 0, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.drain();
        assert!(
            shell
                .tab_logs(tab)
                .iter()
                .any(|l| l.contains("clipboard_read: E_DENIED")),
            "{:?}",
            shell.tab_logs(tab)
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-5.2.9, SPEC-5.1.5, SPEC-9.5.1: what a page put in its storage
    /// is saved when the tab's process is let go of, not only when the tab
    /// is hidden: on a reload (F5) and a navigation in the same tab, whose
    /// answer arrives under the old generation, and on Ctrl+W, after which
    /// the tab is gone, as well as when the window closes. The tab runs in
    /// the in-process transport; the shell persists as in a window (not
    /// headless), to a scratch data directory.
    #[test]
    fn spec_5_2_9_storage_saved_on_reload_and_close() {
        use crate::clipboard::MemoryClipboard;
        use crate::external::RecordingOpener;
        use crate::shell::{Config, Shell, Waker};
        // On every key: `state_put("k", [keycode])`.
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 16) "k")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const 5))
                        (then
                            (i32.store8 (i32.const 32) (local.get 1))
                            (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))
                    i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let data = std::env::temp_dir().join(format!("vy-storage-flush-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let origin = "vy://store.example";
        let page = LoadedPage {
            display: format!("{origin}/"),
            origin: Some(origin.into()),
            manifest: None,
            sha256: vy_runtime::sha256(&wasm),
            wasm,
            resources: Vec::new(),
            trusted: true,
            restriction: None,
            unconfirmed: None,
            verdicts: vec![("storage", vy_manifest::Grant::Auto)],
            is_localhost: false,
            net_class: vy_proto::NetClass::Public,
        };
        let mut shell = Shell::new(
            Config {
                exe: None,
                data_dir: data.clone(),
                headless: false,
                opener: Box::new(RecordingOpener::default()),
                clipboard: Box::new(MemoryClipboard::new()),
                waker: Waker::none(),
                code_cache: None,
            },
            800.0,
            600.0,
            1.0,
        )
        .unwrap();
        let saved = || crate::storage::load(&data.join("storage"), origin);
        let key = |shell: &mut Shell, code: i32| {
            shell.key(code, true, 0, false);
            shell.key(code, false, 0, false);
        };
        // Letting a process go does not wait for it: its answer is handled
        // when it comes, so wait until every process let go of has ended.
        let let_go = |shell: &mut Shell| {
            let deadline = Instant::now() + TIMEOUT;
            while shell.retiring() > 0 {
                assert!(Instant::now() < deadline, "a process let go of never ended");
                if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
                    shell.handle(m);
                }
            }
            shell.drain();
        };
        // F5: the old process's answer comes under the old generation.
        let tab = shell.open_tab_loaded(page.clone());
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(shell.tab_badges(tab), vec![("storage", true)]);
        key(&mut shell, 0x04);
        assert!(saved().is_empty(), "nothing saved before the shell asks");
        shell.reload();
        let_go(&mut shell);
        assert_eq!(saved(), vec![(b"k".to_vec(), vec![0x04])], "saved on F5");
        // A navigation in the same tab: the same.
        let tab = shell.open_tab_loaded(page.clone());
        settle(&mut shell, 1, TIMEOUT).unwrap();
        key(&mut shell, 0x05);
        shell.navigate_tab(
            tab,
            Source::File {
                path: PathBuf::from("no-such-page.wasm"),
                draft: None,
            },
            true,
        );
        let_go(&mut shell);
        assert_eq!(
            saved(),
            vec![(b"k".to_vec(), vec![0x05])],
            "saved on navigation"
        );
        // Ctrl+W: the tab is gone when its answer is handled.
        shell.open_tab_loaded(page.clone());
        settle(&mut shell, 1, TIMEOUT).unwrap();
        key(&mut shell, 0x06);
        shell.key(crate::shell::hid::W, true, vy_abi::modifier::CTRL, false);
        let_go(&mut shell);
        assert_eq!(
            saved(),
            vec![(b"k".to_vec(), vec![0x06])],
            "saved on Ctrl+W"
        );
        // The window closing, with the tab still open.
        shell.open_tab_loaded(page);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        key(&mut shell, 0x07);
        shell.shutdown();
        assert_eq!(saved(), vec![(b"k".to_vec(), vec![0x07])], "saved on close");
        let _ = std::fs::remove_dir_all(&data);
    }

    /// SPEC-9.5.4: what a page stores is on disk about a second after the
    /// shell let its code run, with the tab neither hidden, reloaded nor
    /// closed, so a client that is ended abruptly keeps it. The shell asks
    /// only a tab it sent something to: once the page rests, nothing is
    /// due. A snapshot that arrives after its process was let go of is
    /// saved without standing in for the process's last word: the answer
    /// to the shutdown, made after `vy_suspend`, is still waited for and
    /// is what stays. Headless, where nothing is persisted, nothing is
    /// asked. The tab runs in the in-process transport; the shell
    /// persists as in a window, to a scratch data directory.
    #[test]
    fn spec_9_5_4_storage_is_saved_while_the_page_runs() {
        use crate::clipboard::MemoryClipboard;
        use crate::external::RecordingOpener;
        use crate::shell::{Config, Shell, Waker, STORAGE_SAVE_MS};
        // On every key down: `state_put("k", [keycode])`, except key 0x20,
        // which puts a megabyte less a byte under "b" (with its key, the
        // megabyte a page has without the user being asked); `vy_suspend`
        // puts the last keycode under "s".
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 18)
                (data (i32.const 16) "k")
                (data (i32.const 20) "s")
                (data (i32.const 24) "b")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const 5))
                        (then
                            (if (i32.eq (local.get 1) (i32.const 0x20))
                                (then
                                    (drop (call $put (i32.const 24) (i32.const 1) (i32.const 65536) (i32.const 1048575))))
                                (else
                                    (i32.store8 (i32.const 32) (local.get 1))
                                    (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))))
                    i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32)
                    (drop (call $put (i32.const 20) (i32.const 1) (i32.const 32) (i32.const 1)))
                    i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let data = std::env::temp_dir().join(format!("vy-storage-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let origin = "vy://live.example";
        let page = LoadedPage {
            display: format!("{origin}/"),
            origin: Some(origin.into()),
            manifest: None,
            sha256: vy_runtime::sha256(&wasm),
            wasm,
            resources: Vec::new(),
            trusted: true,
            restriction: None,
            unconfirmed: None,
            verdicts: vec![("storage", vy_manifest::Grant::Auto)],
            is_localhost: false,
            net_class: vy_proto::NetClass::Public,
        };
        let config = |headless: bool| Config {
            exe: None,
            data_dir: data.clone(),
            headless,
            opener: Box::new(RecordingOpener::default()),
            clipboard: Box::new(MemoryClipboard::new()),
            waker: Waker::none(),
            code_cache: None,
        };
        // What a client ended in the middle of a save left behind is
        // gone when the next one starts (granskning 0017:6).
        let left = data.join("storage").join("left.tmp4711");
        std::fs::create_dir_all(data.join("storage")).unwrap();
        std::fs::write(&left, b"half").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&left)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(3600))
            .unwrap();
        let mut shell = Shell::new(config(false), 800.0, 600.0, 1.0).unwrap();
        assert!(!left.exists(), "swept at start");
        let saved = || crate::storage::load(&data.join("storage"), origin);
        let key = |shell: &mut Shell, code: i32| {
            shell.key(code, true, 0, false);
            shell.key(code, false, 0, false);
        };
        // What the window's loop does between events: ask what is due and
        // handle what came, until `done`.
        let run_until = |shell: &mut Shell, done: &dyn Fn(&Shell) -> bool, what: &str| {
            let deadline = Instant::now() + TIMEOUT;
            loop {
                shell.poll();
                if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
                    shell.handle(m);
                }
                if done(shell) {
                    return;
                }
                assert!(Instant::now() < deadline, "{what}");
            }
        };
        let put_k = |code: u8| (b"k".to_vec(), vec![code]);
        let put_s = |code: u8| (b"s".to_vec(), vec![code]);

        let tab = shell.open_tab_loaded(page.clone());
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_badges(tab), vec![("storage", true)]);
        // The ask the load itself caused is answered "unchanged", which
        // is what lets the tab be asked again (granskning 0017:V2): were
        // that answer lost, nothing below would ever reach the disk.
        run_until(
            &mut shell,
            &|s| s.poll_in().is_some(),
            "the load is not asked about",
        );
        std::thread::sleep(Duration::from_millis(STORAGE_SAVE_MS as u64 + 50));
        run_until(&mut shell, &|s| s.poll_in().is_none(), "asks never end");
        assert!(saved().is_empty(), "nothing stored, nothing saved");
        // A change, and then only the clock: the value reaches the disk.
        let asked = Instant::now();
        key(&mut shell, 0x04);
        assert!(saved().is_empty(), "nothing saved before the shell asks");
        run_until(&mut shell, &|_| saved() == vec![put_k(0x04)], "never saved");
        assert!(
            asked.elapsed() >= Duration::from_millis(STORAGE_SAVE_MS as u64 / 2),
            "saved by the ask, which comes after a wait"
        );
        // `vy_suspend` was not called for it (SPEC-5.1.5): no "s".
        assert_eq!(saved(), vec![put_k(0x04)]);
        // The page rests: after the asks its own messages caused, nothing
        // is due, and the loop would sleep.
        run_until(&mut shell, &|s| s.poll_in().is_none(), "asks never end");
        std::thread::sleep(Duration::from_millis(50));
        shell.poll();
        shell.drain();
        assert!(shell.poll_in().is_none(), "a resting page is not asked");
        // A snapshot nobody asked for is not written: the pace of these
        // writes is the shell's, not a tab process's.
        let generation = shell.tab_generation(tab);
        shell.handle(Incoming::Tab(
            tab,
            generation,
            Inbound::Message(ToShell::StorageSnapshot(vec![(
                b"unasked".to_vec(),
                b"x".to_vec(),
            )])),
        ));
        assert_eq!(saved(), vec![put_k(0x04)]);
        assert!(shell
            .tab_logs(tab)
            .iter()
            .any(|l| l.contains("storage snapshot not saved: none was asked for")));
        // The wait before an ask is a second, and a second more for every
        // megabyte the last answer held: a megabyte a second at most.
        assert_eq!(crate::shell::storage_save_delay_ms(0), STORAGE_SAVE_MS);
        assert_eq!(
            crate::shell::storage_save_delay_ms((1 << 20) - 1),
            STORAGE_SAVE_MS
        );
        assert_eq!(
            crate::shell::storage_save_delay_ms(1 << 20),
            2 * STORAGE_SAVE_MS
        );
        assert_eq!(
            crate::shell::storage_save_delay_ms(16 << 20),
            17 * STORAGE_SAVE_MS
        );
        // A second change is saved the same way.
        key(&mut shell, 0x05);
        assert!(shell.poll_in().is_none(), "armed by the loop, not the key");
        shell.poll();
        assert!(
            shell
                .poll_in()
                .is_some_and(|d| d <= Duration::from_millis(STORAGE_SAVE_MS as u64)),
            "due within a second of the key"
        );
        run_until(&mut shell, &|_| saved() == vec![put_k(0x05)], "never saved");
        // Two changes with the tab's answers unread in between, as when a
        // tab lags behind the shell: one ask is open at a time, the second
        // goes out when the first is answered, and the later change
        // reaches the disk (granskning 0017:U1: with two asks open the
        // second answer was taken for one nobody asked for).
        let wait = Duration::from_millis(STORAGE_SAVE_MS as u64 + 50);
        key(&mut shell, 0x08);
        shell.poll();
        std::thread::sleep(wait);
        shell.poll();
        key(&mut shell, 0x09);
        shell.poll();
        std::thread::sleep(wait);
        shell.poll();
        assert!(
            shell.poll_in().is_none(),
            "an ask that is due waits for the open one, without the loop spinning"
        );
        run_until(
            &mut shell,
            &|_| saved() == vec![put_k(0x09)],
            "the later change was never saved",
        );
        // An ask whose answer arrives after the process was let go of:
        // the snapshot is saved, and the shutdown's answer after it is
        // still the one that stays.
        run_until(&mut shell, &|s| s.poll_in().is_none(), "asks never end");
        key(&mut shell, 0x06);
        shell.poll();
        std::thread::sleep(wait);
        shell.poll();
        std::thread::sleep(Duration::from_millis(100));
        shell.reload();
        // One message at a time, looking at the disk after each: the
        // snapshot and the last word may both be waiting when the process
        // has ended (granskning 0017:V1).
        let mut snapshot_saved = saved() == vec![put_k(0x06)];
        let deadline = Instant::now() + TIMEOUT;
        loop {
            match shell.inbox().recv_timeout(Duration::from_millis(50)) {
                Ok(m) => {
                    shell.handle(m);
                    snapshot_saved |= saved() == vec![put_k(0x06)];
                }
                Err(_) if shell.retiring() == 0 => break,
                Err(_) => assert!(Instant::now() < deadline, "a process let go of never ended"),
            }
        }
        assert!(
            snapshot_saved,
            "the snapshot asked for before the process was let go of was saved"
        );
        assert_eq!(
            saved(),
            vec![put_k(0x06), put_s(0x06)],
            "the shutdown's answer, not the snapshot before it"
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&data);

        // A page that stores in `vy_init`, in a tab that is in the
        // background when its load is answered and so is never ticked:
        // the load itself counts as something sent (granskning 0017:1).
        std::fs::create_dir_all(&data).unwrap();
        let stores_at_start = wat::parse_str(
            r#"(module
                (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 16) "i")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                    (drop (call $put (i32.const 16) (i32.const 1) (i32.const 16) (i32.const 1)))
                    i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let visits = "vy://visits.example";
        let mut counted = page.clone();
        counted.display = format!("{visits}/");
        counted.origin = Some(visits.into());
        counted.sha256 = vy_runtime::sha256(&stores_at_start);
        counted.wasm = stores_at_start;
        let mut shell = Shell::new(config(false), 800.0, 600.0, 1.0).unwrap();
        let behind = shell.open_tab_loaded(counted);
        let front = shell.open_tab_loaded(page.clone());
        assert_eq!(shell.active_tab(), Some(front));
        let stored_at_start = || crate::storage::load(&data.join("storage"), visits);
        run_until(
            &mut shell,
            &|_| stored_at_start() == vec![(b"i".to_vec(), b"i".to_vec())],
            "what vy_init stored in a background tab is never saved",
        );
        assert_eq!(shell.tab_frames(behind), 0, "it was never ticked");
        // A megabyte saved: the next ask waits two seconds, not one
        // (granskning 0017:2, `storage_save_delay_ms`).
        key(&mut shell, 0x20);
        run_until(
            &mut shell,
            &|_| {
                saved()
                    .iter()
                    .map(|(k, v)| k.len() + v.len())
                    .sum::<usize>()
                    == 1 << 20
            },
            "the megabyte was never saved",
        );
        run_until(&mut shell, &|s| s.poll_in().is_none(), "asks never end");
        key(&mut shell, 0x21);
        shell.poll();
        let due = shell.poll_in().expect("an ask is due");
        assert!(
            due > Duration::from_millis(STORAGE_SAVE_MS as u64)
                && due <= Duration::from_millis(2 * STORAGE_SAVE_MS as u64),
            "{due:?}"
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&data);

        // Headless nothing is persisted, so nothing is asked.
        let mut shell = Shell::new(config(true), 800.0, 600.0, 1.0).unwrap();
        shell.open_tab_loaded(page);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        key(&mut shell, 0x07);
        shell.poll();
        assert!(shell.poll_in().is_none());
        shell.shutdown();
    }

    /// A page as a signed package on a loopback server of its own, with
    /// its key at `/.well-known/vy-key`: fetched, it is trusted (loopback
    /// needs no DNS record, SPEC-7.4.5), so it gets the `storage` it asks
    /// for, and it can be loaded again. Returns its address and origin.
    fn signed_site(wasm: Vec<u8>, name: &str) -> (String, String) {
        use std::io::{BufRead, BufReader, Write};
        let draft = Draft::from_json(&format!(
            r##"{{"abi": "1.0", "name": "{name}", "summary": "En testsida som sparar.",
                "lang": "sv", "memory_max": 16, "published": "2026-11-13",
                "capabilities": {{"storage": {{"quota_kb": 64}}}},
                "fallback": "# {name}\n\nReservtexten."}}"##
        ))
        .unwrap();
        let key = SigningKey::from_seed(&[11; 32]);
        let mut manifest = draft.finish(&wasm, &[]);
        manifest.sign(&key);
        let package = vy_manifest::Package {
            manifest,
            module: wasm,
            resources: Vec::new(),
        }
        .pack()
        .unwrap();
        let key_file = vy_manifest::key_file(&[key.public()]);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(stream);
                let mut first = String::new();
                let _ = reader.read_line(&mut first);
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                }
                let path = first.split(' ').nth(1).unwrap_or("").to_string();
                let (status, media, body) = match path.as_str() {
                    "/" => ("200 OK", "application/vy-package+zstd", package.clone()),
                    "/.well-known/vy-key" => {
                        ("200 OK", "text/plain", key_file.clone().into_bytes())
                    }
                    _ => ("404 Not Found", "text/plain", Vec::new()),
                };
                let mut out = reader.into_inner();
                let _ = out.write_all(
                    format!(
                        "HTTP/1.1 {status}\r\nContent-Type: {media}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    )
                    .as_bytes(),
                );
                let _ = out.write_all(&body);
            }
        });
        (
            format!("vy://127.0.0.1:{port}/"),
            format!("vy://127.0.0.1:{port}"),
        )
    }

    /// A shell that persists as in a window (not headless) to `data`, its
    /// tabs on threads, without a window.
    fn persisting_shell(data: &Path) -> crate::shell::Shell {
        use crate::clipboard::MemoryClipboard;
        use crate::external::RecordingOpener;
        use crate::shell::{Config, Shell, Waker};
        Shell::new(
            Config {
                exe: None,
                data_dir: data.to_path_buf(),
                headless: false,
                opener: Box::new(RecordingOpener::default()),
                clipboard: Box::new(MemoryClipboard::new()),
                waker: Waker::none(),
                code_cache: None,
            },
            900.0,
            600.0,
            1.0,
        )
        .unwrap()
    }

    /// Handle what arrives until every process let go of has ended and
    /// `done` holds.
    fn until(shell: &mut crate::shell::Shell, done: impl Fn(&crate::shell::Shell) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        while shell.retiring() > 0 || !done(shell) {
            assert!(
                Instant::now() < deadline,
                "timed out: {} processes still let go of, the active tab {}",
                shell.retiring(),
                shell
                    .active_tab()
                    .map(|t| shell.tab_status(t))
                    .unwrap_or_default()
            );
            if shell.wants_tick() && !shell.tick_pending() {
                shell.tick();
            }
            if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
                shell.handle(m);
            }
        }
        shell.drain();
    }

    /// SPEC-5.2.9, SPEC-9.5.2 (granskning 0013): the user can clear what a
    /// page's origin has saved. "Rensa sidans lagring" in the devtools
    /// panel asks first, with the question capabilities are asked with:
    /// "Avbryt" leaves everything, "Rensa" counts only once the question
    /// has been up for `DIALOG_ARM_MS`. Then the origin's file is gone,
    /// every tab of that origin is loaded again, what their old processes
    /// answer with on the way out is not saved, and another origin's
    /// storage and tab are untouched. The page starts from nothing and
    /// saves again as before. A local file has nothing to clear.
    #[test]
    fn spec_5_2_9_the_user_can_clear_a_pages_storage() {
        use crate::devtools::{Command, Pane};
        // On every key: `state_put("k", [keycode])`.
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 16) "k")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const 5))
                        (then
                            (i32.store8 (i32.const 32) (local.get 1))
                            (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))
                    i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let data = std::env::temp_dir().join(format!("vy-storage-clear-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let (address_a, origin_a) = signed_site(wasm.clone(), "Sparar A");
        let (address_b, origin_b) = signed_site(wasm, "Sparar B");
        let saved = |origin: &str| crate::storage::load(&data.join("storage"), origin);
        let k = |v: u8| vec![(b"k".to_vec(), vec![v])];
        let mut shell = persisting_shell(&data);
        let key = |shell: &mut crate::shell::Shell, code: i32| {
            shell.key(code, true, 0, false);
            shell.key(code, false, 0, false);
        };
        let click = |shell: &mut crate::shell::Shell, r: crate::chrome::Rect| {
            shell.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
            shell.pointer_button(button::PRIMARY, true);
            shell.pointer_button(button::PRIMARY, false);
        };
        let open = |shell: &mut crate::shell::Shell, address: &str| {
            let tab = shell.open_tab(Some(Source::parse(address).unwrap()));
            settle(shell, 1, TIMEOUT).unwrap();
            assert_eq!(shell.tab_status(tab), "running");
            assert_eq!(shell.tab_badges(tab), vec![("storage", true)], "trusted");
            tab
        };

        // Origin A saves 4, origin B saves 5; a second tab of A holds 6.
        let a = open(&mut shell, &address_a);
        key(&mut shell, 0x04);
        shell.reload();
        until(&mut shell, |s| s.tab_status(a) == "running");
        assert_eq!(saved(&origin_a), k(0x04));
        let b = open(&mut shell, &address_b);
        key(&mut shell, 0x05);
        shell.reload();
        until(&mut shell, |s| s.tab_status(b) == "running");
        assert_eq!(saved(&origin_b), k(0x05));
        let a2 = open(&mut shell, &address_a);
        key(&mut shell, 0x06);
        assert_eq!(
            saved(&origin_a),
            k(0x04),
            "the second tab's is in its process"
        );

        // "Rensa sidans lagring" in the panel: a question, nothing done.
        shell.toggle_devtools();
        shell.set_devtools_pane(Pane::Studio);
        let line = shell
            .devtools_lines()
            .into_iter()
            .find(|l| l.command == Some(Command::ClearStorage))
            .expect("Rensa sidans lagring");
        assert_eq!(line.text, format!("Rensa sidans lagring ({origin_a})"));
        assert_eq!(shell.question(), None);
        shell.devtools_run(Command::ClearStorage);
        let asked = format!("Rensa allt som {origin_a} har sparat? Det går inte att ångra.");
        assert_eq!(shell.question().as_deref(), Some(asked.as_str()));
        shell.frame();
        let generations = |shell: &crate::shell::Shell| [a, b, a2].map(|t| shell.tab_generation(t));
        let before = generations(&shell);
        // "Avbryt": as it was.
        let at = shell.layout().deny.expect("Avbryt");
        click(&mut shell, at);
        assert_eq!(shell.question(), None);
        assert!(shell.layout().dialog.is_none());
        assert_eq!((saved(&origin_a), saved(&origin_b)), (k(0x04), k(0x05)));
        assert_eq!(generations(&shell), before);
        // "Rensa" at once: too soon to count.
        shell.devtools_run(Command::ClearStorage);
        shell.frame();
        let at = shell.layout().allow.expect("Rensa");
        click(&mut shell, at);
        assert_eq!(
            shell.question().as_deref(),
            Some(asked.as_str()),
            "still asked"
        );
        assert!(shell
            .tab_logs(a2)
            .iter()
            .any(|l| l.contains("click on Rensa ignored")));
        assert_eq!(saved(&origin_a), k(0x04));
        // Once the question has been up for a moment it counts.
        std::thread::sleep(Duration::from_millis(
            crate::shell::DIALOG_ARM_MS as u64 + 60,
        ));
        let at = shell.layout().allow.expect("Rensa");
        click(&mut shell, at);
        assert_eq!(shell.question(), None);
        assert!(saved(&origin_a).is_empty(), "gone at once");
        assert_eq!(saved(&origin_b), k(0x05), "another origin's is untouched");
        let after = generations(&shell);
        assert_eq!(
            (after[0], after[1], after[2]),
            (before[0] + 1, before[1], before[2] + 1),
            "every tab of the origin is loaded again, and no other"
        );
        // Their old processes answer with 4 and 6 on the way out: not saved.
        until(&mut shell, |s| {
            s.tab_status(a) == "running" && s.tab_status(a2) == "running"
        });
        assert!(saved(&origin_a).is_empty(), "nothing comes back");
        assert_eq!(saved(&origin_b), k(0x05));
        assert_eq!(shell.tab_status(b), "running");
        assert!(shell
            .devtools_lines()
            .iter()
            .any(|l| l.text == format!("Lagringen för {origin_a} rensad; 2 flikar laddas om.")));
        assert!(shell
            .tab_logs(a2)
            .iter()
            .any(|l| l.contains("cleared at the user's request")));

        // The page starts from nothing and saves again as before.
        settle(&mut shell, 1, TIMEOUT).unwrap();
        key(&mut shell, 0x07);
        shell.reload();
        until(&mut shell, |s| s.tab_status(a2) == "running");
        assert_eq!(saved(&origin_a), k(0x07));

        // A local file has no origin and nothing saved: nothing to clear.
        shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert!(shell
            .devtools_lines()
            .iter()
            .all(|l| l.command != Some(Command::ClearStorage)));
        shell.ask_clear_storage();
        assert_eq!(shell.question(), None);
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&data);
    }

    /// A page that saves a byte under "k" on every key, and that cannot
    /// get through `vy_init` once something is saved: it spins there until
    /// the hard limit (SPEC-5.3.3). What `skriv` and `kalkyl` did on their
    /// own saved data (granskning 0013).
    fn page_stuck_on_its_storage() -> Vec<u8> {
        wat::parse_str(
            r#"(module
                (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
                (import "vy" "state_get" (func $get (param i32 i32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 16) "k")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                    (if (i32.gt_s
                            (call $get (i32.const 16) (i32.const 1) (i32.const 64) (i32.const 16))
                            (i32.const 0))
                        (then (loop $spin (br $spin))))
                    i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const 5))
                        (then
                            (i32.store8 (i32.const 32) (local.get 1))
                            (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))
                    i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap()
    }

    /// SPEC-5.2.9, SPEC-9.5.2: a tab process whose page never started has
    /// none of the origin's storage, and what it says of storage on its
    /// way out does not erase what the origin has saved. A page saves,
    /// and when loaded again cannot get through `vy_init` (the call is
    /// aborted at the hard limit). Its process, let go of by a reload and
    /// then by closing the tab, answers its shutdown with an empty
    /// storage, as a process without a page does: the saved data is still
    /// there, so the page fails the same way again instead of starting
    /// from nothing behind the user's back.
    #[test]
    fn spec_5_2_9_a_page_that_never_started_does_not_erase_its_storage() {
        let data = std::env::temp_dir().join(format!("vy-storage-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let (address, origin) = signed_site(page_stuck_on_its_storage(), "Fastnar");
        let saved = || crate::storage::load(&data.join("storage"), &origin);
        let kept = vec![(b"k".to_vec(), vec![0x04])];
        let mut shell = persisting_shell(&data);
        let answered = |s: &crate::shell::Shell, tab| s.tab_status(tab) != "loading";
        let tab = shell.open_tab(Some(Source::parse(&address).unwrap()));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        shell.key(0x04, true, 0, false);
        shell.key(0x04, false, 0, false);
        // Loaded again, three times over: it never starts, and what it
        // saved stays.
        for round in 0..3 {
            shell.reload();
            until(&mut shell, |s| answered(s, tab));
            let status = shell.tab_status(tab);
            assert!(
                status.contains("call aborted after"),
                "round {round}: the page starts from what it saved and fails: {status}"
            );
            assert_eq!(saved(), kept, "round {round}");
        }
        // The tab closed while its page is down: the same.
        shell.open_tab(None);
        shell.close_tab(tab);
        until(&mut shell, |_| true);
        assert_eq!(saved(), kept, "after closing the tab");
        shell.shutdown();
        assert_eq!(saved(), kept, "after closing the window");
        let _ = std::fs::remove_dir_all(&data);
    }

    /// SPEC-5.3.3, SPEC-5.2.9 (granskning 0013, 0015): a page stopped by
    /// the client's hard limit is told to the user in plain words, with
    /// the two ways out. A page that cannot get through `vy_init` once it
    /// has saved something (as `skriv` and `kalkyl` could not) is loaded,
    /// saves, and is loaded again: its init is aborted at the hard limit.
    /// The tab then shows that the page stopped, what that means and what
    /// the runtime said, with "Ladda om" and "Rensa sidans lagring", not
    /// the manifest's fallback as for a rejected module. "Ladda om" loads
    /// it again (and it stops again); "Rensa sidans lagring" asks, and
    /// once answered the page runs. A frame that never returns is cut
    /// short and called again after a rest, however often, and never
    /// stopped (SPEC-11.3.10); a trap in a local file is shown with its
    /// reason, no talk of time, and only "Ladda om".
    #[test]
    fn spec_5_3_3_a_page_stopped_at_the_hard_limit_says_so_and_offers_ways_out() {
        let sticks = page_stuck_on_its_storage();
        let data = std::env::temp_dir().join(format!("vy-stopped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        let (address, origin) = signed_site(sticks, "Fastnar");
        let saved = || crate::storage::load(&data.join("storage"), &origin);
        let mut shell = persisting_shell(&data);
        let shown = |shell: &mut crate::shell::Shell| texts(&shell.chrome_display_list());
        let has = |texts: &[String], part: &str| texts.iter().any(|t| t.contains(part));
        let click = |shell: &mut crate::shell::Shell, r: crate::chrome::Rect| {
            shell.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
            shell.pointer_button(button::PRIMARY, true);
            shell.pointer_button(button::PRIMARY, false);
        };
        let stopped = |s: &crate::shell::Shell, tab| s.tab_status(tab).starts_with("stopped");

        let tab = shell.open_tab(Some(Source::parse(&address).unwrap()));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert!(!has(&shown(&mut shell), "Sidan stannade"));
        shell.key(0x04, true, 0, false);
        shell.key(0x04, false, 0, false);
        shell.reload();
        until(&mut shell, |s| stopped(s, tab));
        assert_eq!(saved(), vec![(b"k".to_vec(), vec![0x04])]);
        assert!(
            shell.tab_status(tab).contains("call aborted after"),
            "{}",
            shell.tab_status(tab)
        );

        // What the user sees: what happened, what it means, two ways out.
        let view = shown(&mut shell);
        for part in [
            "Sidan stannade",
            "Sidan tog för lång tid på sig och avbröts",
            "call aborted after",
            "Ladda om",
            "Rensa sidans lagring",
            "Andra flikar påverkas inte.",
        ] {
            assert!(has(&view, part), "{part}: {view:?}");
        }
        for not in ["Reservtexten", "Modulen avvisades"] {
            assert!(!has(&view, not), "{not}: {view:?}");
        }
        shell.frame();
        let page = shell.layout().page;
        let (reload, clear) = (
            shell.layout().reload_page.expect("Ladda om"),
            shell.layout().clear_storage.expect("Rensa sidans lagring"),
        );
        for r in [reload, clear] {
            assert!(
                r.x >= page.x && r.right() <= page.right() && r.y > page.y,
                "{r:?}"
            );
        }
        assert!(clear.x > reload.right());

        // "Ladda om": loaded again, and stuck again on what it saved.
        let generation = shell.tab_generation(tab);
        click(&mut shell, reload);
        assert_eq!(shell.tab_generation(tab), generation + 1);
        until(&mut shell, |s| stopped(s, tab));
        assert_eq!(saved(), vec![(b"k".to_vec(), vec![0x04])]);

        // "Rensa sidans lagring": asked, answered, and the page runs.
        shell.frame();
        let clear = shell.layout().clear_storage.expect("still offered");
        click(&mut shell, clear);
        assert_eq!(
            shell.question(),
            Some(format!(
                "Rensa allt som {origin} har sparat? Det går inte att ångra."
            ))
        );
        std::thread::sleep(Duration::from_millis(
            crate::shell::DIALOG_ARM_MS as u64 + 60,
        ));
        shell.frame();
        let yes = shell.layout().allow.expect("Rensa");
        click(&mut shell, yes);
        until(&mut shell, |s| s.tab_status(tab) == "running");
        assert!(saved().is_empty());
        let view = shown(&mut shell);
        assert!(!has(&view, "Sidan stannade"), "{view:?}");
        shell.frame();
        assert!(shell.layout().reload_page.is_none() && shell.layout().clear_storage.is_none());
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&data);

        // A frame that never returns, and a trap, in local files.
        let module = |frame: &str| {
            wat::parse_str(format!(
                r#"(module
                    (memory (export "memory") 1)
                    (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                    (func (export "vy_frame") (param i32) (result i32) {frame} i32.const 0)
                    (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                    (func (export "vy_resize") (param i32 i32 f32))
                    (func (export "vy_suspend") (result i32) i32.const 0)
                    (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
            ))
            .unwrap()
        };
        let dir = std::env::temp_dir().join(format!("vy-stopped-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        for (name, frame, slow) in [
            ("spins", "(loop $spin (br $spin))", true),
            ("traps", "unreachable", false),
        ] {
            let path = dir.join(format!("{name}.wasm"));
            std::fs::write(&path, module(frame)).unwrap();
            let tab = shell.open_tab(Some(Source::File { path, draft: None }));
            settle(&mut shell, 2, TIMEOUT).unwrap();
            if slow {
                // Cut short twice, a rest, and cut short again: running.
                settle(&mut shell, 24, TIMEOUT).unwrap();
                assert_eq!(shell.tab_status(tab), "running", "{name}");
                assert!(!has(&shown(&mut shell), "Sidan stannade"), "{name}");
                assert!(shell.wants_tick(), "{name}: ticked on");
                continue;
            }
            assert!(stopped(&shell, tab), "{name}: {}", shell.tab_status(tab));
            let view = shown(&mut shell);
            assert!(
                has(&view, "Sidan stannade") && has(&view, "Ladda om"),
                "{view:?}"
            );
            assert_eq!(has(&view, "tog för lång tid"), slow, "{name}: {view:?}");
            assert_eq!(has(&view, "module trapped"), !slow, "{name}: {view:?}");
            assert!(!has(&view, "Rensa sidans lagring"), "no origin: {view:?}");
            shell.frame();
            assert!(shell.layout().clear_storage.is_none());
            let generation = shell.tab_generation(tab);
            let reload = shell.layout().reload_page.expect("Ladda om");
            click(&mut shell, reload);
            assert_eq!(shell.tab_generation(tab), generation + 1, "{name}");
            settle(&mut shell, 2, TIMEOUT).unwrap();
            assert!(stopped(&shell, tab));
        }
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-5.2.9, SPEC-9.1.1 (granskning 0006:1): letting tab processes go
    /// never waits on the UI thread, and many let go of together share one
    /// grace period instead of waiting one each. Six tabs whose processes
    /// never answer (stand-ins over real pipes) are closed: every close
    /// returns before any of them is killed. Two more are still open when
    /// the window closes. Every one of the eight is killed only after its
    /// whole grace period, and all within less than one grace period of
    /// each other: one deadline in all. (Waiting in each close, the kills
    /// would come during the closes and a grace period apart.)
    #[test]
    fn spec_5_2_9_letting_tabs_go_waits_once() {
        use crate::process::SHUTDOWN_GRACE;
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tabs: Vec<_> = (0..8).map(|_| shell.open_stalled_tab()).collect();
        let start = Instant::now();
        for (id, _) in &tabs[..6] {
            shell.close_tab(*id);
        }
        let killed = |tabs: &[(
            crate::process::TabId,
            std::sync::Arc<std::sync::Mutex<Option<Instant>>>,
        )]| {
            tabs.iter()
                .filter_map(|(_, k)| *k.lock().unwrap())
                .collect::<Vec<Instant>>()
        };
        assert_eq!(killed(&tabs), [], "a close waited for its process");
        assert_eq!(shell.retiring(), 6);
        shell.shutdown();
        let kills = killed(&tabs);
        assert_eq!(kills.len(), 8, "every stand-in was killed");
        let first = *kills.iter().min().unwrap();
        let last = *kills.iter().max().unwrap();
        assert!(first >= start + SHUTDOWN_GRACE, "each had its grace period");
        assert!(
            last - first < SHUTDOWN_GRACE,
            "one deadline for all, not one each: {:?} between the first kill and the last",
            last - first
        );
    }

    /// SPEC-5.2.9, SPEC-5.1.5 (granskning 0006:1): a page whose origin
    /// still has a process let go of that may answer with its storage waits
    /// for that answer, so it never starts with what was saved before. Here
    /// the process never answers: the page of the same origin starts only
    /// once that process has been killed at its deadline.
    #[test]
    fn spec_5_2_9_a_page_waits_for_its_origins_storage() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let (old, killed) = shell.open_stalled_tab();
        let wasm = std::fs::read(module_path("hello")).unwrap();
        let origin = format!("vy://stalled-{old}.example");
        let page = LoadedPage {
            display: format!("{origin}/"),
            origin: Some(origin),
            manifest: None,
            sha256: vy_runtime::sha256(&wasm),
            wasm,
            resources: Vec::new(),
            trusted: false,
            restriction: None,
            unconfirmed: None,
            verdicts: Vec::new(),
            is_localhost: false,
            net_class: vy_proto::NetClass::Public,
        };
        shell.close_tab(old);
        let tab = shell.open_tab_loaded(page);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert!(
            killed.lock().unwrap().is_some(),
            "the page started while the process let go of for its origin ran"
        );
        shell.shutdown();
    }

    /// SPEC-10.1.1, SPEC-9.6.1: find on page (Ctrl+F) searches the page's
    /// semantic tree, case-insensitively, and counts the matches ("1 av
    /// N"); Enter and Shift+Enter cycle and wrap; the bar is the shell's,
    /// over the top right of the page area; a match below the viewport is
    /// brought into view with synthetic `SCROLL` events (the page owns
    /// scrolling); the matches are highlighted over the page and the
    /// highlight goes with the bar on Escape; the bar's buttons work.
    #[test]
    fn spec_10_1_1_find_on_page() {
        use crate::shell::hid;
        use vy_abi::modifier::{CTRL, SHIFT};
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(local("document")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let page = shell.layout().page;
        let count = |shell: &crate::shell::Shell, word: &str| -> usize {
            shell
                .tab_semantic(tab)
                .iter()
                .map(|n| n.text.to_lowercase().matches(word).count())
                .sum()
        };
        // Ctrl+F: the bar, focused; typing searches.
        assert!(shell.key(hid::F, true, CTRL, false));
        assert!(shell.find_open());
        shell.frame();
        let bar = shell.layout().find.expect("laid out");
        assert!(bar.y >= page.y && bar.right() <= page.right() && bar.x > page.w / 2.0);
        let expected = count(&shell, "macos");
        assert!(expected >= 2, "{expected}");
        shell.text_input("MACOS");
        assert_eq!(shell.find_status().1, expected);
        assert_eq!(shell.find_label(), format!("1 av {expected}"));
        // Enter, Shift+Enter, wrapping both ways.
        shell.key(key::ENTER, true, 0, false);
        assert_eq!(shell.find_label(), format!("2 av {expected}"));
        shell.key(key::ENTER, true, SHIFT, false);
        shell.key(key::ENTER, true, SHIFT, false);
        assert_eq!(shell.find_label(), format!("{expected} av {expected}"));
        shell.key(key::ENTER, true, 0, false);
        assert_eq!(shell.find_label(), format!("1 av {expected}"));
        // Nothing found.
        shell.key(hid::A, true, CTRL, false);
        shell.text_input("qqqxyz");
        assert_eq!(shell.find_label(), "Inga träffar");
        // A match far below the viewport is scrolled into view.
        let word = "diffkvot";
        assert_eq!(count(&shell, word), 1);
        let target = shell
            .tab_semantic(tab)
            .into_iter()
            .find(|n| n.text.to_lowercase().contains(word))
            .expect("the last note");
        assert!(target.y > page.h, "starts below the viewport: {target:?}");
        shell.key(hid::A, true, CTRL, false);
        shell.text_input("Diffkvot");
        settle(&mut shell, 20, TIMEOUT).unwrap();
        let (current, total) = shell.find_status();
        assert_eq!(total, 1);
        let node = shell
            .tab_semantic(tab)
            .into_iter()
            .find(|n| n.id == current.unwrap().id)
            .unwrap();
        assert!(
            node.y >= 0.0 && node.y + node.h <= page.h,
            "scrolled into view: {node:?}"
        );
        // Highlighted over the page; Escape closes the bar and the
        // highlight with it.
        let with = shell.frame().clone();
        assert!(shell.key(key::ESCAPE, true, 0, false), "the bar's Escape");
        assert!(!shell.find_open());
        let without = shell.frame().clone();
        let rows = (page.y + node.y) as u32..(page.y + node.y + node.h) as u32;
        let differ = rows
            .flat_map(|y| (0..page.w as u32).map(move |x| (x, y)))
            .filter(|&(x, y)| with.pixel(x, y) != without.pixel(x, y))
            .count();
        assert!(differ > 20, "{differ} pixels tinted by the match");
        // The bar's buttons: next and close; a click in the page area
        // under the bar is the shell's, not the page's.
        shell.key(hid::F, true, CTRL, false);
        shell.text_input("macos");
        shell.frame();
        let next = shell.layout().find_next.unwrap();
        // The page is scrolled to its end now: the fresh search starts at
        // the first match in view, and "next" goes on from there.
        let at = |label: String| -> usize { label.split(' ').next().unwrap().parse().unwrap() };
        let before = at(shell.find_label());
        shell.pointer_move(next.x + 4.0, next.y + 4.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(at(shell.find_label()), before % expected + 1);
        let close = shell.layout().find_close.unwrap();
        shell.pointer_move(close.x + 4.0, close.y + 4.0);
        shell.pointer_button(button::PRIMARY, true);
        assert!(!shell.find_open());
        shell.shutdown();
    }

    /// The shell's frame is the frame composited from nothing kept, and
    /// the page's place the same: whatever [`crate::shell::Shell::frame`]
    /// left as it was, it was right to.
    fn same_as_afresh(shell: &mut crate::shell::Shell, what: &str) {
        let got = shell.frame().clone();
        let layer = shell.layer();
        let (want, want_layer) = shell.composited_afresh();
        assert_eq!(
            (got.width, got.height),
            (want.width, want.height),
            "{what}: the frame's size"
        );
        let differing = got
            .data
            .chunks_exact(4)
            .zip(want.data.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            differing, 0,
            "{what}: pixels of the frame that are not those composited afresh"
        );
        assert_eq!(layer, want_layer, "{what}: where the page goes");
    }

    /// `n` frames of a page that moves, the frame checked after each.
    fn frames_as_afresh(
        shell: &mut crate::shell::Shell,
        tab: crate::process::TabId,
        n: usize,
        what: &str,
    ) {
        for _ in 0..n {
            let at = shell.tab_frames(tab);
            settle(shell, 1, TIMEOUT).unwrap();
            assert!(shell.tab_frames(tab) > at, "{what}: the page moves");
            same_as_afresh(shell, what);
        }
    }

    /// What the client draws over a page that is drawn under the frame
    /// (the GL path) is in the frame when it appears and out of it when
    /// it goes, while the page moves: the selection, a question about a
    /// capability and the one about the page's storage, and the address
    /// of a link under the pointer. None of them is in the chrome's
    /// list, so on that path nothing but the shell's own account of them
    /// tells a frame to composite from one to leave alone (granskning
    /// 0027:1): a question left on the screen after it was answered
    /// would have the next answer given to another question. And the
    /// page's place follows the tab shown, a page that stops has none,
    /// and a window of the same size at another scale is another frame.
    #[test]
    fn what_is_drawn_over_a_moving_page_is_in_the_frame() {
        let play = |shell: &mut crate::shell::Shell| {
            for key in [44, 82] {
                shell.key(key, true, 0, false);
                settle(shell, 1, TIMEOUT).unwrap();
            }
        };
        // A question at the start, the page in play under it; denied.
        let mut shell = headless_shell(None, 900.0, 600.0, 1.5).unwrap();
        shell.set_page_layer(true);
        let tab = shell.open_tab_loaded(trusted_page("hopp", &["clipboard"]));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.pending_ask(), Some("clipboard"));
        same_as_afresh(&mut shell, "asked at the start");
        play(&mut shell);
        frames_as_afresh(&mut shell, tab, 3, "asked, in play");
        shell.answer_ask(false);
        assert_eq!(shell.pending_ask(), None);
        same_as_afresh(&mut shell, "denied");
        frames_as_afresh(&mut shell, tab, 3, "denied");
        // The question about the page's storage, asked of the page in
        // play, and denied; and asked again at once after a denial.
        shell.ask_clear_storage();
        assert!(shell.question().is_some());
        same_as_afresh(&mut shell, "the storage question");
        frames_as_afresh(&mut shell, tab, 2, "the storage question");
        shell.answer_ask(false);
        assert!(shell.question().is_none());
        same_as_afresh(&mut shell, "the storage question denied");
        frames_as_afresh(&mut shell, tab, 2, "the storage question denied");
        shell.ask_clear_storage();
        frames_as_afresh(&mut shell, tab, 1, "asked again");
        shell.answer_ask(false);
        shell.ask_clear_storage();
        same_as_afresh(&mut shell, "denied and asked at once");
        shell.answer_ask(false);
        frames_as_afresh(&mut shell, tab, 2, "denied in the end");
        // The selection: everything, cleared, and both before a frame.
        assert!(shell.select_all(), "hopp has text to select");
        same_as_afresh(&mut shell, "all selected");
        frames_as_afresh(&mut shell, tab, 3, "all selected");
        shell.clear_selection();
        same_as_afresh(&mut shell, "the selection cleared");
        frames_as_afresh(&mut shell, tab, 2, "the selection cleared");
        assert!(shell.select_all());
        shell.clear_selection();
        frames_as_afresh(&mut shell, tab, 2, "selected and cleared at once");
        // The address of a link under the pointer. The page has no
        // links: its tab is made to say it has one, as a tab may.
        let page = shell.layout().page;
        shell.pointer_move(page.x + 50.0, page.y + 50.0);
        frames_as_afresh(&mut shell, tab, 1, "the pointer over the page");
        let links = |shell: &mut crate::shell::Shell, links: Vec<vy_runtime::Link>| {
            let generation = shell.tab_generation(tab);
            shell.handle(Incoming::Tab(
                tab,
                generation,
                Inbound::Message(ToShell::Links(links)),
            ));
        };
        links(
            &mut shell,
            vec![vy_runtime::Link {
                id: 1,
                x: 0.0,
                y: 0.0,
                w: 300.0,
                h: 200.0,
                url: "https://example.org/a/long/address".into(),
            }],
        );
        assert_eq!(shell.cursor(), Cursor::Hand, "over the link");
        same_as_afresh(&mut shell, "a link under the pointer");
        frames_as_afresh(&mut shell, tab, 3, "a link under the pointer");
        shell.pointer_move(page.x + 400.0, page.y + 300.0);
        assert_ne!(shell.cursor(), Cursor::Hand);
        same_as_afresh(&mut shell, "off the link");
        frames_as_afresh(&mut shell, tab, 2, "off the link");
        shell.pointer_move(page.x + 50.0, page.y + 50.0);
        same_as_afresh(&mut shell, "over the link again");
        shell.pointer_leave();
        same_as_afresh(&mut shell, "the pointer left the window");
        links(&mut shell, Vec::new());
        frames_as_afresh(&mut shell, tab, 2, "no links");
        // The same size at another scale is another frame.
        shell.resize(900.0, 600.0, 2.0);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same_as_afresh(&mut shell, "scale 2");
        frames_as_afresh(&mut shell, tab, 2, "scale 2");
        shell.resize(900.0, 600.0, 1.5);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        frames_as_afresh(&mut shell, tab, 2, "scale 1.5 again");
        // The same physical size at a scale a little off: the chrome is
        // drawn at that scale (granskning 0027:4).
        shell.resize(900.0, 600.0, 1.5004);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same_as_afresh(&mut shell, "scale 1.5004");
        shell.resize(900.0, 600.0, 1.5);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        frames_as_afresh(&mut shell, tab, 2, "scale 1.5 after 1.5004");
        // Two tabs of the same page: the one shown is closed, and the
        // page's place is the other's.
        let other = shell.open_tab(Some(local("hopp")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        play(&mut shell);
        frames_as_afresh(&mut shell, other, 2, "a second tab of the page");
        assert_eq!(shell.layer().map(|l| l.tab), Some(other));
        // Closed and the same page opened again before a frame is
        // taken: the chrome is what it was, and the place is the new
        // tab's.
        shell.close_tab(other);
        let again = shell.open_tab(Some(local("hopp")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        play(&mut shell);
        frames_as_afresh(&mut shell, again, 2, "the page opened again");
        assert_eq!(shell.layer().map(|l| l.tab), Some(again));
        shell.close_tab(again);
        assert_eq!(shell.active_tab(), Some(tab));
        same_as_afresh(&mut shell, "the tab shown closed");
        assert_eq!(shell.layer().map(|l| l.tab), Some(tab));
        // A tab that sends an empty list has no place (a tab process
        // runs the page's code: the shell takes what it says), also
        // when the window asks for the frame again with nothing changed.
        shell.key(key::ESCAPE, true, 0, false);
        settle(&mut shell, 2, TIMEOUT).unwrap();
        let generation = shell.tab_generation(tab);
        shell.handle(Incoming::Tab(
            tab,
            generation,
            Inbound::Message(ToShell::Frame {
                display_list: Vec::new(),
                styles: Vec::new(),
                wants_more: false,
                over_budget: false,
            }),
        ));
        same_as_afresh(&mut shell, "an empty list");
        assert_eq!(shell.layer(), None);
        shell.resize(900.0, 600.0, 1.5);
        same_as_afresh(&mut shell, "an empty list, asked again");
        assert_eq!(shell.layer(), None);
        // A page that stops has none either: nothing of it is drawn,
        // though the list it sent last is still there.
        let tab = shell.open_tab(Some(local("hopp")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        play(&mut shell);
        frames_as_afresh(&mut shell, tab, 2, "a page that will stop");
        let generation = shell.tab_generation(tab);
        shell.handle(Incoming::Tab(
            tab,
            generation,
            Inbound::Message(ToShell::Stopped {
                reason: "prov".into(),
            }),
        ));
        same_as_afresh(&mut shell, "stopped");
        assert_eq!(shell.layer(), None);
        shell.resize(900.0, 600.0, 1.5);
        same_as_afresh(&mut shell, "stopped, asked again");
        assert_eq!(shell.layer(), None);
        shell.shutdown();

        // The address of a real link, on a page that stands still.
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        shell.set_page_layer(true);
        let tab = shell.open_tab(Some(local("document")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same_as_afresh(&mut shell, "document");
        let page = shell.layout().page;
        let link = shell
            .tab_links(tab)
            .into_iter()
            .find(|l| l.x >= 0.0 && l.y >= 0.0 && l.x + l.w <= page.w && l.y + l.h <= page.h)
            .expect("a link in view");
        let over = (
            page.x + link.x + link.w / 2.0,
            page.y + link.y + link.h / 2.0,
        );
        shell.pointer_move(over.0, over.1);
        assert_eq!(shell.cursor(), Cursor::Hand);
        same_as_afresh(&mut shell, "over a link of the document");
        shell.pointer_move(page.x + page.w - 2.0, page.bottom() - 2.0);
        same_as_afresh(&mut shell, "off the link of the document");
        shell.pointer_move(over.0, over.1);
        shell.pointer_move(page.x + page.w - 2.0, page.bottom() - 2.0);
        same_as_afresh(&mut shell, "on and off at once");
        // A window under the page's least size shows the manifest's
        // fallback, and the page has no place, asked once or again.
        assert!(shell.layer().is_some());
        shell.resize(200.0, 150.0, 1.0);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same_as_afresh(&mut shell, "under the least size");
        assert_eq!(shell.layer(), None);
        shell.resize(200.0, 150.0, 1.0);
        same_as_afresh(&mut shell, "under the least size, asked again");
        assert_eq!(shell.layer(), None);
        shell.shutdown();
    }

    /// A page that moves under chrome that stands still, drawn by the
    /// window under the frame (the GL path): the frame is not composited
    /// again for the page's frames, and says so with its count, so that
    /// the window neither copies nor compares a window of pixels for each
    /// of them (docs/notes/bildtid.md: 3 ms a frame at 2560 × 1080).
    /// Whatever is drawn over the page (devtools, the find bar) or
    /// changes the chrome composites it again, and when it is gone the
    /// frame is the plain one once more: at every step the frame is the
    /// one composited from nothing kept.
    #[test]
    fn a_moving_page_leaves_the_frame_as_it_is() {
        use crate::shell::hid;
        let mut shell = headless_shell(None, 900.0, 600.0, 1.5).unwrap();
        shell.set_page_layer(true);
        shell.open_tab(Some(local("hopp")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        // In play: the page asks for a frame after every frame.
        for key in [44, 82] {
            shell.key(key, true, 0, false);
            settle(&mut shell, 1, TIMEOUT).unwrap();
        }
        let tab = shell.active_tab().unwrap();
        let same = |shell: &mut crate::shell::Shell, what: &str| same_as_afresh(shell, what);
        // The page's frames, one after the other.
        let moving = |shell: &mut crate::shell::Shell, what: &str| {
            shell.frame();
            let serial = shell.frame_serial();
            let before = shell.frame().clone();
            for _ in 0..4 {
                let at = shell.tab_frames(tab);
                settle(shell, 1, TIMEOUT).unwrap();
                assert!(shell.tab_frames(tab) > at, "{what}: the page moves");
                assert!(shell.needs_redraw(), "{what}: a page frame is shown");
                let got = shell.frame();
                assert!(got.data == before.data, "{what}: the frame changed");
                assert_eq!(shell.frame_serial(), serial, "{what}: composited again");
                assert!(shell.layer().is_some(), "{what}: the page has a place");
            }
            same(shell, what);
        };
        moving(&mut shell, "the page alone");
        // Devtools over the page: every frame is composited, as before.
        assert!(shell.key(hid::F12, true, 0, false));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let serial = shell.frame_serial();
        same(&mut shell, "devtools open");
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.frame();
        assert_ne!(shell.frame_serial(), serial, "devtools open: composited");
        same(&mut shell, "devtools open, the next frame");
        assert!(shell.key(hid::F12, true, 0, false));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same(&mut shell, "devtools closed");
        moving(&mut shell, "after devtools");
        // The find bar.
        shell.open_find();
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same(&mut shell, "the find bar open");
        shell.close_find();
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same(&mut shell, "the find bar closed");
        moving(&mut shell, "after the find bar");
        // Zoom moves no pixel of the frame and gives the page a new canvas.
        let before = shell.layer().unwrap();
        shell.zoom_step(1);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same(&mut shell, "zoomed");
        let after = shell.layer().unwrap();
        assert_eq!(before.clip, after.clip);
        assert_ne!((before.width, before.scale), (after.width, after.scale));
        moving(&mut shell, "zoomed");
        // The CPU path draws the page into the frame: every frame of the
        // page is a new frame. And back under the frame it is left alone
        // again.
        shell.set_page_layer(false);
        shell.frame();
        assert!(shell.layer().is_none());
        for _ in 0..3 {
            let (serial, at) = (shell.frame_serial(), shell.tab_frames(tab));
            settle(&mut shell, 1, TIMEOUT).unwrap();
            assert!(shell.tab_frames(tab) > at, "the page moves");
            shell.frame();
            assert_ne!(shell.frame_serial(), serial, "the page is in the frame");
        }
        shell.set_page_layer(true);
        moving(&mut shell, "under the frame again");
        // A new size, and another tab and back.
        shell.resize(700.0, 500.0, 1.5);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same(&mut shell, "resized");
        moving(&mut shell, "resized");
        shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        same(&mut shell, "another tab");
        shell.switch_tab(false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        // (The page pauses when its tab is left: no frames to count.)
        same(&mut shell, "back again");
        shell.shutdown();
    }

    /// Devtools show what the window's frames took (`pace`), in a pane of
    /// its own, "Bildtid": the panel is drawn again when the lines
    /// change, which is once in [`crate::pace::REFRESH`] frames and only
    /// while that pane shows, so that looking at the numbers adds one
    /// redraw of the panel a second to them. Beside the times stand the
    /// window in physical pixels, the screen, this client and the path
    /// that draws, every line short enough for the panel to show whole.
    /// This is where the frame rate and the time to draw are read on a
    /// machine with a GPU (granskning 0025).
    #[test]
    fn devtools_show_what_the_windows_frames_took() {
        use crate::devtools::Pane;
        use crate::pace::{Sample, LINE, REFRESH};
        use crate::shell::hid;
        use std::time::Duration;
        // A window of 900 × 600 logical pixels at scale 2.
        let mut shell = headless_shell(None, 900.0, 600.0, 2.0).unwrap();
        shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let sample = Sample {
            since: Some(Duration::from_millis(16)),
            draw: Duration::from_micros(2_000),
            show: Duration::from_micros(1_000),
            page: None,
        };
        let texts = |shell: &crate::shell::Shell| -> Vec<String> {
            shell.devtools_lines().into_iter().map(|l| l.text).collect()
        };
        // Closed, a frame taken in asks for nothing to be drawn.
        shell.frame();
        assert!(!shell.needs_redraw());
        shell.presented(Sample {
            since: None,
            ..sample
        });
        assert!(!shell.needs_redraw());
        assert!(shell.key(hid::F12, true, 0, false));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.frame();
        // The pane the panel opens on lists the ops and says nothing of
        // the frames: it changes with every frame of a page that moves.
        assert_eq!(shell.devtools_pane(), Some(Pane::DisplayList));
        assert!(!texts(&shell).iter().any(|l| l.contains("Bildtid")));
        for _ in 0..2 * REFRESH {
            shell.presented(sample);
            assert!(!shell.needs_redraw(), "the meter draws no other pane again");
        }
        // Its own pane, the last of the tabs.
        assert_eq!(Pane::ALL.last(), Some(&Pane::Pace));
        assert_eq!(Pane::Pace.label(), "Bildtid");
        shell.set_devtools_pane(Pane::Pace);
        shell.frame();
        // The frames until the lines are made again change nothing in
        // the panel; the frame that makes them has it drawn.
        let before = texts(&shell);
        let mut redraws = 0;
        for _ in 0..REFRESH {
            shell.presented(sample);
            if shell.needs_redraw() {
                redraws += 1;
                shell.frame();
            }
        }
        assert_eq!(redraws, 1, "once in {REFRESH} frames");
        shell.set_screen(Some(59_940));
        shell.set_raster_path(
            "raster: OpenGL 4.6 (A card with a long name/PCIe/SSE2; 4.6.0 driver 1.2.3), the fast software path for what it does not draw and if it fails".into(),
        );
        let lines = texts(&shell);
        assert_ne!(lines, before);
        assert_eq!(
            lines[..7],
            [
                format!("Bildtid i fönstret, {} bilder", crate::pace::KEPT),
                "mellan bilder: medel 16,0 ms (63 bilder/s)".to_string(),
                "  P50 16,0 ms, P95 16,0 ms".to_string(),
                "rita: P50 2,0 ms, P95 2,0 ms".to_string(),
                "visa: P50 1,0 ms, P95 1,0 ms".to_string(),
                // Physical pixels, not the logical 900 × 600.
                "fönstret: 1800 × 1200 px, skala 2,00".to_string(),
                "skärmen: 59,9 Hz".to_string(),
            ]
        );
        // The version, and the commit where the build names one.
        let client = format!("klient: Vy {}", vy_runtime::CLIENT_VERSION);
        assert!(
            lines[7] == client || lines[7].starts_with(&format!("{client} (")),
            "{}",
            lines[7]
        );
        assert_eq!(
            lines[8..],
            [
                "raster: OpenGL 4.6 (A card with a long name/PCIe/SSE2; 4.6.0",
                "  driver 1.2.3), the fast software path for what it does not",
                "  draw and if it fails",
            ]
        );
        assert!(lines.iter().all(|l| l.chars().count() <= LINE), "{lines:?}");
        assert!(shell.devtools_lines()[0].strong, "the heading");
        // Without a screen's rate the line is left out.
        shell.set_screen(None);
        assert!(!texts(&shell).iter().any(|l| l.starts_with("skärmen")));
        shell.shutdown();

        // Before the window has shown a frame the pane says so.
        let mut shell = headless_shell(None, 900.0, 600.0, 1.0).unwrap();
        shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.key(hid::F12, true, 0, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.set_devtools_pane(Pane::Pace);
        assert_eq!(
            texts(&shell),
            [
                "Bildtid i fönstret",
                "Fönstret har inte visat någon bild ännu."
            ]
        );
        shell.shutdown();
    }

    /// SPEC-11.4.1, SPEC-9.6.1, SPEC-C.1.1: F12 opens the devtools panel
    /// at the right of the window; the page area narrows (the page gets
    /// the new size) and the panel is the shell's. "Display list" lists the
    /// frame's ops with counts and bytes, and selecting one outlines its
    /// rectangle over the page; the pane tabs are hit by the pointer;
    /// "Semantik" marks the focused node; "Logg" carries frame numbers;
    /// "Inspelning" needs a tab process; "Studio" turns live reload on and
    /// opens Studio. F12 again closes it.
    #[test]
    fn spec_11_4_1_devtools_panel() {
        use crate::chrome::DevHit;
        use crate::devtools::{Command, Pane};
        use crate::shell::hid;
        let mut shell = headless_shell(None, 900.0, 600.0, 1.0).unwrap();
        let form = shell.open_tab(Some(local("form")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let full = shell.layout().page;
        assert!(shell.key(hid::F12, true, 0, false));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.frame();
        let panel = shell.layout().devtools.expect("open");
        let page = shell.layout().page;
        assert_eq!(page.right(), panel.x);
        assert_eq!(panel.right(), 900.0);
        assert_eq!(panel.w, crate::devtools::PANEL_W);
        assert!(page.w < full.w);
        // The page laid itself out again for the narrower area (SPEC-6.2.1):
        // its tree fits it.
        assert!(shell
            .tab_semantic(form)
            .iter()
            .all(|n| n.x + n.w <= page.w + 0.5));
        // Display list: the frame's ops.
        assert_eq!(shell.devtools_pane(), Some(Pane::DisplayList));
        let list = shell.tab_display_list(form);
        let ops = crate::devtools::ops(&list);
        let lines = shell.devtools_lines();
        assert_eq!(
            lines[0].text,
            format!("{} opkoder, {} byte", ops.len(), list.len())
        );
        let (i, op) = ops
            .iter()
            .enumerate()
            .find(|(_, o)| {
                o.rect.is_some_and(|r| {
                    r.w > 4.0
                        && r.h > 4.0
                        && r.x >= 1.0
                        && r.y >= 1.0
                        && r.right() < page.w - 1.0
                        && r.bottom() < page.h - 1.0
                })
            })
            .unwrap_or_else(|| panic!("a rectangle to outline: {ops:?}"));
        let before = shell.frame().clone();
        shell.devtools_run(Command::SelectOp(i));
        let after = shell.frame().clone();
        let r = op.rect.unwrap();
        let (px, py) = (
            (page.x + r.x + 0.5) as u32,
            (page.y + r.y + r.h / 2.0) as u32,
        );
        assert_ne!(after.pixel(px, py), before.pixel(px, py), "outlined");
        assert!(shell
            .devtools_lines()
            .iter()
            .any(|l| l.strong && l.command == Some(Command::SelectOp(i))));
        assert_eq!(
            shell.tab_display_list(form),
            list,
            "the page's list is untouched"
        );
        // The pane tabs, by pointer.
        let hit = |shell: &crate::shell::Shell, want: DevHit| {
            shell
                .devtools_hits()
                .into_iter()
                .find(|(_, h)| *h == want)
                .map(|(r, _)| r)
                .unwrap()
        };
        let click = |shell: &mut crate::shell::Shell, r: crate::chrome::Rect| {
            shell.pointer_move(r.x + 3.0, r.y + 3.0);
            shell.pointer_button(button::PRIMARY, true);
            shell.pointer_button(button::PRIMARY, false);
            shell.frame();
        };
        let r = hit(&shell, DevHit::Pane(Pane::Semantic));
        click(&mut shell, r);
        assert_eq!(shell.devtools_pane(), Some(Pane::Semantic));
        shell.key(key::TAB, true, 0, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let focused = shell.tab_focus(form).unwrap();
        assert!(
            shell
                .devtools_lines()
                .iter()
                .any(|l| l.strong && l.text.contains(&format!("▶ textbox #{focused}"))),
            "{:?}",
            shell.devtools_lines()
        );
        // Logg: with the frame it came at.
        shell.set_devtools_pane(Pane::Log);
        let generation = shell.tab_generation(form);
        shell.handle(Incoming::Tab(
            form,
            generation,
            Inbound::Message(ToShell::Log {
                module: true,
                level: vy_abi::level::INFO,
                message: "hej från sidan".into(),
            }),
        ));
        let frames = shell.tab_frames(form);
        assert!(shell
            .devtools_lines()
            .iter()
            .any(|l| l.text == format!("frame {frames} [module info] hej från sidan")));
        // Inspelning: a thread-backed tab cannot record.
        shell.set_devtools_pane(Pane::Recording);
        assert!(shell
            .devtools_lines()
            .iter()
            .all(|l| l.command != Some(Command::StartRecording)));
        // Studio: live reload on, and Studio in a new tab, by pointer.
        shell.set_devtools_pane(Pane::Studio);
        shell.frame();
        assert!(!shell.live_reload());
        let lines = shell.devtools_lines();
        let at = |cmd: Command| {
            lines
                .iter()
                .position(|l| l.command == Some(cmd.clone()))
                .unwrap()
        };
        let toggle = hit(&shell, DevHit::Line(at(Command::ToggleLiveReload)));
        click(&mut shell, toggle);
        assert!(shell.live_reload());
        assert!(shell.poll_in().is_some());
        let studio = hit(&shell, DevHit::Line(at(Command::OpenStudio)));
        click(&mut shell, studio);
        assert_eq!(shell.tab_ids().len(), 2);
        assert_eq!(shell.address().committed(), crate::devtools::STUDIO_ADDRESS);
        // Closed again: the page has the whole width.
        shell.key(hid::F12, true, 0, false);
        shell.frame();
        assert!(shell.layout().devtools.is_none());
        assert_eq!(shell.layout().page.w, 900.0);
        shell.shutdown();
    }

    /// SPEC-11.4.1, SPEC-2.1.5: "Inspelning" records the active tab's
    /// session from a fresh load (the main process writes what it sends the
    /// tab), stops on request with the file complete, lists it, and replays
    /// it in a new tab (the main process sends the file's frames): the
    /// replayed session ends on the same display list, byte for byte, as
    /// the recorded one when it was stopped.
    #[test]
    fn spec_11_4_1_devtools_record_and_replay() {
        use crate::devtools::{Command, Pane};
        let exe = shell_exe();
        let mut shell = headless_shell(Some(exe), 800.0, 600.0, 1.0).unwrap();
        let game = shell.open_tab(Some(local("game")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.toggle_devtools();
        shell.set_devtools_pane(Pane::Recording);
        assert!(shell
            .devtools_lines()
            .iter()
            .any(|l| l.command == Some(Command::StartRecording)));
        shell.devtools_run(Command::StartRecording);
        let path = shell.recording().expect("recording");
        assert!(path.starts_with(shell.recordings_dir()));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(game), "running");
        shell.key(0x2C, true, 0, false);
        shell.key(0x2C, false, 0, false);
        settle(&mut shell, 6, TIMEOUT).unwrap();
        let last = shell.tab_display_list(game);
        shell.devtools_run(Command::StopRecording);
        assert!(shell.recording().is_none());
        // The writer sends in order: once the tab has answered a tick sent
        // after the stop (a key makes one due), the file is complete.
        shell.key(0x04, true, 0, false);
        shell.key(0x04, false, 0, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let size = std::fs::metadata(&path).map_or(0, |m| m.len());
        assert!(size > 0, "{}", path.display());
        assert!(shell
            .devtools_lines()
            .iter()
            .any(|l| l.command == Some(Command::Replay(path.clone()))));
        shell.devtools_run(Command::Replay(path.clone()));
        let replay = shell.active_tab().unwrap();
        assert_ne!(replay, game);
        let deadline = Instant::now() + TIMEOUT;
        while !shell.tab_title(replay).starts_with("Uppspelning klar") {
            assert!(Instant::now() < deadline, "{}", shell.tab_status(replay));
            assert!(!shell.tab_terminal(replay), "{}", shell.tab_status(replay));
            shell.tick();
            if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(100)) {
                shell.handle(m);
            }
        }
        assert_eq!(shell.tab_display_list(replay), last, "the same session");
        shell.shutdown();
        let _ = std::fs::remove_file(&path);
    }

    /// SPEC-9.1.3, SPEC-9.6.1 (granskning 0007:5): a tab process reports
    /// its sandbox to the shell before its load is answered, and the chrome
    /// shows a sandbox that is not whole. A real tab process here reports
    /// the probe's lockdown, with a marker only if that is not whole. A
    /// report that a layer failed, the first the shell handles for its
    /// process, puts "sandlåda: delvis" in the chrome and the detail in the
    /// tab's log; the tab's own report after it, and a whole one claimed
    /// after the load, are ignored and logged: only the first report before
    /// any page code ran counts. A thread-backed tab has no process to
    /// report and no marker.
    #[test]
    fn spec_9_1_3_sandbox_state_in_the_chrome() {
        use crate::sandbox::{Report, MARKER_PARTIAL};
        let exe = shell_exe();
        let mut shell = headless_shell(Some(exe.clone()), 800.0, 600.0, 1.0).unwrap();
        let real = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(real), "running");
        let report = shell.tab_sandbox(real).expect("the process reported");
        if cfg!(target_os = "linux") {
            let probe = crate::process::probe_process(&exe).unwrap();
            assert!(
                probe.starts_with(&format!("sandbox: {report}\n")),
                "{probe}"
            );
        }
        let marked = |shell: &mut crate::shell::Shell| -> Vec<String> {
            texts(&shell.chrome_display_list())
                .into_iter()
                .filter(|t| t.starts_with("sandlåda"))
                .collect()
        };
        assert_eq!(
            marked(&mut shell),
            report
                .marker()
                .map(String::from)
                .into_iter()
                .collect::<Vec<_>>()
        );

        // Another tab: once the loader has answered, its process is started
        // and loading; a report that a layer failed is handled first.
        let tab = shell.open_tab(Some(local("hello")));
        loop {
            let m = shell
                .inbox()
                .recv_timeout(TIMEOUT)
                .expect("the loader answers");
            let page =
                matches!(&m, Incoming::Load(crate::page::Done::Page { tab: t, .. }) if *t == tab);
            shell.handle(m);
            if page {
                break;
            }
        }
        assert_eq!(shell.tab_status(tab), "loading");
        let partial = Report {
            layers: vec!["seccomp allowlist".into()],
            warnings: vec!["landlock: Operation not supported (os error 95)".into()],
        };
        let generation = shell.tab_generation(tab);
        let report_of = |shell: &mut crate::shell::Shell, r: &Report| {
            shell.handle(Incoming::Tab(
                tab,
                generation,
                Inbound::Message(ToShell::Sandbox(r.clone())),
            ));
        };
        report_of(&mut shell, &partial);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let shown = shell.tab_sandbox(tab).unwrap();
        assert_eq!(shown.warnings, partial.warnings, "the tab's own came later");
        assert_eq!(shown.marker(), Some(MARKER_PARTIAL));
        assert_eq!(marked(&mut shell), [MARKER_PARTIAL]);
        let logs = shell.tab_logs(tab);
        assert!(
            logs.contains(&format!("[host warn] sandbox: {shown}")),
            "{logs:?}"
        );
        let ignored = |shell: &crate::shell::Shell| {
            shell
                .tab_logs(tab)
                .iter()
                .filter(|l| l.starts_with("[host] sandbox report ignored"))
                .count()
        };
        assert_eq!(ignored(&shell), 1, "the tab's own report");
        // After the load, a whole sandbox claimed changes nothing.
        report_of(
            &mut shell,
            &Report {
                layers: vec!["seccomp allowlist".into()],
                warnings: vec![],
            },
        );
        assert_eq!(shell.tab_sandbox(tab), Some(shown));
        assert_eq!(marked(&mut shell), [MARKER_PARTIAL]);
        assert_eq!(ignored(&shell), 2);
        shell.shutdown();

        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let thread = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_sandbox(thread), None);
        assert!(marked(&mut shell).is_empty());
        shell.shutdown();
    }

    /// A one-path HTTP server for live reload: `/` answers with the
    /// current body, its hash as `ETag` and `max-age=60`, and 304 to a
    /// matching `If-None-Match`; everything else is 404. Counts the
    /// conditional requests.
    struct PageServer {
        port: u16,
        body: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
        conditional: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl PageServer {
        fn start(body: Vec<u8>) -> Self {
            use std::io::{BufRead, BufReader, Write};
            use std::sync::atomic::Ordering;
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let body = std::sync::Arc::new(std::sync::Mutex::new(body));
            let conditional = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let (b, c) = (body.clone(), conditional.clone());
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut reader = BufReader::new(stream);
                    let mut first = String::new();
                    let _ = reader.read_line(&mut first);
                    let mut inm = None;
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                            break;
                        }
                        if let Some((k, v)) = line.split_once(':') {
                            if k.eq_ignore_ascii_case("if-none-match") {
                                inm = Some(v.trim().to_string());
                            }
                        }
                    }
                    let path = first.split(' ').nth(1).unwrap_or("").to_string();
                    let body = b.lock().unwrap().clone();
                    let etag = format!("\"{}\"", &hex(&vy_runtime::sha256(&body))[..16]);
                    let mut out = reader.into_inner();
                    let head = if path != "/" {
                        "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                            .to_string()
                    } else if inm.is_some() {
                        c.fetch_add(1, Ordering::SeqCst);
                        if inm.as_deref() == Some(etag.as_str()) {
                            format!("HTTP/1.1 304 Not Modified\r\nETag: {etag}\r\nCache-Control: max-age=60\r\nConnection: close\r\n\r\n")
                        } else {
                            String::new()
                        }
                    } else {
                        String::new()
                    };
                    if !head.is_empty() {
                        let _ = out.write_all(head.as_bytes());
                        continue;
                    }
                    let _ = out.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/vy-package+zstd\r\nContent-Length: {}\r\nETag: {etag}\r\nCache-Control: max-age=60\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    );
                    let _ = out.write_all(&body);
                }
            });
            Self {
                port,
                body,
                conditional,
            }
        }
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    /// The hello page as a package whose manifest is named `name`.
    fn hello_package(name: &str) -> Vec<u8> {
        let wasm = std::fs::read(module_path("hello")).unwrap();
        let draft_path = root().join("conformance/manifests/hello.json");
        let draft = Draft::from_json(&std::fs::read_to_string(&draft_path).unwrap()).unwrap();
        let inputs = draft.load_resources(draft_path.parent().unwrap()).unwrap();
        let mut manifest = draft.finish(&wasm, &inputs);
        manifest.name = name.into();
        manifest.sign(&SigningKey::from_seed(&[5; 32]));
        vy_manifest::Package {
            manifest,
            module: wasm,
            resources: inputs.into_iter().map(|i| i.bytes).collect(),
        }
        .pack()
        .unwrap()
    }

    /// SPEC-7.4.3, SPEC-7.4.5: the chrome says why a fetched page is
    /// restricted, in Swedish beside the marker, from the fetch's own
    /// reason (`Fetched::restriction`): through the loader for a signed
    /// page whose origin serves no key file, and for a first visit whose
    /// `_vy.<host>` has no TXT record; the tab's log keeps the detail. A
    /// local file has no origin to trust and shows the marker alone.
    #[test]
    fn spec_7_4_3_restriction_reason_in_the_chrome() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let shown = |shell: &mut crate::shell::Shell| texts(&shell.chrome_display_list());

        // Fetched through the loader: no /.well-known/vy-key on the origin.
        let server = PageServer::start(hello_package("Utan nyckelfil"));
        let address = format!("vy://127.0.0.1:{}/", server.port);
        let tab = shell.open_tab(Some(Source::parse(&address).unwrap()));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let chrome = shown(&mut shell);
        assert!(
            chrome.contains(&"begränsat läge: nyckelfilen kunde inte hämtas".to_string()),
            "{chrome:?}"
        );
        assert!(
            shell
                .tab_logs(tab)
                .iter()
                .any(|l| l.starts_with("[host info] restricted mode: /.well-known/vy-key")),
            "{:?}",
            shell.tab_logs(tab)
        );

        // A first visit without a TXT record, as the fetch reports it.
        let mut page = trusted_page("hello", &[]);
        page.trusted = false;
        page.restriction = Some(vy_proto::Restriction::DnsNoRecord {
            name: "_vy.hello.example".into(),
        });
        for (_, grant) in &mut page.verdicts {
            *grant = vy_manifest::Grant::Denied;
        }
        let tab = shell.open_tab_loaded(page);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let chrome = shown(&mut shell);
        assert!(
            chrome.contains(&"begränsat läge: nyckeln saknas i DNS".to_string()),
            "{chrome:?}"
        );
        assert!(shell.tab_logs(tab).iter().any(|l| {
            l
            == "[host info] restricted mode: no v=vy1 TXT record at _vy.hello.example (SPEC-7.4.5)"
        }));

        // A local file: the marker alone.
        let file = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(file), "running");
        let chrome = shown(&mut shell);
        assert!(chrome.contains(&"begränsat läge".to_string()), "{chrome:?}");
        assert!(!chrome.iter().any(|t| t.starts_with("begränsat läge:")));
        shell.shutdown();
    }

    /// A page as the fetch gives one SPEC-7.4.7 covers: restricted, no
    /// TXT record at `_vy.hello.example`, signed by the key `key_id`
    /// names, which the origin serves; `net` to its own origin is a
    /// question and the clipboard is denied.
    fn unconfirmed_page(key_id: &str) -> LoadedPage {
        let mut page = trusted_page("hello", &["net=https://hello.example", "clipboard"]);
        page.trusted = false;
        page.restriction = Some(vy_proto::Restriction::DnsNoRecord {
            name: "_vy.hello.example".into(),
        });
        page.unconfirmed = Some(key_id.to_string());
        for (name, grant) in &mut page.verdicts {
            *grant = if *name == "net" {
                vy_manifest::Grant::Ask
            } else {
                vy_manifest::Grant::Denied
            };
        }
        page
    }

    /// SPEC-7.4.3, SPEC-9.2.1: in restricted mode a badge shows what the
    /// page asked for and grants nothing. Before, a click on a muted badge
    /// granted the capability to the page and kept an "allow" for its
    /// origin, whatever the reason for the restriction.
    #[test]
    fn spec_7_4_3_a_badge_grants_nothing_in_restricted_mode() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        // Restricted for a reason SPEC-7.4.7 does not cover.
        let mut page = trusted_page("hello", &["net=https://hello.example", "clipboard"]);
        page.trusted = false;
        page.restriction = Some(vy_proto::Restriction::DnsMismatch {
            name: "_vy.hello.example".into(),
        });
        for (_, grant) in &mut page.verdicts {
            *grant = vy_manifest::Grant::Denied;
        }
        let tab = shell.open_tab_loaded(page);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(shell.question(), None);
        let none = [("net", false), ("clipboard", false)];
        assert_eq!(shell.tab_badges(tab), none);
        shell.toggle_capability(tab, "net");
        shell.toggle_capability(tab, "clipboard");
        assert_eq!(shell.tab_badges(tab), none);
        // Nothing was kept for the origin either: the same page trusted
        // gets the default policy's verdicts.
        let trusted = shell.open_tab_loaded(trusted_page(
            "hello",
            &["net=https://hello.example", "clipboard"],
        ));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(
            shell.tab_badges(trusted),
            [("net", true), ("clipboard", false)]
        );
        assert_eq!(
            shell.question().as_deref(),
            Some(
                "hello.example vill använda urklippet (clipboard). Ett ja gäller sajten tills du tar tillbaka det i adressfältet."
            )
        );
        // A local file: nothing either. Widgets asks for text input and
        // the clipboard.
        let file = shell.open_tab(Some(local("widgets")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let badges = shell.tab_badges(file);
        assert!(!badges.is_empty(), "the file asks for something");
        for (name, _) in badges {
            shell.toggle_capability(file, name);
        }
        assert!(shell.tab_badges(file).iter().all(|(_, granted)| !granted));
        shell.shutdown();
    }

    /// SPEC-7.4.7, SPEC-9.2.1: a page SPEC-7.4.7 covers is asked about
    /// `net` with a question that says its publisher is not confirmed, and
    /// gets it only after a yes. The answer is kept for the origin and the
    /// key: the same page again is not asked, a page of the same origin
    /// signed by another key is, and the origin's own decisions (for a
    /// trusted page) are apart. No other capability can be granted, by a
    /// question or a badge, and the page stays restricted.
    #[test]
    fn spec_7_4_7_the_user_is_asked_and_the_answer_is_kept_for_origin_and_key() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let asked = "Utgivaren av hello.example är inte bekräftad. Får sidor därifrån skicka och ta emot data från sin server?";
        let tab = shell.open_tab_loaded(unconfirmed_page("aaaa"));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(shell.question().as_deref(), Some(asked));
        assert_eq!(
            shell.tab_badges(tab),
            [("net", false), ("clipboard", false)]
        );
        let chrome = texts(&shell.chrome_display_list());
        assert!(
            chrome.contains(&"begränsat läge: nyckeln saknas i DNS".to_string()),
            "{chrome:?}"
        );
        shell.answer_ask(true);
        assert_eq!(shell.question(), None, "one question, and only one");
        assert_eq!(shell.tab_badges(tab), [("net", true), ("clipboard", false)]);
        shell.toggle_capability(tab, "clipboard");
        assert_eq!(shell.tab_badges(tab), [("net", true), ("clipboard", false)]);
        let chrome = texts(&shell.chrome_display_list());
        assert!(
            chrome.contains(&"begränsat läge: nyckeln saknas i DNS".to_string()),
            "still restricted: {chrome:?}"
        );

        // The same origin and key: the answer stands.
        let again = shell.open_tab_loaded(unconfirmed_page("aaaa"));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.question(), None);
        assert_eq!(
            shell.tab_badges(again),
            [("net", true), ("clipboard", false)]
        );
        // Revoked by its badge, for the origin and key from now on.
        shell.toggle_capability(again, "net");
        assert_eq!(
            shell.tab_badges(again),
            [("net", false), ("clipboard", false)]
        );
        let third = shell.open_tab_loaded(unconfirmed_page("aaaa"));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.question(), None);
        assert_eq!(
            shell.tab_badges(third),
            [("net", false), ("clipboard", false)]
        );
        shell.toggle_capability(third, "net");
        assert_eq!(shell.tab_badges(third)[0], ("net", true));

        // Another key at the same origin: asked again.
        let other = shell.open_tab_loaded(unconfirmed_page("bbbb"));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.question().as_deref(), Some(asked));
        assert_eq!(shell.tab_badges(other)[0], ("net", false));
        shell.answer_ask(false);
        assert_eq!(shell.tab_badges(other)[0], ("net", false));

        // A trusted page of the origin has the origin's own decisions,
        // and a "no" for the origin is not taken for the unconfirmed key.
        let trusted = shell.open_tab_loaded(trusted_page(
            "hello",
            &["net=https://hello.example", "clipboard"],
        ));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_badges(trusted)[0], ("net", true));
        shell.toggle_capability(trusted, "net");
        assert_eq!(shell.tab_badges(trusted)[0], ("net", false));
        let fourth = shell.open_tab_loaded(unconfirmed_page("aaaa"));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_badges(fourth)[0], ("net", true));
        shell.shutdown();
    }

    /// SPEC-7.4.7, SPEC-5.2.8, SPEC-9.5.3 (granskning 0048, fynd 4): the
    /// whole way, from the fetch to a request. A page on a host whose
    /// `_vy.<host>` has no record, signed by the key its server publishes,
    /// asking `net` for its own origin: fetched through the loader's own
    /// `page::load`, restricted, and asked about. Before the yes its
    /// request is refused by the main process; after it the request
    /// reaches its server, and a request to another origin is refused.
    #[test]
    fn spec_7_4_7_from_the_fetch_to_a_request() {
        use std::io::{BufRead, BufReader, Write};
        use std::sync::{Arc, Mutex};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let own = format!("https://open.example:{port}");
        let key = SigningKey::from_seed(&[11; 32]);
        let package = {
            let wasm = std::fs::read(module_path("hello")).unwrap();
            let draft_path = root().join("conformance/manifests/hello.json");
            let draft = Draft::from_json(&std::fs::read_to_string(&draft_path).unwrap()).unwrap();
            let inputs = draft.load_resources(draft_path.parent().unwrap()).unwrap();
            let mut manifest = draft.finish(&wasm, &inputs);
            manifest.capabilities.net = Some(vy_manifest::NetRequest {
                origins: vec![own.clone()],
            });
            manifest.sign(&key);
            vy_manifest::Package {
                manifest,
                module: wasm,
                resources: inputs.into_iter().map(|i| i.bytes).collect(),
            }
            .pack()
            .unwrap()
        };
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        {
            let seen = seen.clone();
            let key_file = vy_manifest::key_file(&[key.public()]);
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut reader = BufReader::new(stream);
                    let mut first = String::new();
                    let _ = reader.read_line(&mut first);
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                            break;
                        }
                    }
                    let path = first.split(' ').nth(1).unwrap_or("").to_string();
                    seen.lock().unwrap().push(path.clone());
                    let (status, media, body) = match path.as_str() {
                        "/" => ("200 OK", "application/vy-package+zstd", package.clone()),
                        "/.well-known/vy-key" => {
                            ("200 OK", "text/plain", key_file.clone().into_bytes())
                        }
                        "/.well-known/vy-log" => ("404 Not Found", "text/plain", Vec::new()),
                        _ => ("200 OK", "text/plain", b"ok".to_vec()),
                    };
                    let mut out = reader.into_inner();
                    let _ = out.write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Type: {media}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    );
                    let _ = out.write_all(&body);
                }
            });
        }
        /// `_vy.<host>` has no TXT record at all.
        struct Silent;
        impl vy_proto::TxtResolver for Silent {
            fn txt(&self, _name: &str) -> Result<Vec<String>, vy_proto::DnsError> {
                Ok(Vec::new())
            }
        }
        let dir = std::env::temp_dir().join(format!("vy-unconfirmed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fetcher = vy_proto::test_net::fetcher(
            vy_proto::Options::new(&dir),
            Box::new(Silent),
            port,
            &[
                ("open.example", &["93.184.216.34"]),
                ("other.example", &["93.184.216.35"]),
            ],
        )
        .unwrap();
        let source = Source::parse(&format!("vy://open.example:{port}/")).unwrap();
        let page = crate::page::load(&fetcher, &source).unwrap();
        assert!(!page.trusted);
        assert_eq!(
            page.restriction,
            Some(vy_proto::Restriction::DnsNoRecord {
                name: "_vy.open.example".into()
            })
        );
        assert_eq!(page.unconfirmed, Some(key.public().to_string()));

        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        shell.set_requester(fetcher.requester());
        let tab = shell.open_tab_loaded(page);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(
            shell.question(),
            Some(format!(
                "Utgivaren av open.example:{port} är inte bekräftad. Får sidor därifrån skicka och ta emot data från sin server?"
            ))
        );

        // A request as the tab sends it: refused by the main process (its
        // log says so), or answered by the loader.
        let mut next_id = 0;
        let mut request = |shell: &mut crate::shell::Shell, url: String| -> Result<i32, String> {
            next_id += 1;
            let generation = shell.tab_generation(tab);
            shell.handle(Incoming::Tab(
                tab,
                generation,
                Inbound::Message(ToShell::FetchRequest {
                    id: next_id,
                    method: vy_abi::method::GET,
                    url: url.clone(),
                    body: Vec::new(),
                }),
            ));
            let refused = format!("[host] fetch {next_id}: ");
            if let Some(line) = shell
                .tab_logs(tab)
                .into_iter()
                .find(|l| l.starts_with(&refused))
            {
                return Err(line[refused.len()..].split(' ').next().unwrap().to_string());
            }
            let deadline = Instant::now() + TIMEOUT;
            loop {
                assert!(Instant::now() < deadline, "no answer for {url}");
                match shell.inbox().recv_timeout(Duration::from_millis(20)) {
                    Ok(Incoming::Load(crate::page::Done::Request {
                        tab: t, id, status, ..
                    })) if t == tab && id == next_id => return Ok(status),
                    Ok(other) => shell.handle(other),
                    Err(_) => {}
                }
            }
        };

        assert_eq!(
            request(&mut shell, format!("{own}/rum")),
            Err("E_DENIED".into()),
            "before the yes"
        );
        shell.answer_ask(true);
        assert_eq!(shell.tab_badges(tab), [("net", true)]);
        let before = seen.lock().unwrap().len();
        assert_eq!(request(&mut shell, format!("{own}/rum")), Ok(200));
        assert_eq!(seen.lock().unwrap()[before..], ["/rum".to_string()]);
        let other = format!("https://other.example:{port}/rum");
        assert_eq!(request(&mut shell, other), Err("E_ORIGIN".into()));
        assert_eq!(seen.lock().unwrap().len(), before + 1, "nothing else sent");
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-9.5.3, SPEC-5.2.7: a page's own requests are judged by the
    /// class of the page's own address as its fetch found it
    /// (`Fetched::net_class`, kept in `LoadedPage` and the tab and carried
    /// in `Job::Request` to the tab's request worker). A page loaded from a
    /// private address reaches its own private origin and not loopback; a
    /// page loaded from a public address reaches neither, only a public
    /// origin. A refused request is answered `E_NET` and never connected.
    /// Names resolve as the test says (`vy_proto::test_net`), and every
    /// connection goes to one loopback server that answers in plain HTTP.
    #[test]
    fn spec_9_5_3_page_requests_reach_by_the_page_class() {
        use std::io::{BufRead, BufReader, Write};
        use std::sync::{Arc, Mutex};
        use vy_proto::NetClass;

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let url = |host: &str, path: &str| format!("https://{host}:{port}{path}");
        let key = SigningKey::from_seed(&[9; 32]);

        // hello, signed, asking `net` for every origin below.
        let package = {
            let wasm = std::fs::read(module_path("hello")).unwrap();
            let draft_path = root().join("conformance/manifests/hello.json");
            let draft = Draft::from_json(&std::fs::read_to_string(&draft_path).unwrap()).unwrap();
            let inputs = draft.load_resources(draft_path.parent().unwrap()).unwrap();
            let mut manifest = draft.finish(&wasm, &inputs);
            manifest.capabilities.net = Some(vy_manifest::NetRequest {
                origins: [
                    "lan.example",
                    "127.0.0.1",
                    "rebind.example",
                    "public.example",
                ]
                .iter()
                .map(|h| url(h, ""))
                .collect(),
            });
            manifest.sign(&key);
            vy_manifest::Package {
                manifest,
                module: wasm,
                resources: inputs.into_iter().map(|i| i.bytes).collect(),
            }
            .pack()
            .unwrap()
        };
        // The server: the package, its key file, no key log; anything else
        // is 200. Every request it is sent is recorded as "host path".
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        {
            let seen = seen.clone();
            let key_file = vy_manifest::key_file(&[key.public()]);
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let mut reader = BufReader::new(stream);
                    let mut first = String::new();
                    let _ = reader.read_line(&mut first);
                    let mut host = String::new();
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                            break;
                        }
                        if let Some((k, v)) = line.split_once(':') {
                            if k.eq_ignore_ascii_case("host") {
                                host = v.trim().to_string();
                            }
                        }
                    }
                    let path = first.split(' ').nth(1).unwrap_or("").to_string();
                    seen.lock().unwrap().push(format!("{host} {path}"));
                    let (status, media, body) = match path.as_str() {
                        "/" => ("200 OK", "application/vy-package+zstd", package.clone()),
                        "/.well-known/vy-key" => {
                            ("200 OK", "text/plain", key_file.clone().into_bytes())
                        }
                        "/.well-known/vy-log" => ("404 Not Found", "text/plain", Vec::new()),
                        _ => ("200 OK", "text/plain", b"ok".to_vec()),
                    };
                    let mut out = reader.into_inner();
                    let _ = out.write_all(
                        format!(
                            "HTTP/1.1 {status}\r\nContent-Type: {media}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        )
                        .as_bytes(),
                    );
                    let _ = out.write_all(&body);
                }
            });
        }
        /// Every `_vy.<host>` names the key (SPEC-7.4.5).
        struct Txt(String);
        impl vy_proto::TxtResolver for Txt {
            fn txt(&self, _name: &str) -> Result<Vec<String>, vy_proto::DnsError> {
                Ok(vec![self.0.clone()])
            }
        }
        let dir = std::env::temp_dir().join(format!("vy-page-class-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fetcher = vy_proto::test_net::fetcher(
            vy_proto::Options::new(&dir),
            Box::new(Txt(format!("v=vy1; k={}", key.public()))),
            port,
            &[
                ("lan.example", &["192.168.1.20"]),
                ("rebind.example", &["127.0.0.1"]),
                ("public.example", &["93.184.216.34"]),
            ],
        )
        .unwrap();
        let load = |fetcher: &vy_proto::Fetcher, host: &str| {
            let source = Source::parse(&format!("vy://{host}:{port}/")).unwrap();
            let page = crate::page::load(fetcher, &source).unwrap();
            assert!(page.trusted, "{host}: {:?}", page.restriction);
            page
        };
        let lan = load(&fetcher, "lan.example");
        assert_eq!(lan.net_class, NetClass::Private);
        let public = load(&fetcher, "public.example");
        assert_eq!(public.net_class, NetClass::Public);

        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        shell.set_requester(fetcher.requester());
        let open = |shell: &mut crate::shell::Shell, page: LoadedPage| {
            let tab = shell.open_tab_loaded(page);
            settle(shell, 1, TIMEOUT).unwrap();
            assert_eq!(shell.tab_status(tab), "running");
            // Other origins than its own: a question; the user allows.
            shell.toggle_capability(tab, "net");
            assert_eq!(shell.tab_badges(tab)[0], ("net", true));
            tab
        };
        let lan_tab = open(&mut shell, lan);
        let public_tab = open(&mut shell, public);

        // A request as the tab sends it, and the loader's answer.
        let mut next_id = 0;
        let mut request = |shell: &mut crate::shell::Shell,
                           tab,
                           url: String|
         -> (i32, Vec<String>) {
            next_id += 1;
            let before = seen.lock().unwrap().len();
            let generation = shell.tab_generation(tab);
            shell.handle(Incoming::Tab(
                tab,
                generation,
                Inbound::Message(ToShell::FetchRequest {
                    id: next_id,
                    method: vy_abi::method::GET,
                    url: url.clone(),
                    body: Vec::new(),
                }),
            ));
            let deadline = Instant::now() + TIMEOUT;
            let status = loop {
                assert!(Instant::now() < deadline, "no answer for {url}");
                match shell.inbox().recv_timeout(Duration::from_millis(20)) {
                    Ok(Incoming::Load(crate::page::Done::Request {
                        tab: t, id, status, ..
                    })) if t == tab && id == next_id => break status,
                    Ok(other) => shell.handle(other),
                    Err(_) => {}
                }
            };
            (status, seen.lock().unwrap()[before..].to_vec())
        };
        let e_net = vy_abi::err::E_NET;

        // From the private page: its own private origin, not loopback.
        let own = request(&mut shell, lan_tab, url("lan.example", "/own"));
        assert_eq!(own, (200, vec![format!("lan.example:{port} /own")]));
        for host in ["127.0.0.1", "rebind.example"] {
            let got = request(&mut shell, lan_tab, url(host, "/loopback"));
            assert_eq!(got, (e_net, vec![]), "private page to {host}");
        }

        // From the public page: neither the private origin nor loopback,
        // and its own public origin.
        for host in ["lan.example", "127.0.0.1", "rebind.example"] {
            let got = request(&mut shell, public_tab, url(host, "/elsewhere"));
            assert_eq!(got, (e_net, vec![]), "public page to {host}");
        }
        let own = request(&mut shell, public_tab, url("public.example", "/own"));
        assert_eq!(own, (200, vec![format!("public.example:{port} /own")]));

        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-7.3.2, SPEC-11.4.1: live reload (devtools "Studio") asks the
    /// server of a localhost page every 500 ms on the shell's clock with a
    /// conditional GET, even while the stored manifest is fresh
    /// (`max-age=60`): an unchanged page (304) is left alone, a changed one
    /// is reloaded, and the reload shows the new version.
    #[test]
    fn spec_7_3_2_live_reload_localhost() {
        use crate::devtools::Command;
        use std::sync::atomic::Ordering;
        let server = PageServer::start(hello_package("Version 1"));
        let mut shell = headless_shell(None, 640.0, 400.0, 1.0).unwrap();
        let address = format!("vy://127.0.0.1:{}/", server.port);
        let tab = shell.open_tab(Some(Source::parse(&address).unwrap()));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(shell.tab_title(tab), "Version 1");
        shell.toggle_devtools();
        shell.devtools_run(Command::ToggleLiveReload);
        let wait = |shell: &mut crate::shell::Shell,
                    done: &dyn Fn(&crate::shell::Shell) -> bool| {
            let deadline = Instant::now() + TIMEOUT;
            while !done(shell) {
                assert!(Instant::now() < deadline, "{}", shell.tab_status(tab));
                shell.tick();
                if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(50)) {
                    shell.handle(m);
                }
            }
        };
        // The first check: conditional, answered 304; nothing reloads.
        let generation = shell.tab_generation(tab);
        shell.poll();
        wait(&mut shell, &|_| {
            server.conditional.load(Ordering::SeqCst) >= 1
        });
        shell.advance_clock(crate::devtools::LIVE_RELOAD_MS);
        std::thread::sleep(Duration::from_millis(200));
        shell.drain();
        shell.poll();
        wait(&mut shell, &|_| {
            server.conditional.load(Ordering::SeqCst) >= 2
        });
        std::thread::sleep(Duration::from_millis(200));
        shell.drain();
        assert_eq!(
            shell.tab_generation(tab),
            generation,
            "unchanged: no reload"
        );
        // Not before 500 ms have passed on the shell's clock.
        shell.poll();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(server.conditional.load(Ordering::SeqCst), 2);
        // The page changes on its server: the next check reloads it.
        *server.body.lock().unwrap() = hello_package("Version 2");
        shell.advance_clock(crate::devtools::LIVE_RELOAD_MS);
        shell.poll();
        wait(&mut shell, &|s| s.tab_title(tab) == "Version 2");
        assert!(shell.tab_generation(tab) > generation);
        assert!(shell
            .tab_logs(tab)
            .iter()
            .any(|l| l.contains("live reload")));
        shell.shutdown();
    }

    /// SPEC-A.5.1: Ctrl with Alt is AltGr, a character and not a shortcut:
    /// AltGr+0 (`}`) and AltGr+`+` (`\`) on a Swedish keyboard leave the
    /// zoom alone and reach the address bar as typed text, while Ctrl+0
    /// and Cmd+0 still reset it.
    #[test]
    fn spec_a_5_1_altgr_is_not_a_shortcut() {
        use crate::shell::hid;
        use vy_abi::modifier::{ALT, CTRL, META};
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        shell.open_tab(None);
        shell.zoom_step(1);
        assert_eq!(shell.zoom(), 1.1);
        shell.key(hid::DIGIT0, true, CTRL | ALT, false);
        shell.key(hid::MINUS, true, CTRL | ALT, false);
        assert_eq!(shell.zoom(), 1.1, "AltGr is no zoom shortcut");
        shell.key(hid::L, true, CTRL, false);
        shell.key(hid::DIGIT0, true, CTRL | ALT, false);
        shell.text_input("}");
        assert!(shell.address().text().ends_with('}'));
        shell.key(key::ESCAPE, true, 0, false);
        shell.key(hid::DIGIT0, true, META, false);
        assert_eq!(shell.zoom(), 1.0, "Cmd+0");
        shell.zoom_step(1);
        shell.key(hid::DIGIT0, true, CTRL, false);
        assert_eq!(shell.zoom(), 1.0, "Ctrl+0");
        shell.shutdown();
    }

    /// The right Ctrl key by itself is the page's while the page has the
    /// keyboard: Tassar has one player's jump on it and the other's hand
    /// on W, A, S and D. Held, it turns the shell's own commands off: W
    /// does not close the tab, T opens none, L and F leave the fields
    /// alone, the zoom stays, A selects nothing, and every one of the
    /// keys goes to the page. Copy is still a Ctrl's whichever it is
    /// (SPEC-8.2.4). The left Ctrl, both together, a Ctrl the shell never
    /// saw go down, and the right one while the address field has the
    /// keyboard make every shortcut as ever.
    #[test]
    fn the_right_ctrl_key_alone_is_the_pages() {
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(local("tassar")));
        settle(&mut shell, 12, TIMEOUT).unwrap();
        // The game runs, and Lakrits's jump is held.
        shell.key(key::ENTER, true, 0, false);
        shell.key(key::ENTER, false, 0, false);
        assert!(
            !shell.key(hid::CTRL_RIGHT, true, CTRL, false),
            "to the page"
        );
        for code in [
            hid::W,
            hid::A,
            hid::T,
            hid::L,
            hid::F,
            hid::EQUAL,
            hid::MINUS,
            hid::DIGIT0,
        ] {
            assert!(!shell.key(code, true, CTRL, false), "key {code:#x} down");
            assert!(!shell.key(code, false, CTRL, false), "key {code:#x} up");
        }
        assert_eq!(shell.tab_ids(), vec![tab], "no tab closed, none opened");
        assert_eq!(shell.active_tab(), Some(tab));
        assert_eq!(shell.zoom(), 1.0);
        assert!(!shell.address().focused());
        assert!(shell.selected_text().is_empty(), "A selected nothing");
        // Copy is a Ctrl's whichever it is: with the page's text selected
        // (by the left Ctrl), the right one and C copy it.
        shell.key(hid::CTRL_RIGHT, false, 0, false);
        shell.key(hid::CTRL_LEFT, true, CTRL, false);
        assert!(shell.key(hid::A, true, CTRL, false), "select all");
        shell.key(hid::CTRL_LEFT, false, 0, false);
        assert!(shell.selected_text().contains("Tassar"));
        shell.key(hid::CTRL_RIGHT, true, CTRL, false);
        assert!(shell.key(hid::C, true, CTRL, false), "the shell's copy");
        assert!(shell.clipboard_text().is_some_and(|t| t.contains("Tassar")));
        shell.key(key::ESCAPE, true, CTRL, false);
        assert!(shell.selected_text().is_empty());
        // With the left one too, a chord is a shortcut again.
        shell.key(hid::CTRL_LEFT, true, CTRL, false);
        assert!(shell.key(hid::EQUAL, true, CTRL, false));
        assert_eq!(shell.zoom(), 1.1);
        shell.key(hid::CTRL_LEFT, false, CTRL, false);
        assert!(
            !shell.key(hid::DIGIT0, true, CTRL, false),
            "right alone again"
        );
        assert_eq!(shell.zoom(), 1.1);
        // Let up, and a Ctrl the shell did not see go down: a shortcut.
        shell.key(hid::CTRL_RIGHT, false, 0, false);
        assert!(shell.key(hid::DIGIT0, true, CTRL, false));
        assert_eq!(shell.zoom(), 1.0);
        // In the address field the right Ctrl is a Ctrl like the other.
        shell.key(hid::L, true, CTRL, false);
        assert!(shell.address().focused());
        shell.key(hid::L, false, 0, false);
        shell.key(hid::CTRL_RIGHT, true, CTRL, false);
        assert!(shell.key(hid::T, true, CTRL, false));
        assert_eq!(shell.tab_ids().len(), 2, "Ctrl+T in the address field");
        shell.shutdown();
    }

    /// SPEC-9.6.1: the address bar is the client's: a page that paints
    /// far outside its area (a rectangle from -10 000 to +10 000) colours
    /// the page area only; the chrome keeps its own pixels and draws the
    /// address itself, whatever the page draws; the font scale changes
    /// what the page sees, not the chrome.
    #[test]
    fn spec_9_6_1_chrome_owned_by_client() {
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "dl_begin" (func $dl_begin (result i32)))
                (import "vy" "dl_end" (func $dl_end (result i32)))
                (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32)
                    (drop (call $dl_begin))
                    (drop (call $dl_rect (f32.const -10000) (f32.const -10000) (f32.const 20000) (f32.const 20000) (f32.const 0) (i32.const 0xFF0000FF)))
                    (drop (call $dl_end))
                    i32.const 1)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let dir = std::env::temp_dir().join(format!("vy-chrome-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("red.wasm");
        std::fs::write(&path, &wasm).unwrap();
        let mut shell = headless_shell(None, 640.0, 400.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(Source::File {
            path: path.clone(),
            draft: None,
        }));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let chrome_h = shell.layout().chrome_h as u32;
        let frame = shell.frame().clone();
        let red = [255, 0, 0, 255];
        for y in 0..chrome_h {
            for x in [0, 100, 320, 639] {
                assert_ne!(
                    frame.pixel(x, y),
                    Some(red),
                    "chrome pixel ({x}, {y}) painted by the page"
                );
            }
        }
        for (x, y) in [(0, chrome_h), (320, chrome_h + 100), (639, 399)] {
            assert_eq!(frame.pixel(x, y), Some(red), "page pixel ({x}, {y})");
        }
        assert_eq!(shell.address().committed(), "red.wasm");
        assert!(
            texts(&chrome_for(crate::chrome::PageView::Page, "red.wasm"))
                .contains(&"red.wasm".to_string())
        );
        shell.zoom_step(1);
        assert_eq!(shell.zoom(), 1.1);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let zoomed = shell.frame().clone();
        assert_eq!(zoomed.pixel(320, chrome_h + 100), Some(red));
        assert_eq!(zoomed.pixel(2, 2), frame.pixel(2, 2));
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-11.2.1, SPEC-11.2.2: display lists cross the process boundary
    /// as frames of the per-tab transport (pipes in M3, behind the same
    /// framing a shared-memory ring buffer will carry); a tab process
    /// killed outright leaves the shell and the other tabs untouched: the
    /// dead tab shows the shell's own error view, the other still draws,
    /// and F5 starts a fresh process.
    #[test]
    fn spec_11_2_1_ring_buffer_and_crash_containment() {
        let exe = shell_exe();
        let mut shell = headless_shell(Some(exe), 800.0, 600.0, 1.0).unwrap();
        let a = shell.open_tab(Some(local("game")));
        settle(&mut shell, 3, TIMEOUT).unwrap();
        let b = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert!(shell.tab_frames(b) >= 1);
        shell.kill_tab_process(a);
        let deadline = Instant::now() + TIMEOUT;
        while !shell.tab_status(a).starts_with("gone") {
            assert!(Instant::now() < deadline, "{}", shell.tab_status(a));
            if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(100)) {
                shell.handle(m);
            }
        }
        assert_eq!(shell.tab_status(b), "running", "the other tab is untouched");
        assert!(shell.tab_pid(a).is_none());
        assert!(shell.tab_pid(b).is_some());
        // The dead tab, activated, shows the shell's own view.
        shell.switch_tab(true);
        assert_eq!(shell.active_tab(), Some(a));
        let frame = shell.frame().clone();
        assert_eq!((frame.width, frame.height), (800, 600));
        assert!(texts(&chrome_for(
            crate::chrome::PageView::Stopped {
                reason: "Flikprocessen avslutades.",
                explanation: None,
                can_clear: false,
            },
            "game.wasm"
        ))
        .contains(&"Sidan stannade".to_string()));
        // Back to the live tab: it still answers ticks with frames.
        shell.switch_tab(true);
        assert_eq!(shell.active_tab(), Some(b));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(b), "running");
        // F5 on the dead tab starts a fresh process.
        shell.switch_tab(true);
        shell.reload();
        settle(&mut shell, 3, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(a), "running");
        assert!(shell.tab_pid(a).is_some());
        shell.shutdown();
    }

    /// Drive a recorded or replayed tab process and collect what it sends
    /// until the shutdown's storage answer.
    fn drive_tab(
        exe: &Path,
        record: Option<&Path>,
        replay: Option<&Path>,
        script: &[ToTab],
    ) -> Vec<ToShell> {
        let (sink, inbox) = mpsc::channel::<TabEvent>();
        let conn = spawn_process(exe, 1, channel_sink(sink), record, replay).unwrap();
        if replay.is_none() {
            for m in script {
                assert!(conn.send(m));
            }
        }
        let mut out = Vec::new();
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let now = Instant::now();
            assert!(now < deadline, "tab did not finish: {} messages", out.len());
            match inbox.recv_timeout(deadline - now) {
                Ok((_, Inbound::Message(m))) => {
                    let storage = matches!(m, ToShell::Storage(_));
                    out.push(m);
                    if storage {
                        break;
                    }
                }
                Ok((_, Inbound::Gone { .. })) => break,
                Err(_) => panic!("tab silent"),
            }
        }
        conn.shutdown();
        out
    }

    /// SPEC-11.4.1, SPEC-2.1.5: a recorded tab process has every inbound
    /// frame written to the file by the main process; a tab process fed
    /// that file reproduces the session exactly: the same display lists, byte
    /// for byte, from a page that uses `random` and `now_ms` (the game),
    /// since the random key and every clock reading are part of the
    /// inbound stream.
    #[test]
    fn spec_11_4_1_record_replay() {
        let exe = shell_exe();
        let dir = std::env::temp_dir().join(format!("vy-record-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let record = dir.join("session.vyrec");
        let wasm = std::fs::read(module_path("game")).unwrap();
        let mut load = crate::ipc::LoadRequest {
            sha256: vy_runtime::sha256(&wasm),
            wasm,
            abi_minor: vy_abi::ABI_MINOR,
            memory_max_pages: 64,
            capabilities: 0,
            resources: Vec::new(),
            storage: Vec::new(),
            storage_quota_bytes: 1 << 20,
            net_origins: Vec::new(),
            random: vy_runtime::RandomSource::ChaCha20([42; 32]),
            width: 800,
            height: 600,
            scale: 1.0,
            clock_ms: 1_000,
            clipboard: None,
            identity: crate::ipc::ID_OFF,
        };
        let mut script = vec![ToTab::Load(Box::new(load.clone()))];
        let mut clock = 1_000;
        script.push(ToTab::Tick { clock_ms: clock });
        script.push(ToTab::Event {
            kind: event::KEY_DOWN,
            a: 0x2C,
            b: 0,
            c: 0,
            d: 0,
            clock_ms: clock,
        });
        for _ in 0..12 {
            clock += 17;
            script.push(ToTab::Tick { clock_ms: clock });
        }
        // The shell's ask for the page's storage (SPEC-9.5.4) reaches the
        // tab and stays out of the recording.
        script.push(ToTab::SaveStorage);
        script.push(ToTab::Event {
            kind: event::KEY_DOWN,
            a: key::ESCAPE,
            b: 0,
            c: 0,
            d: 0,
            clock_ms: clock,
        });
        script.push(ToTab::Tick {
            clock_ms: clock + 16,
        });
        script.push(ToTab::Shutdown);
        let recorded = drive_tab(&exe, Some(&record), None, &script);
        let frames = |msgs: &[ToShell]| -> Vec<Vec<u8>> {
            msgs.iter()
                .filter_map(|m| match m {
                    ToShell::Frame { display_list, .. } => Some(display_list.clone()),
                    _ => None,
                })
                .collect()
        };
        let first = frames(&recorded);
        assert!(first.len() >= 10, "{} frames", first.len());
        assert!(first.windows(2).any(|w| w[0] != w[1]), "the game moves");
        let mut file = std::fs::File::open(&record).unwrap();
        let mut kept = 0;
        while let Some(body) = crate::ipc::read_frame(&mut file).unwrap() {
            assert!(!ToTab::is_save_storage(&body), "the ask is not recorded");
            kept += 1;
        }
        assert_eq!(kept, script.len() - 1, "everything else is");
        let replayed = drive_tab(&exe, None, Some(&record), &[]);
        assert_eq!(frames(&replayed), first, "replay reproduces every frame");
        assert_eq!(
            recorded
                .iter()
                .filter(|m| matches!(m, ToShell::Semantic(_)))
                .count(),
            replayed
                .iter()
                .filter(|m| matches!(m, ToShell::Semantic(_)))
                .count()
        );
        // Another key gives another session (the serve's direction is one
        // random byte modulo a few serves, so a handful of keys are tried):
        // the inbound stream, key included, is the session.
        let mut differed = false;
        for seed in 43u8..49 {
            load.random = vy_runtime::RandomSource::ChaCha20([seed; 32]);
            script[0] = ToTab::Load(Box::new(load.clone()));
            let other = drive_tab(&exe, Some(&dir.join("other.vyrec")), None, &script);
            if frames(&other) != first {
                differed = true;
                break;
            }
        }
        assert!(differed, "a different random key, a different serve");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The bash that runs the tools. On Windows `Command::new("bash")` looks
    /// in the system directory before PATH and finds the launcher of the
    /// Windows Subsystem for Linux, which has no distribution to start on a
    /// build machine; Git's bash is on PATH, or where Git installs it.
    fn bash() -> PathBuf {
        if !cfg!(windows) {
            return PathBuf::from("bash");
        }
        let lower = |p: &Path| p.to_string_lossy().to_lowercase();
        let system = std::env::var_os("SystemRoot").map(|root| lower(Path::new(&root)));
        let path = std::env::var_os("PATH").unwrap_or_default();
        let installed = std::env::var_os("ProgramFiles")
            .map(|programs| Path::new(&programs).join("Git").join("bin"));
        std::env::split_paths(&path)
            .filter(|dir| {
                system
                    .as_ref()
                    .is_none_or(|system| !lower(dir).starts_with(system))
            })
            .chain(installed)
            .map(|dir| dir.join("bash.exe"))
            .find(|bash| bash.is_file())
            .expect("bash: the tools are bash scripts (Git for Windows has one)")
    }

    /// SPEC-9.7.1: the same commit, target, toolchain and kind of machine
    /// give the same bytes for every module whatever the checkout's path,
    /// user and time, and the same identity for every package. The working
    /// tree (what `git ls-files --cached --others
    /// --exclude-standard` lists) is copied to two directories at different
    /// depths, and `tools/build_modules.sh` runs in each with its own module
    /// target directories and another time zone: every `.wasm` is byte for
    /// byte the same. A package is reproducible when its unsigned manifest is
    /// (the package identity, SPEC-4.1.2, which names the module's and every
    /// resource's hash), since signing with a fresh key, as
    /// `tools/build_studio.sh` does, changes only the signature: every draft
    /// in `conformance/manifests/` finished over each copy's module and
    /// resources has the same identity, and signed with two keys the packages
    /// differ but unpack to that identity. The release binaries are too slow
    /// to build twice here; CI's `repro` job builds them in two directories
    /// and compares their SHA-256 (docs/RELEASING.md).
    #[test]
    fn spec_9_7_1_reproducible_build() {
        let src = root();
        let listed = std::process::Command::new("git")
            .args([
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ])
            .current_dir(&src)
            .output()
            .expect("git: the test copies the working tree that git lists");
        assert!(listed.status.success(), "git ls-files");
        let base = std::env::temp_dir().join(format!("vy-repro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let copies = [base.join("a/vy"), base.join("b/further/down/vy")];
        for (copy, tz) in copies.iter().zip(["UTC", "Asia/Tokyo"]) {
            for name in listed.stdout.split(|&b| b == 0).filter(|n| !n.is_empty()) {
                let name = std::str::from_utf8(name).unwrap();
                let from = src.join(name);
                if !from.is_file() {
                    continue; // deleted in the working tree
                }
                let to = copy.join(name);
                std::fs::create_dir_all(to.parent().unwrap()).unwrap();
                std::fs::copy(&from, &to).unwrap();
            }
            let built = std::process::Command::new(bash())
                .arg("tools/build_modules.sh")
                .current_dir(copy)
                .env("TZ", tz)
                .env_remove("CARGO_TARGET_DIR")
                .env_remove("CARGO_BUILD_TARGET_DIR")
                .output()
                .unwrap();
            assert!(
                built.status.success(),
                "{}: {}\n{}\n{}",
                copy.display(),
                built.status,
                String::from_utf8_lossy(&built.stdout),
                String::from_utf8_lossy(&built.stderr)
            );
        }

        let names: Vec<String> = std::fs::read_dir(src.join("modules"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.join("Cargo.toml").is_file())
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.len() >= 12, "{names:?}");
        let wasm = |copy: &Path, name: &str| {
            std::fs::read(copy.join(format!("target/wasm/{name}.wasm"))).unwrap()
        };
        let mut differ = Vec::new();
        for name in &names {
            if wasm(&copies[0], name) != wasm(&copies[1], name) {
                differ.push(name.clone());
            }
        }
        assert!(
            differ.is_empty(),
            "modules differ between checkouts: {differ:?}"
        );

        let drafts = src.join("conformance/manifests");
        let mut checked = 0;
        for entry in std::fs::read_dir(&drafts).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            let finish = |copy: &Path| {
                let dir = copy.join("conformance/manifests");
                let draft = Draft::from_json(
                    &std::fs::read_to_string(dir.join(format!("{name}.json"))).unwrap(),
                )
                .unwrap();
                let resources = draft.load_resources(&dir).unwrap();
                let module = wasm(copy, &name);
                let manifest = draft.finish(&module, &resources);
                let resources = resources.into_iter().map(|r| r.bytes).collect();
                vy_manifest::Package {
                    manifest,
                    module,
                    resources,
                }
            };
            let mut a = finish(&copies[0]);
            let mut b = finish(&copies[1]);
            assert_eq!(a.identity(), b.identity(), "{name}: unsigned manifest");
            assert_eq!(
                (&a.module, &a.resources),
                (&b.module, &b.resources),
                "{name}"
            );
            let identity = a.identity();
            a.manifest.sign(&SigningKey::from_seed(&[1; 32]));
            b.manifest.sign(&SigningKey::from_seed(&[2; 32]));
            let (pa, pb) = (a.pack().unwrap(), b.pack().unwrap());
            assert_ne!(pa, pb, "{name}: two keys, two signatures");
            for packed in [pa, pb] {
                let unpacked = vy_manifest::Package::unpack(&packed).unwrap();
                assert_eq!(unpacked.identity(), identity, "{name}");
            }
            checked += 1;
        }
        assert_eq!(checked, names.len(), "a draft per module");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// SPEC-10.2.2, SPEC-2.1.5: the host owns text selection and copies
    /// logical strings, never pixels. On the document page: a drag over a
    /// paragraph selects its text exactly; a shorter drag on its first line
    /// selects a prefix that grows with the drag (glyph granularity from the
    /// renderer's measurements); a drag into the next paragraph takes both,
    /// joined with a line break; Ctrl+C puts that on the clipboard. The
    /// highlight is the shell's overlay: the frame is tinted under it, the
    /// page's own display list is byte for byte what it was, and Escape
    /// restores the pixels. Ctrl+A selects every text node, a press away
    /// from text clears; in a focused field Ctrl+A is the page's.
    #[test]
    fn spec_10_2_2_text_selection() {
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
        use vy_runtime::SemNode;
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(local("document")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        let page = shell.layout().page;
        let sem = shell.tab_semantic(tab);
        let shown = |n: &&SemNode| {
            n.role == vy_abi::role::TEXT
                && n.text.len() > 60
                && n.x >= 0.0
                && n.y >= 0.0
                && n.x + n.w <= page.w
                && n.y + n.h <= page.h
        };
        let paragraphs: Vec<SemNode> = sem.iter().filter(shown).cloned().collect();
        assert!(paragraphs.len() >= 2, "{sem:?}");
        let (a, b) = (&paragraphs[0], &paragraphs[1]);
        let at = |n: &SemNode, dx: f32, dy: f32| (page.x + n.x + dx, page.y + n.y + dy);
        let drag = |shell: &mut crate::shell::Shell, from: (f32, f32), to: (f32, f32)| {
            shell.pointer_move(from.0, from.1);
            shell.pointer_button(button::PRIMARY, true);
            shell.pointer_move((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
            shell.pointer_move(to.0, to.1);
            shell.pointer_button(button::PRIMARY, false);
        };
        let list_before = shell.tab_display_list(tab);
        let frame_before = shell.frame().clone();
        // The whole paragraph, corner to corner.
        drag(&mut shell, at(a, 0.5, 2.0), at(a, a.w - 0.5, a.h - 2.0));
        assert_eq!(shell.selected_text(), a.text);
        // Part of its first line: a proper prefix, longer the further the
        // drag goes, cut at a character boundary.
        drag(&mut shell, at(a, 0.5, 2.0), at(a, a.w * 0.25, 2.0));
        let short = shell.selected_text();
        drag(&mut shell, at(a, 0.5, 2.0), at(a, a.w * 0.5, 2.0));
        let longer = shell.selected_text();
        assert!(!short.is_empty() && a.text.starts_with(&short), "{short:?}");
        assert!(longer.len() > short.len() && a.text.starts_with(&longer));
        assert!(longer.len() < a.text.len(), "the first line only");
        // Into the next paragraph: both, a line break between.
        drag(&mut shell, at(a, 0.5, 2.0), at(b, b.w * 0.3, 2.0));
        let both = shell.selected_text();
        let tail = both.rsplit('\n').next().unwrap();
        assert!(both.starts_with(&format!("{}\n", a.text)), "{both:?}");
        assert!(!tail.is_empty() && b.text.starts_with(tail), "{both:?}");
        // Copied as text.
        assert!(shell.key(hid::C, true, CTRL, false), "the shell's copy");
        assert_eq!(shell.clipboard_text().as_deref(), Some(both.as_str()));
        // The highlight is drawn by the shell over the page: the frame is
        // tinted at the selection's first line, the page's list unchanged.
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let (px, py) = at(a, 1.0, 1.0);
        let tinted = shell.frame().pixel(px as u32, py as u32);
        assert_ne!(tinted, frame_before.pixel(px as u32, py as u32));
        assert_eq!(shell.tab_display_list(tab), list_before);
        // Escape clears it and the pixels are the page's again.
        assert!(
            !shell.key(key::ESCAPE, true, 0, false),
            "Escape reaches the page"
        );
        assert_eq!(shell.selected_text(), "");
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(
            shell.frame().pixel(px as u32, py as u32),
            frame_before.pixel(px as u32, py as u32)
        );
        // Ctrl+A: every text node in document order.
        assert!(shell.key(hid::A, true, CTRL, false));
        let all = crate::selection::selected_text(
            &shell.tab_semantic(tab),
            &crate::selection::all(&shell.tab_semantic(tab)),
        );
        assert_eq!(shell.selected_text(), all);
        assert!(all.contains(&a.text) && all.contains(&b.text));
        // A press away from text clears.
        shell.pointer_move(page.x + page.w - 2.0, page.bottom() - 2.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(shell.selected_text(), "");
        shell.shutdown();

        // In a focused field, Ctrl+A belongs to the page.
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let form = shell.open_tab(Some(local("form")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.key(key::TAB, true, 0, false);
        shell.key(key::TAB, false, 0, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let focused = shell.tab_focus(form).expect("Tab focused a field");
        assert!(shell
            .tab_semantic(form)
            .iter()
            .any(|n| n.id == focused && n.role == vy_abi::role::TEXTBOX));
        assert!(!shell.key(hid::A, true, CTRL, false), "went to the page");
        assert_eq!(shell.selected_text(), "");
        shell.shutdown();
    }

    /// A page with a fixed tree (text 1, button 2, textbox 3, link 4, in
    /// document order) that logs every `FOCUS` it gets as `F<b><a><c>`
    /// (in/out, node, keyboard/pointer) and every `POINTER_DOWN` as `P`,
    /// so a test sees the deliveries themselves, in order.
    fn focus_logger(dir: &Path) -> Source {
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
                (import "vy" "dl_begin" (func $dl_begin (result i32)))
                (import "vy" "dl_end" (func $dl_end (result i32)))
                (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
                (import "vy" "sem_node" (func $sem (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
                (memory (export "memory") 1)
                (data (i32.const 64) "Rubrik")
                (data (i32.const 72) "Skicka")
                (data (i32.const 80) "Namn")
                (data (i32.const 88) "Mer")
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32)
                    (drop (call $dl_begin))
                    (drop (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 50) (f32.const 5) (f32.const 0) (i32.const 0x336699FF)))
                    (drop (call $sem (i32.const 1) (i32.const 0) (i32.const 1) (f32.const 10) (f32.const 10) (f32.const 200) (f32.const 20) (i32.const 64) (i32.const 6)))
                    (drop (call $sem (i32.const 2) (i32.const 0) (i32.const 4) (f32.const 10) (f32.const 40) (f32.const 100) (f32.const 30) (i32.const 72) (i32.const 6)))
                    (drop (call $sem (i32.const 3) (i32.const 0) (i32.const 5) (f32.const 10) (f32.const 80) (f32.const 200) (f32.const 30) (i32.const 80) (i32.const 4)))
                    (drop (call $sem (i32.const 4) (i32.const 0) (i32.const 3) (f32.const 10) (f32.const 120) (f32.const 100) (f32.const 20) (i32.const 88) (i32.const 3)))
                    (drop (call $dl_end))
                    i32.const 1)
                (func (export "vy_event") (param $k i32) (param $a i32) (param $b i32) (param $c i32) (param $d i32) (result i32)
                    (if (i32.eq (local.get $k) (i32.const 10))
                        (then
                            (i32.store8 (i32.const 32) (i32.const 70))
                            (i32.store8 (i32.const 33) (i32.add (i32.const 48) (local.get $b)))
                            (i32.store8 (i32.const 34) (i32.add (i32.const 48) (local.get $a)))
                            (i32.store8 (i32.const 35) (i32.add (i32.const 48) (local.get $c)))
                            (drop (call $log (i32.const 1) (i32.const 32) (i32.const 4)))))
                    (if (i32.eq (local.get $k) (i32.const 2))
                        (then
                            (i32.store8 (i32.const 32) (i32.const 80))
                            (drop (call $log (i32.const 1) (i32.const 32) (i32.const 1)))))
                    i32.const 1)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join("focus.wasm");
        std::fs::write(&path, &wasm).unwrap();
        Source::File { path, draft: None }
    }

    /// The module's own log lines since `from`, without the prefix.
    fn module_logs(shell: &crate::shell::Shell, tab: u32, from: usize) -> Vec<String> {
        shell.tab_logs(tab)[from..]
            .iter()
            .filter_map(|l| l.strip_prefix("[module info] ").map(str::to_string))
            .collect()
    }

    /// SPEC-10.2.1, SPEC-10.3.1: the page's tree goes to the platform
    /// through AccessKit, without a window here: every node with its
    /// platform role, its text as name or value, and its rectangle in
    /// physical window pixels under the page area; the host's focus is the
    /// update's focus (the address field while it is focused, the window
    /// when nothing is); the digest changes with the tree and focus, not
    /// otherwise. Actions: Focus moves the host's focus the way Tab does
    /// (`FOCUS` out and in, `c = 1`), Click presses and releases at the
    /// node's centre (the press moves focus first, `c = 0`), SetValue is
    /// not supported.
    #[test]
    fn spec_10_2_1_accesskit() {
        use crate::a11y::{self, node_id};
        use accesskit::{Action, ActionData, ActionRequest, Role, TreeId};
        let mut shell = headless_shell(None, 800.0, 600.0, 2.0).unwrap();
        let form = shell.open_tab(Some(local("form")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let sem = shell.tab_semantic(form);
        assert!(!sem.is_empty());
        let snap = shell.a11y_snapshot();
        assert_eq!(snap.sem, sem);
        let update = a11y::tree_update(&snap);
        assert_eq!(update.tree.as_ref().unwrap().root, a11y::WINDOW_ID);
        assert_eq!(update.tree_id, TreeId::ROOT);
        assert_eq!(update.focus, a11y::WINDOW_ID, "nothing focused");
        let by_id: std::collections::HashMap<_, _> =
            update.nodes.iter().map(|(i, n)| (*i, n)).collect();
        assert_eq!(update.nodes.len(), sem.len() + 3, "window, address, page");
        assert_eq!(by_id[&a11y::PAGE_ID].role(), Role::Document);
        let page = shell.layout().page;
        for n in &sem {
            let node = by_id[&node_id(n.id)];
            assert_eq!(node.role(), a11y::role_of(n.role), "{n:?}");
            let text = match node.role() {
                Role::Label | Role::TextInput => node.value(),
                _ => node.label(),
            };
            assert_eq!(text.unwrap_or(""), n.text, "{n:?}");
            let b = node.bounds().unwrap();
            assert_eq!(b.x0, f64::from((page.x + n.x) * 2.0));
            assert_eq!(b.y0, f64::from((page.y + n.y) * 2.0));
            assert_eq!(
                node.supports_action(Action::Focus),
                vy_abi::role::is_focusable(n.role)
            );
        }
        let fields: Vec<i32> = sem
            .iter()
            .filter(|n| n.role == vy_abi::role::TEXTBOX)
            .map(|n| n.id)
            .collect();
        assert!(fields.len() >= 2, "{sem:?}");
        // The digest follows what is shown.
        assert_eq!(shell.a11y_snapshot().digest(), snap.digest());
        shell.key(key::TAB, true, 0, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let focused = shell.tab_focus(form).unwrap();
        let snap2 = shell.a11y_snapshot();
        assert_ne!(snap2.digest(), snap.digest());
        assert_eq!(a11y::tree_update(&snap2).focus, node_id(focused));
        shell.key(crate::shell::hid::L, true, vy_abi::modifier::CTRL, false);
        assert_eq!(
            a11y::tree_update(&shell.a11y_snapshot()).focus,
            a11y::ADDRESS_ID
        );
        shell.key(key::ESCAPE, true, 0, false);
        // Focus action on the second field: the host's focus moves there.
        let request = |action, node| ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: node,
            data: None,
        };
        let second = fields[1];
        assert!(shell.a11y_action(&request(Action::Focus, node_id(second))));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_focus(form), Some(second));
        // SetValue is the page's business.
        let mut set = request(Action::SetValue, node_id(second));
        set.data = Some(ActionData::Value("x".into()));
        assert!(!shell.a11y_action(&set));
        assert!(!shell.a11y_action(&request(Action::Focus, node_id(987_654))));
        // Focus on the address field.
        assert!(shell.a11y_action(&request(Action::Focus, a11y::ADDRESS_ID)));
        assert!(shell.address().focused());
        shell.key(key::ESCAPE, true, 0, false);
        shell.shutdown();

        // The deliveries, seen by a page that logs them.
        let dir = std::env::temp_dir().join(format!("vy-a11y-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(focus_logger(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let from = shell.tab_logs(tab).len();
        assert!(shell.a11y_action(&request(Action::Focus, node_id(2))));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert!(shell.a11y_action(&request(Action::Focus, node_id(3))));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert!(
            !shell.a11y_action(&request(Action::Focus, node_id(1))),
            "text is not focusable"
        );
        assert!(shell.a11y_action(&request(Action::Click, node_id(4))));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(
            module_logs(&shell, tab, from),
            ["F121", "F021", "F131", "F030", "F140", "P"],
            "keyboard focus in and out, then a click: focus moves by pointer before the press"
        );
        assert_eq!(shell.tab_focus(tab), Some(4));
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-10.3.1, SPEC-10.3.2: focus is the host's. On the form page,
    /// Tab walks the focusable nodes in document order and wraps to the
    /// first; Shift+Tab walks back and wraps to the last; a press on a
    /// focusable node focuses it and a press elsewhere takes focus away.
    /// The module draws its own focus mark from the deliveries, so its
    /// display list changes with focus. On a page that logs its events the
    /// deliveries themselves: out before in, `c = 1` for keys and `c = 0`
    /// for the pointer, and the focus change before the press.
    #[test]
    fn spec_10_3_1_focus_order() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let form = shell.open_tab(Some(local("form")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let order: Vec<i32> = shell
            .tab_semantic(form)
            .iter()
            .filter(|n| vy_abi::role::is_focusable(n.role))
            .map(|n| n.id)
            .collect();
        assert!(order.len() >= 3, "{order:?}");
        let tab_key = |shell: &mut crate::shell::Shell, shift: bool| {
            let m = if shift { vy_abi::modifier::SHIFT } else { 0 };
            shell.key(key::TAB, true, m, false);
            shell.key(key::TAB, false, m, false);
            settle(shell, 1, TIMEOUT).unwrap();
            shell.tab_focus(form)
        };
        let unfocused = shell.tab_display_list(form);
        let mut walked = Vec::new();
        for _ in 0..order.len() {
            walked.push(tab_key(&mut shell, false).unwrap());
        }
        assert_eq!(walked, order, "document order");
        assert_ne!(shell.tab_display_list(form), unfocused, "the mark is drawn");
        assert_eq!(tab_key(&mut shell, false), Some(order[0]), "wraps");
        assert_eq!(tab_key(&mut shell, true), order.last().copied(), "back");
        assert_eq!(
            tab_key(&mut shell, true),
            Some(order[order.len() - 2]),
            "back again"
        );
        // Pointer focus.
        let page = shell.layout().page;
        let sem = shell.tab_semantic(form);
        let target = sem.iter().find(|n| n.id == order[1]).unwrap().clone();
        shell.pointer_move(
            page.x + target.x + target.w / 2.0,
            page.y + target.y + target.h / 2.0,
        );
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_focus(form), Some(order[1]));
        let outside = |x: f32, y: f32| {
            !sem.iter().any(|n| {
                vy_abi::role::is_focusable(n.role)
                    && x >= n.x
                    && y >= n.y
                    && x < n.x + n.w
                    && y < n.y + n.h
            })
        };
        let (bx, by) = (0..40)
            .flat_map(|i| (0..40).map(move |j| (i as f32 * 10.0 + 3.0, j as f32 * 10.0 + 3.0)))
            .find(|&(x, y)| outside(x, y) && y < page.h)
            .unwrap();
        shell.pointer_move(page.x + bx, page.y + by);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_focus(form), None, "a press away from it");
        shell.shutdown();

        // The deliveries.
        let dir = std::env::temp_dir().join(format!("vy-focus-{}", std::process::id()));
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(focus_logger(&dir)));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        let from = shell.tab_logs(tab).len();
        for shift in [false, false, false, false, true] {
            let m = if shift { vy_abi::modifier::SHIFT } else { 0 };
            shell.key(key::TAB, true, m, false);
            settle(&mut shell, 1, TIMEOUT).unwrap();
        }
        let page = shell.layout().page;
        // The button (id 2) at (10, 40, 100, 30), pressed with the pointer.
        shell.pointer_move(page.x + 50.0, page.y + 55.0);
        shell.pointer_button(button::PRIMARY, true);
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(
            module_logs(&shell, tab, from),
            [
                "F121", // Tab: in 2
                "F021", "F131", // Tab: out 2, in 3
                "F031", "F141", // Tab: out 3, in 4
                "F041", "F121", // Tab: wraps from 4 to 2
                "F021", "F141", // Shift+Tab: back to 4
                "F040", "F120", "P", // press on 2: out 4, in 2 (pointer), then the press
            ]
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-10.4.1: a page without a semantic tree runs, and the chrome
    /// marks it "otillgänglig" next to the address; a page with a tree is
    /// not marked; the accessibility tree says so too.
    #[test]
    fn spec_10_4_1_inaccessible_marker() {
        let marked = |shell: &mut crate::shell::Shell| {
            texts(&shell.chrome_display_list()).contains(&"otillgänglig".to_string())
        };
        let mut shell = headless_shell(None, 640.0, 400.0, 1.0).unwrap();
        let hello = shell.open_tab(Some(local("hello")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(hello), "running");
        assert!(!marked(&mut shell), "hello has a tree");
        assert!(!shell.a11y_snapshot().inaccessible);
        // A module that draws but registers no node.
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "dl_begin" (func $dl_begin (result i32)))
                (import "vy" "dl_end" (func $dl_end (result i32)))
                (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32)
                    (drop (call $dl_begin))
                    (drop (call $dl_rect (f32.const 10) (f32.const 10) (f32.const 100) (f32.const 50) (f32.const 0) (i32.const 0x2F5BD6FF)))
                    (drop (call $dl_end))
                    i32.const 1)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap();
        let dir = std::env::temp_dir().join(format!("vy-notree-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notree.wasm");
        std::fs::write(&path, &wasm).unwrap();
        let bare = shell.open_tab(Some(Source::File { path, draft: None }));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(bare), "running");
        assert!(shell.tab_semantic(bare).is_empty());
        assert!(marked(&mut shell), "otillgänglig");
        let snap = shell.a11y_snapshot();
        assert!(snap.inaccessible);
        let update = crate::a11y::tree_update(&snap);
        assert!(update
            .nodes
            .iter()
            .any(|(id, n)| *id == crate::a11y::INACCESSIBLE_ID
                && n.value().is_some_and(|v| v.contains("otillgänglig"))));
        // Back to hello: the marker goes with the page.
        shell.switch_tab(true);
        assert_eq!(shell.active_tab(), Some(hello));
        assert!(!marked(&mut shell));
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-13.1.1: cold start to empty window <= 150 ms.
    #[test]
    #[ignore = "M3: needs a window; a tab process's cold start to its first display list is measured by `vy-cli bench`"]
    fn spec_13_1_1_cold_start() {
        todo!()
    }

    /// CPU time of a process in clock ticks, from `/proc` (Linux only).
    fn cpu_ticks(pid: u32) -> Option<u64> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let after = stat.rsplit(')').next()?;
        let fields: Vec<&str> = after.split_whitespace().collect();
        let utime: u64 = fields.get(11)?.parse().ok()?;
        let stime: u64 = fields.get(12)?.parse().ok()?;
        Some(utime + stime)
    }

    /// Resident set of a process in bytes, from `/proc` (Linux only).
    fn rss_bytes(pid: u32) -> Option<u64> {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
        let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
        Some(kb * 1024)
    }

    /// SPEC-13.3.1, SPEC-13.3.2, SPEC-6.2.2, SPEC-9.3.1: ten text tabs
    /// stay within 400 MB of resident memory (the shell and its tab
    /// processes together; asserted in release builds, reported in debug
    /// ones), and a hidden tab runs no frames and spends no CPU, however
    /// much its page animates: the game, hidden behind another tab, gets
    /// no tick and its process's CPU time does not move.
    #[test]
    fn spec_13_3_1_memory_and_background() {
        let exe = shell_exe();
        let mut shell = headless_shell(Some(exe), 800.0, 600.0, 1.0).unwrap();
        let game = shell.open_tab(Some(local("game")));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        // Space serves; from then on the game asks for a frame per frame.
        shell.key(0x2C, true, 0, false);
        shell.key(0x2C, false, 0, false);
        settle(&mut shell, 3, TIMEOUT).unwrap();
        assert!(shell.animating(), "the game asks for frames");
        let mut tabs = vec![game];
        for _ in 0..10 {
            tabs.push(shell.open_tab(Some(local("text"))));
            settle(&mut shell, 1, TIMEOUT).unwrap();
        }
        for t in &tabs {
            assert_eq!(shell.tab_status(*t), "running", "tab {t}");
        }
        assert!(shell.tab_hidden(game));
        let frames_before = shell.tab_frames(game);
        let pid = shell.tab_pid(game).unwrap();
        let ticks_before = cpu_ticks(pid);
        // Drive the active (text) tab for a while; the hidden game gets nothing.
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(400) {
            shell.tick();
            if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(50)) {
                shell.handle(m);
            }
        }
        shell.drain();
        assert_eq!(
            shell.tab_frames(game),
            frames_before,
            "no frames while hidden (SPEC-6.2.1)"
        );
        if let (Some(before), Some(after)) = (ticks_before, cpu_ticks(pid)) {
            assert!(
                after <= before + 1,
                "hidden tab used CPU: {before} -> {after} ticks"
            );
        }
        let mut total = rss_bytes(std::process::id()).unwrap_or(0);
        let mut per_tab = Vec::new();
        for t in &tabs {
            if let Some(r) = shell.tab_pid(*t).and_then(rss_bytes) {
                per_tab.push(r);
                total += r;
            }
        }
        if !per_tab.is_empty() {
            eprintln!(
                "RSS: shell + {} tabs = {:.1} MB (tabs {:.1}-{:.1} MB each)",
                per_tab.len(),
                total as f64 / 1e6,
                per_tab.iter().min().copied().unwrap_or(0) as f64 / 1e6,
                per_tab.iter().max().copied().unwrap_or(0) as f64 / 1e6
            );
            if !cfg!(debug_assertions) {
                assert!(
                    total <= 400 << 20,
                    "{total} bytes for 10 text tabs (SPEC-13.3.1)"
                );
            }
        }
        // Shown again, the game draws once more.
        while shell.active_tab() != Some(game) {
            shell.switch_tab(true);
        }
        assert!(!shell.tab_hidden(game));
        settle(&mut shell, 2, TIMEOUT).unwrap();
        assert!(shell.tab_frames(game) > frames_before);
        shell.shutdown();
    }

    /// A module that does nothing, importing `imports`.
    fn idle_module(imports: &str) -> Vec<u8> {
        wat::parse_str(format!(
            r#"(module
                {imports}
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
        ))
        .unwrap()
    }

    const SPRITE_IMPORT: &str = r#"(import "vy" "dl_sprite"
        (func (param f32 f32 f32 f32 i32 i32 i32 i32 i32 i32) (result i32)))"#;

    /// `wasm` as a local page in `dir`, with a draft that declares `abi`
    /// and has `fallback`, or with no manifest at all.
    fn page_declaring(
        dir: &Path,
        name: &str,
        wasm: &[u8],
        abi: Option<&str>,
        fallback: Option<&str>,
    ) -> Source {
        let path = dir.join(format!("{name}.wasm"));
        std::fs::write(&path, wasm).unwrap();
        let draft = abi.map(|abi| {
            let fallback = fallback
                .map(|f| format!(r#", "fallback": "{f}""#))
                .unwrap_or_default();
            let draft = dir.join(format!("{name}.json"));
            std::fs::write(
                &draft,
                format!(
                    r#"{{"abi": "{abi}", "name": "{name}", "summary": "En testsida.",
                        "lang": "sv", "memory_max": 16, "published": "2026-11-30"{fallback}}}"#
                ),
            )
            .unwrap();
            draft
        });
        Source::File { path, draft }
    }

    /// SPEC-4.3.3, what is not built: a page for a newer client whose
    /// manifest has something this client does not know (here a
    /// capability a later version might add) says that it is made for a
    /// newer client, as one with known fields does. Today it is an
    /// invalid manifest (SPEC-8.1.2), and the spec says so; the client
    /// would have to read `abi`, `name` and `fallback` out of a manifest
    /// it cannot otherwise read.
    #[test]
    #[ignore = "SPEC-4.3.3: a newer manifest with a field this client does not know is shown as invalid, not as a page for a newer client; reading abi, name and fallback out of such a manifest is not built"]
    fn spec_4_3_3_a_newer_page_with_what_this_client_does_not_know_says_so_too() {
        let dir = std::env::temp_dir().join(format!("vy-newer-unknown-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let newer = format!("{}.{}", vy_abi::ABI_MAJOR, vy_abi::ABI_MINOR + 1);
        let page = page_declaring(
            &dir,
            "nyare-med-ljud",
            &idle_module(""),
            Some(&newer),
            Some("# Nyare\n\nReservtexten."),
        );
        let Source::File {
            draft: Some(draft), ..
        } = &page
        else {
            unreachable!()
        };
        let text = std::fs::read_to_string(draft).unwrap();
        std::fs::write(
            draft,
            text.replacen("\"abi\":", "\"capabilities\": {\"audio\": {}}, \"abi\":", 1),
        )
        .unwrap();
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab(Some(page));
        until(&mut shell, |s| s.tab_status(tab).starts_with("rejected"));
        let view = texts(&shell.chrome_display_list());
        for part in ["Sidan är gjord för en nyare Vy", "Reservtexten"] {
            assert!(view.iter().any(|t| t.contains(part)), "{part}: {view:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-4.3.3, SPEC-8.3.1: a package whose manifest declares a later
    /// minor version than the client's is not loaded: the tab is rejected
    /// with both versions in the reason. With a `fallback` the client
    /// shows it, under a line that says the page is made for a newer
    /// client and names the two versions; without one the same is said as
    /// the error. The client's own minor version runs, and a module
    /// rejected for another reason shows its fallback with no such line.
    #[test]
    fn spec_4_3_3_a_page_for_a_newer_client_shows_its_fallback_and_says_so() {
        let dir = std::env::temp_dir().join(format!("vy-newer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let idle = idle_module("");
        let own = format!("{}.{}", vy_abi::ABI_MAJOR, vy_abi::ABI_MINOR);
        let newer = format!("{}.{}", vy_abi::ABI_MAJOR, vy_abi::ABI_MINOR + 1);
        let shown = |shell: &mut crate::shell::Shell| texts(&shell.chrome_display_list());
        let has = |texts: &[String], part: &str| texts.iter().any(|t| t.contains(part));
        let rejected = |s: &crate::shell::Shell, tab| s.tab_status(tab).starts_with("rejected");
        let says =
            format!("Sidan är gjord för en nyare Vy (ABI {newer}; den här klienten har {own})");
        let reason = format!(
            "the manifest declares ABI {newer}; this client has {own} and the page needs a newer one (SPEC-4.3.3)"
        );
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();

        // With a fallback: the fallback, and why it is what is shown.
        let page = page_declaring(
            &dir,
            "nyare",
            &idle,
            Some(&newer),
            Some("# Nyare\\n\\nReservtexten."),
        );
        let tab = shell.open_tab(Some(page));
        until(&mut shell, |s| rejected(s, tab));
        assert!(
            shell.tab_status(tab).contains(&reason),
            "{}",
            shell.tab_status(tab)
        );
        let view = shown(&mut shell);
        for part in [says.as_str(), "Reservtexten"] {
            assert!(has(&view, part), "{part}: {view:?}");
        }
        assert!(!has(&view, "Modulen avvisades"), "{view:?}");
        let note = view.iter().position(|t| t.contains(&says)).unwrap();
        let fallback = view
            .iter()
            .position(|t| t.contains("Reservtexten"))
            .unwrap();
        assert!(
            note < fallback,
            "the line stands above the fallback: {view:?}"
        );

        // Without one: the same said as the error.
        let page = page_declaring(&dir, "nyare-utan", &idle, Some(&newer), None);
        let tab = shell.open_tab(Some(page));
        until(&mut shell, |s| rejected(s, tab));
        let view = shown(&mut shell);
        for part in ["Sidan kräver en nyare Vy", reason.as_str()] {
            assert!(has(&view, part), "{part}: {view:?}");
        }
        assert!(!has(&view, "Modulen avvisades"), "{view:?}");

        // The client's own version runs.
        let page = page_declaring(
            &dir,
            "samma",
            &idle,
            Some(&own),
            Some("# Samma\\n\\nReserv."),
        );
        let tab = shell.open_tab(Some(page));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert!(!has(&shown(&mut shell), "nyare Vy"));

        // The client's own version, rejected for another reason (an
        // import that is none of the ABI's): the fallback alone, with no
        // word of a newer client.
        let foreign = idle_module(r#"(import "vy" "no_such_import" (func))"#);
        let page = page_declaring(
            &dir,
            "samma-avvisad",
            &foreign,
            Some(&own),
            Some("# Avvisad\\n\\nReservtexten."),
        );
        let tab = shell.open_tab(Some(page));
        until(&mut shell, |s| rejected(s, tab));
        let view = shown(&mut shell);
        assert!(
            has(&view, "Reservtexten") && !has(&view, "nyare Vy"),
            "{view:?}"
        );

        // Rejected for what it imports, not for its version: the fallback
        // alone.
        let page = page_declaring(
            &dir,
            "ljuger",
            &idle_module(SPRITE_IMPORT),
            Some("1.0"),
            Some("# Ljuger\\n\\nReservtexten."),
        );
        let tab = shell.open_tab(Some(page));
        until(&mut shell, |s| rejected(s, tab));
        let view = shown(&mut shell);
        assert!(
            has(&view, "Reservtexten") && !has(&view, "nyare Vy"),
            "{view:?}"
        );
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-4.3.4: the client holds a module to the version its manifest
    /// declares: a page that says 1.0 and imports `dl_sprite` is rejected
    /// and the reason names the import and both versions; the same module
    /// under a manifest that says 1.1 runs; and a module opened with no
    /// manifest may use all the client has.
    #[test]
    fn spec_4_3_4_the_client_holds_a_module_to_its_manifest() {
        let dir = std::env::temp_dir().join(format!("vy-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sprite = idle_module(SPRITE_IMPORT);
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();

        let tab = shell.open_tab(Some(page_declaring(
            &dir,
            "ett-noll",
            &sprite,
            Some("1.0"),
            None,
        )));
        until(&mut shell, |s| s.tab_status(tab).starts_with("rejected"));
        assert!(
            shell.tab_status(tab).contains(
                "import vy::dl_sprite is ABI 1.1 but the manifest declares 1.0 (SPEC-4.3.4)"
            ),
            "{}",
            shell.tab_status(tab)
        );
        let view = texts(&shell.chrome_display_list());
        assert!(
            view.iter().any(|t| t.contains("Modulen avvisades")),
            "{view:?}"
        );

        for (name, abi) in [("ett-ett", Some("1.1")), ("utan-manifest", None)] {
            let tab = shell.open_tab(Some(page_declaring(&dir, name, &sprite, abi, None)));
            settle(&mut shell, 1, TIMEOUT).unwrap();
            assert_eq!(shell.tab_status(tab), "running", "{name}");
        }
        // A page of 1.0 imports runs whichever of the two it declares.
        let plain = idle_module("");
        for (name, abi) in [("noll-noll", "1.0"), ("noll-ett", "1.1")] {
            let tab = shell.open_tab(Some(page_declaring(&dir, name, &plain, Some(abi), None)));
            settle(&mut shell, 1, TIMEOUT).unwrap();
            assert_eq!(shell.tab_status(tab), "running", "{name}");
        }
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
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
        use crate::shell::hid;
        use vy_abi::modifier::CTRL;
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

    // ---- granskning 0068 (docs/reviews/0068-vy-id-2.md) ----
    //
    // A test that is ignored is red on the branch and names its finding;
    // it asks for the right behaviour, and turns green when the finding
    // is fixed.

    /// Finding 3. SPEC-G.2.6: the client shows `identity` among what a
    /// page has been given while it is granted. This client grants it
    /// to nobody (SPEC-G.2.1, and the question is not built), and a
    /// click on the badge turns it to "granted" all the same: the store
    /// keeps nothing and the page is told nothing, but the address
    /// field now says that the page knows who the user is.
    #[test]
    fn review_0068_the_identity_badge_never_says_granted() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab_loaded(trusted_page("intyg", &[]));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(shell.question(), None, "nothing is asked at load");
        assert_eq!(shell.tab_badges(tab), [("identity", false)]);
        // The click on the badge (SPEC-9.2.1), through the window's own
        // path: where the badge is drawn.
        let _ = shell.frame();
        let badge = shell.layout().badges[0].1;
        shell.pointer_move(badge.x + 3.0, badge.y + 3.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        assert_eq!(
            shell.tab_badges(tab),
            [("identity", false)],
            "the badge says what the page has"
        );
        shell.shutdown();
    }

    /// Finding 4. What the reference page tells the user in this client
    /// today. Nobody has been asked anything and the manifest does ask
    /// for `identity`, and the page says, of the two things it knows
    /// `E_DENIED` from `id_sign` to mean (SPEC-G.2.2), that the manifest
    /// does not ask or that the user has said no before, and where to
    /// take the no back. Neither is so, and the place it points to is
    /// the badge of finding 3.
    #[test]
    fn review_0068_intyg_says_nothing_untrue_in_the_client_with_a_window() {
        let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
        let tab = shell.open_tab_loaded(trusted_page("intyg", &[]));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        // The button, where the suite's cases press it.
        let page = shell.layout().page;
        shell.pointer_move(page.x + 140.0, page.y + 187.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
        settle(&mut shell, 2, TIMEOUT).unwrap();
        let said: Vec<String> = shell
            .tab_semantic(tab)
            .into_iter()
            .map(|n| n.text)
            .collect();
        assert!(
            said.iter().any(|t| t.contains("intyg")) && said.len() >= 5,
            "the page answered the press: {said:?}"
        );
        assert_eq!(shell.question(), None, "the client asked nothing");
        for untrue in ["svarat nej tidigare", "Ett nej tar du tillbaka"] {
            assert!(
                said.iter().all(|t| !t.contains(untrue)),
                "the page says {untrue:?}: {said:?}"
            );
        }
        shell.shutdown();
    }
}
