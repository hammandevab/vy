//! Arena 29: Djungeln, the jungle of the zone game, cut into trails and
//! clearings (`maps::JUNGLE_MAP`, written by `tools/djungeln.py`).

use crate::geo::{Ground, M, MANTLE_TOP, P, STAND};
use crate::maps::{look, Map, MAPS};
use crate::mode;
use crate::nav::Nav;
use crate::shot::{self, V};

fn jungle() -> (u8, &'static Map) {
    let k = MAPS.iter().position(|m| m.name == "Djungeln").unwrap();
    (k as u8, &MAPS[k])
}

fn m(u: i64) -> f64 {
    u as f64 / f64::from(M)
}

/// Where a figure stands, on a lattice `step` apart: on the floor, on
/// what a climb from it reaches, and on the huts' floors and walkways
/// and the temple's tiers above that (what stands on something, with a
/// floor of wood or sandstone; not the tops of rocks and walls, which
/// nobody gets up on).
fn places(map: &Map, g: &Ground, step: i32) -> Vec<(P, i32)> {
    let raised = |p: P, top: i32| {
        map.solids.iter().any(|s| {
            s.z0 > 0
                && s.z1 == top
                && (s.look == look::WOOD || s.look == look::SANDSTONE)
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
            for z in [0, MANTLE_TOP, 4 * M] {
                let top = g.support(p, z);
                let ok = top <= MANTLE_TOP || raised(p, top);
                if ok && !tops.contains(&top) && g.fits(p, top, STAND) {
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

/// A line of sight: its length in metres and the places at its ends.
type Line = (f64, (P, i32), (P, i32));

/// In a camp where a team begins.
fn in_camp(p: P) -> bool {
    p.0.abs() > 39 * M && p.1.abs() < 6 * M
}

/// The owner, 15 December: no one large open place to snipe across;
/// ways like a maze, with open places besides. Between places where a
/// figure stands, eye to eye, every two metres: no line is longer than
/// 32 metres, and none of 20 or more reaches into a camp. The longest
/// are printed.
#[test]
fn on_the_jungle_nobody_looks_far() {
    let (_, map) = jungle();
    let g = map.ground();
    let all = places(map, &g, 2 * M);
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
    let show = |p: (P, i32)| {
        format!(
            "({:.1}, {:.1}, {:.1} up)",
            m(i64::from(p.0 .0)),
            m(i64::from(p.0 .1)),
            m(i64::from(p.1))
        )
    };
    std::println!(
        "{} places; {} lines of 20 m or more",
        all.len(),
        lines.len()
    );
    for (d, a, b) in lines.iter().take(10) {
        std::println!("{d:.1} m: {} - {}", show(*a), show(*b));
    }
    let (d, a, b) = lines[0];
    assert!(d <= 32.0, "{d:.1} m from {} to {}", show(a), show(b));
    if let Some((d, a, b)) = lines.iter().find(|l| in_camp(l.1 .0) || in_camp(l.2 .0)) {
        panic!("{d:.1} m into a camp, from {} to {}", show(*a), show(*b));
    }
}

/// The zones are the defenders' to reach first: from each start the
/// ways the bots know to each zone are shorter for those who begin on
/// that half, by more than half; and the attackers have as far to the
/// one as to the other, give or take a fifth, so that neither zone is
/// the one to go for. Both zones lie on the floor, clear of anything.
#[test]
fn the_defenders_reach_the_zones_first_and_both_are_as_far() {
    let (k, map) = jungle();
    assert!(map.plays(mode::ZONES) && !map.plays(mode::OUT));
    let g = map.ground();
    let mut nav = Box::new(Nav::new());
    nav.build_for(k, map);
    let mut far = [[0u32; 2]; 2];
    for (zone, row) in far.iter_mut().enumerate() {
        let c = map.zones[zone];
        assert!(c.0 > 0, "zone {zone} on the defenders' half");
        assert_eq!(g.support(c, 0), 0);
        assert!(g.fits(c, 0, STAND), "zone {zone} is clear");
        let spot = map.zone_spot(zone);
        for team in 0..2u8 {
            let mut most = 0;
            for s in 0..5 {
                let d = nav.distance(map.spawn(team, s), spot);
                assert!(d < crate::nav::FAR, "team {team} reaches zone {zone}");
                most = most.max(u32::from(d));
            }
            row[usize::from(team)] = most;
        }
    }
    std::println!("squares from the starts to the zones, [A, B] x [attackers, defenders]: {far:?}");
    for f in far {
        assert!(2 * f[1] < f[0], "{far:?}");
    }
    let (a, b) = (far[0][0], far[1][0]);
    assert!(5 * a.max(b) <= 6 * a.min(b), "{far:?}");
}
