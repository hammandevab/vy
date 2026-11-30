//! Vy test page `dockor` ("Dockor"): two jointed dummies drawn in
//! software, to find how many flat-shaded faces a frame holds.
//!
//! What it is for: a fighting game in three dimensions needs two bodies
//! of many faces, moving, every frame. The host draws rectangles, text
//! and paths and nothing else (SPEC-2.1.3), so every face is a filled
//! `PATH` the page has turned, projected, lit, culled and sorted itself.
//! Six levels give the two dummies from 180 to 1 500 faces each, and a
//! line at the bottom says what the frame came to:
//!
//! - **the faces** the dummies have and how many of them were drawn (the
//!   ones turned towards the eye, about half);
//! - **frames a second** and the time between them, which is the one
//!   number that depends on the machine;
//! - **drawing ops and kilobytes** of display list, and about how much
//!   of the frame budget (SPEC-5.3.3) that took. A page cannot see its
//!   fuel, so the share is reckoned from what was sent (`cost`), and a
//!   test in `vy-cli` holds it against what the runtime charged.
//!
//! The dummies stand in a fighting stance, bounce, step, jab and kick:
//! every joint's angle is a function of one clock (`body::Pose::at`),
//! which goes by `dt_ms` while the page moves, so the same times give
//! the same display list byte for byte (SPEC-2.1.5). The eye sways
//! around them, and the arrow keys turn it. The keys 1 to 6 or the
//! button choose the level, Space or the other button pauses; paused,
//! the page asks for no frames (SPEC-6.2.2). A `BUDGET` warning
//! (SPEC-5.3.3) lowers the level by one and the line says so. The page
//! asks for no capability.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod body;

use alloc::string::String;
use body::{Cloth, Count, Mesh, Pose, Projector, Stand, View, BONES, DEG, DUMMIES, PARTS, TURN};
use vy_sdk::event::key;
use vy_sdk::math::snap;
use vy_sdk::prelude::*;
use vy_sdk::ui::{Button, Input, Palette, Response, Theme};

const PALETTE: Palette = Palette::DARK;

/// The wall behind the dummies, from the top of the window down, and
/// how far down the window each band begins, in hundredths.
const WALL: [(u32, Color); 4] = [
    (0, Color::rgb(0x16, 0x1A, 0x26)),
    (22, Color::rgb(0x1B, 0x20, 0x2E)),
    (38, Color::rgb(0x21, 0x27, 0x37)),
    (50, Color::rgb(0x28, 0x2F, 0x41)),
];
const FLOOR: Color = Color::rgb(0x4A, 0x40, 0x39);
const BOARDS: Color = Color::rgb(0x5B, 0x4F, 0x45);
const SHADOW: Color = Color::rgba(0x00, 0x00, 0x00, 0x52);
const BAR: Color = Color::rgba(0x0E, 0x12, 0x1E, 0xB4);
const READOUT: Color = Color::rgb(0x0E, 0x12, 0x1E);

/// Each dummy's cloth at full light: its padding, its head, its own
/// colour (trunks and gloves) and its shoes.
const TINTS: [[(u8, u8, u8); 4]; DUMMIES] = [
    [
        (0xCF, 0xBC, 0xA4),
        (0xE2, 0xD2, 0xBC),
        (0xE5, 0x4B, 0x45),
        (0x3A, 0x3D, 0x4A),
    ],
    [
        (0xCF, 0xBC, 0xA4),
        (0xE2, 0xD2, 0xBC),
        (0x45, 0x86, 0xE8),
        (0x3A, 0x3D, 0x4A),
    ],
];

/// The levels: how many faces a part's mesh has around and along. A
/// dummy has fifteen parts, so 180, 360, 720, 960, 1 200 and 1 500 faces.
const LEVELS: [(usize, usize); 6] = [(4, 3), (6, 4), (8, 6), (8, 8), (8, 10), (10, 10)];
/// The level the page starts on: two dummies of about a thousand faces.
const START: u8 = 4;

/// The keys 1 to 6, in the row over the letters and on the number pad.
const KEY_1: i32 = 0x1E;
const KEY_PAD_1: i32 = 0x59;

const ID_LEVEL: i32 = -10;
const ID_PAUSE: i32 = -11;

/// The clock comes round when every move has come round a whole number
/// of times: the least common multiple of their periods, 16 hours.
const CYCLE: u32 = 58_786_000;
/// Most milliseconds one frame moves the dummies for, so a stall is no
/// jump.
const MAX_STEP_MS: i32 = 100;
/// The eye sways twelve degrees to each side in this many ms, and an
/// arrow key turns it five degrees.
const SWAY_MS: u32 = 14_000;
const SWAY: i32 = 12 * DEG;
const KEY_TURN: i32 = 5 * DEG;
/// The eye stays on the side of the room it began on: sixty degrees.
const YAW_MAX: i32 = 60 * DEG;

/// The floor is a mat: how far it reaches to each side, towards the eye
/// and away from it, and how far apart its lines are. Its near corners
/// are nearer the middle of the room than the eye ever is, so however
/// the eye is turned they are in front of it (granskning 0024:3).
const FLOOR_X: f32 = 2.4;
const FLOOR_NEAR: f32 = -1.4;
const FLOOR_FAR: f32 = 2.4;
const BOARD: f32 = 0.8;

/// What a frame costs in fuel, as the page reckons it (SPEC-5.3.3): the
/// host charges 8 for every byte of a path it copies out of the page and
/// for every byte it writes to the display list (`FUEL_PER_DRAW_BYTE` in
/// the runtime; 32 before the fee for drawing was set apart from the fee
/// for shaping text), and the page's own work is
/// so much a frame, a face looked at (its corners turned, and the face
/// held against the eye) and a face drawn (lit, sorted, grown, and its
/// path built). Fitted to what the runtime charged for 900 frames;
/// `vy-cli`'s test `spec_5_3_3_dockor_reckons_its_frames` holds it there.
pub const FRAME: u32 = 8_000_000;
const BYTE: u32 = 8;
const FRAME_WORK: u32 = 85_000;
const LOOK_WORK: u32 = 90;
const DRAW_WORK: u32 = 1_116;

#[derive(Clone, Copy)]
struct Styles {
    title: StyleId,
    hint: StyleId,
    read: StyleId,
}

/// Every rectangle on the page for the current window.
#[derive(Clone, Copy, Debug)]
struct Layout {
    window: Rect,
    bar: Rect,
    level: Rect,
    pause: Rect,
}

/// What the frames have taken of late and what the last one sent.
struct Meter {
    /// The `dt_ms` of the last frames the dummies moved in, at most 32.
    dts: [u8; 32],
    count: u8,
    at: u8,
    /// What the projection came to, the bytes of display list the scene
    /// is, and the bytes the host copied for it and wrote.
    faces: Count,
    bytes: u32,
    copied: u32,
}

impl Meter {
    const NEW: Self = Self {
        dts: [0; 32],
        count: 0,
        at: 0,
        faces: Count { faces: 0, drawn: 0 },
        bytes: 0,
        copied: 0,
    };

    fn tick(&mut self, dt_ms: i32) {
        self.dts[usize::from(self.at)] = dt_ms.clamp(0, 255) as u8;
        self.at = (self.at + 1) % 32;
        self.count = (self.count + 1).min(32);
    }

    /// Forget the pace: the page has rested.
    fn rest(&mut self) {
        self.count = 0;
        self.at = 0;
        self.dts = [0; 32];
    }

    /// Frames a second and tenths of a millisecond a frame, over the
    /// frames it remembers; nothing before the first.
    fn pace(&self) -> Option<(u32, u32)> {
        let sum: u32 = self.dts.iter().map(|&d| u32::from(d)).sum();
        let n = u32::from(self.count);
        (sum > 0).then(|| ((1000 * n + sum / 2) / sum, (sum * 10 + n / 2) / n))
    }

    /// About what the frame cost in fuel.
    fn cost(&self) -> u32 {
        FRAME_WORK
            + self.faces.faces * LOOK_WORK
            + self.faces.drawn * DRAW_WORK
            + self.copied * BYTE
    }
}

struct Page {
    window: Window,
    theme: Theme,
    s: Styles,
    /// The level, 1 to 6, and the meshes it gives the parts.
    q: u8,
    meshes: [Mesh; PARTS],
    /// The level a `BUDGET` warning took the page down from.
    over: Option<u8>,
    /// The dummies' time, in ms, and the eye's own turn.
    clock: u32,
    yaw: i32,
    paused: bool,
    /// The last frame asked for the next: `dt_ms` is time to move for.
    moving: bool,
    projector: Projector,
    path: Path,
    meter: Meter,
    level: Button,
    pause: Button,
    /// The keyboard put the focus on a button, which then takes Space
    /// for itself; a button the pointer pressed does not (as in `hopp`,
    /// granskning 0022:1).
    by_keys: bool,
}

/// The parts joined; the page builds its few strings without `core::fmt`.
fn cat(parts: &[&str]) -> String {
    let mut s = String::new();
    for part in parts {
        s.push_str(part);
    }
    s
}

/// `n` in decimal, in threes: `1 500`.
fn number(n: u32) -> String {
    let mut digits = String::new();
    vy_sdk::num::push_int(&mut digits, i64::from(n));
    let mut s = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            s.push(' ');
        }
        s.push(d);
    }
    s
}

/// The meshes of level `q`.
fn meshes(q: u8) -> [Mesh; PARTS] {
    let (sides, rings) = LEVELS[usize::from(q - 1)];
    core::array::from_fn(|i| Mesh::barrel(&BONES[i], sides, rings))
}

/// The faces a dummy has at level `q`.
fn faces(q: u8) -> u32 {
    let (sides, rings) = LEVELS[usize::from(q - 1)];
    (PARTS * sides * rings) as u32
}

impl Page {
    fn layout(&self) -> Layout {
        let (w, h) = (self.window.width, self.window.height);
        let bar = Rect::new(12.0, 12.0, (w - 24.0).max(0.0), 40.0);
        let pause = Rect::new(bar.x + bar.w - 100.0, bar.y + 4.0, 96.0, 32.0);
        let level = Rect::new(pause.x - 88.0, pause.y, 82.0, 32.0);
        Layout {
            window: Rect::new(0.0, 0.0, w, h),
            bar,
            level,
            pause,
        }
    }

    /// How the room is seen in window `l`: the dummies are a little
    /// under the middle and as tall as three fifths of the window, or as
    /// a narrow window has room for the two of them side by side.
    fn view(&self, l: &Layout) -> View {
        let sway = body::sin(
            ((u64::from(self.clock % SWAY_MS) * TURN as u64) / u64::from(SWAY_MS)) as i32,
        );
        let yaw = self.yaw + (SWAY as f32 * sway) as i32;
        View {
            eye: body::eye(yaw),
            focal: (l.window.h * 1.08).min(l.window.w * 0.98),
            centre: (l.window.w / 2.0, l.window.h * 0.54),
        }
    }

    /// The level, kept within what there is.
    fn set_level(&mut self, q: u8) {
        let q = q.clamp(1, LEVELS.len() as u8);
        if q != self.q {
            self.q = q;
            self.meshes = meshes(q);
        }
    }

    fn toggle(&mut self) {
        self.paused = !self.paused;
        if self.paused {
            self.meter.rest();
        }
    }

    /// Send `self.path` filled or stroked, and count what it is.
    fn send(&mut self, f: &mut Frame, color: Color, stroke: f32) -> Result<(), VyError> {
        let read = self.path.bytes().len() as u32;
        self.meter.bytes += read + 11;
        self.meter.copied += 2 * read + 11;
        f.path(&self.path, color, stroke)
    }

    /// The wall, the floor with its boards, and the dummies' shadows.
    fn room(
        &mut self,
        f: &mut Frame,
        l: &Layout,
        view: &View,
        stands: &[Stand; DUMMIES],
    ) -> Result<(), VyError> {
        // Each band goes from its top, on a whole device pixel, down to
        // the bottom of the window, the next one over it: no row between
        // two bands is covered by neither (granskning 0024:4).
        for &(from, color) in &WALL {
            let top = snap(l.window.h * from as f32 / 100.0, self.window.scale);
            f.rect(
                Rect::new(0.0, top, l.window.w, l.window.h - top),
                0.0,
                color,
            )?;
            self.meter.bytes += 25;
            self.meter.copied += 25;
        }
        let corner = |x: f32, z: f32| {
            let (sx, sy, _) = view.see([x, 0.0, z]);
            (sx, sy)
        };
        self.path.clear();
        let (x, y) = corner(-FLOOR_X, FLOOR_NEAR);
        self.path.move_to(x, y);
        for (x, z) in [
            (-FLOOR_X, FLOOR_FAR),
            (FLOOR_X, FLOOR_FAR),
            (FLOOR_X, FLOOR_NEAR),
        ] {
            let (x, y) = corner(x, z);
            self.path.line_to(x, y);
        }
        self.path.close();
        self.send(f, FLOOR, 0.0)?;
        // The boards' lines: one path, stroked.
        self.path.clear();
        let line = |path: &mut Path, a: (f32, f32), b: (f32, f32)| {
            let (x, y) = corner(a.0, a.1);
            path.move_to(x, y);
            let (x, y) = corner(b.0, b.1);
            path.line_to(x, y);
        };
        // A line at every whole number of boards from the middle.
        for k in -8..=8 {
            let at = k as f32 * BOARD;
            if at.abs() < FLOOR_X {
                line(&mut self.path, (at, FLOOR_NEAR), (at, FLOOR_FAR));
            }
            if at > FLOOR_NEAR && at < FLOOR_FAR {
                line(&mut self.path, (-FLOOR_X, at), (FLOOR_X, at));
            }
        }
        self.send(f, BOARDS, 1.0)?;
        // A shadow under each: twelve corners on the floor around the
        // hips.
        for stand in stands {
            let at = stand.at[body::HIPS];
            self.path.clear();
            for i in 0..12 {
                let a = i * (TURN / 12);
                let (x, y) = corner(at[0] + 0.36 * body::cos(a), at[2] + 0.26 * body::sin(a));
                if i == 0 {
                    self.path.move_to(x, y);
                } else {
                    self.path.line_to(x, y);
                }
            }
            self.path.close();
            self.send(f, SHADOW, 0.0)?;
        }
        Ok(())
    }

    /// The dummies: every face turned towards the eye, the furthest
    /// first, each a filled path.
    fn dummies(
        &mut self,
        f: &mut Frame,
        view: &View,
        stands: &[Stand; DUMMIES],
    ) -> Result<(), VyError> {
        let mut projector = core::mem::take(&mut self.projector);
        projector.begin();
        for (who, stand) in stands.iter().enumerate() {
            projector.add(&self.meshes, stand, view, |cloth| {
                TINTS[who][match cloth {
                    Cloth::Body => 0,
                    Cloth::Head => 1,
                    Cloth::Own => 2,
                    Cloth::Shoe => 3,
                }]
            });
        }
        projector.sort();
        let mut sent = Ok(());
        for face in projector.drawn() {
            let (at, n) = projector.outline(face);
            self.path.clear();
            self.path.move_to(at[0].0, at[0].1);
            for &(x, y) in &at[1..n] {
                self.path.line_to(x, y);
            }
            self.path.close();
            let color = Color::rgb(
                (face.rgb >> 16) as u8,
                (face.rgb >> 8) as u8,
                face.rgb as u8,
            );
            sent = self.send(f, color, 0.0);
            if sent.is_err() {
                break;
            }
        }
        self.meter.faces = projector.count();
        self.projector = projector;
        sent
    }

    /// The bar at the top: the page's name, how it is used where there
    /// is room to say it, and the two buttons.
    fn bar(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        f.rect(l.bar, 10.0, BAR)?;
        let (x, y) = (l.bar.x + 14.0, l.bar.y + 9.0);
        let room = l.level.x - 12.0 - x;
        // The tree has the name and the hint whether they are drawn or
        // not (SPEC-10.1.1).
        let name = text_measure(self.s.title, 0.0, "Dockor")?;
        let named = name.w <= room;
        if named {
            f.text(x, y, 0.0, self.s.title, "Dockor")?;
        }
        let at = Rect::new(x, y, if named { name.w } else { 0.0 }, name.h);
        f.sem.node(Role::Heading, at, "Dockor")?;
        const HINT: &str = "1–6 väljer nivå · mellanslag pausar · pilarna vrider";
        let hint = text_measure(self.s.hint, 0.0, HINT)?;
        let hx = x + name.w + 16.0;
        let hinted = named && hx + hint.w <= l.level.x - 12.0;
        if hinted {
            f.text(hx, y + 3.0, 0.0, self.s.hint, HINT)?;
        }
        let at = Rect::new(hx, y + 3.0, if hinted { hint.w } else { 0.0 }, hint.h);
        f.sem.node(Role::Text, at, HINT)?;
        let level = cat(&["Nivå ", &number(u32::from(self.q))]);
        self.level.draw(f, l.level, &self.theme, &level)?;
        let pause = if self.paused { "Fortsätt" } else { "Paus" };
        self.pause.draw(f, l.pause, &self.theme, pause)
    }

    /// What the scene is, for the tree.
    fn said(&self) -> String {
        cat(&[
            "Två dockor i tre dimensioner, ",
            &number(faces(self.q)),
            " ytor var, ",
            &number(self.meter.faces.drawn),
            " ritade",
            if self.paused { ", stilla" } else { "" },
        ])
    }

    /// The line at the bottom: as much of it as the window is wide
    /// enough for, and all of it in the tree.
    fn readout(&self, f: &mut Frame, l: &Layout) -> Result<(), VyError> {
        let q = number(u32::from(self.q));
        let drawn = number(self.meter.faces.drawn);
        let cost = self.meter.cost();
        let share = number((cost.saturating_mul(100) / (FRAME / 100) + 50) / 100);
        // A level a `BUDGET` warning took the page down from is said in
        // every form of the line: it is what the page is there to show.
        let (over, over_short) = self.over.map_or((String::new(), String::new()), |q| {
            let q = number(u32::from(q));
            (
                cat(&[" · nivå ", &q, " gick över budgeten"]),
                cat(&[" · nivå ", &q, " över"]),
            )
        });
        let mut long = cat(&[
            "Nivå ",
            &q,
            " av ",
            &number(LEVELS.len() as u32),
            " · 2 × ",
            &number(faces(self.q)),
            " ytor · ",
            &drawn,
            " ritade",
        ]);
        let mut mid = cat(&["Nivå ", &q, " · ", &drawn, " ritade"]);
        let mut short = cat(&["Nivå ", &q]);
        if let Some((fps, tenths)) = self.meter.pace() {
            let fps = number(fps);
            long.push_str(&cat(&[" · ", &fps, " bilder/s · "]));
            vy_sdk::num::push_decimal(&mut long, i64::from(tenths), 1, ',');
            long.push_str(" ms");
            mid.push_str(&cat(&[" · ", &fps, " b/s"]));
            short.push_str(&cat(&[" · ", &fps, " b/s"]));
        }
        // The ops of the frame, these two of the line's own among them.
        long.push_str(&cat(&[
            " · ",
            &number(f.ops() + 2),
            " ritsteg · ",
            &number(self.meter.bytes.div_ceil(1000)),
            " kB · budget ≈ ",
            &share,
            " %",
            &over,
        ]));
        mid.push_str(&cat(&[" · budget ≈ ", &share, " %", &over_short]));
        short.push_str(&over_short);
        let bare = cat(&["Nivå ", &q]);
        let room = l.window.w - 24.0 - 28.0;
        let mut shown = &bare;
        let mut size = text_measure(self.s.read, 0.0, shown)?;
        for form in [&long, &mid, &short] {
            let wide = text_measure(self.s.read, 0.0, form)?;
            if wide.w <= room {
                (shown, size) = (form, wide);
                break;
            }
        }
        let pill = Rect::new(12.0, l.window.h - 44.0, size.w + 28.0, 32.0);
        f.rect(pill, 10.0, READOUT)?;
        let at = Rect::new(pill.x + 14.0, pill.y + 7.0, size.w, size.h);
        f.text(at.x, at.y, 0.0, self.s.read, shown)?;
        f.sem.node(Role::Text, at, &long)?;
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
                title: text_style(Font::Sans, 17.0, 700, PALETTE.ink)?,
                hint: text_style(Font::Sans, 13.0, 400, PALETTE.muted)?,
                read: text_style(Font::Sans, 14.0, 400, PALETTE.ink)?,
            },
            q: START,
            meshes: meshes(START),
            over: None,
            clock: 0,
            yaw: 0,
            paused: false,
            moving: false,
            projector: Projector::default(),
            path: Path::new(),
            meter: Meter::NEW,
            level: Button::secondary(ID_LEVEL),
            pause: Button::secondary(ID_PAUSE),
            by_keys: false,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        // `dt_ms` is time to move for only when the last frame asked for
        // this one; after a rest it is the time the page stood still.
        let moving = !self.paused;
        let ran = core::mem::replace(&mut self.moving, moving);
        if moving {
            if ran {
                self.clock = (self.clock + dt_ms.clamp(0, MAX_STEP_MS) as u32) % CYCLE;
                self.meter.tick(dt_ms);
            }
            request_frame();
        }
        let l = self.layout();
        let view = self.view(&l);
        let stands: [Stand; DUMMIES] =
            core::array::from_fn(|who| Stand::of(&Pose::at(self.clock, who), who));
        self.meter.bytes = 0;
        self.meter.copied = 0;
        self.room(f, &l, &view, &stands)?;
        self.dummies(f, &view, &stands)?;
        f.group(Role::Main, l.window, "", |f| {
            f.sem.node(Role::Image, l.window, &self.said())?;
            self.bar(f, &l)?;
            self.readout(f, &l)
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        let l = self.layout();
        let t = self.theme;
        match event {
            Event::Visibility { visible } => {
                // Hidden, the page gets no frames; shown again it draws
                // one, whose time is the time it was away.
                self.moving = false;
                self.meter.rest();
                return visible;
            }
            Event::Budget { .. } => {
                // A frame cost more than a frame may: one level less,
                // and the line says which level it was.
                if self.q > 1 {
                    self.over = Some(self.q);
                    self.set_level(self.q - 1);
                }
                return true;
            }
            _ => {}
        }
        match event {
            Event::PointerDown { .. } => self.by_keys = false,
            Event::Focus {
                gained, keyboard, ..
            } => self.by_keys = gained && keyboard,
            _ => {}
        }
        let mut ui = Input::new(event);
        // The page's own keys first: a level, a turn of the eye.
        if let Some(Event::KeyDown {
            code,
            repeat,
            modifiers,
        }) = ui.unhandled()
        {
            let digit = [KEY_1, KEY_PAD_1]
                .into_iter()
                .find(|first| (*first..*first + LEVELS.len() as i32).contains(&code))
                .map(|first| (code - first + 1) as u8);
            let before = self.yaw;
            match code {
                _ if modifiers.shortcut() => {}
                _ if digit.is_some() => {
                    if let (Some(q), false) = (digit, repeat) {
                        self.set_level(q);
                        self.over = None;
                    }
                    ui.take();
                    ui.set_redraw();
                }
                key::LEFT => self.yaw = (self.yaw + KEY_TURN).min(YAW_MAX),
                key::RIGHT => self.yaw = (self.yaw - KEY_TURN).max(-YAW_MAX),
                key::HOME => self.yaw = 0,
                // Space pauses unless the keyboard has put the focus on
                // a button, which then takes it for itself.
                key::SPACE if !repeat && !self.by_keys => {
                    self.toggle();
                    ui.take();
                    ui.set_redraw();
                }
                _ => {}
            }
            if matches!(code, key::LEFT | key::RIGHT | key::HOME) && !modifiers.shortcut() {
                ui.take();
                if self.yaw != before {
                    ui.set_redraw();
                }
            }
        }
        // The button goes round the levels: after the last, the first.
        if self.level.event(&mut ui, l.level, &t) == Response::Activated {
            self.set_level(self.q % LEVELS.len() as u8 + 1);
            self.over = None;
            ui.set_redraw();
        }
        if self.pause.event(&mut ui, l.pause, &t) == Response::Activated {
            self.toggle();
            ui.set_redraw();
        }
        ui.redraw()
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Page);

#[cfg(test)]
mod tests;
