//! The client's limit on what it compiles (SPEC-9.3.9).
//!
//! wasmtime with fuel (`consume_fuel`) compiles a function in a time that
//! grows as the square of the number of places its code branches: a
//! release build takes about 0.4 s for a function of 4 096 `loop`s, 5 s
//! for one of 16 000, and 42 s for one of 80 000 `br_if`s (granskning 0126,
//! fynd 4). Fuel is what makes it so for the branches proper: without it
//! the same functions compile in milliseconds. `call_indirect` and
//! `table.get` grow the same way with fuel or without it, `memory.fill`
//! and its kind with it. `docs/notes/kompileringsvakt.md` has the numbers.
//!
//! So before anything is compiled, [`check`] looks at what the ABI check
//! counted while it validated the module ([`Branches`]) and refuses a
//! module with a function over [`MAX_FUNCTION_BRANCHES`], whose functions
//! each count squared add up to more than [`MAX_MODULE_BRANCHES_SQUARED`],
//! or that has more than [`MAX_MODULE_BRANCHES`] in all. This is the
//! client's own measure, not the ABI's: `Runtime::load_with`, which every
//! host loads through (the window's tab process, `vy-cli`, the web view's
//! core), applies it after the ABI check and before an engine sees the
//! module.

use crate::abi_check::Branches;
use crate::Error;

/// The most branches one function may have: about 0.4-0.6 s to compile in
/// release on a 2-core machine, the worst kinds measured. The largest of
/// the 28 pages in `target/wasm` has 999 (Arena), Arena's room module 1 046.
pub const MAX_FUNCTION_BRANCHES: u64 = 4096;

/// The most the functions' branches may come to, each count squared and the
/// squares added: two functions of 4 096, about 1 s. Arena comes to
/// 3 349 607.
pub const MAX_MODULE_BRANCHES_SQUARED: u64 = 1 << 25;

/// The most branches a module may have in all, in any number of functions:
/// what each costs grows no faster than their number then, but is up to
/// ten times what a byte of other code costs. Arena has 14 217.
pub const MAX_MODULE_BRANCHES: u64 = 1 << 17;

/// What the error says each count is of.
const WHAT: &str = "branching instructions (br, br_if, br_table, if, loop, call_indirect, \
                    table and bulk memory instructions and the like)";

/// Refuse a module whose [`Branches`] would take the time the limits keep
/// a compilation from (SPEC-9.3.9).
pub fn check(found: &Branches) -> Result<(), Error> {
    let why = "since the time to compile grows faster than their number (SPEC-9.3.9)";
    if found.most > MAX_FUNCTION_BRANCHES {
        return Err(Error::CompileLimit(format!(
            "function {} has {} {WHAT}; this client compiles at most {MAX_FUNCTION_BRANCHES} \
             in one function, {why}",
            found.function, found.most
        )));
    }
    if found.squared > MAX_MODULE_BRANCHES_SQUARED {
        return Err(Error::CompileLimit(format!(
            "the functions' {WHAT}, each function's count squared, add up to {}; this client \
             compiles at most {MAX_MODULE_BRANCHES_SQUARED}, {why}",
            found.squared
        )));
    }
    if found.total > MAX_MODULE_BRANCHES {
        return Err(Error::CompileLimit(format!(
            "the module has {} {WHAT}; this client compiles at most {MAX_MODULE_BRANCHES} in one \
             module, {why}",
            found.total
        )));
    }
    Ok(())
}
