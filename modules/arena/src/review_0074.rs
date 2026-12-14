//! Granskning 0074 (Arena 12 och 13): the page's side of the sounds, and
//! the grid that its models of the looks are built through.
//!
//! Written by the reviewer of PR 26, who did not write the code. A test
//! that is red on the branch as reviewed is ignored and names its finding
//! in `docs/reviews/0074-arena-ljud-banor.md`.

use crate::client::Client;
use crate::models::Grid;
use crate::sound::cue;
use alloc::vec::Vec;
use arena_rules::geo::{Solid, M, STAND};
use arena_rules::{hap, weapons, wire, Hap, Phase, State, FREEZE, HAPS, NOBODY, SLOTS};

/// A room with the page's player in it, and the way to it and back: an
/// answer 30 ms each way, the page's clock 5 s ahead of the room's (as
/// the page's own tests have it).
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

    /// A shot of `a`'s with weapon `c` that ended at `at` (the room's
    /// units), in `b` or in nothing, as the room says it.
    fn shot(&mut self, a: usize, b: u8, c: u8, at: (i32, i32, i32)) {
        let room = &mut self.room;
        let seq = room.hap_seq;
        room.haps[seq as usize % HAPS] = Hap {
            t: room.t,
            kind: hap::SHOT,
            a: a as u8,
            b,
            c,
            at,
        };
        room.hap_seq += 1;
    }
}

/// Fynd 3. A bullet heard going past (Arena 12) is one that passes near
/// the ear, "not the one that ends before it comes to the ear, and not
/// the one that hits the player" (`docs/notes/arena-12.md`, EXEMPEL.md).
/// But the page tries every shot of another's for it, also one that ended
/// in the player, and tells it only by where its line passes nearest the
/// ear. From level ground a hit ends in the side of the figure towards
/// the shooter, before the ear, and is not heard; but from above (a
/// container, a loft, the catwalk, a tower) a hit in the stomach or the
/// chest passes half a metre from the ear just before its end, and the
/// player hears it whiz past as it hits. (The author's test has the hit
/// end in the ear itself.) Here another stands on something 5 m up on
/// the room's map and shoots down at the player 5 m off along the floor,
/// the hits where the room finds them; a miss a metre over the ear is
/// heard, as it should be.
#[test]
fn review_0074_a_bullet_that_hits_the_player_is_not_heard_going_past() {
    let span = 5 * M;
    // A map of the two teams with something to stand on, 2 to 6 m up,
    // and open floor 5 m from it along x, nothing between the eye up
    // there and the chest down here.
    let mut found = None;
    'maps: for k in 0..4u8 {
        let map = arena_rules::maps::get(k);
        let g = map.ground();
        let open = |q: (i32, i32)| g.stand(q, 0).z == 0 && g.fits(q, 0, STAND);
        for s in map.solids {
            if s.z1 < 2 * M || s.z1 > 6 * M || s.x1 - s.x0 < 2 * M || s.y1 - s.y0 < 2 * M {
                continue;
            }
            let q = ((s.x0 + s.x1) / 2, (s.y0 + s.y1) / 2);
            if g.stand(q, s.z1).z != s.z1 || !g.fits(q, s.z1, STAND) {
                continue;
            }
            let p = (q.0 - span, q.1);
            let eye = (i64::from(q.0), i64::from(q.1), i64::from(s.z1 + 3 * M / 2));
            let chest = (i64::from(p.0), i64::from(p.1), i64::from(6 * M / 5));
            if open(p) && arena_rules::shot::clear(&g, eye, chest) {
                found = Some((k, q, s.z1, p));
                break 'maps;
            }
        }
    }
    let (k, q, top, p) = found.expect("something to stand on with open floor before it");
    let mut net = Net::new(3);
    net.room.map = k;
    // (And what of it is gone as a round begins, Arena 22.)
    net.room.gone = arena_rules::maps::get(k).unbuilt();
    let mut c = Client::new();
    let mut now = net.round_trip(&mut c, 10_000);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    assert_eq!(c.world.map, k);
    let me = net.slot;
    let other = (0..SLOTS)
        .find(|&j| j != me && net.room.fig[j].present && net.room.fig[j].alive)
        .expect("another in the room");
    for j in 0..SLOTS {
        if j != me {
            net.room.fig[j].mind.think_at = i64::MAX;
            net.room.fig[j].trigger = false;
        }
    }
    // The other up there faces the player 5 m to its -x.
    net.room.place(me, p, 16_384);
    net.room.place_on(other, q, top, 49_152);
    // The page's frames, as it draws them: an answer every third.
    for k in 0..90 {
        now += 16;
        c.place(now, 16.0);
        if k % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
    }
    assert!(c.alive());
    let whizzes = |c: &mut Client| c.cues.iter().filter(|q| q.kind == cue::WHIZ).count();
    // A miss a metre over the player's ear, on its way down to the
    // floor two metres behind the player.
    let eye = f64::from(top + 3 * M / 2);
    let over = f64::from(13 * M / 5);
    let past = 2 * M;
    let z = eye + (over - eye) * f64::from(span + past) / f64::from(span);
    c.cues.clear();
    net.shot(other, NOBODY, weapons::RIFLE, (p.0 - past, p.1, z as i32));
    now = net.round_trip(&mut c, now + 40);
    assert_eq!(
        whizzes(&mut c),
        1,
        "a miss over the ear is heard going past"
    );
    // Hits, as the room finds them: the line from the eye up there to
    // the player's legs, hips and chest, where it first meets the figure
    // (`shot::ray_figure`, the body a standing cylinder).
    let o = arena_rules::shot::eye_of(&net.room.fig[other].b);
    let feet = net.room.fig[me].b;
    let mut heard = Vec::new();
    for aim in [M / 2, 9 * M / 10, 6 * M / 5] {
        let to = (
            i64::from(feet.p.0),
            i64::from(feet.p.1),
            i64::from(feet.z + aim),
        );
        let d = (
            (to.0 - o.0) as i32,
            (to.1 - o.1) as i32,
            (to.2 - o.2) as i32,
        );
        let (t, zone) =
            arena_rules::shot::ray_figure(o, d, &feet).expect("the line meets the figure");
        let end = t.at(o, d);
        c.cues.clear();
        net.shot(
            other,
            me as u8,
            weapons::RIFLE,
            (end.0 as i32, end.1 as i32, end.2 as i32),
        );
        now = net.round_trip(&mut c, now + 40);
        heard.push((
            aim * 100 / M,
            zone,
            end.2 * 100 / i64::from(M),
            whizzes(&mut c),
        ));
    }
    assert!(
        heard.iter().all(|h| h.3 == 0),
        "shots from {} m up that ended in the player are heard whizzing past it (aimed at cm, \
         where, cm up where it went in, whizzes): {heard:?}",
        top / M
    );
}

/// Arena 13's grid (`models::Grid`) is to give exactly the models the
/// look's solids gave when each was tried against every other: every
/// solid that touches another must be among those in its squares, in
/// the order of the list and once. The author's test holds that on the
/// maps there are; here on maps that are not, made to try the grid's
/// edges: solids far into the negative and the positive, corners on the
/// lines between squares and a unit either side of them, solids that
/// only touch (a face, an edge, a corner) across a line, flat solids,
/// and solids that span many squares. (Green.)
#[test]
fn review_0074_the_grid_finds_every_solid_that_touches_another_anywhere() {
    struct Dice(u64);
    impl Dice {
        fn below(&mut self, n: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % n
        }
    }
    let cell = 8 * M;
    let mut dice = Dice(0x0074);
    let mut out = Vec::new();
    let mut pairs = 0usize;
    for round in 0..400 {
        // Where the grid begins: the least corner among the solids.
        let o = (-(dice.below(300) as i32) * M, -(dice.below(300) as i32) * M);
        let coord = |d: &mut Dice, o: i32| -> i32 {
            let line = o + d.below(30) as i32 * cell;
            match d.below(5) {
                0 => line,
                1 => line + 1,
                2 => line - 1,
                3 => line + d.below(cell as u64) as i32,
                _ => line + cell / 2,
            }
            .max(o)
        };
        let n = 2 + dice.below(80) as usize;
        let mut all: Vec<Solid> = Vec::with_capacity(n + 1);
        // One at the least corner, so that the grid begins there.
        all.push(Solid {
            x0: o.0,
            y0: o.1,
            x1: o.0 + M,
            y1: o.1 + M,
            z0: 0,
            z1: M,
            look: 0,
        });
        while all.len() < n {
            let (x0, y0) = (coord(&mut dice, o.0), coord(&mut dice, o.1));
            let w = match dice.below(4) {
                0 => 0,
                1 => 1 + dice.below(M as u64) as i32,
                2 => cell,
                _ => dice.below(5 * cell as u64) as i32,
            };
            let h = match dice.below(3) {
                0 => 0,
                _ => dice.below(4 * cell as u64) as i32,
            };
            let z0 = dice.below(3) as i32 * M;
            let s = Solid {
                x0,
                y0,
                x1: x0 + w,
                y1: y0 + h,
                z0,
                z1: z0 + dice.below(2) as i32 * M,
                look: (round % 7) as u8,
            };
            all.push(s);
            // And one that only touches it, across its +x or +y face or
            // at a corner.
            if dice.below(2) == 0 {
                let (tx, ty) = match dice.below(3) {
                    0 => (s.x1, s.y0),
                    1 => (s.x0, s.y1),
                    _ => (s.x1, s.y1),
                };
                all.push(Solid {
                    x0: tx,
                    y0: ty,
                    x1: tx + dice.below(2 * cell as u64) as i32,
                    y1: ty + dice.below(2 * cell as u64) as i32,
                    z0: s.z1,
                    z1: s.z1 + M,
                    look: 1,
                });
            }
        }
        let grid = Grid::of(&all, &[]);
        for s in &all {
            grid.about(s, &mut out);
            assert!(
                out.windows(2).all(|w| w[0] < w[1]),
                "round {round}: in order, once"
            );
            for (j, t) in all.iter().enumerate() {
                let touches = t.x0 <= s.x1
                    && t.x1 >= s.x0
                    && t.y0 <= s.y1
                    && t.y1 >= s.y0
                    && t.z0 <= s.z1
                    && t.z1 >= s.z0;
                if touches {
                    pairs += 1;
                    assert!(
                        out.contains(&(j as u16)),
                        "round {round}: {t:?} touches {s:?} and is not in its squares"
                    );
                }
            }
        }
    }
    assert!(pairs > 10_000, "{pairs}");
}

/// Fynd 2. A step sounds of what the foot comes down on (Arena 12): on
/// the floor of the other maps "stone and asphalt", or sand, as the
/// theme lays it (`sound::ground_of`, EXEMPEL.md). But the open floor of
/// any map under a roof or a floor is taken for boards (`roofed`): meant
/// for the ground floor of Byn's houses, it is so under every roof on
/// every map: on Hamnen, Lagret and Borgen, where the floor under the
/// roof is asphalt or sand, the player hears boards (and so does a shot
/// into that floor, `Client::impact`). Here the player walks 5 m on the
/// open floor under a roof on each map of the two teams that has one.
#[test]
fn review_0074_a_step_under_a_roof_on_the_teams_maps_sounds_of_their_floor() {
    use crate::sound::{ground, ground_of};
    use arena_rules::maps::{self, look};
    let step = M / 4;
    let mut heard = Vec::new();
    // (The maps of two teams: the first six until Arena 19, Kanalen and
    // Varvet since.)
    for k in (0..maps::MAPS.len() as u8).filter(|&k| !maps::get(k).plays(arena_rules::mode::LAST)) {
        let map = maps::get(k);
        let g = map.ground();
        // Open floor under a roof: nothing under the feet, a roof over
        // the head, room to stand, for 5 m ahead.
        let is = |q: (i32, i32)| {
            g.stand(q, 0).z == 0
                && g.underfoot(q, 0).is_none()
                && g.fits(q, 0, STAND)
                && g.above(q, STAND) == Some(look::ROOF)
        };
        let mut run = None;
        'find: for x in (-map.hx..map.hx).step_by(M as usize / 2) {
            for y in (-map.hy..map.hy).step_by(M as usize / 2) {
                for (yaw, d) in [
                    (0u16, (0, 1)),
                    (16_384, (1, 0)),
                    (32_768, (0, -1)),
                    (49_152, (-1, 0)),
                ] {
                    if (0..=20).all(|i| is((x + d.0 * i * step, y + d.1 * i * step))) {
                        run = Some(((x, y), yaw));
                        break 'find;
                    }
                }
            }
        }
        let Some((p, yaw)) = run else {
            continue;
        };
        let mut net = Net::new(3);
        net.room.map = k;
        // (And what of it is gone as a round begins, Arena 22.)
        net.room.gone = arena_rules::maps::get(k).unbuilt();
        let mut c = Client::new();
        let mut now = net.round_trip(&mut c, 10_000);
        while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = net.round_trip(&mut c, now);
        }
        assert_eq!(c.world.map, k);
        let me = net.slot;
        for j in 0..SLOTS {
            if j != me {
                net.room.fig[j].mind.think_at = i64::MAX;
                net.room.fig[j].trigger = false;
            }
        }
        net.room.place(me, p, yaw);
        for i in 0..12 {
            now += 16;
            c.place(now, 16.0);
            if i % 3 == 0 {
                now = net.round_trip(&mut c, now);
            }
        }
        c.turn(f64::from(yaw) - c.yaw, 0.0);
        c.cues.clear();
        let mut steps = Vec::new();
        for i in 0..45 {
            now += 16;
            c.keys(now, (1, 0), false, false, false, false);
            c.place(now, 16.0);
            if i % 3 == 0 {
                now = net.round_trip(&mut c, now);
            }
            // The player's own steps: heard without a place.
            steps.extend(
                c.cues
                    .drain(..)
                    .filter(|q| q.at.is_none())
                    .map(|q| q.kind)
                    .filter(|q| (cue::STEP..cue::LAND).contains(q))
                    .map(|q| q - cue::STEP),
            );
        }
        assert!(!steps.is_empty(), "{}: steps under the roof", map.name);
        let floor = ground_of(None, map.theme);
        assert_ne!(floor, ground::WOOD);
        heard.push((map.name, floor, steps));
    }
    // (Three of the six had such floor; of Kanalen and Varvet, Varvet.)
    assert!(!heard.is_empty(), "{heard:?}");
    assert!(
        heard
            .iter()
            .all(|(_, floor, steps)| steps.iter().all(|s| s == floor)),
        "steps on the open floor under a roof (map, its floor, the steps heard; \
         {} is boards): {heard:?}",
        ground::WOOD
    );
}
