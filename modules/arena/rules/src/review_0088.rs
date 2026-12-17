//! Granskning 0088 (PR #43, cyklar): Arena 19's bikes on Staden in the
//! rules: who may take one, what one who rides may do, what of a bike
//! goes over the wire, and the bots beside them.
//!
//! Written by the reviewer of PR 43, who did not write the code. A test
//! marked `#[ignore = "granskning 0088, fynd N: ..."]` fails on the branch
//! as reviewed and shows finding N of `docs/reviews/0088-cyklar.md`; the
//! others held on it, and hold what the review found to be right.

use crate::drops::{Drop, DROPS};
use crate::geo::M;
use crate::weapons::{self, gear, KNIFE, NONE};
use crate::{hap, maps, mode, nade, wire, Input, Phase, Setup, State, FREEZE, NOBODY, SLOTS};
use std::vec::Vec;

fn staden() -> u8 {
    maps::MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8
}

fn setup(fill: bool) -> Setup {
    Setup {
        mode: mode::LAST,
        map: staden(),
        bots: 1,
        fill,
        takeover: false,
    }
}

/// A room on Staden with the people `names` and bots when `fill`, the
/// game on: their places.
fn room(seed: u64, names: &[&[u8]], fill: bool) -> (State, Vec<usize>) {
    let mut s = State::new();
    s.open(seed);
    let mut slots = Vec::new();
    for (k, name) in names.iter().enumerate() {
        let slot = if k == 0 {
            s.join_with(name, Some(setup(fill)))
        } else {
            s.join(name)
        };
        slots.push(slot.unwrap());
    }
    let t = s.t;
    s.advance(t + FREEZE + 2_000);
    assert_eq!(s.phase, Phase::Play);
    (s, slots)
}

fn bikes(s: &State) -> Vec<Drop> {
    s.drops
        .iter()
        .copied()
        .filter(|d| d.lies() && d.weapon == gear::BIKE)
        .collect()
}

/// The bikes of the room, lying and ridden: how many, and their paints
/// in order.
fn tally(s: &State) -> (usize, Vec<u8>) {
    let mut paints: Vec<u8> = bikes(s).iter().map(|d| d.spare).collect();
    for f in s.fig.iter().filter(|f| f.present && f.riding()) {
        paints.push(f.hand - weapons::BIKE_HAND);
    }
    // And those rolling on by themselves (Arena 24).
    for n in s.nades.iter().filter(|n| n.kind == crate::nade::BIKE_ROLL) {
        paints.push(crate::ride::paint_of(n));
    }
    paints.sort_unstable();
    (paints.len(), paints)
}

/// The paints the map's bikes are laid in.
fn laid_paints() -> Vec<u8> {
    let n = maps::get(staden()).bikes.len();
    let mut p: Vec<u8> = (0..n)
        // (Off the snow, the paints of bikes: from `SKIS` on, skis', Arena
        // 30.)
        .map(|k| (k % usize::from(weapons::SKIS)) as u8)
        .collect();
    p.sort_unstable();
    p
}

/// Figure `i` stands at `d`, the way it stands, and its player asks for it.
fn mount(s: &mut State, i: usize, d: &Drop, seq: u16) {
    s.place_on(i, (d.p.0, d.p.1), d.p.2, u16::from(d.mag) << 8);
    s.input(i, Input::Pick { seq, id: d.id });
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

fn len(p: (i32, i32)) -> f64 {
    let (x, y) = (f64::from(p.0), f64::from(p.1));
    (x * x + y * y).sqrt()
}

/// Granskning 0088, fynd 1. A bike on the ground has a way it stands
/// (`mag`, 256 to the turn) and a paint (`spare`), and the page draws it
/// by them (`three::Three::draw`) and gets on it in that paint
/// (`client::Client::mount`). But an answer carries of each thing on the
/// ground only its id, what it is, who let it fall and where
/// (`wire::write_view`), and `wire::read_view` leaves the rest 0: every
/// bike on the page stands the same way, in the first paint.
#[test]
fn review_0088_a_lying_bike_s_way_and_paint_go_over_the_wire() {
    let (s, me) = room(19, &[b"Prov"], false);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me[0] as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    let lying = bikes(&s);
    assert_eq!(lying.len(), 8);
    for d in &lying {
        let got = w.drops[..w.n_drops]
            .iter()
            .find(|x| x.id == d.id)
            .expect("the bike is in the answer");
        assert_eq!(
            (got.mag, got.spare),
            (d.mag, d.spare),
            "bike {} at {:?}: the way it stands and its paint",
            d.id,
            (d.p.0 / M, d.p.1 / M)
        );
    }
}

/// Two people with made-up inputs in any order (moves of every kind
/// dated back, shots, throws, blows of the knife, every slot taken in
/// hand, anything bought, things dropped, any id asked for, taking over),
/// stood now and then at a bike or a weapon, now and then put out, over
/// several games: the room has its eight bikes at every moment, in the
/// paints they were laid in, lying, ridden or rolling, never two of one; one who
/// rides stands and goes no faster than a bike, fires nothing and throws
/// nothing; no hand is one there is not; nobody rides into a new game;
/// and Staden's ground never holds more than its 62 weapons and eight
/// bikes, so the room's 80 places are never all taken there.
#[test]
fn review_0088_no_inputs_lose_make_or_misuse_a_bike() {
    let (mut s, who) = room(88, &[b"Ett", b"Tva"], false);
    let laid = laid_paints();
    let mut dice = Dice(88);
    let mut seq = [0u16; 2];
    let (mut rode, mut games, mut outs, mut most, mut refused) = (0u32, 0u32, 0u32, 0usize, 0u32);
    let mut riding_out = 0u32;
    let mut matches = s.matches;
    let mut round = s.round;
    let mut now = s.t;
    let end = now + 600_000;
    let mut log: Vec<std::string::String> = Vec::new();
    while now < end && games < 12 {
        now += 3 + dice.below(60) as i64;
        s.advance(now);
        // A new game: nobody rides, and the bikes are where the map has
        // them.
        if s.matches != matches || s.round != round {
            (matches, round) = (s.matches, s.round);
            games += 1;
            assert_eq!(s.phase, Phase::Freeze);
            assert!(s.fig.iter().all(|f| !f.riding()), "a rider in a new game");
            let lying = bikes(&s);
            assert_eq!(lying.len(), 8);
            for (d, &(x, y, _, yaw)) in lying.iter().zip(maps::get(staden()).bikes) {
                assert_eq!((d.p.0, d.p.1, d.mag, d.by), (x, y, yaw, NOBODY));
            }
        }
        let k = dice.below(2) as usize;
        let i = who[k];
        let other = who[1 - k];
        // Now and then stood at a bike, or at something else on the
        // ground (the scene, as the tests set it).
        if s.fig[i].alive && dice.below(8) == 0 {
            let lying: Vec<Drop> = s.drops.iter().copied().filter(|d| d.lies()).collect();
            if !lying.is_empty() {
                let want_bike = dice.below(2) == 0;
                let pool: Vec<&Drop> = lying
                    .iter()
                    .filter(|d| (d.weapon == gear::BIKE) == want_bike)
                    .collect();
                if let Some(d) = pool.get(dice.below(pool.len().max(1) as u64) as usize) {
                    s.place_on(i, (d.p.0, d.p.1), d.p.2, dice.below(65_536) as u16);
                    log.push(std::format!("{now} {i} placed at {:?}", d.p));
                    // Mostly asked for at once.
                    if dice.below(4) != 0 {
                        seq[k] = seq[k].wrapping_add(1);
                        s.input(
                            i,
                            Input::Pick {
                                seq: seq[k],
                                id: d.id,
                            },
                        );
                    }
                }
            }
        }
        // Now and then put out by the other.
        if s.fig[i].alive && s.may_fight() && dice.below(1_500) == 0 {
            riding_out += u32::from(s.fig[i].riding());
            s.put_out(i, other, KNIFE, 0);
            outs += 1;
        }
        for _ in 0..1 + dice.below(3) {
            seq[k] = seq[k].wrapping_add(1);
            let back = dice.below(400) as i64;
            let ids: Vec<u16> = s.drops.iter().filter(|d| d.lies()).map(|d| d.id).collect();
            let input = match dice.below(12) {
                0..=2 => Input::Move {
                    seq: seq[k],
                    t: now - back,
                    dir: dice.below(256) as u8,
                    moving: dice.below(5) != 0,
                    walking: dice.below(4) == 0,
                    duck: dice.below(3) == 0,
                    jump: dice.below(5) == 0,
                    sprint: false,
                    slide: dice.below(3) == 0,
                },
                3 | 4 => Input::Pick {
                    seq: seq[k],
                    id: if dice.below(8) == 0 || ids.is_empty() {
                        dice.below(400) as u16
                    } else {
                        ids[dice.below(ids.len() as u64) as usize]
                    },
                },
                5 => Input::Drop { seq: seq[k] },
                6 => Input::Hand {
                    seq: seq[k],
                    slot: dice.below(20) as u8,
                },
                7 | 8 => Input::Shot {
                    seq: seq[k],
                    t: now - back,
                    yaw: dice.below(65_536) as u16,
                    pitch: dice.below(3_000) as i16 - 1_500,
                    force: [0, 100, crate::FORCE][dice.below(3) as usize],
                },
                9 => Input::Buy {
                    seq: seq[k],
                    item: [
                        gear::BIKE,
                        weapons::BIKE,
                        weapons::RIFLE,
                        gear::VEST_HELMET,
                        gear::NADE,
                        gear::BLADE + 2,
                    ][dice.below(6) as usize],
                },
                10 => Input::Scope {
                    seq: seq[k],
                    on: dice.below(2) == 0,
                },
                _ => match dice.below(2) {
                    0 => Input::Reload { seq: seq[k] },
                    _ => Input::Take {
                        seq: seq[k],
                        slot: dice.below(12) as u8,
                    },
                },
            };
            let before = s.fig[i];
            let (shots, haps) = (before.shots, s.hap_seq);
            s.input(i, input);
            log.push(std::format!(
                "{now} {i} {input:?} riding {}",
                s.fig[i].riding()
            ));
            if log.len() > 64 {
                log.drain(..32);
            }
            let after = s.fig[i];
            if before.riding() && after.riding() {
                rode += 1;
                // Nothing fired, thrown or struck from a bike.
                assert_eq!(after.shots, shots, "{input:?}");
                assert_eq!(after.nades, before.nades, "{input:?}");
                for h in haps..s.hap_seq {
                    let h = s.haps[h as usize % crate::HAPS];
                    assert!(
                        !(matches!(h.kind, hap::SHOT | hap::THROW) && usize::from(h.a) == i),
                        "{input:?}: {h:?}"
                    );
                }
            }
            if matches!(input, Input::Pick { .. }) && !after.riding() && !before.riding() {
                refused += 1;
            }
        }
        // At every moment: eight bikes, lying, ridden or rolling, in their paints.
        let (n, paints) = tally(&s);
        assert_eq!(n, 8, "at {now}");
        assert_eq!(paints, laid, "at {now}");
        let mut ids: Vec<u16> = s.drops.iter().filter(|d| d.lies()).map(|d| d.id).collect();
        let lying = ids.len();
        most = most.max(lying);
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), lying, "two things on the ground with one id");
        for (j, f) in s.fig.iter().enumerate().filter(|(_, f)| f.present) {
            let h = f.hand;
            assert!(
                h <= 2 || f.nade_in_hand().is_some() || weapons::rides(h),
                "figure {j} holds {h}"
            );
            assert!(
                h != 0 || f.primary != NONE,
                "figure {j}: an empty long slot"
            );
            assert!(
                h != 1 || f.secondary != NONE,
                "figure {j}: an empty pistol slot"
            );
            if f.riding() {
                assert!(f.alive, "figure {j} rides out of the game");
                // At a bike's speed at most, and standing.
                assert!(len(f.step()) <= f64::from(weapons::BIKE_SPEED) * 1.01);
                // (One that ducked as it got on stands up at the next
                // step: `Ground::run`.)
                if f.body(now).ducked && !f.body(now).air {
                    let mut later = s.clone();
                    later.advance(now + 1);
                    let b = later.fig[j].body(now + 1);
                    assert!(
                        !b.ducked || b.air,
                        "figure {j} ducks on a bike: {b:?} {:?}",
                        &log[log.len().saturating_sub(12)..]
                    );
                }
            }
        }
    }
    std::println!(
        "{games} games, {rode} inputs on a bike, {outs} put out ({riding_out} on a bike), {refused} asks refused, at most {most} things on the ground"
    );
    assert!(
        games >= 3 && rode >= 500 && riding_out >= 1,
        "{games} games, {rode} on a bike, {riding_out} put out on one"
    );
    let map = maps::get(staden());
    assert!(most <= map.loot.len() + map.bikes.len() && most < DROPS);
}

/// One who rides goes 512 a ms at most (8 m/s), whatever its player
/// asks: walking, ducking, jumping, the scope up, any way at all; it
/// never ducks; and along the street it does go that fast. A move dated
/// back to before it got on does not take the bike's speed back with it.
#[test]
fn review_0088_a_rider_goes_no_faster_than_a_bike_and_never_ducks() {
    let (mut s, me) = room(19, &[b"Prov"], false);
    let me = me[0];
    let d = bikes(&s)[0];
    // On foot a moment first, then on.
    s.place_on(me, (d.p.0, d.p.1), d.p.2, u16::from(d.mag) << 8);
    let t0 = s.t;
    s.advance(t0 + 300);
    let mut seq = 1;
    s.input(me, Input::Pick { seq, id: d.id });
    assert!(s.fig[me].riding());
    let mut fastest = 0.0f64;
    let mut along = 0.0f64;
    for dir in (0..256).step_by(16) {
        for walking in [false, true] {
            for duck in [false, true] {
                for jump in [false, true] {
                    for scope in [false, true] {
                        s.place_on(me, (d.p.0, d.p.1), d.p.2, u16::from(d.mag) << 8);
                        let t = s.t;
                        seq += 1;
                        s.input(me, Input::Scope { seq, on: scope });
                        seq += 1;
                        // Dated back as far as the room takes it.
                        s.input(
                            me,
                            Input::Move {
                                seq,
                                t: t - crate::LAG,
                                dir: dir as u8,
                                moving: true,
                                walking,
                                duck,
                                jump,
                                sprint: false,
                                slide: duck,
                            },
                        );
                        let a = s.fig[me].body(s.t).p;
                        for k in 1..=6 {
                            s.advance(t + 100 * k);
                            let b = s.fig[me].body(s.t);
                            assert!(!b.ducked, "ducked on a bike");
                        }
                        let b = s.fig[me].body(s.t).p;
                        let went = len((b.0 - a.0, b.1 - a.1)) / 600.0;
                        fastest = fastest.max(went);
                        if dir == usize::from(d.mag) && !walking {
                            along = along.max(went);
                        }
                        assert!(s.fig[me].riding());
                        assert!(!s.fig[me].scoped);
                    }
                }
            }
        }
    }
    std::println!("fastest {fastest:.1} a ms, along the street {along:.1}");
    assert!(
        fastest <= f64::from(weapons::BIKE_SPEED) * 1.01,
        "{fastest}"
    );
    assert!(along >= f64::from(weapons::BIKE_SPEED) * 0.95, "{along}");
}

/// A bike is taken only by one who stands at it, only while it lies,
/// and only by one who rides none: a bike ridden by another cannot be
/// asked for by its old id, nor the same one twice; and no slot in hand
/// (`Input::Hand` with a bike's hand), purchase or taking over puts a
/// figure on one.
#[test]
fn review_0088_a_bike_is_taken_only_at_it_and_only_once() {
    let (mut s, who) = room(19, &[b"Ett", b"Tva"], false);
    let (a, b) = (who[0], who[1]);
    let all = bikes(&s);
    let d = all[0];
    // A step beyond reach.
    s.place_on(a, (d.p.0 + crate::drops::REACH + M / 10, d.p.1), d.p.2, 0);
    s.input(a, Input::Pick { seq: 1, id: d.id });
    assert!(!s.fig[a].riding());
    // Neither by a bike's hand, nor bought, nor taken over.
    s.place_on(a, (d.p.0, d.p.1), d.p.2, 0);
    for (k, slot) in (weapons::BIKE_HAND..weapons::BIKE_HAND + weapons::BIKE_PAINTS).enumerate() {
        s.input(
            a,
            Input::Hand {
                seq: 2 + k as u16,
                slot,
            },
        );
        assert!(!s.fig[a].riding(), "slot {slot}");
    }
    for (k, item) in [gear::BIKE, weapons::BIKE].into_iter().enumerate() {
        s.input(
            a,
            Input::Buy {
                seq: 10 + k as u16,
                item,
            },
        );
        assert!(!s.fig[a].riding(), "bought {item}");
    }
    s.input(
        a,
        Input::Take {
            seq: 12,
            slot: b as u8,
        },
    );
    assert!(!s.fig[a].riding());
    // Both at it: the first to ask rides it, the other asks for nothing.
    s.place_on(b, (d.p.0, d.p.1), d.p.2, 0);
    s.input(a, Input::Pick { seq: 13, id: d.id });
    s.input(b, Input::Pick { seq: 1, id: d.id });
    assert!(s.fig[a].riding());
    assert!(!s.fig[b].riding());
    assert_eq!(tally(&s).0, 8);
    // One who rides takes no other bike.
    let e = all[1];
    s.place_on(a, (e.p.0, e.p.1), e.p.2, 0);
    s.input(a, Input::Pick { seq: 14, id: e.id });
    assert_eq!(s.fig[a].hand, weapons::BIKE_HAND + d.spare);
    assert!(s.drops.iter().any(|x| x.lies() && x.id == e.id));
    // Off: the bike lies with a new id, and the old one is nothing.
    s.input(a, Input::Drop { seq: 15 });
    let left = bikes(&s);
    let it = left.iter().find(|x| x.by == a as u8).unwrap();
    assert_ne!(it.id, d.id);
    s.place_on(b, (it.p.0, it.p.1), it.p.2, 0);
    s.input(b, Input::Pick { seq: 2, id: d.id });
    assert!(!s.fig[b].riding());
    s.input(b, Input::Pick { seq: 3, id: it.id });
    assert!(s.fig[b].riding());
    assert_eq!(s.fig[b].hand, weapons::BIKE_HAND + d.spare);
    assert_eq!(tally(&s), (8, laid_paints()));
}

/// One who rides, with a rifle and a grenade of each kind it carries:
/// the trigger, the knife's heavy blow, the scope and a reload do
/// nothing, and it stays on. To throw it takes the grenade in hand, and
/// that gets it off first; the grenade then goes as one thrown on foot.
#[test]
fn review_0088_a_rider_fires_stabs_and_throws_nothing() {
    let (mut s, me) = room(19, &[b"Prov"], false);
    let me = me[0];
    let d = bikes(&s)[2];
    mount(&mut s, me, &d, 1);
    {
        let f = &mut s.fig[me];
        f.primary = weapons::RIFLE;
        f.mag[0] = 30;
        f.spare[0] = 90;
        f.nades = [1; nade::KINDS];
    }
    let t = s.t;
    s.advance(t + 2_000);
    let (shots, haps) = (s.fig[me].shots, s.hap_seq);
    let mut seq = 2;
    for force in [0, crate::FORCE] {
        let t = s.t;
        s.input(
            me,
            Input::Shot {
                seq,
                t,
                yaw: 0,
                pitch: 0,
                force,
            },
        );
        seq += 1;
        s.advance(t + 1_200);
    }
    s.input(me, Input::Scope { seq, on: true });
    s.input(me, Input::Reload { seq: seq + 1 });
    seq += 2;
    let f = s.fig[me];
    assert!(f.riding());
    assert_eq!(f.shots, shots);
    assert!(!f.scoped);
    assert_eq!(f.reload_end, i64::MAX);
    assert_eq!(f.nades, [1; nade::KINDS]);
    assert_eq!(s.hap_seq, haps, "nothing happened");
    // The grenade in hand: off first.
    s.input(
        me,
        Input::Hand {
            seq,
            slot: weapons::nade::SLOT,
        },
    );
    assert!(!s.fig[me].riding());
    assert_eq!(s.fig[me].nade_in_hand(), Some(0));
    assert_eq!(tally(&s), (8, laid_paints()));
    // Its course is a walker's now.
    assert!(len(s.fig[me].course().w.d[0]) <= f64::from(weapons::get(KNIFE).speed) * 1.01);
}

/// A weapon on the ground, but for its id: what it is, its rounds, who
/// let it fall and where.
type Lying = (u8, u8, u8, u8, (i32, i32, i32));

/// Two rooms with the same seed and setup on Staden, one with the bikes
/// taken away as the game begins, side by side until `until` ms: every
/// figure has the same body, hands and health in both, every quarter
/// second, and nobody rides; the bikes stand where they stood; and the
/// weapons on the ground are the same, where they lie and who let them
/// fall (their ids are not: the bikes took eight). How many of the
/// figures had a long weapon at most.
fn as_if_no_bikes(seed: u64, setup: Setup, until: i64) -> usize {
    let new = |bikes: bool| {
        let mut s = State::new();
        s.open(seed);
        s.join_with(b"Mes 80", Some(setup)).unwrap();
        if !bikes {
            for d in s.drops.iter_mut().filter(|d| d.weapon == gear::BIKE) {
                *d = Drop::NONE;
            }
        }
        s
    };
    let (mut with, mut without) = (new(true), new(false));
    assert_eq!(bikes(&with).len(), 8);
    assert!(bikes(&without).is_empty());
    let weapons_of = |s: &State| {
        let mut w: Vec<Lying> = s
            .drops
            .iter()
            .filter(|d| d.lies() && d.weapon != gear::BIKE)
            .map(|d| (d.weapon, d.mag, d.spare, d.by, d.p))
            .collect();
        w.sort_unstable();
        w
    };
    let mut now = 0;
    let mut picked = 0;
    while now < until && with.matches == without.matches {
        now += 250;
        with.advance(now);
        without.advance(now);
        for i in 0..SLOTS {
            let (a, b) = (&with.fig[i], &without.fig[i]);
            assert!(!a.riding(), "figure {i} rides");
            assert_eq!(
                (a.body(now), a.hand, a.primary, a.secondary, a.hp, a.alive),
                (b.body(now), b.hand, b.primary, b.secondary, b.hp, b.alive),
                "figure {i} at {now}"
            );
        }
        assert_eq!(weapons_of(&with), weapons_of(&without), "at {now}");
        for (d, &(x, y, _, _)) in bikes(&with).iter().zip(maps::get(staden()).bikes) {
            assert_eq!((d.p.0, d.p.1, d.by), (x, y, NOBODY));
        }
        picked = picked.max(
            with.fig
                .iter()
                .filter(|f| f.present && f.primary != NONE)
                .count(),
        );
    }
    assert!(now >= until, "a game ended at {now}");
    picked
}

/// The bots of Staden take no bike and play as if none stood there:
/// two minutes of a room of bots (`as_if_no_bikes`).
#[test]
fn review_0088_bots_play_staden_as_if_the_bikes_were_not_there() {
    let picked = as_if_no_bikes(31, setup(true), 120_000);
    std::println!("at most {picked} bots with a long weapon");
    assert!(picked >= 3, "the bots took weapons: {picked}");
}

/// The room of the conformance cases on Staden (`examples/moment.rs`:
/// seed 3, the default setup on map 10, 20.4 s) is the room it was before
/// the bikes, but for them: the same bots where they were, with what
/// they had, and the same weapons on the ground. `granden` did not change
/// for anything the room did (the notes: "ett vapen som förut försvann
/// när en bot släppte sitt ligger nu kvar, så bottarna gör annat").
#[test]
fn review_0088_the_room_of_the_town_s_cases_is_the_same_but_for_the_bikes() {
    let setup = Setup {
        mode: mode::LAST,
        map: staden(),
        ..Setup::DEFAULT
    };
    as_if_no_bikes(3, setup, 20_500);
}

/// Granskning 0088, fynd 3. A player who leaves the room while it rides
/// (closes the page, or its page stops asking) takes the bike with it:
/// `State::leave` empties its place, and the bike is gone from the game
/// until the next one. One put out on a bike leaves it where it fell
/// (`State::fall_from`); one who leaves is to do the same.
#[test]
fn review_0088_a_rider_who_leaves_leaves_the_bike() {
    let (mut s, who) = room(19, &[b"Ett", b"Tva"], false);
    let d = bikes(&s)[4];
    mount(&mut s, who[1], &d, 1);
    assert!(s.fig[who[1]].riding());
    let at = s.fig[who[1]].body(s.t).p;
    s.leave(who[1]);
    let left = bikes(&s);
    assert_eq!(
        tally(&s).0,
        8,
        "the bikes after one rode off: {}",
        left.len()
    );
    assert!(left.iter().any(|x| (x.p.0, x.p.1) == at));
}

/// The fullest answer there can be on Staden: ten figures with the
/// longest names, each with others in its way, every grenade in the air,
/// every cloud and fire, the latest happenings, and 80 things on the
/// ground: it is written whole, it is read back, and it is well within
/// `wire::MAX_VIEW`. An answer that says it carries more than 80 things
/// on the ground is not read.
#[test]
fn review_0088_the_fullest_answer_has_room_and_no_more_is_read() {
    let (mut s, me) = room(19, &[b"Ett"], true);
    let me = me[0];
    for f in s.fig.iter_mut().take(crate::SIDES) {
        assert!(f.present);
        f.name = [b'W'; crate::NAME];
        f.name_len = crate::NAME as u8;
        let c = &mut f.hist[usize::from(f.hist_at)];
        c.blocks.n = crate::BLOCKS as u8;
    }
    for k in 0..crate::HAPS as u8 {
        s.happened(hap::HIT, k, 1, 2, (3, 4, 5));
    }
    for (k, n) in s.nades.iter_mut().enumerate() {
        *n = nade::Nade {
            kind: nade::HE,
            id: k as u16,
            fuse: i64::MAX - 1,
            ..nade::Nade::NONE
        };
    }
    let until = s.t + 1_000;
    for c in s.clouds.iter_mut() {
        c.until = until;
    }
    for f in s.fires.iter_mut() {
        f.until = until;
    }
    for (k, d) in s.drops.iter_mut().enumerate() {
        if !d.lies() {
            *d = Drop {
                id: 1_000 + k as u16,
                weapon: weapons::RIFLE,
                mag: 30,
                spare: 90,
                by: 0,
                t: 0,
                p: (k as i32, -(k as i32), 7),
            };
        }
    }
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut buf);
    assert!(n > 0, "written whole");
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.n_drops, DROPS);
    assert_eq!(w.fig.iter().filter(|f| f.present).count(), crate::SIDES);
    std::println!(
        "the fullest answer on Staden: {n} of {} bytes (before Arena 19 the most was 4 096)",
        wire::MAX_VIEW
    );
    assert!(n + 1_000 < wire::MAX_VIEW, "{n}");
    // One more thing on the ground than there may be: the count says 81
    // and the 81st follows. (A thing on the ground is 18 bytes since its
    // way and paint go over the wire, the rättning of fynd 1; 16 before.)
    const ONE: usize = 18;
    // (After the things on the ground, since Arena 22, what breaks: what
    // is gone, 8 bytes, and how many, none on Staden; since Arena 23 the
    // teams' factions, 2; since Arena 26 the flag and when the player
    // comes back, 21; since Arena 32 a byte that says there is no race.)
    let at = n - 4 - 1 - wire::VIEW_HAPS * 20 - 33 - ONE * DROPS - 1;
    assert_eq!(usize::from(buf[at]), DROPS);
    let mut more = buf[..at].to_vec();
    more.push(DROPS as u8 + 1);
    more.extend_from_slice(&buf[at + 1..at + 1 + ONE * DROPS]);
    more.extend_from_slice(&buf[at + 1..at + 1 + ONE]);
    more.extend_from_slice(&buf[at + 1 + ONE * DROPS..n]);
    assert!(wire::read_view(&more).is_none());
}
