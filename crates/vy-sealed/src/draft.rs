//! What the user writes in the client's compose box (SPEC-K.2.8,
//! SPEC-K.4.1): the page gets none of it.

use zeroize::Zeroizing;

/// A draft and its caret, a byte offset at a character boundary.
#[derive(Default)]
pub struct Draft {
    text: Zeroizing<String>,
    caret: usize,
}

impl Draft {
    /// The draft as it stands.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where the caret is.
    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Put `s` in at the caret, as much of it as fits under `max` bytes in
    /// whole characters. Whether anything changed.
    pub fn insert(&mut self, s: &str, max: usize) -> bool {
        let room = max.saturating_sub(self.text.len());
        let mut end = s.len().min(room);
        while !s.is_char_boundary(end) {
            end -= 1;
        }
        if end == 0 {
            return false;
        }
        self.text.insert_str(self.caret, &s[..end]);
        self.caret += end;
        true
    }

    fn before(&self) -> usize {
        self.text[..self.caret]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn after(&self) -> usize {
        self.text[self.caret..]
            .chars()
            .next()
            .map_or(self.caret, |c| self.caret + c.len_utf8())
    }

    /// Backspace: the character before the caret.
    pub fn backspace(&mut self) -> bool {
        if self.caret == 0 {
            return false;
        }
        let from = self.before();
        self.text.replace_range(from..self.caret, "");
        self.caret = from;
        true
    }

    /// Delete: the character after the caret.
    pub fn delete(&mut self) -> bool {
        let to = self.after();
        if to == self.caret {
            return false;
        }
        self.text.replace_range(self.caret..to, "");
        true
    }

    /// The caret one character to the left.
    pub fn left(&mut self) {
        self.caret = self.before();
    }

    /// The caret one character to the right.
    pub fn right(&mut self) {
        self.caret = self.after();
    }

    /// The caret first.
    pub fn home(&mut self) {
        self.caret = 0;
    }

    /// The caret last.
    pub fn end(&mut self) {
        self.caret = self.text.len();
    }

    /// Enter: the draft to seal, when there is text in it, and the box is
    /// empty again. A draft of white space only is not sent.
    pub fn take(&mut self) -> Option<Zeroizing<String>> {
        if self.text.trim().is_empty() {
            return None;
        }
        self.caret = 0;
        Some(std::mem::take(&mut self.text))
    }

    /// The text back in the box, when it was not sent (SPEC-K.2.8: with
    /// `E_NET` it stays).
    pub fn restore(&mut self, text: Zeroizing<String>) {
        self.caret = text.len();
        self.text = text;
    }
}
