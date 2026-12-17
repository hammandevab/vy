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
