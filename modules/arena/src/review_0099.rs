//! Granskning 0099 (Arena 24, grenen fraktionskläder): each faction's
//! own agents (`figures`, `three::agent`, `Three::body`, `Three::worn`),
//! tried by someone who did not write them.
//!
//! A test marked `#[ignore = "fynd N"]` fails on the branch as reviewed
//! and shows finding N of `docs/reviews/0099-fraktionsklader.md`; the
//! others hold on it, and hold what the review found to be right.

use crate::client::Client;
use crate::figures::{self, AGENTS, TO_A_FACTION, TO_A_SIDE};
use crate::models::{self, part};
use crate::three::{Air, Eye, Three, View};
use alloc::vec::Vec;
use arena_rules::{faction, wire, State, SLOTS};
use vy_sdk::m3::Model;
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Frame, VyError, Window};

/// The page's scene and nothing else of the page (as in granskning 0085).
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
/// to buy, its teams of `factions`.
fn room(seed: u64, factions: [u8; 2]) -> (State, usize) {
    let mut room = State::new();
    room.open(seed);
    let me = room.join(b"Prov").unwrap();
    room.faction = factions;
    for j in 0..SLOTS {
        room.fig[j].helmet = false;
    }
    (room, me)
}

/// The client told of `room` as the player in `me` sees it.
fn told(room: &State, me: usize) -> Client {
    let mut view = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(room, me as u8, &mut view);
    let mut c = Client::new();
    assert!(c.answer(&view[..n], 10_000, 10_000));
    assert!(c.live);
    c
}

/// The scene of `room` with what `three` has built, every figure drawn
/// near and in view or not; and the models it draws in a frame, each as
/// its triangles and corners.
fn drawn(mut three: Three, room: &State, me: usize) -> Vec<(u64, u64)> {
    three.without_far_parts();
    let eye = Eye {
        at: [0.0, 1.6, 0.0],
        yaw: 0.0,
        pitch: 0.0,
        focal: 400.0 / 0.7536,
        centre: [640.0, 400.0],
    };
    let mut s = Scene {
        three,
        c: told(room, me),
        v: View {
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
        },
    };
    mock::with(|h| h.ops.clear());
    mock::run_frame(&mut s, 16).unwrap();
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

/// Part `p` of agent `a` as the mock keeps a model.
fn kept_as(a: usize, p: usize) -> (u64, u64) {
    let m: Model = models::figure_part(p, a);
    (m.triangles() as u64, m.vertices() as u64)
}

/// Fynd 1. A team of a faction is to wear the faction's two agents "in
/// turn by their places" (`figures::agent_of_faction`, `docs/EXEMPEL.md`).
/// But a team's places are all even or all odd (the rules seat a figure
/// in team `i % 2`), and the agent is chosen by `i % 2`: every figure of
/// the first team wears the faction's first agent and every figure of
/// the second its second. The balaclava, the wild hair, the cowl, the gas
/// mask and the half plate are never seen on the second team, nor the
/// hood, the horns, the circlet, the respirator and the visor on the
/// first; the five `klader-*` images show two figures of one agent.
#[test]
fn review_0099_each_team_wears_both_of_its_faction_s_agents() {
    let mut wrong = Vec::new();
    for a in 0..faction::COUNT {
        for b in 0..faction::COUNT {
            if a == b {
                continue;
            }
            let (room, me) = room(99, [a, b]);
            let c = told(&room, me);
            for team in 0..2u8 {
                let mut worn: Vec<usize> = (0..SLOTS)
                    .filter(|&i| c.world.fig[i].present && c.world.fig[i].team() == team)
                    .map(|i| crate::three::agent(&c, i))
                    .collect();
                assert!(worn.len() >= 3, "team {team}: {worn:?}");
                worn.sort_unstable();
                worn.dedup();
                if worn.len() != TO_A_FACTION {
                    wrong.push((a, b, team, worn));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "(team 0's faction, team 1's, the team, the agents it wears): {wrong:?}"
    );
}

/// Fynd 2. Until a faction's agents are built, `Three::body` draws them
/// as the faction's first, and before that as agent 0, the blue side's
/// first, whatever the figure's team. When the page comes into a room,
/// its map up but not yet the factions' parts (they come after the
/// grenades, `Three::worn`), both teams are drawn in the same clothes:
/// before the branch the red team wore the red side's first agent there
/// (agent 3, whose parts come with the map, `three::first_parts`). Here no
/// figure of the second team is to be drawn in agent 0's chest.
#[test]
fn review_0099_the_other_team_is_not_drawn_in_the_blue_side_s_clothes_while_its_own_load() {
    // Agent 0's chest is a shape no other agent wears, and of a size no
    // other chest has, so the mock tells it apart.
    for a in 1..AGENTS {
        assert_ne!(
            kept_as(a, part::CHEST),
            kept_as(0, part::CHEST),
            "agent {a}"
        );
    }
    mock::reset();
    crate::skar_tests::hand_over();
    let (room, me) = room(99, [faction::MAGES, faction::CYBORGS]);
    let map = usize::from(room.map);
    let mut three = Three::new();
    while !three.ready(map) {
        assert!(three.build(map, true).unwrap());
    }
    let mine = room.fig[me].team;
    let (mates, others) =
        (0..SLOTS)
            .filter(|&j| j != me && room.fig[j].present)
            .fold((0, 0), |(m, o), j| {
                if room.fig[j].team == mine {
                    (m + 1, o)
                } else {
                    (m, o + 1)
                }
            });
    assert!(mine == 0 && others >= 3, "{mine} {others}");
    let all = drawn(three, &room, me);
    let blue = all
        .iter()
        .filter(|&&m| m == kept_as(0, part::CHEST))
        .count();
    let red = all
        .iter()
        .filter(|&&m| m == kept_as(TO_A_SIDE, part::CHEST))
        .count();
    assert!(
        blue <= mates,
        "{blue} figures drawn in agent 0's chest, {mates} of the player's team and {others} of the other; {red} in agent 3's"
    );
}

/// What the order of building comes to with the factions (`Three::worn`):
/// the map and the grenades are up in as many frames as with none, and
/// so the page comes into a room as soon as before; the match's two
/// factions then take at most 48 frames more before the sounds begin,
/// and nothing is built twice. But what nobody wears comes first (fynd
/// 3): in a game of two teams the six's other parts before the match's
/// factions, and the match's factions' parts as seen from far off after
/// the six's and others'; where nobody is of a faction, the ten
/// factions' agents before the six's parts as seen from far off.
#[test]
fn review_0099_the_factions_come_after_the_map_and_the_grenades() {
    /// The frames until the map is up, the grenades, the factions, and
    /// everything the map and every map need; and where in the order of
    /// the uploads each agent's head came.
    fn frames(worn: [u8; 2], map: usize) -> ([u32; 4], Vec<usize>) {
        mock::reset();
        crate::skar_tests::hand_over();
        let mut t = Three::new();
        t.worn = worn;
        let mut at = [None; 4];
        let mut n = 0;
        loop {
            let ready = t.ready(map);
            let nades = ready && t.nades_ready();
            let worn = nades && t.worn_ready();
            for (k, now) in [ready, nades, worn].into_iter().enumerate() {
                if now && at[k].is_none() {
                    at[k] = Some(n);
                }
            }
            if !t.build(map, false).unwrap() {
                break;
            }
            n += 1;
        }
        at[3] = Some(n);
        // (The mock's ids go up with each upload, and no two agents'
        // heads are of one size, near or far.)
        let order: Vec<(u64, u64)> =
            mock::with(|h| h.models.values().map(|m| (m.1, m.2)).collect());
        let far_as = |a: usize| {
            let b = figures::figure_bytes(a, part::HEAD, true);
            let n = |k: usize| u64::from(u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]));
            (n(4) / 3, n(0))
        };
        let heads = (0..AGENTS)
            .map(|a| kept_as(a, part::HEAD))
            .chain((0..AGENTS).map(far_as))
            .map(|m| order.iter().position(|&o| o == m).unwrap())
            .collect();
        (at.map(|a| a.unwrap()), heads)
    }
    let map = 0;
    let (none, heads) = frames([faction::NONE; 2], map);
    std::println!(
        "no factions: map up after {} frames, grenades {}, all {}",
        none[0],
        none[1],
        none[3]
    );
    assert_eq!(none[1], none[2]);
    // Where nobody is of a faction (the last one standing), the ten
    // factions' agents, whom nobody wears there, came before the six's
    // parts as seen from far off (fynd 3): those waited for them.
    // Rättat så: the six's far off first (byggagenten).
    let six_far = (0..2 * TO_A_SIDE).map(|a| heads[AGENTS + a]).max().unwrap();
    let factions_near = (2 * TO_A_SIDE..AGENTS).map(|a| heads[a]).max().unwrap();
    let uploads: usize = (2 * TO_A_SIDE..AGENTS)
        .map(|a| {
            (0..part::PARTS)
                .filter(|&p| {
                    p != part::HEAD_BARE
                        || figures::shape_of(a, part::HEAD_BARE) != figures::shape_of(a, part::HEAD)
                })
                .count()
        })
        .sum();
    std::println!(
        "  the six's far heads by the {}th upload, after the factions' {uploads} near parts (their heads by the {}th)",
        six_far + 1,
        factions_near + 1
    );
    assert!(six_far < factions_near);
    let mut most = 0;
    for a in 0..faction::COUNT {
        let b = (a + 2) % faction::COUNT;
        let (with, heads) = frames([a, b], map);
        std::println!(
            "factions {a} and {b}: map up after {}, grenades {}, the factions {}, all {}",
            with[0],
            with[1],
            with[2],
            with[3]
        );
        // The map and the grenades as soon as without, and nothing more.
        assert_eq!((with[0], with[1], with[3]), (none[0], none[1], none[3]));
        most = most.max(with[2] - with[1]);
        // The match's factions before the others; and the six's other
        // agents, whom nobody wears in a game of two teams, after them
        // (they came before them: fynd 3, rättat).
        let of = |f: u8| 2 * TO_A_SIDE + usize::from(f) * TO_A_FACTION;
        let worn: Vec<usize> = [a, b]
            .into_iter()
            .flat_map(|f| of(f)..of(f) + TO_A_FACTION)
            .collect();
        let first_worn = worn.iter().map(|&w| heads[w]).min().unwrap();
        for other in (2 * TO_A_SIDE..AGENTS).filter(|o| !worn.contains(o)) {
            assert!(heads[other] > first_worn, "agent {other}");
        }
        for six in [1, 2, 4, 5] {
            assert!(heads[six] > first_worn, "agent {six}");
        }
        // As seen from far off, the match's factions' come with their
        // near parts, before the six's (they came after them: fynd 3,
        // rättat). Until then a figure of them far off is drawn with its
        // near parts.
        let far = |a: usize| heads[AGENTS + a];
        let last_far = worn.iter().map(|&w| far(w)).max().unwrap();
        std::println!(
            "  the match's agents' near heads uploaded {}th to {}th, their far heads by the {}th; the six's far heads by the {}th",
            first_worn + 1,
            worn.iter().map(|&w| heads[w]).max().unwrap() + 1,
            last_far + 1,
            (0..2 * TO_A_SIDE).map(far).max().unwrap() + 1
        );
        assert!((0..2 * TO_A_SIDE).all(|s| far(s) > last_far));
    }
    // Two agents of each of two factions: at most twelve parts each.
    std::println!("the match's factions hold the sounds back {most} frames at most");
    assert!(most <= 4 * part::PARTS as u32, "{most}");
}

/// What the page holds of the agents once everything is built: every
/// agent's parts near and from far off, against the 64 MiB a page may
/// hold in models (SPEC-D.4.4), and the whole of what it builds.
#[test]
fn review_0099_what_the_agents_hold_of_the_models_room() {
    mock::reset();
    crate::skar_tests::hand_over();
    let mut t = Three::new();
    while t.build(0, true).unwrap() {}
    let (bytes, count) =
        mock::with(|h| (h.models.values().map(|m| m.0).sum::<u64>(), h.models.len()));
    let mut agents = 0u64;
    for a in 0..AGENTS {
        for p in 0..part::PARTS {
            if p == part::HEAD_BARE
                && figures::shape_of(a, part::HEAD_BARE) == figures::shape_of(a, part::HEAD)
            {
                continue;
            }
            agents += figures::figure_bytes(a, p, false).len() as u64;
            agents += figures::figure_bytes(a, p, true).len() as u64;
        }
    }
    let of_six: u64 = (0..2 * TO_A_SIDE)
        .flat_map(|a| (0..part::PARTS).map(move |p| (a, p)))
        .filter(|&(a, p)| {
            p != part::HEAD_BARE
                || figures::shape_of(a, part::HEAD_BARE) != figures::shape_of(a, part::HEAD)
        })
        .map(|(a, p)| {
            (figures::figure_bytes(a, p, false).len() + figures::figure_bytes(a, p, true).len())
                as u64
        })
        .sum();
    let mib = |b: u64| b as f64 / 1_048_576.0;
    std::println!(
        "every model built: {count} models, {:.1} MiB of 64; the agents' {:.1} MiB (the six's {:.1})",
        mib(bytes),
        mib(agents),
        mib(of_six)
    );
    assert!(bytes < 48 * 1_048_576, "{bytes}");
}
