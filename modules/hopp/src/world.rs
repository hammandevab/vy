//! The world: the figure on a course and the rules.
//!
//! Time moves in steps of [`STEP_MS`] whatever the frames are, so a slow
//! frame cannot push the figure through a floor, and the same keys in the
//! same frames with the same frame times give the same run on every
//! machine (SPEC-5.1.2, SPEC-2.1.5). A frame's milliseconds are spent in
//! whole steps and the rest is kept for the next. The keys are read once
//! a frame, so the same presses over frames of another length are another
//! run, by a few hundredths of a unit a second.

use crate::course::{offset, Course, Kind};
use crate::view::{sqrt, Aabb, V3};
use alloc::rc::Rc;

/// One step of the world.
pub const STEP_MS: i32 = 4;
const DT: f32 = STEP_MS as f32 / 1000.0;
/// Most of one frame's time the world takes: after a longer one the game
/// is that much slower, not that much further.
pub const MAX_FRAME_MS: i32 = 48;
/// Downward acceleration, units per second squared.
pub const GRAVITY: f32 = 32.0;
/// The speed a jump starts with.
pub const JUMP: f32 = 11.0;
/// What a jump's speed is cut to when the key is let go on the way up.
const JUMP_CUT: f32 = 4.5;
/// The speed a spring gives.
pub const SPRING: f32 = 16.0;
/// Running speed, units per second.
pub const RUN: f32 = 5.6;
const ACCEL_GROUND: f32 = 44.0;
const ACCEL_AIR: f32 = 24.0;
const FALL_MAX: f32 = 30.0;
/// How long after walking off an edge a jump still counts.
pub const COYOTE_MS: i32 = 100;
/// How long before landing a press of the jump key is remembered.
const BUFFER_MS: i32 = 132;
/// The figure: half its width and depth, and its height.
pub const HALF: f32 = 0.3;
/// See [`HALF`].
pub const TALL: f32 = 0.9;
/// How thick a platform is.
pub const THICK: f32 = 0.6;
/// Below this the figure has fallen off the level.
pub const FALL_Y: f32 = -9.0;
/// A coin is taken when the figure's middle is this near, squared.
const COIN_REACH2: f32 = 0.75 * 0.75;
/// The beacon is reached when the figure's feet are this near its middle
/// across and away, and no higher above the island than its gem.
pub const BEACON_REACH: f32 = 1.0;
const BEACON_HIGH: f32 = 2.6;
/// The furthest a collision moves the figure along one axis in one step;
/// anything deeper is another axis's to resolve.
const PUSH_MAX: f32 = 0.25;
const DIAGONAL: f32 = core::f32::consts::FRAC_1_SQRT_2;
/// Two boxes this close across the axis that is being set right only
/// touch: the floor the figure stands on is not a wall to it.
const SKIN: f32 = 1.0e-3;
/// The part of the way the figure turns towards where it runs, per step.
const TURN: f32 = 0.12;
/// The hearts a run starts with, and the most it can hold.
pub const HEARTS: u8 = 3;
/// See [`HEARTS`].
pub const MOST_HEARTS: u8 = 5;
/// How long after a hit or a fall nothing hurts the figure.
pub const HURT_MS: i32 = 1400;
/// The speed up a jump on a foe's head gives, and what a hit throws the
/// figure back and up with.
pub const STOMP: f32 = 8.5;
const THROWN: f32 = 4.6;
const THROWN_UP: f32 = 6.0;
/// A foe is jumped on when the figure comes down with its feet in the
/// foe's upper half; lower than that it is run into.
const HEAD: f32 = 0.5;
/// What a coin and a foe are worth.
pub const COIN_POINTS: u32 = 100;
/// See [`COIN_POINTS`].
pub const FOE_POINTS: u32 = 200;

/// `v` moved towards `to` by at most `by`.
fn approach(v: f32, to: f32, by: f32) -> f32 {
    if v < to {
        (v + by).min(to)
    } else {
        (v - by).max(to)
    }
}

/// What the keys say during a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// -1 left, 1 right.
    pub x: f32,
    /// -1 towards the eye, 1 away.
    pub z: f32,
    /// The jump key is held.
    pub hold: bool,
}

/// The world at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct World {
    /// The course it is played on.
    pub course: Rc<Course>,
    /// The middle of the figure's feet.
    pub pos: V3,
    /// Its velocity.
    pub vel: V3,
    /// The way it faces, across and away: a unit vector.
    pub face: (f32, f32),
    /// The platform it stands on.
    pub ground: Option<u8>,
    /// The speed of the platform it last stood on, across and away: in the
    /// air the figure keeps it, so a jump straight up from a platform that
    /// moves comes down on it.
    drift: (f32, f32),
    coyote_ms: i32,
    buffer_ms: i32,
    /// On the way up from a jump that letting go of the key cuts short.
    rising: bool,
    /// The world's time: the platforms and everything that turns go by it.
    pub clock_ms: i32,
    /// The coins taken, a bit each.
    pub taken: u32,
    /// The foes jumped on, a bit each.
    pub slain: u32,
    /// The hearts picked up, a bit each.
    pub picked: u8,
    /// The hearts left: a hit or a fall costs one, and with none left the
    /// run is over.
    pub hearts: u8,
    /// Milliseconds left in which nothing hurts the figure: it was just
    /// hit or put back.
    pub hurt_ms: i32,
    /// It was a hit that gave that time: a fall in it has been paid for.
    struck: bool,
    /// Times hit by a foe.
    pub hits: u32,
    /// The last heart is gone: the game is over.
    pub lost: bool,
    /// The platform to start again from.
    pub check: u8,
    /// Times fallen off.
    pub falls: u32,
    /// The beacon is reached: the keys no longer count, and the figure
    /// comes straight down if it was in the air.
    pub reached: bool,
    /// The beacon is reached and the figure stands: the game is over.
    pub won: bool,
    /// What the camera looks at; it follows the figure.
    pub cam: V3,
    /// A frame's time that was not a whole step.
    carry_ms: i32,
    /// How tall the figure is drawn, as a part of its height: it
    /// stretches when it jumps and flattens when it lands.
    pub squash: f32,
    /// Where in a stride the feet are, 0 to 1.
    pub stride: f32,
}

impl World {
    /// The start: the figure on the first island of `course`.
    pub fn new(course: Rc<Course>) -> Self {
        let pos = [0.0, 0.0, -1.0];
        Self {
            course,
            pos,
            vel: [0.0; 3],
            face: (0.0, 1.0),
            ground: Some(0),
            drift: (0.0, 0.0),
            coyote_ms: 0,
            buffer_ms: 0,
            rising: false,
            clock_ms: 0,
            taken: 0,
            slain: 0,
            picked: 0,
            hearts: HEARTS,
            hurt_ms: 0,
            struck: false,
            hits: 0,
            lost: false,
            check: 0,
            falls: 0,
            reached: false,
            won: false,
            cam: pos,
            carry_ms: 0,
            squash: 1.0,
            stride: 0.0,
        }
    }

    /// The figure's box.
    pub fn body(&self) -> Aabb {
        let [x, y, z] = self.pos;
        Aabb {
            min: [x - HALF, y, z - HALF],
            max: [x + HALF, y + TALL, z + HALF],
        }
    }

    /// Coins taken.
    pub fn coins(&self) -> u32 {
        self.taken.count_ones()
    }

    /// What has been earned on this course so far: the coins and the
    /// foes.
    pub fn points(&self) -> u32 {
        COIN_POINTS * self.coins() + FOE_POINTS * self.slain.count_ones()
    }

    /// The jump key went down: remembered for a moment, so a press just
    /// before landing still jumps.
    pub fn press_jump(&mut self) {
        self.buffer_ms = BUFFER_MS;
    }

    /// A press that has not jumped yet is forgotten: the game was paused.
    pub fn forget_jump(&mut self) {
        self.buffer_ms = 0;
    }

    /// The platform straight under the figure and how far down its top
    /// is: where the shadow falls.
    pub fn under(&self) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for i in 0..self.course.slabs.len() {
            let b = self.course.box_of(i, self.clock_ms);
            let over = self.pos[0] >= b.min[0]
                && self.pos[0] <= b.max[0]
                && self.pos[2] >= b.min[2]
                && self.pos[2] <= b.max[2];
            let down = self.pos[1] - b.max[1];
            if over && down > -0.05 && best.is_none_or(|(_, d)| down < d) {
                best = Some((i, down));
            }
        }
        best
    }

    /// Let `dt_ms` of a frame pass with the keys as `input`.
    pub fn advance(&mut self, dt_ms: i32, input: Input) {
        self.carry_ms += dt_ms.clamp(0, MAX_FRAME_MS);
        while self.carry_ms >= STEP_MS && !self.won && !self.lost {
            self.carry_ms -= STEP_MS;
            self.step(input);
        }
    }

    /// One step.
    pub fn step(&mut self, input: Input) {
        let course = self.course.clone();
        let was = self.clock_ms;
        self.clock_ms += STEP_MS;
        // A platform carries what stands on it, and what has left it for
        // the air keeps the speed it had.
        if let Some(g) = self.ground {
            let slab = &course.slabs[usize::from(g)];
            let (a, b) = (offset(slab, was), offset(slab, self.clock_ms));
            for k in 0..3 {
                self.pos[k] += b[k] - a[k];
            }
            self.drift = ((b[0] - a[0]) / DT, (b[2] - a[2]) / DT);
        } else {
            self.pos[0] += self.drift.0 * DT;
            self.pos[2] += self.drift.1 * DT;
        }

        // At the beacon the keys are let go for the figure.
        let input = if self.reached {
            Input::default()
        } else {
            input
        };
        let (mut ix, mut iz) = (input.x, input.z);
        if ix != 0.0 && iz != 0.0 {
            ix *= DIAGONAL;
            iz *= DIAGONAL;
        }
        let accel = DT
            * if self.ground.is_some() {
                ACCEL_GROUND
            } else {
                ACCEL_AIR
            };
        self.vel[0] = approach(self.vel[0], ix * RUN, accel);
        self.vel[2] = approach(self.vel[2], iz * RUN, accel);
        if ix != 0.0 || iz != 0.0 {
            self.turn_to(ix, iz);
        }

        if self.ground.is_some() {
            self.coyote_ms = COYOTE_MS;
        } else if self.coyote_ms > 0 {
            self.coyote_ms -= STEP_MS;
        }
        if self.reached {
            self.buffer_ms = 0;
        }
        if self.buffer_ms > 0 && self.coyote_ms > 0 {
            self.vel[1] = JUMP;
            self.rising = true;
            self.ground = None;
            self.coyote_ms = 0;
            self.buffer_ms = 0;
            self.squash = 1.15;
        } else if self.buffer_ms > 0 {
            self.buffer_ms -= STEP_MS;
        }
        if self.rising && !input.hold && self.vel[1] > JUMP_CUT {
            self.vel[1] = JUMP_CUT;
        }
        if self.vel[1] <= 0.0 {
            self.rising = false;
        }
        self.vel[1] = (self.vel[1] - GRAVITY * DT).max(-FALL_MAX);

        // Across, away, then down: each axis moved and set right by itself.
        for axis in [0, 2, 1] {
            self.pos[axis] += self.vel[axis] * DT;
            if axis == 1 {
                self.ground = None;
            }
            self.collide(axis);
        }

        let middle = [self.pos[0], self.pos[1] + TALL / 2.0, self.pos[2]];
        for (i, coin) in course.coins.iter().enumerate() {
            let d = [
                coin[0] - middle[0],
                coin[1] - middle[1],
                coin[2] - middle[2],
            ];
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < COIN_REACH2 {
                self.taken |= 1 << i;
            }
        }
        // A heart is left hanging by a figure that can hold no more.
        for (i, heart) in course.hearts.iter().enumerate() {
            let d = [
                heart[0] - middle[0],
                heart[1] - middle[1],
                heart[2] - middle[2],
            ];
            let near = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < COIN_REACH2;
            if near && self.picked >> i & 1 == 0 && self.hearts < MOST_HEARTS {
                self.picked |= 1 << i;
                self.hearts += 1;
            }
        }
        self.hurt_ms = (self.hurt_ms - STEP_MS).max(0);
        if !self.reached {
            self.meet(&course);
        }
        // The beacon is reached a step from it, on the ground or in the
        // air beside its gem. There the figure stops going across and
        // away and comes straight down, so it never stands in the
        // pedestal, and the game is over when it stands.
        let goal = &course.slabs[course.goal];
        let up = self.pos[1] - goal.top;
        if !self.reached && (-0.1..=BEACON_HIGH).contains(&up) {
            let (dx, dz) = (self.pos[0] - goal.x, self.pos[2] - goal.z);
            if dx * dx + dz * dz < BEACON_REACH * BEACON_REACH {
                self.reached = true;
                self.vel[0] = 0.0;
                self.vel[2] = 0.0;
                self.drift = (0.0, 0.0);
            }
        }
        if self.reached && self.ground.is_some() {
            self.won = true;
        }
        // A fall costs a heart, unless the figure was thrown off by a hit
        // that already cost one. Put back, nothing hurts it for a moment,
        // but a fall in that moment costs like any other.
        if self.pos[1] < FALL_Y && !self.reached && !self.lost {
            self.falls += 1;
            if !(self.struck && self.hurt_ms > 0) {
                self.hearts = self.hearts.saturating_sub(1);
            }
            if self.hearts == 0 {
                self.lost = true;
            } else {
                self.respawn();
                self.hurt_ms = HURT_MS;
                self.struck = false;
            }
        }

        // The camera follows: quickly across and away, slowly in height
        // while the figure is in the air, so a jump does not shake it.
        let dy = self.pos[1] - self.cam[1];
        let follow = if self.ground.is_some() || dy.abs() > 2.0 {
            0.03
        } else {
            0.006
        };
        self.cam[0] += (self.pos[0] - self.cam[0]) * 0.04;
        self.cam[1] += dy * follow;
        self.cam[2] += (self.pos[2] - self.cam[2]) * 0.05;

        if self.ground.is_some() {
            let speed = sqrt(self.vel[0] * self.vel[0] + self.vel[2] * self.vel[2]);
            self.stride += speed * DT * 1.6;
            if self.stride >= 1.0 {
                self.stride -= 1.0;
            }
        }
        self.squash += (1.0 - self.squash) * 0.04;
    }

    /// The foes the figure is in: one it comes down on is jumped on and
    /// gone, and the figure goes up again, higher with the jump key just
    /// pressed; one it runs into, or a spiked one from any side, costs a
    /// heart and throws it back.
    fn meet(&mut self, course: &Course) {
        for (i, mob) in course.mobs.iter().enumerate() {
            if self.slain >> i & 1 == 1 {
                continue;
            }
            let (me, it) = (self.body(), mob.body(self.clock_ms));
            if !(0..3).all(|k| me.min[k] < it.max[k] && it.min[k] < me.max[k]) {
                continue;
            }
            let over = self.pos[1] > it.min[1] + HEAD * mob.tall();
            if mob.soft() && over && self.vel[1] < 0.0 {
                self.slain |= 1 << i;
                self.vel[1] = if self.buffer_ms > 0 { JUMP } else { STOMP };
                self.buffer_ms = 0;
                self.rising = true;
                self.ground = None;
                self.coyote_ms = 0;
                self.squash = 1.15;
            } else if self.hurt_ms == 0 {
                self.hits += 1;
                self.hearts = self.hearts.saturating_sub(1);
                if self.hearts == 0 {
                    self.lost = true;
                    return;
                }
                self.hurt_ms = HURT_MS;
                self.struck = true;
                // Thrown away from it; straight back when it is right
                // where the figure is.
                let at = mob.place(self.clock_ms);
                let (dx, dz) = (self.pos[0] - at[0], self.pos[2] - at[2]);
                let len = sqrt(dx * dx + dz * dz);
                let (nx, nz) = if len > 0.05 {
                    (dx / len, dz / len)
                } else {
                    (-self.face.0, -self.face.1)
                };
                self.vel = [nx * THROWN, THROWN_UP, nz * THROWN];
                self.drift = (0.0, 0.0);
                self.ground = None;
                self.rising = false;
                self.coyote_ms = 0;
            }
        }
    }

    /// Turn a part of the way towards the unit direction (`x`, `z`).
    fn turn_to(&mut self, x: f32, z: f32) {
        let (fx, fz) = self.face;
        // Straight behind there is no shorter way round: start to the side.
        let (tx, tz) = if fx * x + fz * z < -0.9 {
            (-fz, fx)
        } else {
            (x, z)
        };
        let (nx, nz) = (fx + (tx - fx) * TURN, fz + (tz - fz) * TURN);
        let len = sqrt(nx * nx + nz * nz);
        if len > 0.0 {
            self.face = (nx / len, nz / len);
        }
    }

    /// Set the figure right along `axis` against every platform it is in.
    fn collide(&mut self, axis: usize) {
        let course = self.course.clone();
        for (i, slab) in course.slabs.iter().enumerate() {
            let b = course.box_of(i, self.clock_ms);
            let me = self.body();
            // In it: any depth at all along this axis, more than a touch
            // along the other two.
            let hit = (0..3).all(|k| {
                let skin = if k == axis { 0.0 } else { SKIN };
                me.min[k] < b.max[k] - skin && b.min[k] < me.max[k] - skin
            });
            if !hit {
                continue;
            }
            // How far out it is the one way and the other.
            let back = me.max[axis] - b.min[axis];
            let on = b.max[axis] - me.min[axis];
            if back.min(on) > PUSH_MAX {
                continue;
            }
            if axis != 1 {
                if back < on {
                    self.pos[axis] -= back;
                    self.vel[axis] = self.vel[axis].min(0.0);
                } else {
                    self.pos[axis] += on;
                    self.vel[axis] = self.vel[axis].max(0.0);
                }
            } else if on <= back && self.vel[1] <= 0.0 {
                self.pos[1] = b.max[1];
                self.rising = false;
                if slab.kind == Kind::Spring {
                    self.vel[1] = SPRING;
                    self.coyote_ms = 0;
                    self.squash = 0.7;
                } else {
                    if self.vel[1] < -8.0 {
                        self.squash = 0.8;
                    }
                    self.vel[1] = 0.0;
                    self.ground = Some(i as u8);
                    // Further on only: going back does not move the flag back.
                    if slab.check && i as u8 > self.check {
                        self.check = i as u8;
                    }
                }
            } else if back < on {
                self.pos[1] -= back;
                self.vel[1] = self.vel[1].min(0.0);
                self.rising = false;
            }
        }
    }

    /// Back on the platform to start again from.
    fn respawn(&mut self) {
        let i = usize::from(self.check);
        let b = self.course.box_of(i, self.clock_ms);
        let s = &self.course.slabs[i];
        self.pos = [s.x, b.max[1], s.z];
        self.vel = [0.0; 3];
        self.drift = (0.0, 0.0);
        self.face = (0.0, 1.0);
        self.ground = Some(self.check);
        self.rising = false;
        self.coyote_ms = 0;
        self.buffer_ms = 0;
        self.cam = self.pos;
        self.squash = 1.0;
    }
}
