//! Arena: two teams of five in a room on a server, seen through each
//! player's own eyes. A round begins with a few seconds to buy; a team
//! that puts out the other wins it, and the first to ten rounds wins the
//! match. Each game has a map of its own; in the game of the flag one
//! plays against one (Arena 26).
//!
//! - Click to play: the page asks Vy to lock the mouse (ABI 1.2, SPEC
//!   appendix E), and the mouse turns the view. It stays locked until
//!   Escape lets it go: the shop is worked with the locked mouse too.
//! - What each key and button does is the player's to set in the menu
//!   (`keys.rs`). At first W, A, S and D move, Shift sneaks, Space jumps
//!   and Ctrl ducks; the left button fires and the right raises a scope
//!   or, with the knife, strikes hard. A grenade is held back while the
//!   button is held and thrown the farther the longer it was. R reloads,
//!   1, 2 and 3 take the long weapon, the pistol and the knife, Q the
//!   last one, B opens the shop, Tab shows the score, F looks the weapon
//!   in hand over and G drops it. A weapon on the ground is taken up by
//!   walking over it when its slot is empty, and with E for the one in
//!   that slot. Out of a round, the eye follows the team: the buttons go
//!   to the next, and E takes over a bot followed when the room allows
//!   it. Plus and minus make the mouse quicker and slower.
//! - The shop sells in six groups: a digit picks one and the next buys
//!   from it; a click buys what is under the pointer, of which the shop
//!   shows a picture drawn from the weapon's own pieces (`arms.rs`).
//! - The grounds have heights: stairs to walk up, crates to jump onto,
//!   low walls to duck behind. A shot in the head counts four times.
//! - The game is heard (ABI 1.3, SPEC appendix F): shots, steps, hits,
//!   the hands' work on each weapon and the rest are recorded sound the
//!   page carries and decodes itself (`sound.rs`), played where they
//!   happen, louder the nearer and to the side they are on. A step
//!   sounds of what the foot is on, a shot that ends in something of what
//!   it ends in. Ctrl+M in Vy silences the tab.
//! - There is music: in the menu, before a round, after one and when a
//!   match is over. It is recorded sound that the page carries and
//!   decodes itself, played a part at a time (`music.rs`).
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

mod account;
mod arms;
mod client;
mod hands;
mod icons;
mod keys;
mod lag;
mod math;
mod menu;
mod models;
mod music;
mod props;
mod race_hud;
mod rig;
mod shop;
mod skar;
mod sound;
mod three;

#[cfg(test)]
mod review_0074;
#[cfg(test)]
mod review_0082;
#[cfg(test)]
mod review_0083;
#[cfg(test)]
mod review_0085;
#[cfg(test)]
mod review_0086;
#[cfg(test)]
mod review_0087;
#[cfg(test)]
mod review_0088;
#[cfg(test)]
mod review_0089;
#[cfg(test)]
mod review_0090;
#[cfg(test)]
mod review_0092;
#[cfg(test)]
mod review_0094;
#[cfg(test)]
mod review_0095;
#[cfg(test)]
mod review_0096;
#[cfg(test)]
mod review_0097;
#[cfg(test)]
mod review_0100;
#[cfg(test)]
mod review_0101;
#[cfg(test)]
mod review_0102;
#[cfg(test)]
mod review_0103;
#[cfg(test)]
mod review_0104;
#[cfg(test)]
mod review_0106;
#[cfg(test)]
mod review_0107;
#[cfg(test)]
mod review_0108;
#[cfg(test)]
mod review_0110;
#[cfg(test)]
mod review_0117;
#[cfg(test)]
mod skar_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests14;
#[cfg(test)]
mod tests18;
#[cfg(test)]
mod tests19;
#[cfg(test)]
mod tests20;
#[cfg(test)]
mod tests24;
#[cfg(test)]
mod tests34;
#[cfg(test)]
mod tests35;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::weapons::{self, gear};
use arena_rules::wire::{self, flag};
use arena_rules::{faction, mode, motion, nade, Phase, Setup, ANY_MAP, HOLD, WIN};

/// What the page calls the five factions, and their abilities (Arena 23,
/// `arena_rules::faction`).
pub const FACTIONS: [&str; faction::COUNT as usize] = [
    "Infiltratörerna",
    "Barbarerna",
    "Magikerna",
    "Kemisterna",
    "Cyborgerna",
];
/// How long a mage sees through walls one of the other team who fired
/// (Arena 23).
pub const MAGE_SEES_MS: i64 = 2_000;
pub const ABILITIES: [&str; faction::COUNT as usize] =
    ["Skugga", "Stridsrop", "Eldklot", "Giftmoln", "Skanning"];
use client::Client;
use keys::act;
use menu::{Act, Menu, Shown};
use three::{team_colour, team_name, Air, Eye, Three, View};
use vy_sdk::api::Request;
use vy_sdk::event::key;
use vy_sdk::prelude::*;
use vy_sdk::ui::Input;
use vy_sdk::{
    fetch_begin, fetch_cancel, fetch_read, key_down, now_ms, pointer_lock, random, Method,
};

/// The digit keys, 1 to 9 and 0: in the shop they pick a group and buy
/// from it, whatever they do otherwise; and the arrows, which turn the
/// view.
const KEY_1: i32 = 0x1E;
const KEY_0: i32 = 0x27;
const KEY_RIGHT: i32 = 0x4F;
/// The keys the game begins with, by name, for the tests.
#[cfg(test)]
mod first_keys {
    pub const KEY_A: i32 = 0x04;
    pub const KEY_B: i32 = 0x05;
    pub const KEY_D: i32 = 0x07;
    pub const KEY_R: i32 = 0x15;
    pub const KEY_S: i32 = 0x16;
    pub const KEY_W: i32 = 0x1A;
    pub const KEY_4: i32 = 0x21;
    pub const KEY_CTRL: [i32; 2] = [0xE0, 0xE4];
    pub const KEY_SHIFT: [i32; 2] = [0xE1, 0xE5];
}
#[cfg(test)]
use first_keys::*;
const KEY_LEFT: i32 = 0x50;
const KEY_DOWN: i32 = 0x51;
const KEY_UP: i32 = 0x52;

const PANEL: Color = Color::rgba(0x0E, 0x12, 0x1C, 0xC8);
/// The flag's cloth, on the small map and in the world (Arena 26): a
/// yellow neither team wears.
pub(crate) const FLAG_COLOUR: Color = Color::rgb(0xF2, 0xC2, 0x1E);
/// How long the screen shows a hit, and the health at which its edges
/// glow until the player is healed or out.
const HURT_MS: i64 = 650;
/// Two presses of forward within this many ms are a sprint (Arena 20).
const DOUBLE_TAP_MS: i64 = 300;
const LOW_HP: u8 = 25;
/// The ground of what is big on the screen (the score table, the shop):
/// opaque, and drawn with square corners. A surface that is neither goes
/// through the client's raster pipeline at sixteen times the cost a
/// pixel (granskning 0052, fynd 1 och U3).
const PLATE: Color = Color::rgb(0x12, 0x16, 0x22);
/// The card the shop's picture and words are on.
const PREVIEW_CARD: [u8; 3] = [0x1A, 0x1F, 0x2C];

/// `outer` filled with `c` but for `hole`, if there is one, in up to four
/// rectangles: above it, below it, and beside it on either hand.
fn around(f: &mut Frame, outer: Rect, hole: Option<Rect>, c: Color) -> Result<(), VyError> {
    let Some(h) = hole else {
        return f.rect(outer, 0.0, c);
    };
    let (x0, y0) = (h.x.max(outer.x), h.y.max(outer.y));
    let (x1, y1) = (h.right().min(outer.right()), h.bottom().min(outer.bottom()));
    if x0 >= x1 || y0 >= y1 {
        return f.rect(outer, 0.0, c);
    }
    let parts = [
        Rect::new(outer.x, outer.y, outer.w, y0 - outer.y),
        Rect::new(outer.x, y1, outer.w, outer.bottom() - y1),
        Rect::new(outer.x, y0, x0 - outer.x, y1 - y0),
        Rect::new(x1, y0, outer.right() - x1, y1 - y0),
    ];
    for p in parts {
        if p.w > 0.0 && p.h > 0.0 {
            f.rect(p, 0.0, c)?;
        }
    }
    Ok(())
}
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

/// The names of the grenades, by kind, and of the room's public rooms,
/// by game.
const PUBLIC: [&str; 5] = ["UT", "ZON", "SIST", "FLAGG", "RACET"];
/// How often the start menu asks the server for its list of the rooms.
const LIST_EVERY_MS: i64 = 4_000;
/// In the length of the code of a room the page opens for anyone, or one
/// of the player's own that he shows: the server may count it and show
/// it in its list (`vy_room::LISTED`, granskning 0064, fynd 1). Another
/// room of the player's own is never counted.
const LISTED: u8 = 0x80;

/// What is kept of a frame behind the menu for a model to be made in it, in
/// fuel.
const MAKING: f32 = 2_500_000.0;

/// What the page says of a room that answers in another version of the
/// wire: one of the two is from before an update.
/// Triangles drawn in a frame of the last one standing past which the
/// next frame builds nothing dear ([`three::drawn`], `Three::hold`): from
/// the town's tower with figures about a frame draws more and costs over
/// four fifths of its budget, and a skirt, the smoke's heap or a weapon
/// built besides went over (granskning 0087, fynd 1).
const HEAVY: u64 = 260_000;

/// How long the eye takes to go over to its new place on the bike when
/// the two on it change places, in ms (Arena 32).
const SWAP_EYE_MS: f32 = 400.0;

const OTHER_VERSION: &str = "Servern kör en annan version av Arena. Ladda om sidan.";

/// The room the player wants to be in.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Want {
    /// Its code: one of the public rooms' (`PUBLIC` and a number), or
    /// the player's own.
    code: String,
    /// What it is to play, if the player is first into it.
    setup: Setup,
    /// Which of the public rooms of its game, counted from 1; 0 for a
    /// room of the player's own.
    public: u8,
    /// The public room tried first: a full one leads to the next, round
    /// to the first and on, until this one comes again.
    first: u8,
    /// A room of the player's own that he shows in the server's list,
    /// if he opens it.
    listed: bool,
}

/// The rooms in the server's answer to `list` (docs/multiplayer): its
/// number of rooms, then for each its code's length and code, how many
/// players it has, and what its module says of it, that many bytes after
/// their number. `None` when the answer does not read so to its end. A
/// room whose code is one of the page's open rooms' (`PUBLIC` and a
/// number) is that room.
fn read_list(body: &[u8]) -> Option<Vec<menu::Listed>> {
    let (&n, mut rest) = body.split_first()?;
    let mut rooms = Vec::with_capacity(usize::from(n));
    for _ in 0..n {
        let (&len, after) = rest.split_first()?;
        let code = after.get(..usize::from(len))?;
        let code = String::from(core::str::from_utf8(code).ok()?);
        let after = &after[usize::from(len)..];
        let (&players, after) = after.split_first()?;
        let (&said, after) = after.split_first()?;
        let info = after.get(..usize::from(said))?;
        rest = &after[usize::from(said)..];
        let open = PUBLIC.iter().enumerate().find_map(|(g, pre)| {
            let k = code.strip_prefix(pre)?;
            match k.as_bytes() {
                [d @ b'1'..=b'9'] if usize::from(d - b'0') <= menu::OPEN_ROOMS => {
                    Some((g, usize::from(d - b'1')))
                }
                _ => None,
            }
        });
        rooms.push(menu::Listed {
            code,
            open,
            players,
            info: wire::read_info(info),
        });
    }
    rest.is_empty().then_some(rooms)
}

/// A code nobody has thought of: four letters that are hard to mistake
/// for each other.
fn a_code() -> String {
    const LETTERS: &[u8] = b"ABCDEFGHJKLMNPRSTUVXYZ";
    let mut dice = [0u8; 4];
    let _ = random(&mut dice);
    dice.iter()
        .map(|d| LETTERS[usize::from(*d) % LETTERS.len()] as char)
        .collect()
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
    /// The start menu and the pause menu, with the settings.
    menu: Menu,
    /// The settings and keys kept on the server under the player's
    /// Vy-ID account, and what the client had kept of them when the page
    /// began (`account.rs`).
    account: account::Account,
    began_with: Vec<u8>,
    /// A press in a menu with the mouse free, for the account to sign
    /// after in the next frame.
    pressed_at: Option<i64>,
    /// The room the player has asked for; none in the start menu.
    want: Option<Want>,
    /// In a room with the mouse free and the pause menu up.
    paused: bool,
    /// The room's code, once in.
    code: String,
    /// Why the page is not in a room, when it has been told.
    trouble: Option<&'static str>,
    /// The page may not use the net at all, and says what that means.
    denied: bool,
    /// The question for the server's list of the rooms, on its way, and
    /// when it was last asked (`ask_list`).
    listing: Option<Request>,
    listed_at: i64,
    /// Until when the scene is drawn sparely, after the client's warning.
    spare_until: i64,
    /// The mouse is locked for the page; it has asked for it; it could
    /// not have it.
    locked: bool,
    asked_lock: bool,
    no_lock: bool,
    /// The shop is open, and where its pointer is: with the mouse
    /// locked the page moves its own.
    shop: bool,
    /// The shop's picture of a weapon as its model this frame, if it is
    /// drawn so (`three::Showcase`): the panel has a hole there.
    showing: Option<three::Showcase>,
    /// The wheel's turn since its last notch, in pixels.
    wheel: f32,
    /// The group of the shop a digit picked, for the next to buy from.
    shop_group: Option<usize>,
    cursor: (f32, f32),
    /// While out, the eye that follows the team: its way, eased, and
    /// whom it follows.
    chase: (f32, f32),
    chased: u8,
    /// Frames of late, on the page's clock, for how many come a second.
    frames: [i64; 32],
    n_frames: usize,
    /// When the player last changed how quick the mouse is with a key.
    sense_at: i64,
    /// Space went down since the last frame: a jump.
    jump: bool,
    /// A press of sprint, or a second quick press of forward, since the
    /// last frame; and when forward was last pressed (Arena 20).
    sprint: bool,
    forward_at: i64,
    /// When the duck was last pressed: a second press soon after is a
    /// slide (Arena 21).
    duck_at: i64,
    /// The weapon in hand before the last change, for Q.
    last_hand: u8,
    last_frame: i64,
    /// When the weapon in hand was taken.
    taken_at: i64,
    held_slot: u8,
    /// The sounds, as the page makes them and hands them to the client;
    /// when each of the plays it asked for ends; and how many plays it
    /// has asked for.
    bank: sound::Bank,
    /// What is heard over the sea (`skar::Airs`).
    airs: skar::Airs,
    /// There are models yet to be made besides the map's own.
    making: bool,
    voices: Vec<i64>,
    /// The music: its tunes, made after the sounds, and what plays.
    music: music::Music,
    played: u32,
}

/// A notch of the mouse's wheel, in pixels: a pad that scrolls smoothly
/// sends many small turns, a wheel lines of one each.
const WHEEL_PIXELS: f32 = 40.0;

/// A pause longer than this is not walked through by the weapon's bob.
const REST_MS: i64 = 250;

/// How many of a page's plays the client lets sound at once
/// (SPEC-F.2.6), and how strong a play is, in thousandths, below which
/// it gives way first when many sound.
const VOICES: usize = 32;
const QUIET: i32 = 350;

/// For this long after the client's warning that a frame cost more than
/// a frame may, the scene is drawn sparely.
const SPARE_MS: i64 = 3_000;

impl Page {
    #[inline(never)]
    fn join(&mut self, now: i64) {
        let Some(want) = self.want.clone() else {
            return;
        };
        // The room's code, and what the game wants to know of the one
        // who comes in: the room to play if the player is first, and the
        // name.
        let mut body = Vec::with_capacity(64);
        let listed = if want.public > 0 || want.listed {
            LISTED
        } else {
            0
        };
        body.push(want.code.len() as u8 | listed);
        body.extend_from_slice(want.code.as_bytes());
        let mut said = [0u8; 64];
        let name = self.menu.name();
        let name = if name.is_empty() {
            a_name()
        } else {
            String::from(name)
        };
        let n = wire::write_join_seat(
            want.setup,
            want.public > 0,
            self.menu.seat(),
            name.as_bytes(),
            &mut said,
        );
        body.extend_from_slice(&said[..n]);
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
                // There is no room to be in: the mouse is the player's,
                // for the address field the page points to.
                if self.locked || self.asked_lock {
                    self.lock(false);
                }
                Link::Out { again: now + 5_000 }
            }
        };
    }

    /// The player asks for a room: an open one of the chosen game, or one
    /// of his own behind a code.
    fn enter(&mut self, own: bool, now: i64) {
        let want = if own {
            let mut code = self.menu.code();
            if code.is_empty() {
                code = a_code();
                self.menu.set_code(&code);
            }
            Want {
                code,
                setup: self.menu.setup(),
                public: 0,
                first: 0,
                listed: self.menu.show.checked,
            }
        } else {
            let game = self.menu.game();
            // The fullest of the open rooms with a place, as the server
            // last said; the first when nobody plays.
            let played = self.menu.played[menu::choice_of(game)];
            let n = (0..menu::OPEN_ROOMS)
                .filter(|&n| usize::from(played[n]) < arena_rules::places_of(game))
                .max_by_key(|&n| (played[n], core::cmp::Reverse(n)))
                .filter(|&n| played[n] > 0)
                .unwrap_or(0);
            Want {
                code: format!("{}{}", PUBLIC[menu::choice_of(game)], n + 1),
                setup: Setup {
                    mode: game,
                    map: ANY_MAP,
                    bots: 1,
                    fill: true,
                    takeover: true,
                },
                public: n as u8 + 1,
                first: n as u8 + 1,
                listed: false,
            }
        };
        self.want = Some(want);
        self.trouble = None;
        self.menu.keep();
        // The mouse is asked for at the press that chose the room (a
        // lock is given within a second of a press, SPEC-E.2.1), so that
        // the player comes into the room with it.
        if !self.no_lock && !self.locked {
            self.lock(true);
        }
        if let Link::Out { again } = &mut self.link {
            *again = (*again).min(now);
        }
    }

    /// With the start menu up, ask the server now and then for its list
    /// of the rooms where people play (`list`, docs/multiplayer), to show
    /// them there.
    fn ask_list(&mut self, now: i64) {
        if self.want.is_some()
            || self.denied
            || self.listing.is_some()
            || now - self.listed_at < LIST_EVERY_MS
        {
            return;
        }
        self.listed_at = now;
        let url = format!("{}{ROOMS}list", self.origin);
        self.listing = fetch_begin(Method::Post, &url, &[]).ok();
    }

    /// The server's list came: how many rooms, then for each its code's
    /// length and code, how many players it has, and what the room says
    /// of itself, that many bytes after their number. A list that does
    /// not read so is let be.
    fn listed(&mut self, status: i32, body: &[u8]) {
        self.listing = None;
        if status != 200 {
            return;
        }
        if let Some(rooms) = read_list(body) {
            self.menu.told(rooms);
        }
    }

    /// Into the open room of game `game` (`menu::GAMES`) numbered `n`,
    /// from 0, where people play.
    fn enter_open(&mut self, game: usize, n: usize, now: i64) {
        self.menu.set_game(game);
        let mode = menu::GAMES[game.min(menu::GAMES.len() - 1)];
        self.want = Some(Want {
            code: format!("{}{}", PUBLIC[game.min(PUBLIC.len() - 1)], n + 1),
            setup: Setup {
                mode,
                map: ANY_MAP,
                bots: 1,
                fill: true,
                takeover: true,
            },
            public: n as u8 + 1,
            first: n as u8 + 1,
            listed: false,
        });
        self.trouble = None;
        self.menu.keep();
        if !self.no_lock && !self.locked {
            self.lock(true);
        }
        if let Link::Out { again } = &mut self.link {
            *again = (*again).min(now);
        }
    }

    /// Out of the room and back to the start menu.
    fn leave(&mut self, now: i64) {
        self.part(now);
        if let Link::In { ticket, .. } = &self.link {
            let url = format!("{}{ROOMS}leave", self.origin);
            let _ = fetch_begin(Method::Post, &url, ticket);
        }
        self.link = Link::Out { again: now };
        self.want = None;
        self.paused = false;
        self.shop = false;
        self.client.forget();
        self.code.clear();
        self.menu.tab = menu::Tab::Play;
        if self.locked {
            self.lock(false);
        }
    }

    /// The page is hidden and draws no more, so it asks no more: its
    /// room is told that the figure stands still. The tab sends its
    /// requests in the order they were made, so this one is heard after
    /// the question that may be on its way.
    fn part(&mut self, now: i64) {
        self.client.trigger(false);
        self.client.keys(now, (0, 0), false, false, false, false);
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
            && matches!(
                self.client.world.phase,
                Phase::Play | Phase::Freeze | Phase::RoundEnd
            )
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
        // (What the client last heard the server keeps, before this answer.)
        let base = account::confirmed();
        match self.account.answered(request, status, &body, now) {
            account::Came::NotOurs => {}
            account::Came::Taken => return,
            account::Came::Kept(kept) => {
                // What the server keeps takes the place of what the client
                // had, but what the player has changed since the page
                // began, setting by setting and key by key: that goes to
                // the server (granskning 0083, fynd 2).
                // Since what the client last heard the server keeps, when
                // it has: a change at an earlier visit that never reached
                // the server is the player's too.
                if !kept.is_empty() {
                    let now_kept = self.menu.account_blob();
                    let since = base.unwrap_or_else(|| self.began_with.clone());
                    let merged = account::merge(&since, &now_kept, &kept);
                    if merged != now_kept {
                        self.menu.take_up_account(&merged);
                    }
                }
                return;
            }
        }
        if self.listing.is_some_and(|r| r.0 == request) {
            self.listed(status, &body);
            return;
        }
        match &mut self.link {
            Link::Joining { request: r } if r.0 == request => {
                if status == 200 && body.len() >= 18 && body.len() == 18 + body[17] as usize {
                    let mut ticket = [0u8; 16];
                    ticket.copy_from_slice(&body[..16]);
                    self.code = String::from_utf8_lossy(&body[18..]).into_owned();
                    self.trouble = None;
                    self.client.forget();
                    self.paused = false;
                    self.link = Link::In {
                        ticket,
                        flying: None,
                        asked: 0,
                        heard: now,
                    };
                } else {
                    // A public room that is full: the next one of the
                    // same game, round to the first, until the one tried
                    // first comes again (granskning 0064).
                    let next = match (&mut self.want, status) {
                        (Some(want), 503) if want.public > 0 => {
                            want.public = want.public % menu::OPEN_ROOMS as u8 + 1;
                            let game = menu::choice_of(want.setup.mode);
                            want.code = format!("{}{}", PUBLIC[game], want.public);
                            want.public != want.first
                        }
                        _ => false,
                    };
                    if next {
                        self.link = Link::Out { again: now };
                    } else {
                        self.trouble = Some(match status {
                            503 => "Det är fullt just nu.",
                            404 => "Servern har inga rum för Arena.",
                            s if s < 0 => "Ingen kontakt med servern.",
                            _ => "Servern svarade inte som väntat.",
                        });
                        // Back in the start menu, which says why, and
                        // with the mouse free.
                        self.want = None;
                        self.link = Link::Out { again: now };
                        if self.locked || self.asked_lock {
                            self.lock(false);
                        }
                    }
                }
            }
            Link::In { flying, heard, .. } if flying.is_some_and(|(r, _)| r.0 == request) => {
                let sent = flying.take().map_or(now, |(_, at)| at);
                if status == 200 {
                    if self.client.answer(&body, sent, now) {
                        *heard = now;
                    } else if body.first().is_some_and(|&v| v != wire::VERSION) {
                        // A room of another version: it answers, but not
                        // in words this page reads. Said as such, and the
                        // page leaves it (granskning 0063, fynd 8).
                        self.trouble = Some(OTHER_VERSION);
                        let ticket = match &self.link {
                            Link::In { ticket, .. } => Some(*ticket),
                            _ => None,
                        };
                        if let Some(ticket) = ticket {
                            let url = format!("{}{ROOMS}leave", self.origin);
                            let _ = fetch_begin(Method::Post, &url, &ticket);
                        }
                        self.client.forget();
                        self.link = Link::Out {
                            again: now + 60_000,
                        };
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

    /// Play what there is to hear, from where the player's eye is. Before
    /// the player has clicked in the page nothing is played (SPEC-F.2.5),
    /// and what was to be heard then is not kept for later. A sound not
    /// made yet is not heard.
    ///
    /// The client lets 32 of a page's plays sound at once, and a play
    /// over that silences the one that has sounded longest (SPEC-F.2.6),
    /// which would be the music's. So the page counts its own and leaves
    /// room for the music's: when many sound at once, the quiet ones (far
    /// off) give way first, and past the room left nothing new is played.
    #[inline(never)]
    fn play_cues(&mut self, eye: &Eye, now: i64) {
        use sound::cue;
        let ear = sound::Ear {
            at: eye.at,
            yaw: eye.yaw,
        };
        self.voices.retain(|&end| end > now);
        let most = VOICES.saturating_sub(self.music.voices() + 1);
        // Ringing ears hear the rest less (the owner, 14 December).
        let dull = 1.0 - 0.75 * self.client.deafness(now);
        for c in core::mem::take(&mut self.client.cues) {
            let mut kind = c.kind;
            let gain = if kind == cue::DEAF {
                c.gain
            } else {
                c.gain * dull
            };
            // A shot from far off is heard as one; not an axe's, nor a
            // silenced pistol's (Arena 25).
            let wid = kind.wrapping_sub(cue::SHOT) as u8;
            if (cue::SHOT + 1..cue::FAR).contains(&kind)
                && !weapons::melee(wid)
                && !weapons::quiet(wid)
                && c.at.is_some_and(|p| ear.far(p) > sound::FAR_M)
            {
                kind = cue::FAR + sound::far_of(wid);
            }
            let Some((left, right)) = ear.hear(kind, c.at, gain * self.menu.volume()) else {
                continue;
            };
            let busy = self.voices.len();
            if busy >= most || (busy >= most * 3 / 4 && left.max(right) < QUIET) {
                continue;
            }
            self.played = self.played.wrapping_add(1);
            let salt = self.played.wrapping_mul(2_654_435_761) >> 12;
            let Some((id, ms)) = self.bank.pick(kind, salt) else {
                continue;
            };
            // A little higher or lower each time, but for what tells the
            // player something.
            let pitch = if sound::is_signal(kind) {
                1_000
            } else {
                960 + (salt >> 8) as i32 % 80
            };
            if vy_sdk::snd::play_thousandths(id, left, right, pitch).is_ok() {
                self.voices.push(now + ms * 1_000 / i64::from(pitch) + 20);
            }
        }
    }

    /// What is heard on a map besides the game: on Skärgården the sea and its
    /// gulls, never so many voices that the game's own have no room, and less
    /// with ringing ears.
    fn play_airs(&mut self, yaw: f32, now: i64) {
        let here = self.client.live && skar::at_sea(usize::from(self.client.world.map));
        if !here || self.voices.len() > VOICES / 2 {
            return;
        }
        let dull = 1.0 - 0.75 * self.client.deafness(now);
        self.airs
            .play(now, yaw, dull * self.menu.volume(), &mut self.voices);
    }

    /// The music: the menu's tune while the start menu is up, and in a
    /// room what the game asks for. A tune for a round won or lost is
    /// played in place of the game's own short sound for it; with the
    /// music off, or before the tune is made, that sound is what is
    /// heard. The sound's own strength is the strength of everything the
    /// page plays, the music too: with it at nothing the page is silent.
    fn play_music(&mut self, now: i64) {
        self.music
            .set_level(self.menu.music() * self.menu.volume(), now);
        if self.want.is_none() {
            self.client.tune = None;
            self.music.around(music::Tune::Menu, now);
        } else {
            if self.music.tune() == Some(music::Tune::Menu) {
                self.music.end(now);
            }
            if let Some(tune) = self.client.tune.take() {
                if self.music.once(tune, now) {
                    self.client
                        .cues
                        .retain(|c| !matches!(c.kind, sound::cue::WON | sound::cue::LOST));
                }
            }
        }
        self.music.frame(now);
    }

    /// Make the mouse quicker or slower by a step.
    fn sense_step(&mut self, up: bool, now: i64) {
        self.menu.sense_step(up);
        self.menu.keep();
        self.sense_at = now;
    }

    /// An event for the menu that is up.
    #[inline(never)]
    fn menu_event(&mut self, event: Event<'_>, shown: Shown, now: i64) -> bool {
        let places = self
            .menu
            .places(self.window.width, self.window.height, shown);
        let paused = matches!(shown, Shown::Pause { .. });
        // On the page of the keys: a key for the place that waits for
        // one, whatever key it is; Escape closes the page.
        if self.menu.waiting() {
            match event {
                Event::KeyDown {
                    code,
                    repeat: false,
                    ..
                } => {
                    self.menu.press(code);
                    return true;
                }
                Event::KeyDown { .. } | Event::KeyUp { .. } | Event::TextInput { .. } => {
                    return true
                }
                _ => {}
            }
        }
        if let Event::KeyDown {
            code: key::ESCAPE,
            repeat: false,
            ..
        } = event
        {
            if !paused && self.menu.close_keys() {
                return true;
            }
        }
        if let Event::KeyDown {
            code,
            repeat: false,
            ..
        } = event
        {
            // Escape closes the pause menu; Enter plays at once from the
            // start menu, unless a field has it.
            if code == key::ESCAPE && paused {
                self.resume();
                return true;
            }
            // On the tab of one's own room Enter makes it or goes into it
            // (granskning 0075, fynd 3); with the list of rooms taken up,
            // Enter is the list's, and goes into the room chosen in it; and
            // with the keyboard on a button Enter is the button's.
            let own = self.menu.tab == menu::Tab::Own;
            let listing = self.menu.tab == menu::Tab::Play && self.menu.list.active();
            let other = self.menu.writing() || listing || self.menu.on_a_button();
            if code == key::ENTER && !paused && !other {
                self.enter(own, now);
                return true;
            }
        }
        let outside =
            matches!(event, Event::PointerDown { x, y, .. } if !self.menu.over(&places, x, y));
        let mut ui = Input::new(event);
        match self.menu.event(&mut ui, &places, shown) {
            Act::Play => self.enter(false, now),
            Act::Join(game, n) => self.enter_open(game, n, now),
            Act::JoinCode(code) => {
                self.menu.set_code(&code);
                self.enter(true, now);
            }
            Act::Room => self.enter(true, now),
            Act::Resume => self.resume(),
            Act::Leave => self.leave(now),
            Act::SetUp => {
                self.client.set_up(self.menu.setup());
                self.resume();
            }
            Act::Restart => {
                self.client.restart();
                self.resume();
            }
            // A click beside the pause menu goes back to the game.
            Act::Nothing if outside && paused => self.resume(),
            Act::Nothing => {}
        }
        true
    }

    /// Which menu is up, if one is.
    fn menu_shown(&self) -> Option<Shown> {
        if self.want.is_none() {
            Some(Shown::Start)
        } else if self.paused && self.client.live {
            Some(Shown::Pause {
                host: self.client.hosts(),
            })
        } else {
            None
        }
    }

    /// The pause menu comes up: it shows what the room plays.
    fn pause(&mut self) {
        self.paused = true;
        self.shop = false;
        self.client.hold_back();
        self.menu.keys.release();
        self.menu.show_setup(self.client.world.setup);
        // The pause menu opens on the room.
        self.menu.tab = menu::Tab::Own;
    }

    /// Back into the game from the pause menu.
    fn resume(&mut self) {
        self.paused = false;
        self.menu.confirm_restart = false;
        self.menu.close_keys();
        self.menu.keep();
        if !self.no_lock {
            self.lock(true);
        }
    }

    /// Where a point of the world is on the screen, and how far off, if
    /// it is in front of the eye.
    fn on_screen(eye: &Eye, p: [f32; 3]) -> Option<(f32, f32, f32)> {
        let (r, u, a) = eye.axes();
        let v = [p[0] - eye.at[0], p[1] - eye.at[1], p[2] - eye.at[2]];
        let dot = |w: [f32; 3]| v[0] * w[0] + v[1] * w[1] + v[2] * w[2];
        let far = dot(a);
        (far > 0.2).then(|| {
            (
                eye.centre[0] + dot(r) / far * eye.focal,
                eye.centre[1] - dot(u) / far * eye.focal,
                far,
            )
        })
    }

    /// While out, ease the eye that follows a figure of the team towards
    /// the way that figure looks: the room says it only with each answer.
    fn follow(&mut self, dt: f32) {
        let Some(j) = self.client.followed() else {
            self.chased = arena_rules::NOBODY;
            return;
        };
        let f = &self.client.world.fig[j];
        let tau = core::f32::consts::TAU;
        let yaw = f32::from(f.yaw) / 65_536.0 * tau;
        let pitch = f32::from(f.pitch) / 65_536.0 * tau;
        if usize::from(self.chased) != j {
            self.chased = j as u8;
            self.chase = (yaw, pitch);
            return;
        }
        let k = 1.0 - libm::expf(-dt / 140.0);
        let mut d = yaw - self.chase.0;
        while d > core::f32::consts::PI {
            d -= tau;
        }
        while d < -core::f32::consts::PI {
            d += tau;
        }
        self.chase.0 += d * k;
        self.chase.1 += (pitch - self.chase.1) * k;
    }

    /// The eye behind and over figure `j`'s shoulder, as far back as the
    /// walls let it be, looking the way the figure looks.
    #[inline(never)]
    fn behind(&self, j: usize, room: i64) -> Eye {
        let c = &self.client;
        let (w, h) = (self.window.width, self.window.height);
        let at = c.drawn(j, room);
        let head = [at[0], at[1] + c.eye_height(j) + 0.15, at[2]];
        let (yaw, pitch) = self.chase;
        // Back, and up a little: in the rules' units, against the ground.
        let tau = core::f32::consts::TAU;
        // (no_std has no `rem_euclid` for floats: the turns are cut off.)
        let turns = yaw / tau;
        let part = turns - libm::floorf(turns);
        let back_yaw = (part * 65_536.0) as u32 as u16;
        let d = arena_rules::trig::dir(back_yaw.wrapping_add(32_768), 1_400);
        let m = arena_rules::geo::M as f32;
        let o = (
            (head[0] * m) as i64,
            (head[2] * m) as i64,
            (head[1] * m) as i64,
        );
        let most = 2.6f32;
        let reach = (most * m) as i64;
        // The way straight back, and a little to either side and up: the
        // view is wide, and an eye that one ray put just short of a wall
        // saw through it at its edges (the owner, 14 December). Too near
        // something behind, the eye is the figure's own.
        let ground = c.ground();
        let free = [0u16, 2_600, 62_936]
            .iter()
            .map(|&off| {
                let d = arena_rules::trig::dir(
                    back_yaw.wrapping_add(32_768).wrapping_add(off),
                    if off == 0 { 1_400 } else { 2_400 },
                );
                arena_rules::shot::ray_ground(&ground, o, d, reach)
                    .map_or(most, |t| t.units() as f32 / m)
            })
            .fold(most, f32::min);
        let far = (free - 0.45).clamp(0.0, most);
        // (Too near: a little before the head, as if through its eyes.)
        let far = if far < 0.3 { -0.3 } else { far };
        let one = arena_rules::trig::ONE as f32;
        let eye_at = [
            head[0] + d.0 as f32 / one * far,
            head[1] + d.2 as f32 / one * far,
            head[2] + d.1 as f32 / one * far,
        ];
        Eye {
            at: eye_at,
            yaw,
            pitch: (pitch * 0.6 - 0.12).clamp(-1.2, 1.2),
            focal: h / 2.0 / 0.7536,
            centre: [w / 2.0, h / 2.0],
        }
    }

    /// The eye: the player's own, behind a figure of the team followed
    /// while out, or over the floor.
    #[inline(never)]
    fn eye(&self, now: i64) -> Eye {
        let (w, h) = (self.window.width, self.window.height);
        let c = &self.client;
        let room = c.room_now(now);
        if let Some(j) = c.followed() {
            if usize::from(self.chased) == j {
                return self.behind(j, room);
            }
        }
        let at = c.my_drawn(room);
        let me = usize::from(c.you).min(arena_rules::SLOTS - 1);
        let tau = core::f32::consts::TAU;
        let yaw = (c.yaw as f32 + c.punch.0) / 65_536.0 * tau;
        let pitch = (c.pitch as f32 + c.punch.1 * 0.5) / 65_536.0 * tau;
        let alive = c.alive();
        // The eye goes with the steps on the ground, and dips as the
        // figure comes down from a jump.
        let pace = &c.pace[me];
        // (On a bike it does not: the stride is the turn of the cranks.)
        let run = if c.riding() {
            0.0
        } else {
            (pace.speed() / 4.6).min(1.0)
        };
        let bob = libm::sinf(2.0 * pace.stride) * 0.022 * run * (1.0 - pace.air);
        let dip = 0.1 * libm::expf(-((now - c.down_at[me]).clamp(0, 10_000) as f32) / 110.0);
        // The way up and down a screen holds: 74 degrees, a quarter of
        // that with the scope up.
        let mut focal = h / 2.0 / 0.7536;
        if c.scoped && weapons::scoped(c.weapon()) {
            focal *= if c.weapon() == weapons::HUNTER {
                3.0
            } else {
                4.0
            };
        }
        // A passenger looks over its rider's head, as the room has its eye
        // (`race::seat_eye`, Arena 32).
        let seat = |behind: bool| {
            let k = arena_rules::geo::M as f32;
            if behind && alive {
                (
                    arena_rules::race::SEAT_BACK as f32 / k,
                    arena_rules::race::SEAT_UP as f32 / k,
                )
            } else {
                (0.0, 0.0)
            }
        };
        let (mut back, mut up) = seat(c.carried());
        // After the two on the bike changed places the eye goes over from
        // the one place to the other in a moment (Arena 32).
        let since = (now - c.swapped_at) as f32 / SWAP_EYE_MS;
        if (0.0..1.0).contains(&since) {
            let (b0, u0) = seat(c.sat_behind);
            let e = since * since * (3.0 - 2.0 * since);
            back = b0 + (back - b0) * e;
            up = u0 + (up - u0) * e;
        }
        Eye {
            at: [
                at[0] - back * libm::sinf(yaw),
                at[1]
                    + up
                    + if alive {
                        c.eye_height(me) + bob - dip
                    } else {
                        2.6
                    },
                at[2] - back * libm::cosf(yaw),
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
            // In the start menu the menu is all there is; on the way
            // into a room, where the page is with that.
            if let Some(want) = &self.want {
                let text = match (&self.link, self.trouble) {
                    (Link::Out { .. }, Some(t)) => String::from(t),
                    (Link::In { heard, .. }, _) if now - *heard > QUIET_MS => {
                        String::from("Servern svarar inte …")
                    }
                    _ if want.public == 0 => format!("Ansluter till rum {} …", want.code),
                    _ => String::from("Ansluter …"),
                };
                f.text_centred(
                    Rect::new(0.0, wh / 2.0 - 60.0, ww, 40.0),
                    self.s.huge,
                    "Arena",
                )?;
                f.text_centred(Rect::new(0.0, wh / 2.0, ww, 24.0), self.s.read, &text)?;
                f.text_centred(
                    Rect::new(0.0, wh - 44.0, ww, 20.0),
                    self.s.dim,
                    "Escape: tillbaka till menyn",
                )?;
                if self.denied {
                    self.say_denied(f, ww, wh)?;
                }
            }
            return Ok(());
        }
        let w = &c.world;
        let room = c.room_now(now);
        let me = c.me().copied();
        let alive = c.alive();
        let zones = w.setup.mode == mode::ZONES;

        // A war cry on the player: the edges of the view glow red while it
        // holds (Arena 23).
        if me.is_some_and(|f| alive && f.fx & wire::fx::TOUGH != 0) {
            let glow = Color::rgba(0xD8, 0x2A, 0x14, 0x38);
            let edge = 26.0;
            f.rect(Rect::new(0.0, 0.0, ww, edge), 0.0, glow)?;
            f.rect(Rect::new(0.0, wh - edge, ww, edge), 0.0, glow)?;
            f.rect(Rect::new(0.0, edge, edge, wh - 2.0 * edge), 0.0, glow)?;
            f.rect(Rect::new(ww - edge, edge, edge, wh - 2.0 * edge), 0.0, glow)?;
        }
        // Those of the other team a scan of the player's team shows, through
        // anything, and to a mage for a while those that fired: a mark over
        // the head and how far (Arena 23).
        if let Some(mine) = me.filter(|_| !self.shop) {
            let mage = c.faction() == faction::MAGES;
            // Where a distance was written: one more as near is not written
            // over it (granskning 0096, fynd 8).
            let mut said: Vec<(f32, f32)> = Vec::new();
            for (i, g) in w.fig.iter().enumerate() {
                if !g.present || !g.alive() || g.team() == mine.team() {
                    continue;
                }
                let fired = mage && now - c.pace[i].fired_at < MAGE_SEES_MS;
                if g.fx & wire::fx::SCANNED == 0 && !fired {
                    continue;
                }
                let p = c.drawn(i, room);
                let Some((x, y, far)) = Self::on_screen(eye, [p[0], p[1] + 2.1, p[2]]) else {
                    continue;
                };
                if !(0.0..ww).contains(&x) || !(0.0..wh).contains(&y) {
                    continue;
                }
                let col = Color::rgba(0xFF, 0x5A, 0x3C, 0xE8);
                f.rect(Rect::new(x - 7.0, y - 7.0, 14.0, 14.0), 3.0, col)?;
                if said
                    .iter()
                    .all(|&(sx, sy)| (sx - x).abs() > 60.0 || (sy - y).abs() > 16.0)
                {
                    said.push((x, y));
                    f.text_centred(
                        Rect::new(x - 30.0, y + 9.0, 60.0, 14.0),
                        self.s.dim,
                        &format!("{} m", far as i32),
                    )?;
                }
            }
        }

        // The zones, where they are from here: a letter, and how far.
        if zones && alive && !self.shop {
            let map = arena_rules::maps::get(w.map);
            for (k, z) in map.zones.iter().enumerate() {
                let at = [client::m(i64::from(z.0)), 2.4, client::m(i64::from(z.1))];
                let Some((x, y, far)) = Self::on_screen(eye, at) else {
                    continue;
                };
                if !(0.0..ww).contains(&x) || !(130.0..wh - 80.0).contains(&y) {
                    continue;
                }
                let taken = w.zone_up[k];
                let col = if taken {
                    Color::rgba(0xFF, 0xB0, 0x30, 0xF0)
                } else {
                    Color::rgba(0xFF, 0xFF, 0xFF, 0xC0)
                };
                f.rect(Rect::new(x - 22.0, y - 13.0, 44.0, 44.0), 6.0, PANEL)?;
                f.rect(Rect::new(x - 13.0, y + 11.0, 26.0, 2.0), 0.0, col)?;
                f.text_centred(
                    Rect::new(x - 13.0, y - 11.0, 26.0, 20.0),
                    self.s.read,
                    ["A", "B"][k],
                )?;
                f.text_centred(
                    Rect::new(x - 30.0, y + 15.0, 60.0, 14.0),
                    self.s.dim,
                    &format!("{} m", far as i32),
                )?;
            }
        }

        // The crosshair, opening with the spread; the scope's view.
        let sniping = c.scoped && weapons::scoped(c.weapon());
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
            // A weapon slow to fire again: a bar under the crosshair fills
            // until its next shot is ready.
            if let Some(part) = c.next_shot(room) {
                let (cx, cy) = (ww / 2.0, wh / 2.0 + if sniping { 60.0 } else { 34.0 });
                let (bw, bh) = (44.0, 5.0);
                f.rect(
                    Rect::new(cx - bw / 2.0 - 1.0, cy - 1.0, bw + 2.0, bh + 2.0),
                    2.0,
                    CROSS_EDGE,
                )?;
                f.rect(Rect::new(cx - bw / 2.0, cy, bw * part, bh), 1.0, CROSS)?;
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
        // Being hit: the edges of the screen go red, the more the more
        // the hit took, and fade; an arc about the crosshair points the
        // way it came from. Low on health, the edges glow and dim slowly.
        if alive {
            let since = now - c.hurt_at;
            let hurt = if since < HURT_MS {
                let fade = 1.0 - since as f32 / HURT_MS as f32;
                fade * (0.45 + f32::from(c.hurt_took) / 60.0).min(1.0)
            } else {
                0.0
            };
            let hp = me.map_or(100, |fig| fig.hp);
            let low = if hp <= LOW_HP {
                let beat = libm::sinf(now as f32 / 260.0) * 0.5 + 0.5;
                0.22 + 0.18 * beat
            } else {
                0.0
            };
            let glow = hurt.max(low);
            if glow > 0.01 {
                red_edges(f, ww, wh, glow)?;
            }
            if since < HURT_MS && !c.hurt_self {
                let rel = c.hurt_from.wrapping_sub(c.yaw as u16) as i16;
                let a = f32::from(rel) / 32_768.0 * core::f32::consts::PI;
                let fade = 1.0 - since as f32 / HURT_MS as f32;
                let r = (ww.min(wh) * 0.2).max(90.0);
                let mut p = Path::new();
                for k in 0..=8 {
                    let t = a + (k as f32 / 8.0 - 0.5) * 0.8;
                    let (x, y) = (ww / 2.0 + libm::sinf(t) * r, wh / 2.0 - libm::cosf(t) * r);
                    if k == 0 {
                        p.move_to(x, y);
                    } else {
                        p.line_to(x, y);
                    }
                }
                f.path(&p, Color::rgba(0xF0, 0x28, 0x1C, (fade * 220.0) as u8), 9.0)?;
            }
        }

        // Where everyone is on their own: the map with the ring, how many
        // stand, and the ring's time, instead of money and rounds.
        let alone = w.setup.mode == mode::LAST;
        if alone {
            self.alone_hud(f, ww, wh, room, now)?;
        }
        // Money, top left; the shop's hint under it.
        // (On a plate, as everything the screen says is: against smoke
        // and the white of a blinding it is not read otherwise.)
        if let (Some(fig), false) = (me, alone) {
            let hint = c.may_buy() && !self.shop;
            f.rect(
                Rect::new(8.0, 8.0, 132.0, if hint { 56.0 } else { 36.0 }),
                8.0,
                PANEL,
            )?;
            // In a race the bike's money, its passenger's (Arena 32).
            let money = if c.race() {
                w.fig[2 * c.bike() + 1].money
            } else {
                fig.money
            };
            f.text(18.0, 14.0, 0.0, self.s.money, &format!("$ {money}"))?;
            if hint {
                f.text(18.0, 44.0, 0.0, self.s.dim, "B: köp")?;
            }
            // The map under it, in every game (the owner): the team, and
            // those of the other that the team sees.
            self.corner_map(f, ww, if hint { 74.0 } else { 54.0 }, room, now)?;
        }
        // Rounds and time, top middle; in the zone game, the zones too.
        if c.race() {
            self.race_scores(f, ww, room)?;
            if alive && !self.shop {
                self.race_bottom(f, ww, wh, room)?;
            }
        } else if !alone {
            self.scores(f, ww, room)?;
        }
        if zones {
            self.zones(f, ww, now)?;
        }
        // The feed, top right: a line that would reach the panel with the
        // rounds and the time goes under it, and those after it too
        // (granskning 0057, fynd 3).
        let mut y = 14.0;
        let panel_right = (ww + 300.0) / 2.0 + 10.0;
        for line in &c.feed {
            let bits = self.feed_bits(line, c.map());
            let w = feed_width(&bits)?;
            if y < 62.0 && ww - w - 14.0 < panel_right {
                y = 66.0;
            }
            self.feed_line(f, &bits, line.mine, ww, y)?;
            y += 28.0;
        }

        // Strength and armour, bottom left; the weapon, bottom right.
        // And health along the bottom edge of the screen: green, yellow
        // under 60, red under 30, with what the last hits took light
        // until it goes; armour a thin blue line over it.
        if let (Some(fig), true) = (me, alive) {
            let (x0, bw) = (14.0, ww - 28.0);
            let by = wh - 9.0;
            let part = |v: u8| bw * (f32::from(v) / 100.0).min(1.0);
            // (A barbarian's health is more than a hundred, Arena 23.)
            let full = f32::from(faction::full(c.faction()));
            let part_hp = |v: u8| bw * (f32::from(v) / full).min(1.0);
            f.rect(
                Rect::new(x0, by, bw, 5.0),
                2.5,
                Color::rgba(0x0E, 0x12, 0x1C, 0xB0),
            )?;
            let trail = c.trail(now, fig.hp);
            if trail > fig.hp {
                f.rect(
                    Rect::new(x0, by, part_hp(trail), 5.0),
                    2.5,
                    Color::rgba(0xFF, 0xE4, 0xD8, 0xE0),
                )?;
            }
            let col = if fig.hp < 30 {
                Color::rgb(0xF0, 0x3C, 0x2C)
            } else if fig.hp < 60 {
                Color::rgb(0xF2, 0xC2, 0x30)
            } else {
                Color::rgb(0x5C, 0xE0, 0x7A)
            };
            if fig.hp > 0 {
                f.rect(Rect::new(x0, by, part_hp(fig.hp), 5.0), 2.5, col)?;
            }
            if fig.armour > 0 {
                f.rect(
                    Rect::new(x0, by - 4.0, part(fig.armour), 2.0),
                    1.0,
                    Color::rgb(0x5A, 0x9C, 0xF0),
                )?;
            }
            let y = wh - 58.0;
            // The faction's ability over it (Arena 23): its key and name,
            // and a bar that fills as it is ready again.
            if let Some(ready) = c.ability_share(room) {
                let fac = usize::from(c.faction());
                let text = format!(
                    "{} – {}",
                    self.menu.keys.first(act::ABILITY),
                    ABILITIES[fac]
                );
                let r = Rect::new(14.0, y - 50.0, 250.0, 36.0);
                f.rect(r, 8.0, PANEL)?;
                f.text(28.0, r.y + 6.0, 0.0, self.s.read, &text)?;
                let bar = Rect::new(28.0, r.y + 28.0, 222.0, 3.0);
                f.rect(bar, 1.5, Color::rgba(0xFF, 0xFF, 0xFF, 0x30))?;
                let col = if ready >= 1.0 {
                    Color::rgb(0x7C, 0xD8, 0xF0)
                } else {
                    Color::rgb(0x8A, 0x90, 0x9C)
                };
                f.rect(Rect::new(bar.x, bar.y, bar.w * ready, 3.0), 1.5, col)?;
            }
            f.rect(Rect::new(14.0, y - 8.0, 250.0, 52.0), 8.0, PANEL)?;
            f.text(28.0, y, 0.0, self.s.big, &format!("+ {}", fig.hp))?;
            let helmet = fig.has(flag::HELMET);
            let armour = if helmet {
                format!("◆ {}", fig.armour)
            } else {
                format!("◇ {}", fig.armour)
            };
            f.text(140.0, y, 0.0, self.s.big, &armour)?;
            // The breath (Arena 20): a thin bar along the panel's foot,
            // shown while it is not whole or a sprint or slide goes on;
            // red when little is left.
            let m = c.my_motion(room);
            let breath = m.stamina_at(room);
            if breath < motion::STAMINA || m.sprint || m.sliding_at(room) {
                let part = breath as f32 / motion::STAMINA as f32;
                let (bx, bw) = (28.0, 222.0);
                f.rect(
                    Rect::new(bx, y + 37.0, bw, 3.0),
                    1.5,
                    Color::rgba(0xFF, 0xFF, 0xFF, 0x30),
                )?;
                let col = if breath < motion::START_BREATH {
                    Color::rgb(0xF0, 0x5A, 0x3C)
                } else {
                    Color::rgb(0xF4, 0xEC, 0xD8)
                };
                if breath > 0 {
                    f.rect(Rect::new(bx, y + 37.0, bw * part, 3.0), 1.5, col)?;
                }
            }
            let wid = c.weapon();
            let (mag, spare) = c.rounds();
            let wpn = weapons::get(wid);
            // (Wide enough for the longest weapon's name on one line.)
            let x = ww - 300.0;
            f.rect(Rect::new(x, y - 8.0, 286.0, 52.0), 8.0, PANEL)?;
            if c.riding() && c.on_skis(c.hand) {
                // On skis (Arena 30; in a race on them, Arena 33).
                f.text(x + 14.0, y, 0.0, self.s.big, "åker")?;
                f.text(x + 150.0, y + 10.0, 130.0, self.s.small, "Skidor")?;
            } else if c.riding() {
                f.text(x + 14.0, y, 0.0, self.s.big, "cyklar")?;
                f.text(x + 150.0, y + 10.0, 130.0, self.s.small, "Cykel")?;
            } else if c.nade_in_hand() == Some(nade::MINE) {
                // A mine is laid, not thrown, and the panel says how many
                // are left (Arena 24).
                f.text(x + 14.0, y, 0.0, self.s.big, "lägg")?;
                let left = format!("Landmina · {} kvar", c.mines_carried());
                f.text(x + 150.0, y + 10.0, 130.0, self.s.small, &left)?;
            } else if let Some(k) = c.nade_in_hand() {
                f.text(x + 14.0, y, 0.0, self.s.big, "kasta")?;
                f.text(
                    x + 150.0,
                    y + 10.0,
                    130.0,
                    self.s.small,
                    shop::GROUPS[4].1[usize::from(k)].name,
                )?;
            } else {
                // The weapon's name after its rounds, however many digits
                // they have.
                let mut name_x = x + 150.0;
                if wpn.magazine > 0 {
                    let reloading = room < c.reload_until;
                    let text = if reloading {
                        String::from("laddar …")
                    } else {
                        format!("{mag} / {spare}")
                    };
                    f.text(x + 14.0, y, 0.0, self.s.big, &text)?;
                    let tw = text_measure(self.s.big, 0.0, &text)?.w;
                    name_x = name_x.max(x + 14.0 + tw + 10.0);
                }
                let name = if c.hand == weapons::C4_HAND {
                    "Sprängdeg"
                } else if wid == weapons::KNIFE {
                    weapons::blade::NAMES[usize::from(fig.blade).min(weapons::blade::KINDS - 1)]
                } else {
                    wpn.name
                };
                f.text(name_x, y + 10.0, x + 280.0 - name_x, self.s.small, name)?;
            }
            // A weapon on the ground where the figure stands, of a slot it
            // has one in: the key that takes it for that one.
            // One the player dropped and stands on is not taken by itself:
            // the key takes it up again.
            let near = c
                .drop_near(now)
                .filter(|&(k, empty)| !empty || c.world.drops[k].by == c.you);
            if let Some((k, empty)) = near {
                let d = c.world.drops[k];
                let text = format!(
                    "{} – {} {}",
                    self.menu.keys.first(act::USE),
                    if empty { "ta upp" } else { "byt till" },
                    weapons::get(d.weapon).name
                );
                let size = text_measure(self.s.read, 0.0, &text)?;
                let r = Rect::new((ww - size.w) / 2.0 - 14.0, wh * 0.62, size.w + 28.0, 32.0);
                f.rect(r, 8.0, PANEL)?;
                f.text(r.x + 14.0, r.y + 7.0, 0.0, self.s.read, &text)?;
            }
            // At a bike, the key that gets on it; on one, the key that
            // gets off (Arena 19).
            let bike = if near.is_some() {
                None
            } else if c.just_mounted(now) {
                Some("kliv av")
            } else {
                // (At a pair of skis, on the snow, Arena 30: granskning
                // 0108, fynd 3.)
                c.bike_near(now).map(|k| {
                    if c.world.drops[k].spare >= weapons::SKIS {
                        "åk skidor"
                    } else {
                        "cykla"
                    }
                })
            };
            // At a place for a barricade, the key that builds it; while it
            // is built, how far (Arena 22).
            let what = bike.or_else(|| {
                (near.is_none() && c.may_build()).then_some("håll för att barrikadera")
            });
            if let Some(what) = what {
                let text = format!("{} – {what}", self.menu.keys.first(act::USE));
                let size = text_measure(self.s.read, 0.0, &text)?;
                let r = Rect::new((ww - size.w) / 2.0 - 14.0, wh * 0.62, size.w + 28.0, 32.0);
                f.rect(r, 8.0, PANEL)?;
                f.text(r.x + 14.0, r.y + 7.0, 0.0, self.s.read, &text)?;
            }
            if let Some(done) = c.built_share(c.room_now(now)) {
                let text = "Barrikaderar";
                let size = text_measure(self.s.read, 0.0, text)?;
                let (bw, bh) = (240.0, 10.0);
                let r = Rect::new((ww - bw) / 2.0 - 14.0, wh * 0.62, bw + 28.0, 52.0);
                f.rect(r, 8.0, PANEL)?;
                f.text((ww - size.w) / 2.0, r.y + 6.0, 0.0, self.s.read, text)?;
                let bar = Rect::new((ww - bw) / 2.0, r.y + 34.0, bw, bh);
                f.rect(bar, 5.0, Color::rgba(0x20, 0x24, 0x2C, 0xF0))?;
                f.rect(
                    Rect::new(bar.x, bar.y, bw * done, bh),
                    5.0,
                    Color::rgba(0xE8, 0xB0, 0x48, 0xFF),
                )?;
            }
            // What the player carries, over the weapon: each weapon a
            // picture with its key, the one in hand lit; the grenades in
            // a row under them, each a picture with its key. Not under
            // the shop or the score table (granskning 0061, fynd 5).
            let table_up = ((self.locked || self.no_lock) && self.menu.keys.down(act::SCORES))
                || w.phase == Phase::MatchEnd;
            let carried = !self.shop && !table_up;
            let held = c.hand;
            let lit = Color::rgba(0x3A, 0x4C, 0x70, 0xF0);
            let (cw, row) = (176.0, 30.0);
            let cx = ww - 14.0 - cw;
            // The grenades carried, and after them the explosive, as the
            // number one past them (Arena 27).
            let mut nades: Vec<usize> = (0..nade::KINDS).filter(|&k| c.has_nade(k as u8)).collect();
            if c.world.mine.c4 > 0 {
                nades.push(nade::KINDS);
            }
            let mut slots: Vec<(u8, u8, u8)> = Vec::new();
            if fig.primary != weapons::NONE {
                slots.push((0, fig.primary, 0));
            }
            if fig.secondary != weapons::NONE {
                slots.push((1, fig.secondary, 0));
            }
            slots.push((2, weapons::KNIFE, fig.blade));
            let mut ry = y - 8.0 - 6.0 - if nades.is_empty() { 0.0 } else { row + 4.0 };
            // Each picture begins after its key's name, however long
            // ("Mus 5", "Mittenknappen"; granskning 0061, fynd 2).
            for &(slot, id, make) in slots.iter().rev().filter(|_| carried) {
                ry -= row;
                let r = Rect::new(cx, ry, cw, row - 4.0);
                f.rect(r, 6.0, if held == slot { lit } else { PANEL })?;
                let key = self.menu.keys.first(act::LONG + usize::from(slot));
                f.text(r.x + 8.0, r.y + 5.0, 0.0, self.s.small, &key)?;
                let pic = (8.0 + text_measure(self.s.small, 0.0, &key)?.w + 6.0).max(30.0);
                shop::picture(
                    f,
                    Rect::new(r.x + pic, r.y - 4.0, r.w - pic - 4.0, r.h + 8.0),
                    id,
                    make,
                )?;
            }
            if carried && !nades.is_empty() {
                let mut gx = ww - 14.0;
                let gy = y - 8.0 - 6.0 - row;
                for &k in nades.iter().rev() {
                    let c4 = k == nade::KINDS;
                    let key = self
                        .menu
                        .keys
                        .first(if c4 { act::C4 } else { act::nade(k as u8) });
                    let pic = (6.0 + text_measure(self.s.small, 0.0, &key)?.w + 4.0).max(24.0);
                    // The mines' with room for how many beside the
                    // picture (granskning 0100, fynd 9), and a chemist's
                    // two napalm (Arena 25).
                    let carried = if c4 { 1 } else { c.nades_carried(k as u8) };
                    let mines = k == usize::from(nade::MINE) || carried > 1;
                    let wide = pic + if mines { 40.0 } else { 28.0 };
                    gx -= wide + 4.0;
                    let r = Rect::new(gx + 4.0, gy, wide, row - 4.0);
                    let in_hand = if c4 {
                        c.hand == arena_rules::weapons::C4_HAND
                    } else {
                        c.nade_in_hand() == Some(k as u8)
                    };
                    f.rect(r, 6.0, if in_hand { lit } else { PANEL })?;
                    f.text(r.x + 6.0, r.y + 5.0, 0.0, self.s.small, &key)?;
                    let pic_at = Rect::new(r.x + pic, r.y + 2.0, 22.0, r.h - 4.0);
                    if c4 {
                        icons::c4(f, pic_at)?;
                    } else {
                        icons::nade(f, pic_at, k as u8)?;
                    }
                    // How many mines (Arena 24), beside the picture.
                    if mines {
                        let n = format!("{carried}");
                        f.text(r.x + pic + 24.0, r.y + 5.0, 0.0, self.s.small, &n)?;
                    }
                }
            }
        }

        // A line in the middle: the round's start, its end, being out.
        let mut lines: Vec<String> = Vec::new();
        if c.race() {
            self.race_lines(room, &mut lines);
        } else if w.phase == Phase::Freeze {
            let left = ((w.phase_end - room).max(0) + 999) / 1000;
            lines.push(format!("Rundan börjar om {left}"));
            // Who is who this match (Arena 23).
            if let Some(f) = me {
                let (ours, theirs) = (c.faction_of_team(f.team()), c.faction_of_team(1 - f.team()));
                if ours != faction::NONE && theirs != faction::NONE {
                    lines.push(format!(
                        "Ni är {} – mot {}",
                        FACTIONS[usize::from(ours)],
                        FACTIONS[usize::from(theirs)]
                    ));
                }
            }
        }
        let followed = c.followed();
        let flag_game = w.setup.mode == mode::FLAG;
        if let Some((text, _)) = &c.message {
            lines.push(text.clone());
        }
        if flag_game && w.phase == Phase::Play {
            // The game of the flag (Arena 26): when the player comes back,
            // under who put it out (granskning 0103, fynd 5); and who has
            // the flag, when nothing else is said.
            let by = usize::from(w.flag.by);
            if me.is_some_and(|f| !f.alive()) && w.back_at != i64::MAX {
                let left = ((w.back_at - room).max(0) + 999) / 1000;
                lines.push(format!("Tillbaka vid din start om {left}"));
            } else if c.message.is_some() {
            } else if by == usize::from(c.you) {
                lines.push(String::from("Du har flaggan – bär hem den till din start"));
            } else if let Some(g) = w.fig.get(by).filter(|g| g.present) {
                lines.push(format!("{} har flaggan", g.name()));
            }
        } else if c.message.is_some() {
        } else if me.is_some_and(|f| !f.alive()) && w.phase == Phase::Play && followed.is_none() {
            lines.push(String::from("Du är ute tills nästa runda"));
        }
        if now - self.sense_at < 1_500 {
            lines.push(format!("Musens känslighet {}", self.menu.sense_shown()));
        }
        // After the client's warning that a frame took longer than it may:
        // said once, small, while the page draws less and builds nothing.
        if now < self.spare_until {
            let text = "Datorn hann inte med en bild – ritar enklare en stund";
            let size = text_measure(self.s.small, 0.0, text)?;
            // Under the zones' panel when that is up (granskning 0061,
            // fynd 4).
            let top = if zones { 120.0 } else { 72.0 };
            let r = Rect::new((ww - size.w) / 2.0 - 10.0, top, size.w + 20.0, 24.0);
            f.rect(r, 6.0, PANEL)?;
            f.text(r.x + 10.0, r.y + 4.0, 0.0, self.s.small, text)?;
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

        // While out: whom the eye follows, and what the player can do.
        if let Some(j) = followed {
            let fig = &w.fig[j];
            let bot = three::is_bot(c, j);
            let who = if bot {
                format!("{} (bot)", fig.name())
            } else {
                String::from(fig.name())
            };
            // The one who put the player out is followed first, for a while.
            // (Where everyone is on their own, a team is no more than the
            // slot's parity: granskning 0097, fynd 6.)
            let foe =
                c.world.setup.mode == mode::LAST || me.is_some_and(|m| m.team() != fig.team());
            let name = if c.killer.0 == j as u8 && foe {
                format!("Slog ut dig: {who} · {} hp", fig.hp)
            } else {
                format!("Följer {who} · {} hp", fig.hp)
            };
            let k = &self.menu.keys;
            let hint = if c.may_take_over().is_some() {
                format!(
                    "{}: ta över boten · {} / {}: byt",
                    k.first(act::USE),
                    k.first(act::FIRE),
                    k.first(act::AIM)
                )
            } else {
                format!(
                    "{} / {}: byt vem du följer",
                    k.first(act::FIRE),
                    k.first(act::AIM)
                )
            };
            let pw = (text_measure(self.s.read, 0.0, &hint)?.w + 40.0).max(300.0);
            let r = Rect::new((ww - pw) / 2.0, wh - 92.0, pw, 62.0);
            f.rect(r, 10.0, PANEL)?;
            f.text_centred(
                Rect::new(r.x, r.y + 8.0, pw, 24.0),
                team_style(&self.s, fig.team()),
                &name,
            )?;
            f.text_centred(Rect::new(r.x, r.y + 36.0, pw, 20.0), self.s.dim, &hint)?;
        }
        // A grenade held back: how hard it will go.
        if let (Some(part), true) = (c.charge(now), alive) {
            let bw = 160.0;
            let r = Rect::new((ww - bw) / 2.0, wh / 2.0 + 40.0, bw, 10.0);
            f.rect(r.inset(-3.0), 6.0, PANEL)?;
            f.rect(r, 5.0, Color::rgba(0xFF, 0xFF, 0xFF, 0x30))?;
            f.rect(
                Rect::new(r.x, r.y, (r.w * part).max(6.0), r.h),
                5.0,
                Color::rgb(0xFF, 0xB0, 0x30),
            )?;
        }
        // The end of a round: its most valuable player, and what the
        // player did in it.
        let held_tab = (self.locked || self.no_lock) && self.menu.keys.down(act::SCORES);
        if w.phase == Phase::RoundEnd && !self.shop && !held_tab {
            self.round_said(f, ww, wh)?;
        }

        // The score table while Tab is held, at the end of a round, and
        // while out.
        // (At the end of a round its summary is up instead: who was best
        // and what the player did. The whole table is a key away.)
        let table = ((self.locked || self.no_lock) && self.menu.keys.down(act::SCORES))
            || w.phase == Phase::MatchEnd
            || (!alive
                && w.phase == Phase::Play
                && followed.is_none()
                && w.setup.mode != mode::FLAG);
        if self.shop {
            self.shop_panel(f)?;
            if self.locked {
                // The page's own pointer over the shop.
                let (x, y) = self.cursor;
                let mut p = Path::new();
                p.move_to(x, y)
                    .line_to(x, y + 18.0)
                    .line_to(x + 5.0, y + 13.5)
                    .line_to(x + 9.0, y + 21.0)
                    .line_to(x + 12.0, y + 19.5)
                    .line_to(x + 8.0, y + 12.5)
                    .line_to(x + 14.0, y + 12.0)
                    .close();
                f.path(&p, Color::rgb(0xFF, 0xFF, 0xFF), 0.0)?;
                f.path(&p, Color::rgb(0x10, 0x10, 0x10), 1.2)?;
            }
        } else if table {
            self.table(f, ww, wh)?;
        }

        // Not locked, and no menu up: how to get back in.
        if !self.locked && !self.no_lock && !self.shop && !self.paused {
            let pw = 300.0;
            let r = Rect::new((ww - pw) / 2.0, wh * 0.62, pw, 38.0);
            f.rect(r, 10.0, PANEL)?;
            f.text_centred(
                Rect::new(r.x, r.y + 8.0, pw, 22.0),
                self.s.read,
                "Klicka för att spela",
            )?;
        }
        Ok(())
    }

    /// The zone game's part of the screen, under the rounds and the
    /// time: what the player's team is to do, and how long each zone
    /// has been held of what wins the round.
    #[inline(never)]
    fn zones(&self, f: &mut Frame, ww: f32, now: i64) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let Some(me) = c.me() else {
            return Ok(());
        };
        let attacking = me.team() == w.attack;
        let pw = 340.0;
        let x = (ww - pw) / 2.0;
        f.rect(Rect::new(x, 62.0, pw, 52.0), 10.0, PANEL)?;
        f.text_centred(
            Rect::new(x, 65.0, pw, 18.0),
            team_style(&self.s, me.team()),
            if attacking {
                "Anfall: ta en zon och håll den i 25 s"
            } else {
                "Försvar: håll dem borta från zonerna"
            },
        )?;
        let most = HOLD as f32 / 1000.0;
        for k in 0..2 {
            let held = c.zone_held(k, now);
            let bx = x + 24.0 + k as f32 * 156.0;
            f.text(bx, 87.0, 0.0, self.s.small, ["A", "B"][k])?;
            let bar = Rect::new(bx + 18.0, 93.0, 82.0, 8.0);
            f.rect(bar, 4.0, Color::rgba(0xFF, 0xFF, 0xFF, 0x30))?;
            if held > 0.0 {
                let col = if w.zone_up[k] {
                    Color::rgb(0xFF, 0xB0, 0x30)
                } else {
                    Color::rgb(0xB8, 0xC0, 0xD4)
                };
                f.rect(
                    Rect::new(bar.x, bar.y, (bar.w * held / most).max(4.0), bar.h),
                    4.0,
                    col,
                )?;
            }
            f.text(
                bx + 106.0,
                87.0,
                0.0,
                self.s.dim,
                &format!("{}", held as i32),
            )?;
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
        // In the game of the flag nobody is out for long: what wins the
        // match instead (Arena 26).
        let flag = w.setup.mode == mode::FLAG;
        let under = |team: u8| {
            if flag {
                format!("av {}", arena_rules::flag::WIN)
            } else {
                format!("{} kvar", standing(team))
            }
        };
        f.text_centred(Rect::new(x, 38.0, 100.0, 16.0), self.s.dim, &under(0))?;
        f.text_centred(
            Rect::new(x + 100.0, 38.0, 100.0, 16.0),
            self.s.dim,
            three::map_name(&self.client),
        )?;
        f.text_centred(
            Rect::new(x + 200.0, 38.0, 100.0, 16.0),
            self.s.dim,
            &under(1),
        )?;
        Ok(())
    }

    /// Where everyone is on their own: a map of the ground top left, with
    /// the buildings, the ring as it is now and as it will close to, and
    /// the player; top middle how many stand, when the ring next closes or
    /// stops and how many the player has put out; and, outside the ring,
    /// a warning at the edge of the screen and which way the ring is.
    fn alone_hud(
        &self,
        f: &mut Frame,
        ww: f32,
        wh: f32,
        room: i64,
        now: i64,
    ) -> Result<(), VyError> {
        use arena_rules::storm::Doing;
        let c = &self.client;
        let w = &c.world;
        self.corner_map(f, ww, 8.0, room, now)?;

        // How many stand, the ring's time, and the player's own count.
        let standing = w.fig.iter().filter(|g| g.present && g.alive()).count();
        let (time, caption) = match (w.phase, w.storm.doing(room)) {
            (Phase::Play, Doing::Stands(_, until)) => (until - room, "ringen krymper om"),
            (Phase::Play, Doing::Closes(_, until)) => (until - room, "ringen krymper"),
            (Phase::Freeze, _) => ((w.phase_end - room).max(0), "börjar om"),
            // Between two games: when the next begins.
            (Phase::RoundEnd, _) => (
                (w.phase_end - room).max(0) + arena_rules::MATCH_END,
                "nästa spel om",
            ),
            (Phase::MatchEnd, _) => ((w.phase_end - room).max(0), "nästa spel om"),
            _ => (0, "ingen ring kvar"),
        };
        let secs = (time.max(0) + 999) / 1000;
        let pw = 300.0;
        let x = (ww - pw) / 2.0;
        f.rect(Rect::new(x, 8.0, pw, 50.0), 10.0, PANEL)?;
        f.text_centred(
            Rect::new(x, 10.0, 100.0, 30.0),
            self.s.team_big[1],
            &format!("{standing}"),
        )?;
        f.text_centred(Rect::new(x, 38.0, 100.0, 16.0), self.s.dim, "kvar")?;
        f.text_centred(
            Rect::new(x + 100.0, 10.0, 100.0, 30.0),
            self.s.mid,
            &format!("{}:{:02}", secs / 60, secs % 60),
        )?;
        f.text_centred(Rect::new(x + 100.0, 38.0, 100.0, 16.0), self.s.dim, caption)?;
        let kills = c.me().map_or(0, |m| m.kills);
        f.text_centred(
            Rect::new(x + 200.0, 10.0, 100.0, 30.0),
            self.s.team_big[0],
            &format!("{kills}"),
        )?;
        f.text_centred(
            Rect::new(x + 200.0, 38.0, 100.0, 16.0),
            self.s.dim,
            "utslagna",
        )?;

        // Outside the ring: the edge of the screen glows and a line says
        // so, with the way to the ring and how far it is.
        if c.alive() && w.phase == Phase::Play {
            let me = c.my_body(room);
            if w.storm.outside(room, me.p) {
                let (mid, r) = w.storm.ring(room);
                let far =
                    arena_rules::geo::isqrt(arena_rules::geo::dist2(me.p, mid)) - i64::from(r);
                let glow = Color::rgba(0x9A, 0x40, 0xFF, 0x50);
                let t = 14.0;
                f.rect(Rect::new(0.0, 0.0, ww, t), 0.0, glow)?;
                f.rect(Rect::new(0.0, wh - t, ww, t), 0.0, glow)?;
                f.rect(Rect::new(0.0, t, t, wh - 2.0 * t), 0.0, glow)?;
                f.rect(Rect::new(ww - t, t, t, wh - 2.0 * t), 0.0, glow)?;
                let to_mid =
                    arena_rules::trig::yaw_of(i64::from(mid.0 - me.p.0), i64::from(mid.1 - me.p.1));
                let rel = to_mid.wrapping_sub(c.yaw as u16) as i16;
                let a = f32::from(rel) / 32_768.0 * core::f32::consts::PI;
                let (cx, cy) = (ww / 2.0, wh * 0.26 + 96.0);
                let r = Rect::new(cx - 170.0, cy - 18.0, 340.0, 36.0);
                f.rect(r, 8.0, PANEL)?;
                f.text_centred(
                    Rect::new(r.x + 34.0, r.y + 8.0, r.w - 40.0, 20.0),
                    self.s.read,
                    &format!(
                        "Utanför ringen – {} m in",
                        (far / i64::from(arena_rules::geo::M)).max(1)
                    ),
                )?;
                // An arrow the way the ring is, as the eye looks.
                let (ax, ay) = (r.x + 22.0, cy);
                let (sx, sy) = (libm::sinf(a), -libm::cosf(a));
                let mut p = Path::new();
                p.move_to(ax + sx * 10.0, ay + sy * 10.0)
                    .line_to(ax - sx * 7.0 - sy * 7.0, ay - sy * 7.0 + sx * 7.0)
                    .line_to(ax - sx * 7.0 + sy * 7.0, ay - sy * 7.0 - sx * 7.0)
                    .close();
                f.path(&p, Color::rgb(0xC8, 0x8C, 0xFF), 0.0)?;
            }
        }
        Ok(())
    }

    /// The map in the corner, `top` from the window's top: the ground's
    /// paving, roofs, rocks and containers (and on the maps of the two
    /// teams their walls), the ring where everyone is on their own, the
    /// zones where they are played, the player's team, those of the
    /// other that the team sees ([`client::Client::seen`]), and the
    /// player (or the one followed) as an arrow the way it looks.
    fn corner_map(
        &self,
        f: &mut Frame,
        ww: f32,
        top: f32,
        room: i64,
        now: i64,
    ) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let map = c.map();
        let alone = w.setup.mode == mode::LAST;
        let play = matches!(w.phase, Phase::Play | Phase::RoundEnd);
        let side = (ww * 0.17).clamp(120.0, 190.0);
        let mapr = Rect::new(8.0, top, side, side);
        f.rect(
            Rect::new(4.0, top - 4.0, side + 8.0, side + 8.0),
            8.0,
            PANEL,
        )?;
        // The floor, as its theme lays it.
        let floor = match map.theme {
            2 | 5 => Color::rgb(0x7E, 0x70, 0x56),
            6 | 7 => Color::rgb(0x3E, 0x52, 0x34),
            9 => Color::rgb(0x4A, 0x3E, 0x2E),
            10 => Color::rgb(0xB8, 0xC0, 0xCC),
            // The sea (Arena 31).
            11 => Color::rgb(0x2C, 0x56, 0x66),
            1 | 4 | 8 => Color::rgb(0x56, 0x54, 0x50),
            _ => Color::rgb(0x46, 0x4A, 0x50),
        };
        f.rect(mapr, 0.0, floor)?;
        let (hx, hy) = (map.hx as f32, map.hy as f32);
        let to = |x: i32, y: i32| {
            (
                mapr.x + (x as f32 + hx) / (2.0 * hx) * side,
                mapr.y + (hy - y as f32) / (2.0 * hy) * side,
            )
        };
        f.clip_push(mapr, 0.0)?;
        use arena_rules::maps::look;
        let m = arena_rules::geo::M;
        // What is gone is not drawn: a door broken, a barricade not built
        // (granskning 0095, fynd 5).
        let ground = c.ground();
        for (k, s) in map.solids.iter().enumerate() {
            if !ground.present(k) {
                continue;
            }
            let col = match s.look {
                look::PAVING if s.z1 < m / 4 => Color::rgb(0x9C, 0x96, 0x88),
                // What is walked on higher up, a ramp to it, and a deck
                // over a way: paler the higher it is.
                look::PAVING | look::RAMP_PX..=look::RAMP_NY
                    if s.z1 - s.z0 < m / 2 || look::ramp(s.look).is_some() =>
                {
                    let up = (s.z1 / (m / 4)).min(20) as u8;
                    Color::rgb(0x8E + 2 * up, 0x8A + 2 * up, 0x80 + 2 * up)
                }
                look::ROOF | look::METAL
                    if s.z0 >= 2 * m
                        && (s.x1 - s.x0) as i64 * (s.y1 - s.y0) as i64
                            > 9 * i64::from(m).pow(2) =>
                {
                    Color::rgb(0x5A, 0x5E, 0x66)
                }
                look::ROCK if s.z0 == 0 => Color::rgb(0x84, 0x80, 0x78),
                // The jungle's thick, and its water (Arena 29).
                look::JUNGLE => Color::rgb(0x1E, 0x3A, 0x22),
                look::WATER => Color::rgb(0x2E, 0x52, 0x4E),
                // The mountain's ice, and its snow and rock piled up: paler
                // the higher, as the town's height (Arena 30).
                look::ICE => Color::rgb(0x8C, 0xA8, 0xBC),
                // Its thickets of firs: darker on the ground below.
                look::FIRS => {
                    let up = (s.z0 / m).min(8) as u8;
                    Color::rgb(0x1C + 3 * up, 0x36 + 4 * up, 0x26 + 3 * up)
                }
                // The archipelago's pines; its crags and cairns, which
                // nobody stands on, dark; its granite paler the higher; its
                // jetty, stairs and floors of boards brown; and its red
                // boards (Arena 31, granskning 0110, fynd 5).
                look::PINES => Color::rgb(0x22, 0x3C, 0x28),
                look::GRANITE
                    if s.z1 > 3 * m
                        || (s.z1 > 2 * m && (s.x1 - s.x0).max(s.y1 - s.y0) <= 2 * m) =>
                {
                    Color::rgb(0x5C, 0x54, 0x50)
                }
                look::WOOD if map.theme == arena_rules::maps::SEA_THEME && s.z1 <= 3 * m => {
                    Color::rgb(0xA8, 0x84, 0x58)
                }
                look::GRANITE => {
                    let up = (s.z1 / (m / 4)).min(12) as u8;
                    Color::rgb(0x80 + 4 * up, 0x74 + 4 * up, 0x70 + 4 * up)
                }
                look::FALU if s.z0 > m / 2 || s.z1 - s.z0 > m => Color::rgb(0x96, 0x30, 0x26),
                look::SNOW | look::ROCK if s.z1 - s.z0 >= 3 * m => {
                    let up = (s.z1 / m).min(10) as u8;
                    Color::rgb(0x70 + 6 * up, 0x76 + 6 * up, 0x84 + 6 * up)
                }
                look::CONTAINER_BLUE | look::CONTAINER_RED | look::CONTAINER_GREEN => {
                    Color::rgb(0x74, 0x6A, 0x5C)
                }
                look::CRATE if !alone && s.z1 >= m / 2 => Color::rgb(0x8A, 0x6C, 0x48),
                // On the maps of the two teams their walls too: what
                // stands from the ground to above a head.
                _ if !alone && s.z0 < m / 2 && s.z1 >= 2 * m => Color::rgb(0x2A, 0x2C, 0x30),
                _ => continue,
            };
            let (x0, y0) = to(s.x0, s.y1);
            let (x1, y1) = to(s.x1, s.y0);
            f.rect(
                Rect::new(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0)),
                0.0,
                col,
            )?;
        }
        if play && alone {
            let scale = side / (2.0 * hx);
            let circle = |f: &mut Frame, mid: (i32, i32), r: i32, col: Color, width: f32| {
                let (cx, cy) = to(mid.0, mid.1);
                let r = r as f32 * scale;
                let mut p = Path::new();
                let n = 48;
                for k in 0..=n {
                    let a = k as f32 / n as f32 * core::f32::consts::TAU;
                    let (x, y) = (cx + r * libm::sinf(a), cy + r * libm::cosf(a));
                    if k == 0 {
                        p.move_to(x, y);
                    } else {
                        p.line_to(x, y);
                    }
                }
                f.path(&p, col, width)
            };
            let (next_mid, next_r) = w.storm.next(room);
            let (mid, r) = w.storm.ring(room);
            if next_r > 0 {
                circle(f, next_mid, next_r, Color::rgb(0xF4, 0xF4, 0xF0), 1.2)?;
            }
            if r > 0 {
                circle(f, mid, r, Color::rgb(0xB8, 0x6C, 0xFF), 2.2)?;
            }
        }
        // The zones, by their letters.
        if map.plays(mode::ZONES) && w.setup.mode == mode::ZONES {
            for (k, z) in map.zones.iter().enumerate() {
                let (zx, zy) = to(z.0, z.1);
                f.rect(Rect::new(zx - 7.0, zy - 7.0, 14.0, 14.0), 3.0, PANEL)?;
                f.text_centred(
                    Rect::new(zx - 7.0, zy - 8.0, 14.0, 16.0),
                    self.s.dim,
                    if k == 0 { "A" } else { "B" },
                )?;
            }
        }
        // The flag (Arena 26): where it stands or lies, or with the one
        // who carries it.
        if w.setup.mode == mode::FLAG {
            let by = usize::from(w.flag.by);
            let p = if w.fig.get(by).is_some_and(|g| g.present) {
                c.course_body(by, room).p
            } else {
                (w.flag.p.0, w.flag.p.1)
            };
            let (x, y) = to(p.0, p.1);
            f.rect(
                Rect::new(x - 1.0, y - 9.0, 2.0, 12.0),
                0.0,
                Color::rgb(0x10, 0x10, 0x12),
            )?;
            f.rect(Rect::new(x + 1.0, y - 9.0, 8.0, 6.0), 1.0, FLAG_COLOUR)?;
        }
        // The team, and those of the other team it sees.
        let who = c.followed().unwrap_or(usize::from(c.you));
        if !alone {
            let mine = c.me().map(|g| g.team());
            for i in 0..arena_rules::SLOTS {
                let g = &w.fig[i];
                if i == who || !(g.present && g.alive()) {
                    continue;
                }
                let ours = Some(g.team()) == mine;
                if !ours && !c.seen(i, now) {
                    continue;
                }
                let b = c.course_body(i, room);
                let (x, y) = to(b.p.0, b.p.1);
                let r = if ours { 3.5 } else { 4.0 };
                f.rect(
                    Rect::new(x - r - 1.0, y - r - 1.0, 2.0 * r + 2.0, 2.0 * r + 2.0),
                    r + 1.0,
                    Color::rgb(0x10, 0x10, 0x12),
                )?;
                f.rect(
                    Rect::new(x - r, y - r, 2.0 * r, 2.0 * r),
                    r,
                    crate::three::team_colour(g.team()),
                )?;
            }
        }
        // The player, an arrow the way the eye looks; or the one followed.
        if who < arena_rules::SLOTS && w.fig[who].present {
            let b = c.course_body(who, room);
            let (px, py) = to(b.p.0, b.p.1);
            let yaw = if who == usize::from(c.you) {
                c.yaw as u16
            } else {
                w.fig[who].yaw
            };
            let (fx, fy) = arena_rules::trig::flat(yaw);
            let one = arena_rules::trig::ONE as f32;
            let (dx, dy) = (fx as f32 / one, -(fy as f32) / one);
            let mut p = Path::new();
            p.move_to(px + dx * 7.0, py + dy * 7.0)
                .line_to(px - dx * 4.0 - dy * 4.0, py - dy * 4.0 + dx * 4.0)
                .line_to(px - dx * 4.0 + dy * 4.0, py - dy * 4.0 - dx * 4.0)
                .close();
            f.path(&p, Color::rgb(0xFF, 0xE0, 0x60), 0.0)?;
        }
        f.clip_pop()?;
        Ok(())
    }

    /// At the end of a round: who was its most valuable player and why,
    /// and what the player did, in the round and in the match. Where
    /// everyone is on their own: who is the last one standing.
    fn round_said(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let mut lines: Vec<(String, StyleId)> = Vec::new();
        if w.setup.mode == mode::LAST {
            if let Some(k) = c.mvp {
                let fig = &w.fig[usize::from(k)];
                let head = if k == c.you {
                    String::from("★ Du är sist kvar!")
                } else {
                    format!("★ Sist kvar: {}", fig.name())
                };
                lines.push((head, self.s.read));
                lines.push((
                    format!("{} utslagna · {} skada", fig.kills, fig.dmg_match),
                    self.s.small,
                ));
            }
            if let Some(me) = c.me().filter(|_| Some(c.you) != c.mvp) {
                lines.push((
                    format!("Du: {} utslagna · {} skada", me.kills, me.dmg_match),
                    self.s.read,
                ));
            }
        } else if let Some(k) = c.mvp {
            let fig = &w.fig[usize::from(k)];
            let star = if k == c.you {
                "Du är rundans MVP"
            } else {
                "Rundans MVP"
            };
            lines.push((
                format!("★ {star}: {}", fig.name()),
                team_style(&self.s, fig.team()),
            ));
            lines.push((
                format!(
                    "{} skada · {} utslagna i rundan",
                    fig.dmg_round, fig.kills_round
                ),
                self.s.small,
            ));
        }
        if let Some(me) = c.me() {
            lines.push((
                format!(
                    "Din skada: {} i rundan, {} i matchen",
                    me.dmg_round, me.dmg_match
                ),
                self.s.read,
            ));
        }
        if lines.is_empty() {
            return Ok(());
        }
        let pw = 380.0f32.min(ww - 24.0);
        let ph = 16.0 + lines.len() as f32 * 26.0;
        let r = Rect::new((ww - pw) / 2.0, wh * 0.26 + 48.0, pw, ph);
        f.rect(r, 0.0, PLATE)?;
        for (k, (text, style)) in lines.iter().enumerate() {
            f.text_centred(
                Rect::new(r.x, r.y + 10.0 + k as f32 * 26.0, pw, 22.0),
                *style,
                text,
            )?;
        }
        Ok(())
    }

    /// What a line of the feed shows, left to right: who put out (and
    /// whether it was blinded), who helped and how, the weapon and how it
    /// went, who was put out (and whether it was blinded). One who both
    /// took the health and blinded is named once, by the blinding
    /// (granskning 0057, fynd 5).
    fn feed_bits<'a>(
        &self,
        line: &'a client::Feed,
        map: &arena_rules::maps::Map,
    ) -> Vec<FeedBit<'a>> {
        use arena_rules::out;
        use icons::Mark;
        let by = team_style(&self.s, line.by_team);
        let out_style = team_style(&self.s, line.out_team);
        let mut bits: Vec<FeedBit> = Vec::new();
        // (Nobody, for one the ring put out.)
        if !line.by.is_empty() {
            bits.push(FeedBit::Text(by, &line.by));
        }
        if line.how & out::BLIND_BY != 0 {
            bits.push(FeedBit::Gap(3.0));
            bits.push(FeedBit::Mark(Mark::Blind));
        }
        let assist = line
            .assist
            .as_ref()
            .filter(|a| Some(*a) != line.flash.as_ref());
        for (helper, blinded) in [(assist, false), (line.flash.as_ref(), true)] {
            if let Some((name, team)) = helper {
                bits.push(FeedBit::Text(self.s.small, " + "));
                if blinded {
                    bits.push(FeedBit::Mark(Mark::Blind));
                    bits.push(FeedBit::Gap(2.0));
                }
                bits.push(FeedBit::Text(team_style(&self.s, *team), name));
            }
        }
        bits.push(FeedBit::Gap(10.0));
        bits.push(FeedBit::Text(
            self.s.small,
            three::weapon_name_on(line.weapon, map),
        ));
        for m in icons::of_how(line.how) {
            bits.push(FeedBit::Gap(4.0));
            bits.push(FeedBit::Mark(m));
        }
        bits.push(FeedBit::Gap(10.0));
        if line.how & out::BLIND_OUT != 0 {
            bits.push(FeedBit::Mark(Mark::Blind));
            bits.push(FeedBit::Gap(3.0));
        }
        bits.push(FeedBit::Text(out_style, &line.out));
        bits
    }

    /// The table where everyone is on their own: one list, those who stand
    /// first, by how many they have put out; with how many games of this
    /// room each has won.
    fn table_alone(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let pw = (ww - 40.0).min(720.0);
        let mut figs: Vec<(usize, &wire::FigureView)> = w
            .fig
            .iter()
            .enumerate()
            .filter(|(_, f)| f.present)
            .collect();
        figs.sort_by_key(|(_, f)| {
            (
                core::cmp::Reverse(f.alive()),
                core::cmp::Reverse(f.kills),
                core::cmp::Reverse(f.dmg_match),
            )
        });
        let ph = 120.0 + figs.len() as f32 * 24.0;
        let panel = Rect::new((ww - pw) / 2.0, ((wh - ph) / 2.0).max(8.0), pw, ph);
        f.rect(panel, 0.0, PLATE)?;
        let standing = figs.iter().filter(|(_, f)| f.alive()).count();
        f.text_centred(
            Rect::new(panel.x, panel.y + 10.0, pw, 28.0),
            self.s.mid,
            &format!(
                "{} – var och en för sig, {standing} står kvar",
                three::map_name(c)
            ),
        )?;
        let heads = ["segrar", "skada", "assist", "slog ut", ""];
        let mut at = [0.0f32; 5];
        let mut right = panel.x + pw - 14.0;
        for (k, head) in heads.iter().enumerate() {
            right -= text_measure(self.s.dim, 0.0, head)?.w.max(52.0) + 16.0;
            at[k] = right;
        }
        let mut y = panel.y + 52.0;
        for (k, head) in heads.iter().enumerate() {
            f.text(at[k], y, 0.0, self.s.dim, head)?;
        }
        y += 26.0;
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
            f.text(panel.x + 34.0, y, at[4] - panel.x - 44.0, style, &name)?;
            let cells = [
                format!("{}", fig.mvps),
                format!("{}", fig.dmg_match),
                format!("{}", fig.assists),
                format!("{}", fig.kills),
                String::from(if fig.alive() { "" } else { "ute" }),
            ];
            for (k, cell) in cells.iter().enumerate() {
                f.text(at[k], y, 0.0, style, cell)?;
            }
            y += 24.0;
        }
        Ok(())
    }

    /// One line of the feed, its right edge 14 from the window's and its
    /// text's top at `y`. A line that concerns the player has a frame.
    fn feed_line(
        &self,
        f: &mut Frame,
        bits: &[FeedBit],
        mine: bool,
        ww: f32,
        y: f32,
    ) -> Result<(), VyError> {
        let total = feed_width(bits)?;
        let x0 = ww - total - 14.0;
        let panel = Rect::new(x0, y - 3.0, total, 24.0);
        if mine {
            f.rect(
                Rect::new(panel.x - 2.0, panel.y - 2.0, panel.w + 4.0, panel.h + 4.0),
                6.0,
                Color::rgb(0xC8, 0x3C, 0x34),
            )?;
        }
        f.rect(panel, 5.0, PANEL)?;
        let mut x = x0 + 8.0;
        for bit in bits {
            match bit {
                FeedBit::Text(style, t) => x += f.text(x, y, 0.0, *style, t)?.w,
                FeedBit::Mark(m) => {
                    icons::draw(f, *m, x, y + 1.0)?;
                    x += icons::SIZE;
                }
                FeedBit::Gap(g) => x += *g,
            }
        }
        Ok(())
    }

    fn table(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        if w.setup.mode == mode::LAST {
            return self.table_alone(f, ww, wh);
        }
        if c.race() {
            return self.table_race(f, ww, wh);
        }
        let pw = (ww - 40.0).min(880.0);
        let rows = 5.0;
        let ph = 146.0 + 2.0 * rows * 24.0;
        let panel = Rect::new((ww - pw) / 2.0, (wh - ph) / 2.0, pw, ph);
        f.rect(panel, 0.0, PLATE)?;
        f.text_centred(
            Rect::new(panel.x, panel.y + 10.0, pw, 28.0),
            self.s.mid,
            &format!(
                "{} – först till {} rundor, runda {}",
                three::map_name(c),
                if w.setup.mode == mode::FLAG {
                    arena_rules::flag::WIN
                } else {
                    WIN
                },
                w.round
            ),
        )?;
        // The columns, from the right: money (the player's own team
        // only), the rounds the player was most valuable in, the damage
        // its grenades did in the match, the damage in the match and in
        // the round, how many times it was put out, how many it helped
        // put out, and how many it put out.
        let heads = [
            "pengar",
            "MVP",
            "granatskada",
            "matchskada",
            "rundskada",
            "ute",
            "assist",
            "slog ut",
        ];
        // Each column as wide as its head, and some; less in a small
        // window, so that a name of twelve letters fits (granskning 0057,
        // fynd 4).
        let (least, room) = if pw < 840.0 {
            (36.0, 10.0)
        } else {
            (52.0, 16.0)
        };
        let mut at = [0.0f32; 8];
        let mut right = panel.x + pw - 14.0;
        for (k, head) in heads.iter().enumerate() {
            right -= text_measure(self.s.dim, 0.0, head)?.w.max(least) + room;
            at[k] = right;
        }
        let col = |k: f32| at[k as usize];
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
            for (k, head) in heads.iter().enumerate() {
                if k == 0 && my_team != Some(team) {
                    continue;
                }
                f.text(col(k as f32), y, 0.0, self.s.dim, head)?;
            }
            y += 24.0;
            let mut figs: Vec<(usize, &wire::FigureView)> = w
                .fig
                .iter()
                .enumerate()
                .filter(|(_, f)| f.present && f.team() == team)
                .collect();
            figs.sort_by_key(|(_, f)| {
                (core::cmp::Reverse(f.kills), core::cmp::Reverse(f.dmg_match))
            });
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
                f.text(panel.x + 34.0, y, col(7.0) - panel.x - 44.0, style, &name)?;
                let cells = [
                    format!("$ {}", fig.money),
                    if fig.mvps > 0 {
                        format!("★ {}", fig.mvps)
                    } else {
                        String::from("–")
                    },
                    format!("{}", fig.nade_match),
                    format!("{}", fig.dmg_match),
                    format!("{}", fig.dmg_round),
                    format!("{}", fig.deaths),
                    format!("{}", fig.assists),
                    format!("{}", fig.kills),
                ];
                for (k, cell) in cells.iter().enumerate() {
                    if k == 0 && my_team != Some(team) {
                        continue;
                    }
                    f.text(col(k as f32), y, 0.0, style, cell)?;
                }
                y += 22.0;
            }
            y += 14.0;
        }
        // How the line to the room is: what a player sees when it lags.
        let now = now_ms();
        let fps = self.frames.iter().filter(|&&t| now - t <= 1_000).count();
        let net = format!(
            "Ping {} ms (som minst {}) · {:.0} svar/s · {} bilder/s",
            c.rtt,
            c.rtt_least,
            c.answers_a_second(now),
            fps
        );
        f.text_centred(
            Rect::new(panel.x, panel.y + ph - 28.0, pw, 18.0),
            self.s.dim,
            &net,
        )?;
        Ok(())
    }

    fn shop_layout(&self) -> shop::Layout {
        let wh = self.window.height;
        shop::layout(self.window.width, wh, |ph| shop_top(wh, ph))
    }

    /// Whether the player has `item` already: then it is not bought.
    fn has_item(&self, item: u8) -> bool {
        let c = &self.client;
        let Some(f) = c.me() else {
            return false;
        };
        // In a race what is the bike's or its rider's (Arena 32).
        if c.race() {
            let k = c.bike();
            let rider = &c.world.fig[2 * k];
            let r = &c.world.race;
            match item {
                arena_rules::race::shop::NITRO => {
                    return r.boosts[k] >= arena_rules::race::MOST_BOOSTS
                }
                arena_rules::race::shop::OIL..=arena_rules::race::shop::DRONE => {
                    return r.item[k] != arena_rules::race::item::NONE
                }
                gear::VEST_HELMET => return rider.armour >= 100 && rider.has(flag::HELMET),
                _ => {}
            }
        }
        match item {
            gear::VEST => f.armour >= 100,
            gear::VEST_HELMET => f.armour >= 100 && f.has(flag::HELMET),
            gear::C4 => c.world.mine.c4 > 0,
            b if b > gear::BLADE => f.blade == b - gear::BLADE,
            n if n >= gear::NADE => c.has_nade(n - gear::NADE),
            w => f.primary == w || f.secondary == w,
        }
    }

    /// Where the shop's picture of what is under the pointer goes, if
    /// anything is: beside the groups the picture is on top and the
    /// words under it; under them the picture is on the left.
    fn shop_picture(&self) -> Option<(Rect, shop::Ware)> {
        let l = self.shop_layout();
        let r = l.preview;
        let (g, k) = l.at(self.cursor.0, self.cursor.1)?;
        if r.h <= 0.0 {
            return None;
        }
        let tall = r.h > 2.0 * r.w / 3.0;
        let pic = if tall {
            Rect::new(r.x, r.y + 8.0, r.w, (r.w * 0.42).min(r.h * 0.45))
        } else {
            Rect::new(r.x, r.y, (r.w * 0.5).min(320.0), r.h)
        };
        // On whole pixels: the panel is drawn round it in pieces, and
        // pieces that meet within a pixel let what is under them through
        // along the seam.
        let (x0, y0) = (libm::ceilf(pic.x), libm::ceilf(pic.y));
        let (x1, y1) = (libm::floorf(pic.right()), libm::floorf(pic.bottom()));
        let pic = Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0));
        Some((pic, *shop::wares(self.client.shop_kind(), g).get(k)?))
    }

    /// The shop's picture of a weapon as its model, when the shop is up,
    /// a weapon is under the pointer and its model is made
    /// (`three::Showcase`); otherwise the shop draws it flat.
    fn showcase(&self) -> Option<three::Showcase> {
        // (Only when the scene is drawn, as `frame` draws it.)
        let map = usize::from(self.client.world.map);
        if !self.shop || !self.client.live || !self.three.ready(map) {
            return None;
        }
        let (r, ware) = self.shop_picture()?;
        let (id, make) = shop::weapon_of(ware.item)?;
        self.three.has_arm(id, make).then_some(three::Showcase {
            r,
            id,
            make,
            back: PREVIEW_CARD,
        })
    }

    fn shop_panel(&self, f: &mut Frame) -> Result<(), VyError> {
        let c = &self.client;
        let money = c.me().map_or(0, |f| f.money);
        let l = self.shop_layout();
        let panel = l.panel;
        // Round the picture when it is the weapon's model, drawn under
        // the panel in the scene this frame: the panel and its card have
        // a hole there.
        let hole = self.showing.map(|s| s.r);
        around(f, panel, hole, PLATE)?;
        let title = if c.may_buy() {
            format!("Köp – du har $ {money}")
        } else {
            String::from("Köptiden är slut")
        };
        f.text_centred(
            Rect::new(panel.x, panel.y + 12.0, panel.w, 28.0),
            self.s.mid,
            &title,
        )?;
        let under = l.at(self.cursor.0, self.cursor.1);
        let fac = self.client.shop_kind();
        for g in 0..shop::GROUPS.len() {
            let name = shop::group_name(fac, g);
            // (The race's shop has three groups, Arena 32.)
            if name.is_empty() {
                continue;
            }
            let wares = shop::wares(fac, g);
            let picked = self.shop_group == Some(g);
            // (Opaque and square, as the panel is: rows that are not cost
            // the client three times the panel in a small window at two
            // pixels to the page's one; granskning 0053, fynd 2.)
            f.rect(
                l.groups[g],
                0.0,
                if picked {
                    Color::rgb(0x22, 0x2C, 0x44)
                } else {
                    Color::rgb(0x18, 0x1D, 0x2B)
                },
            )?;
            f.text(
                l.groups[g].x + 10.0,
                l.groups[g].y + 6.0,
                0.0,
                if picked { self.s.money } else { self.s.read },
                &format!("{}  {name}", g + 1),
            )?;
            for (k, ware) in wares.iter().enumerate() {
                let r = l.rows[g][k];
                let cost = shop::price(ware.item, fac);
                let has = self.has_item(ware.item);
                let can = c.may_buy() && money >= cost && !has;
                let over = under == Some((g, k));
                f.rect(
                    r,
                    0.0,
                    if over && can {
                        Color::rgb(0x3A, 0x4C, 0x70)
                    } else if over {
                        Color::rgb(0x2A, 0x30, 0x40)
                    } else if can {
                        Color::rgb(0x27, 0x32, 0x4A)
                    } else {
                        Color::rgb(0x1C, 0x20, 0x2B)
                    },
                )?;
                let style = if can { self.s.small } else { self.s.dim };
                let label = if picked {
                    format!("{}  {}", k + 1, ware.name)
                } else {
                    String::from(ware.name)
                };
                f.text(r.x + 8.0, r.y + (r.h - 16.0) / 2.0, 0.0, style, &label)?;
                let p = if has {
                    String::from("har")
                } else {
                    format!("$ {cost}")
                };
                let pw2 = text_measure(style, 0.0, &p)?.w;
                f.text(
                    r.x + r.w - pw2 - 8.0,
                    r.y + (r.h - 16.0) / 2.0,
                    0.0,
                    style,
                    &p,
                )?;
            }
        }
        // What is under the pointer: a picture of the weapon, and a few
        // words on it.
        let r = l.preview;
        if r.h > 0.0 {
            let [cr, cg, cb] = PREVIEW_CARD;
            around(f, r, hole, Color::rgb(cr, cg, cb))?;
        }
        if let Some((pic, ware)) = self.shop_picture() {
            let tall = r.h > 2.0 * r.w / 3.0;
            let (words_x, words_y) = if tall {
                (r.x + 14.0, pic.y + pic.h + 8.0)
            } else {
                (pic.x + pic.w + 12.0, r.y + 12.0)
            };
            match shop::weapon_of(ware.item) {
                Some((id, make)) if hole.is_none() => shop::picture(f, pic, id, make)?,
                _ => {}
            }
            let words_x = if shop::weapon_of(ware.item).is_some() || tall {
                words_x
            } else {
                r.x + 16.0
            };
            f.text(words_x, words_y, 0.0, self.s.mid, ware.name)?;
            let skis = fac == shop::RACE_SKIS;
            for (i, line) in shop::words(ware.item, skis).iter().enumerate() {
                f.text(
                    words_x,
                    words_y + 32.0 + i as f32 * 20.0,
                    r.x + r.w - words_x - 8.0,
                    self.s.small,
                    line,
                )?;
            }
        }
        f.text_centred(
            l.help,
            self.s.dim,
            &format!(
                "En siffra väljer grupp, en till köper (0 tillbaka). Klick köper. {} stänger.",
                self.menu.keys.first(act::SHOP)
            ),
        )?;
        Ok(())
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

    /// Open or close the shop. The mouse stays locked: the page moves a
    /// pointer of its own over the shop, from the middle.
    fn open_shop(&mut self, open: bool) {
        // Where everyone is on their own nothing is bought.
        let open = open && self.client.world.setup.mode != mode::LAST;
        // In a race the passenger buys, and the rider steers (Arena 32).
        let open = open && !(self.client.race() && !self.client.carried());
        self.shop = open;
        self.shop_group = None;
        if open {
            self.client.hold_back();
            self.cursor = (self.window.width / 2.0, self.window.height / 2.0);
        }
    }

    /// Where the shop shows thing `k` of group `g`.
    #[cfg(test)]
    pub(crate) fn shop_row(&self, g: usize, k: usize) -> Rect {
        self.shop_layout().rows[g][k]
    }

    /// What the shop sells under `(x, y)`, if anything: its group and
    /// its place there.
    fn shop_at(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        self.shop_layout().at(x, y)
    }

    /// Act `a` was pressed (a key or a button that does it went down).
    fn pressed(&mut self, a: usize, now: i64) {
        let c = &mut self.client;
        // Out of the round: the eye follows the team.
        if c.live && !c.alive() {
            match a {
                act::FIRE | act::JUMP => c.follow_next(false),
                act::AIM => c.follow_next(true),
                act::USE => {
                    c.take_over();
                }
                act::SHOP => {}
                act::SCORES => {}
                _ => {}
            }
            return;
        }
        match a {
            act::FIRE => {
                self.client.trigger(true);
                self.client.fire(now);
            }
            act::AIM => {
                // Explosive in hand: the right button does nothing, as in
                // the room (granskning 0104, fynd 6).
                if self.client.hand == weapons::C4_HAND {
                } else if self.client.weapon() == weapons::KNIFE
                    && self.client.nade_in_hand().is_none()
                {
                    self.client.heavy(now);
                } else {
                    self.client.scope(now);
                }
            }
            act::JUMP => self.jump = true,
            act::SPRINT => self.sprint = true,
            act::ABILITY => self.client.ability(now),
            act::FORWARD => {
                // Two quick presses of forward: a sprint.
                if now - self.forward_at <= DOUBLE_TAP_MS {
                    self.sprint = true;
                }
                self.forward_at = now;
            }
            act::DUCK => {
                // Two quick presses of the duck: a slide (Arena 21).
                if now - self.duck_at <= DOUBLE_TAP_MS {
                    self.client.ask_slide();
                }
                self.duck_at = now;
            }
            act::RELOAD => self.client.reload(now),
            act::INSPECT => self.client.inspect(now),
            act::DROP if self.client.riding() => self.client.get_off(now),
            act::DROP => self.client.drop_held(now),
            act::USE => {
                // With nothing to take up or ride, at a place for a
                // barricade: held, the key builds it (Arena 22).
                if !self.client.pick_up(now) {
                    self.client.build(now, true);
                }
            }
            act::SHOP => {
                let open = !self.shop && self.client.alive();
                self.open_shop(open);
            }
            act::LAST => {
                let to = self.last_hand;
                self.take(now, to);
            }
            act::LONG | act::PISTOL | act::KNIFE => self.take(now, (a - act::LONG) as u8),
            act::HE | act::FLASH | act::SMOKE => self.take(now, nade::SLOT + (a - act::HE) as u8),
            act::NAPALM => self.take(now, nade::SLOT + nade::FIRE),
            act::MINE => self.take(now, nade::SLOT + nade::MINE),
            act::C4 => self.take(now, arena_rules::weapons::C4_HAND),
            _ => {}
        }
    }

    /// Act `a` was let go.
    fn released(&mut self, a: usize) {
        if a == act::FIRE && !self.menu.keys.down(act::FIRE) {
            self.client.trigger(false);
        }
        if a == act::USE && !self.menu.keys.down(act::USE) {
            let now = self.last_frame;
            self.client.build(now, false);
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
/// A piece of a line of the feed.
enum FeedBit<'a> {
    Text(StyleId, &'a str),
    Mark(icons::Mark),
    Gap(f32),
}

/// How wide a line of the feed of `bits` is, its margins too.
fn feed_width(bits: &[FeedBit]) -> Result<f32, VyError> {
    let mut total = 16.0;
    for bit in bits {
        total += match bit {
            FeedBit::Text(style, t) => text_measure(*style, 0.0, t)?.w,
            FeedBit::Mark(_) => icons::SIZE,
            FeedBit::Gap(g) => *g,
        };
    }
    Ok(total)
}

fn shop_top(wh: f32, ph: f32) -> f32 {
    ((wh - ph) / 2.0)
        .max(wh * 0.26 + 46.0)
        .min((wh - ph - 70.0).max(0.0))
}

fn team_style(s: &Styles, team: u8) -> StyleId {
    s.team[usize::from(team.min(1))]
}

/// What is kept for the map's own models in a frame that loads something else
/// as well: most of them cost a third of it.
const BESIDE: u32 = 1_500_000;

/// What is kept besides in a frame that loads what can wait: one that sees
/// far, as from the town's tower, takes more than [`skar::Skar::taken`] reckons.
const GENTLY: u32 = 1_500_000;

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let white = Color::rgb(0xFF, 0xFF, 0xFF);
        let style = |size: f32, weight: u16, col: Color| text_style(Font::Sans, size, weight, col);
        let menu = Menu::new(&a_name())?;
        let began_with = menu.account_blob();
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
            menu,
            account: account::Account::new(),
            began_with,
            pressed_at: None,
            want: None,
            paused: false,
            code: String::new(),
            trouble: None,
            denied: false,
            listing: None,
            listed_at: i64::MIN / 2,
            spare_until: 0,
            locked: false,
            asked_lock: false,
            no_lock: false,
            shop: false,
            showing: None,
            wheel: 0.0,
            shop_group: None,
            cursor: (0.0, 0.0),
            chase: (0.0, 0.0),
            chased: arena_rules::NOBODY,
            frames: [i64::MIN / 2; 32],
            n_frames: 0,
            sense_at: i64::MIN / 2,
            jump: false,
            sprint: false,
            forward_at: i64::MIN / 2,
            duck_at: i64::MIN / 2,
            last_hand: 2,
            last_frame: 0,
            taken_at: 0,
            held_slot: 255,
            bank: sound::Bank::new(),
            airs: skar::Airs::default(),
            making: true,
            voices: Vec::new(),
            music: music::Music::new(),
            played: 0,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        let now = now_ms();
        // The client may have to ask the player who it is: only after a
        // press in a menu with the mouse free that did not ask for the
        // mouse, never with the press that goes into a room nor in play,
        // where its question would take the mouse (granskning 0083,
        // fynd 1). The press is less than a second old.
        if let Some(at) = self.pressed_at.take() {
            if now - at < 500 && self.menu_shown().is_some() && !self.locked && !self.asked_lock {
                self.account.pressed(&self.origin, now);
            }
        }
        if self.account.step != account::Step::Off {
            self.account
                .tick(&self.origin, now, &self.menu.account_blob());
        }
        let dt = if now - self.last_frame > REST_MS {
            0.0
        } else {
            dt_ms as f32
        };
        self.last_frame = now;
        // Behind the start menu lies the archipelago (Arena 37), made after
        // the first map and what every map has: one who plays before it is
        // there does not wait for it.
        if !self.client.live {
            let behind = skar::behind();
            let there = self.three.ready(usize::from(behind));
            let next = self.want.is_none() && self.three.ready(0);
            self.client.world.map = if there || next { behind } else { 0 };
        }
        let map = usize::from(self.client.world.map);
        // The models first, one a frame; the room is asked for once the
        // map the page begins on can be drawn. Then the grenades, then
        // the sounds, one a frame, and the music, a little of a tune a
        // frame, before the models of the other maps. The music and
        // those models are made only between rounds and out of a room:
        // in play
        // a frame has room for little besides drawing. Nothing is built
        // for a while after the client's warning that a frame cost more
        // than a frame may: a second such frame in a row would stop the
        // page (SPEC-5.3.3).
        let calm = now >= self.spare_until;
        let playing = self.client.live && self.client.world.phase == Phase::Play;
        // In play where the last one standing wins, a frame that drew
        // much leaves no room in the next to build what is dear to build
        // as well (`Three::hold`). (A frame of the two teams' game costs
        // under four fifths of its budget with all ten in view, and their
        // weapons are to be built in it.)
        let alone = self.client.world.setup.mode == mode::LAST;
        let drawn = three::drawn();
        // A map in its own dress is dearer to draw than the others are: what
        // is to be made besides it is made in half as large pieces there, and
        // the dear ones wait while several are in view.
        let dressed = skar::on(map) && (self.client.live || self.three.ready(map));
        let behind = dressed && !self.client.live;
        let heavy = if dressed { HEAVY / 3 } else { HEAVY };
        self.three.hold = playing && (alone || dressed) && drawn.1 > heavy;
        self.three.ridden = self.client.riding()
            || self
                .client
                .world
                .fig
                .iter()
                .any(|f| f.present && f.alive() && f.riding());
        let pace = if dressed && !behind {
            music::ROOM_PACE / 2
        } else if self.client.live {
            music::ROOM_PACE
        } else {
            music::MENU_PACE
        };
        self.three.teams.are(three::factions(&self.client));
        let begun = self.three.ready(map) && self.three.hands.ready() && self.three.teams.ready();
        // The hands and the teams' figures beside the map, from the first
        // frame on: what is built of the map in a frame is a small part of
        // what a frame has, and both are there when a round begins. What
        // is seen only near (`Teams`) comes after.
        if calm && !self.three.hands.ready() {
            let map_too = if self.three.ready(map) { 0 } else { BESIDE };
            let spent = self.three.skar.taken(map, drawn) + map_too;
            self.three.hands.loads(spent)?;
        } else if calm && !self.three.teams.ready() {
            let map_too = if self.three.ready(map) { 0 } else { BESIDE };
            let spent = self.three.skar.taken(map, drawn) + map_too;
            self.three.teams.loads(spent)?;
        }
        if calm {
            let bikes = self.client.race() && !self.three.bikes_ready();
            if !self.three.ready(map) || !self.three.nades_ready() || bikes {
                self.three.build(map, !playing)?;
            } else if self
                .three
                .teams
                .loads(self.three.skar.taken(map, drawn) + GENTLY)?
            {
                // (What is seen of the two teams' figures near, a little a
                // frame: they are seen in their simpler shapes until then.)
            } else if dressed && self.client.live && skar::at_sea(map) && self.airs.work() {
                // (The sea and its gulls, a little a frame.)
            } else if dressed && self.client.live && self.three.hold {
                // (A take handed over is dear: not while several are in
                // view.)
            } else if !self.bank.done() {
                self.bank.work(if dressed && !behind {
                    sound::ROOM_PACE / 2
                } else if self.client.live {
                    sound::ROOM_PACE
                } else {
                    sound::MENU_PACE
                });
            } else if playing || !self.music.work(pace) {
                // The music after the sounds and before the other maps,
                // a little a frame, and not in a round. (Not the other maps:
                // some of their pieces take all of a frame by themselves,
                // and a room makes its own when it comes to it.)
                self.making = self.three.build(map, false)?;
            }
        }
        // (Nobody is to play against figures that are not there yet, nor see
        // their own hands come.)
        let ready = self.three.ready(map) && self.three.hands.ready() && self.three.teams.ready();
        // A map in its own dress is not drawn in the frame that makes the last
        // of it: the two together took nearly all that a frame has.
        let ready = ready && (begun || !skar::on(map));
        if ready && self.want.is_some() {
            if let Link::Out { again } = self.link {
                if now >= again {
                    self.join(now);
                }
            }
        }
        // The keys, the arrows' turning, the trigger.
        let (go, walking, duck) = self.menu.keys.moves();
        let jump = core::mem::take(&mut self.jump);
        // In a race the boost is held as the sprint's key is (Arena 32).
        let sprint = core::mem::take(&mut self.sprint)
            || (self.client.race() && self.menu.keys.down(act::SPRINT));
        let shown = self.menu_shown();
        if !self.shop && shown.is_none() {
            let held = self.locked || self.no_lock;
            self.client
                .keys(now, go, walking, duck, jump && held, sprint && held);
            // The arrows turn the view, those of them the player has not
            // set to do something else.
            let turn = f64::from(dt) * 4.0;
            let keys = &self.menu.keys;
            let arrow = |code: i32| i32::from(key_down(code) && keys.act_of(code).is_none());
            let dx = f64::from(arrow(KEY_RIGHT) - arrow(KEY_LEFT));
            let dy = f64::from(arrow(KEY_DOWN) - arrow(KEY_UP));
            if dx != 0.0 || dy != 0.0 {
                self.client.turn(dx * turn * 4.0, dy * turn * 2.0);
            }
            self.client.fire(now);
            self.client.pick_by_itself(now);
        } else {
            self.client.keys(now, (0, 0), false, false, false, false);
        }
        // Where everything is this frame, and how it moves.
        vy_sdk::span!("client");
        self.client.place(now, dt);
        self.client.age(now, dt);
        self.ask(now);
        self.ask_list(now);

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

        self.follow(dt);
        self.frames[self.n_frames % self.frames.len()] = now;
        self.n_frames += 1;
        let eye = self.eye(now);
        // (Behind the menu it has less grass until all is made: what is
        // made has the rest of the frame.)
        let more = if behind && self.making { MAKING } else { 0.0 };
        let seen = if behind {
            skar::looks(now).0.at
        } else {
            eye.at
        };
        self.three.skar.frames(map, 0.001 * dt, seen, (drawn, more));
        vy_sdk::span!("sound");
        self.play_music(now);
        self.play_cues(&eye, now);
        self.play_airs(eye.yaw, now);
        if self.client.live && ready {
            let me = usize::from(self.client.you).min(arena_rules::SLOTS - 1);
            // Smoke about the eye, the white of a blinding grenade and
            // the light of an explosion near by: in the scene's own fog
            // and light, never as sheets over the window.
            let c = &self.client;
            let about = Air {
                smoke: c.smoke_over(eye.at, room),
                blind: if c.alive() { c.blinded(room) } else { 0.0 },
                glare: c.glare(now, room),
                dusk: 0.0,
            };
            let view = View {
                eye,
                now,
                room,
                stride: self.client.pace[me].stride,
                air: self.client.pace[me].air,
                raise,
                about,
                spare: now < self.spare_until,
                scale: self.window.scale,
                showcase: None,
            };
            // The shop's picture as the model only in clear air: in smoke,
            // a blinding or a glare the scene's fog begins before it, and
            // it is drawn flat (granskning 0075, fynd 4).
            let clear = about.smoke == 0.0 && about.blind == 0.0 && about.glare == 0.0;
            self.showing = self.showcase().filter(|_| clear);
            let view = View {
                showcase: self.showing,
                ..view
            };
            self.three.draw(f, &self.client, &view)?;
            vy_sdk::span!("screen");
        } else {
            self.showing = None;
            // Behind the start menu, once it can be drawn: the archipelago,
            // from a few places in turn. (A scene is the first thing in a
            // frame's list.)
            if ready && !self.client.live && skar::on(map) {
                let (around, dark) = skar::looks(now);
                let around = Eye {
                    focal: self.window.height / 2.0 / 0.7536,
                    centre: [self.window.width / 2.0, self.window.height / 2.0],
                    ..around
                };
                let view = View {
                    eye: around,
                    now,
                    room: 0,
                    stride: 0.0,
                    air: 0.0,
                    raise: 0.0,
                    // Seen in dusk under a panel, so that it is read.
                    about: Air {
                        // (And under what is said on the way into a room.)
                        dusk: if self.menu.tab == menu::Tab::Play && self.want.is_none() {
                            dark
                        } else {
                            1.0
                        },
                        ..Air::default()
                    },
                    spare: now < self.spare_until,
                    scale: self.window.scale,
                    showcase: None,
                };
                self.three.draw(f, &self.client, &view)?;
            } else {
                f.rect(
                    Rect::new(0.0, 0.0, self.window.width, self.window.height),
                    0.0,
                    Color::rgb(0x18, 0x1E, 0x2A),
                )?;
            }
            // On the way into a room: how far the models have come.
            if self.want.is_some() {
                let done = self.three.share(map);
                let bar = Rect::new(
                    self.window.width / 2.0 - 120.0,
                    self.window.height * 0.62,
                    240.0,
                    6.0,
                );
                f.rect(bar, 3.0, Color::rgba(0xFF, 0xFF, 0xFF, 0x30))?;
                f.rect(Rect::new(bar.x, bar.y, bar.w * done, bar.h), 3.0, CROSS)?;
            }
        }
        // The page moves by itself as long as it is shown: the room goes
        // on whether a key is down or not.
        request_frame();
        let window = Rect::new(0.0, 0.0, self.window.width, self.window.height);
        f.group(Role::Main, window, "", |f| {
            f.sem.node(
                Role::Image,
                window,
                "Arena: två lag om fem i ett rum på servern, sett genom spelarens egna ögon. Varje runda börjar med några sekunder att köpa vapen; det lag som slår ut det andra vinner rundan, och först till tio rundor vinner matchen.",
            )?;
            self.hud(f, now, &eye)?;
            // A menu over it all: the start menu, or the pause menu.
            if let Some(shown) = shown {
                let places = self.menu.places(self.window.width, self.window.height, shown);
                let said = match (self.trouble, self.denied) {
                    (_, true) => "Sidan får inte nå sin server: se rutan i Vy.",
                    (Some(t), _) => t,
                    _ => "",
                };
                let code = self.code.clone();
                let plays = self.client.world.setup;
                self.menu
                    .draw(f, &places, shown, said, &code, plays, self.no_lock)?;
            }
            Ok(())
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let now = now_ms();
        match event {
            // A press: from now on the client plays what it is asked to
            // (SPEC-F.2.5), and the music asks.
            Event::PointerDown { .. } | Event::KeyDown { repeat: false, .. } => {
                self.music.pressed();
                // A press in a menu with the mouse free: a nonce waiting
                // for one is signed after it (`account.rs`, in `frame`),
                // unless the press asked for the mouse.
                if self.menu_shown().is_some() && !self.locked {
                    self.pressed_at = Some(now);
                }
            }
            // A button or a key let go with a menu up: what was set
            // there is kept now, and not first when the game goes on.
            // One who turns the music off in the start menu and closes
            // the tab has it off at the next visit.
            Event::PointerUp { .. } | Event::KeyUp { .. } if self.menu_shown().is_some() => {
                self.menu.keep();
            }
            _ => {}
        }
        // What is not the player's doing first: answers, the tab, the
        // lock.
        match event {
            Event::FetchDone {
                request, status, ..
            } => {
                self.answered(request, status, now);
                return true;
            }
            // The client signed the nonce for the server, or did not.
            Event::IdSigned { request, assertion } => {
                self.account.signed(request, assertion, &self.origin, now);
                return true;
            }
            Event::Visibility { visible } => {
                if !visible {
                    self.part(now);
                }
                // What was to be heard while the page was not shown is
                // not heard when it is shown again: it is old by then.
                self.client.cues.clear();
                self.client.tune = None;
                self.music.hushed(now);
                return true;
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
                self.account.net_granted(now);
                return true;
            }
            Event::PointerLock { locked, why } => {
                self.asked_lock = false;
                self.locked = locked;
                if !locked {
                    self.client.hold_back();
                    self.menu.keys.release();
                    // Not now (another window had the focus, say) is tried
                    // again at the next click; never in this client is not.
                    self.no_lock = why == vy_sdk::event::lock::UNSUPPORTED;
                    // Let go by Escape or by the client: the pause menu.
                    // (The page lets it go itself only when it leaves a
                    // room or cannot reach its server.)
                    let taken = why == vy_sdk::event::lock::BY_USER
                        || why == vy_sdk::event::lock::BY_CLIENT;
                    if taken && self.want.is_some() && self.client.live {
                        self.pause();
                    } else if why == vy_sdk::event::lock::BY_USER && self.want.is_some() {
                        // Escape on the way into a room: the key was the
                        // client's and let the mouse go, and it is the
                        // way back the screen says it is.
                        self.leave(now);
                    }
                }
                return true;
            }
            // The client's warning: the frame just drawn cost more than
            // a frame may, in fuel or to rasterize, and a second in a row
            // suspends the page (SPEC-5.3.3), which Vy lets rest a quarter
            // of a second and then run again (SPEC-11.3.10). For a while the scene is drawn
            // without what it can be drawn without (`View::spare`).
            Event::Budget { .. } => {
                self.spare_until = now + SPARE_MS;
                return false;
            }
            _ => {}
        }
        if let Some(shown) = self.menu_shown() {
            return self.menu_event(event, shown, now);
        }
        // The mouse's buttons count as held only while they are the
        // game's: locked, or where it cannot be locked.
        let ours = self.locked || self.no_lock;
        match event {
            Event::PointerDelta { dx, dy, .. } if self.locked && self.shop => {
                // The shop's pointer, moved by the locked mouse.
                let (ww, wh) = (self.window.width, self.window.height);
                self.cursor = (
                    (self.cursor.0 + dx).clamp(0.0, ww),
                    (self.cursor.1 + dy).clamp(0.0, wh),
                );
            }
            Event::PointerDelta { dx, dy, .. } if self.locked => {
                let scoped = self.client.scoped && weapons::scoped(self.client.weapon());
                let sense = self.menu.sense() * if scoped { SENSE_SCOPED } else { 1.0 };
                let dy = if self.menu.inverted() { -dy } else { dy };
                self.client
                    .turn(f64::from(dx) * sense, f64::from(dy) * sense);
            }
            Event::PointerMove { x, y, .. } if self.shop && !self.locked => {
                self.cursor = (x, y);
            }
            // Plus and minus, wherever the keyboard has them.
            Event::TextInput { text } if !self.shop => match text {
                "+" => self.sense_step(true, now),
                "-" => self.sense_step(false, now),
                _ => {}
            },
            Event::PointerDown { x, y, button, .. } => {
                if !ours {
                    // The click that gives the mouse to the game.
                    if self.client.live {
                        self.lock(true);
                    }
                    return true;
                }
                self.menu.keys.button(button, true);
                let a = self.menu.keys.act_of(keys::MOUSE + button);
                if self.shop {
                    // A click buys what is under the pointer: the page's
                    // own while the mouse is locked.
                    let at = if self.locked { self.cursor } else { (x, y) };
                    if a == Some(act::SHOP) {
                        self.open_shop(false);
                    } else if let Some((g, k)) = self.shop_at(at.0, at.1) {
                        if let Some(w) = shop::wares(self.client.shop_kind(), g).get(k) {
                            self.client.buy(w.item);
                        }
                    }
                    return true;
                }
                if let Some(a) = a {
                    self.pressed(a, now);
                }
            }
            Event::PointerUp { button, .. } => {
                self.menu.keys.button(button, false);
                if let Some(a) = self.menu.keys.act_of(keys::MOUSE + button) {
                    self.released(a);
                }
            }
            Event::KeyDown {
                code,
                repeat: false,
                ..
            } => {
                if self.shop {
                    // In the shop a digit picks a group and the next buys
                    // from it, 0 goes back; the shop's own key and Escape
                    // close it; the rest is the game's.
                    if code == KEY_0 {
                        self.shop_group = None;
                        return true;
                    }
                    if (KEY_1..KEY_1 + 9).contains(&code) {
                        let n = (code - KEY_1) as usize;
                        match self.shop_group {
                            None if n < shop::GROUPS.len() => self.shop_group = Some(n),
                            Some(g) if n < shop::wares(self.client.shop_kind(), g).len() => {
                                let w = shop::wares(self.client.shop_kind(), g)[n];
                                self.client.buy(w.item);
                                self.shop_group = None;
                            }
                            _ => {}
                        }
                        return true;
                    }
                    if code == key::ESCAPE {
                        self.open_shop(false);
                        return true;
                    }
                    // Nothing else is done with the shop open: a key
                    // that fires does not fire.
                    if self.menu.keys.act_of(code) != Some(act::SHOP) {
                        return true;
                    }
                }
                match self.menu.keys.act_of(code) {
                    Some(a) => self.pressed(a, now),
                    // With the mouse free, Escape is the page's: the
                    // pause menu. (Locked, it is the client's, and the
                    // menu comes up when the lock is let go.)
                    None if code == key::ESCAPE && self.client.live => self.pause(),
                    // On the way into a room: back to the start menu.
                    None if code == key::ESCAPE => self.leave(now),
                    None => {}
                }
            }
            Event::KeyUp { code, .. } => {
                if let Some(a) = self.menu.keys.act_of(code) {
                    self.released(a);
                }
            }
            Event::Scroll { dy, lines, .. } if self.locked && !self.shop => {
                // A notch of the wheel: a line, or so many pixels of a
                // pad that turns smoothly.
                self.wheel += if lines { dy * WHEEL_PIXELS } else { dy };
                if self.wheel.abs() < WHEEL_PIXELS {
                    return true;
                }
                let up = self.wheel > 0.0;
                self.wheel = 0.0;
                // Set to an act in the menu, it is that act, pressed and
                // let go.
                let code = if up { keys::WHEEL_UP } else { keys::WHEEL_DOWN };
                if let Some(a) = self.menu.keys.act_of(code) {
                    self.pressed(a, now);
                    self.released(a);
                    return true;
                }
                // Else through what the player carries: the weapons, the
                // knife, and the grenades there are.
                let mut order: Vec<u8> = alloc::vec![0, 1, 2];
                for k in 0..nade::KINDS as u8 {
                    if self.client.has_nade(k) {
                        order.push(nade::SLOT + k);
                    }
                }
                let n = order.len();
                let at = order
                    .iter()
                    .position(|s| *s == self.client.hand)
                    .unwrap_or(1);
                let next = if up { (at + 1) % n } else { (at + n - 1) % n };
                self.take(now, order[next]);
            }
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

/// The edges of the screen red, `glow` from 0 to 1: four bands on each
/// side, each over the one inside it, so that the red is deepest at the
/// edge and thins inwards. Narrow, so that what is in the middle is left
/// to be seen and the frame costs little more to draw.
fn red_edges(f: &mut Frame, ww: f32, wh: f32, glow: f32) -> Result<(), VyError> {
    let a = (glow.clamp(0.0, 1.0) * 62.0) as u8;
    let red = Color::rgba(0xE0, 0x10, 0x08, a);
    let unit = (wh.min(ww) / 800.0).max(0.6);
    for k in [5.0, 12.0, 22.0, 36.0] {
        let t = k * unit;
        f.rect(Rect::new(0.0, 0.0, ww, t), 0.0, red)?;
        f.rect(Rect::new(0.0, wh - t, ww, t), 0.0, red)?;
        f.rect(Rect::new(0.0, t, t, wh - 2.0 * t), 0.0, red)?;
        f.rect(Rect::new(ww - t, t, t, wh - 2.0 * t), 0.0, red)?;
    }
    Ok(())
}
