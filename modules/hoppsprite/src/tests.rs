//! Native tests: the eye (square root, clipping, the order boxes are
//! drawn in), the world (running, jumping, walls, platforms that move,
//! the spring, coins, falling), the level (every hop is within reach, and
//! a player made of code finishes it with every coin, through the page
//! and its keys) and the page (rest, start, pause, the budget, the keys
//! against the buttons, determinism) against the SDK's mock host.

use super::*;
use course::{offset, Foe, Mob};
use gfx::{fog, solid, Pen, ROOM};
use look::LOOKS;
use view::{clip_near, hides, order, sqrt, turn, TILT_COS, TILT_SIN};
use vy_sdk::mock;
use world::{Input as Keys, GRAVITY, HALF, JUMP, MAX_FRAME_MS, RUN, STEP_MS};

/// The test host told how large the three sheets are, so that it holds
/// every source rectangle the page sends to them (SPEC-D.2.2).
fn sheets() {
    mock::with(|h| {
        for (n, size) in sprites::SHEETS.iter().enumerate() {
            h.image_sizes.insert(n as i32 + 1, *size);
        }
    });
}

/// A sprite of the figure's sheet: the figure drawn.
fn is_figure(o: &mock::Op) -> bool {
    matches!(o, mock::Op::Sprite { resource_id, .. } if *resource_id == i32::from(sprites::FIGURE_SHEET.0))
}

/// A sprite of the heart's cell.
fn is_heart(o: &mock::Op) -> bool {
    matches!(o, mock::Op::Sprite { resource_id, src, .. }
        if *resource_id == i32::from(sprites::THING_SHEET.0)
            && src[0] == i32::from(sprites::HEART_CELL) * i32::from(sprites::THING.size.0))
}

/// The first course, the one made by hand.
fn c1() -> &'static Course {
    static FIRST: std::sync::OnceLock<Course> = std::sync::OnceLock::new();
    FIRST.get_or_init(Course::first)
}

fn first() -> Rc<Course> {
    Rc::new(c1().clone())
}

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
    order(&[figure, floor, beyond, below], None, eye, &mut out);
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
    order(&[left, right], None, between, &mut out);
    assert_eq!(out, [0, 1]);
    order(&[right, left], None, between, &mut out);
    assert_eq!(out, [0, 1]);
}

/// More boxes than a word has bits are ordered too, and boxes that do
/// not meet in the window are not compared: of two that only the window
/// tells apart, the order is by number.
#[test]
fn many_boxes_and_where_they_are_seen() {
    let eye = [0.0, 6.0, -8.0];
    // A hundred steps away from the eye, each beyond the one before: the
    // furthest has the lowest number and must come first all the same.
    let steps: Vec<Aabb> = (0..100)
        .map(|n| {
            let z = 200.0 - 2.0 * n as f32;
            cube([-1.0, 0.0, z], [1.0, 1.0, z + 1.0])
        })
        .collect();
    let mut out = Vec::new();
    order(&steps, None, eye, &mut out);
    assert_eq!(out, (0..100).collect::<Vec<u16>>());
    let turned: Vec<Aabb> = steps.iter().rev().copied().collect();
    order(&turned, None, eye, &mut out);
    assert_eq!(out, (0..100).rev().collect::<Vec<u16>>());
    // Past the most it sorts, the rest is left out.
    let many = vec![steps[0]; view::MAX_BOXES + 5];
    order(&many, None, eye, &mut out);
    assert_eq!(out.len(), view::MAX_BOXES);
    // The floor hides the box below it only where they meet in the window.
    let floor = cube([-3.0, -0.6, -3.0], [3.0, 0.0, 3.0]);
    let below = cube([-0.3, -3.0, -0.3], [0.3, -2.1, 0.3]);
    let (here, there) = ([0.0, 0.0, 10.0, 10.0], [20.0, 0.0, 30.0, 10.0]);
    order(&[floor, below], Some(&[here, here]), eye, &mut out);
    assert_eq!(out, [1, 0], "they meet: what is below first");
    order(&[floor, below], Some(&[here, there]), eye, &mut out);
    assert_eq!(out, [0, 1], "they do not: by number");
    // Two boxes that reach into each other, which no plane is between:
    // the one whose middle is further off first, whatever their numbers.
    let tree = cube([-0.5, 0.0, 1.0], [0.5, 1.5, 2.0]);
    let (before, behind) = (
        cube([-0.3, 0.0, 0.6], [0.3, 0.9, 1.2]),
        cube([-0.3, 0.0, 1.8], [0.3, 0.9, 2.4]),
    );
    assert!(!hides(&tree, &before, eye) && !hides(&before, &tree, eye));
    order(&[before, tree], None, eye, &mut out);
    assert_eq!(out, [1, 0], "the figure before the tree is drawn after it");
    order(&[tree, behind], None, eye, &mut out);
    assert_eq!(out, [1, 0], "the figure behind it first");
}

/// The cosine and sine the page turns things with are within a part in
/// five hundred of the real ones, all the way round, and before zero.
#[test]
fn a_turn_is_nearly_round() {
    for t in -400..800 {
        let (cos, sin) = turn(t, 360);
        let a = (t as f32).to_radians();
        assert!((cos - a.cos()).abs() < 2.0e-3, "cos {t}: {cos}");
        assert!((sin - a.sin()).abs() < 2.0e-3, "sin {t}: {sin}");
    }
    assert_eq!(turn(0, 1000), (1.0, 0.0));
}

/// The corners of a box as the eye sees them, worked out together, are
/// what the camera gives for each corner alone.
#[test]
fn a_box_is_seen_as_its_corners_are() {
    let cam = Camera {
        eye: [1.5, 6.0, -8.0],
        focal: 800.0,
        centre: (640.0, 416.0),
    };
    let (min, max) = ([-3.0, -0.6, 2.0], [2.0, 1.25, 7.5]);
    let seen = cam.box_to_eye(min, max);
    for (n, corner) in gfx::corners(min, max).iter().enumerate() {
        let alone = cam.to_eye(*corner);
        for k in 0..3 {
            assert!(
                (seen[n][k] - alone[k]).abs() < 1.0e-5,
                "corner {n}: {seen:?}"
            );
        }
    }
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
    let mut w = World::new(first());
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
    let mut w = World::new(first());
    steps(&mut w, 100, Keys { x: 1.0, ..STILL });
    assert!((w.vel[0] - RUN).abs() < 1e-4 && w.vel[2] == 0.0);
    assert!(w.face.0 > 0.99, "it faces where it runs: {:?}", w.face);
    let mut d = World::new(first());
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
    let mut t = World::new(first());
    steps(&mut t, 200, Keys { z: -1.0, ..STILL });
    assert!(t.face.1 < -0.99, "{:?}", t.face);
}

/// A held jump rises to what its speed and gravity give; a short press
/// is a lower hop; both land back on the island.
#[test]
fn a_jump_is_as_high_as_the_key_is_held() {
    let top = |hold: bool| {
        let mut w = World::new(first());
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
    let mut w = World::new(first());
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
    let mut w = World::new(first());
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
    let mut late = World::new(first());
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
    let wall = c1().box_of(8, 0).max[0];
    let mut w = World::new(first());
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
    let mut w = World::new(first());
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
    let mut w = World::new(first());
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
    let slab = &c1().slabs[5];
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
    let mut w = World::new(first());
    w.pos = [slab.x, slab.top + 0.5, slab.z];
    for _ in 0..(3000 / STEP_MS) {
        w.step(STILL);
        if w.ground.is_some() {
            assert_eq!(w.ground, Some(5));
            let b = c1().box_of(5, w.clock_ms);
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
    let spring = &c1().slabs[12];
    assert_eq!(spring.kind, Kind::Spring);
    let mut w = World::new(first());
    w.pos = [spring.x, spring.top + 0.4, spring.z];
    let mut high = 0.0f32;
    for _ in 0..300 {
        w.step(STILL);
        high = high.max(w.pos[1]);
        assert_ne!(w.ground, Some(12), "nobody stands on a spring");
    }
    assert!(high > c1().slabs[13].top + 0.5, "{high}");
}

/// A coin is taken by touching it, once.
#[test]
fn a_coin_is_taken_by_touch() {
    let mut w = World::new(first());
    assert_eq!(w.coins(), 0);
    w.pos = [c1().coins[5][0], 1.4, c1().coins[5][2]];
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
    let (mut a, mut b, mut c) = (
        World::new(first()),
        World::new(first()),
        World::new(first()),
    );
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
    let mut slow = World::new(first());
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
                let mut w = World::new(first());
                // Standing in the middle of the platform when the time comes.
                w.clock_ms = start - 400;
                let b = c1().box_of(slab, w.clock_ms);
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
    let mut w = World::new(first());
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
    let mut w = World::new(first());
    w.pos = [c1().coins[5][0] + 1.0, 1.4, c1().coins[5][2]];
    steps(&mut w, 20, STILL);
    assert_eq!(w.coins(), 0, "a unit from the coin");

    let mut w = World::new(first());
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
    let g = &c1().slabs[c1().goal];
    let at = |dx: f32, up: f32| {
        let mut w = World::new(first());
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
    let mut w = World::new(first());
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
    assert_eq!(w.ground, Some(c1().goal as u8));
    let off = g.z - w.pos[2];
    assert!(off > 0.9 && off < 1.0 && w.pos[0] == g.x, "{:?}", w.pos);
}

/// The first course as it is walked: each platform and the one reached
/// from it.
const ROUTE: [usize; 17] = [0, 1, 2, 3, 4, 5, 6, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];

/// The way a course is walked. A built course is walked in the order of
/// its platforms.
fn route(c: &Course) -> Vec<usize> {
    if c.number == 1 {
        ROUTE.to_vec()
    } else {
        (0..c.slabs.len()).collect()
    }
}

/// Every course, built once.
fn courses() -> &'static [Rc<Course>] {
    thread_local! {
        static ALL: &'static [Rc<Course>] = Box::leak(
            (1..=course::COURSES)
                .map(|n| Rc::new(Course::build(n)))
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        );
    }
    ALL.with(|all| *all)
}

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

/// On every course every hop of the route is within a jump with room to
/// spare: at some moment the gap is at most three quarters of what the
/// figure covers in the air before it is back down at the height the
/// next platform then has. A hop is a hop: the two never touch. And no
/// two platforms are ever over each other, so nothing is in the way
/// overhead.
#[test]
fn every_hop_is_within_reach() {
    for c in courses() {
        let n = c.number;
        for pair in route(c).windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let speed = if c.slabs[from].kind == Kind::Spring {
                world::SPRING
            } else {
                JUMP
            };
            let (mut nearest, mut best) = (f32::MAX, f32::MAX);
            for t in (0..14_000).step_by(20) {
                let (a, b) = (c.box_of(from, t), c.box_of(to, t));
                let g = gap(&a, &b);
                nearest = nearest.min(g);
                let reach = course::reach(speed, b.max[1] - a.max[1]);
                if reach > 0.0 {
                    best = best.min(g / reach);
                }
            }
            assert!(
                nearest > 0.15,
                "course {n}, {from} to {to} touch: a hop should be a hop"
            );
            assert!(
                best <= 0.75,
                "course {n}, {from} to {to}: the gap is never less than {best} of the reach"
            );
        }
        for a in 0..c.slabs.len() {
            for b in a + 1..c.slabs.len() {
                for t in (0..14_000).step_by(40) {
                    assert!(
                        !overlap(&c.box_of(a, t), &c.box_of(b, t)),
                        "course {n}: {a} and {b} at {t}"
                    );
                }
            }
        }
    }
}

/// What the bot does now, and the time it gives the world for it.
struct Move {
    keys: Keys,
    jump: bool,
    dt_ms: i32,
}

/// The time the world is given for each of the bot's moves.
#[derive(Clone, Copy, PartialEq)]
enum Pace {
    /// A step of the world.
    Steps,
    /// Frames as a screen at 60 Hz gives them: 16, 17, 17 ms.
    Screen,
    /// Frames of 16 ms, as the conformance suite gives them.
    Steady,
}

/// A player made of code. It walks the route: runs to the middle of the
/// next platform, jumps at the edge and holds the key, and waits in the
/// middle of where it stands for a platform that moves to come near.
/// Before it leaves a platform it tries the way to the middle of the
/// next on a copy of the world, and stays where it is while that way
/// ends in a fall or a hit: so it waits for a foe to pass, and for a
/// platform that goes up and down to come within a jump.
#[derive(Clone)]
struct Bot {
    route: Vec<usize>,
    /// The place in `route` it is heading for.
    leg: usize,
    /// The time it gives the world for each move.
    pace: Pace,
    /// Moves made.
    n: u32,
    /// The way to the next platform has been tried and went well.
    sure: bool,
    /// Moves to stay before the way is tried again.
    hold: u32,
    /// It is the copy that tries a way: it goes and does not try.
    trying: bool,
}

impl Bot {
    fn new(c: &Course, pace: Pace) -> Self {
        Self {
            route: route(c),
            leg: 1,
            pace,
            n: 0,
            sure: false,
            hold: 0,
            trying: false,
        }
    }

    fn dt(&self) -> i32 {
        match self.pace {
            Pace::Steps => STEP_MS,
            Pace::Screen => 16 + i32::from(!self.n.is_multiple_of(3)),
            Pace::Steady => 16,
        }
    }

    /// The keys that take the figure towards (`x`, `z`).
    fn towards(w: &World, x: f32, z: f32) -> (f32, f32) {
        let key = |d: f32| -> f32 {
            if d > 0.12 {
                1.0
            } else if d < -0.12 {
                -1.0
            } else {
                0.0
            }
        };
        (key(x - w.pos[0]), key(z - w.pos[2]))
    }

    /// What it does when the way ahead is clear; `wait` keeps it in the
    /// middle of where it stands.
    fn go(&mut self, w: &World, wait: bool) -> (Keys, bool) {
        let c = &w.course;
        loop {
            let mut jump = false;
            let (here, next) = (self.route[self.leg - 1], self.route[self.leg]);
            let (hb, nb) = (c.box_of(here, w.clock_ms), c.box_of(next, w.clock_ms));
            let middle = |b: &Aabb| ((b.min[0] + b.max[0]) / 2.0, (b.min[2] + b.max[2]) / 2.0);
            let aim = middle(&nb);
            let to = (aim.0 - w.pos[0], aim.1 - w.pos[2]);
            let far = (to.0 * to.0 + to.1 * to.1).sqrt();
            // There: on it and at its middle, or thrown by the spring.
            let there = if c.slabs[next].kind == Kind::Spring {
                w.vel[1] > 12.0
            } else {
                w.ground == Some(next as u8) && far < 0.3
            };
            if there && self.leg + 1 < self.route.len() {
                self.leg += 1;
                self.sure = false;
                continue;
            }
            let on_here = w.ground == Some(here as u8);
            // A platform that moves is too far yet: wait in the middle
            // of this one.
            let moves = c.slabs[here].period_ms != 0 || c.slabs[next].period_ms != 0;
            let wait = on_here && (wait || moves && gap(&hb, &nb) > 1.35);
            let (kx, kz) = if wait {
                let m = middle(&hb);
                Self::towards(w, m.0, m.1)
            } else {
                Self::towards(w, aim.0, aim.1)
            };
            if on_here && !wait && (kx != 0.0 || kz != 0.0) {
                // A step further the way the keys go is off the edge: jump.
                let len = (kx * kx + kz * kz).sqrt();
                let ahead = (w.pos[0] + kx / len * 0.3, w.pos[2] + kz / len * 0.3);
                jump = ahead.0 < hb.min[0]
                    || ahead.0 > hb.max[0]
                    || ahead.1 < hb.min[2]
                    || ahead.1 > hb.max[2];
            }
            return (
                Keys {
                    x: kx,
                    z: kz,
                    hold: true,
                },
                jump,
            );
        }
    }

    /// The way from here to the middle of the next platform, and past a
    /// spring to where it throws, on a copy of the world: true when it
    /// gets there in eight seconds without a fall or a hit.
    fn tried(&self, w: &World) -> bool {
        let mut b = self.clone();
        b.trying = true;
        // The copy makes this move over again: with the time of this
        // frame, not of the next (granskning 0022:2).
        b.n -= 1;
        let mut w = w.clone();
        let c = w.course.clone();
        let spring = c.slabs[self.route[self.leg]].kind == Kind::Spring;
        let past = (self.leg + usize::from(spring)).min(self.route.len() - 1);
        let (hearts, falls) = (w.hearts, w.falls);
        let mut left_ms = 8000;
        while left_ms > 0 {
            let m = b.play(&w);
            if m.jump {
                w.press_jump();
            }
            w.advance(m.dt_ms, m.keys);
            left_ms -= m.dt_ms;
            if w.hearts < hearts || w.falls > falls {
                return false;
            }
            if b.leg > past || w.won {
                return true;
            }
        }
        false
    }

    fn play(&mut self, w: &World) -> Move {
        let dt_ms = self.dt();
        self.n += 1;
        // Where it stands when the move is made, after any arrival.
        let _ = self.go(w, false);
        let here = self.route[self.leg - 1];
        let unsure = w.ground == Some(here as u8) && !self.sure && !self.trying;
        if unsure {
            if self.hold > 0 {
                self.hold -= 1;
            } else if self.tried(w) {
                self.sure = true;
            } else {
                self.hold = (48 / dt_ms) as u32;
            }
        }
        let (keys, jump) = self.go(w, unsure && !self.sure);
        Move { keys, jump, dt_ms }
    }
}

/// The eye of the page over a world.
fn eye_over(w: &World) -> V3 {
    [
        w.cam[0],
        w.cam[1] + LOOK_UP + EYE_UP,
        w.cam[2] + LOOK_AHEAD - EYE_BACK,
    ]
}

/// Everything the page puts in order on course `c`, in the page's order.
fn boxes_of(w: &World) -> Vec<Aabb> {
    let c: &Course = &w.course;
    let mut boxes: Vec<Aabb> = (0..c.slabs.len())
        .map(|i| scene::slab_box(&c.slabs[i], &c.box_of(i, w.clock_ms)))
        .collect();
    boxes.extend((0..c.isles.len()).map(|n| scene::isle_box(c, n)));
    boxes.extend(
        (0..c.slabs.len())
            .filter(|&i| c.slabs[i].check)
            .map(|i| scene::flag_box(c, i)),
    );
    boxes.extend((0..c.way_trees).map(|n| scene::tree_box(c, n)));
    boxes.extend((0..c.coins.len()).map(|i| actors::coin_box(c, i)));
    let mut body = w.body();
    body.max[1] += 0.3;
    boxes.push(body);
    boxes.push(actors::beacon_box(c));
    boxes
}

/// The bot finishes every course on the world alone, step by step: it
/// reaches the beacon, never falls, is never hit, and has taken every
/// coin and every heart, so each of them is where the route passes; and
/// it is there before the time that earns no more for speed. On the
/// first course, all the way, the order the boxes are drawn in never
/// puts one before a box that only it can hide: that course has no ring
/// of boxes hiding each other from anywhere the camera goes.
#[test]
fn every_course_can_be_finished_with_every_coin() {
    for c in courses() {
        let n = c.number;
        let mut w = World::new(c.clone());
        let mut bot = Bot::new(c, Pace::Steps);
        let mut out = Vec::new();
        let mut steps = 0;
        while !w.won {
            let m = bot.play(&w);
            if m.jump {
                w.press_jump();
            }
            w.step(m.keys);
            steps += 1;
            assert!(
                steps < 90_000,
                "course {n}: six minutes and not there: leg {} of {} at {:?}",
                bot.leg,
                bot.route.len(),
                w.pos
            );
            assert_eq!(
                (w.falls, w.hits),
                (0, 0),
                "course {n}: fell or was hit on leg {} at step {steps}",
                bot.leg
            );
            if n == 1 && steps % 40 == 0 {
                let (eye, boxes) = (eye_over(&w), boxes_of(&w));
                order(&boxes, None, eye, &mut out);
                assert_eq!(out.len(), boxes.len());
                for (at, &late) in out.iter().enumerate() {
                    for &early in &out[..at] {
                        let (e, l) = (&boxes[usize::from(early)], &boxes[usize::from(late)]);
                        assert!(
                            !(hides(l, e, eye) && !hides(e, l, eye)),
                            "step {steps}: box {early} is drawn before {late}, which it hides"
                        );
                    }
                }
            }
        }
        assert_eq!(
            w.coins(),
            c.coins.len() as u32,
            "course {n}: coins missed: {:032b}",
            !w.taken & ((1u64 << c.coins.len()) - 1) as u32
        );
        assert_eq!(
            w.picked.count_ones(),
            c.hearts.len() as u32,
            "course {n}: a heart missed"
        );
        // At the beacon the figure stands a step from it, not in its pedestal.
        let g = &c.slabs[c.goal];
        assert_eq!(w.ground, Some(c.goal as u8));
        let (dx, dz) = (w.pos[0] - g.x, w.pos[2] - g.z);
        assert!((dx * dx + dz * dz).sqrt() > 0.9, "{dx}, {dz}");
        assert!(
            w.clock_ms < c.par_ms,
            "course {n}: {} ms against {}",
            w.clock_ms,
            c.par_ms
        );
        eprintln!(
            "course {n:2}: {:2} platforms, {:2} coins, {:2} foes, the bot's game {:6} ms of {:6}",
            c.slabs.len(),
            c.coins.len(),
            c.mobs.len(),
            w.clock_ms,
            c.par_ms
        );
    }
}

/// A page in a window, with storage granted and nothing kept.
fn page(width: f32, height: f32) -> Page {
    mock::reset();
    sheets();
    THINGS.with(|most| most.set(0));
    mock::with(|h| h.caps.storage = true);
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

thread_local! {
    /// The most the things of the world cost in a frame since the page
    /// was made, as the pen reckons.
    static THINGS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn frame(p: &mut Page, dt_ms: i32) -> u32 {
    let ops = mock::run_frame(p, dt_ms).unwrap();
    THINGS.with(|most| most.set(most.get().max(p.meter.things)));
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
    assert_eq!(p.world, World::new(first()), "no time has passed");
    let said = texts();
    assert!(said.iter().any(|t| t == "Hopp"));
    assert!(said.iter().any(|t| t.starts_with("Plattformsspel i 3D")));
    assert!(said
        .iter()
        .any(|t| t == "Bana 1 · Liv 3 · Poäng 0 · Mynt 0 av 12 · Tid 0:00"));
    assert!(said.iter().any(|t| t == "Bana 1 av 24, Ängarna."));
    assert!(said.iter().any(|t| t == "Vänster och höger väljer bana."));
    assert!(said.iter().any(|t| t == "Topplistan är tom."));
    for button in ["Börja", "Förra", "Nästa"] {
        assert!(said.iter().any(|t| t == button), "{button}");
    }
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
    assert!(said.iter().any(|t| t == "Fortsätt") && said.iter().any(|t| t == "Avsluta"));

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
    // A press on "Avsluta" ends the run; Enter then goes back to the
    // start, where the course is as it was before anyone played.
    let l = p.layout();
    assert!(p.event(Event::PointerDown {
        x: l.quit.x + 8.0,
        y: l.quit.y + 8.0,
        button: button::PRIMARY,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(p.phase, Phase::Over);
    assert!(press(&mut p, key::ENTER));
    assert_eq!((p.phase, &p.world), (Phase::Ready, &World::new(first())));
}

/// What a frame's world sent, by the page's own ops: its drawing ops
/// (those before the bar and the card), the bytes of display list they
/// are (SPEC-C.1.2, SPEC-D.3.1), and what the host charges for them in
/// bytes: a path's commands twice, once read and once written.
fn sent(p: &Page) -> (u32, u32, u32) {
    mock::with(|h| {
        let (mut bytes, mut charged) = (0, 0);
        for op in &h.frame_ops()[..p.meter.ops as usize] {
            match op {
                mock::Op::Rect { .. } => {
                    bytes += 25;
                    charged += 25;
                }
                mock::Op::Path { bytes: cmds, .. } => {
                    bytes += 11 + cmds.len() as u32;
                    charged += 11 + 2 * cmds.len() as u32;
                }
                mock::Op::Sprite { .. } => {
                    bytes += 28;
                    charged += 28;
                }
                other => panic!("the world draws rectangles, paths and sprites, not {other:?}"),
            }
        }
        (p.meter.ops, bytes, charged)
    })
}

/// The five levels: each sends more than the one before, about twice as
/// much up to the fourth (from the first to the second nearly three
/// times: the figure and the foes are a sprite each at every level, so
/// the first sends less than in `hopp`); the keys 1 to 5 choose, in the row over the
/// letters and on the number pad, at rest and in play, and a held key
/// chooses once; the button goes round. The page counts what it sends as
/// the ops say it is, and its line at the bottom says so.
#[test]
fn five_levels() {
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    assert_eq!(p.q, 3, "it starts in the middle");
    let mut was = (0, 0, 0);
    let mut sizes = Vec::new();
    for q in 1..=5u8 {
        assert!(press(&mut p, KEY_1 + i32::from(q) - 1), "drawn again");
        assert_eq!(p.q, q);
        frame(&mut p, 0);
        let now = sent(&p);
        assert_eq!(
            now.1, p.meter.bytes,
            "level {q}: the pen counts what it sends"
        );
        assert!(
            now.0 > was.0 && now.1 > was.1,
            "level {q}: {now:?} after {was:?}"
        );
        // What the frame is reckoned to cost, in hundredths of the eight
        // million a frame may cost, to the nearest.
        let share = (p.meter.cost as f32 / 80_000.0).round() as u32;
        let line = cat(&[
            "Grafik ",
            &number(u32::from(q)),
            " av 5 · ",
            &number(now.0),
            " ritsteg · ",
            &number(now.1.div_ceil(1000)),
            " kB · budget ≈ ",
            &number(share),
            " %",
        ]);
        assert!(texts().contains(&line), "{line}: {:?}", texts());
        assert!((5..90).contains(&share), "{share}");
        assert!(texts()
            .iter()
            .any(|t| *t == cat(&["Grafik ", &number(u32::from(q))])));
        sizes.push(now.2);
        was = now;
    }
    eprintln!("bytes charged at levels 1 to 5: {sizes:?}");
    for pair in sizes.windows(2) {
        let ratio = pair[1] as f32 / pair[0] as f32;
        assert!((1.25..2.85).contains(&ratio), "{sizes:?}");
    }
    assert!(sizes[4] > 8 * sizes[0], "{sizes:?}");
    // The number pad, and a key that is held.
    assert!(press(&mut p, KEY_PAD_1 + 1));
    assert_eq!(p.q, 2);
    p.event(Event::KeyDown {
        code: KEY_1 + 4,
        modifiers: Modifiers::default(),
        repeat: true,
    });
    assert_eq!(p.q, 2, "a held key is one press");
    // The keys beside them choose nothing.
    press(&mut p, KEY_1 + 5);
    press(&mut p, KEY_1 - 1);
    assert_eq!(p.q, 2);
    // In play too.
    press(&mut p, key::SPACE);
    frame(&mut p, 0);
    assert!(press(&mut p, KEY_1 + 3));
    assert_eq!((p.q, p.phase), (4, Phase::Running));
    // The button: one more each time, and after the last the first.
    let l = p.layout();
    let (x, y) = (l.level.x + l.level.w / 2.0, l.level.y + l.level.h / 2.0);
    for expected in [5, 1, 2] {
        p.event(Event::PointerDown {
            x,
            y,
            button: button::PRIMARY,
            modifiers: Modifiers::default(),
        });
        p.event(Event::PointerUp {
            x,
            y,
            button: button::PRIMARY,
            modifiers: Modifiers::default(),
        });
        assert_eq!(p.q, expected);
    }
    assert_eq!(
        p.phase,
        Phase::Running,
        "the press was the button's, not the game's"
    );
}

/// When the host says a frame took too long the page goes down a level,
/// to the lowest and no further; each draws less than the one before.
#[test]
fn a_budget_event_means_less() {
    let mut p = page(1280.0, 800.0);
    press(&mut p, KEY_1 + 4);
    let warn = Event::Budget {
        used_ms: 9,
        allowed_ms: 8,
        last_warning: false,
    };
    let mut was = frame(&mut p, 0);
    for q in (1..=4).rev() {
        assert!(!p.event(warn));
        assert_eq!(p.q, q);
        let now = frame(&mut p, 0);
        assert!(now < was, "level {q}: {now} ops after {was}");
        was = now;
    }
    assert!(!p.event(warn));
    assert_eq!(p.q, 1);
    assert_eq!(frame(&mut p, 0), was, "there is no less than the least");
}

/// A narrow window draws the same world, with the short count in its bar
/// and the short line at the bottom, and the long ones in the tree.
#[test]
fn narrow() {
    let mut p = page(400.0, 700.0);
    assert!(frame(&mut p, 0) > 60);
    assert!(p.layout().narrow);
    assert!(texts()
        .iter()
        .any(|t| t == "Bana 1 · Liv 3 · Poäng 0 · Mynt 0 av 12 · Tid 0:00"));
    assert!(texts()
        .iter()
        .any(|t| t.starts_with("Grafik 3 av 5 · ") && t.contains(" ritsteg · ")));
    mock::with(|h| {
        let drawn = |wanted: &dyn Fn(&str) -> bool| {
            h.frame_ops()
                .iter()
                .any(|o| matches!(o, mock::Op::Text { text, .. } if wanted(text)))
        };
        assert!(drawn(&|t| t == "B1 · 3 liv · 0"));
        assert!(drawn(
            &|t| t.starts_with("Grafik 3 av 5 · ") && t.ends_with(" steg")
        ));
    });
    // The level's button is beside where the pause button is.
    let l = p.layout();
    assert!(l.level.x > l.bar.x + 150.0 && l.level.x + l.level.w < l.pause.x);
}

/// One course through the page, from the card before it to its beacon,
/// with the frames a 60 Hz screen gives and nothing but key events and
/// held keys: what the bot sees is the world, what it does is press
/// keys. Returns what every frame drew and, of the whole course, the
/// most ops and the most the pen reckoned a frame to cost.
fn play_through(p: &mut Page) -> (Vec<Vec<mock::Op>>, u32, u32) {
    let mut frames = Vec::new();
    let (mut most, mut dearest) = (0, 0);
    assert!(press(p, key::ENTER));
    assert_eq!(p.phase, Phase::Running);
    let mut bot = Bot::new(&p.world.course, Pace::Screen);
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
        most = most.max(frame(p, m.dt_ms));
        dearest = dearest.max(p.meter.cost);
        frames.push(mock::with(|h| h.frame_ops().to_vec()));
        n += 1;
        assert!(n < 12_000, "leg {} at {:?}", bot.leg, p.world.pos);
    }
    // What the bot tried on its copy is what happened: in these frames
    // too it never fell and was never hit.
    assert_eq!(
        (p.world.falls, p.world.hits),
        (0, 0),
        "course {}",
        p.world.course.number
    );
    (frames, most, dearest)
}

/// The bot plays the page to the first beacon with every coin and no
/// fall, at every level and in a narrow window too. No frame on the way
/// is reckoned to cost what would make the pen draw plainly, and nothing
/// is refused by the host. At the beacon the page is at rest and says
/// what the course earned, with paper in the air; Enter goes on to the
/// next course with the hearts and the points the run has.
#[test]
fn the_page_can_be_played_to_the_end() {
    for (q, most_ops) in [(1u8, 200), (3, 1100), (5, 3000)] {
        for (w, h) in [(1280.0, 800.0), (400.0, 700.0)] {
            let mut p = page(w, h);
            p.set_level(q);
            let (frames, most, dearest) = play_through(&mut p);
            eprintln!(
                "level {q} in {w} x {h}: {} frames, at most {most} ops, {dearest} fuel reckoned",
                frames.len()
            );
            assert_eq!((p.phase, p.q), (Phase::Cleared, q));
            assert_eq!((p.world.coins(), p.world.falls), (12, 0));
            assert!(most <= most_ops, "{most} ops in a frame");
            assert!(dearest < ROOM, "{dearest} of {ROOM}");
            assert_eq!(
                p.fx.live() > 0,
                q > 1,
                "paper at the beacon: {}",
                p.fx.live()
            );
        }
    }
    let mut p = page(1280.0, 800.0);
    play_through(&mut p);
    let asked = requests();
    let at_rest = frame(&mut p, 16);
    assert_eq!(requests(), asked, "at the beacon the page is at rest");
    let first = mock::with(|h| h.frame_ops().to_vec());
    assert_eq!(frame(&mut p, 16), at_rest);
    assert!(
        first == mock::with(|h| h.frame_ops().to_vec()),
        "and so is its picture"
    );
    let said = texts();
    assert!(said.iter().any(|t| t == "Bana 1 klar") && said.iter().any(|t| t == "Nästa bana"));
    assert!(said.iter().any(|t| t.starts_with("Mynt 12 av 12 · Tid ")));
    // Twelve coins, the beacon, every coin, and the seconds under the
    // course's time.
    let seconds = (c1().par_ms - p.world.clock_ms) / 1000;
    assert!(seconds > 15, "{seconds}");
    let earned = 1200 + 500 + 500 + 10 * seconds as u32;
    assert_eq!((p.banked, p.score()), (earned, earned));
    assert!(said
        .iter()
        .any(|t| *t == format!("Poäng {}.", points(earned))));
    assert!(
        !press(&mut p, key::SPACE),
        "Space does not go on by mistake"
    );
    assert!(press(&mut p, key::ENTER));
    assert_eq!(
        (p.phase, &p.world),
        (Phase::Running, &World::new(courses()[1].clone()))
    );
    assert_eq!(p.score(), earned);
    assert_eq!(p.fx.live(), 0, "a new course has clean air");
    assert_eq!(p.board.cleared, 1, "the first course is finished");
}

/// The same keys at the same times give the same display lists, frame
/// for frame, the whole game through, with everything the highest level
/// has in the air (SPEC-2.1.5).
#[test]
fn the_same_game_twice_is_the_same_frames() {
    let play = || {
        let mut p = page(800.0, 600.0);
        p.set_level(5);
        play_through(&mut p).0
    };
    let (first, second) = (play(), play());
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
/// 0020:9). At every level.
#[test]
fn the_page_draws_the_hidden_first() {
    for q in 1..=5 {
        let mut p = page(1280.0, 800.0);
        p.set_level(q);
        frame(&mut p, 0);
        let cam = p.camera();
        // The top of a platform has the colour of grass as far off as its
        // middle is; at level 1 that is its whole top, above it the part
        // within its edge.
        let top = |i: usize| {
            let s = &c1().slabs[i];
            solid(fog(
                LOOKS[0].earth.top,
                cam.to_eye([s.x, s.top, s.z])[2],
                LOOKS[0].haze,
            ))
            .0
        };
        // The first path in that colour around where the middle of the
        // platform's top is in the window.
        let middle = |i: usize| {
            let s = &c1().slabs[i];
            cam.to_window(cam.to_eye([s.x, s.top, s.z]))
        };
        mock::with(|h| {
            let ops = h.frame_ops();
            let first = |i: usize| {
                let (x, y) = middle(i);
                ops.iter()
                    .position(|o| match o {
                        mock::Op::Path {
                            bytes,
                            color,
                            stroke_w,
                        } if *color == top(i) && *stroke_w == 0.0 => {
                            let at = corners(bytes);
                            at.iter().any(|c| c.0 < x)
                                && at.iter().any(|c| c.0 > x)
                                && at.iter().any(|c| c.1 < y)
                                && at.iter().any(|c| c.1 > y)
                        }
                        _ => false,
                    })
                    .unwrap()
            };
            let (near, beyond) = (first(0), first(1));
            assert!(beyond < near, "level {q}: the one beyond first");
            let antenna = ops.iter().position(is_figure).unwrap();
            assert!(antenna > near, "level {q}: the figure after its island");
        });
    }
}

/// The sea is bands across the whole window that meet edge to edge, from
/// the bottom up to the horizon or the top, and the sky fills the rest:
/// nothing of the window is left undrawn behind the islands, at any
/// level, in a wide window and a tall one, at whole pixels and at a
/// scale and a half.
#[test]
fn the_sea_and_the_sky_fill_the_window() {
    for (w, h, scale) in [
        (1280.0, 800.0, 1.0),
        (400.0, 700.0, 2.0),
        (960.0, 640.0, 1.5),
    ] {
        for q in 1..=5u8 {
            mock::reset();
            sheets();
            mock::with(|h| h.caps.storage = true);
            let mut p = Page::init(
                Window {
                    width: w,
                    height: h,
                    scale,
                },
                0,
            )
            .unwrap();
            p.set_level(q);
            frame(&mut p, 0);
            mock::with(|h_| {
                // The bands come first: whole-width rectangles, the sky's
                // from the top down and then the sea's from the bottom up.
                let bands: Vec<(f32, f32)> = h_
                    .frame_ops()
                    .iter()
                    .map_while(|o| match o {
                        mock::Op::Rect {
                            x,
                            y,
                            w: wide,
                            h: tall,
                            radius,
                            color,
                        } if *x == 0.0 && *wide == w && *radius == 0.0 && color & 0xFF == 0xFF => {
                            Some((*y, *y + *tall))
                        }
                        mock::Op::Path { .. } => Some((-1.0, -1.0)),
                        _ => None,
                    })
                    .filter(|b| b.0 >= 0.0)
                    .collect();
                let mut covered: Vec<(f32, f32)> = bands.clone();
                covered.sort_by(|a, b| a.0.total_cmp(&b.0));
                assert!(covered.len() >= 4, "{w} x {h} level {q}: {covered:?}");
                assert_eq!(covered[0].0, 0.0, "from the top");
                assert_eq!(covered[covered.len() - 1].1, h, "to the bottom");
                for pair in covered.windows(2) {
                    assert_eq!(pair[0].1, pair[1].0, "{w} x {h} level {q}: {pair:?}");
                }
                for (top, bottom) in &covered {
                    assert!(bottom > top);
                    let on_pixel = |v: f32| (v * scale - (v * scale).round()).abs() < 1.0e-3;
                    assert!(on_pixel(*top) && on_pixel(*bottom), "{top}..{bottom}");
                }
            });
        }
    }
}

/// What is drawn with a pen.
type Drawing = Box<dyn FnOnce(&mut Pen)>;

/// A page that is one drawing with a pen.
/// The eye [`with_pen`] draws with.
fn with_cam() -> Camera {
    Camera {
        eye: [0.0, 5.8, -7.8],
        focal: 600.0,
        centre: (400.0, 312.0),
    }
}

struct Sketch {
    q: u8,
    draw: Option<Drawing>,
}

impl App for Sketch {
    fn init(_: Window, _: i32) -> Result<Self, VyError> {
        Err(VyError::Arg)
    }

    fn frame(&mut self, f: &mut Frame, _: i32) -> Result<(), VyError> {
        let cam = with_cam();
        let window = Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        };
        let mut pen = Pen::new(f, cam, self.q, window, ROOM, &LOOKS[0]);
        if let Some(draw) = self.draw.take() {
            draw(&mut pen);
        }
        Ok(())
    }

    fn event(&mut self, _: Event<'_>) -> bool {
        false
    }

    fn resize(&mut self, _: Window) {}
}

/// A pen on a window of 800 by 600 with the eye behind and above the
/// origin, and what it has sent.
fn with_pen(q: u8, draw: impl FnOnce(&mut Pen) + 'static) -> Vec<mock::Op> {
    mock::reset();
    sheets();
    mock::with(|h| h.caps.storage = true);
    let mut sketch = Sketch {
        q,
        draw: Some(Box::new(draw)),
    };
    mock::run_frame(&mut sketch, 0).unwrap();
    mock::with(|h| h.frame_ops().to_vec())
}

/// A box is drawn as the faces the eye is on the outside of: three of a
/// box below and ahead, two of one straight ahead, one from straight
/// above, none of one that is behind the eye or off the window. A box
/// along the axes and the same box as any solid give the same paths.
#[test]
fn a_solid_is_its_faces_towards_the_eye() {
    let count = |min: V3, max: V3| {
        with_pen(3, move |pen| {
            pen.block(min, max, (200, 100, 50), 5.0, 0).unwrap()
        })
        .len()
    };
    assert_eq!(
        count([2.0, 0.0, 2.0], [3.0, 1.0, 3.0]),
        3,
        "top, left, near"
    );
    assert_eq!(count([-0.5, 0.0, 2.0], [0.5, 1.0, 3.0]), 2, "top and near");
    assert_eq!(
        count([-0.5, 7.0, 2.0], [0.5, 8.0, 3.0]),
        0,
        "what is above the eye is above a wide window"
    );
    assert_eq!(
        count([-0.5, 0.0, -30.0], [0.5, 1.0, -29.0]),
        0,
        "behind the eye"
    );
    assert_eq!(
        count([60.0, 0.0, 2.0], [61.0, 1.0, 3.0]),
        0,
        "off the window"
    );
    for (min, max) in [
        ([2.0, 0.0, 2.0], [3.0, 1.0, 3.0]),
        ([-4.0, 3.0, 9.0], [-2.5, 7.5, 12.0]),
        ([-6.0, -3.0, 12.0], [-4.5, -1.0, 14.0]),
    ] {
        let tint = (120, 200, 160);
        let block = with_pen(3, move |pen| pen.block(min, max, tint, 20.0, 0).unwrap());
        let hexa = with_pen(3, move |pen| {
            pen.hexa(&gfx::corners(min, max), tint, &gfx::SHADE, 20.0, 0)
                .unwrap();
        });
        assert!(!block.is_empty() && block == hexa, "{min:?}");
    }
    // A box that reaches behind the eye is cut at the near plane, not
    // left out: the floor the eye stands over.
    let floor = with_pen(3, |pen| {
        pen.block([-3.0, -0.6, -12.0], [3.0, 0.0, 3.0], (9, 9, 9), 5.0, 0)
            .unwrap();
    });
    assert_eq!(floor.len(), 1);
    let mock::Op::Path { bytes, .. } = &floor[0] else {
        panic!("{floor:?}")
    };
    assert!(
        corners(bytes).iter().any(|c| c.1 > 600.0),
        "it goes on below the window"
    );
    // A face is drawn a part of a pixel larger than it is, each corner
    // that much further from the middle across and down, so that it laps
    // over its neighbours and nothing shows in the seam.
    let top = [
        [2.0, 1.0, 2.0],
        [2.0, 1.0, 3.0],
        [3.0, 1.0, 3.0],
        [3.0, 1.0, 2.0],
    ];
    let ops = with_pen(3, move |pen| {
        pen.flat(&top, solid((1, 2, 3)), 0.0).unwrap();
        assert!(pen.face(&top, solid((1, 2, 3))).unwrap());
    });
    let [mock::Op::Path { bytes: exact, .. }, mock::Op::Path { bytes: grown, .. }] = &ops[..]
    else {
        panic!("{ops:?}")
    };
    let (exact, grown) = (corners(exact), corners(grown));
    let middle = exact
        .iter()
        .fold((0.0, 0.0), |m, c| (m.0 + c.0 / 4.0, m.1 + c.1 / 4.0));
    for (e, g) in exact.iter().zip(&grown) {
        let out = (
            (g.0 - e.0) * (e.0 - middle.0).signum(),
            (g.1 - e.1) * (e.1 - middle.1).signum(),
        );
        assert!(
            (out.0 - gfx::GROW).abs() < 1.0e-3 && (out.1 - gfx::GROW).abs() < 1.0e-3,
            "{e:?} became {g:?}"
        );
    }
    // The faces skipped are left out.
    let skipped = with_pen(3, |pen| {
        pen.block(
            [2.0, 0.0, 2.0],
            [3.0, 1.0, 3.0],
            (9, 9, 9),
            5.0,
            1 << gfx::TOP,
        )
        .unwrap();
    });
    assert_eq!(skipped.len(), 2);
}

/// The pen reckons what it sends; past what a frame has room for it
/// draws as the lowest level does, and what the picture can do without
/// is left out.
#[test]
fn the_pen_keeps_within_a_frame() {
    with_pen(5, |pen| {
        assert!(pen.room() && pen.cost > 0 && pen.bytes == 0);
        let before = pen.cost;
        pen.rect(10.0, 10.0, 20.0, 20.0, solid((1, 2, 3))).unwrap();
        assert_eq!(pen.bytes, 25);
        let rect = pen.cost - before;
        assert!(
            rect >= 25 * gfx::BYTE,
            "what the host charges, and the page's work"
        );
        pen.poly(
            &[(0.0, 0.0), (9.0, 0.0), (9.0, 9.0), (0.0, 9.0)],
            solid((1, 2, 3)),
            0.0,
        )
        .unwrap();
        assert_eq!(pen.bytes, 25 + 56);
        let quad = pen.cost - before - rect;
        assert!(
            quad >= (56 + 45) * gfx::BYTE,
            "the commands are charged twice: {quad}"
        );
        // Off the window nothing is sent; the work it took to find out is
        // reckoned, and is less than sending it.
        let was = (pen.bytes, pen.cost);
        pen.rect(-50.0, 10.0, 20.0, 20.0, solid((1, 2, 3))).unwrap();
        pen.poly(
            &[(900.0, 0.0), (990.0, 0.0), (990.0, 9.0)],
            solid((1, 2, 3)),
            0.0,
        )
        .unwrap();
        assert_eq!(pen.bytes, was.0);
        assert!(pen.cost > was.1 && pen.cost - was.1 < rect + quad - (25 + 101) * gfx::BYTE);
        assert_eq!(pen.q, 5);
        while pen.room() {
            pen.rect(10.0, 10.0, 20.0, 20.0, solid((1, 2, 3))).unwrap();
        }
        assert!(pen.cost >= ROOM && pen.cost < ROOM + rect);
        assert_eq!(pen.q, 1, "the rest of the frame is drawn plainly");
    });
}

/// What flies starts the same in every game and ends: a burst is as many
/// specks as its level says, none at the lowest; they fall, shrink and
/// are gone; never more at once than there is room for.
#[test]
fn specks_come_and_go() {
    let mut a = Fx::new();
    assert_eq!(a.live(), 0);
    a.coin([0.0, 1.0, 0.0], 1);
    assert_eq!(a.live(), 0, "level 1 has nothing in the air");
    a.coin([0.0, 1.0, 0.0], 3);
    assert_eq!(a.live(), 12);
    a.coin([0.0, 1.0, 0.0], 5);
    assert_eq!(a.live(), 36);
    let mut b = Fx::new();
    b.coin([0.0, 1.0, 0.0], 1);
    b.coin([0.0, 1.0, 0.0], 3);
    b.coin([0.0, 1.0, 0.0], 5);
    let drawn = |fx: &Fx| {
        let fx = fx.clone();
        with_pen(3, move |pen| fx.draw(pen).unwrap())
    };
    for _ in 0..20 {
        a.advance(16);
        b.advance(16);
        assert!(drawn(&a) == drawn(&b), "the same game, the same specks");
    }
    assert!(!drawn(&a).is_empty());
    for _ in 0..40 {
        a.advance(16);
    }
    assert_eq!(a.live(), 0, "a spark is short-lived");
    assert!(drawn(&a).is_empty());
    for _ in 0..10 {
        a.paper([0.0, 1.0, 0.0], 5);
    }
    assert_eq!(a.live(), fx::MOST, "the oldest make room");
    // A frame's time is at most what the world plays of it.
    let mut c = Fx::new();
    c.coin([0.0, 1.0, 0.0], 3);
    let mut d = Fx::new();
    d.coin([0.0, 1.0, 0.0], 3);
    c.advance(5000);
    d.advance(MAX_FRAME_MS);
    assert!(drawn(&c) == drawn(&d));
}

/// What happens in the game is seen in the air: sparks when a coin is
/// taken, and the spring out after it has thrown; nothing at rest.
#[test]
fn the_game_is_seen_in_the_air() {
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    assert_eq!(p.fx.live(), 0);
    press(&mut p, key::SPACE);
    frame(&mut p, 0);
    // Onto the first platform, where a coin is.
    mock::with(|h| h.keys_down.extend([key::UP, key::SPACE]));
    let mut took = None;
    for n in 0..200 {
        if n == 38 {
            press(&mut p, key::SPACE);
        }
        let before = p.fx.live();
        frame(&mut p, 16);
        if p.world.coins() == 1 && took.is_none() {
            took = Some(p.fx.live() - before.min(p.fx.live()));
            break;
        }
    }
    assert!(took.is_some_and(|sparks| sparks >= 10), "{took:?}");
    // The coin is gone from the picture, and the others are not.
    assert!(!p.things.contains(&Thing::Coin(0)));
    assert_eq!(
        p.things
            .iter()
            .filter(|t| matches!(t, Thing::Coin(_)))
            .count()
            + (0..c1().coins.len())
                .filter(|&i| i != 0 && !p.things.contains(&Thing::Coin(i)))
                .count(),
        c1().coins.len() - 1,
        "every other coin is drawn or out of sight"
    );
    assert!(p.things.contains(&Thing::Coin(1)));
    // The sparks are drawn after everything of the world: after the
    // figure's antenna, and nothing of the world after them.
    mock::with(|h| {
        let world = &h.frame_ops()[..p.meter.ops as usize];
        let spark = |o: &mock::Op| {
            matches!(o, mock::Op::Rect { color, .. }
                if *color == solid(fx::GOLD[0]).0 || *color == solid(fx::GOLD[1]).0)
        };
        let first = world.iter().position(spark).expect("sparks in the picture");
        let antenna = world.iter().position(is_figure).unwrap();
        assert!(first > antenna, "the sparks after the figure");
        assert!(
            world[first..]
                .iter()
                .all(|o| matches!(o, mock::Op::Rect { radius, .. } if *radius == 0.0)),
            "after the first spark only what is in the air"
        );
    });
    // The spring: put the figure over it and let it fall.
    let spring = c1()
        .slabs
        .iter()
        .position(|s| s.kind == Kind::Spring)
        .unwrap();
    p.world.pos = [
        c1().slabs[spring].x,
        c1().slabs[spring].top + 0.4,
        c1().slabs[spring].z,
    ];
    p.world.vel = [0.0; 3];
    p.world.ground = None;
    mock::with(|h| h.keys_down.clear());
    let mut out = 0;
    for _ in 0..40 {
        frame(&mut p, 16);
        out = out.max(p.pop_ms);
    }
    assert!(out > POP_MS - 40, "the spring jumped out: {out}");
    assert_eq!(p.pop_ms, 0, "and went back");
}

/// The line at the bottom says how the frames have gone: nothing before
/// the first, then the mean of the last 32, in frames a second and in
/// milliseconds with a decimal.
#[test]
fn the_pace_is_the_mean_of_the_last_frames() {
    let mut m = Meter::NEW;
    assert_eq!(m.pace(), None);
    for n in 0..9 {
        m.tick(16 + i32::from(n % 3 != 0));
    }
    assert_eq!(m.pace(), Some((60, 167)), "16, 17, 17 ms is 60 Hz");
    for _ in 0..32 {
        m.tick(7);
    }
    assert_eq!(m.pace(), Some((143, 70)), "the old frames are forgotten");
    m.tick(100_000);
    m.tick(-5);
    assert!(m.pace().is_some(), "a frame's time is kept within a byte");
    // Through the page: after a second of play at 60 Hz.
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    assert!(
        texts().iter().all(|t| !t.contains("bilder/s")),
        "not before the first"
    );
    press(&mut p, key::SPACE);
    frame(&mut p, 5000);
    for n in 0..60 {
        frame(&mut p, 16 + i32::from(n % 3 != 0));
    }
    assert!(
        texts()
            .iter()
            .any(|t| t.starts_with("Grafik 3 av 5 · 60 bilder/s · 16,7 ms · ")),
        "{:?}",
        texts()
    );
}

/// How long the figure is in the air from a platform to something
/// `drop` lower (higher when below zero), leaving with the speed `up`:
/// nothing when it cannot get that high.
fn airtime(drop: f32, up: f32) -> f32 {
    let apex = up * up / (2.0 * GRAVITY);
    if drop < -apex {
        return 0.0;
    }
    up / GRAVITY + (2.0 * (apex + drop) / GRAVITY).sqrt()
}

/// Nobody lands on an island that is only there to be seen (it has no
/// floor, so a figure that did would sink through what looks like one):
/// from no platform of the way, wherever it is in its time, does a jump
/// come down on the top of an island beside the way. The jump is the
/// longest there is: full speed, the key held, as late after the edge as
/// a jump still counts, from a figure standing as far out over the edge
/// as it can and landing with as little of itself as it can, with the
/// platform's speed added, and the spring's throw from the spring. A
/// quarter of a unit is left over. The islands far below are under where
/// a figure that fell is put back. No island reaches into another or
/// into the way's.
///
/// What this does not say: a figure that falls past an island beside the
/// way can brush its side or its rock on the way down (granskning
/// 0021:3). It is falling then, and is put back.
#[test]
fn what_is_only_seen_is_out_of_reach() {
    let late = world::COYOTE_MS as f32 / 1000.0;
    let mut least = f32::MAX;
    for c in courses() {
        let k = c.number;
        let boxes: Vec<Aabb> = (0..c.isles.len()).map(|n| scene::isle_box(c, n)).collect();
        // What a jump can start from: every platform, and the head of
        // every foe that can be jumped on.
        let mut from: Vec<(Aabb, Aabb, f32, bool)> = Vec::new();
        for (i, s) in c.slabs.iter().enumerate() {
            // Wherever the platform is in its time, and as fast as it
            // goes there.
            for t in (0..s.period_ms.max(1)).step_by(20) {
                let up = if s.kind == Kind::Spring {
                    world::SPRING
                } else {
                    JUMP
                };
                from.push((c.box_of(i, t), c.box_of(i, t + 20), up, true));
            }
        }
        for m in c.mobs.iter().filter(|m| m.soft()) {
            for t in (0..m.period_ms).step_by(20) {
                from.push((m.body(t), m.body(t + 20), JUMP, false));
            }
        }
        for (n, isle) in c.isles.iter().enumerate() {
            if n >= c.near_isles {
                assert!(isle.top < world::FALL_Y, "course {k}, isle {n}");
            }
            for (m, other) in boxes.iter().enumerate().skip(n + 1) {
                assert!(!overlap(&boxes[n], other), "course {k}: isles {n} and {m}");
            }
            for (i, s) in c.slabs.iter().enumerate() {
                for t in (0..s.period_ms.max(1)).step_by(20) {
                    let here = scene::slab_box(s, &c.box_of(i, t));
                    assert!(
                        !overlap(&boxes[n], &here),
                        "course {k}: isle {n} and platform {i}"
                    );
                }
            }
            if n >= c.near_isles {
                continue;
            }
            for (a, b, up, ground) in &from {
                let air = airtime(a.max[1] - isle.top, *up);
                if air == 0.0 {
                    continue;
                }
                // In the air the figure keeps the platform's speed and
                // adds its own, and from the ground it was already
                // running while the late jump was still to come.
                // A foe's speed is its own: the figure leaves its head
                // with what it came with.
                let air = air + if *ground { late } else { 0.0 };
                let mut start = *a;
                for (k, moved) in [(0, b.min[0] - a.min[0]), (2, b.min[2] - a.min[2])] {
                    if *ground {
                        start.min[k] += moved / 0.02 * air;
                        start.max[k] += moved / 0.02 * air;
                    }
                }
                let slack = gap(&boxes[n], &start) - RUN * air - 2.0 * HALF;
                least = least.min(slack);
                assert!(
                    slack > 0.25,
                    "course {k}: isle {n} is {slack} out of reach of {a:?}"
                );
            }
        }
    }
    eprintln!("the island nearest a jump is {least} out of reach");
}

/// Every tree stands on its island: those of the way on a platform that
/// stands still, the others on the island they are drawn with, the far
/// one first of two; and none where a flag is.
#[test]
fn the_trees_stand_on_their_islands() {
    for c in courses() {
        let on = |t: &course::Tree, b: &Aabb| {
            (t.at[1] - b.max[1]).abs() < 1.0e-4
                && t.at[0] > b.min[0] + 0.3
                && t.at[0] < b.max[0] - 0.3
                && t.at[2] > b.min[2] + 0.3
                && t.at[2] < b.max[2] - 0.3
        };
        for (n, t) in c.trees.iter().enumerate() {
            assert!((2..=4).contains(&t.from), "tree {n}");
            if n < c.way_trees {
                let home = (0..c.slabs.len())
                    .find(|&i| c.slabs[i].period_ms == 0 && on(t, &c.box_of(i, 0)))
                    .unwrap_or_else(|| panic!("tree {n} stands on nothing"));
                assert!(c.slabs[home].kind != Kind::Spring);
                if c.slabs[home].check {
                    let flag = scene::flag_box(c, home);
                    assert!(
                        !overlap(&scene::tree_box(c, n), &flag),
                        "tree {n} in the flag"
                    );
                }
                assert_eq!(t.from, 2);
                continue;
            }
            let home = (0..c.isles.len())
                .find(|&i| {
                    on(
                        t,
                        &Aabb {
                            min: [
                                c.isles[i].x - c.isles[i].w / 2.0,
                                0.0,
                                c.isles[i].z - c.isles[i].d / 2.0,
                            ],
                            max: [
                                c.isles[i].x + c.isles[i].w / 2.0,
                                c.isles[i].top,
                                c.isles[i].z + c.isles[i].d / 2.0,
                            ],
                        },
                    )
                })
                .unwrap_or_else(|| panic!("tree {n} stands on nothing"));
            assert_eq!(t.from, if home < c.near_isles { 3 } else { 4 }, "tree {n}");
            let b = scene::isle_box(c, home);
            assert!(
                b.max[1] >= t.at[1] + 1.5 * t.size,
                "tree {n} is in its island's box"
            );
            if let Some(next) = c.trees.get(n + 1) {
                let same = on(
                    next,
                    &Aabb {
                        min: [
                            c.isles[home].x - c.isles[home].w / 2.0,
                            0.0,
                            c.isles[home].z - c.isles[home].d / 2.0,
                        ],
                        max: [
                            c.isles[home].x + c.isles[home].w / 2.0,
                            c.isles[home].top,
                            c.isles[home].z + c.isles[home].d / 2.0,
                        ],
                    },
                );
                assert!(
                    !same || next.at[2] <= t.at[2],
                    "tree {n}: the far one first"
                );
            }
        }
        // Each island's trees are drawn with it: every tree past the way's
        // is some island's, and at the highest level all are in a frame.
        let all = with_pen(5, |pen| {
            for n in 0..c.isles.len() {
                scene::isle(pen, c, n, 0).unwrap();
            }
        });
        let bare = with_pen(2, |pen| {
            for n in 0..c.isles.len() {
                scene::isle(pen, c, n, 0).unwrap();
            }
        });
        assert!(all.len() > bare.len() + 2 * (c.trees.len() - c.way_trees));
    }
}

/// At rest the picture is at rest: before the start two frames are the
/// same ops, whatever time the host says has passed; and so they are
/// while the game is paused, with grass, flags and water that move in
/// play.
#[test]
fn a_game_at_rest_is_a_picture_at_rest() {
    let mut p = page(1280.0, 800.0);
    p.set_level(5);
    let ops = |p: &mut Page, dt| {
        frame(p, dt);
        mock::with(|h| h.frame_ops().to_vec())
    };
    let first = ops(&mut p, 0);
    assert!(first == ops(&mut p, 700));
    press(&mut p, key::SPACE);
    mock::with(|h| h.keys_down.push(key::UP));
    let mut moving = ops(&mut p, 0);
    for _ in 0..30 {
        let next = ops(&mut p, 16);
        assert!(next != moving, "in play every frame is new");
        moving = next;
    }
    press(&mut p, key::ESCAPE);
    let paused = ops(&mut p, 16);
    assert!(paused == ops(&mut p, 900));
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

/// The highest level fits a frame in every window: on a screen of 1920
/// by 1080 and one four times as large, on a very wide one and on one
/// standing on its side, in a strip a hundred high and in a window no
/// screen has, no frame of a whole game is reckoned to cost what makes
/// the pen draw plainly. A larger screen costs what a smaller one of the
/// same shape does, and from where the window shows the whole world a
/// wider one costs little more (granskning 0021:1): only the glitter on
/// the sea that it also shows. Since the fee for drawing came down to 8 a
/// byte its share ([`gfx::BACKDROP`]) holds it at 20 000 wide but no
/// longer at 5 120, and the two windows come within two hundredths of
/// each other rather than one. And so on every course:
/// through the bot's game in a very wide window, and through a fall
/// from the first island each way in a window wider than any screen,
/// where the eye that follows the fall sees the world from its side
/// (granskning 0021, U1).
#[test]
fn the_highest_level_fits_a_frame() {
    let mut reckoned = Vec::new();
    for (w, h) in [
        (1920.0, 1080.0),
        (3840.0, 2160.0),
        (3440.0, 1440.0),
        (5120.0, 1440.0),
        (20000.0, 1000.0),
        (1080.0, 1920.0),
        (1920.0, 100.0),
        (3440.0, 200.0),
        (7680.0, 400.0),
        (320.0, 240.0),
    ] {
        let mut p = page(w, h);
        p.set_level(5);
        let (_, most, dearest) = play_through(&mut p);
        eprintln!("level 5 in {w} x {h}: at most {most} ops, {dearest} fuel reckoned");
        assert!(dearest < ROOM, "{w} x {h}: {dearest} of {ROOM}");
        assert_eq!((p.phase, p.q), (Phase::Cleared, 5));
        reckoned.push(dearest as f32);
    }
    assert!(
        (reckoned[1] / reckoned[0] - 1.0).abs() < 0.01,
        "four times the pixels, the same cost: {reckoned:?}"
    );
    assert!(
        (reckoned[4] / reckoned[3] - 1.0).abs() < 0.025,
        "the whole world is in the window: {reckoned:?}"
    );
    let (mut game, mut fall) = ((0, 0), (0, 0));
    for n in 1..=course::COURSES {
        let mut p = page_on(n, 3440.0, 1440.0);
        p.set_level(5);
        let (_, _, dearest) = play_through(&mut p);
        assert!(dearest < ROOM, "course {n}: {dearest} of {ROOM}");
        assert_eq!(p.q, 5);
        if dearest > game.1 {
            game = (n, dearest);
        }
        for code in [key::LEFT, key::RIGHT, key::UP, key::DOWN] {
            let mut p = page_on(n, 7680.0, 1200.0);
            p.set_level(5);
            let cost = fall_from_the_start(&mut p, code);
            assert!(cost < ROOM, "course {n}, key {code:#x}: {cost} of {ROOM}");
            assert_eq!((p.phase, p.q), (Phase::Running, 5));
            if cost > fall.1 {
                fall = (n, cost);
            }
        }
    }
    eprintln!(
        "level 5 on every course: the bot's game at most {} fuel reckoned (course {}), a fall {} (course {})",
        game.1, game.0, fall.1, fall.0
    );
}

/// What is drawn at the lowest level is what the rest of a frame costs
/// once the pen draws plainly: on no course are the things of the world
/// more than the room that is kept for them, in the bot's whole game.
#[test]
fn the_lowest_level_is_the_plain_rest() {
    let mut most = (0, 0);
    for n in 1..=course::COURSES {
        let mut p = page_on(n, 3440.0, 1440.0);
        p.set_level(1);
        play_through(&mut p);
        let plain = THINGS.with(|most| most.get());
        assert!(plain <= gfx::PLAIN, "course {n}: {plain} of {}", gfx::PLAIN);
        if plain > most.1 {
            most = (n, plain);
        }
    }
    eprintln!(
        "level 1: at most {} fuel reckoned (course {})",
        most.1, most.0
    );
}

/// A key held from the start for 220 frames: the figure runs off the
/// first island, falls and starts again. Returns the most the pen
/// reckoned a frame to cost.
fn fall_from_the_start(p: &mut Page, code: i32) -> u32 {
    assert!(press(p, key::ENTER));
    frame(p, 0);
    mock::with(|h| {
        h.keys_down.clear();
        h.keys_down.push(code);
    });
    let mut dearest = 0;
    for n in 0..220 {
        frame(p, 16 + i32::from(n % 3 != 0));
        dearest = dearest.max(p.meter.cost);
    }
    assert!(p.world.falls > 0, "key {code:#x} never left the island");
    dearest
}

/// How many streaks of glitter and how many motes the last frame has:
/// the plain rectangles narrower than the window before the first path,
/// and the rectangles in the motes' own colour.
fn in_the_air(p: &Page) -> (usize, usize) {
    mock::with(|h| {
        let ops = &h.frame_ops()[..p.meter.ops as usize];
        let glitter = ops
            .iter()
            .take_while(|o| !matches!(o, mock::Op::Path { .. }))
            .filter(|o| {
                matches!(o, mock::Op::Rect { w, radius, .. }
                    if *radius == 0.0 && *w < p.window.width)
            })
            .count();
        let motes = ops
            .iter()
            .filter(|o| matches!(o, mock::Op::Rect { color, .. } if *color == solid(fx::MOTE[0]).0))
            .count();
        (glitter, motes)
    })
}

/// Each level draws what it is said to: the lowest only the way's own
/// islands over a plain sea; from the second clouds, the islands beside
/// the way and the trees on the way; from the third the islands far
/// below, glitter on the water and motes in the air; and more glitter
/// and more motes at each level above that (granskning 0021:2).
#[test]
fn each_level_draws_what_it_says() {
    let mut was = (0, 0);
    for q in 1..=5u8 {
        let mut p = page(1280.0, 800.0);
        p.set_level(q);
        frame(&mut p, 0);
        let beside = p
            .things
            .iter()
            .filter(|t| matches!(t, Thing::Isle(n) if *n < c1().near_isles))
            .count();
        let below = p
            .things
            .iter()
            .filter(|t| matches!(t, Thing::Isle(n) if *n >= c1().near_isles))
            .count();
        let trees = p
            .things
            .iter()
            .filter(|t| matches!(t, Thing::Tree(_)))
            .count();
        let clouds = mock::with(|h| {
            h.frame_ops()[..p.meter.ops as usize]
                .iter()
                .filter(|o| matches!(o, mock::Op::Rect { radius, .. } if *radius > 0.0))
                .count()
        });
        let (glitter, motes) = in_the_air(&p);
        eprintln!(
            "level {q}: {beside} islands beside, {below} below, {trees} trees, {clouds} round rectangles, {glitter} streaks, {motes} motes"
        );
        assert_eq!(beside > 3, q >= 2, "level {q}: {beside} beside the way");
        assert_eq!(below > 3, q >= 3, "level {q}: {below} far below");
        assert_eq!(trees > 3, q >= 2, "level {q}: {trees} trees");
        assert_eq!(clouds > 10, q >= 2, "level {q}: {clouds} round rectangles");
        assert_eq!(glitter > 10, q >= 3, "level {q}: {glitter} streaks");
        assert_eq!(motes > 5, q >= 3, "level {q}: {motes} motes");
        if q >= 4 {
            assert!(glitter > was.0 && motes > was.1, "level {q}");
        }
        was = (glitter, motes);
    }
}

/// With less room than a frame of the highest level takes, the pen
/// finishes the frame plainly: what is reckoned stays within the room and
/// what the lowest level's frame costs, the islands that are only seen
/// and the trees are left out from there on, and the figure, the bar and
/// the level are as they were. Nothing is refused.
#[test]
fn a_frame_with_too_little_room_is_finished_plainly() {
    let mut whole = page(1280.0, 800.0);
    whole.set_level(5);
    let all = frame(&mut whole, 0);
    let (all_glitter, all_motes) = in_the_air(&whole);
    assert!(
        all_glitter > 50 && all_motes > 20,
        "{all_glitter}, {all_motes}"
    );
    let mut lowest = page(1280.0, 800.0);
    lowest.set_level(1);
    frame(&mut lowest, 0);
    let plain = lowest.meter.cost;
    // Rooms up to nine tenths of what the whole frame is reckoned at, so
    // that each of them cuts it short whatever a byte costs.
    let full = whole.meter.cost;
    assert!(full > 2_000_000, "{full}");
    for room in [400_000, 1_000_000, full / 2, full * 9 / 10] {
        let mut p = page(1280.0, 800.0);
        p.set_level(5);
        p.room = room;
        let ops = frame(&mut p, 0);
        assert!(ops < all, "{ops} of {all} ops with room for {room}");
        assert!(p.meter.cost >= room, "{} of {room}", p.meter.cost);
        assert!(
            p.meter.cost < room + plain,
            "room {room}: {} reckoned, a plain frame is {plain}",
            p.meter.cost
        );
        assert_eq!(p.q, 5, "the level is the page's, not the frame's");
        assert!(texts().iter().any(|t| t == "Grafik 5"));
        // Out of room, nothing more of what is only seen: no island that
        // is not the way's, no tree, no mote in the air.
        let (glitter, motes) = in_the_air(&p);
        assert_eq!(motes, 0, "room {room}");
        assert!(glitter <= all_glitter, "room {room}");
        if room <= 400_000 {
            assert!(
                glitter < all_glitter / 2,
                "room {room}: {glitter} of {all_glitter}"
            );
        }
        mock::with(|h| {
            let antenna = h.frame_ops().iter().any(is_figure);
            assert!(antenna, "the figure is drawn whatever the room");
        });
    }
}

/// The key events of the bot's game on one course through the page at
/// one level, as lines of a conformance case (`conformance/cases.toml`):
/// what `events = [..]` holds, without the braces, the frames the case
/// runs, and what the bar says when it stops (the course, the hearts,
/// the points, the coins and the time). The game is the whole course,
/// or its first `most` frames.
/// The headless clock gives every frame 16 ms.
fn bots_script(course: u8, level: u8, most: Option<u32>) -> (Vec<String>, u32, String) {
    let mut p = page(1280.0, 800.0);
    let mut events: Vec<String> = Vec::new();
    // Frames since the last event.
    let mut since = 0;
    // An event as the suite delivers it: written down, and given to the
    // page. Every one is, for what the suite gives the page is all the
    // case has.
    let mut send = |p: &mut Page, since: &mut u32, down: bool, code: i32| {
        let after = if events.is_empty() {
            String::new()
        } else {
            format!(", after_frames = {since}")
        };
        let kind = if down { "key_down" } else { "key_up" };
        events.push(format!("kind = \"{kind}\", code = {code}{after}"));
        *since = 0;
        let modifiers = Modifiers::default();
        p.event(if down {
            Event::KeyDown {
                code,
                modifiers,
                repeat: false,
            }
        } else {
            Event::KeyUp { code, modifiers }
        });
    };
    let digit = KEY_1 + i32::from(level) - 1;
    send(&mut p, &mut since, true, digit);
    send(&mut p, &mut since, false, digit);
    // The right arrow chooses the course.
    for _ in 1..course {
        send(&mut p, &mut since, true, key::RIGHT);
        send(&mut p, &mut since, false, key::RIGHT);
    }
    assert_eq!((p.world.course.number, p.q), (course, level));
    // Space starts the run and is held from then on, let go for a
    // moment before each jump, as a finger does it.
    send(&mut p, &mut since, true, key::SPACE);
    assert_eq!(p.phase, Phase::Running);
    let mut held = vec![key::SPACE];
    mock::with(|h| h.keys_down.clone_from(&held));
    frame(&mut p, 0);
    since += 1;
    let mut frames = 1;
    let mut bot = Bot::new(&p.world.course, Pace::Steady);
    while p.phase == Phase::Running && most.is_none_or(|most| frames < most) {
        let m = bot.play(&p.world);
        let mut want = vec![key::SPACE];
        for (on, code) in [
            (m.keys.x > 0.0, key::RIGHT),
            (m.keys.x < 0.0, key::A),
            (m.keys.z > 0.0, KEY_W),
            (m.keys.z < 0.0, key::DOWN),
        ] {
            if on {
                want.push(code);
            }
        }
        for &code in held.iter().filter(|c| !want.contains(c)) {
            send(&mut p, &mut since, false, code);
        }
        for &code in want.iter().filter(|c| !held.contains(c)) {
            send(&mut p, &mut since, true, code);
        }
        held = want;
        mock::with(|h| h.keys_down.clone_from(&held));
        if m.jump {
            send(&mut p, &mut since, false, key::SPACE);
            send(&mut p, &mut since, true, key::SPACE);
        }
        frame(&mut p, m.dt_ms);
        since += 1;
        frames += 1;
        assert!(since < 4000, "leg {} at {:?}", bot.leg, p.world.pos);
    }
    assert_eq!(p.q, level);
    assert_eq!((p.world.falls, p.world.hits), (0, 0));
    if most.is_none() {
        assert_eq!(p.phase, Phase::Cleared);
        assert_eq!(p.world.coins(), p.world.course.coins.len() as u32);
    }
    (events, frames, p.status())
}

/// The conformance cases that are the bot's game: the name of each, its
/// course, its level of graphics, and how many frames of the game it
/// runs, the whole course when none is said.
const BOTS_CASES: [(&str, u8, u8, Option<u32>); 4] = [
    ("hoppsprite-1280x800@1-max", 1, 5, None),
    ("hoppsprite-1280x800@1-course3-cleared", 3, 3, None),
    ("hoppsprite-1280x800@1-course14-foes", 14, 3, Some(330)),
    ("hoppsprite-1280x800@1-course19-max", 19, 5, None),
];

/// The conformance cases that play the bot's game are the bot's game:
/// their events are the keys the bot presses here, frame for frame, a
/// case that stops on the way runs as many frames as the game here did,
/// and the tree the suite keeps for the case says what the bar says
/// here when the game stops. When a course or the bot changes, this
/// says what the events of each case are to be; with `HOPP_CASES` set
/// to a directory it writes them there, a file a case.
#[test]
fn the_conformance_cases_are_the_bots_games() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../conformance/cases.toml");
    let cases = std::fs::read_to_string(path).unwrap();
    let mut wrong = Vec::new();
    for (name, course, level, most) in BOTS_CASES {
        let (script, frames, status) = bots_script(course, level, most);
        let text: String = script.iter().map(|e| format!("  {{{e}}},\n")).collect();
        if let Ok(dir) = std::env::var("HOPP_CASES") {
            std::fs::write(format!("{dir}/{name}.events"), format!("{frames}\n{text}")).unwrap();
        }
        let Some(case) = cases
            .split("[[case]]")
            .find(|c| c.contains(&format!("name = \"{name}\"")))
        else {
            wrong.push(format!("{name}: no such case"));
            continue;
        };
        let (head, events) = case.split_once("events = [").expect("its events");
        let (events, _) = events.split_once("\n]").expect("their end");
        let found: Vec<String> = events
            .lines()
            .map(|l| l.split('#').next().unwrap_or("").trim())
            .filter(|l| !l.is_empty())
            .map(|l| {
                l.trim_end_matches(',')
                    .trim_start_matches('{')
                    .trim_end_matches('}')
                    .to_string()
            })
            .collect();
        if found != script {
            wrong.push(format!("the events of {name} are to be:\n{text}"));
        }
        // A case that stops on the way stops where the game here did;
        // a whole course ends by itself, within the frames it is given.
        let given: u32 = head
            .lines()
            .find_map(|l| l.trim().strip_prefix("frames = "))
            .and_then(|n| n.trim().parse().ok())
            .expect("its frames");
        let fits = if most.is_some() {
            given == frames + 1
        } else {
            given > frames + 1
        };
        if !fits {
            wrong.push(format!(
                "{name}: {given} frames given, the game is {frames}"
            ));
        }
        // What the suite's runtime made of the same keys is the same
        // game: the bar in its tree says what the bar says here, to the
        // coin, the heart and the second. This is where the build the
        // tests run and the wasm the client runs are held together.
        let tree = head
            .lines()
            .find_map(|l| l.trim().strip_prefix("semantic = \""))
            .map(|n| n.trim_end_matches('"'))
            .expect("its tree");
        let path = format!(
            "{}/../../conformance/semantic/{tree}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let said = std::fs::read_to_string(&path).unwrap_or_default();
        if !said.contains(&format!("\"text\": \"{status}\"")) {
            wrong.push(format!(
                "{name}: the tree {tree}.json does not say {status:?}: run the suite with --update and see what changed"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A course is its number: built twice it is the same, and no two are
/// alike. What the world keeps a bit for fits in its bits. Every
/// platform after the first lies wholly further away than the one
/// before it, wherever the two are on their ways, so none is ever over
/// another; the first is the island the figure starts on and the last
/// has the beacon. A foe that walks has an island under its feet all
/// its way and is never in the middle of it, where there is room to
/// stand; one that hovers is never over an island.
#[test]
fn a_course_is_its_number() {
    for (k, c) in courses().iter().enumerate() {
        let n = c.number;
        assert_eq!(usize::from(n), k + 1);
        assert_eq!(**c, Course::build(n), "course {n} built again");
        if k > 0 {
            assert_ne!(c.slabs, courses()[k - 1].slabs, "course {n}");
        }
        assert_eq!(c.look, (n - 1) / 6, "course {n}");
        assert!(c.slabs.len() <= 32 && c.coins.len() <= course::MOST_COINS);
        assert!(c.mobs.len() <= course::MOST_MOBS && c.hearts.len() <= 8);
        assert!(c.par_ms > 0);
        let first = &c.slabs[0];
        assert_eq!(
            (first.x, first.top, first.z, first.w, first.d, first.check),
            (0.0, 0.0, 0.0, 6.0, 6.0, true)
        );
        assert_eq!(c.goal, c.slabs.len() - 1);
        for (i, s) in c.slabs.iter().enumerate() {
            assert_eq!(s.kind == Kind::Goal, i == c.goal, "course {n}, {i}");
            assert_eq!(s.kind == Kind::Mover, s.period_ms != 0, "course {n}, {i}");
            let top = s.top + s.travel[1];
            assert!(
                (0.0..=10.5).contains(&s.top) && top <= 10.5,
                "course {n}, {i}"
            );
            assert!(s.x.abs() <= 14.0 && (s.x + s.travel[0]).abs() <= 14.0);
            if n > 1 && i > 0 {
                let before = &c.slabs[i - 1];
                let end = before.z.max(before.z + before.travel[2]) + before.d / 2.0;
                let start = s.z.min(s.z + s.travel[2]) - s.d / 2.0;
                assert!(start > end + 0.15, "course {n}: {i} is not past {}", i - 1);
            }
        }
        for (i, m) in c.mobs.iter().enumerate() {
            for t in (0..m.period_ms).step_by(40) {
                let b = m.body(t);
                let under = c.slabs.iter().position(|s| {
                    s.period_ms == 0
                        && (s.top - b.min[1]).abs() < 1.0e-4
                        && b.min[0] >= s.x - s.w / 2.0
                        && b.max[0] <= s.x + s.w / 2.0
                        && b.min[2] >= s.z - s.d / 2.0
                        && b.max[2] <= s.z + s.d / 2.0
                });
                if m.kind == Foe::Flyer {
                    let over = (0..c.slabs.len()).any(|i| gap(&b, &c.box_of(i, t)) == 0.0);
                    assert!(!over && under.is_none(), "course {n}: foe {i} at {t}");
                } else {
                    let s = &c.slabs[under.unwrap_or_else(|| panic!("course {n}: foe {i}"))];
                    assert!(s.check && s.kind == Kind::Ground, "course {n}: foe {i}");
                    let off = (b.min[2] - s.z).max(s.z - b.max[2]);
                    assert!(
                        off > 2.0 * HALF,
                        "course {n}: foe {i} is {off} from the middle"
                    );
                }
            }
        }
    }
    // The courses grow: more to walk, and more who walk there.
    let (early, late) = (&courses()[1], &courses()[23]);
    assert!(late.slabs.len() > early.slabs.len() + 8);
    assert!(late.mobs.len() > early.mobs.len() + 4);
    let foes = |kind: Foe| -> Vec<u8> {
        courses()
            .iter()
            .filter(|c| c.mobs.iter().any(|m| m.kind == kind))
            .map(|c| c.number)
            .collect()
    };
    let (walkers, spikes, flyers) = (foes(Foe::Walker), foes(Foe::Spike), foes(Foe::Flyer));
    eprintln!("walkers on {walkers:?}\nspikes on {spikes:?}\nflyers on {flyers:?}");
    assert_eq!(walkers[0], 2);
    assert!(spikes[0] >= 5 && spikes.len() >= 8, "{spikes:?}");
    assert!(flyers[0] >= 9 && flyers.len() >= 6, "{flyers:?}");
    let hearts: Vec<u8> = courses()
        .iter()
        .filter(|c| !c.hearts.is_empty())
        .map(|c| c.number)
        .collect();
    assert_eq!(hearts, [3, 6, 9, 12, 15, 18, 21, 24]);
}

/// The first course with one foe that stands still.
fn with_foe(kind: Foe, at: V3) -> Rc<Course> {
    let mut c = c1().clone();
    c.mobs.push(Mob {
        kind,
        at,
        travel: [0.0; 3],
        period_ms: 1000,
        phase_ms: 0,
    });
    Rc::new(c)
}

/// A foe goes there and back like a platform: at rest when its time
/// starts, at the far end half its period later, facing the way it goes.
#[test]
fn a_foe_goes_there_and_back() {
    let m = Mob {
        kind: Foe::Walker,
        at: [1.0, 2.0, 3.0],
        travel: [4.0, 0.0, 0.0],
        period_ms: 4000,
        phase_ms: 1000,
    };
    assert_eq!(m.place(-1000), [1.0, 2.0, 3.0]);
    assert_eq!(m.place(1000), [5.0, 2.0, 3.0]);
    assert_eq!(m.place(3000), [1.0, 2.0, 3.0]);
    assert_eq!((m.heading(0), m.heading(1500)), (1.0, -1.0));
    let b = m.body(1000);
    assert_eq!(b.min, [5.0 - m.half(), 2.0, 3.0 - m.half()]);
    assert_eq!(b.max, [5.0 + m.half(), 2.0 + m.tall(), 3.0 + m.half()]);
    assert!(m.soft());
    assert!(!Mob {
        kind: Foe::Spike,
        ..m
    }
    .soft());
}

/// Coming down on a foe is the end of it: the figure goes up again, is
/// not hurt and has earned what a foe is worth. With the jump key
/// pressed just before, it goes up as high as a jump. A foe that hovers
/// is jumped on in the air.
#[test]
fn a_foe_is_jumped_on() {
    for (kind, at) in [
        (Foe::Walker, [0.0, 0.0, 1.0]),
        (Foe::Flyer, [0.0, 1.2, 1.0]),
    ] {
        for pressed in [false, true] {
            let mut w = World::new(with_foe(kind, at));
            w.pos = [0.0, at[1] + 1.6, 1.0];
            w.ground = None;
            let mut n = 0;
            while w.slain == 0 {
                if pressed {
                    w.press_jump();
                }
                w.step(STILL);
                n += 1;
                assert!(n < 200, "{kind:?}: never came down on it");
            }
            assert!(w.pos[1] > at[1] + 0.25, "{kind:?}: {}", w.pos[1]);
            assert_eq!(w.vel[1], if pressed { JUMP } else { world::STOMP });
            assert_eq!(
                (w.hearts, w.hits, w.points()),
                (world::HEARTS, 0, world::FOE_POINTS)
            );
            // It is gone: the figure comes down where it was and stands.
            for _ in 0..500 {
                w.step(STILL);
            }
            assert_eq!((w.ground, w.pos[1], w.hits), (Some(0), 0.0, 0));
        }
    }
}

/// Running into a foe costs a heart and throws the figure back and up.
/// For a moment after that nothing hurts it. The third hit takes the
/// last heart: the game is over and the world stands still. A foe with
/// spikes costs a heart from above as well.
#[test]
fn a_foe_run_into_costs_a_heart() {
    let mut w = World::new(with_foe(Foe::Walker, [0.0, 0.0, 1.5]));
    for hit in 1..=3u32 {
        let mut n = 0;
        while w.hits < hit {
            // Towards it when nothing protects the figure, still otherwise.
            w.step(if w.hurt_ms > 0 { STILL } else { AWAY });
            n += 1;
            assert!(n < 2000, "hit {hit} never came");
        }
        assert_eq!(u32::from(w.hearts), 3 - hit);
        assert_eq!((w.slain, w.falls), (0, 0));
        if hit < 3 {
            assert_eq!(w.hurt_ms, world::HURT_MS);
            assert!(w.vel[2] < -4.0 && w.vel[1] > 5.0, "thrown: {:?}", w.vel);
            // In it again at once, and not hurt.
            let mut in_it = w.clone();
            in_it.pos = [0.0, 0.0, 1.5];
            in_it.step(STILL);
            assert_eq!((in_it.hits, in_it.hearts), (hit, w.hearts));
        }
    }
    assert!(w.lost && !w.won);
    let at = w.clock_ms;
    w.advance(100, AWAY);
    assert_eq!(w.clock_ms, at, "the world stands still");

    let mut w = World::new(with_foe(Foe::Spike, [0.0, 0.0, 1.0]));
    w.pos = [0.0, 1.6, 1.0];
    w.ground = None;
    let mut n = 0;
    while w.hits == 0 {
        w.step(STILL);
        n += 1;
        assert!(n < 200);
    }
    assert_eq!((w.slain, w.hearts, w.points()), (0, world::HEARTS - 1, 0));
}

/// A fall costs a heart and puts the figure back at the flag, where
/// nothing hurts it for a moment; with the last heart gone it is not put
/// back. A fall in that moment costs like any other: only a figure that
/// a hit threw off the island has paid already (granskning 0022:7).
#[test]
fn a_fall_costs_a_heart() {
    let mut w = World::new(first());
    for fall in 1..=3u32 {
        w.pos = [9.0, 0.0, 0.0];
        w.ground = None;
        let mut n = 0;
        while w.falls < fall {
            w.step(STILL);
            n += 1;
            assert!(n < 1000);
        }
        assert_eq!(u32::from(w.hearts), 3 - fall, "fall {fall}");
        if fall < 3 {
            assert_eq!((w.pos, w.ground), ([0.0, 0.0, 0.0], Some(0)));
            // The next fall starts while this protection still runs.
            assert_eq!(w.hurt_ms, world::HURT_MS);
        }
    }
    assert!(w.lost && w.pos[1] < world::FALL_Y);

    // Hit, and off the island before the protection is over: one heart.
    let mut w = World::new(with_foe(Foe::Walker, [0.0, 0.0, 1.5]));
    while w.hits == 0 {
        w.step(AWAY);
    }
    assert_eq!((w.hearts, w.hurt_ms), (world::HEARTS - 1, world::HURT_MS));
    w.pos = [9.0, world::FALL_Y + 0.5, 0.0];
    while w.falls == 0 {
        w.step(STILL);
    }
    assert_eq!((w.hearts, w.lost), (world::HEARTS - 1, false));
    // Put back, the next fall is its own.
    w.pos = [9.0, world::FALL_Y + 0.5, 0.0];
    w.ground = None;
    while w.falls == 1 {
        w.step(STILL);
    }
    assert_eq!(w.hearts, world::HEARTS - 2);

    // Hit, and a fall when the protection is long over: two hearts.
    let mut w = World::new(with_foe(Foe::Walker, [0.0, 0.0, 1.5]));
    while w.hits == 0 {
        w.step(AWAY);
    }
    steps(&mut w, world::HURT_MS / STEP_MS + 25, STILL);
    assert_eq!((w.hurt_ms, w.hits, w.ground), (0, 1, Some(0)));
    w.pos = [9.0, world::FALL_Y + 0.5, 0.0];
    w.ground = None;
    while w.falls == 0 {
        w.step(STILL);
    }
    assert_eq!(w.hearts, world::HEARTS - 2);
}

/// A foe is jumped on from above its middle and run into from below
/// it: a figure that comes down beside one, with its feet in the foe's
/// lower half, is hit.
#[test]
fn a_foe_is_jumped_on_from_its_upper_half() {
    for (feet, hit) in [(0.24, true), (0.36, false)] {
        let mut w = World::new(with_foe(Foe::Walker, [0.0, 0.0, 1.0]));
        w.pos = [0.0, feet, 1.0];
        w.vel = [0.0, -2.0, 0.0];
        w.ground = None;
        w.step(STILL);
        assert_eq!((w.hits == 1, w.slain == 0), (hit, hit), "feet at {feet}");
    }
}

/// A heart is picked up by touch and is one more, up to the most the
/// figure can hold; then it is left hanging.
#[test]
fn a_heart_is_picked_up() {
    let mut c = c1().clone();
    c.hearts.push([0.0, 0.6, 1.0]);
    let c = Rc::new(c);
    let mut w = World::new(c.clone());
    steps(&mut w, 150, AWAY);
    assert_eq!((w.hearts, w.picked), (world::HEARTS + 1, 1));
    // Once only.
    w.pos = [0.0, 0.0, 1.0];
    steps(&mut w, 10, STILL);
    assert_eq!(w.hearts, world::HEARTS + 1);

    let mut w = World::new(c);
    w.hearts = world::MOST_HEARTS;
    steps(&mut w, 150, AWAY);
    assert_eq!((w.hearts, w.picked), (world::MOST_HEARTS, 0));
}

/// A page with course `course` chosen, by the right arrow.
fn page_on(course: u8, width: f32, height: f32) -> Page {
    let mut p = page(width, height);
    for _ in 1..course {
        assert!(press(&mut p, key::RIGHT));
    }
    assert_eq!((p.pick, p.world.course.number), (course, course));
    p
}

/// A press of the primary button in the middle of `r`.
fn click(p: &mut Page, r: Rect) -> bool {
    p.event(Event::PointerDown {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
        button: button::PRIMARY,
        modifiers: Modifiers::default(),
    })
}

/// Before a run the arrows and the two buttons choose the course, from
/// the first to the last and no further; the world behind the card is
/// the chosen course as nobody has played it, and the card says which
/// it is and what its land is called. Once the run is on the arrows
/// are the figure's.
#[test]
fn the_course_is_chosen_before_the_run() {
    let mut p = page(1280.0, 800.0);
    assert!(press(&mut p, key::LEFT));
    assert_eq!(p.pick, 1, "there is none before the first");
    for n in 2..=course::COURSES {
        assert!(press(&mut p, key::RIGHT));
        assert_eq!(p.pick, n);
        assert_eq!(p.world, World::new(courses()[usize::from(n) - 1].clone()));
        assert_eq!(p.phase, Phase::Ready);
    }
    assert!(press(&mut p, key::RIGHT));
    assert_eq!(p.pick, course::COURSES, "nor after the last");
    let l = p.layout();
    assert!(click(&mut p, l.prev));
    assert_eq!((p.pick, p.world.course.number), (23, 23));
    let l = p.layout();
    assert!(click(&mut p, l.next));
    assert_eq!((p.pick, p.phase), (24, Phase::Ready));
    for (n, land) in [
        (1, "Ängarna"),
        (6, "Ängarna"),
        (7, "Kvällen"),
        (13, "Natten"),
        (24, "Frosten"),
    ] {
        let mut p = page_on(n, 1280.0, 800.0);
        frame(&mut p, 0);
        let line = format!("Bana {n} av 24, {land}.");
        assert!(texts().contains(&line), "{line}: {:?}", texts());
        assert_eq!(requests(), 0);
    }
    let mut p = page_on(5, 1280.0, 800.0);
    assert!(press(&mut p, key::ENTER));
    press(&mut p, key::RIGHT);
    assert_eq!(
        (p.pick, p.world.course.number, p.phase),
        (5, 5, Phase::Running)
    );
}

/// A run goes on from course to course: at a beacon the card says what
/// the course earned, Enter goes on to the next with the hearts the
/// figure has and the points the run has, and the bar counts on. Ended
/// by the player it takes its place on the list, and Enter goes back
/// to the card it started from, where the list now is.
#[test]
fn a_run_goes_on_from_course_to_course() {
    let mut p = page_on(3, 1280.0, 800.0);
    play_through(&mut p);
    assert_eq!(p.phase, Phase::Cleared);
    // The third course has a heart, and the bot took it.
    assert_eq!(p.world.hearts, world::HEARTS + 1);
    let third = p.banked;
    let coins = courses()[2].coins.len() as u32;
    assert_eq!(p.bonus.clear + p.bonus.coins, 1000);
    assert_eq!(
        third,
        100 * coins + 200 * p.world.slain.count_ones() + p.bonus.sum()
    );
    let asked = requests();
    frame(&mut p, 16);
    let said = texts();
    assert!(said.iter().any(|t| t == "Bana 3 klar"), "{said:?}");
    assert!(said.iter().any(|t| *t
        == format!(
            "Klarad bana 500 · alla mynt 500 · tid {}",
            points(p.bonus.time)
        )));
    assert_eq!(requests(), asked, "between courses the page is at rest");

    play_through(&mut p);
    assert_eq!((p.phase, p.world.course.number), (Phase::Cleared, 4));
    assert_eq!(p.world.hearts, world::HEARTS + 1, "the hearts came along");
    let fourth = p.banked - third;
    assert!(fourth > 1500, "{fourth}");
    assert_eq!(p.board.cleared, 0b1100);

    // Into the fifth, a coin, and the player ends it.
    assert!(press(&mut p, key::ENTER));
    frame(&mut p, 0);
    p.world.taken = 1;
    frame(&mut p, 16);
    assert!(texts().iter().any(|t| t.starts_with(&format!(
        "Bana 5 · Liv 4 · Poäng {} · Mynt 1 av ",
        points(third + fourth + 100)
    ))));
    assert!(press(&mut p, key::ESCAPE));
    let l = p.layout();
    assert!(click(&mut p, l.quit));
    assert_eq!((p.phase, p.place), (Phase::Over, Some(0)));
    let total = third + fourth + 100;
    assert_eq!(p.banked, total);
    frame(&mut p, 16);
    let said = texts();
    let list = format!("Topplista: {} (bana 5)", points(total));
    assert!(said.iter().any(|t| t == "Slut"));
    assert!(said
        .iter()
        .any(|t| *t == format!("Poäng {} · slutade på bana 5.", points(total))));
    assert!(said.iter().any(|t| t == "Plats 1 på topplistan."));
    assert!(said.contains(&list), "{said:?}");

    assert!(press(&mut p, key::ENTER));
    assert_eq!((p.phase, p.pick, p.score()), (Phase::Ready, 3, 0));
    assert_eq!(p.world, World::new(courses()[2].clone()));
    frame(&mut p, 0);
    let said = texts();
    assert!(said.contains(&list));
    assert!(said.iter().any(|t| t == "Bana 3 av 24, Ängarna, klarad."));
}

/// The last heart ends the run where it is: the card says how far it
/// came and what it earned, and the page is at rest. A run that earned
/// nothing takes no place on the list.
#[test]
fn the_last_heart_ends_the_run() {
    for coins in [0u32, 0b111] {
        let mut p = page_on(2, 1280.0, 800.0);
        assert!(press(&mut p, key::ENTER));
        frame(&mut p, 0);
        p.world.taken = coins;
        p.world.hearts = 1;
        p.world.pos = [9.0, world::FALL_Y + 0.2, 0.0];
        p.world.ground = None;
        let mut n = 0;
        while p.phase == Phase::Running {
            frame(&mut p, 16);
            n += 1;
            assert!(n < 100);
        }
        let earned = 100 * coins.count_ones();
        assert_eq!(
            (p.phase, p.world.hearts, p.banked),
            (Phase::Over, 0, earned)
        );
        assert_eq!(p.place, (earned > 0).then_some(0));
        let asked = requests();
        frame(&mut p, 16);
        assert_eq!(requests(), asked, "the page is at rest");
        let said = texts();
        assert!(said.iter().any(|t| t == "Slut") && said.iter().any(|t| t == "Till start"));
        assert!(said
            .iter()
            .any(|t| *t == format!("Poäng {earned} · slutade på bana 2.")));
        assert_eq!(
            said.iter()
                .any(|t| t == "Inte på topplistan den här gången."),
            earned == 0
        );
        assert_eq!(p.board.runs().len(), usize::from(earned > 0));
    }
}

/// The beacon of the last course ends the run too. "All the way" is
/// said of a run that began on the first course, not of one that began
/// on the last (granskning 0022:5).
#[test]
fn the_last_course_ends_the_run() {
    let mut p = page_on(course::COURSES, 1280.0, 800.0);
    let (frames, _, dearest) = play_through(&mut p);
    assert!(dearest < ROOM, "{dearest}");
    assert_eq!((p.phase, p.through, p.began), (Phase::Over, false, 24));
    assert_eq!((p.place, p.board.cleared), (Some(0), 1 << 23));
    assert!(frames.len() > 1000);
    frame(&mut p, 16);
    let said = texts();
    assert!(said.iter().any(|t| t == "Framme!"), "{said:?}");
    assert!(said
        .iter()
        .any(|t| *t == format!("Poäng {} · bana 24 klarad.", points(p.banked))));
    assert!(press(&mut p, key::ENTER));
    assert_eq!((p.phase, p.pick), (Phase::Ready, course::COURSES));

    // Ended by the player on the last course, it is not there.
    let mut p = page_on(course::COURSES, 1280.0, 800.0);
    assert!(press(&mut p, key::ENTER));
    frame(&mut p, 0);
    p.world.taken = 1;
    press(&mut p, key::ESCAPE);
    let l = p.layout();
    assert!(click(&mut p, l.quit));
    frame(&mut p, 16);
    let said = texts();
    assert!(said.iter().any(|t| t == "Slut"), "{said:?}");
    assert!(said.iter().any(|t| t == "Poäng 100 · slutade på bana 24."));

    // The same beacon in a run that began on the first course, and in
    // one that began on the twentieth.
    for (began, heading, came) in [
        (1, "Hela vägen!", "alla 24 banor klarade."),
        (20, "Framme!", "bana 20 till 24 klarade."),
    ] {
        let mut p = page_on(course::COURSES, 1280.0, 800.0);
        assert!(press(&mut p, key::ENTER));
        frame(&mut p, 0);
        p.began = began;
        p.world.won = true;
        frame(&mut p, 16);
        assert_eq!((p.phase, p.through), (Phase::Over, began == 1));
        frame(&mut p, 16);
        let said = texts();
        assert!(said.iter().any(|t| t == heading), "{said:?}");
        assert!(said.iter().any(|t| t.ends_with(came)), "{said:?}");
    }
}

/// What a course earns besides its coins and foes: for the beacon
/// always, for every coin only when none is left, and for each whole
/// second under the course's time, nothing when the time is out.
#[test]
fn a_course_earns_what_it_gave() {
    let c = &courses()[1];
    let all = ((1u64 << c.coins.len()) - 1) as u32;
    for (taken, clock_ms, bonus) in [
        (all, c.par_ms - 3999, (500, 500, 30)),
        (all >> 1, c.par_ms - 3999, (500, 0, 30)),
        (all, c.par_ms + 5000, (500, 500, 0)),
        (0, c.par_ms + 5000, (500, 0, 0)),
    ] {
        let mut p = page_on(2, 1280.0, 800.0);
        assert!(press(&mut p, key::ENTER));
        frame(&mut p, 0);
        p.world.taken = taken;
        p.world.clock_ms = clock_ms;
        p.world.won = true;
        frame(&mut p, 16);
        assert_eq!(p.phase, Phase::Cleared);
        assert_eq!((p.bonus.clear, p.bonus.coins, p.bonus.time), bonus);
        assert_eq!(
            p.banked,
            100 * taken.count_ones() + bonus.0 + bonus.1 + bonus.2
        );
    }
}

/// At rest Space and Enter do what the card says whichever button was
/// clicked last: the host moves the focus to a button that is clicked,
/// and the keys are still the card's. A button the keyboard has put the
/// focus on takes them for itself (granskning 0022:1).
#[test]
fn the_cards_keys_after_a_click() {
    let focus = |p: &mut Page, id: i32, keyboard: bool| {
        p.event(Event::Focus {
            node: NodeId(id),
            gained: true,
            keyboard,
        })
    };
    // "Nästa" clicked, then Space: the run starts, on the second course.
    for start in [key::SPACE, key::ENTER] {
        let mut p = page(1280.0, 800.0);
        let l = p.layout();
        assert!(click(&mut p, l.next));
        focus(&mut p, ID_NEXT, false);
        assert_eq!(p.pick, 2);
        assert!(press(&mut p, start));
        assert_eq!(
            (p.phase, p.world.course.number, p.pick),
            (Phase::Running, 2, 2)
        );
    }
    // "Grafik" clicked in a pause, then Enter: the game goes on, at the
    // level the click chose.
    let mut p = page(1280.0, 800.0);
    press(&mut p, key::SPACE);
    frame(&mut p, 0);
    press(&mut p, key::ESCAPE);
    let l = p.layout();
    assert!(click(&mut p, l.level));
    focus(&mut p, ID_LEVEL, false);
    assert_eq!((p.phase, p.q), (Phase::Paused, 4));
    assert!(press(&mut p, key::ENTER));
    assert_eq!((p.phase, p.q), (Phase::Running, 4));
    // With the keyboard on "Nästa", Enter is that button's.
    let mut p = page(1280.0, 800.0);
    focus(&mut p, ID_NEXT, true);
    assert!(press(&mut p, key::ENTER));
    assert_eq!((p.phase, p.pick), (Phase::Ready, 2));
    assert!(press(&mut p, key::SPACE));
    assert_eq!((p.phase, p.pick), (Phase::Ready, 3));
    // And when the focus has left it, the card's again.
    p.event(Event::Focus {
        node: NodeId(ID_NEXT),
        gained: false,
        keyboard: true,
    });
    assert!(press(&mut p, key::SPACE));
    assert_eq!((p.phase, p.world.course.number), (Phase::Running, 3));
    // The keyboard on "Nästa" and then a click on it: the host sends no
    // FOCUS for a click on what has the focus, and the keys are the
    // card's all the same (granskning 0022, U1).
    let mut p = page(1280.0, 800.0);
    focus(&mut p, ID_NEXT, true);
    let l = p.layout();
    assert!(click(&mut p, l.next));
    assert_eq!(p.pick, 2);
    assert!(press(&mut p, key::SPACE));
    assert_eq!((p.phase, p.world.course.number), (Phase::Running, 2));
    // At a beacon and when the run is over, with "Grafik" clicked: Enter
    // goes on to the next course, and back to the start.
    let mut p = page(1280.0, 800.0);
    press(&mut p, key::ENTER);
    frame(&mut p, 0);
    p.world.won = true;
    frame(&mut p, 16);
    let l = p.layout();
    assert!(click(&mut p, l.level));
    focus(&mut p, ID_LEVEL, false);
    assert_eq!((p.phase, p.q), (Phase::Cleared, 4));
    // Space is the jump there, not the clicked button's key.
    press(&mut p, key::SPACE);
    assert_eq!((p.phase, p.q), (Phase::Cleared, 4));
    assert!(press(&mut p, key::ENTER));
    assert_eq!(
        (p.phase, p.world.course.number, p.q),
        (Phase::Running, 2, 4)
    );
    frame(&mut p, 0);
    press(&mut p, key::ESCAPE);
    let l = p.layout();
    assert!(click(&mut p, l.quit));
    assert_eq!(p.phase, Phase::Over);
    let l = p.layout();
    assert!(click(&mut p, l.level));
    focus(&mut p, ID_LEVEL, false);
    press(&mut p, key::SPACE);
    assert_eq!((p.phase, p.q), (Phase::Over, 5));
    assert!(press(&mut p, key::ENTER));
    assert_eq!((p.phase, p.q), (Phase::Ready, 5));
}

/// A run is on the list from its first beacon, and when the page is put
/// away in the middle of it: as far as it has come, in one place, which
/// it takes again as it earns more (granskning 0022:8).
#[test]
fn a_run_is_on_the_list_before_it_is_over() {
    let kept = || {
        let bytes = mock::with(|h| h.state.get(&b"hoppsprite"[..]).cloned()).expect("kept");
        Board::decode(&bytes).expect("a list")
    };
    let mut p = page_on(2, 1280.0, 800.0);
    play_through(&mut p);
    assert_eq!(p.phase, Phase::Cleared);
    let second = p.banked;
    let list = kept();
    assert_eq!(list.cleared, 0b10, "the course is finished in what is kept");
    assert_eq!(
        list.runs(),
        [Run {
            score: second,
            course: 2
        }]
    );

    // On into the third, two coins, and the page is put away.
    assert!(press(&mut p, key::ENTER));
    frame(&mut p, 0);
    p.world.taken = 0b11;
    assert_eq!(p.suspend(), 0);
    assert_eq!(p.phase, Phase::Paused);
    assert_eq!(
        kept().runs(),
        [Run {
            score: second + 200,
            course: 3
        }]
    );
    // It comes back and the run ends: still one run, with all of it.
    p.world.taken = 0b111;
    let l = p.layout();
    assert!(click(&mut p, l.quit));
    assert_eq!((p.phase, p.place), (Phase::Over, Some(0)));
    assert_eq!(
        kept().runs(),
        [Run {
            score: second + 300,
            course: 3
        }]
    );
    // The next run is another: the first keeps its place.
    assert!(press(&mut p, key::ENTER));
    assert!(press(&mut p, key::ENTER));
    frame(&mut p, 0);
    p.world.taken = 1;
    assert_eq!(p.suspend(), 0);
    assert_eq!(
        kept().runs(),
        [
            Run {
                score: second + 300,
                course: 3
            },
            Run {
                score: 100,
                course: 2
            }
        ]
    );
    // Before a run there is nothing to put on the list.
    let mut p = page(1280.0, 800.0);
    assert_eq!(p.suspend(), 0);
    assert!(p.board.runs().is_empty());
}

/// What is in the air is not drawn once the pen draws plainly: sparks
/// that are alive cost nothing in a frame with too little room.
#[test]
fn specks_wait_when_there_is_no_room() {
    let gold = solid(fx::GOLD[0]).0;
    let sparks = |room: u32| {
        let mut p = page(1280.0, 800.0);
        p.set_level(5);
        assert!(press(&mut p, key::ENTER));
        frame(&mut p, 0);
        p.fx.coin([0.0, 1.2, 1.0], 5);
        assert!(p.fx.live() > 8);
        p.room = room;
        frame(&mut p, 16);
        mock::with(|h| {
            h.frame_ops()[..p.meter.ops as usize]
                .iter()
                .filter(
                    |o| matches!(o, mock::Op::Rect { color, w, .. } if *color == gold && *w < 12.0),
                )
                .count()
        })
    };
    assert!(sparks(ROOM) > 3, "{}", sparks(ROOM));
    assert_eq!(sparks(400_000), 0);
}

/// The list is kept: what a run earned is there when the page is made
/// again, with the courses that were finished. What is kept that this
/// page did not write is left alone and read as an empty list.
#[test]
fn the_list_is_kept() {
    let mut p = page(1280.0, 800.0);
    play_through(&mut p);
    let earned = p.banked;
    assert!(press(&mut p, key::ENTER));
    assert!(press(&mut p, key::ESCAPE));
    let l = p.layout();
    assert!(click(&mut p, l.quit));
    assert_eq!(p.phase, Phase::Over);
    let kept = mock::with(|h| h.state.get(&b"hoppsprite"[..]).cloned()).expect("kept");
    assert_eq!(kept, p.board.encode());
    assert_eq!(kept.len(), 30);

    // The same host, a new page.
    let window = Window {
        width: 1280.0,
        height: 800.0,
        scale: 1.0,
    };
    let mut again = Page::init(window, 0).unwrap();
    assert_eq!(again.board, p.board);
    assert!(again.board.stored);
    frame(&mut again, 0);
    let said = texts();
    assert!(said.contains(&format!("Topplista: {} (bana 2)", points(earned))));
    assert!(said
        .iter()
        .any(|t| t.starts_with("Bana 1 av 24, Ängarna, klarad.")));

    mock::with(|h| {
        h.state.insert(b"hoppsprite".to_vec(), vec![9; 30]);
    });
    let mut other = Page::init(window, 0).unwrap();
    assert!(other.board.stored && other.board.runs().is_empty());
    frame(&mut other, 0);
    assert!(texts().iter().any(|t| t == "Topplistan är tom."));
}

/// Refused storage, the page plays the same and says that the list is
/// not saved; the list is there while the page is, and the host is not
/// asked again.
#[test]
fn without_storage_the_list_lasts_as_long_as_the_page() {
    mock::reset();
    sheets();
    let window = Window {
        width: 1280.0,
        height: 800.0,
        scale: 1.0,
    };
    let mut p = Page::init(window, 0).unwrap();
    assert!(!p.board.stored);
    let refused = |n: usize| mock::with(|h| assert_eq!(h.refusals.len(), n, "{:?}", h.refusals));
    refused(1);
    mock::run_frame(&mut p, 0).unwrap();
    assert!(texts()
        .iter()
        .any(|t| t == "Topplistan är tom. Listan sparas inte här."));
    assert!(press(&mut p, key::ENTER));
    mock::run_frame(&mut p, 0).unwrap();
    p.world.taken = 0b11;
    assert!(press(&mut p, key::ESCAPE));
    let l = p.layout();
    assert!(click(&mut p, l.quit));
    assert_eq!((p.phase, p.place, p.banked), (Phase::Over, Some(0), 200));
    assert!(press(&mut p, key::ENTER));
    mock::run_frame(&mut p, 0).unwrap();
    assert!(texts()
        .iter()
        .any(|t| t == "Topplista: 200 (bana 1) Listan sparas inte här."));
    refused(1);
}

/// The list holds the five best runs, the best first; a run takes the
/// place its points give it and the last falls off; of two runs alike
/// the older stays ahead; a run that earned nothing is not a run. What
/// is kept is thirty bytes, and anything else, or runs out of order, is
/// not a list.
#[test]
fn the_list_is_the_five_best() {
    let mut b = Board::decode(&Board::load().encode()).unwrap();
    assert!(b.runs().is_empty());
    let run = |score: u32, course: u8| Run { score, course };
    assert_eq!(b.enter(run(0, 3)), None);
    assert_eq!(b.enter(run(500, 1)), Some(0));
    assert_eq!(b.enter(run(900, 2)), Some(0));
    assert_eq!(b.enter(run(700, 3)), Some(1));
    assert_eq!(b.enter(run(700, 4)), Some(2), "the older run stays ahead");
    assert_eq!(b.enter(run(100, 5)), Some(4));
    assert_eq!(
        b.enter(run(100, 6)),
        None,
        "a full list, and no better than its last"
    );
    assert_eq!(b.enter(run(600, 7)), Some(3));
    let scores: Vec<(u32, u8)> = b.runs().iter().map(|r| (r.score, r.course)).collect();
    assert_eq!(scores, [(900, 2), (700, 3), (700, 4), (600, 7), (500, 1)]);
    b.cleared = 0x00A5_0003;
    let bytes = b.encode();
    assert_eq!(bytes.len(), 30);
    assert_eq!(Board::decode(&bytes), Some(b.clone()));
    assert_eq!(Board::decode(&bytes[..29]), None);
    let mut other = bytes;
    other[0] = 2;
    assert_eq!(Board::decode(&other), None, "another version");
    let mut mixed = bytes;
    mixed.swap(1, 6);
    mixed.swap(2, 7);
    assert_eq!(Board::decode(&mixed), None, "not the best first");
    for (place, course) in [(0, 0u8), (2, 25), (4, 255)] {
        let mut nowhere = bytes;
        nowhere[1 + 5 * place + 4] = course;
        assert_eq!(Board::decode(&nowhere), None, "a run on course {course}");
    }
    // A place nobody has taken has no course either.
    let mut short = Board::decode(&Board::load().encode()).unwrap();
    short.enter(run(300, 2));
    let mut odd = short.encode();
    assert_eq!(Board::decode(&odd), Some(short));
    odd[1 + 5 * 3 + 4] = 7;
    assert_eq!(Board::decode(&odd), None, "no points on course 7");
    // A run taken off: those after it move up.
    b.remove(1);
    let scores: Vec<u32> = b.runs().iter().map(|r| r.score).collect();
    assert_eq!(scores, [900, 700, 600, 500]);
    assert_eq!(Board::decode(&b.encode()), Some(b));
}

/// The card holds its lines: in every phase, in a wide window, in
/// narrow ones and in the smallest the shell gives, with an empty list
/// and with five runs as long as runs get, every line of the card ends
/// above its buttons and inside it, the card is in the window, and the
/// line at the bottom is not on it. A window too low for all the lines
/// gets the last of them, and the lowest no heading; the tree has all
/// of it either way (granskning 0022:6, U2, U3).
#[test]
fn the_card_holds_its_lines() {
    let longest = Run {
        score: u32::MAX,
        course: 24,
    };
    for (w, h) in [
        (1280.0, 800.0),
        (800.0, 600.0),
        (400.0, 700.0),
        (340.0, 900.0),
        (640.0, 360.0),
        (320.0, 240.0),
        (320.0, 196.0),
    ] {
        for full in [false, true] {
            for phase in [Phase::Ready, Phase::Paused, Phase::Cleared, Phase::Over] {
                let mut p = page(w, h);
                if full {
                    p.board.top = [longest; board::KEEP];
                    p.board.stored = false;
                }
                p.banked = u32::MAX;
                p.place = Some(4);
                p.phase = phase;
                frame(&mut p, 0);
                let l = p.layout();
                let (heading, lines, _) = p.card_text().unwrap();
                assert!(l.skip < lines.len(), "the last line is always there");
                // At a beacon and when the run is over the last line is
                // the points: the one a window too low for the others
                // keeps (granskning 0023:6).
                if matches!(phase, Phase::Cleared | Phase::Over) {
                    let last = lines.last().unwrap();
                    assert!(last.starts_with("Poäng "), "{phase:?}: {last:?}");
                }
                mock::with(|hst| {
                    for line in &lines[l.skip..] {
                        // The card's own node: the bar has said the count
                        // before it.
                        let node = hst
                            .sem
                            .iter()
                            .rev()
                            .find(|n| n.text == *line)
                            .unwrap_or_else(|| panic!("{line}"));
                        let bottom = node.y + node.h;
                        assert!(
                            bottom <= l.main.y - 4.0 && node.x >= l.card.x,
                            "{w} x {h}, {phase:?}, a full list {full}: {line:?} ends at {bottom}, the buttons are at {}",
                            l.main.y
                        );
                    }
                });
                assert!(l.main.y + l.main.h <= l.card.y + l.card.h);
                assert!(
                    l.card.y + l.card.h <= h,
                    "{w} x {h}, {phase:?}: the card is in the window"
                );
                // The line at the bottom is not drawn over the card, and
                // the tree has it, and every line of the card, drawn or not.
                let readout = mock::with(|hst| {
                    hst.frame_ops().iter().find_map(|o| match o {
                        mock::Op::Text { y, text, .. }
                            if text.starts_with("Grafik ") && text.contains(" av 5") =>
                        {
                            Some(*y)
                        }
                        _ => None,
                    })
                });
                assert!(readout.is_none_or(|y| y >= l.card.y + l.card.h));
                let said = texts();
                assert!(said.iter().any(|t| t.starts_with("Grafik 3 av 5 · ")));
                assert!(lines.iter().all(|line| said.contains(line)), "{said:?}");
                // The page's name in the bar and the card's own heading,
                // which before a run is the name of this copy.
                let named = |word: &str| said.iter().filter(|t| *t == word).count();
                assert!(named("Hopp") >= 1 && named(&heading) >= 1, "{said:?}");
                if heading == "Hopp med sprites" {
                    // The bar is `hopp`'s; the card says which page this is.
                    assert_eq!(named("Hopp"), 1, "{w} x {h}: the bar's");
                }
            }
        }
    }
}

/// The count in the bar ends before the button beside it, however
/// narrow the window and however many points: as much of it is shown as
/// there is room for, down to the points alone (granskning 0022:6).
#[test]
fn the_bar_holds_its_count() {
    let mut forms = std::collections::BTreeSet::new();
    for w in [320.0, 360.0, 400.0, 480.0, 640.0, 800.0, 1280.0] {
        for banked in [0u32, 1_400, 12_345_678] {
            let mut p = page_on(24, w, 700.0);
            assert!(press(&mut p, key::ENTER));
            p.banked = banked;
            frame(&mut p, 0);
            let l = p.layout();
            let status = p.status();
            let score = points(banked);
            let (x, text) = mock::with(|h| {
                h.frame_ops()
                    .iter()
                    .find_map(|o| match o {
                        mock::Op::Text { x, y, text, .. }
                            if *y == l.bar.y + 11.0
                                && (text.ends_with(&score) || *text == status) =>
                        {
                            Some((*x, text.clone()))
                        }
                        _ => None,
                    })
                    .expect("the count")
            });
            let end = x + text.chars().count() as f32 * 14.0 * mock::CHAR_WIDTH_FACTOR;
            assert!(
                end <= l.level.x - 2.0,
                "{w} wide, {banked} points: {text:?} ends at {end}, the button begins at {}",
                l.level.x
            );
            assert!(texts().contains(&status), "the tree says all of it");
            forms.insert(text.chars().filter(|c| *c == '·').count());
        }
    }
    // All of it, three parts, two parts, and the points alone.
    assert_eq!(forms.into_iter().collect::<Vec<_>>(), [0, 1, 2, 4]);
}

/// Points are written in threes.
#[test]
fn points_are_written_in_threes() {
    for (n, said) in [
        (0, "0"),
        (999, "999"),
        (1000, "1 000"),
        (12_400, "12 400"),
        (1_234_567, "1 234 567"),
    ] {
        assert_eq!(points(n), said);
    }
}

/// Foes and hearts are in the picture until they are gone: a foe that
/// was jumped on is no longer drawn and leaves specks, and so does a
/// heart that was picked up. A figure that was just hit is seen and not
/// seen by turns; its shadow stays.
#[test]
fn foes_and_hearts_are_seen_until_they_are_gone() {
    let mut c = c1().clone();
    c.mobs.push(Mob {
        kind: Foe::Walker,
        at: [1.6, 0.0, 0.5],
        travel: [0.0; 3],
        period_ms: 1000,
        phase_ms: 0,
    });
    c.hearts.push([-1.5, 1.0, 0.5]);
    let c = Rc::new(c);
    let heart = || mock::with(|h| h.frame_ops().iter().any(is_heart));
    for q in 1..=5u8 {
        let mut p = page(1280.0, 800.0);
        p.set_level(q);
        p.world = World::new(c.clone());
        let with = frame(&mut p, 0);
        assert!(p.things.contains(&Thing::Mob(0)) && p.things.contains(&Thing::Heart(0)));
        assert!(heart(), "level {q}: the heart");
        p.world.slain = 1;
        p.world.picked = 1;
        let without = frame(&mut p, 0);
        assert!(without + 2 <= with, "level {q}: {without} ops after {with}");
        assert!(!p.things.contains(&Thing::Mob(0)) && !p.things.contains(&Thing::Heart(0)));
        assert!(!heart());
    }
    // In the game: down on the foe, then over to the heart.
    let mut p = page(1280.0, 800.0);
    p.world = World::new(c.clone());
    assert!(press(&mut p, key::ENTER));
    frame(&mut p, 0);
    p.world.pos = [1.6, 1.4, 0.5];
    p.world.ground = None;
    let mut n = 0;
    while p.world.slain == 0 {
        frame(&mut p, 16);
        n += 1;
        assert!(n < 60);
    }
    assert!(p.fx.live() >= 16, "what is left of it: {}", p.fx.live());
    assert_eq!(p.score(), world::FOE_POINTS);
    let before = p.fx.live();
    p.world.pos = [-1.5, 0.4, 0.5];
    frame(&mut p, 16);
    assert_eq!((p.world.hearts, p.world.picked), (world::HEARTS + 1, 1));
    assert!(p.fx.live() > before);

    // Hit: the antenna is in every other tenth of a second's frames.
    let mut p = page(1280.0, 800.0);
    p.world = World::new(c);
    assert!(press(&mut p, key::ENTER));
    frame(&mut p, 0);
    p.world.pos = [1.6, 0.0, 0.5];
    frame(&mut p, 16);
    assert_eq!((p.world.hits, p.world.hearts), (1, world::HEARTS - 1));
    let (mut seen, mut hidden) = (0, 0);
    while p.world.hurt_ms > 0 {
        frame(&mut p, 16);
        let antenna = mock::with(|h| h.frame_ops().iter().any(is_figure));
        if antenna {
            seen += 1;
        } else {
            hidden += 1;
        }
    }
    assert!(seen > 20 && hidden > 20, "{seen} seen, {hidden} not");
}

/// The figure is one sprite: the row for the side it is seen from (each
/// of the eight drawn, none mirrored), the column for the step it is in
/// (standing, the four steps of a run by the swing of its feet, in the
/// air), its anchor where it stands, as large as a unit is at its middle,
/// and as low as `hopp` makes it when it lands. Hit, it blinks.
#[test]
fn the_figure_is_one_sprite() {
    let d = core::f32::consts::FRAC_1_SQRT_2;
    let cam = with_cam();
    let sides = [
        ((0.0, 1.0), 0),
        ((d, d), 1),
        ((1.0, 0.0), 2),
        ((d, -d), 3),
        ((0.0, -1.0), 4),
        ((-d, -d), 5),
        ((-1.0, 0.0), 6),
        ((-d, d), 7),
    ];
    // Standing; running at four points of a stride, whose wave of 0,
    // 0.34, 0.8 and 1 gives the feet a swing of -0.18, -0.06, 0.11 and
    // 0.18 (`hopp`'s reckoning); in the air.
    let steps: [(bool, f32, f32, u16); 6] = [
        (true, 0.0, 0.0, sprites::STAND),
        (true, 3.0, 0.0, 1),
        (true, 3.0, 0.17, 2),
        (true, 3.0, 0.4, 3),
        (true, 3.0, 0.5, 4),
        (false, 3.0, 0.5, sprites::AIR),
    ];
    for (face, row) in sides {
        for (grounded, speed, stride, col) in steps {
            for squash in [1.0f32, 0.8] {
                let mut w = World::new(first());
                w.pos = [0.5, 0.2, 1.0];
                w.face = face;
                w.vel = [speed * face.0, 0.0, speed * face.1];
                w.stride = stride;
                w.ground = if grounded { w.ground.or(Some(0)) } else { None };
                w.squash = squash;
                w.hurt_ms = 0;
                let ops = with_pen(3, move |pen| actors::figure(pen, &w).unwrap());
                assert_eq!(ops.len(), 1, "{ops:?}");
                let mock::Op::Sprite {
                    x,
                    y,
                    w: sw,
                    h: sh,
                    resource_id,
                    src,
                    flags,
                } = ops[0]
                else {
                    panic!("{ops:?}");
                };
                let what = std::format!("facing {face:?}, step {col}, squash {squash}");
                assert_eq!(resource_id, i32::from(sprites::FIGURE_SHEET.0));
                assert_eq!(src, [i32::from(col) * 80, row * 96, 80, 96], "{what}");
                assert_eq!(flags, 0, "{what}: drawn, not mirrored");
                let e = cam.to_eye([0.5, 0.2, 1.0]);
                let (px, py) = cam.to_window(e);
                // As large as a unit is at its middle, its anchor at its feet.
                let middle = cam.to_eye([0.5, 0.2 + sprites::MIDDLE, 1.0]);
                let k = cam.focal / middle[2] / sprites::UNIT;
                let (kx, ky) = (
                    k * (1.0 + (1.0 - squash) * 0.5),
                    k * sprites::squashed(squash),
                );
                assert!(
                    (sw - 80.0 * kx).abs() < 1.0e-3 && (sh - 96.0 * ky).abs() < 1.0e-3,
                    "{what}"
                );
                assert!(
                    (x + 40.0 * kx - px).abs() < 1.0e-3 && (y + 77.0 * ky - py).abs() < 1.0e-3,
                    "{what}"
                );
            }
        }
    }
    // Hit, it is drawn in every other tenth of a second.
    let mut w = World::new(first());
    w.pos = [0.5, 0.2, 1.0];
    let blink = |hurt: i32| {
        let mut w = w.clone();
        w.hurt_ms = hurt;
        with_pen(3, move |pen| actors::figure(pen, &w).unwrap()).len()
    };
    assert_eq!((blink(0), blink(90), blink(180), blink(270)), (1, 1, 0, 1));
    w.hurt_ms = 0;
}

/// A coin is one sprite: the step of its turn as `hopp` turns it, a
/// sixteenth of a turn to a step and the same again half a turn on, so
/// that it turns the way `hopp`'s does; and a heart is the last cell.
#[test]
fn a_coin_turns_as_hopp_turns_it() {
    let cell = |draw: fn(&mut Pen)| {
        let ops = with_pen(3, draw);
        assert_eq!(ops.len(), 1, "{ops:?}");
        let mock::Op::Sprite {
            resource_id,
            src,
            flags,
            ..
        } = ops[0]
        else {
            panic!("{ops:?}");
        };
        assert_eq!((resource_id, flags), (i32::from(sprites::THING_SHEET.0), 0));
        src[0] / 48
    };
    // A turn is 2200 ms; 137.5 is a sixteenth.
    let steps = [
        cell(|pen| actors::coin(pen, [0.0, 1.0, 4.0], 0, 0).unwrap()),
        cell(|pen| actors::coin(pen, [0.0, 1.0, 4.0], 0, 138).unwrap()),
        cell(|pen| actors::coin(pen, [0.0, 1.0, 4.0], 0, 275).unwrap()),
        cell(|pen| actors::coin(pen, [0.0, 1.0, 4.0], 0, 550).unwrap()),
        cell(|pen| actors::coin(pen, [0.0, 1.0, 4.0], 0, 962).unwrap()),
        cell(|pen| actors::coin(pen, [0.0, 1.0, 4.0], 0, 1238).unwrap()),
    ];
    assert_eq!(steps, [0, 1, 2, 4, 7, 1]);
    let heart = cell(|pen| actors::heart(pen, [0.0, 1.0, 4.0], 0, 600).unwrap());
    assert_eq!(heart, i32::from(sprites::HEART_CELL));
}

/// A foe is one sprite at every level and every distance: the row of its
/// kind, looking the way it heads (the sheet has it looking to the right,
/// so heading left is the same cell mirrored), standing where it stands,
/// as large as a unit is there. What sticks out of it is inside its box.
#[test]
fn a_foe_is_one_sprite() {
    for (kind, row) in [(Foe::Walker, 0), (Foe::Spike, 1), (Foe::Flyer, 2)] {
        let foe = |z: f32, phase_ms: i32| Mob {
            kind,
            at: [0.0, 0.0, z],
            travel: [1.0, 0.0, 0.0],
            period_ms: 1000,
            phase_ms,
        };
        for q in 1..=5u8 {
            for (z, phase) in [(4.0, 0), (4.0, 600), (70.0, 0)] {
                let m = foe(z, phase);
                let ops = with_pen(q, move |pen| actors::mob(pen, &m, 0, 0).unwrap());
                assert_eq!(ops.len(), 1, "{kind:?} at level {q}, {z} away: {ops:?}");
                let mock::Op::Sprite {
                    x,
                    y,
                    resource_id,
                    src,
                    flags,
                    w,
                    h,
                } = ops[0]
                else {
                    panic!("{ops:?}");
                };
                assert_eq!(resource_id, i32::from(sprites::FOE_SHEET.0));
                assert_eq!(src[1], row * i32::from(sprites::FOE.size.1), "{kind:?}");
                let left = foe(z, phase).heading(0) < 0.0;
                assert_eq!(flags, i32::from(left), "{kind:?} heading left: {left}");
                // Its anchor where it stands, the one that flies where it
                // bobs to (at time 0, its lowest), as large as a unit is
                // there.
                let cam = with_cam();
                let mut at = foe(z, phase).place(0);
                if kind == Foe::Flyer {
                    at[1] += (view::wave(0, 900) - 0.5) * 0.08;
                }
                let e = cam.to_eye(at);
                let (px, py) = cam.to_window(e);
                let k = cam.focal / e[2] / sprites::UNIT;
                let what = std::format!("{kind:?} at level {q}, {z} away");
                assert!(
                    (w - k * 112.0).abs() < 1.0e-3 && (h - k * 72.0).abs() < 1.0e-3,
                    "{what}"
                );
                assert!(
                    (x + 56.0 * k - px).abs() < 1.0e-3 && (y + 60.0 * k - py).abs() < 1.0e-3,
                    "{what}"
                );
            }
        }
        // The step it is in: the walker's feet and the flyer's wings swing
        // as `hopp` swings them, from one end at time 0 to the other half a
        // period on; the spiked one has one picture.
        let step = |clock: i32| {
            let m = foe(4.0, 0);
            let ops = with_pen(3, move |pen| actors::mob(pen, &m, 0, clock).unwrap());
            let mock::Op::Sprite { src, .. } = ops[0] else {
                panic!("{ops:?}");
            };
            src[0] / i32::from(sprites::FOE.size.0)
        };
        let ends = match kind {
            // swing -1 then 1: the last of WALKER_STEPS, then the first.
            Foe::Walker => (step(0), step(220), (3, 0)),
            Foe::Spike => (step(0), step(220), (0, 0)),
            // swing -1 then 1, times 0.2: the first of FLAPS, then the last.
            Foe::Flyer => (step(0), step(120), (0, 3)),
        };
        assert_eq!((ends.0, ends.1), ends.2, "{kind:?}");
        // Heading both ways in a period.
        assert!(foe(4.0, 0).heading(0) != foe(4.0, 600).heading(0));
        let (b, body) = (actors::mob_box(&foe(4.0, 0), 0), foe(4.0, 0).body(0));
        assert!((0..3).all(|k| b.min[k] <= body.min[k] && b.max[k] >= body.max[k]));
    }
}
