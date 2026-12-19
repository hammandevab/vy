//! One instance of a sealed page, as the window's process keeps it: the
//! store, the looks, the search, the glyphs of every measured pair, and
//! the answers the page gets (SPEC-K.2.3 to SPEC-K.2.12). The host (the
//! window, or a run without a user) opens and seals with the wallet and
//! hands this the bytes; nothing here touches a key, and nothing it
//! returns to the page holds a text.

use crate::looks::{look_of, Looks};
use crate::{Find, Refusal, Store};
use std::collections::BTreeMap;
use std::sync::Arc;
use vy_abi::{msg, sealed};
use vy_dl::{Compose, Op};
use vy_render::sealed::{Drawn, Sealed};
use vy_render::SwashImage;
use zeroize::Zeroizing;

/// The USB HID codes of the keys the boxes act on (SPEC-K.4.1).
mod key {
    pub use vy_abi::key::ENTER;
    pub const BACKSPACE: i32 = 0x2A;
    pub const DELETE: i32 = 0x4C;
    pub const HOME: i32 = 0x4A;
    pub const END: i32 = 0x4D;
    pub const RIGHT: i32 = 0x4F;
    pub const LEFT: i32 = 0x50;
}

/// Padding inside the client's boxes, in logical pixels.
const PAD: f32 = 4.0;
/// A search hit's mark, the hit the user is at, and the caret's width.
const HIT: u32 = 0xFFD5_4F99;
const HIT_AT: u32 = 0xFF98_00CC;
const CARET_W: f32 = 1.5;

/// What the user typed or pressed in a box (SPEC-K.4.1).
#[derive(Clone, Copy, Debug)]
pub enum Input<'a> {
    /// Text, from `TEXT_INPUT` or a paste.
    Text(&'a str),
    /// A key going down, with its modifiers.
    Key(i32, i32),
}

/// What came of it.
#[derive(Debug, PartialEq, Eq)]
pub enum Typed {
    /// Nothing changed.
    Nothing,
    /// The box shows something else: draw it again, without the page.
    Redraw,
    /// Enter in the compose box, or a forward the user said yes to: seal
    /// `text` to the talk's recipient as [`payload`] says (SPEC-K.2.8,
    /// SPEC-K.2.16), then [`Instance::sent`], or [`Instance::unsent`] for
    /// a draft and [`Instance::let_go`] for a forward. Its bytes are held
    /// in the instance's quota until then.
    Send {
        /// The talk's handle.
        talk: i32,
        /// The draft, which the box no longer has, or the letter as the
        /// client shows it.
        text: Zeroizing<String>,
        /// The recipient as `msg_seal` takes it.
        recipient: Vec<u8>,
        /// The user said yes to it when the talk was made.
        approved: bool,
        /// For a forward of another account's letter, the account it was
        /// first from.
        from: Option<Account>,
    },
    /// Enter or Shift+Enter in the search box: the page is told the hit
    /// the user went to, as `MSG_SHOW` (SPEC-K.2.9).
    Show {
        /// The letter's handle.
        letter: i32,
        /// The hit's y in the letter × 100.
        y_x100: i32,
    },
}

/// An account: its name and the host of the ID service that vouches for
/// it.
pub type Account = (String, String);

/// The art a forward of another account's letter is sealed with
/// (SPEC-K.2.16); a page's `msg_seal` seals only 0 and 1.
pub const ART_FORWARD: u8 = 2;

/// The least alpha a `LETTER` is drawn with for the user to select in it
/// (SPEC-K.4.3): text at under half its opacity is not text the user can
/// be sure to see, and a page could have the user copy text it hides
/// (granskning 0142, fynd 2).
pub const MIN_SELECT_ALPHA: u32 = 0x80;

/// The no's to a forward after which the client asks no more in the
/// instance (SPEC-K.2.10).
pub const FORWARD_NOES: u8 = 3;

/// The line the client puts first in a letter forwarded from `account`
/// (SPEC-K.2.16).
pub fn forward_line((name, service): &Account) -> String {
    format!("Vidarebefordrat från {name}@{service}\n")
}

/// The art and the bytes `text`, as the client shows it, is sealed with
/// (SPEC-K.2.16): for a forward of a letter first from `from`, art 2, the
/// account's name and its service each with its length in one byte, then
/// the text without the client's line; else art 0 and the text.
pub fn payload(text: &str, from: Option<&Account>) -> (u8, Zeroizing<Vec<u8>>) {
    let Some(account) = from else {
        return (msg::ART_TEXT, Zeroizing::new(text.as_bytes().to_vec()));
    };
    let body = text.strip_prefix(&forward_line(account)).unwrap_or(text);
    let mut out = Zeroizing::new(Vec::with_capacity(text.len() + 64));
    for part in [&account.0, &account.1] {
        let part = &part.as_bytes()[..part.len().min(255)];
        out.push(part.len() as u8);
        out.extend_from_slice(part);
    }
    out.extend_from_slice(body.as_bytes());
    (ART_FORWARD, out)
}

/// The account a forward is first from and its text, from its payload
/// after the art (SPEC-K.2.16): `None` for another form, or a name or a
/// service that is empty or holds `@` or a control character.
fn forwarded(payload: &[u8]) -> Option<(Account, &[u8])> {
    let (&n, rest) = payload.split_first()?;
    let (name, rest) = rest.split_at_checked(usize::from(n))?;
    let (&s, rest) = rest.split_first()?;
    let (service, text) = rest.split_at_checked(usize::from(s))?;
    let ok = |b: &[u8]| {
        std::str::from_utf8(b)
            .is_ok_and(|t| !t.is_empty() && !t.contains(|c: char| c == '@' || c.is_control()))
    };
    (ok(name) && ok(service)).then(|| ((lossy(name), lossy(service)), text))
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The user's selection in a letter (SPEC-K.4.3). It stays, empty too,
/// until a press elsewhere: whether there is one depends only on where
/// the user pressed, which the page knows (granskning 0142, fynd 4).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Selection {
    /// The letter as the last list drew it, and the part of it in sight.
    op: vy_dl::Letter,
    seen: [f32; 4],
    /// Where the press was and where the pointer is, in the text.
    anchor: usize,
    head: usize,
    /// The primary button that made it is still down.
    down: bool,
}

/// A letter at a pair: its handle, the width and the look.
type PairKey = (i32, i32, u8);
/// Glyphs placed relative to a box, made once (SPEC-K.3.4).
type Glyphs = Arc<[(i32, i32, SwashImage)]>;
/// Rectangles in physical pixels and their colours.
type Marks = Vec<([i32; 4], u32)>;

/// A sealed page's instance in the window's process.
pub struct Instance {
    store: Store,
    looks: Looks,
    find: Find,
    scale: f32,
    /// The glyphs of every pair measured, at `scale` (SPEC-K.3.4).
    glyphs: BTreeMap<PairKey, (f32, Glyphs)>,
    /// The marks of the search's hits per pair, made when first drawn.
    marks: BTreeMap<PairKey, Marks>,
    /// The width and look each letter was last drawn at (SPEC-K.2.9).
    last: BTreeMap<i32, (i32, u8)>,
    /// What the boxes or the marks show changed since the last pixels.
    changed: bool,
    /// The compose and search boxes of the last list drawn.
    boxes: Vec<Op>,
    /// The box last drawn bound to the node with focus: it has the keys
    /// until the user moves the focus ([`Instance::release`]), whatever
    /// the page draws or the tab says of the focus since (SPEC-K.4.1,
    /// SPEC-K.2.13), and what is typed goes to its talk's draft or query.
    held: Option<Op>,
    /// The node the user moved the focus away from, until the tab says
    /// another has it: a stale list does not hold its box again.
    left: Option<u32>,
    /// What was handed to the wallet to seal, by its ticket: the talk and
    /// the draft, until the wallet answers.
    sends: BTreeMap<u64, (i32, Zeroizing<String>)>,
    /// The account a letter is from, for a forward the one it was first
    /// from, and the one a talk goes to, by handle: what the client's
    /// question before a forward names (SPEC-K.2.10, SPEC-K.2.16). A
    /// letter the user wrote has none.
    names: BTreeMap<i32, Account>,
    /// The letters of the last list the user may select in, each with the
    /// part of it the page's clips leave in sight (SPEC-K.4.3).
    selectable: Vec<(vy_dl::Letter, [f32; 4])>,
    /// The user's selection (SPEC-K.4.3).
    selection: Option<Selection>,
    /// The user's no's to a forward in this instance (SPEC-K.2.10).
    noes: u8,
    /// The account that sent each forward the instance holds: the first
    /// account is only its word (SPEC-K.2.16).
    via: BTreeMap<i32, Account>,
}

impl Default for Instance {
    fn default() -> Self {
        Self::new()
    }
}

/// The text as the client keeps it: line endings as `\n`, not UTF-8 as
/// replacement characters.
fn normal(bytes: &[u8]) -> Zeroizing<String> {
    let text = Zeroizing::new(String::from_utf8_lossy(bytes).into_owned());
    if !text.contains(['\r', '\u{2028}', '\u{2029}']) {
        return text;
    }
    Zeroizing::new(
        text.replace("\r\n", "\n")
            .replace(['\r', '\u{2028}', '\u{2029}'], "\n"),
    )
}

/// The node a compose or search box is bound to, and its rectangle.
fn bound(op: &Op) -> Option<(u32, [f32; 4])> {
    match op {
        Op::Compose(c) => Some((c.node, [c.x, c.y, c.w, c.h])),
        Op::Find(f) => Some((f.node, [f.x, f.y, f.w, f.h])),
        _ => None,
    }
}

/// Whether a rectangle (x, y, w, h) has a part in sight: finite, and
/// wider and higher than nothing. A page steers it with its clips.
fn visible(r: [f32; 4]) -> bool {
    r.iter().all(|v| v.is_finite()) && r[2] > 0.0 && r[3] > 0.0
}

/// The part of the rectangle `a` (x, y, w, h) that lies within `b`:
/// nothing when either is no number.
fn meet([x, y, w, h]: [f32; 4], [bx, by, bw, bh]: [f32; 4]) -> [f32; 4] {
    if ![x, y, w, h, bx, by, bw, bh].iter().all(|v| v.is_finite()) {
        return [0.0; 4];
    }
    let (x0, y0) = (x.max(bx), y.max(by));
    [x0, y0, (x + w).min(bx + bw) - x0, (y + h).min(by + bh) - y0]
}

/// Whether `(x, y)` lies in the box `op` draws.
fn inside(op: &Op, (x, y): (f32, f32)) -> bool {
    bound(op).is_some_and(|(_, [bx, by, bw, bh])| x >= bx && y >= by && x < bx + bw && y < by + bh)
}

/// Where the art is in what the wallet's `msg_open` gave (SPEC-J.2.4).
fn art_at(opened: &[u8]) -> Option<usize> {
    let host = usize::from(*opened.get(17)?);
    let name = usize::from(*opened.get(18 + host + 16)?);
    let at = 18 + host + 16 + 1 + name + 16;
    (opened.len() >= at + 5).then_some(at)
}

fn le(bytes: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

impl Instance {
    /// An instance with nothing in it, drawn at scale 1.
    pub fn new() -> Instance {
        Instance {
            store: Store::new(),
            looks: Looks::new(),
            find: Find::default(),
            scale: 1.0,
            glyphs: BTreeMap::new(),
            marks: BTreeMap::new(),
            last: BTreeMap::new(),
            changed: false,
            boxes: Vec::new(),
            held: None,
            left: None,
            sends: BTreeMap::new(),
            names: BTreeMap::new(),
            selectable: Vec::new(),
            selection: None,
            noes: 0,
            via: BTreeMap::new(),
        }
    }

    /// The store, for the one that copies, forwards or reads a text to the
    /// system's tree.
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// The query in the search box (SPEC-K.5.1).
    pub fn query(&self) -> &str {
        self.find.query()
    }

    /// Whether an envelope of `len` bytes could be held: a letter's text
    /// is never longer than its envelope. Asked before the wallet opens
    /// it, so that a letter past the quota is not opened (SPEC-K.2.2).
    pub fn may_hold(&self, len: usize) -> bool {
        self.store.room(len)
    }

    /// `msg_hold` (SPEC-K.2.3): what the wallet's `msg_open` gave, as the
    /// page gets it: the same bytes up to the art, then for text the
    /// letter's handle and nothing of the text; the page's data as it is.
    /// A forward is text to the page, with the client's line first
    /// (SPEC-K.2.16).
    pub fn hold(&mut self, opened: &[u8]) -> Result<Vec<u8>, Refusal> {
        let at = art_at(opened).ok_or(Refusal::Arg)?;
        let host = usize::from(opened[17]);
        let sender = (
            lossy(&opened[19 + host + 16..at - 16]),
            lossy(&opened[18..18 + host]),
        );
        let (from, text) = match opened[at] {
            msg::ART_TEXT => (sender.clone(), normal(&opened[at + 5..])),
            ART_FORWARD => {
                let (from, text) = forwarded(&opened[at + 5..]).ok_or(Refusal::Arg)?;
                let text = Zeroizing::new(forward_line(&from) + &normal(text));
                (from, text)
            }
            _ => return Ok(opened.to_vec()),
        };
        let forward = opened[at] == ART_FORWARD;
        let h = self.store.hold(text)?;
        self.names.insert(h, from);
        if forward {
            self.via.insert(h, sender);
        }
        let mut out = opened[..at].to_vec();
        out.push(msg::ART_TEXT);
        out.extend_from_slice(&h.to_le_bytes());
        self.changed = true;
        Ok(out)
    }

    /// `msg_measure` (SPEC-K.2.4), from the bytes of the request: the
    /// letter's handle, the width and the look. The text is laid out and
    /// rasterized now, outside the page's frame, and drawn from that
    /// (SPEC-K.3.4). The answer is the height × 100 and the width.
    pub fn measure(&mut self, request: &[u8]) -> Result<[u8; 8], Refusal> {
        let (Some(h), Some(w), Some(&look)) = (le(request, 0), le(request, 4), request.get(8))
        else {
            return Err(Refusal::Arg);
        };
        let pair = self
            .store
            .measure(&mut self.looks, h, w as f32, i32::from(look))?;
        self.rasterize(h, pair.width, pair.look, pair.height_x100);
        let mut out = [0; 8];
        out[..4].copy_from_slice(&pair.height_x100.to_le_bytes());
        out[4..].copy_from_slice(&pair.width.to_le_bytes());
        Ok(out)
    }

    fn rasterize(&mut self, h: i32, width: i32, look: u8, height_x100: i32) {
        let Some(text) = self.store.text(h) else {
            return;
        };
        let glyphs = glyphs_of(
            &mut self.looks,
            look,
            width as f32,
            self.scale,
            (0.0, 0.0),
            text,
        );
        self.glyphs
            .insert((h, width, look), (height_x100 as f32 / 100.0, glyphs));
    }

    /// The window's scale changed: every pair is rasterized again.
    pub fn set_scale(&mut self, scale: f32) {
        if scale.to_bits() == self.scale.to_bits() || !(scale.is_finite() && scale > 0.0) {
            return;
        }
        self.scale = scale;
        let pairs: Vec<_> = self.glyphs.iter().map(|(k, v)| (*k, v.0)).collect();
        self.marks.clear();
        for ((h, w, look), height) in pairs {
            self.rasterize(h, w, look, (height * 100.0).round() as i32);
        }
        self.changed = true;
    }

    /// `msg_talk` (SPEC-K.2.7), once the wallet has the recipient and the
    /// user has said yes where a yes is needed: the talk's handle and the
    /// recipient's device.
    pub fn talk(
        &mut self,
        recipient: Vec<u8>,
        device: [u8; 16],
        approved: bool,
    ) -> Result<Vec<u8>, Refusal> {
        let h = self.store.talk(recipient, device)?;
        if let Some(t) = self.store.talk_mut(h) {
            t.approved = approved;
        }
        let mut out = h.to_le_bytes().to_vec();
        out.extend_from_slice(&device);
        Ok(out)
    }

    /// `msg_forward` (SPEC-K.2.10), after the user's yes: the letter as
    /// the client shows it, with the client's line first when it is from
    /// another account, the account it was first from, and the talk's
    /// recipient, for the client to seal (SPEC-K.2.16). Its bytes are held
    /// for the copy the page gets a handle for: `Quota` when they do not
    /// fit, `Arg` for a handle that is none.
    pub fn forward(&mut self, letter: i32, talk: i32) -> Result<Typed, Refusal> {
        let text = self.store.text(letter).ok_or(Refusal::Arg)?;
        let t = self.store.talk_of(talk).ok_or(Refusal::Arg)?;
        let from = self.names.get(&letter).cloned();
        let text = match &from {
            Some(a) if !text.starts_with(&forward_line(a)) => {
                Zeroizing::new(forward_line(a) + text)
            }
            _ => Zeroizing::new(text.to_string()),
        };
        let (recipient, approved) = (t.recipient.clone(), t.approved);
        self.store.reserve(text.len())?;
        Ok(Typed::Send {
            talk,
            text,
            recipient,
            approved,
            from,
        })
    }

    /// Give back what a [`Typed::Send`] of `len` bytes held, when it was
    /// not sealed.
    pub fn let_go(&mut self, len: usize) {
        self.store.free(len);
    }

    /// The user said no to a forward: whether the client may still ask in
    /// this instance (SPEC-K.2.10).
    pub fn forward_refused(&mut self) {
        self.noes = self.noes.saturating_add(1);
    }

    /// Whether the client may ask before a forward: fewer than
    /// [`FORWARD_NOES`] no's in this instance (SPEC-K.2.10).
    pub fn may_ask_forward(&self) -> bool {
        self.noes < FORWARD_NOES
    }

    /// The account talk `h` goes to, as the wallet gave it.
    pub fn name_talk(&mut self, h: i32, account: Account) {
        if self.store.is_talk(h) {
            self.names.insert(h, account);
        }
    }

    /// The account letter or talk `h` is from or goes to, its name and
    /// service: `None` for a letter the user wrote, or a handle that is
    /// none. For a forward, the account its sender says it was first from.
    pub fn name_of(&self, h: i32) -> Option<(&str, &str)> {
        self.names.get(&h).map(|(n, s)| (n.as_str(), s.as_str()))
    }

    /// The account that sent the forward `h` to the user, if `h` is one
    /// the instance holds as it came (SPEC-K.2.16).
    pub fn via_of(&self, h: i32) -> Option<(&str, &str)> {
        self.via.get(&h).map(|(n, s)| (n.as_str(), s.as_str()))
    }

    /// `msg_drop` (SPEC-K.2.12).
    pub fn drop_handle(&mut self, h: i32) -> Result<(), Refusal> {
        self.store.drop_handle(h)?;
        self.glyphs.retain(|(l, _, _), _| *l != h);
        self.marks.retain(|(l, _, _), _| *l != h);
        self.last.remove(&h);
        self.names.remove(&h);
        self.via.remove(&h);
        if self.selection.is_some_and(|s| s.op.letter as i32 == h) {
            self.selection = None;
        }
        self.changed = true;
        Ok(())
    }

    /// What the wallet sealed of `text` for the talk (the session, the
    /// recipient's device and the envelope, as `msg_seal` answers), as the
    /// page gets it in `MSG_SENT` and in the answer to `msg_forward`
    /// (SPEC-K.2.8): the session, a handle for the sent letter, the device,
    /// the envelope's length in two bytes and the envelope. The talk goes
    /// on in the session from here. The sent letter takes the bytes the
    /// send held, and is from `from` as the send was.
    pub fn sent(
        &mut self,
        talk: i32,
        text: Zeroizing<String>,
        from: Option<Account>,
        sealed: &[u8],
    ) -> Result<Vec<u8>, Refusal> {
        let parts = (sealed.get(..16), sealed.get(16..32));
        let len = sealed.get(32..).and_then(|e| u16::try_from(e.len()).ok());
        let ((Some(session), Some(device)), Some(len)) = (parts, len) else {
            self.store.free(text.len());
            return Err(Refusal::Arg);
        };
        let envelope = &sealed[32..];
        let h = self.store.hold_reserved(text)?;
        if let Some(account) = from {
            self.names.insert(h, account);
        }
        if let Some(t) = self.store.talk_mut(talk) {
            let mut to = vec![msg::TO_SESSION];
            to.extend_from_slice(session);
            t.recipient = to;
        }
        let mut out = session.to_vec();
        out.extend_from_slice(&h.to_le_bytes());
        out.extend_from_slice(device);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(envelope);
        self.changed = true;
        Ok(out)
    }

    /// The draft was not sent (`E_NET`): it is in the box again, in the
    /// bytes it held while it was sealed, and what was typed since goes.
    pub fn unsent(&mut self, talk: i32, text: Zeroizing<String>) {
        let Some(t) = self.store.talk_mut(talk) else {
            return self.store.free(text.len());
        };
        let before = t.draft.text().len();
        t.draft.restore(text);
        self.store.free(before);
        self.changed = true;
    }

    /// The draft of a talk, for the system's tree (SPEC-K.5.1).
    pub fn draft(&self, talk: i32) -> Option<&str> {
        self.store.talk_of(talk).map(|t| t.draft.text())
    }

    /// What the user typed or pressed in the compose box `c`, which has
    /// focus (SPEC-K.4.1).
    pub fn compose_input(&mut self, c: &Compose, input: Input<'_>) -> Typed {
        let talk = c.talk as i32;
        let (left, slot) = (self.store.left(), self.store.room(0));
        let Some(t) = self.store.talk_mut(talk) else {
            return Typed::Nothing;
        };
        let before = t.draft.text().len();
        // Within the instance's quota: a paste is cut to what fits.
        let max = (c.max as usize)
            .min(msg::MAX_TEXT as usize)
            .min(before + left);
        let changed = match input {
            Input::Text(s) => t.draft.insert(&s.replace(['\r', '\n'], " "), max),
            // Not without a place for the letter sent: the draft stays.
            Input::Key(key::ENTER, _) if !slot => return Typed::Nothing,
            Input::Key(key::ENTER, _) => {
                let Some(text) = t.draft.take() else {
                    return Typed::Nothing;
                };
                let send = Typed::Send {
                    talk,
                    text,
                    recipient: t.recipient.clone(),
                    approved: t.approved,
                    from: None,
                };
                // Its bytes, and a place among the letters, stay held
                // until the wallet has answered (granskning 0142, fynd 5).
                let _ = self.store.reserve(0);
                self.changed = true;
                return send;
            }
            Input::Key(k, _) => edit(&mut t.draft, k),
        };
        let after = t.draft.text().len();
        self.store.draft_len(before, after);
        if changed {
            self.changed = true;
            Typed::Redraw
        } else {
            Typed::Nothing
        }
    }

    /// What the user typed or pressed in the search box (SPEC-K.2.9): the
    /// query is searched for in every letter, and Enter and Shift+Enter go
    /// to the next and the previous hit. The page is told only that.
    pub fn find_input(&mut self, input: Input<'_>) -> Typed {
        let mut q = crate::Draft::default();
        q.restore(Zeroizing::new(self.find.query().to_string()));
        let changed = match input {
            Input::Text(s) => q.insert(&s.replace(['\r', '\n'], " "), msg::MAX_TEXT as usize),
            Input::Key(key::ENTER, mods) => {
                let hit = if mods & vy_abi::modifier::SHIFT != 0 {
                    self.find.previous_hit()
                } else {
                    self.find.next_hit()
                };
                self.marks.clear();
                self.changed = true;
                let Some(hit) = hit else {
                    return Typed::Nothing;
                };
                let (width, look) = self
                    .last
                    .get(&hit.letter)
                    .copied()
                    .unwrap_or((sealed::MIN_WIDTH as i32, 1));
                let text = self.store.text(hit.letter).unwrap_or("");
                let y = self.looks.y_of(look, width, text, hit.start);
                return Typed::Show {
                    letter: hit.letter,
                    y_x100: (y * 100.0).round() as i32,
                };
            }
            Input::Key(k, _) => edit(&mut q, k),
        };
        if !changed {
            return Typed::Nothing;
        }
        let query = Zeroizing::new(q.text().to_string());
        self.find.set(&self.store, query);
        self.marks.clear();
        self.changed = true;
        Typed::Redraw
    }

    /// The box that has the keys while node `focus` has focus
    /// (SPEC-K.4.1): the one bound to it in the last list drawn, or else
    /// the one held since the user gave a box the focus.
    fn typing_box(&self, focus: Option<u32>) -> Option<Op> {
        let now = self.boxes.iter().find(|op| bound(op).map(|b| b.0) == focus);
        now.or(self.held.as_ref()).cloned()
    }

    /// Whether a box of the client's has the keys while node `focus` has
    /// focus: what the user types is not the page's (SPEC-K.4.1).
    pub fn typing(&self, focus: Option<u32>) -> bool {
        focus.is_some_and(|f| {
            self.boxes
                .iter()
                .any(|op| bound(op).map(|b| b.0) == Some(f))
        }) || self.held.is_some()
    }

    /// What the user typed or pressed while node `focus` has focus, for
    /// the box that has the keys: `None` when none has them, and the key
    /// or the text is the page's.
    pub fn input(&mut self, focus: Option<u32>, input: Input<'_>) -> Option<Typed> {
        Some(match self.typing_box(focus)? {
            Op::Compose(c) => self.compose_input(&c, input),
            _ => self.find_input(input),
        })
    }

    /// The user moved the focus away from node `focus` (SPEC-K.4.1): with
    /// Tab or Shift+Tab (`at` is `None`), or with a press at `at` in the
    /// page outside the box held, which a press inside leaves as it is.
    pub fn release(&mut self, focus: Option<u32>, at: Option<(f32, f32)>) {
        if !matches!((&self.held, at), (Some(op), Some(p)) if inside(op, p)) {
            self.held = None;
            self.left = focus;
        }
    }

    /// Whether `at` lies in the box that has the keys while node `focus`
    /// has focus: a pointer there is the client's, not the page's
    /// (SPEC-K.4.1).
    pub fn holds(&self, focus: Option<u32>, at: (f32, f32)) -> bool {
        self.typing_box(focus).is_some_and(|op| inside(&op, at))
    }

    /// The user's primary button went down (`event::POINTER_DOWN`) or up,
    /// or the pointer moved with it down, at `at` in the page: a press in
    /// the part in sight of a letter the page lets the user select in
    /// starts a selection there, a move stretches it within that part, and
    /// a press elsewhere lets it go (SPEC-K.4.3). Whether what is drawn
    /// changed. The page gets its pointer events as ever, and nothing of
    /// this.
    pub fn pointer(&mut self, kind: i32, at: (f32, f32)) -> bool {
        use vy_abi::event::{POINTER_DOWN, POINTER_UP};
        let shown = |s: Option<Selection>| {
            s.map(|s| (s.op.letter, s.anchor.min(s.head), s.anchor.max(s.head)))
                .filter(|(_, a, b)| a < b)
        };
        let before = shown(self.selection);
        let hit = |op: &vy_dl::Letter, at: (f32, f32), me: &mut Self| {
            let text = me.store.text(op.letter as i32)?;
            let local = (at.0 - op.x, at.1 - op.y);
            Some(me.looks.offset_at(op.look, op.w as i32, text, local))
        };
        match (kind, self.selection) {
            (POINTER_DOWN, _) => {
                let under = self.selectable.iter().rev().find(|(_, [x, y, w, h])| {
                    at.0 >= *x && at.1 >= *y && at.0 < x + w && at.1 < y + h
                });
                let (op, seen) = under.map_or((None, [0.0; 4]), |u| (Some(u.0), u.1));
                self.selection = op.and_then(|op| {
                    let o = hit(&op, at, self)?;
                    Some(Selection {
                        op,
                        seen,
                        anchor: o,
                        head: o,
                        down: true,
                    })
                });
            }
            (POINTER_UP, Some(s)) => self.selection = Some(Selection { down: false, ..s }),
            // Nothing of it in sight: the selection ends (granskning 0142,
            // fynd A).
            (_, Some(s)) if s.down && !visible(s.seen) => self.selection = None,
            (_, Some(s)) if s.down => {
                // The end stays in the part in sight (granskning 0142,
                // fynd 3).
                let [x, y, w, h] = s.seen;
                let at = (at.0.clamp(x, x + w), at.1.clamp(y, y + (h - 0.01).max(0.0)));
                if let Some(head) = hit(&s.op, at, self) {
                    self.selection = Some(Selection { head, ..s });
                }
            }
            _ => {}
        }
        let changed = shown(self.selection) != before;
        self.changed |= changed;
        changed
    }

    /// Whether the user has pressed in a letter they may select in and not
    /// elsewhere since, whatever the selection holds: Ctrl+C is then the
    /// client's (SPEC-K.4.3).
    pub fn selecting(&self) -> bool {
        self.selection.is_some()
    }

    /// The text the user has selected, for Ctrl+C (SPEC-K.4.3); `None`
    /// when it is empty.
    pub fn selected(&self) -> Option<Zeroizing<String>> {
        let s = self.selection?;
        let text = self.store.text(s.op.letter as i32)?;
        let (a, b) = (s.anchor.min(s.head), s.anchor.max(s.head));
        let part = text.get(a..b).filter(|p| !p.is_empty())?;
        Some(Zeroizing::new(part.to_string()))
    }

    /// The user's selection as rectangles in the page, in logical pixels
    /// (x, y, w, h) within the part of the letter in sight: the client
    /// draws them over everything the page drew (SPEC-K.4.3).
    pub fn highlight(&mut self) -> Vec<[f32; 4]> {
        let Some(s) = self.selection else {
            return Vec::new();
        };
        let key = (s.op.letter as i32, s.op.w as i32, s.op.look);
        let (a, b) = (s.anchor.min(s.head), s.anchor.max(s.head));
        let rects = if a < b {
            self.span(key, a, b)
        } else {
            Vec::new()
        };
        rects
            .into_iter()
            .map(|[l, t, r, b]| meet([s.op.x + l, s.op.y + t, r - l, b - t], s.seen))
            .filter(|r| r[2] > 0.0 && r[3] > 0.0)
            .collect()
    }

    /// Let the user's selection go: whether there was one.
    pub fn unselect(&mut self) -> bool {
        let had = self.selection.take().is_some();
        self.changed |= had;
        had
    }

    /// Keep what `ticket` seals until the wallet answers it.
    pub fn park(&mut self, ticket: u64, talk: i32, text: Zeroizing<String>) {
        self.sends.insert(ticket, (talk, text));
    }

    /// What `ticket` sealed, once the wallet has answered it.
    pub fn unpark(&mut self, ticket: u64) -> Option<(i32, Zeroizing<String>)> {
        self.sends.remove(&ticket)
    }

    /// [`Instance::pixels`] for a list as its bytes.
    pub fn pixels_of(&mut self, list: &[u8], focus: Option<u32>) -> Sealed {
        self.pixels(&vy_dl::decode(list).unwrap_or_default(), focus)
    }

    /// Whether what the boxes or the marks show changed since the last
    /// [`Instance::pixels`]: a renderer that keeps the last frame draws the
    /// next one whole.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// The pixels the page's list `ops` may draw (SPEC-K.3.1 to SPEC-K.3.3):
    /// each `LETTER` the client measured as the list says, the compose box
    /// and the search box, with the caret in the box bound to `focus`.
    pub fn pixels(&mut self, ops: &[Op], focus: Option<u32>) -> Sealed {
        self.changed = false;
        self.boxes = ops
            .iter()
            .filter(|op| matches!(op, Op::Compose(_) | Op::Find(_)))
            .cloned()
            .collect();
        if self.left != focus {
            self.left = None;
            if let Some(op) = focus.and_then(|_| self.typing_box(focus)) {
                self.held = Some(op);
            }
        }
        let mut out = Sealed {
            scale: self.scale,
            ..Sealed::default()
        };
        self.selectable.clear();
        let mut clips: Vec<[f32; 4]> = Vec::new();
        let selected = self.selection.take();
        for op in ops {
            match op {
                Op::ClipPush { x, y, w, h, .. } => {
                    let clip = [*x, *y, *w, *h];
                    clips.push(clips.last().map_or(clip, |c| meet(clip, *c)));
                }
                Op::ClipPop => {
                    clips.pop();
                }
                Op::Letter(l) => {
                    let key = (l.letter as i32, l.w as i32, l.look);
                    let Some((height, glyphs)) = self.glyphs.get(&key) else {
                        continue;
                    };
                    if !self.store.may_draw(key.0, l.w, l.look, l.h) {
                        continue;
                    }
                    let (height, glyphs) = (*height, Arc::clone(glyphs));
                    self.last.insert(key.0, (key.1, key.2));
                    let marks = self.marks_of(key);
                    let rect = [l.x, l.y, l.w, l.h];
                    let seen = clips.last().map_or(rect, |c| meet(rect, *c));
                    if l.flags & 1 != 0 && l.color & 0xFF >= MIN_SELECT_ALPHA && visible(seen) {
                        self.selectable.push((*l, seen));
                        // The selection follows its letter where the page
                        // draws it now.
                        let same = |s: &Selection| {
                            (s.op.letter, s.op.w, s.op.look) == (l.letter, l.w, l.look)
                        };
                        if let Some(s) = selected.filter(same) {
                            self.selection = Some(Selection { op: *l, seen, ..s });
                        }
                    }
                    out.letters.insert(
                        (l.letter, l.w as u32, l.look),
                        (height, Drawn { glyphs, marks }),
                    );
                }
                Op::Compose(c) if out.compose.is_none() => {
                    if let (Some(t), Some(look)) = (
                        self.store.talk_of(c.talk as i32),
                        look_of(i32::from(c.look)),
                    ) {
                        let caret = (focus == Some(c.node)).then_some(t.draft.caret());
                        let text = Zeroizing::new(t.draft.text().to_string());
                        let drawn = self.boxed(look, c.w, c.h, c.color, &text, caret, None);
                        out.compose = Some((*c, drawn));
                    }
                }
                Op::Find(f) if out.find.is_none() => {
                    if let Some(look) = look_of(i32::from(f.look)) {
                        let q = Zeroizing::new(self.find.query().to_string());
                        let caret = (focus == Some(f.node)).then_some(q.len());
                        let count = (!q.is_empty()).then(|| self.find.count());
                        let drawn = self.boxed(look, f.w, f.h, f.color, &q, caret, count);
                        out.find = Some((*f, drawn));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The marks of the search's hits in the letter at a pair: each hit's
    /// lines, the one the user is at stronger.
    fn marks_of(&mut self, key: PairKey) -> Marks {
        if let Some(m) = self.marks.get(&key) {
            return m.clone();
        }
        let h = key.0;
        let hits: Vec<_> = self
            .find
            .hits()
            .iter()
            .filter(|hit| hit.letter == h)
            .copied()
            .collect();
        let at = self.find.at();
        let mut marks = Vec::new();
        let scale = self.scale;
        let px = |v: f32| (v * scale).round() as i32;
        for hit in hits {
            let color = if Some(hit) == at { HIT_AT } else { HIT };
            for [l, t, r, b] in self.span(key, hit.start, hit.end) {
                marks.push(([px(l), px(t), px(r), px(b)], color));
            }
        }
        self.marks.insert(key, marks.clone());
        marks
    }

    /// The bytes `start` to `end` of the letter at a pair, one rectangle
    /// for each line they are on, in logical pixels from its top left
    /// (left, top, right, bottom).
    fn span(&mut self, key: PairKey, start: usize, end: usize) -> Vec<[f32; 4]> {
        let (h, width, look) = key;
        let Some(text) = self.store.text(h) else {
            return Vec::new();
        };
        let places = self.looks.places(look, width as f32, text, &[start, end]);
        let [(x0, l0), (x1, l1)] = places[..] else {
            return Vec::new();
        };
        let line = Looks::size_px(look) * vy_render::text::LINE_HEIGHT_FACTOR;
        (l0..=l1)
            .map(|k| {
                let left = if k == l0 { x0 } else { 0.0 };
                let right = if k == l1 { x1 } else { width as f32 };
                let top = k as f32 * line;
                [left, top, right, top + line]
            })
            .collect()
    }

    /// A box's pixels: `text` laid out in `look` at its width less the
    /// padding, moved up so that the caret's line is in the box, with the
    /// caret, and the count of hits at the right for a search box.
    #[allow(clippy::too_many_arguments)]
    fn boxed(
        &mut self,
        look: u8,
        w: f32,
        h: f32,
        color: u32,
        text: &str,
        caret: Option<usize>,
        count: Option<usize>,
    ) -> Drawn {
        let s = self.scale;
        let line = Looks::size_px(look) * vy_render::text::LINE_HEIGHT_FACTOR;
        let count = count.map(|n| match self.find.at() {
            Some(at) => {
                let i = self.find.hits().iter().position(|x| *x == at).unwrap_or(0);
                format!("{} / {n}", i + 1)
            }
            None => format!("{n}"),
        });
        let count_w = count.as_ref().map_or(0.0, |c| {
            let (engine, style) = self.looks.engine(look);
            engine.measure(style, f32::INFINITY, c).map_or(0.0, |z| z.w)
        });
        let width = (w - 2.0 * PAD - count_w - if count_w > 0.0 { PAD } else { 0.0 }).max(1.0);
        let place = caret.map(|c| {
            self.looks
                .places(look, width, text, &[c])
                .first()
                .copied()
                .unwrap_or((0.0, 0))
        });
        let lines = (self.looks.height(look, width as i32, text) / line).round() as usize;
        let shown = ((h - 2.0 * PAD) / line).floor().max(1.0) as usize;
        let last = place.map_or(lines.saturating_sub(1), |p| p.1);
        let up = last.saturating_sub(shown - 1) as f32 * line;
        let top = if lines <= 1 {
            ((h - line) / 2.0).max(0.0)
        } else {
            PAD - up
        };
        let mut glyphs: Vec<_> =
            glyphs_of(&mut self.looks, look, width, s, (PAD, top), text).to_vec();
        if let Some(c) = &count {
            let x = w - PAD - count_w;
            glyphs.extend(
                glyphs_of(
                    &mut self.looks,
                    look,
                    f32::INFINITY,
                    s,
                    (x, top.max(0.0)),
                    c,
                )
                .iter()
                .cloned(),
            );
        }
        let px = |v: f32| (v * s).round() as i32;
        let marks = place
            .map(|(x, k)| {
                let (x, y) = (PAD + x, top + k as f32 * line);
                vec![(
                    [px(x), px(y), px(x + CARET_W).max(px(x) + 1), px(y + line)],
                    color,
                )]
            })
            .unwrap_or_default();
        Drawn {
            glyphs: glyphs.into(),
            marks,
        }
    }
}

/// Glyphs of `text` in `look` wrapped at `width`, at `origin` in logical
/// pixels, rasterized at `scale`.
fn glyphs_of(
    looks: &mut Looks,
    look: u8,
    width: f32,
    scale: f32,
    origin: (f32, f32),
    text: &str,
) -> Glyphs {
    let (engine, style) = looks.engine(look);
    let mut out = Vec::new();
    let _ = engine.rasterize(style, origin, width, scale, text, |g| {
        out.push((g.x, g.y, g.image.clone()));
    });
    out.into()
}

/// An editing key in a draft or a query: whether it changed anything.
fn edit(d: &mut crate::Draft, k: i32) -> bool {
    match k {
        key::BACKSPACE => d.backspace(),
        key::DELETE => d.delete(),
        key::LEFT | key::RIGHT | key::HOME | key::END => {
            let before = d.caret();
            match k {
                key::LEFT => d.left(),
                key::RIGHT => d.right(),
                key::HOME => d.home(),
                _ => d.end(),
            }
            d.caret() != before
        }
        _ => false,
    }
}
