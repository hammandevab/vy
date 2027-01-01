//! Granskning 0085 (PR #39, agenter): Arena 18's agents (what it held of
//! their shapes went with them: the teams' bodies are tried in
//! `crate::lag`), and the smoke that goes off where
//! it comes to lie, its cloud a heap (`models::cloud`).
//!
//! Written by the reviewer of PR 39, who did not write the code. A test
//! marked `#[ignore = "granskning 0085, fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0085-agenterna.md`; the
//! others held on it, and hold what the review found to be right.

use crate::client::Client;
use crate::math::{mul, shift, sized, M34, V3};
use crate::models;
use crate::three::tests::charged_by_the_client;
use crate::three::{Air, Eye, Three, View};
use alloc::vec::Vec;
use arena_rules::nade::{self, CLOUD_R, CLOUD_UP, R};
use arena_rules::{wire, Input, Phase, State, FREEZE};
use vy_sdk::m3::Model;
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Frame, VyError, Window};

// ---- the scene alone: every model built, a room told of ----

/// The page's scene and nothing else of the page: [`Three::draw`] with
/// the client's picture of a room.
struct Scene {
    three: Three,
    c: Client,
    v: View,
}

impl App for Scene {
    fn init(_: Window, _: i32) -> Result<Self, VyError> {
        Err(VyError::Arg)
    }
    fn frame(&mut self, f: &mut Frame, _: i32) -> Result<(), VyError> {
        self.three.draw(f, &self.c, &self.v)
    }
    fn event(&mut self, _: Event<'_>) -> bool {
        false
    }
    fn resize(&mut self, _: Window) {}
}

/// A room of the rules with the page's player and the bots, in the time
/// to buy; and the scene with every model of its map built.
fn scene(seed: u64) -> (State, usize, Scene) {
    mock::reset();
    crate::skar_tests::hand_over();
    let mut room = State::new();
    room.open(seed);
    let me = room.join(b"Prov").unwrap();
    // The six of the sides, as before the factions: a team of a faction
    // wears its own (Arena 24, `tests24`).
    room.faction = [arena_rules::faction::NONE; 2];
    let mut three = Three::new();
    let map = usize::from(room.map);
    while three.build(map, false).unwrap() {}
    let eye = Eye {
        at: [0.0, 1.6, 0.0],
        yaw: 0.0,
        pitch: 0.0,
        focal: FOCAL,
        centre: [640.0, 400.0],
    };
    let v = View {
        eye,
        now: 10_000,
        room: room.t,
        stride: 0.0,
        air: 0.0,
        raise: 1.0,
        about: Air::default(),
        spare: false,
        scale: 1.0,
        showcase: None,
    };
    let scene = Scene {
        three,
        c: Client::new(),
        v,
    };
    (room, me, scene)
}

/// The client told of `room` as the player in `me` sees it, and the
/// models of the frame the scene then draws, each as its triangles and
/// corners (what tells the agents' parts apart).
fn drawn(room: &State, me: usize, s: &mut Scene) -> Vec<(u64, u64)> {
    let mut view = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(room, me as u8, &mut view);
    assert!(s.c.answer(&view[..n], 10_000, 10_000));
    s.v.room = room.t;
    mock::with(|h| h.ops.clear());
    mock::run_frame(s, 16).unwrap();
    mock::with(|h| {
        h.frame_ops()
            .iter()
            .filter_map(|o| match o {
                Op::Mesh { model, .. } => h.models.get(model).map(|m| (m.1, m.2)),
                _ => None,
            })
            .collect()
    })
}

// ---- the heap of a cloud of smoke and what it costs ----

/// The page's focal length in a window 800 high (`Page::eye`).
const FOCAL: f32 = 400.0 / 0.7536;

/// The heap of a cloud of size `r` about `mid` as the page draws it
/// (`three::heap`, which is `three::puff`): a unit's heap moved up by
/// 0.12 of its size and flattened to 0.82.
fn heap_at(mid: V3, r: f32) -> M34 {
    mul(
        &shift([mid[0], mid[1] + 0.12 * r, mid[2]]),
        &sized([r, r * 0.82, r]),
    )
}

/// Granskning 0085, fynd 4. The page counts what a cloud costs to draw
/// from whether a ball of its size about the heap's middle is in the
/// window (`three::spans(&v.eye, [mid[0], mid[1] + 0.12 * r, mid[2]], r)`
/// in `smoke_in_view`): a cloud whose ball is not in it costs nothing.
/// That held for the old ball. The heap reaches out to 1.2 of the size
/// from that middle (`models::cloud_reach`, a lump of 0.7 at 0.38 from
/// the middle and the eighth-power blend): with its ball just beside the
/// window, the lumps on that side are in it, the heap is drawn, and the
/// client charges for it what the page did not count. Here the most of
/// that over eyes turned so that a full cloud 4 to 12 m off is just out
/// of the window, against the share all the clouds have together.
/// Rättat så: the page asks with a ball of the heap's own reach,
/// `models::HEAP_MOST` (byggagenten).
#[test]
fn review_0085_a_heap_the_page_counts_as_out_of_the_window_costs_nothing() {
    let heap = models::cloud();
    let ball = models::sphere();
    let r = models::metres(CLOUD_R);
    // A cloud of a grenade on the floor: its middle 1.26 m up.
    let up = models::metres(R + CLOUD_UP);
    let base = 64.0 / (1280.0 * 800.0);
    let mut worst = (0.0f64, 0.0f32, 0.0f32);
    for d in [4.0f32, 5.0, 6.0, 8.0, 10.0, 12.0] {
        let mut here = 0.0f64;
        for k in 0..720 {
            let yaw = k as f32 / 720.0 * core::f32::consts::TAU;
            let eye = Eye {
                at: [0.0, 1.6, 0.0],
                yaw,
                pitch: 0.0,
                focal: FOCAL,
                centre: [640.0, 400.0],
            };
            let mid = [0.0, up, d];
            // The ball the page asks about, a little larger than it is
            // (its mesh lies inside it): wholly out of the window.
            let around = mul(
                &shift([mid[0], mid[1] + 0.12 * r, mid[2]]),
                &sized([r * 1.05; 3]),
            );
            if charged_by_the_client(&ball, &around, &eye, 1.0) > base + 1e-9 {
                continue;
            }
            let cost = charged_by_the_client(&heap, &heap_at(mid, r), &eye, 1.0) - base;
            here = here.max(cost);
            if cost > worst.0 {
                worst = (cost, d, yaw);
            }
        }
        std::println!("{d} m off: at most {here:.3} windows not counted");
    }
    let share = Three::shares(
        &Eye {
            at: [0.0, 1.6, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            focal: FOCAL,
            centre: [640.0, 400.0],
        },
        1.0,
    )[0];
    std::println!(
        "the most a heap costs with its ball out of the window: {:.3} windows ({:.1} % of the clouds' share {:.2}), {} m off, the eye turned {:.3}",
        worst.0,
        worst.0 / f64::from(share) * 100.0,
        share,
        worst.1,
        worst.2
    );
    assert!(
        worst.0 < 1e-6,
        "a heap the page counts as costing nothing costs the client {:.3} windows ({:.1} % of the share)",
        worst.0,
        worst.0 / f64::from(share) * 100.0
    );
}

/// Where along the way from `from` towards `dir` (a unit long) it first
/// meets the model `m` placed by `at`, if it does (Möller–Trumbore).
fn meets(m: &Model, at: &M34, from: V3, dir: V3) -> Option<f32> {
    let p = |i: u16| crate::math::at(at, m.positions[usize::from(i)]);
    let sub = |a: V3, b: V3| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let cross = |a: V3, b: V3| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut nearest: Option<f32> = None;
    for t in m.indices.chunks_exact(3) {
        let (a, b, c) = (p(t[0]), p(t[1]), p(t[2]));
        let (e1, e2) = (sub(b, a), sub(c, a));
        let h = cross(dir, e2);
        let det = dot(e1, h);
        if det.abs() < 1e-9 {
            continue;
        }
        let s = sub(from, a);
        let u = dot(s, h) / det;
        let q = cross(s, e1);
        let v = dot(dir, q) / det;
        if !(0.0..=1.0).contains(&u) || v < 0.0 || u + v > 1.0 {
            continue;
        }
        let k = dot(e2, q) / det;
        if k > 0.0 && nearest.is_none_or(|n| k < n) {
            nearest = Some(k);
        }
    }
    nearest
}

/// Granskning 0085, fynd 2. The room's rule has a cloud a ball of
/// `CLOUD_R` (3.5 m) about its middle (`nade::hidden`): what it hides
/// from everyone, the bots too, and where the page's fog about the eye
/// begins (`Client::smoke_over`, from 1.05 of it in). The old ball was
/// that ball at the height of the eye. The heap reaches out 3.8 to 4.2 m
/// there (`models::cloud_reach`, up to 1.2 of the size), all the way
/// round. A player who stands 3.7 to 4.2 m from the middle, outside the
/// smoke by the rule and with no fog about the eye, has the eye inside
/// the heap, which the page still draws (it leaves a cloud out only
/// within 0.9 of it): looking away from the smoke, the heap's own side
/// is a hand's width before the eye, and nothing else is seen. The bots
/// see that player, and he sees nothing; a figure standing there is
/// hidden from the other players by the heap and not from the bots.
/// Rättat så: where figures stand the heap reaches no further than the
/// rule's ball, `models::heap_reach` (byggagenten).
#[test]
fn review_0085_outside_the_rule_s_smoke_the_eye_is_not_inside_the_heap() {
    let heap = models::cloud();
    let r = models::metres(CLOUD_R);
    let up = models::metres(R + CLOUD_UP);
    let cloud = nade::Cloud {
        p: (0, 0, R + CLOUD_UP),
        t0: 0,
        until: nade::CLOUD_MS,
        ..nade::Cloud::NONE
    };
    let units = |q: V3| {
        let k = f64::from(arena_rules::geo::M);
        (
            (f64::from(q[0]) * k) as i64,
            (f64::from(q[2]) * k) as i64,
            (f64::from(q[1]) * k) as i64,
        )
    };
    let at = heap_at([0.0, up, 0.0], r);
    let mut blind = Vec::new();
    for k in 0..72 {
        let a = k as f32 / 72.0 * core::f32::consts::TAU;
        let out = [libm::cosf(a), 0.0, libm::sinf(a)];
        for d in [3.7f32, 3.8, 3.9, 4.0, 4.1] {
            let eye = [d * out[0], 1.6, d * out[2]];
            // Outside the smoke by the rule: a line from the eye on away
            // from the cloud is not hidden, and the eye has no fog.
            let further = [eye[0] + 2.0 * out[0], 1.6, eye[2] + 2.0 * out[2]];
            assert!(!nade::hidden(&[cloud], 1_000, units(eye), units(further)));
            assert!(d > 1.05 * r);
            if let Some(k) = meets(&heap, &at, eye, out) {
                if k < 1.0 {
                    blind.push((a.to_degrees() as i32, d, k));
                }
            }
        }
    }
    std::println!(
        "{} of {} places 3.7 to 4.1 m from the middle see the heap within a metre looking away from it; e.g. {:?}",
        blind.len(),
        72 * 5,
        &blind[..blind.len().min(4)]
    );
    assert!(
        blind.is_empty(),
        "(degrees round, metres from the middle, metres to the heap's side): {:?}",
        &blind[..blind.len().min(8)]
    );
}

/// Granskning 0085, fynd 2, as the page draws it: a full cloud from a
/// grenade on the floor, and the player standing 3.8 m from its middle
/// (outside the rule's 3.5 m and the fog's 3.675), looking away from it.
/// The page has no smoke about the eye (`Client::smoke_over` is 0), and
/// still sees nothing a metre off: either the heap's side is just before
/// the eye, or the heap costs so much from inside that the air is made
/// thick (`Three::draw`, the fog brought in to where the cloud begins).
/// Rättat så: as the test before (byggagenten).
#[test]
fn review_0085_outside_the_rule_s_smoke_the_player_sees_out() {
    let (mut room, me, mut s) = scene(3);
    // (Some seconds on: a time before the room began does not go over
    // the wire.)
    let later = room.t + 4_000;
    room.advance(later);
    let p = (0, 0, R + CLOUD_UP);
    room.clouds[0] = nade::Cloud {
        p,
        t0: room.t - 3_000,
        until: room.t + nade::CLOUD_MS,
        ..nade::Cloud::NONE
    };
    let eye = [3.8, 1.6, 0.0];
    s.v.eye.at = eye;
    // Looking along +x, away from the cloud.
    s.v.eye.yaw = core::f32::consts::FRAC_PI_2;
    let _ = drawn(&room, me, &mut s);
    assert!(s
        .c
        .world
        .clouds
        .iter()
        .any(|c| c.until > room.t && c.t0 < room.t));
    s.v.about.smoke = s.c.smoke_over(eye, room.t);
    assert_eq!(s.v.about.smoke, 0.0, "outside the cloud by the rule");
    let _ = drawn(&room, me, &mut s);
    let (fog_full, heaps) = mock::with(|h| {
        let mut fog = f32::MAX;
        let mut heaps = Vec::new();
        for o in h.frame_ops() {
            match o {
                Op::Scene(v) => fog = v[33],
                Op::Mesh { model, args } if s.three.heap_is(*model) => {
                    let f = |i: usize| {
                        f32::from_le_bytes([
                            args[4 * i],
                            args[4 * i + 1],
                            args[4 * i + 2],
                            args[4 * i + 3],
                        ])
                    };
                    let mut m = [0.0f32; 12];
                    for (i, v) in m.iter_mut().enumerate() {
                        *v = f(i);
                    }
                    heaps.push(m);
                }
                _ => {}
            }
        }
        (fog, heaps)
    });
    let heap = models::cloud();
    let side = heaps
        .iter()
        .filter_map(|m| meets(&heap, m, eye, [1.0, 0.0, 0.0]))
        .fold(f32::MAX, f32::min);
    std::println!(
        "3.8 m from the middle, looking away: the fog full at {fog_full:.2} m, {} heap(s) drawn, the nearest heap side {side:.2} m ahead",
        heaps.len()
    );
    assert!(
        fog_full > 5.0 && side > 5.0,
        "the player sees out {:.2} m (fog full at {fog_full:.2} m, a heap's side {side:.2} m ahead)",
        fog_full.min(side)
    );
}

/// The heap is drawn "where the ball was, which it holds most of"
/// (`models::cloud`), and the cloud is to hide from the player what the
/// room's rule hides from everyone, the bots too (`three.rs`, the smoke;
/// `nade::hidden`, a ball of `CLOUD_R` about the cloud's middle). Over a
/// grenade on the floor, from the height of a knee to the top, the heap
/// reaches out at least as far as the ball did on its narrowest side
/// (and further on most). Lower it reaches less far than the ball did:
/// 0.76 of the cloud's size against 0.83 at 0.1 m, 0.85 against 0.88 at
/// 0.3 m, a quarter of a metre and a tenth on the narrowest side. That
/// is printed, and not held.
#[test]
fn review_0085_from_the_knee_up_the_heap_hides_what_the_ball_hid() {
    let up = models::metres(R + CLOUD_UP);
    let r = models::metres(CLOUD_R);
    let mut short = Vec::new();
    for h in [
        0.1f32, 0.3, 0.5, 0.9, 1.3, 1.7, 2.1, 2.5, 3.0, 3.5, 4.0, 4.3,
    ] {
        // The height in the unit of the heap and of the ball, as both
        // are placed: 0.12 up, flattened to 0.82.
        let y = (h - up - 0.12 * r) / (0.82 * r);
        if y.abs() >= 1.0 {
            continue;
        }
        let ball = libm::sqrtf(1.0 - y * y);
        let mut least = f32::MAX;
        for k in 0..360 {
            let a = k as f32 / 360.0 * core::f32::consts::TAU;
            // Out along the floor from the middle to where the heap ends.
            let mut out = 0.0f32;
            for step in 1..=300 {
                let t = step as f32 * 0.005;
                let p = [t * libm::cosf(a), y, t * libm::sinf(a)];
                let n = libm::sqrtf(p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
                let dir = [p[0] / n, p[1] / n, p[2] / n];
                if n < models::heap_reach(dir) {
                    out = t;
                }
            }
            least = least.min(out);
        }
        std::println!("{h} m up: the heap {least:.3}, the ball {ball:.3} of the cloud's size");
        if h >= 0.5 && least < ball - 0.01 {
            short.push((h, least, ball));
        }
    }
    assert!(
        short.is_empty(),
        "(height, heap, ball): the heap reaches less far than the ball did: {short:?}"
    );
}

// ---- the smoke goes off where it lies ----

/// A smoke grenade goes off where it comes to lie, `nade::SETTLE` after
/// (rules/src/nade.rs, Arena 18): the beat it lies, it is told to go off
/// then, and its cloud stands over that place. A fragmentation grenade
/// still goes off `FUSE` after the throw, lying or not. (The rules' own
/// test holds only that the cloud comes between `SETTLE` and
/// `SMOKE_LATEST` after the throw.)
#[test]
fn review_0085_a_smoke_goes_off_where_it_lies_a_moment_after() {
    for kind in [nade::SMOKE, nade::HE] {
        // The keys 4 to 7 take the grenades in hand: slots 3 to 6.
        let slot = 3 + kind;
        let mut s = State::new();
        s.open(4);
        let me = s.join(b"Prov").unwrap();
        let mut seq = 0u16;
        let ask = |s: &mut State, input: Input| {
            s.input(me, input);
        };
        seq += 1;
        ask(
            &mut s,
            Input::Buy {
                seq,
                item: arena_rules::weapons::gear::NADE + kind,
            },
        );
        s.advance(FREEZE + 1_000);
        assert_eq!(s.phase, Phase::Play);
        seq += 1;
        ask(&mut s, Input::Hand { seq, slot });
        assert_eq!(s.fig[me].nade_in_hand(), Some(kind));
        let t = s.t + i64::from(nade::DRAW) + 30;
        s.advance(t);
        seq += 1;
        ask(
            &mut s,
            Input::Shot {
                seq,
                t,
                yaw: 16_384,
                pitch: 1_500,
                force: 0,
            },
        );
        let k = s.nades.iter().position(|n| n.kind == kind).unwrap();
        // A millisecond at a time until it goes off: when it came to lie,
        // where, and when it was then to go off.
        let mut lay = None;
        let mut fuses = Vec::new();
        while s.t < t + nade::SMOKE_LATEST + 10 {
            let n = s.nades[k];
            if n.kind != kind {
                break;
            }
            fuses.push(n.fuse);
            if n.step_at == i64::MAX && lay.is_none() {
                lay = Some((s.t, n.p, n.fuse));
            }
            s.advance(s.t + 1);
        }
        if kind == nade::SMOKE {
            let (lies_at, p, fuse) = lay.expect("it comes to lie");
            assert!(
                fuse <= lies_at + nade::SETTLE && fuse > lies_at,
                "lies at {lies_at}, goes off at {fuse}"
            );
            let c = s.clouds.iter().find(|c| c.until > s.t).copied().unwrap();
            assert_eq!(c.t0, fuse);
            assert_eq!(c.p, (p.0, p.1, p.2 + CLOUD_UP));
        } else {
            assert!(fuses.iter().all(|&f| f == t + nade::FUSE), "{lay:?}");
        }
    }
}
