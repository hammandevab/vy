//! The start menu and the pause menu: who the player is, what to play
//! and with whom, and how the mouse and the sound are set.
//!
//! The page does not go into a room by itself. The start menu has the
//! player's name, a game to play at once in an open room, a room of
//! one's own behind a code to give to friends, and the settings. In a
//! room, with the mouse free, the same settings are in the pause menu,
//! with the way out of the room and, for the room's host, what the room
//! plays. The settings and the name are kept between visits when the
//! page may keep anything (capability `storage`). From either menu the
//! player sets what each key and button does ([`crate::keys`]).

use crate::keys::{self, act, Keys};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::maps::{self, MAPS};
use arena_rules::{mode, Setup, ANY_MAP};
use vy_sdk::event::key;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Checkbox, Input, Label, Palette, RadioGroup, Slider, TextBox, Theme};
use vy_sdk::{state_get, state_put};

/// The least and the most turning for a step of the mouse, in 65 536ths
/// of a turn, and where the slider stands at first.
pub const SENSE_LEAST: f64 = 0.8;
pub const SENSE_MOST: f64 = 40.0;
const SENSE_FIRST: i32 = 44;
const VOLUME_FIRST: i32 = 80;
const MUSIC_FIRST: i32 = 60;

/// The key the settings are kept under, and the version of their layout.
const KEPT: &str = "arena";
const KEPT_VERSION: u8 = 4;

/// What the player did in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Nothing,
    /// Play at once, in an open room of the chosen game.
    Play,
    /// Go into the room with the code in the field, or make one.
    Room,
    /// Back into the game.
    Resume,
    /// Out of the room.
    Leave,
    /// The host's choice of what the room plays.
    SetUp,
    /// The host starts the match afresh.
    Restart,
    /// Into the open room of game `.0` numbered `.1` (from 0), where
    /// people play.
    Join(usize, usize),
}

/// The open rooms a game has: each has a code of the game's and its
/// number (the page's `PUBLIC`).
pub const OPEN_ROOMS: usize = 9;
/// The most open rooms the start menu lists.
pub const LISTED: usize = 3;

/// Which of the two menus is shown, and what the pause menu knows of the
/// room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Start,
    Pause {
        /// The player is the room's host.
        host: bool,
    },
}

/// Where everything in a menu is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Places {
    pub panel: Rect,
    pub title: Rect,
    cols: [Rect; 3],
    name: Rect,
    name_label: Rect,
    code: Rect,
    code_label: Rect,
    mode: Rect,
    map: Rect,
    bots: Rect,
    takeover: Rect,
    controls: Rect,
    pub(crate) play: Rect,
    room: Rect,
    resume: Rect,
    leave: Rect,
    apply: Rect,
    pub(crate) restart: Rect,
    /// The rows of the open rooms where people play.
    pub(crate) listed: [Rect; LISTED],
    sense: Rect,
    volume: Rect,
    music: Rect,
    invert: Rect,
    keys: Rect,
}

pub struct Menu {
    theme: Theme,
    head: StyleId,
    title: StyleId,
    label: StyleId,
    dim: StyleId,
    name: TextBox,
    code: TextBox,
    mode: RadioGroup,
    /// The maps of each game, each in turn first.
    maps: [RadioGroup; GAMES.len()],
    bots: RadioGroup,
    takeover: Checkbox,
    sense: Slider,
    volume: Slider,
    music: Slider,
    invert: Checkbox,
    play: Button,
    room: Button,
    resume: Button,
    leave: Button,
    apply: Button,
    restart: Button,
    controls: Button,
    /// How many play in each open room, by game and number, as the
    /// server last said; and a button for each row of them.
    pub played: [[u8; OPEN_ROOMS]; GAMES.len()],
    join: [Button; LISTED],
    /// What each key does; the page reads them.
    pub keys: Keys,
    /// "Starta om matchen" was pressed once: a second press starts the
    /// match afresh (granskning 0064).
    pub confirm_restart: bool,
    /// The page of the keys is up, and the place waiting for a key, if
    /// one is: an act and which of its two.
    editing: bool,
    waiting: Option<(usize, usize)>,
    /// The last key set that another act had, and that act.
    moved: Option<(i32, usize)>,
    reset: Button,
    done: Button,
    /// What was last kept, so that it is kept again only when it changed.
    kept: Vec<u8>,
}

/// The menu's ground and its three cards are opaque and square: a
/// surface that is neither goes through the client's raster pipeline at
/// sixteen times the cost a pixel, and a menu over the world was most of
/// what a frame may cost to draw (granskning 0052, fynd 1).
const PANEL: Color = Color::rgb(0x12, 0x16, 0x22);
const CARD: Color = Color::rgba(0x1F, 0x22, 0x2B, 0xFF);

/// What is typed as a room's code: its letters and digits, in capitals,
/// eight at most. (The server takes no other code.)
pub fn room_code(typed: &str) -> String {
    typed
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .take(8)
        .collect()
}

/// The games to choose from, in order.
pub const GAMES: [u8; 3] = [mode::OUT, mode::ZONES, mode::LAST];

/// The game of choice `game` (0 out, 1 zones, 2 the last one standing).
fn game_of(game: usize) -> u8 {
    GAMES[game.min(GAMES.len() - 1)]
}

/// The choice of game `mode`.
pub fn choice_of(game: u8) -> usize {
    GAMES.iter().position(|&g| g == game).unwrap_or(0)
}

/// The maps of choice `game`, in order.
pub fn maps_of(game: usize) -> Vec<u8> {
    maps::for_game(game_of(game)).collect()
}

/// The setup the choices make: the game (0 out, 1 zones, 2 the last one
/// standing), the map (0 for
/// each in turn, then the maps of that game), the bots (0 none, then
/// easy, as most people, hard), and whether one who is out may take over
/// a bot.
pub fn setup_of(game: usize, map: usize, bots: usize, takeover: bool) -> Setup {
    let list = maps_of(game);
    Setup {
        mode: game_of(game),
        map: match map {
            0 => ANY_MAP,
            k => list[(k - 1).min(list.len() - 1)],
        },
        bots: (bots.clamp(1, 3) - 1) as u8,
        fill: bots > 0,
        takeover,
    }
}

/// The choices that make `setup` ([`setup_of`]); a room without bots
/// shows none whatever level it has.
pub fn chosen(setup: Setup) -> (usize, usize, usize, bool) {
    let game = choice_of(setup.mode);
    (
        game,
        maps_of(game)
            .iter()
            .position(|&m| m == setup.map)
            .map_or(0, |k| k + 1),
        if setup.fill {
            usize::from(setup.bots.min(2)) + 1
        } else {
            0
        },
        setup.takeover,
    )
}

/// Turning for a step of the mouse at step `v` of the slider's hundred:
/// they go from the least to the most, each as much more than the one
/// before as the last.
pub fn sense_of(v: i32) -> f64 {
    let part = f64::from(v.clamp(1, 100) - 1) / 99.0;
    SENSE_LEAST * libm::pow(SENSE_MOST / SENSE_LEAST, part)
}

impl Menu {
    pub fn new(name: &str) -> Result<Menu, VyError> {
        let white = Color::rgb(0xFF, 0xFF, 0xFF);
        let mut menu = Menu {
            theme: Theme::custom(Palette::DARK, Font::Sans, 15.0)?,
            head: text_style(Font::Sans, 44.0, 800, white)?,
            title: text_style(Font::Sans, 18.0, 700, white)?,
            label: text_style(Font::Sans, 13.0, 600, Color::rgb(0xB8, 0xC0, 0xD4))?,
            dim: text_style(Font::Sans, 13.0, 400, Color::rgb(0x9C, 0xA4, 0xBC))?,
            name: TextBox::new(-1).with_max_len(12).with_text(name),
            code: TextBox::new(-2).with_max_len(8),
            mode: RadioGroup::new(-10, GAMES.len(), 0),
            maps: [
                RadioGroup::new(-20, 1 + maps_of(0).len(), 0),
                RadioGroup::new(-60, 1 + maps_of(1).len(), 0),
                RadioGroup::new(-70, 1 + maps_of(2).len(), 0),
            ],
            bots: RadioGroup::new(-30, 4, 2),
            takeover: Checkbox::new(-43, true),
            sense: Slider::new(-40, 1, 100, SENSE_FIRST),
            volume: Slider::new(-41, 0, 100, VOLUME_FIRST).with_step(5),
            music: Slider::new(-44, 0, 100, MUSIC_FIRST).with_step(5),
            invert: Checkbox::new(-42, false),
            play: Button::new(-3),
            room: Button::secondary(-4),
            resume: Button::new(-5),
            leave: Button::secondary(-6),
            apply: Button::secondary(-7),
            restart: Button::secondary(-13),
            controls: Button::secondary(-8),
            played: [[0; OPEN_ROOMS]; GAMES.len()],
            join: [
                Button::secondary(-14),
                Button::secondary(-15),
                Button::secondary(-16),
            ],
            keys: Keys::load(),
            confirm_restart: false,
            editing: false,
            waiting: None,
            moved: None,
            reset: Button::secondary(-11),
            done: Button::new(-12),
            kept: Vec::new(),
        };
        menu.load();
        Ok(menu)
    }

    /// The radio group of the maps of the game chosen.
    fn map(&self) -> &RadioGroup {
        &self.maps[self.mode.selected.min(GAMES.len() - 1)]
    }

    /// The player's name, as typed; the room keeps what a name may be.
    pub fn name(&self) -> &str {
        self.name.text().trim()
    }

    /// The code in the field as a room's code ([`room_code`]).
    pub fn code(&self) -> String {
        room_code(self.code.text())
    }

    pub fn set_code(&mut self, code: &str) {
        self.code.set_text(code);
    }

    /// Choose game `k` of [`GAMES`].
    pub fn set_game(&mut self, k: usize) {
        self.mode.selected = k.min(GAMES.len() - 1);
    }

    /// The game chosen.
    pub fn game(&self) -> u8 {
        game_of(self.mode.selected)
    }

    /// What a room of the player's own is to play: the game, the map
    /// and the bots chosen.
    pub fn setup(&self) -> Setup {
        setup_of(
            self.mode.selected,
            self.map().selected,
            self.bots.selected,
            self.takeover.checked,
        )
    }

    /// Show `setup` as what is chosen: what the room plays, when the
    /// pause menu opens.
    pub fn show_setup(&mut self, setup: Setup) {
        let (game, map, bots, takeover) = chosen(setup);
        self.mode.selected = game;
        self.maps[game].selected = map;
        self.bots.selected = bots;
        self.takeover.checked = takeover;
    }

    /// The keys' page up, as its button opens it.
    #[cfg(test)]
    pub fn open_keys(&mut self) {
        self.editing = true;
        self.moved = None;
        self.waiting = None;
    }

    /// Wait for a key or button for place `j` of act `a`, as a click on
    /// it does.
    #[cfg(test)]
    pub fn wait_for(&mut self, a: usize, j: usize) {
        self.waiting = Some((a, j));
    }

    /// Whether a key or button is waited for, to be set.
    pub fn waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// The key or button `code` went down while the menu is up: what the
    /// place waited for is set to it; Escape lets it be, Backspace
    /// empties it. Delete is a key like any other. False when nothing
    /// was waited for.
    pub fn press(&mut self, code: i32) -> bool {
        let Some((a, j)) = self.waiting.take() else {
            return false;
        };
        self.moved = None;
        match code {
            key::ESCAPE => {}
            key::BACKSPACE => {
                self.keys.bind(a, j, keys::NONE);
            }
            c => {
                // A key another act had: said, so that nobody finds it
                // gone later (the menus' look-over, Arena 10).
                self.moved = self.keys.bind(a, j, c).map(|b| (c, b));
            }
        }
        self.keys.keep();
        true
    }

    /// Turning for a step of the mouse ([`sense_of`]).
    pub fn sense(&self) -> f64 {
        sense_of(self.sense.value())
    }

    /// A step quicker or slower, from the keys.
    pub fn sense_step(&mut self, up: bool) {
        let v = self.sense.value() + if up { 3 } else { -3 };
        self.sense.set_value(v.clamp(1, 100));
    }

    pub fn sense_shown(&self) -> i32 {
        self.sense.value()
    }

    /// How loud the game is, 0 to 1.
    pub fn volume(&self) -> f32 {
        self.volume.value() as f32 / 100.0
    }

    /// How loud the music is, 0 to 1.
    pub fn music(&self) -> f32 {
        self.music.value() as f32 / 100.0
    }

    /// Whether the mouse looks up when it is pulled back.
    pub fn inverted(&self) -> bool {
        self.invert.checked
    }

    /// Whether the player is writing in one of the fields.
    pub fn writing(&self) -> bool {
        self.name.focused() || self.code.focused() || self.waiting.is_some()
    }

    fn blob(&self) -> Vec<u8> {
        let mut b = alloc::vec![
            KEPT_VERSION,
            self.sense.value() as u8,
            self.volume.value() as u8,
            u8::from(self.invert.checked),
            self.mode.selected as u8,
            self.maps[0].selected as u8,
            self.maps[1].selected as u8,
            self.bots.selected as u8,
            u8::from(self.takeover.checked),
            self.maps[2].selected as u8,
            self.music.value() as u8,
        ];
        let name = self.name.text().as_bytes();
        b.push(name.len().min(48) as u8);
        b.extend_from_slice(&name[..name.len().min(48)]);
        b
    }

    /// Take up what was kept at an earlier visit, if anything was.
    fn load(&mut self) {
        let mut b = [0u8; 64];
        let Ok(n) = state_get(KEPT, &mut b) else {
            return;
        };
        let b = &b[..n.min(64)];
        // What was kept in the first layout is taken up but the map: the
        // maps were counted otherwise then.
        // The second layout had no map for the last one standing.
        // The third had no strength for the music.
        let name_at = match b.first() {
            Some(1) if b.len() >= 8 => 7,
            Some(2) if b.len() >= 10 => 9,
            Some(3) if b.len() >= 11 => 10,
            Some(&KEPT_VERSION) if b.len() >= 12 => 11,
            _ => return,
        };
        self.sense.set_value(i32::from(b[1]).clamp(1, 100));
        self.volume.set_value(i32::from(b[2]).clamp(0, 100));
        self.invert.checked = b[3] != 0;
        self.mode.selected = usize::from(b[4]).min(GAMES.len() - 1);
        if name_at >= 9 {
            self.maps[0].selected = usize::from(b[5]).min(self.maps[0].len() - 1);
            self.maps[1].selected = usize::from(b[6]).min(self.maps[1].len() - 1);
            self.bots.selected = usize::from(b[7]).min(3);
            self.takeover.checked = b[8] != 0;
            if name_at >= 10 {
                self.maps[2].selected = usize::from(b[9]).min(self.maps[2].len() - 1);
            }
            if name_at >= 11 {
                self.music.set_value(i32::from(b[10]).clamp(0, 100));
            }
        } else {
            self.bots.selected = usize::from(b[6]).min(3);
        }
        let len = usize::from(b[name_at]).min(b.len() - name_at - 1);
        if let Ok(name) = core::str::from_utf8(&b[name_at + 1..name_at + 1 + len]) {
            if !name.trim().is_empty() {
                self.name.set_text(name);
            }
        }
        self.kept = self.blob();
    }

    /// Keep the settings and the name, if they have changed and the page
    /// may keep anything.
    pub fn keep(&mut self) {
        let b = self.blob();
        if b != self.kept {
            let _ = state_put(KEPT, &b);
            self.kept = b;
        }
    }

    /// Where everything is in a window of `ww` by `wh`.
    pub fn places(&self, ww: f32, wh: f32, shown: Shown) -> Places {
        let start = shown == Shown::Start;
        let pw = (ww - 24.0).clamp(300.0, 940.0);
        let ph = (wh - 24.0).clamp(300.0, if start { 560.0 } else { 540.0 });
        let panel = Rect::new((ww - pw) / 2.0, (wh - ph) / 2.0, pw, ph);
        let pad = 20.0;
        let gap = 18.0;
        let top = panel.y + if start { 84.0 } else { 62.0 };
        let cw = (pw - 2.0 * pad - 2.0 * gap) / 3.0;
        let ch = panel.y + ph - 76.0 - top;
        let col = |k: usize| Rect::new(panel.x + pad + k as f32 * (cw + gap), top, cw, ch);
        let cols = [col(0), col(1), col(2)];
        // Inside a column: a title, then rows.
        let row = |c: Rect, y: f32, h: f32| Rect::new(c.x + 12.0, c.y + y, c.w - 24.0, h);
        let radio = 26.0;
        let maps = self.map().len() as f32;
        let (a, b, c) = (cols[0], cols[1], cols[2]);
        let mut p = Places {
            panel,
            title: Rect::new(panel.x, panel.y + 14.0, pw, if start { 54.0 } else { 34.0 }),
            cols,
            sense: row(c, 62.0, 30.0),
            volume: row(c, 124.0, 30.0),
            music: row(c, 186.0, 30.0),
            invert: row(c, 228.0, 26.0),
            controls: row(c, 268.0, 38.0),
            keys: Rect::new(panel.x + pad, panel.y + ph - 66.0, pw - 2.0 * pad, 56.0),
            ..Places::default()
        };
        // The room's choices: the game, the maps of that game beside the
        // bots, and under them whether a bot may be taken over.
        let choices = |p: &mut Places, y: f32| {
            p.map = row(b, y, maps * radio);
            // The maps a little wider than the bots: "Bangården" on one
            // line in a window 800 wide.
            p.map.w = (b.w - 24.0) * 0.6 - 6.0;
            p.bots = Rect::new(
                p.map.x + p.map.w + 6.0,
                b.y + y,
                (b.w - 24.0) * 0.4,
                4.0 * radio,
            );
            p.takeover = row(b, y + maps.max(4.0) * radio + 8.0, 26.0);
        };
        if start {
            p.name_label = row(a, 40.0, 18.0);
            p.name = row(a, 60.0, 34.0);
            p.mode = row(a, 130.0, GAMES.len() as f32 * radio);
            p.play = row(a, ch - 58.0, 46.0);
            // Under the games, a line of what the chosen one is, and then
            // the rooms where people play (granskning 0064, fynd 5).
            for (k, r) in p.listed.iter_mut().enumerate() {
                *r = row(
                    a,
                    130.0 + GAMES.len() as f32 * radio + 46.0 + k as f32 * 28.0,
                    26.0,
                );
            }
            p.code_label = row(b, 40.0, 18.0);
            p.code = row(b, 60.0, 34.0);
            choices(&mut p, 130.0);
            p.room = row(b, ch - 58.0, 46.0);
        } else {
            p.resume = row(a, 44.0, 46.0);
            p.leave = row(a, 100.0, 38.0);
            p.mode = row(b, 62.0, GAMES.len() as f32 * radio);
            choices(&mut p, 62.0 + GAMES.len() as f32 * radio + 10.0);
            p.apply = row(b, ch - 50.0, 38.0);
            p.restart = row(a, ch - 50.0, 38.0);
        }
        p
    }

    /// Where the page of the keys has each act's two places, and its two
    /// buttons, in `p`'s panel.
    fn key_places(p: &Places) -> ([[Rect; 2]; keys::act::ACTS], Rect, Rect) {
        let panel = p.panel;
        let half = act::ACTS.div_ceil(2);
        let pad = 24.0;
        let cw = (panel.w - 3.0 * pad) / 2.0;
        let top = panel.y + 66.0;
        let room = panel.h - 66.0 - 110.0;
        let rh = (room / half as f32).min(30.0);
        let mut boxes = [[Rect::default(); 2]; act::ACTS];
        for (a, place) in boxes.iter_mut().enumerate() {
            let x = panel.x + pad + (a / half) as f32 * (cw + pad);
            let y = top + (a % half) as f32 * rh;
            let kw = (cw * 0.62 - 8.0) / 2.0;
            let kx = x + cw * 0.38;
            place[0] = Rect::new(kx, y + 2.0, kw, rh - 4.0);
            place[1] = Rect::new(kx + kw + 8.0, y + 2.0, kw, rh - 4.0);
        }
        let by = panel.y + panel.h - 96.0;
        let bw = 200.0f32.min((panel.w - 3.0 * pad) / 2.0);
        let mid = panel.x + panel.w / 2.0;
        (
            boxes,
            Rect::new(mid - bw - pad / 2.0, by, bw, 40.0),
            Rect::new(mid + pad / 2.0, by, bw, 40.0),
        )
    }

    /// Whether `(x, y)` is in the menu's panel.
    pub fn over(&self, p: &Places, x: f32, y: f32) -> bool {
        p.panel.contains(x, y)
    }

    /// The open rooms where people play that the start menu lists, the
    /// fullest first: game, number and how many, as many as there is
    /// room for above the play button.
    fn listed(&self, p: &Places) -> Vec<(usize, usize, u8)> {
        let mut all: Vec<(usize, usize, u8)> = Vec::new();
        // Not a full one: a click would not go in (granskning 0064, fynd 3).
        for (g, rooms) in self.played.iter().enumerate() {
            for (n, &players) in rooms.iter().enumerate() {
                if players > 0 && usize::from(players) < arena_rules::SLOTS {
                    all.push((g, n, players));
                }
            }
        }
        all.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
        let fits = p
            .listed
            .iter()
            .filter(|r| r.y + r.h + 6.0 <= p.play.y)
            .count();
        all.truncate(fits);
        all
    }

    /// Hand `event` to the menu; what the player did with it.
    pub fn event(&mut self, ui: &mut Input<'_>, p: &Places, shown: Shown) -> Act {
        if self.editing {
            self.keys_event(ui, p);
            return Act::Nothing;
        }
        let t = &self.theme;
        let mut act = Act::Nothing;
        let game = self.mode.selected.min(GAMES.len() - 1);
        match shown {
            Shown::Start => {
                if self.name.event(ui, p.name, t).activated() {
                    act = Act::Play;
                }
                if self.code.event(ui, p.code, t).activated() {
                    act = Act::Room;
                }
                self.mode.event(ui, p.mode, t);
                self.maps[game].event(ui, p.map, t);
                self.bots.event(ui, p.bots, t);
                if game_of(game) != mode::LAST {
                    self.takeover.event(ui, p.takeover, t);
                }
                if self.play.event(ui, p.play, t).activated() {
                    act = Act::Play;
                }
                if self.room.event(ui, p.room, t).activated() {
                    act = Act::Room;
                }
                for (k, (g, n, _)) in self.listed(p).into_iter().enumerate() {
                    if self.join[k].event(ui, p.listed[k], t).activated() {
                        act = Act::Join(g, n);
                    }
                }
            }
            Shown::Pause { host } => {
                if self.resume.event(ui, p.resume, t).activated() {
                    act = Act::Resume;
                }
                if self.leave.event(ui, p.leave, t).activated() {
                    act = Act::Leave;
                }
                if host {
                    self.mode.event(ui, p.mode, t);
                    self.maps[game].event(ui, p.map, t);
                    self.bots.event(ui, p.bots, t);
                    if game_of(game) != mode::LAST {
                        self.takeover.event(ui, p.takeover, t);
                    }
                    if self.apply.event(ui, p.apply, t).activated() {
                        act = Act::SetUp;
                    }
                    // Once to ask, again to start the match afresh: it is
                    // everyone's match (granskning 0064).
                    if self.restart.event(ui, p.restart, t).activated() {
                        if self.confirm_restart {
                            act = Act::Restart;
                        }
                        self.confirm_restart = !self.confirm_restart;
                    }
                }
            }
        }
        self.sense.event(ui, p.sense, t);
        self.volume.event(ui, p.volume, t);
        self.music.event(ui, p.music, t);
        self.invert.event(ui, p.invert, t);
        if self.controls.event(ui, p.controls, t).activated() {
            self.editing = true;
            self.moved = None;
            self.waiting = None;
        }
        act
    }

    /// An event on the page of the keys: a click on a place waits for a
    /// key or button for it; a click while one waits is that button.
    fn keys_event(&mut self, ui: &mut Input<'_>, p: &Places) {
        let (boxes, reset, done) = Self::key_places(p);
        // The wheel turned while a place waits: up or down is set.
        if let Event::Scroll { dy, .. } = ui.event() {
            if self.waiting.is_some() && dy != 0.0 {
                self.press(if dy > 0.0 {
                    keys::WHEEL_UP
                } else {
                    keys::WHEEL_DOWN
                });
                ui.take();
                return;
            }
        }
        if let Event::PointerDown { x, y, button, .. } = ui.event() {
            if self.waiting.is_some() {
                self.press(keys::MOUSE + button);
                ui.take();
                return;
            }
            for (a, place) in boxes.iter().enumerate() {
                for (j, r) in place.iter().enumerate() {
                    if r.contains(x, y) {
                        self.waiting = Some((a, j));
                        ui.take();
                        return;
                    }
                }
            }
        }
        let t = &self.theme;
        if self.reset.event(ui, reset, t).activated() {
            self.keys.reset();
            self.keys.keep();
        }
        if self.done.event(ui, done, t).activated() {
            self.editing = false;
            self.waiting = None;
        }
    }

    /// Close the page of the keys, if it is up: Escape there.
    pub fn close_keys(&mut self) -> bool {
        let was = self.editing;
        self.editing = false;
        self.waiting = None;
        was
    }

    /// Draw the menu. `said` is a line for the player (why the page is
    /// not in a room, or what it is doing), `code` the room's code and
    /// `plays` what the room plays, for one who is not its host.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        f: &mut Frame,
        p: &Places,
        shown: Shown,
        said: &str,
        code: &str,
        plays: Setup,
        no_lock: bool,
    ) -> Result<(), VyError> {
        if self.editing {
            return self.draw_keys(f, p);
        }
        let t = &self.theme;
        f.rect(p.panel, 0.0, PANEL)?;
        for c in p.cols {
            f.rect(c, 0.0, CARD)?;
        }
        let head = |f: &mut Frame, c: Rect, text: &str| {
            f.text(c.x + 12.0, c.y + 10.0, 0.0, self.title, text)
        };
        let label = |f: &mut Frame, r: Rect, text: &str| f.text(r.x, r.y, 0.0, self.label, text);
        let game = self.mode.selected.min(GAMES.len() - 1);
        let maps: Vec<&str> = core::iter::once("Alla i tur")
            .chain(maps_of(game).iter().map(|&k| MAPS[usize::from(k)].name))
            .collect();
        let bots = ["Inga", "Lätta", "Medel", "Svåra"];
        let games = ["Utslagning", "Zoner", "Sist kvar"];
        // What the chosen game is, in a line, and in a few.
        let short = match game {
            1 => "Lagen anfaller varannan runda.",
            2 => "Var och en för sig på en stor bana.",
            _ => "Två lag om fem.",
        };
        let about = match game {
            1 => "Lagen anfaller varannan runda. Anfallarna vinner rundan om de tar en av två zoner och håller den i 25 sekunder, försvararna om tiden går ut. Ett lag som slås ut har förlorat rundan. Egna, större banor.",
            2 => "Var och en för sig på en stor bana. Du vaknar med en kniv, hittar vapen där de ligger och går in i husen och upp i tornet. En ring drar ihop sig och skadar den som är utanför. Den sista som står vinner.",
            _ => "Två lag om fem. Laget som slår ut det andra vinner rundan.",
        };
        let (a, b, c) = (p.cols[0], p.cols[1], p.cols[2]);
        let take = "Den som är ute får ta över en bot";
        match shown {
            Shown::Start => {
                f.text_centred(p.title, self.head, "Arena")?;
                head(f, a, "Spela")?;
                let listed = self.listed(p);
                label(f, p.name_label, "Namn")?;
                self.name
                    .draw(f, p.name, t, Label::hidden("Namn"), "Ditt namn")?;
                label(f, Rect::new(p.mode.x, p.mode.y - 22.0, 0.0, 0.0), "Spel")?;
                self.mode.draw(f, p.mode, t, &games)?;
                if listed.is_empty() {
                    f.text(
                        p.mode.x,
                        p.mode.y + p.mode.h + 10.0,
                        p.mode.w,
                        self.dim,
                        about,
                    )?;
                } else {
                    f.text(
                        p.mode.x,
                        p.mode.y + p.mode.h + 6.0,
                        p.mode.w,
                        self.dim,
                        short,
                    )?;
                    // Where people play now, the fullest first: a click
                    // goes in. Where the game's name makes the row too
                    // long for its button, the room's code says it.
                    label(
                        f,
                        Rect::new(p.mode.x, p.listed[0].y - 20.0, 0.0, 0.0),
                        "Spelas nu",
                    )?;
                    for (k, (g, n, players)) in listed.into_iter().enumerate() {
                        let r = p.listed[k];
                        let mut text = format!("{} {} · {} spelare", games[g], n + 1, players);
                        let wide =
                            text_measure(t.button_secondary, 0.0, &text).map_or(0.0, |m| m.w);
                        if wide > r.w - 16.0 {
                            text = format!("{}{} · {} spelare", crate::PUBLIC[g], n + 1, players);
                        }
                        self.join[k].draw(f, r, t, &text)?;
                    }
                }
                self.play.draw(f, p.play, t, "Spela nu")?;
                head(f, b, "Eget rum")?;
                label(f, p.code_label, "Rumskod (tom ger en ny)")?;
                self.code
                    .draw(f, p.code, t, Label::hidden("Rumskod"), "t.ex. KATT")?;
                label(f, Rect::new(p.map.x, p.map.y - 22.0, 0.0, 0.0), "Bana")?;
                self.maps[game].draw(f, p.map, t, &maps)?;
                label(f, Rect::new(p.bots.x, p.bots.y - 22.0, 0.0, 0.0), "Bottar")?;
                self.bots.draw(f, p.bots, t, &bots)?;
                if game_of(game) != mode::LAST {
                    self.takeover.draw(f, p.takeover, t, take)?;
                }
                self.room.draw(f, p.room, t, "Gå med eller skapa")?;
            }
            Shown::Pause { host } => {
                f.text_centred(p.title, self.title, "Paus")?;
                head(f, a, "Rummet")?;
                self.resume.draw(f, p.resume, t, "Fortsätt")?;
                self.leave.draw(f, p.leave, t, "Lämna rummet")?;
                if !code.is_empty() {
                    f.text(
                        a.x + 12.0,
                        p.leave.y + 52.0,
                        0.0,
                        self.label,
                        &format!("Rumskod: {code}"),
                    )?;
                    f.text(
                        a.x + 12.0,
                        p.leave.y + 72.0,
                        a.w - 24.0,
                        self.dim,
                        "Ge koden till den du vill spela med.",
                    )?;
                }
                // In the left column, and before the right one for a
                // reader of the screen (granskning 0064).
                if host {
                    let restart = if self.confirm_restart {
                        "Klicka igen för att starta om"
                    } else {
                        "Starta om matchen"
                    };
                    self.restart.draw(f, p.restart, t, restart)?;
                }
                head(f, b, "Rummet spelar")?;
                if host {
                    self.mode.draw(f, p.mode, t, &games)?;
                    self.maps[game].draw(f, p.map, t, &maps)?;
                    self.bots.draw(f, p.bots, t, &bots)?;
                    if game_of(game) != mode::LAST {
                        self.takeover.draw(f, p.takeover, t, take)?;
                    }
                    self.apply.draw(f, p.apply, t, "Byt (ny match)")?;
                } else {
                    let lines = [
                        format!("Spel: {}", games[choice_of(plays.mode)]),
                        format!(
                            "Bana: {}",
                            if plays.map == ANY_MAP {
                                "Alla i tur"
                            } else {
                                MAPS[usize::from(plays.map) % MAPS.len()].name
                            }
                        ),
                        format!(
                            "Bottar: {}",
                            if plays.fill {
                                bots[usize::from(plays.bots.min(2)) + 1]
                            } else {
                                bots[0]
                            }
                        ),
                        format!(
                            "Ta över bottar: {}",
                            if plays.takeover && plays.mode != mode::LAST {
                                "ja"
                            } else {
                                "nej"
                            }
                        ),
                        String::from("Värden bestämmer."),
                    ];
                    for (k, line) in lines.iter().enumerate() {
                        f.text(
                            b.x + 12.0,
                            b.y + 46.0 + k as f32 * 24.0,
                            b.w - 24.0,
                            if k < 4 { self.theme.text } else { self.dim },
                            line,
                        )?;
                    }
                }
            }
        }
        head(f, c, "Inställningar")?;
        label(
            f,
            Rect::new(p.sense.x, p.sense.y - 20.0, 0.0, 0.0),
            "Musens känslighet",
        )?;
        self.sense.draw(f, p.sense, t, "Musens känslighet")?;
        label(
            f,
            Rect::new(p.volume.x, p.volume.y - 20.0, 0.0, 0.0),
            "Ljudstyrka",
        )?;
        self.volume.draw(f, p.volume, t, "Ljudstyrka")?;
        label(f, Rect::new(p.music.x, p.music.y - 20.0, 0.0, 0.0), "Musik")?;
        self.music.draw(f, p.music, t, "Musik")?;
        self.invert.draw(f, p.invert, t, "Omvänd mus")?;
        self.controls.draw(
            f,
            p.controls,
            t,
            // Shorter where the whole does not fit.
            if p.controls.w >= 240.0 {
                "Tangenter och knappar …"
            } else {
                "Tangenter …"
            },
        )?;
        // The keys, as they are set, and what the page has to say.
        let k = &self.keys;
        let keys: [String; 3] = if no_lock {
            [
                String::from("Musen kan inte låsas här: piltangenterna vrider."),
                format!(
                    "{} {} {} {} går · {} hoppar · {} duckar · {} smyger · {} skjuter",
                    k.first(act::FORWARD),
                    k.first(act::LEFT),
                    k.first(act::BACK),
                    k.first(act::RIGHT),
                    k.first(act::JUMP),
                    k.first(act::DUCK),
                    k.first(act::WALK),
                    k.first(act::FIRE)
                ),
                format!(
                    "{} köper · {} granskar · {} släpper vapnet · {} ställningen · Escape pausar",
                    k.first(act::SHOP),
                    k.first(act::INSPECT),
                    k.first(act::DROP),
                    k.first(act::SCORES)
                ),
            ]
        } else {
            [
                String::from("Musen vrider. Håll in för att kasta längre."),
                format!(
                    "{} {} {} {} går · {} hoppar · {} duckar · {} smyger · {} laddar · {} köper",
                    k.first(act::FORWARD),
                    k.first(act::LEFT),
                    k.first(act::BACK),
                    k.first(act::RIGHT),
                    k.first(act::JUMP),
                    k.first(act::DUCK),
                    k.first(act::WALK),
                    k.first(act::RELOAD),
                    k.first(act::SHOP)
                ),
                format!(
                    "{} tar upp ett vapen eller tar över en bot · {} granskar · {} släpper · {} ställningen · Escape pausar",
                    k.first(act::USE),
                    k.first(act::INSPECT),
                    k.first(act::DROP),
                    k.first(act::SCORES)
                ),
            ]
        };
        let said_h = if said.is_empty() { 0.0 } else { 20.0 };
        if !said.is_empty() {
            f.text_centred(
                Rect::new(p.keys.x, p.keys.y - 4.0, p.keys.w, 18.0),
                self.label,
                said,
            )?;
        }
        for (k, line) in keys.iter().enumerate() {
            if said_h > 0.0 && k == 2 {
                break;
            }
            f.text_centred(
                Rect::new(
                    p.keys.x,
                    p.keys.y + said_h + k as f32 * 18.0,
                    p.keys.w,
                    16.0,
                ),
                self.dim,
                line,
            )?;
        }
        Ok(())
    }

    /// The page of the keys: each act, with its two places.
    fn draw_keys(&mut self, f: &mut Frame, p: &Places) -> Result<(), VyError> {
        let t = &self.theme;
        f.rect(p.panel, 0.0, PANEL)?;
        f.text_centred(
            Rect::new(p.panel.x, p.panel.y + 16.0, p.panel.w, 30.0),
            self.title,
            "Tangenter och knappar",
        )?;
        let (boxes, reset, done) = Self::key_places(p);
        for (a, place) in boxes.iter().enumerate() {
            let name_x = p.panel.x
                + 24.0
                + if a >= act::ACTS.div_ceil(2) {
                    (p.panel.w - 72.0) / 2.0 + 24.0
                } else {
                    0.0
                };
            f.text(name_x, place[0].y + 4.0, 0.0, self.label, keys::NAMES[a])?;
            for (j, r) in place.iter().enumerate() {
                let waits = self.waiting == Some((a, j));
                f.rect(
                    *r,
                    0.0,
                    if waits {
                        Color::rgb(0x3A, 0x4C, 0x70)
                    } else {
                        CARD
                    },
                )?;
                let text = if waits {
                    String::from("tryck …")
                } else {
                    keys::key_name(self.keys.set[a][j])
                };
                f.text_centred(
                    Rect::new(r.x, r.y + (r.h - 18.0) / 2.0, r.w, 18.0),
                    if self.keys.set[a][j] == keys::NONE && !waits {
                        self.dim
                    } else {
                        t.text
                    },
                    &text,
                )?;
            }
        }
        self.reset.draw(f, reset, t, "Som från början")?;
        self.done.draw(f, done, t, "Klar")?;
        let said = match self.moved {
            Some((code, b)) => format!(
                "{} gjorde förut \"{}\": den rutan är nu tom.",
                keys::key_name(code),
                keys::NAMES[b.min(keys::act::ACTS - 1)]
            ),
            None => String::from(
                "Klicka på en ruta och tryck en tangent eller musknapp, eller rulla hjulet. Backsteg tömmer rutan, Escape låter den vara.",
            ),
        };
        f.text_centred(
            Rect::new(p.panel.x, reset.y + 48.0, p.panel.w, 18.0),
            if self.moved.is_some() {
                self.label
            } else {
                self.dim
            },
            &said,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room's code is what the server takes: letters and digits in
    /// capitals, eight at most, whatever was typed.
    #[test]
    fn a_code_is_letters_and_digits_in_capitals() {
        assert_eq!(room_code("katt 12!"), "KATT12");
        assert_eq!(room_code("  "), "");
        assert_eq!(room_code("räven"), "RVEN");
        assert_eq!(room_code("abcdefghijk"), "ABCDEFGH");
    }

    /// Every choice in the menu is a setup the rules take as it is, and
    /// shows as the same choice again; each game's maps are its own.
    #[test]
    fn the_choices_make_a_setup_and_a_setup_shows_as_the_choices() {
        for game in 0..2 {
            for map in 0..=maps_of(game).len() {
                for bots in 0..4 {
                    for takeover in [false, true] {
                        let setup = setup_of(game, map, bots, takeover);
                        assert_eq!(setup, setup.clean(), "{game} {map} {bots}");
                        if setup.map != ANY_MAP {
                            assert!(MAPS[usize::from(setup.map)].plays(setup.mode));
                        }
                        // Without bots their level is not a choice.
                        let back = chosen(setup);
                        assert_eq!(back, (game, map, bots, takeover), "{setup:?}");
                    }
                }
            }
        }
        assert_eq!(setup_of(1, 0, 2, true).mode, mode::ZONES);
        assert_eq!(
            setup_of(0, 0, 0, true),
            Setup {
                fill: false,
                bots: 0,
                ..Setup::DEFAULT
            }
        );
        assert_eq!(setup_of(0, 0, 2, true), Setup::DEFAULT);
        assert_eq!(chosen(Setup::DEFAULT), (0, 0, 2, true));
        assert!(maps_of(1).len() >= 2 && maps_of(0).len() >= 4);
    }

    /// The slider's steps go from the least turning to the most, each
    /// more than the one before, and it begins near where the game's
    /// mouse always was (4.5).
    #[test]
    fn the_mouse_is_quicker_step_by_step() {
        assert!((sense_of(1) - SENSE_LEAST).abs() < 1e-9);
        assert!((sense_of(100) - SENSE_MOST).abs() < 1e-6);
        for v in 1..100 {
            assert!(sense_of(v + 1) > sense_of(v) * 1.03);
        }
        assert!(
            (sense_of(SENSE_FIRST) - 4.5).abs() < 0.3,
            "{}",
            sense_of(SENSE_FIRST)
        );
    }
}
