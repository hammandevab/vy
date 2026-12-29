//! Limbs on points alone and on the bear of an example page.

use super::*;

#[test]
fn a_limb_ends_where_it_is_asked_to() {
    let far = |a: V3, b: V3| {
        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    };
    let (hip, bones, ahead) = ([0.1, 0.8, 0.0], (0.38, 0.34), [0.0, 0.0, 1.0]);
    for to in [[0.1, 0.1, 0.1], [0.3, 0.2, -0.2], [0.1, 0.3, 0.3]] {
        let (knee, end) = bend(hip, bones, to, ahead);
        assert!(far(end, to) < 1e-5, "{to:?} {end:?}");
        assert!((far(hip, knee) - 0.38).abs() < 1e-5 && (far(knee, end) - 0.34).abs() < 1e-5);
    }
    // Too far, too near and with a pole along the limb: whole numbers all the same.
    for (to, pole) in [
        ([0.1, -3.0, 0.0], ahead),
        (hip, ahead),
        ([0.1, 0.2, 0.0], [0.0, 1.0, 0.0]),
    ] {
        let (knee, end) = bend(hip, bones, to, pole);
        assert!(knee.iter().chain(&end).all(|v| v.is_finite()));
        assert!((far(hip, knee) - 0.38).abs() < 1e-4 && (far(knee, end) - 0.34).abs() < 1e-3);
    }
}
