//! The sixth round of the rules held against themselves: a shot through
//! two figures, who helped put a figure out, and how it was put out.

use crate::geo::{self, M};
use crate::nade::Cloud;
use crate::*;

/// A room with one person in it and bots filling the teams, the round
/// on; the person and two figures of the other team stand in a row on
/// open floor, three metres apart, facing nowhere in particular, and
/// everyone else is out of the way. (The person, the nearer, the farther.)
fn row(seed: u64) -> (State, usize, usize, usize) {
    let mut s = State::new();
    s.open(seed);
    let me = s.join_with(b"Prov", Some(Setup::on(0))).unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    // (No faction's gifts here: these are of the weapons, Arena 23.)
    s.faction = [crate::faction::NONE; 2];
    let team = s.fig[me].team;
    let mut foes = (0..SLOTS).filter(|&j| s.fig[j].team != team);
    let (a, b) = (foes.next().unwrap(), foes.next().unwrap());
    for j in 0..SLOTS {
        s.fig[j].trigger = false;
        s.fig[j].armour = 0;
        s.fig[j].helmet = false;
        s.fig[j].hp = FULL;
        if j != me && j != a && j != b {
            s.fig[j].alive = false;
        }
    }
    s.fig[a].bot = false;
    s.fig[b].bot = false;
    let ground = s.ground();
    let eye = |p: P| (i64::from(p.0), i64::from(p.1), shot::EYE);
    let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
    let mut spot = None;
    'find: for y in -15..15 {
        for x in -25..20 {
            let p = |k: i32| ((x + k) * M, y * M);
            if (0..=9).all(|k| flat(p(k))) && shot::clear(&ground, eye(p(0)), eye(p(9))) {
                spot = Some(p(0));
                break 'find;
            }
        }
    }
    let at = spot.expect("an open row on the map");
    s.place(me, at, 0);
    s.place(a, (at.0 + 3 * M, at.1), 0);
    s.place(b, (at.0 + 6 * M, at.1), 0);
    (s, me, a, b)
}

/// The way from the eye of `me` along the row, level: the shot meets
/// the two in the row at the height of the eye, in the head.
fn level() -> (u16, i16) {
    (trig::yaw_of(1, 0), 0)
}

/// The way from the eye of `me` to the chest of `j`.
fn at_chest(s: &State, me: usize, j: usize) -> (u16, i16) {
    let eye = s.eye_at(me, s.t);
    let q = s.pos_at(j, s.t);
    let yaw = trig::yaw_of(i64::from(q.0) - eye.0, i64::from(q.1) - eye.1);
    let flat = geo::isqrt((i64::from(q.0) - eye.0).pow(2) + (i64::from(q.1) - eye.1).pow(2));
    let pitch = trig::pitch_of(flat, (shot::UP.top + shot::UP.stomach) / 2 - shot::EYE);
    (yaw, pitch)
}

/// One pull by `me` with `weapon` the way `aim` says; the happenings it
/// made.
fn pull(s: &mut State, me: usize, weapon: u8, aim: (u16, i16), scoped: bool) -> Vec<Hap> {
    let f = &mut s.fig[me];
    if weapon == weapons::KNIFE {
        f.hand = 2;
    } else if weapons::get(weapon).slot == weapons::Slot::Secondary {
        f.secondary = weapon;
        f.hand = 1;
        f.mag[1] = 20;
    } else {
        f.primary = weapon;
        f.hand = 0;
        f.mag[0] = 30;
    }
    f.ready = 0;
    f.next_shot = 0;
    f.last_stamp = -10_000;
    f.last_shot = -10_000;
    f.reload_end = i64::MAX;
    f.scoped = scoped;
    let seq = f.ack.wrapping_add(1);
    let first = s.hap_seq;
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw: aim.0,
            pitch: aim.1,
            force: 0,
        },
    );
    (first..s.hap_seq)
        .map(|n| s.haps[n as usize % HAPS])
        .collect()
}

fn outs(haps: &[Hap]) -> Vec<Hap> {
    haps.iter()
        .copied()
        .filter(|h| h.kind == hap::OUT)
        .collect()
}

/// The heavy rifle through the head of one goes on through the head of
/// the one behind: both are out with one shot, the second said to be put
/// out through the first.
#[test]
fn one_shot_puts_out_two_in_a_row() {
    let (mut s, me, a, b) = row(3);
    let haps = pull(&mut s, me, weapons::SNIPER, level(), true);
    assert!(!s.fig[a].alive && !s.fig[b].alive, "{haps:?}");
    let outs = outs(&haps);
    assert_eq!(outs.len(), 2);
    let near = outs.iter().find(|h| usize::from(h.b) == a).unwrap();
    let far = outs.iter().find(|h| usize::from(h.b) == b).unwrap();
    assert_eq!(out::how(near.at.2) & out::BODY, 0);
    assert_ne!(out::how(far.at.2) & out::BODY, 0);
    assert_ne!(out::how(far.at.2) & out::HEAD, 0);
    assert_eq!(s.fig[me].kills, 2);
    // The shot is seen to end in the farther one.
    let shot = haps.iter().find(|h| h.kind == hap::SHOT).unwrap();
    assert_eq!(usize::from(shot.b), b);
}

/// What a shot keeps through a figure is what the weapon can go through,
/// less what a figure takes (`BODY_PIERCE`): the one behind is hurt less,
/// a weapon that goes through less keeps less, the shotgun's pellets and
/// the knife stop in the first.
#[test]
fn a_shot_through_a_figure_keeps_what_the_weapon_can_go_through() {
    let hurt = |weapon: u8| {
        let (mut s, me, a, b) = row(4);
        let aim = at_chest(&s, me, a);
        pull(&mut s, me, weapon, aim, false);
        (FULL - s.fig[a].hp, FULL - s.fig[b].hp)
    };
    let (rifle_a, rifle_b) = hurt(weapons::RIFLE);
    assert!(
        rifle_a > 0 && rifle_b > 0 && rifle_b < rifle_a,
        "{rifle_a} {rifle_b}"
    );
    let (pistol_a, pistol_b) = hurt(weapons::PISTOL);
    assert!(pistol_a > 0 && pistol_b < pistol_a, "{pistol_a} {pistol_b}");
    // The pistol keeps less of itself than the rifle.
    assert!(
        u32::from(pistol_b) * u32::from(rifle_a) < u32::from(rifle_b) * u32::from(pistol_a),
        "pistol {pistol_a}/{pistol_b}, rifle {rifle_a}/{rifle_b}"
    );
    for weapon in [weapons::SHOTGUN, weapons::KNIFE] {
        let (mut s, me, a, b) = row(4);
        // The knife reaches the first only from close by.
        if weapon == weapons::KNIFE {
            let p = s.pos_at(a, s.t);
            s.place(me, (p.0 - M, p.1), 0);
        }
        let aim = at_chest(&s, me, a);
        pull(&mut s, me, weapon, aim, false);
        assert!(s.fig[a].hp < FULL, "{}", weapons::get(weapon).name);
        assert_eq!(s.fig[b].hp, FULL, "{}", weapons::get(weapon).name);
    }
}

/// A figure that took more than `ASSIST_HP` of another's health this
/// round helped the one who put it out: the happening names it and it
/// counts. Exactly `ASSIST_HP` is not enough, and the one who put it out
/// is not its own helper.
#[test]
fn the_one_who_took_most_of_its_health_helped() {
    for (taken, helps) in [(ASSIST_HP + 1, true), (ASSIST_HP, false)] {
        let (mut s, me, a, b) = row(5);
        // `b` is of the other team than `a`: the person's mate takes
        // health from `a` and the person puts it out.
        let mate = (0..SLOTS)
            .find(|&j| j != me && s.fig[j].team == s.fig[me].team)
            .unwrap();
        s.fig[mate].alive = true;
        s.dealt(mate, a, u16::from(taken));
        s.fig[b].alive = false;
        let aim = at_chest(&s, me, a);
        let haps = pull(&mut s, me, weapons::SNIPER, aim, true);
        let o = outs(&haps);
        assert_eq!(o.len(), 1);
        let want = if helps { mate as u8 } else { NOBODY };
        assert_eq!(out::assist(o[0].at.2), want);
        assert_eq!(out::flash(o[0].at.2), NOBODY);
        assert_eq!(s.fig[mate].assists, u8::from(helps));
        assert_eq!(s.fig[me].assists, 0);
    }
}

/// A figure blinded by a grenade of the other team and put out while it
/// is still blinded was helped out by whoever threw it; the happening
/// says it was blinded, and that the one who put it out was when it was.
#[test]
fn the_one_who_blinded_it_helped() {
    let (mut s, me, a, b) = row(6);
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == s.fig[me].team)
        .unwrap();
    s.fig[mate].alive = true;
    s.fig[b].alive = false;
    let now = s.t;
    s.fig[a].blind_t = now;
    s.fig[a].blind = now + 2_000;
    s.fig[a].blind_by = mate as u8;
    let aim = at_chest(&s, me, a);
    let haps = pull(&mut s, me, weapons::SNIPER, aim, true);
    let o = outs(&haps);
    assert_eq!(o.len(), 1);
    let w = o[0].at.2;
    assert_eq!(out::flash(w), mate as u8);
    assert_eq!(out::assist(w), NOBODY);
    assert_ne!(out::how(w) & out::BLIND_OUT, 0);
    assert_eq!(out::how(w) & out::BLIND_BY, 0);
    assert_eq!(s.fig[mate].assists, 1);

    // Blinded by its own mate, or no longer blinded: nobody helped.
    for (by, until) in [(b, now + 2_000), (mate, now)] {
        let (mut s, me, a, _) = row(6);
        s.fig[by].alive = true;
        let now = s.t;
        s.fig[a].blind_t = now - 100;
        s.fig[a].blind = until.max(now);
        s.fig[a].blind_by = by as u8;
        let aim = at_chest(&s, me, a);
        let o = outs(&pull(&mut s, me, weapons::SNIPER, aim, true));
        let w = o.iter().find(|h| usize::from(h.b) == a).unwrap().at.2;
        assert_eq!(out::flash(w), NOBODY);
    }

    // The one who put it out was blinded itself.
    let (mut s, me, a, b) = row(6);
    s.fig[b].alive = false;
    let now = s.t;
    s.fig[me].blind_t = now;
    s.fig[me].blind = now + 1_500;
    let aim = at_chest(&s, me, a);
    let o = outs(&pull(&mut s, me, weapons::SNIPER, aim, true));
    let w = o[0].at.2;
    assert_ne!(out::how(w) & out::BLIND_BY, 0);
    assert_eq!(out::how(w) & out::BLIND_OUT, 0);
}

/// A grenade that blinds says whose it was.
#[test]
fn a_blinding_grenade_says_whose_it_was() {
    let (mut s, me, a, b) = row(7);
    s.fig[b].alive = false;
    let pa = s.pos_at(a, s.t);
    // `a` looks back along the row, at the person.
    s.fig[a].yaw = trig::yaw_of(-1, 0);
    let now = s.t;
    s.nades[0] = nade::Nade {
        kind: nade::FLASH,
        id: 1,
        by: me as u8,
        team: s.fig[me].team,
        p: (pa.0 - 2 * M, pa.1, M),
        v: (0, 0, 0),
        step_at: now + 10_000,
        fuse: now + 1,
    };
    s.advance(now + 50);
    assert!(s.fig[a].blind > s.t, "{:?}", s.fig[a]);
    assert_eq!(s.fig[a].blind_by, me as u8);
}

/// Through a wall, through smoke, and from a rifle with a scope without
/// it up: each is said of the figure put out.
#[test]
fn how_a_shot_went_is_said_of_whom_it_put_out() {
    // Without the scope.
    let (mut s, me, a, b) = row(8);
    s.fig[b].alive = false;
    let aim = at_chest(&s, me, a);
    let o = outs(&pull(&mut s, me, weapons::SNIPER, aim, false));
    let how = out::how(o[0].at.2);
    assert_ne!(how & out::NOSCOPE, 0);
    assert_eq!(how & (out::WALL | out::SMOKE | out::BODY), 0);

    // Through smoke between them.
    let (mut s, me, a, b) = row(8);
    s.fig[b].alive = false;
    let p = s.pos_at(me, s.t);
    let now = s.t;
    s.clouds[0] = Cloud {
        p: (p.0 + 3 * M / 2, p.1, M),
        t0: now,
        until: now + 10_000,
        ..Cloud::NONE
    };
    let aim = at_chest(&s, me, a);
    let o = outs(&pull(&mut s, me, weapons::SNIPER, aim, true));
    let how = out::how(o[0].at.2);
    assert_ne!(how & out::SMOKE, 0);
    assert_eq!(how & out::NOSCOPE, 0);
}

/// A shot through a wall says so (`tests3::across` finds the walls).
#[test]
fn a_shot_through_a_wall_says_so() {
    for (k, map) in maps::MAPS.iter().enumerate() {
        let Some((pa, pb, _)) = crate::tests3::across(map, maps::look::CONTAINER_BLUE, 3 * M)
        else {
            continue;
        };
        let mut s = State::new();
        s.open(9);
        let me = s.join_with(b"Prov", Some(Setup::on(k as u8))).unwrap();
        s.advance(FREEZE + 1);
        let a = (0..SLOTS)
            .find(|&j| s.fig[j].team != s.fig[me].team)
            .unwrap();
        for j in 0..SLOTS {
            s.fig[j].trigger = false;
            s.fig[j].armour = 0;
            if j != me && j != a {
                s.fig[j].alive = false;
            }
        }
        s.fig[a].bot = false;
        s.place(me, pa, 0);
        s.place(a, pb, 0);
        s.fig[a].hp = 1;
        let aim = at_chest(&s, me, a);
        let o = outs(&pull(&mut s, me, weapons::SNIPER, aim, true));
        assert_eq!(o.len(), 1, "{}", map.name);
        assert_ne!(out::how(o[0].at.2) & out::WALL, 0, "{}", map.name);
        return;
    }
    panic!("no container to shoot through on any map");
}

/// A player who takes over a bot takes over what the bot was dealt: the
/// one who took its health helps put out the player.
#[test]
fn a_player_who_takes_over_a_bot_takes_over_what_it_was_dealt() {
    let mut s = State::new();
    s.open(10);
    let me = s.join_with(b"Prov", Some(Setup::on(0))).unwrap();
    s.advance(FREEZE + 1);
    let team = s.fig[me].team;
    let bot = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == team && s.fig[j].bot)
        .unwrap();
    let foe = (0..SLOTS).find(|&j| s.fig[j].team != team).unwrap();
    s.dealt(foe, bot, 60);
    s.fig[me].alive = false;
    let seq = s.fig[me].ack.wrapping_add(1);
    s.input(
        me,
        Input::Take {
            seq,
            slot: bot as u8,
        },
    );
    assert!(s.fig[me].alive);
    assert_eq!(s.harm[foe][me], 60);
    assert_eq!(s.harm[foe][bot], 0);
}

/// What helped is counted for the match and over the wire, and the next
/// round begins with nobody having taken anything from anybody.
#[test]
fn help_is_counted_for_the_match_and_told() {
    let (mut s, me, a, _) = row(11);
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == s.fig[me].team)
        .unwrap();
    s.fig[mate].assists = 3;
    s.dealt(me, a, 50);
    assert_eq!(s.harm[me][a], 50);
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.fig[mate].assists, 3);
    // A new round.
    for j in 0..SLOTS {
        if s.fig[j].team == s.fig[me].team {
            s.fig[j].alive = false;
        }
    }
    s.advance(s.t + ROUND_END + 1_000);
    assert_eq!(s.harm, [[0; SLOTS]; SLOTS]);
    assert_eq!(s.fig[mate].assists, 3);
}
