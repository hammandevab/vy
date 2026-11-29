//! The dummies: their own sine, cosine and square root, the mesh of a
//! limb, the skeleton and how it moves, and the projection with back-face
//! culling, flat shading and an ordering table.
//!
//! Angles are whole numbers, 65 536 to the turn, and everything else is
//! `f32` addition, multiplication and division in a fixed order, which
//! WebAssembly and every native target compute alike: the same clock
//! gives the same faces, bit for bit (SPEC-2.1.5). `core` has no `sin`,
//! `cos` or `sqrt` and the SDK brings no `libm`, so they are written
//! here, as in `modules/rymd`.

use alloc::vec::Vec;

/// A point or direction.
pub type V3 = [f32; 3];
/// A rotation, as its three rows.
pub type M3 = [V3; 3];

/// Angle units in a full turn.
pub const TURN: i32 = 65_536;
const QUARTER: i32 = TURN / 4;
/// Angle units in a degree, to the nearest.
pub const DEG: i32 = 182;

/// The parts of a dummy.
pub const PARTS: usize = 15;
/// The dummies.
pub const DUMMIES: usize = 2;

/// Towards the light, in the room: up, from the left, from the eye's
/// side. Unit length.
const LIGHT: V3 = [-0.371_390_7, 0.742_781_4, -0.557_086];
/// The light every face has, and what the direct light adds.
const AMBIENT: f32 = 0.30;
const DIRECT: f32 = 0.70;

/// Where the eye looks, how far from it the eye is, and how far down it
/// looks: seven degrees.
pub const TARGET: V3 = [0.0, 0.92, 0.0];
pub const DISTANCE: f32 = 3.3;
pub const PITCH: i32 = -7 * DEG;

/// The ordering table: faces are put in one of `BUCKETS` by how far
/// from the eye their middle is, between `NEAR` and `FAR`, and drawn
/// from the furthest bucket to the nearest. A bucket is 5 mm deep.
pub const BUCKETS: usize = 640;
pub const NEAR: f32 = 1.7;
pub const FAR: f32 = 4.9;

/// How much a face is grown in the window, in pixels, away from its
/// middle: two faces that meet then overlap instead of each covering its
/// edge pixels in part and showing the floor through the seam.
pub const GROW: f32 = 0.5;

/// The sine of `a` angle units, `0..=QUARTER`: the Taylor polynomial to
/// the ninth power, off by less than 4 × 10⁻⁶.
fn sin_quarter(a: i32) -> f32 {
    let x = a as f32 * (core::f32::consts::FRAC_PI_2 / QUARTER as f32);
    let x2 = x * x;
    let tail = 1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362_880.0));
    x * (1.0 + x2 * (-1.0 / 6.0 + x2 * tail))
}

/// The sine of `angle` units (65 536 to the turn).
pub fn sin(angle: i32) -> f32 {
    let a = angle.rem_euclid(TURN);
    let r = a % QUARTER;
    match a / QUARTER {
        0 => sin_quarter(r),
        1 => sin_quarter(QUARTER - r),
        2 => -sin_quarter(r),
        _ => -sin_quarter(QUARTER - r),
    }
}

/// The cosine of `angle` units.
pub fn cos(angle: i32) -> f32 {
    sin(angle.wrapping_add(QUARTER))
}

/// The square root: a first guess from the bits, then four steps of
/// Newton's method.
pub fn sqrt(v: f32) -> f32 {
    if v <= 0.0 {
        return 0.0;
    }
    let mut x = f32::from_bits((v.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..4 {
        x = 0.5 * (x + v / x);
    }
    x
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: V3) -> V3 {
    let len = sqrt(dot(a, a));
    if len == 0.0 {
        a
    } else {
        [a[0] / len, a[1] / len, a[2] / len]
    }
}

/// `m` times `v`.
pub fn apply(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

/// The transpose of `m` times `v`: for a rotation, `v` turned back.
fn apply_back(m: &M3, v: V3) -> V3 {
    [
        m[0][0] * v[0] + m[1][0] * v[1] + m[2][0] * v[2],
        m[0][1] * v[0] + m[1][1] * v[1] + m[2][1] * v[2],
        m[0][2] * v[0] + m[1][2] * v[1] + m[2][2] * v[2],
    ]
}

/// `a` times `b`: `b` first, then `a`.
fn mul(a: &M3, b: &M3) -> M3 {
    let col = |j: usize| [b[0][j], b[1][j], b[2][j]];
    let (c0, c1, c2) = (col(0), col(1), col(2));
    [
        [dot(a[0], c0), dot(a[0], c1), dot(a[0], c2)],
        [dot(a[1], c0), dot(a[1], c1), dot(a[1], c2)],
        [dot(a[2], c0), dot(a[2], c1), dot(a[2], c2)],
    ]
}

/// A turn around the x axis: positive swings what hangs down backwards.
fn rot_x(a: i32) -> M3 {
    let (s, c) = (sin(a), cos(a));
    [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}

/// A turn around the upright axis: a quarter turns the front, which is
/// towards z, towards x.
pub fn rot_y(a: i32) -> M3 {
    let (s, c) = (sin(a), cos(a));
    [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}

/// A turn around the z axis.
fn rot_z(a: i32) -> M3 {
    let (s, c) = (sin(a), cos(a));
    [[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// A joint's turn: around z, then x, then the upright axis.
fn joint(angles: [i32; 3]) -> M3 {
    let [x, y, z] = angles;
    let bent = mul(&rot_x(x), &rot_z(z));
    if y == 0 {
        bent
    } else {
        mul(&rot_y(y), &bent)
    }
}

/// The eye's rotation: the room turned by `yaw` around the upright
/// axis, then tilted by [`PITCH`].
pub fn eye(yaw: i32) -> M3 {
    mul(&rot_x(PITCH), &rot_y(yaw))
}

/// Which way a part's mesh runs from its joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Up, as the trunk and the head.
    Up,
    /// Down, as an arm or a leg at rest.
    Down,
    /// Forwards, as a foot.
    Fore,
}

/// What a part is made of, for its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cloth {
    /// The dummy's own padding.
    Body,
    /// Its head, a shade lighter.
    Head,
    /// Trunks and gloves, in the dummy's own colour.
    Own,
    /// Its shoes.
    Shoe,
}

/// One part of the skeleton: where its joint is in the part it hangs
/// from, and its shape, a barrel along its axis.
#[derive(Clone, Copy, Debug)]
pub struct Bone {
    /// The part it hangs from; the first hangs from nothing.
    pub parent: usize,
    /// Its joint, in the parent's own space.
    pub at: V3,
    pub axis: Axis,
    pub len: f32,
    /// The radius at the joint and at the far end, before the rounding
    /// of the ends.
    pub r0: f32,
    pub r1: f32,
    /// The radius is this much of itself sideways and front to back.
    pub wide: f32,
    pub deep: f32,
    pub cloth: Cloth,
}

const fn bone(
    parent: usize,
    at: V3,
    axis: Axis,
    len: f32,
    radii: (f32, f32),
    oval: (f32, f32),
    cloth: Cloth,
) -> Bone {
    Bone {
        parent,
        at,
        axis,
        len,
        r0: radii.0,
        r1: radii.1,
        wide: oval.0,
        deep: oval.1,
        cloth,
    }
}

/// The parts, by number.
pub const HIPS: usize = 0;
pub const CHEST: usize = 1;
pub const HEAD: usize = 2;
/// The first of each pair is on the dummy's own left, which is its lead
/// side: the hand that jabs and the foot that stands in front.
pub const ARM: [usize; 2] = [3, 4];
pub const FOREARM: [usize; 2] = [5, 6];
pub const HAND: [usize; 2] = [7, 8];
pub const THIGH: [usize; 2] = [9, 10];
pub const SHIN: [usize; 2] = [11, 12];
pub const FOOT: [usize; 2] = [13, 14];

/// How long a thigh and a shin are between their joints, and how high
/// over the floor the ankle is when the foot stands on it.
const THIGH_LEN: f32 = 0.42;
const SHIN_LEN: f32 = 0.40;
const ANKLE: f32 = 0.07;

/// The skeleton. A parent comes before the parts that hang from it.
pub const BONES: [Bone; PARTS] = [
    bone(
        0,
        [0.0, 0.0, 0.0],
        Axis::Up,
        0.24,
        (0.19, 0.17),
        (1.0, 0.72),
        Cloth::Own,
    ),
    bone(
        HIPS,
        [0.0, 0.17, 0.0],
        Axis::Up,
        0.42,
        (0.17, 0.215),
        (1.0, 0.78),
        Cloth::Body,
    ),
    bone(
        CHEST,
        [0.0, 0.40, 0.0],
        Axis::Up,
        0.27,
        (0.12, 0.12),
        (0.92, 1.0),
        Cloth::Head,
    ),
    bone(
        CHEST,
        [-0.22, 0.33, 0.0],
        Axis::Down,
        0.30,
        (0.066, 0.056),
        (1.0, 1.0),
        Cloth::Body,
    ),
    bone(
        CHEST,
        [0.22, 0.33, 0.0],
        Axis::Down,
        0.30,
        (0.066, 0.056),
        (1.0, 1.0),
        Cloth::Body,
    ),
    bone(
        ARM[0],
        [0.0, -0.27, 0.0],
        Axis::Down,
        0.28,
        (0.054, 0.046),
        (1.0, 1.0),
        Cloth::Body,
    ),
    bone(
        ARM[1],
        [0.0, -0.27, 0.0],
        Axis::Down,
        0.28,
        (0.054, 0.046),
        (1.0, 1.0),
        Cloth::Body,
    ),
    bone(
        FOREARM[0],
        [0.0, -0.24, 0.0],
        Axis::Down,
        0.16,
        (0.075, 0.075),
        (1.0, 1.0),
        Cloth::Own,
    ),
    bone(
        FOREARM[1],
        [0.0, -0.24, 0.0],
        Axis::Down,
        0.16,
        (0.075, 0.075),
        (1.0, 1.0),
        Cloth::Own,
    ),
    bone(
        HIPS,
        [-0.105, 0.03, 0.0],
        Axis::Down,
        0.47,
        (0.10, 0.072),
        (1.0, 1.0),
        Cloth::Body,
    ),
    bone(
        HIPS,
        [0.105, 0.03, 0.0],
        Axis::Down,
        0.47,
        (0.10, 0.072),
        (1.0, 1.0),
        Cloth::Body,
    ),
    bone(
        THIGH[0],
        [0.0, -THIGH_LEN, 0.0],
        Axis::Down,
        0.45,
        (0.072, 0.052),
        (1.0, 1.0),
        Cloth::Body,
    ),
    bone(
        THIGH[1],
        [0.0, -THIGH_LEN, 0.0],
        Axis::Down,
        0.45,
        (0.072, 0.052),
        (1.0, 1.0),
        Cloth::Body,
    ),
    bone(
        SHIN[0],
        [0.0, -SHIN_LEN, -0.07],
        Axis::Fore,
        0.27,
        (0.062, 0.058),
        (0.82, 1.0),
        Cloth::Shoe,
    ),
    bone(
        SHIN[1],
        [0.0, -SHIN_LEN, -0.07],
        Axis::Fore,
        0.27,
        (0.062, 0.058),
        (0.82, 1.0),
        Cloth::Shoe,
    ),
];

/// One flat face of a mesh: three or four corners, its outward unit
/// normal and its middle, all in the part's own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Indices into the mesh's corners; the first `n` count.
    pub corners: [u16; 4],
    /// Three or four.
    pub n: u8,
    pub normal: V3,
    pub middle: V3,
}

/// A part's mesh: a barrel of `sides` faces around and `rings` along,
/// closed to a point at each end, so `sides × rings` faces in all: a fan
/// of triangles at each end and quadrilaterals between.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub corners: Vec<V3>,
    pub faces: Vec<Face>,
}

impl Mesh {
    /// The mesh of `bone` with `sides` faces around and `rings` along,
    /// at least three and two.
    pub fn barrel(bone: &Bone, sides: usize, rings: usize) -> Mesh {
        // A point `h` along the axis and (`x`, `z`) off it.
        let place = |x: f32, z: f32, h: f32| -> V3 {
            match bone.axis {
                Axis::Up => [x, h, z],
                Axis::Down => [x, -h, z],
                Axis::Fore => [x, z, h],
            }
        };
        let mut mesh = Mesh {
            corners: Vec::with_capacity(sides * (rings - 1) + 2),
            faces: Vec::with_capacity(sides * rings),
        };
        mesh.corners.push(place(0.0, 0.0, 0.0));
        for i in 1..rings {
            let t = i as f32 / rings as f32;
            // Round at the ends: the radius follows the root of a half
            // turn's sine, which is fuller than a sphere's.
            let round = sqrt(sin((i as i32 * (TURN / 2)) / rings as i32));
            let r = (bone.r0 + (bone.r1 - bone.r0) * t) * round;
            for j in 0..sides {
                let a = (j as i32 * TURN) / sides as i32;
                mesh.corners.push(place(
                    r * bone.wide * cos(a),
                    r * bone.deep * sin(a),
                    bone.len * t,
                ));
            }
        }
        mesh.corners.push(place(0.0, 0.0, bone.len));
        let first = 0u16;
        let last = (mesh.corners.len() - 1) as u16;
        let ring = |i: usize, j: usize| (1 + (i - 1) * sides + j % sides) as u16;
        for j in 0..sides {
            mesh.face(bone, &[first, ring(1, j), ring(1, j + 1)]);
        }
        for i in 1..rings - 1 {
            for j in 0..sides {
                mesh.face(
                    bone,
                    &[
                        ring(i, j),
                        ring(i + 1, j),
                        ring(i + 1, j + 1),
                        ring(i, j + 1),
                    ],
                );
            }
        }
        for j in 0..sides {
            mesh.face(bone, &[ring(rings - 1, j), last, ring(rings - 1, j + 1)]);
        }
        mesh
    }

    /// Add a face, its normal away from the axis.
    fn face(&mut self, bone: &Bone, corners: &[u16]) {
        let at = |i: usize| self.corners[usize::from(corners[i])];
        let mut middle = [0.0f32; 3];
        for i in 0..corners.len() {
            middle = add(middle, at(i));
        }
        let n = corners.len() as f32;
        let middle = [middle[0] / n, middle[1] / n, middle[2] / n];
        // Out is away from the axis, and at the ends along it too: from
        // the middle of the barrel.
        let half = bone.len / 2.0;
        let core = match bone.axis {
            Axis::Up => [0.0, half, 0.0],
            Axis::Down => [0.0, -half, 0.0],
            Axis::Fore => [0.0, 0.0, half],
        };
        let out = sub(middle, core);
        let mut normal = unit(cross(sub(at(1), at(0)), sub(at(2), at(0))));
        if dot(normal, out) < 0.0 {
            normal = [-normal[0], -normal[1], -normal[2]];
        }
        let mut four = [0u16; 4];
        four[..corners.len()].copy_from_slice(corners);
        self.faces.push(Face {
            corners: four,
            n: corners.len() as u8,
            normal,
            middle,
        });
    }
}

/// How a dummy stands at a time: every joint's turn around x, the
/// upright axis and z, in angle units, and where its hips are over the
/// floor and along the line between the two.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub joints: [[i32; 3]; PARTS],
    /// The hips' height over the floor.
    pub height: f32,
    /// How far the dummy has stepped towards the other.
    pub step: f32,
}

/// A wave: the sine of `clock` in a period of `period` ms.
fn wave(clock: u32, period: u32) -> f32 {
    sin(((u64::from(clock % period) * TURN as u64) / u64::from(period)) as i32)
}

/// A move that happens once in every `period` ms, `dur` ms long from
/// `start`: 0 outside it, and inside it up to 1 and back, as half a sine.
fn bump(clock: u32, period: u32, start: u32, dur: u32) -> f32 {
    let p = (clock % period + period - start % period) % period;
    if p >= dur {
        0.0
    } else {
        sin(((u64::from(p) * (TURN / 2) as u64) / u64::from(dur)) as i32)
    }
}

/// An angle in units from degrees that are not whole.
fn deg(d: f32) -> i32 {
    (d * DEG as f32) as i32
}

/// When the moves are, in ms: the bounce of the stance, the step
/// towards the other and back, the jab with the lead hand and the kick
/// with the rear leg. The second dummy does the same half a period
/// later, so one strikes while the other stands.
pub const BOUNCE_MS: u32 = 760;
pub const STEP_MS: u32 = 3_400;
pub const JAB_MS: u32 = 2_600;
pub const JAB_AT: u32 = 600;
pub const JAB_LEN: u32 = 420;
pub const KICK_MS: u32 = 5_200;
pub const KICK_AT: u32 = 3_300;
pub const KICK_LEN: u32 = 900;
// A move ends before its period does.
const _: () = assert!(JAB_AT + JAB_LEN <= JAB_MS && KICK_AT + KICK_LEN <= KICK_MS);

impl Pose {
    /// How dummy `who` stands when the clock is at `clock` ms.
    pub fn at(clock: u32, who: usize) -> Pose {
        let late = who as u32;
        let jab = bump(clock + late * (JAB_MS / 2), JAB_MS, JAB_AT, JAB_LEN);
        let kick_at = clock + late * (KICK_MS / 2);
        let kick = bump(kick_at, KICK_MS, KICK_AT, KICK_LEN);
        // The leg is out for the third in the middle of the kick.
        let snap = bump(kick_at, KICK_MS, KICK_AT + KICK_LEN / 3, KICK_LEN / 3);
        let bounce = wave(clock + late * 190, BOUNCE_MS);
        let sway = wave(clock + late * 900, STEP_MS);

        // The stance: knees bent by `bend`, the lead leg `split` ahead
        // of the hips and the rear leg as far behind them.
        let bend = 13.0 + 4.0 * bounce;
        let split = 15.0;
        let lead = -(split + bend);
        let rear = split - bend;
        let mut j = [[0i32; 3]; PARTS];
        j[THIGH[0]] = [deg(lead), 0, deg(-4.0)];
        j[SHIN[0]] = [deg(2.0 * bend), 0, 0];
        j[FOOT[0]] = [deg(split - bend), 0, 0];
        // The rear leg lifts for the kick: the thigh comes up to the
        // front, the knee folds and then opens.
        let thigh = rear + (-78.0 - rear) * kick;
        let shin = 2.0 * bend + (100.0 - 2.0 * bend) * kick - 96.0 * snap;
        j[THIGH[1]] = [deg(thigh), 0, deg(4.0)];
        j[SHIN[1]] = [deg(shin), 0, 0];
        j[FOOT[1]] = [deg(-(thigh + shin) + 18.0 * kick), 0, 0];

        // The trunk leans back a little in the kick and turns into the
        // jab; the head stays on the other.
        let turn = 16.0 * jab;
        // The hips are turned so that the lead side is in front.
        j[HIPS] = [deg(4.0 - 9.0 * kick), deg(24.0 + 5.0 * jab), 0];
        j[CHEST] = [deg(5.0 + 2.0 * bounce), deg(turn), deg(2.0 * sway)];
        j[HEAD] = [deg(4.0), deg(-24.0 - turn * 0.6), deg(-2.0 * sway)];

        // The guard: both fists before the chin. The lead arm goes out
        // straight in the jab.
        let up = -52.0 + (-84.0 + 52.0) * jab + 3.0 * bounce;
        let fold = -98.0 + (-6.0 + 98.0) * jab;
        j[ARM[0]] = [deg(up), 0, deg(-10.0 + 8.0 * jab)];
        j[FOREARM[0]] = [deg(fold), 0, deg(8.0 - 8.0 * jab)];
        j[ARM[1]] = [deg(-44.0 - 3.0 * bounce), 0, deg(14.0)];
        j[FOREARM[1]] = [deg(-104.0), 0, deg(-12.0)];
        // The fists are curled a little, the lead one straight in the jab.
        j[HAND[0]] = [deg(-12.0 + 12.0 * jab), 0, 0];
        j[HAND[1]] = [deg(-12.0), 0, 0];

        // The hips are as high as the lead leg is long, bent as it is.
        let reach = THIGH_LEN * cos(deg(split + bend)) + SHIN_LEN * cos(deg(split - bend));
        Pose {
            joints: j,
            height: ANKLE + reach - BONES[THIGH[0]].at[1],
            step: 0.05 * sway + 0.07 * jab,
        }
    }
}

/// How far apart the two stand, hips to hips, before they step.
const APART: f32 = 1.34;

/// Where a dummy's parts are in the room: each part's rotation and the
/// place of its joint.
#[derive(Clone, Copy, Debug)]
pub struct Stand {
    pub turn: [M3; PARTS],
    pub at: [V3; PARTS],
}

impl Stand {
    /// Dummy `who` in `pose`: the first on the left facing right, the
    /// second on the right facing left.
    pub fn of(pose: &Pose, who: usize) -> Stand {
        let side = if who == 0 { -1.0 } else { 1.0 };
        let facing = if who == 0 { QUARTER } else { -QUARTER };
        let mut stand = Stand {
            turn: [[[0.0; 3]; 3]; PARTS],
            at: [[0.0; 3]; PARTS],
        };
        for (i, bone) in BONES.iter().enumerate() {
            let own = joint(pose.joints[i]);
            if i == HIPS {
                stand.turn[i] = mul(&rot_y(facing), &own);
                stand.at[i] = [side * (APART / 2.0 - pose.step), pose.height, 0.0];
            } else {
                let parent = stand.turn[bone.parent];
                stand.turn[i] = mul(&parent, &own);
                stand.at[i] = add(stand.at[bone.parent], apply(&parent, bone.at));
            }
        }
        stand
    }
}

/// How the room is seen: the eye's rotation, the focal length in pixels
/// and where [`TARGET`] lands in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub eye: M3,
    pub focal: f32,
    pub centre: (f32, f32),
}

impl View {
    /// A point of the room in the window, and how far from the eye it is
    /// along the line of sight.
    pub fn see(&self, p: V3) -> (f32, f32, f32) {
        let e = apply(&self.eye, sub(p, TARGET));
        let z = e[2] + DISTANCE;
        let k = self.focal / z;
        (self.centre.0 + e[0] * k, self.centre.1 - e[1] * k, z)
    }
}

/// A face to draw: its corners in the window, among the projector's
/// points, and its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    /// Indices into the projector's points; the first `n` count.
    pub corners: [u32; 4],
    pub n: u8,
    /// The colour, `0xRRGGBB`.
    pub rgb: u32,
    /// Its place in the ordering table: 0 is the furthest.
    pub bucket: u16,
}

/// What a projection came to, for the page's readout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    /// Faces looked at.
    pub faces: u32,
    /// Faces turned towards the eye, which are the ones drawn.
    pub drawn: u32,
}

/// Projects the dummies, keeping its buffers between frames so a frame
/// allocates nothing once they have grown to the largest meshes.
#[derive(Clone, Debug, Default)]
pub struct Projector {
    /// Every corner in the window.
    points: Vec<(f32, f32)>,
    /// The faces turned towards the eye, in the order they were found.
    faces: Vec<Drawn>,
    /// How many faces each bucket has, then where each bucket begins.
    heads: Vec<u32>,
    /// The faces' numbers, the furthest first.
    order: Vec<u32>,
    count: Count,
}

impl Projector {
    /// Forget the last frame.
    pub fn begin(&mut self) {
        self.points.clear();
        self.faces.clear();
        self.count = Count::default();
    }

    /// Add one dummy: its `meshes` standing as `stand` says, seen by
    /// `view`, each part in the colour `tint` gives its cloth at full
    /// light. Faces turned away from the eye are left out.
    pub fn add(
        &mut self,
        meshes: &[Mesh; PARTS],
        stand: &Stand,
        view: &View,
        tint: impl Fn(Cloth) -> (u8, u8, u8),
    ) {
        // The eye in the room.
        let eye = add(TARGET, apply_back(&view.eye, [0.0, 0.0, -DISTANCE]));
        for (i, mesh) in meshes.iter().enumerate() {
            let turn = &stand.turn[i];
            // From the part's own space to the eye's: `m` and `t`.
            let m = mul(&view.eye, turn);
            let mut t = apply(&view.eye, sub(stand.at[i], TARGET));
            t[2] += DISTANCE;
            let base = self.points.len() as u32;
            for c in &mesh.corners {
                let z = dot(m[2], *c) + t[2];
                let k = view.focal / z;
                self.points.push((
                    view.centre.0 + (dot(m[0], *c) + t[0]) * k,
                    view.centre.1 - (dot(m[1], *c) + t[1]) * k,
                ));
            }
            // The eye and the light in the part's own space, so a face
            // costs two dot products to cull and to light.
            let from = apply_back(turn, sub(eye, stand.at[i]));
            let light = apply_back(turn, LIGHT);
            let (r, g, b) = tint(BONES[i].cloth);
            for face in &mesh.faces {
                if dot(face.normal, sub(from, face.middle)) <= 0.0 {
                    continue;
                }
                let shade = AMBIENT + DIRECT * dot(face.normal, light).max(0.0);
                let part = |c: u8| (f32::from(c) * shade) as u32;
                let depth = dot(m[2], face.middle) + t[2];
                let slot = (FAR - depth) * (BUCKETS as f32 / (FAR - NEAR));
                let c = face.corners;
                self.faces.push(Drawn {
                    corners: [
                        base + u32::from(c[0]),
                        base + u32::from(c[1]),
                        base + u32::from(c[2]),
                        base + u32::from(c[3]),
                    ],
                    n: face.n,
                    rgb: part(r) << 16 | part(g) << 8 | part(b),
                    // The nearest bucket has the highest number.
                    bucket: (slot as i32).clamp(0, BUCKETS as i32 - 1) as u16,
                });
            }
            self.count.faces += mesh.faces.len() as u32;
        }
        self.count.drawn = self.faces.len() as u32;
    }

    /// Put the faces in order, the furthest first: a counting sort on
    /// the buckets, in which faces of one bucket keep the order they
    /// were found in, so the order is the same wherever it is computed.
    pub fn sort(&mut self) {
        self.heads.clear();
        self.heads.resize(BUCKETS + 1, 0);
        for face in &self.faces {
            self.heads[usize::from(face.bucket) + 1] += 1;
        }
        for b in 0..BUCKETS {
            self.heads[b + 1] += self.heads[b];
        }
        self.order.clear();
        self.order.resize(self.faces.len(), 0);
        for (i, face) in self.faces.iter().enumerate() {
            let head = &mut self.heads[usize::from(face.bucket)];
            self.order[*head as usize] = i as u32;
            *head += 1;
        }
    }

    /// What the projection came to.
    pub fn count(&self) -> Count {
        self.count
    }

    /// The faces in the order to draw them: the painter's algorithm,
    /// nearer faces over further ones.
    pub fn drawn(&self) -> impl Iterator<Item = &Drawn> + '_ {
        self.order.iter().map(|&i| &self.faces[i as usize])
    }

    /// A face's corners in the window, each moved [`GROW`] pixels away
    /// from the face's middle.
    pub fn outline(&self, face: &Drawn) -> ([(f32, f32); 4], usize) {
        let n = usize::from(face.n);
        let mut at = [(0.0f32, 0.0f32); 4];
        let (mut mx, mut my) = (0.0f32, 0.0f32);
        for (slot, &c) in at.iter_mut().zip(&face.corners[..n]) {
            *slot = self.points[c as usize];
            mx += slot.0;
            my += slot.1;
        }
        let inv = if n == 3 { 1.0 / 3.0 } else { 0.25 };
        let (mx, my) = (mx * inv, my * inv);
        for p in &mut at[..n] {
            p.0 += if p.0 >= mx { GROW } else { -GROW };
            p.1 += if p.1 >= my { GROW } else { -GROW };
        }
        (at, n)
    }
}
