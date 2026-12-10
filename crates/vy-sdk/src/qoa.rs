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
/// sounds. `None` when `data` is not such a file, whole. Any bytes may
/// be given it: it asks for no more memory than twice and a half their
/// number.
pub fn decode(data: &[u8]) -> Option<(Vec<i16>, u32)> {
    let mut q = Qoa::open(data)?;
    // Room for what the file says it has, but for no more than its
    // bytes could hold (20 samples in every 8): a file is not believed
    // about its length before it is read, and a few bytes that say a
    // hundred million samples do not ask for the memory of them.
    let could_hold = data.len() / 8 * SLICE;
    let mut out = Vec::with_capacity((q.samples() as usize).min(could_hold));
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

    // ---- granskning 0066 ----
    //
    // The reviewer's tests (docs/reviews/0066-arena-musik.md). The red
    // one, on what `decode` asks of the allocator, is a test binary of
    // its own: `crates/vy-sdk/tests/review_0066_qoa.rs`.

    /// The scales as the format's own text lists them
    /// (`qoa_scalefactor_tab` of the reference `qoa.h`), not worked out
    /// as `DEQUANT` says it is.
    const REVIEW_0066_SCALES: [i32; 16] = [
        1, 7, 21, 45, 84, 138, 211, 304, 421, 562, 731, 928, 1157, 1419, 1715, 2048,
    ];

    /// The decoder as the reference has it, written out plainly: the
    /// state read as eight numbers of 16 bits, the prediction a sum in 32
    /// bits (which wrap, as they do where the reference is run), and each
    /// weight moved by the sign of its sample with a branch. It checks
    /// nothing: it is for files `Qoa` has taken.
    fn review_0066_by_the_book(data: &[u8]) -> Vec<i16> {
        let total = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
        let mut out = Vec::new();
        let mut p = 8;
        while out.len() < total {
            let count = usize::from(u16::from_be_bytes([data[p + 4], data[p + 5]]));
            let word = |at: usize| i32::from(i16::from_be_bytes([data[at], data[at + 1]]));
            let mut history = [0i32; 4];
            let mut weights = [0i32; 4];
            for i in 0..4 {
                history[i] = word(p + 8 + 2 * i);
                weights[i] = word(p + 16 + 2 * i);
            }
            p += 24;
            let mut done = 0;
            while done < count {
                let mut slice = u64::from_be_bytes([
                    data[p],
                    data[p + 1],
                    data[p + 2],
                    data[p + 3],
                    data[p + 4],
                    data[p + 5],
                    data[p + 6],
                    data[p + 7],
                ]);
                p += 8;
                let scale = REVIEW_0066_SCALES[(slice >> 60) as usize];
                slice <<= 4;
                for _ in 0..(count - done).min(20) {
                    let mut sum = 0i32;
                    for i in 0..4 {
                        sum = sum.wrapping_add(weights[i].wrapping_mul(history[i]));
                    }
                    let quantized = (slice >> 61) as usize;
                    slice <<= 3;
                    // 0.75, 2.5, 4.5 and 7 times the scale, in quarters,
                    // rounded away from zero; the odd ones negative.
                    let step = [3, 10, 18, 28][quantized / 2] * scale;
                    let size = (step + 2) / 4;
                    let dequantized = if quantized.is_multiple_of(2) {
                        size
                    } else {
                        -size
                    };
                    let sample = (sum >> 13).wrapping_add(dequantized).clamp(-32768, 32767);
                    let delta = dequantized >> 4;
                    for i in 0..4 {
                        weights[i] =
                            weights[i].wrapping_add(if history[i] < 0 { -delta } else { delta });
                    }
                    history = [history[1], history[2], history[3], sample];
                    out.push(sample as i16);
                    done += 1;
                }
            }
        }
        out
    }

    /// Numbers in a row that are the same every time.
    struct Review0066Dice(u64);

    impl Review0066Dice {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        fn below(&mut self, n: u64) -> u64 {
            (self.next() >> 11) % n
        }
    }

    /// A file that is a QOA file in everything but what it holds:
    /// `counts` samples in each frame, the predictor's state and every
    /// slice any bits at all. `loud`: the state at the ends of its 16
    /// bits, where the sum leaves 32.
    fn review_0066_any_file(dice: &mut Review0066Dice, counts: &[usize], loud: bool) -> Vec<u8> {
        let total: usize = counts.iter().sum();
        let mut f = Vec::from(*b"qoaf");
        f.extend((total as u32).to_be_bytes());
        for &count in counts {
            f.push(1);
            f.extend(&24_000u32.to_be_bytes()[1..]);
            f.extend((count as u16).to_be_bytes());
            f.extend(((24 + count.div_ceil(20) * 8) as u16).to_be_bytes());
            for _ in 0..8 {
                let v = if loud {
                    [i16::MIN, i16::MAX, -32_767, 32_000][dice.below(4) as usize]
                } else {
                    dice.next() as i16
                };
                f.extend(v.to_be_bytes());
            }
            for _ in 0..count.div_ceil(20) {
                f.extend(dice.next().to_be_bytes());
            }
        }
        f
    }

    /// Claim 1, the heart of it: the decoder gives the samples the
    /// reference gives, for what the encoder writes and for any bits at
    /// all in a file of the right shape. That holds the table, the shift
    /// of the prediction, the clamp, the rewrite of the weights' step
    /// without a branch (`(delta ^ sign) - sign`), and what happens when
    /// the sum leaves its 32 bits.
    #[test]
    fn review_0066_the_decoder_is_the_reference_decoder() {
        // What the encoder writes: a sound, and the loudest there is, a
        // square wave from end to end of the 16 bits and noise as loud.
        let mut dice = Review0066Dice(0x0066_0066_0066_0066);
        let square: Vec<i16> = (0..FRAME + 333)
            .map(|k| {
                if (k / 37) % 2 == 0 {
                    i16::MAX
                } else {
                    i16::MIN
                }
            })
            .collect();
        let noise: Vec<i16> = (0..FRAME + 41).map(|_| dice.next() as i16).collect();
        for pcm in [sound(2 * FRAME + 1234), square, noise] {
            let file = encode(&pcm, 24_000);
            let (ours, _) = decode(&file).expect("a file of the encoder's");
            assert_eq!(ours, review_0066_by_the_book(&file));
        }
        // Any bits: 400 files, the last frame of any length, half of them
        // with the state where the sum of the prediction wraps.
        let mut wrapped = 0;
        for round in 0..400 {
            let last = 1 + dice.below(FRAME as u64) as usize;
            let counts = match round % 4 {
                0 => vec![last],
                1 => vec![FRAME, last],
                2 => vec![FRAME, FRAME, last],
                // Short frames that are not the last: the reference
                // takes them too.
                _ => vec![1 + dice.below(60) as usize, last],
            };
            let loud = round % 2 == 1;
            let file = review_0066_any_file(&mut dice, &counts, loud);
            let (ours, rate) = decode(&file).expect("a file of the right shape");
            assert_eq!(rate, 24_000);
            let book = review_0066_by_the_book(&file);
            assert_eq!(ours.len(), counts.iter().sum::<usize>());
            assert!(ours == book, "round {round}");
            // The loud ones do leave 32 bits: with weights and samples
            // at the ends of 16 bits, four products of 2^30 each.
            wrapped += u32::from(loud);
        }
        assert_eq!(wrapped, 200);
        // And one worked by hand, so that the two above are not the same
        // mistake twice: weights (0, 0, -8192, 16384) and samples
        // (0, 0, 100, 200) predict 2 * 200 - 100 = 300; residual 0 at
        // scale 0 is 1, so the sample is 301 and the weights stay (the
        // step is 1 >> 4 = 0); then 2 * 301 - 200 = 402, and residual 7
        // at scale 0 is -7: 395.
        let mut file = Vec::from(*b"qoaf");
        file.extend(2u32.to_be_bytes());
        file.extend([1, 0, 0x5D, 0xC0, 0, 2, 0, 32]);
        for v in [0i16, 0, 100, 200, 0, 0, -8192, 16384] {
            file.extend(v.to_be_bytes());
        }
        // Scale 0, then the residuals 0 and 7.
        file.extend((7u64 << 54).to_be_bytes());
        assert_eq!(decode(&file), Some((vec![301, 395], 24_000)));
        // The same at the largest scale, where the weights do move: the
        // residual 0 is 1536 and its step 96; the samples are (0, 0,
        // 100, 200), none below zero, so every weight goes up by 96.
        // 300 + 1536 = 1836; then (96 * 0 + 96 * 100 - 8096 * 200 +
        // 16480 * 1836) >> 13 = 3497, and 3497 - 1536 = 1961.
        let at = file.len() - 8;
        // Scale 15, then the residuals 0 and 1.
        file[at..].copy_from_slice(&((15u64 << 60) | (1u64 << 54)).to_be_bytes());
        assert_eq!(decode(&file), Some((vec![1836, 1961], 24_000)));
        // A sample below zero takes the step the other way: with (0, 0,
        // -100, -200) the first sample is -300 + 1536 = 1236, and the
        // weights are (96, 96, -8288, 16288): (96 * 0 - 96 * 100 +
        // 8288 * 200 + 16288 * 1236) >> 13 = 2658, less 1536: 1122.
        for (k, v) in [0i16, 0, -100, -200].into_iter().enumerate() {
            file[16 + 2 * k..18 + 2 * k].copy_from_slice(&v.to_be_bytes());
        }
        assert_eq!(decode(&file), Some((vec![1236, 1122], 24_000)));
    }

    /// Claim 1, the two decoders. Arena's pack holds the Python tool's
    /// decoder against this one over its fifteen parts (in the page's
    /// tests); here are two files the tool's encoder wrote, of one
    /// sample and of twenty (a ramp from -16 000 up in steps of 1 600),
    /// with the samples the tool's decoder gave for them. (Eight more
    /// were held the same way for the review, as loud as a sound can
    /// be; they are not kept.)
    #[test]
    fn review_0066_what_the_python_tool_wrote_is_decoded_as_the_tool_decodes_it() {
        let head = [
            0x71, 0x6F, 0x61, 0x66, 0, 0, 0, 0x14, 1, 0, 0x5D, 0xC0, 0, 0x14, 0, 0x20, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0xE0, 0, 0x40, 0,
        ];
        let mut twenty = Vec::from(head);
        twenty.extend([0xFF, 0x98, 0x64, 0x06, 0x9A, 0x25, 0x34, 0x53]);
        let heard = [
            -14336, -12768, -13527, -10259, -9477, -9460, -7635, -3749, -4564, -529, -1689, 2214,
            4137, 3957, 8341, 6864, 9449, 10002, 14807, 14618,
        ];
        assert_eq!(decode(&twenty), Some((Vec::from(heard), 24_000)));
        let mut one = Vec::from(head);
        one[7] = 1;
        one[13] = 1;
        one.extend([0xFE, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(decode(&one), Some((vec![-14336], 24_000)));
        assert_eq!(review_0066_by_the_book(&twenty), heard);
    }

    /// Claim 1, the rest of it: any bytes at all are decoded or not, and
    /// never a stop, a loop without end or more samples than the bytes
    /// can hold. The branch's own trial changes one byte in sixteen
    /// after the twelfth; here every byte is anything, the beginning
    /// too, and the file is cut anywhere.
    #[test]
    fn review_0066_any_bytes_are_decoded_or_not_and_never_more_than_they_hold() {
        let mut dice = Review0066Dice(0x6600_6600_6600_6601);
        let good = encode(&sound(FRAME + 700), 24_000);
        for round in 0..3_000 {
            let mut f = match round % 3 {
                // Any bytes after the four letters.
                0 => {
                    let n = dice.below(600) as usize;
                    let mut f = Vec::from(*b"qoaf");
                    f.extend((0..n).map(|_| dice.next() as u8));
                    f
                }
                // A true file with some bytes of its two headers
                // changed.
                1 => {
                    let mut f = good.clone();
                    for _ in 0..1 + dice.below(4) {
                        let at = dice.below(32) as usize;
                        f[at] = dice.next() as u8;
                    }
                    f
                }
                // A file of the right shape whose first frame says
                // whatever it says.
                _ => {
                    let mut f = review_0066_any_file(&mut dice, &[FRAME, 77], round % 2 == 0);
                    for b in f.iter_mut().take(16).skip(4) {
                        if dice.below(3) == 0 {
                            *b = dice.next() as u8;
                        }
                    }
                    f
                }
            };
            f.truncate(f.len() - dice.below(f.len() as u64 / 4 + 1) as usize);
            let Some(mut q) = Qoa::open(&f) else {
                continue;
            };
            let said = q.samples() as usize;
            let mut out = Vec::new();
            let mut calls = 0;
            loop {
                let before = out.len();
                let more = q.frame(&mut out);
                calls += 1;
                // A frame at a time: no call gives more than a frame.
                assert!(out.len() - before <= FRAME);
                assert_eq!(more, out.len() > before);
                assert_eq!(q.left() as usize, if more { said - out.len() } else { 0 });
                if !more {
                    break;
                }
            }
            // A frame is 24 bytes and a slice of 8 for every 20 samples.
            assert!(calls <= f.len() / 32 + 1);
            assert!(out.len() <= said && out.len() <= (f.len() - 8) / 8 * 20);
            // Done is done.
            assert!(!q.frame(&mut out));
        }
    }
}
