//! The world: the level, the figure and the rules.
//!
//! Time moves in steps of [`STEP_MS`] whatever the frames are, so a slow
//! frame cannot push the figure through a floor, and the same keys in the
//! same frames with the same frame times give the same run on every
//! machine (SPEC-5.1.2, SPEC-2.1.5). A frame's milliseconds are spent in
//! whole steps and the rest is kept for the next. The keys are read once
//! a frame, so the same presses over frames of another length are another
//! run, by a few hundredths of a unit a second.

use crate::view::{sqrt, Aabb, V3};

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

/// What a platform is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Stands still.
    Ground,
    /// Moves there and back.
    Mover,
    /// Throws the figure up.
    Spring,
    /// The last island, with the beacon.
    Goal,
}

/// A platform: where its top's middle is at rest, how wide and deep it
/// is, and how it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slab {
    /// The middle of the top, across.
    pub x: f32,
    /// The height of the top.
    pub top: f32,
    /// The middle of the top, away.
    pub z: f32,
    /// Width, along x.
    pub w: f32,
    /// Depth, along z.
    pub d: f32,
    /// What it is.
    pub kind: Kind,
    /// Landing here makes it the place to start again from.
    pub check: bool,
    /// How far it moves from rest, there and back.
    pub travel: V3,
    /// The time there and back; 0 for a platform that stands still.
    pub period_ms: i32,
}

const fn slab(x: f32, top: f32, z: f32, w: f32, d: f32, kind: Kind, check: bool) -> Slab {
    Slab {
        x,
        top,
        z,
        w,
        d,
        kind,
        check,
        travel: [0.0; 3],
        period_ms: 0,
    }
}

const fn mover(x: f32, top: f32, z: f32, w: f32, d: f32, travel: V3, period_ms: i32) -> Slab {
    Slab {
        x,
        top,
        z,
        w,
        d,
        kind: Kind::Mover,
        check: false,
        travel,
        period_ms,
    }
}

/// The platform with the beacon.
pub const GOAL: usize = 15;

/// The level, in the order it is walked: every platform is reached from
/// the one before it, except the side platform 7, which is reached from 6
/// and left the same way (`ROUTE` in the tests walks it).
pub const SLABS: [Slab; 16] = [
    slab(0.0, 0.0, 0.0, 6.0, 6.0, Kind::Ground, true),
    slab(0.0, 0.0, 5.2, 2.4, 2.4, Kind::Ground, false),
    slab(0.0, 0.7, 8.4, 2.4, 2.4, Kind::Ground, false),
    slab(2.9, 1.4, 10.9, 2.2, 2.2, Kind::Ground, false),
    slab(5.8, 1.4, 13.4, 2.2, 2.2, Kind::Ground, false),
    mover(5.8, 1.4, 16.6, 2.4, 2.2, [-5.8, 0.0, 0.0], 6000),
    slab(0.0, 1.4, 20.4, 5.0, 4.0, Kind::Ground, true),
    slab(4.4, 1.4, 21.0, 1.8, 1.8, Kind::Ground, false),
    slab(-3.6, 2.1, 23.2, 1.8, 1.8, Kind::Ground, false),
    slab(-5.8, 2.8, 25.6, 1.8, 1.8, Kind::Ground, false),
    slab(-3.4, 3.5, 28.0, 1.8, 1.8, Kind::Ground, false),
    slab(0.2, 3.5, 30.6, 4.4, 3.0, Kind::Ground, true),
    slab(3.6, 3.5, 31.0, 1.4, 1.4, Kind::Spring, false),
    slab(3.6, 6.6, 34.4, 2.8, 2.8, Kind::Ground, false),
    mover(3.6, 6.6, 37.9, 2.4, 2.4, [0.0, 0.0, 4.6], 6500),
    slab(3.6, 6.6, 47.0, 5.0, 4.4, Kind::Goal, false),
];

/// The coins: where the middle of each hangs.
pub const COINS: [V3; 12] = [
    [0.0, 1.0, 5.2],
    [0.0, 1.7, 8.4],
    [2.9, 2.4, 10.9],
    [5.8, 2.4, 13.4],
    [4.6, 2.4, 16.6],
    [0.0, 2.4, 20.4],
    [4.4, 2.4, 21.0],
    [-5.8, 3.8, 25.6],
    [0.2, 4.5, 30.6],
    [3.6, 7.6, 32.5],
    [3.6, 7.6, 40.2],
    [3.6, 7.6, 34.4],
];

/// How far `slab` is from rest at `clock_ms`: there and back in its
/// period, eased, with a rest at each end.
pub fn offset(slab: &Slab, clock_ms: i32) -> V3 {
    if slab.period_ms == 0 {
        return [0.0; 3];
    }
    let t = clock_ms.rem_euclid(slab.period_ms) as f32 / slab.period_ms as f32;
    let there = if t < 0.5 { 2.0 * t } else { 2.0 - 2.0 * t };
    let v = ((there - 0.1) / 0.8).clamp(0.0, 1.0);
    let eased = v * v * (3.0 - 2.0 * v);
    [
        slab.travel[0] * eased,
        slab.travel[1] * eased,
        slab.travel[2] * eased,
    ]
}

/// The box of platform `i` at `clock_ms`.
pub fn box_of(i: usize, clock_ms: i32) -> Aabb {
    let s = &SLABS[i];
    let o = offset(s, clock_ms);
    let (x, y, z) = (s.x + o[0], s.top + o[1], s.z + o[2]);
    Aabb {
        min: [x - s.w / 2.0, y - THICK, z - s.d / 2.0],
        max: [x + s.w / 2.0, y, z + s.d / 2.0],
    }
}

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

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    /// The start: the figure on the first island.
    pub fn new() -> Self {
        let pos = [0.0, 0.0, -1.0];
        Self {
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
        for i in 0..SLABS.len() {
            let b = box_of(i, self.clock_ms);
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
        while self.carry_ms >= STEP_MS && !self.won {
            self.carry_ms -= STEP_MS;
            self.step(input);
        }
    }

    /// One step.
    pub fn step(&mut self, input: Input) {
        let was = self.clock_ms;
        self.clock_ms += STEP_MS;
        // A platform carries what stands on it, and what has left it for
        // the air keeps the speed it had.
        if let Some(g) = self.ground {
            let slab = &SLABS[usize::from(g)];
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
        for (i, coin) in COINS.iter().enumerate() {
            let d = [
                coin[0] - middle[0],
                coin[1] - middle[1],
                coin[2] - middle[2],
            ];
            if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < COIN_REACH2 {
                self.taken |= 1 << i;
            }
        }
        // The beacon is reached a step from it, on the ground or in the
        // air beside its gem. There the figure stops going across and
        // away and comes straight down, so it never stands in the
        // pedestal, and the game is over when it stands.
        let up = self.pos[1] - SLABS[GOAL].top;
        if !self.reached && (-0.1..=BEACON_HIGH).contains(&up) {
            let (dx, dz) = (self.pos[0] - SLABS[GOAL].x, self.pos[2] - SLABS[GOAL].z);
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
        if self.pos[1] < FALL_Y && !self.reached {
            self.falls += 1;
            self.respawn();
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
        for (i, slab) in SLABS.iter().enumerate() {
            let b = box_of(i, self.clock_ms);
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
        let b = box_of(i, self.clock_ms);
        self.pos = [SLABS[i].x, b.max[1], SLABS[i].z];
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
