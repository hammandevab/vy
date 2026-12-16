//! # brev
//!
//! Brev, stage 1 (`docs/brev/README.md`): letters between Vy-ID accounts,
//! sealed and opened by the client with keys that never come into the
//! page (ABI 1.7, SPEC appendix J). The page is the post office's counter:
//! it moves what the client gives it between the client and the site's
//! relay (`/_vy/brev/`, `relay.rs`), and draws the conversations.
//!
//! - At its start the page asks the relay for a challenge and the client
//!   for the device's publication over it (`msg::publish`). The first
//!   time the client must ask the user, which it does only after a press
//!   (`VyError::Gesture`): the page shows "Anslut till Brev", and asks
//!   again from its click. A no is kept by the client for the site.
//! - A contact is added by their Vy-ID name: the relay hands out their
//!   device's bundle, and the first letter is sealed to it
//!   (`msg::seal_to`); the client asks the user before the first letter to
//!   an account, in its own row. After that, letters go in the session
//!   (`msg::seal_in`).
//! - The page fetches its queue with the device's proof (`msg::prove`),
//!   has each envelope opened (`msg::open`), at most as many at a time as
//!   the client takes (SPEC-J.2.6), and acknowledges what opened or never
//!   will; the next fetch starts after the last one it took, so nothing is
//!   left behind (granskning 0109, fynd 4). One whose sender's certificate
//!   has run out (`Net`) stays in the queue, and is fetched again once a
//!   letter has opened: the sender may have renewed it.
//! - An empty answer that came at once (the relay had no room to wait) is
//!   followed by a pause, longer each time; an error by a new try after a
//!   pause, longer each time, and a button to try now. A pause is timed by
//!   frames the page asks for, so a page in a hidden tab, which gets none
//!   (SPEC-6.2.1), waits until it is shown again.
//! - A contact whose device is not the one the client knew (`CHANGED`, or
//!   the relay's 410 for a device that has been replaced) is marked "ny
//!   enhet, bekräfta" until the user has written to it, which the client
//!   asks about in its own row (fynd 1). A page whose own device has been
//!   replaced says so, and can take it back.
//! - Every contact is a button: reached with Tab, chosen with Enter or the
//!   space bar, and the focus is drawn (SPEC-10.3, fynd 5).
//! - Everything the page has is in its memory and nowhere else: the
//!   manifest asks for no `storage`, and nothing is kept when the page is
//!   closed. In stage 1 the page sees the text (the known limit, in the
//!   README); stage 2 takes that from it.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod relay;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use vy_sdk::api::Request;
use vy_sdk::event::key;
use vy_sdk::prelude::*;
use vy_sdk::{
    fetch_begin, fetch_read, ime_begin, ime_end, msg, now_ms, request_frame, text_caret, Method,
};

/// The length of the origin block, the marker `VY-SITE-ORIGIN ` included.
const ORIGIN_LEN: usize = 128;
/// The length of the marker the block starts with.
const MARKER_LEN: usize = 15;
/// The relay's origin when nothing was written over the block: the site
/// of the conformance cases.
const DEFAULT_ORIGIN: &str = "https://brev.exempel.test";

const fn origin_block() -> [u8; ORIGIN_LEN] {
    let src = b"VY-SITE-ORIGIN https://brev.exempel.test";
    let mut out = [b' '; ORIGIN_LEN];
    let mut i = 0;
    while i < src.len() {
        out[i] = src[i];
        i += 1;
    }
    out
}

/// `VY-SITE-ORIGIN <origin>`, padded with spaces, as Arena has it. A page
/// is not told where it was fetched from, so `vy-publish build --origin`
/// writes the origin of the site the package is for over what follows the
/// marker, and into the manifest's `net` (SPEC-5.2.8); the relay is under
/// it. The page reads the block with volatile loads, so the optimizer
/// cannot fold the placeholder into the code. The marker is written out
/// only here: the block must be in the module once.
#[used]
static ORIGIN: [u8; ORIGIN_LEN] = origin_block();

/// The origin in an origin block; the default for anything else.
fn parse_origin(raw: &[u8]) -> &str {
    raw.get(MARKER_LEN..)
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

/// The relay: `/_vy/brev/` under the site's own origin, which the
/// manifest lists under `net` (SPEC-5.2.8).
fn relay() -> String {
    format!("{}/_vy/brev/", origin())
}

/// The relay of a module nobody has fitted to a site.
#[cfg(test)]
const RELAY: &str = "https://brev.exempel.test/_vy/brev/";

const BG: Color = Color::rgb(0xF1, 0xF0, 0xEC);
const PANEL: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const SIDE: Color = Color::rgb(0xF8, 0xF7, 0xF4);
const INK: Color = Color::rgb(0x22, 0x20, 0x1C);
const MUTED: Color = Color::rgb(0x6E, 0x6A, 0x62);
const RULE: Color = Color::rgb(0xDD, 0xD9, 0xD0);
const ACCENT: Color = Color::rgb(0x1F, 0x5C, 0x4A);
const ACCENT_SOFT: Color = Color::rgb(0xE2, 0xEE, 0xE9);
const WHITE: Color = Color::rgb(0xFF, 0xFF, 0xFF);
const FAILED: Color = Color::rgb(0x8C, 0x86, 0x7C);
const WARN_BG: Color = Color::rgb(0xFB, 0xEF, 0xD5);
const WARN_INK: Color = Color::rgb(0x8A, 0x4B, 0x08);

const HEADER_H: f32 = 64.0;
const MARGIN: f32 = 16.0;
const FIELD_H: f32 = 36.0;
const ROW_H: f32 = 52.0;
const COMPOSER_H: f32 = 64.0;
const TOPIC_H: f32 = 52.0;
const BUBBLE_PAD_X: f32 = 12.0;
const BUBBLE_PAD_Y: f32 = 8.0;
const STAMP_H: f32 = 17.0;
const GAP: f32 = 10.0;
const BUTTON_W: f32 = 76.0;

/// The longest letter the composer takes, in bytes: a first letter
/// carries who it is from, and the relay reads no body over 1 024 bytes
/// (beslut 18).
pub const MAX_INPUT: usize = 280;
/// The longest Vy-ID name (`vy_id::name_ok`).
const MAX_NAME: usize = 20;

/// Fixed semantic ids of what can have the focus (SPEC-10.3.1). The
/// card's one button ("Anslut till Brev", "Använd Brev här", "Försök
/// igen nu") is `ID_CONNECT`; contact `i` is `ID_CONTACT - i`.
const ID_CONNECT: i32 = -1000;
const ID_NAME: i32 = -1001;
const ID_ADD: i32 = -1002;
const ID_COMPOSER: i32 = -1003;
const ID_SEND: i32 = -1004;
const ID_CONTACT: i32 = -2000;
/// The most contacts the page has: each has an id of its own.
const MAX_CONTACTS: usize = 500;

/// The most requests to the client that wait at once (SPEC-J.2.6): the
/// page opens no more envelopes than leave it under that.
const MAX_ASKS: usize = 16;
/// An empty answer sooner than this after the fetch began came at once:
/// the relay did not wait (it waits up to 20 s, two at a time).
const QUICK_MS: i64 = 5_000;
/// The pause after an empty answer that came at once, the first time; it
/// doubles each time up to `PAUSE_MOST_MS`.
const PAUSE_MS: i64 = 5_000;
/// The first pause before a new try after an error; it doubles each time.
const RETRY_MS: i64 = 2_000;
/// The longest pause of either kind.
const PAUSE_MOST_MS: i64 = 60_000;

const TITLE: &str = "Brev";
const SUBTITLE: &str = "Nycklarna stannar i Vy-klienten. Sidan ser texten, och sparar ingenting.";

/// What a challenge is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Publish,
    Fetch,
    Ack,
}

/// What a request to the relay is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Net {
    Nonce(Next),
    Device,
    /// The contact, and whether the bundle is fetched again because the
    /// relay said its device was replaced.
    Keys(usize, bool),
    Fetch,
    Ack,
    /// The contact and the letter.
    Send(usize, usize),
}

/// What a request to the client is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Publish,
    Prove(Next, [u8; relay::NONCE]),
    Seal(usize, usize),
    Open(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Waiting for the relay's first challenge.
    Start,
    /// The client must ask the user: the page waits for a press.
    Connect,
    /// The client has the request.
    Connecting,
    /// Registered with the relay: letters come and go.
    Ready,
    /// The user said no to the site, now or before.
    Denied,
    /// `messaging` was taken back while the page ran.
    Revoked,
    /// The relay or the network said no: the page tries again after a
    /// pause, or when the user asks.
    Offline(&'static str),
    /// Another device of the account has taken over at the relay (410):
    /// the page can take it back.
    Replaced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Received,
    Sending,
    Sent,
    Failed(&'static str),
}

struct Letter {
    mine: bool,
    text: String,
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Note {
    None,
    /// The relay's bundle is on its way.
    Looking,
    /// The relay knows no such account.
    Missing,
    /// A first letter from an account the client did not know.
    New,
    /// The account's key or device is not the one the client had: until
    /// the user has written to it, which the client asks about first
    /// (fynd 1).
    Changed,
}

struct Contact {
    name: String,
    service: String,
    account: Option<[u8; 16]>,
    bundle: Option<Vec<u8>>,
    session: Option<[u8; 16]>,
    letters: Vec<Letter>,
    note: Note,
    unread: bool,
}

impl Contact {
    fn new(name: &str) -> Contact {
        Contact {
            name: String::from(name),
            service: String::new(),
            account: None,
            bundle: None,
            session: None,
            letters: Vec::new(),
            note: Note::None,
            unread: false,
        }
    }

    fn second_line(&self) -> String {
        match self.note {
            Note::Looking => String::from("hämtar nycklar …"),
            Note::Missing => String::from("finns inte hos reläet"),
            Note::New => String::from("ny kontakt"),
            Note::Changed => String::from("ny enhet, bekräfta"),
            Note::None => match self.letters.last() {
                Some(l) if l.mine => format!("du: {}", l.text),
                Some(l) => l.text.clone(),
                None if !self.service.is_empty() => self.service.clone(),
                None => String::from("inga brev än"),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    None,
    Name,
    Composer,
}

struct Styles {
    title: StyleId,
    subtitle: StyleId,
    heading: StyleId,
    body: StyleId,
    strong: StyleId,
    small: StyleId,
    mine: StyleId,
    button: StyleId,
    field: StyleId,
    placeholder: StyleId,
    warn: StyleId,
}

/// Where the parts of the page are, at the window's size.
struct Layout {
    side: Rect,
    name: Rect,
    add: Rect,
    list: Rect,
    topic: Rect,
    thread: Rect,
    composer: Rect,
    field: Rect,
    send: Rect,
    connect: Rect,
}

pub struct Page {
    window: Window,
    s: Styles,
    phase: Phase,
    /// The challenge the page holds for the device's publication.
    nonce: Option<[u8; relay::NONCE]>,
    net: Vec<(Request, Net)>,
    asks: Vec<(i32, Ask)>,
    /// The highest id of an envelope the page has taken, and every one
    /// before it: the next fetch starts after it.
    cursor: u64,
    /// Envelopes the client is opening.
    opening: usize,
    /// Envelopes to acknowledge.
    done: Vec<u64>,
    /// Envelopes in the acknowledgement on its way: back to `done` if it
    /// does not arrive.
    acking: Vec<u64>,
    /// Envelopes whose sender's certificate had run out (`Net`): still in
    /// the queue, fetched again once a letter has opened.
    held: Vec<u64>,
    /// The device is registered with the relay.
    registered: bool,
    /// When the fetch on its way began (`now_ms`).
    fetch_began: i64,
    /// When the page goes on after a pause (`now_ms`).
    wake_at: Option<i64>,
    /// The last pause after an empty answer that came at once, and after
    /// an error.
    pause: i64,
    backoff: i64,
    /// Rounds in a row in which the client took no envelope.
    stalls: u32,
    /// The node the host has the focus on (SPEC-10.3.1).
    focused: Option<i32>,
    /// It came there from the keyboard: its ring is drawn (SPEC-10.3.3).
    /// Focus that follows the pointer is not shown, as on the web's
    /// `:focus-visible`.
    keyboard: bool,
    contacts: Vec<Contact>,
    selected: Option<usize>,
    name: String,
    input: String,
    focus: Field,
    /// Times a stale challenge has been replaced for the publication.
    retries: u8,
}

/// The whole body of a request whose `FETCH_DONE` has come.
fn read_all(req: Request) -> Vec<u8> {
    let mut out = Vec::new();
    let mut buf = [0u8; 2048];
    while let Ok(n @ 1..) = fetch_read(req, &mut buf) {
        out.extend_from_slice(&buf[..n]);
    }
    out
}

impl Page {
    fn layout(&self) -> Layout {
        let (w, h) = (self.window.width, self.window.height);
        let side_w = (w * 0.32).clamp(180.0, 260.0);
        let side = Rect::new(0.0, HEADER_H, side_w, (h - HEADER_H).max(0.0));
        let name = Rect::new(
            MARGIN,
            side.y + 40.0,
            (side_w - 2.0 * MARGIN - 8.0 - BUTTON_W).max(40.0),
            FIELD_H,
        );
        let add = Rect::new(name.right() + 8.0, name.y, BUTTON_W, FIELD_H);
        let list_y = name.bottom() + 12.0;
        let list = Rect::new(0.0, list_y, side_w, (h - list_y).max(0.0));
        let main_x = side_w + 1.0;
        let main_w = (w - main_x).max(0.0);
        let topic = Rect::new(main_x, HEADER_H, main_w, TOPIC_H);
        let composer = Rect::new(main_x, h - COMPOSER_H, main_w, COMPOSER_H);
        let thread = Rect::new(
            main_x,
            topic.bottom(),
            main_w,
            (composer.y - topic.bottom()).max(0.0),
        );
        let field = Rect::new(
            main_x + MARGIN,
            composer.y + (COMPOSER_H - FIELD_H) / 2.0,
            (main_w - 3.0 * MARGIN - BUTTON_W).max(40.0),
            FIELD_H,
        );
        let send = Rect::new(field.right() + MARGIN, field.y, BUTTON_W, FIELD_H);
        let connect_w = 200.0;
        let connect = Rect::new((w - connect_w) / 2.0, h / 2.0 + 60.0, connect_w, 40.0);
        Layout {
            side,
            name,
            add,
            list,
            topic,
            thread,
            composer,
            field,
            send,
            connect,
        }
    }

    // ---- the relay -----------------------------------------------------

    fn post(&mut self, verb: &str, body: &[u8], purpose: Net) -> bool {
        match fetch_begin(Method::Post, &format!("{}{verb}", relay()), body) {
            Ok(req) => {
                if purpose == Net::Fetch {
                    self.fetch_began = now_ms();
                }
                self.net.push((req, purpose));
                true
            }
            Err(e) => {
                let _ = log(Level::Warn, &format!("brev: {verb}: {}", e.name()));
                match purpose {
                    // A letter or a contact: said where it is, and the
                    // rounds with the relay go on.
                    Net::Send(c, l) => {
                        self.contacts[c].letters[l].state = State::Failed("nätet nås inte");
                        true
                    }
                    Net::Keys(c, _) => {
                        self.contacts[c].note = Note::Missing;
                        true
                    }
                    _ => self.trouble("nätet är inte beviljat eller nås inte"),
                }
            }
        }
    }

    fn challenge(&mut self, next: Next) -> bool {
        self.post("nonce", &relay::nonce(), Net::Nonce(next))
    }

    /// `FETCH_DONE` of a request to the relay.
    fn fetched(&mut self, request: i32, status: i32) -> bool {
        let Some(at) = self.net.iter().position(|(r, _)| r.0 == request) else {
            return false;
        };
        let (req, purpose) = self.net.remove(at);
        let body = read_all(req);
        let ok = status == 200;
        match purpose {
            Net::Nonce(next) => match relay::nonce_of(&body).filter(|_| ok) {
                Some(nonce) if next == Next::Publish => self.publish(nonce),
                Some(nonce) => self.prove(next, nonce),
                None => self.offline(status),
            },
            Net::Device if ok => {
                self.registered = true;
                self.backoff = 0;
                self.phase = Phase::Ready;
                self.challenge(Next::Fetch)
            }
            Net::Device if status == 403 && self.retries < 1 => {
                // A challenge that went stale while the user was asked.
                self.retries += 1;
                self.phase = Phase::Start;
                self.challenge(Next::Publish)
            }
            Net::Keys(c, again) => {
                let contact = &mut self.contacts[c];
                match relay::bundle_of(&body).filter(|_| ok) {
                    Some(bundle) => {
                        contact.bundle = Some(bundle.to_vec());
                        // Fetched again because the device was replaced:
                        // a new device, which the client asks about.
                        contact.note = if again { Note::Changed } else { Note::None };
                    }
                    None => contact.note = Note::Missing,
                }
                true
            }
            // Another device of the account has taken over at the relay.
            Net::Fetch if status == 410 => {
                self.phase = Phase::Replaced;
                true
            }
            Net::Fetch => match relay::queue_of(&body).filter(|_| ok) {
                Some(queue) => {
                    self.backoff = 0;
                    self.took(&queue)
                }
                None => self.offline(status),
            },
            Net::Ack if ok => {
                self.acking.clear();
                self.after_opening()
            }
            Net::Send(c, l) if ok => {
                self.contacts[c].letters[l].state = State::Sent;
                true
            }
            // No such device, or one that was replaced (410): the
            // account's device now is another, whose bundle is fetched;
            // the next letter goes to it once the user has said yes to it
            // in the client's row (fynd 1). The text is back in the
            // composer.
            Net::Send(c, l) if status == 404 || status == 410 => {
                let text = self.contacts[c].letters[l].text.clone();
                self.contacts[c].letters[l].state =
                    State::Failed("mottagaren har en ny enhet: skicka igen");
                if self.input.is_empty() && self.selected == Some(c) {
                    self.input = text;
                }
                let contact = &mut self.contacts[c];
                contact.session = None;
                contact.bundle = None;
                contact.note = Note::Looking;
                let name = contact.name.clone();
                self.post("keys", &relay::keys(&name), Net::Keys(c, true))
            }
            Net::Send(c, l) => {
                self.contacts[c].letters[l].state = State::Failed("reläet tog inte emot det");
                true
            }
            Net::Device | Net::Ack => self.offline(status),
        }
    }

    fn offline(&mut self, status: i32) -> bool {
        let _ = log(Level::Warn, &format!("brev: the relay answered {status}"));
        self.trouble("reläet svarade inte som det ska")
    }

    /// Offline for `why`: what was on its way to be acknowledged waits
    /// for the next try, which comes after a pause that doubles each time
    /// up to a minute, or when the user asks (fynd 4).
    fn trouble(&mut self, why: &'static str) -> bool {
        self.done.append(&mut self.acking);
        self.phase = Phase::Offline(why);
        self.backoff = (self.backoff * 2).clamp(RETRY_MS, PAUSE_MOST_MS);
        self.sleep(self.backoff)
    }

    /// Go on at `now_ms() + ms`: `frame` wakes the page then.
    fn sleep(&mut self, ms: i64) -> bool {
        self.wake_at = Some(now_ms().saturating_add(ms));
        request_frame();
        true
    }

    /// The pause is over: the next round with the relay, or a new try.
    fn wake(&mut self) -> bool {
        self.wake_at = None;
        match self.phase {
            Phase::Offline(_) => self.resume(),
            Phase::Ready => self.after_opening(),
            _ => false,
        }
    }

    /// A new try after an error: the rounds go on where they were, or the
    /// device is published again if it never was.
    fn resume(&mut self) -> bool {
        self.wake_at = None;
        if self.registered {
            self.phase = Phase::Ready;
            self.after_opening()
        } else {
            self.phase = Phase::Start;
            self.retries = 0;
            self.challenge(Next::Publish)
        }
    }

    // ---- the client ----------------------------------------------------

    /// Ask the client for the device's publication over `nonce`.
    fn publish(&mut self, nonce: [u8; relay::NONCE]) -> bool {
        self.nonce = Some(nonce);
        match msg::publish(&nonce) {
            Ok(id) => {
                self.asks.push((id, Ask::Publish));
                self.phase = Phase::Connecting;
                true
            }
            Err(VyError::Gesture) => {
                self.phase = Phase::Connect;
                true
            }
            Err(VyError::Denied) => {
                self.phase = Phase::Denied;
                true
            }
            Err(e) => {
                let _ = log(Level::Warn, &format!("brev: msg_device: {}", e.name()));
                self.trouble("klienten har inte Brev")
            }
        }
    }

    /// "Anslut till Brev", or "Använd Brev här" for a device that was
    /// replaced: the press the client may ask the user on.
    fn connect(&mut self) -> bool {
        match self.nonce.filter(|_| self.phase == Phase::Connect) {
            Some(nonce) => self.publish(nonce),
            None => {
                self.phase = Phase::Start;
                self.retries = 0;
                self.challenge(Next::Publish)
            }
        }
    }

    fn prove(&mut self, next: Next, nonce: [u8; relay::NONCE]) -> bool {
        match msg::prove(&nonce) {
            Ok(id) => {
                self.asks.push((id, Ask::Prove(next, nonce)));
                true
            }
            Err(VyError::Denied) => {
                self.phase = Phase::Revoked;
                true
            }
            Err(e) => {
                let _ = log(Level::Warn, &format!("brev: msg_device: {}", e.name()));
                self.trouble("klienten svarade inte")
            }
        }
    }

    /// A fetch's answer. Each envelope not seen before is given to the
    /// client to open, as many as it takes (SPEC-J.2.6); the cursor goes
    /// past those taken and no further, so the next fetch starts at the
    /// first one the client did not take.
    fn took(&mut self, queue: &[(u64, &[u8])]) -> bool {
        if queue.is_empty() {
            self.stalls = 0;
            if now_ms().saturating_sub(self.fetch_began) < QUICK_MS {
                // The relay did not wait: two others wait already. A
                // pause, longer each time, before the next round.
                self.pause = (self.pause * 2).clamp(PAUSE_MS, PAUSE_MOST_MS);
                return self.sleep(self.pause);
            }
            self.pause = 0;
            return self.after_opening();
        }
        self.pause = 0;
        let before = self.cursor;
        for (id, envelope) in queue {
            let seen = self.done.contains(id)
                || self.acking.contains(id)
                || self.asks.iter().any(|(_, a)| *a == Ask::Open(*id));
            if !seen {
                if self.asks.len() >= MAX_ASKS {
                    break;
                }
                match msg::open(envelope) {
                    Ok(request) => {
                        self.asks.push((request, Ask::Open(*id)));
                        self.opening += 1;
                    }
                    // Not an envelope the client takes: done with.
                    Err(VyError::Arg) => self.done.push(*id),
                    Err(VyError::Denied) => {
                        self.phase = Phase::Revoked;
                        return true;
                    }
                    // Not taken now (`Rate`): fetched again from here.
                    Err(_) => break,
                }
            }
            self.cursor = self.cursor.max(*id);
        }
        if self.cursor > before {
            self.stalls = 0;
        } else {
            self.stalls += 1;
            if self.stalls > 1 {
                // The client has taken nothing twice running: a pause.
                return self.sleep(PAUSE_MS);
            }
        }
        self.after_opening()
    }

    fn after_opening(&mut self) -> bool {
        if self.opening > 0 || self.phase != Phase::Ready || self.wake_at.is_some() {
            return true;
        }
        if self.done.is_empty() {
            self.challenge(Next::Fetch)
        } else {
            self.challenge(Next::Ack)
        }
    }

    /// `MSG_DONE` of a request to the client.
    fn answered(&mut self, request: i32, answer: Result<&[u8], VyError>) -> bool {
        let Some(at) = self.asks.iter().position(|(r, _)| *r == request) else {
            return false;
        };
        let (_, purpose) = self.asks.remove(at);
        match (purpose, answer) {
            (Ask::Publish, Ok(publication)) => match self.nonce.take() {
                Some(nonce) => {
                    self.post("device", &relay::device(&nonce, publication), Net::Device)
                }
                None => false,
            },
            (Ask::Publish, Err(VyError::Denied)) => {
                self.phase = Phase::Denied;
                true
            }
            (Ask::Publish, Err(e)) | (Ask::Prove(..), Err(e)) => {
                let _ = log(
                    Level::Warn,
                    &format!("brev: msg_device answered {}", e.name()),
                );
                if e == VyError::Denied {
                    self.phase = Phase::Revoked;
                    true
                } else {
                    self.trouble("klienten svarade inte")
                }
            }
            (Ask::Prove(Next::Ack, nonce), Ok(proof)) => {
                let ids: Vec<u64> = self
                    .done
                    .drain(..self.done.len().min(relay::MAX_ACK))
                    .collect();
                let body = relay::ack(&nonce, proof, &ids);
                self.acking = ids;
                self.post("ack", &body, Net::Ack)
            }
            (Ask::Prove(_, nonce), Ok(proof)) => self.post(
                "fetch",
                &relay::fetch(&nonce, proof, self.cursor, true),
                Net::Fetch,
            ),
            (Ask::Open(id), answer) => {
                self.opening = self.opening.saturating_sub(1);
                match answer {
                    Ok(bytes) => {
                        if let Some(o) = msg::opened(bytes) {
                            self.received(&o);
                        }
                        self.done.push(id);
                        // A letter has come: one held back for its
                        // sender's certificate may open now (beslut 17),
                        // and is fetched again.
                        if let Some(first) = self.held.iter().min() {
                            self.cursor = self.cursor.min(first.saturating_sub(1));
                            self.held.clear();
                        }
                    }
                    // Its sender's certificate has run out: it stays in
                    // the queue, and opens once they have renewed it.
                    Err(VyError::Net) => self.held.push(id),
                    Err(VyError::Arg) => self.done.push(id),
                    Err(_) => {}
                }
                self.after_opening()
            }
            (Ask::Seal(c, l), Ok(bytes)) => match msg::sealed(bytes) {
                Some(s) => {
                    let contact = &mut self.contacts[c];
                    contact.session = Some(s.session);
                    // The client has asked the user about a new contact or
                    // device, or did not need to.
                    if matches!(contact.note, Note::New | Note::Changed) {
                        contact.note = Note::None;
                    }
                    let body = relay::send(s.envelope);
                    if body.len() > relay::MAX_BODY {
                        self.contacts[c].letters[l].state = State::Failed("för långt");
                        return true;
                    }
                    self.post("send", &body, Net::Send(c, l))
                }
                None => {
                    self.contacts[c].letters[l].state = State::Failed("klienten svarade fel");
                    true
                }
            },
            (Ask::Seal(c, l), Err(e)) => {
                if e == VyError::Arg {
                    self.contacts[c].session = None;
                }
                self.contacts[c].letters[l].state = State::Failed(match e {
                    VyError::Denied => "inte skickat",
                    VyError::Net => "kontots certifikat har gått ut",
                    _ => "kunde inte förseglas",
                });
                true
            }
        }
    }

    /// A letter the client opened: to the conversation of its sender,
    /// made the first time. Only text is a letter (beslut 23): another
    /// page's data is never drawn as one, and in steg 1 this page sends
    /// none, so it takes none either: it is acknowledged and dropped.
    fn received(&mut self, o: &msg::Opened<'_>) {
        if o.art != msg::ART_TEXT {
            return;
        }
        let found = self.contacts.iter().position(|c| {
            c.account == Some(o.account) && c.service == o.service
                || c.account.is_none() && c.name == o.name
        });
        let i = match found {
            Some(i) => i,
            None if self.contacts.len() < MAX_CONTACTS => {
                self.contacts.push(Contact::new(o.name));
                self.contacts.len() - 1
            }
            // As many conversations as the page has room for.
            None => return,
        };
        let c = &mut self.contacts[i];
        c.name = String::from(o.name);
        c.service = String::from(o.service);
        c.account = Some(o.account);
        c.session = Some(o.session);
        c.note = match o.status {
            msg::NEW => Note::New,
            msg::CHANGED => Note::Changed,
            _ if c.note == Note::Missing || c.note == Note::Looking => Note::None,
            _ => c.note,
        };
        c.letters.push(Letter {
            mine: false,
            text: String::from(o.text),
            state: State::Received,
        });
        match self.selected {
            None => self.selected = Some(i),
            Some(s) if s != i => self.contacts[i].unread = true,
            Some(_) => {}
        }
    }

    // ---- what the user does --------------------------------------------

    fn add_contact(&mut self) -> bool {
        let name = String::from(self.name.trim());
        if name.is_empty() || self.phase != Phase::Ready {
            return false;
        }
        self.name.clear();
        if let Some(i) = self.contacts.iter().position(|c| c.name == name) {
            return self.select(i);
        }
        if self.contacts.len() >= MAX_CONTACTS {
            return false;
        }
        let mut contact = Contact::new(&name);
        contact.note = Note::Looking;
        self.contacts.push(contact);
        let i = self.contacts.len() - 1;
        self.selected = Some(i);
        self.post("keys", &relay::keys(&name), Net::Keys(i, false))
    }

    fn send(&mut self) -> bool {
        let Some(c) = self.selected.filter(|_| self.phase == Phase::Ready) else {
            return false;
        };
        let text = String::from(self.input.trim());
        let contact = &self.contacts[c];
        if text.is_empty() || contact.session.is_none() && contact.bundle.is_none() {
            return false;
        }
        let asked = match (&contact.session, &contact.bundle) {
            (Some(session), _) => msg::seal_in(session, msg::ART_TEXT, &text),
            (None, Some(bundle)) => msg::seal_to(bundle, msg::ART_TEXT, &text),
            (None, None) => return false,
        };
        self.input.clear();
        let l = contact.letters.len();
        let state = match asked {
            Ok(id) => {
                self.asks.push((id, Ask::Seal(c, l)));
                State::Sending
            }
            Err(_) => State::Failed("inte skickat"),
        };
        self.contacts[c].letters.push(Letter {
            mine: true,
            text,
            state,
        });
        true
    }

    /// Contact `i` chosen: its conversation shown, its letters read.
    fn select(&mut self, i: usize) -> bool {
        if i >= self.contacts.len() {
            return false;
        }
        self.selected = Some(i);
        self.contacts[i].unread = false;
        true
    }

    fn select_at(&mut self, x: f32, y: f32) -> bool {
        let list = self.layout().list;
        if !list.contains(x, y) {
            return false;
        }
        self.select(((y - list.y) / ROW_H) as usize)
    }

    /// The card's one button: connect, take the device back, or try now.
    fn press_card(&mut self) -> bool {
        match self.phase {
            Phase::Connect | Phase::Replaced => self.connect(),
            Phase::Offline(_) => self.resume(),
            _ => false,
        }
    }

    /// Enter or the space bar on the button that has the focus.
    fn activate(&mut self) -> bool {
        match self.focused {
            Some(ID_CONNECT) => self.press_card(),
            Some(ID_ADD) => self.add_contact(),
            Some(ID_SEND) => self.send(),
            Some(id) if id <= ID_CONTACT && id > ID_CONTACT - MAX_CONTACTS as i32 => {
                self.select((ID_CONTACT - id) as usize)
            }
            _ => false,
        }
    }

    fn set_focus(&mut self, field: Field) -> bool {
        if field == self.focus {
            return false;
        }
        self.focus = field;
        let l = self.layout();
        let _ = match field {
            Field::None => ime_end(),
            Field::Name => ime_begin(l.name),
            Field::Composer => ime_begin(l.field),
        };
        true
    }

    // ---- drawing -------------------------------------------------------

    /// Whether node `id` has the focus from the keyboard: its ring shows.
    fn ring_on(&self, id: i32) -> bool {
        self.keyboard && self.focused == Some(id)
    }

    fn button(&self, f: &mut Frame, r: Rect, id: i32, label: &str) -> Result<(), VyError> {
        // The focus, drawn by the page (SPEC-10.3.3): a ring around it.
        if self.ring_on(id) {
            f.rect(r.inset(-4.0), r.h / 2.0 + 4.0, ACCENT)?;
            f.rect(r.inset(-2.0), r.h / 2.0 + 2.0, WHITE)?;
        }
        f.rect(r, r.h / 2.0, ACCENT)?;
        f.text_centred(r, self.s.button, label)?;
        f.sem.node_with_id(id, Role::Button, r, label)?;
        Ok(())
    }

    /// One of the two text fields: the contact's name or the letter.
    fn field(&self, f: &mut Frame, r: Rect, which: Field, hint: &str) -> Result<(), VyError> {
        let (id, label, text) = match which {
            Field::Name => (ID_NAME, "Vy-ID-namn", self.name.as_str()),
            _ => (ID_COMPOSER, "Brev", self.input.as_str()),
        };
        let focused = self.focus == which;
        let line = if focused { 2.0 } else { 1.0 };
        f.rect(r, 8.0, if focused { ACCENT } else { RULE })?;
        f.rect(r.inset(line), 8.0 - line, PANEL)?;
        let tx = r.x + 10.0;
        let ty = r.y + (r.h - 19.0) / 2.0;
        if text.is_empty() {
            f.text(tx, ty, 0.0, self.s.placeholder, hint)?;
        } else {
            f.clipped(r.inset(line), 0.0, |f| {
                f.text(tx, ty, 0.0, self.s.field, text).map(|_| ())
            })?;
        }
        if focused {
            let (cx, _) = text_caret(self.s.field, text, text.len())?;
            f.rect(Rect::new(tx + cx, ty + 1.0, 1.0, 17.0), 0.0, INK)?;
        }
        f.sem
            .node(Role::Text, Rect::new(r.x, r.y, 0.0, 0.0), label)?;
        f.sem.node_with_id(id, Role::Textbox, r, text)?;
        Ok(())
    }

    /// The page before it is registered with the relay: a card that says
    /// where it stands.
    fn draw_card(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let card = Rect::new(
            (w - 460.0).max(0.0) / 2.0,
            h / 2.0 - 150.0,
            460.0_f32.min(w),
            280.0,
        );
        f.rect(card, 12.0, PANEL)?;
        let (head, text): (&str, String) = match self.phase {
            Phase::Start => ("Ansluter", String::from("Hämtar en fråga från reläet …")),
            Phase::Connect => (
                "Brev i ditt namn",
                String::from(
                    "Brev skickar och tar emot krypterade brev med ditt Vy-ID. Nycklarna stannar i Vy-klienten: sidan ber klienten försegla och öppna, och reläet ser bara kuvert. Vy frågar dig först om sajten får det.",
                ),
            ),
            Phase::Connecting => ("Ansluter", String::from("Väntar på Vy-klienten …")),
            Phase::Denied => (
                "Brev är inte tillåtet här",
                String::from(
                    "Du har sagt nej till brev på den här sajten. Vy kommer ihåg svaret; märket i adressfältet glömmer det.",
                ),
            ),
            Phase::Revoked => (
                "Brev är avstängt",
                String::from(
                    "Tillståndet togs tillbaka. Det du har läst finns kvar tills du stänger sidan.",
                ),
            ),
            Phase::Offline(why) => (
                "Ingen kontakt",
                format!("Brev nådde inte reläet: {why}. Brev försöker igen av sig självt, med allt längre paus, medan sidan visas."),
            ),
            Phase::Replaced => (
                "Brev används på en annan enhet",
                String::from(
                    "Ditt konto har öppnat Brev på en annan dator eller i en annan klient, och reläet lämnar dina brev dit. Det som väntade här har hämtats. Använder du Brev här igen ser dina kontakter att enheten har bytts.",
                ),
            ),
            Phase::Ready => return Ok(()),
        };
        let x = card.x + 24.0;
        let tw = card.w - 48.0;
        let hh = f.text(x, card.y + 24.0, tw, self.s.heading, head)?.h;
        f.sem
            .node(Role::Heading, Rect::new(x, card.y + 24.0, tw, hh), head)?;
        let ty = card.y + 24.0 + hh + 10.0;
        let th = f.text(x, ty, tw, self.s.body, &text)?.h;
        f.sem.node(Role::Text, Rect::new(x, ty, tw, th), &text)?;
        let label = match self.phase {
            Phase::Connect => Some("Anslut till Brev"),
            Phase::Replaced => Some("Använd Brev här"),
            Phase::Offline(_) => Some("Försök igen nu"),
            _ => None,
        };
        if let Some(label) = label {
            self.button(f, l.connect, ID_CONNECT, label)?;
        }
        Ok(())
    }

    fn draw_side(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        f.rect(l.side, 0.0, SIDE)?;
        f.rect(
            Rect::new(l.side.right(), l.side.y, 1.0, l.side.h),
            0.0,
            RULE,
        )?;
        let hy = l.side.y + 12.0;
        let hh = f.text(MARGIN, hy, 0.0, self.s.strong, "Kontakter")?.h;
        f.sem.node(
            Role::Heading,
            Rect::new(MARGIN, hy, l.side.w - 2.0 * MARGIN, hh),
            "Kontakter",
        )?;
        self.field(f, l.name, Field::Name, "Vy-ID-namn")?;
        self.button(f, l.add, ID_ADD, "Lägg till")?;
        f.clipped(l.list, 0.0, |f| {
            f.group(Role::List, l.list, "Kontakter", |f| {
                for (i, c) in self.contacts.iter().enumerate() {
                    let row = Rect::new(0.0, l.list.y + i as f32 * ROW_H, l.side.w, ROW_H);
                    if row.y > l.list.bottom() {
                        break;
                    }
                    if self.selected == Some(i) {
                        f.rect(row, 0.0, ACCENT_SOFT)?;
                        f.rect(Rect::new(0.0, row.y, 3.0, row.h), 0.0, ACCENT)?;
                    }
                    f.text(MARGIN, row.y + 8.0, 0.0, self.s.strong, &c.name)?;
                    let second = c.second_line();
                    let style = if matches!(c.note, Note::New | Note::Changed | Note::Missing) {
                        self.s.warn
                    } else {
                        self.s.small
                    };
                    let room = Rect::new(MARGIN, row.y + 28.0, row.w - 2.0 * MARGIN - 14.0, 18.0);
                    f.clipped(room, 0.0, |f| {
                        f.text(room.x, room.y, 0.0, style, &second).map(|_| ())
                    })?;
                    if c.unread {
                        f.rect(Rect::new(row.w - 20.0, row.y + 14.0, 8.0, 8.0), 4.0, ACCENT)?;
                    }
                    let id = ID_CONTACT - i as i32;
                    if self.ring_on(id) {
                        // The focus (SPEC-10.3.3): a ring inside the row.
                        let r = row.inset(1.0);
                        f.rect(Rect::new(r.x, r.y, r.w, 2.0), 0.0, ACCENT)?;
                        f.rect(Rect::new(r.x, r.bottom() - 2.0, r.w, 2.0), 0.0, ACCENT)?;
                        f.rect(Rect::new(r.x, r.y, 2.0, r.h), 0.0, ACCENT)?;
                        f.rect(Rect::new(r.right() - 2.0, r.y, 2.0, r.h), 0.0, ACCENT)?;
                    }
                    let mut spoken = format!("{}, {}", c.name, second);
                    if c.unread {
                        spoken.push_str(", oläst");
                    }
                    // A button, so that Tab reaches it and Enter or the
                    // space bar chooses it (SPEC-10.3.2, fynd 5).
                    f.sem.node_with_id(id, Role::Button, row, &spoken)?;
                }
                Ok(())
            })
        })?;
        Ok(())
    }

    fn draw_conversation(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        let Some(c) = self.selected.map(|i| &self.contacts[i]) else {
            let hint =
                "Inga brev än. Lägg till en kontakt med dess Vy-ID-namn, eller vänta på ett brev.";
            let r = Rect::new(l.thread.x + 32.0, l.topic.y + 48.0, l.thread.w - 64.0, 60.0);
            let h = f.text(r.x, r.y, r.w, self.s.body, hint)?.h;
            f.sem.node(Role::Text, Rect::new(r.x, r.y, r.w, h), hint)?;
            return Ok(());
        };
        // The topic: who, and what the client said of the account.
        f.rect(l.topic, 0.0, PANEL)?;
        f.rect(
            Rect::new(l.topic.x, l.topic.bottom() - 1.0, l.topic.w, 1.0),
            0.0,
            RULE,
        )?;
        let x = l.topic.x + MARGIN;
        let nh = f.text(x, l.topic.y + 8.0, 0.0, self.s.heading, &c.name)?.h;
        f.sem.node(
            Role::Heading,
            Rect::new(x, l.topic.y + 8.0, l.topic.w - 2.0 * MARGIN, nh),
            &c.name,
        )?;
        let about = match c.note {
            Note::New => format!(
                "{} · ett första brev från ett konto Vy inte kände",
                c.service
            ),
            Note::Changed => format!(
                "{} · ny enhet eller nyckel: Vy frågar dig innan nästa brev går",
                c.service
            ),
            Note::Missing => String::from("reläet känner inget sådant konto"),
            Note::Looking => String::from("hämtar nycklar …"),
            Note::None if c.service.is_empty() => String::from("Vy-ID"),
            Note::None => c.service.clone(),
        };
        let ay = l.topic.y + 8.0 + nh;
        let style = if matches!(c.note, Note::New | Note::Changed) {
            self.s.warn
        } else {
            self.s.small
        };
        f.text(x, ay, 0.0, style, &about)?;
        f.sem.node(
            Role::Text,
            Rect::new(x, ay, l.topic.w - 2.0 * MARGIN, 16.0),
            &about,
        )?;

        // The letters, the newest at the bottom.
        let max_w = ((l.thread.w - 2.0 * MARGIN) * 0.72 - 2.0 * BUBBLE_PAD_X).clamp(60.0, 400.0);
        let mut heights = Vec::with_capacity(c.letters.len());
        let mut total = 0.0;
        for letter in &c.letters {
            let style = if letter.mine {
                self.s.mine
            } else {
                self.s.body
            };
            let size = text_measure(style, max_w, &letter.text)?;
            heights.push(size);
            total += size.h + 2.0 * BUBBLE_PAD_Y + STAMP_H + GAP;
        }
        f.clipped(l.thread, 0.0, |f| {
            f.group(Role::List, l.thread, "Brev", |f| {
                let mut y = (l.thread.bottom() - MARGIN - total).min(l.thread.y + MARGIN);
                for (letter, size) in c.letters.iter().zip(&heights) {
                    let bw = size.w.min(max_w) + 2.0 * BUBBLE_PAD_X;
                    let bh = size.h + 2.0 * BUBBLE_PAD_Y;
                    let bx = if letter.mine {
                        l.thread.right() - MARGIN - bw
                    } else {
                        l.thread.x + MARGIN
                    };
                    let bubble = Rect::new(bx, y, bw, bh);
                    let (fill, style) = match (letter.mine, letter.state) {
                        (false, _) => (PANEL, self.s.body),
                        (true, State::Failed(_)) => (FAILED, self.s.mine),
                        (true, _) => (ACCENT, self.s.mine),
                    };
                    f.rect(bubble, 12.0, fill)?;
                    f.text(
                        bx + BUBBLE_PAD_X,
                        y + BUBBLE_PAD_Y,
                        max_w,
                        style,
                        &letter.text,
                    )?;
                    let stamp = match letter.state {
                        State::Received => String::from("öppnat av Vy"),
                        State::Sending => String::from("förseglas …"),
                        State::Sent => String::from("skickat, förseglat"),
                        State::Failed(why) => String::from(why),
                    };
                    let sy = bubble.bottom() + 2.0;
                    if letter.mine {
                        let sw = text_measure(self.s.small, 0.0, &stamp)?.w;
                        f.text(
                            l.thread.right() - MARGIN - sw,
                            sy,
                            0.0,
                            self.s.small,
                            &stamp,
                        )?;
                    } else {
                        f.text(bx, sy, 0.0, self.s.small, &stamp)?;
                    }
                    let who = if letter.mine { "Du" } else { c.name.as_str() };
                    let spoken = format!("{who}: {} ({stamp})", letter.text);
                    let item = Rect::new(
                        l.thread.x + MARGIN,
                        y,
                        l.thread.w - 2.0 * MARGIN,
                        bh + STAMP_H,
                    );
                    f.sem.node(Role::ListItem, item, &spoken)?;
                    y += bh + STAMP_H + GAP;
                }
                Ok(())
            })
        })?;

        // The composer.
        f.rect(l.composer, 0.0, PANEL)?;
        f.rect(
            Rect::new(l.composer.x, l.composer.y, l.composer.w, 1.0),
            0.0,
            RULE,
        )?;
        let hint = format!("Skriv till {}", c.name);
        self.field(f, l.field, Field::Composer, &hint)?;
        self.button(f, l.send, ID_SEND, "Skicka")
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let style = |size, weight, color| text_style(Font::Sans, size, weight, color);
        let mut page = Page {
            window,
            s: Styles {
                title: style(20.0, 700, INK)?,
                subtitle: style(13.0, 400, MUTED)?,
                heading: style(17.0, 700, INK)?,
                body: style(15.0, 400, INK)?,
                strong: style(15.0, 600, INK)?,
                small: style(12.0, 400, MUTED)?,
                mine: style(15.0, 400, WHITE)?,
                button: style(14.0, 600, WHITE)?,
                field: style(15.0, 400, INK)?,
                placeholder: style(15.0, 400, MUTED)?,
                warn: style(12.0, 600, WARN_INK)?,
            },
            phase: Phase::Start,
            nonce: None,
            net: Vec::new(),
            asks: Vec::new(),
            cursor: 0,
            opening: 0,
            done: Vec::new(),
            acking: Vec::new(),
            held: Vec::new(),
            registered: false,
            fetch_began: 0,
            wake_at: None,
            pause: 0,
            backoff: 0,
            stalls: 0,
            focused: None,
            keyboard: false,
            contacts: Vec::new(),
            selected: None,
            name: String::new(),
            input: String::new(),
            focus: Field::None,
            retries: 0,
        };
        page.challenge(Next::Publish);
        Ok(page)
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        // A pause: over, or one more frame to see whether it is.
        if let Some(at) = self.wake_at {
            if now_ms() >= at {
                self.wake();
            } else {
                request_frame();
            }
        }
        let window = Rect::new(0.0, 0.0, self.window.width, self.window.height);
        let l = self.layout();
        f.rect(window, 0.0, BG)?;
        f.group(Role::Main, window, "", |f| {
            let header = Rect::new(0.0, 0.0, window.w, HEADER_H);
            f.rect(header, 0.0, PANEL)?;
            f.rect(Rect::new(0.0, HEADER_H - 1.0, window.w, 1.0), 0.0, RULE)?;
            let th = f.text(MARGIN, 10.0, 0.0, self.s.title, TITLE)?.h;
            f.sem
                .node(Role::Heading, Rect::new(MARGIN, 10.0, 120.0, th), TITLE)?;
            let sy = 10.0 + th + 2.0;
            f.text(MARGIN, sy, 0.0, self.s.subtitle, SUBTITLE)?;
            f.sem.node(
                Role::Text,
                Rect::new(MARGIN, sy, window.w - 2.0 * MARGIN, 16.0),
                SUBTITLE,
            )?;
            if self.phase != Phase::Ready {
                if let Phase::Offline(_) = self.phase {
                    f.rect(Rect::new(0.0, HEADER_H, window.w, 4.0), 0.0, WARN_BG)?;
                }
                return self.draw_card(f, &l);
            }
            self.draw_side(f, &l)?;
            self.draw_conversation(f, &l)
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        match event {
            Event::PointerDown { x, y, .. } => {
                let l = self.layout();
                match self.phase {
                    Phase::Connect | Phase::Replaced | Phase::Offline(_)
                        if l.connect.contains(x, y) =>
                    {
                        self.press_card()
                    }
                    Phase::Ready if l.add.contains(x, y) => self.add_contact(),
                    Phase::Ready if self.selected.is_some() && l.send.contains(x, y) => self.send(),
                    Phase::Ready => self.select_at(x, y),
                    _ => false,
                }
            }
            Event::TextInput { text } => {
                let (field, most) = match self.focus {
                    Field::Name => (&mut self.name, MAX_NAME),
                    Field::Composer => (&mut self.input, MAX_INPUT),
                    Field::None => return false,
                };
                if field.len() + text.len() > most {
                    return false;
                }
                field.push_str(text);
                true
            }
            Event::KeyDown { code, repeat, .. } => match (code, self.focus) {
                (key::ENTER, Field::Name) => self.add_contact(),
                (key::ENTER, Field::Composer) => self.send(),
                // A button with the focus: Enter or the space bar.
                (key::ENTER | key::SPACE, Field::None) if self.focused.is_some() && !repeat => {
                    self.activate()
                }
                (key::ENTER, Field::None) => self.press_card(),
                (key::BACKSPACE, Field::Name) => self.name.pop().is_some(),
                (key::BACKSPACE, Field::Composer) => self.input.pop().is_some(),
                _ => false,
            },
            Event::Focus {
                node,
                gained,
                keyboard,
            } => {
                // A ring that comes or goes is a reason to draw again.
                let before = self.focused.filter(|_| self.keyboard);
                if gained {
                    self.focused = Some(node.0);
                    self.keyboard = keyboard;
                } else if self.focused == Some(node.0) {
                    self.focused = None;
                }
                let ring = self.focused.filter(|_| self.keyboard) != before;
                let field = match (node.0, gained) {
                    (ID_NAME, true) => self.set_focus(Field::Name),
                    (ID_COMPOSER, true) => self.set_focus(Field::Composer),
                    (_, true) => self.set_focus(Field::None),
                    (ID_NAME, false) if self.focus == Field::Name => self.set_focus(Field::None),
                    (ID_COMPOSER, false) if self.focus == Field::Composer => {
                        self.set_focus(Field::None)
                    }
                    _ => false,
                };
                ring || field
            }
            Event::FetchDone {
                request, status, ..
            } => self.fetched(request, status),
            Event::MsgDone { request, answer } => self.answered(request, answer),
            Event::Capability {
                cap: Capability::Messaging,
                granted: false,
            } => {
                self.phase = Phase::Revoked;
                true
            }
            _ => false,
        }
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
        let l = self.layout();
        let _ = match self.focus {
            Field::Name => ime_begin(l.name),
            Field::Composer => ime_begin(l.field),
            Field::None => Ok(()),
        };
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod review_0109;
#[cfg(test)]
mod tests;
