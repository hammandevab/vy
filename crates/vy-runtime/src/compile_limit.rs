//! The client's limit on what it compiles (SPEC-9.3.9).
//!
//! wasmtime with fuel (`consume_fuel`) compiles a function in a time that
//! grows as the square of the number of places its code branches: a
//! release build takes about 0.4 s for a function of 4 096 `loop`s, 5 s
//! for one of 16 000, and 42 s for one of 80 000 `br_if`s (granskning 0126,
//! fynd 4). Fuel is what makes it so for the branches proper: without it
//! the same functions compile in milliseconds. `call_indirect` and
//! `table.get` grow the same way with fuel or without it; `memory.grow`,
//! `memory.fill` and their kind, the targets of a `br_table` and blocks
//! with parameters or results with it (granskning 0129, fynd 1).
//! `docs/notes/kompileringsvakt.md` has the numbers.
//!
//! So before anything is compiled, [`check`] looks at what the ABI check
//! counted while it validated the module ([`Branches`]) and refuses a
//! module with a function over [`MAX_FUNCTION_BRANCHES`], whose functions
//! each count squared add up to more than [`MAX_MODULE_BRANCHES_SQUARED`],
//! or that has more than [`MAX_MODULE_BRANCHES`] in all. This is the
//! client's own measure, not the ABI's: `Runtime::load_with`, which every
//! host loads through (the window's tab process, `vy-cli`, `vy-publish
//! build`, the web view's core), applies it after the ABI check and before
//! an engine sees the module, and `vy-cli check-abi` reports it.
//!
//! What the count bounds is the part of the time that grows faster than
//! the number of what it counts. Other costs of a compilation, as time in
//! proportion to the module's size or memory that grows with locals times
//! blocks (granskning 0129, fynd 2), are not counted here.

use crate::abi_check::Branches;
use crate::Error;
use wasmparser::{KnownCustom, Name, Parser, Payload};

/// The most branches one function may have: about 0.4-0.8 s to compile in
/// release on a 2-core machine, the worst kinds measured. The largest of
/// the 28 pages in `target/wasm` has 1 104 (Arena), Arena's room module
/// 1 095.
pub const MAX_FUNCTION_BRANCHES: u64 = 4096;

/// The most the functions' branches may come to, each count squared and the
/// squares added: two functions of 4 096, about 1 s. Arena comes to
/// 4 010 501.
pub const MAX_MODULE_BRANCHES_SQUARED: u64 = 1 << 25;

/// The most branches a module may have in all, in any number of functions:
/// what each costs grows no faster than their number then, but is up to
/// ten times what a byte of other code costs. Arena has 15 457.
pub const MAX_MODULE_BRANCHES: u64 = 1 << 17;

/// What the error says each count is of.
const WHAT: &str = "branching instructions (br, br_if, the targets of a br_table, if, loop, \
                    typed blocks, call_indirect, table, memory.grow and bulk memory instructions \
                    and the like)";

/// Refuse the module `wasm`, whose [`Branches`] the ABI check counted, when
/// compiling it would take the time the limits keep a compilation from
/// (SPEC-9.3.9). The error names the function, by the module's name
/// section where it has one, and says what to change.
pub fn check(found: &Branches, wasm: &[u8]) -> Result<(), Error> {
    let why = "since the time to compile grows faster than their number (SPEC-9.3.9)";
    let function = || match function_name(wasm, found.function) {
        Some(name) => format!("function {} ({name:?})", found.function),
        None => format!("function {}", found.function),
    };
    if found.most > MAX_FUNCTION_BRANCHES {
        return Err(Error::CompileLimit(format!(
            "{} has {} {WHAT}; this client compiles at most {MAX_FUNCTION_BRANCHES} in one \
             function, {why}. Split the function into smaller ones",
            function(),
            found.most
        )));
    }
    if found.squared > MAX_MODULE_BRANCHES_SQUARED {
        return Err(Error::CompileLimit(format!(
            "the functions' {WHAT}, each function's count squared, add up to {}; this client \
             compiles at most {MAX_MODULE_BRANCHES_SQUARED}, {why}. Split the largest functions \
             into smaller ones: {} has {}",
            found.squared,
            function(),
            found.most
        )));
    }
    if found.total > MAX_MODULE_BRANCHES {
        return Err(Error::CompileLimit(format!(
            "the module has {} {WHAT}; this client compiles at most {MAX_MODULE_BRANCHES} in one \
             module, {why}. The module must have fewer of them",
            found.total
        )));
    }
    Ok(())
}

/// The functions of [`Branches::largest`] with the names the module gives
/// them: `page::event 1912`, or `function 88 1912` where it gives none.
/// The page wrote the names, so what is not a plain character is left out.
pub fn largest(found: &Branches, wasm: &[u8]) -> Vec<String> {
    found
        .largest
        .iter()
        .map(|(index, n)| match function_name(wasm, *index) {
            Some(name) => {
                let name: String = name.chars().filter(|c| !c.is_control()).collect();
                format!("{name} {n}")
            }
            None => format!("function {index} {n}"),
        })
        .collect()
}

/// The name the module's name section gives function `index`, if it has
/// one: the first 80 characters, for an error. The page wrote it, so the
/// error shows it quoted.
fn function_name(wasm: &[u8], index: u32) -> Option<String> {
    for payload in Parser::new(0).parse_all(wasm) {
        let Ok(Payload::CustomSection(custom)) = payload else {
            continue;
        };
        let KnownCustom::Name(names) = custom.as_known() else {
            continue;
        };
        for name in names {
            let Ok(Name::Function(map)) = name else {
                continue;
            };
            for naming in map.into_iter().flatten() {
                if naming.index == index {
                    return Some(naming.name.chars().take(80).collect());
                }
            }
        }
    }
    None
}
