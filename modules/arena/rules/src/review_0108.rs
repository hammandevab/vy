//! Granskning 0108 (Arena 30, grenen fjallet): Fjället, a mountain in
//! snow of fir thickets, a piste, a tunnel and skis for the game where
//! the last one standing wins, tried by someone who did not write it. A
//! test marked `#[ignore = "fynd N"]` fails on the branch as reviewed and
//! shows finding N of `docs/reviews/0108-fjallet.md`; the others hold on
//! it, and those that measure print what they found.

use crate::geo::{Ground, DUCK, FIGURE, M, MANTLE_TOP, P, STAND, STEP};
use crate::maps::{look, Map, MAPS};
use crate::shot::{self, V};
use crate::storm::{Storm, RADIUS};
use crate::weapons::{self, gear};
use crate::{hap, mode, Input, Phase, Setup, State, FREEZE, HAPS, SLOTS};

fn index_of(name: &str) -> u8 {
    MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

fn map_of(name: &str) -> &'static Map {
    &MAPS[usize::from(index_of(name))]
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

fn show(p: (P, i32)) -> String {
    format!(
        "({:.1}, {:.1}, {:.2} upp)",
        m(i64::from(p.0 .0)),
        m(i64::from(p.0 .1)),
        m(i64::from(p.1))
    )
}

// ---- Where a figure gets ------------------------------------------------------

/// The lattice the places are worked out on: a quarter of a metre.
const Q: i32 = M / 4;

/// Where a figure gets to from where the figures wake, on a lattice a
/// quarter of a metre apart: walking (a step up at most, down anywhere),
/// ducking under what is low, and climbing (an edge up to [`MANTLE_TOP`]
/// over its feet, with room over its head to rise); no jump across a gap.
/// For each point the heights its feet are at. (As granskning 0107's.)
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
        Reach::barred(map, g, &|_, _| false)
    }

    /// As [`Reach::of`], never at a point and height `barred` holds.
    fn barred(map: &Map, g: &Ground, barred: &dyn Fn(P, i32) -> bool) -> Reach {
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
        for w in map.wake {
            let (i, j) = r.index((w.0, w.1)).unwrap();
            let z = g.support(r.point(i, j), w.2);
            if !r.levels[j * nx + i].contains(&z) {
                r.levels[j * nx + i].push(z);
                queue.push((i, j, z));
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
                    if barred(q, z2) {
                        continue;
                    }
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

    /// Whether a figure gets to within a quarter metre of `p` with its
    /// feet within a step of `z`.
    fn near(&self, p: P, z: i32) -> bool {
        let Some((i, j)) = self.index(p) else {
            return false;
        };
        (i.saturating_sub(1)..=(i + 1).min(self.nx - 1)).any(|i| {
            (j.saturating_sub(1)..=(j + 1).min(self.ny - 1)).any(|j| {
                self.levels[j * self.nx + i]
                    .iter()
                    .any(|&l| (l - z).abs() <= STEP)
            })
        })
    }
}

/// The look of what the feet of a figure over `p` at `z` stand on.
fn underfoot(map: &Map, p: P, z: i32) -> Option<u8> {
    map.solids
        .iter()
        .filter(|s| {
            s.z1 == z
                && s.x0 - FIGURE < p.0
                && p.0 < s.x1 + FIGURE
                && s.y0 - FIGURE < p.1
                && p.1 < s.y1 + FIGURE
        })
        .map(|s| s.look)
        .min_by_key(|&l| if l == look::FIRS { 0 } else { 1 })
}

fn look_name(l: Option<u8>) -> &'static str {
    match l {
        None => "marken",
        Some(look::FIRS) => "granskog",
        Some(look::SNOW) => "snö",
        Some(look::ROCK) => "klippa",
        Some(look::WOOD) => "trä",
        Some(look::FLOOR) => "golv",
        Some(look::ROOF) => "tak",
        Some(look::ICE) => "is",
        Some(look::SANDSTONE) => "sandsten",
        Some(look::CABLE) => "vajer",
        Some(look::GONDOLA) => "gondol",
        Some(look::STEEL) => "stål",
        Some(l) if look::ramp(l).is_some() => "ramp",
        Some(_) => "annat",
    }
}

/// Where a figure gets on Fjället, walking, ducking and climbing from
/// where the figures wake: the heights reached and what is underfoot
/// there. Every place of the bots' ways is among them, so the tunnel,
/// the yard, its stair, the footbridge, the slopes, the stairs and the
/// houses are reached by a figure, not only by a bot's way. (Green:
/// printed. The firs are reached too, from the tower's lookout:
/// `review_0108_nobody_stands_on_the_firs`.)
#[test]
fn review_0108_where_a_figure_gets_on_the_mountain() {
    let map = map_of("Fjället");
    let g = map.ground();
    let r = Reach::of(map, &g);
    let mut tops: Vec<(i32, &'static str, usize)> = Vec::new();
    for j in 0..r.ny {
        for i in 0..r.nx {
            let p = r.point(i, j);
            for &z in &r.levels[j * r.nx + i] {
                let name = look_name(underfoot(map, p, z));
                match tops.iter_mut().find(|t| t.0 == z && t.1 == name) {
                    Some(t) => t.2 += 1,
                    None => tops.push((z, name, 1)),
                }
            }
        }
    }
    tops.sort();
    let rows: Vec<String> = tops
        .iter()
        .filter(|t| t.2 >= 4)
        .map(|(z, n, k)| format!("{:.2} m på {n}: {k}", m(i64::from(*z))))
        .collect();
    println!(
        "heights reached on Fjället (points of a quarter metre, four or more):\n  {}",
        rows.join("\n  ")
    );
    // Every place of the bots' ways is reached by a figure.
    let w = crate::ways::of(index_of("Fjället"));
    let missing: Vec<String> =
        w.at.iter()
            .filter(|s| !r.near((s.0, s.1), s.2))
            .map(|s| show(((s.0, s.1), s.2)))
            .collect();
    println!("places of the ways a figure does not get to: {missing:?}");
    assert!(missing.is_empty());
    // Named places: the tunnel, its bend, the yard, the top of its stair,
    // the footbridge's deck and the way under it, the tops of the slopes
    // and stairs, the cabins, the stations, the hut where skis are hired
    // and the tower's lookout.
    let named: [(&str, f64, f64, f64); 22] = [
        // (Its mouth twelve metres east of its last leg since fynd 2.)
        ("tunnelns mynning", -21.0, 8.0, 0.0),
        ("tunnelns sväng", -33.0, 12.0, 0.0),
        ("tunnelns norra del", -33.0, 16.5, 0.0),
        ("gården", -27.0, 24.0, 0.0),
        ("gårdens trappa, överst", -20.0, 31.0, 3.5),
        ("gångbrons däck", 18.0, -45.0, 3.0),
        ("under gångbron", 18.0, -45.0, 0.0),
        ("pistens backe, överst", 18.0, 7.0, 3.5),
        ("västra backen, överst", -48.0, 7.0, 3.5),
        ("trappan under linbanan, överst", 45.0, 7.0, 3.5),
        ("pistens backe till toppen, överst", 18.0, 31.0, 7.0),
        ("backen på toppens västsida, överst", 7.0, 45.0, 7.0),
        ("trappan i öster, överst", 55.5, 31.0, 7.0),
        ("stugan vid bygatan", -6.0, -12.5, 0.05),
        ("stugan söder om bygatan", -6.0, -36.5, 0.05),
        ("stugan i väster", -51.0, -15.5, 0.05),
        ("starthuset", 18.0, 55.5, 7.0),
        ("dalstationen", 44.0, -46.0, 0.0),
        ("bergstationen", 44.0, 51.0, 7.0),
        ("skiduthyrningen", -9.0, 14.5, 3.5),
        ("tornets utsikt", -19.5, 52.0, 12.5),
        ("hotellets övervåning", -45.0, 39.0, 6.5),
    ];
    let mut not = Vec::new();
    for (name, x, y, z) in named {
        let ok = r.near(at(x, y), up(z));
        println!("  {name}: {}", if ok { "nås" } else { "nås inte" });
        if !ok {
            not.push(name);
        }
    }
    assert!(not.is_empty(), "{not:?}");
}

/// Fynd 1. Nobody is to stand on the firs (the note: "inget skott går
/// igenom"; the fir tops are drawn over every head on the ground, and the
/// bots have no way there). But the tower on the plateau stands wall to
/// wall with a thicket on its east side, and its lookout's parapet is a
/// metre and ten over the lookout's floor: a figure climbs onto it, steps
/// off on the east and lands on the thicket 9.5 m up, 6 m over the
/// plateau, from where it walks over the plateau's forest. Held: no point
/// of the firs is reached.
#[test]
fn review_0108_nobody_stands_on_the_firs() {
    let map = map_of("Fjället");
    let g = map.ground();
    let r = Reach::of(map, &g);
    let mut on_firs = Vec::new();
    for j in 0..r.ny {
        for i in 0..r.nx {
            let p = r.point(i, j);
            for &z in &r.levels[j * r.nx + i] {
                if underfoot(map, p, z) == Some(look::FIRS) {
                    on_firs.push((p, z));
                }
            }
        }
    }
    let area = on_firs.len() as f64 / 16.0;
    let roofs = (0..r.ny)
        .flat_map(|j| (0..r.nx).map(move |i| (i, j)))
        .flat_map(|(i, j)| {
            let p = r.point(i, j);
            r.levels[j * r.nx + i].iter().map(move |&z| (p, z))
        })
        .filter(|&(p, z)| underfoot(map, p, z) == Some(look::ROOF))
        .count() as f64
        / 16.0;
    println!(
        "{area:.0} m² of firs reached and {roofs:.0} m² of roofs; some of the firs: {:?}",
        on_firs
            .iter()
            .step_by(800)
            .map(|&p| show(p))
            .collect::<Vec<_>>()
    );
    // The same with nobody higher than 13 m (the lookout's parapet, 13.6 m
    // up, and the rail by its stair, 13.5): no fir and no roof is reached.
    let without = Reach::barred(map, &g, &|_, z| z > up(13.0));
    let mut still = 0;
    for j in 0..without.ny {
        for i in 0..without.nx {
            let p = without.point(i, j);
            for &z in &without.levels[j * without.nx + i] {
                let l = underfoot(map, p, z);
                if l == Some(look::FIRS) || l == Some(look::ROOF) {
                    still += 1;
                }
            }
        }
    }
    // Which roofs: their extent at each height.
    let mut boxes: Vec<(i32, f64, f64, f64, f64)> = Vec::new();
    for j in 0..r.ny {
        for i in 0..r.nx {
            let p = r.point(i, j);
            for &z in &r.levels[j * r.nx + i] {
                if underfoot(map, p, z) != Some(look::ROOF) {
                    continue;
                }
                let (x, y) = (m(i64::from(p.0)), m(i64::from(p.1)));
                // (Roofs more than ten metres apart are others.)
                match boxes.iter_mut().find(|b| {
                    b.0 == z && x > b.1 - 10.0 && x < b.3 + 10.0 && y > b.2 - 10.0 && y < b.4 + 10.0
                }) {
                    Some(b) => {
                        b.1 = b.1.min(x);
                        b.2 = b.2.min(y);
                        b.3 = b.3.max(x);
                        b.4 = b.4.max(y);
                    }
                    None => boxes.push((z, x, y, x, y)),
                }
            }
        }
    }
    println!(
        "roofs reached: {:?}",
        boxes
            .iter()
            .map(|b| format!(
                "{:.2} m up, x {:.1} to {:.1}, y {:.1} to {:.1}",
                m(i64::from(b.0)),
                b.1,
                b.3,
                b.2,
                b.4
            ))
            .collect::<Vec<_>>()
    );
    println!("without the parapet: {still} points of firs or roofs reached");
    assert!(on_firs.is_empty());
}

/// A room of the last one standing on `map` with one person and no bots,
/// in play; the person's slot.
fn last_room(map: u8, seed: u64) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map,
                bots: 1,
                fill: false,
                takeover: false,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 5_000);
    assert_eq!(s.phase, Phase::Play);
    (s, me)
}

/// Run figure `me` the way `yaw` for `ms`, jumping at the ticks `jump`
/// says (100 ms apart); where it ends, and the highest it stood.
fn run(s: &mut State, me: usize, yaw: u16, ms: i64, jump: &dyn Fn(i64) -> bool) -> (P, i32) {
    for k in 0..ms / 100 {
        let seq = s.fig[me].ack.wrapping_add(1);
        let t = s.t;
        s.input(
            me,
            Input::Move {
                seq,
                t,
                dir: (yaw >> 8) as u8,
                moving: true,
                walking: false,
                duck: false,
                jump: jump(k),
                sprint: false,
                slide: false,
            },
        );
        s.advance(s.t + 100);
    }
    let b = s.fig[me].body(s.t);
    (b.p, b.z)
}

/// Fynd 1, with the rules' own steps: from the tower's lookout, a figure
/// that runs east and jumps once climbs the parapet and comes down on
/// the firs 9.5 m up; it then walks south over the forest, 6 m over the
/// plateau. And from the tower's second floor, as high as the firs, the
/// window towards them over the stair. Held: nobody comes to stand on
/// the firs.
#[test]
fn review_0108_from_the_lookout_onto_the_firs() {
    let k = index_of("Fjället");
    let map = map_of("Fjället");
    let east = crate::trig::yaw_of(1, 0);
    let south = crate::trig::yaw_of(0, -1);
    let mut landed = Vec::new();
    for y in [51.0, 52.0, 53.0] {
        let (mut s, me) = last_room(k, 30);
        s.place_on(me, at(-20.5, y), up(12.5), east);
        s.advance(s.t + 300);
        let start = s.fig[me].body(s.t);
        let (p, z) = run(&mut s, me, east, 1_000, &|k| k == 2);
        let on = underfoot(map, p, z);
        let (p2, z2) = run(&mut s, me, south, 1_500, &|_| false);
        let on2 = underfoot(map, p2, z2);
        println!(
            "from {} east 1 s with a jump: at {} on {}, then south 1.5 s: at {} on {}",
            show((start.p, start.z)),
            show((p, z)),
            look_name(on),
            show((p2, z2)),
            look_name(on2)
        );
        for (p, z, on) in [(p, z, on), (p2, z2, on2)] {
            if on == Some(look::FIRS) {
                landed.push(show((p, z)));
            }
        }
    }
    // The second floor's window towards the firs (y 53.4 to 54.6), over
    // the stair from the first floor: a run and a jump that ducks.
    let mut through = 0;
    let mut tried = 0;
    for x in [-21.0, -20.5, -20.0, -19.6] {
        for y in [53.9, 54.0, 54.1] {
            for jump_at in 0..4 {
                let (mut s, me) = last_room(k, 30);
                s.place_on(me, at(x, y), up(9.5), east);
                s.advance(s.t + 300);
                for t in 0..15 {
                    let seq = s.fig[me].ack.wrapping_add(1);
                    let now = s.t;
                    s.input(
                        me,
                        Input::Move {
                            seq,
                            t: now,
                            dir: (east >> 8) as u8,
                            moving: true,
                            walking: false,
                            duck: t > jump_at,
                            jump: t == jump_at,
                            sprint: false,
                            slide: false,
                        },
                    );
                    s.advance(s.t + 100);
                }
                tried += 1;
                let b = s.fig[me].body(s.t);
                if underfoot(map, b.p, b.z) == Some(look::FIRS) {
                    through += 1;
                    landed.push(format!("window: {}", show((b.p, b.z))));
                }
            }
        }
    }
    println!("through the second floor's window onto the firs: {through} of {tried}");
    // From the parapet's top, a sprint and a jump outwards: west, where
    // the nearest firs stand six metres off, and south, two metres off;
    // where it first comes down.
    let west = crate::trig::yaw_of(-1, 0);
    for (what, from, yaw) in [
        ("west", at(-23.85, 54.0), west),
        ("south", at(-21.0, 50.15), south),
    ] {
        let (mut s, me) = last_room(k, 30);
        s.place_on(me, from, up(13.6), yaw);
        s.advance(s.t + 300);
        let start = s.fig[me].body(s.t);
        let mut down = None;
        let mut flew = false;
        for t in 0..20 {
            let seq = s.fig[me].ack.wrapping_add(1);
            let now = s.t;
            s.input(
                me,
                Input::Move {
                    seq,
                    t: now,
                    dir: (yaw >> 8) as u8,
                    moving: true,
                    walking: false,
                    duck: false,
                    jump: t == 0,
                    sprint: true,
                    slide: false,
                },
            );
            for k in 1..=5 {
                s.advance(now + 20 * k);
                let b = s.fig[me].body(s.t);
                flew |= b.air;
                if flew && !b.air && down.is_none() {
                    down = Some((b.p, b.z));
                }
            }
        }
        let (p, z) = down.expect("came down");
        let on = underfoot(map, p, z);
        println!(
            "from the parapet {what}, {}: a sprint and a jump comes down {:.1} m off at {} on {}",
            show((start.p, start.z)),
            apart(start.p, p),
            show((p, z)),
            look_name(on)
        );
        if on == Some(look::FIRS) {
            landed.push(format!("parapet {what}: {}", show((p, z))));
        }
    }
    println!("on the firs: {landed:?}");
    assert!(landed.is_empty());
}

/// Fynd 1 is the map's alone: the other maps' towers do not stand by a
/// solid as high as their second floor (Staden's tower stands in its
/// square). (Green: printed.)
#[test]
fn review_0108_the_tower_on_staden() {
    let map = map_of("Staden");
    let g = map.ground();
    let r = Reach::of(map, &g);
    let mut roofs = 0;
    for j in 0..r.ny {
        for i in 0..r.nx {
            let p = r.point(i, j);
            for &z in &r.levels[j * r.nx + i] {
                if underfoot(map, p, z) == Some(look::ROOF) {
                    roofs += 1;
                }
            }
        }
    }
    println!("points of roof reached on Staden: {roofs}");
}

// ---- Lines of sight ----------------------------------------------------------

fn eye(p: (P, i32)) -> V {
    (
        i64::from(p.0 .0),
        i64::from(p.0 .1),
        i64::from(p.1) + shot::EYE,
    )
}

/// A line of sight: its length in metres and the places at its ends.
type Line = (f64, (P, i32), (P, i32));

fn apart(a: P, b: P) -> f64 {
    let (dx, dy) = (m(i64::from(a.0 - b.0)), m(i64::from(a.1 - b.1)));
    (dx * dx + dy * dy).sqrt()
}

/// Where a figure stands on `map`, on a lattice three metres apart, at
/// each height of its open ground: as `tests30::places`.
fn lattice(map: &Map) -> Vec<(P, i32)> {
    let g = map.ground();
    let step = 3 * M;
    let mut out = Vec::new();
    let mut x = -map.hx + step / 2;
    while x < map.hx {
        let mut y = -map.hy + step / 2;
        while y < map.hy {
            for &l in crate::ways::levels(map.name) {
                let top = g.support((x, y), l + M / 4);
                if (top - l).abs() <= M / 4
                    && g.fits((x, y), top, STAND)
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

/// The share of pairs of places thirty metres apart or more that see each
/// other eye to eye, as `tests30` measures it, and the longest such lines.
fn openness(map: &Map, skip: &dyn Fn((P, i32)) -> bool) -> (f64, usize, Vec<Line>) {
    let g = map.ground();
    let at = lattice(map);
    let far = i64::from(30 * M).pow(2);
    let (mut pairs, mut seen) = (0u64, 0u64);
    let mut lines = Vec::new();
    for (i, &a) in at.iter().enumerate() {
        for &b in &at[i + 1..] {
            if skip(a) || skip(b) {
                continue;
            }
            pairs += 1;
            let d = i64::from(a.0 .0 - b.0 .0).pow(2) + i64::from(a.0 .1 - b.0 .1).pow(2);
            if d >= far && shot::clear(&g, eye(a), eye(b)) {
                seen += 1;
                lines.push((apart(a.0, b.0), a, b));
            }
        }
    }
    lines.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    (100.0 * seen as f64 / pairs as f64, at.len(), lines)
}

/// The note's measure on the other maps: Fjället 1.15 % of the pairs of
/// places thirty metres or more apart see each other, Staden 5.4 %. The
/// same on Staden, and on Djungeln, Fabriken and Varvet, the other big
/// maps, for comparison; and the longest lines off Fjället's piste.
/// (Green: printed.)
#[test]
fn review_0108_how_open_the_maps_are() {
    let none = |_: (P, i32)| false;
    for name in ["Fjället", "Staden", "Djungeln", "Fabriken", "Varvet"] {
        let (share, n, lines) = openness(map_of(name), &none);
        println!(
            "{name}: {n} places, {share:.2} % of the pairs 30 m or more apart see each other; the longest {:.1} m",
            lines.first().map_or(0.0, |l| l.0)
        );
    }
    let piste = |p: (P, i32)| p.0 .0 >= 12 * M && p.0 .0 < 24 * M;
    let (share, _, lines) = openness(map_of("Fjället"), &piste);
    let rows: Vec<String> = lines
        .iter()
        .take(10)
        .map(|(d, a, b)| format!("{d:.1} m: {} - {}", show(*a), show(*b)))
        .collect();
    println!(
        "Fjället off the piste: {share:.2} %; {} lines of 30 m or more, the longest:\n  {}",
        lines.len(),
        rows.join("\n  ")
    );
    // Into the piste: from a place off it to one on it.
    let (_, _, all) = openness(map_of("Fjället"), &none);
    let into = all.iter().filter(|l| piste(l.1) != piste(l.2)).count();
    let along = all.iter().filter(|l| piste(l.1) && piste(l.2)).count();
    println!(
        "lines of 30 m or more: {} in all, {along} along the piste, {into} from off it onto it",
        all.len()
    );
    let longest_along = all.iter().find(|l| piste(l.1) && piste(l.2));
    if let Some((d, a, b)) = longest_along {
        println!(
            "the longest along the piste: {d:.1} m, {} - {}",
            show(*a),
            show(*b)
        );
    }
}

/// Fynd 2. The note: "Svängen gör att ingen ser rakt igenom" the
/// tunnel. But the tunnel's three legs, four metres wide, leave a line on
/// the slant through all three: from places in the valley south east of
/// the mouth a standing figure sees, eye to eye, into the tunnel's last
/// leg and the yard, and from there out. Held: no line of sight from the
/// valley before the mouth into the last leg or the yard.
#[test]
fn review_0108_nobody_sees_through_the_tunnel() {
    let map = map_of("Fjället");
    let g = map.ground();
    let r = Reach::of(map, &g);
    let all = r.places(&g, 2);
    let outside: Vec<(P, i32)> = all
        .iter()
        .copied()
        .filter(|p| p.1 == 0 && p.0 .1 < 6 * M)
        .collect();
    let inside: Vec<(P, i32)> = all
        .iter()
        .copied()
        .filter(|p| {
            p.1 == 0 && p.0 .1 > 14 * M && p.0 .0 > -36 * M && p.0 .0 < -18 * M && p.0 .1 < 30 * M
        })
        .collect();
    let mut seers: Vec<(P, i32)> = Vec::new();
    let mut seen: Vec<(P, i32)> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    for &a in &outside {
        for &b in &inside {
            if shot::clear(&g, eye(a), eye(b)) {
                if !seers.contains(&a) {
                    seers.push(a);
                }
                if !seen.contains(&b) {
                    seen.push(b);
                }
                lines.push((apart(a.0, b.0), a, b));
            }
        }
    }
    lines.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    let xs: Vec<f64> = seers.iter().map(|p| m(i64::from(p.0 .0))).collect();
    let ys: Vec<f64> = seers.iter().map(|p| m(i64::from(p.0 .1))).collect();
    let ins_y: Vec<f64> = seen.iter().map(|p| m(i64::from(p.0 .1))).collect();
    let min = |v: &[f64]| v.iter().cloned().fold(f64::MAX, f64::min);
    let max = |v: &[f64]| v.iter().cloned().fold(f64::MIN, f64::max);
    println!(
        "{} places before the tunnel and {} in its last leg and the yard (half a metre apart): \
         {} of the first see {} of the second, {} lines; the seers from x {:.1} to {:.1}, y {:.1} to {:.1}; \
         those seen from y {:.1} to {:.1}",
        outside.len(),
        inside.len(),
        seers.len(),
        seen.len(),
        lines.len(),
        min(&xs),
        max(&xs),
        min(&ys),
        max(&ys),
        min(&ins_y),
        max(&ins_y)
    );
    for l in lines.iter().take(3).chain(lines.iter().rev().take(3)) {
        println!("  {:.1} m: {} - {}", l.0, show(l.1), show(l.2));
    }
    assert!(lines.is_empty());
}

// ---- The ring and the bots ------------------------------------------------------

/// Fynd 4. Where the ring ends: of many games' plans, how many have no
/// place where a figure stands within the ring of fifteen metres and the
/// last one of six before it closes to nothing, on Fjället and on Staden
/// (the forest and the rock under the plateau are no place to stand; nor
/// the firs and roofs of fynd 1). (Green: printed.)
#[test]
fn review_0108_where_the_ring_ends() {
    for name in ["Fjället", "Staden"] {
        let map = map_of(name);
        let g = map.ground();
        let r = Reach::of(map, &g);
        // (Not on the firs or a roof: fynd 1.)
        let places: Vec<(P, i32)> = r
            .places(&g, 4)
            .into_iter()
            .filter(|&(p, z)| {
                let l = underfoot(map, p, z);
                l != Some(look::FIRS) && l != Some(look::ROOF)
            })
            .collect();
        let n = 2_000u64;
        for step in [3, 4] {
            let (mut empty, mut few) = (0, 0);
            for c in 0..n {
                let plan = Storm::plan(0, map.hx, crate::mix(c ^ 0xF1E1));
                let mid = plan.c[step];
                let rr = i64::from(RADIUS[step]).pow(2);
                let inside = places
                    .iter()
                    .filter(|p| {
                        i64::from(p.0 .0 - mid.0).pow(2) + i64::from(p.0 .1 - mid.1).pow(2) <= rr
                    })
                    .count();
                // (A point for each square metre.)
                if inside == 0 {
                    empty += 1;
                } else if inside < 4 {
                    few += 1;
                }
            }
            println!(
                "{name}: of {n} plans the ring of {} m has no place to stand in {empty}, \
                 less than four square metres in {few}",
                RADIUS[step] / M
            );
        }
    }
}

/// Bots alone play Fjället to its end, as `tests7` holds with three
/// games; here six on each of the two maps, with how long each game took,
/// how many were put out by the ring and how many by weapons, how many
/// were armed after a minute and where the last ones fell. (Green:
/// printed.)
#[test]
fn review_0108_bots_on_the_mountain_and_in_the_town() {
    for name in ["Fjället", "Staden"] {
        let k = index_of(name);
        let mut rows = Vec::new();
        let mut ends = Vec::new();
        for seed in 10..16u64 {
            let mut s = State::new();
            s.open(seed);
            let a = s
                .join_with(
                    b"Ett",
                    Some(Setup {
                        mode: mode::LAST,
                        map: k,
                        bots: 1,
                        fill: true,
                        takeover: true,
                    }),
                )
                .unwrap();
            let (mut now, mut armed, mut seen) = (0, 0, s.hap_seq);
            let (mut by_ring, mut by_arms, mut end) = (0, 0, None);
            let mut high = 0;
            while now < 400_000 && end.is_none() {
                now += 100;
                s.advance(now);
                if s.phase == Phase::Freeze && s.fig[a].alive {
                    s.fig[a].alive = false;
                    s.fig[a].hp = 0;
                }
                if now == 60_000 {
                    armed = (0..SLOTS)
                        .filter(|&i| {
                            s.fig[i].primary != weapons::NONE || s.fig[i].secondary != weapons::NONE
                        })
                        .count();
                }
                if now % 5_000 == 0 {
                    high = high.max(
                        (0..SLOTS)
                            .filter(|&i| s.fig[i].alive && s.fig[i].body(s.t).z > up(1.0))
                            .count(),
                    );
                }
                while seen != s.hap_seq {
                    let h = s.haps[seen as usize % HAPS];
                    seen = seen.wrapping_add(1);
                    if h.kind == hap::OUT {
                        if h.c == weapons::STORM {
                            by_ring += 1;
                        } else {
                            by_arms += 1;
                        }
                    }
                    if h.kind == hap::ROUND {
                        end = Some(h.t);
                    }
                }
            }
            let t = end.unwrap_or_else(|| panic!("{name} seed {seed}: no end"));
            ends.push(t / 1000);
            rows.push(format!(
                "seed {seed}: {} s, out by weapons {by_arms}, by the ring {by_ring}, armed after a minute {armed}, \
                 up off the floor at once at most {high}",
                t / 1000
            ));
        }
        ends.sort();
        println!("{name}: games of {:?} s\n  {}", ends, rows.join("\n  "));
    }
}

// ---- The skis ----------------------------------------------------------------

/// On the snow the bikes are skis, and nowhere else: Staden's bikes are
/// laid with the six paints of bikes as before the branch (k % 6), and a
/// figure on skis goes as fast as one on a bike, on the piste's slope
/// too. (Green: printed.)
#[test]
fn review_0108_skis_and_bikes() {
    for (name, snow) in [("Staden", false), ("Fjället", true)] {
        let k = index_of(name);
        let (s, _) = last_room(k, 9);
        let lying: Vec<u8> = s
            .drops
            .iter()
            .filter(|d| d.lies() && d.weapon == gear::BIKE)
            .map(|d| d.spare)
            .collect();
        println!("{name}: paints {lying:?}");
        for (j, &p) in lying.iter().enumerate() {
            if snow {
                assert!((weapons::SKIS..weapons::BIKE_PAINTS).contains(&p));
            } else {
                assert_eq!(usize::from(p), j % 6);
            }
        }
    }
    // Up the piste's slope to the plateau on skis, and on the flat.
    let k = index_of("Fjället");
    let north = crate::trig::yaw_of(0, 1);
    let east = crate::trig::yaw_of(1, 0);
    for (what, from, z, yaw) in [
        ("flat, north", at(18.0, -30.0), 0, north),
        ("the piste's slope, north", at(14.0, -8.0), 0, north),
        ("the footbridge's stair, east", at(1.0, -45.0), 0, east),
    ] {
        let (mut s, me) = last_room(k, 9);
        let d = s
            .drops
            .iter()
            .copied()
            .find(|d| d.lies() && d.weapon == gear::BIKE)
            .unwrap();
        s.place_on(me, (d.p.0, d.p.1), d.p.2, u16::from(d.mag) << 8);
        let seq = s.fig[me].ack.wrapping_add(1);
        s.input(me, Input::Pick { seq, id: d.id });
        assert!(s.fig[me].riding());
        s.place_on(me, from, z, yaw);
        s.advance(s.t + 300);
        let b0 = s.fig[me].body(s.t);
        let (p, z) = run(&mut s, me, yaw, 2_000, &|_| false);
        println!(
            "on skis, {what}: from {} for 2 s: {:.1} m, at {}",
            show((b0.p, b0.z)),
            apart(b0.p, p),
            show((p, z))
        );
    }
}

// ---- What a room costs ---------------------------------------------------------

/// What a room of the last one standing costs the server on Fjället
/// against Staden, as a stand-in for the fuel `vy-room` counts (its test
/// of the longest a page stays away is on Staden only): ten seconds
/// caught up at once, with bots filling the room, at a few moments of
/// a game, natively and timed (the least of three). (Green: printed.)
#[test]
fn review_0108_what_catching_up_costs_natively() {
    let mut totals = Vec::new();
    for name in ["Staden", "Fjället"] {
        let k = index_of(name);
        let mut worst = 0u128;
        let mut sum = 0u128;
        for seed in [0u64, 2_000, 8_000, 9_000, 45_000] {
            for from in [15_000i64, 45_000, 90_000] {
                let mut best = u128::MAX;
                for _ in 0..3 {
                    let mut s = State::new();
                    s.open(seed);
                    s.join_with(
                        b"Ett",
                        Some(Setup {
                            mode: mode::LAST,
                            map: k,
                            bots: 2,
                            fill: true,
                            takeover: false,
                        }),
                    )
                    .unwrap();
                    let mut now = 0;
                    while now < from {
                        now += 100;
                        s.advance(now);
                    }
                    let t0 = std::time::Instant::now();
                    s.advance(from + 10_000);
                    best = best.min(t0.elapsed().as_micros());
                }
                worst = worst.max(best);
                sum += best;
            }
        }
        println!(
            "{name}: ten seconds caught up at once, 15 rooms: {} µs in all, the dearest {worst} µs",
            sum
        );
        totals.push(sum);
    }
    println!(
        "Fjället against Staden: {:.2}",
        totals[1] as f64 / totals[0] as f64
    );
}

/// The page draws the tops of firs over the thickets' edges (`models::
/// fir_top`): cones from 0.4 m under a thicket's top to 3.1 m over it,
/// 4.7 m for a tall one, leaning out half a metre. The rules have
/// nothing there. Of the lines of sight between places a figure gets to
/// (two metres apart; not on the firs or roofs of fynd 1), how many pass
/// over a thicket lower than 3.1 m over its top, where the page may draw
/// a fir's top that hides what the rules see; and from where. (Green:
/// printed.)
#[test]
fn review_0108_lines_over_the_firs() {
    let map = map_of("Fjället");
    let g = map.ground();
    let r = Reach::of(map, &g);
    let at: Vec<(P, i32)> = r
        .places(&g, 8)
        .into_iter()
        .filter(|&(p, z)| {
            let l = underfoot(map, p, z);
            l != Some(look::FIRS) && l != Some(look::ROOF)
        })
        .collect();
    let firs: Vec<&crate::geo::Solid> =
        map.solids.iter().filter(|s| s.look == look::FIRS).collect();
    let near_top = |x: i64, y: i64, z: i64| {
        firs.iter().any(|s| {
            i64::from(s.x0) <= x
                && x < i64::from(s.x1)
                && i64::from(s.y0) <= y
                && y < i64::from(s.y1)
                && z >= i64::from(s.z1)
                && z < i64::from(s.z1) + i64::from(31 * M / 10)
        })
    };
    let (mut clear, mut over) = (0u64, 0u64);
    let mut by: Vec<(String, u64)> = Vec::new();
    let kind = |p: (P, i32)| -> &'static str {
        let z = p.1;
        if z >= up(12.0) {
            "tornets utsikt"
        } else if z >= up(6.9) {
            "toppen"
        } else if z >= up(3.4) {
            "platån"
        } else if z >= up(2.9) {
            "gångbron"
        } else {
            "dalen"
        }
    };
    let mut sample = Vec::new();
    for (i, &a) in at.iter().enumerate() {
        for &b in &at[i + 1..] {
            if apart(a.0, b.0) < 10.0 {
                continue;
            }
            let (ea, eb) = (eye(a), eye(b));
            if !shot::clear(&g, ea, eb) {
                continue;
            }
            clear += 1;
            let n = (apart(a.0, b.0) * 4.0) as i64;
            let hit = (1..n).any(|k| {
                let x = ea.0 + (eb.0 - ea.0) * k / n;
                let y = ea.1 + (eb.1 - ea.1) * k / n;
                let z = ea.2 + (eb.2 - ea.2) * k / n;
                near_top(x, y, z)
            });
            if hit {
                over += 1;
                let (ka, kb) = (kind(a), kind(b));
                let key = if ka <= kb {
                    format!("{ka} - {kb}")
                } else {
                    format!("{kb} - {ka}")
                };
                match by.iter_mut().find(|e| e.0 == key) {
                    Some(e) => e.1 += 1,
                    None => by.push((key, 1)),
                }
                if sample.len() < 6
                    && (ka == "dalen" || kb == "dalen" || ka == "platån" || kb == "platån")
                {
                    sample.push(format!(
                        "{:.1} m: {} - {}",
                        apart(a.0, b.0),
                        show(a),
                        show(b)
                    ));
                }
            }
        }
    }
    by.sort_by_key(|e| core::cmp::Reverse(e.1));
    println!(
        "{} places; {clear} lines of sight of ten metres or more, {over} of them over a thicket lower than 3.1 m over it:\n  {}\nsome: {sample:?}",
        at.len(),
        by.iter().map(|e| format!("{}: {}", e.0, e.1)).collect::<Vec<_>>().join("\n  ")
    );
}
