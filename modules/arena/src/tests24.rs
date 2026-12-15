//! The owner's list of 14 December: the eye follows whoever put the
//! player out, and the ears ring after a blast near by or a hard fight.

use crate::client::{Client, DEAF_MS, KILLER_MS, LOUD_SHOTS};
use crate::sound::cue;
use arena_rules::geo::M;
use arena_rules::maps::MAPS;
use arena_rules::{hap, mode, nade, wire, Hap, Phase, Setup, State, FREEZE, HAPS, SLOTS};

/// A room on Kanalen with the player, one of its team and two of the
/// other, and its answers to a page.
struct Room {
    room: State,
    slot: usize,
}

impl Room {
    fn new() -> Room {
        let mut room = State::new();
        room.open(24);
        let kanalen = MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8;
        let slot = room
            .join_with(
                b"Prov",
                Some(Setup {
                    mode: mode::OUT,
                    map: kanalen,
                    bots: 1,
                    fill: false,
                    takeover: false,
                }),
            )
            .unwrap();
        for name in [b"Bo", b"Cy", b"Di"] {
            room.join(name).unwrap();
        }
        Room { room, slot }
    }

    fn trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let at = now - 5_000 + 20;
        self.room.advance(at.max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 40;
        assert!(c.answer(&view[..m], now, back));
        back
    }

    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = 10_000;
        now = self.trip(c, now);
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.trip(c, now);
        }
        now
    }

    /// A happening in the room now, as the room would have it.
    fn happen(&mut self, kind: u8, a: u8, b: u8, c: u8, at: (i32, i32, i32)) {
        let k = self.room.hap_seq as usize % HAPS;
        self.room.haps[k] = Hap {
            t: self.room.t,
            kind,
            a,
            b,
            c,
            at,
        };
        self.room.hap_seq += 1;
    }
}

#[test]
fn the_eye_follows_whoever_put_the_player_out_for_a_while() {
    let mut net = Room::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    let team = net.room.fig[me].team;
    let foe = (0..SLOTS)
        .find(|&j| net.room.fig[j].present && net.room.fig[j].team != team)
        .unwrap();
    let mate = (0..SLOTS)
        .find(|&j| j != me && net.room.fig[j].present && net.room.fig[j].team == team)
        .unwrap();
    net.room.fig[me].alive = false;
    net.room.fig[me].hp = 0;
    net.happen(
        hap::OUT,
        foe as u8,
        me as u8,
        arena_rules::weapons::PISTOL,
        (0, 0, 0),
    );
    now = net.trip(&mut c, now + 50);
    assert_eq!(c.followed(), Some(foe), "the one who put it out");
    // A while on, its own team.
    let until = now + KILLER_MS + 200;
    while now < until {
        now = net.trip(&mut c, now + 100);
    }
    assert_eq!(c.followed(), Some(mate), "then its own team");
    // Chosen sooner, the player's choice holds.
    net.happen(
        hap::OUT,
        foe as u8,
        me as u8,
        arena_rules::weapons::PISTOL,
        (0, 0, 0),
    );
    now = net.trip(&mut c, now + 50);
    assert_eq!(c.followed(), Some(foe));
    c.follow_next(false);
    net.trip(&mut c, now + 50);
    assert_eq!(c.followed(), Some(mate), "the player chose");
}

#[test]
fn a_blast_near_by_rings_the_ears_and_one_far_off_does_not() {
    let mut net = Room::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    let p = net.room.fig[me].pos(net.room.t);
    let z = net.room.fig[me].body(net.room.t).z;
    // Thirty metres off: nothing.
    net.happen(hap::BANG, me as u8, nade::HE, 0, (p.0 + 30 * M, p.1, z));
    c.cues.clear();
    now = net.trip(&mut c, now + 50);
    assert_eq!(c.deafness(now), 0.0);
    assert!(c.cues.iter().all(|q| q.kind != cue::DEAF));
    // Two metres off: it rings, and dies away.
    net.happen(hap::BANG, me as u8, nade::HE, 0, (p.0 + 2 * M, p.1, z));
    now = net.trip(&mut c, now + 50);
    assert!(c.deafness(now) > 0.6, "{}", c.deafness(now));
    assert!(c.cues.iter().any(|q| q.kind == cue::DEAF && q.at.is_none()));
    assert_eq!(c.deafness(now + DEAF_MS + 100), 0.0, "over");
}

#[test]
fn a_hard_fight_about_the_player_rings_its_ears_a_little() {
    let mut net = Room::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    // One of the other team fires at it from 3 m: the player's own shots
    // do not count (granskning 0097, fynd 5).
    let other = (0..SLOTS)
        .find(|&j| net.room.fig[j].present && net.room.fig[j].team != net.room.fig[me].team)
        .unwrap();
    let p = net.room.fig[me].pos(net.room.t);
    net.room.place(other, (p.0 + 3 * M, p.1), 49_152);
    for _ in 0..LOUD_SHOTS {
        net.happen(
            hap::SHOT,
            other as u8,
            me as u8,
            arena_rules::weapons::RIFLE,
            (p.0, p.1, M),
        );
        now = net.trip(&mut c, now + 100);
    }
    let d = c.deafness(now);
    assert!(d > 0.2 && d < 0.5, "{d}");
}

/// No two faces of a map's solids are drawn in one place, the same way:
/// two faces in one plane flicker as the view moves, as the edges of
/// Staden's floors in its houses' outer walls did (the owner, 14
/// December). On every map, every face along x and y of every look, as
/// the page builds them, laid on a grid of 20 cm in its plane: no square
/// is covered twice by faces that look the same way.
#[test]
fn no_two_faces_are_drawn_in_one_place() {
    use crate::models::{self, Grid, Lay};
    use arena_rules::maps::look;
    use std::collections::HashMap;
    for map in MAPS.iter() {
        let grid = Grid::of(map.solids, map.props);
        // (axis, sign, plane in mm) to the squares covered, by (u, v).
        type Squares = HashMap<(i32, i32), u32>;
        let mut planes: HashMap<(usize, i32, i32), Squares> = HashMap::new();
        let mut doubled = 0u32;
        let mut first = None;
        for l in 0..look::LOOKS as u8 {
            let w = models::look_weights(map.solids, map.props, &grid, l);
            for part in 0..models::LOOK_PARTS as u8 {
                let ms = models::solids_by(
                    map.solids,
                    map.props,
                    &grid,
                    &w,
                    l,
                    part,
                    Lay::World { tile: 2.0 },
                    map.hx,
                    map.hy,
                    crate::three::sun_of(map.theme),
                );
                for m in ms.iter() {
                    for t in m.indices.chunks(3) {
                        let n = m.normals[usize::from(t[0])];
                        // Faces along the page's x (0) and z (the rules' y).
                        let axis = if n[0].abs() > 0.99 {
                            0
                        } else if n[2].abs() > 0.99 {
                            2
                        } else {
                            continue;
                        };
                        let sign = if n[axis] > 0.0 { 1 } else { -1 };
                        let p: [[f32; 3]; 3] =
                            core::array::from_fn(|c| m.positions[usize::from(t[c])]);
                        let plane = (p[0][axis] * 1000.0).round() as i32;
                        let other = 2 - axis;
                        let uv = |q: &[f32; 3]| (q[other], q[1]);
                        let (a, b, c) = (uv(&p[0]), uv(&p[1]), uv(&p[2]));
                        let cell = 0.2f32;
                        let lo = (a.0.min(b.0).min(c.0), a.1.min(b.1).min(c.1));
                        let hi = (a.0.max(b.0).max(c.0), a.1.max(b.1).max(c.1));
                        let squares = planes.entry((axis, sign, plane)).or_default();
                        let (i0, i1) = ((lo.0 / cell).floor() as i32, (hi.0 / cell).ceil() as i32);
                        let (j0, j1) = ((lo.1 / cell).floor() as i32, (hi.1 / cell).ceil() as i32);
                        let side = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
                            (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
                        };
                        for i in i0..i1 {
                            for j in j0..j1 {
                                // A point of the square off its middle, on no
                                // edge the faces are cut along.
                                let q = ((i as f32 + 0.437) * cell, (j as f32 + 0.613) * cell);
                                let (d0, d1, d2) = (side(a, b, q), side(b, c, q), side(c, a, q));
                                let inside = (d0 > 0.0 && d1 > 0.0 && d2 > 0.0)
                                    || (d0 < 0.0 && d1 < 0.0 && d2 < 0.0);
                                if inside {
                                    let k = squares.entry((i, j)).or_insert(0);
                                    *k += 1;
                                    if *k == 2 {
                                        doubled += 1;
                                        first.get_or_insert((axis, sign, plane, q));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let covered: usize = planes.values().map(|q| q.len()).sum();
        std::println!("{}: {} squares covered", map.name, covered);
        assert!(covered > 10_000, "{}: {covered}", map.name);
        assert_eq!(
            doubled, 0,
            "{}: {doubled} squares twice, the first {first:?}",
            map.name
        );
    }
}

/// A bike a rider lets go falls over onto its side in half a second and
/// lies there; one the map laid stands on its stand; one that lay there
/// when the page first heard of the room lies already (the owner, 14
/// December).
#[test]
fn a_bike_let_go_falls_over_and_one_laid_by_the_map_stands() {
    use crate::client::BIKE_FALL_MS;
    use arena_rules::drops::Drop;
    let mut c = Client::new();
    let bike = |id: u16, by: u8| Drop {
        id,
        weapon: arena_rules::weapons::gear::BIKE,
        by,
        ..Drop::NONE
    };
    let laid = bike(1, arena_rules::NOBODY);
    let early = bike(2, 3);
    let late = bike(3, 4);
    c.fell = vec![(1, 1_000), (2, i64::MIN / 2), (3, 5_000)];
    assert!(
        (c.bike_lean(&laid, 9_000) - 0.1).abs() < 1e-6,
        "on its stand"
    );
    assert!(c.bike_lean(&early, 5_000) > 1.3, "already over");
    let at = |ms: i64| c.bike_lean(&late, 5_000 + ms);
    assert!((at(0) - 0.1).abs() < 1e-6, "upright as it is let go");
    assert!(at(BIKE_FALL_MS / 2) < at(BIKE_FALL_MS * 3 / 4), "falling");
    assert!(at(BIKE_FALL_MS / 2) < 0.6, "slowly at first");
    assert!(at(BIKE_FALL_MS + 2_000) > 1.4, "over on its side");
}

/// A team of a faction wears its faction's agents (Arena 24): the two of
/// the faction in turn by their places, the other team the other
/// faction's; and where everyone is on their own, the six as before.
#[test]
fn a_team_of_a_faction_wears_the_faction_s_agents() {
    use crate::figures::{self, TO_A_FACTION, TO_A_SIDE};
    let mut r = Room::new();
    let mut c = Client::new();
    r.playing(&mut c);
    let factions = c.world.faction;
    assert_ne!(factions[0], factions[1], "{factions:?}");
    let mut worn = [alloc::vec::Vec::new(), alloc::vec::Vec::new()];
    for i in 0..SLOTS {
        if !c.world.fig[i].present {
            continue;
        }
        let team = usize::from(c.world.fig[i].team().min(1));
        let a = crate::three::agent(&c, i);
        let first = 2 * TO_A_SIDE + usize::from(factions[team]) * TO_A_FACTION;
        assert!(
            (first..first + TO_A_FACTION).contains(&a),
            "figure {i} of team {team}: agent {a}"
        );
        assert_eq!(figures::first_of(a), first);
        worn[team].push(a);
    }
    assert!(worn.iter().all(|w| !w.is_empty()), "{worn:?}");
    // Where everyone is on their own, the player of the blue side and
    // the others of the red, as before the factions.
    c.world.setup.mode = mode::LAST;
    for i in 0..SLOTS {
        let a = crate::three::agent(&c, i);
        assert!(a < 2 * TO_A_SIDE, "{a}");
        assert_eq!(
            a < TO_A_SIDE,
            i == usize::from(c.you),
            "figure {i}: agent {a}"
        );
    }
}

/// Mines (Arena 24): the act takes one in hand, a pull of the trigger
/// lays it at once, and the room's answer has it where the player faces
/// with one fewer carried; after the last, the weapon is in hand again.
/// The page draws its own mines, and the other team's page is told of
/// none.
#[test]
fn a_mine_is_laid_with_a_pull_and_known_to_the_team() {
    use arena_rules::nade::{MINE, MINES_BOUGHT, MINE_AGAIN};
    let mut r = Room::new();
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let me = r.slot;
    r.room.fig[me].nades[usize::from(MINE)] = MINES_BOUGHT;
    now = r.trip(&mut c, now + 50);
    assert_eq!(c.mines_carried(), MINES_BOUGHT);
    // Taken in hand once; the next is in hand by itself after each
    // (granskning 0100, fynd 8).
    c.take(now, arena_rules::weapons::nade::SLOT + MINE);
    for laid in 1..=usize::from(MINES_BOUGHT) {
        // (In hand once the room has said so, a round trip later.)
        now = r.trip(&mut c, now + 700);
        now = r.trip(&mut c, now + 700);
        assert_eq!(c.nade_in_hand(), Some(MINE), "mine {laid} in hand");
        c.trigger(true);
        assert!(c.fire(now), "mine {laid} laid");
        c.trigger(false);
        now = r.trip(&mut c, now + 50);
        now = r.trip(&mut c, now + MINE_AGAIN);
        assert_eq!(c.world.n_mines, laid);
        assert_eq!(c.mines_carried(), MINES_BOUGHT - laid as u8);
    }
    assert_eq!(c.nade_in_hand(), None, "the weapon again");
    // The other team's answer tells of none.
    let other = (0..SLOTS)
        .find(|&j| r.room.fig[j].present && r.room.fig[j].team != r.room.fig[me].team)
        .unwrap();
    let mut view = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&r.room, other as u8, &mut view);
    assert_eq!(wire::read_view(&view[..n]).unwrap().n_mines, 0);
}

/// A bike left rolling (Arena 24): between the room's words the page
/// takes it on as the room does on open floor, and draws it there, of its
/// paint; where it stops the room lays it, and the page lets it fall.
#[test]
fn a_rolling_bike_is_taken_on_between_the_rooms_words() {
    use arena_rules::geo::STAND;
    use arena_rules::nade::{Nade, BEAT, BIKE_ROLL};
    use arena_rules::weapons::{self, gear};
    let mut r = Room::new();
    let mut c = Client::new();
    let mut now = r.playing(&mut c);
    let me = r.slot;
    // Somewhere with eight metres of open floor east.
    let g = r.room.ground();
    let map = &MAPS[usize::from(r.room.map)];
    let open = |x: i32, y: i32| {
        (0..=32).all(|k| {
            let p = (x + k * M / 4, y);
            g.support(p, 0) == 0 && g.fits(p, 0, STAND)
        })
    };
    let (x, y) = (-map.hy..map.hy)
        .step_by(M as usize)
        .flat_map(|y| {
            (-map.hx..map.hx - 8 * M)
                .step_by(M as usize)
                .map(move |x| (x, y))
        })
        .find(|&(x, y)| open(x, y))
        .expect("open floor");
    let t = r.room.t;
    r.room.nades[0] = Nade {
        kind: BIKE_ROLL,
        by: me as u8,
        team: r.room.fig[me].team,
        id: 77,
        p: (x, y, 0),
        v: (weapons::BIKE_SPEED, 0, 2),
        step_at: t + BEAT,
        fuse: i64::MAX,
    };
    now = r.trip(&mut c, now + 50);
    assert_eq!(c.world.n_nades, 1);
    let n = c.world.nades[0];
    assert_eq!(n.kind, BIKE_ROLL);
    assert_eq!(arena_rules::ride::paint_of(&n), 2);
    // Taken on a beat, the page has it where the room has it then.
    c.age(now, 0.0);
    let drawn = c.nade_drawn(0, n.step_at);
    r.room.advance(n.step_at);
    let room = r.room.nades[0];
    assert_eq!(room.kind, BIKE_ROLL);
    assert!(room.p.0 > n.p.0, "on east");
    let at = [
        crate::models::metres(room.p.0),
        crate::models::metres(room.p.2),
        crate::models::metres(room.p.1),
    ];
    for k in 0..3 {
        assert!((drawn[k] - at[k]).abs() < 0.001, "{drawn:?} {at:?}");
    }
    // Stopped, it lies, of its paint, and falls over on the page.
    while r.room.nades[0].kind == BIKE_ROLL {
        now = r.trip(&mut c, now + 100);
        assert!(now < 60_000, "it stops");
    }
    now = r.trip(&mut c, now + 50);
    assert_eq!(c.world.n_nades, 0);
    let bike = *c.world.drops[..c.world.n_drops]
        .iter()
        .find(|d| d.weapon == gear::BIKE && d.by == me as u8)
        .expect("the bike lies");
    assert_eq!(bike.spare, 2);
    assert!(c.bike_lean(&bike, now) < 0.5, "standing as it stopped");
    assert!(c.bike_lean(&bike, now + 2_000) > 1.2, "then over");
}
