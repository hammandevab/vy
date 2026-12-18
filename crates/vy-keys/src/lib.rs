//! The keys a page sees: every physical key the client passes on, as its
//! USB HID usage code (SPEC-A.2.1, SPEC-10.3.1), named as the W3C
//! `KeyboardEvent.code` names it. One table for every way in: `vy-shell`
//! looks up `winit`'s key codes here (they have the same names, except
//! that `winit` says `SuperLeft` and `SuperRight` for `MetaLeft` and
//! `MetaRight`), and the web view (`docs/webb/W2.md`) looks up the
//! browser's. A key that is not here reaches no page.
#![no_std]

/// Every key the client passes to a page: its `KeyboardEvent.code` name
/// and its HID usage code (usage page 7). Media keys and the international
/// keys beyond `IntlBackslash` are not here.
pub const KEYS: &[(&str, i32)] = &[
    ("KeyA", 0x04),
    ("KeyB", 0x05),
    ("KeyC", 0x06),
    ("KeyD", 0x07),
    ("KeyE", 0x08),
    ("KeyF", 0x09),
    ("KeyG", 0x0A),
    ("KeyH", 0x0B),
    ("KeyI", 0x0C),
    ("KeyJ", 0x0D),
    ("KeyK", 0x0E),
    ("KeyL", 0x0F),
    ("KeyM", 0x10),
    ("KeyN", 0x11),
    ("KeyO", 0x12),
    ("KeyP", 0x13),
    ("KeyQ", 0x14),
    ("KeyR", 0x15),
    ("KeyS", 0x16),
    ("KeyT", 0x17),
    ("KeyU", 0x18),
    ("KeyV", 0x19),
    ("KeyW", 0x1A),
    ("KeyX", 0x1B),
    ("KeyY", 0x1C),
    ("KeyZ", 0x1D),
    ("Digit1", 0x1E),
    ("Digit2", 0x1F),
    ("Digit3", 0x20),
    ("Digit4", 0x21),
    ("Digit5", 0x22),
    ("Digit6", 0x23),
    ("Digit7", 0x24),
    ("Digit8", 0x25),
    ("Digit9", 0x26),
    ("Digit0", 0x27),
    ("Enter", 0x28),
    ("Escape", 0x29),
    ("Backspace", 0x2A),
    ("Tab", 0x2B),
    ("Space", 0x2C),
    ("Minus", 0x2D),
    ("Equal", 0x2E),
    ("BracketLeft", 0x2F),
    ("BracketRight", 0x30),
    ("Backslash", 0x31),
    ("Semicolon", 0x33),
    ("Quote", 0x34),
    ("Backquote", 0x35),
    ("Comma", 0x36),
    ("Period", 0x37),
    ("Slash", 0x38),
    ("CapsLock", 0x39),
    ("F1", 0x3A),
    ("F2", 0x3B),
    ("F3", 0x3C),
    ("F4", 0x3D),
    ("F5", 0x3E),
    ("F6", 0x3F),
    ("F7", 0x40),
    ("F8", 0x41),
    ("F9", 0x42),
    ("F10", 0x43),
    ("F11", 0x44),
    ("F12", 0x45),
    ("PrintScreen", 0x46),
    ("ScrollLock", 0x47),
    ("Pause", 0x48),
    ("Insert", 0x49),
    ("Home", 0x4A),
    ("PageUp", 0x4B),
    ("Delete", 0x4C),
    ("End", 0x4D),
    ("PageDown", 0x4E),
    ("ArrowRight", 0x4F),
    ("ArrowLeft", 0x50),
    ("ArrowDown", 0x51),
    ("ArrowUp", 0x52),
    ("NumLock", 0x53),
    ("NumpadDivide", 0x54),
    ("NumpadMultiply", 0x55),
    ("NumpadSubtract", 0x56),
    ("NumpadAdd", 0x57),
    ("NumpadEnter", 0x58),
    ("Numpad1", 0x59),
    ("Numpad2", 0x5A),
    ("Numpad3", 0x5B),
    ("Numpad4", 0x5C),
    ("Numpad5", 0x5D),
    ("Numpad6", 0x5E),
    ("Numpad7", 0x5F),
    ("Numpad8", 0x60),
    ("Numpad9", 0x61),
    ("Numpad0", 0x62),
    ("NumpadDecimal", 0x63),
    ("IntlBackslash", 0x64),
    ("ContextMenu", 0x65),
    ("ControlLeft", 0xE0),
    ("ShiftLeft", 0xE1),
    ("AltLeft", 0xE2),
    ("MetaLeft", 0xE3),
    ("ControlRight", 0xE4),
    ("ShiftRight", 0xE5),
    ("AltRight", 0xE6),
    ("MetaRight", 0xE7),
];

/// The HID usage code of the key `KeyboardEvent.code` names `code`, or
/// `None` for a key no page is given.
pub fn hid_code(code: &str) -> Option<i32> {
    KEYS.iter()
        .find(|(name, _)| *name == code)
        .map(|&(_, hid)| hid)
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::collections::BTreeSet;
    use std::format;

    /// FNV-1a (64 bits) over one line `name code` per key, the code in
    /// decimal, in the table's order.
    fn fingerprint() -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (name, code) in KEYS {
            for b in format!("{name} {code}\n").bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }

    /// SPEC-10.3.1, SPEC-A.2.1: the table is the one the client had in
    /// `vy-shell` before it moved here, key for key; a key added, taken
    /// away or given another code changes the fingerprint, and that is a
    /// change to what pages are given, decided on its own.
    #[test]
    fn spec_10_3_1_the_key_table_is_pinned() {
        assert_eq!(KEYS.len(), 105);
        assert_eq!(fingerprint(), 0xe4a4_6619_9258_95ad);
        let names: BTreeSet<_> = KEYS.iter().map(|(n, _)| n).collect();
        let codes: BTreeSet<_> = KEYS.iter().map(|(_, c)| c).collect();
        assert_eq!(names.len(), KEYS.len(), "one entry per name");
        assert_eq!(codes.len(), KEYS.len(), "one entry per code");
        for &(name, code) in KEYS {
            assert!(
                (0x04..=0x65).contains(&code) || (0xE0..=0xE7).contains(&code),
                "{name}: {code:#x} is a key on usage page 7"
            );
        }
    }

    /// SPEC-10.3.1, SPEC-5.3.5: the keys the frozen listing names
    /// (`docs/ABI-1.0.md`, from `vy_abi::key`) have the same codes here,
    /// and the listing says so in the words it has always had.
    #[test]
    fn spec_10_3_1_the_table_agrees_with_the_frozen_listing() {
        let listing = include_str!("../../../docs/ABI-1.0.md");
        for (name, code, words) in [
            ("Tab", vy_abi::key::TAB, "Tab 43 (0x2B"),
            ("Enter", vy_abi::key::ENTER, "Enter 40 (0x28)"),
            ("Escape", vy_abi::key::ESCAPE, "Escape 41 (0x29)"),
            ("ShiftLeft", vy_abi::key::SHIFT_LEFT, "225 vänster"),
            ("ShiftRight", vy_abi::key::SHIFT_RIGHT, "229 \\\nhöger"),
        ] {
            assert_eq!(hid_code(name), Some(code), "{name}");
            assert!(listing.contains(words), "the listing names {name}: {words}");
        }
        assert_eq!(hid_code("MetaLeft"), Some(0xE3));
        assert_eq!(hid_code("MetaRight"), Some(0xE7));
        assert_eq!(hid_code("SuperLeft"), None, "the W3C name, not winit's");
        assert_eq!(hid_code("MediaPlayPause"), None);
        assert_eq!(hid_code(""), None);
        assert_eq!(hid_code("keya"), None, "names are exact");
    }
}
