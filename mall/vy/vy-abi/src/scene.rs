//! The sound list and sounds out of the package (ABI 1.10, SPEC appendix
//! M): their bytes, read and tried in one place. The runtime that answers
//! the page, the window that does not trust the tab process and the mixer
//! all read them here, so none of them can take what another refuses.

/// The bytes of a list before its voices (SPEC-M.3.1).
pub const HEAD_BYTES: usize = 40;
/// The bytes of a voice.
pub const VOICE_BYTES: usize = 64;
/// The most voices of a list (SPEC-M.3.2).
pub const MAX_VOICES: i32 = 256;
/// The most lists a page gets between two of its frames (SPEC-M.3.2).
pub const MAX_SCENES_PER_FRAME: i32 = 8;
/// The most voices of a list that are heard at once (SPEC-M.3.7).
pub const MAX_HEARD: usize = 64;
/// The fewest samples of a loop.
pub const MIN_LOOP: u32 = 64;
/// The longest echo, in milliseconds.
pub const MAX_DECAY: u16 = 10_000;
/// Strength, muffling, echo and damping are in thousandths of the whole.
pub const WHOLE: u16 = 1_000;
/// The largest magnitude of a place, a direction or a distance.
pub const MOST: f32 = 1_048_576.0;
/// The shortest `near`: 2^-6.
pub const LEAST_NEAR: f32 = 0.015_625;
/// Bit 0 of a voice's flags: it has a place.
pub const PLACED: u8 = 1;
/// The least `r · r` of `r = up × forward` (SPEC-M.3.2): 2^-20.
const LEAST_RIGHT: f32 = 1.0 / 1_048_576.0;

/// The head of a list: the listener and the echo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    /// Where the listener is.
    pub at: [f32; 3],
    /// Where the listener's face is turned.
    pub forward: [f32; 3],
    /// The listener's up.
    pub up: [f32; 3],
    /// Milliseconds until the echo has fallen 60 dB; 0 is no echo.
    pub decay: u16,
    /// How much faster the echo's treble falls, in thousandths.
    pub damp: u16,
}

/// One voice of a list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    /// The page's own number for the voice, never 0.
    pub key: u32,
    /// The sound it plays.
    pub sound: u32,
    /// The voice it waits for; 0 when it begins at once.
    pub after: u32,
    /// The sample of `after`'s sound at which it begins.
    pub at: u32,
    /// Its first sample.
    pub from: u32,
    /// The sample at which it ends; 0 is the end of the sound.
    pub until: u32,
    /// The first sample of the loop.
    pub loop_from: u32,
    /// The sample after the last of the loop; 0 is no loop.
    pub loop_to: u32,
    /// Strength in thousandths.
    pub strength: u16,
    /// Pitch in thousandths of the sound's own.
    pub pitch: u16,
    /// 0 in the open to 1 000 behind a thick wall.
    pub muffle: u16,
    /// How much goes to the echo, in thousandths.
    pub echo: u16,
    /// Who is heard when not all are.
    pub priority: u8,
    /// Whether it has a place ([`PLACED`]).
    pub placed: bool,
    /// The place; without one, the balance and two zeros.
    pub place: [f32; 3],
    /// Whole strength within this distance.
    pub near: f32,
    /// Silent from this distance.
    pub far: f32,
}

/// `up × forward`, which points to the listener's right (SPEC-M.3.6).
pub fn right(up: [f32; 3], forward: [f32; 3]) -> [f32; 3] {
    [
        up[1] * forward[2] - up[2] * forward[1],
        up[2] * forward[0] - up[0] * forward[2],
        up[0] * forward[1] - up[1] * forward[0],
    ]
}

fn within(v: f32, most: f32) -> bool {
    // False for what is not a number.
    v >= -most && v <= most
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_bits(u32_at(b, at))
}

fn three_at(b: &[u8], at: usize) -> [f32; 3] {
    [f32_at(b, at), f32_at(b, at + 4), f32_at(b, at + 8)]
}

fn put(b: &mut [u8], at: usize, bytes: &[u8]) {
    b[at..at + bytes.len()].copy_from_slice(bytes);
}

impl Head {
    /// The head in `b`, when every field has a value it may have
    /// (SPEC-M.3.2).
    pub fn read(b: &[u8; HEAD_BYTES]) -> Option<Head> {
        let head = Head {
            at: three_at(b, 0),
            forward: three_at(b, 12),
            up: three_at(b, 24),
            decay: u16_at(b, 36),
            damp: u16_at(b, 38),
        };
        let r = right(head.up, head.forward);
        let ok = [head.at, head.forward, head.up]
            .iter()
            .flatten()
            .all(|v| within(*v, MOST))
            && r[0] * r[0] + r[1] * r[1] + r[2] * r[2] >= LEAST_RIGHT
            && head.decay <= MAX_DECAY
            && head.damp <= WHOLE;
        ok.then_some(head)
    }

    /// The bytes of it.
    pub fn bytes(&self) -> [u8; HEAD_BYTES] {
        let mut b = [0; HEAD_BYTES];
        for (k, v) in [self.at, self.forward, self.up]
            .iter()
            .flatten()
            .enumerate()
        {
            put(&mut b, k * 4, &v.to_le_bytes());
        }
        put(&mut b, 36, &self.decay.to_le_bytes());
        put(&mut b, 38, &self.damp.to_le_bytes());
        b
    }
}

impl Voice {
    /// The voice in `b`, when every field has a value it may have
    /// (SPEC-M.3.2) whatever its sound is: [`Voice::fits`] tries it
    /// against that.
    pub fn read(b: &[u8; VOICE_BYTES]) -> Option<Voice> {
        let flags = b[41];
        let v = Voice {
            key: u32_at(b, 0),
            sound: u32_at(b, 4),
            after: u32_at(b, 8),
            at: u32_at(b, 12),
            from: u32_at(b, 16),
            until: u32_at(b, 20),
            loop_from: u32_at(b, 24),
            loop_to: u32_at(b, 28),
            strength: u16_at(b, 32),
            pitch: u16_at(b, 34),
            muffle: u16_at(b, 36),
            echo: u16_at(b, 38),
            priority: b[40],
            placed: flags & PLACED != 0,
            place: three_at(b, 44),
            near: f32_at(b, 56),
            far: f32_at(b, 60),
        };
        let place = if v.placed {
            v.place.iter().all(|p| within(*p, MOST))
                && v.near >= LEAST_NEAR
                && v.far > v.near
                && v.far <= MOST
        } else {
            within(v.place[0], 1.0) && [v.place[1], v.place[2], v.near, v.far] == [0.0; 4]
        };
        let ok = v.key != 0
            && v.after != v.key
            && (v.after != 0 || v.at == 0)
            && if v.loop_to == 0 {
                v.loop_from == 0
            } else {
                v.loop_from
                    .checked_add(MIN_LOOP)
                    .is_some_and(|least| least <= v.loop_to)
            }
            && v.strength <= WHOLE
            && (crate::snd::MIN_PITCH..=crate::snd::MAX_PITCH).contains(&i32::from(v.pitch))
            && v.muffle <= WHOLE
            && v.echo <= WHOLE
            && flags & !PLACED == 0
            && u16_at(b, 42) == 0
            && place;
        ok.then_some(v)
    }

    /// Whether it can play a sound of `samples` samples and `channels`
    /// channels (SPEC-M.3.2).
    pub fn fits(&self, samples: u32, channels: u8) -> bool {
        self.from < samples
            && self.until <= samples
            && self.loop_to <= samples
            && !(self.placed && channels != 1)
    }

    /// The bytes of it.
    pub fn bytes(&self) -> [u8; VOICE_BYTES] {
        let mut b = [0; VOICE_BYTES];
        let words = [
            self.key,
            self.sound,
            self.after,
            self.at,
            self.from,
            self.until,
            self.loop_from,
            self.loop_to,
        ];
        for (k, v) in words.iter().enumerate() {
            put(&mut b, k * 4, &v.to_le_bytes());
        }
        let halves = [self.strength, self.pitch, self.muffle, self.echo];
        for (k, v) in halves.iter().enumerate() {
            put(&mut b, 32 + k * 2, &v.to_le_bytes());
        }
        b[40] = self.priority;
        b[41] = u8::from(self.placed) * PLACED;
        let [x, y, z] = self.place;
        for (k, v) in [x, y, z, self.near, self.far].iter().enumerate() {
            put(&mut b, 44 + k * 4, &v.to_le_bytes());
        }
        b
    }
}

/// A list whose every field has a value it may have. What its voices ask
/// of their sounds is not tried here ([`Voice::fits`]).
#[derive(Clone, Copy, Debug)]
pub struct Scene<'a> {
    head: Head,
    voices: &'a [u8],
}

impl<'a> Scene<'a> {
    /// The list in `bytes`, all of them, or none (SPEC-M.3.2).
    pub fn read(bytes: &'a [u8]) -> Option<Scene<'a>> {
        let (head, voices) = bytes.split_first_chunk::<HEAD_BYTES>()?;
        let head = Head::read(head)?;
        if voices.len() % VOICE_BYTES != 0 || voices.len() / VOICE_BYTES > MAX_VOICES as usize {
            return None;
        }
        let mut keys = [0u32; MAX_VOICES as usize];
        for (n, b) in voices.chunks_exact(VOICE_BYTES).enumerate() {
            let v = Voice::read(b.first_chunk()?)?;
            // Gone through whole, without a way out in the middle: at
            // most 32 640 comparisons, several at a time.
            if keys[..n]
                .iter()
                .fold(false, |twice, k| twice | (*k == v.key))
            {
                return None;
            }
            keys[n] = v.key;
        }
        Some(Scene { head, voices })
    }

    /// The listener and the echo.
    pub fn head(&self) -> Head {
        self.head
    }

    /// The voices, in order.
    pub fn voices(&self) -> impl Iterator<Item = Voice> + 'a {
        self.voices
            .chunks_exact(VOICE_BYTES)
            .filter_map(|b| Voice::read(b.first_chunk()?))
    }
}

/// Samples of each channel in a whole frame of a QOA file.
pub const QOA_FRAME: u32 = 5_120;
/// Samples of a channel in a slice.
pub const QOA_SLICE: u32 = 20;
/// Bytes before the first frame.
pub const QOA_FILE_HEAD: usize = 8;
/// Bytes of a frame before the state of its channels.
pub const QOA_FRAME_HEAD: usize = 8;
/// Bytes of a channel's state at the head of a frame.
pub const QOA_STATE: usize = 16;

/// The bytes of a frame of `samples` samples in `channels` channels.
pub fn qoa_frame_bytes(samples: u32, channels: u8) -> usize {
    let c = usize::from(channels);
    QOA_FRAME_HEAD + QOA_STATE * c + 8 * c * samples.div_ceil(QOA_SLICE) as usize
}

/// What a QOA file is, when it has the form of SPEC-M.2.3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    /// Samples of each channel.
    pub samples: u32,
    /// Samples a second.
    pub rate: u32,
    /// 1 or 2.
    pub channels: u8,
}

impl Shape {
    /// The shape of `file`, or none. After this every frame is where the
    /// shape says and no other byte of the file can be wrong.
    pub fn read(file: &[u8]) -> Option<Shape> {
        let (head, frames) = file.split_first_chunk::<QOA_FILE_HEAD>()?;
        let samples = u32::from_be_bytes([head[4], head[5], head[6], head[7]]);
        let first = frames.first_chunk::<4>()?;
        let shape = Shape {
            samples,
            rate: u32::from_be_bytes([0, first[1], first[2], first[3]]),
            channels: first[0],
        };
        let rates = crate::snd::MIN_RATE as u32..=crate::snd::MAX_RATE as u32;
        if &head[..4] != b"qoaf"
            || samples == 0
            || !(1..=2).contains(&shape.channels)
            || !rates.contains(&shape.rate)
        {
            return None;
        }
        let (mut rest, mut left) = (frames, samples);
        while left > 0 {
            let here = left.min(QOA_FRAME);
            let bytes = qoa_frame_bytes(here, shape.channels);
            if rest.len() < bytes {
                return None;
            }
            let (frame, after) = rest.split_at(bytes);
            let says = |at: usize| usize::from(u16::from_be_bytes([frame[at], frame[at + 1]]));
            if frame[..4] != first[..] || says(4) != here as usize || says(6) != bytes {
                return None;
            }
            (rest, left) = (after, left - here);
        }
        rest.is_empty().then_some(shape)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn head() -> Head {
        Head {
            at: [1.0, 2.0, -3.0],
            forward: [0.0, 0.0, 1.0],
            up: [0.0, 1.0, 0.0],
            decay: 1_500,
            damp: 300,
        }
    }

    fn voice(key: u32) -> Voice {
        Voice {
            key,
            sound: 3,
            after: 0,
            at: 0,
            from: 10,
            until: 900,
            loop_from: 100,
            loop_to: 800,
            strength: 1_000,
            pitch: 4_000,
            muffle: 7,
            echo: 8,
            priority: 9,
            placed: true,
            place: [4.0, 5.0, -6.0],
            near: 1.0,
            far: 50.0,
        }
    }

    /// SPEC-M.3.1, SPEC-M.3.6: every field is where the tables say, and
    /// what is written is read back; +x is to the right of who faces +z.
    #[test]
    fn spec_m_3_1_the_fields_are_where_the_tables_say() {
        let b = head().bytes();
        assert_eq!((b.len(), HEAD_BYTES, VOICE_BYTES), (40, 40, 64));
        assert_eq!(b[8..12], (-3.0f32).to_le_bytes());
        assert_eq!(b[20..24], 1.0f32.to_le_bytes());
        assert_eq!(b[28..32], 1.0f32.to_le_bytes());
        assert_eq!(b[36..40], [0xDC, 5, 0x2C, 1]);
        assert_eq!(Head::read(&b), Some(head()));
        assert_eq!(right(head().up, head().forward), [1.0, 0.0, 0.0]);

        let v = Voice {
            after: 11,
            at: 12,
            ..voice(2)
        };
        let b = v.bytes();
        let words: Vec<u32> = (0..8).map(|k| u32_at(&b, k * 4)).collect();
        assert_eq!(words, [2, 3, 11, 12, 10, 900, 100, 800]);
        let halves: Vec<u16> = (0..4).map(|k| u16_at(&b, 32 + k * 2)).collect();
        assert_eq!(halves, [1_000, 4_000, 7, 8]);
        assert_eq!(b[40..44], [9, 1, 0, 0]);
        let floats: Vec<f32> = (0..5).map(|k| f32_at(&b, 44 + k * 4)).collect();
        assert_eq!(floats, [4.0, 5.0, -6.0, 1.0, 50.0]);
        assert_eq!(Voice::read(&b), Some(v));
    }

    /// SPEC-M.3.2: every field at the ends of its values and just past
    /// them, and no number that is not one.
    #[test]
    fn spec_m_3_2_each_field_is_held_to_its_values() {
        type Set = fn(&mut Voice);
        let taken: &[Set] = &[
            |v| v.strength = 0,
            |v| v.pitch = 250,
            |v| (v.muffle, v.echo, v.priority) = (1_000, 1_000, 255),
            |v| (v.loop_from, v.loop_to) = (0, 0),
            |v| (v.loop_from, v.loop_to) = (0, 64),
            |v| v.place = [MOST, -MOST, 0.0],
            |v| (v.near, v.far) = (LEAST_NEAR, MOST),
            |v| (v.after, v.at) = (9, 0),
            |v| (v.placed, v.place, v.near, v.far) = (false, [-1.0, 0.0, 0.0], 0.0, 0.0),
        ];
        for (k, set) in taken.iter().enumerate() {
            let mut v = voice(1);
            set(&mut v);
            assert_eq!(Voice::read(&v.bytes()), Some(v), "{k}");
        }
        let refused: &[Set] = &[
            |v| v.key = 0,
            |v| v.after = v.key,
            |v| v.at = 1,
            |v| v.strength = 1_001,
            |v| v.pitch = 249,
            |v| v.pitch = 4_001,
            |v| v.muffle = 1_001,
            |v| v.echo = 1_001,
            |v| v.loop_to = 0,
            |v| (v.loop_from, v.loop_to) = (100, 163),
            |v| (v.loop_from, v.loop_to) = (u32::MAX, 5),
            |v| v.place[1] = MOST * 1.001,
            |v| v.place[2] = f32::NAN,
            |v| v.place[0] = f32::NEG_INFINITY,
            |v| v.near = LEAST_NEAR / 2.0,
            |v| v.near = f32::NAN,
            |v| v.far = v.near,
            |v| v.far = MOST * 1.001,
            |v| v.far = f32::NAN,
            |v| v.placed = false,
            |v| (v.placed, v.place, v.near, v.far) = (false, [1.001, 0.0, 0.0], 0.0, 0.0),
            |v| (v.placed, v.place, v.near, v.far) = (false, [0.0, 0.1, 0.0], 0.0, 0.0),
        ];
        for (k, set) in refused.iter().enumerate() {
            let mut v = voice(1);
            set(&mut v);
            assert_eq!(Voice::read(&v.bytes()), None, "{k}");
        }
        for (at, byte) in [(41, 3), (42, 1), (43, 1)] {
            let mut b = voice(1).bytes();
            b[at] = byte;
            assert_eq!(Voice::read(&b), None, "byte {at}");
        }

        type SetHead = fn(&mut Head);
        let refused: &[SetHead] = &[
            |h| h.at[0] = f32::NAN,
            |h| h.at[1] = -MOST * 1.001,
            |h| h.forward = [0.0; 3],
            |h| h.forward[2] = f32::INFINITY,
            |h| h.up = h.forward,
            |h| h.up = [0.0, 0.000_9, 0.0],
            |h| h.decay = 10_001,
            |h| h.damp = 1_001,
        ];
        for (k, set) in refused.iter().enumerate() {
            let mut h = head();
            set(&mut h);
            assert_eq!(Head::read(&h.bytes()), None, "{k}");
        }
        let mut h = head();
        (h.up, h.decay, h.damp) = ([0.0, 0.001, 0.0], 0, 1_000);
        assert_eq!(Head::read(&h.bytes()), Some(h));
    }

    /// SPEC-M.3.2: a voice's samples are within its sound, and a sound of
    /// two channels has no place.
    #[test]
    fn spec_m_3_2_a_voice_is_tried_against_its_sound() {
        let v = voice(1);
        assert!(v.fits(900, 1));
        assert!(!v.fits(899, 1), "until");
        assert!(!v.fits(900, 2), "a place");
        let v = Voice { until: 0, ..v };
        assert!(v.fits(800, 1) && !v.fits(799, 1), "the loop");
        let v = Voice {
            loop_from: 0,
            loop_to: 0,
            ..v
        };
        assert!(v.fits(11, 1) && !v.fits(10, 1), "from");
        assert!(Voice { placed: false, ..v }.fits(11, 2));
    }

    /// SPEC-M.3.2: a list is whole voices, at most 256, each key once.
    #[test]
    fn spec_m_3_2_a_list_is_whole_and_no_key_is_there_twice() {
        let list = |keys: &[u32]| {
            let mut b = head().bytes().to_vec();
            for k in keys {
                b.extend(voice(*k).bytes());
            }
            b
        };
        let some = list(&[5, 1, 9]);
        let read = Scene::read(&some).unwrap();
        assert_eq!(read.head(), head());
        let keys: Vec<u32> = read.voices().map(|v| v.key).collect();
        assert_eq!(keys, [5, 1, 9]);
        assert_eq!(Scene::read(&list(&[])).unwrap().voices().count(), 0);
        assert!(Scene::read(&list(&[5, 1, 5])).is_none());
        assert!(Scene::read(&some[..some.len() - 1]).is_none());
        assert!(Scene::read(&some[..39]).is_none());
        let all: Vec<u32> = (1..=257).collect();
        assert!(Scene::read(&list(&all[..256])).is_some());
        assert!(Scene::read(&list(&all)).is_none());
    }

    fn file(samples: u32, rate: u32, channels: u8) -> Vec<u8> {
        let mut f = b"qoaf".to_vec();
        f.extend(samples.to_be_bytes());
        let mut left = samples;
        while left > 0 {
            let here = left.min(QOA_FRAME);
            let bytes = qoa_frame_bytes(here, channels);
            f.push(channels);
            f.extend(&rate.to_be_bytes()[1..]);
            f.extend((here as u16).to_be_bytes());
            f.extend((bytes as u16).to_be_bytes());
            f.resize(f.len() + bytes - QOA_FRAME_HEAD, 0xA5);
            left -= here;
        }
        f
    }

    /// SPEC-M.2.3: a file has the form or it does not, to the byte.
    #[test]
    fn spec_m_2_3_a_file_has_the_form_to_the_byte() {
        for samples in [1, 20, 21, 5_120, 5_121, 12_345] {
            for channels in [1, 2] {
                let f = file(samples, 48_000, channels);
                let shape = Shape {
                    samples,
                    rate: 48_000,
                    channels,
                };
                assert_eq!(Shape::read(&f), Some(shape));
                assert_eq!(Shape::read(&f[..f.len() - 1]), None);
                let longer = [&f[..], &[0]].concat();
                assert_eq!(Shape::read(&longer), None);
            }
        }
        let good = file(5_121, 8_000, 2);
        let second = QOA_FILE_HEAD + qoa_frame_bytes(QOA_FRAME, 2);
        // The name, the samples, and each field of both frames' heads.
        let heads = (0..16).chain(second..second + 8);
        for at in heads {
            let mut f = good.clone();
            f[at] ^= 1;
            assert_eq!(Shape::read(&f), None, "byte {at}");
        }
        // Nothing else of it can be wrong.
        for at in [16, 47, 48, second - 1, second + 8, good.len() - 1] {
            let mut f = good.clone();
            f[at] ^= 0xFF;
            assert!(Shape::read(&f).is_some(), "byte {at}");
        }
        for (samples, rate, channels) in [(100, 7_999, 1), (100, 48_001, 1), (100, 48_000, 3)] {
            assert_eq!(Shape::read(&file(samples, rate, channels)), None);
        }
        assert_eq!(Shape::read(&file(0, 48_000, 1)), None);
        for n in 0..good.len().min(40) {
            assert_eq!(Shape::read(&good[..n]), None);
        }
    }
}
