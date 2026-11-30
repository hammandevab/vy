//! Tests of the page, on the SDK's mock host.

use super::*;
use body::{Drawn, Face, M3, V3};
use vy_sdk::event::button;
use vy_sdk::mock;

fn page(w: f32, h: f32) -> Page {
    mock::reset();
    Page::init(
        Window {
            width: w,
            height: h,
            scale: 1.0,
        },
        0,
    )
    .unwrap()
}

fn frame(p: &mut Page, dt_ms: i32) -> u32 {
    let ops = mock::run_frame(p, dt_ms).unwrap();
    mock::with(|h| assert!(h.refusals.is_empty(), "{:?}", h.refusals));
    ops
}

fn key(p: &mut Page, code: i32, modifiers: Modifiers, repeat: bool) -> bool {
    p.event(Event::KeyDown {
        code,
        modifiers,
        repeat,
    })
}

fn press(p: &mut Page, code: i32) -> bool {
    key(p, code, Modifiers::default(), false)
}

fn click(p: &mut Page, r: Rect) -> bool {
    p.event(Event::PointerDown {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
        button: button::PRIMARY,
        modifiers: Modifiers::default(),
    })
}

fn focus(p: &mut Page, id: i32, keyboard: bool) -> bool {
    p.event(Event::Focus {
        node: NodeId(id),
        gained: true,
        keyboard,
    })
}

fn requests() -> u32 {
    mock::with(|h| h.frame_requests)
}

fn texts() -> Vec<String> {
    mock::with(|h| h.sem.iter().map(|n| n.text.clone()).collect())
}

fn ops() -> Vec<mock::Op> {
    mock::with(|h| h.frame_ops().to_vec())
}

/// The line at the bottom as the tree has it.
fn line() -> String {
    texts()
        .into_iter()
        .find(|t| t.starts_with("Nivå ") && t.contains(" av 6"))
        .expect("the line at the bottom")
}

/// The line at the bottom as it is drawn.
fn shown() -> String {
    ops()
        .into_iter()
        .rev()
        .find_map(|op| match op {
            mock::Op::Text { text, .. } if text.starts_with("Nivå ") => Some(text),
            _ => None,
        })
        .expect("a line is always drawn")
}

/// The corners of a path's commands: (type, x, y).
fn commands(bytes: &[u8]) -> Vec<(u8, f32, f32)> {
    bytes
        .chunks_exact(9)
        .map(|c| {
            let f = |at: usize| f32::from_le_bytes(c[at..at + 4].try_into().unwrap());
            (c[0], f(1), f(5))
        })
        .collect()
}

/// A corner of a part's mesh in the room.
fn placed(stand: &Stand, part: usize, corner: V3) -> V3 {
    let p = body::apply(&stand.turn[part], corner);
    let at = stand.at[part];
    [at[0] + p[0], at[1] + p[1], at[2] + p[2]]
}

fn stands(clock: u32) -> [Stand; DUMMIES] {
    core::array::from_fn(|who| Stand::of(&Pose::at(clock, who), who))
}

/// The page's own sine and square root are the real ones to five and six
/// places, at every angle a joint can have.
#[test]
fn the_sine_and_the_root_are_close() {
    for angle in (-2 * TURN..2 * TURN).step_by(37) {
        let real = (f64::from(angle) * core::f64::consts::TAU / f64::from(TURN)).sin();
        assert!((f64::from(body::sin(angle)) - real).abs() < 5e-6, "{angle}");
        let real = (f64::from(angle) * core::f64::consts::TAU / f64::from(TURN)).cos();
        assert!((f64::from(body::cos(angle)) - real).abs() < 5e-6, "{angle}");
    }
    for v in [1e-6f32, 0.01, 0.5, 1.0, 2.0, 77.7, 1e6] {
        let real = f64::from(v).sqrt();
        assert!((f64::from(body::sqrt(v)) - real).abs() < real * 1e-6, "{v}");
    }
    assert_eq!(body::sqrt(0.0), 0.0);
    assert_eq!(body::sqrt(-1.0), 0.0);
}

/// Every part's mesh at every level is a closed barrel: as many faces as
/// its sides times its rings, every edge shared by exactly two faces,
/// every face flat, its normal of length one and pointing out.
#[test]
fn a_part_is_a_closed_barrel() {
    for (sides, rings) in LEVELS {
        for bone in &BONES {
            let mesh = Mesh::barrel(bone, sides, rings);
            assert_eq!(mesh.faces.len(), sides * rings);
            assert_eq!(mesh.corners.len(), sides * (rings - 1) + 2);
            let mut edges = std::collections::BTreeMap::new();
            let half = bone.len / 2.0;
            let core = match bone.axis {
                body::Axis::Up => [0.0, half, 0.0],
                body::Axis::Down => [0.0, -half, 0.0],
                body::Axis::Fore => [0.0, 0.0, half],
            };
            for face in &mesh.faces {
                let n = usize::from(face.n);
                assert!(n == 3 || n == 4);
                for i in 0..n {
                    let (a, b) = (face.corners[i], face.corners[(i + 1) % n]);
                    assert_ne!(a, b);
                    *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                }
                let len = body::dot(face.normal, face.normal);
                assert!((len - 1.0).abs() < 1e-4, "{len}");
                let out = [
                    face.middle[0] - core[0],
                    face.middle[1] - core[1],
                    face.middle[2] - core[2],
                ];
                assert!(body::dot(face.normal, out) > 0.0, "the normal points out");
                // Every corner is in the face's plane.
                for &c in &face.corners[..n] {
                    let p = mesh.corners[usize::from(c)];
                    let off = [
                        p[0] - face.middle[0],
                        p[1] - face.middle[1],
                        p[2] - face.middle[2],
                    ];
                    assert!(body::dot(face.normal, off).abs() < 1e-4, "a flat face");
                }
            }
            assert!(edges.values().all(|&n| n == 2), "{sides} x {rings}: closed");
        }
    }
}

/// The levels give a dummy 180, 360, 720, 960, 1 200 and 1 500 faces.
#[test]
fn the_levels_have_their_faces() {
    let all: Vec<u32> = (1..=LEVELS.len() as u8).map(faces).collect();
    assert_eq!(all, [180, 360, 720, 960, 1200, 1500]);
    for q in 1..=LEVELS.len() as u8 {
        let sum: usize = meshes(q).iter().map(|m| m.faces.len()).sum();
        assert_eq!(sum as u32, faces(q));
    }
    assert_eq!(faces(START), 960, "the page starts near a thousand");
}

/// The clock comes round where every move does, so the dummies never
/// jump.
#[test]
fn the_clock_comes_round_with_the_moves() {
    for period in [
        body::BOUNCE_MS,
        body::STEP_MS,
        body::JAB_MS,
        body::KICK_MS,
        SWAY_MS,
    ] {
        assert_eq!(CYCLE % period, 0, "{period}");
    }
    for who in 0..DUMMIES {
        assert_eq!(Pose::at(0, who), Pose::at(CYCLE, who));
        assert_eq!(Pose::at(1234, who), Pose::at(CYCLE + 1234, who));
    }
}

/// Through every move the dummies stand on the floor: nothing of them is
/// under it, the lead foot is on it, and each keeps to its own side with
/// its front towards the other.
#[test]
fn the_dummies_stand_on_the_floor() {
    let meshes = meshes(2);
    let (mut jabbed, mut kicked) = ([false; DUMMIES], [false; DUMMIES]);
    for clock in (0..2 * body::KICK_MS).step_by(20) {
        let stands = stands(clock);
        let (mut jabs, mut kicks) = (0, 0);
        for (who, stand) in stands.iter().enumerate() {
            let side = if who == 0 { -1.0 } else { 1.0 };
            let (mut lowest, mut lead) = (f32::MAX, f32::MAX);
            let mut reach = f32::MIN;
            for (part, mesh) in meshes.iter().enumerate() {
                for &corner in &mesh.corners {
                    let p = placed(stand, part, corner);
                    assert!(p.iter().all(|v| v.is_finite()));
                    lowest = lowest.min(p[1]);
                    if part == body::FOOT[0] {
                        lead = lead.min(p[1]);
                    }
                    // How far towards the other it reaches.
                    reach = reach.max(-side * p[0]);
                    assert!(p[1] < 2.0 && p[2].abs() < 1.0, "{p:?}");
                }
            }
            assert!(
                lowest > -0.03,
                "{who} at {clock}: {lowest} is under the floor"
            );
            assert!(
                (-0.03..0.05).contains(&lead),
                "{who} at {clock}: the lead foot at {lead}"
            );
            // Never past the other's hips.
            let other = stands[1 - who].at[body::HIPS][0];
            assert!(
                reach < side * -other + 0.05,
                "{who} at {clock}: reaches {reach}"
            );
            // The lead hand is far out in the jab, the rear foot high in
            // the kick.
            let hand = placed(stand, body::HAND[0], [0.0, -0.08, 0.0]);
            let jab = -side * hand[0] > -0.02;
            let foot = placed(stand, body::FOOT[1], [0.0, 0.0, 0.1]);
            let kick = foot[1] > 0.5;
            jabbed[who] |= jab;
            kicked[who] |= kick;
            jabs += u32::from(jab);
            kicks += u32::from(kick);
            // The hips' front is towards the other.
            let front = body::apply(&stand.turn[body::HIPS], [0.0, 0.0, 1.0]);
            assert!(-side * front[0] > 0.8, "{who} at {clock}: {front:?}");
        }
        // One strikes while the other stands.
        assert!(
            jabs <= 1 && kicks <= 1,
            "at {clock}: {jabs} jab, {kicks} kick"
        );
    }
    assert_eq!(
        (jabbed, kicked),
        ([true; 2], [true; 2]),
        "both jab and kick"
    );
}

/// The faces drawn are the ones turned towards the eye, counted here
/// from the room and not from the part's own space, and about half of
/// all; each is in the ordering table between its ends, and the order is
/// the furthest first with faces of one bucket in the order they came.
#[test]
fn what_faces_the_eye_is_drawn_the_furthest_first() {
    for q in [1u8, 3, 6] {
        let meshes = meshes(q);
        for clock in [0u32, 760, 1900, 3760, 9000] {
            for yaw in [0, 30 * DEG, -60 * DEG] {
                let view = View {
                    eye: body::eye(yaw),
                    focal: 800.0,
                    centre: (640.0, 430.0),
                };
                let stands = stands(clock);
                let mut projector = Projector::default();
                projector.begin();
                for stand in &stands {
                    projector.add(&meshes, stand, &view, |_| (200, 200, 200));
                }
                projector.sort();
                let count = projector.count();
                assert_eq!(count.faces, 2 * faces(q));
                let drawn: Vec<Drawn> = projector.drawn().copied().collect();
                assert_eq!(drawn.len() as u32, count.drawn);
                // The eye in the room, and each face's normal and middle
                // there.
                let back = |m: &M3, v: V3| -> V3 {
                    [
                        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
                        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
                        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
                    ]
                };
                let e = back(&view.eye, [0.0, 0.0, -body::DISTANCE]);
                let eye = [
                    body::TARGET[0] + e[0],
                    body::TARGET[1] + e[1],
                    body::TARGET[2] + e[2],
                ];
                let mut towards = 0;
                for stand in &stands {
                    for (part, mesh) in meshes.iter().enumerate() {
                        for face in &mesh.faces {
                            let Face { normal, middle, .. } = *face;
                            let n = body::apply(&stand.turn[part], normal);
                            let m = placed(stand, part, middle);
                            let to = [eye[0] - m[0], eye[1] - m[1], eye[2] - m[2]];
                            towards += u32::from(f64::from(body::dot(n, to)) > 0.0);
                        }
                    }
                }
                assert!(
                    towards.abs_diff(count.drawn) <= 2,
                    "{towards} face the eye, {} are drawn",
                    count.drawn
                );
                let share = count.drawn * 100 / count.faces;
                assert!((44..=54).contains(&share), "{share} % drawn");
                assert!(drawn.windows(2).all(|w| w[0].bucket <= w[1].bucket));
                // Every face has the light all have and none more than
                // full: three tenths of its colour to all of it, the
                // same in every channel of a grey.
                for d in &drawn {
                    let (r, g, b) = (d.rgb >> 16, d.rgb >> 8 & 0xFF, d.rgb & 0xFF);
                    assert!((60..=200).contains(&r) && r == g && g == b, "{:06x}", d.rgb);
                }
                assert!(
                    drawn.iter().any(|d| d.rgb & 0xFF > 150),
                    "a face in the light"
                );
                assert!(
                    drawn.iter().any(|d| d.rgb & 0xFF < 80),
                    "a face in the shade"
                );
                assert!(drawn
                    .iter()
                    .all(|d| (1..body::BUCKETS as u16 - 1).contains(&d.bucket)));
                // Nearer faces have higher buckets: the head of the
                // dummy nearer the eye's side is drawn after the floor's
                // far side would be. Every face's corners are points
                // the projector has.
                for d in &drawn {
                    let (at, n) = projector.outline(d);
                    assert_eq!(n, usize::from(d.n));
                    assert!(at[..n].iter().all(|p| p.0.is_finite() && p.1.is_finite()));
                }
            }
        }
    }
}

/// Faces of one bucket keep the order they were found in, so the order
/// is a total one and the same on every machine.
#[test]
fn faces_at_one_depth_keep_their_order() {
    let meshes = meshes(4);
    let view = View {
        eye: body::eye(0),
        focal: 800.0,
        centre: (640.0, 430.0),
    };
    let stands = stands(0);
    let mut projector = Projector::default();
    projector.begin();
    for stand in &stands {
        projector.add(&meshes, stand, &view, |_| (1, 2, 3));
    }
    projector.sort();
    let drawn: Vec<Drawn> = projector.drawn().copied().collect();
    // A face's first corner has a number that never falls in the order
    // the faces were found in: along a part, part after part, the first
    // dummy before the second.
    let mut shared = 0;
    for w in drawn.windows(2) {
        if w[0].bucket == w[1].bucket {
            shared += 1;
            assert!(w[0].corners[0] <= w[1].corners[0], "{w:?}");
        }
    }
    assert!(shared > 100, "many faces share a bucket: {shared}");
    // Sorting again changes nothing.
    projector.sort();
    assert_eq!(drawn, projector.drawn().copied().collect::<Vec<_>>());
    // No channel is over its tint.
    for d in &drawn {
        let (r, g, b) = (d.rgb >> 16, d.rgb >> 8 & 0xFF, d.rgb & 0xFF);
        assert!(r <= 1 && g <= 2 && b <= 3, "{:06x}", d.rgb);
    }
}

/// The order is the painter's: with the eye turned to one side, the
/// dummy further from it is begun first and the nearer one ended last,
/// and a face of the nearer dummy's that is nearer than every face of
/// the other's comes after them all.
#[test]
fn the_further_dummy_is_drawn_first() {
    let meshes = meshes(3);
    for yaw in [50 * DEG, -50 * DEG] {
        let view = View {
            eye: body::eye(yaw),
            focal: 800.0,
            centre: (640.0, 430.0),
        };
        let stands = stands(0);
        let depth = |who: usize| view.see(stands[who].at[body::HIPS]).2;
        let near = if depth(0) < depth(1) { 0 } else { 1 };
        assert!((depth(0) - depth(1)).abs() > 0.8, "one is clearly nearer");
        let mut projector = Projector::default();
        projector.begin();
        // The first dummy is red and the second blue.
        projector.add(&meshes, &stands[0], &view, |_| (255, 0, 0));
        projector.add(&meshes, &stands[1], &view, |_| (0, 0, 255));
        projector.sort();
        let whose = |d: &Drawn| usize::from(d.rgb & 0xFF != 0);
        let drawn: Vec<Drawn> = projector.drawn().copied().collect();
        assert_eq!(
            whose(&drawn[0]),
            1 - near,
            "yaw {yaw}: the further one first"
        );
        assert_eq!(whose(drawn.last().unwrap()), near, "the nearer one last");
        // Most of the further dummy is drawn before most of the nearer.
        let place = |who: usize| {
            let at: Vec<usize> = (0..drawn.len())
                .filter(|&i| whose(&drawn[i]) == who)
                .collect();
            at.iter().sum::<usize>() / at.len()
        };
        assert!(place(1 - near) + drawn.len() / 4 < place(near));
    }
}

/// A face is sent half a pixel larger than it is: every corner is
/// where the room's corner lands in the window, moved half a pixel away
/// from the face's middle each way, so faces that meet overlap.
#[test]
fn a_face_is_grown_by_half_a_pixel() {
    let meshes = meshes(2);
    let view = View {
        eye: body::eye(20 * DEG),
        focal: 800.0,
        centre: (640.0, 430.0),
    };
    let stands = stands(700);
    let mut projector = Projector::default();
    projector.begin();
    let mut landed = Vec::new();
    for stand in &stands {
        projector.add(&meshes, stand, &view, |_| (9, 9, 9));
        for (part, mesh) in meshes.iter().enumerate() {
            for &corner in &mesh.corners {
                let (x, y, z) = view.see(placed(stand, part, corner));
                assert!(z > body::NEAR && z < body::FAR);
                landed.push((x, y));
            }
        }
    }
    projector.sort();
    let (mut corners, mut found) = (0, 0);
    for face in projector.drawn() {
        let (at, n) = projector.outline(face);
        let (mx, my) = at[..n].iter().fold((0.0, 0.0), |m, p| {
            (m.0 + p.0 / n as f32, m.1 + p.1 / n as f32)
        });
        for p in &at[..n] {
            // Back to where it was before it was grown.
            let x = p.0 - if p.0 >= mx { body::GROW } else { -body::GROW };
            let y = p.1 - if p.1 >= my { body::GROW } else { -body::GROW };
            corners += 1;
            found += usize::from(
                landed
                    .iter()
                    .any(|l| (l.0 - x).abs() < 0.01 && (l.1 - y).abs() < 0.01),
            );
        }
    }
    assert!(corners > 1000);
    // A corner level with its face's middle may be taken for the other
    // side here; no more than one in a hundred is.
    assert!(found * 100 >= corners * 99, "{found} of {corners}");
}

/// What the page sends is a function of its clock: the same times give
/// the same display list op for op, and so do other times that add up
/// to the same.
#[test]
fn the_same_time_gives_the_same_list() {
    let run = |dts: &[i32], level: Option<i32>| {
        let mut p = page(1280.0, 800.0);
        frame(&mut p, 0);
        if let Some(code) = level {
            press(&mut p, code);
        }
        let mut last = Vec::new();
        for &dt in dts {
            frame(&mut p, dt);
            last = ops();
        }
        (last, texts(), p.clock)
    };
    for level in [None, Some(KEY_1), Some(KEY_1 + 5)] {
        let a = run(&[16; 60], level);
        let b = run(&[16; 60], level);
        assert_eq!(a.0, b.0);
        assert_eq!(a.2, 960);
        // 30 frames of 32 ms come to the same clock and the same
        // picture; the line differs in its pace only.
        let c = run(&[32; 30], level);
        assert_eq!(c.2, 960);
        let scene = |ops: &[mock::Op]| -> Vec<mock::Op> {
            ops.iter()
                .filter(|o| matches!(o, mock::Op::Path { .. }))
                .cloned()
                .collect()
        };
        assert_eq!(scene(&a.0), scene(&c.0));
        assert!(scene(&a.0).len() > 150);
    }
    // A stall is no jump: a frame of two seconds moves the dummies a
    // tenth of one.
    let stalled = run(&[2000], None);
    assert_eq!(stalled.2, MAX_STEP_MS as u32);
}

/// While it moves the page asks for every next frame; paused, hidden
/// or shown again it asks for none and its clock stands still.
#[test]
fn the_page_moves_and_rests() {
    let mut p = page(800.0, 600.0);
    frame(&mut p, 0);
    assert_eq!(
        (requests(), p.clock),
        (1, 0),
        "the first frame moves nothing"
    );
    frame(&mut p, 16);
    frame(&mut p, 16);
    assert_eq!((requests(), p.clock), (3, 32));
    assert!(line().contains(" · 63 bilder/s · 16,0 ms · "), "{}", line());

    // Space pauses: a frame is drawn, none is asked for, the button and
    // the tree say so, and the pace is forgotten.
    assert!(press(&mut p, key::SPACE));
    let moved = ops();
    frame(&mut p, 16);
    assert_eq!((requests(), p.clock), (3, 32));
    let said = texts();
    assert!(said.iter().any(|t| t == "Fortsätt"), "{said:?}");
    assert!(said.iter().any(|t| t.ends_with(" ritade, stilla")));
    assert!(!line().contains("bilder/s"));
    // The dummies are where they were.
    let paths = |ops: &[mock::Op]| {
        ops.iter()
            .filter(|o| matches!(o, mock::Op::Path { .. }))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(&moved), paths(&ops()));
    // A held key does not toggle again.
    assert!(!key(&mut p, key::SPACE, Modifiers::default(), true));
    assert!(p.paused);

    // On again: the first frame's time is the time it rested, and moves
    // nothing.
    assert!(press(&mut p, key::SPACE));
    frame(&mut p, 5000);
    assert_eq!((requests(), p.clock), (4, 32));
    frame(&mut p, 16);
    assert_eq!((requests(), p.clock), (5, 48));

    // Hidden, no frame is asked for by the event; shown, one is, and
    // its time moves nothing.
    assert!(!p.event(Event::Visibility { visible: false }));
    assert!(p.event(Event::Visibility { visible: true }));
    frame(&mut p, 9000);
    assert_eq!(p.clock, 48);
    frame(&mut p, 16);
    assert_eq!(p.clock, 64);

    // The button does what Space does.
    let l = p.layout();
    assert!(click(&mut p, l.pause));
    assert!(p.paused);
    assert!(click(&mut p, l.pause));
    assert!(!p.paused);
}

/// The keys 1 to 6, in the row and on the pad, choose the level, and the
/// button goes round them; the line and the tree say what the level is.
#[test]
fn the_level_is_chosen_with_keys_and_the_button() {
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    assert_eq!(p.q, START);
    for (first, pad) in [(KEY_1, false), (KEY_PAD_1, true)] {
        for q in 1..=LEVELS.len() as u8 {
            assert!(press(&mut p, first + i32::from(q) - 1), "pad {pad}");
            assert_eq!(p.q, q);
            frame(&mut p, 16);
            let n = number(faces(q));
            assert!(line().starts_with(&cat(&[
                "Nivå ",
                &number(u32::from(q)),
                " av 6 · 2 × ",
                &n,
                " ytor · "
            ])));
            let said = texts();
            assert!(said.iter().any(|t| t.starts_with(&cat(&[
                "Två dockor i tre dimensioner, ",
                &n,
                " ytor var, "
            ]))));
            assert!(
                said.contains(&cat(&["Nivå ", &number(u32::from(q))])),
                "the button"
            );
            let sum: usize = p.meshes.iter().map(|m| m.faces.len()).sum();
            assert_eq!(sum as u32, faces(q));
            assert_eq!(p.meter.faces.faces, 2 * faces(q));
        }
    }
    // The key after the last level and the key before the first are not
    // the page's; a held key and a key with Ctrl change nothing.
    for code in [KEY_1 + 6, KEY_1 - 1, KEY_PAD_1 + 6] {
        assert!(!press(&mut p, code));
        assert_eq!(p.q, 6);
    }
    key(&mut p, KEY_1, Modifiers::default(), true);
    assert_eq!(p.q, 6);
    let ctrl = Modifiers(vy_abi_ctrl());
    assert!(!key(&mut p, KEY_1, ctrl, false));
    assert_eq!(p.q, 6);
    // The button: after the last level the first.
    let l = p.layout();
    for q in [1u8, 2, 3, 4, 5, 6, 1] {
        assert!(click(&mut p, l.level));
        assert_eq!(p.q, q);
    }
}

/// The bit of the modifiers a shortcut has.
fn vy_abi_ctrl() -> i32 {
    let mut bits = 0;
    for bit in 0..8 {
        if Modifiers(1 << bit).shortcut() {
            bits = 1 << bit;
            break;
        }
    }
    assert_ne!(bits, 0);
    bits
}

/// Space pauses whatever was clicked last; only a button the keyboard
/// has put the focus on takes it for itself.
#[test]
fn space_pauses_after_a_click_on_a_button() {
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    let l = p.layout();
    // The host moves the focus to what is clicked.
    assert!(click(&mut p, l.level));
    focus(&mut p, ID_LEVEL, false);
    assert_eq!((p.q, p.paused), (5, false));
    assert!(press(&mut p, key::SPACE));
    assert_eq!((p.q, p.paused), (5, true), "Space paused, the level stayed");
    assert!(press(&mut p, key::SPACE));
    assert!(!p.paused);
    // Tab to the button: Space is the button's.
    focus(&mut p, ID_LEVEL, true);
    assert!(press(&mut p, key::SPACE));
    assert_eq!((p.q, p.paused), (6, false));
    // The keyboard first and then a click on the same button, for which
    // the host sends no FOCUS: Space is the page's again.
    assert!(click(&mut p, l.level));
    assert_eq!(p.q, 1);
    assert!(press(&mut p, key::SPACE));
    assert_eq!((p.q, p.paused), (1, true));
    // And when the focus has left the button.
    focus(&mut p, ID_PAUSE, true);
    p.event(Event::Focus {
        node: NodeId(ID_PAUSE),
        gained: false,
        keyboard: true,
    });
    assert!(press(&mut p, key::SPACE));
    assert!(!p.paused);
}

/// The arrows turn the eye five degrees at a time, sixty at most, and
/// Home turns it back; the picture follows.
#[test]
fn the_arrows_turn_the_eye() {
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    let straight = ops();
    assert!(press(&mut p, key::LEFT));
    assert_eq!(p.yaw, 5 * DEG);
    frame(&mut p, 0);
    assert_ne!(straight, ops());
    for _ in 0..20 {
        press(&mut p, key::LEFT);
    }
    assert_eq!(p.yaw, 60 * DEG);
    assert!(!press(&mut p, key::LEFT), "no further, nothing to draw");
    for _ in 0..40 {
        press(&mut p, key::RIGHT);
    }
    assert_eq!(p.yaw, -60 * DEG);
    assert!(press(&mut p, key::HOME));
    assert_eq!(p.yaw, 0);
    assert!(!press(&mut p, key::HOME));
    // With Ctrl an arrow is not the page's.
    let ctrl = Modifiers(vy_abi_ctrl());
    assert!(!key(&mut p, key::LEFT, ctrl, false));
    assert_eq!(p.yaw, 0);
    // The eye sways by itself as the clock goes: a quarter of its
    // period on it is twelve degrees to one side.
    let l = p.layout();
    let at_rest = p.view(&l).eye;
    p.clock = SWAY_MS / 4;
    assert_eq!(p.view(&l).eye, body::eye(SWAY));
    assert_ne!(p.view(&l).eye, at_rest);
}

/// A `BUDGET` warning takes the page down a level and the line says
/// which level went over; choosing a level takes the words away.
#[test]
fn a_budget_warning_lowers_the_level() {
    let mut p = page(1280.0, 800.0);
    frame(&mut p, 0);
    press(&mut p, KEY_1 + 5);
    frame(&mut p, 16);
    let warn = Event::Budget {
        used_ms: 9,
        allowed_ms: 8,
        last_warning: false,
    };
    assert!(p.event(warn));
    assert_eq!((p.q, p.over), (5, Some(6)));
    frame(&mut p, 16);
    assert!(line().starts_with("Nivå 5 av 6 · 2 × 1 200 ytor"));
    assert!(
        line().ends_with(" · nivå 6 gick över budgeten"),
        "{}",
        line()
    );
    assert!(
        shown().ends_with(" · nivå 6 gick över budgeten"),
        "{}",
        shown()
    );
    assert!(p.event(warn));
    assert_eq!((p.q, p.over), (4, Some(5)));
    press(&mut p, KEY_1 + 2);
    frame(&mut p, 16);
    assert_eq!((p.q, p.over), (3, None));
    assert!(line().ends_with(" %"), "{}", line());
    // The button takes the words away too, and at the lowest level there
    // is nothing to go down to.
    p.event(warn);
    assert_eq!((p.q, p.over), (2, Some(3)));
    let l = p.layout();
    click(&mut p, l.level);
    assert_eq!((p.q, p.over), (3, None));
    press(&mut p, KEY_1);
    p.event(warn);
    assert_eq!((p.q, p.over), (1, None));
}

/// The page counts what it sends as the host does: the scene's bytes of
/// display list, and the bytes the host copies and writes, which are
/// what a frame mostly costs.
#[test]
fn the_page_counts_what_it_sends() {
    for q in 1..=LEVELS.len() as i32 {
        let mut p = page(1280.0, 800.0);
        frame(&mut p, 0);
        press(&mut p, KEY_1 + q - 1);
        frame(&mut p, 16);
        let ops = ops();
        let (mut bytes, mut copied, mut fills, mut strokes) = (0u32, 0u32, 0u32, 0u32);
        for op in &ops {
            if let mock::Op::Path {
                bytes: b, stroke_w, ..
            } = op
            {
                bytes += 11 + b.len() as u32;
                copied += 11 + 2 * b.len() as u32;
                if *stroke_w == 0.0 {
                    fills += 1;
                } else {
                    strokes += 1;
                }
            }
        }
        // The wall's four bands are the frame's first ops.
        assert!(ops[..WALL.len()]
            .iter()
            .all(|o| matches!(o, mock::Op::Rect { .. })));
        bytes += 25 * WALL.len() as u32;
        copied += 25 * WALL.len() as u32;
        assert_eq!((p.meter.bytes, p.meter.copied), (bytes, copied));
        // The floor, two shadows and every face drawn are filled; the
        // boards are the one stroke.
        assert_eq!((fills, strokes), (p.meter.faces.drawn + 3, 1));
        // The line says the ops of the whole frame and the kilobytes.
        let said = line();
        assert!(
            said.contains(&cat(&[" · ", &number(ops.len() as u32), " ritsteg · "])),
            "{said}"
        );
        assert!(
            said.contains(&cat(&[" · ", &number(bytes.div_ceil(1000)), " kB · "])),
            "{said}"
        );
        // And about what it cost, of what a frame may.
        let cost = p.meter.cost();
        let share = (cost + FRAME / 200) / (FRAME / 100);
        assert!(
            said.ends_with(&cat(&[" · budget ≈ ", &number(share), " %"])),
            "{said}"
        );
        assert!(cost > copied * 8 && cost < FRAME);
    }
}

/// The highest level is within what a frame may cost by the page's own
/// reckoning, whatever the dummies do and wherever the eye is. It took
/// 78 to 88 hundredths of the frame while a byte of the display list
/// cost 32; at 8 it takes about 40, and the levels still stop at 1 500
/// faces a dummy (`docs/notes/avgift-per-byte.md`).
#[test]
fn the_highest_level_is_within_a_frame() {
    let mut most = 0;
    for yaw in [0, 60 * DEG, -60 * DEG, 25 * DEG] {
        let mut p = page(1280.0, 800.0);
        frame(&mut p, 0);
        press(&mut p, KEY_1 + 5);
        p.yaw = yaw;
        for _ in 0..(2 * body::KICK_MS / 32) {
            frame(&mut p, 32);
            most = most.max(p.meter.cost());
        }
    }
    assert!(most <= FRAME * 45 / 100, "{most}");
    assert!(
        most >= FRAME * 35 / 100,
        "{most}: the highest level is where the reckoning puts it"
    );
}

/// Every path is within reach of the window and made of numbers, in
/// windows of every shape.
#[test]
fn the_picture_is_in_the_window() {
    for (w, h) in [
        (1280.0, 800.0),
        (400.0, 700.0),
        (320.0, 196.0),
        (2560.0, 300.0),
        (3440.0, 1440.0),
    ] {
        let mut p = page(w, h);
        frame(&mut p, 0);
        for _ in 0..40 {
            frame(&mut p, 100);
            let (mut left, mut right) = (f32::MAX, f32::MIN);
            let ops = ops();
            let faces: Vec<&mock::Op> = ops
                .iter()
                .filter(|o| matches!(o, mock::Op::Path { stroke_w, .. } if *stroke_w == 0.0))
                .skip(3)
                .collect();
            assert_eq!(faces.len() as u32, p.meter.faces.drawn);
            for op in faces {
                let mock::Op::Path { bytes, color, .. } = op else {
                    unreachable!()
                };
                assert_eq!(color & 0xFF, 0xFF, "a face is opaque");
                let cmds = commands(bytes);
                assert!(cmds.len() == 4 || cmds.len() == 5);
                assert_eq!((cmds[0].0, cmds[cmds.len() - 1].0), (0, 3));
                for &(_, x, y) in &cmds[..cmds.len() - 1] {
                    assert!(x.is_finite() && y.is_finite());
                    assert!((0.0..=h).contains(&y), "{w} x {h}: y {y}");
                    left = left.min(x);
                    right = right.max(x);
                }
            }
            // The two are in the window, side by side around its middle.
            assert!(left >= 0.0 && right <= w, "{w} x {h}: {left}..{right}");
            assert!(left < w / 2.0 && right > w / 2.0);
        }
    }
}

/// The bar and the line hold what there is room for, and the tree has
/// all of it whatever the window: the name, the hint, both buttons and
/// the whole line. A level that went over the budget is said in the line
/// that is drawn in every window, not only in the tree (granskning
/// 0024:6).
#[test]
fn the_bar_and_the_line_fit_their_window() {
    let mut forms = std::collections::BTreeSet::new();
    for w in [320.0f32, 400.0, 480.0, 640.0, 800.0, 1024.0, 1280.0] {
        for (q, warned) in [(1, false), (6, false), (6, true)] {
            let mut p = page(w, 600.0);
            frame(&mut p, 0);
            press(&mut p, KEY_1 + q - 1);
            if warned {
                p.event(Event::Budget {
                    used_ms: 9,
                    allowed_ms: 8,
                    last_warning: false,
                });
            }
            frame(&mut p, 16);
            frame(&mut p, 16);
            let l = p.layout();
            let said = texts();
            for text in [
                "Dockor",
                "1–6 väljer nivå · mellanslag pausar · pilarna vrider",
                "Paus",
            ] {
                assert!(said.iter().any(|t| t == text), "{w}: {text}");
            }
            let whole = line();
            assert!(whole.contains(" bilder/s · ") && whole.contains(" ritsteg · "));
            assert_eq!(whole.ends_with(" · nivå 6 gick över budgeten"), warned);
            let width = |text: &str, size: f32| {
                text.chars().count() as f32 * size * mock::CHAR_WIDTH_FACTOR
            };
            for op in ops() {
                if let mock::Op::Text { x, y, text, .. } = op {
                    if text.starts_with("Nivå ") && y > 300.0 {
                        assert!(x + width(&text, 14.0) <= w - 12.0, "{w}: {text:?}");
                    }
                    if text == "Dockor" {
                        assert!(x + width(&text, 17.0) <= l.level.x - 12.0, "{w}: the name");
                    }
                    if text.starts_with("1–6 ") {
                        assert!(x + width(&text, 13.0) <= l.level.x - 12.0, "{w}: the hint");
                    }
                }
            }
            let drawn = shown();
            assert_eq!(drawn.contains(" över"), warned, "{w}: {drawn:?}");
            if !warned {
                forms.insert(drawn.matches('·').count());
            }
            assert!(l.level.x >= l.bar.x && l.pause.x + l.pause.w <= l.bar.x + l.bar.w);
            assert!(l.level.x + l.level.w <= l.pause.x);
        }
    }
    assert!(
        forms.len() >= 3,
        "the short, the middle and the whole line: {forms:?}"
    );
}

/// However the eye is turned, by the keys and by its own sway, the mat
/// is in front of it: no corner of the floor is nearer the eye's plane
/// than half a unit, the floor is the same way round, and its far edge
/// is above its near one in the window (granskning 0024:3).
#[test]
fn the_floor_is_before_the_eye() {
    let most = (YAW_MAX + SWAY) / DEG;
    let mut way = None;
    for yaw in -most..=most {
        let view = View {
            eye: body::eye(yaw * DEG),
            focal: 864.0,
            centre: (640.0, 432.0),
        };
        let see = |x: f32, z: f32| view.see([x, 0.0, z]);
        let corners = [
            see(-FLOOR_X, FLOOR_NEAR),
            see(-FLOOR_X, FLOOR_FAR),
            see(FLOOR_X, FLOOR_FAR),
            see(FLOOR_X, FLOOR_NEAR),
        ];
        let mut area = 0.0;
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            assert!(a.2 >= 0.5, "yaw {yaw}: a corner {} from the eye", a.2);
            assert!(
                a.0.abs() < 20_000.0 && a.1.abs() < 20_000.0,
                "yaw {yaw}: {a:?}"
            );
            area += a.0 * b.1 - b.0 * a.1;
        }
        // The same way round at every turn.
        assert_eq!(*way.get_or_insert(area > 0.0), area > 0.0, "yaw {yaw}");
        assert!(area.abs() > 1000.0);
        assert!(corners[1].1 < corners[0].1 && corners[2].1 < corners[3].1);
    }
    // And as the page draws it, turned as far as the keys go while the
    // sway is at its end: the floor is the first path and the lines the
    // second, all of it near the window.
    for (key, quarter) in [(key::LEFT, 1), (key::RIGHT, 3)] {
        let mut p = page(1280.0, 800.0);
        for _ in 0..12 {
            press(&mut p, key);
        }
        assert_eq!(p.yaw.abs(), YAW_MAX);
        p.clock = quarter * SWAY_MS / 4;
        frame(&mut p, 0);
        let paths: Vec<mock::Op> = ops()
            .into_iter()
            .filter(|o| matches!(o, mock::Op::Path { .. }))
            .collect();
        let mock::Op::Path {
            bytes, stroke_w, ..
        } = &paths[0]
        else {
            unreachable!()
        };
        assert_eq!(*stroke_w, 0.0);
        let floor = commands(bytes);
        assert_eq!(floor.len(), 5);
        assert!(floor[..4]
            .iter()
            .all(|c| c.1.abs() < 20_000.0 && c.2.abs() < 20_000.0));
        // The near corners, first and last, are lower in the window
        // than the far ones.
        assert!(
            floor[0].2 > floor[1].2 && floor[3].2 > floor[2].2,
            "{floor:?}"
        );
        let mock::Op::Path {
            bytes, stroke_w, ..
        } = &paths[1]
        else {
            unreachable!()
        };
        assert_eq!(*stroke_w, 1.0);
        let lines = commands(bytes);
        // Five lines along the mat and four across, a move and a line
        // each.
        assert_eq!(lines.len(), 18);
        assert!(lines
            .iter()
            .all(|c| c.1.abs() < 20_000.0 && c.2.abs() < 20_000.0));
    }
}

/// The wall's bands leave no row of pixels between them: each begins on
/// a whole device pixel and goes down to the bottom of the window, the
/// next over it (granskning 0024:4).
#[test]
fn the_wall_has_no_gaps() {
    for (w, h, scale) in [
        (1280.0f32, 800.0f32, 1.0f32),
        (1280.0, 720.0, 1.0),
        (960.0, 640.0, 1.5),
        (320.0, 196.0, 1.0),
        (400.0, 700.0, 2.0),
        (1920.0, 1080.0, 1.25),
    ] {
        mock::reset();
        let mut p = Page::init(
            Window {
                width: w,
                height: h,
                scale,
            },
            0,
        )
        .unwrap();
        frame(&mut p, 0);
        let ops = ops();
        let mut last = -1.0;
        for (i, op) in ops[..WALL.len()].iter().enumerate() {
            let mock::Op::Rect {
                x,
                y,
                w: wide,
                h: high,
                radius,
                color,
            } = op
            else {
                panic!("{op:?}")
            };
            assert_eq!((*x, *wide, *radius), (0.0, w, 0.0));
            assert_eq!(*color, WALL[i].1.as_i32() as u32);
            let device = y * scale;
            assert!(
                (device - device.round()).abs() < 1e-3,
                "{h} at {scale}: a band begins at {y}"
            );
            assert!(
                (y + high - h).abs() < 1e-3,
                "{h}: a band ends at {}",
                y + high
            );
            assert!(*y > last, "the bands go down the window");
            last = *y;
            if i == 0 {
                assert_eq!(*y, 0.0);
            }
        }
    }
}
