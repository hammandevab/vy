//! Granskning 0108 (Arena 30, grenen fjallet): the page's side of
//! Fjället's skis, tried by someone who did not write it. A test marked
//! `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0108-fjallet.md`; the others hold on it.

use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::maps::MAPS;
use arena_rules::weapons::{self, gear};
use arena_rules::{mode, wire, Phase, Setup, State};
use vy_sdk::event::{button, key, lock, Modifiers};
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Window};

/// The page with a server of rooms (as granskning 0104's `Desk`), in a
/// window of 1280 by 800: the room is made as the page asks.
struct Desk {
    page: crate::Page,
    now: i64,
    room: Option<(State, i64, usize)>,
    locked: bool,
    last_ops: Vec<Op>,
}

impl Desk {
    fn new() -> Desk {
        mock::reset();
        crate::skar_tests::hand_over();
        mock::with(|h| {
            h.caps.net = true;
            h.caps.storage = true;
        });
        let page = crate::Page::init(
            Window {
                width: 1280.0,
                height: 800.0,
                scale: 1.0,
            },
            3,
        )
        .unwrap();
        Desk {
            page,
            now: 1_000,
            room: None,
            locked: false,
            last_ops: Vec::new(),
        }
    }

    fn room(&mut self) -> &mut State {
        &mut self.room.as_mut().expect("in a room").0
    }

    fn slot(&self) -> usize {
        self.room.as_ref().expect("in a room").2
    }

    fn serve(&mut self) {
        for on in mock::with(|h| core::mem::take(&mut h.lock_calls)) {
            if on == 1 && !self.locked {
                self.locked = true;
                self.page.event(Event::PointerLock {
                    locked: true,
                    why: 0,
                });
            } else if on == 0 && self.locked {
                self.locked = false;
                self.page.event(Event::PointerLock {
                    locked: false,
                    why: lock::BY_PAGE,
                });
            }
        }
        let open: Vec<(i32, String, Vec<u8>)> = mock::with(|h| {
            h.fetches
                .iter()
                .filter(|f| f.answer.is_none())
                .map(|f| (f.id, f.url.clone(), f.body.clone()))
                .collect()
        });
        for (id, url, body) in open {
            let (status, answer) = self.answer(&url, &body);
            mock::with(|h| h.answer_fetch(id, answer.clone()));
            self.page.event(Event::FetchDone {
                request: id,
                status,
                bytes: answer.len() as i32,
            });
        }
    }

    fn answer(&mut self, url: &str, body: &[u8]) -> (i32, Vec<u8>) {
        let now = self.now;
        if url.ends_with("/join") {
            let n = usize::from(body[0] & !crate::LISTED);
            let code = String::from_utf8_lossy(&body[1..1 + n]).into_owned();
            let said = &body[1 + n..];
            let (_, name) = wire::read_join(said);
            // (Sist kvar on Fjället, whatever the menu asked.)
            let k = MAPS.iter().position(|m| m.name == "Fjället").unwrap() as u8;
            let setup = Some(Setup {
                mode: mode::LAST,
                map: k,
                bots: 1,
                fill: false,
                takeover: false,
            });
            let mut room = State::new();
            room.open(30);
            let Some(i) = room.join_as(name, setup, false) else {
                return (503, Vec::new());
            };
            self.room = Some((room, now, i));
            let mut answer = alloc::vec![0x11u8; 16];
            answer.push(i as u8);
            answer.push(code.len() as u8);
            answer.extend_from_slice(code.as_bytes());
            (200, answer)
        } else if url.ends_with("/list") {
            (200, alloc::vec![0u8])
        } else if url.ends_with("/sync") {
            let Some((room, opened, slot)) = self.room.as_mut() else {
                return (410, Vec::new());
            };
            room.advance(now - *opened);
            let slot = *slot;
            let _ = wire::read_ask(&body[16..], |i| room.input(slot, i));
            let mut view = [0u8; wire::MAX_VIEW];
            let n = wire::write_view(room, slot as u8, &mut view);
            (200, view[..n].to_vec())
        } else {
            (404, Vec::new())
        }
    }

    fn frame(&mut self) {
        self.now += 16;
        mock::with(|h| h.now_ms = self.now);
        mock::run_frame(&mut self.page, 16).unwrap();
        self.last_ops = mock::with(|h| {
            let ops = h.frame_ops().to_vec();
            h.ops.clear();
            h.logs.clear();
            ops
        });
        self.serve();
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.frame();
        }
    }

    fn key(&mut self, code: i32) {
        self.page.event(Event::KeyDown {
            code,
            modifiers: Modifiers::default(),
            repeat: false,
        });
        self.page.event(Event::KeyUp {
            code,
            modifiers: Modifiers::default(),
        });
        self.serve();
    }

    fn press(&mut self, which: i32) {
        for down in [true, false] {
            let (x, y, button, modifiers) = (640.0, 400.0, which, Modifiers::default());
            self.page.event(if down {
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
        self.serve();
    }

    /// From the start menu into a room of Sist kvar on Fjället, the mouse
    /// locked, and on until the game is on.
    fn enter(&mut self) {
        let k = MAPS.iter().position(|m| m.name == "Fjället").unwrap() as u8;
        self.frames(70);
        self.page.menu.show_setup(Setup {
            mode: mode::LAST,
            map: k,
            bots: 1,
            fill: false,
            takeover: false,
        });
        self.key(key::ENTER);
        self.frames(8);
        assert!(self.page.client.live, "in a room");
        assert_eq!(self.room().map, k, "on Fjället");
        self.press(button::PRIMARY);
        assert!(self.locked);
        let mut n = 0;
        while self.room().phase != Phase::Play && n < 2_000 {
            self.frames(10);
            n += 1;
        }
        self.frames(30);
    }

    fn texts(&self) -> Vec<String> {
        self.last_ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }
}

/// Fynd 3. The note: the panel says "åker" and "Skidor" on skis, and the
/// feed "Skidor". But at a pair of skis lying in the snow the key that
/// gets on them still says "cykla", as at a bike on Staden
/// (`Page::frame`: `c.bike_near(now).map(|_| "cykla")`). Held: no text
/// of the frame at a pair of skis speaks of cycling; on them the panel
/// says "åker" and "Skidor" (that part holds on the branch).
#[test]
fn review_0108_the_key_at_a_pair_of_skis() {
    let mut d = Desk::new();
    d.enter();
    let slot = d.slot();
    let ski = d
        .room()
        .drops
        .iter()
        .copied()
        .find(|x| x.lies() && x.weapon == gear::BIKE)
        .expect("a pair of skis");
    assert!(ski.spare >= weapons::SKIS);
    d.room().place_on(slot, (ski.p.0, ski.p.1), ski.p.2, 0);
    d.frames(40);
    let at = d.texts();
    let key: Vec<&String> = at.iter().filter(|t| t.contains(" – ")).collect();
    std::println!("at a pair of skis the frame says: {key:?}");
    assert!(d.page.client.bike_near(d.now).is_some(), "at the skis");
    // On them.
    d.key(0x08);
    d.frames(40);
    let on = d.texts();
    std::println!(
        "on them: {:?}",
        on.iter()
            .filter(|t| *t == "åker" || *t == "Skidor" || *t == "cyklar" || *t == "Cykel")
            .collect::<Vec<_>>()
    );
    assert!(on.iter().any(|t| t == "åker") && on.iter().any(|t| t == "Skidor"));
    assert!(!at.iter().any(|t| t.contains("cykla")), "{key:?}");
}
