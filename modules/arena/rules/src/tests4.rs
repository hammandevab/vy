//! The fourth round of the rules held against themselves: the maps as a
//! player meets them. Nothing on them hangs in the air, and no passage
//! between two things is so narrow that a player who sees it cannot go
//! through it.

use crate::geo::{Solid, FIGURE, M, STAND, STEP};
use crate::maps::{self, Map};

/// A solid in decimetres, for a message.
fn dm(s: &Solid) -> String {
    let t = M / 10;
    let z = M / 20;
    format!(
        "({}, {}, {}, {}) z {}..{} look {}",
        s.x0 / t,
        s.y0 / t,
        s.x1 / t,
        s.y1 / t,
        s.z0 / z,
        s.z1 / z,
        s.look
    )
}

/// Whether `[a0, a1]` and `[b0, b1]` share more than a line.
fn over(a0: i32, a1: i32, b0: i32, b1: i32) -> bool {
    a0 < b1 && b0 < a1
}

/// What stands under or beside the end of `s` that lies from `lo` to `hi`
/// along its longer side: something whose top is its bottom under that
/// end, or that touches it there from the side as high as it is.
fn held_at(all: &[Solid], s: &Solid, along_x: bool, lo: i32, hi: i32) -> bool {
    all.iter().any(|o| {
        if o == s {
            return false;
        }
        let (ox0, ox1, oy0, oy1) = if along_x {
            (o.x0.max(lo), o.x1.min(hi), o.y0, o.y1)
        } else {
            (o.x0, o.x1, o.y0.max(lo), o.y1.min(hi))
        };
        let (sx0, sx1, sy0, sy1) = if along_x {
            (lo, hi, s.y0, s.y1)
        } else {
            (s.x0, s.x1, lo, hi)
        };
        // Under it, or it goes into it: something that reaches up to its
        // bottom at least, under that end.
        let under = o.z0 < s.z1
            && o.z1 >= s.z0
            && ox0 < ox1
            && oy0 < oy1
            && over(sx0, sx1, ox0, ox1)
            && over(sy0, sy1, oy0, oy1);
        // Beside it, along that end: a face against one of its faces, as
        // high as it is (a balcony on a wall, a lintel between two).
        let tall = over(s.z0, s.z1, o.z0, o.z1);
        let touch_x = (o.x1 == s.x0 || o.x0 == s.x1) && over(sy0, sy1, o.y0, o.y1);
        let touch_y = (o.y1 == s.y0 || o.y0 == s.y1) && over(sx0, sx1, o.x0, o.x1);
        let beside = tall && (touch_x || touch_y);
        under || beside
    })
}

/// What among `all` hangs in the air: each solid off the ground is held
/// within a metre of both ends of its longer side, by what is under it
/// there or beside it.
fn floating_in(all: &[Solid]) -> Vec<String> {
    let mut out = Vec::new();
    for s in all {
        if s.z0 <= 0 {
            continue;
        }
        let along_x = s.x1 - s.x0 >= s.y1 - s.y0;
        let (a0, a1) = if along_x { (s.x0, s.x1) } else { (s.y0, s.y1) };
        // Each end: a metre of it, or all of it if it is shorter. Nothing
        // sticks out more than about a metre past what holds it.
        let end = (a1 - a0).min(M);
        let ends = [(a0, a0 + end), (a1 - end, a1)];
        if !ends
            .iter()
            .all(|&(lo, hi)| held_at(all, s, along_x, lo, hi))
        {
            out.push(dm(s));
        }
    }
    out
}

/// What on `map` hangs in the air.
fn floating(map: &Map) -> Vec<String> {
    let all: Vec<Solid> = map.ground().all().collect();
    floating_in(&all)
}

/// Nothing on any map hangs in the air: a beam, a roof, a lintel, a pipe
/// or a box on another is held at both ends.
#[test]
fn nothing_on_a_map_hangs_in_the_air() {
    let mut bad = Vec::new();
    for map in maps::MAPS.iter() {
        for s in floating(map) {
            bad.push(format!("{}: {s}", map.name));
        }
    }
    assert!(bad.is_empty(), "hanging in the air:\n{}", bad.join("\n"));
}

/// The narrowest a way between two things may be that a player can
/// see: a passage is at least this wide, or closed. (A figure is 0.8 m
/// across; the gaps between the wagons on the goods yard, the narrowest
/// way anywhere that was meant, are 1.5 m.)
pub const NARROWEST: i32 = 15 * M / 10;
/// Things nearer than this are as one: the seam between two is no way.
const SEAM: i32 = M / 20;
/// What a jump gets a figure up onto (a crate climbs a container): a way
/// between two such things is no way at all, as a figure goes over them.
const LOW: i32 = 125 * M / 100;

/// Whether `s` is in a player's way: it stands from below a step to above
/// where a head is, or it is a step too high to walk onto.
fn in_the_way(s: &Solid) -> bool {
    s.z0 < STAND && s.z1 > STEP
}

/// The gap from `[a0, a1]` to `[b0, b1]` and where it is: 0 and where
/// they overlap if they do.
fn apart(a0: i32, a1: i32, b0: i32, b1: i32) -> (i32, i32, i32) {
    if a1 <= b0 {
        (b0 - a1, a1, b0)
    } else if b1 <= a0 {
        (a0 - b1, b1, a0)
    } else {
        (0, a0.max(b0), a1.min(b1))
    }
}

/// The narrow ways among `all`, on a floor `hx` by `hy` from its middle:
/// between two things in a player's way, as high at once, that are
/// further apart than a seam and nearer than [`NARROWEST`] (a figure is a
/// square, so two corners are as far apart as the more of their two
/// gaps), with nothing else in the gap; and between such a thing and the
/// edge of the floor.
fn narrow_in(all: &[Solid], hx: i32, hy: i32) -> Vec<String> {
    let all: Vec<Solid> = all.iter().copied().filter(in_the_way).collect();
    let mut out = Vec::new();
    let gap_ok = |g: i32| g <= SEAM || g >= NARROWEST;
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            // The height the two share where a figure is.
            let band = (a.z0.max(b.z0).max(0), a.z1.min(b.z1).min(STAND));
            if band.0 >= band.1 {
                continue;
            }
            if a.z0 == 0 && a.z1 <= LOW && b.z0 == 0 && b.z1 <= LOW {
                continue;
            }
            let (gx, x0, x1) = apart(a.x0, a.x1, b.x0, b.x1);
            let (gy, y0, y1) = apart(a.y0, a.y1, b.y0, b.y1);
            let g = gx.max(gy);
            if gap_ok(g) {
                continue;
            }
            // Something else in the gap, at the height the two share:
            // steps of a stair, say, or a box set in it. Then it is no
            // clean way, and no slit either. (What both stand on, as a
            // wagon under two containers, is not in it: granskning 0055,
            // fynd 4.)
            let filled = all.iter().any(|o| {
                o != a
                    && o != b
                    && over(o.z0, o.z1, band.0, band.1)
                    && (o.x0 < x1 && x0 < o.x1 || x0 == x1 && o.x0 <= x0 && x0 <= o.x1)
                    && (o.y0 < y1 && y0 < o.y1 || y0 == y1 && o.y0 <= y0 && y0 <= o.y1)
            });
            if !filled {
                out.push(format!("{} | {} ({} cm)", dm(a), dm(b), g * 100 / M));
            }
        }
        // And the edge of the floor, which a wall stands behind.
        for g in [a.x0 + hx, hx - a.x1, a.y0 + hy, hy - a.y1] {
            if g > 0 && !gap_ok(g) {
                out.push(format!("{} | the edge ({} cm)", dm(a), g * 100 / M));
            }
        }
    }
    out
}

/// The narrow ways on `map`.
fn narrow(map: &Map) -> Vec<String> {
    let all: Vec<Solid> = map.ground().all().collect();
    narrow_in(&all, map.hx, map.hy)
}

/// No way on a map that a player sees is too narrow to go through: two
/// things in the way stand together, or [`NARROWEST`] apart at least, and
/// so does a thing and the edge of the floor.
#[test]
fn no_way_is_too_narrow_to_go_through() {
    const { assert!(NARROWEST > 2 * FIGURE + M / 2) };
    let mut bad = Vec::new();
    for map in maps::MAPS.iter() {
        for s in narrow(map) {
            bad.push(format!("{}: {s}", map.name));
        }
    }
    assert!(bad.is_empty(), "too narrow:\n{}", bad.join("\n"));
}

/// A box in decimetres across and twentieths of a metre up, as the maps
/// are written.
fn bx(x0: i32, y0: i32, x1: i32, y1: i32, z0: i32, z1: i32) -> Solid {
    let (t, z) = (M / 10, M / 20);
    Solid {
        x0: x0 * t,
        y0: y0 * t,
        x1: x1 * t,
        y1: y1 * t,
        z0: z0 * z,
        z1: z1 * z,
        look: 0,
    }
}

/// The two tests above find what they are for: the beam over the tracks
/// as it was, on one mast that did not stand under it; a lintel 20 cm
/// over the lower of its two walls; a lamp's arm two metres long; and
/// not a beam on a mast at each end, a lintel on both its walls, a roof
/// on its walls, a balcony on a wall, or an arm a metre long.
#[test]
fn the_tests_of_the_maps_find_what_hangs_and_what_is_narrow() {
    let beam = [
        bx(-180, 200, -176, 204, 0, 100),
        bx(-160, 200, -30, 204, 100, 104),
    ];
    assert_eq!(floating_in(&beam).len(), 1);
    let gantry = [
        bx(-160, 216, -156, 220, 0, 100),
        bx(-15, 216, -11, 220, 0, 100),
        bx(-160, 216, -11, 220, 100, 104),
    ];
    assert!(floating_in(&gantry).is_empty());
    let lintel = |z0| {
        [
            bx(-180, -240, -170, -140, 0, 84),
            bx(-180, -100, -170, -20, 0, 80),
            bx(-182, -142, -168, -98, z0, 94),
        ]
    };
    assert_eq!(floating_in(&lintel(84)).len(), 1);
    assert!(floating_in(&lintel(80)).is_empty());
    let lamp = |end| {
        [
            bx(-280, 60, -276, 64, 0, 100),
            bx(-280, 60, end, 64, 96, 100),
        ]
    };
    assert_eq!(floating_in(&lamp(-260)).len(), 1);
    assert!(floating_in(&lamp(-268)).is_empty());
    let house = [
        bx(-102, -62, -96, 62, 0, 92),
        bx(-6, -62, 0, 62, 0, 92),
        bx(-102, -62, 0, 62, 92, 98),
        bx(-102, 70, -40, 76, 0, 92),
        bx(-90, 76, -60, 90, 60, 62),
    ];
    assert!(floating_in(&house).is_empty(), "{:?}", floating_in(&house));

    // A wagon half a metre off the signal box's stair; a crate 40 cm off
    // a wall; two walls whose corners are a metre apart. And not a gap
    // of a metre and a half, two crates near each other (a jump goes
    // over both), a crate set against a wall, or a gap that a third
    // thing fills.
    let far = 1000 * M;
    let wagon = |x0| {
        [
            bx(x0, -200, x0 + 25, -60, 0, 12),
            bx(-30, -200, -15, -140, 0, 60),
        ]
    };
    assert_eq!(narrow_in(&wagon(-60), far, far).len(), 1);
    assert!(narrow_in(&wagon(-55), far, far).is_empty());
    assert!(narrow_in(&wagon(-70), far, far).is_empty());
    let crate_by = |y0| {
        [
            bx(-300, -220, 0, -200, 0, 80),
            bx(-176, y0, -164, y0 + 12, 0, 24),
        ]
    };
    assert_eq!(narrow_in(&crate_by(-196), far, far).len(), 1);
    assert!(narrow_in(&crate_by(-200), far, far).is_empty());
    let corners = |x0| {
        [
            bx(-236, 54, -230, 76, 0, 80),
            bx(x0, 76, x0 + 6, 120, 0, 80),
        ]
    };
    assert_eq!(narrow_in(&corners(-252), far, far).len(), 1);
    assert!(narrow_in(&corners(-257), far, far).is_empty());
    let crates = [
        bx(-176, -196, -164, -184, 0, 24),
        bx(-160, -196, -148, -184, 0, 14),
    ];
    assert!(narrow_in(&crates, far, far).is_empty());
    let filled = [
        bx(-60, 0, -40, 40, 0, 60),
        bx(-30, 0, -10, 40, 0, 60),
        bx(-40, 10, -30, 30, 0, 30),
    ];
    assert!(narrow_in(&filled, far, far).is_empty());
    // Two containers on wagons coupled together: the wagons under them
    // do not fill the slit between them.
    let coupled = [
        bx(-150, -80, -125, 56, 0, 12),
        bx(-150, -75, -125, 52, 12, 62),
        bx(-150, 56, -125, 190, 0, 12),
        bx(-150, 56, -125, 185, 12, 62),
    ];
    assert_eq!(narrow_in(&coupled, far, far).len(), 1);
    // And the edge of the floor, which a wall stands behind.
    let by_edge = [bx(-279, 60, -275, 64, 0, 100)];
    assert_eq!(narrow_in(&by_edge, 280 * M / 10, far).len(), 1);
}
