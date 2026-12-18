//! Arena's room module, run by the host, held against Arena's rules run
//! here: the same calls give the same bytes.
//!
//! The module is `target/rooms/arena.wasm`, as `tools/build_modules.sh`
//! builds it.

use arena_rules::{mode, wire, Input, Setup, State};
use std::path::PathBuf;
use vy_room::{Limits, Random, Rooms, TICKET};

fn module() -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/rooms/arena.wasm");
    std::fs::read(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run tools/build_modules.sh)", path.display()))
}

/// Bytes that count up: the same every run.
fn counting() -> Random {
    counting_from(0)
}

/// Bytes that count up from `start`: another server's chance, the same
/// every run.
fn counting_from(start: u64) -> Random {
    let mut n = start;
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

/// What a page asks its room for when it comes in: a room by its code,
/// with what the player wants it to play (`wire::write_join`).
fn join_with(code: &[u8], setup: Setup, public: bool, name: &[u8]) -> Vec<u8> {
    let mut said = [0u8; 64];
    let n = wire::write_join(setup, public, name, &mut said);
    [&[code.len() as u8][..], code, &said[..n]].concat()
}

/// The world a player sees right after coming in.
fn first_view(rooms: &mut Rooms, now: u64, ticket: &[u8]) -> wire::World {
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), &[], &mut ask);
    let answer = rooms
        .sync(now, "arena", &[ticket, &ask[..n]].concat())
        .unwrap();
    wire::read_view(&answer).unwrap()
}

/// A room behind a code plays what the first one into it asked for, and
/// that one is its host; the second one's wish changes nothing. A public
/// room has no host: nobody in it changes what it plays.
#[test]
fn a_room_plays_what_its_first_player_asked_for() {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    // (The zone game's last map, Varvet since Arena 19; the castle before.)
    let castle = arena_rules::maps::for_game(mode::ZONES).last().unwrap();
    let zones = Setup {
        mode: mode::ZONES,
        map: castle,
        bots: 0,
        fill: true,
        takeover: true,
    };
    let other = Setup {
        mode: mode::OUT,
        map: 0,
        bots: 2,
        fill: false,
        takeover: true,
    };
    let ada = rooms
        .join(1_000, "arena", &join_with(b"KATT", zones, false, b"Ada"))
        .unwrap();
    assert_eq!(&ada[TICKET + 2..], b"KATT");
    let bo = rooms
        .join(1_200, "arena", &join_with(b"KATT", other, false, b"Bo"))
        .unwrap();
    assert_eq!(&bo[TICKET + 2..], b"KATT", "the same room");
    for (ticket, you) in [(&ada[..TICKET], ada[TICKET]), (&bo[..TICKET], bo[TICKET])] {
        let world = first_view(&mut rooms, 1_300, ticket);
        assert_eq!((world.setup, world.map), (zones, castle));
        assert_eq!(world.host, ada[TICKET], "the first one in is the host");
        assert_eq!(world.you, you);
    }
    // A public room: the game the first one asked for, as every public
    // room plays it (each map in turn, bots most people take), and no
    // host.
    let cy = rooms
        .join(2_000, "arena", &join_with(b"ZON1", zones, true, b"Cy"))
        .unwrap();
    let world = first_view(&mut rooms, 2_100, &cy[..TICKET]);
    let public = Setup {
        mode: mode::ZONES,
        ..Setup::DEFAULT
    };
    assert_eq!(world.setup, public);
    assert_eq!(world.host, arena_rules::NOBODY);
    // One who asks for a public room of another game is told the room is
    // full, by a public room and by somebody's own alike, and the page
    // asks for the next; one who asks for the same game comes in.
    for code in [&b"ZON1"[..], b"KATT"] {
        assert_eq!(
            rooms.join(2_200, "arena", &join_with(code, other, true, b"Eli")),
            Err(vy_room::Refusal::Full),
            "{}",
            String::from_utf8_lossy(code)
        );
    }
    let fia = rooms
        .join(2_300, "arena", &join_with(b"ZON1", zones, true, b"Fia"))
        .unwrap();
    assert_eq!(&fia[TICKET + 2..], b"ZON1");
    // A page that knows of no setup says only a name: the room plays what
    // rooms always did.
    let di = rooms.join(3_000, "arena", &join_body(b"Di")).unwrap();
    let world = first_view(&mut rooms, 3_100, &di[..TICKET]);
    assert_eq!(world.setup, Setup::DEFAULT);
    assert_eq!(world.host, di[TICKET]);
}

#[test]
fn the_module_on_a_server_and_the_rules_at_home_give_the_same_bytes() {
    same_bytes(None);
}

/// The same with everything the second version of the game added: a room
/// behind a code that plays the zone game, players who buy grenades,
/// take them in hand and throw them, and a host who changes what the
/// room plays half way (granskning 0052: the test above played only the
/// game as it was).
#[test]
fn the_module_and_the_rules_give_the_same_bytes_with_zones_grenades_and_a_host() {
    same_bytes(Some(Setup {
        mode: mode::ZONES,
        map: arena_rules::maps::first_for(mode::ZONES),
        bots: 2,
        fill: true,
        takeover: false,
    }));
}

/// The same in the zone game on the shipyard, the largest map of the two
/// teams (Arena 17): the bots' first ways over all of it are the dearest
/// call there is in a game of teams (granskning 0082, fynd 2).
#[test]
fn the_module_and_the_rules_give_the_same_bytes_with_zones_on_the_shipyard() {
    same_bytes(Some(Setup {
        mode: mode::ZONES,
        map: zone_map("Varvet"),
        bots: 2,
        fill: true,
        takeover: false,
    }));
}

/// The same in the zone game in the jungle (Arena 29), its trails and
/// clearings cut through blocks of growth (granskning 0107, fynd 8: the
/// test before took the last map of the game, which Djungeln is now).
#[test]
fn the_module_and_the_rules_give_the_same_bytes_with_zones_in_the_jungle() {
    same_bytes(Some(Setup {
        mode: mode::ZONES,
        map: zone_map("Djungeln"),
        bots: 2,
        fill: true,
        takeover: false,
    }));
}

/// The map of the zone game named `name`.
fn zone_map(name: &str) -> u8 {
    arena_rules::maps::for_game(mode::ZONES)
        .find(|&k| arena_rules::maps::MAPS[usize::from(k)].name == name)
        .unwrap()
}

/// The map of the last one standing named `name`.
fn last_map(name: &str) -> u8 {
    arena_rules::maps::for_game(mode::LAST)
        .find(|&k| arena_rules::maps::MAPS[usize::from(k)].name == name)
        .unwrap()
}

/// The same in a room of the last one standing on Staden (Arena 18; on
/// Byn and Bruket before Arena 19): weapons and gear lying about, ten
/// figures waking alone, the ring and its harm, bots going by the map's
/// ways, its rows of houses and its height, its bikes, and the host
/// changing the game half way (granskning 0087, fynd 5).
#[test]
fn the_module_and_the_rules_give_the_same_bytes_alone_on_staden() {
    same_bytes(Some(Setup {
        mode: mode::LAST,
        map: last_map("Staden"),
        bots: 2,
        fill: true,
        takeover: false,
    }));
}

/// The same on Fjället (Arena 30): the mountain of firs in three steps,
/// its piste, tunnel and footbridge, its own ways for the bots, its skis
/// where Staden has bikes, and the last ring moved where there is room
/// to stand (granskning 0108, fynd 4 and 5).
#[test]
fn the_module_and_the_rules_give_the_same_bytes_alone_on_the_mountain() {
    same_bytes(Some(Setup {
        mode: mode::LAST,
        map: last_map("Fjället"),
        bots: 2,
        fill: true,
        takeover: false,
    }));
}

/// The same in a room of the game of the flag on Skärgården (Arena 31),
/// one against one: the archipelago's islands, its cave and boathouse,
/// the flag in its ring of cairns, the bots going by the ways of the
/// lattice over the sea.
#[test]
fn the_module_and_the_rules_give_the_same_bytes_for_the_flag_on_the_archipelago() {
    let map = arena_rules::maps::for_game(mode::FLAG)
        .find(|&k| arena_rules::maps::MAPS[usize::from(k)].name == "Skärgården")
        .unwrap();
    same_bytes(Some(Setup {
        mode: mode::FLAG,
        map,
        bots: 1,
        fill: true,
        takeover: false,
    }));
}

/// The same in a race on Virveln (Arena 32): twelve places, six bikes of
/// a rider and a passenger, the two people on the first bike, its
/// passenger carried with it, coins, boxes, pads, items and the shop,
/// the bots riding the racing line and shooting from their bikes.
#[test]
fn the_module_and_the_rules_give_the_same_bytes_in_a_race() {
    let map = arena_rules::maps::for_game(mode::RACE).next().unwrap();
    same_bytes(Some(Setup {
        mode: mode::RACE,
        map,
        bots: 1,
        fill: true,
        takeover: false,
    }));
}

/// The same in a race on Lavinen (Arena 33): skis that go faster down a
/// slope and slower up one, the gorge that puts out who lands in it, and
/// the toll in the mine's passage.
#[test]
fn the_module_and_the_rules_give_the_same_bytes_in_a_race_on_lavinen() {
    let map = race_map("Lavinen");
    same_bytes(Some(Setup {
        mode: mode::RACE,
        map,
        bots: 1,
        fill: true,
        takeover: false,
    }));
}

/// The race's map named `name`.
fn race_map(name: &str) -> u8 {
    arena_rules::maps::for_game(mode::RACE)
        .find(|&k| arena_rules::maps::get(k).name == name)
        .unwrap()
}

/// Seven minutes of two players and eight bots, asked every few ms
/// through the server and the built module, and the same calls made on
/// the rules here: every answer is the same bytes. (Four until Arena 5: a
/// zone round can last the two minutes until the host changes the game,
/// and with the maps and weapons of Arena 5 the second round of the other
/// game ended just after four. Five until Arena 19: the round of the last
/// one standing on Staden outlasts those two minutes, and a round on the
/// canal, the other game's only map since, lasts one and a half to two;
/// the first one there ended at 3:51, the second at 5:47.) With `setup` the room is one
/// behind a code that plays it, and the players use what came with it.
fn same_bytes(setup: Option<Setup>) {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();

    // The room draws a code if it was given none, then its seed, then a
    // ticket for each player.
    let mut twin = counting();
    if setup.is_none() {
        twin(&mut [0u8; 4]);
    }
    let mut seed = [0u8; 8];
    twin(&mut seed);
    let mut home = State::new();
    home.open(u64::from_le_bytes(seed));

    // The server's clock is at an hour when the room opens; the room's
    // own starts then.
    let opened = 3_600_000u64;
    let mut slots = Vec::new();
    let mut tickets: Vec<Vec<u8>> = Vec::new();
    for (k, name) in [&b"Ada"[..], b"Bo"].into_iter().enumerate() {
        let now = opened + 400 * k as u64;
        let body = match setup {
            Some(setup) => join_with(b"SAMMA", setup, false, name),
            None => join_body(name),
        };
        let answer = rooms.join(now, "arena", &body).unwrap();
        home.advance((now - opened) as i64);
        let slot = home.join_with(name, setup).unwrap();
        assert_eq!(answer[TICKET], slot as u8);
        slots.push(slot);
        tickets.push(answer[..TICKET].to_vec());
    }
    // (In a race the two ride one bike, a team of two, Arena 32.)
    if home.race() {
        assert_eq!(slots, [0, 1]);
    } else {
        assert_ne!(home.fig[slots[0]].team, home.fig[slots[1]].team);
    }
    if let Some(setup) = setup {
        assert_eq!(home.setup, setup);
    }

    let mut dice = Dice(7);
    let mut seq = [0u16; 2];
    let mut now = opened + 400;
    let (mut hits, mut rounds, mut outs, mut throws, mut bangs) = (0u32, 0u32, 0u32, 0u32, 0u32);
    let mut mines = 0usize;
    let mut seen = 0u32;
    let mut changed = false;
    while now < opened + 420_000 {
        now += 3 + dice.below(40);
        let who = dice.below(2) as usize;
        let room_now = (now - opened) as i64;
        let mut inputs: Vec<Input> = Vec::new();
        // With a setup the first player buys three mines when it has the
        // money and may, takes them in hand and lays them, so that the
        // module lays and looks at mines too (Arena 24; granskning 0100,
        // fynd 8). Where there is no shop, none.
        let mine = usize::from(arena_rules::nade::MINE);
        let first = &home.fig[slots[0]];
        if setup.is_some() && who == 0 {
            seq[0] = seq[0].wrapping_add(1);
            if first.nades[mine] == 0 && first.money >= 3_000 && home.may_buy(slots[0]) {
                inputs.push(Input::Buy {
                    seq: seq[0],
                    item: arena_rules::weapons::gear::NADE + mine as u8,
                });
            } else if first.nades[mine] > 0 && first.hand != 7 {
                inputs.push(Input::Hand {
                    seq: seq[0],
                    slot: 7,
                });
            } else {
                inputs.push(Input::Shot {
                    seq: seq[0],
                    t: room_now,
                    yaw: dice.below(65_536) as u16,
                    pitch: 0,
                    force: 0,
                });
            }
        }
        for _ in 0..dice.below(3) {
            seq[who] = seq[who].wrapping_add(1);
            let back = dice.below(300) as i64;
            // The game as it was: moves, shots, a reload, a purchase.
            // With a setup also grenades bought and taken in hand, so
            // that some of the shots are throws.
            let kinds = if setup.is_some() { 11 } else { 8 };
            inputs.push(match dice.below(kinds) {
                0..=2 => Input::Move {
                    seq: seq[who],
                    t: room_now - back,
                    dir: dice.below(256) as u8,
                    moving: dice.below(4) != 0,
                    walking: dice.below(5) == 0,
                    duck: dice.below(6) == 0,
                    jump: dice.below(4) == 0,
                    sprint: false,
                    slide: dice.below(6) == 0,
                },
                3..=5 => Input::Shot {
                    seq: seq[who],
                    t: room_now - back,
                    yaw: dice.below(65_536) as u16,
                    pitch: dice.within(1_500),
                    force: 0,
                },
                6 => Input::Reload { seq: seq[who] },
                7 => Input::Buy {
                    seq: seq[who],
                    item: [3u8, 5, 100][dice.below(3) as usize],
                },
                // Every grenade, the mines too (granskning 0100, fynd 8).
                8 => Input::Buy {
                    seq: seq[who],
                    item: 110 + dice.below(5) as u8,
                },
                _ => Input::Hand {
                    seq: seq[who],
                    slot: dice.below(8) as u8,
                },
            });
        }
        // Half way the host says the room is to play the other game, on
        // another map and without bots; the other one says so too, and
        // is not heard.
        if setup.is_some() && !changed && now > opened + 120_000 {
            changed = who == 0;
            seq[who] = seq[who].wrapping_add(1);
            inputs.push(Input::Setup {
                seq: seq[who],
                setup: Setup {
                    mode: mode::OUT,
                    map: arena_rules::maps::first_for(mode::OUT),
                    bots: 1,
                    fill: who == 0,
                    takeover: true,
                },
            });
        }
        let aim = (dice.below(65_536) as u16, dice.within(2_000));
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
        let first = world.hap_seq - world.n_haps as u32;
        for (k, h) in world.haps[..world.n_haps].iter().enumerate() {
            if first + k as u32 >= seen {
                hits += u32::from(h.kind == arena_rules::hap::HIT);
                outs += u32::from(h.kind == arena_rules::hap::OUT);
                rounds += u32::from(h.kind == arena_rules::hap::ROUND);
                throws += u32::from(h.kind == arena_rules::hap::THROW);
                bangs += u32::from(h.kind == arena_rules::hap::BANG);
            }
        }
        seen = world.hap_seq;
        mines = mines.max(home.mines.iter().filter(|m| m.lies()).count());
    }
    // It was a game, not an empty room: rounds were played and shots hit.
    assert!(rounds >= 2, "{rounds} rounds");
    assert!(hits >= 10 && outs >= 10, "{hits} hits, {outs} out");
    if setup.is_some() {
        // And the new things happened in it: grenades were thrown and
        // went off, and the host's word was taken.
        assert!(
            throws >= 5 && bangs >= 5,
            "{throws} thrown, {bangs} gone off"
        );
        // And mines were laid where there is a shop (Arena 24,
        // granskning 0100, fynd 8).
        if setup.is_some_and(|s| s.mode != mode::LAST) {
            assert!(mines >= 1, "no mine was laid");
        }
        assert!(changed, "the host changed the game");
        assert_eq!(
            (home.setup.mode, home.setup.map),
            (mode::OUT, arena_rules::maps::first_for(mode::OUT))
        );
        assert!(home.setup.fill, "the host's word, not the other one's");
    }

    // What the dearest call cost, against what a call may cost. (A
    // tenth: the call in which the bots first head for every place on a
    // map works out the way there over all of it. That was 5.4 % of what
    // a call may cost on the zone game's maps, under a fifteenth, until
    // Arena 17's maps of twice the floor: 7.2 % on the canal, and 9.6 %
    // on the shipyard, the largest, granskning 0082, fynd 2.)
    let census = rooms.census();
    assert_eq!(census.broken, 0);
    assert!(
        census.peak_fuel < Limits::default().fuel / 10,
        "the dearest call used {} of {}",
        census.peak_fuel,
        Limits::default().fuel
    );
    println!("the dearest call: {} fuel", census.peak_fuel);
}

/// One player and nine bots; the player's page asks every `gap` ms and
/// no oftener, `calls` times. What the dearest call cost, and when. With
/// `setup` the room is one behind a code that plays it. The server's
/// chance comes from `random`: the room's seed, and so the course of its
/// games.
fn caught_up_with(
    random: Random,
    gap: u64,
    limits: Limits,
    calls: u64,
    setup: Option<Setup>,
) -> (u64, u64) {
    let mut rooms = Rooms::new(limits, random).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let body = match setup {
        Some(setup) => join_with(b"PROV", setup, false, b"Ada"),
        None => join_body(b"Ada"),
    };
    let answer = rooms.join(0, "arena", &body).unwrap();
    let ticket = &answer[..TICKET];
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), &[], &mut ask);
    let (mut dearest, mut when) = (0, 0);
    for call in 1..=calls {
        let before = rooms.census().peak_fuel;
        let answer = rooms
            .sync(call * gap, "arena", &[ticket, &ask[..n]].concat())
            .unwrap();
        let world = wire::read_view(&answer).unwrap();
        assert_eq!(world.now, (call * gap) as i64);
        // (Twelve in a race, Arena 32.)
        let places = if world.setup.mode == mode::RACE {
            12
        } else {
            10
        };
        assert_eq!(world.fig.iter().filter(|f| f.present).count(), places);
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
    // (Under a third of what a call may cost, until Arena 17: 32.1
    // million fuel, at the start of the first round in the town.
    // The room of this chance begins on the canal since, twice as large,
    // and the bots' first ways over all of it cost 40.6 million; with
    // the figures seen on the ramps' slopes (granskning 0082, fynd 1) the
    // dearest is 46.6 million, five and a half minutes on: under half, as
    // on Byn.)
    //
    // One chance said too little (Arena 24). Over 100 chances (granskning
    // 0097, fynd 2) the dearest call was already over half in 51 before
    // the bots that leave a place they get no nearer to and go on to a
    // spot further off; with them in 74: median 50.2 million before and
    // 52.9 after, the dearest 69.7 and 74.0. That branch made the
    // dearest calls 6 % dearer on the mean, and the builder took it for
    // bots that no longer run back and forth (the owner may say
    // otherwise). The dearest calls are at the start of a round, when all
    // leave their spawn at once and stand in each other's way, and in
    // fights. Here the chance of before, the two dearest of 24 and two
    // more: each under four fifths, for a call over the whole closes a
    // room, and the five together no more than 5 % over what they are
    // now, 294.6 million, so that a creep is seen before it is near the
    // whole.
    let limits = Limits::default();
    let mut all = 0;
    for start in [0, 2_000, 8_000, 10_000, 17_000] {
        let (spent, when) = caught_up_with(counting_from(start), limits.idle_ms, limits, 60, None);
        println!(
            "{} ms at once, chance from {start}: at most {spent} fuel, at {when} ms",
            limits.idle_ms
        );
        assert!(spent < limits.fuel / 5 * 4, "{spent} of {}", limits.fuel);
        all += spent;
    }
    println!("the five together: {all}");
    assert!(all < 294_600_000 / 100 * 105, "{all}");
}

/// The same in a race on Virveln (Arena 32): one player and eleven bots,
/// six bikes riding the racing line and five passengers looking for
/// bikes to shoot, ten seconds at a time through ten minutes, a race and
/// the start of the next. Under two fifths of what a call may cost: the
/// bots of a race ask the lattice nothing and nobody is in another's way,
/// but the passengers' sight lines and the riders' many steps on the
/// banking are asked for every bike.
#[test]
fn the_longest_a_page_can_stay_away_from_a_race_is_caught_up_well_within_a_call_s_budget() {
    let limits = Limits::default();
    let map = arena_rules::maps::for_game(mode::RACE).next().unwrap();
    let setup = Setup {
        mode: mode::RACE,
        map,
        bots: 2,
        fill: true,
        takeover: false,
    };
    for start in [0, 2_000, 8_000] {
        let random = counting_from(start);
        let (spent, when) = caught_up_with(random, limits.idle_ms, limits, 60, Some(setup));
        println!(
            "{} ms at once in a race, chance from {start}: at most {spent} fuel, at {when} ms",
            limits.idle_ms
        );
        assert!(spent < limits.fuel / 5 * 2, "{spent} of {}", limits.fuel);
    }
}

/// The same on Lavinen (Arena 33): the skis' pace changes at each beat on
/// a slope, and each change takes a rider's course afresh.
#[test]
fn the_longest_a_page_can_stay_away_from_a_race_on_lavinen_is_caught_up_well_within_a_call_s_budget(
) {
    let limits = Limits::default();
    let setup = Setup {
        mode: mode::RACE,
        map: race_map("Lavinen"),
        bots: 2,
        fill: true,
        takeover: false,
    };
    for start in [0, 2_000, 8_000] {
        let random = counting_from(start);
        let (spent, when) = caught_up_with(random, limits.idle_ms, limits, 60, Some(setup));
        println!(
            "{} ms at once in a race on Lavinen, chance from {start}: at most {spent} fuel, at {when} ms",
            limits.idle_ms
        );
        assert!(spent < limits.fuel / 5 * 2, "{spent} of {}", limits.fuel);
    }
}

/// The same on Staden (Arena 18), the town of many houses and two
/// heights, in five rooms: the four and the one of the chance from
/// 45 000, the dearest of 104 the review tried (granskning 0087, fynd 4).
/// Over the 104 the median was 38 million fuel and the dearest 53.6: in
/// a town the bots' sight and steps ask more solids than in the village.
/// Here under three fifths of what a call may cost, not half: a call
/// over the whole is what closes a room, and two fifths are left for
/// what comes.
#[test]
fn the_longest_a_page_can_stay_away_from_staden_is_caught_up_well_within_a_call_s_budget() {
    let limits = Limits::default();
    let staden = last_map("Staden");
    let setup = Setup {
        mode: mode::LAST,
        map: staden,
        bots: 2,
        fill: true,
        takeover: false,
    };
    for start in [0, 2_000, 8_000, 9_000, 45_000] {
        let random = counting_from(start);
        let (spent, when) = caught_up_with(random, limits.idle_ms, limits, 60, Some(setup));
        println!(
            "{} ms at once on Staden, chance from {start}: at most {spent} fuel, at {when} ms",
            limits.idle_ms
        );
        assert!(spent < limits.fuel / 5 * 3, "{spent} of {}", limits.fuel);
    }
}

#[test]
fn nothing_a_player_sends_closes_an_arena_room() {
    // The server takes more than Arena's module does (512 bytes against
    // 480). What is in between, in a name or in a question, with a ticket
    // or without, is refused to whoever sent it; the room and the others
    // in it are as they were (granskning 0047, fynd 2).
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let ada = rooms.join(0, "arena", &join_body(b"Ada")).unwrap();
    let bo = rooms.join(0, "arena", &join_body(b"Bo")).unwrap();
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), &[], &mut ask);
    let question = [&ada[..TICKET], &ask[..n]].concat();
    let before = rooms.sync(100, "arena", &question).unwrap();
    for len in [wire::MAX_ASK + 1, 500, 512] {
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
    let (then, now) = (
        wire::read_view(&before).unwrap(),
        wire::read_view(&after).unwrap(),
    );
    let people = |w: &wire::World| {
        w.fig
            .iter()
            .filter(|f| f.present && !f.has(wire::flag::BOT))
            .count()
    };
    assert_eq!((people(&then), people(&now)), (2, 2));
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
    let n = wire::write_ask((0, 0), &[], &mut ask);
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
    // the player sends 500 bytes every nine seconds for three minutes
    // and then an ordinary question.
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let ada = rooms.join(0, "arena", &join_body(b"Ada")).unwrap();
    let ticket = &ada[..TICKET];
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), &[], &mut ask);
    rooms
        .sync(10, "arena", &[ticket, &ask[..n]].concat())
        .unwrap();
    let usual = rooms.census().peak_fuel;
    let long = [ticket, &[b'x'; 500][..]].concat();
    let mut said = Vec::new();
    for k in 1..=20u64 {
        said.push(rooms.sync(k * 9_000, "arena", &long));
    }
    // The first is refused for what it is; by the second the player has
    // been quiet for longer than a room waits, and the room is let go.
    assert_eq!(said[0], Err(vy_room::Refusal::Malformed));
    assert!(said[1..].iter().all(|a| *a == Err(vy_room::Refusal::Gone)));
    let n = wire::write_ask((0, 0), &[], &mut ask);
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
    let long = [&ada[..TICKET], &[b'x'; 500][..]].concat();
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

// granskning 0064

/// A room behind a code on the zone game's last map (Varvet since Arena
/// 19, the castle before), with two bots, as its host asked for it,
/// played for five seconds: the rooms, the host's ticket and the time.
fn hosted_on_the_zone_map() -> (Rooms, Vec<u8>, u64) {
    let map = arena_rules::maps::for_game(mode::ZONES).last().unwrap();
    let zones = Setup {
        mode: mode::ZONES,
        map,
        bots: 2,
        fill: true,
        takeover: true,
    };
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let ada = rooms
        .join(0, "arena", &join_with(b"PROV", zones, false, b"Ada"))
        .unwrap();
    let ticket = ada[..TICKET].to_vec();
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), &[], &mut ask);
    for k in 1..=50u64 {
        rooms
            .sync(k * 100, "arena", &[&ticket[..], &ask[..n]].concat())
            .unwrap();
    }
    (rooms, ticket, 5_000)
}

/// A question with `inputs`, as many of them as the module reads.
fn question(inputs: &[Input]) -> Vec<u8> {
    let mut ask = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), inputs, &mut ask);
    ask[..n].to_vec()
}

/// Finding 2. Nothing the host of a room sends closes it: a question
/// full of restarts (158 of them, all that fit) is answered, and costs a
/// third of a call's fuel at most, as catching up the longest a page can
/// stay away does. On the branch each restart works out the bots' ways
/// over the whole map afresh, about 4 M fuel on the castle and 2.7 M on
/// the maps of the first game; 25 in one question use up a call's 100 M
/// and the room is closed for everyone in it.
#[test]
fn review_0064_a_question_full_of_restarts_does_not_close_the_room() {
    let (mut rooms, ticket, now) = hosted_on_the_zone_map();
    let restarts: Vec<Input> = (1..=wire::MAX_ASK as u16)
        .map(|seq| Input::Restart { seq })
        .collect();
    let answer = rooms.sync(
        now + 100,
        "arena",
        &[&ticket[..], &question(&restarts)].concat(),
    );
    assert!(answer.is_ok(), "{answer:?}");
    let census = rooms.census();
    assert_eq!(census.broken, 0);
    assert!(
        census.peak_fuel < Limits::default().fuel / 3,
        "{} of {}",
        census.peak_fuel,
        Limits::default().fuel
    );
}

/// Finding 2, and so it was before the branch: the same with the host's
/// setup, two setups of the zone game in turn (67 fit in a question; each
/// starts a match of the other). Until Arena 19 the zone game had two
/// maps of its own and the setups named them in turn; since it has one,
/// Varvet, and they name one bot and two in turn (the room keeps two at
/// most: granskning 0090, fynd 4).
#[test]
fn review_0064_a_question_full_of_setups_in_turn_does_not_close_the_room() {
    let (mut rooms, ticket, now) = hosted_on_the_zone_map();
    let map = arena_rules::maps::for_game(mode::ZONES).last().unwrap();
    let setups: Vec<Input> = (1..=wire::MAX_ASK as u16)
        .map(|seq| Input::Setup {
            seq,
            setup: Setup {
                mode: mode::ZONES,
                map,
                bots: if seq % 2 == 0 { 2 } else { 1 },
                fill: true,
                takeover: true,
            },
        })
        .collect();
    let answer = rooms.sync(
        now + 100,
        "arena",
        &[&ticket[..], &question(&setups)].concat(),
    );
    assert!(answer.is_ok(), "{answer:?}");
    let census = rooms.census();
    assert_eq!(census.broken, 0);
    assert!(census.peak_fuel < Limits::default().fuel / 3);
}

/// Finding 2. A host who asks as often as a player may (120 questions in
/// a second), with 20 restarts in each, which keeps every call within
/// its fuel, holds the server's rooms (one lock for all of them) for at
/// most a tenth of that second. On the branch it takes about 450 ms
/// (against under 1 ms for the same second without restarts): two such
/// hosts keep a core busy, and every other room on the server waits.
#[test]
fn review_0064_a_second_of_a_host_s_restarts_holds_the_server_a_tenth_of_it_at_most() {
    let (mut rooms, ticket, now) = hosted_on_the_zone_map();
    let mut seq = 0u16;
    let started = std::time::Instant::now();
    for k in 0..120u64 {
        let restarts: Vec<Input> = (0..20)
            .map(|_| {
                seq += 1;
                Input::Restart { seq }
            })
            .collect();
        let at = now + 100 + k * 1_000 / 120;
        let _ = rooms.sync(at, "arena", &[&ticket[..], &question(&restarts)].concat());
    }
    let took = started.elapsed();
    assert_eq!(rooms.census().broken, 0);
    assert!(
        took < std::time::Duration::from_millis(100),
        "a second of restarts held the rooms for {took:?}"
    );
}

/// The two workflows that start a server and ask its Arena room for a
/// world check the world's first byte, the wire's version: they ask for
/// this one. (Version 11 came without them, and the Windows test build
/// failed on it.)
#[test]
fn the_workflows_expect_the_wire_s_version() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for name in ["ci.yml", "windows-prov.yml"] {
        let path = root.join(".github/workflows").join(name);
        let text = std::fs::read_to_string(&path).unwrap();
        let head = format!("[ \"$head\" = \" {} 0\" ]", wire::VERSION);
        assert!(text.contains(&head), "{name} does not check for {head}");
        let said = format!("version {} of the wire", wire::VERSION);
        assert!(text.contains(&said), "{name} does not say {said}");
    }
}

/// The server's list of rooms tells what Arena's module says of each
/// (`room_info`): the game, the map, how many figures and bots; without
/// reckoning the room on (a list costs a room next to nothing).
#[test]
fn the_list_tells_what_each_arena_room_plays() {
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let setup = Setup {
        mode: mode::LAST,
        map: arena_rules::maps::first_for(mode::LAST),
        bots: 2,
        fill: true,
        takeover: false,
    };
    let mut body = join_with(b"SIST1", setup, false, b"Ada");
    body[0] |= vy_room::LISTED;
    rooms.join(0, "arena", &body).unwrap();
    let before = rooms.census().peak_fuel;
    let list = rooms.list(1_000, "arena", &[]).unwrap();
    assert_eq!(rooms.census().peak_fuel, before, "nothing reckoned");
    assert_eq!(list[0], 1);
    let n = usize::from(list[1]);
    assert_eq!(&list[2..2 + n], b"SIST1");
    assert_eq!(list[2 + n], 1, "one player");
    let m = usize::from(list[3 + n]);
    let info = wire::read_info(&list[4 + n..4 + n + m]).unwrap();
    assert_eq!((info.mode, info.map), (mode::LAST, setup.map));
    assert_eq!((info.figures, info.bots), (10, 9));
}

/// Granskning 0088 (PR #43, cyklar). Four players on Staden, with no
/// bots, each going to the nearest bike it sees, getting on it by its
/// id, riding about, now and then getting off (by the key, or by taking
/// the knife in hand) and on again, and pulling the trigger on the way;
/// through the server and the built module, and the same calls on the
/// rules here: every answer is the same bytes, and several of them rode.
#[test]
fn review_0088_the_module_and_the_rules_give_the_same_bytes_with_riders_on_staden() {
    let setup = Setup {
        mode: mode::LAST,
        map: last_map("Staden"),
        bots: 1,
        fill: false,
        takeover: false,
    };
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let mut twin = counting();
    let mut seed = [0u8; 8];
    twin(&mut seed);
    let mut home = State::new();
    home.open(u64::from_le_bytes(seed));
    let opened = 3_600_000u64;
    let names: [&[u8]; 4] = [b"Ada", b"Bo", b"Cy", b"Di"];
    let mut slots = Vec::new();
    let mut tickets: Vec<Vec<u8>> = Vec::new();
    for (k, name) in names.into_iter().enumerate() {
        let now = opened + 400 * k as u64;
        let answer = rooms
            .join(now, "arena", &join_with(b"CYKEL", setup, false, name))
            .unwrap();
        home.advance((now - opened) as i64);
        let slot = home.join_with(name, Some(setup)).unwrap();
        assert_eq!(answer[TICKET], slot as u8);
        slots.push(slot);
        tickets.push(answer[..TICKET].to_vec());
    }
    let n = slots.len();
    let mut worlds: Vec<Option<wire::World>> = vec![None; n];
    let mut dice = Dice(88);
    let mut seq = vec![0u16; n];
    // Where each was a while ago, and when; and a way of its own to go
    // until then, when it was stuck.
    let mut was: Vec<((i32, i32), i64)> = vec![((0, 0), 0); n];
    let mut astray: Vec<(u8, i64)> = vec![(0, 0); n];
    let mut rode = [false; arena_rules::SLOTS];
    let (mut riding_answers, mut got_on) = (0u32, 0u32);
    let mut now = opened + 400 * n as u64;
    while now < opened + 300_000 {
        now += 5 + dice.below(30);
        let who = dice.below(n as u64) as usize;
        let room_now = (now - opened) as i64;
        let mut inputs: Vec<Input> = Vec::new();
        let next = |seq: &mut Vec<u16>| {
            seq[who] = seq[who].wrapping_add(1);
            seq[who]
        };
        if let Some(w) = &worlds[who] {
            let me = &w.fig[slots[who]];
            let p = me.course.b.p;
            if me.alive() {
                if room_now - was[who].1 > 1_500 {
                    let (dx, dy) = (
                        i64::from(p.0 - was[who].0 .0),
                        i64::from(p.1 - was[who].0 .1),
                    );
                    if dx * dx + dy * dy < i64::from(arena_rules::geo::M / 2).pow(2) {
                        astray[who] = (dice.below(256) as u8, room_now + 1_200);
                    }
                    was[who] = (p, room_now);
                }
                let near = w.drops[..w.n_drops]
                    .iter()
                    .filter(|d| d.weapon == arena_rules::weapons::gear::BIKE)
                    .min_by_key(|d| {
                        let (dx, dy) = (i64::from(d.p.0 - p.0), i64::from(d.p.1 - p.1));
                        dx * dx + dy * dy
                    });
                let mut dir = dice.below(256) as u8;
                if me.riding() {
                    match dice.below(60) {
                        0 => inputs.push(Input::Drop {
                            seq: next(&mut seq),
                        }),
                        1 => inputs.push(Input::Hand {
                            seq: next(&mut seq),
                            slot: 2,
                        }),
                        2..=4 => inputs.push(Input::Shot {
                            seq: next(&mut seq),
                            t: room_now - dice.below(200) as i64,
                            yaw: dice.below(65_536) as u16,
                            pitch: 0,
                            force: 0,
                        }),
                        _ => {}
                    }
                } else if let Some(d) = near {
                    if arena_rules::drops::within(p, me.course.b.z, d) {
                        inputs.push(Input::Pick {
                            seq: next(&mut seq),
                            id: d.id,
                        });
                        got_on += 1;
                    }
                    let yaw =
                        arena_rules::trig::yaw_of(i64::from(d.p.0 - p.0), i64::from(d.p.1 - p.1));
                    dir = ((u32::from(yaw) + 128) >> 8) as u8;
                }
                if astray[who].1 > room_now {
                    dir = astray[who].0;
                }
                inputs.push(Input::Move {
                    seq: next(&mut seq),
                    t: room_now - dice.below(100) as i64,
                    dir,
                    moving: true,
                    walking: dice.below(8) == 0,
                    duck: dice.below(8) == 0,
                    jump: dice.below(10) == 0,
                    sprint: false,
                    slide: dice.below(8) == 0,
                });
            }
        }
        let aim = (dice.below(65_536) as u16, 0);
        let mut ask = [0u8; wire::MAX_ASK];
        let len = wire::write_ask(aim, &inputs, &mut ask);
        let body = [&tickets[who][..], &ask[..len]].concat();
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
        for (j, f) in world.fig.iter().enumerate() {
            if f.present && f.riding() {
                rode[j] = true;
                riding_answers += 1;
            }
        }
        worlds[who] = Some(world);
    }
    let riders = rode.iter().filter(|r| **r).count();
    let census = rooms.census();
    println!(
        "{riders} rode, in {riding_answers} figures of answers; {got_on} asks to get on; the dearest call {} fuel",
        census.peak_fuel
    );
    assert_eq!(census.broken, 0);
    assert!(riders >= 2 && riding_answers >= 1_000, "{riders} rode");
}

/// Arena 34 (granskning 0121, fynd 1): three come into a race through the
/// server, the first rides and the second behind it, the third rides
/// another bike; the first goes before the lights go green, and the two
/// left ride with a bot each.
/// From the next line on the ground they ride one bike, the server
/// knowing each by the place it came in at: every answer of the built
/// module is the bytes of the rules here, each one's view says its seat,
/// and nothing closes the room.
#[test]
fn two_left_apart_in_a_race_ride_one_bike_through_the_server() {
    let setup = Setup {
        mode: mode::RACE,
        map: race_map("Virveln"),
        bots: 1,
        fill: true,
        takeover: false,
    };
    let mut rooms = Rooms::new(Limits::default(), counting()).unwrap();
    rooms.add_module("arena", &module()).unwrap();
    let mut twin = counting();
    let mut seed = [0u8; 8];
    twin(&mut seed);
    let mut home = State::new();
    home.open(u64::from_le_bytes(seed));
    let opened = 3_600_000u64;
    let mut tickets = Vec::new();
    for (k, name) in [&b"Ada"[..], b"Bo", b"Cy"].into_iter().enumerate() {
        let now = opened + 400 * k as u64;
        let answer = rooms
            .join(now, "arena", &join_with(b"PAR", setup, false, name))
            .unwrap();
        home.advance((now - opened) as i64);
        let slot = home.join_with(name, Some(setup)).unwrap();
        assert_eq!(usize::from(answer[TICKET]), slot);
        tickets.push((slot, answer[..TICKET].to_vec()));
    }
    assert_eq!([tickets[0].0, tickets[1].0, tickets[2].0], [0, 1, 2]);
    let now = opened + 1_200;
    rooms.leave(now, "arena", &tickets[0].1).unwrap();
    home.advance((now - opened) as i64);
    home.leave(0);
    let bike = |s: &State, slot: usize| arena_rules::race::bike_of(s.seat_of(slot));
    let (bo, cy) = (tickets[1].0, tickets[2].0);
    assert_ne!(bike(&home, bo), bike(&home, cy), "apart");
    let mut now = now;
    let mut met = None;
    let mut seq = 0u16;
    while now < opened + 180_000 && met.is_none_or(|t| now < t + 10_000) {
        now += 97;
        for &(slot, ref ticket) in &tickets[1..] {
            seq = seq.wrapping_add(1);
            let room_now = (now - opened) as i64;
            let inputs = [Input::Move {
                seq,
                t: room_now,
                dir: 0,
                moving: false,
                walking: false,
                duck: false,
                jump: false,
                sprint: false,
                slide: false,
            }];
            let mut ask = [0u8; wire::MAX_ASK];
            let n = wire::write_ask((0, 0), &inputs, &mut ask);
            let answer = rooms
                .sync(now, "arena", &[&ticket[..], &ask[..n]].concat())
                .unwrap();
            home.advance(room_now);
            home.input(slot, inputs[0]);
            home.input(slot, Input::Aim { yaw: 0, pitch: 0 });
            let mut expected = [0u8; wire::MAX_VIEW];
            let m = wire::write_view(&home, slot as u8, &mut expected);
            assert_eq!(answer, &expected[..m], "at {now} for place {slot}");
            let world = wire::read_view(&answer).unwrap();
            assert_eq!(usize::from(world.you), home.seat_of(slot));
        }
        if met.is_none() && bike(&home, bo) == bike(&home, cy) {
            met = Some(now);
        }
    }
    assert!(met.is_some(), "the two never rode one bike");
    let census = rooms.census();
    assert_eq!((census.rooms, census.players, census.broken), (1, 2, 0));
}
