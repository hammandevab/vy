//! Granskning 0117 (Arena 32, grenen racet): Racet på Virveln, sex
//! cyklar med en förare och en passagerare på var, prövat av någon som
//! inte skrev det. A test marked `#[ignore = "fynd N"]` fails on the
//! branch as reviewed and shows finding N of `docs/reviews/0117-racet.md`;
//! the others hold on it, and those that measure print what they found.

use crate::geo::{M, P, STAND};
use crate::maps::{look, Map, MAPS};
use crate::race::{self, item, BIKES, LAPS};
use crate::shot::{self, V};
use crate::virveln::{CUT, CUT_AT, GATES, LINE, TOLL};
use crate::weapons::{self, gear};
use crate::{hap, mode, trig, Hap, Input, Phase, Setup, State, FREEZE, FULL, SLOTS};

const NEVER: i64 = i64::MAX;

/// A little chance of the trial's own, the same on every machine.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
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

fn virveln() -> (u8, &'static Map) {
    let k = MAPS.iter().position(|m| m.name == "Virveln").unwrap();
    (k as u8, &MAPS[k])
}

fn setup(bots: u8) -> Setup {
    Setup {
        mode: mode::RACE,
        map: crate::ANY_MAP,
        bots,
        fill: true,
        takeover: false,
    }
}

/// A room racing, a person in it in the seat asked for (0 either, 1 a
/// rider's, 2 a passenger's); past the first seconds of the race, when
/// nobody fires (as `tests32::racing`).
fn racing(seed: u64, seat: u8, bots: u8) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    let i = s
        .join_seat(b"Granskare", Some(setup(bots)), false, seat)
        .unwrap();
    s.advance(FREEZE + race::HOLD_FIRE + 1);
    assert_eq!(s.phase, Phase::Play);
    (s, i)
}

/// The bots do nothing more: they neither ride on nor shoot.
fn calm(s: &mut State) {
    for f in s.fig.iter_mut() {
        if f.bot {
            f.mind.think_at = NEVER;
            f.trigger = false;
            f.moving = false;
        }
    }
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

fn haps_since(s: &State, from: u32) -> Vec<Hap> {
    let n = (s.hap_seq.wrapping_sub(from) as usize).min(crate::HAPS);
    (0..n)
        .map(|k| s.haps[(s.hap_seq as usize - n + k) % crate::HAPS])
        .collect()
}

/// A person's move for figure `i` towards `q`, with what it presses.
fn toward(s: &State, i: usize, q: P, seq: u16, jump: bool, sprint: bool) -> (Input, u16) {
    let p = s.fig[i].pos(s.t);
    let yaw = trig::yaw_of(i64::from(q.0 - p.0), i64::from(q.1 - p.1));
    let dir = (yaw.wrapping_add(128) >> 8) as u8;
    (
        Input::Move {
            seq,
            t: s.t,
            dir,
            moving: true,
            walking: false,
            duck: false,
            jump,
            sprint,
            slide: false,
        },
        yaw,
    )
}

/// Bike 0's rider, a person, rides along `ways` from where it stands,
/// a step every 30 ms, until its bike has passed gate `gate` or `most` ms
/// are gone: the ms it took, or none.
fn ride_ways(s: &mut State, ways: &[P], gate: u8, most: i64) -> Option<i64> {
    let start = s.t;
    let mut k = 0;
    let mut seq = 1000u16;
    let next = (usize::from(gate) + 1) % GATES.len();
    while s.t < start + most {
        if usize::from(s.race.gate[0]) == next {
            return Some(s.t - start);
        }
        let p = s.fig[0].pos(s.t);
        while k + 1 < ways.len() {
            let (a, b) = (ways[k], ways[k + 1]);
            let past = i64::from(p.0 - a.0) * i64::from(b.0 - a.0)
                + i64::from(p.1 - a.1) * i64::from(b.1 - a.1)
                > 0;
            if apart(a, p) < 3.0 || past {
                k += 1;
            } else {
                break;
            }
        }
        seq = seq.wrapping_add(1);
        let (mv, yaw) = toward(s, 0, ways[k], seq, false, false);
        s.input(0, Input::Aim { yaw, pitch: 0 });
        s.input(0, mv);
        let t = s.t + 30;
        s.advance(t);
    }
    None
}

// ---- 1. The shortcut and its toll ---------------------------------------------

/// Bike 0 alone (the bots calm), from the back straight before the west
/// turn (gate 5 next) to gate 7, along the racing line through the turn
/// or through the shortcut, with money for the toll and without.
fn west(seed: u64, cut: bool, money: u16) -> (i64, State) {
    let (mut s, i) = racing(seed, 1, 1);
    assert_eq!(i, 0);
    calm(&mut s);
    s.fig[1].money = money;
    s.race.gate[0] = 5;
    s.race.tolled = 0;
    // (Past the tunnel's coins: what the bike has is what it had.)
    let from = LINE[24].p;
    s.place(0, from, 49_152);
    s.race.was[0] = (from.0, from.1, 0);
    let mut ways: Vec<P> = vec![LINE[25].p];
    if cut {
        ways.extend(CUT.iter().map(|w| w.p));
    } else {
        ways.extend(LINE[26..].iter().map(|w| w.p));
    }
    ways.push(LINE[0].p);
    ways.push(LINE[1].p);
    let took = ride_ways(&mut s, &ways, 7, 30_000).expect("the bike reached gate 7");
    (took, s)
}

/// Fynd 1. The toll is meant to cost: 150 of the bike's money, or for a
/// bike without it a slip and 30 in harm. But the shortcut saves more
/// than either. From the back straight past the tunnel to gate 7 the bike
/// takes the turn in 8.7 s and the shortcut in 6.6 s; without the money,
/// slipping at the toll and harmed, in 7.5 s. A rider who knows takes the
/// shortcut every lap, money or not; the bots take it only with 250 in
/// the purse (`race_bot::choose`), in a race of bots one lap in twelve.
/// Held: without money the shortcut is no faster than the turn.
#[test]
fn review_0117_the_shortcut_without_money_is_no_faster_than_the_turn() {
    let (turn, _) = west(30, false, 300);
    let (paid, s) = west(30, true, 300);
    assert_eq!(s.purse(0), 300 - race::TOLL_PRICE, "it paid");
    let (broke, s) = west(30, true, 0);
    assert_eq!(s.fig[0].hp, FULL - race::TOLL_HARM, "it was harmed");
    println!(
        "to gate 7: the turn {:.2} s, the shortcut paid {:.2} s, without money {:.2} s",
        turn as f64 / 1000.0,
        paid as f64 / 1000.0,
        broke as f64 / 1000.0
    );
    assert!(
        broke >= turn,
        "{broke} ms through the shortcut without money, {turn} ms round"
    );
}

/// Fynd 4. The toll is the part of the lane between the gantry's two
/// posts, which stand on the tyres beside the lane, a metre high: a bike
/// jumps up on them. On the eastern tyres, its middle less than ten
/// centimetres outside the lane (the toll's edge), a bike passes the
/// post with five centimetres to spare and is never in the toll: it
/// pays nothing and does not slip. Held: a bike that comes past the
/// gantry in the lane pays.
#[test]
fn review_0117_nobody_rides_past_the_toll_on_the_tyres() {
    let (_, map) = virveln();
    let g = map.ground();
    let (_, y0, x1, y1) = TOLL;
    // From the lane a jump eastwards lands on the tyres beside it.
    let mut b = g.stand((x1 - 6 * M / 10, y1 + 3 * M), 0);
    assert_eq!(b.z, 0);
    let w = race::paced(
        crate::want_of(weapons::BIKE, 64, true, false, false, false),
        race::PACE,
    );
    b.jump();
    for _ in 0..80 {
        b = g.walk(b, &w, 25);
        if !b.air {
            break;
        }
    }
    println!("a jump from the lane eastwards lands at {}", show(b.p, b.z));
    assert_eq!(b.z, M, "on the tyres");
    assert!(b.p.0 > x1 && b.p.1 > y1 && b.p.1 < 18 * M);
    // Along them, its middle 5 cm outside the toll, due south.
    let (mut s, i) = racing(31, 1, 1);
    assert_eq!(i, 0);
    calm(&mut s);
    s.fig[1].money = 1_000;
    s.race.tolled = 0;
    s.race.gate[0] = 6;
    let x = x1 + M / 20;
    let from = (x, y1 + 3 * M);
    s.place_on(0, from, M, 32_768);
    s.race.was[0] = (from.0, from.1, M);
    let ways = [(x, y0 - 4 * M), (x, -20 * M)];
    let took = ride_ways(&mut s, &ways, 6, 8_000);
    let p = s.fig[0].body(s.t);
    println!(
        "on the tyres past the gantry: gate 6 after {took:?} ms, at {}, purse {} of 1000, slipping {}",
        show(p.p, p.z),
        s.purse(0),
        s.race.slip[0].1 > s.t
    );
    assert!(took.is_some(), "past the post and through gate 6");
    assert!(s.purse(0) < 1_000, "it paid");
}

/// Fynd 5. Two bikes that come over the line in the same beat of the
/// race (a tenth of a second, 1.2 m at a bike's pace) are taken in the
/// order of their numbers: bike 0 wins though bike 3 is a metre and a
/// half further over the line. Held: the one further over wins.
#[test]
fn review_0117_in_a_close_finish_the_one_first_over_the_line_wins() {
    let (mut s, _) = racing(32, 1, 1);
    calm(&mut s);
    for k in [0, 3] {
        s.race.lap[k] = LAPS - 1;
        s.race.gate[k] = 0;
    }
    let line = GATES[0];
    let y = line.at.1;
    s.place(0, (line.x0 + M / 10, y), 16_384);
    s.place(6, (line.x0 + 16 * M / 10, y + 2 * M), 16_384);
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.phase, Phase::MatchEnd);
    assert_eq!(s.winner, 3, "bike 3 was further over the line");
}

/// Fynd 6. A homing shell flies first to the point of the racing line
/// after the one nearest its bike. In the shortcut's lane that point is
/// in the west turn, behind the tyres and the tents: the shell bursts at
/// once at the lane's tyres, two metres from its own bike, and harms its
/// rider (its own team's part, `TEAM_HARM_NADE`). Held: a shell fired in
/// the lane leaves its own bike whole.
#[test]
fn review_0117_a_shell_fired_in_the_shortcut_leaves_its_own_bike_whole() {
    let (mut s, _) = racing(33, 1, 1);
    calm(&mut s);
    let lane = (-485 * (M / 10), 0);
    s.place(0, lane, 32_768);
    s.race.item[0] = item::DRONE;
    let from = s.hap_seq;
    s.input(
        0,
        Input::Ability {
            seq: 1,
            yaw: 32_768,
            pitch: 0,
        },
    );
    s.advance(s.t + 1_000);
    let hits: Vec<String> = haps_since(&s, from)
        .iter()
        .filter(|h| h.kind == hap::HIT)
        .map(|h| format!("{} hit {} for {}", h.a, h.b, h.c))
        .collect();
    println!(
        "a shell fired in the lane: {hits:?}; bike 0's rider has {} of 100",
        s.fig[0].hp
    );
    assert_eq!(s.fig[0].hp, FULL, "{hits:?}");
}

// ---- 2. The gates ------------------------------------------------------------------

/// Nobody gets round a gate: just beyond both its ends, the whole way
/// across, stands something higher than a bike reaches from anywhere it
/// rides (the deck, 3 m, and a jump of a metre and a step: 4.3 m), and
/// each gate is deeper than a boosted bike goes in two beats, so that it
/// is in it at a beat. The shortcut is inside gate 6, and the bridge
/// and its jump between gates 4 and 5. (Green.)
#[test]
fn review_0117_no_way_round_a_gate() {
    let (_, map) = virveln();
    let g = map.ground();
    let reach = 3 * M + M + crate::geo::STEP;
    let beat = i64::from(weapons::BIKE_SPEED) * i64::from(race::BOOST_PACE) / 1000 * race::BEAT;
    let mut open = Vec::new();
    for (n, gate) in GATES.iter().enumerate() {
        let across_x = gate.x1 - gate.x0 > gate.y1 - gate.y0;
        let deep = if across_x {
            gate.y1 - gate.y0
        } else {
            gate.x1 - gate.x0
        };
        assert!(
            i64::from(deep) >= 2 * beat,
            "gate {n}: {deep} deep, {beat} a beat"
        );
        let t = M / 20;
        let mut k = 0;
        loop {
            let (a, b) = if across_x {
                let y = gate.y0 + k * t;
                if y > gate.y1 {
                    break;
                }
                ((gate.x0 - t, y), (gate.x1 + t, y))
            } else {
                let x = gate.x0 + k * t;
                if x > gate.x1 {
                    break;
                }
                ((x, gate.y0 - t), (x, gate.y1 + t))
            };
            for q in [a, b] {
                if g.support(q, 20 * M) < reach {
                    open.push(format!("gate {n}: {}", show(q, g.support(q, 20 * M))));
                }
            }
            k += 1;
        }
    }
    open.truncate(20);
    assert!(open.is_empty(), "{open:#?}");
}

// ---- 3. Lines of sight ---------------------------------------------------------

fn eye(p: (P, i32)) -> V {
    (
        i64::from(p.0 .0),
        i64::from(p.0 .1),
        i64::from(p.1) + shot::EYE,
    )
}

/// Where a bike rides on Virveln, on a lattice three metres apart, as
/// `review_0108::lattice` (the track, its four steps of banking and the
/// bridge's deck; not the tyres).
fn lattice(map: &Map) -> Vec<(P, i32)> {
    let g = map.ground();
    let step = 3 * M;
    let levels = [0, M / 4, M / 2, 3 * M / 4, M, 3 * M];
    let mut out = Vec::new();
    let mut x = -map.hx + step / 2;
    while x < map.hx {
        let mut y = -map.hy + step / 2;
        while y < map.hy {
            for &l in &levels {
                let top = g.support((x, y), l + M / 8);
                let under = g.underfoot((x, y), top);
                if top == l
                    && g.fits((x, y), top, STAND)
                    && !matches!(
                        under,
                        Some(look::TYRES | look::BARRIER | look::STANDS | look::TENTS)
                    )
                    && !out.contains(&((x, y), top))
                {
                    out.push(((x, y), top));
                }
            }
            y += step;
        }
        x += step;
    }
    out
}

/// A line of sight: its length in metres and the places at its ends.
type Line = (f64, (P, i32), (P, i32));

/// How open Virveln is, measured as granskning 0108 measured the other
/// maps: of the pairs of places thirty metres or more apart, the share
/// that see each other eye to eye; the lines, longest first; and those
/// that cross the infield.
fn openness() -> (f64, Vec<Line>, Vec<Line>) {
    let (_, map) = virveln();
    let g = map.ground();
    let all = lattice(map);
    let (mut pairs, mut seen) = (0u64, 0u64);
    let (mut lines, mut across, mut lane) = (Vec::new(), Vec::new(), 0usize);
    for (i, &a) in all.iter().enumerate() {
        for &b in &all[i + 1..] {
            pairs += 1;
            let d = apart(a.0, b.0);
            if d < 30.0 || !shot::clear(&g, eye(a), eye(b)) {
                continue;
            }
            seen += 1;
            lines.push((d, a, b));
            // Across the infield: the line two metres or more inside the
            // tents' edge (23 m from the oval's spine) somewhere, but for
            // the shortcut's lane through the west of it (x -53 to -43).
            let deepest = (0..=50)
                .filter_map(|k| {
                    let f = f64::from(k) / 50.0;
                    let x = m(i64::from(a.0 .0)) * (1.0 - f) + m(i64::from(b.0 .0)) * f;
                    let y = m(i64::from(a.0 .1)) * (1.0 - f) + m(i64::from(b.0 .1)) * f;
                    if (-54.0..=-42.0).contains(&x) {
                        None
                    } else if x.abs() <= 40.0 {
                        Some(y.abs())
                    } else {
                        Some((x.abs() - 40.0).hypot(y))
                    }
                })
                .fold(f64::MAX, f64::min);
            if a.0 .1.signum() != b.0 .1.signum()
                && [a.0 .0, b.0 .0].iter().all(|&x| x < -40 * M)
                && d > 60.0
            {
                lane += 1;
            }
            if deepest < 21.0 {
                across.push((d, a, b));
            }
        }
    }
    lines.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    println!(
        "Virveln: {} places, {:.2} % of the pairs 30 m or more apart see each other ({seen} of {pairs}); \
         over 60 m {}, over 100 m {}",
        all.len(),
        100.0 * seen as f64 / pairs as f64,
        lines.iter().filter(|l| l.0 > 60.0).count(),
        lines.iter().filter(|l| l.0 > 100.0).count()
    );
    for (d, a, b) in lines.iter().take(4) {
        println!("  {d:.1} m: {} - {}", show(a.0, a.1), show(b.0, b.1));
    }
    println!("  through the shortcut's lane from the south half of the west turn to the north, over 60 m: {lane}");
    (100.0 * seen as f64 / pairs as f64, lines, across)
}

/// Nobody sees across the infield: no line of sight goes two metres or
/// more inside the tents' edge, from one straight to the other or one
/// turn to the other. Lines that cut the inside of a turn, grazing the
/// corners of the tents, do not count, nor the shortcut's lane, which is
/// straight from mouth to mouth: from the south of the west turn one
/// sees through it to the end of the back straight, 67 m. (Green: those
/// through the lane are counted.)
#[test]
fn review_0117_nobody_sees_across_the_infield() {
    let (_, _, across) = openness();
    let rows: Vec<String> = across
        .iter()
        .take(10)
        .map(|(d, a, b)| format!("{d:.1} m: {} - {}", show(a.0, a.1), show(b.0, b.1)))
        .collect();
    assert!(rows.is_empty(), "{rows:#?}");
}

/// Fynd 2. The owner does not want great open spaces to shoot over. The
/// infield hides one side of the oval from the other, but each straight
/// is an open lane of 120 to 132 metres, into both turns: of the pairs of
/// places 30 m or more apart, 15 % see each other, against 5.4 % on
/// Staden, 1.15 % on Fjället and none on Djungeln and Skärgården
/// (granskning 0108 and 0110). Held: no more open than Staden.
#[test]
#[ignore = "fynd 2"]
fn review_0117_virveln_is_no_more_open_than_staden() {
    let (share, lines, _) = openness();
    assert!(
        share <= 5.5,
        "{share:.2} % see each other; the longest {:.1} m",
        lines[0].0
    );
}

// ---- 4. The bots --------------------------------------------------------------

/// What the bots did in a whole race.
#[derive(Debug, Default)]
struct Ride {
    took: i64,
    winner: u8,
    laps: [u8; BIKES],
    bridge: u32,
    tunnel: u32,
    cut: u32,
    paid: u32,
    stuck: u32,
    toll_outs: u32,
    outs: u32,
    shots: u32,
    hits: u32,
    items: u32,
}

/// A race of bots, a person sitting still on a passenger's seat, watched
/// a tenth of a second at a time.
fn bots_race(seed: u64, bots: u8) -> Ride {
    let (mut s, me) = racing(seed, 2, bots);
    let start = s.t;
    let matches = s.matches;
    let mut r = Ride::default();
    let mut seq = s.hap_seq;
    // (After granskningen: the person rides as a bot would every other
    // lap, when the two on its bike have changed places.)
    let mut moves = 0u16;
    let mut high = [false; BIKES];
    let mut low = [false; BIKES];
    while s.t < start + 11 * 60_000 {
        crate::tests32::person_rides(&mut s, me, &mut moves);
        let t = s.t + 100;
        s.advance(t);
        let haps = haps_since(&s, seq);
        seq = s.hap_seq;
        let mut tolled = [false; BIKES];
        for h in &haps {
            match h.kind {
                hap::RACE if h.b == race::what::TOLL => {
                    r.cut += 1;
                    r.paid += u32::from(h.c == 1);
                    tolled[usize::from(h.a)] = h.c == 0;
                }
                hap::RACE if h.b == race::what::ITEM => r.items += 1,
                hap::OUT => {
                    r.outs += 1;
                    if h.a == h.b && h.c == weapons::BLAST {
                        if tolled[usize::from(h.a) / 2] {
                            r.toll_outs += 1;
                        } else {
                            r.stuck += 1;
                        }
                    }
                }
                hap::SHOT => r.shots += 1,
                hap::HIT => r.hits += 1,
                _ => {}
            }
        }
        // The bridge: up on the deck; the tunnel: under it.
        for k in 0..BIKES {
            let f = &s.fig[2 * k];
            if !f.alive {
                continue;
            }
            let b = f.body(s.t);
            let under = b.p.0.abs() < 10 * M && b.p.1 > 20 * M;
            if under && b.z > 2 * M && !high[k] {
                r.bridge += 1;
                high[k] = true;
            }
            if under && b.z < M && !low[k] {
                r.tunnel += 1;
                low[k] = true;
            }
            if !under {
                high[k] = false;
                low[k] = false;
            }
        }
        if s.phase == Phase::MatchEnd && s.matches == matches {
            break;
        }
    }
    r.took = s.t - start;
    r.winner = s.winner;
    r.laps = s.race.lap;
    r
}

/// The bots ride the whole race: when one has ridden the eight laps the
/// other bots' bikes have ridden six or more (bike 0, whose passenger is
/// the person sitting still and shooting nobody, five or more), each
/// takes the bridge and the tunnel, and none is stuck so long that it
/// falls (`race_bot`'s `STUCK_OUT`) more than twice a race. (Green: in
/// four races none was stuck; what they did is printed, among it how
/// often they took the shortcut.)
#[test]
fn review_0117_the_bots_ride_every_way_and_are_not_stuck() {
    let mut cut = 0;
    for seed in 40..44 {
        let r = bots_race(seed, 1);
        println!("seed {seed}: {r:?}");
        assert!(usize::from(r.winner) < BIKES, "seed {seed}: nobody won");
        // (Bike 0's passenger is the person, who sits still: it shoots
        // nobody and falls behind, as in `tests32`.)
        assert!(
            r.laps[1..].iter().all(|&l| l >= LAPS - 2),
            "seed {seed}: {:?}",
            r.laps
        );
        assert!(r.laps[0] >= LAPS - 3, "seed {seed}: {:?}", r.laps);
        assert!(r.bridge >= 6 && r.tunnel >= 6, "seed {seed}");
        assert!(r.stuck <= 2, "seed {seed}: {} stuck", r.stuck);
        cut += r.cut;
    }
    println!("the shortcut was taken {cut} times in four races of six bikes and eight laps");
}

// ---- 5. Who wins -------------------------------------------------------------

/// How a person plays bike 0 against the bots.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Plan {
    /// Rides the line as the bots' best does, its passenger a bot (the
    /// test `tests32::a_player_can_win_against_the_bots`).
    Rides,
    /// The same, and takes the shortcut every lap, money or not.
    Cuts,
    /// Sits on the carrier behind a bot and shoots without missing: at
    /// the chest of the nearest rider it sees within 50 m, where it will
    /// be, and buys the best weapon it has money for.
    Shoots,
}

/// A race of bike 0 played by a person as `plan` says against medium
/// bots: who won, and how often each bike fell.
fn against_bots(seed: u64, plan: Plan) -> (u8, [u8; BIKES], i64) {
    let seat = if plan == Plan::Shoots { 2 } else { 1 };
    let (mut s, me) = racing(seed, seat, 1);
    let matches = s.matches;
    let start = s.t;
    if plan != Plan::Shoots {
        s.fig[0].mind.way = race::line_after(s.track(), s.fig[0].pos(s.t)) as u16;
    }
    let mut seq = 0u16;
    let mut pressed = false;
    let mut next_shot = 0i64;
    while s.t < start + 10 * 60_000 {
        // (After granskningen: the two on a bike change places after every
        // lap. The person plays its plan in the place it came in at; in
        // the other it rides as a bot would, or sits still behind.)
        if s.seat_of(me) != me {
            if plan == Plan::Shoots {
                crate::tests32::person_rides(&mut s, me, &mut seq);
            } else if s.fig[1].alive && s.t >= next_shot {
                next_shot = s.t + 100;
                seq = seq.wrapping_add(1);
                shoot_true(&mut s, me, seq);
            }
            let t = s.t + 60;
            s.advance(t);
            if s.phase == Phase::MatchEnd && s.matches == matches {
                break;
            }
            continue;
        }
        match plan {
            Plan::Rides | Plan::Cuts if s.fig[0].alive => {
                if plan == Plan::Cuts {
                    let w = s.fig[0].mind.way;
                    if w == CUT_AT as u16 && apart(LINE[CUT_AT].p, s.fig[0].pos(s.t)) < 5.0 {
                        s.fig[0].mind.way = 512;
                    }
                }
                let (dir, jump, boost) = crate::race_bot::steer(&mut s, 0, true);
                pressed = boost && !pressed;
                seq = seq.wrapping_add(1);
                let t = s.t;
                s.input(
                    0,
                    Input::Move {
                        seq,
                        t,
                        dir,
                        moving: true,
                        walking: false,
                        duck: false,
                        jump,
                        sprint: pressed,
                        slide: false,
                    },
                );
            }
            Plan::Shoots if s.fig[me].alive && s.t >= next_shot => {
                next_shot = s.t + 100;
                seq = seq.wrapping_add(1);
                shoot_true(&mut s, me, seq);
            }
            _ => {}
        }
        let t = s.t + 60;
        s.advance(t);
        if s.phase == Phase::MatchEnd && s.matches == matches {
            break;
        }
    }
    let deaths = core::array::from_fn(|k| s.fig[2 * k].deaths);
    (s.winner, deaths, s.t - start)
}

/// The passenger at `me` buys the best it has money for, uses the bike's
/// item and shoots at the nearest rider it sees, without missing.
pub(crate) fn shoot_true(s: &mut State, me: usize, seq: u16) {
    let now = s.t;
    // (The place it sits in now: the two on a bike change places.)
    let seat = s.seat_of(me);
    let k = race::bike_of(seat);
    let f = s.fig[seat];
    for (it, keep) in [
        (weapons::AUTO_RIFLE, 0),
        (weapons::SMG, 0),
        (gear::VEST_HELMET, 0),
    ] {
        if f.primary == weapons::NONE || it == gear::VEST_HELMET {
            if let Some(p) = s.race_price(seat, it) {
                if s.purse(k) >= p + keep {
                    s.input(me, Input::Buy { seq, item: it });
                    return;
                }
            }
        }
    }
    if s.race.item[k] != item::NONE {
        s.input(
            me,
            Input::Ability {
                seq,
                yaw: f.yaw,
                pitch: 0,
            },
        );
        return;
    }
    if f.primary != weapons::NONE && f.hand != 0 && f.mag[0] + f.spare[0] > 0 {
        s.input(me, Input::Hand { seq, slot: 0 });
        return;
    }
    if f.mag[usize::from(f.hand.min(1))] == 0 {
        s.input(me, Input::Reload { seq });
        return;
    }
    let eye = s.eye_at(seat, now);
    let ground = s.ground();
    let mut best: Option<(i64, V)> = None;
    for o in 0..BIKES {
        let r = 2 * o;
        if o == k || !s.target(r) {
            continue;
        }
        let b = s.fig[r].body(now);
        let step = s.fig[r].step();
        let mut c = shot::chest_of(&b);
        c.0 += i64::from(step.0) * 60;
        c.1 += i64::from(step.1) * 60;
        let d = crate::geo::isqrt((c.0 - eye.0).pow(2) + (c.1 - eye.1).pow(2));
        if d <= 50 * i64::from(M) && shot::clear(&ground, eye, c) && best.is_none_or(|x| d < x.0) {
            best = Some((d, c));
        }
    }
    let Some((flat, c)) = best else {
        return;
    };
    let yaw = trig::yaw_of(c.0 - eye.0, c.1 - eye.1);
    let pitch = trig::pitch_of(flat, c.2 - eye.2);
    s.input(
        me,
        Input::Shot {
            seq,
            t: now,
            yaw,
            pitch,
            force: 0,
        },
    );
}

/// Fynd 3 (the owner's decision). Against five bikes of medium bots, one plays bike 0 in
/// sixteen races: as the author's test player (rides the line as the
/// bots' best, its passenger a bot), the same taking the shortcut every
/// lap, and on the carrier behind a bot, shooting without missing.
/// Printed; held: the rider wins between a third and two thirds of the
/// races as the notes say (half), and the one who sits behind a bot and
/// never misses at least one in six, as many as by chance.
#[test]
fn review_0117_who_wins_against_the_bots() {
    let mut wins = std::collections::HashMap::new();
    for plan in [Plan::Rides, Plan::Cuts, Plan::Shoots] {
        let mut n = 0;
        let mut falls = [0u32; 2];
        for seed in 20..36 {
            let (winner, deaths, took) = against_bots(seed, plan);
            n += usize::from(winner == 0);
            falls[0] += u32::from(deaths[0]);
            falls[1] += deaths[1..].iter().map(|&d| u32::from(d)).sum::<u32>();
            println!("{plan:?} seed {seed}: winner {winner}, falls {deaths:?}, {took} ms");
        }
        println!(
            "{plan:?}: won {n} of 16; bike 0 fell {:.1} times a race, a bot's bike {:.1}",
            f64::from(falls[0]) / 16.0,
            f64::from(falls[1]) / 80.0
        );
        wins.insert(format!("{plan:?}"), n);
    }
    assert!((5..=11).contains(&wins["Rides"]), "{wins:?}");
    assert!(wins["Shoots"] >= 3, "{wins:?}");
}

// ---- 6. The room --------------------------------------------------------------

/// A race with people in it is the same brought forward at once and a
/// millisecond at a time, with what people do in it: two on bike 0 and
/// two on bike 1, riding with moves stamped up to half a second back,
/// jumping, boosting, shooting, buying and using items, and items given
/// to both rooms alike. (`review`'s test of every figure's step leaves
/// the race out, and `tests32` brings one forward without people's
/// moves.) Green.
#[test]
fn review_0117_a_race_with_people_is_the_same_skipped_and_ticked() {
    for seed in 0..3u64 {
        let (mut fast, a) = racing(50 + seed, 1, 1);
        let b = fast.join_seat(b"Tva", None, false, 2).unwrap();
        let c = fast.join_seat(b"Tre", None, false, 1).unwrap();
        let d = fast.join_seat(b"Fyra", None, false, 2).unwrap();
        assert_eq!([a, b, c, d], [0, 1, 2, 3]);
        let mut slow = fast.clone();
        let mut dice = Dice(900 + seed);
        let mut seq = [0u16; 4];
        let mut now = fast.t;
        let end = now + 90_000;
        let mut way = [0usize; 2];
        while now < end {
            now += dice.between(1, 140);
            fast.advance(now);
            slow.advance_by_ticks(now);
            assert_eq!(fast, slow, "seed {seed} at {now}");
            if fast.phase != Phase::Play {
                continue;
            }
            if dice.one_in(40) {
                let k = dice.below(BIKES as u64) as usize;
                let it = 1 + dice.below(u64::from(item::KINDS - 1)) as u8;
                fast.race.item[k] = it;
                slow.race.item[k] = it;
            }
            for (n, &i) in [a, b, c, d].iter().enumerate() {
                if dice.one_in(3) || !fast.fig[i].present {
                    continue;
                }
                seq[n] = seq[n].wrapping_add(1);
                let s = seq[n];
                let input = if race::rides(i) {
                    let k = race::bike_of(i);
                    let p = fast.fig[i].pos(now);
                    if apart(p, LINE[way[k]].p) < 6.0 {
                        way[k] = (way[k] + 1) % LINE.len();
                    }
                    if dice.one_in(50) {
                        way[k] = race::line_after(fast.track(), p);
                    }
                    let (mut mv, yaw) =
                        toward(&fast, i, LINE[way[k]].p, s, dice.one_in(6), dice.one_in(4));
                    if let Input::Move { t, dir, .. } = &mut mv {
                        *t = now - dice.between(-30, 500);
                        *dir = (i64::from(*dir) + dice.between(-10, 10)) as u8;
                    }
                    fast.input(i, Input::Aim { yaw, pitch: 0 });
                    slow.input(i, Input::Aim { yaw, pitch: 0 });
                    if dice.one_in(15) {
                        Input::Ability {
                            seq: s,
                            yaw,
                            pitch: 0,
                        }
                    } else {
                        mv
                    }
                } else {
                    match dice.below(10) {
                        0..=5 => Input::Shot {
                            seq: s,
                            t: now - dice.between(-20, 300),
                            yaw: dice.below(65_536) as u16,
                            pitch: dice.between(-800, 800) as i16,
                            force: 0,
                        },
                        6 => Input::Buy {
                            seq: s,
                            item: [
                                weapons::SMG,
                                weapons::SHOTGUN,
                                weapons::LAUNCHER,
                                gear::VEST_HELMET,
                                race::shop::NITRO,
                                race::shop::OIL,
                                race::shop::MINE,
                                race::shop::DRONE,
                                gear::NADE,
                            ][dice.below(9) as usize],
                        },
                        7 => Input::Ability {
                            seq: s,
                            yaw: dice.below(65_536) as u16,
                            pitch: 0,
                        },
                        8 => Input::Hand {
                            seq: s,
                            slot: dice.below(4) as u8,
                        },
                        _ => Input::Reload { seq: s },
                    }
                };
                fast.input(i, input);
                slow.input(i, input);
                assert_eq!(fast, slow, "seed {seed} at {now}, after {input:?}");
            }
        }
        println!(
            "seed {seed}: laps {:?}, outs {:?}",
            fast.race.lap,
            (0..BIKES)
                .map(|k| fast.fig[2 * k].deaths)
                .collect::<Vec<_>>()
        );
    }
}

/// One alone in a race: bots fill the other eleven seats, the race
/// runs, and when the person leaves the room is empty and waits; one who
/// comes in then begins a race afresh. A race nobody finishes ends after
/// ten minutes with the bike furthest round the winner, and the next
/// begins. (Green.)
#[test]
fn review_0117_one_alone_a_race_nobody_finishes_and_everyone_gone() {
    let (mut s, i) = racing(60, 0, 1);
    assert_eq!(i, 0, "one alone rides");
    assert_eq!(s.people(), 1);
    assert_eq!(s.present(), SLOTS);
    assert!(!s.fig[1].bot || s.fig[1].present);
    s.advance(s.t + 20_000);
    assert!(s.race.lap.iter().any(|&l| l > 0) || s.race.gate.iter().any(|&g| g > 1));
    s.leave(i);
    assert_eq!(s.people(), 0);
    assert_eq!(s.present(), 0);
    let j = s.join_seat(b"Igen", Some(setup(1)), false, 2).unwrap();
    assert_eq!(j, 1);
    s.advance(s.t + FREEZE + 500);
    assert_eq!(s.phase, Phase::Play);
    assert!(s.race.lap.iter().all(|&l| l == 0));
    // Nobody rides: after ten minutes the one furthest round wins.
    calm(&mut s);
    s.race.gate[4] = 3;
    let end = s.phase_end;
    assert!(end <= s.t + race::RACE_TIME);
    s.advance(end + 10);
    assert_eq!(s.phase, Phase::MatchEnd);
    assert_eq!(s.winner, 4);
    s.advance(s.phase_end + 10);
    assert_eq!(s.phase, Phase::Freeze, "the next race");
    assert!(s.race.gate.iter().all(|&g| g == 1));
}
