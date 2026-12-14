//! Granskning 0092 (PR 47, Arena 20): the page's sprint, slide and climb
//! against the room's, tried by someone who did not write them.

use crate::client::Client;
use arena_rules::geo::{M, P, STAND};
use arena_rules::maps::MAPS;
use arena_rules::motion::{Motion, SPRINT_SPEED, START_BREATH};
use arena_rules::weapons;
use arena_rules::{mode, want_of, wire, Phase, Setup, State, FREEZE};

fn staden() -> u8 {
    MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

/// A room on Staden with one player and no bots, and its answers to a
/// page (as the author's `tests20`, with the trip's way split in two).
struct Room {
    room: State,
    slot: usize,
}

impl Room {
    fn new() -> Room {
        let mut room = State::new();
        room.open(92);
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

    /// Trips until the room is in the freeze before the round.
    fn in_freeze(&mut self, c: &mut Client) -> i64 {
        let mut now = 10_000;
        now = self.trip(c, now);
        while c.world.phase != Phase::Freeze {
            now += 50;
            now = self.trip(c, now);
        }
        now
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

    /// The player stands where it can sprint `ms` east with nothing in
    /// its way, facing east, and the page has the room's word for it.
    fn at_an_open_run(&mut self, c: &mut Client, now: i64, ms: i64) -> (i64, P) {
        let g = self.room.ground();
        let dir = 64u8;
        let w = self.room.fig[self.slot].weapon();
        let m = Motion {
            sprint: true,
            ..Motion::REST
        };
        let want = m.want(0, w, want_of(w, dir, true, false, false, false));
        let far = i64::from(weapons::get(w).speed) * i64::from(SPRINT_SPEED) / 1000 * ms;
        let map = &MAPS[usize::from(staden())];
        let mut found = None;
        'all: for j in 0..(map.hy / (2 * M)) {
            for i in 0..(map.hx / (2 * M)) {
                let p = (-map.hx + 3 * M + 4 * i * M, -map.hy + 3 * M + 4 * j * M);
                let b = g.stand(p, 0);
                if b.z == 0 && g.fits(p, 0, STAND) {
                    let e = g.walk(b, &want, ms + 1_000);
                    let d = arena_rules::geo::dist2(b.p, e.p);
                    if !e.air && e.z == 0 && d >= (far * 15 / 10).pow(2) {
                        found = Some(p);
                        break 'all;
                    }
                }
            }
        }
        let p = found.expect("an open run on Staden");
        let yaw = u16::from(dir) << 8;
        self.room.place_on(self.slot, p, 0, yaw);
        let now = self.trip(c, now + 50);
        c.turn(f64::from(yaw) - c.yaw, 0.0);
        (now, p)
    }
}

/// Fynd 3. A player who jumps in a sprint and ducks in the air: the
/// page slides at once, low and fast, and the skid is heard; the room,
/// which has the figure in the air, ends the sprint and slides not. The
/// page assumes the figure stands on the ground (`Client::my_wants`
/// passes `grounded = true` to `Motion::take`). When the room has taken
/// the moves the page's figure is set back: what it showed did not
/// happen.
#[test]
#[ignore = "granskning 0092, fynd 3"]
fn review_0092_a_duck_in_the_air_in_a_sprint_is_the_same_on_the_page_and_in_the_room() {
    let mut r = Room::new();
    let mut c = Client::new();
    let now = r.playing(&mut c);
    let (mut now, _) = r.at_an_open_run(&mut c, now, 2_000);
    // Sprint, and the room has it.
    for k in 0..12 {
        now += 16;
        c.keys(now, (1, 0), false, false, false, k == 1);
        c.place(now, 16.0);
        if k % 3 == 0 {
            now = r.trip(&mut c, now);
        }
    }
    assert!(r.room.fig[r.slot].motion.sprint);
    // Jump, and the room has that too.
    now += 16;
    c.keys(now, (1, 0), false, false, true, false);
    c.place(now, 16.0);
    now = r.trip(&mut c, now);
    for _ in 0..4 {
        now += 16;
        c.keys(now, (1, 0), false, false, false, false);
        c.place(now, 16.0);
    }
    now = r.trip(&mut c, now);
    assert!(r.room.fig[r.slot].body(r.room.t).air, "in the air");
    // Duck in the air, the room not told yet: what the page shows.
    now += 16;
    c.keys(now, (1, 0), false, true, false, false);
    c.place(now, 16.0);
    let at = c.room_now(now) + 30;
    let shown = c.my_motion(at);
    // The room takes it.
    now = r.trip(&mut c, now + 16);
    r.room.advance(at.max(r.room.t));
    let room = r.room.fig[r.slot].motion.settled(at);
    assert_eq!(
        shown.sliding_at(at),
        room.sliding_at(at),
        "the page showed {shown:?}, the room has {room:?}"
    );
    let _ = now;
}

/// Fynd 4. With less than half a second of breath a press of V is a
/// sprint the room does not begin (`START_BREATH`); the page keeps
/// asking for it (it stops only at no breath at all), and the room
/// keeps the wish. When the breath is there the sprint does not begin:
/// it begins at the next move the page happens to send, a turn of the
/// mouse seconds later. The same for V in the freeze before a round.
#[test]
#[ignore = "granskning 0092, fynd 4"]
fn review_0092_a_sprint_asked_for_too_early_begins_when_it_can_or_is_not_asked_for() {
    let mut r = Room::new();
    let mut c = Client::new();
    let now = r.playing(&mut c);
    let (mut now, _) = r.at_an_open_run(&mut c, now, 2_000);
    let t = r.room.t;
    r.room.fig[r.slot].motion = Motion {
        stamina: 300,
        since: t,
        ..Motion::REST
    };
    now = r.trip(&mut c, now + 20);
    let room_t = r.room.t;
    assert!(r.room.fig[r.slot].motion.stamina_at(room_t) < START_BREATH);
    // V with forward held, then forward held straight on for 3.5 s.
    c.keys(now, (1, 0), false, false, false, true);
    for _ in 0..70 {
        now += 50;
        c.keys(now, (1, 0), false, false, false, false);
        c.place(now, 50.0);
        now = r.trip(&mut c, now);
    }
    let f = &r.room.fig[r.slot];
    let breath = f.motion.stamina_at(r.room.t);
    assert!(breath >= START_BREATH + 500, "{breath}");
    // Neither asked for any longer, nor a sprint: one of the two.
    assert!(
        !c.sprint || f.motion.sprint,
        "the page still asks ({}), the room keeps the wish ({}) and does not sprint with \
         {breath} of breath",
        c.sprint,
        f.sprint
    );
}

/// Fynd 4, in the freeze: V pressed with forward held while the round
/// has not begun is a wish the room keeps; when the round begins no
/// sprint begins until the page happens to send a move.
#[test]
#[ignore = "granskning 0092, fynd 4"]
fn review_0092_a_sprint_asked_for_in_the_freeze_begins_with_the_round_or_is_not_asked_for() {
    let mut r = Room::new();
    let mut c = Client::new();
    let mut now = r.in_freeze(&mut c);
    c.keys(now, (1, 0), false, false, false, true);
    let asked = c.sprint;
    while c.room_now(now) < FREEZE + 1_500 {
        now += 50;
        c.keys(now, (1, 0), false, false, false, false);
        c.place(now, 50.0);
        now = r.trip(&mut c, now);
    }
    assert_eq!(c.world.phase, Phase::Play);
    let f = &r.room.fig[r.slot];
    assert!(
        !c.sprint || f.motion.sprint,
        "asked in the freeze: {asked}; a second into the round the page still asks ({}), \
         the room keeps the wish ({}) and does not sprint",
        c.sprint,
        f.sprint
    );
}
