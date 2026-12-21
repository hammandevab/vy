//! Däcket's own tests: the page builds its world and its figures, lays a
//! list the client takes (the mock refuses what the client would), bends
//! both figures every frame, throws its fire on time, and draws the same
//! frame for the same time.

use super::*;
use fight::Fire;
use vy_sdk::mock::{self, Op};

fn page(width: f32, height: f32) -> Page {
    mock::reset();
    Page::init(
        Window {
            width,
            height,
            scale: 1.0,
        },
        9,
    )
    .unwrap()
}

fn frame(p: &mut Page) -> std::vec::Vec<Op> {
    mock::with(|h| h.ops.clear());
    mock::run_frame(p, 16).unwrap();
    mock::with(|h| {
        assert!(h.refusals.is_empty(), "{:?}", h.refusals);
        h.ops.clone()
    })
}

/// The world in four frames, a figure read in each of the next two and
/// their eight parts uploaded in the next eight; from the fifteenth each frame
/// is a scene with its meshes, look, lights, shade, grade and the drawn
/// style, the two bodies bent, the glass, and the bars on top, in the
/// order the layer takes them (SPEC-D.4.2, SPEC-L.2.3, SPEC-L.6.1).
#[test]
fn the_page_lays_its_scene_in_order() {
    let mut p = page(1280.0, 800.0);
    for _ in 0..14 {
        let ops = frame(&mut p);
        assert!(!ops.iter().any(|o| matches!(o, Op::Scene(_))));
    }
    let ops = frame(&mut p);
    let at = |pred: &dyn Fn(&Op) -> bool| ops.iter().position(pred);
    let scene = at(&|o| matches!(o, Op::Scene(_))).unwrap();
    let look = at(&|o| matches!(o, Op::Look(_))).unwrap();
    let toon = at(&|o| matches!(o, Op::Toon(..))).unwrap();
    let bend = at(&|o| matches!(o, Op::Bend { .. })).unwrap();
    let glass = at(&|o| matches!(o, Op::Glass { .. })).unwrap();
    let begin = ops.iter().position(|o| matches!(o, Op::Begin)).unwrap();
    assert_eq!(scene, begin + 1, "the scene first");
    assert!(look < toon && toon < bend && bend < glass);
    let bends = ops.iter().filter(|o| matches!(o, Op::Bend { .. })).count();
    // The swordsman's body in two parts, the mage's in three; the sword's
    // three parts are meshes.
    assert_eq!(bends, 5);
    // 24 joints in each.
    for o in &ops {
        if let Op::Bend { args, .. } = o {
            assert_eq!(args.len(), 72 + 48 * 24);
        }
    }
    let meshes = ops.iter().filter(|o| matches!(o, Op::Mesh { .. })).count();
    assert!(meshes > 30, "{meshes}");
    let rects = ops.iter().filter(|o| matches!(o, Op::Rect { .. })).count();
    assert!(rects >= 5, "the bars");
    // The lanterns' halos are sparks, among the glass (SPEC-L.4.3).
    let sparks = at(&|o| matches!(o, Op::Sparks { .. })).unwrap();
    assert!(bend < sparks);
}

/// SPEC-L.4.1, SPEC-L.4.2: through a throw and a strike the fire's sparks,
/// its smoke, its streak and the sword's arc are `SPARKS` and `TRAIL`, the
/// sparks within one op's 16 384 and the trails' points within 256.
#[test]
fn the_fire_and_the_sword_are_sparks_and_trails() {
    let mut p = page(800.0, 600.0);
    let (mut most_sparks, mut trails, mut smoke) = (0usize, 0usize, false);
    for _ in 0..(14 + 2000 / 16) {
        let ops = frame(&mut p);
        for o in &ops {
            match o {
                Op::Sparks { args } => {
                    let n = (args.len() - 24) / 24;
                    most_sparks = most_sparks.max(n);
                    // Not adding its light: the smoke.
                    smoke |= args[20] == 0;
                }
                Op::Trail { args } => {
                    trails += 1;
                    assert!((2..=256).contains(&((args.len() - 20) / 20)));
                }
                _ => {}
            }
        }
    }
    assert!(most_sparks >= 100, "{most_sparks}");
    assert!(trails > 20, "{trails}");
    assert!(smoke);
}

/// The fire leaves the mage's hands when its clip lets go, flies for
/// three quarters of a second and bursts where the swordsman stands; and
/// the same time gives the same list, byte for byte.
#[test]
fn the_fire_flies_on_time_and_every_run_is_the_same() {
    let mut p = page(800.0, 600.0);
    for _ in 0..14 {
        frame(&mut p);
    }
    let fight = p.fight.as_ref().unwrap();
    assert!(fight.fires(0.5).is_empty());
    match fight.fires(0.9 + 0.3)[..] {
        [Fire::Flying { n: 0, u, .. }] => assert!((u - 0.4).abs() < 1e-4, "{u}"),
        ref other => panic!("{other:?}"),
    }
    match fight.fires(0.9 + 0.75 + 0.1)[..] {
        [Fire::Burst { n: 0, age, .. }] => assert!((age - 0.1).abs() < 1e-4),
        ref other => panic!("{other:?}"),
    }
    // The second throw, while the first has burst.
    let later = fight.fires(0.9 + fight::THROW + 0.05);
    assert_eq!(later.len(), 1, "{later:?}");
    let a = {
        let mut q = page(800.0, 600.0);
        (0..40).map(|_| frame(&mut q)).last().unwrap()
    };
    let b = {
        let mut q = page(800.0, 600.0);
        (0..40).map(|_| frame(&mut q)).last().unwrap()
    };
    assert_eq!(a, b);
}

/// Through two whole throws every frame is taken: the sparks, the arcs
/// and the bursts never lay what the client refuses, and the lights stay
/// at most 16.
#[test]
fn every_frame_of_two_throws_is_taken() {
    let mut p = page(1280.0, 800.0);
    for _ in 0..(14 + 5400 / 16) {
        let ops = frame(&mut p);
        let lights = ops.iter().filter(|o| matches!(o, Op::Light(_))).count();
        assert!(lights <= 16);
    }
}
