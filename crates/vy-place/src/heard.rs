//! What is heard at a place: the wind and the trees in it, the brook, the birds
//! or the owl, the fire indoors, the ice, and steps that sound of what one
//! walks on. All of it is in two files the smithy makes from the recipe's
//! `[ljud]` (`smide/platsljud.py`): what there is and where, and the sounds
//! themselves, each a part of one file.
//!
//! ```no_run
//! # use vy_place::{Foot, Heard, Place};
//! # use vy_sdk::prelude::*;
//! # fn page(place: &Place, eye: [f32; 3], way: [f32; 3], feet: &[Foot]) -> Result<(), VyError> {
//! let mut heard = Heard::new(ResourceId(41)); // once; the number the smithy says
//! heard.frame(vy_sdk::now_ms(), (eye, way), place, feet)?; // every frame
//! # Ok(())
//! # }
//! ```
//!
//! No two birds sing alike: which of its takes a sound is, how high and how
//! loud, where it comes from and when the next one does are drawn anew each
//! time, from the same numbers on every machine.

use alloc::vec::Vec;

use super::{number, word, Place};
use vy_sdk::error::VyError;
use vy_sdk::math::{cos, sin, sqrt};
use vy_sdk::once::Takes;
use vy_sdk::prelude::ResourceId;
use vy_sdk::res;
use vy_sdk::sound::{Bus, Clip, Desk, Echo, Listener, Voice};
use vy_sdk::space::{chance, TAU, V3};

/// The kinds of sound in the order of `BITAR` in `smide/platsljud.py`.
const WIND: usize = 0;
const TREES: usize = 1;
const FIRE: usize = 4;
const TIT: usize = 5;
const SINGER: usize = 6;
const PECKER: usize = 7;
const RAVEN: usize = 8;
const OWL: usize = 9;
const ICE: usize = 10;
/// The first of the steps; what one walks on is counted from here.
const STEPS: usize = 11;
const KINDS: usize = STEPS + 7;

/// How strong each part is, as the recipe says: the wind, the trees, water,
/// birds, the owl, fire, ice and steps.
const LOUD: usize = 8;

/// The names the lasting sounds have on the desk: the page's own are below.
const NAMES: u32 = 7_000;
/// How many of the places a brook is heard from sound at once.
const NEAREST: usize = 3;

/// A foot that came down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foot {
    /// Where, in the world.
    pub at: V3,
    /// How hard, 0 to 1: a walk is half of a run.
    pub hard: f32,
}

/// What is about the one who hears, for a page whose place is not a [`Place`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Around {
    /// Under a roof: the world is heard through the walls.
    pub roof: bool,
    /// How hard it blows, 1 an evening by the sea.
    pub wind: f32,
}

/// Somewhere a sound comes from: which kind, how strong, and how far it is heard.
#[derive(Clone, Copy, Debug)]
struct Source {
    kind: usize,
    at: V3,
    loud: f32,
    near: f32,
    far: f32,
}

/// One that calls now and then: where from, how many times more, and when next.
#[derive(Clone, Copy, Debug, Default)]
struct Caller {
    at: V3,
    left: u32,
    next: i64,
    take: u32,
    kind: usize,
}

/// The sounds of a place, and a desk of their own for a page that has none.
pub struct Heard {
    first: u16,
    open: bool,
    clip: Clip,
    /// Where in the file each take of each kind is: from which sample, and how many.
    parts: [Vec<(u32, u32)>; KINDS],
    loud: [f32; LOUD],
    sources: Vec<Source>,
    /// What one walks on: how wide the map is, a square's side, and a kind each.
    half: f32,
    cell: f32,
    across: usize,
    under: Vec<u8>,
    callers: [Caller; 4],
    takes: Takes,
    nth: u32,
    /// How much of the outdoors is heard: less under a roof.
    outside: f32,
    last: Option<i64>,
    /// The page's own sounds can go to it too.
    pub desk: Desk,
}

impl Heard {
    /// Those of the two files from `first` on, `ljud.bin` and `ljud.qoa`.
    pub fn new(first: ResourceId) -> Self {
        Heard {
            first: first.0,
            open: false,
            clip: Clip::default(),
            parts: Default::default(),
            loud: [0.0; LOUD],
            sources: Vec::new(),
            half: 0.0,
            cell: 1.0,
            across: 0,
            under: Vec::new(),
            callers: [Caller::default(); 4],
            takes: Takes::default(),
            nth: 0,
            outside: 1.0,
            last: None,
            desk: Desk::new(),
        }
    }

    fn opens(&mut self) {
        if self.open {
            return;
        }
        self.open = true;
        // A page without the files is a silent one, and no broken one.
        let Ok(b) = res::read(ResourceId(self.first)) else {
            return;
        };
        self.clip = Clip::open(ResourceId(self.first + 1)).unwrap_or_default();
        self.reads(&b);
    }

    fn reads(&mut self, b: &[u8]) {
        if b.get(..4) != Some(b"LJU1") {
            return;
        }
        let n = |k: usize| number(b, 4 * k);
        (self.half, self.cell) = (n(1), n(2).max(0.1));
        self.across = word(b, 12).min(1_024) as usize;
        self.loud = core::array::from_fn(|k| n(4 + k).clamp(0.0, 1.0));
        let mut at = 16 + 4 * LOUD;
        for b in b
            .get(at + 4..)
            .unwrap_or_default()
            .chunks_exact(12)
            .take(word(b, at) as usize)
        {
            if let Some(takes) = self.parts.get_mut(word(b, 0) as usize) {
                takes.push((word(b, 4), word(b, 8)));
            }
        }
        at += 4 + 12 * word(b, at) as usize;
        for b in b
            .get(at + 4..)
            .unwrap_or_default()
            .chunks_exact(28)
            .take(word(b, at) as usize)
        {
            let n = |k: usize| number(b, 4 * k);
            self.sources.push(Source {
                kind: word(b, 0) as usize,
                at: [n(1), n(2), n(3)],
                loud: n(4),
                near: n(5),
                far: n(6),
            });
        }
        at += 4 + 28 * word(b, at) as usize;
        let under = b.get(at..).unwrap_or_default();
        self.under = under
            .get(..self.across * self.across)
            .unwrap_or_default()
            .into();
    }

    /// What one walks on at `p`: a kind of step, counted from the first.
    fn floor(&self, p: V3) -> usize {
        let k = |v: f32| ((v + self.half) / self.cell).max(0.0) as usize;
        let (i, j) = (k(p[0]), k(p[2]));
        let k = if i < self.across && j < self.across {
            self.under.get(j * self.across + i)
        } else {
            None
        };
        usize::from(k.copied().unwrap_or(0)).min(KINDS - STEPS - 1)
    }

    /// Take `k` of a kind, or nothing when the file has none.
    fn voice(&self, kind: usize, k: u32) -> Option<Voice> {
        let takes = self.parts.get(kind)?;
        let (from, samples) = *takes.get(k as usize % takes.len().max(1))?;
        Some(Voice::new(self.clip).part(from, samples))
    }

    /// A number 0 to 1, another each time.
    fn draw(&mut self) -> f32 {
        self.nth = self.nth.wrapping_add(1);
        chance(self.nth, 17, 91)
    }

    /// A frame of it, for a page that has no other sounds: who hears is at the
    /// first of `ears` and looks the way of the second.
    pub fn frame(
        &mut self,
        now: i64,
        ears: (V3, V3),
        place: &Place,
        feet: &[Foot],
    ) -> Result<(), VyError> {
        let mut desk = core::mem::take(&mut self.desk);
        desk.frame(now);
        let around = Around {
            roof: place.ceiling(ears.0).is_some_and(|y| ears.0[1] < y),
            wind: place.light().wind,
        };
        self.plays(&mut desk, now, ears, around, feet);
        let sent = desk.send();
        self.desk = desk;
        match sent {
            // It begins with the first press of a key.
            Err(VyError::Gesture) => Ok(()),
            other => other,
        }
    }

    /// The same on a desk of the page's own, which the page sends.
    pub fn plays(
        &mut self,
        desk: &mut Desk,
        now: i64,
        (ear, way): (V3, V3),
        around: Around,
        feet: &[Foot],
    ) {
        self.opens();
        desk.listener = Listener {
            at: ear,
            forward: way,
            up: [0.0, 1.0, 0.0],
        };
        let dt = self
            .last
            .map_or(0.0, |l| (now - l).clamp(0, 200) as f32 * 0.001);
        self.last = Some(now);
        self.outside += (if around.roof { 0.0 } else { 1.0 } - self.outside) * (5.0 * dt).min(1.0);
        desk.echo = Echo {
            decay_ms: 420.0 + 900.0 * self.outside,
            damp: 0.5 + 0.2 * self.outside,
        };
        self.lasts(desk, now, ear, around.wind);
        self.calls(desk, now, ear);
        for foot in feet {
            let kind = STEPS + self.floor(foot.at);
            let count = self.parts.get(kind).map_or(0, Vec::len) as u32;
            let (take, pitch) = self.takes.next(kind as u32, count);
            let loud = self.loud[7] * (0.35 + 0.65 * foot.hard.clamp(0.0, 1.0));
            let other = 0.85 + 0.30 * self.draw();
            if let Some(v) = self.voice(kind, take) {
                let v = v.strength((loud * other).min(1.0)).pitch(pitch);
                let v = v.echo(0.10 - 0.06 * self.outside).bus(WORLD);
                // (Whole as far off as an eye is that goes behind him.)
                desk.shot(v.at(foot.at).reach(4.0, 40.0));
            }
        }
    }

    /// What goes on all the time: the wind, the trees, water and fire.
    fn lasts(&mut self, desk: &mut Desk, now: i64, ear: V3, wind: f32) {
        let t = (now.rem_euclid(3_600_000)) as f32 * 0.001;
        // The gusts come and go with no beat to them: three waves whose lengths
        // never fit in one another.
        let gust =
            0.62 + 0.20 * sin(0.113 * t) + 0.13 * sin(0.271 * t + 1.7) + 0.05 * sin(0.77 * t);
        let much = (0.45 + 0.55 * wind.clamp(0.0, 1.5)) * gust;
        let out = self.outside;
        for (kind, part) in [(WIND, 0), (TREES, 1)] {
            // Each take on a side of its own, and as long as no other: what is
            // heard is never twice the same.
            for side in 0..2u32 {
                let loud = self.loud[part] * much * (0.35 + 0.65 * out);
                let sway = 0.8 + 0.2 * sin(0.19 * t + 2.0 * side as f32 + kind as f32);
                let Some(v) = self.voice(kind, side) else {
                    continue;
                };
                let pan = if side == 0 { -0.75 } else { 0.75 };
                let v = v.looped().pan(pan).strength((loud * sway).min(1.0));
                let v = v.muffle(0.7 * (1.0 - out)).bus(WORLD).priority(90);
                desk.hold(NAMES + 2 * kind as u32 + side, v);
            }
        }
        // Of all the places a brook is heard from, those nearest.
        let off = |s: &Source| {
            let d = [0, 1, 2].map(|k| s.at[k] - ear[k]);
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
        };
        let mut near: [Option<(f32, usize)>; NEAREST] = [None; NEAREST];
        for (k, s) in self
            .sources
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind != ICE)
        {
            let d = off(s);
            if d > s.far * s.far {
                continue;
            }
            if let Some(i) = near.iter().position(|n| n.is_none_or(|n| d < n.0)) {
                near[i..].rotate_right(1);
                near[i] = Some((d, k));
            }
        }
        for (_, k) in near.iter().flatten() {
            let s = self.sources[*k];
            let indoors = s.kind == FIRE;
            let loud = s.loud * self.loud[if indoors { 5 } else { 2 }];
            // A fire is heard from outside through its walls.
            let dull = if indoors { out } else { 1.0 - out };
            // Each begins at its own place in the round: one brook, not three.
            let Some(v) = self.voice(s.kind, 0) else {
                continue;
            };
            let v = v.looped().pitch(0.94 + 0.12 * chance(*k as u32, 3, 5));
            let v = v.at(s.at).reach(s.near, s.far).strength(loud);
            let v = v.muffle(0.75 * dull).echo(0.05).bus(WORLD);
            desk.hold(NAMES + 100 + *k as u32, v);
        }
    }

    /// What calls now and then: birds by day, the owl by night, and the ice.
    fn calls(&mut self, desk: &mut Desk, now: i64, ear: V3) {
        for who in 0..self.callers.len() {
            let mut c = self.callers[who];
            if c.next == 0 {
                // Not all at once when the page opens.
                c.next = now + 2_500 + (9_000.0 * self.draw()) as i64 + 4_000 * who as i64;
                self.callers[who] = c;
                continue;
            }
            if now < c.next {
                continue;
            }
            if c.left == 0 {
                c = self.comes(who, ear);
            }
            let (loud, far) = match c.kind {
                OWL => (self.loud[4], 190.0),
                ICE => (self.loud[6], 160.0),
                RAVEN => (0.9 * self.loud[3], 170.0),
                PECKER => (0.9 * self.loud[3], 120.0),
                _ => (self.loud[3], 75.0),
            };
            let (d, e, f) = (self.draw(), self.draw(), self.draw());
            if let Some(v) = self.voice(c.kind, c.take).filter(|_| loud > 0.0) {
                let v = v.strength(loud * (0.65 + 0.35 * d)).pitch(0.95 + 0.10 * e);
                let v = v.at(c.at).reach(9.0, far).echo(0.22);
                let v = v.muffle(0.65 * (1.0 - self.outside)).bus(WORLD);
                desk.shot(v.priority(80));
            }
            c.left = c.left.saturating_sub(1);
            // The same one again in a while, or another after a longer one.
            let (again, other) = match c.kind {
                OWL => (11_000.0, 48_000.0),
                ICE => (6_000.0, 24_000.0),
                RAVEN => (5_000.0, 40_000.0),
                PECKER => (7_000.0, 45_000.0),
                _ => (3_600.0, 11_000.0),
            };
            let wait = if c.left > 0 { again } else { other };
            c.next = now + (wait * (0.7 + 0.9 * f)) as i64;
            // One that sings goes on with its own song, mostly.
            if f > 0.7 {
                c.take = c.take.wrapping_add(1);
            }
            self.callers[who] = c;
        }
    }

    /// Who calls next in place `who`, where from and how many times.
    fn comes(&mut self, who: usize, ear: V3) -> Caller {
        let has = |kind: usize| self.parts[kind].len() as u32;
        // Two that sing, one that is seldom heard, and the ice.
        let sorts: [[usize; 2]; 4] = [[SINGER, TIT], [TIT, SINGER], [PECKER, RAVEN], [ICE, ICE]];
        let pair = sorts[who];
        let pair = if has(OWL) > 0 && who < 2 {
            [OWL, OWL]
        } else {
            pair
        };
        let (a, b, d, e, f) = (
            self.draw(),
            self.draw(),
            self.draw(),
            self.draw(),
            self.draw(),
        );
        let pick = usize::from(a > 0.6);
        let kind = [pair[pick], pair[1 - pick]]
            .into_iter()
            .find(|k| !self.parts[*k].is_empty())
            .unwrap_or(pair[0]);
        // The owl is one, far off: the second place for it keeps still.
        let silent = kind == OWL && who == 1;
        let from = self.sources.iter().filter(|s| s.kind == ICE);
        let (off, up) = match kind {
            OWL => (70.0 + 40.0 * b, 12.0),
            RAVEN => (55.0 + 50.0 * b, 35.0),
            PECKER => (35.0 + 30.0 * b, 9.0),
            _ => (11.0 + 24.0 * b * sqrt(b), 5.0 + 5.0 * f),
        };
        let round = TAU * d;
        let mut at = [
            ear[0] + off * sin(round),
            ear[1] + up,
            ear[2] + off * cos(round),
        ];
        if kind == ICE {
            let many = from.clone().count().max(1);
            if let Some(s) = from.clone().nth((d * many as f32) as usize % many) {
                at = s.at;
            }
        }
        Caller {
            at,
            left: if silent {
                1
            } else {
                1 + (e * if kind == ICE { 2.0 } else { 5.0 }) as u32
            },
            next: 0,
            take: (16.0 * f) as u32,
            kind: if silent { ICE } else { kind },
        }
    }
}

/// What the world's sounds go through: a page can turn them down with its own.
const WORLD: Bus = Bus(0);

#[cfg(test)]
mod tests {
    use super::*;

    /// A file with two takes of a step on snow and one of a step on boards, a
    /// brook, and a map of two by two squares of a metre: snow, and boards in
    /// the south east.
    fn file() -> Vec<u8> {
        let mut b = b"LJU1".to_vec();
        for v in [1.0f32, 1.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&2u32.to_le_bytes());
        for v in [0.5f32, 0.4, 0.8, 0.6, 0.0, 0.7, 0.0, 2.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for v in [
            3u32, 11, 0, 5_120, 11, 5_120, 5_000, 14, 10_240, 4_000, 1, 2,
        ] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for v in [3.0f32, 0.2, -4.0, 0.9, 1.5, 30.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[0, 3, 0, 0]);
        b
    }

    #[test]
    fn a_step_sounds_of_what_is_under_it() {
        let mut h = Heard::new(ResourceId(1));
        h.reads(&file());
        assert_eq!(h.loud[7], 1.0, "no louder than it can be");
        assert_eq!(h.parts[STEPS], [(0, 5_120), (5_120, 5_000)]);
        assert_eq!(h.floor([0.5, 0.0, -0.5]), 3);
        for p in [[-0.5, 0.0, -0.5], [0.5, 0.0, 0.5], [9.0, 0.0, 0.0]] {
            assert_eq!(h.floor(p), 0, "{p:?}");
        }
        let s = h.sources[0];
        assert_eq!((s.kind, s.at, s.far), (2, [3.0, 0.2, -4.0], 30.0));
        // What the file has none of is not heard, and nothing breaks of it.
        assert!(h.voice(OWL, 0).is_none() && h.voice(STEPS + 3, 7).is_some());
    }

    #[test]
    fn a_file_cut_short_is_a_silent_one() {
        let all = file();
        for end in 0..all.len() {
            let mut h = Heard::new(ResourceId(1));
            h.reads(&all[..end]);
            assert_eq!(h.floor([0.5, 0.0, 0.5]), 0);
        }
    }

    #[test]
    fn who_sings_sits_somewhere_about_and_not_in_the_ear() {
        let mut h = Heard::new(ResourceId(1));
        h.reads(&file());
        h.parts[TIT] = alloc::vec![(0, 9)];
        let mut places = Vec::new();
        for _ in 0..50 {
            let c = h.comes(0, [1.0, 2.0, 3.0]);
            let d = sqrt((c.at[0] - 1.0) * (c.at[0] - 1.0) + (c.at[2] - 3.0) * (c.at[2] - 3.0));
            assert!(c.kind == TIT && (10.0..36.0).contains(&d) && c.left > 0);
            places.push(c.at);
        }
        places.dedup();
        assert_eq!(places.len(), 50);
    }
}
