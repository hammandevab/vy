//! Granskning 0097 (Arena 24, grenen smasaker): the rules' side of the
//! branch, tried by someone who did not write it: the bots that give up a
//! place, and the fireball and the gas not thrown near their own team.

use crate::faction::{BARBARIANS, CHEMISTS, MAGES};
use crate::geo::{M, STAND};
use crate::maps::MAPS;
use crate::{hap, mode, shot, Phase, Setup, State, FREEZE, SLOTS};

fn map(name: &str) -> u8 {
    MAPS.iter().position(|m| m.name == name).unwrap() as u8
}

/// A room on Kanalen of one player and bots of level 1, the round on: a
/// bot of the player's team of faction `fac`, one of the other team of
/// barbarians, and another of the bot's team. Nobody else stands, and
/// the other two do nothing.
fn three(fac: u8) -> (State, usize, usize, usize) {
    let mut s = State::new();
    s.open(97);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::OUT,
                map: map("Kanalen"),
                bots: 1,
                fill: true,
                takeover: false,
            }),
        )
        .unwrap();
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    let mine = s.fig[me].team;
    let ours: Vec<usize> = (0..SLOTS)
        .filter(|&j| j != me && s.fig[j].present && s.fig[j].bot && s.fig[j].team == mine)
        .collect();
    let (bot, mate) = (ours[0], ours[1]);
    let foe = (0..SLOTS)
        .find(|&j| s.fig[j].present && s.fig[j].team != mine)
        .unwrap();
    s.faction[usize::from(mine)] = fac;
    s.faction[usize::from(1 - mine)] = BARBARIANS;
    for j in 0..SLOTS {
        if j != bot {
            s.fig[j].mind.think_at = i64::MAX;
            s.fig[j].trigger = false;
        }
        if j != bot && j != foe && j != mate {
            s.fig[j].alive = false;
        }
    }
    (s, bot, foe, mate)
}

/// Three open places on the ground: `a`, `b` a distance `far` from it
/// with nothing between, and `c` `side` to one side of `b`.
fn lane(s: &State, far: i32, side: i32) -> (At, At, At) {
    let g = s.ground();
    let m = s.the_map();
    let open = |q: (i32, i32)| g.stand(q, 0).z == 0 && g.fits(q, 0, STAND);
    let at = |q: (i32, i32), z: i32| (i64::from(q.0), i64::from(q.1), i64::from(z));
    for x in (-m.hx + 3 * M..m.hx - far - 3 * M).step_by((M / 2) as usize) {
        for y in (-m.hy + 5 * M..m.hy - 5 * M).step_by((M / 2) as usize) {
            let (a, b, c) = ((x, y), (x + far, y), (x + far, y + side));
            if !(open(a) && open(b) && open(c)) {
                continue;
            }
            let free = [-M, 0, M].iter().all(|&o| {
                [M / 2, M, 3 * M / 2, 2 * M].iter().all(|&z| {
                    shot::clear(&g, at((a.0, a.1 + o), z), at((b.0, b.1 + o), z))
                        && shot::clear(&g, at(b, z), at(c, z))
                })
            });
            if free {
                return (a, b, c);
            }
        }
    }
    panic!("no open lane of {far}");
}

/// A place on the ground.
type At = (i32, i32);

/// Bot `bot` at `a` facing the foe at `b`, `mate` at `c` (or nowhere), its
/// ability ready: whether it uses the ability within a second and a half,
/// and what the bot took from it.
fn uses(
    mut s: State,
    (bot, foe, mate): (usize, usize, usize),
    (a, b, c): (At, At, Option<At>),
) -> (bool, u8) {
    let face = crate::trig::yaw_of(i64::from(b.0 - a.0), i64::from(b.1 - a.1));
    s.place(bot, a, face);
    s.place(foe, b, 0);
    match c {
        Some(c) => s.place(mate, c, 0),
        None => s.fig[mate].alive = false,
    }
    let hp = s.fig[bot].hp;
    s.fig[bot].ability_ready = s.t;
    let from = s.hap_seq;
    let end = s.t + 1_500;
    while s.t < end {
        s.place(foe, b, 0);
        if let Some(c) = c {
            s.place(mate, c, 0);
        }
        s.fig[bot].mind.think_at = s.fig[bot].mind.think_at.min(s.t + 1);
        s.advance(s.t + 20);
    }
    let used = (from..s.hap_seq)
        .map(|k| s.haps[k as usize % crate::HAPS])
        .any(|h| h.kind == hap::ABILITY && usize::from(h.a) == bot);
    (used, hp - s.fig[bot].hp.min(hp))
}

// ---- fynd 4: the gas is held back for a mate it cannot harm -----------------

/// A chemist's gas harms only those of the other team
/// (`State::fire_beat`: `g.team == c.team` is passed over), and it is
/// thrown as a smoke grenade, not on a line it stops on. Since the branch
/// a chemist bot does not throw it when one of its own team stands within
/// 4 m of the foe or near the line to it, as for the fireball, which does
/// harm its own: in a fight, where a mate is near the foe more often than
/// not, the chemists' bots use their ability less, for nothing.
#[test]
fn review_0097_a_chemist_bot_throws_its_gas_with_a_mate_by_the_foe() {
    let (s, bot, foe, mate) = three(CHEMISTS);
    let (a, b, c) = lane(&s, 10 * M, 2 * M);
    let who = (bot, foe, mate);
    // Alone with the foe it throws the gas: the scene works.
    assert!(uses(s.clone(), who, (a, b, None)).0, "alone with the foe");
    // With a mate two metres from the foe it should too.
    assert!(
        uses(s, who, (a, b, Some(c))).0,
        "a mate two metres from the foe, whom the gas does not harm"
    );
}

/// For the fireball the branch's check holds: a mage bot does not throw
/// it at a foe with one of its own team two metres off it, and does
/// alone.
#[test]
fn review_0097_a_mage_bot_holds_its_fireball_with_a_mate_by_the_foe() {
    let (s, bot, foe, mate) = three(MAGES);
    let (a, b, c) = lane(&s, 10 * M, 2 * M);
    let who = (bot, foe, mate);
    assert!(uses(s.clone(), who, (a, b, None)).0, "alone with the foe");
    assert!(!uses(s, who, (a, b, Some(c))).0, "a mate by the foe");
}

// ---- fynd 3: the mage bot's own fireball ----------------------------------

/// The branch keeps a mage bot from throwing a fireball where one of its
/// own team would be in the burst, but not where the bot itself is: the
/// check leaves the bot out (`k != i`). A fireball stops at the first
/// figure it meets and harms everyone within 2.5 m, its thrower in full
/// (`own` is false for the thrower), and leaves a fire. A mage bot that
/// meets a foe a step and a half off throws it all the same and burns
/// itself.
#[test]
fn review_0097_a_mage_bot_does_not_throw_its_fireball_into_its_own_face() {
    let (s, bot, foe, mate) = three(MAGES);
    let (a, b, _) = lane(&s, 3 * M / 2, 2 * M);
    let (used, took) = uses(s, (bot, foe, mate), (a, b, None));
    assert!(
        !(used && took > 0),
        "the bot threw the fireball at a foe 1.5 m off and took {took} of it"
    );
}

// ---- what holds: the engine without ticks ---------------------------------

/// The engine without ticks is the definition also with bots that give
/// up a place they get no nearer to (`bot::no_headway`), which reads the
/// time between two of a bot's thoughts: where everyone is on their own
/// on Staden, with the two chances the branch's test uses, run by
/// `advance` and by `advance_by_ticks` the room is the same every quarter
/// of a second for two minutes, and bots did give up in it.
#[test]
fn review_0097_the_engine_is_the_definition_with_bots_that_give_up() {
    let staden = crate::maps::for_game(mode::LAST)
        .find(|&k| MAPS[usize::from(k)].name == "Staden")
        .unwrap();
    let mut gave_up = 0;
    for seed in [7u64, 38] {
        let mut slow = State::new();
        slow.open(seed);
        slow.join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: staden,
                bots: 1,
                fill: true,
                takeover: false,
            }),
        )
        .unwrap();
        let mut fast = slow.clone();
        let mut t = slow.t;
        let end = t + 120_000;
        let mut seen = [0i64; SLOTS];
        while t < end {
            t += 250;
            slow.advance_by_ticks(t);
            fast.advance(t);
            assert_eq!(slow, fast, "seed {seed}, at {t}");
            for (j, f) in slow.fig.iter().enumerate() {
                if f.mind.gave_up_until > seen[j] {
                    seen[j] = f.mind.gave_up_until;
                    gave_up += 1;
                }
            }
        }
    }
    std::println!("{gave_up} times a bot gave up");
    assert!(gave_up >= 3, "{gave_up} times a bot gave up");
}
