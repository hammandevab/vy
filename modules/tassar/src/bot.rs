//! Two players who know the way: what the tests play the courses with.

use crate::world::{Input, World};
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
}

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
            Do::Go(dog, x, z)
            | Do::Hop(dog, x, z)
            | Do::Leap(dog, x, z, _)
            | Do::Bound(dog, x, z) => {
                to[dog] = Some((x, z));
            }
            Do::Both(kex, lakrits) => to = [Some(kex), Some(lakrits)],
        }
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
            Go(1, 3.0, 23.4),
            Go(0, 0.0, 7.8),
            Go(0, 0.0, 9.4),
            Bound(0, 0.0, 21.5),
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
        _ => &[],
    }
}
