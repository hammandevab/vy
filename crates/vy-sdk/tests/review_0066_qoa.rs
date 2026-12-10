//! Granskning 0066 (docs/reviews/0066-arena-musik.md), fynd 1: what
//! `vy_sdk::qoa::decode` asks of the allocator.
//!
//! A test binary of its own, because it measures with an allocator of
//! its own: the crate's other tests are not run under it.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    /// The largest request this thread has made of the allocator.
    static LARGEST: Cell<usize> = const { Cell::new(0) };
}

/// The system's allocator, which notes the largest request of each
/// thread.
struct Noting;

fn note(bytes: usize) {
    // A thread that is ending has no place to note in: then nothing is.
    let _ = LARGEST.try_with(|l| l.set(l.get().max(bytes)));
}

// SAFETY: every call is the system allocator's own, with what it was
// called with.
unsafe impl GlobalAlloc for Noting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        // SAFETY: the caller's contract is `System::alloc`'s.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        note(layout.size());
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        // SAFETY: as above.
        unsafe { System.dealloc(p, layout) }
    }

    unsafe fn realloc(&self, p: *mut u8, layout: Layout, bytes: usize) -> *mut u8 {
        note(bytes);
        // SAFETY: as above.
        unsafe { System.realloc(p, layout, bytes) }
    }
}

#[global_allocator]
static NOTING: Noting = Noting;

/// The 32 bytes of a file that says it holds `samples` samples and
/// holds none: the four letters, the number, and a frame's header and
/// state with no slice after them.
fn says(samples: u32) -> Vec<u8> {
    let mut f = Vec::from(*b"qoaf");
    f.extend(samples.to_be_bytes());
    f.extend([1, 0, 0x5D, 0xC0, 0, 20, 0, 32]);
    f.extend([0; 16]);
    f
}

/// The largest request `f` made of the allocator.
fn largest(f: impl FnOnce()) -> usize {
    LARGEST.with(|l| l.set(0));
    f();
    LARGEST.with(Cell::get)
}

/// A frame at a time, the decoder asks for what it decodes: a file that
/// says it holds a hundred million samples and holds none costs nothing.
/// (So does Arena's player, which takes no part of more than
/// `music::PART_MAX` samples.)
#[test]
fn review_0066_qoa_a_frame_at_a_time_asks_for_what_it_decodes() {
    let file = says(100_000_000);
    let most = largest(|| {
        let mut q = vy_sdk::qoa::Qoa::open(&file).expect("the header is whole");
        let mut out = Vec::new();
        while q.frame(&mut out) {}
        assert!(out.is_empty());
    });
    assert!(most <= 64 * 1024, "{most} bytes asked for");
    // And a true frame costs its samples: 5 120 of two bytes.
    let mut whole = says(5_120);
    whole[12..14].copy_from_slice(&5_120u16.to_be_bytes());
    whole.extend([0; 256 * 8]);
    let most = largest(|| {
        let mut q = vy_sdk::qoa::Qoa::open(&whole).expect("the header is whole");
        let mut out = Vec::new();
        assert!(q.frame(&mut out) && out.len() == 5_120);
    });
    assert!(
        (10_240..=64 * 1024).contains(&most),
        "{most} bytes asked for"
    );
}

/// Fynd 1. `decode` reserves what the file's first eight bytes say
/// before it has read a frame: 32 bytes that say a hundred million
/// samples ask the allocator for 200 MB, and are then found to be no
/// sound. In a page the heap ends at the manifest's `memory_max`
/// (`crates/vy-sdk/src/heap.rs`): there the request fails and the page
/// stops (SPEC-4.1.4), so `decode` is not safe for bytes a page did not
/// make itself, which is what its module says of it ("any input").
/// Held here: no more is asked for than the bytes could ever hold, 20
/// samples for every 8 bytes.
#[test]
fn review_0066_qoa_decode_asks_for_no_more_than_the_bytes_can_hold() {
    let file = says(100_000_000);
    let mut sound = None;
    let most = largest(|| sound = vy_sdk::qoa::decode(&file));
    assert_eq!(sound, None);
    let could_hold = file.len() / 8 * 20 * 2;
    assert!(
        most <= could_hold.max(64 * 1024),
        "{most} bytes asked for by a file of {} that can hold {could_hold} of sound",
        file.len()
    );
}
