//! Vy example page `hopp3d` ("Hopp 3D"): Hopp drawn with Vy's 3D layer.
//!
//! The same game as `modules/hopp`, course for course and step for step
//! (`world.rs` and `course.rs` are Hopp's, unchanged, and `board.rs` but
//! for the key its list is kept under), but the
//! world is not drawn in paths: it is models the page works out itself and
//! uploads once, and each frame a `SCENE` and a `MESH` for each, which the
//! client draws with a depth buffer, four samples a pixel, light, the
//! sun's shadows and fog (SPEC appendix D.4–D.7, ABI 1.1). What it shows
//! beyond Hopp:
//!
//! - **Models made by the page.** The islands, the rock under them, the
//!   grass, the trees, the figure, the coins, the sea and the sky are
//!   `tools/koncept3d/modeller.py` in Rust (`models.rs`), from the same
//!   numbers and the same chances, so that the page draws the facit the
//!   owner has seen (`docs/3d-lager/facit`). They are built a few at a
//!   time (`three.rs`), the nearest to the figure first, and drawn as they
//!   come. The run may start once what is near the figure is built, after
//!   some hundred frames; the rest is built as it runs, within what each
//!   frame leaves, the farthest left out of the frame first, and once it
//!   is whole the frame grows to its whole share over some forty frames.
//!   What the game only sees far off, the trees and the rock of the
//!   islands far out, the sea and the clouds far ahead, is built plainer
//!   than the facit, so that more of its view fits a frame: all of it on
//!   the first course. Between the game and a photo of the first course
//!   only what is built at another detail is built again.
//! - **Poses, not new models.** What moves is drawn with a matrix: the
//!   platforms that move, the coins that turn, the figure's parts as Hopp
//!   moves them, the foes, the clouds in the wind, the sea and the sky
//!   round the eye. Only the flags' cloth is uploaded again as it waves.
//! - **A frame within its budget.** Every triangle costs 8 fuel
//!   (SPEC-D.4.5): what the eye cannot see is not drawn, and past what
//!   fits in [`three::DRAW_FUEL`] the farthest grass goes first, then the
//!   clouds, then the islands and trees off the way. The levels 1 to 5
//!   and the `BUDGET` event work as in Hopp.
//! - **Two photos.** Before a run, F shows the facit's frame of the first
//!   course and N its close view, without the bar: the conformance cases
//!   `hopp3d-*` are those, and `the_3d_layer_draws_the_facit` compares
//!   them with the facit.
#![cfg_attr(not(test), no_std)]
#[cfg(test)]
extern crate std;

extern crate alloc;

mod board;
mod course;
mod foes;
mod look;
mod models;
mod three;
mod view;
// Hopp's world, unchanged: what only Hopp's drawing used of it stays.
#[allow(dead_code)]
mod world;

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use board::{Board, Run};
use course::{Course, COURSES};
use three::{Eye, Photo, Three};
use vy_sdk::event::{button, key};
use vy_sdk::key_down;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Palette, Response, Theme};
use world::World;

const KEY_W: i32 = 0x1A;
const KEY_S: i32 = 0x16;
const KEY_D: i32 = 0x07;
/// The keys 1 to 5, in the row over the letters and on the number pad.
const KEY_1: i32 = 0x1E;
const KEY_F: i32 = 0x09;
const KEY_N: i32 = 0x11;
const KEY_PAD_1: i32 = 0x59;

const ID_MAIN: i32 = -10;
const ID_QUIT: i32 = -11;
const ID_PAUSE: i32 = -12;
const ID_LEVEL: i32 = -13;
const ID_PREV: i32 = -14;
const ID_NEXT: i32 = -15;

const CARD: Color = Color::rgba(0x10, 0x16, 0x30, 0xC4);
const BAR: Color = Color::rgba(0x10, 0x16, 0x30, 0x8C);
/// Behind the readout, which is read while the sea glitters under it:
/// nothing shows through (granskning 0021, U2).
const READOUT: Color = Color::rgb(0x10, 0x16, 0x30);
const PALETTE: Palette = Palette::DARK;

/// The levels of graphics: the page starts in the middle one.
const LEVELS: u8 = 5;
/// A frame's budget in fuel (SPEC-5.3.3): 8 ms.
const FRAME_FUEL: u32 = 8_000_000;
/// What a frame costs besides the world it draws or builds: the game, the
/// bar and the card, measured on courses 1, 16 and 19.
const FRAME_BASE: u64 = 690_000;
/// What a frame that builds may run in all, as the page reckons it:
/// building, what it draws of the world, and the rest of the frame. The
/// building is reckoned by what each kind ran, measured
/// (`three::fuel_share`); on courses 1, 8, 16, 19 and 24, started at once
/// and run, the dearest frame that built ran 6.7 million (84 %).
const BUILD_FRAME: u64 = 6_100_000;
/// A step of the build dearer than this gets a quiet frame in the run
/// (`three::Partial::Quiet`): what a frame of the run has left when it
/// also waves the cloth, about.
const QUIET_FROM: u64 = 1_800_000;
/// Frames of the run in a row with nothing built, after which a quiet
/// frame draws only what leaves the next step room, and what it keeps
/// over besides.
const STALL_FRAMES: u32 = 30;
const STALL_MARGIN: u64 = 200_000;
/// Looking at a model for whether it is seen, measured.
const LOOK_FUEL: u64 = 490;
/// The level of graphics the page starts on.
const LEVEL_FIRST: u8 = 5;
/// The eye: this far behind and above what the camera looks at, which is
/// a little above and ahead of the figure. 9 back and 4.8 up is the tilt
/// of 8 in 15 that `view` has.
const EYE_BACK: f32 = 9.0;
const EYE_UP: f32 = 4.8;
const LOOK_UP: f32 = 1.0;
const LOOK_AHEAD: f32 = 1.2;

/// What a course that is finished earns besides its coins and foes: for
/// the beacon, for every coin taken, and for each whole second under the
/// course's time.
const CLEAR_POINTS: u32 = 500;
const ALL_COINS_POINTS: u32 = 500;
const SECOND_POINTS: u32 = 10;
/// What of the card's height is not its lines: its heading over them,
/// or the edge alone where a window is too low for a heading, and its
/// buttons under them.
const CARD_HEAD: f32 = 66.0;
const CARD_BARE: f32 = 16.0;
const CARD_FOOT: f32 = 70.0;
/// The names of the looks six courses share.
const LANDS: [&str; 4] = ["Ängarna", "Kvällen", "Natten", "Frosten"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Before a run: the course is chosen.
    Ready,
    Running,
    Paused,
    /// At the beacon of a course that is not the last.
    Cleared,
    /// The run is over: the last heart is gone, the player ended it, or
    /// the last course is finished.
    Over,
}

/// What finishing a course earned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Bonus {
    clear: u32,
    coins: u32,
    time: u32,
}

impl Bonus {
    fn sum(self) -> u32 {
        self.clear + self.coins + self.time
    }
}

struct Styles {
    title: StyleId,
    big: StyleId,
    read: StyleId,
    hint: StyleId,
}

struct Layout {
    window: Rect,
    /// The bar with the count, the time and the buttons.
    bar: Rect,
    pause: Rect,
    level: Rect,
    /// The card in the middle when the game is at rest, how many of
    /// its first lines a low window leaves out, and how far down in it
    /// the lines begin: under the heading, or at the edge without one.
    card: Rect,
    skip: usize,
    head: f32,
    main: Rect,
    quit: Rect,
    prev: Rect,
    next: Rect,
    narrow: bool,
}

/// What the frames have taken of late and what the last one sent.
struct Meter {
    /// The `dt_ms` of the last frames that were played, at most 32.
    dts: [u8; 32],
    count: u8,
    at: u8,
    /// Drawing ops and bytes of display list of the world in the last
    /// frame, before the bar and the card, and about what the frame cost
    /// in fuel: 8 a triangle (SPEC-D.4.5) and 8 a byte of the list.
    ops: u32,
    bytes: u32,
    cost: u32,
    /// The triangles drawn.
    triangles: u32,
}

impl Meter {
    const NEW: Self = Self {
        dts: [0; 32],
        count: 0,
        at: 0,
        ops: 0,
        bytes: 0,
        cost: 0,
        triangles: 0,
    };

    fn tick(&mut self, dt_ms: i32) {
        self.dts[usize::from(self.at)] = dt_ms.clamp(0, 255) as u8;
        self.at = (self.at + 1) % 32;
        self.count = (self.count + 1).min(32);
    }

    /// Frames a second and tenths of a millisecond a frame, over the
    /// frames it remembers; nothing before the first.
    fn pace(&self) -> Option<(u32, u32)> {
        let sum: u32 = self.dts.iter().map(|&d| u32::from(d)).sum();
        let n = u32::from(self.count);
        (sum > 0).then(|| ((1000 * n + sum / 2) / sum, (sum * 10 + n / 2) / n))
    }
}

struct Page {
    window: Window,
    theme: Theme,
    s: Styles,
    world: World,
    phase: Phase,
    /// The course chosen on the first card.
    pick: u8,
    /// What the run earned on the courses before this one, and on this
    /// one once it is finished or the run is over.
    banked: u32,
    /// What finishing the last course earned.
    bonus: Bonus,
    /// The place the run took on the list when it was over.
    place: Option<usize>,
    /// The run went all the way: it began on the first course and the
    /// last is finished.
    through: bool,
    /// The course the run began on.
    began: u8,
    /// Where on the list the run that is on stands, once it is there: a
    /// run is entered at every beacon and when the page is put away, and
    /// takes its own place again as it earns more.
    entry: Option<usize>,
    /// The keyboard has put the focus on one of the buttons: Space and
    /// Enter are that button's. A button that was clicked has the focus
    /// too, but the keys then do what the card says they do.
    by_keys: bool,
    board: Board,
    /// The last frame asked for the next: `dt_ms` is time to play.
    animating: bool,
    /// How much is drawn, 1 to [`LEVELS`].
    q: u8,
    /// The world in the 3D layer.
    three: Three,
    /// One of the facit's photos is shown instead of the game.
    photo: Option<Photo>,
    meter: Meter,
    main: Button,
    quit: Button,
    pause: Button,
    level: Button,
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

/// Points, in threes: `12 400`.
fn points(n: u32) -> String {
    let digits = number(n);
    let mut s = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            s.push(' ');
        }
        s.push(d);
    }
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
        let narrow = w < 560.0;
        let bar = Rect::new(12.0, 12.0, w - 24.0, 40.0);
        let pause = Rect::new(bar.x + bar.w - 92.0, bar.y + 4.0, 88.0, 32.0);
        let level = Rect::new(pause.x - 102.0, pause.y, 96.0, 32.0);
        let card_w = (w - 32.0).min(500.0);
        // Room for the card's lines as the host breaks them in the
        // card's width.
        let heights: Vec<f32> = self.card_text().map_or(Vec::new(), |(_, lines, _)| {
            lines
                .iter()
                .map(|line| {
                    let high = text_measure(self.s.hint, card_w - 40.0, line).map_or(24.0, |m| m.h);
                    high + 4.0
                })
                .collect()
        });
        // Under the bar, so the figure in the middle of the window is
        // seen, and within the window: where it is too low for all the
        // lines the first are left out, for the last say the most, and
        // where it is too low for the heading over one line, that too.
        let top = bar.y + bar.h + 16.0;
        let fits = |head: f32, rows: f32| top + head + rows + CARD_FOOT <= h - 8.0;
        let mut rows: f32 = heights.iter().sum();
        let mut skip = 0;
        while skip + 1 < heights.len() && !fits(CARD_HEAD, rows) {
            rows -= heights[skip];
            skip += 1;
        }
        let head = if fits(CARD_HEAD, rows) {
            CARD_HEAD
        } else {
            CARD_BARE
        };
        let card = Rect::new((w - card_w) / 2.0, top, card_w, head + rows + CARD_FOOT);
        let row = card.y + card.h - 56.0;
        let none = Rect::new(0.0, 0.0, 0.0, 0.0);
        let mid = card.x + card.w / 2.0;
        let (main, quit, prev, next) = match self.phase {
            // The course before, the start, the course after.
            Phase::Ready => {
                let side = ((card_w - 64.0) * 0.26).min(110.0);
                let main_w = ((card_w - 64.0) * 0.4).min(170.0);
                (
                    Rect::new(mid - main_w / 2.0, row, main_w, 36.0),
                    none,
                    Rect::new(mid - main_w / 2.0 - 12.0 - side, row, side, 36.0),
                    Rect::new(mid + main_w / 2.0 + 12.0, row, side, 36.0),
                )
            }
            Phase::Paused => {
                let button_w = ((card_w - 60.0) / 2.0).min(170.0);
                (
                    Rect::new(mid - button_w - 6.0, row, button_w, 36.0),
                    Rect::new(mid + 6.0, row, button_w, 36.0),
                    none,
                    none,
                )
            }
            _ => {
                let button_w = ((card_w - 60.0) / 2.0).min(170.0);
                (
                    Rect::new(mid - button_w / 2.0, row, button_w, 36.0),
                    none,
                    none,
                    none,
                )
            }
        };
        Layout {
            window: Rect::new(0.0, 0.0, w, h),
            bar,
            pause,
            level,
            card,
            skip,
            head,
            main,
            quit,
            prev,
            next,
            narrow,
        }
    }

    /// The game's eye over what the camera follows.
    fn eye(&self) -> Eye {
        Eye::hopp(self.world.cam, self.window.width, self.window.height)
    }

    /// The keys held, as the world wants them.
    fn held() -> world::Input {
        let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
        world::Input {
            x: axis(
                key_down(key::RIGHT) || key_down(KEY_D),
                key_down(key::LEFT) || key_down(key::A),
            ),
            z: axis(
                key_down(key::UP) || key_down(KEY_W),
                key_down(key::DOWN) || key_down(KEY_S),
            ),
            hold: key_down(key::SPACE),
        }
    }

    /// A fresh world on course `number`, with `hearts` to lose.
    fn enter(&mut self, number: u8, hearts: u8) {
        self.world = World::new(Rc::new(Course::build(number)));
        self.world.hearts = hearts;
    }

    /// Choose the course a run starts on: it is shown behind the card.
    fn choose(&mut self, pick: u8) {
        self.photo = None;
        self.pick = pick.clamp(1, COURSES);
        self.enter(self.pick, world::HEARTS);
    }

    /// What the run has earned so far.
    fn score(&self) -> u32 {
        let live = matches!(self.phase, Phase::Running | Phase::Paused);
        self.banked + if live { self.world.points() } else { 0 }
    }

    /// The main thing of the card: start the run, go on after a pause,
    /// go to the next course, or back to choose a course.
    fn go(&mut self) {
        self.photo = None;
        match self.phase {
            Phase::Ready => {
                self.began = self.world.course.number;
                self.phase = Phase::Running;
            }
            Phase::Paused => self.phase = Phase::Running,
            Phase::Running => {}
            Phase::Cleared => {
                let hearts = self.world.hearts;
                self.enter(self.world.course.number + 1, hearts);
                self.phase = Phase::Running;
            }
            Phase::Over => {
                self.banked = 0;
                self.place = None;
                self.through = false;
                self.entry = None;
                self.phase = Phase::Ready;
                self.choose(self.pick);
            }
        }
    }

    /// The beacon is reached: what the course earned is the run's, and
    /// the next course waits, or the run is over when this was the last.
    fn cleared(&mut self) {
        let (w, c) = (&self.world, &self.world.course);
        self.bonus = Bonus {
            clear: CLEAR_POINTS,
            coins: if w.coins() == c.coins.len() as u32 {
                ALL_COINS_POINTS
            } else {
                0
            },
            time: SECOND_POINTS * ((c.par_ms - w.clock_ms).max(0) / 1000) as u32,
        };
        self.banked += w.points() + self.bonus.sum();
        self.board.cleared |= 1 << (c.number - 1);
        if c.number == COURSES {
            self.through = self.began == 1;
            self.over();
        } else {
            self.phase = Phase::Cleared;
            self.animating = false;
            self.record(self.banked);
        }
    }

    /// The run ends where it is, by the last heart or by the player:
    /// what this course earned so far counts.
    fn end(&mut self) {
        self.banked += self.world.points();
        self.over();
    }

    /// The run is over: it takes its place on the list.
    fn over(&mut self) {
        self.record(self.banked);
        self.place = self.entry;
        self.phase = Phase::Over;
        self.animating = false;
    }

    /// Put the run on the list with what it has earned so far, in place
    /// of what the list had of it, and keep the list where it can be
    /// kept. So a run that is never ended (the tab is closed at a
    /// beacon, the page is put away) is on the list as far as it came.
    fn record(&mut self, score: u32) {
        if let Some(place) = self.entry.take() {
            self.board.remove(place);
        }
        self.entry = self.board.enter(Run {
            score,
            course: self.world.course.number,
        });
        if self.board.stored {
            self.board.save();
        }
    }

    fn pause(&mut self) -> bool {
        let was = self.phase == Phase::Running;
        if was {
            self.phase = Phase::Paused;
            self.animating = false;
            self.world.forget_jump();
        }
        was
    }

    /// The level of graphics, kept within what there is.
    fn set_level(&mut self, q: u8) {
        self.q = q.clamp(1, LEVELS);
    }

    /// The world in the 3D layer, first in the list. While the game's
    /// course is being built, what is built of it so far, the nearest
    /// first, within [`three::PREVIEW_FUEL`], and what is left of the
    /// frame's share builds more; a photo's is the haze of its look until
    /// it is whole. A frame more is asked for while it builds. The bytes
    /// of display list it took and about what it cost.
    fn scene(&mut self, f: &mut Frame) -> Result<(u32, u32), VyError> {
        let game = self.eye();
        let building = !self.three.ready() || self.three.course() != self.world.course.number;
        if building && self.photo.is_none() && self.three.course() == self.world.course.number {
            // Before the run, what is built so far within a small share;
            // in the run, the world within a smaller share than when it is
            // whole, so that each step of what is left fits what remains.
            let running = self.phase == Phase::Running && self.three.playable();
            // A dear step next: a quiet frame, with no cloth waved and no
            // cloud built, leaves it room. Should nothing have fitted for
            // a while, a quiet frame draws so little that it does.
            let next = self.three.next_cost(&self.world.course);
            let stuck = self.three.stalled >= STALL_FRAMES;
            let room = BUILD_FRAME
                .saturating_sub(FRAME_BASE + LOOK_FUEL * self.three.count() as u64 + next)
                .saturating_sub(STALL_MARGIN);
            let partial = match (running, next > QUIET_FROM, stuck) {
                (false, ..) => three::Partial::Card(three::PREVIEW_FUEL),
                (true, _, true) => three::Partial::Quiet(three::RUN_BUILD_FUEL.min(room)),
                (true, false, false) => three::Partial::Run(three::RUN_BUILD_FUEL),
                (true, true, false) => three::Partial::Quiet(three::RUN_BUILD_FUEL),
            };
            let meshes = self.three.draw(
                f,
                &self.world,
                &game,
                self.window.width,
                self.window.height,
                self.q,
                Some(partial),
            )?;
            if meshes == 0 {
                // Nothing of it in view yet: the haze of its look.
                self.haze(f)?;
            }
            let drawn = 8 * u64::from(self.three.drawn)
                + three::MESH_FUEL * meshes as u64
                + LOOK_FUEL * self.three.count() as u64
                + self.three.extra;
            // What the frame may still run. In the run nothing goes past
            // it.
            let left = BUILD_FRAME.saturating_sub(FRAME_BASE + drawn);
            self.three
                .build(&self.world, game.at, self.photo, left, running)?;
            request_frame();
            self.meter.triangles = self.three.drawn;
            let cost = drawn + self.three.spent + FRAME_BASE;
            let bytes = if meshes > 0 { 173 + meshes * 72 } else { 26 };
            return Ok((bytes as u32, cost.min(u64::from(u32::MAX)) as u32));
        }
        let built = self.three.build(
            &self.world,
            game.at,
            self.photo,
            BUILD_FRAME - FRAME_BASE,
            false,
        )?;
        if built {
            request_frame();
        }
        // A frame that built draws no world, so that it stays within its
        // budget; the next one draws it.
        if built || !self.three.ready() {
            self.haze(f)?;
            self.meter.triangles = 0;
            let cost = self.three.spent + FRAME_BASE;
            return Ok((26, cost.min(u64::from(u32::MAX)) as u32));
        }
        let eye = match self.photo {
            Some(Photo::Near) => Eye::near(&game),
            _ => game,
        };
        let meshes = self.three.draw(
            f,
            &self.world,
            &eye,
            self.window.width,
            self.window.height,
            self.q,
            None,
        )?;
        let triangles = self.three.drawn;
        self.meter.triangles = triangles;
        if !self.three.settled() {
            // Just whole: the world grows to its share over some frames.
            request_frame();
        }
        // A SCENE is 173 bytes and a MESH 72 (SPEC-D.6.1, SPEC-D.6.2).
        let bytes = (173 + meshes * 72) as u32;
        // What the frame cost, about: what is drawn, the look at every
        // model for what is seen, a cloth waved or a cloud built, and the
        // rest of the frame (measured).
        let cost = 8 * u64::from(triangles)
            + three::MESH_FUEL * meshes as u64
            + LOOK_FUEL * self.three.count() as u64
            + self.three.extra
            + FRAME_BASE;
        Ok((bytes, cost.min(u64::from(u32::MAX)) as u32))
    }

    /// The haze of the course's look over the window, where no world is
    /// drawn yet.
    fn haze(&self, f: &mut Frame) -> Result<(), VyError> {
        let look = &look::LOOKS[usize::from(self.world.course.look) % look::LOOKS.len()];
        let (r, g, b) = look.haze;
        f.rect(
            Rect::new(0.0, 0.0, self.window.width, self.window.height),
            0.0,
            Color::rgb(r, g, b),
        )
    }

    /// One of the facit's photos (`docs/3d-lager/facit`): the first course
    /// as the facit has it, 37 frames of 16 ms after the start with no key
    /// held (`tools/koncept3d/dump.rs`).
    fn photo(&mut self, photo: Photo) {
        let mut world = World::new(Rc::new(Course::first()));
        for _ in 0..37 {
            world.advance(
                16,
                world::Input {
                    x: 0.0,
                    z: 0.0,
                    hold: false,
                },
            );
        }
        self.world = world;
        self.photo = Some(photo);
    }

    /// What the game says about itself in words.
    fn status(&self) -> String {
        let w = &self.world;
        cat(&[
            "Bana ",
            &number(u32::from(w.course.number)),
            " · Liv ",
            &number(u32::from(w.hearts)),
            " · Poäng ",
            &points(self.score()),
            " · Mynt ",
            &number(w.coins()),
            " av ",
            &number(w.course.coins.len() as u32),
            " · Tid ",
            &clock(w.clock_ms),
        ])
    }

    fn hud(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        f.rect(l.bar, 10.0, BAR)?;
        // The name, where the bar is wide enough for it.
        let mut x = l.bar.x + 14.0;
        if l.window.w >= 480.0 {
            let title = f.text(x, l.bar.y + 8.0, 0.0, self.s.title, "Hopp 3D")?;
            let at = Rect::new(x, l.bar.y + 8.0, title.w, title.h);
            f.sem.node(Role::Heading, at, "Hopp 3D")?;
            x += title.w + 16.0;
        } else {
            f.sem.node(
                Role::Heading,
                Rect::new(x, l.bar.y + 8.0, 0.0, 0.0),
                "Hopp 3D",
            )?;
        }
        // The count, as much of it as there is room for before the
        // button: all of it, the course with the hearts and the points,
        // the hearts and the points, or the points. The node says all of
        // it either way.
        let status = self.status();
        let w = &self.world;
        let hearts = cat(&[&number(u32::from(w.hearts)), " liv · "]);
        let score = points(self.score());
        let forms = [
            status.clone(),
            cat(&[
                "B",
                &number(u32::from(w.course.number)),
                " · ",
                &hearts,
                &score,
            ]),
            cat(&[&hearts, &score]),
        ];
        let room = l.level.x - 10.0 - x;
        let mut shown = &score;
        for form in &forms {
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
        let label = cat(&["Grafik ", &number(u32::from(self.q))]);
        self.level.draw(f, l.level, &self.theme, &label)?;
        if self.phase == Phase::Running {
            self.pause.draw(f, l.pause, &self.theme, "Paus")?;
        }
        // The line at the bottom is drawn unless the window is so low
        // that the card reaches down to where it is; the tree has it
        // either way.
        let free = self.phase == Phase::Running || l.card.y + l.card.h <= l.window.h - 48.0;
        self.readout(f, l, free)
    }

    /// The line at the bottom: the level, how many frames a second the
    /// page gets and what they take, how much the world sent in this
    /// frame, and about how much of what a frame may cost that took
    /// (SPEC-5.3.3; the page cannot see its fuel, so it reckons). A
    /// narrow window shows the short of it; the node says all of it
    /// either way.
    fn readout(&self, f: &mut Frame, l: &Layout, drawn: bool) -> Result<(), VyError> {
        let mut long = cat(&[
            "Grafik ",
            &number(u32::from(self.q)),
            " av ",
            &number(u32::from(LEVELS)),
        ]);
        let mut short = long.clone();
        if let Some((fps, tenths)) = self.meter.pace() {
            let fps = number(fps);
            short.push_str(&cat(&[" · ", &fps, " b/s"]));
            long.push_str(&cat(&[" · ", &fps, " bilder/s · "]));
            vy_sdk::num::push_decimal(&mut long, i64::from(tenths), 1, ',');
            long.push_str(" ms");
        }
        let triangles = number(self.meter.triangles.div_ceil(1000));
        short.push_str(&cat(&[" · ", &triangles, "k tri"]));
        let kb = number(self.meter.bytes.div_ceil(1000));
        // What the world cost, as the page reckons it, of what a frame may.
        let share = number((self.meter.cost * 100 + FRAME_FUEL / 2) / FRAME_FUEL);
        let built = if self.three.ready() {
            String::new()
        } else {
            cat(&[
                " · bygger ",
                &number((self.three.progress() * 100.0) as u32),
                " %",
            ])
        };
        long.push_str(&cat(&[
            " · ",
            &triangles,
            " tusen trianglar · ",
            &kb,
            " kB · budget ≈ ",
            &share,
            " %",
            &built,
        ]));
        let shown = if l.narrow { &short } else { &long };
        let size = text_measure(self.s.read, 0.0, shown)?;
        let pill = Rect::new(12.0, l.window.h - 44.0, size.w + 28.0, 32.0);
        let at = Rect::new(pill.x + 14.0, pill.y + 7.0, size.w, size.h);
        if drawn {
            f.rect(pill, 10.0, READOUT)?;
            f.text(at.x, at.y, 0.0, self.s.read, shown)?;
        }
        f.sem.node(Role::Text, at, &long)?;
        Ok(())
    }

    /// The best runs in a line, the best first.
    fn list(&self) -> String {
        let runs = self.board.runs();
        let mut s = String::from(if runs.is_empty() {
            "Topplistan är tom."
        } else {
            "Topplista: "
        });
        for (n, run) in runs.iter().enumerate() {
            if n > 0 {
                s.push_str(" · ");
            }
            s.push_str(&cat(&[
                &points(run.score),
                " (bana ",
                &number(u32::from(run.course)),
                ")",
            ]));
        }
        if !self.board.stored {
            s.push_str(" Listan sparas inte här.");
        }
        s
    }

    /// What the card says when the game is at rest: its heading, its
    /// lines and what its main button does. Nothing while the game runs.
    fn card_text(&self) -> Option<(String, Vec<String>, &'static str)> {
        let w = &self.world;
        let course = number(u32::from(w.course.number));
        let mut lines: Vec<String> = Vec::new();
        let (heading, main): (String, &str) = match self.phase {
            Phase::Running => return None,
            Phase::Ready => {
                lines.push(String::from("Spring med piltangenterna eller WASD."));
                lines.push(String::from(
                    "Hoppa med mellanslag; håll in för ett högre hopp.",
                ));
                lines.push(String::from(
                    "Hoppa på dem du möter, men inte på dem med taggar.",
                ));
                lines.push(String::from(
                    "Grafik: tangenterna 1 till 5, mer att rita för varje steg.",
                ));
                // The list, and last the course: a window too low for
                // all the lines keeps the last, and a course is chosen
                // by what that line says.
                lines.push(self.list());
                lines.push(String::from("Vänster och höger väljer bana."));
                let done = self.board.cleared >> (w.course.number - 1) & 1 == 1;
                lines.push(cat(&[
                    "Bana ",
                    &course,
                    " av ",
                    &number(u32::from(COURSES)),
                    ", ",
                    LANDS[usize::from(w.course.look) % LANDS.len()],
                    if done { ", klarad." } else { "." },
                ]));
                (String::from("Hopp"), "Börja")
            }
            Phase::Paused => {
                lines.push(self.status());
                lines.push(String::from("Avsluta räknar poängen och går till start."));
                lines.push(String::from("Esc eller Enter fortsätter."));
                (String::from("Paus"), "Fortsätt")
            }
            Phase::Cleared => {
                lines.push(cat(&[
                    "Mynt ",
                    &number(w.coins()),
                    " av ",
                    &number(w.course.coins.len() as u32),
                    " · Tid ",
                    &clock(w.clock_ms),
                    " · Liv ",
                    &number(u32::from(w.hearts)),
                ]));
                lines.push(cat(&[
                    "Klarad bana ",
                    &points(self.bonus.clear),
                    " · alla mynt ",
                    &points(self.bonus.coins),
                    " · tid ",
                    &points(self.bonus.time),
                ]));
                // The points last: a window too low for all the lines
                // keeps the last.
                lines.push(String::from("Enter går vidare."));
                lines.push(cat(&["Poäng ", &points(self.banked), "."]));
                (cat(&["Bana ", &course, " klar"]), "Nästa bana")
            }
            Phase::Over => {
                // All the way, the rest of the way from a later course,
                // or as far as it came.
                let last = self.world.won && w.course.number == COURSES;
                let came = if self.through {
                    cat(&[" · alla ", &course, " banor klarade."])
                } else if last && self.began == w.course.number {
                    cat(&[" · bana ", &course, " klarad."])
                } else if last {
                    cat(&[
                        " · bana ",
                        &number(u32::from(self.began)),
                        " till ",
                        &course,
                        " klarade.",
                    ])
                } else {
                    cat(&[" · slutade på bana ", &course, "."])
                };
                lines.push(match self.place {
                    Some(place) => cat(&["Plats ", &number(place as u32 + 1), " på topplistan."]),
                    None => String::from("Inte på topplistan den här gången."),
                });
                lines.push(self.list());
                lines.push(String::from("Enter går till start."));
                lines.push(cat(&["Poäng ", &points(self.banked), &came]));
                (
                    String::from(if self.through {
                        "Hela vägen!"
                    } else if last {
                        "Framme!"
                    } else {
                        "Slut"
                    }),
                    "Till start",
                )
            }
        };
        Some((heading, lines, main))
    }

    /// The card over the scene when the game is at rest.
    fn card(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        let Some((heading, lines, main)) = self.card_text() else {
            return Ok(());
        };
        let c = l.card;
        f.rect(c, 14.0, CARD)?;
        // The tree has the whole card, also what a low window has no
        // room to draw (SPEC-10.1.1): the heading and the first lines
        // are then nodes where they would have begun.
        let mut y = c.y + l.head;
        if l.head >= CARD_HEAD {
            let line = Rect::new(c.x, c.y + 18.0, c.w, 36.0);
            f.text_centred(line, self.s.big, &heading)?;
            f.sem.node(Role::Heading, line, &heading)?;
        } else {
            f.sem
                .node(Role::Heading, Rect::new(c.x, c.y, c.w, 0.0), &heading)?;
        }
        for (n, text) in lines.iter().enumerate() {
            if n < l.skip {
                f.sem
                    .node(Role::Text, Rect::new(c.x + 20.0, y, c.w - 40.0, 0.0), text)?;
                continue;
            }
            let size = f.text(c.x + 20.0, y, c.w - 40.0, self.s.hint, text)?;
            f.sem.node(
                Role::Text,
                Rect::new(c.x + 20.0, y, c.w - 40.0, size.h),
                text,
            )?;
            y += size.h + 4.0;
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
        Ok(Self {
            window,
            theme,
            s: Styles {
                title: text_style(Font::Sans, 17.0, 700, Color::rgb(0xFF, 0xFF, 0xFF))?,
                big: text_style(Font::Sans, 26.0, 700, Color::rgb(0xFF, 0xFF, 0xFF))?,
                read: text_style(Font::Sans, 14.0, 500, Color::rgb(0xEA, 0xEE, 0xFF))?,
                hint: text_style(Font::Sans, 14.0, 400, Color::rgb(0xD5, 0xDB, 0xF5))?,
            },
            world: World::new(Rc::new(Course::build(1))),
            phase: Phase::Ready,
            pick: 1,
            banked: 0,
            bonus: Bonus::default(),
            place: None,
            through: false,
            began: 1,
            entry: None,
            by_keys: false,
            board: Board::load(),
            animating: false,
            q: LEVEL_FIRST,
            three: Three::new(),
            photo: None,
            meter: Meter::NEW,
            main: Button::new(ID_MAIN),
            quit: Button::secondary(ID_QUIT),
            pause: Button::secondary(ID_PAUSE),
            level: Button::secondary(ID_LEVEL),
            prev: Button::secondary(ID_PREV),
            next: Button::secondary(ID_NEXT),
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        // `dt_ms` is time to play only when the last frame asked for this
        // one; after a rest it is the time the page stood still.
        // The world waits until what is near the figure is built.
        let running = self.phase == Phase::Running && self.three.playable();
        let ran = core::mem::replace(&mut self.animating, running);
        if running {
            if ran {
                self.world.advance(dt_ms, Self::held());
                self.meter.tick(dt_ms);
            }
            if self.world.won {
                self.cleared();
            } else if self.world.lost {
                self.end();
            } else {
                request_frame();
            }
        }
        let l = self.layout();
        (self.meter.bytes, self.meter.cost) = self.scene(f)?;
        self.meter.ops = f.ops();
        if let Some(photo) = self.photo {
            // A photo is the world alone, as the facit is.
            let text = match photo {
                Photo::Hopp => {
                    "Fotoläge: den första banan i Vys 3D-lager från Hopps vy, som facit visar den. Esc går tillbaka."
                }
                Photo::Near => {
                    "Fotoläge: roboten nära, i gräset vid flaggan på den första banan i Vys 3D-lager, som facit visar den. Esc går tillbaka."
                }
            };
            return f.group(Role::Main, l.window, "", |f| {
                f.sem.node(Role::Image, l.window, text)?;
                Ok(())
            });
        }
        f.group(Role::Main, l.window, "", |f| {
            let seen = cat(&[
                "Plattformsspel i Vys 3D-lager: en liten robot på öar i himlen, över ett hav, och de som går där. ",
                &self.status(),
            ]);
            f.sem.node(Role::Image, l.window, &seen)?;
            self.hud(f, &l)?;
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
            Event::Budget { .. } => {
                // A frame cost more than a frame may: one level less, so
                // the next ones cost about half.
                self.set_level(self.q.saturating_sub(1));
                return false;
            }
            _ => {}
        }
        // A photo is a still of the first course, drawn whole: only Esc,
        // which goes back, and F and N, which change it, do anything. A
        // course or a run under it would draw a world with nothing left
        // out, which no frame's budget holds (granskning 0036:1).
        if let Some(shown) = self.photo {
            if let Event::KeyDown {
                code,
                repeat: false,
                ..
            } = event
            {
                match code {
                    key::ESCAPE => {
                        self.choose(self.pick);
                        return true;
                    }
                    KEY_F | KEY_N => {
                        let photo = if code == KEY_F {
                            Photo::Hopp
                        } else {
                            Photo::Near
                        };
                        if photo != shown {
                            self.photo(photo);
                        }
                        return true;
                    }
                    _ => {}
                }
            }
            return false;
        }
        // A press with the pointer is not the keyboard's doing, whatever
        // has the focus: a button that already had it gets no FOCUS for
        // the click (granskning 0022, U1).
        if let Event::PointerDown { .. } = event {
            self.by_keys = false;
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
            self.level.event(&mut ui, l.level, &t);
            self.prev.event(&mut ui, l.prev, &t);
            self.next.event(&mut ui, l.next, &t);
            return ui.redraw();
        }
        // The keys of the game come before the buttons: while it runs
        // Space jumps whatever has the focus, and the level is chosen
        // with 1 to 5 at any time.
        if let Some(Event::KeyDown { code, repeat, .. }) = ui.unhandled() {
            let digit = [KEY_1, KEY_PAD_1]
                .into_iter()
                .find(|first| (*first..*first + i32::from(LEVELS)).contains(&code))
                .map(|first| (code - first + 1) as u8);
            match (self.phase, code) {
                _ if digit.is_some() => {
                    if let (Some(q), false) = (digit, repeat) {
                        self.set_level(q);
                    }
                    ui.take();
                    ui.set_redraw();
                }
                (Phase::Running, key::SPACE) => {
                    if !repeat {
                        self.world.press_jump();
                    }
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
                // At rest Enter does the card's main thing, and so does
                // Space before a run and in a pause, whichever button
                // was clicked last: only a button the keyboard has put
                // the focus on takes them for itself (granskning 0022:1).
                (Phase::Ready | Phase::Paused, key::SPACE | key::ENTER)
                | (Phase::Cleared | Phase::Over, key::ENTER)
                    if !repeat && !self.by_keys =>
                {
                    self.go();
                    ui.take();
                    ui.set_redraw();
                }
                // At a beacon and when the run is over Space is the jump
                // the player may still be pressing: it does nothing, and
                // not what the button clicked last would do with it
                // (granskning 0022, U1).
                (Phase::Cleared | Phase::Over, key::SPACE) if !self.by_keys => {
                    ui.take();
                }
                // Before a run F and N show the facit's photos (Esc goes
                // back from them, above).
                (Phase::Ready, KEY_F | KEY_N) if !repeat => {
                    self.photo(if code == KEY_F {
                        Photo::Hopp
                    } else {
                        Photo::Near
                    });
                    ui.take();
                    ui.set_redraw();
                }
                // Before a run the arrows choose the course.
                (Phase::Ready, key::LEFT | key::RIGHT) => {
                    let step = if code == key::LEFT { -1 } else { 1 };
                    self.choose((i32::from(self.pick) + step).clamp(1, i32::from(COURSES)) as u8);
                    ui.take();
                    ui.set_redraw();
                }
                _ => {}
            }
        }
        // The button goes round the levels: after the last, the first.
        if self.level.event(&mut ui, l.level, &t) == Response::Activated {
            self.set_level(self.q % LEVELS + 1);
            ui.set_redraw();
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
                self.end();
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
        // At rest Enter does the card's main thing wherever the focus
        // is; so does Space before a run and in a pause, and a press
        // anywhere on the first card that no button took.
        let go = match ui.unhandled() {
            Some(Event::KeyDown {
                code: key::ENTER,
                repeat: false,
                ..
            }) => self.phase != Phase::Running,
            Some(Event::KeyDown {
                code: key::SPACE,
                repeat: false,
                ..
            }) => matches!(self.phase, Phase::Ready | Phase::Paused),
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
        // Put away in the middle of a run, the page may not come back:
        // the run is on the list as far as it has come.
        if matches!(self.phase, Phase::Paused | Phase::Cleared) {
            self.record(self.score());
        }
        0
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod facit;
#[cfg(test)]
mod tests;
