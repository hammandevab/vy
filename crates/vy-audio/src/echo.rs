//! The echo of a list (SPEC-M.3.1, SPEC-11.3.15): eight delays that feed
//! each other, one for all voices. It costs the same however many go to
//! it, and nothing when it is silent.

use crate::stage::{Block, BLOCK};

const LINES: usize = 8;
/// Primes, 23 to 56 ms: no two of them ring together.
const LATE: [usize; LINES] = [1123, 1327, 1559, 1801, 2039, 2251, 2467, 2699];
const RING: usize = 4096;
/// What spreads a sound out before the lines.
const SPREAD: [usize; 3] = [149, 263, 421];
/// How a line is heard left and right: no two alike, and as much of one
/// as of the other.
const SIDES: [[f32; LINES]; 2] = [
    [1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, -1.0],
    [1.0, 1.0, -1.0, -1.0, 1.0, -1.0, -1.0, 1.0],
];
/// 1 / √8.
const SHARE: f32 = 0.353_553_4;
/// Under this, of 32 768, it is silent.
const NOTHING: f32 = 0.01;
/// Blocks a sound can be in the lines without being heard.
const LONGEST: u8 = (LATE[LINES - 1] / BLOCK) as u8 + 4;

pub struct Echo {
    ring: Vec<[f32; LINES]>,
    spread: [Vec<f32>; SPREAD.len()],
    at: usize,
    low: [f32; LINES],
    /// How much of a line goes round again, and how much of its treble
    /// goes each time.
    round: [f32; LINES],
    damp: f32,
    /// Blocks until it is silent, unless something more is heard.
    left: u8,
}

/// 2 to the power of `x`, 0 or less: from sums and products alone, the
/// same bits on every machine.
fn exp2(x: f64) -> f64 {
    if x < -60.0 {
        return 0.0;
    }
    let whole = x as i32;
    let rest = (x - f64::from(whole)) * std::f64::consts::LN_2;
    let (mut sum, mut term) = (1.0, 1.0);
    for k in 1..18 {
        term *= rest / f64::from(k);
        sum += term;
    }
    (0..-whole).fold(sum, |v, _| v * 0.5)
}

/// What is left of a line's sound after one turn, when it is to fall
/// 60 dB in `decay` ms.
fn rounds(decay: u16) -> [f32; LINES] {
    if decay == 0 {
        return [0.0; LINES];
    }
    // 10^-3 is 2^-9.966.
    LATE.map(|late| exp2(-9.965_784_284_662_087 * late as f64 / (f64::from(decay) * 48.0)) as f32)
}

impl Echo {
    pub fn new() -> Echo {
        Echo {
            ring: Vec::new(),
            spread: SPREAD.map(|_| Vec::new()),
            at: 0,
            low: [0.0; LINES],
            round: [0.0; LINES],
            damp: 0.0,
            left: 0,
        }
    }

    pub fn is_silent(&self) -> bool {
        self.left == 0
    }

    /// What is in it is gone.
    pub fn silence(&mut self) {
        if self.left > 0 {
            self.ring.fill([0.0; LINES]);
            self.spread.iter_mut().for_each(|s| s.fill(0.0));
            self.low = [0.0; LINES];
            self.left = 0;
        }
    }

    /// The block `send` goes in, and what is heard is added to `out`.
    pub fn mix(&mut self, send: &Block, decay: u16, damp: u16, out: &mut [Block; 2]) {
        let goes_in = decay > 0 && send.iter().any(|s| s.abs() > NOTHING);
        if self.left == 0 && !goes_in {
            return;
        }
        let (round, damp) = (rounds(decay), f32::from(damp) * 0.000_85);
        if self.left == 0 {
            // It begins as it is to be.
            (self.round, self.damp) = (round, damp);
            self.ring.resize(RING, [0.0; LINES]);
            for (s, len) in self.spread.iter_mut().zip(SPREAD) {
                s.resize(len, 0.0);
            }
        }
        for (now, to) in self.round.iter_mut().zip(round) {
            *now += (to - *now) * 0.25;
        }
        self.damp += (damp - self.damp) * 0.25;
        // As loud whatever its length, for a sound that goes on.
        let input = self.round.map(|g| (1.0 - g * g).max(0.0).sqrt() * SHARE);
        let open = f32::from(u8::from(decay > 0));
        let mut most = 0.0f32;
        let [out_left, out_right] = out;
        for n in 0..BLOCK {
            let at = self.at + n;
            let mut x = send[n] * open;
            for spread in &mut self.spread {
                let k = at % spread.len();
                let was = spread[k];
                let into = x + was * 0.6;
                spread[k] = into;
                x = was - into * 0.6;
            }
            let heard: [f32; LINES] =
                std::array::from_fn(|k| self.ring[(at + RING - LATE[k]) % RING][k]);
            let mut sides = [0.0; 2];
            for (side, signs) in sides.iter_mut().zip(&SIDES) {
                for k in 0..LINES {
                    *side += heard[k] * signs[k];
                }
            }
            out_left[n] += sides[0];
            out_right[n] += sides[1];
            let mut v = [0.0; LINES];
            for k in 0..LINES {
                self.low[k] = heard[k] + (self.low[k] - heard[k]) * self.damp;
                v[k] = self.low[k] * self.round[k];
            }
            // Every line to every line, and as much out as in.
            for step in [4, 2, 1] {
                for k in (0..LINES).filter(|k| k & step == 0) {
                    (v[k], v[k + step]) = (v[k] + v[k + step], v[k] - v[k + step]);
                }
            }
            for k in 0..LINES {
                v[k] = v[k] * SHARE + x * input[k];
                most = most.max(v[k].abs());
            }
            self.ring[at % RING] = v;
        }
        self.at += BLOCK;
        // The place in the spreads and the ring only matters by its rest,
        // and never comes to its end: 2^64 frames.
        if goes_in || most > NOTHING {
            self.left = LONGEST;
        } else if self.left == 1 {
            self.silence();
        } else {
            self.left -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is heard of an echo of `decay` ms after a click, in blocks.
    fn after_a_click(decay: u16, damp: u16, blocks: usize) -> Vec<[Block; 2]> {
        let mut echo = Echo::new();
        let mut send = [0.0; BLOCK];
        send[0] = 30_000.0;
        (0..blocks)
            .map(|_| {
                let mut out = [[0.0; BLOCK]; 2];
                echo.mix(&send, decay, damp, &mut out);
                send[0] = 0.0;
                out
            })
            .collect()
    }

    fn energy(blocks: &[[Block; 2]]) -> f64 {
        let all = blocks.iter().flatten().flatten();
        all.map(|v| f64::from(*v) * f64::from(*v)).sum()
    }

    #[test]
    fn powers_of_two_are_what_they_are() {
        for (x, want) in [
            (0.0, 1.0),
            (-1.0, 0.5),
            (-0.5, 0.5f64.sqrt()),
            (-20.0, 9.536_743_164e-7),
        ] {
            assert!((exp2(x) / want - 1.0).abs() < 1e-9, "{x}");
        }
        assert_eq!(exp2(-1e9), 0.0);
    }

    /// SPEC-M.3.1: `decay` is the time in which the echo falls 60 dB, and
    /// with none there is no echo.
    #[test]
    fn spec_m_3_1_an_echo_falls_60_db_in_its_time() {
        for decay in [500u16, 1_500, 4_000] {
            let all = after_a_click(decay, 0, usize::from(decay) / 5 + 40);
            let tenth = usize::from(decay) / 50;
            // From a tenth of its time to six tenths: 30 dB.
            let (early, late) = (
                energy(&all[tenth + 20..2 * tenth + 20]),
                energy(&all[6 * tenth + 20..7 * tenth + 20]),
            );
            let fell = 10.0 * (early / late).log10();
            assert!((28.0..32.0).contains(&fell), "{decay} ms: {fell} dB");
        }
        assert_eq!(energy(&after_a_click(0, 0, 50)), 0.0);
    }

    /// The treble falls faster with `damp`, and the sides are not alike.
    #[test]
    fn an_echo_darkens_and_is_wide() {
        let bright = |b: &[[Block; 2]]| {
            let side: Vec<f64> = b.iter().flat_map(|o| o[0]).map(f64::from).collect();
            let edges: f64 = side.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
            edges / side.iter().map(|v| v * v).sum::<f64>()
        };
        let (open, damped) = (after_a_click(2_000, 0, 200), after_a_click(2_000, 700, 200));
        assert!(bright(&damped[100..]) < bright(&open[100..]) * 0.3);
        let (mut both, mut each) = (0.0, 0.0);
        for o in &open {
            for (l, r) in o[0].iter().zip(&o[1]) {
                both += f64::from(l * r);
                each += f64::from(l * l + r * r) / 2.0;
            }
        }
        assert!((both / each).abs() < 0.2, "{}", both / each);
    }

    /// It ends: silent, and at no cost, some time after its sound has
    /// fallen under what 16 bits can say.
    #[test]
    fn an_echo_ends() {
        let mut echo = Echo::new();
        let mut out = [[0.0; BLOCK]; 2];
        echo.mix(&[1_000.0; BLOCK], 300, 500, &mut out);
        assert!(!echo.is_silent());
        let blocks = (0..1_000)
            .take_while(|_| {
                echo.mix(&[0.0; BLOCK], 300, 500, &mut out);
                !echo.is_silent()
            })
            .count();
        assert!((60..300).contains(&blocks), "{blocks} blocks");
        assert!(echo.ring.iter().flatten().all(|v| *v == 0.0));
    }
}
