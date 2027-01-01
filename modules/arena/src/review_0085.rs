//! Granskning 0085 (PR #39, agenter): Arena 18's six agents, sculpted
//! (`figures`, `res/make_figures.py`), and the smoke that goes off where
//! it comes to lie, its cloud a heap (`models::cloud`).
//!
//! Written by the reviewer of PR 39, who did not write the code. A test
//! marked `#[ignore = "granskning 0085, fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0085-agenterna.md`; the
//! others held on it, and hold what the review found to be right.

use crate::client::Client;
use crate::figures::{self, AGENTS};
use crate::math::{mul, shift, sized, M34, V3};
use crate::models::{self, part};
use crate::three::tests::charged_by_the_client;
use crate::three::{Air, Eye, Three, View};
use alloc::vec::Vec;
use arena_rules::nade::{self, CLOUD_R, CLOUD_UP, R};
use arena_rules::{wire, Input, Phase, State, FREEZE, SLOTS};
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
    // The parts as they are near: the figures here stand further off
    // than `three::FIGURE_FAR` (granskning 0087, fynd 1).
    three.without_far_parts();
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

/// Part `p` of agent `a` as the mock keeps a model: its triangles and
/// its corners.
fn kept_as(a: usize, p: usize) -> (u64, u64) {
    let m: Model = models::figure_part(p, a);
    (m.triangles() as u64, m.vertices() as u64)
}

/// The figures of side `side` that are in the room, in its order.
fn of_side(room: &State, side: u8) -> Vec<usize> {
    (0..SLOTS)
        .filter(|&j| room.fig[j].present && room.fig[j].team == side)
        .collect()
}

/// Granskning 0085, fynd 3. The third red agent (`figures`, agent 5:
/// shaved and bearded) wears nothing on his head, so the file gives his
/// head under a helmet as his head (`part::HEAD_BARE` is shape 31, as
/// `HEAD` is), and `three::other_parts` never builds it. `Three::body`
/// then looks for it as it looks for a part not yet built: the side's
/// first agent's, which is built. Under a helmet he is drawn with the
/// first red agent's bare head (shape 3: no beard, that agent's skin),
/// on his own body, for as long as the page runs. His own head is to be
/// drawn there.
/// Rättat så: `Three::body` takes the agent's own bare head, then its own
/// head when the two are one shape, and only then the first's (byggagenten).
#[test]
fn review_0085_a_bare_headed_agent_keeps_his_own_head_under_a_helmet() {
    assert_eq!(
        figures::shape_of(5, part::HEAD_BARE),
        figures::shape_of(5, part::HEAD),
        "agent 5 wears nothing on his head"
    );
    assert_ne!(kept_as(5, part::HEAD), kept_as(3, part::HEAD_BARE));
    let (mut room, me, mut s) = scene(3);
    let reds = of_side(&room, 1);
    assert!(reds.len() >= 3, "three red figures: {reds:?}");
    for j in 0..SLOTS {
        room.fig[j].helmet = false;
    }
    // Only the third red one wears a helmet: he is agent 5.
    room.fig[reds[2]].helmet = true;
    let all = drawn(&room, me, &mut s);
    let own = all.contains(&kept_as(5, part::HEAD));
    let first = all.contains(&kept_as(3, part::HEAD_BARE));
    assert!(
        own && !first,
        "agent 5 under a helmet: his own head drawn {own}, the first red agent's bare head drawn {first}"
    );
}

/// Without a helmet, each red figure wears the head of its agent: the
/// first, second and third of the side in the room's list are agents 3,
/// 4 and 5 (`three::agent`), whose heads are three shapes.
#[test]
fn review_0085_the_red_side_wears_three_heads() {
    let (mut room, me, mut s) = scene(3);
    for j in 0..SLOTS {
        room.fig[j].helmet = false;
    }
    let all = drawn(&room, me, &mut s);
    for a in 3..2 * figures::TO_A_SIDE {
        assert!(
            all.contains(&kept_as(a, part::HEAD)),
            "agent {a}'s head is drawn"
        );
    }
}

/// Granskning 0085, fynd 5. Which agent a figure was followed from how
/// many of its side were before it in the room's list: when one of them
/// left, the figures after it were drawn in other clothes at once, in the
/// middle of a round. Rättat så: the place in the list says which agent
/// (`figures::agent_of`, byggagenten), and when the first red figure
/// leaves, every other red figure keeps the chest it wore.
#[test]
fn review_0085_a_figure_keeps_its_clothes_when_one_before_it_leaves() {
    let (mut room, me, mut s) = scene(3);
    let reds = of_side(&room, 1);
    assert!(reds.len() >= 3);
    for &j in &reds[3..] {
        room.fig[j].present = false;
    }
    let chest = |j: usize| kept_as(crate::figures::agent_of(1, j), part::CHEST);
    let before = drawn(&room, me, &mut s);
    for &j in &reds[..3] {
        assert!(before.contains(&chest(j)), "red figure {j}");
    }
    room.fig[reds[0]].present = false;
    let after = drawn(&room, me, &mut s);
    for &j in &reds[1..3] {
        assert!(
            after.contains(&chest(j)),
            "red figure {j} keeps its clothes"
        );
    }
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

/// Granskning 0085, fynd 1. Each part was thinned to a number of
/// triangles (`figsdf.reduce`), with every corner on a border between two
/// stuffs held where it is and no bound on how far the surface may go
/// from the field: the boot's shaft, an upright of 0.045 m radius from the
/// ankle up to 0.18 m, was one corner at its top and the boot a spike; the
/// shin under a knee pad had a handful of corners on one side below the
/// pad. Every boot has its shaft about the ankle, and every shin its calf
/// all round, from the knee to the boot: the part's surface crosses the
/// height on all four sides, out from the axis.
///
/// Rättat så: the thinning stops where the cheapest collapse left would
/// move the surface more than 1.6 cells on the mean, and the generator
/// holds every triangle within 12 mm of the field (byggagenten). The test
/// asked for corners in each band; a straight side between two rounds of
/// corners is as true to the field, so it asks where the surface crosses
/// the middle of each band.
#[test]
fn review_0085_every_boot_has_its_shaft_and_every_shin_its_calf() {
    // Where the edges of `m`'s triangles cross the height `y`.
    let cut = |m: &Model, y: f32| -> Vec<[f32; 3]> {
        let mut out = Vec::new();
        for t in m.indices.chunks_exact(3) {
            for k in 0..3 {
                let (p, q) = (
                    m.positions[usize::from(t[k])],
                    m.positions[usize::from(t[(k + 1) % 3])],
                );
                if (p[1] - y) * (q[1] - y) < 0.0 {
                    let f = (y - p[1]) / (q[1] - p[1]);
                    out.push([p[0] + (q[0] - p[0]) * f, y, p[2] + (q[2] - p[2]) * f]);
                }
            }
        }
        out
    };
    let mut wrong = Vec::new();
    for a in 0..AGENTS {
        // The shaft: all round the ankle, 6 and 10 cm up, out from its
        // axis (0, z = -0.005) by 3 cm or more.
        let boot = models::figure_part(part::BOOT, a);
        for y in [0.06f32, 0.10] {
            let ring: Vec<[f32; 3]> = cut(&boot, y)
                .into_iter()
                .filter(|q| libm::hypotf(q[0], q[2] + 0.005) > 0.03)
                .collect();
            let sides = [
                ring.iter().any(|q| q[0] > 0.02),
                ring.iter().any(|q| q[0] < -0.02),
                ring.iter().any(|q| q[2] > 0.015),
                ring.iter().any(|q| q[2] < -0.025),
            ];
            if sides.iter().any(|s| !s) {
                wrong.push(alloc::format!(
                    "agent {a}'s boot {y} m up: {} crossings, sides {sides:?}",
                    ring.len()
                ));
            }
        }
        // The calf: on all four sides of the shin every 5 cm from 17.5 to
        // 37.5 cm under the knee.
        let shin = models::figure_part(part::SHIN, a);
        for k in 0..5 {
            let y = -0.175 - 0.05 * k as f32;
            let band = cut(&shin, y);
            let sides = [
                band.iter().any(|q| q[0] > 0.025),
                band.iter().any(|q| q[0] < -0.025),
                band.iter().any(|q| q[2] > 0.025),
                band.iter().any(|q| q[2] < -0.025),
            ];
            if sides.iter().any(|s| !s) {
                wrong.push(alloc::format!(
                    "agent {a}'s shin at {y:.3} m: {} crossings, sides {sides:?}",
                    band.len()
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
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

// ---- the file of figures ----

/// `res/figurer.vyf` reads to its end and no further: its head, the
/// table of which shape each agent's part is, and each shape's corners
/// and triangles; every shape is worn by an agent, every triangle's
/// corners are its shape's, and every stuff is one the page colours.
/// (`figures` reads it without a check of its own: it is built into the
/// page, and this holds it.)
#[test]
fn review_0085_the_figures_file_reads_to_its_end() {
    let b: &[u8] = include_bytes!("../res/figurer.vyf");
    // (Since granskning 0087, fynd 1, "VYF2": each shape twice, near and
    // as seen from far off, the far ones after the near ones; the table
    // names the near ones, and a far one is worn with its near one.)
    assert_eq!(&b[..4], b"VYF2");
    let (shapes, agents, parts) = (usize::from(b[4]), usize::from(b[5]), usize::from(b[6]));
    assert_eq!((agents, parts), (AGENTS, part::PARTS));
    assert_eq!(shapes % 2, 0);
    let table = &b[7..7 + agents * parts];
    let mut worn = alloc::vec![false; shapes];
    for &s in table {
        assert!(usize::from(s) < shapes / 2, "shape {s} of {shapes}");
        worn[usize::from(s)] = true;
        worn[usize::from(s) + shapes / 2] = true;
    }
    assert!(worn.iter().all(|&w| w), "a shape nobody wears");
    let u16_at = |at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
    let mut at = 7 + agents * parts;
    for k in 0..shapes {
        let (nv, nt) = (u16_at(at), u16_at(at + 2));
        at += 4;
        for i in 0..nv {
            let stuff = usize::from(b[at + i * 14 + 12]);
            assert!(stuff < figures::stuff::STUFFS, "shape {k}: stuff {stuff}");
        }
        at += nv * 14;
        for i in 0..3 * nt {
            assert!(u16_at(at + 2 * i) < nv, "shape {k}: a corner past its {nv}");
        }
        at += nt * 6;
        assert!(at <= b.len());
    }
    assert_eq!(at, b.len(), "bytes after the last shape");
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
