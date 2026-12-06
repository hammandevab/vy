//! The page's tests: the page itself, run against the SDK's mock, talking
//! to a room of the real rules through a network that is late and loses
//! things.

use super::*;
use crate::three::Eye;
use arena_rules::geo::{self, P};
use arena_rules::{wire, State, COOLDOWN, COUNTDOWN, SPEED};
use std::collections::HashMap;
use std::vec;
use vy_sdk::mock;

/// The page's server, in the test: one room of the rules behind the
/// three requests, as `vy-serve` and `vy-room` answer them.
struct Server {
    room: State,
    /// The mock's clock when the room opened.
    opened: i64,
    tickets: Vec<([u8; 16], usize)>,
    made: u8,
    /// Every question numbered a multiple of this is lost on the way.
    lose_every: u32,
    questions: u32,
    joins: u32,
    /// The next question to the room is answered with this status and
    /// not looked at, as a server that has had enough of a player does.
    refuse_next: Option<i32>,
    /// The next question is answered with bytes that are no answer.
    garble_next: bool,
    /// This many of the next requests are lost on the way.
    lose_next: u32,
    /// Askings for a bot more or a bot fewer that reached the room.
    bot_asks: u32,
}

impl Server {
    fn new(opened: i64) -> Server {
        let mut room = State::new();
        room.open(42);
        Server {
            room,
            opened,
            tickets: Vec::new(),
            made: 0,
            lose_every: 0,
            questions: 0,
            joins: 0,
            refuse_next: None,
            garble_next: false,
            lose_next: 0,
            bot_asks: 0,
        }
    }

    /// Answer the request to `url` that reached the server at `at` on the
    /// mock's clock: a status and a body. `None`: it never arrived.
    fn answer(&mut self, url: &str, body: &[u8], at: i64) -> Option<(i32, Vec<u8>)> {
        self.questions += 1;
        if self.lose_every != 0 && self.questions.is_multiple_of(self.lose_every) {
            return None;
        }
        if self.lose_next > 0 {
            self.lose_next -= 1;
            return None;
        }
        let now = at - self.opened;
        self.room.advance(now);
        let verb = url.rsplit('/').next().unwrap();
        assert!(
            url.starts_with("http://localhost:8080/_vy/room/arena/"),
            "{url}"
        );
        Some(match verb {
            "join" => {
                self.joins += 1;
                assert_eq!(body[0], 0, "the page asks for any room");
                let Some(slot) = self.room.join(&body[1..]) else {
                    return Some((503, Vec::new()));
                };
                self.made += 1;
                let ticket = [self.made; 16];
                self.tickets.push((ticket, slot));
                let mut answer = ticket.to_vec();
                answer.extend_from_slice(&[slot as u8, 4]);
                answer.extend_from_slice(b"PROV");
                (200, answer)
            }
            "sync" => {
                if let Some(status) = self.refuse_next.take() {
                    return Some((status, b"too many requests\n".to_vec()));
                }
                let Some(&(_, slot)) = self.tickets.iter().find(|(t, _)| t[..] == body[..16])
                else {
                    return Some((410, Vec::new()));
                };
                let garble = core::mem::take(&mut self.garble_next);
                let room = &mut self.room;
                let bot_asks = &mut self.bot_asks;
                let have = wire::read_ask(&body[16..], |input| {
                    *bot_asks += u32::from(matches!(
                        input,
                        arena_rules::Input::AddBot | arena_rules::Input::RemoveBot
                    ));
                    room.input(slot, input)
                });
                if garble {
                    // The room took the question; what comes back is not
                    // an answer the page can read.
                    return Some((200, b"no answer of the room's".to_vec()));
                }
                let mut view = [0u8; wire::MAX_VIEW];
                let n = wire::write_view(&self.room, slot as u8, have, &mut view);
                (200, view[..n].to_vec())
            }
            other => panic!("the page asked for {other}"),
        })
    }
}

/// A page, its server and the way between them.
struct Play {
    page: Page,
    server: Server,
    /// Ms a question takes to the server, and an answer back.
    up: i64,
    down: i64,
    /// When each question was sent.
    sent: HashMap<i32, i64>,
    /// Answers on their way back: when they arrive, for which request.
    coming: Vec<(i64, i32, i32, Vec<u8>)>,
}

impl Play {
    fn new(up: i64, down: i64) -> Play {
        mock::reset();
        // The room's clock is nothing like the page's.
        mock::with(|h| {
            h.caps.net = true;
            h.now_ms = 5_000_000;
        });
        let page = Page::init(
            Window {
                width: 1280.0,
                height: 800.0,
                scale: 1.0,
            },
            1,
        )
        .unwrap();
        Play {
            page,
            server: Server::new(4_990_000),
            up,
            down,
            sent: HashMap::new(),
            coming: Vec::new(),
        }
    }

    fn now(&self) -> i64 {
        mock::with(|h| h.now_ms)
    }

    /// One frame of 16 ms: the network first, then the page.
    fn frame(&mut self) {
        self.tick(16);
    }

    /// One frame of `ms`.
    fn tick(&mut self, ms: i32) {
        let now = self.pass(ms);
        mock::run_frame(&mut self.page, ms).unwrap();
        mock::with(|h| assert!(h.refusals.is_empty(), "{:?}", h.refusals));
        // The page has one question on its way at most, and leaves no
        // request open behind it.
        assert!(mock::with(|h| h.fetches.len()) <= 1, "requests left open");
        self.leaving(now);
    }

    /// What the page has asked and the network has not yet seen leaves
    /// at `now`.
    fn leaving(&mut self, now: i64) {
        for id in mock::with(|h| h.fetches.iter().map(|f| f.id).collect::<Vec<i32>>()) {
            self.sent.entry(id).or_insert(now);
        }
    }

    /// `ms` pass and the network does its work; no frame is drawn, as
    /// none is for a page that is hidden. The mock's clock afterwards.
    fn pass(&mut self, ms: i32) -> i64 {
        let now = mock::with(|h| {
            h.now_ms += i64::from(ms);
            h.now_ms
        });
        // Questions the page has asked.
        let open: Vec<(i32, String, Vec<u8>)> = mock::with(|h| {
            h.fetches
                .iter()
                .filter(|f| f.answer.is_none())
                .map(|f| (f.id, f.url.clone(), f.body.clone()))
                .collect()
        });
        for (id, url, body) in open {
            let Some(&sent) = self.sent.get(&id) else {
                continue;
            };
            if sent == i64::MIN || now < sent + self.up {
                continue;
            }
            // Reached the server: answered there, as of then.
            self.sent.insert(id, i64::MIN);
            match self.server.answer(&url, &body, sent + self.up) {
                Some((status, answer)) => {
                    self.coming
                        .push((sent + self.up + self.down, id, status, answer));
                }
                // Lost: the client gives up after a while.
                None => self.coming.push((sent + 300, id, -31, Vec::new())),
            }
        }
        let mut k = 0;
        while k < self.coming.len() {
            if self.coming[k].0 > now {
                k += 1;
                continue;
            }
            let (_, id, status, answer) = self.coming.remove(k);
            // A request that failed has no body, and stays open with the
            // host until the page reads its end or lets go of it, as any other.
            let bytes = answer.len() as i32;
            assert!(mock::with(|h| h.answer_fetch(id, answer)));
            self.page.event(Event::FetchDone {
                request: id,
                status,
                bytes,
            });
        }
        now
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.frame();
        }
    }

    fn keys(&mut self, down: &[i32]) {
        mock::with(|h| h.keys_down = down.to_vec());
    }

    /// The place the page's player has in the room.
    fn slot(&self) -> usize {
        self.page.client.you as usize
    }

    /// Where the room has the player's figure now.
    fn there(&self) -> P {
        let now = self.now() - self.server.opened;
        let f = &self.server.room.fig[self.slot()];
        // The room has been run to its last question; from there the
        // figure keeps its course.
        f.pos(now.max(f.t))
    }

    /// Where the page draws the player's figure.
    fn here(&self) -> P {
        let f = *self.page.client.mine().unwrap();
        let (x, y) = self.page.client.shown(&f, self.now());
        (x as i32, y as i32)
    }

    fn texts(&self) -> Vec<String> {
        mock::with(|h| h.sem.iter().map(|n| n.text.clone()).collect())
    }

    fn says(&self, words: &str) -> bool {
        self.texts().iter().any(|t| t.contains(words))
    }
}

fn apart(a: P, b: P) -> f32 {
    (geo::isqrt(geo::dist2(a, b)) as f32) / M as f32
}

#[test]
fn the_page_comes_in_to_a_room_and_says_which() {
    let mut play = Play::new(20, 20);
    play.frame();
    assert!(play.says("Ansluter"), "{:?}", play.texts());
    play.frames(60);
    assert_eq!(play.server.joins, 1);
    assert!(play.says("Rum PROV"), "{:?}", play.texts());
    assert!(play.says("Väntar på fler spelare"));
    // It is in the room under the name it drew, and knows its place.
    let me = play.server.room.fig[play.slot()];
    assert!(me.present && !me.bot);
    let name = core::str::from_utf8(&me.name[..me.name_len as usize]).unwrap();
    assert_eq!(name, play.page.name);
    assert!(play.says(&cat(&[name, " (du)"])));
    assert!(play.says("Kraft 100"));
    // Alone in the lobby it asks seldom: nothing can happen.
    let before = play.server.questions;
    play.frames(125);
    let asked = play.server.questions - before;
    assert!(
        (10..=20).contains(&asked),
        "{asked} questions in two seconds"
    );
}

#[test]
fn the_page_knows_the_room_s_clock() {
    for (up, down) in [(0, 0), (20, 20), (60, 20), (10, 90)] {
        let mut play = Play::new(up, down);
        play.frames(120);
        let truth = play.now() - play.server.opened;
        let thinks = play.page.client.room_now(play.now());
        // Off by half of what the two ways differ, and a frame.
        let most = (up - down).abs() / 2 + 20;
        assert!(
            (thinks - truth).abs() <= most,
            "{up}/{down}: {thinks} for {truth}"
        );
    }
}

#[test]
fn a_key_moves_the_figure_at_once_and_the_room_agrees_in_the_end() {
    for (up, down) in [(0, 0), (30, 30), (80, 60)] {
        let mut play = Play::new(up, down);
        play.frames(90);
        let start = play.here();
        assert_eq!(start, play.there());
        play.keys(&[KEY_A]);
        play.frame();
        // The frame the key goes down, the figure is on its way.
        assert_eq!(play.here(), (start.0 - 16 * SPEED, start.1), "{up}/{down}");
        // While it runs, the page draws it ahead of where the room has it
        // now: where the room will have it once the key has got there.
        play.frames(60);
        let lead = play.there().0 - play.here().0;
        let ms = i64::from(lead / SPEED);
        assert!(
            ms >= 0 && ms <= up + down + 60,
            "{up}/{down}: {ms} ms ahead"
        );
        play.keys(&[]);
        play.frames(90);
        // At rest they agree to the hair, and it has run about six metres
        // a second for the second the key was held.
        assert!(apart(play.here(), play.there()) < 0.001, "{up}/{down}");
        let ran = apart(play.there(), start);
        assert!((5.5..=7.0).contains(&ran), "{up}/{down}: ran {ran} m");
        assert_eq!(play.server.room.fig[play.slot()].want, (0, 0));
    }
}

#[test]
fn the_figure_follows_the_keys_through_any_turns() {
    let mut play = Play::new(40, 30);
    play.frames(90);
    // A walk with turns and stops, each held for a while; up on the
    // screen is the arena's +y.
    let legs: [(&[i32], u32, (i32, i32)); 6] = [
        (&[KEY_W], 20, (0, 1)),
        (&[KEY_W, KEY_A], 25, (-1, 1)),
        (&[KEY_LEFT], 15, (-1, 0)),
        (&[], 10, (0, 0)),
        (&[KEY_S, KEY_RIGHT], 30, (1, -1)),
        (&[KEY_DOWN], 12, (0, -1)),
    ];
    let mut worst = 0.0f32;
    for (keys, frames, way) in legs {
        play.keys(keys);
        let before = play.here();
        play.frames(frames);
        // It went the way of the keys, give or take what the room had
        // it do while the last turn was on its way there.
        let moved = (
            (play.here().0 - before.0) as f32 / M as f32,
            (play.here().1 - before.1) as f32 / M as f32,
        );
        let len = math::sqrt((way.0 * way.0 + way.1 * way.1) as f32).max(1.0);
        let along = (moved.0 * way.0 as f32 + moved.1 * way.1 as f32) / len;
        let aside = (moved.0 * way.1 as f32 - moved.1 * way.0 as f32) / len;
        let should = if way == (0, 0) {
            0.0
        } else {
            frames as f32 * 0.016 * 6.0
        };
        assert!(
            (along - should).abs() < 0.8 && aside.abs() < 0.8,
            "keys {keys:?}: {along} m along and {aside} m aside, for {should}"
        );
        if way == (0, 0) {
            assert!(
                moved.0.abs() + moved.1.abs() < 0.8,
                "keys {keys:?}: {moved:?}"
            );
        }
        // Never far from where the room will have it.
        let step = geo::step_towards(way, SPEED);
        let ahead = (
            play.there().0 + step.0 * play.page.client.lead as i32,
            play.there().1 + step.1 * play.page.client.lead as i32,
        );
        worst = worst.max(apart(play.here(), ahead));
    }
    assert!(worst < 1.0, "{worst} m from where the room will have it");
    play.keys(&[]);
    play.frames(90);
    assert!(apart(play.here(), play.there()) < 0.001);
}

#[test]
fn questions_that_are_lost_cost_time_and_nothing_else() {
    let mut play = Play::new(20, 20);
    play.server.lose_every = 3;
    play.frames(120);
    assert!(play.says("Rum PROV"));
    play.keys(&[KEY_W]);
    play.frames(60);
    play.keys(&[]);
    // The button, held and let go.
    play.page.event(Event::PointerMove {
        x: 900.0,
        y: 300.0,
        buttons: 0,
        modifiers: Modifiers::default(),
    });
    play.page.event(Event::PointerDown {
        x: 900.0,
        y: 300.0,
        button: button::PRIMARY,
        modifiers: Modifiers::default(),
    });
    play.frames(40);
    assert!(play.server.room.fig[play.slot()].trigger);
    play.page.event(Event::PointerUp {
        x: 900.0,
        y: 300.0,
        button: button::PRIMARY,
        modifiers: Modifiers::default(),
    });
    play.frames(120);
    // What the keys and the button last said is what the room has.
    let me = play.server.room.fig[play.slot()];
    assert_eq!(me.want, (0, 0));
    assert!(!me.trigger);
    assert!(
        apart(play.here(), play.there()) < 0.001,
        "{:?} here, {:?} there",
        play.here(),
        play.there()
    );
    assert!(play.server.questions > 20, "{}", play.server.questions);
}

#[test]
fn a_click_however_short_is_one_shot() {
    let mut play = Play::new(30, 30);
    play.frames(90);
    let (x, y) = (800.0, 250.0);
    let m = Modifiers::default();
    play.page.event(Event::PointerMove {
        x,
        y,
        buttons: 0,
        modifiers: m,
    });
    // Down and up between two frames.
    play.page.event(Event::PointerDown {
        x,
        y,
        button: button::PRIMARY,
        modifiers: m,
    });
    play.page.event(Event::PointerUp {
        x,
        y,
        button: button::PRIMARY,
        modifiers: m,
    });
    let mut fired = 0;
    let mut last = 0;
    for _ in 0..90 {
        play.frame();
        let shots = &play.server.room.shots[..play.server.room.n_shots];
        if let Some(s) = shots.last().filter(|s| s.id != last) {
            last = s.id;
            fired += 1;
        }
    }
    assert_eq!(fired, 1);
    assert!(!play.server.room.fig[play.slot()].trigger);
    // Held, it fires as often as the rules let it.
    play.page.event(Event::PointerDown {
        x,
        y,
        button: button::PRIMARY,
        modifiers: m,
    });
    let mut fired = 0;
    for _ in 0..125 {
        play.frame();
        let shots = &play.server.room.shots[..play.server.room.n_shots];
        if let Some(s) = shots.last().filter(|s| s.id != last) {
            fired += i64::from(s.id - last);
            last = s.id;
        }
    }
    play.page.event(Event::PointerUp {
        x,
        y,
        button: button::PRIMARY,
        modifiers: m,
    });
    play.frames(30);
    assert!(!play.server.room.fig[play.slot()].trigger);
    let most = 2_000 / COOLDOWN + 1;
    assert!(
        (most - 2..=most).contains(&fired),
        "{fired} shots in two seconds"
    );
}

#[test]
fn the_pointer_aims_where_it_points_on_the_floor() {
    let mut play = Play::new(20, 20);
    play.frames(90);
    for (x, y) in [
        (900.0, 200.0),
        (200.0, 600.0),
        (640.0, 100.0),
        (1100.0, 700.0),
    ] {
        play.page.event(Event::PointerMove {
            x,
            y,
            buttons: 0,
            modifiers: Modifiers::default(),
        });
        play.frames(30);
        // The way from the figure to the point of the floor under the pointer.
        let eye = play.page.three.eye(1280.0, 800.0);
        let (fx, fz) = eye.floor(x, y, three::AIM_HEIGHT).unwrap();
        let me = play.there();
        let want = math::heading(fx - me.0 as f32 / M as f32, fz - me.1 as f32 / M as f32);
        let aim = play.server.room.fig[play.slot()].aim;
        let has = math::heading(f32::from(aim.0), f32::from(aim.1));
        let off = (want - has + core::f32::consts::PI).rem_euclid(core::f32::consts::TAU)
            - core::f32::consts::PI;
        assert!(off.abs() < 0.02, "pointer at {x}, {y}: {off} rad off");
    }
}

#[test]
fn what_the_eye_sees_at_a_point_of_the_window_is_what_is_drawn_there() {
    let eye = Eye::over([3.0, 0.0, -7.0], three::NEAR_BY, 1280.0, 800.0);
    for (x, z) in [(3.0, -7.0), (-10.0, 4.0), (14.0, -15.0), (0.0, 20.0)] {
        let p = [x, three::AIM_HEIGHT, z];
        let (sx, sy) = eye.project(p).unwrap();
        let (bx, bz) = eye.floor(sx, sy, three::AIM_HEIGHT).unwrap();
        assert!((bx - x).abs() < 0.01 && (bz - z).abs() < 0.01, "{x}, {z}");
    }
    // What the eye looks at is in the middle of the window, and up on
    // the screen is further away.
    let (mx, my) = eye.project([3.0, 0.0, -7.0]).unwrap();
    assert!((mx - 640.0).abs() < 0.01 && (my - 400.0).abs() < 0.01);
    let further = eye.project([3.0, 0.0, 3.0]).unwrap();
    assert!(further.1 < 400.0 && (further.0 - 640.0).abs() < 0.01);
    // Above the horizon there is no floor.
    assert_eq!(eye.floor(640.0, -4_000.0, 0.0), None);
}

#[test]
fn b_asks_for_a_bot_and_a_round_begins() {
    let mut play = Play::new(20, 20);
    play.frames(90);
    let key = |code| Event::KeyDown {
        code,
        modifiers: Modifiers::default(),
        repeat: false,
    };
    play.page.event(key(KEY_B));
    play.page.event(key(KEY_B));
    play.frames(30);
    assert_eq!(play.server.room.present(), 3);
    assert!(play.says("Runda 1 börjar om"), "{:?}", play.texts());
    play.page.event(key(KEY_N));
    play.frames(30);
    assert_eq!(play.server.room.present(), 2);
    // A key held down is one asking, not one for every repeat.
    play.page.event(Event::KeyDown {
        code: KEY_B,
        modifiers: Modifiers::default(),
        repeat: true,
    });
    play.frames(30);
    assert_eq!(play.server.room.present(), 2);
    // Through the countdown and into the round; in a round the page asks
    // every frame the answers allow.
    play.frames((COUNTDOWN / 16) as u32 + 20);
    assert!(play.says("Runda 1 av 5 · 2 kvar"), "{:?}", play.texts());
    let before = play.server.questions;
    play.frames(60);
    let asked = play.server.questions - before;
    assert!(
        asked >= 18,
        "{asked} questions in a second with 40 ms each way"
    );
}

#[test]
fn a_room_that_has_forgotten_the_player_is_joined_again() {
    let mut play = Play::new(20, 20);
    play.frames(90);
    assert_eq!(play.server.joins, 1);
    // The server lets go of everyone, as after ten quiet seconds.
    let slot = play.slot();
    play.server.tickets.clear();
    play.server.room.leave(slot);
    play.keys(&[KEY_D]);
    play.frames(90);
    assert_eq!(play.server.joins, 2);
    assert!(play.says("Rum PROV"));
    // The key that was down all the while still counts.
    let me = play.server.room.fig[play.slot()];
    assert_eq!(me.want, (SPEED, 0));
    play.keys(&[]);
    play.frames(90);
    assert!(apart(play.here(), play.there()) < 0.001);
}

#[test]
fn a_server_that_goes_quiet_is_said_to_be_and_then_given_up() {
    let mut play = Play::new(20, 20);
    play.frames(90);
    // Nothing arrives any more.
    play.server.lose_every = 1;
    play.frames(((QUIET_MS + 600) / 16) as u32);
    assert!(play.says("Servern svarar inte"), "{:?}", play.texts());
    play.frames((LOST_MS / 16) as u32);
    // It is out, and asking to come in again.
    assert!(
        play.says("Ingen kontakt") || play.says("Ansluter"),
        "{:?}",
        play.texts()
    );
    // The server is back: so is the page.
    play.server.lose_every = 0;
    play.server.tickets.clear();
    play.frames(300);
    assert!(play.says("Rum PROV"), "{:?}", play.texts());
    assert_eq!(play.server.joins, 2);
}

#[test]
fn the_others_glide_and_never_jump_within_a_round() {
    let mut play = Play::new(50, 40);
    play.frames(90);
    for _ in 0..5 {
        play.page.client.bots(1);
    }
    play.frames((COUNTDOWN / 16) as u32 + 40);
    assert_eq!(play.page.client.world.phase, Phase::Play);
    let mut last: HashMap<u8, (f32, f32)> = HashMap::new();
    let mut furthest = 0.0f32;
    let mut turns = 0;
    let mut courses: HashMap<u8, P> = HashMap::new();
    for _ in 0..400 {
        play.frame();
        let c = &play.page.client;
        if c.world.phase != Phase::Play {
            break;
        }
        let now = play.now();
        for f in &c.world.fig[..c.world.n_fig] {
            if f.slot == c.you || !f.is(flag::ALIVE) {
                last.remove(&f.slot);
                continue;
            }
            let at = c.shown(f, now);
            if let Some(was) = last.insert(f.slot, at) {
                let d =
                    math::sqrt((at.0 - was.0) * (at.0 - was.0) + (at.1 - was.1) * (at.1 - was.1));
                furthest = furthest.max(d / M as f32);
            }
            if courses.insert(f.slot, f.step) != Some(f.step) {
                turns += 1;
            }
        }
    }
    // A frame is 16 ms and a figure runs 6 m/s: a tenth of a metre. A
    // turn is learnt of up to a fifth of a second late here (90 ms there
    // and back, one question at a time), by when the figure is as much as
    // two metres from where it was thought to be; the glide takes it
    // there over several frames instead of one.
    assert!(turns > 30, "{turns} turns: the bots were at it");
    assert!(furthest < 0.45, "a figure moved {furthest} m in a frame");
}

#[test]
fn a_round_is_drawn_with_every_figure_and_within_the_layer_s_limits() {
    let mut play = Play::new(20, 20);
    play.frames(90);
    for _ in 0..9 {
        play.page.client.bots(1);
    }
    play.frames((COUNTDOWN / 16) as u32 + 400);
    let (scenes, meshes) = mock::with(|h| {
        let ops = h.frame_ops();
        (
            ops.iter()
                .filter(|o| matches!(o, mock::Op::Scene(_)))
                .count(),
            ops.iter()
                .filter(|o| matches!(o, mock::Op::Mesh { .. }))
                .count(),
        )
    });
    assert_eq!(scenes, 1);
    // The floor, the walls, ten figures and the player's mark at least;
    // far below what a list may hold (SPEC-D.4.3).
    assert!((13..400).contains(&meshes), "{meshes} meshes");
    assert_eq!(mock::with(|h| h.models.len()), 7);
    // Ten rows in the table.
    let rows = mock::with(|h| {
        h.sem
            .iter()
            .filter(|n| n.role == Role::ListItem as i32)
            .count()
    });
    assert_eq!(rows, 10);
    assert!(mock::with(|h| h.frame_requests) > 0);
}

#[test]
fn the_origin_is_read_from_its_block() {
    assert_eq!(origin(), DEFAULT_ORIGIN);
    assert_eq!(parse_origin(&ORIGIN), "http://localhost:8080");
    let mut block = [b' '; ORIGIN_LEN];
    let written = b"VY-SITE-ORIGIN https://vy.example";
    block[..written.len()].copy_from_slice(written);
    assert_eq!(parse_origin(&block), "https://vy.example");
    // Anything else is the default: nothing but an origin is believed.
    for bad in [
        &b"VY-SITE-ORIGIN ftp://x"[..],
        b"VY-SITE-ORIGIN ",
        b"SOMETHING https://x",
        b"",
        &[0xFF; 40],
    ] {
        assert_eq!(parse_origin(bad), DEFAULT_ORIGIN);
    }
    // The block is once in the module, as the publisher's tool needs it.
    assert_eq!(&ORIGIN[..ORIGIN_MARKER.len()], ORIGIN_MARKER);
    assert!(ORIGIN[b"VY-SITE-ORIGIN http://localhost:8080".len()..]
        .iter()
        .all(|b| *b == b' '));
}

#[test]
fn numbers_and_names_are_written_as_they_should() {
    assert_eq!(number(0), "0");
    assert_eq!(number(1_234_567_890), "1234567890");
    assert_eq!(cat(&["a", "", "bc"]), "abc");
    mock::reset();
    let name = a_name();
    assert!(name.len() <= arena_rules::NAME, "{name}");
    let mut clean = [0u8; arena_rules::NAME];
    let n = wire::clean_name(name.as_bytes(), &mut clean);
    assert_eq!(&clean[..n], name.as_bytes(), "the room keeps it as it is");
    for animal in ANIMALS {
        assert!(animal.len() + 3 <= arena_rules::NAME, "{animal}");
    }
    let _ = vec![0u8; 1];
}

#[test]
fn a_fast_screen_asks_no_more_often_than_a_server_allows() {
    // A server lets a player ask 120 times a second (vy_room::Limits).
    // On a screen of 240 frames a second and a server on the same
    // machine, a question a frame would be twice that.
    for ms in [4, 7, 16] {
        let mut play = Play::new(0, 0);
        for _ in 0..(1_500 / ms) {
            play.tick(ms);
        }
        play.page.client.bots(1);
        for _ in 0..((COUNTDOWN + 500) / i64::from(ms)) {
            play.tick(ms);
        }
        assert_eq!(play.page.client.world.phase, Phase::Play);
        let before = play.server.questions;
        for _ in 0..(1_000 / ms) {
            play.tick(ms);
        }
        let asked = play.server.questions - before;
        assert!(
            (40..=90).contains(&asked),
            "{asked} questions a second at {ms} ms a frame"
        );
    }
}

#[test]
fn what_a_refused_question_carried_is_asked_again() {
    let mut play = Play::new(20, 20);
    play.frames(90);
    let (x, y) = (800.0, 250.0);
    let m = Modifiers::default();
    play.page.event(Event::PointerMove {
        x,
        y,
        buttons: 0,
        modifiers: m,
    });
    // The server refuses the next question, the one that carries a short
    // click: a click is said once only.
    play.server.refuse_next = Some(429);
    play.page.event(Event::PointerDown {
        x,
        y,
        button: button::PRIMARY,
        modifiers: m,
    });
    play.page.event(Event::PointerUp {
        x,
        y,
        button: button::PRIMARY,
        modifiers: m,
    });
    let mut fired = 0;
    let mut last = 0;
    for _ in 0..60 {
        play.frame();
        let shots = &play.server.room.shots[..play.server.room.n_shots];
        if let Some(s) = shots.last().filter(|s| s.id != last) {
            last = s.id;
            fired += 1;
        }
    }
    assert_eq!(play.server.refuse_next, None, "the question was refused");
    assert_eq!(fired, 1, "the click was one shot all the same");
    assert!(!play.server.room.fig[play.slot()].trigger);
    // And so is the asking for a bot.
    play.server.refuse_next = Some(503);
    play.page.client.bots(1);
    play.frames(30);
    assert_eq!(play.server.refuse_next, None);
    assert_eq!(play.server.room.present(), 2, "the bot came all the same");
}

#[test]
fn nothing_said_once_is_lost_with_a_question() {
    // Every third question never arrives, and the player presses B nine
    // times and then N nine times, twice over: each pressing reaches the
    // room, once (granskning 0047, fynd 7: before, four of five did).
    let mut play = Play::new(20, 20);
    play.server.lose_every = 3;
    play.frames(120);
    assert!(play.says("Rum PROV"));
    for turn in 1..=2 {
        for more in [1, -1] {
            for _ in 0..9 {
                play.page.client.bots(more);
                play.frames(7);
            }
            play.frames(40);
            assert_eq!(
                play.server.bot_asks,
                (turn - 1) * 18 + if more > 0 { 9 } else { 18 },
                "turn {turn}"
            );
            // Nine more fill the room. (How many nine fewer take away
            // depends on who stands in a round by then.)
            if more > 0 {
                assert_eq!(play.server.room.present(), 10, "turn {turn}");
            }
        }
    }
    assert!(play.server.questions > 40, "{}", play.server.questions);

    // An answer that cannot be read came from a room that took the
    // question: the bot is not asked for a second time (uppföljningen,
    // U5: a page that could read no answer asked for a bot in every
    // question).
    let mut play = Play::new(20, 20);
    play.frames(90);
    let asked = mock::with(|h| h.last_fetch);
    play.page.client.bots(1);
    // The next question the page asks is the one for the bot.
    while mock::with(|h| h.last_fetch) == asked {
        play.frame();
    }
    play.server.garble_next = true;
    play.frames(60);
    assert!(!play.server.garble_next);
    assert_eq!(play.server.bot_asks, 1);
    assert_eq!(play.server.room.present(), 2);
}

#[test]
fn a_click_is_not_made_while_the_page_is_hidden() {
    // A short click goes with a question that is lost, and the tab is
    // hidden before the page knows. When it is shown again nothing is
    // fired that the player did not ask for then, and the time the page
    // was hidden is not taken for the network's (uppföljningen, U5).
    let mut play = Play::new(20, 20);
    play.frames(90);
    play.page.client.bots(1);
    play.frames(400);
    assert_eq!(play.server.room.phase, arena_rules::Phase::Play);
    let m = Modifiers::default();
    let (x, y) = (800.0, 250.0);
    play.page.event(Event::PointerMove {
        x,
        y,
        buttons: 0,
        modifiers: m,
    });
    play.keys(&[KEY_D]);
    play.frames(20);
    let lead = play.page.client.lead;
    let asked = mock::with(|h| h.last_fetch);
    play.page.event(Event::PointerDown {
        x,
        y,
        button: button::PRIMARY,
        modifiers: m,
    });
    play.page.event(Event::PointerUp {
        x,
        y,
        button: button::PRIMARY,
        modifiers: m,
    });
    // The next question the page asks is the one with the click (it asks
    // one at a time), and that one never arrives.
    while mock::with(|h| h.last_fetch) == asked {
        play.frame();
    }
    play.server.lose_next = 1;
    // Hidden: the host lets go of the keys (SPEC-5.2.6).
    play.keys(&[]);
    assert!(!play.page.event(Event::Visibility { visible: false }));
    let now = play.now();
    play.leaving(now);
    let fired = |play: &Play| {
        play.server.room.shots[..play.server.room.n_shots]
            .iter()
            .filter(|s| usize::from(s.owner) == play.slot())
            .count()
    };
    let mut seen = 0;
    for _ in 0..60 {
        play.pass(16);
        seen = seen.max(fired(&play));
    }
    assert_eq!(play.server.lose_next, 0, "the click's question was lost");
    assert!(play.page.event(Event::Visibility { visible: true }));
    for _ in 0..90 {
        play.frame();
        seen = seen.max(fired(&play));
    }
    assert_eq!(seen, 0, "a shot was fired behind the player's back");
    let me = play.server.room.fig[play.slot()];
    assert!(!me.trigger && me.want == (0, 0), "{me:?}");
    assert!(
        play.page.client.lead <= lead + 10,
        "{} ms of lead before, {} after",
        lead,
        play.page.client.lead
    );
}

#[test]
fn a_page_that_is_hidden_tells_its_room_to_stand_still() {
    // A key and the button are down when the tab is hidden. No frame is
    // drawn after that and no question asked, so the room is told then:
    // the figure stops and lets go of the trigger (granskning 0047,
    // fynd 12: before, it ran on and fired until the room let go of it).
    for (up, down) in [(20, 20), (150, 60)] {
        let mut play = Play::new(up, down);
        play.frames(90);
        play.page.client.bots(1);
        play.frames(400);
        assert_eq!(play.server.room.phase, arena_rules::Phase::Play);
        let m = Modifiers::default();
        play.page.event(Event::PointerMove {
            x: 900.0,
            y: 300.0,
            buttons: 0,
            modifiers: m,
        });
        play.page.event(Event::PointerDown {
            x: 900.0,
            y: 300.0,
            button: button::PRIMARY,
            modifiers: m,
        });
        play.keys(&[KEY_D]);
        play.frames(30);
        let me = play.server.room.fig[play.slot()];
        assert!(me.trigger && me.want.0 > 0 && me.want.1 == 0, "{me:?}");

        assert!(!play.page.event(Event::Visibility { visible: false }));
        let now = play.now();
        play.leaving(now);
        // Beside the question that may be on its way, and no more.
        assert!(mock::with(|h| h.fetches.len()) <= 2);
        for _ in 0..40 {
            play.pass(16);
        }
        let me = play.server.room.fig[play.slot()];
        assert!(!me.trigger && me.want == (0, 0), "{me:?}");
        // Every request was read to its end.
        assert_eq!(mock::with(|h| h.fetches.len()), 0);

        // Shown again within the time a room waits: the page goes on in
        // its room, and the keys are what they are then.
        play.keys(&[]);
        assert!(play.page.event(Event::Visibility { visible: true }));
        let joins = play.server.joins;
        play.frames(60);
        assert_eq!(play.server.joins, joins);
        assert!(play.says("Rum PROV"));
        let me = play.server.room.fig[play.slot()];
        assert!(!me.trigger && me.want == (0, 0), "{me:?}");
    }
}

#[test]
fn one_slow_answer_does_not_move_the_room_s_clock() {
    let mut play = Play::new(20, 20);
    play.frames(120);
    let wrong = |play: &Play| {
        let truly = play.now() - play.server.opened;
        (play.page.client.room_now(play.now()) - truly).abs()
    };
    assert!(wrong(&play) <= 8, "{}", wrong(&play));
    // One answer takes a second and a half to come back. Taken at its
    // word it would put the room's clock 740 ms off.
    let asked = play.server.questions;
    play.down = 1_500;
    while play.server.questions == asked {
        play.frame();
    }
    play.down = 20;
    let mut worst = 0;
    for _ in 0..200 {
        play.frame();
        worst = worst.max(wrong(&play));
    }
    assert!(worst <= 60, "the clock was {worst} ms off");
    assert!(wrong(&play) <= 10, "and is {} ms off", wrong(&play));
}

#[test]
fn a_page_that_may_not_use_the_net_says_what_that_means() {
    mock::reset();
    mock::with(|h| h.now_ms = 5_000_000);
    let mut page = Page::init(
        Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        },
        1,
    )
    .unwrap();
    for _ in 0..12 {
        mock::with(|h| h.now_ms += 16);
        mock::run_frame(&mut page, 16).unwrap();
    }
    let texts: Vec<String> = mock::with(|h| h.sem.iter().map(|n| n.text.clone()).collect());
    assert!(
        texts.iter().any(|t| t == "Sidan får inte nå sin server."),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("Arena behöver nå sin server.")
                && t.contains("ändrar du det i adressfältet")),
        "{texts:?}"
    );
    // The host refused the page the net, and nothing else of what it
    // asked: the words are drawn inside the window, however narrow.
    mock::with(|h| {
        assert_eq!(h.refusals, ["fetch_begin: E_DENIED"]);
        h.refusals.clear();
    });
    for width in [800.0, 360.0] {
        page.resize(Window {
            width,
            height: 600.0,
            scale: 1.0,
        });
        mock::run_frame(&mut page, 16).unwrap();
        mock::with(|h| assert!(h.refusals.is_empty(), "{:?}", h.refusals));
    }
    // The user says yes (SPEC-7.4.7): the page asks for a room in the
    // next frame, not when its next try was due, and the words go.
    mock::with(|h| {
        h.caps.net = true;
        h.now_ms += 16;
    });
    assert!(page.event(Event::Capability {
        cap: Capability::Net,
        granted: true,
    }));
    mock::run_frame(&mut page, 16).unwrap();
    let asked = mock::with(|h| h.fetches.iter().map(|f| f.url.clone()).collect::<Vec<_>>());
    assert_eq!(asked, ["http://localhost:8080/_vy/room/arena/join"]);
    let texts: Vec<String> = mock::with(|h| h.sem.iter().map(|n| n.text.clone()).collect());
    assert!(
        !texts
            .iter()
            .any(|t| t.starts_with("Arena behöver nå sin server.")),
        "{texts:?}"
    );
}
