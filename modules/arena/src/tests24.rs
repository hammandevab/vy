//! The owner's list of 14 December: the eye follows whoever put the
//! player out, and the ears ring after a blast near by or a hard fight.

use crate::client::{Client, DEAF_MS, KILLER_MS, LOUD_SHOTS};
use crate::sound::cue;
use arena_rules::geo::M;
use arena_rules::maps::MAPS;
use arena_rules::{hap, mode, nade, wire, Hap, Phase, Setup, State, FREEZE, HAPS, SLOTS};

/// A room on Kanalen with the player, one of its team and two of the
/// other, and its answers to a page.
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

    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = 10_000;
        now = self.trip(c, now);
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.trip(c, now);
        }
        now
    }

    /// A happening in the room now, as the room would have it.
    fn happen(&mut self, kind: u8, a: u8, b: u8, c: u8, at: (i32, i32, i32)) {
        let k = self.room.hap_seq as usize % HAPS;
        self.room.haps[k] = Hap {
            t: self.room.t,
            kind,
            a,
            b,
            c,
            at,
        };
        self.room.hap_seq += 1;
    }
}

#[test]
fn the_eye_follows_whoever_put_the_player_out_for_a_while() {
    let mut net = Room::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    let team = net.room.fig[me].team;
    let foe = (0..SLOTS)
        .find(|&j| net.room.fig[j].present && net.room.fig[j].team != team)
        .unwrap();
    let mate = (0..SLOTS)
        .find(|&j| j != me && net.room.fig[j].present && net.room.fig[j].team == team)
        .unwrap();
    net.room.fig[me].alive = false;
    net.room.fig[me].hp = 0;
    net.happen(
        hap::OUT,
        foe as u8,
        me as u8,
        arena_rules::weapons::PISTOL,
        (0, 0, 0),
    );
    now = net.trip(&mut c, now + 50);
    assert_eq!(c.followed(), Some(foe), "the one who put it out");
    // A while on, its own team.
    let until = now + KILLER_MS + 200;
    while now < until {
        now = net.trip(&mut c, now + 100);
    }
    assert_eq!(c.followed(), Some(mate), "then its own team");
    // Chosen sooner, the player's choice holds.
    net.happen(
        hap::OUT,
        foe as u8,
        me as u8,
        arena_rules::weapons::PISTOL,
        (0, 0, 0),
    );
    now = net.trip(&mut c, now + 50);
    assert_eq!(c.followed(), Some(foe));
    c.follow_next(false);
    net.trip(&mut c, now + 50);
    assert_eq!(c.followed(), Some(mate), "the player chose");
}

#[test]
fn a_blast_near_by_rings_the_ears_and_one_far_off_does_not() {
    let mut net = Room::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    let p = net.room.fig[me].pos(net.room.t);
    let z = net.room.fig[me].body(net.room.t).z;
    // Thirty metres off: nothing.
    net.happen(hap::BANG, me as u8, nade::HE, 0, (p.0 + 30 * M, p.1, z));
    c.cues.clear();
    now = net.trip(&mut c, now + 50);
    assert_eq!(c.deafness(now), 0.0);
    assert!(c.cues.iter().all(|q| q.kind != cue::DEAF));
    // Two metres off: it rings, and dies away.
    net.happen(hap::BANG, me as u8, nade::HE, 0, (p.0 + 2 * M, p.1, z));
    now = net.trip(&mut c, now + 50);
    assert!(c.deafness(now) > 0.6, "{}", c.deafness(now));
    assert!(c.cues.iter().any(|q| q.kind == cue::DEAF && q.at.is_none()));
    assert_eq!(c.deafness(now + DEAF_MS + 100), 0.0, "over");
}

#[test]
fn a_hard_fight_about_the_player_rings_its_ears_a_little() {
    let mut net = Room::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    for _ in 0..LOUD_SHOTS {
        let p = net.room.fig[me].pos(net.room.t);
        net.happen(
            hap::SHOT,
            me as u8,
            arena_rules::NOBODY,
            arena_rules::weapons::RIFLE,
            (p.0 + 10 * M, p.1, M),
        );
        now = net.trip(&mut c, now + 100);
    }
    let d = c.deafness(now);
    assert!(d > 0.2 && d < 0.5, "{d}");
}
