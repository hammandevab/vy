//! The client's limit on what it compiles (SPEC-9.3.9): what the ABI check
//! counts while it validates a module, and a module over the limit refused
//! before any engine is started (granskning 0126, fynd 4).

use crate::{sha256, Error, Options, Runtime, Wasmtime};
use vy_abi::limits;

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
#[ignore = "SPEC-9.3.9: the client does not count what it compiles yet (granskning 0126, fynd 4)"]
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
#[ignore = "SPEC-9.3.9: the client does not count what it compiles yet (granskning 0126, fynd 4)"]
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
