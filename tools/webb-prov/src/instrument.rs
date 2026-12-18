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

fn kind(op: &Operator) -> Result<Kind, String> {
    use Operator as O;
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
        O::TableGrow { .. }
        | O::TableFill { .. }
        | O::TableCopy { .. }
        | O::TableInit { .. }
        | O::Throw { .. }
        | O::ThrowRef
        | O::TryTable { .. }
        | O::Try { .. }
        | O::Rethrow { .. }
        | O::Delegate { .. }
        | O::BrOnCast { .. }
        | O::BrOnCastFail { .. } => {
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
                Some(Const {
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
            let units = flow.top.map(|c| c.value);
            flow.step(&op, n, &ops)?;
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
    /// started or put in a table.
    fn unused_elsewhere(&self, wasm: &[u8], sections: &[(u8, usize, usize)]) -> Result<(), String> {
        if self.wrappers.is_empty() {
            return Ok(());
        }
        let e = |e: wasmparser::BinaryReaderError| e.to_string();
        let taken = |f: u32| -> Result<(), String> {
            if self.wrapper(f).is_some() {
                Err("an import with f32 parameters is used other than by a call".into())
            } else {
                Ok(())
            }
        };
        for &(id, start, end) in sections {
            let reader = BinaryReader::new(&wasm[start..end], start);
            match id {
                7 => {
                    for export in wasmparser::ExportSectionReader::new(reader).map_err(e)? {
                        let export = export.map_err(e)?;
                        if export.kind == wasmparser::ExternalKind::Func {
                            taken(export.index)?;
                        }
                    }
                }
                8 => taken(
                    BinaryReader::new(&wasm[start..end], start)
                        .read_var_u32()
                        .map_err(e)?,
                )?,
                9 => {
                    for element in wasmparser::ElementSectionReader::new(reader).map_err(e)? {
                        match element.map_err(e)?.items {
                            wasmparser::ElementItems::Functions(functions) => {
                                for f in functions {
                                    taken(f.map_err(e)?)?;
                                }
                            }
                            wasmparser::ElementItems::Expressions(_, exprs) => {
                                for expr in exprs {
                                    for op in expr.map_err(e)?.get_operators_reader() {
                                        if let Operator::RefFunc { function_index } =
                                            op.map_err(e)?
                                        {
                                            taken(function_index)?;
                                        }
                                    }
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

/// What a body's locals hold as cranelift sees them, instruction by
/// instruction: a local holds a constant where every way to the
/// instruction brings the same one (cranelift's SSA builder, which drops a
/// block parameter that only ever gets one value). And whether the value
/// the last instruction left on the stack is such a constant.
struct Flow {
    /// The locals, `None` for a value that is not a constant; `None` for
    /// all of them in code that cannot be reached.
    locals: Option<Vec<Option<Const>>>,
    /// The value on top of the stack, when the last instruction made it.
    top: Option<Const>,
    frames: Vec<Frame>,
}

enum FrameKind {
    Block,
    Loop,
    If,
}

struct Frame {
    kind: FrameKind,
    /// The locals where the `if` began, for its `else`.
    entry: Option<Vec<Option<Const>>>,
    /// The locals of every way out to the frame's end met so far.
    out: Option<Vec<Option<Const>>>,
    /// An `if`'s `else` has been seen.
    has_else: bool,
}

/// The locals of two ways that meet: what both agree on.
fn meet(
    a: Option<Vec<Option<Const>>>,
    b: &Option<Vec<Option<Const>>>,
) -> Option<Vec<Option<Const>>> {
    match (a, b) {
        (None, b) => b.clone(),
        (a, None) => a,
        (Some(a), Some(b)) => Some(
            a.iter()
                .zip(b)
                .map(|(x, y)| if x == y { *x } else { None })
                .collect(),
        ),
    }
}

impl Flow {
    fn new(params: u32, zeros: Vec<Option<Const>>) -> Self {
        let mut locals = vec![None; params as usize];
        locals.extend(zeros);
        Flow {
            locals: Some(locals),
            top: None,
            frames: Vec::new(),
        }
    }

    /// Record a way out to the frame `depth` labels from the top.
    fn branch(&mut self, depth: u32) {
        let Some(i) = self.frames.len().checked_sub(depth as usize + 1) else {
            return; // the function's own label: a return
        };
        let here = self.locals.clone();
        let frame = &mut self.frames[i];
        if !matches!(frame.kind, FrameKind::Loop) {
            frame.out = meet(frame.out.take(), &here);
        }
    }

    /// The instruction `ops[n]`, `op`, run.
    fn step(
        &mut self,
        op: &Operator,
        n: usize,
        ops: &[(Operator, usize, usize)],
    ) -> Result<(), String> {
        use Operator as O;
        let top = self.top.take();
        match *op {
            O::I32Const { value } => {
                self.top = Some(Const {
                    def: 1 << 31 | n as u32,
                    value: u64::from(value as u32),
                })
            }
            O::I64Const { value } => {
                self.top = Some(Const {
                    def: 1 << 31 | n as u32,
                    value: value as u64,
                })
            }
            O::Nop => self.top = top,
            O::LocalGet { local_index } => {
                self.top = self
                    .locals
                    .as_ref()
                    .and_then(|l| l.get(local_index as usize).copied().flatten());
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
            O::Block { .. } => self.frames.push(Frame {
                kind: FrameKind::Block,
                entry: None,
                out: None,
                has_else: false,
            }),
            O::If { .. } => self.frames.push(Frame {
                kind: FrameKind::If,
                entry: self.locals.clone(),
                out: None,
                has_else: false,
            }),
            O::Loop { .. } => {
                // A local set anywhere in the loop is not a constant at its
                // header: the way back brings another value.
                if let Some(locals) = self.locals.as_mut() {
                    let mut depth = 0usize;
                    for (later, _, _) in &ops[n + 1..] {
                        match later {
                            O::Block { .. } | O::Loop { .. } | O::If { .. } => depth += 1,
                            O::End if depth == 0 => break,
                            O::End => depth -= 1,
                            O::LocalSet { local_index } | O::LocalTee { local_index } => {
                                if let Some(slot) = locals.get_mut(*local_index as usize) {
                                    *slot = None;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                self.frames.push(Frame {
                    kind: FrameKind::Loop,
                    entry: None,
                    out: None,
                    has_else: false,
                });
            }
            O::Else => {
                let here = self.locals.take();
                if let Some(frame) = self.frames.last_mut() {
                    frame.out = meet(frame.out.take(), &here);
                    frame.has_else = true;
                    self.locals = frame.entry.clone();
                }
            }
            O::End => {
                if let Some(frame) = self.frames.pop() {
                    let here = self.locals.take();
                    self.locals = match frame.kind {
                        FrameKind::Loop => here,
                        FrameKind::Block => meet(here, &frame.out),
                        FrameKind::If if frame.has_else => meet(here, &frame.out),
                        FrameKind::If => meet(meet(here, &frame.out), &frame.entry),
                    };
                }
            }
            O::Br { relative_depth } => {
                self.branch(relative_depth);
                self.locals = None;
            }
            O::BrIf { relative_depth } => self.branch(relative_depth),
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
            _ => {}
        }
        Ok(())
    }
}
