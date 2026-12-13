//! Granskning 0083 (PR #36, konto): the settings and keys that follow
//! the player's Vy-ID account (`account.rs`), tried against the page.
//!
//! Written by the reviewer of PR 36, who did not write the code. Every
//! test here is green on the branch as reviewed; where one shows a flaw it
//! says so, and `docs/reviews/0083-konto-installningar.md` names the
//! finding. What the window's process does with a question and the mouse
//! (`vy-shell`, `Shell::lock_may_hold` and `Shell::ask_identity`) is not
//! in the mock: where a test needs it, it says so and delivers the event
//! the window would.

use crate::account::{Account, Step};
use crate::keys::{act, Keys};
use arena_rules::{wire, State};
use vy_sdk::event::{button, key, lock, Modifiers};
use vy_sdk::mock;
use vy_sdk::{App, Capability, Event, VyError, Window};

const W: f32 = 1280.0;
const H: f32 = 800.0;

/// The page with a server of rooms and of keeping, as the page's own
/// tests have it (`tests::Table`): it can hold back the nonce, and answer
/// an open with a status of its own.
struct Desk {
    page: crate::Page,
    now: i64,
    rooms: Vec<(String, State, i64, usize)>,
    at: Option<usize>,
    /// What the server keeps under the account.
    keeping: Option<Vec<u8>>,
    /// The nonce is not answered while this is set.
    hold_nonce: bool,
    /// What an open is answered with instead of a session.
    open_status: Option<i32>,
    urls: Vec<String>,
    locked: bool,
}

impl Desk {
    fn new(net: bool, keeping: Option<Vec<u8>>) -> Desk {
        mock::reset();
        mock::with(|h| {
            h.caps.net = net;
            h.caps.storage = true;
            h.caps.identity = true;
            // Never asked on this site: the client must ask, after a press.
            h.id_refusal = VyError::Gesture.code();
        });
        let page = crate::Page::init(
            Window {
                width: W,
                height: H,
                scale: 1.0,
            },
            3,
        )
        .unwrap();
        Desk {
            page,
            now: 1_000,
            rooms: Vec::new(),
            at: None,
            keeping,
            hold_nonce: false,
            open_status: None,
            urls: Vec::new(),
            locked: false,
        }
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
            if self.hold_nonce && url.ends_with("/_vy/id/nonce") {
                continue;
            }
            self.urls.push(url.clone());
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
            let k = match self.rooms.iter().position(|r| r.0 == code) {
                Some(k) => k,
                None => {
                    let mut room = State::new();
                    room.open(7 + self.rooms.len() as u64);
                    self.rooms.push((code.clone(), room, now, 0));
                    self.rooms.len() - 1
                }
            };
            let (_, room, opened, slot) = &mut self.rooms[k];
            room.advance(now - *opened);
            let Some(i) = room.join_as(name, setup, wire::join_is_open(said)) else {
                return (503, Vec::new());
            };
            *slot = i;
            self.at = Some(k);
            let mut answer = vec![0x11u8; 16];
            answer.push(i as u8);
            answer.push(code.len() as u8);
            answer.extend_from_slice(code.as_bytes());
            (200, answer)
        } else if url.ends_with("/list") {
            (200, vec![0])
        } else if url.ends_with("/sync") {
            let Some(k) = self.at else {
                return (410, Vec::new());
            };
            let (_, room, opened, slot) = &mut self.rooms[k];
            room.advance(now - *opened);
            let slot = *slot;
            let _ = wire::read_ask(&body[16..], |i| room.input(slot, i));
            let mut view = [0u8; wire::MAX_VIEW];
            let n = wire::write_view(room, slot as u8, &mut view);
            (200, view[..n].to_vec())
        } else if url.ends_with("/_vy/id/nonce") {
            match &self.keeping {
                None => (404, Vec::new()),
                Some(_) => {
                    let mut a = vec![1u8];
                    a.extend_from_slice(&[7u8; 88]);
                    a.extend_from_slice(&[0u8; 12]);
                    (200, a)
                }
            }
        } else if url.ends_with("/_vy/keep/arena/open") {
            if let Some(status) = self.open_status {
                return (status, b"the assertion does not hold\n".to_vec());
            }
            let Some(kept) = &self.keeping else {
                return (404, Vec::new());
            };
            let mut a = vec![1u8];
            a.extend_from_slice(&[5u8; 32]);
            a.extend_from_slice(&(kept.len() as u16).to_le_bytes());
            a.extend_from_slice(kept);
            (200, a)
        } else if url.ends_with("/_vy/keep/arena/save") {
            self.keeping = Some(body[33..].to_vec());
            (200, vec![1])
        } else {
            if let Some(k) = self.at.take() {
                let (_, room, opened, slot) = &mut self.rooms[k];
                room.advance(now - *opened);
                room.leave(*slot);
            }
            (200, Vec::new())
        }
    }

    fn frame(&mut self) {
        self.now += 16;
        mock::with(|h| h.now_ms = self.now);
        let _ = mock::run_frame(&mut self.page, 16);
        mock::with(|h| {
            h.ops.clear();
            h.logs.clear();
            h.refusals.clear();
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

    fn click(&mut self, x: f32, y: f32) {
        let (button, modifiers) = (button::PRIMARY, Modifiers::default());
        self.page.event(Event::PointerDown {
            x,
            y,
            button,
            modifiers,
        });
        self.page.event(Event::PointerUp {
            x,
            y,
            button,
            modifiers,
        });
        self.serve();
    }

    /// The client signs what the page asked it to: the answer to the
    /// last request.
    fn signed(&mut self) {
        let request = mock::with(|h| {
            h.id_waiting = false;
            h.id_challenges.len() as i32
        });
        self.page.event(Event::IdSigned {
            request,
            assertion: Ok(b"VYA1 an assertion"),
        });
        self.serve();
    }
}

/// What the server keeps for a player who set keys of their own on
/// another client: forward on Space and jump on W, and the mouse at 77.
fn kept_on_server() -> (Vec<u8>, Keys) {
    let mut keys = Keys::new();
    keys.set.swap(act::FORWARD, act::JUMP);
    assert_ne!(keys, Keys::new());
    let mut menu = vec![4u8, 77, 35, 1, 0, 0, 0, 2, 1, 0, 60, 3];
    menu.extend_from_slice(b"Ada");
    let k = keys.blob();
    let mut b = vec![1u8, menu.len() as u8];
    b.extend_from_slice(&menu);
    b.push(k.len() as u8);
    b.extend_from_slice(&k);
    (b, keys)
}

/// The keys part of what is kept under the account.
fn keys_part(b: &[u8]) -> &[u8] {
    let m = usize::from(b[1]);
    &b[3 + m..]
}

/// Finding 3: on a new client (nothing in its store) a player who
/// changes one setting before the session opens, here the mouse a notch
/// quicker while the client's question is up, puts the new client's
/// defaults over everything the account had: the keys set on another
/// client are gone from the server, and the page keeps its defaults. The
/// rule "changed since the page began" is for the whole of what is kept.
#[test]
fn review_0083_one_change_before_the_session_opens_puts_a_new_clients_keys_over_the_accounts() {
    let (server, custom) = kept_on_server();
    let mut d = Desk::new(true, Some(server.clone()));
    d.frames(3);
    assert!(matches!(d.page.account.step, Step::Ready { .. }));
    // A press: the client asks the player.
    mock::with(|h| h.id_refusal = 0);
    d.key(key::SHIFT_LEFT);
    assert_eq!(mock::with(|h| h.id_challenges.len()), 1);
    // While the question is up the player makes the mouse a notch quicker.
    d.page.menu.sense_step(true);
    d.signed();
    d.frames(3);
    assert!(matches!(d.page.account.step, Step::Open { .. }));
    let now_kept = d.keeping.clone().unwrap();
    assert_ne!(now_kept, server, "the server's was saved over");
    assert_eq!(keys_part(&now_kept), &Keys::new().blob()[..]);
    assert_ne!(keys_part(&now_kept), &custom.blob()[..]);
    assert_eq!(d.page.menu.keys.set, Keys::new().set);
}

/// Finding 4 (with the mouse): the question comes at the first press,
/// and that is often "Spela nu" (Enter, or the button), which asks for
/// the mouse in the same press. The window does not lock the mouse while
/// it asks (`Shell::lock_may_hold`, SPEC-11.3.8), so the player comes
/// into the room with the mouse free and cannot take it until the
/// question is answered.
#[test]
fn review_0083_the_question_comes_with_the_press_that_enters_a_room() {
    let (server, _) = kept_on_server();
    let mut d = Desk::new(true, Some(server));
    d.frames(70);
    assert!(matches!(d.page.account.step, Step::Ready { .. }));
    mock::with(|h| h.id_refusal = 0);
    d.page.event(Event::KeyDown {
        code: key::ENTER,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    let (asked, lock) = mock::with(|h| (h.id_challenges.len(), h.lock_calls.clone()));
    assert_eq!(asked, 1, "the client is asked who the player is");
    assert_eq!(lock, [1], "and for the mouse, at the same press");
    assert!(d.page.want.is_some(), "on the way into a room");
}

/// Finding 4 (in a game): a nonce that came late (here the server took
/// its time with it) waits for the next press, and that is a press in a
/// game with the mouse locked. The page asks the client then, and the
/// window takes the mouse back to ask (`Shell::ask_identity` lets go of
/// the lock as the client's doing, SPEC-E.2.4): the page goes to its
/// pause menu in the middle of a round. The same comes of a nonce asked
/// for again after a press more than 90 s after the first came, and of a
/// server that answered the first with an error (asked again in 30 s).
#[test]
fn review_0083_a_press_in_a_locked_game_raises_the_question_and_pauses_the_round() {
    let (server, _) = kept_on_server();
    let mut d = Desk::new(true, Some(server));
    d.hold_nonce = true;
    d.frames(70);
    d.key(key::ENTER);
    d.frames(8);
    assert!(d.page.client.live, "in a room");
    d.click(W / 2.0, H / 2.0);
    assert!(d.locked && d.page.locked);
    assert!(matches!(d.page.account.step, Step::Nonce(_)));
    // The nonce comes; the client would have to ask: it waits for a press.
    d.hold_nonce = false;
    d.frames(2);
    assert!(matches!(d.page.account.step, Step::Ready { .. }));
    // The player fires.
    mock::with(|h| h.id_refusal = 0);
    d.page.event(Event::PointerDown {
        x: W / 2.0,
        y: H / 2.0,
        button: button::PRIMARY,
        modifiers: Modifiers::default(),
    });
    assert_eq!(mock::with(|h| h.id_challenges.len()), 1);
    assert!(d.page.locked, "asked with the mouse locked, in the round");
    // What the window does to ask: the mouse is the user's.
    d.page.event(Event::PointerLock {
        locked: false,
        why: lock::BY_CLIENT,
    });
    assert!(d.page.paused, "the round goes on behind the pause menu");
}

/// Finding 5: an open the server refuses with 403 (an identity from
/// another ID service, whose assertion `check` never takes, or an
/// account removed) is tried again every 30 s for as long as the page is
/// open: a nonce, a signature by the client and an open, each time. Here
/// 40 rounds, 20 minutes, and the page has not stopped.
#[test]
fn review_0083_a_refused_open_is_tried_again_every_half_minute_for_ever() {
    mock::reset();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.identity = true;
    });
    let origin = "http://localhost:8080";
    let mut a = Account::new();
    let mut now = 1_000i64;
    let newest = || {
        mock::with(|h| {
            let f = h.fetches.pop().expect("a request");
            (f.id, f.url)
        })
    };
    let mut nonce = vec![1u8];
    nonce.extend_from_slice(&[7u8; 88]);
    for _ in 0..40 {
        a.tick(origin, now, &[1, 2, 3]);
        let (id, url) = newest();
        assert!(url.ends_with("/_vy/id/nonce"), "{url}");
        a.answered(id, 200, &nonce, now);
        let Step::Signing { id: request, .. } = a.step else {
            panic!("not signing: {:?}", a.step);
        };
        mock::with(|h| h.id_waiting = false);
        a.signed(request, Ok(b"VYA1 an assertion"), origin, now);
        let (id, url) = newest();
        assert!(url.ends_with("/_vy/keep/arena/open"), "{url}");
        a.answered(id, 403, b"the assertion does not hold\n", now);
        assert_eq!(a.step, Step::Later(now + crate::account::AGAIN_MS));
        now += crate::account::AGAIN_MS;
    }
    assert_eq!(mock::with(|h| h.id_challenges.len()), 40);
    assert_ne!(a.step, Step::Off);
}

/// Finding 6: a page that may not reach its server when it begins (an
/// address that has not confirmed its key in DNS: the client asks first,
/// SPEC-7.4.7) stops its account for the visit and does not begin it
/// when the user lets it reach the server, as the rooms do.
#[test]
fn review_0083_the_account_does_not_begin_when_the_net_is_granted_later() {
    let (server, _) = kept_on_server();
    let mut d = Desk::new(false, Some(server));
    d.frames(3);
    assert_eq!(d.page.account.step, Step::Off);
    mock::with(|h| h.caps.net = true);
    d.page.event(Event::Capability {
        cap: Capability::Net,
        granted: true,
    });
    d.frames(200);
    // "Spela nu": the page reaches its server now.
    d.key(key::ENTER);
    d.frames(8);
    assert!(d.page.client.live, "in a room");
    assert_eq!(d.page.account.step, Step::Off);
    assert!(
        !d.urls.iter().any(|u| u.ends_with("/_vy/id/nonce")),
        "but asks for no nonce"
    );
}

/// What the author was asked about, and holds: a session the server
/// forgot (it started anew: a save gets 403) is opened again once,
/// without the player being asked (the client signs as it has been let),
/// and a second 403 stops the page's account for the visit.
#[test]
fn review_0083_a_forgotten_session_is_opened_again_once_without_asking() {
    mock::reset();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.identity = true;
    });
    let origin = "http://localhost:8080";
    let mut a = Account::new();
    let mut now = 1_000i64;
    let newest = || {
        mock::with(|h| {
            let f = h.fetches.pop().expect("a request");
            (f.id, f.url)
        })
    };
    let mut nonce = vec![1u8];
    nonce.extend_from_slice(&[7u8; 88]);
    let mut session = vec![1u8];
    session.extend_from_slice(&[5u8; 32]);
    session.extend_from_slice(&0u16.to_le_bytes());
    for round in 0..2 {
        a.tick(origin, now, &[1, 2, 3]);
        let (id, _) = newest();
        a.answered(id, 200, &nonce, now);
        let Step::Signing { id: request, .. } = a.step else {
            panic!("round {round}: not signing: {:?}", a.step);
        };
        mock::with(|h| h.id_waiting = false);
        a.signed(request, Ok(b"VYA1 an assertion"), origin, now);
        let (id, url) = newest();
        assert!(url.ends_with("/open"));
        assert_eq!(
            a.answered(id, 200, &session, now),
            crate::account::Came::Kept(Vec::new())
        );
        // What the page has goes to the server, which has nothing.
        a.tick(origin, now, &[1, 2, 3]);
        let (id, url) = newest();
        assert!(url.ends_with("/save"));
        a.answered(id, 403, b"no such session\n", now);
        now += 1_000;
    }
    assert_eq!(a.step, Step::Off, "the second 403 stops it");
    assert_eq!(mock::with(|h| h.id_challenges.len()), 2);
}

/// What a server keeps cannot put the page's settings or keys out of
/// what the menu itself can set: 20 000 blobs, some at random and some
/// in the layout with random bytes in it. After each the settings are in
/// their ranges, no key does two acts, and what the page keeps reads
/// back as itself. A blob that is not in the layout changes nothing.
#[test]
fn review_0083_no_blob_from_the_server_puts_the_settings_out_of_range() {
    mock::reset();
    mock::with(|h| {
        h.caps.storage = true;
    });
    let mut menu = crate::menu::Menu::new("Räv 1").unwrap();
    let mut seed = 0x0083_u64;
    let mut next = move || {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as u32
    };
    let mut changed = 0u32;
    for n in 0..20_000 {
        let mut bytes = |len: usize| -> Vec<u8> { (0..len).map(|_| next() as u8).collect() };
        let blob = if n % 4 == 0 {
            let len = (n * 7) % 300;
            bytes(len)
        } else {
            let mut m = bytes(12 + (n % 60));
            m[0] = [1u8, 2, 3, 4, 5][n % 5];
            m[11] = (n % 70) as u8;
            let mut k = bytes(2 + 4 * (18 + n % 8));
            k[0] = 1;
            k[1] = (18 + n % 8) as u8;
            let mut b = vec![1u8, m.len() as u8];
            b.extend_from_slice(&m);
            b.push(k.len() as u8);
            b.extend_from_slice(&k);
            b
        };
        let before = menu.account_blob();
        menu.take_up_account(&blob);
        let after = menu.account_blob();
        if blob.first() != Some(&1) {
            assert_eq!(after, before, "blob {n}");
        }
        changed += u32::from(after != before);
        let m = &after[2..2 + usize::from(after[1])];
        assert_eq!(m[0], 4);
        assert!((1..=100).contains(&m[1]), "sense, blob {n}");
        assert!(m[2] <= 100 && m[10] <= 100, "volume and music, blob {n}");
        assert!(m[3] <= 1 && m[8] <= 1, "blob {n}");
        assert!(usize::from(m[4]) < crate::menu::GAMES.len(), "blob {n}");
        assert!(m[7] <= 3, "bots, blob {n}");
        let mut seen = Vec::new();
        for code in menu.keys.set.iter().flatten() {
            if *code != crate::keys::NONE {
                assert!(crate::keys::settable(*code), "blob {n}");
                assert!(!seen.contains(code), "a key for two acts, blob {n}");
                seen.push(*code);
            }
        }
        // Read back: the same, but for a name that is blank (or cut
        // inside a letter at 48 bytes), which is not taken up: the page
        // draws a name when it joins with none.
        let mut again = crate::menu::Menu::new("Räv 1").unwrap();
        again.take_up_account(&after);
        let back = again.account_blob();
        let name = core::str::from_utf8(&m[12..12 + usize::from(m[11])]);
        if name.map_or(true, |t| t.trim().is_empty()) {
            assert_eq!(back[2..13], after[2..13], "blob {n}");
            assert_eq!(keys_part(&back), keys_part(&after), "blob {n}");
        } else {
            assert_eq!(back, after, "blob {n}");
        }
    }
    // Most blobs in the layout are taken up, in part or whole.
    assert!(changed > 5_000, "{changed}");
}
