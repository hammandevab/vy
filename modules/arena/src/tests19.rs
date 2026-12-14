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
    assert_eq!(shape::BIKE_CRANKS + 1, NEAR_SHAPES);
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
