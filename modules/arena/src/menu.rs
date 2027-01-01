//! The start menu and the pause menu: who the player is, what to play
//! and with whom, and how the mouse and the sound are set.
//!
//! The page does not go into a room by itself. Both menus are a bar along
//! the top of the window, with the game's name, what one may do in it, and
//! who the player is or the way back into the game and out of the room. The
//! start menu opens on the games themselves, large over the archipelago
//! (Arena 37): one is chosen and played at once, and beside them are the
//! rooms where people play, when there are any, as the server tells of them.
//! Under the bar's other names a panel has a room of one's own behind a code
//! to give to friends, the settings and the keys. In a room, with the mouse
//! free, the pause menu has what the room plays (which its host may change),
//! the settings and the keys. The settings and the name are kept between
//! visits when the page may keep anything (capability `storage`); what each
//! key and button does is
//! [`crate::keys`].

use crate::keys::{self, act, Keys};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::maps::{self, MAPS};
use arena_rules::wire::Info;
use arena_rules::{mode, Phase, Setup, ANY_MAP};
use vy_sdk::event::key;
use vy_sdk::hud::{shade, Side};
use vy_sdk::prelude::*;
use vy_sdk::sem::Role;
use vy_sdk::ui::{
    Button, Checkbox, Input, Label, List, Palette, RadioGroup, Rows, Slider, TextBox, Theme,
};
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
/// The layout of what is kept on the server under the player's account
/// ([`Menu::account_blob`]).
const ACCOUNT_VERSION: u8 = 1;

/// What the player did in a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// Into a room of someone's own that its host shows in the list, by
    /// its code.
    JoinCode(String),
}

/// The open rooms a game has: each has a code of the game's and its
/// number (the page's `PUBLIC`).
pub const OPEN_ROOMS: usize = 9;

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

/// What the panel beside the bar shows: in the start menu playing (a
/// game at once, or a room from the list), a room of one's own, the
/// settings or the keys; in the pause menu the room, the settings or the
/// keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Play,
    Own,
    Settings,
    Keys,
}

/// The tabs of each menu, in the bar's order, and what the bar calls
/// them. (In the pause menu the second is the room.)
const START_TABS: [Tab; 4] = [Tab::Play, Tab::Own, Tab::Settings, Tab::Keys];
const PAUSE_TABS: [Tab; 3] = [Tab::Own, Tab::Settings, Tab::Keys];

/// A room the server's list tells of (`list`, docs/multiplayer): its
/// code, one of the page's open rooms (game and number) or someone's own
/// that its host shows, how many players are in it, and what it plays,
/// as its module says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub code: String,
    pub open: Option<(usize, usize)>,
    pub players: u8,
    pub info: Option<Info>,
}

/// Whether a room the server told of has no place for another person:
/// as many play in it as its game takes, or as a room takes when the
/// server said nothing of its game.
fn full(r: &Listed) -> bool {
    let places = r
        .info
        .map(|i| i.mode)
        .or(r.open.map(|(g, _)| game_of(g)))
        .map_or(arena_rules::SIDES, arena_rules::places_of);
    usize::from(r.players) >= places
}

/// Where everything in a menu is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Places {
    /// The bar along the top, and the panel under it: of the tab to play,
    /// that of the rooms.
    pub bar: Rect,
    pub panel: Rect,
    /// The game's name, first in the bar.
    pub title: Rect,
    /// Where the page says what is the matter, at the foot of the window.
    said: Rect,
    /// The panel is low: less between what is in it, and shorter words.
    low: bool,
    /// Where a tab's own begins in the panel.
    top: f32,
    pub(crate) nav: [Rect; 4],
    name: Rect,
    name_label: Rect,
    /// The games, and what is to be read against the picture with them.
    games: Rect,
    code: Rect,
    code_label: Rect,
    mode: Rect,
    map: Rect,
    bots: Rect,
    takeover: Rect,
    show: Rect,
    about: Rect,
    seat: Rect,
    pub(crate) play: Rect,
    room: Rect,
    resume: Rect,
    leave: Rect,
    apply: Rect,
    pub(crate) restart: Rect,
    /// The list of the rooms where people play, and the way into the
    /// one chosen in it.
    pub(crate) list: Rect,
    pub(crate) join: Rect,
    sense: Rect,
    volume: Rect,
    music: Rect,
    invert: Rect,
    /// The lines of help at the foot of the playing tab.
    keys: Rect,
}

pub struct Menu {
    theme: Theme,
    /// The game's name first in the bar, and smaller in a small window.
    head: StyleId,
    head_small: StyleId,
    title: StyleId,
    /// A game's name on the tab to play, the chosen one's and another's.
    game_on: StyleId,
    game_off: StyleId,
    nav_on: StyleId,
    nav_off: StyleId,
    label: StyleId,
    dim: StyleId,
    warn: StyleId,
    key: StyleId,
    key_on: StyleId,
    name: TextBox,
    code: TextBox,
    mode: RadioGroup,
    /// The maps of each game, each in turn first.
    maps: [RadioGroup; GAMES.len()],
    /// The seat asked for in a race (`SEAT_NAMES`).
    pub seat: RadioGroup,
    bots: RadioGroup,
    takeover: Checkbox,
    /// A room of one's own is shown in the list for anyone to come in.
    pub show: Checkbox,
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
    /// The bar's tabs, and which is up. (One the keyboard is on has a ring;
    /// a click shows what it chose without one.)
    nav: [Button; 4],
    /// What the keyboard is on, if it was the keyboard that went there.
    keyed: Option<NodeId>,
    pub tab: Tab,
    /// How many play in each open room, by game and number, as the
    /// server last said.
    pub played: [[u8; OPEN_ROOMS]; GAMES.len()],
    /// The rooms the server last told of, the fullest first, and the
    /// list they are shown in.
    pub rooms: Vec<Listed>,
    /// The server has told of them.
    heard: bool,
    pub list: List,
    join: Button,
    /// What each key does; the page reads them.
    pub keys: Keys,
    /// "Starta om matchen" was pressed once: a second press starts the
    /// match afresh (granskning 0064).
    pub confirm_restart: bool,
    /// The place waiting for a key on the tab of the keys, if one is: an
    /// act and which of its two.
    waiting: Option<(usize, usize)>,
    /// The last key set that another act had, and that act.
    moved: Option<(i32, usize)>,
    reset: Button,
    /// What was last kept, so that it is kept again only when it changed.
    kept: Vec<u8>,
}

/// The menu's colours: a bar near black, a panel a little lighter and
/// cards on it lighter again, lines between, and amber where something
/// is chosen. Every surface is opaque and square, but for the shade behind
/// the games of the start menu, where nobody is playing: one that is neither
/// goes through the client's raster pipeline at sixteen times the cost a
/// pixel, and a menu over the world was most of what a frame may cost to
/// draw (granskning 0052, fynd 1).
const BAR: Color = Color::rgb(0x10, 0x11, 0x13);
const PANEL: Color = Color::rgb(0x18, 0x19, 0x1C);
const CARD: Color = Color::rgb(0x22, 0x24, 0x28);
const LINE: Color = Color::rgb(0x33, 0x35, 0x3A);
const AMBER: Color = Color::rgb(0xF0, 0xA2, 0x3A);

/// The controls' colours, for the SDK's controls: amber on near black.
const PALETTE: Palette = Palette {
    surface: Color::rgb(0x26, 0x28, 0x2C),
    ink: Color::rgb(0xEE, 0xEC, 0xE6),
    muted: Color::rgb(0x9C, 0x99, 0x92),
    placeholder: Color::rgb(0x78, 0x75, 0x6E),
    border: Color::rgb(0x4A, 0x4C, 0x52),
    accent: AMBER,
    on_accent: Color::rgb(0x18, 0x14, 0x0C),
    ring: Color::rgb(0xFF, 0xD8, 0x8C),
    selection: Color::rgb(0x5A, 0x44, 0x22),
    track: Color::rgb(0x3A, 0x3C, 0x41),
    rule: LINE,
};

/// How many rooms are seen at once beside the games, and how high each is.
const ROOMS: usize = 5;
const ROOM_ROW: f32 = 40.0;

/// The game's names, in the order of [`GAMES`].
pub const GAME_NAMES: [&str; 5] = ["Utslagning", "Zoner", "Sist kvar", "Flaggan", "Racet"];

/// How many play in each, beside its name.
const GAME_TEAMS: [&str; 5] = [
    "fem mot fem",
    "fem mot fem, anfall och försvar",
    "var och en för sig",
    "en mot en",
    "sex lag om två",
];

/// The seats a player may ask for in a race (Arena 32), in the order
/// `wire::write_join_seat` numbers them: either, a rider's, a
/// passenger's.
/// (Where the player begins: the two on a bike change places after
/// every lap.)
pub const SEAT_NAMES: [&str; 3] = [
    "Vilken plats som helst",
    "Börja som förare",
    "Börja som passagerare",
];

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
pub const GAMES: [u8; 5] = [mode::OUT, mode::ZONES, mode::LAST, mode::FLAG, mode::RACE];

/// The game of choice `game` (0 out, 1 zones, 2 the last one standing, 3
/// the flag).
fn game_of(game: usize) -> u8 {
    GAMES[game.min(GAMES.len() - 1)]
}

/// The choice of game `mode`.
pub fn choice_of(game: u8) -> usize {
    GAMES.iter().position(|&g| g == game).unwrap_or(0)
}

/// Whether one who is out may take over a bot in `game`: not where
/// everyone is on their own, nor in the game of the flag, where one who
/// is out comes back.
fn takes_over(game: u8) -> bool {
    game != mode::LAST && game != mode::FLAG && game != mode::RACE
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
        // (A race always has its seats filled, Arena 32.)
        fill: bots > 0 || game_of(game) == mode::RACE,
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
        let ink = PALETTE.ink;
        let mut theme = Theme::custom(PALETTE, Font::Sans, 15.0)?;
        theme.radius = 0.0;
        let mut menu = Menu {
            theme,
            head: text_style(Font::Sans, 42.0, 800, ink)?,
            head_small: text_style(Font::Sans, 28.0, 800, ink)?,
            title: text_style(Font::Sans, 22.0, 800, ink)?,
            game_on: text_style(Font::Sans, 24.0, 800, ink)?,
            game_off: text_style(Font::Sans, 24.0, 700, Color::rgb(0xB9, 0xB6, 0xAE))?,
            nav_on: text_style(Font::Sans, 15.0, 800, ink)?,
            nav_off: text_style(Font::Sans, 15.0, 700, PALETTE.muted)?,
            label: text_style(Font::Sans, 13.0, 700, Color::rgb(0xC9, 0xC5, 0xBB))?,
            dim: text_style(Font::Sans, 13.0, 400, PALETTE.muted)?,
            warn: text_style(Font::Sans, 14.0, 700, AMBER)?,
            key: text_style(Font::Sans, 12.0, 700, ink)?,
            key_on: text_style(Font::Sans, 12.0, 800, PALETTE.on_accent)?,
            name: TextBox::new(-1).with_max_len(12).with_text(name),
            code: TextBox::new(-2).with_max_len(8),
            // (From -90: the games are five, and -13 is the button that
            // starts the match afresh, shown with them. The race's maps
            // start at -96 and its seats at -84: -80 to -83 are the tabs.)
            mode: RadioGroup::new(-90, GAMES.len(), 0),
            maps: [
                RadioGroup::new(-20, 1 + maps_of(0).len(), 0),
                RadioGroup::new(-60, 1 + maps_of(1).len(), 0),
                RadioGroup::new(-70, 1 + maps_of(2).len(), 0),
                RadioGroup::new(-75, 1 + maps_of(3).len(), 0),
                RadioGroup::new(-96, 1 + maps_of(4).len(), 0),
            ],
            seat: RadioGroup::new(-84, SEAT_NAMES.len(), 0),
            bots: RadioGroup::new(-30, 4, 2),
            takeover: Checkbox::new(-43, true),
            show: Checkbox::new(-45, false),
            sense: Slider::new(-40, 1, 100, SENSE_FIRST),
            volume: Slider::new(-41, 0, 100, VOLUME_FIRST).with_step(5),
            music: Slider::new(-44, 0, 100, MUSIC_FIRST).with_step(5),
            invert: Checkbox::new(-42, false),
            play: Button::new(-3),
            room: Button::new(-4),
            resume: Button::new(-5),
            leave: Button::secondary(-6),
            apply: Button::secondary(-7),
            restart: Button::secondary(-13),
            nav: [
                Button::secondary(-80),
                Button::secondary(-81),
                Button::secondary(-82),
                Button::secondary(-83),
            ],
            tab: Tab::Play,
            keyed: None,
            played: [[0; OPEN_ROOMS]; GAMES.len()],
            rooms: Vec::new(),
            heard: false,
            list: List::new(ROOM_ROW),
            join: Button::secondary(-14),
            keys: Keys::load(),
            confirm_restart: false,
            waiting: None,
            moved: None,
            reset: Button::secondary(-11),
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

    /// Choose map `k` of the game chosen: 0 each in turn, then its maps in
    /// order (for the tests: a race on Lavinen, Arena 33).
    #[cfg(test)]
    pub fn set_map(&mut self, k: usize) {
        let g = self.mode.selected;
        self.maps[g].selected = k.min(maps_of(g).len());
    }

    /// The game chosen.
    pub fn game(&self) -> u8 {
        game_of(self.mode.selected)
    }

    /// The seat asked for in a race: 0 either, 1 a rider's, 2 a
    /// passenger's (`wire::write_join_seat`).
    pub fn seat(&self) -> u8 {
        self.seat.selected.min(SEAT_NAMES.len() - 1) as u8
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

    /// The tab of the keys up, as its tab in the bar opens it.
    #[cfg(test)]
    pub fn open_keys(&mut self) {
        self.tab = Tab::Keys;
        self.moved = None;
        self.waiting = None;
    }

    /// The rooms the server told of (`list`): the page's open ones and
    /// those its hosts show, the fullest first. How many play in each
    /// open room is kept as well, for a game played at once.
    pub fn told(&mut self, rooms: Vec<Listed>) {
        self.heard = true;
        self.played = [[0; OPEN_ROOMS]; GAMES.len()];
        for r in &rooms {
            if let Some((g, n)) = r.open {
                self.played[g.min(GAMES.len() - 1)][n.min(OPEN_ROOMS - 1)] = r.players;
            }
        }
        let chosen = self
            .list
            .selected()
            .and_then(|k| self.rooms.get(k))
            .map(|r| r.code.clone());
        let mut rooms = rooms;
        rooms.sort_by(|a, b| b.players.cmp(&a.players).then(a.code.cmp(&b.code)));
        self.rooms = rooms;
        // The same room stays chosen when it is still there.
        let at = chosen.and_then(|c| self.rooms.iter().position(|r| r.code == c));
        if at != self.list.selected() {
            let len = self.rooms.len();
            self.list.select(at, Rect::new(0.0, 0.0, 0.0, 400.0), len);
        }
    }

    /// The row of room `k` in the list as it is laid out in `p`.
    #[cfg(test)]
    pub fn room_row(&self, p: &Places, k: usize) -> Rect {
        self.list.row_rect(p.list, k)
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

    /// Whether the keyboard is on a button, which then has Enter.
    pub fn on_a_button(&self) -> bool {
        let of_a_tab = [&self.play, &self.join, &self.room, &self.reset];
        let mut all = self.nav.iter().chain(of_a_tab);
        self.keyed.is_some_and(|n| all.any(|b| b.id() == n))
    }

    pub(crate) fn blob(&self) -> Vec<u8> {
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
        if self.take_up(&b[..n.min(64)]) {
            self.kept = self.blob();
        }
    }

    /// Take up settings and a name kept as [`Menu::blob`] makes them, in
    /// any of its layouts, and say so; nothing of what is not one.
    fn take_up(&mut self, b: &[u8]) -> bool {
        // What was kept in the first layout is taken up but the map: the
        // maps were counted otherwise then.
        // The second layout had no map for the last one standing.
        // The third had no strength for the music.
        let name_at = match b.first() {
            Some(1) if b.len() >= 8 => 7,
            Some(2) if b.len() >= 10 => 9,
            Some(3) if b.len() >= 11 => 10,
            Some(&KEPT_VERSION) if b.len() >= 12 => 11,
            _ => return false,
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
        true
    }

    /// What the page keeps of the player, both parts of it, as it is kept
    /// on the server under the player's account (`account.rs`): the
    /// version, then the settings and the name ([`Menu::blob`]) and the
    /// keys, each with its length first.
    pub fn account_blob(&self) -> Vec<u8> {
        let (menu, keys) = (self.blob(), self.keys.blob());
        let mut b = alloc::vec![ACCOUNT_VERSION, menu.len() as u8];
        b.extend_from_slice(&menu);
        b.push(keys.len() as u8);
        b.extend_from_slice(&keys);
        b
    }

    /// Take up what the server kept under the player's account, and keep
    /// it in the client's store too; nothing of what is not of
    /// [`Menu::account_blob`]'s layout.
    pub fn take_up_account(&mut self, b: &[u8]) {
        let Some((&ACCOUNT_VERSION, rest)) = b.split_first() else {
            return;
        };
        let Some((&m, rest)) = rest.split_first() else {
            return;
        };
        let Some((menu, rest)) = rest.split_at_checked(usize::from(m)) else {
            return;
        };
        let Some((&k, rest)) = rest.split_first() else {
            return;
        };
        if rest.len() != usize::from(k) {
            return;
        }
        self.take_up(menu);
        self.keys.take_up(rest);
        self.keep();
        self.keys.keep();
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

    /// The tabs of the menu shown, in the bar's order.
    fn tabs(shown: Shown) -> &'static [Tab] {
        match shown {
            Shown::Start => &START_TABS,
            Shown::Pause { .. } => &PAUSE_TABS,
        }
    }

    /// The tab up in the menu shown: the pause menu has no tab for
    /// playing, and shows the room in its place.
    fn up(&self, shown: Shown) -> Tab {
        match (shown, self.tab) {
            (Shown::Pause { .. }, Tab::Play) => Tab::Own,
            (_, tab) => tab,
        }
    }

    /// What the bar calls tab `tab` in the menu shown.
    fn tab_name(tab: Tab, shown: Shown) -> &'static str {
        match (tab, shown) {
            (Tab::Play, _) => "Spela",
            (Tab::Own, Shown::Start) => "Eget rum",
            (Tab::Own, Shown::Pause { .. }) => "Rummet",
            (Tab::Settings, _) => "Inställningar",
            (Tab::Keys, _) => "Tangenter",
        }
    }

    /// Where everything is in a window of `ww` by `wh`.
    #[inline(never)]
    pub fn places(&self, ww: f32, wh: f32, shown: Shown) -> Places {
        let start = shown == Shown::Start;
        let up = self.up(shown);
        let m = if ww < 1000.0 { 16.0 } else { 40.0 };
        // The bar: the game's name, the tabs, and last who one is, or the
        // way back into the game and out of the room. In a narrow window
        // the tabs are a row of their own under the others.
        let narrow = ww < 760.0;
        let small = ww < 1000.0 || wh < 500.0;
        let row = if small { 52.0 } else { 72.0 };
        let high = if narrow { row + 40.0 } else { row };
        let mut p = Places {
            bar: Rect::new(0.0, 0.0, ww, high),
            title: Rect::new(m, 0.0, if small { 100.0 } else { 168.0 }, row),
            ..Places::default()
        };
        let tabs = Self::tabs(shown);
        let wide: [f32; 4] = match (start, small) {
            (true, _) if narrow => [50.0, 76.0, 104.0, 88.0],
            (true, false) => [84.0, 112.0, 136.0, 116.0],
            (true, true) => [70.0, 98.0, 130.0, 100.0],
            (false, false) => [104.0, 136.0, 116.0, 0.0],
            (false, true) => [84.0, 130.0, 100.0, 0.0],
        };
        let (mut x, y, h) = if narrow {
            (m - 8.0, row, 40.0)
        } else {
            (p.title.right() + 16.0, 0.0, row)
        };
        for (r, w) in p.nav.iter_mut().zip(wide).take(tabs.len()) {
            *r = Rect::new(x, y, w, h);
            x += w;
        }
        let right = ww - m;
        let left = if narrow { p.title.right() } else { x } + 12.0;
        if start {
            let w = (right - left).clamp(80.0, 190.0);
            p.name = Rect::new(right - w, (row - 34.0) / 2.0, w, 34.0);
            // (What it is called is said beside it where there is room.)
            if right - left > w + 90.0 {
                p.name_label = Rect::new(p.name.x - 78.0, (row - 18.0) / 2.0, 70.0, 18.0);
            }
        } else {
            let w = ((right - left - 8.0) / 2.0).clamp(80.0, 150.0);
            let y = (row - 38.0) / 2.0;
            p.resume = Rect::new(right - w, y, w, 38.0);
            p.leave = Rect::new(right - 2.0 * w - 8.0, y, w, 38.0);
        }
        p.said = Rect::new(m, wh - 40.0, ww - 2.0 * m, 28.0);
        // Under the bar, and over what the page may have to say.
        let under = high + if small { 12.0 } else { 28.0 };
        let foot = wh - 48.0;
        if up == Tab::Play {
            self.places_play(&mut p, (m, right), (under, foot), narrow);
            return p;
        }
        // The panel: a heading, a line or two of what one does here, a
        // rule, and under it what the tab has. The pause menu's is lower,
        // over less of the game; and in a low window there is less between
        // what is in it, and it goes all the way down.
        let pw = (ww - 2.0 * m).clamp(200.0, 920.0);
        let two = pw < SLIM;
        let (least, most) = match (two, start) {
            (false, true) => (500.0, 620.0),
            (false, false) => (440.0, 520.0),
            (true, true) => (656.0, 700.0),
            (true, false) => (596.0, 640.0),
        };
        p.low = foot - under < least;
        let (y, ph) = if p.low {
            (high + 6.0, (wh - high - 12.0).clamp(200.0, 440.0))
        } else {
            (under, (foot - under).min(most))
        };
        p.panel = Rect::new((ww - pw) / 2.0, y, pw, ph);
        let panel = p.panel;
        let pad = if two { 16.0 } else { 24.0 };
        let x = panel.x + pad;
        let w = panel.w - 2.0 * pad;
        p.top = panel.y + if p.low { 54.0 } else { TOP };
        let top = p.top;
        let foot = panel.bottom() - if p.low { 12.0 } else { 24.0 };
        let radio = if p.low { 21.0 } else { 28.0 };
        let (maps, games) = (self.map().len() as f32, GAMES.len() as f32);
        // The room's choices in three columns: the game, the maps of
        // that game and the bots, and under them what else a room may be.
        // (In two where there is no room for three, the bots under.)
        let choices = |p: &mut Places, y: f32| {
            let y = y + if p.low { 20.0 } else { 22.0 };
            let cw = if two {
                (w - 16.0) / 2.0
            } else {
                (w - 32.0) / 3.0
            };
            p.mode = Rect::new(x, y, cw, games * radio);
            p.map = Rect::new(x + cw + 16.0, y, cw, maps * radio);
            let under = y + maps.max(games) * radio;
            let (bx, by) = if two {
                (x, under + 36.0)
            } else {
                (x + 2.0 * (cw + 16.0), y)
            };
            p.bots = Rect::new(bx, by, cw, 4.0 * radio);
            let under = p.bots.bottom().max(under) + if p.low { 6.0 } else { 14.0 };
            let step = if p.low { 24.0 } else { 32.0 };
            p.takeover = Rect::new(x, under, w, step - 2.0);
            p.show = Rect::new(x, under + step, w, step - 2.0);
        };
        match up {
            Tab::Own if start && p.low => {
                // (The code, and beside it the way in.)
                p.code_label = Rect::new(x, top, w, 18.0);
                p.code = Rect::new(x, top + 19.0, 180.0, 34.0);
                p.room = Rect::new(x + 196.0, top + 19.0, (w - 196.0).min(200.0), 34.0);
                choices(&mut p, top + 60.0);
            }
            Tab::Own if start => {
                p.code_label = Rect::new(x, top, w, 18.0);
                p.code = Rect::new(x, top + 20.0, 220.0, 34.0);
                choices(&mut p, top + 72.0);
                p.room = Rect::new(x, foot - 44.0, 240.0, 44.0);
            }
            Tab::Own => {
                choices(&mut p, top);
                let high = if p.low { 34.0 } else { 40.0 };
                if two {
                    p.apply = Rect::new(x, foot - 2.0 * high - 8.0, w, high);
                    p.restart = Rect::new(x, foot - high, w, high);
                } else {
                    p.apply = Rect::new(x, foot - high, 200.0, high);
                    p.restart = Rect::new(x + 216.0, foot - high, 280.0, high);
                }
            }
            Tab::Settings => {
                let sw = w.min(440.0);
                let step = if p.low { 51.0 } else { 70.0 };
                let y = top + if p.low { 18.0 } else { 22.0 };
                p.sense = Rect::new(x, y, sw, 30.0);
                p.volume = Rect::new(x, y + step, sw, 30.0);
                p.music = Rect::new(x, y + 2.0 * step, sw, 30.0);
                p.invert = Rect::new(x, y + 2.0 * step + 38.0, sw, 26.0);
                // (What the keys do has a tab of its own.)
                let keys = Rect::new(x, foot - 56.0, w, 56.0);
                if keys.y > p.invert.bottom() + 8.0 && w > 600.0 {
                    p.keys = keys;
                }
            }
            Tab::Play | Tab::Keys => {}
        }
        p
    }

    /// The tab to play, between `left` and `right`, `under` and `foot`: the
    /// games down the left with what the chosen one is and the way into it,
    /// and at the right the rooms where people play.
    #[inline(never)]
    fn places_play(
        &self,
        p: &mut Places,
        (left, right): (f32, f32),
        (under, foot): (f32, f32),
        narrow: bool,
    ) {
        let games = GAMES.len() as f32;
        let all = right - left;
        let w = if narrow { all } else { (0.44 * all).min(460.0) };
        // What a game is, in so many lines, where there is room for it.
        let room = foot - under;
        let about = if narrow || room < 420.0 { 0.0 } else { 116.0 };
        let gap = if room < 420.0 { 8.0 } else { 18.0 };
        let play = if room < 420.0 { 44.0 } else { 52.0 };
        let some = match narrow {
            // (Half of it is the rooms'.)
            true => 0.5 * room,
            false => room,
        };
        let taken = play + gap + if about > 0.0 { about + gap } else { 0.0 };
        let row = ((some - taken) / games).clamp(26.0, 50.0);
        // They stand at the foot, nearest what is pressed, and in a narrow
        // window at the top.
        let high = games * row + taken;
        let y = if narrow {
            under
        } else {
            (foot - high).max(under)
        };
        p.mode = Rect::new(left, y, w, games * row);
        let mut y = p.mode.bottom() + gap;
        if about > 0.0 {
            p.about = Rect::new(left, y, w, about);
            // In a race the seat, under a shorter description.
            p.seat = Rect::new(left + 20.0, y + 44.0, 240.0, 72.0);
            y += about + gap;
        }
        p.play = Rect::new(left, y, w.min(240.0), play);
        p.games = Rect::new(left, p.mode.y, w, p.play.bottom() - p.mode.y);
        // The rooms, as many as there are, in a panel of their own.
        let (x, w, top) = if narrow {
            (left, all, p.play.bottom() + 16.0)
        } else {
            let most = if self.rooms.is_empty() { 360.0 } else { 560.0 };
            let w = (all - w - 32.0).min(most);
            (right - w, w, under)
        };
        let (head, tail) = (74.0, 60.0);
        let most = (((foot - top - head - tail) / ROOM_ROW) as usize).clamp(1, ROOMS);
        let rows = self.rooms.len().min(most);
        let high = if rows == 0 {
            80.0
        } else {
            head + rows as f32 * ROOM_ROW + 2.0 + tail
        };
        let y = if narrow { top } else { foot - high };
        p.panel = Rect::new(x, y, w, high);
        if rows > 0 {
            let inner = w - 32.0;
            p.list = Rect::new(x + 16.0, y + head, inner, rows as f32 * ROOM_ROW + 2.0);
            p.join = Rect::new(x + 16.0, p.list.bottom() + 10.0, 130.0, 38.0);
        }
    }

    /// Where the tab of the keys has each act's two places, and the
    /// button that sets them all as from the beginning, in `p`'s panel.
    #[inline(never)]
    fn key_places(p: &Places) -> ([[Rect; 2]; keys::act::ACTS], Rect) {
        let panel = p.panel;
        let (cols, half, pad) = key_columns(panel.w);
        let x0 = panel.x + pad;
        let cw = (panel.w - 2.0 * pad - KEY_GAP * (cols - 1) as f32) / cols as f32;
        // (In a low panel the button is up beside the heading.)
        let foot = panel.bottom() - if p.low { 10.0 } else { 24.0 };
        let (reset, foot) = if p.low {
            let w = 160.0;
            (
                Rect::new(panel.right() - pad - w, panel.y + 8.0, w, 30.0),
                foot,
            )
        } else {
            (Rect::new(x0, foot - 40.0, 200.0, 40.0), foot - 52.0)
        };
        let rh = ((foot - p.top) / half as f32).min(30.0);
        // Each act's name, then its two boxes at the column's right.
        let kw = (cw * 0.27).clamp(74.0, 124.0);
        let mut boxes = [[Rect::default(); 2]; act::ACTS];
        for (a, place) in boxes.iter_mut().enumerate() {
            let x = x0 + (a / half) as f32 * (cw + KEY_GAP);
            let y = p.top + (a % half) as f32 * rh;
            let kx = x + cw - 2.0 * kw - 6.0;
            let gap = if rh < 20.0 { 1.0 } else { 2.0 };
            place[0] = Rect::new(kx, y + gap, kw, rh - 2.0 * gap);
            place[1] = Rect::new(kx + kw + 6.0, y + gap, kw, rh - 2.0 * gap);
        }
        (boxes, reset)
    }

    /// Whether `(x, y)` is in the menu: its bar, its panel or its games.
    pub fn over(&self, p: &Places, x: f32, y: f32) -> bool {
        [p.bar, p.panel, p.games].iter().any(|r| r.contains(x, y))
    }

    /// What going into the room chosen in the list is: nothing for a
    /// full one, which the room would refuse (granskning 0064, fynd 3).
    fn join_chosen(&self) -> Act {
        match self.list.selected().and_then(|k| self.rooms.get(k)) {
            Some(r) if full(r) => Act::Nothing,
            Some(Listed {
                open: Some((g, n)), ..
            }) => Act::Join(*g, *n),
            Some(r) => Act::JoinCode(r.code.clone()),
            None => Act::Nothing,
        }
    }

    /// Hand `event` to the menu; what the player did with it.
    #[inline(never)]
    pub fn event(&mut self, ui: &mut Input<'_>, p: &Places, shown: Shown) -> Act {
        let mut act = Act::Nothing;
        // The bar first: the name or the way back and out, then the tabs.
        let t = &self.theme;
        match shown {
            Shown::Start => {
                // (Enter in the name is Enter on the tab that is up.)
                if self.name.event(ui, p.name, t).activated() {
                    act = match self.tab {
                        Tab::Play => Act::Play,
                        Tab::Own => Act::Room,
                        Tab::Settings | Tab::Keys => Act::Nothing,
                    };
                }
            }
            Shown::Pause { .. } => {
                if self.resume.event(ui, p.resume, t).activated() {
                    act = Act::Resume;
                }
                if self.leave.event(ui, p.leave, t).activated() {
                    act = Act::Leave;
                }
            }
        }
        if let Event::Focus {
            node,
            gained,
            keyboard,
        } = ui.event()
        {
            if gained || self.keyed == Some(node) {
                self.keyed = (gained && keyboard).then_some(node);
            }
        }
        for (k, &tab) in Self::tabs(shown).iter().enumerate() {
            if self.nav[k].event(ui, p.nav[k], t).activated() && self.tab != tab {
                self.tab = tab;
                self.moved = None;
                self.waiting = None;
                self.confirm_restart = false;
            }
        }
        if act != Act::Nothing {
            return act;
        }
        let game = self.mode.selected.min(GAMES.len() - 1);
        match self.up(shown) {
            Tab::Play => {
                self.mode.event(ui, p.mode, t);
                if game_of(game) == mode::RACE && p.about.w > 0.0 {
                    self.seat.event(ui, p.seat, t);
                }
                if self.play.event(ui, p.play, t).activated() {
                    act = Act::Play;
                }
                let rows = RoomRows {
                    rooms: &self.rooms,
                    text: t.text,
                    dim: self.dim,
                };
                if self.list.event(ui, p.list, t, &rows).activated() {
                    act = self.join_chosen();
                }
                if self.join.event(ui, p.join, t).activated() {
                    act = self.join_chosen();
                }
            }
            Tab::Own => {
                let host = match shown {
                    Shown::Start => {
                        if self.code.event(ui, p.code, t).activated() {
                            act = Act::Room;
                        }
                        true
                    }
                    Shown::Pause { host } => host,
                };
                if host {
                    self.mode.event(ui, p.mode, t);
                    self.maps[game].event(ui, p.map, t);
                    self.bots.event(ui, p.bots, t);
                    if takes_over(game_of(game)) {
                        self.takeover.event(ui, p.takeover, t);
                    }
                }
                match shown {
                    Shown::Start => {
                        self.show.event(ui, p.show, t);
                        if self.room.event(ui, p.room, t).activated() {
                            act = Act::Room;
                        }
                    }
                    Shown::Pause { host: true } => {
                        if self.apply.event(ui, p.apply, t).activated() {
                            act = Act::SetUp;
                        }
                        // Once to ask, again to start the match afresh:
                        // it is everyone's match (granskning 0064).
                        if self.restart.event(ui, p.restart, t).activated() {
                            if self.confirm_restart {
                                act = Act::Restart;
                            }
                            self.confirm_restart = !self.confirm_restart;
                        }
                    }
                    Shown::Pause { host: false } => {}
                }
            }
            Tab::Settings => {
                self.sense.event(ui, p.sense, t);
                self.volume.event(ui, p.volume, t);
                self.music.event(ui, p.music, t);
                self.invert.event(ui, p.invert, t);
            }
            Tab::Keys => self.keys_event(ui, p),
        }
        act
    }

    /// An event on the tab of the keys: a click on a place waits for a
    /// key or button for it; a click while one waits is that button.
    fn keys_event(&mut self, ui: &mut Input<'_>, p: &Places) {
        let (boxes, reset) = Self::key_places(p);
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
        if self.reset.event(ui, reset, &self.theme).activated() {
            self.keys.reset();
            self.keys.keep();
            self.moved = None;
        }
    }

    /// Escape in the start menu on the tab of the keys: back to playing.
    /// False on any other tab, where Escape is the page's.
    pub fn close_keys(&mut self) -> bool {
        self.waiting = None;
        if self.tab == Tab::Keys {
            self.tab = Tab::Play;
            true
        } else {
            false
        }
    }

    /// Draw the menu. `said` is a line for the player (why the page is
    /// not in a room, or what it is doing), `code` the room's code and
    /// `plays` what the room plays, for one who is not its host.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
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
        let tab = self.up(shown);
        if tab == Tab::Play {
            // To be read against any picture: dark at the left and the top.
            let (ww, wh) = (p.bar.w, p.said.bottom() + 12.0);
            let ink = BAR.with_alpha(0xF4);
            let wide = (p.games.right() * 2.0).min(1.5 * ww);
            shade(f, Rect::new(0.0, 0.0, wide, wh), Side::Left, ink, 1.0)?;
            self.draw_bar(f, p, shown)?;
            f.group(Role::TabPanel, p.games, "Spela", |f| self.draw_play(f, p))?;
            return self.draw_said(f, p, said);
        }
        self.draw_bar(f, p, shown)?;
        f.rect(p.panel, 0.0, PANEL)?;
        f.rect(Rect::new(p.panel.x, p.panel.y, p.panel.w, 3.0), 0.0, AMBER)?;
        let name = Self::tab_name(tab, shown);
        f.group(Role::TabPanel, p.panel, name, |f| {
            let pad = if p.panel.w < SLIM { 16.0 } else { 24.0 };
            let x = p.panel.x + pad;
            let w = p.panel.w - 2.0 * pad;
            let y = p.panel.y + if p.low { 10.0 } else { 22.0 };
            f.text(x, y, 0.0, self.title, name)?;
            f.sem
                .node(Role::Heading, Rect::new(x, y, w, 28.0), name)?;
            // (Where there is little room only what is needed is said, beside
            // the heading.)
            let small = p.low || p.panel.w < SLIM;
            let line = match (tab, shown) {
                (Tab::Play, _) => String::new(),
                (Tab::Own, Shown::Start) if small => {
                    String::from("Ge koden till dem du vill spela med.")
                }
                (Tab::Own, Shown::Start) => String::from(
                    "Ett rum bakom en kod. Ge koden till dem du vill spela med, så kommer de in i samma rum. Du som skapar rummet bestämmer vad det spelar.",
                ),
                (Tab::Own, Shown::Pause { host }) => {
                    let whose = if host {
                        "Du är värd och bestämmer vad rummet spelar."
                    } else {
                        "Värden bestämmer vad rummet spelar."
                    };
                    if code.is_empty() {
                        String::from(whose)
                    } else if small {
                        format!("Rumskod {code}: ge den till vänner.")
                    } else {
                        format!("Rumskod {code}: ge den till dem du vill spela med. {whose}")
                    }
                }
                (Tab::Settings, _) if small => String::from("Sparas till nästa gång."),
                (Tab::Settings, _) => String::from(
                    "Musen, ljudet och musiken. Det du ställer in sparas till nästa gång.",
                ),
                (Tab::Keys, _) if p.low => String::new(),
                (Tab::Keys, _) if small => {
                    String::from("Klicka på en ruta och tryck en tangent. Backsteg tömmer.")
                }
                (Tab::Keys, _) => String::from(
                    "Klicka på en ruta och tryck en tangent eller musknapp, eller rulla hjulet. Backsteg tömmer rutan, Escape låter den vara.",
                ),
            };
            if p.low {
                let size = text_measure(self.title, 0.0, name).map_or(130.0, |m| m.w);
                f.text(x + size + 18.0, y + 8.0, 0.0, self.dim, &line)?;
            } else {
                f.text(x, p.panel.y + 54.0, w, self.dim, &line)?;
            }
            let rule = p.top - if p.low { 10.0 } else { 14.0 };
            f.rect(Rect::new(x, rule, w, 1.0), 0.0, LINE)?;
            match tab {
                Tab::Play => Ok(()),
                Tab::Own => self.draw_room(f, p, shown, plays),
                Tab::Settings => self.draw_settings(f, p, no_lock),
                Tab::Keys => self.draw_keys(f, p),
            }
        })?;
        self.draw_said(f, p, said)
    }

    /// The bar along the top: the game's name, the tabs, and the player's name
    /// or the way back into the game and out of the room.
    #[inline(never)]
    fn draw_bar(&mut self, f: &mut Frame, p: &Places, shown: Shown) -> Result<(), VyError> {
        let t = &self.theme;
        f.rect(p.bar, 0.0, BAR)?;
        f.rect(Rect::new(0.0, p.bar.h, p.bar.w, 1.0), 0.0, LINE)?;
        let head = if p.title.w < 150.0 {
            self.head_small
        } else {
            self.head
        };
        let h = text_measure(head, 0.0, "ARENA").map_or(40.0, |m| m.h);
        let y = p.title.y + (p.title.h - h) / 2.0;
        f.text(p.title.x, y, 0.0, head, "ARENA")?;
        f.sem.node(Role::Heading, p.title, "Arena")?;
        let up = self.up(shown);
        // (Smaller where the tabs have a row of their own.)
        let narrow = p.nav[0].y > 0.0;
        let pad = if narrow { 8.0 } else { 12.0 };
        f.group(Role::Nav, p.bar, "Menyn", |f| {
            for (k, &tab) in Self::tabs(shown).iter().enumerate() {
                let r = p.nav[k];
                let on = tab == up;
                if on {
                    let line = Rect::new(r.x + pad, r.bottom() - 3.0, r.w - 2.0 * pad, 3.0);
                    f.rect(line, 0.0, AMBER)?;
                }
                if self.keyed == Some(self.nav[k].id()) {
                    ring(f, r.inset(3.0))?;
                }
                let name = Self::tab_name(tab, shown);
                let style = match (narrow, on) {
                    (true, _) => self.label,
                    (false, true) => self.nav_on,
                    (false, false) => self.nav_off,
                };
                let h = if narrow { 17.0 } else { 20.0 };
                f.text(r.x + pad, r.y + (r.h - h) / 2.0, 0.0, style, name)?;
                let text = if on {
                    format!("{name}{}", t.words.selected)
                } else {
                    String::from(name)
                };
                f.sem
                    .node_with_id(self.nav[k].id().0, Role::Tab, r, &text)?;
            }
            Ok(())
        })?;
        match shown {
            Shown::Start => {
                if p.name_label.w > 0.0 {
                    f.text(p.name_label.x, p.name_label.y, 0.0, self.label, "Ditt namn")?;
                }
                self.name
                    .draw(f, p.name, t, Label::hidden("Ditt namn"), "Ditt namn")?;
            }
            Shown::Pause { .. } => {
                let leave = if p.leave.w < 140.0 {
                    "Lämna"
                } else {
                    "Lämna rummet"
                };
                self.leave.draw(f, p.leave, t, leave)?;
                self.resume.draw(f, p.resume, t, "Fortsätt")?;
            }
        }
        Ok(())
    }

    /// What the page has to say, at the window's foot and over all else.
    #[inline(never)]
    fn draw_said(&self, f: &mut Frame, p: &Places, said: &str) -> Result<(), VyError> {
        if said.is_empty() {
            return Ok(());
        }
        let size = text_measure(self.warn, p.said.w - 28.0, said);
        let (w, h) = size.map_or((p.said.w, 20.0), |m| (m.w + 28.0, m.h));
        let r = Rect::new(p.said.x, p.said.bottom() - h - 12.0, w, h + 12.0);
        f.rect(r, 0.0, BAR)?;
        f.rect(Rect::new(r.x, r.y, 3.0, r.h), 0.0, AMBER)?;
        f.text(r.x + 14.0, r.y + 6.0, p.said.w - 28.0, self.warn, said)?;
        Ok(())
    }

    /// The tab to play: the games, what the chosen one is, the way into it,
    /// and the rooms where people play.
    #[inline(never)]
    fn draw_play(&mut self, f: &mut Frame, p: &Places) -> Result<(), VyError> {
        let t = &self.theme;
        let game = self.mode.selected.min(GAMES.len() - 1);
        for (k, name) in GAME_NAMES.iter().enumerate() {
            let r = self.mode.option_rect(p.mode, k);
            let on = k == game;
            if on {
                f.rect(Rect::new(r.x, r.y + 6.0, 4.0, r.h - 12.0), 0.0, AMBER)?;
            }
            if self.keyed == Some(self.mode.id(k)) {
                ring(f, r.inset(1.0))?;
            }
            let style = if on { self.game_on } else { self.game_off };
            let size = text_measure(style, 0.0, name)?;
            f.text(r.x + 20.0, r.y + (r.h - size.h) / 2.0, 0.0, style, name)?;
            // (Under one another, past the longest name.)
            if r.w > 400.0 {
                let y = r.y + (r.h - 14.0) / 2.0;
                f.text(r.x + 186.0, y, 0.0, self.label, GAME_TEAMS[k])?;
            }
            let mut text = String::from(*name);
            if on {
                text.push_str(t.words.selected);
            }
            f.sem
                .node_with_id(self.mode.id(k).0, Role::Radio, r, &text)?;
        }
        if p.about.w > 0.0 {
            let about = match game {
                1 => "Lagen anfaller varannan runda. Anfallarna vinner rundan om de tar en av två zoner och håller den i 25 sekunder, försvararna om tiden går ut. Egna, större banor.",
                3 => "En mot en på en liten bana. Flaggan står i mitten: ta den och bär hem den till din start. Den som dör kommer tillbaka vid sin start efter tre sekunder. Först till fyra rundor av sju vinner.",
                4 => "Sex lag om två: en kör, en skjuter, och de byter plats efter varje varv. Åtta varv.",
                2 => "Var och en för sig på en stor bana. Du vaknar med en kniv, hittar vapen där de ligger och går in i husen. En ring drar ihop sig; den sista som står vinner.",
                _ => "Två lag om fem. Laget som slår ut det andra vinner rundan, och först till tio rundor vinner matchen. Mellan rundorna köper du vapen.",
            };
            let r = Rect::new(p.about.x + 20.0, p.about.y, p.about.w - 20.0, 54.0);
            f.text(r.x, r.y, r.w, self.label, about)?;
            f.sem.node(Role::Text, r, about)?;
            if game_of(game) == mode::RACE {
                self.seat.draw(f, p.seat, t, &SEAT_NAMES)?;
            }
        }
        self.play.draw(f, p.play, t, "Spela nu")?;
        if p.about.w > 0.0 {
            f.text(
                p.play.right() + 16.0,
                p.play.y + (p.play.h - 16.0) / 2.0,
                0.0,
                self.label,
                "eller Enter",
            )?;
        }
        self.draw_rooms(f, p)
    }

    /// The rooms where people play, with how many there are and play in them.
    #[inline(never)]
    fn draw_rooms(&mut self, f: &mut Frame, p: &Places) -> Result<(), VyError> {
        let t = &self.theme;
        let r = p.panel;
        f.rect(r, 0.0, PANEL)?;
        f.rect(Rect::new(r.x, r.y, r.w, 2.0), 0.0, AMBER)?;
        let (x, w) = (r.x + 16.0, r.w - 32.0);
        f.text(x, r.y + 16.0, 0.0, self.nav_on, "Rum på servern")?;
        f.sem.node(
            Role::Heading,
            Rect::new(x, r.y + 16.0, w, 20.0),
            "Rum på servern",
        )?;
        if self.rooms.is_empty() {
            let line = if self.heard {
                "Ingen spelar just nu. Spela nu öppnar ett rum."
            } else {
                "Hämtar rummen …"
            };
            f.text(x, r.y + 42.0, w, self.dim, line)?;
            f.sem
                .node(Role::Text, Rect::new(x, r.y + 42.0, w, 18.0), line)?;
            return Ok(());
        }
        let people: u32 = self.rooms.iter().map(|r| u32::from(r.players)).sum();
        let count = match self.rooms.len() {
            1 => format!("1 rum · {people} spelare"),
            n => format!("{n} rum · {people} spelare"),
        };
        let cw = text_measure(self.dim, 0.0, &count).map_or(0.0, |m| m.w);
        f.text(r.right() - 16.0 - cw, r.y + 18.0, 0.0, self.dim, &count)?;
        for &(k, _) in columns(p.list.w) {
            f.text(
                p.list.x + 12.0 + column_x(p.list.w, k),
                p.list.y - 22.0,
                0.0,
                self.label,
                COLUMNS[k],
            )?;
        }
        let rows = RoomRows {
            rooms: &self.rooms,
            text: t.text,
            dim: self.dim,
        };
        self.list.draw(f, p.list, t, &rows)?;
        self.join.draw(f, p.join, t, "Gå med")?;
        let more = match self.list.selected().and_then(|k| self.rooms.get(k)) {
            Some(r) if full(r) => "Rummet är fullt just nu.",
            Some(_) => "i rummet som är valt",
            None => "Välj ett rum först.",
        };
        f.text(p.join.right() + 14.0, p.join.y + 10.0, 0.0, self.dim, more)?;
        Ok(())
    }

    /// The tab of a room: in the start menu a room of one's own to make
    /// or go into by its code; in the pause menu what the room plays,
    /// which its host may change.
    #[inline(never)]
    fn draw_room(
        &mut self,
        f: &mut Frame,
        p: &Places,
        shown: Shown,
        plays: Setup,
    ) -> Result<(), VyError> {
        let t = &self.theme;
        let game = self.mode.selected.min(GAMES.len() - 1);
        let maps: Vec<&str> = core::iter::once("Alla i tur")
            .chain(maps_of(game).iter().map(|&k| MAPS[usize::from(k)].name))
            .collect();
        let bots = ["Inga", "Lätta", "Medel", "Svåra"];
        let take = "Den som är ute får ta över en bot";
        let label =
            |f: &mut Frame, r: Rect, text: &str| f.text(r.x, r.y - 22.0, 0.0, self.label, text);
        let host = match shown {
            Shown::Start => {
                f.text(
                    p.code_label.x,
                    p.code_label.y,
                    0.0,
                    self.label,
                    "Rumskod (tom ger en ny)",
                )?;
                self.code
                    .draw(f, p.code, t, Label::hidden("Rumskod"), "t.ex. KATT")?;
                true
            }
            Shown::Pause { host } => host,
        };
        if host {
            label(f, p.mode, "Spel")?;
            self.mode.draw(f, p.mode, t, &GAME_NAMES)?;
            label(f, p.map, "Bana")?;
            self.maps[game].draw(f, p.map, t, &maps)?;
            label(f, p.bots, "Bottar")?;
            self.bots.draw(f, p.bots, t, &bots)?;
            if takes_over(game_of(game)) {
                self.takeover.draw(f, p.takeover, t, take)?;
            }
        }
        match shown {
            Shown::Start => {
                self.show.draw(
                    f,
                    p.show,
                    t,
                    "Visa rummet i listan, så att andra kan gå med",
                )?;
                self.room.draw(f, p.room, t, "Gå med eller skapa")?;
            }
            Shown::Pause { host: true } => {
                self.apply.draw(f, p.apply, t, "Byt (ny match)")?;
                let restart = if self.confirm_restart {
                    "Klicka igen för att starta om"
                } else {
                    "Starta om matchen"
                };
                self.restart.draw(f, p.restart, t, restart)?;
            }
            Shown::Pause { host: false } => {
                let lines = [
                    ("Spel", String::from(GAME_NAMES[choice_of(plays.mode)])),
                    (
                        "Bana",
                        String::from(if plays.map == ANY_MAP {
                            "Alla i tur"
                        } else {
                            MAPS[usize::from(plays.map) % MAPS.len()].name
                        }),
                    ),
                    (
                        "Bottar",
                        String::from(if plays.fill {
                            bots[usize::from(plays.bots.min(2)) + 1]
                        } else {
                            bots[0]
                        }),
                    ),
                    (
                        "Ta över bottar",
                        String::from(if plays.takeover && takes_over(plays.mode) {
                            "ja"
                        } else {
                            "nej"
                        }),
                    ),
                ];
                let x = p.panel.x + if p.panel.w < SLIM { 16.0 } else { 24.0 };
                let y = p.top + 8.0;
                for (k, (what, is)) in lines.iter().enumerate() {
                    let ly = y + k as f32 * 30.0;
                    f.text(x, ly, 0.0, self.label, what)?;
                    f.text(x + 140.0, ly - 2.0, 0.0, t.text, is)?;
                }
            }
        }
        Ok(())
    }

    /// The tab of the settings, and at its foot the keys as they are set.
    #[inline(never)]
    fn draw_settings(&self, f: &mut Frame, p: &Places, no_lock: bool) -> Result<(), VyError> {
        let t = &self.theme;
        let label =
            |f: &mut Frame, r: Rect, text: &str| f.text(r.x, r.y - 20.0, 0.0, self.label, text);
        label(f, p.sense, "Musens känslighet")?;
        self.sense.draw(f, p.sense, t, "Musens känslighet")?;
        label(f, p.volume, "Ljudstyrka")?;
        self.volume.draw(f, p.volume, t, "Ljudstyrka")?;
        label(f, p.music, "Musik")?;
        self.music.draw(f, p.music, t, "Musik")?;
        self.invert.draw(f, p.invert, t, "Omvänd mus")?;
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
                    "{} tar upp ett vapen eller tar över en bot · {} granskar · {} släpper · {} ställningen",
                    k.first(act::USE),
                    k.first(act::INSPECT),
                    k.first(act::DROP),
                    k.first(act::SCORES)
                ),
            ]
        };
        for (n, line) in keys.iter().enumerate() {
            f.text(
                p.keys.x,
                p.keys.y + n as f32 * 18.0,
                p.keys.w,
                self.dim,
                line,
            )?;
        }
        Ok(())
    }

    /// The tab of the keys: each act, with its two places.
    #[inline(never)]
    fn draw_keys(&mut self, f: &mut Frame, p: &Places) -> Result<(), VyError> {
        let t = &self.theme;
        let (boxes, reset) = Self::key_places(p);
        let (cols, half, pad) = key_columns(p.panel.w);
        let cw = (p.panel.w - 2.0 * pad - KEY_GAP * (cols - 1) as f32) / cols as f32;
        for (a, place) in boxes.iter().enumerate() {
            let name_x = p.panel.x + pad + (a / half) as f32 * (cw + KEY_GAP);
            // Short names where the long do not fit before the boxes.
            let names = if place[0].x - name_x < 150.0 {
                &keys::SHORT
            } else {
                &keys::NAMES
            };
            let y = place[0].y + (place[0].h - 16.0) / 2.0;
            f.text(name_x, y, 0.0, self.label, names[a])?;
            for (j, r) in place.iter().enumerate() {
                let waits = self.waiting == Some((a, j));
                f.rect(*r, 0.0, if waits { AMBER } else { CARD })?;
                let text = if waits {
                    String::from("tryck …")
                } else {
                    keys::key_name(self.keys.set[a][j])
                };
                let style = if waits {
                    self.key_on
                } else if self.keys.set[a][j] == keys::NONE {
                    self.dim
                } else {
                    self.key
                };
                f.text_centred(
                    Rect::new(r.x, r.y + (r.h - 17.0) / 2.0, r.w, 17.0),
                    style,
                    &text,
                )?;
            }
        }
        self.reset.draw(f, reset, t, "Som från början")?;
        if let Some((code, b)) = self.moved {
            let said = format!(
                "{} gjorde förut \"{}\": den rutan är nu tom.",
                keys::key_name(code),
                keys::NAMES[b.min(keys::act::ACTS - 1)]
            );
            let (x, w) = if p.low {
                (p.panel.x + 160.0, reset.x - p.panel.x - 176.0)
            } else {
                (reset.right() + 16.0, p.panel.right() - reset.right() - 40.0)
            };
            f.text(x, reset.y + 8.0, w, self.warn, &said)?;
        }
        Ok(())
    }
}

/// Where a tab's content begins under the panel's top, below its
/// heading and the line or two of what one does there; and the gap
/// between the two columns of the keys.
const TOP: f32 = 112.0;
/// A panel narrower than this has its columns under one another.
const SLIM: f32 = 480.0;
const KEY_GAP: f32 = 24.0;

/// The keys in a panel `w` wide: in how many columns, how many in each, and
/// how far in from the panel's sides.
fn key_columns(w: f32) -> (usize, usize, f32) {
    let (cols, pad) = if w < SLIM { (1, 16.0) } else { (2, 24.0) };
    (cols, act::ACTS.div_ceil(cols), pad)
}

/// A ring about what the keyboard is on.
fn ring(f: &mut Frame, r: Rect) -> Result<(), VyError> {
    let ink = PALETTE.ring;
    f.rect(Rect::new(r.x, r.y, r.w, 2.0), 0.0, ink)?;
    f.rect(Rect::new(r.x, r.bottom() - 2.0, r.w, 2.0), 0.0, ink)?;
    f.rect(Rect::new(r.x, r.y, 2.0, r.h), 0.0, ink)?;
    f.rect(Rect::new(r.right() - 2.0, r.y, 2.0, r.h), 0.0, ink)
}

/// The columns of the list of the rooms, what each is called over it,
/// and where each begins, as a share of the list's width; in a narrow
/// list only the room and its players, and between the two the game.
const COLUMNS: [&str; 5] = ["Rum", "Spel", "Bana", "Läge", "Spelare"];
const WIDE: [(usize, f32); 5] = [(0, 0.0), (1, 0.27), (2, 0.42), (3, 0.575), (4, 0.755)];
const MIDDLE: [(usize, f32); 3] = [(0, 0.0), (1, 0.34), (4, 0.66)];
const NARROW: [(usize, f32); 2] = [(0, 0.0), (4, 0.58)];

/// The columns a list `w` wide shows: each cell's number in
/// [`COLUMNS`] and where it begins.
fn columns(w: f32) -> &'static [(usize, f32)] {
    if w < 340.0 {
        &NARROW
    } else if w < 500.0 {
        &MIDDLE
    } else {
        &WIDE
    }
}

/// Where column `k` of [`COLUMNS`] begins in a list `w` wide.
pub(crate) fn column_x(w: f32, k: usize) -> f32 {
    let at = columns(w).iter().find(|c| c.0 == k).map_or(0.0, |c| c.1);
    (w - 24.0) * at
}

/// The rooms the server told of, as rows of the list: each room's name,
/// game, map, how far it has come and how many play in it.
struct RoomRows<'a> {
    rooms: &'a [Listed],
    text: StyleId,
    dim: StyleId,
}

impl RoomRows<'_> {
    /// Row `i`'s cells, by [`COLUMNS`].
    fn cells(&self, i: usize) -> [String; 5] {
        let r = &self.rooms[i];
        let name = match r.open {
            Some((_, n)) => format!("Öppet rum {}", n + 1),
            None => format!("Rum {}", r.code),
        };
        let Some(info) = r.info else {
            let game = r
                .open
                .map_or("", |(g, _)| GAME_NAMES[g.min(GAMES.len() - 1)]);
            return [
                name,
                String::from(game),
                String::new(),
                String::new(),
                format!("{}", r.players),
            ];
        };
        let game = GAME_NAMES[choice_of(info.mode)];
        let map = MAPS.get(usize::from(info.map)).map_or("", |m| m.name);
        let last = info.mode == mode::LAST;
        let state = match info.phase {
            p if p == Phase::Lobby as u8 => String::from("Väntar"),
            p if p == Phase::MatchEnd as u8 => String::from("Matchen slut"),
            _ if last => format!("{} står kvar", info.standing),
            // A race says the lap of its first bike (Arena 32).
            _ if info.mode == mode::RACE => {
                format!("Varv {} av {}", info.round.max(1), info.score[0])
            }
            _ => format!(
                "Runda {} · {}–{}",
                info.round.max(1),
                info.score[0],
                info.score[1]
            ),
        };
        let people = if full(r) {
            String::from("Fullt")
        } else if info.bots > 0 {
            format!("{} + {} bottar", r.players, info.bots)
        } else {
            format!("{}", r.players)
        };
        [name, String::from(game), String::from(map), state, people]
    }
}

impl Rows for RoomRows<'_> {
    fn len(&self) -> usize {
        self.rooms.len()
    }

    fn label(&self, i: usize, out: &mut String) {
        let cells = self.cells(i);
        for (k, cell) in cells.iter().enumerate() {
            if cell.is_empty() {
                continue;
            }
            if !out.is_empty() {
                out.push_str(", ");
            }
            if k == 4 {
                out.push_str("spelare ");
            }
            out.push_str(cell);
        }
    }

    fn draw_row(
        &self,
        f: &mut Frame,
        theme: &Theme,
        i: usize,
        r: Rect,
        _label: &str,
        _selected: bool,
    ) -> Result<(), VyError> {
        let y = r.y + (r.h - theme.line_h) / 2.0;
        let cells = self.cells(i);
        for &(k, _) in columns(r.w) {
            let style = if k == 0 || k == 4 {
                self.text
            } else {
                self.dim
            };
            f.text(r.x + 12.0 + column_x(r.w, k), y, 0.0, style, &cells[k])?;
        }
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
        // (One map of each game since Arena 19; Utslagning's two since
        // Arena 28, Kanalen and Fabriken, and Zoner's since Arena 29,
        // Varvet and Djungeln.)
        assert!(maps_of(1).len() == 2 && maps_of(0).len() == 2);
    }

    /// Everything one can press is in the window and apart from the rest, in
    /// windows of every shape, on every tab, with few rooms and many.
    #[test]
    fn nothing_lies_over_another_in_any_window() {
        vy_sdk::mock::reset();
        let mut menu = Menu::new("Mes 80").unwrap();
        let room = |k: usize| Listed {
            code: format!("RUM{k}"),
            open: None,
            players: 1,
            info: None,
        };
        let mut out = Vec::new();
        for (w, h) in [
            (360.0, 740.0),
            (390.0, 844.0),
            (640.0, 480.0),
            (844.0, 390.0),
            (800.0, 600.0),
            (1000.0, 620.0),
            (1024.0, 768.0),
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
        ] {
            for rooms in [0, 1, 5, 9] {
                menu.told((0..rooms).map(room).collect());
                for (shown, tab, game) in [Shown::Start, Shown::Pause { host: true }]
                    .into_iter()
                    .flat_map(|s| START_TABS.map(|t| (s, t)))
                    .flat_map(|(s, t)| (0..GAMES.len()).map(move |g| (s, t, g)))
                {
                    menu.tab = tab;
                    menu.mode.selected = game;
                    let p = menu.places(w, h, shown);
                    let (keys, reset) = Menu::key_places(&p);
                    let mut all = vec![
                        ("the title", p.title),
                        ("the name", p.name),
                        ("resume", p.resume),
                        ("leave", p.leave),
                        ("the code", p.code),
                        ("the games", p.mode),
                        ("the maps", p.map),
                        ("the bots", p.bots),
                        ("takeover", p.takeover),
                        ("show", p.show),
                        ("about", p.about),
                        ("play", p.play),
                        ("room", p.room),
                        ("apply", p.apply),
                        ("restart", p.restart),
                        ("the list", p.list),
                        ("join", p.join),
                        ("sense", p.sense),
                        ("volume", p.volume),
                        ("music", p.music),
                        ("invert", p.invert),
                        ("the help", p.keys),
                    ];
                    all.extend(p.nav.map(|r| ("a tab", r)));
                    if menu.up(shown) == Tab::Keys {
                        all.extend(keys.concat().into_iter().map(|r| ("a key", r)));
                        all.push(("reset", reset));
                    }
                    if !matches!(shown, Shown::Start) {
                        all.retain(|(n, _)| *n != "show");
                    }
                    all.retain(|(_, r)| r.w > 0.0);
                    let at = format!("{w} x {h} {shown:?} {tab:?} {game} {rooms}");
                    for (k, (name, r)) in all.iter().enumerate() {
                        if r.x < 0.0 || r.y < 0.0 || r.right() > w || r.bottom() > h {
                            out.push(format!("{at}: {name} is outside: {r:?}"));
                        }
                        if !menu.over(&p, r.x + 1.0, r.y + 1.0)
                            || !menu.over(&p, r.right() - 1.0, r.bottom() - 1.0)
                        {
                            out.push(format!("{at}: {name} is beside the menu: {r:?}"));
                        }
                        for (other, o) in &all[k + 1..] {
                            let apart = r.right() <= o.x + 0.01
                                || o.right() <= r.x + 0.01
                                || r.bottom() <= o.y + 0.01
                                || o.bottom() <= r.y + 0.01;
                            if !apart {
                                out.push(format!("{at}: {name} over {other}: {r:?} {o:?}"));
                            }
                        }
                    }
                }
            }
        }
        out.truncate(30);
        assert!(out.is_empty(), "{out:#?}");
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
