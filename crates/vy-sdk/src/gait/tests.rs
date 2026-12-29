//! Feet on bodies of numbers alone, and on the figures of an example page.

use super::*;

const DT: f32 = 1.0 / 60.0;

fn body() -> Posture {
    Posture {
        at: [0.0; 2],
        yaw: 0.0,
        goes: [0.0; 2],
        turns: 0.0,
        stands: true,
        ankles: [[0.1, 0.08, 0.0], [-0.1, 0.08, 0.0]],
        hips: [[0.09, 0.78, 0.0], [-0.09, 0.78, 0.0]],
        leg: 0.72,
    }
}

fn flat(_: V2) -> f32 {
    0.0
}

/// Where a foot is in the world.
fn there(b: &Posture, p: V3) -> V3 {
    let q = out_of([p[0], p[2]], b.yaw);
    [b.at[0] + q[0], p[1], b.at[1] + q[1]]
}

/// Runs `long` seconds and holds that a foot on the ground does not move and that both are never in the air.
/// Returns how many steps were taken.
fn holds(s: &mut Stance, b: &mut Posture, long: f32) -> u32 {
    let mut was: Option<[V3; 2]> = None;
    let mut steps = 0;
    for _ in 0..(long / DT) as u32 {
        b.at = [b.at[0] + b.goes[0] * DT, b.at[1] + b.goes[1] * DT];
        b.yaw += b.turns * DT;
        let p = s.step(b, &flat, DT);
        let now = p.ankles.map(|a| there(b, a));
        let bears = now.map(|p| p[1] < 0.081);
        assert!(bears[0] || bears[1], "both in the air");
        if let Some(was) = was {
            for k in 0..2 {
                if was[k][1] < 0.081 && bears[k] {
                    let slid = (now[k][0] - was[k][0]).hypot(now[k][2] - was[k][2]);
                    assert!(slid < 1.0e-3, "slid {slid}");
                }
                steps += u32::from(was[k][1] < 0.081 && !bears[k]);
            }
        }
        was = Some(now);
    }
    steps
}

#[test]
fn who_stands_stands_still() {
    let (mut s, mut b) = (Stance::default(), body());
    assert_eq!(holds(&mut s, &mut b, 2.0), 0);
    // The clip sways: the feet do not.
    let before = s.step(&b, &flat, DT).ankles[0];
    b.ankles[0][0] += 0.05;
    assert_eq!(s.step(&b, &flat, DT).ankles[0], before);
    assert!(s.rests());
}

#[test]
fn who_turns_or_shuffles_steps_and_never_slides() {
    for (goes, turns) in [
        ([0.0, 0.0], 1.6),
        ([0.0, 1.0], 0.0),
        ([0.6, -0.4], 0.5),
        ([-2.0, 0.0], 0.0),
    ] {
        let (mut s, mut b) = (Stance::default(), body());
        (b.goes, b.turns) = (goes, turns);
        let steps = holds(&mut s, &mut b, 3.0);
        assert!((4..=20).contains(&steps), "{goes:?} {turns}: {steps}");
        // It comes to rest with its feet under it.
        (b.goes, b.turns) = ([0.0; 2], 0.0);
        holds(&mut s, &mut b, 1.5);
        let p = s.step(&b, &flat, DT);
        for (a, w) in p.ankles.iter().zip(b.ankles) {
            assert!((a[0] - w[0]).hypot(a[2] - w[2]) < 0.121, "{a:?}");
        }
        assert!(s.rests());
    }
}

#[test]
fn the_feet_stand_on_the_stair_they_are_over() {
    // Up 0.2 to the left of the body.
    let stair = |p: V2| if p[0] > 0.0 { 0.2 } else { 0.0 };
    let mut b = body();
    b.at = [-0.05, 0.0];
    let p = Stance::default().step(&b, &stair, DT);
    assert!((p.ankles[0][1] - 0.28).abs() < 1e-5 && (p.ankles[1][1] - 0.08).abs() < 1e-5);
    // Down to the left: the hips go after, and the leg reaches.
    let hole = |p: V2| if p[0] > 0.0 { -0.2 } else { 0.0 };
    let p = Stance::default().step(&b, &hole, DT);
    let hip = b.hips[0][1] + p.hips[1];
    assert!(hip - p.ankles[0][1] <= 0.72, "{p:?}");
}

#[test]
fn it_goes_over_to_its_clip_without_a_leap() {
    let (mut s, mut b) = (Stance::default(), body());
    s.step(&b, &flat, DT);
    b.ankles[0][2] = 0.1;
    let stood = s.step(&b, &flat, DT).ankles[0];
    b.stands = false;
    let first = s.step(&b, &flat, DT).ankles[0];
    assert!((first[2] - stood[2]).abs() < 0.005, "{first:?} {stood:?}");
    for _ in 0..12 {
        s.step(&b, &flat, DT);
    }
    assert_eq!(s.step(&b, &flat, DT).ankles, b.ankles);
    // One that was in the air has nothing to go over from.
    s.forget();
    assert_eq!(s.step(&b, &flat, DT).ankles, b.ankles);
}

#[test]
fn the_round_goes_by_the_metres() {
    // A foot that bears goes back in the clip as far as the body goes on.
    let (round, mut s) = (1.3, Stride::default());
    let (mut at, mut worst) = (0.0f32, 0.0f32);
    let foot = |u: f32| 0.3 - u * round;
    let mut put = None;
    for i in 0..200 {
        // Unevenly, as one is moved by a room far off.
        let far = 0.01 + 0.01 * (i % 3) as f32;
        at += far;
        s.goes(far, round);
        if s.0 < 0.45 {
            let there = at + foot(s.0);
            worst = worst.max((there - *put.get_or_insert(there)).abs());
        } else {
            put = None;
        }
    }
    assert!(worst < 1.0e-4, "{worst}");
}

#[test]
fn two_steps_are_heard_in_a_round() {
    for frames in [7, 20, 61] {
        let (mut s, mut heard) = (Stride(0.9), [0; 2]);
        for _ in 0..10 * frames {
            let was = s.goes(1.0 / frames as f32, 1.0);
            if let Some(k) = s.fell(was, [0.02, 0.52]) {
                heard[k] += 1;
            }
        }
        assert_eq!(heard, [10, 10], "{frames}");
    }
    // One that is drawn back over a fall is not heard.
    let mut s = Stride(0.53);
    let was = s.goes(-0.03, 1.0);
    assert_eq!(s.fell(was, [0.02, 0.52]), None);
    let was = s.goes(0.0, 1.0);
    assert_eq!(s.fell(was, [0.02, 0.52]), None);
}

/// A figure of rods: hips a metre up, two legs of two bones and a foot each,
/// as an asset has it, with a clip in which each foot goes back along the
/// ground for half a round and forward over it for the other.
mod rods {
    use super::*;
    use crate::asset::{Asset, Clip, Pose, Trs};

    const NAMES: [&str; 8] = [
        "Root",
        "Hips",
        "LeftUpLeg",
        "LeftLeg",
        "LeftFoot",
        "RightUpLeg",
        "RightLeg",
        "RightFoot",
    ];

    pub fn figure() -> Asset<'static> {
        let at = |t: V3| Trs { t, ..Trs::REST };
        // The hips hang under a root that lies down and is a hundred times
        // as small, as many a program leaves it.
        let root = Trs {
            t: [0.0; 3],
            r: [
                -core::f32::consts::FRAC_1_SQRT_2,
                0.0,
                0.0,
                core::f32::consts::FRAC_1_SQRT_2,
            ],
            s: [0.01; 3],
        };
        let rests = [
            (None, root),
            (Some(0), at([0.0, 0.0, 90.0])),
            (Some(1), at([10.0, 0.0, 0.0])),
            (Some(2), at([0.0, -2.0, -42.0])),
            (Some(3), at([0.0, 2.0, -42.0])),
            (Some(1), at([-10.0, 0.0, 0.0])),
            (Some(5), at([0.0, -2.0, -42.0])),
            (Some(6), at([0.0, 2.0, -42.0])),
        ];
        let nodes = NAMES
            .iter()
            .zip(rests)
            .map(|(name, (parent, rest))| crate::asset::Node { name, parent, rest })
            .collect();
        Asset {
            images: Vec::new(),
            nodes,
            skins: Vec::new(),
            parts: Vec::new(),
            clips: Vec::new(),
        }
    }

    /// The pose of the walk `u` of a round on, `step` metres a foot goes
    /// back while it bears.
    pub fn walks(asset: &Asset<'_>, legs: &Legs, u: f32, step: f32) -> Pose {
        let mut pose = asset.rest();
        for (k, leg) in legs.legs.iter().enumerate() {
            let u = part(u + 0.5 * k as f32);
            let (z, y) = if u < 0.5 {
                (step * (0.5 - 2.0 * u), 0.0)
            } else {
                let v = 2.0 * u - 1.0;
                (step * (v - 0.5), 0.12 * math::sin(PI * v))
            };
            let x = if k == 0 { 0.1 } else { -0.1 };
            leg.reach(asset, &mut pose, [x, 0.12 + y, z], [0.0, 0.0, 1.0], 0.0);
        }
        pose
    }

    /// Keys of the walk as a clip.
    pub fn clip(asset: &Asset<'_>, legs: &Legs, long: f32, step: f32) -> Clip<'static> {
        let n = 240;
        let mut times = Vec::new();
        let mut turns: Vec<Vec<u8>> = std::vec![Vec::new(); 8];
        for k in 0..=n {
            let u = k as f32 / n as f32;
            times.extend((u * long).to_le_bytes());
            let pose = walks(asset, legs, u, step);
            for (t, l) in turns.iter_mut().zip(&pose.local) {
                t.extend(l.r.iter().flat_map(|v| v.to_le_bytes()));
            }
        }
        let times: &'static [u8] = times.leak();
        let channels = turns
            .into_iter()
            .enumerate()
            .map(|(node, v)| {
                let path = crate::asset::Path::Rotation;
                crate::asset::Channel::of(node as u16, path, times, v.leak())
            })
            .collect();
        Clip {
            name: "Walk",
            duration: long,
            channels,
        }
    }
}

#[test]
fn a_walk_is_measured_to_within_a_hundredth() {
    let mut asset = rods::figure();
    let legs = Legs::usual(&asset).unwrap();
    for (long, step) in [(1.0, 0.6), (1.25, 0.45)] {
        asset.clips = std::vec![rods::clip(&asset, &legs, long, step)];
        let m = measure(&asset, "Walk", &legs).unwrap();
        // Both feet go back `step` a round, one after the other.
        assert!((m.round - 2.0 * step).abs() < 0.01 * 2.0 * step, "{m:?}");
        assert!((m.long - long).abs() < 1.0e-5 && m.slips < 0.1, "{m:?}");
        // The left comes down as the round begins, the right halfway.
        let near = |a: f32, b: f32| (part(a - b + 0.5) - 0.5).abs() < 0.05;
        assert!(near(m.falls[0], 0.0) && near(m.falls[1], 0.5), "{m:?}");
        assert!((m.sole[0] - 0.12).abs() < 0.002 && (m.sole[1] - 0.24).abs() < 0.005);
    }
    // One that treads on the spot goes nowhere, and no clip is none.
    asset.clips = std::vec![rods::clip(&asset, &legs, 1.0, 0.0)];
    assert!(measure(&asset, "Walk", &legs).unwrap().round < 1.0e-3);
    assert_eq!(measure(&asset, "Run", &legs), None);
}

/// Where the feet of a posed figure are in the world.
fn soles(asset: &Asset<'_>, legs: &Legs, pose: &Pose, on: &On, up: f32) -> [V3; 2] {
    legs.legs.map(|l| {
        let p = l.points(asset, pose)[2];
        let q = out_of([p[0], p[2]], on.yaw);
        [on.at[0] + q[0], p[1] + up, on.at[1] + q[1]]
    })
}

/// A figure with a skeleton turns, shuffles and stands on a stair: a foot
/// that bears stays where it is, and is on the ground there.
#[test]
fn a_figure_stands_on_its_own_feet() {
    let asset = rods::figure();
    let legs = Legs::usual(&asset).unwrap();
    let stair = |p: V2| if p[1] > 0.3 { 0.2 } else { 0.0 };
    let mut feet = Feet::new(legs);
    let mut on = On {
        stands: true,
        ..On::default()
    };
    let mut was: Option<[V3; 2]> = None;
    let mut held = 0;
    for k in 0..600 {
        (on.goes, on.turns) = match k {
            0..200 => ([0.0, 0.0], 1.2),
            200..400 => ([0.3, 0.25], 0.0),
            _ => ([0.0; 2], 0.0),
        };
        on.at = [on.at[0] + on.goes[0] * DT, on.at[1] + on.goes[1] * DT];
        on.yaw += on.turns * DT;
        let mut pose = asset.rest();
        feet.stand(&asset, &mut pose, &on, &stair, DT);
        let now = soles(&asset, &legs, &pose, &on, stair(on.at));
        if let Some(was) = was {
            for (a, b) in was.iter().zip(&now) {
                let low = |p: &V3| p[1] - 0.06 - stair([p[0], p[2]]) < 0.004;
                if low(a) && low(b) {
                    held += 1;
                    let slid = math::sqrt((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2));
                    assert!(slid < 0.004, "slid {slid} at {k}");
                }
                assert!(
                    b[1] - 0.06 > stair([b[0], b[2]]) - 0.02,
                    "sunk at {k}: {b:?}"
                );
            }
        }
        was = Some(now);
    }
    assert!(held > 600 && feet.rests(), "{held}");
}
