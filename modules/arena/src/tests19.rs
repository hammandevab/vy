//! Arena 19: the bikes on Staden, on the page.

use crate::client::Client;
use crate::props::{self, shape, NEAR_SHAPES, SHAPES};
use crate::rig;
use arena_rules::maps::MAPS;
use arena_rules::weapons::{self, gear};
use arena_rules::{mode, wire, Phase, Setup, State, FREEZE};

fn staden() -> u8 {
    MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

/// A room on Staden where the last one standing wins, with one player
/// and no bots, and its answers to a page.
struct Room {
    room: State,
    slot: usize,
}

impl Room {
    fn new() -> Room {
        let mut room = State::new();
        room.open(19);
        let slot = room
            .join_with(
                b"Prov",
                Some(Setup {
                    mode: mode::LAST,
                    map: staden(),
                    bots: 1,
                    fill: false,
                    takeover: false,
                }),
            )
            .unwrap();
        Room { room, slot }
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
}

/// A bike's shapes are in the props' file: near, its frame, the rest and
/// its cranks under four thousand triangles in all, and as seen from far
/// off under six hundred; and they are built only for the map that has
/// bikes.
#[test]
fn a_bike_is_three_shapes_near_and_far() {
    let tris = |k: usize| {
        let b = props::prop_bytes(k);
        u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize / 3
    };
    let bike = [shape::BIKE_PAINT, shape::BIKE_REST, shape::BIKE_CRANKS];
    // (After them a pair of skis' two, Arena 30: `skis_are_two_shapes`.)
    assert_eq!(shape::BIKE_CRANKS + 1, shape::SKI);
    // (And a cairn after them, Arena 31.)
    assert_eq!(shape::POLE + 1, shape::CAIRN);
    assert_eq!(shape::CAIRN + 1, NEAR_SHAPES);
    assert_eq!(SHAPES, 2 * NEAR_SHAPES);
    let near: usize = bike.iter().map(|&k| tris(k)).sum();
    let far: usize = bike.iter().map(|&k| tris(k + NEAR_SHAPES)).sum();
    assert!(near < 4_000 && far < 600, "near {near}, far {far}");
    for (k, map) in MAPS.iter().enumerate() {
        for s in bike {
            assert_eq!(
                props::uses(map, s),
                k == usize::from(staden()),
                "{}",
                map.name
            );
            assert_eq!(props::uses(map, s + NEAR_SHAPES), props::uses(map, s));
        }
    }
}

/// A pair of skis is two shapes, a ski and a pole, each drawn twice
/// (Arena 30): few triangles near and fewer far off, and built only for
/// the map on the snow that has them, where the bike's are not.
#[test]
fn skis_are_two_shapes() {
    let tris = |k: usize| {
        let b = props::prop_bytes(k);
        u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize / 3
    };
    let skis = [shape::SKI, shape::POLE];
    let near: usize = skis.iter().map(|&k| tris(k)).sum();
    let far: usize = skis.iter().map(|&k| tris(k + NEAR_SHAPES)).sum();
    assert!(near < 600 && far < near, "near {near}, far {far}");
    for map in MAPS.iter() {
        let snow = map.name == "Fjället";
        for s in skis {
            assert_eq!(props::uses(map, s), snow, "{}", map.name);
            assert_eq!(props::uses(map, s + NEAR_SHAPES), snow);
        }
        if snow {
            assert!(!props::uses(map, shape::BIKE_PAINT));
        }
    }
}

/// The bike's frame in its rider's is a turn: its length along the way
/// the rider faces, up as up; and the cranks the rig turns are the ones
/// in the file, about the same axle.
#[test]
fn a_bike_is_turned_under_its_rider() {
    let m = rig::BIKE_FRAME;
    let det = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[1] * (m[4] * m[10] - m[6] * m[8])
        + m[2] * (m[4] * m[9] - m[5] * m[8]);
    assert!((det - 1.0).abs() < 1e-6);
    // The shape's +x (ahead) is the rider's +z.
    assert_eq!([m[0], m[4], m[8]], [0.0, 0.0, 1.0]);
    assert_eq!([m[1], m[5], m[9]], [0.0, 1.0, 0.0]);
    assert_eq!(props::AXLE, rig::bike::AXLE);
    // The pedals in the file, at the cranks as made, are where the rig
    // puts the rider's feet with them turned by nothing.
    let b = props::prop_bytes(shape::BIKE_CRANKS);
    let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let f = |at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    for side in [-1.0f32, 1.0] {
        let want = rig::pedal(0.0, side);
        // In the shape's frame: its z is the rider's −x.
        let (x, y, z) = (want[2], want[1], -want[0]);
        let near = (0..n)
            .map(|i| {
                let at = 8 + 36 * i;
                let d = [f(at) - x, f(at + 4) - y, f(at + 8) - z];
                libm::sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
            })
            .fold(f32::MAX, f32::min);
        assert!(near < 0.06, "the pedal on side {side}: {near} m off");
    }
}

/// At a bike the page's key gets on it: the page has it in hand at once,
/// of the bike's paint, and so does the room when it takes the word. On
/// it, the trigger fires nothing, nothing on the ground is offered, and
/// the key gets off it: the bike stands at the feet, as the room has it.
#[test]
fn the_page_gets_on_a_bike_and_off_it() {
    let mut r = Room::new();
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let d = *r
        .room
        .drops
        .iter()
        .find(|d| d.lies() && d.weapon == gear::BIKE)
        .unwrap();
    r.room.place_on(r.slot, (d.p.0, d.p.1), d.p.2, 0);
    now = r.trip(&mut c, now + 50);
    assert!(c.bike_near(now).is_some());
    assert!(!c.riding());
    assert!(c.pick_up(now));
    assert!(c.riding());
    assert_eq!(c.weapon(), weapons::BIKE);
    now = r.trip(&mut c, now + 50);
    let f = r.room.fig[r.slot];
    assert!(f.riding());
    assert_eq!(f.hand, weapons::BIKE_HAND + d.spare);
    assert!(c.riding());
    assert!(c.bike_near(now).is_none());
    assert!(c.drop_near(now).is_none());
    // The trigger: nothing.
    let shots = r.room.fig[r.slot].shots;
    c.trigger(true);
    assert!(!c.fire(now));
    c.trigger(false);
    now = r.trip(&mut c, now + 50);
    assert_eq!(r.room.fig[r.slot].shots, shots);
    // Off.
    assert!(c.pick_up(now));
    assert!(!c.riding());
    assert_ne!(c.weapon(), weapons::BIKE);
    r.trip(&mut c, now + 50);
    assert!(!r.room.fig[r.slot].riding());
    let b = r.room.fig[r.slot].body(r.room.t);
    assert!(r.room.drops.iter().any(|x| x.lies()
        && x.weapon == gear::BIKE
        && x.by == r.slot as u8
        && (x.p.0, x.p.1) == (b.p.0, b.p.1)));
}

/// No knife leaves the hand when it is looked over (the owner, Arena
/// 19): none is thrown up or turned in the fingers. In every trick of
/// every make, at every moment, chained or not, the knife lies in the
/// fist as it is held; but for the curved knife spun round a finger in
/// its ring, and the butterfly knife's handles a little out along the
/// fist while its blade goes round.
#[test]
fn no_knife_leaves_the_hand_when_looked_over() {
    use crate::three::{inspected, trick, Trick};
    let still: crate::math::M34 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    for make in 0..weapons::blade::KINDS as u8 {
        for k in 0..6 {
            let tr = trick(weapons::KNIFE, make, k);
            for chained in [false, true] {
                for step in 0..=100 {
                    let t = step as f32 / 100.0;
                    let l = inspected(tr, t, chained);
                    match tr {
                        Trick::Ring(_) => {}
                        Trick::Flip(_) => {
                            let turned = [0, 1, 2, 4, 5, 6, 8, 9, 10];
                            assert!(turned
                                .iter()
                                .all(|&i| (l.in_hand[i] - still[i]).abs() < 1e-6));
                            let out = [l.in_hand[3], l.in_hand[7], l.in_hand[11]];
                            assert!(
                                out[0] == 0.0 && out[1] == 0.0 && (0.0..=0.061).contains(&out[2])
                            );
                        }
                        _ => assert_eq!(l.in_hand, still, "make {make}, {tr:?} at {t}"),
                    }
                }
            }
        }
    }
}

/// The knife is heard on what it meets (the owner, Arena 19): swung at a
/// wall within its reach the player hears the blade on stone a moment
/// in, and swung at nothing only the swish. Another's knife is heard on
/// a body when the room says it met one, on a wall when it ended at one,
/// and as the swish alone when it ended in the air.
#[test]
fn the_knife_is_heard_on_what_it_meets() {
    use crate::sound::{cue, ground};
    use arena_rules::geo::M;
    use arena_rules::{hap, Hap, HAPS, NOBODY};
    let mut r = Room::new();
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    assert_eq!(c.weapon(), weapons::KNIFE);
    let me = r.slot;
    // A metre from the town's western wall, facing it.
    r.room.place_on(me, (-590 * M / 10, 0), 0, 49_152);
    now = r.trip(&mut c, now + 50);
    c.yaw = 49_152.0;
    c.pitch = 0.0;
    let blades = |c: &Client| {
        c.cues
            .iter()
            .filter(|q| (cue::BLADE..=cue::FLESH).contains(&q.kind))
            .map(|q| q.kind)
            .collect::<Vec<_>>()
    };
    c.cues.clear();
    // (A frame first, as the page has drawn one before any swing.)
    c.place(now, 16.0);
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    for _ in 0..10 {
        now += 16;
        c.place(now, 16.0);
    }
    assert_eq!(blades(&c), [cue::BLADE + ground::HARD]);
    // Turned about, the street before it: the swish alone.
    now = r.trip(&mut c, now + 600);
    r.room.place_on(me, (-590 * M / 10, 0), 0, 16_384);
    now = r.trip(&mut c, now + 50);
    c.yaw = 16_384.0;
    c.cues.clear();
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    for _ in 0..10 {
        now += 16;
        c.place(now, 16.0);
    }
    assert_eq!(blades(&c), []);
    // Another's knife, as the room says it: on a body, on the wall, in
    // the air.
    let other = u8::from(me == 0);
    for (b, at, want) in [
        (me as u8, (-580 * M / 10, 0, M), vec![cue::FLESH]),
        (
            NOBODY,
            (-600 * M / 10, 0, M),
            vec![cue::BLADE + ground::HARD],
        ),
        (NOBODY, (-560 * M / 10, 0, M), vec![]),
    ] {
        let seq = r.room.hap_seq;
        r.room.haps[seq as usize % HAPS] = Hap {
            t: r.room.t,
            kind: hap::SHOT,
            a: other,
            b,
            c: weapons::KNIFE,
            at,
        };
        r.room.hap_seq += 1;
        c.cues.clear();
        now = r.trip(&mut c, now + 50);
        assert_eq!(blades(&c), want, "{b} at {at:?}");
    }
}
