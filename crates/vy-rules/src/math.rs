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
///
/// A page has an instruction for it, which rounds as IEEE 754 says and so
/// gives every machine the same bits; elsewhere (tests, tools) it is worked
/// out, to the same ones.
#[inline]
pub fn sqrt(v: f32) -> f32 {
    #[cfg(target_arch = "wasm32")]
    let r = instruction::sqrt(v);
    #[cfg(not(target_arch = "wasm32"))]
    let r = worked_out(v);
    // Which NaN is up to the machine; this one is not.
    if r.is_nan() {
        f32::NAN
    } else {
        r
    }
}

#[cfg(target_arch = "wasm32")]
mod instruction {
    extern "C" {
        // `core` has no name for `f32.sqrt` in stable Rust. The compiler
        // knows this one, and puts the instruction where it is called.
        fn sqrtf(v: f32) -> f32;
    }

    #[inline]
    pub fn sqrt(v: f32) -> f32 {
        // SAFETY: a function of a number, without memory or state.
        unsafe { sqrtf(v) }
    }
}

/// The nearest f32 to the root of `v`, by the four operations.
#[cfg(not(target_arch = "wasm32"))]
fn worked_out(v: f32) -> f32 {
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

/// The furthest from 0 that an angle is told apart from the next at all.
const FURTHEST: f64 = 2_147_483_648.0;

/// Which quarter turn `x` is nearest to, and what is left: at most an
/// eighth.
#[inline(always)]
fn quarter(x: f64) -> (i64, f64) {
    use core::f64::consts::FRAC_PI_2;
    let q = x / FRAC_PI_2;
    let k = (if q < 0.0 { q - 0.5 } else { q + 0.5 }) as i64;
    (k, x - k as f64 * FRAC_PI_2)
}

/// The sine and the cosine of what is no angle one can tell: past
/// [`FURTHEST`] 0 and 1, and NaN for what is no number.
#[cold]
fn no_angle(v: f32) -> (f32, f32) {
    if v.is_finite() {
        (0.0, 1.0)
    } else {
        (f32::NAN, f32::NAN)
    }
}

/// The sine of `r` over `r`, for an `r` of at most an eighth of a turn and
/// `z` its square.
#[inline(always)]
fn sine_over(z: f64) -> f64 {
    1.0 + z
        * (-1.0 / 6.0
            + z * (1.0 / 120.0 + z * (-1.0 / 5_040.0 + z * (1.0 / 362_880.0 - z / 39_916_800.0))))
}

/// The cosine of such an `r`.
#[inline(always)]
fn cosine_of(z: f64) -> f64 {
    1.0 + z
        * (-0.5 + z * (1.0 / 24.0 + z * (-1.0 / 720.0 + z * (1.0 / 40_320.0 - z / 3_628_800.0))))
}

/// The sine and the cosine of `v` radians. For a `v` past a million it
/// loses digits, and past 2^31 it is 0 and 1.
pub fn sin_cos(v: f32) -> (f32, f32) {
    let x = f64::from(v);
    if x.is_nan() || x.abs() > FURTHEST {
        return no_angle(v);
    }
    let (k, r) = quarter(x);
    let z = r * r;
    let s = r * sine_over(z);
    let c = cosine_of(z);
    let (s, c) = match k & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    };
    (s as f32, c as f32)
}

/// The sine of `v` radians: the one of [`sin_cos`] to the bit, for half of
/// what both cost.
pub fn sin(v: f32) -> f32 {
    let x = f64::from(v);
    if x.is_nan() || x.abs() > FURTHEST {
        return no_angle(v).0;
    }
    let (k, r) = quarter(x);
    let z = r * r;
    (match k & 3 {
        0 => r * sine_over(z),
        1 => cosine_of(z),
        2 => -(r * sine_over(z)),
        _ => -cosine_of(z),
    }) as f32
}

/// The cosine of `v` radians, as [`sin`].
pub fn cos(v: f32) -> f32 {
    let x = f64::from(v);
    if x.is_nan() || x.abs() > FURTHEST {
        return no_angle(v).1;
    }
    let (k, r) = quarter(x);
    let z = r * r;
    (match k & 3 {
        0 => cosine_of(z),
        1 => -(r * sine_over(z)),
        2 => -cosine_of(z),
        _ => r * sine_over(z),
    }) as f32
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

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    fn lot(seed: &mut u32) -> u32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed
    }

    /// What tests and tools work out is what a page's instruction gives: the
    /// nearest f32. Here the machine's own stands in for the instruction.
    #[test]
    fn the_two_roots_are_one() {
        let mut seed = 7;
        for _ in 0..2_000_000 {
            let v = f32::from_bits(lot(&mut seed) & 0x7FFF_FFFF);
            let (a, b) = (super::worked_out(v), v.sqrt());
            assert!(
                a.to_bits() == b.to_bits() || v.is_nan(),
                "{v:e}: {a:e} {b:e}"
            );
            assert_eq!(super::sqrt(v).is_nan(), v.is_nan());
        }
        for v in [0.0, -0.0, 1.0, f32::MIN_POSITIVE, 1e-45, f32::MAX] {
            assert_eq!(super::sqrt(v).to_bits(), v.sqrt().to_bits(), "{v:e}");
        }
        for v in [-1.0, f32::NEG_INFINITY, -f32::NAN] {
            assert_eq!(super::sqrt(v).to_bits(), f32::NAN.to_bits());
        }
    }

    /// One alone is the one of both, also where there is no angle.
    #[test]
    fn a_sine_alone_is_the_one_of_both() {
        let mut seed = 11;
        let odd = [
            0.0,
            -0.0,
            f32::NAN,
            f32::INFINITY,
            3e9,
            -3e9,
            2_147_483_648.0,
        ];
        let some = (0..400_000).map(|k| match k % 2 {
            0 => (lot(&mut seed) as f32 / u32::MAX as f32 - 0.5) * 200.0,
            _ => f32::from_bits(lot(&mut seed)),
        });
        for v in odd.into_iter().chain(some) {
            let (s, c) = super::sin_cos(v);
            assert_eq!(super::sin(v).to_bits(), s.to_bits(), "sin {v:e}");
            assert_eq!(super::cos(v).to_bits(), c.to_bits(), "cos {v:e}");
        }
    }
}
/// A number in 0–1 that looks thrown but follows from `a`, `b` and `k`: for
/// sparks that fly and stones that lie the same way in every run (SPEC §2,
/// principle 5).
pub fn chance(a: u32, b: u32, k: u32) -> f32 {
    let mut v =
        a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ k.wrapping_mul(0xC2B2_AE3D);
    v ^= v >> 15;
    v = v.wrapping_mul(0x2C1B_3C6D);
    v ^= v >> 12;
    (v & 0xFFFF) as f32 / 65_535.0
}
