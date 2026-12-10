//! Vy reference module 14 (`intyg`): `id_sign` of ABI 1.4 (SPEC appendix
//! G) on one page.
//!
//! A button asks the client to assert who the user is. The client asks
//! the user first, in its own surface; the page is told `CAPABILITY` 7
//! when the answer is yes and then gets `ID_SIGNED` with the assertion,
//! or with why there is none. The page shows what the assertion says and
//! says plainly that it has checked nothing: that is the work of a
//! page's server, which this page does not have. The question it signs
//! is 32 bytes from `random`, where a real page has its server's.
//!
//! What it exercises: `id::sign` from the handler of a press
//! (SPEC-G.2.2), every answer of SPEC-G.2.3, `CAPABILITY` for `identity`
//! given and taken back (SPEC-G.2.6), and `id::said` on a `VYA1`
//! assertion (SPEC-G.2.4).
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Theme};
use vy_sdk::{id, random};

const PAPER: Color = Color::rgb(0xF2, 0xF3, 0xF5);
const CARD: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const INK: Color = Color::rgb(0x1A, 0x1A, 0x2E);
const MUTED: Color = Color::rgb(0x5F, 0x5E, 0x5A);

const MARGIN: f32 = 24.0;
const PAD: f32 = 20.0;
const GAP: f32 = 12.0;
const SECTION: f32 = 20.0;
const MAX_CARD: f32 = 560.0;
const BUTTON_W: f32 = 200.0;
const BUTTON_H: f32 = 40.0;

/// The button's node id (SPEC-5.2.13).
const ID_ASK: i32 = -10;

const TITLE: &str = "Intyg";
const HELP: &str = "Den här sidan ber klienten intyga vem du är. Klienten frågar dig först, och sidan får aldrig din nyckel eller ditt lösenord: bara ett intyg som gäller för just den här sajten.";
const ASK: &str = "Visa vem jag är";
const UNCHECKED: &str = "Sidan kan läsa intyget men inte pröva det. Det gör sidans server, som också ställer frågan som intyget svarar på. Den här sidan har ingen server: frågan är slumpad här, och ingenting ovan är prövat.";

/// What the page has to say below the button.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Status {
    /// Nothing asked yet.
    Idle,
    /// A request waits for its `ID_SIGNED`.
    Waiting(i32),
    /// An assertion came, and this is what it says.
    Shown {
        name: String,
        account: String,
        service: String,
        level: u8,
        bytes: usize,
    },
    /// An assertion came in a form this page does not read.
    Unreadable(usize),
    /// `ID_SIGNED` with a code.
    Unsigned(VyError),
    /// `id::sign`, or `random` before it, returned an error.
    Refused(VyError),
    /// The user took `identity` back from the page.
    TakenBack,
}

impl Status {
    /// The line in bold, and the paragraph under it.
    fn words(&self) -> (&'static str, String) {
        let s = |text: &str| String::from(text);
        match self {
            Status::Idle => (
                "Sidan vet inte vem du är",
                s("Tryck på knappen, så frågar klienten om sidan får veta det."),
            ),
            Status::Waiting(_) => (
                "Väntar på klienten",
                s("Klienten frågar dig, eller hämtar ett nytt certifikat från din ID-tjänst."),
            ),
            Status::Shown { bytes, .. } => (
                "Klienten intygar",
                format!("Intyget är {bytes} byte och gäller bara här."),
            ),
            Status::Unreadable(bytes) => (
                "Ett intyg i okänd form",
                format!("Klienten gav ett intyg på {bytes} byte i en form som den här sidan inte kan läsa. En server som kan formen kan fortfarande pröva det."),
            ),
            Status::Unsigned(VyError::Denied) => (
                "Inget intyg",
                s("Du svarade nej, eller så kunde klienten inte fråga dig just nu. Sidan fick ingenting veta."),
            ),
            Status::Unsigned(VyError::Net) => (
                "Inget intyg",
                s("Din ID-tjänst gick inte att nå eller gav inget nytt certifikat. Försök igen om en stund, eller logga ut och in igen."),
            ),
            Status::Unsigned(_) => (
                "Inget intyg",
                s("Klienten kunde inte lämna intyget till sidan."),
            ),
            Status::Refused(VyError::Denied) => (
                "Klienten säger nej",
                s("Sidan har inte rätten identity: manifestet begär den inte, eller så har du svarat nej tidigare. Ett nej tar du tillbaka vid märket identity i adressfältet."),
            ),
            Status::Refused(VyError::Rate) => (
                "För många frågor",
                s("En begäran väntar redan på sitt svar, eller så har sidan frågat för ofta. Vänta en stund."),
            ),
            Status::Refused(VyError::Gesture) => (
                "Tryck en gång till",
                s("Klienten frågar dig bara direkt efter ett tryck i sidan."),
            ),
            Status::Refused(_) => ("Det gick inte", s("Klienten svarade med ett fel.")),
            Status::TakenBack => (
                "Du tog tillbaka rätten",
                s("Sidan har glömt vem du är. Tryck på knappen om den ska få veta det igen."),
            ),
        }
    }

    /// The rows of an assertion that is shown: what, and its value.
    fn rows(&self) -> Vec<(&'static str, String)> {
        let Status::Shown {
            name,
            account,
            service,
            level,
            ..
        } = self
        else {
            return Vec::new();
        };
        let sure = match level {
            1 => String::from("namn och lösenord"),
            n => format!("nivå {n}"),
        };
        Vec::from([
            ("Namn", name.clone()),
            ("Konto", account.clone()),
            ("ID-tjänst", service.clone()),
            ("Styrkt med", sure),
        ])
    }
}

/// The first eight bytes of an account's number, in groups of four
/// digits: enough to tell two accounts with one name apart.
fn account_text(account: &[u8; 16]) -> String {
    let mut out = String::new();
    for pair in account[..8].chunks(2) {
        out.push_str(&format!("{:02x}{:02x} ", pair[0], pair[1]));
    }
    out.push('…');
    out
}

#[derive(Clone, Copy)]
struct Styles {
    title: StyleId,
    help: StyleId,
    head: StyleId,
    body: StyleId,
    label: StyleId,
    note: StyleId,
}

/// One run of text on the page.
struct Block {
    rect: Rect,
    style: StyleId,
    role: Role,
    text: String,
}

/// Every rectangle on the page for the current window and status.
struct Layout {
    card: Rect,
    button: Rect,
    blocks: Vec<Block>,
}

struct Page {
    window: Window,
    theme: Theme,
    styles: Styles,
    ask: Button,
    status: Status,
}

impl Page {
    fn layout(&self) -> Result<Layout, VyError> {
        let card_w = (self.window.width - 2.0 * MARGIN).clamp(0.0, MAX_CARD);
        let x = MARGIN + PAD;
        let w = (card_w - 2.0 * PAD).max(0.0);
        let mut y = MARGIN + PAD;
        let mut blocks = Vec::new();
        let mut put = |y: &mut f32, style, role, text: String, after: f32| -> Result<(), VyError> {
            let h = text_measure(style, w, &text)?.h;
            blocks.push(Block {
                rect: Rect::new(x, *y, w, h),
                style,
                role,
                text,
            });
            *y += h + after;
            Ok(())
        };
        let s = self.styles;
        put(&mut y, s.title, Role::Heading, String::from(TITLE), GAP)?;
        put(&mut y, s.help, Role::Text, String::from(HELP), SECTION)?;
        let button = Rect::new(x, y, BUTTON_W.min(w), BUTTON_H);
        y += BUTTON_H + SECTION;
        let (head, body) = self.status.words();
        put(&mut y, s.head, Role::Heading, String::from(head), 6.0)?;
        put(&mut y, s.body, Role::Text, body, GAP)?;
        let rows = self.status.rows();
        let shown = !rows.is_empty();
        for (what, value) in rows {
            put(&mut y, s.label, Role::Text, format!("{what}: {value}"), 6.0)?;
        }
        if shown {
            y += GAP;
            put(&mut y, s.note, Role::Text, String::from(UNCHECKED), GAP)?;
        }
        let card_h = y - GAP + PAD - MARGIN;
        Ok(Layout {
            card: Rect::new(MARGIN, MARGIN, card_w, card_h),
            button,
            blocks,
        })
    }

    /// Ask the client for an assertion over a fresh question. One
    /// request at a time: a press while the client asks the user (the
    /// second of a double click) asks nothing and changes nothing, so
    /// that the answer on its way is still the one the page waits for.
    fn ask(&mut self) {
        if matches!(self.status, Status::Waiting(_)) {
            return;
        }
        let mut question = [0u8; 32];
        self.status = match random(&mut question).and_then(|()| id::sign(&question)) {
            Ok(request) => Status::Waiting(request),
            Err(why) => Status::Refused(why),
        };
    }

    fn signed(&mut self, request: i32, assertion: Result<&[u8], VyError>) {
        // An answer to a request the page no longer waits for says
        // nothing it would show.
        if self.status != Status::Waiting(request) {
            return;
        }
        self.status = match assertion {
            Err(why) => Status::Unsigned(why),
            Ok(bytes) => match id::said(bytes) {
                Some(said) => Status::Shown {
                    name: String::from(said.name),
                    account: account_text(&said.account),
                    service: String::from(said.service),
                    level: said.level,
                    bytes: bytes.len(),
                },
                None => Status::Unreadable(bytes.len()),
            },
        };
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        Ok(Self {
            window,
            theme: Theme::new()?,
            styles: Styles {
                title: text_style(Font::Sans, 28.0, 600, INK)?,
                help: text_style(Font::Sans, 15.0, 400, MUTED)?,
                head: text_style(Font::Sans, 17.0, 600, INK)?,
                body: text_style(Font::Sans, 15.0, 400, INK)?,
                label: text_style(Font::Sans, 15.0, 400, INK)?,
                note: text_style(Font::Sans, 13.0, 400, MUTED)?,
            },
            ask: Button::new(ID_ASK),
            status: Status::Idle,
        })
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        let l = self.layout()?;
        f.rect(
            Rect::new(0.0, 0.0, self.window.width, self.window.height),
            0.0,
            PAPER,
        )?;
        f.rect(l.card, 12.0, CARD)?;
        let (theme, ask) = (self.theme, self.ask);
        f.group(Role::Main, l.card, "", |f| {
            for b in &l.blocks[..2] {
                f.text(b.rect.x, b.rect.y, b.rect.w, b.style, &b.text)?;
                f.sem.node(b.role, b.rect, &b.text)?;
            }
            ask.draw(f, l.button, &theme, ASK)?;
            for b in &l.blocks[2..] {
                f.text(b.rect.x, b.rect.y, b.rect.w, b.style, &b.text)?;
                f.sem.node(b.role, b.rect, &b.text)?;
            }
            Ok(())
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        match event {
            Event::IdSigned { request, assertion } => {
                self.signed(request, assertion);
                true
            }
            Event::Capability {
                cap: Capability::Identity,
                granted,
            } => {
                // Taken back: what the page knew, it lets go of.
                if !granted && matches!(self.status, Status::Shown { .. } | Status::Waiting(_)) {
                    self.status = Status::TakenBack;
                }
                true
            }
            _ => {
                let Ok(l) = self.layout() else {
                    return false;
                };
                let theme = self.theme;
                let mut ui = Input::new(event);
                if self.ask.event(&mut ui, l.button, &theme).activated() {
                    self.ask();
                    ui.set_redraw();
                }
                ui.redraw()
            }
        }
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod tests {
    use super::*;
    use vy_sdk::event::Modifiers;
    use vy_sdk::mock;

    fn page(identity: bool) -> Page {
        mock::reset();
        mock::with(|h| h.caps.identity = identity);
        Page::init(
            Window {
                width: 800.0,
                height: 600.0,
                scale: 1.0,
            },
            4,
        )
        .unwrap()
    }

    fn press(page: &mut Page) -> bool {
        let r = page.layout().unwrap().button;
        page.event(Event::PointerDown {
            x: r.x + 4.0,
            y: r.y + r.h / 2.0,
            button: 1,
            modifiers: Modifiers(0),
        })
    }

    /// An assertion of the form `VYA1` that says this, with signatures
    /// that are no signatures: the page checks none (SPEC-G.2.4).
    fn assertion(name: &str, service: &str) -> Vec<u8> {
        let mut cert = b"VYC1".to_vec();
        cert.push(1);
        cert.extend([0x1F, 0x2E, 0x3D, 0x4C, 0x5B, 0x6A, 0x79, 0x88]);
        cert.extend([0u8; 8]);
        cert.extend([4u8; 32]);
        cert.extend(1_800_000_000u64.to_le_bytes());
        cert.extend(1_800_086_400u64.to_le_bytes());
        cert.push(name.len() as u8);
        cert.extend(name.as_bytes());
        cert.push(service.len() as u8);
        cert.extend(service.as_bytes());
        cert.extend([0xAA; 64]);
        let mut out = b"VYA1".to_vec();
        out.extend((cert.len() as u16).to_le_bytes());
        out.extend(&cert);
        out.extend([0xBB; 64]);
        out
    }

    fn texts(page: &Page) -> Vec<String> {
        page.layout()
            .unwrap()
            .blocks
            .into_iter()
            .map(|b| b.text)
            .collect()
    }

    /// SPEC-G.2.2: a press on the button asks for an assertion over a
    /// question of 32 bytes, once: while the answer is out, a second
    /// press asks nothing, and the page goes on waiting for the first
    /// (review 0068:5).
    #[test]
    fn spec_g_2_2_the_button_asks_once() {
        let mut p = page(true);
        assert_eq!(p.status, Status::Idle);
        assert!(press(&mut p));
        assert_eq!(p.status, Status::Waiting(1));
        mock::with(|h| {
            assert_eq!(h.id_challenges.len(), 1);
            assert_eq!(h.id_challenges[0].len(), 32);
        });
        press(&mut p);
        assert_eq!(p.status, Status::Waiting(1));
        mock::with(|h| {
            assert_eq!(h.id_challenges.len(), 1, "nothing new was asked");
            assert_eq!(h.refusals, [] as [&str; 0], "and nothing was refused");
        });
        // A press beside the button asks nothing.
        let mut p = page(true);
        let r = p.layout().unwrap().button;
        assert!(!p.event(Event::PointerDown {
            x: r.x + r.w + 8.0,
            y: r.y,
            button: 1,
            modifiers: Modifiers(0),
        }));
        assert_eq!(p.status, Status::Idle);
    }

    /// SPEC-G.2.3, SPEC-G.2.4: the answer is shown as what it is: the
    /// name, the account, the service and how sure the service is, from
    /// an assertion the page reads and does not check, with the words
    /// that say so; or why there is none.
    #[test]
    fn spec_g_2_3_every_answer_has_its_words() {
        let mut p = page(true);
        press(&mut p);
        let bytes = assertion("ada", "id.example");
        assert!(p.event(Event::IdSigned {
            request: 1,
            assertion: Ok(&bytes),
        }));
        let shown = texts(&p);
        assert_eq!(shown[2], "Klienten intygar");
        assert_eq!(
            shown[3],
            format!("Intyget är {} byte och gäller bara här.", bytes.len())
        );
        assert_eq!(
            shown[4..8],
            [
                "Namn: ada",
                "Konto: 1f2e 3d4c 5b6a 7988 …",
                "ID-tjänst: id.example",
                "Styrkt med: namn och lösenord"
            ]
        );
        assert_eq!(shown[8], UNCHECKED);

        for (answer, head, part) in [
            (VyError::Denied, "Inget intyg", "Du svarade nej"),
            (VyError::Net, "Inget intyg", "gick inte att nå"),
            (VyError::Oom, "Inget intyg", "kunde inte lämna"),
        ] {
            let mut p = page(true);
            press(&mut p);
            assert!(p.event(Event::IdSigned {
                request: 1,
                assertion: Err(answer),
            }));
            let shown = texts(&p);
            assert_eq!(shown[2], head);
            assert!(shown[3].contains(part), "{}", shown[3]);
            assert_eq!(shown.len(), 4, "nothing is shown of anybody");
        }

        // Bytes of another form are not read as an identity.
        let mut p = page(true);
        press(&mut p);
        p.event(Event::IdSigned {
            request: 1,
            assertion: Ok(b"VYA2 and then something"),
        });
        assert_eq!(p.status, Status::Unreadable(23));
        // An answer nobody waits for changes nothing.
        let mut p = page(true);
        p.event(Event::IdSigned {
            request: 1,
            assertion: Ok(&bytes),
        });
        assert_eq!(p.status, Status::Idle);
        press(&mut p);
        p.event(Event::IdSigned {
            request: 7,
            assertion: Ok(&bytes),
        });
        assert_eq!(p.status, Status::Waiting(1));
    }

    /// SPEC-G.2.2: the client's refusals are said in words: without the
    /// capability, and when the client would ask and has no press to go
    /// by.
    #[test]
    fn spec_g_2_2_a_refusal_is_said() {
        let mut p = page(false);
        assert!(press(&mut p));
        assert_eq!(p.status, Status::Refused(VyError::Denied));
        assert_eq!(texts(&p)[2], "Klienten säger nej");
        let mut p = page(true);
        mock::with(|h| h.id_refusal = VyError::Gesture.code());
        press(&mut p);
        assert_eq!(texts(&p)[2], "Tryck en gång till");
    }

    /// SPEC-G.2.6: when the user takes `identity` back, the page lets go
    /// of what it showed; a grant changes nothing it shows.
    #[test]
    fn spec_g_2_6_taken_back_is_forgotten() {
        let mut p = page(true);
        press(&mut p);
        let granted = Event::Capability {
            cap: Capability::Identity,
            granted: true,
        };
        assert!(p.event(granted));
        assert_eq!(p.status, Status::Waiting(1));
        let bytes = assertion("ada", "id.example");
        p.event(Event::IdSigned {
            request: 1,
            assertion: Ok(&bytes),
        });
        assert!(p.event(Event::Capability {
            cap: Capability::Identity,
            granted: false,
        }));
        assert_eq!(p.status, Status::TakenBack);
        assert!(texts(&p).iter().all(|t| !t.contains("ada")));
    }

    /// The page as a frame: the card, the button and every text as a
    /// node, at 800 and at 400 wide.
    #[test]
    fn the_page_draws_at_two_widths() {
        for width in [800.0, 400.0] {
            let mut p = page(true);
            p.resize(Window {
                width,
                height: 700.0,
                scale: 1.0,
            });
            press(&mut p);
            let bytes = assertion("ada", "id.example");
            p.event(Event::IdSigned {
                request: 1,
                assertion: Ok(&bytes),
            });
            let l = p.layout().unwrap();
            assert!(l.card.x + l.card.w <= width - MARGIN + 0.5);
            assert!(l
                .blocks
                .iter()
                .all(|b| b.rect.x + b.rect.w <= l.card.x + l.card.w));
            mock::run_frame(&mut p, 0).unwrap();
            let buttons = mock::with(|h| {
                h.sem
                    .iter()
                    .filter(|n| n.role == vy_sdk::sem::Role::Button as i32)
                    .count()
            });
            assert_eq!(buttons, 1);
        }
    }

    // ---- granskning 0068 (docs/reviews/0068-vy-id-2.md) ----

    /// Finding 5. A second press while the client asks the user (a
    /// double click on the button, or Enter held a moment too long)
    /// is answered `E_RATE`, and the page then forgets that it waits:
    /// when the answer to the first request comes, with the assertion
    /// the user just said yes to, the page drops it and goes on saying
    /// "För många frågor".
    #[test]
    fn review_0068_a_second_press_does_not_lose_the_answer() {
        let mut p = page(true);
        press(&mut p);
        assert_eq!(p.status, Status::Waiting(1));
        press(&mut p);
        let bytes = assertion("ada", "id.example");
        p.event(Event::IdSigned {
            request: 1,
            assertion: Ok(&bytes),
        });
        assert!(
            matches!(p.status, Status::Shown { .. }),
            "the user said yes and the page shows {:?}",
            p.status
        );
        assert!(texts(&p).iter().any(|t| t == "Namn: ada"));
    }
}
