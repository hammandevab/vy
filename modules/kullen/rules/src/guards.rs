//! Those who guard the beacon: they see you, come round what is in the way,
//! warn before they strike and are open after it.

use vy_rules::beat::{self, Beat, Tokens, Went};
use vy_rules::math::chance;
use vy_rules::walk::{self, Gait, Walker, V2};
use vy_rules::wire;

use crate::hill::{self, Hill};
use crate::{ahead, far, reaches, turns, yaw_to, Act, What, World, DT};

/// How many there are, how many blows each takes, and how each strikes: seen
/// for almost a second, and open for almost as long.
pub const GUARDS: usize = 3;
pub const GUARD_LIFE: u8 = 3;
pub const GUARD_HEW: Beat = Beat {
    warn: 0.95,
    blow: 0.14,
    open: 0.75,
};
/// From where one is seen, and from where one is let go.
const SEES: f32 = 11.0;
const LOSES: f32 = 19.0;
/// How near it comes before it strikes, and how far the blow reaches.
const NEAR: f32 = 1.9;
const REACH: f32 = 2.5;
const FAST: f32 = 3.3;
/// Where each stands.
const POSTS: [V2; GUARDS] = [[12.6, -3.0], [-5.6, 9.0], [1.4, -2.4]];

/// What a guard does now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Does {
    /// Stands at its post, or goes back to it.
    #[default]
    Stands,
    Hunts,
    Hews,
    Hurts,
    Lies,
}
wire!(enum Does { 0 => Stands, 1 => Hunts, 2 => Hews, 3 => Hurts, 4 => Lies });

/// One of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Guard {
    pub body: Walker,
    pub yaw: f32,
    pub goes: V2,
    pub does: Does,
    /// Seconds since it began to.
    pub t: f32,
    pub life: u8,
    pub stop: f32,
    /// Whom it is after, and where it goes first to come there.
    whom: u8,
    to: V2,
}
wire!(struct Guard { body, yaw, goes, does, t, life, stop, whom, to });

/// All of them at their posts.
pub fn placed() -> [Guard; GUARDS] {
    POSTS.map(|at| Guard {
        body: Walker::new(at),
        yaw: yaw_to(hill::TOP, at),
        life: GUARD_LIFE,
        to: at,
        ..Guard::default()
    })
}

impl Guard {
    /// Whether it is after the one in this seat.
    pub fn hunts(&self, seat: usize) -> bool {
        usize::from(self.whom) == seat
    }

    /// A blow from `from` on it: `None` when it lies already, and whether it
    /// was the last it took.
    pub fn struck(&mut self, from: V2) -> Option<bool> {
        if self.does == Does::Lies {
            return None;
        }
        self.life = self.life.saturating_sub(1);
        self.stop = beat::stop(0.4);
        let beaten = self.life == 0;
        if beaten {
            (self.does, self.t) = (Does::Lies, 0.0);
        } else if self.does != Does::Hews || self.t > GUARD_HEW.warn {
            // Midway in its warning it goes on: the warning stays true.
            (self.does, self.t) = (Does::Hurts, 0.0);
            self.yaw = yaw_to(self.body.at, from);
        }
        Some(beaten)
    }
}

/// A step for all of them.
pub fn step(world: &mut World) {
    // No more strike at a time than there are to strike at, and one more.
    let stand = |h: &&crate::Hero| h.here && h.act != Act::Lies;
    let there = world.heroes.iter().filter(stand).count();
    let busy = world.guards.iter().filter(|g| g.does == Does::Hews).count();
    let mut may = Tokens::new(there.min(2), busy);
    for k in 0..GUARDS {
        guard_step(world, k, &mut may);
    }
}

fn guard_step(world: &mut World, k: usize, may: &mut Tokens) {
    let mut g = world.guards[k];
    if g.stop > 0.0 {
        world.guards[k].stop -= DT;
        return;
    }
    let was = g.t;
    g.t += DT;
    let at = g.body.at;
    // Whom it sees best: the nearest who stands.
    let near = world
        .heroes
        .iter()
        .enumerate()
        .filter(|(_, h)| h.here && h.act != Act::Lies)
        .map(|(seat, h)| (seat, h.body.at, far(at, h.body.at)))
        .min_by(|a, b| a.2.total_cmp(&b.2));
    let mut go = [0.0; 2];
    let mut told = None;
    match g.does {
        Does::Stands => {
            if near.is_some_and(|(_, _, d)| d < SEES) {
                (g.does, g.t) = (Does::Hunts, 0.0);
            }
            if far(at, POSTS[k]) > 0.6 {
                thinks(world.step, k, &mut g, POSTS[k]);
                go = ahead(yaw_to(at, g.to)).map(|v| 0.6 * FAST * v);
                g.yaw = turns(g.yaw, yaw_to(at, g.to), 5.0 * DT);
            }
        }
        Does::Hunts => match near.filter(|n| n.2 < LOSES) {
            None => (g.does, g.t) = (Does::Stands, 0.0),
            Some((seat, there, d)) => {
                g.whom = seat as u8;
                if d < NEAR && g.t > 0.35 && may.take() {
                    (g.does, g.t) = (Does::Hews, 0.0);
                    told = Some(What::Warns);
                } else if d > NEAR {
                    thinks(world.step, k, &mut g, there);
                    go = ahead(yaw_to(at, g.to)).map(|v| FAST * v);
                } else {
                    // It waits for its turn and goes round.
                    let side = if k.is_multiple_of(2) { 1.0 } else { -1.0 };
                    let [x, z] = ahead(yaw_to(at, there));
                    go = [side * z * 1.1, -side * x * 1.1];
                }
                let face = if d < 5.0 { there } else { g.to };
                g.yaw = turns(g.yaw, yaw_to(at, face), 7.0 * DT);
            }
        },
        Does::Hews => {
            // It follows with its eyes, but not all the way: there is time to
            // step aside.
            if g.t < 0.7 * GUARD_HEW.warn {
                let there = world.heroes[usize::from(g.whom)].body.at;
                g.yaw = turns(g.yaw, yaw_to(at, there), 4.0 * DT);
            }
            match GUARD_HEW.went(was, g.t) {
                Went::Bites => {
                    told = Some(What::Strikes);
                    go = ahead(g.yaw).map(|v| 6.0 * v);
                    for seat in 0..crate::SEATS {
                        let hero = &world.heroes[seat];
                        if hero.here && reaches(at, g.yaw, hero.body.at, REACH, 0.4) {
                            world.hurts(seat, at);
                        }
                    }
                }
                Went::Over => (g.does, g.t) = (Does::Hunts, 0.0),
                Went::On => {}
            }
        }
        Does::Hurts => {
            go = ahead(g.yaw).map(|v| -2.6 * beat::flinch(g.t) * v);
            if g.t >= crate::HURTS {
                (g.does, g.t) = (Does::Hunts, 0.0);
            }
        }
        Does::Lies => {}
    }
    // They keep a little apart.
    if g.does != Does::Lies {
        for (j, other) in world.guards.iter().enumerate() {
            let d = far(at, other.body.at);
            if j != k && other.does != Does::Lies && d < 1.1 {
                let [x, z] = ahead(yaw_to(other.body.at, at));
                go = [go[0] + 1.5 * x, go[1] + 1.5 * z];
            }
        }
    }
    g.goes = go;
    let ask = walk::Ask {
        go,
        ..walk::Ask::default()
    };
    g.body.step(&Hill, &Gait::HUMAN, &ask);
    g.body.at = hill::keeps(g.body.at);
    world.guards[k] = g;
    if let Some(what) = told {
        world.tells(what, at, 100 + k as u8);
    }
}

/// Which way it goes first to come to `goal`: thought of four times a second,
/// each at a time of its own, for it is the dearest thing a guard does.
fn thinks(step: u32, k: usize, g: &mut Guard, goal: V2) {
    let turn = 5 * k as u32;
    if step % 15 != turn % 15 {
        return;
    }
    let at = g.body.at;
    let ways = hill::WAYS.get();
    let way = if hill::clear(at, goal) {
        Some(goal)
    } else {
        let to = ways.to(goal, &hill::clear);
        to.from(at, &hill::clear).map(|w| w.to)
    };
    // Without a way it tries another side, and thinks again.
    let aside = chance(step, k as u32, 5) - 0.5;
    g.to = way.unwrap_or([goal[0] + 6.0 * aside, goal[1] - 6.0 * aside]);
}
