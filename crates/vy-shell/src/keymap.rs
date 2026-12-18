//! Keys as the page sees them: USB HID usage codes (SPEC-A.2.1,
//! SPEC-10.3.1) from `winit`'s physical key codes through `vy-keys`, and
//! modifier bits (SPEC-A.5.1) from its modifier state. Only compiled with
//! the window.

use vy_abi::modifier;
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};

/// The USB HID usage code of a physical key, or `None` for a key the
/// table (`vy_keys::KEYS`, shared with the web view) does not name.
/// `winit`'s key codes have the W3C `KeyboardEvent.code` names, except
/// that it says `Super` for `Meta`.
pub fn hid_code(key: PhysicalKey) -> Option<i32> {
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    match code {
        KeyCode::SuperLeft => vy_keys::hid_code("MetaLeft"),
        KeyCode::SuperRight => vy_keys::hid_code("MetaRight"),
        _ => vy_keys::hid_code(&format!("{code:?}")),
    }
}

/// Modifier bits of SPEC-A.5.1 from winit's state.
pub fn modifier_bits(state: ModifiersState) -> i32 {
    let mut bits = 0;
    if state.shift_key() {
        bits |= modifier::SHIFT;
    }
    if state.control_key() {
        bits |= modifier::CTRL;
    }
    if state.alt_key() {
        bits |= modifier::ALT;
    }
    if state.super_key() {
        bits |= modifier::META;
    }
    bits
}

/// True when a key pressed with `modifiers` (SPEC-A.5.1 bits) may commit
/// the text winit reports for it: no modifier, Shift, AltGr (which
/// Windows and X11 report as Ctrl+Alt: `@ { [ ] } \ $ |` on a Swedish
/// keyboard), and Option on macOS (`@` is Option+2 there). Ctrl alone and
/// Meta (Cmd, Win) are shortcut chords and commit nothing.
pub fn produces_text(modifiers: i32) -> bool {
    let ctrl = modifiers & modifier::CTRL != 0;
    let alt = modifiers & modifier::ALT != 0;
    if modifiers & modifier::META != 0 {
        return false;
    }
    match (ctrl, alt) {
        (false, false) | (true, true) => true,
        (false, true) => cfg!(target_os = "macos"),
        (true, false) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-A.5.1: AltGr (Ctrl+Alt) and plain keys commit text; Ctrl and
    /// Meta chords do not; Alt alone only on macOS (Option).
    #[test]
    fn spec_a_5_1_altgr_commits_text() {
        assert!(produces_text(0));
        assert!(produces_text(modifier::SHIFT));
        assert!(produces_text(modifier::CTRL | modifier::ALT));
        assert!(produces_text(
            modifier::CTRL | modifier::ALT | modifier::SHIFT
        ));
        assert!(!produces_text(modifier::CTRL));
        assert!(!produces_text(modifier::META));
        assert!(!produces_text(modifier::META | modifier::ALT));
        assert_eq!(produces_text(modifier::ALT), cfg!(target_os = "macos"));
    }

    /// SPEC-10.3.1, SPEC-A.5.1: the codes the spec names and the shell's
    /// shortcuts use are the HID codes of their physical keys; the
    /// modifier bits are Shift 1, Ctrl 2, Alt 4, Meta 8.
    #[test]
    fn spec_10_3_1_keys_are_hid_codes() {
        let code = |k| hid_code(PhysicalKey::Code(k)).unwrap();
        assert_eq!(code(KeyCode::Tab), vy_abi::key::TAB);
        assert_eq!(code(KeyCode::Enter), vy_abi::key::ENTER);
        assert_eq!(code(KeyCode::Escape), vy_abi::key::ESCAPE);
        assert_eq!(code(KeyCode::ShiftLeft), vy_abi::key::SHIFT_LEFT);
        assert_eq!(code(KeyCode::ShiftRight), vy_abi::key::SHIFT_RIGHT);
        assert_eq!(code(KeyCode::KeyL), crate::shell::hid::L);
        assert_eq!(code(KeyCode::KeyT), crate::shell::hid::T);
        assert_eq!(code(KeyCode::KeyW), crate::shell::hid::W);
        assert_eq!(code(KeyCode::F5), crate::shell::hid::F5);
        assert_eq!(code(KeyCode::ArrowLeft), crate::shell::hid::LEFT);
        assert_eq!(code(KeyCode::ArrowRight), crate::shell::hid::RIGHT);
        assert_eq!(code(KeyCode::Equal), crate::shell::hid::EQUAL);
        assert_eq!(code(KeyCode::Minus), crate::shell::hid::MINUS);
        assert_eq!(code(KeyCode::Digit0), crate::shell::hid::DIGIT0);
        assert_eq!(code(KeyCode::NumpadAdd), crate::shell::hid::KP_PLUS);
        assert_eq!(code(KeyCode::Space), 0x2C);
        assert_eq!(code(KeyCode::PageDown), 78);
        assert_eq!(code(KeyCode::SuperLeft), 0xE3);
        assert_eq!(code(KeyCode::SuperRight), 0xE7);
        assert_eq!(code(KeyCode::NumpadDecimal), 0x63);
        assert_eq!(hid_code(PhysicalKey::Code(KeyCode::MediaPlayPause)), None);
        assert_eq!(
            hid_code(PhysicalKey::Unidentified(
                winit::keyboard::NativeKeyCode::Unidentified
            )),
            None
        );
        assert_eq!(modifier_bits(ModifiersState::empty()), 0);
        assert_eq!(
            modifier_bits(ModifiersState::SHIFT | ModifiersState::CONTROL),
            modifier::SHIFT | modifier::CTRL
        );
        assert_eq!(modifier_bits(ModifiersState::ALT), modifier::ALT);
        assert_eq!(modifier_bits(ModifiersState::SUPER), modifier::META);
    }
}
