//! Granskning 0092 (PR #47, Arena 20): Arena's room module with players
//! who sprint, slide and climb, held against the rules run here, and
//! what their moves cost a call.
//!
//! Written by the reviewer of PR 47, who did not write the code. Arena's
//! room module is `target/rooms/arena.wasm`, as `tools/build_modules.sh`
//! builds it.

use arena_rules::{mode, wire, Input, Setup, State};
use std::path::PathBuf;
use vy_room::{Limits, Random, Rooms, TICKET};

fn module() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/rooms/arena.wasm");
    std::fs::read(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run tools/build_modules.sh)", path.display()))
}

/// Bytes that count up: the same every run (as `tests/arena.rs`).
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

/// A room by its code, with what the player wants it to play.
fn join_with(code: &[u8], setup: Setup, name: &[u8]) -> Vec<u8> {
    let mut said = [0u8; 64];
    let n = wire::write_join(setup, false, name, &mut said);
    [&[code.len() as u8][..], code, &said[..n]].concat()
}

/// The module on a server and the rules at home give the same bytes
/// when two players sprint, duck in their sprints, jump at edges and
/// send moves stamped up to 300 ms back, among the bots of the room a
/// page comes into (`same_bytes` in `tests/arena.rs`, whose moves ask
/// for no sprint), for five minutes; and no call costs more than a
/// tenth of what a call may.
#[test]
fn review_0092_the_module_and_the_rules_give_the_same_bytes_with_sprints() {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let mut twin = counting();
    twin(&mut [0u8; 4]);
    let mut seed = [0u8; 8];
    twin(&mut seed);
    let mut home = State::new();
    home.open(u64::from_le_bytes(seed));
    let opened = 3_600_000u64;
    let mut slots = Vec::new();
    let mut tickets: Vec<Vec<u8>> = Vec::new();
    for (k, name) in [&b"Ada"[..], b"Bo"].into_iter().enumerate() {
        let now = opened + 400 * k as u64;
        let answer = rooms.join(now, "arena", &join_body(name)).unwrap();
        home.advance((now - opened) as i64);
        let slot = home.join(name).unwrap();
        assert_eq!(answer[TICKET], slot as u8);
        slots.push(slot);
        tickets.push(answer[..TICKET].to_vec());
    }
    let mut dice = Dice(92);
    let mut seq = [0u16; 2];
    let mut now = opened + 400;
    let (mut sprinting, mut sliding, mut outs) = (0u32, 0u32, 0u32);
    let mut seen = 0u32;
    // The way each last moved: since finding 1 a sprint goes the way the
    // figure faces, and two questions in three aim that way.
    let mut dir_of = [0u8; 2];
    while now < opened + 300_000 {
        now += 3 + dice.below(40);
        let who = dice.below(2) as usize;
        let room_now = (now - opened) as i64;
        let mut inputs: Vec<Input> = Vec::new();
        for _ in 0..dice.below(3) {
            seq[who] = seq[who].wrapping_add(1);
            let back = dice.below(300) as i64;
            inputs.push(match dice.below(8) {
                0..=4 => Input::Move {
                    seq: seq[who],
                    t: room_now - back,
                    dir: {
                        dir_of[who] = dice.below(256) as u8;
                        dir_of[who]
                    },
                    moving: dice.below(6) != 0,
                    walking: dice.below(9) == 0,
                    duck: dice.below(4) == 0,
                    jump: dice.below(5) == 0,
                    sprint: dice.below(3) != 0,
                    slide: dice.below(4) == 0,
                },
                5 | 6 => Input::Shot {
                    seq: seq[who],
                    t: room_now - back,
                    yaw: dice.below(65_536) as u16,
                    pitch: dice.within(1_500),
                    force: 0,
                },
                _ => Input::Scope {
                    seq: seq[who],
                    on: dice.below(2) == 0,
                },
            });
        }
        let yaw = if dice.below(3) != 0 {
            u16::from(dir_of[who]) << 8
        } else {
            dice.below(65_536) as u16
        };
        let aim = (yaw, dice.within(2_000));
        let mut ask = [0u8; wire::MAX_ASK];
        let n = wire::write_ask(aim, &inputs, &mut ask);
        let body = [&tickets[who][..], &ask[..n]].concat();
        let answer = rooms.sync(now, "arena", &body).unwrap();

        home.advance(room_now);
        for input in &inputs {
            home.input(slots[who], *input);
        }
        home.input(
            slots[who],
            Input::Aim {
                yaw: aim.0,
                pitch: aim.1,
            },
        );
        let mut expected = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&home, slots[who] as u8, &mut expected);
        assert_eq!(answer, &expected[..m], "at {now} for {who}");

        let world = wire::read_view(&answer).unwrap();
        if let Some(f) = world.me() {
            sprinting += u32::from(f.motion.sprint);
            sliding += u32::from(f.motion.sliding_at(world.now));
        }
        let first = world.hap_seq - world.n_haps as u32;
        for (k, h) in world.haps[..world.n_haps].iter().enumerate() {
            if first + k as u32 >= seen {
                outs += u32::from(h.kind == arena_rules::hap::OUT);
            }
        }
        seen = world.hap_seq;
    }
    let census = rooms.census();
    println!(
        "{sprinting} answers sprinting, {sliding} sliding, {outs} put out; the dearest call {} fuel",
        census.peak_fuel
    );
    // (Fewer sprints since findings 1 and 2: a sprint goes the way the
    // figure faces, and each of the many slides here costs 1.2 s of the
    // breath.)
    assert!(sprinting > 100 && sliding > 50 && outs >= 10);
    assert_eq!(census.broken, 0);
    assert!(
        census.peak_fuel < Limits::default().fuel / 10,
        "the dearest call used {} of {}",
        census.peak_fuel,
        Limits::default().fuel
    );
}

/// The dearest call of `calls` questions 50 ms apart, each as full of
/// moves as a question holds (48), every one stamped a [`LAG`] back,
/// asking for a sprint and ducking every other one, so that each of
/// them that the room takes begins a slide whose first part is over; or
/// with `sprint` false the same moves without a sprint. On Staden, the
/// largest map, alone and without bots, so that the dearest call is one
/// of these: the calls before them ask for nothing.
///
/// [`LAG`]: arena_rules::LAG
fn full_of_moves(sprint: bool, calls: u64) -> u64 {
    let staden = arena_rules::maps::MAPS
        .iter()
        .position(|m| m.name == "Staden")
        .unwrap() as u8;
    let setup = Setup {
        mode: mode::LAST,
        map: staden,
        bots: 1,
        fill: false,
        takeover: false,
    };
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let answer = rooms
        .join(0, "arena", &join_with(b"SPURT", setup, b"Ada"))
        .unwrap();
    let ticket = answer[..TICKET].to_vec();
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), &[], &mut ask);
    let start = arena_rules::FREEZE as u64 + 5_000;
    let mut t = 100;
    while t < start {
        rooms
            .sync(t, "arena", &[&ticket[..], &ask[..n]].concat())
            .unwrap();
        t += 100;
    }
    let before = rooms.census().peak_fuel;
    let mut seq = 0u16;
    let mut took = 0u32;
    for call in 0..calls {
        let now = start + 50 * call;
        let moves: Vec<Input> = (0..48)
            .map(|k| {
                seq = seq.wrapping_add(1);
                Input::Move {
                    seq,
                    t: now as i64 - arena_rules::LAG + k,
                    dir: (call * 7 + k as u64) as u8,
                    moving: true,
                    walking: false,
                    duck: sprint && k % 2 == 1,
                    jump: k % 11 == 0,
                    sprint,
                    slide: sprint && k % 2 == 1,
                }
            })
            .collect();
        let mut q = [0u8; wire::MAX_ASK];
        let m = wire::write_ask((0, 0), &moves, &mut q);
        assert!(wire::read_ask(&q[..m], |_| took += 1));
        let answer = rooms
            .sync(now, "arena", &[&ticket[..], &q[..m]].concat())
            .unwrap();
        let world = wire::read_view(&answer).unwrap();
        assert_eq!(world.phase, arena_rules::Phase::Play);
    }
    assert_eq!(rooms.census().broken, 0);
    assert!(
        took >= 40 * calls as u32,
        "{took} moves in {calls} questions"
    );
    println!(
        "{}: the calls before {before} fuel at most, the dearest after {}",
        if sprint { "slides" } else { "moves" },
        rooms.census().peak_fuel
    );
    rooms.census().peak_fuel
}

/// A page of a player's own making that fills every question with moves
/// which each begin a slide reaching back as far as the room lets them
/// costs a call little more than one that fills them with plain moves,
/// and far below what a call may cost. (Since finding 5 a move that
/// reaches back takes the room's own moments after it afresh, up to
/// three parts of a slide: under three times plain moves, a twentieth of
/// what a call may cost.)
#[test]
fn review_0092_questions_full_of_slides_cost_little_more_than_full_of_moves() {
    let plain = full_of_moves(false, 200);
    let slides = full_of_moves(true, 200);
    let limit = Limits::default().fuel;
    println!(
        "the dearest call full of moves {plain} fuel, full of slides {slides} fuel, of {limit}"
    );
    assert!(slides < limit / 10, "{slides} of {limit}");
    assert!(slides < plain * 3, "{slides} against {plain}");
}
