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
    for map in 0..maps::MAPS.len() as u8 {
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
    let (mut s, _att, _def) = zone_room(0);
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
    let (mut s, att, _def) = zone_room(1);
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
    let (mut s, att, _def) = zone_room(2);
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
    let (mut s, att, def) = zone_room(0);
    let attack = s.attack;
    s.put_out(att, def, weapons::PISTOL, false);
    s.advance(s.t + 2);
    assert_eq!((s.phase, s.winner), (Phase::RoundEnd, 1 - attack));
    assert_eq!(last(&s, hap::ROUND).map(|h| h.b), Some(0));
    s.advance(s.phase_end + FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.attack, 1 - attack, "the teams attack in turn");
    // The one who defended attacks now, and is put out.
    s.put_out(att, def, weapons::PISTOL, false);
    s.advance(s.t + 2);
    assert_eq!((s.phase, s.winner), (Phase::RoundEnd, s.fig[def].team));
}

/// The teams attack in turn, and the attackers begin at the first end
/// of the map and the defenders at the second, where the zones are,
/// whichever team they are; each may buy where it begins.
#[test]
fn the_teams_attack_in_turn_from_the_attackers_end() {
    let (mut s, a, b) = zone_room(1);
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
        map: 2,
        bots: 0,
        fill: true,
    };
    let mut s = State::new();
    s.open(9);
    let a = s.join_with(b"Ada", Some(zones)).unwrap();
    assert_eq!((s.setup, s.map), (zones, 2));
    assert_eq!(s.present(), SLOTS, "bots fill it");
    // A public room plays what its first player asked for, and nobody
    // in it changes that.
    {
        let mut p = State::new();
        p.open(9);
        let a = p.join_as(b"Ada", Some(zones), true).unwrap();
        assert!(p.public && p.host().is_none());
        let before = (p.setup, p.matches);
        p.input(
            a,
            Input::Setup {
                seq: 1,
                setup: Setup::DEFAULT,
            },
        );
        assert_eq!((p.setup, p.matches), before);
        // The one who comes second does not make a room public.
        let b = s.join_as(b"Bea", Some(zones), true).unwrap();
        assert!(!s.public);
        s.leave(b);
    }
    // The second one's wish is not the room's.
    let out = Setup {
        mode: mode::OUT,
        map: ANY_MAP,
        bots: 2,
        fill: false,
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
    };
    assert_eq!(
        odd.clean(),
        Setup {
            mode: mode::OUT,
            map: ANY_MAP,
            bots: 2,
            fill: true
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
    assert_eq!((s.setup, s.map), (zones, 2));
    assert_eq!(s.present(), SLOTS);
    // A set map stays when a match is over.
    s.end_match(0);
    s.advance(s.phase_end + 1);
    assert_eq!(s.map, 2);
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
    assert_eq!(s.fig[me].nades, [0, 1, 1], "one of a kind");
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
    assert_eq!(s.fig[me].nades, [0, 0, 1]);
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
        },
    );
    s.advance(t + nade::FUSE + 1);
    let c = s.clouds.iter().find(|c| c.until > s.t).copied().unwrap();
    assert_eq!(
        (c.t0, c.until),
        (t + nade::FUSE, t + nade::FUSE + nade::CLOUD_MS)
    );
    // Carried over a round by one who stands; lost by one put out.
    let mut one = s.clone();
    one.fig[me].nades = [1, 0, 0];
    one.start_round();
    assert_eq!(one.fig[me].nades, [1, 0, 0]);
    one.fig[me].alive = false;
    one.start_round();
    assert_eq!(one.fig[me].nades, [0, 0, 0]);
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
    for map in maps::MAPS.iter() {
        let ground = map.ground();
        let (mut lay, mut bounced) = (0, 0);
        for throw in 0..300 {
            // From a spot or a starting place, at eye height.
            let from = if throw % 2 == 0 {
                map.spot(dice(map.spot_count() as u64) as usize)
            } else {
                map.spawn((throw % 4 / 2) as u8, dice(5) as usize)
            };
            let d = trig::dir(dice(65_536) as u16, dice(12_000) as i16 - 3_000);
            let mut p = (from.0, from.1, shot::EYE as i32);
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
        assert!(worn >= 1 && worn <= 100);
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
    assert_eq!(hp(&s, mate), FULL, "the thrower's team");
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
    s.place(mate, (seen.0 + M, seen.1), to.wrapping_add(32_768));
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
    let (mut s, att, _def) = zone_room(1);
    let zone = s.the_map().zones[0];
    s.place(att, zone, 0);
    s.advance(s.t + 3_000);
    s.fig[att].nades = [1, 0, 1];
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
    };
    s.clouds[4] = Cloud {
        p: (1, 1, 1),
        t0: 0,
        until: s.t,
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
    assert_eq!(w.mine.nades, [1, 0, 1]);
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
        map: 1,
        bots: 2,
        fill: false,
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
    assert_eq!(wire::VERSION, 4);
}

/// Rounds of bots are fought for a while, and either side can win them:
/// with the bots as most people will have them, a round of either game
/// is seldom over within 15 seconds, on every map, and in the zone game
/// neither the attackers nor the defenders win much more than half of
/// them. The hard ones are quicker about it, as the bots once all were,
/// and the easy ones slower.
#[test]
fn rounds_of_bots_last_a_while_and_either_side_wins() {
    for map in 0..maps::MAPS.len() as u8 {
        let name = maps::MAPS[usize::from(map)].name;
        let play = |game: u8, bots: u8| {
            sim::play(
                Setup {
                    mode: game,
                    map,
                    bots,
                    fill: true,
                },
                7 + u64::from(map),
                120,
            )
        };
        let out = play(mode::OUT, 1);
        assert_eq!(out.n, 120);
        assert!(out.median() >= 18_000, "{name}: {}", out.median());
        assert!(out.under(15_000) <= 24, "{name}: {}", out.under(15_000));
        assert!(out.by_time <= 12, "{name}: they find each other");

        let zones = play(mode::ZONES, 1);
        assert_eq!(zones.n, 120);
        assert!(zones.median() >= 18_000, "{name}: {}", zones.median());
        assert!(zones.under(15_000) <= 24, "{name}: {}", zones.under(15_000));
        assert!(
            (42..=80).contains(&zones.attackers),
            "{name}: the attackers won {} of 120",
            zones.attackers
        );

        let hard = play(mode::OUT, 2);
        let easy = play(mode::OUT, 0);
        assert!(hard.median() < out.median(), "{name}");
        assert!(easy.median() >= out.median(), "{name}");
    }
}
