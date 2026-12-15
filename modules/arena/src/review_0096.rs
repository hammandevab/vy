//! Granskning 0096 (Arena 23): the page's side of the factions, against
//! the room, tried by someone who did not write them.

use crate::client::Client;
use arena_rules::faction::{self, BARBARIANS, INFILTRATORS};
use arena_rules::geo::{M, STAND};
use arena_rules::{hap, shot, wire, Phase, State, FREEZE, SLOTS};

/// A room of one player and bots, and its answers to a page: the room's
/// clock 5 s behind the page's, 30 ms each way.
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
        // On Kanalen, where the trials here were made: a room opens on it
        // or on Fabriken by its seed (Arena 28).
        room.map = arena_rules::maps::first_for(arena_rules::mode::OUT);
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

    /// The page at the room's play, a little after it began.
    fn till_play(&mut self, c: &mut Client) -> i64 {
        let mut now = self.round_trip(c, 10_000);
        while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.round_trip(c, now);
        }
        now
    }

    /// The others stand where they are and do nothing.
    fn still(&mut self) {
        for j in 0..SLOTS {
            if j != self.slot {
                self.room.fig[j].mind.think_at = i64::MAX;
                self.room.fig[j].trigger = false;
            }
        }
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

/// An infiltrator in its shadow 12 m in front of the player: the room's
/// bots see it only within 4 m, and the page draws it as a shimmer of
/// the air. The page's own spotting (`Client::spot`), which puts those
/// the team sees on the map in the corner, does not ask about the
/// shadow, and puts it there as a red dot for the whole team.
#[test]
fn review_0096_the_map_in_the_corner_does_not_show_one_in_its_shadow() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = net.till_play(&mut c);
    net.still();
    let me = net.slot;
    let mine = net.room.fig[me].team;
    net.room.faction[usize::from(mine)] = BARBARIANS;
    net.room.faction[usize::from(1 - mine)] = INFILTRATORS;
    let other = (0..SLOTS)
        .find(|&j| net.room.fig[j].present && net.room.fig[j].team != mine)
        .expect("one of the other team");
    let (eye, there) = in_sight(net.room.map);
    // Everyone else of the team well behind, facing away.
    let mut k = 0i32;
    for j in 0..SLOTS {
        if j != me && j != other && net.room.fig[j].present {
            let at = (eye.0 - 4 * M - (k % 3) * M, eye.1 + (k / 3) * M);
            net.room.place(j, at, 49_152);
            k += 1;
        }
    }
    net.room.place(me, eye, 16_384);
    net.room.place(other, there, 49_152);
    // It has just drawn its shadow about it.
    net.room.fig[other].ability_t = net.room.t;
    assert!(net.room.shadowed(other));
    c.turn(16_384.0 - c.yaw, 0.0);
    for _ in 0..8 {
        now += 50;
        now = net.round_trip(&mut c, now);
        c.spot(now, c.room_now(now));
    }
    assert!(net.room.shadowed(other), "still in its shadow");
    assert!(
        c.world.fig[other].fx & wire::fx::SHADOW != 0,
        "the page knows"
    );
    assert!(!c.seen(other, now), "on the map in the corner");
}

/// The page and the room agree on the ability: the bar is full when the
/// play begins, X sends it, the room uses it once, and the bar empties
/// and fills again over the faction's wait.
#[test]
fn review_0096_x_uses_the_ability_once_and_the_bar_follows_the_room() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = net.till_play(&mut c);
    let me = net.slot;
    let fac = net.room.faction_of(me);
    assert!(fac < faction::COUNT, "a faction in this game");
    assert_eq!(c.faction(), fac);
    let room = c.room_now(now);
    assert_eq!(c.ability_share(room), Some(1.0));
    let used = |s: &State| {
        s.haps
            .iter()
            .filter(|h| h.kind == hap::ABILITY && usize::from(h.a) == me && h.t > 0)
            .count()
    };
    assert_eq!(used(&net.room), 0);
    // X twice in a row: once used.
    c.ability(now);
    c.ability(now + 16);
    for _ in 0..4 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    assert_eq!(used(&net.room), 1);
    let room = c.room_now(now);
    let share = c.ability_share(room).unwrap();
    assert!(share < 0.05, "{share}");
    // Pressed again before it is ready: nothing goes to the room.
    c.ability(now);
    net.round_trip(&mut c, now + 50);
    assert_eq!(used(&net.room), 1);
    assert_eq!(
        c.world.mine.ability_ready, net.room.fig[me].ability_ready,
        "the page has the room's time"
    );
}

/// A mage's fireball flies as a launcher's round in the room: it stops
/// and bursts where it meets something (`nade::flies`). The page follows
/// it between answers as it follows a grenade (`Client::fly`, where only
/// `nade::SHELL` stops), so it bounces off the floor and rolls on, and is
/// drawn lying there until the room's answer says it is gone; the case
/// `eldklot`, which has one answer only, shows it so, lying on the
/// bridge. Here the page hears nothing for a while after the fireball
/// is let go: it should lie, or be gone, where the room burst it.
#[test]
fn review_0096_the_page_stops_a_fireball_where_the_room_bursts_it() {
    use arena_rules::nade;
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = net.till_play(&mut c);
    net.still();
    let me = net.slot;
    let mine = net.room.fig[me].team;
    net.room.faction[usize::from(mine)] = faction::MAGES;
    net.room.faction[usize::from(1 - mine)] = BARBARIANS;
    // On the quay by Kanalen's north bridge, looking east along it.
    let t = M / 10;
    net.room
        .place_on(me, (-95 * t, 140 * t), 50 * M / 20, 16_384);
    net.room.fig[me].pitch = 0;
    for _ in 0..4 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    c.turn(16_384.0 - c.yaw, -c.pitch);
    for _ in 0..4 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    c.ability(now);
    for _ in 0..2 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    let k = (0..c.world.n_nades)
        .find(|&k| c.world.nades[k].kind == nade::FIREBALL)
        .expect("the page has the fireball in the air");
    // The room goes on, and the fireball bursts on the bridge.
    let t0 = net.room.t;
    net.room.advance(t0 + 1_500);
    let bang = *net
        .room
        .haps
        .iter()
        .find(|h| h.kind == hap::BANG && h.b == nade::FIREBALL)
        .expect("it burst");
    // The page, a second and a half on without an answer.
    for _ in 0..100 {
        now += 16;
        c.age(now, 0.016);
    }
    let d = c.nade_drawn(k, c.room_now(now));
    let off = (
        d[0] - crate::client::m(i64::from(bang.at.0)),
        d[2] - crate::client::m(i64::from(bang.at.1)),
    );
    let far = libm::sqrtf(off.0 * off.0 + off.1 * off.1);
    assert!(
        far < 1.0,
        "the page has it {far:.1} m from where it burst (lying: {})",
        c.nade_lies(k)
    );
}
