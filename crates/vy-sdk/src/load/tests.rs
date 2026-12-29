//! The loader's own rules, without a page: what is loaded when, and what is
//! let go of.

use super::*;
use std::vec::Vec;

const M: u32 = 1_000_000;
const MIB: u32 = 1 << 20;
const MENU: u32 = 0;
const TOWN: u32 = 1;
const CAVE: u32 = 2;
const TOWER: u32 = 3;
const LIMITS: Limits = Limits {
    frame: 6 * M,
    held: 64 << 20,
};

const fn job(
    name: &'static str,
    places: Places,
    from: &'static [&'static str],
    parts: bool,
    mib: u32,
) -> Job {
    Job {
        name,
        places,
        from,
        parts,
        holds: mib * MIB,
        keeps: false,
    }
}
static JOBS: [Job; 11] = [
    job("people.bin", ALL, &[], true, 0),
    job("people", ALL, &["people.bin"], false, 8),
    job("town.bin", 1 << TOWN, &[], true, 0),
    job("houses", 1 << TOWN, &["town.bin"], false, 20),
    job("street", 1 << TOWN, &["town.bin"], false, 12),
    job("rock.bin", 1 << CAVE | 1 << TOWER, &[], true, 0),
    job("rock", 1 << CAVE | 1 << TOWER, &["rock.bin"], false, 10),
    job("cave.bin", 1 << CAVE, &[], true, 0),
    job("cave", 1 << CAVE, &["cave.bin"], false, 22),
    job("tower.bin", 1 << TOWER, &[], true, 0),
    job("tower", 1 << TOWER, &["tower.bin", "rock"], false, 30),
];
const WEIGHTS: [(&str, u32); 11] = [
    ("tower", 5 * M),
    ("people.bin", 14 * M),
    ("people", 2 * M),
    ("town.bin", 9 * M),
    ("houses", 4 * M),
    ("street", M),
    ("rock.bin", M),
    ("rock", 3 * M),
    ("cave.bin", 4 * M),
    ("cave", 5 * M),
    ("tower.bin", 7 * M),
];

fn loader() -> Loader {
    Loader::new(&JOBS, &WEIGHTS, LIMITS).expect("a list")
}

/// All of `place`: what each frame came to, and what was finished in order.
fn takes(l: &mut Loader, place: u32) -> (Vec<u32>, Vec<usize>) {
    let (mut frames, mut done) = (Vec::new(), Vec::new());
    while !l.is_there(place) {
        l.begins(0);
        while let Some(step) = l.next(place, |_| true) {
            l.did(step);
            if step.to == 1000 {
                done.push(step.job);
            }
            assert!(l.held() <= LIMITS.held);
        }
        assert!(l.spent() > 0, "it stands still");
        frames.push(l.spent());
    }
    (frames, done)
}

#[test]
fn no_frame_takes_on_more_than_it_has() {
    let mut l = loader();
    for place in [MENU, TOWN, CAVE, TOWER] {
        l.goes(place);
        let (frames, _) = takes(&mut l, place);
        assert!(frames.iter().all(|f| *f <= LIMITS.frame), "{frames:?}");
    }
}

#[test]
fn frames_are_filled() {
    let mut l = loader();
    l.goes(TOWN);
    let (frames, _) = takes(&mut l, TOWN);
    // 30 M in all, and 6 in a frame.
    assert!((5..=7).contains(&frames.len()), "{frames:?}");
}

#[test]
fn the_menu_waits_for_no_other_place() {
    let mut l = loader();
    l.goes(MENU);
    let (_, done) = takes(&mut l, MENU);
    assert_eq!(done, [0, 1]);
    assert!(!l.is_there(TOWN));
    // What is there is not done again.
    l.goes(TOWN);
    let (_, done) = takes(&mut l, TOWN);
    assert_eq!(done, [2, 4, 3]);
}

#[test]
fn what_a_job_is_made_from_is_there_before_it() {
    for place in [TOWN, CAVE, TOWER] {
        let mut l = loader();
        l.goes(place);
        let (_, done) = takes(&mut l, place);
        for (at, k) in done.iter().enumerate() {
            for from in JOBS[*k].from {
                let of = |j: &usize| JOBS[*j].name == *from;
                assert!(done[..at].iter().any(of), "{}", JOBS[*k].name);
            }
        }
    }
}

#[test]
fn a_new_file_does_not_move_the_weights_of_the_others() {
    // The bug this is written for: one more job, first in the list.
    static MORE: [Job; 3] = [
        job("a-new-one", ALL, &[], false, 0),
        job("people.bin", ALL, &[], true, 0),
        job("people", ALL, &["people.bin"], false, 8),
    ];
    let mut l = Loader::new(&MORE, &WEIGHTS, LIMITS).expect("a list");
    assert_eq!(l.unweighed().collect::<Vec<_>>(), ["a-new-one"]);
    assert_eq!(l.weight(1), 14 * M);
    // And it has a frame of its own until someone has weighed it.
    l.begins(0);
    let first = l.next(MENU, |_| true).expect("a job");
    assert_eq!((first.job, first.weighs), (0, LIMITS.frame));
    l.did(first);
    assert_eq!(l.next(MENU, |_| true), None);
    assert_eq!(loader().unweighed().count(), 0);
}

#[test]
fn one_that_is_too_heavy_is_done_alone_and_told_of() {
    static ONE: [Job; 2] = [
        job("light", ALL, &[], false, 0),
        job("heavy", ALL, &[], false, 0),
    ];
    let mut l = Loader::new(&ONE, &[("light", M), ("heavy", 7 * M)], LIMITS).expect("a list");
    assert_eq!(l.too_heavy().collect::<Vec<_>>(), ["heavy"]);
    let (frames, _) = takes(&mut l, MENU);
    assert_eq!(frames, [M, 7 * M]);
}

#[test]
fn however_one_goes_round_there_is_room() {
    let mut l = loader();
    let mut seed = 9u32;
    for _ in 0..400 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let place = (seed >> 9) % 4;
        for k in l.goes(place) {
            assert!(JOBS[k].places >> place & 1 == 0 && JOBS[k].holds > 0);
        }
        // Now and then one turns back before all of it is there.
        if seed >> 20 & 3 == 0 {
            l.begins(0);
            if let Some(step) = l.next(place, |_| true) {
                l.did(step);
            }
            continue;
        }
        takes(&mut l, place);
        let there = JOBS.iter().zip(&l.state).filter(|j| *j.1 == State::There);
        let held: u64 = there.map(|j| u64::from(j.0.holds)).sum();
        assert_eq!(held, l.held());
    }
}

#[test]
fn no_more_is_dropped_than_must_be_and_the_longest_left_first() {
    let mut l = loader();
    l.goes(TOWN);
    takes(&mut l, TOWN);
    // 40 held, and the cave wants 32 more: 8 too much.
    assert_eq!(l.goes(CAVE), [3]);
    takes(&mut l, CAVE);
    assert_eq!(l.held(), 52 << 20);
    // The street has been left longest, then the cave.
    assert_eq!(l.goes(TOWER), [4, 8]);
    takes(&mut l, TOWER);
    // Going back reads its file again, for the page has not kept it.
    l.goes(TOWN);
    let (_, done) = takes(&mut l, TOWN);
    assert_eq!(done, [2, 4, 3]);
    // The other way round: by when it was left, not by its place in the list.
    let mut l = loader();
    for (place, dropped) in [(CAVE, &[][..]), (TOWN, &[6]), (TOWER, &[8, 3])] {
        assert_eq!(l.goes(place), dropped);
        takes(&mut l, place);
    }
}

#[test]
fn a_file_that_has_not_come_does_not_stop_the_others() {
    let mut l = loader();
    l.goes(CAVE);
    // The people's file is on its way.
    l.begins(0);
    while let Some(step) = l.next(CAVE, |k| k != 0) {
        // Neither that nor what is made from it.
        assert!(step.job > 1);
        l.did(step);
    }
    assert!(l.spent() > 0 && !l.is_there(CAVE));
    takes(&mut l, CAVE);
}

#[test]
fn ahead_takes_only_what_there_is_room_for() {
    let mut l = loader();
    l.goes(TOWN);
    takes(&mut l, TOWN);
    // A frame that is played has 2 M left.
    for _ in 0..200 {
        l.begins(4 * M);
        if let Some(step) = l.ahead(TOWER, |_| true) {
            assert!(step.weighs <= 2 * M);
            l.did(step);
        }
        assert!(l.is_there(TOWN) && l.held() <= LIMITS.held);
    }
    assert!(l.share(TOWER) > 0.5 && !l.is_there(TOWER));
    // Nor more than the client holds, however idle the frames are.
    for _ in 0..200 {
        l.begins(0);
        if let Some(step) = l.ahead(CAVE, |_| true) {
            l.did(step);
        }
    }
    assert!(l.is_there(TOWN) && !l.is_there(CAVE) && l.held() <= LIMITS.held);
}

#[test]
fn a_list_that_is_none_is_refused() {
    let bad = |jobs| Loader::new(jobs, &[], LIMITS).err();
    static TWICE: [Job; 2] = [job("a", 1, &[], false, 0), job("a", 2, &[], false, 0)];
    assert_eq!(bad(&TWICE), Some(Wrong::Twice("a")));
    static BEFORE: [Job; 1] = [job("a", 1, &["b"], false, 0)];
    assert_eq!(bad(&BEFORE), Some(Wrong::Before("a")));
    static WITHOUT: [Job; 2] = [job("a", 1, &[], false, 0), job("b", 3, &["a"], false, 0)];
    assert_eq!(bad(&WITHOUT), Some(Wrong::Without("b")));
    static MUCH: [Job; 2] = [job("a", 6, &[], false, 40), job("b", 4, &[], false, 30)];
    let much = Wrong::TooMuch {
        place: 2,
        holds: 70 << 20,
    };
    assert_eq!(bad(&MUCH), Some(much));
}

#[test]
fn the_share_grows_from_nothing_to_all() {
    let mut l = loader();
    l.goes(TOWER);
    let mut before = l.share(TOWER);
    assert_eq!(before, 0.0);
    while !l.is_there(TOWER) {
        l.begins(0);
        while let Some(step) = l.next(TOWER, |_| true) {
            l.did(step);
            assert!(l.share(TOWER) >= before);
            before = l.share(TOWER);
        }
    }
    assert!(before > 0.999);
}

/// What the page keeps is not read again: only the model is made anew.
#[test]
fn a_file_that_is_kept_is_read_once() {
    static KEPT: [Job; 3] = [
        Job::file("town.bin", 1 << TOWN),
        Job::model("houses", 1 << TOWN, &["town.bin"], 40 * MIB),
        Job::model("cave", 1 << CAVE, &[], 40 * MIB),
    ];
    let mut l = Loader::new(&KEPT, &[("town.bin", M), ("houses", M)], LIMITS).unwrap();
    l.goes(TOWN);
    assert_eq!(takes(&mut l, TOWN).1, [0, 1]);
    assert_eq!(l.goes(CAVE), [1]);
    takes(&mut l, CAVE);
    assert_eq!(l.goes(TOWN), [2]);
    assert_eq!(takes(&mut l, TOWN).1, [1]);
}

/// A client that says a frame was too much gets less in each, but the page
/// goes on loading whatever it says.
#[test]
fn a_frame_too_much_makes_the_next_ones_smaller() {
    let mut l = loader();
    l.goes(TOWN);
    l.too_much();
    let (frames, _) = takes(&mut l, TOWN);
    // What is heavier than a frame now is still done, alone.
    assert!(
        frames.iter().filter(|f| **f > 4_500_000).count() == 0,
        "{frames:?}"
    );
    for _ in 0..100 {
        l.too_much();
    }
    l.goes(TOWER);
    takes(&mut l, TOWER);
    assert!(l.is_there(TOWER));
}

/// A place no page can have is one that needs nothing, and no panic.
#[test]
fn a_place_past_the_last_needs_nothing() {
    static ONE: [Job; 1] = [Job::file("a", 1 << 63)];
    let mut l = Loader::new(&ONE, &[], LIMITS).unwrap();
    assert!(l.goes(64).is_empty() && l.is_there(64) && l.next(64, |_| true).is_none());
    assert_eq!(l.share(64), 1.0);
    assert!(!l.is_there(63));
}

/// However much a page draws while it loads, it comes there, and never with two
/// frames in a row that take more than a frame has.
#[test]
fn a_page_that_draws_much_still_comes_there() {
    for (drawn, slower) in [
        (100_000, 0),
        (4 * M, 0),
        (7 * M, 0),
        (100_000, 1),
        (7 * M, 60),
    ] {
        let mut l = loader();
        // One no one has weighed as well.
        l.weighs[2] = None;
        l.goes(TOWER);
        for _ in 0..slower {
            l.too_much();
        }
        let (mut frames, mut was) = (0, 0);
        while !l.is_there(TOWER) {
            l.begins(drawn);
            while let Some(step) = l.next(TOWER, |_| true) {
                l.did(step);
            }
            assert!(l.spent() <= BUDGET || was <= BUDGET, "two in a row: {was}");
            was = l.spent();
            frames += 1;
            assert!(frames < 400, "{drawn} {slower}: {}", l.share(TOWER));
        }
    }
}

/// What the place one is at still waits for has its room kept.
#[test]
fn ahead_leaves_room_for_what_is_on_its_way() {
    static TWO: [Job; 4] = [
        Job::model("floor", 1 << TOWN, &[], 40 * MIB),
        Job::file("house.bin", 1 << TOWN),
        Job::model("house", 1 << TOWN, &["house.bin"], 20 * MIB),
        Job::model("cave", 1 << CAVE, &[], 24 * MIB),
    ];
    let mut l = Loader::new(&TWO, &[("floor", M), ("house", M), ("cave", M)], LIMITS).unwrap();
    l.goes(TOWN);
    for _ in 0..5 {
        l.begins(0);
        // The house's file has not come.
        while let Some(step) = l.next(TOWN, |k| k != 1) {
            l.did(step);
        }
        assert_eq!(l.ahead(CAVE, |_| true), None);
    }
    takes(&mut l, TOWN);
    assert!(l.held() <= LIMITS.held);
}

/// One that forgets to say that a frame begins comes there all the same.
#[test]
fn a_page_that_says_nothing_of_its_frames_comes_there() {
    let mut l = loader();
    l.goes(TOWER);
    for _ in 0..200 {
        while let Some(step) = l.next(TOWER, |_| true) {
            l.did(step);
        }
    }
    assert!(l.is_there(TOWER));
}
