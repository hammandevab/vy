//! The client's limit on what it compiles (SPEC-9.3.9): what the ABI check
//! counts while it validates a module, and a module over the limit refused
//! before any engine is started (granskning 0126, fynd 4).

use crate::abi_check::{check_abi_bytes, Branches};
use crate::{compile_limit, sha256, Error, Options, Runtime, Wasmtime};
use std::path::Path;
use vy_abi::limits;
use wasmparser::{Operator, Parser, Payload, TypeRef};

fn wat(text: &str) -> Vec<u8> {
    wat::parse_str(text).unwrap_or_else(|e| panic!("bad test WAT: {e}"))
}

/// A page that does nothing, and after its six exports (functions 0-5)
/// one function of `n` empty `loop`s for each `n` in `functions`.
fn page(functions: &[usize]) -> Vec<u8> {
    page_of("(loop)", functions)
}

/// [`page`] with `code` for `(loop)`, and a table of one function.
fn page_of(code: &str, functions: &[usize]) -> Vec<u8> {
    let more: String = functions
        .iter()
        .map(|&n| format!("(func {})\n", format!("{code} ").repeat(n)))
        .collect();
    wat(&format!(
        r#"(module
            (table $tab 1 funcref)
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024)
            {more})"#
    ))
}

/// Load `wasm` as far as the engine: `Ok` when the engine was started
/// (and stopped by the test), the error otherwise, after making sure no
/// engine was started for it.
fn up_to_the_engine(wasm: &[u8]) -> Result<(), Error> {
    let mut started = false;
    let options = Options {
        memory_max_pages: limits::MAX_MEMORY_PAGES,
        ..Options::default()
    };
    let loaded = Runtime::<Wasmtime>::load_with(wasm, &sha256(wasm), options, |_| {
        started = true;
        Err(Error::Instantiate("stopped by the test".into()))
    });
    match loaded {
        Ok(_) => unreachable!("the test stops every engine"),
        Err(Error::Instantiate(s)) if s == "stopped by the test" => Ok(()),
        Err(e) => {
            assert!(
                !started,
                "an engine was started for a module refused with: {e}"
            );
            Err(e)
        }
    }
}

fn refused(wasm: &[u8]) -> String {
    match up_to_the_engine(wasm) {
        Ok(()) => panic!("the module reached the engine"),
        Err(e) => e.to_string(),
    }
}

/// A function of 4 096 branches is compiled; one of 4 097 is refused
/// before any engine is started, with an error that says which function,
/// how many, the client's limit and why.
#[test]
fn spec_9_3_9_a_function_of_more_than_4096_branches_is_refused_before_any_engine() {
    assert!(up_to_the_engine(&page(&[4096])).is_ok());
    let e = refused(&page(&[4097]));
    for said in [
        "refused before compiling",
        "function 6 has 4097",
        "at most 4096",
        "grows faster than their number",
        "SPEC-9.3.9",
    ] {
        assert!(e.contains(said), "{said:?} not in: {e}");
    }
    // A page at the limit is compiled by the engine the window starts: one
    // of `table.set`, which wasmtime compiles in a time that grows only a
    // little faster than their number (a function of 4 096 `loop`s takes
    // 10 s in a debug build, 0.4 s in release).
    let set = "(table.set $tab (i32.const 0) (ref.null func))";
    let at_the_limit = page_of(set, &[4096]);
    let options = Options::default();
    assert!(Runtime::load(&at_the_limit, &sha256(&at_the_limit), options).is_ok());
    let e = refused(&page_of(set, &[4097]));
    assert!(e.contains("function 6 has 4097"), "{e}");
}

/// The module's functions are bounded together too: their counts squared
/// add up to at most 2^25, two functions of 4 096, and they come to at
/// most 2^17 in all, 2 048 functions of 64.
#[test]
fn spec_9_3_9_the_functions_squares_and_their_sum_are_bounded_too() {
    assert!(up_to_the_engine(&page(&[4096, 4096])).is_ok());
    let e = refused(&page(&[4096, 4096, 1]));
    assert!(
        e.contains("add up to 33554433") && e.contains("at most 33554432"),
        "{e}"
    );
    assert!(e.contains("SPEC-9.3.9"), "{e}");

    let mut many = vec![64; 2048];
    assert!(up_to_the_engine(&page(&many)).is_ok());
    many.push(1);
    let e = refused(&page(&many));
    assert!(
        e.contains("has 131073") && e.contains("at most 131072"),
        "{e}"
    );
    assert!(e.contains("SPEC-9.3.9"), "{e}");
}

/// SPEC-9.3.9's count by wasmparser's names for the instructions: what the
/// opcode table in `abi_check.rs` is held to.
fn by_name(wasm: &[u8]) -> Branches {
    let mut found = Branches::default();
    let mut index = 0;
    for payload in Parser::new(0).parse_all(wasm) {
        match payload.unwrap() {
            Payload::ImportSection(imports) => {
                for import in imports {
                    if matches!(import.unwrap().ty, TypeRef::Func(_)) {
                        index += 1;
                    }
                }
            }
            Payload::CodeSectionEntry(body) => {
                let mut n = 0;
                let mut ops = body.get_operators_reader().unwrap();
                while !ops.eof() {
                    use Operator as O;
                    if matches!(
                        ops.read().unwrap(),
                        O::Br { .. }
                            | O::BrIf { .. }
                            | O::BrTable { .. }
                            | O::If { .. }
                            | O::Loop { .. }
                            | O::BrOnNull { .. }
                            | O::BrOnNonNull { .. }
                            | O::BrOnCast { .. }
                            | O::BrOnCastFail { .. }
                            | O::TryTable { .. }
                            | O::Throw { .. }
                            | O::ThrowRef
                            | O::CallIndirect { .. }
                            | O::ReturnCallIndirect { .. }
                            | O::TableGet { .. }
                            | O::TableSet { .. }
                            | O::TableGrow { .. }
                            | O::TableFill { .. }
                            | O::TableCopy { .. }
                            | O::TableInit { .. }
                            | O::MemoryFill { .. }
                            | O::MemoryCopy { .. }
                            | O::MemoryInit { .. }
                    ) {
                        n += 1;
                    }
                }
                found.add(index, n);
                index += 1;
            }
            _ => {}
        }
    }
    found
}

/// Every instruction SPEC-9.3.9 names counts once, and the instructions
/// next to them, or that wasmtime was measured to compile in a time that
/// grows only with their number, do not; the same by opcode as by name.
#[test]
fn spec_9_3_9_the_count_is_of_the_instructions_named() {
    let counted = [
        ("(block (br 0))", 1),
        ("(block (br_if 0 (local.get $i)))", 1),
        ("(block (br_table 0 0 0 0 (local.get $i)))", 1),
        ("(if (local.get $i) (then (nop)) (else (nop)))", 1),
        ("(loop)", 1),
        ("(block (br_on_null 0 (local.get $f)) (drop))", 1),
        (
            "(drop (block (result funcref) (br_on_non_null 0 (local.get $f)) (ref.null func)))",
            1,
        ),
        (
            "(drop (block (result (ref i31)) (br_on_cast 0 anyref (ref i31) (local.get $a)) \
             (drop) (ref.i31 (i32.const 0))))",
            1,
        ),
        (
            "(drop (block (result anyref) (br_on_cast_fail 0 anyref (ref i31) (local.get $a)) \
             (drop) (ref.null any)))",
            1,
        ),
        ("(block (try_table (catch_all 0) (nop)))", 1),
        ("(throw $e)", 1),
        (
            "(throw_ref (block (result exnref) (try_table (catch_all_ref 0) (throw $e)) \
             (unreachable)))",
            3,
        ),
        ("(call_indirect (type $t) (i32.const 0))", 1),
        ("(return_call_indirect (type $r) (i32.const 0))", 1),
        ("(drop (table.get $tab (i32.const 0)))", 1),
        ("(table.set $tab (i32.const 0) (ref.null func))", 1),
        ("(drop (table.grow $tab (ref.null func) (i32.const 0)))", 1),
        (
            "(table.fill $tab (i32.const 0) (ref.null func) (i32.const 0))",
            1,
        ),
        (
            "(table.copy $tab $tab (i32.const 0) (i32.const 0) (i32.const 0))",
            1,
        ),
        (
            "(table.init $tab $el (i32.const 0) (i32.const 0) (i32.const 0))",
            1,
        ),
        ("(memory.fill (i32.const 0) (i32.const 0) (i32.const 0))", 1),
        ("(memory.copy (i32.const 0) (i32.const 0) (i32.const 0))", 1),
        (
            "(memory.init $d (i32.const 0) (i32.const 0) (i32.const 0))",
            1,
        ),
    ];
    let not_counted = [
        "(block (nop))",
        "(call $nop)",
        "(call_ref $t (ref.func $nop))",
        "(return_call $zero)",
        "(return (i32.const 0))",
        "(drop (select (local.get $i) (i32.const 1) (local.get $i)))",
        "(drop (memory.grow (i32.const 0)))",
        "(drop (memory.size))",
        "(data.drop $d)",
        "(elem.drop $el)",
        "(drop (table.size $tab))",
        "(drop (local.tee $i (global.get $g))) (global.set $g (i32.const 0))",
        "(drop (i32.trunc_sat_f32_s (f32.const 1)))",
        "(drop (i64.trunc_sat_f64_u (f64.const 1)))",
        "(drop (i32x4.extract_lane 0 (v128.const i32x4 0 0 0 0)))",
        "(drop (i32.atomic.load (i32.const 0)))",
        "(drop (ref.is_null (local.get $f)))",
        "(drop (ref.as_non_null (ref.func $nop)))",
        "(drop (ref.i31 (i32.const 0)))",
        "(drop (ref.test (ref i31) (local.get $a)))",
        "(drop (ref.cast (ref null i31) (local.get $a)))",
        "(drop (any.convert_extern (ref.null extern)))",
    ];
    let module = |code: &str| {
        wat(&format!(
            r#"(module
                (type $t (func))
                (type $r (func (result i32)))
                (tag $e)
                (table $tab 1 funcref)
                (memory (export "memory") 1)
                (global $g (mut i32) (i32.const 0))
                (data $d "abc")
                (elem $el func $nop)
                (elem declare func $nop)
                (func $nop)
                (func $zero (result i32) (i32.const 0))
                (func (param $i i32) (param $a anyref) (param $f funcref) (result i32)
                    {code}
                    (i32.const 0))
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
        ))
    };
    let cases = counted
        .iter()
        .copied()
        .chain(not_counted.iter().map(|code| (*code, 0)));
    for (code, n) in cases {
        let wasm = module(code);
        let found = check_abi_bytes(&wasm).unwrap().branches;
        assert_eq!(found, by_name(&wasm), "{code}");
        assert_eq!((found.total, found.most), (n, n), "{code}");
        if n > 0 {
            assert_eq!(found.function, 2, "{code}");
        }
    }
}

/// The ABI check counts the same as before it counted: what it refuses,
/// it refuses with the validator's own words.
#[test]
fn spec_9_3_9_the_count_changes_nothing_the_abi_check_says() {
    let invalid = wat("(module (func (result i32)))");
    match check_abi_bytes(&invalid) {
        Err(Error::Invalid(e)) => assert!(e.contains("type mismatch"), "{e}"),
        other => panic!("{other:?}"),
    }
    let Err(expected) = wasmparser::Validator::new().validate_all(&invalid) else {
        panic!("the module is valid");
    };
    let expected = expected.to_string();
    assert!(matches!(check_abi_bytes(&invalid), Err(Error::Invalid(e)) if e == expected));
}

/// The reference pages, and Arena's room module, are far under the limits:
/// the largest function under a third of 4 096, the squares and the sum
/// under an eighth of theirs. Each page reaches the engine.
#[test]
fn spec_9_3_9_the_reference_pages_are_far_under_the_limits() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let mut checked = 0;
    for dir in ["wasm", "rooms"] {
        let Ok(entries) = std::fs::read_dir(root.join(dir)) else {
            assert_ne!(dir, "wasm", "target/wasm (run tools/build_modules.sh)");
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "wasm") {
                continue;
            }
            let wasm = std::fs::read(&path).unwrap();
            let found = check_abi_bytes(&wasm).unwrap().branches;
            assert_eq!(found, by_name(&wasm), "{}", path.display());
            let name = path.display();
            assert!(
                found.most * 3 <= compile_limit::MAX_FUNCTION_BRANCHES,
                "{name}: {found:?}"
            );
            assert!(
                found.squared * 8 <= compile_limit::MAX_MODULE_BRANCHES_SQUARED,
                "{name}"
            );
            assert!(
                found.total * 8 <= compile_limit::MAX_MODULE_BRANCHES,
                "{name}: {found:?}"
            );
            if dir == "wasm" {
                up_to_the_engine(&wasm).unwrap_or_else(|e| panic!("{name}: {e}"));
            }
            checked += 1;
        }
    }
    assert!(checked >= 28, "{checked} modules");
}
