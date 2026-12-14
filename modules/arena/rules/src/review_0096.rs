//! Granskning 0096 (Arena 23): the factions, their gifts and their
//! abilities, tried by someone who did not write them.

use crate::faction::{self, BARBARIANS, CHEMISTS, CYBORGS, INFILTRATORS, MAGES};
use crate::geo::{M, STAND};
use crate::maps::MAPS;
use crate::{
    hap, mix, mode, nade, shot, trig, wire, Input, Phase, Setup, State, FREEZE, FULL, SLOTS,
};

struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

fn kanalen() -> u8 {
    MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8
}

fn setup(game: u8, fill: bool, takeover: bool) -> Setup {
    Setup {
        mode: game,
        map: kanalen(),
        bots: 1,
        fill,
        takeover,
    }
}

/// A room on Kanalen with four people and no bots, the round on, the
/// first team of faction `a` and the second of `b`, every ability
/// ready: the first person.
fn people(a: u8, b: u8) -> (State, usize) {
    let mut s = State::new();
    s.open(96);
    let me = s
        .join_with(b"Prov", Some(setup(mode::OUT, false, false)))
        .unwrap();
    for name in [b"Bo", b"Cy", b"Di"] {
        s.join(name).unwrap();
    }
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    let team = usize::from(s.fig[me].team);
    s.faction[team] = a;
    s.faction[1 - team] = b;
    let now = s.t;
    for f in s.fig.iter_mut() {
        f.ability_ready = now;
    }
    (s, me)
}

// ---- fynd 2: one who comes in during the freeze ----------------------------

/// A player who comes into a room while a round's freeze is on stands in
/// that round at once (`State::seat`). It should stand there as the
/// others of its faction do: a barbarian with 125, a cyborg in armour and
/// helmet, and its ability ready when the play begins. It gets 100,
/// nothing on, and an ability that is never ready that round.
#[test]
fn review_0096_one_who_comes_in_during_the_freeze_has_its_faction_s_gifts() {
    let mut s = State::new();
    s.open(96);
    let me = s
        .join_with(b"Prov", Some(setup(mode::OUT, true, false)))
        .unwrap();
    assert_eq!(s.phase, Phase::Freeze);
    // The teams' factions as the match drew them, whatever they are, and
    // then the two this test is about.
    let mine = s.fig[me].team;
    s.faction[usize::from(mine)] = BARBARIANS;
    s.faction[usize::from(1 - mine)] = CYBORGS;
    s.start_round();
    let begins = s.round_t0 + FREEZE;
    s.advance(s.t + 1_000);
    // Two friends come in a second into the freeze, one to each team, each
    // in a bot's place.
    let bo = s.join(b"Bo").unwrap();
    let cy = s.join(b"Cy").unwrap();
    let (barbarian, cyborg) = if s.fig[bo].team == mine {
        (bo, cy)
    } else {
        (cy, bo)
    };
    assert_eq!(s.fig[barbarian].team, mine);
    assert_ne!(s.fig[cyborg].team, mine);
    assert!(s.fig[barbarian].alive && s.fig[cyborg].alive);
    // The bots that were there when the round began have it all.
    let bot_of = |s: &State, team: u8| {
        (0..SLOTS)
            .find(|&j| s.fig[j].present && s.fig[j].bot && s.fig[j].team == team)
            .unwrap()
    };
    assert_eq!(
        s.fig[bot_of(&s, mine)].hp,
        crate::faction::full(crate::faction::BARBARIANS)
    );
    let b = bot_of(&s, 1 - mine);
    assert_eq!((s.fig[b].armour, s.fig[b].helmet), (FULL, true));
    // The two who came in do not.
    let got = |s: &State, i: usize| {
        (
            s.fig[i].hp,
            s.fig[i].armour,
            s.fig[i].helmet,
            s.fig[i].ability_ready,
        )
    };
    assert_eq!(
        (got(&s, barbarian), got(&s, cyborg)),
        (
            (
                crate::faction::full(crate::faction::BARBARIANS),
                0,
                false,
                begins
            ),
            (FULL, FULL, true, begins)
        ),
        "(hp, armour, helmet, ability ready) of the barbarian and the cyborg who came in"
    );
}

// ---- fynd 3: the aim the ability is used with ------------------------------

/// The fireball and the gas go the way the figure faced in the room when
/// the ability came in. The page's question carries its aim, but the room
/// takes a question's moves before its aim (`wire::read_ask`), and
/// `Input::Ability` has no aim of its own as `Input::Shot` has: what flies
/// goes the way the player looked when the page asked before, a round
/// trip earlier. Here the player has turned about since.
#[test]
fn review_0096_the_fireball_and_the_gas_go_the_way_the_player_looked_when_it_pressed() {
    for (fac, kind) in [(MAGES, nade::FIREBALL), (CHEMISTS, nade::GAS)] {
        let (mut s, me) = people(fac, if fac == MAGES { BARBARIANS } else { MAGES });
        // The room last heard the player look east; it looks west now,
        // and presses X.
        s.fig[me].yaw = 16_384;
        s.fig[me].pitch = 0;
        let mut q = [0u8; wire::MAX_ASK];
        // (Efter granskningen: the press carries the aim it was made with.)
        let press = Input::Ability {
            seq: 7,
            yaw: 49_152,
            pitch: 0,
        };
        let n = wire::write_ask((49_152, 0), &[press], &mut q);
        assert!(wire::read_ask(&q[..n], |i| s.input(me, i)));
        assert_eq!(s.fig[me].yaw, 49_152, "the room has the new aim");
        let flying = s
            .nades
            .iter()
            .find(|g| g.kind == kind && usize::from(g.by) == me)
            .expect("it was thrown");
        let west = trig::dir(49_152, 0).0;
        assert!(west < 0);
        assert!(
            flying.v.0 < 0,
            "faction {fac}: thrown east (v {:?}), the way the player looked a question before",
            flying.v
        );
    }
}

// ---- fynd 1: a bot and the scan ---------------------------------------------

/// Two places on the floor of `s`'s map, `span` apart along x or y, with
/// a wall between them from the floor to over the head, and some way to
/// either side.
fn walled(s: &State, span: i32) -> ((i32, i32), (i32, i32)) {
    let g = s.ground();
    let m = s.the_map();
    let open = |q: (i32, i32)| g.stand(q, 0).z == 0 && g.fits(q, 0, STAND);
    let at = |q: (i32, i32), z: i32| (i64::from(q.0), i64::from(q.1), i64::from(z));
    for x in (-m.hx + 3 * M..m.hx - 7 * M).step_by((M / 2) as usize) {
        for y in (-m.hy + 3 * M..m.hy - 7 * M).step_by((M / 2) as usize) {
            for (dx, dy) in [(span, 0), (0, span)] {
                let (a, b) = ((x, y), (x + dx, y + dy));
                if !(open(a) && open(b)) {
                    continue;
                }
                let blocked = [-M, 0, M].iter().all(|&o| {
                    let (a, b) = if dx == 0 {
                        ((a.0 + o, a.1), (b.0 + o, b.1))
                    } else {
                        ((a.0, a.1 + o), (b.0, b.1 + o))
                    };
                    [M / 10, M / 4, M / 2, M, 3 * M / 2, 2 * M]
                        .iter()
                        .all(|&z| !shot::clear(&g, at(a, z), at(b, z)))
                });
                if blocked {
                    return (a, b);
                }
            }
        }
    }
    panic!("no two places with a wall between");
}

/// A cyborg bot whose team's scan shows it one of the other team behind
/// a wall "sees" it (`bot::sees_figure`) and so does everything it does
/// with a foe it sees: turns to it, stands or steps aside, and fires at
/// it, into the wall. Without the scan it does not fire.
#[test]
fn review_0096_a_bot_does_not_fire_into_a_wall_at_one_it_knows_of_by_the_scan() {
    let mut s = State::new();
    s.open(96);
    let me = s
        .join_with(b"Prov", Some(setup(mode::OUT, true, false)))
        .unwrap();
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    let mine = s.fig[me].team;
    let bot = (0..SLOTS)
        .find(|&j| s.fig[j].present && s.fig[j].bot && s.fig[j].team == mine)
        .unwrap();
    let foe = (0..SLOTS)
        .find(|&j| s.fig[j].present && s.fig[j].team != mine)
        .unwrap();
    s.faction[usize::from(mine)] = CYBORGS;
    s.faction[usize::from(1 - mine)] = BARBARIANS;
    // Nobody else in it: the others stand still, far from the two.
    for j in 0..SLOTS {
        if j != bot && j != foe {
            s.fig[j].mind.think_at = i64::MAX;
            s.fig[j].trigger = false;
            s.fig[j].alive = false;
        }
    }
    s.fig[foe].mind.think_at = i64::MAX;
    s.fig[foe].trigger = false;
    let (a, b) = walled(&s, 4 * M);
    let face = trig::yaw_of(i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    s.place(bot, a, face);
    s.place(foe, b, 0);
    let g = s.ground();
    let eye = shot::eye_of(&shot::shown(&g, &s.fig[bot].body(s.t)));
    let there = shot::shown(&g, &s.fig[foe].body(s.t));
    assert!(!shot::clear(&g, eye, shot::chest_of(&there)));
    assert!(!shot::clear(&g, eye, shot::head_of(&there)));
    // The bot's shots since hap `from`, and how many of them went
    // through the wall into the other.
    let shots = |s: &State, from: u32| {
        let mine = (from..s.hap_seq)
            .map(|k| s.haps[k as usize % crate::HAPS])
            .filter(|h| h.kind == hap::SHOT && usize::from(h.a) == bot);
        let hit = mine.clone().filter(|h| usize::from(h.b) == foe).count();
        (mine.count(), hit)
    };
    // A second and a half facing the wall, the other behind it: once
    // without a scan and once with one.
    let mut fired = [(0usize, 0usize); 2];
    for (k, scan) in [false, true].into_iter().enumerate() {
        let from = s.hap_seq;
        let end = s.t + 1_500;
        if scan {
            s.fig[foe].scanned_until = end;
        }
        // It has fought nobody: nothing to fire at where one was.
        let m = &mut s.fig[bot].mind;
        (m.foe, m.lead_t, m.burst) = (crate::NOBODY, 0, 0);
        s.fig[bot].trigger = false;
        let mut yaw = face;
        while s.t < end {
            s.place(bot, a, yaw);
            s.place(foe, b, 0);
            s.fig[bot].mind.think_at = s.fig[bot].mind.think_at.min(s.t + 1);
            s.advance(s.t + 20);
            yaw = s.fig[bot].yaw;
        }
        fired[k] = shots(&s, from);
    }
    assert_eq!(fired[0], (0, 0), "without the scan");
    assert_eq!(
        fired[1],
        (0, 0),
        "(shots, and of them through the wall into the other) in the scan's 1.5 s"
    );
}

// ---- fynd 5: gas through a wall ------------------------------------------

/// A chemist's gas harms those of the other team whose chest is within
/// the cloud's reach of its middle (`State::fire_beat`), and asks no wall:
/// one on the other side of a wall from where the gas came down, 2.5 m
/// off, is harmed as one beside it. Napalm burns only on its own side of
/// a wall since granskning 0075 (`Fire::reaches`), and a burst harms only
/// those it reaches (`shot::clear`).
#[test]
fn review_0096_gas_does_not_harm_through_a_wall() {
    let (mut s, me) = people(CHEMISTS, BARBARIANS);
    let mine = s.fig[me].team;
    let foe = (0..SLOTS)
        .find(|&j| s.fig[j].present && s.fig[j].team != mine)
        .unwrap();
    let (a, b) = walled(&s, 5 * M / 2);
    // The others far off.
    for j in 0..SLOTS {
        if j != foe && s.fig[j].present {
            s.place(j, (a.0 - 6 * M, a.1 - 6 * M), 0);
        }
    }
    s.place(foe, b, 0);
    let now = s.t;
    s.clouds[0] = nade::Cloud {
        p: (a.0, a.1, nade::CLOUD_UP),
        t0: now,
        until: now + nade::GAS_MS,
        gas: true,
        by: me as u8,
        team: mine,
    };
    s.fire_at = now + nade::FIRE_BEAT;
    let chest = shot::chest_of(&s.fig[foe].body(now));
    let o = (i64::from(a.0), i64::from(a.1), i64::from(nade::CLOUD_UP));
    let d = (chest.0 - o.0, chest.1 - o.1, chest.2 - o.2);
    let apart = crate::geo::isqrt(d.0 * d.0 + d.1 * d.1 + d.2 * d.2);
    assert!(apart < i64::from(nade::CLOUD_R), "within the cloud's reach");
    assert!(!shot::clear(&s.ground(), o, chest), "behind a wall");
    let hp = s.fig[foe].hp;
    s.advance(now + 2_000);
    assert_eq!(s.fig[foe].hp, hp, "harmed through the wall");
}

// ---- fynd 7: taking over a bot -----------------------------------------------

/// A player who is out and takes over a bot of its team gets the bot's
/// body, health, armour and weapons (`State::take_over`), but not what
/// the factions' abilities did to it: a bot shown by the other team's
/// scan is hidden once a player has it, and one a war cry made tougher is
/// not, while the player's own from its last life go on.
#[test]
fn review_0096_one_who_takes_over_a_bot_has_what_the_abilities_did_to_it() {
    let mut s = State::new();
    s.open(96);
    let me = s
        .join_with(b"Prov", Some(setup(mode::OUT, true, true)))
        .unwrap();
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    let mine = s.fig[me].team;
    s.faction[usize::from(mine)] = BARBARIANS;
    s.faction[usize::from(1 - mine)] = CYBORGS;
    let bot = (0..SLOTS)
        .find(|&j| s.fig[j].present && s.fig[j].bot && s.fig[j].team == mine)
        .unwrap();
    let now = s.t;
    // The player is out; the bot is shown by the scan, and tougher.
    s.fig[me].alive = false;
    s.fig[me].hp = 0;
    s.fig[bot].scanned_until = now + 2_500;
    s.fig[bot].tough_until = now + 4_000;
    s.input(
        me,
        Input::Take {
            seq: 1,
            slot: bot as u8,
        },
    );
    assert!(s.fig[me].alive, "it took over the bot");
    assert_eq!(
        (s.fig[me].scanned_until, s.fig[me].tough_until),
        (now + 2_500, now + 4_000)
    );
}

// ---- what holds ------------------------------------------------------------

/// The engine without ticks is the definition also when a player uses
/// its ability, at any moment, with every faction on either side, in both
/// games of two teams, with bots of every faction using theirs: run by
/// `advance` and by `advance_by_ticks` the room is the same every tenth
/// of a second, the player's questions coming at the same moments.
#[test]
fn review_0096_the_engine_is_the_definition_with_the_player_s_ability() {
    let mut dice = Dice(96);
    let mut abilities = [0usize; faction::COUNT as usize];
    for (k, game) in [mode::OUT, mode::ZONES, mode::OUT, mode::ZONES, mode::OUT]
        .into_iter()
        .enumerate()
    {
        let a = k as u8;
        let b = (a + 1 + (k as u8 % 4)) % faction::COUNT;
        let map = MAPS
            .iter()
            .enumerate()
            .find(|(_, m)| m.plays(game))
            .map(|(i, _)| i as u8)
            .unwrap();
        let mut slow = State::new();
        slow.open(960 + k as u64);
        let me = slow
            .join_with(
                b"Prov",
                Some(Setup {
                    mode: game,
                    map,
                    bots: 2,
                    fill: true,
                    takeover: true,
                }),
            )
            .unwrap();
        slow.faction = [a, b];
        slow.start_round();
        let mut fast = slow.clone();
        let mut t = slow.t;
        let end = t + FREEZE + 45_000;
        let mut seq = 1u16;
        while t < end {
            t += 100;
            let mut inputs: Vec<Input> = Vec::new();
            let at = t - dice.below(60) as i64;
            match dice.below(10) {
                0 | 1 => inputs.push(Input::Ability {
                    seq,
                    yaw: dice.below(65_536) as u16,
                    pitch: 0,
                }),
                2 => inputs.push(Input::Shot {
                    seq,
                    t: at,
                    yaw: dice.below(65_536) as u16,
                    pitch: 0,
                    force: 0,
                }),
                3 | 4 => inputs.push(Input::Move {
                    seq,
                    t: at,
                    dir: dice.below(256) as u8,
                    moving: dice.below(3) != 0,
                    walking: false,
                    duck: false,
                    jump: dice.below(8) == 0,
                    sprint: false,
                    slide: false,
                }),
                5 => inputs.push(Input::Aim {
                    yaw: dice.below(65_536) as u16,
                    pitch: (dice.below(4_000) as i16) - 2_000,
                }),
                _ => {}
            }
            seq = seq.wrapping_add(1);
            for s in [&mut slow, &mut fast] {
                for &i in &inputs {
                    s.input(me, i);
                }
            }
            slow.advance_by_ticks(t);
            fast.advance(t);
            assert_eq!(slow, fast, "{game}, {a} against {b}, at {t}");
        }
        for h in slow.haps.iter().filter(|h| h.kind == hap::ABILITY) {
            abilities[usize::from(h.b).min(4)] += 1;
        }
    }
    // Every faction's ability was used in the rooms' last haps.
    assert!(abilities.iter().all(|&n| n > 0), "{abilities:?}");
}

/// What the factions add to the answer reads back as the room has it:
/// the teams' factions, when the player's ability is ready, what the
/// abilities do to each figure, and which clouds are gas and whose; and
/// an answer cut anywhere is not read.
#[test]
fn review_0096_what_the_factions_add_reads_back_as_it_was_written() {
    let (mut s, me) = people(CHEMISTS, INFILTRATORS);
    let now = s.t;
    s.fig[me].ability_ready = now + 12_345;
    let mut dice = Dice(7);
    for j in 0..SLOTS {
        let f = &mut s.fig[j];
        f.ability_t = now - dice.below(9_000) as i64;
        f.tough_until = now + dice.below(4_000) as i64 - 2_000;
        f.scanned_until = now + dice.below(4_000) as i64 - 2_000;
    }
    for (k, c) in s.clouds.iter_mut().enumerate() {
        *c = nade::Cloud {
            p: (k as i32 * M, -(k as i32) * M, M),
            t0: now - 100,
            until: now + 5_000,
            gas: k % 2 == 1,
            by: k as u8,
            team: (k / 2 % 2) as u8,
        };
    }
    let mut buf = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut buf);
    let w = wire::read_view(&buf[..n]).unwrap();
    assert_eq!(w.faction, s.faction);
    assert_eq!(w.mine.ability_ready, now + 12_345);
    for j in 0..SLOTS {
        if !s.fig[j].present {
            continue;
        }
        let f = &s.fig[j];
        let want = if s.shadowed(j) { wire::fx::SHADOW } else { 0 }
            | if now < f.tough_until {
                wire::fx::TOUGH
            } else {
                0
            }
            | if now < f.scanned_until {
                wire::fx::SCANNED
            } else {
                0
            };
        assert_eq!(w.fig[j].fx, want, "figure {j}");
    }
    for (k, c) in s.clouds.iter().enumerate() {
        assert_eq!((w.clouds[k].gas, w.clouds[k].team), (c.gas, c.team));
    }
    for cut in 0..n {
        assert!(wire::read_view(&buf[..cut]).is_none(), "cut at {cut}");
    }
}
