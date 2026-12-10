//! Review 0069 (docs/reviews/0069-vy-id-2b.md): is a password written
//! over when it is let go of (SPEC-9.5.5, `account::Secret`)? The tests
//! of this crate run on an allocator that, while one of these two tests
//! watches, looks in every block it is handed back for the password
//! typed there. The rest of the review's tests of the shell are in
//! `vy-cli` (`review_0069.rs`), where they cost this crate no size.

use crate::account::Secret;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use vy_id::wallet::world::{World, HOST};
use vy_id::wallet::{Done, Wallet};

/// A password no other test types.
const TYPED: &str = "tolv tysta trollkarlar";
static WATCH: AtomicBool = AtomicBool::new(false);
/// Blocks given back with the password in them, and blocks holding it
/// that were asked to grow (which moves them, and leaves the old one).
static LEFT: AtomicUsize = AtomicUsize::new(0);
static GREW: AtomicUsize = AtomicUsize::new(0);
static ONE: Mutex<()> = Mutex::new(());

struct Watching;

/// Whether the `size` bytes at `p` hold the first eight of [`TYPED`].
unsafe fn holds(p: *const u8, size: usize) -> bool {
    let key = &TYPED.as_bytes()[..8];
    WATCH.load(Relaxed)
        && size >= 8
        && (0..=size - 8)
            .any(|i| *p.add(i) == key[0] && std::slice::from_raw_parts(p.add(i), 8) == key)
}

unsafe impl GlobalAlloc for Watching {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        System.alloc(l)
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        System.alloc_zeroed(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if holds(p, l.size()) {
            LEFT.fetch_add(1, Relaxed);
        }
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        if holds(p, l.size()) {
            GREW.fetch_add(1, Relaxed);
        }
        System.realloc(p, l, new)
    }
}

#[global_allocator]
static ALLOCATOR: Watching = Watching;

/// What was left and what grew while `f` ran.
fn watched(f: impl FnOnce()) -> (usize, usize) {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    LEFT.store(0, Relaxed);
    GREW.store(0, Relaxed);
    WATCH.store(true, Relaxed);
    f();
    WATCH.store(false, Relaxed);
    (LEFT.load(Relaxed), GREW.load(Relaxed))
}

/// SPEC-9.5.5: a password typed at once and handed over is written over
/// on the way: by the field when it gives it up, and by the thread that
/// holds the identity when the account is made. No block the client
/// gives back holds it.
#[test]
fn review_0069_a_password_handed_over_is_written_over() {
    let dir = std::env::temp_dir().join(format!("vy-review-0069-wipe-{}", std::process::id()));
    let world = World::new();
    let (said, heard) = std::sync::mpsc::channel();
    let keep = vy_id::keep::Keep::at(dir.join("identity"));
    let mut wallet = Wallet::start(keep, world.connect(), world.clock(), move |d| {
        let _ = said.send(d);
    });
    let wait = std::time::Duration::from_secs(60);
    assert_eq!(heard.recv_timeout(wait), Ok(Done::Who(None)));
    let (left, grew) = watched(|| {
        let mut field = Secret::default();
        field.push(TYPED);
        wallet.enter(true, HOST, "ada", field.take());
        drop(field);
        let made = heard.recv_timeout(wait);
        assert!(matches!(made, Ok(Done::Who(Some(_)))), "{made:?}");
        // The thread lets go of the job when it has said so: the next
        // job's answer comes after that.
        assert!(wallet.assert(1, "vy://spel.example", b"q".to_vec()));
        let next = heard.recv_timeout(wait);
        assert!(matches!(next, Ok(Done::Asserted { .. })), "{next:?}");
    });
    assert_eq!((left, grew), (0, 0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 11. `Secret::push` reserves room "so that growing does not
/// leave a copy of the bytes behind in memory that nobody wipes", and
/// the room is counted from what is there: the second thing typed makes
/// the field grow, which is a new block and the old one given back as
/// it was. And `pop` leaves what it takes away in the block, past the
/// end that `clear` wipes up to: a password typed and taken away again
/// key by key is whole in the block the field gives back.
#[test]
#[ignore = "granskning 0069, fynd 11: lösenordsfältet lämnar det skrivna i minne som ingen skriver över"]
fn review_0069_a_password_typed_key_by_key_is_written_over() {
    let grown = watched(|| {
        let mut field = Secret::default();
        field.push(&TYPED[..10]);
        field.push(&TYPED[10..]);
        field.clear();
    });
    let taken_away = watched(|| {
        let mut field = Secret::default();
        field.push(TYPED);
        for _ in TYPED.chars() {
            field.pop();
        }
    });
    assert_eq!(
        (grown, taken_away),
        ((0, 0), (0, 0)),
        "(blocks given back with the password, blocks with it that grew): typed in two, then typed and taken away"
    );
}
