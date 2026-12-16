//! Granskning 0112 (commit 088afde, granskning 0107 fynd 2): the
//! defenders who go to a zone that is being taken, tried by someone who
//! did not write it. A test marked `#[ignore = "fynd N"]` fails on the
//! commit as reviewed and shows finding N of
//! `docs/reviews/0112-zoner-pa-djungeln.md`; the others hold on it, and
//! those that measure print what they found.

use crate::geo::M;
use crate::maps::MAPS;
use crate::{hap, mode, sim, Phase, Setup, State, HAPS, HOLD, SLOTS};

const NEVER: i64 = i64::MAX;

/// A defender that comes this near the middle of the zone being taken
/// has gone to it: the reach `bot::zone_post` counts attackers in. Those
/// that hold the other zone came no nearer than 22 m in these scenes.
const NEAR: f64 = 18.0;

fn index_of(name: &str) -> u8 {
    MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

fn zones_on(map: u8, bots: u8) -> Setup {
    Setup {
        mode: mode::ZONES,
        map,
        bots,
        fill: true,
        takeover: true,
    }
}

fn d2(a: (i32, i32), b: (i32, i32)) -> i64 {
    let (dx, dy) = (i64::from(a.0 - b.0), i64::from(a.1 - b.1));
    dx * dx + dy * dy
}

fn metres(d2: i64) -> f64 {
    (d2 as f64).sqrt() / f64::from(M)
}

fn out(s: &mut State, i: usize) {
    s.fig[i].alive = false;
    s.fig[i].hp = 0;
}

/// A room of the zone game on `map`, two people in it, one in each team,
/// and bots of the middle skill, at the moment the play of round `round`
/// of the match `matches` begins: the room, the attacking person and the
/// defending one. The rounds before it end at once, the attackers put
/// out.
fn in_play(map: u8, seed: u64, matches: u16, round: u8) -> (State, usize, usize) {
    let mut s = State::new();
    s.open(seed);
    let a = s.join_with(b"Ett", Some(zones_on(map, 1))).unwrap();
    let b = s.join(b"Tva").unwrap();
    let mut now = 0;
    while !(s.phase == Phase::Play && s.matches == matches && s.round == round) {
        now += 50;
        s.advance(now);
        if s.phase == Phase::Play && !(s.matches == matches && s.round == round) {
            for i in 0..SLOTS {
                if s.fig[i].present && s.fig[i].team == s.attack {
                    out(&mut s, i);
                }
            }
        }
        assert!(now < 3_600_000, "no round {round} of match {matches}");
    }
    let (att, def) = if s.fig[a].team == s.attack {
        (a, b)
    } else {
        (b, a)
    };
    (s, att, def)
}

/// The defending bots of `s`.
fn defending_bots(s: &State) -> Vec<usize> {
    (0..SLOTS)
        .filter(|&i| {
            let f = &s.fig[i];
            f.present && f.alive && f.bot && f.team != s.attack
        })
        .collect()
}

/// The defending bots of `s` posted at the zone other than `z`.
fn others(s: &State, z: usize) -> Vec<usize> {
    defending_bots(s)
        .into_iter()
        .filter(|&i| usize::from(s.fig[i].mind.zone % 2) != z)
        .collect()
}

/// Who stands besides the defending bot that is tried in a scene.
#[derive(Clone, Copy, PartialEq)]
enum Besides {
    /// Nobody: it is the last defender.
    Nobody,
    /// The other defenders, its team's person too, stand still far off the
    /// map, out of everyone's way, and think no more: the team is whole,
    /// but only this bot acts.
    Still,
}

/// What came of zone `z` being taken, from `s0` as its play begins: the
/// attackers' bots are put out, and `takers` of the attackers stand
/// still in the zone (the attacking person and, for two, a bot that
/// thinks no more). Of the defenders only the bot `one` acts; the others
/// are as `besides` says. Then up to 40 s are played: how the round
/// ended (2: by the zone; `None`: it had not), and how near `one` came to
/// the middle of the zone, in metres.
fn one_tried(
    s0: &State,
    att: usize,
    z: usize,
    takers: usize,
    one: usize,
    besides: Besides,
) -> (Option<u8>, f64) {
    let mut s = s0.clone();
    let c = s.the_map().zones[z];
    let mut second = None;
    for i in 0..SLOTS {
        let f = s.fig[i];
        if f.present && f.team == s.attack && f.bot {
            if takers >= 2 && second.is_none() {
                second = Some(i);
            } else {
                out(&mut s, i);
            }
        }
    }
    s.place(att, c, 0);
    if let Some(j) = second {
        s.place(j, (c.0 + M, c.1), 0);
        s.fig[j].mind.think_at = NEVER;
    }
    for i in 0..SLOTS {
        let f = s.fig[i];
        if !f.present || !f.alive || f.team == s.attack || i == one {
            continue;
        }
        if besides == Besides::Nobody {
            out(&mut s, i);
        } else {
            s.place_on(i, (150 * M + 2 * M * i as i32, 150 * M), 0, f.yaw);
            s.fig[i].mind.think_at = NEVER;
        }
    }
    let b = s.fig[att].body(s.t);
    assert!(
        s.the_map().in_zone(z, b.p, b.z),
        "the taker stands in the zone"
    );
    let mut near = i64::MAX;
    let mut seen = s.hap_seq;
    let t0 = s.t;
    let mut end = None;
    let mut now = t0;
    while now < t0 + 40_000 && end.is_none() {
        now += 50;
        s.advance(now);
        if s.fig[one].alive {
            near = near.min(d2(s.fig[one].pos(now), c));
        }
        while seen != s.hap_seq {
            let h = s.haps[seen as usize % HAPS];
            seen = seen.wrapping_add(1);
            if h.kind == hap::ROUND {
                end = Some(h.b);
            }
        }
    }
    (end, metres(near))
}

/// Whether the bot tried went to the zone being taken: it came within
/// [`NEAR`] of its middle, or put out those taking it (the round ended
/// with the attackers out; they do not fire).
fn went(end: Option<u8>, near: f64) -> bool {
    near < NEAR || end == Some(0)
}

/// The scenes: a map, a seed, a match and a round of it. The first match
/// of a room and the second, on both maps of the zone game.
const SCENES: [(&str, u64, u16, u8); 8] = [
    ("Djungeln", 3, 1, 1),
    ("Djungeln", 3, 1, 2),
    ("Djungeln", 41, 2, 1),
    ("Djungeln", 41, 2, 4),
    ("Varvet", 5, 1, 1),
    ("Varvet", 5, 1, 3),
    ("Varvet", 77, 2, 1),
    ("Varvet", 77, 2, 2),
];

/// One of the others tried: its number about the zone (`mind.post`),
/// whether it went to the zone, and how the round ended.
type Tried = (u8, bool, Option<u8>);

/// For every scene and zone: the others (the defending bots posted at
/// the other zone), each tried by itself, with `takers` attackers in the
/// zone and the rest of its team as `besides` says.
fn the_others(takers: usize, besides: Besides) -> Vec<(String, usize, Vec<Tried>)> {
    let mut rows = Vec::new();
    for (name, seed, matches, round) in SCENES {
        let (s0, att, _) = in_play(index_of(name), seed, matches, round);
        for z in 0..2 {
            let tried = others(&s0, z)
                .into_iter()
                .map(|i| {
                    let (end, near) = one_tried(&s0, att, z, takers, i, besides);
                    (s0.fig[i].mind.post, went(end, near), end)
                })
                .collect();
            rows.push((
                format!("{name}, seed {seed}, match {matches}, round {round}"),
                z,
                tried,
            ));
        }
    }
    rows
}

/// Fynd 1. One attacker takes a zone alone. The commit sends the
/// defenders posted at it and half of the others, and the rest hold
/// their own; here, of the two others, each tried with the rest of its
/// team standing still off the map, one goes and one holds, at both
/// zones.
#[test]
fn review_0112_half_of_the_others_go_to_a_zone_taken_alone() {
    let mut wrong = 0;
    for (scene, z, tried) in the_others(1, Besides::Still) {
        let went = tried.iter().filter(|t| t.1).count();
        println!(
            "{scene}, zone {}: {went} of {} went; (number, went, end) {tried:?}",
            ["A", "B"][z],
            tried.len()
        );
        wrong += usize::from(went == 0 || went == tried.len());
    }
    assert_eq!(wrong, 0, "all or none of the others went");
}

/// Fynd 2. The last defender standing is a bot posted at the other zone,
/// and one attacker takes a zone alone: it goes there, whichever bot it
/// is.
#[test]
fn review_0112_the_last_defender_goes_to_the_zone() {
    let (mut stayed, mut tried, mut held) = (0, 0, 0);
    for (scene, z, rows) in the_others(1, Besides::Nobody) {
        for (post, went, end) in rows {
            tried += 1;
            if !went {
                stayed += 1;
                held += usize::from(end == Some(2));
                println!(
                    "{scene}: zone {} taken, the last defender (number {post}) held the other; \
                     the round ended {end:?}",
                    ["A", "B"][z]
                );
            }
        }
    }
    println!(
        "the last defender stayed away {stayed} times of {tried}; the zone was held {held} times"
    );
    assert_eq!(stayed, 0);
}

/// Two attackers at the zone being taken: every one of the others goes
/// to it, at both zones, whatever its number (the part of `zone_post`
/// that sends a defender to a zone two attackers are within 18 m of).
/// The commit's "the rest hold their own" is so only for one attacker
/// alone (fynd 3). (Green.)
///
/// (Efter granskningen, av författaren: fynd 3 är rättat så att det
/// kommentaren säger gäller också med två anfallare. Testet håller nu
/// det: av de andra går inte alla, där de är två eller fler.)
#[test]
fn review_0112_two_attackers_bring_every_defender() {
    for (scene, z, tried) in the_others(2, Besides::Still) {
        println!(
            "{scene}, zone {}: (number, went, end) {tried:?}",
            ["A", "B"][z]
        );
        let went = tried.iter().filter(|t| t.1).count();
        assert!(
            tried.len() < 2 || (went > 0 && went < tried.len()),
            "{scene}, zone {z}: {tried:?}"
        );
    }
}

/// The defenders posted at the zone being taken go to it, one attacker
/// in it or two. (Green.)
#[test]
fn review_0112_those_posted_at_the_zone_go_to_it() {
    for (name, seed, matches, round) in SCENES {
        let (s0, att, _) = in_play(index_of(name), seed, matches, round);
        for z in 0..2 {
            for takers in 1..=2 {
                for i in others(&s0, 1 - z) {
                    let (end, near) = one_tried(&s0, att, z, takers, i, Besides::Still);
                    assert!(
                        went(end, near),
                        "{name}, seed {seed}, zone {z}, {takers} takers, number {}: \
                         {near:.1} m, {end:?}",
                        s0.fig[i].mind.post
                    );
                }
            }
        }
    }
}

/// Why it is all or none (fynd 1): a defending bot's number
/// (`mind.post`, three times its place in the team and the team) is even
/// just when it is posted at zone (matches + 1) % 2 (`mind.zone`, its
/// place and the round), in rooms with one to four people, who take
/// places too. So "half of the others" is every one of them at one zone
/// and none at the other, the same zone for a whole match. (Green.)
#[test]
fn review_0112_the_even_numbers_are_posted_at_one_zone() {
    let map = index_of("Djungeln");
    for people in 1..=4u64 {
        let mut s = State::new();
        s.open(11 + people);
        s.join_with(b"P0", Some(zones_on(map, 1))).unwrap();
        for k in 1..people {
            s.join(format!("P{k}").as_bytes()).unwrap();
        }
        let (mut now, mut rounds, mut last) = (0, 0, (0, 0));
        while rounds < 30 {
            now += 50;
            s.advance(now);
            if s.phase != Phase::Play {
                continue;
            }
            if last != (s.matches, s.round) {
                last = (s.matches, s.round);
                rounds += 1;
                let weak = usize::from((s.matches + 1) % 2);
                for i in defending_bots(&s) {
                    let m = s.fig[i].mind;
                    assert_eq!(
                        m.post.is_multiple_of(2),
                        usize::from(m.zone % 2) == weak,
                        "{people} people, match {}, round {}, slot {i}: {m:?}",
                        s.matches,
                        s.round
                    );
                }
            }
            for i in 0..SLOTS {
                if s.fig[i].present && s.fig[i].team == s.attack {
                    out(&mut s, i);
                }
            }
        }
    }
}

/// Fynd 4. Both zones taken at once, each by one attacker standing
/// still, every defending bot in play: each zone is the first that one
/// of those posted at it goes to. In the match where those posted at B
/// have the even numbers, all go to A first, and B is left.
#[test]
#[ignore = "fynd 4"]
fn review_0112_both_zones_at_once() {
    let mut left = 0;
    for (name, seed, matches, round) in SCENES {
        let (s0, att, def) = in_play(index_of(name), seed, matches, round);
        let mut s = s0.clone();
        let zones = s.the_map().zones;
        let mut second = None;
        for i in 0..SLOTS {
            let f = s.fig[i];
            if f.present && f.team == s.attack && f.bot {
                if second.is_none() {
                    second = Some(i);
                } else {
                    out(&mut s, i);
                }
            }
        }
        let j = second.unwrap();
        s.place(att, zones[0], 0);
        s.place(j, zones[1], 0);
        s.fig[j].mind.think_at = NEVER;
        out(&mut s, def);
        let bots = defending_bots(&s);
        let mut near = [[i64::MAX; 2]; SLOTS];
        let mut first = [None; SLOTS];
        let mut seen = s.hap_seq;
        let (t0, mut now, mut end) = (s.t, s.t, None);
        while now < t0 + 40_000 && end.is_none() {
            now += 50;
            s.advance(now);
            for &i in &bots {
                if s.fig[i].alive {
                    for k in 0..2 {
                        let d = d2(s.fig[i].pos(now), zones[k]);
                        near[i][k] = near[i][k].min(d);
                        if first[i].is_none() && metres(d) < NEAR {
                            first[i] = Some(["A", "B"][k]);
                        }
                    }
                }
            }
            while seen != s.hap_seq {
                let h = s.haps[seen as usize % HAPS];
                seen = seen.wrapping_add(1);
                if h.kind == hap::ROUND {
                    end = Some((h.b, (now - t0) / 1000));
                }
            }
        }
        println!(
            "{name}, seed {seed}, match {matches}, round {round}: ended {end:?} (kind, s); \
             (number, posted at, first near, nearest A, nearest B) {:?}",
            bots.iter()
                .map(|&i| (
                    s0.fig[i].mind.post,
                    ["A", "B"][usize::from(s0.fig[i].mind.zone % 2)],
                    first[i],
                    metres(near[i][0]).round(),
                    metres(near[i][1]).round()
                ))
                .collect::<Vec<_>>()
        );
        for k in 0..2 {
            let zone = ["A", "B"][k];
            let answered = bots
                .iter()
                .any(|&i| usize::from(s0.fig[i].mind.zone % 2) == k && first[i] == Some(zone));
            left += usize::from(!answered);
        }
    }
    assert_eq!(left, 0, "zones none of their own went to first");
}

/// Rounds of bots watched as `sim::play` plays them: the same rounds,
/// and for every round won by a zone, which zone, how many attackers
/// were near it and how many defenders stood, and whether any came to
/// it while it was being taken.
#[derive(Default, Debug)]
struct Watched {
    n: usize,
    attackers: usize,
    by_zone: usize,
    by_time: usize,
    /// Rounds won by a zone with one attacker standing within 18 m of it.
    lone: usize,
    /// Rounds won by the zone that, in its match, only the defenders
    /// posted at it go to (`zone_post`'s even numbers are all posted at
    /// the other).
    posted_only: usize,
    /// Rounds won by a zone that no defender came within 18 m of while
    /// it was being taken.
    none_came: usize,
    /// Of those, the ones with only one defender standing.
    last_away: usize,
    /// The defenders standing when the rounds were won by a zone.
    standing: usize,
    /// Rounds in which both zones were being taken at once.
    both: usize,
}

impl Watched {
    fn add(&mut self, w: &Watched) {
        self.n += w.n;
        self.attackers += w.attackers;
        self.by_zone += w.by_zone;
        self.by_time += w.by_time;
        self.lone += w.lone;
        self.posted_only += w.posted_only;
        self.none_came += w.none_came;
        self.last_away += w.last_away;
        self.standing += w.standing;
        self.both += w.both;
    }
}

fn watch(setup: Setup, seed: u64, rounds: usize) -> Watched {
    let mut s = State::new();
    s.open(seed);
    let a = s.join_with(b"Ett", Some(setup)).unwrap_or(0);
    let b = s.join(b"Tva").unwrap_or(1);
    let mut w = Watched::default();
    let mut seen = s.hap_seq;
    let mut now = 0;
    let mut near = [[i64::MAX; SLOTS]; 2];
    let mut both = false;
    while w.n < rounds && now < 3_600_000 * 4 {
        now += 50;
        s.advance(now);
        if s.phase == Phase::Freeze {
            for i in [a, b] {
                if i < SLOTS && s.fig[i].alive {
                    out(&mut s, i);
                }
            }
            near = [[i64::MAX; SLOTS]; 2];
            both = false;
        }
        if s.phase == Phase::Play {
            let map = s.the_map();
            for (k, nearest) in near.iter_mut().enumerate() {
                if s.zone[k] == 0 {
                    *nearest = [i64::MAX; SLOTS];
                    continue;
                }
                for (d, f) in nearest.iter_mut().zip(s.fig.iter()) {
                    if f.present && f.alive && f.team != s.attack {
                        *d = (*d).min(d2(f.pos(now), map.zones[k]));
                    }
                }
            }
            both |= s.zone_up[0] && s.zone_up[1];
        }
        while seen != s.hap_seq {
            let h = s.haps[seen as usize % HAPS];
            seen = seen.wrapping_add(1);
            if h.kind != hap::ROUND || w.n >= sim::MOST {
                continue;
            }
            w.n += 1;
            w.attackers += usize::from(h.a == s.attack);
            w.by_zone += usize::from(h.b == 2);
            w.by_time += usize::from(h.b == 1);
            w.both += usize::from(both);
            if h.b != 2 {
                continue;
            }
            let k = usize::from(s.zone[0] < HOLD);
            w.posted_only += usize::from(k == usize::from((s.matches + 1) % 2));
            let c = s.the_map().zones[k];
            let attackers_near = (0..SLOTS)
                .filter(|&i| {
                    let f = &s.fig[i];
                    f.present
                        && f.alive
                        && f.team == s.attack
                        && d2(f.pos(now), c) < i64::from(18 * M).pow(2)
                })
                .count();
            w.lone += usize::from(attackers_near == 1);
            let standing = (0..SLOTS)
                .filter(|&i| s.fig[i].present && s.fig[i].alive && s.fig[i].team != s.attack)
                .count();
            w.standing += standing;
            let came = near[k].iter().any(|&d| d < i64::from(18 * M).pow(2));
            if !came {
                w.none_came += 1;
                w.last_away += usize::from(standing == 1);
            }
        }
    }
    w
}

/// The rounds won by a zone, on Varvet and Djungeln, as the test of
/// granskning 0107 plays them (the middle skill, its three seeds).
/// `watch` plays the same rounds as `sim::play`. (Green: printed.)
#[test]
fn review_0112_how_the_zones_are_won() {
    for name in ["Varvet", "Djungeln"] {
        let k = index_of(name);
        let mut sum = Watched::default();
        for seed in [7u64, 107, 207] {
            let setup = zones_on(k, 1);
            let w = watch(setup, seed + u64::from(k), 120);
            let r = sim::play(setup, seed + u64::from(k), 120);
            assert_eq!(
                (w.n, w.attackers, w.by_zone, w.by_time),
                (r.n, r.attackers, r.by_zone, r.by_time)
            );
            sum.add(&w);
        }
        println!("{name}: {sum:?}");
    }
}

/// The zone game over ten seeds, on Varvet and Djungeln at every skill:
/// how many rounds of 120 the attackers win, how many by a zone, how many
/// the time runs out of. Held: on Djungeln at the middle skill any three
/// seeds in a row give the 18 taken zones of granskning 0107's test (its
/// own three, 7, 107 and 207, are the first), and over the ten seeds the
/// attackers win between a third and three fifths of the rounds on both
/// maps at every skill. (Green: printed.)
#[test]
fn review_0112_the_zone_game_over_ten_seeds() {
    let seeds: Vec<u64> = (0..10).map(|k| 7 + 100 * k).collect();
    for name in ["Varvet", "Djungeln"] {
        let k = index_of(name);
        for bots in 0..3u8 {
            let rs: Vec<sim::Rounds> = seeds
                .iter()
                .map(|&seed| sim::play(zones_on(k, bots), seed + u64::from(k), 120))
                .collect();
            let att: Vec<usize> = rs.iter().map(|r| r.attackers).collect();
            let zone: Vec<usize> = rs.iter().map(|r| r.by_zone).collect();
            let time: Vec<usize> = rs.iter().map(|r| r.by_time).collect();
            let won: usize = att.iter().sum();
            println!(
                "{name}, skill {bots}: attackers {att:?} (sum {won} of 1200), by a zone {zone:?} \
                 (sum {}), by time {time:?} (sum {})",
                zone.iter().sum::<usize>(),
                time.iter().sum::<usize>()
            );
            assert!((400..=720).contains(&won), "{name}, skill {bots}: {won}");
            if name == "Djungeln" && bots == 1 {
                let threes: Vec<usize> = zone.windows(3).map(|w| w.iter().sum()).collect();
                println!("three seeds in a row: {threes:?}");
                assert!(threes.iter().all(|&n| n >= 18), "{threes:?}");
            }
        }
    }
}

/// (Efter granskningen, av författaren: fynd 4.) Both zones being taken
/// at once: every defending bot is sent to its own zone, whichever its
/// number. `review_0112_both_zones_at_once` watches them walk there, and
/// in two of its eight scenes the round is over in ten seconds, before
/// those posted at B are near it; this asks `zone_post` itself.
#[test]
fn review_0112_both_zones_at_once_each_holds_its_own() {
    for (name, seed, matches, round) in SCENES {
        let (mut s, _, _) = in_play(index_of(name), seed, matches, round);
        s.zone_up = [true, true];
        let zones = s.the_map().zones;
        for i in defending_bots(&s) {
            let own = usize::from(s.fig[i].mind.zone % 2);
            let b = s.fig[i].body(s.t);
            let (post, _) = crate::bot::zone_post(&s, i, b.p, b.z);
            let (dx, dy) = (
                i64::from(post.0 - zones[own].0),
                i64::from(post.1 - zones[own].1),
            );
            assert!(
                dx * dx + dy * dy <= i64::from(3 * M).pow(2),
                "{name} {seed} {matches} {round}: slot {i} posted at {own} sent to {post:?}"
            );
        }
    }
}
