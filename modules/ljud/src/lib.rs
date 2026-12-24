//! Vy reference module (`ljud`): the sound list, ABI 1.10 (SPEC appendix M).
//!
//! A yard and a house seen from above. The user walks and turns and hears
//! where everything is: a bee around a post, a woodpecker up in a tree, a
//! radio in the house that a wall is in the way of until one is through the
//! door, and the house itself, which echoes. Music goes on under it: a tune
//! of three layers, each of which can be turned off, and another that takes
//! over on the bar. It steps back while the radio speaks.
//!
//! Everything goes through [`vy_sdk::sound::Desk`]; all sounds are QOA files
//! of the package (`res/`, made by `res/gora_ljud.py`), and none of them
//! passes through the module. In headphones the sounds are around the head
//! once the client is told that they are worn (Ctrl+Shift+M).
//!
//! The manifest says `"abi": "1.10"` (SPEC-4.3.4).
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::format;
use alloc::vec;
use vy_sdk::math::{sin_cos, sqrt};
use vy_sdk::now_ms;
use vy_sdk::prelude::*;
use vy_sdk::sound::{behind, doppler, Bus, Clip, Desk, Listener, Room, Tune, Voice};
use vy_sdk::ui::{Button, Checkbox, Input, Palette, Theme};

// The package's resources, in the manifest's order.
const BEE: ResourceId = ResourceId(1);
const KNOCK: ResourceId = ResourceId(2);
const RADIO: ResourceId = ResourceId(3);
const PAD: ResourceId = ResourceId(4);
const DRUMS: ResourceId = ResourceId(5);
const BELLS: ResourceId = ResourceId(6);
const HUNT: ResourceId = ResourceId(7);

const WORLD: Bus = Bus(0);
const MUSIC: Bus = Bus(1);
const SPEECH: Bus = Bus(2);

const PAPER: Color = Color::rgb(0xF2, 0xF3, 0xF5);
const YARD: Color = Color::rgb(0xDD, 0xE8, 0xD5);
const FLOOR: Color = Color::rgb(0xEC, 0xE2, 0xD0);
const WALL: Color = Color::rgb(0x4A, 0x45, 0x52);
const INK: Color = Color::rgb(0x1A, 0x1A, 0x2E);
const MUTED: Color = Color::rgb(0x5F, 0x5E, 0x5A);
const YOU: Color = Color::rgb(0x2B, 0x59, 0xC3);
const SOUND: Color = Color::rgb(0xC2, 0x4A, 0x1B);

/// Half the yard, in metres: x to the right on the map, z up.
const HALF: [f32; 2] = [12.0, 7.0];
/// The house's walls, from a corner to a corner, all 3 metres high; the
/// door is what is missing of the one to the left.
const WALLS: [[f32; 4]; 5] = [
    [3.0, -5.0, 11.0, -5.0],
    [11.0, -5.0, 11.0, 5.0],
    [11.0, 5.0, 3.0, 5.0],
    [3.0, 5.0, 3.0, 1.0],
    [3.0, -1.0, 3.0, -5.0],
];
const ROOF: f32 = 3.0;
/// Where the ears are above the ground.
const EAR: f32 = 1.7;
const POST: [f32; 2] = [-7.0, 2.5];
const TREE: [f32; 3] = [-7.0, 4.0, -4.0];
const RADIO_AT: [f32; 3] = [8.5, 1.0, 1.5];
/// Milliseconds between two knocks, and between two rows of four.
const KNOCKS: [i32; 2] = [140, 2_400];

const ID_DRUMS: i32 = -10;
const ID_BELLS: i32 = -11;
const ID_TUNE: i32 = -12;
const ID_RADIO: i32 = -13;

const TITLE: &str = "Ljud i rymden";
const HELP: &str = "Gå med W och S eller pil upp och ned, åt sidan med A och D, och vänd dig med pil vänster och höger. Biet flyger runt sin stolpe, hackspetten sitter högt i trädet och radion står i huset. Ctrl+Skift+M säger till Vy att du har hörlurar.";

/// Keys (USB HID): W, S, A, D and the arrows.
mod hid {
    pub const A: i32 = 4;
    pub const D: i32 = 7;
    pub const S: i32 = 22;
    pub const W: i32 = 26;
    pub const RIGHT: i32 = 79;
    pub const LEFT: i32 = 80;
    pub const DOWN: i32 = 81;
    pub const UP: i32 = 82;
}

/// How much of the way from `a` to `b` is free, 0 to 1: the walls, and the
/// roof over the house.
fn free(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let mut way = 1.0f32;
    for [x0, z0, x1, z1] in WALLS {
        let (ex, ez) = (x1 - x0, z1 - z0);
        let across = d[0] * ez - d[2] * ex;
        if across == 0.0 {
            continue;
        }
        let (ox, oz) = (x0 - a[0], z0 - a[2]);
        let t = (ox * ez - oz * ex) / across;
        let along = (ox * d[2] - oz * d[0]) / across;
        let y = a[1] + d[1] * t;
        if (0.0..way).contains(&t) && (0.0..=1.0).contains(&along) && (0.0..=ROOF).contains(&y) {
            way = t;
        }
    }
    if d[1] != 0.0 {
        let t = (ROOF - a[1]) / d[1];
        let (x, z) = (a[0] + d[0] * t, a[2] + d[2] * t);
        if (0.0..way).contains(&t) && (3.0..=11.0).contains(&x) && (-5.0..=5.0).contains(&z) {
            way = t;
        }
    }
    way
}

/// The sounds of the package.
struct Clips {
    bee: Clip,
    knock: Clip,
    radio: Clip,
    pad: Clip,
    drums: Clip,
    bells: Clip,
    hunt: Clip,
}

/// Where everything is drawn.
struct Layout {
    width: f32,
    help: Rect,
    map: Rect,
    /// Pixels a metre.
    metre: f32,
    controls: [Rect; 4],
}

struct Page {
    window: Window,
    theme: Theme,
    title: StyleId,
    help: StyleId,
    clips: Clips,
    desk: Desk,
    room: Room,
    /// Where the user is, and which way they face: radians from up on the
    /// map, to the right.
    at: [f32; 2],
    facing: f32,
    /// Keys held: ahead, back, left, right, turning left and right.
    held: [bool; 6],
    ms: i32,
    drums: Checkbox,
    bells: Checkbox,
    tune: Button,
    radio: Button,
    hunting: bool,
}

/// One round of a tune asks for more music than fits: all its layers.
fn calm(c: &Clips) -> Tune {
    Tune::new(vec![c.pad, c.drums, c.bells], 120.0, 4)
}

fn hunt(c: &Clips) -> Tune {
    Tune::new(vec![c.hunt], 150.0, 4)
}

impl Page {
    fn layout(&self) -> Layout {
        let (w, h) = (self.window.width, self.window.height);
        let width = (w - 48.0).clamp(200.0, 900.0);
        let x = (w - width) / 2.0;
        let help_h = text_measure(self.help, width, HELP).map_or(40.0, |s| s.h);
        let help = Rect::new(x, 56.0, width, help_h);
        // Two to a row where four do not fit.
        let across = if width >= 640.0 { 4 } else { 2 };
        let cell = (width - 12.0 * (across - 1) as f32) / across as f32;
        let top = help.y + help.h + 12.0;
        let controls = core::array::from_fn(|k| {
            let (col, row) = (k % across, k / across);
            Rect::new(
                x + col as f32 * (cell + 12.0),
                top + row as f32 * 48.0,
                cell,
                40.0,
            )
        });
        let map_y = top + (4 / across) as f32 * 48.0 + 8.0;
        let metre = (width / (2.0 * HALF[0])).min((h - map_y - 20.0).max(60.0) / (2.0 * HALF[1]));
        let map = Rect::new(
            (w - 2.0 * HALF[0] * metre) / 2.0,
            map_y,
            2.0 * HALF[0] * metre,
            2.0 * HALF[1] * metre,
        );
        Layout {
            width,
            help,
            map,
            metre,
            controls,
        }
    }

    fn ear(&self) -> [f32; 3] {
        [self.at[0], EAR, self.at[1]]
    }

    /// Where the bee is `ms` into the page.
    fn bee(ms: i32) -> [f32; 3] {
        // Around in 5 seconds.
        let turn = (ms % 5_000) as f32 / 5_000.0 * core::f32::consts::TAU;
        let (sin, cos) = sin_cos(turn);
        [POST[0] + 3.0 * cos, 1.8 + 0.6 * sin, POST[1] + 3.0 * sin]
    }

    /// The user walks and turns for `dt` milliseconds.
    fn walk(&mut self, dt: f32) {
        let s = dt / 1000.0;
        let on = |k: usize| f32::from(u8::from(self.held[k]));
        self.facing += (on(5) - on(4)) * 2.2 * s;
        let (sin, cos) = sin_cos(self.facing);
        let (ahead, side) = (on(0) - on(1), on(3) - on(2));
        let step = [ahead * sin + side * cos, ahead * cos - side * sin];
        let long = sqrt(step[0] * step[0] + step[1] * step[1]);
        if long == 0.0 {
            return;
        }
        // One axis at a time: along a wall, and not through it.
        for k in 0..2 {
            let go = step[k] / long * 3.0 * s;
            let from = self.ear();
            let mut to = from;
            to[2 * k] += go + 0.35 * go.signum();
            if go != 0.0 && free(from, to) >= 1.0 {
                self.at[k] = (self.at[k] + go).clamp(0.3 - HALF[k], HALF[k] - 0.3);
            }
        }
    }

    /// `voice` from `place`, with what is in the way and what the room
    /// does.
    fn placed(&self, voice: Voice, place: [f32; 3]) -> Voice {
        voice
            .at(place)
            .reach(3.0, 60.0)
            .muffle(behind(free, self.ear(), place, 1.0))
            .echo(self.room.amount())
    }

    /// What sounds in this frame.
    fn sound(&mut self, dt: i32) -> Result<(), VyError> {
        let ear = self.ear();
        self.room.feel(free, ear, 2);
        self.desk.frame(now_ms());
        self.desk.echo = self.room.echo();
        let (sin, cos) = sin_cos(self.facing);
        let listener = Listener {
            at: ear,
            forward: [sin, 0.0, cos],
            up: [0.0, 1.0, 0.0],
        };
        self.desk.listener = listener;

        let (was, bee) = (Self::bee(self.ms - dt), Self::bee(self.ms));
        let speed = |k: usize| (bee[k] - was[k]) * 1000.0 / dt.max(1) as f32;
        let pitch = doppler(&listener, [0.0; 3], bee, [speed(0), speed(1), speed(2)]);
        let voice = Voice::new(self.clips.bee).looped().strength(0.8);
        let voice = self.placed(voice.pitch(pitch), bee);
        self.desk.hold(1, voice);

        // Four knocks in a row, and then none for a while: each in the
        // frame its time comes.
        let due = |ms: i32| {
            let (row, at) = (ms.div_euclid(KNOCKS[1]), ms.rem_euclid(KNOCKS[1]));
            row * 4 + (at / KNOCKS[0] + 1).min(4)
        };
        if due(self.ms) != due(self.ms - dt) {
            let voice = self.placed(Voice::new(self.clips.knock), TREE);
            self.desk.shot(voice);
        }
        match self.desk.send() {
            Err(VyError::Gesture) => Ok(()),
            other => other,
        }
    }

    fn change_tune(&mut self) {
        self.hunting = !self.hunting;
        self.desk.music.next(if self.hunting {
            hunt(&self.clips)
        } else {
            calm(&self.clips)
        });
    }

    fn speak(&mut self) {
        let voice = self.placed(
            Voice::new(self.clips.radio).bus(SPEECH).priority(200),
            RADIO_AT,
        );
        self.desk.shot(voice);
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        // Without a sound the page is what it is, and silent there.
        let clips = Clips {
            bee: Clip::open(BEE).unwrap_or_default(),
            knock: Clip::open(KNOCK).unwrap_or_default(),
            radio: Clip::open(RADIO).unwrap_or_default(),
            pad: Clip::open(PAD).unwrap_or_default(),
            drums: Clip::open(DRUMS).unwrap_or_default(),
            bells: Clip::open(BELLS).unwrap_or_default(),
            hunt: Clip::open(HUNT).unwrap_or_default(),
        };
        let mut desk = Desk::new();
        desk.set_bus(WORLD, 1.0);
        desk.set_bus(MUSIC, 0.6);
        desk.duck(SPEECH, MUSIC, 0.3);
        desk.music.bus = MUSIC;
        desk.music.play(calm(&clips));
        Ok(Self {
            window,
            theme: Theme::custom(Palette::LIGHT, Font::Sans, 15.0)?,
            title: text_style(Font::Sans, 24.0, 600, INK)?,
            help: text_style(Font::Sans, 13.0, 400, MUTED)?,
            clips,
            desk,
            room: Room::default(),
            at: [-2.0, 0.0],
            facing: 0.0,
            held: [false; 6],
            ms: 0,
            drums: Checkbox::new(ID_DRUMS, true),
            bells: Checkbox::new(ID_BELLS, true),
            tune: Button::secondary(ID_TUNE),
            radio: Button::new(ID_RADIO),
            hunting: false,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        let dt = dt_ms.clamp(0, 100);
        self.ms = (self.ms + dt) % (5_000 * KNOCKS[1]);
        self.walk(dt as f32);
        self.sound(dt)?;

        let l = self.layout();
        let t = self.theme;
        let page = Rect::new(0.0, 0.0, self.window.width, self.window.height);
        f.rect(page, 0.0, PAPER)?;
        f.group(Role::Main, page, "", |f| {
            let title = Rect::new(l.help.x, 16.0, l.width, 32.0);
            f.text(title.x, title.y, title.w, self.title, TITLE)?;
            f.sem.node(Role::Heading, title, TITLE)?;
            f.text(l.help.x, l.help.y, l.help.w, self.help, HELP)?;
            f.sem.node(Role::Text, l.help, HELP)?;
            self.drums.draw(f, l.controls[0], &t, "Trummor")?;
            self.bells.draw(f, l.controls[1], &t, "Klockor")?;
            let next = if self.hunting { "Lugn musik" } else { "Jaktmusik" };
            self.tune.draw(f, l.controls[2], &t, next)?;
            self.radio.draw(f, l.controls[3], &t, "Radion talar")?;

            let m = l.metre;
            let on = |x: f32, z: f32| (l.map.x + (x + HALF[0]) * m, l.map.y + (HALF[1] - z) * m);
            f.rect(l.map, 6.0, YARD)?;
            let (hx, hy) = on(3.0, 5.0);
            f.rect(Rect::new(hx, hy, 8.0 * m, 10.0 * m), 0.0, FLOOR)?;
            for [x0, z0, x1, z1] in WALLS {
                let half = 0.125;
                let (left, top) = on(x0.min(x1) - half, z0.max(z1) + half);
                let (right, bottom) = on(x0.max(x1) + half, z0.min(z1) - half);
                f.rect(Rect::new(left, top, right - left, bottom - top), 0.0, WALL)?;
            }
            let dot = |f: &mut Frame, x: f32, z: f32, r: f32, c: Color| {
                let (px, py) = on(x, z);
                f.rect(Rect::new(px - r * m, py - r * m, 2.0 * r * m, 2.0 * r * m), r * m, c)
            };
            dot(f, POST[0], POST[1], 0.12, WALL)?;
            let bee = Self::bee(self.ms);
            dot(f, bee[0], bee[2], 0.22, SOUND)?;
            dot(f, TREE[0], TREE[2], 0.8, Color::rgb(0x8F, 0xB0, 0x7C))?;
            dot(f, TREE[0], TREE[2], 0.22, SOUND)?;
            dot(f, RADIO_AT[0], RADIO_AT[2], 0.3, SOUND)?;
            // The user, and an arrow the way they face.
            let (sin, cos) = sin_cos(self.facing);
            let [x, z] = self.at;
            dot(f, x, z, 0.35, YOU)?;
            let mut p = Path::new();
            for (k, (ahead, side)) in [(1.1, 0.0), (0.45, 0.3), (0.45, -0.3)].into_iter().enumerate() {
                let (px, py) = on(x + ahead * sin + side * cos, z + ahead * cos - side * sin);
                if k == 0 {
                    p.move_to(px, py);
                } else {
                    p.line_to(px, py);
                }
            }
            p.close();
            f.path(&p, YOU, 0.0)?;
            let place = if x > 3.0 && z.abs() < 5.0 { "i huset" } else { "på gården" };
            let alt = format!("Karta uppifrån: du är {place}, biet flyger till vänster, hackspetten nere till vänster och radion i huset till höger");
            f.sem.node(Role::Image, l.map, &alt)?;
            Ok::<_, VyError>(())
        })?;
        request_frame();
        Ok(())
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let (code, down) = match event {
            Event::KeyDown { code, .. } => (code, true),
            Event::KeyUp { code, .. } => (code, false),
            _ => (0, false),
        };
        let key = match code {
            hid::W | hid::UP => Some(0),
            hid::S | hid::DOWN => Some(1),
            hid::A => Some(2),
            hid::D => Some(3),
            hid::LEFT => Some(4),
            hid::RIGHT => Some(5),
            _ => None,
        };
        if let Some(k) = key {
            self.held[k] = down;
            return true;
        }
        if let Event::Visibility { visible: false } = event {
            self.held = [false; 6];
        }
        let l = self.layout();
        let t = self.theme;
        let mut ui = Input::new(event);
        for (k, layer) in [&mut self.drums, &mut self.bells].into_iter().enumerate() {
            if layer.event(&mut ui, l.controls[k], &t).changed() {
                let to = if layer.checked { 1.0 } else { 0.0 };
                self.desk.music.layer(k + 1, to, 600.0);
            }
        }
        if self.tune.event(&mut ui, l.controls[2], &t).activated() {
            self.change_tune();
        }
        if self.radio.event(&mut ui, l.controls[3], &t).activated() {
            self.speak();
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

    /// The yard is open, the house is not, and its door is.
    #[test]
    fn the_walls_are_where_they_are_drawn() {
        let ear = [-2.0, EAR, 0.0];
        assert_eq!(free(ear, [-9.0, 1.0, 3.0]), 1.0);
        assert_eq!(free(ear, [6.0, EAR, 0.0]), 1.0, "in through the door");
        let wall = free(ear, [6.0, EAR, 6.0]);
        assert!((wall - 0.625).abs() < 1e-6, "{wall}");
        assert_eq!(free([7.0, 1.0, 0.0], [7.0, 5.0, 0.0]), 0.5, "the roof");
        assert_eq!(free([7.0, 5.0, 9.0], [7.0, 5.0, -9.0]), 1.0, "over it");
    }

    /// The radio is behind a wall in the yard and in the open in the
    /// house, and the house echoes.
    #[test]
    fn the_house_is_heard() {
        let of = |x: f32, z: f32| {
            let mut room = Room::default();
            for _ in 0..8 {
                room.feel(free, [x, EAR, z], 2);
            }
            (
                behind(free, [x, EAR, z], RADIO_AT, 1.0),
                room.echo().decay_ms,
                room.amount(),
            )
        };
        let (out, _, dry) = of(-2.0, 5.0);
        assert!(out > 0.8, "{out}");
        let (inside, decay, wet) = of(6.0, 0.0);
        assert_eq!(inside, 0.0);
        assert!(
            (300.0..2_000.0).contains(&decay) && wet > 2.0 * dry && wet > 0.2,
            "{decay} {wet} {dry}"
        );
    }
}
