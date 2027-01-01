//! Granskning 0103 (Arena 26, grenen flaggan): the page's side of the
//! game of the flag and of first to ten, tried by someone who did not
//! write it. A test marked `#[ignore = "fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0103-flaggan.md`; the
//! others hold on it.

use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::geo::M;
use arena_rules::{mode, wire, Phase, Setup, State, SLOTS};
use vy_sdk::event::{button, key, lock, Modifiers};
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Window};

/// The page with a server of rooms (as granskning 0102's `Desk`), in a
/// window of `w` by `h`: the room is made as the page asks, and the test
/// moves the other figure itself.
struct Desk {
    page: crate::Page,
    w: f32,
    h: f32,
    now: i64,
    room: Option<(State, i64, usize)>,
    /// The codes asked for, and the setups they were asked with.
    asked: Vec<(String, Option<Setup>)>,
    locked: bool,
    last_ops: Vec<Op>,
    refused: Vec<String>,
    /// A view the server sends in the stead of the room's, once.
    instead: Option<Vec<u8>>,
}

impl Desk {
    fn new(w: f32, h: f32) -> Desk {
        mock::reset();
        crate::skar_tests::hand_over();
        mock::with(|h| {
            h.caps.net = true;
            h.caps.storage = true;
        });
        let page = crate::Page::init(
            Window {
                width: w,
                height: h,
                scale: 1.0,
            },
            3,
        )
        .unwrap();
        Desk {
            page,
            w,
            h,
            now: 1_000,
            room: None,
            asked: Vec::new(),
            locked: false,
            last_ops: Vec::new(),
            refused: Vec::new(),
            instead: None,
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
            self.asked.push((code.clone(), setup));
            let mut room = State::new();
            room.open(26);
            let Some(i) = room.join_as(name, setup, wire::join_is_open(said)) else {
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
            if let Some(v) = self.instead.take() {
                return (200, v);
            }
            let mut view = [0u8; wire::MAX_VIEW];
            let n = wire::write_view(room, slot as u8, &mut view);
            (200, view[..n].to_vec())
        } else if url.ends_with("/_vy/id/nonce") {
            (404, Vec::new())
        } else {
            (200, Vec::new())
        }
    }

    fn frame(&mut self) {
        self.now += 16;
        mock::with(|h| h.now_ms = self.now);
        let drawn = mock::run_frame(&mut self.page, 16);
        let (ops, refusals) = mock::with(|h| {
            let ops = h.frame_ops().to_vec();
            h.ops.clear();
            h.logs.clear();
            (ops, core::mem::take(&mut h.refusals))
        });
        self.last_ops = ops;
        for r in refusals {
            if !r.starts_with("state_")
                && !r.starts_with("fetch_")
                && !r.starts_with("pointer_lock")
            {
                self.refused.push(r);
            }
        }
        if let Err(e) = drawn {
            self.refused
                .push(alloc::format!("the frame gave {}", e.name()));
        }
        self.serve();
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.frame();
        }
    }

    /// Frames for `ms` of the page's time, and every text they drew.
    fn texts_for(&mut self, ms: i64) -> Vec<String> {
        let mut all = Vec::new();
        let end = self.now + ms;
        while self.now < end {
            self.frame();
            for (t, _, _) in self.texts() {
                if !all.contains(&t) {
                    all.push(t);
                }
            }
        }
        all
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
        for down in [true, false] {
            let (button, modifiers) = (button::PRIMARY, Modifiers::default());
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

    /// From the start menu into a room of `game` as "play now" makes it,
    /// the mouse locked.
    fn enter(&mut self, game: u8) {
        self.frames(70);
        self.page.menu.show_setup(Setup {
            mode: game,
            ..Setup::DEFAULT
        });
        self.key(key::ENTER);
        self.frames(8);
        assert!(self.page.client.live, "in a room");
        self.click(self.w / 2.0, self.h / 2.0);
        assert!(self.locked);
    }

    fn texts(&self) -> Vec<(String, f32, f32)> {
        self.last_ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, x, y, .. } => Some((text.clone(), *x, *y)),
                _ => None,
            })
            .collect()
    }

    fn until_play(&mut self) {
        let mut n = 0;
        while self.room().phase != Phase::Play && n < 2_000 {
            self.frames(10);
            n += 1;
        }
        self.frames(4);
    }
}

/// A room of the flag from "play now": the player and the bot that
/// fills it, the bot made a figure the test moves (it takes no inputs).
fn flag_room() -> (Desk, usize, usize) {
    let mut d = Desk::new(1280.0, 800.0);
    d.enter(mode::FLAG);
    assert_eq!(d.asked[0].0, "FLAGG1");
    assert_eq!(d.asked[0].1.map(|s| s.mode), Some(mode::FLAG));
    let me = d.slot();
    let foe = (0..SLOTS)
        .find(|&j| j != me && d.room().fig[j].present)
        .expect("the bot");
    d.room().fig[foe].bot = false;
    assert_eq!(d.page.client.world.setup.mode, mode::FLAG);
    (d, me, foe)
}

/// Figure `by` puts out figure `j` in the room, as a player does: it
/// stands two metres off toward the middle, facing it, and fires once;
/// `j` has one point of health left.
fn put_out(d: &mut Desk, j: usize, by: usize) {
    use arena_rules::{shot, trig, Input};
    let room = d.room();
    let t = room.t;
    let q = room.fig[j].pos(t);
    let z = room.fig[j].body(t).z;
    let side = if q.0 < 0 { 2 * M } else { -2 * M };
    room.place_on(by, (q.0 + side, q.1), z + M / 2, 0);
    room.fig[j].hp = 1;
    room.fig[j].armour = 0;
    room.fig[by].ready = t;
    room.fig[by].next_shot = t;
    room.fig[by].reload_end = i64::MAX;
    let eye = shot::eye_of(&room.fig[by].body(t));
    let chest = shot::chest_of(&room.fig[j].body(t));
    let (dx, dy, dz) = (chest.0 - eye.0, chest.1 - eye.1, chest.2 - eye.2);
    let flat = arena_rules::geo::isqrt(dx * dx + dy * dy);
    let (yaw, pitch) = (trig::yaw_of(dx, dy), trig::pitch_of(flat, dz));
    room.fig[by].yaw = yaw;
    let seq = room.fig[by].ack.wrapping_add(1);
    room.input(
        by,
        Input::Shot {
            seq,
            t,
            yaw,
            pitch,
            force: 0,
        },
    );
    assert!(!d.room().fig[j].alive, "put out");
}

/// One of `want` among `texts`, beginning so.
fn said(texts: &[String], want: &str) -> bool {
    texts.iter().any(|t| t.starts_with(want))
}

/// The page reads trådens version 24: the flag where it stands, carried,
/// and lying, and when the player comes back, as the room has them; and
/// a view of version 23 is "another version of Arena". (Green.)
#[test]
fn review_0103_the_page_reads_the_flag_of_version_24() {
    // (Versions 25 to 32 since Arena 27 to 34 read the flag the same.)
    assert_eq!(wire::VERSION, 32);
    let (mut d, me, foe) = flag_room();
    d.until_play();
    let same = |d: &mut Desk, what: &str| {
        d.frames(3);
        let room = d.room().flag;
        let slot = d.slot();
        let back = d.room().fig[slot].back_at;
        let w = &d.page.client.world;
        assert_eq!(w.flag, room, "{what}");
        assert_eq!(w.back_at, back, "{what}");
    };
    same(&mut d, "in the middle");
    assert!(d.page.client.world.flag.home());
    let h = d.room().flag.p;
    d.room().place_on(foe, (h.0, h.1), h.2 + M / 2, 0);
    d.frames(12);
    assert_eq!(usize::from(d.room().flag.by), foe);
    same(&mut d, "carried");
    put_out(&mut d, foe, me);
    same(&mut d, "lying");
    assert_ne!(d.page.client.world.flag.since, i64::MAX);
    // The other back, and the player put out by it.
    d.frames(200);
    assert!(d.room().fig[foe].alive);
    put_out(&mut d, me, foe);
    same(&mut d, "the player out");
    assert_ne!(d.page.client.world.back_at, i64::MAX);
    // A server of the version before.
    let mut view = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(d.room(), me as u8, &mut view);
    let mut old = view[..n].to_vec();
    old[0] = wire::VERSION - 1;
    d.instead = Some(old);
    d.frames(20);
    assert_eq!(
        d.page.trouble,
        Some("Servern kör en annan version av Arena. Ladda om sidan.")
    );
    assert!(d.refused.is_empty(), "{:?}", d.refused);
}

/// What the page says in the game of the flag, in turn: the other takes
/// the flag ("X tog flaggan", then "X har flaggan"), the player puts it
/// out and the flag falls ("Flaggan föll"), the flag goes back by itself
/// ("Flaggan är tillbaka i mitten"), the player takes it ("Du har
/// flaggan – bär hem den till din start") and brings it home ("Blå tog
/// hem flaggan och vann rundan"), and a round whose time runs out
/// ("Tiden är ute: ingen tog hem flaggan"); the score says "av 4" under
/// each side's rounds, and the small map has the flag's yellow. (Green.)
#[test]
fn review_0103_the_page_says_where_the_flag_is_in_every_turn() {
    let (mut d, me, foe) = flag_room();
    d.until_play();
    let name = String::from(d.page.client.world.fig[foe].name());
    let yellow = d
        .last_ops
        .iter()
        .any(|o| matches!(o, Op::Rect { color, .. } if *color == 0xF2C2_1EFF));
    let mut missing = Vec::new();
    let mut check = |texts: &[String], want: &str| {
        if !said(texts, want) {
            missing.push(alloc::format!("{want:?} not among {texts:?}"));
        }
    };
    let t = d.texts_for(200);
    check(&t, "av 4");
    // The other takes it.
    let h = d.room().flag.p;
    d.room().place_on(foe, (h.0, h.1), h.2 + M / 2, 0);
    let t = d.texts_for(4_000);
    check(&t, &alloc::format!("{name} tog flaggan"));
    check(&t, &alloc::format!("{name} har flaggan"));
    // The player puts it out: the flag falls.
    put_out(&mut d, foe, me);
    let t = d.texts_for(1_000);
    check(&t, "Flaggan föll");
    // It goes back by itself.
    d.room().flag.since -= arena_rules::flag::RETURNS;
    let t = d.texts_for(1_000);
    check(&t, "Flaggan är tillbaka i mitten");
    // The player takes it and brings it home.
    let h = d.room().flag.p;
    d.room().place_on(me, (h.0, h.1), h.2 + M / 2, 0);
    let t = d.texts_for(4_500);
    check(&t, "Du har flaggan – bär hem den till din start");
    let team = d.room().fig[me].team;
    let side = d.room().side(team);
    let home = d.room().the_map().spawn(side, 2);
    d.room().place(me, home, 0);
    let t = d.texts_for(1_000);
    let team = crate::client::TEAMS[usize::from(d.room().fig[me].team)];
    check(
        &t,
        &alloc::format!("{team} tog hem flaggan och vann rundan"),
    );
    // The next round, its time out.
    d.until_play();
    let at = d.room().t + 200;
    d.room().phase_end = at;
    let t = d.texts_for(1_000);
    check(&t, "Tiden är ute: ingen tog hem flaggan");
    assert!(yellow, "the flag on the small map");
    assert!(missing.is_empty(), "{missing:#?}");
    assert!(d.refused.is_empty(), "{:?}", d.refused);
}

/// Fynd 5. Put out, the player is told when it comes back: "Tillbaka vid
/// din start om 3", 2, 1. The page puts "X slog ut dig" in the line in
/// the middle when the player is put out, for 3.5 s, and the countdown is
/// shown only when that line is empty: the player comes back after 3 s,
/// so the countdown is never seen. (The case `flaggtillbaka` shows it
/// because its moment puts the player out without anyone doing it.)
#[test]
fn review_0103_one_put_out_sees_when_it_comes_back() {
    let (mut d, me, foe) = flag_room();
    d.until_play();
    put_out(&mut d, me, foe);
    let t = d.texts_for(arena_rules::flag::RESPAWN + 200);
    assert!(d.room().fig[me].alive);
    assert!(
        said(&t, "Tillbaka vid din start om"),
        "while out the page said: {t:?}"
    );
}

/// In the game of the flag the table does not come up when the player is
/// out, and the line does not say "Du är ute tills nästa runda"; held up
/// with Tab it says "först till 4 rundor". In Utslagning it says "först
/// till 10 rundor". (Green.)
#[test]
fn review_0103_the_table_says_four_in_the_flag_game_and_ten_else() {
    let (mut d, me, foe) = flag_room();
    d.until_play();
    put_out(&mut d, me, foe);
    let t = d.texts_for(2_000);
    assert!(
        !t.iter().any(|s| s.contains("först till")),
        "a table when out: {t:?}"
    );
    assert!(!said(&t, "Du är ute tills nästa runda"));
    mock::with(|h| h.keys_down = alloc::vec![key::TAB]);
    let t = d.texts_for(300);
    mock::with(|h| h.keys_down.clear());
    assert!(
        t.iter().any(|s| s.contains("– först till 4 rundor, runda")),
        "{t:?}"
    );
    // Utslagning.
    let mut d = Desk::new(1280.0, 800.0);
    d.enter(mode::OUT);
    assert_eq!(d.asked[0].0, "UT1");
    d.until_play();
    mock::with(|h| h.keys_down = alloc::vec![key::TAB]);
    let t = d.texts_for(300);
    mock::with(|h| h.keys_down.clear());
    assert!(
        t.iter()
            .any(|s| s.contains("– först till 10 rundor, runda")),
        "{t:?}"
    );
    assert!(!t.iter().any(|s| s == "av 4"));
}

/// The flag's cloth is turned to the eye from every side: from eight
/// places around the flag, six metres off and facing it, the cloth's
/// thin side points within 20 degrees of the way the eye looks at it,
/// and the pole stands under it. (Green.)
#[test]
fn review_0103_the_cloth_is_seen_from_every_side() {
    let (mut d, me, foe) = flag_room();
    d.until_play();
    // The other out of the way.
    d.room().place(foe, (20 * M, 15 * M), 0);
    let h = d.room().flag.p;
    let mut out = Vec::new();
    for k in 0..8u16 {
        // Yaw 0 along +y; the player at 6 m from the flag facing it.
        let yaw = k.wrapping_mul(8_192);
        let dir = arena_rules::trig::flat(yaw);
        let one = i64::from(arena_rules::trig::ONE);
        let p = (
            h.0 - (i64::from(dir.0) * 6 * i64::from(M) / one) as i32,
            h.1 - (i64::from(dir.1) * 6 * i64::from(M) / one) as i32,
        );
        d.room().place(me, p, yaw);
        d.room().fig[me].hp = 100;
        let c = &mut d.page.client;
        let dy = c.pitch;
        c.turn(f64::from(yaw) - c.yaw, dy);
        d.frames(12);
        let eye = d.page.eye(d.now).at;
        let mut cloth = None;
        for o in &d.last_ops {
            let Op::Mesh { args, .. } = o else {
                continue;
            };
            let f = |i: usize| f32::from_le_bytes(args[4 * i..4 * i + 4].try_into().unwrap());
            let len = |a: f32, b: f32, c: f32| libm::sqrtf(a * a + b * b + c * c);
            let cols = [
                len(f(0), f(4), f(8)),
                len(f(1), f(5), f(9)),
                len(f(2), f(6), f(10)),
            ];
            if (cols[0] - 0.72).abs() < 0.01
                && (cols[1] - 0.46).abs() < 0.01
                && (cols[2] - 0.03).abs() < 0.005
            {
                let n = [f(2) / cols[2], f(6) / cols[2], f(10) / cols[2]];
                let at = [f(3), f(7), f(11)];
                cloth = Some((n, at));
            }
        }
        let Some((n, at)) = cloth else {
            out.push(alloc::format!("from {k}: no cloth drawn"));
            continue;
        };
        let v = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
        let vl = libm::sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
        let cos = (n[0] * v[0] + n[1] * v[1] + n[2] * v[2]).abs() / vl;
        if cos < 0.94 {
            out.push(alloc::format!("from {k}: cos {cos:.3}"));
        }
        // The cloth over the flag's place.
        let fx = h.0 as f32 / M as f32;
        let fy = h.1 as f32 / M as f32;
        let off = libm::sqrtf((at[0] - fx).powi(2) + (at[2] - fy).powi(2));
        if off > 0.8 {
            out.push(alloc::format!(
                "from {k}: the cloth {off:.2} m from the pole"
            ));
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// The four games in the start menu, in every window: each name is drawn
/// in the window, the rows are as far apart and nothing of the tab is drawn
/// over them, a click on a name chooses that game, and "play now" with
/// the last of them asks for its room: Flaggan's FLAGG1 when the games
/// were four, Racet's RACET1 since. In the tab of a room of one's own
/// too. (Green.)
#[test]
fn review_0103_the_four_games_fit_the_menu_in_every_window() {
    // (Five games since the race, Arena 32, and large since Arena 37.)
    let names = crate::menu::GAME_NAMES;
    let mut out = Vec::new();
    for (w, h) in [
        (1280.0, 800.0),
        (800.0, 600.0),
        (640.0, 480.0),
        (400.0, 600.0),
    ] {
        for own in [false, true] {
            let mut d = Desk::new(w, h);
            d.frames(70);
            if own {
                // The second tab of the bar: a room of one's own.
                let tab = d.page.menu.places(w, h, crate::menu::Shown::Start).nav[1];
                d.click(tab.x + tab.w / 2.0, tab.y + tab.h / 2.0);
                d.frames(2);
            }
            let texts = d.texts();
            let rows: Vec<(f32, f32)> = names
                .iter()
                .filter_map(|n| texts.iter().find(|(t, _, _)| t == n).map(|t| (t.1, t.2)))
                .collect();
            let tab = if own { "own" } else { "play" };
            if rows.len() != names.len() {
                out.push(alloc::format!(
                    "{w} x {h} {tab}: {} of the {} drawn",
                    rows.len(),
                    names.len()
                ));
                continue;
            }
            for (k, (x, y)) in rows.iter().enumerate() {
                if *x < 0.0 || *y < 0.0 || *x >= w || *y + 14.0 > h {
                    out.push(alloc::format!(
                        "{w} x {h} {tab}: {} at ({x}, {y})",
                        names[k]
                    ));
                }
                // (Large on the tab to play, and as far apart each: Arena 37.)
                let apart = y - rows[k.max(1) - 1].1;
                let wrong = match own {
                    true => (apart - 28.0).abs() > 0.5 && (apart - 21.0).abs() > 0.5,
                    false => apart < 25.5 || (apart - (rows[1].1 - rows[0].1)).abs() > 0.5,
                };
                if k > 0 && wrong {
                    out.push(alloc::format!(
                        "{w} x {h} {tab}: rows {} apart",
                        y - rows[k - 1].1
                    ));
                }
            }
            // Nothing else drawn over the rows, in their column (in the
            // tab to play; a room of one's own has its three columns as
            // before).
            let (x0, y0) = rows[0];
            let y1 = rows[names.len() - 1].1 + 16.0;
            for (t, x, y) in &texts {
                if own || names.contains(&t.as_str()) {
                    continue;
                }
                if *y > y0 - 4.0 && *y < y1 && *x >= x0 - 30.0 && *x < x0 + 120.0 {
                    out.push(alloc::format!(
                        "{w} x {h} {tab}: {t:?} at ({x}, {y}) among the games"
                    ));
                }
            }
            // A click on each name chooses its game.
            for (k, (x, y)) in rows.iter().enumerate() {
                d.click(x + 4.0, y + 6.0);
                d.frames(1);
                if d.page.menu.game() != crate::menu::GAMES[k] {
                    out.push(alloc::format!(
                        "{w} x {h} {tab}: a click on {} chose {}",
                        names[k],
                        d.page.menu.game()
                    ));
                }
            }
            if !own {
                d.key(key::ENTER);
                d.frames(8);
                let asked = d.asked.first().map(|(c, s)| (c.clone(), s.map(|s| s.mode)));
                if asked != Some((String::from("RACET1"), Some(mode::RACE))) {
                    out.push(alloc::format!("{w} x {h}: play now asked {asked:?}"));
                }
            }
            if !d.refused.is_empty() {
                out.push(alloc::format!("{w} x {h} {tab}: refused {:?}", d.refused));
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// Fynd 6. What is said of a match is ten rounds everywhere but in the
/// flag's game, and the games are four: the module's own description at
/// its head, the page's manifest (its summary, and the fallback a web
/// browser is shown), docs/multiplayer and EXEMPEL.md still say five, or
/// three games.
#[test]
fn review_0103_the_page_says_ten_rounds_everywhere() {
    let mut out = Vec::new();
    let head = include_str!("lib.rs");
    let first = head.lines().take(4).collect::<Vec<_>>().join(" ");
    if first.contains("first to five") {
        out.push("lib.rs: first to five");
    }
    let manifest = include_str!("../../../conformance/manifests/arena.json");
    if manifest.contains("till fem rundor") || manifest.contains("vinn fem rundor") {
        out.push("conformance/manifests/arena.json: fem rundor");
    }
    let docs = include_str!("../../../docs/multiplayer/README.md");
    if docs.contains("Först till fem rundor") {
        out.push("docs/multiplayer/README.md: fem rundor");
    }
    let ex = include_str!("../../../docs/EXEMPEL.md");
    let arena = &ex[ex.find("## Arena (`arena`)").unwrap()..];
    // (The first 600 letters, not bytes: a byte may fall inside one,
    // granskning 0107, fynd 4.)
    let head = arena
        .char_indices()
        .nth(600)
        .map_or(arena, |(i, _)| &arena[..i]);
    if head.contains("Tre spel finns") {
        out.push("EXEMPEL.md: Tre spel finns");
    }
    assert!(out.is_empty(), "{out:#?}");
}
