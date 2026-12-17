//! How a figure holds itself: from how it moves, where each part of its
//! body is.
//!
//! A figure is drawn from parts hung on joints (`models::part`). Here the
//! joints are placed, for one moment: the feet step where the stride has
//! them and the legs bend to reach them, the hips sink in a duck and
//! bounce in a run, the back leans, the head and the arms follow the
//! aim, and the hands hold the weapon wherever that puts it. Out of the
//! round, the figure falls on its back.
//!
//! Lengths are metres in the figure's own space: its feet at the origin,
//! y up, +z the way it faces.

use crate::math::{add, at, cos, joint, limb, mul, shift, sin, sub, turn_x, turn_y, unit, M34, V3};
use crate::models::part;

const TAU: f32 = core::f32::consts::TAU;

/// The lengths of the limbs' parts.
pub const THIGH: f32 = 0.46;
pub const SHIN: f32 = 0.44;
pub const ANKLE: f32 = 0.09;
pub const UPPER: f32 = 0.29;
pub const FORE: f32 = 0.27;
/// From the hips to the waist, and from the waist to the neck.
const WAIST: f32 = 0.14;
const NECK: f32 = 0.46;

/// How a weapon is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// At the shoulder, the other hand under the barrel.
    Long,
    /// In both hands before the chest.
    Short,
    /// In one hand.
    Blade,
    /// Nothing: both hands on a bike's bar, the feet on its pedals
    /// (Arena 19, [`ride`]).
    Bike,
    /// Nothing but its poles: the feet on a pair of skis (Arena 30,
    /// [`ski`]).
    Skis,
}

/// What a figure is doing at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Stance {
    /// How fast it goes along the floor, in metres a second, and which
    /// way: an angle from the way it faces, to the right.
    pub speed: f32,
    pub heading: f32,
    /// How far through a stride it is: a whole one is a turn.
    pub stride: f32,
    /// How far down in a duck, 0 to 1.
    pub low: f32,
    /// How much in the air, 0 to 1, and how fast it rises, in metres a
    /// second.
    pub air: f32,
    pub rise: f32,
    /// How long ago it came down on the ground, in ms.
    pub landed: f32,
    /// Its aim up, in radians.
    pub pitch: f32,
    pub hold: Hold,
    /// How long ago it fired and was hit, in ms; whether it reloads.
    pub fired: f32,
    pub hurt: f32,
    pub reloading: bool,
    /// How long it has been out of the round, in ms; negative while it
    /// stands.
    pub out: f32,
    /// A clock for what it does standing still, in seconds.
    pub t: f32,
    /// How much it sprints and slides, 0 to 1 (Arena 20,
    /// `three::run_pose`): a sprint carries the weapon low across the
    /// body and leans into the run; a slide sits low, the leading leg
    /// out before it and the other bent under, leaning back.
    pub sprint: f32,
    pub slide: f32,
}

/// The parts of a figure placed, and its weapon.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub parts: [(usize, M34); 15],
    /// Where the weapon is held, and whether it is still held.
    pub weapon: M34,
    pub armed: bool,
}

/// How far a foot reaches before and behind the hips in a stride.
fn reach(speed: f32, low: f32) -> f32 {
    (0.16 + 0.085 * speed).min(0.52) * (1.0 - 0.35 * low)
}

/// How much of a stride a metre along the floor is, in radians of its
/// turn: so that a foot on the ground stays where it stands, nearly. A
/// run has a moment in the air between its steps, and gets further.
pub fn turn_per_metre(speed: f32, low: f32) -> f32 {
    let run = (speed / 4.6).clamp(0.0, 1.0);
    TAU / (4.0 * reach(speed, low) * (1.0 + 0.3 * run))
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A leg from its hip to its ankle: the thigh and the shin.
fn leg(hip: V3, ankle: V3, pole: V3) -> (M34, M34) {
    let knee = joint(hip, ankle, THIGH, SHIN, pole);
    let down = [0.0, -1.0, 0.0];
    (
        limb(hip, unit(sub(knee, hip), down), pole),
        limb(knee, unit(sub(ankle, knee), down), pole),
    )
}

/// An arm from its shoulder to its wrist: the upper arm and the forearm.
pub fn arm(shoulder: V3, wrist: V3, pole: V3, front: V3) -> (M34, M34) {
    let elbow = joint(shoulder, wrist, UPPER, FORE, pole);
    let down = [0.0, -1.0, 0.0];
    (
        limb(shoulder, unit(sub(elbow, shoulder), down), front),
        limb(elbow, unit(sub(wrist, elbow), down), front),
    )
}

/// A part of a limb, which is modelled as the right one, placed by `m`
/// on the figure's `side` (−1 its left, 1 its right): on the left it is
/// mirrored, so that what is on the outside of the right limb is on the
/// outside of the left.
pub fn sided(m: M34, side: f32) -> M34 {
    if side < 0.0 {
        mul(&m, &crate::math::sized([-1.0, 1.0, 1.0]))
    } else {
        m
    }
}

/// Where a bike is, in the frame of the figure that rides it: its feet
/// at the origin over the bike's middle, +z the way the bike goes. The
/// bike's shapes are made with x along it and z across it
/// (`res/make_props.py`): its +x is the figure's +z and its +z the
/// figure's −x ([`BIKE_FRAME`]).
pub mod bike {
    /// The top of the saddle.
    pub const SADDLE: [f32; 3] = [0.0, 0.935, -0.19];
    /// The middle of the right grip; the left is across.
    pub const GRIP: [f32; 3] = [0.2825, 0.99, 0.215];
    /// The axle of the cranks, how long they are, and how far out the
    /// middle of a pedal is.
    pub const AXLE: [f32; 3] = [0.0, 0.30, 0.0];
    pub const CRANK: f32 = 0.17;
    pub const PEDAL: f32 = 0.13;
    /// How far the cranks are turned in the shape as it is made: the
    /// one on the figure's left ahead and up.
    pub const MADE_AT: f32 = 0.6;
    /// How far a turn of the cranks takes the bike, in metres.
    pub const TURN: f32 = 4.4;
    /// How high a rider's head is, in metres: what a drifting bike turns
    /// and leans about (Arena 21, granskning 0094, fynd 5).
    pub const HEAD_UP: f32 = 1.62;
}

/// The bike's shapes' frame in the frame of its rider ([`bike`]).
pub const BIKE_FRAME: M34 = [
    0.0, 0.0, -1.0, 0.0, //
    0.0, 1.0, 0.0, 0.0, //
    1.0, 0.0, 0.0, 0.0,
];

/// How far a bike's cranks are turned when its rider is `stride` through
/// a turn of them (`Stance::stride`): forward as it goes forward, that is
/// against the turn about the shapes' z.
pub fn crank(stride: f32) -> f32 {
    -stride
}

/// Where the middle of the pedal on the figure's `side` is (−1 its left,
/// 1 its right) with the cranks turned by `turned` ([`crank`]).
pub fn pedal(turned: f32, side: f32) -> V3 {
    let a = bike::MADE_AT + turned + if side > 0.0 { TAU / 2.0 } else { 0.0 };
    [
        side * bike::PEDAL,
        bike::AXLE[1] + bike::CRANK * sin(a),
        bike::AXLE[2] + bike::CRANK * cos(a),
    ]
}

/// The figure on a bike: on its saddle, leaning to the bar, each hand on
/// its grip and each foot on its pedal as the cranks turn with the
/// stride (`Stance::stride` is how far through a turn of them it is),
/// the head up to the aim.
pub fn ride(s: &Stance) -> Pose {
    let turned = crank(s.stride);
    let lean = 0.5;
    let roll = 0.035 * sin(turned) * (s.speed / 4.0).clamp(0.0, 1.0);
    let pelvis = mul(
        &shift([0.0, bike::SADDLE[1] + 0.065, bike::SADDLE[2]]),
        &mul(&turn_x(lean * 0.4), &crate::math::turn_z(roll)),
    );
    let chest = mul(
        &mul(&pelvis, &shift([0.0, WAIST, 0.0])),
        &turn_x(lean * 0.6 - s.pitch * 0.15),
    );
    let head = mul(
        &mul(&chest, &shift([0.0, NECK, 0.0])),
        &turn_x(-lean * 0.85 - s.pitch * 0.6),
    );
    let mut legs = [([0.0f32; 12], [0.0f32; 12], [0.0f32; 12]); 2];
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let on = pedal(turned, side);
        // The ball of the foot on the pedal, the heel a little down.
        let ankle = [on[0], on[1] + ANKLE, on[2] - 0.08];
        let hip = at(&pelvis, [side * 0.1, -0.03, 0.0]);
        let pole = [side * 0.12, 0.3, 1.0];
        let (thigh, shin) = leg(hip, ankle, pole);
        let boot = mul(&shift(ankle), &mul(&turn_y(side * 0.06), &turn_x(0.12)));
        legs[k] = (sided(thigh, side), sided(shin, side), sided(boot, side));
    }
    let front = crate::math::turned(&chest, [0.0, 0.0, 1.0]);
    let mut arms = [([0.0f32; 12], [0.0f32; 12], [0.0f32; 12]); 2];
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let shoulder = at(&chest, [side * 0.2, 0.36, 0.0]);
        let grip = [side * bike::GRIP[0], bike::GRIP[1], bike::GRIP[2]];
        // The wrist behind the grip and over it: the hand goes on along
        // the forearm round the grip.
        let wrist = [grip[0] - side * 0.01, grip[1] + 0.03, grip[2] - 0.07];
        let pole = crate::math::turned(&chest, [side * 0.9, -0.6, -0.3]);
        let (upper, forearm) = arm(shoulder, wrist, pole, front);
        let hand = mul(&forearm, &shift([0.0, -FORE, 0.0]));
        let hand = if side > 0.0 {
            mul(&hand, &crate::math::sized([-1.0, 1.0, 1.0]))
        } else {
            hand
        };
        arms[k] = (sided(upper, side), sided(forearm, side), hand);
    }
    Pose {
        parts: [
            (part::PELVIS, pelvis),
            (part::CHEST, chest),
            (part::HEAD, head),
            (part::THIGH, legs[0].0),
            (part::SHIN, legs[0].1),
            (part::BOOT, legs[0].2),
            (part::THIGH, legs[1].0),
            (part::SHIN, legs[1].1),
            (part::BOOT, legs[1].2),
            (part::UPPER_ARM, arms[0].0),
            (part::FOREARM, arms[0].1),
            (part::HAND, arms[0].2),
            (part::UPPER_ARM, arms[1].0),
            (part::FOREARM, arms[1].1),
            (part::HAND, arms[1].2),
        ],
        weapon: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        armed: false,
    }
}

/// Where a pair of skis is, in the frame of the figure on them (Arena
/// 30): under its feet, one each side, their tips ahead along +z; and how
/// far the figure goes for a push of its poles.
pub mod skis {
    /// From the middle of the figure to the middle of each ski.
    pub const APART: f32 = 0.13;
    /// How long a pole is, from its tip to the top of its grip
    /// (`res/make_props.py`: `POLE_LONG`), and where on it the hand is,
    /// under its top.
    pub const POLE: f32 = 1.25;
    pub const HELD: f32 = 0.08;
    /// How far a push of the poles takes it, in metres: its stride
    /// (`Stance::stride`) is a turn a push.
    pub const PUSH: f32 = 3.2;
}

/// Where the hand on the figure's `side` (−1 its left, 1 its right) holds
/// its pole, `stride` through a push of both poles at `speed` (metres a
/// second): forward and up at the start of it, back and down at its end;
/// before it, standing still.
pub fn ski_hand(stride: f32, side: f32, speed: f32) -> V3 {
    let go = (speed / 4.0).clamp(0.0, 1.0);
    let back = (0.5 - 0.5 * cos(stride)) * go;
    [side * 0.27, 1.0 - 0.18 * back, 0.36 - 0.5 * back]
}

/// Where the tip of the pole on `side` is: in the snow, out beside the
/// ski, the pole from it to the hand ([`ski_hand`]) as long as a pole is
/// under the hand.
pub fn pole_tip(stride: f32, side: f32, speed: f32) -> V3 {
    let hand = ski_hand(stride, side, speed);
    let reach = skis::POLE - skis::HELD;
    let out = side * 0.34;
    let across = out - hand[0];
    let back = libm::sqrtf((reach * reach - across * across - hand[1] * hand[1]).max(0.0));
    [out, 0.0, hand[2] - back]
}

/// The figure on skis: its knees a little bent and leaning forward, the
/// feet in the bindings, each hand on its pole as both push together
/// with the stride (`Stance::stride` is how far through a push it is),
/// the head up to the aim.
pub fn ski(s: &Stance) -> Pose {
    let go = (s.speed / 4.0).clamp(0.0, 1.0);
    let back = (0.5 - 0.5 * cos(s.stride)) * go;
    let lean = 0.22 + 0.22 * back;
    let pelvis = mul(
        &shift([0.0, 0.84 - 0.06 * back, -0.04]),
        &turn_x(lean * 0.5),
    );
    let chest = mul(
        &mul(&pelvis, &shift([0.0, WAIST, 0.0])),
        &turn_x(lean * 0.6 - s.pitch * 0.15),
    );
    let head = mul(
        &mul(&chest, &shift([0.0, NECK, 0.0])),
        &turn_x(-lean * 1.1 - s.pitch * 0.6),
    );
    let mut legs = [([0.0f32; 12], [0.0f32; 12], [0.0f32; 12]); 2];
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let ankle = [side * skis::APART, ANKLE + 0.04, 0.02];
        let hip = at(&pelvis, [side * 0.1, -0.03, 0.0]);
        let pole = [side * 0.05, 0.3, 1.0];
        let (thigh, shin) = leg(hip, ankle, pole);
        let boot = shift([ankle[0], ankle[1], ankle[2]]);
        legs[k] = (sided(thigh, side), sided(shin, side), sided(boot, side));
    }
    let front = crate::math::turned(&chest, [0.0, 0.0, 1.0]);
    let mut arms = [([0.0f32; 12], [0.0f32; 12], [0.0f32; 12]); 2];
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let shoulder = at(&chest, [side * 0.2, 0.36, 0.0]);
        let grip = ski_hand(s.stride, side, s.speed);
        // The wrist over the grip and behind it: the hand closes round
        // the pole.
        let wrist = [grip[0], grip[1] + 0.04, grip[2] - 0.05];
        let pole = crate::math::turned(&chest, [side * 0.9, -0.6, -0.3]);
        let (upper, forearm) = arm(shoulder, wrist, pole, front);
        let hand = mul(&forearm, &shift([0.0, -FORE, 0.0]));
        let hand = if side > 0.0 {
            mul(&hand, &crate::math::sized([-1.0, 1.0, 1.0]))
        } else {
            hand
        };
        arms[k] = (sided(upper, side), sided(forearm, side), hand);
    }
    Pose {
        parts: [
            (part::PELVIS, pelvis),
            (part::CHEST, chest),
            (part::HEAD, head),
            (part::THIGH, legs[0].0),
            (part::SHIN, legs[0].1),
            (part::BOOT, legs[0].2),
            (part::THIGH, legs[1].0),
            (part::SHIN, legs[1].1),
            (part::BOOT, legs[1].2),
            (part::UPPER_ARM, arms[0].0),
            (part::FOREARM, arms[0].1),
            (part::HAND, arms[0].2),
            (part::UPPER_ARM, arms[1].0),
            (part::FOREARM, arms[1].1),
            (part::HAND, arms[1].2),
        ],
        weapon: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        armed: false,
    }
}

/// The figure placed for `s`.
/// Where a passenger sits on a bike's carrier in a race (Arena 32): its
/// hips over the rear wheel, behind the saddle (`bike::SADDLE`).
pub const CARRIER: V3 = [0.0, 0.9, -0.58];

/// A passenger on the carrier of a bike (Arena 32), in the bike's space:
/// the upper body as one that stands still with its weapon, aiming as
/// `s` says, turned `twist` radians about its hips from the way the bike
/// goes; the legs from the hips down to the rear axle's pegs, the knees
/// out.
pub fn seated(s: &Stance, twist: f32) -> Pose {
    sit(
        s,
        twist,
        CARRIER,
        |side| [side * 0.24, 0.36, CARRIER[2] + 0.12],
        |side| [side * 0.5, 0.2, 1.0],
        0.3,
    )
}

/// Where a passenger sits on the sled behind its skier in a race on skis
/// (Lavinen, Arena 33): its hips low over the sled's bed, behind the
/// tails of the skis; and the sled's bed, from its front to its back
/// along z, its top and its half width.
pub const SLED: V3 = [0.0, 0.48, -1.6];
pub const SLED_FRONT: f32 = -0.88;
pub const SLED_BACK: f32 = -2.12;
pub const SLED_TOP: f32 = 0.36;
pub const SLED_HALF: f32 = 0.32;

/// A passenger on the sled behind its skier, in the skier's space: the
/// upper body as one seated on the carrier, turned `twist` about its
/// hips, and the legs forward along the bed to its front, the knees up.
pub fn sledded(s: &Stance, twist: f32) -> Pose {
    sit(
        s,
        twist,
        SLED,
        |side| [side * 0.17, 0.42, SLED_FRONT - 0.08],
        |side| [side * 0.3, 1.0, 0.3],
        -0.7,
    )
}

/// A figure seated at `seat` (its hips) in the space of what carries it:
/// the upper body as one that stands still with its weapon, aiming as
/// `s` says, turned `twist` radians about its hips; each leg from the
/// hip to its ankle at `ankle`, the knee towards `knee`, the boot tilted
/// `tilt` about x.
fn sit(
    s: &Stance,
    twist: f32,
    seat: V3,
    ankle: impl Fn(f32) -> V3,
    knee: impl Fn(f32) -> V3,
    tilt: f32,
) -> Pose {
    let mut p = pose(&Stance {
        speed: 0.0,
        low: 0.0,
        air: 0.0,
        sprint: 0.0,
        slide: 0.0,
        ..*s
    });
    // Down onto the carrier from where one standing has its hips.
    let seat = mul(
        &shift([seat[0], seat[1] - 0.95, seat[2]]),
        &mul(
            &shift([0.0, 0.95, 0.0]),
            &mul(&turn_y(twist), &shift([0.0, -0.95, 0.0])),
        ),
    );
    for (k, (_, m)) in p.parts.iter_mut().enumerate() {
        if !(3..9).contains(&k) {
            *m = mul(&seat, m);
        }
    }
    p.weapon = mul(&seat, &p.weapon);
    let pelvis = p.parts[0].1;
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let hip = at(&pelvis, [side * 0.1, -0.03, 0.0]);
        let ankle = ankle(side);
        let pole = knee(side);
        let (thigh, shin) = leg(hip, ankle, pole);
        let boot = mul(&shift(ankle), &turn_x(tilt));
        p.parts[3 + 3 * k] = (part::THIGH, sided(thigh, side));
        p.parts[4 + 3 * k] = (part::SHIN, sided(shin, side));
        p.parts[5 + 3 * k] = (part::BOOT, sided(boot, side));
    }
    p
}

pub fn pose(s: &Stance) -> Pose {
    if s.hold == Hold::Bike && s.out < 0.0 {
        return ride(s);
    }
    if s.hold == Hold::Skis && s.out < 0.0 {
        return ski(s);
    }
    let run = (s.speed / 4.6).clamp(0.0, 1.0);
    let moving = if s.speed > 0.25 { 1.0 } else { s.speed / 0.25 };
    let (sh, ch) = (sin(s.heading), cos(s.heading));
    let phase = s.stride;
    let ground = 1.0 - s.air;
    // Out of the round it goes down on its back: the knees give first.
    let fall = if s.out >= 0.0 {
        ease(s.out / 520.0)
    } else {
        0.0
    };
    let limp = if s.out >= 0.0 {
        ease(s.out / 260.0)
    } else {
        0.0
    };
    let low = (s.low + 0.45 * sin(fall * TAU / 2.0)).min(1.0);

    // The hips: lower in a duck, bouncing twice a stride, dipping as it
    // lands, and a little to the side over the foot that stands.
    let bounce = 0.028 * run * (1.0 - cos(2.0 * phase)) * 0.5 * ground;
    let dip = 0.1 * libm::expf(-s.landed / 110.0) * ground;
    let breath = 0.004 * sin(s.t * 1.9) * (1.0 - run);
    let slide = s.slide.clamp(0.0, 1.0);
    let sprint = s.sprint.clamp(0.0, 1.0) * (1.0 - slide);
    let hip_y =
        (0.95 - 0.49 * low - bounce - dip + breath + 0.04 * s.air) * (1.0 - slide) + 0.36 * slide;
    let sway = 0.022 * sin(phase) * run * ground;
    let lean = (0.05 + 0.1 * run * ch + 0.32 * low
        - 0.12 * s.air * (s.rise / 4.0).clamp(-1.0, 1.0)
        + 0.18 * sprint)
        * (1.0 - slide)
        - 0.35 * slide;
    let roll = 0.07 * run * sh;
    let twist = 0.14 * sin(phase) * run * ground;
    let flinch = 0.16 * libm::expf(-s.hurt / 90.0);
    let pelvis = mul(
        &shift([sway, hip_y, -0.06 * low]),
        &mul(&turn_y(twist * 0.5), &turn_x(lean * 0.35)),
    );
    let chest = mul(
        &mul(&pelvis, &shift([0.0, WAIST, 0.0])),
        &mul(
            &turn_y(-twist),
            &mul(
                &turn_x(lean * 0.65 - s.pitch * 0.3 - flinch),
                &crate::math::turn_z(-roll),
            ),
        ),
    );
    let head = mul(
        &mul(&chest, &shift([0.0, NECK, 0.0])),
        &turn_x(-s.pitch * 0.6 - lean * 0.8 + flinch * 0.6 + 0.5 * limp),
    );

    // The feet: on the ground each swings forward lifted and goes back
    // planted, along the way the figure goes; in the air they are drawn
    // up, one before the other.
    let reach = reach(s.speed, low) * moving;
    let lift = (0.05 + 0.035 * s.speed).min(0.24) * (1.0 - 0.4 * low) * moving;
    let mut legs = [([0.0f32; 12], [0.0f32; 12], [0.0f32; 12]); 2];
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let p = phase + if side > 0.0 { 0.0 } else { TAU / 2.0 };
        let along = reach * cos(p);
        let up = lift * (-sin(p)).max(0.0);
        let stand = 0.12 + 0.07 * low;
        // Standing still, the foot on the weapon's side is a little
        // behind the other.
        let set = -side * 0.07 * (1.0 - moving);
        let on_ground = [
            side * stand + sh * along,
            ANKLE + up,
            ch * along + 0.05 * low + set,
        ];
        let in_air = if side > 0.0 {
            [0.12, ANKLE + 0.2, 0.2]
        } else {
            [-0.12, ANKLE + 0.04, -0.16]
        };
        let foot = add(
            crate::math::scale(on_ground, ground),
            crate::math::scale(in_air, s.air),
        );
        // In a slide the leading (left) leg is out before the hips and
        // the other bent under them.
        let slid = if side > 0.0 {
            [0.14, ANKLE, 0.02]
        } else {
            [-0.1, ANKLE + 0.02, 0.72]
        };
        let foot = add(
            crate::math::scale(foot, 1.0 - slide),
            crate::math::scale(slid, slide),
        );
        let hip = at(&pelvis, [side * 0.1, -0.03, 0.0]);
        // The knee goes forward, and outward in a duck.
        let pole = [side * (0.25 + 0.9 * low) + sh * 0.4, 0.15, 1.0 + ch * 0.2];
        let (thigh, shin) = leg(hip, foot, pole);
        // The foot: flat when planted, the toe down when it is lifted
        // behind and in the air.
        let toe = 0.5 * (sin(p)).max(0.0) * run * ground + 0.45 * s.air;
        let boot = mul(&shift(foot), &mul(&turn_y(side * 0.12), &turn_x(toe)));
        // The parts are the right leg's: the left is them mirrored.
        legs[k] = (sided(thigh, side), sided(shin, side), sided(boot, side));
    }

    // The weapon, along the aim from the chest; and the hands on it.
    let kick = libm::expf(-s.fired / 70.0);
    let aim = mul(&chest, &turn_x(-s.pitch * 0.7));
    let bob = 0.012 * sin(2.0 * phase) * run;
    let (grip, fore, tilt) = match s.hold {
        Hold::Long => ([0.085, 0.3 + bob, 0.27], Some([0.0, 0.01, 0.3]), 0.0),
        Hold::Short => ([0.03, 0.33 + bob, 0.44], Some([-0.05, -0.03, 0.0]), 0.0),
        Hold::Blade | Hold::Bike | Hold::Skis => ([0.2, 0.16 + bob, 0.3], None, 0.5),
    };
    let lowered = if s.reloading { 1.0 } else { 0.0 };
    // In a sprint the weapon is carried low, turned across the body.
    let weapon = mul(
        &mul(
            &aim,
            &shift([
                grip[0] - 0.06 * sprint,
                grip[1] - 0.08 * lowered - 0.1 * sprint,
                grip[2] - 0.035 * kick - 0.06 * sprint,
            ]),
        ),
        &mul(
            &turn_x(-0.07 * kick + 0.45 * lowered + tilt + 0.55 * sprint),
            &turn_y(-0.25 * lowered + 0.7 * sprint),
        ),
    );
    let hanging = |side: f32| -> V3 {
        // An arm let go: beside the hips; flung out as it falls.
        add(
            at(
                &pelvis,
                [side * (0.3 + 0.25 * limp), -0.04 + 0.3 * limp, 0.05],
            ),
            [0.0, 0.0, 0.0],
        )
    };
    let right = if s.out >= 0.0 {
        hanging(1.0)
    } else {
        at(&weapon, [0.0, -0.035, -0.02])
    };
    let left = match fore {
        Some(_) if s.out >= 0.0 => hanging(-1.0),
        Some(f) if s.reloading => at(&weapon, [f[0] - 0.02, -0.14, 0.1]),
        Some(f) => at(&weapon, [f[0], f[1] - 0.035, f[2]]),
        None => at(&chest, [-0.26, 0.12, 0.22]),
    };
    let front = crate::math::turned(&chest, [0.0, 0.0, 1.0]);
    let mut arms = [([0.0f32; 12], [0.0f32; 12], [0.0f32; 12]); 2];
    for (k, (side, wrist)) in [(-1.0f32, left), (1.0, right)].into_iter().enumerate() {
        let shoulder = at(&chest, [side * 0.2, 0.36, 0.0]);
        // The elbow hangs down and out.
        let pole = crate::math::turned(&chest, [side * 0.7, -1.0, -0.35]);
        let (upper, forearm) = arm(shoulder, wrist, pole, front);
        // The hand goes on along the forearm; the right one is the
        // model mirrored (it is a left hand, `models::part::HAND`).
        let hand = mul(&forearm, &shift([0.0, -FORE, 0.0]));
        let hand = if side > 0.0 {
            mul(&hand, &crate::math::sized([-1.0, 1.0, 1.0]))
        } else {
            hand
        };
        // The arm's parts are the right arm's: the left is them mirrored.
        arms[k] = (sided(upper, side), sided(forearm, side), hand);
    }

    let mut parts = [
        (part::PELVIS, pelvis),
        (part::CHEST, chest),
        (part::HEAD, head),
        (part::THIGH, legs[0].0),
        (part::SHIN, legs[0].1),
        (part::BOOT, legs[0].2),
        (part::THIGH, legs[1].0),
        (part::SHIN, legs[1].1),
        (part::BOOT, legs[1].2),
        (part::UPPER_ARM, arms[0].0),
        (part::FOREARM, arms[0].1),
        (part::HAND, arms[0].2),
        (part::UPPER_ARM, arms[1].0),
        (part::FOREARM, arms[1].1),
        (part::HAND, arms[1].2),
    ];
    let mut weapon = weapon;
    if fall > 0.0 {
        // The whole of it tips over backwards about its heels and comes
        // to lie on its back.
        let over = mul(
            &shift([0.0, 0.14 * fall, -0.1 * fall]),
            &turn_x(-fall * TAU / 4.0),
        );
        for (_, m) in parts.iter_mut() {
            *m = mul(&over, m);
        }
        weapon = mul(&over, &weapon);
    }
    Pose {
        parts,
        weapon,
        armed: s.out < 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::len;

    fn stance() -> Stance {
        Stance {
            speed: 0.0,
            heading: 0.0,
            stride: 0.0,
            low: 0.0,
            air: 0.0,
            rise: 0.0,
            landed: 10_000.0,
            pitch: 0.0,
            hold: Hold::Long,
            fired: 10_000.0,
            hurt: 10_000.0,
            reloading: false,
            out: -1.0,
            t: 0.0,
            sprint: 0.0,
            slide: 0.0,
        }
    }

    fn origin(m: &M34) -> V3 {
        [m[3], m[7], m[11]]
    }

    /// Whatever a figure does, its limbs keep their lengths, its feet do
    /// not go under the ground, its head is where a shot would look for
    /// it, and nothing in it is not a number.
    #[test]
    fn a_figure_holds_together_whatever_it_does() {
        let mut worst_head = 0.0f32;
        for k in 0..4_000 {
            let f = k as f32;
            let s = Stance {
                speed: (f * 0.37) % 5.5,
                heading: (f * 0.91) % TAU,
                stride: (f * 0.13) % TAU,
                low: if k % 3 == 0 {
                    ((f * 0.07) % 1.0).min(1.0)
                } else {
                    0.0
                },
                air: if k % 5 == 0 { (f * 0.11) % 1.0 } else { 0.0 },
                rise: (f * 0.3) % 8.0 - 4.0,
                landed: (f * 7.0) % 400.0,
                pitch: ((f * 0.05) % 2.6) - 1.3,
                hold: [Hold::Long, Hold::Short, Hold::Blade][k % 3],
                fired: (f * 3.0) % 300.0,
                hurt: (f * 5.0) % 500.0,
                reloading: k % 7 == 0,
                out: if k % 11 == 0 {
                    (f * 13.0) % 900.0
                } else {
                    -1.0
                },
                t: f * 0.016,
                sprint: 0.0,
                slide: 0.0,
            };
            let p = pose(&s);
            for (id, m) in p.parts.iter() {
                assert!(m.iter().all(|v| v.is_finite()), "{s:?}: part {id}");
            }
            assert!(p.weapon.iter().all(|v| v.is_finite()));
            // Thigh to shin, upper arm to forearm: the joints meet.
            for (a, b, l) in [
                (3, 4, THIGH),
                (6, 7, THIGH),
                (9, 10, UPPER),
                (12, 13, UPPER),
            ] {
                let d = len(sub(origin(&p.parts[a].1), origin(&p.parts[b].1)));
                assert!((d - l).abs() < 1e-3, "{s:?}: {a} to {b} is {d}");
            }
            if s.out < 0.0 {
                // The boots are on the ground or over it.
                for b in [5, 8] {
                    assert!(origin(&p.parts[b].1)[1] >= ANKLE - 1e-3, "{s:?}");
                }
                // The head, standing still and ducked all the way: where
                // the rules have it (1.62 and 1.12 over the feet), a hand
                // either way.
                if s.air == 0.0 && s.speed < 0.3 && (s.low == 0.0 || s.low > 0.97) {
                    let middle = at(&p.parts[2].1, [0.0, 0.13, 0.0]);
                    let rules = if s.low == 0.0 { 1.62 } else { 1.12 };
                    worst_head = worst_head.max((middle[1] - rules).abs());
                }
            }
        }
        assert!(
            worst_head < 0.14,
            "the head is {worst_head} m from the rules'"
        );
        // Out of the round for a second: it lies low.
        let lying = pose(&Stance {
            out: 2_000.0,
            ..stance()
        });
        for (_, m) in lying.parts.iter() {
            assert!(origin(m)[1] < 0.5, "{:?}", origin(m));
        }
        assert!(!lying.armed);
    }

    fn det(m: &M34) -> f32 {
        m[0] * (m[5] * m[10] - m[6] * m[9]) - m[1] * (m[4] * m[10] - m[6] * m[8])
            + m[2] * (m[4] * m[9] - m[5] * m[8])
    }

    /// On a bike, the figure sits on the saddle, its hands reach their
    /// grips and its feet their pedals all the way round a turn of the
    /// cranks, its limbs keep their lengths, and its head is about where
    /// a shot would look for it (the rules have it 1.62 over the feet).
    #[test]
    fn a_rider_sits_with_its_hands_and_feet_where_they_go() {
        for k in 0..64 {
            let stride = k as f32 / 64.0 * TAU;
            let p = pose(&Stance {
                speed: 6.0,
                stride,
                hold: Hold::Bike,
                pitch: (k as f32 * 0.37) % 1.2 - 0.6,
                ..stance()
            });
            assert!(!p.armed);
            for (id, m) in p.parts.iter() {
                assert!(m.iter().all(|v| v.is_finite()), "{stride}: part {id}");
            }
            for (a, b, l) in [
                (3, 4, THIGH),
                (6, 7, THIGH),
                (9, 10, UPPER),
                (12, 13, UPPER),
            ] {
                let d = len(sub(origin(&p.parts[a].1), origin(&p.parts[b].1)));
                assert!((d - l).abs() < 1e-3, "{stride}: {a} to {b} is {d}");
            }
            // Each wrist where it was sent: the arm reached it.
            for (fore, side) in [(10, -1.0f32), (13, 1.0)] {
                let wrist = at(&p.parts[fore].1, [0.0, -FORE, 0.0]);
                let want = [
                    side * bike::GRIP[0] - side * 0.01,
                    bike::GRIP[1] + 0.03,
                    bike::GRIP[2] - 0.07,
                ];
                assert!(len(sub(wrist, want)) < 0.01, "{stride}: {wrist:?}");
            }
            // Each ankle on its pedal: the leg reached it.
            for (shin, side) in [(4, -1.0f32), (7, 1.0)] {
                let ankle = at(&p.parts[shin].1, [0.0, -SHIN, 0.0]);
                let on = pedal(crank(stride), side);
                let want = [on[0], on[1] + ANKLE, on[2] - 0.08];
                assert!(len(sub(ankle, want)) < 0.01, "{stride}: {ankle:?}");
            }
            let pelvis = origin(&p.parts[0].1);
            assert!((pelvis[1] - bike::SADDLE[1] - 0.065).abs() < 1e-3);
            let head = at(&p.parts[2].1, [0.0, 0.13, 0.0]);
            assert!(
                (head[1] - 1.62).abs() < 0.12,
                "{stride}: the head at {head:?}"
            );
        }
    }

    /// The model of a hand is a left hand (`models::part::HAND`): a
    /// figure's right hand is it mirrored, and its left is not, however
    /// it holds (the owner: the hands held the weapon the wrong way).
    #[test]
    fn a_figure_s_right_hand_is_the_left_mirrored() {
        for hold in [Hold::Long, Hold::Short, Hold::Blade] {
            let p = pose(&Stance {
                speed: 0.0,
                heading: 0.0,
                stride: 0.0,
                low: 0.0,
                air: 0.0,
                rise: 0.0,
                landed: 1_000.0,
                pitch: 0.0,
                hold,
                fired: 1_000.0,
                hurt: 1_000.0,
                reloading: false,
                out: -1.0,
                t: 0.0,
                sprint: 0.0,
                slide: 0.0,
            });
            let hands: Vec<f32> = p
                .parts
                .iter()
                .filter(|(k, _)| *k == crate::models::part::HAND)
                .map(|(_, m)| det(m))
                .collect();
            assert_eq!(hands.len(), 2);
            assert!(hands[0] > 0.5, "{hold:?}: the left {hands:?}");
            assert!(hands[1] < -0.5, "{hold:?}: the right {hands:?}");
        }
    }
}
