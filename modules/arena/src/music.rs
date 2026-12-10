//! The music: in the menu, before a round and after one, and when a
//! match is over.
//!
//! The tunes are recorded sound, made by `res/make_music.py` and kept in
//! the page itself (`res/musik.vym`, QOA): the client has no decoder for
//! any sound format and plays only what a page hands it (ABI 1.3). A play
//! begins now, has no handle and no loop, and a frame's budget holds a
//! few seconds of sound at most. So a tune is in parts: each part is a
//! sound of its own with so much music (its step) and after that what
//! still rings of it (its tail), and the next part begins a step after
//! the one before, over that tail. Nothing has to meet to the sample: a
//! part that begins a frame late is a note played a hundredth of a
//! second late.
//!
//! The parts are decoded a little in each calm frame ([`Music::work`])
//! and handed to the client one at a time. To end a tune before it has
//! ended itself, the parts that still play their music are dropped
//! (`snd_drop` silences them) and made again later; what only rings is
//! left to ring.

use alloc::vec::Vec;
use vy_sdk::qoa::Qoa;
use vy_sdk::snd::{self, SoundId};
use vy_sdk::VyError;

/// The tunes, as `res/make_music.py` numbers them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tune {
    /// The menu: goes around until it is ended.
    Menu = 0,
    /// The seconds before a round.
    Buy = 1,
    /// A round won, and one lost.
    Won = 2,
    Lost = 3,
    /// A match won, and one lost.
    MatchWon = 4,
    MatchLost = 5,
}

pub const TUNES: usize = 6;

/// The music as the page was built with it.
static PACK: &[u8] = include_bytes!("../res/musik.vym");

/// How much of a part is decoded in one frame, in frames of QOA (5 120
/// samples each, 0.64 ms of a frame's 8 by Vy's measure): in the menu,
/// where little else is done, and in a room, where a frame draws a
/// world (2 to 3.5 ms by the same measure).
pub const MENU_PACE: usize = 4;
pub const ROOM_PACE: usize = 2;

/// The longest a part may be, in samples: to hand one to the client
/// costs 4 fuel a byte (SPEC-9.3.5), 1.5 ms for the longest, in a frame
/// that draws a world besides.
pub const PART_MAX: u32 = 190_000;

/// How loud the music is at the most, of a sound's own, in thousandths:
/// the game's sounds are heard over it.
const FULL: f32 = 620.0;

/// A part that begins this much later than it was due is not hurried
/// after: the tune goes on from where it is.
const LATE_MS: i64 = 120;

/// The music's strength is taken up this long after it was last
/// changed: a slider that is drawn along begins the tune again once.
const SETTLE_MS: i64 = 250;

/// One part of a tune.
struct Part {
    /// So long until the next part begins, in ms, and so long this one
    /// sounds in all.
    step: i64,
    len: i64,
    data: &'static [u8],
    /// The sum of its samples, as the one who made it decoded them: the
    /// tests hold the page's decoder against it.
    #[cfg(test)]
    sum: u32,
    /// The sound, once the client has it.
    id: Option<SoundId>,
    /// Not a sound: it is not tried again.
    broken: bool,
}

/// What a file of music holds: each tune's first part, the parts of all
/// tunes in a row. `None` for a file that is not whole.
fn parts_of(pack: &'static [u8]) -> Option<([usize; TUNES + 1], Vec<Part>)> {
    let u32_at = |at: usize| -> Option<u32> {
        let b = pack.get(at..at + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if pack.get(..4)? != b"VYM1" || usize::from(*pack.get(4)?) != TUNES {
        return None;
    }
    // The table first: how many parts each tune has, and each part's
    // step, size and sum.
    let mut at = 5;
    let mut first = [0; TUNES + 1];
    let mut table = Vec::new();
    for tune in 0..TUNES {
        let n = usize::from(*pack.get(at)?);
        at += 1;
        if n == 0 {
            return None;
        }
        for _ in 0..n {
            table.push((u32_at(at)?, u32_at(at + 4)?, u32_at(at + 8)?));
            at += 12;
        }
        first[tune + 1] = table.len();
    }
    let mut parts = Vec::with_capacity(table.len());
    for (step, size, _sum) in table {
        let data = pack.get(at..at.checked_add(size as usize)?)?;
        at += size as usize;
        let q = Qoa::open(data)?;
        if q.samples() > PART_MAX || !(8_000..=48_000).contains(&q.rate()) || step == 0 {
            return None;
        }
        parts.push(Part {
            step: i64::from(step),
            len: i64::from(q.samples()) * 1000 / i64::from(q.rate()),
            data,
            #[cfg(test)]
            sum: _sum,
            id: None,
            broken: false,
        });
    }
    (at == pack.len()).then_some((first, parts))
}

/// FNV-1a over the samples, low byte first, as `res/make_music.py` sums
/// them.
#[cfg(test)]
fn sum_of(pcm: &[i16]) -> u32 {
    pcm.iter()
        .flat_map(|s| s.to_le_bytes())
        .fold(0x811C_9DC5u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
        })
}

/// The tune that plays: which, the part that begins next and when.
#[derive(Clone, Copy, Debug)]
struct Playing {
    tune: Tune,
    next: usize,
    due: i64,
}

pub struct Music {
    first: [usize; TUNES + 1],
    parts: Vec<Part>,
    /// The part that is being decoded, and what there is of it.
    making: Option<(usize, Qoa<'static>, Vec<i16>)>,
    playing: Option<Playing>,
    /// The parts that have begun and may still sound: which, and when.
    sounding: Vec<(usize, i64)>,
    /// How loud, 0 to 1, as it plays and as it was last asked for, and
    /// when that was if it is not taken up yet.
    level: f32,
    asked: f32,
    asked_at: Option<i64>,
}

impl Music {
    pub fn new() -> Music {
        Music::from(PACK)
    }

    /// A page with the music in `pack`: none at all if the file is not
    /// whole.
    fn from(pack: &'static [u8]) -> Music {
        let (first, parts) = parts_of(pack).unwrap_or(([0; TUNES + 1], Vec::new()));
        Music {
            first,
            parts,
            making: None,
            playing: None,
            sounding: Vec::new(),
            level: 0.0,
            asked: 0.0,
            asked_at: None,
        }
    }

    fn range(&self, tune: Tune) -> core::ops::Range<usize> {
        self.first[tune as usize]..self.first[tune as usize + 1]
    }

    /// Whether every part of `tune` is with the client.
    pub fn made(&self, tune: Tune) -> bool {
        let r = self.range(tune);
        !r.is_empty() && self.parts[r].iter().all(|p| p.id.is_some())
    }

    /// The tune that plays.
    pub fn tune(&self) -> Option<Tune> {
        self.playing.map(|p| p.tune)
    }

    /// A little of the making: `pace` frames of QOA of a part decoded,
    /// or a decoded part handed to the client in a frame of its own.
    /// False when there was nothing to do: every part that can be a
    /// sound is one.
    pub fn work(&mut self, pace: usize) -> bool {
        let (k, mut q, mut pcm) = match self.making.take() {
            Some(m) => m,
            None => {
                // The next part that is not made: of the tune that
                // plays first, then in their order.
                let wanted = self.playing.map(|p| self.range(p.tune)).unwrap_or(0..0);
                let unmade = |k: &usize| self.parts[*k].id.is_none() && !self.parts[*k].broken;
                let Some(k) = wanted
                    .clone()
                    .find(unmade)
                    .or_else(|| (0..self.parts.len()).find(unmade))
                else {
                    return false;
                };
                let Some(q) = Qoa::open(self.parts[k].data) else {
                    self.parts[k].broken = true;
                    return true;
                };
                let pcm = Vec::with_capacity(q.samples() as usize);
                (k, q, pcm)
            }
        };
        if q.left() > 0 {
            for _ in 0..pace {
                if !q.frame(&mut pcm) {
                    break;
                }
            }
            if q.left() == 0 && pcm.len() < q.samples() as usize {
                // A file that ended before it said it would is no sound.
                self.parts[k].broken = true;
            } else {
                self.making = Some((k, q, pcm));
            }
            return true;
        }
        // Decoded: to the client, in a frame of its own.
        match snd::sample(&pcm, q.rate()) {
            Ok(id) => self.parts[k].id = Some(id),
            Err(_) => self.parts[k].broken = true,
        }
        true
    }

    /// How loud the music is to be, 0 to 1. A tune that goes around
    /// takes the new strength up at once, by beginning its next part; one
    /// that ends by itself keeps the strength it began with.
    pub fn set_level(&mut self, level: f32, now: i64) {
        let level = level.clamp(0.0, 1.0);
        if level != self.asked {
            self.asked = level;
            self.asked_at = Some(now);
        }
        // Nothing plays: nothing to wait for.
        if self.playing.is_none() {
            self.level = level;
            self.asked_at = None;
        }
    }

    /// `tune` goes around from now on, from its beginning, until it is
    /// ended. Nothing new if it already does.
    pub fn around(&mut self, tune: Tune, now: i64) {
        if self.tune() == Some(tune) {
            return;
        }
        self.end(now);
        let r = self.range(tune);
        if !r.is_empty() {
            self.playing = Some(Playing {
                tune,
                next: r.start,
                due: now,
            });
        }
    }

    /// `tune` once, now, in place of what plays. False when it will not
    /// be heard: the music is off, or the tune is not made yet.
    pub fn once(&mut self, tune: Tune, now: i64) -> bool {
        if self.asked <= 0.0 || !self.made(tune) {
            return false;
        }
        self.end(now);
        self.level = self.asked;
        self.asked_at = None;
        self.playing = Some(Playing {
            tune,
            next: self.range(tune).start,
            due: now,
        });
        let start = self.range(tune).start;
        self.frame(now);
        // It began, or the client would not play (before the first
        // press, SPEC-F.2.5): then it is not kept for later.
        let began = self.sounding.last() == Some(&(start, now));
        if !began {
            self.playing = None;
        }
        began
    }

    /// End what plays. The parts that still play their music fall
    /// silent, and are made again when there is time; what only rings is
    /// left to ring.
    pub fn end(&mut self, now: i64) {
        self.playing = None;
        self.cut(now);
    }

    /// Silence the parts that are in their music still.
    fn cut(&mut self, now: i64) {
        for (k, began) in core::mem::take(&mut self.sounding) {
            let p = &mut self.parts[k];
            if now - began < p.step {
                if let Some(id) = p.id.take() {
                    let _ = snd::drop_sound(id);
                }
            } else if now - began < p.len {
                self.sounding.push((k, began));
            }
        }
    }

    /// The page is not heard any longer (its tab was hidden): what
    /// played has fallen silent by the client's doing and does not go on
    /// (SPEC-F.2.6). A tune that goes around begins again when the page
    /// is shown; one that was to end by itself has ended.
    pub fn hushed(&mut self, now: i64) {
        self.sounding.clear();
        if let Some(p) = &mut self.playing {
            if p.tune == Tune::Menu {
                p.next = self.first[p.tune as usize];
                p.due = now;
            } else {
                self.playing = None;
            }
        }
    }

    /// Begin the part that is due, if one is.
    pub fn frame(&mut self, now: i64) {
        self.sounding
            .retain(|(k, began)| now - began < self.parts[*k].len);
        let Some(mut p) = self.playing else {
            return;
        };
        // A new strength, once it has been left alone for a moment: a
        // tune that goes around goes on with its next part at once, at
        // that strength.
        if self.asked_at.is_some_and(|at| now - at >= SETTLE_MS) {
            self.asked_at = None;
            if self.level != self.asked && p.tune == Tune::Menu {
                self.level = self.asked;
                self.cut(now);
                p.due = now;
            }
        }
        if self.level <= 0.0 {
            // Off: the tune waits at its beginning.
            p.next = self.first[p.tune as usize];
            p.due = now;
        }
        self.playing = Some(p);
        if self.level <= 0.0 || now < p.due {
            return;
        }
        let part = &self.parts[p.next];
        let Some(id) = part.id else {
            // Not made yet: wait for it. Never to be: go without.
            if part.broken {
                self.playing = None;
            }
            return;
        };
        let gain = (self.level * FULL) as i32;
        match snd::play_thousandths(id, gain, gain, 1000) {
            Ok(()) => {
                self.sounding.push((p.next, now));
                // On the beat the tune keeps, not a little later for
                // each part; unless this one was late in earnest.
                p.due = if now - p.due > LATE_MS { now } else { p.due } + part.step;
                p.next += 1;
                let around = p.tune == Tune::Menu;
                if p.next >= self.first[p.tune as usize + 1] {
                    p.next = self.first[p.tune as usize];
                    if !around {
                        self.playing = None;
                        return;
                    }
                }
                self.playing = Some(p);
            }
            // The client does not have the sound: it is made again.
            Err(VyError::Arg) => self.parts[p.next].id = None,
            // Before the first press, or too many plays in this frame:
            // tried again in the next.
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vy_sdk::mock;

    /// `E_GESTURE`, which the page does not link by its name.
    const GESTURE: i32 = -40;

    /// All of the making, and how many steps it took.
    fn make(m: &mut Music) -> usize {
        let mut steps = 0;
        while m.work(MENU_PACE) {
            steps += 1;
            assert!(steps < 10_000);
        }
        steps
    }

    /// The plays the client has answered since the last look.
    fn plays() -> Vec<(i32, i32, i32, i32)> {
        mock::with(|h| core::mem::take(&mut h.plays))
    }

    fn pressed() {
        mock::with(|h| h.play_refusal = 0);
    }

    #[test]
    fn the_music_is_whole_and_what_its_maker_heard() {
        mock::reset();
        let (first, parts) = parts_of(PACK).expect("res/musik.vym is whole");
        assert_eq!(first[0], 0);
        assert_eq!(first[TUNES], parts.len());
        let mut held = 0;
        for (k, p) in parts.iter().enumerate() {
            let (pcm, rate) = vy_sdk::qoa::decode(p.data).expect("a part is a sound");
            assert_eq!(rate, 24_000);
            // The page's decoder and the maker's give the same samples.
            assert_eq!(sum_of(&pcm), p.sum, "part {k}");
            assert!(pcm.len() as u32 <= PART_MAX);
            // A tail to ring in, and silence at its end.
            assert!(p.len >= p.step + 1500, "part {k}");
            assert!(
                pcm[pcm.len() - 32..].iter().all(|s| s.abs() < 64),
                "part {k}"
            );
            held += pcm.len() * 2;
        }
        // The menu's tune goes around in eight parts; the others fit the
        // pauses they are played in, a match's in two parts.
        assert_eq!(first, [0, 8, 9, 10, 11, 13, 15]);
        assert!(parts[..8].iter().all(|p| p.step == 5_000));
        assert!(parts[8].step <= arena_rules::FREEZE);
        for k in [9, 10] {
            assert!(parts[k].step <= arena_rules::ROUND_END);
        }
        for k in [11, 13] {
            assert!(parts[k].step + parts[k + 1].step <= arena_rules::MATCH_END);
        }
        // With the game's own sounds it is well within what a page may
        // have with the client (16 MiB, SPEC-F.2.2).
        assert!(held < 9 * 1024 * 1024, "{held}");
    }

    #[test]
    fn the_parts_are_made_a_little_at_a_time() {
        mock::reset();
        let mut m = Music::new();
        assert!(!m.made(Tune::Menu));
        // Each step decodes its share and no more, and the last hands
        // the part over.
        let mut steps = 0;
        while mock::with(|h| h.sounds.len()) == 0 {
            assert!(m.work(MENU_PACE));
            steps += 1;
            let decoded = m.making.as_ref().map_or(0, |(_, _, pcm)| pcm.len());
            assert!(decoded <= steps * MENU_PACE * vy_sdk::qoa::FRAME);
        }
        // 7.5 seconds at 24 000: 36 frames of QOA, four a step.
        assert_eq!(steps, 9 + 1);
        assert_eq!(mock::with(|h| h.sounds[&1]), (360_000, 24_000));
        // In a room half as much a step.
        for _ in 0..18 {
            assert!(m.work(ROOM_PACE));
            assert_eq!(mock::with(|h| h.sounds.len()), 1);
        }
        assert!(m.work(ROOM_PACE));
        assert_eq!(mock::with(|h| h.sounds.len()), 2);
        make(&mut m);
        assert_eq!(mock::with(|h| h.sounds.len()), 15);
        for t in [
            Tune::Menu,
            Tune::Buy,
            Tune::Won,
            Tune::Lost,
            Tune::MatchWon,
            Tune::MatchLost,
        ] {
            assert!(m.made(t));
        }
        assert!(!m.work(MENU_PACE));
    }

    #[test]
    fn the_menu_goes_around_a_part_at_a_time() {
        mock::reset();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(0.5, 0);
        m.around(Tune::Menu, 1_000);
        // Before the first press nothing is played, and the tune waits.
        mock::with(|h| h.play_refusal = GESTURE);
        m.frame(1_000);
        m.frame(1_016);
        assert!(plays().is_empty());
        pressed();
        m.frame(3_000);
        assert_eq!(plays(), [(1, 310, 310, 1000)]);
        // The next part a step after the first, on the beat however the
        // frames fall, and around after the eighth.
        let mut heard = Vec::new();
        let mut now = 3_000;
        while now < 3_000 + 45_000 {
            now += 16;
            m.frame(now);
            for p in plays() {
                heard.push((p.0, now));
            }
        }
        let ids: Vec<i32> = heard.iter().map(|h| h.0).collect();
        assert_eq!(ids, [2, 3, 4, 5, 6, 7, 8, 1, 2]);
        for (k, (_, at)) in heard.iter().enumerate() {
            let due = 3_000 + 5_000 * (k as i64 + 1);
            assert!((0..16).contains(&(at - due)), "part {k} at {at}");
        }
        // A frame that took a second: the tune goes on from there.
        now += 6_000;
        m.frame(now);
        assert_eq!(plays().len(), 1);
        m.frame(now + 4_990);
        assert!(plays().is_empty());
        m.frame(now + 5_000);
        assert_eq!(plays().len(), 1);
    }

    #[test]
    fn a_tune_that_is_ended_falls_silent_and_is_made_again() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(1.0, 0);
        m.around(Tune::Menu, 0);
        m.frame(0);
        m.frame(5_000);
        assert_eq!(plays().len(), 2);
        // Into a room at 6.2 s: the second part is in its music and is
        // dropped; the first only rings (it began 6.2 s ago, and its
        // music was 5 s) and is left.
        m.end(6_200);
        assert_eq!(m.tune(), None);
        assert_eq!(mock::with(|h| h.sounds.len()), 14);
        assert!(!mock::with(|h| h.sounds.contains_key(&2)));
        assert!(!m.made(Tune::Menu));
        m.frame(11_000);
        assert!(plays().is_empty());
        // Made again when there is time, and the menu plays from its
        // beginning the next time.
        make(&mut m);
        assert!(m.made(Tune::Menu));
        m.around(Tune::Menu, 20_000);
        m.frame(20_000);
        assert_eq!(plays(), [(1, 620, 620, 1000)]);
    }

    #[test]
    fn a_tune_is_played_once_when_it_can_be_heard() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        // Not made yet: the game's own sound is played in its place.
        m.set_level(0.5, 0);
        assert!(!m.once(Tune::Won, 0));
        make(&mut m);
        // Off: nothing.
        m.set_level(0.0, 0);
        assert!(!m.once(Tune::Won, 0));
        assert!(plays().is_empty());
        m.set_level(0.5, 0);
        assert!(m.once(Tune::Won, 100));
        assert_eq!(plays(), [(10, 310, 310, 1000)]);
        // Once: nothing follows it.
        assert_eq!(m.tune(), None);
        for now in (100..20_000).step_by(16) {
            m.frame(now);
        }
        assert!(plays().is_empty());
        // Over the menu's tune: that one ends, and its part that was in
        // its music is silenced.
        m.around(Tune::Menu, 30_000);
        m.frame(30_000);
        assert!(m.once(Tune::Buy, 31_000));
        assert_eq!(plays().len(), 2);
        assert_eq!(m.tune(), None);
        assert!(!m.made(Tune::Menu));
        // Before the first press it is not played, and not later.
        mock::with(|h| h.play_refusal = GESTURE);
        assert!(!m.once(Tune::Lost, 40_000));
        pressed();
        m.frame(40_016);
        assert!(plays().is_empty());
    }

    #[test]
    fn a_tune_in_two_parts_plays_both_and_ends() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(1.0, 0);
        assert!(m.once(Tune::MatchWon, 1_000));
        assert_eq!(plays(), [(12, 620, 620, 1000)]);
        assert_eq!(m.tune(), Some(Tune::MatchWon));
        let mut heard = Vec::new();
        for now in (1_000..20_000).step_by(16) {
            m.frame(now);
            for p in plays() {
                heard.push((p.0, now));
            }
        }
        // The second part a step after the first, and then nothing.
        assert_eq!(heard.len(), 1);
        assert_eq!(heard[0].0, 13);
        assert!((5_750..5_766).contains(&heard[0].1), "{heard:?}");
        assert_eq!(m.tune(), None);
        // The pause before the next round comes while the second part
        // only rings: nothing is silenced for it.
        assert!(m.once(Tune::Buy, 11_000));
        assert!(m.made(Tune::MatchWon));
    }

    #[test]
    fn the_strength_is_taken_up_when_the_slider_rests() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(0.5, 0);
        m.around(Tune::Menu, 0);
        m.frame(0);
        assert_eq!(plays(), [(1, 310, 310, 1000)]);
        // Drawn along: nothing until it has rested, then the next part
        // at once at the new strength, and the one that played silenced.
        m.set_level(0.6, 1_000);
        m.frame(1_000);
        m.set_level(0.8, 1_100);
        m.frame(1_100);
        m.frame(1_300);
        assert!(plays().is_empty());
        m.frame(1_350);
        assert_eq!(plays(), [(2, 496, 496, 1000)]);
        assert!(!mock::with(|h| h.sounds.contains_key(&1)));
        // To nothing: silence, and the tune from its beginning when the
        // music is turned up again.
        m.set_level(0.0, 2_000);
        m.frame(2_300);
        m.frame(8_000);
        assert!(plays().is_empty());
        make(&mut m);
        m.set_level(1.0, 9_000);
        m.frame(9_300);
        assert_eq!(plays().len(), 1);
        assert_eq!(m.sounding.last().map(|s| s.0), Some(0));
    }

    #[test]
    fn a_hidden_page_begins_its_tune_again() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(1.0, 0);
        m.around(Tune::Menu, 0);
        m.frame(0);
        m.frame(5_000);
        plays();
        m.hushed(6_000);
        m.frame(60_000);
        assert_eq!(plays(), [(1, 620, 620, 1000)]);
        // One that was to end by itself has ended.
        assert!(m.once(Tune::MatchWon, 61_000));
        plays();
        m.hushed(62_000);
        m.frame(62_016);
        assert!(plays().is_empty());
        assert_eq!(m.tune(), None);
    }

    #[test]
    fn a_file_that_is_not_whole_is_no_music() {
        mock::reset();
        pressed();
        fn leak(v: Vec<u8>) -> &'static [u8] {
            alloc::boxed::Box::leak(v.into_boxed_slice())
        }
        // Cut short, another kind of file, a tune too many, a part that
        // is no sound, bytes after the last part.
        let mut bad: Vec<Vec<u8>> = alloc::vec![
            PACK[..PACK.len() - 1].to_vec(),
            PACK[..200].to_vec(),
            b"VYM2".iter().chain(&PACK[4..]).copied().collect(),
            Vec::new(),
        ];
        let mut one = PACK.to_vec();
        one[4] = 7;
        bad.push(one);
        let mut one = PACK.to_vec();
        one.push(0);
        bad.push(one);
        let table = 5 + TUNES + 15 * 12;
        let mut one = PACK.to_vec();
        one[table] = b'x';
        bad.push(one);
        for b in bad {
            let mut m = Music::from(leak(b));
            assert!(!m.work(MENU_PACE));
            m.set_level(1.0, 0);
            m.around(Tune::Menu, 0);
            m.frame(0);
            assert!(!m.once(Tune::Won, 0));
            assert!(plays().is_empty());
        }
        // A part that ends before it says: that tune is not played, the
        // others are.
        let mut one = PACK.to_vec();
        let (_, parts) = parts_of(PACK).unwrap();
        let won = parts[..10].iter().map(|p| p.data.len()).sum::<usize>() + table;
        // Its second frame says it has more samples than a frame holds.
        let second = won - parts[9].data.len() + 8 + 24 + 256 * 8;
        one[second + 4] = 0xFF;
        let mut m = Music::from(leak(one));
        make(&mut m);
        m.set_level(1.0, 0);
        assert!(!m.made(Tune::Won));
        assert!(!m.once(Tune::Won, 0));
        assert!(m.once(Tune::Lost, 0));
    }
}
