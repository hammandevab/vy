//! Arena 32: the race on Virveln (`race`, `race_bot`, `virveln`): six
//! bikes with a rider and a passenger each, eight laps.

use crate::geo::M;
use crate::race::{self, item, shop, BIKES, LAPS};
use crate::virveln::{BOXES, COINS, GATES, GRID, LINE, PADS, TOLL};
use crate::{hap, mode, wire, Input, Phase, Setup, State, FREEZE, NOBODY, SLOTS};

const NEVER: i64 = i64::MAX;

fn virveln() -> u8 {
    crate::maps::MAPS
        .iter()
        .position(|m| m.name == "Virveln")
        .unwrap() as u8
}

fn setup(bots: u8) -> Setup {
    Setup {
        mode: mode::RACE,
        map: crate::ANY_MAP,
        bots,
        fill: true,
        takeover: false,
    }
}

/// A room racing, a person in it in the seat asked for; at the start of
/// the race's play.
fn racing(seed: u64, seat: u8, bots: u8) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    let i = s
        .join_seat(b"Spelare", Some(setup(bots)), false, seat)
        .unwrap();
    // (Past the first seconds, when nobody fires: `race::HOLD_FIRE`.)
    s.advance(FREEZE + race::HOLD_FIRE + 1);
    assert_eq!(s.phase, Phase::Play);
    (s, i)
}

/// The bots do nothing more: they neither ride on nor shoot.
fn calm(s: &mut State) {
    for f in s.fig.iter_mut() {
        if f.bot {
            f.mind.think_at = NEVER;
            f.trigger = false;
            f.moving = false;
        }
    }
}

/// A whole race of bots, a person sitting still on one passenger's seat:
/// how long it took and who won, or none in `most` ms.
/// The person who came in at `slot` rides as a bot of the room's level
/// would when it is at the bar (the two on a bike change places after
/// every lap), and sits still behind.
pub(crate) fn person_rides(s: &mut State, slot: usize, seq: &mut u16) {
    let me = s.seat_of(slot);
    if !s.fig[me].alive || !race::rides(me) || s.phase != Phase::Play {
        return;
    }
    let (dir, jump, _) = crate::race_bot::steer(s, me, false);
    *seq = seq.wrapping_add(1);
    let t = s.t;
    s.input(
        slot,
        Input::Move {
            seq: *seq,
            t,
            dir,
            moving: true,
            walking: false,
            duck: false,
            jump,
            sprint: false,
            slide: false,
        },
    );
}

fn whole_race(seed: u64, bots: u8, most: i64) -> (i64, u8, State) {
    let (mut s, me) = racing(seed, 2, bots);
    let start = s.t;
    let matches = s.matches;
    let mut seq = 0;
    while s.t < start + most {
        person_rides(&mut s, me, &mut seq);
        let t = s.t + 100;
        s.advance(t);
        if s.phase == Phase::MatchEnd && s.matches == matches {
            return (s.t - start, s.winner, s);
        }
    }
    (most, NOBODY, s)
}

/// (Since Arena 33 the race has two maps, Virveln and Lavinen:
/// `tests33::the_race_rides_virveln_and_lavinen_by_turns`.)
#[test]
fn virveln_is_the_race_s_map_and_only_its() {
    let k = virveln();
    let map = crate::maps::get(k);
    assert!(map.plays(mode::RACE));
    for (j, m) in crate::maps::MAPS.iter().enumerate() {
        assert_eq!(
            m.plays(mode::RACE),
            j == usize::from(k) || m.name == "Lavinen",
            "{}",
            m.name
        );
    }
    assert_eq!(map.track, Some(&crate::virveln::TRACK));
    assert_eq!(Setup::on(k).mode, mode::RACE);
    let s = setup(1).clean();
    assert_eq!(s.mode, mode::RACE);
    // A race always has its seats filled.
    let no_bots = Setup {
        fill: false,
        ..setup(1)
    };
    assert!(no_bots.clean().fill);
}

#[test]
fn a_race_seats_six_bikes_of_two() {
    let (s, i) = racing(1, 0, 1);
    assert_eq!(i, 0, "the first person rides the first bike");
    assert_eq!(s.fig.iter().filter(|f| f.present).count(), SLOTS);
    for (j, f) in s.fig.iter().enumerate() {
        assert_eq!(usize::from(f.team), j / 2, "place {j}");
        assert!(f.alive);
        assert_eq!(f.riding(), j % 2 == 0, "place {j}");
    }
    // The passengers have a pistol and the bike's money.
    for k in 0..BIKES {
        assert_eq!(s.fig[2 * k + 1].secondary, crate::weapons::PISTOL);
        assert_eq!(s.purse(k), race::START_MONEY);
    }
    // A second person rides with the first; a third asks for a rider's
    // seat and gets one of its own.
    let mut s = s;
    let j = s.join_seat(b"Tva", None, false, 0).unwrap();
    assert_eq!(j, 1);
    let r = s.join_seat(b"Tre", None, false, 1).unwrap();
    assert_eq!(r % 2, 0);
    assert!(!s.fig[r].bot && s.fig[r].alive && s.fig[r].riding());
    let p = s.join_seat(b"Fyra", None, false, 2).unwrap();
    assert_eq!(p, r + 1, "a passenger rides with a person");
}

/// Two people ride the same bike before either rides with a bot (the
/// owner, 17 December), whatever seat the second asked for: a rider
/// asking for a rider's seat gets the first person's passenger seat, and
/// a passenger asking for a passenger's seat gets its rider's.
#[test]
fn two_people_fill_one_bike_before_they_ride_with_bots() {
    for (first, second) in [(1u8, 1u8), (2, 2), (1, 2), (2, 1), (1, 0), (2, 0)] {
        let (mut s, a) = racing(7, first, 1);
        let b = s.join_seat(b"Tva", None, false, second).unwrap();
        assert_eq!(b, a ^ 1, "first asked {first}, second asked {second}");
        assert!(!s.fig[a].bot && !s.fig[b].bot);
        let c = s.join_seat(b"Tre", None, false, 1).unwrap();
        assert_ne!(c / 2, a / 2, "the bike is full: a third rides another");
        let d = s.join_seat(b"Fyra", None, false, 1).unwrap();
        assert_eq!(d, c ^ 1, "and a fourth rides with the third");
    }
}

#[test]
fn the_passenger_goes_where_its_bike_goes() {
    let (mut s, _) = racing(2, 2, 1);
    for step in 0..200 {
        let t = s.t + 37;
        s.advance(t);
        for k in 0..BIKES {
            let (d, p) = (&s.fig[2 * k], &s.fig[2 * k + 1]);
            if d.alive {
                assert_eq!(d.body(s.t), p.body(s.t), "bike {k} at step {step}");
                assert_eq!(s.body_at(2 * k, s.t - 200), s.body_at(2 * k + 1, s.t - 200));
            }
        }
    }
}

#[test]
fn bots_ride_the_whole_race_and_one_wins() {
    let t0 = std::time::Instant::now();
    let (took, winner, s) = whole_race(3, 1, 12 * 60_000);
    let ms = t0.elapsed().as_millis();
    assert!(usize::from(winner) < BIKES, "nobody won in {took} ms");
    let k = usize::from(winner);
    assert_eq!(s.race.lap[k], LAPS);
    assert!((150_000..480_000).contains(&took), "a race of {took} ms");
    // Every bike rode most of it.
    for b in 0..BIKES {
        assert!(
            s.race.lap[b] >= LAPS - 3,
            "bike {b}: {} laps",
            s.race.lap[b]
        );
    }
    eprintln!("race of {took} ms won by {winner}, worked out in {ms} ms");
}

#[test]
fn the_gates_count_only_in_order() {
    let (mut s, i) = racing(4, 1, 1);
    let _ = i;
    let k = 0;
    // From the grid straight to the line: no lap.
    let line = GATES[0].at;
    s.place(0, line, 16_384);
    s.advance(s.t + 2 * race::BEAT);
    assert_eq!(s.race.lap[k], 0);
    assert_eq!(s.race.gate[k], 1);
    // Every gate in order, and the line again: a lap.
    for g in GATES.iter().skip(1).chain(GATES.iter().take(1)) {
        s.place(0, g.at, g.yaw);
        s.advance(s.t + 2 * race::BEAT);
    }
    assert_eq!(s.race.lap[k], 1);
    assert_eq!(s.race.gate[k], 1);
}

#[test]
fn the_first_over_the_line_after_the_last_lap_wins() {
    let (mut s, _) = racing(5, 1, 1);
    s.race.lap[3] = LAPS - 1;
    s.race.gate[3] = 0;
    s.place(6, GATES[0].at, 16_384);
    s.advance(s.t + 2 * race::BEAT);
    assert_eq!(s.phase, Phase::MatchEnd);
    assert_eq!(s.winner, 3);
    assert_ne!(s.race.done[3], NEVER);
    // And the next race begins after the match's end.
    s.advance(s.t + crate::MATCH_END + 10);
    assert_eq!(s.phase, Phase::Freeze);
    assert!(s.race.lap.iter().all(|&l| l == 0));
}

#[test]
fn a_bike_put_out_falls_with_both_and_is_back_at_its_last_gate() {
    let (mut s, _) = racing(6, 1, 1);
    // Bike 2 has passed gate 3 last.
    s.race.gate[2] = 4;
    s.put_out(4, 4, crate::weapons::BLAST, 0);
    assert!(!s.fig[4].alive && !s.fig[5].alive);
    s.advance(s.t + race::RESPAWN - 50);
    assert!(!s.fig[4].alive);
    s.advance(s.t + 100);
    assert!(s.fig[4].alive && s.fig[5].alive);
    let p = s.fig[4].pos(s.t);
    let g = GATES[3];
    let (dx, dy) = (f64::from(p.0 - g.at.0), f64::from(p.1 - g.at.1));
    assert!(dx.hypot(dy) < f64::from(4 * M), "back at {p:?}");
    assert_eq!(s.fig[4].body(s.t), s.fig[5].body(s.t));
    assert!(s.fig[4].riding());
}

#[test]
fn no_shot_finds_a_passenger_and_its_bike_s_health_is_its_rider_s() {
    let (mut s, i) = racing(7, 2, 1);
    assert_eq!(i, 1);
    let now = s.t;
    // Nothing but the bike's rider and its passenger in the way.
    for i in 0..SLOTS {
        if i > 3 {
            s.fig[i].alive = false;
        }
    }
    calm(&mut s);
    s.place(2, (0, -30 * M), 16_384);
    s.place(0, (-10 * M, -30 * M), 16_384);
    let (h2, h3) = (s.fig[2].hp, s.fig[3].hp);
    // Bike 0's passenger fires at bike 1 a few times.
    let eye = s.eye_at(1, s.t);
    let c = crate::shot::chest_of(&s.fig[2].body(s.t));
    let yaw = crate::trig::yaw_of(c.0 - eye.0, c.1 - eye.1);
    let flat = crate::geo::isqrt((c.0 - eye.0).pow(2) + (c.1 - eye.1).pow(2));
    let pitch = crate::trig::pitch_of(flat, c.2 - eye.2);
    for n in 0..4u16 {
        let t = s.t + 400;
        s.advance(t);
        s.input(
            1,
            Input::Shot {
                seq: n + 1,
                t,
                yaw,
                pitch,
                force: 0,
            },
        );
    }
    assert!(s.t > now);
    assert!(s.fig[2].hp < h2, "the rider was hit");
    assert_eq!(s.fig[3].hp, h3, "never the passenger");
    // The shooter's own rider, which it sits in, was not hit either.
    assert_eq!(s.fig[0].hp, crate::FULL);
}

#[test]
fn coins_boxes_and_pads_are_the_bike_s() {
    let (mut s, _) = racing(8, 1, 1);
    calm(&mut s);
    // A coin: the bike's money, and the coin is gone a while.
    let c = COINS[10];
    s.race.was[0] = (c.0 - M, c.1, c.2);
    s.place_on(0, (c.0 + M, c.1), c.2 + M / 4, 16_384);
    let before = s.purse(0);
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.purse(0), before + race::COIN_MONEY);
    assert!(s.race.coin_at[10] > s.t);
    // A box: an item.
    let b = BOXES[0];
    s.place_on(0, (b.0, b.1), b.2 + M / 4, 16_384);
    s.advance(s.t + race::BEAT + 1);
    assert_ne!(s.race.item[0], item::NONE);
    // A pad: a boost, faster.
    let pad = PADS[0];
    s.place_on(
        0,
        ((pad.x0 + pad.x1) / 2, (pad.y0 + pad.y1) / 2),
        pad.z + M / 4,
        16_384,
    );
    s.advance(s.t + race::BEAT + 1);
    assert!(s.t < s.race.boost[0].1, "boosted");
    assert_eq!(s.race_pace(0, s.t), race::BOOST_PACE);
}

#[test]
fn a_rider_boosts_with_the_sprint_key_once_a_press() {
    let (mut s, i) = racing(9, 1, 1);
    assert_eq!(i, 0);
    s.race.boosts[0] = 2;
    let mv = |seq, t, sprint| Input::Move {
        seq,
        t,
        dir: 64,
        moving: true,
        walking: false,
        duck: false,
        jump: false,
        sprint,
        slide: false,
    };
    s.input(0, mv(1, s.t, true));
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.race.boosts[0], 1);
    // Held, no more; let go and pressed again after the first, one more.
    s.advance(s.t + race::BOOST_MS + race::BEAT);
    assert_eq!(s.race.boosts[0], 1);
    s.input(0, mv(2, s.t, false));
    s.advance(s.t + race::BEAT + 1);
    s.input(0, mv(3, s.t, true));
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.race.boosts[0], 0);
    // A boosted bike goes faster than one that is not.
    let a = s.fig[0].step();
    s.advance(s.race.boost[0].1 + 1);
    let b = s.fig[0].step();
    let speed = |p: crate::geo::P| f64::from(p.0).hypot(f64::from(p.1));
    assert!(speed(a) > 1.35 * speed(b), "{a:?} {b:?}");
}

#[test]
fn the_toll_takes_money_or_harms() {
    let (mut s, _) = racing(10, 1, 1);
    calm(&mut s);
    let (x0, y0, x1, y1) = TOLL;
    let mid = ((x0 + x1) / 2, (y0 + y1) / 2);
    s.place(0, mid, 32_768);
    let before = s.purse(0);
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.purse(0), before - race::TOLL_PRICE);
    // Once a lap.
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.purse(0), before - race::TOLL_PRICE);
    // A bike without the money slips and is harmed.
    s.fig[3].money = 10;
    s.place(2, mid, 32_768);
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.purse(1), 10);
    assert_eq!(s.fig[2].hp, crate::FULL - race::TOLL_HARM);
    assert!(s.race.slip[1].1 > s.t);
}

#[test]
fn the_items_do_what_they_say() {
    let (mut s, _) = racing(11, 1, 1);
    calm(&mut s);
    // Oil behind bike 0: bike 1 riding over it slips.
    s.race.item[0] = item::OIL;
    s.place(0, (10 * M, -30 * M), 16_384);
    s.input(
        0,
        Input::Ability {
            seq: 1,
            yaw: 0,
            pitch: 0,
        },
    );
    assert_eq!(s.race.item[0], item::NONE);
    let o = s.race.oil.iter().find(|o| o.lies(s.t)).copied().unwrap();
    s.race.was[1] = (o.p.0 - M, o.p.1, o.p.2);
    s.place(2, (o.p.0, o.p.1), 16_384);
    s.advance(s.t + race::BEAT + 1);
    assert!(s.race.slip[1].1 > s.t, "bike 1 slips");
    assert_eq!(
        s.race_pace(2, s.t),
        race::SLIP_PACE * race::BOT_PACE[1] / 1000
    );
    // The jammer: every other bike loses its power.
    s.race.item[0] = item::JAMMER;
    s.input(
        0,
        Input::Ability {
            seq: 2,
            yaw: 0,
            pitch: 0,
        },
    );
    for k in 1..BIKES {
        assert!(s.race.slip[k].1 > s.t, "bike {k}");
    }
    assert!(s.race.slip[0].1 <= s.t);
    // Nitro: two boosts.
    let had = s.race.boosts[0];
    s.race.item[0] = item::NITRO;
    s.input(
        0,
        Input::Ability {
            seq: 3,
            yaw: 0,
            pitch: 0,
        },
    );
    assert_eq!(s.race.boosts[0], (had + 2).min(race::MOST_BOOSTS));
}

#[test]
fn the_drone_finds_the_bike_ahead() {
    let (mut s, _) = racing(12, 1, 1);
    calm(&mut s);
    // Bike 0 behind bike 1 on the front straight, the others far off
    // and out.
    for i in 4..SLOTS {
        s.fig[i].alive = false;
        s.fig[i].back_at = NEVER;
    }
    s.place(0, (-14 * M, -30 * M), 16_384);
    s.place(2, (6 * M, -30 * M), 16_384);
    s.race.item[0] = item::DRONE;
    s.input(
        0,
        Input::Ability {
            seq: 1,
            yaw: 16_384,
            pitch: 0,
        },
    );
    let hp = s.fig[2].hp;
    s.advance(s.t + 3_000);
    assert!(s.fig[2].hp < hp || !s.fig[2].alive, "hit");
    assert!(s.nades.iter().all(|n| n.kind != crate::nade::DRONE));
}

#[test]
fn the_passenger_buys_for_the_bike_s_money_while_it_rides() {
    let (mut s, _) = racing(13, 2, 1);
    calm(&mut s);
    let p = 1;
    s.fig[p].money = 2_000;
    s.race.item[0] = item::NONE;
    s.race.boosts[0] = race::START_BOOSTS;
    s.fig[0].armour = 0;
    let buy = |s: &mut State, seq, item| s.input(p, Input::Buy { seq, item });
    buy(&mut s, 1, crate::weapons::SMG);
    assert_eq!(s.fig[p].primary, crate::weapons::SMG);
    buy(&mut s, 2, crate::weapons::gear::VEST_HELMET);
    assert_eq!(s.fig[0].armour, crate::FULL, "the vest is the rider's");
    buy(&mut s, 3, shop::DRONE);
    assert_eq!(s.race.item[0], item::DRONE);
    buy(&mut s, 4, shop::NITRO);
    assert_eq!(s.race.boosts[0], race::START_BOOSTS + 1);
    assert_eq!(s.fig[p].money, 2_000 - 250 - 200 - 350 - 120);
    // The rider buys nothing, and takes no weapon.
    assert_eq!(s.price(0, crate::weapons::SMG), None);
    assert!(
        s.drops.iter().all(|d| !d.lies()),
        "nothing lies on the track"
    );
}

#[test]
fn a_view_of_a_race_says_where_each_bike_is() {
    let (mut s, i) = racing(14, 1, 1);
    s.race.lap[2] = 3;
    s.race.item[4] = item::MINE;
    s.race.coin_at[5] = s.t + 1_000;
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, i as u8, &mut buf);
    assert!(n > 0);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.race.lap, s.race.lap);
    assert_eq!(w.race.gate, s.race.gate);
    assert_eq!(w.race.item, s.race.item);
    assert_eq!(w.race.boost, s.race.boost);
    assert_eq!(w.race.coin_at[5], NEVER);
    assert_eq!(w.race.coin_at[4], 0);
    assert_eq!(w.setup.mode, mode::RACE);
    // A seat asked for when coming in.
    let mut j = [0u8; 64];
    let n = wire::write_join_seat(setup(1), true, 2, b"Namn", &mut j);
    assert_eq!(wire::join_seat(&j[..n]), 2);
    assert_eq!(wire::read_join(&j[..n]).0, Some(setup(1).clean()));
    assert_eq!(wire::read_join(&j[..n]).1, b"Namn");
}

#[test]
fn a_race_is_the_same_skipped_and_ticked() {
    let (mut a, _) = racing(15, 2, 1);
    let mut b = a.clone();
    for k in 0..40 {
        let t = a.t + 250 + 17 * (k % 5);
        a.advance(t);
        b.advance_by_ticks(t);
        assert_eq!(a.race, b.race, "at {t}");
        for i in 0..SLOTS {
            assert_eq!(a.fig[i].body(t), b.fig[i].body(t), "figure {i} at {t}");
            assert_eq!(a.fig[i].hp, b.fig[i].hp, "figure {i} at {t}");
        }
    }
}

#[test]
fn a_person_who_leaves_a_race_leaves_a_bot_on_the_bike() {
    let (mut s, _) = racing(16, 1, 1);
    let j = s.join_seat(b"Tva", None, false, 2).unwrap();
    assert_eq!(j, 1);
    s.advance(s.t + 2_000);
    let p = s.fig[0].pos(s.t);
    s.leave(0);
    assert!(s.fig[0].present && s.fig[0].bot && s.fig[0].alive);
    assert_eq!(s.fig[0].pos(s.t), p);
    s.advance(s.t + 2_000);
    assert_ne!(s.fig[0].pos(s.t), p, "the bot rides on");
}

#[test]
fn a_player_can_win_against_the_bots() {
    // A player who rides the line as well as the bots' best and boosts
    // on every straight, a press at a time, its passenger a bot, against
    // medium bots.
    let mut wins = 0;
    for seed in 20..28 {
        let (mut s, i) = racing(seed, 1, 1);
        assert_eq!(i, 0);
        s.fig[0].mind.way = race::line_after(s.track(), s.fig[0].pos(s.t)) as u16;
        let mut seq = 0u16;
        let mut pressed = false;
        let mut next_shot = 0;
        let matches = s.matches;
        let start = s.t;
        while s.t < start + 10 * 60_000 {
            // It rides every other lap, and sits behind its bot on the
            // others (the two change places after every lap).
            let me = s.seat_of(0);
            if s.fig[me].alive && !race::rides(me) && s.t >= next_shot {
                // Behind its bot it shoots and buys as a person who
                // does not miss would (granskning 0117's player).
                next_shot = s.t + 100;
                seq = seq.wrapping_add(1);
                crate::review_0117::shoot_true(&mut s, 0, seq);
            }
            if s.fig[me].alive && race::rides(me) {
                let (dir, jump, boost) = crate::race_bot::steer(&mut s, me, true);
                // A boost is one press of the key: the player presses
                // and lets go, and presses again while it wants more.
                pressed = boost && !pressed;
                seq = seq.wrapping_add(1);
                let t = s.t;
                s.input(
                    0,
                    Input::Move {
                        seq,
                        t,
                        dir,
                        moving: true,
                        walking: false,
                        duck: false,
                        jump,
                        sprint: pressed,
                        slide: false,
                    },
                );
            }
            let t = s.t + 60;
            s.advance(t);
            if s.phase == Phase::MatchEnd && s.matches == matches {
                break;
            }
        }
        eprintln!(
            "seed {seed}: winner {}, laps {:?}, {} ms, out {:?}",
            s.winner,
            s.race.lap,
            s.t - start,
            (0..6).map(|k| s.fig[2 * k].deaths).collect::<Vec<_>>()
        );

        wins += usize::from(s.winner == 0);
    }
    // (Of eight races against five bikes, as many as by chance would be
    // one or two: the player wins at least three. Of the sixteen of the
    // seeds 20 to 35 it won eight when this was written; who falls least
    // wins the rest.)
    assert!(wins >= 3, "the player won {wins} of 8");
}

#[test]
fn the_racing_line_and_the_grid_are_on_the_track() {
    let map = crate::maps::get(virveln());
    let g = map.ground();
    for w in LINE.iter() {
        assert!(g.fits(w.p, 0, crate::geo::STAND), "{:?}", w.p);
    }
    for p in GRID {
        assert_eq!(g.stand(p, M).z, 0, "{p:?}");
    }
    for gate in GATES {
        assert!(g.fits(gate.at, 0, crate::geo::STAND), "{:?}", gate.at);
        assert_eq!(g.stand(gate.at, M).z, 0, "{:?}", gate.at);
    }
    // A happening of the race's kinds is known to the page by number.
    assert_eq!(hap::RACE, 17);
}

#[test]
fn the_fullest_answer_of_a_race_has_room() {
    let (mut s, i) = racing(17, 1, 1);
    for f in s.fig.iter_mut() {
        f.name = [b'W'; crate::NAME];
        f.name_len = crate::NAME as u8;
    }
    for (k, n) in s.nades.iter_mut().enumerate() {
        *n = crate::nade::Nade {
            kind: crate::nade::HE,
            id: k as u16,
            fuse: i64::MAX - 1,
            ..crate::nade::Nade::NONE
        };
    }
    for (k, m) in s.mines.iter_mut().enumerate() {
        m.armed = 1;
        m.p = (k as i32 * M, 0, 0);
    }
    let until = s.t + 1_000;
    for c in s.clouds.iter_mut() {
        c.until = until;
    }
    for f in s.fires.iter_mut() {
        f.until = until;
    }
    for (k, o) in s.race.oil.iter_mut().enumerate() {
        *o = race::Oil {
            p: (k as i32, 0, 0),
            t: 0,
            until,
            by: 0,
        };
    }
    for k in 0..crate::HAPS as u8 {
        s.happened(hap::RACE, k, 1, 2, (3, 4, 5));
    }
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, i as u8, &mut buf);
    assert!(n > 0);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.fig.iter().filter(|f| f.present).count(), SLOTS);
    assert_eq!(w.n_mines, crate::nade::MINES, "every mine lies in the open");
    eprintln!(
        "the fullest answer of a race: {n} of {} bytes",
        wire::MAX_VIEW
    );
    assert!(n + 1_000 < wire::MAX_VIEW, "{n}");
}

#[test]
fn a_host_turns_a_race_into_another_game_and_back() {
    let mut s = State::new();
    s.open(18);
    let host = s.join_seat(b"Vard", Some(setup(1)), false, 2).unwrap();
    assert_eq!(host, 1);
    s.advance(FREEZE + 1_000);
    let out = Setup {
        mode: mode::OUT,
        ..Setup::DEFAULT
    };
    s.input(host, Input::Setup { seq: 1, setup: out });
    assert_eq!(s.setup.mode, mode::OUT);
    assert_eq!(s.present(), crate::SIDES);
    for (j, f) in s.fig.iter().enumerate().filter(|(_, f)| f.present) {
        assert_eq!(usize::from(f.team), j % 2);
        assert!(!f.riding());
    }
    s.advance(s.t + 2_000);
    s.input(
        host,
        Input::Setup {
            seq: 2,
            setup: setup(1),
        },
    );
    assert_eq!(s.setup.mode, mode::RACE);
    assert_eq!(s.present(), SLOTS);
    s.advance(s.t + FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    assert!(s.fig[0].riding() && !s.fig[1].riding());
    assert!(!s.fig[host].bot);
}

#[test]
fn oil_is_felt_along_the_whole_way_since_the_last_beat() {
    // A bike that was two and a half metres before the oil at one beat
    // and is as far past it at the next slips (granskning 0117, fynd 8):
    // at neither beat is it within the oil's reach.
    let (mut s, i) = racing(41, 1, 1);
    assert_eq!(i, 0);
    calm(&mut s);
    let b = s.fig[0].body(s.t);
    let o = (b.p.0, b.p.1, b.z);
    let past = (o.0 + 5 * M / 2, o.1);
    s.place(0, past, 16_384);
    s.race.was[0] = (o.0 - 5 * M / 2, o.1, o.2);
    s.race.oil[0] = race::Oil {
        p: o,
        t: s.t - 2_000,
        until: s.t + 20_000,
        by: 3,
    };
    assert!(s.race.slip[0].1 <= s.t);
    s.advance(s.t + race::BEAT + 1);
    assert!(s.race.slip[0].1 > s.t, "it slipped");
}

fn name_at(s: &State, i: usize) -> std::vec::Vec<u8> {
    s.fig[i].name[..usize::from(s.fig[i].name_len)].to_vec()
}

#[test]
fn the_two_on_every_bike_change_places_after_every_lap() {
    // The owner's wish: after every lap the rider sits behind and the one
    // behind rides; people and bots alike, and once a lap.
    let (mut s, me) = racing(42, 1, 1);
    let start = s.t;
    let mut seq = 0;
    let mut laps = [0u8; BIKES];
    let mut names: [_; BIKES] =
        core::array::from_fn(|k| (name_at(&s, 2 * k), name_at(&s, 2 * k + 1)));
    let mut swaps = 0;
    let matches = s.matches;
    while s.t < start + 10 * 60_000 && !(s.phase == Phase::MatchEnd && s.matches == matches) {
        person_rides(&mut s, me, &mut seq);
        let t = s.t + 100;
        s.advance(t);
        for k in 0..BIKES {
            let now = (name_at(&s, 2 * k), name_at(&s, 2 * k + 1));
            if s.race.lap[k] != laps[k] {
                assert_eq!(s.race.lap[k], laps[k] + 1, "bike {k}: one lap at a time");
                laps[k] = s.race.lap[k];
                if s.race.done[k] == NEVER {
                    assert_eq!(
                        now,
                        (names[k].1.clone(), names[k].0.clone()),
                        "bike {k} lap {}",
                        laps[k]
                    );
                    assert_eq!(s.seat_of(2 * k) == 2 * k + 1, laps[k] % 2 == 1);
                    swaps += 1;
                }
            } else {
                assert_eq!(now, names[k], "bike {k}: nobody moves between laps");
            }
            names[k] = now;
        }
    }
    assert!(swaps >= 6 * (LAPS as usize - 3), "{swaps} changes");
    // The person rode and sat behind in turn.
    assert_eq!(s.seat_of(me), me ^ usize::from(laps[0] % 2), "{laps:?}");
}

#[test]
fn nobody_gets_two_places_or_loses_one() {
    // Two people on two bikes, one who comes in in the middle of the race
    // and one who goes: after every beat each person the room's server
    // knows by a place sits in exactly one, its own name there, its moves
    // go to that place and its view says it.
    let (mut s, a) = racing(43, 1, 1);
    let b = s.join_seat(b"Tva", None, false, 2).unwrap();
    let start = s.t;
    let (mut sa, mut sb) = (0u16, 0u16);
    let mut people: std::vec::Vec<(usize, &[u8])> = std::vec![(a, b"Spelare"), (b, b"Tva")];
    let mut view = [0u8; wire::MAX_VIEW];
    let mut joined = false;
    while s.t < start + 150_000 {
        person_rides(&mut s, a, &mut sa);
        person_rides(&mut s, b, &mut sb);
        let t = s.t + 100;
        s.advance(t);
        if !joined && s.race.lap.iter().any(|&l| l >= 2) {
            joined = true;
            let c = s.join_seat(b"Tre", None, false, 0).unwrap();
            assert!(people.iter().all(|&(p, _)| p != c), "a place already taken");
            people.push((c, b"Tre"));
            s.leave(b);
            people.retain(|&(p, _)| p != b);
        }
        let mut seats = [false; SLOTS];
        for slot in 0..SLOTS {
            let i = s.seat_of(slot);
            assert!(!seats[i], "two in place {i}");
            seats[i] = true;
            // (Since Arena 34 a person may go over to another bike: the
            // map is no longer the same both ways, `slot_of` is its other
            // way.)
            assert_eq!(s.slot_of(i), slot, "the same both ways");
        }
        for &(p, name) in &people {
            let i = s.seat_of(p);
            assert!(s.fig[i].present && !s.fig[i].bot, "{p} lost its place");
            assert_eq!(name_at(&s, i), name, "{p} in place {i}");
            let others = (0..SLOTS).filter(|&j| name_at(&s, j) == name).count();
            assert_eq!(others, 1, "{name:?} in two places");
            let n = wire::write_view(&s, p as u8, &mut view);
            assert!(n > 2);
            assert_eq!(usize::from(view[1]), i, "{p}'s view");
        }
    }
    assert!(joined);
}

#[test]
fn for_half_a_second_after_the_change_nobody_on_the_bike_shoots_or_boosts() {
    let (mut s, _) = racing(44, 1, 1);
    calm(&mut s);
    s.race.boosts[0] = 3;
    s.race_swap(0, true);
    assert!(s.holds_fire_at(0) && s.holds_fire_at(1) && !s.holds_fire_at(2));
    s.race.asked |= 1;
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.race.boosts[0], 3, "no boost while they change places");
    s.advance(s.t + race::SWAP_HOLD);
    assert!(!s.holds_fire_at(0));
    s.race.asked |= 1;
    s.advance(s.t + race::BEAT + 1);
    assert_eq!(s.race.boosts[0], 2);
}
