//! The crowd's rules, step by step, without a picture.

use crate::sim::*;

const DT: f32 = 1.0 / 60.0;

/// A player who does what a player should: walks to where they are, keeps
/// striking, rolls out from before one that warns, and calls the light when
/// he can.
fn plays_well(f: &Fight) -> Ask {
    let h = &f.hero;
    let mut ask = Ask {
        call: h.call >= 100.0,
        ..Ask::default()
    };
    let stands = |s: &&Shade| !matches!(s.does, Does::Goes | Does::Rises);
    if let Some(s) = f
        .shades
        .iter()
        .find(|s| s.does == Does::Warns && s.t > WARN - 0.22 && len(sub(h.at, s.at)) < REACH + 0.4)
    {
        let d = sub(h.at, s.at);
        // To the side it does not face, in over the quay.
        let side = if d[1] * h.at[0] - d[0] * h.at[1] > 0.0 {
            [-d[1], d[0]]
        } else {
            [d[1], -d[0]]
        };
        let l = len(side).max(0.01);
        ask.go = [side[0] / l, side[1] / l];
        ask.roll = !matches!(h.doing, Doing::Roll(_));
        return ask;
    }
    let near = f
        .shades
        .iter()
        .filter(stands)
        .map(|s| sub(s.at, h.at))
        .min_by(|a, b| len(*a).total_cmp(&len(*b)));
    if let Some(d) = near {
        let l = len(d);
        if l > BLADE - 0.4 {
            ask.go = [d[0] / l, d[1] / l];
        }
        ask.strike = l < BLADE + 0.6 && h.breath > 25.0;
    }
    ask
}

/// Who stands still falls; who plays well clears the quay, in a time that
/// is a fight's, and there was a crowd.
#[test]
fn the_quay_can_be_lost_and_cleared() {
    let mut still = Fight::new();
    for _ in 0..(90.0 / DT) as u32 {
        still.step(DT, &Ask::default());
    }
    assert!(still.lost() && !still.won());

    let mut good = Fight::new();
    let (mut took, mut most) = (0.0, 0);
    while !good.won() && !good.lost() && took < 300.0 {
        let a = plays_well(&good);
        good.step(DT, &a);
        took += DT;
        most = most.max(good.shades.len());
    }
    std::eprintln!(
        "won {} after {took:.0} s, life {}, {} beaten, {most} at once",
        good.won(),
        good.hero.life,
        good.beaten
    );
    assert!(good.won(), "{} beaten", good.beaten);
    assert!((30.0..180.0).contains(&took), "{took}");
    assert!(most >= 20, "{most}");
}

/// The same steps give the same fight.
#[test]
fn the_same_steps_give_the_same_fight() {
    let one = || {
        let mut f = Fight::new();
        for _ in 0..3000 {
            let a = plays_well(&f);
            f.step(DT, &a);
        }
        let at: std::vec::Vec<_> = f.shades.iter().map(|s| (s.n, s.at, s.yaw)).collect();
        (f.hero.at, f.hero.life, f.beaten, at)
    };
    assert_eq!(one(), one());
}

/// Never more than may strike at once, everyone on the quay, no number
/// that is none, and never more of them than there is room for.
#[test]
fn the_crowd_takes_turns() {
    let mut f = Fight::new();
    let mut most = 0;
    for i in 0..9000u32 {
        f.hero.life = HERO_LIFE;
        let mut a = plays_well(&f);
        a.strike &= i % 7 < 2;
        f.step(DT, &a);
        let strike = f
            .shades
            .iter()
            .filter(|s| matches!(s.does, Does::Warns | Does::Strikes))
            .count();
        assert!(strike <= 4, "{strike}");
        most = most.max(f.shades.len());
        for s in &f.shades {
            let ([x0, z0], [x1, z1]) = (QUAY[0], QUAY[1]);
            assert!((x0 - 0.7..=x1 + 0.7).contains(&s.at[0]));
            assert!((z0 - 0.7..=z1 + 0.7).contains(&s.at[1]));
        }
    }
    assert!(most <= MOST + 12, "{most}");
    assert!(most >= 24, "{most}");
}

/// The light beats all that stand near him and no one far off, once, and
/// must be earned.
#[test]
fn the_light_clears_the_ring() {
    let mut f = Fight::new();
    f.step(
        DT,
        &Ask {
            call: true,
            ..Ask::default()
        },
    );
    assert!(f.light.is_none());
    f.hero.call = 100.0;
    f.hero.at = [0.0, 6.0];
    let near = f
        .shades
        .iter()
        .filter(|s| len(sub(s.at, f.hero.at)) < LIGHT.0 - 1.5)
        .count() as u32;
    f.step(
        DT,
        &Ask {
            call: true,
            ..Ask::default()
        },
    );
    for _ in 0..40 {
        f.step(DT, &Ask::default());
    }
    assert!(near >= 8 && f.beaten >= near, "{} of {near}", f.beaten);
    assert_eq!(f.hero.call, (5.0 * f.beaten as f32).min(100.0));
}
