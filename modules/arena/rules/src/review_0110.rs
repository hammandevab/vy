//! Granskning 0110 (Arena 31, grenen skargarden): Skärgården, an
//! archipelago on a summer's evening for the game of the flag, and its
//! cairns drawn as piles of stones, tried by someone who did not write
//! them. A test marked `#[ignore = "fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0110-skargarden.md`; the
//! others hold on it, and those that measure print what they found.

use std::collections::{HashMap, VecDeque};

use crate::flag::{what, Flag};
use crate::geo::{self, dist2, Body, Ground, Want, M, P, STAND};
use crate::maps::{look, Map, MAPS};
use crate::shot::{self, V};
use crate::weapons::{self, KNIFE};
use crate::{
    faction, hap, mix, mode, motion, trig, want_of, Hap, Input, Phase, Setup, State, FREEZE, HAPS,
    NOBODY, SLOTS,
};

const T: i32 = M / 10;
const NEVER: i64 = i64::MAX;

fn index_of(name: &str) -> u8 {
    MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

fn archipelago() -> (u8, &'static Map) {
    let k = index_of("Skärgården");
    (k, &MAPS[usize::from(k)])
}

fn m(v: i64) -> f64 {
    v as f64 / f64::from(M)
}

fn show(p: P, z: i32) -> String {
    format!(
        "({:.2}, {:.2}, {:.2} up)",
        m(i64::from(p.0)),
        m(i64::from(p.1)),
        m(i64::from(z))
    )
}

fn apart(a: P, b: P) -> f64 {
    let (dx, dy) = (m(i64::from(a.0 - b.0)), m(i64::from(a.1 - b.1)));
    (dx * dx + dy * dy).sqrt()
}

fn eye(p: P, z: i32, up: i32) -> V {
    (
        i64::from(p.0),
        i64::from(p.1),
        i64::from(z) + shot::EYE + i64::from(up),
    )
}

/// Every place a figure gets to on the archipelago, by running, jumping
/// and climbing (granskning 0103's `reach`, half a metre apart, at each
/// height it stands at), where it stays and stands upright.
fn places(map: &Map) -> Vec<(P, i32)> {
    let g = map.ground();
    let mut out: Vec<(P, i32)> = crate::review_0103::reach(map, true)
        .at
        .iter()
        .filter(|(k, p)| g.stand(**p, k.2).z == k.2 && g.fits(**p, k.2, STAND))
        .map(|(k, p)| (*p, k.2))
        .collect();
    out.sort_unstable();
    out
}

// ---- 1. Lines of sight ---------------------------------------------------------

/// Fynd 4. The notes, EXEMPEL.md and `tests31` say that the longest free
/// line of sight, eye to eye, is under 32 m. `tests31` asks places two
/// metres apart, in the middle of the squares the map is laid on; with
/// every place a figure stands at, half a metre apart, the longest is
/// 40.5 m, from the foot of one side's stair by its bay to the edge of
/// the other side's ridge over the cave's mouth, diagonally across the
/// middle and over a cairn. The lines over 32 m all go between two
/// corners of the pines by the bay; most of them are still clear with
/// both ends moved ten centimetres aside, some with 25.
#[test]
fn review_0110_the_longest_line_is_under_32_metres() {
    let (_, map) = archipelago();
    let g = map.ground();
    let all = places(map);
    // The longest line between each two squares of four metres.
    type Cell = (i32, i32, i32);
    type Line = (f64, (P, i32), (P, i32));
    let mut best: HashMap<(Cell, Cell), Line> = HashMap::new();
    let (mut over30, mut over32, mut wide) = (0usize, 0usize, [0usize; 2]);
    let cell = |p: (P, i32)| {
        (
            p.0 .0.div_euclid(4 * M),
            p.0 .1.div_euclid(4 * M),
            p.1 * 100 / M,
        )
    };
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let d = apart(a.0, b.0);
            if d < 30.0 || !shot::clear(&g, eye(a.0, a.1, 0), eye(b.0, b.1, 0)) {
                continue;
            }
            over30 += 1;
            if d > 32.0 {
                over32 += 1;
                let (dx, dy) = (f64::from(b.0 .0 - a.0 .0), f64::from(b.0 .1 - a.0 .1));
                let l = (dx * dx + dy * dy).sqrt();
                for (k, aside) in [0.10, 0.25].into_iter().enumerate() {
                    let s = (
                        (-dy / l * aside * f64::from(M)) as i64,
                        (dx / l * aside * f64::from(M)) as i64,
                    );
                    let (ea, eb) = (eye(a.0, a.1, 0), eye(b.0, b.1, 0));
                    if [1i64, -1].iter().any(|&w| {
                        shot::clear(
                            &g,
                            (ea.0 + w * s.0, ea.1 + w * s.1, ea.2),
                            (eb.0 + w * s.0, eb.1 + w * s.1, eb.2),
                        )
                    }) {
                        wide[k] += 1;
                    }
                }
            }
            let key = if a.0 < b.0 {
                (cell(*a), cell(*b))
            } else {
                (cell(*b), cell(*a))
            };
            let e = best.entry(key).or_insert((0.0, *a, *b));
            if d > e.0 {
                *e = (d, *a, *b);
            }
        }
    }
    let mut v: Vec<_> = best.into_values().collect();
    v.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    println!(
        "{} places; {over30} lines of 30 m or more, {over32} over 32 m, of which {} are clear \
         with both ends moved 10 cm aside and {} with 25 cm",
        all.len(),
        wide[0],
        wide[1]
    );
    for (d, a, b) in v.iter().take(12) {
        println!("  {d:.1} m: {} - {}", show(a.0, a.1), show(b.0, b.1));
    }
    // (None of 30 m or more is under 32 too: since the rättning there
    // are none.)
    if let Some(&(d, a, b)) = v.first() {
        assert!(
            d <= 32.0,
            "{d:.1} m from {} to {}",
            show(a.0, a.1),
            show(b.0, b.1)
        );
    }
}

/// Nobody looks onto a home island from 20 m or more: from every place a
/// figure stands at, and from the top of a jump there (the eye a metre
/// higher, where the head has room), no line reaches the eye or the head
/// of one standing on the granite of a home island, where a team begins,
/// buys and brings the flag. (`review_0092`'s and `review`'s tests of the
/// yards count Skärgården, but ask for heads on the floor of the other
/// yard: here only the strip of sea behind its island.) Two lines of 20.1
/// and 20.3 m reach that strip from the same team's middle island; they
/// are printed.
#[test]
fn review_0110_nobody_looks_onto_a_home_island() {
    let (_, map) = archipelago();
    let g = map.ground();
    let all = places(map);
    let home = |p: P| map.may_buy(0, p) || map.may_buy(1, p);
    let island: Vec<(P, i32)> = all
        .iter()
        .copied()
        .filter(|x| home(x.0) && x.1 == map.spawn_z)
        .collect();
    let strip: Vec<(P, i32)> = all
        .iter()
        .copied()
        .filter(|x| home(x.0) && x.1 == 0)
        .collect();
    // The rest every metre: half the squares each way.
    let lattice: Vec<(P, i32)> = all
        .iter()
        .copied()
        .filter(|x| {
            !home(x.0) && (x.0 .0.div_euclid(M / 2)) % 2 == 0 && (x.0 .1.div_euclid(M / 2)) % 2 == 0
        })
        .collect();
    let head = |p: P, z: i32| (i64::from(p.0), i64::from(p.1), i64::from(z) + shot::UP.head);
    // The lines of 20 m or more from the lattice, standing and at the
    // top of a jump, to the eye or the head of one standing at `to`.
    type Seen = (f64, (P, i32), i32, (P, i32));
    let lines = |to: &[(P, i32)]| -> Vec<Seen> {
        let mut out = Vec::new();
        for a in &lattice {
            let ups: &[i32] = if g.fits(a.0, a.1 + M, STAND) {
                &[0, M]
            } else {
                &[0]
            };
            for &up in ups {
                for b in to {
                    let d = apart(a.0, b.0);
                    if d >= 20.0
                        && (shot::clear(&g, eye(a.0, a.1, up), eye(b.0, b.1, 0))
                            || shot::clear(&g, eye(a.0, a.1, up), head(b.0, b.1)))
                    {
                        out.push((d, *a, up, *b));
                    }
                }
            }
        }
        out.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
        out
    };
    let onto = lines(&island);
    let to_strip = lines(&strip);
    println!(
        "{} places on the home islands' granite, {} on the sea behind them, {} others; lines \
         of 20 m or more onto the granite: {}, onto the sea behind: {}",
        island.len(),
        strip.len(),
        lattice.len(),
        onto.len(),
        to_strip.len()
    );
    for (d, a, up, b) in to_strip.iter().take(4) {
        println!(
            "  {d:.1} m: {} (jumping: {}) - {}",
            show(a.0, a.1),
            *up > 0,
            show(b.0, b.1)
        );
    }
    assert!(island.len() > 300, "{}", island.len());
    if let Some((d, a, up, b)) = onto.first() {
        panic!(
            "{d:.1} m from {} (jumping: {}) onto {}",
            show(a.0, a.1),
            *up > 0,
            show(b.0, b.1)
        );
    }
}

// ---- 2. Where nobody should stand ---------------------------------------------

/// The places a figure gets to from the starts by more than granskning
/// 0103's `reach` tries: running and sprinting a quarter of a second,
/// jumping and climbing as it runs or sprints, ducking in the air (which
/// draws the feet up) at once or later, and turning in the air at the top
/// of a jump to another of eight ways, ducked or not.
fn reach_more(map: &Map) -> HashMap<(i32, i32, i32), P> {
    let g = map.ground();
    let grid = M / 2;
    let key = |p: P, z: i32| (p.0.div_euclid(grid), p.1.div_euclid(grid), z);
    let land = |g: &Ground<'_>, mut b: Body, w: &Want| -> Option<Body> {
        for _ in 0..60 {
            b = g.walk(b, w, 40);
            if !b.air {
                let mut s = b;
                for _ in 0..5 {
                    s = g.walk(s, &Want::NOTHING, 20);
                }
                return Some(s);
            }
        }
        None
    };
    let faster = |w: Want| Want {
        d: [
            (
                w.d[0].0 * motion::SPRINT_SPEED / 1000,
                w.d[0].1 * motion::SPRINT_SPEED / 1000,
            ),
            w.d[1],
        ],
        duck: false,
    };
    let mut at: HashMap<(i32, i32, i32), P> = HashMap::new();
    let mut todo = VecDeque::new();
    for side in 0..2u8 {
        for k in 0..5 {
            let b = g.stand(map.spawn(side, k), map.spawn_z);
            let kk = key(b.p, b.z);
            if at.insert(kk, b.p).is_none() {
                todo.push_back(kk);
            }
        }
    }
    while let Some(k) = todo.pop_front() {
        let b = g.stand(at[&k], k.2);
        if b.z != k.2 {
            continue;
        }
        let mut ends: Vec<Option<Body>> = Vec::new();
        for d in 0..16u8 {
            let run = want_of(KNIFE, d * 16, true, false, false, false);
            let sprint = faster(run);
            for w in [run, sprint] {
                ends.push(land(&g, g.walk(b, &w, 250), &w));
                let mut j = b;
                g.leap(&mut j, w.d[0]);
                ends.push(land(&g, j, &w));
                for after in [0i64, 300] {
                    let j2 = g.walk(j, &w, after);
                    ends.push(land(&g, j2, &Want { duck: true, ..w }));
                }
                let top = g.walk(j, &w, 350);
                for e in 0..8u8 {
                    let other = want_of(KNIFE, e * 32, true, false, false, false);
                    let other = if w == sprint { faster(other) } else { other };
                    ends.push(land(&g, top, &other));
                    ends.push(land(
                        &g,
                        top,
                        &Want {
                            duck: true,
                            ..other
                        },
                    ));
                }
            }
        }
        for e in ends.into_iter().flatten() {
            if e.p.0.abs() >= map.hx || e.p.1.abs() >= map.hy {
                continue;
            }
            let kk = key(e.p, e.z);
            if let std::collections::hash_map::Entry::Vacant(v) = at.entry(kk) {
                v.insert(e.p);
                todo.push_back(kk);
            }
        }
    }
    at
}

/// Nobody gets up on the cairns, the crags, the pines, the shed on the
/// home island, the red walls or the roofs, not even sprinting, ducking
/// in the air and turning at the top of a jump: every place a figure
/// gets to stands on the sea, on granite a metre, two or three up (or
/// fifteen and thirty centimetres, the skerry), on a slope, or on wood
/// (the jetty, the boathouse's floor, the steps and the boat, 1.2 m).
/// It gets to just as many places as `reach` does. (Green.)
#[test]
fn review_0110_nobody_gets_up_on_cairns_crags_roofs_or_pines() {
    let (_, map) = archipelago();
    let g = map.ground();
    let at = reach_more(map);
    let plain = crate::review_0103::reach(map, true).at;
    let mut on: HashMap<(u8, i32), usize> = HashMap::new();
    let mut bad = Vec::new();
    for (k, p) in &at {
        let l = g.underfoot(*p, k.2);
        *on.entry((l.unwrap_or(u8::MAX), k.2 * 100 / M)).or_default() += 1;
        let fine = match l {
            None => true,
            Some(look::GRANITE) => [15, 30, 100, 200, 300].contains(&(k.2 * 100 / M)),
            Some(look::WOOD) => true,
            Some(l) => look::ramp(l).is_some(),
        };
        if !fine {
            bad.push(format!("{} on look {l:?}", show(*p, k.2)));
        }
    }
    let mut on: Vec<_> = on.into_iter().collect();
    on.sort_unstable();
    println!(
        "{} places (reach: {}, of them {} in the rock where it starts); stood on (look, cm): {on:?}",
        at.len(),
        plain.len(),
        plain.keys().filter(|k| k.2 == 0 && !g.fits(plain[*k], 0, STAND)).count()
    );
    bad.sort();
    bad.truncate(20);
    assert!(bad.is_empty(), "{bad:#?}");
    assert!(at.keys().map(|k| k.2).max().unwrap() <= 3 * M);
}

// ---- 3. The bots -------------------------------------------------------------

fn flag_setup(map: u8) -> Setup {
    Setup {
        mode: mode::FLAG,
        map,
        bots: 1,
        fill: true,
        takeover: true,
    }
}

/// The bot alone, the flag laid at `at`: how long it takes to take it
/// (within 40 s) and to bring it home (within 60 s), and where the bot is
/// when it has not. With `lying` the flag is kept from going back to
/// the middle, as `tests31` keeps it; without, it goes back after 15 s.
fn fetch(at: (P, i32), n: u64, lying: bool) -> (Option<i64>, Option<i64>, String) {
    let (k, _) = archipelago();
    let mut s = State::new();
    s.open(31_000 + n);
    let a = s.join_with(b"Ett", Some(flag_setup(k))).unwrap();
    let bot = (0..SLOTS)
        .find(|&i| s.fig[i].present && s.fig[i].bot)
        .unwrap();
    s.advance(s.round_t0 + FREEZE + 200);
    s.fig[a].alive = false;
    s.fig[a].back_at = NEVER;
    let t0 = s.t;
    s.flag = Flag {
        p: (at.0 .0, at.0 .1, at.1),
        by: NOBODY,
        since: t0,
    };
    while s.flag.by == NOBODY && s.t < t0 + 40_000 {
        s.advance(s.t + 100);
        if lying {
            s.flag.since = s.t;
        }
    }
    let q = s.fig[bot].body(s.t);
    let wh = show(q.p, q.z);
    if usize::from(s.flag.by) != bot {
        return (None, None, wh);
    }
    let took = s.t - t0;
    let taken = s.t;
    while s.phase == Phase::Play && s.t < taken + 60_000 {
        s.advance(s.t + 100);
    }
    let home = (s.winner == s.fig[bot].team).then_some(s.t - taken);
    (Some(took), home, wh)
}

/// Where fynd 3 has the bot held up: on the ridge's eastern part three
/// metres up, over the cave and along its edge by the bay; on the boat
/// in the boathouse; and inside the cottage by its east wall.
fn held_up(p: P, z: i32) -> bool {
    let (x, y) = (p.0.abs(), p.1.abs());
    let ridge = z == 3 * M && (17 * M..=26 * M).contains(&x) && (12 * M..=18 * M).contains(&y);
    let boat = z == 6 * M / 5;
    let cottage = z == 2 * M && (17 * M..=19 * M).contains(&x) && (2 * M..=4 * M).contains(&y);
    ridge || boat || cottage
}

/// Fynd 3. A flag that falls on the ridge over the cave or on its edge
/// by the bay, on the boat in the boathouse, or inside the cottage in
/// its south-eastern corner is out of the bot's reach. The bots' lattice
/// has one height a point (the notes say so for the cave), and the bot
/// goes to where its lattice has the flag: three metres under it in the
/// cave or on the bay, outside the boathouse's south wall, outside the
/// cottage's east wall. There it stands until the flag goes back to the
/// middle. Kept lying as `tests31` keeps the flag, it is not taken in
/// 40 s; let go back, the bot takes it after 19 to 22 s, in the middle.
/// Over the cave on both halves (in 17 to 20 rooms of 20); the edge, the
/// boat and the cottage on the first team's half only (20 of 20): turned,
/// the same places are reached (0 to 2 of 20), for the lattice takes its
/// squares on the side of +x and +y (`tests31`).
#[test]
#[ignore = "fynd 3"]
fn review_0110_a_bot_takes_a_flag_on_the_ridge_the_boat_or_in_the_cottage() {
    let at: Vec<(P, i32)> = [
        ((-245, 165), 60),
        ((-215, 165), 60),
        ((-185, 165), 60),
        ((-178, 124), 60),
        ((-131, -111), 24),
        ((-179, 34), 40),
    ]
    .iter()
    .flat_map(|&((x, y), z)| [((x * T, y * T), z * M / 20), ((-x * T, -y * T), z * M / 20)])
    .collect();
    let mut bad = Vec::new();
    for (n, &a) in at.iter().enumerate() {
        assert!(held_up(a.0, a.1));
        let mut missed = 0;
        let mut wh = String::new();
        for seed in 0..20 {
            let (took, home, w) = fetch(a, 20 * n as u64 + seed, true);
            if took.is_none() || home.is_none() {
                missed += 1;
                wh = w;
            }
        }
        let (took_back, _, _) = fetch(a, n as u64, false);
        println!(
            "flag at {}: kept lying, not taken and home in {missed} rooms of 20, the bot at {wh}; \
             let go back, taken after {took_back:?} ms",
            show(a.0, a.1)
        );
        if missed > 0 {
            bad.push(format!(
                "{}: {missed} of 20, the bot at {wh}",
                show(a.0, a.1)
            ));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The bot alone takes the flag wherever a figure can stand, every three
/// metres of the places one gets to, and brings it home: on the slabs,
/// the jetty, the steps and stairs, the slopes, by the doors and corner
/// boards, in the cave and in the boathouse. It is not held up anywhere
/// but where fynd 3 has it; those places are printed. (Green.)
#[test]
fn review_0110_a_bot_takes_the_flag_wherever_one_stands() {
    let (_, map) = archipelago();
    let lattice: Vec<(P, i32)> = places(map)
        .into_iter()
        .filter(|x| x.0 .0.div_euclid(M / 2) % 6 == 0 && x.0 .1.div_euclid(M / 2) % 6 == 0)
        .collect();
    let (mut took, mut home, mut held, mut bad) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (n, &a) in lattice.iter().enumerate() {
        match fetch(a, 100 + n as u64, true) {
            (Some(t), Some(h), _) => {
                took.push(t);
                home.push(h);
            }
            (_, _, wh) if held_up(a.0, a.1) => {
                held.push(format!("{} (the bot at {wh})", show(a.0, a.1)))
            }
            (t, h, wh) => bad.push(format!("{}: {t:?} {h:?}, the bot at {wh}", show(a.0, a.1))),
        }
    }
    took.sort_unstable();
    home.sort_unstable();
    println!(
        "{} places; taken after {} ms at the median and {} at most, home after {} and {}; held \
         up as fynd 3 has it: {held:?}",
        lattice.len(),
        took[took.len() / 2],
        took[took.len() - 1],
        home[home.len() / 2],
        home[home.len() - 1]
    );
    assert!(lattice.len() > 200, "{}", lattice.len());
    assert!(bad.is_empty(), "{bad:#?}");
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0) % n.max(1)
    }
}

/// Granskning 0103's person who plays (`review_0103::Player`): it buys a
/// long weapon, goes for the flag by the bots' own ways, home with it or
/// after the one who carries it, jumping where it is held up, and fires
/// at its foe whenever it sees it within 30 m, a little off.
struct Player {
    seq: u16,
    still: (P, i64),
    dice: Dice,
}

impl Player {
    fn new(seed: u64) -> Player {
        Player {
            seq: 0,
            still: ((0, 0), 0),
            dice: Dice(seed),
        }
    }

    fn step(&mut self, s: &mut State, me: usize, foe: usize) {
        let now = s.t;
        let f = s.fig[me];
        if !f.alive || s.phase == Phase::Lobby || s.phase == Phase::MatchEnd {
            return;
        }
        if s.phase == Phase::Freeze && f.primary == weapons::NONE {
            let fac = s.faction_of(me);
            for (k, w) in [
                weapons::RIFLE,
                weapons::AUTO_RIFLE,
                weapons::SMG,
                weapons::SHOTGUN,
            ]
            .into_iter()
            .enumerate()
            {
                if faction::sells(fac, w) {
                    self.seq = self.seq.wrapping_add(1 + k as u16);
                    s.input(
                        me,
                        Input::Buy {
                            seq: self.seq,
                            item: w,
                        },
                    );
                }
            }
            return;
        }
        if s.phase != Phase::Play {
            return;
        }
        let map = s.the_map();
        let side = s.side(f.team);
        let p = f.pos(now);
        let by = usize::from(s.flag.by);
        let goal = if by == me {
            map.spawn(side, 2)
        } else if by < SLOTS {
            s.fig[by].pos(now)
        } else {
            (s.flag.p.0, s.flag.p.1)
        };
        let k = (0..s.nav.spots())
            .min_by_key(|&k| dist2(map.spot(k), goal))
            .unwrap();
        let q = if dist2(map.spot(k), goal) < dist2(p, goal) {
            s.nav.toward(p, k, 3).unwrap_or(goal)
        } else {
            goal
        };
        if dist2(self.still.0, p) > i64::from(M / 5).pow(2) {
            self.still = (p, now);
        }
        let jump = now - self.still.1 > 400;
        if jump {
            self.still = (p, now);
        }
        let yaw = trig::yaw_of(
            i64::from(q.0) - i64::from(p.0),
            i64::from(q.1) - i64::from(p.1),
        );
        self.seq = self.seq.wrapping_add(1);
        s.input(
            me,
            Input::Move {
                seq: self.seq,
                t: now,
                dir: (yaw >> 8) as u8,
                moving: dist2(p, goal) > i64::from(M / 3).pow(2),
                walking: false,
                duck: false,
                jump,
                sprint: false,
                slide: false,
            },
        );
        let g = s.fig[foe];
        if !g.alive {
            return;
        }
        let eye = shot::eye_of(&f.body(now));
        let chest = shot::chest_of(&g.body(now));
        let (dx, dy, dz) = (chest.0 - eye.0, chest.1 - eye.1, chest.2 - eye.2);
        let flat = geo::isqrt(dx * dx + dy * dy);
        if flat > 30 * i64::from(M) || !shot::clear(&s.ground(), eye, chest) {
            return;
        }
        let off = |d: &mut Dice, e: i64| (d.below(2 * e as u64 + 1) as i64 - e) as i32;
        let yaw = (i32::from(trig::yaw_of(dx, dy)) + off(&mut self.dice, 500)) as u16;
        let pitch = trig::pitch_of(flat, dz) + off(&mut self.dice, 250) as i16;
        if f.hand != 0 && f.primary != weapons::NONE {
            self.seq = self.seq.wrapping_add(1);
            s.input(
                me,
                Input::Hand {
                    seq: self.seq,
                    slot: 0,
                },
            );
        }
        self.seq = self.seq.wrapping_add(1);
        s.input(
            me,
            Input::Shot {
                seq: self.seq,
                t: now,
                yaw,
                pitch,
                force: 0,
            },
        );
    }
}

fn haps_since(s: &State, from: u32) -> Vec<Hap> {
    let n = (s.hap_seq.wrapping_sub(from) as usize).min(HAPS);
    (0..n)
        .map(|k| s.haps[(s.hap_seq as usize - n + k) % HAPS])
        .collect()
}

/// What matches of a bot against the person who plays came to on a map:
/// rounds won by the person and by the bot, the bot's takings of the
/// flag, its shots and hits, who put out whom, and the scores.
#[derive(Debug, Default)]
struct Matches {
    rounds: [u32; 2],
    bot_took: u32,
    shots: [u32; 2],
    hits: [u32; 2],
    outs: [u32; 2],
    scores: Vec<[u8; 2]>,
    /// The bot's longest stand within half a metre, alive in play, the
    /// person out or more than 13 m away (as `review_0103` measures it),
    /// in ms, and where.
    stood: (i64, String),
}

fn against_one_who_plays(name: &str, seeds: std::ops::Range<u64>) -> Matches {
    let k = index_of(name);
    let mut r = Matches::default();
    for seed in seeds {
        let mut s = State::new();
        s.open(1_037 + seed);
        let me = s.join_with(b"Ett", Some(flag_setup(k))).unwrap();
        let bot = (0..SLOTS)
            .find(|&i| s.fig[i].present && s.fig[i].bot)
            .unwrap();
        assert_eq!(s.the_map().name, name);
        s.fig[bot].mind.skill = (seed % 3 + 1) as u8;
        let mut player = Player::new(7 + seed);
        let m0 = s.matches;
        let mut from = s.hap_seq;
        let mut score = [0u8; 2];
        let mut stood = ((0, 0), s.t);
        while s.matches == m0 && s.t < 30 * 60_000 {
            s.advance(s.t + 50);
            player.step(&mut s, me, bot);
            let b = s.fig[bot].body(s.t);
            let fighting =
                s.fig[me].alive && dist2(b.p, s.fig[me].pos(s.t)) < i64::from(13 * M).pow(2);
            if !s.fig[bot].alive
                || s.phase != Phase::Play
                || fighting
                || dist2(b.p, stood.0) > i64::from(M / 2).pow(2)
            {
                stood = (b.p, s.t);
            } else if s.t - stood.1 > r.stood.0 {
                r.stood = (s.t - stood.1, show(b.p, b.z));
            }
            for h in haps_since(&s, from) {
                let by_bot = usize::from(usize::from(h.a) == bot);
                if h.kind == hap::FLAG && h.b == what::TAKEN && by_bot == 1 {
                    r.bot_took += 1;
                }
                if h.kind == hap::ROUND && h.a < 2 {
                    r.rounds[usize::from(h.a != s.fig[me].team)] += 1;
                }
                if h.kind == hap::SHOT {
                    r.shots[by_bot] += 1;
                    r.hits[by_bot] += u32::from(usize::from(h.b) < SLOTS);
                }
                if h.kind == hap::OUT {
                    r.outs[by_bot] += 1;
                }
            }
            from = s.hap_seq;
            if s.phase == Phase::MatchEnd {
                score = s.score;
            }
        }
        r.scores.push(score);
    }
    r
}

/// Fynd 2. Against granskning 0103's person who plays, six matches with a
/// bot of each skill: on Gården the bot wins 11 rounds of 32 and two
/// matches; on Skärgården one round of 25 and no match.
/// The person is at the flag first (both sides are as far from it, and
/// the bot is there about a second later), and the bot, after it in the
/// bends, seldom sees it to fire. Held: the bot wins a quarter of the
/// rounds on Skärgården.
#[test]
#[ignore = "fynd 2"]
fn review_0110_a_bot_wins_rounds_against_one_who_plays_on_the_archipelago() {
    let mut share = 0.0;
    for name in ["Gården", "Skärgården"] {
        let r = against_one_who_plays(name, 0..6);
        println!("{name}: {r:?}");
        share = f64::from(r.rounds[1]) / f64::from(r.rounds[0] + r.rounds[1]);
    }
    assert!(
        share >= 0.25,
        "the bot won {:.0} % of the rounds",
        100.0 * share
    );
}

// ---- 4. Both sides alike ----------------------------------------------------

/// Two people who play alike, granskning 0103's person on either side,
/// ten matches on each flag map: each side is as quick to the flag, a
/// little under 10 s at the median when it is there first. Printed:
/// rounds won by each side, and who was at the flag first. (Green. Team
/// 0 wins three rounds in five on Gården as on Skärgården: not the map's
/// doing.)
#[test]
fn review_0110_two_who_play_alike_are_as_quick_to_the_flag_from_either_side() {
    for name in ["Gården", "Skärgården"] {
        let k = index_of(name);
        let mut wins = [0u32; 2];
        let mut first: [Vec<i64>; 2] = [Vec::new(), Vec::new()];
        for seed in 0..10u64 {
            let mut s = State::new();
            s.open(500 + seed);
            let setup = Setup {
                fill: false,
                ..flag_setup(k)
            };
            let a = s.join_with(b"Ett", Some(setup)).unwrap();
            let b = s.join(b"Tva").unwrap();
            let (mut pa, mut pb) = (Player::new(11 + seed), Player::new(97 + seed));
            let m0 = s.matches;
            let mut from = s.hap_seq;
            let (mut began, mut taken) = (0i64, false);
            while s.matches == m0 && s.t < 30 * 60_000 {
                s.advance(s.t + 50);
                if s.phase == Phase::Freeze {
                    began = s.round_t0 + FREEZE;
                    taken = false;
                }
                pa.step(&mut s, a, b);
                pb.step(&mut s, b, a);
                for h in haps_since(&s, from) {
                    if h.kind == hap::FLAG && h.b == what::TAKEN && !taken {
                        taken = true;
                        let team = s.fig[usize::from(h.a)].team;
                        first[usize::from(team)].push(s.t - began);
                    }
                    if h.kind == hap::ROUND && h.a < 2 {
                        wins[usize::from(h.a)] += 1;
                    }
                }
                from = s.hap_seq;
            }
        }
        let median = |v: &mut Vec<i64>| {
            v.sort_unstable();
            v[v.len() / 2]
        };
        let (m0, m1) = (median(&mut first[0]), median(&mut first[1]));
        println!(
            "{name}: rounds won by side {wins:?}; first at the flag {} and {} times, at the \
             median after {m0} and {m1} ms",
            first[0].len(),
            first[1].len()
        );
        assert!(m0.abs_diff(m1) <= 500, "{name}: {m0} and {m1} ms");
    }
}

// ---- 5. The tests the branch changed ----------------------------------------

/// `review`'s test of a jump in the freeze looks for the first place of
/// a team on level ground, since Arena 31 level at the height of the
/// place and not only on the floor. On the other maps it finds the place
/// it found before, on the floor, for both sides, but on Fjället: there
/// it now stands at the first place a figure wakes, on a layer five
/// centimetres up, where it stood at the second, on the floor. Level
/// ground either way, and what the trial holds is held there as well:
/// nothing is lost. (Green.)
#[test]
fn review_0110_the_jump_trial_stands_where_it_stood_on_the_other_maps() {
    let mut moved = Vec::new();
    for map in MAPS
        .iter()
        .filter(|m| m.name != "Skärgården" && !m.plays(crate::mode::RACE))
    {
        let ground = map.ground();
        let level = |p: P, lvl: Option<i32>| {
            let lvl = lvl.unwrap_or_else(|| ground.support(p, 3 * M));
            (-3..=3).all(|dx| {
                (-3..=3)
                    .all(|dy| ground.support((p.0 + dx * M / 4, p.1 + dy * M / 4), 3 * M) == lvl)
            })
        };
        for side in 0..2u8 {
            let home: Vec<P> = (0..map.wake.len().max(5))
                .map(|k| {
                    if map.plays(mode::LAST) {
                        (
                            map.wake[k % map.wake.len()].0,
                            map.wake[k % map.wake.len()].1,
                        )
                    } else {
                        map.spawn(side, k)
                    }
                })
                .collect();
            let before = home.iter().position(|&p| level(p, Some(0))).unwrap();
            let now = home.iter().position(|&p| level(p, None)).unwrap();
            if before != now {
                let up = ground.support(home[now], 3 * M);
                moved.push((map.name, side, before, now, up * 100 / M));
                assert!(up < geo::STEP, "{}: {} cm", map.name, up * 100 / M);
            }
        }
    }
    println!("moved (map, side, place before, now, cm up): {moved:?}");
    let names: Vec<&str> = moved.iter().map(|m| m.0).collect();
    assert_eq!(names, ["Fjället", "Fjället"]);
}
