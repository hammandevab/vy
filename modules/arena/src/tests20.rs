//! Arena 20: the sprint, the slide and the climb on the page.

use crate::client::Client;
use arena_rules::geo::{M, P, STAND};
use arena_rules::maps::MAPS;
use arena_rules::motion::{Motion, SLIDE_MS, SPRINT_SPEED};
use arena_rules::weapons::{self, gear};
use arena_rules::{mode, want_of, wire, Input, Phase, Setup, State, FREEZE};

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
        room.open(20);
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

    /// The player stands at a place on Staden from which it can sprint
    /// `ms` east with its pistol with nothing in its way, facing east,
    /// and the page has the room's word for it.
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

/// The page sprints at once when its key is pressed going forward, and
/// slides at once when the player presses the duck twice quickly in the
/// sprint (Arena 21), before the room has a word of either; and once the
/// room has taken every move the two agree to the unit. The first press
/// ends the sprint, and the slide is from the run.
#[test]
fn the_page_sprints_and_slides_as_the_room_will() {
    let mut r = Room::new();
    let mut c = Client::new();
    let now = r.playing(&mut c);
    let (mut now, _) = r.at_an_open_run(&mut c, now, 1_500);
    let (mut sprinted, mut slid) = (false, false);
    for k in 0..90 {
        now += 16;
        let sprint = k == 2;
        let duck = k == 38 || (40..55).contains(&k);
        if k == 40 {
            c.ask_slide();
        }
        c.keys(now, (1, 0), false, duck, false, sprint);
        c.place(now, 16.0);
        let room = c.room_now(now);
        let m = c.my_motion(room);
        if (3..38).contains(&k) {
            assert!(m.sprint, "frame {k}: {m:?}");
            sprinted = true;
        }
        if k == 40 {
            assert!(m.sliding_at(room), "frame {k}: the slide at once, {m:?}");
            slid = true;
        }
        if k % 3 == 0 {
            now = r.trip(&mut c, now);
        }
    }
    assert!(sprinted && slid);
    assert!(!c.sprint, "after a slide the sprint is asked for afresh");
    c.keys(now, (0, 0), false, false, false, false);
    for _ in 0..4 {
        now += 40;
        now = r.trip(&mut c, now);
    }
    let room_now = c.room_now(now);
    r.room.advance(room_now);
    assert_eq!(c.my_body(room_now), r.room.body_at(r.slot, room_now));
    assert_eq!(
        c.my_motion(room_now),
        r.room.fig[r.slot].motion.settled(room_now)
    );
}

/// When the breath runs out the page stops asking for a sprint, and it
/// asks for none while the trigger is held, walking, or going back.
#[test]
fn the_page_asks_for_a_sprint_only_when_it_can_have_one() {
    let mut r = Room::new();
    let mut c = Client::new();
    let now = r.playing(&mut c);
    let (mut now, _) = r.at_an_open_run(&mut c, now, 1_500);
    let t = r.room.t;
    r.room.fig[r.slot].motion = Motion {
        stamina: 700,
        since: t,
        ..Motion::REST
    };
    now = r.trip(&mut c, now + 20);
    c.keys(now, (1, 0), false, false, false, true);
    assert!(c.sprint);
    for _ in 0..60 {
        now += 16;
        c.keys(now, (1, 0), false, false, false, false);
        c.place(now, 16.0);
        now = r.trip(&mut c, now);
    }
    assert!(!c.sprint, "no breath, no sprint asked for");
    assert!(!r.room.fig[r.slot].motion.sprint);
    // Walking, going back, or the trigger held: none asked for.
    for (go, walking, trigger) in [
        ((1, 0), true, false),
        ((-1, 0), false, false),
        ((1, 0), false, true),
    ] {
        c.trigger(trigger);
        c.keys(now, go, walking, false, false, true);
        assert!(!c.sprint, "{go:?} {walking} {trigger}");
        c.trigger(false);
    }
}

/// A sprint shows: the page's own weapon is carried low in it, and a
/// figure that slides is drawn sitting low (`rig::pose`).
#[test]
fn a_sprint_and_a_slide_are_seen() {
    use crate::rig::{pose, Hold, Stance};
    use crate::three::run_pose;
    let m = Motion {
        sprint: true,
        since: 0,
        ..Motion::REST
    };
    assert_eq!(run_pose(&m, 0), (0.0, 0.0));
    assert_eq!(run_pose(&m, 500), (1.0, 0.0));
    let sliding = Motion {
        sprint: false,
        slide: 1_000,
        since: 1_000,
        ..Motion::REST
    };
    let (_, s) = run_pose(&sliding, 1_000 + SLIDE_MS / 2);
    assert_eq!(s, 1.0);
    let still = |sprint: f32, slide: f32| Stance {
        speed: 4.0,
        heading: 0.0,
        stride: 0.5,
        low: 0.0,
        air: 0.0,
        rise: 0.0,
        landed: 10_000.0,
        pitch: 0.0,
        hold: Hold::Long,
        fired: 10_000.0,
        hurt: 10_000.0,
        reloading: false,
        out: -1.0,
        t: 0.0,
        sprint,
        slide,
    };
    let hips = |s: &Stance| pose(s).parts[0].1[7];
    let gun = |s: &Stance| pose(s).weapon[7];
    assert!(
        hips(&still(0.0, 1.0)) < hips(&still(0.0, 0.0)) - 0.4,
        "a slide sits low"
    );
    assert!(
        gun(&still(1.0, 0.0)) < gun(&still(0.0, 0.0)) - 0.05,
        "a sprint carries it low"
    );
}

/// On a bike back goes at half the speed (granskning 0088, fynd 8), and
/// sideways at full speed, skidding (Arena 21: the owner wants to strafe).
#[test]
fn a_bike_goes_back_slowly_and_sideways_in_full() {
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
    assert!(c.pick_up(now));
    now = r.trip(&mut c, now + 50);
    assert!(c.riding());
    c.keys(now, (0, 1), false, false, false, false);
    let q: Vec<Input> = c.queue_for_tests();
    let last = q.iter().rev().find_map(|i| match *i {
        Input::Move {
            moving, walking, ..
        } => Some((moving, walking)),
        _ => None,
    });
    assert_eq!(last, Some((true, false)), "sideways: as fast as forward");
    c.keys(now + 16, (-1, 0), false, false, false, false);
    let q: Vec<Input> = c.queue_for_tests();
    let last = q.iter().rev().find_map(|i| match *i {
        Input::Move {
            moving, walking, ..
        } => Some((moving, walking)),
        _ => None,
    });
    assert_eq!(last, Some((true, true)), "back: slowly");
}

/// A jump against an edge climbs it on the page at once, as the room
/// will: the page's own figure is up on it before the room has a word of
/// the jump, and once the room has taken it the two agree to the unit.
#[test]
fn the_page_climbs_as_the_room_will() {
    use arena_rules::geo::JUMP;
    let mut r = Room::new();
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let g = r.room.ground();
    let map = &MAPS[usize::from(staden())];
    let w = r.room.fig[r.slot].weapon();
    let mut found = None;
    'all: for s in map.solids {
        let h = s.z1;
        if s.z0 > M / 2 || h <= 120 * M / 100 || h > 180 * M / 100 {
            continue;
        }
        for dir in [0u8, 64, 128, 192] {
            let d = want_of(w, dir, true, false, false, false).d[0];
            let back = |v: i32, lo: i32, hi: i32| -> i32 {
                if v > 0 {
                    lo - 9 * M / 10
                } else if v < 0 {
                    hi + 9 * M / 10
                } else {
                    (lo + hi) / 2
                }
            };
            let p = (back(d.0, s.x0, s.x1), back(d.1, s.y0, s.y1));
            let b = g.stand(p, 0);
            if b.z == 0 && g.fits(p, 0, STAND) && g.leap_speed(&b, d) != JUMP {
                found = Some((p, h, dir));
                break 'all;
            }
        }
    }
    let (p, h, dir) = found.expect("an edge to climb on Staden");
    let yaw = u16::from(dir) << 8;
    r.room.place_on(r.slot, p, 0, yaw);
    now = r.trip(&mut c, now + 50);
    c.turn(f64::from(yaw) - c.yaw, 0.0);
    let mut up = false;
    for k in 0..60 {
        now += 16;
        c.keys(now, (1, 0), false, false, k == 1, false);
        c.place(now, 16.0);
        let b = c.my_body(c.room_now(now));
        up |= !b.air && b.z >= h;
        // The room hears of it only after a while.
        if k >= 30 && k % 3 == 0 {
            now = r.trip(&mut c, now);
        }
    }
    assert!(up, "up on the edge before the room's word");
    c.keys(now, (0, 0), false, false, false, false);
    for _ in 0..4 {
        now += 40;
        now = r.trip(&mut c, now);
    }
    let room_now = c.room_now(now);
    r.room.advance(room_now);
    assert_eq!(c.my_body(room_now), r.room.body_at(r.slot, room_now));
}
