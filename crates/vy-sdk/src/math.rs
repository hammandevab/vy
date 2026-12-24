//! Rounding for `no_std` pages, without `libm`.
//!
//! `core` has no `floor`, `round` or `ceil` (they live in `std`), so a page
//! would otherwise truncate with `as i32` and get blurry 1 px lines at
//! scale 1.5. These are plain casts and comparisons on `f32`; every one is
//! exact for the magnitudes a layout uses (below 2²³, where every `f32`
//! above is already an integer and is returned as is). NaN and infinities
//! come back unchanged.

/// Largest magnitude below which an `f32` can have a fraction.
const INTEGRAL_ABOVE: f32 = 8_388_608.0;

/// `v` with its fraction dropped, towards zero.
fn trunc(v: f32) -> f32 {
    if v.abs() < INTEGRAL_ABOVE {
        (v as i32) as f32
    } else {
        v
    }
}

/// Largest integer not above `v`.
pub fn floor(v: f32) -> f32 {
    let t = trunc(v);
    if t > v {
        t - 1.0
    } else {
        t
    }
}

/// Smallest integer not below `v`.
pub fn ceil(v: f32) -> f32 {
    let t = trunc(v);
    if t < v {
        t + 1.0
    } else {
        t
    }
}

/// Nearest integer, halves away from zero (as `f32::round` in `std`).
pub fn round(v: f32) -> f32 {
    let t = trunc(v);
    let frac = v - t;
    if frac >= 0.5 {
        t + 1.0
    } else if frac <= -0.5 {
        t - 1.0
    } else {
        t
    }
}

/// `v` moved to the nearest physical-pixel boundary, in logical pixels
/// (SPEC-6.3.1): `round(v × scale) / scale`. A 1 px rule drawn at
/// `snap(y, scale)` with height `snap(1.0, scale)` covers whole device
/// pixels at every scale, so it stays crisp at 1.5 as well as at 1 and 2.
/// A scale that is not positive and finite leaves `v` unchanged.
pub fn snap(v: f32, scale: f32) -> f32 {
    if scale > 0.0 && scale.is_finite() {
        round(v * scale) / scale
    } else {
        v
    }
}

// What a page that turns, throws and swings things needs, and `core` does
// not have either. Worked out in f64 with the four operations alone, in a
// fixed order, so that every machine gets the same bits (SPEC §2,
// principle 5), and rounded to f32 at the end: within one step of the
// nearest f32 over the ranges the tests hold them to.

/// The square root of `v`; NaN for a negative one.
pub fn sqrt(v: f32) -> f32 {
    if v == 0.0 || v.is_infinite() && v > 0.0 {
        return v;
    }
    if v.is_nan() || v < 0.0 {
        return f32::NAN;
    }
    let x = f64::from(v);
    // Half the exponent is a guess within 4 %; Newton's step doubles its
    // digits, so four of them reach past an f32's.
    let mut r = f64::from_bits((x.to_bits() >> 1) + (1023u64 << 51));
    for _ in 0..4 {
        r = 0.5 * (r + x / r);
    }
    r as f32
}

/// The sine and the cosine of `v` radians. For a `v` past a million it
/// loses digits, and past 2^31 it is 0 and 1.
pub fn sin_cos(v: f32) -> (f32, f32) {
    use core::f64::consts::FRAC_PI_2;
    let x = f64::from(v);
    if x.is_nan() || x.abs() > 2_147_483_648.0 {
        return if x.is_finite() {
            (0.0, 1.0)
        } else {
            (f32::NAN, f32::NAN)
        };
    }
    // The nearest quarter turn, and what is left: at most an eighth.
    let k = {
        let q = x / FRAC_PI_2;
        (if q < 0.0 { q - 0.5 } else { q + 0.5 }) as i64
    };
    let r = x - k as f64 * FRAC_PI_2;
    let z = r * r;
    let s = r
        * (1.0
            + z * (-1.0 / 6.0
                + z * (1.0 / 120.0
                    + z * (-1.0 / 5_040.0 + z * (1.0 / 362_880.0 - z / 39_916_800.0)))));
    let c = 1.0
        + z * (-0.5
            + z * (1.0 / 24.0 + z * (-1.0 / 720.0 + z * (1.0 / 40_320.0 - z / 3_628_800.0))));
    let (s, c) = match k & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    };
    (s as f32, c as f32)
}

/// The sine of `v` radians.
pub fn sin(v: f32) -> f32 {
    sin_cos(v).0
}

/// The cosine of `v` radians.
pub fn cos(v: f32) -> f32 {
    sin_cos(v).1
}

/// The angle of the point `(x, y)` from the x axis towards the y axis, −π
/// to π; 0 for the origin.
pub fn atan2(y: f32, x: f32) -> f32 {
    use core::f64::consts::{FRAC_PI_2, FRAC_PI_6, PI};
    let (y, x) = (f64::from(y), f64::from(x));
    if y.is_nan() || x.is_nan() {
        return f32::NAN;
    }
    let (ay, ax) = (y.abs(), x.abs());
    let (least, most) = if ay < ax { (ay, ax) } else { (ax, ay) };
    let mut t = if most == 0.0 {
        0.0
    } else if least == most {
        1.0
    } else {
        least / most
    };
    // The angle of a slope of at most 1: past tan 15° turned back 30°
    // first, where the series is short.
    const ROOT_3: f64 = 1.732_050_807_568_877_2;
    let turned = t > 0.267_949_192_431_122_7;
    if turned {
        t = (ROOT_3 * t - 1.0) / (ROOT_3 + t);
    }
    let z = t * t;
    let mut a = t
        * (1.0
            - z * (1.0 / 3.0
                - z * (1.0 / 5.0
                    - z * (1.0 / 7.0 - z * (1.0 / 9.0 - z * (1.0 / 11.0 - z / 13.0))))));
    if turned {
        a += FRAC_PI_6;
    }
    if ay > ax {
        a = FRAC_PI_2 - a;
    }
    if x < 0.0 {
        a = PI - a;
    }
    (if y < 0.0 { -a } else { a }) as f32
}

/// e to the `v`: 0 below what an f32 holds, and infinite above it.
pub fn exp(v: f32) -> f32 {
    let x = f64::from(v);
    if x.is_nan() {
        return f32::NAN;
    }
    if x > 89.0 {
        return f32::INFINITY;
    }
    if x < -104.0 {
        return 0.0;
    }
    // 2^k times e to the rest, at most half a doubling.
    let q = x * core::f64::consts::LOG2_E;
    let k = (if q < 0.0 { q - 0.5 } else { q + 0.5 }) as i64;
    let r = x - k as f64 * core::f64::consts::LN_2;
    let mut sum = 1.0;
    for n in (1..=9).rev() {
        sum = 1.0 + sum * r / f64::from(n);
    }
    (sum * f64::from_bits(((1023 + k) as u64) << 52)) as f32
}

/// The natural logarithm of `v`: minus infinity for 0, NaN below it.
pub fn ln(v: f32) -> f32 {
    if v.is_nan() || v < 0.0 {
        return f32::NAN;
    }
    if v == 0.0 {
        return f32::NEG_INFINITY;
    }
    if v.is_infinite() {
        return v;
    }
    let bits = f64::from(v).to_bits();
    let mut k = ((bits >> 52) & 0x7FF) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | (1023 << 52));
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    // ln m = 2 artanh((m − 1) / (m + 1)).
    let t = (m - 1.0) / (m + 1.0);
    let z = t * t;
    let mut sum = 0.0;
    for n in (0..8).rev() {
        sum = sum * z + 1.0 / f64::from(2 * n + 1);
    }
    (2.0 * t * sum + k as f64 * core::f64::consts::LN_2) as f32
}

/// `v` to the power `p`, for a `v` of 0 or more: `exp(p · ln v)`.
pub fn pow(v: f32, p: f32) -> f32 {
    if p == 0.0 {
        1.0
    } else if v == 0.0 {
        if p > 0.0 {
            0.0
        } else {
            f32::INFINITY
        }
    } else {
        exp(p * ln(v))
    }
}
