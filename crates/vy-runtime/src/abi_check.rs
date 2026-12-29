//! Static ABI validation of a module before it is compiled (SPEC §4.2, §5.1, §5.2).
//!
//! Used by `Runtime::load` and by `vy-cli check-abi`, so both report the same problems.
//! The validation also counts, function by function, the instructions the
//! compiled code branches at ([`Branches`]), for the client's limit on what
//! it compiles (`crate::compile_limit`, SPEC-9.3.9): one pass over the code
//! where a second would double the time the check takes.

use crate::Error;
use std::collections::BTreeMap;

/// Name the module must export its linear memory under so the host can read
/// `(ptr, len)` arguments. See `docs/BUILD-NOTES.md` on SPEC-4.2.1.
pub const MEMORY_EXPORT: &str = "memory";

/// WebAssembly proposals a module may use: wasmparser's defaults without
/// relaxed SIMD, whose instructions may differ between CPUs (SPEC-2.1.5).
/// Mirrors the engine configuration in `crate::engine`.
fn features() -> wasmparser::WasmFeatures {
    wasmparser::WasmFeatures::default() & !wasmparser::WasmFeatures::RELAXED_SIMD
}

/// Result of validating a module against SPEC §4.2 and §5.
#[derive(Debug, Default)]
pub struct AbiReport {
    /// Human-readable problems; empty means the module conforms.
    pub problems: Vec<String>,
    /// Things that conform but will bite: a module whose initial memory is
    /// 4095 pages or more leaves at most one page under the 4096-page cap
    /// for `memory_max >= initial + 1` (SPEC-8.1.3).
    pub warnings: Vec<String>,
    /// Imports found, by name.
    pub imports: Vec<String>,
    /// Function exports found, by name.
    pub exports: Vec<String>,
    /// Declared memory limits in pages (min, max).
    pub memory: Option<(u64, Option<u64>)>,
    /// The instructions each function branches at, counted while it was
    /// validated: the client's own measure of what compiling the module
    /// costs (SPEC-9.3.9), not the ABI's, so never a problem here.
    pub branches: Branches,
}

/// What [`check_abi_bytes`] counted of the instructions the compiled code
/// branches at, in every function the module defines (SPEC-9.3.9).
///
/// Counted once each: `br`, `br_if`, `if`, `loop`, `br_on_null`,
/// `br_on_non_null`, `br_on_cast`, `br_on_cast_fail`, `try_table`,
/// `throw`, `throw_ref`, `call_indirect`, `return_call_indirect`,
/// `table.get`, `table.set`, `table.grow`, `table.fill`, `table.copy`,
/// `table.init`, `memory.grow`, `memory.fill`, `memory.copy` and
/// `memory.init`; a `br_table` once for each of its targets, the default
/// one too; and once more each `block`, `loop` and `if` with parameters or
/// results. Those are what wasmtime with fuel was measured to compile in a
/// time that grows faster than their number (`docs/notes/kompileringsvakt.md`,
/// granskning 0129), and those of the same kind.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Branches {
    /// The most in one function.
    pub most: u64,
    /// That function's index among all functions, imports first.
    pub function: u32,
    /// Each function's count squared, the squares added.
    pub squared: u64,
    /// All of them, in every function.
    pub total: u64,
    /// The [`LARGEST`] functions with the most, the most first: each one's
    /// index and count. For whoever must make the module smaller.
    pub largest: Vec<(u32, u64)>,
}

/// So many of the functions with the most branches are told of.
pub const LARGEST: usize = 10;

impl Branches {
    /// Count function `function`'s `n`.
    pub(crate) fn add(&mut self, function: u32, n: u64) {
        if n > self.most {
            self.most = n;
            self.function = function;
        }
        // `n` is at most about the function's size in bytes, so under 2^32;
        // saturating all the same.
        self.squared = self.squared.saturating_add(n.saturating_mul(n));
        self.total = self.total.saturating_add(n);
        if n > 0 && (self.largest.len() < LARGEST || self.largest[LARGEST - 1].1 < n) {
            // After those with as many, so that the order is the module's.
            let at = self.largest.partition_point(|(_, m)| *m >= n);
            self.largest.insert(at, (function, n));
            self.largest.truncate(LARGEST);
        }
    }
}

/// How many [`Branches`] the instruction `reader` is at counts for. Read
/// from its opcode and the immediate right after it, without decoding the
/// rest: the validator reads the instruction right after, and tests hold
/// the table to wasmparser's names and every operator wasmparser has to a
/// class (`compile_limit_tests`).
fn branches_at(reader: &wasmparser::BinaryReader<'_>) -> u64 {
    // A block type other than 0x40 (none) has parameters or results.
    fn typed(at: &mut wasmparser::BinaryReader<'_>) -> u64 {
        u64::from(!matches!(at.read_u8(), Ok(0x40)))
    }
    let mut at = reader.clone();
    match at.read_u8() {
        // block, counted only with a type
        Ok(0x02) => typed(&mut at),
        // loop and if, and once more with a type
        Ok(0x03 | 0x04) => 1 + typed(&mut at),
        // throw, throw_ref, br, br_if, call_indirect, return_call_indirect,
        // try_table, table.get, table.set, memory.grow, br_on_null,
        // br_on_non_null
        Ok(0x08 | 0x0a | 0x0c | 0x0d | 0x11 | 0x13 | 0x1f | 0x25 | 0x26 | 0x40)
        | Ok(0xd5 | 0xd6) => 1,
        // br_table: each target, and the default one
        Ok(0x0e) => at.read_var_u32().map_or(0, |n| u64::from(n) + 1),
        // br_on_cast, br_on_cast_fail
        Ok(0xfb) => u64::from(matches!(at.read_var_u32(), Ok(24 | 25))),
        // memory.init, memory.copy, memory.fill, table.init, table.copy,
        // table.grow, table.fill
        Ok(0xfc) => u64::from(matches!(
            at.read_var_u32(),
            Ok(8 | 10 | 11 | 12 | 14 | 15 | 17)
        )),
        _ => 0,
    }
}

/// Validate `bytes` as [`wasmparser::Validator::validate_all`] does, with
/// [`features`]: every section first, then every function's code, and
/// count the [`Branches`] of each function on the way.
fn validate(bytes: &[u8]) -> Result<Branches, wasmparser::BinaryReaderError> {
    use wasmparser::{FuncValidatorAllocations, Parser, ValidPayload, Validator};

    let mut validator = Validator::new_with_features(features());
    let mut parser = Parser::new(0);
    parser.set_features(features());
    let mut functions = Vec::new();
    for payload in parser.parse_all(bytes) {
        if let ValidPayload::Func(func, body) = validator.payload(&payload?)? {
            functions.push((func, body));
        }
    }
    let mut branches = Branches::default();
    let mut allocations = FuncValidatorAllocations::default();
    for (func, body) in functions {
        let mut func = func.into_validator(allocations);
        let mut reader = body.get_binary_reader();
        func.read_locals(&mut reader)?;
        reader.set_features(*func.features());
        let mut n = 0;
        while !reader.eof() {
            n += branches_at(&reader);
            reader.visit_operator(&mut func.visitor(reader.original_position()))??;
        }
        func.finish(reader.original_position())?;
        branches.add(func.index(), n);
        allocations = func.into_allocations();
    }
    Ok(branches)
}

impl AbiReport {
    /// The lowest minor ABI version that has every import the module
    /// makes from namespace `vy`: what its manifest must declare at least
    /// (SPEC-4.3.4). Imports the ABI does not know count for nothing here;
    /// they are problems already.
    pub fn abi_minor_needed(&self) -> u32 {
        self.imports
            .iter()
            .filter_map(|name| vy_abi::import_since(name))
            .max()
            .unwrap_or(0)
    }

    /// Add a problem for every import that a minor version later than
    /// `declared` added (SPEC-4.3.4).
    pub fn newer_than(&mut self, declared: u32) {
        for name in &self.imports {
            if let Some(since) = vy_abi::import_since(name).filter(|&m| m > declared) {
                self.problems.push(format!(
                    "import vy::{name} is ABI {major}.{since} but the manifest declares \
                     {major}.{declared} (SPEC-4.3.4)",
                    major = vy_abi::ABI_MAJOR
                ));
            }
        }
    }

    /// True when no problems were found.
    pub fn ok(&self) -> bool {
        self.problems.is_empty()
    }
}

impl std::fmt::Display for AbiReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "exports: {}", self.exports.join(", "))?;
        writeln!(f, "imports: {}", self.imports.join(", "))?;
        match self.memory {
            Some((min, Some(max))) => writeln!(f, "memory: {min}..{max} pages")?,
            Some((min, None)) => writeln!(f, "memory: {min}.. pages (no max)")?,
            None => writeln!(f, "memory: none")?,
        }
        for w in &self.warnings {
            writeln!(f, "warning: {w}")?;
        }
        // The lowest version that has every import the module makes: what
        // its manifest has to say, at least (SPEC-4.3.4).
        let abi = format!("ABI {}.{}", vy_abi::ABI_MAJOR, self.abi_minor_needed());
        if self.problems.is_empty() {
            writeln!(f, "{abi}: OK")
        } else {
            writeln!(f, "{abi}: {} problem(s)", self.problems.len())?;
            for p in &self.problems {
                writeln!(f, "  - {p}")?;
            }
            Ok(())
        }
    }
}

fn ty(v: wasmparser::ValType) -> Option<vy_abi::Ty> {
    use wasmparser::ValType as V;
    match v {
        V::I32 => Some(vy_abi::Ty::I32),
        V::I64 => Some(vy_abi::Ty::I64),
        V::F32 => Some(vy_abi::Ty::F32),
        _ => None,
    }
}

fn sig_matches(ft: &wasmparser::FuncType, sig: &vy_abi::Sig) -> bool {
    let params: Option<Vec<_>> = ft.params().iter().map(|v| ty(*v)).collect();
    let results: Option<Vec<_>> = ft.results().iter().map(|v| ty(*v)).collect();
    match (params, results) {
        (Some(p), Some(r)) => p == sig.params && r.as_slice() == sig.result.as_slice(),
        _ => false,
    }
}

fn describe(ft: &wasmparser::FuncType) -> String {
    format!("{:?} -> {:?}", ft.params(), ft.results())
}

fn invalid(e: wasmparser::BinaryReaderError) -> Error {
    Error::Invalid(e.to_string())
}

/// Validate wasm bytes against the Vy ABI (SPEC-4.2.1, SPEC-4.2.2, SPEC-4.2.3, SPEC-5.1.*, SPEC-5.2.*).
///
/// `Err` means the bytes are not WebAssembly at all; a returned report may
/// still list problems.
pub fn check_abi_bytes(bytes: &[u8]) -> Result<AbiReport, Error> {
    use wasmparser::{ExternalKind, Parser, Payload, TypeRef};

    let mut report = AbiReport {
        branches: validate(bytes).map_err(invalid)?,
        ..AbiReport::default()
    };
    let mut types: Vec<wasmparser::FuncType> = Vec::new();
    // function index space: imported functions first, then defined
    let mut func_types: Vec<u32> = Vec::new();
    let mut exports: BTreeMap<String, u32> = BTreeMap::new();
    let mut memory_exported = false;

    for payload in Parser::new(0).parse_all(bytes) {
        match payload.map_err(invalid)? {
            Payload::TypeSection(reader) => {
                for t in reader.into_iter_err_on_gc_types() {
                    types.push(t.map_err(invalid)?);
                }
            }
            Payload::ImportSection(reader) => {
                for imp in reader {
                    let imp = imp.map_err(invalid)?;
                    match imp.ty {
                        TypeRef::Func(tidx) => {
                            func_types.push(tidx);
                            report.imports.push(imp.name.to_string());
                            if imp.module != vy_abi::IMPORT_MODULE {
                                let what = if imp.module.starts_with("wasi") {
                                    "WASI import (SPEC-4.2.3)"
                                } else {
                                    "import outside namespace `vy` (SPEC-4.2.2)"
                                };
                                report
                                    .problems
                                    .push(format!("{what}: {}::{}", imp.module, imp.name));
                                continue;
                            }
                            match vy_abi::import(imp.name) {
                                None => report
                                    .problems
                                    .push(format!("unknown import vy::{} (SPEC-5.2)", imp.name)),
                                Some(sig) => {
                                    let ft = &types[tidx as usize];
                                    if !sig_matches(ft, sig) {
                                        report.problems.push(format!(
                                            "import vy::{} has signature {} but SPEC-5.2 says {:?} -> {:?}",
                                            imp.name,
                                            describe(ft),
                                            sig.params,
                                            sig.result
                                        ));
                                    }
                                }
                            }
                        }
                        other => report.problems.push(format!(
                            "non-function import {}::{} ({other:?}) (SPEC-4.2.2)",
                            imp.module, imp.name
                        )),
                    }
                }
            }
            Payload::FunctionSection(reader) => {
                for t in reader {
                    func_types.push(t.map_err(invalid)?);
                }
            }
            Payload::MemorySection(reader) => {
                for m in reader {
                    let m = m.map_err(invalid)?;
                    report.memory = Some((m.initial, m.maximum));
                    if m.initial + 1 >= u64::from(vy_abi::limits::MAX_MEMORY_PAGES) {
                        report.warnings.push(format!(
                            "initial memory of {} pages leaves at most one page of growth: memory_max must be at least initial + 1 and at most {} (SPEC-8.1.3)",
                            m.initial,
                            vy_abi::limits::MAX_MEMORY_PAGES
                        ));
                    }
                    if m.shared {
                        report
                            .problems
                            .push("shared memory requires threads (SPEC-4.2.3)".into());
                    }
                    if let Some(max) = m.maximum {
                        if max > u64::from(vy_abi::limits::MAX_MEMORY_PAGES) {
                            report.problems.push(format!(
                                "memory max {max} pages exceeds {} (SPEC-8.1.3)",
                                vy_abi::limits::MAX_MEMORY_PAGES
                            ));
                        }
                    }
                }
            }
            Payload::StartSection { .. } => {
                report.problems.push(
                    "module has a start function; the host enters a module only through the six exports (SPEC-5.3.4)"
                        .into(),
                );
            }
            Payload::ExportSection(reader) => {
                for e in reader {
                    let e = e.map_err(invalid)?;
                    match e.kind {
                        ExternalKind::Func => {
                            exports.insert(e.name.to_string(), e.index);
                        }
                        ExternalKind::Memory if e.name == MEMORY_EXPORT => memory_exported = true,
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    if report.memory.is_none() {
        report
            .problems
            .push("module defines no linear memory".into());
    } else if !memory_exported {
        report.problems.push(format!(
            "linear memory is not exported as `{MEMORY_EXPORT}`; the host cannot read (ptr, len) arguments"
        ));
    }

    for sig in vy_abi::EXPORTS {
        match exports.get(sig.name) {
            None => report
                .problems
                .push(format!("missing export {} (SPEC-4.2.1)", sig.name)),
            Some(&idx) => {
                let tidx = func_types.get(idx as usize).copied().ok_or_else(|| {
                    Error::Invalid(format!("export {} has bad function index", sig.name))
                })?;
                let ft = &types[tidx as usize];
                if !sig_matches(ft, sig) {
                    report.problems.push(format!(
                        "export {} has signature {} but SPEC-5.1 says {:?} -> {:?}",
                        sig.name,
                        describe(ft),
                        sig.params,
                        sig.result
                    ));
                }
            }
        }
    }
    for name in exports.keys() {
        if vy_abi::export(name).is_none() {
            report
                .problems
                .push(format!("extra function export {name} (SPEC-4.2.1)"));
        }
    }
    report.exports = exports.keys().cloned().collect();
    if report.exports.is_empty() && report.imports.is_empty() {
        return Err(Error::Invalid(
            "module has neither imports nor exports".into(),
        ));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"
        (module
          (import "vy" "dl_begin" (func (result i32)))
          (import "vy" "dl_rect" (func (param f32 f32 f32 f32 f32 i32) (result i32)))
          (memory (export "memory") 1 16)
          (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
          (func (export "vy_frame") (param i32) (result i32) i32.const 0)
          (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
          (func (export "vy_resize") (param i32 i32 f32))
          (func (export "vy_suspend") (result i32) i32.const 0)
          (func (export "vy_alloc") (param i32) (result i32) i32.const 0))
    "#;

    fn wasm(wat: &str) -> Vec<u8> {
        wat::parse_str(wat).unwrap()
    }

    /// SPEC-4.2.1, SPEC-5.1.1..5.1.6: a module with exactly the six exports passes.
    #[test]
    fn spec_4_2_1_conforming_module_passes() {
        let r = check_abi_bytes(&wasm(GOOD)).unwrap();
        assert!(r.ok(), "{r}");
        assert_eq!(r.exports.len(), 6);
    }

    /// SPEC-4.2.1: a missing export is reported.
    #[test]
    fn spec_4_2_1_missing_export_fails() {
        let wat = GOOD.replace(
            r#"(func (export "vy_alloc") (param i32) (result i32) i32.const 0)"#,
            "",
        );
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(
            r.problems
                .iter()
                .any(|p| p.contains("missing export vy_alloc")),
            "{r}"
        );
    }

    /// SPEC-4.2.1: an extra function export is reported.
    #[test]
    fn spec_4_2_1_extra_export_fails() {
        let wat = GOOD.replace("(memory", r#"(func (export "extra")) (memory"#);
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(
            r.problems
                .iter()
                .any(|p| p.contains("extra function export extra")),
            "{r}"
        );
    }

    /// SPEC-4.2.5, SPEC-5.3.4: a start function is an entry point outside the six exports.
    #[test]
    fn spec_5_3_4_start_function_rejected() {
        let wat = GOOD.replace("(memory", "(func $s) (start $s) (memory");
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(
            r.problems.iter().any(|p| p.contains("start function")),
            "{r}"
        );
    }

    /// SPEC-4.2.1: memory must be exported as `memory` so the host can read arguments.
    #[test]
    fn spec_4_2_1_memory_export_required() {
        let wat = GOOD.replace(r#"(memory (export "memory") 1 16)"#, "(memory 1 16)");
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(r.problems.iter().any(|p| p.contains("not exported")), "{r}");
    }

    /// SPEC-5.1.2: a wrong export signature is reported.
    #[test]
    fn spec_5_1_2_wrong_signature_fails() {
        let wat = GOOD.replace(
            r#"(func (export "vy_frame") (param i32) (result i32) i32.const 0)"#,
            r#"(func (export "vy_frame") (param i64) (result i32) i32.const 0)"#,
        );
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(
            r.problems
                .iter()
                .any(|p| p.starts_with("export vy_frame has signature")),
            "{r}"
        );
    }

    /// SPEC-4.2.2: imports outside namespace `vy` are reported.
    #[test]
    fn spec_4_2_2_foreign_namespace_fails() {
        let wat = GOOD.replace(
            r#"(import "vy" "dl_begin" (func (result i32)))"#,
            r#"(import "env" "dl_begin" (func (result i32)))"#,
        );
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(
            r.problems.iter().any(|p| p.contains("outside namespace")),
            "{r}"
        );
    }

    /// SPEC-4.2.3: WASI imports are reported.
    #[test]
    fn spec_4_2_3_wasi_import_fails() {
        let wat = GOOD.replace(
            r#"(import "vy" "dl_begin" (func (result i32)))"#,
            r#"(import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))"#,
        );
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(r.problems.iter().any(|p| p.contains("WASI import")), "{r}");
    }

    /// SPEC-5.2.3: an import with the wrong signature is reported.
    #[test]
    fn spec_5_2_3_wrong_import_signature_fails() {
        let wat = GOOD.replace(
            r#"(import "vy" "dl_rect" (func (param f32 f32 f32 f32 f32 i32) (result i32)))"#,
            r#"(import "vy" "dl_rect" (func (param f32 f32 f32 f32 f32 i32)))"#,
        );
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(
            r.problems
                .iter()
                .any(|p| p.starts_with("import vy::dl_rect has signature")),
            "{r}"
        );
    }

    /// SPEC-8.1.3: memory max above 4096 pages is reported; an initial
    /// memory of 4095 pages or more is a warning, since no manifest can then
    /// satisfy `memory_max >= initial + 1` within the cap.
    #[test]
    fn spec_8_1_3_memory_max_limit() {
        let wat = GOOD.replace(
            "(memory (export \"memory\") 1 16)",
            "(memory (export \"memory\") 1 5000)",
        );
        let r = check_abi_bytes(&wasm(&wat)).unwrap();
        assert!(r.problems.iter().any(|p| p.contains("exceeds 4096")), "{r}");
        assert!(r.warnings.is_empty());
        for (initial, warn) in [(4094, false), (4095, true), (4096, true)] {
            let wat = GOOD.replace(
                "(memory (export \"memory\") 1 16)",
                &format!("(memory (export \"memory\") {initial})"),
            );
            let r = check_abi_bytes(&wasm(&wat)).unwrap();
            assert!(r.ok(), "{initial}: a warning is not a problem: {r}");
            assert_eq!(
                r.warnings.iter().any(|w| w.contains("SPEC-8.1.3")),
                warn,
                "{initial}: {r}"
            );
            assert_eq!(format!("{r}").contains("warning:"), warn);
        }
    }

    /// SPEC-2.1.6: bytes that are not WebAssembly are rejected, never interpreted.
    #[test]
    fn spec_2_1_6_non_wasm_rejected() {
        assert!(matches!(check_abi_bytes(b"<html>"), Err(Error::Invalid(_))));
    }
}
