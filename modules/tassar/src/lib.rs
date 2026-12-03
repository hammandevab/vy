//! Tassar: two dogs on their hind legs, one keyboard, and obstacle
//! courses that neither gets through alone.
//!
//! - Kex runs with W, A, S, D and jumps with Space; Lakrits runs with
//!   the arrows and jumps with right Ctrl. Both are on the same screen,
//!   under one eye that backs away as they part, and a leash keeps them
//!   within what it can hold.
//! - What they do for each other: a button in the ground is on while a
//!   dog stands on it, and holds out a bridge, runs a lift or stops the
//!   robots for the other; two buttons may want a dog each; a dog's
//!   head is something to stand on, and from it a ledge too high for one
//!   is reached; some floors carry only the dog whose colour they have.
//! - Nobody is out: a dog that falls comes down at the last meeting
//!   place, the mat both have stood on together, and R takes both there.
//!   A course is done when both stand on the mat at the kennel.
//! - The world is the 3D layer of ABI 1.1 (SPEC appendix D): the page
//!   works out its models, a few a frame, and then sends a `SCENE` and a
//!   `MESH` for every thing where it is. The game goes in steps of 4 ms
//!   whatever the frames take (`world`).
//! - Ten of the fifteen courses have those who walk about: touched from
//!   the side they send a dog back, come down on from above they are
//!   squashed; some are too tall for that except from the other's head,
//!   and some are one dog's own. The last course has the largest robot,
//!   which takes three hits.
//! - It keeps nothing: no capability, and the best times live as long as
//!   the page.
#![cfg_attr(not(test), no_std)]
#[cfg(test)]
extern crate std;

extern crate alloc;

mod course;
mod math;
mod models;
mod scenery;
mod three;
mod world;

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use course::{Course, Who, COURSES};
use three::Three;
use vy_sdk::event::{button, key};
use vy_sdk::key_down;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Palette, Response, Theme};
use world::World;

/// Kex's keys, and R.
const KEY_A: i32 = 0x04;
const KEY_D: i32 = 0x07;
const KEY_R: i32 = 0x15;
const KEY_S: i32 = 0x16;
const KEY_W: i32 = 0x1A;
/// Lakrits's jump: right Ctrl (USB HID 228).
const KEY_RIGHT_CTRL: i32 = 0xE4;

const ID_MAIN: i32 = -10;
const ID_QUIT: i32 = -11;
const ID_PAUSE: i32 = -12;
const ID_PREV: i32 = -14;
const ID_NEXT: i32 = -15;

const CARD: Color = Color::rgba(0x14, 0x18, 0x34, 0xCC);
const BAR: Color = Color::rgba(0x14, 0x18, 0x34, 0x96);
const PALETTE: Palette = Palette::DARK;
/// How long a dog's name hangs over it after it is put in the world.
const TAG_MS: i32 = 6_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Before a run: the course is chosen.
    Ready,
    Running,
    Paused,
    /// Both are at the kennel.
    Cleared,
}

struct Styles {
    title: StyleId,
    big: StyleId,
    read: StyleId,
    hint: StyleId,
    tag: StyleId,
}

struct Layout {
    window: Rect,
    bar: Rect,
    pause: Rect,
    card: Rect,
    main: Rect,
    quit: Rect,
    prev: Rect,
    next: Rect,
}

struct Page {
    window: Window,
    theme: Theme,
    s: Styles,
    world: World,
    phase: Phase,
    /// The course on the first card.
    pick: u8,
    /// The best time of each course since the page was opened.
    best: [Option<i32>; COURSES as usize],
    /// The run that just ended beat the course's best.
    record: bool,
    /// The keyboard has put the focus on a button: Space and Enter are
    /// that button's.
    by_keys: bool,
    /// The last frame asked for the next: `dt_ms` is time to play.
    animating: bool,
    three: Three,
    main: Button,
    quit: Button,
    pause: Button,
    prev: Button,
    next: Button,
}

fn cat(parts: &[&str]) -> String {
    let mut s = String::new();
    for part in parts {
        s.push_str(part);
    }
    s
}

fn number(n: u32) -> String {
    let mut s = String::new();
    vy_sdk::num::push_int(&mut s, i64::from(n));
    s
}

/// `ms` as minutes and seconds, `1:05`.
fn clock(ms: i32) -> String {
    let seconds = (ms.max(0) / 1000) as u32;
    let mut s = number(seconds / 60);
    s.push(':');
    if seconds % 60 < 10 {
        s.push('0');
    }
    s.push_str(&number(seconds % 60));
    s
}

impl Page {
    fn layout(&self) -> Layout {
        let (w, h) = (self.window.width, self.window.height);
        let bar = Rect::new(12.0, 12.0, w - 24.0, 40.0);
        let pause = Rect::new(bar.x + bar.w - 92.0, bar.y + 4.0, 88.0, 32.0);
        let card_w = (w - 32.0).min(540.0);
        let mut lines_h = 0.0;
        if let Some((_, lines, _)) = self.card_text() {
            for line in &lines {
                let size = text_measure(self.s.hint, card_w - 40.0, line)
                    .unwrap_or(Size { w: 0.0, h: 20.0 });
                lines_h += size.h + 6.0;
            }
        }
        let card_h = 66.0 + lines_h + 70.0;
        // Under the bar, over the dogs: they are in the lower half of
        // the window, and are to be seen on every card.
        let card = Rect::new((w - card_w) / 2.0, 64.0, card_w, card_h);
        let row = card.y + card.h - 54.0;
        let main = Rect::new(card.x + (card.w - 170.0) / 2.0, row, 170.0, 38.0);
        let side = ((card.w - 170.0) / 2.0 - 28.0).min(120.0);
        let prev = Rect::new(main.x - side - 12.0, row, side, 38.0);
        let next = Rect::new(main.x + main.w + 12.0, row, side, 38.0);
        let quit = next;
        Layout {
            window: Rect::new(0.0, 0.0, w, h),
            bar,
            pause,
            card,
            main,
            quit,
            prev,
            next,
        }
    }

    /// The keys held, as the world wants them: Kex's and Lakrits's.
    fn held() -> [world::Input; 2] {
        let axis = |plus: i32, minus: i32| {
            f32::from(u8::from(key_down(plus))) - f32::from(u8::from(key_down(minus)))
        };
        [
            world::Input {
                x: axis(KEY_D, KEY_A),
                z: axis(KEY_W, KEY_S),
                hold: key_down(key::SPACE),
            },
            world::Input {
                x: axis(key::RIGHT, key::LEFT),
                z: axis(key::UP, key::DOWN),
                hold: key_down(KEY_RIGHT_CTRL),
            },
        ]
    }

    /// A fresh world on course `number`.
    fn enter(&mut self, number: u8) {
        self.world = World::new(Rc::new(Course::build(number)));
        self.three
            .follow(&self.world, 0, true, self.phase != Phase::Running);
    }

    /// The course on the first card is `pick`.
    fn choose(&mut self, pick: u8) {
        self.pick = pick.clamp(1, COURSES);
        self.phase = Phase::Ready;
        self.enter(self.pick);
    }

    /// What the card's main button does.
    fn go(&mut self) {
        match self.phase {
            Phase::Ready => {
                // The dogs have stood on the card's course: it starts
                // from the beginning.
                self.enter(self.pick);
                self.phase = Phase::Running;
            }
            Phase::Paused => self.phase = Phase::Running,
            Phase::Cleared => {
                let number = self.world.course.number;
                if number < COURSES {
                    self.pick = number + 1;
                    self.enter(self.pick);
                    self.phase = Phase::Running;
                } else {
                    self.choose(1);
                }
            }
            Phase::Running => {}
        }
        request_frame();
    }

    /// Both are at the kennel.
    fn cleared(&mut self) {
        let k = usize::from(self.world.course.number - 1);
        let time = self.world.time_ms;
        self.record = self.best[k].is_some_and(|best| time < best);
        if self.best[k].is_none_or(|best| time < best) {
            self.best[k] = Some(time);
        }
        self.phase = Phase::Cleared;
    }

    fn pause(&mut self) -> bool {
        if self.phase == Phase::Running {
            self.phase = Phase::Paused;
            true
        } else {
            false
        }
    }

    /// The line in the bar: the course, the bones, the time, the falls.
    fn status(&self) -> String {
        let w = &self.world;
        cat(&[
            "Bana ",
            &number(u32::from(w.course.number)),
            " av ",
            &number(u32::from(COURSES)),
            " · ",
            w.course.name,
            " · Ben ",
            &number(w.taken),
            " av ",
            &number(w.bones.len() as u32),
            " · Tid ",
            &clock(w.time_ms),
            " · Fall ",
            &number(w.falls),
            if w.boss.is_some() {
                " · Storsugaren "
            } else {
                ""
            },
            &w.boss.map_or(String::new(), |b| {
                cat(&[&number(u32::from(b.hits)), " av 3"])
            }),
        ])
    }

    /// The line for the boss's yard, once the two are near it: what to
    /// do about it now.
    fn boss_hint(&self, front: f32) -> Option<&'static str> {
        let (def, b) = self.world.course.boss.zip(self.world.boss)?;
        if front < def.yard.min[2] - 5.0 {
            return None;
        }
        let stunned = b.mood == world::Mood::Stunned;
        Some(match (b.mood, b.hits, stunned) {
            (world::Mood::Done, _, _) => "Storsugaren står still. Vägen till kojan är öppen!",
            (_, 0, false) => "Storsugaren kör på den som står på golvet. Lura den: en hund håller en knapp vid väggen, gul eller turkos, så att dess spärr är uppe innan den kör. Den andra ställer sig på golvet bakom spärren.",
            (_, 0, true) => "Den är yr! Upp på kompisens huvud och hoppa ner på knappen på dess tak.",
            (_, 1, false) => "En gång till, med spärren på andra sidan: den första är trasig. Akta er för småttingarna på golvet!",
            (_, 1, true) => "Den är yr! Knappen på taket är blå: Lakrits upp på Kex huvud och ner på knappen.",
            (_, _, false) => "Spärrarna är trasiga. Bryt strömmen: en hund på var rosa knapp. Sedan har ni bråttom!",
            (_, _, true) => "Strömmen är bruten! Knappen på taket är orange: Kex upp på Lakrits huvud och ner på knappen.",
        })
    }

    fn hud(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        f.rect(l.bar, 10.0, BAR)?;
        let mut x = l.bar.x + 14.0;
        if l.window.w >= 480.0 {
            let title = f.text(x, l.bar.y + 8.0, 0.0, self.s.title, "Tassar")?;
            let at = Rect::new(x, l.bar.y + 8.0, title.w, title.h);
            f.sem.node(Role::Heading, at, "Tassar")?;
            x += title.w + 16.0;
        } else {
            f.sem.node(
                Role::Heading,
                Rect::new(x, l.bar.y + 8.0, 0.0, 0.0),
                "Tassar",
            )?;
        }
        // The count, as much of it as there is room for before the
        // button; the node says all of it either way.
        let status = self.status();
        let w = &self.world;
        let short = cat(&[
            "Ben ",
            &number(w.taken),
            " av ",
            &number(w.bones.len() as u32),
            " · ",
            &clock(w.time_ms),
        ]);
        let time = clock(w.time_ms);
        let room = l.pause.x - 10.0 - x;
        let mut shown = &time;
        for form in [&status, &short] {
            if text_measure(self.s.read, 0.0, form)?.w <= room {
                shown = form;
                break;
            }
        }
        let size = f.text(x, l.bar.y + 11.0, 0.0, self.s.read, shown)?;
        f.sem.node(
            Role::Text,
            Rect::new(x, l.bar.y + 11.0, size.w, size.h),
            &status,
        )?;
        if self.phase == Phase::Running {
            self.pause.draw(f, l.pause, &self.theme, "Paus")?;
        }
        Ok(())
    }

    /// The line at the bottom while the game runs: what to do where the
    /// two are.
    fn hint(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        if self.phase != Phase::Running {
            return Ok(());
        }
        // The line is for where the one in front is: what is to be
        // done there is done by the two of them.
        let front = self.world.dogs[0].pos[2].max(self.world.dogs[1].pos[2]);
        let Some(text) = self
            .boss_hint(front)
            .or_else(|| self.world.course.hint_at(front))
        else {
            return Ok(());
        };
        let room = (l.window.w - 48.0).min(680.0);
        let size = text_measure(self.s.hint, room - 28.0, text)?;
        let pill = Rect::new(
            (l.window.w - size.w - 28.0) / 2.0,
            l.window.h - size.h - 34.0,
            size.w + 28.0,
            size.h + 16.0,
        );
        f.rect(pill, 12.0, BAR)?;
        f.text(pill.x + 14.0, pill.y + 8.0, room - 28.0, self.s.hint, text)?;
        f.sem.node(Role::Text, pill, text)?;
        Ok(())
    }

    /// Each dog's name over it, for a while after it is put in the
    /// world: who is who.
    fn tags(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        if self.phase != Phase::Running {
            return Ok(());
        }
        let eye = self.three.eye(l.window.w, l.window.h);
        for who in Who::BOTH {
            let d = &self.world.dogs[who.index()];
            if d.spawn_ms > TAG_MS {
                continue;
            }
            let over = [d.pos[0], d.pos[1] + world::TALL + 0.45, d.pos[2]];
            let Some((x, y)) = eye.project(over) else {
                continue;
            };
            let size = text_measure(self.s.tag, 0.0, who.name())?;
            let pill = Rect::new(
                x - size.w / 2.0 - 9.0,
                y - size.h - 6.0,
                size.w + 18.0,
                size.h + 6.0,
            );
            let c = models::colour(who);
            f.rect(pill, 9.0, Color::rgb(c[0], c[1], c[2]))?;
            f.text(pill.x + 9.0, pill.y + 3.0, 0.0, self.s.tag, who.name())?;
        }
        Ok(())
    }

    /// The card at rest: its heading, its lines and what its main
    /// button says.
    fn card_text(&self) -> Option<(String, Vec<String>, &'static str)> {
        let w = &self.world;
        let course = cat(&[
            "Bana ",
            &number(u32::from(w.course.number)),
            " av ",
            &number(u32::from(COURSES)),
            ": ",
            w.course.name,
            ".",
        ]);
        match self.phase {
            Phase::Running => None,
            Phase::Ready => {
                let mut last = course;
                if let Some(best) = self.best[usize::from(self.pick - 1)] {
                    last.push_str(" Bästa tid ");
                    last.push_str(&clock(best));
                    last.push('.');
                }
                Some((
                    String::from("Tassar"),
                    alloc::vec![
                        String::from("Två hundar, ett tangentbord. Ingen kommer fram ensam."),
                        String::from(
                            "Kex springer med WASD och hoppar med mellanslag. Lakrits springer med piltangenterna och hoppar med höger Ctrl."
                        ),
                        String::from(
                            "Stå på en knapp, så öppnas vägen för kompisen. Hoppa upp på kompisens huvud för att nå högre."
                        ),
                        String::from(
                            "Den som ramlar börjar om på senaste mötesplatsen. R tar er båda dit, Esc är paus."
                        ),
                        last,
                    ],
                    "Börja",
                ))
            }
            Phase::Paused => Some((
                String::from("Paus"),
                alloc::vec![
                    course,
                    String::from(
                        "Esc eller Enter fortsätter. R tar er båda till senaste mötesplatsen."
                    ),
                ],
                "Fortsätt",
            )),
            Phase::Cleared => {
                let mut lines = alloc::vec![cat(&[
                    w.course.name,
                    " på ",
                    &clock(w.time_ms),
                    ", med ",
                    &number(w.taken),
                    " av ",
                    &number(w.bones.len() as u32),
                    " ben och ",
                    &number(w.falls),
                    " fall.",
                ])];
                if self.record {
                    lines.push(String::from("Det är er bästa tid på banan."));
                }
                let last = w.course.number == COURSES;
                lines.push(String::from(if last {
                    "Det var sista banan. Bra jobbat, båda två! Enter går till start."
                } else {
                    "Enter går vidare till nästa bana."
                }));
                Some((
                    String::from("Framme!"),
                    lines,
                    if last { "Till start" } else { "Vidare" },
                ))
            }
        }
    }

    fn card(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        let Some((heading, lines, main)) = self.card_text() else {
            return Ok(());
        };
        let c = l.card;
        f.rect(c, 14.0, CARD)?;
        let line = Rect::new(c.x, c.y + 18.0, c.w, 36.0);
        f.text_centred(line, self.s.big, &heading)?;
        f.sem.node(Role::Heading, line, &heading)?;
        let mut y = c.y + 66.0;
        for text in &lines {
            let size = f.text(c.x + 20.0, y, c.w - 40.0, self.s.hint, text)?;
            f.sem.node(
                Role::Text,
                Rect::new(c.x + 20.0, y, c.w - 40.0, size.h),
                text,
            )?;
            y += size.h + 6.0;
        }
        self.main.draw(f, l.main, &self.theme, main)?;
        match self.phase {
            Phase::Paused => self.quit.draw(f, l.quit, &self.theme, "Avsluta")?,
            Phase::Ready => {
                self.prev.draw(f, l.prev, &self.theme, "Förra")?;
                self.next.draw(f, l.next, &self.theme, "Nästa")?;
            }
            _ => {}
        }
        Ok(())
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        let theme = Theme::custom(PALETTE, Font::Sans, 15.0)?;
        let white = Color::rgb(0xFF, 0xFF, 0xFF);
        let mut page = Self {
            window,
            theme,
            s: Styles {
                title: text_style(Font::Sans, 17.0, 700, white)?,
                big: text_style(Font::Sans, 26.0, 700, white)?,
                read: text_style(Font::Sans, 14.0, 500, Color::rgb(0xEA, 0xEE, 0xFF))?,
                hint: text_style(Font::Sans, 15.0, 400, Color::rgb(0xE4, 0xE8, 0xFA))?,
                tag: text_style(Font::Sans, 13.0, 700, white)?,
            },
            world: World::new(Rc::new(Course::build(1))),
            phase: Phase::Ready,
            pick: 1,
            best: [None; COURSES as usize],
            record: false,
            by_keys: false,
            animating: false,
            three: Three::new(),
            main: Button::new(ID_MAIN),
            quit: Button::secondary(ID_QUIT),
            pause: Button::secondary(ID_PAUSE),
            prev: Button::secondary(ID_PREV),
            next: Button::secondary(ID_NEXT),
        };
        page.three.follow(&page.world, 0, true, true);
        Ok(page)
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        // The models first, a few a frame; until they are all there the
        // world waits.
        let built = self.three.build(&self.world.course)?;
        // `dt_ms` is time to play only when the last frame asked for
        // this one; after a rest it is the time the page stood still.
        // In a pause the world stands; on the cards the dogs wait, wag
        // their tails and, at the kennel, hop.
        let live = built && self.phase != Phase::Paused;
        let ran = core::mem::replace(&mut self.animating, live);
        if live && ran {
            let keys = if self.phase == Phase::Running {
                Self::held()
            } else {
                [world::Input::default(); 2]
            };
            self.world.advance(dt_ms, keys);
            if self.phase == Phase::Running && self.world.won {
                self.cleared();
            }
            self.three
                .follow(&self.world, dt_ms, false, self.phase != Phase::Running);
        }
        if live || !built {
            request_frame();
        }
        let l = self.layout();
        self.three.draw(f, &self.world, l.window.w, l.window.h)?;
        f.group(Role::Main, l.window, "", |f| {
            // What the picture is; what goes on in it is in the bar and
            // in the line at the bottom.
            f.sem.node(
                Role::Image,
                l.window,
                "Samarbetsspel för två i Vys 3D-lager: hundarna Kex, ljus med orange halsduk, och Lakrits, mörk med blå, går på bakbenen genom en hinderbana som ingen av dem klarar ensam.",
            )?;
            self.tags(f, &l)?;
            self.hud(f, &l)?;
            self.hint(f, &l)?;
            self.card(f, &l)
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let l = self.layout();
        let t = self.theme;
        match event {
            Event::Visibility { visible } => {
                // Hidden, the page gets no frames and the game waits;
                // shown again it draws its pause.
                self.pause();
                return visible;
            }
            Event::Budget { .. } => return false,
            Event::PointerDown { .. } => self.by_keys = false,
            _ => {}
        }
        let mut ui = Input::new(event);
        if let Event::Focus {
            gained, keyboard, ..
        } = event
        {
            self.by_keys = gained && keyboard;
            // Every button hears where the focus went, drawn or not.
            self.main.event(&mut ui, l.main, &t);
            self.quit.event(&mut ui, l.quit, &t);
            self.pause.event(&mut ui, l.pause, &t);
            self.prev.event(&mut ui, l.prev, &t);
            self.next.event(&mut ui, l.next, &t);
            return ui.redraw();
        }
        // The keys of the game come before the buttons: while it runs
        // Space and right Ctrl jump whatever has the focus.
        if let Some(Event::KeyDown { code, repeat, .. }) = ui.unhandled() {
            match (self.phase, code) {
                (Phase::Running, key::SPACE | KEY_RIGHT_CTRL) => {
                    if !repeat {
                        self.world.press_jump(usize::from(code == KEY_RIGHT_CTRL));
                    }
                    ui.take();
                }
                (Phase::Running, KEY_R) => {
                    if !repeat {
                        self.world.regroup();
                    }
                    ui.take();
                }
                #[cfg(feature = "peek")]
                (Phase::Running, 0x12 | 0x13) => {
                    self.world.peek(code == 0x12);
                    ui.take();
                }
                (Phase::Running, key::ESCAPE) => {
                    self.pause();
                    ui.take();
                    ui.set_redraw();
                }
                (Phase::Paused, key::ESCAPE) if !repeat => {
                    self.go();
                    ui.take();
                    ui.set_redraw();
                }
                (Phase::Paused, KEY_R) if !repeat => {
                    self.world.regroup();
                    self.go();
                    ui.take();
                    ui.set_redraw();
                }
                // At rest Enter does the card's main thing, and so does
                // Space before a run and in a pause, unless the keyboard
                // has put the focus on a button: then they are its.
                (Phase::Ready | Phase::Paused, key::SPACE | key::ENTER)
                | (Phase::Cleared, key::ENTER)
                    if !repeat && !self.by_keys =>
                {
                    self.go();
                    ui.take();
                    ui.set_redraw();
                }
                // At the kennel Space and right Ctrl are the jumps the
                // players may still be pressing: they do nothing.
                (Phase::Cleared, key::SPACE | KEY_RIGHT_CTRL) if !self.by_keys => ui.take(),
                // Before a run the arrows, and A and D, choose the
                // course.
                (Phase::Ready, key::LEFT | key::RIGHT | KEY_A | KEY_D) => {
                    let step = if code == key::LEFT || code == KEY_A {
                        -1
                    } else {
                        1
                    };
                    self.choose((i32::from(self.pick) + step).clamp(1, i32::from(COURSES)) as u8);
                    ui.take();
                    ui.set_redraw();
                }
                _ => {}
            }
        }
        if self.phase == Phase::Running {
            if self.pause.event(&mut ui, l.pause, &t) == Response::Activated {
                self.pause();
                ui.set_redraw();
            }
        } else {
            if self.main.event(&mut ui, l.main, &t) == Response::Activated {
                self.go();
                ui.set_redraw();
            }
            if self.phase == Phase::Paused
                && self.quit.event(&mut ui, l.quit, &t) == Response::Activated
            {
                self.choose(self.world.course.number);
                ui.set_redraw();
            }
            if self.phase == Phase::Ready {
                if self.prev.event(&mut ui, l.prev, &t) == Response::Activated {
                    self.choose(self.pick.saturating_sub(1));
                    ui.set_redraw();
                }
                if self.next.event(&mut ui, l.next, &t) == Response::Activated {
                    self.choose(self.pick + 1);
                    ui.set_redraw();
                }
            }
        }
        // Enter does the card's main thing wherever the focus is, and a
        // press anywhere on the first card that no button took starts.
        let go = match ui.unhandled() {
            Some(Event::KeyDown {
                code: key::ENTER,
                repeat: false,
                ..
            }) => self.phase != Phase::Running,
            Some(Event::PointerDown { button, .. }) => {
                button == button::PRIMARY && self.phase == Phase::Ready
            }
            _ => false,
        };
        if go {
            ui.take();
            self.go();
            ui.set_redraw();
        }
        ui.redraw()
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }

    fn suspend(&mut self) -> i32 {
        self.pause();
        0
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod bot;
#[cfg(test)]
mod tests;
