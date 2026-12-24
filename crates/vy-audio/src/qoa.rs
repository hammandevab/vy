//! Sounds as the stage reads them: samples in memory (`snd_sample`) or a
//! QOA file of the package (`snd_open`), decoded a slice at a time as it
//! is heard. [`Band`] is what a voice reads from: the few samples around
//! its place, with loops already joined, so that the filter that changes
//! the rate never knows of them.

use crate::kernel;
use std::sync::Arc;
use vy_abi::scene::{
    qoa_frame_bytes, Shape, QOA_FILE_HEAD, QOA_FRAME, QOA_FRAME_HEAD, QOA_SLICE, QOA_STATE,
};

const SLICE: usize = QOA_SLICE as usize;

/// What a voice plays.
#[derive(Clone)]
pub struct Sound {
    /// Samples a second.
    pub rate: u32,
    /// Samples of each channel.
    pub samples: u32,
    /// 1 or 2.
    pub channels: u8,
    from: From,
}

#[derive(Clone)]
enum From {
    Memory(Arc<[i16]>),
    File(Arc<[u8]>),
}

impl Sound {
    /// The samples of a `snd_sample`.
    pub fn memory(rate: u32, pcm: Arc<[i16]>) -> Sound {
        Sound {
            rate,
            samples: pcm.len() as u32,
            channels: 1,
            from: From::Memory(pcm),
        }
    }

    /// A file of a package, when it has the form (SPEC-M.2.3).
    pub fn file(bytes: Arc<[u8]>) -> Option<Sound> {
        let shape = Shape::read(&bytes)?;
        Some(Sound {
            rate: shape.rate,
            samples: shape.samples,
            channels: shape.channels,
            from: From::File(bytes),
        })
    }
}

/// The dequantized residuals of the format, by scale factor and residual.
const DEQUANT: [[i32; 8]; 16] = dequant();

const fn dequant() -> [[i32; 8]; 16] {
    // round(scale ^ 2.75) of the reference, and its steps in quarters.
    const SCALE: [i32; 16] = [
        1, 7, 21, 45, 84, 138, 211, 304, 421, 562, 731, 928, 1157, 1419, 1715, 2048,
    ];
    const STEP: [i32; 4] = [3, 10, 18, 28];
    let mut out = [[0; 8]; 16];
    let mut s = 0;
    while s < 16 {
        let mut k = 0;
        while k < 4 {
            // Rounded half away from zero.
            let v = (SCALE[s] * STEP[k] + 2) / 4;
            out[s][2 * k] = v;
            out[s][2 * k + 1] = -v;
            k += 1;
        }
        s += 1;
    }
    out
}

/// The predictor of a channel.
#[derive(Clone, Copy, Default)]
struct State {
    last: [i32; 4],
    weights: [i32; 4],
}

impl State {
    fn read(b: &[u8; QOA_STATE]) -> State {
        let at = |k: usize| i32::from(i16::from_be_bytes([b[2 * k], b[2 * k + 1]]));
        State {
            last: std::array::from_fn(at),
            weights: std::array::from_fn(|k| at(4 + k)),
        }
    }

    /// The 20 samples of `slice`.
    fn slice(&mut self, slice: [u8; 8], out: &mut [i16; SLICE]) {
        let mut word = u64::from_be_bytes(slice);
        let scale = &DEQUANT[(word >> 60) as usize];
        word <<= 4;
        let [mut h0, mut h1, mut h2, mut h3] = self.last;
        let [mut w0, mut w1, mut w2, mut w3] = self.weights;
        for o in out {
            let residual = scale[(word >> 61) as usize];
            word <<= 3;
            // The weights wrap as the reference decoder's do: a file made
            // to overflow them is noise, not a stop.
            let predicted = w0
                .wrapping_mul(h0)
                .wrapping_add(w1.wrapping_mul(h1))
                .wrapping_add(w2.wrapping_mul(h2))
                .wrapping_add(w3.wrapping_mul(h3))
                >> 13;
            let sample = predicted.wrapping_add(residual).clamp(-32768, 32767);
            let delta = residual >> 4;
            w0 = w0.wrapping_add((delta ^ (h0 >> 31)).wrapping_sub(h0 >> 31));
            w1 = w1.wrapping_add((delta ^ (h1 >> 31)).wrapping_sub(h1 >> 31));
            w2 = w2.wrapping_add((delta ^ (h2 >> 31)).wrapping_sub(h2 >> 31));
            w3 = w3.wrapping_add((delta ^ (h3 >> 31)).wrapping_sub(h3 >> 31));
            (h0, h1, h2, h3) = (h1, h2, h3, sample);
            *o = sample as i16;
        }
        self.last = [h0, h1, h2, h3];
        self.weights = [w0, w1, w2, w3];
    }
}

/// Where the decoder of a file is: at the start of a slice, which is
/// sample `at` of the sound.
#[derive(Clone, Copy, Default)]
struct Decoder {
    at: u32,
    state: [State; 2],
}

impl Decoder {
    /// The slice it is at, and on to the next. A frame has its state
    /// written at its head.
    fn next(&mut self, file: &[u8], sound: &Sound, out: &mut [[i16; SLICE]; 2]) {
        #[cfg(test)]
        tests::DECODED.with(|n| n.set(n.get() + 1));
        let channels = usize::from(sound.channels);
        let start = QOA_FILE_HEAD
            + (self.at / QOA_FRAME) as usize * qoa_frame_bytes(QOA_FRAME, sound.channels)
            + QOA_FRAME_HEAD;
        let slice = (self.at % QOA_FRAME / QOA_SLICE) as usize;
        for (c, (state, out)) in self.state.iter_mut().zip(out).take(channels).enumerate() {
            if slice == 0 {
                if let Some(b) = file
                    .get(start + c * QOA_STATE..)
                    .and_then(|b| b.first_chunk())
                {
                    *state = State::read(b);
                }
            }
            let at = start + channels * QOA_STATE + (slice * channels + c) * 8;
            if let Some(b) = file.get(at..).and_then(|b| b.first_chunk()) {
                state.slice(*b, out);
            }
        }
        self.at += QOA_SLICE;
    }
}

/// The samples of a voice around its place.
pub struct Band {
    /// Each channel's, joined: the place is at `at`, with those the
    /// filter reads before it.
    of: [Vec<i16>; 2],
    at: usize,
    /// The sample of the sound that comes after the last here.
    next: u32,
    decoder: Decoder,
    /// The decoder as it was at the slice a loop begins in.
    mark: Option<Decoder>,
    valid: bool,
}

/// The loop of a voice: its first sample and the one after its last, 0
/// for none.
pub type Loop = (u32, u32);

impl Band {
    pub fn new() -> Band {
        Band {
            of: [Vec::new(), Vec::new()],
            at: 0,
            next: 0,
            decoder: Decoder::default(),
            mark: None,
            valid: false,
        }
    }

    /// What is here is no longer the voice's: it reads anew from its
    /// place next time.
    pub fn leave(&mut self) {
        self.valid = false;
    }

    /// Whether reading from sample `place` goes through more than a few
    /// slices first.
    pub fn is_far(&self, sound: &Sound, place: u32) -> bool {
        let from = place.saturating_sub(kernel::BEFORE as u32);
        !self.valid && matches!(sound.from, From::File(_)) && from % QOA_FRAME >= 8 * QOA_SLICE
    }

    /// Whether the way back to the start of the loop `turn` goes through
    /// more than a few slices, with no [mark](Band::learn) there.
    pub fn is_unlearned(&self, sound: &Sound, turn: Loop) -> bool {
        let slice = turn.0 - turn.0 % QOA_SLICE;
        turn.1 != 0
            && matches!(sound.from, From::File(_))
            && slice % QOA_FRAME >= 8 * QOA_SLICE
            && self.mark.is_none_or(|m| m.at != slice)
    }

    /// Go to the start of the loop `turn` and mark it, before the voice
    /// comes to where it goes round.
    pub fn learn(&mut self, sound: &Sound, turn: Loop) {
        if let From::File(file) = &sound.from {
            let here = self.decoder;
            self.go_to(file, sound, turn.0 - turn.0 % QOA_SLICE);
            self.mark = Some(self.decoder);
            self.decoder = here;
        }
    }

    /// Have at least `ahead` samples from the place on, which is sample
    /// `place` of the sound when nothing is here.
    pub fn fill(&mut self, sound: &Sound, turn: Loop, place: u32, ahead: usize) {
        const BEFORE: usize = kernel::BEFORE;
        if !self.valid {
            // Before a sound's first sample there is silence.
            let from = place.saturating_sub(BEFORE as u32);
            let silence = BEFORE - (place - from) as usize;
            for of in &mut self.of {
                of.clear();
                of.resize(silence, 0);
            }
            (self.at, self.next, self.valid) = (BEFORE, from, true);
        } else if self.at > BEFORE {
            let gone = self.at - BEFORE;
            for of in &mut self.of[..usize::from(sound.channels)] {
                let gone = gone.min(of.len());
                of.copy_within(gone.., 0);
                of.truncate(of.len() - gone);
            }
            self.at = BEFORE;
        }
        let want = self.at + ahead;
        while self.of[0].len() < want {
            if turn.1 != 0 && self.next == turn.1 {
                self.next = turn.0;
            }
            if self.next >= sound.samples {
                for of in &mut self.of[..usize::from(sound.channels)] {
                    of.resize(want, 0);
                }
                return;
            }
            let end = if turn.1 > self.next {
                turn.1
            } else {
                sound.samples
            };
            let most = (end - self.next) as usize;
            match &sound.from {
                From::Memory(pcm) => {
                    let n = most.min(want - self.of[0].len());
                    let from = self.next as usize;
                    self.of[0].extend_from_slice(&pcm[from..from + n]);
                    self.next += n as u32;
                }
                From::File(file) => {
                    let slice = self.next - self.next % QOA_SLICE;
                    let marks = turn.1 != 0 && slice == turn.0 - turn.0 % QOA_SLICE;
                    self.go_to(file, sound, slice);
                    if marks {
                        self.mark = Some(self.decoder);
                    }
                    let mut out = [[0; SLICE]; 2];
                    self.decoder.next(file, sound, &mut out);
                    let skip = (self.next - slice) as usize;
                    let n = most.min(SLICE - skip);
                    for (of, out) in self.of.iter_mut().zip(&out).take(sound.channels.into()) {
                        of.extend_from_slice(&out[skip..skip + n]);
                    }
                    self.next += n as u32;
                }
            }
        }
    }

    /// The decoder at the slice that starts at sample `slice`: where it
    /// is, at the loop's mark, or from the head of the slice's frame.
    fn go_to(&mut self, file: &[u8], sound: &Sound, slice: u32) {
        if self.decoder.at == slice && !slice.is_multiple_of(QOA_FRAME) {
            return;
        }
        if let Some(mark) = self.mark.filter(|m| m.at == slice) {
            self.decoder = mark;
            return;
        }
        self.decoder.at = slice - slice % QOA_FRAME;
        let mut unheard = [[0; SLICE]; 2];
        while self.decoder.at < slice {
            self.decoder.next(file, sound, &mut unheard);
        }
    }

    /// `out.len()` samples of channel `channel` from the place, `frac` (of
    /// 2^32) past it, `step` further each time. [`Band::fill`] has seen to
    /// it that they are here.
    pub fn read(&self, channel: usize, frac: u32, step: u64, out: &mut [i16]) {
        let of = &self.of[channel][..];
        if step == 1 << 32 && frac == 0 {
            out.copy_from_slice(&of[self.at..self.at + out.len()]);
            return;
        }
        let pos = ((self.at as u64) << 32) | u64::from(frac);
        kernel::run(kernel::table(step), of, pos, step, out);
    }

    /// The place is `samples` further on.
    pub fn go(&mut self, samples: usize) {
        self.at += samples;
    }
}

/// How many samples from the place on `frames` frames read, the filter's
/// own included.
pub fn ahead(frac: u32, step: u64, frames: usize) -> usize {
    ((u64::from(frac) + step * frames as u64) >> 32) as usize + kernel::TAPS - kernel::BEFORE + 1
}

/// Files for tests: the format's encoder, with every scale tried.
#[cfg(test)]
pub mod tests {
    use super::*;

    thread_local! {
        /// Slices decoded, of all channels at once.
        pub static DECODED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// SPEC-M.2.3: the sums and the weights go round in 32 bits, also
    /// those only a made-up file reaches.
    #[test]
    fn spec_m_2_3_the_sums_go_round_in_32_bits() {
        let mut state = State {
            last: [-32_768; 4],
            weights: [2_000_000_000, 2_000_000_000, -7, i32::MIN],
        };
        let wrap = |v: i64| i64::from(v as i32);
        let mut x = 5u64;
        for _ in 0..200 {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let (mut last, mut weights) = (state.last.map(i64::from), state.weights.map(i64::from));
            let mut got = [0; SLICE];
            state.slice(x.to_be_bytes(), &mut got);
            for (k, got) in got.into_iter().enumerate() {
                let q = (x >> (57 - 3 * k)) & 7;
                let residual = i64::from(DEQUANT[(x >> 60) as usize][q as usize]);
                let sum = (0..4).map(|i| wrap(last[i] * weights[i])).sum::<i64>();
                let want = (wrap(sum) >> 13) + residual;
                let want = want.clamp(-32_768, 32_767);
                assert_eq!(i64::from(got), want);
                for i in 0..4 {
                    let delta = residual >> 4;
                    weights[i] = wrap(weights[i] + if last[i] < 0 { -delta } else { delta });
                }
                last = [last[1], last[2], last[3], want];
            }
        }
    }

    fn weigh(s: &State) -> i32 {
        (0..4)
            .map(|k| s.weights[k].wrapping_mul(s.last[k]))
            .fold(0i32, |a, b| a.wrapping_add(b))
            >> 13
    }

    /// `pcm` (its channels in turn) as a QOA file.
    pub fn encode(pcm: &[i16], channels: usize, rate: u32) -> Vec<u8> {
        let samples = pcm.len() / channels;
        let mut file = b"qoaf".to_vec();
        file.extend((samples as u32).to_be_bytes());
        let mut states = [State {
            last: [0; 4],
            weights: [0, 0, -(1 << 13), 1 << 14],
        }; 2];
        for frame in pcm.chunks(QOA_FRAME as usize * channels) {
            let here = (frame.len() / channels) as u32;
            file.push(channels as u8);
            file.extend(&rate.to_be_bytes()[1..]);
            file.extend((here as u16).to_be_bytes());
            file.extend((qoa_frame_bytes(here, channels as u8) as u16).to_be_bytes());
            for s in &states[..channels] {
                for v in s.last.iter().chain(&s.weights) {
                    file.extend((*v as i16).to_be_bytes());
                }
            }
            for slice in frame.chunks(SLICE * channels) {
                for (c, state) in states.iter_mut().enumerate().take(channels) {
                    let (word, after) = (0..16u64)
                        .map(|scale| {
                            let (mut s, mut word, mut wrong) = (*state, scale, 0i64);
                            for k in 0..SLICE {
                                let want = slice.get(k * channels + c).map_or(0, |v| i32::from(*v));
                                let predicted = weigh(&s);
                                let (q, got, residual) = (0..8)
                                    .map(|q| {
                                        let r = DEQUANT[scale as usize][q];
                                        (q, (predicted + r).clamp(-32768, 32767), r)
                                    })
                                    .min_by_key(|(_, got, _)| (got - want).abs())
                                    .unwrap();
                                wrong += i64::from(got - want).pow(2);
                                word = word << 3 | q as u64;
                                let delta = residual >> 4;
                                for j in 0..4 {
                                    s.weights[j] += if s.last[j] < 0 { -delta } else { delta };
                                }
                                s.last = [s.last[1], s.last[2], s.last[3], got];
                            }
                            (wrong, word, s)
                        })
                        .min_by_key(|(wrong, ..)| *wrong)
                        .map(|(_, word, s)| (word, s))
                        .unwrap();
                    *state = after;
                    file.extend(word.to_be_bytes());
                }
            }
        }
        file
    }

    fn wave(samples: usize, channels: usize) -> Vec<i16> {
        (0..samples * channels)
            .map(|k| {
                let (n, c) = ((k / channels) as f64, (k % channels) as f64);
                ((n * (0.031 + 0.017 * c)).sin() * 9_000.0 + (n * 0.0021).cos() * 7_000.0) as i16
            })
            .collect()
    }

    /// All of `sound` from `from`, `turn` its loop, in reads of `n`.
    fn read(sound: &Sound, turn: Loop, from: u32, n: usize, len: usize) -> [Vec<i16>; 2] {
        let mut band = Band::new();
        let mut out = [Vec::new(), Vec::new()];
        while out[0].len() < len {
            band.fill(sound, turn, from, ahead(0, 1 << 32, n));
            for (c, out) in out.iter_mut().enumerate().take(sound.channels.into()) {
                let mut part = vec![0; n];
                band.read(c, 0, 1 << 32, &mut part);
                out.extend(part);
            }
            band.go(n);
        }
        out.map(|mut o| {
            o.truncate(len);
            o
        })
    }

    /// SPEC-M.2.3: a file is heard as what was written in it, in one
    /// channel and two, over the ends of its frames, and is silent past
    /// its end.
    #[test]
    fn spec_m_2_3_a_file_is_what_was_written() {
        for channels in [1, 2] {
            let pcm = wave(12_000, channels);
            let sound = Sound::file(encode(&pcm, channels, 48_000).into()).unwrap();
            assert_eq!(
                (sound.samples, usize::from(sound.channels), sound.rate),
                (12_000, channels, 48_000)
            );
            let got = read(&sound, (0, 0), 0, 240, 13_000);
            for (c, got) in got.iter().enumerate().take(channels) {
                let square = |v: i32| f64::from(v) * f64::from(v);
                let (mut sound, mut noise) = (0.0, 0.0);
                for (n, got) in got[..12_000].iter().enumerate() {
                    let want = i32::from(pcm[n * channels + c]);
                    sound += square(want);
                    noise += square(i32::from(*got) - want);
                }
                let over = 10.0 * (sound / noise).log10();
                assert!(over > 35.0, "channel {c} of {channels}: {over} dB");
                assert!(got[12_000..].iter().all(|v| *v == 0));
            }
        }
    }

    /// SPEC-M.3.4: from any place, and around any loop, the samples are
    /// the ones the whole file has there, to the bit.
    #[test]
    fn spec_m_3_4_a_place_and_a_loop_are_the_same_samples() {
        for channels in [1, 2] {
            let pcm = wave(11_000, channels);
            let sound = Sound::file(encode(&pcm, channels, 44_100).into()).unwrap();
            let whole = read(&sound, (0, 0), 0, 1_000, 11_000);
            for from in [1, 6, 7, 8, 5_119, 5_120, 5_127, 5_128, 10_999] {
                let got = read(&sound, (0, 0), from, 97, 11_000 - from as usize);
                for c in 0..channels {
                    assert_eq!(got[c], whole[c][from as usize..], "from {from}");
                }
            }
            for turn in [
                (0, 64),
                (100, 164),
                (5_119, 5_200),
                (30, 10_990),
                (5_130, 11_000),
            ] {
                for from in [0, 5_125] {
                    let got = read(&sound, turn, from, 240, 30_000);
                    let mut at = from;
                    for (n, got) in got[0].iter().enumerate() {
                        // A place past the loop goes on to the end.
                        let want = whole[0].get(at as usize).copied().unwrap_or(0);
                        assert_eq!(*got, want, "{turn:?} from {from}: {n}");
                        at += 1;
                        if at == turn.1 {
                            at = turn.0;
                        }
                    }
                }
            }
        }
    }

    /// SPEC-M.2.3: whatever the bytes are, there is a sound and no stop.
    #[test]
    fn spec_m_2_3_any_bytes_are_a_sound() {
        let mut file = encode(&wave(6_000, 2), 2, 48_000);
        let mut x = 1u32;
        for (at, byte) in file.iter_mut().enumerate().skip(16) {
            // The heads of the two frames keep their form.
            let second = QOA_FILE_HEAD + qoa_frame_bytes(QOA_FRAME, 2);
            if !(second..second + QOA_FRAME_HEAD).contains(&at) {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                *byte = (x >> 24) as u8;
            }
        }
        let sound = Sound::file(file.into()).unwrap();
        let got = read(&sound, (5_000, 5_990), 0, 960, 20_000);
        assert!(got[0].iter().any(|v| *v != 0));
    }

    /// The table is the reference decoder's.
    #[test]
    fn the_residuals_are_the_formats() {
        assert_eq!(DEQUANT[0], [1, -1, 3, -3, 5, -5, 7, -7]);
        assert_eq!(DEQUANT[1], [5, -5, 18, -18, 32, -32, 49, -49]);
        assert_eq!(
            DEQUANT[15],
            [1536, -1536, 5120, -5120, 9216, -9216, 14336, -14336]
        );
    }
}
