//! The page's picture of its room held against the room itself: the
//! rules run here, and the client talks to them through the bytes of
//! the wire, late and out of step as a network is.

use crate::client::{walk_wanting, Client};
use alloc::vec::Vec;
use arena_rules::geo::M;
use arena_rules::wire;
use arena_rules::{trig, want_of, weapons, Input, Phase, State, FREEZE};

/// A room with the client's player in it, and a way to carry a question
/// to it and its answer back.
struct Net {
    room: State,
    slot: usize,
    /// The page's clock less the room's.
    skew: i64,
    /// One way, in ms.
    delay: i64,
}

impl Net {
    fn new(seed: u64) -> Net {
        let mut room = State::new();
        room.open(seed);
        let slot = room.join(b"Prov").unwrap();
        Net {
            room,
            slot,
            skew: 5_000,
            delay: 30,
        }
    }

    /// The client asks at the page's `now`; the room takes the question
    /// `delay` later and answers, and the answer comes `delay` after that.
    /// The page's clock when it came.
    fn round_trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let at = now - self.skew + self.delay;
        self.room.advance(at.max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 2 * self.delay;
        assert!(c.answer(&view[..m], now, back));
        back
    }
}

#[test]
fn the_page_learns_the_room_s_clock_and_its_player() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let back = net.round_trip(&mut c, 10_000);
    assert!(c.live);
    assert_eq!(usize::from(c.you), net.slot);
    // Half the way there and back is the room's time then.
    assert_eq!(c.room_now(back), net.room.t + net.delay);
    assert_eq!(c.world.phase, Phase::Freeze);
    assert!(c.alive());
    assert_eq!(c.weapon(), weapons::PISTOL);
}

/// The player's own figure walks, jumps and ducks at once on the page,
/// and the room, taking the same moves later, takes it the same way.
#[test]
fn the_page_walks_the_player_as_the_room_will() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    // Past the freeze.
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    let start = c.my_pos(c.room_now(now));
    // Forward for a while, turning now and then, ducking for a stretch
    // and jumping twice; the page asks every 40 ms and its answers take
    // 60. On the way the figure is seen off the ground and ducked.
    let (mut flew, mut ducked) = (false, false);
    for k in 0..90 {
        now += 16;
        if k % 15 == 0 {
            c.turn(2_000.0, 0.0);
        }
        let duck = (40..60).contains(&k);
        let jump = k == 20 || k == 70;
        c.keys(now, (1, i32::from(k % 20 > 12)), false, duck, jump);
        c.place(now, 16.0);
        let b = c.my_body(c.room_now(now));
        flew |= b.air && b.z > M / 2;
        ducked |= b.ducked;
        if k % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
    }
    assert!(flew && ducked, "it jumped ({flew}) and ducked ({ducked})");
    c.keys(now, (0, 0), false, false, false);
    // Once the room has taken every move, the two agree to the unit.
    for _ in 0..4 {
        now += 40;
        now = net.round_trip(&mut c, now);
    }
    let room_now = c.room_now(now);
    net.room.advance(room_now);
    assert_eq!(c.my_body(room_now), net.room.body_at(net.slot, room_now));
    let mine = c.my_pos(room_now);
    let moved = arena_rules::geo::dist2(start, mine);
    assert!(moved > i64::from(M).pow(2), "it walked: {moved}");
}

#[test]
fn shots_are_stamped_spaced_and_said_until_taken() {
    let mut net = Net::new(7);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.room_now(now) < FREEZE + 100 {
        now += 100;
        now = net.round_trip(&mut c, now);
    }
    assert_eq!(c.world.phase, Phase::Play);
    let (mag, _) = c.rounds();
    // A pistol fires once a pull. The page asks as it fires, every few
    // frames, as it does when it plays.
    c.trigger(true);
    let mut fired = 0;
    let mut first = None;
    for _ in 0..20 {
        now += 16;
        if c.fire(now) {
            fired += 1;
            first.get_or_insert(now);
        }
    }
    assert_eq!(fired, 1, "one pull, one shot");
    assert_eq!(c.rounds().0, mag - 1);
    c.trigger(false);
    // Pulled again too soon after the shot, the weapon is not ready; a
    // moment later it is.
    let first = first.unwrap();
    let interval = i64::from(weapons::get(weapons::PISTOL).interval);
    c.trigger(true);
    assert!(!c.fire(first + interval / 2));
    assert!(c.fire(first + interval + 1));
    c.trigger(false);
    let now = first + interval + 1;
    // The question carries the shot until the room has it.
    let mut q = [0u8; wire::MAX_ASK];
    let n = c.ask(now, &mut q);
    let mut shots = Vec::new();
    wire::read_ask(&q[..n], |i| {
        if let Input::Shot { t, .. } = i {
            shots.push(t)
        }
    });
    assert_eq!(shots.len(), 2);
    let now = net.round_trip(&mut c, now + 10);
    let n = c.ask(now, &mut q);
    let mut left = 0;
    wire::read_ask(&q[..n], |i| {
        left += u32::from(matches!(i, Input::Shot { .. }))
    });
    assert_eq!(left, 0, "taken: not said again");
    assert_eq!(net.room.fig[net.slot].mag[1], mag - shots.len() as u8);
}

#[test]
fn keys_move_the_way_the_player_faces() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let now = net.round_trip(&mut c, 10_000);
    c.yaw = 16_384.0;
    c.keys(now, (1, 0), false, false, false);
    let mut q = [0u8; wire::MAX_ASK];
    let n = c.ask(now, &mut q);
    let mut dirs = Vec::new();
    wire::read_ask(&q[..n], |i| {
        if let Input::Move { dir, moving, .. } = i {
            dirs.push((dir, moving));
        }
    });
    // Facing +x, forward is a quarter turn: 64 of 256.
    assert_eq!(dirs, [(64, true)]);
    let (x, y) = trig::flat(64 << 8);
    assert!(x > 16_000 && y.abs() < 200);
}

#[test]
fn walking_waits_for_the_freeze_to_end() {
    let map = arena_rules::maps::get(0);
    let ground = map.ground();
    let b = ground.stand(map.spawn(0, 0), map.spawn_z);
    let go = want_of(weapons::PISTOL, 64, true, false, false, false);
    let stay = want_of(weapons::PISTOL, 64, false, false, false, false);
    // Wanting to walk from 0, but walking only from 1000.
    let at = walk_wanting(&ground, b, &[(0, go, false)], 1_000, 1_500);
    assert_eq!(at, ground.walk(b, &go, 500));
    assert_ne!(at.p, b.p);
    // Two wants: the second from 1200.
    let at = walk_wanting(
        &ground,
        b,
        &[(0, go, false), (1_200, stay, false)],
        1_000,
        1_500,
    );
    assert_eq!(at.p, ground.walk(b, &go, 200).p);
    // A jump before the freeze ends is none; one after it is.
    let at = walk_wanting(&ground, b, &[(0, stay, true)], 1_000, 1_200);
    assert!(!at.air);
    let at = walk_wanting(
        &ground,
        b,
        &[(0, stay, false), (1_100, stay, true)],
        1_000,
        1_300,
    );
    assert!(at.air && at.z > b.z);
}

/// What a figure does shows in how it is drawn: its pace follows where
/// it is drawn, its stride goes on while it walks and stands still when
/// it does, and going out of the round is noted.
#[test]
fn the_page_knows_how_each_figure_moves() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    let me = net.slot;
    c.place(now, 0.0);
    assert!(c.pace[me].speed() < 0.01);
    let stride = c.pace[me].stride;
    let mut placed = now;
    for k in 0..40 {
        now += 16;
        c.keys(now, (1, 0), false, false, false);
        c.place(now, (now - placed) as f32);
        placed = now;
        if k % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
    }
    // A pistol in hand: about 4.8 m/s.
    let speed = c.pace[me].speed();
    assert!((4.0..5.6).contains(&speed), "it runs at {speed} m/s");
    assert_ne!(c.pace[me].stride, stride);
    c.keys(now, (0, 0), false, false, false);
    for _ in 0..40 {
        now += 16;
        c.place(now, 16.0);
    }
    assert!(
        c.pace[me].speed() < 0.05,
        "it stands: {}",
        c.pace[me].speed()
    );
    // The eye is where the rules have it, standing and ducked.
    assert!((c.eye_height(me) - 1.6).abs() < 0.01);
    c.keys(now, (0, 0), false, true, false);
    for _ in 0..40 {
        now += 16;
        c.place(now, 16.0);
    }
    assert!(
        (c.eye_height(me) - 1.1).abs() < 0.02,
        "{}",
        c.eye_height(me)
    );
}
