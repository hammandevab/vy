//! Granskning 0107 (Arena 29, grenen djungeln): Djungeln, a jungle of
//! trails and clearings for the zone game, tried by someone who did not
//! write it. A test marked `#[ignore = "fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0107-djungeln.md`; the
//! others hold on it, and those that measure print what they found.

use crate::geo::{Ground, Solid, DUCK, M, MANTLE_TOP, P, STAND, STEP};
use crate::maps::{look, Map, MAPS, ZONE_TOP};
use crate::nav::Nav;
use crate::shot::{self, V};
use crate::weapons;
use crate::{hap, mix, mode, nade, Hap, Input, Phase, Setup, State, SLOTS};

const NEVER: i64 = i64::MAX;

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

fn djungeln() -> u8 {
    MAPS.iter().position(|m| m.name == "Djungeln").unwrap() as u8
}

fn jungle() -> &'static Map {
    &MAPS[usize::from(djungeln())]
}

fn setup(fill: bool, takeover: bool) -> Setup {
    Setup {
        mode: mode::ZONES,
        map: djungeln(),
        bots: 1,
        fill,
        takeover,
    }
}

/// A room of the zone game on Djungeln with `people` people and no bots,
/// in the time to buy.
fn room_of(people: usize, seed: u64) -> State {
    let mut s = State::new();
    s.open(seed);
    s.join_with(b"P0", Some(setup(false, false))).unwrap();
    for k in 1..people {
        s.join(format!("P{k}").as_bytes()).unwrap();
    }
    assert_eq!(s.map, djungeln());
    s
}

fn play(s: &mut State) {
    s.advance(s.round_t0 + crate::FREEZE + 200);
    assert_eq!(s.phase, Phase::Play);
}

/// The happenings since `from` (a `hap_seq`), as many as the room keeps.
fn haps_since(s: &State, from: u32) -> Vec<Hap> {
    let n = (s.hap_seq.wrapping_sub(from) as usize).min(crate::HAPS);
    (0..n)
        .map(|k| s.haps[(s.hap_seq as usize - n + k) % crate::HAPS])
        .collect()
}

fn seq(s: &State, i: usize) -> u16 {
    s.fig[i].ack.wrapping_add(1)
}

fn m(v: i64) -> f64 {
    v as f64 / f64::from(M)
}

fn at(x: f64, y: f64) -> P {
    (
        (x * f64::from(M)).round() as i32,
        (y * f64::from(M)).round() as i32,
    )
}

/// Metres up in units.
fn up(z: f64) -> i32 {
    (z * f64::from(M)).round() as i32
}

fn knife_speed() -> f64 {
    f64::from(weapons::get(weapons::KNIFE).speed) * 1000.0 / f64::from(M)
}

// ---- The plan --------------------------------------------------------------

/// The places of the plan (`tools/djungeln.py`) on the first team's half,
/// the attackers' in the zone game, in metres: the first that holds a
/// point names it. The second team's, the defenders', are the same turned
/// half a turn and named with " (f)"; the middle is both teams'.
const PLAN: [(&str, f64, f64, f64, f64); 14] = [
    ("mitten", -11.0, -9.0, 11.0, 9.0),
    ("lägret", -48.0, -6.0, -39.0, 6.0),
    ("byn", -48.0, 21.0, -28.0, 40.0),
    ("templet", -48.0, -40.0, -26.0, -21.0),
    ("stigen till byn", -48.0, 6.0, -37.0, 21.0),
    ("stigen till templet", -48.0, -21.0, -37.0, -6.0),
    ("byn-fickan", -36.0, 8.0, -23.0, 21.0),
    ("templet-fickan", -36.0, -21.0, -23.0, -8.0),
    ("fickan", -39.0, -8.0, -22.0, 8.0),
    ("fickan-mitten", -22.0, -8.0, -11.0, 8.0),
    ("byn-floden", -28.0, 21.0, -18.0, 33.0),
    ("templet-ravinen", -26.0, -30.0, -16.0, -21.0),
    ("floden", -18.0, 9.0, 0.0, 40.0),
    ("ravinen", -18.0, -40.0, 0.0, -9.0),
];

/// The place of the plan a point is in.
fn region(p: P) -> String {
    let (x, y) = (m(i64::from(p.0)), m(i64::from(p.1)));
    let (x, y, theirs) = if x > 0.0 {
        (-x, -y, true)
    } else {
        (x, y, false)
    };
    for (name, x0, y0, x1, y1) in PLAN {
        if x0 <= x && x < x1 && y0 <= y && y < y1 {
            return if theirs && name != "mitten" {
                format!("{name} (f)")
            } else {
                name.to_string()
            };
        }
    }
    "?".to_string()
}

fn show(p: (P, i32)) -> String {
    format!(
        "({:.1}, {:.1}{}) {}",
        m(i64::from(p.0 .0)),
        m(i64::from(p.0 .1)),
        if p.1 > 0 {
            format!(", {:.1} upp", m(i64::from(p.1)))
        } else {
            String::new()
        },
        region(p.0)
    )
}

/// The huts' floors and the walkways between them on the first team's
/// half (x0, y0, x1, y1 in metres; 2.5 m up), as `tools/djungeln.py`
/// lays them: the stair goes up to the third of its `huts`, the one by
/// the trail from the pocket.
const HUTS: [(&str, f64, f64, f64, f64); 5] = [
    ("hydda 1 (väster)", -44.0, 31.0, -39.0, 35.0),
    ("hydda 2 (öster)", -35.0, 31.0, -30.0, 35.0),
    ("hydda 3 (vid trappan)", -33.0, 23.0, -28.0, 27.0),
    ("gången hydda 1-2", -39.0, 33.0, -35.0, 34.5),
    ("gången hydda 3-2", -31.0, 27.0, -29.5, 31.0),
];

// ---- Where a figure gets -----------------------------------------------------

/// The lattice the places are worked out on: a quarter of a metre.
const Q: i32 = M / 4;

/// Where a figure gets to from where the teams begin, on a lattice a
/// quarter of a metre apart: walking (a step up at most, down anywhere),
/// ducking under what is low, and climbing (an edge up to
/// [`MANTLE_TOP`] over its feet, with room over its head to rise); no
/// jump across a gap. For each point the heights its feet are at.
struct Reach {
    nx: usize,
    ny: usize,
    hx: i32,
    hy: i32,
    levels: Vec<Vec<i32>>,
}

impl Reach {
    fn point(&self, i: usize, j: usize) -> P {
        (
            -self.hx + Q / 2 + i as i32 * Q,
            -self.hy + Q / 2 + j as i32 * Q,
        )
    }

    fn index(&self, p: P) -> Option<(usize, usize)> {
        let i = (p.0 + self.hx).div_euclid(Q);
        let j = (p.1 + self.hy).div_euclid(Q);
        (i >= 0 && j >= 0 && (i as usize) < self.nx && (j as usize) < self.ny)
            .then_some((i as usize, j as usize))
    }

    fn of(map: &Map, g: &Ground) -> Reach {
        let nx = (2 * map.hx / Q) as usize;
        let ny = (2 * map.hy / Q) as usize;
        let mut r = Reach {
            nx,
            ny,
            hx: map.hx,
            hy: map.hy,
            levels: vec![Vec::new(); nx * ny],
        };
        let mut queue: Vec<(usize, usize, i32)> = Vec::new();
        for team in 0..2u8 {
            for k in 0..5 {
                let (i, j) = r.index(map.spawn(team, k)).unwrap();
                let z = g.support(r.point(i, j), 0);
                if !r.levels[j * nx + i].contains(&z) {
                    r.levels[j * nx + i].push(z);
                    queue.push((i, j, z));
                }
            }
        }
        while let Some((i, j, z)) = queue.pop() {
            let p = r.point(i, j);
            for (di, dj) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (ni, nj) = (i as i32 + di, j as i32 + dj);
                if ni < 0 || nj < 0 || ni as usize >= nx || nj as usize >= ny {
                    continue;
                }
                let (ni, nj) = (ni as usize, nj as usize);
                let q = r.point(ni, nj);
                let mut to = Vec::new();
                let walk = g.support(q, z);
                if g.fits(q, z.max(walk), DUCK) && g.fits(q, walk, DUCK) {
                    to.push(walk);
                }
                let climb = g.support(q, z + MANTLE_TOP - STEP);
                if climb > z + STEP && g.fits(q, climb, DUCK) && g.fits(p, z, climb - z + DUCK) {
                    to.push(climb);
                }
                for z2 in to {
                    let l = &mut r.levels[nj * nx + ni];
                    if !l.contains(&z2) {
                        l.push(z2);
                        queue.push((ni, nj, z2));
                    }
                }
            }
        }
        r
    }

    /// The places where a figure gets and stands up, `every` points of
    /// the lattice apart.
    fn places(&self, g: &Ground, every: usize) -> Vec<(P, i32)> {
        let mut out = Vec::new();
        for j in (every / 2..self.ny).step_by(every) {
            for i in (every / 2..self.nx).step_by(every) {
                let p = self.point(i, j);
                for &z in &self.levels[j * self.nx + i] {
                    if g.fits(p, z, STAND) {
                        out.push((p, z));
                    }
                }
            }
        }
        out
    }

    fn stands(&self, g: &Ground, p: P, z: i32) -> bool {
        self.index(p).is_some_and(|(i, j)| {
            self.point(i, j) == p
                && self.levels[j * self.nx + i].contains(&z)
                && g.fits(p, z, STAND)
        })
    }
}

fn reach() -> (Ground<'static>, Reach) {
    let map = jungle();
    let g = map.ground();
    let r = Reach::of(map, &g);
    (g, r)
}

/// Whether some place of `r` within the rectangle (metres, on either
/// half) has its feet at `z`.
fn reached_in(r: &Reach, rect: (f64, f64, f64, f64), z: i32, turned: bool) -> usize {
    let (x0, y0, x1, y1) = if turned {
        (-rect.2, -rect.3, -rect.0, -rect.1)
    } else {
        rect
    };
    let mut n = 0;
    for j in 0..r.ny {
        for i in 0..r.nx {
            let p = r.point(i, j);
            let (x, y) = (m(i64::from(p.0)), m(i64::from(p.1)));
            if x0 < x && x < x1 && y0 < y && y < y1 && r.levels[j * r.nx + i].contains(&z) {
                n += 1;
            }
        }
    }
    n
}

/// Fynd 3. The note: three huts on stilts, "en trappa och gångar mellan
/// dem". The stair goes up to the third hut, by the trail from the
/// pocket; the walkway from it to the second hut meets the third's back
/// wall, which stands from its floor to its thatch across all of the
/// walkway's width, and the walkway from the second to the first goes
/// on from there. Walking, ducking and climbing, a figure gets onto the
/// third hut and nowhere else up there, on either half: the second and
/// first huts and both walkways are out of reach, but by a jump from the
/// stair's top round the corner of the back wall
/// (`review_0107_the_walkway_from_the_hut_by_the_stair`). Held: every hut's
/// floor and every walkway is reached, on both halves.
#[test]
#[ignore = "fynd 3"]
fn review_0107_every_hut_and_walkway_is_reached() {
    let (_, r) = reach();
    let floor = up(2.5);
    let mut rows = Vec::new();
    let mut missing = Vec::new();
    for turned in [false, true] {
        for (name, x0, y0, x1, y1) in HUTS {
            let n = reached_in(&r, (x0, y0, x1, y1), floor, turned);
            let half = if turned {
                "försvararnas"
            } else {
                "anfallarnas"
            };
            rows.push(format!("{half} {name}: {n} punkter nådda"));
            if n == 0 {
                missing.push(format!("{half} {name}"));
            }
        }
    }
    println!("{}", rows.join("\n"));
    assert!(missing.is_empty(), "out of reach: {missing:?}");
}

/// The walkway from the third hut meets its back wall: a figure on the
/// third hut's floor that walks north, at the walkway, stays on the hut;
/// and one put on the walkway walks into the second hut only through a
/// gap as wide as itself, beside the hut's side wall. And whether a jump
/// from the top of the stair, round the corner of the back wall, lands
/// on the walkway: tried from three places, three ways and three turns
/// in the air, running and sprinting. (Green: printed.)
#[test]
fn review_0107_the_walkway_from_the_hut_by_the_stair() {
    let mut s = room_of(2, 5);
    play(&mut s);
    let me = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
    let north = crate::trig::yaw_of(0, 1);
    let east = crate::trig::yaw_of(1, 0);
    let walk = |s: &mut State, yaw: u16, ms: i64, jump: bool, sprint: bool| {
        let q = seq(s, me);
        let t = s.t;
        s.input(
            me,
            Input::Move {
                seq: q,
                t,
                dir: (yaw >> 8) as u8,
                moving: true,
                walking: false,
                duck: false,
                jump,
                sprint,
                slide: false,
            },
        );
        s.advance(s.t + ms);
    };
    // On the third hut's floor, before the walkway, walking north.
    s.place_on(me, at(-30.25, 25.0), up(2.5), north);
    s.advance(s.t + 300);
    walk(&mut s, north, 2_000, false, false);
    let b = s.fig[me].body(s.t);
    println!(
        "from the third hut north, at the walkway, for 2 s: at {}",
        show((b.p, b.z))
    );
    let blocked = b.p.1 < at(0.0, 27.0).1;
    walk(&mut s, north, 1_500, true, false);
    let b = s.fig[me].body(s.t);
    println!("and with a jump: at {}", show((b.p, b.z)));
    // On the walkway, walking north into the second hut, along its west
    // edge and against the side wall.
    let mut into = Vec::new();
    for x in [-30.9, -30.6, -30.3, -29.8] {
        let mut s = room_of(2, 5);
        play(&mut s);
        s.place_on(me, at(x, 29.0), up(2.5), north);
        s.advance(s.t + 300);
        let z0 = s.fig[me].body(s.t).z;
        walk(&mut s, north, 2_000, false, false);
        let b = s.fig[me].body(s.t);
        into.push(format!(
            "x {x}: from {:.2} m up to {}",
            m(i64::from(z0)),
            show((b.p, b.z))
        ));
    }
    println!(
        "on the walkway north into the second hut:\n  {}",
        into.join("\n  ")
    );
    // Jumps from the top of the stair round the corner of the back wall.
    let mut landed = Vec::new();
    let mut tried = 0;
    for (sx, sy) in [(-33.6, 26.6), (-33.5, 26.9), (-33.8, 26.95)] {
        for first in [
            crate::trig::yaw_of(0, 1),
            crate::trig::yaw_of(1, 4),
            crate::trig::yaw_of(1, 2),
        ] {
            for turn_after in [100, 200, 300] {
                for sprint in [false, true] {
                    tried += 1;
                    let mut s = room_of(2, 5);
                    play(&mut s);
                    s.place_on(me, at(sx, sy), up(2.5), north);
                    s.advance(s.t + 300);
                    if s.fig[me].body(s.t).z != up(2.5) {
                        continue;
                    }
                    walk(&mut s, first, turn_after, true, sprint);
                    walk(&mut s, east, 50, false, sprint);
                    for _ in 0..30 {
                        if !s.fig[me].body(s.t).air {
                            break;
                        }
                        s.advance(s.t + 50);
                    }
                    let b = s.fig[me].body(s.t);
                    let (x, y) = (m(i64::from(b.p.0)), m(i64::from(b.p.1)));
                    if b.z == up(2.5) && y > 27.2 && x > -31.5 {
                        landed.push(format!(
                            "from ({sx}, {sy}), first {first}, east after {turn_after} ms, sprint {sprint}: {}",
                            show((b.p, b.z))
                        ));
                    }
                }
            }
        }
    }
    println!(
        "jumps from the stair's top that land on the walkway: {} of {tried}\n  {}",
        landed.len(),
        landed.join("\n  ")
    );
    assert!(blocked, "the back wall stands across the walkway");
}

/// Where a figure gets up, walking, ducking and climbing: the heights
/// reached and on what; the temple's three tiers and the third hut are
/// reached, and nothing of the jungle, the rocks or the walls of ruin,
/// which nobody is to stand on. (Green: printed.)
#[test]
fn review_0107_where_a_figure_gets_up() {
    let map = jungle();
    let (g, r) = reach();
    let mut tops: Vec<(i32, String, usize)> = Vec::new();
    let mut highest = (0, (0, 0));
    for j in 0..r.ny {
        for i in 0..r.nx {
            let p = r.point(i, j);
            for &z in &r.levels[j * r.nx + i] {
                if z == 0 {
                    continue;
                }
                if z > highest.0 {
                    highest = (z, p);
                }
                // What it stands on.
                let on = map
                    .solids
                    .iter()
                    .find(|s| {
                        s.z1 == z
                            && s.x0 - crate::geo::FIGURE < p.0
                            && p.0 < s.x1 + crate::geo::FIGURE
                            && s.y0 - crate::geo::FIGURE < p.1
                            && p.1 < s.y1 + crate::geo::FIGURE
                    })
                    .map_or(255, |s| s.look);
                let name = match on {
                    look::JUNGLE => "djungel",
                    look::ROCK => "klippa",
                    look::SANDSTONE => "sandsten",
                    look::WOOD => "trä",
                    look::WATER => "vatten",
                    look::LEAVES => "buske",
                    look::HAY => "halm",
                    _ => "annat",
                };
                match tops.iter_mut().find(|t| t.0 == z && t.1 == name) {
                    Some(t) => t.2 += 1,
                    None => tops.push((z, name.to_string(), 1)),
                }
            }
        }
    }
    tops.sort();
    let rows: Vec<String> = tops
        .iter()
        .map(|(z, n, k)| format!("{:.2} m på {n}: {k}", m(i64::from(*z))))
        .collect();
    println!(
        "heights reached (points of a quarter metre):\n  {}\nthe highest: {}",
        rows.join("\n  "),
        show((highest.1, highest.0))
    );
    let standing = r.places(&g, 1).len();
    println!("places where a figure stands up: {standing}");
    assert!(tops.iter().all(|t| t.1 != "djungel" && t.1 != "halm"));
    assert!(tops
        .iter()
        .all(|t| !(t.1 == "klippa" && t.0 > MANTLE_TOP) && t.0 <= up(3.6)));
    // The temple's top tier on both halves, and the third hut.
    for turned in [false, true] {
        assert!(reached_in(&r, (-39.0, -33.0, -35.0, -29.0), up(3.6), turned) > 0);
        assert!(reached_in(&r, (-33.0, 23.0, -28.0, 27.0), up(2.5), turned) > 0);
    }
}

/// One climbs the temple from the court: running at its tiers with a
/// jump now and then, from the floor to the top in a few seconds; and
/// walks over the stream and onto its footbridge without a jump, as fast
/// as on dry ground. (Green: printed.)
#[test]
fn review_0107_the_temple_and_the_stream() {
    let south = crate::trig::yaw_of(0, -1);
    let east = crate::trig::yaw_of(1, 0);
    let north = crate::trig::yaw_of(0, 1);
    let go = |from: P, yaw: u16, ms: i64, jumps: bool| -> (P, i32, i32, i64) {
        let mut s = room_of(2, 7);
        play(&mut s);
        let me = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
        s.place_on(me, from, 0, yaw);
        s.advance(s.t + 300);
        let (t0, mut most, mut top_at) = (s.t, 0, NEVER);
        for k in 0..ms / 100 {
            let q = seq(&s, me);
            let t = s.t;
            s.input(
                me,
                Input::Move {
                    seq: q,
                    t,
                    dir: (yaw >> 8) as u8,
                    moving: true,
                    walking: false,
                    duck: false,
                    jump: jumps && k % 5 == 0,
                    sprint: false,
                    slide: false,
                },
            );
            s.advance(s.t + 100);
            let b = s.fig[me].body(s.t);
            if !b.air && b.z > most {
                most = b.z;
                top_at = s.t - t0;
            }
        }
        let b = s.fig[me].body(s.t);
        (b.p, b.z, most, top_at)
    };
    // The temple of the first half from the court before it, south.
    let (p, z, most, when) = go(at(-37.0, -24.5), south, 4_000, true);
    println!(
        "at the temple, running south with a jump each half second: at {} after 4 s; highest stood on {:.2} m, at {} ms",
        show((p, z)),
        m(i64::from(most)),
        when
    );
    assert_eq!(most, up(3.6), "on the top tier");
    // Along the stream, east, and the same on dry ground in the middle.
    let (p, z, most, _) = go(at(-17.4, 28.5), east, 3_000, false);
    let wet = m(i64::from(p.0)) + 17.4;
    println!(
        "along the stream east for 3 s: at {} ({wet:.1} m), highest {:.2} m",
        show((p, z)),
        m(i64::from(most))
    );
    let (p2, _, _, _) = go(at(-10.5, -8.0), east, 3_000, false);
    let dry = m(i64::from(p2.0)) + 10.5;
    println!("on the middle's floor east for 3 s: {dry:.1} m");
    // Over the footbridge, north.
    let (p, z, most, _) = go(at(-9.5, 25.0), north, 2_000, false);
    println!(
        "over the footbridge north for 2 s: at {}, highest {:.2} m",
        show((p, z)),
        m(i64::from(most))
    );
    assert!(m(i64::from(p.1)) > 31.0);
    assert!(wet >= dry - 0.5, "{wet} {dry}");
}

// ---- Lines of sight ----------------------------------------------------------

fn eye(p: P, z: i32) -> V {
    (i64::from(p.0), i64::from(p.1), i64::from(z) + shot::EYE)
}

fn apart(a: P, b: P) -> f64 {
    let (dx, dy) = (m(i64::from(a.0 - b.0)), m(i64::from(a.1 - b.1)));
    (dx * dx + dy * dy).sqrt()
}

fn sees(g: &Ground, a: (P, i32), b: (P, i32)) -> bool {
    shot::clear(g, eye(a.0, a.1), eye(b.0, b.1))
}

/// A line of sight: its length in metres and the places at its ends.
type Line = (f64, (P, i32), (P, i32));

/// The longest lines along which two standing figures see each other's
/// eyes, the longest for each pair of places of the plan: every pair of
/// places where a figure gets, two metres apart, then each end moved a
/// quarter of a metre at a time while the line grows.
fn longest_lines(g: &Ground, r: &Reach) -> Vec<Line> {
    let all = r.places(g, 8);
    let mut best: Vec<Line> = Vec::new();
    for (i, &a) in all.iter().enumerate() {
        for &b in &all[i + 1..] {
            let d = apart(a.0, b.0);
            if d < 20.0 || !sees(g, a, b) {
                continue;
            }
            best.push((d, a, b));
        }
    }
    best.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    let key = |a: (P, i32), b: (P, i32)| {
        let (ra, rb) = (region(a.0), region(b.0));
        if ra <= rb {
            (ra, rb)
        } else {
            (rb, ra)
        }
    };
    let mut kept: Vec<Line> = Vec::new();
    let mut seen: Vec<((String, String), u32)> = Vec::new();
    for (d, a, b) in best {
        let k = key(a, b);
        match seen.iter_mut().find(|s| s.0 == k) {
            Some(s) if s.1 >= 3 => continue,
            Some(s) => s.1 += 1,
            None => seen.push((k, 1)),
        }
        let (mut a, mut b, mut d) = (a, b, d);
        loop {
            let mut grown = false;
            for end in 0..2 {
                for (dx, dy) in [(Q, 0), (-Q, 0), (0, Q), (0, -Q)] {
                    let e = if end == 0 { a } else { b };
                    let p = (e.0 .0 + dx, e.0 .1 + dy);
                    let Some((i, j)) = r.index(p) else { continue };
                    for &z in &r.levels[j * r.nx + i] {
                        if !r.stands(g, p, z) {
                            continue;
                        }
                        let (na, nb) = if end == 0 { ((p, z), b) } else { (a, (p, z)) };
                        let nd = apart(na.0, nb.0);
                        if nd > d + 0.01 && sees(g, na, nb) {
                            (a, b, d, grown) = (na, nb, nd, true);
                        }
                    }
                }
            }
            if !grown {
                break;
            }
        }
        if !kept
            .iter()
            .any(|k| (k.1, k.2) == (a, b) || (k.1, k.2) == (b, a))
        {
            kept.push((d, a, b));
        }
    }
    kept.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    let mut out: Vec<Line> = Vec::new();
    for k in kept {
        if !out.iter().any(|o| key(o.1, o.2) == key(k.1, k.2)) {
            out.push(k);
        }
    }
    out
}

/// Fynd 5. The note: the longest free line of sight, eye to eye, is
/// 30.6 m, and none of 20 or more reaches into a camp (`tests29` holds
/// 32 m, on a lattice of two metres). Between places where a figure
/// gets, the ends grown a quarter metre at a time: the longest for each
/// pair of places printed. None reaches into a camp, but the longest is
/// 34.3 m, diagonally from the middle through the bends of the trail to
/// a pocket; tests29 misses it between its points. Held: 32 m, as
/// tests29 holds.
#[test]
#[ignore = "fynd 5"]
fn review_0107_the_longest_sightlines() {
    let (g, r) = reach();
    let lines = longest_lines(&g, &r);
    let rows: Vec<String> = lines
        .iter()
        .take(24)
        .map(|(d, a, b)| format!("{d:.1} m: {} - {}", show(*a), show(*b)))
        .collect();
    println!(
        "{} pairs of places see each other over 20 m or more; the longest:\n  {}",
        lines.len(),
        rows.join("\n  ")
    );
    let camp = |p: (P, i32)| region(p.0).starts_with("lägret");
    let into: Vec<&Line> = lines.iter().filter(|l| camp(l.1) || camp(l.2)).collect();
    println!("into a camp: {into:?}");
    assert!(into.is_empty());
    assert!(lines[0].0 <= 32.0, "{:.1}", lines[0].0);
}

/// The open places: how many square metres of floor each place of the
/// plan has where a figure stands, and the longest line within it. The
/// largest open places, for the question whether one is a field to snipe
/// across. (Green: printed.)
#[test]
fn review_0107_the_open_places() {
    let (g, r) = reach();
    let all = r.places(&g, 1);
    let mut area: Vec<(String, f64)> = Vec::new();
    for &(p, z) in &all {
        if z > MANTLE_TOP {
            continue;
        }
        let name = region(p);
        match area.iter_mut().find(|a| a.0 == name) {
            Some(a) => a.1 += 1.0 / 16.0,
            None => area.push((name, 1.0 / 16.0)),
        }
    }
    area.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let coarse = r.places(&g, 4);
    let mut rows = Vec::new();
    for (name, a) in area.iter().take(12) {
        let inside: Vec<&(P, i32)> = coarse.iter().filter(|p| region(p.0) == *name).collect();
        let mut longest = 0.0f64;
        for (i, &&a) in inside.iter().enumerate() {
            for &&b in &inside[i + 1..] {
                let d = apart(a.0, b.0);
                if d > longest && sees(&g, a, b) {
                    longest = d;
                }
            }
        }
        rows.push(format!(
            "{name}: {a:.0} m², the longest line in it {longest:.1} m"
        ));
    }
    println!(
        "the open places, the largest first:\n  {}",
        rows.join("\n  ")
    );
}

// ---- The zones and the ways to them --------------------------------------------

/// The squares of the bots' lattice of `map`, and the length of the
/// shortest way from `from` to any square `to` holds, in metres (a step
/// on the slant √2), going through no square `barred` holds; `None` if
/// there is none.
fn way_len(nav: &Nav, from: P, to: &dyn Fn(P) -> bool, barred: &dyn Fn(P) -> bool) -> Option<f64> {
    let (w, h) = (usize::from(nav.w), usize::from(nav.h));
    let start = nav.cell(from)?;
    let mut dist = vec![u32::MAX; w * h];
    let mut heap = std::collections::BinaryHeap::new();
    dist[start] = 0;
    heap.push(std::cmp::Reverse((0u32, start)));
    const WAYS: [(i32, i32); 8] = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (1, -1),
        (-1, 1),
        (-1, -1),
    ];
    while let Some(std::cmp::Reverse((d, c))) = heap.pop() {
        if d > dist[c] {
            continue;
        }
        if to(nav.middle(c)) {
            return Some(f64::from(d) / 1000.0);
        }
        for (k, (dx, dy)) in WAYS.into_iter().enumerate() {
            if !nav.way(c, k) {
                continue;
            }
            let nb = (c as i32 + dy * w as i32 + dx) as usize;
            if barred(nav.middle(nb)) {
                continue;
            }
            let nd = d + if k < 4 { 1_000 } else { 1_414 };
            if nd < dist[nb] {
                dist[nb] = nd;
                heap.push(std::cmp::Reverse((nd, nb)));
            }
        }
    }
    None
}

fn nav_of(map: &Map) -> Box<Nav> {
    let mut nav = Box::new(Nav::new());
    nav.build(map);
    nav
}

/// The openings into a set of squares: the runs of squares outside it
/// next to one inside, by way of which a figure walks in, and the places
/// they lead from.
fn openings(nav: &mut Nav, inside: &dyn Fn(P) -> bool) -> Vec<(usize, String)> {
    let (w, h) = (usize::from(nav.w), usize::from(nav.h));
    let mut door = vec![false; w * h];
    for (c, d) in door.iter_mut().enumerate() {
        if inside(nav.middle(c)) || !nav.open(c) {
            continue;
        }
        for (k, (dx, dy)) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .enumerate()
        {
            if nav.way(c, k) {
                let nb = (c as i32 + dy * w as i32 + dx) as usize;
                if inside(nav.middle(nb)) {
                    *d = true;
                }
            }
        }
    }
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    for c in 0..w * h {
        if !door[c] || seen[c] {
            continue;
        }
        let mut stack = vec![c];
        seen[c] = true;
        let mut n = 0;
        while let Some(d) = stack.pop() {
            n += 1;
            let (x, y) = ((d % w) as i32, (d / w) as i32);
            for (dx, dy) in [
                (1, 0),
                (-1, 0),
                (0, 1),
                (0, -1),
                (1, 1),
                (1, -1),
                (-1, 1),
                (-1, -1),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                    continue;
                }
                let nb = (ny * w as i32 + nx) as usize;
                if door[nb] && !seen[nb] {
                    seen[nb] = true;
                    stack.push(nb);
                }
            }
        }
        let p = nav.middle(c);
        out.push((
            n,
            format!(
                "{} ({:.1}, {:.1})",
                region(p),
                m(i64::from(p.0)),
                m(i64::from(p.1))
            ),
        ));
    }
    out
}

/// The ways into each zone's place (the court before the defenders'
/// temple, A, and their village, B) and into the middle, on the floor:
/// three into each zone's place, one from the defenders' camp, one from
/// their pocket and one from the river or the ravine on the north or
/// south; six into the middle. (Green: printed.)
#[test]
fn review_0107_the_ways_into_each_zone_and_the_middle() {
    let map = jungle();
    let mut nav = nav_of(map);
    for (zone, place) in [("A", "templet (f)"), ("B", "byn (f)")] {
        let ways = openings(&mut nav, &|p| region(p) == place);
        println!("into zone {zone}'s place, {place}: {ways:?}");
        assert_eq!(ways.len(), 3);
    }
    let mid = openings(&mut nav, &|p| region(p) == "mitten");
    println!("into the middle: {mid:?}");
    assert_eq!(mid.len(), 6);
    for k in 0..2 {
        let c = map.zones[k];
        println!(
            "zone {}: middle at ({:.1}, {:.1}), {}",
            ["A", "B"][k],
            m(i64::from(c.0)),
            m(i64::from(c.1)),
            region(c)
        );
    }
}

/// The ways to the zones, by the bots' lattice, in metres and seconds
/// running with a knife: for the attackers from the middle of their five
/// starts to each zone by the north or south (the river and the
/// ravine), through the defenders' pocket, and the shortest; for the
/// defenders from theirs; and from one zone to the other, for the
/// defenders by their camp and by their pocket. (Green: printed.)
#[test]
fn review_0107_the_ways_to_the_zones() {
    let map = jungle();
    let nav = nav_of(map);
    let speed = knife_speed();
    let in_zone = |k: usize| move |p: P| map.in_zone(k, p, 0);
    let named = |names: &'static [&'static str]| move |p: P| names.contains(&region(p).as_str());
    let att = map.spawn(0, 2);
    let def = map.spawn(1, 2);
    let pocket_f: &[&str] = &[
        "fickan (f)",
        "fickan-mitten (f)",
        "byn-fickan (f)",
        "templet-fickan (f)",
        "lägret (f)",
        "stigen till byn (f)",
        "stigen till templet (f)",
    ];
    let north: &[&str] = &[
        "floden",
        "ravinen (f)",
        "templet-ravinen (f)",
        "lägret (f)",
        "stigen till templet (f)",
    ];
    let south: &[&str] = &[
        "ravinen",
        "floden (f)",
        "byn-floden (f)",
        "lägret (f)",
        "stigen till byn (f)",
    ];
    let mut rows = Vec::new();
    let mut row = |what: &str, d: Option<f64>| {
        rows.push(match d {
            Some(d) => format!("{what}: {d:.0} m, {:.1} s", d / speed),
            None => format!("{what}: ingen väg"),
        });
        d
    };
    let a_outer = row(
        "anfallarna till A längs norr (floden), inte genom deras ficka eller läger",
        way_len(&nav, att, &in_zone(0), &named(pocket_f)),
    );
    let a_pocket = row(
        "anfallarna till A genom deras ficka, inte längs norr",
        way_len(&nav, att, &in_zone(0), &named(north)),
    );
    let a_any = row(
        "anfallarna till A, kortast",
        way_len(&nav, att, &in_zone(0), &|_| false),
    );
    let b_outer = row(
        "anfallarna till B längs söder (ravinen), inte genom deras ficka eller läger",
        way_len(&nav, att, &in_zone(1), &named(pocket_f)),
    );
    let b_pocket = row(
        "anfallarna till B genom deras ficka, inte längs söder",
        way_len(&nav, att, &in_zone(1), &named(south)),
    );
    let b_any = row(
        "anfallarna till B, kortast",
        way_len(&nav, att, &in_zone(1), &|_| false),
    );
    let d_a = row(
        "försvararna till A",
        way_len(&nav, def, &in_zone(0), &|_| false),
    );
    let d_b = row(
        "försvararna till B",
        way_len(&nav, def, &in_zone(1), &|_| false),
    );
    let za = map.zones[0];
    let camp_only: &[&str] = &["fickan (f)", "templet-fickan (f)", "byn-fickan (f)"];
    let pocket_only: &[&str] = &[
        "lägret (f)",
        "stigen till byn (f)",
        "stigen till templet (f)",
    ];
    row(
        "från A:s mitt till B, kortast",
        way_len(&nav, za, &in_zone(1), &|_| false),
    );
    row(
        "från A:s mitt till B genom försvararnas läger",
        way_len(&nav, za, &in_zone(1), &named(camp_only)),
    );
    row(
        "från A:s mitt till B genom försvararnas ficka",
        way_len(&nav, za, &in_zone(1), &named(pocket_only)),
    );
    row(
        "anfallarna till försvararnas läger, kortast",
        way_len(&nav, att, &|p: P| region(p) == "lägret (f)", &|_| false),
    );
    row(
        "anfallarna till mitten",
        way_len(&nav, att, &|p: P| region(p) == "mitten", &|_| false),
    );
    row(
        "försvararna till mitten",
        way_len(&nav, def, &|p: P| region(p) == "mitten", &|_| false),
    );
    // Varvet, the other map of the zone game, for comparison.
    let varvet = &MAPS[MAPS.iter().position(|m| m.name == "Varvet").unwrap()];
    let vnav = nav_of(varvet);
    for (team, who) in [(0u8, "anfallarna"), (1, "försvararna")] {
        for k in 0..2 {
            let d = way_len(
                &vnav,
                varvet.spawn(team, 2),
                &|p: P| varvet.in_zone(k, p, 0),
                &|_| false,
            );
            rows.push(format!(
                "Varvet: {who} till {}: {}",
                ["A", "B"][k],
                d.map_or("ingen väg".to_string(), |d| format!(
                    "{d:.0} m, {:.1} s",
                    d / speed
                ))
            ));
        }
    }
    println!("{}", rows.join("\n"));
    for d in [a_pocket, a_any, b_outer, b_pocket, b_any, d_a, d_b] {
        assert!(d.is_some());
    }
    // (Fynd 1: there is no way to A along the north but through their
    // pocket or their camp.)
    assert!(a_outer.is_none());
}

/// Fynd 1. The plan: a trail east from each temple's court to the
/// ravine (`cut(-26, -29, -20, -25)` and `cut(-20, -29, -16, -22)`), so
/// that each zone has a way in from the north or south besides the
/// defenders' camp and pocket, as the village has from the river. The
/// trail ends a metre short of the ravine: between them stands a column
/// of the jungle a metre thick (x -16..-15, y -30..-22 on the first
/// half), and the ravine's cut beside its end touches it only at a
/// corner. So the trail is a dead end, and zone A has no way in but
/// from the defenders' pocket and camp: the attackers come at it by
/// one way, through the pocket where the defenders turn from one zone to
/// the other, and the north (the river and the ravine beyond the middle)
/// leads to no zone. Held: from each temple's court a figure walks to
/// the ravine by the trail, and the attackers reach A without going
/// through the defenders' pocket or camp.
#[test]
#[ignore = "fynd 1"]
fn review_0107_the_temple_trail_meets_the_ravine() {
    let map = jungle();
    let nav = nav_of(map);
    let mut rows = Vec::new();
    for (court, trail, ravine) in [
        ("templet", "templet-ravinen", "ravinen"),
        ("templet (f)", "templet-ravinen (f)", "ravinen (f)"),
    ] {
        let from = nav.middle(
            (0..usize::from(nav.w) * usize::from(nav.h))
                .find(|&c| region(nav.middle(c)) == court && nav.height(c) == 0)
                .unwrap(),
        );
        let d = way_len(&nav, from, &|p: P| region(p) == ravine, &|p: P| {
            let r = region(p);
            r != court && r != trail && r != ravine
        });
        rows.push(format!("{court} by {trail} to {ravine}: {d:?}"));
    }
    let to_a = way_len(
        &nav,
        map.spawn(0, 2),
        &|p: P| map.in_zone(0, p, 0),
        &|p: P| {
            let r = region(p);
            r.starts_with("fickan") && r.ends_with("(f)")
                || r == "lägret (f)"
                || r == "templet-fickan (f)"
                || r == "stigen till templet (f)"
        },
    );
    rows.push(format!(
        "the attackers to zone A, not by the defenders' pocket or camp: {to_a:?}"
    ));
    // The same with the metre of jungle between the trail and the ravine
    // gone (`.b(-160, -290, -150, -220, 120, JUNGLE)` and its twin, the
    // plan's `cut(-16, -29, -15, -22)`), for the bots' ways alone.
    let gap = |w: &Solid| w.look == look::JUNGLE && w.x1 - w.x0 == M && w.y1 - w.y0 == 7 * M;
    let solids: Vec<Solid> = map
        .solids
        .iter()
        .map(|w| if gap(w) { Solid::EMPTY } else { *w })
        .collect();
    assert_eq!(map.solids.iter().filter(|w| gap(w)).count(), 2);
    let cut = Map {
        solids: Box::leak(solids.into_boxed_slice()),
        ..*map
    };
    let cut_nav = nav_of(&cut);
    let speed = knife_speed();
    let by_north = way_len(
        &cut_nav,
        cut.spawn(0, 2),
        &|p: P| cut.in_zone(0, p, 0),
        &|p: P| {
            let r = region(p);
            r.starts_with("fickan") && r.ends_with("(f)")
                || r == "lägret (f)"
                || r == "templet-fickan (f)"
                || r == "stigen till templet (f)"
        },
    );
    rows.push(format!(
        "with that metre cut: the attackers to zone A by the north {}",
        by_north.map_or("none".to_string(), |d| format!(
            "{d:.0} m, {:.1} s",
            d / speed
        ))
    ));
    println!("{}", rows.join("\n"));
    assert!(
        to_a.is_some() && rows[..2].iter().all(|r| !r.ends_with("None")),
        "{rows:?}"
    );
}

/// The places of the plan with one way in and out, on the floor: the
/// trails east from the temples. And the ways in and out of each place.
/// (Green: printed.)
#[test]
fn review_0107_dead_ends() {
    let map = jungle();
    let mut nav = nav_of(map);
    let mut names: Vec<String> = Vec::new();
    for (name, ..) in PLAN {
        names.push(name.to_string());
        if name != "mitten" {
            names.push(format!("{name} (f)"));
        }
    }
    let mut rows = Vec::new();
    let mut dead = Vec::new();
    for name in &names {
        let ways = openings(&mut nav, &|p| region(p) == *name);
        if ways.len() <= 1 {
            dead.push(name.clone());
        }
        rows.push(format!("{name}: {}", ways.len()));
    }
    println!("ways into each place: {}", rows.join(", "));
    println!("dead ends: {dead:?}");
    assert_eq!(dead, ["templet-ravinen", "templet-ravinen (f)"]);
}

/// How the zones are covered: each zone's places (on the floor within
/// [`crate::maps::ZONE_R`] of its middle, where a figure stands) seen, chest high, by
/// one standing at the mouth of each way into its place, a metre or two
/// out; those seen from none; and from the temple's top tier, over zone
/// A. (Green: printed.)
#[test]
fn review_0107_how_the_zones_are_covered() {
    let map = jungle();
    let (g, r) = reach();
    let all = r.places(&g, 2);
    // The mouths, on the first half as the plan lays them, turned: the
    // way from the camp, from the pocket, and from the ravine or river.
    let mouths: [[(&str, f64, f64); 3]; 2] = [
        [
            ("lägrets stig", -39.0, -19.5),
            ("fickans stig", -33.0, -19.5),
            ("ravinens stig", -24.5, -27.0),
        ],
        [
            ("lägrets stig", -39.0, 19.5),
            ("fickans stig", -33.0, 19.5),
            ("flodens stig", -26.5, 30.0),
        ],
    ];
    for k in 0..2 {
        let zone: Vec<(P, i32)> = all
            .iter()
            .copied()
            .filter(|&(p, z)| z <= ZONE_TOP && map.in_zone(k, p, z))
            .collect();
        let mut seen_by_any = vec![false; zone.len()];
        let mut rows = Vec::new();
        for (name, x, y) in mouths[k] {
            let p = at(-x, -y);
            let from = eye(p, g.support(p, 0));
            let mut n = 0;
            for (s, &(q, z)) in seen_by_any.iter_mut().zip(&zone) {
                let chest = shot::chest_of(&g.stand(q, z));
                if shot::clear(&g, from, chest) {
                    n += 1;
                    *s = true;
                }
            }
            rows.push(format!("from {name} {}: {n}", show((p, 0))));
        }
        let hidden = seen_by_any.iter().filter(|s| !**s).count();
        println!(
            "zone {}: {} places (half a metre apart); seen chest high {}; seen from none of the three: {hidden}",
            ["A", "B"][k],
            zone.len(),
            rows.join(", ")
        );
        if k == 0 {
            let top = at(37.0, 31.0);
            let from = eye(top, up(3.6));
            let n = zone
                .iter()
                .filter(|&&(q, z)| shot::clear(&g, from, shot::chest_of(&g.stand(q, z))))
                .count();
            println!(
                "  from the temple's top tier {}: {n} of them",
                show((top, up(3.6)))
            );
        }
    }
}

// ---- Bots ------------------------------------------------------------------

#[derive(Default, Debug)]
struct Run {
    rounds: u32,
    /// Rounds won by the attackers by a zone, by putting all out; by the
    /// defenders by time, by putting all out.
    att_zone: u32,
    att_out: u32,
    def_time: u32,
    def_out: u32,
    /// The zones the attackers took, A and B.
    taken: [u32; 2],
    /// The way each attacking bot first came onto the defenders' half by
    /// in a round: by the north (the river), the pocket, the south (the
    /// ravine), or their camp.
    lanes: [u32; 3],
    long_stands: u32,
    longest: i64,
    stood_at: Vec<String>,
    /// Tenths of a second bots stood two metres up or more.
    up: u32,
    time_in: Vec<(String, u32)>,
}

/// Rounds of bots of the zone game on Djungeln for `minutes`, four
/// against four: the two people in the room, one of each team, stand
/// aside out of the game.
fn bot_rounds(k: u8, minutes: i64, seed: u64) -> Run {
    let mut s = State::new();
    s.open(seed);
    s.join_with(
        b"Prov",
        Some(Setup {
            map: k,
            ..setup(true, false)
        }),
    )
    .unwrap();
    assert_eq!(s.map, k);
    s.join(b"Prov2").unwrap();
    let people: Vec<usize> = (0..SLOTS)
        .filter(|&i| s.fig[i].present && !s.fig[i].bot)
        .collect();
    for i in 0..SLOTS {
        if s.fig[i].present && s.fig[i].bot {
            s.fig[i].mind.skill = 2;
        }
    }
    let map = &MAPS[usize::from(k)];
    let mut run = Run::default();
    let mut seen = s.hap_seq;
    let mut began = 0;
    let mut still: [(P, i64); SLOTS] = [((0, 0), NEVER); SLOTS];
    let mut crossed = [false; SLOTS];
    let mut round = u32::MAX;
    while s.t < minutes * 60_000 {
        let t = s.t + 100;
        s.advance(t);
        for &me in &people {
            s.fig[me].alive = false;
        }
        if u32::from(s.round) != round {
            round = u32::from(s.round);
            crossed = [false; SLOTS];
            still = [((0, 0), NEVER); SLOTS];
        }
        if s.phase != Phase::Play {
            began = s.t;
        }
        for i in 0..SLOTS {
            let f = &s.fig[i];
            if !(f.present && f.alive && f.bot) || s.phase != Phase::Play {
                still[i].1 = NEVER;
                continue;
            }
            let b = f.body(s.t);
            let r = region(b.p);
            match run.time_in.iter_mut().find(|x| x.0 == r) {
                Some(x) => x.1 += 1,
                None => run.time_in.push((r.clone(), 1)),
            }
            if b.z >= 2 * M {
                run.up += 1;
            }
            if f.team == s.attack && !crossed[i] && r.ends_with("(f)") {
                crossed[i] = true;
                let lane = if r.starts_with("ravinen") || r.starts_with("templet-ravinen") {
                    0
                } else if r.starts_with("floden") || r.starts_with("byn-floden") {
                    2
                } else {
                    1
                };
                run.lanes[lane] += 1;
            }
            let near_spot = (0..map.spot_count())
                .any(|k| crate::geo::dist2(map.spot(k), b.p) < i64::from(3 * M).pow(2));
            let moved = crate::geo::dist2(still[i].0, b.p) > i64::from(M).pow(2);
            if moved || near_spot || f.mind.foe != crate::NOBODY || still[i].1 == NEVER {
                if still[i].1 != NEVER && s.t - still[i].1 >= 10_000 {
                    run.long_stands += 1;
                    let c = map.zones[usize::from(f.mind.zone % 2)];
                    run.stood_at.push(format!(
                        "{} s at {}, {} s into the round, {}, going to zone {} ({:.1} m from its middle)",
                        (s.t - still[i].1) / 1000,
                        show((still[i].0, b.z)),
                        (still[i].1 - began) / 1000,
                        if f.team == s.attack {
                            "attacking"
                        } else {
                            "defending"
                        },
                        ["A", "B"][usize::from(f.mind.zone % 2)],
                        m(crate::geo::isqrt(crate::geo::dist2(c, still[i].0)))
                    ));
                }
                still[i] = (b.p, s.t);
            }
            run.longest = run.longest.max(s.t - still[i].1);
        }
        for h in haps_since(&s, seen) {
            if h.kind == hap::ROUND {
                run.rounds += 1;
                // (The room's `attack` is still the round's here: the
                // next is chosen as the next round begins.)
                let att = h.a == s.attack;
                match (att, h.b) {
                    (true, 2) => {
                        run.att_zone += 1;
                        if let Some(k) = (0..2).find(|&k| s.zone[k] >= crate::HOLD) {
                            run.taken[k] += 1;
                        }
                    }
                    (true, _) => run.att_out += 1,
                    (false, 1) => run.def_time += 1,
                    (false, _) => run.def_out += 1,
                }
            }
        }
        seen = s.hap_seq;
    }
    for x in run.time_in.iter_mut() {
        x.1 /= 10;
    }
    run.time_in.sort_by_key(|x| std::cmp::Reverse(x.1));
    run
}

/// Rounds of bots of the zone game on Djungeln, four against four, twenty
/// minutes in each of six rooms: both sides win; the attackers come onto
/// the defenders' half by more than one way (by the pocket and the south,
/// never by the north: fynd 1). How the rounds end, the zones taken, the
/// bots that stood ten seconds in one place away from the spots, and
/// where the bots spend their time, are printed. (Green.)
#[test]
fn review_0107_rounds_of_bots_on_the_jungle() {
    let mut all = Run::default();
    for seed in [5, 6, 7, 8, 9, 10] {
        let r = bot_rounds(djungeln(), 20, seed);
        println!(
            "seed {seed}: {} rounds; attackers by a zone {} (A {}, B {}), all out {}; defenders by time {}, \
             all out {}; onto their half by the north, the pocket, the south: {:?}; stood 10 s {} times, \
             longest {} ms {:?}; 2 m up {} tenths; seconds by place: {:?}",
            r.rounds,
            r.att_zone,
            r.taken[0],
            r.taken[1],
            r.att_out,
            r.def_time,
            r.def_out,
            r.lanes,
            r.long_stands,
            r.longest,
            r.stood_at,
            r.up,
            &r.time_in[..r.time_in.len().min(12)]
        );
        all.rounds += r.rounds;
        all.att_zone += r.att_zone;
        all.att_out += r.att_out;
        all.def_time += r.def_time;
        all.def_out += r.def_out;
        all.long_stands += r.long_stands;
        for k in 0..2 {
            all.taken[k] += r.taken[k];
        }
        for k in 0..3 {
            all.lanes[k] += r.lanes[k];
        }
    }
    println!("over the six: {all:?}");
    let att = all.att_zone + all.att_out;
    let def = all.def_time + all.def_out;
    assert!(att > 0 && def > 0, "{all:?}");
    assert!(all.lanes.iter().filter(|&&n| n > 0).count() >= 2);
}

/// The bots that stand ten seconds or more in one place away from the
/// spots, in the zone game on Varvet and on Djungeln, two rooms each as
/// above: where, when in the round, and what they were about. On both
/// maps defenders stand jumping in their camp for the first twenty
/// seconds or so of some rounds, and hold their place a little more than
/// three metres from a zone's middle; it is not the jungle's doing.
/// (Green: printed.)
#[test]
fn review_0107_bots_that_stand_on_varvet_and_on_the_jungle() {
    let varvet = MAPS.iter().position(|m| m.name == "Varvet").unwrap() as u8;
    for (k, seed) in [(varvet, 5), (varvet, 6), (djungeln(), 5), (djungeln(), 6)] {
        let r = bot_rounds(k, 20, seed);
        println!(
            "{} seed {seed}: {} rounds; attackers by a zone {}, all out {}; defenders by time {}, all out {}; \
             stood 10 s {} times:\n  {}",
            MAPS[usize::from(k)].name,
            r.rounds,
            r.att_zone,
            r.att_out,
            r.def_time,
            r.def_out,
            r.long_stands,
            r.stood_at.join("\n  ")
        );
    }
}

/// Fynd 2. The zone game of bots on Djungeln against Varvet, the other
/// map of the game, as `tests2` plays it (`sim::play`, 120 rounds, two
/// people standing out): the attackers' wins, by a zone and by time, and
/// how long a round lasts, for each skill. On Varvet the attackers take
/// a zone in 52 of the 360 rounds at the middle skill; on Djungeln in 3,
/// and win the rest they win by putting all out: the zones hardly count.
/// Held: on Djungeln the attackers take a zone in a round of twenty at
/// the middle skill, over the three seeds `tests2` uses.
#[test]
#[ignore = "fynd 2"]
fn review_0107_the_zone_game_of_bots_against_varvet() {
    let mut by_zone = [0usize; 2];
    let mut rows = Vec::new();
    for name in ["Varvet", "Djungeln"] {
        let k = MAPS.iter().position(|m| m.name == name).unwrap() as u8;
        for (bots, seed) in [(0u8, 7u64), (1, 7), (1, 107), (1, 207), (2, 7)] {
            let r = crate::sim::play(
                Setup {
                    mode: mode::ZONES,
                    map: k,
                    bots,
                    fill: true,
                    takeover: true,
                },
                seed + u64::from(k),
                120,
            );
            rows.push(format!(
                "{name}, skill {bots}, seed {seed}: the attackers won {} of {} ({} by a zone), by time {}, \
                 the middle round {:.0} s",
                r.attackers,
                r.n,
                r.by_zone,
                r.by_time,
                r.median() as f64 / 1000.0
            ));
            if bots == 1 {
                by_zone[usize::from(name == "Djungeln")] += r.by_zone;
            }
        }
    }
    println!("{}", rows.join("\n"));
    println!("taken zones at the middle skill, Varvet and Djungeln: {by_zone:?} of 360");
    assert!(by_zone[1] >= 18, "{by_zone:?}");
}

// ---- Rooms and what they cost -----------------------------------------------

/// A room of the zone game that names no map opens on Varvet or on
/// Djungeln by its seed, both often; one that names Djungeln opens there.
/// (Green.)
#[test]
fn review_0107_rooms_open_on_both_maps_of_the_zone_game() {
    let varvet = MAPS.iter().position(|m| m.name == "Varvet").unwrap() as u8;
    let mut on = [0u32; 2];
    for seed in 0..40u64 {
        let mut s = State::new();
        s.open(seed);
        s.join_with(
            b"P0",
            Some(Setup {
                map: crate::ANY_MAP,
                ..setup(true, false)
            }),
        )
        .unwrap();
        assert!(s.map == varvet || s.map == djungeln(), "{}", s.map);
        on[usize::from(s.map == djungeln())] += 1;
    }
    println!(
        "rooms of 40 seeds: on Varvet {}, on Djungeln {}",
        on[0], on[1]
    );
    assert!(on[0] >= 10 && on[1] >= 10);
    let s = room_of(1, 3);
    assert_eq!(s.map, djungeln());
}

/// What opening a room on Djungeln costs, against the other maps, timed
/// here: the bots' lattice worked out for the map (`Nav::build`), which a
/// room does in the call that begins a match on it, and a room opened and
/// joined with bots. (Green: printed.)
#[test]
fn review_0107_what_opening_a_room_on_the_jungle_costs() {
    let mut rows = Vec::new();
    for map in MAPS.iter() {
        let k = MAPS.iter().position(|m| m.name == map.name).unwrap();
        let mut nav = Box::new(Nav::new());
        let t0 = std::time::Instant::now();
        for _ in 0..20 {
            nav.build(map);
        }
        let build = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
        let game = [mode::OUT, mode::ZONES, mode::LAST, mode::FLAG]
            .into_iter()
            .find(|&g| map.plays(g))
            .unwrap();
        let t0 = std::time::Instant::now();
        for seed in 0..20 {
            let mut s = State::new();
            s.open(seed);
            s.join_with(
                b"P0",
                Some(Setup {
                    mode: game,
                    map: k as u8,
                    ..setup(true, false)
                }),
            )
            .unwrap();
        }
        let join = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
        rows.push(format!(
            "{}: {} solids, the lattice {build:.2} ms, a room opened and joined {join:.2} ms",
            map.name,
            map.solids.len()
        ));
    }
    println!("{}", rows.join("\n"));
}

// ---- The engine without ticks ----------------------------------------------

/// What a player's page could send: buys, its hand, pulls of the
/// trigger, moves.
fn anything(dice: &mut Dice, s: &State, i: usize) -> Input {
    let now = s.t;
    let seq = seq(s, i);
    match dice.below(14) {
        0..=7 => Input::Move {
            seq,
            t: now - dice.between(-30, 500),
            dir: dice.below(256) as u8,
            moving: !dice.one_in(4),
            walking: dice.one_in(9),
            duck: dice.one_in(6),
            jump: dice.one_in(4),
            sprint: !dice.one_in(3),
            slide: dice.one_in(8),
        },
        8 => Input::Hand {
            seq,
            slot: [0, 1, 2, nade::SLOT][dice.below(4) as usize],
        },
        9 => Input::Buy {
            seq,
            item: [
                weapons::RIFLE,
                weapons::gear::VEST_HELMET,
                weapons::RAIL,
                weapons::SNIPER,
            ][dice.below(4) as usize],
        },
        10 => Input::Take {
            seq,
            slot: dice.below(SLOTS as u64) as u8,
        },
        _ => Input::Shot {
            seq,
            t: now - dice.between(0, 300),
            yaw: dice.below(65_536) as u16,
            pitch: dice.between(-2_000, 2_000) as i16,
            force: dice.below(256) as u8,
        },
    }
}

/// The places on the first half where people are put now and then in
/// the room below: the stair's top, the third hut, the walkway, the
/// temple's tiers, the stream, the footbridge, beside the rock in the
/// pocket, and the middles of the zones; and each turned.
const PUT: [(f64, f64, f64); 10] = [
    (-33.25, 25.0, 2.5),
    (-30.5, 25.0, 2.5),
    (-30.25, 29.0, 2.5),
    (-37.0, -31.0, 3.6),
    (-42.0, -31.0, 1.2),
    (-14.0, 28.5, 0.05),
    (-9.5, 28.5, 0.3),
    (-27.0, 6.0, 0.0),
    (-36.0, -24.0, 0.0),
    (-37.0, 29.0, 0.0),
];

/// The engine and the definition agree on Djungeln: eight rooms of the
/// zone game of four minutes, people sending what a page could and put
/// now and then on the stair, the huts, the temple's tiers, the stream,
/// the footbridge and in the zones, the moments taken at the zones' beats
/// as often as between. Through `advance` and a `tick` a millisecond the
/// room is the same, field for field. (Green.)
#[test]
fn review_0107_the_engine_and_the_definition_agree_on_the_jungle() {
    let (mut rounds, mut zones, mut put) = (0u32, 0u32, 0u32);
    for seed in 0..8u64 {
        let mut dice = Dice(10_700 + seed);
        let mut fast = State::new();
        fast.open(10_700 + seed);
        fast.join_with(b"Ett", Some(setup(true, seed % 2 == 0)))
            .unwrap();
        fast.join(b"Tva").unwrap();
        assert_eq!(fast.map, djungeln());
        let mut slow = fast.clone();
        let mut last = fast.hap_seq;
        let mut now = fast.t;
        let end = now + 240_000;
        while now < end {
            now += dice.between(1, 150);
            if dice.one_in(3) && fast.zone_at > fast.t && fast.zone_at <= now + 500 {
                now = (fast.zone_at - 1 + dice.below(3) as i64).max(fast.t + 1);
            }
            fast.advance(now);
            slow.advance_by_ticks(now);
            assert_eq!(fast, slow, "seed {seed} at {now}");
            for h in haps_since(&fast, last) {
                if h.kind == hap::ROUND {
                    rounds += 1;
                    zones += u32::from(h.b == 2);
                }
            }
            last = fast.hap_seq;
            let persons: Vec<usize> = (0..SLOTS)
                .filter(|&i| fast.fig[i].present && !fast.fig[i].bot)
                .collect();
            for &i in &persons {
                if dice.one_in(3) {
                    continue;
                }
                if dice.one_in(6) {
                    for s in [&mut fast, &mut slow] {
                        s.fig[i].money = 16_000;
                    }
                }
                if fast.fig[i].alive && dice.one_in(25) {
                    let (x, y, z) = PUT[dice.below(PUT.len() as u64) as usize];
                    let (x, y) = if dice.one_in(2) { (-x, -y) } else { (x, y) };
                    let yaw = dice.below(65_536) as u16;
                    put += 1;
                    for s in [&mut fast, &mut slow] {
                        s.place_on(i, at(x, y), up(z), yaw);
                    }
                    continue;
                }
                let input = anything(&mut dice, &fast, i);
                fast.input(i, input);
                slow.input(i, input);
            }
            if persons.len() < 2 && dice.one_in(30) {
                let a = fast.join(b"Ny");
                let b = slow.join(b"Ny");
                assert_eq!(a, b);
            }
        }
    }
    println!("{rounds} rounds, {zones} of them won by a zone; people put {put} times");
    assert!(rounds >= 16 && zones >= 1, "{rounds} {zones}");
}

// ---- What is new -------------------------------------------------------------

/// The new looks: the jungle stops every shot and does not break; water
/// is five centimetres, and stops what a shot along the floor would hit;
/// a rail gun's shot through a metre of jungle. And the solids of a half:
/// how many of the most a side is drawn with. (Green: printed.)
#[test]
fn review_0107_the_new_looks() {
    assert_eq!(look::resist(look::JUNGLE), None);
    assert_eq!(look::breaks(look::JUNGLE), None);
    assert_eq!(look::breaks(look::WATER), None);
    let map = jungle();
    let water: Vec<&Solid> = map
        .solids
        .iter()
        .filter(|s| s.look == look::WATER)
        .collect();
    assert!(water.iter().all(|s| s.z0 == 0 && s.z1 == M / 20));
    let jungle_n = map.solids.iter().filter(|s| s.look == look::JUNGLE).count();
    println!(
        "Djungeln: {} solids, {} of them jungle, {} water; a half {}",
        map.solids.len(),
        jungle_n,
        water.len(),
        map.solids.len() / 2
    );
    // One standing a metre behind the thinnest jungle, shot with a rail
    // gun from before it: across the camp's north edge, a metre thick
    // (x -48..-47).
    let mut s = room_of(2, 71);
    play(&mut s);
    let people: Vec<usize> = (0..SLOTS).filter(|&i| s.fig[i].present).collect();
    let (me, them) = (people[0], people[1]);
    assert_ne!(s.fig[me].team, s.fig[them].team);
    s.give(me, weapons::RAIL);
    // Through the block between the camp and the trail north
    // (x -43..-39, y 6..10 is jungle).
    let north = crate::trig::yaw_of(0, 1);
    s.place_on(me, at(-41.0, 4.5), 0, north);
    s.place_on(them, at(-41.0, 11.0), 0, north);
    s.advance(s.t + 1_000);
    let hp = s.fig[them].hp;
    s.fig[me].ready = s.t;
    s.fig[me].next_shot = s.t;
    let (t, q) = (s.t, seq(&s, me));
    s.input(
        me,
        Input::Shot {
            seq: q,
            t,
            yaw: north,
            pitch: 0,
            force: 0,
        },
    );
    s.advance(s.t + 100);
    println!(
        "a rail gun through four metres of jungle: {} of {hp} left",
        s.fig[them].hp
    );
    assert_eq!(s.fig[them].hp, hp);
}
