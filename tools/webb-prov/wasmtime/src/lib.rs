//! The names of wasmtime that `crates/vy-runtime/src/host.rs` and
//! `sealed.rs` use, and nothing else, for a host where the browser runs
//! the page (W0 of docs/webb).
//!
//! The rules for the imports are written against six names: `Caller`
//! (the host state, the page's memory and the fuel during one call),
//! `Memory`, `Linker::func_wrap`, `StoreLimits`, `Trap::OutOfFuel` and
//! `Result`. This crate gives them so that the rules compile unchanged
//! for wasm32; the prov calls them with the arguments JavaScript got from
//! the page. Two differences from wasmtime matter:
//!
//! - The memory a rule sees is the prov's copy of the page's memory, as
//!   large as the page's and holding the bytes the call names (the prov
//!   copies them in before the call and out after it). A browser does not
//!   let one WebAssembly instance see another's memory.
//! - The fuel is a number the prov passes in and reads back; the page's
//!   own count lives in a global its instrumented code adds to.

use std::fmt;

/// wasmtime's `Result`: an [`Error`] by default.
pub type Result<T, E = Error> = core::result::Result<T, E>;

/// Why a call into the host failed.
#[derive(Debug)]
pub struct Error(Kind);

#[derive(Debug)]
enum Kind {
    Trap(Trap),
    Message(String),
}

impl Error {
    /// An error with a message.
    pub fn msg(message: impl Into<String>) -> Self {
        Self(Kind::Message(message.into()))
    }

    /// The trap, when the error is one.
    pub fn trap(&self) -> Option<Trap> {
        match self.0 {
            Kind::Trap(t) => Some(t),
            Kind::Message(_) => None,
        }
    }
}

impl From<Trap> for Error {
    fn from(trap: Trap) -> Self {
        Self(Kind::Trap(trap))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Kind::Trap(Trap::OutOfFuel) => f.write_str("all fuel consumed"),
            Kind::Message(m) => f.write_str(m),
        }
    }
}

/// The traps the rules raise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Trap {
    /// The fuel ran out inside a call (host.rs `settle_fuel`).
    OutOfFuel,
}

/// wasmtime's limits on the store. The page's memory limit is in the
/// instrumented module itself (the prov lowers its `max`), so nothing is
/// held here.
#[derive(Clone, Debug, Default)]
pub struct StoreLimits;

/// The page's memory, as a handle in the host state.
#[derive(Clone, Copy, Debug, Default)]
pub struct Memory;

impl Memory {
    /// The page's memory (the prov's copy of it) and the host state.
    pub fn data_and_store_mut<'a, T>(
        &self,
        caller: &'a mut Caller<'_, T>,
    ) -> (&'a mut [u8], &'a mut T) {
        (&mut *caller.memory, &mut *caller.data)
    }
}

/// One call from the page into the host.
pub struct Caller<'a, T> {
    data: &'a mut T,
    memory: &'a mut [u8],
    fuel: &'a mut u64,
}

impl<'a, T> Caller<'a, T> {
    /// A call with this state, this copy of the page's memory and this
    /// much fuel left.
    pub fn new(data: &'a mut T, memory: &'a mut [u8], fuel: &'a mut u64) -> Self {
        Self { data, memory, fuel }
    }

    /// The host state.
    pub fn data(&self) -> &T {
        self.data
    }

    /// The host state.
    pub fn data_mut(&mut self) -> &mut T {
        self.data
    }

    /// Fuel left.
    pub fn get_fuel(&self) -> Result<u64> {
        Ok(*self.fuel)
    }

    /// Set the fuel left.
    pub fn set_fuel(&mut self, fuel: u64) -> Result<()> {
        *self.fuel = fuel;
        Ok(())
    }
}

/// A WebAssembly value type, as the page's import has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    /// `i32`.
    I32,
    /// `i64`.
    I64,
    /// `f32`.
    F32,
    /// `f64`.
    F64,
}

impl Ty {
    /// One letter: `i`, `I`, `f` or `F`.
    pub fn letter(self) -> char {
        match self {
            Ty::I32 => 'i',
            Ty::I64 => 'I',
            Ty::F32 => 'f',
            Ty::F64 => 'F',
        }
    }
}

/// A parameter or result type: its bits in a `u64`, as the prov passes
/// them (an `i32` and an `f32` in the low half).
pub trait WasmTy: Sized {
    /// The type.
    const TY: Ty;
    /// The value from its bits.
    fn from_raw(raw: u64) -> Self;
    /// The value's bits.
    fn into_raw(self) -> u64;
}

impl WasmTy for i32 {
    const TY: Ty = Ty::I32;
    fn from_raw(raw: u64) -> Self {
        raw as u32 as i32
    }
    fn into_raw(self) -> u64 {
        u64::from(self as u32)
    }
}

impl WasmTy for i64 {
    const TY: Ty = Ty::I64;
    fn from_raw(raw: u64) -> Self {
        raw as i64
    }
    fn into_raw(self) -> u64 {
        self as u64
    }
}

impl WasmTy for f32 {
    const TY: Ty = Ty::F32;
    fn from_raw(raw: u64) -> Self {
        f32::from_bits(raw as u32)
    }
    fn into_raw(self) -> u64 {
        u64::from(self.to_bits())
    }
}

impl WasmTy for f64 {
    const TY: Ty = Ty::F64;
    fn from_raw(raw: u64) -> Self {
        f64::from_bits(raw)
    }
    fn into_raw(self) -> u64 {
        self.to_bits()
    }
}

/// What an import body returns: nothing, a value, or either in a
/// `Result`.
pub trait WasmRet {
    /// The result type, `None` for no result.
    const TY: Option<Ty>;
    /// The result's bits, or the error.
    fn into_raw(self) -> Result<u64>;
}

impl WasmRet for () {
    const TY: Option<Ty> = None;
    fn into_raw(self) -> Result<u64> {
        Ok(0)
    }
}

impl<R: WasmTy> WasmRet for R {
    const TY: Option<Ty> = Some(R::TY);
    fn into_raw(self) -> Result<u64> {
        Ok(WasmTy::into_raw(self))
    }
}

impl WasmRet for Result<()> {
    const TY: Option<Ty> = None;
    fn into_raw(self) -> Result<u64> {
        self.map(|()| 0)
    }
}

impl<R: WasmTy> WasmRet for Result<R> {
    const TY: Option<Ty> = Some(R::TY);
    fn into_raw(self) -> Result<u64> {
        self.map(WasmTy::into_raw)
    }
}

/// An import body with its arguments as bits.
pub type Body<T> = Box<dyn for<'a> Fn(Caller<'a, T>, &[u64]) -> Result<u64>>;

/// An import's signature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sig {
    /// Parameter types, in order.
    pub params: Vec<Ty>,
    /// The result type, if any.
    pub result: Option<Ty>,
}

impl Sig {
    /// `params>result` in [`Ty::letter`]s, `fffffi>i` for `dl_rect`.
    pub fn letters(&self) -> String {
        let mut s: String = self.params.iter().map(|t| t.letter()).collect();
        s.push('>');
        if let Some(r) = self.result {
            s.push(r.letter());
        }
        s
    }
}

/// A closure `func_wrap` takes: wasmtime's `IntoFunc`.
pub trait IntoFunc<T, Params, Results> {
    /// The signature and the body.
    fn into_func(self) -> (Sig, Body<T>);
}

macro_rules! into_func {
    ($($a:ident)*) => {
        #[allow(non_snake_case, unused_mut, unused_variables)]
        impl<T, F, R, $($a,)*> IntoFunc<T, ($($a,)*), R> for F
        where
            F: for<'a> Fn(Caller<'a, T>, $($a),*) -> R + 'static,
            $($a: WasmTy,)*
            R: WasmRet,
        {
            fn into_func(self) -> (Sig, Body<T>) {
                let sig = Sig {
                    params: vec![$($a::TY),*],
                    result: R::TY,
                };
                let body: Body<T> = Box::new(move |caller, raw| {
                    let mut raw = raw.iter().copied();
                    $(let $a = $a::from_raw(raw.next().unwrap_or(0));)*
                    (self)(caller, $($a),*).into_raw()
                });
                (sig, body)
            }
        }
    };
}

into_func!();
into_func!(A1);
into_func!(A1 A2);
into_func!(A1 A2 A3);
into_func!(A1 A2 A3 A4);
into_func!(A1 A2 A3 A4 A5);
into_func!(A1 A2 A3 A4 A5 A6);
into_func!(A1 A2 A3 A4 A5 A6 A7);
into_func!(A1 A2 A3 A4 A5 A6 A7 A8);
into_func!(A1 A2 A3 A4 A5 A6 A7 A8 A9);
into_func!(A1 A2 A3 A4 A5 A6 A7 A8 A9 A10);
into_func!(A1 A2 A3 A4 A5 A6 A7 A8 A9 A10 A11);
into_func!(A1 A2 A3 A4 A5 A6 A7 A8 A9 A10 A11 A12);

/// One import the rules define.
pub struct Import<T> {
    /// The import's module, `vy`.
    pub module: String,
    /// Its name.
    pub name: String,
    /// Its signature.
    pub sig: Sig,
    /// The rule.
    pub body: Body<T>,
}

/// The imports the rules define, in the order they defined them.
pub struct Linker<T> {
    imports: Vec<Import<T>>,
}

impl<T> Default for Linker<T> {
    fn default() -> Self {
        Self {
            imports: Vec::new(),
        }
    }
}

impl<T> Linker<T> {
    /// An empty linker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Define `module`.`name` as `func`.
    pub fn func_wrap<Params, Results>(
        &mut self,
        module: &str,
        name: &str,
        func: impl IntoFunc<T, Params, Results>,
    ) -> Result<&mut Self> {
        if self
            .imports
            .iter()
            .any(|i| i.module == module && i.name == name)
        {
            return Err(Error::msg(format!("{module}.{name} defined twice")));
        }
        let (sig, body) = func.into_func();
        self.imports.push(Import {
            module: module.to_string(),
            name: name.to_string(),
            sig,
            body,
        });
        Ok(self)
    }

    /// The imports.
    pub fn into_imports(self) -> Vec<Import<T>> {
        self.imports
    }
}
