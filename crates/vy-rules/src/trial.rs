//! Someone who plays the rules without a picture, and someone who walks into
//! every corner of a place: what a game's own tests are made of.
//!
//! [`plays`] lets a hand of the game's own play it from the beginning to the
//! end, many times over, as late and as absent-minded as a person is. What it
//! finds nobody sees in a picture: a room that takes ten times as many lives
//! as the one before, a way that ends in a wall. [`corners`] finds the places
//! one comes into and not out of.
//!
//! A hand that finds no way to win is a game nobody wins: write it first.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::math::chance;
use crate::room::Rules;
use crate::walk::{self, Ask, Gait, Land, Walker, V2};

/// How somebody plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Human {
    /// For the table.
    pub name: &'static str,
    /// How many steps ago what they answer to was: 15 is a quarter of a
    /// second.
    pub late: usize,
    /// How often their mind is somewhere else, 0 to 1: half a second at a
    /// time they go on with what they did.
    pub drifts: f32,
}

impl Human {
    /// One who has never played before.
    pub const NEW: Human = Human {
        name: "new",
        late: 24,
        drifts: 0.25,
    };
    /// One who plays now and then.
    pub const USUAL: Human = Human {
        name: "usual",
        late: 15,
        drifts: 0.08,
    };
    /// One who is good at it.
    pub const GOOD: Human = Human {
        name: "good",
        late: 10,
        drifts: 0.01,
    };
}

/// How one time through went.
#[derive(Clone, Debug)]
pub struct Run<News> {
    /// The chance of its world.
    pub seed: u64,
    /// Whether it came to its end.
    pub ended: bool,
    /// How many steps it took.
    pub steps: u32,
    /// All that happened, in order.
    pub news: Vec<News>,
}

impl<News> Run<News> {
    /// How many of what happened were such.
    pub fn count(&self, is: impl Fn(&News) -> bool) -> usize {
        self.news.iter().filter(|n| is(n)).count()
    }
}

/// Plays the game once for each of `seeds`, alone in seat 0, for at most
/// `most` steps or until `over` says that it is. `hand` is asked in every
/// step what to do in the world as the human sees it.
pub fn plays<R, const N: usize>(
    seeds: core::ops::Range<u64>,
    most: u32,
    human: &Human,
    mut hand: impl FnMut(&R::World) -> R::Ask,
    over: impl Fn(&R::World) -> bool,
) -> Vec<Run<R::News>>
where
    R: Rules<N>,
    R::World: Clone,
{
    seeds
        .map(|seed| {
            let mut world = R::opens(seed);
            R::joins(&mut world, 0, b"trial", None);
            let mut seen: VecDeque<R::World> = VecDeque::new();
            let (mut ask, mut away) = (R::Ask::default(), 0u32);
            let mut run = Run {
                seed,
                ended: false,
                steps: 0,
                news: Vec::new(),
            };
            let mut told = R::count(&world);
            for step in 0..most {
                seen.push_back(world.clone());
                if seen.len() > human.late + 1 {
                    seen.pop_front();
                }
                if step % 30 == 0 && chance(seed as u32, step, 77) < human.drifts {
                    away = 30;
                }
                away = away.saturating_sub(1);
                ask = match seen.front() {
                    Some(then) if away == 0 => hand(then),
                    _ => R::held(ask),
                };
                let mut asks = [R::Ask::default(); N];
                asks[0] = ask;
                R::step(&mut world, &asks);
                let now = R::count(&world);
                if now < told {
                    // Another world: it counts from the beginning.
                    told = 0;
                }
                R::news(&world, told, &mut run.news);
                told = now;
                run.steps = step + 1;
                if over(&world) {
                    run.ended = true;
                    break;
                }
            }
            run
        })
        .collect()
}

/// The places in the box from `lo` to `hi`, `apart` metres from each other,
/// where a body that stands free and is pushed for a second in any of eight
/// directions comes nowhere, or further than it can go. An empty list is what
/// one wants.
pub fn corners(land: &impl Land, gait: &Gait, lo: V2, hi: V2, apart: f32) -> Vec<V2> {
    let mut out = Vec::new();
    let apart = apart.max(0.05);
    let n = |k: usize| (((hi[k] - lo[k]) / apart).max(0.0) as u32).min(2_000);
    for i in 0..=n(0) {
        for j in 0..=n(1) {
            let at = [lo[0] + i as f32 * apart, lo[1] + j as f32 * apart];
            if land.ground(at).is_none() || !walk::free(land, at, gait.radius) {
                continue;
            }
            let ends = WAYS.map(|way| {
                let mut body = Walker::new(at);
                let go = way.map(|v| 4.0 * v);
                for _ in 0..60 {
                    let ask = Ask {
                        go,
                        ..Ask::default()
                    };
                    body.step(land, gait, &ask);
                }
                let (x, z) = (body.at[0] - at[0], body.at[1] - at[1]);
                crate::math::sqrt(x * x + z * z)
            });
            let stuck = ends.iter().all(|far| *far < 0.3);
            // Four metres is what it asks for; pushed out of something it
            // may come a little further.
            let thrown = ends.iter().any(|far| *far > 4.5);
            if stuck || thrown {
                out.push(at);
            }
        }
    }
    out
}

/// Eight ways round, each of length 1.
const WAYS: [V2; 8] = {
    const D: f32 = core::f32::consts::FRAC_1_SQRT_2;
    [
        [0.0, 1.0],
        [D, D],
        [1.0, 0.0],
        [D, -D],
        [0.0, -1.0],
        [-D, -D],
        [-1.0, 0.0],
        [-D, D],
    ]
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::{Block, Solid};
    use std::vec;

    /// A game of waiting: strike when the light is on, and no other time.
    struct Lamp;
    #[derive(Clone, Debug, Default, PartialEq)]
    struct World {
        t: u32,
        hits: u32,
        misses: u32,
        seed: u32,
    }
    crate::wire!(struct World { t, hits, misses, seed });
    impl World {
        fn lit(&self) -> bool {
            (self.t + self.seed) % 90 > 50
        }
    }
    impl Rules<1> for Lamp {
        const VERSION: u8 = 1;
        type World = World;
        type Ask = bool;
        type Order = ();
        type News = bool;
        type Kept = ();
        fn opens(seed: u64) -> World {
            World {
                seed: 7 * seed as u32,
                ..World::default()
            }
        }
        fn step(w: &mut World, asks: &[bool; 1]) {
            if asks[0] && w.lit() {
                w.hits += 1;
            } else if asks[0] {
                w.misses += 1;
            }
            w.t += 1;
        }
        fn joins(_: &mut World, _: usize, _: &[u8], _: Option<()>) {}
        fn leaves(_: &mut World, _: usize) {}
        fn knows(_: &mut World, _: usize, _: &crate::room::Account, _: Option<()>) {}
        fn does(_: &mut World, _: usize, (): ()) {}
        fn held(_: bool) -> bool {
            false
        }
        fn both(a: bool, b: bool) -> bool {
            a || b
        }
        fn count(w: &World) -> u32 {
            w.hits + w.misses
        }
        fn news(w: &World, after: u32, out: &mut Vec<bool>) {
            if w.hits + w.misses > after {
                // As it was when it was struck, a step ago.
                let then = World {
                    t: w.t - 1,
                    ..w.clone()
                };
                out.push(then.lit());
            }
        }
    }

    #[test]
    fn the_same_chance_is_the_same_game_and_the_late_miss_more() {
        let run = |human: &Human| {
            let mut struck = 0;
            plays::<Lamp, 1>(
                0..12,
                3_000,
                human,
                |w| {
                    // Once in a while the light is on.
                    let strikes = w.lit() && w.t >= struck + 40;
                    struck = if strikes { w.t } else { struck.min(w.t) };
                    strikes
                },
                |w| w.hits >= 20,
            )
        };
        let misses =
            |human: &Human| -> usize { run(human).iter().map(|r| r.count(|lit| !lit)).sum() };
        let good = run(&Human::GOOD);
        assert!(good.iter().all(|r| r.ended && r.steps < 3_000));
        let steps = |runs: &[Run<bool>]| runs.iter().map(|r| r.steps).collect::<Vec<_>>();
        assert_eq!(steps(&good), steps(&run(&Human::GOOD)));
        let quick = Human {
            name: "quick",
            late: 0,
            drifts: 0.0,
        };
        assert_eq!(misses(&quick), 0);
        assert!(misses(&Human::NEW) > misses(&quick));
    }

    struct Yard(Vec<Solid>);
    impl Land for Yard {
        fn ground(&self, _: V2) -> Option<f32> {
            Some(0.0)
        }
        fn water(&self, _: V2) -> f32 {
            -1.0
        }
        fn solids(&self, _: V2, _: f32, each: &mut dyn FnMut(&Solid)) {
            self.0.iter().for_each(each);
        }
    }

    #[test]
    fn a_pit_is_found_and_an_open_yard_is_none() {
        let find = |yard: &Yard| corners(yard, &Gait::HUMAN, [-3.0; 2], [3.0; 2], 0.5);
        let mut yard = Yard(vec![Solid::Post([2.0, 2.0], 0.4)]);
        assert_eq!(find(&yard), Vec::<V2>::new());
        // Four walls with just room for one between them.
        let wall = |at, half| Solid::Block(Block::new(at, half));
        yard.0.extend([
            wall([0.0, 0.7], [0.9, 0.2]),
            wall([0.0, -0.7], [0.9, 0.2]),
            wall([0.7, 0.0], [0.2, 0.9]),
            wall([-0.7, 0.0], [0.2, 0.9]),
        ]);
        assert_eq!(find(&yard), [[0.0, 0.0]]);
    }
}
