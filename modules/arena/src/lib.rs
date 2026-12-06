//! Arena: two to ten in one room on a server, a ring that shrinks, and
//! the last one standing has the round.
//!
//! - W, A, S, D or the arrows run; the pointer aims; the button shoots.
//!   B asks for a bot and N sends one away, so one alone can play.
//! - The room decides everything (docs/multiplayer/README.md). Its rules
//!   run on the server, in a module of their own beside this page, and
//!   are computed only when a player asks. The page asks with
//!   `fetch_begin` against its own origin, one question at a time and at
//!   most one a frame: what its player wants, and it gets back where
//!   everything was and how it moves. Between answers it draws from that.
//! - The arena is the 3D layer of ABI 1.1 (SPEC appendix D), seen from
//!   above and behind. The page works out its models, one a frame.
//! - `net` for the page's own origin is all it asks for (SPEC-8.2.3). A
//!   page cannot learn where it was fetched from, so the origin is
//!   written into the module when the page is published (`ORIGIN`).
#![cfg_attr(not(test), no_std)]
#[cfg(test)]
extern crate std;

extern crate alloc;

mod client;
mod math;
mod models;
mod three;

#[cfg(test)]
mod tests;

use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::geo::M;
use arena_rules::wire::{self, flag};
use arena_rules::{Phase, FULL, NOBODY, ROUNDS};
use client::Client;
use three::{Bolt, Picture, Shown, Three, COLOURS};
use vy_sdk::api::Request;
use vy_sdk::event::button;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Palette, Response, Theme};
use vy_sdk::{fetch_begin, fetch_cancel, fetch_read, key_down, now_ms, random, Method};

const KEY_A: i32 = 0x04;
const KEY_B: i32 = 0x05;
const KEY_D: i32 = 0x07;
const KEY_N: i32 = 0x11;
const KEY_S: i32 = 0x16;
const KEY_W: i32 = 0x1A;
const KEY_RIGHT: i32 = 0x4F;
const KEY_LEFT: i32 = 0x50;
const KEY_DOWN: i32 = 0x51;
const KEY_UP: i32 = 0x52;

const ID_MORE: i32 = -10;
const ID_FEWER: i32 = -11;

const CARD: Color = Color::rgba(0x12, 0x16, 0x2C, 0xD0);
const BAR: Color = Color::rgba(0x12, 0x16, 0x2C, 0x9C);
const PALETTE: Palette = Palette::DARK;

/// The page's name on its server: its rooms are under it.
const ROOMS: &str = "/_vy/room/arena/";
/// With no answer for this long, the page says so.
const QUIET_MS: i64 = 2_500;
/// With none for this long, the room has let the player go: start over.
const LOST_MS: i64 = 12_000;
/// While nothing can happen, the page asks this seldom.
const IDLE_ASK_MS: i64 = 120;
/// And never more often than this, however fast the screen: a server lets
/// a player ask 120 times a second (`vy_room::Limits`), and a frame of a
/// fast screen is 4 ms.
const LEAST_ASK_MS: i64 = 12;

/// Length of the block the page's origin is written in.
pub const ORIGIN_LEN: usize = 128;
/// What the block starts with.
pub const ORIGIN_MARKER: &[u8] = b"VY-SITE-ORIGIN ";
/// The origin when nothing was written over the block: a server on this
/// machine, as `vy-serve` starts by default.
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

/// `VY-SITE-ORIGIN <origin>`, padded with spaces. `vy-publish build
/// --origin` writes the origin of the site the package is for over what
/// follows the marker, and into the manifest's `net`; the page reads the
/// block with volatile loads, so the optimizer cannot fold the
/// placeholder into the code.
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

/// Names for players who have not been asked for one: an animal and a
/// number, drawn by the host's chance.
const ANIMALS: [&str; 16] = [
    "Räv", "Uggla", "Lo", "Järv", "Älg", "Mård", "Hök", "Gädda", "Bäver", "Orre", "Tärna", "Lax",
    "Mes", "Varg", "Utter", "Trana",
];

fn a_name() -> String {
    let mut dice = [0u8; 2];
    // Without chance everyone is the first animal; the room tells them apart.
    let _ = random(&mut dice);
    let mut name = String::from(ANIMALS[dice[0] as usize % ANIMALS.len()]);
    name.push(' ');
    name.push_str(&number(u32::from(dice[1]) % 90 + 10));
    name
}

fn cat(parts: &[&str]) -> String {
    let mut out = String::new();
    for p in parts {
        out.push_str(p);
    }
    out
}

fn number(n: u32) -> String {
    let mut digits = [0u8; 10];
    let mut i = digits.len();
    let mut n = n;
    loop {
        i -= 1;
        digits[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    String::from_utf8_lossy(&digits[i..]).into_owned()
}

/// Where the page is with its room.
enum Link {
    /// Not in a room; it asks for one at `again`.
    Out { again: i64 },
    /// It has asked to come in.
    Joining { request: Request },
    /// In a room.
    In {
        ticket: [u8; 16],
        /// The question on its way, and when it was sent.
        flying: Option<(Request, i64)>,
        /// When the last question was sent, and the last answer came.
        asked: i64,
        heard: i64,
    },
}

struct Styles {
    title: StyleId,
    big: StyleId,
    read: StyleId,
    small: StyleId,
    tag: StyleId,
    dim: StyleId,
}

struct Layout {
    window: Rect,
    more: Rect,
    fewer: Rect,
}

pub struct Page {
    window: Window,
    theme: Theme,
    s: Styles,
    three: Three,
    client: Client,
    link: Link,
    origin: String,
    name: String,
    /// The room's code, once in.
    code: String,
    /// Why the page is not in a room, when it has been told.
    trouble: Option<&'static str>,
    /// The page may not use the net at all, and says what that means.
    denied: bool,
    pointer: Option<(f32, f32)>,
    more: Button,
    fewer: Button,
    last_frame: i64,
    /// The eye has been put where the room's first answer wants it.
    placed: bool,
}

impl Page {
    fn layout(&self) -> Layout {
        let (w, h) = (self.window.width, self.window.height);
        let bw = 150.0;
        // Side by side where there is room beside the bar in the middle,
        // else one above the other.
        let (more, fewer) = if w >= 1100.0 {
            (
                Rect::new(w - 2.0 * bw - 26.0, h - 52.0, bw, 36.0),
                Rect::new(w - bw - 16.0, h - 52.0, bw, 36.0),
            )
        } else {
            (
                Rect::new(w - bw - 16.0, h - 96.0, bw, 36.0),
                Rect::new(w - bw - 16.0, h - 52.0, bw, 36.0),
            )
        };
        Layout {
            window: Rect::new(0.0, 0.0, w, h),
            more,
            fewer,
        }
    }

    /// The step the keys ask for: up on the screen is +y in the arena.
    fn keys() -> (i16, i16) {
        let held = |a: i32, b: i32| key_down(a) || key_down(b);
        let x = i16::from(held(KEY_D, KEY_RIGHT)) - i16::from(held(KEY_A, KEY_LEFT));
        let y = i16::from(held(KEY_W, KEY_UP)) - i16::from(held(KEY_S, KEY_DOWN));
        (x, y)
    }

    /// Ask to come in to a room.
    fn join(&mut self, now: i64) {
        let mut body = Vec::with_capacity(1 + self.name.len());
        // No code: any open room.
        body.push(0);
        body.extend_from_slice(self.name.as_bytes());
        let url = cat(&[&self.origin, ROOMS, "join"]);
        self.link = match fetch_begin(Method::Post, &url, &body) {
            Ok(request) => {
                self.denied = false;
                Link::Joining { request }
            }
            Err(e) => {
                let _ = log(Level::Warn, &cat(&["arena: join refused: ", e.name()]));
                self.trouble = Some("Sidan får inte nå sin server.");
                self.denied = e == VyError::Denied;
                Link::Out { again: now + 5_000 }
            }
        };
    }

    /// The page is hidden and draws no more, so it asks no more: its
    /// room is told that the figure stands still and that the trigger is
    /// let go. The tab sends its requests in the order they were made, so
    /// this one is heard after the question that may be on its way.
    fn part(&mut self, now: i64) {
        self.client.set_trigger(false);
        let Link::In { ticket, .. } = &self.link else {
            return;
        };
        let mut body = [0u8; 16 + wire::MAX_ASK];
        body[..16].copy_from_slice(ticket);
        let n = self.client.parting(now, &mut body[16..]);
        let url = cat(&[&self.origin, ROOMS, "sync"]);
        // Its answer is read to its end like any other and says nothing
        // the next question's does not.
        let _ = fetch_begin(Method::Post, &url, &body[..16 + n]);
    }

    /// Send the next question if none is on its way and it is time.
    fn ask(&mut self, now: i64) {
        let Link::In {
            ticket,
            flying,
            asked,
            heard,
        } = &mut self.link
        else {
            return;
        };
        if flying.is_some() {
            return;
        }
        if now - *heard > LOST_MS {
            // The room has let go of a player this quiet.
            self.client.forget();
            self.link = Link::Out { again: now };
            return;
        }
        // While nothing moves, ask seldom; in a round, as often as the
        // answers come.
        let calm = !self.client.live
            || (self.client.world.phase == Phase::Lobby && self.client.world.n_fig <= 1);
        if now - *asked < LEAST_ASK_MS {
            return;
        }
        if calm && !self.client.pressing() && now - *asked < IDLE_ASK_MS {
            return;
        }
        let mut body = [0u8; 16 + wire::MAX_ASK];
        body[..16].copy_from_slice(ticket);
        let n = self.client.ask(now, &mut body[16..]);
        let url = cat(&[&self.origin, ROOMS, "sync"]);
        *asked = now;
        match fetch_begin(Method::Post, &url, &body[..16 + n]) {
            Ok(request) => *flying = Some((request, now)),
            // Never sent: what it carried is still to be said.
            Err(_) => self.client.unanswered(),
        }
    }

    /// An answer to a request of the page's came.
    fn answered(&mut self, request: i32, status: i32, now: i64) {
        // Whatever came of it, the request is read to its end or let go:
        // one that is left open counts against the 64 a page may have
        // (SPEC-5.2.7), and a page that fails 64 times would ask no more.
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
        match &mut self.link {
            Link::Joining { request: r } if r.0 == request => {
                if status == 200 && body.len() >= 18 && body.len() == 18 + body[17] as usize {
                    let mut ticket = [0u8; 16];
                    ticket.copy_from_slice(&body[..16]);
                    self.code = String::from_utf8_lossy(&body[18..]).into_owned();
                    self.trouble = None;
                    self.client.forget();
                    self.link = Link::In {
                        ticket,
                        flying: None,
                        asked: 0,
                        heard: now,
                    };
                } else {
                    self.trouble = Some(match status {
                        503 => "Det är fullt just nu.",
                        404 => "Servern har inga rum för Arena.",
                        s if s < 0 => "Ingen kontakt med servern.",
                        _ => "Servern svarade inte som väntat.",
                    });
                    self.link = Link::Out { again: now + 2_000 };
                }
            }
            Link::In { flying, heard, .. } if flying.is_some_and(|(r, _)| r.0 == request) => {
                let sent = flying.take().map_or(now, |(_, at)| at);
                if status == 200 {
                    if self.client.answer(&body, sent, now) {
                        *heard = now;
                    } else {
                        // The room took the question; its answer cannot
                        // be read (rules of another version, say). What
                        // was said is not said again, and a room that
                        // stays unreadable is given up in time.
                        self.client.said();
                    }
                } else if status == 410 {
                    // The room does not know the player any more.
                    self.client.forget();
                    self.link = Link::Out { again: now };
                } else {
                    // No answer from the room: the next question is asked
                    // as usual, with what this one carried, and a room
                    // that stays quiet is given up in time.
                    self.client.unanswered();
                }
            }
            _ => {}
        }
    }

    /// What the layer is to draw now.
    fn picture(&self, now: i64) -> Picture {
        let c = &self.client;
        let mut p = Picture {
            clock: (now % 1_000_000) as f32,
            ..Picture::default()
        };
        if !c.live {
            return p;
        }
        let room = c.room_now(now);
        let w = &c.world;
        let metres = |v: f32| v / M as f32;
        for f in &w.fig[..w.n_fig] {
            let (x, z) = c.shown(f, now);
            let mine = f.slot == c.you;
            let aim = if mine { c.aim() } else { f.aim };
            let step = c.stride(f);
            p.figures.push(Shown {
                slot: f.slot,
                x: metres(x),
                z: metres(z),
                facing: math::heading(f32::from(aim.0), f32::from(aim.1)),
                going: (
                    step.0 as f32 * 1000.0 / M as f32,
                    step.1 as f32 * 1000.0 / M as f32,
                ),
                alive: f.is(flag::ALIVE),
                here: f.is(flag::ALIVE) || f.is(flag::IN_ROUND),
                mine,
            });
        }
        for s in &w.shots[..w.n_shots] {
            if room <= s.t0 || room >= s.end {
                continue;
            }
            let q = s.pos(room);
            p.bolts.push(Bolt {
                x: metres(q.0 as f32),
                z: metres(q.1 as f32),
                facing: math::heading(s.u.0 as f32, s.u.1 as f32),
                owner: s.owner,
            });
        }
        if matches!(w.phase, Phase::Countdown | Phase::Play | Phase::RoundEnd) {
            let r = w.ring(room);
            p.ring = Some((
                metres(w.ring_c.0 as f32),
                metres(w.ring_c.1 as f32),
                metres(r as f32),
            ));
            p.next_ring = Some(metres(arena_rules::ring_after(r) as f32));
        }
        for fl in &c.flashes {
            let gone = (now - fl.since) as f32 / client::FLASH_MS as f32;
            p.flashes.push((
                metres(fl.at.0 as f32),
                metres(fl.at.1 as f32),
                gone.clamp(0.0, 1.0),
                fl.by,
            ));
        }
        p
    }

    /// Where the eye should look, and from how far.
    fn attention(&self, p: &Picture) -> ([f32; 3], f32) {
        let mine = p.figures.iter().find(|s| s.mine);
        match mine {
            Some(s) if s.alive => {
                // A little towards where the player aims.
                let (ax, az) = match self.aimed(s) {
                    Some((x, z)) => ((x - s.x) * 0.16, (z - s.z) * 0.16),
                    None => (0.0, 0.0),
                };
                (
                    [s.x + ax.clamp(-3.0, 3.0), 0.0, s.z + az.clamp(-3.0, 3.0)],
                    three::NEAR_BY,
                )
            }
            // Watching: the whole of what is left of the ring.
            _ => match p.ring {
                Some((cx, cz, _)) => ([cx * 0.5, 0.0, cz * 0.5 - 2.0], three::FAR_OFF),
                None => ([0.0, 0.0, -2.0], three::FAR_OFF),
            },
        }
    }

    /// Where on the floor the pointer points, seen from a figure.
    fn aimed(&self, _s: &Shown) -> Option<(f32, f32)> {
        let (px, py) = self.pointer?;
        self.three
            .eye(self.window.width, self.window.height)
            .floor(px, py, three::AIM_HEIGHT)
    }

    /// Tell the room's picture which way the player faces: from its
    /// figure to where the pointer points on the floor.
    fn aim(&mut self, now: i64) {
        let Some(f) = self.client.mine().copied() else {
            return;
        };
        let (x, z) = self.client.shown(&f, now);
        let Some((px, pz)) = self.pointer.and_then(|(px, py)| {
            self.three
                .eye(self.window.width, self.window.height)
                .floor(px, py, three::AIM_HEIGHT)
        }) else {
            return;
        };
        // In sixteenths of a metre: fine enough for any distance in the
        // arena, and within what an input holds.
        let dx = (px - x / M as f32) * 16.0;
        let dz = (pz - z / M as f32) * 16.0;
        let fit = |v: f32| v.clamp(-30_000.0, 30_000.0) as i16;
        if dx * dx + dz * dz > 4.0 {
            self.client.set_aim((fit(dx), fit(dz)));
        }
    }

    fn headline(&self, now: i64) -> String {
        let c = &self.client;
        let w = &c.world;
        let name = |slot: u8| w.figure(slot).map_or("Någon", |f| f.name());
        let left = |until: i64| {
            let ms = (until - c.room_now(now)).max(0);
            number(((ms + 999) / 1000) as u32)
        };
        let round = number(u32::from(w.round) + 1);
        let of = number(u32::from(ROUNDS));
        match w.phase {
            Phase::Lobby => "Väntar på fler spelare".into(),
            Phase::Countdown => cat(&["Runda ", &round, " börjar om ", &left(w.phase_end)]),
            Phase::Play => {
                let standing = w.fig[..w.n_fig]
                    .iter()
                    .filter(|f| f.is(flag::ALIVE) && f.is(flag::IN_ROUND))
                    .count();
                cat(&[
                    "Runda ",
                    &round,
                    " av ",
                    &of,
                    " · ",
                    &number(standing as u32),
                    " kvar",
                ])
            }
            Phase::RoundEnd if w.winner == NOBODY => "Ingen vann rundan".into(),
            Phase::RoundEnd if w.winner == c.you => "Du vann rundan!".into(),
            Phase::RoundEnd => cat(&[name(w.winner), " vann rundan"]),
            Phase::MatchEnd if w.winner == NOBODY => "Matchen slutade oavgjort".into(),
            Phase::MatchEnd if w.winner == c.you => "Du vann matchen!".into(),
            Phase::MatchEnd => cat(&[name(w.winner), " vann matchen"]),
        }
    }

    /// The line that says how things stand with the server.
    fn status(&self, now: i64) -> String {
        match &self.link {
            Link::Out { .. } => self.trouble.unwrap_or("Ansluter …").into(),
            Link::Joining { .. } => "Ansluter …".into(),
            Link::In { heard, .. } if now - *heard > QUIET_MS => "Servern svarar inte …".into(),
            Link::In { .. } if !self.client.live => "Ansluter …".into(),
            Link::In { .. } => cat(&["Rum ", &self.code]),
        }
    }

    /// A page that may not use the net cannot be played, and a visitor
    /// is told what to do in words that need no manual. Mostly the
    /// address has not confirmed its key in DNS, as on a shared host
    /// name: Vy then asks whether the page may reach its own server
    /// (SPEC-7.4.7), and a Vy older than the rule does not ask. The page
    /// cannot tell which Vy it runs in, and says what holds in both.
    fn say_denied(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        const TITLE: &str = "Arena behöver nå sin server";
        const LINES: [&str; 4] = [
            "Vy frågar om det när utgivaren inte är bekräftad.",
            "Svarade du nej, ändrar du det i adressfältet.",
            "Frågar Vy inte alls behövs en nyare Vy, eller",
            "en egen server: docs/EXEMPEL.md.",
        ];
        let w = (ww - 24.0).min(420.0);
        let h = 148.0;
        let panel = Rect::new((ww - w) / 2.0, (wh - h) / 2.0, w, h);
        f.rect(panel, 12.0, BAR)?;
        f.sem.node(
            Role::Text,
            panel,
            "Arena behöver nå sin server. Vy frågar om det när utgivaren inte är bekräftad. Svarade du nej, ändrar du det i adressfältet. Frågar Vy inte alls behövs en nyare Vy, eller en egen server: docs/EXEMPEL.md.",
        )?;
        f.text_centred(
            Rect::new(panel.x, panel.y + 14.0, w, 28.0),
            self.s.title,
            TITLE,
        )?;
        for (i, line) in LINES.iter().enumerate() {
            // The last two lines stand a little apart: they are for a Vy
            // that does not ask.
            let y = panel.y + 50.0 + i as f32 * 20.0 + if i >= 2 { 8.0 } else { 0.0 };
            f.text_centred(Rect::new(panel.x, y, w, 20.0), self.s.small, line)?;
        }
        Ok(())
    }

    fn hud(&self, f: &mut Frame, l: &Layout, eye: &three::Eye, now: i64) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let (ww, wh) = (l.window.w, l.window.h);

        // The bar at the top: the page, the room, how things stand.
        f.rect(Rect::new(0.0, 0.0, ww, 40.0), 0.0, BAR)?;
        f.sem
            .node(Role::Heading, Rect::new(16.0, 8.0, 80.0, 24.0), "Arena")?;
        f.text(16.0, 9.0, 0.0, self.s.title, "Arena")?;
        let status = self.status(now);
        let size = text_measure(self.s.small, 0.0, &status)?;
        f.sem.node(
            Role::Text,
            Rect::new(ww - size.w - 16.0, 11.0, size.w, 20.0),
            &status,
        )?;
        f.text(ww - size.w - 16.0, 12.0, 0.0, self.s.small, &status)?;
        if !c.live {
            if self.denied {
                self.say_denied(f, ww, wh)?;
            }
            return Ok(());
        }
        let headline = self.headline(now);
        let r = Rect::new(120.0, 0.0, ww - 240.0, 40.0);
        f.sem.node(Role::Text, r, &headline)?;
        f.text_centred(r, self.s.title, &headline)?;

        // A name and what is left over each figure that stands.
        for fig in &w.fig[..w.n_fig] {
            if !fig.is(flag::ALIVE) {
                continue;
            }
            let (x, z) = c.shown(fig, now);
            let top = [x / M as f32, 2.35, z / M as f32];
            let Some((sx, sy)) = eye.project(top) else {
                continue;
            };
            if sx < -80.0 || sx > ww + 80.0 || sy < 44.0 || sy > wh {
                continue;
            }
            let name = fig.name();
            let size = text_measure(self.s.tag, 0.0, name)?;
            f.text(sx - size.w / 2.0, sy - 22.0, 0.0, self.s.tag, name)?;
            let left = fig.strength(c.room_now(now)) as f32 / FULL as f32;
            let colour = COLOURS[fig.slot as usize % COLOURS.len()].1;
            f.rect(
                Rect::new(sx - 22.0, sy - 5.0, 44.0, 5.0),
                2.5,
                Color::rgba(0, 0, 0, 0x90),
            )?;
            f.rect(
                Rect::new(sx - 22.0, sy - 5.0, 44.0 * left.clamp(0.0, 1.0), 5.0),
                2.5,
                colour,
            )?;
        }

        // The table: who is here, rounds won, how many each has put out.
        let rows = w.n_fig as f32;
        let table = Rect::new(ww - 236.0, 52.0, 220.0, 34.0 + rows * 22.0);
        f.rect(table, 10.0, CARD)?;
        f.group(
            Role::List,
            table,
            "Spelare: vunna rundor och utslagna",
            |f| {
                f.text(table.x + 14.0, table.y + 8.0, 0.0, self.s.dim, "Spelare")?;
                let head = "rundor · utslagna";
                let size = text_measure(self.s.dim, 0.0, head)?;
                f.text(
                    table.right() - size.w - 14.0,
                    table.y + 8.0,
                    0.0,
                    self.s.dim,
                    head,
                )?;
                for (i, fig) in w.fig[..w.n_fig].iter().enumerate() {
                    let y = table.y + 30.0 + i as f32 * 22.0;
                    let colour = COLOURS[fig.slot as usize % COLOURS.len()].1;
                    f.rect(Rect::new(table.x + 14.0, y + 4.0, 10.0, 10.0), 5.0, colour)?;
                    let out = !fig.is(flag::ALIVE);
                    let mut who = String::from(fig.name());
                    if fig.slot == c.you {
                        who.push_str(" (du)");
                    }
                    let style = if out { self.s.dim } else { self.s.read };
                    let score = cat(&[
                        &number(u32::from(fig.score)),
                        " · ",
                        &number(u32::from(fig.outs)),
                    ]);
                    let row = Rect::new(table.x, y, table.w, 22.0);
                    f.sem
                        .node(Role::ListItem, row, &cat(&[&who, ": ", &score]))?;
                    f.text(table.x + 32.0, y, 0.0, style, &who)?;
                    let size = text_measure(style, 0.0, &score)?;
                    f.text(table.right() - size.w - 14.0, y, 0.0, style, &score)?;
                }
                Ok(())
            },
        )?;

        // What happened lately.
        for (i, line) in c.feed.iter().rev().enumerate() {
            let y = wh - 96.0 - i as f32 * 20.0;
            f.sem
                .node(Role::Text, Rect::new(16.0, y, 300.0, 20.0), &line.text)?;
            f.text(16.0, y, 0.0, self.s.small, &line.text)?;
        }

        // The player's own strength.
        if let Some(me) = c.mine() {
            let bar = Rect::new(ww / 2.0 - 130.0, wh - 44.0, 260.0, 16.0);
            let left = me.strength(c.room_now(now)).max(0) as f32 / FULL as f32;
            let colour = COLOURS[me.slot as usize % COLOURS.len()].1;
            f.rect(bar.inset(-3.0), 11.0, CARD)?;
            if me.is(flag::ALIVE) {
                f.rect(
                    Rect::new(bar.x, bar.y, bar.w * left.clamp(0.0, 1.0), bar.h),
                    8.0,
                    colour,
                )?;
            }
            let words = if me.is(flag::ALIVE) {
                cat(&["Kraft ", &number((left * 100.0 + 0.5) as u32)])
            } else if me.is(flag::IN_ROUND) {
                "Du är ute den här rundan".into()
            } else {
                "Du är med från nästa runda".into()
            };
            let over = Rect::new(bar.x, bar.y - 30.0, bar.w, 22.0);
            f.rect(over.inset(-3.0), 11.0, BAR)?;
            f.sem.node(Role::Text, over, &words)?;
            f.text_centred(over, self.s.small, &words)?;
        }

        // The big words in the middle between rounds.
        if matches!(
            w.phase,
            Phase::Countdown | Phase::RoundEnd | Phase::MatchEnd
        ) {
            let words = match w.phase {
                Phase::Countdown => {
                    let ms = (w.phase_end - c.room_now(now)).max(0);
                    number(((ms + 999) / 1000) as u32)
                }
                _ => headline,
            };
            f.text_centred(Rect::new(0.0, wh * 0.2, ww, 60.0), self.s.big, &words)?;
        }
        // How to play, where the window has room for it beside the bar.
        let hint = "WASD springer · pekaren siktar · knappen skjuter";
        let size = text_measure(self.s.dim, 0.0, hint)?;
        let under = Rect::new(10.0, wh - 40.0, size.w + 16.0, 26.0);
        if under.right() + 12.0 < ww / 2.0 - 133.0 {
            f.rect(under, 13.0, BAR)?;
            f.sem.node(Role::Text, under, hint)?;
            f.text(18.0, wh - 36.0, 0.0, self.s.dim, hint)?;
        }

        self.more
            .draw(f, l.more, &self.theme, "Lägg till bot (B)")?;
        self.fewer
            .draw(f, l.fewer, &self.theme, "Ta bort bot (N)")?;

        // Where the pointer aims.
        if let Some((px, py)) = self.pointer {
            if py > 40.0 && !l.more.contains(px, py) && !l.fewer.contains(px, py) {
                let white = Color::rgba(0xFF, 0xFF, 0xFF, 0xE0);
                f.rect(Rect::new(px - 9.0, py - 1.0, 6.0, 2.0), 0.0, white)?;
                f.rect(Rect::new(px + 3.0, py - 1.0, 6.0, 2.0), 0.0, white)?;
                f.rect(Rect::new(px - 1.0, py - 9.0, 2.0, 6.0), 0.0, white)?;
                f.rect(Rect::new(px - 1.0, py + 3.0, 2.0, 6.0), 0.0, white)?;
            }
        }
        Ok(())
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let white = Color::rgb(0xFF, 0xFF, 0xFF);
        Ok(Self {
            window,
            theme: Theme::custom(PALETTE, Font::Sans, 14.0)?,
            s: Styles {
                title: text_style(Font::Sans, 17.0, 700, white)?,
                big: text_style(Font::Sans, 44.0, 800, white)?,
                read: text_style(Font::Sans, 14.0, 500, Color::rgb(0xEA, 0xEE, 0xFF))?,
                small: text_style(Font::Sans, 14.0, 500, Color::rgb(0xDC, 0xE2, 0xF6))?,
                tag: text_style(Font::Sans, 12.0, 700, white)?,
                dim: text_style(Font::Sans, 13.0, 400, Color::rgb(0xA4, 0xAC, 0xC8))?,
            },
            three: Three::new(),
            client: Client::new(),
            link: Link::Out { again: 0 },
            denied: false,
            origin: origin(),
            name: a_name(),
            code: String::new(),
            trouble: None,
            pointer: None,
            more: Button::secondary(ID_MORE),
            fewer: Button::secondary(ID_FEWER),
            last_frame: 0,
            placed: false,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        let now = now_ms();
        // The models first, one a frame.
        let built = self.three.build()?;
        // `dt_ms` is time that passed only when the last frame asked for
        // this one; after a rest the figures do not leap.
        let dt = if now - self.last_frame > 250 {
            0
        } else {
            dt_ms
        };
        self.last_frame = now;

        if built {
            if let Link::Out { again } = self.link {
                if now >= again {
                    self.join(now);
                }
            }
            self.client.set_move(Self::keys(), now);
            self.aim(now);
            self.client.step(dt, now);
            self.ask(now);
        }

        let picture = self.picture(now);
        let (to, away) = self.attention(&picture);
        // The eye goes straight to the room's first answer, and follows
        // from there.
        let at_once = !(self.client.live && self.placed);
        self.placed = self.client.live;
        self.three.follow(to, away, dt, at_once);
        let l = self.layout();
        self.three.draw(f, &picture, l.window.w, l.window.h)?;
        let eye = self.three.eye(l.window.w, l.window.h);
        // The page moves by itself as long as it is shown: the room goes
        // on whether a key is down or not.
        request_frame();
        f.group(Role::Main, l.window, "", |f| {
            f.sem.node(
                Role::Image,
                l.window,
                "Arena: ett spel för två till tio i ett rum på servern, sett snett uppifrån. Figurerna springer mellan väggar och skjuter på varandra medan en ring krymper; den som står kvar sist vinner rundan.",
            )?;
            self.hud(f, &l, &eye, now)
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let l = self.layout();
        let t = self.theme;
        match event {
            Event::FetchDone {
                request, status, ..
            } => {
                self.answered(request, status, now_ms());
                return true;
            }
            Event::Visibility { visible } => {
                if !visible {
                    self.part(now_ms());
                }
                return visible;
            }
            // The user has let the page reach its server: it asks for a
            // room now and not when the next try was due.
            Event::Capability {
                cap: Capability::Net,
                granted: true,
            } => {
                if let Link::Out { again } = &mut self.link {
                    *again = (*again).min(now_ms());
                }
                return true;
            }
            Event::PointerMove { x, y, .. } => self.pointer = Some((x, y)),
            Event::PointerLeave => {
                self.pointer = None;
                self.client.set_trigger(false);
            }
            Event::Budget { .. } => return false,
            _ => {}
        }
        let mut ui = Input::new(event);
        if let Event::Focus { .. } = event {
            self.more.event(&mut ui, l.more, &t);
            self.fewer.event(&mut ui, l.fewer, &t);
            return true;
        }
        if self.more.event(&mut ui, l.more, &t) == Response::Activated {
            self.client.bots(1);
        }
        if self.fewer.event(&mut ui, l.fewer, &t) == Response::Activated {
            self.client.bots(-1);
        }
        match ui.unhandled() {
            Some(Event::KeyDown { code, repeat, .. }) if !repeat => match code {
                KEY_B => self.client.bots(1),
                KEY_N => self.client.bots(-1),
                _ => {}
            },
            Some(Event::PointerDown { x, y, button, .. }) if button == button::PRIMARY => {
                self.pointer = Some((x, y));
                if y > 40.0 {
                    self.aim(now_ms());
                    self.client.set_trigger(true);
                }
            }
            Some(Event::PointerUp { button, .. }) if button == button::PRIMARY => {
                self.client.set_trigger(false);
            }
            _ => {}
        }
        true
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }

    fn suspend(&mut self) -> i32 {
        self.client.set_trigger(false);
        0
    }
}

vy_sdk::export!(Page);
