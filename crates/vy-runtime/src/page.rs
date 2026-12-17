//! The page as the client's rules see it, apart from the engine that runs
//! it (webbvisningen W1, `docs/webb/W0.md`, fråga 3).
//!
//! The rules behind the `vy` imports (`host.rs`, `sealed.rs`) never get the
//! page's memory whole. They read and write it through [`PageMemory`], two
//! functions, and only after the import's own checks: [`crate::host`]'s
//! `slice` refuses a length above its cap from `vy_abi::limits`, and every
//! rule refuses a call without its capability, before either function is
//! called. An engine that cannot lend the page's memory (a web page, where
//! the page is another program) copies exactly what the rule asks for and
//! nothing else (granskning 0120, fynd 1).
//!
//! The order the page is called in, [`crate::Runtime`], reaches the page
//! only through [`Engine`]: its six exports (SPEC-5.3.4) and its memory.
//! Everything that does not need an engine, the hash, the ABI and
//! `memory_max` among it, is tried before an engine is started
//! ([`crate::Runtime::load_with`]), so another engine gets the same
//! refusals as the client's (granskning 0120, fynd 2).

use crate::host::Host;
use crate::{CompileCache, Error};
use std::borrow::Cow;

/// The page's linear memory, as the rules read and write it.
///
/// Both functions are called only with a range the rule has already
/// checked against its cap; a range outside the memory is `None` or
/// `false`, and nothing is read or written then.
pub trait PageMemory {
    /// The `len` bytes at `ptr`, or `None` when the range is not inside
    /// the memory. Borrowed when the engine can lend them, copied when it
    /// cannot.
    fn read(&self, ptr: u32, len: u32) -> Option<Cow<'_, [u8]>>;

    /// Write `len` bytes at `ptr`: `fill` is handed the destination and
    /// fills all of it. `false`, and `fill` is never called, when the
    /// range is not inside the memory; so a rule that makes the bytes as
    /// it writes them (`random`) makes none for a call it refuses.
    fn write(&mut self, ptr: u32, len: u32, fill: &mut dyn FnMut(&mut [u8])) -> bool;
}

/// Memory the engine lends as one slice: wasmtime's, and a test's.
pub struct SliceMemory<'a>(pub &'a mut [u8]);

fn range(ptr: u32, len: u32) -> Option<std::ops::Range<usize>> {
    let start = ptr as usize;
    Some(start..start.checked_add(len as usize)?)
}

impl PageMemory for SliceMemory<'_> {
    fn read(&self, ptr: u32, len: u32) -> Option<Cow<'_, [u8]>> {
        self.0.get(range(ptr, len)?).map(Cow::Borrowed)
    }

    fn write(&mut self, ptr: u32, len: u32, fill: &mut dyn FnMut(&mut [u8])) -> bool {
        match range(ptr, len).and_then(|r| self.0.get_mut(r)) {
            Some(dst) => {
                fill(dst);
                true
            }
            None => false,
        }
    }
}

/// One of the page's six exports (SPEC-5.3.4) with its arguments: the only
/// ways the call order enters the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Export {
    /// `vy_init(abi_minor, width, height, scale)` (SPEC-5.1.1).
    Init {
        /// The client's minor version of the ABI.
        abi_minor: i32,
        /// Logical width.
        width: i32,
        /// Logical height.
        height: i32,
        /// Device pixels per logical pixel.
        scale: f32,
    },
    /// `vy_frame(dt_ms)` (SPEC-5.1.2).
    Frame {
        /// The host clock's advance since the previous frame.
        dt_ms: i32,
    },
    /// `vy_event(kind, a, b, c, d)` (SPEC-5.1.3).
    Event {
        /// The event's kind (`vy_abi::event`).
        kind: i32,
        /// First argument.
        a: i32,
        /// Second argument.
        b: i32,
        /// Third argument.
        c: i32,
        /// Fourth argument.
        d: i32,
    },
    /// `vy_resize(width, height, scale)` (SPEC-5.1.4); it answers 0.
    Resize {
        /// Logical width.
        width: i32,
        /// Logical height.
        height: i32,
        /// Device pixels per logical pixel.
        scale: f32,
    },
    /// `vy_suspend()` (SPEC-5.1.5).
    Suspend,
    /// `vy_alloc(len)` (SPEC-5.1.6).
    Alloc {
        /// Bytes the host wants room for.
        len: i32,
    },
}

/// The engine a [`crate::Runtime`] runs its page in: what the call order
/// needs of it, and nothing more. [`crate::Wasmtime`] is the client's.
///
/// The engine owns the [`Host`], links the `vy` imports to the rules in
/// [`crate::host`] with the page's memory as a [`PageMemory`], counts fuel
/// by wasmtime's price list (SPEC-5.3.3) and settles the fuel the rules
/// owe for host work, and holds the page to `memory_max`.
pub trait Engine {
    /// The page's memory as [`Engine::memory`] lends it.
    type Memory<'a>: PageMemory
    where
        Self: 'a;

    /// The rules' state for the page.
    fn host(&self) -> &Host;

    /// The rules' state for the page, to change.
    fn host_mut(&mut self) -> &mut Host;

    /// Call `export` with fuel for [`crate::CALL_HARD_LIMIT_FUEL`]: its
    /// result (0 for `vy_resize`) and the fuel it used, host work included.
    /// A call that runs out of fuel is [`Error::OverBudget`] and one that
    /// traps is [`Error::Trap`], each with the fuel it used.
    fn call(&mut self, export: Export) -> Result<(i32, u64), (Error, u64)>;

    /// The page's memory, through the same two functions the rules use.
    fn memory(&mut self) -> Self::Memory<'_>;
}

/// What [`crate::Runtime::load_with`] hands an engine to start a page
/// with, once the page has passed every check that needs no engine.
pub struct Start<'a> {
    /// The page's program, as checked.
    pub wasm: &'a [u8],
    /// Pages the memory may grow to: at least one more than the module's
    /// initial memory, and at most `vy_abi::limits::MAX_MEMORY_PAGES`
    /// (SPEC-8.1.3).
    pub memory_max_pages: u32,
    /// The rules' state, from the load's [`crate::Options`].
    pub host: Host,
    /// Where an engine that compiles keeps its code (SPEC-9.4.2).
    pub compile_cache: CompileCache,
}
