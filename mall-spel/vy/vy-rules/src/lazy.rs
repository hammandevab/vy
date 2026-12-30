//! Something worked out once, the first time it is asked for, and the same
//! for all after that: a table of ways, a place's collisions.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU8, Ordering};

const EMPTY: u8 = 0;
const BUSY: u8 = 1;
const THERE: u8 = 2;

/// A `static` that `make` fills the first time.
///
/// ```
/// use vy_rules::lazy::Lazy;
/// static SQUARES: Lazy<[u32; 4]> = Lazy::new(|| core::array::from_fn(|k| (k * k) as u32));
/// assert_eq!(SQUARES.get()[3], 9);
/// ```
pub struct Lazy<T> {
    state: AtomicU8,
    it: UnsafeCell<Option<T>>,
    make: fn() -> T,
}

// SAFETY: `it` is written by the one thread that turned `state` from EMPTY to
// BUSY, before it says THERE, and only read after that. It is handed out as
// `&T` alone, to any thread, and dropped by whoever drops it.
unsafe impl<T: Send + Sync> Sync for Lazy<T> {}

impl<T> Lazy<T> {
    /// Nothing yet.
    pub const fn new(make: fn() -> T) -> Self {
        Lazy {
            state: AtomicU8::new(EMPTY),
            it: UnsafeCell::new(None),
            make,
        }
    }

    /// It, worked out if nobody has asked before. One that asks for itself
    /// while it is worked out waits for ever.
    pub fn get(&self) -> &T {
        let (from, to) = (EMPTY, BUSY);
        let (yes, no) = (Ordering::Acquire, Ordering::Acquire);
        while self.state.load(Ordering::Acquire) != THERE {
            if self.state.compare_exchange(from, to, yes, no).is_ok() {
                let undo = Undo(&self.state);
                let it = (self.make)();
                // SAFETY: this thread alone is past the exchange until
                // `state` is something else than BUSY, and nobody reads
                // before it is THERE.
                unsafe { *self.it.get() = Some(it) };
                core::mem::forget(undo);
                self.state.store(THERE, Ordering::Release);
            }
            core::hint::spin_loop();
        }
        // SAFETY: THERE: it is written and never again.
        match unsafe { &*self.it.get() } {
            Some(it) => it,
            None => unreachable!("said to be there"),
        }
    }
}

/// `make` panicked: the next one that asks tries anew.
struct Undo<'a>(&'a AtomicU8);

impl Drop for Undo<'_> {
    fn drop(&mut self) {
        self.0.store(EMPTY, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::AtomicU32;

    #[test]
    fn it_is_worked_out_once_for_all() {
        static TIMES: AtomicU32 = AtomicU32::new(0);
        static IT: Lazy<std::vec::Vec<u32>> = Lazy::new(|| {
            TIMES.fetch_add(1, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_millis(5));
            (0..100).collect()
        });
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| assert_eq!(IT.get().iter().sum::<u32>(), 4950));
            }
        });
        assert_eq!(TIMES.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn one_that_panics_is_tried_again() {
        static TIMES: AtomicU32 = AtomicU32::new(0);
        static IT: Lazy<u32> = Lazy::new(|| match TIMES.fetch_add(1, Ordering::Relaxed) {
            0 => panic!("the first time"),
            n => n,
        });
        assert!(std::panic::catch_unwind(|| *IT.get()).is_err());
        assert_eq!(*IT.get(), 1);
    }
}
