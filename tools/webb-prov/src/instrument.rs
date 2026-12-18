//! The page's module rewritten for a browser (W0, question 1): it counts the
//! fuel the client's wasmtime counts, gives the NaN bits the client's
//! cranelift gives, and cannot grow its memory past `memory_max`.
//!
//! **Fuel.** wasmtime 50 with `consume_fuel` (vy-runtime's engine) charges
//! by `default_operator_cost` in wasmtime-environ's `tunables.rs`: 0 for
//! `nop`, `drop`, `block`, `loop`, `unreachable`, `return`, `else` and
//! `end`, 1 for every other instruction, 1 when a function is entered
//! (`fuel_consumed: 1` in wasmtime-cranelift's `func_environ.rs`), and per
//! unit for the bulk instructions: a byte for `memory.copy`, `memory.fill`
//! and `memory.init`, a page for a `memory.grow` that succeeds. Cranelift
//! adds the cost of the instructions it has passed at the points where
//! control can leave straight-line code (calls, branches, `if`, `else`,
//! `end`, `loop`, `return`, `unreachable`) and checks the count at function
//! entry and loop headers. The rewrite does the same: before each such
//! point it adds the cost of the instructions since the last one to an
//! exported global, `vy_fuel`, and at function entry and loop headers it
//! traps when the count has reached `vy_fuel_limit`. Code after an
//! unconditional branch is never run, so what is added there is never
//! counted, as cranelift does not count it. The instructions the rewrite
//! adds are not counted.
//!
//! **NaN.** The client's engine has `cranelift_nan_canonicalization`: the
//! result of every floating-point arithmetic instruction that is a NaN
//! becomes the canonical one (`is_fp_arith` in cranelift-codegen's
//! `nan_canonicalization.rs`). A browser gives the processor's NaN (on
//! x86, a negative one for 0/0). The rewrite adds the same select after
//! the same scalar instructions; a module with SIMD float arithmetic is
//! refused, since W0 does not rewrite vectors.
//!
//! **Memory.** The memory's `max` is lowered to `memory_max`, so a
//! `memory.grow` past it returns -1 as with the client's store limits.
//!
//! **`f32` as bits ([`for_web`]).** An `f32` the page passes to an import
//! becomes a JavaScript number on the way to the glue and an `f32` again,
//! and a signalling NaN comes out quiet (granskning 0120, fynd 3). For a
//! web page every import with an `f32` parameter is imported with `i32`
//! in its place, and the page calls it through a small function of its own
//! that hands over the bits (`i32.reinterpret_f32`). The function is not
//! counted, as the client counts no instruction for passing an argument.

use wasmparser::{BinaryReader, CodeSectionReader, MemorySectionReader, Operator, ValType};

/// The global the page's code adds its fuel to, exported as an `i64`.
pub const FUEL_EXPORT: &str = "vy_fuel";
/// The global the count is checked against, exported as an `i64`.
pub const LIMIT_EXPORT: &str = "vy_fuel_limit";

/// A rewritten module and what was done to it.
pub struct Instrumented {
    /// The module's new bytes.
    pub wasm: Vec<u8>,
    /// Places where fuel is added.
    pub charges: u32,
    /// Places where the count is checked.
    pub checks: u32,
    /// Places where a NaN is made canonical.
    pub nan_sites: u32,
}

/// Rewrite `wasm` (already through the ABI check). `canon_nan` adds the
/// NaN rewrite; without it the count is the same and the module faster.
/// The imports keep their signatures, so the module runs in the client's
/// engine too (`vy-runtime`'s `fuel_price_tests.rs`).
pub fn instrument(
    wasm: &[u8],
    memory_max_pages: u32,
    canon_nan: bool,
) -> Result<Instrumented, String> {
    rewrite(wasm, memory_max_pages, canon_nan, false)
}

/// [`instrument`] for a web page: and every `f32` the page passes to an
/// import passed as its bits.
pub fn for_web(
    wasm: &[u8],
    memory_max_pages: u32,
    canon_nan: bool,
) -> Result<Instrumented, String> {
    rewrite(wasm, memory_max_pages, canon_nan, true)
}

fn rewrite(
    wasm: &[u8],
    memory_max_pages: u32,
    canon_nan: bool,
    f32_bits: bool,
) -> Result<Instrumented, String> {
    if wasm.len() < 8 || &wasm[0..4] != b"\0asm" || wasm[4..8] != [1, 0, 0, 0] {
        return Err("not a WebAssembly core module".into());
    }
    let sections = sections(wasm)?;
    let info = Info::read(wasm, &sections)?;
    let used = info.globals;
    let limit = info.globals + 1;
    let bits = if f32_bits {
        Bits::plan(&info)
    } else {
        Bits::default()
    };
    bits.unused_elsewhere(wasm, &sections)?;

    let mut out = wasm[0..8].to_vec();
    let mut stats = Instrumented {
        wasm: Vec::new(),
        charges: 0,
        checks: 0,
        nan_sites: 0,
    };
    let mut globals_done = false;
    let mut exports_done = false;
    for &(id, start, end) in &sections {
        let body = &wasm[start..end];
        if id != 0 && !globals_done && order(id) > order(6) {
            section(&mut out, 6, &globals(&[], 0));
            globals_done = true;
        }
        match id {
            1 if !bits.wrappers.is_empty() => section(&mut out, 1, &bits.types(body, &info)?),
            2 if !bits.wrappers.is_empty() => section(&mut out, 2, &bits.imports(&info)?),
            3 if !bits.wrappers.is_empty() => section(&mut out, 3, &bits.functions(body)?),
            5 => section(&mut out, 5, &memory(body, start, memory_max_pages)?),
            6 => {
                let (count, rest) = count(body)?;
                section(&mut out, 6, &globals(rest, count));
                globals_done = true;
            }
            7 => {
                let (count, rest) = count(body)?;
                let mut s = Vec::new();
                uleb(&mut s, count + 2);
                s.extend_from_slice(rest);
                for (name, index) in [(FUEL_EXPORT, used), (LIMIT_EXPORT, limit)] {
                    uleb(&mut s, name.len() as u32);
                    s.extend_from_slice(name.as_bytes());
                    s.push(0x03);
                    uleb(&mut s, index);
                }
                section(&mut out, 7, &s);
                exports_done = true;
            }
            10 => {
                let code = Code {
                    wasm,
                    info: &info,
                    used,
                    limit,
                    canon_nan,
                    bits: &bits,
                };
                section(&mut out, 10, &code.rewrite(start, end, &mut stats)?);
            }
            _ => section(&mut out, id, body),
        }
    }
    if !exports_done {
        return Err("module has no export section".into());
    }
    stats.wasm = out;
    Ok(stats)
}

/// The order a non-custom section has in a module (the tag section, 13,
/// stands between memory and global, the data count, 12, before code).
fn order(id: u8) -> u8 {
    match id {
        1..=5 => id,
        13 => 6,
        6 => 7,
        7 => 8,
        8 => 9,
        9 => 10,
        12 => 11,
        10 => 12,
        11 => 13,
        _ => 0,
    }
}

/// Every section: id and the range of its contents.
fn sections(wasm: &[u8]) -> Result<Vec<(u8, usize, usize)>, String> {
    let mut pos = 8;
    let mut out = Vec::new();
    while pos < wasm.len() {
        let id = wasm[pos];
        let (size, next) = read_uleb(wasm, pos + 1)?;
        let end = next
            .checked_add(size as usize)
            .filter(|&e| e <= wasm.len())
            .ok_or("section runs past the end")?;
        out.push((id, next, end));
        pos = end;
    }
    Ok(out)
}

/// What the rewrite needs to know about the module.
struct Info {
    /// Parameter count of each type (0 for a type that is not a function).
    type_params: Vec<u32>,
    /// Parameters and results of each type (empty for one that is not a
    /// function).
    types: Vec<(Vec<ValType>, Vec<ValType>)>,
    /// Each imported function: its module, name and type.
    func_imports: Vec<(String, String, u32)>,
    /// Type of each defined function.
    func_types: Vec<u32>,
    /// Globals imported and defined: the first new global's index.
    globals: u32,
}

impl Info {
    fn read(wasm: &[u8], sections: &[(u8, usize, usize)]) -> Result<Self, String> {
        let e = |e: wasmparser::BinaryReaderError| e.to_string();
        let mut info = Info {
            type_params: Vec::new(),
            types: Vec::new(),
            func_imports: Vec::new(),
            func_types: Vec::new(),
            globals: 0,
        };
        for &(id, start, end) in sections {
            let reader = BinaryReader::new(&wasm[start..end], start);
            match id {
                1 => {
                    let types = wasmparser::TypeSectionReader::new(reader).map_err(e)?;
                    for group in types {
                        for sub in group.map_err(e)?.into_types() {
                            let (params, results) = match &sub.composite_type.inner {
                                wasmparser::CompositeInnerType::Func(f) => {
                                    (f.params().to_vec(), f.results().to_vec())
                                }
                                _ => (Vec::new(), Vec::new()),
                            };
                            info.type_params.push(params.len() as u32);
                            info.types.push((params, results));
                        }
                    }
                }
                2 => {
                    let imports = wasmparser::ImportSectionReader::new(reader).map_err(e)?;
                    for import in imports {
                        let import = import.map_err(e)?;
                        match import.ty {
                            wasmparser::TypeRef::Global(_) => info.globals += 1,
                            wasmparser::TypeRef::Func(t) => info.func_imports.push((
                                import.module.to_string(),
                                import.name.to_string(),
                                t,
                            )),
                            _ => {}
                        }
                    }
                }
                3 => {
                    let funcs = wasmparser::FunctionSectionReader::new(reader).map_err(e)?;
                    for t in funcs {
                        info.func_types.push(t.map_err(e)?);
                    }
                }
                6 => {
                    let globals = wasmparser::GlobalSectionReader::new(reader).map_err(e)?;
                    info.globals += globals.count();
                }
                _ => {}
            }
        }
        Ok(info)
    }
}

/// The memory section with `max` at most `memory_max_pages`.
fn memory(body: &[u8], start: usize, memory_max_pages: u32) -> Result<Vec<u8>, String> {
    let e = |e: wasmparser::BinaryReaderError| e.to_string();
    let reader = MemorySectionReader::new(BinaryReader::new(body, start)).map_err(e)?;
    if reader.count() != 1 {
        return Err("a page has exactly one memory".into());
    }
    let mut s = Vec::new();
    uleb(&mut s, 1);
    for m in reader {
        let m = m.map_err(e)?;
        if m.memory64 || m.shared || m.page_size_log2.is_some() {
            return Err("memory64, shared memory and custom pages are not in W0".into());
        }
        let cap = u64::from(memory_max_pages);
        if m.initial + 1 > cap {
            return Err(format!(
                "memory_max {memory_max_pages} pages is below initial memory {} + 1 (SPEC-8.1.3)",
                m.initial
            ));
        }
        let max = m.maximum.map_or(cap, |max| max.min(cap));
        s.push(0x01);
        uleb(&mut s, m.initial as u32);
        uleb(&mut s, max as u32);
    }
    Ok(s)
}

/// The global section's entries `rest` (`count` of them) and the two
/// counters: `vy_fuel` from 0 and `vy_fuel_limit` from `i64::MAX`.
fn globals(rest: &[u8], count: u32) -> Vec<u8> {
    let mut s = Vec::new();
    uleb(&mut s, count + 2);
    s.extend_from_slice(rest);
    for init in [0, i64::MAX] {
        s.extend_from_slice(&[0x7E, 0x01, 0x42]);
        sleb(&mut s, init);
        s.push(0x0B);
    }
    s
}

/// The leading count of a vector section, and its entries.
fn count(body: &[u8]) -> Result<(u32, &[u8]), String> {
    let (n, next) = read_uleb(body, 0)?;
    Ok((n, &body[next..]))
}

struct Code<'a> {
    wasm: &'a [u8],
    info: &'a Info,
    used: u32,
    limit: u32,
    canon_nan: bool,
    bits: &'a Bits,
}

/// What an instruction does to the count.
enum Kind {
    /// Added to the count of straight-line code.
    Plain,
    /// Control may leave here: the count so far, this one's included, is
    /// added before it.
    Flush,
    /// `loop`: a flush before it, a check after it.
    Loop,
    /// A bulk instruction: a flush, and its units added after it.
    Bulk,
    /// `memory.grow`: a flush, and its pages added when it succeeds.
    Grow,
    /// The result is a float NaN cranelift makes canonical.
    Nan32,
    /// The same for `f64`.
    Nan64,
}

/// wasmtime-environ's `default_operator_cost`.
fn cost(op: &Operator) -> i64 {
    match op {
        Operator::Nop
        | Operator::Drop
        | Operator::Block { .. }
        | Operator::Loop { .. }
        | Operator::Unreachable
        | Operator::Return
        | Operator::Else
        | Operator::End => 0,
        _ => 1,
    }
}

/// The proposals whose instructions the rewrite has gone through one by one:
/// each of them that leaves straight-line code, costs other than 1 or makes
/// a float is listed in [`kind`] and in [`Flow::step`], and the rest of them
/// are straight-line code costing 1. An instruction of any other proposal
/// wasmparser knows (exceptions, GC, threads, stack switching ...) is
/// refused, whatever the ABI check lets through.
const PROPOSALS: [&str; 8] = [
    "mvp",
    "sign_extension",
    "saturating_float_to_int",
    "bulk_memory",
    "reference_types",
    "simd",
    "tail_call",
    "function_references",
];

/// What wasmparser says of an instruction: the proposal it came with
/// ([`proposal`]), and whether it is [`unknown`] to the rewrite, worked out
/// from the annotation after it in `wasmparser::for_each_operator!` when
/// the rewrite is compiled.
macro_rules! describe {
    ($( @$proposal:ident $op:ident $({ $($payload:tt)* })? => $visit:ident ($($ann:tt)*) )*) => {
        fn proposal(op: &Operator) -> &'static str {
            match op {
                $( Operator::$op { .. } => stringify!($proposal), )*
            }
        }

        /// The instruction can leave straight-line code, or comes from a
        /// proposal the rewrite has not gone through: it is not in
        /// [`PROPOSALS`], or wasmparser's annotation names a branch, a
        /// block, a call, a return or an exception tag in it.
        fn unknown(op: &Operator) -> bool {
            match op {
                $( Operator::$op { .. } => {
                    const UNKNOWN: bool =
                        !counted(stringify!($proposal)) || leaves(stringify!($($ann)*));
                    UNKNOWN
                } )*
            }
        }

        /// Every instruction wasmparser knows, by name, for the tests.
        #[cfg(test)]
        const OPERATORS: &[(&str, &str, &str)] = &[
            $( (stringify!($op), stringify!($proposal), stringify!($($ann)*)), )*
        ];
    };
}
wasmparser::for_each_operator!(describe);

/// `a` and `b` are the same text (a `const fn`, for [`unknown`]).
const fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The proposal is one of [`PROPOSALS`].
const fn counted(proposal: &str) -> bool {
    let mut i = 0;
    while i < PROPOSALS.len() {
        if same(PROPOSALS[i].as_bytes(), proposal.as_bytes()) {
            return true;
        }
        i += 1;
    }
    false
}

/// The words of wasmparser's annotations that name a way out of
/// straight-line code, `~` left off.
const WAYS_OUT: [&str; 12] = [
    "br",
    "br_table",
    "block",
    "end",
    "implicit_else",
    "ret",
    "func",
    "type",
    "type_diff",
    "tag",
    "try_table",
    "switch",
];

/// wasmparser's annotation of an instruction names a way out of
/// straight-line code.
const fn leaves(arity: &str) -> bool {
    let b = arity.as_bytes();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && (b[i] == b' ' || b[i] == b'~') {
            i += 1;
        }
        let start = i;
        while i < b.len() && b[i] != b' ' {
            i += 1;
        }
        let (_, word) = b.split_at(start);
        let (word, _) = word.split_at(i - start);
        let mut k = 0;
        while k < WAYS_OUT.len() {
            if same(WAYS_OUT[k].as_bytes(), word) {
                return true;
            }
            k += 1;
        }
    }
    false
}

/// How the rewrite counts `op`, or why it refuses it. Every instruction
/// that leaves straight-line code is listed here; any other one wasmparser
/// marks as such, and every one of a proposal outside [`PROPOSALS`], is
/// refused, so an instruction the rewrite does not know is never counted
/// as straight-line code.
fn kind(op: &Operator) -> Result<Kind, String> {
    use Operator as O;
    let proposal = proposal(op);
    if !counted(proposal) {
        return Err(format!(
            "{op:?} ({proposal}) is not in W0 (its fuel is not counted)"
        ));
    }
    Ok(match op {
        O::Loop { .. } => Kind::Loop,
        O::Unreachable
        | O::Return
        | O::Call { .. }
        | O::CallIndirect { .. }
        | O::CallRef { .. }
        | O::ReturnCall { .. }
        | O::ReturnCallRef { .. }
        | O::ReturnCallIndirect { .. }
        | O::If { .. }
        | O::Else
        | O::End
        | O::Br { .. }
        | O::BrIf { .. }
        | O::BrTable { .. }
        | O::BrOnNull { .. }
        | O::BrOnNonNull { .. } => Kind::Flush,
        O::Block { .. } => Kind::Plain,
        O::MemoryCopy { .. } | O::MemoryFill { .. } | O::MemoryInit { .. } => Kind::Bulk,
        O::MemoryGrow { .. } => Kind::Grow,
        O::F32Add
        | O::F32Sub
        | O::F32Mul
        | O::F32Div
        | O::F32Min
        | O::F32Max
        | O::F32Sqrt
        | O::F32Ceil
        | O::F32Floor
        | O::F32Trunc
        | O::F32Nearest
        | O::F32DemoteF64 => Kind::Nan32,
        O::F64Add
        | O::F64Sub
        | O::F64Mul
        | O::F64Div
        | O::F64Min
        | O::F64Max
        | O::F64Sqrt
        | O::F64Ceil
        | O::F64Floor
        | O::F64Trunc
        | O::F64Nearest
        | O::F64PromoteF32 => Kind::Nan64,
        O::TableGrow { .. } | O::TableFill { .. } | O::TableCopy { .. } | O::TableInit { .. } => {
            return Err(format!("{op:?} is not in W0 (its fuel is not counted)"))
        }
        O::F32x4Add
        | O::F32x4Sub
        | O::F32x4Mul
        | O::F32x4Div
        | O::F32x4Min
        | O::F32x4Max
        | O::F32x4Sqrt
        | O::F32x4Ceil
        | O::F32x4Floor
        | O::F32x4Trunc
        | O::F32x4Nearest
        | O::F32x4DemoteF64x2Zero
        | O::F64x2Add
        | O::F64x2Sub
        | O::F64x2Mul
        | O::F64x2Div
        | O::F64x2Min
        | O::F64x2Max
        | O::F64x2Sqrt
        | O::F64x2Ceil
        | O::F64x2Floor
        | O::F64x2Trunc
        | O::F64x2Nearest
        | O::F64x2PromoteLowF32x4 => {
            return Err(format!("{op:?}: SIMD floats are not rewritten in W0"))
        }
        _ if unknown(op) => {
            return Err(format!(
                "{op:?} leaves straight-line code in a way the rewrite does not count"
            ))
        }
        _ => Kind::Plain,
    })
}

impl Code<'_> {
    fn rewrite(
        &self,
        start: usize,
        end: usize,
        stats: &mut Instrumented,
    ) -> Result<Vec<u8>, String> {
        let e = |e: wasmparser::BinaryReaderError| e.to_string();
        let reader =
            CodeSectionReader::new(BinaryReader::new(&self.wasm[start..end], start)).map_err(e)?;
        let mut s = Vec::new();
        uleb(&mut s, reader.count() + self.bits.wrappers.len() as u32);
        for (i, body) in reader.into_iter().enumerate() {
            let body = body.map_err(e)?;
            let ty = *self
                .info
                .func_types
                .get(i)
                .ok_or("more bodies than functions")?;
            let params = *self
                .info
                .type_params
                .get(ty as usize)
                .ok_or("function type out of range")?;
            let new = self.body(&body, params, stats)?;
            uleb(&mut s, new.len() as u32);
            s.extend_from_slice(&new);
        }
        for w in &self.bits.wrappers {
            let new = w.body(self.info);
            uleb(&mut s, new.len() as u32);
            s.extend_from_slice(&new);
        }
        Ok(s)
    }

    fn body(
        &self,
        body: &wasmparser::FunctionBody,
        params: u32,
        stats: &mut Instrumented,
    ) -> Result<Vec<u8>, String> {
        let e = |e: wasmparser::BinaryReaderError| e.to_string();
        // Locals: copied, then two i32, an f32 and an f64 of the rewrite's own.
        let mut locals = body.get_binary_reader();
        let groups = locals.read_var_u32().map_err(e)?;
        let groups_start = locals.original_position();
        let mut declared: u64 = 0;
        // Each declared local starts as the zero of its declaration
        // (cranelift's `declare_locals`): one constant per group.
        let mut zeros = Vec::new();
        for group in 0..groups {
            let n = locals.read_var_u32().map_err(e)?;
            declared += u64::from(n);
            locals.read::<ValType>().map_err(e)?;
            zeros.extend((0..n).map(|_| {
                Val::Const(Const {
                    def: group,
                    value: 0,
                })
            }));
        }
        let groups_end = locals.original_position();
        let base = u32::try_from(u64::from(params) + declared).map_err(|_| "too many locals")?;
        let (tmp, res, f, d) = (base, base + 1, base + 2, base + 3);

        let mut out = Vec::new();
        uleb(&mut out, groups + 3);
        out.extend_from_slice(&self.wasm[groups_start..groups_end]);
        out.extend_from_slice(&[0x02, 0x7F, 0x01, 0x7D, 0x01, 0x7C]);

        // Entering the function costs 1 and is checked (`fuel_function_entry`).
        self.charge(&mut out, 1, stats);
        self.check(&mut out, stats);
        let mut pending: i64 = 0;
        let mut reader = body.get_operators_reader().map_err(e)?;
        let mut ops = Vec::new();
        while !reader.eof() {
            let (op, at) = reader.read_with_offset().map_err(e)?;
            ops.push((op, at, reader.original_position()));
        }
        let mut flow = Flow::new(params, zeros);
        for (n, (op, at, to)) in ops.iter().enumerate() {
            let op = op.clone();
            let raw = &self.wasm[*at..*to];
            // The size a bulk instruction or `memory.grow` is given, when
            // cranelift sees it as a constant (`value_as_const_int`).
            let units = flow.constant();
            flow.step(&op, n)?;
            pending += cost(&op);
            if let Operator::RefFunc { function_index } = op {
                if self.bits.wrapper(function_index).is_some() {
                    return Err("an import with f32 parameters is referenced, not called".into());
                }
            }
            match kind(&op)? {
                Kind::Plain => out.extend_from_slice(raw),
                Kind::Flush => {
                    self.charge(&mut out, std::mem::take(&mut pending), stats);
                    // A call of an import with `f32` parameters goes to the
                    // function that passes their bits ([`for_web`]).
                    match op {
                        Operator::Call { function_index }
                        | Operator::ReturnCall { function_index }
                            if self.bits.wrapper(function_index).is_some() =>
                        {
                            out.push(raw[0]);
                            uleb(&mut out, self.bits.wrapper(function_index).unwrap());
                        }
                        _ => out.extend_from_slice(raw),
                    }
                }
                Kind::Loop => {
                    self.charge(&mut out, std::mem::take(&mut pending), stats);
                    out.extend_from_slice(raw);
                    self.check(&mut out, stats);
                }
                // A size known when compiled and at most 128 units is
                // charged with the instructions and not checked; any other
                // is charged after the instruction and checked there
                // (`pre_translate_bulk_op`, `post_translate_bulk_op`).
                Kind::Bulk | Kind::Grow if units.is_some_and(|u| u <= SMALL_BULK_OP_COST) => {
                    pending += units.unwrap_or(0) as i64;
                    out.extend_from_slice(raw);
                }
                Kind::Bulk => {
                    // The length is on top of the stack: kept, the
                    // instruction run, then the length added and checked.
                    self.charge(&mut out, std::mem::take(&mut pending), stats);
                    out.push(0x22);
                    uleb(&mut out, tmp);
                    out.extend_from_slice(raw);
                    self.add_local(&mut out, tmp);
                    self.check(&mut out, stats);
                }
                Kind::Grow => {
                    // The pages are added, and checked, only when the grow
                    // did not return -1 (`translate_memory_grow`).
                    self.charge(&mut out, std::mem::take(&mut pending), stats);
                    out.push(0x22);
                    uleb(&mut out, tmp);
                    out.extend_from_slice(raw);
                    out.push(0x21);
                    uleb(&mut out, res);
                    out.push(0x20);
                    uleb(&mut out, res);
                    out.extend_from_slice(&[0x41, 0x7F, 0x47, 0x04, 0x40]);
                    self.add_local(&mut out, tmp);
                    self.check(&mut out, stats);
                    out.push(0x0B);
                    out.push(0x20);
                    uleb(&mut out, res);
                }
                Kind::Nan32 => {
                    out.extend_from_slice(raw);
                    if self.canon_nan {
                        stats.nan_sites += 1;
                        out.push(0x21);
                        uleb(&mut out, f);
                        out.extend_from_slice(&[0x43, 0x00, 0x00, 0xC0, 0x7F]);
                        for _ in 0..3 {
                            out.push(0x20);
                            uleb(&mut out, f);
                        }
                        out.extend_from_slice(&[0x5C, 0x1B]);
                    }
                }
                Kind::Nan64 => {
                    out.extend_from_slice(raw);
                    if self.canon_nan {
                        stats.nan_sites += 1;
                        out.push(0x21);
                        uleb(&mut out, d);
                        out.extend_from_slice(&[0x44, 0, 0, 0, 0, 0, 0, 0xF8, 0x7F]);
                        for _ in 0..3 {
                            out.push(0x20);
                            uleb(&mut out, d);
                        }
                        out.extend_from_slice(&[0x62, 0x1B]);
                    }
                }
            }
        }
        Ok(out)
    }

    /// `vy_fuel += n`.
    fn charge(&self, out: &mut Vec<u8>, n: i64, stats: &mut Instrumented) {
        if n == 0 {
            return;
        }
        stats.charges += 1;
        out.push(0x23);
        uleb(out, self.used);
        out.push(0x42);
        sleb(out, n);
        out.extend_from_slice(&[0x7C, 0x24]);
        uleb(out, self.used);
    }

    /// `vy_fuel += local` for an `i32` local, unsigned.
    fn add_local(&self, out: &mut Vec<u8>, local: u32) {
        out.push(0x23);
        uleb(out, self.used);
        out.push(0x20);
        uleb(out, local);
        out.extend_from_slice(&[0xAD, 0x7C, 0x24]);
        uleb(out, self.used);
    }

    /// `if vy_fuel >= vy_fuel_limit { unreachable }`.
    fn check(&self, out: &mut Vec<u8>, stats: &mut Instrumented) {
        stats.checks += 1;
        out.push(0x23);
        uleb(out, self.used);
        out.push(0x23);
        uleb(out, self.limit);
        out.extend_from_slice(&[0x59, 0x04, 0x40, 0x00, 0x0B]);
    }
}

fn section(out: &mut Vec<u8>, id: u8, body: &[u8]) {
    out.push(id);
    uleb(out, body.len() as u32);
    out.extend_from_slice(body);
}

fn uleb(out: &mut Vec<u8>, mut v: u32) {
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn sleb(out: &mut Vec<u8>, mut v: i64) {
    loop {
        let byte = (v & 0x7F) as u8;
        v >>= 7;
        let done = (v == 0 && byte & 0x40 == 0) || (v == -1 && byte & 0x40 != 0);
        if done {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn read_uleb(bytes: &[u8], mut pos: usize) -> Result<(u32, usize), String> {
    let mut v: u64 = 0;
    for shift in (0..35).step_by(7) {
        let b = *bytes.get(pos).ok_or("LEB128 runs past the end")?;
        pos += 1;
        v |= u64::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            return u32::try_from(v)
                .map(|v| (v, pos))
                .map_err(|_| "LEB128 too large".into());
        }
    }
    Err("LEB128 too long".into())
}

/// The imports a web page gets `f32` parameters of as bits ([`for_web`]).
#[derive(Default)]
struct Bits {
    wrappers: Vec<Wrapper>,
    /// The first new type's index.
    first_type: u32,
    /// The first wrapper's function index.
    first_function: u32,
}

/// An import with `f32` parameters: its function index and type, and its
/// type with `i32` in their place.
struct Wrapper {
    import: u32,
    ty: u32,
}

impl Bits {
    fn plan(info: &Info) -> Self {
        let wrappers: Vec<Wrapper> = info
            .func_imports
            .iter()
            .enumerate()
            .filter(|(_, (_, _, ty))| {
                info.types
                    .get(*ty as usize)
                    .is_some_and(|(params, _)| params.contains(&ValType::F32))
            })
            .map(|(i, (_, _, ty))| Wrapper {
                import: i as u32,
                ty: *ty,
            })
            .collect();
        Bits {
            wrappers,
            first_type: info.types.len() as u32,
            first_function: (info.func_imports.len() + info.func_types.len()) as u32,
        }
    }

    /// The function a call of `function` goes to instead, if any.
    fn wrapper(&self, function: u32) -> Option<u32> {
        let k = self.wrappers.iter().position(|w| w.import == function)?;
        Some(self.first_function + k as u32)
    }

    /// An import with `f32` parameters may only be called: not exported,
    /// started, put in a table or named in a global's or a table's
    /// initializer. The page is refused when it is loaded, and not stopped
    /// later by a call with the other signature.
    fn unused_elsewhere(&self, wasm: &[u8], sections: &[(u8, usize, usize)]) -> Result<(), String> {
        if self.wrappers.is_empty() {
            return Ok(());
        }
        let e = |e: wasmparser::BinaryReaderError| e.to_string();
        let taken = |f: u32, place: &str| -> Result<(), String> {
            if self.wrapper(f).is_some() {
                Err(format!(
                    "an import with f32 parameters is used other than by a call (in {place})"
                ))
            } else {
                Ok(())
            }
        };
        // `ref.func` in a constant expression: a global's or a table's
        // initializer (granskning 0125, fynd 3).
        let named = |expr: wasmparser::ConstExpr, place: &str| -> Result<(), String> {
            for op in expr.get_operators_reader() {
                if let Operator::RefFunc { function_index } = op.map_err(e)? {
                    taken(function_index, place)?;
                }
            }
            Ok(())
        };
        for &(id, start, end) in sections {
            let reader = BinaryReader::new(&wasm[start..end], start);
            match id {
                4 => {
                    for table in wasmparser::TableSectionReader::new(reader).map_err(e)? {
                        if let wasmparser::TableInit::Expr(expr) = table.map_err(e)?.init {
                            named(expr, "a table's initializer")?;
                        }
                    }
                }
                6 => {
                    for global in wasmparser::GlobalSectionReader::new(reader).map_err(e)? {
                        named(global.map_err(e)?.init_expr, "a global's initializer")?;
                    }
                }
                7 => {
                    for export in wasmparser::ExportSectionReader::new(reader).map_err(e)? {
                        let export = export.map_err(e)?;
                        if export.kind == wasmparser::ExternalKind::Func {
                            taken(export.index, "an export")?;
                        }
                    }
                }
                8 => taken(
                    BinaryReader::new(&wasm[start..end], start)
                        .read_var_u32()
                        .map_err(e)?,
                    "the start section",
                )?,
                9 => {
                    for element in wasmparser::ElementSectionReader::new(reader).map_err(e)? {
                        match element.map_err(e)?.items {
                            wasmparser::ElementItems::Functions(functions) => {
                                for f in functions {
                                    taken(f.map_err(e)?, "an element segment")?;
                                }
                            }
                            wasmparser::ElementItems::Expressions(_, exprs) => {
                                for expr in exprs {
                                    named(expr.map_err(e)?, "an element segment")?;
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The type section with a type for each wrapped import: its own with
    /// `i32` for every `f32` parameter.
    fn types(&self, body: &[u8], info: &Info) -> Result<Vec<u8>, String> {
        let (count, rest) = count(body)?;
        let mut s = Vec::new();
        uleb(&mut s, count + self.wrappers.len() as u32);
        s.extend_from_slice(rest);
        let code = |t: &ValType| match t {
            ValType::I32 | ValType::F32 => Ok(0x7F),
            ValType::I64 => Ok(0x7E),
            _ => Err(format!("{t:?} in an import is not in vy")),
        };
        for w in &self.wrappers {
            let (params, results) = &info.types[w.ty as usize];
            s.push(0x60);
            uleb(&mut s, params.len() as u32);
            for p in params {
                s.push(code(p)?);
            }
            uleb(&mut s, results.len() as u32);
            for r in results {
                s.push(code(r)?);
            }
        }
        Ok(s)
    }

    /// The import section with each wrapped import given its new type.
    fn imports(&self, info: &Info) -> Result<Vec<u8>, String> {
        let mut s = Vec::new();
        uleb(&mut s, info.func_imports.len() as u32);
        for (i, (module, name, ty)) in info.func_imports.iter().enumerate() {
            for text in [module, name] {
                uleb(&mut s, text.len() as u32);
                s.extend_from_slice(text.as_bytes());
            }
            s.push(0x00);
            let ty = match self.wrappers.iter().position(|w| w.import == i as u32) {
                Some(k) => self.first_type + k as u32,
                None => *ty,
            };
            uleb(&mut s, ty);
        }
        Ok(s)
    }

    /// The function section with a wrapper of each wrapped import's own type.
    fn functions(&self, body: &[u8]) -> Result<Vec<u8>, String> {
        let (count, rest) = count(body)?;
        let mut s = Vec::new();
        uleb(&mut s, count + self.wrappers.len() as u32);
        s.extend_from_slice(rest);
        for w in &self.wrappers {
            uleb(&mut s, w.ty);
        }
        Ok(s)
    }
}

impl Wrapper {
    /// `local.get` each parameter, `i32.reinterpret_f32` each `f32`, and
    /// call the import.
    fn body(&self, info: &Info) -> Vec<u8> {
        let (params, _) = &info.types[self.ty as usize];
        let mut b = vec![0x00];
        for (i, p) in params.iter().enumerate() {
            b.push(0x20);
            uleb(&mut b, i as u32);
            if *p == ValType::F32 {
                b.push(0xBC);
            }
        }
        b.push(0x10);
        uleb(&mut b, self.import);
        b.push(0x0B);
        b
    }
}

/// wasmtime-cranelift's `SMALL_BULK_OP_COST`: a bulk instruction or a
/// `memory.grow` whose size is a constant costing at most this much is
/// charged before it runs and not checked after.
const SMALL_BULK_OP_COST: u64 = 128;

/// A value cranelift sees as a constant: which `iconst` made it (values
/// from different instructions are different, even when equal) and what
/// it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Const {
    def: u32,
    value: u64,
}

/// What a local or the top of the stack holds, as cranelift sees it while
/// it compiles the instruction (`value_as_const_int`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Val {
    /// A constant.
    Const(Const),
    /// What a loop's head gives `local` while the loop is compiled: the
    /// head is not sealed until the loop's `end`, so cranelift's SSA
    /// builder gives a block parameter there, never a constant, whatever
    /// the local held before the loop. At the `end` the parameter becomes
    /// what came in, if no way back brought anything else.
    Head { at: u32, local: u32 },
    /// Anything else.
    Other,
}

/// What a body's locals hold as cranelift sees them, instruction by
/// instruction: a local holds a constant where every way to the
/// instruction brings the same one (cranelift's SSA builder, which drops a
/// block parameter that only ever gets one value), and not in a loop
/// before it is set there. And what the last instruction left on top of
/// the stack.
///
/// A way to an instruction that is not seen would make a local look
/// constant where it is not, and a bulk instruction cheap where it is not
/// (granskning 0125, fynd 1). So [`Flow::step`] lists every instruction
/// that branches or writes a local, and from an instruction it does not
/// know on, nothing in the body is taken as a constant: every bulk
/// instruction after it is charged its real size, after it has run.
struct Flow {
    /// The locals; `None` for all of them in code that cannot be reached.
    locals: Option<Vec<Val>>,
    /// The value on top of the stack, when the last instruction made it.
    top: Val,
    frames: Vec<Frame>,
    /// An instruction [`Flow::step`] does not know has been passed.
    lost: bool,
}

enum FrameKind {
    Block,
    Loop { at: u32 },
    If,
}

struct Frame {
    kind: FrameKind,
    /// The locals where the `if` began, for its `else`; where the loop
    /// began, for its end.
    entry: Option<Vec<Val>>,
    /// The locals of every way out to the block's or the `if`'s end met so
    /// far.
    out: Option<Vec<Val>>,
    /// The locals of every way back to the loop's head.
    back: Vec<Vec<Val>>,
    /// An `if`'s `else` has been seen.
    has_else: bool,
}

impl Frame {
    fn new(kind: FrameKind, entry: Option<Vec<Val>>) -> Self {
        Frame {
            kind,
            entry,
            out: None,
            back: Vec::new(),
            has_else: false,
        }
    }
}

/// The locals of two ways that meet: what both agree on.
fn meet(a: Option<Vec<Val>>, b: &Option<Vec<Val>>) -> Option<Vec<Val>> {
    match (a, b) {
        (None, b) => b.clone(),
        (a, None) => a,
        (Some(a), Some(b)) => Some(
            a.iter()
                .zip(b)
                .map(|(x, y)| if x == y { *x } else { Val::Other })
                .collect(),
        ),
    }
}

impl Flow {
    fn new(params: u32, zeros: Vec<Val>) -> Self {
        let mut locals = vec![Val::Other; params as usize];
        locals.extend(zeros);
        Flow {
            locals: Some(locals),
            top: Val::Other,
            frames: Vec::new(),
            lost: false,
        }
    }

    /// The size on top of the stack, if cranelift sees it as a constant.
    fn constant(&self) -> Option<u64> {
        match self.top {
            Val::Const(c) => Some(c.value),
            _ => None,
        }
    }

    /// Record a way out to the frame `depth` labels from the top.
    fn branch(&mut self, depth: u32) {
        let Some(i) = self.frames.len().checked_sub(depth as usize + 1) else {
            return; // the function's own label: a return
        };
        let here = self.locals.clone();
        let frame = &mut self.frames[i];
        match frame.kind {
            FrameKind::Loop { .. } => frame.back.extend(here),
            _ => frame.out = meet(frame.out.take(), &here),
        }
    }

    /// A loop's end: what its head gave each local becomes what came in,
    /// where every way back brought that or the head's own value again,
    /// and something else where one did not. Everywhere it is held.
    fn seal(&mut self, at: u32, entry: Option<Vec<Val>>, back: Vec<Vec<Val>>) {
        let Some(entry) = entry else {
            return; // the loop cannot be reached
        };
        let became: Vec<Val> = entry
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let head = Val::Head {
                    at,
                    local: i as u32,
                };
                if back.iter().all(|b| b[i] == head || b[i] == *e) {
                    *e
                } else {
                    Val::Other
                }
            })
            .collect();
        let substitute = |v: &mut Val| {
            if let Val::Head { at: a, local } = *v {
                if a == at {
                    *v = became[local as usize];
                }
            }
        };
        let mut all: Vec<&mut Vec<Val>> = self.locals.iter_mut().collect();
        for frame in &mut self.frames {
            all.extend(frame.entry.iter_mut());
            all.extend(frame.out.iter_mut());
            all.extend(frame.back.iter_mut());
        }
        for locals in all {
            locals.iter_mut().for_each(substitute);
        }
    }

    /// The instruction `ops[n]`, `op`, run.
    fn step(&mut self, op: &Operator, n: usize) -> Result<(), String> {
        use Operator as O;
        let top = std::mem::replace(&mut self.top, Val::Other);
        match *op {
            O::I32Const { value } => {
                self.top = Val::Const(Const {
                    def: 1 << 31 | n as u32,
                    value: u64::from(value as u32),
                })
            }
            O::I64Const { value } => {
                self.top = Val::Const(Const {
                    def: 1 << 31 | n as u32,
                    value: value as u64,
                })
            }
            O::Nop => self.top = top,
            O::LocalGet { local_index } => {
                self.top = self
                    .locals
                    .as_ref()
                    .and_then(|l| l.get(local_index as usize).copied())
                    .unwrap_or(Val::Other);
            }
            O::LocalSet { local_index } | O::LocalTee { local_index } => {
                if let Some(locals) = self.locals.as_mut() {
                    if let Some(slot) = locals.get_mut(local_index as usize) {
                        *slot = top;
                    }
                }
                if matches!(op, O::LocalTee { .. }) {
                    self.top = top;
                }
            }
            O::Block { .. } => self.frames.push(Frame::new(FrameKind::Block, None)),
            // Blocks whose `catch` clauses branch from any call or throw
            // inside: known as blocks, and nothing after them is a constant.
            O::TryTable { .. } | O::Try { .. } => {
                self.lost = true;
                self.frames.push(Frame::new(FrameKind::Block, None));
            }
            O::If { .. } => self
                .frames
                .push(Frame::new(FrameKind::If, self.locals.clone())),
            O::Loop { .. } => {
                let at = n as u32;
                let entry = self.locals.clone();
                if let Some(locals) = self.locals.as_mut() {
                    for (i, v) in locals.iter_mut().enumerate() {
                        *v = Val::Head {
                            at,
                            local: i as u32,
                        };
                    }
                }
                self.frames.push(Frame::new(FrameKind::Loop { at }, entry));
            }
            O::Else => {
                let here = self.locals.take();
                if let Some(frame) = self.frames.last_mut() {
                    frame.out = meet(frame.out.take(), &here);
                    frame.has_else = true;
                    self.locals = frame.entry.clone();
                }
            }
            // A legacy `try`'s end, after which nothing is a constant.
            O::Delegate { .. } => {
                self.lost = true;
                self.frames.pop();
            }
            O::End => {
                if let Some(frame) = self.frames.pop() {
                    let here = self.locals.take();
                    match frame.kind {
                        FrameKind::Loop { at } => {
                            self.locals = here;
                            self.seal(at, frame.entry, frame.back);
                        }
                        FrameKind::Block => self.locals = meet(here, &frame.out),
                        FrameKind::If if frame.has_else => self.locals = meet(here, &frame.out),
                        FrameKind::If => self.locals = meet(meet(here, &frame.out), &frame.entry),
                    }
                }
            }
            O::Br { relative_depth } => {
                self.branch(relative_depth);
                self.locals = None;
            }
            // A branch taken or not: the way that goes on keeps the locals.
            O::BrIf { relative_depth }
            | O::BrOnNull { relative_depth }
            | O::BrOnNonNull { relative_depth }
            | O::BrOnCast { relative_depth, .. }
            | O::BrOnCastFail { relative_depth, .. } => self.branch(relative_depth),
            O::BrTable { ref targets } => {
                for t in targets.targets() {
                    self.branch(t.map_err(|e| e.to_string())?);
                }
                self.branch(targets.default());
                self.locals = None;
            }
            O::Return
            | O::Unreachable
            | O::ReturnCall { .. }
            | O::ReturnCallIndirect { .. }
            | O::ReturnCallRef { .. } => self.locals = None,
            // A call comes back to the next instruction, or not at all, and
            // writes no local of this body.
            O::Call { .. } | O::CallIndirect { .. } | O::CallRef { .. } => {}
            // Straight-line code of a proposal the rewrite knows.
            _ if !unknown(op) => {}
            // Anything else, an exception's `throw` among them: from here
            // on, nothing is taken as a constant.
            _ => self.lost = true,
        }
        if self.lost {
            self.top = Val::Other;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasmparser::{BlockType, RefType};

    /// The constant [`Flow`] sees on top of the stack after `ops`, in a
    /// body with one parameter and one declared `i32` (local 1).
    fn top_after(ops: Vec<Operator<'static>>) -> Option<u64> {
        let zero = Val::Const(Const { def: 0, value: 0 });
        let mut flow = Flow::new(1, vec![zero]);
        for (n, op) in ops.iter().enumerate() {
            flow.step(op, n).expect("step");
        }
        flow.constant()
    }

    /// Local 1 is the parameter on the way that branches at `branch`, and
    /// 5 on the way that goes on; after the block it is read.
    fn through(branch: Operator<'static>) -> Vec<Operator<'static>> {
        use Operator as O;
        vec![
            O::Block {
                blockty: BlockType::Empty,
            },
            O::LocalGet { local_index: 0 },
            O::LocalSet { local_index: 1 },
            O::LocalGet { local_index: 0 },
            branch,
            O::Drop,
            O::I32Const { value: 5 },
            O::LocalSet { local_index: 1 },
            O::End,
            O::LocalGet { local_index: 1 },
        ]
    }

    /// Granskning 0125, fynd 1: the local after the block is not a
    /// constant when a branch can bring the parameter there, whichever
    /// instruction branches.
    #[test]
    fn review_0125_flow_follows_every_branch_to_the_end_of_a_block() {
        use Operator as O;
        let cast = |relative_depth| O::BrOnCast {
            relative_depth,
            from_ref_type: RefType::FUNCREF,
            to_ref_type: RefType::FUNC,
        };
        let cast_fail = |relative_depth| O::BrOnCastFail {
            relative_depth,
            from_ref_type: RefType::FUNCREF,
            to_ref_type: RefType::FUNC,
        };
        for branch in [
            O::BrIf { relative_depth: 0 },
            O::BrOnNull { relative_depth: 0 },
            O::BrOnNonNull { relative_depth: 0 },
            cast(0),
            cast_fail(0),
        ] {
            let name = format!("{branch:?}");
            assert_eq!(top_after(through(branch)), None, "{name}");
        }
        // Without the branch the local is the constant.
        assert_eq!(top_after(through(O::Nop)), Some(5));
    }

    /// In a loop a local is not a constant until it is set there: the
    /// loop's head is not sealed while cranelift compiles the loop. After
    /// the loop it is what came in again, unless a way back brought
    /// something else. (`fuel_price_tests.rs` holds wasmtime to the same.)
    #[test]
    fn review_0125_flow_sees_a_loop_as_cranelift_does() {
        use Operator as O;
        let loop_ = || O::Loop {
            blockty: BlockType::Empty,
        };
        let block = || O::Block {
            blockty: BlockType::Empty,
        };
        let set5 = || vec![O::I32Const { value: 5 }, O::LocalSet { local_index: 1 }];
        let get = || O::LocalGet { local_index: 1 };
        let inside = [set5(), vec![loop_(), get()]].concat();
        assert_eq!(top_after(inside), None, "in the loop");
        let after = [set5(), vec![loop_(), get(), O::Drop, O::End, get()]].concat();
        assert_eq!(top_after(after), Some(5), "after it");
        let changed = [
            set5(),
            vec![
                loop_(),
                block(),
                O::LocalGet { local_index: 0 },
                O::BrIf { relative_depth: 0 },
                O::I32Const { value: 5 },
                O::LocalSet { local_index: 1 },
                O::LocalGet { local_index: 0 },
                O::BrIf { relative_depth: 1 },
                O::End,
                O::End,
                get(),
            ],
        ]
        .concat();
        assert_eq!(top_after(changed), None, "a way back brought another 5");
    }

    /// From an instruction [`Flow`] does not know on, nothing is a
    /// constant, so a bulk instruction is charged its real size.
    #[test]
    fn review_0125_flow_knows_no_constant_after_an_instruction_it_does_not_know() {
        use Operator as O;
        let set = || vec![O::I32Const { value: 5 }, O::LocalSet { local_index: 1 }];
        let known = [set(), vec![O::LocalGet { local_index: 1 }]].concat();
        assert_eq!(top_after(known), Some(5));
        for unknown in [O::AtomicFence, O::Throw { tag_index: 0 }, O::RefI31] {
            let name = format!("{unknown:?}");
            let read = [set(), vec![unknown.clone(), O::LocalGet { local_index: 1 }]].concat();
            assert_eq!(top_after(read), None, "{name}");
            let made = [set(), vec![unknown, O::I32Const { value: 5 }]].concat();
            assert_eq!(top_after(made), None, "{name}: a constant after it");
        }
    }

    /// `kind` counts what it lists and refuses what it does not know: an
    /// instruction of another proposal, branching or not.
    #[test]
    fn review_0125_kind_refuses_what_it_does_not_list() {
        use Operator as O;
        for op in [
            O::BrOnCast {
                relative_depth: 0,
                from_ref_type: RefType::FUNCREF,
                to_ref_type: RefType::FUNC,
            },
            O::Throw { tag_index: 0 },
            O::ThrowRef,
            O::AtomicFence,
            O::RefI31,
            O::TableGrow { table: 0 },
        ] {
            assert!(kind(&op).is_err(), "{op:?}");
        }
        for op in [
            O::BrOnNull { relative_depth: 0 },
            O::BrOnNonNull { relative_depth: 0 },
            O::CallRef { type_index: 0 },
            O::ReturnCallRef { type_index: 0 },
        ] {
            assert!(matches!(kind(&op), Ok(Kind::Flush)), "{op:?}");
        }
        assert!(matches!(kind(&O::RefAsNonNull), Ok(Kind::Plain)));
        assert!(matches!(kind(&O::I32Add), Ok(Kind::Plain)));
    }

    /// Every instruction wasmparser marks as leaving straight-line code,
    /// in a proposal the rewrite counts, is one [`kind`] and [`Flow::step`]
    /// list by name. And the branches wasmparser knows in any proposal are
    /// the ones [`Flow::step`] follows: a new one, at the next upgrade,
    /// fails here before it can be passed as straight-line code.
    #[test]
    fn review_0125_every_way_out_wasmparser_knows_is_listed() {
        let listed = [
            "Block",
            "Loop",
            "If",
            "Else",
            "End",
            "Br",
            "BrIf",
            "BrTable",
            "Return",
            "Call",
            "CallIndirect",
            "ReturnCall",
            "ReturnCallIndirect",
            "CallRef",
            "ReturnCallRef",
            "BrOnNull",
            "BrOnNonNull",
        ];
        let mut counted: Vec<&str> = OPERATORS
            .iter()
            .filter(|(_, proposal, arity)| PROPOSALS.contains(proposal) && leaves(arity))
            .map(|(name, _, _)| *name)
            .collect();
        counted.sort_unstable();
        let mut want = listed.to_vec();
        want.sort_unstable();
        assert_eq!(counted, want);

        let branches: Vec<&str> = OPERATORS
            .iter()
            .filter(|(_, _, arity)| {
                arity
                    .split_whitespace()
                    .any(|t| matches!(t, "br" | "br_table" | "try_table" | "~try_table"))
            })
            .map(|(name, _, _)| *name)
            .collect();
        assert_eq!(
            branches,
            [
                "TryTable",
                "Br",
                "BrIf",
                "BrTable",
                "BrOnCast",
                "BrOnCastFail",
                "BrOnNull",
                "BrOnNonNull"
            ]
        );
        assert_eq!(OPERATORS.len(), 618, "wasmparser's list has changed");
    }
}
