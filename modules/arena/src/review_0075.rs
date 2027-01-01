//! Granskning 0075 (PR #27, Arena 14): the list of rooms as the page
//! reads it, the new menu, the hands, the shop's picture, the map in the
//! corner, and napalm.
//!
//! Written by the reviewer of PR 27, who did not write the code. A test
//! that is red on the branch as reviewed is ignored and names its finding
//! in `docs/reviews/0075-arena-14.md`. It is a module of `three` (one
//! line there), so that it reaches how the hands hold (`grips`).

use super::{grips, hold, Grip, SHOWCASE_AT};
use crate::client::Client;
use crate::math::{at, dot, len, mul, shift, sub, turn_x, turn_y, turned, unit, M34, V3};
use crate::menu::{Shown, Tab};
use crate::rig::{self, Hold};
use arena_rules::geo::{M, STAND};
use arena_rules::nade::{self, Cloud, Nade};
use arena_rules::{shot, weapons, wire, Phase, Setup, State, FREEZE, SLOTS};
use vy_sdk::event::{button, key, lock, Modifiers};
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Window};

// ---- the list as the page reads it ----

fn entry(code: &str, players: u8, info: &[u8]) -> Vec<u8> {
    let mut b = vec![code.len() as u8];
    b.extend_from_slice(code.as_bytes());
    b.push(players);
    b.push(info.len() as u8);
    b.extend_from_slice(info);
    b
}

fn list_of(rooms: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![rooms.len() as u8];
    for r in rooms {
        b.extend_from_slice(r);
    }
    b
}

/// A list that reads to its end is read; one cut anywhere, or with a
/// byte more, is let be; and no bytes at all make the page panic. A code
/// that is one of the page's open rooms is that room, and no other is.
#[test]
fn review_0075_a_list_that_does_not_read_to_its_end_is_let_be() {
    let info = [wire::INFO_VERSION, 0, 1, 2, 3, 1, 2, 10, 9, 8];
    let good = list_of(&[
        entry("UT1", 3, &info),
        entry("ZON9", 0, &[]),
        entry("SIST2", 255, &[1, 2]),
        entry("UT0", 1, &info),
        entry("UT10", 1, &info),
        entry("KATT", 10, &info),
    ]);
    let rooms = crate::read_list(&good).expect("read");
    let open: Vec<_> = rooms.iter().map(|r| r.open).collect();
    assert_eq!(
        open,
        [Some((0, 0)), Some((1, 8)), Some((2, 1)), None, None, None]
    );
    assert!(rooms[0].info.is_some() && rooms[1].info.is_none() && rooms[2].info.is_none());
    for cut in 0..good.len() {
        assert!(crate::read_list(&good[..cut]).is_none(), "cut at {cut}");
    }
    let mut more = good.clone();
    more.push(0);
    assert!(crate::read_list(&more).is_none());
    assert_eq!(crate::read_list(&[0]).map(|r| r.len()), Some(0));
    // Anything at all: read or let be, never a panic.
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    for _ in 0..200_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let n = (x % 48) as usize;
        let mut b: Vec<u8> = (0..n)
            .map(|i| (x.rotate_left(i as u32 * 5) & 0xFF) as u8)
            .collect();
        if let Some(first) = b.first_mut() {
            *first %= 4;
        }
        let _ = crate::read_list(&b);
    }
}

// ---- the page at a desk of its own: the client's stand-in and a server ----

const W: f32 = 1280.0;
const H: f32 = 800.0;

/// The page with a server of rooms of the rules by their codes, as the
/// page's own tests have it (`tests::Table`), and a list to answer with
/// instead of the rooms', if one is set.
struct Desk {
    page: crate::Page,
    now: i64,
    rooms: Vec<(String, State, i64, usize)>,
    at: Option<usize>,
    list: Option<Vec<u8>>,
    asked: Vec<String>,
    locked: bool,
    last: Vec<Op>,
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
            now: 1_000,
            rooms: Vec::new(),
            at: None,
            list: None,
            asked: Vec::new(),
            locked: false,
            last: Vec::new(),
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
            self.asked.push(code.clone());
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
            // (What these trials hold to is what every faction has:
            // the weapons and the pistol of before Arena 25.)
            room.without_factions();
            *slot = i;
            self.at = Some(k);
            let mut answer = vec![0x11u8; 16];
            answer.push(i as u8);
            answer.push(code.len() as u8);
            answer.extend_from_slice(code.as_bytes());
            (200, answer)
        } else if url.ends_with("/list") {
            (200, self.list.clone().unwrap_or_else(|| vec![0]))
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
        self.last = mock::with(|h| {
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

    fn click(&mut self, x: f32, y: f32) {
        let modifiers = Modifiers::default();
        let b = button::PRIMARY;
        self.page.event(Event::PointerDown {
            x,
            y,
            button: b,
            modifiers,
        });
        self.page.event(Event::PointerUp {
            x,
            y,
            button: b,
            modifiers,
        });
        self.serve();
    }

    fn click_in(&mut self, r: vy_sdk::Rect) {
        self.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
    }

    /// Escape as the client hands it out: the client's while the mouse
    /// is locked (SPEC-E.2.4), else the page's key.
    fn escape(&mut self) {
        if self.locked {
            self.locked = false;
            self.page.event(Event::PointerLock {
                locked: false,
                why: lock::BY_USER,
            });
            self.serve();
        } else {
            self.key(key::ESCAPE);
        }
    }

    fn joins(&self) -> usize {
        self.asked.len()
    }

    /// From the start menu into an open room and its round, the mouse
    /// locked and the room's map built.
    fn enter_a_room(&mut self) {
        self.frames(70);
        self.key(key::ENTER);
        self.frames(8);
        assert!(self.page.client.live, "in a room");
        self.click(self.page.window.width / 2.0, self.page.window.height / 2.0);
        assert!(self.locked);
        for _ in 0..600 {
            if self
                .page
                .three
                .ready(usize::from(self.page.client.world.map))
            {
                break;
            }
            self.frame();
        }
        assert!(self
            .page
            .three
            .ready(usize::from(self.page.client.world.map)));
    }
}

// ---- the menu ----

/// A full room in the list is shown, and neither "Gå med" nor a second
/// click on it asks to come in, whether it is an open room or one of
/// someone's own; a room with a place is gone into.
#[test]
fn review_0075_a_full_room_in_the_list_is_not_gone_into() {
    let mut d = Desk::new(W, H);
    let info = [wire::INFO_VERSION, 0, 0, 2, 3, 1, 2, 10, 0, 8];
    let full = arena_rules::SLOTS as u8;
    d.list = Some(list_of(&[
        entry("UT1", full, &info),
        entry("KATT", full, &info),
        entry("HUND", 2, &info),
    ]));
    d.frames(70);
    assert_eq!(d.page.menu.rooms.len(), 3);
    let p = d.page.menu.places(W, H, Shown::Start);
    // The fullest first: KATT and UT1 (full), then HUND.
    for k in 0..2 {
        let row = d.page.menu.room_row(&p, k);
        d.click_in(row);
        d.click_in(row);
        d.click_in(p.join);
        d.frames(3);
        assert_eq!(d.joins(), 0, "row {k}: {:?}", d.asked);
        assert_eq!(d.page.menu_shown(), Some(Shown::Start));
    }
    let row = d.page.menu.room_row(&p, 2);
    d.click_in(row);
    d.click_in(p.join);
    d.frames(3);
    assert_eq!(d.asked, ["HUND"]);
}

/// Escape on every tab of both menus: in the start menu it never leaves
/// the menu and from the keys it goes back to playing; a key waited for
/// is let be; in the pause menu it goes back into the game from every
/// tab, the mouse asked for again, and the next pause opens on the room.
#[test]
fn review_0075_escape_on_every_tab_leaves_nobody_stuck() {
    let mut d = Desk::new(W, H);
    d.frames(70);
    for tab in [Tab::Play, Tab::Own, Tab::Settings, Tab::Keys] {
        d.page.menu.tab = tab;
        d.escape();
        d.frames(2);
        assert_eq!(d.page.menu_shown(), Some(Shown::Start), "{tab:?}");
        let after = if tab == Tab::Keys { Tab::Play } else { tab };
        assert_eq!(d.page.menu.tab, after, "{tab:?}");
    }
    d.page.menu.tab = Tab::Keys;
    d.page.menu.wait_for(0, 1);
    d.escape();
    assert!(!d.page.menu.waiting(), "Escape lets the place be");
    assert_eq!(d.page.menu.tab, Tab::Keys, "and only that");
    d.page.menu.tab = Tab::Play;

    d.enter_a_room();
    for tab in [Tab::Own, Tab::Settings, Tab::Keys] {
        d.escape();
        d.frames(2);
        assert!(
            matches!(d.page.menu_shown(), Some(Shown::Pause { .. })),
            "{tab:?}"
        );
        assert_eq!(d.page.menu.tab, Tab::Own, "the pause opens on the room");
        d.page.menu.tab = tab;
        if tab == Tab::Keys {
            d.page.menu.wait_for(0, 1);
            d.escape();
            assert!(!d.page.menu.waiting());
            assert!(matches!(d.page.menu_shown(), Some(Shown::Pause { .. })));
        }
        d.escape();
        d.frames(2);
        assert_eq!(d.page.menu_shown(), None, "{tab:?}: back in the game");
        assert!(d.locked, "{tab:?}: the mouse asked for again");
    }
}

/// On the tab of a room of one's own, with its game, map and bots
/// chosen, Enter (outside the field of the code) makes that room, as the
/// button under it does. It goes into an open room instead, as "Spela
/// nu" does on the first tab.
#[test]
fn review_0075_enter_on_the_tab_of_one_s_own_room_makes_that_room() {
    let mut d = Desk::new(W, H);
    d.frames(70);
    d.page.menu.tab = Tab::Own;
    d.page.menu.set_code("KATT");
    d.key(key::ENTER);
    d.frames(3);
    assert_eq!(d.asked, ["KATT"]);
}

// ---- the hands ----

/// The arm of each hand as `Three::held` lays it at rest (no bob, no
/// kick, the weapon raised): where the forearm ends, where the hand
/// begins, and how far the hand turns from the forearm at the wrist, in
/// degrees.
fn arm_of(wid: u8, k: usize, grip: Grip) -> (f32, f32) {
    let world: M34 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let (right, down, ahead) = match hold(wid) {
        Hold::Blade => crate::three::BLADE_AT,
        Hold::Short => (0.14, -0.16, 0.42),
        Hold::Long | Hold::Bike | Hold::Skis => (0.13, -0.16, 0.3),
    };
    let local = mul(
        &shift([right, down, ahead]),
        &mul(&turn_x(0.0), &turn_y(-0.04)),
    );
    let place = mul(&world, &local);
    // A knife's hand closes round its handle in the knife's frame.
    let place = if hold(wid) == Hold::Blade {
        mul(&place, &crate::three::blade_in_hand())
    } else {
        place
    };
    let side = if k == 0 { -1.0 } else { 1.0 };
    let shoulder: V3 = if k == 0 {
        [-0.1, -0.3, 0.02]
    } else {
        [0.22, -0.3, -0.06]
    };
    let pole = [side * 0.8, -1.0, -0.2];
    let (wrist, how) = grip;
    let wrist = at(&place, wrist);
    let (_, fore) = rig::arm(shoulder, wrist, pole, [0.0, 0.0, 1.0]);
    let end = at(&fore, [0.0, -rig::FORE, 0.0]);
    let along = turned(&fore, [0.0, -1.0, 0.0]);
    let bend = match how {
        Some((to_knuckles, _)) => {
            let d = unit(turned(&place, to_knuckles), [0.0, -1.0, 0.0]);
            libm::acosf(dot(unit(along, along), d).clamp(-1.0, 1.0)).to_degrees()
        }
        None => 0.0,
    };
    (len(sub(end, wrist)), bend)
}

/// Each gun's hands are on their arms: the forearm reaches to within
/// 15 mm of the wrist where the hand begins, which the glove's cuff
/// (12 mm back from the wrist, over the sleeve's tapered end) covers; in
/// the pictures no seam is seen. How far the hand turns from the forearm
/// is printed for the review: the trigger hand of a long gun turns 80 to
/// 100 degrees, which the receiver hides at rest.
#[test]
fn review_0075_the_hands_are_on_their_arms() {
    let mut worst: Vec<String> = Vec::new();
    for wid in 0..weapons::WEAPONS.len() as u8 {
        for (k, g) in grips(wid, 0).into_iter().enumerate() {
            let Some(g) = g else { continue };
            let (gap, bend) = arm_of(wid, k, g);
            std::println!(
                "{:<14} {}: gap {:5.1} mm, bend {:5.1} deg",
                weapons::get(wid).name,
                if k == 0 { "other  " } else { "trigger" },
                gap * 1000.0,
                bend
            );
            if gap > 0.015 {
                worst.push(format!("{wid}/{k}: {gap:.3} m, {bend:.0} deg"));
            }
        }
    }
    assert!(worst.is_empty(), "{worst:?}");
}

// ---- the shop's picture ----

/// How much the scene's fog takes of what is `d` metres along the look.
fn fog_at(scene: &[f32; 43], d: f32) -> f32 {
    let (start, full, most) = (scene[32], scene[33], scene[34]);
    ((d - start) / (full - start).max(1e-6)).clamp(0.0, 1.0) * most
}

fn scene_of(ops: &[Op]) -> [f32; 43] {
    ops.iter()
        .find_map(|o| match o {
            Op::Scene(s) => Some(*s),
            _ => None,
        })
        .expect("a scene")
}

/// The shop open with the pointer over each weapon, in windows from large
/// to small: where the page shows the weapon's model, its place is large
/// enough for the margins it fits the model in (44 by 24), so that the
/// model is never turned inside out by a scale below zero.
#[test]
fn review_0075_the_shop_s_picture_has_room_in_every_window() {
    for (w, h) in [
        (1280.0, 800.0),
        (800.0, 600.0),
        (640.0, 480.0),
        (400.0, 600.0),
    ] {
        let mut d = Desk::new(w, h);
        d.enter_a_room();
        d.page.open_shop(true);
        let mut shown = 0;
        for (g, (_, wares)) in crate::shop::GROUPS.iter().enumerate() {
            for k in 0..wares.len() {
                let r = d.page.shop_row(g, k);
                d.page.cursor = (r.x + r.w / 2.0, r.y + r.h / 2.0);
                if let Some(s) = d.page.showcase() {
                    shown += 1;
                    assert!(
                        s.r.w > 44.0 && s.r.h > 24.0,
                        "{w}x{h}: {:?} for {g}/{k}",
                        s.r
                    );
                }
            }
        }
        std::println!("{w}x{h}: the model shown for {shown} wares");
    }
}

/// Blinded, the scene's fog is full from a hand's width on, and the
/// shop's picture, a tenth of a metre from the eye, is drawn in it: the
/// hole in the panel shows the white of the fog and no weapon, where the
/// flat picture was drawn before. The picture is part of the shop, and
/// is seen as the rest of the shop is.
#[test]
fn review_0075_the_shop_s_picture_is_seen_when_blinded() {
    let mut d = Desk::new(W, H);
    d.enter_a_room();
    let slot = d.rooms[d.at.unwrap()].3;
    {
        let room = &mut d.rooms[d.at.unwrap()].1;
        let t = room.t;
        room.fig[slot].blind_t = t;
        room.fig[slot].blind = t + 20_000;
    }
    d.frames(10);
    assert!(d.page.client.blinded(d.page.client.room_now(d.now)) > 0.99);
    d.page.open_shop(true);
    let r = d.page.shop_row(2, 2);
    d.page.cursor = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    d.frame();
    // Rättat så: i dimma ritas bilden platt, som innan banan är byggd
    // (byggagenten); visas modellen ska den synas.
    match d.page.showing {
        Some(_) => {
            let fog = fog_at(&scene_of(&d.last), SHOWCASE_AT);
            assert!(fog < 0.5, "the picture is {:.0} % fog", fog * 100.0);
        }
        None => {
            let paths = d
                .last
                .iter()
                .filter(|o| matches!(o, Op::Path { .. }))
                .count();
            let pieces = crate::arms::weapon(arena_rules::weapons::AUTO_RIFLE).len();
            assert!(
                paths >= 2 * pieces,
                "the picture is drawn flat: {paths} paths"
            );
        }
    }
}

// ---- the map in the corner ----

/// A room with the page's player in it, and the way to it and back (as
/// `tests14` has it).
struct Net {
    room: State,
    slot: usize,
}

impl Net {
    const SKEW: i64 = 5_000;
    const DELAY: i64 = 30;

    fn new(seed: u64) -> Net {
        let mut room = State::new();
        room.open(seed);
        let slot = room.join(b"Prov").unwrap();
        Net { room, slot }
    }

    fn round_trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let at = now - Self::SKEW + Self::DELAY;
        self.room.advance(at.max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 2 * Self::DELAY;
        assert!(c.answer(&view[..m], now, back));
        back
    }
}

/// Two places on map `k`, 12 m apart along x on open floor, with nothing
/// between at the height of the eye.
fn in_sight(k: u8) -> ((i32, i32), (i32, i32)) {
    let map = arena_rules::maps::get(k);
    let g = map.ground();
    let open = |q: (i32, i32)| g.stand(q, 0).z == 0 && g.fits(q, 0, STAND);
    let span = 12 * M;
    for x in (-map.hx + 2 * M..map.hx - span - 2 * M).step_by(M as usize) {
        for y in (-map.hy + 2 * M..map.hy - 2 * M).step_by(M as usize) {
            let (a, b) = ((x, y), (x + span, y));
            if open(a)
                && open(b)
                && shot::clear(
                    &g,
                    shot::eye_of(&g.stand(a, 0)),
                    shot::chest_of(&g.stand(b, 0)),
                )
            {
                return (a, b);
            }
        }
    }
    panic!("no two places in sight");
}

/// One of the other team in front of the player, with a cloud of smoke
/// between them, is not seen by the team and is not put on the map; with
/// no smoke he is (the builder's own test).
#[test]
fn review_0075_the_map_does_not_show_one_hidden_by_smoke() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = net.round_trip(&mut c, 10_000);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    let (eye, there) = in_sight(c.world.map);
    let me = net.slot;
    let mine = net.room.fig[me].team;
    let other = (0..SLOTS)
        .find(|&j| net.room.fig[j].present && net.room.fig[j].team != mine)
        .expect("one of the other team");
    for j in 0..SLOTS {
        if j != me {
            net.room.fig[j].mind.think_at = i64::MAX;
            net.room.fig[j].trigger = false;
        }
    }
    // Everyone else of the team well behind, facing away.
    let mut k = 0i32;
    for j in 0..SLOTS {
        if j != me && j != other && net.room.fig[j].present {
            let at = (eye.0 - 4 * M - (k % 3) * M, eye.1 + (k / 3) * M);
            net.room.place(j, at, 49_152);
            k += 1;
        }
    }
    // A cloud halfway, at the height of the eye: the rules say it hides
    // the one beyond.
    let t = net.room.t;
    net.room.clouds[0] = Cloud {
        p: ((eye.0 + there.0) / 2, eye.1, 16 * M / 10),
        t0: t - 2_000,
        until: t + 20_000,
        ..Cloud::NONE
    };
    net.room.place(me, eye, 16_384);
    net.room.place(other, there, 49_152);
    let (a, b) = (
        shot::eye_of(&net.room.fig[me].body(t)),
        shot::chest_of(&net.room.fig[other].body(t)),
    );
    assert!(net.room.smoked(a, b), "the rules: hidden by the smoke");
    c.turn(16_384.0 - c.yaw, 0.0);
    for _ in 0..8 {
        now += 50;
        now = net.round_trip(&mut c, now);
        c.spot(now, c.room_now(now));
    }
    assert!(!c.seen(other, now), "seen through the smoke");
}

// ---- napalm ----

/// Two places on map `k` on open floor 2 m apart along x or y, with a
/// wall between them from the floor up past the chest.
fn walled(k: u8) -> Option<((i32, i32), (i32, i32))> {
    let map = arena_rules::maps::get(k);
    let g = map.ground();
    let open = |q: (i32, i32)| g.stand(q, 0).z == 0 && g.fits(q, 0, STAND);
    for x in (-map.hx + 3 * M..map.hx - 3 * M).step_by((M / 2) as usize) {
        for y in (-map.hy + 3 * M..map.hy - 3 * M).step_by((M / 2) as usize) {
            for (dx, dy) in [(2 * M, 0), (0, 2 * M)] {
                let (a, b) = ((x, y), (x + dx, y + dy));
                if !(open(a) && open(b)) {
                    continue;
                }
                let low = |q: (i32, i32), z: i32| (i64::from(q.0), i64::from(q.1), i64::from(z));
                let blocked = [M / 4, M / 2, M, 3 * M / 2]
                    .iter()
                    .all(|&z| !shot::clear(&g, low(a, z), low(b, z)));
                if blocked {
                    return Some((a, b));
                }
            }
        }
    }
    None
}

/// Napalm against one side of a wall burns nobody on its other side: its
/// burst does not go through the wall (`flares` asks `shot::clear`), and
/// nor should its fire, which the page draws there too.
#[test]
fn review_0075_napalm_does_not_burn_through_a_wall() {
    use arena_rules::{maps, mode};
    let mut burnt = Vec::new();
    let mut tried = 0;
    for k in 0..maps::MAPS.len() as u8 {
        let Some((a, b)) = walled(k) else { continue };
        let Some(game) = [mode::OUT, mode::ZONES, mode::LAST]
            .into_iter()
            .find(|&g| maps::for_game(g).any(|m| m == k))
        else {
            continue;
        };
        let mut s = State::new();
        s.open(8);
        let setup = Setup {
            mode: game,
            map: k,
            fill: false,
            ..Setup::DEFAULT
        };
        let Some(me) = s.join_with(b"Ett", Some(setup)) else {
            continue;
        };
        let Some(them) = s.join(b"Tva") else { continue };
        s.advance(FREEZE + 500);
        if s.map != k || s.phase != Phase::Play {
            continue;
        }
        tried += 1;
        s.place(them, b, 0);
        let hp = s.fig[them].hp;
        s.nades[0] = Nade {
            kind: nade::FIRE,
            by: me as u8,
            team: s.fig[me].team,
            id: 1,
            p: (a.0, a.1, nade::R),
            v: (0, 0, 0),
            step_at: i64::MAX,
            fuse: s.t + 1,
        };
        s.advance(s.t + 1 + 8 * nade::FIRE_BEAT);
        if s.fig[them].hp < hp {
            burnt.push(format!(
                "map {k}: fire at {a:?}, figure at {b:?} behind a wall: {} hp",
                hp - s.fig[them].hp
            ));
        }
    }
    assert!(tried > 0);
    assert!(burnt.is_empty(), "of {tried} maps: {burnt:#?}");
}

/// The fullest answer there can be with every fire burning as well: ten
/// players with the longest names, every grenade in the air, every cloud,
/// every fire, 64 weapons on the ground, the most happenings. It still
/// has room and reads back.
#[test]
fn review_0075_the_fullest_view_with_every_fire_has_room() {
    use arena_rules::{drops, hap, mode, HAPS, NAME};
    let mut s = State::new();
    s.open(9);
    let setup = Setup {
        mode: mode::ZONES,
        ..Setup::DEFAULT
    };
    let name = "ÅÄÖåäö".as_bytes();
    assert_eq!(name.len(), NAME);
    let mut me = 0;
    for _ in 0..SLOTS {
        if let Some(i) = s.join_with(name, Some(setup)) {
            me = i;
        }
    }
    s.advance(FREEZE + 3_000);
    for k in 0..HAPS as u8 {
        let at = s.hap_seq as usize % HAPS;
        s.haps[at] = arena_rules::Hap {
            t: s.t,
            kind: hap::HIT,
            a: k,
            b: 1,
            c: 2,
            at: (3, 4, 5),
        };
        s.hap_seq = s.hap_seq.wrapping_add(1);
    }
    for f in s.fig.iter_mut() {
        f.nade_match = u16::MAX;
        f.blade = 3;
        let at = usize::from(f.hist_at);
        for k in 0..arena_rules::BLOCKS {
            f.hist[at]
                .blocks
                .push(arena_rules::geo::Solid::EMPTY, k as u8);
        }
    }
    for (k, n) in s.nades.iter_mut().enumerate() {
        *n = Nade {
            kind: nade::FIRE,
            id: k as u16,
            fuse: i64::MAX - 1,
            ..Nade::NONE
        };
    }
    let t = s.t;
    for c in s.clouds.iter_mut() {
        c.until = t + 1;
    }
    for f in s.fires.iter_mut() {
        *f = nade::Fire {
            p: (i32::MIN, i32::MAX, -1),
            t0: t,
            until: t + 1,
            by: 9,
            team: 1,
        };
    }
    for k in 0..drops::DROPS {
        s.drops[k] = drops::Drop {
            id: 60_000 + k as u16,
            weapon: weapons::LMG,
            mag: 100,
            spare: 200,
            by: k as u8,
            t,
            p: (i32::MIN, i32::MAX, -1),
        };
    }
    let mut buf = [0u8; wire::MAX_VIEW];
    let full = wire::write_view(&s, me as u8, &mut buf);
    std::println!("the fullest answer: {full} of {} bytes", wire::MAX_VIEW);
    assert!(full > 0 && full < wire::MAX_VIEW - 300, "{full}");
    let w = wire::read_view(&buf[..full]).expect("reads back");
    assert_eq!(w.fires.iter().filter(|f| f.until > 0).count(), nade::FIRES);
}
