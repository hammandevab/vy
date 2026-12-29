//! The page without a picture: that every text and button has room in every
//! window, that one can play, and that what is kept is there again. The game
//! itself is tried in `rules/src/tests.rs`.

use crate::{Page, Shows, SAVES};
use rules::{hill, Act as Does, GUARDS};
use std::vec::Vec;
use vy_sdk::event::button;
use vy_sdk::mock;
use vy_sdk::prelude::*;
use vy_sdk::table::Seat;

const SPARK: &[u8] = include_bytes!("../../dacket/res/gnista.png");
const HERO_IMAGE: &[u8] = include_bytes!("../../dacket/res/svardsman-0.png");
const GUARD_IMAGE: &[u8] = include_bytes!("../../hamnen/res/skugga-0.png");
const HERO: &[u8] = include_bytes!("../../djupet/res/svardsman.vyt");
const GUARD: &[u8] = include_bytes!("../../hamnen/res/skugga.vyt");

/// The page's files, in the manifest's order, and how many pixels a side
/// those that are pictures have.
const FILES: [(&[u8], u32); 5] = [
    (SPARK, 64),
    (HERO_IMAGE, 1024),
    (GUARD_IMAGE, 512),
    (HERO, 0),
    (GUARD, 0),
];

/// `Role::Button`, as the tree has it.
const BUTTON: i32 = Role::Button as i32;

/// A computer's window, a phone on its side, a small one, and one held up.
const WINDOWS: [(f32, f32); 4] = [
    (1280.0, 800.0),
    (844.0, 390.0),
    (667.0, 375.0),
    (390.0, 844.0),
];

fn window((width, height): (f32, f32)) -> Window {
    Window {
        width,
        height,
        scale: 1.0,
    }
}

/// A computer with the page's files and what it may do, and nothing kept.
fn computer() {
    mock::reset();
    mock::with(|m| {
        for (k, (bytes, side)) in FILES.iter().enumerate() {
            let id = k as i32 + 1;
            m.files.insert(id, bytes.to_vec());
            if *side > 0 {
                m.image_sizes.insert(id, (*side, *side));
            }
        }
        m.caps.storage = true;
        m.caps.ime = true;
        m.caps.net = true;
        m.caps.identity = true;
    });
}

fn frame(page: &mut Page) {
    frame_of(page, 16);
}

/// A picture `ms` after the one before.
fn frame_of(page: &mut Page, ms: i32) {
    mock::with(|m| {
        m.now_ms += i64::from(ms);
        m.new_frame();
    });
    mock::run_frame(page, ms).unwrap();
    // Nothing the page asks of the client is said no to.
    mock::with(|m| assert!(m.refusals.is_empty(), "{:?}", m.refusals));
}

/// The page when all of it is there.
fn page() -> Page {
    let mut page = Page::init(window(WINDOWS[0]), 10).unwrap();
    for _ in 0..400 {
        frame(&mut page);
        if page.whole {
            frame(&mut page);
            return page;
        }
    }
    panic!("the page never came further than {}", page.share());
}

/// Presses what is called `called`, in its middle.
fn press(page: &mut Page, called: &str) {
    let at = mock::with(|m| {
        m.sem
            .iter()
            .find(|n| n.text == called && n.role == BUTTON)
            .map(|n| (n.x + 0.5 * n.w, n.y + 0.5 * n.h))
    });
    let (x, y) = at.unwrap_or_else(|| panic!("nothing to press is called {called}"));
    for down in [true, false] {
        let (button, modifiers) = (button::PRIMARY, Modifiers::default());
        page.event(if down {
            Event::PointerDown {
                x,
                y,
                button,
                modifiers,
            }
        } else {
            Event::PointerUp {
                x,
                y,
                button,
                modifiers,
            }
        });
    }
    frame(page);
}

/// Every text and everything to press, in every window, as the page is now.
fn has_room(page: &mut Page, when: &str) {
    for size in WINDOWS {
        page.resize(window(size));
        frame(page);
        let bad = mock::with(|m| m.crowds(window(size), 28.0));
        assert!(bad.is_empty(), "{when}, {size:?}: {bad:#?}");
    }
    page.resize(window(WINDOWS[0]));
    frame(page);
}

#[test]
fn every_text_has_room_in_every_window() {
    computer();
    let mut page = Page::init(window(WINDOWS[0]), 10).unwrap();
    has_room(&mut page, "while it loads");
    let mut page = self::page();
    has_room(&mut page, "the title");
    page.home.best = 3725;
    has_room(&mut page, "the title with a best time");
    // Both this computer and another have gone on, and something is told.
    page.there = Some(crate::Home {
        lit: 12,
        ..crate::Home::default()
    });
    has_room(&mut page, "which of two");
    page.there = None;
    page.said = (crate::words::NO_ROOM, 1e9);
    has_room(&mut page, "the title with something told");
    press(&mut page, crate::words::ALONE);
    assert!(page.shows == Shows::Plays);
    has_room(&mut page, "the game's beginning");
    page.pauses();
    has_room(&mut page, "the pause with something told");
    page.said = ("", 0.0);
    has_room(&mut page, "the pause");
    page.goes_on();
    let me = page.table.me();
    assert!(page.table.alters(|w| w.heroes[me].act = Does::Lies));
    has_room(&mut page, "on the ground");
}

/// The beacon burns, and one can go again.
#[test]
fn it_can_be_won_and_begun_again() {
    computer();
    let mut page = page();
    press(&mut page, crate::words::ALONE);
    let me = page.table.me();
    page.table.alters(|w| {
        for g in &mut w.guards {
            g.does = rules::Does::Lies;
        }
        w.heroes[me].body.at = hill::TOP;
    });
    for _ in 0..900 {
        frame(&mut page);
        if page.done() {
            break;
        }
    }
    assert!(page.done(), "lit {}", page.table.world().lit);
    has_room(&mut page, "the beacon burns");
    assert!(page.home.lit == 1 && page.home.best > 0);
    press(&mut page, crate::words::AGAIN);
    for _ in 0..3 {
        frame(&mut page);
    }
    assert!(!page.done());
    assert_eq!(page.table.world().left(), GUARDS);
    // The time begins again with it.
    assert!(page.table.world().took() < 5);
}

/// The name, the settings and the best time are there the next time.
#[test]
fn what_is_kept_is_there_again() {
    computer();
    let mut page = page();
    page.home.name = "Ask".into();
    page.home.sound = 35;
    page.home.best = 4000;
    page.keeps();
    drop(page);
    let again = Page::init(window(WINDOWS[0]), 10).unwrap();
    assert_eq!(again.home.name, "Ask");
    assert_eq!((again.home.sound, again.home.best), (35, 4000));
    let (home, _) = SAVES.load();
    assert_eq!(home, again.home);
}

/// A press strikes once, and what one held in a menu does nothing.
#[test]
fn a_press_is_one_blow() {
    computer();
    let mut page = page();
    press(&mut page, crate::words::ALONE);
    let me = page.table.me();
    // As long as the press on the button takes to be let go.
    for _ in 0..30 {
        frame(&mut page);
    }
    assert_eq!(page.table.world().heroes[me].act, Does::Goes);
    page.event(Event::KeyDown {
        code: vy_sdk::acts::key::E,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    let mut blows = Vec::new();
    for _ in 0..120 {
        frame(&mut page);
        blows.push(page.table.world().heroes[me].act == Does::Hews);
    }
    let begun = blows.windows(2).filter(|w| !w[0] && w[1]).count() + usize::from(blows[0]);
    assert_eq!(begun, 1, "a blow for a press");
    assert_eq!(page.table.seat(), Seat::Alone);
}

/// A screen may show more pictures than the rules take steps: what is pressed
/// between two steps is not lost.
#[test]
fn no_press_is_lost_on_a_fast_screen() {
    for ms in [4, 7, 8, 16, 33] {
        computer();
        let mut page = page();
        press(&mut page, crate::words::ALONE);
        let me = page.table.me();
        let mut blows = 0;
        for _ in 0..20 {
            let key = |down| {
                let (code, modifiers) = (vy_sdk::acts::key::E, Modifiers::default());
                if down {
                    Event::KeyDown {
                        code,
                        modifiers,
                        repeat: false,
                    }
                } else {
                    Event::KeyUp { code, modifiers }
                }
            };
            page.event(key(true));
            page.event(key(false));
            let mut was = false;
            // Nine tenths of a second: a blow and a little.
            for _ in 0..900 / ms {
                frame_of(&mut page, ms);
                let hews = page.table.world().heroes[me].act == Does::Hews;
                blows += u32::from(hews && !was);
                was = hews;
            }
        }
        assert_eq!(blows, 20, "{ms} ms a picture");
    }
}

/// One presses the button, the client asks who one is, and says no.
#[test]
fn one_without_a_vy_id_is_told_of_it() {
    computer();
    mock::with(|m| m.id_refusal = VyError::Denied.code());
    let mut page = page();
    press(&mut page, crate::words::ALONE);
    page.pauses();
    frame(&mut page);
    press(&mut page, crate::words::SHELVE);
    let (id, url) = mock::with(|m| {
        let f = m.fetches.last().expect("it asks for a nonce");
        (f.id, f.url.clone())
    });
    assert!(url.ends_with("/_vy/id/nonce"), "{url}");
    mock::with(|m| m.answer_fetch(id, [&[1u8][..], &[7; 88]].concat()));
    mock::with(|m| m.refusals.clear());
    page.event(Event::FetchDone {
        request: id,
        status: 200,
        bytes: 89,
    });
    mock::with(|m| m.refusals.clear());
    frame(&mut page);
    assert_eq!(page.said.0, crate::words::NO_ID);
    assert!(!page.is_shelved());
}
