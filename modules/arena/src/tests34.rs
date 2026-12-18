//! Arena 34 on the page: a pair of Fjället's skis glides over the snow
//! as the skis of a race on Lavinen do, and is not heard as a bike's
//! tyres (granskning 0123, fynd 4).

use crate::client::Client;
use crate::sound::{cue, ground};
use arena_rules::maps::MAPS;
use arena_rules::weapons::{self, gear};
use arena_rules::{mode, wire, Phase, Setup, State, FREEZE};

/// A room on `map` with one player and no bots, and its answers to a page
/// (as `review_0094`'s).
struct Room {
    room: State,
    slot: usize,
}

impl Room {
    fn on(name: &str) -> Room {
        let map = MAPS.iter().position(|m| m.name == name).unwrap() as u8;
        let mut room = State::new();
        room.open(34);
        let slot = room
            .join_with(
                b"Prov",
                Some(Setup {
                    mode: mode::LAST,
                    map,
                    bots: 1,
                    fill: false,
                    takeover: false,
                }),
            )
            .unwrap();
        Room { room, slot }
    }

    /// The page asks at `now`, the room (its clock the page's less five
    /// seconds) takes it 20 ms later and answers, and the answer comes 20
    /// ms after that: the page's clock then.
    fn trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        self.room.advance((now - 5_000 + 20).max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        assert!(c.answer(&view[..m], now, now + 40));
        now + 40
    }

    /// Trips until the game is on.
    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = self.trip(c, 10_000);
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now = self.trip(c, now + 50);
        }
        now
    }

    /// The player on the first bike or pair of skis lying on the map,
    /// facing `yaw`.
    fn on_the_first_bike(&mut self, c: &mut Client, now: i64, yaw: u16) -> i64 {
        let d = *self
            .room
            .drops
            .iter()
            .find(|d| d.lies() && d.weapon == gear::BIKE)
            .unwrap();
        self.room.place_on(self.slot, (d.p.0, d.p.1), d.p.2, yaw);
        let mut now = self.trip(c, now + 50);
        assert!(c.pick_up(now));
        now = self.trip(c, now + 50);
        assert!(c.riding());
        c.turn(f64::from(yaw) - c.yaw, 0.0);
        self.trip(c, now + 50)
    }

    /// `n` frames of 16 ms going forward, a question asked as soon as
    /// none is on its way and answered three frames later: what was heard.
    fn forward(&mut self, c: &mut Client, mut now: i64, n: usize) -> std::vec::Vec<usize> {
        let mut heard = std::vec::Vec::new();
        let mut asked: Option<(i64, std::vec::Vec<u8>)> = None;
        for _ in 0..n {
            now += 16;
            if asked.as_ref().is_some_and(|(at, _)| now - at >= 48) {
                let (at, q) = asked.take().unwrap();
                self.room.advance((at - 5_000 + 20).max(self.room.t));
                let slot = self.slot;
                let room = &mut self.room;
                assert!(wire::read_ask(&q, |i| room.input(slot, i)));
                let mut view = [0u8; wire::MAX_VIEW];
                let m = wire::write_view(&self.room, slot as u8, &mut view);
                assert!(c.answer(&view[..m], at, now));
            }
            c.keys(now, (0, 1), false, false, false, false);
            c.place(now, 16.0);
            heard.extend(c.cues.drain(..).map(|q| q.kind));
            if asked.is_none() {
                let mut q = [0u8; wire::MAX_ASK];
                let k = c.ask(now, &mut q);
                asked = Some((now, q[..k].to_vec()));
            }
        }
        heard
    }
}

/// The best of four ways to ride off from the first bike on `map`: what
/// was heard of it, the most snow and tyres first.
fn ride_off(map: &str) -> (usize, usize, bool) {
    let snow = cue::SKID + ground::SAND;
    (0..4u16)
        .map(|k| {
            let mut r = Room::on(map);
            let mut c = Client::new();
            let now = r.playing(&mut c);
            let now = r.on_the_first_bike(&mut c, now, k << 14);
            let skis = weapons::skis(c.hand);
            let heard = r.forward(&mut c, now, 120);
            let n = |kind: usize| heard.iter().filter(|&&q| q == kind).count();
            (n(snow), n(cue::RIDE), skis)
        })
        .max_by_key(|&(snow, ride, _)| snow + ride)
        .unwrap()
}

/// Fynd 4 of granskning 0123: on a pair of Fjället's skis the page hears
/// the snow each push of the poles, as Lavinen's skis are heard (Arena
/// 33), and never a bike's tyres rolling; a bike on Staden still rolls.
#[test]
fn fjallet_s_skis_glide_over_the_snow() {
    let (snow, tyres, skis) = ride_off("Fjället");
    assert!(skis, "a pair of skis");
    assert!(snow >= 2, "{snow} pushes heard in two seconds");
    assert_eq!(tyres, 0, "tyres on skis");
    let (snow, tyres, skis) = ride_off("Staden");
    assert!(!skis);
    assert!(tyres >= 2, "{tyres} rolls of a bike");
    assert_eq!(snow, 0, "snow on Staden");
}
