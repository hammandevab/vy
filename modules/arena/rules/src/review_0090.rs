//! Granskning 0090 (Arena 19, PR 45): the maps without height are taken
//! away, and one map is left in each game.
//!
//! Written by the reviewer, who did not write the code. A test that is
//! red on the branch as reviewed is ignored and names its finding in
//! `docs/reviews/0090-banor.md`.

use crate::*;

/// Map `name`'s number.
fn map_of(name: &str) -> u8 {
    maps::MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

/// The maps are the three the owner kept, one for each game, in the
/// order the branch gives them, and each game's first, next and only
/// map is its own: `first_for` and `next_for` never lead to another
/// game's map, nor out of the list. (Green.)
#[test]
fn review_0090_one_map_for_each_game_and_the_turn_stays_on_it() {
    let names: Vec<&str> = maps::MAPS.iter().map(|m| m.name).collect();
    // (Gården since Arena 26, the map of the game of the flag; Fabriken
    // since Arena 28, a second map of the game where one team puts out
    // the other, which goes in turn with Kanalen; Djungeln since Arena
    // 29, a second of the zone game, in turn with Varvet; Fjället since
    // Arena 30, a second of the game where the last one standing wins,
    // in turn with Staden; Skärgården since Arena 31, a second of the
    // game of the flag, in turn with Gården; Virveln since Arena 32, the
    // race's; Lavinen since Arena 33, a second of the race, in turn with
    // Virveln.)
    assert_eq!(
        names,
        [
            "Kanalen",
            "Varvet",
            "Staden",
            "Gården",
            "Fabriken",
            "Djungeln",
            "Fjället",
            "Skärgården",
            "Virveln",
            "Lavinen"
        ]
    );
    for (game, of) in [
        (mode::OUT, &["Kanalen", "Fabriken"][..]),
        (mode::ZONES, &["Varvet", "Djungeln"][..]),
        (mode::LAST, &["Staden", "Fjället"][..]),
        (mode::FLAG, &["Gården", "Skärgården"][..]),
        (mode::RACE, &["Virveln", "Lavinen"][..]),
    ] {
        let ks: Vec<u8> = of.iter().map(|n| map_of(n)).collect();
        assert_eq!(maps::for_game(game).collect::<Vec<_>>(), ks);
        assert_eq!(maps::first_for(game), ks[0]);
        for from in 0..=255u8 {
            let next = maps::next_for(game, from);
            assert!(ks.contains(&next), "{game} after {from}");
            // Each in turn: from one of the game's maps to the next.
            if let Some(i) = ks.iter().position(|&k| k == from % maps::MAPS.len() as u8) {
                assert_eq!(next, ks[(i + 1) % ks.len()], "{game} after {from}");
            }
        }
    }
}

/// A setup that names a map by its number before the branch (8 Kanalen,
/// 9 Varvet, 10 Staden, or one of the eight taken away) is no map now:
/// the room plays the game's own map in its place, and never another
/// game's. (Green: `Setup::clean` makes it `ANY_MAP`.)
#[test]
fn review_0090_an_old_map_number_is_each_in_turn() {
    for game in [mode::OUT, mode::ZONES, mode::LAST] {
        for old in 3..=10u8 {
            // (Fabriken, 4, is one of the maps of the game where one team
            // puts out the other since Arena 28.)
            if usize::from(old) < maps::MAPS.len() && maps::MAPS[usize::from(old)].plays(game) {
                continue;
            }
            let s = Setup {
                mode: game,
                map: old,
                bots: 1,
                fill: true,
                takeover: true,
            }
            .clean();
            assert_eq!(s.map, ANY_MAP, "{game} {old}");
            let mut st = State::new();
            st.open(1);
            st.join_with(b"Prov", Some(s)).unwrap();
            assert!(st.the_map().plays(game), "{game} {old}");
        }
    }
}

/// Finding 3. The list of rooms a server gives a page (`wire::write_info`)
/// says a room's map by its number, and the numbers have new meanings,
/// but the list's own version (`wire::INFO_VERSION`) is still 1. A page
/// of version 15 (one kept from before, or a server not yet updated)
/// reads the list as its own and names the maps by its own list: a room
/// of the last one standing on Staden (2) is shown as on Ruinen, one on
/// Kanalen (0) as on Hamnen, one on Varvet (1) as on Kvarteret. With a
/// new version it would show such a room without a map, as it shows a
/// room it cannot read. (Red: the version is the one before.)
#[test]
fn review_0090_the_list_of_rooms_says_the_new_numbers_in_a_new_version() {
    // The maps as a page of version 15 has them, in order.
    const BEFORE: [&str; 11] = [
        "Hamnen",
        "Kvarteret",
        "Ruinen",
        "Bangården",
        "Lagret",
        "Borgen",
        "Byn",
        "Bruket",
        "Kanalen",
        "Varvet",
        "Staden",
    ];
    let mut s = State::new();
    s.open(1);
    s.join_with(
        b"Prov",
        Some(Setup {
            mode: mode::LAST,
            map: map_of("Staden"),
            bots: 1,
            fill: true,
            takeover: true,
        }),
    )
    .unwrap();
    let mut info = [0u8; wire::INFO_BYTES];
    wire::write_info(&s, &mut info);
    // A page of version 15 reads it when its first byte is 1.
    let read_before = info[0] == 1;
    let named = BEFORE[usize::from(info[2])];
    assert!(
        !read_before,
        "a page of version 15 lists this room on Staden as on {named}"
    );
}

/// Finding 4. On the branch the reviewer test of granskning 0064, "a
/// question full of setups in turn does not close the room", names
/// three bots and two in turn. The room keeps at most two
/// (`Setup::clean`), so every setup in it is the one the room already
/// plays, and none starts a match: the test asks nothing of the room any
/// more. Before the branch it named the zone game's two maps in turn,
/// and each setup started a match. (Red: the two setups are one.)
///
/// (Since the finding the test names one bot and two in turn, and this
/// test does as it does.)
#[test]
fn review_0090_the_setups_the_test_of_0064_names_in_turn_are_two() {
    let map = maps::for_game(mode::ZONES).last().unwrap();
    let setup = |bots| {
        Setup {
            mode: mode::ZONES,
            map,
            bots,
            fill: true,
            takeover: true,
        }
        .clean()
    };
    // As `hosted_on_the_zone_map` in crates/vy-room/tests/arena.rs.
    let hosted = setup(2);
    assert_ne!(setup(1), setup(2), "the two setups in turn");
    assert!(
        setup(1) != hosted || setup(2) != hosted,
        "one of them is something else than what is played"
    );
}

/// A bot of the last one standing on Staden, with nothing but its knife,
/// put at `from` with only a rifle lying at `at` and everyone else
/// standing still (as `review_0074::a_bot_fetches`): whether it has the
/// rifle within `ms`, and where it stands then.
fn a_bot_fetches(at: byn::Spot, from: geo::P, away: geo::P, ms: i64) -> (bool, geo::P) {
    let k = map_of("Staden");
    let mut s = State::new();
    s.open(1);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: k,
                bots: 1,
                fill: true,
                takeover: true,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    let b = (0..SLOTS).find(|&i| i != me && s.fig[i].bot).unwrap();
    s.drops = [drops::Drop::NONE; drops::DROPS];
    let w = weapons::get(weapons::RIFLE);
    s.drops[0] = drops::Drop {
        id: 1,
        weapon: weapons::RIFLE,
        mag: w.magazine,
        spare: w.spare,
        by: NOBODY,
        t: s.t,
        p: at,
    };
    for j in 0..SLOTS {
        if j != b {
            s.fig[j].mind.think_at = i64::MAX;
            s.fig[j].trigger = false;
        }
    }
    s.place(me, away, 0);
    s.place(b, from, 0);
    let start = s.t;
    while s.t < start + ms {
        let t = s.t + 100;
        s.advance(t);
        if s.fig[b].primary == weapons::RIFLE {
            return (true, s.fig[b].pos(s.t));
        }
    }
    (false, s.fig[b].pos(s.t))
}

/// Finding 5. The branch's port of granskning 0074's test to Staden
/// (`review_0074_a_bot_reaches_every_weapon_it_goes_for`) knows of one
/// place a bot does not reach and leaves it out: the weapon upstairs in
/// the westmost house south of the main street (loot 17), for a bot sent
/// from 8 m south of it. It is not of the branch: at `f10a73c` the same
/// test on Staden misses it from the south and from the north. Here it
/// is given two minutes, not thirty seconds, and still stands outside,
/// south of the house. A green test that leaves it out hides it from the
/// backlog (`cargo test -- --ignored`); this one keeps it there.
#[test]
#[ignore = "granskning 0090, fynd 5"]
fn review_0090_a_bot_sent_from_the_south_gets_the_weapon_upstairs_in_the_westmost_house() {
    let k = map_of("Staden");
    let c = maps::get(k).loot[17];
    assert_eq!(c.at, (-573 * M / 10, -215 * M / 10, 60 * M / 20));
    let from = (c.at.0, c.at.1 - 8 * M);
    let away = (56 * M, 56 * M);
    let (got, p) = a_bot_fetches(c.at, from, away, 120_000);
    assert!(got, "after two minutes the bot stands at {p:?}");
}

/// What the branch's new marks before the tables did to the bots on
/// Staden: in 64 games of bots, two minutes each, as many go up to the
/// height and come down from it as before, within a third. (At `f10a73c`,
/// 699 places of the ways: 65 went up and 89 came down; the branch has
/// 717 places, and its own test needed eight games in place of three
/// to see one go up.) Printed: how many.
#[test]
fn review_0090_bots_on_staden_go_up_to_the_height_about_as_often_as_before() {
    let k = map_of("Staden");
    let height = crate::staden::HEIGHT * byn::Z;
    let edge = 140 * byn::T;
    let (mut up, mut down) = (0u32, 0u32);
    for seed in 0..64u64 {
        let mut s = State::new();
        s.open(seed);
        s.join_with(
            b"Ett",
            Some(Setup {
                mode: mode::LAST,
                map: k,
                bots: 1,
                fill: true,
                takeover: true,
            }),
        )
        .unwrap();
        let mut woke: [Option<bool>; SLOTS] = [None; SLOTS];
        let mut now = 0;
        while now < 120_000 {
            now += 250;
            s.advance(now);
            for (i, f) in s.fig.iter().enumerate() {
                if !f.present || !f.alive || !f.bot {
                    continue;
                }
                let b = f.body(now);
                let high = b.p.1 > edge && b.z >= height - M / 2 && !b.air;
                let low = b.z < M && !b.air;
                match woke[i] {
                    None if high || low => woke[i] = Some(high),
                    Some(false) if high => {
                        up += 1;
                        woke[i] = Some(true);
                    }
                    Some(true) if low && b.p.1 < edge => {
                        down += 1;
                        woke[i] = Some(false);
                    }
                    _ => {}
                }
            }
        }
    }
    std::println!("64 games: up {up}, down {down} (65 and 89 at f10a73c)");
    assert!(
        up * 3 >= 65 * 2 && down * 3 >= 89 * 2,
        "up {up}, down {down}"
    );
}

/// Finding 7. The maps left use two of the page's eight lights (its
/// themes: 0 the harbour's morning on Varvet, 1 the town's afternoon on
/// Kanalen and Staden). The other six (`three::weather`, `look_of`,
/// `shade_of`, `grade_of`, `models::horizon`, `sound::ground_of`, the
/// small map's floor) are kept with nothing that draws them, and with
/// them the package's sand and grass, the floors of four of them, which
/// nothing else of the page lays: 1.1 MB of the package. And every look
/// of the rules is still made by some solid of the three maps. (Green:
/// it shows the state.)
#[test]
fn review_0090_the_maps_use_two_of_the_eight_lights() {
    let mut themes: Vec<u8> = maps::MAPS.iter().map(|m| m.theme).collect();
    themes.sort_unstable();
    themes.dedup();
    // (And since Arena 26 a third, 6, the village's summer day and its
    // grass, on Gården; since Arena 28 a fourth, 8, the inside of the
    // hall, on Fabriken; since Arena 29 a fifth, 9, the jungle's damp
    // heat, on Djungeln; since Arena 30 a sixth, 10, the mountain's
    // snow, on Fjället; since Arena 31 a seventh, 11, a summer's evening
    // on the sea, on Skärgården; since Arena 32 an eighth, 12, an
    // evening at the speedway, on Virveln; since Arena 33 a ninth, 13,
    // the polar twilight in the snow, on Lavinen.)
    assert_eq!(themes, [0, 1, 6, 8, 9, 10, 11, 12, 13]);
    for l in 0..maps::look::LOOKS as u8 {
        let used = maps::MAPS
            .iter()
            .any(|m| m.solids.iter().any(|s| s.look == l));
        let ramp = maps::look::ramp(l).is_some();
        assert!(used || ramp, "look {l}");
    }
}
