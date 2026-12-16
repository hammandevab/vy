//! Granskning 0090 (Arena 19, PR 45): the maps without height are taken
//! away, and one map is left in each game.
//!
//! Written by the reviewer, who did not write the code. A test that is
//! red on the branch as reviewed is ignored and names its finding in
//! `docs/reviews/0090-banor.md`.

use crate::menu;
use crate::models;
use crate::three::Three;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::maps::{self, MAPS};
use arena_rules::{mode, State};

/// The zones' letters of map `k` as the page lays them (`Job::Marks`),
/// where the zone game is played there.
fn letters(k: usize) -> Option<[[f32; 2]; 2]> {
    let z = MAPS[k].zones;
    let at = |p: (i32, i32)| [models::metres(p.0), models::metres(p.1)];
    MAPS[k].plays(mode::ZONES).then(|| [at(z[0]), at(z[1])])
}

/// Finding 1. What is painted on the ground (`models::markings`) is
/// chosen by the map's number, and the numbers have new meanings: map 0
/// was Hamnen and is Kanalen, map 1 was Kvarteret and is Varvet. So
/// Kanalen has Hamnen's yellow lanes and bars painted across it (two of
/// them are seen in the canal's bed in `arena-1280x800@1-kanalen`), and
/// Varvet has Kvarteret's street dashes and crossings (seen on the floor
/// under the ship in `arena-1280x800@1-varvet`), and its zone letters
/// in Kvarteret's pale paint. Before the branch Kanalen (8), Varvet (9)
/// and Staden (10) had nothing painted but Varvet's letters, in ochre:
/// what `markings` gives a number it does not know. (Red on Kanalen and
/// Varvet.)
#[test]
fn review_0090_nothing_but_the_zone_letters_is_painted_on_the_maps_left() {
    let mut wrong = Vec::new();
    for (k, map) in MAPS.iter().enumerate() {
        let drawn = models::markings(k, letters(k));
        let before = models::markings(usize::MAX, letters(k));
        if drawn.to_bytes() != before.to_bytes() {
            wrong.push(alloc::format!(
                "{}: {} triangles painted, {} before the branch",
                map.name,
                drawn.triangles(),
                before.triangles()
            ));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// The number of frames the page takes to build what the map it begins
/// on is drawn with, one model a frame as it does under the start menu
/// (`Three::build`), before it asks its server for a room.
fn frames_to_build_the_first_map() -> u32 {
    let first = usize::from(maps::first_for(mode::OUT));
    let mut three = Three::new();
    let mut n = 0;
    while !three.ready(first) {
        assert!(three.build(first, false).unwrap(), "something left");
        n += 1;
        assert!(n < 1_000);
    }
    n
}

/// The frames case `name` of `conformance/cases.toml` runs.
fn frames_of_case(cases: &str, name: &str) -> u32 {
    let head = alloc::format!("name = \"{name}\"");
    let at = cases
        .find(&head)
        .unwrap_or_else(|| panic!("no case {name}"));
    let rest = &cases[at..];
    let line = rest
        .lines()
        .find(|l| l.starts_with("frames = "))
        .expect("frames");
    line["frames = ".len()..].trim().parse().unwrap()
}

/// Finding 2. Kanalen, the map the page begins on since the branch,
/// takes more frames to build than Hamnen did (56 against 50, the
/// author's note), and the page asks its server for a room only when it
/// is built. The cases that go into a room were given ten frames more;
/// two that do not were not:
///
/// - `arena-1280x800@1-nekad` (no server: Enter, and the box that says
///   the page does not reach it) ends at frame 55, while the page still
///   says "Ansluter ..." and has not asked: the box is not drawn, and the
///   branch took its text out of the expected tree
///   (`conformance/semantic/arena-nekad.json`). The case no longer
///   shows what it is for.
/// - `arena-1280x800@1` ("the start menu over the map the page begins
///   on, seen from above") ends at frame 53, before the map is built:
///   the menu stands on an empty dark background.
///
/// (Red: both cases end before the map is built, and the tree has no
/// such text.)
#[test]
fn review_0090_the_cases_before_a_room_run_until_the_first_map_is_built() {
    let built = frames_to_build_the_first_map();
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance");
    let cases = std::fs::read_to_string(alloc::format!("{root}/cases.toml")).unwrap();
    let mut short = Vec::new();
    for name in ["arena-1280x800@1", "arena-1280x800@1-nekad"] {
        let frames = frames_of_case(&cases, name);
        // (The first frame shows the menu, Enter comes after it, and the
        // frame after the last model asks; two to see what came of it.)
        if frames < built + 3 {
            short.push(alloc::format!("{name}: {frames} frames"));
        }
    }
    let tree: String =
        std::fs::read_to_string(alloc::format!("{root}/semantic/arena-nekad.json")).unwrap();
    let says = tree.contains("behöver nå sin server");
    assert!(
        short.is_empty() && says,
        "the first map is built in {built} frames; {short:?}; the tree of `nekad` says the page \
         does not reach its server: {says}"
    );
}

/// What the page builds before it asks for a room, counted: Kanalen
/// takes 56 frames (Hamnen, the first map before the branch, took
/// fewer: the cases waited 50). Printed. (Green.) Since finding 1 was
/// set right 55: Kanalen's paint, which was Hamnen's lanes, is no more.
#[test]
fn review_0090_the_first_map_is_built_in_56_frames() {
    let built = frames_to_build_the_first_map();
    std::println!("the first map is built in {built} frames");
    assert_eq!(built, 55);
}

/// Finding 6 (the owner's decision). The room's own menu ("Eget rum")
/// and the pause menu still offer "Alla i tur" beside each game's one
/// map, and the page keeps which of the two was chosen. Both make the
/// same room: a room of each choice plays the same map, match after
/// match. (Green: it shows that the choice does nothing while a game
/// has one map.)
#[test]
fn review_0090_each_in_turn_and_the_one_map_are_the_same_room() {
    // (Utslagning has two maps since Arena 28, Zoner since Arena 29,
    // Sist kvar since Arena 30 and Flaggan since Arena 31: "Alla i tur"
    // goes from one to the other, and a map chosen stays.)
    for (game, mode) in [
        (0, mode::OUT),
        (1, mode::ZONES),
        (2, mode::LAST),
        (3, mode::FLAG),
    ] {
        assert_eq!(menu::maps_of(game).len(), 2, "game {game}");
        let mut s = State::new();
        s.open(7);
        s.join_with(b"Prov", Some(menu::setup_of(game, 0, 2, true)))
            .unwrap();
        assert_ne!(maps::next_for(mode, s.map), s.map, "in turn");
        for map in 1..=2 {
            let setup = menu::setup_of(game, map, 2, true);
            let mut s = State::new();
            s.open(7);
            s.join_with(b"Prov", Some(setup)).unwrap();
            assert_eq!(s.map, setup.map);
        }
    }
    // (No game has one map since Arena 31.)
    for game in (0..4).filter(|&g| menu::maps_of(g).len() == 1) {
        let mut played = Vec::new();
        for map in 0..=1 {
            let setup = menu::setup_of(game, map, 2, true);
            let mut s = State::new();
            s.open(7);
            s.join_with(b"Prov", Some(setup)).unwrap();
            // The map now, and the one the next match turns to.
            played.push((s.map, maps::next_for(setup.mode, s.map)));
        }
        assert_eq!(played[0], played[1], "game {game}");
        assert_eq!(played[0].0, played[0].1, "game {game}");
    }
}
