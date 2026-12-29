//! Whether a frame has room for itself: texts over each other, texts out of
//! the window, and what is to be pressed too small or too close. What a
//! person sees at once and a test of rules never does.

use super::{MockHost, Op, SemNode};
use crate::app::Window;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use vy_abi::role;

/// Left, top, right, bottom.
type Box4 = [f32; 4];

/// The roles of what a person presses.
const PRESSED: [i32; 8] = [
    role::LINK,
    role::BUTTON,
    role::TEXTBOX,
    role::CHECKBOX,
    role::RADIO,
    role::SLIDER,
    role::MENUITEM,
    role::TAB,
];

/// The part two have in common, if it is more than a pixel each way.
fn common(a: Box4, b: Box4) -> Option<Box4> {
    let c = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    (c[2] - c[0] > 1.0 && c[3] - c[1] > 1.0).then_some(c)
}

fn within(a: Box4, b: Box4) -> bool {
    a[0] >= b[0] - 1.0 && a[1] >= b[1] - 1.0 && a[2] <= b[2] + 1.0 && a[3] <= b[3] + 1.0
}

fn of(n: &SemNode) -> Box4 {
    [n.x, n.y, n.x + n.w, n.y + n.h]
}

impl MockHost {
    /// What is in the way in the last frame, in `window`, each as a line to
    /// read; empty when all has room. `least` is how high and wide what one
    /// presses is to be, 0 for any size: a finger wants 44, and never less
    /// than 24.
    ///
    /// A text is found when it lies over another, crosses the edge of
    /// something to press, or goes out of the window. The mock's letters are
    /// wider than the client's, so what has room here has it there, and in a
    /// language with longer words as well. A text under a rectangle that
    /// covers it whole and lets a quarter or less through is taken as hidden,
    /// and one inside a clip is what is left of it there. The tree says
    /// nothing of clips: of what is pressed in a list that rolls, look at the
    /// lines yourself.
    ///
    /// ```ignore
    /// for (w, h) in [(1280.0, 800.0), (844.0, 390.0), (390.0, 844.0)] {
    ///     page.resize(window(w, h));
    ///     mock::run_frame(&mut page, 16).unwrap();
    ///     let bad = mock::with(|m| m.crowds(window(w, h), 24.0));
    ///     assert!(bad.is_empty(), "{w} by {h}: {bad:#?}");
    /// }
    /// ```
    pub fn crowds(&self, window: Window, least: f32) -> Vec<String> {
        let whole = [0.0, 0.0, window.width, window.height];
        let mut texts: Vec<(Box4, &str)> = Vec::new();
        let mut clips: Vec<Box4> = Vec::new();
        for op in self.frame_ops() {
            match op {
                Op::Text {
                    x,
                    y,
                    max_w,
                    style_id,
                    text,
                } => {
                    let Some(style) = self.style(*style_id) else {
                        continue;
                    };
                    let (w, h) = self.measure(style, *max_w, text);
                    let mut at = [*x, *y, x + w, y + h];
                    if let Some(clip) = clips.last() {
                        match common(at, *clip) {
                            Some(left) => at = left,
                            None => continue,
                        }
                    }
                    if !text.trim().is_empty() {
                        texts.push((at, text));
                    }
                }
                Op::ClipPush { x, y, w, h, .. } => {
                    let c = [*x, *y, x + w, y + h];
                    let c = clips
                        .last()
                        .map_or(c, |o| common(*o, c).unwrap_or([0.0; 4]));
                    clips.push(c);
                }
                Op::ClipPop => {
                    clips.pop();
                }
                Op::Rect {
                    x, y, w, h, color, ..
                } if color & 0xFF >= 0xC0 => {
                    let over = [*x, *y, x + w, y + h];
                    texts.retain(|t| !within(t.0, over));
                }
                _ => {}
            }
        }
        let mut said = Vec::new();
        for (k, (a, text)) in texts.iter().enumerate() {
            if !within(*a, whole) {
                said.push(format!("{text:?} goes out of the window: {a:.0?}"));
            }
            for (b, other) in &texts[..k] {
                if let Some(c) = common(*a, *b) {
                    said.push(format!(
                        "{other:?} and {text:?} lie over each other: {c:.0?}"
                    ));
                }
            }
        }
        let pressed: Vec<&SemNode> = self
            .sem
            .iter()
            // One that is rolled out of sight is nowhere to press.
            .filter(|n| PRESSED.contains(&n.role) && common(of(n), whole).is_some())
            .collect();
        for (k, a) in pressed.iter().enumerate() {
            let at = of(a);
            if !within(at, whole) {
                said.push(format!("{:?} goes out of the window: {at:.0?}", a.text));
            }
            if a.w + 0.01 < least || a.h + 0.01 < least {
                said.push(format!(
                    "{:?} is {:.0} by {:.0}, less than {least:.0}",
                    a.text, a.w, a.h
                ));
            }
            for b in &pressed[..k] {
                if let Some(c) = common(at, of(b)) {
                    said.push(format!(
                        "{:?} and {:?} are pressed in the same place: {c:.0?}",
                        b.text, a.text
                    ));
                }
            }
            for (t, text) in &texts {
                if common(at, *t).is_some() && !within(*t, at) {
                    said.push(format!(
                        "{text:?} crosses the edge of {:?}: {t:.0?}",
                        a.text
                    ));
                }
            }
        }
        said
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{App, Window};
    use crate::error::VyError;
    use crate::frame::Frame;
    use crate::prelude::*;
    use crate::{mock, text_style};

    /// Two lines, `y` apart, and a button of `high` round the second.
    struct Lines(StyleId, f32, f32, u8);

    impl App for Lines {
        fn init(_: Window, _: i32) -> Result<Self, VyError> {
            unreachable!()
        }
        fn event(&mut self, _: Event<'_>) -> bool {
            false
        }
        fn resize(&mut self, _: Window) {}
        fn frame(&mut self, f: &mut Frame, _: i32) -> Result<(), VyError> {
            f.text(10.0, 10.0, 0.0, self.0, "En rad")?;
            if self.3 > 0 {
                let r = Rect::new(0.0, 0.0, 300.0, 200.0);
                f.rect(r, 0.0, Color::rgba(0, 0, 0, self.3))?;
            }
            f.text(10.0, 10.0 + self.1, 0.0, self.0, "En till")?;
            let r = Rect::new(5.0, 6.0 + self.1, 120.0, self.2);
            f.sem.node(Role::Button, r, "En till")?;
            Ok(())
        }
    }

    const WINDOW: Window = Window {
        width: 300.0,
        height: 200.0,
        scale: 1.0,
    };

    fn bad(apart: f32, high: f32, over: u8) -> alloc::vec::Vec<alloc::string::String> {
        mock::reset();
        let style = text_style(Font::Sans, 16.0, 400, Color::rgb(0, 0, 0)).unwrap();
        mock::run_frame(&mut Lines(style, apart, high, over), 16).unwrap();
        mock::with(|m| m.crowds(WINDOW, 24.0))
    }

    #[test]
    fn texts_and_buttons_have_room_or_it_is_said() {
        assert!(bad(40.0, 28.0, 0).is_empty(), "{:?}", bad(40.0, 28.0, 0));
        // Closer than a line is high.
        assert!(bad(12.0, 28.0, 0)
            .iter()
            .any(|l| l.contains("lie over each other")));
        // The first lies under something that hides it, and then not quite.
        assert!(bad(12.0, 28.0, 0xE0).is_empty());
        assert!(!bad(12.0, 28.0, 0x80).is_empty());
        // Too low to press, and the text sticks out of it.
        let low = bad(40.0, 15.0, 0);
        assert!(low.iter().any(|l| l.contains("less than 24")), "{low:?}");
        assert!(
            low.iter().any(|l| l.contains("crosses the edge")),
            "{low:?}"
        );
        // Below the window.
        assert!(bad(185.0, 28.0, 0)
            .iter()
            .any(|l| l.contains("out of the window")));
    }
}
