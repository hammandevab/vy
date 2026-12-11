//! Granskning 0075 (PR #27, Arena 14): the server's list of rooms
//! (`Rooms::list`) and what a room module says of its room (`room_info`).
//!
//! Written by the reviewer of PR 27, who did not write the code. A test
//! that is red on the branch as reviewed is ignored and names its finding
//! in `docs/reviews/0075-arena-14.md`. Arena's room module is
//! `target/rooms/arena.wasm`, as `tools/build_modules.sh` builds it.

use arena_rules::{mode, wire, Setup};
use std::path::PathBuf;
use std::time::Instant;
use vy_room::{Limits, Random, Rooms, LISTED, MAX_INFO, MAX_LIST, TICKET};

fn arena() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/rooms/arena.wasm");
    std::fs::read(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run tools/build_modules.sh)", path.display()))
}

/// Bytes that count up from `start`: the same every run.
fn counting(start: u64) -> Random {
    let mut n = start;
    Box::new(move |out: &mut [u8]| {
        n += 1;
        for (i, b) in out.iter_mut().enumerate() {
            *b = (n.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (8 * (i % 8))) as u8 ^ i as u8;
        }
    })
}

/// What Arena's page sends to come in: the code's length (with
/// [`LISTED`] if asked), the code, and what the game is to know.
fn join_body(code: &str, listed: bool, setup: Setup, public: bool, name: &[u8]) -> Vec<u8> {
    let mut said = [0u8; 64];
    let n = wire::write_join(setup, public, name, &mut said);
    let first = code.len() as u8 | if listed { LISTED } else { 0 };
    [&[first][..], code.as_bytes(), &said[..n]].concat()
}

/// A list read strictly to its end: each room's code, players and what
/// its module said.
fn read(answer: &[u8]) -> Vec<(String, u8, Vec<u8>)> {
    let mut out = Vec::new();
    let mut at = 1;
    for _ in 0..answer[0] {
        let n = usize::from(answer[at]);
        let code = String::from_utf8(answer[at + 1..at + 1 + n].to_vec()).unwrap();
        at += 1 + n;
        let players = answer[at];
        let m = usize::from(answer[at + 1]);
        let info = answer[at + 2..at + 2 + m].to_vec();
        at += 2 + m;
        out.push((code, players, info));
    }
    assert_eq!(at, answer.len(), "read to its end");
    out
}

fn codes(answer: &[u8]) -> Vec<String> {
    let mut c: Vec<String> = read(answer).into_iter().map(|r| r.0).collect();
    c.sort();
    c
}

fn own() -> Setup {
    Setup {
        mode: mode::OUT,
        map: arena_rules::ANY_MAP,
        bots: 1,
        fill: true,
        takeover: true,
    }
}

/// Only a room its first player asked to be shown, or one for anyone, is
/// in the list. One who comes into a room of someone's own and asks for
/// it to be shown does not make it shown; one who comes into a shown room
/// without asking does not hide it; an empty room is gone from it.
#[test]
fn review_0075_a_room_of_one_s_own_is_listed_only_as_its_first_player_asked() {
    let mut rooms = Rooms::new(Limits::default(), counting(0)).unwrap();
    rooms.add_module("arena", &arena()).unwrap();
    let mut now = 0;
    let mut tick = || {
        now += 10;
        now
    };
    rooms
        .join(
            tick(),
            "arena",
            &join_body("HEMLIG", false, own(), false, b"A"),
        )
        .unwrap();
    rooms
        .join(
            tick(),
            "arena",
            &join_body("HEMLIG", true, own(), false, b"B"),
        )
        .unwrap();
    rooms
        .join(
            tick(),
            "arena",
            &join_body("VISAD", true, own(), false, b"C"),
        )
        .unwrap();
    rooms
        .join(
            tick(),
            "arena",
            &join_body("VISAD", false, own(), false, b"D"),
        )
        .unwrap();
    rooms
        .join(tick(), "arena", &join_body("UT1", true, own(), true, b"E"))
        .unwrap();
    let list = rooms.list(tick(), "arena", &[]).unwrap();
    assert_eq!(codes(&list), ["UT1", "VISAD"]);
    let visad = read(&list).into_iter().find(|r| r.0 == "VISAD").unwrap();
    assert_eq!(visad.1, 2, "two players");
    let info = wire::read_info(&visad.2).expect("Arena's info");
    assert_eq!(info.mode, mode::OUT);
    // Nobody asks for longer than a player may be away: the rooms are let
    // go, and the list is empty.
    let later = now + Limits::default().idle_ms + 1_000;
    assert_eq!(rooms.list(later, "arena", &[]).unwrap(), [0]);
}

/// The same requests give the same list, byte for byte, on two servers
/// with the same chance; and a list between a room's questions changes
/// none of its answers.
#[test]
fn review_0075_a_list_is_the_same_for_the_same_requests_and_changes_no_answer() {
    let run = |listing: bool| -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
        let mut rooms = Rooms::new(Limits::default(), counting(7)).unwrap();
        rooms.add_module("arena", &arena()).unwrap();
        let mut tickets = Vec::new();
        for (k, code) in ["UT1", "ZON2", "KATT"].iter().enumerate() {
            let body = join_body(code, k != 2, own(), k < 2, b"P");
            let answer = rooms.join(k as u64 * 5, "arena", &body).unwrap();
            tickets.push(answer[..TICKET].to_vec());
        }
        let (mut views, mut lists) = (Vec::new(), Vec::new());
        let mut ask = [0u8; wire::MAX_ASK];
        let n = wire::write_ask((0, 0), &[], &mut ask);
        for step in 0..120u64 {
            let now = 100 + step * 50;
            for t in &tickets {
                let body = [&t[..], &ask[..n]].concat();
                views.push(rooms.sync(now, "arena", &body).unwrap());
            }
            if listing && step % 7 == 3 {
                lists.push(rooms.list(now + 1, "arena", &[]).unwrap());
            }
        }
        (views, lists)
    };
    let (quiet, _) = run(false);
    let (asked, lists) = run(true);
    let (_, again) = run(true);
    assert_eq!(quiet, asked, "a list changes no answer");
    assert_eq!(lists, again, "the same list for the same requests");
    assert!(lists.iter().all(|l| codes(l) == ["UT1", "ZON2"]));
}

/// A module that says of its room what a list holds at most (32 bytes) is
/// listed; with 70 such rooms the list tells of 64 and reads to its end.
/// One whose `room_info` points outside its memory or traps has its room
/// closed, and the others are listed still.
#[test]
fn review_0075_a_list_holds_at_most_64_rooms_and_a_broken_one_is_closed() {
    let module = |body: &str| {
        wat::parse_str(format!(
            r#"(module
  (memory (export "memory") 1)
  (global $n (mut i32) (i32.const 0))
  (global $seed (mut i64) (i64.const 0))
  (func (export "room_abi") (result i32) (i32.const 1))
  (func (export "room_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "room_open") (param i64) (global.set $seed (local.get 0)))
  (func (export "room_join") (param i64 i32 i32) (result i32)
    (global.set $n (i32.add (global.get $n) (i32.const 1)))
    (i32.sub (global.get $n) (i32.const 1)))
  (func (export "room_leave") (param i64 i32))
  (func (export "room_sync") (param i64 i32 i32 i32) (result i64)
    (i64.or (i64.shl (i64.const 2048) (i64.const 32)) (i64.const 8)))
  (func (export "room_info") (param i64) (result i64) {body}))"#
        ))
        .unwrap()
    };
    let most = format!(
        "(i64.store (i32.const 3072) (global.get $seed)) (i64.or (i64.shl (i64.const 3072) (i64.const 32)) (i64.const {MAX_INFO}))"
    );
    let limits = Limits {
        rooms: 100,
        ..Limits::default()
    };
    let mut rooms = Rooms::new(limits, counting(3)).unwrap();
    rooms.add_module("p", &module(&most)).unwrap();
    for k in 0..70 {
        let code = format!("R{k}");
        let body = [&[code.len() as u8 | LISTED][..], code.as_bytes()].concat();
        rooms.join(k, "p", &body).unwrap();
    }
    let list = rooms.list(100, "p", &[]).unwrap();
    let read = read(&list);
    assert_eq!(read.len(), MAX_LIST);
    assert!(read.iter().all(|r| r.1 == 1 && r.2.len() == MAX_INFO));
    assert!(list.len() <= 1 + MAX_LIST * (1 + 8 + 1 + 1 + MAX_INFO));

    for broken in [
        "(i64.or (i64.shl (i64.const 65530) (i64.const 32)) (i64.const 16))",
        "(unreachable)",
    ] {
        let mut rooms = Rooms::new(Limits::default(), counting(4)).unwrap();
        rooms.add_module("good", &module(&most)).unwrap();
        rooms.add_module("bad", &module(broken)).unwrap();
        for (page, code) in [("good", "A"), ("bad", "B"), ("bad", "C")] {
            let body = [&[1 | LISTED][..], code.as_bytes()].concat();
            rooms.join(0, page, &body).unwrap();
        }
        assert_eq!(rooms.list(1, "bad", &[]).unwrap(), [0], "{broken}");
        assert_eq!(rooms.census().rooms, 1, "the broken rooms are closed");
        assert_eq!(rooms.census().broken, 2);
        assert_eq!(codes(&rooms.list(2, "good", &[]).unwrap()), ["A"]);
    }
}

/// What a list of a full server of Arena's rooms costs it, held against
/// a count of 32 codes (docs/reviews/hotanalys-rum.md: "ungefär vad den
/// som ber om `count` gör"). Printed for the review; the bound is loose.
#[test]
fn review_0075_what_a_list_of_64_arena_rooms_costs() {
    let mut rooms = Rooms::new(Limits::default(), counting(11)).unwrap();
    rooms.add_module("arena", &arena()).unwrap();
    let mut count = vec![32u8];
    for k in 0..64 {
        let code = format!("R{k}");
        rooms
            .join(k, "arena", &join_body(&code, true, own(), false, b"P"))
            .unwrap();
        if k < 32 {
            count.push(code.len() as u8);
            count.extend_from_slice(code.as_bytes());
        }
    }
    assert_eq!(read(&rooms.list(100, "arena", &[]).unwrap()).len(), 64);
    let n = 200;
    let t = Instant::now();
    for k in 0..n {
        rooms.list(200 + k, "arena", &[]).unwrap();
    }
    let list = t.elapsed() / n as u32;
    let t = Instant::now();
    for k in 0..n {
        rooms.count(200 + n + k, "arena", &count).unwrap();
    }
    let counted = t.elapsed() / n as u32;
    println!("a list of 64 Arena rooms: {list:?}; a count of 32 codes: {counted:?}");
    assert!(list.as_millis() < 50, "{list:?}");
}
