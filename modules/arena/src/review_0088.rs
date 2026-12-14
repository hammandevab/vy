//! Granskning 0088 (PR #43, cyklar): Arena 19's bikes on Staden as the
//! page has them: what it guesses of the room when the player gets on and
//! off, its keys on a bike, and what it draws of a bike and of one who
//! rides it.
//!
//! Written by the reviewer of PR 43, who did not write the code. A test
//! marked `#[ignore = "granskning 0088, fynd N: ..."]` fails on the branch
//! as reviewed and shows finding N of `docs/reviews/0088-cyklar.md`; the
//! others held on it, and hold what the review found to be right.

use crate::client::Client;
use crate::math::{at, mul, shift, turn_y, turn_z, turned, M34};
use crate::props;
use crate::rig::{self, Hold, Stance};
use crate::three::{lin, Air, Eye, Three, View};
use alloc::vec::Vec;
use arena_rules::drops::Drop;
use arena_rules::maps::MAPS;
use arena_rules::weapons::{self, gear};
use arena_rules::{mode, wire, Input, Phase, Setup, State, FREEZE};
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Frame, VyError, Window};

const TAU: f32 = core::f32::consts::TAU;

fn staden() -> u8 {
    MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

/// A room on Staden where the last one standing wins, with the people
/// `names` and no bots; the page is the first one's.
struct Room {
    room: State,
    slot: usize,
    others: Vec<usize>,
    /// The moves the room was asked for, all told.
    moves: usize,
}

impl Room {
    fn new(names: &[&[u8]]) -> Room {
        let mut room = State::new();
        room.open(19);
        let setup = Setup {
            mode: mode::LAST,
            map: staden(),
            bots: 1,
            fill: false,
            takeover: false,
        };
        let slot = room.join_with(names[0], Some(setup)).unwrap();
        let others = names[1..].iter().map(|n| room.join(n).unwrap()).collect();
        Room {
            room,
            slot,
            others,
            moves: 0,
        }
    }

    /// The page asks at `now`, the room (its clock the page's less five
    /// seconds) takes it 20 ms later and answers, and the answer comes
    /// 20 ms after that: the page's clock then.
    fn trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let at = now - 5_000 + 20;
        self.room.advance(at.max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        let mut moves = 0;
        assert!(wire::read_ask(&q[..n], |i| {
            moves += usize::from(matches!(i, Input::Move { .. }));
            room.input(slot, i)
        }));
        self.moves += moves;
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 40;
        assert!(c.answer(&view[..m], now, back));
        back
    }

    /// Trips until the game is on, and the page has its word.
    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = 10_000;
        now = self.trip(c, now);
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.trip(c, now);
        }
        now
    }

    fn bikes(&self) -> Vec<Drop> {
        self.room
            .drops
            .iter()
            .copied()
            .filter(|d| d.lies() && d.weapon == gear::BIKE)
            .collect()
    }

    /// The page's figure stands at `d`, the way it stands, and the page
    /// hears of it.
    fn stand_at(&mut self, c: &mut Client, d: &Drop, now: i64) -> i64 {
        self.room
            .place_on(self.slot, (d.p.0, d.p.1), d.p.2, u16::from(d.mag) << 8);
        self.trip(c, now + 50)
    }
}

/// The page on a bike of paint `paint`, the room having taken its word.
fn on_a_bike(names: &[&[u8]], paint: u8) -> (Room, Client, i64, Drop) {
    let mut r = Room::new(names);
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let d = r.bikes().into_iter().find(|d| d.spare == paint).unwrap();
    now = r.stand_at(&mut c, &d, now);
    assert!(c.pick_up(now));
    now = r.trip(&mut c, now + 50);
    assert!(r.room.fig[r.slot].riding());
    (r, c, now, d)
}

/// Granskning 0088, fynd 1, on the page. At a bike the page puts its
/// player on it at once, in the paint it has for it (`Client::mount`),
/// as the room will. But the page has no paint for any bike (the answer
/// does not carry it: `review_0088_a_lying_bike_s_way_and_paint_go_over_the_wire`
/// in the rules), so it guesses the first, and the bike under the player
/// changes colour when the room's word comes. Nor does it know which way
/// a bike stands: every one is drawn the same way.
#[test]
#[ignore = "granskning 0088, fynd 1: the page has no bike's paint nor way"]
fn review_0088_the_page_gets_on_a_bike_in_the_paint_the_room_gives_it() {
    let mut r = Room::new(&[b"Prov"]);
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    for d in r.bikes() {
        let seen = c.world.drops[..c.world.n_drops]
            .iter()
            .find(|x| x.id == d.id)
            .unwrap();
        assert_eq!(
            (seen.mag, seen.spare),
            (d.mag, d.spare),
            "the page's bike {}",
            d.id
        );
    }
    let d = r.bikes().into_iter().find(|d| d.spare == 3).unwrap();
    now = r.stand_at(&mut c, &d, now);
    assert!(c.pick_up(now));
    let guessed = c.hand;
    r.trip(&mut c, now + 50);
    assert_eq!(r.room.fig[r.slot].hand, weapons::BIKE_HAND + 3);
    assert_eq!(guessed, r.room.fig[r.slot].hand, "the page's guess");
}

/// When the room says no (another got on the bike first), the page that
/// thought its player on it has it on foot again once the room has its
/// word: the knife in hand, no key to get off shown, and its shots are
/// taken again.
#[test]
fn review_0088_the_page_takes_the_room_s_no_to_a_bike() {
    let mut r = Room::new(&[b"Ett", b"Tva"]);
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let d = r.bikes()[1];
    now = r.stand_at(&mut c, &d, now);
    // The other gets on it first, and the page does not know.
    let other = r.others[0];
    r.room.place_on(other, (d.p.0, d.p.1), d.p.2, 0);
    let seq = r.room.fig[other].ack.wrapping_add(1);
    r.room.input(other, Input::Pick { seq, id: d.id });
    assert!(r.room.fig[other].riding());
    assert!(c.pick_up(now));
    assert!(c.riding() && c.just_mounted(now));
    now = r.trip(&mut c, now + 50);
    assert!(!r.room.fig[r.slot].riding());
    assert!(!c.riding(), "the page still rides");
    assert!(!c.just_mounted(now));
    assert_eq!(c.weapon(), weapons::KNIFE);
    // And the trigger is the knife's again.
    let shots = r.room.fig[r.slot].shots;
    now += 1_000;
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    r.trip(&mut c, now + 50);
    assert_eq!(r.room.fig[r.slot].shots, shots.wrapping_add(1));
}

/// On a bike, the keys: one for a weapon the figure has not got sends
/// nothing and it rides on, as in the room; the knife's gets it off, on
/// the page and in the room; the key to drop gets it off too, and the
/// page has in hand what the room gives it. The knife's heavy blow and a
/// reload do nothing.
#[test]
fn review_0088_the_keys_on_a_bike_do_on_the_page_what_they_do_in_the_room() {
    let (mut r, mut c, mut now, _) = on_a_bike(&[b"Prov"], 2);
    c.take(now, 0);
    assert!(c.riding());
    assert!(!c.heavy(now));
    c.reload(now);
    now = r.trip(&mut c, now + 50);
    assert!(c.riding() && r.room.fig[r.slot].riding());
    c.take(now, 2);
    assert!(!c.riding());
    now = r.trip(&mut c, now + 50);
    assert!(!r.room.fig[r.slot].riding());
    assert_eq!((c.hand, r.room.fig[r.slot].hand), (2, 2));
    // On again, with a pistol carried; off by the key to drop.
    let d = *r
        .bikes()
        .iter()
        .find(|x| x.by == r.slot as u8)
        .expect("the bike where it got off");
    {
        let f = &mut r.room.fig[r.slot];
        f.secondary = weapons::PISTOL;
        f.mag[1] = 12;
    }
    now = r.stand_at(&mut c, &d, now);
    assert!(c.pick_up(now));
    now = r.trip(&mut c, now + 50);
    assert!(r.room.fig[r.slot].riding());
    c.get_off(now);
    let guessed = c.hand;
    r.trip(&mut c, now + 50);
    assert!(!r.room.fig[r.slot].riding());
    assert_eq!(guessed, 1);
    assert_eq!(r.room.fig[r.slot].hand, guessed);
}

/// Granskning 0088, fynd 4. Ctrl held on a bike: the room takes no duck
/// from one who rides (`arena_rules::want_of`), so the course it answers
/// with never has the duck the page asked for, and the page, which says
/// a move again when the room has the figure doing something else than
/// its keys ask (`Client::keys`, `unsaid`), says the same move four
/// times a second for as long as Ctrl is held. On foot it says it once.
#[test]
#[ignore = "granskning 0088, fynd 4: Ctrl on a bike sends a move four times a second"]
fn review_0088_ctrl_on_a_bike_is_said_once() {
    let held = |ride: bool| {
        let (mut r, mut c, mut now) = if ride {
            let (r, c, now, _) = on_a_bike(&[b"Prov"], 0);
            (r, c, now)
        } else {
            let mut r = Room::new(&[b"Prov"]);
            let mut c = Client::new();
            let now = r.playing(&mut c);
            (r, c, now)
        };
        r.moves = 0;
        let end = now + 3_000;
        while now < end {
            for _ in 0..3 {
                now += 16;
                // Standing still, Ctrl held.
                c.keys(now, (0, 0), false, true, false);
            }
            now = r.trip(&mut c, now);
        }
        r.moves
    };
    let (on_foot, on_a_bike) = (held(false), held(true));
    std::println!("moves in three seconds of Ctrl: on foot {on_foot}, on a bike {on_a_bike}");
    assert!(
        on_a_bike <= on_foot,
        "on foot {on_foot}, on a bike {on_a_bike}"
    );
}

/// Granskning 0088, fynd 5. What the room lets one who rides take up,
/// its page asks for: the room takes a vest or a grenade from the ground
/// for one on a bike (`State::pick` turns away only weapons), but the
/// page offers nothing to one who rides (`Client::drop_near`, "One who
/// rides takes up nothing (`State::pick`)"). A page of one's own that
/// asks rides on with a vest and grenades the others' pages would not
/// have got them.
#[test]
#[ignore = "granskning 0088, fynd 5: the room gives one who rides gear the page never asks for"]
fn review_0088_what_the_room_gives_one_who_rides_the_page_asks_for() {
    let (mut r, mut c, mut now, _) = on_a_bike(&[b"Prov"], 1);
    let b = r.room.fig[r.slot].body(r.room.t);
    for (k, what) in [gear::VEST_HELMET, gear::NADE].into_iter().enumerate() {
        let free = r.room.drops.iter().position(|d| !d.lies()).unwrap();
        r.room.drops[free] = Drop {
            id: 9_000 + k as u16,
            weapon: what,
            mag: 0,
            spare: 0,
            by: arena_rules::NOBODY,
            t: r.room.t,
            p: (b.p.0, b.p.1, b.z),
        };
    }
    now = r.trip(&mut c, now + 50);
    let offered = c.drop_near(now).is_some();
    let mut probe = r.room.clone();
    for id in [9_000, 9_001] {
        let seq = probe.fig[r.slot].ack.wrapping_add(1);
        probe.input(r.slot, Input::Pick { seq, id });
    }
    let f = probe.fig[r.slot];
    let took = f.helmet || f.nades[0] > 0;
    assert!(f.riding());
    assert_eq!(
        offered, took,
        "the page offers {offered}, the room gives {took}"
    );
}

fn stance(hold: Hold, stride: f32, pitch: f32) -> Stance {
    Stance {
        speed: if hold == Hold::Bike { 8.0 } else { 0.0 },
        heading: 0.0,
        stride,
        low: 0.0,
        air: 0.0,
        rise: 0.0,
        landed: 10_000.0,
        pitch,
        hold,
        fired: 10_000.0,
        hurt: 10_000.0,
        reloading: false,
        out: -1.0,
        t: 0.0,
    }
}

/// How far the middle of a figure's head is from where the rules look
/// for it (`shot::head_of`: a ball of 16 cm, 1.62 m over the feet).
fn head_off(s: &Stance) -> f32 {
    let p = rig::pose(s);
    let head: &M34 = &p.parts[2].1;
    let m = at(head, [0.0, 0.13, 0.0]);
    libm::sqrtf(m[0] * m[0] + (m[1] - 1.62) * (m[1] - 1.62) + m[2] * m[2])
}

/// The head of one who rides, as `rig::ride` places it over its feet, at
/// every turn of the cranks and every aim up or down the room allows: no
/// further from where the rules look for a head than a standing figure's
/// at the same aim, or 12 cm, give or take a centimetre (it leans to the
/// bar, and its head follows the aim less), and within the rules' ball of
/// 16 cm while it looks less than half a radian up or down. (The
/// branch's own test looks at the height only, and at aims of 0.6 at
/// most.)
#[test]
fn review_0088_a_rider_s_head_is_where_a_shot_looks_for_it() {
    let most = f32::from(arena_rules::trig::PITCH_MAX) / 65_536.0 * TAU;
    let mut worst = 0.0f32;
    for j in 0..=40 {
        let pitch = -most + 2.0 * most * j as f32 / 40.0;
        let standing = head_off(&stance(Hold::Long, 0.0, pitch));
        for k in 0..32 {
            let riding = head_off(&stance(Hold::Bike, k as f32 / 32.0 * TAU, pitch));
            assert!(
                riding <= standing.max(0.12) + 0.01,
                "aim {pitch}: riding {riding}, standing {standing}"
            );
            if pitch.abs() <= 0.5 {
                worst = worst.max(riding);
            }
        }
    }
    std::println!("the rider's head, aiming within half a radian: {worst:.3} m off");
    assert!(worst < 0.16, "{worst}");
}

/// The pedals drawn are where the rider's feet are all the way round a
/// turn of the cranks, not only as the cranks are made: the cranks'
/// shape turned as `Three::bike` turns it (about `props::AXLE`, by
/// `rig::crank` of the stride, in `rig::BIKE_FRAME`) has a corner of each
/// pedal within 6 cm of where `rig::pedal` puts the foot on it. (The
/// branch's `a_bike_is_turned_under_its_rider` looks at the cranks as
/// made, turned by nothing.)
#[test]
fn review_0088_the_pedals_go_round_with_the_feet() {
    let b = props::prop_bytes(props::shape::BIKE_CRANKS);
    let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let f = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
    let corners: Vec<[f32; 3]> = (0..n)
        .map(|i| {
            let k = 8 + 36 * i;
            [f(k), f(k + 4), f(k + 8)]
        })
        .collect();
    let a = props::AXLE;
    let mut worst = 0.0f32;
    for k in 0..24 {
        let stride = k as f32 / 24.0 * TAU;
        let turned = rig::crank(stride);
        let m = mul(
            &rig::BIKE_FRAME,
            &mul(
                &shift(a),
                &mul(&turn_z(turned), &shift([-a[0], -a[1], -a[2]])),
            ),
        );
        for side in [-1.0f32, 1.0] {
            let want = rig::pedal(turned, side);
            let near = corners
                .iter()
                .map(|c| {
                    let p = at(&m, *c);
                    let d = [p[0] - want[0], p[1] - want[1], p[2] - want[2]];
                    libm::sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
                })
                .fold(f32::MAX, f32::min);
            worst = worst.max(near);
            assert!(
                near < 0.06,
                "stride {stride}, side {side}: the pedal is {near} m off"
            );
        }
    }
    std::println!("the pedals drawn: at most {worst:.3} m from the feet");
}

/// A bike on the ground is drawn the way the rules have it stand, once
/// the page knows that way (`Three::draw` turns it by its `mag`, 256 to
/// the turn, as a figure by its yaw): the shapes' length lies along
/// `trig::flat` of it, the way the branch's `staden_s_bikes_stand_free`
/// finds room for it along its street.
#[test]
fn review_0088_a_bike_is_drawn_along_the_way_the_rules_have_it() {
    for mag in (0..=255u8).step_by(8) {
        let yaw = f32::from(mag) / 256.0 * TAU;
        let base = mul(&turn_y(yaw), &rig::BIKE_FRAME);
        let along = turned(&base, [1.0, 0.0, 0.0]);
        let (x, y) = arena_rules::trig::flat(u16::from(mag) << 8);
        let one = arena_rules::trig::ONE as f32;
        // The page's x is the rules' x, its z the rules' y.
        let dot = along[0] * x as f32 / one + along[2] * y as f32 / one;
        assert!(
            dot > 0.999,
            "mag {mag}: drawn along {along:?}, the rules' {:?}",
            (x, y)
        );
        assert!(along[1].abs() < 1e-6);
    }
}

/// The room's answer a conformance case of Arena gives the page
/// (`conformance/cases.toml`, written by `tools/arena_cases.py`).
fn case_answer(name: &str) -> wire::World {
    let cases = include_str!("../../../conformance/cases.toml");
    let at = cases
        .find(&alloc::format!("name = \"{name}\""))
        .expect("the case");
    let sync = "/sync\", hex = \"";
    let from = at + cases[at..].find(sync).unwrap() + sync.len();
    let hex = &cases[from..from + cases[from..].find('"').unwrap()];
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    wire::read_view(&bytes).unwrap()
}

/// Granskning 0088, fynd 7. The case `stadencykel` is said to show the
/// player at a bike on the main street "and the key that takes it"
/// (`tools/arena_cases.py`). The player stands 3.1 m from the nearest
/// bike, and the page shows the key ("E – cykla") only within reach
/// (`Client::bike_near`, `drops::REACH`, 1.2 m): the picture has no key.
#[test]
#[ignore = "granskning 0088, fynd 7: stadencykel shows no key to get on a bike"]
fn review_0088_the_bike_case_stands_the_player_at_a_bike() {
    let w = case_answer("arena-1280x800@1-stadencykel");
    let me = &w.fig[usize::from(w.you)];
    let b = me.course.b;
    let nearest = w.drops[..w.n_drops]
        .iter()
        .filter(|d| d.weapon == gear::BIKE)
        .map(|d| {
            let (dx, dy) = (f64::from(d.p.0 - b.p.0), f64::from(d.p.1 - b.p.1));
            (dx * dx + dy * dy).sqrt() / f64::from(arena_rules::geo::M)
        })
        .fold(f64::MAX, f64::min);
    assert!(
        w.drops[..w.n_drops]
            .iter()
            .any(|d| d.weapon == gear::BIKE && arena_rules::drops::within(b.p, b.z, d)),
        "the nearest bike is {nearest:.1} m off"
    );
}

// ---- the first person, drawn ----

/// The page's scene and nothing else of the page.
struct Scene {
    three: Three,
    c: Client,
    v: View,
}

impl App for Scene {
    fn init(_: Window, _: i32) -> Result<Self, VyError> {
        Err(VyError::Arg)
    }
    fn frame(&mut self, f: &mut Frame, _: i32) -> Result<(), VyError> {
        self.three.draw(f, &self.c, &self.v)
    }
    fn event(&mut self, _: Event<'_>) -> bool {
        false
    }
    fn resize(&mut self, _: Window) {}
}

/// The tints of the meshes a frame draws.
fn tints() -> Vec<[f32; 3]> {
    mock::with(|h| {
        h.frame_ops()
            .iter()
            .filter_map(|o| match o {
                Op::Mesh { args, .. } => {
                    let f = |k: usize| {
                        f32::from_le_bytes([args[k], args[k + 1], args[k + 2], args[k + 3]])
                    };
                    Some([f(52), f(56), f(60)])
                }
                _ => None,
            })
            .collect()
    })
}

/// The paints of the bikes the scene draws for the page `c`, every model
/// of Staden built first; with `hold`, as the page builds them in Sist
/// kvar while each frame draws more than 260 000 triangles
/// (`Three::hold`, `Page::frame`): without what it holds to be dear.
fn bikes_drawn(c: Client, now: i64, hold: bool) -> Vec<u8> {
    let mut three = Three::new();
    three.hold = hold;
    while three.build(usize::from(staden()), false).unwrap() {}
    let v = View {
        eye: Eye {
            at: [0.0, 1.6, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            focal: 400.0 / 0.7536,
            centre: [640.0, 400.0],
        },
        now,
        room: c.room_now(now),
        stride: 0.0,
        air: 0.0,
        raise: 1.0,
        about: Air::default(),
        spare: false,
        scale: 1.0,
        showcase: None,
    };
    let mut s = Scene { three, c, v };
    // Nothing on the ground: only the bike ridden is drawn.
    s.c.world.n_drops = 0;
    mock::with(|h| h.ops.clear());
    mock::run_frame(&mut s, 16).unwrap();
    tints()
        .into_iter()
        .filter_map(|t| (0..6u8).find(|&k| t == lin(props::bike_paint(k))))
        .collect()
}

/// Granskning 0088, fynd 2. The bar and frame of the bike the player
/// rides, in the first person (`Three::ridden`), are painted by the hand
/// the room last said, not the page's: from the moment the player gets
/// on until the room's word comes, the page draws its own bike in the
/// first paint (the room still has the knife in hand), and the bike
/// under the player changes colour a moment after it got on. The page's
/// own hand says the paint (`Client::hand`).
#[test]
#[ignore = "granskning 0088, fynd 2: the first person's bike takes its paint from the room's hand"]
fn review_0088_the_bike_one_rides_is_drawn_in_its_paint_at_once() {
    mock::reset();
    let mut r = Room::new(&[b"Prov"]);
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let d = r.bikes().into_iter().find(|d| d.spare == 3).unwrap();
    now = r.stand_at(&mut c, &d, now);
    assert!(c.pick_up(now));
    // The paint the room will give it (as the page will have it once
    // finding 1 is put right).
    c.hand = weapons::BIKE_HAND + 3;
    assert_eq!(c.me().unwrap().hand, 2, "the room's word has not come");
    let painted = bikes_drawn(c, now, false);
    assert!(!painted.is_empty(), "a bike is drawn");
    assert!(
        painted.iter().all(|&k| k == 3),
        "drawn in the paints {painted:?}, not 3"
    );
}

/// Granskning 0088, fynd 6. In Sist kvar the page builds nothing it holds
/// to be dear in a frame after one that drew more than 260 000 triangles
/// (`Three::hold`), and a bike's six shapes are among what it holds dear
/// (`three::is_bike`). In such a view (the tower over Staden, with
/// others by) the bikes are never built: one who rides sees its hands
/// round grips that are not there, the others ride on nothing, and no
/// bike stands on the ground. Here the page has held back from the start,
/// as it does from the first frame in the tower, and rides a bike the
/// room has given it.
#[test]
#[ignore = "granskning 0088, fynd 6: in a dear view the bikes are never built"]
fn review_0088_a_bike_ridden_is_drawn_in_a_view_that_costs_much() {
    for hold in [false, true] {
        mock::reset();
        let (_, c, now, d) = on_a_bike(&[b"Prov"], 4);
        assert_eq!(c.me().unwrap().hand, weapons::BIKE_HAND + d.spare);
        let painted = bikes_drawn(c, now, hold);
        // Its frame, the part that is painted, in its paint.
        assert_eq!(painted, [4], "held back: {hold}");
    }
}
