//! Granskning 0079 (PR #32, Arena 16): the knife and the grenade in the
//! fist, the knife's tricks moved into the hand, and the lights of ABI 1.5.
//!
//! Written by the reviewer of PR 32, who did not write the code. Every
//! test here is green on the branch as reviewed; where one shows a flaw it
//! says so, and `docs/reviews/0079-arena-16.md` names the finding. It is a
//! module of `three` (three lines there), so that it reaches how the hands
//! hold (`grips`) and the frame's lights (`After`).

use super::{
    blade_in_hand, chosen, grips, inspected, round_nade, trick, Eye, Grip, Three, Trick, BLADE_AT,
    MOST_LIGHTS,
};
use crate::math::{at, dot, len, mul, scale, shift, sub, turn_x, turn_y, turned, unit, M34, V3};
use crate::rig;
use arena_rules::weapons::{self, blade};
use vy_sdk::m3::Light;

/// The knife's fist as `Three::held` places it at rest (no bob, no kick,
/// the weapon raised, the eye at the origin looking along +z).
fn rest() -> M34 {
    let (right, down, ahead) = BLADE_AT;
    mul(
        &shift([right, down, ahead]),
        &mul(&turn_x(0.0), &turn_y(-0.04)),
    )
}

/// The right arm as `Three::held` lays it to `grip` in `frame`: the gap
/// between the forearm's end and the wrist, how far the hand turns from
/// the forearm (degrees), the forearm's frame (its origin the elbow) and
/// the wrist.
fn right_arm(frame: &M34, grip: Grip) -> (f32, f32, M34, V3) {
    let shoulder = [0.22, -0.3, -0.06];
    let pole = [0.8, -1.0, -0.2];
    let (wrist, how) = grip;
    let wrist = at(frame, wrist);
    let (_, fore) = rig::arm(shoulder, wrist, pole, [0.0, 0.0, 1.0]);
    let (to_knuckles, _) = how.expect("a closed hand");
    let end = at(&fore, [0.0, -rig::FORE, 0.0]);
    let along = unit(turned(&fore, [0.0, -1.0, 0.0]), [0.0, -1.0, 0.0]);
    let d = unit(turned(frame, to_knuckles), [0.0, -1.0, 0.0]);
    let bend = libm::acosf(dot(along, d).clamp(-1.0, 1.0)).to_degrees();
    (len(sub(end, wrist)), bend, fore, wrist)
}

/// Points along knife `make`'s blade, in the knife's frame: the middle and
/// both ends of every piece in front of the guard.
fn blade_points(make: u8) -> Vec<V3> {
    let pieces = if make == 7 {
        crate::arms::butterfly(true)
    } else {
        crate::arms::knife(make)
    };
    let mut out = Vec::new();
    for p in pieces {
        if let crate::arms::Piece::Block { c, s, tilt, .. } = p {
            if c[2] > 0.065 {
                let d = [0.0, libm::sinf(tilt), libm::cosf(tilt)];
                out.push(c);
                out.push(sub(c, scale(d, s[2] / 2.0)));
                out.push(add3(c, scale(d, s[2] / 2.0)));
            }
        }
    }
    assert!(!out.is_empty(), "{make}");
    out
}

fn add3(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Each knife's every trick, chained or not, at every hundredth of its
/// time, and the grenade in the fist drawn back from not at all to the
/// hardest throw: the right hand stays on its arm (the forearm reaches to
/// within 15 mm of the wrist, as granskning 0075 asked of the guns), and
/// the wrist turns no more than a wrist can. Granskning 0075's own test
/// tries the knife only at rest and only the first make.
#[test]
fn review_0079_the_hand_stays_on_its_arm_through_every_trick() {
    let mut worst_gap = 0.0f32;
    let mut worst_bend = 0.0f32;
    for make in 0..blade::KINDS as u8 {
        let [none, grip] = grips(weapons::KNIFE, make);
        assert!(none.is_none());
        let grip = grip.expect("a hand round the handle");
        for k in 0..3u8 {
            for chained in [false, true] {
                for step in 0..=100 {
                    let t = step as f32 / 100.0;
                    let l = inspected(trick(weapons::KNIFE, make, k), t, chained);
                    let frame = mul(&mul(&rest(), &l.hand), &blade_in_hand());
                    let (gap, bend, _, _) = right_arm(&frame, grip);
                    assert!(
                        gap < 0.015,
                        "make {make}, trick {k}, t {t}, chained {chained}: {gap} m"
                    );
                    worst_gap = worst_gap.max(gap);
                    worst_bend = worst_bend.max(bend);
                }
            }
        }
    }
    // The grenade, held back from 0 to 1 (`Client::charge`).
    let mut nade_bend = 0.0f32;
    for step in 0..=100 {
        let back = step as f32 / 100.0;
        let frame = mul(
            &rest(),
            &mul(
                &shift([0.02 * back, -0.06 + 0.05 * back, -0.12 * back]),
                &turn_x(-0.5 * back),
            ),
        );
        let (gap, bend, _, _) = right_arm(&frame, round_nade());
        assert!(gap < 0.015, "back {back}: {gap} m");
        nade_bend = nade_bend.max(bend);
    }
    std::println!(
        "knives: gap at most {:.1} mm, bend at most {worst_bend:.1} deg; grenade: bend at most {nade_bend:.1} deg",
        worst_gap * 1000.0
    );
    // At rest the knife's hand turns 70 degrees from the forearm, and a
    // long gun's trigger hand up to 77 (granskning 0075). The most is in
    // the Show of the hunting knife, the bayonet and the machete, at the
    // right side (t 0.62): 104 degrees, a wrist bent hard, but in the
    // pictures it reads as a turned fist (granskning 0079, smått).
    assert!((100.0..106.0).contains(&worst_bend), "{worst_bend}");
    assert!(nade_bend < 50.0, "{nade_bend}");
}

/// The curved knife's ring trick: while it spins, the ring at the handle's
/// end is in the middle of the fist, as the notes say, and the knife is
/// back where it began by the end.
#[test]
fn review_0079_the_ring_is_in_the_fist_while_the_knife_spins() {
    for k in 0..2u8 {
        let tr = trick(weapons::KNIFE, 3, k);
        assert!(matches!(tr, Trick::Ring(_)), "{tr:?}");
        for step in 15..=79 {
            let t = step as f32 / 100.0;
            let l = inspected(tr, t, false);
            let ring = at(&l.in_hand, crate::arms::RING);
            assert!(len(ring) < 1e-4, "t {t}: {ring:?}");
        }
        let end = inspected(tr, 0.9, false).in_hand;
        let id: M34 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        assert!(end.iter().zip(id).all(|(a, b)| (a - b).abs() < 1e-3));
    }
}

/// How deep into the right sleeve each knife's blade goes during each of
/// its tricks, and how near the eye it comes. The sleeve is a tube about
/// the forearm's axis, 50 mm about it at the elbow and 38 mm at the wrist
/// (`models`, `part::FOREARM`); only what lies along the forearm, between
/// elbow and wrist, is counted, not the hand.
fn sleeve_and_eye(make: u8, tr: Trick) -> (f32, f32) {
    let points = blade_points(make);
    let grip = grips(weapons::KNIFE, make)[1].expect("a hand");
    let (mut deep, mut eye) = (f32::MIN, f32::MAX);
    for step in 0..=200 {
        let t = step as f32 / 200.0;
        let l = inspected(tr, t, false);
        let frame = mul(&mul(&rest(), &l.hand), &blade_in_hand());
        let (_, _, fore, wrist) = right_arm(&frame, grip);
        let elbow = at(&fore, [0.0; 3]);
        let mut drawn = mul(&frame, &l.in_hand);
        if make == 7 {
            let p = crate::arms::PIVOT;
            drawn = mul(
                &drawn,
                &mul(
                    &shift(p),
                    &mul(&turn_x(l.fold), &shift([-p[0], -p[1], -p[2]])),
                ),
            );
        }
        let ab = sub(wrist, elbow);
        for &p in &points {
            let w = at(&drawn, p);
            eye = eye.min(len(w));
            let k = dot(sub(w, elbow), ab) / dot(ab, ab);
            if (0.0..=1.0).contains(&k) {
                let r = 0.05 - 0.012 * k;
                let off = len(sub(w, add3(elbow, scale(ab, k))));
                deep = deep.max(r - off);
            }
        }
    }
    (deep, eye)
}

/// Granskning 0079's finding on the tricks: in some, the blade went into
/// the sleeve. The curved knife turned over to the blade down (its third
/// trick, `Flick`) had its bent blade 31 mm into the sleeve for about a
/// quarter of the trick (0.32 to 0.55, some 0.6 s); a knife tossed end
/// over end (`Toss`) pointed its blade back into the wrist's end of the
/// sleeve at the top of the throw, 17 mm; the butterfly knife's blade,
/// folded back past the handles' end mid-flip (`Flip`), 19 mm. The ring
/// (`Ring`) grazed it (2 mm). Rättat (byggagenten): the flick turns the
/// blade forward and down, the toss throws higher and turns the other
/// way, and the butterfly's handles slide out of the fist while it is
/// flipped; no blade goes more than a few millimetres into the sleeve,
/// the butterfly's for a moment as it swings past the cuff.
#[test]
fn review_0079_no_trick_puts_the_blade_into_the_sleeve() {
    let mut worst = Vec::new();
    for make in 0..blade::KINDS as u8 {
        for k in 0..3u8 {
            let tr = trick(weapons::KNIFE, make, k);
            let (deep, eye) = sleeve_and_eye(make, tr);
            std::println!(
                "make {make} {tr:?}: {:.0} mm into the sleeve, {:.0} mm from the eye",
                deep * 1000.0,
                eye * 1000.0
            );
            if deep > 0.008 {
                worst.push((make, tr, deep));
            }
        }
    }
    assert!(worst.is_empty(), "{worst:?}");
}

/// Granskning 0079's finding on the budget: a light was kept for the
/// frame if it was within its reach and the far end of the view of the
/// eye, whichever way it was, and in SPEC-9.3.3 every light made every
/// lit polygon of the frame cost a quarter more, whatever it lit; six
/// muzzle flashes a hundred metres behind the player were all kept and
/// four drawn, doubling the cost of every lit polygon. Rättat
/// (byggagenten): a light costs only where it reaches (SPEC-9.3.3, PR 33),
/// and the page draws only the lights its frame can pay for out of what
/// the smoke leaves (`three::chosen`): none behind the eye, and with
/// nothing to pay none at all.
#[test]
fn review_0079_the_page_pays_for_its_lights() {
    let three = Three::new();
    // Looking along +z, in a window of 1280 x 800.
    let eye = Eye {
        at: [0.0, 1.6, 0.0],
        yaw: 0.0,
        pitch: 0.0,
        focal: 531.0,
        centre: [640.0, 400.0],
    };
    for k in 0..6 {
        let at = [k as f32, 1.5, -100.0];
        three.shine(at, [3.0, 2.2, 1.0], 4.0, eye.at);
    }
    let mut kept = three.after.borrow().lights.clone();
    assert_eq!(kept.len(), 6);
    // Behind the eye they light nothing seen: none is drawn, however much
    // the frame has to pay with.
    assert!(chosen(&mut kept, Some(&eye), 1.0e9, 1.0e7).is_empty());
    assert_eq!(MOST_LIGHTS, 4);
    // One about the eye costs half of a quarter of the world's polygons.
    let about = |n: usize| {
        let l: Vec<(f32, Light)> = (0..n)
            .map(|k| {
                (
                    1.0,
                    Light {
                        at: [k as f32 * 0.1, 1.6, 1.0],
                        color: [3.0; 3],
                        reach: 5.0,
                    },
                )
            })
            .collect();
        l
    };
    let world = 1.0e7;
    assert_eq!(chosen(&mut about(3), Some(&eye), 0.0, world).len(), 0);
    assert_eq!(
        chosen(&mut about(3), Some(&eye), 0.125 * world, world).len(),
        1
    );
    assert_eq!(
        chosen(&mut about(3), Some(&eye), 0.26 * world, world).len(),
        2
    );
}
