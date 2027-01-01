//! Granskning 0089 (PR #44, knivar): Arena 19's knives that stay in the
//! hand when they are looked over, and the knife heard on what it meets.
//!
//! Written by the reviewer of PR 44, who did not write the code. A test
//! marked `#[ignore = "granskning 0089, fynd N: ..."]` fails on the branch
//! as reviewed and shows finding N of `docs/reviews/0089-knivar.md`; the
//! others held on it, and hold what the review found to be right.

use crate::client::{Client, INSPECT_CHAIN, INSPECT_MS};
use crate::math::{at, cross, dot, len, sub, turned, unit, M34, V3};
use crate::sound::{cue, ground, Bank, Ear};
use crate::three::{image, trick, Air, Eye, Three, Trick, View};
use alloc::vec::Vec;
use arena_rules::geo::{Struck, M, STAND};
use arena_rules::maps::{look, MAPS};
use arena_rules::weapons::{self, blade};
use arena_rules::{hap, mode, nade, shot, trig, wire, Hap, Input, Phase, Setup, State, FREEZE};
use arena_rules::{HAPS, NOBODY};
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Frame, VyError, Window};

// ---- a room and a page ----

/// The game a map is played in.
fn game_of(map: u8) -> u8 {
    let m = &MAPS[usize::from(map)];
    [mode::OUT, mode::ZONES, mode::LAST, mode::FLAG, mode::RACE]
        .into_iter()
        .find(|&g| m.plays(g))
        .unwrap()
}

fn map_named(name: &str) -> u8 {
    MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

/// A room on `map` with two people and no bots; the page is the first
/// one's.
struct Room {
    room: State,
    slot: usize,
    other: usize,
    other_seq: u16,
}

impl Room {
    fn new(map: u8) -> Room {
        let mut room = State::new();
        room.open(89);
        let setup = Setup {
            mode: game_of(map),
            map,
            bots: 1,
            fill: false,
            takeover: false,
        };
        let slot = room.join_with(b"Prov", Some(setup)).unwrap();
        let other = room.join(b"Annan").unwrap();
        Room {
            room,
            slot,
            other,
            other_seq: 0,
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
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 40;
        assert!(c.answer(&view[..m], now, back));
        back
    }

    /// Trips until the game is on, and the page has its word; the knife
    /// in the page's hand.
    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = 10_000;
        now = self.trip(c, now);
        let mut n = 0;
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.trip(c, now);
            n += 1;
            assert!(n < 2_000, "the game does not begin");
        }
        c.take(now, 2);
        now = self.trip(c, now + 50);
        now = self.trip(c, now + 400);
        assert_eq!(c.weapon(), weapons::KNIFE);
        now
    }

    /// The other one swings its knife (`force` for the heavy blow) where
    /// it faces, at the room's moment.
    fn other_swings(&mut self, yaw: u16, pitch: i16, force: u8) {
        self.other_seq = self.other_seq.wrapping_add(1);
        let t = self.room.t;
        let other = self.other;
        self.room.input(
            other,
            Input::Shot {
                seq: self.other_seq,
                t,
                yaw,
                pitch,
                force,
            },
        );
    }
}

/// What the page has to hear, each sound with the page's moment it came
/// at.
type Heard = Vec<(i64, usize, Option<[f32; 3]>, f32)>;

/// Frames of 16 ms from `now` for `ms`, with a trip to the room every
/// 48 ms: what the page is to hear in them.
fn listen(r: &mut Room, c: &mut Client, mut now: i64, ms: i64) -> (i64, Heard) {
    let mut heard = Vec::new();
    let end = now + ms;
    let mut trip = now;
    while now < end {
        now += 16;
        if now >= trip {
            let back = r.trip(c, now);
            heard.extend(c.cues.drain(..).map(|q| (back, q.kind, q.at, q.gain)));
            trip = now + 48;
        }
        c.place(now, 16.0);
        heard.extend(c.cues.drain(..).map(|q| (now, q.kind, q.at, q.gain)));
    }
    (now, heard)
}

/// The page's player at `p` (the room's units) facing `yaw`, looking
/// `pitch` (65 536ths of a turn), as the room and the page have it.
fn stand(
    r: &mut Room,
    c: &mut Client,
    now: i64,
    p: (i32, i32),
    z: i32,
    yaw: u16,
    pitch: f64,
) -> i64 {
    r.room.place_on(r.slot, p, z, yaw);
    let now = r.trip(c, now + 50);
    let now = r.trip(c, now + 50);
    c.yaw = f64::from(yaw);
    c.pitch = pitch;
    // (A frame first, as the page has drawn one before any swing.)
    c.place(now, 16.0);
    c.cues.clear();
    now
}

/// A slash (or with `heavy` the heavy blow) by the page at `now`: the
/// sounds of it, the moment it began, and the moment after.
fn swing(r: &mut Room, c: &mut Client, now: i64, heavy: bool) -> (i64, Heard) {
    c.cues.clear();
    let struck = if heavy {
        c.heavy(now)
    } else {
        c.trigger(true);
        let f = c.fire(now);
        c.trigger(false);
        f
    };
    assert!(struck, "the page swings");
    let mut heard: Heard = c
        .cues
        .drain(..)
        .map(|q| (now, q.kind, q.at, q.gain))
        .collect();
    let (after, more) = listen(r, c, now, 600);
    heard.extend(more);
    (after, heard)
}

/// The knife's own sounds among `heard`: the swish, the blade on each
/// stuff, on a body, and a shot's impact.
fn knife_sounds(heard: &Heard) -> Vec<usize> {
    heard
        .iter()
        .map(|h| h.1)
        .filter(|&k| {
            k == cue::SHOT + usize::from(weapons::KNIFE)
                || (cue::BLADE..=cue::FLESH).contains(&k)
                || (cue::IMPACT..cue::JUMP).contains(&k)
        })
        .collect()
}

/// What a solid of `l` is to the ear, as the brief has it: stone,
/// concrete, brick and plaster are hard; boards and crates wood; the
/// containers and sheet metal metal; branches and hay grass.
fn stuff_of(l: u8) -> usize {
    match l {
        look::CRATE | look::WOOD | look::FLOOR => ground::WOOD,
        look::CONTAINER_BLUE | look::CONTAINER_RED | look::CONTAINER_GREEN | look::METAL => {
            ground::METAL
        }
        // (And the jungle's thick and water, Arena 29.)
        look::LEAVES | look::HAY | look::JUNGLE | look::WATER => ground::GRASS,
        // (The mountain's snow crunches as sand, its cable car is metal,
        // Arena 30.)
        look::SNOW => ground::SAND,
        look::CABLE | look::GONDOLA => ground::METAL,
        _ => ground::HARD,
    }
}

/// The floor of a map of `theme` to the ear: the harbour, the quarter,
/// the yard, the store and the canal of asphalt and stone; the ruin and
/// the fort of sand; the village and the works of grass.
fn floor_of(theme: u8) -> usize {
    match theme {
        // (And the mountain's snow, Arena 30.)
        2 | 5 | 10 => ground::SAND,
        // (And the jungle's floor, Arena 29, and the archipelago's sea,
        // Arena 31.)
        6 | 7 | 9 | 11 => ground::GRASS,
        _ => ground::HARD,
    }
}

// ---- the knife in the hand, drawn ----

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

/// A mesh the frame drew: its matrix, image, gloss and whether it casts.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    m: M34,
    image: i32,
    gloss: f32,
    casts: bool,
}

fn meshes() -> Vec<Drawn> {
    mock::with(|h| {
        h.frame_ops()
            .iter()
            .filter_map(|o| match o {
                Op::Mesh { args, .. } => {
                    let f = |k: usize| {
                        f32::from_le_bytes([args[k], args[k + 1], args[k + 2], args[k + 3]])
                    };
                    let i = |k: usize| {
                        i32::from_le_bytes([args[k], args[k + 1], args[k + 2], args[k + 3]])
                    };
                    let mut m = [0.0; 12];
                    for (k, v) in m.iter_mut().enumerate() {
                        *v = f(4 * k);
                    }
                    Some(Drawn {
                        m,
                        image: i(48),
                        gloss: f(64),
                        casts: i(68) & 2 != 0,
                    })
                }
                _ => None,
            })
            .collect()
    })
}

/// The player's right arm and the knife in its hand as the frame drew
/// them (`Three::held`): the forearm, the hand, and the knife (for the
/// butterfly knife its handles). They are the meshes that cast no shadow:
/// a sleeve, a sleeve, a bare hand, and metal.
fn arm_and_knife(all: &[Drawn]) -> Option<(M34, M34, M34)> {
    let cloth = i32::from(image::CLOTH);
    let metal = i32::from(image::METAL);
    let is = |d: &Drawn, img: i32, gloss: f32| {
        d.image == img && (d.gloss - gloss).abs() < 1e-6 && !d.casts
    };
    let found: Vec<(M34, M34, M34)> = all
        .windows(4)
        .filter(|w| {
            is(&w[0], cloth, 0.06)
                && is(&w[1], cloth, 0.06)
                && is(&w[2], 0, 0.06)
                && is(&w[3], metal, 0.55)
        })
        .map(|w| (w[1].m, w[2].m, w[3].m))
        .collect();
    assert!(found.len() <= 1, "one right arm: {}", found.len());
    found.first().copied()
}

/// `p` (in the world) in the frame of `m`, which turns without sizing.
fn into(m: &M34, p: V3) -> V3 {
    let d = [p[0] - m[3], p[1] - m[7], p[2] - m[11]];
    [
        m[0] * d[0] + m[4] * d[1] + m[8] * d[2],
        m[1] * d[0] + m[5] * d[1] + m[9] * d[2],
        m[2] * d[0] + m[6] * d[1] + m[10] * d[2],
    ]
}

/// A direction in the world, in the frame of `m`.
fn dir_into(m: &M34, d: V3) -> V3 {
    [
        m[0] * d[0] + m[4] * d[1] + m[8] * d[2],
        m[1] * d[0] + m[5] * d[1] + m[9] * d[2],
        m[2] * d[0] + m[6] * d[1] + m[10] * d[2],
    ]
}

/// The distance from `p` to the segment from `a` to `b`.
fn off_segment(p: V3, a: V3, b: V3) -> f32 {
    let ab = sub(b, a);
    let k = (dot(sub(p, a), ab) / dot(ab, ab)).clamp(0.0, 1.0);
    len(sub(
        p,
        [a[0] + ab[0] * k, a[1] + ab[1] * k, a[2] + ab[2] * k],
    ))
}

/// What a frame of the arm tells: the gap between the forearm's end and
/// the wrist, how far the hand bends from the forearm and how far it is
/// turned about it (degrees, against the forearm's frame).
fn arm_of(fore: &M34, hand: &M34) -> (f32, f32, f32) {
    let wrist = [hand[3], hand[7], hand[11]];
    let end = at(fore, [0.0, -crate::rig::FORE, 0.0]);
    let along = unit(turned(fore, [0.0, -1.0, 0.0]), [0.0, -1.0, 0.0]);
    let down = unit(turned(hand, [0.0, -1.0, 0.0]), [0.0, -1.0, 0.0]);
    let bend = libm::acosf(dot(along, down).clamp(-1.0, 1.0)).to_degrees();
    // The palm's way and the forearm's front, square to the forearm.
    let flat = |v: V3| {
        unit(
            sub(
                v,
                [
                    along[0] * dot(v, along),
                    along[1] * dot(v, along),
                    along[2] * dot(v, along),
                ],
            ),
            [0.0, 0.0, 1.0],
        )
    };
    let palm = flat(unit(turned(hand, [0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]));
    let front = flat(unit(turned(fore, [0.0, 0.0, 1.0]), [0.0, 0.0, 1.0]));
    let twist = libm::atan2f(dot(cross(front, palm), along), dot(front, palm)).to_degrees();
    (len(sub(end, wrist)), bend, twist)
}

fn view(now: i64, room: i64) -> View {
    View {
        eye: Eye {
            at: [0.0, 1.6, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            focal: 400.0 / 0.7536,
            centre: [640.0, 400.0],
        },
        now,
        room,
        stride: 0.0,
        air: 0.0,
        raise: 1.0,
        about: Air::default(),
        spare: false,
        scale: 1.0,
        showcase: None,
    }
}

/// What the knife's frames showed, by trick: the most the fist's hole
/// was off the knife's handle (mm), the most the handle ran off the line
/// through the fist, the most gap at the wrist (mm), the most bend, and
/// the least and most turn of the hand about the forearm.
#[derive(Clone, Copy, Debug)]
struct Seen {
    off: f32,
    askew: f32,
    gap: f32,
    bend: f32,
    turn: (f32, f32),
    frames: u32,
}

/// The owner (14 December): the knives cannot fly out of the hand when
/// they are looked over. Every trick of every one of the eight knives,
/// fresh and following another (`chained`), every 52 ms, drawn by the
/// page's own `Three::held`: the knife that is drawn lies with its handle
/// in the fist that is drawn. The hole of the fist (`models::FIST`) is on
/// the handle's middle and the handle runs through it as a grip runs
/// across a palm, for `Show`, the new `Roll` and `Flick`; for the curved
/// knife's ring the ring is in the fist while it spins and the fist is on
/// the handle or the ring before and after; for the butterfly knife the
/// fist is on the line of its handles, at most 61 mm from their middle.
/// The arm holds too: the forearm reaches the wrist (granskning 0075),
/// and in `Roll` and `Flick` the wrist bends no more than granskning 0079
/// let `Show` bend it (104 degrees).
#[test]
fn review_0089_the_knife_is_drawn_in_the_fist_through_every_trick() {
    mock::reset();
    crate::skar_tests::hand_over();
    let map = map_named("Kanalen");
    let mut r = Room::new(map);
    let mut c = Client::new();
    let now = r.playing(&mut c);
    let mut three = Three::new();
    while three.build(usize::from(map), false).unwrap() {}
    c.world.n_drops = 0;
    let you = usize::from(c.you);
    let hole = [0.0, crate::models::FIST.0, crate::models::FIST.1];
    let thumbward = [-1.0, -crate::models::GRIP_SLANT, 0.0];
    let mut s = Scene {
        three,
        c,
        v: view(now, 0),
    };
    let frame = |s: &mut Scene, at: i64| -> (M34, M34, M34) {
        s.v = view(at, s.c.room_now(at));
        mock::with(|h| h.ops.clear());
        mock::run_frame(s, 16).unwrap();
        arm_and_knife(&meshes()).expect("the arm and the knife are drawn")
    };
    // At rest: how the hand is turned about the forearm before any look.
    let (fore, hand, _) = frame(&mut s, now);
    let rest = arm_of(&fore, &hand);
    let mut seen: Vec<(Trick, Seen)> = Vec::new();
    let chain = (INSPECT_CHAIN * INSPECT_MS as f32) as i64;
    let mut t0 = now + 1_000;
    for make in 0..blade::KINDS as u8 {
        s.c.world.fig[you].blade = make;
        for k in 0..3u8 {
            for chained in [false, true] {
                s.c.inspect_at = None;
                s.c.inspect_trick = k.wrapping_sub(1);
                s.c.inspect(t0);
                let from = if chained {
                    s.c.inspect(t0 + 100);
                    t0 + chain
                } else {
                    t0
                };
                let mut at_ms = from;
                while at_ms < from + INSPECT_MS {
                    let (kk, t, is_chained) = s.c.inspect_state(at_ms).expect("looking it over");
                    assert_eq!(is_chained, chained);
                    let tr = trick(weapons::KNIFE, make, kk);
                    let (fore, hand, knife) = frame(&mut s, at_ms);
                    // The fist's hole and the line through it, in the
                    // knife's frame.
                    let fist = into(&knife, at(&hand, hole));
                    let line = unit(
                        dir_into(
                            &knife,
                            sub(
                                at(
                                    &hand,
                                    [
                                        hole[0] + thumbward[0] * 0.05,
                                        hole[1] + thumbward[1] * 0.05,
                                        hole[2],
                                    ],
                                ),
                                at(&hand, hole),
                            ),
                        ),
                        [0.0; 3],
                    );
                    let handle = if make == 3 {
                        let a = crate::arms::CURVED_HANDLE;
                        [0.0, libm::sinf(a), libm::cosf(a)]
                    } else {
                        [0.0, 0.0, 1.0]
                    };
                    let (off, askew) = match tr {
                        Trick::Ring(_) if (0.15..=0.79).contains(&t) => {
                            // The ring at the handle's end is in the fist.
                            (len(sub(fist, crate::arms::RING)), 0.0)
                        }
                        Trick::Ring(_) => (off_segment(fist, [0.0; 3], crate::arms::RING), 0.0),
                        Trick::Flip(_) => {
                            // On the handles' line, out along it by at most
                            // FLIP_OUT.
                            let back = -fist[2];
                            let side = len([fist[0], fist[1], 0.0]);
                            let out = if (-0.0005..=0.0615).contains(&back) {
                                0.0
                            } else {
                                back.abs()
                            };
                            (side.max(out), 1.0 - dot(line, handle))
                        }
                        _ => (len(fist), 1.0 - dot(line, handle)),
                    };
                    let (gap, bend, twist) = arm_of(&fore, &hand);
                    let turn = {
                        let d = twist - rest.2;
                        if d > 180.0 {
                            d - 360.0
                        } else if d <= -180.0 {
                            d + 360.0
                        } else {
                            d
                        }
                    };
                    match seen.iter_mut().find(|(w, _)| *w == tr) {
                        Some((_, x)) => {
                            x.off = x.off.max(off);
                            x.askew = x.askew.max(askew);
                            x.gap = x.gap.max(gap);
                            x.bend = x.bend.max(bend);
                            x.turn = (x.turn.0.min(turn), x.turn.1.max(turn));
                            x.frames += 1;
                        }
                        None => seen.push((
                            tr,
                            Seen {
                                off,
                                askew,
                                gap,
                                bend,
                                turn: (turn, turn),
                                frames: 1,
                            },
                        )),
                    }
                    assert!(
                        off < 0.001,
                        "knife {make}, {tr:?} at {t:.2} (chained {chained}): the fist {:.1} mm off the handle",
                        off * 1000.0
                    );
                    assert!(
                        askew < 1e-4,
                        "knife {make}, {tr:?} at {t:.2}: the handle askew in the fist"
                    );
                    assert!(
                        gap < 0.015,
                        "knife {make}, {tr:?} at {t:.2}: the wrist {:.1} mm off the arm",
                        gap * 1000.0
                    );
                    at_ms += 52;
                }
                t0 += 3 * INSPECT_MS;
            }
        }
    }
    std::println!("at rest: bend {:.1} deg, turned {:.1} deg", rest.1, rest.2);
    for (tr, x) in &seen {
        std::println!(
            "{tr:?}: {} frames, fist off the handle {:.2} mm, askew {:.1e}, wrist gap {:.1} mm, bend at most {:.1} deg, turned {:.1}..{:.1} deg from rest",
            x.frames,
            x.off * 1000.0,
            x.askew,
            x.gap * 1000.0,
            x.bend,
            x.turn.0,
            x.turn.1
        );
    }
    // Every kind of trick there is was seen, and none that is gone.
    let kinds: Vec<Trick> = seen.iter().map(|(t, _)| *t).collect();
    for t in [
        Trick::Show,
        Trick::Roll,
        Trick::Flick,
        Trick::Ring(2),
        Trick::Ring(-3),
        Trick::Flip(1),
        Trick::Flip(3),
    ] {
        assert!(kinds.contains(&t), "{t:?} seen");
    }
    assert_eq!(kinds.len(), 7, "{kinds:?}");
    let of = |t: Trick| seen.iter().find(|(w, _)| *w == t).unwrap().1;
    // The wrist: Show is the most, as granskning 0079 measured it; the new
    // two bend it less.
    assert!(
        (100.0..106.0).contains(&of(Trick::Show).bend),
        "{:?}",
        of(Trick::Show)
    );
    assert!(of(Trick::Roll).bend < 106.0, "{:?}", of(Trick::Roll));
    assert!(of(Trick::Flick).bend < 106.0, "{:?}", of(Trick::Flick));
}

/// The owner: none of the knives is thrown up or turned in the fingers
/// any more, and every knife still has tricks of its own kinds: each at
/// least two, the curved knife and the butterfly knife three.
#[test]
fn review_0089_every_knife_has_two_tricks_or_more() {
    for make in 0..blade::KINDS as u8 {
        let mut kinds: Vec<Trick> = Vec::new();
        for k in 0..12 {
            let t = trick(weapons::KNIFE, make, k);
            if !kinds.contains(&t) {
                kinds.push(t);
            }
        }
        let least = if make == 3 || make == 7 { 3 } else { 2 };
        assert!(kinds.len() >= least, "knife {make}: {kinds:?}");
    }
}

/// Granskning 0089, fynd 3. Before the branch every knife was looked over
/// in its own order of tricks ("F med kniven i handen granskar den på
/// knivens eget sätt", docs/EXEMPEL.md; `three::trick`: "each knife has
/// its own"). With `Toss` and `Spin` gone the six plain knives share
/// three moves, and the hunting knife (2) and the machete (6) are looked
/// over alike, look for look; the knife (0) has their two in the other
/// order, and the folding knife (1) and the dagger (4) share theirs.
#[test]
fn review_0089_no_two_knives_are_looked_over_alike() {
    let ways =
        |make: u8| -> Vec<Trick> { (0..6).map(|k| trick(weapons::KNIFE, make, k)).collect() };
    for a in 0..blade::KINDS as u8 {
        for b in a + 1..blade::KINDS as u8 {
            assert_ne!(ways(a), ways(b), "knives {a} and {b}");
        }
    }
}

// ---- the knife heard ----

/// The player swings at a wall of every stuff that stands on every map,
/// within the knife's reach, and at the floor of every map: the page
/// hears the blade on what it reaches, a moment into the swing, by what
/// it is (`stuff_of`, `floor_of`, written here from the brief, not from
/// `sound::ground_of`): stone, concrete, brick and plaster hard; crates,
/// wood and the boards of a floor wood; containers and metal metal;
/// branches and hay grass; the floors of Ruinen and Borgen sand, of Byn
/// and Bruket grass, of the rest hard. (Since Arena 19 only the rest are
/// left, and nothing green stands within a standing player's reach: a
/// hedge or a shrub is a metre high at most and a crown begins two and
/// a half metres up. So no branches are heard, and no grass or sand.)
#[test]
fn review_0089_the_player_s_knife_is_heard_on_every_stuff_of_every_map() {
    let mut looks_heard = [false; look::LOOKS];
    for map in 0..MAPS.len() as u8 {
        // (Not on the race's track: everyone there rides, and no knife
        // comes out, Arena 32.)
        if MAPS[usize::from(map)].plays(mode::RACE) {
            continue;
        }
        let mut r = Room::new(map);
        let mut c = Client::new();
        let mut now = r.playing(&mut c);
        let g = MAPS[usize::from(map)].ground();
        let reach = i64::from(weapons::get(weapons::KNIFE).reach);
        let mut tried = [false; look::LOOKS];
        // The floor, looked straight down at, where the page stands on it:
        // a spawn, a spot, or a place on a grid of 3 m, where the eye
        // looking down meets the map's own floor.
        let m = &MAPS[usize::from(map)];
        let down = trig::dir(0, -15_000);
        let grid = (-m.hx / (3 * M)..=m.hx / (3 * M))
            .flat_map(|i| (-m.hy / (3 * M)..=m.hy / (3 * M)).map(move |j| (i * 3 * M, j * 3 * M)));
        let place = m
            .spawns
            .iter()
            .chain(m.spots.iter())
            .copied()
            .chain(grid)
            .find(|&p| {
                if g.stand(p, 0).z != 0 || !g.fits(p, 0, STAND) {
                    return false;
                }
                let eye = (i64::from(p.0), i64::from(p.1), shot::EYE);
                shot::ray_ground(&g, eye, down, reach)
                    .is_some_and(|f| g.struck(f.at(eye, down)) == Struck::Floor)
            });
        let floor = place.is_some();
        if let Some((x, y)) = place {
            now = stand(&mut r, &mut c, now, (x, y), 0, 0, -15_000.0);
            let (after, heard) = swing(&mut r, &mut c, now, false);
            now = after + 500;
            let want = cue::BLADE + floor_of(m.theme);
            assert_eq!(
                knife_sounds(&heard),
                [cue::SHOT + usize::from(weapons::KNIFE), want],
                "{}: the floor at {x},{y}",
                m.name
            );
        }
        assert!(
            floor,
            "{}: a floor to stand on",
            MAPS[usize::from(map)].name
        );
        // A wall of each stuff, faced from 0.9 m.
        for s in MAPS[usize::from(map)].solids {
            let l = usize::from(s.look);
            if tried[l] || l >= look::RAMP_PX as usize {
                continue;
            }
            for yaw in [0u16, 16_384, 32_768, 49_152] {
                if tried[l] {
                    break;
                }
                let d = trig::dir(yaw, 0);
                let back = 9 * M / 10;
                let (mx, my) = ((s.x0 + s.x1) / 2, (s.y0 + s.y1) / 2);
                let p = if d.0 > 1000 {
                    (s.x0 - back, my)
                } else if d.0 < -1000 {
                    (s.x1 + back, my)
                } else if d.1 > 1000 {
                    (mx, s.y0 - back)
                } else {
                    (mx, s.y1 + back)
                };
                if g.stand(p, 0).z != 0 || !g.fits(p, 0, STAND) {
                    continue;
                }
                let eye = (i64::from(p.0), i64::from(p.1), shot::EYE);
                if !(i64::from(s.z0) < eye.2 - 1_000 && i64::from(s.z1) > eye.2 + 1_000) {
                    continue;
                }
                let Some(f) = shot::ray_ground(&g, eye, d, reach) else {
                    continue;
                };
                let end = f.at(eye, d);
                if g.struck(end) != Struck::Solid(s.look) {
                    continue;
                }
                tried[l] = true;
                now = stand(&mut r, &mut c, now, p, 0, yaw, 0.0);
                let (after, heard) = swing(&mut r, &mut c, now, false);
                now = after + 500;
                assert_eq!(
                    knife_sounds(&heard),
                    [
                        cue::SHOT + usize::from(weapons::KNIFE),
                        cue::BLADE + stuff_of(s.look)
                    ],
                    "{}: look {} at {p:?} facing {yaw}",
                    MAPS[usize::from(map)].name,
                    s.look
                );
                looks_heard[l] = true;
            }
        }
        // The boards of a floor, stood on and looked down at.
        for s in MAPS[usize::from(map)]
            .solids
            .iter()
            .filter(|s| s.look == look::FLOOR)
        {
            if tried[usize::from(look::FLOOR)] {
                break;
            }
            let p = ((s.x0 + s.x1) / 2, (s.y0 + s.y1) / 2);
            if g.stand(p, s.z1).z != s.z1 || !g.fits(p, s.z1, STAND) {
                continue;
            }
            tried[usize::from(look::FLOOR)] = true;
            now = stand(&mut r, &mut c, now, p, s.z1, 0, -15_000.0);
            let (after, heard) = swing(&mut r, &mut c, now, false);
            now = after + 500;
            assert_eq!(
                knife_sounds(&heard),
                [
                    cue::SHOT + usize::from(weapons::KNIFE),
                    cue::BLADE + ground::WOOD
                ],
                "{}: the boards at {p:?}",
                MAPS[usize::from(map)].name
            );
            looks_heard[usize::from(look::FLOOR)] = true;
        }
        let _ = now;
    }
    let heard: Vec<usize> = (0..look::LOOKS).filter(|&l| looks_heard[l]).collect();
    std::println!("looks heard: {heard:?}");
    for l in [
        look::CONCRETE,
        look::BRICK,
        look::CRATE,
        look::METAL,
        look::WOOD,
        look::HOUSE_BRICK,
        look::HOUSE_PLASTER,
        look::FLOOR,
    ] {
        assert!(looks_heard[usize::from(l)], "look {l} heard");
    }
    assert!([
        look::CONTAINER_BLUE,
        look::CONTAINER_RED,
        look::CONTAINER_GREEN
    ]
    .iter()
    .any(|&l| looks_heard[usize::from(l)]));
}

/// The town's western wall (x = −60 m), and where the page stands
/// before it on Staden.
const WALL_X: i32 = -60 * M;

/// How far down a knife is aimed to strike the chest of one a metre off,
/// not the head (a knife in the head puts one out).
const CHEST: i16 = -2_500;

/// The player's own knife is heard once: at a wall the swish and the
/// blade on stone 90 ms in, and nothing more when the room's word of the
/// swing comes (no blade again, no shot's impact, no body); in the air
/// the swish alone, before the room's word and after; at one who stands
/// within reach with nothing behind, in smoke, the swish and then the
/// body, once, when the room says so, and never the blade on anything.
#[test]
fn review_0089_the_player_s_knife_is_heard_once() {
    let mut r = Room::new(map_named("Staden"));
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let swish = cue::SHOT + usize::from(weapons::KNIFE);
    // A metre from the wall, facing it.
    now = stand(&mut r, &mut c, now, (WALL_X + M, 0), 0, 49_152, 0.0);
    let (after, heard) = swing(&mut r, &mut c, now, false);
    assert_eq!(knife_sounds(&heard), [swish, cue::BLADE + ground::HARD]);
    let blade_at = heard
        .iter()
        .find(|h| h.1 == cue::BLADE + ground::HARD)
        .unwrap()
        .0;
    assert!(
        (now + 90..now + 90 + 16).contains(&blade_at),
        "{}",
        blade_at - now
    );
    // The room had the swing, and said it met nobody.
    assert!(r
        .room
        .haps
        .iter()
        .any(|h| h.kind == hap::SHOT && usize::from(h.a) == r.slot && h.b == NOBODY));
    // In the air.
    now = stand(&mut r, &mut c, after + 500, (WALL_X + M, 0), 0, 16_384, 0.0);
    let (after, heard) = swing(&mut r, &mut c, now, false);
    assert_eq!(knife_sounds(&heard), [swish]);
    // At the other one, a metre before the page in the street, with
    // nothing behind within reach and a cloud of smoke between: the body,
    // once, when the room says so.
    now = stand(
        &mut r,
        &mut c,
        after + 500,
        (WALL_X + 5 * M, 0),
        0,
        16_384,
        f64::from(CHEST),
    );
    r.room.place_on(r.other, (WALL_X + 6 * M, 0), 0, 49_152);
    let rt = r.room.t;
    r.room.clouds[0] = nade::Cloud {
        p: (WALL_X + 55 * M / 10, 0, M),
        t0: rt - 1_000,
        until: rt + 20_000,
        ..nade::Cloud::NONE
    };
    now = r.trip(&mut c, now + 50);
    c.cues.clear();
    let (_, heard) = swing(&mut r, &mut c, now, false);
    assert_eq!(knife_sounds(&heard), [swish, cue::FLESH]);
    let flesh = heard.iter().find(|h| h.1 == cue::FLESH).unwrap();
    assert!(flesh.0 > now, "the body is heard when the room says so");
    let hits = heard
        .iter()
        .filter(|h| h.1 == cue::HIT || h.1 == cue::HEAD)
        .count();
    assert_eq!(hits, 1, "and the hit, once");
}

/// Granskning 0089, fynd 1. One who stands between the player and a wall
/// within the knife's reach: the room says the blade met the body
/// (`hap::SHOT` with the body), but the page has guessed the wall from
/// the floor and the walls alone (`Client::pull_with`, `shot::ray_ground`
/// knows no figures) and plays the blade on stone 90 ms in. Both are
/// heard: the knife on stone and the knife in the body, for one stab. The
/// same comes of a swing that the room lands on one up to 30 degrees off
/// the aim (`KNIFE_CONE`) while the aim itself meets a wall.
#[test]
fn review_0089_a_stab_into_one_before_a_wall_is_not_heard_on_the_wall() {
    let mut r = Room::new(map_named("Staden"));
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    // The page 1.6 m from the wall, facing it and looking at the chest
    // of the other, 0.7 m from the wall; the aim meets the wall at 1.65 m.
    now = stand(
        &mut r,
        &mut c,
        now,
        (WALL_X + 16 * M / 10, 0),
        0,
        49_152,
        f64::from(CHEST),
    );
    r.room
        .place_on(r.other, (WALL_X + 7 * M / 10, 0), 0, 16_384);
    now = r.trip(&mut c, now + 50);
    c.cues.clear();
    let (_, heard) = swing(&mut r, &mut c, now, false);
    // The room: the blade met the body.
    assert!(r
        .room
        .haps
        .iter()
        .any(|h| h.kind == hap::SHOT && usize::from(h.a) == r.slot && usize::from(h.b) == r.other));
    let k = knife_sounds(&heard);
    assert!(k.contains(&cue::FLESH), "{k:?}");
    assert!(
        !k.contains(&(cue::BLADE + ground::HARD)),
        "the blade on stone too: {heard:?}"
    );
}

/// Granskning 0089, fynd 2. The heavy blow is drawn back for its first
/// 35 % (182 ms of 520) and driven forward until 60 % (312 ms,
/// `three::knife_swing`), but the page hears it meet the wall 90 ms in,
/// as it does the quick slash (`BLADE_MEETS_MS`): while the knife is
/// still going back. (The body it lands in is heard when the room's word
/// comes, which on a near server is also before the blow goes forward.)
#[test]
fn review_0089_the_heavy_blow_is_heard_on_the_wall_when_it_gets_there() {
    let mut r = Room::new(map_named("Staden"));
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    now = stand(&mut r, &mut c, now, (WALL_X + M, 0), 0, 49_152, 0.0);
    let (_, heard) = swing(&mut r, &mut c, now, true);
    let blade = heard
        .iter()
        .find(|h| h.1 == cue::BLADE + ground::HARD)
        .expect("the blade on stone");
    let forward = (crate::client::BLOW_MS as f32 * 0.35) as i64;
    assert!(
        blade.0 - now >= forward,
        "heard {} ms in; the blow goes forward at {forward} ms",
        blade.0 - now
    );
}

/// Another's knife, as the room says it: swung by the other one standing
/// before the page, at the page (the body, at the page, and the page's
/// own hurt), at a wall (the blade on stone, at the wall), into the air
/// (the swish alone), the heavy blow at the page (the body), and through a
/// cloud of smoke at the page (the body: smoke hides, it does not stop a
/// knife). Each is heard once.
#[test]
fn review_0089_another_s_knife_is_heard_as_the_room_says() {
    let mut r = Room::new(map_named("Staden"));
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let swish = cue::SHOT + usize::from(weapons::KNIFE);
    now = stand(&mut r, &mut c, now, (WALL_X + 5 * M, 0), 0, 49_152, 0.0);
    // The other a metre to the page's west, facing the page (east).
    r.room.place_on(r.other, (WALL_X + 4 * M, 0), 0, 16_384);
    now = r.trip(&mut c, now + 50);
    // Each swing at the page whole: a knife in the head puts one out.
    let try_one =
        |r: &mut Room, c: &mut Client, now: i64, yaw: u16, force: u8| -> (i64, Heard, Hap) {
            r.room.fig[r.slot].hp = 100;
            // (The room on to the page's moment: a knife may swing again.)
            let now = r.trip(c, now);
            c.cues.clear();
            let seq = r.room.hap_seq;
            r.other_swings(yaw, CHEST, force);
            let new: Vec<Hap> = (seq..r.room.hap_seq)
                .map(|k| r.room.haps[k as usize % HAPS])
                .collect();
            let shots: Vec<Hap> = new
                .iter()
                .copied()
                .filter(|h| h.kind == hap::SHOT)
                .collect();
            assert_eq!(shots.len(), 1, "one swing: {new:?}");
            let h = shots[0];
            assert_eq!(usize::from(h.a), r.other);
            let (after, heard) = listen(r, c, now, 300);
            (after + 1_100, heard, h)
        };
    // At the page.
    let (t, heard, h) = try_one(&mut r, &mut c, now, 16_384, 0);
    assert_eq!(usize::from(h.b), r.slot);
    assert_eq!(knife_sounds(&heard), [swish, cue::FLESH]);
    assert_eq!(heard.iter().filter(|q| q.1 == cue::HURT).count(), 1);
    // The heavy blow at the page.
    let (t, heard, h) = try_one(&mut r, &mut c, t, 16_384, arena_rules::FORCE);
    assert_eq!(h.c, weapons::KNIFE | weapons::HEAVY);
    assert_eq!(usize::from(h.b), r.slot);
    assert_eq!(knife_sounds(&heard), [swish, cue::FLESH]);
    // At the wall behind it, a metre off: out of reach is the air; turned
    // to it from 0.9 m, the stone.
    r.room
        .place_on(r.other, (WALL_X + 9 * M / 10, 0), 0, 49_152);
    let t = r.trip(&mut c, t);
    let (t, heard, h) = try_one(&mut r, &mut c, t, 49_152, 0);
    assert_eq!(h.b, NOBODY);
    assert_eq!(knife_sounds(&heard), [swish, cue::BLADE + ground::HARD]);
    let blade = heard
        .iter()
        .find(|q| q.1 == cue::BLADE + ground::HARD)
        .unwrap();
    let wall = blade.2.expect("where it met the wall");
    assert!(
        (wall[0] - WALL_X as f32 / M as f32).abs() < 0.05,
        "{wall:?}"
    );
    // Into the air, along the street.
    let (t, heard, h) = try_one(&mut r, &mut c, t, 0, 0);
    assert_eq!(h.b, NOBODY);
    assert_eq!(knife_sounds(&heard), [swish]);
    // At the page through a cloud of smoke between them.
    r.room.place_on(r.other, (WALL_X + 4 * M, 0), 0, 16_384);
    let t = r.trip(&mut c, t);
    let rt = r.room.t;
    r.room.clouds[0] = nade::Cloud {
        p: (WALL_X + 45 * M / 10, 0, M),
        t0: rt - 1_000,
        until: rt + 20_000,
        ..nade::Cloud::NONE
    };
    let (_, heard, h) = try_one(&mut r, &mut c, t, 16_384, 0);
    assert_eq!(usize::from(h.b), r.slot, "the knife goes through smoke");
    assert_eq!(knife_sounds(&heard), [swish, cue::FLESH]);
}

/// How far each of the knife's sounds carries, as the page plays them
/// (`sound::reach`, `Ear::hear`), to a tenth of a metre: another's swish
/// in the air up to 13.8 m, its blade on a wall up to 23.0 m, a body up
/// to 30.0 m; a bullet on a wall up to 21.6 m and a step 15.4 m. So far off another's knife on a
/// wall is heard without its swish, and the knife on stone a little
/// further than a bullet on stone.
#[test]
fn review_0089_how_far_the_knife_is_heard() {
    let ear = Ear {
        at: [0.0, 1.6, 0.0],
        yaw: 0.0,
    };
    let farthest = |k: usize, gain: f32| -> f32 {
        let mut d = 0.0f32;
        while ear.hear(k, Some([0.0, 1.6, d + 0.1]), gain).is_some() {
            d += 0.1;
        }
        d
    };
    let swish = farthest(cue::SHOT + usize::from(weapons::KNIFE), 1.0);
    let blade = farthest(cue::BLADE + ground::HARD, 0.9);
    let flesh = farthest(cue::FLESH, 1.0);
    let impact = farthest(cue::IMPACT + ground::HARD, 0.7);
    let step = farthest(cue::STEP + ground::HARD, 1.0);
    std::println!("swish {swish:.1} m, blade {blade:.1} m, flesh {flesh:.1} m, impact {impact:.1} m, step {step:.1} m");
    assert!((13.5..14.5).contains(&swish), "{swish}");
    assert!((22.5..23.5).contains(&blade), "{blade}");
    assert!((29.5..30.5).contains(&flesh), "{flesh}");
    assert!(blade > impact && impact > step, "{blade} {impact} {step}");
}

/// FNV-1a, low byte first, as `res/make_sounds.py` sums.
fn fnv(bytes: impl Iterator<Item = u8>) -> u32 {
    bytes.fold(0x811C_9DC5u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// The sounds that were there before (70 of them, 136 takes) are as they
/// were: the sum of every take, decoded as the page decodes it, is the
/// sum `res/ljud.vyl` had at `a4751c2` (folded here into one). The six
/// new ones come last, two takes each, a quarter of a second long, loud
/// enough and not clipped.
#[test]
fn review_0089_the_old_sounds_are_as_they_were_and_the_new_whole() {
    let mut sums = Vec::new();
    // (Not the factions' own weapons' shots, Arena 25: four more among
    // the shots since.)
    let own = cue::SHOT + usize::from(arena_rules::weapons::SILENCED)..cue::FAR;
    for k in (0..cue::BLADE).filter(|k| !own.contains(k)) {
        for pcm in Bank::decoded(k) {
            sums.push(fnv(pcm.iter().flat_map(|s| s.to_le_bytes())));
        }
    }
    assert_eq!(sums.len(), 136);
    assert_eq!(fnv(sums.iter().flat_map(|s| s.to_le_bytes())), 0xE6A7_AD7C);
    assert_eq!(cue::BLADE, 74);
    // (Seven more since Arena 20, after them: the slide on each ground,
    // the breath and the climb; and two since Arena 21, a bike rolling and
    // its squeal; and three since Arena 22, wood and plaster breaking and
    // a barricade nailed up; and four since Arena 23, the factions'
    // abilities; and the ears ringing since; and the four shots of the
    // factions' own weapons since Arena 25, among the shots.)
    assert_eq!(cue::COUNT, 97);
    assert_eq!(cue::SKID, 80);
    for k in cue::BLADE..=cue::FLESH {
        let takes = Bank::decoded(k);
        assert_eq!(takes.len(), 2, "sound {k}");
        for pcm in &takes {
            let ms = pcm.len() * 1000 / 48_000;
            let peak = pcm.iter().map(|v| i32::from(*v).abs()).max().unwrap();
            // (150 since the knock on wood was made shorter and brighter
            // after the review; 200 before.)
            assert!((150..=300).contains(&ms), "sound {k}: {ms} ms");
            assert!((20_000..32_767).contains(&peak), "sound {k}: peak {peak}");
        }
    }
}

/// How bright a take is: the root of the mean square of its change from
/// sample to sample over that of the take, as a frequency in Hz (a pure
/// tone gives its own).
fn brightness(pcm: &[i16]) -> f32 {
    let e: f64 = pcm.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
    let d: f64 = pcm
        .windows(2)
        .map(|w| f64::from(w[1] - w[0]) * f64::from(w[1] - w[0]))
        .sum();
    (libm::sqrt(d / e) * 48_000.0 / core::f64::consts::TAU) as f32
}

/// Granskning 0089, fynd 4 (the owner's to hear). The knife on wood (a
/// crate, a door, the boards of a floor) and the knife in a body are made
/// alike (`blade("wood")` and `blade("flesh")`): a low knock or thud of
/// 240–320 Hz, a quarter of a second long, with as much of their sound
/// below 3 kHz. By the measure here they are 1.5–1.8 kHz bright, the
/// stone and the swish 3.4–5.6 kHz; their third-octave spectra differ
/// by 4.5 dB, nearly as little as the two takes of the body differ from
/// each other (4.1 dB). Green: it shows the state, which only an ear can judge.
/// (After the review the wood was made a brighter knock with splinters
/// and the body a duller, wetter thud: the test now holds them apart.)
#[test]
fn review_0089_the_knife_on_wood_is_apart_from_the_knife_in_a_body() {
    let of = |k: usize| -> Vec<f32> { Bank::decoded(k).iter().map(|p| brightness(p)).collect() };
    let wood = of(cue::BLADE + ground::WOOD);
    let flesh = of(cue::FLESH);
    let hard = of(cue::BLADE + ground::HARD);
    let swish = of(cue::SHOT + usize::from(weapons::KNIFE));
    std::println!("bright: wood {wood:?}, flesh {flesh:?}, stone {hard:?}, swish {swish:?}");
    // (Rättat: the knife on wood is a hollow knock and splinters, in a
    // body a dull wet thud; the wood half again as bright at least.)
    for w in &wood {
        for f in &flesh {
            assert!(w / f > 1.5, "wood {w} and flesh {f}");
        }
    }
    for h in hard.iter().chain(&swish) {
        for f in &flesh {
            assert!(h / f > 1.8, "{h} against flesh {f}");
        }
    }
}

/// The game's sounds and the music, made a little each frame in the
/// start menu (`sound::MENU_PACE`): the twelve new takes come before the
/// music, which is made nine frames later than before. The same loop on
/// `a4751c2` made the game's sounds in 310 frames and the music in 464
/// (already more than the 460 the notes of Arena 18 give); here 319 and
/// 473, within the 480 `review_0066_a_match_is_heard_tune_by_tune_and_nothing_twice`
/// allows, seven frames from it. Since Arena 19 the menu stands over
/// Kanalen, not Hamnen, and its world is built first: 483, within the
/// 500 that test allows since.
#[test]
fn review_0089_the_music_is_made_nine_frames_later() {
    mock::reset();
    crate::skar_tests::hand_over();
    mock::with(|h| {
        h.caps.net = true;
        h.caps.storage = true;
    });
    let mut page = crate::Page::init(
        Window {
            width: 1280.0,
            height: 800.0,
            scale: 1.0,
        },
        3,
    )
    .unwrap();
    let mut now = 1_000;
    let mut frames = 0;
    let mut sounds = None;
    while !page.music.made(crate::music::Tune::MatchLost) {
        now += 16;
        frames += 1;
        mock::with(|h| h.now_ms = now);
        mock::run_frame(&mut page, 16).unwrap();
        mock::with(|h| h.ops.clear());
        if sounds.is_none() && page.bank.done() {
            sounds = Some(frames);
        }
        assert!(frames < 900);
    }
    std::println!("the game's sounds made after {sounds:?} frames, the music after {frames}");
    assert!(
        sounds.is_some_and(|s| s < frames),
        "the game's sounds first"
    );
    // (509 since Arena 20: seven more sounds, fourteen takes; 537 since
    // Arena 22: five more, twelve takes; 562 since Arena 23 and the ears
    // ringing: five more, nine takes.)
    // (638 since Arena 37: what lies behind the menu is made before them.)
    assert!((465..=680).contains(&frames), "{frames} frames");
}
