//! Arena 14: the map in every game, and whom the team sees on it.

use crate::client::Client;
use arena_rules::geo::{M, STAND};
use arena_rules::{shot, wire, Phase, State, FREEZE, SLOTS};

/// A room with the page's player in it, and the way to it and back (as
/// `review_0074` has it).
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

type At = (i32, i32);

/// On map `k`, two places 12 m apart along x on the open floor with
/// nothing between, and two with something between.
fn places(k: u8) -> (At, At, At, At) {
    let map = arena_rules::maps::get(k);
    let g = map.ground();
    let open = |q: (i32, i32)| g.stand(q, 0).z == 0 && g.fits(q, 0, STAND);
    let eye = |q: (i32, i32)| shot::eye_of(&g.stand(q, 0));
    let chest = |q: (i32, i32)| shot::chest_of(&g.stand(q, 0));
    let span = 12 * M;
    let (mut seen, mut hidden) = (None, None);
    for x in (-map.hx + 2 * M..map.hx - span - 2 * M).step_by(M as usize) {
        for y in (-map.hy + 2 * M..map.hy - 2 * M).step_by(M as usize) {
            let (a, b) = ((x, y), (x + span, y));
            if !(open(a) && open(b)) {
                continue;
            }
            if shot::clear(&g, eye(a), chest(b)) {
                seen.get_or_insert((a, b));
            } else {
                hidden.get_or_insert((a, b));
            }
        }
    }
    let (s, h) = (seen.unwrap(), hidden.unwrap());
    (s.0, s.1, h.0, h.1)
}

/// One of the other team in front of the player with nothing between is
/// on the map for a while after; one with a wall between is not, nor one
/// behind the player whom nobody of the team faces; and where everyone
/// is on their own nobody is.
#[test]
fn the_map_shows_whom_the_team_sees() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = net.round_trip(&mut c, 10_000);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    let (eye, there, wall_eye, wall_there) = places(c.world.map);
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
    let look = |c: &mut Client, net: &mut Net, now: &mut i64, me_at, them_at, yaw: u16| {
        net.room.place(me, me_at, yaw);
        net.room.place(other, them_at, 49_152);
        c.turn(f64::from(yaw) - c.yaw, 0.0);
        for _ in 0..8 {
            *now += 50;
            *now = net.round_trip(c, *now);
            c.spot(*now, c.room_now(*now));
        }
        c.seen(other, *now)
    };
    assert!(
        look(&mut c, &mut net, &mut now, eye, there, 16_384),
        "in front, nothing between"
    );
    // Seen a while after, then not.
    let then = now;
    assert!(c.seen(other, then + 1_000));
    assert!(!c.seen(other, then + 2_000));
    now += 2_000;
    assert!(
        !look(&mut c, &mut net, &mut now, wall_eye, wall_there, 16_384),
        "a wall between"
    );
    now += 2_000;
    assert!(
        !look(&mut c, &mut net, &mut now, eye, there, 49_152),
        "behind the player"
    );
}
