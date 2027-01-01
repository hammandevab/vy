//! The second round of the rules held against themselves: the zone game,
//! grenades, what a room is set up to play, and how rounds of bots go.

use crate::geo::{self, M};
use crate::nade::{self, Cloud, Nade};
use crate::shot;
use crate::weapons::gear;
use crate::*;

/// A room of the zone game on `map` with two people and no bots, the
/// round on: the attacker and the defender.
fn zone_room(map: u8) -> (State, usize, usize) {
    let mut s = State::new();
    s.open(3);
    let setup = Setup {
        mode: mode::ZONES,
        map,
        bots: 1,
        fill: false,
        takeover: true,
    };
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let b = s.join(b"Tva").unwrap();
    assert_eq!(s.setup, setup);
    assert_eq!(s.present(), 2, "no bots");
    assert_ne!(s.fig[a].team, s.fig[b].team);
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    if s.fig[a].team == s.attack {
        (s, a, b)
    } else {
        (s, b, a)
    }
}

/// Zone map `k` of the zone game's maps, round.
fn zone_map(k: u64) -> u8 {
    let n = maps::for_game(mode::ZONES).count() as u64;
    maps::for_game(mode::ZONES).nth((k % n) as usize).unwrap()
}

/// The latest happening of `kind`.
fn last(s: &State, kind: u8) -> Option<Hap> {
    (0..HAPS as u32)
        .map(|k| s.haps[s.hap_seq.wrapping_sub(k + 1) as usize % HAPS])
        .take(s.hap_seq.min(HAPS as u32) as usize)
        .find(|h| h.kind == kind)
}

/// A zone gains while attackers and no defender stand in it, stays
/// while both do, loses slowly when nobody of the attackers is there and
/// quickly when a defender stands in it alone; held for [`HOLD`] it
/// gives the attackers the round.
#[test]
fn a_zone_is_taken_by_standing_in_it_and_held_for_the_round() {
    for map in maps::for_game(mode::ZONES) {
        let (mut s, att, def) = zone_room(map);
        let m = s.the_map();
        let (zone, home) = (m.zones[1], m.spawn(0, 0));
        let far = m.spawn(1, 0);
        assert!(!m.in_zone(1, home, 0) && !m.in_zone(1, far, 0));
        let t0 = s.t;
        assert_eq!(s.zone, [0, 0]);
        s.place(att, zone, 0);
        s.advance(t0 + 2_000);
        assert!(s.zone_up[1] && !s.zone_up[0], "{}", m.name);
        assert!((1_900..=2_000).contains(&s.zone[1]), "{}", s.zone[1]);
        assert_eq!(s.zone[0], 0);
        // The defender steps in: it stays.
        s.place(def, zone, 0);
        let held = s.zone[1];
        s.advance(t0 + 4_000);
        assert_eq!(s.zone[1], held);
        assert!(!s.zone_up[1]);
        // The attacker leaves: the defender takes it back, four times
        // as fast as it would run out by itself.
        s.place(att, home, 0);
        s.advance(t0 + 4_500);
        assert!(
            (held - 1_000..=held - 800).contains(&s.zone[1]),
            "{}",
            s.zone[1]
        );
        s.place(def, far, 0);
        let left = s.zone[1];
        s.advance(t0 + 5_500);
        assert!(
            (left - 500..=left - 400).contains(&s.zone[1]),
            "{}",
            s.zone[1]
        );
        s.advance(t0 + 12_000);
        assert_eq!(s.zone[1], 0, "and never under nothing");
        // Held alone for 25 seconds, and not a beat less.
        s.place(att, zone, 0);
        let from = s.t;
        s.advance(from + i64::from(HOLD) - 200);
        assert_eq!(s.phase, Phase::Play);
        let (score, attack) = (s.score, s.attack);
        s.advance(from + i64::from(HOLD) + 200);
        assert_eq!(s.phase, Phase::RoundEnd, "{}", m.name);
        assert_eq!(s.winner, attack);
        assert_eq!(s.score[usize::from(attack)], score[usize::from(attack)] + 1);
        let h = last(&s, hap::ROUND).unwrap();
        assert_eq!((h.a, h.b), (attack, 2), "won by the zone");
        // Standing on something high over the zone is not standing in it.
        assert!(!m.in_zone(1, zone, maps::ZONE_TOP + 1));
    }
}

/// A round of the zone game ends when its time is up and the defenders
/// have it, unless a zone is being taken: then it goes on until that is
/// over, one way or the other. A team put out loses it at once.
#[test]
fn a_round_lasts_its_time_and_longer_while_a_zone_is_being_taken() {
    // Nobody goes near a zone: the defenders win when the time is up.
    let (mut s, _att, _def) = zone_room(zone_map(0));
    let end = s.phase_end;
    assert_eq!(end, FREEZE + ROUND_TIME_ZONES);
    let attack = s.attack;
    s.advance(end - 1);
    assert_eq!(s.phase, Phase::Play);
    s.advance(end + 1);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, 1 - attack);
    assert_eq!(last(&s, hap::ROUND).map(|h| h.b), Some(1), "by the time");

    // An attacker steps in ten seconds before the end: the round goes on
    // past it, and is the attackers' when the zone has been held.
    let (mut s, att, _def) = zone_room(zone_map(1));
    let (end, attack) = (s.phase_end, s.attack);
    let zone = s.the_map().zones[0];
    s.advance(end - 10_000);
    s.place(att, zone, 0);
    s.advance(end + 5_000);
    assert_eq!(s.phase, Phase::Play, "five seconds over");
    assert!(s.zone_up[0]);
    // The engine does not run every millisecond of the time over.
    assert!(s.next_event() - s.t > 1);
    s.advance(end + 16_000);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, attack);
    assert_eq!(last(&s, hap::ROUND).map(|h| h.b), Some(2));

    // And when the attacker leaves it after the time is up, it is over.
    let (mut s, att, _def) = zone_room(zone_map(2));
    let (end, attack) = (s.phase_end, s.attack);
    let (zone, home) = (s.the_map().zones[0], s.the_map().spawn(0, 1));
    s.advance(end - 10_000);
    s.place(att, zone, 0);
    s.advance(end + 3_000);
    assert_eq!(s.phase, Phase::Play);
    s.place(att, home, 0);
    s.advance(end + 3_000 + 2 * ZONE_BEAT);
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, 1 - attack);

    // Put out, a team has lost: the attackers' last one, and then the
    // defenders' last one in the round after.
    let (mut s, att, def) = zone_room(zone_map(0));
    let attack = s.attack;
    s.put_out(att, def, weapons::PISTOL, 0);
    s.advance(s.t + 2);
    assert_eq!((s.phase, s.winner), (Phase::RoundEnd, 1 - attack));
    assert_eq!(last(&s, hap::ROUND).map(|h| h.b), Some(0));
    s.advance(s.phase_end + FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.attack, 1 - attack, "the teams attack in turn");
    // The one who defended attacks now, and is put out.
    s.put_out(att, def, weapons::PISTOL, 0);
    s.advance(s.t + 2);
    assert_eq!((s.phase, s.winner), (Phase::RoundEnd, s.fig[def].team));
}

/// The teams attack in turn, and the attackers begin at the first end
/// of the map and the defenders at the second, where the zones are,
/// whichever team they are; each may buy where it begins.
#[test]
fn the_teams_attack_in_turn_from_the_attackers_end() {
    let (mut s, a, b) = zone_room(zone_map(1));
    let mut attacked = [0, 0];
    for _ in 0..6 {
        let m = s.the_map();
        let (att, def) = if s.fig[a].team == s.attack {
            (a, b)
        } else {
            (b, a)
        };
        attacked[usize::from(s.attack)] += 1;
        assert_eq!((s.side(s.attack), s.side(1 - s.attack)), (0, 1));
        let (pa, pd) = (s.fig[att].pos(s.t), s.fig[def].pos(s.t));
        assert!(pa.0 < 0 && pd.0 > 0, "{pa:?} {pd:?}");
        for z in m.zones {
            assert!(
                geo::dist2(pd, z) < geo::dist2(pa, z),
                "nearer the defenders"
            );
        }
        // Each buys where it stands.
        let mut t = s.clone();
        t.phase = Phase::Freeze;
        assert!(t.may_buy(att) && t.may_buy(def));
        // The round runs out, and the next begins.
        s.advance(s.phase_end + 1);
        assert_eq!(s.phase, Phase::RoundEnd);
        s.advance(s.phase_end + FREEZE + 1);
        if s.phase != Phase::Play {
            break;
        }
    }
    assert!(attacked[0] >= 2 && attacked[1] >= 2, "{attacked:?}");
}

/// The first person into a room says what it plays, when its page says
/// what that person wants; later only the host's word counts, and it
/// begins a new match. The host is the person who has been in the room
/// longest. A room without bots has none, and one with a set map stays
/// on it.
#[test]
fn the_first_in_and_then_the_host_say_what_the_room_plays() {
    let zones = Setup {
        mode: mode::ZONES,
        map: zone_map(1),
        bots: 0,
        fill: true,
        takeover: true,
    };
    let mut s = State::new();
    s.open(9);
    let a = s.join_with(b"Ada", Some(zones)).unwrap();
    assert_eq!((s.setup, s.map), (zones, zone_map(1)));
    assert_eq!(s.present(), crate::SIDES, "bots fill it");
    // A public room plays the game its first player asked for, as every
    // public room of that game does (each map in turn, bots at the level
    // most people take), and nobody in it changes that.
    {
        let mut p = State::new();
        p.open(9);
        let a = p.join_as(b"Ada", Some(zones), true).unwrap();
        assert!(p.public && p.host().is_none());
        let plain = Setup {
            mode: mode::ZONES,
            ..Setup::DEFAULT
        };
        assert_eq!(p.setup, plain, "not the map or the bots asked for");
        let matches = p.matches;
        p.input(
            a,
            Input::Setup {
                seq: 1,
                setup: Setup::DEFAULT,
            },
        );
        assert_eq!((p.setup, p.matches), (plain, matches));
        // One who asks for a public room of the same game comes in; one
        // who asks for one of another game does not (the server says the
        // room is full, and the page asks for the next); one who asks
        // for the room by its code, as a room of one's own, does.
        assert!(p.join_as(b"Bo", Some(plain), true).is_some());
        assert!(p.join_as(b"Cy", Some(Setup::DEFAULT), true).is_none());
        assert!(p.join_as(b"Di", None, true).is_none());
        assert!(p.join_as(b"Eli", Some(Setup::DEFAULT), false).is_some());
        assert_eq!(p.setup, plain);
        // And one who asks for a public room is not let into a room that
        // is somebody's own, whatever it plays: a room made by hand under
        // a public room's code takes nobody in who chose to play at once.
        assert!(s.join_as(b"Bea", Some(zones), true).is_none());
        assert!(!s.public);
    }
    // The second one's wish is not the room's.
    let out = Setup {
        mode: mode::OUT,
        map: ANY_MAP,
        bots: 2,
        fill: false,
        takeover: true,
    };
    let b = s.join_with(b"Bo", Some(out)).unwrap();
    assert_eq!(s.setup, zones);
    assert_eq!(s.host(), Some(a));
    let matches = s.matches;
    s.input(b, Input::Setup { seq: 1, setup: out });
    assert_eq!((s.setup, s.matches), (zones, matches), "not the host");
    // The host's is: a new match of it, and the bots are gone.
    s.advance(FREEZE + 20_000);
    s.input(a, Input::Setup { seq: 1, setup: out });
    assert_eq!(s.setup, out);
    assert_eq!(s.matches, matches + 1);
    assert_eq!((s.phase, s.round, s.score), (Phase::Freeze, 1, [0, 0]));
    assert_eq!(s.present(), 2);
    assert_eq!(last(&s, hap::SETUP).map(|h| h.a), Some(a as u8));
    // The same again is nothing new.
    s.input(a, Input::Setup { seq: 2, setup: out });
    assert_eq!(s.matches, matches + 1);
    // What is no choice is made one.
    let odd = Setup {
        mode: 9,
        map: 77,
        bots: 200,
        fill: true,
        takeover: true,
    };
    assert_eq!(
        odd.clean(),
        Setup {
            mode: mode::OUT,
            map: ANY_MAP,
            bots: 2,
            fill: true,
            takeover: true,
        }
    );
    // The host leaves: the one who came next is host.
    s.leave(a);
    assert_eq!(s.host(), Some(b));
    s.input(
        b,
        Input::Setup {
            seq: 3,
            setup: zones,
        },
    );
    assert_eq!((s.setup, s.map), (zones, zone_map(1)));
    assert_eq!(s.present(), crate::SIDES);
    // A set map stays when a match is over.
    s.end_match(0);
    s.advance(s.phase_end + 1);
    assert_eq!(s.map, zone_map(1));
    // And a map of the other game is none of the zone game's: the room
    // plays them in turn.
    let other = Setup { map: 0, ..zones };
    assert_eq!(other.clean().map, ANY_MAP);
    s.input(
        b,
        Input::Setup {
            seq: 4,
            setup: other,
        },
    );
    assert!(s.the_map().plays(mode::ZONES));
    let first = s.map;
    s.end_match(0);
    s.advance(s.phase_end + 1);
    // (The same while the zone game has one map, since Arena 19.)
    assert_eq!(s.map, maps::next_for(mode::ZONES, first));
    assert!(s.the_map().plays(mode::ZONES));
}

/// A grenade is bought where and when weapons are, one of each kind at
/// most; taken in hand with its key and thrown with the trigger, once
/// the round is on; and then the weapon is in hand again. It flies,
/// lies, and goes off 1.6 s after the throw.
#[test]
fn a_grenade_is_bought_taken_in_hand_and_thrown() {
    let mut s = State::new();
    s.open(4);
    let me = s.join(b"Prov").unwrap();
    s.without_factions();
    assert_eq!(s.phase, Phase::Freeze);
    let money = s.fig[me].money;
    let mut seq = 0;
    let mut ask = |s: &mut State, input: fn(u16) -> Input| {
        seq += 1;
        s.input(me, input(seq));
    };
    ask(&mut s, |seq| Input::Buy {
        seq,
        item: gear::NADE + nade::FLASH,
    });
    ask(&mut s, |seq| Input::Buy {
        seq,
        item: gear::NADE + nade::FLASH,
    });
    ask(&mut s, |seq| Input::Buy {
        seq,
        item: gear::NADE + nade::SMOKE,
    });
    assert_eq!(s.fig[me].nades, [0, 1, 1, 0, 0], "one of a kind");
    assert_eq!(s.fig[me].money, money - 200 - 300);
    assert_eq!(s.price(me, gear::NADE + nade::FLASH), None);
    assert_eq!(s.price(me, gear::NADE + nade::HE), Some(300));
    // In hand: not the one it has not got.
    ask(&mut s, |seq| Input::Hand { seq, slot: 3 });
    assert_eq!(s.fig[me].nade_in_hand(), None);
    ask(&mut s, |seq| Input::Hand { seq, slot: 4 });
    assert_eq!(s.fig[me].nade_in_hand(), Some(nade::FLASH));
    // Not thrown before the round is on.
    let now = s.t;
    ask(&mut s, |seq| Input::Shot {
        seq,
        t: 0,
        yaw: 16_384,
        pitch: 2_000,
        force: 0,
    });
    assert!(s.nades.iter().all(|n| n.kind == nade::FREE));
    s.advance(FREEZE + 1_000);
    assert!(s.t > now);
    let t = s.t;
    seq += 1;
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw: 16_384,
            pitch: 2_000,
            force: 0,
        },
    );
    let n = s
        .nades
        .iter()
        .find(|n| n.kind != nade::FREE)
        .copied()
        .unwrap();
    assert_eq!(
        (n.kind, n.by, n.fuse),
        (nade::FLASH, me as u8, t + nade::FUSE)
    );
    assert_eq!(s.fig[me].nades, [0, 0, 1, 0, 0]);
    assert_eq!(s.fig[me].nade_in_hand(), None, "the weapon again");
    assert_eq!(
        last(&s, hap::THROW).map(|h| (h.a, h.b)),
        Some((me as u8, nade::FLASH))
    );
    // It flies away from the thrower.
    let from = s.fig[me].pos(t);
    s.advance(t + 100);
    let n = s
        .nades
        .iter()
        .find(|n| n.kind != nade::FREE)
        .copied()
        .unwrap();
    assert!(
        geo::dist2((n.p.0, n.p.1), from) > i64::from(M).pow(2),
        "{n:?}"
    );
    assert!(n.p.2 > shot::EYE as i32, "upwards at first: {n:?}");
    s.advance(t + nade::FUSE - 1);
    assert!(s.nades.iter().any(|n| n.kind != nade::FREE));
    s.advance(t + nade::FUSE);
    assert!(s.nades.iter().all(|n| n.kind == nade::FREE), "gone off");
    let h = last(&s, hap::BANG).unwrap();
    assert_eq!((h.a, h.b, h.t), (me as u8, nade::FLASH, t + nade::FUSE));
    // A cloud is left by the other one.
    seq += 1;
    s.input(me, Input::Hand { seq, slot: 5 });
    let t = s.t + i64::from(nade::DRAW) + 30;
    s.advance(t);
    seq += 1;
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw: 16_384,
            pitch: 0,
            force: 0,
        },
    );
    // It goes off where it comes to lie, a moment after (Arena 18): its
    // cloud stands on the floor, and not in the air over it.
    s.advance(t + nade::SMOKE_LATEST + 1);
    let c = s.clouds.iter().find(|c| c.until > s.t).copied().unwrap();
    assert!(
        c.t0 > t + nade::SETTLE && c.t0 <= t + nade::SMOKE_LATEST,
        "{c:?}"
    );
    assert_eq!(c.until, c.t0 + nade::CLOUD_MS);
    assert!(c.p.2 <= nade::R + nade::CLOUD_UP + M / 20, "{c:?}");
    // Carried over a round by one who stands; lost by one put out.
    let mut one = s.clone();
    one.fig[me].nades = [1, 0, 0, 0, 0];
    one.start_round();
    assert_eq!(one.fig[me].nades, [1, 0, 0, 0, 0]);
    one.fig[me].alive = false;
    one.start_round();
    assert_eq!(one.fig[me].nades, [0, 0, 0, 0, 0]);
}

/// A grenade thrown anywhere in any map stays over the floor and within
/// the map, never ends up in a solid, and comes to lie; the same throw
/// flies the same way every time.
#[test]
fn a_grenade_bounces_off_what_it_meets_and_comes_to_lie() {
    let mut seed = 5u64;
    let mut dice = |n: u64| {
        seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(seed) % n
    };
    let mut nav = nav::Nav::new();
    for map in maps::MAPS.iter() {
        let ground = map.ground();
        nav.build(map);
        let (mut lay, mut bounced) = (0, 0);
        for throw in 0..300 {
            // From a spot or a starting place, at eye height over where a
            // figure stands there (on a quay, on the floor of the maps
            // where everyone is on their own).
            let (from, under) = if throw % 2 == 0 {
                let p = map.spot(dice(map.spot_count() as u64) as usize);
                let under = match nav.cell(p) {
                    Some(c) if !map.plays(mode::LAST) => nav.height(c),
                    _ => 0,
                };
                (p, under)
            } else {
                let p = map.spawn((throw % 4 / 2) as u8, dice(5) as usize);
                (p, ground.stand(p, map.spawn_z).z)
            };
            let d = trig::dir(dice(65_536) as u16, dice(12_000) as i16 - 3_000);
            let mut p = (from.0, from.1, under + shot::EYE as i32);
            let mut v = (
                d.0 * nade::THROW / trig::ONE,
                d.1 * nade::THROW / trig::ONE,
                d.2 * nade::THROW / trig::ONE + nade::LIFT,
            );
            let (p0, v0) = (p, v);
            let mut path = Vec::new();
            let mut lies = false;
            let mut turned = false;
            for _ in 0..(8_000 / nade::BEAT) {
                let was = v;
                lies = nade::step(&ground, &mut p, &mut v);
                path.push(p);
                turned |= (was.0 != 0 && was.0.signum() == -v.0.signum())
                    || (was.1 != 0 && was.1.signum() == -v.1.signum())
                    || v.2 > was.2;
                assert!(p.2 >= nade::R - 1, "{}: under the floor {p:?}", map.name);
                assert!(
                    p.0.abs() <= map.hx && p.1.abs() <= map.hy,
                    "{}: outside {p:?}",
                    map.name
                );
                let inside = ground.all().any(|s| {
                    p.0 > s.x0 && p.0 < s.x1 && p.1 > s.y0 && p.1 < s.y1 && p.2 > s.z0 && p.2 < s.z1
                });
                assert!(
                    !inside,
                    "{}: in a solid at {p:?} from {p0:?} {v0:?}",
                    map.name
                );
                if lies {
                    assert_eq!(v, (0, 0, 0));
                    break;
                }
            }
            lay += u32::from(lies);
            bounced += u32::from(turned);
            // The same again.
            let (mut q, mut w) = (p0, v0);
            for at in &path {
                nade::step(&ground, &mut q, &mut w);
                assert_eq!(q, *at);
            }
        }
        assert!(lay >= 295, "{}: {lay} of 300 lay within 8 s", map.name);
        assert!(bounced >= 280, "{}: {bounced} bounced", map.name);
    }
}

/// A place in the open on `map`'s first half with a wall of the map
/// between it and another place near it: the two, and a third in plain
/// sight of the first.
fn about_a_wall(s: &State) -> ((i32, i32), (i32, i32), (i32, i32)) {
    let ground = s.ground();
    let m = s.the_map();
    let eye = |p: (i32, i32)| (i64::from(p.0), i64::from(p.1), shot::EYE);
    let stands = |p: (i32, i32)| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
    let step = M / 2;
    let mut y = -m.hy + M;
    while y < m.hy - M {
        let mut x = -m.hx + M;
        while x < m.hx - 5 * M {
            let (a, hid, seen) = ((x, y), (x + 4 * M, y), (x, y + 3 * M));
            if stands(a)
                && stands(hid)
                && stands(seen)
                && !shot::clear(&ground, eye(a), eye(hid))
                && !shot::clear(&ground, (eye(a).0, eye(a).1, i64::from(M) / 4), eye(hid))
                && !shot::clear(
                    &ground,
                    (eye(a).0, eye(a).1, i64::from(M) / 4),
                    (eye(hid).0, eye(hid).1, i64::from(M)),
                )
                && shot::clear(&ground, (eye(a).0, eye(a).1, i64::from(M) / 4), eye(seen))
                && shot::clear(&ground, eye(a), eye(seen))
                // A metre further, another sees it too (since Arena 19,
                // on Kanalen; on Hamnen a metre beside it).
                && stands((seen.0, seen.1 + M))
                && shot::clear(&ground, eye(a), eye((seen.0, seen.1 + M)))
            {
                return (a, hid, seen);
            }
            x += step;
        }
        y += step;
    }
    panic!("{}: no such place", m.name);
}

/// Bot `i` makes up its mind `times` times, a tick apart, facing `yaw`
/// and standing where it stands: it looks for two of the others each
/// time.
fn thinks(s: &mut State, i: usize, yaw: u16, times: usize) {
    let p = s.fig[i].pos(s.t);
    for _ in 0..times {
        s.place(i, p, yaw);
        s.fig[i].mind.think_at = s.t + 1;
        s.advance(s.t + 1);
        s.fig[i].mind.think_at = i64::MAX;
    }
}

/// A grenade lying at `p` that goes off at the next tick.
fn lying(s: &mut State, kind: u8, by: usize, p: (i32, i32)) {
    s.nades[0] = Nade {
        kind,
        by: by as u8,
        team: s.fig[by].team,
        id: 1,
        p: (p.0, p.1, nade::R),
        v: (0, 0, 0),
        step_at: i64::MAX,
        fuse: s.t + 1,
    };
}

/// A grenade that goes off when the round is decided harms as a shot
/// then does, and the round stays the winner's. (Written for one that
/// harms nobody, so that the one who won was not put out by what was
/// thrown before and began the next round without weapons, granskning
/// 0052, fynd 9; changed when the owner wanted to fight on in the seconds
/// after a round, Arena 11, granskning 0072, fynd 4.)
#[test]
fn a_grenade_that_goes_off_after_the_round_harms_as_a_shot_does() {
    let mut s = State::new();
    s.open(8);
    let setup = Setup {
        map: 0,
        fill: false,
        ..Setup::DEFAULT
    };
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let b = s.join(b"Tva").unwrap();
    s.advance(FREEZE + 500);
    // One goes off at the feet of the one, far from the other, and the
    // round is the other's.
    let p = s.fig[b].pos(s.t);
    s.fig[b].hp = 10;
    lying(&mut s, nade::HE, a, p);
    s.advance(s.t + 2);
    assert!(!s.fig[b].alive && s.fig[a].alive);
    assert_eq!((s.phase, s.winner), (Phase::RoundEnd, s.fig[a].team));
    // Then one at the winner's own feet: it harms, and the round is
    // still the winner's.
    let p = s.fig[a].pos(s.t);
    let hp = s.fig[a].hp;
    lying(&mut s, nade::HE, a, p);
    s.advance(s.t + 2);
    assert!(s.nades.iter().all(|n| n.kind == nade::FREE), "it went off");
    assert!(!s.fig[a].alive || s.fig[a].hp < hp);
    assert_eq!((s.phase, s.winner), (Phase::RoundEnd, s.fig[a].team));
}

/// A round of the zone game goes on past its time while a zone is being
/// taken, but not for ever: two teams that take turns at the zones, so
/// that one is always being taken and none is ever held, have the round
/// ended for the defenders [`OVERTIME`] past its time (granskning 0052,
/// fynd 9).
#[test]
fn a_zone_round_ends_when_its_overtime_is_out() {
    let mut s = State::new();
    s.open(5);
    let setup = Setup {
        mode: mode::ZONES,
        map: zone_map(0),
        fill: false,
        ..Setup::DEFAULT
    };
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let b = s.join(b"Tva").unwrap();
    s.advance(FREEZE + 500);
    let (att, def) = if s.fig[a].team == s.attack {
        (a, b)
    } else {
        (b, a)
    };
    // The attacker stands in zone A; the defender stays away.
    let zone = s.the_map().zones[0];
    s.place(att, zone, 0);
    let end = s.phase_end;
    let mut t = s.t;
    while s.phase == Phase::Play && t < end + OVERTIME + 5_000 {
        t += 1_000;
        s.advance(t);
        // What the two of them would do by turns: the zone is taken all
        // the time and never held.
        if s.phase == Phase::Play {
            s.zone[0] = s.zone[0].min(2_000);
            assert!(s.fig[att].alive && s.fig[def].alive);
        }
        if t < end + OVERTIME {
            assert_eq!(s.phase, Phase::Play, "at {t}, the time out at {end}");
        }
    }
    assert_eq!(s.phase, Phase::RoundEnd);
    assert_eq!(s.winner, s.fig[def].team, "the defenders' round");
    assert!(s.t <= end + OVERTIME + 1_000, "{} past the time", s.t - end);
    // And the engine ends it at the very millisecond the definition does.
    let mut by_ticks = State::new();
    by_ticks.open(5);
    by_ticks.join_with(b"Ett", Some(setup)).unwrap();
    by_ticks.join(b"Tva").unwrap();
    let mut by_events = by_ticks.clone();
    for s in [&mut by_ticks, &mut by_events] {
        s.advance(FREEZE + 500);
        let att = (0..SLOTS).find(|&i| s.fig[i].present && s.fig[i].team == s.attack);
        s.place(att.unwrap(), zone, 0);
    }
    let until = by_ticks.phase_end + OVERTIME + 200;
    let mut t = by_ticks.t;
    while t < until {
        t += 100;
        for s in [&mut by_ticks, &mut by_events] {
            if s.phase == Phase::Play {
                s.zone[0] = s.zone[0].min(2_000);
            }
        }
        by_ticks.advance_by_ticks(t);
        by_events.advance(t);
        assert_eq!(by_ticks, by_events, "at {t}");
    }
    assert_eq!(by_ticks.phase, Phase::RoundEnd);
}

/// In a room of easy bots no bot carries a grenade: they neither buy one
/// nor throw one. (The others take one when they have money over.)
#[test]
fn easy_bots_carry_no_grenades() {
    for (level, some) in [(0u8, false), (2, true)] {
        let mut carried = false;
        for seed in [3u64, 4, 5] {
            let mut s = State::new();
            s.open(seed);
            let setup = Setup {
                bots: level,
                ..Setup::DEFAULT
            };
            let me = s.join_with(b"Prov", Some(setup)).unwrap();
            let mut t = 0;
            while t < 180_000 {
                t += 250;
                s.advance(t);
                carried |= (0..SLOTS)
                    .any(|i| i != me && s.fig[i].present && s.fig[i].nades.iter().any(|n| *n > 0));
                carried |= s.nades.iter().any(|n| n.kind != nade::FREE);
            }
        }
        assert_eq!(carried, some, "bots of level {level}");
    }
}

/// A bursting grenade harms the other team and its thrower by how near
/// they are, less through armour, and nobody behind a wall; it does not
/// harm the thrower's team. One put out by it is the thrower's, for the
/// grenade's reward; a thrower put out by his own is nobody's.
#[test]
fn a_bursting_grenade_harms_those_near_it_in_plain_sight() {
    // What it takes, by distance and armour.
    assert_eq!(nade::bursts(0, 0), (110, 0));
    assert_eq!(nade::bursts(i64::from(7 * M), 0), (0, 0));
    assert_eq!(nade::bursts(i64::from(8 * M), 100), (0, 0));
    let mut last = 111;
    for tenths in 0..70 {
        let (harm, worn) = nade::bursts(i64::from(M) * tenths / 10, 0);
        assert!(harm <= last && worn == 0, "{tenths}: {harm}");
        last = harm;
        let (through, worn) = nade::bursts(i64::from(M) * tenths / 10, 100);
        assert!(through <= harm && (harm == 0 || through < harm), "{tenths}");
        assert!((1..=100).contains(&worn));
    }
    assert!((50..=62).contains(&nade::bursts(i64::from(2 * M), 0).0));

    let mut s = State::new();
    s.open(21);
    let me = s.join(b"Prov").unwrap();
    s.advance(FREEZE + 500);
    let (a, hid, seen) = about_a_wall(&s);
    let foes: Vec<usize> = (0..SLOTS)
        .filter(|&i| s.fig[i].team != s.fig[me].team)
        .collect();
    let mate = (0..SLOTS)
        .find(|&i| i != me && s.fig[i].team == s.fig[me].team)
        .unwrap();
    // Nobody thinks or walks meanwhile.
    for f in s.fig.iter_mut() {
        f.mind.think_at = i64::MAX;
        f.armour = 0;
    }
    let far = s.the_map().spawn(1, 0);
    for i in 0..SLOTS {
        s.place(i, (far.0, far.1 + (i as i32 - 5) * M), 0);
    }
    // The grenade at `a`: a foe in sight three metres off, a foe behind
    // the wall, a mate beside the first foe, and the thrower on it.
    s.place(foes[0], seen, 0);
    s.place(foes[1], hid, 0);
    s.place(mate, (seen.0 + M / 2, seen.1), 0);
    s.place(me, a, 0);
    let money = s.fig[me].money;
    let hp = |s: &State, i: usize| s.fig[i].hp;
    lying(&mut s, nade::HE, me, a);
    s.advance(s.t + 1);
    assert!(
        (60..=80).contains(&hp(&s, foes[0])),
        "three metres: {}",
        hp(&s, foes[0])
    );
    assert_eq!(hp(&s, foes[1]), FULL, "behind the wall");
    // Friendly fire: the thrower's team takes a part of it.
    assert!(
        hp(&s, mate) < FULL && FULL - hp(&s, mate) < FULL - hp(&s, foes[0]) + 10,
        "the thrower's team: {}",
        hp(&s, mate)
    );
    // (Out of the way of the grenades that follow.)
    s.place(mate, (far.0 + 3 * M, far.1), 0);
    assert!(
        (5..=25).contains(&hp(&s, me)),
        "at his feet: {}",
        hp(&s, me)
    );
    let h = self::last(&s, hap::HIT).unwrap();
    assert_eq!(h.kind, hap::HIT);
    // Once more puts the thrower out.
    s.fig[foes[0]].hp = FULL;
    lying(&mut s, nade::HE, me, a);
    s.advance(s.t + 1);
    assert!(!s.fig[me].alive, "twice at his feet");
    assert_eq!(s.fig[me].kills, 0, "nobody's");
    assert_eq!(s.fig[me].money, money);
    assert_eq!(s.fig[me].deaths, 1);
    // Armour takes some of it, and is worn by it.
    let was = hp(&s, foes[0]);
    s.fig[foes[0]].hp = FULL;
    s.fig[foes[0]].armour = FULL;
    s.fig[me].alive = true;
    s.fig[me].hp = FULL;
    s.place(me, far, 0);
    lying(&mut s, nade::HE, me, a);
    s.advance(s.t + 1);
    assert!(hp(&s, foes[0]) > was && hp(&s, foes[0]) < FULL);
    assert!(s.fig[foes[0]].armour < FULL);
    assert_eq!(hp(&s, me), FULL, "far from it");
    // One put out by it is the thrower's.
    s.fig[foes[0]].hp = 5;
    lying(&mut s, nade::HE, me, a);
    s.advance(s.t + 1);
    assert!(!s.fig[foes[0]].alive);
    assert_eq!(s.fig[me].kills, 1);
    assert_eq!(s.fig[me].money, money + nade::REWARD);
    let h = self::last(&s, hap::OUT).unwrap();
    assert_eq!((h.a, h.b, h.c), (me as u8, foes[0] as u8, nade::AS_WEAPON));
    // One of the thrower's own team put out by it costs him the kill
    // and money.
    s.place(mate, seen, 0);
    s.fig[mate].hp = 2;
    let money = s.fig[me].money;
    lying(&mut s, nade::HE, me, a);
    s.advance(s.t + 1);
    assert!(!s.fig[mate].alive);
    assert_eq!(s.fig[me].kills, 0);
    assert_eq!(s.fig[me].money, money - crate::TEAM_KILL_COST);
}

/// A blinding grenade blinds those who see it go off, whichever team
/// they are: longer the nearer it is and the straighter they look at
/// it, and not at all behind a wall. A blinded bot sees nobody.
#[test]
fn a_blinding_grenade_blinds_those_who_see_it_go_off() {
    let eye = (0, 0, shot::EYE);
    let at = |metres: i64| (0, metres * i64::from(M), shot::EYE);
    // Yaw 0 looks along +y, at it; half a turn looks away.
    assert_eq!(nade::blinds(at(3), eye, 0, 0), nade::FLASH_MOST);
    assert_eq!(nade::blinds(at(6), eye, 0, 0), nade::FLASH_MOST);
    let away = nade::blinds(at(3), eye, 32_768, 0);
    assert!((1_000..=1_150).contains(&away), "{away}");
    let side = nade::blinds(at(3), eye, 16_384, 0);
    assert!(away < side && side < nade::FLASH_MOST, "{side}");
    let mut last = nade::FLASH_MOST;
    for metres in 6..=30 {
        let ms = nade::blinds(at(metres), eye, 0, 0);
        assert!(ms <= last, "{metres}: {ms}");
        last = ms;
    }
    assert_eq!(last, 0, "thirty metres");

    let mut s = State::new();
    s.open(22);
    let me = s.join(b"Prov").unwrap();
    s.advance(FREEZE + 500);
    let (a, hid, seen) = about_a_wall(&s);
    let foe = (0..SLOTS)
        .find(|&i| s.fig[i].team != s.fig[me].team)
        .unwrap();
    let mate = (0..SLOTS)
        .find(|&i| i != me && s.fig[i].team == s.fig[me].team)
        .unwrap();
    for f in s.fig.iter_mut() {
        f.mind.think_at = i64::MAX;
    }
    let far = s.the_map().spawn(1, 0);
    for i in 0..SLOTS {
        s.place(i, (far.0, far.1 + (i as i32 - 5) * M), 0);
    }
    // The foe looks at it from three metres, the mate has his back to
    // it, and the thrower is behind the wall.
    let to = trig::yaw_of(i64::from(a.0 - seen.0), i64::from(a.1 - seen.1));
    s.place(foe, seen, to);
    s.place(mate, (seen.0, seen.1 + M), to.wrapping_add(32_768));
    s.place(me, hid, 0);
    s.fig[foe].pitch = 0;
    s.fig[mate].pitch = 0;
    lying(&mut s, nade::FLASH, me, a);
    s.advance(s.t + 1);
    let now = s.t;
    assert!(s.fig[foe].blind - now > 3_000, "{}", s.fig[foe].blind - now);
    assert_eq!(s.fig[foe].blind_t, now);
    let back = s.fig[mate].blind - now;
    assert!(
        (800..=1_300).contains(&back),
        "his own team, looking away: {back}"
    );
    assert!(s.fig[me].blind <= now, "behind the wall");
    assert_eq!(self::last(&s, hap::BANG).map(|h| h.b), Some(nade::FLASH));
    // The blinded bot does not see the one who stands before it,
    // however many times it looks.
    s.place(me, a, 0);
    s.place(mate, far, 0);
    thinks(&mut s, foe, to, 6);
    assert_eq!(s.fig[foe].mind.foe, NOBODY);
    assert!(!s.fig[foe].trigger);
    // When it sees again, it does.
    let sees = s.fig[foe].blind;
    s.advance(sees);
    thinks(&mut s, foe, to, 6);
    assert_eq!(s.fig[foe].mind.foe, me as u8);
}

/// Smoke hides what is behind it for as long as it lasts: a way through
/// the cloud is hidden and one beside it is not, and a bot does not see
/// a figure through it.
#[test]
fn smoke_hides_what_is_behind_it_while_it_lasts() {
    let mut s = State::new();
    s.open(23);
    let me = s.join(b"Prov").unwrap();
    s.advance(FREEZE + 500);
    // (A chemist sees through smoke, Arena 23: no factions here.)
    s.faction = [crate::faction::NONE; 2];
    let (a, _hid, seen) = about_a_wall(&s);
    let foe = (0..SLOTS)
        .find(|&i| s.fig[i].team != s.fig[me].team)
        .unwrap();
    for f in s.fig.iter_mut() {
        f.mind.think_at = i64::MAX;
    }
    let far = s.the_map().spawn(1, 0);
    for i in 0..SLOTS {
        s.place(i, (far.0, far.1 + (i as i32 - 5) * M), 0);
    }
    let to = trig::yaw_of(i64::from(a.0 - seen.0), i64::from(a.1 - seen.1));
    s.place(foe, seen, to);
    s.place(me, a, 0);
    thinks(&mut s, foe, to, 6);
    let now = s.t;
    assert_eq!(s.fig[foe].mind.foe, me as u8, "in plain sight");
    s.fig[foe].mind.foe = NOBODY;
    // A cloud between them.
    let mid = ((a.0 + seen.0) / 2, (a.1 + seen.1) / 2);
    s.clouds[0] = Cloud {
        p: (mid.0, mid.1, nade::CLOUD_UP),
        t0: now,
        until: now + nade::CLOUD_MS,
        ..Cloud::NONE
    };
    let eye = |p: (i32, i32)| (i64::from(p.0), i64::from(p.1), shot::EYE);
    assert!(s.smoked(eye(a), eye(seen)));
    assert!(s.smoked(eye(seen), eye(a)));
    let beside = (mid.0 + 2 * nade::CLOUD_R, mid.1 + 2 * nade::CLOUD_R);
    assert!(!s.smoked(
        eye(beside),
        (eye(beside).0, eye(beside).1 + 1000, shot::EYE)
    ));
    assert!(!s.smoked(
        (
            eye(a).0,
            eye(a).1,
            i64::from(nade::CLOUD_UP + 2 * nade::CLOUD_R)
        ),
        (
            eye(seen).0,
            eye(seen).1,
            i64::from(nade::CLOUD_UP + 2 * nade::CLOUD_R)
        ),
    ));
    thinks(&mut s, foe, to, 6);
    assert_eq!(s.fig[foe].mind.foe, NOBODY, "through the smoke");
    // When it has blown away, it sees again.
    s.advance(now + nade::CLOUD_MS);
    assert!(!s.smoked(eye(a), eye(seen)));
    thinks(&mut s, foe, to, 6);
    assert_eq!(s.fig[foe].mind.foe, me as u8);
}

/// What is new on the wire reads back as it was written: what the room
/// plays and who its host is, the zones, the grenades in the air, the
/// clouds, and what the player carries and how long it is blinded; and
/// what a page says of a player who comes in.
#[test]
fn what_is_new_reads_back_as_it_was_written() {
    let (mut s, att, _def) = zone_room(zone_map(1));
    let zone = s.the_map().zones[0];
    s.place(att, zone, 0);
    s.advance(s.t + 3_000);
    s.fig[att].nades = [1, 0, 1, 0, 0];
    s.fig[att].blind_t = s.t - 100;
    s.fig[att].blind = s.t + 2_000;
    s.nades[3] = Nade {
        kind: nade::SMOKE,
        by: att as u8,
        team: s.fig[att].team,
        id: 77,
        p: (-1_234_567, 765_432, 99_000),
        v: (-900, 800, -2_400),
        step_at: s.t + 7,
        fuse: s.t + 900,
    };
    s.nades[5] = Nade {
        kind: nade::HE,
        id: 78,
        step_at: i64::MAX,
        fuse: s.t + 100,
        ..s.nades[3]
    };
    s.clouds[2] = Cloud {
        p: (5, -6, 7),
        t0: s.t - 50,
        until: s.t + 5_000,
        ..Cloud::NONE
    };
    s.clouds[4] = Cloud {
        p: (1, 1, 1),
        t0: 0,
        until: s.t,
        ..Cloud::NONE
    };
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, att as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.setup, s.setup);
    assert_eq!(w.host, s.host().unwrap() as u8);
    assert_eq!(w.attack, s.attack);
    assert_eq!(w.zone, s.zone);
    assert_eq!(w.zone_up, [true, false]);
    assert_eq!(w.side(s.attack), 0);
    assert_eq!(w.mine.nades, [1, 0, 1, 0, 0]);
    assert_eq!(
        (w.mine.blind_t, w.mine.blind),
        (s.fig[att].blind_t, s.fig[att].blind)
    );
    assert_eq!(w.n_nades, 2);
    for (got, want) in w.nades[..2].iter().zip([s.nades[3], s.nades[5]]) {
        assert_eq!(
            (
                got.kind,
                got.id,
                got.by,
                got.p,
                got.v,
                got.step_at,
                got.fuse
            ),
            (
                want.kind,
                want.id,
                want.by,
                want.p,
                want.v,
                want.step_at,
                want.fuse
            )
        );
    }
    assert_eq!(w.clouds[0], s.clouds[2]);
    assert_eq!(w.clouds[1], Cloud::NONE, "a cloud that is over is not sent");
    assert!(wire::read_view(&buf[..n - 1]).is_none());
    // The fullest answer there can be has room.
    s.set_up(Setup {
        fill: true,
        ..s.setup
    });
    for k in 0..HAPS as u8 {
        s.happened(hap::HIT, k, 1, 2, (3, 4, 5));
    }
    for (k, n) in s.nades.iter_mut().enumerate() {
        *n = Nade {
            kind: nade::HE,
            id: k as u16,
            fuse: i64::MAX - 1,
            ..Nade::NONE
        };
    }
    for c in s.clouds.iter_mut() {
        c.until = s.t + 1;
    }
    let full = wire::write_view(&s, att as u8, &mut buf);
    assert!(full > 1_500 && full < wire::MAX_VIEW - 500, "{full}");
    let w = wire::read_view(&buf[..full]).unwrap();
    assert_eq!((w.n_nades, w.n_haps), (nade::NADES, wire::VIEW_HAPS));

    // A question with the host's choice in it.
    let setup = Setup {
        mode: mode::ZONES,
        map: zone_map(0),
        bots: 2,
        fill: false,
        takeover: true,
    };
    let mut q = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((1, 2), &[Input::Setup { seq: 4, setup }], &mut q);
    let mut got = Vec::new();
    assert!(wire::read_ask(&q[..n], |i| got.push(i)));
    assert_eq!(got[0], Input::Setup { seq: 4, setup });
    // What a page says of the one who comes in: with a setup, and as a
    // page that knows of none says it.
    let n = wire::write_join(setup, false, "Åsa".as_bytes(), &mut q);
    assert_eq!(wire::read_join(&q[..n]), (Some(setup), "Åsa".as_bytes()));
    assert!(!wire::join_is_open(&q[..n]));
    let n = wire::write_join(setup, true, "Åsa".as_bytes(), &mut q);
    assert_eq!(wire::read_join(&q[..n]), (Some(setup), "Åsa".as_bytes()));
    assert!(wire::join_is_open(&q[..n]) && !wire::join_is_open(b"Bo"));
    assert_eq!(wire::read_join(b"Bo"), (None, &b"Bo"[..]));
    assert_eq!(wire::read_join(b""), (None, &b""[..]));
    assert_eq!(
        wire::read_join(&[wire::JOIN_SETUP, 1, 2]),
        (None, &[1u8, 1, 2][..])
    );
    // (13 since Arena 18: weapon 11 is the launcher, and grenade kind 4
    // its round; 14 with Staden, map 10, granskning 0087, fynd 6; 15
    // with the bikes; 16 with the three maps left, Arena 19; 17 with the
    // sprint, Arena 20; 18 with the slide asked for by two presses of the
    // duck, Arena 21; 19 with what breaks, Arena 22; 20 with the
    // factions, Arena 23; 21 with the mines, 22 with a bike rolling on by
    // itself, Arena 24; 23 with the factions' own weapons, Arena 25; 24
    // with the flag, Arena 26; 25 with explosive, Arena 27; 26 with
    // Fabriken, Arena 28; 27 with Djungeln, Arena 29; 28 with Fjället,
    // Arena 30; 29 with Skärgården, Arena 31; 30 with the race, Arena
    // 32; 31 with Lavinen and its skis, Arena 33; 32 with where each sits
    // by the place it came in at, Arena 34.)
    assert_eq!(wire::VERSION, 32);
}

/// Rounds of bots are fought for a while, and either side can win them:
/// with the bots as most people will have them, a round of either game
/// is seldom over within 15 seconds, on every map (a fifth of them at
/// most, counted over three matches of 120 rounds: one match alone
/// differs from the next by a third), and in the zone game neither the
/// attackers nor the defenders win much more than half of them. The hard
/// ones are quicker about it, as the bots once all were, and the easy
/// ones slower.
#[test]
fn rounds_of_bots_last_a_while_and_either_side_wins() {
    for map in 0..maps::MAPS.len() as u8 {
        let m = &maps::MAPS[usize::from(map)];
        let name = m.name;
        let play_on = |game: u8, bots: u8, seed: u64| {
            sim::play(
                Setup {
                    mode: game,
                    map,
                    bots,
                    fill: true,
                    takeover: true,
                },
                seed + u64::from(map),
                120,
            )
        };
        let play = |game: u8, bots: u8| play_on(game, bots, 7);
        // Short rounds of three matches: this one's and two more.
        let short = |game: u8, first: &sim::Rounds| {
            first.under(15_000)
                + play_on(game, 1, 107).under(15_000)
                + play_on(game, 1, 207).under(15_000)
        };
        if m.plays(mode::OUT) {
            let out = play(mode::OUT, 1);
            assert_eq!(out.n, 120);
            assert!(out.median() >= 18_000, "{name}: {}", out.median());
            let under = short(mode::OUT, &out);
            assert!(under <= 72, "{name}: {under} of 360");
            assert!(out.by_time <= 12, "{name}: they find each other");
            let hard = play(mode::OUT, 2);
            let easy = play(mode::OUT, 0);
            assert!(hard.median() < out.median(), "{name}");
            assert!(easy.median() >= out.median(), "{name}");
        }
        if m.plays(mode::ZONES) {
            let zones = play(mode::ZONES, 1);
            assert_eq!(zones.n, 120);
            assert!(zones.median() >= 18_000, "{name}: {}", zones.median());
            let under = short(mode::ZONES, &zones);
            assert!(under <= 72, "{name}: {under} of 360");
            assert!(
                (42..=80).contains(&zones.attackers),
                "{name}: the attackers won {} of 120",
                zones.attackers
            );
        }
    }
}

// ---- granskning 0052 (docs/reviews/0052-arena-2.md) -------------------------
//
// Written by the reviewer of PR 52, who did not write the rules. A test
// that is red on the branch as reviewed is ignored and names its finding.

/// Chance for the reviewer's tests: the same every run.
struct Rnd(u64);

impl Rnd {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn between(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }
}

/// Whether `p` lies in a solid of `ground`, not on its surface.
fn in_a_solid(ground: &geo::Ground<'_>, p: (i32, i32, i32)) -> bool {
    ground
        .all()
        .any(|s| p.0 > s.x0 && p.0 < s.x1 && p.1 > s.y0 && p.1 < s.y1 && p.2 > s.z0 && p.2 < s.z1)
}

/// A grenade thrown at a wall comes back from it, however near the wall
/// the thrower stands. The author's test throws from open places; here
/// the thrower stands with the face to a high wall, from touching it to
/// a step back, and throws straight at it.
#[test]
fn review_0052_a_grenade_thrown_with_the_face_to_a_wall_does_not_go_through_it() {
    let mut through = Vec::new();
    let mut throws = 0;
    for map in 0..maps::MAPS.len() as u8 {
        let mut s = State::new();
        s.open(31);
        let setup = Setup {
            fill: false,
            ..Setup::on(map)
        };
        let me = s.join_with(b"Prov", Some(setup)).unwrap();
        s.advance(FREEZE + 100);
        let ground = s.ground();
        let m = s.the_map();
        // Walls from the floor to over anyone's throw, a metre thick or
        // more, with room to stand before their side towards -x.
        let walls: Vec<geo::Solid> = ground
            .all()
            .filter(|w| w.z0 == 0 && w.z1 >= 3 * M && w.x1 - w.x0 >= M && w.y1 - w.y0 >= 2 * M)
            .collect();
        assert!(walls.len() >= 4, "{}: {} walls", m.name, walls.len());
        for w in walls.iter().take(12) {
            let y = (w.y0 + w.y1) / 2;
            // From touching the wall to 12 cm from touching it.
            for back in [
                0,
                1,
                M / 400,
                M / 200,
                M / 100,
                M / 50,
                M / 25,
                M / 16,
                M / 10,
                M / 8,
            ] {
                let p = (w.x0 - geo::FIGURE - back, y);
                if !(ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0) {
                    continue;
                }
                for pitch in [0i16, 1_500, -1_500] {
                    s.place(me, p, 16_384);
                    s.fig[me].nades = [1, 1, 1, 0, 0];
                    s.fig[me].hand = nade::SLOT + nade::SMOKE;
                    s.nades = [Nade::NONE; nade::NADES];
                    s.throw(me, 16_384, pitch, crate::nade::BOT_FORCE);
                    let n = s.nades.iter().find(|n| n.kind != nade::FREE).copied();
                    let mut n = n.expect("thrown");
                    throws += 1;
                    let mut inside = false;
                    for _ in 0..(nade::FUSE / nade::BEAT) {
                        let lies = nade::step(&ground, &mut n.p, &mut n.v);
                        inside |= in_a_solid(&ground, n.p);
                        if lies {
                            break;
                        }
                    }
                    // In the wall on its way, and where it is when it
                    // goes off: beyond the wall's far side, or not.
                    if inside {
                        through.push((m.name, back, pitch, n.p.0 > w.x1));
                    }
                }
            }
        }
    }
    assert!(throws > 100, "{throws} throws");
    let beyond = through.iter().filter(|t| t.3).count();
    let nearest = through.iter().map(|t| t.1).max().unwrap_or(0);
    assert!(
        through.is_empty(),
        "{} of {throws} throws went into the wall, {beyond} of them out on its far side; \
         from as far back as {} mm from touching it; the first: {:?}",
        through.len(),
        nearest * 1000 / M,
        through.first()
    );
}

/// A grenade thrown at a high wall from half a metre back or more comes
/// back from it: it is never in the wall or past the side it was thrown
/// at, and after it met the wall it goes the other way. (From nearer
/// than that it goes through: the test above.)
#[test]
fn review_0052_a_grenade_thrown_at_a_wall_from_a_step_back_comes_back_from_it() {
    let (mut throws, mut came_back) = (0, 0);
    for map in 0..maps::MAPS.len() as u8 {
        let mut s = State::new();
        s.open(31);
        let setup = Setup {
            fill: false,
            ..Setup::on(map)
        };
        let me = s.join_with(b"Prov", Some(setup)).unwrap();
        s.advance(FREEZE + 100);
        let ground = s.ground();
        let m = s.the_map();
        let walls: Vec<geo::Solid> = ground
            .all()
            .filter(|w| w.z0 == 0 && w.z1 >= 3 * M && w.x1 - w.x0 >= M && w.y1 - w.y0 >= 2 * M)
            .collect();
        for w in walls.iter().take(12) {
            let y = (w.y0 + w.y1) / 2;
            for back in [M / 2, M, 3 * M, 6 * M] {
                let p = (w.x0 - geo::FIGURE - back, y);
                // A place to stand with nothing between it and the wall.
                let eye = (i64::from(p.0), i64::from(p.1), shot::EYE);
                let at_wall = (i64::from(w.x0 - 1), i64::from(y), shot::EYE);
                if !(ground.fits(p, 0, geo::STAND)
                    && ground.support(p, 0) == 0
                    && shot::clear(&ground, eye, at_wall))
                {
                    continue;
                }
                for pitch in [0i16, 1_500, -800] {
                    s.place(me, p, 16_384);
                    s.fig[me].nades = [1, 1, 1, 0, 0];
                    s.fig[me].hand = nade::SLOT + nade::HE;
                    s.nades = [Nade::NONE; nade::NADES];
                    s.throw(me, 16_384, pitch, crate::nade::BOT_FORCE);
                    let n = s.nades.iter().find(|n| n.kind != nade::FREE).copied();
                    let mut n = n.expect("thrown");
                    throws += 1;
                    let (mut reached, mut turned) = (false, false);
                    for _ in 0..(nade::FUSE / nade::BEAT) {
                        let was = n.v;
                        let lies = nade::step(&ground, &mut n.p, &mut n.v);
                        assert!(
                            !in_a_solid(&ground, n.p) && n.p.0 <= w.x0,
                            "{}: from {} mm back at pitch {pitch}: at {:?}, the wall begins at {}",
                            m.name,
                            back * 1000 / M,
                            n.p,
                            w.x0
                        );
                        reached |= n.p.0 >= w.x0 - 2 * nade::R;
                        turned |= was.0 > 0 && n.v.0 < 0;
                        if lies {
                            break;
                        }
                    }
                    assert!(!reached || turned, "{}: at the wall and not back", m.name);
                    came_back += u32::from(turned);
                }
            }
        }
    }
    assert!(
        throws >= 60 && came_back >= 40,
        "{came_back} of {throws} came back"
    );
}

/// After the mending of finding 3 (the grenade begins at the eye when
/// the hand is within its own size of something): thrown from beside
/// every solid of every map, from touching it to a hand's width away,
/// towards it straight and aslant, level, up and down, no grenade is
/// ever in a solid or outside the map.
#[test]
fn review_0052_no_throw_from_beside_any_solid_ends_up_in_one() {
    let (mut throws, mut from_eye) = (0u32, 0u32);
    for map in 0..maps::MAPS.len() as u8 {
        let mut s = State::new();
        s.open(31);
        let setup = Setup {
            fill: false,
            ..Setup::on(map)
        };
        let me = s.join_with(b"Prov", Some(setup)).unwrap();
        s.advance(FREEZE + 100);
        let ground = s.ground();
        let m = s.the_map();
        let solids: Vec<geo::Solid> = ground.all().collect();
        for w in &solids {
            // Before each of its four sides, at three places along it;
            // the way that faces the side is `to`.
            let (mx, my) = ((w.x0 + w.x1) / 2, (w.y0 + w.y1) / 2);
            for (side, to) in [(0, 16_384u16), (1, 49_152), (2, 0), (3, 32_768)] {
                for along in [-1, 0, 1] {
                    for back in [0, 1, M / 50, M / 10] {
                        let off = geo::FIGURE + back;
                        let p = match side {
                            0 => (w.x0 - off, my + along * (w.y1 - w.y0) / 3),
                            1 => (w.x1 + off, my + along * (w.y1 - w.y0) / 3),
                            2 => (mx + along * (w.x1 - w.x0) / 3, w.y0 - off),
                            _ => (mx + along * (w.x1 - w.x0) / 3, w.y1 + off),
                        };
                        if !ground.fits(p, 0, geo::STAND) || ground.support(p, 0) != 0 {
                            continue;
                        }
                        for turn in [0i32, 3_600, -8_000, 12_700] {
                            for pitch in [0i16, -3_000, 7_000] {
                                let yaw = (i32::from(to) + turn) as u16;
                                s.place(me, p, yaw);
                                s.fig[me].nades = [1, 1, 1, 0, 0];
                                s.fig[me].hand = nade::SLOT + nade::FLASH;
                                s.nades = [Nade::NONE; nade::NADES];
                                s.throw(me, yaw, pitch, crate::nade::BOT_FORCE);
                                let n = s.nades.iter().find(|n| n.kind != nade::FREE).copied();
                                let mut n = n.expect("thrown");
                                throws += 1;
                                from_eye += u32::from(n.p.0 == p.0 && n.p.1 == p.1);
                                for beat in 0..(nade::FUSE / nade::BEAT) {
                                    let lies = nade::step(&ground, &mut n.p, &mut n.v);
                                    assert!(
                                        !in_a_solid(&ground, n.p)
                                            && n.p.0.abs() <= m.hx
                                            && n.p.1.abs() <= m.hy
                                            && n.p.2 >= nade::R - 1,
                                        "{}: from {p:?} ({} mm from touching), yaw {yaw}, \
                                         pitch {pitch}: at {:?} after {beat} beats",
                                        m.name,
                                        back * 1000 / M,
                                        n.p
                                    );
                                    if lies {
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!("{throws} throws, {from_eye} of them from the eye");
    assert!(throws > 100_000 && from_eye > 10_000, "{throws} {from_eye}");
}

/// The engine and the definition agree with the zone game on and
/// grenades of every kind in the air: the same inputs through `advance`
/// and through one `tick` a millisecond give the same room, field for
/// field. The author's test of this (`the_engine_and_the_definition_agree`)
/// plays the first game and its player buys and takes no grenade.
#[test]
fn review_0052_the_engine_and_the_definition_agree_with_zones_and_grenades() {
    let (mut thrown, mut clouds, mut held, mut rounds) = (0u32, 0u32, 0i32, 0u32);
    for seed in 0..6u64 {
        let setup = Setup {
            mode: if seed == 5 { mode::OUT } else { mode::ZONES },
            map: if seed == 5 { 2 } else { zone_map(seed) },
            bots: (seed % 3) as u8,
            fill: true,
            takeover: true,
        };
        let mut fast = State::new();
        fast.open(seed + 40);
        let me = fast.join_with(b"Prov", Some(setup)).unwrap();
        let mut slow = fast.clone();
        let mut dice = Rnd(seed ^ 0x52);
        let mut seq = 0u16;
        let mut now = 0i64;
        while now < 140_000 {
            now += dice.between(1, 140);
            fast.advance(now);
            slow.advance_by_ticks(now);
            assert_eq!(fast, slow, "seed {seed} at {now}");
            held = held.max(fast.zone[0]).max(fast.zone[1]);
            clouds = clouds.max(fast.clouds.iter().filter(|c| c.until > now).count() as u32);
            // Money for grenades, strength to live to throw them, and now
            // and then a place in a zone: nothing a player can do, and the
            // same in both.
            let stand = dice.below(40);
            for s in [&mut fast, &mut slow] {
                s.fig[me].money = 3_000;
                if s.fig[me].alive {
                    s.fig[me].hp = FULL;
                }
                if stand < 2 && s.fig[me].alive && s.phase == Phase::Play {
                    let z = s.the_map().zones[stand as usize];
                    s.place(me, z, 0);
                }
            }
            seq = seq.wrapping_add(1);
            let input = match dice.below(14) {
                0..=2 => Input::Move {
                    seq,
                    t: now - dice.between(0, 300),
                    dir: dice.below(256) as u8,
                    moving: dice.below(5) != 0,
                    walking: dice.below(6) == 0,
                    duck: dice.below(5) == 0,
                    jump: dice.below(3) == 0,
                    sprint: false,
                    slide: dice.below(5) == 0,
                },
                3..=6 => Input::Shot {
                    seq,
                    t: now - dice.between(0, 300),
                    yaw: dice.below(65_536) as u16,
                    pitch: dice.between(-3_000, 9_000) as i16,
                    force: 0,
                },
                7 => Input::Reload { seq },
                8..=10 => Input::Hand {
                    seq,
                    slot: dice.below(7) as u8,
                },
                _ => Input::Buy {
                    seq,
                    item: [
                        gear::NADE + nade::HE,
                        gear::NADE + nade::FLASH,
                        gear::NADE + nade::SMOKE,
                        weapons::SMG,
                        gear::VEST,
                    ][dice.below(5) as usize],
                },
            };
            fast.input(me, input);
            slow.input(me, input);
            let aim = Input::Aim {
                yaw: dice.below(65_536) as u16,
                pitch: dice.between(-2_000, 2_000) as i16,
            };
            fast.input(me, aim);
            slow.input(me, aim);
        }
        assert_eq!(fast, slow, "seed {seed} at the end");
        thrown += u32::from(fast.nade_seq);
        rounds += u32::from(fast.round) + 9 * u32::from(fast.matches - 1);
    }
    // It was that game: grenades flew, smoke lay, zones were held.
    println!("{thrown} grenades, {clouds} clouds at once, a zone held {held} ms, {rounds} rounds");
    // (69 grenades, 2 clouds at once, 10 650 ms and 36 rounds when this
    // was written; the bounds are wide so that a change to how the bots
    // play does not fail a test that is not about that.)
    assert!(thrown >= 25, "{thrown} grenades");
    assert!(clouds >= 1, "{clouds} clouds at once");
    assert!(held >= 1_000, "a zone held {held} ms");
    assert!(rounds >= 6, "{rounds} rounds");
}

/// The two teams' last ones put out by the same grenade, at the same
/// tick: nobody has won that round. (A round whose time runs out with as
/// many standing on each side is nobody's, in the same rules.)
#[test]
fn review_0052_a_round_both_teams_lose_at_once_is_nobody_s() {
    for thrower_team in 0..2u8 {
        let mut s = State::new();
        s.open(8);
        let setup = Setup {
            map: 0,
            fill: false,
            ..Setup::DEFAULT
        };
        let a = s.join_with(b"Ett", Some(setup)).unwrap();
        let b = s.join(b"Tva").unwrap();
        s.advance(FREEZE + 500);
        let (by, other) = if s.fig[a].team == thrower_team {
            (a, b)
        } else {
            (b, a)
        };
        // Both stand on the grenade, each with little left.
        let p = s.fig[by].pos(s.t);
        s.place(other, (p.0 + M / 2, p.1), 0);
        s.fig[by].hp = 10;
        s.fig[other].hp = 10;
        lying(&mut s, nade::HE, by, p);
        s.advance(s.t + 2);
        assert!(!s.fig[by].alive && !s.fig[other].alive);
        assert_eq!(s.phase, Phase::RoundEnd);
        assert_eq!(
            s.winner, NOBODY,
            "thrown by team {thrower_team}: both are out, and team {} has the round",
            s.winner
        );
    }
}

/// The zone game as its rule says it, counted here beside the room:
/// four people and no bots, two on each side, stood anywhere at any
/// moment and put out now and then, through whole matches. After every
/// stretch the room's zones, the round's end, its winner and the reason,
/// the score and every figure's money are what the rule gives:
///
/// - the zones are looked at every [`ZONE_BEAT`]: one with an attacker
///   and no defender gains a beat, one with both stays, one with nobody
///   of the attackers loses [`ZONE_DRAIN`], and [`ZONE_RETAKE`] with a
///   defender in it; never under nothing;
/// - a zone held for [`HOLD`] gives the attackers the round at that
///   beat; a side put out has lost at the next tick, and when both are
///   put out at once the round is nobody's; when the time is up the
///   defenders have it, at once or at the first look at the zones that
///   finds none being taken, and [`OVERTIME`] past the time whatever
///   the zones say;
/// - the sides attack in turn, the winners get [`WIN_MONEY`] and the
///   losers [`LOSS_MONEY`] and [`LOSS_STEP`] more for each round lost in
///   a row before, up to [`LOSS_MAX`].
#[test]
fn review_0052_the_zone_game_goes_as_its_rule_says() {
    let (mut by_zone, mut by_time, mut by_out, mut over_time, mut both) = (0, 0, 0, 0, 0);
    let (mut capped, mut nobodys) = (0, 0);
    for seed in 0..12u64 {
        let map = zone_map(seed);
        let mut s = State::new();
        s.open(seed + 5);
        let setup = Setup {
            mode: mode::ZONES,
            map,
            bots: 1,
            fill: false,
            takeover: true,
        };
        let who: Vec<usize> = [&b"Ett"[..], b"Tva", b"Tre", b"Fyra"]
            .iter()
            .enumerate()
            .map(|(k, n)| s.join_with(n, (k == 0).then_some(setup)).unwrap())
            .collect();
        assert_eq!(s.present(), 4);
        let m = s.the_map();
        let mut dice = Rnd(seed * 77 + 1);
        // The reviewer's own count of the round on.
        let mut zone = [0i32; 2];
        let mut up = [false; 2];
        let mut beat = i64::MAX;
        let mut end = i64::MAX;
        let mut streak = [0u16; 2];
        let mut attack_was = NOBODY;
        let mut round_was = (0u16, 0u8);
        let mut money: Vec<u16> = who.iter().map(|&i| s.fig[i].money).collect();
        let mut score = [0u8; 2];
        // How eager each side is for the zones this round, and whether
        // it is a round where many are put out.
        let mut keen = [3u64, 3];
        let mut rough = false;
        // A round in which the two sides take turns at the zones, so
        // that one is always being taken and none is ever held: the zone
        // the attacker of the two stands in, if it is such a round.
        let mut relay: Option<usize> = None;
        let mut now = s.t;
        // (Three matches until Arena 26; two since, each twice as long:
        // first to ten.)
        while s.matches < 3 && now < 7_200_000 {
            now += dice.between(20, 700);
            // Now and then right up to a beat or to the round's end.
            if dice.below(6) == 0 && beat != i64::MAX {
                now = beat - 1 + dice.between(0, 2);
            }
            if dice.below(9) == 0 && s.phase == Phase::Play && relay.is_none() {
                now = now.max(s.phase_end - 300 + dice.between(0, 600));
            }
            now = now.max(s.t + 1);
            let before = s.t;
            // The stretch to come, a millisecond at a time, by the rule.
            // Nobody walks and nobody shoots here: who stands where, and
            // who stands at all, is what it is now until the reviewer
            // changes it.
            let playing = s.phase == Phase::Play
                || (s.phase == Phase::Freeze && now >= s.phase_end && beat != i64::MAX);
            let mut ended: Option<(i64, u8, u8)> = None;
            if playing {
                let att = s.attack;
                let from = if s.phase == Phase::Freeze {
                    s.phase_end
                } else {
                    before + 1
                };
                let stands = |k: usize, team: u8| {
                    who.iter().any(|&i| {
                        let f = &s.fig[i];
                        let b = f.body(before);
                        f.alive && f.team == team && m.in_zone(k, b.p, b.z)
                    })
                };
                let standing =
                    |team: u8| who.iter().any(|&i| s.fig[i].alive && s.fig[i].team == team);
                for t in from..=now {
                    if t >= beat {
                        for k in 0..2 {
                            let (a, d) = (stands(k, att), stands(k, 1 - att));
                            up[k] = a && !d;
                            zone[k] = if up[k] {
                                (zone[k] + ZONE_BEAT as i32).min(HOLD)
                            } else if !a {
                                (zone[k] - if d { ZONE_RETAKE } else { ZONE_DRAIN }).max(0)
                            } else {
                                zone[k]
                            };
                        }
                        beat += ZONE_BEAT;
                    }
                    ended = if zone.iter().any(|z| *z >= HOLD) {
                        Some((t, att, 2))
                    } else if !standing(att) && !standing(1 - att) {
                        Some((t, NOBODY, 0))
                    } else if !standing(1 - att) {
                        Some((t, att, 0))
                    } else if !standing(att) {
                        Some((t, 1 - att, 0))
                    } else if t >= end && ((!up[0] && !up[1]) || t >= end + OVERTIME) {
                        Some((t, 1 - att, 1))
                    } else {
                        None
                    };
                    if ended.is_some() {
                        break;
                    }
                }
                // Not past the pause after the round: the next stretch
                // sees the next round begin.
                if let Some((t, _, _)) = ended {
                    now = now.min(t + dice.between(0, ROUND_END - 10));
                }
            }
            s.advance(now);
            // A new round: the sides have changed, and the count begins.
            if (s.matches, s.round) != round_was {
                assert!(!playing, "seed {seed}: a round began unseen");
                if s.round > 1 {
                    assert_ne!(s.attack, attack_was, "seed {seed}: the sides take turns");
                } else {
                    streak = [0; 2];
                    score = [0; 2];
                    money = who.iter().map(|_| START_MONEY).collect();
                }
                round_was = (s.matches, s.round);
                attack_was = s.attack;
                zone = [0; 2];
                up = [false; 2];
                beat = s.round_t0 + FREEZE + ZONE_BEAT;
                end = s.round_t0 + FREEZE + ROUND_TIME_ZONES;
                keen = [1 + dice.below(8), 1 + dice.below(8)];
                rough = dice.below(3) == 0;
                relay = (dice.below(6) == 0).then_some(0);
                rough &= relay.is_none();
                // The attackers stand at the first end and the defenders
                // at the second, where the zones are.
                for &i in &who {
                    let x = s.fig[i].pos(s.t).0;
                    assert_eq!(x < 0, s.fig[i].team == s.attack, "seed {seed}");
                    assert!(s.fig[i].alive);
                    assert_eq!(
                        s.fig[i].money,
                        money[who.iter().position(|&j| j == i).unwrap()]
                    );
                }
            }
            if playing {
                match ended {
                    Some((t, winner, why)) => {
                        assert_eq!(
                            s.phase,
                            Phase::RoundEnd,
                            "seed {seed} at {now}: over at {t}"
                        );
                        let h = last(&s, hap::ROUND).unwrap();
                        assert_eq!((h.t, h.a, h.b), (t, winner, why), "seed {seed} at {now}");
                        assert_eq!(s.winner, winner);
                        by_zone += u32::from(why == 2);
                        by_time += u32::from(why == 1);
                        by_out += u32::from(why == 0);
                        over_time += u32::from(t > end);
                        both += u32::from(zone[0] >= HOLD && zone[1] >= HOLD);
                        capped += u32::from(t == end + OVERTIME && (up[0] || up[1]));
                        nobodys += u32::from(winner == NOBODY);
                        // The score and the money: a round that is
                        // nobody's is lost by both.
                        if winner != NOBODY {
                            score[usize::from(winner)] += 1;
                        }
                        assert_eq!(s.score, score, "seed {seed}");
                        for (k, &i) in who.iter().enumerate() {
                            let team = s.fig[i].team;
                            let pay = if team == winner {
                                WIN_MONEY
                            } else {
                                (LOSS_MONEY + LOSS_STEP * streak[usize::from(team)]).min(LOSS_MAX)
                            };
                            money[k] = (money[k] + pay).min(MAX_MONEY);
                            assert_eq!(s.fig[i].money, money[k], "seed {seed}: figure {i}");
                        }
                        for team in 0..2u8 {
                            if team == winner {
                                streak[usize::from(team)] = 0;
                            } else {
                                streak[usize::from(team)] += 1;
                            }
                        }
                        beat = i64::MAX;
                    }
                    None => {
                        assert_eq!(s.phase, Phase::Play, "seed {seed} at {now}");
                        assert_eq!((s.zone, s.zone_up), (zone, up), "seed {seed} at {now}");
                        // Never longer than its time and what it may go
                        // on past it.
                        assert!(now < end + OVERTIME, "seed {seed}: no end");
                    }
                }
            }
            if s.phase != Phase::Play {
                continue;
            }
            // The two sides taking turns: an attacker in one zone and a
            // defender in the other, changing places before the zone
            // has been held for long.
            if let Some(k) = relay {
                let side = |i: usize| usize::from(s.fig[i].team != s.attack);
                let (a, d) = (
                    who.iter().copied().find(|&i| side(i) == 0).unwrap(),
                    who.iter().copied().find(|&i| side(i) == 1).unwrap(),
                );
                let k = if s.zone[k] >= 3_000 { 1 - k } else { k };
                relay = Some(k);
                let (pa, pd) = (s.fig[a].pos(s.t), s.fig[d].pos(s.t));
                if !m.in_zone(k, pa, 0) || !m.in_zone(1 - k, pd, 0) {
                    s.place(a, m.zones[k], 0);
                    s.place(d, m.zones[1 - k], 0);
                }
                continue;
            }
            // All at once, now and then: nobody is left on either side.
            if rough && dice.below(25) == 0 {
                for &i in &who {
                    if s.fig[i].alive {
                        s.put_out(i, i, weapons::KNIFE, 0);
                    }
                }
                continue;
            }
            // Someone is stood somewhere, or put out.
            for _ in 0..dice.below(3) {
                let i = who[dice.below(4) as usize];
                if !s.fig[i].alive {
                    continue;
                }
                let side = usize::from(s.fig[i].team != s.attack);
                let home = m.spawn(side as u8, dice.below(5) as usize);
                let place = match dice.below(10 + keen[side]) {
                    0 => None,
                    1..=3 if rough => None,
                    1..=5 => Some(home),
                    k => Some(m.zones[(k % 2) as usize]),
                };
                match place {
                    Some(p) => s.place(i, p, 0),
                    None if rough || dice.below(4) == 0 => {
                        let by = who[dice.below(4) as usize];
                        s.put_out(i, by, weapons::KNIFE, 0);
                        // What the one who did it is paid is not the
                        // round's.
                        for (k, &j) in who.iter().enumerate() {
                            money[k] = s.fig[j].money;
                        }
                    }
                    None => {}
                }
            }
        }
        assert!(s.matches >= 3, "seed {seed}: {} matches", s.matches);
    }
    println!(
        "by zone {by_zone}, by time {by_time}, by out {by_out}, over time {over_time}, both zones {both}, \
         ended {capped} at the end of their overtime, {nobodys} nobody's"
    );
    assert!(by_zone >= 20 && by_time >= 20 && by_out >= 20);
    assert!(over_time >= 5, "{over_time} rounds went on over their time");
    assert!(
        capped >= 5 && nobodys >= 5,
        "{capped} ended by the overtime, {nobodys} nobody's"
    );

    // Both zones held from the first beat by one attacker each: both are
    // full at the same beat, and it is the attackers' round, once.
    let mut s = State::new();
    s.open(77);
    let setup = Setup {
        mode: mode::ZONES,
        map: zone_map(1),
        bots: 1,
        fill: false,
        takeover: true,
    };
    let who: Vec<usize> = [&b"Ett"[..], b"Tva", b"Tre", b"Fyra"]
        .iter()
        .enumerate()
        .map(|(k, n)| s.join_with(n, (k == 0).then_some(setup)).unwrap())
        .collect();
    s.advance(FREEZE);
    assert_eq!(s.phase, Phase::Play);
    let zones = s.the_map().zones;
    let mut k = 0;
    for &i in &who {
        if s.fig[i].team == s.attack {
            s.place(i, zones[k], 0);
            k += 1;
        }
    }
    assert_eq!(k, 2);
    let (attack, score) = (s.attack, s.score);
    s.advance(FREEZE + i64::from(HOLD) - 1);
    assert_eq!(
        (s.phase, s.zone),
        (Phase::Play, [HOLD - ZONE_BEAT as i32; 2])
    );
    s.advance(FREEZE + i64::from(HOLD));
    assert_eq!(
        (s.phase, s.zone, s.winner),
        (Phase::RoundEnd, [HOLD; 2], attack)
    );
    assert_eq!(s.score[usize::from(attack)], score[usize::from(attack)] + 1);
    assert_eq!(
        s.score[usize::from(1 - attack)],
        score[usize::from(1 - attack)]
    );
}

/// Nothing a page sends gives its player a grenade it has not paid for,
/// money, or a throw without a grenade in hand, whatever it sends and
/// whenever: every kind of input with any numbers in it, through the
/// bytes of the wire and straight, in the freeze, the round, after it
/// and while out. After every input:
///
/// - the player's money is no more than before, unless a round ended or
///   the player put someone out since;
/// - it carries none or one of each grenade, and one more than before
///   only for its price, where and when buying is allowed;
/// - what is in its hand is a weapon it has, the knife, or a grenade it
///   carries;
/// - a grenade is in the air for it only if it carried that kind, held
///   it, stood, and the round was on; and it carries it no more.
#[test]
fn review_0052_no_input_gives_a_grenade_money_or_a_throw_for_nothing() {
    let (mut throws, mut bought, mut refused_throws, mut read) = (0u32, 0u32, 0u32, 0u32);
    for seed in 0..8u64 {
        let mut s = State::new();
        s.open(seed + 90);
        let setup = Setup {
            mode: if seed % 2 == 0 {
                mode::ZONES
            } else {
                mode::OUT
            },
            map: if seed % 2 == 0 {
                zone_map(seed / 2)
            } else {
                (seed % 3) as u8
            },
            bots: 0,
            fill: true,
            takeover: true,
        };
        let me = s.join_with(b"Prov", Some(setup)).unwrap();
        let mut dice = Rnd(seed + 1_000);
        let mut seq = 0u16;
        let mut now = 0i64;
        while now < 200_000 {
            now += dice.between(1, 250);
            s.advance(now);
            // Rich now and then, as after rounds won; never more grenades.
            if dice.below(50) == 0 {
                s.fig[me].money = 2_000;
            }
            let before = s.fig[me];
            let (phase, may_buy, haps, nade_seq) = (s.phase, s.may_buy(me), s.hap_seq, s.nade_seq);
            seq = seq.wrapping_add(1);
            let t = match dice.below(6) {
                0 => i64::MAX,
                1 => 0,
                2 => now + dice.between(0, 100_000),
                _ => now - dice.between(0, 600),
            };
            let any16 = dice.below(65_536) as u16;
            let input = match dice.below(16) {
                0..=1 => Input::Move {
                    seq,
                    t,
                    dir: dice.below(256) as u8,
                    moving: dice.below(2) == 0,
                    walking: dice.below(2) == 0,
                    duck: dice.below(2) == 0,
                    jump: dice.below(2) == 0,
                    sprint: false,
                    slide: dice.below(2) == 0,
                },
                2..=5 => Input::Shot {
                    seq,
                    t,
                    yaw: any16,
                    pitch: dice.below(65_536) as u16 as i16,
                    force: 0,
                },
                6 => Input::Reload { seq },
                7..=9 => Input::Hand {
                    seq,
                    slot: if dice.below(4) == 0 {
                        dice.below(256) as u8
                    } else {
                        dice.below(7) as u8
                    },
                },
                10 => Input::Scope {
                    seq,
                    on: dice.below(2) == 0,
                },
                11..=13 => Input::Buy {
                    seq,
                    item: if dice.below(3) == 0 {
                        dice.below(256) as u8
                    } else {
                        gear::NADE + dice.below(4) as u8
                    },
                },
                14 => Input::Setup {
                    seq,
                    setup: Setup {
                        mode: dice.below(256) as u8,
                        map: dice.below(256) as u8,
                        bots: dice.below(256) as u8,
                        fill: true,
                        takeover: true,
                    },
                },
                _ => Input::Aim {
                    yaw: any16,
                    pitch: dice.below(65_536) as u16 as i16,
                },
            };
            // Half of them through the bytes a page sends, and now and
            // then bytes that are no question at all.
            if dice.below(2) == 0 {
                let mut q = [0u8; wire::MAX_ASK];
                let mut n = wire::write_ask((any16, 0), &[input], &mut q);
                if dice.below(8) == 0 {
                    for _ in 0..3 {
                        q[dice.below(n as u64) as usize] = dice.below(256) as u8;
                    }
                    q[0] = wire::VERSION;
                    n = dice.below(n as u64 + 1) as usize;
                }
                read += u32::from(wire::read_ask(&q[..n], |i| s.input(me, i)));
            } else {
                s.input(me, input);
            }
            // A setup that came through made a new match: nothing to
            // hold it against.
            if s.matches != 1 + u16::from(s.round == 0) && s.round_t0 == s.t {
                continue;
            }
            let f = s.fig[me];
            let out_by_me = (haps..s.hap_seq).any(|k| {
                let h = s.haps[k as usize % HAPS];
                h.kind == hap::OUT && usize::from(h.a) == me
            });
            assert!(
                f.money <= before.money || out_by_me,
                "seed {seed} at {now}: {} to {} by {input:?}",
                before.money,
                f.money
            );
            let mut paid = 0;
            // (What the team's faction buys and pays, Arena 25: a
            // chemist two napalm, each grenade at half.)
            let fac = s.faction_of(me);
            for k in 0..nade::KINDS {
                assert!(
                    f.nades[k] <= faction::nades_bought(fac, k),
                    "seed {seed}: {:?}",
                    f.nades
                );
                if f.nades[k] > before.nades[k] {
                    assert!(may_buy && before.alive, "seed {seed} at {now}: {input:?}");
                    paid += faction::nade_price(fac, k);
                    bought += 1;
                }
            }
            if paid > 0 {
                assert_eq!(f.money, before.money - paid, "seed {seed} at {now}");
            }
            match f.hand {
                0 => assert_ne!(f.primary, weapons::NONE),
                1 => assert_ne!(f.secondary, weapons::NONE),
                2 => {}
                h if (3..3 + nade::KINDS as u8).contains(&h) => {
                    assert!(f.nades[usize::from(h - 3)] >= 1, "seed {seed}: in hand")
                }
                // A rider's bike in a race (Arena 32).
                h if s.race() && weapons::rides(h) => assert!(crate::race::rides(me)),
                h => panic!("seed {seed} at {now}: {h} in hand by {input:?}"),
            }
            if s.nade_seq != nade_seq {
                // One throw: of what it held, while it stood in a round or
                // in the seconds after it (Arena 11).
                assert_eq!(s.nade_seq, nade_seq.wrapping_add(1));
                let kind = before.nade_in_hand().expect("a grenade in hand");
                let k = usize::from(kind);
                assert!(before.nades[k] >= 1);
                assert_eq!(f.nades[k], before.nades[k] - 1);
                assert!(
                    before.alive && matches!(phase, Phase::Play | Phase::RoundEnd),
                    "seed {seed}: {phase:?}"
                );
                assert!(
                    now >= before.ready - RATE_SLACK,
                    "seed {seed}: thrown as it was taken"
                );
                assert_eq!(f.nade_in_hand(), None);
                throws += 1;
            } else if matches!(input, Input::Shot { .. }) && before.nade_in_hand().is_some() {
                refused_throws += 1;
                assert_eq!(f.nades, before.nades);
            }
        }
    }
    println!(
        "{throws} throws, {refused_throws} refused, {bought} bought, {read} questions read whole"
    );
    assert!(
        throws >= 30 && refused_throws >= 30 && bought >= 60,
        "{throws} {refused_throws} {bought}"
    );
}

/// The tables of grenades and of clouds have an end, and nothing goes
/// wrong at it: a throw the table of grenades has no place for is not
/// made, and the thrower keeps the grenade in hand; a cloud more than
/// the table holds takes the place of the one that has least time left.
#[test]
fn review_0052_more_grenades_and_clouds_than_the_tables_hold() {
    let mut s = State::new();
    s.open(12);
    let me = s.join(b"Prov").unwrap();
    s.advance(FREEZE + 100);
    for f in s.fig.iter_mut() {
        f.mind.think_at = i64::MAX;
    }
    // Everyone in the room throws at once, again and again.
    let mut made = 0;
    for round in 0..3u8 {
        for i in 0..crate::SIDES {
            s.fig[i].nades = [1, 1, 1, 0, 0];
            s.fig[i].hand = nade::SLOT + (round + i as u8) % 3;
            let seq = s.nade_seq;
            s.throw(i, (i as u16) * 6_000, 3_000, crate::nade::BOT_FORCE);
            if s.nade_seq != seq {
                made += 1;
                assert!(s.fig[i].nade_in_hand().is_none());
            } else {
                // Not made: still in hand, still carried.
                assert_eq!(s.fig[i].nade_in_hand(), Some((round + i as u8) % 3));
                assert_eq!(s.fig[i].nades, [1, 1, 1, 0, 0]);
            }
        }
    }
    assert_eq!(made, nade::NADES, "the table is full");
    assert!(s.nades.iter().all(|n| n.kind != nade::FREE));
    // The player's own, through the wire of inputs, is not made either
    // and is not lost.
    s.fig[me].nades = [1, 0, 0, 0, 0];
    s.fig[me].hand = nade::SLOT;
    s.fig[me].ready = s.t;
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq: 1,
            t,
            yaw: 0,
            pitch: 0,
            force: 0,
        },
    );
    assert_eq!(
        (s.fig[me].nades, s.fig[me].nade_in_hand()),
        ([1, 0, 0, 0, 0], Some(0))
    );
    // They all go off, and the table is free again; the answer had room
    // for all of it.
    let mut buf = [0u8; wire::MAX_VIEW];
    assert!(wire::write_view(&s, me as u8, &mut buf) > 0);
    s.advance(s.t + nade::SMOKE_LATEST + 1);
    assert!(s.nades.iter().all(|n| n.kind == nade::FREE));
    // Clouds: more than the table holds, a second apart.
    s.clouds = [Cloud::NONE; nade::CLOUDS];
    let p = s.fig[me].pos(s.t);
    let mut untils = Vec::new();
    for k in 0..nade::CLOUDS as i32 + 3 {
        s.fig[me].alive = true;
        lying(&mut s, nade::SMOKE, me, (p.0 + k * M, p.1));
        s.advance(s.t + 1_000);
        untils.push(s.t - 1_000 + 1 + nade::CLOUD_MS);
        let live: Vec<i64> = s
            .clouds
            .iter()
            .map(|c| c.until)
            .filter(|u| *u > s.t)
            .collect();
        assert_eq!(live.len(), untils.len().min(nade::CLOUDS));
        // The latest ones are the ones there are.
        for u in untils.iter().rev().take(nade::CLOUDS) {
            assert!(live.contains(u), "{live:?} lacks {u}");
        }
    }
    assert!(wire::write_view(&s, me as u8, &mut buf) > 0);
    // A new round begins without the last one's smoke and grenades.
    lying(&mut s, nade::HE, me, p);
    s.nades[0].fuse = i64::MAX - 1;
    assert!(s.clouds.iter().any(|c| c.until > s.t));
    s.start_round();
    assert!(s.clouds.iter().all(|c| c.until <= s.t), "{:?}", s.clouds);
    assert!(s.nades.iter().all(|n| n.kind == nade::FREE));
}

/// Whatever bytes come, the readers do not panic: an answer cut short
/// anywhere is no answer, and one with bytes changed is an answer or
/// none; the same for what a page says of one who comes in.
#[test]
fn review_0052_the_readers_take_any_bytes() {
    let mut dice = Rnd(4);
    let mut whole = 0u32;
    for seed in 0..4u64 {
        let mut s = State::new();
        s.open(seed);
        let setup = Setup {
            mode: mode::ZONES,
            ..Setup::DEFAULT
        };
        let me = s.join_with("Åsa-Örjan Ö".as_bytes(), Some(setup)).unwrap();
        s.advance(FREEZE + 20_000 + 9_000 * seed as i64);
        for (k, n) in s.nades.iter_mut().enumerate().take(3 * seed as usize) {
            *n = Nade {
                kind: (k % 3) as u8,
                id: k as u16,
                p: (i32::MIN + k as i32, i32::MAX, -5),
                v: (-32_768, 32_767, 1),
                step_at: s.t + 3,
                fuse: s.t + 900,
                ..Nade::NONE
            };
        }
        for c in s.clouds.iter_mut().take(2 * seed as usize) {
            c.until = s.t + 5_000;
        }
        let mut buf = [0u8; wire::MAX_VIEW];
        let n = wire::write_view(&s, me as u8, &mut buf);
        assert!(n > 0);
        let world = wire::read_view(&buf[..n]).expect("its own answer");
        assert_eq!(world.n_nades, 3 * seed as usize);
        // Cut short anywhere: none.
        for cut in 0..n {
            assert!(
                wire::read_view(&buf[..cut]).is_none(),
                "cut at {cut} of {n}"
            );
        }
        // With more after it: none.
        let mut long = buf[..n].to_vec();
        long.push(0);
        assert!(wire::read_view(&long).is_none());
        // Bytes changed: an answer or none, and no panic.
        for _ in 0..4_000 {
            let mut b = buf[..n].to_vec();
            for _ in 0..1 + dice.below(4) {
                let at = dice.below(n as u64) as usize;
                b[at] = dice.below(256) as u8;
            }
            whole += u32::from(wire::read_view(&b).is_some());
        }
    }
    assert!(whole > 1_000, "{whole} changed answers were read");
    // What a page says of one who comes in.
    for _ in 0..20_000 {
        let n = dice.below(40) as usize;
        let said: Vec<u8> = (0..n).map(|_| dice.below(256) as u8).collect();
        let (setup, name) = wire::read_join(&said);
        assert!(name.len() <= said.len());
        if let Some(setup) = setup {
            assert_eq!(setup, setup.clean());
        }
        let mut clean = [0u8; NAME];
        let len = wire::clean_name(name, &mut clean);
        assert!(core::str::from_utf8(&clean[..len]).is_ok());
        let _ = wire::join_is_open(&said);
        // And a room takes it.
        if n.is_multiple_of(7) {
            let mut s = State::new();
            s.open(1);
            let i = s.join_as(name, setup, wire::join_is_open(&said)).unwrap();
            assert!(s.fig[i].present && !s.fig[i].bot);
            assert_eq!(s.setup, s.setup.clean());
        }
    }
}

/// How long a bot of `level` with `weapon` takes to put out a player who
/// stands still in plain sight `metres` off, without armour, from the
/// moment it first looks that way: the middle one of sixty tries, in ms.
fn bot_puts_out_a_standing_player(level: u8, weapon: u8, metres: i32) -> i64 {
    let mut times = Vec::new();
    for seed in 0..60u64 {
        let mut s = State::new();
        s.open(seed * 13 + 2);
        let setup = Setup {
            map: 0,
            bots: level,
            ..Setup::DEFAULT
        };
        let me = s.join_with(b"Prov", Some(setup)).unwrap();
        s.advance(FREEZE + 500);
        let ground = s.ground();
        let m = s.the_map();
        let eye = |p: (i32, i32)| (i64::from(p.0), i64::from(p.1), shot::EYE);
        // A place that far from the player's start with nothing between.
        let a = m.spawn(0, 0);
        let b = (0..64u16)
            .map(|k| {
                let (fx, fy) = trig::flat(k * 1_024);
                (
                    a.0 + (i64::from(fx) * i64::from(metres * M) / i64::from(trig::ONE)) as i32,
                    a.1 + (i64::from(fy) * i64::from(metres * M) / i64::from(trig::ONE)) as i32,
                )
            })
            .find(|&p| {
                ground.fits(p, 0, geo::STAND)
                    && ground.support(p, 0) == 0
                    && shot::clear(&ground, eye(a), eye(p))
                    && shot::clear(&ground, (eye(a).0, eye(a).1, i64::from(M)), eye(p))
            })
            .expect("a place in sight");
        let bot = (0..SLOTS)
            .find(|&i| s.fig[i].team != s.fig[me].team)
            .unwrap();
        let far = m.spawn(1, 0);
        for i in 0..SLOTS {
            s.fig[i].mind.think_at = i64::MAX;
            if i != me && i != bot {
                s.place(i, (far.0, far.1 + (i as i32 - 5) * M), 0);
            }
        }
        s.place(me, a, 0);
        s.fig[me].hp = FULL;
        s.fig[me].armour = 0;
        let to = trig::yaw_of(i64::from(a.0 - b.0), i64::from(a.1 - b.1));
        s.place(bot, b, to);
        if weapon != weapons::PISTOL {
            s.fig[bot].money = 16_000;
            s.fig[bot].primary = weapon;
            s.fig[bot].mag[0] = weapons::get(weapon).magazine;
            s.fig[bot].spare[0] = weapons::get(weapon).spare;
            s.fig[bot].hand = 0;
        }
        s.fig[bot].mind.skill = 1 + (seed % 3) as u8;
        s.fig[bot].mind.foe = NOBODY;
        s.fig[bot].mind.think_at = s.t + 1;
        let from = s.t;
        while s.fig[me].alive && s.t < from + 30_000 {
            s.advance(s.t + 20);
        }
        times.push(s.t - from);
    }
    times.sort_unstable();
    times[times.len() / 2]
}

/// The three levels of the bots are three: the easy ones take longer to
/// put out a player who stands still than those most people will meet,
/// and those longer than the hard ones, which are what the bots all were
/// before. How much longer is printed (`--nocapture`), for the owner.
#[test]
fn review_0052_the_levels_of_the_bots_are_three_and_the_default_is_weaker() {
    for weapon in [weapons::PISTOL, weapons::SMG, weapons::RIFLE] {
        for metres in [6, 12] {
            let [easy, normal, hard] =
                [0, 1, 2].map(|level| bot_puts_out_a_standing_player(level, weapon, metres));
            println!(
                "{} at {metres} m: easy {easy} ms, as most people {normal} ms, hard {hard} ms",
                weapons::get(weapon).name
            );
            assert!(easy > normal && normal > hard, "{easy} {normal} {hard}");
        }
    }
}

/// Easy bots carry no grenades however long the match is. With the rule
/// that keeps them from buying taken away, the first grenade is bought
/// three and a half to six minutes into a match: that is when the better
/// of them have the money over. Three minutes, as
/// `easy_bots_carry_no_grenades` plays, pass with or without the rule.
/// Here three rooms are played for five minutes each, and the test sees
/// to it that some bot was both good enough and rich enough to buy.
#[test]
fn review_0052_easy_bots_carry_no_grenades_however_long_the_match() {
    for seed in [3u64, 4, 6] {
        let mut s = State::new();
        s.open(seed);
        let setup = Setup {
            bots: 0,
            ..Setup::DEFAULT
        };
        let me = s.join_with(b"Prov", Some(setup)).unwrap();
        let (mut t, mut could) = (0, false);
        while t < 300_000 {
            t += 250;
            s.advance(t);
            for i in (0..SLOTS).filter(|i| *i != me && s.fig[*i].present) {
                could |= s.fig[i].mind.skill >= 2 && s.fig[i].money >= 1_500;
                assert!(
                    s.fig[i].nades.iter().all(|n| *n == 0),
                    "seed {seed}: the bot in place {i} carries a grenade at {t} ms"
                );
            }
            assert!(
                s.nades.iter().all(|n| n.kind == nade::FREE),
                "seed {seed}: a grenade in the air at {t} ms"
            );
        }
        assert!(could, "seed {seed}: no bot could have bought one");
    }
}

/// A room that comes to the flag's game opens on the archipelago, and one that
/// comes to the last one standing on the mountain; then they go round all the
/// maps of the game.
#[test]
fn the_games_open_on_the_maps_in_the_new_dress() {
    use crate::maps::{next_for, opens_on, MAPS, SEA_THEME, SNOW_THEME};
    let dressed = [
        (crate::mode::FLAG, SEA_THEME),
        (crate::mode::LAST, SNOW_THEME),
    ];
    for game in [crate::mode::OUT, crate::mode::ZONES] {
        assert_eq!(opens_on(game, 0), next_for(game, 0));
    }
    for (game, theme) in dressed {
        for k in 0..MAPS.len() as u8 {
            let first = opens_on(game, k);
            assert_eq!(MAPS[usize::from(first)].theme, theme, "from {k}");
        }
        // So does the room itself, whatever map it was opened on; the next
        // match is on the next map, and one the host has chosen is the one.
        for seed in 0..20 {
            let mut s = State::new();
            s.open(seed);
            s.setup.mode = game;
            s.setup.map = ANY_MAP;
            s.pick_map();
            assert_eq!(s.the_map().theme, theme, "seed {seed}");
            let next = next_for(game, s.map);
            assert_ne!(next, s.map, "the game has more than one map");
            s.setup.map = next;
            s.pick_map();
            assert_eq!(s.map, next);
        }
    }
}
