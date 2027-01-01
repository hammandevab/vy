//! What lies over a game's picture while one plays: gauges for life and
//! breath, the keys and what they do, and a soft dark behind words that are
//! to be read against anything. All of it is drawn with rectangles and text,
//! so it looks the same everywhere: a gauge is a handful of operations, a shade one for every five pixels.
//!
//! ```
//! use vy_sdk::hud::Gauge;
//!
//! let mut life = Gauge::default();
//! life.goes(1.0, 0.016);
//! // Struck: the bar drops at once, and what was lost stays a while as a
//! // pale trail, so that one sees how much it was.
//! life.goes(0.6, 0.016);
//! assert_eq!(life.is(), 0.6);
//! assert!(life.trail() > 0.99);
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::api::text_measure;
use crate::frame::{Frame, Path};
use crate::sem::Role;
use crate::{Color, Rect, StyleId, VyError};

/// How long what was lost stands before it goes, seconds, and how much of
/// the gauge goes a second then.
const STANDS: f32 = 0.55;
const GOES: f32 = 0.7;
/// How quickly it fills: what is won comes gently.
const FILLS: f32 = 1.6;

/// A gauge from 0 to 1: it drops at once and says how much it dropped.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gauge {
    is: f32,
    trail: f32,
    /// Seconds since it dropped last.
    since: f32,
    begun: bool,
}

impl Gauge {
    /// It is `to` now, `dt` seconds after it was told last. The first time
    /// it is there at once.
    pub fn goes(&mut self, to: f32, dt: f32) {
        let to = if to.is_finite() {
            to.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dt = if dt.is_finite() {
            dt.clamp(0.0, 0.25)
        } else {
            0.0
        };
        if !self.begun {
            (self.is, self.trail, self.begun) = (to, to, true);
            return;
        }
        if to < self.is {
            self.since = 0.0;
            self.is = to;
        } else {
            self.is = (self.is + FILLS * dt).min(to);
        }
        self.since += dt;
        if self.since > STANDS {
            self.trail -= GOES * dt;
        }
        self.trail = self.trail.max(self.is);
    }

    /// How full it is.
    pub fn is(&self) -> f32 {
        self.is
    }

    /// How far the pale trail goes: what it was a moment ago.
    pub fn trail(&self) -> f32 {
        self.trail
    }

    /// It begins anew: the next [`Gauge::goes`] is there at once.
    pub fn forgets(&mut self) {
        *self = Self::default();
    }

    /// Draws it in `r` with `ink`, on a dark bed that is a little larger.
    /// `name` is what it is a gauge of, for one who does not see it.
    pub fn draw(&self, f: &mut Frame, r: Rect, ink: Color, name: &str) -> Result<(), VyError> {
        let round = 0.5 * r.h;
        f.rect(
            r.inset(-2.0),
            round + 2.0,
            Color::rgba(0x08, 0x0C, 0x0C, 0xB4),
        )?;
        // Less than its own height would be no bar but a dot of another shape.
        let long = |share: f32| (share * r.w).max(r.h);
        if self.trail > self.is + 0.002 {
            let r = Rect::new(r.x, r.y, long(self.trail), r.h);
            f.rect(r, round, Color::rgba(0xFF, 0xE9, 0xC8, 0xB0))?;
        }
        if self.is > 0.0 {
            let r = Rect::new(r.x, r.y, long(self.is), r.h);
            f.rect(r, round, ink)?;
            if r.h >= 6.0 {
                // Light from above, as on anything that is round.
                let top = Rect::new(r.x + round, r.y + 0.14 * r.h, r.w - r.h, 0.26 * r.h);
                f.rect(top, 0.5 * top.h, Color::rgba(0xFF, 0xFF, 0xFF, 0x3C))?;
            }
        }
        let said = alloc::format!("{name}: {} procent", percent(self.is));
        f.sem.node(Role::Progress, r, &said)?;
        Ok(())
    }
}

/// Whole hundredths: what there is a little of is never said to be nothing.
fn percent(share: f32) -> i32 {
    let whole = (100.0 * share + 0.5) as i32;
    if share > 0.0 {
        whole.max(1)
    } else {
        0
    }
}

/// From where a [`shade`] comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The left edge.
    Left,
    /// The upper edge.
    Top,
    /// The lower edge.
    Bottom,
}

/// How long a step of a shade is, about, in logical pixels.
const STEP: f32 = 5.0;

/// A shade over `r`, `ink` with its own alpha at the edge and nothing at the
/// other side: for words that are to be read against any picture. `dpr` is
/// the window's: each step ends on a pixel, or a line would show between two.
pub fn shade(f: &mut Frame, r: Rect, from: Side, ink: Color, dpr: f32) -> Result<(), VyError> {
    let most = (ink.as_i32() & 0xFF) as f32;
    let long = if from == Side::Left { r.w } else { r.h };
    let dpr = if dpr > 0.0 { dpr } else { 1.0 };
    // However long it is there are no more than so many.
    let step = crate::math::floor(STEP.max(long / 200.0) * dpr + 0.5).max(1.0) / dpr;
    let mut at = 0.0;
    while at < long {
        let step = step.min(long - at);
        // Gone softly: it is thinnest long before it ends.
        let u = 1.0 - (at + 0.5 * step) / long;
        let much = most * u * u * (1.5 - 0.5 * u);
        if much < 0.5 {
            break;
        }
        let one = match from {
            Side::Left => Rect::new(r.x + at, r.y, step, r.h),
            Side::Top => Rect::new(r.x, r.y + at, r.w, step),
            Side::Bottom => Rect::new(r.x, r.bottom() - at - step, r.w, step),
        };
        f.rect(one, 0.0, ink.with_alpha((much + 0.5) as u8))?;
        at += step;
    }
    Ok(())
}

/// A line of text about `mid`, on a dark that goes over into the picture at
/// both ends. Its height with the dark is given back.
pub fn band(
    f: &mut Frame,
    (mid, most): (f32, f32),
    y: f32,
    style: StyleId,
    text: &str,
) -> Result<f32, VyError> {
    let size = text_measure(style, most, text)?;
    let high = size.h + 12.0;
    for k in 0..8_u8 {
        let half = 0.5 * size.w + 6.0 + 11.0 * f32::from(k);
        let r = Rect::new(mid - half, y, 2.0 * half, high);
        f.rect(r, 0.5 * high, Color::rgba(0x08, 0x0E, 0x0E, 0x1E))?;
    }
    let r = Rect::new(mid - 0.5 * size.w, y + 6.0, size.w, size.h);
    f.text(r.x, r.y, most, style, text)?;
    f.sem.node(Role::Text, r, text)?;
    Ok(high)
}

/// How the rows of [`keys`] look: the letter on a key, and what it does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caps {
    /// The letter on the key.
    pub key: StyleId,
    /// What the key does.
    pub does: StyleId,
    /// The rows are about the middle of the width, and not from its left.
    pub centred: bool,
}

/// Rows of keys and what each does, within `r.w`, from the top of `r` and
/// down. How high they are is given back; with `draws` false that is all.
pub fn keys(
    f: &mut Frame,
    r: Rect,
    caps: &Caps,
    all: &[(String, &str)],
    draws: bool,
) -> Result<f32, VyError> {
    let widths = all
        .iter()
        .map(|(key, does)| {
            let cap = text_measure(caps.key, 0.0, key)?.w + 2.0 * PAD;
            let cap = cap.max(CAP);
            Ok((cap, cap + GAP + text_measure(caps.does, 0.0, does)?.w))
        })
        .collect::<Result<Vec<_>, VyError>>()?;
    let (mut y, mut k) = (r.y, 0);
    while k < all.len() {
        // As many as there is room for, and one at least.
        let mut wide = widths[k].1;
        let mut n = 1;
        while let Some(more) = widths.get(k + n) {
            if wide + BETWEEN + more.1 > r.w {
                break;
            }
            wide += BETWEEN + more.1;
            n += 1;
        }
        let mut x = if caps.centred {
            r.x + 0.5 * (r.w - wide)
        } else {
            r.x
        };
        for ((key, does), (cap, whole)) in all[k..].iter().zip(&widths[k..]).take(n) {
            if draws {
                one_key(f, (x, y), caps, (key, *cap), does)?;
            }
            x += whole + BETWEEN;
        }
        k += n;
        y += ROW;
    }
    Ok(y - r.y)
}

/// The padding in a key, between it and its word, and between two; the least
/// a key is wide, how high it is, and how far down the next row is.
const PAD: f32 = 7.0;
const GAP: f32 = 7.0;
const BETWEEN: f32 = 18.0;
const CAP: f32 = 24.0;
const HIGH: f32 = 22.0;
const ROW: f32 = 30.0;

fn one_key(
    f: &mut Frame,
    (x, y): (f32, f32),
    caps: &Caps,
    (key, cap): (&str, f32),
    does: &str,
) -> Result<(), VyError> {
    // The side of the key, its edge, and its top.
    f.rect(
        Rect::new(x, y + 2.0, cap, HIGH),
        5.0,
        Color::rgba(0x05, 0x08, 0x08, 0xC8),
    )?;
    f.rect(
        Rect::new(x, y, cap, HIGH),
        5.0,
        Color::rgb(0x8E, 0x92, 0x88),
    )?;
    let top = Rect::new(x, y, cap, HIGH).inset(1.0);
    f.rect(top, 4.0, Color::rgb(0x23, 0x2B, 0x29))?;
    f.text_centred(top, caps.key, key)?;
    let size = text_measure(caps.does, 0.0, does)?;
    let at = Rect::new(x + cap + GAP, y + 0.5 * (HIGH - size.h), size.w, size.h);
    f.text(at.x, at.y, 0.0, caps.does, does)?;
    let all = Rect::new(x, y, at.right() - x, HIGH);
    f.sem
        .node(Role::Text, all, &alloc::format!("{does}: {key}"))?;
    Ok(())
}

/// Four corners about the middle `(x, y)`: what the eye is on.
pub fn corners(
    f: &mut Frame,
    (x, y): (f32, f32),
    (wide, high): (f32, f32),
    ink: Color,
) -> Result<(), VyError> {
    let long = 0.32 * wide.min(high);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (cx, cy) = (x + sx * wide, y + sy * high);
        let mut p = Path::new();
        p.move_to(cx - sx * long, cy)
            .line_to(cx, cy)
            .line_to(cx, cy - sy * long);
        f.path(&p, Color::rgba(0x08, 0x0C, 0x0C, 0x60), 4.0)?;
        f.path(&p, ink, 1.8)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "hud_tests.rs"]
mod tests;
