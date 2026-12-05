//! Arena's room module, run by the host, held against Arena's rules run
//! here: the same calls give the same bytes.
//!
//! The module is `target/rooms/arena.wasm`, as `tools/build_modules.sh`
//! builds it.

use arena_rules::{wire, Input, State};
use std::path::PathBuf;
use vy_room::{Limits, Random, Rooms, TICKET};

fn module() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/rooms/arena.wasm");
    std::fs::read(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run tools/build_modules.sh)", path.display()))
}

/// Bytes that count up: the same every run.
fn counting() -> Random {
    let mut n = 0u64;
    Box::new(move |out: &mut [u8]| {
        n += 1;
        for (i, b) in out.iter_mut().enumerate() {
            *b = (n.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (8 * (i % 8))) as u8 ^ i as u8;
        }
    })
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
    fn within(&mut self, most: i16) -> i16 {
        self.below(2 * most as u64 + 1) as i16 - most
    }
}

fn join_body(name: &[u8]) -> Vec<u8> {
    [&[0u8][..], name].concat()
}

#[test]
fn arena_s_room_module_is_a_room_module() {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    assert!(rooms.has("arena"));
}

#[test]
fn the_module_on_a_server_and_the_rules_at_home_give_the_same_bytes() {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();

    // The room draws a code, then its seed, then a ticket for each player.
    let mut twin = counting();
    twin(&mut [0u8; 4]);
    let mut seed = [0u8; 8];
    twin(&mut seed);
    let mut home = State::new();
    home.open(u64::from_le_bytes(seed));

    // The server's clock is at an hour when the room opens; the room's
    // own starts then.
    let opened = 3_600_000u64;
    let mut tickets: Vec<Vec<u8>> = Vec::new();
    for (k, name) in [&b"Ada"[..], b"Bo"].into_iter().enumerate() {
        let now = opened + 400 * k as u64;
        let answer = rooms.join(now, "arena", &join_body(name)).unwrap();
        home.advance((now - opened) as i64);
        assert_eq!(home.join(name), Some(k));
        assert_eq!(answer[TICKET], k as u8);
        tickets.push(answer[..TICKET].to_vec());
    }

    let mut dice = Dice(7);
    let mut have = [0u32; 2];
    let mut seq = 0u16;
    let mut now = opened + 400;
    let mut world = wire::World::new();
    let (mut fresh, mut kept, mut hits, mut rounds) = (0u32, 0u32, 0u32, 0u32);
    let mut seen_haps = 0u32;
    // Four minutes of two players and five bots, asked every few ms.
    while now < opened + 240_000 {
        now += 3 + dice.below(40);
        let who = dice.below(2) as usize;
        let mut inputs: Vec<Input> = Vec::new();
        if now < opened + 2_000 && dice.below(4) == 0 {
            inputs.push(Input::AddBot);
        }
        for _ in 0..dice.below(3) {
            inputs.push(match dice.below(6) {
                0 | 1 => {
                    seq = seq.wrapping_add(1);
                    Input::Move {
                        seq,
                        d: (dice.within(2), dice.within(2)),
                    }
                }
                2 => Input::Aim(dice.within(300), dice.within(300)),
                _ => Input::Trigger {
                    on: dice.below(3) != 0,
                    aim: (dice.within(300), dice.within(300)),
                },
            });
        }
        // Now and then a page has lost its world and asks for all of it.
        let asked = if dice.below(50) == 0 { 0 } else { have[who] };
        let mut ask = [0u8; wire::MAX_ASK];
        let n = wire::write_ask(asked, &inputs, &mut ask);
        let body = [&tickets[who][..], &ask[..n]].concat();
        let answer = rooms.sync(now, "arena", &body).unwrap();

        home.advance((now - opened) as i64);
        for input in &inputs {
            home.input(who, *input);
        }
        let mut expected = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&home, who as u8, asked, &mut expected);
        assert_eq!(answer, &expected[..m], "at {now} for {who}");

        let head = wire::read_view(&answer, &mut world).unwrap();
        have[who] = head.rev;
        fresh += u32::from(head.fresh);
        kept += u32::from(!head.fresh);
        for h in &world.haps[..world.n_haps] {
            if h.seq >= seen_haps {
                seen_haps = h.seq + 1;
                hits += u32::from(h.kind == arena_rules::hap::HIT);
                rounds += u32::from(h.kind == arena_rules::hap::ROUND);
            }
        }
    }
    // It was a game, not an empty room: rounds were played and shots hit,
    // and both kinds of answer were given.
    assert!(rounds >= 2, "{rounds} rounds");
    assert!(hits >= 10, "{hits} hits");
    assert!(fresh > 1_000 && kept > 10, "{fresh} fresh, {kept} kept");

    // What the dearest call cost, against what a call may cost.
    let census = rooms.census();
    assert_eq!(census.broken, 0);
    assert!(
        census.peak_fuel < Limits::default().fuel / 20,
        "the dearest call used {} of {}",
        census.peak_fuel,
        Limits::default().fuel
    );
    println!("the dearest call: {} fuel", census.peak_fuel);
}

/// One player and nine bots; the player's page asks every `gap` ms and
/// no oftener, `calls` times. What the dearest call cost, and when.
fn caught_up(gap: u64, limits: Limits, calls: u64) -> (u64, u64) {
    let mut rooms = Rooms::new(limits, counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let answer = rooms.join(0, "arena", &join_body(b"Ada")).unwrap();
    let ticket = &answer[..TICKET];
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask(0, &[Input::AddBot; 9], &mut ask);
    rooms
        .sync(10, "arena", &[ticket, &ask[..n]].concat())
        .unwrap();
    let n = wire::write_ask(0, &[], &mut ask);
    let (mut dearest, mut when) = (0, 0);
    for call in 1..=calls {
        let before = rooms.census().peak_fuel;
        let answer = rooms
            .sync(call * gap, "arena", &[ticket, &ask[..n]].concat())
            .unwrap();
        let mut world = wire::World::new();
        let head = wire::read_view(&answer, &mut world).unwrap();
        assert_eq!(head.now, (call * gap) as i64);
        assert_eq!(world.n_fig, 10);
        // The peak is the dearest call so far: it moves when this call
        // was dearer than every one before it.
        let peak = rooms.census().peak_fuel;
        if peak > before && call > 1 {
            (dearest, when) = (peak, call * gap);
        }
    }
    assert_eq!(rooms.census().broken, 0);
    (dearest.max(rooms.census().peak_fuel), when)
}

#[test]
fn the_longest_a_page_can_stay_away_is_caught_up_well_within_a_call_s_budget() {
    // A room is never more behind than `idle_ms`: a player that has not
    // asked for that long has left, and a room whose players have all
    // gone quiet is let go without a call. A full room of bots at it all
    // the while is the most there is to catch up, and here it is caught
    // up that much at a time through ten minutes of matches.
    let limits = Limits::default();
    let (spent, when) = caught_up(limits.idle_ms, limits, 60);
    println!(
        "{} ms at once: at most {spent} fuel, at {when} ms",
        limits.idle_ms
    );
    assert!(spent < limits.fuel / 3, "{spent} of {}", limits.fuel);
}

#[test]
fn nothing_a_player_sends_closes_an_arena_room() {
    // The server takes more than Arena's module does (512 bytes against
    // 256). What is in between, in a name or in a question, with a ticket
    // or without, is refused to whoever sent it; the room and the others
    // in it are as they were (granskning 0047, fynd 2).
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let ada = rooms.join(0, "arena", &join_body(b"Ada")).unwrap();
    let bo = rooms.join(0, "arena", &join_body(b"Bo")).unwrap();
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask(0, &[], &mut ask);
    let question = [&ada[..TICKET], &ask[..n]].concat();
    let before = rooms.sync(100, "arena", &question).unwrap();
    for len in [257usize, 300, 512] {
        let long = vec![b'x'; len];
        assert_eq!(
            rooms.join(200, "arena", &join_body(&long)),
            Err(vy_room::Refusal::Malformed),
            "a name of {len} bytes"
        );
        assert_eq!(
            rooms.sync(200, "arena", &[&bo[..TICKET], &long[..]].concat()),
            Err(vy_room::Refusal::Malformed),
            "a question of {len} bytes"
        );
    }
    // The longest the module takes is taken.
    assert!(rooms
        .sync(
            300,
            "arena",
            &[&bo[..TICKET], &[0u8; wire::MAX_ASK][..]].concat()
        )
        .is_ok());
    let after = rooms.sync(400, "arena", &question).unwrap();
    let (mut then, mut now) = (wire::World::new(), wire::World::new());
    wire::read_view(&before, &mut then).unwrap();
    wire::read_view(&after, &mut now).unwrap();
    assert_eq!((then.n_fig, now.n_fig), (2, 2));
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (1, 2, 0));
}

#[test]
fn an_arena_room_left_for_minutes_is_let_go_and_not_counted_as_failed() {
    // One player and nine bots, and then the tab is closed. The next
    // request to the server comes five minutes later (granskning 0047,
    // fynd 6): the room is let go without being caught up.
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let ada = rooms.join(0, "arena", &join_body(b"Ada")).unwrap();
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask(0, &[Input::AddBot; 9], &mut ask);
    rooms
        .sync(10, "arena", &[&ada[..TICKET], &ask[..n]].concat())
        .unwrap();
    let dearest = rooms.census().peak_fuel;
    let bo = rooms.join(300_000, "arena", &join_body(b"Bo")).unwrap();
    assert_eq!(bo[TICKET], 0, "a room of its own");
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (1, 1, 0));
    assert!(
        census.peak_fuel < dearest + 1_000_000,
        "five minutes were not caught up: {} fuel",
        census.peak_fuel
    );
}

#[test]
fn a_question_too_long_for_the_module_is_no_sign_of_life() {
    // Granskning 0047, uppföljningen, U2: a question the module has no
    // room for moves nothing in the room. Counted as a sign of life it
    // kept the player in and the room's clock still, and the next
    // question it took had minutes to catch up. One player and nine bots;
    // the player sends 300 bytes every nine seconds for three minutes
    // and then an ordinary question.
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let ada = rooms.join(0, "arena", &join_body(b"Ada")).unwrap();
    let ticket = &ada[..TICKET];
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask(0, &[Input::AddBot; 9], &mut ask);
    rooms
        .sync(10, "arena", &[ticket, &ask[..n]].concat())
        .unwrap();
    let usual = rooms.census().peak_fuel;
    let long = [ticket, &[b'x'; 300][..]].concat();
    let mut said = Vec::new();
    for k in 1..=20u64 {
        said.push(rooms.sync(k * 9_000, "arena", &long));
    }
    // The first is refused for what it is; by the second the player has
    // been quiet for longer than a room waits, and the room is let go.
    assert_eq!(said[0], Err(vy_room::Refusal::Malformed));
    assert!(said[1..].iter().all(|a| *a == Err(vy_room::Refusal::Gone)));
    let n = wire::write_ask(0, &[], &mut ask);
    assert_eq!(
        rooms.sync(181_000, "arena", &[ticket, &ask[..n]].concat()),
        Err(vy_room::Refusal::Gone)
    );
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (0, 0, 0));
    assert_eq!(census.peak_fuel, usual, "nothing was caught up");
    assert!(rooms.take_failures().is_empty());

    // With someone else in the room who asks, the room goes on, the
    // sender of long questions is said to have left after ten seconds,
    // and no call catches up more than that.
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let ada = rooms.join(0, "arena", &join_body(b"Ada")).unwrap();
    let bo = rooms.join(0, "arena", &join_body(b"Bo")).unwrap();
    let long = [&ada[..TICKET], &[b'x'; 300][..]].concat();
    let plain = [&bo[..TICKET], &ask[..n]].concat();
    for k in 1..=60u64 {
        let _ = rooms.sync(k * 3_000, "arena", &long);
        rooms.sync(k * 3_000 + 1, "arena", &plain).unwrap();
    }
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (1, 1, 0));
    assert_eq!(
        rooms.sync(181_000, "arena", &long),
        Err(vy_room::Refusal::Gone)
    );
}
