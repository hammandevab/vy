//! Granskning 0106 (Arena 28, grenen fabriken): Fabriken, a factory hall
//! made into rooms and corridors, and steel doors welded shut that only
//! explosive opens, tried by someone who did not write them. A test
//! marked `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0106-fabriken.md`; the others hold on it,
//! and those that measure print what they found.

use crate::geo::{Ground, Solid, M, MANTLE_TOP, P, STAND};
use crate::maps::{look, Map, MAPS};
use crate::nade::{self, Nade, C4, C4_BREAKS};
use crate::nav::Nav;
use crate::shot::{self, V};
use crate::weapons::{self, C4_HAND};
use crate::{hap, mix, mode, Hap, Input, Phase, Setup, State, NOBODY, SLOTS};

const NEVER: i64 = i64::MAX;
const T: i32 = M / 10;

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

fn fabriken() -> u8 {
    MAPS.iter().position(|m| m.name == "Fabriken").unwrap() as u8
}

fn factory() -> &'static Map {
    &MAPS[usize::from(fabriken())]
}

fn setup(fill: bool, takeover: bool) -> Setup {
    Setup {
        mode: mode::OUT,
        map: fabriken(),
        bots: 1,
        fill,
        takeover,
    }
}

/// A room on Fabriken with `people` people and no bots, in the time to
/// buy.
fn room_of(people: usize, seed: u64) -> State {
    let mut s = State::new();
    s.open(seed);
    s.join_with(b"P0", Some(setup(false, false))).unwrap();
    for k in 1..people {
        s.join(format!("P{k}").as_bytes()).unwrap();
    }
    assert_eq!(s.map, fabriken());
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

/// The solids of `look` that break: their numbers among what breaks, and
/// their places among the solids.
fn breaking(look: u8) -> Vec<(usize, usize)> {
    let map = factory();
    map.break_ids()
        .filter(|&(_, k)| map.solids[k].look == look)
        .collect()
}

/// Explosive set by figure `by` at `p` on what is under it, going off at
/// `fuse`, as `examples/moment.rs` sets it.
fn set_at(s: &mut State, by: usize, p: P, z: i32, fuse: i64) {
    let on = s.ground().stand(p, z);
    let k = s.nades.iter().position(|n| n.kind == nade::FREE).unwrap();
    s.nades[k] = Nade {
        kind: C4,
        by: by as u8,
        team: s.fig[by].team,
        id: s.nade_seq,
        p: (on.p.0, on.p.1, on.z),
        v: (0, 0, 0),
        step_at: NEVER,
        fuse,
    };
    s.nade_seq = s.nade_seq.wrapping_add(1);
}

fn seq(s: &State, i: usize) -> u16 {
    s.fig[i].ack.wrapping_add(1)
}

fn pull(s: &mut State, i: usize, yaw: u16, pitch: i16, force: u8) {
    let (t, q) = (s.t, seq(s, i));
    s.input(
        i,
        Input::Shot {
            seq: q,
            t,
            yaw,
            pitch,
            force,
        },
    );
}

fn m(v: i64) -> f64 {
    v as f64 / f64::from(M)
}

fn at(x: f64, y: f64) -> P {
    ((x * f64::from(M)) as i32, (y * f64::from(M)) as i32)
}

// ---- The plan --------------------------------------------------------------

/// The rooms of the plan (`tools/fabriken.py`) on the first team's half,
/// in metres; the second team's are the same turned half a turn. The
/// middle and the two pipe rooms are both teams'.
const ROOMS: [(&str, i32, i32, i32, i32); 12] = [
    ("kajen", -48, -9, -40, 9),
    ("Lastgården", -40, -10, -29, 10),
    ("Linjen", -29, -3, -13, 3),
    ("Förrådet", -29, 3, -13, 10),
    ("Förrådet", -20, 10, -13, 13),
    ("Verktygsrummet", -29, -10, -13, -3),
    ("Verktygsrummet", -20, -13, -13, -10),
    ("Kontoret", -19, 13, 0, 24),
    ("Labbet", -19, -24, 0, -13),
    ("Lagret", -48, 10, -19, 40),
    ("Pannrummet", -33, -40, -19, -24),
    ("Verkstaden", -48, -40, -19, -10),
];

/// The room a point is in, with the team whose half it is on (1 the
/// first, 2 the second); a figure on a balcony is on it.
fn region(p: P, z: i32) -> String {
    let (x, y) = (m(i64::from(p.0)), m(i64::from(p.1)));
    if x.abs() < 19.0 && y > 24.0 {
        return "norra rörgången".into();
    }
    if x.abs() < 19.0 && y < -24.0 {
        return "södra rörgången".into();
    }
    if x.abs() < 13.0 && y.abs() < 12.0 {
        if z >= 3 * M {
            return format!("balkongen {}", if x < 0.0 { 1 } else { 2 });
        }
        return "mitten".into();
    }
    let (team, x, y) = if x < 0.0 { (1, x, y) } else { (2, -x, -y) };
    for &(name, x0, y0, x1, y1) in &ROOMS {
        if x >= f64::from(x0) && x < f64::from(x1) && y >= f64::from(y0) && y < f64::from(y1) {
            return format!("{name} {team}");
        }
    }
    format!("? {team}")
}

/// The room a point is in, for the team that begins at `side`: the name
/// alone for its own half, "theirs" after it for the other's.
fn own_region(p: P, side: u8) -> String {
    let r = region(p, 0);
    let own = format!(" {}", side + 1);
    let theirs = format!(" {}", 2 - side);
    if let Some(name) = r.strip_suffix(&own) {
        name.to_string()
    } else if let Some(name) = r.strip_suffix(&theirs) {
        format!("{name} (deras)")
    } else {
        r
    }
}

/// Where a figure can stand, on a lattice `step` apart: on the floor, on
/// what a climb from it reaches (a top up to [`MANTLE_TOP`]) and on the
/// balconies, three and a half metres up.
fn places(g: &Ground, step: i32) -> Vec<(P, i32)> {
    let map = factory();
    let mut out = Vec::new();
    let mut x = -map.hx + step / 2;
    while x < map.hx {
        let mut y = -map.hy + step / 2;
        while y < map.hy {
            let p = (x, y);
            let mut tops: Vec<i32> = Vec::new();
            for z in [0, MANTLE_TOP, 7 * M / 2] {
                let top = g.support(p, z);
                let high = top > MANTLE_TOP && top != 7 * M / 2;
                if !high && !tops.contains(&top) && g.fits(p, top, STAND) {
                    tops.push(top);
                }
            }
            for top in tops {
                out.push((p, top));
            }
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

/// Whether one standing at `a` and one at `b` see each other's eyes, and
/// both are places.
fn sees(g: &Ground, a: (P, i32), b: (P, i32)) -> bool {
    shot::clear(g, eye(a.0, a.1), eye(b.0, b.1))
}

fn is_place(g: &Ground, p: P, z: i32) -> bool {
    g.support(p, z) == z && g.fits(p, z, STAND)
}

/// A line of sight: its length in metres and the places at its ends.
type Line = (f64, (P, i32), (P, i32));

/// The longest lines along which two standing figures see each other's
/// eyes, the longest for each pair of rooms: every pair of places two
/// metres apart, then each end moved a quarter of a metre at a time while
/// the line grows.
fn longest_lines(g: &Ground) -> Vec<Line> {
    let all = places(g, 2 * M);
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
    // The longest few for each pair of rooms, grown.
    let mut kept: Vec<Line> = Vec::new();
    let mut seen: Vec<(String, String, u32)> = Vec::new();
    for (d, a, b) in best {
        let ra = region(a.0, a.1);
        let rb = region(b.0, b.1);
        let key = if ra <= rb { (ra, rb) } else { (rb, ra) };
        match seen.iter_mut().find(|s| s.0 == key.0 && s.1 == key.1) {
            Some(s) if s.2 >= 3 => continue,
            Some(s) => s.2 += 1,
            None => seen.push((key.0, key.1, 1)),
        }
        let (mut a, mut b, mut d) = (a, b, d);
        let q = M / 4;
        loop {
            let mut grown = false;
            for end in 0..2 {
                for (dx, dy) in [(q, 0), (-q, 0), (0, q), (0, -q)] {
                    let (mut na, mut nb) = (a, b);
                    let e = if end == 0 { &mut na } else { &mut nb };
                    e.0 = (e.0 .0 + dx, e.0 .1 + dy);
                    if !is_place(g, e.0, e.1) {
                        continue;
                    }
                    let nd = apart(na.0, nb.0);
                    if nd > d + 0.01 && sees(g, na, nb) {
                        (a, b, d, grown) = (na, nb, nd, true);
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
    // The longest for each pair of rooms.
    let mut out: Vec<Line> = Vec::new();
    let key = |a: (P, i32), b: (P, i32)| {
        let (ra, rb) = (region(a.0, a.1), region(b.0, b.1));
        if ra <= rb {
            (ra, rb)
        } else {
            (rb, ra)
        }
    };
    for k in kept {
        if !out.iter().any(|o| key(o.1, o.2) == key(k.1, k.2)) {
            out.push(k);
        }
    }
    out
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
        region(p.0, p.1)
    )
}

/// Fynd 2. "The longest free lines of sight are about 25 metres" (the
/// note). Between places where a figure stands, eye to eye: the longest
/// is printed with where it goes, and the longest for the other pairs of
/// rooms. It is held to forty metres, and none of twenty or more reaches
/// the dock where a team begins, the goal the review set (thirty was the
/// note's; the middle, open and 24 metres across, with its doors, gives
/// lines of 37 between the rooms either side of it).
#[test]
fn review_0106_the_longest_sightlines_are_about_25_metres() {
    let s = room_of(1, 1);
    let g = s.ground();
    let lines = longest_lines(&g);
    for (d, a, b) in lines.iter().take(24) {
        println!("{d:.1} m: {} - {}", show(*a), show(*b));
    }
    let over = |l: f64| lines.iter().filter(|x| x.0 > l).count();
    println!(
        "pairs of rooms with a line longer than 30 m: {}, 40 m: {}, 50 m: {}",
        over(30.0),
        over(40.0),
        over(50.0)
    );
    let (d, a, b) = lines[0];
    assert!(d <= 40.0, "{d:.1} m from {} to {}", show(a), show(b));
    let dock = |p: (P, i32)| region(p.0, p.1).starts_with("kajen");
    if let Some((d, a, b)) = lines.iter().find(|l| dock(l.1) || dock(l.2)) {
        panic!("{d:.1} m into the dock, from {} to {}", show(*a), show(*b));
    }
}

/// The longest lines of sight through the middle, and from the balconies:
/// the middle is the one open place, 24 metres across, with the furnace
/// in it. (Green: printed.)
#[test]
fn review_0106_the_middle_and_its_balconies() {
    let s = room_of(1, 1);
    let g = s.ground();
    let all = places(&g, M);
    let up: Vec<(P, i32)> = all.iter().copied().filter(|p| p.1 == 7 * M / 2).collect();
    let floor: Vec<(P, i32)> = all.iter().copied().filter(|p| p.1 == 0).collect();
    assert!(!up.is_empty());
    let mut far: (f64, (P, i32), (P, i32)) = (0.0, up[0], up[0]);
    let mut seen = 0;
    for &a in &up {
        for &b in &floor {
            if sees(&g, a, b) {
                seen += 1;
                let d = apart(a.0, b.0);
                if d > far.0 {
                    far = (d, a, b);
                }
            }
        }
    }
    println!(
        "from the balconies ({} places a metre apart), seen: {seen} pairs; the longest {:.1} m, {} - {}",
        up.len(),
        far.0,
        show(far.1),
        show(far.2)
    );
    let mid: Vec<(P, i32)> = floor
        .iter()
        .copied()
        .filter(|p| region(p.0, p.1) == "mitten")
        .collect();
    let mut far: (f64, (P, i32), (P, i32)) = (0.0, mid[0], mid[0]);
    for (i, &a) in mid.iter().enumerate() {
        for &b in &mid[i + 1..] {
            let d = apart(a.0, b.0);
            if d > far.0 && sees(&g, a, b) {
                far = (d, a, b);
            }
        }
    }
    println!(
        "across the middle on the floor: {:.1} m, {} - {}",
        far.0,
        show(far.1),
        show(far.2)
    );
}

/// A figure ducking on the first team's balcony, at the rail, `x`
/// metres along: its body.
fn on_balcony(x: f64, ducked: bool) -> crate::geo::Body {
    let mut b = crate::geo::Body::REST;
    b.p = at(x, 9.6);
    b.z = 7 * M / 2;
    b.ducked = ducked;
    b
}

/// The ground of Fabriken without its rails.
fn without_rails(s: &State) -> Ground<'static> {
    let map = factory();
    let solids: Vec<Solid> = map
        .solids
        .iter()
        .copied()
        .filter(|w| w.look != look::RAIL)
        .collect();
    let solids: &'static [Solid] = Box::leak(solids.into_boxed_slice());
    let _ = s;
    Ground::plain(solids, map.hx, map.hy)
}

/// Fynd 3. The rail along each balcony is a plate a metre high and 20 cm
/// thick in the rules (`look::RAIL`), which stops a pistol's shot and
/// takes most of a rifle's, and every line of sight; the page draws it as
/// posts and two bars, through which the whole figure is seen. One who
/// ducks at the rail shows nothing but the top of its head above it: from
/// the floor of the middle its chest is seen from no place, its head from
/// a few, where without the plate the chest would be seen from most. And
/// it sees over it: the figures in the middle, their chests. Held: the
/// one who ducks there is seen at least half as often as without the
/// plate.
#[test]
fn review_0106_the_rail_hides_no_more_than_it_shows() {
    let s = room_of(1, 1);
    let g = s.ground();
    let bare = without_rails(&s);
    let floor: Vec<(P, i32)> = places(&g, M)
        .into_iter()
        .filter(|p| p.1 == 0 && region(p.0, p.1) == "mitten")
        .collect();
    let mut rows = Vec::new();
    let (mut with, mut without) = (0, 0);
    for x in [-10.0, -6.0, -2.0] {
        let b = on_balcony(x, true);
        let (head, chest) = (shot::head_of(&b), shot::chest_of(&b));
        let my_eye = shot::eye_of(&b);
        let count = |g: &Ground, to: V| {
            floor
                .iter()
                .filter(|p| shot::clear(g, eye(p.0, p.1), to))
                .count()
        };
        let theirs = |g: &Ground| {
            floor
                .iter()
                .filter(|p| {
                    let c = shot::chest_of(&g.stand(p.0, 0));
                    shot::clear(g, my_eye, c)
                })
                .count()
        };
        let (h, c, h0, c0) = (
            count(&g, head),
            count(&g, chest),
            count(&bare, head),
            count(&bare, chest),
        );
        rows.push(format!(
            "ducking at {x} m: its head seen from {h} of {} places in the middle, its chest from {c}; \
             without the plate {h0} and {c0}; it sees the chests of {} ({} without)",
            floor.len(),
            theirs(&g),
            theirs(&bare)
        ));
        with += h + c;
        without += h0 + c0;
    }
    println!("{}", rows.join("\n"));
    // What a shot keeps through it.
    for wid in [weapons::PISTOL, weapons::RIFLE] {
        let w = weapons::get(wid);
        let (flat, per_m) = look::resist(look::RAIL).unwrap();
        let take = i64::from(flat) + i64::from(per_m) / 5;
        println!(
            "{}: pierce {}, the plate takes {take}: {}",
            w.name,
            w.pierce,
            if take < i64::from(w.pierce) {
                format!(
                    "{} % of its harm left",
                    90 * (i64::from(w.pierce) - take) / i64::from(w.pierce)
                )
            } else {
                "stopped".into()
            }
        );
    }
    assert!(
        2 * with >= without,
        "seen {with} times with the plate, {without} without"
    );
}

/// One on a balcony gets down into the middle by a jump over the rail,
/// ducking at the top of it, and lands unhurt: the balcony is no dead end
/// but has a way down. (Green: printed.)
#[test]
fn review_0106_one_jumps_down_from_the_balcony() {
    let mut s = room_of(2, 3);
    play(&mut s);
    let me = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
    let south = crate::trig::yaw_of(0, -1);
    s.place_on(me, at(-6.0, 10.5), 7 * M / 2 + M / 4, south);
    s.advance(s.t + 500);
    assert_eq!(s.fig[me].body(s.t).z, 7 * M / 2, "on the balcony");
    let hp = s.fig[me].hp;
    let mut landed = None;
    for k in 0..40u16 {
        let q = seq(&s, me);
        let t = s.t;
        s.input(
            me,
            Input::Move {
                seq: q,
                t,
                dir: (south >> 8) as u8,
                moving: true,
                walking: false,
                duck: k % 8 >= 3,
                jump: k % 8 == 0,
                sprint: false,
                slide: false,
            },
        );
        s.advance(s.t + 100);
        let b = s.fig[me].body(s.t);
        if !b.air && b.z == 0 {
            landed = Some((b.p, s.t));
            break;
        }
    }
    let b = s.fig[me].body(s.t);
    println!(
        "after the jumps: at {}, {:.2} m up, hp {} of {hp}, landed {:?}",
        show((b.p, b.z)),
        m(i64::from(b.z)),
        s.fig[me].hp,
        landed.map(|l| (m(i64::from(l.0 .0)), m(i64::from(l.0 .1))))
    );
}

// ---- The ways --------------------------------------------------------------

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

/// Whether `p` is in room `name` of the team that begins at `side` (0
/// the first): its own, or with " (deras)" the other's.
fn in_room(p: P, side: u8, name: &str) -> bool {
    own_region(p, side) == name
}

/// Whether `p` is on the floor of the middle, inside its walls.
fn in_middle(p: P) -> bool {
    p.0.abs() < 12 * M && p.1.abs() < 12 * M
}

/// The three ways from where a team begins, by the room each leaves its
/// yard through: the shortest to the middle and to where the other team
/// begins, by each way, for each team, in metres and in seconds running
/// with a knife (5 m/s). The two teams' are the same, the map turned
/// half a turn. (Green: printed.)
#[test]
fn review_0106_the_three_ways_are_the_same_for_both_teams() {
    let map = factory();
    let nav = nav_of(map);
    let ways = ["Lagret", "Linjen", "Verkstaden"];
    let speed = f64::from(weapons::get(weapons::KNIFE).speed) * 1000.0 / f64::from(M);
    let mut table = [[(0.0, 0.0); 3]; 2];
    for side in 0..2u8 {
        // (The second of the five, whose square is the first's turned:
        // the middle one stands on the line between two rows of them.)
        let start = map.spawn(side, 1);
        let other = map.spawn(1 - side, 1);
        for (k, way) in ways.iter().enumerate() {
            let barred = |p: P| ways.iter().any(|w| w != way && in_room(p, side, w));
            let mid = way_len(&nav, start, &|p| in_middle(p), &barred).unwrap();
            // To their start: by the flanks not through the middle.
            let barred_far = |p: P| barred(p) || (k != 1 && in_middle(p));
            let there = way_len(
                &nav,
                start,
                &|p| nav.cell(p) == nav.cell(other),
                &barred_far,
            )
            .unwrap();
            table[usize::from(side)][k] = (mid, there);
            println!(
                "team {}: by {way}: to the middle {mid:.0} m ({:.1} s), to their start {there:.0} m ({:.1} s)",
                side + 1,
                mid / speed,
                there / speed
            );
        }
    }
    for (a, b) in table[0].iter().zip(&table[1]) {
        assert!(
            (a.0 - b.0).abs() < 1.5 && (a.1 - b.1).abs() < 1.5,
            "{a:?} {b:?}"
        );
    }
}

/// The openings into a set of squares: the runs of squares outside it
/// next to one inside, by way of which a figure walks in, as many as
/// there are separate runs; and the rooms they lead from.
fn openings(nav: &mut Nav, inside: &dyn Fn(P) -> bool) -> Vec<(usize, String)> {
    let (w, h) = (usize::from(nav.w), usize::from(nav.h));
    let mut door = vec![false; w * h];
    for (c, d) in door.iter_mut().enumerate() {
        // (Only where one walks from where the teams begin: the lattice
        // has ways along the tops of the walls too.)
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
    // Runs: squares of doors next to each other.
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
                region(p, 0),
                m(i64::from(p.0)),
                m(i64::from(p.1))
            ),
        ));
    }
    out
}

/// How many ways lead into the middle, and into each team's yard (the
/// dock and Lastgården): on the floor, the steel doors shut and no
/// barricade built. Three into each yard; into the middle three from
/// each half, and a fourth from each half once its steel door is blown.
/// (Green: printed.)
#[test]
fn review_0106_the_ways_into_the_middle_and_into_each_yard() {
    let map = factory();
    let mut nav = nav_of(map);
    let mid = openings(&mut nav, &|p| in_middle(p));
    println!("into the middle: {mid:?}");
    assert_eq!(mid.len(), 6);
    for side in 0..2u8 {
        let yard = openings(&mut nav, &|p| {
            in_room(p, side, "Lastgården") || in_room(p, side, "kajen")
        });
        println!("into the yard of team {}: {yard:?}", side + 1);
        assert_eq!(yard.len(), 3);
    }
    // Without the steel doors.
    let open = without(map, look::WELDED);
    let mut nav = nav_of(&open);
    let mid = openings(&mut nav, &|p| in_middle(p));
    println!("into the middle with the steel doors gone: {mid:?}");
    assert_eq!(mid.len(), 8);
}

/// `map` without the solids of `look`, its own copy.
fn without(map: &Map, l: u8) -> Map {
    let solids: Vec<Solid> = map.solids.iter().copied().filter(|w| w.look != l).collect();
    Map {
        solids: Box::leak(solids.into_boxed_slice()),
        ..*map
    }
}

/// The rooms with one way in and out, on the floor, the steel doors shut;
/// and what each steel door shortens once it is blown: the way from the
/// room behind it to the room before it, and from where its team begins
/// to the middle and to the other start. (Green: printed.)
#[test]
fn review_0106_dead_ends_and_what_the_steel_doors_open() {
    let map = factory();
    let mut nav = nav_of(map);
    let mut names: Vec<String> = Vec::new();
    for &(name, ..) in &ROOMS {
        if !names.iter().any(|n| n == name) {
            names.push(name.into());
        }
    }
    for name in &names {
        let ways = openings(&mut nav, &|p| in_room(p, 0, name));
        println!("{name}: {} ways: {ways:?}", ways.len());
    }
    let open = without(map, look::WELDED);
    let opened = nav_of(&open);
    let start = map.spawn(0, 2);
    for (what, from, to) in [
        ("Förrådet to the middle", at(-24.0, 7.0), "mitten"),
        (
            "Pannrummet to the south pipe room",
            at(-26.0, -32.0),
            "södra rörgången",
        ),
        ("Pannrummet to Labbet", at(-26.0, -32.0), "Labbet 1"),
        ("the start to the middle", start, "mitten"),
        ("the start to the north pipe room", start, "norra rörgången"),
        ("the start to the south pipe room", start, "södra rörgången"),
    ] {
        let target = |p: P| region(p, 0) == to;
        let shut = way_len(&nav, from, &target, &|_| false).unwrap();
        let blown = way_len(&opened, from, &target, &|_| false).unwrap();
        println!("{what}: {shut:.0} m shut, {blown:.0} m blown");
    }
}

// ---- The steel doors -------------------------------------------------------

/// Fynd 5. Each steel door, blown, opens a way between two rooms that
/// have no open way between them: what explosive buys is a way that was
/// not there. The one from Förrådet into the middle does (the middle's
/// fourth way in on that half; from the middle of Förrådet 17 m to 11);
/// the one from Pannrummet does not: Pannrummet has an open door into
/// the same pipe room seven metres from it, and the most the blown door
/// saves from anywhere in Pannrummet is printed.
#[test]
fn review_0106_each_steel_door_opens_a_way_that_was_not_there() {
    let map = factory();
    let mut shut = nav_of(map);
    let blown = nav_of(&without(map, look::WELDED));
    let mut rows = Vec::new();
    let mut new_ways = true;
    for (behind, before) in [
        ("Förrådet 1", "mitten"),
        ("Pannrummet 1", "södra rörgången"),
    ] {
        let ways = openings(&mut shut, &|p| region(p, 0) == behind);
        let had = ways.iter().any(|w| w.1.starts_with(before));
        // The most it saves, from any square of the room behind it.
        let target = |p: P| region(p, 0) == before;
        let mut most: f64 = 0.0;
        for c in 0..usize::from(shut.w) * usize::from(shut.h) {
            let p = shut.middle(c);
            if region(p, 0) != behind || !shut.open(c) {
                continue;
            }
            let a = way_len(&shut, p, &target, &|_| false).unwrap();
            let b = way_len(&blown, p, &target, &|_| false).unwrap();
            most = most.max(a - b);
        }
        rows.push(format!(
            "{behind} to {before}: an open way there already {had}; blown, it saves at most {most:.1} m"
        ));
        new_ways &= !had;
    }
    println!("{}", rows.join("\n"));
    assert!(new_ways, "{rows:?}");
}

/// Every weapon against each of the four steel doors, a whole magazine or
/// twenty blows, from a metre and a half before each of its faces;
/// grenades and launcher's rounds bursting against them, a fire of napalm
/// for all of its time and a mine: none of it wears one at all. A shot of
/// the rail gun goes through one and on (it is 1 m of steel). Explosive
/// within four metres takes it away. (Green.)
#[test]
fn review_0106_a_steel_door_holds_against_all_but_explosive() {
    let welded = breaking(look::WELDED);
    assert_eq!(welded.len(), 4);
    let mut rows = Vec::new();
    for &(b, k) in &welded {
        let w = factory().solids[k];
        let mid = ((w.x0 + w.x1) / 2, (w.y0 + w.y1) / 2);
        let along_x = w.x1 - w.x0 < w.y1 - w.y0;
        for wid in 0..weapons::WEAPONS.len() as u8 {
            if matches!(wid, weapons::LAUNCHER | weapons::STAFF) {
                continue;
            }
            for force in [0u8, crate::FORCE] {
                if force > 0 && !weapons::melee(wid) {
                    continue;
                }
                let mut s = room_of(1, 60 + b as u64);
                play(&mut s);
                let me = (0..SLOTS).find(|&i| s.fig[i].present).unwrap();
                if wid != weapons::KNIFE {
                    s.give(me, wid);
                } else {
                    s.fig[me].hand = 2;
                }
                let near = weapons::melee(wid);
                let off = if near { 6 * T } else { 15 * T };
                let spots = if along_x {
                    [(w.x0 - off, mid.1), (w.x1 + off, mid.1)]
                } else {
                    [(mid.0, w.y0 - off), (mid.0, w.y1 + off)]
                };
                for p in spots {
                    let yaw = crate::trig::yaw_of(i64::from(mid.0 - p.0), i64::from(mid.1 - p.1));
                    let mut t = s.clone();
                    t.place_on(me, p, M / 2, yaw);
                    t.advance(t.t + 1_000);
                    let weapon = weapons::get(t.fig[me].weapon());
                    let pulls = if weapon.magazine > 0 {
                        u16::from(weapon.magazine)
                    } else {
                        20
                    };
                    let mut fired = 0;
                    for _ in 0..pulls {
                        t.fig[me].ready = t.t;
                        t.fig[me].next_shot = t.t;
                        let from = t.hap_seq;
                        pull(&mut t, me, yaw, 0, force);
                        fired += haps_since(&t, from)
                            .iter()
                            .filter(|h| h.kind == hap::SHOT)
                            .count();
                        t.advance(t.t + i64::from(weapon.interval.max(100)) + 10);
                    }
                    assert!(fired > 0, "{} fired", weapon.name);
                    assert_eq!(t.wear[b], 0, "{} wore it", weapon.name);
                    assert!(t.gone & 1 << b == 0);
                    if wid == weapons::RAIL {
                        rows.push(format!("{}: {fired} shots", weapon.name));
                    }
                }
            }
        }
        let mut s = room_of(1, 70);
        play(&mut s);
        let o = (
            i64::from(if along_x { w.x0 - M } else { mid.0 }),
            i64::from(if along_x { mid.1 } else { w.y0 - M }),
            i64::from(M / 2),
        );
        for reach in [nade::HE_REACH, nade::SHELL_REACH, nade::HE_REACH] {
            s.burst_walls(o, reach);
        }
        for _ in 0..(nade::FIRE_MS / nade::FIRE_BEAT + 1) {
            s.burn_walls((o.0 as i32, o.1 as i32, 0));
        }
        assert_eq!(s.wear[b], 0);
        assert!(s.gone & 1 << b == 0);
        // Explosive four metres off and nearer takes it; further, not.
        for (off, breaks) in [(29, true), (31, false)] {
            let mut far = s.clone();
            let off = i64::from(off * T);
            far.blast_walls(
                (
                    o.0 - off * i64::from(along_x),
                    o.1 - off * i64::from(!along_x),
                    o.2,
                ),
                C4_BREAKS,
            );
            assert_eq!(
                far.gone & 1 << b != 0,
                breaks,
                "{} m off",
                1 + off / i64::from(M)
            );
        }
        s.blast_walls(o, C4_BREAKS);
        assert!(s.gone & 1 << b != 0);
    }
    println!("{}", rows.join("\n"));
}

/// What a rail gun's shot does through a steel door: one standing a
/// metre behind the door from Förrådet into the middle, shot from a metre
/// and a half before it. (Green: printed.)
#[test]
fn review_0106_a_rail_gun_through_a_steel_door() {
    let mut s = room_of(2, 71);
    play(&mut s);
    let people: Vec<usize> = (0..SLOTS).filter(|&i| s.fig[i].present).collect();
    let (me, them) = (people[0], people[1]);
    s.give(me, weapons::RAIL);
    let east = crate::trig::yaw_of(1, 0);
    s.place_on(me, at(-14.5, 8.0), M / 2, east);
    s.place_on(them, at(-11.0, 8.0), M / 2, east);
    s.advance(s.t + 1_000);
    let hp = s.fig[them].hp;
    s.fig[me].ready = s.t;
    s.fig[me].next_shot = s.t;
    pull(&mut s, me, east, 0, 0);
    s.advance(s.t + 100);
    println!(
        "a rail gun through the steel door: {} of {hp} left",
        s.fig[them].hp
    );
}

// ---- The engine without ticks ----------------------------------------------

/// What a player's page could send: buys of explosive and of weapons,
/// its hand, pulls of the trigger, moves.
fn anything(dice: &mut Dice, s: &State, i: usize) -> Input {
    let now = s.t;
    let seq = seq(s, i);
    match dice.below(16) {
        0..=6 => Input::Move {
            seq,
            t: now - dice.between(-30, 500),
            dir: dice.below(256) as u8,
            moving: !dice.one_in(4),
            walking: dice.one_in(9),
            duck: dice.one_in(6),
            jump: dice.one_in(5),
            sprint: !dice.one_in(3),
            slide: dice.one_in(8),
        },
        7 | 8 => Input::Hand {
            seq,
            slot: [0, 1, 2, C4_HAND, C4_HAND, nade::SLOT][dice.below(6) as usize],
        },
        9 | 10 => Input::Buy {
            seq,
            item: [
                weapons::gear::C4,
                weapons::gear::C4,
                weapons::RIFLE,
                weapons::gear::VEST_HELMET,
            ][dice.below(4) as usize],
        },
        11 => Input::Take {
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

/// The engine and the definition agree on Fabriken with explosive,
/// barricades and the steel doors: eight rooms of four minutes, every
/// barricade built at each round's play, half the bots with explosive,
/// people buying, taking and setting it, and explosive set at a steel
/// door now and then, the moments taken at its going off as often as
/// between. Through `advance` and a `tick` a millisecond the room is the
/// same, field for field. (Green.)
#[test]
fn review_0106_the_engine_and_the_definition_agree_on_the_factory() {
    let welded = breaking(look::WELDED);
    let bars = breaking(look::BARRICADE);
    let (mut set, mut doors, mut bars_broken, mut bangs) = (0u32, 0u32, 0u32, 0u32);
    for seed in 0..8u64 {
        let mut dice = Dice(10_600 + seed);
        let mut fast = State::new();
        fast.open(10_600 + seed);
        fast.join_with(b"Ett", Some(setup(true, seed % 2 == 0)))
            .unwrap();
        fast.join(b"Tva").unwrap();
        assert_eq!(fast.map, fabriken());
        let mut slow = fast.clone();
        let mut last = fast.hap_seq;
        let mut now = fast.t;
        let mut round = fast.round;
        let end = now + 240_000;
        while now < end {
            now += dice.between(1, 150);
            if dice.one_in(3) {
                let fuse = fast
                    .nades
                    .iter()
                    .filter(|n| n.kind == C4)
                    .map(|n| n.fuse)
                    .min()
                    .unwrap_or(NEVER);
                let beat = fuse.min(fast.phase_end);
                if beat != NEVER && beat > fast.t && beat <= now + 2_000 {
                    now = (beat - 1 + dice.below(3) as i64).max(fast.t + 1);
                }
            }
            fast.advance(now);
            slow.advance_by_ticks(now);
            assert_eq!(fast, slow, "seed {seed} at {now}");
            for h in haps_since(&fast, last) {
                match h.kind {
                    hap::THROW if h.b == C4 => set += 1,
                    hap::BANG if h.b == C4 => bangs += 1,
                    hap::BROKE if h.c == look::WELDED => doors += 1,
                    hap::BROKE if h.c == look::BARRICADE => bars_broken += 1,
                    _ => {}
                }
            }
            last = fast.hap_seq;
            if fast.round != round && fast.phase == Phase::Play {
                round = fast.round;
                for s in [&mut fast, &mut slow] {
                    for &(b, _) in &bars {
                        s.gone &= !(1 << b);
                    }
                    for i in 0..SLOTS {
                        if s.fig[i].present && s.fig[i].bot && i % 2 == 0 {
                            s.fig[i].c4 = 1;
                        }
                    }
                }
            }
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
                let input = anything(&mut dice, &fast, i);
                fast.input(i, input);
                slow.input(i, input);
            }
            // Explosive at a steel door, by one who stands.
            let standing: Vec<usize> = (0..SLOTS)
                .filter(|&i| fast.fig[i].present && fast.fig[i].alive)
                .collect();
            if fast.may_fight() && !standing.is_empty() && dice.one_in(40) {
                let (b, k) = welded[dice.below(4) as usize];
                if fast.gone & 1 << b == 0 {
                    let w = factory().solids[k];
                    let by = standing[dice.below(standing.len() as u64) as usize];
                    let p = ((w.x0 + w.x1) / 2 - M, (w.y0 + w.y1) / 2);
                    let fuse = fast.t + dice.between(1, 4_000);
                    for s in [&mut fast, &mut slow] {
                        set_at(s, by, p, M / 2, fuse);
                    }
                }
            }
            if persons.len() < 2 && dice.one_in(30) {
                let a = fast.join(b"Ny");
                let b = slow.join(b"Ny");
                assert_eq!(a, b);
            }
        }
    }
    println!(
        "explosive set by people and bots {set}, went off {bangs}; steel doors blown {doors}, \
         barricades broken {bars_broken}"
    );
    assert!(
        doors >= 10 && bars_broken >= 3 && bangs >= 20,
        "{doors} {bars_broken} {bangs}"
    );
}

// ---- Bots ------------------------------------------------------------------

#[derive(Default, Debug)]
struct Run {
    rounds: u32,
    wins: [u32; 2],
    by_time: u32,
    /// The room each bot left its yard by, first, in a round: Lagret,
    /// Linjen, Verkstaden; by the side its team began at.
    ways: [[u32; 3]; 2],
    /// Times a bot stood ten seconds or more within a metre, away from
    /// every spot and with nobody in sight, and the longest; where.
    long_stands: u32,
    longest: i64,
    stood_at: Vec<String>,
    /// Bots seen on a balcony or the stair's top.
    up: u32,
    /// Seconds bots spent in each room, all together.
    time_in: Vec<(String, u32)>,
}

/// Rounds of bots on Fabriken for `minutes`, four against four: the two
/// people in the room, one of each team, stand aside out of the game.
fn bot_rounds(minutes: i64, seed: u64) -> Run {
    let mut s = State::new();
    s.open(seed);
    s.join_with(b"Prov", Some(setup(true, false))).unwrap();
    assert_eq!(s.map, fabriken());
    // A second person, on the other team, out of the game too: four bots
    // against four, all of the middle skill.
    s.join(b"Prov2").unwrap();
    let people: Vec<usize> = (0..SLOTS)
        .filter(|&i| s.fig[i].present && !s.fig[i].bot)
        .collect();
    assert_ne!(s.fig[people[0]].team, s.fig[people[1]].team);
    for i in 0..SLOTS {
        if s.fig[i].present && s.fig[i].bot {
            s.fig[i].mind.skill = 2;
        }
    }
    let map = factory();
    let mut run = Run::default();
    let mut seen = s.hap_seq;
    // Where each bot stood still from, and since when; and the way it
    // left its yard by this round.
    let mut still: [(P, i64); SLOTS] = [((0, 0), NEVER); SLOTS];
    let mut left = [false; SLOTS];
    let mut round = u32::MAX;
    while s.t < minutes * 60_000 {
        let t = s.t + 100;
        s.advance(t);
        for &me in &people {
            s.fig[me].alive = false;
        }
        if u32::from(s.round) != round {
            round = u32::from(s.round);
            left = [false; SLOTS];
            still = [((0, 0), NEVER); SLOTS];
        }
        for i in 0..SLOTS {
            let f = &s.fig[i];
            if !(f.present && f.alive && f.bot) || s.phase != Phase::Play {
                still[i].1 = NEVER;
                continue;
            }
            let b = f.body(s.t);
            let side = s.side(f.team);
            let r = own_region(b.p, side);
            match run.time_in.iter_mut().find(|x| x.0 == r) {
                Some(x) => x.1 += 1,
                None => run.time_in.push((r.clone(), 1)),
            }
            if b.z >= 3 * M {
                run.up += 1;
            }
            if !left[i] {
                if let Some(k) = ["Lagret", "Linjen", "Verkstaden"]
                    .iter()
                    .position(|w| *w == r)
                {
                    left[i] = true;
                    run.ways[usize::from(side)][k] += 1;
                }
                if r == "Förrådet" || r == "Verktygsrummet" {
                    left[i] = true;
                }
            }
            let near_spot = (0..map.spot_count())
                .any(|k| crate::geo::dist2(map.spot(k), b.p) < i64::from(3 * M).pow(2));
            let moved = crate::geo::dist2(still[i].0, b.p) > i64::from(M).pow(2);
            if moved || near_spot || f.mind.foe != NOBODY || still[i].1 == NEVER {
                if still[i].1 != NEVER && s.t - still[i].1 >= 10_000 {
                    run.long_stands += 1;
                    run.stood_at.push(format!(
                        "{} s at {}",
                        (s.t - still[i].1) / 1000,
                        show((still[i].0, b.z))
                    ));
                }
                still[i] = (b.p, s.t);
            }
            run.longest = run.longest.max(s.t - still[i].1);
        }
        for h in haps_since(&s, seen) {
            if h.kind == hap::ROUND {
                run.rounds += 1;
                run.by_time += u32::from(h.b == 1);
                if h.a < 2 {
                    run.wins[usize::from(h.a)] += 1;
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

/// Rounds of bots alone on Fabriken, four against four, twenty minutes in
/// each of six rooms: rounds end, mostly with one team out; both teams
/// win, neither twice as often as the other over all six; no bot
/// stands ten seconds in one place away from the spots with nobody in
/// sight; each team leaves its yard by all three ways. Where the bots
/// spend their time is printed. (Green.)
#[test]
fn review_0106_rounds_of_bots_on_the_factory() {
    let mut wins = [0u32; 2];
    for seed in [5, 6, 7, 8, 9, 10] {
        let r = bot_rounds(20, seed);
        wins[0] += r.wins[0];
        wins[1] += r.wins[1];
        println!(
            "seed {seed}: {} rounds, won {:?}, by time {}; left the yard by Lagret, Linjen, \
             Verkstaden: {:?}; stood 10 s {} times, longest {} ms {:?}; on a balcony {} tenths; \
             seconds by room: {:?}",
            r.rounds,
            r.wins,
            r.by_time,
            r.ways,
            r.long_stands,
            r.longest,
            r.stood_at,
            r.up,
            &r.time_in[..r.time_in.len().min(14)]
        );
        assert!(r.rounds >= 8, "{r:?}");
        assert!(r.wins[0] > 0 && r.wins[1] > 0, "{r:?}");
        assert!(r.by_time * 2 <= r.rounds, "{r:?}");
        assert_eq!(r.long_stands, 0, "{:?}", r.stood_at);
        for side in r.ways {
            assert!(side.iter().all(|&n| n > 0), "{:?}", r.ways);
        }
    }
    println!("won by each team over the six: {wins:?}");
    assert!(wins[0] * 2 >= wins[1] && wins[1] * 2 >= wins[0], "{wins:?}");
}

// ---- Rooms -----------------------------------------------------------------

/// A room that names no map opens on Kanalen or on Fabriken by its seed,
/// both often, and goes from one to the other match by match; one that
/// names Fabriken opens there. (Green.)
#[test]
fn review_0106_rooms_open_on_both_maps_of_the_game() {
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
        let k = usize::from(s.map == fabriken());
        on[k] += 1;
        assert!(s.map == 0 || s.map == fabriken(), "{}", s.map);
    }
    println!(
        "rooms of 40 seeds: on Kanalen {}, on Fabriken {}",
        on[0], on[1]
    );
    assert!(on[0] >= 10 && on[1] >= 10);
}

/// What bots do with the steel doors, twenty minutes of rounds four
/// against four in each of two rooms: every bot with explosive at each
/// round's play, and the two steel doors into the middle blown as the
/// round is played. Counted: explosive set within four metres of a steel
/// door, and bots that go through a blown one, against those through the
/// door of the middle from Kontoret beside it. Bots set explosive only at
/// barricades, and their ways (`Nav`) are the map's as a round begins, so
/// they go through a blown steel door only when they chase someone.
/// (Green: printed; see the review.)
#[test]
fn review_0106_what_bots_do_with_the_steel_doors() {
    let welded = breaking(look::WELDED);
    let middle_doors: Vec<(usize, usize)> = welded
        .iter()
        .copied()
        .filter(|&(_, k)| {
            let w = factory().solids[k];
            in_middle((
                (w.x0 + w.x1) / 2 + if w.x0 < 0 { M } else { -M },
                (w.y0 + w.y1) / 2,
            ))
        })
        .collect();
    assert_eq!(middle_doors.len(), 2);
    let (mut set_near, mut through, mut beside, mut bangs) = (0u32, 0u32, 0u32, 0u32);
    for seed in [11, 12] {
        let mut s = State::new();
        s.open(seed);
        s.join_with(b"Prov", Some(setup(true, false))).unwrap();
        s.join(b"Prov2").unwrap();
        let people: Vec<usize> = (0..SLOTS)
            .filter(|&i| s.fig[i].present && !s.fig[i].bot)
            .collect();
        let mut seen = s.hap_seq;
        let mut round = u8::MAX;
        let mut inside = [[false; 2]; SLOTS];
        while s.t < 20 * 60_000 {
            let t = s.t + 100;
            s.advance(t);
            for &me in &people {
                s.fig[me].alive = false;
            }
            if s.round != round && s.phase == Phase::Play {
                round = s.round;
                for &(b, _) in &middle_doors {
                    s.gone |= 1 << b;
                }
                for i in 0..SLOTS {
                    if s.fig[i].present && s.fig[i].bot && s.fig[i].alive {
                        s.fig[i].c4 = 1;
                        s.rewalk_for_tests(i);
                    }
                }
            }
            for h in haps_since(&s, seen) {
                if h.kind == hap::THROW && h.b == C4 {
                    let near = welded.iter().any(|&(_, k)| {
                        let w = factory().solids[k];
                        let mid = ((w.x0 + w.x1) / 2, (w.y0 + w.y1) / 2);
                        crate::geo::dist2(mid, (h.at.0, h.at.1)) < i64::from(4 * M).pow(2)
                    });
                    set_near += u32::from(near);
                }
                if h.kind == hap::BANG && h.b == C4 {
                    bangs += 1;
                }
            }
            seen = s.hap_seq;
            for (f, was) in s.fig.iter().zip(inside.iter_mut()) {
                if !(f.present && f.alive && f.bot) {
                    *was = [false; 2];
                    continue;
                }
                let p = f.pos(s.t);
                // In the gap of a blown steel door into the middle, and in
                // the door of the middle from Kontoret, of either half.
                let (x, y) = (p.0.abs(), if p.0 < 0 { p.1 } else { -p.1 });
                let now = [
                    (12 * M..=13 * M).contains(&x) && (7 * M..=9 * M).contains(&y),
                    (5 * M..=8 * M).contains(&x) && (12 * M..=13 * M).contains(&y),
                ];
                through += u32::from(now[0] && !was[0]);
                beside += u32::from(now[1] && !was[1]);
                *was = now;
            }
        }
    }
    println!(
        "explosive set by bots within 4 m of a steel door {set_near}, went off {bangs}; through a \
         blown steel door into the middle {through} times, through the door from Kontoret {beside}"
    );
    assert_eq!(set_near, 0);
}

/// Fynd 1. What opening a room on Fabriken costs, against Kanalen, timed
/// here:
/// the bots' lattice worked out for the map (`Nav::build`), which a room
/// does in the call that begins a match on it, and a room opened and
/// joined. On the server the call that opens a room on Fabriken costs
/// 13.0 million fuel, on Kanalen 7.2, and `vy-room`'s
/// `the_module_on_a_server_and_the_rules_at_home_give_the_same_bytes`,
/// whose room opens there, fails (it holds a tenth): this says where.
/// And the lattice of Fabriken without what lies seven metres up or more,
/// whose ways where one walks are the same. (Green: printed.)
#[test]
fn review_0106_what_opening_a_room_on_the_factory_costs() {
    let mut rows = Vec::new();
    for name in ["Kanalen", "Varvet", "Fabriken"] {
        let k = MAPS.iter().position(|m| m.name == name).unwrap();
        let map = &MAPS[k];
        let mut nav = Box::new(Nav::new());
        let t0 = std::time::Instant::now();
        for _ in 0..20 {
            nav.build(map);
        }
        let build = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
        let t0 = std::time::Instant::now();
        for seed in 0..20 {
            let mut s = State::new();
            s.open(seed);
            let game = if map.plays(mode::OUT) {
                mode::OUT
            } else {
                mode::ZONES
            };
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
            "{name}: {} solids, the lattice {build:.2} ms, a room opened and joined {join:.2} ms",
            map.solids.len()
        ));
    }
    // Fabriken without what lies seven metres up or more (the roof, its
    // beams and lamps, the crane): over every figure's head, higher than
    // the lattice holds a height. The ways where one walks are the same.
    let map = factory();
    let low: Vec<Solid> = map
        .solids
        .iter()
        .copied()
        .filter(|w| w.z0 < 7 * M)
        .collect();
    let n_low = low.len();
    let low = Map {
        solids: Box::leak(low.into_boxed_slice()),
        ..*map
    };
    let (mut all, mut lower) = (nav_of(map), nav_of(&low));
    let t0 = std::time::Instant::now();
    for _ in 0..20 {
        lower.build(&low);
    }
    let build = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
    let mut differ = 0;
    for c in 0..usize::from(all.w) * usize::from(all.h) {
        let open = all.open(c);
        if open != lower.open(c) || (open && (0..8).any(|k| all.way(c, k) != lower.way(c, k))) {
            differ += 1;
        }
    }
    rows.push(format!(
        "Fabriken without what lies 7 m up or more: {n_low} solids, the lattice {build:.2} ms; \
         squares one walks to whose ways differ: {differ}"
    ));
    println!("{}", rows.join("\n"));
}
