//! Recorded sound, decoded in the page: QOA of one channel.
//!
//! The client has no decoder for any sound format (SPEC appendix F): a
//! page with recorded sound carries it compressed and decodes it itself,
//! before it hands the samples to [`crate::snd::sample`]. This is the
//! decoder for "Quite OK Audio" (qoaformat.org, version 1.0): about 3.2
//! bits a sample at any rate, and decoded in a few dozen instructions a
//! sample. `tools/ljud/qoa.py` in Vy's repository writes such files from
//! WAV.
//!
//! A long sound is decoded a little in each frame ([`Qoa::frame`], 5 120
//! samples at a time): a frame's budget does not hold a minute of music
//! at once (SPEC-5.3.3).
//!
//! The format, shortly: `"qoaf"` and the number of samples, then frames.
//! A frame has the state of a predictor of four taps (the four last
//! samples and four weights) and slices of 20 samples: a scale of 16 in
//! four bits and 20 residuals of three bits each. A sample is what the
//! predictor says plus the residual at that scale, and the weights then
//! move a little towards what would have been right.

use alloc::vec::Vec;

/// The samples of a whole frame; the last one of a file may have fewer.
pub const FRAME: usize = 5120;

/// The samples of a slice.
const SLICE: usize = 20;

/// The bytes before the first frame, and those of a frame before its
/// slices: its header and the predictor's state.
const FILE_HEAD: usize = 8;
const FRAME_HEAD: usize = 8 + 16;

/// What a residual of three bits is at each scale: the scale is
/// `round((s + 1) ^ 2.75)`, and the residuals 0.75, 2.5, 4.5 and 7 times
/// it and their negatives, each rounded away from zero.
const DEQUANT: [[i32; 8]; 16] = [
    [1, -1, 3, -3, 5, -5, 7, -7],
    [5, -5, 18, -18, 32, -32, 49, -49],
    [16, -16, 53, -53, 95, -95, 147, -147],
    [34, -34, 113, -113, 203, -203, 315, -315],
    [63, -63, 210, -210, 378, -378, 588, -588],
    [104, -104, 345, -345, 621, -621, 966, -966],
    [158, -158, 528, -528, 950, -950, 1477, -1477],
    [228, -228, 760, -760, 1368, -1368, 2128, -2128],
    [316, -316, 1053, -1053, 1895, -1895, 2947, -2947],
    [422, -422, 1405, -1405, 2529, -2529, 3934, -3934],
    [548, -548, 1828, -1828, 3290, -3290, 5117, -5117],
    [696, -696, 2320, -2320, 4176, -4176, 6496, -6496],
    [868, -868, 2893, -2893, 5207, -5207, 8099, -8099],
    [1064, -1064, 3548, -3548, 6386, -6386, 9933, -9933],
    [1286, -1286, 4288, -4288, 7718, -7718, 12005, -12005],
    [1536, -1536, 5120, -5120, 9216, -9216, 14336, -14336],
];

/// A QOA file of one channel, decoded a frame at a time.
#[derive(Clone, Debug)]
pub struct Qoa<'a> {
    data: &'a [u8],
    at: usize,
    samples: u32,
    left: u32,
    rate: u32,
}

impl<'a> Qoa<'a> {
    /// The file in `data`, or `None` when it is not a QOA file of one
    /// channel that says how long it is.
    pub fn open(data: &'a [u8]) -> Option<Qoa<'a>> {
        if data.len() < FILE_HEAD + FRAME_HEAD || &data[..4] != b"qoaf" {
            return None;
        }
        let samples = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        let rate = u32::from_be_bytes([0, data[9], data[10], data[11]]);
        if samples == 0 || data[8] != 1 || rate == 0 {
            return None;
        }
        Some(Qoa {
            data,
            at: FILE_HEAD,
            samples,
            left: samples,
            rate,
        })
    }

    /// The samples a second.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// The samples of the whole file, as it says.
    pub fn samples(&self) -> u32 {
        self.samples
    }

    /// The samples not yet decoded.
    pub fn left(&self) -> u32 {
        self.left
    }

    /// Decode the next frame onto the end of `out`. False when there was
    /// none to decode: the file is done, or it ends before it said it
    /// would or is otherwise not what it says, and then nothing more
    /// comes of it.
    pub fn frame(&mut self, out: &mut Vec<i16>) -> bool {
        if self.left == 0 {
            return false;
        }
        let Some(head) = self.data.get(self.at..self.at + FRAME_HEAD) else {
            self.left = 0;
            return false;
        };
        let count = usize::from(u16::from_be_bytes([head[4], head[5]]));
        let slices = count.div_ceil(SLICE);
        let end = self.at + FRAME_HEAD + slices * 8;
        // One channel at the file's rate, no more samples than a frame
        // has or the file has left, and every slice there.
        if head[0] != 1
            || u32::from_be_bytes([0, head[1], head[2], head[3]]) != self.rate
            || count == 0
            || count > FRAME
            || count as u32 > self.left
            || end > self.data.len()
        {
            self.left = 0;
            return false;
        }
        let state = |k: usize| i32::from(i16::from_be_bytes([head[8 + 2 * k], head[9 + 2 * k]]));
        let (mut h0, mut h1, mut h2, mut h3) = (state(0), state(1), state(2), state(3));
        let (mut w0, mut w1, mut w2, mut w3) = (state(4), state(5), state(6), state(7));
        out.reserve(count);
        let mut todo = count;
        for slice in self.data[self.at + FRAME_HEAD..end].chunks_exact(8) {
            let mut word = u64::from_be_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]);
            let scale = &DEQUANT[(word >> 60) as usize];
            word <<= 4;
            // A slice at a time into a place of its own: the loop is
            // what a second of sound costs, and it is kept to sums.
            let n = todo.min(SLICE);
            let mut samples = [0i16; SLICE];
            for s in &mut samples[..n] {
                let residual = scale[(word >> 61) as usize];
                word <<= 3;
                // The weights wrap as the reference decoder's do: a file
                // made to overflow them is noise, not a stop.
                let predicted = w0
                    .wrapping_mul(h0)
                    .wrapping_add(w1.wrapping_mul(h1))
                    .wrapping_add(w2.wrapping_mul(h2))
                    .wrapping_add(w3.wrapping_mul(h3))
                    >> 13;
                let sample = predicted.wrapping_add(residual).clamp(-32768, 32767);
                // Each weight a step towards the residual, by the sign
                // of its sample.
                let delta = residual >> 4;
                w0 = w0.wrapping_add((delta ^ (h0 >> 31)).wrapping_sub(h0 >> 31));
                w1 = w1.wrapping_add((delta ^ (h1 >> 31)).wrapping_sub(h1 >> 31));
                w2 = w2.wrapping_add((delta ^ (h2 >> 31)).wrapping_sub(h2 >> 31));
                w3 = w3.wrapping_add((delta ^ (h3 >> 31)).wrapping_sub(h3 >> 31));
                (h0, h1, h2, h3) = (h1, h2, h3, sample);
                *s = sample as i16;
            }
            out.extend_from_slice(&samples[..n]);
            todo -= n;
        }
        self.at = end;
        self.left -= count as u32;
        true
    }
}

/// All of a QOA file of one channel at once, and its rate: for short
/// sounds. `None` when `data` is not such a file, whole.
pub fn decode(data: &[u8]) -> Option<(Vec<i16>, u32)> {
    let mut q = Qoa::open(data)?;
    let mut out = Vec::with_capacity(q.samples() as usize);
    while q.frame(&mut out) {}
    (out.len() == q.samples() as usize).then_some((out, q.rate()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// The encoder of the format, as `tools/ljud/qoa.py` has it but with
    /// the scale of each slice tried in turn: enough to try the decoder
    /// against.
    fn encode(pcm: &[i16], rate: u32) -> Vec<u8> {
        let mut out = Vec::from(*b"qoaf");
        out.extend((pcm.len() as u32).to_be_bytes());
        let (mut h, mut w) = ([0i32; 4], [0, 0, -(1 << 13), 1 << 14]);
        for frame in pcm.chunks(FRAME) {
            let size = FRAME_HEAD + frame.len().div_ceil(SLICE) * 8;
            out.push(1);
            out.extend(&rate.to_be_bytes()[1..]);
            out.extend((frame.len() as u16).to_be_bytes());
            out.extend((size as u16).to_be_bytes());
            for v in h.iter_mut().chain(w.iter_mut()) {
                *v = i32::from(*v as i16);
                out.extend((*v as i16).to_be_bytes());
            }
            for slice in frame.chunks(SLICE) {
                let mut best: Option<(i64, u64, [i32; 4], [i32; 4])> = None;
                for (s, scale) in DEQUANT.iter().enumerate() {
                    let (mut h, mut w) = (h, w);
                    let (mut word, mut error) = (s as u64, 0i64);
                    for k in 0..SLICE {
                        let Some(&sample) = slice.get(k) else {
                            word <<= 3;
                            continue;
                        };
                        let predicted = (0..4).map(|i| w[i] * h[i]).sum::<i32>() >> 13;
                        let want = i32::from(sample) - predicted;
                        let (q, rebuilt) = (0..8)
                            .map(|q| (q, (predicted + scale[q]).clamp(-32768, 32767)))
                            .min_by_key(|(q, _)| (want - scale[*q]).abs())
                            .unwrap();
                        error += i64::from(i32::from(sample) - rebuilt).pow(2);
                        let delta = scale[q] >> 4;
                        for i in 0..4 {
                            w[i] += if h[i] < 0 { -delta } else { delta };
                        }
                        h = [h[1], h[2], h[3], rebuilt];
                        word = (word << 3) | q as u64;
                    }
                    if best.is_none_or(|b| error < b.0) {
                        best = Some((error, word, h, w));
                    }
                }
                let (_, word, nh, nw) = best.unwrap();
                (h, w) = (nh, nw);
                out.extend(word.to_be_bytes());
            }
        }
        out
    }

    /// A tone that rises and a little noise, `n` samples of it.
    fn sound(n: usize) -> Vec<i16> {
        let mut seed = 12345u32;
        (0..n)
            .map(|k| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let t = k as f32 / 32_000.0;
                let tone = std::f32::consts::TAU * (220.0 + 400.0 * t) * t;
                let noise = (seed >> 16) as f32 / 65_536.0 - 0.5;
                ((tone.sin() * 0.5 + noise * 0.02) * 32_767.0) as i16
            })
            .collect()
    }

    #[test]
    fn the_table_is_the_formula() {
        for (s, row) in DEQUANT.iter().enumerate() {
            let scale = f64::from(s as u32 + 1).powf(2.75).round();
            for (q, step) in [0.75, 2.5, 4.5, 7.0].into_iter().enumerate() {
                let v = (scale * step + 0.5).floor() as i32;
                assert_eq!((row[2 * q], row[2 * q + 1]), (v, -v), "scale {s}");
            }
        }
    }

    #[test]
    fn what_was_encoded_is_heard_again() {
        // Two whole frames and one that is neither whole nor a number of
        // whole slices.
        let pcm = sound(2 * FRAME + 1234);
        let file = encode(&pcm, 32_000);
        assert_eq!(file.len(), 8 + 3 * 24 + (2 * 256 + 62) * 8);
        let (back, rate) = decode(&file).unwrap();
        assert_eq!((back.len(), rate), (pcm.len(), 32_000));
        let noise: f64 = pcm
            .iter()
            .zip(&back)
            .map(|(a, b)| f64::from(i32::from(*a) - i32::from(*b)).powi(2))
            .sum();
        let signal: f64 = pcm.iter().map(|a| f64::from(*a).powi(2)).sum();
        // Better than 30 dB: what is heard is the sound and not the
        // format.
        assert!(signal / noise > 1000.0, "{}", signal / noise);
    }

    #[test]
    fn a_frame_at_a_time_is_the_same_as_all_at_once() {
        let pcm = sound(3 * FRAME + 7);
        let file = encode(&pcm, 22_050);
        let (whole, _) = decode(&file).unwrap();
        let mut q = Qoa::open(&file).unwrap();
        assert_eq!((q.samples(), q.left(), q.rate()), (15_367, 15_367, 22_050));
        let mut out = vec![];
        for k in 1..=4 {
            assert!(q.frame(&mut out));
            assert_eq!(out.len(), (k * FRAME).min(pcm.len()));
        }
        assert_eq!(q.left(), 0);
        assert!(!q.frame(&mut out));
        assert_eq!(out, whole);
    }

    #[test]
    fn a_file_that_is_not_what_it_says_is_no_sound_and_no_stop() {
        let pcm = sound(FRAME + 100);
        let file = encode(&pcm, 32_000);
        // Not a QOA file, two channels, no samples, no rate, too short.
        assert!(Qoa::open(b"RIFF").is_none());
        assert!(Qoa::open(&file[..31]).is_none());
        for (at, v) in [(0, b'x'), (8, 2), (11, 0)] {
            let mut f = file.clone();
            f[at] = v;
            if at == 11 {
                f[9] = 0;
                f[10] = 0;
            }
            assert!(Qoa::open(&f).is_none(), "byte {at}");
        }
        let mut f = file.clone();
        f[4..8].copy_from_slice(&[0; 4]);
        assert!(Qoa::open(&f).is_none());
        // Cut anywhere: what was whole is decoded, the rest is not, and
        // all of it at once is nothing.
        for cut in [40, 8 + 24 + 256 * 8, file.len() - 1] {
            let mut out = vec![];
            let mut q = Qoa::open(&file[..cut]).unwrap();
            while q.frame(&mut out) {}
            assert!(out.len() < pcm.len() && out.len() % FRAME == 0, "cut {cut}");
            assert!(decode(&file[..cut]).is_none());
        }
        // A second frame of another rate, of two channels, of more
        // samples than a frame has or than the file has left.
        let second = 8 + 24 + 256 * 8;
        for (at, v) in [
            (second, 2u8),
            (second + 3, 1),
            (second + 4, 0x20),
            (second + 5, 101),
        ] {
            let mut f = file.clone();
            f[at] = v;
            assert!(decode(&f).is_none(), "byte {at}");
        }
        // Any bytes at all after a true beginning: decoded or not, never
        // a stop.
        let mut seed = 7u32;
        for _ in 0..200 {
            let mut f = file.clone();
            for b in f.iter_mut().skip(12) {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if seed >> 28 == 0 {
                    *b = (seed >> 8) as u8;
                }
            }
            let _ = decode(&f);
        }
    }
}
