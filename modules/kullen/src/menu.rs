//! What lies over the picture: the title, the pause, and what one is told
//! while one plays. Every rectangle follows from the window, and the picture
//! and the presses use the same ones.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use rules::{What, LIFE, SEATS};
use vy_sdk::acts::Words;
use vy_sdk::prelude::*;
use vy_sdk::table::Seat;
use vy_sdk::ui::{Button, Checkbox, Input, Label, Palette, Slider, TextBox, Theme, CONTROL_H};

use crate::world::on;
use crate::{words, Home, Page, Shows, BLOCK, HEAVY, HEW, LEAP, LOCK, ROLL};

const INK: Color = Color::rgb(0xF8, 0xF4, 0xEA);
const DIM: Color = Color::rgb(0xD6, 0xDC, 0xD2);
const VEIL: Color = Color::rgba(0x12, 0x1C, 0x1A, 0xC4);
/// Half the width of the title where it stands beside the island.
const ASIDE: f32 = 238.0;
const PANEL: Color = Color::rgba(0x12, 0x1C, 0x1A, 0x96);
const HEART: Color = Color::rgb(0xE2, 0x5A, 0x44);
const AIR: Color = Color::rgb(0x8F, 0xC4, 0x9A);
const EMPTY: Color = Color::rgba(0xFF, 0xFF, 0xFF, 0x30);

pub(crate) struct Menu {
    theme: Theme,
    big: StyleId,
    middle: StyleId,
    small: StyleId,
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
            accent: Color::rgb(0xE9, 0xB4, 0x5C),
            on_accent: Color::rgb(0x24, 0x1A, 0x0C),
            ..Palette::DARK
        };
        Ok(Menu {
            theme: Theme::custom(palette, Font::Sans, 16.0)?,
            big: text_style(Font::Sans, 44.0, 700, INK)?,
            middle: text_style(Font::Sans, 20.0, 700, INK)?,
            small: text_style(Font::Sans, 15.0, 400, DIM)?,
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
            0.36
        } else {
            0.46
        });
        let [name, code] = rows.two(CONTROL_H);
        let alone = rows.next(CONTROL_H + 6.0);
        let together = rows.next(CONTROL_H);
        let there = |r: Rect| {
            Rect::new(
                r.x + self.across().0 - 0.5 * self.window.width,
                r.y,
                r.w,
                r.h,
            )
        };
        (there(name), there(code), [there(alone), there(together)])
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
            (ASIDE, 2.0 * ASIDE - 24.0)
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
        f.rect(Rect::new(0.0, 0.0, w, h), 0.0, Color::rgb(0x2C, 0x46, 0x3E))?;
        let m = &self.menu;
        self.middle(f, 0.36 * h, m.big, words::TITLE, Role::Heading)?;
        let wide = (0.5 * w).min(320.0);
        let bar = Rect::new(0.5 * (w - wide), 0.36 * h + 76.0, wide, 6.0);
        f.rect(bar, 3.0, EMPTY)?;
        let share = self.share().clamp(0.02, 1.0);
        f.rect(Rect::new(bar.x, bar.y, share * wide, bar.h), 3.0, INK)?;
        let said = format!("{}: {} procent", words::LOADS, (100.0 * share) as i32);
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
        if self.aside() {
            f.rect(Rect::new(0.0, 0.0, 2.0 * ASIDE, h), 0.0, PANEL)?;
        } else {
            let veil = Color::rgba(0x10, 0x1C, 0x1A, 0x50);
            f.rect(Rect::new(0.0, 0.0, w, h), 0.0, veil)?;
        }
        let across = self.across();
        let y = if low { 0.06 * h } else { 0.17 * h };
        // A long name is written smaller.
        let wide = text_measure(self.menu.big, 0.0, words::TITLE)?.w;
        let style = if wide > across.1 {
            self.menu.middle
        } else {
            self.menu.big
        };
        let big = self.line(f, across, y, (style, words::TITLE, Role::Heading))?;
        let mut y = y + big + 6.0;
        for line in words::LEAD {
            y += self.line(f, across, y, (self.menu.small, line, Role::Text))?;
        }
        let (name, code, [alone, together]) = self.title_rows();
        let said = words::seat(self.table.seat());
        let small = self.menu.small;
        let m = &mut self.menu;
        let theme = m.theme;
        m.name
            .draw(f, name, &theme, Label::hidden(words::NAME), words::NAME)?;
        m.code
            .draw(f, code, &theme, Label::hidden(words::CODE), words::CODE)?;
        m.alone.draw(f, alone, &theme, words::ALONE)?;
        m.together.draw(f, together, &theme, words::TOGETHER)?;
        let mut y = together.y + together.h + 12.0;
        y += self.told_of_keeping(f, across, y)?;
        if !said.is_empty() {
            y += self.line(f, across, y, (small, said, Role::Text))? + 6.0;
        }
        if self.home.best > 0 {
            let best = self.home.best / 60;
            let line = format!("Bästa tid {}:{:02}", best / 60, best % 60);
            y += self.line(f, across, y, (small, &line, Role::Text))? + 6.0;
        }
        if !low {
            for line in self.how(self.aside()) {
                y += self.line(f, across, y, (small, &line, Role::Text))?;
            }
        }
        Ok(())
    }

    /// How one plays, with the names of what the player has: three lines, or
    /// four `narrow` ones.
    fn how(&self, narrow: bool) -> Vec<String> {
        let sign = |k: usize| {
            self.acts
                .sign(k)
                .map_or(String::new(), |s| s.name(&Words::SWEDISH))
        };
        let way = if self.acts.by_pad() {
            String::from("Gå: vänster spak. Se dig om: höger spak.")
        } else {
            let keys = crate::WAY.map(sign).concat();
            format!(
                "Gå: {keys}. Se dig om: musen. {}: {}.",
                words::ACTS[LOCK],
                sign(LOCK)
            )
        };
        let act = |k: usize| format!("{}: {}", words::ACTS[k], sign(k));
        let hew = format!("{}. {}.", act(HEW), act(HEAVY));
        let roll = format!("{}. {}.", act(ROLL), act(LEAP));
        let rush = format!("Rusa: håll in {}.", sign(ROLL));
        if narrow {
            alloc::vec![way, hew, roll, format!("{}. {rush}", act(BLOCK))]
        } else {
            alloc::vec![
                way,
                format!("{hew} {}.", act(BLOCK)),
                format!("{roll} {rush}")
            ]
        }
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
        if h > 520.0 {
            for line in self.how(false) {
                y += self.middle(f, y, small, &line, Role::Text)?;
            }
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

    /// Four corners round the guard the eye is on.
    fn aimed(&self, f: &mut Frame) -> Result<(), VyError> {
        let marks = self.marks();
        let Some(m) = marks.iter().find(|m| m.id == self.aim.on()) else {
            return Ok(());
        };
        let Some((x, y, far)) = self.seen(on(m.at, 1.0)) else {
            return Ok(());
        };
        let half = (self.window.height / far.max(1.0)).clamp(16.0, 120.0) * self.aim.closes();
        let (long, thick) = (0.3 * half, 2.0);
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (cx, cy) = (x + sx * half, y + sy * 1.1 * half);
            let left = if sx < 0.0 { cx } else { cx - long };
            let top = if sy < 0.0 { cy } else { cy - long };
            f.rect(Rect::new(left, cy - 0.5 * thick, long, thick), 1.0, INK)?;
            f.rect(Rect::new(cx - 0.5 * thick, top, thick, long), 1.0, INK)?;
        }
        Ok(())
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
            let red = Color::rgba(0xC8, 0x24, 0x14, (76.0 * hurt) as u8);
            f.rect(Rect::new(0.0, 0.0, w, h), 0.0, red)?;
        }
        // One's life and breath, above to the left: a phone's stick lies below.
        let (x, y) = (16.0, 14.0);
        let all = (0.24 * w).clamp(150.0, 260.0);
        f.rect(Rect::new(x - 6.0, y - 6.0, all + 12.0, 36.0), 9.0, PANEL)?;
        let own = &hero.fight;
        let life = (own.life / LIFE).clamp(0.0, 1.0);
        let breath = (own.breath / vy_sdk::fight::BREATH).clamp(0.0, 1.0);
        // Spent it is dull until it comes back.
        let air = if own.winded > 0.0 { EMPTY } else { AIR };
        let bars = [
            (y, 13.0, life, HEART, words::LIFE),
            (y + 17.0, 7.0, breath, air, words::BREATH),
        ];
        for (y, high, much, ink, name) in bars {
            let whole = Rect::new(x, y, all, high);
            f.rect(whole, 0.5 * high, EMPTY)?;
            if much > 0.0 {
                let wide = (much * all).max(high);
                f.rect(Rect::new(x, y, wide, high), 0.5 * high, ink)?;
            }
            let said = format!("{name}: {} procent", (100.0 * much) as i32);
            f.sem.node(Role::Progress, whole, &said)?;
        }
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
        let seat = words::seat(self.table.seat());
        let mut y = 12.0;
        for line in [line.as_str(), seat] {
            if !line.is_empty() {
                // Beside the life where the window is narrow.
                let y0 = if w < 560.0 { y + 36.0 } else { y };
                self.plate(f, y0, line)?;
                y += 34.0;
            }
        }
        // To one who has not come far yet: how one plays.
        if rules.time() < 14.0 && self.home.lit == 0 {
            // A phone's own buttons say what they do.
            let lines = self.how(false);
            // From below and up: in a narrow window a line is two.
            let mut y = h - 20.0;
            for line in lines.iter().rev().filter(|_| h >= 520.0) {
                y -= text_measure(self.menu.small, self.plate_wide(), line)?.h;
                self.plate(f, y, line)?;
                y -= 14.0;
            }
        }
        Ok(())
    }

    /// How wide the text on a plate may be.
    fn plate_wide(&self) -> f32 {
        (self.window.width - 40.0).clamp(80.0, 760.0)
    }

    /// A line on a dark plate in the middle of the window.
    fn plate(&self, f: &mut Frame, y: f32, text: &str) -> Result<(), VyError> {
        let (w, most) = (self.window.width, self.plate_wide());
        let size = text_measure(self.menu.small, most, text)?;
        let r = Rect::new(0.5 * (w - size.w), y, size.w, size.h);
        f.rect(
            Rect::new(r.x - 12.0, r.y - 5.0, r.w + 24.0, r.h + 10.0),
            9.0,
            PANEL,
        )?;
        f.text(r.x, r.y, most, self.menu.small, text)?;
        f.sem.node(Role::Text, r, text)?;
        Ok(())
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
