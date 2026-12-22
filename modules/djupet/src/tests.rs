//! The fight's rules, step by step, without a picture.

use crate::sim::*;
use std::vec::Vec;

const DT: f32 = 1.0 / 60.0;

fn run(fight: &mut Fight, seconds: f32, mut ask: impl FnMut(&Fight) -> Ask) {
    for _ in 0..(seconds / DT) as u32 {
        let a = ask(fight);
        fight.step(DT, &a);
    }
}

/// Where to go, as the eye sees it, to walk along `d` on the deck.
fn seen(fight: &Fight, d: V2) -> V2 {
    let l = len(d).max(0.01);
    let (s, c) = (vy_sdk::math::sin(fight.eye), vy_sdk::math::cos(fight.eye));
    let d = [d[0] / l, d[1] / l];
    [d[0] * c - d[1] * s, d[0] * s + d[1] * c]
}

/// A player who does what a player should: keeps near, strikes when the
/// crab is open, and rolls out of what is red just before it comes.
fn plays_well(fight: &Fight) -> Ask {
    let (h, b) = (&fight.hero, &fight.boss);
    let mut ask = Ask::default();
    let to = sub(b.at, h.at);
    let far = len(to);
    let (warn, blow, _) = beats(b.act, b.angry);
    let left = warn - b.t;
    let across = [to[1], -to[0]];
    let danger = match b.act {
        Act::Slam { at, .. } => {
            let away = sub(h.at, at);
            ask.go = seen(fight, if len(away) > 0.3 { away } else { across });
            len(away) < SLAM + 0.3 && left < 0.3
        }
        Act::Sweep => {
            ask.go = seen(fight, [-to[0], -to[1]]);
            far < SWEEP + 0.4 && left < 0.45
        }
        Act::Rush { way } => {
            ask.go = seen(fight, [way[1], -way[0]]);
            left < 0.35 && b.t < warn + blow
        }
        Act::Stomp => {
            let r = WAVE.0 + WAVE.1 * (b.t - warn);
            ask.go = seen(fight, to);
            b.t > warn && (r - far).abs() < 1.6
        }
        _ => false,
    };
    ask.call = h.call >= 100.0;
    if danger {
        ask.roll = !matches!(h.doing, Doing::Roll(_));
        return ask;
    }
    let calm = b.t > warn + blow || matches!(b.act, Act::Prowl(_) | Act::Stunned(_) | Act::Roar);
    if calm || left > 0.75 {
        ask.go = if far > BODY + 1.2 {
            seen(fight, to)
        } else {
            [0.0; 2]
        };
        ask.strike = far < BODY + 1.6 && h.breath > 40.0;
    }
    ask
}

/// Who stands still is struck down; who plays well wins, in a time that is
/// a fight's.
#[test]
fn the_fight_can_be_lost_and_won() {
    let mut still = Fight::new();
    run(&mut still, 60.0, |_| Ask::default());
    assert!(still.lost());
    assert!(!still.won());

    let mut good = Fight::new();
    let mut took = 0.0;
    while !good.won() && !good.lost() && took < 300.0 {
        let a = plays_well(&good);
        good.step(DT, &a);
        took += DT;
    }
    std::eprintln!(
        "won {} after {took:.0} s, life {}",
        good.won(),
        good.hero.life
    );
    assert!(
        good.won(),
        "life {} left {}",
        good.hero.life,
        good.boss.life
    );
    assert!((40.0..200.0).contains(&took), "{took}");
}

/// The same steps give the same fight.
#[test]
fn the_same_steps_give_the_same_fight() {
    let one = || {
        let mut f = Fight::new();
        run(&mut f, 45.0, plays_well);
        (f.hero.at, f.boss.at, f.hero.life, f.boss.life, f.boss.acts)
    };
    assert_eq!(one(), one());
}

/// Nothing hurts in the middle of a roll, and the same blow hurts who
/// stands there.
#[test]
fn a_roll_goes_through_a_blow() {
    for rolls in [false, true] {
        let mut f = Fight::new();
        f.hero.at = [0.0, 0.0];
        f.boss.at = [0.0, 3.2];
        f.boss.act = Act::Slam {
            left: false,
            at: [0.0, 0.0],
        };
        f.boss.t = 0.0;
        let (warn, _, _) = beats(f.boss.act, false);
        run(&mut f, warn + 0.3, |f| Ask {
            // Towards it, so that he is still where it lands.
            go: [0.0, 0.0],
            roll: rolls && f.boss.t > warn - 0.12 && f.hero.doing == Doing::Stand,
            ..Ask::default()
        });
        assert_eq!(f.hero.life < HERO_LIFE, !rolls, "rolls: {rolls}");
    }
}

/// Both stay on the deck, and he is never inside the crab unless he rolls.
#[test]
fn no_one_leaves_the_deck() {
    let mut f = Fight::new();
    for i in 0..9000u32 {
        let a = Ask {
            go: [
                vy_sdk::math::sin(0.013 * i as f32),
                vy_sdk::math::cos(0.021 * i as f32),
            ],
            strike: i % 37 == 0,
            roll: i % 91 == 0,
            call: true,
        };
        f.hero.life = HERO_LIFE;
        f.step(DT, &a);
        assert!(len(f.hero.at) <= ARENA && len(f.boss.at) <= ARENA);
        assert!(f.hero.at.iter().chain(&f.boss.at).all(|v| v.is_finite()));
        if !matches!(f.hero.doing, Doing::Roll(_)) && !f.won() {
            assert!(len(sub(f.hero.at, f.boss.at)) > BODY - 0.35);
        }
    }
}

/// The whale comes only when it is called and the blade has struck enough,
/// and leaves the crab stunned.
#[test]
fn the_whale_must_be_earned() {
    let mut f = Fight::new();
    run(&mut f, 0.5, |_| Ask {
        call: true,
        ..Ask::default()
    });
    assert!(f.whale.is_none());
    f.hero.call = 100.0;
    let before = f.boss.life;
    f.step(
        DT,
        &Ask {
            call: true,
            ..Ask::default()
        },
    );
    assert!(f.whale.is_some());
    run(&mut f, WHALE_STRIKES + 0.1, |_| Ask::default());
    assert!(matches!(f.boss.act, Act::Stunned(_)));
    assert!(f.boss.life < before);
    run(&mut f, WHALE, |_| Ask::default());
    assert!(f.whale.is_none());
}

/// Half its life gone, it roars once and is quicker after.
#[test]
fn half_its_life_gone_it_is_angry() {
    let mut f = Fight::new();
    f.boss.life = 0.49 * BOSS_LIFE;
    let mut acts: Vec<Act> = Vec::new();
    run(&mut f, 30.0, |f| {
        if acts.last() != Some(&f.boss.act) {
            acts.push(f.boss.act);
        }
        Ask::default()
    });
    assert_eq!(acts.iter().filter(|a| **a == Act::Roar).count(), 1);
    assert!(beats(Act::Sweep, true).0 < beats(Act::Sweep, false).0);
}
