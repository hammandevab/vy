//! The place: how high the hill is and what stands on it. The rules walk on
//! it, the page draws it, and the eye keeps out of it: there is one hill.
//!
//! How high it is lies in `mark.bin`, which `smide/kullen.py` of the vy2
//! repository makes from the places below and a few heights between them.
//! Make it your own: another table or another [`height`], other trees. The
//! tests in `tests.rs` walk into every corner of it.

use vy_rules::lazy::Lazy;
use vy_rules::math::sqrt;
use vy_rules::walk::{self, Block, Gait, Land, Solid, V2};
use vy_rules::ways::Ways;

/// Where one comes in, and the beacon at the top.
pub const START: V2 = [0.0, -25.0];
pub const TOP: V2 = [0.0, 0.0];
/// About how far out the shore goes round it.
pub const EDGE: f32 = 30.0;
/// How high the sea is, and how far out into it one wades.
pub const SEA: f32 = -0.45;
pub const WADE: f32 = 2.4;

/// The path from the start to the top.
pub const PATH: [V2; 9] = [
    START,
    [5.5, -20.0],
    [12.0, -14.0],
    [14.5, -5.0],
    [11.0, 5.0],
    [2.0, 10.5],
    [-6.5, 7.5],
    [-7.0, 0.5],
    [-2.2, -1.6],
];

/// Trees, and how large each is; stones, and how wide.
pub const TREES: [(V2, f32); 16] = [
    ([-7.6, -20.0], 1.1),
    ([7.6, -24.4], 0.8),
    ([-13.0, -18.6], 1.0),
    ([-15.2, -16.9], 0.85),
    ([-11.8, -15.6], 0.9),
    ([17.8, -13.6], 1.1),
    ([20.8, -8.4], 1.0),
    ([-19.5, -6.5], 1.2),
    ([-12.2, -6.4], 0.9),
    ([21.3, 4.0], 1.15),
    ([17.5, 11.0], 1.1),
    ([14.0, 15.5], 1.25),
    ([9.2, 17.6], 0.95),
    ([-15.5, 11.5], 1.1),
    ([-4.0, 19.0], 1.0),
    ([-7.4, 21.0], 0.9),
];
pub const STONES: [(V2, f32); 8] = [
    ([2.6, -16.2], 0.9),
    ([16.6, -10.6], 0.8),
    ([7.8, 1.2], 1.0),
    ([-2.4, 13.4], 0.9),
    ([-10.2, 5.4], 0.8),
    ([-8.4, -10.6], 1.2),
    ([8.6, 11.4], 0.7),
    ([-17.0, 17.0], 1.2),
];
/// What is left of a house by the top: walls along the axes, their middle and
/// half their sides. Nobody gets over them.
pub const WALLS: [(V2, V2); 3] = [
    ([0.0, 4.6], [3.6, 0.35]),
    ([-3.4, 2.6], [0.35, 2.0]),
    ([4.2, -3.0], [0.35, 1.6]),
];
pub const WALL_HIGH: f32 = 2.2;
/// A tree's trunk, for one of size 1.
pub const TRUNK: f32 = 0.32;
/// The bowl the beacon burns in.
pub const BOWL: f32 = 0.7;

/// How far out from the middle the shore is towards `p`: capes and coves.
pub fn shore(p: V2) -> f32 {
    let r = sqrt(p[0] * p[0] + p[1] * p[1]).max(1.0e-3);
    let (x, z) = (p[0] / r, p[1] / r);
    // Three waves round it and five and two, without asking for the angle.
    let (two, three) = (2.0 * x * z, x * (4.0 * x * x - 3.0));
    let five = x * (16.0 * x * x * x * x - 20.0 * x * x + 5.0);
    EDGE + 1.7 * three + 1.2 * two + 0.8 * five
}

/// How far out over the shore `p` is; less than 0 on land.
pub fn out(p: V2) -> f32 {
    sqrt(p[0] * p[0] + p[1] * p[1]) - shore(p)
}

/// How high the ground is every [`STEP`] metres, `ROW` each way, in parts of
/// 4 096 to a metre from [`DEEP`] and up.
static GROUND: &[u8] = include_bytes!("mark.bin");
const ROW: usize = 241;
const STEP: f32 = 0.3;
const DEEP: f32 = -8.0;
const HALF: f32 = 0.5 * STEP * (ROW - 1) as f32;

/// How high the ground is at `p`.
pub fn height(p: V2) -> f32 {
    let along = |v: f32| ((v + HALF) * (1.0 / STEP)).clamp(0.0, ROW as f32 - 1.001);
    let (x, z) = (along(p[0]), along(p[1]));
    let (i, j) = (x as usize, z as usize);
    let (u, v) = (x - i as f32, z - j as f32);
    // Two beside each other, in the nearer row and in the further.
    let pair = |k: usize| {
        let b = GROUND.get(k..).and_then(|b| b.first_chunk::<4>());
        let [a, b, c, d] = *b.unwrap_or(&[0; 4]);
        let from = f32::from(u16::from_le_bytes([a, b]));
        from + (f32::from(u16::from_le_bytes([c, d])) - from) * u
    };
    let k = 2 * (j * ROW + i);
    let (near, far) = (pair(k), pair(k + 2 * ROW));
    DEEP + (near + (far - near) * v) * (1.0 / 4096.0)
}

/// `p`, or where one who would go further out into the sea stays.
pub fn keeps(p: V2) -> V2 {
    let over = out(p) - WADE;
    if over <= 0.0 {
        return p;
    }
    let r = sqrt(p[0] * p[0] + p[1] * p[1]).max(1.0e-3);
    p.map(|v| v * (r - over) / r)
}

/// The hill as the walking body asks for it.
pub struct Hill;

impl Land for Hill {
    fn ground(&self, p: V2) -> Option<f32> {
        Some(height(p))
    }

    fn water(&self, _: V2) -> f32 {
        -100.0
    }

    fn solids(&self, p: V2, reach: f32, each: &mut dyn FnMut(&Solid)) {
        let near = |at: V2, wide: f32| {
            (at[0] - p[0]).abs() < wide + reach && (at[1] - p[1]).abs() < wide + reach
        };
        let mut post = |at: V2, wide: f32| {
            if near(at, wide) {
                each(&Solid::Post(at, wide));
            }
        };
        for (at, size) in TREES {
            post(at, TRUNK * size);
        }
        for (at, wide) in STONES {
            post(at, wide);
        }
        post(TOP, BOWL);
        for (at, half) in WALLS {
            if near(at, half[0].max(half[1])) {
                each(&Solid::Block(Block::new(at, half)));
            }
        }
    }
}

/// Whether one may go straight from `a` to `b`.
pub fn clear(a: V2, b: V2) -> bool {
    walk::clear(&Hill, &Gait::HUMAN, a, b, 0.0)
}

/// Where one turns, to come round the walls and the bowl.
pub static WAYS: Lazy<Ways<10>> = Lazy::new(|| {
    let points = [
        [4.6, 5.6],
        [-4.4, 5.6],
        [-4.4, 0.0],
        [-2.4, 0.0],
        [4.4, 3.4],
        [2.4, 2.6],
        [5.2, -5.2],
        [3.2, -5.2],
        [5.4, -0.6],
        [1.6, -1.6],
    ];
    Ways::new(points, &clear)
});

/// Whether an eye may be at `p`: over the ground and the sea, in no wall and in no stone.
/// Of the trees it may go through the crowns; the page makes those glass.
pub fn open(p: [f32; 3]) -> bool {
    let at = [p[0], p[2]];
    let over = p[1] - height(at).max(SEA);
    if over < 0.25 {
        return false;
    }
    let inside = |(mid, half): &(V2, V2)| {
        (at[0] - mid[0]).abs() < half[0] + 0.15 && (at[1] - mid[1]).abs() < half[1] + 0.15
    };
    if over < WALL_HIGH + 0.15 && WALLS.iter().any(inside) {
        return false;
    }
    let stone = |(mid, wide): &(V2, f32)| {
        let (x, z) = (at[0] - mid[0], at[1] - mid[1]);
        over < 1.1 * wide && x * x + z * z < wide * wide
    };
    !STONES.iter().any(stone)
}
