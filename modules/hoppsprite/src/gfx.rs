//! The pen: colours, and flat faces from the world into the window.
//!
//! What a frame costs is much of it what it sends. The host charges fuel
//! for every byte it reads from the page and every byte it writes to the
//! display list (SPEC-5.3.3): 200 units for a rectangle, 808 for a path
//! with four corners, whose commands are read and then written, and
//! 1 384 for one with eight. That is a quarter of what it was while a
//! byte cost 32, when the page was drawn; the page's own work on a shape
//! is now a little more than the host's charge, 255 for a rectangle and
//! about 1 400 for a path with four corners. So the pen spends shapes
//! with care. A face is one
//! filled path and no more: instead of stroking it in its own colour to
//! hide the seam towards its neighbour, as the first version of the page
//! did, the pen grows it by a part of a pixel, which costs a few
//! instructions and no bytes. Faces turned away from the eye are found
//! before anything is worked out for them, the corners of a solid are
//! projected once for all its faces, and what lands outside the window is
//! never sent. One path buffer serves every shape of a frame. What can be
//! a rectangle is one: the sea, the glitter on it, the flowers, the dust.
//!
//! The pen also keeps count ([`Pen::cost`]): the page cannot see its
//! fuel, so it reckons it, shows the sum in its line at the bottom, and
//! draws plainly for the rest of a frame that would cost too much
//! ([`ROOM`]).

use crate::look::Look;
use crate::sprites::Cell;
use crate::view::{clip_near, Camera, FAR, NEAR, V3};
use vy_sdk::math::snap;
use vy_sdk::prelude::*;

/// A colour without its opacity.
pub type Rgb = (u8, u8, u8);

/// Where the fog begins, how far it then takes to reach its most, and
/// what its most is.
const FOG_FROM: f32 = 14.0;
const FOG_OVER: f32 = 52.0;
const FOG_MOST: f32 = 0.62;
/// How far a face is grown, in pixels, so that it laps over its
/// neighbours and no background shows in the seam between them.
pub const GROW: f32 = 0.7;
/// What a frame may cost before the pen goes over to drawing plainly,
/// in units of fuel as the pen reckons them ([`Pen::cost`]). A frame may
/// cost eight million (SPEC-5.3.3). What is left over this is what the
/// rest of the frame can cost once the pen draws plainly ([`PLAIN`]) and
/// what the reckoning may miss by (0.4 million is what its test allows).
///
/// No course and no window has been found where the highest level
/// reaches it. How much of a thing is drawn goes by how large it would
/// be in a window 800 high ([`Pen::fine`]), so a larger screen costs no
/// more; what grows on an island thins out with distance, so a course
/// with more islands in sight costs little more; and the sea's glitter
/// and the clouds have a share of their own ([`BACKDROP`]). The dearest
/// frame of the bot's game on any course is reckoned at 3.4 million in
/// a window 3440 by 1440, and a fall from the first island at 3.8
/// million in a window 7680 by 1200 (`the_highest_level_fits_a_frame`);
/// 6.0 and 6.1 million while a byte of the display list cost 32. The
/// limit is there for the window nobody tried.
pub const ROOM: u32 = 6_550_000;
/// The most everything that is drawn at the lowest level costs in a
/// frame, on any course: the way's islands, the flags, the coins, the
/// hearts, the foes, the figure and the beacon
/// (`the_lowest_level_is_the_plain_rest` holds it). It was found while a
/// byte cost 32; at 8 the dearest is 0.44 million (course 23), and the
/// bound is left where it was since no frame comes near [`ROOM`].
pub const PLAIN: u32 = 1_050_000;
/// What a frame may cost (`FRAME_BUDGET_FUEL` in the runtime).
pub const FRAME: u32 = 8_000_000;
const _: () = assert!(ROOM + PLAIN + 400_000 <= FRAME);
/// What the host charges for a byte of the display list it reads from the
/// page or writes for it (`FUEL_PER_DRAW_BYTE` in the runtime): 8 since
/// the fee for drawing was set apart from the fee for shaping text, 32
/// before (`docs/notes/avgift-per-byte.md`).
pub(crate) const BYTE: u32 = 8;
/// The bytes of a `RECT` in the display list (SPEC-C.1.2).
const RECT_BYTES: u32 = 25;
/// The page's own work, which the host does not charge by the byte: in
/// a frame before it has looked at the world (the game's steps, the
/// bar), on each box it looks at to see whether it is in the window, on
/// putting those that are in order (each is held against each, so by
/// their number squared), on a rectangle, on a path of no commands, and
/// on each command more. They are measured, not counted: fitted to what
/// the runtime charged for thirteen thousand frames on five courses at
/// three levels in windows of every shape, and a test holds the sum
/// they give against what the runtime charges.
///
/// In this copy a path's work is less than in `hopp`: the figure, the
/// foes and the coins were the paths that took the most working out
/// (lit faces of turned boxes, rings), and they are sprites here. With
/// `hopp`'s 905 the page reckoned a frame at the highest level about 0.8
/// hundredths of the budget dearer than `hopp`'s reckoning is of its own
/// frames, at the middle level 0.5 and at the lowest 0.2, in step with
/// how many paths each draws. With 840 the runs of `vy-cli`'s
/// `spec_5_3_3_hoppsprite_keeps_the_budget_through_a_run` are reckoned
/// between 3.1 hundredths dearer and 0.1 cheaper on average, where
/// `hopp`'s are between 3.1 dearer and 0.5 cheaper. A sprite is reckoned as what the host charges for its
/// 28 bytes and [`SPRITE_WORK`] for choosing and placing its cell.
pub const FRAME_WORK: u32 = 55_000;
const LOOK_WORK: u32 = 3_800;
const ORDER_WORK: u32 = 39;
const RECT_WORK: u32 = 255;
const PATH_WORK: u32 = 840;
const CMD_WORK: u32 = 100;
/// The page's work on a shape that turned out to be off the window, so
/// that nothing of it was sent.
const MISS_WORK: u32 = 500;
/// The bytes of a `SPRITE` in the display list (SPEC-D.3.1).
const SPRITE_BYTES: u32 = 28;
/// The page's own work on a sprite: choosing its cell and placing it.
const SPRITE_WORK: u32 = 400;
/// The page's work on a square of the sea's or the clouds' grid that it
/// looked at, whether anything was drawn there or not.
const WALK_WORK: u32 = 154;

/// The page's work on `looked` boxes it looked at, of which it put
/// `seen` in order.
pub fn sorting(looked: u32, seen: u32) -> u32 {
    looked * LOOK_WORK + seen * seen * ORDER_WORK
}

/// What the sea's glitter and the clouds may bring a frame's cost to:
/// they are drawn first, and in a window that is low and wide the eye
/// sees so much sea that they alone would take the frame.
pub const BACKDROP: u32 = 1_600_000;
/// The focal length of a window 800 high, the one the levels were
/// weighed in. How much of a thing is drawn goes by how large it would be
/// there ([`Pen::fine`]), so a larger screen gets the same picture
/// sharper, not a dearer one.
const FINE_FOCAL: f32 = 856.0;

/// The faces of a solid with eight corners: four corners each, the way
/// the hands of a clock go seen from outside. Bit 0 of a corner's number
/// is its side across, bit 1 up, bit 2 away. In order: right, left, top,
/// bottom, far, near.
pub const FACES: [[usize; 4]; 6] = [
    [1, 3, 7, 5],
    [0, 4, 6, 2],
    [2, 6, 7, 3],
    [0, 1, 5, 4],
    [4, 5, 7, 6],
    [0, 2, 3, 1],
];
/// The numbers of the faces in [`FACES`].
pub const RIGHT: usize = 0;
/// See [`RIGHT`].
pub const LEFT: usize = 1;
/// See [`RIGHT`].
pub const TOP: usize = 2;
/// See [`RIGHT`].
pub const BOTTOM: usize = 3;
/// See [`RIGHT`].
pub const BACK: usize = 4;
/// See [`RIGHT`].
pub const FRONT: usize = 5;
/// How lit each face of a solid that stands along the axes is: the light
/// comes from above, from the left and from behind the eye.
pub const SHADE: [f32; 6] = [0.62, 0.74, 1.0, 0.42, 0.5, 0.84];

/// `c` opaque.
pub const fn solid(c: Rgb) -> Color {
    Color::rgb(c.0, c.1, c.2)
}

/// `c` with opacity `a`.
pub const fn glass(c: Rgb, a: u8) -> Color {
    Color::rgba(c.0, c.1, c.2, a)
}

/// `a` a part `t` of the way to `b`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t) as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

/// `c` in light `shade`; above 1 it is brighter than itself.
pub fn lit(c: Rgb, shade: f32) -> Rgb {
    let part = |v: u8| (f32::from(v) * shade).clamp(0.0, 255.0) as u8;
    (part(c.0), part(c.1), part(c.2))
}

/// `c` as it looks `depth` away, through air of the colour `haze`.
pub fn fog(c: Rgb, depth: f32, haze: Rgb) -> Rgb {
    let t = ((depth - FOG_FROM) / FOG_OVER).clamp(0.0, 1.0) * FOG_MOST;
    mix(c, haze, t)
}

/// The eight corners of a box between `min` and `max`.
pub fn corners(min: V3, max: V3) -> [V3; 8] {
    let mut c = [[0.0f32; 3]; 8];
    for (n, corner) in c.iter_mut().enumerate() {
        for (k, v) in corner.iter_mut().enumerate() {
            *v = if n >> k & 1 == 1 { max[k] } else { min[k] };
        }
    }
    c
}

/// The corners of a solid between two rectangles, one above the other:
/// each is its left, right, near and far side and its height.
pub fn between(low: [f32; 5], high: [f32; 5]) -> [V3; 8] {
    let mut c = [[0.0f32; 3]; 8];
    for (n, corner) in c.iter_mut().enumerate() {
        let r = if n >> 1 & 1 == 1 { &high } else { &low };
        *corner = [r[n & 1], r[4], r[2 + (n >> 2 & 1)]];
    }
    c
}

/// What draws the world.
pub struct Pen<'a> {
    /// The frame.
    pub f: &'a mut Frame,
    /// The eye.
    pub cam: Camera,
    /// How much to draw, 1 to 5.
    pub q: u8,
    /// The colours of the course.
    pub look: &'static Look,
    /// The window.
    pub size: (f32, f32),
    /// Physical pixels per logical.
    pub scale: f32,
    /// Bytes of display list sent so far.
    pub bytes: u32,
    /// About what the frame has cost so far, in fuel: what the host
    /// charges for the bytes it is sent and writes (a path's commands are
    /// charged twice, once as they are read and once in the list) and
    /// the page's own work on them.
    pub cost: u32,
    /// What the frame may cost before the rest is drawn plainly: [`ROOM`].
    limit: u32,
    /// How much of the air's colour is laid over what is drawn now, on
    /// top of the fog: what lies far below the eye is seen through more
    /// air than its distance says.
    pub air: f32,
    path: Path,
}

impl<'a> Pen<'a> {
    /// A pen for one frame.
    pub fn new(
        f: &'a mut Frame,
        cam: Camera,
        q: u8,
        window: Window,
        limit: u32,
        look: &'static Look,
    ) -> Self {
        Self {
            f,
            cam,
            q,
            look,
            size: (window.width, window.height),
            scale: window.scale,
            bytes: 0,
            cost: FRAME_WORK,
            limit,
            air: 0.0,
            path: Path::new(),
        }
    }

    /// True while there is room for what the picture can do without.
    pub fn room(&self) -> bool {
        self.cost < self.limit
    }

    /// True while there is room for more of the glitter and the clouds:
    /// within their own share, and within the frame's.
    pub fn backdrop_room(&self) -> bool {
        self.cost < BACKDROP && self.room()
    }

    /// Count the boxes looked at and put in order ([`sorting`]).
    pub fn sorted(&mut self, looked: u32, seen: u32) {
        self.spend(sorting(looked, seen));
    }

    /// Count `squares` of a grid looked at.
    pub fn walked(&mut self, squares: u32) {
        self.spend(squares.saturating_mul(WALK_WORK));
    }

    /// Count a rectangle sent.
    fn spent_rect(&mut self) {
        self.bytes += RECT_BYTES;
        self.spend(RECT_BYTES * BYTE + RECT_WORK);
    }

    /// Count a sprite sent.
    fn spent_sprite(&mut self) {
        self.bytes += SPRITE_BYTES;
        self.spend(SPRITE_BYTES * BYTE + SPRITE_WORK);
    }

    /// Count a path of `cmds` commands sent.
    fn spent_path(&mut self, cmds: usize) {
        let cmds = cmds as u32;
        self.bytes += 11 + 9 * cmds;
        self.spend((11 + 18 * cmds) * BYTE + PATH_WORK + cmds * CMD_WORK);
    }

    /// Past its limit the rest of the frame is drawn as level 1 draws it.
    fn spend(&mut self, fuel: u32) {
        self.cost = self.cost.saturating_add(fuel);
        if self.cost >= self.limit {
            self.q = 1;
        }
    }

    /// `v` on the nearest edge between two pixels of the screen.
    pub fn snap(&self, v: f32) -> f32 {
        snap(v, self.scale)
    }

    /// Where a point of the world is in the window and how far off, or
    /// nothing when it is too near or too far to draw.
    pub fn point(&self, p: V3) -> Option<(f32, f32, f32)> {
        let e = self.cam.to_eye(p);
        if e[2] < NEAR || e[2] > FAR {
            return None;
        }
        let (x, y) = self.cam.to_window(e);
        Some((x, y, e[2]))
    }

    /// How far off a point of the world is along the line of sight.
    pub fn depth(&self, p: V3) -> f32 {
        self.cam.to_eye(p)[2]
    }

    /// `c` as it is seen `depth` away through the air there is now.
    pub fn tone(&self, c: Rgb, depth: f32) -> Color {
        let c = fog(c, depth, self.look.haze);
        solid(if self.air > 0.0 {
            mix(c, self.look.haze, self.air)
        } else {
            c
        })
    }

    /// Pixels a unit covers `depth` away.
    pub fn px(&self, depth: f32) -> f32 {
        self.cam.focal / depth
    }

    /// Pixels a unit `depth` away covers, or would cover in a window 800
    /// high when that is less: what decides how much of a thing is drawn.
    pub fn fine(&self, depth: f32) -> f32 {
        self.cam.focal.min(FINE_FOCAL) / depth
    }

    /// A cell of a sheet laid over the window (SPEC-D.2.1): its anchor
    /// at `at`, `k.0` window pixels to a pixel of the sheet across and
    /// `k.1` down, mirrored or not. One wholly outside the window is not
    /// sent; the work it took to find out is reckoned.
    pub fn sprite(
        &mut self,
        at: (f32, f32),
        k: (f32, f32),
        sheet: ResourceId,
        cell: Cell,
        src: Source,
        mirror: bool,
    ) -> Result<(), VyError> {
        let (cw, ch) = (f32::from(cell.size.0), f32::from(cell.size.1));
        let (w, h) = (cw * k.0, ch * k.1);
        let ax = if mirror {
            cw - cell.anchor.0
        } else {
            cell.anchor.0
        };
        let (x, y) = (at.0 - ax * k.0, at.1 - cell.anchor.1 * k.1);
        if !(w > 0.0 && h > 0.0)
            || x + w <= 0.0
            || y + h <= 0.0
            || x >= self.size.0
            || y >= self.size.1
        {
            self.cost += MISS_WORK;
            return Ok(());
        }
        self.spent_sprite();
        let mirror = if mirror { Mirror::X } else { Mirror::None };
        match self.f.sprite(Rect::new(x, y, w, h), sheet, src, mirror) {
            // A sheet the package does not have, as when the module runs
            // without its draft: nothing is drawn for it, and the rest of
            // the frame is (granskning 0032, notering).
            Err(VyError::Resource) => Ok(()),
            other => other,
        }
    }

    /// A plain rectangle on whole pixels: the cheapest thing there is to
    /// draw, for the host and for the pen.
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) -> Result<(), VyError> {
        let (x0, y0) = (self.snap(x), self.snap(y));
        let (x1, y1) = (self.snap(x + w), self.snap(y + h));
        if x1 <= x0 || y1 <= y0 || x1 <= 0.0 || y1 <= 0.0 || x0 >= self.size.0 || y0 >= self.size.1
        {
            self.cost += MISS_WORK;
            return Ok(());
        }
        self.spent_rect();
        self.f.rect(Rect::new(x0, y0, x1 - x0, y1 - y0), 0.0, color)
    }

    /// A rectangle with its short ends round. It goes through the
    /// rasterizer's pipeline, which a plain one does not (SPEC-5.3.3).
    pub fn pill(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) -> Result<(), VyError> {
        if w <= 0.0
            || h <= 0.0
            || x + w <= 0.0
            || y + h <= 0.0
            || x >= self.size.0
            || y >= self.size.1
        {
            self.cost += MISS_WORK;
            return Ok(());
        }
        self.spent_rect();
        self.f.rect(Rect::new(x, y, w, h), h / 2.0, color)
    }

    /// A square of `size` pixels around a place in the window.
    pub fn dot(&mut self, x: f32, y: f32, size: f32, color: Color) -> Result<(), VyError> {
        let (w, h) = self.size;
        if x < -size || y < -size || x > w + size || y > h + size {
            self.cost += MISS_WORK;
            return Ok(());
        }
        self.spent_rect();
        self.f.rect(
            Rect::new(x - size / 2.0, y - size / 2.0, size, size),
            0.0,
            color,
        )
    }

    /// A speck at a place in the world, `size` units across and at least
    /// `least` pixels. False when it is out of sight.
    pub fn speck(&mut self, p: V3, size: f32, least: f32, color: Color) -> Result<bool, VyError> {
        let Some((x, y, depth)) = self.point(p) else {
            return Ok(false);
        };
        let px = (size * self.px(depth)).max(least);
        self.dot(x, y, px, color)?;
        Ok(true)
    }

    /// A filled polygon given in the window, grown by `grow` pixels from
    /// its middle. Nothing is sent for one
    /// that is wholly off the window.
    pub fn poly(&mut self, at: &[(f32, f32)], color: Color, grow: f32) -> Result<(), VyError> {
        let (w, h) = self.size;
        let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        let (mut cx, mut cy) = (0.0f32, 0.0f32);
        for &(x, y) in at {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            cx += x;
            cy += y;
        }
        if x1 < 0.0 || x0 > w || y1 < 0.0 || y0 > h {
            self.cost += MISS_WORK;
            return Ok(());
        }
        // Each corner goes `grow` further from the middle, across and
        // down: no division, and near enough to outwards.
        let n = 1.0 / at.len() as f32;
        (cx, cy) = (cx * n, cy * n);
        self.path.clear();
        for (i, &(x, y)) in at.iter().enumerate() {
            let (x, y) = if grow > 0.0 {
                (x + grow.copysign(x - cx), y + grow.copysign(y - cy))
            } else {
                (x, y)
            };
            if i == 0 {
                self.path.move_to(x, y);
            } else {
                self.path.line_to(x, y);
            }
        }
        self.path.close();
        self.spent_path(at.len() + 1);
        self.f.path(&self.path, color, 0.0)
    }

    /// A line through places in the window.
    pub fn line(&mut self, at: &[(f32, f32)], color: Color, width: f32) -> Result<(), VyError> {
        self.path.clear();
        for (i, &(x, y)) in at.iter().enumerate() {
            if i == 0 {
                self.path.move_to(x, y);
            } else {
                self.path.line_to(x, y);
            }
        }
        self.spent_path(at.len());
        self.f.path(&self.path, color, width)
    }

    /// The corners of a flat shape in the world as they land in the
    /// window: how many there are in `win`, none when nothing of it is in
    /// front of the eye. A shape of at most four corners is clipped at
    /// the near plane; one of more is left out when any corner is nearer.
    fn project(&self, at: &[V3], win: &mut [(f32, f32); 8]) -> usize {
        debug_assert!(at.len() <= 8);
        let mut eye = [[0.0f32; 3]; 8];
        let mut near = false;
        for (e, c) in eye.iter_mut().zip(at) {
            *e = self.cam.to_eye(*c);
            near |= e[2] < NEAR;
        }
        if !near {
            for (w, e) in win.iter_mut().zip(&eye[..at.len()]) {
                *w = self.cam.to_window(*e);
            }
            return at.len();
        }
        if at.len() > 4 {
            return 0;
        }
        let mut seen = [[0.0f32; 3]; 6];
        let n = clip_near(&eye[..at.len()], &mut seen);
        if n < 3 {
            return 0;
        }
        for (w, e) in win.iter_mut().zip(&seen[..n]) {
            *w = self.cam.to_window(*e);
        }
        n
    }

    /// A flat shape of three to eight corners in the world, filled, seen
    /// from either side.
    pub fn flat(&mut self, at: &[V3], color: Color, grow: f32) -> Result<(), VyError> {
        let mut win = [(0.0f32, 0.0f32); 8];
        let n = self.project(at, &mut win);
        if n < 3 {
            return Ok(());
        }
        self.poly(&win[..n], color, grow)
    }

    /// A face of a solid: three or four corners in the world, the way the
    /// hands of a clock go seen from outside. Drawn, and true, only when
    /// the eye is on its outside.
    pub fn face(&mut self, at: &[V3], color: Color) -> Result<bool, VyError> {
        let mut win = [(0.0f32, 0.0f32); 8];
        let n = self.project(at, &mut win);
        if n < 3 || !clockwise(&win[..n]) {
            return Ok(false);
        }
        self.poly(&win[..n], color, GROW)?;
        Ok(true)
    }

    /// A solid with eight corners (see [`FACES`]) in the colour `tint`:
    /// the faces the eye is on the outside of, each as lit as `light`
    /// says and faded by `depth`. Faces whose bit is set in `skip` are
    /// left out. A bit for each face that was drawn.
    ///
    /// The corners are projected once and shared by the faces; only a
    /// solid that reaches behind the eye is drawn face by face, clipped.
    pub fn hexa(
        &mut self,
        c: &[V3; 8],
        tint: Rgb,
        light: &[f32; 6],
        depth: f32,
        skip: u8,
    ) -> Result<u8, VyError> {
        let mut win = [(0.0f32, 0.0f32); 8];
        let mut near = false;
        for (w, p) in win.iter_mut().zip(c) {
            let e = self.cam.to_eye(*p);
            if e[2] < NEAR {
                near = true;
                break;
            }
            *w = self.cam.to_window(e);
        }
        let mut drawn = 0u8;
        for (n, around) in FACES.iter().enumerate() {
            if skip >> n & 1 == 1 {
                continue;
            }
            if near {
                let color = self.tone(lit(tint, light[n]), depth);
                if self.face(&around.map(|k| c[k]), color)? {
                    drawn |= 1 << n;
                }
                continue;
            }
            let at = around.map(|k| win[k]);
            if clockwise(&at) {
                let color = self.tone(lit(tint, light[n]), depth);
                self.poly(&at, color, GROW)?;
                drawn |= 1 << n;
            }
        }
        Ok(drawn)
    }

    /// A box along the axes in the colour `tint`, lit face by face and
    /// faded by `depth`. Which faces the eye is on the outside of is read
    /// off where the eye is, so only those are worked on.
    pub fn block(
        &mut self,
        min: V3,
        max: V3,
        tint: Rgb,
        depth: f32,
        skip: u8,
    ) -> Result<(), VyError> {
        let eye = self.cam.eye;
        let seen = (u8::from(eye[0] > max[0])
            | u8::from(eye[0] < min[0]) << LEFT
            | u8::from(eye[1] > max[1]) << TOP
            | u8::from(eye[1] < min[1]) << BOTTOM
            | u8::from(eye[2] > max[2]) << BACK
            | u8::from(eye[2] < min[2]) << FRONT)
            & !skip;
        if seen == 0 {
            return Ok(());
        }
        let e = self.cam.box_to_eye(min, max);
        if e.iter().any(|c| c[2] < NEAR) {
            let c = corners(min, max);
            for (n, around) in FACES.iter().enumerate() {
                if seen >> n & 1 == 1 {
                    let color = self.tone(lit(tint, SHADE[n]), depth);
                    self.flat(&around.map(|k| c[k]), color, GROW)?;
                }
            }
            return Ok(());
        }
        let win = e.map(|c| self.cam.to_window(c));
        for (n, around) in FACES.iter().enumerate() {
            if seen >> n & 1 == 1 {
                let color = self.tone(lit(tint, SHADE[n]), depth);
                self.poly(&around.map(|k| win[k]), color, GROW)?;
            }
        }
        Ok(())
    }

    /// A shape with corners on a circle around a place in the window:
    /// `ring` is the circle, `rx` and `ry` its half width and height.
    pub fn round(
        &mut self,
        at: (f32, f32),
        rx: f32,
        ry: f32,
        ring: &[(f32, f32)],
        color: Color,
    ) -> Result<(), VyError> {
        let (w, h) = self.size;
        if at.0 + rx < 0.0 || at.0 - rx > w || at.1 + ry < 0.0 || at.1 - ry > h {
            self.cost += MISS_WORK;
            return Ok(());
        }
        self.path.clear();
        for (i, &(c, s)) in ring.iter().enumerate() {
            let (x, y) = (at.0 + c * rx, at.1 + s * ry);
            if i == 0 {
                self.path.move_to(x, y);
            } else {
                self.path.line_to(x, y);
            }
        }
        self.path.close();
        self.spent_path(ring.len() + 1);
        self.f.path(&self.path, color, 0.0)
    }
}

/// True when a shape in the window goes round the way the hands of a
/// clock do: twice its area, signed, is above zero, the window's y
/// growing downwards.
fn clockwise(at: &[(f32, f32)]) -> bool {
    let mut area = 0.0f32;
    let mut a = at[at.len() - 1];
    for &b in at {
        area += a.0 * b.1 - b.0 * a.1;
        a = b;
    }
    area > 0.0
}

/// The corners of an octagon around the origin, radius one.
pub const RING8: [(f32, f32); 8] = [
    (1.0, 0.0),
    (DIAGONAL, DIAGONAL),
    (0.0, 1.0),
    (-DIAGONAL, DIAGONAL),
    (-1.0, 0.0),
    (-DIAGONAL, -DIAGONAL),
    (0.0, -1.0),
    (DIAGONAL, -DIAGONAL),
];
const DIAGONAL: f32 = core::f32::consts::FRAC_1_SQRT_2;
/// The corners of a shape of sixteen around the origin, radius one.
pub const RING16: [(f32, f32); 16] = [
    (1.0, 0.0),
    (HIGH, LOW),
    (DIAGONAL, DIAGONAL),
    (LOW, HIGH),
    (0.0, 1.0),
    (-LOW, HIGH),
    (-DIAGONAL, DIAGONAL),
    (-HIGH, LOW),
    (-1.0, 0.0),
    (-HIGH, -LOW),
    (-DIAGONAL, -DIAGONAL),
    (-LOW, -HIGH),
    (0.0, -1.0),
    (LOW, -HIGH),
    (DIAGONAL, -DIAGONAL),
    (HIGH, -LOW),
];
/// The cosine and sine of a sixteenth of a turn.
const HIGH: f32 = 0.923_879_5;
const LOW: f32 = 0.382_683_43;
