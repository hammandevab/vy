//! The built binary: `abi-dump` prints the frozen listing (SPEC-5.3.5),
//! `conformance --stats` what a case's frames cost (SPEC-12.2.4), and
//! `--tab` serves as a tab process. This integration test is also
//! what makes `cargo test` build the binary the unit tests spawn for the
//! shell cases of the conformance suite.

use std::io::Write;
use std::process::{Command, Stdio};

/// SPEC-5.3.5: the binary's `abi-dump` is `docs/ABI-1.0.md`.
#[test]
fn abi_dump_matches_the_frozen_listing() {
    let out = Command::new(env!("CARGO_BIN_EXE_vy-cli"))
        .arg("abi-dump")
        .output()
        .unwrap();
    assert!(out.status.success());
    let expected = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/ABI-1.0.md"
    ))
    .unwrap();
    assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
}

/// SPEC-9.1.1: `vy-cli --tab` is a tab process: it answers a tick on an
/// unloaded page with `Idle` and leaves when its input ends.
#[test]
fn tab_mode_serves_the_protocol() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vy-cli"))
        .arg("--tab")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let tick = vy_shell::ipc::ToTab::Tick { clock_ms: 0 }.encode();
    {
        let stdin = child.stdin.as_mut().unwrap();
        vy_shell::ipc::write_frame(stdin, &tick).unwrap();
        stdin.flush().unwrap();
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let mut cursor = std::io::Cursor::new(out.stdout);
    let body = vy_shell::ipc::read_frame(&mut cursor).unwrap().unwrap();
    assert_eq!(
        vy_shell::ipc::ToShell::decode(&body).unwrap(),
        vy_shell::ipc::ToShell::Idle
    );
    assert_eq!(vy_shell::ipc::read_frame(&mut cursor).unwrap(), None);
}

/// SPEC-12.2.4: `vy-cli conformance --stats <prefix>` runs the cases whose
/// names start with the prefix and prints, under each, what its frames
/// cost, and last the costliest frame of the run against the budget.
#[test]
fn conformance_stats_prints_the_costliest_frame() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let out = Command::new(env!("CARGO_BIN_EXE_vy-cli"))
        .args(["conformance", "--stats", "--root", root, "hello-800x600@"])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{text}");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        5,
        "two cases, their stats, the summary: {text}"
    );
    assert!(lines[0].starts_with("ok    hello-800x600@1 "), "{text}");
    assert!(
        lines[1].starts_with("      frames   1  costliest ") && lines[1].contains("(frame 1, "),
        "{text}"
    );
    assert!(lines[2].starts_with("ok    hello-800x600@2 "), "{text}");
    assert!(
        lines[4].starts_with("costliest frame: hello-800x600@")
            && lines[4].contains(" fuel of 8000000 ("),
        "{text}"
    );
    // Without the flag the output is as it was: one line a case.
    let out = Command::new(env!("CARGO_BIN_EXE_vy-cli"))
        .args(["conformance", "--root", root, "hello-800x600@1"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(String::from_utf8(out.stdout).unwrap().lines().count(), 1);
}

/// SPEC-4.3.4: `check-abi` prints the lowest ABI version the module needs,
/// 1.0 for a module of 1.0 imports and 1.1 for one that imports
/// `dl_sprite`, and judges a module, which comes with no manifest, by the
/// client's own version: both pass.
#[test]
fn spec_4_3_4_check_abi_says_what_the_module_needs() {
    let module = |imports: &str| {
        let wat = format!(
            r#"(module
                {imports}
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
        );
        wat::parse_str(wat).unwrap()
    };
    let dir = std::env::temp_dir().join(format!("vy-check-abi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, imports, says) in [
        (
            "one-zero.wasm",
            r#"(import "vy" "dl_image" (func (param f32 f32 f32 f32 i32 i32) (result i32)))"#,
            "ABI 1.0: OK",
        ),
        (
            "one-one.wasm",
            r#"(import "vy" "dl_image" (func (param f32 f32 f32 f32 i32 i32) (result i32)))
               (import "vy" "dl_sprite"
                   (func (param f32 f32 f32 f32 i32 i32 i32 i32 i32 i32) (result i32)))"#,
            "ABI 1.1: OK",
        ),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, module(imports)).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_vy-cli"))
            .arg("check-abi")
            .arg(&path)
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(out.status.success(), "{name}: {text}");
        assert_eq!(text.lines().last(), Some(says), "{name}: {text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-9.3.9: a module with nothing counted is said to have none, not "0
/// in function 0" (granskning 0129).
#[test]
fn spec_9_3_9_check_abi_says_none_for_nothing_counted() {
    let wat = r#"(module
        (memory (export "memory") 1)
        (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
        (func (export "vy_frame") (param i32) (result i32) i32.const 0)
        (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
        (func (export "vy_resize") (param i32 i32 f32))
        (func (export "vy_suspend") (result i32) i32.const 0)
        (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#;
    let path = std::env::temp_dir().join(format!("vy-check-abi-none-{}.wasm", std::process::id()));
    std::fs::write(&path, wat::parse_str(wat).unwrap()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_vy-cli"))
        .arg("check-abi")
        .arg(&path)
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{text}");
    assert!(
        text.starts_with("branches (SPEC-9.3.9): none in any function, 0 squared, 0 in all"),
        "{text}"
    );
    let _ = std::fs::remove_file(&path);
}

/// SPEC-9.3.9: `check-abi` says what the client counts before it compiles,
/// and refuses a module the client refuses, with the client's own words
/// (granskning 0129, fynd 3): a function of 4 097 `loop`s, named
/// `game_step` in the name section.
#[test]
fn spec_9_3_9_check_abi_refuses_what_the_client_refuses() {
    let module_with = |loops: usize, import: &str| {
        let wat = format!(
            r#"(module
                {import}
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 1024)
                (func $game_step {}))"#,
            "(loop) ".repeat(loops)
        );
        wat::parse_str(wat).unwrap()
    };
    let module = |loops: usize| module_with(loops, "");
    let dir = std::env::temp_dir().join(format!("vy-check-abi-9-3-9-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for loops in [4096, 4097] {
        let wasm = module(loops);
        let path = dir.join(format!("loops-{loops}.wasm"));
        std::fs::write(&path, &wasm).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_vy-cli"))
            .arg("check-abi")
            .arg(&path)
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let first = format!("branches (SPEC-9.3.9): {loops} in function 6 at most");
        assert!(text.starts_with(&first), "{text}");
        let client = vy_runtime::Runtime::load(
            &wasm,
            &vy_runtime::sha256(&wasm),
            vy_runtime::Options::default(),
        );
        if loops == 4096 {
            assert!(client.is_ok());
            assert!(out.status.success(), "{text}");
            assert_eq!(text.lines().last(), Some("ABI 1.0: OK"), "{text}");
        } else {
            let Err(refused) = client else {
                panic!("the client compiled 4 097 loops")
            };
            assert!(!out.status.success(), "{text}");
            assert_eq!(text.lines().last(), Some(refused.to_string().as_str()));
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(
                lines[lines.len() - 2],
                "ABI 1.0: OK, but this client refuses to compile the module:"
            );
            assert!(!lines.contains(&"ABI 1.0: OK"), "{text}");
            assert!(
                text.contains(r#"function 6 ("game_step") has 4097"#),
                "{text}"
            );
            // With an ABI problem too: the problem, then the client's own
            // refusal (granskning 0131:5).
            let both = module_with(loops, r#"(import "vy" "nothing" (func))"#);
            std::fs::write(&path, both).unwrap();
            let out2 = Command::new(env!("CARGO_BIN_EXE_vy-cli"))
                .arg("check-abi")
                .arg(&path)
                .output()
                .unwrap();
            let text2 = String::from_utf8(out2.stdout).unwrap();
            let lines2: Vec<&str> = text2.lines().collect();
            assert!(!out2.status.success(), "{text2}");
            let n = lines2.len();
            assert!(
                lines2[n - 3].contains("unknown import vy::nothing"),
                "{text2}"
            );
            assert_eq!(
                lines2[n - 2],
                "This client also refuses to compile the module:"
            );
            assert!(
                lines2[n - 1].contains(r#"function 7 ("game_step") has 4097"#),
                "{text2}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
