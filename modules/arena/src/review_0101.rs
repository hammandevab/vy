//! Granskning 0101 (Arena 24, grenen cykeln): the page's side of a bike
//! left rolling, tried by someone who did not write it. A test marked
//! `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0101-cykeln.md`.

use crate::client::Client;
use crate::models::metres;
use arena_rules::drops::{Drop, DROPS};
use arena_rules::geo::{M, STAND};
use arena_rules::maps::MAPS;
use arena_rules::nade::{Nade, BEAT, BIKE_ROLL};
use arena_rules::weapons::{self, gear};
use arena_rules::{mode, wire, Phase, Setup, State, FREEZE};

/// A room on Kanalen with the player and three others, and its answers
/// to a page (as `tests24::Room`).
struct Room {
    room: State,
    slot: usize,
}

impl Room {
    fn new() -> Room {
        let mut room = State::new();
        room.open(24);
        let kanalen = MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8;
        let slot = room
            .join_with(
                b"Prov",
                Some(Setup {
                    mode: mode::OUT,
                    map: kanalen,
                    bots: 1,
                    fill: false,
                    takeover: false,
                }),
            )
            .unwrap();
        for name in [b"Bo", b"Cy", b"Di"] {
            room.join(name).unwrap();
        }
        Room { room, slot }
    }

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

    /// The room's word as it is now, without taking it on.
    fn tell(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, self.slot as u8, &mut view);
        let back = now + 40;
        assert!(c.answer(&view[..m], now, back));
        back
    }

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

/// A bike rolling east at full speed from `p`, of the player's.
fn rolling_from(s: &State, me: usize, p: (i32, i32)) -> Nade {
    let v = arena_rules::step_of(64, weapons::BIKE_SPEED);
    Nade {
        kind: BIKE_ROLL,
        by: me as u8,
        team: s.fig[me].team,
        id: 77,
        p: (p.0, p.1, 0),
        v: (v.0, v.1, 2),
        step_at: s.t + BEAT,
        fuse: i64::MAX,
    }
}

/// Fynd 4. A bike rolling at a wall a few decimetres off: the room stops
/// it at the wall and lays it there. The page takes it on between the
/// room's words straight along the floor, whatever is in the way
/// (`Client::fly`), so until the next answer it draws the bike going on
/// into the wall: here 120 ms after the room's word, a round trip that
/// is not long, it draws the bike 0.73 m past where the room has it.
#[test]
#[ignore = "fynd 4: between the room's words the page rolls a bike into a wall"]
fn review_0101_the_page_does_not_roll_a_bike_into_a_wall() {
    let mut r = Room::new();
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let me = r.slot;
    // A place on the floor, well away from everyone, from which the room
    // rolls a bike east into a wall and lays it within a metre.
    let g = r.room.ground();
    let map = &MAPS[usize::from(r.room.map)];
    let far = |s: &State, p: (i32, i32)| {
        s.fig.iter().filter(|f| f.present).all(|f| {
            let q = f.pos(s.t);
            (i64::from(q.0 - p.0))
                .abs()
                .max((i64::from(q.1 - p.1)).abs())
                > i64::from(6 * M)
        })
    };
    let mut found = None;
    'search: for y in (-map.hy + 2 * M..map.hy - 2 * M).step_by((M / 4) as usize) {
        for x in (-map.hx + 2 * M..map.hx - 2 * M).step_by((M / 4) as usize) {
            if g.support((x, y), 0) != 0 || !g.fits((x, y), 0, STAND) || !far(&r.room, (x, y)) {
                continue;
            }
            let mut s = r.room.clone();
            s.nades[0] = rolling_from(&s, me, (x, y));
            s.drops = [Drop::NONE; DROPS];
            s.advance(s.t + 1_000);
            let lies = s.drops.iter().find(|d| d.lies() && d.weapon == gear::BIKE);
            if let Some(d) = lies {
                let went = d.p.0 - x;
                if (M / 4..M / 2).contains(&went) && d.p.1 == y {
                    found = Some((x, y));
                    break 'search;
                }
            }
        }
    }
    let (x, y) = found.expect("a wall to roll into");
    now = r.trip(&mut c, now + 50);
    let n = rolling_from(&r.room, me, (x, y));
    r.room.nades[0] = n;
    now = r.tell(&mut c, now + 10);
    assert_eq!(c.world.n_nades, 1);
    let n = c.world.nades[0];
    assert_eq!(n.kind, BIKE_ROLL);
    // The page's frames, with no answer, on to 120 ms after its word.
    let at = n.step_at + 5 * BEAT;
    let mut t = now;
    while c.room_now(t) < at + BEAT {
        t += 16;
        c.age(t, 16.0);
    }
    let drawn = c.nade_drawn(0, at);
    // Where the room has it then.
    r.room.advance(at);
    let room_x = if r.room.nades[0].kind == BIKE_ROLL {
        r.room.nades[0].p.0
    } else {
        r.room
            .drops
            .iter()
            .find(|d| d.lies() && d.weapon == gear::BIKE && usize::from(d.by) == me)
            .expect("the room laid it")
            .p
            .0
    };
    let past = drawn[0] - metres(room_x);
    assert!(
        past < 0.15,
        "the page draws the bike {past:.2} m past where the room has it, into the wall"
    );
}
