//! The game without a picture: it can be won, by one who is late and absent;
//! nobody gets stuck on the hill; and page and room stay one world.

use super::*;
use std::vec::Vec;
use vy_rules::fight::{HEWS, ROLLS};
use vy_rules::room::{fits, Mirror, Served};
use vy_rules::trial::{corners, plays, Human, Minds, Run};
use vy_rules::wire::Wire;

/// How the one who plays the tests thinks: up the path, a blow when a guard is
/// open, a roll when one is about to bite.
struct Hand {
    /// How far up the path it has come.
    on: usize,
    /// How often it gets out of a blow, and what it has made up its mind to.
    rolls: f32,
    minds: Minds,
}

impl Hand {
    /// One who gets out of so large a share of the blows.
    fn new(rolls: f32) -> Self {
        Hand {
            on: 0,
            rolls,
            minds: Minds::new(5),
        }
    }

    fn asks(&mut self, w: &World) -> Ask {
        let me = &w.heroes[0];
        let at = me.body.at;
        if !me.fight.up() {
            self.on = 0;
            return Ask::default();
        }
        let near = w
            .guards
            .iter()
            .filter(|g| g.does != Does::Lies)
            .min_by(|a, b| far(at, a.body.at).total_cmp(&far(at, b.body.at)));
        if let Some(g) = near.filter(|g| far(at, g.body.at) < 6.0) {
            // Which blow it is: the step it began in.
            let began = w.step.saturating_sub((g.t / DT) as u32);
            let rolls = g.does == Does::Hews && self.minds.of(1, began, &[self.rolls]) == 1;
            let (d, there) = (far(at, g.body.at), g.body.at);
            let to = ahead(yaw_to(at, there));
            let bites = GUARD_HEW.warn - g.t;
            return if rolls && (0.0..0.4).contains(&bites) && d < 3.2 {
                // Past it, to the side.
                Ask::to([to[1], -to[0]], ROLLS)
            } else if d < 2.0 && !(g.does == Does::Hews && bites > 0.0 && bites < 0.6) {
                Ask::to(to, HEWS)
            } else if g.does == Does::Hews && bites > 0.0 {
                Ask::to(to.map(|v| -v), 0)
            } else {
                Ask::to(to, 0)
            };
        }
        while self.on < hill::PATH.len() && far(at, hill::PATH[self.on]) < 1.5 {
            self.on += 1;
        }
        let goal = match hill::PATH.get(self.on) {
            Some(p) => *p,
            // Those that are left, and then the beacon.
            // Beside it: no way leads into the bowl itself.
            None => near.map_or([1.1, -1.1], |g| g.body.at),
        };
        if near.is_none() && far(at, hill::TOP) < hill::BOWL + 1.0 {
            return Ask::default();
        }
        let ways = hill::WAYS.get().to(goal, &hill::clear);
        let to = ways.from(at, &hill::clear).map_or(goal, |w| w.to);
        // Softly up to where it is to stop.
        let last = near.is_none() && self.on == hill::PATH.len();
        let soft = if last { far(at, goal) / 4.0 } else { 1.0 }.clamp(0.15, 1.0);
        Ask::to(ahead(yaw_to(at, to)).map(|v| soft * v), 0)
    }
}

fn all(human: &Human, rolls: f32, seeds: core::ops::Range<u64>) -> Vec<Run<Happened>> {
    let mut hand = Hand::new(rolls);
    plays::<Game, SEATS>(
        seeds,
        60 * 60 * 6,
        human,
        |w| {
            if w.step < 2 {
                hand.on = 0;
            }
            hand.asks(w)
        },
        |w| w.lit > 0,
    )
}

#[test]
fn it_is_won_by_the_good_and_by_the_new() {
    // How often each gets out of a blow it sees, and how many times it may
    // fall on the way.
    for (human, rolls, falls) in [
        (Human::GOOD, 0.95, 1.0),
        (Human::USUAL, 0.8, 2.0),
        (Human::SLOW, 0.5, 4.0),
        (Human::NEW, 0.4, 5.0),
        (Human::POOR, 0.15, 12.0),
    ] {
        let runs = all(&human, rolls, 0..8);
        let mean =
            |f: &dyn Fn(&Run<Happened>) -> f32| runs.iter().map(f).sum::<f32>() / runs.len() as f32;
        let fell = mean(&|r| r.count(|h| h.what == What::Falls) as f32);
        let took = mean(&|r| r.steps as f32 * DT);
        std::println!("{:6} {took:5.0} s, falls {fell:.1}", human.name);
        assert!(runs.iter().all(|r| r.ended), "{}: not won", human.name);
        assert!(fell <= falls, "{}: falls {fell}", human.name);
        assert!(took < 180.0, "{}: {took} s", human.name);
    }
}

#[test]
fn one_who_stands_still_is_beaten_and_told_of_it_first() {
    let mut w = Game::opens(1);
    Game::joins(&mut w, 0, b"Bo", None);
    w.heroes[0].body = Walker::new([9.0, -6.5]);
    let mut news = Vec::new();
    for _ in 0..60 * 30 {
        let had = w.count;
        Game::step(&mut w, &[Ask::default(); SEATS]);
        Game::news(&w, had, &mut news);
        if !w.heroes[0].fight.up() {
            break;
        }
    }
    let of = |what: What| news.iter().filter(|h| h.what == what).count();
    assert_eq!(of(What::Falls), 1);
    assert_eq!(of(What::Hurt), 5);
    assert!(of(What::Warns) >= of(What::Strikes));
    // Every blow was seen coming for as long as it says.
    for blow in news.iter().filter(|h| h.what == What::Strikes) {
        let warned = news
            .iter()
            .rfind(|h| h.what == What::Warns && h.who == blow.who && h.n < blow.n)
            .expect("a warning");
        assert!((blow.step - warned.step) as f32 * DT > GUARD_HEW.warn - 0.03);
    }
}

#[test]
fn nobody_is_stuck_anywhere_on_the_hill() {
    // As far as one can wade: `shore` is at most 3.7 m over the edge.
    let wide = [hill::EDGE + 6.5; 2];
    let found = corners(&hill::Hill, &Gait::HUMAN, wide.map(|v| -v), wide, 0.7);
    assert!(found.is_empty(), "{found:?}");
}

/// One who walks straight on from the middle comes to the sea, wades a bit and
/// no further, and can turn back; what grows and stands is on dry land.
#[test]
fn the_sea_is_all_round() {
    for k in 0..72 {
        let (s, c) = vy_rules::math::sin_cos(k as f32 * 0.0873);
        let at = |r: f32| [r * s, r * c];
        let edge = hill::shore(at(1.0));
        assert!((26.0..34.5).contains(&edge), "{edge}");
        assert!((hill::height(at(edge)) - hill::SEA).abs() < 0.12, "{k}");
        assert!(hill::height(at(edge - 5.0)) > hill::SEA + 0.4, "{k}");
        let kept = hill::keeps(at(60.0));
        assert!((hill::out(kept) - hill::WADE).abs() < 0.02);
        let deep = hill::SEA - hill::height(kept);
        assert!((0.3..0.75).contains(&deep), "{deep}");
        assert_eq!(hill::keeps(at(20.0)), at(20.0));
    }
    let stand = hill::TREES.iter().chain(&hill::STONES).map(|t| t.0);
    for p in stand.chain(hill::PATH) {
        assert!(hill::out(p) < -2.0, "{p:?}: {}", hill::out(p));
    }
}

/// A guard whose blow is thrown off has lost its footing and is open for a
/// while; every third blow is one to roll away from.
#[test]
fn a_guard_can_be_parried_out_of_its_footing() {
    use vy_rules::fight;
    let mut w = Game::opens(1);
    Game::joins(&mut w, 0, b"Bo", None);
    w.heroes[0].body = Walker::new([9.0, -6.5]);
    let mut news = Vec::new();
    for _ in 0..60 * 20 {
        // Up with the guard just before it bites, and away from the third.
        let g = w.guards.iter().find(|g| g.does == Does::Hews);
        let soon = g.is_some_and(|g| (0.0..0.12).contains(&(GUARD_HEW.warn - g.t)));
        let void = g.is_some_and(|g| g.void);
        let mut ask = Ask::default();
        (ask.hold, ask.press) = match (soon, void) {
            (true, false) => (fight::GUARDS, 0),
            (true, true) => (0, ROLLS),
            _ => (0, 0),
        };
        let had = w.count;
        Game::step(
            &mut w,
            &[ask, Ask::default(), Ask::default(), Ask::default()],
        );
        Game::news(&w, had, &mut news);
    }
    let of = |what: What| news.iter().filter(|h| h.what == what).count();
    assert!(of(What::Parries) >= 3, "{}", of(What::Parries));
    assert!(of(What::Reels) >= 1);
    assert_eq!(of(What::Falls), 0);
}

/// The beacon stands on even ground: all round it, as far as its steps go,
/// the hill is nearly as high.
#[test]
fn the_top_is_even() {
    for r in [0.5, 1.0, 1.5] {
        let round = (0..48).map(|k| {
            let (s, c) = vy_rules::math::sin_cos(k as f32 * 0.131);
            hill::height([hill::TOP[0] + r * s, hill::TOP[1] + r * c])
        });
        let (low, high) = round.fold((9.0f32, 0.0f32), |(l, h), y| (l.min(y), h.max(y)));
        assert!(high - low < 0.15, "{r}: {low}..{high}");
        assert!(low > 6.0, "{r}: {low}");
    }
}

/// From everywhere a guard can be it sees where to turn.
#[test]
fn every_place_has_a_way_to_the_top() {
    let ways = hill::WAYS.get();
    let goal = [1.6, -1.6];
    let to = ways.to(goal, &hill::clear);
    for (x, z) in (-14..=14).flat_map(|x| (-14..=14).map(move |z| (x, z))) {
        let p = [x as f32 * 0.7, z as f32 * 0.7];
        if walk::free(&hill::Hill, p, Gait::HUMAN.radius + 0.05) {
            assert!(to.from(p, &hill::clear).is_some(), "{p:?}");
        }
    }
}

/// With the guard up one is safe from every side for as long as there is
/// breath, though nobody has said whom one looks at.
#[test]
fn a_guard_that_is_held_is_towards_the_one_who_strikes() {
    use vy_rules::fight;
    for turn in 0..12 {
        let mut w = Game::opens(1);
        Game::joins(&mut w, 0, b"Bo", None);
        w.heroes[0].body = Walker::new([9.0, -6.5]);
        w.heroes[0].fight.yaw = 0.52 * turn as f32;
        let ask = Ask {
            hold: fight::GUARDS,
            ..Ask::default()
        };
        let mut news = Vec::new();
        let mut asks = [Ask::default(); SEATS];
        asks[0] = ask;
        while w.step < 60 * 20 && news.is_empty() {
            Game::step(&mut w, &asks);
            Game::news(&w, 0, &mut news);
            news.retain(|h: &Happened| matches!(h.what, What::Bears | What::Parries | What::Hurt));
        }
        let first = news.first().map(|h| h.what);
        assert_eq!(first, Some(What::Bears), "turned {turn}");
    }
}

/// Two who throw off the same blow do not help the guard up again.
#[test]
fn two_may_parry_the_same_blow() {
    use vy_rules::fight;
    let mut w = Game::opens(1);
    let seats = [0, 1];
    for seat in seats {
        Game::joins(&mut w, seat, b"Bo", None);
        w.heroes[seat].body = Walker::new([9.0 + 0.6 * seat as f32, -6.5]);
    }
    let mut reeled = 0;
    for _ in 0..60 * 12 {
        let g = w.guards.iter().find(|g| g.does == Does::Hews && !g.void);
        let soon = g.is_some_and(|g| (0.0..0.12).contains(&(GUARD_HEW.warn - g.t)));
        let mut asks = [Ask::default(); SEATS];
        for seat in seats {
            asks[seat].hold = if soon { fight::GUARDS } else { 0 };
        }
        let had = w.count;
        Game::step(&mut w, &asks);
        let mut news = Vec::new();
        Game::news(&w, had, &mut news);
        let of = |what: What| news.iter().filter(|h| h.what == what).count();
        if of(What::Parries) == 2 {
            reeled += 1;
            assert!(w.guards.iter().any(|g| g.does == Does::Reels));
        }
    }
    assert!(reeled > 0, "they never threw off the same one");
}

/// What comes over the wire is never trusted: whatever a page asks, the room
/// goes on, and nobody is faster than one may be.
#[test]
fn no_ask_does_harm() {
    let mut w = Game::opens(3);
    for seat in 0..SEATS {
        Game::joins(&mut w, seat, &[0xFF, 0, 200], None);
    }
    for step in 0..4000u32 {
        let asks = core::array::from_fn(|k| {
            let c = |n| (256.0 * vy_rules::math::chance(step, k as u32, n)) as u8;
            Ask {
                go: [c(1) as i8, c(2) as i8],
                press: c(3),
                hold: c(4),
                on: c(5),
            }
        });
        let was = w.heroes.clone();
        Game::step(&mut w, &asks);
        for (a, b) in was.iter().zip(&w.heroes) {
            let d = far(a.body.at, b.body.at);
            // One who has lain begins at the foot of the hill.
            let back = !a.fight.up() && b.fight.up();
            assert!(d < 0.35 || back, "{d} at {step}");
            assert!(hill::out(b.body.at) < hill::WADE + 0.01);
        }
    }
    // Any page can read it, and it is to go over a wire thirty times a second.
    let bytes = fits::<Game, SEATS>(&w).unwrap();
    assert!(bytes < 1800, "{bytes}");
    assert_eq!(World::from_bytes(&w.to_bytes()).as_ref(), Some(&w));
}

/// Two pages at one room, a tenth of a second away: they see the same world
/// in the end, and each thing that happens once.
#[test]
fn two_at_the_same_table_see_the_same() {
    let mut room = Served::<Game, SEATS>::new();
    room.open(5);
    let write = |room: &mut Served<Game, SEATS>, bytes: &[u8]| {
        room.alloc(bytes.len() as i32)
            .unwrap()
            .copy_from_slice(bytes);
        bytes.len()
    };
    let mut now = 0i64;
    let mut pages: Vec<(i32, Mirror<Game, SEATS>, World, Vec<u32>)> = Vec::new();
    for name in [&b"Bo"[..], b"My"] {
        let hello = [&[name[0]; 8][..], name].concat();
        let n = write(&mut room, &hello);
        let seat = room.join(now, n);
        let n = write(&mut room, &Mirror::<Game, SEATS>::first());
        let word = room.sync(now, seat, n).to_vec();
        let (mirror, world) = Mirror::new(&word).unwrap();
        pages.push((seat, mirror, world, Vec::new()));
    }
    let mut hands = [Hand::new(1.0), Hand::new(1.0)];
    for step in 0..60 * 60 {
        now += if step % 3 == 2 { 16 } else { 17 };
        for (k, (seat, mirror, world, news)) in pages.iter_mut().enumerate() {
            let ask = hands[k].asks(world);
            mirror.step(world, ask);
            mirror.catches(world, 4);
            if step % 6 == k * 3 {
                let n = write(&mut room, &mirror.question());
                let word = room.sync(now, *seat, n).to_vec();
                mirror.hears(&word);
                news.extend(mirror.news().iter().map(|h: &Happened| h.n));
            }
        }
    }
    for (_, _, world, news) in &pages {
        assert!(news.is_sorted_by(|a, b| a < b), "told once each, in order");
        assert!(news.len() > 5);
        assert_eq!(world.heroes.iter().filter(|h| h.here).count(), 2);
    }
}
