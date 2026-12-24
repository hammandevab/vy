//! Publicera: the site's page where an account makes and takes back the
//! publishing keys for its own pages (`docs/bygg/README.md`, steg 1).
//!
//! Each account of the site's ID service may publish pages on a host of
//! its own, `vy://<name>.<zone>/<page>`, with `vy-dev publish`. What lets
//! a computer do so is a publishing key, made here: the page asks the
//! site for a nonce, the client to sign it (`id::sign`, SPEC-G.2.2; the
//! client asks the user the first time, in its own row), and the site to
//! open a session with the assertion (`/_vy/sidor/open`). It then shows
//! the account's host, the signing key its pages must be signed with,
//! its publishing keys and its pages, and makes a key (shown this once,
//! Ctrl+C copies it, SPEC-8.2.4), takes one back, removes a page, or
//! starts over (the signing key forgotten and every page removed).
//!
//! It also lists the assistants the account has connected through the
//! site's connector (`docs/bygg/README.md`, steg 3; approved on `koppla`),
//! when it has any, and removes one (`disconnect`); and says so when the
//! account's pages are signed with the key the site keeps for it.
//!
//! The page's server is its own site, written into the module when the
//! site is published (`ORIGIN`, as Arena's): it reaches nothing else.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use vy_sdk::api::Request;
use vy_sdk::event::key;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Theme};
use vy_sdk::{clipboard_write, fetch_begin, fetch_cancel, fetch_read, id, Method};

const PAPER: Color = Color::rgb(0xF2, 0xF3, 0xF5);
const CARD: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const INK: Color = Color::rgb(0x1A, 0x1A, 0x2E);
const MUTED: Color = Color::rgb(0x5F, 0x5E, 0x5A);
const KEY_BG: Color = Color::rgb(0xFF, 0xF6, 0xD5);

const MARGIN: f32 = 24.0;
const PAD: f32 = 20.0;
const GAP: f32 = 10.0;
const SECTION: f32 = 18.0;
const MAX_CARD: f32 = 640.0;
const BUTTON_W: f32 = 230.0;
const BUTTON_H: f32 = 40.0;
const SMALL_W: f32 = 96.0;
const SMALL_H: f32 = 30.0;

/// Node ids (SPEC-5.2.13): the main button, the two of a session, and
/// one per row of keys (`ID_TOKEN - i`) and of pages (`ID_PAGE - i`).
const ID_MAIN: i32 = -10;
const ID_CREATE: i32 = -11;
const ID_RESTART: i32 = -12;
const ID_TOKEN: i32 = -100;
const ID_PAGE: i32 = -200;
const ID_ASSISTANT: i32 = -300;
/// More rows than a site gives an account of either.
const ROWS: i32 = 100;

/// The buttons of `n` rows from `first` down, keeping those there are
/// (and their focus).
fn rows(buttons: &mut Vec<Button>, n: usize, first: i32) {
    if buttons.len() != n {
        *buttons = (0..n)
            .map(|i| Button::secondary(first - i as i32))
            .collect();
    }
}

/// The length of a nonce of the ID service, of a session's ticket and of
/// a publishing key.
const NONCE: usize = 88;
const TICKET: usize = 32;
const TOKEN: usize = 32;
const NONCE_PATH: &str = "/_vy/id/nonce";
const SIDOR: &str = "/_vy/sidor/";

const TITLE: &str = "Publicera på sajten";
const HELP: &str = "Här gör du publiceringsnycklar för dina egna sidor. Med en nyckel kan vy-dev publish lägga ut sidor på en adress som är din, under ditt Vy-ID, utan egen server. Sidan frågar först vem du är; klienten frågar dig i sin egen rad.";

/// The length of the origin block, marker included.
pub const ORIGIN_LEN: usize = 128;
/// What the block starts with.
pub const ORIGIN_MARKER: &[u8] = b"VY-SITE-ORIGIN ";
/// The origin when nothing was written over the block.
pub const DEFAULT_ORIGIN: &str = "http://localhost:8080";

const fn origin_block() -> [u8; ORIGIN_LEN] {
    let src = b"VY-SITE-ORIGIN http://localhost:8080";
    let mut out = [b' '; ORIGIN_LEN];
    let mut i = 0;
    while i < src.len() {
        out[i] = src[i];
        i += 1;
    }
    out
}

/// `VY-SITE-ORIGIN <origin>`, padded with spaces: `vy-publish build
/// --origin` writes the site's origin over what follows the marker, and
/// the page reads it with volatile loads so that the placeholder is not
/// folded into the code.
#[used]
static ORIGIN: [u8; ORIGIN_LEN] = origin_block();

fn parse_origin(raw: &[u8]) -> &str {
    raw.strip_prefix(ORIGIN_MARKER)
        .and_then(|rest| core::str::from_utf8(rest).ok())
        .and_then(|text| text.split_whitespace().next())
        .filter(|o| o.starts_with("http://") || o.starts_with("https://"))
        .unwrap_or(DEFAULT_ORIGIN)
}

fn origin() -> String {
    let mut raw = [0u8; ORIGIN_LEN];
    let base = ORIGIN.as_ptr();
    for (i, b) in raw.iter_mut().enumerate() {
        // SAFETY: `i < ORIGIN_LEN`, inside the static, which lives for the
        // whole program and is never written.
        *b = unsafe { core::ptr::read_volatile(base.add(i)) };
    }
    parse_origin(&raw).into()
}

/// A publishing key as the state shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TokenRow {
    id: [u8; 8],
    created: u64,
    used: u64,
}

/// A page as the state shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PageRow {
    name: String,
    size: u32,
    when: u64,
}

/// An assistant as the state shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AssistantRow {
    id: [u8; 8],
    created: u64,
    used: u64,
    /// The host its tokens go to.
    client: String,
}

/// What the site says of the account (`sidor.rs`, `state_reply`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct State {
    label: String,
    zone: String,
    blocked: bool,
    reserved: bool,
    /// The key is the one the site keeps for the account.
    managed: bool,
    key: Option<[u8; 32]>,
    tokens: Vec<TokenRow>,
    pages: Vec<PageRow>,
    assistants: Vec<AssistantRow>,
}

/// Reads the state from `b`, all of it, or nothing.
fn read_state(b: &[u8]) -> Option<State> {
    let mut at = 0usize;
    let mut take = |n: usize| -> Option<&[u8]> {
        let s = b.get(at..at + n)?;
        at += n;
        Some(s)
    };
    let text = |s: &[u8]| core::str::from_utf8(s).ok().map(String::from);
    let n = usize::from(take(1)?[0]);
    let label = text(take(n)?)?;
    let n = usize::from(take(1)?[0]);
    let zone = text(take(n)?)?;
    let flags = take(1)?[0];
    let key = match take(1)?[0] {
        0 => None,
        _ => Some(take(32)?.try_into().ok()?),
    };
    let u64_at = |s: &[u8]| u64::from_le_bytes(s.try_into().unwrap_or([0; 8]));
    let n = usize::from(take(1)?[0]);
    let mut tokens = Vec::new();
    for _ in 0..n {
        let id = take(8)?.try_into().ok()?;
        let created = u64_at(take(8)?);
        let used = u64_at(take(8)?);
        tokens.push(TokenRow { id, created, used });
    }
    let n = usize::from(take(1)?[0]);
    let mut pages = Vec::new();
    for _ in 0..n {
        let len = usize::from(take(1)?[0]);
        let name = text(take(len)?)?;
        let size = u32::from_le_bytes(take(4)?.try_into().ok()?);
        let when = u64_at(take(8)?);
        pages.push(PageRow { name, size, when });
    }
    let n = usize::from(take(1)?[0]);
    let mut assistants = Vec::new();
    for _ in 0..n {
        let id = take(8)?.try_into().ok()?;
        let created = u64_at(take(8)?);
        let used = u64_at(take(8)?);
        let len = usize::from(take(1)?[0]);
        let client = text(take(len)?)?;
        assistants.push(AssistantRow {
            id,
            created,
            used,
            client,
        });
    }
    (at == b.len()).then_some(State {
        label,
        zone,
        blocked: flags & 1 != 0,
        reserved: flags & 2 != 0,
        managed: flags & 4 != 0,
        key,
        tokens,
        pages,
        assistants,
    })
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

/// `ÅÅÅÅ-MM-DD` of `secs` since 1970 (the civil calendar, UTC).
fn date(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// What a request of the page's is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Create,
    Revoke,
    Restart,
    Remove,
    Disconnect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// Asking the site whether it takes users' pages at all.
    Checking(i32),
    /// It does not (yet): nothing to ask here (granskning 0147, fynd 7).
    Off,
    /// Nothing asked yet, or asked again after `note`.
    Idle,
    /// Asking the site for a nonce.
    Nonce(i32),
    /// A nonce to sign, waiting for a press: the client must ask the user.
    Ready([u8; NONCE]),
    /// The client signs: request `id`.
    Signing(i32, [u8; NONCE]),
    /// The site opens a session.
    Opening(i32),
    /// A session; a request of it on its way, and what it is for.
    Open {
        ticket: [u8; TICKET],
        busy: Option<(i32, Asked)>,
    },
}

/// One run of text on the page, or a button.
enum Item {
    Text {
        rect: Rect,
        style: StyleId,
        role: Role,
        text: String,
        back: Option<Color>,
    },
    Button {
        rect: Rect,
        button: Button,
        label: &'static str,
    },
}

#[derive(Clone, Copy)]
struct Styles {
    title: StyleId,
    help: StyleId,
    head: StyleId,
    body: StyleId,
    key: StyleId,
}

struct Page {
    window: Window,
    theme: Theme,
    styles: Styles,
    main: Button,
    create: Button,
    restart: Button,
    tokens: Vec<Button>,
    pages: Vec<Button>,
    assistants: Vec<Button>,
    step: Step,
    state: Option<State>,
    /// A publishing key made in this session, shown until it is left.
    fresh: Option<String>,
    /// "Börja om" was pressed once: the next press starts over.
    confirm: bool,
    /// What the page has to say, besides the state.
    note: String,
}

impl Page {
    fn new(window: Window) -> Result<Page, VyError> {
        Ok(Page {
            window,
            theme: Theme::new()?,
            styles: Styles {
                title: text_style(Font::Sans, 28.0, 600, INK)?,
                help: text_style(Font::Sans, 15.0, 400, MUTED)?,
                head: text_style(Font::Sans, 17.0, 600, INK)?,
                body: text_style(Font::Sans, 15.0, 400, INK)?,
                key: text_style(Font::Mono, 14.0, 400, INK)?,
            },
            main: Button::new(ID_MAIN),
            create: Button::new(ID_CREATE),
            restart: Button::secondary(ID_RESTART),
            tokens: Vec::new(),
            pages: Vec::new(),
            assistants: Vec::new(),
            step: Step::Off,
            state: None,
            fresh: None,
            confirm: false,
            note: String::new(),
        })
    }

    /// Ask the site whether it takes users' pages, before anything else.
    fn check(&mut self) {
        let url = format!("{}{SIDOR}on", origin());
        if let Ok(r) = fetch_begin(Method::Post, &url, &[1]) {
            self.step = Step::Checking(r.0);
        }
    }

    /// The words under the title for the step the page is at.
    fn status(&self) -> (&'static str, String) {
        let s = |t: &str| String::from(t);
        match &self.step {
            Step::Checking(_) => ("Ett ögonblick", s("Sidan frågar sajten.")),
            Step::Off => (
                "Inte påslaget än",
                s("Sajten tar inte emot användares sidor än. När den gör det kan du göra publiceringsnycklar här."),
            ),
            Step::Idle => (
                "Vem är du?",
                s("Tryck på knappen, så frågar sidan klienten vem du är."),
            ),
            Step::Nonce(_) | Step::Opening(_) => ("Ett ögonblick", s("Sidan frågar sajten.")),
            Step::Ready(_) => (
                "Tryck en gång till",
                s("Klienten frågar dig bara direkt efter ett tryck i sidan."),
            ),
            Step::Signing(..) => (
                "Väntar på klienten",
                s("Klienten frågar dig, i sin egen rad, om sidan får veta vem du är."),
            ),
            Step::Open { .. } => ("", String::new()),
        }
    }

    /// Every item on the page, in order, for the current window and step.
    fn layout(&mut self) -> Result<Vec<Item>, VyError> {
        let card_w = (self.window.width - 2.0 * MARGIN).clamp(0.0, MAX_CARD);
        let x = MARGIN + PAD;
        let w = (card_w - 2.0 * PAD).max(0.0);
        let mut y = MARGIN + PAD;
        let mut items = Vec::new();
        let s = self.styles;
        let text = |items: &mut Vec<Item>,
                    y: &mut f32,
                    style: StyleId,
                    role: Role,
                    t: String,
                    after: f32,
                    tw: f32,
                    back: Option<Color>|
         -> Result<f32, VyError> {
            let h = text_measure(style, tw, &t)?.h;
            let top = *y;
            items.push(Item::Text {
                rect: Rect::new(x, top, tw, h),
                style,
                role,
                text: t,
                back,
            });
            *y += h + after;
            Ok(top)
        };
        text(
            &mut items,
            &mut y,
            s.title,
            Role::Heading,
            String::from(TITLE),
            GAP,
            w,
            None,
        )?;
        text(
            &mut items,
            &mut y,
            s.help,
            Role::Text,
            String::from(HELP),
            SECTION,
            w,
            None,
        )?;
        let Some(state) = self
            .state
            .clone()
            .filter(|_| matches!(self.step, Step::Open { .. }))
        else {
            let (head, body) = self.status();
            if matches!(self.step, Step::Idle | Step::Ready(_)) {
                items.push(Item::Button {
                    rect: Rect::new(x, y, BUTTON_W.min(w), BUTTON_H),
                    button: self.main,
                    label: "Visa mina nycklar",
                });
                y += BUTTON_H + SECTION;
            }
            text(
                &mut items,
                &mut y,
                s.head,
                Role::Heading,
                String::from(head),
                6.0,
                w,
                None,
            )?;
            text(&mut items, &mut y, s.body, Role::Text, body, GAP, w, None)?;
            if !self.note.is_empty() {
                text(
                    &mut items,
                    &mut y,
                    s.body,
                    Role::Text,
                    self.note.clone(),
                    GAP,
                    w,
                    None,
                )?;
            }
            return Ok(items);
        };

        let host = format!("vy://{}.{}/", state.label, state.zone);
        text(
            &mut items,
            &mut y,
            s.head,
            Role::Heading,
            String::from("Din adress"),
            6.0,
            w,
            None,
        )?;
        text(
            &mut items,
            &mut y,
            s.key,
            Role::Text,
            host,
            SECTION,
            w,
            None,
        )?;
        if state.blocked {
            let t = String::from(
                "Sajten har stängt av publicering för ditt konto. Dina sidor visas inte.",
            );
            text(&mut items, &mut y, s.body, Role::Text, t, SECTION, w, None)?;
        } else if state.reserved {
            let t = format!(
                "Namnet {} är sajtens eget och kan inte publicera.",
                state.label
            );
            text(&mut items, &mut y, s.body, Role::Text, t, SECTION, w, None)?;
        }

        text(
            &mut items,
            &mut y,
            s.head,
            Role::Heading,
            String::from("Signeringsnyckel"),
            6.0,
            w,
            None,
        )?;
        let signing = match state.key {
            Some(k) if state.managed => format!(
                "Dina sidor signeras med nyckeln {}, som sajten håller åt dig: de byggdes och publicerades på sajten. Ingen publish.key behövs. Vill du signera med en egen nyckel, börja om.",
                &hex(&k)[..16]
            ),
            Some(k) => format!(
                "Dina sidor signeras med nyckeln {}. vy-dev publish skriver ut sin: de ska stämma. Spara den, publish.key, och en kopia av den: förlorar du den måste du börja om.",
                &hex(&k)[..16]
            ),
            None => String::from("Ingen än: den första uppladdningen registrerar den."),
        };
        text(
            &mut items,
            &mut y,
            s.body,
            Role::Text,
            signing,
            SECTION,
            w,
            None,
        )?;

        text(
            &mut items,
            &mut y,
            s.head,
            Role::Heading,
            String::from("Publiceringsnycklar"),
            6.0,
            w,
            None,
        )?;
        if let Some(fresh) = &self.fresh {
            let t = String::from("Din nya nyckel. Den visas bara nu: tryck Ctrl+C för att kopiera den, och kör sedan vy-dev publish --save-key i en terminal.");
            text(&mut items, &mut y, s.body, Role::Text, t, 6.0, w, None)?;
            text(
                &mut items,
                &mut y,
                s.key,
                Role::Text,
                fresh.clone(),
                SECTION,
                w,
                Some(KEY_BG),
            )?;
        }
        let row_w = (w - SMALL_W - GAP).max(0.0);
        rows(&mut self.tokens, state.tokens.len(), ID_TOKEN);
        for (i, t) in state.tokens.iter().enumerate() {
            let used = match t.used {
                0 => String::from("aldrig använd"),
                u => format!("använd {}", date(u)),
            };
            let line = format!("{} · gjord {} · {used}", hex(&t.id), date(t.created));
            let top = text(
                &mut items,
                &mut y,
                s.body,
                Role::Text,
                line,
                GAP,
                row_w,
                None,
            )?;
            let b = self.tokens[i];
            items.push(Item::Button {
                rect: Rect::new(x + row_w + GAP, top - 4.0, SMALL_W, SMALL_H),
                button: b,
                label: "Ta bort",
            });
            y = y.max(top + SMALL_H + 2.0);
        }
        if state.tokens.is_empty() && self.fresh.is_none() {
            text(
                &mut items,
                &mut y,
                s.body,
                Role::Text,
                String::from("Inga nycklar."),
                GAP,
                w,
                None,
            )?;
        }
        if !state.blocked && !state.reserved {
            items.push(Item::Button {
                rect: Rect::new(x, y, BUTTON_W.min(w), BUTTON_H),
                button: self.create,
                label: "Ny publiceringsnyckel",
            });
            y += BUTTON_H + SECTION;
        }

        // The assistants, when there are any (steg 3): who gets the tokens,
        // when it was approved and last used.
        rows(&mut self.assistants, state.assistants.len(), ID_ASSISTANT);
        if !state.assistants.is_empty() {
            text(
                &mut items,
                &mut y,
                s.head,
                Role::Heading,
                String::from("Assistenter"),
                6.0,
                w,
                None,
            )?;
            let t = String::from("En assistent kan bygga och publicera sidor på din adress tills du tar bort den här. Ett nytt lösenord och Börja om tar bort alla.");
            text(&mut items, &mut y, s.body, Role::Text, t, GAP, w, None)?;
            for (i, a) in state.assistants.iter().enumerate() {
                let used = match a.used {
                    0 => String::from("aldrig använd"),
                    u => format!("använd {}", date(u)),
                };
                let line = format!("{} · kopplad {} · {used}", a.client, date(a.created));
                let top = text(
                    &mut items,
                    &mut y,
                    s.body,
                    Role::Text,
                    line,
                    GAP,
                    row_w,
                    None,
                )?;
                let b = self.assistants[i];
                items.push(Item::Button {
                    rect: Rect::new(x + row_w + GAP, top - 4.0, SMALL_W, SMALL_H),
                    button: b,
                    label: "Ta bort",
                });
                y = y.max(top + SMALL_H + 2.0);
            }
            y += SECTION - GAP;
        }

        text(
            &mut items,
            &mut y,
            s.head,
            Role::Heading,
            String::from("Sidor"),
            6.0,
            w,
            None,
        )?;
        rows(&mut self.pages, state.pages.len(), ID_PAGE);
        for (i, p) in state.pages.iter().enumerate() {
            let line = format!(
                "{} · {} kB · {}",
                p.name,
                p.size.div_ceil(1024),
                date(p.when)
            );
            let top = text(
                &mut items,
                &mut y,
                s.body,
                Role::Text,
                line,
                GAP,
                row_w,
                None,
            )?;
            let b = self.pages[i];
            items.push(Item::Button {
                rect: Rect::new(x + row_w + GAP, top - 4.0, SMALL_W, SMALL_H),
                button: b,
                label: "Ta bort",
            });
            y = y.max(top + SMALL_H + 2.0);
        }
        if state.pages.is_empty() {
            text(
                &mut items,
                &mut y,
                s.body,
                Role::Text,
                String::from("Inga sidor än."),
                GAP,
                w,
                None,
            )?;
        }
        y += SECTION - GAP;
        items.push(Item::Button {
            rect: Rect::new(x, y, BUTTON_W.min(w), BUTTON_H),
            button: self.restart,
            label: if self.confirm {
                "Tryck igen: börja om"
            } else {
                "Börja om"
            },
        });
        y += BUTTON_H + GAP;
        let t = String::from("Börja om tar bort alla dina sidor, tar tillbaka alla publiceringsnycklar och glömmer signeringsnyckeln. Den som har besökt dina sidor har den gamla nyckeln sparad och ser dem sedan utan rättigheter, för alltid. Spara publish.key och en kopia, så behöver du aldrig börja om.");
        text(&mut items, &mut y, s.help, Role::Text, t, GAP, w, None)?;
        if !self.note.is_empty() {
            text(
                &mut items,
                &mut y,
                s.body,
                Role::Text,
                self.note.clone(),
                GAP,
                w,
                None,
            )?;
        }
        Ok(items)
    }

    fn card(&self, items: &[Item]) -> Rect {
        let card_w = (self.window.width - 2.0 * MARGIN).clamp(0.0, MAX_CARD);
        let bottom = items
            .iter()
            .map(|i| match i {
                Item::Text { rect, .. } | Item::Button { rect, .. } => rect.bottom(),
            })
            .fold(MARGIN, f32::max);
        Rect::new(MARGIN, MARGIN, card_w, bottom + PAD - MARGIN)
    }

    /// Ask the site for a nonce.
    fn begin(&mut self) {
        self.note.clear();
        let url = format!("{}{NONCE_PATH}", origin());
        self.step = match fetch_begin(Method::Post, &url, &[1]) {
            Ok(r) => Step::Nonce(r.0),
            Err(VyError::Denied) => {
                self.note = String::from(
                    "Sidan får inte nå sajten: ett nej i adressfältet tas tillbaka där.",
                );
                Step::Idle
            }
            Err(_) => {
                self.note = String::from("Sidan kunde inte fråga sajten just nu.");
                Step::Idle
            }
        };
    }

    /// Sign `nonce`, now if the client need not ask the user or the user
    /// just pressed, else at the next press.
    fn sign(&mut self, nonce: [u8; NONCE]) {
        self.step = match id::sign(&nonce) {
            Ok(request) => Step::Signing(request, nonce),
            Err(VyError::Gesture) => Step::Ready(nonce),
            Err(VyError::Denied) => {
                self.note = String::from("Klienten säger nej: sidan har inte fått veta vem du är. Ett nej tas tillbaka vid märket identity i adressfältet.");
                Step::Idle
            }
            Err(_) => {
                self.note = String::from("Klienten kunde inte fråga dig just nu.");
                Step::Idle
            }
        };
    }

    /// Send `verb` of the session with `args`.
    fn ask(&mut self, verb: &str, asked: Asked, args: &[u8]) {
        let Step::Open { ticket, busy: None } = self.step else {
            return;
        };
        let url = format!("{}{SIDOR}{verb}", origin());
        let body = [&[1u8][..], &ticket[..], args].concat();
        match fetch_begin(Method::Post, &url, &body) {
            Ok(r) => {
                self.step = Step::Open {
                    ticket,
                    busy: Some((r.0, asked)),
                };
                self.note.clear();
            }
            Err(_) => self.note = String::from("Sidan kunde inte fråga sajten just nu."),
        }
    }

    /// The client's answer to the signing.
    fn signed(&mut self, request: i32, assertion: Result<&[u8], VyError>) {
        let Step::Signing(id, nonce) = self.step else {
            return;
        };
        if id != request {
            return;
        }
        self.step = match assertion {
            Ok(a) => {
                let url = format!("{}{SIDOR}open", origin());
                let body = [&[1u8][..], &nonce[..], a].concat();
                match fetch_begin(Method::Post, &url, &body) {
                    Ok(r) => Step::Opening(r.0),
                    Err(_) => Step::Idle,
                }
            }
            Err(VyError::Net) => {
                self.note =
                    String::from("Din ID-tjänst gick inte att nå. Försök igen om en stund.");
                Step::Idle
            }
            Err(_) => {
                self.note = String::from("Du svarade nej, eller så kunde klienten inte fråga dig. Sidan fick ingenting veta.");
                Step::Idle
            }
        };
    }

    /// An answer to request `request`, read whole.
    fn answered(&mut self, request: i32, status: i32, body: &[u8]) {
        match self.step.clone() {
            Step::Checking(r) if r == request => {
                self.step = if status == 200 && body.first() == Some(&1) {
                    Step::Idle
                } else {
                    Step::Off
                };
            }
            Step::Nonce(r) if r == request => match (status, body.get(1..1 + NONCE)) {
                (200, Some(n)) if body[0] == 1 => {
                    let mut nonce = [0u8; NONCE];
                    nonce.copy_from_slice(n);
                    self.sign(nonce);
                }
                _ => {
                    self.note = String::from("Sajten är ingen ID-tjänst just nu.");
                    self.step = Step::Idle;
                }
            },
            Step::Opening(r) if r == request => {
                let ticket = body.get(1..1 + TICKET);
                let state = body.get(1 + TICKET..).and_then(read_state);
                match (status, ticket, state) {
                    (200, Some(t), Some(state)) if body[0] == 1 => {
                        let mut ticket = [0u8; TICKET];
                        ticket.copy_from_slice(t);
                        self.state = Some(state);
                        self.step = Step::Open { ticket, busy: None };
                    }
                    (404, ..) => {
                        self.note = String::from("Sajten tar inte emot användares sidor.");
                        self.step = Step::Idle;
                    }
                    _ => {
                        self.note = String::from("Sajten godtog inte intyget. Försök igen.");
                        self.step = Step::Idle;
                    }
                }
            }
            Step::Open {
                ticket,
                busy: Some((r, asked)),
            } if r == request => {
                self.step = Step::Open { ticket, busy: None };
                let fresh = asked == Asked::Create;
                let skip = if fresh { 1 + TOKEN } else { 1 };
                match (status, body.get(skip..).and_then(read_state)) {
                    (200, Some(state)) if body[0] == 1 => {
                        if fresh {
                            let mut text = String::from("vypk_");
                            text.push_str(&hex(&body[1..1 + TOKEN]));
                            self.fresh = Some(text);
                        }
                        if asked == Asked::Restart {
                            self.note = String::from("Allt är borttaget, också publiceringsnycklarna. Gör en ny nyckel: nästa uppladdning registrerar en signeringsnyckel.");
                        }
                        self.state = Some(state);
                    }
                    (403, _) => {
                        // The session ran out: open a new one.
                        self.note = String::from("Sessionen gick ut. Tryck för att öppna en ny.");
                        self.step = Step::Idle;
                        self.fresh = None;
                    }
                    (409, _) => {
                        self.note = String::from(
                            "Du har så många nycklar som du får ha: ta bort en först.",
                        );
                    }
                    _ => self.note = String::from("Sajten sade nej. Försök igen."),
                }
            }
            _ => {}
        }
    }

    /// A press on button `id`, for the step the page is at.
    fn pressed(&mut self, id: i32) {
        if id != ID_RESTART {
            self.confirm = false;
        }
        let (id, at) = if id <= ID_ASSISTANT && id > ID_ASSISTANT - ROWS {
            (ID_ASSISTANT, (ID_ASSISTANT - id) as usize)
        } else if id <= ID_PAGE && id > ID_PAGE - ROWS {
            (ID_PAGE, (ID_PAGE - id) as usize)
        } else if id <= ID_TOKEN && id > ID_TOKEN - ROWS {
            (ID_TOKEN, (ID_TOKEN - id) as usize)
        } else {
            (id, 0)
        };
        match (id, self.step.clone()) {
            (ID_MAIN, Step::Ready(nonce)) => self.sign(nonce),
            (ID_MAIN, Step::Idle) => self.begin(),
            (ID_CREATE, _) => self.ask("create", Asked::Create, &[]),
            (ID_RESTART, _) if !self.confirm => self.confirm = true,
            (ID_RESTART, _) => {
                self.confirm = false;
                self.fresh = None;
                self.ask("restart", Asked::Restart, &[]);
            }
            (ID_TOKEN, _) => {
                let row = self
                    .state
                    .as_ref()
                    .and_then(|s| s.tokens.get(at))
                    .map(|t| t.id);
                if let Some(row) = row {
                    self.ask("revoke", Asked::Revoke, &row);
                }
            }
            (ID_PAGE, _) => {
                let row = self
                    .state
                    .as_ref()
                    .and_then(|s| s.pages.get(at))
                    .map(|p| p.name.clone());
                if let Some(name) = row {
                    self.ask("remove", Asked::Remove, name.as_bytes());
                }
            }
            (ID_ASSISTANT, _) => {
                let row = self
                    .state
                    .as_ref()
                    .and_then(|s| s.assistants.get(at))
                    .map(|a| a.id);
                if let Some(id) = row {
                    self.ask("disconnect", Asked::Disconnect, &id);
                }
            }
            _ => {}
        }
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let mut page = Page::new(window)?;
        page.check();
        Ok(page)
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        let items = self.layout()?;
        let card = self.card(&items);
        f.rect(
            Rect::new(0.0, 0.0, self.window.width, self.window.height),
            0.0,
            PAPER,
        )?;
        f.rect(card, 12.0, CARD)?;
        let theme = self.theme;
        f.group(Role::Main, card, "", |f| {
            for item in &items {
                match item {
                    Item::Text {
                        rect,
                        style,
                        role,
                        text,
                        back,
                    } => {
                        if let Some(c) = back {
                            f.rect(rect.inset(-6.0), 6.0, *c)?;
                        }
                        f.text(rect.x, rect.y, rect.w, *style, text)?;
                        f.sem.node(*role, *rect, text)?;
                    }
                    Item::Button {
                        rect,
                        button,
                        label,
                    } => button.draw(f, *rect, &theme, label)?,
                }
            }
            Ok(())
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        match event {
            Event::FetchDone {
                request, status, ..
            } => {
                // Read to its end or let go: an open request counts
                // against the 64 a page may have (SPEC-5.2.7).
                let mut body = Vec::new();
                let mut chunk = [0u8; 1024];
                loop {
                    match fetch_read(Request(request), &mut chunk) {
                        Ok(0) => break,
                        Ok(n) => body.extend_from_slice(&chunk[..n]),
                        Err(_) => {
                            let _ = fetch_cancel(Request(request));
                            break;
                        }
                    }
                }
                self.answered(request, status, &body);
                true
            }
            Event::IdSigned { request, assertion } => {
                self.signed(request, assertion);
                true
            }
            Event::Capability {
                cap: Capability::Identity,
                granted: false,
            } => {
                // Taken back: the session is let go of.
                self.step = Step::Idle;
                self.state = None;
                self.fresh = None;
                true
            }
            Event::KeyDown {
                code: key::C,
                modifiers,
                repeat: false,
            } if modifiers.ctrl() && self.fresh.is_some() => {
                // The copy gesture: no capability needed (SPEC-8.2.4).
                let text = self.fresh.clone().unwrap_or_default();
                self.note = match clipboard_write(&text) {
                    Ok(()) => String::from("Nyckeln är kopierad."),
                    Err(_) => String::from("Klienten lät inte sidan kopiera."),
                };
                true
            }
            _ => {
                let Ok(items) = self.layout() else {
                    return false;
                };
                let theme = self.theme;
                let mut ui = Input::new(event);
                let mut hit = None;
                for item in &items {
                    let Item::Button { rect, button, .. } = item else {
                        continue;
                    };
                    let mut b = *button;
                    let id = b.id().0;
                    if b.event(&mut ui, *rect, &theme).activated() && hit.is_none() {
                        hit = Some(id);
                    }
                    // Its focus, kept where the page keeps the button.
                    let kept = match id {
                        ID_MAIN => Some(&mut self.main),
                        ID_CREATE => Some(&mut self.create),
                        ID_RESTART => Some(&mut self.restart),
                        _ => self
                            .tokens
                            .iter_mut()
                            .chain(self.pages.iter_mut())
                            .chain(self.assistants.iter_mut())
                            .find(|k| k.id().0 == id),
                    };
                    if let Some(k) = kept {
                        *k = b;
                    }
                }
                if let Some(id) = hit {
                    self.pressed(id);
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
mod tests;
