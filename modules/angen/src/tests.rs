//! The meadow's rules, step by step, without a picture.

use crate::sim::*;

const DT: f32 = 1.0 / 60.0;

/// A player who does what a player should: rolls away from what goes red,
/// strikes what is near, then the heart, and calls the bear when he can.
fn plays_well(f: &Fight) -> Ask {
    let h = &f.hero;
    let mut ask = Ask {
        call: h.call >= 100.0,
        ..Ask::default()
    };
    let unit = |d: V2| {
        let l = len(d).max(0.01);
        [d[0] / l, d[1] / l]
    };
    let thorn = f
        .thorns
        .iter()
        .find(|t| (0.35..THORN_WARN).contains(&t.t) && len(sub(h.at, t.at)) < THORN_WIDE + 0.3)
        .map(|t| t.at);
    let claw = f
        .shades
        .iter()
        .find(|s| s.does == Does::Warns && s.t > WARN - 0.22 && len(sub(h.at, s.at)) < REACH + 0.4)
        .map(|s| s.at);
    if let Some(from) = claw.or(thorn) {
        let d = unit(sub(h.at, from));
        // Aside, and in over the meadow.
        let side = if d[1] * h.at[0] - d[0] * h.at[1] > 0.0 {
            [-d[1], d[0]]
        } else {
            [d[1], -d[0]]
        };
        ask.go = unit(add(side, d, 0.6));
        ask.roll = !matches!(h.doing, Doing::Roll(_));
        return ask;
    }
    let near = f
        .shades
        .iter()
        .filter(|s| !matches!(s.does, Does::Goes | Does::Rises))
        .map(|s| sub(s.at, h.at))
        .min_by(|a, b| len(*a).total_cmp(&len(*b)))
        .filter(|d| len(*d) < 4.5);
    let heart = f.goal().map(|g| sub(f.hearts[g].at, h.at));
    let rim = if near.is_some() { 0.0 } else { HEART_WIDE };
    if let Some(d) = near.or(heart) {
        let l = len(d) - rim;
        if l > BLADE - 0.5 {
            ask.go = unit(d);
        }
        ask.strike = l < BLADE + 0.3 && h.breath > 25.0;
    }
    ask
}

/// Who stands still by a heart falls; who plays well makes the whole
/// meadow bloom, in a time that is a fight's.
#[test]
fn the_meadow_can_be_lost_and_saved() {
    let mut still = Fight::new();
    still.hero.at = [-3.0, -1.0];
    for _ in 0..(120.0 / DT) as u32 {
        still.step(DT, &Ask::default());
    }
    assert!(still.lost() && !still.won());
    assert_eq!(still.left(), 3, "the bear alone beats no heart");

    let mut good = Fight::new();
    let mut most = 0;
    while !good.won() && !good.lost() && good.time < 400.0 {
        let ask = plays_well(&good);
        good.step(DT, &ask);
        most = most.max(good.shades.len());
    }
    assert!(
        good.won(),
        "fell at {:.0} s, {} left",
        good.time,
        good.left()
    );
    assert!((35.0..240.0).contains(&good.time), "{}", good.time);
    assert!(most >= 7, "{most}");
}

/// Nobody walks through a heart or out of the meadow, and no more strike
/// at once than there are turns.
#[test]
fn everyone_keeps_to_the_meadow() {
    let mut f = Fight::new();
    while !f.won() && !f.lost() && f.time < 400.0 {
        let ask = plays_well(&f);
        f.step(DT, &ask);
        let strike = f
            .shades
            .iter()
            .filter(|s| matches!(s.does, Does::Warns | Does::Strikes))
            .count();
        assert!(strike <= 3, "{strike}");
        assert!(f.shades.len() <= MOST + 12);
        let everyone = f
            .shades
            .iter()
            .filter(|s| s.does != Does::Goes)
            .map(|s| s.at)
            .chain([f.hero.at, f.bear.at]);
        for at in everyone {
            assert!(len(at) <= MEADOW + 0.01, "{at:?}");
            for h in f.hearts.iter().filter(|h| h.gone.is_none()) {
                assert!(len(sub(at, h.at)) >= HEART_WIDE, "{at:?}");
            }
        }
    }
}

/// The bear follows him, comes when he calls and is thrown back from a
/// heart it strikes; the call costs all he has gathered.
#[test]
fn the_bear_follows_and_rushes() {
    let mut f = Fight::new();
    let on = Ask {
        go: [0.0, 1.0],
        ..Ask::default()
    };
    for _ in 0..(1.6 / DT) as u32 {
        f.step(DT, &on);
    }
    assert!(len(sub(f.bear.at, f.hero.at)) < 5.0, "{:?}", f.bear.at);
    let call = Ask {
        call: true,
        ..Ask::default()
    };
    f.step(DT, &call);
    assert!(!matches!(f.bear.does, Bears::Rushes(_)), "60 is not enough");
    f.hero.call = 100.0;
    f.step(DT, &call);
    assert!(matches!(f.bear.does, Bears::Rushes(_)));
    assert_eq!(f.hero.call, 0.0);
    for _ in 0..(1.6 / DT) as u32 {
        f.step(DT, &Ask::default());
    }
    assert!(f.hearts[0].life < HEART_LIFE, "{:?}", f.hearts[0]);
}

/// Round a heart the meadow is withered, and when it is beaten the bloom
/// goes out from it until nothing is.
#[test]
fn the_meadow_blooms_again() {
    let mut f = Fight::new();
    let at = f.hearts[0].at;
    let by = [at[0] + 4.0, at[1]];
    assert_eq!(f.withered(at).0, 1.0);
    assert_eq!(f.withered([0.0, -17.0]), (0.0, 0.0));
    f.hearts[0].life = 0.5;
    f.hero.at = [at[0], at[1] - 3.0];
    f.hero.yaw = 0.0;
    let strike = Ask {
        strike: true,
        ..Ask::default()
    };
    while f.left() == 3 {
        f.step(DT, &strike);
        assert!(f.time < 3.0);
    }
    assert_eq!(f.goal(), Some(1));
    for _ in 0..(0.9 / DT) as u32 {
        f.step(DT, &Ask::default());
    }
    let (dry, fresh) = f.withered(by);
    assert!(dry == 0.0 && fresh > 0.0, "{dry} {fresh}");
    for _ in 0..(3.0 / DT) as u32 {
        f.step(DT, &Ask::default());
    }
    assert_eq!(f.withered(by), (0.0, 0.0));
}

/// The same steps give the same fight (SPEC §2, principle 5).
#[test]
fn the_same_steps_give_the_same_fight() {
    let play = || {
        let mut f = Fight::new();
        for _ in 0..(20.0 / DT) as u32 {
            let ask = plays_well(&f);
            f.step(DT, &ask);
        }
        let shades: Vec<_> = f.shades.iter().map(|s| (s.at, s.yaw, s.t)).collect();
        (f.hero.at, f.hero.life, f.bear.at, shades)
    };
    assert_eq!(play(), play());
}
