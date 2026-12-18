//! Bränslets prislista, låst (webbvisningen W1, punkt 4 i `docs/webb/W0.md`).
//!
//! The client counts fuel with wasmtime's own price list, which is
//! wasmtime's and not the spec's. A web page cannot ask wasmtime: W0's
//! rewrite (`tools/webb-prov/src/instrument.rs`, built here as it is) makes
//! the page's program count the same fuel itself, into an exported global.
//! These tests run every reference page both ways, through the same rules
//! and the same call order, and compare each export's fuel: `vy_init`,
//! every frame and every event. A new wasmtime that changes the list fails
//! them, instead of giving the client and the web page different counts.
//!
//! The pages are the ones `tools/build_modules.sh` puts in `target/wasm`,
//! as CI builds them before `cargo test`.

// `for_web`, which passes `f32` arguments as bits, is the web page's: its
// imports then have other signatures than the client links.
#[path = "../../../tools/webb-prov/src/instrument.rs"]
#[allow(dead_code)]
mod instrument;

use crate::page::{Engine, Export, SliceMemory, Start};
use crate::{sha256, Error, Host, Options, Runtime, Wasmtime};
use std::path::Path;
use vy_abi::{event, key, limits, modifier};

/// The reference pages: `hello`, the ten of M2 and 12–14 (CLAUDE.md).
const REFERENCE_PAGES: [&str; 14] = [
    "hello",
    "text",
    "dashboard",
    "document",
    "list",
    "form",
    "settings",
    "game",
    "gallery",
    "shop",
    "chat",
    "widgets",
    "sprites",
    "intyg",
];

/// What one call cost, as the engine counted it.
type Log = Vec<(Export, Result<u64, String>)>;

/// The client's engine, with each export's fuel recorded: as wasmtime
/// counts it, or as the rewritten page counts it (its `vy_fuel` global)
/// plus what the rules charged for host work.
struct Counted {
    inner: Wasmtime,
    by_page: bool,
    log: Log,
}

impl Counted {
    fn page_fuel(&mut self) -> i64 {
        self.inner
            .global_i64(instrument::FUEL_EXPORT)
            .expect("the rewritten page exports its fuel")
    }
}

impl Engine for Counted {
    type Memory<'a> = SliceMemory<'a>;

    fn host(&self) -> &Host {
        self.inner.host()
    }

    fn host_mut(&mut self) -> &mut Host {
        self.inner.host_mut()
    }

    fn call(&mut self, export: Export) -> Result<(i32, u64), (Error, u64)> {
        let before = if self.by_page { self.page_fuel() } else { 0 };
        let result = self.inner.call(export);
        let fuel = if self.by_page {
            // The call order took the host's count before the call.
            let page = self.page_fuel() - before;
            u64::try_from(page).expect("fuel only grows") + self.inner.host().host_fuel()
        } else {
            match &result {
                Ok((_, used)) | Err((_, used)) => *used,
            }
        };
        let outcome = match &result {
            Ok(_) => Ok(fuel),
            Err((e, _)) => Err(e.to_string()),
        };
        self.log.push((export, outcome));
        result
    }

    fn memory(&mut self) -> SliceMemory<'_> {
        self.inner.memory()
    }
}

fn run_capped(
    wasm: &[u8],
    by_page: bool,
    drive: fn(&mut Runtime<Counted>),
    memory_max_pages: u32,
) -> Log {
    let options = Options {
        memory_max_pages,
        ..Options::default()
    };
    let mut rt = Runtime::load_with(wasm, &sha256(wasm), options, |start| {
        Ok(Counted {
            inner: Wasmtime::start(start)?,
            by_page,
            log: Vec::new(),
        })
    })
    .unwrap_or_else(|e| panic!("load: {e}"));
    drive(&mut rt);
    std::mem::take(&mut rt.engine.log)
}

/// The same page, counted by wasmtime and by its rewritten self.
fn compare(name: &str, wasm: &[u8], drive: fn(&mut Runtime<Counted>)) -> usize {
    compare_capped(name, wasm, drive, limits::MAX_MEMORY_PAGES)
}

/// As [`compare`], with the page's memory held to `memory_max_pages`.
fn compare_capped(
    name: &str,
    wasm: &[u8],
    drive: fn(&mut Runtime<Counted>),
    memory_max_pages: u32,
) -> usize {
    let rewritten = instrument::instrument(wasm, memory_max_pages, true)
        .unwrap_or_else(|e| panic!("{name}: the rewrite refused the page: {e}"));
    let by_wasmtime = run_capped(wasm, false, drive, memory_max_pages);
    let by_page = run_capped(&rewritten.wasm, true, drive, memory_max_pages);
    assert_eq!(by_wasmtime.len(), by_page.len(), "{name}: calls");
    for (n, (a, b)) in by_wasmtime.iter().zip(&by_page).enumerate() {
        assert_eq!(a, b, "{name}: call {n}, wasmtime against the rewrite");
    }
    assert!(
        matches!(by_wasmtime.first(), Some((Export::Init { .. }, Ok(_)))),
        "{name}: vy_init ran and is compared"
    );
    by_wasmtime.len()
}

/// `vy_init`, frames, and the events a page is given most: Tab and
/// Shift+Tab, the pointer, a key, text, a scroll and a resize.
fn drive(rt: &mut Runtime<Counted>) {
    let _ = rt.init(800, 600, 1.0);
    for _ in 0..3 {
        let _ = rt.frame();
    }
    let center = (40_000, 30_000);
    let events = [
        (event::KEY_DOWN, key::TAB, 0, 0),
        (event::KEY_UP, key::TAB, 0, 0),
        (event::KEY_DOWN, key::TAB, 0, 0),
        (event::KEY_UP, key::TAB, 0, 0),
        (event::KEY_DOWN, key::TAB, modifier::SHIFT, 0),
        (event::KEY_UP, key::TAB, modifier::SHIFT, 0),
        (event::KEY_DOWN, key::ENTER, 0, 0),
        (event::KEY_UP, key::ENTER, 0, 0),
        (event::POINTER_MOVE, center.0, center.1, 0),
        (event::POINTER_DOWN, center.0, center.1, 0),
        (event::POINTER_UP, center.0, center.1, 0),
        (event::SCROLL, 0, -12_000, 0),
        (event::KEY_DOWN, 0x04, 0, 0),
        (event::KEY_UP, 0x04, 0, 0),
        (event::POINTER_LEAVE, 0, 0, 0),
    ];
    for (kind, a, b, c) in events {
        let _ = rt.event(kind, a, b, c, 0);
        let _ = rt.frame();
    }
    let _ = rt.text_input("hej på dig");
    let _ = rt.frame();
    let _ = rt.resize(400, 700, 2.0);
    let _ = rt.frame();
    let _ = rt.suspend();
}

fn reference_page(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/wasm")
        .join(format!("{name}.wasm"));
    std::fs::read(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run tools/build_modules.sh)", path.display()))
}

/// Every reference page costs the same fuel counted by wasmtime and by
/// the rewrite, for `vy_init` and for every frame and event after it.
#[test]
fn review_0120_the_rewrite_counts_what_wasmtime_counts_for_every_reference_page() {
    for name in REFERENCE_PAGES {
        let calls = compare(name, &reference_page(name), drive);
        assert!(calls > 30, "{name}: {calls} calls");
    }
}

/// A page with one of each kind of instruction the reference pages are
/// built from and some they are not: integer and float arithmetic,
/// conversions, every branch, a direct and an indirect call, loads and
/// stores of every width, globals, and the bulk instructions with a size
/// known and unknown when compiled. `vy_frame(n)` runs it `n` times.
fn every_kind(grow: &str) -> Vec<u8> {
    wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 2)
            (table 2 funcref)
            (elem (i32.const 0) $twice $plus_one)
            (global $g (mut i64) (i64.const 7))
            (type $unary (func (param i32) (result i32)))
            (func $twice (param i32) (result i32) (i32.shl (local.get 0) (i32.const 1)))
            (func $plus_one (param i32) (result i32) (i32.add (local.get 0) (i32.const 1)))
            (func $mix (param $n i32) (result i32)
                (local $i i32) (local $x i64) (local $f f32) (local $d f64)
                (local.set $x (global.get $g))
                (local.set $f (f32.const 1.5))
                (local.set $d (f64.const 2.25))
                (block $out
                    (loop $top
                        (br_if $out (i32.ge_u (local.get $i) (local.get $n)))
                        (local.set $x (i64.add (i64.mul (local.get $x) (i64.const 31))
                            (i64.extend_i32_u (local.get $i))))
                        (local.set $x (i64.rotl (i64.xor (local.get $x) (i64.shr_u (local.get $x)
                            (i64.const 7))) (i64.const 3)))
                        (local.set $f (f32.add (f32.mul (local.get $f) (f32.const 1.01))
                            (f32.convert_i32_s (local.get $i))))
                        (local.set $f (f32.sqrt (f32.abs (f32.sub (local.get $f) (f32.const 3.0)))))
                        (local.set $d (f64.div (f64.add (local.get $d) (f64.promote_f32 (local.get $f)))
                            (f64.const 1.5)))
                        (local.set $d (f64.min (f64.floor (local.get $d)) (f64.const 1e9)))
                        (i32.store (i32.const 64) (i32.wrap_i64 (local.get $x)))
                        (i64.store8 (i32.const 70) (local.get $x))
                        (i32.store16 offset=2 (i32.const 72) (i32.trunc_f32_s (local.get $f)))
                        (f64.store (i32.const 80) (local.get $d))
                        (f32.store (i32.const 88) (local.get $f))
                        (local.set $x (i64.add (local.get $x) (i64.load32_u (i32.const 64))))
                        (local.set $x (i64.add (local.get $x) (i64.extend_i32_s
                            (i32.load8_s (i32.const 70)))))
                        (local.set $x (i64.sub (local.get $x) (i64.extend_i32_u
                            (i32.load16_u offset=2 (i32.const 72)))))
                        (if (i32.and (local.get $i) (i32.const 1))
                            (then (local.set $x (i64.add (local.get $x) (i64.const 1))))
                            (else (local.set $x (i64.sub (local.get $x) (i64.const 1)))))
                        (block $a (block $b (block $c
                            (br_table $a $b $c (i32.rem_u (local.get $i) (i32.const 3))))
                            (local.set $x (i64.add (local.get $x) (i64.const 2))))
                            (local.set $x (i64.add (local.get $x) (i64.const 3))))
                        (local.set $x (i64.add (local.get $x) (i64.extend_i32_u
                            (call_indirect (type $unary) (local.get $i)
                                (i32.and (local.get $i) (i32.const 1))))))
                        (local.set $x (select (local.get $x) (i64.const 0)
                            (i32.eqz (i32.eqz (local.get $i)))))
                        (drop (call $twice (i32.popcnt (i32.wrap_i64 (local.get $x)))))
                        (nop)
                        (local.set $i (i32.add (local.get $i) (i32.const 1)))
                        (br $top)))
                (global.set $g (local.get $x))
                (if (f64.lt (local.get $d) (f64.const 0)) (then (return (i32.const -1))))
                (i32.add (i32.wrap_i64 (local.get $x)) (i32.trunc_f64_s (local.get $d))))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (drop (call $mix (i32.const 10)))
                i32.const 0)
            (func (export "vy_frame") (param $n i32) (result i32)
                (drop (call $mix (local.get $n)))
                ;; Bulk: sizes known when compiled and not.
                (memory.fill (i32.const 1024) (i32.const 7) (i32.const 100))
                (memory.fill (i32.const 1024) (i32.const 9) (i32.add (local.get $n) (i32.const 4000)))
                (memory.copy (i32.const 8192) (i32.const 1024) (i32.const 64))
                (memory.copy (i32.const 8192) (i32.const 1024) (i32.mul (local.get $n) (i32.const 100)))
                {grow}
                (drop (memory.size))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (call $mix (local.get 1)))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ))
    .expect("test WAT")
}

/// Frames with different `n`, and events that run the mix.
fn drive_mix(rt: &mut Runtime<Counted>) {
    let _ = rt.init(800, 600, 1.0);
    for _ in 0..4 {
        let _ = rt.frame();
    }
    for a in [0, 1, 5, 40] {
        let _ = rt.event(event::POINTER_MOVE, a, 0, 0, 0);
    }
}

/// Every kind of instruction, and the bulk ones, with a `memory.grow`
/// that succeeds (one page, then a size only known when run).
#[test]
fn review_0120_the_rewrite_counts_what_wasmtime_counts_for_every_kind_of_instruction() {
    let grow = "(drop (memory.grow (i32.const 1))) \
                (drop (memory.grow (i32.and (local.get $n) (i32.const 1))))";
    let calls = compare("every kind", &every_kind(grow), drive_mix);
    assert_eq!(calls, 1 + 4 + 4);
}

/// A `memory.grow` that fails. wasmtime charges the pages of one whose
/// size is a constant of at most 128 whether it succeeds or not, and only
/// when it succeeds for one of a larger or unknown size
/// (`pre_translate_bulk_op`); the rewrite does the same (W0.md's
/// förbehåll, rättat). The memory is held to 3 pages: the first frame's
/// grows succeed, the later ones fail.
#[test]
fn review_0120_the_rewrite_counts_a_failed_grow_as_wasmtime_does() {
    for grow in [
        "(drop (memory.grow (i32.const 1))) (drop (memory.grow (local.get $n)))",
        "(drop (memory.grow (i32.const 100000))) \
         (drop (memory.grow (i32.add (local.get $n) (i32.const 100000))))",
    ] {
        let calls = compare_capped("failed grow", &every_kind(grow), drive_mix, 3);
        assert_eq!(calls, 1 + 4 + 4);
    }
}

/// A read that is refused is paid for (SPEC-9.3.8), and counted the same
/// both ways: the page calls `sem_node` with text that is not UTF-8, which
/// is read and then refused.
#[test]
fn review_0122_the_rewrite_counts_a_paid_refusal_as_wasmtime_does() {
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "sem_node" (func $node
                (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 64) "\ff\fe\ff\fe\ff\fe\ff\fe")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param $n i32) (result i32) (local $i i32)
                (loop $again
                    (drop (call $node (local.get $i) (i32.const 0) (i32.const 4)
                        (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1)
                        (i32.const 64) (i32.const 8)))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $again (i32.lt_u (local.get $i) (i32.add (local.get $n) (i32.const 1)))))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#,
    )
    .expect("test WAT");
    let calls = compare("paid refusal", &wasm, drive_mix);
    assert_eq!(calls, 1 + 4 + 4);
}

/// A page that fills memory `$k` times with a size held in a local
/// (granskning 0125, fynd 1). Through `br_on_null` and `br_on_non_null`
/// the local is the size `$p` on the way that branches and 5 on the way
/// that goes on, so the fill's size is not a constant to cranelift; the
/// rewrite took it as the 5 and charged 5 bytes for `$p`. `$take` says
/// whether the branch is taken. And sizes of 100 bytes, charged with the
/// instructions and checked at the next loop's head or function entry
/// where cranelift sees a constant, and charged and checked after the fill
/// where it does not: `$steady`, set before the loop and read in it, where
/// it is not a constant (the loop's head is not sealed); `$merged`, set on
/// both ways of an `if` by two instructions, not a constant; `$after_loop`,
/// set before a loop that reads it and read after it, a constant again;
/// and `$nested`, the same through a loop in a loop. The memory has
/// `pages`, and `extra` is spliced into the module.
fn sizes_in_locals(pages: u32, extra: &str) -> Vec<u8> {
    wat::parse_str(format!(
        r#"(module
            (memory (export "memory") {pages})
            (global $done (mut i32) (i32.const 0))
            (func $f)
            (elem declare func $f)
            (func $on_null (param $p i32) (param $k i32) (param $take i32)
                (local $n i32) (local $i i32)
                (loop $l
                    (block $b
                        (local.set $n (local.get $p))
                        (br_on_null $b (select (result funcref) (ref.null func) (ref.func $f)
                            (local.get $take)))
                        (drop)
                        (local.set $n (i32.const 5)))
                    (memory.fill (i32.const 0) (i32.const 7) (local.get $n))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (global.set $done (local.get $i))
                    (br_if $l (i32.lt_u (local.get $i) (local.get $k)))))
            (func $on_non_null (param $p i32) (param $k i32) (param $take i32)
                (local $n i32) (local $i i32)
                (loop $l
                    (block $b (result (ref func))
                        (local.set $n (local.get $p))
                        (br_on_non_null $b (select (result funcref) (ref.func $f) (ref.null func)
                            (local.get $take)))
                        (local.set $n (i32.const 5))
                        (ref.func $f))
                    (drop)
                    (memory.fill (i32.const 0) (i32.const 9) (local.get $n))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (global.set $done (local.get $i))
                    (br_if $l (i32.lt_u (local.get $i) (local.get $k)))))
            (func $steady (param $p i32) (param $k i32) (param $take i32)
                (local $n i32) (local $i i32)
                (local.set $n (i32.const 100))
                (loop $l
                    (memory.fill (i32.const 0) (i32.const 3) (local.get $n))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (global.set $done (local.get $i))
                    (br_if $l (i32.lt_u (local.get $i) (local.get $k)))))
            (func $merged (param $p i32) (param $k i32) (param $take i32)
                (local $n i32) (local $i i32)
                (loop $l
                    (if (local.get $take)
                        (then (local.set $n (i32.const 100)))
                        (else (local.set $n (i32.const 100))))
                    (memory.fill (i32.const 0) (i32.const 4) (local.get $n))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (global.set $done (local.get $i))
                    (br_if $l (i32.lt_u (local.get $i) (local.get $k)))))
            (func $fill_after_loop
                (local $n i32)
                (local.set $n (i32.const 100))
                (loop $once (drop (local.get $n)))
                (memory.fill (i32.const 0) (i32.const 5) (local.get $n)))
            (func $fill_nested
                (local $n i32) (local $j i32)
                (local.set $n (i32.const 100))
                (loop $outer
                    (loop $inner (drop (local.get $n)) (br_if $inner (i32.const 0)))
                    (memory.fill (i32.const 0) (i32.const 6) (local.get $n))
                    (local.set $j (i32.add (local.get $j) (i32.const 1)))
                    (br_if $outer (i32.lt_u (local.get $j) (i32.const 2))))
                (memory.fill (i32.const 0) (i32.const 6) (local.get $n)))
            (func $after_loop (param $p i32) (param $k i32) (param $take i32)
                (local $i i32)
                (loop $l
                    (call $fill_after_loop)
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (global.set $done (local.get $i))
                    (br_if $l (i32.lt_u (local.get $i) (local.get $k)))))
            (func $nested (param $p i32) (param $k i32) (param $take i32)
                (local $i i32)
                (loop $l
                    (call $fill_nested)
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (global.set $done (local.get $i))
                    (br_if $l (i32.lt_u (local.get $i) (local.get $k)))))
            (func $all (param $p i32)
                (call $on_null (local.get $p) (i32.const 3) (i32.const 1))
                (call $on_null (local.get $p) (i32.const 2) (i32.const 0))
                (call $on_non_null (local.get $p) (i32.const 3) (i32.const 1))
                (call $on_non_null (local.get $p) (i32.const 2) (i32.const 0))
                (call $steady (local.get $p) (i32.const 3) (i32.const 1))
                (call $merged (local.get $p) (i32.const 3) (i32.const 1))
                (call $merged (local.get $p) (i32.const 2) (i32.const 0))
                (call $after_loop (local.get $p) (i32.const 3) (i32.const 1))
                (call $nested (local.get $p) (i32.const 3) (i32.const 1)))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (call $all (i32.const 1000))
                i32.const 0)
            (func (export "vy_frame") (param $n i32) (result i32)
                (call $all (i32.add (i32.mul (local.get $n) (i32.const 4096)) (i32.const 300)))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (call $all (i32.add (i32.mul (local.get 1) (i32.const 1000)) (i32.const 129)))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024)
            {extra})"#
    ))
    .expect("test WAT")
}

/// Granskning 0125, fynd 1: a size held in a local through `br_on_null`
/// or `br_on_non_null`, branch taken or not, through a loop or an `if`, is
/// charged what wasmtime charges for it.
#[test]
fn review_0125_a_size_through_br_on_null_is_charged_as_wasmtime_charges_it() {
    let calls = compare("br_on_null", &sizes_in_locals(8, ""), drive_mix);
    assert_eq!(calls, 1 + 4 + 4);
}

/// Granskning 0125, fynd 1, as the reviewer ran it: 12 MiB filled a
/// hundred times, through `br_on_null` and through `br_on_non_null`, in
/// one call held to the hard limit; and 100 bytes filled ten million times
/// with the size held in a local through loops and an `if`.
/// wasmtime stops each; the rewrite, run with no fuel of wasmtime's and its
/// own limit at the hard limit, stops it after as many fills: it checks
/// where wasmtime checks.
#[test]
fn review_0125_a_fill_through_br_on_null_is_stopped_where_wasmtime_stops_it() {
    use wasmtime::{Config, Engine, Instance, Module, Store};
    let wasm = sizes_in_locals(
        200,
        r#"(export "done" (global $done))
           (func (export "on_null") (param i32 i32)
               (call $on_null (local.get 0) (local.get 1) (i32.const 1)))
           (func (export "on_non_null") (param i32 i32)
               (call $on_non_null (local.get 0) (local.get 1) (i32.const 1)))
           (func (export "steady") (param i32 i32)
               (call $steady (local.get 0) (local.get 1) (i32.const 1)))
           (func (export "merged") (param i32 i32)
               (call $merged (local.get 0) (local.get 1) (i32.const 1)))
           (func (export "after_loop") (param i32 i32)
               (call $after_loop (local.get 0) (local.get 1) (i32.const 1)))
           (func (export "nested") (param i32 i32)
               (call $nested (local.get 0) (local.get 1) (i32.const 1)))"#,
    );
    let rewritten = instrument::instrument(&wasm, 256, true).expect("the rewrite");
    let limit = crate::CALL_HARD_LIMIT_FUEL;
    for (attack, size, times, most) in [
        ("on_null", 12 << 20, 100, 10),
        ("on_non_null", 12 << 20, 100, 10),
        ("steady", 100, 10_000_000, 1_000_000),
        ("merged", 100, 10_000_000, 1_000_000),
        ("after_loop", 100, 10_000_000, 1_000_000),
        ("nested", 100, 10_000_000, 1_000_000),
    ] {
        // wasmtime, counting.
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).expect("engine");
        let mut store = Store::new(&engine, ());
        store.set_fuel(limit).expect("fuel");
        let module = Module::new(&engine, &wasm).expect("module");
        let instance = Instance::new(&mut store, &module, &[]).expect("instance");
        let run = instance
            .get_typed_func::<(i32, i32), ()>(&mut store, attack)
            .expect("export");
        let stopped = run.call(&mut store, (size, times));
        assert!(stopped.is_err(), "{attack}: wasmtime stops it");
        let done = instance.get_global(&mut store, "done").expect("done");
        let by_wasmtime = done.get(&mut store).unwrap_i32();

        // The rewrite, with wasmtime not counting.
        let engine = Engine::new(&Config::new()).expect("engine");
        let mut store = Store::new(&engine, ());
        let module = Module::new(&engine, &rewritten.wasm).expect("module");
        let instance = Instance::new(&mut store, &module, &[]).expect("instance");
        let fuel_limit = instance
            .get_global(&mut store, instrument::LIMIT_EXPORT)
            .expect("limit");
        fuel_limit
            .set(&mut store, wasmtime::Val::I64(limit as i64))
            .expect("set the limit");
        let run = instance
            .get_typed_func::<(i32, i32), ()>(&mut store, attack)
            .expect("export");
        let stopped = run.call(&mut store, (size, times));
        let done = instance.get_global(&mut store, "done").expect("done");
        let by_rewrite = done.get(&mut store).unwrap_i32();
        let fuel = instance
            .get_global(&mut store, instrument::FUEL_EXPORT)
            .expect("fuel")
            .get(&mut store)
            .unwrap_i64();
        assert!(
            stopped.is_err(),
            "{attack}: the rewrite let {by_rewrite} fills of {size} bytes through for {fuel} fuel"
        );
        assert!(by_wasmtime < most, "{attack}: {by_wasmtime} fills");
        assert_eq!(by_rewrite, by_wasmtime, "{attack}: fills before the stop");
        assert!(fuel as u64 >= limit, "{attack}: {fuel}");
    }
}

/// A runtime of the client's engine with its imports linked by `start`,
/// driven as above: each call's fuel, and the last list.
fn run_linked(wasm: &[u8], start: fn(Start<'_>) -> Result<Wasmtime, Error>) -> (Log, Vec<u8>) {
    let options = Options {
        memory_max_pages: limits::MAX_MEMORY_PAGES,
        ..Options::default()
    };
    let mut rt = Runtime::load_with(wasm, &sha256(wasm), options, |s| {
        Ok(Counted {
            inner: start(s)?,
            by_page: false,
            log: Vec::new(),
        })
    })
    .unwrap_or_else(|e| panic!("load: {e}"));
    drive(&mut rt);
    let list = rt.display_list().to_vec();
    (std::mem::take(&mut rt.engine.log), list)
}

/// The table of imports (`crate::imports`), which an engine that is not
/// wasmtime calls the rules by, is what the client links: every reference
/// page costs the same fuel in every call and draws the same last list,
/// linked either way.
#[test]
fn the_import_table_links_what_the_client_links() {
    for name in REFERENCE_PAGES {
        let wasm = reference_page(name);
        let typed = run_linked(&wasm, Wasmtime::start);
        let table = run_linked(&wasm, Wasmtime::start_by_table);
        assert!(typed.0.len() > 30, "{name}");
        assert_eq!(typed, table, "{name}");
    }
}
