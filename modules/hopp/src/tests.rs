//! Native tests: the eye (square root, clipping, the order boxes are
//! drawn in), the world (running, jumping, walls, platforms that move,
//! the spring, coins, falling), the level (every hop is within reach, and
//! a player made of code finishes it with every coin, through the page
//! and its keys) and the page (rest, start, pause, the budget, the keys
//! against the buttons, determinism) against the SDK's mock host.

use super::*;
use view::{hides, order, sqrt, TILT_COS, TILT_SIN};
use vy_sdk::mock;
use world::{offset, Input as Keys, GRAVITY, HALF, JUMP, MAX_FRAME_MS, RUN, STEP_MS};

fn cube(min: V3, max: V3) -> Aabb {
    Aabb { min, max }
}

/// The square root is that of `std` to six digits; nothing below zero.
#[test]
fn square_root_matches_std() {
    for v in [1e-6f32, 0.01, 0.5, 1.0, 2.0, 3.0, 16.0, 1234.5, 9.9e8] {
        assert!((sqrt(v) / v.sqrt() - 1.0).abs() < 1e-6, "{v}");
    }
    assert_eq!(sqrt(0.0), 0.0);
    assert_eq!(sqrt(-4.0), 0.0);
}

/// The camera's tilt is a right triangle, and a point straight ahead of
/// the eye lands in the middle of the window.
#[test]
fn the_camera_looks_down_its_line_of_sight() {
    assert!((TILT_SIN * TILT_SIN + TILT_COS * TILT_COS - 1.0).abs() < 1e-6);
    let cam = Camera {
        eye: [1.0, 5.0, -3.0],
        focal: 500.0,
        centre: (400.0, 300.0),
    };
    // Ten units along the line of sight: down by the sine, away by the cosine.
    let ahead = [1.0, 5.0 - 10.0 * TILT_SIN, -3.0 + 10.0 * TILT_COS];
    let e = cam.to_eye(ahead);
    assert!(e[0].abs() < 1e-5 && e[1].abs() < 1e-5 && (e[2] - 10.0).abs() < 1e-5);
    let (x, y) = cam.to_window(e);
    assert!((x - 400.0).abs() < 1e-3 && (y - 300.0).abs() < 1e-3);
    // To the right in the world is to the right in the window, up is up.
    let (rx, _) = cam.to_window(cam.to_eye([2.0, ahead[1], ahead[2]]));
    let (_, uy) = cam.to_window(cam.to_eye([1.0, ahead[1] + 1.0, ahead[2]]));
    assert!(rx > 400.0 && uy < 300.0);
}

/// A face in front of the near plane is kept as it is, one behind it is
/// gone, and one across it is cut where it crosses.
#[test]
fn clipping_cuts_at_the_near_plane() {
    let mut out = [[0.0f32; 3]; 6];
    let front = [
        [-1.0, -1.0, 2.0],
        [1.0, -1.0, 2.0],
        [1.0, 1.0, 3.0],
        [-1.0, 1.0, 3.0],
    ];
    assert_eq!(clip_near(&front, &mut out), 4);
    assert_eq!(&out[..4], &front);
    let behind = front.map(|p| [p[0], p[1], p[2] - 5.0]);
    assert_eq!(clip_near(&behind, &mut out), 0);
    let across = [
        [-1.0, 0.0, -1.0],
        [1.0, 0.0, -1.0],
        [1.0, 0.0, 2.0],
        [-1.0, 0.0, 2.0],
    ];
    let n = clip_near(&across, &mut out);
    assert_eq!(n, 4);
    assert!(out[..n].iter().all(|p| p[2] >= NEAR));
    assert_eq!(out[..n].iter().filter(|p| p[2] == NEAR).count(), 2);
    // One corner behind: five corners left.
    let corner = [
        [0.0, 0.0, -1.0],
        [2.0, 0.0, 1.0],
        [2.0, 0.0, 3.0],
        [0.0, 0.0, 3.0],
    ];
    assert_eq!(clip_near(&corner, &mut out), 5);
}

/// What stands on a platform is drawn after it, what is under it before
/// it, and of two platforms side by side the one on the eye's side last.
#[test]
fn boxes_are_drawn_the_hidden_first() {
    let eye = [0.0, 6.0, -8.0];
    let floor = cube([-3.0, -0.6, -3.0], [3.0, 0.0, 3.0]);
    let figure = cube([-0.3, 0.0, -0.3], [0.3, 0.9, 0.3]);
    let below = cube([-0.3, -3.0, -0.3], [0.3, -2.1, 0.3]);
    let beyond = cube([-1.0, -0.6, 4.0], [1.0, 0.0, 6.0]);
    assert!(hides(&floor, &figure, eye) && !hides(&figure, &floor, eye));
    assert!(hides(&below, &floor, eye) && !hides(&floor, &below, eye));
    assert!(hides(&beyond, &floor, eye) && !hides(&floor, &beyond, eye));
    let mut out = Vec::new();
    order(&[figure, floor, beyond, below], eye, &mut out);
    let place = |n: u16| out.iter().position(|&o| o == n).unwrap();
    assert_eq!(out.len(), 4);
    assert!(place(1) < place(0), "the floor before the figure on it");
    assert!(place(3) < place(1), "what is below before the floor");
    assert!(place(2) < place(1), "the platform beyond before the nearer");
    // Side by side: the eye to the left sees the left one in front.
    let (left, right) = (
        cube([-3.0, 0.0, 0.0], [-1.0, 1.0, 2.0]),
        cube([1.0, 0.0, 0.0], [3.0, 1.0, 2.0]),
    );
    assert!(hides(&right, &left, [-6.0, 0.5, 1.0]));
    assert!(hides(&left, &right, [6.0, 0.5, 1.0]));
    // Between them each is on the eye's side of a plane the other is
    // beyond: neither can cover the other, and the order is by number.
    let between = [0.0, 0.5, 1.0];
    assert!(hides(&left, &right, between) && hides(&right, &left, between));
    order(&[left, right], between, &mut out);
    assert_eq!(out, [0, 1]);
    order(&[right, left], between, &mut out);
    assert_eq!(out, [0, 1]);
}

fn steps(w: &mut World, n: i32, keys: Keys) {
    for _ in 0..n {
        w.step(keys);
    }
}

const STILL: Keys = Keys {
    x: 0.0,
    z: 0.0,
    hold: false,
};
const AWAY: Keys = Keys {
    x: 0.0,
    z: 1.0,
    hold: true,
};

/// At rest the figure stands exactly on its island, step after step.
#[test]
fn standing_is_standing() {
    let mut w = World::new();
    steps(&mut w, 2000, STILL);
    assert_eq!(w.pos, [0.0, 0.0, -1.0]);
    assert_eq!(w.ground, Some(0));
    assert_eq!(w.vel, [0.0; 3]);
    assert_eq!((w.falls, w.taken, w.won), (0, 0, false));
}

/// It runs up to its speed and no faster, a diagonal is no faster than
/// straight, and it stops when the keys are let go.
#[test]
fn running_has_one_speed() {
    let mut w = World::new();
    steps(&mut w, 100, Keys { x: 1.0, ..STILL });
    assert!((w.vel[0] - RUN).abs() < 1e-4 && w.vel[2] == 0.0);
    assert!(w.face.0 > 0.99, "it faces where it runs: {:?}", w.face);
    let mut d = World::new();
    steps(
        &mut d,
        100,
        Keys {
            x: 1.0,
            z: 1.0,
            hold: false,
        },
    );
    let speed = (d.vel[0] * d.vel[0] + d.vel[2] * d.vel[2]).sqrt();
    assert!((speed - RUN).abs() < 1e-3, "{speed}");
    steps(&mut w, 100, STILL);
    assert_eq!(w.vel[0], 0.0);
    // Turning straight round takes the way by the side, not through.
    let mut t = World::new();
    steps(&mut t, 200, Keys { z: -1.0, ..STILL });
    assert!(t.face.1 < -0.99, "{:?}", t.face);
}

/// A held jump rises to what its speed and gravity give; a short press
/// is a lower hop; both land back on the island.
#[test]
fn a_jump_is_as_high_as_the_key_is_held() {
    let top = |hold: bool| {
        let mut w = World::new();
        w.press_jump();
        let mut high = 0.0f32;
        for _ in 0..400 {
            w.step(Keys { hold, ..STILL });
            high = high.max(w.pos[1]);
        }
        assert_eq!((w.ground, w.pos[1]), (Some(0), 0.0), "landed");
        high
    };
    let full = top(true);
    let ideal = JUMP * JUMP / (2.0 * GRAVITY);
    assert!((full - ideal).abs() < 0.06, "{full} against {ideal}");
    let short = top(false);
    assert!(short > 0.2 && short < full * 0.5, "{short}");
}

/// A press just before landing jumps on landing, and a press just after
/// walking off an edge still jumps; later than that it does not.
#[test]
fn a_jump_forgives_a_little() {
    let mut w = World::new();
    w.press_jump();
    steps(&mut w, 150, AWAY);
    assert!(w.ground.is_none() && w.vel[1] < 0.0, "on the way down");
    // 120 ms before the ground at this point.
    while w.pos[1] > 0.35 {
        w.step(AWAY);
    }
    w.press_jump();
    let mut again = false;
    for _ in 0..60 {
        w.step(AWAY);
        again |= w.vel[1] > JUMP - 1.0;
    }
    assert!(again, "the press before landing was remembered");

    // Off the near edge of the first island, then a press 60 ms later.
    let mut w = World::new();
    w.pos = [0.0, 0.0, -2.9];
    while w.ground.is_some() {
        w.step(Keys { z: -1.0, ..STILL });
    }
    steps(&mut w, 15, Keys { z: -1.0, ..STILL });
    w.press_jump();
    w.step(Keys {
        z: -1.0,
        hold: true,
        ..STILL
    });
    assert!(
        w.vel[1] > JUMP - 1.0,
        "a jump from thin air, just off the edge"
    );
    let mut late = World::new();
    late.pos = [0.0, 0.0, -2.9];
    while late.ground.is_some() {
        late.step(Keys { z: -1.0, ..STILL });
    }
    steps(&mut late, 60, Keys { z: -1.0, ..STILL });
    late.press_jump();
    late.step(Keys {
        z: -1.0,
        hold: true,
        ..STILL
    });
    assert!(late.vel[1] < 0.0, "too late");
}

/// A platform's side is a wall: running into the higher platform beside
/// the second island stops the figure at it, still on its island.
#[test]
fn a_side_is_a_wall() {
    let wall = box_of(8, 0).max[0];
    let mut w = World::new();
    w.pos = [-1.0, 1.4, 22.35];
    for _ in 0..200 {
        w.step(Keys { x: -1.0, ..STILL });
        assert!(
            w.pos[0] - HALF >= wall - 1e-3,
            "through the wall at {}",
            w.pos[0]
        );
    }
    assert!(
        (w.pos[0] - HALF - wall).abs() < 1e-3,
        "at the wall: {}",
        w.pos[0]
    );
    assert_eq!((w.vel[0], w.ground, w.pos[1]), (0.0, Some(6), 1.4));
}

/// Off the level the figure comes back to where it last started from,
/// and the fall is counted.
#[test]
fn a_fall_starts_again_from_the_flag() {
    let left = Keys { x: -1.0, ..STILL };
    let mut w = World::new();
    let mut n = 0;
    while w.falls == 0 {
        w.step(left);
        n += 1;
        assert!(n < 1000);
    }
    assert_eq!(
        (w.pos, w.vel, w.ground, w.check),
        ([0.0; 3], [0.0; 3], Some(0), 0)
    );
    // From the second island it starts there.
    let mut w = World::new();
    w.pos = [0.0, 3.0, 20.4];
    steps(&mut w, 200, STILL);
    assert_eq!((w.ground, w.check), (Some(6), 6));
    while w.falls == 0 {
        w.step(left);
    }
    assert_eq!(w.pos, [0.0, 1.4, 20.4]);
}

/// A platform that moves carries what stands on it, there and back, and
/// rests at each end.
#[test]
fn a_platform_carries() {
    let slab = &SLABS[5];
    assert_eq!(offset(slab, 0), [0.0; 3]);
    assert_eq!(offset(slab, 200), [0.0; 3], "resting at the start");
    assert_eq!(
        offset(slab, 3000),
        slab.travel,
        "at the far end at half time"
    );
    assert_eq!(
        offset(slab, 6000 + 1234),
        offset(slab, 1234),
        "and round again"
    );
    let mut w = World::new();
    w.pos = [slab.x, slab.top + 0.5, slab.z];
    for _ in 0..(3000 / STEP_MS) {
        w.step(STILL);
        if w.ground.is_some() {
            assert_eq!(w.ground, Some(5));
            let b = box_of(5, w.clock_ms);
            assert!(
                (w.pos[0] - (b.min[0] + b.max[0]) / 2.0).abs() < 1e-3,
                "carried"
            );
            assert!((w.pos[1] - b.max[1]).abs() < 1e-4);
        }
    }
    assert!(
        (w.pos[0] - (slab.x + slab.travel[0])).abs() < 0.01,
        "{}",
        w.pos[0]
    );
}

/// The spring throws the figure up high enough for the platform above.
#[test]
fn the_spring_throws() {
    let spring = &SLABS[12];
    assert_eq!(spring.kind, Kind::Spring);
    let mut w = World::new();
    w.pos = [spring.x, spring.top + 0.4, spring.z];
    let mut high = 0.0f32;
    for _ in 0..300 {
        w.step(STILL);
        high = high.max(w.pos[1]);
        assert_ne!(w.ground, Some(12), "nobody stands on a spring");
    }
    assert!(high > SLABS[13].top + 0.5, "{high}");
}

/// A coin is taken by touching it, once.
#[test]
fn a_coin_is_taken_by_touch() {
    let mut w = World::new();
    assert_eq!(w.coins(), 0);
    w.pos = [COINS[5][0], 1.4, COINS[5][2]];
    w.step(STILL);
    assert_eq!((w.taken, w.coins()), (1 << 5, 1));
    steps(&mut w, 50, STILL);
    assert_eq!(w.coins(), 1);
}

/// The same keys give the same world however the time comes in frames,
/// and one long frame is not a long jump ahead.
#[test]
fn the_world_goes_by_steps_not_frames() {
    let keys = Keys {
        x: 1.0,
        z: 1.0,
        hold: true,
    };
    let (mut a, mut b, mut c) = (World::new(), World::new(), World::new());
    a.press_jump();
    b.press_jump();
    c.press_jump();
    for _ in 0..30 {
        a.advance(16, keys);
        b.advance(7, keys);
        b.advance(9, keys);
    }
    steps(&mut c, 30 * 16 / STEP_MS, keys);
    assert_eq!(a, b);
    assert_eq!(a, c);
    let mut slow = World::new();
    slow.advance(5000, keys);
    assert_eq!(slow.clock_ms, MAX_FRAME_MS);
}

/// A jump straight up from a platform that moves comes down on it, the
/// full jump and the short hop, whenever in the platform's round it is
/// made: in the air the figure keeps the platform's speed (granskning
/// 0020:1).
#[test]
fn a_jump_from_a_moving_platform_lands_on_it() {
    for (slab, period) in [(5usize, 6000), (14, 6500)] {
        for hold in [true, false] {
            for start in (0..period).step_by(100) {
                let mut w = World::new();
                // Standing in the middle of the platform when the time comes.
                w.clock_ms = start - 400;
                let b = box_of(slab, w.clock_ms);
                w.pos = [
                    (b.min[0] + b.max[0]) / 2.0,
                    b.max[1],
                    (b.min[2] + b.max[2]) / 2.0,
                ];
                steps(&mut w, 100, STILL);
                assert_eq!(w.ground, Some(slab as u8));
                w.press_jump();
                steps(&mut w, 1, Keys { hold, ..STILL });
                assert!(w.ground.is_none(), "it jumped");
                let mut n = 0;
                while w.ground.is_none() {
                    w.step(Keys { hold, ..STILL });
                    n += 1;
                    assert!(
                        n < 400 && w.falls == 0,
                        "platform {slab} at {start} ms: it fell"
                    );
                }
                assert_eq!(w.ground, Some(slab as u8), "platform {slab} at {start} ms");
            }
        }
    }
}

/// The place to start again from only moves forward: back on the first
/// island after the second, a fall still starts from the second
/// (granskning 0020:10).
#[test]
fn the_flag_does_not_go_back() {
    let mut w = World::new();
    w.pos = [0.0, 1.6, 20.4];
    steps(&mut w, 100, STILL);
    assert_eq!((w.ground, w.check), (Some(6), 6));
    w.pos = [0.0, 0.2, 0.0];
    steps(&mut w, 100, STILL);
    assert_eq!((w.ground, w.check), (Some(0), 6));
}

/// Where the reach of things ends: a coin a whole unit away is not taken,
/// a press a quarter of a second before landing is forgotten, and the
/// beacon is not reached from further off than its reach, nor in the air
/// above its gem; a step inside, on the ground or in the air beside the
/// gem, it is (granskning 0020:5, 0020:9).
#[test]
fn reach_has_an_end() {
    let mut w = World::new();
    w.pos = [COINS[5][0] + 1.0, 1.4, COINS[5][2]];
    steps(&mut w, 20, STILL);
    assert_eq!(w.coins(), 0, "a unit from the coin");

    let mut w = World::new();
    w.press_jump();
    let mut jumps = 0;
    let mut pressed = false;
    let up = Keys {
        hold: true,
        ..STILL
    };
    for _ in 0..400 {
        let was = w.vel[1];
        w.step(up);
        if was <= 0.0 && w.vel[1] > JUMP - 1.0 {
            jumps += 1;
        }
        // Falling at 3 a second it is still a quarter of a second up.
        if !pressed && w.vel[1] < -3.0 {
            assert!(w.pos[1] > 1.2, "{}", w.pos[1]);
            w.press_jump();
            pressed = true;
        }
    }
    assert!(pressed);
    assert_eq!(
        (jumps, w.ground),
        (1, Some(0)),
        "the early press was forgotten"
    );

    // The beacon: a unit is its reach, on the ground and beside the gem.
    let g = &SLABS[GOAL];
    let at = |dx: f32, up: f32| {
        let mut w = World::new();
        w.pos = [g.x + dx, g.top + up, g.z];
        w.step(STILL);
        w
    };
    assert!(!at(1.1, 0.0).reached, "further off than its reach");
    assert!(at(0.9, 0.0).won, "a step inside, on the ground");
    let air = at(0.9, 1.5);
    assert!(air.reached && !air.won, "beside the gem, not yet down");
    assert!(!at(0.0, 3.0).reached, "above the gem");

    // Flying in towards the middle it comes straight down where it
    // reached the beacon, a step from it, and the game is over when it
    // stands. The keys no longer count.
    let mut w = World::new();
    w.pos = [g.x, g.top + 1.2, g.z - 2.0];
    w.vel = [0.0, 2.0, RUN];
    w.ground = None;
    let mut n = 0;
    while !w.won {
        if w.reached {
            w.press_jump();
        }
        w.step(AWAY);
        n += 1;
        assert!(n < 400, "it never stood: {:?}", w.pos);
    }
    assert_eq!(w.ground, Some(GOAL as u8));
    let off = g.z - w.pos[2];
    assert!(off > 0.9 && off < 1.0 && w.pos[0] == g.x, "{:?}", w.pos);
}

/// The level as it is walked: each platform and the one reached from it.
const ROUTE: [usize; 17] = [0, 1, 2, 3, 4, 5, 6, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];

/// True when the two boxes share more than a touching side.
fn overlap(a: &Aabb, b: &Aabb) -> bool {
    (0..3).all(|k| a.min[k] < b.max[k] - 1e-3 && b.min[k] < a.max[k] - 1e-3)
}

/// The gap between the footprints of two boxes: 0 when one is over the
/// other.
fn gap(a: &Aabb, b: &Aabb) -> f32 {
    let along = |k: usize| (b.min[k] - a.max[k]).max(a.min[k] - b.max[k]).max(0.0);
    (along(0) * along(0) + along(2) * along(2)).sqrt()
}

/// Every hop of the route is within a jump with room to spare: at the
/// moment the two platforms are nearest, the gap is at most three
/// quarters of what the figure covers in the air before it is back down
/// at the height of the next platform.
#[test]
fn every_hop_is_within_reach() {
    for pair in ROUTE.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let nearest = (0..13_000)
            .step_by(20)
            .map(|t| gap(&box_of(from, t), &box_of(to, t)))
            .fold(f32::MAX, f32::min);
        let rise = SLABS[to].top - SLABS[from].top;
        let speed = if SLABS[from].kind == Kind::Spring {
            world::SPRING
        } else {
            JUMP
        };
        let under = speed * speed - 2.0 * GRAVITY * rise;
        assert!(under > 0.0, "{from} to {to}: {rise} up is too high");
        let air = (speed + under.sqrt()) / GRAVITY;
        let reach = RUN * air;
        assert!(
            nearest > 0.15,
            "{from} to {to} touch: a hop should be a hop"
        );
        assert!(
            nearest <= 0.75 * reach,
            "{from} to {to}: a gap of {nearest} against a reach of {reach}"
        );
    }
    // And nothing is in the way overhead on a platform: no two overlap.
    for a in 0..SLABS.len() {
        for b in a + 1..SLABS.len() {
            for t in (0..13_000).step_by(20) {
                assert!(!overlap(&box_of(a, t), &box_of(b, t)), "{a} and {b} at {t}");
            }
        }
    }
}

/// A player made of code: it walks the route, waits for a platform that
/// moves to come near, jumps at the edge and holds the key.
struct Bot {
    /// The place in `ROUTE` it is heading for.
    leg: usize,
}

/// What the bot does now.
struct Move {
    keys: Keys,
    jump: bool,
}

impl Bot {
    fn play(&mut self, w: &World) -> Move {
        loop {
            let mut jump = false;
            let (here, next) = (ROUTE[self.leg - 1], ROUTE[self.leg]);
            let (hb, nb) = (box_of(here, w.clock_ms), box_of(next, w.clock_ms));
            let middle = |b: &Aabb| ((b.min[0] + b.max[0]) / 2.0, (b.min[2] + b.max[2]) / 2.0);
            let aim = middle(&nb);
            let to = (aim.0 - w.pos[0], aim.1 - w.pos[2]);
            let far = (to.0 * to.0 + to.1 * to.1).sqrt();
            // There: on it and at its middle, or thrown by the spring.
            let there = if SLABS[next].kind == Kind::Spring {
                w.vel[1] > 12.0
            } else {
                w.ground == Some(next as u8) && far < 0.3
            };
            if there && self.leg + 1 < ROUTE.len() {
                self.leg += 1;
                continue;
            }
            let on_here = w.ground == Some(here as u8);
            // Too far yet: wait in the middle of this one.
            let wait = on_here && gap(&hb, &nb) > 1.35;
            let goal = if wait {
                let m = middle(&hb);
                (m.0 - w.pos[0], m.1 - w.pos[2])
            } else {
                to
            };
            let key = |d: f32| -> f32 {
                if d > 0.12 {
                    1.0
                } else if d < -0.12 {
                    -1.0
                } else {
                    0.0
                }
            };
            let (kx, kz) = (key(goal.0), key(goal.1));
            if on_here && !wait && (kx != 0.0 || kz != 0.0) {
                // A step further the way the keys go is off the edge: jump.
                let len = (kx * kx + kz * kz).sqrt();
                let ahead = (w.pos[0] + kx / len * 0.3, w.pos[2] + kz / len * 0.3);
                jump = ahead.0 < hb.min[0]
                    || ahead.0 > hb.max[0]
                    || ahead.1 < hb.min[2]
                    || ahead.1 > hb.max[2];
            }
            return Move {
                keys: Keys {
                    x: kx,
                    z: kz,
                    hold: true,
                },
                jump,
            };
        }
    }
}

/// The bot finishes the level on the world alone, step by step: it
/// reaches the beacon, never falls, and has taken every coin, so every
/// coin is where the route passes. All the way, the order the boxes are
/// drawn in never puts one before a box that only it can hide: the level
/// has no ring of boxes hiding each other from anywhere the camera goes.
#[test]
fn the_level_can_be_finished_with_every_coin() {
    let mut w = World::new();
    let mut bot = Bot { leg: 1 };
    let mut out = Vec::new();
    let mut n = 0;
    while !w.won {
        let m = bot.play(&w);
        if m.jump {
            w.press_jump();
        }
        w.step(m.keys);
        n += 1;
        assert!(
            n < 60_000,
            "four minutes and not there: leg {} at {:?}",
            bot.leg,
            w.pos
        );
        assert_eq!(w.falls, 0, "fell on leg {} at step {n}", bot.leg);
        if n % 40 == 0 {
            let eye = [
                w.cam[0],
                w.cam[1] + LOOK_UP + EYE_UP,
                w.cam[2] + LOOK_AHEAD - EYE_BACK,
            ];
            let mut boxes: Vec<Aabb> = (0..SLABS.len()).map(|i| box_of(i, w.clock_ms)).collect();
            boxes.push(w.body());
            order(&boxes, eye, &mut out);
            for (at, &late) in out.iter().enumerate() {
                for &early in &out[..at] {
                    let (e, l) = (&boxes[usize::from(early)], &boxes[usize::from(late)]);
                    assert!(
                        !(hides(l, e, eye) && !hides(e, l, eye)),
                        "step {n}: box {early} is drawn before {late}, which it hides"
                    );
                }
            }
        }
    }
    assert_eq!(
        w.coins(),
        COINS.len() as u32,
        "coins missed: {:012b}",
        !w.taken & 0xFFF
    );
    // At the beacon the figure stands a step from it, not in its pedestal.
    assert_eq!(w.ground, Some(GOAL as u8));
    let (dx, dz) = (w.pos[0] - SLABS[GOAL].x, w.pos[2] - SLABS[GOAL].z);
    assert!((dx * dx + dz * dz).sqrt() > 0.9, "{dx}, {dz}");
    assert!(w.clock_ms < 90_000, "{} ms", w.clock_ms);
    eprintln!("the bot's game: {} ms", w.clock_ms);
}

fn page(width: f32, height: f32) -> Page {
    mock::reset();
    Page::init(
        Window {
            width,
            height,
            scale: 1.0,
        },
        0,
    )
    .unwrap()
}

fn frame(p: &mut Page, dt_ms: i32) -> u32 {
    let ops = mock::run_frame(p, dt_ms).unwrap();
    mock::with(|h| assert!(h.refusals.is_empty(), "{:?}", h.refusals));
    ops
}

fn press(p: &mut Page, code: i32) -> bool {
    p.event(Event::KeyDown {
        code,
        modifiers: Modifiers::default(),
        repeat: false,
    })
}

fn requests() -> u32 {
    mock::with(|h| h.frame_requests)
}

fn texts() -> Vec<String> {
    mock::with(|h| h.sem.iter().map(|n| n.text.clone()).collect())
}

/// Before the start the page draws the world and its card and asks for
/// nothing; its tree has the heading, what the picture is, the count and
/// the button.
#[test]
fn at_rest_the_page_asks_for_nothing() {
    let mut p = page(1280.0, 800.0);
    let ops = frame(&mut p, 0);
    assert!(ops > 60, "{ops} ops");
    assert_eq!(requests(), 0);
    frame(&mut p, 16);
    assert_eq!(requests(), 0);
    assert_eq!(p.world, World::new(), "no time has passed");
    let said = texts();
    assert!(said.iter().any(|t| t == "Hopp"));
    assert!(said.iter().any(|t| t.starts_with("Plattformsspel i 3D")));
    assert!(said.iter().any(|t| t == "Mynt 0 av 12 · Tid 0:00 · Fall 0"));
    assert!(said.iter().any(|t| t == "Börja"));
    mock::with(|h| {
        let button = h.sem.iter().find(|n| n.text == "Börja").unwrap();
        assert_eq!(button.id, ID_MAIN);
    });
}

/// Space starts the game; then every frame asks for the next and the
/// held keys move the figure by the frames' time; Escape pauses and the
/// asking stops; Escape again goes on from where it was.
#[test]
fn start_run_pause() {
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    assert!(press(&mut p, key::SPACE), "the start is drawn");
    assert_eq!(p.phase, Phase::Running);
    // The first frame after the start spends no time: its dt is the wait.
    frame(&mut p, 5000);
    assert_eq!((requests(), p.world.clock_ms), (1, 0));
    mock::with(|h| h.keys_down.push(key::UP));
    for n in 0..30 {
        frame(&mut p, 16);
        assert_eq!(requests(), n + 2);
    }
    assert_eq!(p.world.clock_ms, 480);
    assert!(p.world.pos[2] > -1.0 + 2.0, "it ran: {:?}", p.world.pos);
    assert!(texts().iter().any(|t| t == "Paus"));

    assert!(press(&mut p, key::ESCAPE));
    assert_eq!(p.phase, Phase::Paused);
    let (asked, was) = (requests(), p.world.clone());
    frame(&mut p, 16);
    frame(&mut p, 16);
    assert_eq!(requests(), asked, "paused, the page is at rest");
    assert_eq!(p.world, was);
    let said = texts();
    assert!(said.iter().any(|t| t == "Fortsätt") && said.iter().any(|t| t == "Börja om"));

    assert!(press(&mut p, key::ESCAPE));
    assert_eq!(p.phase, Phase::Running);
    frame(&mut p, 9000);
    assert_eq!(p.world, was, "the time it was paused is not played");
    frame(&mut p, 16);
    assert_eq!(p.world.clock_ms, 496);
}

/// Hidden or suspended the game pauses; shown again it draws its pause.
#[test]
fn hidden_it_waits() {
    let mut p = page(800.0, 600.0);
    press(&mut p, key::SPACE);
    frame(&mut p, 0);
    assert!(!p.event(Event::Visibility { visible: false }));
    assert_eq!(p.phase, Phase::Paused);
    assert!(p.event(Event::Visibility { visible: true }));
    assert_eq!(p.phase, Phase::Paused);
    press(&mut p, key::ENTER);
    assert_eq!(p.phase, Phase::Running);
    assert_eq!(p.suspend(), 0);
    assert_eq!(p.phase, Phase::Paused);
}

/// While the game runs Space jumps whatever has the focus, and a pressed
/// pause button pauses; at rest the focused button is what Enter presses.
#[test]
fn the_keys_of_the_game_come_first() {
    let mut p = page(800.0, 600.0);
    press(&mut p, key::SPACE);
    frame(&mut p, 0);
    p.event(Event::Focus {
        node: NodeId(ID_PAUSE),
        gained: true,
        keyboard: true,
    });
    press(&mut p, key::SPACE);
    assert_eq!(
        p.phase,
        Phase::Running,
        "Space did not press the pause button"
    );
    mock::with(|h| h.keys_down.push(key::SPACE));
    frame(&mut p, 16);
    assert!(
        p.world.vel[1] > 0.0 && p.world.ground.is_none(),
        "it jumped"
    );
    // A held key repeats: that is not a second jump.
    let before = p.world.clone();
    p.event(Event::KeyDown {
        code: key::SPACE,
        modifiers: Modifiers::default(),
        repeat: true,
    });
    assert_eq!(p.world, before);
    // Enter on the focused pause button pauses.
    assert!(press(&mut p, key::ENTER));
    assert_eq!(p.phase, Phase::Paused);
    // A press on "Börja om" starts from the beginning.
    let l = p.layout();
    assert!(p.event(Event::PointerDown {
        x: l.again.x + 8.0,
        y: l.again.y + 8.0,
        button: button::PRIMARY,
        modifiers: Modifiers::default(),
    }));
    assert_eq!((p.phase, &p.world), (Phase::Running, &World::new()));
}

/// When the host says a frame took too long the page draws less: first
/// without the clouds, then without seams and trim.
#[test]
fn a_budget_event_means_less() {
    let mut p = page(1280.0, 800.0);
    let full = frame(&mut p, 0);
    let warn = Event::Budget {
        used_ms: 9,
        allowed_ms: 8,
        last_warning: false,
    };
    assert!(!p.event(warn));
    let less = frame(&mut p, 0);
    assert!(!p.event(warn));
    let least = frame(&mut p, 0);
    assert!(!p.event(warn));
    assert_eq!(frame(&mut p, 0), least, "there is no less than the least");
    assert!(full > less && less > least, "{full}, {less}, {least}");
    assert!(
        least * 2 < full + 40,
        "seams are half the paths: {least} of {full}"
    );
}

/// A narrow window draws the same world, with the short count in its bar
/// and the long one in the tree.
#[test]
fn narrow() {
    let mut p = page(400.0, 700.0);
    assert!(frame(&mut p, 0) > 60);
    assert!(p.layout().narrow);
    assert!(texts()
        .iter()
        .any(|t| t == "Mynt 0 av 12 · Tid 0:00 · Fall 0"));
    mock::with(|h| {
        assert!(h
            .frame_ops()
            .iter()
            .any(|o| matches!(o, mock::Op::Text { text, .. } if text == "0/12 · 0:00")));
    });
}

/// One finished game through the page, with the frames a 60 Hz screen
/// gives and nothing but key events and held keys: what the bot sees is
/// the world, what it does is press keys. Returns what every frame drew.
fn play_through(p: &mut Page) -> Vec<(u32, Vec<mock::Op>)> {
    let mut bot = Bot { leg: 1 };
    let mut frames = Vec::new();
    assert!(press(p, key::ENTER));
    frame(p, 0);
    let mut n = 0;
    while p.phase == Phase::Running {
        let m = bot.play(&p.world);
        mock::with(|h| {
            h.keys_down.clear();
            h.keys_down.push(key::SPACE);
            for (held, code) in [
                (m.keys.x > 0.0, key::RIGHT),
                (m.keys.x < 0.0, key::A),
                (m.keys.z > 0.0, KEY_W),
                (m.keys.z < 0.0, key::DOWN),
            ] {
                if held {
                    h.keys_down.push(code);
                }
            }
        });
        if m.jump {
            press(p, key::SPACE);
        }
        // 16, 17, 17 ms: a screen at 60 Hz.
        let ops = frame(p, 16 + i32::from(n % 3 != 0));
        frames.push((ops, mock::with(|h| h.frame_ops().to_vec())));
        n += 1;
        assert!(n < 12_000, "leg {} at {:?}", bot.leg, p.world.pos);
    }
    frames
}

/// The bot plays the page to the beacon with every coin and no fall. At
/// the beacon the page is at rest and says so; Enter plays again. No
/// frame on the way drew more than 180 operations, 215 in a narrow window,
/// and nothing the host refused.
#[test]
fn the_page_can_be_played_to_the_end() {
    let mut p = page(1280.0, 800.0);
    let frames = play_through(&mut p);
    assert_eq!(p.phase, Phase::Won);
    assert_eq!((p.world.coins(), p.world.falls), (12, 0));
    let most = frames.iter().map(|f| f.0).max().unwrap();
    eprintln!(
        "the page's game: {} frames, at most {most} ops",
        frames.len()
    );
    assert!(most <= 180, "{most} ops in a frame");
    // A narrow window sees more of the level at once.
    let mut narrow = page(400.0, 700.0);
    let most = play_through(&mut narrow).iter().map(|f| f.0).max().unwrap();
    eprintln!("the same in 400 x 700: at most {most} ops");
    assert!(most <= 215, "{most} ops in a frame of the narrow window");
    assert_eq!((narrow.phase, narrow.world.coins()), (Phase::Won, 12));
    let asked = requests();
    frame(&mut p, 16);
    assert_eq!(requests(), asked, "at the beacon the page is at rest");
    let said = texts();
    assert!(said.iter().any(|t| t == "Framme!") && said.iter().any(|t| t == "Spela igen"));
    assert!(said.iter().any(|t| t.starts_with("Mynt 12 av 12 · Tid ")));
    assert!(
        !press(&mut p, key::SPACE),
        "Space does not start a new game by mistake"
    );
    assert!(press(&mut p, key::ENTER));
    assert_eq!((p.phase, &p.world), (Phase::Running, &World::new()));
}

/// The same keys at the same times give the same display lists, frame
/// for frame, the whole game through (SPEC-2.1.5).
#[test]
fn the_same_game_twice_is_the_same_frames() {
    let first = play_through(&mut page(800.0, 600.0));
    let second = play_through(&mut page(800.0, 600.0));
    assert!(first.len() > 1000);
    assert_eq!(first.len(), second.len());
    assert!(first == second);
}

/// The corners of a drawn path: the points of its moves and lines.
fn corners(bytes: &[u8]) -> Vec<(f32, f32)> {
    bytes
        .chunks_exact(9)
        .filter(|c| c[0] <= 1)
        .map(|c| {
            (
                f32::from_le_bytes(c[1..5].try_into().unwrap()),
                f32::from_le_bytes(c[5..9].try_into().unwrap()),
            )
        })
        .collect()
}

/// The page draws in the order `view::order` gives, not in the order it
/// keeps things: in the first frame the top of the platform beyond the
/// first island is drawn before the island's top, which is nearer and
/// has the lower number, and the figure's antenna after both (granskning
/// 0020:9).
#[test]
fn the_page_draws_the_hidden_first() {
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    let top = Color::rgb(GROUND.top.0, GROUND.top.1, GROUND.top.2).0;
    mock::with(|h| {
        let ops = h.frame_ops();
        // The two platforms near enough to have their colour without fog,
        // by how far down in the window they reach.
        let tops: Vec<(usize, f32)> = ops
            .iter()
            .enumerate()
            .filter_map(|(i, o)| match o {
                mock::Op::Path {
                    bytes,
                    color,
                    stroke_w,
                } if *color == top && *stroke_w == 0.0 => {
                    let low = corners(bytes).iter().map(|c| c.1).fold(f32::MIN, f32::max);
                    Some((i, low))
                }
                _ => None,
            })
            .collect();
        assert_eq!(tops.len(), 2, "{tops:?}");
        assert!(tops[0].1 < tops[1].1, "the one beyond first: {tops:?}");
        let antenna = ops
            .iter()
            .position(|o| matches!(o, mock::Op::Path { color, stroke_w, .. } if *color == EYE.0 && *stroke_w == 2.0))
            .unwrap();
        assert!(
            antenna > tops[1].0,
            "the figure after the island it stands on"
        );
    });
}

/// The other keys: the left arrow and S run to the left and towards the
/// eye, and a press of Space that the pause came before is forgotten
/// (granskning 0020:9, 0020:10).
#[test]
fn the_other_keys() {
    let mut p = page(800.0, 600.0);
    press(&mut p, key::SPACE);
    frame(&mut p, 0);
    mock::with(|h| h.keys_down.extend([key::LEFT, KEY_S]));
    for _ in 0..20 {
        frame(&mut p, 16);
    }
    assert!(
        p.world.pos[0] < -0.5 && p.world.pos[2] < -1.5,
        "{:?}",
        p.world.pos
    );
    mock::with(|h| h.keys_down.clear());
    for _ in 0..20 {
        frame(&mut p, 16);
    }
    press(&mut p, key::SPACE);
    press(&mut p, key::ESCAPE);
    assert_eq!(p.phase, Phase::Paused);
    press(&mut p, key::ESCAPE);
    frame(&mut p, 0);
    frame(&mut p, 16);
    frame(&mut p, 16);
    assert!(
        p.world.ground.is_some() && p.world.vel[1] == 0.0,
        "no jump after the pause"
    );
}
