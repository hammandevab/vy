//! How loud something is, and a file of it: for the tools that listen to a
//! page without a window (`vy-cli sound`). The client has no use for it.

use crate::RATE;

/// How loud a sound is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// All together, gated: LUFS (ITU-R BS.1770-5). `None` when it is
    /// shorter than the 0.4 s that are measured at a time, or nowhere
    /// louder than -70.
    pub whole: Option<f64>,
    /// The loudest 0.4 s, the same way.
    pub most: Option<f64>,
    /// The highest peak, read four times between the samples: dB of the
    /// device's full swing (dBTP). `None` for silence.
    pub peak: Option<f64>,
}

/// Measure `pcm`, left and right in turn, [`RATE`] a second.
pub fn measure(pcm: &[i16]) -> Loudness {
    // The two filters of BS.1770 at 48 000 samples a second (its tables 1
    // and 2): the head's own lift of the treble, and less of the bass.
    const FILTERS: [([f64; 3], [f64; 2]); 2] = [
        (
            [1.53512485958697, -2.69169618940638, 1.19839281085285],
            [-1.69065929318241, 0.73248077421585],
        ),
        ([1.0, -2.0, 1.0], [-1.99004745483398, 0.99007225036621]),
    ];
    // Power in each tenth of a second, both sides together.
    const TENTH: usize = RATE as usize / 10;
    let frames = pcm.len() / 2;
    let mut tenths = vec![0.0f64; frames / TENTH];
    for side in 0..2 {
        let mut state = [[0.0f64; 2]; 2];
        for (i, s) in pcm.iter().skip(side).step_by(2).enumerate() {
            let mut x = f64::from(*s) / 32_768.0;
            for ((b, a), z) in FILTERS.iter().zip(&mut state) {
                let y = b[0] * x + z[0];
                z[0] = b[1] * x - a[0] * y + z[1];
                z[1] = b[2] * x - a[1] * y;
                x = y;
            }
            if let Some(t) = tenths.get_mut(i / TENTH) {
                *t += x * x / TENTH as f64;
            }
        }
    }
    // Blocks of 0.4 s, a tenth apart: those over -70, and then those not
    // 10 under what these are together.
    let lufs = |power: f64| -0.691 + 10.0 * power.log10();
    let blocks: Vec<f64> = tenths
        .windows(4)
        .map(|w| w.iter().sum::<f64>() / 4.0)
        .filter(|p| *p > 0.0 && lufs(*p) > -70.0)
        .collect();
    let mean = |over: f64| {
        let kept: Vec<f64> = blocks.iter().copied().filter(|p| lufs(*p) > over).collect();
        (!kept.is_empty()).then(|| lufs(kept.iter().sum::<f64>() / kept.len() as f64))
    };
    let whole = mean(-70.0).and_then(|all| mean(all - 10.0));
    let most = blocks.iter().copied().reduce(f64::max).map(lufs);
    let peak = peak(pcm);
    Loudness {
        whole,
        most,
        peak: (peak > 0.0).then(|| 20.0 * peak.log10()),
    }
}

/// The highest the wave goes, read at four places for each sample.
fn peak(pcm: &[i16]) -> f64 {
    const HALF: isize = 12;
    let taps: Vec<Vec<f64>> = (1..4)
        .map(|quarter| {
            (1 - HALF..=HALF)
                .map(|k| {
                    let x = std::f64::consts::PI * (k as f64 - f64::from(quarter) / 4.0);
                    let window = (x / HALF as f64 / 2.0).cos();
                    x.sin() / x * window * window
                })
                .collect()
        })
        .collect();
    let most = pcm.iter().map(|s| f64::from(*s).abs()).fold(0.0, f64::max);
    let mut high = most;
    for side in 0..2 {
        let wave: Vec<f64> = pcm
            .iter()
            .skip(side)
            .step_by(2)
            .map(|s| f64::from(*s))
            .collect();
        for w in wave.windows(2 * HALF as usize) {
            // Between two low samples there is no high peak.
            let (a, b) = (w[HALF as usize - 1].abs(), w[HALF as usize].abs());
            if a.max(b) < most / 2.0 {
                continue;
            }
            for t in &taps {
                high = high.max(w.iter().zip(t).map(|(s, t)| s * t).sum::<f64>().abs());
            }
        }
    }
    high / 32_768.0
}

/// `pcm` as a WAV file.
pub fn wav(pcm: &[i16]) -> Vec<u8> {
    let len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + pcm.len() * 2);
    out.extend(b"RIFF");
    out.extend((36 + len).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 4).to_le_bytes());
    out.extend(4u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend(len.to_le_bytes());
    out.extend(pcm.iter().flat_map(|s| s.to_le_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(seconds: f64, hz: f64, phase: f64, db: f64) -> Vec<i16> {
        let level = 32_768.0 * 10f64.powf(db / 20.0);
        (0..(seconds * f64::from(RATE)) as usize)
            .flat_map(|i| {
                let at = std::f64::consts::TAU * hz * i as f64 / f64::from(RATE) + phase;
                [(level * at.sin()).round() as i16; 2]
            })
            .collect()
    }

    /// SPEC-11.3.6: the measure is the one others have. A tone of 1 kHz on
    /// both sides at -23 dB of full swing is -23 LUFS, and what is much
    /// quieter around it counts for nothing (EBU Tech 3341, cases 1 and
    /// 3); a peak between two samples is found.
    #[test]
    fn spec_11_3_6_loudness_is_measured_as_others_do() {
        let at = |pcm: &[i16]| measure(pcm).whole.unwrap();
        assert!((at(&tone(5.0, 1_000.0, 0.0, -23.0)) + 23.0).abs() < 0.1);
        let mut pcm = tone(3.0, 1_000.0, 0.0, -36.0);
        pcm.extend(tone(12.0, 1_000.0, 0.0, -23.0));
        pcm.extend(tone(3.0, 1_000.0, 0.0, -36.0));
        assert!((at(&pcm) + 23.0).abs() < 0.1);
        // A quarter of the rate, 45 degrees on: no sample is higher than
        // 3 dB under the wave's own peak.
        let pcm = tone(1.0, 12_000.0, std::f64::consts::FRAC_PI_4, -6.0);
        assert!((measure(&pcm).peak.unwrap() + 6.0).abs() < 0.3);
        let silent = measure(&[0; 96_000]);
        assert_eq!((silent.whole, silent.peak), (None, None));
    }
}
