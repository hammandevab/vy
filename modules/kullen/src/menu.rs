//! What lies over the picture: the title, the pause, and what one is told
//! while one plays. Every rectangle follows from the window, and the picture
//! and the presses use the same ones.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use rules::{Does, What, GUARDS, GUARD_LIFE, LIFE, SEATS};
use vy_sdk::acts::Words;
use vy_sdk::hud::{self, Caps, Gauge, Side};
use vy_sdk::prelude::*;
use vy_sdk::table::Seat;
use vy_sdk::ui::{Button, Checkbox, Input, Label, Palette, Slider, TextBox, Theme, CONTROL_H};

use crate::world::on;
use crate::{words, Home, Page, Shows, BLOCK, HEAVY, HEW, LEAP, LOCK, ROLL};

const INK: Color = Color::rgb(0xF8, 0xF4, 0xEA);
const DIM: Color = Color::rgb(0xD6, 0xDC, 0xD2);
const VEIL: Color = Color::rgba(0x12, 0x1C, 0x1A, 0xC4);
/// Where the title stands beside the island: from the left, and how wide.
const LEFT: f32 = 64.0;
const WIDE: f32 = 440.0;
const PANEL: Color = Color::rgba(0x12, 0x1C, 0x1A, 0x96);
const HEART: Color = Color::rgb(0xC9, 0x3F, 0x2E);
const AIR: Color = Color::rgb(0x9F, 0xC2, 0x8C);
const SPENT: Color = Color::rgb(0x6A, 0x72, 0x6C);
const EMPTY: Color = Color::rgba(0xFF, 0xFF, 0xFF, 0x30);
const GOLD: Color = Color::rgb(0xE9, 0xB4, 0x5C);
/// The mouse's buttons as they are written on a key.
const KEYS: Words = Words {
    mouse: ["Vänsterklick", "Högerklick", "Mittklick", "Bakåt", "Framåt"],
    ..Words::SWEDISH
};
/// How long how one plays is told to one who has not come far yet, seconds.
const TELLS: f32 = 14.0;

pub(crate) struct Menu {
    theme: Theme,
    big: StyleId,
    middle: StyleId,
    small: StyleId,
    caps: Caps,
    /// One's life and breath, and the guards' lives, as they are shown.
    bars: [Gauge; 2],
    theirs: [Gauge; GUARDS],
    name: TextBox,
    code: TextBox,
    alone: Button,
    together: Button,
    go_on: Button,
    leave: Button,
    again: Button,
    sound: Slider,
    music: Slider,
    shakes: Checkbox,
    shelve: Button,
    here: Button,
    there: Button,
    /// Start on the gamepad is down.
    pub(crate) start: bool,
}

/// One over the other in the middle of the window, `n` rows high.
struct Rows {
    x: f32,
    y: f32,
    w: f32,
}

impl Rows {
    fn next(&mut self, h: f32) -> Rect {
        let r = Rect::new(self.x, self.y, self.w, h);
        self.y += h + 10.0;
        r
    }

    /// Two side by side.
    fn two(&mut self, h: f32) -> [Rect; 2] {
        let r = self.next(h);
        let w = 0.5 * (r.w - 10.0);
        [
            Rect::new(r.x, r.y, w, h),
            Rect::new(r.x + w + 10.0, r.y, w, h),
        ]
    }
}

impl Menu {
    pub(crate) fn new(home: &Home) -> Result<Self, VyError> {
        let palette = Palette {
            surface: Color::rgb(0x18, 0x21, 0x20),
            border: Color::rgb(0x5A, 0x64, 0x5C),
            accent: GOLD,
            on_accent: Color::rgb(0x24, 0x1A, 0x0C),
            ..Palette::DARK
        };
        Ok(Menu {
            theme: Theme::custom(palette, Font::Sans, 16.0)?,
            big: text_style(Font::Serif, 54.0, 700, INK)?,
            middle: text_style(Font::Serif, 24.0, 700, INK)?,
            small: text_style(Font::Sans, 15.0, 400, DIM)?,
            caps: Caps {
                key: text_style(Font::Sans, 13.0, 700, INK)?,
                does: text_style(Font::Sans, 14.0, 400, INK)?,
                centred: true,
            },
            bars: [Gauge::default(); 2],
            theirs: [Gauge::default(); GUARDS],
            name: TextBox::new(-1).with_max_len(16).with_text(&home.name),
            code: TextBox::new(-2).with_max_len(8),
            alone: Button::new(-3),
            together: Button::secondary(-4),
            go_on: Button::new(-5),
            leave: Button::secondary(-6),
            again: Button::new(-7),
            sound: Slider::new(-8, 0, 100, i32::from(home.sound)).with_step(5),
            music: Slider::new(-9, 0, 100, i32::from(home.music)).with_step(5),
            shakes: Checkbox::new(-10, home.shakes),
            shelve: Button::secondary(-11),
            here: Button::new(-12),
            there: Button::new(-13),
            start: false,
        })
    }

    /// What is set is as `home` has it: it has come from another computer.
    pub(crate) fn sets(&mut self, home: &Home) {
        self.name.set_text(&home.name);
        self.sound.set_value(i32::from(home.sound));
        self.music.set_value(i32::from(home.music));
        self.shakes.checked = home.shakes;
    }
}

impl Page {
    /// The column the menus stand in, from `share` of the way down.
    fn column(&self, share: f32) -> Rows {
        let (w, h) = (self.window.width, self.window.height);
        let wide = (w - 32.0).clamp(120.0, 420.0);
        Rows {
            x: 0.5 * (w - wide),
            y: share * h,
            w: wide,
        }
    }

    fn title_rows(&self) -> (Rect, Rect, [Rect; 2]) {
        // Low windows, as a phone on its side, begin higher up.
        let mut rows = self.column(if self.window.height < 520.0 {
            0.4
        } else {
            0.44
        });
        if self.aside() {
            (rows.x, rows.w) = (LEFT, WIDE);
        }
        let [name, code] = rows.two(CONTROL_H);
        let alone = rows.next(CONTROL_H + 6.0);
        let together = rows.next(CONTROL_H);
        (name, code, [alone, together])
    }

    /// Whether the title stands to the left of the picture, and the island
    /// to the right of the title: where the window is wide enough.
    pub(crate) fn aside(&self) -> bool {
        self.shows == Shows::Title && self.window.width >= 1000.0 && self.window.height >= 520.0
    }

    /// Where the middle of the title is across, and how wide its text may be.
    fn across(&self) -> (f32, f32) {
        let w = self.window.width;
        if self.aside() {
            (LEFT + 0.5 * WIDE, WIDE)
        } else {
            (0.5 * w, (w - 32.0).clamp(80.0, 720.0))
        }
    }

    /// The two to choose between.
    fn which_rows(&self) -> [Rect; 2] {
        let mut rows = self.column(0.5);
        [rows.next(CONTROL_H + 6.0), rows.next(CONTROL_H + 6.0)]
    }

    /// Whether the player is to say which of two goes on, now: not in the
    /// middle of a fight.
    fn asks_which(&self) -> bool {
        self.there.is_some() && self.shows != Shows::Plays
    }

    /// Go on, leave, keep it with Vy-ID; how loud; and the shaking.
    fn pause_rows(&self) -> ([Rect; 3], [Rect; 2], Rect) {
        let mut rows = self.column(if self.window.height < 520.0 {
            0.3
        } else {
            0.38
        });
        let go_on = rows.next(CONTROL_H + 6.0);
        let [sound, music] = rows.two(56.0);
        let shakes = rows.next(30.0);
        let [leave, shelve] = rows.two(CONTROL_H);
        ([go_on, leave, shelve], [sound, music], shakes)
    }

    fn again_row(&self) -> Rect {
        let mut rows = self.column(0.44);
        rows.next(CONTROL_H + 6.0)
    }

    /// A menu's event: what was pressed in it.
    pub(crate) fn chooses(&mut self, event: Event<'_>) -> bool {
        let mut ui = Input::new(event);
        let theme = self.menu.theme;
        if self.asks_which() {
            let [here, there] = self.which_rows();
            if self.menu.here.event(&mut ui, here, &theme).activated() {
                self.chooses_home(true);
            } else if self.menu.there.event(&mut ui, there, &theme).activated() {
                self.chooses_home(false);
            }
            return ui.redraw();
        }
        match self.shows {
            Shows::Title => {
                let (name, code, [alone, together]) = self.title_rows();
                let m = &mut self.menu;
                if m.name.event(&mut ui, name, &theme).changed() {
                    self.home.name = m.name.text().into();
                }
                let enter = m.code.event(&mut ui, code, &theme).activated();
                if m.together.event(&mut ui, together, &theme).activated() || enter {
                    let code: String = m.code.text().trim().to_uppercase();
                    self.begins(Some(&code));
                } else if m.alone.event(&mut ui, alone, &theme).activated() {
                    self.begins(None);
                }
            }
            Shows::Paused => {
                let ([go_on, leave, shelve], [sound, music], shakes) = self.pause_rows();
                let shelved = self.is_shelved();
                let m = &mut self.menu;
                let mut set = m.sound.event(&mut ui, sound, &theme).changed();
                set |= m.music.event(&mut ui, music, &theme).changed();
                set |= m.shakes.event(&mut ui, shakes, &theme).changed();
                let on = m.go_on.event(&mut ui, go_on, &theme).activated();
                let out = m.leave.event(&mut ui, leave, &theme).activated();
                let keep = !shelved && m.shelve.event(&mut ui, shelve, &theme).activated();
                if set {
                    self.home.sound = m.sound.value() as u8;
                    self.home.music = m.music.value() as u8;
                    self.home.shakes = m.shakes.checked;
                    self.tunes();
                    self.keeps();
                }
                if on {
                    self.goes_on();
                } else if out {
                    self.leaves();
                } else if keep {
                    self.shelves();
                }
            }
            Shows::Plays => {
                let r = self.again_row();
                if self.menu.again.event(&mut ui, r, &theme).activated() {
                    self.table.order(rules::Order::Again);
                    self.acts.rests();
                    self.locks();
                }
            }
        }
        ui.redraw()
    }

    /// What is shown while the hill is built.
    pub(crate) fn curtain(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        f.rect(Rect::new(0.0, 0.0, w, h), 0.0, Color::rgb(0x16, 0x1E, 0x24))?;
        // As the evening it opens on: light low down.
        let low = Rect::new(0.0, 0.4 * h, w, 0.6 * h);
        hud::shade(
            f,
            low,
            Side::Bottom,
            Color::rgba(0xC8, 0x8A, 0x5A, 0x70),
            self.window.scale,
        )?;
        let m = &self.menu;
        let y = 0.38 * h;
        let big = self.middle(f, y, m.big, words::TITLE, Role::Heading)?;
        let wide = (0.5 * w).min(260.0);
        let bar = Rect::new(0.5 * (w - wide), y + big + 22.0, wide, 3.0);
        f.rect(bar, 1.5, EMPTY)?;
        let share = self.share().clamp(0.02, 1.0);
        f.rect(Rect::new(bar.x, bar.y, share * wide, bar.h), 1.5, GOLD)?;
        self.middle(f, bar.bottom() + 16.0, m.small, words::LOADS, Role::Text)?;
        let said = format!("{} procent", (100.0 * share) as i32);
        f.sem.node(Role::Progress, bar, &said)?;
        Ok(())
    }

    /// Text in the middle of the window; how high it is.
    fn middle(
        &self,
        f: &mut Frame,
        y: f32,
        style: StyleId,
        text: &str,
        role: Role,
    ) -> Result<f32, VyError> {
        let w = self.window.width;
        let across = (0.5 * w, (w - 32.0).clamp(80.0, 720.0));
        self.line(f, across, y, (style, text, role))
    }

    /// Text about `mid`, at most so wide; how high it is.
    fn line(
        &self,
        f: &mut Frame,
        (mid, most): (f32, f32),
        y: f32,
        (style, text, role): (StyleId, &str, Role),
    ) -> Result<f32, VyError> {
        let size = text_measure(style, most, text)?;
        let r = Rect::new(mid - 0.5 * size.w, y, size.w, size.h);
        f.text(r.x, r.y, most, style, text)?;
        f.sem.node(role, r, text)?;
        Ok(size.h)
    }

    /// Everything over the picture.
    #[inline(never)]
    pub(crate) fn over(&mut self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let whole = Rect::new(0.0, 0.0, w, h);
        f.sem.node(Role::Image, whole, words::ALT)?;
        if self.asks_which() {
            return self.which(f);
        }
        match self.shows {
            Shows::Title => self.title(f),
            Shows::Paused => self.pause(f),
            Shows::Plays => {
                self.bars_go();
                self.names(f)?;
                self.aimed(f)?;
                self.told(f)?;
                if self.done() {
                    self.won(f)?;
                }
                Ok(())
            }
        }
    }

    fn title(&mut self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let low = h < 520.0;
        let aside = self.aside();
        if aside {
            let side = Rect::new(0.0, 0.0, 2.0 * (LEFT + WIDE), h);
            hud::shade(
                f,
                side,
                Side::Left,
                Color::rgba(0x0B, 0x13, 0x15, 0xE8),
                self.window.scale,
            )?;
        } else {
            let veil = Color::rgba(0x0B, 0x13, 0x15, 0x90);
            f.rect(Rect::new(0.0, 0.0, w, h), 0.0, veil)?;
        }
        let across = self.across();
        // A long name is written smaller.
        let m = &self.menu;
        let (style, words) = (m.big, words::TITLE);
        let size = text_measure(style, 0.0, words)?;
        let (style, size) = if size.w > across.1 {
            (m.middle, text_measure(m.middle, across.1, words)?)
        } else {
            (style, size)
        };
        let (name, code, [alone, together]) = self.title_rows();
        // What it is about stands right over what there is to press.
        let small = self.menu.small;
        let lead: f32 = words::LEAD
            .iter()
            .map(|l| text_measure(small, across.1, l).map(|s| s.h))
            .sum::<Result<f32, _>>()?;
        let gap = if low { 6.0 } else { 14.0 };
        let mut y = (name.y - 3.0 * gap - lead - size.h).max(8.0);
        let left = |wide: f32| {
            if aside {
                LEFT
            } else {
                across.0 - 0.5 * wide
            }
        };
        let at = Rect::new(left(size.w), y, size.w, size.h);
        f.text(at.x, at.y, across.1, style, words)?;
        f.sem.node(Role::Heading, at, words)?;
        y += size.h + 0.4 * gap;
        f.rect(Rect::new(left(56.0), y, 56.0, 2.0), 1.0, GOLD)?;
        y += gap;
        for line in words::LEAD {
            y += self.says_at(f, left, across.1, y, line)?;
        }
        let said = words::seat(self.table.seat());
        let m = &mut self.menu;
        let theme = m.theme;
        m.name
            .draw(f, name, &theme, Label::hidden(words::NAME), words::NAME)?;
        m.code
            .draw(f, code, &theme, Label::hidden(words::CODE), words::CODE)?;
        m.alone.draw(f, alone, &theme, words::ALONE)?;
        m.together.draw(f, together, &theme, words::TOGETHER)?;
        let mut y = together.bottom() + 14.0;
        let (kept, until) = self.said;
        if self.now <= until && !kept.is_empty() {
            y += self.says_at(f, left, across.1, y, kept)? + 6.0;
        }
        if !said.is_empty() {
            y += self.says_at(f, left, across.1, y, said)? + 6.0;
        }
        if self.home.best > 0 {
            let best = self.home.best / 60;
            let line = format!("Bästa tid {}:{:02}", best / 60, best % 60);
            y += self.says_at(f, left, across.1, y, &line)? + 6.0;
        }
        if self.tells_keys() {
            let caps = Caps {
                centred: !aside,
                ..self.menu.caps
            };
            let room = Rect::new(across.0 - 0.5 * across.1, y + 10.0, across.1, 0.0);
            hud::keys(f, room, &caps, &self.how(), true)?;
        }
        Ok(())
    }

    /// A small line where `left` says one so wide begins; how high it is.
    fn says_at(
        &self,
        f: &mut Frame,
        left: impl Fn(f32) -> f32,
        most: f32,
        y: f32,
        text: &str,
    ) -> Result<f32, VyError> {
        let style = self.menu.small;
        let size = text_measure(style, most, text)?;
        let r = Rect::new(left(size.w), y, size.w, size.h);
        f.text(r.x, r.y, most, style, text)?;
        f.sem.node(Role::Text, r, text)?;
        Ok(size.h)
    }

    /// Whether there is room for how one plays: a window that is narrow or
    /// low is a telephone's, whose own buttons say what they do.
    fn tells_keys(&self) -> bool {
        self.window.width >= 720.0 && self.window.height >= 520.0
    }

    /// How one plays: what the player has, and what each does.
    fn how(&self) -> Vec<(String, &'static str)> {
        let sign = |k: usize| self.acts.sign(k).map_or(String::new(), |s| s.name(&KEYS));
        let mut all = if self.acts.by_pad() {
            alloc::vec![
                (String::from("Vänster spak"), words::WALK),
                (String::from("Höger spak"), words::LOOK),
            ]
        } else {
            alloc::vec![
                (crate::WAY.map(sign).concat(), words::WALK),
                (String::from("Mus"), words::LOOK),
            ]
        };
        all.extend([HEW, HEAVY, BLOCK, ROLL].map(|k| (sign(k), words::ACTS[k])));
        let roll = sign(ROLL);
        if !roll.is_empty() {
            all.push((format!("Håll {roll}"), words::RUSH));
        }
        all.extend([LEAP, LOCK].map(|k| (sign(k), words::ACTS[k])));
        all.retain(|(key, _)| !key.is_empty());
        all
    }

    /// What there is to say of what is kept, for a while; how high it is.
    fn told_of_keeping(&self, f: &mut Frame, across: (f32, f32), y: f32) -> Result<f32, VyError> {
        let (what, until) = self.said;
        if what.is_empty() || self.now > until {
            return Ok(0.0);
        }
        Ok(self.line(f, across, y, (self.menu.small, what, Role::Text))? + 4.0)
    }

    /// Both have gone on: which one is it to be.
    fn which(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        f.rect(Rect::new(0.0, 0.0, w, h), 0.0, VEIL)?;
        let Some(there) = &self.there else {
            return Ok(());
        };
        let m = &self.menu;
        let mut y = 0.12 * h;
        y += self.middle(f, y, m.middle, words::WHICH, Role::Heading)? + 6.0;
        y += self.middle(f, y, m.small, words::WHICH_WHY, Role::Text)? + 6.0;
        for (whose, one) in [(words::HERE, &self.home), (words::THERE, there)] {
            let line = format!("{whose}: {}", words::far(one.lit, one.best));
            y += self.middle(f, y, m.small, &line, Role::Text)? + 4.0;
        }
        let theme = m.theme;
        let [here, there] = self.which_rows();
        m.here.draw(f, here, &theme, words::HERE)?;
        m.there.draw(f, there, &theme, words::THERE)
    }

    fn pause(&mut self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        f.rect(Rect::new(0.0, 0.0, w, h), 0.0, VEIL)?;
        let ([go_on, leave, shelve], [sound, music], shakes) = self.pause_rows();
        self.middle(
            f,
            go_on.y - 74.0,
            self.menu.big,
            words::PAUSE,
            Role::Heading,
        )?;
        let theme = self.menu.theme;
        let m = &self.menu;
        m.go_on.draw(f, go_on, &theme, words::GO_ON)?;
        for (slider, r, name) in [
            (&m.sound, sound, words::WORLD),
            (&m.music, music, words::MUSIC),
        ] {
            f.text(r.x + 4.0, r.y, r.w, m.small, name)?;
            slider.draw(f, r, &theme, name)?;
        }
        m.shakes.draw(f, shakes, &theme, words::SHAKES)?;
        m.leave.draw(f, leave, &theme, words::LEAVE)?;
        let small = m.small;
        if self.is_shelved() {
            let size = text_measure(small, shelve.w, words::SHELVED)?;
            let at = Rect::new(
                shelve.x,
                shelve.y + 0.5 * (shelve.h - size.h),
                size.w,
                size.h,
            );
            f.text(at.x, at.y, shelve.w, small, words::SHELVED)?;
            f.sem.node(Role::Text, at, words::SHELVED)?;
        } else {
            m.shelve.draw(f, shelve, &theme, words::SHELVE)?;
        }
        let mut y = leave.y + leave.h + 12.0;
        let told = self.told_of_keeping(f, self.across(), y)?;
        y += told;
        if self.table.seat() != Seat::Alone {
            if told == 0.0 {
                y += self.middle(f, y, small, words::PAUSE_ROOM, Role::Text)? + 4.0;
            }
            let code = format!("Rummets kod: {}", self.table.code());
            y += self.middle(f, y, self.menu.middle, &code, Role::Text)? + 4.0;
        }
        if self.tells_keys() {
            let (mid, most) = self.across();
            let room = Rect::new(mid - 0.5 * most, y + 14.0, most, 0.0);
            hud::keys(f, room, &self.menu.caps, &self.how(), true)?;
        }
        Ok(())
    }

    /// The others' names over their heads.
    fn names(&self, f: &mut Frame) -> Result<(), VyError> {
        let rules = self.table.world();
        let Some(people) = self.people() else {
            return Ok(());
        };
        for seat in (0..SEATS).filter(|s| *s != self.table.me()) {
            let hero = &rules.heroes[seat];
            let Some(at) = people.place(seat).filter(|_| hero.here) else {
                continue;
            };
            if let Some((x, y, far)) = self.seen(on(at, 1.95)) {
                if far < 40.0 {
                    let size = text_measure(self.menu.small, 0.0, &hero.name)?;
                    let r = Rect::new(x - 0.5 * size.w, y - size.h, size.w, size.h);
                    f.rect(r.inset(-5.0), 5.0, PANEL)?;
                    f.text(r.x, r.y, 0.0, self.menu.small, &hero.name)?;
                    f.sem.node(Role::Text, r, &hero.name)?;
                }
            }
        }
        Ok(())
    }

    /// Four corners round the guard the eye is on, and over each that fights
    /// what it has left: its life, and under it how near it is to losing its
    /// footing.
    fn aimed(&self, f: &mut Frame) -> Result<(), VyError> {
        let marks = self.marks();
        for m in &marks {
            let k = m.id as usize - 1;
            let (Some(g), Some(gauge)) =
                (self.table.world().guards.get(k), self.menu.theirs.get(k))
            else {
                continue;
            };
            let on_it = m.id == self.aim.on();
            let Some((x, y, far)) = self.seen(on(m.at, 1.0)) else {
                continue;
            };
            if on_it {
                let half =
                    (self.window.height / far.max(1.0)).clamp(16.0, 120.0) * self.aim.closes();
                hud::corners(f, (x, y), (half, 1.1 * half), INK)?;
            }
            // Far off, and one nobody has touched, says nothing.
            if far > 16.0 || (!on_it && gauge.trail() > 0.999) {
                continue;
            }
            let Some((x, y, _)) = self.seen(on(m.at, 2.55)) else {
                continue;
            };
            let wide = (900.0 / far.max(4.0)).clamp(64.0, 150.0);
            let r = Rect::new(x - 0.5 * wide, y.max(56.0), wide, 6.0);
            let open = g.does == Does::Reels || g.poise.shaken > 0.0;
            let name = match (on_it, open) {
                (true, true) => words::GUARD_AIMED_OPEN,
                (true, false) => words::GUARD_AIMED,
                (false, true) => words::GUARD_OPEN,
                (false, false) => words::GUARD,
            };
            gauge.draw(f, r, HEART, name)?;
            let share = if open {
                1.0
            } else {
                1.0 - (g.poise.left / g.poise.most.max(1.0)).clamp(0.0, 1.0)
            };
            if share > 0.02 {
                let long = share * wide;
                let r = Rect::new(x - 0.5 * long, r.bottom() + 4.0, long, 2.5);
                f.rect(r, 1.2, if open { INK } else { GOLD })?;
            }
        }
        Ok(())
    }

    /// The gauges go to what the rules say.
    fn bars_go(&mut self) {
        let dt = self.dt;
        let rules = self.table.world();
        let own = &rules.heroes[self.table.me()].fight;
        let now = [own.life / LIFE, own.breath / vy_sdk::fight::BREATH];
        for (bar, now) in self.menu.bars.iter_mut().zip(now) {
            bar.goes(now, dt);
        }
        for (bar, g) in self.menu.theirs.iter_mut().zip(&rules.guards) {
            bar.goes(g.life / GUARD_LIFE, dt);
        }
    }

    /// How it goes: one's life, those who are left, and what there is to do.
    fn told(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let rules = self.table.world();
        let hero = &rules.heroes[self.table.me()];
        // Struck: the edge goes red for a moment.
        let hurt = rules
            .happened
            .iter()
            .filter(|h| h.what == What::Hurt && usize::from(h.who) == self.table.me())
            .map(|h| 1.0 - rules.since(h) / 0.4)
            .fold(0.0, f32::max);
        if hurt > 0.0 {
            let red = Color::rgba(0xA8, 0x18, 0x0C, (150.0 * hurt) as u8);
            hud::shade(
                f,
                Rect::new(0.0, 0.0, w, 0.4 * h),
                Side::Top,
                red,
                self.window.scale,
            )?;
            hud::shade(
                f,
                Rect::new(0.0, 0.6 * h, w, 0.4 * h),
                Side::Bottom,
                red,
                self.window.scale,
            )?;
        }
        // One's life and breath, above to the left: a phone's stick lies below.
        let small = w < 720.0;
        let (x, y) = if small { (46.0, 20.0) } else { (62.0, 26.0) };
        let all = (0.25 * w).clamp(130.0, 290.0);
        let sign = if small { 13.0 } else { 18.0 };
        flame(f, (x - 14.0 - sign, y + 9.0), sign)?;
        let own = &hero.fight;
        let [life, breath] = &self.menu.bars;
        life.draw(f, Rect::new(x, y, all, 10.0), HEART, words::LIFE)?;
        // Spent it is dull until it comes back.
        let (air, name) = if own.winded > 0.0 {
            (SPENT, words::WINDED)
        } else {
            (AIR, words::BREATH)
        };
        let r = Rect::new(x, y + 16.0, 0.74 * all, 5.0);
        breath.draw(f, r, air, name)?;
        // Those who are left, above in the middle.
        let line = if self.lies() {
            words::FELL.into()
        } else if rules.lit > 0 {
            String::new()
        } else if rules.left() > 0 {
            words::guards_left(rules.left())
        } else if rules.lights > 0.0 {
            words::BY_FIRE.into()
        } else {
            words::TO_FIRE.into()
        };
        let mid = 0.5 * w;
        // Under what a client writes over the page on the whole screen
        // (SPEC-7.2.15), and under the life where the window is narrow.
        let mut y = if small { 74.0 } else { 34.0 };
        if rules.lit == 0 && rules.left() > 0 && !self.lies() {
            // Those who are left, under one's own life: a sign for each, and
            // those who still stand burn.
            let (x, y) = (r.x + 6.0, r.bottom() + 17.0);
            for k in 0..GUARDS {
                let left = k < rules.left();
                let ink = if left { GOLD } else { EMPTY };
                lozenge(f, (x + 20.0 * k as f32, y), 5.5, ink, left)?;
            }
            let all = Rect::new(r.x, y - 8.0, 20.0 * GUARDS as f32, 16.0);
            f.sem.node(Role::Text, all, &line)?;
        } else if !line.is_empty() {
            y += hud::band(f, (mid, self.plate_wide()), y, self.menu.small, &line)? + 6.0;
        }
        let seat = words::seat(self.table.seat());
        if !seat.is_empty() {
            hud::band(f, (mid, self.plate_wide()), y, self.menu.small, seat)?;
        }
        // To one who has not come far yet: how one plays. A phone's own
        // buttons say what they do.
        if rules.time() < TELLS && self.home.lit == 0 && self.tells_keys() {
            let most = (w - 48.0).clamp(80.0, 980.0);
            let (caps, how) = (&self.menu.caps, self.how());
            let mut room = Rect::new(mid - 0.5 * most, 0.0, most, 0.0);
            let high = hud::keys(f, room, caps, &how, false)?;
            room.y = h - 18.0 - high;
            let dark = Rect::new(0.0, room.y - 70.0, w, high + 88.0);
            hud::shade(
                f,
                dark,
                Side::Bottom,
                Color::rgba(0x08, 0x0E, 0x0E, 0xB8),
                self.window.scale,
            )?;
            hud::keys(f, room, caps, &how, true)?;
        }
        Ok(())
    }

    /// How wide the text on a plate may be.
    fn plate_wide(&self) -> f32 {
        (self.window.width - 40.0).clamp(80.0, 760.0)
    }

    fn won(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        f.rect(
            Rect::new(0.0, 0.0, w, h),
            0.0,
            Color::rgba(0x10, 0x1C, 0x1A, 0x60),
        )?;
        let r = self.again_row();
        self.middle(f, r.y - 112.0, self.menu.big, words::LIT, Role::Heading)?;
        let took = self.table.world().took() / 60;
        let line = format!("Det tog {}:{:02}", took / 60, took % 60);
        self.middle(f, r.y - 46.0, self.menu.middle, &line, Role::Text)?;
        let theme = self.menu.theme;
        self.menu.again.draw(f, r, &theme, words::AGAIN)
    }
}

/// The sign of the one who bears the fire, in a ring.
fn flame(f: &mut Frame, (x, y): (f32, f32), r: f32) -> Result<(), VyError> {
    let round =
        |f: &mut Frame, r: f32, ink| f.rect(Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), r, ink);
    round(f, r + 1.5, Color::rgb(0xB9, 0x8A, 0x46))?;
    round(f, r, Color::rgb(0x17, 0x20, 0x20))?;
    let mut p = Path::new();
    p.move_to(x + 0.06 * r, y - 0.72 * r)
        .quad_to(x + 0.62 * r, y - 0.05 * r, x + 0.42 * r, y + 0.32 * r)
        .quad_to(x + 0.24 * r, y + 0.66 * r, x, y + 0.66 * r)
        .quad_to(x - 0.42 * r, y + 0.62 * r, x - 0.44 * r, y + 0.16 * r)
        .quad_to(x - 0.42 * r, y - 0.12 * r, x - 0.22 * r, y - 0.3 * r)
        .quad_to(x - 0.16 * r, y - 0.02 * r, x - 0.02 * r, y - 0.06 * r)
        .quad_to(x + 0.14 * r, y - 0.3 * r, x + 0.06 * r, y - 0.72 * r)
        .close();
    f.path(&p, GOLD, 0.0)?;
    Ok(())
}

/// A sign for one that is left, or was.
fn lozenge(
    f: &mut Frame,
    (x, y): (f32, f32),
    r: f32,
    ink: Color,
    whole: bool,
) -> Result<(), VyError> {
    let mut p = Path::new();
    p.move_to(x, y - 1.25 * r)
        .line_to(x + r, y)
        .line_to(x, y + 1.25 * r)
        .line_to(x - r, y)
        .close();
    f.path(&p, Color::rgba(0x08, 0x0C, 0x0C, 0x90), 5.0)?;
    if whole {
        f.path(&p, ink, 0.0)?;
    } else {
        f.path(&p, ink, 1.5)?;
    }
    Ok(())
}
