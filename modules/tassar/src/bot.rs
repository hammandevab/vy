//! Two players who know the way: what the tests play the courses with.

use crate::world::{Input, Mood, World};
use std::format;
use std::string::String;

/// One thing a player does. The dogs are 0 (Kex) and 1 (Lakrits).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Do {
    /// Run to (x, z), with the keys a keyboard has: eight ways.
    Go(usize, f32, f32),
    /// The same with a jump at the start, the key held.
    Hop(usize, f32, f32),
    /// Run to (x, z) and jump when the dog passes `at` along z.
    Leap(usize, f32, f32, f32),
    /// Run to (x, z) jumping all the way: over what lies there.
    Bound(usize, f32, f32),
    /// Both run at once, Kex to the first place and Lakrits to the
    /// second.
    Both((f32, f32), (f32, f32)),
    /// Stand for so many frames.
    Wait(u32),
    /// Stand until mover `0` rests at its `a` (false) or `b` (true).
    Await(usize, bool),
    /// Dog `0` runs at the one who walks about with number `1`, and
    /// jumps onto it.
    Stomp(usize, usize),
    /// Dog `0` stands until number `1` is within `2` of it, and then
    /// jumps onto it: from the other's head.
    Pounce(usize, usize, f32),
    /// Stand until the boss is in this mood.
    Boss(Mood),
    /// Both run towards their places for so many frames, there or not:
    /// on a belt that runs, a dog is never still.
    Run((f32, f32), (f32, f32), u32),
}

/// How near a dog on the ground is when it jumps onto one who walks.
const STOMP_FROM: f32 = 2.3;

/// The frames a leg may take.
const PATIENCE: u32 = 900;
/// How near is there.
const NEAR: f32 = 0.15;

/// The keys that take a dog at `from` towards (`x`, `z`).
fn towards(from: [f32; 3], x: f32, z: f32) -> Input {
    let axis = |d: f32| {
        if d > NEAR {
            1.0
        } else if d < -NEAR {
            -1.0
        } else {
            0.0
        }
    };
    Input {
        x: axis(x - from[0]),
        z: axis(z - from[2]),
        hold: false,
    }
}

/// Where the two play: the world itself, or the page with its keys.
pub trait Stage {
    fn world(&self) -> &World;
    /// A frame of 16 ms with the keys of the two as `keys`, and for each
    /// whether its jump key went down.
    fn frame(&mut self, keys: [Input; 2], jump: [bool; 2]);
}

/// Plays `script` on `stage`, a frame at a time. `Err` says which step
/// did not get there, and where the dogs were.
pub fn play(stage: &mut impl Stage, script: &[Do]) -> Result<(), String> {
    for (n, step) in script.iter().enumerate() {
        let falls = stage.world().falls;
        let stuck = |world: &World, why: &str| {
            Err(format!(
                "step {n} {step:?}: {why}; Kex at {:?} on {:?}, Lakrits at {:?} on {:?}",
                world.dogs[0].pos, world.dogs[0].ground, world.dogs[1].pos, world.dogs[1].ground
            ))
        };
        // Where each dog is going in this step, and how it jumps.
        let mut to: [Option<(f32, f32)>; 2] = [None; 2];
        match *step {
            Do::Wait(frames) => {
                for _ in 0..frames {
                    stage.frame([Input::default(); 2], [false; 2]);
                }
                continue;
            }
            Do::Await(mover, at_b) => {
                let mut there = false;
                for _ in 0..PATIENCE {
                    let m = stage.world().movers[mover];
                    let still = m.vel.iter().all(|v| *v == 0.0);
                    if still && (m.t >= 1.0) == at_b && (m.t <= 0.0) != at_b {
                        there = true;
                        break;
                    }
                    stage.frame([Input::default(); 2], [false; 2]);
                }
                if !there {
                    return stuck(stage.world(), "the mover never came");
                }
                continue;
            }
            Do::Run(kex, lakrits, frames) => {
                for _ in 0..frames {
                    let world = stage.world();
                    let keys = [
                        towards(world.dogs[0].pos, kex.0, kex.1),
                        towards(world.dogs[1].pos, lakrits.0, lakrits.1),
                    ];
                    stage.frame(keys, [false; 2]);
                    if stage.world().falls != falls {
                        return stuck(stage.world(), "a dog fell");
                    }
                }
                continue;
            }
            Do::Boss(mood) => {
                let mut there = false;
                for _ in 0..2 * PATIENCE {
                    if stage.world().boss.is_some_and(|b| b.mood == mood) {
                        there = true;
                        break;
                    }
                    stage.frame([Input::default(); 2], [false; 2]);
                    if stage.world().falls != falls {
                        return stuck(stage.world(), "a dog fell");
                    }
                }
                if !there {
                    return stuck(stage.world(), "the boss never was");
                }
                continue;
            }
            Do::Stomp(dog, mob) | Do::Pounce(dog, mob, _) => {
                let reach = match *step {
                    Do::Pounce(_, _, reach) => reach,
                    _ => f32::MAX,
                };
                let mut there = false;
                // In the air on the way to it.
                let mut flying = false;
                for _ in 0..PATIENCE {
                    let world = stage.world();
                    let (c, d) = (world.mobs[mob], world.dogs[dog]);
                    if !c.alive && d.grounded() {
                        there = true;
                        break;
                    }
                    let (dx, dz) = (c.pos[0] - d.pos[0], c.pos[2] - d.pos[2]);
                    let far = (dx * dx + dz * dz).sqrt();
                    let mut keys = [Input::default(); 2];
                    let mut jump = [false; 2];
                    if d.grounded() {
                        flying = false;
                    }
                    if c.alive {
                        let from = if reach == f32::MAX { STOMP_FROM } else { reach };
                        if d.grounded() && far <= from {
                            jump[dog] = true;
                            flying = true;
                        }
                        if flying || reach == f32::MAX {
                            keys[dog] = towards(d.pos, c.pos[0], c.pos[2]);
                        }
                    }
                    keys[dog].hold = flying;
                    stage.frame(keys, jump);
                    if stage.world().falls != falls {
                        return stuck(stage.world(), "a dog fell");
                    }
                }
                if !there {
                    return stuck(stage.world(), "never squashed it");
                }
                continue;
            }
            Do::Go(dog, x, z)
            | Do::Hop(dog, x, z)
            | Do::Leap(dog, x, z, _)
            | Do::Bound(dog, x, z) => {
                to[dog] = Some((x, z));
            }
            Do::Both(kex, lakrits) => to = [Some(kex), Some(lakrits)],
        }
        // (The steps above that are not a run have gone on to the next.)
        let mut jumped = false;
        let mut there = false;
        for _ in 0..PATIENCE {
            let world = stage.world();
            if world.won {
                return Ok(());
            }
            let mut keys = [Input::default(); 2];
            let mut jump = [false; 2];
            let mut arrived = true;
            for dog in 0..2 {
                let Some((x, z)) = to[dog] else {
                    continue;
                };
                let d = world.dogs[dog];
                keys[dog] = towards(d.pos, x, z);
                let here = keys[dog].x == 0.0 && keys[dog].z == 0.0;
                arrived &= here && d.grounded() && d.speed < 0.6;
                let now = match *step {
                    Do::Hop(..) => !jumped,
                    Do::Bound(..) => !here,
                    Do::Leap(_, _, _, at) => {
                        !jumped
                            && if z >= d.pos[2] {
                                d.pos[2] >= at
                            } else {
                                d.pos[2] <= at
                            }
                    }
                    _ => false,
                };
                if now && d.grounded() {
                    jump[dog] = true;
                    jumped = true;
                }
                keys[dog].hold = jumped;
            }
            if arrived {
                there = true;
                break;
            }
            stage.frame(keys, jump);
            if stage.world().falls != falls {
                return stuck(stage.world(), "a dog fell");
            }
        }
        if !there {
            return stuck(stage.world(), "never got there");
        }
    }
    Ok(())
}

/// The way through course `number` for two.
pub fn way(number: u8) -> &'static [Do] {
    use Do::*;
    match number {
        1 => &[
            // Over the stream, one after the other.
            Leap(0, -1.0, 12.5, 8.3),
            Leap(1, 1.0, 12.5, 8.3),
            // Kex holds the bridge out, Lakrits crosses and holds it
            // from the far side.
            Go(0, -2.6, 15.0),
            Wait(100),
            Go(1, 0.0, 15.0),
            Go(1, 0.0, 27.8),
            Go(1, 2.6, 27.8),
            Go(0, 0.0, 15.0),
            Go(0, 0.0, 30.5),
            Go(0, -0.7, 30.5),
            Go(1, 0.7, 30.5),
            // Lakrits up by Kex's head, and the lift for Kex.
            Go(0, 0.0, 35.4),
            Go(1, 0.0, 33.4),
            Hop(1, 0.0, 35.4),
            Hop(1, 0.0, 37.6),
            Go(0, 2.4, 34.9),
            Go(1, -2.4, 38.2),
            Wait(80),
            Go(0, 2.4, 37.6),
            // A dog on each pink button, and over the last bridge.
            Go(0, -3.0, 44.0),
            Go(1, 3.0, 38.2),
            Go(1, 3.0, 44.0),
            Wait(100),
            Go(0, -0.7, 44.0),
            Go(0, -0.7, 58.5),
            Go(1, 0.7, 44.0),
            Go(1, 0.7, 58.5),
        ],
        2 => &[
            // Lakrits on the raft, Kex sends it over.
            Go(1, 0.0, 11.8),
            Go(0, 2.8, 7.5),
            Wait(170),
            Go(1, 0.0, 20.5),
            // Kex lets the button up, the raft comes back, and Lakrits
            // sends it over again from the far pier.
            Go(0, 0.0, 7.5),
            Wait(170),
            Go(0, 0.0, 11.8),
            Go(1, -2.8, 21.5),
            Wait(170),
            Go(0, 0.0, 20.5),
            Go(0, -0.7, 24.5),
            Go(1, 0.7, 24.5),
            // The springboard: Lakrits first, then Kex from above.
            Go(1, 0.0, 30.0),
            Both((2.8, 26.0), (0.0, 33.2)),
            Go(0, 0.0, 30.0),
            Both((0.0, 33.2), (-2.8, 33.5)),
            Go(0, -0.7, 37.0),
            Go(1, 0.7, 37.0),
            // The drawbridge: Kex holds it, and runs.
            Go(0, 2.6, 40.5),
            Wait(125),
            Go(1, 0.0, 40.5),
            Go(1, 0.0, 54.0),
            Go(0, 0.0, 54.0),
            Go(0, -0.7, 57.5),
            Go(1, 0.7, 57.5),
        ],
        3 => &[
            // Kex stops the robots, Lakrits goes over them; then the
            // other way round.
            Go(0, -3.0, 7.8),
            Go(1, 0.0, 9.4),
            Bound(1, 0.0, 21.5),
            Go(0, 0.0, 7.8),
            Go(0, 0.0, 9.4),
            Bound(0, 0.0, 23.4),
            Go(0, -0.7, 26.5),
            Go(1, 0.7, 26.5),
            // Over the furniture: Kex to the end of the chest.
            Go(0, 0.0, 28.6),
            Hop(0, 0.0, 30.7),
            Hop(0, 0.0, 34.5),
            Leap(0, 0.0, 43.2, 36.0),
            Go(1, 0.0, 28.6),
            Hop(1, 0.0, 30.7),
            Hop(1, 0.0, 34.5),
            Leap(1, 0.0, 41.3, 36.0),
            // Lakrits up by Kex's head, and the drawer for Kex.
            Hop(1, 0.0, 43.2),
            Hop(1, 0.0, 45.2),
            Go(1, -3.5, 46.5),
            Wait(40),
            Hop(0, 0.0, 42.9),
            Hop(0, 0.0, 45.2),
            Go(0, 0.8, 47.5),
            Go(1, 2.2, 47.5),
            // The sink, the pink buttons, the cutting board.
            Leap(0, 0.8, 54.6, 50.4),
            Leap(1, 2.2, 54.6, 50.4),
            Go(0, -3.5, 56.0),
            Go(1, 3.5, 56.0),
            Wait(90),
            Go(0, -0.7, 56.0),
            Go(0, -0.7, 74.0),
            Go(1, 0.7, 56.0),
            Go(1, 0.7, 74.0),
        ],
        4 => &[
            // Lakrits rides Kex over the orange bridge.
            Go(0, 0.0, 10.5),
            Go(1, 0.0, 8.7),
            Hop(1, 0.0, 10.5),
            Go(0, 0.0, 21.0),
            Go(1, 1.6, 21.0),
            Go(0, -0.7, 25.0),
            Go(1, 0.7, 25.0),
            // Kex rides Lakrits over the blue.
            Go(1, 0.0, 29.5),
            Go(0, 0.0, 27.7),
            Hop(0, 0.0, 29.5),
            Go(1, 0.0, 40.0),
            Go(0, -1.6, 40.0),
            Go(0, -0.7, 43.0),
            Go(1, 0.7, 43.0),
            // A way each. Kex holds out Lakrits's bridge, Lakrits holds
            // out Kex's from the last roof.
            Go(0, -4.0, 48.0),
            Go(1, 4.0, 48.0),
            Both((-4.0, 70.0), (4.0, 64.0)),
            Wait(90),
            Go(1, 4.0, 79.6),
            Go(1, -4.0, 79.6),
            Wait(90),
            Go(0, -4.0, 81.2),
            Go(0, -0.7, 85.5),
            Go(1, 0.7, 85.5),
        ],
        5 => &[
            // The ledge: Lakrits up by Kex's head, a step of ice for Kex.
            Go(0, 0.0, 9.4),
            Go(1, 0.0, 7.4),
            Hop(1, 0.0, 9.4),
            Hop(1, 0.0, 11.6),
            Go(1, -3.5, 12.5),
            Wait(40),
            Go(0, 2.2, 6.9),
            Hop(0, 2.2, 8.9),
            Hop(0, 2.2, 11.6),
            Go(0, -0.7, 16.0),
            Go(1, 0.7, 16.0),
            // Kex carries over the orange, they change on the rock,
            // Lakrits carries over the blue.
            Go(0, 0.0, 20.5),
            Go(1, 0.0, 18.7),
            Hop(1, 0.0, 20.5),
            Go(0, 0.0, 28.6),
            Go(1, 0.0, 30.4),
            Hop(0, 0.0, 30.4),
            Go(1, 0.0, 39.0),
            Go(0, -1.6, 39.0),
            Go(0, -0.7, 41.0),
            Go(1, 0.7, 41.0),
            // The cable car, together.
            Go(0, -0.6, 48.4),
            Go(1, 0.6, 48.4),
            Await(1, false),
            Both((-0.6, 50.8), (0.6, 50.8)),
            Await(1, true),
            Both((-0.6, 65.5), (0.6, 65.5)),
            Go(0, -0.7, 67.0),
            Go(1, 0.7, 67.0),
            // The geyser: Lakrits first, then Kex from above.
            Go(1, 0.0, 75.0),
            Both((2.8, 70.5), (0.0, 78.3)),
            Go(0, 0.0, 75.0),
            Both((0.0, 78.3), (-2.8, 78.5)),
            // The pink buttons and the last bridge.
            Go(0, -3.5, 84.0),
            Go(1, 3.5, 84.0),
            Wait(90),
            Go(0, -0.7, 84.0),
            Go(0, -0.7, 99.0),
            Go(1, 0.7, 84.0),
            Go(1, 0.7, 99.0),
        ],
        6 => &[
            // A hedgehog each on the lawn, and over the stream.
            Stomp(0, 0),
            Stomp(1, 1),
            Go(0, -1.0, 12.0),
            Go(1, 1.0, 12.0),
            Leap(0, -1.0, 18.0, 13.3),
            Leap(1, 1.0, 18.0, 13.3),
            // Lakrits wakes the one on the button, and holds the bridge
            // out; Kex crosses, wakes its own, and holds it from there.
            Stomp(1, 2),
            Go(1, -2.6, 23.0),
            Wait(100),
            Go(0, 0.0, 23.0),
            Go(0, 0.0, 33.8),
            Stomp(0, 3),
            Go(0, 2.6, 34.8),
            Go(1, 0.0, 23.0),
            Go(1, 0.0, 35.5),
            Go(0, -0.7, 37.0),
            Go(1, 0.7, 37.0),
            // The meadow, and the seesaw: Lakrits first, then Kex from
            // above.
            Stomp(0, 4),
            Stomp(1, 5),
            Go(1, 0.0, 46.0),
            Both((2.8, 42.0), (0.0, 49.2)),
            Go(0, 0.0, 46.0),
            Both((0.0, 49.2), (-2.8, 49.5)),
            Go(0, -0.7, 55.0),
            Go(1, 0.7, 55.0),
        ],
        7 => &[
            // The crab on the sand; Lakrits rides Kex out on the air
            // mattress and jumps down on the crab beyond it.
            Stomp(0, 0),
            Go(0, 0.0, 9.3),
            Go(1, 0.0, 7.4),
            Hop(1, 0.0, 9.3),
            Go(0, 0.0, 16.2),
            Pounce(1, 1, 3.2),
            Go(0, 0.0, 19.0),
            Go(0, -0.7, 22.5),
            Go(1, 0.7, 22.5),
            // The rock: Lakrits up by Kex's head, the crab, the step.
            Go(0, 0.0, 29.4),
            Go(1, 0.0, 27.4),
            Hop(1, 0.0, 29.4),
            Hop(1, 0.0, 31.6),
            Stomp(1, 2),
            Go(1, -3.5, 36.5),
            Wait(40),
            Go(0, 2.2, 26.9),
            Hop(0, 2.2, 28.9),
            Hop(0, 2.2, 31.6),
            Go(0, -0.7, 38.5),
            Go(1, 0.7, 38.5),
            // Down on the jetty: Kex takes the gull and sends the raft
            // over with Lakrits, who wakes the crab on the far button.
            Go(0, -0.7, 42.0),
            Stomp(0, 3),
            Go(1, 0.7, 42.0),
            Go(1, 0.0, 50.8),
            Go(0, 2.8, 46.4),
            Wait(170),
            Go(1, 0.0, 59.2),
            Stomp(1, 4),
            Go(1, 0.0, 62.5),
            Go(0, 0.0, 46.4),
            Wait(170),
            Go(0, 0.0, 50.8),
            Go(1, -2.8, 60.5),
            Wait(170),
            Go(0, 0.0, 59.2),
            Go(0, -0.7, 66.0),
            Go(1, 0.7, 66.0),
        ],
        8 => &[
            // Kex takes the goose and holds the bridge out; Lakrits goes
            // over first, for the goose in the blue hat.
            Stomp(0, 0),
            Go(0, -2.8, 8.5),
            Wait(100),
            Go(1, 0.0, 11.0),
            Go(1, 0.0, 19.6),
            Stomp(1, 1),
            Go(1, 2.8, 24.0),
            Go(0, 0.0, 8.5),
            Go(0, 0.0, 21.0),
            Go(0, -0.7, 30.0),
            Go(1, 0.7, 30.0),
            // The scarecrow: Lakrits on Kex's head, and down on it.
            Go(0, 0.0, 34.4),
            Go(1, 0.0, 32.4),
            Hop(1, 0.0, 34.4),
            Pounce(1, 2, 3.2),
            Go(0, 0.0, 41.0),
            Go(0, -0.7, 43.5),
            Go(1, 0.7, 43.5),
            // The wagon, together, and the hen from it.
            Go(0, -0.6, 46.4),
            Go(1, 0.6, 46.4),
            Await(1, false),
            Both((-0.6, 48.8), (0.6, 48.8)),
            Await(1, true),
            Stomp(0, 3),
            Go(1, 0.6, 59.5),
            Go(0, -0.7, 62.5),
            Go(1, 0.7, 62.5),
            // Lakrits up on the hay by Kex's head; a button each.
            Go(0, 4.0, 64.0),
            Go(1, 4.0, 62.0),
            Hop(1, 4.0, 64.0),
            Hop(1, 4.0, 66.2),
            Go(1, 4.0, 66.6),
            Go(0, -4.0, 66.6),
            Wait(90),
            Go(0, -0.7, 70.0),
            Go(1, 0.7, 70.5),
            Go(0, -0.7, 83.5),
            Go(1, 0.7, 83.5),
        ],
        9 => &[
            // Past the bumper cars when they have just turned back.
            Both((-5.6, 5.5), (-4.5, 5.5)),
            Await(0, true),
            Both((-5.6, 14.6), (-4.5, 14.6)),
            Go(0, -0.7, 15.6),
            Go(1, 0.7, 15.6),
            // Lakrits rides Kex over the orange bridge and jumps down on
            // the one on the island; then the other way round.
            Go(0, 0.0, 17.3),
            Go(1, 0.0, 15.4),
            Hop(1, 0.0, 17.3),
            Go(0, 0.0, 23.2),
            Pounce(1, 0, 3.2),
            Go(0, 0.0, 25.0),
            Go(1, 0.0, 27.3),
            Go(0, 0.0, 25.4),
            Hop(0, 0.0, 27.3),
            Go(1, 0.0, 33.2),
            Pounce(0, 1, 3.2),
            Go(1, 0.0, 35.0),
            Go(0, -0.7, 39.5),
            Go(1, 0.7, 39.5),
            // The cannon: Lakrits first, then Kex from above.
            Go(1, 0.0, 49.0),
            Both((2.8, 45.0), (0.0, 52.2)),
            Go(0, 0.0, 49.0),
            Both((0.0, 52.2), (-2.8, 52.5)),
            Go(0, -0.7, 59.0),
            Go(1, 0.7, 59.0),
        ],
        10 => &[
            // Lakrits rides Kex to Kex's clearing and wakes the one in
            // the blue hat; and back.
            Go(0, -5.5, 9.3),
            Go(1, -5.5, 7.4),
            Hop(1, -5.5, 9.3),
            Go(0, -5.5, 19.0),
            Stomp(1, 0),
            Go(0, -5.5, 18.0),
            Go(1, -5.5, 20.0),
            Hop(1, -5.5, 18.0),
            Go(0, -5.5, 9.0),
            // Kex rides Lakrits to the other, for the one in the orange
            // hat; and back.
            Go(1, 5.5, 9.3),
            Go(0, 5.5, 7.4),
            Hop(0, 5.5, 9.3),
            Go(1, 5.5, 19.0),
            Stomp(0, 1),
            Go(1, 5.5, 18.0),
            Go(0, 5.5, 20.0),
            Hop(0, 5.5, 18.0),
            Go(1, 5.5, 9.0),
            // A clearing each. Kex holds out Lakrits's bridge, and
            // Lakrits holds out Kex's from the far side.
            Go(0, -5.5, 9.0),
            Both((-5.5, 23.0), (5.5, 19.0)),
            Wait(90),
            Go(1, 5.5, 33.6),
            Go(1, -5.5, 33.6),
            Wait(90),
            Go(0, -5.5, 34.8),
            Go(0, -0.7, 37.5),
            Go(1, 0.7, 37.5),
            // A fox each, a button each.
            Stomp(0, 2),
            Stomp(1, 3),
            Go(0, -4.0, 44.0),
            Go(1, 4.0, 44.0),
            Wait(90),
            Go(0, -0.7, 49.0),
            Go(1, 0.7, 49.0),
            Go(0, -0.7, 61.5),
            Go(1, 0.7, 61.5),
        ],
        11 => &[
            // The mole; Lakrits up with the lift, then Kex.
            Stomp(0, 0),
            Go(1, 2.4, 10.9),
            Go(0, -2.6, 8.8),
            Wait(120),
            Go(1, 2.4, 13.6),
            Go(0, 0.0, 8.8),
            Await(0, false),
            Go(0, 2.4, 10.9),
            Go(1, -2.4, 14.2),
            Wait(120),
            Go(0, 2.4, 13.6),
            Go(0, -0.7, 17.5),
            Go(1, 0.7, 17.5),
            // Lakrits on Kex's head, onto the cart, and down on the
            // troll where it stops.
            Go(0, 0.0, 25.3),
            Go(1, 0.0, 23.4),
            Hop(1, 0.0, 25.3),
            Await(1, false),
            Go(0, 0.0, 28.2),
            Await(1, true),
            Go(0, 0.0, 37.4),
            Pounce(1, 1, 3.2),
            Go(0, 0.0, 41.0),
            Go(0, -0.7, 46.5),
            Go(1, 0.7, 46.5),
            // A mole each, a button each.
            Stomp(0, 2),
            Stomp(1, 3),
            Go(0, -3.5, 52.0),
            Go(1, 3.5, 52.0),
            Wait(90),
            Go(0, -0.7, 55.0),
            Go(1, 0.7, 55.0),
            Go(0, -0.7, 67.0),
            Go(1, 0.7, 67.0),
        ],
        12 => &[
            // A pup each; the floe, together.
            Stomp(0, 0),
            Stomp(1, 1),
            Go(0, -0.6, 9.4),
            Go(1, 0.6, 9.4),
            Await(0, false),
            Both((-0.6, 11.8), (0.6, 11.8)),
            Await(0, true),
            Both((-0.6, 23.0), (0.6, 23.0)),
            Go(0, -0.7, 25.5),
            Go(1, 0.7, 25.5),
            // The snowman: Lakrits on Kex's head, and down on it.
            Go(0, 0.0, 31.2),
            Go(1, 0.0, 29.2),
            Hop(1, 0.0, 31.2),
            Pounce(1, 2, 3.2),
            Go(1, 0.0, 41.5),
            Go(0, 0.0, 41.0),
            Go(0, -0.7, 43.5),
            Go(1, 0.7, 43.5),
            // Each wakes its own, and a button each.
            Stomp(1, 3),
            Stomp(0, 4),
            Go(1, -3.5, 50.0),
            Go(0, 3.5, 50.0),
            Wait(90),
            Go(0, 0.7, 57.0),
            Go(1, -0.7, 57.0),
            Go(0, 0.7, 69.5),
            Go(1, -0.7, 69.5),
        ],
        13 => &[
            // Behind the trolleys when they have just turned back.
            Both((-6.8, 5.6), (-5.6, 5.6)),
            Await(0, true),
            Both((-6.8, 11.6), (-5.6, 11.6)),
            // Kex holds the wagons apart, Lakrits goes through and holds
            // them from the far platform.
            Go(1, 0.6, 12.6),
            Go(0, -6.0, 12.0),
            Wait(50),
            Go(1, 0.6, 18.6),
            Go(1, 6.0, 19.0),
            Go(0, -0.6, 12.6),
            Go(0, -0.6, 18.6),
            Go(0, -0.7, 22.5),
            Go(1, 0.7, 22.5),
            // The cat; Kex holds the signal, Lakrits goes through, and
            // Kex runs.
            Stomp(0, 0),
            Go(1, 0.6, 28.8),
            Go(0, -3.0, 27.2),
            Wait(50),
            Go(1, 0.6, 34.8),
            Go(0, -0.6, 34.8),
            Go(0, -0.7, 40.5),
            Go(1, 0.7, 40.5),
        ],
        14 => &[
            // Lakrits stops the belt; Kex goes over first, for the
            // sorter in the orange hat, and stops it from there.
            Go(1, -3.5, 5.5),
            Go(0, 0.0, 7.0),
            Go(0, 0.0, 18.5),
            Stomp(0, 0),
            Go(0, 3.5, 20.8),
            Go(1, 0.0, 7.0),
            Go(1, 0.0, 19.5),
            Go(0, -0.7, 27.5),
            Go(1, 0.7, 27.5),
            // Over the belts that run sideways.
            Go(0, 0.0, 31.4),
            Go(0, 0.0, 39.4),
            Go(1, 0.0, 31.4),
            Go(1, 0.0, 39.4),
            Go(0, -0.7, 40.2),
            Go(1, 0.7, 40.2),
            // Onto the last two from their far ends, and running on
            // the spot on a button each.
            Go(0, -1.0, 49.0),
            Go(1, 1.0, 49.0),
            Go(0, -3.5, 49.0),
            Go(1, 3.5, 49.0),
            Run((-3.5, 45.0), (3.5, 45.0), 150),
            Go(0, -1.0, 41.0),
            Go(1, 1.0, 41.0),
            Go(0, -0.7, 49.2),
            Go(1, 0.7, 49.2),
            Go(0, -0.7, 61.5),
            Go(1, 0.7, 61.5),
        ],
        15 => &[
            // Lakrits along the wall to the yellow button; Kex down on
            // the floor behind the barrier. It runs into it.
            Go(1, -8.5, 28.0),
            Go(0, -7.6, 26.5),
            Go(1, -8.5, 36.0),
            Go(0, -8.5, 31.5),
            Go(0, -4.6, 34.2),
            Boss(Mood::Stunned),
            // Lakrits beside it, Kex up on Lakrits and down on its
            // button; and back to the wall.
            Go(1, -5.1, 39.7),
            Go(0, -5.1, 37.6),
            Hop(0, -5.1, 39.7),
            Hop(0, -3.3, 39.7),
            Boss(Mood::Hit),
            Both((-8.5, 33.0), (-8.5, 40.0)),
            // Round by the balcony to the other side: Kex holds the
            // other barrier up, Lakrits stands behind it.
            Both((-7.0, 27.4), (-8.5, 28.6)),
            Both((8.5, 27.4), (7.0, 28.6)),
            Go(0, 8.5, 36.0),
            Go(1, 8.5, 33.6),
            Go(1, 4.6, 34.2),
            Boss(Mood::Stunned),
            Go(0, 5.1, 39.7),
            Go(1, 5.1, 37.6),
            Hop(1, 5.1, 39.7),
            Hop(1, 3.3, 39.7),
            Boss(Mood::Hit),
            Both((8.5, 40.0), (8.5, 33.0)),
            // A pink button each cuts its power; Kex up on Lakrits and
            // down on it before it wakes.
            Go(0, 8.5, 28.0),
            Go(0, -8.5, 28.0),
            Both((-8.5, 47.0), (8.5, 47.0)),
            Boss(Mood::Stunned),
            Go(1, 2.2, 49.0),
            Go(0, 2.2, 46.9),
            Hop(0, 2.2, 49.0),
            Hop(0, 0.5, 49.0),
            Boss(Mood::Done),
            Wait(80),
            Go(1, 0.7, 53.0),
            Go(0, -0.7, 65.0),
            Go(1, 0.7, 65.0),
        ],
        _ => &[],
    }
}
