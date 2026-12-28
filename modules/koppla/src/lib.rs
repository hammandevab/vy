//! `koppla`: a browser paired with the account, from VyberWeb
//! (docs/webb/W4.md, step C; SPEC-7.2.7).
//!
//! A browser that shows a page of the site in its web view gets no
//! password and no identity key. It makes a key of its own and asks the
//! site's ID service for a code of eight letters; the user types the code
//! here, in VyberWeb, and approves it with today's `id_sign` (SPEC-G.2.2):
//! the page asks the client for an assertion over a nonce of the
//! service, and sends it with the code to `/_vy/id/webb-approve`. The
//! service then gives that browser web certificates, which hold only on
//! this site.
//!
//! Before it approves, the page shows what the service says of the code
//! (`webb-code`, granskning 0146, fynd 2): how long ago it was made, and
//! whether it was asked for from the network the user is on now, with
//! the warning to approve only a code the user's own browser shows.
//!
//! The same code field approves an assistant (`docs/bygg/README.md`,
//! steg 3): a chat in claude.ai, ChatGPT or Claude Code that is to build
//! and publish the account's pages through the site's connector. Its
//! browser shows a code of the same eight letters, and the site answers
//! `webb-code` for it with more: a byte 1, the host the assistant's tokens
//! go to and the host the account publishes on. The page then says
//! exactly what Godkänn approves, "En assistent (claude.ai) får bygga och
//! publicera sidor på ada.sidor.vyber.se tills du tar bort den", and
//! `webb-approve` answers `[1, 1]`. The assistants are listed and removed
//! on the page `publicera`.
//!
//! The page also lists the browsers paired with the account and removes
//! any of them (`webb-list`, `webb-remove`), each with an assertion of
//! its own. It says plainly what a code means, that nobody from the site
//! ever asks for one, and that a new password removes every browser.
//!
//! In the web view, where the page cannot approve anything (SPEC-7.2.6
//! lets it reach none of these), it says so at once: a first request,
//! `GET /_vy/id/`, which the service answers 405 and the web view makes
//! for nobody (`E_DENIED`), tells it where it runs.
//!
//! The site's origin is in an origin block that `vy-publish build
//! --origin` fills in, as Arena's is.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use vy_sdk::api::Request;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Label, TextBox, Theme};
use vy_sdk::{fetch_begin, fetch_read, id, now_ms, Method};

const PAPER: Color = Color::rgb(0xF2, 0xF3, 0xF5);
const CARD: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const INK: Color = Color::rgb(0x1A, 0x1A, 0x2E);
const MUTED: Color = Color::rgb(0x5F, 0x5E, 0x5A);

const MARGIN: f32 = 24.0;
const PAD: f32 = 20.0;
const GAP: f32 = 12.0;
const SECTION: f32 = 20.0;
const MAX_CARD: f32 = 600.0;
const FIELD_W: f32 = 200.0;
const FIELD_H: f32 = 40.0;
const BUTTON_W: f32 = 160.0;
const BUTTON_H: f32 = 40.0;
const ROW_H: f32 = 40.0;
const LABEL_H: f32 = 20.0;

/// Node ids (SPEC-5.2.13).
const ID_CODE: i32 = -1;
const ID_APPROVE: i32 = -10;
const ID_LIST: i32 = -11;
const ID_REMOVE: i32 = -20;

/// What the service's bodies begin with, and the lengths of their parts
/// (vy-id's `service.rs` and `service/webb.rs`).
const VERSION: u8 = 1;
const NONCE: usize = 88;
pub const CODE_LEN: usize = 8;
/// The letters of a code: none that looks like another.
pub const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// The most browsers an account has (vy-id's PAIRINGS).
const PAIRINGS: usize = 5;
/// A nonce holds two minutes at the service: one older than this is
/// fetched again before it is signed.
pub const FRESH_MS: i64 = 90_000;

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
/// into the manifest's `net`. Read with volatile loads, so the optimizer
/// cannot fold the placeholder into the code.
#[used]
static ORIGIN: [u8; ORIGIN_LEN] = origin_block();

/// The origin in an origin block; the default for anything else.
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
        // SAFETY: `i < ORIGIN_LEN`, so the read stays inside the static,
        // which lives for the whole program and is never written.
        *b = unsafe { core::ptr::read_volatile(base.add(i)) };
    }
    parse_origin(&raw).into()
}

/// The site's host, as the page names it to the user.
fn host_of(origin: &str) -> &str {
    origin.split_once("://").map_or(origin, |(_, h)| h)
}

/// A code as the user typed it: its letters, in capitals, without the
/// space or the dash the browser shows in the middle; `None` for anything
/// that is not eight letters of the alphabet.
pub fn code_of(typed: &str) -> Option<[u8; CODE_LEN]> {
    let mut out = [0u8; CODE_LEN];
    let mut n = 0;
    for c in typed.chars().filter(|c| !matches!(c, ' ' | '-')) {
        let c = c.to_ascii_uppercase();
        if !c.is_ascii() || !CODE_ALPHABET.contains(&(c as u8)) || n == CODE_LEN {
            return None;
        }
        out[n] = c as u8;
        n += 1;
    }
    (n == CODE_LEN).then_some(out)
}

/// A day as the user reads it: `2026-12-19`, from seconds since 1970
/// (the proleptic Gregorian calendar, as `civil_from_days`).
pub fn day_of(seconds: u64) -> String {
    let z = (seconds / 86_400) as i64 + 719_468;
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

/// What the page asks the service for with an assertion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Inspect([u8; CODE_LEN]),
    Approve([u8; CODE_LEN]),
    List,
    Remove([u8; 8]),
    /// Every passkey of the account, and every browser with them.
    Passkeys,
}

impl Action {
    fn verb(self) -> &'static str {
        match self {
            Action::Inspect(_) => "webb-code",
            Action::Approve(_) => "webb-approve",
            Action::List => "webb-list",
            Action::Remove(_) => "webb-remove",
            Action::Passkeys => "webb-passkeys",
        }
    }

    /// What comes between the version and the nonce.
    fn head(&self) -> &[u8] {
        match self {
            Action::Inspect(code) | Action::Approve(code) => code,
            Action::List | Action::Passkeys => &[],
            Action::Remove(id) => id,
        }
    }
}

/// Where an action is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// The client is asked for an assertion over `nonce`: request `id`.
    Signing {
        id: i32,
        action: Action,
        nonce: [u8; NONCE],
    },
    /// The service is asked: request `req`.
    Sending { req: i32, action: Action },
}

/// A browser paired with the account, as the service lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paired {
    pub id: [u8; 8],
    pub approved: u64,
    pub ends: u64,
}

/// An assistant's code as the site tells of it: the host its tokens go
/// to, and the host the account publishes on.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Assistant {
    client: String,
    host: String,
}

/// `webb-code`'s answer for an assistant's code: the version, how many
/// seconds ago it was made, whether from the same network, a byte 1, and
/// the two hosts, each with its length in one byte first.
fn read_assistant(body: &[u8]) -> Option<(u32, bool, Assistant)> {
    let (head, rest) = body.split_first_chunk::<7>()?;
    if head[0] != VERSION || head[6] != 1 {
        return None;
    }
    let age = u32::from_le_bytes([head[1], head[2], head[3], head[4]]);
    let (&n, rest) = rest.split_first()?;
    let client = core::str::from_utf8(rest.get(..usize::from(n))?).ok()?;
    let rest = &rest[usize::from(n)..];
    let (&m, rest) = rest.split_first()?;
    let host = core::str::from_utf8(rest.get(..usize::from(m))?).ok()?;
    if rest.len() != usize::from(m) || client.is_empty() || host.is_empty() {
        return None;
    }
    Some((
        age,
        head[5] == 1,
        Assistant {
            client: String::from(client),
            host: String::from(host),
        },
    ))
}

/// What the page has to say under its buttons.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Status {
    Idle,
    /// The code is not eight letters of the alphabet.
    BadCode,
    /// A fresh nonce is on its way: press again when it is here.
    Again,
    Waiting,
    /// What the service said of a code before the user approves it: how
    /// many seconds ago it was made, and whether from the same network.
    Inspected {
        age: u32,
        same: bool,
    },
    Approved,
    /// What the site said of an assistant's code: what Godkänn approves.
    InspectedAssistant {
        age: u32,
        same: bool,
        assistant: Assistant,
    },
    /// The assistant is the account's.
    AssistantApproved(Assistant),
    /// The site said no to approving an assistant, with its status.
    AssistantRefused(i32),
    /// So many browsers, and so many passkeys.
    Listed(usize, u8),
    Removed,
    PasskeysRemoved,
    /// The service said no, with its status.
    Service(i32),
    /// The client gave no assertion, or refused to ask for one.
    Client(VyError),
    /// The site could not be reached.
    Net,
    /// The page runs where it may not ask the site's ID service: in the
    /// web view of a browser.
    WebView,
}

/// "for 12 sekunder sedan", "för 3 minuter sedan".
fn ago(age: u32) -> String {
    match age {
        0..=1 => String::from("nyss"),
        2..=119 => format!("för {age} sekunder sedan"),
        _ => format!("för {} minuter sedan", age / 60),
    }
}

/// The warning that stands before every approval (granskning 0146, fynd 2).
pub const WARNING: &str = "Godkänn bara en kod som din egen webbläsare visar just nu.";

impl Status {
    fn words(&self) -> (&'static str, String) {
        let s = |t: &str| String::from(t);
        match self {
            Status::Idle => ("Skriv koden", s("Koden står i webbläsarens rad, ovanför sidan.")),
            Status::BadCode => (
                "Det är ingen kod",
                s("En kod är åtta tecken, bokstäver och siffror, som webbläsaren visar."),
            ),
            Status::Again => (
                "Tryck en gång till",
                s("Sidan hämtade en ny fråga från sajten. Tryck på knappen igen."),
            ),
            Status::Waiting => ("Väntar", s("Klienten frågar dig, eller sajten svarar.")),
            Status::Inspected { age, same: true } => (
                "Koden är från samma nätverk",
                format!("Den gjordes {} från samma nätverk som du är på nu. {WARNING} Tryck på Godkänn om den gör det.", ago(*age)),
            ),
            Status::Inspected { age, same: false } => (
                "Koden är från ett annat nätverk",
                format!("Den gjordes {} från ett annat nätverk än det du är på nu. {WARNING} Har någon bett dig skriva in koden, godkänn den inte.", ago(*age)),
            ),
            Status::Approved => (
                "Webbläsaren är kopplad",
                s("Den är du här i 30 dagar, eller tills du tar bort den här eller loggar ut i den. Nu kan den också lägga till en passnyckel."),
            ),
            Status::InspectedAssistant { age, same, assistant } => (
                "En assistent vill kopplas till ditt konto",
                format!(
                    "En assistent ({}) får bygga och publicera sidor på {} tills du tar bort den. Koden gjordes {} {}. Godkänn bara en kod som du själv just fick av assistenten.{} Tryck på Godkänn om det är du som kopplar den.",
                    assistant.client,
                    assistant.host,
                    ago(*age),
                    if *same {
                        "från samma nätverk som du är på nu"
                    } else {
                        "från ett annat nätverk än det du är på nu"
                    },
                    if *same { "" } else { " Har någon bett dig skriva in koden, godkänn den inte." },
                ),
            ),
            Status::AssistantApproved(a) => (
                "Assistenten är kopplad",
                format!(
                    "{} kan bygga och publicera sidor på {} tills du tar bort den på sidan publicera. Gå tillbaka till webbläsaren där koden stod: sidan där har en länk tillbaka till assistenten.",
                    a.client, a.host
                ),
            ),
            Status::AssistantRefused(404) => (
                "Koden gäller inte längre",
                s("Den godkändes inte inom tio minuter. Be assistenten börja om."),
            ),
            Status::AssistantRefused(409) => (
                "Fem assistenter är kopplade",
                s("Ta bort en av dem på sidan publicera först."),
            ),
            Status::AssistantRefused(403) => (
                "Ingen assistent kan kopplas",
                s("Sajten låter inte ditt konto publicera sidor."),
            ),
            Status::AssistantRefused(_) => ("Sajten sa nej", s("Den godtog inte frågan. Försök igen.")),
            Status::Listed(0, 0) => ("Inga webbläsare", s("Ingen webbläsare är kopplad till ditt konto här.")),
            Status::Listed(0, keys) => ("Inga webbläsare", s(passkeys(*keys).trim_start())),
            Status::Listed(n, keys) => (
                "Kopplade webbläsare",
                format!("{n} av högst {PAIRINGS}. Ta bort en som du inte känner igen.{}", passkeys(*keys)),
            ),
            Status::Removed => (
                "Borttagen",
                s("Webbläsaren är utloggad. Har den en passnyckel kan den logga in igen, tills du tar bort den också."),
            ),
            Status::PasskeysRemoved => (
                "Borttagna",
                s("Kontot har inga passnycklar kvar, och alla webbläsare är utloggade. Assistenter och nycklar som du inte känner igen tar du bort på sajtens sida /bygg."),
            ),
            Status::Service(404) => (
                "Koden finns inte",
                s("Den kan vara felskriven, eller så har dess fem minuter gått. Be webbläsaren om en ny."),
            ),
            Status::Service(409) => (
                "Fem webbläsare är kopplade",
                s("Ta bort en av dem först: visa dem nedan."),
            ),
            Status::Service(429) => ("För många försök", s("Vänta en stund innan du försöker igen.")),
            Status::Service(503) => ("Sajten kopplar inga webbläsare", s("Den har ingen utfärdare för webbläsare just nu.")),
            Status::Service(_) => ("Sajten sa nej", s("Den godtog inte frågan. Försök igen.")),
            Status::Client(VyError::Denied) => (
                "Inget intyg",
                s("Du svarade nej, eller så kunde klienten inte fråga dig just nu. Ingenting kopplades."),
            ),
            Status::Client(VyError::Gesture) => ("Tryck en gång till", s("Klienten frågar dig bara direkt efter ett tryck.")),
            Status::Client(VyError::Rate) => ("För många frågor", s("Vänta en stund.")),
            Status::Client(VyError::Net) => (
                "Inget intyg",
                s("Din ID-tjänst gick inte att nå. Försök igen om en stund."),
            ),
            Status::Client(_) => ("Inget intyg", s("Klienten kunde inte ge sidan ett intyg.")),
            Status::Net => ("Sajten svarar inte", s("Försök igen om en stund.")),
            Status::WebView => (
                "Öppna sidan i VyberWeb",
                s("Här i webbläsaren kan sidan inte koppla något: koden godkänns med ditt Vy-ID, och det finns bara i VyberWeb. Öppna sidan där."),
            ),
        }
    }
}

#[derive(Clone, Copy)]
struct Styles {
    title: StyleId,
    help: StyleId,
    head: StyleId,
    body: StyleId,
    label: StyleId,
}

/// One run of text on the page.
struct Block {
    rect: Rect,
    style: StyleId,
    role: Role,
    text: String,
}

/// Every rectangle on the page for the current window and state.
struct Layout {
    card: Rect,
    field_label: Rect,
    field: Rect,
    approve: Rect,
    list: Rect,
    rows: Vec<(Rect, Rect, String)>,
    blocks: Vec<Block>,
    /// How many of `blocks` come before the field.
    before: usize,
    /// How many come before the list's button.
    middle: usize,
}

pub struct Page {
    window: Window,
    theme: Theme,
    styles: Styles,
    origin: String,
    code: TextBox,
    approve: Button,
    list: Button,
    remove: Vec<Button>,
    nonce: Option<([u8; NONCE], i64)>,
    nonce_req: Option<i32>,
    /// The first request, which tells the page where it runs.
    probe: Option<i32>,
    /// The code the service has told the page about, which Godkänn
    /// approves.
    inspected: Option<[u8; CODE_LEN]>,
    /// What it approves, when the code is an assistant's.
    assistant: Option<Assistant>,
    step: Option<Step>,
    status: Status,
    paired: Option<Vec<Paired>>,
    /// How many passkeys the account has, as the list said.
    passkeys: u8,
}

const TITLE: &str = "Koppla en webbläsare";
const FIELD_LABEL: &str = "Koden från webbläsaren";
const INSPECT: &str = "Granska koden";
const APPROVE: &str = "Godkänn";
const LIST: &str = "Visa kopplade";
const REMOVE: &str = "Ta bort";
const LIST_HEAD: &str = "Dina webbläsare här";

impl Page {
    fn help(&self) -> String {
        let host = host_of(&self.origin);
        format!(
            "En webbläsare som visar sajtens sidor kan få vara du på {host} i 30 dagar, utan ditt lösenord och utan din nyckel, och lägga till en passnyckel att logga in med sedan. Den visar en kod: skriv den här, granska den och godkänn. {WARNING} Ingen från sajten ber dig om en kod."
        )
    }

    fn url(&self, verb: &str) -> String {
        format!("{}/_vy/id/{verb}", self.origin)
    }

    /// Ask the service for a nonce, unless one is on its way.
    fn fetch_nonce(&mut self) {
        if self.nonce_req.is_some() {
            return;
        }
        match fetch_begin(Method::Post, &self.url("nonce"), &[VERSION]) {
            Ok(Request(req)) => self.nonce_req = Some(req),
            Err(_) => self.status = Status::Net,
        }
    }

    /// A nonce that still holds now, or none (and one is asked for).
    fn fresh_nonce(&mut self) -> Option<[u8; NONCE]> {
        let now = now_ms();
        match self.nonce {
            Some((nonce, at)) if now - at < FRESH_MS => Some(nonce),
            _ => {
                self.nonce = None;
                self.fetch_nonce();
                None
            }
        }
    }

    /// Begin `action`: the client signs the nonce, from the handler of
    /// the press that asked for it (SPEC-G.2.2). One at a time.
    fn begin(&mut self, action: Action) {
        if self.step.is_some() {
            return;
        }
        let Some(nonce) = self.fresh_nonce() else {
            self.status = Status::Again;
            return;
        };
        // A nonce is taken once: the next action gets a new one.
        self.nonce = None;
        match id::sign(&nonce) {
            Ok(id) => {
                self.step = Some(Step::Signing { id, action, nonce });
                self.status = Status::Waiting;
            }
            Err(why) => {
                self.status = Status::Client(why);
                self.fetch_nonce();
            }
        }
    }

    fn signed(&mut self, request: i32, assertion: Result<&[u8], VyError>) {
        let Some(Step::Signing { id, action, nonce }) = self.step else {
            return;
        };
        if id != request {
            return;
        }
        self.step = None;
        let assertion = match assertion {
            Ok(bytes) => bytes,
            Err(why) => {
                self.status = Status::Client(why);
                self.fetch_nonce();
                return;
            }
        };
        let mut body = Vec::with_capacity(1 + 8 + NONCE + assertion.len());
        body.push(VERSION);
        body.extend_from_slice(action.head());
        body.extend_from_slice(&nonce);
        body.extend_from_slice(assertion);
        match fetch_begin(Method::Post, &self.url(action.verb()), &body) {
            Ok(Request(req)) => self.step = Some(Step::Sending { req, action }),
            Err(_) => self.status = Status::Net,
        }
    }

    fn answered(&mut self, request: i32, status: i32) {
        // A list of five browsers, or an assistant's code with its two
        // hosts, whichever is longer.
        let mut body = [0u8; 1 + 1 + PAIRINGS * 24 + 600];
        let mut read = 0;
        while read < body.len() {
            match fetch_read(Request(request), &mut body[read..]) {
                Ok(0) | Err(_) => break,
                Ok(n) => read += n,
            }
        }
        // Whatever is left of a longer body is not read: it is dropped.
        if read == body.len() {
            let mut rest = [0u8; 64];
            while matches!(fetch_read(Request(request), &mut rest), Ok(n) if n > 0) {}
        }
        let body = &body[..read];
        if self.probe == Some(request) {
            self.probe = None;
            // Made for nobody: the web view's answer (SPEC-7.2.6).
            if status == VyError::Denied.code() {
                self.status = Status::WebView;
            }
            return;
        }
        if self.nonce_req == Some(request) {
            self.nonce_req = None;
            if status == 200 && body.len() > NONCE && body[0] == VERSION {
                let mut n = [0u8; NONCE];
                n.copy_from_slice(&body[1..1 + NONCE]);
                self.nonce = Some((n, now_ms()));
            } else if status == VyError::Denied.code() {
                self.status = Status::WebView;
            } else if self.step.is_none() && self.status == Status::Idle {
                self.status = Status::Net;
            }
            return;
        }
        let Some(Step::Sending { req, action }) = self.step else {
            return;
        };
        if req != request {
            return;
        }
        self.step = None;
        self.status = match (status, action) {
            (200, Action::Inspect(code)) => match body {
                [VERSION, a, b, c, d, same] => {
                    self.inspected = Some(code);
                    self.assistant = None;
                    Status::Inspected {
                        age: u32::from_le_bytes([*a, *b, *c, *d]),
                        same: *same == 1,
                    }
                }
                _ => match read_assistant(body) {
                    Some((age, same, assistant)) => {
                        self.inspected = Some(code);
                        self.assistant = Some(assistant.clone());
                        Status::InspectedAssistant {
                            age,
                            same,
                            assistant,
                        }
                    }
                    None => Status::Service(500),
                },
            },
            (200, Action::Approve(_)) => {
                self.code.set_text("");
                self.inspected = None;
                match (self.assistant.take(), body) {
                    (Some(a), [VERSION, 1]) => Status::AssistantApproved(a),
                    (Some(_), _) => Status::AssistantRefused(500),
                    (None, _) => Status::Approved,
                }
            }
            (s, Action::Approve(_)) if s > 0 && self.assistant.is_some() => {
                Status::AssistantRefused(s)
            }
            (200, Action::List) => match read_list(body) {
                Some((list, keys)) => {
                    let n = list.len();
                    self.paired = Some(list);
                    self.passkeys = keys;
                    Status::Listed(n, keys)
                }
                None => Status::Service(500),
            },
            (200, Action::Remove(id)) => {
                if let Some(list) = self.paired.as_mut() {
                    list.retain(|p| p.id != id);
                }
                Status::Removed
            }
            (200, Action::Passkeys) => {
                self.paired = Some(Vec::new());
                self.passkeys = 0;
                Status::PasskeysRemoved
            }
            (s, _) if s == VyError::Denied.code() => Status::WebView,
            (s, _) if s < 0 => Status::Net,
            (s, _) => Status::Service(s),
        };
        // The next action has its nonce ready.
        self.fetch_nonce();
    }

    /// The primary button's words: Godkänn only for the code the service
    /// has told the page about, as it is typed now.
    fn primary(&self) -> &'static str {
        match (code_of(self.code.text()), self.inspected) {
            (Some(code), Some(told)) if code == told => APPROVE,
            _ => INSPECT,
        }
    }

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
        put(&mut y, s.help, Role::Text, self.help(), SECTION)?;
        // The title and the help.
        let before = 2;
        let field_label = Rect::new(x, y, w, LABEL_H);
        y += LABEL_H;
        let field = Rect::new(x, y, FIELD_W.min(w), FIELD_H);
        let beside = x + FIELD_W + GAP + BUTTON_W <= x + w;
        let approve = if beside {
            Rect::new(x + FIELD_W + GAP, y, BUTTON_W, BUTTON_H)
        } else {
            y += FIELD_H + GAP;
            Rect::new(x, y, BUTTON_W.min(w), BUTTON_H)
        };
        y += BUTTON_H + SECTION;
        let (head, body) = self.status.words();
        put(&mut y, s.head, Role::Heading, String::from(head), 6.0)?;
        put(&mut y, s.body, Role::Text, body, SECTION)?;
        put(&mut y, s.head, Role::Heading, String::from(LIST_HEAD), GAP)?;
        // And the status's two and the list's heading.
        let middle = 5;
        let list = Rect::new(x, y, BUTTON_W.min(w), BUTTON_H);
        y += BUTTON_H + GAP;
        let mut rows = Vec::new();
        let browsers = self.paired.iter().flatten().map(|p| {
            format!(
                "Kopplad {}, gäller till {}",
                day_of(p.approved),
                day_of(p.ends)
            )
        });
        let keys = match self.passkeys {
            0 => None,
            1 => Some(String::from("En passnyckel")),
            n => Some(format!("{n} passnycklar")),
        };
        for text in browsers.chain(keys) {
            let button = Rect::new(x + w - 100.0_f32.min(w), y, 100.0_f32.min(w), ROW_H - 8.0);
            rows.push((
                Rect::new(x, y + 8.0, (w - 112.0).max(0.0), ROW_H - 8.0),
                button,
                text,
            ));
            y += ROW_H;
        }
        let card_h = y - GAP + PAD - MARGIN;
        Ok(Layout {
            card: Rect::new(MARGIN, MARGIN, card_w, card_h),
            field_label,
            field,
            approve,
            list,
            rows,
            blocks,
            before,
            middle,
        })
    }
}

/// What the list says of the account's passkeys, which log a browser in
/// without a code: each is seen on the site's own page, `/konto`.
fn passkeys(n: u8) -> String {
    match n {
        0 => String::new(),
        1 => " Kontot har också en passnyckel, som loggar in utan kod. Ta bort den om den inte är din.".into(),
        n => format!(" Kontot har också {n} passnycklar, som loggar in utan kod. Ta bort dem om någon inte är din."),
    }
}

/// `webb-list`'s answer: how many, and for each its id, when it was
/// approved and when its pairing ends; and last how many passkeys the
/// account has.
fn read_list(body: &[u8]) -> Option<(Vec<Paired>, u8)> {
    let (&version, rest) = body.split_first()?;
    let (&n, rest) = rest.split_first()?;
    let (&keys, mut rest) = rest.split_last()?;
    if version != VERSION || usize::from(n) > PAIRINGS || rest.len() != usize::from(n) * 24 {
        return None;
    }
    let mut out = Vec::new();
    while let Some((one, more)) = rest.split_first_chunk::<24>() {
        let mut id = [0u8; 8];
        id.copy_from_slice(&one[..8]);
        let at = |i: usize| u64::from_le_bytes(one[i..i + 8].try_into().unwrap_or([0; 8]));
        out.push(Paired {
            id,
            approved: at(8),
            ends: at(16),
        });
        rest = more;
    }
    Some((out, keys))
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let mut page = Self {
            window,
            theme: Theme::new()?,
            styles: Styles {
                title: text_style(Font::Sans, 28.0, 600, INK)?,
                help: text_style(Font::Sans, 15.0, 400, MUTED)?,
                head: text_style(Font::Sans, 17.0, 600, INK)?,
                body: text_style(Font::Sans, 15.0, 400, INK)?,
                label: text_style(Font::Sans, 14.0, 500, INK)?,
            },
            origin: origin(),
            code: TextBox::new(ID_CODE).with_max_len(9),
            approve: Button::new(ID_APPROVE),
            list: Button::new(ID_LIST),
            remove: (0..=PAIRINGS as i32)
                .map(|i| Button::new(ID_REMOVE - i))
                .collect(),
            nonce: None,
            nonce_req: None,
            probe: None,
            inspected: None,
            assistant: None,
            step: None,
            status: Status::Idle,
            paired: None,
            passkeys: 0,
        };
        // The first nonce, so that a press can be signed at once; and where
        // the page runs: the service answers this, the web view does not.
        page.fetch_nonce();
        if let Ok(Request(req)) = fetch_begin(Method::Get, &page.url(""), &[]) {
            page.probe = Some(req);
        }
        Ok(page)
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        let l = self.layout()?;
        f.rect(
            Rect::new(0.0, 0.0, self.window.width, self.window.height),
            0.0,
            PAPER,
        )?;
        f.rect(l.card, 12.0, CARD)?;
        let theme = self.theme;
        let label = self.styles.label;
        let body = self.styles.body;
        let (approve, list) = (self.approve, self.list);
        let label_of = self.primary();
        let remove = self.remove.clone();
        let code = &mut self.code;
        f.group(Role::Main, l.card, "", |f| {
            for b in &l.blocks[..l.before] {
                f.text(b.rect.x, b.rect.y, b.rect.w, b.style, &b.text)?;
                f.sem.node(b.role, b.rect, &b.text)?;
            }
            f.text(
                l.field_label.x,
                l.field_label.y,
                l.field_label.w,
                label,
                FIELD_LABEL,
            )?;
            code.draw(
                f,
                l.field,
                &theme,
                Label::shown(l.field_label, FIELD_LABEL),
                "ABCD 2345",
            )?;
            approve.draw(f, l.approve, &theme, label_of)?;
            for b in &l.blocks[l.before..l.middle] {
                f.text(b.rect.x, b.rect.y, b.rect.w, b.style, &b.text)?;
                f.sem.node(b.role, b.rect, &b.text)?;
            }
            list.draw(f, l.list, &theme, LIST)?;
            for ((text_at, button_at, text), button) in l.rows.iter().zip(&remove) {
                f.text(text_at.x, text_at.y, text_at.w, body, text)?;
                f.sem.node(Role::Text, *text_at, text)?;
                button.draw(f, *button_at, &theme, REMOVE)?;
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
            Event::FetchDone {
                request, status, ..
            } => {
                self.answered(request, status);
                true
            }
            _ => {
                let Ok(l) = self.layout() else {
                    return false;
                };
                let theme = self.theme;
                let mut ui = Input::new(event);
                let typed = self.code.event(&mut ui, l.field, &theme);
                if typed.changed() {
                    // Another code: it is granskad before it is approved.
                    self.inspected = None;
                    self.assistant = None;
                    // A nonce that is getting old is renewed while the user
                    // types, so that the press can be signed at once.
                    let _ = self.fresh_nonce();
                }
                let pressed =
                    self.approve.event(&mut ui, l.approve, &theme).activated() || typed.activated();
                if pressed {
                    match code_of(self.code.text()) {
                        // Godkänn approves only the code the user was told
                        // about; any other is granskad first.
                        Some(code) if self.inspected == Some(code) => {
                            self.begin(Action::Approve(code))
                        }
                        Some(code) => self.begin(Action::Inspect(code)),
                        None => self.status = Status::BadCode,
                    }
                    ui.set_redraw();
                }
                if self.list.event(&mut ui, l.list, &theme).activated() {
                    self.begin(Action::List);
                    ui.set_redraw();
                }
                // As the rows stand: the browsers, and the passkeys last.
                let each = self.paired.iter().flatten().map(|p| Action::Remove(p.id));
                let each: Vec<Action> = each.chain([Action::Passkeys]).collect();
                for ((_, at, _), (button, act)) in
                    l.rows.iter().zip(self.remove.iter_mut().zip(each))
                {
                    if button.event(&mut ui, *at, &theme).activated() {
                        self.begin(act);
                        ui.set_redraw();
                        break;
                    }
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
