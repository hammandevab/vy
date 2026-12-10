//! The account panel: the client's own surface for logging in to an ID
//! service and out of it (SPEC-G.2.5, docs/identitet/README.md).
//!
//! It lies over the shell's own rows, the tab strip and the address row,
//! where no page ever draws, and its fields are the shell's: what is typed while the login
//! form is open goes to the thread that holds the identity
//! (`vy_id::wallet`) and to no page. The password is held as bytes that
//! are wiped when it is handed over, when the panel closes and when the
//! field is emptied; it is never put on the clipboard and never shown,
//! only counted.

use crate::address::{AddressField, Edit};
use crate::clipboard::{self, ClipboardBackend};
use crate::process::TabId;
use crate::shell::hid;
use vy_abi::key;

/// The most characters of a password the field takes: far over what a
/// person types, and a bound on what a paste can put in memory.
pub const PASSWORD_MAX_CHARS: usize = 256;

/// A password being typed: bytes that are wiped when they are let go of.
/// Only its length is ever shown. Text is added at the end and taken
/// away from the end: there is no caret to move and nothing to select,
/// so nothing of it can be copied out.
#[derive(Default)]
pub struct Secret {
    bytes: Vec<u8>,
}

impl Secret {
    /// How many characters have been typed: what the field shows.
    pub fn chars(&self) -> usize {
        self.bytes.iter().filter(|b| (**b & 0xC0) != 0x80).count()
    }

    /// True when nothing has been typed.
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Add typed or pasted text at the end, without control characters,
    /// up to [`PASSWORD_MAX_CHARS`].
    pub fn push(&mut self, text: &str) {
        let room = PASSWORD_MAX_CHARS.saturating_sub(self.chars());
        // One block for all it can ever hold, asked for once: a field
        // that grew would leave its old block behind in memory with the
        // bytes in it, and nobody wipes that (review 0069:11).
        if self.bytes.capacity() == 0 {
            self.bytes = Vec::with_capacity(PASSWORD_MAX_CHARS * 4);
        }
        for c in text.chars().filter(|c| !c.is_control()).take(room) {
            let mut utf8 = [0u8; 4];
            self.bytes
                .extend_from_slice(c.encode_utf8(&mut utf8).as_bytes());
        }
    }

    /// Take away the last character: its bytes are written over.
    pub fn pop(&mut self) {
        let mut keep = self.bytes.len();
        while keep > 0 {
            keep -= 1;
            if self.bytes[keep] & 0xC0 != 0x80 {
                break;
            }
        }
        self.bytes[keep..].fill(0);
        std::hint::black_box(&self.bytes);
        self.bytes.truncate(keep);
    }

    /// Empty the field: the bytes are written over first.
    pub fn clear(&mut self) {
        self.bytes.fill(0);
        std::hint::black_box(&self.bytes);
        self.bytes.clear();
    }

    /// Hand the password over and leave the field empty and wiped. The
    /// one who takes it wipes it in turn (`identity::Wallet::enter`).
    pub fn take(&mut self) -> String {
        let text = String::from_utf8_lossy(&self.bytes).into_owned();
        self.clear();
        text
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.clear();
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the password.
        write!(f, "Secret({} characters)", self.chars())
    }
}

/// A field of the login form, in the order Tab goes through them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The ID service's host.
    Service,
    /// The account's name.
    Name,
    /// The password.
    Password,
}

impl Field {
    /// All three, in Tab order.
    pub const ALL: [Field; 3] = [Field::Service, Field::Name, Field::Password];
}

/// What a key or a click in the panel asks the shell to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Nothing more than a redraw.
    None,
    /// Open the account in the fields ("Logga in", or Enter).
    Login,
    /// Make the account in the fields ("Skapa konto").
    Register,
    /// Close the panel (Escape, "Stäng", "Avbryt").
    Close,
    /// Log out ("Logga ut").
    Logout,
}

/// The login form.
#[derive(Debug)]
pub struct Form {
    /// The ID service's host.
    pub service: AddressField,
    /// The account's name.
    pub name: AddressField,
    /// The password.
    pub password: Secret,
    /// The field that takes the keys, if any.
    pub focus: Option<Field>,
}

/// The panel, while it is open.
#[derive(Debug)]
pub struct Panel {
    /// The tab whose page's question the user answered with "Logga in",
    /// if that is how the panel was opened: the form says which site
    /// asks. Closing the panel is no answer to the question, which
    /// stays.
    pub for_tab: Option<TabId>,
    /// The form, when nobody is logged in; `None` shows who is.
    pub form: Option<Form>,
    /// What the last try said, or what is going on.
    pub note: String,
}

impl Panel {
    /// The panel for somebody who is logged in: who, and "Logga ut".
    pub fn account() -> Panel {
        Panel {
            for_tab: None,
            form: None,
            note: String::new(),
        }
    }

    /// The panel for nobody: the form, with the service's host filled in
    /// as `service` (the page's own host when it is an ID service, or
    /// the one used last) and the first empty field focused.
    pub fn login(service: &str, for_tab: Option<TabId>) -> Panel {
        let mut form = Form {
            service: AddressField::new(),
            name: AddressField::new(),
            password: Secret::default(),
            focus: None,
        };
        form.service.set_committed(service);
        let first = if service.is_empty() {
            Field::Service
        } else {
            Field::Name
        };
        form.focus(Some(first));
        Panel {
            for_tab,
            form: Some(form),
            note: String::new(),
        }
    }

    /// A key that went down while the panel has the keys. Tab and
    /// Shift+Tab go through the fields, Enter logs in, Escape closes; the
    /// rest edits the focused field. Nothing of the password is copied
    /// or cut, whatever the key.
    pub fn key(
        &mut self,
        code: i32,
        ctrl: bool,
        shift: bool,
        clipboard: &mut dyn ClipboardBackend,
    ) -> Action {
        if code == key::ESCAPE {
            return Action::Close;
        }
        let Some(form) = self.form.as_mut() else {
            return Action::None;
        };
        match code {
            key::ENTER => return Action::Login,
            key::TAB => {
                form.step(!shift);
                return Action::None;
            }
            _ => {}
        }
        match form.focus {
            Some(Field::Password) => match code {
                hid::BACKSPACE | hid::DELETE if ctrl => form.password.clear(),
                hid::BACKSPACE => form.password.pop(),
                hid::V if ctrl => {
                    if let Some(paste) = clipboard.read() {
                        form.password.push(&paste);
                    }
                }
                _ => {}
            },
            Some(field) => {
                let line = form.line_mut(field);
                match code {
                    hid::LEFT => line.edit(Edit::Left {
                        select: shift,
                        word: ctrl,
                    }),
                    hid::RIGHT => line.edit(Edit::Right {
                        select: shift,
                        word: ctrl,
                    }),
                    hid::HOME => line.edit(Edit::Home { select: shift }),
                    hid::END => line.edit(Edit::End { select: shift }),
                    hid::BACKSPACE => line.edit(Edit::Backspace { word: ctrl }),
                    hid::DELETE => line.edit(Edit::Delete { word: ctrl }),
                    hid::A if ctrl => line.edit(Edit::SelectAll),
                    hid::C if ctrl => {
                        let selected = line.selected_text().to_string();
                        if !selected.is_empty() {
                            clipboard.write(&selected);
                        }
                    }
                    hid::X if ctrl => {
                        let selected = line.selected_text().to_string();
                        if !selected.is_empty() {
                            clipboard.write(&selected);
                            line.insert("");
                        }
                    }
                    hid::V if ctrl => {
                        if let Some(paste) = clipboard.read() {
                            line.insert(clipboard::truncate(
                                &paste,
                                clipboard::MAX_ADDRESS_PASTE_BYTES,
                            ));
                        }
                    }
                    _ => {}
                }
            }
            None => {}
        }
        Action::None
    }

    /// Typed text, to the focused field.
    pub fn text(&mut self, text: &str) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        match form.focus {
            Some(Field::Password) => form.password.push(text),
            Some(field) => form.line_mut(field).insert(text),
            None => {}
        }
    }

    /// True while a field of the form takes the keys.
    pub fn typing(&self) -> bool {
        self.form.as_ref().is_some_and(|f| f.focus.is_some())
    }
}

impl Form {
    fn line_mut(&mut self, field: Field) -> &mut AddressField {
        match field {
            Field::Service => &mut self.service,
            // The password has no line; the name's is the one that is
            // never asked for it.
            Field::Name | Field::Password => &mut self.name,
        }
    }

    /// Give the keys to `field`, or to none. A line that loses them
    /// keeps what was typed in it.
    pub fn focus(&mut self, field: Option<Field>) {
        for line in [&mut self.service, &mut self.name] {
            if line.focused() {
                let typed = line.text().to_string();
                line.blur();
                line.set_committed(&typed);
            }
        }
        self.focus = field;
        match field {
            Some(Field::Service) => {
                let end = self.service.text().len();
                self.service.focus_at(end);
            }
            Some(Field::Name) => {
                let end = self.name.text().len();
                self.name.focus_at(end);
            }
            Some(Field::Password) | None => {}
        }
    }

    /// The next field (`forward`) or the one before, around the ends.
    pub fn step(&mut self, forward: bool) {
        let at = self
            .focus
            .and_then(|f| Field::ALL.iter().position(|x| *x == f));
        let n = Field::ALL.len();
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        };
        self.focus(Some(Field::ALL[next]));
    }

    /// The service's host and the account's name as typed, trimmed.
    pub fn who(&self) -> (String, String) {
        (
            self.service.text().trim().to_string(),
            self.name.text().trim().to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::MemoryClipboard;

    /// SPEC-9.5.5: a password is counted and never shown, said or copied:
    /// the field takes text at its end and gives it up once, wiped behind
    /// it.
    #[test]
    fn a_password_is_only_counted() {
        let mut s = Secret::default();
        s.push("hemlig å");
        assert_eq!(s.chars(), 8);
        assert_eq!(format!("{s:?}"), "Secret(8 characters)");
        s.pop();
        assert_eq!(s.chars(), 7, "a character of two bytes goes whole");
        s.push("\u{8}x\n");
        assert_eq!(s.chars(), 8, "no control characters");
        assert_eq!(s.take(), "hemlig x");
        assert!(s.is_empty());
        assert_eq!(s.take(), "");
        s.push(&"a".repeat(PASSWORD_MAX_CHARS + 50));
        assert_eq!(s.chars(), PASSWORD_MAX_CHARS);
        s.clear();
        assert!(s.is_empty());
    }

    /// SPEC-G.2.5: the form's keys. Tab goes through the three fields and
    /// around, a line keeps what was typed in it when it loses the keys,
    /// Enter logs in and Escape closes. Copy and cut take nothing out of
    /// the password, and a paste goes into it.
    #[test]
    fn spec_g_2_5_the_login_form_keeps_the_password_to_itself() {
        let mut clip = MemoryClipboard::default();
        let mut p = Panel::login("id.exempel.test", Some(3));
        let focus = |p: &Panel| p.form.as_ref().unwrap().focus;
        // The service is filled in: the name is first.
        assert_eq!(focus(&p), Some(Field::Name));
        assert!(p.typing());
        p.text("ada");
        assert_eq!(p.key(key::TAB, false, false, &mut clip), Action::None);
        assert_eq!(focus(&p), Some(Field::Password));
        p.text("en lång fras om älgar");
        // Nothing of it leaves by the clipboard.
        clip.write("före");
        for code in [hid::C, hid::X, hid::A] {
            p.key(code, true, false, &mut clip);
        }
        assert_eq!(clip.read().as_deref(), Some("före"));
        assert_eq!(p.form.as_ref().unwrap().password.chars(), 21);
        // A paste goes in, at the end.
        clip.write("!!");
        p.key(hid::V, true, false, &mut clip);
        assert_eq!(p.form.as_ref().unwrap().password.chars(), 23);
        p.key(hid::BACKSPACE, false, false, &mut clip);
        p.key(hid::BACKSPACE, false, false, &mut clip);
        // Around the ends, both ways, and the lines keep their text.
        p.key(key::TAB, false, false, &mut clip);
        assert_eq!(focus(&p), Some(Field::Service));
        p.key(key::TAB, false, true, &mut clip);
        assert_eq!(focus(&p), Some(Field::Password));
        p.key(key::TAB, false, true, &mut clip);
        assert_eq!(focus(&p), Some(Field::Name));
        let form = p.form.as_ref().unwrap();
        assert_eq!(
            form.who(),
            ("id.exempel.test".to_string(), "ada".to_string())
        );
        assert_eq!(form.service.text(), "id.exempel.test");
        // A line is copied from as any line is.
        p.key(hid::A, true, false, &mut clip);
        p.key(hid::C, true, false, &mut clip);
        assert_eq!(clip.read().as_deref(), Some("ada"));

        assert_eq!(p.key(key::ENTER, false, false, &mut clip), Action::Login);
        assert_eq!(
            p.form.as_mut().unwrap().password.take(),
            "en lång fras om älgar"
        );
        assert_eq!(p.key(key::ESCAPE, false, false, &mut clip), Action::Close);

        // With no service known, the service is first.
        let p = Panel::login("", None);
        assert_eq!(focus(&p), Some(Field::Service));
        // Somebody logged in: no form, and Enter does nothing.
        let mut p = Panel::account();
        assert!(!p.typing());
        assert_eq!(p.key(key::ENTER, false, false, &mut clip), Action::None);
        assert_eq!(p.key(key::ESCAPE, false, false, &mut clip), Action::Close);
    }
}
