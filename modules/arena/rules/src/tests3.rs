//! The third round of the rules held against themselves: shots through
//! walls, what each player has done in a round and a match and who was
//! the round's most valuable player, how hard a pull is, and a player who
//! is out taking over a bot of its team.

use crate::geo::{self, Ground, Solid, M};
use crate::maps::look;
use crate::shot::{self, Frac};
use crate::*;

/// A room with one person in it, bots filling the teams, the round on;
/// everyone but the person and one bot of the other team out of the way.
fn duel(seed: u64) -> (State, usize, usize) {
    duel_with(seed, None)
}

/// The same on `map`.
fn duel_on(map: u8) -> (State, usize, usize) {
    duel_with(u64::from(map), Some(Setup::on(map)))
}

fn duel_with(seed: u64, setup: Option<Setup>) -> (State, usize, usize) {
    let mut s = State::new();
    s.open(seed);
    let me = s.join_with(b"Prov", setup).unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    let foe = (0..SLOTS)
        .find(|&j| s.fig[j].team != s.fig[me].team)
        .unwrap();
    for j in 0..SLOTS {
        if j != me && j != foe {
            s.fig[j].alive = false;
            s.fig[j].trigger = false;
        }
    }
    s.fig[foe].bot = false;
    s.fig[foe].trigger = false;
    s.fig[foe].armour = 0;
    s.fig[me].armour = 0;
    (s, me, foe)
}

/// The way from the eye of `me` to the chest of `foe`.
fn aim(s: &State, me: usize, foe: usize) -> (u16, i16) {
    let eye = s.eye_at(me, s.t);
    let q = s.pos_at(foe, s.t);
    let yaw = trig::yaw_of(i64::from(q.0) - eye.0, i64::from(q.1) - eye.1);
    let flat = geo::isqrt((i64::from(q.0) - eye.0).pow(2) + (i64::from(q.1) - eye.1).pow(2));
    let pitch = trig::pitch_of(flat, (shot::UP.top + shot::UP.stomach) / 2 - shot::EYE);
    (yaw, pitch)
}

/// A pull of the trigger by `me` at `foe` now, with `weapon` in hand; the
/// health it took.
fn shoot(s: &mut State, me: usize, foe: usize, weapon: u8, seq: u16) -> u8 {
    s.fig[me].primary = weapon;
    s.fig[me].hand = 0;
    s.fig[me].mag[0] = 30;
    s.fig[me].ready = 0;
    s.fig[me].next_shot = 0;
    s.fig[me].last_stamp = -10_000;
    s.fig[me].last_shot = -10_000;
    s.fig[me].reload_end = i64::MAX;
    // The sniper's rifle through its sight, as it is fired to hit.
    s.fig[me].scoped = weapon == weapons::SNIPER;
    s.fig[foe].hp = FULL;
    s.fig[foe].alive = true;
    let (yaw, pitch) = aim(s, me, foe);
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw,
            pitch,
            force: 0,
        },
    );
    FULL - s.fig[foe].hp
}

/// Places on `map` on either side of a solid of `kind` no thicker than
/// `most`, two metres from it, at eye height of each other with nothing
/// but that solid between them: (where to stand before it, behind it,
/// the solid).
pub(crate) fn across(map: &maps::Map, kind: u8, most: i32) -> Option<(P, P, Solid)> {
    let ground = map.ground();
    for s in ground.all() {
        let thin = (s.x1 - s.x0).min(s.y1 - s.y0);
        if s.look != kind || s.z0 != 0 || s.z1 < 2 * M || thin > most {
            continue;
        }
        let (cx, cy) = ((s.x0 + s.x1) / 2, (s.y0 + s.y1) / 2);
        // Across its thin side, as a wall is shot through.
        let ways = if s.x1 - s.x0 <= s.y1 - s.y0 {
            [((s.x0 - 2 * M, cy), (s.x1 + 2 * M, cy))]
        } else {
            [((cx, s.y0 - 2 * M), (cx, s.y1 + 2 * M))]
        };
        for (a, b) in ways {
            let flat = |p: (i32, i32)| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
            if !flat(a) || !flat(b) {
                continue;
            }
            let eye = |p: (i32, i32)| (i64::from(p.0), i64::from(p.1), shot::EYE);
            let d = (b.0 - a.0, b.1 - a.1);
            let len = geo::isqrt(i64::from(d.0).pow(2) + i64::from(d.1).pow(2));
            let dir = (
                (i64::from(d.0) * i64::from(trig::ONE) / len) as i32,
                (i64::from(d.1) * i64::from(trig::ONE) / len) as i32,
                0,
            );
            let c = shot::crossings(&ground, eye(a), dir, len);
            if c.n == 1 && c.solid[0].2 == kind {
                return Some((a, b, s));
            }
        }
    }
    None
}

/// A shot goes through a container and a thin wall of brick, plaster
/// or sandstone with less harm after it, and not through concrete: the
/// sniper's rifle keeps more than the rifle, and a pistol little or
/// nothing.
#[test]
fn a_shot_goes_through_what_is_thin_with_less_harm() {
    let open = {
        let (mut s, me, foe) = duel(1);
        let ground = s.ground();
        let mut spot = None;
        'find: for y in -15..15 {
            for x in -25..25 {
                let a = (x * M, y * M);
                let b = ((x + 6) * M, y * M);
                let eye = |p: (i32, i32)| (i64::from(p.0), i64::from(p.1), shot::EYE);
                let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
                if flat(a) && flat(b) && shot::clear(&ground, eye(a), eye(b)) {
                    spot = Some((a, b));
                    break 'find;
                }
            }
        }
        let (a, b) = spot.expect("an open stretch");
        s.place(me, a, 16_384);
        s.place(foe, b, 49_152);
        let mut seq = 0;
        [weapons::RIFLE, weapons::PISTOL, weapons::SNIPER].map(|w| {
            seq += 1;
            u32::from(shoot(&mut s, me, foe, w, seq))
        })
    };
    assert!(open.iter().all(|&h| h > 20), "in the open: {open:?}");
    let mut met = 0;
    for (k, map) in maps::MAPS.iter().enumerate() {
        for (kind, most, through) in [
            (look::CONTAINER_BLUE, 3 * M, true),
            (look::CONTAINER_RED, 3 * M, true),
            (look::BRICK, M / 2, true),
            (look::PLASTER, M / 2, true),
            (look::SANDSTONE, M / 2, true),
            (look::CONCRETE, 2 * M, false),
        ] {
            let Some((a, b, _)) = across(map, kind, most) else {
                continue;
            };
            met += 1;
            let mut s = State::new();
            s.open(10 + k as u64);
            let setup = Setup::on(k as u8);
            let me = s.join_with(b"Prov", Some(setup)).unwrap();
            assert_eq!(usize::from(s.map), k);
            s.advance(FREEZE + 1);
            let foe = (0..SLOTS)
                .find(|&j| s.fig[j].team != s.fig[me].team)
                .unwrap();
            for j in 0..SLOTS {
                if j != me && j != foe {
                    s.fig[j].alive = false;
                    s.fig[j].trigger = false;
                }
            }
            s.fig[foe].bot = false;
            s.fig[foe].armour = 0;
            s.place(me, a, 0);
            s.place(foe, b, 0);
            let rifle = u32::from(shoot(&mut s, me, foe, weapons::RIFLE, 1));
            let pistol = u32::from(shoot(&mut s, me, foe, weapons::PISTOL, 2));
            let sniper = u32::from(shoot(&mut s, me, foe, weapons::SNIPER, 3));
            let name = map.name;
            if !through {
                assert_eq!(
                    (rifle, pistol, sniper),
                    (0, 0, 0),
                    "{name}: nothing through {kind}"
                );
                continue;
            }
            assert!(
                rifle > 0 && rifle < open[0],
                "{name}: the rifle through {kind}: {rifle} of {}",
                open[0]
            );
            assert!(
                sniper > rifle * open[2] / open[0] / 2,
                "{name}: the sniper's rifle goes through better"
            );
            assert!(
                pistol < open[1] / 2,
                "{name}: a pistol through {kind}: {pistol} of {}",
                open[1]
            );
        }
    }
    assert!(met >= 5, "the maps have the solids to try: {met}");
}

/// What a shot loses is counted solid by solid: through a crate a rifle
/// keeps about half of its harm, through two crates it
/// keeps less than through one, and what nothing goes through stops it
/// where it goes in, also when something it could go through lies
/// behind that.
#[test]
fn what_a_shot_keeps_is_counted_solid_by_solid() {
    let crate_at = |x: i32| Solid {
        x0: x * M,
        y0: -M,
        x1: x * M + M,
        y1: M,
        z0: 0,
        z1: 3 * M,
        look: look::CRATE,
    };
    let wall_at = |x: i32| Solid {
        look: look::CONCRETE,
        ..crate_at(x)
    };
    let along = (trig::ONE, 0, 0);
    let eye = (0, 0, i64::from(M));
    let keep = |solids: &[Solid]| {
        let ground = Ground {
            solids,
            hx: 100 * M,
            hy: 100 * M,
            index: None,
            fine: None,
            yard: None,
            extra: &[],
            breaks: &[],
            gone: 0,
            indexes: None,
            open: 0,
        };
        let c = shot::crossings(&ground, eye, along, 50 * i64::from(M));
        let (stop, kept, through) = shot::pierced(&c, weapons::get(weapons::RIFLE).pierce);
        let at = Frac {
            n: 40 * i128::from(M),
            d: i128::from(trig::ONE),
        };
        (
            stop.units() / i64::from(M),
            shot::kept_at(&c, &kept, through, at),
        )
    };
    let (_, one) = keep(&[crate_at(5)]);
    let (_, two) = keep(&[crate_at(5), crate_at(10)]);
    assert!(one > 0 && two < one, "{one} {two}");
    assert!(
        (400..=700).contains(&one),
        "a rifle keeps about half: {one}"
    );
    let (stop, _) = keep(&[wall_at(5), crate_at(10)]);
    assert_eq!(stop, 5, "the concrete stops it");
    let (stop, left) = keep(&[crate_at(5), wall_at(10)]);
    assert_eq!(stop, 10);
    assert_eq!(
        left, one,
        "what is before the wall gets what the crate left"
    );
    let (stop, left) = keep(&[]);
    assert_eq!((stop, left), (50, 1000), "nothing in the way: all of it");
}

/// What each player took from the other team is counted for the round
/// and the match, no more than the health there was; a new round counts
/// the round from nothing, a new match the match.
#[test]
fn damage_is_counted_for_the_round_and_the_match() {
    let (mut s, me, foe) = duel(2);
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == s.fig[me].team)
        .unwrap();
    s.dealt(me, foe, 30);
    s.dealt(me, mate, 50);
    s.dealt(me, me, 20);
    assert_eq!((s.fig[me].dmg_round, s.fig[me].dmg_match), (30, 30));
    // A shot counts what it took, no more than there was.
    let ground = s.ground();
    let mut spot = None;
    'find: for y in -15..15 {
        for x in -25..25 {
            let a = (x * M, y * M);
            let b = ((x + 4) * M, y * M);
            let eye = |p: (i32, i32)| (i64::from(p.0), i64::from(p.1), shot::EYE);
            let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
            if flat(a) && flat(b) && shot::clear(&ground, eye(a), eye(b)) {
                spot = Some((a, b));
                break 'find;
            }
        }
    }
    let (a, b) = spot.unwrap();
    s.place(me, a, 16_384);
    s.place(foe, b, 49_152);
    let took = shoot(&mut s, me, foe, weapons::RIFLE, 1);
    assert!(took > 0);
    assert_eq!(s.fig[me].dmg_round, 30 + u16::from(took));
    s.fig[foe].hp = 5;
    s.fig[me].ready = 0;
    s.fig[me].last_stamp = -10_000;
    s.fig[me].last_shot = -10_000;
    s.fig[me].next_shot = 0;
    let (yaw, pitch) = aim(&s, me, foe);
    let t = s.t;
    s.input(
        me,
        Input::Shot {
            seq: 2,
            t,
            yaw,
            pitch,
            force: 0,
        },
    );
    assert!(!s.fig[foe].alive);
    assert_eq!(
        s.fig[me].dmg_round,
        30 + u16::from(took) + 5,
        "the last five"
    );
    assert_eq!(s.fig[me].kills_round, 1);
    let round = s.fig[me].dmg_round;
    // The round is won; the next one counts from nothing, the match on.
    s.advance(s.t + ROUND_END + FREEZE + 10);
    assert_eq!(s.fig[me].dmg_round, 0);
    assert_eq!(s.fig[me].kills_round, 0);
    assert_eq!(s.fig[me].dmg_match, round);
    // And what the page is told is the same.
    let mut view = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut view);
    let w = wire::read_view(&view[..n]).unwrap();
    assert_eq!(w.fig[me].dmg_match, round);
    assert_eq!(w.fig[me].dmg_round, 0);
}

/// The round's most valuable player is of the team that won it, the one
/// with the most points (a hundred for each put out, one for each point
/// of health taken, four for each second in a zone being taken); the
/// page is told in the round's happening, and it is counted for the
/// match. With no points on the winning team there is none.
#[test]
fn the_most_valuable_player_is_of_the_team_that_won() {
    let (mut s, me, foe) = duel(3);
    let team = s.fig[me].team;
    let mates: Vec<usize> = (0..SLOTS)
        .filter(|&j| j != me && s.fig[j].team == team)
        .collect();
    let (a, b) = (mates[0], mates[1]);
    s.fig[me].dmg_round = 150;
    s.fig[a].kills_round = 1;
    s.fig[a].dmg_round = 20;
    s.fig[b].zone_round = 25_000;
    s.fig[foe].kills_round = 3;
    assert_eq!(
        (s.points(me), s.points(a), s.points(b), s.points(foe)),
        (150, 120, 100, 300)
    );
    assert_eq!(usize::from(s.mvp(team)), me, "the foe's three are not ours");
    assert_eq!(usize::from(s.mvp(s.fig[foe].team)), foe);
    assert_eq!(usize::from(s.mvp(NOBODY)), foe, "nobody won: of everyone");
    for f in s.fig.iter_mut() {
        f.dmg_round = 0;
        f.kills_round = 0;
        f.zone_round = 0;
    }
    assert_eq!(s.mvp(team), NOBODY);
    // The round ends with the foe out.
    s.fig[me].dmg_round = 90;
    s.fig[foe].alive = false;
    s.advance(s.t + 10);
    assert_eq!(s.phase, Phase::RoundEnd);
    let round = (0..HAPS as u32)
        .map(|k| s.haps[s.hap_seq.wrapping_sub(k + 1) as usize % HAPS])
        .find(|h| h.kind == hap::ROUND)
        .unwrap();
    assert_eq!((round.a, usize::from(round.c)), (team, me));
    assert_eq!(s.fig[me].mvps, 1);
}

/// A grenade goes farther the harder it is thrown: tossed it leaves at a
/// little over half the speed a bot throws at, thrown as hard as an arm
/// throws a fifth faster, and in the air it is twice as far out; a bot
/// throws as it always did.
#[test]
fn a_grenade_goes_as_far_as_it_is_thrown() {
    assert_eq!(nade::throw_speed(nade::BOT_FORCE), nade::THROW);
    let toss = nade::throw_speed(0);
    let hard = nade::throw_speed(FORCE);
    assert!(toss * 100 >= nade::THROW * 50 && toss * 100 <= nade::THROW * 60);
    assert!(hard * 100 >= nade::THROW * 115 && hard * 100 <= nade::THROW * 125);
    // Where it lands, thrown along the open ground of a map.
    // A place on the first map with ground open enough for the throw:
    // at eye height and over it, as high as the throw goes.
    let stretch = |s: &State| {
        let ground = s.ground();
        for y in -15..15 {
            for x in -25..0 {
                let a = (x * M, y * M);
                let b = ((x + 26) * M, y * M);
                let at = |p: (i32, i32), z: i64| (i64::from(p.0), i64::from(p.1), z);
                let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
                let open = [shot::EYE, 3 * i64::from(M), 5 * i64::from(M)]
                    .iter()
                    .all(|&z| shot::clear(&ground, at(a, z), at(b, z)));
                if flat(a) && flat(b) && open {
                    return Some(a);
                }
            }
        }
        None
    };
    let map = (0..maps::MAPS.len() as u8)
        .find(|&m| stretch(&duel_on(m).0).is_some())
        .expect("a map with an open stretch");
    let flown = |force: u8| {
        let (mut s, me, _) = duel_on(map);
        let spot = stretch(&s);
        let a = spot.expect("an open stretch");
        s.place(me, a, 16_384);
        s.fig[me].nades = [0, 0, 1, 0, 0];
        s.fig[me].hand = nade::SLOT + nade::SMOKE;
        s.fig[me].ready = 0;
        let t = s.t;
        s.input(
            me,
            Input::Shot {
                seq: 1,
                t,
                yaw: 16_384,
                pitch: 1_200,
                force,
            },
        );
        let k = s
            .nades
            .iter()
            .position(|n| n.kind != nade::FREE)
            .expect("thrown");
        // Where it is a third of a second on, in the air either way.
        s.advance(t + 300);
        let n = s.nades[k];
        assert!(n.p.2 > 0, "still in the air");
        i64::from(n.p.0 - a.0)
    };
    let (soft, hard) = (flown(0), flown(FORCE));
    assert!(soft > 0 && hard > soft * 2, "{soft} {hard}");
}

/// The knife's quick slash and its heavy blow: the heavy one takes more
/// and comes more slowly, and what is heard and seen of it says it was
/// the heavy one.
#[test]
fn the_knife_slashes_quickly_or_strikes_hard() {
    let light = weapons::pull(weapons::KNIFE, 0);
    let heavy = weapons::pull(weapons::KNIFE, FORCE);
    assert_eq!(light, *weapons::get(weapons::KNIFE));
    assert!(heavy.damage > light.damage && heavy.interval > light.interval);
    assert_eq!(
        weapons::pull(weapons::RIFLE, FORCE),
        *weapons::get(weapons::RIFLE)
    );
    let blow = |force: u8| {
        let (mut s, me, foe) = duel(5);
        let ground = s.ground();
        let mut spot = None;
        'find: for y in -15..15 {
            for x in -25..25 {
                let a = (x * M, y * M);
                let b = (x * M + M, y * M);
                let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
                if flat(a) && flat(b) {
                    spot = Some((a, b));
                    break 'find;
                }
            }
        }
        let (a, b) = spot.unwrap();
        s.place(me, a, 16_384);
        s.place(foe, b, 49_152);
        s.fig[me].hand = 2;
        s.fig[me].ready = 0;
        s.fig[me].last_stamp = -10_000;
        s.fig[me].last_shot = -10_000;
        let (yaw, pitch) = aim(&s, me, foe);
        let t = s.t;
        let before = s.hap_seq;
        s.input(
            me,
            Input::Shot {
                seq: 1,
                t,
                yaw,
                pitch,
                force,
            },
        );
        let shown = (before..s.hap_seq)
            .map(|k| s.haps[k as usize % HAPS])
            .find(|h| h.kind == hap::SHOT)
            .map(|h| h.c)
            .unwrap();
        (FULL - s.fig[foe].hp, shown)
    };
    let (quick, said) = blow(0);
    let (hard, said_hard) = blow(FORCE);
    assert!(quick > 0 && hard > quick, "{quick} {hard}");
    assert_eq!(said, weapons::KNIFE);
    assert_eq!(said_hard, weapons::KNIFE | weapons::HEAVY);
}

/// A player who is out takes over a bot of its team that stands: the
/// player stands where the bot stood with its health and weapons, and the
/// bot is out without a death of its own; the player keeps its money and
/// what it has done. Not a bot of the other team, not while the player
/// stands, not in the freeze, and not when the room does not allow it.
#[test]
fn a_player_who_is_out_takes_over_a_bot_of_its_team() {
    let fresh = |takeover: bool| {
        let mut s = State::new();
        s.open(6);
        let setup = Setup {
            takeover,
            ..Setup::DEFAULT
        };
        let me = s.join_with(b"Prov", Some(setup)).unwrap();
        let team = s.fig[me].team;
        let bot = (0..SLOTS)
            .find(|&j| j != me && s.fig[j].team == team && s.fig[j].bot)
            .unwrap();
        let foe = (0..SLOTS)
            .find(|&j| s.fig[j].team != team && s.fig[j].bot)
            .unwrap();
        (s, me, bot, foe)
    };
    let take = |s: &mut State, me: usize, slot: usize, seq: u16| {
        s.input(
            me,
            Input::Take {
                seq,
                slot: slot as u8,
            },
        );
    };
    let (mut s, me, bot, foe) = fresh(true);
    // In the freeze, and while standing: no.
    s.fig[me].alive = false;
    take(&mut s, me, bot, 1);
    assert!(!s.fig[me].alive && s.fig[bot].alive, "not in the freeze");
    s.advance(FREEZE + 1);
    s.fig[me].alive = true;
    take(&mut s, me, bot, 2);
    assert!(s.fig[bot].alive, "not while standing");
    // Out, with money and a kill of its own.
    s.fig[me].alive = false;
    s.fig[me].hp = 0;
    s.fig[me].money = 1_234;
    s.fig[me].kills = 2;
    s.fig[bot].hp = 77;
    s.fig[bot].primary = weapons::RIFLE;
    s.fig[bot].hand = 0;
    s.fig[bot].money = 4_000;
    let (deaths, place) = (s.fig[bot].deaths, s.pos_at(bot, s.t));
    take(&mut s, me, foe, 3);
    assert!(!s.fig[me].alive && s.fig[foe].alive, "not the other team's");
    take(&mut s, me, bot, 4);
    assert!(s.fig[me].alive && !s.fig[bot].alive);
    assert_eq!(s.fig[me].hp, 77);
    assert_eq!(s.fig[me].weapon(), weapons::RIFLE);
    assert_eq!(s.pos_at(me, s.t), place);
    assert_eq!((s.fig[me].money, s.fig[me].kills), (1_234, 2));
    assert_eq!(s.fig[bot].money, 4_000);
    assert_eq!(s.fig[bot].deaths, deaths, "no death of the bot's own");
    let took = (0..HAPS as u32)
        .map(|k| s.haps[s.hap_seq.wrapping_sub(k + 1) as usize % HAPS])
        .find(|h| h.kind == hap::TAKE)
        .unwrap();
    assert_eq!((usize::from(took.a), usize::from(took.b)), (me, bot));
    // The player walks it from there.
    let t = s.t;
    s.input(
        me,
        Input::Move {
            seq: 5,
            t,
            dir: 0,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: false,
            slide: false,
        },
    );
    s.advance(t + 500);
    assert_ne!(s.pos_at(me, s.t), place);
    // A room that does not allow it.
    let (mut s, me, bot, _) = fresh(false);
    s.advance(FREEZE + 1);
    s.fig[me].alive = false;
    take(&mut s, me, bot, 1);
    assert!(!s.fig[me].alive && s.fig[bot].alive);
    // What a setup says of it goes to the page and back.
    let mut q = [0u8; wire::MAX_ASK];
    for takeover in [false, true] {
        let setup = Setup {
            takeover,
            ..Setup::DEFAULT
        };
        let n = wire::write_ask(
            (0, 0),
            &[
                Input::Setup { seq: 1, setup },
                Input::Take { seq: 2, slot: 7 },
            ],
            &mut q,
        );
        let mut got = Vec::new();
        assert!(wire::read_ask(&q[..n], |i| got.push(i)));
        assert_eq!(got[0], Input::Setup { seq: 1, setup });
        assert_eq!(got[1], Input::Take { seq: 2, slot: 7 });
    }
}
