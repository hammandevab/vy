//! What a player does, whatever they do it with: a key, the mouse, a
//! gamepad, or the one a phone draws on the glass.
//!
//! A page lists its acts once, each with a key, a button of the mouse and one
//! of the gamepad, and asks for the act: [`Acts::takes`] once for each press,
//! [`Acts::holds`] while it is held. The player may change them, and the
//! screen says the right button: [`Acts::sign`] names what was used last.
//!
//! ```ignore
//! const LEAP: usize = 4;
//! static ACTS: [Act; 6] = [
//!     Act::key("ahead", key::W), Act::key("left", key::A), Act::key("back", key::S), Act::key("right", key::D),
//!     Act::key("leap", key::SPACE).pad(pad::SOUTH),
//!     Act::mouse("hew", button::PRIMARY).pad(pad::WEST),
//! ];
//! // In event, while the game goes on:
//! if self.acts.event(&event) { return true; }
//! // In each frame:
//! let go = self.acts.way([0, 1, 2, 3]);              // the four keys, or the left stick
//! self.cam.turn(self.acts.looks(dt));                // the mouse, or the right stick
//! if self.acts.takes(LEAP) { .. }
//! // A menu opens: nothing that is held counts any more.
//! self.acts.rests();
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::event::{button, pad};
use crate::math::sqrt;
use crate::{wire, Event};

/// The keys of a keyboard by what stands on them in the United States: the
/// place is what counts (USB HID, SPEC-A.3.1).
pub mod key {
    /// The key of an upper-case letter, A to Z.
    pub const fn letter(c: char) -> i32 {
        c as i32 - 'A' as i32 + 0x04
    }
    /// W.
    pub const W: i32 = letter('W');
    /// A.
    pub const A: i32 = letter('A');
    /// S.
    pub const S: i32 = letter('S');
    /// D.
    pub const D: i32 = letter('D');
    /// E.
    pub const E: i32 = letter('E');
    /// Q.
    pub const Q: i32 = letter('Q');
    /// The 1 over the letters; the others follow, 0 last.
    pub const ONE: i32 = 0x1E;
    /// Enter.
    pub const ENTER: i32 = 0x28;
    /// Escape. While the mouse is locked it is the client's.
    pub const ESCAPE: i32 = 0x29;
    /// Tab: the client's own in a page with a semantic tree.
    pub const TAB: i32 = 0x2B;
    /// The space bar.
    pub const SPACE: i32 = 0x2C;
    /// Right, left, down and up.
    pub const RIGHT: i32 = 0x4F;
    /// See [`RIGHT`].
    pub const LEFT: i32 = 0x50;
    /// See [`RIGHT`].
    pub const DOWN: i32 = 0x51;
    /// See [`RIGHT`].
    pub const UP: i32 = 0x52;
    /// Left Ctrl: a page has it only while the mouse is locked.
    pub const CTRL: i32 = 0xE0;
    /// Left shift.
    pub const SHIFT: i32 = 0xE1;
}

/// The triggers of a gamepad as buttons, beside those of [`pad`].
pub mod trigger {
    /// The left one.
    pub const LEFT: i32 = 1 << 20;
    /// The right one.
    pub const RIGHT: i32 = 1 << 21;
}

/// Something one can do, and with what from the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Act {
    /// The page's name for it: under this it is kept, so it stays the same.
    pub name: &'static str,
    bind: Bind,
}

/// With what an act is done. 0 is with nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bind {
    /// Keys ([`key`]).
    pub keys: [i32; 2],
    /// A button of the mouse ([`button`]).
    pub mouse: i32,
    /// Buttons of a gamepad, one bit each ([`pad`], [`trigger`]).
    pub pad: i32,
}

impl Act {
    const fn new(name: &'static str) -> Self {
        Act {
            name,
            bind: Bind {
                keys: [0; 2],
                mouse: 0,
                pad: 0,
            },
        }
    }

    /// Done with key `code`.
    pub const fn key(name: &'static str, code: i32) -> Self {
        let mut act = Self::new(name);
        act.bind.keys[0] = code;
        act
    }

    /// Done with a button of the mouse.
    pub const fn mouse(name: &'static str, button: i32) -> Self {
        let mut act = Self::new(name);
        act.bind.mouse = button;
        act
    }

    /// Or with this key too.
    pub const fn or(mut self, code: i32) -> Self {
        let k = if self.bind.keys[0] == 0 { 0 } else { 1 };
        self.bind.keys[k] = code;
        self
    }

    /// Or with this button of a gamepad.
    pub const fn pad(mut self, button: i32) -> Self {
        self.bind.pad = button;
        self
    }
}

/// One thing an act can be done with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// A key.
    Key(i32),
    /// A button of the mouse.
    Mouse(i32),
    /// A button of the gamepad.
    Pad(i32),
}

/// What the keys and buttons without a letter are called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Words {
    /// Space, shift, Ctrl, Enter and Tab.
    pub keys: [&'static str; 5],
    /// The left, the right, the middle, the back and the forward button.
    pub mouse: [&'static str; 5],
}

impl Words {
    /// In English.
    pub const ENGLISH: Words = Words {
        keys: ["Space", "Shift", "Ctrl", "Enter", "Tab"],
        mouse: [
            "left button",
            "right button",
            "middle button",
            "back button",
            "forward button",
        ],
    };
    /// In Swedish.
    pub const SWEDISH: Words = Words {
        keys: ["Mellanslag", "Skift", "Ctrl", "Enter", "Tabb"],
        mouse: [
            "vänster musknapp",
            "höger musknapp",
            "mittknappen",
            "bakåtknappen",
            "framåtknappen",
        ],
    };
}

impl Sign {
    /// What to write on the screen.
    pub fn name(self, words: &Words) -> String {
        let said = match self {
            Sign::Key(code) => match code {
                0x04..=0x1D => return String::from((b'A' + (code - 0x04) as u8) as char),
                0x1E..=0x27 => {
                    return String::from((b'0' + ((code - 0x1D) % 10) as u8) as char);
                }
                0x3A..=0x45 => return alloc::format!("F{}", code - 0x39),
                key::SPACE => words.keys[0],
                key::SHIFT | 0xE5 => words.keys[1],
                key::CTRL | 0xE4 => words.keys[2],
                key::ENTER => words.keys[3],
                key::TAB => words.keys[4],
                key::ESCAPE => "Esc",
                key::RIGHT => "→",
                key::LEFT => "←",
                key::DOWN => "↓",
                key::UP => "↑",
                _ => return alloc::format!("0x{code:X}"),
            },
            Sign::Mouse(n) => words.mouse.get(n as usize - 1).copied().unwrap_or("?"),
            Sign::Pad(bits) => match bits & bits.wrapping_neg() {
                pad::SOUTH => "A",
                pad::EAST => "B",
                pad::WEST => "X",
                pad::NORTH => "Y",
                pad::LEFT_SHOULDER => "LB",
                pad::RIGHT_SHOULDER => "RB",
                pad::LEFT_STICK => "L3",
                pad::RIGHT_STICK => "R3",
                pad::UP => "↑",
                pad::DOWN => "↓",
                pad::LEFT => "←",
                pad::RIGHT => "→",
                pad::START => "Start",
                pad::SELECT => "Select",
                trigger::LEFT => "LT",
                trigger::RIGHT => "RT",
                _ => "?",
            },
        };
        said.into()
    }
}

/// How an act is kept: by its name, so that another page's list does no harm.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    name: String,
    keys: [i32; 2],
    mouse: i32,
    pad: i32,
}
wire!(struct Kept { name, keys, mouse, pad });

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Last {
    #[default]
    Keys,
    Pad,
}

/// What is down of it all.
#[derive(Clone, Debug, Default, PartialEq)]
struct Down {
    keys: Vec<i32>,
    mouse: i32,
    pad: i32,
}

impl Down {
    fn does(&self, bind: &Bind) -> bool {
        self.keys.iter().any(|k| bind.keys.contains(k))
            || bind.mouse > 0 && self.mouse & button::mask(bind.mouse) != 0
            || bind.pad != 0 && self.pad & bind.pad != 0
    }
}

/// The acts of a page and what is done of them now.
#[derive(Clone, Debug)]
pub struct Acts<const N: usize> {
    acts: &'static [Act; N],
    binds: [Bind; N],
    down: Down,
    /// What has been down since before the page began to listen again: it
    /// counts first when it has been let go.
    old: Down,
    pressed: [bool; N],
    gone: [bool; N],
    sticks: [(f32, f32); 2],
    moved: [f32; 2],
    last: Last,
    /// How much a pixel of the mouse turns, in radians, and how much the
    /// right stick does all the way out, in radians a second.
    pub turns: (f32, f32),
}

impl<const N: usize> Acts<N> {
    /// With what the page's list says.
    pub fn new(acts: &'static [Act; N]) -> Self {
        Acts {
            acts,
            binds: acts.map(|a| a.bind),
            down: Down::default(),
            old: Down::default(),
            pressed: [false; N],
            gone: [false; N],
            sticks: [(0.0, 0.0); 2],
            moved: [0.0; 2],
            last: Last::Keys,
            turns: (0.0024, 2.8),
        }
    }

    /// Whether `event` was a key, a button or a movement of the player's.
    pub fn event(&mut self, event: &Event<'_>) -> bool {
        let before = self.fresh(&self.down);
        let was = self.binds.map(|b| before.does(&b));
        let mut last = Last::Keys;
        match event {
            Event::KeyDown { code, repeat, .. } => {
                if !repeat && !self.down.keys.contains(code) {
                    self.down.keys.push(*code);
                }
                // One that is nobody's is the page's.
                if !self.binds.iter().any(|b| b.keys.contains(code)) {
                    return false;
                }
            }
            Event::KeyUp { code, .. } => {
                self.down.keys.retain(|k| k != code);
                self.old.keys.retain(|k| k != code);
                if !self.binds.iter().any(|b| b.keys.contains(code)) {
                    return false;
                }
                last = self.last;
            }
            Event::PointerDown { button, .. } => self.down.mouse |= button::mask(*button),
            Event::PointerUp { button, .. } => self.down.mouse &= !button::mask(*button),
            // What is held is said here as well: a button that went down or
            // up where nobody told of it.
            Event::PointerMove { buttons, .. } => self.down.mouse = *buttons,
            Event::PointerDelta {
                dx, dy, buttons, ..
            } => {
                self.down.mouse = *buttons;
                self.moved[0] += dx;
                self.moved[1] += dy;
            }
            Event::Pad(p) => {
                self.sticks = [p.left, p.right];
                self.down.pad = p.buttons
                    | if p.triggers.0 > 0.5 { trigger::LEFT } else { 0 }
                    | if p.triggers.1 > 0.5 {
                        trigger::RIGHT
                    } else {
                        0
                    };
                last = Last::Pad;
            }
            // Nobody tells of what is let go while the page is not there.
            Event::PointerLock { locked: false, .. } | Event::Visibility { visible: false } => {
                self.rests();
                if matches!(event, Event::Visibility { .. }) {
                    (self.down, self.old) = (Down::default(), Down::default());
                    self.sticks = [(0.0, 0.0); 2];
                }
                return false;
            }
            _ => return false,
        }
        self.old.mouse &= self.down.mouse;
        self.old.pad &= self.down.pad;
        let now = self.fresh(&self.down);
        for (k, bind) in self.binds.iter().enumerate() {
            let is = now.does(bind);
            self.pressed[k] |= is && !was[k];
            self.gone[k] |= was[k] && !is;
        }
        // A pad lying on the table says a little now and then.
        let far = |(x, y): (f32, f32)| x * x + y * y > 0.09;
        if last == Last::Keys || self.down.pad != 0 || self.sticks.into_iter().any(far) {
            self.last = last;
        }
        true
    }

    /// Of what is down, what went down since the page listens.
    fn fresh(&self, down: &Down) -> Down {
        Down {
            keys: down
                .keys
                .iter()
                .copied()
                .filter(|k| !self.old.keys.contains(k))
                .collect(),
            mouse: down.mouse & !self.old.mouse,
            pad: down.pad & !self.old.pad,
        }
    }

    /// Whether act `k` has been pressed since last asked: once for each.
    pub fn takes(&mut self, k: usize) -> bool {
        core::mem::take(&mut self.pressed[k])
    }

    /// Whether it has been let go of since last asked.
    pub fn let_go(&mut self, k: usize) -> bool {
        core::mem::take(&mut self.gone[k])
    }

    /// Whether it is held.
    pub fn holds(&self, k: usize) -> bool {
        self.fresh(&self.down).does(&self.binds[k])
    }

    /// Which way the player wants to go: to the right and ahead, 1 at most.
    /// `keys` are the acts ahead, left, back and right; the left stick does
    /// as well.
    pub fn way(&self, keys: [usize; 4]) -> [f32; 2] {
        let held = |k: usize| f32::from(u8::from(self.holds(keys[k])));
        let (x, y) = self.sticks[0];
        let way = [held(3) - held(1) + x, held(0) - held(2) - y];
        let long = sqrt(way[0] * way[0] + way[1] * way[1]);
        if long > 1.0 {
            way.map(|v| v / long)
        } else {
            way
        }
    }

    /// How far the eye is turned since last asked, to the right and down, in
    /// radians, for [`Follow::turn`](crate::follow::Follow::turn): `dt`
    /// seconds of the right stick and what the mouse has moved.
    pub fn looks(&mut self, dt: f32) -> [f32; 2] {
        let moved = core::mem::take(&mut self.moved);
        let (x, y) = self.sticks[1];
        // Finer near the middle.
        let bent = |v: f32| v * v.abs();
        [
            moved[0] * self.turns.0 + bent(x) * self.turns.1 * dt,
            moved[1] * self.turns.0 + bent(y) * 0.7 * self.turns.1 * dt,
        ]
    }

    /// A menu opens or closes, or the game begins: nothing that is down
    /// counts any more until it has been let go, and no press is left over.
    pub fn rests(&mut self) {
        self.old = self.down.clone();
        self.pressed = [false; N];
        self.gone = [false; N];
        self.moved = [0.0; 2];
    }

    /// With what act `k` is done, as the player last did something: for "press
    /// E" on the screen. `None` when there is nothing.
    pub fn sign(&self, k: usize) -> Option<Sign> {
        let b = &self.binds[k];
        let key = b.keys.iter().find(|c| **c != 0).map(|c| Sign::Key(*c));
        let mouse = (b.mouse > 0).then_some(Sign::Mouse(b.mouse));
        let pad = (b.pad != 0).then_some(Sign::Pad(b.pad));
        match self.last {
            // The page's own list says which of the two is the usual one.
            Last::Keys if self.acts[k].bind.mouse > 0 => mouse.or(key).or(pad),
            Last::Keys => key.or(mouse).or(pad),
            Last::Pad => pad.or(key).or(mouse),
        }
    }

    /// Whether the player last used a gamepad, or the one on the glass.
    pub fn by_pad(&self) -> bool {
        self.last == Last::Pad
    }

    /// With what act `k` is done, all of it.
    pub fn bind(&self, k: usize) -> Bind {
        self.binds[k]
    }

    /// The player wants act `k` done with `sign`. If another was, that one
    /// gets what `k` had instead, so that nothing is left without: it is
    /// returned.
    pub fn sets(&mut self, k: usize, sign: Sign) -> Option<usize> {
        let had = self.binds[k];
        let (mut now, mut other) = (had, None);
        let uses = |b: &Bind| match sign {
            Sign::Key(c) => b.keys.contains(&c),
            Sign::Mouse(n) => b.mouse == n,
            Sign::Pad(p) => b.pad & p != 0,
        };
        if uses(&had) {
            return None;
        }
        if let Some(o) = self.binds.iter().position(uses) {
            let b = &mut self.binds[o];
            match sign {
                Sign::Key(c) => {
                    for own in b.keys.iter_mut().filter(|own| **own == c) {
                        *own = had.keys[0];
                    }
                }
                Sign::Mouse(_) => b.mouse = had.mouse,
                Sign::Pad(_) => b.pad = had.pad,
            }
            other = Some(o);
        }
        match sign {
            Sign::Key(c) => now.keys[0] = c,
            Sign::Mouse(n) => now.mouse = n,
            Sign::Pad(p) => now.pad = p,
        }
        self.binds[k] = now;
        self.rests();
        other
    }

    /// As the page's list has it again.
    pub fn resets(&mut self) {
        self.binds = self.acts.map(|a| a.bind);
        self.rests();
    }

    /// What the player has changed, to keep.
    pub fn kept(&self) -> Vec<Kept> {
        let all = self.acts.iter().zip(&self.binds);
        all.filter(|(a, b)| a.bind != **b)
            .map(|(a, b)| Kept {
                name: a.name.into(),
                keys: b.keys,
                mouse: b.mouse,
                pad: b.pad,
            })
            .collect()
    }

    /// Takes up what was kept. An act this page does not have is passed by,
    /// and one it has and that was not there then is as its list says.
    pub fn takes_up(&mut self, kept: &[Kept]) {
        self.resets();
        for k in kept {
            let Some(at) = self.acts.iter().position(|a| a.name == k.name) else {
                continue;
            };
            let bind = Bind {
                keys: k.keys,
                mouse: k.mouse.clamp(0, 5),
                pad: k.pad & (pad::BUTTONS | trigger::LEFT | trigger::RIGHT),
            };
            // One that cannot be done at all is of no use.
            if bind != Bind::default() {
                self.binds[at] = bind;
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
