//! Angles as whole numbers, and the directions they give.
//!
//! A turn is 65 536: a yaw is a `u16`, 0 facing +y and a quarter turn
//! (16 384) facing +x; a pitch is an `i16`, positive up, a quarter turn
//! straight up. A direction is a vector of whole units of length
//! [`ONE`], from a table of the sine at every 64th of the angle and a
//! straight line between: the same numbers on every machine.

/// The length of a direction.
pub const ONE: i32 = 1 << 14;

/// A quarter turn.
pub const QUARTER: i32 = 16_384;

/// How far up or down a figure can look: 85 degrees.
pub const PITCH_MAX: i16 = 15_474;

/// `sin(k · 64 / 65 536 · 2π) · ONE` for `k` from 0 to 256: a quarter turn.
const SINE: [u16; 257] = sine_table();

const fn sine_table() -> [u16; 257] {
    // Taylor series in fixed point, good to the last unit: x up to π/2.
    let mut out = [0u16; 257];
    let mut k = 0;
    while k <= 256 {
        // x in units of 2^-40.
        let pi: i128 = 3_454_217_652_358; // π · 2^40
        let x: i128 = pi * k as i128 / 512;
        let one: i128 = 1 << 40;
        let mut term = x;
        let mut sum = x;
        let mut n = 1;
        while n < 12 {
            term = -term * x / one * x / one / ((2 * n) * (2 * n + 1));
            sum += term;
            n += 1;
        }
        let v = (sum * ONE as i128 + one / 2) / one;
        out[k] = v as u16;
        k += 1;
    }
    out
}

/// `sin(a) · ONE`.
pub fn sin(a: u16) -> i32 {
    let a = i32::from(a);
    let (quadrant, rest) = (a / QUARTER, a % QUARTER);
    let at = |r: i32| -> i32 {
        let (k, f) = ((r / 64) as usize, r % 64);
        let lo = i32::from(SINE[k]);
        let hi = i32::from(SINE[(k + 1).min(256)]);
        lo + (hi - lo) * f / 64
    };
    match quadrant {
        0 => at(rest),
        1 => at(QUARTER - rest),
        2 => -at(rest),
        _ => -at(QUARTER - rest),
    }
}

/// `cos(a) · ONE`.
pub fn cos(a: u16) -> i32 {
    sin(a.wrapping_add(QUARTER as u16))
}

/// The direction of a yaw on the floor: `(sin, cos) · ONE`.
pub fn flat(yaw: u16) -> (i32, i32) {
    (sin(yaw), cos(yaw))
}

/// The direction of a yaw and a pitch, `(x, y, z) · ONE` to the unit.
pub fn dir(yaw: u16, pitch: i16) -> (i32, i32, i32) {
    let p = pitch.clamp(-PITCH_MAX, PITCH_MAX);
    let up = sin(p as u16);
    let level = cos(p as u16);
    let (x, y) = flat(yaw);
    (x * level / ONE, y * level / ONE, up)
}

/// `atan(k / 256)` in 65 536ths of a turn, for `k` from 0 to 256: an
/// eighth of a turn. Written out by a script, rounded to the unit.
const ATAN: [u16; 257] = [
    0, 41, 81, 122, 163, 204, 244, 285, 326, 367, 407, 448, 489, 529, 570, 610, 651, 692, 732, 773,
    813, 854, 894, 935, 975, 1015, 1056, 1096, 1136, 1177, 1217, 1257, 1297, 1337, 1377, 1417,
    1457, 1497, 1537, 1577, 1617, 1656, 1696, 1736, 1775, 1815, 1854, 1894, 1933, 1973, 2012, 2051,
    2090, 2129, 2168, 2207, 2246, 2285, 2324, 2363, 2401, 2440, 2478, 2517, 2555, 2594, 2632, 2670,
    2708, 2746, 2784, 2822, 2860, 2897, 2935, 2973, 3010, 3047, 3085, 3122, 3159, 3196, 3233, 3270,
    3307, 3344, 3380, 3417, 3453, 3490, 3526, 3562, 3599, 3635, 3670, 3706, 3742, 3778, 3813, 3849,
    3884, 3920, 3955, 3990, 4025, 4060, 4095, 4129, 4164, 4199, 4233, 4267, 4302, 4336, 4370, 4404,
    4438, 4471, 4505, 4539, 4572, 4605, 4639, 4672, 4705, 4738, 4771, 4803, 4836, 4869, 4901, 4933,
    4966, 4998, 5030, 5062, 5094, 5125, 5157, 5188, 5220, 5251, 5282, 5313, 5344, 5375, 5406, 5437,
    5467, 5498, 5528, 5559, 5589, 5619, 5649, 5679, 5708, 5738, 5768, 5797, 5826, 5856, 5885, 5914,
    5943, 5972, 6000, 6029, 6058, 6086, 6114, 6142, 6171, 6199, 6227, 6254, 6282, 6310, 6337, 6365,
    6392, 6419, 6446, 6473, 6500, 6527, 6554, 6580, 6607, 6633, 6660, 6686, 6712, 6738, 6764, 6790,
    6815, 6841, 6867, 6892, 6917, 6943, 6968, 6993, 7018, 7043, 7068, 7092, 7117, 7141, 7166, 7190,
    7214, 7238, 7262, 7286, 7310, 7334, 7358, 7381, 7405, 7428, 7451, 7475, 7498, 7521, 7544, 7566,
    7589, 7612, 7635, 7657, 7679, 7702, 7724, 7746, 7768, 7790, 7812, 7834, 7856, 7877, 7899, 7920,
    7942, 7963, 7984, 8005, 8026, 8047, 8068, 8089, 8110, 8131, 8151, 8172, 8192,
];

/// The angle from +y towards +x of `(x, y)`, a whole turn round: the
/// table and a straight line between its points.
fn angle(x: i64, y: i64) -> u16 {
    if x == 0 && y == 0 {
        return 0;
    }
    let (ax, ay) = (x.unsigned_abs(), y.unsigned_abs());
    // Far points are brought nearer: the angle is the same, and 2^40
    // fits the sums below.
    let (ax, ay) = {
        let big = ax.max(ay);
        let shift = (64 - big.leading_zeros()).saturating_sub(40);
        (ax >> shift, ay >> shift)
    };
    let (small, big) = if ax <= ay { (ax, ay) } else { (ay, ax) };
    // small / big in 1024ths of a step of the table.
    let pos = small * 256 * 1024 / big;
    let (k, f) = ((pos / 1024) as usize, (pos % 1024) as i32);
    let lo = i32::from(ATAN[k]);
    let hi = i32::from(ATAN[(k + 1).min(256)]);
    let eighth = lo + (hi - lo) * f / 1024;
    // From +y: towards +x is the angle itself up to an eighth, past it
    // a quarter less the angle from +x.
    let a = if ax <= ay { eighth } else { QUARTER - eighth };
    let turned = match (x >= 0, y >= 0) {
        (true, true) => a,
        (true, false) => 2 * QUARTER - a,
        (false, false) => 2 * QUARTER + a,
        (false, true) => 4 * QUARTER - a,
    };
    turned as u16
}

/// The yaw that faces along `(x, y)`, to within a 64th of a degree.
pub fn yaw_of(x: i64, y: i64) -> u16 {
    angle(x, y)
}

/// The pitch that looks from a point `flat` away along the floor and `up`
/// higher, to within a 64th of a degree.
pub fn pitch_of(flat: i64, up: i64) -> i16 {
    let a = angle(up, flat.max(0)) as i16;
    a.clamp(-PITCH_MAX, PITCH_MAX)
}
