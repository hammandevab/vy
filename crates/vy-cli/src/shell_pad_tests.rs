//! The shell's part of the gamepad (SPEC appendix L.33): which page may
//! have it, when it is taken back, and what is told before a frame. The
//! gamepads themselves are read in `vy_shell::pad`, with its own tests.

use std::path::Path;
use std::time::Duration;
use vy_abi::pad;
use vy_shell::headless::{headless_shell, settle};
use vy_shell::pad::Read;
use vy_shell::page::Source;
use vy_shell::shell::Shell;

const TIMEOUT: Duration = Duration::from_secs(60);

/// A page that logs "pad " and the buttons of each `PAD` as four
/// hexadecimal digits, whose manifest says ABI 1.`minor`.
fn page(dir: &Path, minor: u32) -> Source {
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "pad ")
            (data (i32.const 32) "0123456789abcdef")
            (func $digit (param $at i32) (param $v i32)
                (i32.store8 (local.get $at) (i32.load8_u
                    (i32.add (i32.const 32) (i32.and (local.get $v) (i32.const 15))))))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 13)) (then
                    (call $digit (i32.const 20) (i32.shr_u (local.get 1) (i32.const 12)))
                    (call $digit (i32.const 21) (i32.shr_u (local.get 1) (i32.const 8)))
                    (call $digit (i32.const 22) (i32.shr_u (local.get 1) (i32.const 4)))
                    (call $digit (i32.const 23) (local.get 1))
                    (drop (call $log (i32.const 1) (i32.const 16) (i32.const 8)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(format!("pads-{minor}.wasm"));
    std::fs::write(&path, &wasm).unwrap();
    let draft = dir.join(format!("pads-{minor}.json"));
    std::fs::write(
        &draft,
        format!(
            r#"{{"abi": "1.{minor}", "name": "Pads", "summary": "", "lang": "sv",
                "memory_max": 16, "published": "2026-12-22", "capabilities": {{}},
                "fallback": ""}}"#
        ),
    )
    .unwrap();
    Source::File {
        path,
        draft: Some(draft),
    }
}

/// What tab `id`'s page has been told of the gamepad, since the start.
fn heard(shell: &mut Shell, id: u32) -> Vec<String> {
    for _ in 0..3 {
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
    }
    shell
        .tab_logs(id)
        .iter()
        .filter_map(|l| l.split("pad ").nth(1).map(|l| l.trim().to_string()))
        .collect()
}

fn read(turn: u64, buttons: i32, pressed: i32) -> Read {
    Read {
        turn,
        state: [buttons, 0, 0, 0],
        pressed,
    }
}

/// SPEC-L.33.2 to SPEC-L.33.4: the page that is shown in a window with
/// focus has the gamepad. Another tab, or a window without focus, ends its
/// turn: it is told that the pad is at rest, once, and what is read late
/// in that turn is nobody's.
#[test]
fn spec_l_33_4_the_shown_page_in_a_focused_window_has_the_gamepad() {
    let dir = std::env::temp_dir().join(format!("vy-pads-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let first = shell.open_tab(Some(page(&dir, 9)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(first), "running");
    let turn = shell.pad_turn().expect("shown, with focus");
    assert_eq!(shell.pad_turn(), Some(turn), "the same turn");
    shell.pad_read(read(turn, pad::SOUTH, pad::SOUTH));
    assert_eq!(heard(&mut shell, first), ["0001"]);
    // Pressed and let go between two frames: down in the one, up in the
    // next (SPEC-11.3.14).
    shell.pad_read(read(turn, pad::SOUTH, pad::UP));
    assert_eq!(heard(&mut shell, first), ["0001", "0401", "0001"]);

    // Without focus: at rest, and what comes late is not told.
    shell.set_focused(false);
    assert_eq!(shell.pad_turn(), None);
    shell.pad_read(read(turn, pad::SOUTH, pad::SOUTH));
    assert_eq!(heard(&mut shell, first)[3..], ["0000"]);
    shell.set_focused(true);
    let again = shell.pad_turn().expect("focus is back");
    assert_ne!(again, turn, "a new turn starts without a press");
    shell.pad_read(read(turn, pad::SOUTH, pad::SOUTH));
    assert_eq!(heard(&mut shell, first).len(), 4, "read in the old turn");
    shell.pad_read(read(again, pad::EAST, pad::EAST));
    assert_eq!(heard(&mut shell, first)[4..], ["0002"]);

    // Another tab: the first lets go, and the second has heard nothing.
    let second = shell.open_tab(Some(page(&dir, 9)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let other = shell.pad_turn().expect("the second page's");
    assert_ne!(other, again);
    shell.pad_read(read(again, pad::WEST, pad::WEST));
    assert_eq!(heard(&mut shell, second), [""; 0]);
    shell.pad_read(read(other, pad::NORTH, pad::NORTH));
    assert_eq!(heard(&mut shell, second), ["0008"]);
    // Loaded anew, the page has a turn of its own.
    shell.reload();
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_ne!(shell.pad_turn(), Some(other));
    shell.close_tab(second);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(
        heard(&mut shell, first)[5..],
        ["0000"],
        "told once, when it is shown again at the latest"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-L.33.4: for a page whose manifest says ABI 1.8 no gamepad is even
/// looked at.
#[test]
fn spec_l_33_4_no_gamepad_is_read_for_an_older_page() {
    let dir = std::env::temp_dir().join(format!("vy-pads-old-{}", std::process::id()));
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(page(&dir, 8)));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    assert_eq!(shell.pad_turn(), None);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
