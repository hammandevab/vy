//! The store against the mock host, which holds 64 MiB of models as the
//! client does, with the bodies of an example page. What a step costs is
//! measured in the client (`docs/notes/laddaren.md`), not here.

use super::*;
use crate::figure::{Figure, Things};
use crate::load::ALL;
use crate::m3::Mesh;
use crate::mock;
use std::vec::Vec;

const MENU: u32 = 0;
const SAND: u32 = 1;
const DEEP: u32 = 2;
const NO_IMAGE: ResourceId = ResourceId(0);
static WARES: [Ware; 4] = [
    Ware::file("hero", ResourceId(1), NO_IMAGE, ALL),
    Ware::file("crab", ResourceId(2), NO_IMAGE, 1 << SAND),
    Ware::file("whale", ResourceId(3), NO_IMAGE, 1 << DEEP),
    Ware::file("arch", ResourceId(4), NO_IMAGE, 1 << SAND | 1 << DEEP),
];

fn served() {
    mock::reset();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (id, name) in (1..).zip(["hjalte", "krabba", "val", "valv"]) {
        let dir = if name == "hjalte" {
            "modules/kulle/res"
        } else {
            "conformance/figurer"
        };
        let path = root.join(dir).join(name).with_extension("vyt");
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        mock::with(|h| h.files.insert(id, bytes));
    }
}

/// All of the place one is at: what each frame took on.
fn takes(s: &mut Store) -> Vec<u32> {
    let mut frames = Vec::new();
    let mut share = s.share();
    while !s.is_there() {
        let spent = s.frame(0).unwrap();
        assert!(spent > 0, "it stands still after {frames:?}");
        assert!(s.share() >= share && s.share() <= 1.0);
        share = s.share();
        frames.push(spent);
    }
    assert_eq!(s.share(), 1.0);
    frames
}

#[test]
fn a_place_is_loaded_in_frames_that_have_room() {
    served();
    let mut s = Store::new(&WARES);
    assert!(!s.is_there() && s.share() == 0.0 && s.body("hero").is_none());
    let menu = takes(&mut s);
    assert!(s.body("crab").is_none() && s.has(MENU) && !s.has(SAND));
    s.goes(SAND);
    let sand = takes(&mut s);
    for frames in [&menu, &sand] {
        assert!(frames.iter().all(|f| *f <= A_FRAME), "{frames:?}");
        // And they are filled: one more than there would be of full ones.
        let all: u32 = frames.iter().sum();
        assert!(frames.len() as u32 <= all / A_FRAME + 2, "{frames:?}");
    }
    // Nothing is left to do, and a name no one has is no body.
    assert_eq!(s.frame(0), Ok(0));
    assert!(s.body("troll").is_none());
}

/// The client holds two places' bodies only one at a time: each place has
/// what it needs however one goes round, and never more is held.
#[test]
fn however_one_goes_round_there_is_room() {
    served();
    let mut all = Store::new(&WARES);
    let mut need = 0;
    for place in [MENU, SAND, DEEP] {
        all.goes(place);
        takes(&mut all);
        need = need.max(all.bytes(place));
    }
    mock::with(|h| h.models.clear());
    let mut s = Store::new(&WARES).at_most(need);
    let mut seed = 5u32;
    for turn in 0..60 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        s.goes((seed >> 9) % 3);
        // Now and then one turns back before all of it is there.
        if turn % 4 == 3 {
            s.frame(0).unwrap();
            continue;
        }
        while !s.is_there() {
            assert!(s.frame(0).unwrap() > 0);
            assert!(m3::held() <= need, "{} of {need}", m3::held());
        }
    }
    // A byte less, and the place that needs the most is told of, not
    // tried for ever.
    mock::with(|h| h.models.clear());
    let mut s = Store::new(&WARES).at_most(need - 1);
    let refused = [SAND, DEEP].into_iter().any(|place| {
        s.goes(place);
        (0..60).any(|_| s.frame(0) == Err(VyError::Quota))
    });
    assert!(refused);
}

/// What is made of a body is good for as long as the page lives: it draws
/// nothing while its models are let go of, and all of itself after.
#[test]
fn a_figure_outlives_its_models() {
    served();
    let mut s = Store::new(&WARES);
    s.goes(SAND);
    takes(&mut s);
    let mut crab = Figure::of(s.body("crab").unwrap());
    crab.go(crab.asset().rest(), 1.0, Mesh::IDENTITY);
    let at = [(Mesh::IDENTITY, [1.0; 3]), (Mesh::IDENTITY, [0.5; 3])];
    let arch = Things::of(s.body("arch").unwrap(), at.to_vec());
    let drawn = |crab: &Figure, arch: &Things| {
        mock::with(|h| h.ops.clear());
        let mut f = crate::Frame::begin();
        f.scene(&crate::figure_tests::scene()).unwrap();
        arch.draw(&mut f).unwrap();
        crab.bends(&mut f, [1.0; 3]).unwrap();
        f.end().unwrap();
        mock::with(|h| h.ops.len())
    };
    let whole = drawn(&crab, &arch);
    assert!(whole >= 5, "{whole}");
    // No room for both: the crab goes, and the arch, which both need, stays.
    s.most = m3::held() + 1000;
    s.goes(DEEP);
    takes(&mut s);
    assert!(!crab.ready());
    let less = drawn(&crab, &arch);
    assert!(less > 2 && less < whole, "{less} of {whole}");
    s.goes(SAND);
    takes(&mut s);
    assert!(crab.ready() && drawn(&crab, &arch) == whole);
}

/// A file on its way from the site holds up what is made of it and nothing
/// else (SPEC-M.4.1).
#[test]
fn a_file_that_has_not_come_does_not_stop_the_others() {
    served();
    mock::with(|h| h.coming.insert(1));
    let mut s = Store::new(&WARES);
    s.goes(SAND);
    while s.frame(0).unwrap() > 0 {}
    assert!(!s.is_there() && s.body("hero").is_none() && s.body("crab").unwrap().ready());
    mock::with(|h| h.coming.clear());
    takes(&mut s);
    assert!(s.is_there());
}

/// Ahead of time a place gets what there is room for, and nothing one sees
/// is let go of for it.
#[test]
fn ahead_takes_only_what_there_is_room_for() {
    served();
    let mut s = Store::new(&WARES);
    s.goes(SAND);
    takes(&mut s);
    s.most = m3::held();
    let drawn = 4_000_000;
    let mut frames = 0;
    while s.body("whale").is_none() {
        let spent = s.ahead(DEEP, drawn).unwrap();
        assert!((drawn..=A_FRAME).contains(&spent));
        frames += 1;
        assert!(frames < 100);
    }
    // Read and ready to go to the client, which has no room.
    for _ in 0..5 {
        assert_eq!(s.ahead(DEEP, drawn), Ok(drawn));
    }
    assert!(s.is_there() && !s.has(DEEP));
    s.goes(DEEP);
    let frames = takes(&mut s);
    assert!(frames.len() <= 2, "{frames:?}");
}

/// A client that says a frame was too much gets less in each, and the page
/// still comes there.
#[test]
fn a_frame_too_much_makes_the_next_ones_smaller() {
    served();
    let mut s = Store::new(&WARES);
    let before = takes(&mut s).len();
    let mut s = Store::new(&WARES);
    for _ in 0..50 {
        s.too_much();
    }
    let after = takes(&mut s);
    assert!(after.len() > 2 * before, "{after:?}");
    // What is heavier than such a frame is still done, alone.
    assert!(after.iter().all(|f| *f < A_FRAME));
}

/// What is no body is told of, and what is in the module needs no file.
#[test]
fn bytes_in_the_module_and_bytes_that_are_none() {
    mock::reset();
    let mut s = Store::new(&[Ware::here("no", b"VYT0", NO_IMAGE, ALL)]);
    assert_eq!(s.frame(0), Err(VyError::Arg));
    let mut s = Store::new(&[Ware::file("no", ResourceId(9), NO_IMAGE, ALL)]);
    assert_eq!(s.frame(0), Err(VyError::Resource));
    let mut none = Store::new(&[]);
    assert!(none.is_there() && none.share() == 1.0 && none.frame(0) == Ok(0));
}

/// However much the page draws while it loads, it comes there, and never with
/// two frames in a row that take more than a frame has.
#[test]
fn a_page_that_draws_much_still_comes_there() {
    for (drawn, slower) in [
        (100_000, 0),
        (3_500_000, 0),
        (7_000_000, 0),
        (3_500_000, 60),
    ] {
        served();
        let mut s = Store::new(&WARES);
        s.goes(SAND);
        for _ in 0..slower {
            s.too_much();
        }
        let (mut frames, mut was) = (0, 0);
        while !s.is_there() {
            let spent = s.frame(drawn).unwrap();
            assert!(spent <= BUDGET || was <= BUDGET, "two in a row: {was}");
            was = spent;
            frames += 1;
            assert!(frames < 400, "{drawn} {slower}: {}", s.share());
        }
        assert_eq!(s.too_heavy().count(), 0);
    }
}
