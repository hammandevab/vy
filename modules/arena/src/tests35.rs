//! Arena 35 on the page: where another's figure is by its course is
//! walked on from where the page last had it, not from the course's
//! start, and comes out as the course walked whole.

use crate::client::Client;
use alloc::vec::Vec;
use arena_rules::geo::Body;
use arena_rules::maps::MAPS;
use arena_rules::SLOTS;

/// Every answer of the room in Arena's conformance cases
/// (`conformance/cases.toml`, written by `tools/arena_cases.py`), by
/// case.
fn answers() -> Vec<(&'static str, Vec<u8>)> {
    let cases = include_str!("../../../conformance/cases.toml");
    let mut out = Vec::new();
    for case in cases.split("[[case]]").skip(1) {
        if !case.contains("module = \"arena\"") {
            continue;
        }
        let sync = "/sync\", hex = \"";
        let Some(from) = case.find(sync).map(|k| k + sync.len()) else {
            continue;
        };
        let name = case.split('"').nth(1).unwrap();
        let hex = &case[from..from + case[from..].find('"').unwrap()];
        let bytes = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        out.push((name, bytes));
    }
    out
}

/// Figure `i`'s course walked whole from its start to `at`, as the page
/// had it before.
fn whole(c: &Client, i: usize, at: i64) -> Body {
    let k = c.world.fig[i].course;
    k.ground(&c.ground()).walk(k.b, &k.w, (at - k.t).max(0))
}

/// The page told the case's answer, at the room's moment of it.
fn told(bytes: &[u8]) -> Client {
    let mut c = Client::new();
    assert!(c.answer(bytes, 10_000, 10_000));
    c
}

/// In every case with a room, each figure is where its course walked
/// whole has it, at the moments frames ask for one after the other for
/// two seconds with no answer: each frame the moment it draws and, as
/// for those about the player's own figure, three before it
/// (`client::walk_among`).
#[test]
fn a_course_walked_on_is_the_course_walked_whole() {
    let all = answers();
    assert!(all.len() >= 100, "{} cases with a room", all.len());
    let mut figures = 0;
    for (name, bytes) in &all {
        let c = told(bytes);
        let t0 = c.world.now;
        for f in 0..120i64 {
            let at = t0 + f * 17;
            for back in [300, 200, 100, 0] {
                for i in (0..SLOTS).filter(|&i| c.world.fig[i].present) {
                    let got = c.course_body(i, at - back);
                    // (Walked whole now and then: it takes the longest.)
                    if f % 30 == 29 || f < 2 {
                        assert_eq!(
                            got,
                            whole(&c, i, at - back),
                            "{name}: figure {i} at {}",
                            at - back
                        );
                    }
                }
            }
        }
        figures += (0..SLOTS).filter(|&i| c.world.fig[i].present).count();
    }
    assert!(figures > 1_000, "{figures}");
}

/// What the page keeps is the course walked from its start whatever of
/// its key changes under it (granskning 0141, fynd 2): in every case with
/// a room, after a second of frames, what of the map is gone, the moment
/// each course begins (250 ms later, from the same body) or the map
/// itself. (Without each in the key 20, 17 789 and 23 840 are wrong.)
#[test]
fn what_is_kept_follows_the_ground_the_course_and_the_map() {
    let changes: [fn(&mut Client); 3] = [
        |c| c.world.gone = !c.world.gone,
        |c| {
            for f in c.world.fig.iter_mut() {
                f.course.t += 250;
            }
        },
        |c| c.world.map = ((usize::from(c.world.map) + 1) % MAPS.len()) as u8,
    ];
    for (k, change) in changes.iter().enumerate() {
        let mut wrong = Vec::new();
        for (name, bytes) in answers() {
            let mut c = told(&bytes);
            let t0 = c.world.now;
            let present: Vec<usize> = (0..SLOTS).filter(|&i| c.world.fig[i].present).collect();
            let moments = |f: i64| [300, 200, 100, 0].map(|back| t0 + 300 + f * 17 - back);
            for at in (0..60).flat_map(moments) {
                for &i in &present {
                    c.course_body(i, at);
                }
            }
            change(&mut c);
            for at in (60..70).flat_map(moments) {
                for &i in &present {
                    if c.course_body(i, at) != whole(&c, i, at) {
                        wrong.push((name, i, at));
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "change {k}: {} wrong, {:?}",
            wrong.len(),
            wrong.first()
        );
    }
}

/// The case `stadentornettrangsel`: from the town's tower with three
/// others close by, a frame long after the last answer walked every
/// course all the way from its start, twice over for those about the
/// player's own figure, and two of those close by step a ms at a time.
/// Now a frame walks each from where the frame before left it.
#[test]
fn a_frame_walks_each_course_on_from_the_frame_before() {
    let (_, bytes) = answers()
        .into_iter()
        .find(|(n, _)| *n == "arena-1280x800@1-stadentornettrangsel")
        .unwrap();
    let c = told(&bytes);
    let t0 = c.world.now;
    let present = (0..SLOTS).filter(|&i| c.world.fig[i].present).count() as i64;
    let mut walked = Vec::new();
    for f in 0..120i64 {
        let at = t0 + 2_000 + f * 17;
        let before = c.walked_ms.get();
        for back in [300, 200, 100, 0] {
            for i in (0..SLOTS).filter(|&i| c.world.fig[i].present) {
                c.course_body(i, at - back);
            }
        }
        walked.push(c.walked_ms.get() - before);
    }
    // The first frame walks each course from its start, as every frame
    // did; after it each of the four moments is walked on from the same
    // moment a frame before: 17 ms a figure.
    let (first, most) = (walked[0], walked[1..].iter().copied().max().unwrap());
    assert!(first > 20_000, "{first} ms walked in the first frame");
    assert!(
        most <= 4 * 17 * present,
        "{most} ms walked in a frame after it"
    );
}

/// What the page's keeping rests on: a course walked to a moment and on
/// from there is the course walked whole, for every figure of rooms full
/// of bots on every map, through their first half minute, cut anywhere.
#[test]
fn the_walk_is_the_same_however_it_is_cut() {
    use arena_rules::{mode, Setup, State};
    let mut walks = 0;
    for (k, map) in MAPS.iter().enumerate() {
        let game = [mode::OUT, mode::ZONES, mode::LAST, mode::FLAG, mode::RACE]
            .into_iter()
            .find(|&g| map.plays(g))
            .unwrap();
        let mut room = State::new();
        room.open(35 + k as u64);
        room.join_with(
            b"Prov",
            Some(Setup {
                mode: game,
                map: k as u8,
                bots: 1,
                fill: true,
                takeover: false,
            }),
        )
        .unwrap();
        for step in 0..60i64 {
            room.advance(room.t + 500);
            let ground = room.ground();
            for (i, f) in room.fig.iter().enumerate().filter(|(_, f)| f.present) {
                let c = f.course();
                let g = c.ground(&ground);
                let salt = (step * 97 + i as i64 * 31) as u64;
                let d = 37 + (salt % 1_900) as i64;
                let cut = 1 + (salt * 13 % d as u64) as i64;
                let whole = g.walk(c.b, &c.w, d);
                let cut = g.walk(g.walk(c.b, &c.w, cut), &c.w, d - cut);
                assert_eq!(whole, cut, "{}: figure {i} at {} ms", map.name, room.t);
                walks += 1;
            }
        }
    }
    assert!(walks > 5_000, "{walks}");
}
