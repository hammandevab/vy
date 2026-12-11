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

/// A part the client had no room for is offered again after this many
/// calls to [`Music::work`], about two seconds of calm frames: each
/// refusal is a line in the client's log of the page.
const OFFER_AGAIN: u32 = 120;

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
    /// The client has said that nothing is played before the user has
    /// pressed something in the page (SPEC-F.2.5): no play is asked for
    /// until the page says that there was a press ([`Music::pressed`]).
    /// To ask in every frame would be a refusal in the client's log for
    /// each.
    unpressed: bool,
    /// Calls to [`Music::work`] still to pass before the decoded part
    /// the client had no room for is offered it again.
    offer_in: u32,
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
            unpressed: false,
            offer_in: 0,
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

    /// How many of the music's plays may still sound: the page's other
    /// sounds leave room for them (SPEC-F.2.6: a play over 32 silences
    /// the one that has sounded longest, which would be the music's).
    pub fn voices(&self) -> usize {
        self.sounding.len()
    }

    /// Whether every part that can be a sound is with the client: there
    /// is nothing left to make.
    #[cfg(test)]
    pub fn settled(&self) -> bool {
        self.parts.iter().all(|p| p.id.is_some() || p.broken)
    }

    /// The user pressed a button or a key in the page: from now on the
    /// client plays what it is asked to.
    pub fn pressed(&mut self) {
        self.unpressed = false;
    }

    /// A little of the making: `pace` frames of QOA of a part decoded,
    /// or a decoded part handed to the client in a frame of its own.
    /// False when there was nothing to do: every part that can be a
    /// sound is one.
    pub fn work(&mut self, pace: usize) -> bool {
        if self.offer_in > 0 {
            self.offer_in -= 1;
            return false;
        }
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
            // No room with the client just now: kept as it is, and
            // offered again in a while.
            Err(VyError::Quota) => {
                self.making = Some((k, q, pcm));
                self.offer_in = OFFER_AGAIN;
            }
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
        // At the strength asked for now, whatever the tune before it
        // began with.
        self.level = self.asked;
        self.asked_at = None;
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
        // Asked for again while it is in its music: it is heard, and
        // goes on.
        let r = self.range(tune);
        if self
            .sounding
            .iter()
            .any(|(k, began)| r.contains(k) && now - began < self.parts[*k].step)
        {
            return true;
        }
        if self.asked <= 0.0 || self.unpressed || !self.made(tune) {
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
        // that strength. One that ends by itself keeps the strength it
        // began with, but not when the music is turned off: then it is
        // ended, and what plays of it silenced.
        if self.asked_at.is_some_and(|at| now - at >= SETTLE_MS) {
            self.asked_at = None;
            if self.level != self.asked {
                if p.tune == Tune::Menu {
                    self.level = self.asked;
                    self.cut(now);
                    p.due = now;
                } else if self.asked <= 0.0 {
                    self.level = self.asked;
                    self.end(now);
                    return;
                }
            }
        }
        if self.level <= 0.0 {
            // Off: the tune waits at its beginning.
            p.next = self.first[p.tune as usize];
            p.due = now;
        }
        self.playing = Some(p);
        if self.level <= 0.0 || now < p.due || self.unpressed {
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
            // Before the first press: not asked for again until there
            // has been one.
            Err(VyError::Gesture) => self.unpressed = true,
            // Too many plays in this frame: tried again in the next.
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
        while !m.settled() {
            m.work(MENU_PACE);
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
        for now in (1_000..2_000).step_by(16) {
            m.frame(now);
        }
        assert!(plays().is_empty());
        // And it asks once, not in every frame: each time it is refused
        // is a line in the client's log.
        let asked = mock::with(|h| h.refusals.iter().filter(|r| r.contains("snd_play")).count());
        assert_eq!(asked, 1);
        // The client plays again, but the page has not been told of a
        // press: it does not ask.
        pressed();
        m.frame(2_500);
        assert!(plays().is_empty());
        m.pressed();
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

    // ---- granskning 0066 ----
    //
    // The reviewer's tests (docs/reviews/0066-arena-musik.md). A test
    // that is red on the branch as reviewed is ignored and names its
    // finding.

    /// Numbers in a row that are the same every time.
    struct Review0066Dice(u64);

    impl Review0066Dice {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) % n
        }
    }

    fn review_0066_leak(v: Vec<u8>) -> &'static [u8] {
        alloc::boxed::Box::leak(v.into_boxed_slice())
    }

    /// A QOA file that says it has `samples` at `rate` and has `held`
    /// of them: whole frames of nothing.
    fn review_0066_qoa(samples: u32, held: u32, rate: u32) -> Vec<u8> {
        let mut f = Vec::from(*b"qoaf");
        f.extend(samples.to_be_bytes());
        let mut left = held;
        while left > 0 || f.len() == 8 {
            let count = left.min(5_120);
            f.push(1);
            f.extend(&rate.to_be_bytes()[1..]);
            f.extend((count as u16).to_be_bytes());
            f.extend(((24 + count.div_ceil(20) * 8) as u16).to_be_bytes());
            f.extend([0; 16]);
            f.extend(core::iter::repeat_n(0u8, count.div_ceil(20) as usize * 8));
            left -= count;
        }
        f
    }

    /// A file of music: each tune's parts as `(step, QOA)`.
    fn review_0066_pack(tunes: &[Vec<(u32, Vec<u8>)>]) -> Vec<u8> {
        let mut f = Vec::from(*b"VYM1");
        f.push(tunes.len() as u8);
        for tune in tunes {
            f.push(tune.len() as u8);
            for (step, data) in tune {
                f.extend(step.to_le_bytes());
                f.extend((data.len() as u32).to_le_bytes());
                f.extend(0u32.to_le_bytes());
            }
        }
        for (_, data) in tunes.iter().flatten() {
            f.extend(data);
        }
        f
    }

    /// A small file of music that is whole: six tunes as the page's own
    /// has them (eight parts, one, one, one, two, two), each part a
    /// second of nothing with half a second of step.
    fn review_0066_small() -> Vec<Vec<(u32, Vec<u8>)>> {
        [8, 1, 1, 1, 2, 2]
            .iter()
            .map(|&n| {
                (0..n)
                    .map(|_| (500, review_0066_qoa(8_000, 8_000, 8_000)))
                    .collect()
            })
            .collect()
    }

    /// A frame of the player's in a frame of the client's: the stand-in
    /// counts a frame's plays from `dl_begin`, which nothing here calls.
    fn review_0066_frame(m: &mut Music, now: i64) {
        mock::with(|h| h.plays_in_frame = 0);
        m.frame(now);
    }

    /// What the client holds of the page's: how many sounds, and their
    /// bytes.
    fn review_0066_held() -> (usize, usize) {
        mock::with(|h| (h.sounds.len(), h.sounds.values().map(|s| s.0).sum()))
    }

    /// Claim 2, the beat. Twenty minutes of the menu's tune with frames
    /// of any length from 4 to 40 ms, and now and then one of up to 120:
    /// part k begins in the first frame at or after k steps from the
    /// first, never earlier and never later for having gone on long (no
    /// drift), and the parts come in their order, around.
    #[test]
    fn review_0066_the_beat_is_kept_for_twenty_minutes_whatever_the_frames() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(1.0, 0);
        m.around(Tune::Menu, 0);
        let mut dice = Review0066Dice(66);
        let (mut now, mut last) = (0i64, 0i64);
        let mut began: Vec<(i32, i64, i64)> = Vec::new();
        while now < 20 * 60_000 {
            review_0066_frame(&mut m, now);
            for p in plays() {
                began.push((p.0, now, now - last));
            }
            last = now;
            now += if dice.below(50) == 0 {
                40 + dice.below(81) as i64
            } else {
                4 + dice.below(37) as i64
            };
        }
        assert_eq!(began.len(), 240);
        for (k, &(id, at, frame)) in began.iter().enumerate() {
            let due = 5_000 * k as i64;
            assert_eq!(id, 1 + (k % 8) as i32);
            assert!(at >= due && at - due < frame.max(1), "part {k} at {at}");
        }
        // Two parts sound at once at the most: one in its music and the
        // one before in its tail (2.5 s of the 5).
        assert!(m.sounding.len() <= 2);
    }

    /// Claim 2, a late frame. One that comes up to `LATE_MS` late leaves
    /// the beat where it was (the next part is on its old time, so the
    /// two are that much closer, 120 ms at the most); one that comes
    /// later than that moves the beat, and the next part is a whole step
    /// after it. No part ever begins less than a step less `LATE_MS`
    /// after the one before: the tune does not rush to catch up.
    #[test]
    fn review_0066_a_late_frame_is_not_hurried_after() {
        for late in [0, 16, 100, 120, 121, 300, 2_000, 60_000] {
            mock::reset();
            pressed();
            let mut m = Music::new();
            make(&mut m);
            m.set_level(1.0, 0);
            m.around(Tune::Menu, 0);
            review_0066_frame(&mut m, 0);
            review_0066_frame(&mut m, 4_990);
            assert_eq!(plays().len(), 1);
            // The frame in which the second part was due comes late.
            review_0066_frame(&mut m, 5_000 + late);
            assert_eq!(plays().len(), 1, "late {late}");
            let third = if late > LATE_MS {
                10_000 + late
            } else {
                10_000
            };
            review_0066_frame(&mut m, third - 1);
            assert!(plays().is_empty(), "late {late}");
            review_0066_frame(&mut m, third);
            assert_eq!(plays().len(), 1, "late {late}");
            assert!(third - (5_000 + late) >= 5_000 - LATE_MS);
            // And the fourth a step after the third, whatever came
            // before.
            review_0066_frame(&mut m, third + 4_999);
            assert!(plays().is_empty());
            review_0066_frame(&mut m, third + 5_000);
            assert_eq!(plays().len(), 1);
        }
    }

    /// Claim 2, ending. Whenever the menu's tune is ended, exactly the
    /// part that is in its music is dropped (the last one begun), the
    /// one before is left to ring, and nothing else is touched; the
    /// dropped part is made again under an id no sound has had. The same
    /// for a tune played once: dropped while it is in its music, left
    /// when it only rings.
    #[test]
    fn review_0066_ending_silences_the_part_in_its_music_and_no_other() {
        for end in (40..16_000).step_by(331) {
            mock::reset();
            pressed();
            let mut m = Music::new();
            make(&mut m);
            m.set_level(1.0, 0);
            m.around(Tune::Menu, 0);
            let mut heard = Vec::new();
            for now in (0..end).step_by(16) {
                review_0066_frame(&mut m, now);
                heard.extend(plays().into_iter().map(|p| (p.0, now)));
            }
            let before: Vec<i32> = mock::with(|h| h.sounds.keys().copied().collect());
            m.end(end);
            let after: Vec<i32> = mock::with(|h| h.sounds.keys().copied().collect());
            let gone: Vec<i32> = before
                .iter()
                .copied()
                .filter(|id| !after.contains(id))
                .collect();
            // The last part begun is in its music for a step; in the
            // frames after that (the next part is due and not begun) it
            // only rings, as the one before it does.
            let (last, began) = *heard.last().unwrap();
            let in_music = end - began < 5_000;
            assert_eq!(
                gone,
                if in_music { vec![last] } else { vec![] },
                "ended at {end}"
            );
            assert_eq!(m.tune(), None);
            let rings = heard
                .iter()
                .filter(|(id, at)| !gone.contains(id) && end - at < 7_500)
                .count();
            assert_eq!(m.sounding.len(), rings, "ended at {end}");
            assert!(rings <= 1);
            // Nothing more is played, and the part is made again.
            for now in (end..end + 9_000).step_by(16) {
                review_0066_frame(&mut m, now);
            }
            assert!(plays().is_empty());
            assert_eq!(m.made(Tune::Menu), !in_music);
            make(&mut m);
            assert!(m.made(Tune::Menu));
            assert_eq!(review_0066_held(), (15, 5_400_000));
            // Under an id no sound has had (SPEC-F.2.2).
            assert_eq!(mock::with(|h| h.sounds.contains_key(&16)), in_music);
            assert!(mock::with(|h| gone
                .iter()
                .all(|id| !h.sounds.contains_key(id))));
            assert!(mock::with(|h| h.refusals.is_empty()));
        }
        // A tune played once.
        for (end, dropped) in [(100, true), (4_499, true), (4_500, false), (6_999, false)] {
            mock::reset();
            pressed();
            let mut m = Music::new();
            make(&mut m);
            m.set_level(1.0, 0);
            assert!(m.once(Tune::Won, 0));
            m.end(end);
            assert_eq!(!m.made(Tune::Won), dropped, "ended at {end}");
            assert_eq!(review_0066_held().0, 15 - usize::from(dropped));
        }
    }

    /// Claim 3, a long evening. Six hundred turns of what a player does
    /// (the menu, a room, a tune of the game's, the slider moved, the tab
    /// hidden), with the making going on between them as it does in the
    /// page: the client never holds more than the fifteen parts or more
    /// than their bytes, nothing is dropped twice or played that is not
    /// there (no call is refused), and when the evening is over and the
    /// making is done the fifteen are there again. Each part that was
    /// silenced took a new id: far from the 2^31 the client has.
    #[test]
    fn review_0066_a_long_evening_leaves_nothing_behind_with_the_client() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        let mut dice = Review0066Dice(0x66);
        let mut now = 0i64;
        let mut most = (0, 0);
        m.set_level(0.6, now);
        for _ in 0..600 {
            match dice.below(8) {
                0 | 1 => m.around(Tune::Menu, now),
                2 => m.end(now),
                3 => {
                    let tune = [
                        Tune::Buy,
                        Tune::Won,
                        Tune::Lost,
                        Tune::MatchWon,
                        Tune::MatchLost,
                    ][dice.below(5) as usize];
                    m.once(tune, now);
                }
                4 | 5 => m.set_level(dice.below(21) as f32 / 20.0, now),
                6 => m.hushed(now),
                _ => {}
            }
            // Up to five seconds of frames, the making in four of five.
            for _ in 0..dice.below(300) {
                now += 16;
                if dice.below(5) > 0 {
                    m.work(if dice.below(2) == 0 {
                        MENU_PACE
                    } else {
                        ROOM_PACE
                    });
                }
                review_0066_frame(&mut m, now);
                let held = review_0066_held();
                most = (most.0.max(held.0), most.1.max(held.1));
            }
        }
        assert_eq!(most, (15, 5_400_000));
        assert!(
            mock::with(|h| h.refusals.is_empty()),
            "{:?}",
            mock::with(|h| h.refusals.clone())
        );
        assert!(!plays().is_empty());
        make(&mut m);
        assert_eq!(review_0066_held(), (15, 5_400_000));
        let ids = mock::with(|h| h.last_sound);
        assert!((15..2_000).contains(&ids), "{ids} ids in the evening");
        // With the game's own sounds beside them (35, see the page's
        // tests) that is 50 of the 256 sounds a page may have, and the
        // music a third of the 16 MiB.
    }

    /// Claim 3, the frame's plays. The client takes 64 plays a frame;
    /// one more is refused. A part that was due in such a frame is begun
    /// in the next, and a tune asked for once in such a frame is not
    /// begun later (the game's own sound is tried in its place).
    #[test]
    fn review_0066_a_frame_that_has_played_its_fill_does_not_lose_the_menu_s_tune() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(1.0, 0);
        m.around(Tune::Menu, 0);
        mock::with(|h| h.plays_in_frame = 64);
        m.frame(0);
        assert!(plays().is_empty());
        assert!(!m.once(Tune::Won, 0));
        assert_eq!(m.tune(), None);
        mock::with(|h| h.plays_in_frame = 0);
        m.around(Tune::Menu, 16);
        m.frame(16);
        assert_eq!(plays(), [(1, 620, 620, 1000)]);
    }

    /// Claim 2, a file that lies. `parts_of` takes a part by its first
    /// 32 bytes; what the part holds is found out when it is decoded.
    /// Parts that say more than they hold, steps of any length, sizes
    /// past the file's end and tables of any bytes: no music or less
    /// music, never a stop, never a loop without end, and never more
    /// asked of the client than `PART_MAX` samples a part.
    #[test]
    fn review_0066_a_file_of_music_that_lies_is_less_music_and_never_a_stop() {
        mock::reset();
        pressed();
        // The small file is whole, and plays.
        let small = review_0066_small();
        let mut m = Music::from(review_0066_leak(review_0066_pack(&small)));
        assert_eq!(make(&mut m), 15 * 2);
        m.set_level(1.0, 0);
        m.around(Tune::Menu, 0);
        for now in (0..4_000).step_by(16) {
            review_0066_frame(&mut m, now);
        }
        assert_eq!(plays().len(), 8);
        assert!(m.once(Tune::MatchLost, 4_000));

        // A part that says the most a part may be and holds one frame;
        // one that says more than the most; rates outside what the
        // client takes; a step of nothing and the longest step there is.
        let said_most = review_0066_qoa(PART_MAX, 5_120, 24_000);
        let mut one = review_0066_small();
        one[2][0].1 = said_most.clone();
        one[0][3].0 = u32::MAX;
        mock::reset();
        pressed();
        let mut m = Music::from(review_0066_leak(review_0066_pack(&one)));
        make(&mut m);
        assert!(!m.made(Tune::Won) && m.made(Tune::Menu) && m.made(Tune::Lost));
        // What was asked of the allocator for the part that lied is what
        // a part may be at the most, 380 KB, and it is given back.
        assert_eq!(review_0066_held().0, 14);
        m.set_level(1.0, 0);
        assert!(!m.once(Tune::Won, 0));
        // The menu's fourth part has a step of seven weeks: the tune
        // plays to it and waits, and nothing overflows.
        m.around(Tune::Menu, 0);
        for now in (0..600_000).step_by(100) {
            review_0066_frame(&mut m, now);
        }
        assert_eq!(plays().len(), 4);
        for (said, rate, step) in [
            (PART_MAX + 1, 24_000, 500),
            (8_000, 7_999, 500),
            (8_000, 48_001, 500),
            (8_000, 8_000, 0),
        ] {
            let mut one = review_0066_small();
            one[5][1] = (step, review_0066_qoa(said, 40, rate));
            let mut m = Music::from(review_0066_leak(review_0066_pack(&one)));
            assert!(!m.work(MENU_PACE), "{said} samples at {rate}, step {step}");
        }

        // Any bytes in the table and in the parts' beginnings, the file
        // cut anywhere: whatever comes of it is made in steps that end,
        // asks the client for no more than a part may be, and plays
        // without a stop.
        let whole = review_0066_pack(&review_0066_small());
        let table = 5 + 6 + 15 * 12;
        let mut dice = Review0066Dice(0x0066_0066);
        let mut musics = 0;
        for round in 0..4_000 {
            let mut f = whole.clone();
            for _ in 0..1 + dice.below(4) {
                let at = match round % 3 {
                    0 => dice.below(table as u64) as usize,
                    // The first 32 bytes of a part.
                    1 => {
                        table
                            + dice.below(15) as usize * (whole.len() - table) / 15
                            + dice.below(32) as usize
                    }
                    _ => dice.below(whole.len() as u64) as usize,
                };
                f[at] = match dice.below(4) {
                    0 => 0,
                    1 => 0xFF,
                    _ => dice.below(256) as u8,
                };
            }
            if round % 7 == 0 {
                f.truncate(dice.below(f.len() as u64) as usize);
            }
            mock::reset();
            pressed();
            let mut m = Music::from(review_0066_leak(f));
            let steps = make(&mut m);
            assert!(steps <= 6 * 255 * (PART_MAX as usize / 5_120 / MENU_PACE + 3));
            assert!(mock::with(|h| h
                .sounds
                .values()
                .all(|s| s.0 <= PART_MAX as usize * 2)));
            m.set_level(1.0, 0);
            m.around(Tune::Menu, 0);
            for now in (0..3_000).step_by(16) {
                review_0066_frame(&mut m, now);
            }
            for (k, tune) in [
                Tune::Buy,
                Tune::Won,
                Tune::Lost,
                Tune::MatchWon,
                Tune::MatchLost,
            ]
            .into_iter()
            .enumerate()
            {
                m.once(tune, 3_000 + 700 * k as i64);
                review_0066_frame(&mut m, 3_100 + 700 * k as i64);
                review_0066_frame(&mut m, 3_600 + 700 * k as i64);
            }
            m.hushed(8_000);
            m.end(8_100);
            musics += usize::from(!plays().is_empty());
            assert!(mock::with(|h| h.refusals.is_empty()));
        }
        // Most of them were still music: the trial went through the
        // player and not only past the door.
        assert!(musics > 1_000, "{musics}");
    }

    /// Claim 2, the strength: every way from one strength to another,
    /// through nothing too. The menu's tune takes a new strength up once
    /// the slider has rested, in one play; a change and back within the
    /// rest changes nothing; and from nothing the tune begins at its
    /// first part.
    #[test]
    fn review_0066_the_strength_goes_every_way_and_through_nothing() {
        for (from, to) in [
            (0.6f32, 1.0f32),
            (1.0, 0.05),
            (0.6, 0.0),
            (0.0, 0.6),
            (0.0, 0.0),
        ] {
            mock::reset();
            pressed();
            let mut m = Music::new();
            make(&mut m);
            m.set_level(from, 0);
            m.around(Tune::Menu, 0);
            review_0066_frame(&mut m, 0);
            assert_eq!(plays().len(), usize::from(from > 0.0));
            // The slider is drawn from the one to the other in ten
            // frames, and the page says where it is in every frame, as
            // it does.
            for k in 1..=10 {
                let now = 1_000 + 16 * k;
                m.set_level(from + (to - from) * k as f32 / 10.0, now);
                review_0066_frame(&mut m, now);
            }
            assert!(plays().is_empty(), "{from} to {to}: while it is drawn");
            let mut heard = Vec::new();
            for now in (1_176..4_900).step_by(16) {
                m.set_level(to, now);
                review_0066_frame(&mut m, now);
                heard.extend(plays().into_iter().map(|p| (p.0, p.1, now)));
            }
            if to > 0.0 {
                assert_eq!(heard.len(), 1, "{from} to {to}: {heard:?}");
                let (id, gain, at) = heard[0];
                assert_eq!(gain, (to * FULL) as i32);
                // A quarter of a second after the slider came to rest.
                assert!(
                    (1_160 + SETTLE_MS..1_160 + SETTLE_MS + 32).contains(&at),
                    "{at}"
                );
                // From nothing the first part; else the one after the
                // one that played, which is silenced.
                assert_eq!(id, if from > 0.0 { 2 } else { 1 });
                assert_eq!(review_0066_held().0, if from > 0.0 { 14 } else { 15 });
            } else {
                assert!(heard.is_empty(), "{from} to {to}: {heard:?}");
                // What played was silenced when the music went off.
                assert_eq!(review_0066_held().0, if from > 0.0 { 14 } else { 15 });
            }
            // A change and back within the rest: nothing happens.
            if to > 0.0 {
                make(&mut m);
                m.set_level(0.3, 5_000);
                review_0066_frame(&mut m, 5_000);
                m.set_level(to, 5_100);
                for now in (5_100..5_900).step_by(16) {
                    m.set_level(to, now);
                    review_0066_frame(&mut m, now);
                }
                assert!(plays().is_empty());
                assert_eq!(review_0066_held().0, 15);
            }
        }
    }

    /// Fynd 5. A tune that is played once keeps its strength, the
    /// module says; but it keeps it also when the strength is nothing.
    /// The player turns the music off while a match's tune plays (the
    /// slider is in the pause menu): the part that plays cannot be
    /// turned down, but it is not silenced either, and the second part
    /// begins all the same, 4.75 s later, as loud as before.
    #[test]
    fn review_0066_music_that_is_turned_off_begins_no_new_part() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(0.6, 0);
        assert!(m.once(Tune::MatchWon, 1_000));
        assert_eq!(plays().len(), 1);
        let mut heard = Vec::new();
        for now in (1_500..12_000).step_by(16) {
            m.set_level(0.0, now);
            review_0066_frame(&mut m, now);
            heard.extend(plays());
        }
        assert!(heard.is_empty(), "played with the music off: {heard:?}");
    }

    /// Fynd 5, the other half. The strength is moved while a match's
    /// tune plays, and the player leaves the room before the tune's
    /// second part: the menu's tune then plays at the strength from
    /// before the slider was moved, for as long as the menu is up.
    #[test]
    fn review_0066_the_menu_s_tune_is_as_loud_as_the_slider_says() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(0.2, 0);
        assert!(m.once(Tune::MatchLost, 1_000));
        assert_eq!(plays(), [(14, 124, 124, 1000)]);
        // In the pause menu the slider is moved up, and rests.
        for now in (2_000..3_000).step_by(16) {
            m.set_level(1.0, now);
            review_0066_frame(&mut m, now);
        }
        // Out of the room: the page asks for the menu's tune, and says
        // in every frame where the slider is.
        let mut heard = Vec::new();
        for now in (3_000..30_000).step_by(16) {
            m.set_level(1.0, now);
            m.around(Tune::Menu, now);
            review_0066_frame(&mut m, now);
            heard.extend(plays().into_iter().map(|p| p.1));
        }
        assert!(heard.len() >= 5);
        assert!(heard.iter().all(|g| *g == 620), "{heard:?}");
    }

    /// Fynd 6. `once` for the tune that is itself in its music silences
    /// it and plays nothing: the part is dropped before it is asked for
    /// again. The page reaches it only narrowly today: the game asks for
    /// the pause's tune again when the room is come into anew, so a room
    /// that forgot the player in the first 0.8 s of a pause, and took it
    /// back, leaves the pause silent.
    #[test]
    fn review_0066_a_tune_asked_for_again_while_it_plays_is_still_heard() {
        mock::reset();
        pressed();
        let mut m = Music::new();
        make(&mut m);
        m.set_level(0.6, 0);
        assert!(m.once(Tune::Buy, 1_000));
        assert_eq!(plays().len(), 1);
        let again = m.once(Tune::Buy, 1_800);
        // Either it goes on or it begins again: it is not silenced.
        assert!(
            again || review_0066_held().0 == 15,
            "the tune was silenced and not begun again"
        );
    }

    /// Fynd 6. A part the client did not take is never offered again
    /// ("not a sound"), also when the client's reason was one that
    /// passes: no room for it just then (`E_QUOTA`). It cannot happen
    /// with what the page holds today (50 sounds of 256, 6.4 of
    /// 16 MiB), which is why this is small; with more music it can.
    #[test]
    fn review_0066_a_part_the_client_had_no_room_for_is_offered_again() {
        mock::reset();
        pressed();
        // The client is full of other sounds: 256 of them.
        let other: Vec<SoundId> = (0..256)
            .map(|_| snd::sample(&[0i16; 8], 24_000).unwrap())
            .collect();
        let mut m = Music::new();
        for _ in 0..40 {
            m.work(MENU_PACE);
        }
        // Refused, as the client must.
        assert_eq!(review_0066_held().0, 256);
        mock::with(|h| h.refusals.clear());
        // The other sounds go, and there is room.
        for id in other {
            snd::drop_sound(id).unwrap();
        }
        make(&mut m);
        assert!(m.made(Tune::Menu), "the first part was never offered again");
    }
}
