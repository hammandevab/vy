//! The world as it is drawn: the rules' own.
//!
//! In a page built with the feature `crowd` it is the dearest one there can
//! be instead. Four heroes run about and three guards strike among them, all
//! within a few steps of the eye, and the eye goes round while they stand
//! where the grass is thickest, where most trees are and along the path.
//! `tools/crowd_fuel.sh` builds that page and reads what each of its frames
//! costs: none may come near what a client stops a page at.

use core::ops::Deref;

use rules::World;

#[cfg(not(feature = "crowd"))]
pub(crate) fn drawn(world: &World) -> impl Deref<Target = World> + '_ {
    world
}

/// How far the eye turns in a frame: once round while they are in a place.
#[cfg(feature = "crowd")]
pub(crate) const TURN: f32 = vy_sdk::space::TAU / STAYS as f32;
/// How many steps they are in a place.
#[cfg(feature = "crowd")]
const STAYS: u32 = 150;

#[cfg(feature = "crowd")]
pub(crate) fn drawn(world: &World) -> impl Deref<Target = World> {
    use rules::Does;
    use vy_sdk::math::{cos, sin};
    use vy_sdk::space::TAU;

    // The four squares with most plants, then along the path and up.
    const PLACES: [[f32; 2]; 10] = [
        [-14.3, 11.7],
        [-3.9, -19.5],
        [-11.7, -14.3],
        [14.3, 3.9],
        [5.5, -20.0],
        [12.0, -14.0],
        [11.0, 5.0],
        [2.0, 10.5],
        [-6.5, 7.5],
        [0.0, 2.5],
    ];
    let mut world = world.clone();
    let step = world.step;
    let at = PLACES[(step / STAYS) as usize % PLACES.len()];
    let round = 0.05 * step as f32;
    for (k, hero) in world.heroes.iter_mut().enumerate() {
        // Each in a ring of its own, as fast as one runs.
        let a = round + 1.6 * k as f32;
        let mid = [
            at[0] + if k % 2 == 0 { -1.3 } else { 1.3 },
            at[1] + if k < 2 { -1.3 } else { 1.3 },
        ];
        hero.here = true;
        hero.body.at = [mid[0] + 1.1 * cos(a), mid[1] + 1.1 * sin(a)];
        hero.fight.yaw = -a;
        hero.fight.life = 60.0;
        hero.fight.breath = 50.0;
    }
    for (k, guard) in world.guards.iter_mut().enumerate() {
        let a = TAU * (k as f32 + 0.5) / 3.0;
        guard.body.at = [at[0] + 3.4 * cos(a), at[1] + 3.4 * sin(a)];
        guard.yaw = -0.5 * TAU - a;
        guard.life = 60.0;
        guard.goes = [0.0; 2];
        // One strikes, one goes and one waits, by turns.
        guard.t = 0.0166 * (step % 100) as f32;
        guard.does = if (step / 100 + k as u32).is_multiple_of(3) {
            Does::Hews
        } else {
            guard.goes = [2.6, 0.0];
            Does::Hunts
        };
    }
    alloc::boxed::Box::new(world)
}
