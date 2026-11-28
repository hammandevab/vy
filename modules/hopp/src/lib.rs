//! Vy example page `hopp` ("Hopp"): a small platform game in 3D.
//!
//! A little robot runs and jumps over islands in the sky, rides platforms
//! that move, is thrown up by a spring, takes coins and reaches a beacon.
//! What it shows beyond the other pages:
//!
//! - **A game loop on `dt_ms`.** While the game runs every frame asks for
//!   the next (SPEC-5.2.2); the world moves in fixed steps of 4 ms however
//!   long the frames are (`world.rs`), so the same keys in the same
//!   frames give the same run and the same display lists (SPEC-2.1.5). At rest
//!   (before the start, paused, at the beacon) the page asks for nothing
//!   (SPEC-6.2.2).
//! - **Held keys and pressed keys.** The arrows or WASD are polled with
//!   `key_down` each frame; the jump is the `KEY_DOWN` event, remembered
//!   for a moment so a press just before landing still jumps, and how
//!   long the key is held decides how high (SPEC-5.2.6).
//! - **A 3D world without a 3D API.** Solids are projected from a camera
//!   that follows the figure, clipped at the near plane and drawn as
//!   filled `PATH`s, the faces turned away left out (`gfx.rs`,
//!   SPEC-C.1.2). There is no depth buffer: whole things are put in an
//!   order where the hidden come first (`view.rs`). That is exact for
//!   boxes along the axes that do not reach into each other and do not
//!   hide each other in a ring, which is the islands. What is drawn with
//!   less care: a thing whose box the figure's box reaches into (a coin,
//!   a tree it runs through, a flag) comes before or after the figure as
//!   their numbers fall; the figure's own parts go by the depth of their
//!   middles, the head last; and the specks in the air come after
//!   everything.
//! - **A picture that can be made dearer and cheaper.** Five levels of
//!   graphics, chosen with the keys 1 to 5 or the button in the bar: from
//!   bare islands over a plain sea (1) to squares of lawn, flowers, grass
//!   that sways and parts around the figure's feet, trees, clouds,
//!   glitter on the water, dust and sparks (5). What the page sends
//!   about doubles with each level up to the third and grows by half
//!   for the fourth and the fifth: 7, 16, 32, 49 and 71 kB of display
//!   list before the start in a window of 1280 by 800, for a tenth to
//!   two thirds of what a frame may cost. So the same game measures what
//!   a client does with more to draw; a line at the bottom says how many
//!   frames a second the page gets, what they take, how much it sends
//!   and about how much of the frame's budget that is. A `BUDGET` event
//!   takes the level down one step. No window makes a frame cost more
//!   than a frame may: how much of a thing is drawn goes by a window 800
//!   high, the sea's glitter and the clouds have a share of their own,
//!   and a frame that still would cost too much is finished plainly
//!   (`gfx.rs`, SPEC-5.3.3).
//!
//! Hidden (`VISIBILITY`, `vy_suspend`) the game pauses. The page asks for
//! no capability and saves nothing.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod actors;
mod course;
mod fx;
mod gfx;
mod scene;
mod view;
mod world;

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use course::{Course, Kind};
use fx::Fx;
use gfx::Pen;
use scene::Stage;
use view::{Aabb, Camera, Span, FAR, NEAR, V3};
use vy_sdk::event::{button, key};
use vy_sdk::key_down;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Palette, Response, Theme};
use world::{World, JUMP};

const KEY_W: i32 = 0x1A;
const KEY_S: i32 = 0x16;
const KEY_D: i32 = 0x07;
/// The keys 1 to 5, in the row over the letters and on the number pad.
const KEY_1: i32 = 0x1E;
const KEY_PAD_1: i32 = 0x59;

const ID_MAIN: i32 = -10;
const ID_AGAIN: i32 = -11;
const ID_PAUSE: i32 = -12;
const ID_LEVEL: i32 = -13;

const CARD: Color = Color::rgba(0x10, 0x16, 0x30, 0xC4);
const BAR: Color = Color::rgba(0x10, 0x16, 0x30, 0x8C);
/// Behind the readout, which is read while the sea glitters under it:
/// nothing shows through (granskning 0021, U2).
const READOUT: Color = Color::rgb(0x10, 0x16, 0x30);
const PALETTE: Palette = Palette::DARK;

/// The levels of graphics: the page starts in the middle one.
const LEVELS: u8 = 5;
const LEVEL_FIRST: u8 = 3;
/// How long the spring stays out after it has thrown.
const POP_MS: i32 = 320;
/// The eye: this far behind and above what the camera looks at, which is
/// a little above and ahead of the figure. 9 back and 4.8 up is the tilt
/// of 8 in 15 that `view` has.
const EYE_BACK: f32 = 9.0;
const EYE_UP: f32 = 4.8;
const LOOK_UP: f32 = 1.0;
const LOOK_AHEAD: f32 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Before the first start.
    Ready,
    Running,
    Paused,
    /// At the beacon.
    Won,
}

/// What is drawn as one whole, in the order `view::order` gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    Slab(usize),
    Isle(usize),
    Flag(usize),
    Tree(usize),
    Coin(usize),
    Figure,
    Beacon,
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
    /// The card in the middle when the game is at rest.
    card: Rect,
    main: Rect,
    again: Rect,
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
    /// in fuel as the pen reckons it.
    ops: u32,
    bytes: u32,
    cost: u32,
}

impl Meter {
    const NEW: Self = Self {
        dts: [0; 32],
        count: 0,
        at: 0,
        ops: 0,
        bytes: 0,
        cost: 0,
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

/// What the page remembers of the world from before a frame's time
/// passed, to see what happened in it.
struct Was {
    grounded: bool,
    rising: f32,
    taken: u32,
    falls: u32,
    check: u8,
    reached: bool,
    pos: V3,
}

struct Page {
    window: Window,
    theme: Theme,
    s: Styles,
    world: World,
    phase: Phase,
    /// The last frame asked for the next: `dt_ms` is time to play.
    animating: bool,
    /// How much is drawn, 1 to [`LEVELS`].
    q: u8,
    fx: Fx,
    /// Milliseconds the spring has left of its jump out.
    pop_ms: i32,
    /// What a frame may cost, as the pen reckons, before the rest of it
    /// is drawn plainly: [`gfx::ROOM`].
    room: u32,
    meter: Meter,
    main: Button,
    again: Button,
    pause: Button,
    level: Button,
    things: Vec<Thing>,
    boxes: Vec<Aabb>,
    spans: Vec<Span>,
    order: Vec<u16>,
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
        let narrow = w < 560.0;
        let bar = Rect::new(12.0, 12.0, w - 24.0, 40.0);
        let pause = Rect::new(bar.x + bar.w - 92.0, bar.y + 4.0, 88.0, 32.0);
        let level = Rect::new(pause.x - 102.0, pause.y, 96.0, 32.0);
        let card_w = (w - 32.0).min(440.0);
        let card_h = if narrow { 286.0 } else { 232.0 };
        // Under the bar, so the figure in the middle of the window is seen.
        let card = Rect::new((w - card_w) / 2.0, bar.y + bar.h + 16.0, card_w, card_h);
        let button_w = ((card_w - 60.0) / 2.0).min(170.0);
        let row = card.y + card.h - 56.0;
        let two = self.phase == Phase::Paused;
        let (main, again) = if two {
            (
                Rect::new(card.x + card.w / 2.0 - button_w - 6.0, row, button_w, 36.0),
                Rect::new(card.x + card.w / 2.0 + 6.0, row, button_w, 36.0),
            )
        } else {
            (
                Rect::new(card.x + (card.w - button_w) / 2.0, row, button_w, 36.0),
                Rect::new(0.0, 0.0, 0.0, 0.0),
            )
        };
        Layout {
            window: Rect::new(0.0, 0.0, w, h),
            bar,
            pause,
            level,
            card,
            main,
            again,
            narrow,
        }
    }

    fn camera(&self) -> Camera {
        let (w, h) = (self.window.width, self.window.height);
        let c = self.world.cam;
        Camera {
            eye: [c[0], c[1] + LOOK_UP + EYE_UP, c[2] + LOOK_AHEAD - EYE_BACK],
            focal: 1.07 * h.min(w * 0.85),
            centre: (w / 2.0, h * 0.52),
        }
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

    fn start(&mut self) {
        if self.phase == Phase::Won {
            self.restart();
        }
        self.phase = Phase::Running;
    }

    fn restart(&mut self) {
        self.world = World::new(self.world.course.clone());
        self.fx = Fx::new();
        self.pop_ms = 0;
        self.phase = Phase::Running;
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

    /// What happened in the world while a frame's time passed, shown in
    /// specks: dust at a jump and a landing, sparks at a coin and at the
    /// spring, light where the figure is put back and at a flag it
    /// reached, paper at the beacon.
    fn react(&mut self, was: &Was, dt_ms: i32) {
        let (w, q) = (&self.world, self.q);
        let grounded = w.ground.is_some();
        if w.vel[1] > JUMP + 2.0 && was.rising <= 0.0 {
            self.fx.spring(w.pos, q);
            self.pop_ms = POP_MS;
        } else if was.grounded && !grounded && w.vel[1] > 3.0 {
            self.fx.puff(was.pos, 0.0, q);
        } else if !was.grounded && grounded && w.falls == was.falls {
            self.fx.puff(w.pos, (-was.rising / 14.0).clamp(0.0, 1.0), q);
        }
        for (n, c) in w.course.coins.iter().enumerate() {
            if (w.taken & !was.taken) >> n & 1 == 1 {
                self.fx.coin(*c, q);
            }
        }
        if w.falls != was.falls {
            self.fx.glow([w.pos[0], w.pos[1] + 0.4, w.pos[2]], q);
        }
        if w.check != was.check {
            let mut at = scene::flag_foot(&w.course, usize::from(w.check));
            at[1] += 1.0;
            self.fx.glow(at, q);
        }
        if w.reached && !was.reached {
            let g = &w.course.slabs[w.course.goal];
            self.fx.paper([g.x, g.top + 1.5, g.z], q);
        }
        if grounded && w.vel[0] * w.vel[0] + w.vel[2] * w.vel[2] > 9.0 {
            self.fx.run(w.pos, dt_ms, q);
        }
        let mut under = [[0.0f32; 3]; 4];
        let mut movers = 0;
        for (i, s) in w.course.slabs.iter().enumerate() {
            if s.kind == Kind::Mover && movers < under.len() {
                let b = w.course.box_of(i, w.clock_ms);
                under[movers] = [
                    (b.min[0] + b.max[0]) / 2.0,
                    b.min[1] - 0.8,
                    (b.min[2] + b.max[2]) / 2.0,
                ];
                movers += 1;
            }
        }
        self.fx.flames(&under[..movers], dt_ms, q);
        self.fx.advance(dt_ms);
        self.pop_ms = (self.pop_ms - dt_ms).max(0);
    }

    /// The world: the sea and the sky, then every thing the eye can see,
    /// the hidden first, then what is in the air. The bytes of display
    /// list it took and about what it cost.
    fn scene(&mut self, f: &mut Frame) -> Result<(u32, u32), VyError> {
        let cam = self.camera();
        let world = &self.world;
        let c: &Course = &world.course;
        let q = self.q;
        let (w, h) = (self.window.width, self.window.height);
        self.things.clear();
        self.boxes.clear();
        self.spans.clear();
        // Seen: some corner of the box is in front of the eye, not all of
        // them too far, and the box is not wholly off one side of the
        // window. Then: where in the window it is, the whole of it when a
        // corner is behind the eye.
        let seen = |b: &Aabb| -> Option<Span> {
            let (mut near, mut far) = (f32::MAX, f32::MIN);
            let mut span = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for e in cam.box_to_eye(b.min, b.max) {
                near = near.min(e[2]);
                far = far.max(e[2]);
                if e[2] >= NEAR {
                    let (x, y) = cam.to_window(e);
                    span = [
                        span[0].min(x),
                        span[1].min(y),
                        span[2].max(x),
                        span[3].max(y),
                    ];
                }
            }
            if far < NEAR || near > FAR {
                return None;
            }
            if near < NEAR {
                return Some([0.0, 0.0, w, h]);
            }
            (span[2] >= 0.0 && span[0] <= w && span[3] >= 0.0 && span[1] <= h).then_some(span)
        };
        let (things, boxes, spans) = (&mut self.things, &mut self.boxes, &mut self.spans);
        let mut add = |thing: Thing, b: Aabb, always: bool| {
            let span = seen(&b).or(always.then_some([0.0, 0.0, w, h]));
            if let Some(span) = span {
                things.push(thing);
                boxes.push(b);
                spans.push(span);
            }
        };
        for (i, s) in c.slabs.iter().enumerate() {
            let b = scene::slab_box(s, &c.box_of(i, world.clock_ms));
            add(Thing::Slab(i), b, false);
        }
        for n in 0..c.isles.len() {
            if q >= if n < c.near_isles { 2 } else { 3 } {
                add(Thing::Isle(n), scene::isle_box(c, n), false);
            }
        }
        for (i, s) in c.slabs.iter().enumerate() {
            if s.check {
                add(Thing::Flag(i), scene::flag_box(c, i), false);
            }
        }
        for (n, t) in c.trees.iter().enumerate().take(c.way_trees) {
            if t.from <= q {
                add(Thing::Tree(n), scene::tree_box(c, n), false);
            }
        }
        for i in 0..c.coins.len() {
            if world.taken >> i & 1 == 0 {
                add(Thing::Coin(i), actors::coin_box(c, i), false);
            }
        }
        let mut body = world.body();
        body.max[1] += 0.3;
        add(Thing::Figure, body, true);
        add(Thing::Beacon, actors::beacon_box(c), false);
        view::order(&self.boxes, Some(&self.spans), cam.eye, &mut self.order);
        let stage = Stage {
            world,
            under: world.under(),
            pop: self.pop_ms as f32 / POP_MS as f32,
        };
        let clock = world.clock_ms;
        let mut pen = Pen::new(f, cam, q, self.window, self.room);
        scene::backdrop(&mut pen, clock)?;
        for &n in &self.order {
            match self.things[usize::from(n)] {
                Thing::Slab(i) => scene::slab(&mut pen, i, &c.box_of(i, clock), &stage)?,
                // What only the higher levels draw is left out once the
                // pen draws plainly.
                Thing::Isle(_) | Thing::Tree(_) if !pen.room() => {}
                Thing::Isle(n) => scene::isle(&mut pen, c, n, clock)?,
                Thing::Flag(i) => {
                    scene::flag(&mut pen, c, i, usize::from(world.check) == i, clock)?;
                }
                Thing::Tree(n) => scene::tree(&mut pen, c, n, clock)?,
                Thing::Coin(i) => actors::coin(&mut pen, c.coins[i], i, clock)?,
                Thing::Figure => actors::figure(&mut pen, world)?,
                Thing::Beacon => actors::beacon(&mut pen, world)?,
            }
        }
        fx::motes(&mut pen, world.cam, clock)?;
        self.fx.draw(&mut pen)?;
        Ok((pen.bytes, pen.cost))
    }

    /// What the game says about itself in words.
    fn status(&self) -> String {
        cat(&[
            "Mynt ",
            &number(self.world.coins()),
            " av ",
            &number(self.world.course.coins.len() as u32),
            " · Tid ",
            &clock(self.world.clock_ms),
            " · Fall ",
            &number(self.world.falls),
        ])
    }

    fn hud(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        f.rect(l.bar, 10.0, BAR)?;
        let title = f.text(l.bar.x + 14.0, l.bar.y + 8.0, 0.0, self.s.title, "Hopp")?;
        let at = Rect::new(l.bar.x + 14.0, l.bar.y + 8.0, title.w, title.h);
        f.sem.node(Role::Heading, at, "Hopp")?;
        // A narrow window has room for the count and the time; the node
        // says all of it either way.
        let status = self.status();
        let short = cat(&[
            &number(self.world.coins()),
            "/",
            &number(self.world.course.coins.len() as u32),
            " · ",
            &clock(self.world.clock_ms),
        ]);
        let shown = if l.narrow { &short } else { &status };
        let x = at.x + at.w + 16.0;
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
        self.readout(f, l)
    }

    /// The line at the bottom: the level, how many frames a second the
    /// page gets and what they take, how much the world sent in this
    /// frame, and about how much of what a frame may cost that took
    /// (SPEC-5.3.3; the page cannot see its fuel, so it reckons). A
    /// narrow window shows the short of it; the node says all of it
    /// either way.
    fn readout(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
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
        let ops = number(self.meter.ops);
        short.push_str(&cat(&[" · ", &ops, " steg"]));
        let kb = number(self.meter.bytes.div_ceil(1000));
        // What the frame cost, as the pen reckons it, of what a frame may.
        let share = number((self.meter.cost * 100 + gfx::FRAME / 2) / gfx::FRAME);
        long.push_str(&cat(&[
            " · ",
            &ops,
            " ritsteg · ",
            &kb,
            " kB · budget ≈ ",
            &share,
            " %",
        ]));
        let shown = if l.narrow { &short } else { &long };
        let size = text_measure(self.s.read, 0.0, shown)?;
        let pill = Rect::new(12.0, l.window.h - 44.0, size.w + 28.0, 32.0);
        f.rect(pill, 10.0, READOUT)?;
        let at = Rect::new(pill.x + 14.0, pill.y + 7.0, size.w, size.h);
        f.text(at.x, at.y, 0.0, self.s.read, shown)?;
        f.sem.node(Role::Text, at, &long)?;
        Ok(())
    }

    /// The card over the scene when the game is at rest.
    fn card(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        let (heading, lines, main): (&str, [String; 2], &str) = match self.phase {
            Phase::Running => return Ok(()),
            Phase::Ready => (
                "Hopp",
                [
                    String::from("Spring med piltangenterna eller WASD."),
                    String::from("Hoppa med mellanslag; håll in för ett högre hopp."),
                ],
                "Börja",
            ),
            Phase::Paused => (
                "Paus",
                [self.status(), String::from("Esc eller Enter fortsätter.")],
                "Fortsätt",
            ),
            Phase::Won => (
                "Framme!",
                [self.status(), String::from("Enter spelar en gång till.")],
                "Spela igen",
            ),
        };
        let c = l.card;
        f.rect(c, 14.0, CARD)?;
        let line = Rect::new(c.x, c.y + 18.0, c.w, 36.0);
        f.text_centred(line, self.s.big, heading)?;
        f.sem.node(Role::Heading, line, heading)?;
        let mut y = c.y + 66.0;
        let graphics = String::from("Grafik: tangenterna 1 till 5, mer att rita för varje steg.");
        for text in lines.iter().chain([&graphics]) {
            let size = f.text(c.x + 20.0, y, c.w - 40.0, self.s.hint, text)?;
            f.sem.node(
                Role::Text,
                Rect::new(c.x + 20.0, y, c.w - 40.0, size.h),
                text,
            )?;
            y += size.h + 4.0;
        }
        self.main.draw(f, l.main, &self.theme, main)?;
        if self.phase == Phase::Paused {
            self.again.draw(f, l.again, &self.theme, "Börja om")?;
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
            world: World::new(Rc::new(Course::first())),
            phase: Phase::Ready,
            animating: false,
            q: LEVEL_FIRST,
            fx: Fx::new(),
            pop_ms: 0,
            room: gfx::ROOM,
            meter: Meter::NEW,
            main: Button::new(ID_MAIN),
            again: Button::secondary(ID_AGAIN),
            pause: Button::secondary(ID_PAUSE),
            level: Button::secondary(ID_LEVEL),
            things: Vec::new(),
            boxes: Vec::new(),
            spans: Vec::new(),
            order: Vec::new(),
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        // `dt_ms` is time to play only when the last frame asked for this
        // one; after a rest it is the time the page stood still.
        let running = self.phase == Phase::Running;
        let ran = core::mem::replace(&mut self.animating, running);
        if running {
            if ran {
                let w = &self.world;
                let was = Was {
                    grounded: w.ground.is_some(),
                    rising: w.vel[1],
                    taken: w.taken,
                    falls: w.falls,
                    check: w.check,
                    reached: w.reached,
                    pos: w.pos,
                };
                self.world.advance(dt_ms, Self::held());
                self.react(&was, dt_ms);
                self.meter.tick(dt_ms);
            }
            if self.world.won {
                self.phase = Phase::Won;
                self.animating = false;
            } else {
                request_frame();
            }
        }
        let l = self.layout();
        (self.meter.bytes, self.meter.cost) = self.scene(f)?;
        self.meter.ops = f.ops();
        f.group(Role::Main, l.window, "", |f| {
            let seen = cat(&[
                "Plattformsspel i 3D: en liten robot på öar i himlen, över ett hav. ",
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
        let mut ui = Input::new(event);
        if let Event::Focus { .. } = event {
            // Every button hears where the focus went, drawn or not.
            self.main.event(&mut ui, l.main, &t);
            self.again.event(&mut ui, l.again, &t);
            self.pause.event(&mut ui, l.pause, &t);
            self.level.event(&mut ui, l.level, &t);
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
                    self.start();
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
                self.start();
                ui.set_redraw();
            }
            if self.phase == Phase::Paused
                && self.again.event(&mut ui, l.again, &t) == Response::Activated
            {
                self.restart();
                ui.set_redraw();
            }
        }
        // At rest Enter and Space do the card's main thing wherever the
        // focus is, and so does a press anywhere on the first card.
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
            self.start();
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
mod tests;
