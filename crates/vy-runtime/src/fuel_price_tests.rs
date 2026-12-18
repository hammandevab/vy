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

use crate::page::{Engine, Export, PageMemory, SliceMemory, Start};
use crate::{sha256, Capabilities, Error, Host, IdGrant, Options, Runtime, Sealing, Wasmtime};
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

/// Granskning 0125, fynd 3: for a web page, an import with `f32`
/// parameters named in a global's or a table's initializer is refused when
/// the page is rewritten, as one exported or put in a table is; the page
/// would otherwise call it with the signature it was imported by and stop.
/// Called, it is taken.
#[test]
fn review_0125_an_f32_import_named_in_an_initializer_is_refused_for_the_web() {
    let page = |extra: &str| {
        wat::parse_str(format!(
            r#"(module
                (type $rect (func (param f32 f32 f32 f32 f32 i32) (result i32)))
                (import "vy" "dl_rect" (func $dl_rect (type $rect)))
                (memory (export "memory") 1)
                {extra}
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                    (call $dl_rect (f32.const 1) (f32.const 2) (f32.const 3) (f32.const 4)
                        (f32.const 0) (i32.const -1)))
                (func (export "vy_frame") (param i32) (result i32) (i32.const 0))
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) (i32.const 0))
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) (i32.const 0))
                (func (export "vy_alloc") (param i32) (result i32) (i32.const 0)))"#
        ))
        .expect("test WAT")
    };
    for (extra, place) in [
        ("(global $g funcref (ref.func $dl_rect))", "global"),
        ("(table 1 funcref (ref.func $dl_rect))", "table"),
    ] {
        let refused = instrument::for_web(&page(extra), 16, true)
            .err()
            .unwrap_or_else(|| panic!("{extra}: taken"));
        assert!(refused.contains(place), "{extra}: {refused}");
    }
    assert!(instrument::for_web(&page(""), 16, true).is_ok());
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

/// A rule's path and its arguments, from the first call of a rule in
/// `text` (`host::x(..)` or `sealed::x(..)`), or from a rule passed by
/// name (`with_host(&mut c, host::x)`).
fn rule_call(text: &str) -> (String, Vec<String>) {
    let start = ["host::", "sealed::"]
        .iter()
        .filter_map(|p| {
            text.match_indices(p)
                .find(|(i, _)| {
                    let rest = &text[i + p.len()..];
                    let ident = rest
                        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                        .unwrap_or(rest.len());
                    ident > 0 && rest[ident..].starts_with('(')
                })
                .map(|(i, _)| i)
        })
        .min();
    let Some(start) = start else {
        let by_name = text.split("with_host(&mut c, ").nth(1).expect(text);
        let path = by_name.split(')').next().unwrap().trim().to_string();
        return (path, vec!["host".into()]);
    };
    let open = start + text[start..].find('(').unwrap();
    let path = text[start..open].to_string();
    let (mut depth, mut args, mut arg) = (0, Vec::new(), String::new());
    for c in text[open + 1..].chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' if depth > 0 => depth -= 1,
            ')' => break,
            ',' if depth == 0 => {
                args.push(std::mem::take(&mut arg));
                continue;
            }
            _ => {}
        }
        arg.push(c);
    }
    args.push(arg);
    let args = args
        .into_iter()
        .map(|a| a.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|a| !a.is_empty())
        .collect();
    (path, args)
}

/// Granskning 0125, fynd 2: for every import, the table calls the
/// same rule as `wasm.rs` links, with each argument the page gave in
/// the same place and of the same type. Read from the two sources, so
/// that it holds for the imports no test page reaches the end of
/// (`review_0125_the_import_table_links_every_import_as_the_client_does`
/// runs all of them both ways as well).
#[test]
fn review_0125_the_table_passes_every_argument_as_the_client_does() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let wasm = std::fs::read_to_string(dir.join("wasm.rs")).unwrap();
    let table = std::fs::read_to_string(dir.join("imports.rs")).unwrap();
    let link = &wasm[wasm.find("fn link_imports").unwrap()..];
    let link = &link[..link.find("\n}\n").unwrap()];

    // The client: name, parameters, and the rule's arguments with each
    // parameter written as its place and type (`#2:f32`).
    let mut client = std::collections::BTreeMap::new();
    for segment in link.split("linker.func_wrap(").skip(1) {
        let params: Vec<(&str, &str)> = segment
            .split("Caller<'_, Wasm>")
            .nth(1)
            .unwrap()
            .split('|')
            .next()
            .unwrap()
            .split(',')
            .filter_map(|p| p.split_once(':'))
            .map(|(n, t)| (n.trim(), t.trim()))
            .collect();
        let (path, args) = rule_call(segment);
        let args: Vec<String> = args
            .iter()
            .map(|a| match params.iter().position(|(n, _)| n == a) {
                Some(j) => format!("#{j}:{}", params[j].1),
                None if a == "&mut c.data_mut().host" || a == "&c.data().host" => "host".into(),
                None => a.clone(),
            })
            .collect();
        let name = segment.split(',').nth(1).unwrap().trim();
        if let Some(name) = name.strip_prefix('"') {
            client.insert(name.trim_end_matches('"').to_string(), (path, args));
        } else {
            // The loop over the requests of bilaga J: its names and kinds.
            let list = link.split("for (name, kind) in [").nth(1).unwrap();
            for pair in list.split("] {").next().unwrap().split("),") {
                let Some((name, kind)) = pair.split_once(',') else {
                    continue;
                };
                let name = name.trim().trim_start_matches('(').trim();
                let kind = kind.trim().trim_end_matches(')').trim();
                let args = args
                    .iter()
                    .map(|a| match a.as_str() {
                        "name" => name.to_string(),
                        "kind" => kind.to_string(),
                        _ => a.clone(),
                    })
                    .collect();
                client.insert(name.trim_matches('"').to_string(), (path.clone(), args));
            }
        }
    }

    // The table: the same, from `a[j]` and how it is turned back.
    let body = &table[table.find("static IMPORTS").unwrap()..table.find("#[cfg(test)]").unwrap()];
    let mut ours = std::collections::BTreeMap::new();
    for entry in body.split("Import {").skip(1) {
        let name = entry.split('"').nth(1).unwrap().to_string();
        let (path, args) = rule_call(entry);
        let args: Vec<String> = args
            .iter()
            .map(|a| {
                let place = a.split("a[").nth(1).and_then(|r| r.split(']').next());
                match place {
                    Some(j) if *a == format!("a[{j}] as u32 as i32") => format!("#{j}:i32"),
                    Some(j) if *a == format!("f32::from_bits(a[{j}] as u32)") => {
                        format!("#{j}:f32")
                    }
                    Some(j) if *a == format!("a[{j}] as i64") => format!("#{j}:i64"),
                    Some(_) => panic!("{name}: {a} is not how an argument is turned back"),
                    None => a.clone(),
                }
            })
            .collect();
        ours.insert(name, (path, args));
    }

    assert_eq!(
        client.len(),
        vy_abi::imports().count(),
        "{:?}",
        client.keys()
    );
    for (name, linked) in &client {
        assert_eq!(ours.get(name), Some(linked), "{name}");
    }
    assert_eq!(ours.len(), client.len());
}

/// Bytes of memory the page of every import has its data, its results and
/// what the imports write in.
const ALL_IMPORTS_MEMORY: u32 = 16 * 1024;

/// A page that imports every import of the ABI and calls one of them in
/// each frame: the import `dt_ms / 2` in [`vy_abi::imports`] order, with
/// arguments of the first set or the second (`dt_ms % 2`), its result
/// stored at 8192 + 8 × `dt_ms`. The frame opens its list and makes text
/// style 1 first, and closes the list after, so the drawing calls draw. Every argument of a call is another value,
/// so two that trade places give another call. The first set is small
/// numbers (ids, levels, lengths), the second numbers that point into the
/// page's data. `exit` is called last.
fn every_import() -> (Vec<u8>, usize) {
    use std::fmt::Write;
    let mut sigs: Vec<_> = vy_abi::imports().map(|(s, _)| s).collect();
    sigs.sort_by_key(|s| s.name == "exit");
    let ty = |t: &vy_abi::Ty| match t {
        vy_abi::Ty::I32 => "i32",
        vy_abi::Ty::I64 => "i64",
        vy_abi::Ty::F32 => "f32",
    };
    let mut wat = String::from("(module\n");
    for (n, sig) in sigs.iter().enumerate() {
        let params: Vec<_> = sig.params.iter().map(ty).collect();
        let result = sig
            .result
            .map(|r| format!(" (result {})", ty(&r)))
            .unwrap_or_default();
        writeln!(
            wat,
            r#"(import "vy" "{}" (func $i{n} (param {}){result}))"#,
            sig.name,
            params.join(" ")
        )
        .unwrap();
    }
    wat.push_str(r#"(memory (export "memory") 1) (data (i32.const 0) ""#);
    for i in 0..4096u32 {
        write!(wat, "\\{:02x}", 32 + (i * 7 + i / 95) % 95).unwrap();
    }
    wat.push_str("\")\n");
    let calls = sigs.len() * 2;
    let at = |name: &str| sigs.iter().position(|s| s.name == name).expect(name);
    write!(
        wat,
        "(func (export \"vy_frame\") (param $dt i32) (result i32)
         (drop (call $i{}))
         (drop (call $i{} (i32.const {}) (f32.const 16) (i32.const 400) (i32.const 0)))
         (block $done\n",
        at("dl_begin"),
        at("text_style"),
        vy_abi::font::SANS,
    )
    .unwrap();
    for c in (0..calls).rev() {
        writeln!(wat, "(block $c{c}").unwrap();
    }
    write!(wat, "(br_table").unwrap();
    for c in 0..calls {
        write!(wat, " $c{c}").unwrap();
    }
    wat.push_str(" $done (local.get $dt)))\n");
    for c in 0..calls {
        let (sig, set) = (sigs[c / 2], c % 2);
        let mut args = String::new();
        for (j, p) in sig.params.iter().enumerate() {
            let j = j as u32 + 1;
            match (p, set) {
                (vy_abi::Ty::I32, 0) => write!(args, " (i32.const {j})"),
                (vy_abi::Ty::I32, _) => write!(args, " (i32.const {})", 64 * j + 3),
                (vy_abi::Ty::I64, 0) => write!(args, " (i64.const {j})"),
                (vy_abi::Ty::I64, _) => write!(args, " (i64.const {})", 64 * j + 3),
                (vy_abi::Ty::F32, 0) => write!(args, " (f32.const {})", j as f32 * 8.5),
                (vy_abi::Ty::F32, _) => write!(args, " (f32.const {})", 100.0 + j as f32 * 3.25),
            }
            .unwrap();
        }
        let call = format!("(call $i{} {args})", c / 2);
        let value = match sig.result {
            None => format!("{call} (i64.const 0)"),
            Some(vy_abi::Ty::I64) => call,
            Some(_) => format!("(i64.extend_i32_s {call})"),
        };
        writeln!(
            wat,
            "(i64.store (i32.const {}) {value}) (br $done))",
            8192 + 8 * c
        )
        .unwrap();
    }
    wat.push_str(&format!("(drop (call $i{})) i32.const 0)", at("dl_end")));
    wat.push_str(
        r#"(func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
        (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
        (func (export "vy_resize") (param i32 i32 f32))
        (func (export "vy_suspend") (result i32) i32.const 0)
        (func (export "vy_alloc") (param i32) (result i32) i32.const 12288))"#,
    );
    (wat::parse_str(&wat).expect("test WAT"), calls)
}

/// The page of every import, linked by `start` with every capability and
/// grant on: each call's fuel, each frame's list, and the page's memory.
fn run_every_import(
    wasm: &[u8],
    calls: usize,
    start: fn(Start<'_>) -> Result<Wasmtime, Error>,
) -> (Log, Vec<Vec<u8>>, Vec<u8>) {
    let options = Options {
        capabilities: Capabilities {
            net: true,
            storage: true,
            clipboard: true,
            hires_time: true,
            ime: true,
            persist_frame: true,
        },
        clipboard: Some(b"urklipp".to_vec()),
        net_origins: vec!["https://example.org".into()],
        navigation: true,
        identity: IdGrant::On,
        messaging: IdGrant::On,
        sealing: Sealing::Page,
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
    let _ = rt.init(800, 600, 1.0);
    let lists = (0..calls)
        .map(|c| match rt.frame_with_dt(c as i32) {
            Ok(list) => list.to_vec(),
            Err(e) => e.to_string().into_bytes(),
        })
        .collect();
    let memory = rt
        .engine
        .inner
        .memory()
        .read(0, ALL_IMPORTS_MEMORY)
        .expect("the page's memory")
        .into_owned();
    (std::mem::take(&mut rt.engine.log), lists, memory)
}

/// Granskning 0125, fynd 2: every import in the table is what the client
/// links, not only the ones the reference pages use. A page calls each of
/// them twice with arguments that all differ, linked by the client's typed
/// signatures and by the table: the same fuel and outcome in every call,
/// the same list after every frame, and the same results and memory.
#[test]
fn review_0125_the_import_table_links_every_import_as_the_client_does() {
    assert_eq!(crate::imports::imports().len(), vy_abi::imports().count());
    let (wasm, calls) = every_import();
    let typed = run_every_import(&wasm, calls, Wasmtime::start);
    let table = run_every_import(&wasm, calls, Wasmtime::start_by_table);
    // `vy_init` and every call but `exit`'s second: the page has ended.
    assert_eq!(typed.0.len(), calls, "every call ran: {:?}", typed.0);
    for (n, (a, b)) in typed.0.iter().zip(&table.0).enumerate() {
        assert_eq!(a, b, "call {n}");
    }
    for (n, (a, b)) in typed.1.iter().zip(&table.1).enumerate() {
        assert_eq!(a, b, "the list after frame {n}");
    }
    assert_eq!(typed.2, table.2, "results and memory");
    // The calls did something: most imports gave a result that is not 0.
    let results = &typed.2[8192..8192 + 8 * calls];
    let nonzero = results
        .chunks(8)
        .filter(|r| r.iter().any(|b| *b != 0))
        .count();
    assert!(nonzero > calls / 2, "{nonzero} of {calls} results");
}

/// A function of `locals` locals, the parameter `$p` counted, `sizes` of
/// them read as the size of a `memory.fill`, then `branches` × `br_if`
/// back to a loop (`back`) or out of a block, never taken; and a float
/// that is made canonical. It runs from `vy_frame`.
fn branchy(locals: u32, sizes: u32, branches: u32, back: bool) -> Vec<u8> {
    use std::fmt::Write;
    let mut f = format!(
        "(func $f (param $p i32) (local {})",
        "i32 ".repeat(locals as usize - 1)
    );
    f.push_str(" (drop (f32.div (f32.const 0) (f32.const 0)))");
    for i in 0..sizes {
        write!(f, " (local.set {} (local.get $p))", i + 1).unwrap();
        write!(
            f,
            " (memory.fill (i32.const 0) (i32.const 1) (local.get {}))",
            i + 1
        )
        .unwrap();
    }
    f.push_str(if back { " (loop $l" } else { " (block $l" });
    for _ in 0..branches {
        f.push_str(" (br_if $l (i32.const 0))");
    }
    f.push_str("))");
    wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            {f}
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param $n i32) (result i32)
                (call $f (i32.add (local.get $n) (i32.const 7)))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ))
    .expect("test WAT")
}

/// Granskning 0125, fynd 5: the rewrite's own work is bounded, whatever
/// the page. The reviewer's pages, 49 999 locals and 2 000 `br_if` back
/// to a loop (8 KB; 2.3 GB and 6 s in the core before) or 20 000 out of a
/// block (80 KB; 5.4 s), cost it next to nothing now: no local of them is
/// a size, so none is followed. Pages where 1 100 locals are sizes and
/// 1 000 branches meet them would cost over a million units; the
/// function stops at [`instrument::FUNCTION_WORK`], what the rewrite holds
/// is at most that many values, and the pages still cost what wasmtime
/// counts. Asserted on the rewrite's own counter, not on time. (wasmtime
/// is not asked about the reviewer's pages: in a test build cranelift
/// takes minutes over 20 000 branches; their output is validated.)
#[test]
fn review_0125_finding_5_the_rewrites_work_is_bounded() {
    for (what, wasm, most) in [
        ("8 KB, loop", branchy(49_999, 0, 2_000, true), 10_000),
        ("80 KB, block", branchy(49_999, 0, 20_000, false), 100_000),
    ] {
        let page = instrument::for_web(&wasm, 16, true).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(page.flow_most <= most, "{what}: {} units", page.flow_most);
        crate::check_abi_bytes(&page.wasm).unwrap_or_else(|e| panic!("{what}: {e}"));
    }
    for (what, wasm) in [
        ("sizes, loop", branchy(1_101, 1_100, 1_000, true)),
        ("sizes, block", branchy(1_101, 1_100, 1_000, false)),
    ] {
        let page = instrument::for_web(&wasm, 16, true).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert!(
            page.flow_most <= instrument::FUNCTION_WORK + 100_000,
            "{what}: {} units",
            page.flow_most
        );
        assert!(
            page.flow_most > instrument::FUNCTION_WORK,
            "{what}: the limit was not reached"
        );
        let calls = compare(what, &wasm, drive_mix);
        assert_eq!(calls, 1 + 4 + 4, "{what}");
    }
}

/// Granskning 0125, fynd 5: the rewrite adds four locals of its own to a
/// function, and a function may have 50 000 in all, the client's limit and
/// the browsers'. One with more than 49 996 keeps the rewrite's values in
/// four globals instead, so it runs in a browser as in the client, for the
/// same fuel.
#[test]
fn review_0125_finding_5_a_function_with_49_999_locals_is_rewritten() {
    let wasm = branchy(49_999, 3, 10, true);
    let page = instrument::for_web(&wasm, 16, true).expect("the rewrite");
    crate::check_abi_bytes(&page.wasm).expect("valid");
    let calls = compare("49 999 locals", &wasm, drive_mix);
    assert_eq!(calls, 1 + 4 + 4);
}

/// Granskning 0125, fynd 5: the same for a whole module. Forty functions
/// that would each cost the most a function may stop at
/// [`instrument::MODULE_WORK`] all together. (That such a function costs
/// what wasmtime counts is the test above; wasmtime is not asked about
/// forty, which a test build of cranelift takes minutes over.)
#[test]
fn review_0125_finding_5_a_module_has_a_limit_of_its_own() {
    use std::fmt::Write;
    let mut funcs = String::new();
    let mut calls = String::new();
    for k in 0..40 {
        let mut f = format!("(func $f{k} (param $p i32) (local {})", "i32 ".repeat(600));
        for i in 1..=600 {
            write!(
                f,
                " (local.set {i} (local.get $p)) (drop (memory.grow (local.get {i})))"
            )
            .unwrap();
        }
        f.push_str(" (block $b");
        f.push_str(&" (br_if $b (i32.const 0))".repeat(2_000));
        f.push_str("))\n");
        funcs.push_str(&f);
        write!(calls, " (call $f{k} (local.get $n))").unwrap();
    }
    let wasm = wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            {funcs}
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param $n i32) (result i32) {calls} i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ))
    .expect("test WAT");
    let page = instrument::for_web(&wasm, 16, true).expect("the rewrite");
    assert!(
        page.flow_work <= instrument::MODULE_WORK + instrument::FUNCTION_WORK,
        "{} units",
        page.flow_work
    );
    assert!(
        page.flow_work > instrument::MODULE_WORK,
        "{} units: the limit was not reached",
        page.flow_work
    );
    crate::check_abi_bytes(&page.wasm).expect("valid");
}

/// A page with `globals` globals of its own, and, when `crowded`, a
/// function of 49 999 locals; written byte by byte around a small module,
/// as a WAT text of a million globals would take long to read.
fn many_globals(globals: u32, crowded: bool) -> Vec<u8> {
    let f = if crowded {
        format!(
            "(func $f (param i32) (local {}) (drop (f32.div (f32.const 0) (f32.const 0))))",
            "i32 ".repeat(49_998)
        )
    } else {
        String::new()
    };
    let base = wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            {f}
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ))
    .expect("test WAT");
    let uleb = |out: &mut Vec<u8>, mut v: u64| loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            break;
        }
        out.push(b | 0x80);
    };
    let mut body = Vec::new();
    uleb(&mut body, u64::from(globals));
    for _ in 0..globals {
        body.extend_from_slice(&[0x7f, 0x00, 0x41, 0x00, 0x0b]);
    }
    let mut section = vec![6];
    uleb(&mut section, body.len() as u64);
    section.extend_from_slice(&body);
    // In before the export section, the first one after where globals go.
    let mut at = 8;
    while base[at] != 7 {
        let mut size = 0u64;
        let mut shift = 0;
        let mut i = at + 1;
        loop {
            size |= u64::from(base[i] & 0x7f) << shift;
            shift += 7;
            i += 1;
            if base[i - 1] & 0x80 == 0 {
                break;
            }
        }
        at = i + size as usize;
    }
    [&base[..at], &section, &base[at..]].concat()
}

/// Granskning 0126, fynd 2: a module may have 1 000 000 globals, in the
/// client and in a browser alike, and the rewrite adds two of its own, six
/// with a function of 49 999 locals. A page with more than leave room for
/// them is refused by the web view, with what it cannot do, where the
/// browser would refuse the rewritten module without saying why; one with
/// room is rewritten to a module the limit takes.
#[test]
fn review_0126_a_page_with_too_many_globals_for_the_web_view_is_refused() {
    for (globals, crowded, taken) in [
        (999_998, false, true),
        (999_999, false, false),
        (999_994, true, true),
        (999_995, true, false),
    ] {
        let wasm = many_globals(globals, crowded);
        crate::check_abi_bytes(&wasm).expect("the client takes the page");
        match instrument::for_web(&wasm, 16, true) {
            Ok(page) => {
                assert!(taken, "{globals} globals, crowded {crowded}: rewritten");
                crate::check_abi_bytes(&page.wasm).expect("under the limit");
            }
            Err(why) => {
                assert!(!taken, "{globals} globals, crowded {crowded}: {why}");
                assert!(why.contains("the web view cannot show this page"), "{why}");
            }
        }
    }
}

/// A page whose `vy_frame` passes `size` through an empty `block` to
/// `op` (`memory.fill` or `memory.grow`, its result dropped): cranelift
/// still sees the constant there, the rewrite does not.
fn through_an_empty_block(op: &str, size: u32) -> Vec<u8> {
    let body = match op {
        "fill" => format!("(i32.const 0) (i32.const 1) (i32.const {size}) (block) (memory.fill)"),
        _ => format!("(i32.const {size}) (block) (memory.grow) (drop)"),
    };
    wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) {body} i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ))
    .expect("test WAT")
}

/// `fill_last($k)`: a loop of `$k` turns, then a fill of 100 through an
/// empty `block`, the last thing before the call returns.
fn fill_last() -> Vec<u8> {
    wat::parse_str(
        r#"(module
            (memory (export "memory") 1)
            (func (export "fill_last") (param $k i32)
                (local $i i32)
                (loop $l
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $l (i32.lt_u (local.get $i) (local.get $k))))
                (i32.const 0) (i32.const 1) (i32.const 100) (block) (memory.fill)))"#,
    )
    .expect("test WAT")
}

/// Granskning 0126, fynd 1: where the rewrite and wasmtime differ. A size
/// of at most 128 that cranelift sees as a constant and the rewrite does
/// not (here through an empty `block`; past [`instrument::FUNCTION_WORK`]
/// also through a local) is charged by wasmtime before the instruction and
/// not checked, by the rewrite after it and checked there. So:
/// - a fill costs the same both ways;
/// - a `memory.grow` that fails costs wasmtime its pages and the rewrite
///   nothing for them (5 here);
/// - a call that ends just past the hard limit after such a fill returns
///   in the client and is stopped in the web view, the stricter of the two.
///
/// These are the differences the threat analysis states; a rewrite that
/// sees what cranelift sees fails this test and should change it.
#[test]
fn review_0126_where_the_rewrite_and_wasmtime_differ() {
    // The fill: the same count.
    compare_capped("fill", &through_an_empty_block("fill", 100), drive_mix, 2);
    // The failed grow: wasmtime charges the 5 pages, the rewrite does not.
    let wasm = through_an_empty_block("grow", 5);
    let rewritten = instrument::instrument(&wasm, 2, true).expect("the rewrite");
    let by_wasmtime = run_capped(&wasm, false, drive_mix, 2);
    let by_page = run_capped(&rewritten.wasm, true, drive_mix, 2);
    assert_eq!(by_wasmtime.len(), by_page.len());
    let mut frames = 0;
    for ((export, a), (_, b)) in by_wasmtime.iter().zip(&by_page) {
        let (Ok(a), Ok(b)) = (a, b) else {
            panic!("{export:?}: {a:?} {b:?}");
        };
        if matches!(export, Export::Frame { .. }) {
            assert_eq!(*a, *b + 5, "{export:?}: wasmtime {a}, the rewrite {b}");
            frames += 1;
        } else {
            assert_eq!(a, b, "{export:?}");
        }
    }
    assert_eq!(frames, 4);

    // Near the hard limit: a loop, then the fill of 100 through the empty
    // block. With the limit 50 below what the whole call counts, wasmtime
    // has charged the fill and checks no more before the call returns; the
    // rewrite checks after the fill and stops it.
    use wasmtime::{Config, Engine, Instance, Module, Store};
    let wasm = fill_last();
    let page = instrument::instrument(&wasm, 2, true).expect("the rewrite");
    let rewritten = |limit: i64| {
        let engine = Engine::new(&Config::new()).expect("engine");
        let mut store = Store::new(&engine, ());
        let module = Module::new(&engine, &page.wasm).expect("module");
        let instance = Instance::new(&mut store, &module, &[]).expect("instance");
        let global = |store: &mut Store<()>, name| instance.get_global(&mut *store, name).unwrap();
        global(&mut store, instrument::LIMIT_EXPORT)
            .set(&mut store, wasmtime::Val::I64(limit))
            .unwrap();
        let run = instance
            .get_typed_func::<i32, ()>(&mut store, "fill_last")
            .unwrap();
        let done = run.call(&mut store, 100_000);
        let used = global(&mut store, instrument::FUEL_EXPORT)
            .get(&mut store)
            .unwrap_i64();
        (done.is_ok(), used)
    };
    let (_, whole) = rewritten(i64::MAX);
    let limit = whole - 50;
    let mut config = Config::new();
    config.consume_fuel(true);
    let engine = Engine::new(&config).expect("engine");
    let mut store = Store::new(&engine, ());
    store.set_fuel(limit as u64).unwrap();
    let module = Module::new(&engine, &wasm).expect("module");
    let instance = Instance::new(&mut store, &module, &[]).expect("instance");
    let run = instance
        .get_typed_func::<i32, ()>(&mut store, "fill_last")
        .unwrap();
    assert!(
        run.call(&mut store, 100_000).is_ok(),
        "wasmtime lets the call through with {limit} fuel"
    );
    let (returned, _) = rewritten(limit);
    assert!(!returned, "the rewrite stops it at {limit}");
}
