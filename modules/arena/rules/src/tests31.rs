//! Arena 31: Skärgården, the archipelago of the game of the flag:
//! islands of granite under pines, the sea a hand deep between them
//! (`maps::ARCHIPELAGO`, written by `tools/skargarden.py`).

use crate::flag::Flag;
use crate::geo::{M, P, STAND};
use crate::maps::{look, Map, MAPS, SEA_THEME};
use crate::nav::{Nav, FAR};
use crate::shot::{self, V};
use crate::{mode, Phase, Setup, State, FREEZE, NOBODY, SLOTS};

const T: i32 = M / 10;
const NEVER: i64 = i64::MAX;

fn archipelago() -> (u8, &'static Map) {
    let k = MAPS.iter().position(|m| m.name == "Skärgården").unwrap();
    (k as u8, &MAPS[k])
}

fn m(u: i64) -> f64 {
    u as f64 / f64::from(M)
}

/// Where a figure stands, on a lattice `step` apart: on the floor (the
/// sea), and on each top over it up to three metres (the slabs, the
/// ridge over the cave, the jetty, the boathouse's floor, the steps);
/// not on the cottages' and the boathouse's walls and roofs, nor on the
/// crags and pines, which nobody gets up on.
fn places(map: &Map, step: i32) -> Vec<(P, i32)> {
    let g = map.ground();
    let walls = |p: P, top: i32| {
        map.solids.iter().any(|s| {
            s.z1 == top
                && (s.look == look::FALU || s.look == look::ROOF)
                && s.x0 <= p.0
                && p.0 < s.x1
                && s.y0 <= p.1
                && p.1 < s.y1
        })
    };
    let mut out = Vec::new();
    let mut x = -map.hx + step / 2;
    while x < map.hx {
        let mut y = -map.hy + step / 2;
        while y < map.hy {
            let p = (x, y);
            let mut tops: Vec<i32> = Vec::new();
            for z in [0, M, 2 * M, 3 * M] {
                let top = g.support(p, z);
                if top <= 3 * M && !walls(p, top) && !tops.contains(&top) && g.fits(p, top, STAND) {
                    tops.push(top);
                }
            }
            out.extend(tops.into_iter().map(|t| (p, t)));
            y += step;
        }
        x += step;
    }
    out
}

fn eye(p: P, z: i32) -> V {
    (i64::from(p.0), i64::from(p.1), i64::from(z) + shot::EYE)
}

fn apart(a: P, b: P) -> f64 {
    let (dx, dy) = (m(i64::from(a.0 - b.0)), m(i64::from(a.1 - b.1)));
    (dx * dx + dy * dy).sqrt()
}

fn show(p: (P, i32)) -> String {
    format!(
        "({:.1}, {:.1}, {:.1} up)",
        m(i64::from(p.0 .0)),
        m(i64::from(p.0 .1)),
        m(i64::from(p.1))
    )
}

/// A line of sight: its length in metres and the places at its ends.
type Line = (f64, (P, i32), (P, i32));

/// On the home island where a team begins, and brings the flag.
fn at_home(p: P) -> bool {
    p.0.abs() >= 35 * M && p.1.abs() <= 6 * M
}

/// The owner, 15 December: no one large open place to snipe across;
/// ways like a maze, with open places besides. Between places where a
/// figure stands, eye to eye, every two metres: no line is longer than
/// 32 metres, as on Djungeln, and none of 20 or more reaches the home
/// islands. The longest are printed.
#[test]
fn on_the_archipelago_nobody_looks_far() {
    let (_, map) = archipelago();
    let g = map.ground();
    let all = places(map, 2 * M);
    let mut lines: Vec<Line> = Vec::new();
    for (i, &a) in all.iter().enumerate() {
        for &b in &all[i + 1..] {
            let d = apart(a.0, b.0);
            if d >= 20.0 && shot::clear(&g, eye(a.0, a.1), eye(b.0, b.1)) {
                lines.push((d, a, b));
            }
        }
    }
    lines.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    std::println!(
        "{} solids, {} places; {} lines of 20 m or more",
        map.solids.len(),
        all.len(),
        lines.len()
    );
    for (d, a, b) in lines.iter().take(10) {
        std::println!("{d:.1} m: {} - {}", show(*a), show(*b));
    }
    let (d, a, b) = lines[0];
    assert!(d <= 32.0, "{d:.1} m from {} to {}", show(a), show(b));
    if let Some((d, a, b)) = lines.iter().find(|l| at_home(l.1 .0) || at_home(l.2 .0)) {
        panic!(
            "{d:.1} m onto a home island, from {} to {}",
            show(*a),
            show(*b)
        );
    }
}

/// The map is the flag's, on the sea: its floor and slopes as the theme
/// has them, and nothing on it breaks. Each team begins on its home
/// island, a metre up, where it buys and brings the flag; the flag
/// stands in the middle on its skerry, a step up (thirty centimetres),
/// clear of the cairns about it.
#[test]
fn the_archipelago_is_the_flag_s_on_the_sea() {
    let (_, map) = archipelago();
    assert!(map.plays(mode::FLAG) && !map.plays(mode::OUT) && !map.plays(mode::ZONES));
    assert_eq!(map.theme, SEA_THEME);
    assert!(map.breaks.is_empty() && map.unbuilt == 0);
    assert!(map.solids.len() <= 512, "the bots' lattice takes 512");
    let g = map.ground();
    for team in 0..2u8 {
        for k in 0..5 {
            let p = map.spawn(team, k);
            let b = g.stand(p, map.spawn_z);
            assert_eq!(b.z, M, "team {team} begins a metre up at {p:?}");
            assert!(map.may_buy(team, p));
            assert!(g.fits(p, b.z, STAND));
        }
    }
    let home = map.zones[0];
    assert_eq!(home, (0, 0));
    assert_eq!(g.stand(home, 0).z, 3 * M / 10);
    assert!(g.fits(home, 3 * M / 10, STAND));
}

/// The bots walk every way of it: from each start to every spot, to the
/// flag and to the other start, and from the flag back to both starts.
/// The squares each way takes are printed.
#[test]
fn the_bots_walk_every_way_of_the_archipelago() {
    let (k, map) = archipelago();
    let mut nav = Box::new(Nav::new());
    nav.build_for(k, map);
    let flag = map.zone_spot(0);
    let mut far = Vec::new();
    for team in 0..2u8 {
        let p = map.spawn(team, 2);
        for spot in 0..2 * map.spots.len() {
            let d = nav.distance(p, spot);
            assert!(d < FAR, "team {team} reaches spot {spot}");
        }
        let d = nav.distance(p, flag);
        assert!(d < FAR, "team {team} reaches the flag");
        far.push(d);
    }
    // The home islands are the spots 0 and 6, the first and its turned.
    let n = map.spots.len();
    for home in [0, n] {
        let d = nav.distance((0, 0), home);
        assert!(d < FAR, "from the flag to spot {home}");
        far.push(d);
    }
    std::println!("squares from the starts to the flag, and from the flag home: {far:?}");
    // (As far but for the square a start's middle falls in, which the
    // lattice takes on the side of +x and +y.)
    assert!(
        far[0].abs_diff(far[1]) <= 2,
        "both starts are as far from the flag"
    );
}

fn setup() -> Setup {
    Setup {
        mode: mode::FLAG,
        map: archipelago().0,
        bots: 1,
        fill: true,
        takeover: true,
    }
}

/// A bot takes the flag and brings it home: from its start, the person
/// out of the way, the flag in the middle and at each spot of the bots'
/// ways (where they go, and so where a flag falls), given 40 s to take
/// it and 60 s to bring it home.
#[test]
fn a_bot_brings_the_flag_home_across_the_archipelago() {
    let (_, map) = archipelago();
    let mut at: Vec<(P, i32)> = vec![((0, 0), 3 * M / 10)];
    let g = map.ground();
    for side in 0..2u8 {
        for &(x, y) in map.spots {
            let p = if side == 0 { (x, y) } else { (-x, -y) };
            at.push((p, g.stand(p, 0).z));
        }
    }
    let (mut took, mut home) = (Vec::new(), Vec::new());
    let mut bad = Vec::new();
    for (n, &(p, z)) in at.iter().enumerate() {
        let mut s = State::new();
        s.open(31_000 + n as u64);
        let a = s.join_with(b"Ett", Some(setup())).unwrap();
        assert_eq!(s.the_map().name, "Skärgården");
        let bot = (0..SLOTS)
            .find(|&i| s.fig[i].present && s.fig[i].bot)
            .unwrap();
        s.advance(s.round_t0 + FREEZE + 200);
        assert_eq!(s.phase, Phase::Play);
        s.fig[a].alive = false;
        s.fig[a].back_at = NEVER;
        let t0 = s.t;
        s.flag = Flag {
            p: (p.0, p.1, z),
            by: NOBODY,
            since: t0,
        };
        while s.flag.by == NOBODY && s.t < t0 + 40_000 {
            s.advance(s.t + 100);
            s.flag.since = s.t;
        }
        let q = s.fig[bot].pos(s.t);
        let where_ = format!(
            "({}, {}), the bot at ({}, {})",
            p.0 / T,
            p.1 / T,
            q.0 / T,
            q.1 / T
        );
        if usize::from(s.flag.by) != bot {
            bad.push(format!("{where_}: not taken"));
            continue;
        }
        took.push(s.t - t0);
        let taken = s.t;
        while s.phase == Phase::Play && s.t < taken + 60_000 {
            s.advance(s.t + 100);
        }
        if s.winner == s.fig[bot].team {
            home.push(s.t - taken);
        } else {
            bad.push(format!("{where_}: taken, not home"));
        }
    }
    std::println!("taken in {took:?} ms, home in {home:?} ms");
    assert!(bad.is_empty(), "{bad:#?}");
}

/// Nobody gets stuck in the sea between the cliffs: from every place a
/// figure gets to from the starts, by running, jumping and climbing, it
/// gets to where it takes the flag and to each start (as on Gården,
/// granskning 0103).
#[test]
fn from_every_place_of_the_archipelago_the_flag_and_both_starts_are_reached() {
    let (_, map) = archipelago();
    let home = (0, 0);
    let fz = map.ground().stand(home, 0).z;
    let r = crate::review_0103::reach(map, true);
    let near_flag = |k: &(i32, i32, i32), p: P| {
        crate::geo::dist2(p, home) <= i64::from(crate::flag::REACH).pow(2)
            && (k.2 - fz).abs() <= crate::flag::REACH_UP
    };
    let mut tops: Vec<i32> = r.at.keys().map(|k| k.2 * 100 / M).collect();
    tops.sort_unstable();
    tops.dedup();
    std::println!("{} places; heights stood at (cm): {tops:?}", r.at.len());
    // Nobody stands on the crags, the pines or the roofs: the highest
    // place is the ridge over the cave, three metres up (with the
    // cottage's walls of 4.6 m two metres and more over Mellanön, and the
    // crags of 4.5 m 2.5 m and more over what is beside them).
    let most = r.at.keys().map(|k| k.2).max().unwrap();
    assert!(most <= 3 * M, "{} cm", most * 100 / M);
    // (A place where a run or a jump ended with the figure's side over a
    // higher step, which is not where it stays: the next millisecond it
    // stands on the step. `reach` takes no move from it.)
    let g = map.ground();
    let stays = |k: &(i32, i32, i32), p: P| g.stand(p, k.2).z == k.2;
    let mut bad = Vec::new();
    let to_flag = r.back_from(near_flag);
    for (k, p) in r.at.iter().filter(|(k, p)| stays(k, **p)) {
        if !to_flag.contains(k) {
            bad.push(format!(
                "({}, {}) {} cm: not to the flag",
                p.0 / T,
                p.1 / T,
                k.2 * 100 / M
            ));
        }
    }
    for side in 0..2u8 {
        let to_start = r.back_from(|_, p| map.may_buy(side, p));
        for (k, p) in r.at.iter().filter(|(k, p)| stays(k, **p)) {
            if !to_start.contains(k) {
                bad.push(format!(
                    "({}, {}) {} cm: not to start {side}",
                    p.0 / T,
                    p.1 / T,
                    k.2 * 100 / M
                ));
            }
        }
    }
    bad.sort();
    bad.truncate(40);
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The four cairns about the flag are props, which the page draws as
/// piles of stones: each one solid of granite 1.5 by 1.5 metres and 2.4
/// high, standing on the skerry; and no other solid is a prop's.
#[test]
fn the_cairns_are_drawn_as_piles_of_stones() {
    let (_, map) = archipelago();
    assert_eq!(map.props.len(), 4);
    for p in map.props {
        assert_eq!((p.kind, p.solids), (crate::maps::prop::CAIRN, 1), "{p:?}");
        let s = &map.solids[usize::from(p.first)];
        assert_eq!(s.look, look::GRANITE, "{p:?}");
        assert_eq!(
            (s.x1 - s.x0, s.y1 - s.y0, s.z0, s.z1),
            (3 * M / 2, 3 * M / 2, 0, 12 * M / 5),
            "{p:?}"
        );
        // Within three metres of the flag.
        let (mx, my) = ((s.x0 + s.x1) / 2, (s.y0 + s.y1) / 2);
        assert!(mx.abs() <= 3 * M && my.abs() <= 3 * M, "{p:?}");
    }
    // Half of them turned from the other half.
    let mut at: Vec<(i32, i32)> = map
        .props
        .iter()
        .map(|p| {
            let s = &map.solids[usize::from(p.first)];
            (s.x0, s.y0)
        })
        .collect();
    at.sort_unstable();
    at.dedup();
    assert_eq!(at.len(), 4);
}
