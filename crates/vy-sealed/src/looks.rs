//! The client's four fixed looks for sealed text (SPEC-K.2.4, beslut 35):
//! the role `ui`, with `emoji` for what it lacks, weight 400, at 14, 16,
//! 20 or 24 logical pixels. No font, size or weight a page chose ever lays
//! a sealed text out: a font decides how text becomes glyphs, and with a
//! page's own font a height could answer whether a word is there
//! (granskning 0111, fynd 3).

use vy_abi::{font, sealed};
use vy_render::text::TextEngine;

/// `look` as a page gives it, if it is one of the four.
pub fn look_of(look: i32) -> Option<u8> {
    u8::try_from(look)
        .ok()
        .filter(|l| usize::from(*l) < sealed::LOOK_SIZES.len())
}

/// The width a letter is laid out at for `w` (SPEC-K.2.4): a finite
/// number from 192 to 16 384, rounded down to a multiple of 64.
pub fn width_of(w: f32) -> Option<i32> {
    if !w.is_finite() || !(sealed::MIN_WIDTH..=sealed::MAX_WIDTH).contains(&w) {
        return None;
    }
    let step = sealed::WIDTH_STEP;
    Some((w as i32 / step) * step)
}

/// A text engine of the client's own, with one style per fixed look. It
/// is never given a page's styles, so nothing a page registers can change
/// a height.
pub struct Looks {
    engine: TextEngine,
    styles: [u16; 4],
}

impl Default for Looks {
    fn default() -> Self {
        Self::new()
    }
}

impl Looks {
    /// The engine with the four looks.
    pub fn new() -> Looks {
        let mut engine = TextEngine::new();
        let styles = sealed::LOOK_SIZES.map(|px| {
            engine
                .style(font::UI, px, sealed::LOOK_WEIGHT, 0x0000_00FF)
                .expect("the ui role at a size in range")
        });
        Looks { engine, styles }
    }

    /// The size of `look` in logical pixels.
    pub fn size_px(look: u8) -> f32 {
        sealed::LOOK_SIZES[usize::from(look)]
    }

    /// The height of `text` laid out in `look` at `width` logical pixels,
    /// as `dl_text` would lay it out (SPEC-6.4.3).
    pub fn height(&mut self, look: u8, width: i32, text: &str) -> f32 {
        let style = self.styles[usize::from(look)];
        self.engine
            .measure(style, width as f32, text)
            .map(|size| size.h)
            .unwrap_or(0.0)
    }

    /// The y of the line where `byte` begins in `text`, laid out in `look`
    /// at `width`: the height of what comes before it, less the line it
    /// stands on. A search hit is shown at it (SPEC-K.2.9).
    pub fn y_of(&mut self, look: u8, width: i32, text: &str, byte: usize) -> f32 {
        let mut at = byte.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        if at == 0 {
            return 0.0;
        }
        let line = Self::size_px(look) * vy_render::text::LINE_HEIGHT_FACTOR;
        (self.height(look, width, &text[..at]) - line).max(0.0)
    }

    /// Where each of `offsets` lies in `text` laid out in `look` at
    /// `width`: its x and its line (SPEC-K.3.1, SPEC-K.3.2).
    pub fn places(
        &mut self,
        look: u8,
        width: f32,
        text: &str,
        offsets: &[usize],
    ) -> Vec<(f32, usize)> {
        let style = self.styles[usize::from(look)];
        self.engine
            .places(style, width, text, offsets)
            .unwrap_or_default()
    }

    /// The byte in `text`, laid out in `look` at `width`, nearest `at`
    /// from the letter's top left: where the user presses or drags in it
    /// (SPEC-K.4.3).
    pub fn offset_at(&mut self, look: u8, width: i32, text: &str, at: (f32, f32)) -> usize {
        let style = self.styles[usize::from(look)];
        self.engine
            .offset_at(style, width as f32, text, at)
            .unwrap_or(0)
    }

    /// The engine and the style of `look`, for the one that draws: the
    /// window's renderer lays a `LETTER` out with them (SPEC-K.3.1).
    pub fn engine(&mut self, look: u8) -> (&mut TextEngine, u16) {
        (&mut self.engine, self.styles[usize::from(look)])
    }
}
