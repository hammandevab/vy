//! Arena's room module: the rules, behind the six functions a room
//! server calls and the seventh it may (`room_info`,
//! docs/multiplayer/README.md).
//!
//! The module imports nothing. It has no clock, no chance and no way out
//! of its own memory: the time comes with each call and the seed with the
//! first, so the same calls give the same answers on any server.
//!
//! One instance is one room. A question is written by the host into the
//! buffer `room_alloc` gives it, and an answer is read by the host from
//! the buffer `room_sync` points at; both are fixed and live here.

#![cfg_attr(target_arch = "wasm32", no_std)]

use arena_rules::{wire, State};
use core::cell::UnsafeCell;

/// The version of the contract these exports follow.
pub const ROOM_ABI: i32 = 1;

struct Room {
    state: State,
    ask: [u8; wire::MAX_ASK],
    view: [u8; wire::MAX_VIEW],
    info: [u8; wire::INFO_BYTES],
}

struct Only(UnsafeCell<Room>);

// SAFETY: a WebAssembly instance without threads runs one call at a time,
// and no export hands out a reference that outlives its call.
unsafe impl Sync for Only {}

static ROOM: Only = Only(UnsafeCell::new(Room {
    state: State::new(),
    ask: [0; wire::MAX_ASK],
    view: [0; wire::MAX_VIEW],
    info: [0; wire::INFO_BYTES],
}));

fn room() -> &'static mut Room {
    // SAFETY: see `Only`; each export takes this once and lets go of it
    // before it returns.
    unsafe { &mut *ROOM.0.get() }
}

/// The first `len` bytes of the question buffer, when `ptr` and `len` are
/// what `room_alloc` gave; nothing for anything else.
fn asked(room: &Room, ptr: i32, len: i32) -> &[u8] {
    let base = room.ask.as_ptr() as usize as i32;
    if ptr != base || len < 0 || len as usize > wire::MAX_ASK {
        return &[];
    }
    &room.ask[..len as usize]
}

#[cfg(target_arch = "wasm32")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// The version of the contract.
#[no_mangle]
pub extern "C" fn room_abi() -> i32 {
    ROOM_ABI
}

/// A buffer of at least `len` bytes for the host to write a question
/// in, or 0 when `len` is more than a question may be.
#[no_mangle]
pub extern "C" fn room_alloc(len: i32) -> i32 {
    if len < 0 || len as usize > wire::MAX_ASK {
        return 0;
    }
    room().ask.as_ptr() as usize as i32
}

/// Open the room. `seed` is all the chance it will have.
#[no_mangle]
pub extern "C" fn room_open(seed: i64) {
    room().state.open(seed as u64);
}

/// A player comes in at `now` with what its page says of it in the
/// question buffer: the name, and before it, from a page that knows of
/// it, what the player wants the room to play (`wire::read_join`), which
/// counts for the first person in. Its place, or -1 when the room is
/// full.
#[no_mangle]
pub extern "C" fn room_join(now: i64, ptr: i32, len: i32) -> i32 {
    let room = room();
    room.state.advance(now);
    // The name as it was given: the rules keep as much of it as a name
    // may have, in whole characters.
    let mut said = [0u8; wire::MAX_ASK];
    let given = asked(room, ptr, len);
    let n = given.len().min(said.len());
    said[..n].copy_from_slice(&given[..n]);
    let (setup, name) = wire::read_join(&said[..n]);
    let open = wire::join_is_open(&said[..n]);
    let seat = wire::join_seat(&said[..n]);
    room.state
        .join_seat(name, setup, open, seat)
        .map_or(-1, |i| i as i32)
}

/// The player at `slot` leaves at `now`.
#[no_mangle]
pub extern "C" fn room_leave(now: i64, slot: i32) {
    let room = room();
    room.state.advance(now);
    if slot >= 0 {
        room.state.leave(slot as usize);
    }
}

/// The player at `slot` asks at `now`: what it wants done, and the world
/// if it has changed. The answer is at `ptr << 32 | len`.
#[no_mangle]
pub extern "C" fn room_sync(now: i64, slot: i32, ptr: i32, len: i32) -> i64 {
    let room = room();
    room.state.advance(now);
    let who = if (0..arena_rules::SLOTS as i32).contains(&slot) {
        slot as usize
    } else {
        usize::MAX
    };
    let mut ask = [0u8; wire::MAX_ASK];
    let given = asked(room, ptr, len);
    let n = given.len();
    ask[..n].copy_from_slice(given);
    let state = &mut room.state;
    // An input the room cannot read ends the reading; what came before it
    // is taken.
    let _ = wire::read_ask(&ask[..n], |input| state.input(who, input));
    let you = if who == usize::MAX {
        arena_rules::NOBODY
    } else {
        who as u8
    };
    let len = wire::write_view(&room.state, you, &mut room.view);
    ((room.view.as_ptr() as usize as i64) << 32) | len as i64
}

/// What the room is, for the server's list of rooms (`wire::write_info`):
/// as it was when last asked, without reckoning what has happened since,
/// so that a list costs a room next to nothing.
#[no_mangle]
pub extern "C" fn room_info(_now: i64) -> i64 {
    let room = room();
    wire::write_info(&room.state, &mut room.info);
    ((room.info.as_ptr() as usize as i64) << 32) | wire::INFO_BYTES as i64
}
