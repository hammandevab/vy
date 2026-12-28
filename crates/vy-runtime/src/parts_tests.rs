//! What the parts of a frame cost (`Options::marks`, `Runtime::parts`):
//! a tool's measure, that a client never takes.

use super::*;

/// A page whose frame marks `a`, works, marks `b`, works four times as
/// long, marks `a` again and logs a line of its own. How much it works is
/// `turns`.
fn page(turns: u32) -> Vec<u8> {
    let work = |n: u32| {
        format!(
            "(local.set $i (i32.const {n}))
             (loop $l (br_if $l (local.tee $i (i32.sub (local.get $i) (i32.const 1)))))"
        )
    };
    let (one, four) = (work(turns), work(4 * turns));
    wat::parse_str(format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 2)
            (data (i32.const 0) "span: a")
            (data (i32.const 16) "span: b")
            (data (i32.const 32) "spans are no marks")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) (local $i i32)
                (drop (call $log (i32.const 0) (i32.const 0) (i32.const 7)))
                {one}
                (drop (call $log (i32.const 0) (i32.const 16) (i32.const 7)))
                {four}
                (drop (call $log (i32.const 0) (i32.const 0) (i32.const 7)))
                {one}
                (drop (call $log (i32.const 1) (i32.const 32) (i32.const 18)))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
    .unwrap()
}

fn run(wasm: &[u8], marks: bool) -> Runtime {
    let options = Options {
        marks,
        ..Options::default()
    };
    let mut rt = Runtime::load(wasm, &sha256(wasm), options).unwrap();
    rt.init(100, 100, 1.0).unwrap();
    rt.frame().unwrap();
    rt
}

#[test]
fn the_parts_are_the_frame() {
    let rt = run(&page(10_000), true);
    let parts = rt.parts();
    let names: Vec<&str> = parts.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["", "a", "b", "(marks)"]);
    let sum: u64 = parts.iter().map(|(_, fuel)| fuel).sum();
    assert_eq!(sum, rt.last_frame().fuel);
    // `a` works twice 10 000 turns and `b` 40 000: twice as much, but
    // for the line it logs.
    let (a, b) = (parts[1].1, parts[2].1);
    assert!(
        b > 40_000 && (b as f64 / a as f64 - 2.0).abs() < 0.05,
        "{a} {b}"
    );
}

/// The same frame twice is the same to the last unit, and a mark is not a
/// line of the log; what only looks like one is.
#[test]
fn marks_are_kept_apart_from_the_log() {
    let wasm = page(10);
    let mut rt = run(&wasm, true);
    let first = rt.parts();
    rt.frame().unwrap();
    assert_eq!(rt.parts(), first);
    let lines: Vec<&str> = rt.logs().iter().map(|l| l.message.as_str()).collect();
    assert_eq!(lines, ["spans are no marks"; 2]);
}

/// An error is a line of the log whatever it begins with: a mark hides
/// nothing that went wrong.
#[test]
fn an_error_is_never_a_mark() {
    let said = |level: i32| {
        let wat = format!(
            r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 2)
            (data (i32.const 0) "span: a")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (call $log (i32.const {level}) (i32.const 0) (i32.const 7)))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
        );
        let rt = run(&wat::parse_str(wat).unwrap(), true);
        (rt.logs().len(), rt.parts().len())
    };
    assert_eq!(said(vy_abi::level::DEBUG), (0, 3));
    assert_eq!(said(vy_abi::level::ERROR), (1, 0));
}

/// A client does not keep them: there `log` is as SPEC-5.2.1 says of every
/// line, and the frame costs the same.
#[test]
fn a_client_logs_a_mark_as_any_line() {
    let wasm = page(10);
    let (tool, client) = (run(&wasm, true), run(&wasm, false));
    assert!(client.parts().is_empty());
    assert_eq!(client.logs().len(), 4);
    assert_eq!(client.logs()[0].message, format!("{MARK}a"));
    assert_eq!(tool.last_frame().fuel, client.last_frame().fuel);
}
