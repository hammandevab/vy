//! Between a sound's samples: the filters the mix reads a sound through
//! when its rate is not the mix's (SPEC-11.3.6).
//!
//! A windowed sinc of 16 taps, tabled for 512 places between two samples
//! in whole numbers. It is what a sound sampled at its rate says it is
//! between its samples; a straight line between them, as the mix went
//! before, folds the sound's treble back over it. For a sound that goes
//! faster than the mix the filter also takes away what the mix cannot
//! hold: a table for each of a few speeds.
//!
//! The tables are worked out once, the first time they are needed, with
//! nothing but `+ - * /` and a square root on `f64`: those give the same
//! bits on every machine, so the mix does too.

use std::sync::OnceLock;

/// Samples of the sound that a sample of the mix is made of: eight up to
/// and with the place it is at, eight after.
pub const TAPS: usize = 16;
/// Those before the sample a place is at or right after.
pub const BEFORE: usize = TAPS / 2 - 1;
/// Places between two samples, as a power of two.
const PHASE_BITS: u32 = 9;
const PHASES: usize = 1 << PHASE_BITS;
/// What the taps of a place add up to.
const ONE_BITS: u32 = 14;
const ONE: i32 = 1 << ONE_BITS;

/// The most samples of a sound for each of the mix (in 1/1000) that a
/// table is for, and the part of the sound's own band it lets through.
const TABLES: [(u64, f64); 6] = [
    (1_060, 0.95),
    (1_300, 0.73),
    (1_600, 0.60),
    (2_000, 0.48),
    (2_800, 0.34),
    (4_000, 0.24),
];

type Table = [[i16; TAPS]; PHASES];

/// The table for a sound that goes `step` samples (times 2^32) for each
/// of the mix.
pub fn table(step: u64) -> &'static Table {
    static MADE: [OnceLock<Box<Table>>; TABLES.len()] = [const { OnceLock::new() }; TABLES.len()];
    let k = TABLES
        .iter()
        .position(|(most, _)| step <= (most << 32) / 1000)
        .unwrap_or(TABLES.len() - 1);
    MADE[k].get_or_init(|| make(TABLES[k].1))
}

/// The sample of the mix at `frac` (of 2^32) after sample
/// `around[BEFORE]`, kept to 16 bits: a filter can swing past what it
/// reads, and one play is never louder than its sound can be.
#[inline(always)]
pub fn at(table: &Table, around: &[i16; TAPS], frac: u32) -> i16 {
    let taps = &table[(frac >> (32 - PHASE_BITS)) as usize];
    let mut sum = 0i32;
    for k in 0..TAPS {
        sum += i32::from(around[k]) * i32::from(taps[k]);
    }
    (sum >> ONE_BITS).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}

/// [`at`] for each of `out`, from place `pos` of `pcm` and `step` further
/// each time (times 2^32), where the whole filter is within the sound.
pub fn run(table: &Table, pcm: &[i16], pos: u64, step: u64, out: &mut [i16]) {
    let mut pos = pos - ((BEFORE as u64) << 32);
    for o in out {
        let from = (pos >> 32) as usize;
        if let Some(around) = pcm.get(from..).and_then(|w| w.first_chunk::<TAPS>()) {
            *o = at(table, around, pos as u32);
        }
        pos += step;
    }
}

/// The table that lets `cut` of the sound's band through, under a Kaiser
/// window.
fn make(cut: f64) -> Box<Table> {
    const BETA: f64 = 7.0;
    const PI: f64 = std::f64::consts::PI;
    let half = (TAPS / 2) as f64;
    let whole = bessel(BETA);
    let mut table = Box::new([[0i16; TAPS]; PHASES]);
    for (p, row) in table.iter_mut().enumerate() {
        let frac = p as f64 / PHASES as f64;
        let mut taps = [0.0f64; TAPS];
        for (k, tap) in taps.iter_mut().enumerate() {
            let x = k as f64 - BEFORE as f64 - frac;
            let edge = 1.0 - (x / half) * (x / half);
            if edge > 0.0 {
                let sinc = if x == 0.0 {
                    cut
                } else {
                    sine(PI * x * cut) / (PI * x)
                };
                *tap = sinc * bessel(BETA * edge.sqrt()) / whole;
            }
        }
        // To whole numbers that add up to exactly one, so that a level
        // is the same level at every place: what rounding left over goes
        // to the tap nearest the place.
        let sum: f64 = taps.iter().sum();
        let mut left = ONE;
        for (t, q) in taps.iter().zip(row.iter_mut()) {
            *q = (t / sum * f64::from(ONE)).round() as i16;
            left -= i32::from(*q);
        }
        let nearest = if frac < 0.5 { BEFORE } else { BEFORE + 1 };
        row[nearest] += left as i16;
    }
    table
}

/// The sine of `x`, by its series: `f64::sin` is the system's own and not
/// the same bits everywhere.
fn sine(x: f64) -> f64 {
    const TURN: f64 = 2.0 * std::f64::consts::PI;
    let x = x - (x / TURN).round() * TURN;
    let (mut term, mut sum) = (x, x);
    for k in 1..16 {
        let n = f64::from(2 * k);
        term *= -x * x / (n * (n + 1.0));
        sum += term;
    }
    sum
}

/// The Bessel function I0, by its series: the Kaiser window's own.
fn bessel(x: f64) -> f64 {
    let (mut term, mut sum) = (1.0, 1.0);
    for k in 1..32 {
        let part = x / 2.0 / f64::from(k);
        term *= part * part;
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-11.3.6: at every place of every table the taps add up to one,
    /// and no sum of taps leaves 32 bits.
    #[test]
    fn spec_11_3_6_the_filters_keep_a_level() {
        for (most, _) in TABLES {
            let t = table((most << 32) / 1000);
            for row in t.iter() {
                assert_eq!(row.iter().map(|v| i32::from(*v)).sum::<i32>(), ONE);
                let swing: i64 = row.iter().map(|v| i64::from(*v).abs()).sum();
                assert!(swing * 32_768 < i64::from(i32::MAX));
            }
        }
    }

    /// SPEC-11.3.6: the tables are the same bits on every machine: this
    /// is what they are.
    #[test]
    fn spec_11_3_6_the_filters_are_the_same_everywhere() {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for (most, _) in TABLES {
            for v in table((most << 32) / 1000).iter().flatten() {
                for b in v.to_le_bytes() {
                    h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
        assert_eq!(h, 0x428d_d2f5_641d_c039, "{h:#018x}");
    }
}
