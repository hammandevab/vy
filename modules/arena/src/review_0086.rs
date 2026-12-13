//! Granskning 0086 (PR #40, granatkastare): Arena 18's grenade launcher
//! as the page draws and holds it (`arms::weapon`, `arms::fore`).
//!
//! Written by the reviewer of PR 40, who did not write the code. A test
//! marked `#[ignore = "granskning 0086, fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0086-granatkastaren.md`;
//! the others held on it, and hold what the review found to be right.

use crate::arms::{self, Piece};
use alloc::vec::Vec;
use arena_rules::weapons;

/// How far `p` is from the nearest of `pieces`, in metres: 0 inside one.
fn off(pieces: &[Piece], p: [f32; 3]) -> f32 {
    let mut best = f32::MAX;
    for piece in pieces {
        let d = match *piece {
            Piece::Block { c, s, tilt, .. } => {
                // Into the block's own frame: its z raised by `tilt`.
                let (sn, cs) = (libm::sinf(tilt), libm::cosf(tilt));
                let (dx, dy, dz) = (p[0] - c[0], p[1] - c[1], p[2] - c[2]);
                let lz = dz * cs + dy * sn;
                let ly = -dz * sn + dy * cs;
                let out = [
                    (dx.abs() - s[0] / 2.0).max(0.0),
                    (ly.abs() - s[1] / 2.0).max(0.0),
                    (lz.abs() - s[2] / 2.0).max(0.0),
                ];
                libm::sqrtf(out[0] * out[0] + out[1] * out[1] + out[2] * out[2])
            }
            Piece::Bar {
                x, y, z0, z1, r, ..
            } => {
                let round = (libm::sqrtf((p[0] - x).powi(2) + (p[1] - y).powi(2)) - r).max(0.0);
                let along = (z0.min(z1) - p[2]).max(p[2] - z0.max(z1)).max(0.0);
                libm::sqrtf(round * round + along * along)
            }
        };
        best = best.min(d);
    }
    best
}

/// Finding 5. The other hand of a long weapon is closed round a fore-end
/// that runs along the barrel (`three::grips`: what it holds runs towards
/// its thumb, forwards). The launcher has no such fore-end where its hand
/// is (`arms::fore`): it has a grip that stands down under the barrel, 3,4
/// cm deep. So the hand closes round air in front of and behind that grip,
/// and the grip goes through its fingers. Every other long weapon has
/// something along the fist, the width of a palm.
#[test]
fn review_0086_the_other_hand_closes_round_the_launcher_s_fore_end() {
    let long = (1..weapons::WEAPONS.len() as u8).filter(|&w| {
        !matches!(
            w,
            weapons::PISTOL | weapons::HEAVY_PISTOL | weapons::REVOLVER
        )
    });
    let mut bad = Vec::new();
    for wid in long {
        let pieces = arms::weapon(wid);
        let f = arms::fore(wid);
        // Along the fist: four centimetres either way of its middle.
        let worst = (-4..=4)
            .map(|k| off(&pieces, [f[0], f[1], f[2] + k as f32 / 100.0]))
            .fold(0.0f32, f32::max);
        if worst > 0.006 {
            bad.push((wid, worst));
        }
    }
    assert!(
        bad.is_empty(),
        "weapons whose fist is round air (weapon, metres off): {bad:?}"
    );
}
