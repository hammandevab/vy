//! What a sight leaves out may not be seen, and most of what is behind the
//! eye is left out.

use alloc::vec::Vec;

use crate::m3::Scene;
use crate::sight::{ball, moved, moved_block, Sight};
use crate::space::{add, apply, chance, length, look, place_sized, scale, sub, unit, PI, V3};

const SIZE: (f32, f32) = (1280.0, 800.0);

fn scene(eye: V3, target: V3) -> Scene {
    Scene {
        view: look(eye, target),
        focal: 700.0,
        centre: [640.0, 400.0],
        near: 0.2,
        far: 900.0,
        sun_dir: unit([0.5, 0.4, 0.7]),
        sun: [1.0; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    }
}

/// Whether a point is drawn somewhere in the window.
fn shows(s: &Scene, p: V3) -> bool {
    let q = apply(&s.view, p);
    let (x, y) = (
        s.centre[0] + s.focal * q[0] / q[2],
        s.centre[1] - s.focal * q[1] / q[2],
    );
    q[2] > s.near && (0.0..SIZE.0).contains(&x) && (0.0..SIZE.1).contains(&y)
}

fn thrown(i: u32, k: u32, most: f32) -> V3 {
    [0, 1, 2].map(|j| most * (2.0 * chance(i, 3 * k + j, 77) - 1.0))
}

/// Of a thousand balls and eyes, none is left out that has a point in the
/// window, nor one whose shadow has; and most that have none are.
#[test]
fn what_is_left_out_is_not_seen() {
    let (mut out, mut unseen) = (0, 0);
    for i in 0..1000 {
        let eye = add(thrown(i, 1, 30.0), [0.0, 32.0, 0.0]);
        let s = scene(eye, add(eye, unit(thrown(i, 2, 1.0))));
        let sight = Sight::new(&s, SIZE);
        let r = 0.2 + 4.0 * chance(i, 9, 78);
        let at = thrown(i, 4, 60.0);
        let points: Vec<V3> = (0..200)
            .map(|k| add(at, scale(unit(thrown(i, 20 + k, 1.0)), r)))
            .collect();
        let any = points.iter().any(|p| shows(&s, *p));
        assert!(sight.sees(at, r) || !any, "ball {i}");
        // What its corners throw on a floor that it stands on.
        let low = at[1] - r;
        let down = |p: &V3| {
            let k = (p[1] - low) / s.sun_dir[1];
            sub(*p, scale(s.sun_dir, k))
        };
        let shade = points.iter().any(|p| shows(&s, down(p)));
        assert!(
            sight.sees_shadow(at, r) || !(any || shade),
            "the shadow of ball {i}"
        );
        out += u32::from(!sight.sees(at, r));
        unseen += u32::from(!any);
    }
    assert!(10 * out > 9 * unseen, "{out} left out of {unseen}");
}

/// The same of boxes that are flat or tall, and turned: none is left out that
/// has a point in the window or in the water, nor one whose shadow falls there on
/// the lowest of the ground; and far more are than of the balls round them.
#[test]
fn a_box_that_is_left_out_is_not_seen() {
    let (mut boxes, mut balls, mut shades) = (0, 0, 0);
    for i in 0..1000 {
        // An eye over a floor, and a wall or a slab somewhere on it.
        let (water, lowest) = (0.0, 0.0);
        let flat = |k: u32, high: f32| {
            let [x, _, z] = thrown(i, k, 40.0);
            [x, 0.3 + high * chance(i, k, 79), z]
        };
        let eye = flat(1, 6.0);
        let way = thrown(i, 2, 1.0);
        let s = scene(eye, add(eye, unit([way[0], 0.3 * way[1], way[2]])));
        let sight = Sight::new(&s, SIZE).mirrored(water).above(lowest);
        let half = [6.0 * chance(i, 9, 78), 4.0 * chance(i, 10, 78), 0.3];
        let at = flat(4, 3.0);
        let m = place_sized(at, 6.0 * chance(i, 11, 78), 1.0);
        let block = moved_block(&m, ([0.0, 1.0, 0.0], half));
        let points: Vec<V3> = (0..200)
            .map(|k| thrown(i, 20 + k, 1.0))
            .map(|p| [p[0] * half[0], 1.0 + p[1] * half[1], p[2] * half[2]])
            .map(|p| apply(&m, p))
            .collect();
        for p in &points {
            assert!((0..3).all(|k| (p[k] - block.0[k]).abs() <= block.1[k] + 1e-3));
        }
        let sunk = |p: &V3| p[1] < water;
        let in_water = |p: &V3| !sunk(p) && shows(&s, [p[0], 2.0 * water - p[1], p[2]]);
        let any = points.iter().any(|p| shows(&s, *p) || in_water(p));
        assert!(sight.sees_block(&block) || !any, "box {i}");
        let down = |p: &V3| sub(*p, scale(s.sun_dir, (p[1] - lowest) / s.sun_dir[1]));
        let shade = points.iter().any(|p| !sunk(p) && shows(&s, down(p)));
        let r = length(half);
        // (One that stands so high throws a longer shadow than is followed.)
        let followed = points.iter().all(|p| p[1] - lowest < 2.0 * r);
        if followed {
            assert!(sight.sees_block_shadow(&block) || !shade, "its shadow {i}");
        }
        boxes += u32::from(!sight.sees_block(&block));
        balls += u32::from(!sight.sees(block.0, r));
        shades += u32::from(followed && !sight.sees_block_shadow(&block));
    }
    assert!(boxes > balls && shades > 500, "{boxes} {balls} {shades}");
}

/// What is right behind the eye is not seen, but the shadow it throws ahead
/// is.
#[test]
fn a_shadow_from_behind_is_seen() {
    let mut s = scene([0.0, 1.7, 0.0], [0.0, 1.2, 5.0]);
    s.sun_dir = unit([0.0, 0.5, -1.0]);
    let sight = Sight::new(&s, SIZE);
    let (at, r) = ([0.0, 2.0, -4.0], 2.0);
    assert!(!sight.sees(at, r));
    assert!(sight.sees_shadow(at, r));
    // With the sun ahead it falls the other way.
    s.sun_dir = unit([0.0, 0.5, 1.0]);
    assert!(!Sight::new(&s, SIZE).sees_shadow(at, r));
}

/// `least` leaves out what is too small, and nothing before it is set.
#[test]
fn the_least_is_in_pixels() {
    let mut sight = Sight::new(&scene([0.0; 3], [0.0, 0.0, 1.0]), SIZE);
    let far = [0.0, 0.0, 350.0];
    assert!(sight.sees(far, 0.1));
    sight.least = 2.0;
    // 0.1 at 350 is a fifth of a pixel, 1.1 a little over two.
    assert!(!sight.sees(far, 0.1) && !sight.sees_shadow(far, 0.1));
    assert!(sight.sees(far, 1.1));
}

/// The ball of a model holds each of its corners, wherever it is put.
#[test]
fn a_ball_holds_its_corners() {
    let corners: Vec<V3> = (0..40)
        .map(|k| add(thrown(k, 3, 2.0), [5.0, 0.0, 1.0]))
        .collect();
    let mut bytes = (corners.len() as u32).to_le_bytes().to_vec();
    bytes.extend(3u32.to_le_bytes());
    for p in &corners {
        bytes.extend(p.iter().flat_map(|v| v.to_le_bytes()));
        bytes.extend([0; 24]);
    }
    bytes.extend([0; 6]);
    let own = ball(&bytes);
    let mut at = place_sized([3.0, 1.0, -8.0], 0.3 * PI, 2.5);
    // Flattened, as a thing that is stretched.
    for v in &mut at[4..7] {
        *v *= 0.4;
    }
    let (mid, r) = moved(&at, own);
    for p in &corners {
        assert!(length(sub(*p, own.0)) <= own.1 + 1e-4);
        assert!(length(sub(apply(&at, *p), mid)) <= r + 1e-3);
    }
    assert!(own.1 < 3.5, "{own:?}");
    // Of no corners, nothing.
    assert_eq!(ball(&[]), ([0.0; 3], 0.0));
}

/// In a scene whose water mirrors, what is seen only in the water is not
/// left out either: a lantern over the window's upper edge.
#[test]
fn what_the_water_shows_is_seen() {
    let height = 1.5;
    let under = |p: V3| [p[0], 2.0 * height - p[1], p[2]];
    let mut only = 0;
    for i in 0..1000 {
        let eye = add(thrown(i, 1, 30.0), [0.0, 32.0, 0.0]);
        let s = scene(eye, add(eye, unit(thrown(i, 2, 1.0))));
        let sight = Sight::new(&s, SIZE).mirrored(height);
        let r = 0.2 + 4.0 * chance(i, 9, 78);
        let at = thrown(i, 4, 60.0);
        let any = |to: &dyn Fn(V3) -> V3| {
            (0..200)
                .map(|k| add(at, scale(unit(thrown(i, 20 + k, 1.0)), r)))
                .any(|p| p[1] > height && shows(&s, to(p)))
        };
        let wet = any(&under);
        assert!(sight.sees(at, r) || !wet, "ball {i}");
        only += u32::from(wet && !Sight::new(&s, SIZE).sees(at, r));
        // What is all under the water is not in it.
        if at[1] + r <= height {
            assert_eq!(sight.sees(at, r), Sight::new(&s, SIZE).sees(at, r));
        }
    }
    assert!(only > 20, "{only} seen in the water alone");
}
