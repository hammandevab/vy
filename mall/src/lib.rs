//! min-sida: a Vy page built on vy-sdk.
//!
//! The page is a `struct` that implements `App`; `vy_sdk::export!` turns it
//! into the six exports the client calls. Layout and state live here:
//! `layout()` computes every rectangle from the window, and both `frame`
//! (drawing) and `event` (hit-testing) use the same rectangles. The text
//! field and the button are `vy_sdk::ui` components: they draw themselves,
//! register their semantic nodes and handle their own events.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use vy_sdk::prelude::*;
use vy_sdk::ui::{self, Button, Column, Input, Label, Row, TextBox, Theme};

const BG: Color = Color::rgb(0xF2, 0xF3, 0xF5);
const CARD: Color = Color::rgb(0xFF, 0xFF, 0xFF);

const TITLE: &str = "Hej från Vy";
const BODY: &str = "Den här sidan är en WebAssembly-modul. Skriv ditt namn och tryck Enter eller Hälsa – och ändra sedan koden.";
const LABEL: &str = "Ditt namn";

const MARGIN: f32 = 24.0;
const PAD: f32 = 20.0;
const BUTTON_W: f32 = 120.0;

/// Fixed semantic ids of the controls, in Tab order: `Event::Focus` names
/// them. Ids a page chooses are negative; automatic ones are positive.
const ID_NAME: i32 = -1;
const ID_GREET: i32 = -2;

/// Every rectangle of the page, computed from the window.
struct Layout {
    card: Rect,
    title: Rect,
    body: Rect,
    label: Rect,
    name: Rect,
    greet: Rect,
    greeting: Rect,
}

struct Page {
    window: Window,
    theme: Theme,
    title: StyleId,
    body: StyleId,
    label: StyleId,
    name: TextBox,
    greet: Button,
    greeting: String,
}

impl Page {
    fn layout(&self) -> Result<Layout, VyError> {
        let area = Rect::new(
            MARGIN,
            MARGIN,
            (self.window.width - 2.0 * MARGIN).clamp(0.0, 640.0),
            0.0,
        );
        let mut c = Column::new(area, PAD, 12.0);
        let w = c.width();
        // Measure first, so the card wraps its content at this width.
        let title = c.next(text_measure(self.title, w, TITLE)?.h);
        let body = c.next(text_measure(self.body, w, BODY)?.h);
        c.space(8.0);
        let label = c.next(text_measure(self.label, w, LABEL)?.h);
        let mut row = Row::new(c.next(ui::CONTROL_H), 0.0, 12.0);
        let name = row.next((w - BUTTON_W - 12.0).max(0.0));
        let greet = row.next(BUTTON_W);
        let greeting = c.next(self.theme.line_h);
        let card = Rect::new(area.x, area.y, area.w, c.height());
        Ok(Layout {
            card,
            title,
            body,
            label,
            name,
            greet,
            greeting,
        })
    }

    /// The button was pressed, or Enter typed in the field.
    fn press(&mut self) {
        let who = self.name.text().trim();
        self.greeting = if who.is_empty() {
            String::from("Skriv ett namn först.")
        } else {
            format!("Hej, {who}!")
        };
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        // The theme registers the components' text styles once.
        let theme = Theme::new()?;
        let p = theme.palette;
        Ok(Self {
            window,
            title: text_style(Font::Sans, 28.0, 600, p.ink)?,
            body: text_style(Font::Sans, 16.0, 400, p.muted)?,
            label: text_style(Font::Sans, 13.0, 600, p.muted)?,
            theme,
            name: TextBox::new(ID_NAME).with_max_len(100),
            greet: Button::new(ID_GREET),
            greeting: String::from("Ingen hälsning än."),
        })
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        let l = self.layout()?;
        let x = l.card.x + PAD;
        let t = self.theme;
        f.rect(
            Rect::new(0.0, 0.0, self.window.width, self.window.height),
            0.0,
            BG,
        )?;
        f.rect(l.card, 12.0, CARD)?;
        // Every visible text and control gets a semantic node, in paint order.
        f.group(Role::Main, l.card, "", |f| {
            f.text(x, l.title.y, l.title.w, self.title, TITLE)?;
            f.sem.node(Role::Heading, l.title, TITLE)?;
            f.text(x, l.body.y, l.body.w, self.body, BODY)?;
            f.sem.node(Role::Text, l.body, BODY)?;
            // A field's label is drawn here; the field registers it as its
            // name, the node just before its own.
            f.text(x, l.label.y, l.label.w, self.label, LABEL)?;
            let label = Label::shown(l.label, LABEL);
            self.name.draw(f, l.name, &t, label, "Förnamn")?;
            self.greet.draw(f, l.greet, &t, "Hälsa")?;
            f.text(x, l.greeting.y, l.greeting.w, t.text, &self.greeting)?;
            f.sem.node(Role::Text, l.greeting, &self.greeting)?;
            Ok(())
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let Ok(l) = self.layout() else {
            return false;
        };
        let t = self.theme;
        // Every component gets the event; the one that uses it takes it.
        let mut ui = Input::new(event);
        let enter = self.name.event(&mut ui, l.name, &t).activated();
        let pressed = self.greet.event(&mut ui, l.greet, &t).activated();
        if enter || pressed {
            self.press();
        }
        ui.redraw()
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod tests {
    use super::*;
    use vy_sdk::event::key;
    use vy_sdk::mock;

    fn page() -> Page {
        mock::reset();
        let window = Window {
            width: 800.0,
            height: 600.0,
            scale: 1.0,
        };
        Page::init(window, 0).unwrap()
    }

    /// One frame registers the whole tree, the controls with their fixed ids.
    #[test]
    fn first_frame_registers_the_tree() {
        let mut page = page();
        assert!(mock::run_frame(&mut page, 0).unwrap() > 0);
        mock::with(|h| {
            let roles: Vec<i32> = h.sem.iter().map(|n| n.role).collect();
            assert_eq!(
                roles.len(),
                7,
                "main, heading, two texts, textbox, button, text"
            );
            // The field's name is the node before it: its label.
            let name = h.sem.iter().position(|n| n.id == ID_NAME).unwrap();
            assert_eq!(h.sem[name].role, Role::Textbox as i32);
            assert_eq!(h.sem[name - 1].text, LABEL);
            assert!(h
                .sem
                .iter()
                .any(|n| n.id == ID_GREET && n.role == Role::Button as i32));
        });
    }

    /// Typed text lands in the focused field; Enter and the button greet.
    #[test]
    fn type_and_greet() {
        let mut page = page();
        let focus = Event::Focus {
            node: NodeId(ID_NAME),
            gained: true,
            keyboard: true,
        };
        assert!(page.event(focus));
        assert!(page.event(Event::TextInput { text: "Anna" }));
        let enter = Event::KeyDown {
            code: key::ENTER,
            modifiers: Modifiers(0),
            repeat: false,
        };
        assert!(page.event(enter));
        assert_eq!(page.greeting, "Hej, Anna!");
        page.name.set_text("");
        let button = page.layout().unwrap().greet;
        assert!(page.event(Event::PointerDown {
            x: button.x + 1.0,
            y: button.y + 1.0,
            button: 1,
            modifiers: Modifiers(0),
        }));
        assert_eq!(page.greeting, "Skriv ett namn först.");
    }
}
