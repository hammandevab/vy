//! The eye in rooms of boxes, and what hides whom.

use super::*;
use crate::m3::Model;
use crate::space::{ahead, place};
use std::vec;

const DT: f32 = 1.0 / 60.0;

/// A wall or a post from the floor up: x, z, half as wide, half as deep, high.
type Wall = [f32; 5];

fn open(walls: &[Wall]) -> impl Fn(V3) -> bool + '_ {
    |p| {
        p[1] > 0.1
            && walls
                .iter()
                .all(|w| (p[0] - w[0]).abs() > w[2] || (p[2] - w[1]).abs() > w[3] || p[1] > w[4])
    }
}

/// How far below the middle of the picture `p` is, as a share of half of it.
fn down(eye: &Eye, half: f32, p: V3) -> f32 {
    let below = |to: V3| {
        let d = sub(to, eye.at);
        atan2(-d[1], sqrt(d[0] * d[0] + d[2] * d[2]))
    };
    (below(p) - below(eye.target)) / (half * eye.wide)
}

#[test]
fn in_the_open_it_is_where_its_measures_say() {
    let mut cam = Follow::new(0.0);
    cam.pitch = 0.0;
    let held = Held::man([3.0, 0.0, 5.0]);
    let mut eye = cam.step(DT, &held, &open(&[]));
    for _ in 0..600 {
        eye = cam.step(DT, &held, &open(&[]));
    }
    let w = cam.ways;
    assert!((eye.at[0] - 3.0 - w.side).abs() < 0.01, "{eye:?}");
    assert!((eye.at[1] - held.brow - w.over).abs() < 0.01, "{eye:?}");
    assert!((eye.at[2] - 5.0 + w.far).abs() < w.keeps + 0.01, "{eye:?}");
    // To the right is to the right, and down is down.
    cam.turn([0.4, 0.3]);
    let eye = cam.step(DT, &held, &open(&[]));
    let way = sub(eye.target, eye.at);
    assert!(way[0] > 0.0 && way[1] < 0.0 && way[2] > 0.0);
    cam.turn([0.0, 9.0]);
    assert_eq!(cam.pitch, cam.ways.down);
}

/// Whatever room he walks and turns in, it is never in a wall, his waist is
/// in the picture, and it does not leap.
#[test]
fn in_a_room_it_is_never_in_a_wall_and_never_loses_him() {
    let walls: [Wall; 7] = [
        [0.0, 6.2, 6.4, 0.2, 5.0],
        [0.0, -6.2, 6.4, 0.2, 5.0],
        [6.2, 0.0, 0.2, 6.4, 5.0],
        [-6.2, 0.0, 0.2, 6.4, 5.0],
        [2.5, 1.0, 0.9, 0.9, 5.0],
        [-3.0, -2.0, 0.15, 0.15, 5.0],
        [-1.0, 3.4, 1.4, 0.3, 1.2],
    ];
    let open = open(&walls);
    let mut cam = Follow::new(0.0);
    let (mut at, mut seen, mut all) = ([0.0, 0.0, -1.0], 0, 0);
    let mut was: Option<Eye> = None;
    for k in 0..7200u32 {
        let t = k as f32 * DT;
        let (yaw, pitch) = (0.35 * t, 0.2 + 0.5 * crate::math::sin(0.23 * t));
        (cam.yaw, cam.pitch) = (yaw, pitch);
        // He goes about and slides along what he meets.
        let go = scale(ahead(1.7 * crate::math::sin(0.31 * t) + 0.9 * t), 3.0 * DT);
        for axis in [0, 2] {
            let mut to = at;
            to[axis] += go[axis];
            let free = |x: f32, z: f32| open([to[0] + x, 1.0, to[2] + z]);
            if free(0.35, 0.0) && free(-0.35, 0.0) && free(0.0, 0.35) && free(0.0, -0.35) {
                at = to;
            }
        }
        let held = Held::man(at);
        let eye = cam.step(DT, &held, &open);
        assert!(open(eye.at), "in a wall at {k}: {eye:?}");
        let low = down(&eye, cam.ways.half, add(at, [0.0, held.waist, 0.0]));
        assert!(low < 1.0, "his waist is out of the picture at {k}: {low}");
        if let Some(was) = was {
            // Out slowly: in one frame it goes no further than past a post.
            assert!(eye.far - was.far < 0.8, "leaps out at {k}: {was:?} {eye:?}");
        }
        // Whether his head is seen past the walls.
        let head = add(at, [0.0, held.brow, 0.0]);
        let clear = (1..20).all(|j| {
            let u = j as f32 / 20.0;
            open(add(eye.at, scale(sub(head, eye.at), u)))
        });
        seen += u32::from(clear);
        all += 1;
        was = Some(eye);
    }
    let share = seen as f32 / all as f32;
    assert!(share > 0.93, "seen in {share} of the frames");
}

#[test]
fn a_thin_post_may_be_between_them_and_a_wall_may_not() {
    let far = |walls: &[Wall]| behind([0.0, 1.7, 0.0], [0.0, 0.0, 1.0], 4.4, 2.2, &open(walls));
    let past = far(&[[0.0, -1.2, 0.2, 0.15, 5.0]]);
    let (from, to) = past.post.unwrap();
    assert!(past.free == 4.4 && from < 1.05 && to >= 1.35, "{past:?}");
    // A wall as thin, one as thick as it is wide, and a post far off.
    for wall in [
        [0.0, -1.2, 3.0, 0.15, 5.0],
        [0.0, -1.7, 0.4, 0.6, 5.0],
        [0.0, -3.2, 0.2, 0.15, 5.0],
    ] {
        let back = far(&[wall]);
        let front = -wall[1] - wall[3];
        assert!(
            back.post.is_none() && (back.free - front).abs() < 0.03,
            "{back:?}"
        );
    }
}

#[test]
fn it_takes_the_other_shoulder_when_something_is_behind_one() {
    let wall = [[1.6, -2.0, 1.4, 0.8, 5.0]];
    let mut cam = Follow::new(0.0);
    let held = Held::man([0.0; 3]);
    for _ in 0..180 {
        cam.step(DT, &held, &open(&wall));
    }
    let eye = cam.step(DT, &held, &open(&wall));
    assert!(eye.at[0] < 0.15 && eye.far > 3.5, "{eye:?}");
}

#[test]
fn a_giant_is_seen_to_the_top_and_he_to_his_waist() {
    let mut cam = Follow::new(0.0);
    let held = Held {
        foe: Some(([0.0, 0.0, 5.0], 7.0)),
        ..Held::man([0.0; 3])
    };
    let mut eye = cam.step(DT, &held, &open(&[]));
    for _ in 0..600 {
        eye = cam.step(DT, &held, &open(&[]));
    }
    let half = cam.ways.half;
    assert!(down(&eye, half, [0.0, held.waist, 0.0]) < 1.0);
    let top = down(&eye, half, [0.0, 7.0, 5.0]);
    assert!(top > -1.25, "{top} {eye:?}");
    // With a wall at its back it sees wider instead.
    let wall = [[0.0, -4.0, 30.0, 0.5, 30.0]];
    cam.leaps();
    for _ in 0..600 {
        eye = cam.step(DT, &held, &open(&wall));
    }
    assert!(eye.wide > 1.1 && eye.wide <= cam.ways.widens);
}

fn boxes(all: &[(V3, V3)]) -> Vec<u8> {
    let mut m = Model::new();
    for (lo, hi) in all {
        let p = |k: usize| -> V3 {
            [
                if k & 1 == 0 { lo[0] } else { hi[0] },
                if k & 2 == 0 { lo[1] } else { hi[1] },
                if k & 4 == 0 { lo[2] } else { hi[2] },
            ]
        };
        for (a, b, c, d) in [
            (0, 2, 3, 1),
            (4, 5, 7, 6),
            (0, 1, 5, 4),
            (2, 6, 7, 3),
            (0, 4, 6, 2),
            (1, 3, 7, 5),
        ] {
            let at =
                [a, b, c, d].map(|k| m.vertex(p(k), [0.0, 1.0, 0.0], [0.0; 2], [255; 3]).unwrap());
            m.triangle(at[0], at[1], at[2]);
            m.triangle(at[0], at[2], at[3]);
        }
    }
    m.to_bytes()
}

#[test]
fn a_flat_stone_is_in_the_way_all_the_way_up() {
    let s = Shape::of(&boxes(&[([-1.0, 0.0, -0.1], [1.0, 3.0, 0.1])]));
    let at = place([0.0, 0.0, 2.0], 0.0);
    for up in [0.3, 1.0, 1.6, 2.4] {
        let much = s.hides(&at, [0.0, up, 0.0], [0.0, up, 4.0]);
        assert!(much > HIDES, "{up}: {much}");
    }
    // Past its side, over it, and when it is behind him: not.
    assert!(s.hides(&at, [2.4, 1.0, 0.0], [2.4, 1.0, 4.0]) < FREES);
    assert!(s.hides(&at, [0.0, 4.2, 0.0], [0.0, 4.2, 4.0]) < FREES);
    assert!(s.hides(&at, [0.0, 1.0, -4.0], [0.0, 1.0, 0.0]) < FREES);
}

#[test]
fn a_gate_is_in_the_way_where_its_legs_are() {
    let s = Shape::of(&boxes(&[
        ([-2.0, 0.0, -0.2], [-1.6, 3.4, 0.2]),
        ([1.6, 0.0, -0.2], [2.0, 3.4, 0.2]),
        ([-2.0, 3.0, -0.2], [2.0, 3.4, 0.2]),
    ]));
    let at = place([0.0, 0.0, 2.0], 0.0);
    let through = |x: f32| s.hides(&at, [x, 1.4, 0.0], [x, 1.2, 4.0]);
    assert!(through(1.8) > HIDES && through(-1.8) > HIDES);
    assert!(
        through(0.0) < FREES && through(0.6) < FREES,
        "{}",
        through(0.6)
    );
}

#[test]
fn it_fades_softly_and_does_not_blink() {
    let s = Shape::of(&boxes(&[([-0.4, 0.0, -0.4], [0.4, 3.0, 0.4])]));
    let mut veil = Veil::default();
    let things = vec![
        (place([0.0, 0.0, 2.0], 0.0), &s),
        (place([9.0, 0.0, 2.0], 0.0), &s),
    ];
    let mut was = 1.0;
    for k in 0..90 {
        veil.step(DT, [0.0, 1.6, 0.0], [0.0, 1.2, 4.0], &things);
        assert!(veil.left(0) <= was && was - veil.left(0) < 0.15, "{k}");
        was = veil.left(0);
    }
    assert_eq!((veil.left(0), veil.left(1), veil.left(7)), (LEFT, 1.0, 1.0));
    // The eye shakes at its edge: it turns whole once, or not at all.
    let mut turns = 0;
    let mut hid = true;
    for k in 0..600 {
        let x = 0.52 + 0.03 * crate::math::sin(k as f32);
        veil.step(DT, [x, 1.6, 0.0], [x, 1.2, 4.0], &things);
        turns += u32::from(veil.all[0].1 != hid);
        hid = veil.all[0].1;
    }
    assert!(turns <= 1, "{turns}");
}
