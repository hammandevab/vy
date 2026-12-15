//! Arena 24: a bike ridden fast into someone harms it a little, and one
//! left at speed rolls on, harms whom it runs into and lies where it
//! stops (the owner, 14 December).

use crate::geo::{self, Want, M, P, STAND};
use crate::maps::MAPS;
use crate::nade::BIKE_ROLL;
use crate::ride::{self, RAM_MOST, ROLL_MOST};
use crate::weapons::{self, gear};
use crate::{hap, mode, Input, Phase, Setup, State, FREEZE, FULL, SLOTS};

/// East, as a move's way has it (`step_of`).
const EAST: u8 = 64;

fn setup(game: u8) -> Setup {
    Setup {
        mode: game,
        map: MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8,
        bots: 1,
        fill: false,
        takeover: false,
    }
}

fn dist(a: P, b: P) -> i64 {
    let (dx, dy) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    geo::isqrt(dx * dx + dy * dy)
}

/// A place on the floor of the map of `s` from which a bike goes east
/// `ms` at its full speed with nothing in its way.
fn open_ride(s: &State, ms: i64) -> P {
    let g = s.ground();
    let w = Want {
        d: [crate::step_of(EAST, weapons::BIKE_SPEED); 2],
        duck: false,
    };
    let want = i64::from(weapons::BIKE_SPEED) * ms;
    let map = &MAPS[usize::from(s.map)];
    let mut y = -map.hy + 2 * M;
    while y < map.hy - 2 * M {
        let mut x = -map.hx + 2 * M;
        while x < map.hx - 2 * M {
            let b = g.stand((x, y), 0);
            if b.z == 0 && g.fits((x, y), 0, STAND) {
                let e = g.walk(b, &w, ms);
                if !e.air && e.z == 0 && dist(b.p, e.p) >= want * 99 / 100 {
                    return (x, y);
                }
            }
            x += 2 * M;
        }
        y += 2 * M;
    }
    panic!("no open ride of {ms} ms on {}", map.name);
}

/// A room on Kanalen of `game` with four people, the round on, all at
/// full health without a vest, and everyone well apart: the first on a
/// bike of the third paint at the west end of an open stretch of
/// fourteen metres east, the others four metres north of it and more.
/// The first, one of its team, and the two others.
fn room(game: u8) -> (State, P, usize, usize, [usize; 2]) {
    let mut s = State::new();
    s.open(2_424);
    let me = s.join_with(b"Prov", Some(setup(game))).unwrap();
    for name in [b"Bo", b"Cy", b"Di"] {
        s.join(name).unwrap();
    }
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    for f in s.fig.iter_mut() {
        f.hp = FULL;
        f.armour = 0;
        f.helmet = false;
    }
    let team = s.fig[me].team;
    let others: Vec<usize> = (0..SLOTS)
        .filter(|&j| j != me && s.fig[j].present)
        .collect();
    let mate = others
        .iter()
        .copied()
        .find(|&j| s.fig[j].team == team)
        .unwrap_or(others[0]);
    let mut foes = others.iter().copied().filter(|&j| j != mate);
    let foes = [foes.next().unwrap(), foes.next().unwrap()];
    let start = open_ride(&s, 1_750);
    s.place_on(me, start, 0, u16::from(EAST) << 8);
    s.fig[me].hand = weapons::BIKE_HAND + 3;
    assert!(s.fig[me].riding());
    for (k, &j) in others.iter().enumerate() {
        park(&mut s, j, start, k as i32);
    }
    (s, start, me, mate, foes)
}

/// Figure `j`, the `k`th of the others, off the stretch from `p`: four
/// metres north of its start and more.
fn park(s: &mut State, j: usize, p: P, k: i32) {
    s.place_on(j, (p.0, p.1 + 4 * M + 2 * M * k), 0, 0);
}

/// Figure `j` standing `ahead` east of `p`, on the floor.
fn stand_at(s: &mut State, j: usize, p: P, ahead: i32) {
    s.place_on(j, (p.0 + ahead, p.1), 0, 0);
}

/// Figure `i` rides east from now, slowly when `slowly`.
fn ride(s: &mut State, i: usize, seq: u16, slowly: bool) {
    let t = s.t;
    s.input(
        i,
        Input::Move {
            seq,
            t,
            dir: EAST,
            moving: true,
            walking: slowly,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
}

/// The hits on figure `j` the room has told of.
fn hits_on(s: &State, j: usize) -> Vec<(u8, u8)> {
    let mut v: Vec<_> = s
        .haps
        .iter()
        .filter(|h| h.kind == hap::HIT && usize::from(h.b) == j)
        .map(|h| (h.a, h.c))
        .collect();
    v.sort_unstable();
    v
}

/// The rolling bikes.
fn rolling(s: &State) -> Vec<crate::nade::Nade> {
    s.nades
        .iter()
        .filter(|n| n.kind == BIKE_ROLL)
        .copied()
        .collect()
}

/// The bikes lying.
fn bikes(s: &State) -> Vec<crate::drops::Drop> {
    s.drops
        .iter()
        .filter(|d| d.weapon == gear::BIKE)
        .copied()
        .collect()
}

/// One of the other team ridden into at a bike's full speed stops the
/// bike, as anyone in the way does, and loses `RAM_MOST` of its health,
/// once, at whatever moment of the riders' beat the two meet; one ridden
/// into slowly loses none.
#[test]
fn a_rider_at_speed_harms_one_it_runs_into_a_little() {
    for ahead in [
        4 * M,
        4 * M + M / 3,
        4 * M + 2 * M / 3,
        5 * M,
        5 * M + M / 3,
    ] {
        let (mut s, start, me, _, foes) = room(mode::OUT);
        stand_at(&mut s, foes[0], start, ahead);
        ride(&mut s, me, 1, false);
        let t0 = s.t;
        s.advance(t0 + 1_500);
        let (p, q) = (s.fig[me].pos(s.t), s.fig[foes[0]].pos(s.t));
        assert!(q.0 - p.0 < 7 * M / 10, "up against it");
        assert_eq!(s.fig[me].step(), (0, 0), "stopped there");
        assert_eq!(s.fig[foes[0]].hp, FULL - RAM_MOST, "{ahead}");
        assert_eq!(hits_on(&s, foes[0]), vec![(me as u8, RAM_MOST)]);
    }

    let (mut s, start, me, _, foes) = room(mode::OUT);
    stand_at(&mut s, foes[0], start, 3 * M);
    ride(&mut s, me, 1, true);
    let t0 = s.t;
    s.advance(t0 + 1_500);
    assert!(s.fig[me].pos(s.t).0 > start.0 + 2 * M, "up to it, slowly");
    assert_eq!(s.fig[foes[0]].hp, FULL, "riding slowly harms nobody");
    assert!(hits_on(&s, foes[0]).is_empty());
}

/// One of the rider's own team ridden into stops the bike and loses
/// nothing: those who ride together run into each other unharmed. Where
/// everyone is on their own, anyone ridden into is harmed.
#[test]
fn a_rider_harms_nobody_of_its_own_team() {
    let (mut s, start, me, mate, _) = room(mode::OUT);
    stand_at(&mut s, mate, start, 4 * M);
    ride(&mut s, me, 1, false);
    let t0 = s.t;
    s.advance(t0 + 1_200);
    assert_eq!(s.fig[me].step(), (0, 0), "stopped at it");
    assert_eq!(s.fig[mate].hp, FULL);
    assert!(hits_on(&s, mate).is_empty());

    let (mut s, start, me, other, _) = room(mode::LAST);
    stand_at(&mut s, other, start, 4 * M);
    ride(&mut s, me, 1, false);
    let t0 = s.t;
    s.advance(t0 + 1_200);
    assert_eq!(s.fig[other].hp, FULL - RAM_MOST);
}

/// Left at a bike's full speed, the bike rolls on by itself, slower and
/// slower, the rider on its feet; it harms the one of the other team it
/// runs into, and lies there, the way it rolled, of its paint.
#[test]
fn a_bike_left_at_speed_rolls_on_and_harms_whom_it_runs_into() {
    let (mut s, start, me, _, foes) = room(mode::OUT);
    stand_at(&mut s, foes[0], start, 5 * M);
    ride(&mut s, me, 1, false);
    let t0 = s.t;
    s.advance(t0 + 300);
    let left_at = s.fig[me].pos(s.t);
    s.input(me, Input::Drop { seq: 2 });
    assert!(!s.fig[me].riding(), "off the bike");
    assert!(
        bikes(&s).is_empty(),
        "the bike does not stand where it was left"
    );
    let rolls = rolling(&s);
    assert_eq!(rolls.len(), 1);
    assert_eq!(ride::paint_of(&rolls[0]), 3);
    // On, slower and slower, never back.
    let mut last = rolls[0];
    while !rolling(&s).is_empty() {
        s.advance(s.t + 20);
        if let Some(&n) = rolling(&s).first() {
            assert!(n.p.0 >= last.p.0, "on east");
            assert!(ride::speed((n.v.0, n.v.1)) < ride::speed((last.v.0, last.v.1)));
            last = n;
        }
        assert!(s.t < t0 + 5_000, "it stops");
    }
    let foe = s.fig[foes[0]].pos(s.t);
    let lying = bikes(&s);
    assert_eq!(lying.len(), 1);
    let bike = lying[0];
    assert!(
        dist((bike.p.0, bike.p.1), foe) < ride::ROLL_REACH as i64,
        "it lies at the one it ran into"
    );
    assert!(
        dist((bike.p.0, bike.p.1), left_at) > 2 * i64::from(M),
        "two metres on and more"
    );
    assert_eq!(bike.spare, 3, "its paint");
    assert!(
        bike.mag.abs_diff(EAST) <= 1,
        "the way it rolled: {}",
        bike.mag
    );
    let harm = FULL - s.fig[foes[0]].hp;
    assert!(harm > ROLL_MOST / 2 && harm < ROLL_MOST, "{harm}");
    assert_eq!(hits_on(&s, foes[0]), vec![(me as u8, harm)]);
    // The rider walked on east behind it, and it never harmed the rider.
    assert_eq!(s.fig[me].hp, FULL);
}

/// With nobody in its way it rolls about six metres on open ground and
/// lies; a bike left slowly stands where it was left, as before.
#[test]
fn a_bike_rolls_some_metres_and_one_left_slowly_stands() {
    let (mut s, _, me, _, _) = room(mode::OUT);
    ride(&mut s, me, 1, false);
    let t0 = s.t;
    s.advance(t0 + 200);
    let left_at = s.fig[me].pos(s.t);
    s.input(me, Input::Drop { seq: 2 });
    assert_eq!(rolling(&s).len(), 1);
    s.advance(s.t + 4_000);
    assert!(rolling(&s).is_empty());
    let bike = bikes(&s)[0];
    let went = dist((bike.p.0, bike.p.1), left_at);
    assert!(
        went > 5 * i64::from(M) && went < 8 * i64::from(M),
        "{} cm",
        went * 100 / i64::from(M)
    );

    let (mut s, start, me, _, _) = room(mode::OUT);
    ride(&mut s, me, 1, true);
    let t0 = s.t;
    s.advance(t0 + 300);
    let left_at = s.fig[me].pos(s.t);
    s.input(me, Input::Drop { seq: 2 });
    assert!(rolling(&s).is_empty(), "slowly, it does not roll");
    let bike = bikes(&s)[0];
    assert!(dist((bike.p.0, bike.p.1), left_at) < M as i64 / 100);
    assert!(left_at.0 > start.0);
}

/// The room keeps the same whether it is taken a tick at a time or from
/// event to event, with a rider running into one, going on when that one
/// walks out of its way, and leaving its bike to roll into another.
#[test]
fn the_engine_is_the_definition_with_bikes() {
    let (mut slow, start, me, _, foes) = room(mode::OUT);
    stand_at(&mut slow, foes[0], start, 3 * M);
    stand_at(&mut slow, foes[1], start, 9 * M);
    let mut fast = slow.clone();
    let t0 = slow.t;
    let mut t = t0;
    while t < t0 + 5_000 {
        t += 50;
        for s in [&mut slow, &mut fast] {
            if t == t0 + 50 {
                ride(s, me, 1, false);
            }
            if t == t0 + 600 {
                s.input(
                    foes[0],
                    Input::Move {
                        seq: 1,
                        t,
                        dir: 128,
                        moving: true,
                        walking: false,
                        duck: false,
                        jump: false,
                        sprint: false,
                        slide: false,
                    },
                );
            }
            if t == t0 + 1_100 {
                s.input(me, Input::Drop { seq: 2 });
            }
        }
        slow.advance_by_ticks(t);
        fast.advance(t);
        assert_eq!(slow, fast, "at {t}");
    }
    assert_eq!(slow.fig[foes[0]].hp, FULL - RAM_MOST, "ridden into");
    assert!(slow.fig[foes[1]].hp < FULL, "rolled into");
    assert!(rolling(&slow).is_empty());
}
