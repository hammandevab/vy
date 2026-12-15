//! What each key and mouse button does in the game, as the player has
//! set it in the menu.
//!
//! Every thing the player does with a key or a button is an act
//! ([`act`]), and each act has two places for what does it: a key of the
//! keyboard (its USB HID code, as `key_down` takes it) or a button of the
//! mouse ([`MOUSE`] and its number). What the player sets is kept between
//! visits when the page may keep anything. Escape is the client's and is
//! never set; the arrow keys turn the view and plus and minus make the
//! mouse quicker and slower, whatever is set.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use vy_sdk::{key_down, state_get, state_put};

/// The acts, in the order the menu lists them.
pub mod act {
    pub const FORWARD: usize = 0;
    pub const BACK: usize = 1;
    pub const LEFT: usize = 2;
    pub const RIGHT: usize = 3;
    pub const JUMP: usize = 4;
    pub const DUCK: usize = 5;
    pub const WALK: usize = 6;
    pub const FIRE: usize = 7;
    pub const AIM: usize = 8;
    pub const RELOAD: usize = 9;
    pub const SHOP: usize = 10;
    pub const USE: usize = 11;
    pub const LONG: usize = 12;
    pub const PISTOL: usize = 13;
    pub const KNIFE: usize = 14;
    pub const HE: usize = 15;
    pub const FLASH: usize = 16;
    pub const SMOKE: usize = 17;
    pub const LAST: usize = 18;
    pub const SCORES: usize = 19;
    /// Look the weapon in hand over; drop it. Last, so that keys kept
    /// before they were come back to the acts they were set for.
    pub const INSPECT: usize = 20;
    pub const DROP: usize = 21;
    /// The napalm grenade (Arena 14); last, as the two before it.
    pub const NAPALM: usize = 22;
    /// Sprint (Arena 20): a press while going forward; two quick
    /// presses of forward do the same.
    pub const SPRINT: usize = 23;
    /// The faction's ability (Arena 23).
    pub const ABILITY: usize = 24;
    /// The mines (Arena 24).
    pub const MINE: usize = 25;
    /// The explosive (Arena 27).
    pub const C4: usize = 26;

    /// The act that takes grenade `kind` (`nade`): the three of the first
    /// rounds in order, and the napalm, which came last (Arena 14).
    pub fn nade(kind: u8) -> usize {
        match kind {
            arena_rules::nade::FIRE => NAPALM,
            arena_rules::nade::MINE => MINE,
            k => HE + usize::from(k),
        }
    }
    pub const ACTS: usize = 27;
}

/// What the menu calls each act.
pub const NAMES: [&str; act::ACTS] = [
    "Framåt",
    "Bakåt",
    "Vänster",
    "Höger",
    "Hoppa",
    "Ducka",
    "Smyga",
    "Skjut, kasta",
    "Sikte, tungt hugg",
    "Ladda om",
    "Köp",
    "Ta upp, ta över bot",
    "Långt vapen",
    "Pistol",
    "Kniv",
    "Spränggranat",
    "Bländgranat",
    "Rökgranat",
    "Förra vapnet",
    "Ställningen",
    "Granska vapnet",
    "Släpp vapnet",
    "Napalm",
    "Spurta",
    "Förmåga",
    "Landmina",
    "Sprängdeg",
];

/// What each act is called where there is little room: on the tab of
/// the keys in a narrow window.
pub const SHORT: [&str; act::ACTS] = [
    "Framåt",
    "Bakåt",
    "Vänster",
    "Höger",
    "Hoppa",
    "Ducka",
    "Smyga",
    "Skjut",
    "Sikte",
    "Ladda om",
    "Köp",
    "Ta upp",
    "Långt vapen",
    "Pistol",
    "Kniv",
    "Spräng",
    "Bländ",
    "Rök",
    "Förra vapen",
    "Ställning",
    "Granska",
    "Släpp",
    "Napalm",
    "Spurta",
    "Förmåga",
    "Mina",
    "Sprängdeg",
];

/// The mouse's buttons are set as this and their number: 1 the left, 2
/// the right, 3 the middle, 4 and 5 the side buttons; and its wheel,
/// turned up ([`WHEEL_UP`]) or down ([`WHEEL_DOWN`]), which is a press
/// and a release at once.
pub const MOUSE: i32 = 0x100;
pub const WHEEL_UP: i32 = MOUSE + 6;
pub const WHEEL_DOWN: i32 = MOUSE + 7;
/// No key: the place is empty.
pub const NONE: i32 = 0;

/// The keys a game begins with.
const FIRST: [[i32; 2]; act::ACTS] = [
    [0x1A, 0x52],      // W, up arrow
    [0x16, 0x51],      // S, down arrow
    [0x04, NONE],      // A
    [0x07, NONE],      // D
    [0x2C, NONE],      // space
    [0xE0, 0x06],      // left Ctrl, C
    [0xE1, NONE],      // left Shift
    [MOUSE + 1, NONE], // the left button
    [MOUSE + 2, NONE], // the right button
    [0x15, NONE],      // R
    [0x05, NONE],      // B
    [0x08, NONE],      // E
    [0x1E, NONE],      // 1
    [0x1F, NONE],      // 2
    [0x20, NONE],      // 3
    [0x21, NONE],      // 4
    [0x22, NONE],      // 5
    [0x23, NONE],      // 6
    [0x14, NONE],      // Q
    [0x2B, NONE],      // Tab
    [0x09, NONE],      // F
    [0x0A, NONE],      // G
    [0x24, NONE],      // 7
    [0x19, NONE],      // V
    [0x1B, NONE],      // X
    [0x25, NONE],      // 8
    [0x26, NONE],      // 9
];

/// Acts there were before the last two came, and the key that fired as
/// well as the left button then, which now looks the weapon over.
const ACTS_BEFORE: usize = 20;
const FIRE_BEFORE: i32 = 0x09;

/// The key they are kept under, and the version of their layout.
const KEPT: &str = "arena-keys";
const KEPT_VERSION: u8 = 1;

/// The keys and buttons of every act.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    pub set: [[i32; 2]; act::ACTS],
    /// The mouse's buttons held now, bit `n` for button `n`: the page is
    /// told of them by events and keeps them itself.
    buttons: u8,
    kept: Vec<u8>,
}

impl Default for Keys {
    fn default() -> Self {
        Self::new()
    }
}

impl Keys {
    pub fn new() -> Keys {
        Keys {
            set: FIRST,
            buttons: 0,
            kept: Vec::new(),
        }
    }

    /// The keys as the player set them at an earlier visit, if any were.
    pub fn load() -> Keys {
        let mut k = Keys::new();
        let mut b = [0u8; 2 + 4 * act::ACTS];
        if let Ok(n) = state_get(KEPT, &mut b) {
            k.read(&b[..n.min(b.len())]);
        }
        k.kept = k.blob();
        k
    }

    /// The keys kept in `b`: those of every act, or of the acts there
    /// were before the last ones came, which then begin as a game does
    /// with what is not taken. The key that fired as well as the left
    /// button then looks the weapon over now, as it does in a new game.
    fn read(&mut self, b: &[u8]) {
        let acts = b.get(1).map_or(0, |n| usize::from(*n));
        let whole = b.len() == 2 + 4 * acts && b[0] == KEPT_VERSION;
        // (22 acts before the napalm came, Arena 14.)
        if !whole || !(ACTS_BEFORE..=act::ACTS).contains(&acts) {
            return;
        }
        // (A key that came twice does the first of its acts: what the
        // menu sets never comes twice.)
        let mut seen: Vec<i32> = Vec::new();
        for (a, place) in self.set.iter_mut().enumerate().take(acts) {
            for (j, code) in place.iter_mut().enumerate() {
                let at = 2 + 4 * a + 2 * j;
                let mut c = i32::from(u16::from_le_bytes([b[at], b[at + 1]]));
                // (Only where a new game had it: a player who set F
                // first keeps it to fire with; granskning 0055, fynd 8.)
                if acts == ACTS_BEFORE && a == act::FIRE && j == 1 && c == FIRE_BEFORE {
                    c = NONE;
                }
                *code = if settable(c) && !seen.contains(&c) {
                    seen.push(c);
                    c
                } else {
                    NONE
                };
            }
        }
        for place in self.set.iter_mut().skip(acts) {
            for code in place.iter_mut() {
                if seen.contains(code) {
                    *code = NONE;
                } else if *code != NONE {
                    seen.push(*code);
                }
            }
        }
    }

    /// Take up keys kept as [`Keys::blob`] makes them; none of what is
    /// not.
    pub fn take_up(&mut self, b: &[u8]) {
        self.read(b);
    }

    pub(crate) fn blob(&self) -> Vec<u8> {
        let mut b = alloc::vec![KEPT_VERSION, act::ACTS as u8];
        for place in &self.set {
            for code in place {
                b.extend_from_slice(&(*code as u16).to_le_bytes());
            }
        }
        b
    }

    /// Keep them, if they changed and the page may keep anything.
    pub fn keep(&mut self) {
        let b = self.blob();
        if b != self.kept {
            let _ = state_put(KEPT, &b);
            self.kept = b;
        }
    }

    /// Back to the keys a game begins with.
    pub fn reset(&mut self) {
        self.set = FIRST;
    }

    /// Set place `j` of act `a` to `code`; a key that did something else
    /// does this alone now. A code that may not be set empties it.
    pub fn bind(&mut self, a: usize, j: usize, code: i32) -> Option<usize> {
        let code = if settable(code) { code } else { NONE };
        // Another act that had it gives it up: which, for the page to
        // say (a key does one thing).
        let mut taken = None;
        if code != NONE {
            for (b, place) in self.set.iter_mut().enumerate() {
                for c in place.iter_mut() {
                    if *c == code {
                        *c = NONE;
                        if b != a {
                            taken = Some(b);
                        }
                    }
                }
            }
        }
        if let Some(place) = self.set.get_mut(a) {
            place[j.min(1)] = code;
        }
        taken
    }

    /// The acts that `code` does: none, or one.
    pub fn act_of(&self, code: i32) -> Option<usize> {
        if code == NONE {
            return None;
        }
        self.set.iter().position(|place| place.contains(&code))
    }

    /// A button of the mouse went down or up.
    pub fn button(&mut self, n: i32, down: bool) {
        if (1..8).contains(&n) {
            let bit = 1u8 << n;
            if down {
                self.buttons |= bit;
            } else {
                self.buttons &= !bit;
            }
        }
    }

    /// Let go of every button: the page lost the mouse.
    pub fn release(&mut self) {
        self.buttons = 0;
    }

    /// Whether act `a` is held now.
    pub fn down(&self, a: usize) -> bool {
        self.set.get(a).is_some_and(|place| {
            place.iter().any(|&c| {
                if c >= MOUSE {
                    let n = c - MOUSE;
                    (1..8).contains(&n) && self.buttons & (1 << n) != 0
                } else {
                    c != NONE && key_down(c)
                }
            })
        })
    }

    /// What the keys ask for: forward and right, walk, duck.
    pub fn moves(&self) -> ((i32, i32), bool, bool) {
        let forward = i32::from(self.down(act::FORWARD)) - i32::from(self.down(act::BACK));
        let right = i32::from(self.down(act::RIGHT)) - i32::from(self.down(act::LEFT));
        ((forward, right), self.down(act::WALK), self.down(act::DUCK))
    }

    /// The name of the first key or button that does act `a`, for a line
    /// of help.
    pub fn first(&self, a: usize) -> String {
        self.set[a]
            .iter()
            .find(|&&c| c != NONE)
            .map_or_else(|| String::from("–"), |&c| key_name(c))
    }
}

/// Whether `code` may do an act: a key of the keyboard other than
/// Escape, one of the mouse's five buttons, or its wheel up or down.
pub fn settable(code: i32) -> bool {
    match code {
        c if c >= MOUSE => (1..=7).contains(&(c - MOUSE)),
        0x29 => false,
        c => (0x04..=0xE7).contains(&c),
    }
}

/// What a key or button is called, short.
pub fn key_name(code: i32) -> String {
    let fixed = match code {
        NONE => "–",
        0x28 => "Enter",
        0x2A => "Backsteg",
        0x2B => "Tab",
        0x2C => "Mellanslag",
        0x2D => "+",
        0x2E => "´",
        0x2F => "Å",
        0x30 => "¨",
        0x31 => "'",
        0x33 => "Ö",
        0x34 => "Ä",
        0x35 => "§",
        0x36 => ",",
        0x37 => ".",
        0x38 => "-",
        0x39 => "Caps Lock",
        0x49 => "Insert",
        0x4A => "Home",
        0x4B => "Page Up",
        0x4C => "Delete",
        0x4D => "End",
        0x4E => "Page Down",
        0x4F => "Höger pil",
        0x50 => "Vänster pil",
        0x51 => "Nedpil",
        0x52 => "Uppil",
        0x64 => "<",
        0xE0 => "Ctrl",
        0xE1 => "Skift",
        0xE2 => "Alt",
        0xE3 => "Win",
        0xE4 => "Höger Ctrl",
        0xE5 => "Höger skift",
        0xE6 => "Alt Gr",
        0xE7 => "Höger Win",
        c if c == MOUSE + 1 => "Vänster mus",
        c if c == MOUSE + 2 => "Höger mus",
        c if c == MOUSE + 3 => "Mittenknapp",
        c if c == MOUSE + 4 => "Mus 4",
        c if c == MOUSE + 5 => "Mus 5",
        WHEEL_UP => "Hjul upp",
        WHEEL_DOWN => "Hjul ner",
        _ => "",
    };
    if !fixed.is_empty() {
        return String::from(fixed);
    }
    match code {
        0x04..=0x1D => String::from(char::from(b'A' + (code - 0x04) as u8)),
        0x1E..=0x26 => format!("{}", code - 0x1D),
        0x27 => String::from("0"),
        0x3A..=0x45 => format!("F{}", code - 0x39),
        0x59..=0x61 => format!("Num {}", code - 0x58),
        0x62 => String::from("Num 0"),
        c => format!("Tangent {c}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every act has a key at first, no key does two acts, and every one
    /// of them has a name.
    #[test]
    fn the_first_keys_do_one_act_each() {
        let k = Keys::new();
        let mut seen = Vec::new();
        for (a, place) in k.set.iter().enumerate() {
            assert_ne!(place[0], NONE, "{}", NAMES[a]);
            for &c in place {
                if c == NONE {
                    continue;
                }
                assert!(settable(c));
                assert!(!seen.contains(&c), "{} twice", key_name(c));
                seen.push(c);
                assert!(!key_name(c).starts_with("Tangent"), "{c:#x}");
            }
        }
    }

    /// A key set to an act does that act alone; Escape and what is no key
    /// are not set; the keys read back as they were written.
    #[test]
    fn a_key_set_does_that_act_alone() {
        let mut k = Keys::new();
        k.bind(act::USE, 0, 0x15);
        assert_eq!(k.act_of(0x15), Some(act::USE));
        assert_eq!(k.set[act::RELOAD][0], NONE);
        k.bind(act::JUMP, 1, MOUSE + 4);
        assert_eq!(k.act_of(MOUSE + 4), Some(act::JUMP));
        k.bind(act::JUMP, 0, 0x29);
        assert_eq!(k.set[act::JUMP][0], NONE);
        k.bind(act::JUMP, 0, MOUSE + 9);
        assert_eq!(k.set[act::JUMP][0], NONE);
        let b = k.blob();
        assert_eq!(b.len(), 2 + 4 * act::ACTS);
        k.reset();
        assert_eq!(k, Keys::new());
    }

    /// Granskning 0077, fynd 1: each grenade's key is its own act, the
    /// napalm's too, which is not the act after the smoke's (that one
    /// takes the weapon before).
    #[test]
    fn each_grenade_has_its_own_act() {
        use arena_rules::nade;
        assert_eq!(act::nade(nade::HE), act::HE);
        assert_eq!(act::nade(nade::FLASH), act::FLASH);
        assert_eq!(act::nade(nade::SMOKE), act::SMOKE);
        assert_eq!(act::nade(nade::FIRE), act::NAPALM);
        assert_ne!(act::nade(nade::FIRE), act::LAST);
    }

    /// Keys kept before the acts to look a weapon over and to drop it
    /// came are read as they were set: the second key that fired, F as a
    /// new game had it, looks the weapon over now, and G drops it unless
    /// the player had set it to something; so too the napalm's 7 for
    /// keys kept before it came; keys of now read back whole.
    #[test]
    fn keys_kept_before_the_new_acts_are_read_as_they_were() {
        let before = |set: &[[i32; 2]]| {
            let mut b = alloc::vec![KEPT_VERSION, ACTS_BEFORE as u8];
            for place in set {
                for code in place {
                    b.extend_from_slice(&(*code as u16).to_le_bytes());
                }
            }
            b
        };
        let mut old = FIRST;
        old[act::FIRE] = [MOUSE + 1, FIRE_BEFORE];
        let mut k = Keys::new();
        k.read(&before(&old[..ACTS_BEFORE]));
        assert_eq!(k.set[act::FIRE], [MOUSE + 1, NONE]);
        assert_eq!(k.set[act::INSPECT], [FIRE_BEFORE, NONE]);
        assert_eq!(k.set[act::DROP], [0x0A, NONE]);
        // G set to jump then: it still jumps, and nothing drops.
        old[act::JUMP] = [0x0A, NONE];
        let mut k = Keys::new();
        k.read(&before(&old[..ACTS_BEFORE]));
        assert_eq!(k.act_of(0x0A), Some(act::JUMP));
        assert_eq!(k.set[act::DROP], [NONE, NONE]);
        // As they are kept now.
        let mut k = Keys::new();
        k.bind(act::INSPECT, 1, 0x0B);
        let mut again = Keys::new();
        again.read(&k.blob());
        assert_eq!(again.set, k.set);
        // Kept before the napalm came (22 acts): read whole, and 7 takes
        // the napalm unless the player had set it to something.
        let mut k22 = before(&FIRST[..22]);
        k22[1] = 22;
        let mut k = Keys::new();
        k.read(&k22);
        assert_eq!(k.set[act::NAPALM], [0x24, NONE]);
        let mut was = FIRST;
        was[act::JUMP] = [0x24, NONE];
        let mut k22 = before(&was[..22]);
        k22[1] = 22;
        let mut k = Keys::new();
        k.read(&k22);
        assert_eq!(k.act_of(0x24), Some(act::JUMP));
        assert_eq!(k.set[act::NAPALM], [NONE, NONE]);
        // Anything else is not read.
        let mut k = Keys::new();
        k.read(&[KEPT_VERSION, 7, 0, 0]);
        assert_eq!(k, Keys::new());
    }

    /// The mouse's buttons are held as the events say.
    #[test]
    fn the_buttons_are_held_as_the_events_say() {
        let mut k = Keys::new();
        assert!(!k.down(act::FIRE));
        k.button(1, true);
        assert!(k.down(act::FIRE) && !k.down(act::AIM));
        k.button(2, true);
        k.button(1, false);
        assert!(!k.down(act::FIRE) && k.down(act::AIM));
        k.release();
        assert!(!k.down(act::AIM));
    }
}
