//! The client's limit on what it compiles (SPEC-9.3.9): what the ABI check
//! counts while it validates a module, and a module over the limit refused
//! before any engine is started (granskning 0126, fynd 4).

use crate::abi_check::{check_abi_bytes, Branches};
use crate::{compile_limit, sha256, Error, Options, Runtime, Wasmtime};
use std::path::Path;
use vy_abi::limits;
use wasmparser::{BlockType, Operator, Parser, Payload, TypeRef};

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

/// The shapes granskning 0129 found count to the limit like the others: the
/// targets of a `br_table`, `memory.grow` and blocks with a type. A
/// function of 4 096 reaches the engine and one of 4 097 is refused before
/// it, in each shape.
#[test]
#[ignore = "SPEC-9.3.9: the count of br_table targets, memory.grow and typed blocks comes in the next commit (granskning 0129, fynd 1)"]
fn spec_9_3_9_br_table_targets_memory_grow_and_typed_blocks_count_to_the_limit() {
    // One `br_table` with `n - 1` targets and the default: `n`.
    let table = |n: usize| {
        let targets = "0 ".repeat(n - 1);
        page_of(
            &format!("(block (br_table {targets}0 (i32.const 0)))"),
            &[1],
        )
    };
    type Make = Box<dyn Fn(usize) -> Vec<u8>>;
    let shapes: [(&str, Make); 5] = [
        ("br_table", Box::new(table)),
        (
            "memory.grow",
            Box::new(|n| page_of("(drop (memory.grow (i32.const 0)))", &[n])),
        ),
        (
            "block (result i32)",
            Box::new(|n| page_of("(drop (block (result i32) (i32.const 0)))", &[n])),
        ),
        (
            "block (param i32)",
            Box::new(|n| page_of("(i32.const 0) (block (param i32) (drop))", &[n])),
        ),
        // A typed loop counts twice: 2 048 of them are 4 096.
        (
            "loop (result i32)",
            Box::new(|n| {
                let pairs = "(drop (loop (result i32) (i32.const 0))) ".repeat(n / 2);
                let odd = if n % 2 == 1 {
                    "(memory.grow (i32.const 0)) (drop)"
                } else {
                    ""
                };
                page_of(&format!("{pairs}{odd}"), &[1])
            }),
        ),
    ];
    for (shape, make) in shapes {
        assert!(up_to_the_engine(&make(4096)).is_ok(), "{shape} at 4 096");
        let e = refused(&make(4097));
        assert!(
            e.contains("function 6 has 4097") && e.contains("SPEC-9.3.9"),
            "{shape}: {e}"
        );
    }
}

/// The error names the function by the module's name section when it has
/// one, quoted, and says to split it; without a name, by its index.
#[test]
#[ignore = "SPEC-9.3.9: the count of br_table targets, memory.grow and typed blocks comes in the next commit (granskning 0129, fynd 1)"]
fn spec_9_3_9_the_error_names_the_function_and_says_what_to_do() {
    let named = wat(&format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024)
            (func $game_step {}))"#,
        "(loop) ".repeat(4097)
    ));
    let e = refused(&named);
    assert!(e.contains(r#"function 6 ("game_step") has 4097"#), "{e}");
    assert!(e.contains("Split the function into smaller ones"), "{e}");
    let e = refused(&page(&[4096, 4096, 1]));
    assert!(
        e.contains("Split the largest functions into smaller ones: function 6 has 4096"),
        "{e}"
    );
}

/// What the client compiles of GC and exceptions (granskning 0129, fynd 4).
/// A GC type is refused by the ABI check. `ref.test`, `ref.cast`,
/// `br_on_cast`, `any.convert_extern` and exceptions pass its validation
/// (wasmparser's defaults) but not the client's wasmtime, built without
/// `gc`. The i31 instructions, `ref.eq` and `extern.convert_any` it does
/// compile, and they were measured to take a time that grows with their
/// number (the note): they are not counted. A wasmtime that compiles one
/// of the refused makes this test fail: measure it for SPEC-9.3.9, then
/// move it here.
#[test]
fn spec_9_3_9_what_the_client_compiles_of_gc_and_exceptions() {
    let page = |types: &str, code: &str| {
        wat(&format!(
            r#"(module
                {types}
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) {code} i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
        ))
    };
    let refused = [
        (
            "StructNew",
            "(type $s (struct (field i32)))",
            "(drop (struct.new $s (i32.const 1)))",
        ),
        (
            "RefTestNonNull",
            "",
            "(drop (ref.test i31ref (ref.i31 (i32.const 1))))",
        ),
        (
            "RefCastNullable",
            "",
            "(drop (ref.cast i31ref (ref.i31 (i32.const 1))))",
        ),
        (
            "BrOnCast",
            "",
            "(drop (block (result anyref) (br_on_cast 0 anyref i31ref (ref.null any))))",
        ),
        (
            "AnyConvertExtern",
            "",
            "(drop (any.convert_extern (ref.null extern)))",
        ),
        (
            "TryTable",
            "(tag $e)",
            "(block (try_table (catch_all 0) (throw $e)))",
        ),
    ];
    for (what, types, code) in refused {
        let wasm = page(types, code);
        match Runtime::load(&wasm, &sha256(&wasm), Options::default()) {
            Err(Error::Invalid(e)) => eprintln!("{what}: refused by the ABI check: {e}"),
            Err(Error::Instantiate(e)) => {
                assert!(check_abi_bytes(&wasm).unwrap().ok(), "{what}");
                eprintln!("{what}: refused by the client's wasmtime: {e}");
            }
            Err(e) => panic!("{what}: refused for another reason: {e}"),
            Ok(_) => panic!("{what}: the client's engine compiled it; measure it for SPEC-9.3.9"),
        }
    }
    let compiled = [
        ("RefI31", "(drop (ref.i31 (i32.const 1)))"),
        ("I31GetS", "(drop (i31.get_s (ref.i31 (i32.const 1))))"),
        ("I31GetU", "(drop (i31.get_u (ref.i31 (i32.const 1))))"),
        (
            "RefEq",
            "(drop (ref.eq (ref.i31 (i32.const 1)) (ref.i31 (i32.const 2))))",
        ),
        (
            "ExternConvertAny",
            "(drop (extern.convert_any (ref.i31 (i32.const 1))))",
        ),
    ];
    for (what, code) in compiled {
        let wasm = page("", code);
        assert!(
            Runtime::load(&wasm, &sha256(&wasm), Options::default()).is_ok(),
            "{what}"
        );
        assert!(NOT_COUNTED.contains(&what), "{what}");
    }
}

/// The instructions SPEC-9.3.9 counts once each, by wasmparser's names.
const COUNTED_ONCE: &[&str] = &[
    "Br",
    "BrIf",
    "BrOnNull",
    "BrOnNonNull",
    "BrOnCast",
    "BrOnCastFail",
    "TryTable",
    "Throw",
    "ThrowRef",
    "CallIndirect",
    "ReturnCallIndirect",
    "TableGet",
    "TableSet",
    "TableGrow",
    "TableFill",
    "TableCopy",
    "TableInit",
    "MemoryGrow",
    "MemoryFill",
    "MemoryCopy",
    "MemoryInit",
];

/// The instructions it counts otherwise: `Loop` and `If` once and once more
/// with a type, `Block` with a type, `BrTable` once for each target, the
/// default one too ([`counts`]).
const COUNTED_OTHERWISE: &[&str] = &["Block", "Loop", "If", "BrTable"];

/// Every other operator wasmparser has, by proposal: not counted. Measured
/// to compile in a time that grows with their number (the note), or of the
/// same kind as those measured, or refused by the ABI check's validation
/// (`legacy_exceptions`, `relaxed_simd`, `memory_control`,
/// `stack_switching`, `shared_everything_threads`) or by the client's
/// wasmtime (`threads`; `gc`, which would also need measuring before it is
/// turned on: `spec_9_3_9_the_clients_engine_compiles_no_gc_or_exceptions`).
#[rustfmt::skip]
const NOT_COUNTED: &[&str] = &[
    // mvp
    "Unreachable", "Nop", "Else", "End", "Return", "Call", "Drop", "Select", "LocalGet",
    "LocalSet", "LocalTee", "GlobalGet", "GlobalSet", "I32Load", "I64Load", "F32Load", "F64Load",
    "I32Load8S", "I32Load8U", "I32Load16S", "I32Load16U", "I64Load8S", "I64Load8U", "I64Load16S",
    "I64Load16U", "I64Load32S", "I64Load32U", "I32Store", "I64Store", "F32Store", "F64Store",
    "I32Store8", "I32Store16", "I64Store8", "I64Store16", "I64Store32", "MemorySize", "I32Const",
    "I64Const", "F32Const", "F64Const", "I32Eqz", "I32Eq", "I32Ne", "I32LtS", "I32LtU", "I32GtS",
    "I32GtU", "I32LeS", "I32LeU", "I32GeS", "I32GeU", "I64Eqz", "I64Eq", "I64Ne", "I64LtS",
    "I64LtU", "I64GtS", "I64GtU", "I64LeS", "I64LeU", "I64GeS", "I64GeU", "F32Eq", "F32Ne",
    "F32Lt", "F32Gt", "F32Le", "F32Ge", "F64Eq", "F64Ne", "F64Lt", "F64Gt", "F64Le", "F64Ge",
    "I32Clz", "I32Ctz", "I32Popcnt", "I32Add", "I32Sub", "I32Mul", "I32DivS", "I32DivU", "I32RemS",
    "I32RemU", "I32And", "I32Or", "I32Xor", "I32Shl", "I32ShrS", "I32ShrU", "I32Rotl", "I32Rotr",
    "I64Clz", "I64Ctz", "I64Popcnt", "I64Add", "I64Sub", "I64Mul", "I64DivS", "I64DivU", "I64RemS",
    "I64RemU", "I64And", "I64Or", "I64Xor", "I64Shl", "I64ShrS", "I64ShrU", "I64Rotl", "I64Rotr",
    "F32Abs", "F32Neg", "F32Ceil", "F32Floor", "F32Trunc", "F32Nearest", "F32Sqrt", "F32Add",
    "F32Sub", "F32Mul", "F32Div", "F32Min", "F32Max", "F32Copysign", "F64Abs", "F64Neg", "F64Ceil",
    "F64Floor", "F64Trunc", "F64Nearest", "F64Sqrt", "F64Add", "F64Sub", "F64Mul", "F64Div",
    "F64Min", "F64Max", "F64Copysign", "I32WrapI64", "I32TruncF32S", "I32TruncF32U",
    "I32TruncF64S", "I32TruncF64U", "I64ExtendI32S", "I64ExtendI32U", "I64TruncF32S",
    "I64TruncF32U", "I64TruncF64S", "I64TruncF64U", "F32ConvertI32S", "F32ConvertI32U",
    "F32ConvertI64S", "F32ConvertI64U", "F32DemoteF64", "F64ConvertI32S", "F64ConvertI32U",
    "F64ConvertI64S", "F64ConvertI64U", "F64PromoteF32", "I32ReinterpretF32", "I64ReinterpretF64",
    "F32ReinterpretI32", "F64ReinterpretI64",
    // legacy_exceptions
    "Try", "Catch", "Rethrow", "Delegate", "CatchAll",
    // tail_call
    "ReturnCall",
    // reference_types
    "TypedSelect", "RefNull", "RefIsNull", "RefFunc", "TableSize",
    // gc
    "RefEq", "StructNew", "StructNewDefault", "StructGet", "StructGetS", "StructGetU", "StructSet",
    "ArrayNew", "ArrayNewDefault", "ArrayNewFixed", "ArrayNewData", "ArrayNewElem", "ArrayGet",
    "ArrayGetS", "ArrayGetU", "ArraySet", "ArrayLen", "ArrayFill", "ArrayCopy", "ArrayInitData",
    "ArrayInitElem", "RefTestNonNull", "RefTestNullable", "RefCastNonNull", "RefCastNullable",
    "AnyConvertExtern", "ExternConvertAny", "RefI31", "I31GetS", "I31GetU",
    // sign_extension
    "I32Extend8S", "I32Extend16S", "I64Extend8S", "I64Extend16S", "I64Extend32S",
    // saturating_float_to_int
    "I32TruncSatF32S", "I32TruncSatF32U", "I32TruncSatF64S", "I32TruncSatF64U", "I64TruncSatF32S",
    "I64TruncSatF32U", "I64TruncSatF64S", "I64TruncSatF64U",
    // bulk_memory
    "DataDrop", "ElemDrop",
    // memory_control
    "MemoryDiscard",
    // threads
    "MemoryAtomicNotify", "MemoryAtomicWait32", "MemoryAtomicWait64", "AtomicFence",
    "I32AtomicLoad", "I64AtomicLoad", "I32AtomicLoad8U", "I32AtomicLoad16U", "I64AtomicLoad8U",
    "I64AtomicLoad16U", "I64AtomicLoad32U", "I32AtomicStore", "I64AtomicStore", "I32AtomicStore8",
    "I32AtomicStore16", "I64AtomicStore8", "I64AtomicStore16", "I64AtomicStore32",
    "I32AtomicRmwAdd", "I64AtomicRmwAdd", "I32AtomicRmw8AddU", "I32AtomicRmw16AddU",
    "I64AtomicRmw8AddU", "I64AtomicRmw16AddU", "I64AtomicRmw32AddU", "I32AtomicRmwSub",
    "I64AtomicRmwSub", "I32AtomicRmw8SubU", "I32AtomicRmw16SubU", "I64AtomicRmw8SubU",
    "I64AtomicRmw16SubU", "I64AtomicRmw32SubU", "I32AtomicRmwAnd", "I64AtomicRmwAnd",
    "I32AtomicRmw8AndU", "I32AtomicRmw16AndU", "I64AtomicRmw8AndU", "I64AtomicRmw16AndU",
    "I64AtomicRmw32AndU", "I32AtomicRmwOr", "I64AtomicRmwOr", "I32AtomicRmw8OrU",
    "I32AtomicRmw16OrU", "I64AtomicRmw8OrU", "I64AtomicRmw16OrU", "I64AtomicRmw32OrU",
    "I32AtomicRmwXor", "I64AtomicRmwXor", "I32AtomicRmw8XorU", "I32AtomicRmw16XorU",
    "I64AtomicRmw8XorU", "I64AtomicRmw16XorU", "I64AtomicRmw32XorU", "I32AtomicRmwXchg",
    "I64AtomicRmwXchg", "I32AtomicRmw8XchgU", "I32AtomicRmw16XchgU", "I64AtomicRmw8XchgU",
    "I64AtomicRmw16XchgU", "I64AtomicRmw32XchgU", "I32AtomicRmwCmpxchg", "I64AtomicRmwCmpxchg",
    "I32AtomicRmw8CmpxchgU", "I32AtomicRmw16CmpxchgU", "I64AtomicRmw8CmpxchgU",
    "I64AtomicRmw16CmpxchgU", "I64AtomicRmw32CmpxchgU",
    // shared_everything_threads
    "GlobalAtomicGet", "GlobalAtomicSet", "GlobalAtomicRmwAdd", "GlobalAtomicRmwSub",
    "GlobalAtomicRmwAnd", "GlobalAtomicRmwOr", "GlobalAtomicRmwXor", "GlobalAtomicRmwXchg",
    "GlobalAtomicRmwCmpxchg", "TableAtomicGet", "TableAtomicSet", "TableAtomicRmwXchg",
    "TableAtomicRmwCmpxchg", "StructAtomicGet", "StructAtomicGetS", "StructAtomicGetU",
    "StructAtomicSet", "StructAtomicRmwAdd", "StructAtomicRmwSub", "StructAtomicRmwAnd",
    "StructAtomicRmwOr", "StructAtomicRmwXor", "StructAtomicRmwXchg", "StructAtomicRmwCmpxchg",
    "ArrayAtomicGet", "ArrayAtomicGetS", "ArrayAtomicGetU", "ArrayAtomicSet", "ArrayAtomicRmwAdd",
    "ArrayAtomicRmwSub", "ArrayAtomicRmwAnd", "ArrayAtomicRmwOr", "ArrayAtomicRmwXor",
    "ArrayAtomicRmwXchg", "ArrayAtomicRmwCmpxchg", "RefI31Shared",
    // simd
    "V128Load", "V128Load8x8S", "V128Load8x8U", "V128Load16x4S", "V128Load16x4U", "V128Load32x2S",
    "V128Load32x2U", "V128Load8Splat", "V128Load16Splat", "V128Load32Splat", "V128Load64Splat",
    "V128Load32Zero", "V128Load64Zero", "V128Store", "V128Load8Lane", "V128Load16Lane",
    "V128Load32Lane", "V128Load64Lane", "V128Store8Lane", "V128Store16Lane", "V128Store32Lane",
    "V128Store64Lane", "V128Const", "I8x16Shuffle", "I8x16ExtractLaneS", "I8x16ExtractLaneU",
    "I8x16ReplaceLane", "I16x8ExtractLaneS", "I16x8ExtractLaneU", "I16x8ReplaceLane",
    "I32x4ExtractLane", "I32x4ReplaceLane", "I64x2ExtractLane", "I64x2ReplaceLane",
    "F32x4ExtractLane", "F32x4ReplaceLane", "F64x2ExtractLane", "F64x2ReplaceLane", "I8x16Swizzle",
    "I8x16Splat", "I16x8Splat", "I32x4Splat", "I64x2Splat", "F32x4Splat", "F64x2Splat", "I8x16Eq",
    "I8x16Ne", "I8x16LtS", "I8x16LtU", "I8x16GtS", "I8x16GtU", "I8x16LeS", "I8x16LeU", "I8x16GeS",
    "I8x16GeU", "I16x8Eq", "I16x8Ne", "I16x8LtS", "I16x8LtU", "I16x8GtS", "I16x8GtU", "I16x8LeS",
    "I16x8LeU", "I16x8GeS", "I16x8GeU", "I32x4Eq", "I32x4Ne", "I32x4LtS", "I32x4LtU", "I32x4GtS",
    "I32x4GtU", "I32x4LeS", "I32x4LeU", "I32x4GeS", "I32x4GeU", "I64x2Eq", "I64x2Ne", "I64x2LtS",
    "I64x2GtS", "I64x2LeS", "I64x2GeS", "F32x4Eq", "F32x4Ne", "F32x4Lt", "F32x4Gt", "F32x4Le",
    "F32x4Ge", "F64x2Eq", "F64x2Ne", "F64x2Lt", "F64x2Gt", "F64x2Le", "F64x2Ge", "V128Not",
    "V128And", "V128AndNot", "V128Or", "V128Xor", "V128Bitselect", "V128AnyTrue", "I8x16Abs",
    "I8x16Neg", "I8x16Popcnt", "I8x16AllTrue", "I8x16Bitmask", "I8x16NarrowI16x8S",
    "I8x16NarrowI16x8U", "I8x16Shl", "I8x16ShrS", "I8x16ShrU", "I8x16Add", "I8x16AddSatS",
    "I8x16AddSatU", "I8x16Sub", "I8x16SubSatS", "I8x16SubSatU", "I8x16MinS", "I8x16MinU",
    "I8x16MaxS", "I8x16MaxU", "I8x16AvgrU", "I16x8ExtAddPairwiseI8x16S",
    "I16x8ExtAddPairwiseI8x16U", "I16x8Abs", "I16x8Neg", "I16x8Q15MulrSatS", "I16x8AllTrue",
    "I16x8Bitmask", "I16x8NarrowI32x4S", "I16x8NarrowI32x4U", "I16x8ExtendLowI8x16S",
    "I16x8ExtendHighI8x16S", "I16x8ExtendLowI8x16U", "I16x8ExtendHighI8x16U", "I16x8Shl",
    "I16x8ShrS", "I16x8ShrU", "I16x8Add", "I16x8AddSatS", "I16x8AddSatU", "I16x8Sub",
    "I16x8SubSatS", "I16x8SubSatU", "I16x8Mul", "I16x8MinS", "I16x8MinU", "I16x8MaxS", "I16x8MaxU",
    "I16x8AvgrU", "I16x8ExtMulLowI8x16S", "I16x8ExtMulHighI8x16S", "I16x8ExtMulLowI8x16U",
    "I16x8ExtMulHighI8x16U", "I32x4ExtAddPairwiseI16x8S", "I32x4ExtAddPairwiseI16x8U", "I32x4Abs",
    "I32x4Neg", "I32x4AllTrue", "I32x4Bitmask", "I32x4ExtendLowI16x8S", "I32x4ExtendHighI16x8S",
    "I32x4ExtendLowI16x8U", "I32x4ExtendHighI16x8U", "I32x4Shl", "I32x4ShrS", "I32x4ShrU",
    "I32x4Add", "I32x4Sub", "I32x4Mul", "I32x4MinS", "I32x4MinU", "I32x4MaxS", "I32x4MaxU",
    "I32x4DotI16x8S", "I32x4ExtMulLowI16x8S", "I32x4ExtMulHighI16x8S", "I32x4ExtMulLowI16x8U",
    "I32x4ExtMulHighI16x8U", "I64x2Abs", "I64x2Neg", "I64x2AllTrue", "I64x2Bitmask",
    "I64x2ExtendLowI32x4S", "I64x2ExtendHighI32x4S", "I64x2ExtendLowI32x4U",
    "I64x2ExtendHighI32x4U", "I64x2Shl", "I64x2ShrS", "I64x2ShrU", "I64x2Add", "I64x2Sub",
    "I64x2Mul", "I64x2ExtMulLowI32x4S", "I64x2ExtMulHighI32x4S", "I64x2ExtMulLowI32x4U",
    "I64x2ExtMulHighI32x4U", "F32x4Ceil", "F32x4Floor", "F32x4Trunc", "F32x4Nearest", "F32x4Abs",
    "F32x4Neg", "F32x4Sqrt", "F32x4Add", "F32x4Sub", "F32x4Mul", "F32x4Div", "F32x4Min",
    "F32x4Max", "F32x4PMin", "F32x4PMax", "F64x2Ceil", "F64x2Floor", "F64x2Trunc", "F64x2Nearest",
    "F64x2Abs", "F64x2Neg", "F64x2Sqrt", "F64x2Add", "F64x2Sub", "F64x2Mul", "F64x2Div",
    "F64x2Min", "F64x2Max", "F64x2PMin", "F64x2PMax", "I32x4TruncSatF32x4S", "I32x4TruncSatF32x4U",
    "F32x4ConvertI32x4S", "F32x4ConvertI32x4U", "I32x4TruncSatF64x2SZero",
    "I32x4TruncSatF64x2UZero", "F64x2ConvertLowI32x4S", "F64x2ConvertLowI32x4U",
    "F32x4DemoteF64x2Zero", "F64x2PromoteLowF32x4",
    // relaxed_simd
    "I8x16RelaxedSwizzle", "I32x4RelaxedTruncF32x4S", "I32x4RelaxedTruncF32x4U",
    "I32x4RelaxedTruncF64x2SZero", "I32x4RelaxedTruncF64x2UZero", "F32x4RelaxedMadd",
    "F32x4RelaxedNmadd", "F64x2RelaxedMadd", "F64x2RelaxedNmadd", "I8x16RelaxedLaneselect",
    "I16x8RelaxedLaneselect", "I32x4RelaxedLaneselect", "I64x2RelaxedLaneselect",
    "F32x4RelaxedMin", "F32x4RelaxedMax", "F64x2RelaxedMin", "F64x2RelaxedMax",
    "I16x8RelaxedQ15mulrS", "I16x8RelaxedDotI8x16I7x16S", "I32x4RelaxedDotI8x16I7x16AddS",
    // function_references
    "CallRef", "ReturnCallRef", "RefAsNonNull",
    // stack_switching
    "ContNew", "ContBind", "Suspend", "Resume", "ResumeThrow", "Switch",
    // wide_arithmetic
    "I64Add128", "I64Sub128", "I64MulWideS", "I64MulWideU",
];

/// wasmparser's name for `op`: its variant's name.
fn name_of(op: &Operator) -> String {
    format!("{op:?}")
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect()
}

/// How many SPEC-9.3.9 counts `op` for, by the lists above.
fn counts(op: &Operator) -> u64 {
    let typed = |b: &BlockType| u64::from(!matches!(b, BlockType::Empty));
    match op {
        Operator::Block { blockty } => typed(blockty),
        Operator::Loop { blockty } | Operator::If { blockty } => 1 + typed(blockty),
        Operator::BrTable { targets } => u64::from(targets.len()) + 1,
        op => u64::from(COUNTED_ONCE.contains(&name_of(op).as_str())),
    }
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
                    n += counts(&ops.read().unwrap());
                }
                found.add(index, n);
                index += 1;
            }
            _ => {}
        }
    }
    found
}

/// Every operator in the wasmparser the client builds with, by its
/// `for_each_operator!` listing, as (proposal, name).
macro_rules! listed {
    ($( @$proposal:ident $op:ident $({ $($arg:ident: $argty:ty),* })? => $visit:ident ($($arity:tt)*) )*) => {
        &[$((stringify!($proposal), stringify!($op))),*]
    };
}
const EVERY_OPERATOR: &[(&str, &str)] = wasmparser::for_each_operator!(listed);

/// Every operator wasmparser has is counted or not counted, by name, and
/// none is both (granskning 0129, fynd 4). A wasmparser with an operator
/// more fails here until it is put in one of the lists, after measuring
/// what wasmtime takes to compile many of it (the note says how).
#[test]
fn spec_9_3_9_every_operator_is_counted_or_not() {
    use std::collections::BTreeSet;
    let every: BTreeSet<&str> = EVERY_OPERATOR.iter().map(|(_, name)| *name).collect();
    assert_eq!(
        every.len(),
        EVERY_OPERATOR.len(),
        "a name twice in wasmparser"
    );
    let counted: BTreeSet<&str> = COUNTED_ONCE
        .iter()
        .chain(COUNTED_OTHERWISE)
        .copied()
        .collect();
    let not: BTreeSet<&str> = NOT_COUNTED.iter().copied().collect();
    assert_eq!(not.len(), NOT_COUNTED.len(), "a name twice in NOT_COUNTED");
    let both: Vec<_> = counted.intersection(&not).collect();
    assert!(both.is_empty(), "counted and not: {both:?}");
    let classified: BTreeSet<&str> = counted.union(&not).copied().collect();
    let new: Vec<_> = EVERY_OPERATOR
        .iter()
        .filter(|(_, name)| !classified.contains(name))
        .collect();
    assert!(new.is_empty(), "operators not yet counted or not: {new:?}");
    let gone: Vec<_> = classified.difference(&every).collect();
    assert!(gone.is_empty(), "no longer in wasmparser: {gone:?}");
}

/// Every instruction SPEC-9.3.9 names counts as it says: once, a
/// `br_table` once for each target and the default one, a `block`, `loop`
/// or `if` with a type once more; and the instructions next to them, or
/// that wasmtime was measured to compile in a time that grows only with
/// their number, do not count. The same by opcode as by name.
#[test]
#[ignore = "SPEC-9.3.9: the count of br_table targets, memory.grow and typed blocks comes in the next commit (granskning 0129, fynd 1)"]
fn spec_9_3_9_the_count_is_of_the_instructions_named() {
    let counted = [
        ("(block (br 0))", 1),
        ("(block (br_if 0 (local.get $i)))", 1),
        ("(block (br_table 0 0 0 0 (local.get $i)))", 4),
        ("(block (block (br_table 0 1 (local.get $i))))", 2),
        ("(if (local.get $i) (then (nop)) (else (nop)))", 1),
        ("(loop)", 1),
        ("(drop (block (result i32) (local.get $i)))", 1),
        ("(local.get $i) (block (param i32) (drop))", 1),
        ("(drop (block (type $r) (i32.const 0)))", 1),
        ("(drop (loop (result i32) (local.get $i)))", 2),
        (
            "(drop (if (result i32) (local.get $i) (then (local.get $i)) (else (local.get $i))))",
            2,
        ),
        ("(drop (memory.grow (local.get $i)))", 1),
        ("(drop (memory.grow (i32.const 0)))", 1),
        ("(block (br_on_null 0 (local.get $f)) (drop))", 1),
        // These three in a block with a result: once more for it.
        (
            "(drop (block (result funcref) (br_on_non_null 0 (local.get $f)) (ref.null func)))",
            2,
        ),
        (
            "(drop (block (result (ref i31)) (br_on_cast 0 anyref (ref i31) (local.get $a)) \
             (drop) (ref.i31 (i32.const 0))))",
            2,
        ),
        (
            "(drop (block (result anyref) (br_on_cast_fail 0 anyref (ref i31) (local.get $a)) \
             (drop) (ref.null any)))",
            2,
        ),
        ("(block (try_table (catch_all 0) (nop)))", 1),
        ("(throw $e)", 1),
        (
            "(throw_ref (block (result exnref) (try_table (catch_all_ref 0) (throw $e)) \
             (unreachable)))",
            4,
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
/// under a sixth of theirs. Each page reaches the engine.
#[test]
#[ignore = "SPEC-9.3.9: the count of br_table targets, memory.grow and typed blocks comes in the next commit (granskning 0129, fynd 1)"]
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
                found.squared * 6 <= compile_limit::MAX_MODULE_BRANCHES_SQUARED,
                "{name}"
            );
            assert!(
                found.total * 6 <= compile_limit::MAX_MODULE_BRANCHES,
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
