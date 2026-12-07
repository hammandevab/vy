//! Arena: two teams of five in a room on a server, seen through each
//! player's own eyes. A round begins with a few seconds to buy; a team
//! that puts out the other wins it, and the first to five rounds wins the
//! match. Three maps take turns.
//!
//! - Click to play: the page asks Vy to lock the mouse (ABI 1.2, SPEC
//!   appendix E), and the mouse turns the view. Escape lets it go.
//! - W, A, S and D move, Shift walks, Space jumps and C ducks; the left
//!   button fires and the right raises a scope. R reloads, 1, 2 and 3
//!   take the long weapon, the pistol and the knife, Q the last one, B
//!   opens the shop, Tab shows the score. Plus and minus make the mouse
//!   quicker and slower.
//! - The grounds have heights: stairs to walk up, crates to jump onto,
//!   low walls to duck behind. A shot in the head counts four times.
//! - The game is heard (ABI 1.3, SPEC appendix F): shots, steps, hits and
//!   the rest are worked out by the page when it begins (`sound.rs`) and
//!   played where they happen, louder the nearer and to the side they
//!   are on. Ctrl+M in Vy silences the tab.
//! - A shot reaches its mark at once. The room tests it against where
//!   everyone was when the player saw them (`arena_rules::LAG`).
//! - The room decides everything (docs/multiplayer/README.md). Its rules
//!   run on the server, in a module of their own beside this page, and
//!   are computed only when a player asks. The page asks with
//!   `fetch_begin` against its own origin, one question at a time: what
//!   its player did, and it gets back where everything was and how it
//!   moves. Between answers it draws from that.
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
mod rig;
mod sound;
mod three;

#[cfg(test)]
mod tests;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::weapons::{self, gear};
use arena_rules::wire::{self, flag};
use arena_rules::{Phase, WIN};
use client::Client;
use three::{team_colour, team_name, Eye, Three, View};
use vy_sdk::api::Request;
use vy_sdk::event::{button, key};
use vy_sdk::prelude::*;
use vy_sdk::{
    fetch_begin, fetch_cancel, fetch_read, key_down, now_ms, pointer_lock, random, Method,
};

const KEY_A: i32 = 0x04;
const KEY_B: i32 = 0x05;
const KEY_C: i32 = 0x06;
const KEY_D: i32 = 0x07;
const KEY_E: i32 = 0x08;
const KEY_F: i32 = 0x09;
const KEY_Q: i32 = 0x14;
const KEY_R: i32 = 0x15;
const KEY_S: i32 = 0x16;
const KEY_W: i32 = 0x1A;
const KEY_1: i32 = 0x1E;
const KEY_RIGHT: i32 = 0x4F;
const KEY_LEFT: i32 = 0x50;
const KEY_DOWN: i32 = 0x51;
const KEY_UP: i32 = 0x52;
const KEY_SHIFT: i32 = 0xE1;

const PANEL: Color = Color::rgba(0x0E, 0x12, 0x1C, 0xC8);
const SHADE: Color = Color::rgba(0x06, 0x08, 0x0E, 0x88);
const CROSS: Color = Color::rgba(0x7C, 0xFF, 0x9A, 0xF0);
const CROSS_EDGE: Color = Color::rgba(0x00, 0x00, 0x00, 0x90);

/// The rooms of this page, under its own origin.
const ROOMS: &str = "/_vy/room/arena/";
/// After this long without an answer the page says the server is quiet.
const QUIET_MS: i64 = 2_500;
/// After this long without an answer the room has let the player go.
const LOST_MS: i64 = 12_000;
/// While nothing is pressing, a question every so often.
const IDLE_ASK_MS: i64 = 100;
/// Never two questions closer than this.
const LEAST_ASK_MS: i64 = 14;

/// Turning per step of the mouse, in 65 536ths of a turn: where it
/// begins, and how far plus and minus take it.
const SENSE: f64 = 4.5;
const SENSE_LEAST: f64 = 0.8;
const SENSE_MOST: f64 = 40.0;
/// With the scope up the same hand turns the view this much of that.
const SENSE_SCOPED: f64 = 0.3;

/// The length of the origin block, marker included.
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
    format!(
        "{} {}",
        ANIMALS[dice[0] as usize % ANIMALS.len()],
        u32::from(dice[1]) % 90 + 10
    )
}

/// What the shop sells, in the order of its keys.
const SHOP: [(u8, &str); 7] = [
    (weapons::HEAVY_PISTOL, "Tung pistol"),
    (weapons::SMG, "K-pist"),
    (weapons::SHOTGUN, "Hagelgevär"),
    (weapons::RIFLE, "Karbin"),
    (weapons::SNIPER, "Prickskyttegevär"),
    (gear::VEST, "Väst"),
    (gear::VEST_HELMET, "Väst och hjälm"),
];

fn price(item: u8) -> u16 {
    match item {
        gear::VEST => gear::VEST_PRICE,
        gear::VEST_HELMET => gear::VEST_HELMET_PRICE,
        w => weapons::get(w).price,
    }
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
    huge: StyleId,
    big: StyleId,
    mid: StyleId,
    read: StyleId,
    small: StyleId,
    dim: StyleId,
    money: StyleId,
    team: [StyleId; 2],
    team_big: [StyleId; 2],
}

pub struct Page {
    window: Window,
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
    /// The mouse is locked for the page; it has asked for it; it could
    /// not have it.
    locked: bool,
    asked_lock: bool,
    no_lock: bool,
    /// The shop is open.
    shop: bool,
    /// Turning per step of the mouse, in 65 536ths of a turn, and when
    /// the player last changed it.
    sense: f64,
    sense_at: i64,
    /// Space went down since the last frame: a jump.
    jump: bool,
    /// The weapon in hand before the last change, for Q.
    last_hand: u8,
    last_frame: i64,
    /// When the weapon in hand was taken.
    taken_at: i64,
    held_slot: u8,
    /// The sounds the page has made, by `sound::cue`, how many it has
    /// tried to make, and how many plays it has asked for.
    sounds: [Option<vy_sdk::snd::SoundId>; sound::cue::COUNT],
    sounds_made: usize,
    played: u32,
}

/// A pause longer than this is not walked through by the weapon's bob.
const REST_MS: i64 = 250;

impl Page {
    fn join(&mut self, now: i64) {
        let mut body = Vec::with_capacity(1 + self.name.len());
        // No code: any open room.
        body.push(0);
        body.extend_from_slice(self.name.as_bytes());
        let url = format!("{}{ROOMS}join", self.origin);
        self.link = match fetch_begin(Method::Post, &url, &body) {
            Ok(request) => {
                self.denied = false;
                Link::Joining { request }
            }
            Err(e) => {
                let _ = log(Level::Warn, &format!("arena: join refused: {}", e.name()));
                self.trouble = Some("Sidan får inte nå sin server.");
                self.denied = e == VyError::Denied;
                Link::Out { again: now + 5_000 }
            }
        };
    }

    /// The page is hidden and draws no more, so it asks no more: its
    /// room is told that the figure stands still. The tab sends its
    /// requests in the order they were made, so this one is heard after
    /// the question that may be on its way.
    fn part(&mut self, now: i64) {
        self.client.trigger(false);
        self.client.keys(now, (0, 0), false, false, false);
        let Link::In { ticket, .. } = &self.link else {
            return;
        };
        let mut body = [0u8; 16 + wire::MAX_ASK];
        body[..16].copy_from_slice(ticket);
        let n = self.client.ask(now, &mut body[16..]);
        let url = format!("{}{ROOMS}sync", self.origin);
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
        if now - *asked < LEAST_ASK_MS {
            return;
        }
        let busy = self.client.live
            && matches!(self.client.world.phase, Phase::Play | Phase::Freeze)
            || self.client.pressing(now);
        if !busy && now - *asked < IDLE_ASK_MS {
            return;
        }
        let mut body = [0u8; 16 + wire::MAX_ASK];
        body[..16].copy_from_slice(ticket);
        let n = self.client.ask(now, &mut body[16..]);
        let url = format!("{}{ROOMS}sync", self.origin);
        *asked = now;
        if let Ok(request) = fetch_begin(Method::Post, &url, &body[..16 + n]) {
            *flying = Some((request, now));
        }
    }

    /// An answer to a request of the page's came.
    fn answered(&mut self, request: i32, status: i32, now: i64) {
        // Whatever came of it, the request is read to its end or let go:
        // one that is left open counts against the 64 a page may have
        // (SPEC-5.2.7).
        let mut body = Vec::new();
        let mut chunk = [0u8; 2048];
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
                    }
                } else if status == 410 {
                    // The room does not know the player any more.
                    self.client.forget();
                    self.link = Link::Out { again: now };
                }
            }
            _ => {}
        }
    }

    /// Make the next sound and hand it to the client. One that could not
    /// be made is not played; the game goes on without it.
    fn make_sound(&mut self) {
        let k = self.sounds_made;
        let pcm = sound::make(k);
        self.sounds[k] = vy_sdk::snd::sample(&pcm, sound::RATE).ok();
        self.sounds_made += 1;
    }

    /// Play what there is to hear, from where the player's eye is. Before
    /// the player has clicked in the page nothing is played (SPEC-F.2.5),
    /// and what was to be heard then is not kept for later.
    fn play_cues(&mut self, eye: &Eye) {
        let ear = sound::Ear {
            at: eye.at,
            yaw: eye.yaw,
        };
        for cue in core::mem::take(&mut self.client.cues) {
            let Some(id) = self.sounds.get(cue.kind).copied().flatten() else {
                continue;
            };
            let Some((left, right)) = ear.hear(cue.kind, cue.at, cue.gain) else {
                continue;
            };
            // A little higher or lower each time: a salvo is not one
            // sound over and over.
            self.played = self.played.wrapping_add(1);
            let pitch = 960 + (self.played.wrapping_mul(2_654_435_761) >> 24) as i32 % 80;
            let _ = vy_sdk::snd::play_thousandths(id, left, right, pitch);
        }
    }

    /// What the keys ask for: forward and right, walk, duck.
    fn keys() -> ((i32, i32), bool, bool) {
        let forward = i32::from(key_down(KEY_W)) - i32::from(key_down(KEY_S));
        let right = i32::from(key_down(KEY_D)) - i32::from(key_down(KEY_A));
        ((forward, right), key_down(KEY_SHIFT), key_down(KEY_C))
    }

    /// Make the mouse quicker or slower by a step.
    fn sense_step(&mut self, up: bool, now: i64) {
        let k = if up { 1.15 } else { 1.0 / 1.15 };
        self.sense = (self.sense * k).clamp(SENSE_LEAST, SENSE_MOST);
        self.sense_at = now;
    }

    /// The buttons that make the mouse slower and quicker, in the panel
    /// shown while the mouse is free.
    fn sense_buttons(&self) -> [Rect; 2] {
        let (ww, wh) = (self.window.width, self.window.height);
        let y = wh * 0.6 + 122.0;
        [
            Rect::new(ww / 2.0 + 60.0, y, 34.0, 28.0),
            Rect::new(ww / 2.0 + 100.0, y, 34.0, 28.0),
        ]
    }

    /// The eye: the player's own, or over the floor while out.
    fn eye(&self, now: i64) -> Eye {
        let (w, h) = (self.window.width, self.window.height);
        let c = &self.client;
        let room = c.room_now(now);
        let at = c.my_drawn(room);
        let me = usize::from(c.you).min(arena_rules::SLOTS - 1);
        let tau = core::f32::consts::TAU;
        let yaw = (c.yaw as f32 + c.punch.0) / 65_536.0 * tau;
        let pitch = (c.pitch as f32 + c.punch.1 * 0.5) / 65_536.0 * tau;
        let alive = c.alive();
        // The eye goes with the steps on the ground, and dips as the
        // figure comes down from a jump.
        let pace = &c.pace[me];
        let run = (pace.speed() / 4.6).min(1.0);
        let bob = libm::sinf(2.0 * pace.stride) * 0.022 * run * (1.0 - pace.air);
        let dip = 0.1 * libm::expf(-((now - c.down_at[me]).clamp(0, 10_000) as f32) / 110.0);
        // The way up and down a screen holds: 74 degrees, a quarter of
        // that with the scope up.
        let mut focal = h / 2.0 / 0.7536;
        if c.scoped && c.weapon() == weapons::SNIPER {
            focal *= 4.0;
        }
        Eye {
            at: [
                at[0],
                at[1]
                    + if alive {
                        c.eye_height(me) + bob - dip
                    } else {
                        2.6
                    },
                at[2],
            ],
            yaw,
            pitch: if alive { pitch } else { pitch - 0.35 },
            focal,
            centre: [w / 2.0, h / 2.0],
        }
    }

    // ---- the screen -----------------------------------------------------------

    fn hud(&self, f: &mut Frame, now: i64, eye: &Eye) -> Result<(), VyError> {
        let (ww, wh) = (self.window.width, self.window.height);
        let c = &self.client;
        if !c.live {
            let text = match (&self.link, self.trouble) {
                (Link::Out { .. }, Some(t)) => t,
                (Link::In { heard, .. }, _) if now - *heard > QUIET_MS => "Servern svarar inte …",
                _ => "Ansluter …",
            };
            f.rect(Rect::new(0.0, 0.0, ww, wh), 0.0, SHADE)?;
            f.text_centred(
                Rect::new(0.0, wh / 2.0 - 60.0, ww, 40.0),
                self.s.huge,
                "Arena",
            )?;
            f.text_centred(Rect::new(0.0, wh / 2.0, ww, 24.0), self.s.read, text)?;
            if self.denied {
                self.say_denied(f, ww, wh)?;
            }
            return Ok(());
        }
        let w = &c.world;
        let room = c.room_now(now);
        let me = c.me().copied();
        let alive = c.alive();

        // The crosshair, opening with the spread; the scope's view.
        let sniping = c.scoped && c.weapon() == weapons::SNIPER;
        if alive && !self.shop {
            if sniping {
                self.scope(f, ww, wh)?;
            } else {
                let spread = c.spread(room) / 65_536.0 * core::f32::consts::TAU * eye.focal;
                let gap = 4.0 + spread.min(120.0);
                let (cx, cy) = (ww / 2.0, wh / 2.0);
                for (dx, dy, bw, bh) in [
                    (gap, -1.0, 9.0, 2.0),
                    (-gap - 9.0, -1.0, 9.0, 2.0),
                    (-1.0, gap, 2.0, 9.0),
                    (-1.0, -gap - 9.0, 2.0, 9.0),
                ] {
                    f.rect(
                        Rect::new(cx + dx - 1.0, cy + dy - 1.0, bw + 2.0, bh + 2.0),
                        1.0,
                        CROSS_EDGE,
                    )?;
                    f.rect(Rect::new(cx + dx, cy + dy, bw, bh), 0.0, CROSS)?;
                }
            }
            // A hit: a mark about the crosshair, red for the head.
            if now - c.hit_at < 160 {
                let col = if c.hit_head {
                    Color::rgb(0xFF, 0x50, 0x40)
                } else {
                    Color::rgb(0xFF, 0xFF, 0xFF)
                };
                let (cx, cy) = (ww / 2.0, wh / 2.0);
                let mut p = Path::new();
                for (sx, sy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                    p.move_to(cx + 7.0 * sx, cy + 7.0 * sy)
                        .line_to(cx + 14.0 * sx, cy + 14.0 * sy);
                }
                f.path(&p, col, 2.0)?;
            }
        }
        // Being hit: red at the edge the shot came from.
        if now - c.hurt_at < 600 && alive {
            let rel = c.hurt_from.wrapping_sub(c.yaw as u16) as i16;
            let a = f32::from(rel) / 32_768.0 * core::f32::consts::PI;
            let fade = 1.0 - (now - c.hurt_at) as f32 / 600.0;
            let red = Color::rgba(0xE0, 0x20, 0x18, (fade * 150.0) as u8);
            let (cx, cy) = (
                ww / 2.0 + libm::sinf(a) * 130.0,
                wh / 2.0 - libm::cosf(a) * 130.0,
            );
            f.rect(Rect::new(cx - 22.0, cy - 22.0, 44.0, 44.0), 22.0, red)?;
        }

        // Money, top left; the shop's hint under it.
        if let Some(fig) = me {
            f.text(18.0, 14.0, 0.0, self.s.money, &format!("$ {}", fig.money))?;
            if c.may_buy() && !self.shop {
                f.text(18.0, 44.0, 0.0, self.s.dim, "B: köp")?;
            }
        }
        // Rounds and time, top middle.
        self.scores(f, ww, room)?;
        // The feed, top right.
        let mut y = 14.0;
        for line in &c.feed {
            let by = team_style(&self.s, line.by_team);
            let out = team_style(&self.s, line.out_team);
            let weapon = format!(
                "  [{}{}]  ",
                three::weapon_name(line.weapon),
                if line.head { ", huvud" } else { "" }
            );
            let wb = text_measure(by, 0.0, &line.by)?.w;
            let ww2 = text_measure(self.s.small, 0.0, &weapon)?.w;
            let wo = text_measure(out, 0.0, &line.out)?.w;
            let total = wb + ww2 + wo + 16.0;
            let x = ww - total - 14.0;
            f.rect(Rect::new(x, y - 3.0, total, 24.0), 5.0, PANEL)?;
            let mut x = x + 8.0;
            x += f.text(x, y, 0.0, by, &line.by)?.w;
            x += f.text(x, y, 0.0, self.s.small, &weapon)?.w;
            f.text(x, y, 0.0, out, &line.out)?;
            y += 28.0;
        }

        // Strength and armour, bottom left; the weapon, bottom right.
        if let (Some(fig), true) = (me, alive) {
            let y = wh - 58.0;
            f.rect(Rect::new(14.0, y - 8.0, 250.0, 52.0), 8.0, PANEL)?;
            f.text(28.0, y, 0.0, self.s.big, &format!("+ {}", fig.hp))?;
            let helmet = fig.has(flag::HELMET);
            let armour = if helmet {
                format!("◆ {}", fig.armour)
            } else {
                format!("◇ {}", fig.armour)
            };
            f.text(140.0, y, 0.0, self.s.big, &armour)?;
            let wid = c.weapon();
            let (mag, spare) = c.rounds();
            let wpn = weapons::get(wid);
            let x = ww - 270.0;
            f.rect(Rect::new(x, y - 8.0, 256.0, 52.0), 8.0, PANEL)?;
            if wpn.magazine > 0 {
                let reloading = room < c.reload_until;
                let text = if reloading {
                    String::from("laddar …")
                } else {
                    format!("{mag} / {spare}")
                };
                f.text(x + 14.0, y, 0.0, self.s.big, &text)?;
            }
            f.text(x + 150.0, y + 10.0, 100.0, self.s.small, wpn.name)?;
        }

        // A line in the middle: the round's start, its end, being out.
        let mut lines: Vec<String> = Vec::new();
        if w.phase == Phase::Freeze {
            let left = ((w.phase_end - room).max(0) + 999) / 1000;
            lines.push(format!("Rundan börjar om {left}"));
        }
        if let Some((text, _)) = &c.message {
            lines.push(text.clone());
        } else if me.is_some_and(|f| !f.alive()) && w.phase == Phase::Play {
            lines.push(String::from("Du är ute tills nästa runda"));
        }
        if now - self.sense_at < 1_500 {
            lines.push(format!("Musens känslighet {}", sense_text(self.sense)));
        }
        for (k, line) in lines.iter().enumerate() {
            let r = Rect::new(0.0, wh * 0.26 + k as f32 * 40.0, ww, 36.0);
            let size = text_measure(self.s.mid, 0.0, line)?;
            f.rect(
                Rect::new((ww - size.w) / 2.0 - 16.0, r.y, size.w + 32.0, 36.0),
                8.0,
                PANEL,
            )?;
            f.text_centred(r, self.s.mid, line)?;
        }

        // The score table while Tab is held, at the end of a round, and
        // while out.
        let table = (self.locked && key_down(key::TAB))
            || matches!(w.phase, Phase::RoundEnd | Phase::MatchEnd)
            || (!alive && w.phase == Phase::Play);
        if self.shop {
            self.shop_panel(f, ww, wh)?;
        } else if table {
            self.table(f, ww, wh)?;
        }

        // Not locked: how to begin.
        if !self.locked && !self.shop {
            let lines: [&str; 4] = if self.no_lock {
                [
                    "Musen kan inte låsas här:",
                    "piltangenterna vrider, F skjuter.",
                    "W A S D går, mellanslag hoppar, C duckar, R laddar, B köper.",
                    "",
                ]
            } else {
                [
                    "Klicka för att spela",
                    "Musen vrider, vänster knapp skjuter, höger siktar.",
                    "W A S D går, mellanslag hoppar, C duckar, Skift smyger.",
                    "R laddar, B köper, Tab visar ställningen. Escape släpper musen.",
                ]
            };
            let pw = (ww - 40.0).min(620.0);
            let panel = Rect::new((ww - pw) / 2.0, wh * 0.6, pw, 160.0);
            f.rect(panel, 12.0, PANEL)?;
            f.text_centred(
                Rect::new(panel.x, panel.y + 12.0, pw, 30.0),
                self.s.mid,
                lines[0],
            )?;
            for (k, line) in lines[1..].iter().enumerate() {
                f.text_centred(
                    Rect::new(panel.x, panel.y + 48.0 + k as f32 * 21.0, pw, 20.0),
                    self.s.small,
                    line,
                )?;
            }
            // How quick the mouse is, and buttons to change it.
            let [less, more] = self.sense_buttons();
            f.text(
                ww / 2.0 - 134.0,
                less.y + 5.0,
                0.0,
                self.s.small,
                &format!("Musens känslighet  {}", sense_text(self.sense)),
            )?;
            for (r, sign) in [(less, "−"), (more, "+")] {
                f.rect(r, 6.0, Color::rgba(0x2A, 0x36, 0x50, 0xE0))?;
                f.text_centred(Rect::new(r.x, r.y + 2.0, r.w, 24.0), self.s.mid, sign)?;
            }
        }
        Ok(())
    }

    /// The view through the scope: black around a round window, and
    /// thin lines across.
    fn scope(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        let r = wh * 0.46;
        let (cx, cy) = (ww / 2.0, wh / 2.0);
        let black = Color::rgb(0, 0, 0);
        f.rect(Rect::new(0.0, 0.0, cx - r, wh), 0.0, black)?;
        f.rect(Rect::new(cx + r, 0.0, ww - cx - r, wh), 0.0, black)?;
        // The corners of the square around the round window.
        let mut p = Path::new();
        let k = 0.5523 * r;
        p.move_to(cx - r, cy - r)
            .line_to(cx, cy - r)
            .quad_to(cx - k, cy - r, cx - r * 0.71, cy - r * 0.71)
            .quad_to(cx - r, cy - k, cx - r, cy)
            .close();
        p.move_to(cx + r, cy - r)
            .line_to(cx + r, cy)
            .quad_to(cx + r, cy - k, cx + r * 0.71, cy - r * 0.71)
            .quad_to(cx + k, cy - r, cx, cy - r)
            .close();
        p.move_to(cx + r, cy + r)
            .line_to(cx, cy + r)
            .quad_to(cx + k, cy + r, cx + r * 0.71, cy + r * 0.71)
            .quad_to(cx + r, cy + k, cx + r, cy)
            .close();
        p.move_to(cx - r, cy + r)
            .line_to(cx - r, cy)
            .quad_to(cx - r, cy + k, cx - r * 0.71, cy + r * 0.71)
            .quad_to(cx - k, cy + r, cx, cy + r)
            .close();
        f.path(&p, black, 0.0)?;
        f.rect(Rect::new(cx - r, cy - 0.5, 2.0 * r, 1.0), 0.0, black)?;
        f.rect(Rect::new(cx - 0.5, cy - r, 1.0, 2.0 * r), 0.0, black)?;
        Ok(())
    }

    fn scores(&self, f: &mut Frame, ww: f32, room: i64) -> Result<(), VyError> {
        let w = &self.client.world;
        let left = match w.phase {
            Phase::Play | Phase::Freeze => (w.phase_end - room).max(0),
            _ => 0,
        };
        let secs = (left + 999) / 1000;
        let time = format!("{}:{:02}", secs / 60, secs % 60);
        let standing = |team: u8| {
            w.fig
                .iter()
                .filter(|f| f.present && f.alive() && f.team() == team)
                .count()
        };
        let pw = 300.0;
        let x = (ww - pw) / 2.0;
        f.rect(Rect::new(x, 8.0, pw, 50.0), 10.0, PANEL)?;
        f.text_centred(
            Rect::new(x, 10.0, 100.0, 30.0),
            self.s.team_big[0],
            &format!("{}", w.score[0]),
        )?;
        f.text_centred(Rect::new(x + 100.0, 10.0, 100.0, 30.0), self.s.mid, &time)?;
        f.text_centred(
            Rect::new(x + 200.0, 10.0, 100.0, 30.0),
            self.s.team_big[1],
            &format!("{}", w.score[1]),
        )?;
        f.text_centred(
            Rect::new(x, 38.0, 100.0, 16.0),
            self.s.dim,
            &format!("{} kvar", standing(0)),
        )?;
        f.text_centred(
            Rect::new(x + 100.0, 38.0, 100.0, 16.0),
            self.s.dim,
            three::map_name(&self.client),
        )?;
        f.text_centred(
            Rect::new(x + 200.0, 38.0, 100.0, 16.0),
            self.s.dim,
            &format!("{} kvar", standing(1)),
        )?;
        Ok(())
    }

    fn table(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let pw = (ww - 40.0).min(700.0);
        let rows = 5.0;
        let ph = 120.0 + 2.0 * rows * 24.0;
        let panel = Rect::new((ww - pw) / 2.0, (wh - ph) / 2.0, pw, ph);
        f.rect(panel, 12.0, PANEL)?;
        f.text_centred(
            Rect::new(panel.x, panel.y + 10.0, pw, 28.0),
            self.s.mid,
            &format!(
                "{} – först till {WIN} rundor, runda {}",
                three::map_name(c),
                w.round
            ),
        )?;
        let mut y = panel.y + 48.0;
        let my_team = c.me().map(|f| f.team());
        for team in 0..2u8 {
            f.text(
                panel.x + 20.0,
                y,
                0.0,
                self.s.team[usize::from(team)],
                &format!("{}  {}", team_name(team), w.score[usize::from(team)]),
            )?;
            f.text(panel.x + pw - 262.0, y, 0.0, self.s.dim, "slog ut")?;
            f.text(panel.x + pw - 196.0, y, 0.0, self.s.dim, "ute")?;
            if my_team == Some(team) {
                f.text(panel.x + pw - 130.0, y, 0.0, self.s.dim, "pengar")?;
            }
            y += 24.0;
            let mut figs: Vec<(usize, &wire::FigureView)> = w
                .fig
                .iter()
                .enumerate()
                .filter(|(_, f)| f.present && f.team() == team)
                .collect();
            figs.sort_by_key(|(_, f)| core::cmp::Reverse(f.kills));
            for (i, fig) in figs {
                let style = if i == usize::from(c.you) {
                    self.s.read
                } else if fig.alive() {
                    self.s.small
                } else {
                    self.s.dim
                };
                let name = if three::is_bot(c, i) {
                    format!("{} (bot)", fig.name())
                } else {
                    String::from(fig.name())
                };
                f.text(panel.x + 34.0, y, pw - 300.0, style, &name)?;
                f.text(
                    panel.x + pw - 240.0,
                    y,
                    0.0,
                    style,
                    &format!("{}", fig.kills),
                )?;
                f.text(
                    panel.x + pw - 190.0,
                    y,
                    0.0,
                    style,
                    &format!("{}", fig.deaths),
                )?;
                if my_team == Some(team) {
                    f.text(
                        panel.x + pw - 130.0,
                        y,
                        0.0,
                        style,
                        &format!("$ {}", fig.money),
                    )?;
                }
                y += 22.0;
            }
            y += 14.0;
        }
        Ok(())
    }

    fn shop_panel(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        let c = &self.client;
        let money = c.me().map_or(0, |f| f.money);
        let pw = (ww - 40.0).min(460.0);
        let ph = 96.0 + SHOP.len() as f32 * 34.0;
        let panel = Rect::new((ww - pw) / 2.0, shop_top(wh, ph), pw, ph);
        f.rect(panel, 12.0, PANEL)?;
        let title = if c.may_buy() {
            format!("Köp – du har $ {money}")
        } else {
            String::from("Köptiden är slut")
        };
        f.text_centred(
            Rect::new(panel.x, panel.y + 12.0, pw, 28.0),
            self.s.mid,
            &title,
        )?;
        for (k, (item, name)) in SHOP.iter().enumerate() {
            let r = self.shop_row(k);
            let cost = price(*item);
            let can = c.may_buy() && money >= cost;
            f.rect(
                r,
                6.0,
                if can {
                    Color::rgba(0x2A, 0x36, 0x50, 0xE0)
                } else {
                    Color::rgba(0x1A, 0x1E, 0x28, 0xC0)
                },
            )?;
            let style = if can { self.s.read } else { self.s.dim };
            f.text(
                r.x + 12.0,
                r.y + 6.0,
                0.0,
                style,
                &format!("{}  {name}", k + 1),
            )?;
            let p = format!("$ {cost}");
            let pw2 = text_measure(style, 0.0, &p)?.w;
            f.text(r.x + r.w - pw2 - 12.0, r.y + 6.0, 0.0, style, &p)?;
        }
        f.text_centred(
            Rect::new(panel.x, panel.y + ph - 34.0, pw, 20.0),
            self.s.dim,
            "Siffran eller ett klick köper. B stänger.",
        )?;
        Ok(())
    }

    fn shop_row(&self, k: usize) -> Rect {
        let (ww, wh) = (self.window.width, self.window.height);
        let pw = (ww - 40.0).min(460.0);
        let ph = 96.0 + SHOP.len() as f32 * 34.0;
        let x = (ww - pw) / 2.0;
        let y = shop_top(wh, ph) + 50.0 + k as f32 * 34.0;
        Rect::new(x + 16.0, y, pw - 32.0, 30.0)
    }

    /// A page that may not use the net cannot be played, and a visitor
    /// is told what to do in words that need no manual. Mostly the
    /// address has not confirmed its key in DNS: Vy then asks whether the
    /// page may reach its own server (SPEC-7.4.7).
    fn say_denied(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        const LINES: [&str; 4] = [
            "Vy frågar om det när utgivaren inte är bekräftad.",
            "Svarade du nej, ändrar du det i adressfältet.",
            "Frågar Vy inte alls behövs en nyare Vy, eller",
            "en egen server: docs/EXEMPEL.md.",
        ];
        let w = (ww - 24.0).min(440.0);
        let h = 148.0;
        let panel = Rect::new((ww - w) / 2.0, wh / 2.0 + 40.0, w, h);
        f.rect(panel, 12.0, PANEL)?;
        f.sem.node(
            Role::Text,
            panel,
            "Arena behöver nå sin server. Vy frågar om det när utgivaren inte är bekräftad. Svarade du nej, ändrar du det i adressfältet. Frågar Vy inte alls behövs en nyare Vy, eller en egen server: docs/EXEMPEL.md.",
        )?;
        f.text_centred(
            Rect::new(panel.x, panel.y + 14.0, w, 28.0),
            self.s.mid,
            "Arena behöver nå sin server",
        )?;
        for (i, line) in LINES.iter().enumerate() {
            let y = panel.y + 50.0 + i as f32 * 20.0 + if i >= 2 { 8.0 } else { 0.0 };
            f.text_centred(Rect::new(panel.x, y, w, 20.0), self.s.small, line)?;
        }
        Ok(())
    }

    fn lock(&mut self, on: bool) {
        if on {
            if !self.locked && !self.asked_lock && pointer_lock(true).is_ok() {
                self.asked_lock = true;
            }
        } else if self.locked || self.asked_lock {
            let _ = pointer_lock(false);
        }
    }

    fn open_shop(&mut self, open: bool) {
        self.shop = open;
        if open {
            self.client.trigger(false);
            self.lock(false);
        }
    }

    fn take(&mut self, now: i64, slot: u8) {
        let before = self.client.hand;
        self.client.take(now, slot);
        if self.client.hand != before {
            self.last_hand = before;
        }
    }
}

/// The top of the shop: below the line in the middle when there is room.
fn shop_top(wh: f32, ph: f32) -> f32 {
    ((wh - ph) / 2.0)
        .max(wh * 0.26 + 46.0)
        .min((wh - ph - 70.0).max(0.0))
}

/// How quick the mouse is, as a number with one decimal and a comma.
fn sense_text(sense: f64) -> String {
    let tenths = (sense * 10.0 + 0.5) as i64;
    format!("{},{}", tenths / 10, tenths % 10)
}

fn team_style(s: &Styles, team: u8) -> StyleId {
    s.team[usize::from(team.min(1))]
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let white = Color::rgb(0xFF, 0xFF, 0xFF);
        let style = |size: f32, weight: u16, col: Color| text_style(Font::Sans, size, weight, col);
        Ok(Self {
            window,
            s: Styles {
                huge: style(56.0, 800, white)?,
                big: style(28.0, 800, white)?,
                mid: style(20.0, 700, white)?,
                read: style(15.0, 600, Color::rgb(0xEE, 0xF2, 0xFF))?,
                small: style(14.0, 500, Color::rgb(0xD8, 0xDE, 0xF0))?,
                dim: style(13.0, 400, Color::rgb(0x9C, 0xA4, 0xBC))?,
                money: style(24.0, 800, Color::rgb(0x7C, 0xF0, 0x8A))?,
                team: [
                    style(15.0, 700, team_colour(0))?,
                    style(15.0, 700, team_colour(1))?,
                ],
                team_big: [
                    style(28.0, 800, team_colour(0))?,
                    style(28.0, 800, team_colour(1))?,
                ],
            },
            three: Three::new(),
            client: Client::new(),
            link: Link::Out { again: 0 },
            origin: origin(),
            name: a_name(),
            code: String::new(),
            trouble: None,
            denied: false,
            locked: false,
            asked_lock: false,
            no_lock: false,
            shop: false,
            sense: SENSE,
            sense_at: i64::MIN / 2,
            jump: false,
            last_hand: 2,
            last_frame: 0,
            taken_at: 0,
            held_slot: 255,
            sounds: [None; sound::cue::COUNT],
            sounds_made: 0,
            played: 0,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        let now = now_ms();
        let dt = if now - self.last_frame > REST_MS {
            0.0
        } else {
            dt_ms as f32
        };
        self.last_frame = now;
        let map = usize::from(self.client.world.map);
        // The models first, one a frame; the room is asked for once the
        // map the page begins on can be drawn. Then the sounds, one a
        // frame, before the models of the other maps.
        if !self.three.ready(map) || self.sounds_made >= sound::cue::COUNT {
            self.three.build(map)?;
        } else {
            self.make_sound();
        }
        let ready = self.three.ready(map);
        if ready {
            if let Link::Out { again } = self.link {
                if now >= again {
                    self.join(now);
                }
            }
        }
        // The keys, the arrows' turning, the trigger.
        let (go, walking, duck) = Self::keys();
        let jump = core::mem::take(&mut self.jump);
        if !self.shop {
            self.client
                .keys(now, go, walking, duck, jump && self.locked);
            let turn = f64::from(dt) * 4.0;
            let dx = f64::from(i32::from(key_down(KEY_RIGHT)) - i32::from(key_down(KEY_LEFT)));
            let dy = f64::from(i32::from(key_down(KEY_DOWN)) - i32::from(key_down(KEY_UP)));
            if dx != 0.0 || dy != 0.0 {
                self.client.turn(dx * turn * 4.0, dy * turn * 2.0);
            }
            if key_down(KEY_F) && !self.locked {
                self.client.trigger(true);
            }
            self.client.fire(now);
        } else {
            self.client.keys(now, (0, 0), false, false, false);
        }
        // Where everything is this frame, and how it moves.
        self.client.place(now, dt);
        self.client.age(now, dt);
        self.ask(now);

        // The weapon's raising after it was taken.
        let room = self.client.room_now(now);
        if self.client.hand != self.held_slot {
            self.held_slot = self.client.hand;
            self.taken_at = now;
        }
        let draw = weapons::get(self.client.weapon()).draw.max(1);
        let mut raise = ((now - self.taken_at) as f32 / f32::from(draw)).clamp(0.0, 1.0);
        if room < self.client.reload_until {
            raise = 0.3;
        }

        let eye = self.eye(now);
        self.play_cues(&eye);
        if self.client.live && ready {
            let me = usize::from(self.client.you).min(arena_rules::SLOTS - 1);
            let view = View {
                eye,
                now,
                room,
                stride: self.client.pace[me].stride,
                air: self.client.pace[me].air,
                raise,
            };
            self.three.draw(f, &self.client, &view)?;
        } else {
            f.rect(
                Rect::new(0.0, 0.0, self.window.width, self.window.height),
                0.0,
                Color::rgb(0x18, 0x1E, 0x2A),
            )?;
            let total = Three::total() as f32;
            let done = self.three.built as f32 / total;
            let bar = Rect::new(
                self.window.width / 2.0 - 120.0,
                self.window.height * 0.62,
                240.0,
                6.0,
            );
            f.rect(bar, 3.0, Color::rgba(0xFF, 0xFF, 0xFF, 0x30))?;
            f.rect(Rect::new(bar.x, bar.y, bar.w * done, bar.h), 3.0, CROSS)?;
        }
        // The page moves by itself as long as it is shown: the room goes
        // on whether a key is down or not.
        request_frame();
        let window = Rect::new(0.0, 0.0, self.window.width, self.window.height);
        f.group(Role::Main, window, "", |f| {
            f.sem.node(
                Role::Image,
                window,
                "Arena: två lag om fem i ett rum på servern, sett genom spelarens egna ögon. Varje runda börjar med några sekunder att köpa vapen; det lag som slår ut det andra vinner rundan, och först till fem rundor vinner matchen.",
            )?;
            self.hud(f, now, &eye)
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let now = now_ms();
        match event {
            Event::FetchDone {
                request, status, ..
            } => {
                self.answered(request, status, now);
            }
            Event::Visibility { visible } => {
                if !visible {
                    self.part(now);
                }
                // What was to be heard while the page was not shown is
                // not heard when it is shown again: it is old by then.
                self.client.cues.clear();
            }
            // The user has let the page reach its server: it asks for a
            // room now and not when the next try was due.
            Event::Capability {
                cap: Capability::Net,
                granted: true,
            } => {
                if let Link::Out { again } = &mut self.link {
                    *again = (*again).min(now);
                }
            }
            Event::PointerLock { locked, why } => {
                self.asked_lock = false;
                self.locked = locked;
                if !locked {
                    self.client.trigger(false);
                    // Not now (another window had the focus, say) is tried
                    // again at the next click; never in this client is not.
                    self.no_lock = why == vy_sdk::event::lock::UNSUPPORTED;
                }
            }
            Event::PointerDelta { dx, dy, .. } if self.locked => {
                let scoped = self.client.scoped && self.client.weapon() == weapons::SNIPER;
                let sense = self.sense * if scoped { SENSE_SCOPED } else { 1.0 };
                self.client
                    .turn(f64::from(dx) * sense, f64::from(dy) * sense);
            }
            // Plus and minus, wherever the keyboard has them.
            Event::TextInput { text } if !self.shop => match text {
                "+" => self.sense_step(true, now),
                "-" => self.sense_step(false, now),
                _ => {}
            },
            Event::PointerDown { x, y, button, .. } => {
                if self.shop {
                    for (k, (item, _)) in SHOP.iter().enumerate() {
                        if self.shop_row(k).contains(x, y) {
                            self.client.buy(*item);
                        }
                    }
                    return true;
                }
                if !self.locked {
                    let [less, more] = self.sense_buttons();
                    if less.contains(x, y) {
                        self.sense_step(false, now);
                    } else if more.contains(x, y) {
                        self.sense_step(true, now);
                    } else if self.client.live && !self.no_lock {
                        self.lock(true);
                    }
                    return true;
                }
                if button == button::PRIMARY {
                    self.client.trigger(true);
                    self.client.fire(now);
                } else if button == button::SECONDARY {
                    self.client.scope(now);
                }
            }
            Event::PointerUp { button, .. } if button == button::PRIMARY => {
                self.client.trigger(false);
            }
            Event::KeyDown {
                code,
                repeat: false,
                ..
            } => {
                if self.shop && (KEY_1..KEY_1 + SHOP.len() as i32).contains(&code) {
                    self.client.buy(SHOP[(code - KEY_1) as usize].0);
                    return true;
                }
                match code {
                    KEY_R => self.client.reload(now),
                    KEY_B => {
                        let open = !self.shop && self.client.alive();
                        self.open_shop(open);
                    }
                    key::ESCAPE if self.shop => self.open_shop(false),
                    KEY_E => self.client.scope(now),
                    KEY_Q => {
                        let to = self.last_hand;
                        self.take(now, to);
                    }
                    key::SPACE => self.jump = true,
                    k if (KEY_1..KEY_1 + 3).contains(&k) => {
                        // 1 the long weapon, 2 the pistol, 3 the knife.
                        self.take(now, (k - KEY_1) as u8);
                    }
                    _ => {}
                }
            }
            Event::KeyUp { code, .. } if code == KEY_F => {
                self.client.trigger(false);
            }
            Event::Scroll { dy, .. } if self.locked => {
                let order = [0u8, 1, 2];
                let at = order
                    .iter()
                    .position(|s| *s == self.client.hand)
                    .unwrap_or(1);
                let next = if dy > 0.0 { (at + 1) % 3 } else { (at + 2) % 3 };
                self.take(now, order[next]);
            }
            Event::Budget { .. } => return false,
            _ => {}
        }
        true
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }

    fn suspend(&mut self) -> i32 {
        self.client.trigger(false);
        0
    }
}

vy_sdk::export!(Page);
