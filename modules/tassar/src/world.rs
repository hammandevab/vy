//! The game: two dogs, what they stand on and what their buttons move.
//!
//! The world goes in steps of 4 ms whatever the frames take, so the same
//! keys at the same times give the same game. In a step the wires read
//! their buttons, the movers move and carry what stands on them, those
//! who walk about take their step and so does the boss, and then the
//! dogs: the one that is stood on first, so that the one on its head
//! goes along.

use crate::course::{Course, Drive, Kind, MobKind, Skin, Who, CHANNELS};
use crate::math::{add, approach, heading, scale, sqrt, sub, Aabb, SKIN, V3};
use alloc::rc::Rc;
use alloc::vec::Vec;

/// One step of the world.
pub const STEP_MS: i32 = 4;
const DT: f32 = STEP_MS as f32 / 1000.0;
/// The most of a frame's time the world makes up for: a frame that took
/// longer was the page standing still.
const MAX_FRAME_MS: i32 = 100;

/// Half the width of a dog, and how tall it is: its head is something
/// for the other to stand on.
pub const HALF: f32 = 0.34;
pub const TALL: f32 = 1.45;
/// Running, units a second, and how fast a dog gets there.
pub const SPEED: f32 = 5.2;
const ACCEL_GROUND: f32 = 46.0;
const ACCEL_AIR: f32 = 24.0;
const GRAVITY: f32 = 32.0;
/// A jump: 1.72 high with the key held, 0.3 with a tap.
const JUMP: f32 = 10.5;
const JUMP_CUT: f32 = 4.5;
const FALL_MAX: f32 = 26.0;
/// A jump still counts this long after the ground is gone, and a press
/// this long before it comes.
const COYOTE_MS: i32 = 100;
const BUFFER_MS: i32 = 130;
/// A step this high is walked up.
const STEP_UP: f32 = 0.3;
/// How far apart the two may go: the eye must hold them both.
pub const LEASH: f32 = 18.0;
/// How near the middles of two dogs must be for one to stand on the
/// other's head.
const HEAD: f32 = 0.66;
/// Half the side of a button, and of what counts as standing on it.
pub const PLATE: f32 = 0.8;
/// How near a meeting place and the mat at the kennel a dog must be.
pub const SPOT: f32 = 1.9;
pub const GOAL: f32 = 2.1;
/// A dog turns this fast towards where it runs, radians a second.
const TURN: f32 = 14.0;
/// The legs' swing in radians for each unit run.
const STRIDE: f32 = 3.4;
/// A mover that stops after going up at least this fast lets go of what
/// stands on it.
const THROW_MIN: f32 = 6.0;
/// Between the hops of two that have reached the kennel.
const CHEER_MS: i32 = 760;
/// How fast a dog goes up from what it has come down on: 1 up with the
/// key held, a hop without. From the top of the low ones (0.8) that is
/// not up to where the tall ones are squashed from (2.3 less
/// `FROM_ABOVE`).
const BOUNCE: f32 = 8.0;
/// Feet this far under the top of one who walks about still came from
/// above.
const FROM_ABOVE: f32 = 0.35;
/// A chaser sees a dog this far outside its yard.
const CHASER_SEES: f32 = 1.5;

/// Half the width of one who walks about, and how tall it is.
pub const fn mob_size(kind: MobKind) -> (f32, f32) {
    match kind {
        // With a dog's half (0.34) wider than a button's (`PLATE`): the
        // button one sleeps on is not stood on beside it.
        MobKind::Walker => (0.5, 0.8),
        MobKind::Chaser => (0.45, 0.95),
        // Taller than a dog jumps: 1.72.
        MobKind::Tall => (0.6, 2.3),
    }
}

/// Half the width of the boss, and how tall: a dog gets up 2 by itself.
pub const BOSS_HALF: f32 = 1.3;
pub const BOSS_TALL: f32 = 2.6;
/// It looks at its dog this long, then runs this fast.
const AIM_MS: i32 = 1_500;
const CHARGE: f32 = 10.0;
/// Run into a wall it stands this long; into a barrier, this long, and
/// can be stood on.
const DAZE_MS: i32 = 800;
pub const STUN_MS: i32 = 9_000;
/// After a hit it throws off what stands on it and is harmless a while.
const HIT_MS: i32 = 1_200;
/// Back to where it waits.
const HOMEWARD: f32 = 3.5;
/// A dog whose feet are this near its floor is on it.
const ON_FLOOR: f32 = 0.15;
/// Who may press the button on its top for each hit: anyone, then each
/// in turn.
pub const BOSS_BUTTON: [Option<Who>; 3] = [None, Some(Who::Lakrits), Some(Who::Kex)];

/// What a dog stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Air,
    Block(u16),
    Mover(u16),
    /// The other dog's head.
    Friend,
    /// The top of the boss.
    Boss,
}

/// The keys of one dog.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// -1 to 1: left to right, and towards the eye to away from it.
    pub x: f32,
    pub z: f32,
    /// The jump key is held: the jump goes all the way up.
    pub hold: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dog {
    /// The middle of its feet.
    pub pos: V3,
    pub vel: V3,
    /// Where it looks: 0 is away from the eye, a quarter turn is right.
    pub face: f32,
    pub ground: Ground,
    /// How far through their swing the legs are, in radians.
    pub stride: f32,
    /// How fast it runs over the ground, for the legs.
    pub speed: f32,
    /// Since it last left the ground, landed, and was put in the world.
    pub air_ms: i32,
    pub land_ms: i32,
    pub spawn_ms: i32,
    coyote_ms: i32,
    buffer_ms: i32,
    /// Going up by its own jump: letting the key go cuts it short.
    jumping: bool,
    /// The speed of what it jumped from, kept in the air.
    drift: [f32; 2],
    /// The speed of the belt it last stood on: a jump just after
    /// stepping off its edge takes that along too.
    belt: [f32; 2],
    /// What a mover under it moved in this step.
    carried: V3,
    /// How far it moved in its last step, for the one on its head.
    moved: V3,
}

impl Dog {
    fn at(pos: V3) -> Dog {
        Dog {
            pos,
            vel: [0.0; 3],
            face: 0.0,
            ground: Ground::Air,
            stride: 0.0,
            speed: 0.0,
            air_ms: 0,
            land_ms: 1_000,
            spawn_ms: 0,
            coyote_ms: 0,
            buffer_ms: 0,
            jumping: false,
            drift: [0.0; 2],
            belt: [0.0; 2],
            carried: [0.0; 3],
            moved: [0.0; 3],
        }
    }

    pub fn grounded(&self) -> bool {
        self.ground != Ground::Air
    }
}

fn body(pos: V3) -> Aabb {
    Aabb {
        min: [pos[0] - HALF, pos[1], pos[2] - HALF],
        max: [pos[0] + HALF, pos[1] + TALL, pos[2] + HALF],
    }
}

/// A mover as it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moving {
    /// Its corner with the smallest coordinates.
    pub pos: V3,
    pub vel: V3,
    /// How far from `a` to `b` it is, 0 to 1.
    pub t: f32,
    dir: f32,
    rest_ms: i32,
    /// A robot that runs: it is not to be touched.
    pub live: bool,
}

/// One who walks about, as it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Critter {
    /// The middle of its feet.
    pub pos: V3,
    pub face: f32,
    /// Not squashed yet; and since it was.
    pub alive: bool,
    pub gone_ms: i32,
    /// A chaser that has a dog to run after.
    pub chasing: bool,
    t: f32,
    dir: f32,
    rest_ms: i32,
}

/// What the boss is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    /// At home, nobody on its floor.
    Wait,
    /// Turning to the dog on its floor.
    Aim,
    Charge,
    /// Run into a wall.
    Dazed,
    /// Run into a barrier, or its power cut: harmless, and its button
    /// can be pressed.
    Stunned,
    /// Just hit: it throws off what stands on it.
    Hit,
    /// On its way home.
    Return,
    /// Hit three times.
    Done,
}

impl Mood {
    /// A dog that touches it now is back at the meeting place.
    pub fn harms(self) -> bool {
        !matches!(self, Mood::Stunned | Mood::Hit | Mood::Done)
    }
}

/// The boss as it is now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossNow {
    /// The middle of its underside.
    pub pos: V3,
    pub face: f32,
    pub mood: Mood,
    /// How long it has been in its mood.
    pub ms: i32,
    pub hits: u8,
    /// Per barrier: a run that ended in it and in a hit has broken it.
    pub broken: [bool; 2],
    /// Per barrier: it was up when this run began. One that comes up
    /// while the boss runs does not stop it.
    armed: [bool; 2],
    dir: [f32; 2],
    /// The barrier it has run into.
    trap: Option<usize>,
    /// It is stunned by its power being cut, for as long as it is.
    by_cut: bool,
}

fn boss_body(pos: V3) -> Aabb {
    Aabb {
        min: [pos[0] - BOSS_HALF, pos[1], pos[2] - BOSS_HALF],
        max: [pos[0] + BOSS_HALF, pos[1] + BOSS_TALL, pos[2] + BOSS_HALF],
    }
}

/// A wire as it is now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chan {
    pub on: bool,
    /// It has been on.
    pub latched: bool,
    linger_ms: i32,
}

struct Solid {
    at: Aabb,
    only: Option<Who>,
    ground: Ground,
}

pub struct World {
    pub course: Rc<Course>,
    pub dogs: [Dog; 2],
    pub movers: Vec<Moving>,
    /// Per button: a dog stands on it.
    pub pressed: Vec<bool>,
    pub chan: [Chan; CHANNELS],
    /// The meeting place the two start again from.
    pub spot: usize,
    /// When they last got a new one, on the world's clock.
    pub spot_ms: i32,
    /// Per bone: taken.
    pub bones: Vec<bool>,
    pub taken: u32,
    pub falls: u32,
    /// The world's clock, and the time of the run: it stops at the kennel.
    pub clock_ms: i32,
    pub time_ms: i32,
    pub won: bool,
    /// Those who walk about, and how many have been squashed.
    pub mobs: Vec<Critter>,
    pub squashed: u32,
    pub boss: Option<BossNow>,
    carry_ms: i32,
    /// Per dog: the jump key went down since the last step.
    jump: [bool; 2],
    solids: Vec<Solid>,
}

impl World {
    pub fn new(course: Rc<Course>) -> World {
        let solids = course
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| Solid {
                at: b.at,
                only: match b.skin {
                    Skin::Only(who) => Some(who),
                    _ => None,
                },
                ground: Ground::Block(i as u16),
            })
            .chain(course.movers.iter().enumerate().map(|(i, m)| Solid {
                at: Aabb {
                    min: m.a,
                    max: add(m.a, m.size),
                },
                only: None,
                ground: Ground::Mover(i as u16),
            }))
            // The boss last.
            .chain(course.boss.iter().map(|b| Solid {
                at: boss_body(b.home),
                only: None,
                ground: Ground::Boss,
            }))
            .collect();
        let mobs = course
            .mobs
            .iter()
            .map(|m| Critter {
                pos: m.a,
                // One that stands or sleeps where it is looks at the eye.
                face: if m.a == m.b || m.speed <= 0.0 || m.kind == MobKind::Chaser {
                    core::f32::consts::PI
                } else {
                    heading(m.b[0] - m.a[0], m.b[2] - m.a[2])
                },
                alive: true,
                gone_ms: 0,
                chasing: false,
                t: 0.0,
                dir: 1.0,
                rest_ms: 0,
            })
            .collect();
        let boss = course.boss.map(|b| BossNow {
            pos: b.home,
            face: core::f32::consts::PI,
            mood: Mood::Wait,
            ms: 0,
            hits: 0,
            broken: [false; 2],
            armed: [false; 2],
            dir: [0.0; 2],
            trap: None,
            by_cut: false,
        });
        let movers = course
            .movers
            .iter()
            .map(|m| Moving {
                pos: m.a,
                vel: [0.0; 3],
                t: 0.0,
                dir: 1.0,
                rest_ms: 0,
                live: m.kind == Kind::Robot,
            })
            .collect();
        let start = course.spots[0];
        let mut world = World {
            dogs: [
                Dog::at(add(start, [-1.0, 0.0, 0.0])),
                Dog::at(add(start, [1.0, 0.0, 0.0])),
            ],
            movers,
            pressed: alloc::vec![false; course.plates.len()],
            chan: [Chan::default(); CHANNELS],
            spot: 0,
            spot_ms: -10_000,
            bones: alloc::vec![false; course.bones.len()],
            taken: 0,
            falls: 0,
            clock_ms: 0,
            time_ms: 0,
            won: false,
            mobs,
            squashed: 0,
            boss,
            carry_ms: 0,
            jump: [false; 2],
            solids,
            course,
        };
        // Both stand before the first frame.
        world.step([Input::default(); 2]);
        world.clock_ms = 0;
        world.time_ms = 0;
        world
    }

    /// The jump key of dog `who` went down.
    pub fn press_jump(&mut self, who: usize) {
        self.jump[who] = true;
    }

    /// Let `dt_ms` of a frame pass with the keys as `input`.
    pub fn advance(&mut self, dt_ms: i32, input: [Input; 2]) {
        self.carry_ms += dt_ms.clamp(0, MAX_FRAME_MS);
        while self.carry_ms >= STEP_MS {
            self.carry_ms -= STEP_MS;
            self.step(input);
        }
    }

    /// Both dogs back to the meeting place: for when one of them cannot
    /// get on. It is no fall.
    pub fn regroup(&mut self) {
        self.drop_in(0);
        self.drop_in(1);
    }

    /// Both dogs to the next meeting place, or (`last`) to just before
    /// the mat at the kennel: only for looking at a course.
    #[cfg(feature = "peek")]
    pub fn peek(&mut self, last: bool) {
        if last {
            let goal = self.course.goal;
            for (i, side) in [-0.8, 0.8].into_iter().enumerate() {
                self.dogs[i] = Dog::at(add(goal, [side, 0.5, -3.4]));
            }
        } else {
            self.spot = (self.spot + 1) % self.course.spots.len();
            self.regroup();
        }
    }

    fn step(&mut self, mut input: [Input; 2]) {
        let course = self.course.clone();
        self.clock_ms += STEP_MS;
        if self.won {
            // At the kennel the keys are let go, and the two hop in turn.
            input = [Input::default(); 2];
            let beat = self.clock_ms / CHEER_MS;
            let turn = (beat % 2) as usize;
            input[turn].hold = true;
            if beat != (self.clock_ms - STEP_MS) / CHEER_MS {
                self.jump[turn] = true;
            }
        } else {
            self.time_ms += STEP_MS;
        }
        self.wires(&course);
        self.move_movers(&course);
        self.move_mobs(&course);
        self.move_boss(&course);
        let order = if self.dogs[0].ground == Ground::Friend {
            [1, 0]
        } else {
            [0, 1]
        };
        for i in order {
            self.step_dog(i, input[i], &course);
        }
        self.jump = [false; 2];
        self.buttons(&course);
        self.gather(&course);
    }

    /// The wires read their buttons, as the last step left them.
    fn wires(&mut self, course: &Course) {
        for (c, chan) in self.chan.iter_mut().enumerate() {
            let (mut plates, mut down) = (0, 0);
            for (p, plate) in course.plates.iter().enumerate() {
                if usize::from(plate.channel) == c {
                    plates += 1;
                    down += u32::from(self.pressed[p]);
                }
            }
            let wire = course.wires[c];
            let now = if wire.all {
                plates > 0 && down == plates
            } else {
                down > 0
            };
            if now {
                chan.linger_ms = wire.linger_ms;
            } else if chan.linger_ms > 0 {
                chan.linger_ms -= STEP_MS;
            }
            chan.on = now || chan.linger_ms > 0;
            chan.latched |= chan.on;
        }
        // What the boss held shut it lets go of when it is done.
        if let (Some(def), Some(b)) = (course.boss, self.boss) {
            if b.mood == Mood::Done {
                let chan = &mut self.chan[usize::from(def.done)];
                chan.on = true;
                chan.latched = true;
            }
        }
    }

    /// How fast the top of block `i` runs along x and z, when it is a
    /// belt that runs.
    pub fn belt(&self, i: u16) -> Option<[f32; 2]> {
        self.course
            .belts
            .iter()
            .find(|b| b.block == i)
            .filter(|b| !b.stop.is_some_and(|c| self.chan[usize::from(c)].on))
            .map(|b| b.vel)
    }

    /// The boss has been hit this often; 0 where there is none.
    pub fn hits(&self) -> u8 {
        self.boss.map_or(0, |b| b.hits)
    }

    /// How long the wire stays on with no dog on its buttons, of its
    /// whole time: 0 when it is off or held.
    pub fn lingering(&self, channel: usize) -> f32 {
        let whole = self.course.wires[channel].linger_ms;
        let held = self
            .course
            .plates
            .iter()
            .zip(&self.pressed)
            .any(|(p, down)| usize::from(p.channel) == channel && *down);
        if whole == 0 || held {
            0.0
        } else {
            self.chan[channel].linger_ms as f32 / whole as f32
        }
    }

    fn move_movers(&mut self, course: &Course) {
        let blocks = course.blocks.len();
        for (k, m) in course.movers.iter().enumerate() {
            let s = &mut self.movers[k];
            let before = s.pos;
            let way = sub(m.b, m.a);
            let len = sqrt(way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).max(1e-3);
            let was = s.t;
            match m.drive {
                Drive::Hold(c) | Drive::Latch(c) => {
                    let chan = self.chan[usize::from(c)];
                    // A barrier the boss has broken stays down.
                    let broken = course.boss.zip(self.boss).is_some_and(|(def, b)| {
                        (0..2).any(|n| usize::from(def.traps[n]) == k && b.broken[n])
                    });
                    let on = !broken
                        && match m.drive {
                            Drive::Hold(_) => chan.on,
                            _ => chan.latched,
                        };
                    let (to, speed) = if on { (1.0, m.out) } else { (0.0, m.back) };
                    s.t = approach(s.t, to, speed * DT / len);
                }
                Drive::Loop { rest_ms } => swing(s, m.out * DT / len, rest_ms),
                Drive::Unless(c) => {
                    s.live = !self.chan[usize::from(c)].on;
                    if s.live {
                        swing(s, m.out * DT / len, 300);
                    }
                }
            }
            let mut next = add(m.a, scale(way, s.t));
            if next[1] < before[1] {
                // What comes down stops on the head of a dog under it,
                // and waits there until the dog has gone.
                let slab = Aabb {
                    min: next,
                    max: add(next, m.size),
                };
                let under = self.dogs.iter().any(|d| {
                    d.ground != Ground::Mover(k as u16)
                        && d.pos[1] + TALL <= before[1] + 0.05
                        && body(d.pos).overlaps(&slab)
                });
                if under {
                    s.t = was;
                    next = before;
                }
            }
            s.pos = next;
            let delta = sub(s.pos, before);
            s.vel = scale(delta, 1.0 / DT);
            let thrown = was < 1.0 && s.t >= 1.0 && m.out >= THROW_MIN && way[1] > 0.0;
            for dog in &mut self.dogs {
                if dog.ground == Ground::Mover(k as u16) {
                    dog.carried = add(dog.carried, delta);
                    if thrown {
                        // It stops, and what stood on it goes on up.
                        dog.vel[1] = m.out;
                        dog.ground = Ground::Air;
                        dog.jumping = false;
                        dog.coyote_ms = 0;
                        dog.air_ms = 0;
                    }
                }
            }
            self.solids[blocks + k].at = Aabb {
                min: s.pos,
                max: add(s.pos, m.size),
            };
        }
    }

    /// Those who walk about take their step.
    fn move_mobs(&mut self, course: &Course) {
        let hits = self.hits();
        for (k, m) in course.mobs.iter().enumerate() {
            let c = &mut self.mobs[k];
            if !c.alive {
                c.gone_ms += STEP_MS;
                continue;
            }
            if m.wakes > hits {
                continue;
            }
            match m.kind {
                MobKind::Walker | MobKind::Tall => {
                    let way = sub(m.b, m.a);
                    let len = sqrt(way[0] * way[0] + way[2] * way[2]);
                    if m.speed <= 0.0 || len < 1e-3 {
                        continue;
                    }
                    if c.rest_ms > 0 {
                        c.rest_ms -= STEP_MS;
                        continue;
                    }
                    c.t += c.dir * m.speed * DT / len;
                    if c.t >= 1.0 {
                        c.t = 1.0;
                        c.dir = -1.0;
                        c.rest_ms = 250;
                    } else if c.t <= 0.0 {
                        c.t = 0.0;
                        c.dir = 1.0;
                        c.rest_ms = 250;
                    }
                    c.pos = add(m.a, scale(way, c.t));
                    c.face = heading(way[0] * c.dir, way[2] * c.dir);
                }
                MobKind::Chaser => {
                    let lo = [m.a[0].min(m.b[0]), m.a[2].min(m.b[2])];
                    let hi = [m.a[0].max(m.b[0]), m.a[2].max(m.b[2])];
                    // The nearest dog on its ground, in its yard or
                    // just outside: it runs at that one as far as the
                    // yard goes, and home to the middle with none.
                    let mut to = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])];
                    let mut best = f32::MAX;
                    c.chasing = false;
                    for d in &self.dogs {
                        let seen = (d.pos[1] - c.pos[1]).abs() < 1.2
                            && d.pos[0] > lo[0] - CHASER_SEES
                            && d.pos[0] < hi[0] + CHASER_SEES
                            && d.pos[2] > lo[1] - CHASER_SEES
                            && d.pos[2] < hi[1] + CHASER_SEES;
                        let (dx, dz) = (d.pos[0] - c.pos[0], d.pos[2] - c.pos[2]);
                        let far = dx * dx + dz * dz;
                        if seen && far < best {
                            best = far;
                            to = [d.pos[0].clamp(lo[0], hi[0]), d.pos[2].clamp(lo[1], hi[1])];
                            c.chasing = true;
                        }
                    }
                    let (dx, dz) = (to[0] - c.pos[0], to[1] - c.pos[2]);
                    let far = sqrt(dx * dx + dz * dz);
                    if far > 0.02 {
                        let step = (m.speed * DT).min(far) / far;
                        c.pos[0] += dx * step;
                        c.pos[2] += dz * step;
                        c.face = heading(dx, dz);
                    }
                }
            }
        }
    }

    /// The boss takes its step.
    fn move_boss(&mut self, course: &Course) {
        let (Some(def), Some(mut b)) = (course.boss, self.boss) else {
            return;
        };
        b.ms += STEP_MS;
        let floor = def.home[1];
        // The dog on its floor that is nearest to it.
        let mut prey: Option<V3> = None;
        let mut best = f32::MAX;
        for d in &self.dogs {
            let on_floor = d.pos[1] < floor + ON_FLOOR
                && d.pos[0] > def.yard.min[0]
                && d.pos[0] < def.yard.max[0]
                && d.pos[2] > def.yard.min[2]
                && d.pos[2] < def.yard.max[2];
            let (dx, dz) = (d.pos[0] - b.pos[0], d.pos[2] - b.pos[2]);
            if on_floor && dx * dx + dz * dz < best {
                best = dx * dx + dz * dz;
                prey = Some(d.pos);
            }
        }
        let cut = b.hits >= 2 && self.chan[usize::from(def.cut)].on;
        let to = |b: &mut BossNow, mood: Mood| {
            b.mood = mood;
            b.ms = 0;
        };
        if cut && b.mood.harms() {
            b.by_cut = true;
            to(&mut b, Mood::Stunned);
        }
        match b.mood {
            Mood::Wait => {
                if prey.is_some() {
                    to(&mut b, Mood::Aim);
                }
            }
            Mood::Aim => match prey {
                None => to(&mut b, Mood::Wait),
                Some(p) => {
                    let (dx, dz) = (p[0] - b.pos[0], p[2] - b.pos[2]);
                    b.face = turn_towards(b.face, heading(dx, dz), 6.0 * DT);
                    if b.ms >= AIM_MS {
                        let far = sqrt(dx * dx + dz * dz).max(1e-3);
                        b.dir = [dx / far, dz / far];
                        b.face = heading(dx, dz);
                        for n in 0..2 {
                            let up = self.movers[usize::from(def.traps[n])].t >= 1.0;
                            b.armed[n] = up && !b.broken[n];
                        }
                        to(&mut b, Mood::Charge);
                    }
                }
            },
            Mood::Charge => {
                b.pos[0] += b.dir[0] * CHARGE * DT;
                b.pos[2] += b.dir[1] * CHARGE * DT;
                let body = boss_body(b.pos);
                for n in 0..2 {
                    let k = usize::from(def.traps[n]);
                    let (m, s) = (&course.movers[k], &self.movers[k]);
                    let up = Aabb {
                        min: s.pos,
                        max: add(s.pos, m.size),
                    };
                    if b.armed[n] && s.t > 0.5 && body.overlaps(&up) {
                        b.pos[0] -= b.dir[0] * CHARGE * DT;
                        b.pos[2] -= b.dir[1] * CHARGE * DT;
                        b.trap = Some(n);
                        b.by_cut = false;
                        to(&mut b, Mood::Stunned);
                    }
                }
                // The walls of its yard.
                let lo = [def.yard.min[0] + BOSS_HALF, def.yard.min[2] + BOSS_HALF];
                let hi = [def.yard.max[0] - BOSS_HALF, def.yard.max[2] - BOSS_HALF];
                let held = [b.pos[0].clamp(lo[0], hi[0]), b.pos[2].clamp(lo[1], hi[1])];
                if b.mood == Mood::Charge && (held[0] != b.pos[0] || held[1] != b.pos[2]) {
                    b.pos[0] = held[0];
                    b.pos[2] = held[1];
                    to(&mut b, Mood::Dazed);
                }
            }
            Mood::Dazed => {
                if b.ms >= DAZE_MS {
                    to(&mut b, Mood::Return);
                }
            }
            Mood::Stunned => {
                // The button is pressed by the one whose it is, whoever
                // else stands there.
                let want = BOSS_BUTTON[usize::from(b.hits).min(2)];
                let pressed = (0..2).any(|i| {
                    self.dogs[i].ground == Ground::Boss && want.is_none_or(|w| w == Who::BOTH[i])
                });
                if pressed {
                    b.hits += 1;
                    if let Some(n) = b.trap.take() {
                        b.broken[n] = true;
                    }
                    if b.hits >= 3 {
                        to(&mut b, Mood::Done);
                    } else {
                        to(&mut b, Mood::Hit);
                        // What stands on it is thrown off, towards the
                        // eye.
                        for d in &mut self.dogs {
                            if d.ground == Ground::Boss {
                                d.vel[1] = 9.5;
                                d.drift = [0.0, -4.0];
                                d.ground = Ground::Air;
                                d.jumping = false;
                                d.coyote_ms = 0;
                                d.air_ms = 0;
                            }
                        }
                    }
                } else if (b.by_cut && !cut) || (!b.by_cut && b.ms >= STUN_MS) {
                    b.trap = None;
                    to(&mut b, Mood::Return);
                }
            }
            Mood::Hit => {
                if b.ms >= HIT_MS {
                    to(&mut b, Mood::Return);
                }
            }
            Mood::Return => {
                let (dx, dz) = (def.home[0] - b.pos[0], def.home[2] - b.pos[2]);
                let far = sqrt(dx * dx + dz * dz);
                if far <= HOMEWARD * DT {
                    b.pos = def.home;
                    to(&mut b, Mood::Wait);
                } else {
                    b.pos[0] += dx / far * HOMEWARD * DT;
                    b.pos[2] += dz / far * HOMEWARD * DT;
                    b.face = turn_towards(b.face, heading(dx, dz), 6.0 * DT);
                }
            }
            Mood::Done => {}
        }
        if let Some(solid) = self.solids.last_mut() {
            solid.at = boss_body(b.pos);
        }
        self.boss = Some(b);
    }

    fn step_dog(&mut self, i: usize, input: Input, course: &Course) {
        let friend = self.dogs[1 - i];
        let who = Who::BOTH[i];
        let mut d = self.dogs[i];
        let start = d.pos;
        d.spawn_ms += STEP_MS;
        d.land_ms += STEP_MS;

        // What it stands on moved, and took it along.
        let mut carry = core::mem::take(&mut d.carried);
        if d.ground == Ground::Friend {
            carry = add(carry, friend.moved);
        }
        match d.ground {
            Ground::Block(k) => {
                d.belt = self.belt(k).unwrap_or([0.0; 2]);
                carry = add(carry, [d.belt[0] * DT, 0.0, d.belt[1] * DT]);
            }
            Ground::Air => {}
            _ => d.belt = [0.0; 2],
        }
        d.pos = add(d.pos, carry);
        if !self.unstick(who, &mut d) {
            // Squeezed between two things: back to the meeting place.
            self.fall(i);
            return;
        }

        // The keys: a run, held back at the end of the leash.
        let (mut ix, mut iz) = (input.x, input.z);
        if ix != 0.0 && iz != 0.0 {
            ix *= core::f32::consts::FRAC_1_SQRT_2;
            iz *= core::f32::consts::FRAC_1_SQRT_2;
        }
        let mut want = [ix * SPEED, iz * SPEED];
        let (dx, dz) = (d.pos[0] - friend.pos[0], d.pos[2] - friend.pos[2]);
        let apart = sqrt(dx * dx + dz * dz);
        if apart > LEASH {
            let (ax, az) = (dx / apart, dz / apart);
            let away = want[0] * ax + want[1] * az;
            if away > 0.0 {
                want[0] -= ax * away;
                want[1] -= az * away;
            }
        }
        let grounded = d.grounded();
        let accel = DT * if grounded { ACCEL_GROUND } else { ACCEL_AIR };
        d.vel[0] = approach(d.vel[0], want[0], accel);
        d.vel[2] = approach(d.vel[2], want[1], accel);
        d.speed = sqrt(d.vel[0] * d.vel[0] + d.vel[2] * d.vel[2]);
        if d.speed > 0.5 {
            d.face = turn_towards(d.face, heading(d.vel[0], d.vel[2]), TURN * DT);
        }
        if grounded {
            d.stride += d.speed * DT * STRIDE;
            if d.stride > core::f32::consts::TAU {
                d.stride -= core::f32::consts::TAU;
            }
            d.air_ms = 0;
            d.coyote_ms = COYOTE_MS;
        } else {
            d.air_ms += STEP_MS;
            d.coyote_ms -= STEP_MS;
        }

        // The jump.
        if self.jump[i] {
            d.buffer_ms = BUFFER_MS;
        }
        if d.buffer_ms > 0 {
            d.buffer_ms -= STEP_MS;
            if d.coyote_ms > 0 {
                d.vel[1] = JUMP;
                d.jumping = true;
                d.coyote_ms = 0;
                d.buffer_ms = 0;
                d.drift = match d.ground {
                    Ground::Mover(k) => {
                        let v = self.movers[usize::from(k)].vel;
                        [v[0], v[2]]
                    }
                    // A jump from a belt that runs does not outrun it,
                    // nor one made just after stepping off its edge.
                    Ground::Block(k) => self.belt(k).unwrap_or([0.0; 2]),
                    Ground::Air => d.belt,
                    _ => [0.0; 2],
                };
                d.ground = Ground::Air;
                d.air_ms = 0;
            }
        }
        if d.jumping && !input.hold && d.vel[1] > JUMP_CUT {
            d.vel[1] = JUMP_CUT;
        }
        if d.vel[1] <= 0.0 {
            d.jumping = false;
        }
        d.vel[1] = (d.vel[1] - GRAVITY * DT).max(-FALL_MAX);

        // Sideways and away, stopped by what is in the way, up a low step.
        for axis in [0, 2] {
            let drift = if d.grounded() { 0.0 } else { d.drift[axis / 2] };
            let step = (d.vel[axis] + drift) * DT;
            if step == 0.0 {
                continue;
            }
            d.pos[axis] += step;
            let low = d.pos[1];
            for _ in 0..2 {
                for s in &self.solids {
                    if s.only.is_some_and(|only| only != who) || !body(d.pos).overlaps(&s.at) {
                        continue;
                    }
                    let rise = s.at.max[1] - d.pos[1];
                    if rise <= STEP_UP && (d.grounded() || d.vel[1] <= 0.0) {
                        d.pos[1] = s.at.max[1];
                        continue;
                    }
                    d.pos[axis] = if step > 0.0 {
                        s.at.min[axis] - HALF
                    } else {
                        s.at.max[axis] + HALF
                    };
                    d.vel[axis] = 0.0;
                    d.drift[axis / 2] = 0.0;
                }
            }
            // A step up that something on the step pushed it off again
            // is not taken: else a dog pressed against a wall that
            // stands at the ground's edge hangs there and goes along it.
            if d.pos[1] > low {
                let b = body(d.pos);
                let on_it = self.solids.iter().any(|s| {
                    s.only.is_none_or(|only| only == who)
                        && s.at.max[1] == d.pos[1]
                        && (0..3)
                            .step_by(2)
                            .all(|k| b.min[k] < s.at.max[k] - SKIN && b.max[k] > s.at.min[k] + SKIN)
                });
                if !on_it {
                    d.pos[1] = low;
                }
            }
        }

        // Up or down: onto what is under it, the other's head too.
        let before = d.pos[1];
        let falling = d.vel[1] <= 0.0;
        d.pos[1] += d.vel[1] * DT;
        let was = d.ground;
        d.ground = Ground::Air;
        if d.vel[1] <= 0.0 {
            let mut under: Option<(f32, Ground)> = None;
            let mut try_top = |top: f32, ground: Ground| {
                if top >= d.pos[1] && top <= before + 0.05 && under.is_none_or(|(t, _)| top > t) {
                    under = Some((top, ground));
                }
            };
            let b = body(d.pos);
            for s in &self.solids {
                if s.only.is_some_and(|only| only != who) {
                    continue;
                }
                let over = (0..3)
                    .step_by(2)
                    .all(|k| b.min[k] < s.at.max[k] - SKIN && b.max[k] > s.at.min[k] + SKIN);
                if over {
                    try_top(s.at.max[1], s.ground);
                }
            }
            // The other's head, unless the other stands on this one's.
            if friend.ground != Ground::Friend
                && (d.pos[0] - friend.pos[0]).abs() < HEAD
                && (d.pos[2] - friend.pos[2]).abs() < HEAD
            {
                try_top(friend.pos[1] + TALL, Ground::Friend);
            }
            if let Some((top, ground)) = under {
                d.pos[1] = top;
                d.vel[1] = 0.0;
                d.drift = [0.0; 2];
                d.jumping = false;
                if was == Ground::Air && d.air_ms > 120 {
                    d.land_ms = 0;
                }
                d.ground = ground;
            }
        } else {
            for s in &self.solids {
                if s.only.is_some_and(|only| only != who) {
                    continue;
                }
                if body(d.pos).overlaps(&s.at) && s.at.min[1] >= before + TALL - 0.05 {
                    d.pos[1] = s.at.min[1] - TALL;
                    d.vel[1] = 0.0;
                }
            }
        }

        // What leaves a belt that runs takes its speed along, jumped or
        // not: else the belt is got up along its edge, off it and on
        // again.
        if was != Ground::Air && d.ground == Ground::Air {
            d.drift = d.belt;
        }

        // Those who walk about: squashed from above, and not to be
        // touched from the side.
        let mut bitten = false;
        let hits = self.hits();
        for (k, m) in course.mobs.iter().enumerate() {
            let c = self.mobs[k];
            if !c.alive || m.wakes > hits {
                continue;
            }
            let (half, tall) = mob_size(m.kind);
            let at = Aabb {
                min: [c.pos[0] - half, c.pos[1], c.pos[2] - half],
                max: [c.pos[0] + half, c.pos[1] + tall, c.pos[2] + half],
            };
            if !body(d.pos).overlaps(&at) {
                continue;
            }
            if was == Ground::Air && falling && before >= at.max[1] - FROM_ABOVE {
                if m.only.is_none_or(|only| only == who) {
                    self.mobs[k].alive = false;
                    self.mobs[k].gone_ms = 0;
                    self.squashed += 1;
                }
                d.pos[1] = at.max[1];
                d.vel[1] = BOUNCE;
                d.jumping = true;
                d.ground = Ground::Air;
                d.coyote_ms = 0;
                d.air_ms = 0;
            } else {
                bitten = true;
            }
        }

        // The void, the water and the thorns, the robots that run, and
        // the boss when it is not dazed.
        let b = body(d.pos);
        let wide = Aabb {
            min: sub(b.min, [0.05; 3]),
            max: add(b.max, [0.05; 3]),
        };
        let hurt = course.zones.iter().any(|z| b.overlaps(&z.at))
            || course.movers.iter().zip(&self.movers).any(|(m, s)| {
                m.kind == Kind::Robot
                    && s.live
                    && wide.overlaps(&Aabb {
                        min: s.pos,
                        max: add(s.pos, m.size),
                    })
            })
            || self
                .boss
                .is_some_and(|boss| boss.mood.harms() && wide.overlaps(&boss_body(boss.pos)))
            // A barrier that is up is not to be stood on.
            || matches!(d.ground, Ground::Mover(k)
                if course.movers[usize::from(k)].kind == Kind::Barrier
                    && self.movers[usize::from(k)].t > 0.02);
        if d.pos[1] < course.floor || hurt || bitten {
            self.fall(i);
            return;
        }
        d.moved = sub(d.pos, start);
        self.dogs[i] = d;
    }

    /// Out of what has moved into the dog: up onto it when that is a low
    /// step, else the nearest way out sideways. False when there is none.
    fn unstick(&self, who: Who, d: &mut Dog) -> bool {
        for _ in 0..4 {
            let b = body(d.pos);
            let Some(s) = self
                .solids
                .iter()
                .find(|s| !s.only.is_some_and(|only| only != who) && b.overlaps(&s.at))
            else {
                return true;
            };
            let up = s.at.max[1] - d.pos[1];
            let outs = [
                (s.at.max[0] - b.min[0], 0, 1.0),
                (b.max[0] - s.at.min[0], 0, -1.0),
                (s.at.max[2] - b.min[2], 2, 1.0),
                (b.max[2] - s.at.min[2], 2, -1.0),
            ];
            let mut least = outs[0];
            for out in outs {
                if out.0 < least.0 {
                    least = out;
                }
            }
            if up <= 0.5 && up <= least.0 {
                d.pos[1] = s.at.max[1];
                d.vel[1] = d.vel[1].max(0.0);
            } else {
                d.pos[least.1] += least.2 * least.0;
            }
        }
        let b = body(d.pos);
        !self
            .solids
            .iter()
            .any(|s| !s.only.is_some_and(|only| only != who) && b.overlaps(&s.at))
    }

    fn fall(&mut self, i: usize) {
        self.falls += 1;
        self.drop_in(i);
    }

    /// Dog `i` comes down at the meeting place, on its own side of it.
    fn drop_in(&mut self, i: usize) {
        let spot = self.course.spots[self.spot];
        let side = if i == 0 { -0.75 } else { 0.75 };
        let face = self.dogs[i].face;
        self.dogs[i] = Dog::at(add(spot, [side, 2.4, 0.0]));
        self.dogs[i].face = face;
    }

    fn buttons(&mut self, course: &Course) {
        for (p, plate) in course.plates.iter().enumerate() {
            self.pressed[p] = self.dogs.iter().any(|d| {
                d.grounded()
                    && (d.pos[0] - plate.at[0]).abs() <= PLATE
                    && (d.pos[2] - plate.at[2]).abs() <= PLATE
                    && (d.pos[1] - plate.at[1]).abs() <= 0.25
            });
        }
    }

    /// Both dogs stand within `reach` of `at`: on the ground there, or
    /// one of them on the head of the other who does.
    fn both_at(&self, at: V3, reach: f32) -> bool {
        self.dogs.iter().all(|d| {
            let (dx, dz) = (d.pos[0] - at[0], d.pos[2] - at[2]);
            let up = d.pos[1] - at[1];
            let height = if d.ground == Ground::Friend {
                (up - TALL).abs() <= 0.3
            } else {
                up.abs() <= 0.3
            };
            d.grounded() && dx * dx + dz * dz <= reach * reach && height
        })
    }

    /// Bones, a meeting place, the kennel.
    fn gather(&mut self, course: &Course) {
        for (k, bone) in course.bones.iter().enumerate() {
            if self.bones[k] || self.won {
                continue;
            }
            let near = self.dogs.iter().any(|d| {
                let v = sub(add(d.pos, [0.0, 0.75, 0.0]), *bone);
                v[0] * v[0] + v[1] * v[1] + v[2] * v[2] < 0.95 * 0.95
            });
            if near {
                self.bones[k] = true;
                self.taken += 1;
            }
        }
        for (k, spot) in course.spots.iter().enumerate() {
            if k != self.spot && k > 0 && self.both_at(*spot, SPOT) {
                self.spot = k;
                self.spot_ms = self.clock_ms;
            }
        }
        if !self.won && self.both_at(course.goal, GOAL) {
            self.won = true;
        }
    }
}

#[cfg(test)]
impl World {
    /// The boss as after `hits` hits, dazed at `pos` as by a barrier
    /// (tests).
    pub fn daze_boss(&mut self, hits: u8, pos: V3) {
        if let Some(b) = &mut self.boss {
            b.hits = hits;
            b.pos = pos;
            b.mood = Mood::Stunned;
            b.ms = 0;
            b.by_cut = false;
            b.trap = None;
        }
    }

    /// The boss in `mood` at `pos`, from now (tests).
    pub fn boss_in(&mut self, mood: Mood, pos: V3) {
        if let Some(b) = &mut self.boss {
            b.pos = pos;
            b.mood = mood;
            b.ms = 0;
        }
    }
}

/// A mover that goes back and forth takes a step, and rests at its ends.
fn swing(s: &mut Moving, step: f32, rest_ms: i32) {
    if s.rest_ms > 0 {
        s.rest_ms -= STEP_MS;
        return;
    }
    s.t += s.dir * step;
    if s.t >= 1.0 {
        s.t = 1.0;
        s.dir = -1.0;
        s.rest_ms = rest_ms;
    } else if s.t <= 0.0 {
        s.t = 0.0;
        s.dir = 1.0;
        s.rest_ms = rest_ms;
    }
}

/// The angle `from` turned towards `to` the short way, by at most `step`.
fn turn_towards(from: f32, to: f32, step: f32) -> f32 {
    use core::f32::consts::{PI, TAU};
    let mut diff = to - from;
    while diff > PI {
        diff -= TAU;
    }
    while diff < -PI {
        diff += TAU;
    }
    let mut a = from + diff.clamp(-step, step);
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    a
}
