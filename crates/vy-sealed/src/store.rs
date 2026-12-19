//! The handles of an instance and what is behind them (SPEC-K.2.2).

use crate::looks::{look_of, width_of, Looks};
use crate::{Draft, Refusal};
use std::collections::BTreeMap;
use vy_abi::sealed;
use zeroize::Zeroizing;

/// A pair a letter was measured with, and the height it got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    /// The width it was laid out at, a multiple of 64.
    pub width: i32,
    /// The fixed look, 0 to 3.
    pub look: u8,
    /// The height × 100, rounded up, as `MSG_SIZE` carries it.
    pub height_x100: i32,
}

struct Letter {
    text: Zeroizing<String>,
    pairs: Vec<Pair>,
}

/// A talk: a recipient the user has said yes to, and the draft the user
/// is writing to it in the client's compose box.
pub struct Talk {
    /// The recipient as `msg_seal` takes it (SPEC-J.2.3): a byte 1 and a
    /// bundle, or a byte 2 and a session's id.
    pub recipient: Vec<u8>,
    /// The recipient's device.
    pub device: [u8; 16],
    /// What the user has written and not sent.
    pub draft: Draft,
    /// The user said yes to the recipient in the client's row when the
    /// talk was made: what its first letter is sealed with (SPEC-K.2.7).
    pub approved: bool,
}

/// Everything sealed that one instance of a page has handles for.
#[derive(Default)]
pub struct Store {
    /// The number the next handle gets: 1, 2, 3 and so on, never again.
    next: i32,
    letters: BTreeMap<i32, Letter>,
    talks: BTreeMap<i32, Talk>,
    /// The bytes of text held, drafts included.
    bytes: usize,
    /// Places among the letters held for texts the wallet is sealing, so
    /// that a text sent is never lost for want of one (granskning 0142).
    slots: usize,
}

impl Store {
    /// An instance's store, with nothing in it.
    pub fn new() -> Store {
        Store::default()
    }

    fn handle(&mut self) -> i32 {
        self.next += 1;
        self.next
    }

    /// A handle for a letter's `text`, in the order the answers that carry
    /// them are laid (SPEC-K.2.2); `Quota` past 4 096 letters or 16 MiB.
    pub fn hold(&mut self, text: Zeroizing<String>) -> Result<i32, Refusal> {
        if self.letters.len() >= sealed::MAX_LETTERS
            || self.bytes + text.len() > sealed::MAX_TEXT_BYTES
        {
            return Err(Refusal::Quota);
        }
        self.bytes += text.len();
        let h = self.handle();
        self.letters.insert(
            h,
            Letter {
                text,
                pairs: Vec::new(),
            },
        );
        Ok(h)
    }

    /// A handle for a talk with `recipient` on `device`; `Quota` past 64.
    pub fn talk(&mut self, recipient: Vec<u8>, device: [u8; 16]) -> Result<i32, Refusal> {
        if self.talks.len() >= sealed::MAX_TALKS {
            return Err(Refusal::Quota);
        }
        let h = self.handle();
        self.talks.insert(
            h,
            Talk {
                recipient,
                device,
                draft: Draft::default(),
                approved: false,
            },
        );
        Ok(h)
    }

    /// `msg_drop` (SPEC-K.2.12): the letter's text or the talk's draft is
    /// wiped, and the number is not used again.
    pub fn drop_handle(&mut self, h: i32) -> Result<(), Refusal> {
        if let Some(letter) = self.letters.remove(&h) {
            self.bytes -= letter.text.len();
            return Ok(());
        }
        if let Some(talk) = self.talks.remove(&h) {
            self.bytes -= talk.draft.text().len();
            return Ok(());
        }
        Err(Refusal::Arg)
    }

    /// Whether `h` is a letter's handle in the instance.
    pub fn is_letter(&self, h: i32) -> bool {
        self.letters.contains_key(&h)
    }

    /// The text behind a letter's handle: for the one that draws, copies
    /// or forwards it, in the window's process only.
    pub fn text(&self, h: i32) -> Option<&str> {
        self.letters.get(&h).map(|l| l.text.as_str())
    }

    /// The letters, in the order of their handles: what a search looks in.
    pub fn letters(&self) -> impl Iterator<Item = (i32, &str)> {
        self.letters.iter().map(|(h, l)| (*h, l.text.as_str()))
    }

    /// A talk, by its handle.
    pub fn talk_of(&self, h: i32) -> Option<&Talk> {
        self.talks.get(&h)
    }

    /// Whether a letter of `len` bytes would be within the quota.
    pub fn room(&self, len: usize) -> bool {
        self.letters.len() + self.slots < sealed::MAX_LETTERS
            && self.bytes + len <= sealed::MAX_TEXT_BYTES
    }

    /// A talk, by its handle, to change.
    pub fn talk_mut(&mut self, h: i32) -> Option<&mut Talk> {
        self.talks.get_mut(&h)
    }

    /// Whether `h` is a talk's handle in the instance.
    pub fn is_talk(&self, h: i32) -> bool {
        self.talks.contains_key(&h)
    }

    /// The bytes of text the instance may still hold (SPEC-K.2.2): what a
    /// draft may grow by.
    pub fn left(&self) -> usize {
        sealed::MAX_TEXT_BYTES.saturating_sub(self.bytes)
    }

    /// Note that a draft of `before` bytes is now `after` bytes long
    /// (granskning 0116, fynd 5).
    pub fn draft_len(&mut self, before: usize, after: usize) {
        self.bytes = self.bytes - before + after;
    }

    /// Hold `len` bytes and a place among the letters for a text the
    /// client seals and then keeps, so that nothing fills the room
    /// meanwhile: `Quota` when they would pass the quota (granskning 0142,
    /// fynd 5).
    pub fn reserve(&mut self, len: usize) -> Result<(), Refusal> {
        if !self.room(len) {
            return Err(Refusal::Quota);
        }
        self.bytes += len;
        self.slots += 1;
        Ok(())
    }

    /// Give back bytes held for a draft.
    pub fn release(&mut self, len: usize) {
        self.bytes = self.bytes.saturating_sub(len);
    }

    /// Give back what [`Store::reserve`] held for a text not sealed.
    pub fn free(&mut self, len: usize) {
        self.release(len);
        self.slots = self.slots.saturating_sub(1);
    }

    /// [`Store::hold`] for a text that [`Store::reserve`] holds room for.
    pub fn hold_reserved(&mut self, text: Zeroizing<String>) -> Result<i32, Refusal> {
        self.free(text.len());
        self.hold(text)
    }

    /// `msg_measure` (SPEC-K.2.4): the height of letter `h` at `w` in
    /// `look`. A pair already measured answers again and does not count;
    /// a fifth pair is `Quota`.
    pub fn measure(
        &mut self,
        looks: &mut Looks,
        h: i32,
        w: f32,
        look: i32,
    ) -> Result<Pair, Refusal> {
        let letter = self.letters.get_mut(&h).ok_or(Refusal::Arg)?;
        let width = width_of(w).ok_or(Refusal::Arg)?;
        let look = look_of(look).ok_or(Refusal::Arg)?;
        if let Some(pair) = letter
            .pairs
            .iter()
            .find(|p| p.width == width && p.look == look)
        {
            return Ok(*pair);
        }
        if letter.pairs.len() >= sealed::MAX_PAIRS {
            return Err(Refusal::Quota);
        }
        let height = looks.height(look, width, &letter.text);
        let pair = Pair {
            width,
            look,
            height_x100: (f64::from(height) * 100.0).ceil().min(f64::from(i32::MAX)) as i32,
        };
        letter.pairs.push(pair);
        Ok(pair)
    }

    /// The pair letter `h` was measured with at `w` in `look`, if it was
    /// (SPEC-K.2.5): what `dl_letter` needs before it lays a `LETTER`.
    pub fn measured(&self, h: i32, w: f32, look: i32) -> Option<Pair> {
        let width = width_of(w)?;
        let look = look_of(look)?;
        self.letters
            .get(&h)?
            .pairs
            .iter()
            .find(|p| p.width == width && p.look == look)
            .copied()
    }

    /// Whether a `LETTER` from the list may be drawn (SPEC-K.3.1): its
    /// handle is the instance's, its pair was measured, and its height is
    /// the one measured. The one that draws trusts nothing else.
    pub fn may_draw(&self, h: i32, w: f32, look: u8, height: f32) -> bool {
        self.measured(h, w, i32::from(look))
            .is_some_and(|p| (p.height_x100 as f32 / 100.0 - height).abs() < 0.01)
    }
}
