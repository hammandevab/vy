//! Granskning 0082 (PR #35, Arena 17): figures on ramps, drawn on the
//! slope (`client::drawn_z`), against where the rules stand them.
//!
//! Written by the reviewer of PR 35, who did not write the code. Every
//! test here was green on the branch as reviewed and showed finding 1 of
//! `docs/reviews/0082-arena-17.md`; since the finding was mended
//! (`shot::shown`), each holds the mend, and says what it showed.

use crate::client::drawn_z;
use arena_rules::geo::{Body, FIGURE, M, STAND};
use arena_rules::maps::{look, MAPS};
use arena_rules::shot::{self, HEAD_R};

extern crate std;
use std::println;

/// Along the middle of every ramp of every map, a figure standing still
/// is drawn, and its eye is put, lower than the rules stand it: by up to
/// 0.325 m, and by more than a head's radius over much of each step.
/// As reviewed the rules shot from where they stand it, along the way the
/// player looks from the drawn eye (`State::fire`), so the shot went that
/// much over the cross, and a figure on a ramp was hit that much over
/// where it is drawn. Mended: the rules see, shoot from and hit a figure
/// as it is shown (`shot::shown`), where the page draws it: the eye, the
/// head and the chest. In the air the figure is where the rules have it
/// (the page lets it come up to that in a few frames, `Client::place`).
#[test]
fn review_0082_on_a_ramp_a_figure_is_seen_and_hit_where_it_is_drawn() {
    let (mut samples, mut over_head, mut most) = (0u32, 0u32, 0i32);
    for map in MAPS.iter() {
        let ground = map.ground();
        for s in map.solids.iter() {
            let Some(way) = look::ramp(s.look) else {
                continue;
            };
            let along_x = way / 2 == 0;
            let (a0, a1) = if along_x { (s.x0, s.x1) } else { (s.y0, s.y1) };
            let mid = if along_x {
                (s.y0 + s.y1) / 2
            } else {
                (s.x0 + s.x1) / 2
            };
            let mut a = a0;
            while a < a1 {
                let p = if along_x { (a, mid) } else { (mid, a) };
                let b = ground.stand(p, s.z1 + look::RAMP_RISE);
                assert!(ground.fits(p, b.z, STAND), "{}: {p:?}", map.name);
                let z = drawn_z(&map.ground(), &b);
                assert!(z <= b.z);
                // The eye it shoots from and the head it is hit in are
                // where it is drawn.
                let seen = shot::shown(&ground, &b);
                assert_eq!(seen.z, z);
                assert_eq!(shot::eye_of(&seen).2, i64::from(z) + shot::EYE);
                assert_eq!(shot::head_of(&seen).2, i64::from(z) + shot::UP.head);
                let gap = b.z - z;
                most = most.max(gap);
                samples += 1;
                if i64::from(gap) > HEAD_R {
                    over_head += 1;
                }
                // Off the ground, where the rules have it.
                let air = Body { air: true, ..b };
                assert_eq!(drawn_z(&map.ground(), &air), b.z);
                assert_eq!(shot::shown(&ground, &air), air);
                a += M / 100;
            }
        }
    }
    println!(
        "{samples} places on ramps: the rules' eye over the drawn one by up to {} cm, by more than a head's radius ({} cm) at {} %",
        most * 100 / M,
        HEAD_R * 100 / i64::from(M),
        over_head * 100 / samples
    );
    assert!(samples > 0);
    assert!(most >= 3 * M / 10, "up to {most}");
    assert!(over_head * 3 > samples, "{over_head} of {samples}");
}

/// On the canal's quay, along the wall of the slipway cut into it, a
/// figure stands on the quay (the rules: the highest of what is under any
/// of its square), with its middle over the slipway. As reviewed it was
/// drawn on the slope under its middle near the slipway's top, sinking by
/// up to 0.7 m, and on the quay again a few steps on: a jump of just under
/// 0.7 m from one centimetre to the next. Mended: a figure is drawn on a
/// slope only when it stands on one of the ramp's steps, and this one
/// stands on the quay all along, drawn there.
#[test]
fn review_0082_beside_the_slipway_a_figure_stays_on_the_quay() {
    let map = MAPS.iter().find(|m| m.name == "Kanalen").unwrap();
    let ground = map.ground();
    // The slipway on the first team's side: the steps rising to -x.
    let steps: std::vec::Vec<_> = map
        .solids
        .iter()
        .filter(|s| s.look == look::RAMP_NX && s.x1 < 0)
        .collect();
    assert_eq!(steps.len(), 10);
    let x0 = steps.iter().map(|s| s.x0).min().unwrap();
    let x1 = steps.iter().map(|s| s.x1).max().unwrap();
    let wall = steps.iter().map(|s| s.y1).max().unwrap();
    assert_eq!((x0, x1, wall), (-11 * M, -6 * M, -86 * M / 10));
    let quay = 5 * M / 2;
    // The middle 15 cm inside the wall: the square is over the quay too.
    let y = wall - 15 * M / 100;
    assert!(wall - y < FIGURE);
    let (mut lowest, mut jump, mut jump_at, mut was) = (quay, 0, 0, None::<i32>);
    let mut x = x0 + M / 100;
    while x < x1 {
        let b = ground.stand((x, y), quay);
        assert_eq!(b.z, quay, "{x}: the rules stand it on the quay");
        assert!(ground.fits((x, y), b.z, STAND));
        let z = drawn_z(&map.ground(), &b);
        lowest = lowest.min(z);
        if let Some(w) = was {
            if (z - w).abs() > jump {
                (jump, jump_at) = ((z - w).abs(), x);
            }
        }
        was = Some(z);
        x += M / 100;
    }
    assert_eq!(lowest, quay, "drawn {lowest} on a quay at {quay}");
    assert_eq!(jump, 0, "a jump of {jump} at {jump_at}");
}
