//! `vy_event` arguments decoded per SPEC appendix A (SPEC-A.2.1, SPEC-5.1.3).

use crate::error::{check, VyError};
use crate::from_x100;
use crate::sem::NodeId;
use vy_abi::{cap, event as kind, modifier};

/// Pointer buttons as `POINTER_DOWN`/`POINTER_UP` name them and
/// `POINTER_MOVE` masks them: 1 primary, 2 secondary, 3 middle, 4 back,
/// 5 forward, with `button::mask(n)` the bit for a held button (SPEC-A.2.2).
pub use vy_abi::button;
/// Why the mouse lock was let go: `b` of [`Event::PointerLock`] (ABI 1.2).
pub use vy_abi::lock;
/// The gamepad's buttons, as [`Pad::down`] takes them: `pad::SOUTH`,
/// `pad::LEFT_SHOULDER` and so on (SPEC-L.33.1, ABI 1.9).
pub use vy_abi::pad;

/// The six capabilities of 1.0 (SPEC-8.2.1) and `identity` of 1.4
/// (SPEC-G.2.1), numbered as `KIND_CAPABILITY` carries them
/// (SPEC-A.4.1). A page never needs `vy_abi` for this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Capability {
    /// `net`: `fetch_*` to the origins the manifest lists.
    Net = cap::NET,
    /// `storage`: `state_*`.
    Storage = cap::STORAGE,
    /// `clipboard`: `clipboard_*`.
    Clipboard = cap::CLIPBOARD,
    /// `hires_time`: 10 µs resolution from `now_ms`.
    HiresTime = cap::HIRES_TIME,
    /// `ime`: `ime_begin`/`ime_end`.
    Ime = cap::IME,
    /// `persist_frame`: frames while the tab is hidden.
    PersistFrame = cap::PERSIST_FRAME,
    /// `identity`: `id_sign` (ABI 1.4). Granted by the user the first
    /// time the page asks, never before.
    Identity = cap::IDENTITY,
    /// `messaging`: Brev's `msg_*` (ABI 1.7). Granted by the user the
    /// first time the page asks, never before.
    Messaging = cap::MESSAGING,
}

impl Capability {
    /// All of them, in id order.
    pub const ALL: [Capability; 8] = [
        Capability::Net,
        Capability::Storage,
        Capability::Clipboard,
        Capability::HiresTime,
        Capability::Ime,
        Capability::PersistFrame,
        Capability::Identity,
        Capability::Messaging,
    ];

    /// The capability with this id, or `None` outside 1..=8 (a later
    /// version's capability, SPEC-A.4.1).
    pub fn from_id(id: i32) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    /// The id as `KIND_CAPABILITY` carries it.
    pub const fn id(self) -> i32 {
        self as i32
    }

    /// The canonical manifest name (SPEC-8.2.1).
    pub fn name(self) -> &'static str {
        cap::name_any(self.id()).unwrap_or("")
    }
}

/// Modifier keys held during an input event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers(pub i32);

impl Modifiers {
    /// Shift.
    pub fn shift(self) -> bool {
        self.0 & modifier::SHIFT != 0
    }
    /// Control.
    pub fn ctrl(self) -> bool {
        self.0 & modifier::CTRL != 0
    }
    /// Alt/Option.
    pub fn alt(self) -> bool {
        self.0 & modifier::ALT != 0
    }
    /// Command/Windows.
    pub fn meta(self) -> bool {
        self.0 & modifier::META != 0
    }
    /// The shortcut modifier, by the host's own rule: Ctrl without Alt
    /// (Ctrl+Alt is AltGr on Windows and X11, which types a character), or
    /// Meta (Cmd on macOS).
    pub fn shortcut(self) -> bool {
        self.ctrl() && !self.alt() || self.meta()
    }
}

/// The gamepad's state (SPEC-L.33, ABI 1.9), at rest by default. Keep the
/// last one: it is what is held, and with the one before it what was just
/// pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pad {
    /// The buttons that are down, one bit each ([`pad`]).
    pub buttons: i32,
    /// The left stick, −1 to 1: right and down are positive, as on the
    /// screen. The client has made a stick that rests exactly 0.
    pub left: (f32, f32),
    /// The right stick.
    pub right: (f32, f32),
    /// The triggers, 0 let go to 1 all the way in, the left first.
    pub triggers: (f32, f32),
}

impl Pad {
    /// Whether any of `buttons` is down.
    pub fn down(&self, buttons: i32) -> bool {
        self.buttons & buttons != 0
    }

    /// Whether any of `buttons` went down between `before` and this one.
    pub fn pressed(&self, before: &Pad, buttons: i32) -> bool {
        self.buttons & !before.buttons & buttons != 0
    }

    /// From the arguments of a `PAD`.
    pub(crate) fn decode(a: i32, b: i32, c: i32, d: i32) -> Self {
        let part = |v: i32| {
            let (first, second) = pad::halves(v);
            let full = pad::FULL as f32;
            (first as f32 / full, second as f32 / full)
        };
        Self {
            buttons: a,
            left: part(b),
            right: part(c),
            triggers: part(d),
        }
    }
}

/// One event as the host delivers it. Coordinates are logical pixels; the
/// ABI carries them × 100.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event<'a> {
    /// Pointer moved; `buttons` is the mask of buttons held.
    PointerMove {
        /// X.
        x: f32,
        /// Y.
        y: f32,
        /// Buttons held: bit `n - 1` for button `n` (`button::mask`, SPEC-A.2.2).
        buttons: i32,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// A pointer button was pressed.
    PointerDown {
        /// X.
        x: f32,
        /// Y.
        y: f32,
        /// The button, 1 primary .. 5 forward (`button`, SPEC-A.2.2).
        button: i32,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// A pointer button was released.
    PointerUp {
        /// X.
        x: f32,
        /// Y.
        y: f32,
        /// The button, 1 primary .. 5 forward (`button`, SPEC-A.2.2).
        button: i32,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// Scroll by `(dx, dy)`, in pixels or in lines.
    Scroll {
        /// Horizontal delta.
        dx: f32,
        /// Vertical delta; positive scrolls content up.
        dy: f32,
        /// True when the deltas are lines, not pixels.
        lines: bool,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// A key went down.
    KeyDown {
        /// USB HID usage code.
        code: i32,
        /// Modifier keys.
        modifiers: Modifiers,
        /// True for auto-repeat.
        repeat: bool,
    },
    /// A key went up.
    KeyUp {
        /// USB HID usage code.
        code: i32,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// Committed text, written by the host into a `vy_alloc` buffer (SPEC-5.1.6).
    TextInput {
        /// The text.
        text: &'a str,
    },
    /// Composition in progress; `caret` is a byte offset into `text`.
    ImeCompose {
        /// The composing text.
        text: &'a str,
        /// Caret position.
        caret: i32,
    },
    /// The pointer left the page; hover state should be cleared.
    PointerLeave,
    /// The client's answer to [`crate::id::sign`] (SPEC-G.2.3, ABI 1.4):
    /// one for each request that got an id.
    IdSigned {
        /// The request, as `id::sign` returned it.
        request: i32,
        /// The assertion, for the page's server and for this event only:
        /// copy it or send it before returning. Or why there is none:
        /// `Denied` (the user said no, or has no identity in the client),
        /// `Net` (the identity's service could not be reached) or `Oom`
        /// (the page had no room for it).
        assertion: Result<&'a [u8], VyError>,
    },
    /// The client's answer to a request of [`crate::msg`] (SPEC-J.2.5,
    /// ABI 1.7): one for each request that got an id.
    MsgDone {
        /// The request, as `msg::publish`, `msg::prove`, `msg::seal_to`,
        /// `msg::seal_in` or `msg::open` returned it.
        request: i32,
        /// The answer's bytes, for this event only: read them
        /// ([`crate::msg::sealed`], [`crate::msg::opened`]) or copy them
        /// before returning. Or why there are none: `Denied`, `Arg`, `Net`
        /// (a certificate that has run out: try again later) or `Oom`.
        answer: Result<&'a [u8], VyError>,
    },
    /// The height of a sealed letter (SPEC-K.2.4, ABI 1.8): the answer to
    /// [`crate::sealed::measure`].
    MsgSize {
        /// The request, as `sealed::measure` returned it.
        request: i32,
        /// The height in logical pixels, or why there is none.
        height: Result<f32, VyError>,
        /// The width it was laid out at: a multiple of 64.
        width: i32,
    },
    /// What the client's compose box sent (SPEC-K.2.8, ABI 1.8): read it
    /// with [`crate::sealed::sent`] and give the envelope to the relay.
    MsgSent {
        /// The talk the user wrote in.
        talk: i32,
        /// The answer's bytes, for this event only, or why there are
        /// none: `Net` (a certificate that has run out; the text stays in
        /// the box) or `Oom`.
        answer: Result<&'a [u8], VyError>,
    },
    /// The search hit the user went to in the client's search box
    /// (SPEC-K.2.9, ABI 1.8): show the letter, with the hit at `y` in it.
    MsgShow {
        /// The letter's handle.
        letter: i32,
        /// The hit's y in the letter, in logical pixels.
        y: f32,
    },
    /// The mouse was locked for the page, or let go (SPEC-E.2.2, ABI 1.2).
    PointerLock {
        /// True: locked; the page gets [`Event::PointerDelta`] and no
        /// pointer moves until it is let go.
        locked: bool,
        /// Why it was let go or not given: `lock::BY_PAGE`, `BY_USER`
        /// (Escape), `BY_CLIENT`, `UNAVAILABLE` (not now: ask again at the
        /// next press) or `UNSUPPORTED` (not in this client)
        /// (`vy_abi::lock`); 0 when locked.
        why: i32,
    },
    /// The locked mouse moved (SPEC-E.2.3, ABI 1.2): the sum since the last
    /// one, at most one between two frames.
    PointerDelta {
        /// Right.
        dx: f32,
        /// Down.
        dy: f32,
        /// Buttons held.
        buttons: i32,
        /// Modifier keys.
        modifiers: Modifiers,
    },
    /// The gamepad's state changed (SPEC-L.33, ABI 1.9): all of it, at
    /// most once before each frame. None comes before the user has pressed
    /// a button while the page is shown, and one at rest comes when the
    /// page is hidden or the window loses focus.
    Pad(Pad),
    /// Keyboard focus moved to or from a semantic node: the host moved it
    /// with Tab, Shift+Tab or a pointer press (SPEC-10.3.1); the page draws
    /// the ring (SPEC-10.3.3).
    Focus {
        /// The node.
        node: NodeId,
        /// True when the node gained focus.
        gained: bool,
        /// True when the change came from the keyboard, false from the pointer.
        keyboard: bool,
    },
    /// A `fetch_begin` request finished.
    FetchDone {
        /// The request.
        request: i32,
        /// HTTP status or negative error code.
        status: i32,
        /// Bytes available to `fetch_read`.
        bytes: i32,
    },
    /// The tab became visible or hidden.
    Visibility {
        /// True when visible.
        visible: bool,
    },
    /// The frame budget was exceeded (SPEC-5.3.3).
    Budget {
        /// Logical milliseconds used.
        used_ms: i32,
        /// Logical milliseconds allowed.
        allowed_ms: i32,
        /// True on the final warning before a forced `vy_suspend`.
        last_warning: bool,
    },
    /// A capability was granted or revoked (SPEC-A.4.1). A capability id
    /// this SDK does not know arrives as [`Event::Unknown`].
    Capability {
        /// The capability.
        cap: Capability,
        /// True when granted.
        granted: bool,
    },
    /// A kind, or a capability id, this SDK does not know (SPEC-A.2.1,
    /// SPEC-A.4.1: new kinds and capabilities get new numbers).
    Unknown {
        /// Kind.
        kind: i32,
        /// First argument.
        a: i32,
        /// Second argument.
        b: i32,
        /// Third argument.
        c: i32,
        /// Fourth argument.
        d: i32,
    },
}

fn utf8(bytes: &[u8]) -> Option<&str> {
    core::str::from_utf8(bytes).ok()
}

impl<'a> Event<'a> {
    /// Decode the arguments of `vy_event`. `bytes` resolves the `(ptr, len)`
    /// of `TEXT_INPUT`, `IME_COMPOSE` and `ID_SIGNED` into the buffer the
    /// host wrote; when it returns `None`, or the bytes of a text are not
    /// UTF-8, the event is delivered as [`Event::Unknown`].
    pub fn decode(
        kind: i32,
        a: i32,
        b: i32,
        c: i32,
        d: i32,
        bytes: impl FnOnce(i32, i32) -> Option<&'a [u8]>,
    ) -> Self {
        let unknown = Event::Unknown { kind, a, b, c, d };
        let at = match kind {
            kind::TEXT_INPUT | kind::IME_COMPOSE => Some((a, b)),
            kind::ID_SIGNED | kind::MSG_DONE | kind::MSG_SENT => Some((c, d)),
            _ => None,
        };
        let buf = at.and_then(|(p, l)| bytes(p, l));
        match kind {
            kind::POINTER_MOVE => Event::PointerMove {
                x: from_x100(a),
                y: from_x100(b),
                buttons: c,
                modifiers: Modifiers(d),
            },
            kind::POINTER_DOWN => Event::PointerDown {
                x: from_x100(a),
                y: from_x100(b),
                button: c,
                modifiers: Modifiers(d),
            },
            kind::POINTER_UP => Event::PointerUp {
                x: from_x100(a),
                y: from_x100(b),
                button: c,
                modifiers: Modifiers(d),
            },
            kind::SCROLL => Event::Scroll {
                dx: from_x100(a),
                dy: from_x100(b),
                lines: c == 1,
                modifiers: Modifiers(d),
            },
            kind::KEY_DOWN => Event::KeyDown {
                code: a,
                modifiers: Modifiers(b),
                repeat: c != 0,
            },
            kind::KEY_UP => Event::KeyUp {
                code: a,
                modifiers: Modifiers(b),
            },
            kind::TEXT_INPUT => match buf.and_then(utf8) {
                Some(text) => Event::TextInput { text },
                None => unknown,
            },
            kind::IME_COMPOSE => match buf.and_then(utf8) {
                Some(text) => Event::ImeCompose { text, caret: c },
                None => unknown,
            },
            kind::POINTER_LEAVE => Event::PointerLeave,
            // `check` is the function every import's status goes through:
            // a page that never asks for an assertion pays a call for
            // this arm, not a second table of codes.
            kind::ID_SIGNED | kind::MSG_DONE => {
                let answer = match (check(b), buf) {
                    (Err(why), _) => Err(why),
                    (Ok(_), Some(bytes)) if !bytes.is_empty() => Ok(bytes),
                    _ => return unknown,
                };
                if kind == kind::MSG_DONE {
                    Event::MsgDone { request: a, answer }
                } else {
                    Event::IdSigned {
                        request: a,
                        assertion: answer,
                    }
                }
            }
            kind::MSG_SIZE => Event::MsgSize {
                request: a,
                height: check(b).map(|_| from_x100(c)),
                width: d,
            },
            kind::MSG_SENT => {
                let answer = match (check(b), buf) {
                    (Err(why), _) => Err(why),
                    (Ok(_), Some(bytes)) if !bytes.is_empty() => Ok(bytes),
                    _ => return unknown,
                };
                Event::MsgSent { talk: a, answer }
            }
            kind::MSG_SHOW => Event::MsgShow {
                letter: a,
                y: from_x100(b),
            },
            kind::POINTER_LOCK => Event::PointerLock {
                locked: a == 1,
                why: b,
            },
            kind::PAD => Event::Pad(Pad::decode(a, b, c, d)),
            kind::POINTER_DELTA => Event::PointerDelta {
                dx: from_x100(a),
                dy: from_x100(b),
                buttons: c,
                modifiers: Modifiers(d),
            },
            kind::FOCUS => Event::Focus {
                node: NodeId(a),
                gained: b == 1,
                keyboard: c == 1,
            },
            kind::FETCH_DONE => Event::FetchDone {
                request: a,
                status: b,
                bytes: c,
            },
            kind::VISIBILITY => Event::Visibility { visible: a == 1 },
            kind::BUDGET => Event::Budget {
                used_ms: a,
                allowed_ms: b,
                last_warning: c == 1,
            },
            kind::CAPABILITY => match Capability::from_id(a) {
                Some(cap) => Event::Capability {
                    cap,
                    granted: b == 1,
                },
                None => unknown,
            },
            _ => unknown,
        }
    }
}

/// USB HID usage codes of keys pages commonly handle (SPEC-A.2.1: `KEY_DOWN`
/// carries USB HID keycodes). Tab never reaches a page: the host turns it
/// into `FOCUS` events (SPEC-10.3.1).
pub mod key {
    /// Return / Enter.
    pub const ENTER: i32 = vy_abi::key::ENTER;
    /// Escape.
    pub const ESCAPE: i32 = vy_abi::key::ESCAPE;
    /// Backspace.
    pub const BACKSPACE: i32 = 0x2A;
    /// Tab; consumed by the host, listed so a page can name it.
    pub const TAB: i32 = vy_abi::key::TAB;
    /// Left Shift; the host reports it as modifier bit 1 too (SPEC-A.5.1).
    pub const SHIFT_LEFT: i32 = vy_abi::key::SHIFT_LEFT;
    /// Right Shift.
    pub const SHIFT_RIGHT: i32 = vy_abi::key::SHIFT_RIGHT;
    /// Space.
    pub const SPACE: i32 = 0x2C;
    /// Delete forward.
    pub const DELETE: i32 = 0x4C;
    /// Home.
    pub const HOME: i32 = 0x4A;
    /// Page Up.
    pub const PAGE_UP: i32 = 0x4B;
    /// End.
    pub const END: i32 = 0x4D;
    /// Page Down.
    pub const PAGE_DOWN: i32 = 0x4E;
    /// Right arrow.
    pub const RIGHT: i32 = 0x4F;
    /// Left arrow.
    pub const LEFT: i32 = 0x50;
    /// Down arrow.
    pub const DOWN: i32 = 0x51;
    /// Up arrow.
    pub const UP: i32 = 0x52;
    /// The letter A; with Ctrl (Cmd on macOS) "select all" in a text field.
    pub const A: i32 = 0x04;
    /// The letter C; with Ctrl (Cmd) "copy", the copy gesture of SPEC-8.2.4.
    pub const C: i32 = 0x06;
    /// The letter V; Ctrl+V (Cmd+V) is consumed by the host, which delivers
    /// the clipboard as `TEXT_INPUT` (SPEC-8.2.4).
    pub const V: i32 = 0x19;
    /// The letter X; with Ctrl (Cmd) "cut", a copy gesture too.
    pub const X: i32 = 0x1B;
}
