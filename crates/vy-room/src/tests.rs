use super::*;
use std::sync::{Arc, Mutex};

/// A room module that says what it was called with. It takes three
/// players. A question's first byte can make it misbehave: 0xF0 never
/// returns, 0xF1 grows its memory without end, 0xF2 answers more bytes
/// than there are, 0xF3 points outside its memory, 0xF4 traps, 0xF5
/// grows its table without end.
const ECHO: &str = r#"(module
  (memory (export "memory") 1)
  (table $t 1 funcref)
  (global $players (mut i32) (i32.const 0))
  (global $leaves (mut i32) (i32.const 0))
  (global $left (mut i32) (i32.const -1))
  (global $seed (mut i64) (i64.const 0))
  (func (export "room_abi") (result i32) (i32.const 1))
  (func (export "room_alloc") (param i32) (result i32)
    (if (result i32) (i32.gt_u (local.get 0) (i32.const 512))
      (then (i32.const 0)) (else (i32.const 1024))))
  (func (export "room_open") (param i64) (global.set $seed (local.get 0)))
  (func (export "room_join") (param i64 i32 i32) (result i32)
    (if (result i32) (i32.ge_u (global.get $players) (i32.const 3))
      (then (i32.const -1))
      (else
        (global.set $players (i32.add (global.get $players) (i32.const 1)))
        (i32.sub (global.get $players) (i32.const 1)))))
  (func (export "room_leave") (param i64 i32)
    (global.set $left (local.get 1))
    (global.set $leaves (i32.add (global.get $leaves) (i32.const 1))))
  (func (export "room_sync") (param $now i64) (param $slot i32) (param $ptr i32) (param $len i32) (result i64)
    (local $cmd i32)
    (if (local.get $len) (then (local.set $cmd (i32.load8_u (local.get $ptr)))))
    (if (i32.eq (local.get $cmd) (i32.const 0xF0)) (then (loop $l (br $l))))
    (if (i32.eq (local.get $cmd) (i32.const 0xF1))
      (then (loop $l (drop (memory.grow (i32.const 64))) (br $l))))
    (if (i32.eq (local.get $cmd) (i32.const 0xF2))
      (then (return (i64.or (i64.shl (i64.const 2048) (i64.const 32)) (i64.const 70000)))))
    (if (i32.eq (local.get $cmd) (i32.const 0xF3))
      (then (return (i64.or (i64.shl (i64.const 65530) (i64.const 32)) (i64.const 16)))))
    (if (i32.eq (local.get $cmd) (i32.const 0xF4)) (then (unreachable)))
    (if (i32.eq (local.get $cmd) (i32.const 0xF5))
      (then (loop $l (drop (table.grow $t (ref.null func) (i32.const 4096))) (br $l))))
    (i64.store (i32.const 2048) (local.get $now))
    (i64.store (i32.const 2056) (global.get $seed))
    (i32.store (i32.const 2064) (local.get $slot))
    (i32.store (i32.const 2068) (global.get $leaves))
    (i32.store (i32.const 2072) (global.get $left))
    (i32.store (i32.const 2076) (local.get $len))
    (i32.store (i32.const 2080) (local.get $cmd))
    (i64.or (i64.shl (i64.const 2048) (i64.const 32)) (i64.const 36))))"#;

fn echo() -> Vec<u8> {
    wat::parse_str(ECHO).unwrap()
}

/// Bytes that count up: the same every run, and every draw different.
fn counting() -> Random {
    let mut n = 0u64;
    Box::new(move |out: &mut [u8]| {
        n += 1;
        for (i, b) in out.iter_mut().enumerate() {
            *b = (n.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (8 * (i % 8))) as u8 ^ i as u8;
        }
    })
}

fn rooms_with(limits: Limits) -> Rooms {
    let mut rooms = Rooms::new(limits, counting()).unwrap();
    rooms.add_module("echo", &echo()).unwrap();
    rooms
}

fn rooms() -> Rooms {
    rooms_with(Limits::default())
}

/// A join body: the code, then what the module is to know.
fn asking(code: &str, payload: &[u8]) -> Vec<u8> {
    let mut body = vec![code.len() as u8];
    body.extend_from_slice(code.as_bytes());
    body.extend_from_slice(payload);
    body
}

/// [`asking`] for a room a page opens for anyone, which may be counted
/// (`LISTED`).
fn listing(code: &str, payload: &[u8]) -> Vec<u8> {
    let mut body = asking(code, payload);
    body[0] |= LISTED;
    body
}

struct Seat {
    ticket: Vec<u8>,
    slot: u8,
    code: String,
}

fn seat(answer: &[u8]) -> Seat {
    let n = answer[TICKET + 1] as usize;
    assert_eq!(answer.len(), TICKET + 2 + n);
    Seat {
        ticket: answer[..TICKET].to_vec(),
        slot: answer[TICKET],
        code: String::from_utf8(answer[TICKET + 2..].to_vec()).unwrap(),
    }
}

fn with(ticket: &[u8], payload: &[u8]) -> Vec<u8> {
    [ticket, payload].concat()
}

/// What the echo module answered.
#[derive(Debug, PartialEq, Eq)]
struct Echo {
    now: i64,
    seed: u64,
    slot: i32,
    leaves: i32,
    left: i32,
    len: i32,
    cmd: i32,
}

fn heard(view: &[u8]) -> Echo {
    let i32_at = |at: usize| i32::from_le_bytes(view[at..at + 4].try_into().unwrap());
    assert_eq!(view.len(), 36);
    Echo {
        now: i64::from_le_bytes(view[..8].try_into().unwrap()),
        seed: u64::from_le_bytes(view[8..16].try_into().unwrap()),
        slot: i32_at(16),
        leaves: i32_at(20),
        left: i32_at(24),
        len: i32_at(28),
        cmd: i32_at(32),
    }
}

#[test]
fn a_module_with_an_import_is_not_a_room_module() {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    let with_import = ECHO.replace(
        "(memory (export \"memory\") 1)",
        "(import \"vy\" \"now_ms\" (func (result i64))) (memory (export \"memory\") 1)",
    );
    let why = rooms
        .add_module("p", &wat::parse_str(with_import).unwrap())
        .unwrap_err();
    assert!(why.0.contains("imports vy.now_ms"), "{why}");
    // Not a function either: a memory or a global from outside is a way in.
    let with_global = ECHO.replace(
        "(memory (export \"memory\") 1)",
        "(import \"env\" \"g\" (global i32)) (memory (export \"memory\") 1)",
    );
    assert!(rooms
        .add_module("p", &wat::parse_str(with_global).unwrap())
        .is_err());
    assert!(!rooms.has("p"));
}

#[test]
fn a_room_module_has_exactly_the_six_functions_and_its_memory() {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    let refused = |rooms: &mut Rooms, wat: String| -> String {
        rooms
            .add_module("p", &wat::parse_str(wat).unwrap())
            .unwrap_err()
            .0
    };
    for (name, _, _) in EXPORTS {
        let without = ECHO.replace(&format!("(export \"{name}\")"), "");
        let why = refused(&mut rooms, without);
        assert!(why.contains(&format!("does not export {name}")), "{why}");
    }
    let why = refused(&mut rooms, ECHO.replace("(export \"memory\")", ""));
    assert!(why.contains("memory"), "{why}");
    let why = refused(
        &mut rooms,
        ECHO.replace(
            "(func (export \"room_open\") (param i64)",
            "(func (export \"room_open\") (param i32)",
        )
        .replace("(global.set $seed (local.get 0))", ""),
    );
    assert!(why.contains("room_open has the wrong type"), "{why}");
    let why = refused(
        &mut rooms,
        ECHO.replace(
            "(func (export \"room_abi\")",
            "(func (export \"extra\")) (func (export \"room_abi\")",
        ),
    );
    assert!(why.contains("exports the function extra"), "{why}");
    let why = refused(
        &mut rooms,
        ECHO.replace(
            "(global $players (mut i32) (i32.const 0))",
            "(global $players (export \"players\") (mut i32) (i32.const 0))",
        ),
    );
    assert!(why.contains("exports players"), "{why}");
    let why = refused(
        &mut rooms,
        ECHO.replace("(result i32) (i32.const 1))", "(result i32) (i32.const 2))"),
    );
    assert!(why.contains("room_abi answers 2"), "{why}");
    assert!(rooms.add_module("p", b"not wasm").is_err());
    assert!(!rooms.has("p"));
    rooms.add_module("p", &echo()).unwrap();
    rooms.add_module("a/b", &echo()).unwrap();
    assert!(rooms.has("p"));
    assert_eq!(rooms.pages(), ["a/b", "p"]);
}

#[test]
fn a_module_larger_than_allowed_or_wanting_more_memory_is_refused() {
    let mut rooms = Rooms::new(
        Limits {
            module_bytes: 100,
            ..Limits::default()
        },
        counting(),
    )
    .unwrap();
    assert!(rooms
        .add_module("p", &echo())
        .unwrap_err()
        .0
        .contains("at most 100"));
    let mut rooms = Rooms::new(
        Limits {
            memory_bytes: 3 * 65536,
            ..Limits::default()
        },
        counting(),
    )
    .unwrap();
    let big = ECHO.replace(
        "(memory (export \"memory\") 1)",
        "(memory (export \"memory\") 4)",
    );
    assert!(rooms
        .add_module("p", &wat::parse_str(big).unwrap())
        .is_err());
    rooms.add_module("p", &echo()).unwrap();
}

#[test]
fn a_start_function_runs_on_a_budget_too() {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    let spinning = ECHO.replace(
        "(func (export \"room_abi\")",
        "(func $spin (loop $l (br $l))) (start $spin) (func (export \"room_abi\")",
    );
    let why = rooms
        .add_module("p", &wat::parse_str(spinning).unwrap())
        .unwrap_err();
    assert!(why.0.contains("fuel"), "{why}");
}

#[test]
fn whoever_asks_for_any_room_gets_the_fullest_with_a_place() {
    let mut rooms = rooms();
    assert_eq!(
        rooms.join(0, "nope", &asking("", b"")),
        Err(Refusal::NoRooms)
    );
    let a = seat(&rooms.join(1_000, "echo", &asking("", b"A")).unwrap());
    assert_eq!(a.slot, 0);
    assert_eq!(a.code.len(), 4);
    assert!(a.code.bytes().all(|c| c.is_ascii_uppercase()));
    let b = seat(&rooms.join(1_500, "echo", &asking("", b"B")).unwrap());
    let c = seat(&rooms.join(1_600, "echo", &asking("", b"C")).unwrap());
    assert_eq!((b.slot, c.slot), (1, 2));
    assert_eq!((&b.code, &c.code), (&a.code, &a.code));
    assert_ne!(a.ticket, b.ticket);
    assert_eq!(
        rooms.census(),
        Census {
            rooms: 1,
            players: 3,
            broken: 0,
            ..rooms.census()
        }
    );
    // The module takes three: the fourth gets a room of its own.
    let d = seat(&rooms.join(1_700, "echo", &asking("", b"D")).unwrap());
    assert_eq!(d.slot, 0);
    assert_ne!(d.code, a.code);
    assert_eq!(rooms.census().rooms, 2);
    // A room's clock starts when it opens, and each room has a seed of its own.
    let in_a = heard(&rooms.sync(2_000, "echo", &with(&a.ticket, b"")).unwrap());
    let in_d = heard(&rooms.sync(2_000, "echo", &with(&d.ticket, b"")).unwrap());
    assert_eq!((in_a.now, in_d.now), (1_000, 300));
    assert_ne!(in_a.seed, in_d.seed);
    assert_eq!((in_a.slot, in_d.slot), (0, 0));
}

#[test]
fn a_code_names_a_room_and_opens_it_when_it_is_not_there() {
    let mut rooms = rooms();
    // Letters and digits only, of any case; eight at most.
    assert_eq!(
        rooms.join(0, "echo", &asking("a b", b"")),
        Err(Refusal::Malformed)
    );
    assert_eq!(
        rooms.join(0, "echo", &asking("ABCDEFGHI", b"")),
        Err(Refusal::Malformed)
    );
    assert_eq!(rooms.join(0, "echo", &[]), Err(Refusal::Malformed));
    assert_eq!(rooms.join(0, "echo", &[5, b'A']), Err(Refusal::Malformed));
    assert_eq!(
        rooms.join(0, "echo", &asking("kväll7", b"")),
        Err(Refusal::Malformed)
    );
    assert_eq!((rooms.census().rooms, rooms.census().players), (0, 0));
    let a = seat(&rooms.join(0, "echo", &asking("fredag7", b"")).unwrap());
    let b = seat(&rooms.join(5, "echo", &asking("FREDAG7", b"")).unwrap());
    assert_eq!((a.code.as_str(), b.code.as_str()), ("FREDAG7", "FREDAG7"));
    assert_eq!((a.slot, b.slot), (0, 1));
    // Whoever asks for any room is not put in one that was asked for by name.
    let c = seat(&rooms.join(6, "echo", &asking("", b"")).unwrap());
    assert_ne!(c.code, "FREDAG7");
    // A named room that is full is full.
    seat(&rooms.join(7, "echo", &asking("fredag7", b"")).unwrap());
    assert_eq!(
        rooms.join(8, "echo", &asking("fredag7", b"")),
        Err(Refusal::Full)
    );
}

#[test]
fn a_ticket_speaks_for_one_player_on_one_page() {
    let mut rooms = rooms();
    rooms.add_module("other", &echo()).unwrap();
    let a = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    let b = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    assert_eq!(
        heard(&rooms.sync(1, "echo", &with(&a.ticket, b"")).unwrap()).slot,
        0
    );
    assert_eq!(
        heard(&rooms.sync(1, "echo", &with(&b.ticket, b"")).unwrap()).slot,
        1
    );
    let mut forged = a.ticket.clone();
    forged[3] ^= 1;
    assert_eq!(
        rooms.sync(1, "echo", &with(&forged, b"")),
        Err(Refusal::Gone)
    );
    assert_eq!(
        rooms.sync(1, "other", &with(&a.ticket, b"")),
        Err(Refusal::Gone)
    );
    assert_eq!(
        rooms.sync(1, "nope", &with(&a.ticket, b"")),
        Err(Refusal::NoRooms)
    );
    assert_eq!(
        rooms.sync(1, "echo", &a.ticket[..15]),
        Err(Refusal::Malformed)
    );
    assert_eq!(
        rooms.leave(1, "echo", &a.ticket[..15]),
        Err(Refusal::Malformed)
    );
    assert_eq!(rooms.leave(1, "other", &a.ticket), Err(Refusal::Gone));
    // What the page says reaches the module, up to the limit.
    let said = heard(&rooms.sync(2, "echo", &with(&a.ticket, &[7, 8, 9])).unwrap());
    assert_eq!((said.len, said.cmd), (3, 7));
    let long = vec![1u8; rooms.limits().ask_bytes + 1];
    assert_eq!(
        rooms.sync(2, "echo", &with(&a.ticket, &long)),
        Err(Refusal::Malformed)
    );
}

#[test]
fn a_question_longer_than_the_module_takes_is_refused_and_the_room_stands() {
    // The server would take 1 024 bytes; the module takes 512. What is in
    // between is a no to whoever sent it, with or without a ticket, and
    // nothing to anyone else: a room is not closed by what a player sends.
    let mut rooms = rooms_with(Limits {
        ask_bytes: 1024,
        ..Limits::default()
    });
    let a = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    let b = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    for len in [513, 600, 1024] {
        let long = vec![1u8; len];
        assert_eq!(
            rooms.sync(3, "echo", &with(&a.ticket, &long)),
            Err(Refusal::Malformed),
            "{len} bytes with a ticket"
        );
        // Into the room the others are in, and into one that would be new.
        for code in ["", "new"] {
            assert_eq!(
                rooms.join(3, "echo", &asking(code, &long)),
                Err(Refusal::Malformed),
                "{len} bytes to come in to {code:?}"
            );
        }
    }
    assert_eq!(
        heard(
            &rooms
                .sync(4, "echo", &with(&a.ticket, &[1u8; 512]))
                .unwrap()
        )
        .len,
        512
    );
    assert_eq!(
        heard(&rooms.sync(4, "echo", &with(&b.ticket, b"")).unwrap()).slot,
        1
    );
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (1, 2, 0));
    // By default the server takes no more than half a kilobyte.
    assert_eq!(Limits::default().ask_bytes, 512);
}

#[test]
fn leaving_tells_the_module_and_the_last_to_leave_closes_the_room() {
    let mut rooms = rooms();
    let a = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    let b = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    assert_eq!(rooms.leave(40, "echo", &a.ticket), Ok(()));
    let after = heard(&rooms.sync(50, "echo", &with(&b.ticket, b"")).unwrap());
    assert_eq!((after.leaves, after.left), (1, 0));
    assert_eq!(
        rooms.sync(60, "echo", &with(&a.ticket, b"")),
        Err(Refusal::Gone)
    );
    assert_eq!(rooms.leave(60, "echo", &a.ticket), Err(Refusal::Gone));
    assert_eq!(rooms.census().players, 1);
    assert_eq!(rooms.leave(70, "echo", &b.ticket), Ok(()));
    assert_eq!((rooms.census().rooms, rooms.census().players), (0, 0));
}

#[test]
fn a_player_that_stops_asking_has_left_and_an_empty_room_is_closed() {
    let mut rooms = rooms();
    let idle = rooms.limits().idle_ms;
    let a = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    let b = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    // b keeps asking, a does not.
    let mut now = 0;
    while now <= idle {
        now += 1_000;
        let heard = heard(&rooms.sync(now, "echo", &with(&b.ticket, b"")).unwrap());
        // At the first request after its time is up, the module is told.
        assert_eq!(heard.leaves, i32::from(now > idle), "at {now}");
    }
    assert_eq!(
        rooms.sync(now, "echo", &with(&a.ticket, b"")),
        Err(Refusal::Gone)
    );
    assert_eq!(rooms.census().players, 1);
    // Nobody asks about this room any more: somebody else's request, to
    // another page even, sweeps it away.
    rooms.add_module("other", &echo()).unwrap();
    let later = now + idle + 1;
    seat(&rooms.join(later, "other", &asking("", b"")).unwrap());
    assert_eq!(
        rooms.census(),
        Census {
            rooms: 1,
            players: 1,
            broken: 0,
            ..rooms.census()
        }
    );
    assert_eq!(
        rooms.sync(later, "echo", &with(&b.ticket, b"")),
        Err(Refusal::Gone)
    );
}

#[test]
fn a_room_is_closed_when_it_is_too_old() {
    let mut rooms = rooms_with(Limits {
        age_ms: 60_000,
        ..Limits::default()
    });
    let a = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    let mut now = 0;
    while now < 60_000 {
        now += 5_000;
        assert!(rooms.sync(now, "echo", &with(&a.ticket, b"")).is_ok());
    }
    assert_eq!(
        rooms.sync(now + 1_000, "echo", &with(&a.ticket, b"")),
        Err(Refusal::Gone)
    );
    assert_eq!((rooms.census().rooms, rooms.census().players), (0, 0));
}

#[test]
fn a_player_may_ask_only_so_often() {
    let mut rooms = rooms_with(Limits {
        asks_per_second: 50,
        ..Limits::default()
    });
    let a = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    let b = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    // A second's worth at once, and then no more.
    for _ in 0..50 {
        assert!(rooms.sync(0, "echo", &with(&a.ticket, b"")).is_ok());
    }
    assert_eq!(
        rooms.sync(0, "echo", &with(&a.ticket, b"")),
        Err(Refusal::TooOften)
    );
    // One player's hurry is not another's.
    assert!(rooms.sync(0, "echo", &with(&b.ticket, b"")).is_ok());
    // 20 ms earn one request at 50 a second.
    assert_eq!(
        rooms.sync(19, "echo", &with(&a.ticket, b"")),
        Err(Refusal::TooOften)
    );
    assert!(rooms.sync(20, "echo", &with(&a.ticket, b"")).is_ok());
    assert_eq!(
        rooms.sync(20, "echo", &with(&a.ticket, b"")),
        Err(Refusal::TooOften)
    );
    // A pause never saves up more than a second's worth.
    for _ in 0..50 {
        assert!(rooms.sync(9_000, "echo", &with(&a.ticket, b"")).is_ok());
    }
    assert_eq!(
        rooms.sync(9_000, "echo", &with(&a.ticket, b"")),
        Err(Refusal::TooOften)
    );
    // A refused request is not asking: it does not keep the player in.
    let mut rooms = rooms_with(Limits {
        asks_per_second: 1,
        ..Limits::default()
    });
    let a = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    assert!(rooms.sync(0, "echo", &with(&a.ticket, b"")).is_ok());
    for now in (100..=10_500).step_by(100) {
        let _ = rooms.sync(now, "echo", &with(&a.ticket, b""));
    }
    assert_eq!(
        rooms.census().players,
        1,
        "one request a second is let through"
    );
}

#[test]
fn a_module_that_misbehaves_loses_its_room_and_nothing_else() {
    for (cmd, word) in [
        (0xF0u8, "fuel"),
        (0xF1, "room_sync"),
        (0xF2, "70000 bytes"),
        (0xF3, "outside the memory"),
        (0xF4, "room_sync"),
        (0xF5, "room_sync"),
    ] {
        let mut rooms = rooms_with(Limits {
            fuel: 5_000_000,
            ..Limits::default()
        });
        let a = seat(&rooms.join(0, "echo", &asking("bad", b"")).unwrap());
        let b = seat(&rooms.join(0, "echo", &asking("bad", b"")).unwrap());
        let c = seat(&rooms.join(0, "echo", &asking("good", b"")).unwrap());
        match rooms.sync(1, "echo", &with(&a.ticket, &[cmd])) {
            Err(Refusal::Broken(why)) => assert!(why.contains(word), "{cmd:#x}: {why}"),
            other => panic!("{cmd:#x}: {other:?}"),
        }
        // The room is gone with everyone in it; the other room is as it was.
        assert_eq!(
            rooms.sync(2, "echo", &with(&a.ticket, b"")),
            Err(Refusal::Gone)
        );
        assert_eq!(
            rooms.sync(2, "echo", &with(&b.ticket, b"")),
            Err(Refusal::Gone)
        );
        assert_eq!(
            heard(&rooms.sync(2, "echo", &with(&c.ticket, b"")).unwrap()).slot,
            0
        );
        assert_eq!(
            rooms.census(),
            Census {
                rooms: 1,
                players: 1,
                broken: 1,
                ..rooms.census()
            }
        );
        // And the page can open a new room at once.
        assert!(rooms.join(3, "echo", &asking("bad", b"")).is_ok());
    }
}

#[test]
fn a_module_that_gives_a_place_twice_or_none_that_fits_loses_its_room() {
    let with_place = |place: &str| {
        let wat = ECHO.replace("(i32.sub (global.get $players) (i32.const 1))", place);
        let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
        rooms
            .add_module("p", &wat::parse_str(wat).unwrap())
            .unwrap();
        rooms
    };
    // The same place for everyone: the second to come in is refused, and
    // the first loses its room with it.
    let mut rooms = with_place("(i32.const 0)");
    let a = seat(&rooms.join(0, "p", &asking("x", b"")).unwrap());
    assert!(matches!(
        rooms.join(0, "p", &asking("x", b"")),
        Err(Refusal::Broken(_))
    ));
    assert_eq!(
        rooms.sync(1, "p", &with(&a.ticket, b"")),
        Err(Refusal::Gone)
    );
    assert_eq!(
        rooms.census(),
        Census {
            rooms: 0,
            players: 0,
            broken: 1,
            ..rooms.census()
        }
    );
    // A place no answer can carry.
    let mut rooms = with_place("(i32.const 300)");
    match rooms.join(0, "p", &asking("x", b"")) {
        Err(Refusal::Broken(why)) => assert!(why.contains("300"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(rooms.census().rooms, 0);
}

#[test]
fn a_server_has_only_so_many_rooms_and_a_room_only_so_many_players() {
    let mut rooms = rooms_with(Limits {
        rooms: 3,
        players: 2,
        ..Limits::default()
    });
    // Two to a room here, though the module would take three.
    let a = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    let b = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    let c = seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    assert_eq!((&a.code, c.slot), (&b.code, 0));
    assert_ne!(a.code, c.code);
    seat(&rooms.join(0, "echo", &asking("third", b"")).unwrap());
    assert_eq!(rooms.census().rooms, 3);
    assert_eq!(
        rooms.join(0, "echo", &asking("fourth", b"")),
        Err(Refusal::Full)
    );
    // The one with a place still takes a player, and then all is full.
    seat(&rooms.join(0, "echo", &asking("", b"")).unwrap());
    assert_eq!(rooms.join(0, "echo", &asking("", b"")), Err(Refusal::Full));
}

#[test]
fn the_same_requests_give_the_same_answers() {
    let log: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
    let run = |log: &Arc<Mutex<Vec<Vec<u8>>>>| {
        let mut rooms = rooms();
        let said = |r: Result<Vec<u8>, Refusal>| log.lock().unwrap().push(r.unwrap());
        let a = rooms.join(10, "echo", &asking("", b"A")).unwrap();
        let b = rooms.join(20, "echo", &asking("", b"B")).unwrap();
        said(Ok(a.clone()));
        said(Ok(b.clone()));
        for now in [30u64, 31, 500, 9_000] {
            said(rooms.sync(now, "echo", &with(&a[..TICKET], &[(now % 7) as u8])));
            said(rooms.sync(now, "echo", &with(&b[..TICKET], b"")));
        }
    };
    run(&log);
    let first = std::mem::take(&mut *log.lock().unwrap());
    run(&log);
    assert_eq!(first, *log.lock().unwrap());
    assert_eq!(first.len(), 10);
}

#[test]
fn every_refusal_has_a_status() {
    for (refusal, status) in [
        (Refusal::NoRooms, 404),
        (Refusal::Malformed, 400),
        (Refusal::Gone, 410),
        (Refusal::Full, 503),
        (Refusal::TooOften, 429),
        (Refusal::Broken("x".into()), 500),
    ] {
        assert_eq!(refusal.status(), status);
        assert!(!refusal.to_string().is_empty());
    }
}

#[test]
fn a_room_nobody_asks_about_is_let_go_without_a_call_into_its_module() {
    // A module that counts on being told when its players leave: here it
    // traps when it is, so a call would show as a room that failed.
    let traps_on_leave = ECHO.replace(
        "(global.set $left (local.get 1))",
        "(unreachable) (global.set $left (local.get 1))",
    );
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms
        .add_module("p", &wat::parse_str(traps_on_leave).unwrap())
        .unwrap();
    rooms.add_module("other", &echo()).unwrap();
    let idle = rooms.limits().idle_ms;
    seat(&rooms.join(0, "p", &asking("", b"")).unwrap());
    seat(&rooms.join(0, "p", &asking("", b"")).unwrap());
    // Two minutes later somebody asks about another page.
    seat(&rooms.join(120_000, "other", &asking("", b"")).unwrap());
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (1, 1, 0));
    // The same for a room that has had its time, whoever is still asking.
    let mut rooms = Rooms::new(
        Limits {
            age_ms: 30_000,
            ..Limits::default()
        },
        counting(),
    )
    .unwrap();
    rooms
        .add_module(
            "p",
            &wat::parse_str(ECHO.replace("(global.set $left (local.get 1))", "(unreachable)"))
                .unwrap(),
        )
        .unwrap();
    let a = seat(&rooms.join(0, "p", &asking("", b"")).unwrap());
    let mut now = 0;
    while now <= 30_000 {
        now += idle / 2;
        let _ = rooms.sync(now, "p", &with(&a.ticket, b""));
    }
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (0, 0, 0));
}

#[test]
fn whoever_asks_for_any_room_is_not_stopped_by_one_that_fails() {
    // A module that fails when its second player comes in.
    let fails = ECHO.replace(
        "(func (export \"room_join\") (param i64 i32 i32) (result i32)",
        "(func (export \"room_join\") (param i64 i32 i32) (result i32)
           (if (i32.eq (global.get $players) (i32.const 1)) (then (unreachable)))",
    );
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms
        .add_module("p", &wat::parse_str(fails).unwrap())
        .unwrap();
    let a = seat(&rooms.join(0, "p", &asking("", b"")).unwrap());
    // The second is put in a room of its own: the first room failed
    // taking it and is closed, with the first player in it.
    let b = seat(&rooms.join(1, "p", &asking("", b"")).unwrap());
    assert_eq!(b.slot, 0);
    assert_ne!(b.code, a.code);
    assert_eq!(
        rooms.sync(2, "p", &with(&a.ticket, b"")),
        Err(Refusal::Gone)
    );
    assert_eq!(
        heard(&rooms.sync(2, "p", &with(&b.ticket, b"")).unwrap()).slot,
        0
    );
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (1, 1, 1));
    // Nobody was told that the first room failed, so whoever runs the
    // server is: once, with the page and the reason.
    let failures = rooms.take_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].0, "p");
    assert!(failures[0].1.contains("room_join"), "{failures:?}");
    assert!(rooms.take_failures().is_empty());
    // By name there is no next room to try: the failure is said.
    seat(&rooms.join(3, "p", &asking("named", b"")).unwrap());
    assert!(matches!(
        rooms.join(4, "p", &asking("named", b"")),
        Err(Refusal::Broken(_))
    ));
}

/// A count tells how many play in each room one names, and nothing of
/// any other: no room is seen that is not named.
#[test]
fn a_count_tells_how_many_play_in_the_rooms_one_names() {
    let mut rooms = rooms();
    let count = |codes: &[&str]| {
        let mut body = vec![codes.len() as u8];
        for c in codes {
            body.push(c.len() as u8);
            body.extend_from_slice(c.as_bytes());
        }
        body
    };
    seat(&rooms.join(0, "echo", &listing("UT1", b"")).unwrap());
    // The second need not say so: the first opened the room.
    seat(&rooms.join(1, "echo", &asking("UT1", b"")).unwrap());
    seat(&rooms.join(2, "echo", &asking("HEMLIG", b"")).unwrap());
    // One of one's own is not told of, even to one who names it, nor is
    // one made counted later by another who says it may be.
    seat(&rooms.join(2, "echo", &listing("HEMLIG", b"")).unwrap());
    assert_eq!(
        rooms.count(3, "echo", &count(&["UT1", "ut2", "ZON1", "HEMLIG"])),
        Ok(vec![2, 0, 0, 0])
    );
    assert_eq!(rooms.count(3, "echo", &count(&[])), Ok(vec![]));
    // Malformed: an empty code, a short body, bytes left over, too many.
    assert_eq!(
        rooms.count(3, "echo", &count(&[""])),
        Err(Refusal::Malformed)
    );
    assert_eq!(
        rooms.count(3, "echo", &[1, 5, b'U']),
        Err(Refusal::Malformed)
    );
    assert_eq!(rooms.count(3, "echo", &[0, 1]), Err(Refusal::Malformed));
    let many: Vec<String> = (0..=MAX_COUNT).map(|k| format!("R{k}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(
        rooms.count(3, "echo", &count(&many)),
        Err(Refusal::Malformed)
    );
    assert_eq!(
        rooms.count(3, "nope", &count(&["UT1"])),
        Err(Refusal::NoRooms)
    );
}

// granskning 0064

/// A count's body: how many codes, and each code with its length.
fn counting_of(codes: &[String]) -> Vec<u8> {
    let mut body = vec![codes.len() as u8];
    for c in codes {
        body.push(c.len() as u8);
        body.extend_from_slice(c.as_bytes());
    }
    body
}

/// Finding 1. A room of one's own is not told of by `count`, not even to
/// one who names every code a page makes: Arena's page makes four
/// letters of 22 (`a_code`), and its example is KATT. On the branch the
/// first count that names KATT says that one plays there; naming every
/// code of four such letters, 32 to a count, finds the room in at most
/// 7 321 counts, without a room opened or anyone told.
#[test]
fn review_0064_a_count_does_not_find_a_room_of_one_s_own() {
    let mut rooms = rooms();
    // A room of one's own behind a code, as Arena's page asks for one.
    seat(&rooms.join(0, "echo", &asking("KATT", b"")).unwrap());
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPRSTUVXYZ";
    let all: Vec<String> = (0..LETTERS.len().pow(4))
        .map(|mut k| {
            (0..4)
                .map(|_| {
                    let c = LETTERS[k % LETTERS.len()] as char;
                    k /= LETTERS.len();
                    c
                })
                .collect()
        })
        .collect();
    let mut found = Vec::new();
    for (k, codes) in all.chunks(MAX_COUNT).enumerate() {
        // A count a millisecond: the whole is over well within the time
        // a quiet player stays.
        let now = 1 + k as u64;
        if let Ok(answer) = rooms.count(now, "echo", &counting_of(codes)) {
            for (code, &n) in codes.iter().zip(&answer) {
                if n > 0 {
                    found.push((code.clone(), k + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "found by naming every code (the code, and after how many counts): {found:?}"
    );
}

/// What `count` tells holds (green): only players who are there, of the
/// page asked about, are counted, and counting keeps nobody in.
#[test]
fn review_0064_a_count_tells_only_of_those_who_are_there_and_keeps_nobody() {
    let mut rooms = rooms();
    rooms.add_module("other", &echo()).unwrap();
    let code = |c: &str| vec![c.to_string()];
    // (Open rooms, which may be counted: after the review only those
    // are, granskning 0064, fynd 1.)
    let ada = seat(&rooms.join(0, "echo", &listing("UT1", b"")).unwrap());
    let bo = seat(&rooms.join(0, "echo", &listing("UT1", b"")).unwrap());
    seat(&rooms.join(0, "other", &listing("UT1", b"")).unwrap());
    // Another page's room under the same code is not this page's.
    assert_eq!(
        rooms.count(10, "echo", &counting_of(&code("UT1"))),
        Ok(vec![2])
    );
    // Lower case is the same code; a code too long or not of letters and
    // digits refuses the whole count.
    assert_eq!(
        rooms.count(10, "echo", &counting_of(&code("ut1"))),
        Ok(vec![2])
    );
    for bad in ["UT-1", "ABCDEFGHI"] {
        assert_eq!(
            rooms.count(10, "echo", &counting_of(&code(bad))),
            Err(Refusal::Malformed),
            "{bad}"
        );
    }
    // Ada asks; Bo is quiet past the idle time and is not counted.
    for now in (1_000..=12_000).step_by(1_000) {
        rooms.sync(now, "echo", &with(&ada.ticket, b"")).unwrap();
        assert!(rooms.count(now, "echo", &counting_of(&code("UT1"))).is_ok());
    }
    assert_eq!(
        rooms.count(12_500, "echo", &counting_of(&code("UT1"))),
        Ok(vec![1])
    );
    assert_eq!(
        rooms.sync(12_500, "echo", &with(&bo.ticket, b"")),
        Err(Refusal::Gone)
    );
    // Counted every second, the room is let go once Ada is quiet too:
    // a count is no sign of life.
    for now in (13_000..=24_000).step_by(1_000) {
        let _ = rooms.count(now, "echo", &counting_of(&code("UT1")));
    }
    assert_eq!(
        rooms.count(24_500, "echo", &counting_of(&code("UT1"))),
        Ok(vec![0])
    );
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (0, 0, 0));
}

/// The echo module with `room_info`: it says the room's seed and how many
/// joined, in 9 bytes; with `n` bytes asked instead, that many.
fn echo_with_info(n: i64) -> Vec<u8> {
    let info = format!(
        r#"(func (export "room_info") (param i64) (result i64)
    (i64.store (i32.const 3072) (global.get $seed))
    (i32.store8 (i32.const 3080) (global.get $players))
    (i64.or (i64.shl (i64.const 3072) (i64.const 32)) (i64.const {n})))
  (func (export "room_abi")"#
    );
    wat::parse_str(ECHO.replace(r#"(func (export "room_abi")"#, &info)).unwrap()
}

/// What a list says: each room's code, players and what its module said.
fn listed(answer: &[u8]) -> Vec<(String, u8, Vec<u8>)> {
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
    assert_eq!(at, answer.len());
    out
}

/// A list tells of the rooms a count tells of (those a page opens for
/// anyone, and those given to whoever asks for any), never of one of
/// one's own, with how many play in each and what its module says of it;
/// a module without `room_info` says nothing. Its body is empty.
#[test]
fn a_list_tells_of_the_rooms_for_anyone_and_what_their_modules_say() {
    let mut rooms = rooms();
    rooms.add_module("said", &echo_with_info(9)).unwrap();
    seat(&rooms.join(0, "said", &listing("UT1", b"")).unwrap());
    seat(&rooms.join(1, "said", &asking("UT1", b"")).unwrap());
    seat(&rooms.join(1, "said", &asking("HEMLIG", b"")).unwrap());
    seat(&rooms.join(1, "said", &asking("", b"")).unwrap());
    seat(&rooms.join(1, "echo", &listing("UT1", b"")).unwrap());
    let list = listed(&rooms.list(2, "said", &[]).unwrap());
    assert_eq!(list.len(), 2, "{list:?}");
    let ut1 = list.iter().find(|r| r.0 == "UT1").unwrap();
    assert_eq!((ut1.1, ut1.2.len(), ut1.2[8]), (2, 9, 2));
    assert!(list.iter().all(|r| r.0 != "HEMLIG"));
    assert_eq!(
        listed(&rooms.list(2, "echo", &[]).unwrap()),
        vec![(String::from("UT1"), 1, vec![])]
    );
    assert_eq!(rooms.list(2, "said", &[0]), Err(Refusal::Malformed));
    assert_eq!(rooms.list(2, "nope", &[]), Err(Refusal::NoRooms));
}

/// A module that says more of a room than a list takes has its room
/// closed, as one that fails any call; and `room_info` of another type
/// is no room module's.
#[test]
fn a_room_whose_module_says_too_much_in_a_list_is_closed() {
    let mut rooms = rooms();
    rooms
        .add_module("much", &echo_with_info(MAX_INFO as i64 + 1))
        .unwrap();
    seat(&rooms.join(0, "much", &listing("UT1", b"")).unwrap());
    assert_eq!(listed(&rooms.list(1, "much", &[]).unwrap()), vec![]);
    assert_eq!(rooms.census().rooms, 0);
    let wrong = ECHO.replace(
        r#"(func (export "room_abi")"#,
        r#"(func (export "room_info") (param i32) (result i64) (i64.const 0)) (func (export "room_abi")"#,
    );
    let why = rooms
        .add_module("p", &wat::parse_str(wrong).unwrap())
        .unwrap_err();
    assert!(
        format!("{why:?}").contains("room_info has the wrong type"),
        "{why:?}"
    );
}

/// The echo module with `room_who`: `room_sync` answers what it was last
/// told instead: the place, how many bytes, and the bytes.
fn echo_with_who() -> Vec<u8> {
    let who = r#"(global $told (mut i32) (i32.const 0))
  (func (export "room_who") (param $now i64) (param $slot i32) (param $ptr i32) (param $len i32)
    (if (i32.eq (i32.load8_u offset=16 (local.get $ptr)) (i32.const 33)) (then (unreachable)))
    (i32.store8 (i32.const 3072) (local.get $slot))
    (memory.copy (i32.const 3073) (local.get $ptr) (local.get $len))
    (global.set $told (i32.add (local.get $len) (i32.const 1))))
  (func (export "room_abi")"#;
    let told = r#"(local $cmd i32)
    (if (global.get $told) (then
      (return (i64.or (i64.shl (i64.const 3072) (i64.const 32)) (i64.extend_i32_u (global.get $told))))))"#;
    let wat = ECHO
        .replace(r#"(func (export "room_abi")"#, who)
        .replace("(local $cmd i32)", told);
    wat::parse_str(wat).unwrap()
}

/// A module that asks who a player is is told once, by the server; one
/// that does not is never told, and nobody without a place is anybody.
#[test]
fn a_room_is_told_who_a_player_is_once() {
    let mut rooms = rooms();
    rooms.add_module("named", &echo_with_who()).unwrap();
    let ada = [7u8; UID];
    let first = rooms.join(0, "named", &[0]).unwrap();
    let second = rooms.join(0, "named", &[0]).unwrap();
    let (one, two) = (&first[..TICKET], &second[..TICKET]);
    assert_eq!(rooms.may_name(1, "named", two), Ok(()));
    assert_eq!(rooms.who(1, "named", two, &ada, "ada"), Ok(()));
    let told = rooms.sync(2, "named", one).unwrap();
    assert_eq!(told, [&[1u8][..], &ada, b"ada"].concat());
    // Once a place, whoever it is said to be.
    assert_eq!(rooms.may_name(3, "named", two), Err(Refusal::Malformed));
    assert_eq!(
        rooms.who(3, "named", two, &[8; UID], "eva"),
        Err(Refusal::Malformed)
    );
    assert_eq!(rooms.sync(4, "named", one).unwrap(), told);
    // Nobody's ticket, one that has left, and another page's.
    assert_eq!(
        rooms.who(5, "named", &[9; TICKET], &ada, "ada"),
        Err(Refusal::Gone)
    );
    let echo = rooms.join(5, "echo", &[0]).unwrap();
    assert_eq!(
        rooms.who(5, "named", &echo[..TICKET], &ada, "ada"),
        Err(Refusal::Gone)
    );
    assert_eq!(
        rooms.who(5, "echo", &echo[..TICKET], &ada, "ada"),
        Err(Refusal::NoNames)
    );
    assert_eq!(
        rooms.who(5, "nowhere", one, &ada, "ada"),
        Err(Refusal::NoRooms)
    );
    rooms.leave(6, "named", two).unwrap();
    assert_eq!(rooms.who(7, "named", two, &ada, "ada"), Err(Refusal::Gone));
    // A module that falls over closes its room and no other.
    assert!(matches!(
        rooms.who(8, "named", one, &ada, "!"),
        Err(Refusal::Broken(_))
    ));
    assert_eq!(rooms.sync(9, "named", one), Err(Refusal::Gone));
    assert!(rooms.sync(9, "echo", &echo[..TICKET]).is_ok());
    // The export has its type or the module is none.
    let wrong = ECHO.replace(
        r#"(func (export "room_abi")"#,
        r#"(func (export "room_who") (param i64)) (func (export "room_abi")"#,
    );
    let no = rooms.add_module("wrong", &wat::parse_str(wrong).unwrap());
    assert!(no.unwrap_err().0.contains("room_who has the wrong type"));
}
