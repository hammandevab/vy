//! The seventh round of the rules held against themselves: the game where
//! the last one standing wins, on Staden (on Byn until Arena 19): the map
//! and its ways, waking with a knife, the weapons and gear where they
//! lie, the ring, and the end.

use crate::byn::{self, Spot};
use crate::drops::{self, Drop};
use crate::geo::{self, M, STAND, STEP};
use crate::shot;
use crate::storm::{self, Doing, Storm};
use crate::weapons::{gear, NONE};
use crate::*;

/// The maps of the game where the last one standing wins: Staden, and
/// Fjället since Arena 30 (Byn and Bruket too until Arena 19).
fn last_maps() -> Vec<(u8, &'static maps::Map)> {
    let ks: Vec<u8> = maps::for_game(mode::LAST).collect();
    assert_eq!(ks.len(), 2);
    ks.into_iter().map(|k| (k, maps::get(k))).collect()
}

/// The map of the game: Staden.
fn town() -> (u8, &'static maps::Map) {
    let k = maps::MAPS
        .iter()
        .position(|m| m.name == "Staden")
        .expect("the map Staden") as u8;
    (k, maps::get(k))
}

/// A room of the game with one person and bots filling it, the game on.
fn room(seed: u64) -> (State, usize) {
    let (k, _) = town();
    let mut s = State::new();
    s.open(seed);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: k,
                bots: 1,
                fill: true,
                takeover: true,
            }),
        )
        .unwrap();
    assert_eq!(s.map, k);
    assert!(s.alone());
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    (s, me)
}

/// The ways kept with Staden are what its ground says:
/// the places, and the ways between them, worked out again as
/// `examples/ways.rs` does.
#[test]
fn the_ways_of_the_town_are_what_its_ground_says() {
    for (k, map) in last_maps() {
        let kept = ways::of(k);
        let ground = map.ground();
        let marks = byn::free_of(map.name).unwrap().marks();
        let at: Vec<Spot> = ways::places(&ground, marks, map.hx, ways::levels(map.name)).collect();
        assert_eq!(kept.at, &at[..], "{}: the places", map.name);
        for k in 0..at.len() {
            let to: Vec<u16> = ways::ways_from(&ground, &at, k).collect();
            assert_eq!(
                kept.from(k),
                &to[..],
                "{}: the ways from place {k}",
                map.name
            );
            for &j in &to {
                assert!(kept.into(usize::from(j)).contains(&(k as u16)));
            }
        }
        assert!(ways::lengths_hold(kept));
    }
    assert!(ways::of(0).is_empty());
}

/// From every place of Staden's ways a walk leads to every other: its
/// houses, the height, the footbridge and the tower are all reached and
/// all left.
#[test]
fn every_place_of_the_town_leads_to_every_other() {
    for (k, map) in last_maps() {
        every_place_leads_to_every_other(k, map.name);
    }
}

fn every_place_leads_to_every_other(k: u8, name: &str) {
    let w = ways::of(k);
    let n = w.len();
    let start = w.nearest((0, 0), 0).unwrap();
    for step in [true, false] {
        let mut seen = vec![false; n];
        let mut todo = vec![start];
        seen[start] = true;
        while let Some(k) = todo.pop() {
            let next = if step { w.from(k) } else { w.into(k) };
            for &j in next {
                let j = usize::from(j);
                if !seen[j] {
                    seen[j] = true;
                    todo.push(j);
                }
            }
        }
        let missed: Vec<usize> = (0..n).filter(|&k| !seen[k]).collect();
        assert!(
            missed.is_empty(),
            "{name}: places a walk does not lead {}: {missed:?}",
            if step { "to" } else { "from" }
        );
    }
    // Places on every floor: the tower's lookout nine metres up (on
    // Fjället over the plateau's three and a half, Arena 30).
    let lookout = if name == "Fjället" {
        9 * M + crate::fjallet::PLATEAU * crate::byn::Z
    } else {
        9 * M
    };
    assert!(w.at.iter().any(|s| s.2 == lookout), "{name}");
}

/// The whole square root is the root rounded down, for small numbers,
/// squares and their neighbours, and numbers all the way up.
#[test]
fn isqrt_is_the_root_rounded_down() {
    let check = |n: i64| {
        let r = geo::isqrt(n);
        assert!(
            r >= 0 && i128::from(r) * i128::from(r) <= i128::from(n.max(0)),
            "{n}: {r}"
        );
        assert!(
            i128::from(r + 1) * i128::from(r + 1) > i128::from(n.max(0)),
            "{n}: {r}"
        );
    };
    for n in -3..100_000 {
        check(n);
    }
    for r in [1i64, 2, 3, 1000, 65_535, 3_037_000_499] {
        for n in [r * r - 1, r * r, r * r + 1] {
            check(n);
        }
    }
    let mut x = 88_172_645_463_325_252u64;
    for _ in 0..200_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        check((x >> (x % 63)) as i64 & i64::MAX);
    }
    check(i64::MAX);
}

/// A run asks only the solids its line can come near, and finds what
/// asking all those near its place found: on every map, for bodies on the
/// floor, on what stands there and in the air, standing and ducked,
/// going every way at every pace a figure goes.
#[test]
fn a_run_asks_few_solids_and_finds_what_asking_all_found() {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = |n: i64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % (2 * n as u64 + 1)) as i64 - n
    };
    for k in 0..maps::MAPS.len() as u8 {
        let map = maps::get(k);
        let g = map.ground();
        let mut moving = 0;
        for _ in 0..20_000 {
            let p = (
                next(i64::from(map.hx)) as i32,
                next(i64::from(map.hy)) as i32,
            );
            let up = next(10 * i64::from(M)).abs() as i32;
            let mut b = g.stand(p, up);
            if next(3) == 0 {
                b.air = true;
                b.vz = next(400) as i32;
                b.beat = 1 + next(20).unsigned_abs() as u8;
                b.z += next(i64::from(M)).abs() as i32;
            }
            b.ducked = next(4) == 0;
            let w = crate::want_of(
                next(4).unsigned_abs() as u8,
                (next(128) + 128) as u8,
                next(5) != 0,
                next(4) == 0,
                false,
                next(5) == 0,
            );
            let (a, c) = (g.run_with(&b, &w, true), g.run_with(&b, &w, false));
            assert_eq!(
                (a.s, a.vz, a.n),
                (c.s, c.vz, c.n),
                "{} {b:?} {w:?}",
                map.name
            );
            if a.s != (0, 0) {
                moving += 1;
            }
        }
        // (Lavinen, Arena 33, is mostly a mountain: three quarters of its
        // floor are rock and forest higher than the bodies are stood, and
        // fewer of them can move.)
        let least = if map.name == "Lavinen" { 4_000 } else { 5_000 };
        assert!(moving > least, "{}: {moving}", map.name);
    }
}

/// The fine index finds what the other found for every question about
/// one place: what is under a figure, whether it fits, how it walks and
/// falls a millisecond at a time and in runs; on every map, at places
/// all over it and past its edges. With the feature `fine` the maps'
/// own fine indexes are the ones made here.
#[test]
fn the_fine_index_changes_no_answer() {
    let mut x = 0xC0FF_EE00_1234_5678u64;
    let mut next = |n: i64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % (2 * n as u64 + 1)) as i64 - n
    };
    for k in 0..maps::MAPS.len() as u8 {
        let map = maps::get(k);
        // (With the index of all the solids, which a fine index made here
        // is too, barricades and all: what is gone is asked of every
        // solid, Arena 22.)
        let coarse = geo::Ground {
            fine: None,
            index: Some(map.index),
            indexes: None,
            open: 0,
            ..map.ground()
        };
        let made = geo::fine(map.solids, map.hx, map.hy);
        let fine = geo::Ground {
            fine: Some(made),
            ..coarse
        };
        #[cfg(feature = "fine")]
        {
            assert_eq!(
                format!("{:?}", map.fine),
                format!("{made:?}"),
                "{}",
                map.name
            );
        }
        for _ in 0..20_000 {
            let q = (
                next(i64::from(map.hx) + 2 * i64::from(M)) as i32,
                next(i64::from(map.hy) + 2 * i64::from(M)) as i32,
            );
            let z = next(10 * i64::from(M)).abs() as i32;
            let h = if next(1) == 0 {
                geo::STAND
            } else {
                geo::STAND * 2 / 3
            };
            assert_eq!(
                fine.support(q, z),
                coarse.support(q, z),
                "{} {q:?} {z}",
                map.name
            );
            assert_eq!(
                fine.fits(q, z, h),
                coarse.fits(q, z, h),
                "{} {q:?} {z}",
                map.name
            );
            let mut b = coarse.stand(q, z);
            assert_eq!(fine.stand(q, z), b);
            if next(3) == 0 {
                b.air = true;
                b.vz = next(400) as i32;
                b.beat = 1 + next(20).unsigned_abs() as u8;
            }
            let w = crate::want_of(
                next(4).unsigned_abs() as u8,
                (next(128) + 128) as u8,
                next(5) != 0,
                next(4) == 0,
                false,
                next(5) == 0,
            );
            let (a, c) = (fine.run(&b, &w), coarse.run(&b, &w));
            assert_eq!((a.s, a.vz, a.n), (c.s, c.vz, c.n), "{} {b:?}", map.name);
            let (mut e, mut f) = (b, b);
            for _ in 0..40 {
                fine.step(&mut e, &w);
                coarse.step(&mut f, &w);
                assert_eq!(e, f, "{} from {b:?}", map.name);
            }
        }
    }
}

/// The buckets that find how far each place is from a goal find what
/// asking every place each time found, for every goal of Staden.
#[test]
fn the_ways_to_each_goal_are_as_asking_every_place_found_them() {
    let (k, _) = town();
    let w = ways::of(k);
    for goal in 0..w.len() {
        assert_eq!(
            ways::filled(w, goal),
            ways::filled_slowly(w, goal),
            "goal {goal}"
        );
    }
}

/// A line of sight asks the solids along it through the index, and is
/// clear where asking every solid says it is: on every map, between many
/// pairs of points at the heights of feet, waists and eyes, and up to the
/// tower's lookout.
#[test]
fn a_line_of_sight_through_the_index_is_what_asking_every_solid_says() {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut next = |n: i64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % (2 * n as u64 + 1)) as i64 - n
    };
    for k in 0..maps::MAPS.len() as u8 {
        let map = maps::get(k);
        let g = map.ground();
        let (hx, hy) = (i64::from(map.hx), i64::from(map.hy));
        let (mut clear, mut not) = (0, 0);
        for _ in 0..6_000 {
            let a = (
                next(hx + 2 * i64::from(M)),
                next(hy + 2 * i64::from(M)),
                next(6 * i64::from(M)).abs(),
            );
            // Near and far: half the pairs within twelve metres.
            let b = if next(1) == 0 {
                (
                    a.0 + next(12 * i64::from(M)),
                    a.1 + next(12 * i64::from(M)),
                    next(10 * i64::from(M)).abs(),
                )
            } else {
                (next(hx), next(hy), next(10 * i64::from(M)).abs())
            };
            let by_index = shot::clear(&g, a, b);
            assert_eq!(
                by_index,
                shot::clear_by_all(&g, a, b),
                "{} {a:?} {b:?}",
                map.name
            );
            if by_index {
                clear += 1;
            } else {
                not += 1;
            }
            // Along an axis, too, where the line runs on a square's edge.
            let c = (a.0, b.1, b.2);
            assert_eq!(
                shot::clear(&g, a, c),
                shot::clear_by_all(&g, a, c),
                "{} {a:?} {c:?}",
                map.name
            );
            let e = (b.0, a.1, b.2);
            assert_eq!(
                shot::clear(&g, a, e),
                shot::clear_by_all(&g, a, e),
                "{} {a:?} {e:?}",
                map.name
            );
        }
        assert!(
            clear > 100 && not > 100,
            "{}: {clear} clear, {not} not",
            map.name
        );
    }
}

/// A shot asks the solids along its way through the index, in the order
/// of the ground's list, and crosses what asking every solid crossed: on
/// every map, for shots every way from many places, up and down.
#[test]
fn a_shot_through_the_index_crosses_what_asking_every_solid_crossed() {
    let mut x = 0x1234_5678_9ABC_DEF1u64;
    let mut next = |n: i64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % (2 * n as u64 + 1)) as i64 - n
    };
    for k in 0..maps::MAPS.len() as u8 {
        let map = maps::get(k);
        let g = map.ground();
        let mut through = 0;
        for _ in 0..4_000 {
            let o = (
                next(i64::from(map.hx)),
                next(i64::from(map.hy)),
                next(8 * i64::from(M)).abs() + i64::from(M),
            );
            let yaw = next(32_767) as u16;
            let (fx, fy) = trig::flat(yaw);
            let up = next(i64::from(trig::ONE) / 3) as i32;
            let d = (fx, fy, up);
            let reach = next(150 * i64::from(M)).abs() + i64::from(M);
            let (a, b) = (
                shot::crossings(&g, o, d, reach),
                shot::crossings_by_all(&g, o, d, reach),
            );
            assert_eq!(
                format!("{a:?}"),
                format!("{b:?}"),
                "{} {o:?} {d:?}",
                map.name
            );
            if a.n > 1 {
                through += 1;
            }
            // Along an axis too.
            let d = [(trig::ONE, 0, 0), (0, -trig::ONE, 0), (0, 0, -trig::ONE)]
                [next(1).unsigned_abs() as usize];
            let (a, b) = (
                shot::crossings(&g, o, d, reach),
                shot::crossings_by_all(&g, o, d, reach),
            );
            assert_eq!(
                format!("{a:?}"),
                format!("{b:?}"),
                "{} {o:?} {d:?}",
                map.name
            );
        }
        assert!(through > 100, "{}: {through}", map.name);
    }
}

/// A grenade in flight asks the solids of its square of the index, and
/// flies, bounces and comes to lie as asking every solid had it: on every
/// map, thrown every way from many places.
#[test]
fn a_grenade_through_the_index_flies_as_asking_every_solid_had_it() {
    let mut x = 0x0DDB_1A5E_5BAD_5EEDu64;
    let mut next = |n: i64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % (2 * n as u64 + 1)) as i64 - n
    };
    for k in 0..maps::MAPS.len() as u8 {
        let map = maps::get(k);
        let g = map.ground();
        let plain = geo::Ground { index: None, ..g };
        let mut bounced = 0;
        for _ in 0..300 {
            let p0 = (
                next(i64::from(map.hx)) as i32,
                next(i64::from(map.hy)) as i32,
                (next(6 * i64::from(M)).abs() + i64::from(M)) as i32,
            );
            let v0 = (next(1_400) as i32, next(1_400) as i32, next(900) as i32);
            let (mut p, mut v, mut q, mut w) = (p0, v0, p0, v0);
            for beat in 0..400 {
                let a = nade::step(&g, &mut p, &mut v);
                let b = nade::step(&plain, &mut q, &mut w);
                assert_eq!(
                    (a, p, v),
                    (b, q, w),
                    "{} beat {beat} from {p0:?} {v0:?}",
                    map.name
                );
                if v.2 > 0 && beat > 0 {
                    bounced += 1;
                }
                if a {
                    break;
                }
            }
        }
        assert!(bounced > 100, "{}: {bounced}", map.name);
    }
}

/// Where figures wake there is room for one, on the floor and out in the
/// open, each apart from the others; where weapons lie a figure can stand
/// and reach them, by a place of the ways near it.
#[test]
fn the_town_has_room_to_wake_and_its_weapons_can_be_reached() {
    for (k, map) in last_maps() {
        room_to_wake_and_weapons_reached(k, map);
    }
}

fn room_to_wake_and_weapons_reached(k: u8, map: &maps::Map) {
    let ground = map.ground();
    let w = ways::of(k);
    assert!(map.wake.len() >= SLOTS, "a place to wake for each");
    for (i, a) in map.wake.iter().enumerate() {
        // On the floor, or on what stands at the place's own height
        // (Staden's height, Arena 18).
        let b = ground.stand((a.0, a.1), a.2);
        assert!(
            (b.z - a.2).abs() <= STEP && ground.fits((a.0, a.1), b.z, STAND),
            "wake {i} {a:?}"
        );
        for c in &map.wake[i + 1..] {
            assert!(geo::dist2((a.0, a.1), (c.0, c.1)) > i64::from(20 * M).pow(2));
        }
    }
    assert!(map.loot.len() >= 30 && map.loot.len() <= drops::DROPS);
    for (i, c) in map.loot.iter().enumerate() {
        let (p, z) = ((c.at.0, c.at.1), c.at.2);
        let b = ground.stand(p, z);
        assert_eq!(b.z, z, "loot {i} {:?} lies on what is under it", c.at);
        // A figure stands within reach of it.
        let reach = (0..16).any(|d| {
            let a = u16::try_from(d * 4096).unwrap();
            let (dx, dy) = trig::flat(a);
            let q = (
                p.0 + dx * (M / 2) / trig::ONE,
                p.1 + dy * (M / 2) / trig::ONE,
            );
            let f = ground.stand(q, z + STEP);
            ground.fits(q, f.z, STAND)
                && drops::within(
                    q,
                    f.z,
                    &Drop {
                        p: c.at,
                        ..Drop::NONE
                    },
                )
        }) || ground.fits(p, z, STAND);
        assert!(reach, "loot {i} {:?} is out of reach", c.at);
        let near = w
            .at
            .iter()
            .any(|s| geo::dist2(p, (s.0, s.1)) < i64::from(12 * M).pow(2) && (s.2 - z).abs() < M);
        assert!(near, "loot {i} {:?} has no place of the ways near it", c.at);
    }
}

/// A game begins: every figure wakes at a place of its own with nothing
/// but its knife and full health; weapons, grenades and vests lie where
/// the map has places for them; nothing can be bought and no bot taken
/// over; the ring covers the whole map.
#[test]
fn everyone_wakes_alone_with_a_knife_and_weapons_lie_about() {
    let (s, me) = room(1);
    let (_, map) = town();
    let mut at = Vec::new();
    for (i, f) in s.fig.iter().enumerate().take(crate::SIDES) {
        assert!(f.present && f.alive, "{i}");
        assert_eq!((f.primary, f.secondary), (NONE, NONE), "{i}");
        assert_eq!(f.hand, weapons::Slot::Knife as u8);
        assert_eq!((f.hp, f.armour, f.money), (FULL, 0, 0));
        assert_eq!(f.nades, [0; nade::KINDS]);
        let p = f.pos(s.t);
        assert!(!at.contains(&p), "{i} wakes where another does");
        at.push(p);
    }
    assert_eq!(s.woke as usize, crate::SIDES);
    // (And the town's bikes, Arena 19: `tests19`.)
    let lying: Vec<&Drop> = s
        .drops
        .iter()
        .filter(|d| d.lies() && d.weapon != gear::BIKE)
        .collect();
    assert_eq!(lying.len(), map.loot.len());
    assert!(lying.iter().any(|d| drops::is_gear(d.weapon)));
    assert!(lying.iter().any(|d| !drops::is_gear(d.weapon)));
    for d in &lying {
        if !drops::is_gear(d.weapon) {
            assert_eq!(d.mag, weapons::get(d.weapon).magazine);
        }
    }
    assert!(!s.may_buy(me));
    assert_eq!(s.price(me, weapons::RIFLE), None);
    // Every figure is everyone's foe.
    for i in 0..SLOTS {
        for j in 0..SLOTS {
            assert_eq!(s.foes(i, j), i != j);
        }
    }
    let (c, r) = s.storm.ring(s.t);
    assert_eq!(c, (0, 0));
    assert!(
        i64::from(r).pow(2) > 2 * i64::from(map.hx).pow(2),
        "the ring covers the map"
    );
}

/// What lies is taken by walking to it: a weapon is carried, the knife
/// still in hand; a vest and a grenade only when the figure has none; a second
/// weapon of a slot only in exchange, as in the other games.
#[test]
fn weapons_and_gear_are_taken_where_they_lie() {
    let (mut s, me) = room(2);
    s.drops = [Drop::NONE; drops::DROPS];
    let p = s.fig[me].pos(s.t);
    let z = s.fig[me].body(s.t).z;
    let lie = |s: &mut State, k: usize, weapon: u8| {
        let w = weapons::get(weapon);
        s.drops[k] = Drop {
            id: 900 + k as u16,
            weapon,
            mag: if drops::is_gear(weapon) {
                0
            } else {
                w.magazine
            },
            spare: if drops::is_gear(weapon) { 0 } else { w.spare },
            by: NOBODY,
            t: s.t,
            p: (p.0, p.1, z),
        };
        900 + k as u16
    };
    let id = lie(&mut s, 0, weapons::RIFLE);
    assert_eq!(s.drop_for(me), Some(id));
    s.pick(me, id);
    assert_eq!(s.fig[me].primary, weapons::RIFLE);
    assert_eq!(
        s.fig[me].hand,
        weapons::Slot::Knife as u8,
        "carried, the knife still in hand"
    );
    let vest = lie(&mut s, 1, gear::VEST_HELMET);
    s.pick(me, vest);
    assert_eq!((s.fig[me].armour, s.fig[me].helmet), (100, true));
    let again = lie(&mut s, 2, gear::VEST_HELMET);
    assert_eq!(s.drop_for(me), None, "one vest is enough");
    s.pick(me, again);
    assert!(s.drops[2].lies());
    let flash = lie(&mut s, 3, gear::NADE + nade::FLASH);
    s.pick(me, flash);
    assert_eq!(s.fig[me].nades[usize::from(nade::FLASH)], 1);
    assert!(!s.drops[3].lies());
    let second = lie(&mut s, 4, gear::NADE + nade::FLASH);
    s.pick(me, second);
    assert!(s.drops[4].lies(), "one of each kind");
}

/// The ring stands and closes in its steps, about middles inside the
/// ring before, to nothing; the plan is the same from the same chance.
#[test]
fn the_ring_closes_in_steps_to_nothing() {
    let half = crate::staden::HALF * (M / 10);
    for chance in 0..40u64 {
        let p = Storm::plan(1_000, half, chance);
        assert_eq!(p, Storm::plan(1_000, half, chance));
        for k in 0..storm::PHASES {
            let room = i64::from(storm::RADIUS[k] - storm::RADIUS[k + 1]);
            assert!(
                geo::dist2(p.c[k], p.c[k + 1]) <= room * room + 4,
                "{chance}: step {k}"
            );
            let edge = half - storm::RADIUS[k + 1];
            assert!(p.c[k + 1].0.abs() <= edge.max(0) && p.c[k + 1].1.abs() <= edge.max(0));
        }
        let mut t = 1_000;
        let mut last_r = i32::MAX;
        while t < 1_000 + 400_000 {
            let (_, r) = p.ring(t);
            assert!(r <= last_r, "{chance}: the ring never widens");
            last_r = r;
            t += 997;
        }
        assert_eq!(p.doing(1_000 + 400_000), Doing::Gone);
        assert_eq!(p.ring(1_000 + 400_000).1, 0);
    }
}

/// Outside the ring a figure is harmed every beat, by the step's harm,
/// through its armour; one the ring puts out was put out by nobody.
#[test]
fn the_ring_harms_those_outside_it() {
    let (mut s, me) = room(3);
    for j in 0..SLOTS {
        s.fig[j].mind.think_at = i64::MAX;
        s.fig[j].trigger = false;
    }
    // The player out at a corner, and the ring small, about the middle.
    let corner = (crate::staden::HALF - 20) * (M / 10);
    s.place(me, (-corner + 4 * M, -corner + 4 * M), 0);
    s.fig[me].armour = 100;
    s.storm.t0 = s.t - storm::WAIT[0] - storm::CLOSE[0] - storm::WAIT[1] - 1;
    s.storm.c = [(0, 0); storm::PHASES + 1];
    let (_, r) = s.storm.ring(s.t);
    assert!(r < 60 * M);
    assert!(s.storm.outside(s.t, s.fig[me].pos(s.t)));
    let harm = s.storm.harm(s.t);
    let hp = s.fig[me].hp;
    let beat = s.storm_at;
    s.advance(beat);
    assert_eq!(s.fig[me].hp, hp - harm);
    assert_eq!(s.fig[me].armour, 100);
    // To the end.
    s.fig[me].hp = 1;
    let first = s.hap_seq;
    s.advance(s.t + storm::BEAT);
    assert!(!s.fig[me].alive);
    let out = (first..s.hap_seq)
        .map(|n| s.haps[n as usize % HAPS])
        .find(|h| h.kind == hap::OUT)
        .unwrap();
    assert_eq!((out.a, out.b, out.c), (me as u8, me as u8, weapons::STORM));
    assert_eq!(s.fig[me].kills, 0);
}

/// The last one standing wins: the round ends with it, it is counted, and
/// a new game begins after the time between matches.
#[test]
fn the_last_one_standing_wins_and_a_new_game_begins() {
    let (mut s, me) = room(4);
    let winner = (0..SLOTS).find(|&j| j != me).unwrap();
    for j in 0..SLOTS {
        if j != winner {
            s.fig[j].alive = false;
            s.fig[j].hp = 0;
        }
    }
    let first = s.hap_seq;
    s.advance(s.t + 1);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, winner as u8);
    assert_eq!(s.fig[winner].mvps, 1);
    let round = (first..s.hap_seq)
        .map(|n| s.haps[n as usize % HAPS])
        .find(|h| h.kind == hap::ROUND)
        .unwrap();
    assert_eq!(round.a, winner as u8);
    let matches = s.matches;
    s.advance(s.t + ROUND_END + 1);
    assert_eq!(s.phase, Phase::MatchEnd);
    s.advance(s.t + MATCH_END + 1);
    assert_eq!(s.matches, matches + 1);
    assert_eq!(s.phase, Phase::Freeze);
    assert!(s
        .fig
        .iter()
        .take(crate::SIDES)
        .all(|f| f.alive && f.primary == NONE));
    // One alone in a room (no bots) plays on by itself.
    let (k, _) = town();
    let mut t = State::new();
    t.open(5);
    t.join_with(
        b"Ensam",
        Some(Setup {
            mode: mode::LAST,
            map: k,
            bots: 1,
            fill: false,
            takeover: false,
        }),
    );
    t.advance(FREEZE + 5_000);
    assert_eq!(t.phase, Phase::Play);
}

/// A shot and a grenade hurt anyone where everyone is on their own, and
/// whoever helps is anyone; no bot is taken over.
#[test]
fn everyone_is_a_foe() {
    let (mut s, me) = room(6);
    let other = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == s.fig[me].team)
        .unwrap();
    s.dealt(me, other, 30);
    assert_eq!(
        s.harm[me][other], 30,
        "one of the same slot's team is a foe"
    );
    s.fig[me].alive = false;
    let seq = s.fig[me].ack.wrapping_add(1);
    s.input(
        me,
        Input::Take {
            seq,
            slot: other as u8,
        },
    );
    assert!(!s.fig[me].alive, "no bot is taken over");
}

/// Bots alone on Staden find weapons, keep in the ring and fight it out: the
/// games end with one standing within the ring's time. The same on
/// Bruket.
#[test]
fn bots_play_the_town_to_its_end() {
    for (k, seed) in last_maps()
        .into_iter()
        .flat_map(|(k, _)| (0..3u64).map(move |seed| (k, seed)))
    {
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
        let mut now = 0;
        let mut armed = 0;
        let mut seen = s.hap_seq;
        let mut end = None;
        while now < 400_000 && end.is_none() {
            now += 100;
            s.advance(now);
            if s.phase == Phase::Freeze && s.fig[a].alive {
                s.fig[a].alive = false;
                s.fig[a].hp = 0;
            }
            if now == 60_000 {
                armed = (0..SLOTS)
                    .filter(|&i| s.fig[i].primary != NONE || s.fig[i].secondary != NONE)
                    .count();
            }
            while seen != s.hap_seq {
                let h = s.haps[seen as usize % HAPS];
                seen = seen.wrapping_add(1);
                if h.kind == hap::ROUND {
                    end = Some((h.t, h.a));
                }
            }
        }
        let (t, winner) = end.unwrap_or_else(|| panic!("seed {seed}: no end"));
        assert!(usize::from(winner) < SLOTS, "seed {seed}");
        assert!(t > 60_000, "seed {seed}: over in {} s", t / 1000);
        assert!(armed >= 2, "seed {seed}: {armed} armed after a minute");
    }
}

/// The answer carries the ring's plan and how many woke.
#[test]
fn the_ring_goes_over_the_wire() {
    let (s, me) = room(7);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut buf);
    assert!(n > 0);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.storm, s.storm);
    assert_eq!(w.woke, s.woke);
    assert_eq!(w.n_drops, s.drops.iter().filter(|d| d.lies()).count());
    assert_eq!(w.setup.mode, mode::LAST);
}
