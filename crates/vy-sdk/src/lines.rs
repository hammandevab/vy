//! Who speaks when: a queue of spoken lines with priority, and their
//! subtitles.
//!
//! One voice at a time. A line has a priority, and says how long it may wait
//! before it is no longer true; one that cannot wait at all cuts short what
//! matters less. There is no sound and no text in here: a line is a number,
//! and the page plays it with a [`Desk`](crate::sound::Desk) and paints it.
//!
//! ```ignore
//! self.lines.say(Line { id, priority: 100, length: Length::Loads, chars, keeps_ms: 8_000, cuts: false }, &mut tell);
//! // Each frame, in the game's own time: 0 while it stands still.
//! self.lines.frame(dt_ms, &mut |does| match does {
//!     Does::Load(id) => fetch(id),               // then lines.loaded(id, Some(ms), ..)
//!     Does::Play(id) => play(id),                // Desk::shot, on the bus of speech
//!     Does::Stop(id) => stop(id),                // Desk::stop
//!     Does::Dropped(_) => {}
//! });
//! if self.lines.speaks() { desk.soon(SPEECH); }
//! if let Some(s) = self.lines.subtitle() { paint(text(s.id), s.much); }
//! ```
//!
//! Give what is painted a node of its own ([`Role::Text`](crate::Role)), so
//! that it is read out to one who does not see it. The queue goes by the
//! game's time and the sound by the client's: a game that is paused holds or
//! stops the voice itself.

/// How long a line is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    /// Its recording takes so many milliseconds and can begin at once.
    Ms(u32),
    /// It has a recording that must be read or unpacked first: [`Lines::loaded`] says when that is done.
    Loads,
    /// It is only written, and stays for as long as it takes to read.
    Written,
}

/// A line that someone wants said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// The page's own number for it. A line that waits or is said already is not taken again.
    pub id: u32,
    /// The highest goes first; those alike in the order they came.
    pub priority: u8,
    /// How long it is heard.
    pub length: Length,
    /// Characters of its subtitle: how long it takes to read.
    pub chars: u32,
    /// How long it may wait for its turn. After that it is no longer true ("behind you!") and is dropped.
    pub keeps_ms: u32,
    /// It cuts short what is said, if that has lower priority. For the few that cannot wait.
    pub cuts: bool,
}

/// What became of a line one wanted said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// It waits: [`Lines::frame`] tells when it begins.
    Waits,
    /// It waits already, or is being said.
    Already,
    /// All places are taken by lines at least as important.
    Full,
}

/// What the page is to do now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    /// Begin to read or unpack the recording of this line, and say [`Lines::loaded`].
    Load(u32),
    /// Play this line's recording from its beginning. Not said of one that is only written.
    Play(u32),
    /// Stop the recording of this line: something that could not wait cut it short, or its loading.
    Stop(u32),
    /// This line never came to be said: it had waited too long, or gave its place to another.
    Dropped(u32),
}

/// The subtitle to paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Subtitle {
    /// The line.
    pub id: u32,
    /// How much of it is seen, 0 to 1.
    pub much: f32,
}

const IN_MS: u32 = 250;
const OUT_MS: u32 = 400;
/// A subtitle stays so long after its voice, and is never shown for less than this and that.
const AFTER_MS: u32 = 400;
const LEAST_MS: u32 = 2_600;
/// What is only written: so long, and so long for each character.
const READ_MS: u32 = 1_800;
const CHAR_MS: u32 = 58;
/// A breath between two who speak.
const BREATH_MS: u32 = 250;
/// A recording that has not come by then is not waited for: the line is shown in letters.
const LOAD_MS: u32 = 1_500;

#[derive(Clone, Copy, Debug)]
struct Waiting {
    line: Line,
    nth: u32,
    waited: u32,
}

#[derive(Clone, Copy, Debug)]
struct Said {
    line: Line,
    /// Milliseconds since it was seen first, how long the voice is, and how long it is seen in all. While it
    /// loads `since` counts that instead.
    since: u32,
    voice: u32,
    long: u32,
    loads: bool,
}

/// The lines that wait, `N` at most, and the one that is said.
#[derive(Clone, Debug)]
pub struct Lines<const N: usize> {
    waits: [Option<Waiting>; N],
    now: Option<Said>,
    breath: u32,
    nth: u32,
}

impl<const N: usize> Default for Lines<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> Lines<N> {
    /// Nobody speaks, and nobody wants to.
    pub const fn new() -> Self {
        Lines {
            waits: [None; N],
            now: None,
            breath: 0,
            nth: 0,
        }
    }

    /// Wants `line` said. `tell` is told if another had to give it its place.
    pub fn say(&mut self, line: Line, tell: &mut dyn FnMut(Does)) -> Taken {
        let said = self.now.is_some_and(|s| s.line.id == line.id);
        if said || self.waits.iter().flatten().any(|w| w.line.id == line.id) {
            return Taken::Already;
        }
        let place = match self.waits.iter().position(Option::is_none) {
            Some(free) => free,
            None => {
                // The least important gives way, the last to come first.
                let rank =
                    |w: &Option<Waiting>| w.map(|w| (w.line.priority, core::cmp::Reverse(w.nth)));
                let least = (0..N).min_by_key(|&k| rank(&self.waits[k]));
                match least.and_then(|k| Some((k, self.waits[k]?))) {
                    Some((k, w)) if w.line.priority < line.priority => {
                        tell(Does::Dropped(w.line.id));
                        k
                    }
                    _ => return Taken::Full,
                }
            }
        };
        self.nth = self.nth.wrapping_add(1);
        self.waits[place] = Some(Waiting {
            line,
            nth: self.nth,
            waited: 0,
        });
        Taken::Waits
    }

    /// The recording of `id` can be played and takes `ms`; `None`, and it could not be read: the line is shown
    /// in letters. Said of a line that is not waited for any more it does nothing.
    pub fn loaded(&mut self, id: u32, ms: Option<u32>, tell: &mut dyn FnMut(Does)) {
        if let Some(s) = self.now.as_mut().filter(|s| s.loads && s.line.id == id) {
            *s = begun(s.line, ms);
            if ms.is_some() {
                tell(Does::Play(id));
            }
        }
    }

    /// `dt_ms` more have gone. A game that stands still gives 0.
    pub fn frame(&mut self, dt_ms: u32, tell: &mut dyn FnMut(Does)) {
        for w in &mut self.waits {
            if let Some(one) = w {
                one.waited = one.waited.saturating_add(dt_ms);
                if one.waited > one.line.keeps_ms {
                    tell(Does::Dropped(one.line.id));
                    *w = None;
                }
            }
        }
        self.breath = self.breath.saturating_sub(dt_ms);
        if let Some(s) = &mut self.now {
            s.since = s.since.saturating_add(dt_ms);
            if s.loads && s.since >= LOAD_MS {
                tell(Does::Stop(s.line.id));
                *s = begun(s.line, None);
            } else if !s.loads && s.since >= s.long {
                self.now = None;
                self.breath = BREATH_MS;
            }
        }
        // While someone speaks, or draws breath, only what cannot wait.
        let over = self.now.map(|s| s.line.priority);
        let may = |l: &Line| match over {
            Some(p) => l.cuts && l.priority > p,
            None => l.cuts || self.breath == 0,
        };
        let Some((k, first)) = self.next(may) else {
            return;
        };
        if let Some(s) = self.now.filter(|s| s.loads || s.since < s.voice) {
            tell(Does::Stop(s.line.id));
        }
        self.waits[k] = None;
        self.now = Some(match first.length {
            Length::Ms(ms) => {
                tell(Does::Play(first.id));
                begun(first, Some(ms))
            }
            Length::Written => begun(first, None),
            Length::Loads => {
                tell(Does::Load(first.id));
                Said {
                    line: first,
                    since: 0,
                    voice: 0,
                    long: 0,
                    loads: true,
                }
            }
        });
    }

    /// The first in turn of those that may, and its place.
    fn next(&self, may: impl Fn(&Line) -> bool) -> Option<(usize, Line)> {
        let all = self.waits.iter().enumerate();
        all.filter_map(|(k, w)| Some((k, (*w)?)))
            .filter(|(_, w)| may(&w.line))
            .min_by_key(|(_, w)| (core::cmp::Reverse(w.line.priority), w.nth))
            .map(|(k, w)| (k, w.line))
    }

    /// Someone speaks now, or is just about to: for
    /// [`Desk::soon`](crate::sound::Desk::soon), so that the music has stepped back when the
    /// first word comes. Not so of what is only written.
    pub fn speaks(&self) -> bool {
        self.now.is_some_and(|s| s.loads || s.since < s.voice)
    }

    /// What is to be read now.
    pub fn subtitle(&self) -> Option<Subtitle> {
        let s = self.now.filter(|s| !s.loads)?;
        let comes = s.since as f32 / IN_MS as f32;
        let goes = s.long.saturating_sub(s.since) as f32 / OUT_MS as f32;
        Some(Subtitle {
            id: s.line.id,
            much: comes.min(goes).clamp(0.0, 1.0),
        })
    }

    /// Another place, another scene: nothing that waits is true any more, and what is said is cut short.
    pub fn hush(&mut self, tell: &mut dyn FnMut(Does)) {
        if self.speaks() {
            if let Some(s) = self.now {
                tell(Does::Stop(s.line.id));
            }
        }
        (self.now, self.waits, self.breath) = (None, [None; N], 0);
    }
}

fn begun(line: Line, voice: Option<u32>) -> Said {
    let long = match voice {
        Some(ms) => ms.max(LEAST_MS).saturating_add(AFTER_MS),
        None => READ_MS.saturating_add(line.chars.saturating_mul(CHAR_MS)),
    };
    Said {
        line,
        since: 0,
        voice: voice.unwrap_or(0),
        long,
        loads: false,
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
