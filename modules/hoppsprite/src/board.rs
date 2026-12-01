//! The list of the best runs, and where it is kept.
//!
//! The list is the five best runs with the course each ended on, and a
//! bit for each course that has been finished. It is kept with
//! `state_put` under one key (SPEC-5.2.9, capability `storage`). A page
//! that is refused storage, which is every page in restricted mode
//! (SPEC-7.4.3), keeps the list for as long as it runs and says that it
//! is not saved.

use crate::course::COURSES;
use vy_sdk::prelude::*;
use vy_sdk::{state_get, state_put};

/// The runs the list holds.
pub const KEEP: usize = 5;
/// The key the list is kept under.
/// Not `hopp`'s: the two pages keep a list each.
const STORE: &str = "hoppsprite";
/// The first byte of what is kept: what the rest means.
const VERSION: u8 = 1;
const LEN: usize = 1 + 5 * KEEP + 4;

/// A finished run: what it earned and the course it ended on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Run {
    /// What it earned.
    pub score: u32,
    /// The course it ended on.
    pub course: u8,
}

/// The best runs, the best first, and what has been finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    /// The best runs; a place nobody has taken has no score.
    pub top: [Run; KEEP],
    /// The courses that have been finished, bit 0 for the first.
    pub cleared: u32,
    /// The list could be read, and written the last time it was tried.
    pub stored: bool,
}

impl Board {
    /// The list as it is kept, or an empty one when nothing is kept or
    /// what is kept is not a list this page wrote.
    pub fn load() -> Self {
        let mut bytes = [0u8; LEN];
        let (kept, stored) = match state_get(STORE, &mut bytes) {
            Ok(LEN) => (Self::decode(&bytes), true),
            Ok(_) | Err(VyError::Resource) => (None, true),
            Err(e) => {
                let _ = log(Level::Info, "hoppsprite: no storage:");
                let _ = log(Level::Info, e.name());
                (None, false)
            }
        };
        let mut board = kept.unwrap_or(Self {
            top: [Run::default(); KEEP],
            cleared: 0,
            stored,
        });
        board.stored = stored;
        board
    }

    /// Keep the list.
    pub fn save(&mut self) {
        let result = state_put(STORE, &self.encode());
        if let Err(e) = result {
            let _ = log(Level::Warn, "hoppsprite: state_put refused:");
            let _ = log(Level::Warn, e.name());
        }
        self.stored = result.is_ok();
    }

    /// The list as bytes: the version, then score and course of each
    /// run, then the finished courses; numbers little-endian.
    pub fn encode(&self) -> [u8; LEN] {
        let mut out = [0u8; LEN];
        out[0] = VERSION;
        for (n, run) in self.top.iter().enumerate() {
            let at = 1 + 5 * n;
            out[at..at + 4].copy_from_slice(&run.score.to_le_bytes());
            out[at + 4] = run.course;
        }
        out[LEN - 4..].copy_from_slice(&self.cleared.to_le_bytes());
        out
    }

    /// The list that `bytes` are, when they are one: the right length
    /// and version, the runs the best first, each ended on a course
    /// there is.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != LEN || bytes[0] != VERSION {
            return None;
        }
        let word = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let mut top = [Run::default(); KEEP];
        for (n, run) in top.iter_mut().enumerate() {
            let at = 1 + 5 * n;
            *run = Run {
                score: word(at),
                course: bytes[at + 4],
            };
        }
        if top.windows(2).any(|pair| pair[0].score < pair[1].score) {
            return None;
        }
        // A run ended on a course there is, and a place nobody has taken
        // is all zero.
        let real = |run: &Run| match run.score {
            0 => run.course == 0,
            _ => (1..=COURSES).contains(&run.course),
        };
        if !top.iter().all(real) {
            return None;
        }
        Some(Self {
            top,
            cleared: word(LEN - 4),
            stored: true,
        })
    }

    /// Put a finished run where it belongs: the place it took, the best
    /// being 0, or nothing when it earned nothing or less than every run
    /// in a full list. Of two runs that earned the same the older stays
    /// ahead.
    pub fn enter(&mut self, run: Run) -> Option<usize> {
        if run.score == 0 {
            return None;
        }
        let place = self.top.iter().position(|kept| run.score > kept.score)?;
        self.top.copy_within(place..KEEP - 1, place + 1);
        self.top[place] = run;
        Some(place)
    }

    /// Take the run at `place` off the list: those after it move up.
    pub fn remove(&mut self, place: usize) {
        self.top.copy_within(place + 1.., place);
        self.top[KEEP - 1] = Run::default();
    }

    /// The runs that have a score.
    pub fn runs(&self) -> &[Run] {
        let n = self.top.iter().take_while(|run| run.score > 0).count();
        &self.top[..n]
    }
}
