//! Lines in turn, and what the page is told.

use super::*;
use std::vec::Vec;

fn line(id: u32, priority: u8, ms: u32) -> Line {
    Line {
        id,
        priority,
        length: Length::Ms(ms),
        chars: 40,
        keeps_ms: 60_000,
        cuts: false,
    }
}

/// Runs `ms` in frames of 16 and returns when what was told.
fn run<const N: usize>(q: &mut Lines<N>, ms: u32) -> Vec<(u32, Does)> {
    let mut all = Vec::new();
    for t in (0..ms).step_by(16) {
        q.frame(16, &mut |d| all.push((t, d)));
    }
    all
}

fn quiet(_: Does) {}

#[test]
fn no_line_is_cut_by_one_that_can_wait() {
    let mut q = Lines::<4>::new();
    q.say(line(1, 10, 3_000), &mut quiet);
    assert_eq!(run(&mut q, 1_000), [(0, Does::Play(1))]);
    // Much more important, and it waits all the same.
    q.say(line(2, 200, 3_000), &mut quiet);
    let told = run(&mut q, 6_000);
    assert_eq!(told.len(), 1, "{told:?}");
    let (at, what) = told[0];
    assert_eq!(what, Does::Play(2));
    // The first voice was over at 3000, a second of it before this run.
    assert!(at + 1_000 >= 3_000 + AFTER_MS + BREATH_MS, "{at}");
}

#[test]
fn the_important_go_first_and_the_others_in_turn() {
    let mut q = Lines::<8>::new();
    for (id, priority) in [(1, 5), (2, 5), (3, 90), (4, 5)] {
        assert_eq!(q.say(line(id, priority, 500), &mut quiet), Taken::Waits);
    }
    let told = run(&mut q, 20_000);
    let order: Vec<Does> = told.into_iter().map(|t| t.1).collect();
    assert_eq!(order, [3, 1, 2, 4].map(Does::Play));
}

#[test]
fn what_cannot_wait_cuts_what_matters_less() {
    let mut q = Lines::<4>::new();
    q.say(line(1, 10, 3_000), &mut quiet);
    run(&mut q, 500);
    let now = |id, priority| Line {
        cuts: true,
        ..line(id, priority, 800)
    };
    q.say(now(2, 10), &mut quiet);
    assert!(run(&mut q, 100).is_empty(), "alike does not cut");
    q.say(now(3, 11), &mut quiet);
    let told = run(&mut q, 16);
    assert_eq!(told, [(0, Does::Stop(1)), (0, Does::Play(3))]);
    // One that matters more but can wait is not in its way.
    q.say(line(4, 200, 800), &mut quiet);
    q.say(now(5, 100), &mut quiet);
    let told = run(&mut q, 16);
    assert_eq!(told, [(0, Does::Stop(3)), (0, Does::Play(5))]);
}

#[test]
fn what_is_no_longer_true_is_not_said() {
    let mut q = Lines::<4>::new();
    q.say(line(1, 10, 3_000), &mut quiet);
    run(&mut q, 100);
    let soon = Line {
        keeps_ms: 1_000,
        ..line(2, 10, 500)
    };
    q.say(soon, &mut quiet);
    let told = run(&mut q, 10_000);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].1, Does::Dropped(2));
    // In the frame that begins at 992 it has waited 1008.
    assert_eq!(told[0].0, 992);
}

#[test]
fn a_full_queue_gives_the_place_to_what_matters_more() {
    let mut q = Lines::<2>::new();
    q.say(line(1, 5, 500), &mut quiet);
    q.say(line(2, 5, 500), &mut quiet);
    assert_eq!(q.say(line(1, 5, 500), &mut quiet), Taken::Already);
    assert_eq!(q.say(line(3, 5, 500), &mut quiet), Taken::Full);
    let mut told = Vec::new();
    assert_eq!(q.say(line(4, 6, 500), &mut |d| told.push(d)), Taken::Waits);
    assert_eq!(told, [Does::Dropped(2)]);
    assert_eq!(
        Lines::<0>::new().say(line(1, 5, 500), &mut quiet),
        Taken::Full
    );
}

#[test]
fn it_is_quiet_before_the_first_word() {
    let mut q = Lines::<4>::new();
    let loads = Line {
        length: Length::Loads,
        ..line(1, 10, 0)
    };
    q.say(loads, &mut quiet);
    assert!(!q.speaks());
    assert_eq!(run(&mut q, 300), [(0, Does::Load(1))]);
    // It is not seen before it is heard, but the music goes down.
    assert!(q.speaks() && q.subtitle().is_none());
    let mut told = Vec::new();
    q.loaded(9, Some(1_000), &mut |d| told.push(d));
    q.loaded(1, Some(1_000), &mut |d| told.push(d));
    assert_eq!(told, [Does::Play(1)]);
    run(&mut q, 960);
    assert!(q.speaks());
    run(&mut q, 64);
    assert!(!q.speaks() && q.subtitle().is_some());
}

#[test]
fn a_recording_that_never_comes_is_read() {
    let mut q = Lines::<4>::new();
    let loads = Line {
        length: Length::Loads,
        ..line(1, 10, 0)
    };
    q.say(loads, &mut quiet);
    let told = run(&mut q, 2_000);
    assert_eq!(told.len(), 2);
    assert_eq!(told[1].1, Does::Stop(1));
    assert_eq!(q.subtitle(), Some(Subtitle { id: 1, much: 1.0 }));
    assert!(!q.speaks());
    // Late: nobody waits for it now.
    q.loaded(1, Some(1_000), &mut |d| panic!("{d:?}"));
}

#[test]
fn a_subtitle_comes_and_goes_softly_and_can_be_read() {
    let mut q = Lines::<4>::new();
    q.say(line(1, 10, 500), &mut quiet);
    let (mut was, mut seen) = (0.0f32, 0);
    for _ in 0..400 {
        q.frame(16, &mut quiet);
        let much = q.subtitle().map_or(0.0, |s| s.much);
        assert!((much - was).abs() <= 16.0 / 250.0 + 1e-4, "{was} {much}");
        seen += u32::from(much > 0.0) * 16;
        was = much;
    }
    assert!(seen >= LEAST_MS && was == 0.0, "{seen}");
}

#[test]
fn a_game_that_stands_still_says_no_more() {
    let mut q = Lines::<4>::new();
    q.say(line(1, 10, 500), &mut quiet);
    q.frame(16, &mut quiet);
    let before = q.subtitle();
    for _ in 0..1_000 {
        q.frame(0, &mut |d| panic!("{d:?}"));
    }
    assert_eq!(q.subtitle(), before);
}

#[test]
fn another_place_is_begun_in_silence() {
    let mut q = Lines::<4>::new();
    q.say(line(1, 10, 3_000), &mut quiet);
    q.say(line(2, 10, 3_000), &mut quiet);
    run(&mut q, 100);
    let mut told = Vec::new();
    q.hush(&mut |d| told.push(d));
    assert_eq!(told, [Does::Stop(1)]);
    assert!(run(&mut q, 9_000).is_empty() && q.subtitle().is_none());
}

/// With a desk: the music is down for the first word and does not pump
/// between two who speak after each other.
#[test]
fn the_music_steps_back_for_those_who_speak() {
    use crate::sound::{Bus, Desk, DuckTimes};
    let mut q = Lines::<4>::new();
    let mut desk = Desk::new();
    let (speech, music) = (Bus(1), Bus(2));
    desk.duck_over(speech, music, 0.36, DuckTimes::SPEECH);
    q.say(line(1, 10, 3_000), &mut quiet);
    q.say(line(2, 10, 3_000), &mut quiet);
    let mut loudest = 0.0f32;
    for t in (0..16_000).step_by(16) {
        desk.frame(t);
        q.frame(16, &mut quiet);
        if q.speaks() {
            desk.soon(speech);
        }
        if (300..6_600).contains(&t) {
            loudest = loudest.max(desk.bus(music));
        }
    }
    assert!((loudest - 0.36).abs() < 1.0e-6, "{loudest}");
    assert_eq!(desk.bus(music), 1.0);
}
