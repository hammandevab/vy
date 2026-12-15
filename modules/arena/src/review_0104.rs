//! Granskning 0104 (Arena 27, grenen c4): the page's side of explosive,
//! tried by someone who did not write it. A test marked
//! `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0104-sprangdeg.md`; the others hold on it.

use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::geo::M;
use arena_rules::maps::MAPS;
use arena_rules::weapons::C4_HAND;
use arena_rules::{hap, mode, nade, wire, Phase, Setup, State, FREEZE, HAPS, SLOTS};
use vy_sdk::event::{button, key, lock, Modifiers};
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Window};

use crate::client::Client;
use crate::keys::{act, Keys, NAMES, SHORT};
use crate::sound::cue;

/// The page with a server of rooms (as granskning 0103's `Desk`), in a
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
            let (setup, name) = wire::read_join(said);
            let mut room = State::new();
            room.open(27);
            let Some(i) = room.join_as(name, setup, wire::join_is_open(said)) else {
                return (503, Vec::new());
            };
            // Another person of the other team, who does nothing.
            room.join(b"Bo").unwrap();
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

    /// From the start menu into a room of Utslagning as "play now" makes
    /// it, the mouse locked, and on until the round is played.
    fn enter(&mut self) {
        self.frames(70);
        self.page.menu.show_setup(Setup {
            mode: mode::OUT,
            ..Setup::DEFAULT
        });
        self.key(key::ENTER);
        self.frames(8);
        assert!(self.page.client.live, "in a room");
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

    /// Whether the frame drew a rectangle of `rgb`.
    fn drew(&self, rgb: u32) -> bool {
        self.last_ops
            .iter()
            .any(|o| matches!(o, Op::Rect { color, .. } if *color >> 8 == rgb))
    }

    /// Frames until the page's sound list is drained, and what it held.
    fn heard(&mut self) -> Vec<usize> {
        self.page.client.cues.drain(..).map(|q| q.kind).collect()
    }
}

/// The tape of the explosive's icon (`icons::c4`).
const TAPE: u32 = 0xC2AE7C;

/// Key 9 takes explosive in a new game, and the list of the keys names
/// it. Keys kept before Arena 27 (26 acts) give it 9 when 9 is free, and
/// nothing when the player had set 9 for something else. (Green.)
#[test]
fn review_0104_nine_takes_explosive_and_older_keys_get_it() {
    let k = Keys::new();
    assert_eq!(k.act_of(0x26), Some(act::C4));
    assert_eq!(NAMES[act::C4], "Sprängdeg");
    assert_eq!(SHORT[act::C4], "Sprängdeg");
    // Kept by a page of Arena 26: two bytes, then 26 acts of two keys.
    let mut old = k.blob();
    old[1] = 26;
    old.truncate(2 + 4 * 26);
    let mut t = Keys::new();
    t.take_up(&old);
    assert_eq!(t.act_of(0x26), Some(act::C4), "9 free: explosive");
    // The player had set 9 to the mines.
    let mut mine = Keys::new();
    mine.bind(act::MINE, 1, 0x26);
    let mut old = mine.blob();
    old[1] = 26;
    old.truncate(2 + 4 * 26);
    let mut t = Keys::new();
    t.take_up(&old);
    assert_eq!(t.act_of(0x26), Some(act::MINE), "9 is the mines' still");
    assert_eq!(t.set[act::C4], [0, 0]);
}

/// In a room: explosive bought shows its box beside the grenades with its
/// key and picture; 9 takes it in hand, and the panel names it; the
/// trigger sets it in the room, the page hears it laid, takes its weapon
/// again, and the box is gone. (Green.)
#[test]
fn review_0104_the_page_takes_and_sets_explosive() {
    let mut d = Desk::new();
    d.enter();
    let me = d.slot();
    d.frames(5);
    assert!(!d.drew(TAPE), "none before it is bought");
    d.room().fig[me].c4 = 1;
    d.frames(10);
    assert_eq!(d.page.client.world.mine.c4, 1, "version 25 says it");
    assert!(d.drew(TAPE), "its box");
    assert!(d.texts().iter().any(|t| t == "9"), "its key");
    d.key(0x26);
    d.frames(30);
    assert_eq!(d.page.client.hand, C4_HAND);
    assert_eq!(d.room().fig[me].hand, C4_HAND, "the room's figure holds it");
    assert!(d.texts().iter().any(|t| t == "Sprängdeg"), "the panel");
    let _ = d.heard();
    d.press(button::PRIMARY);
    let heard = d.heard();
    d.frames(10);
    assert!(heard.contains(&cue::DROP), "laid: {heard:?}");
    assert!(
        d.room().nades.iter().any(|n| n.kind == nade::C4),
        "set in the room"
    );
    assert_eq!(d.room().fig[me].c4, 0);
    assert_ne!(d.page.client.hand, C4_HAND);
    d.frames(10);
    assert!(!d.drew(TAPE), "no box after");
}

/// Fynd 6. The right button with explosive in hand: the page takes it
/// for the knife's heavy blow (the hand is the knife's to `weapon()`),
/// asks the room for a pull with force, swings as with the knife, and
/// keeps the explosive in hand; the room sets the explosive. The page
/// should do nothing, or set it as the left button does.
#[test]
#[ignore = "fynd 6"]
fn review_0104_the_right_button_with_explosive_is_no_knife_blow() {
    let mut d = Desk::new();
    d.enter();
    let me = d.slot();
    d.room().fig[me].c4 = 1;
    d.frames(10);
    d.key(0x26);
    d.frames(30);
    assert_eq!(d.page.client.hand, C4_HAND);
    let swings = d.page.client.swings;
    let _ = d.heard();
    d.press(button::SECONDARY);
    let swung = d.page.client.swings != swings;
    let hand = d.page.client.hand;
    d.frames(10);
    let set = d.room().nades.iter().any(|n| n.kind == nade::C4);
    assert!(
        !swung && (!set || hand != C4_HAND),
        "swung {swung}, set in the room {set}, the page's hand then {hand}"
    );
}

/// A room on Kanalen with the player and one of the other team, and its
/// answers to a page (as `tests24`).
struct Net {
    room: State,
    slot: usize,
}

impl Net {
    fn new() -> Net {
        let mut room = State::new();
        room.open(27);
        let kanalen = MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8;
        let slot = room
            .join_with(
                b"Prov",
                Some(Setup {
                    mode: mode::OUT,
                    map: kanalen,
                    bots: 1,
                    fill: false,
                    takeover: false,
                }),
            )
            .unwrap();
        room.join(b"Bo").unwrap();
        Net { room, slot }
    }

    fn trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let at = now - 5_000 + 20;
        self.room.advance(at.max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 40;
        assert!(c.answer(&view[..m], now, back));
        back
    }

    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = 10_000;
        now = self.trip(c, now);
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.trip(c, now);
        }
        now
    }
}

/// Explosive set by the other team is heard beeping once a second and
/// five times in its last, eight beeps in its four seconds whatever the
/// frames, from where it lies; and its going off is a boom. (Green.)
#[test]
fn review_0104_explosive_beeps_eight_times_and_booms() {
    let mut net = Net::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    let foe = (0..SLOTS)
        .find(|&j| j != me && net.room.fig[j].present)
        .unwrap();
    // Set by the other one two metres before the player.
    let p = net.room.fig[me].pos(net.room.t);
    let z = net.room.fig[me].body(net.room.t).z;
    let on = net.room.ground().stand((p.0 + 2 * M, p.1), z + M / 2);
    let k = net
        .room
        .nades
        .iter()
        .position(|n| n.kind == nade::FREE)
        .unwrap();
    let set = net.room.t;
    net.room.nades[k] = nade::Nade {
        kind: nade::C4,
        by: foe as u8,
        team: net.room.fig[foe].team,
        id: 77,
        p: (on.p.0, on.p.1, on.z),
        v: (0, 0, 0),
        step_at: i64::MAX,
        fuse: set + nade::C4_FUSE,
    };
    let mut beeps = 0;
    let mut boom = false;
    let mut placed = true;
    // Frames of uneven length, and a trip every few.
    let mut n = 0u32;
    while net.room.t < set + nade::C4_FUSE + 300 {
        n += 1;
        now += [7, 16, 33, 16, 50][n as usize % 5];
        if n.is_multiple_of(3) {
            now = net.trip(&mut c, now);
        }
        c.age(now, 0.016);
        for q in c.cues.drain(..) {
            if q.kind == cue::TICK {
                beeps += 1;
                placed &= q.at.is_some();
            }
            boom |= q.kind == cue::BOOM;
        }
    }
    assert_eq!(beeps, 8, "beeps in its four seconds");
    assert!(placed, "heard from where it lies");
    assert!(boom);
}

/// Fynd 7. One put out by explosive is said in the list of who put out
/// whom to have been put out by a bursting grenade ("Spränggranat"), as
/// a mine's is.
#[test]
#[ignore = "fynd 7"]
fn review_0104_one_put_out_by_explosive_is_not_said_to_be_by_a_grenade() {
    let mut net = Net::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    let foe = (0..SLOTS)
        .find(|&j| j != me && net.room.fig[j].present)
        .unwrap();
    let p = net.room.fig[foe].pos(net.room.t);
    let z = net.room.fig[foe].body(net.room.t).z;
    let k = net
        .room
        .nades
        .iter()
        .position(|n| n.kind == nade::FREE)
        .unwrap();
    net.room.fig[foe].hp = 1;
    net.room.nades[k] = nade::Nade {
        kind: nade::C4,
        by: me as u8,
        team: net.room.fig[me].team,
        id: 78,
        p: (p.0, p.1, z),
        v: (0, 0, 0),
        step_at: i64::MAX,
        fuse: net.room.t + 100,
    };
    for _ in 0..10 {
        now = net.trip(&mut c, now + 50);
    }
    assert!(!net.room.fig[foe].alive, "put out");
    let out = net
        .room
        .haps
        .iter()
        .take(HAPS)
        .find(|h| h.kind == hap::OUT && usize::from(h.b) == foe)
        .copied()
        .unwrap();
    assert_ne!(
        crate::three::weapon_name(out.c),
        "Spränggranat",
        "the list says how {foe} was put out"
    );
}
